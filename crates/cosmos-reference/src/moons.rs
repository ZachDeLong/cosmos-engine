//! Several moons that pull on each other, and f64 tracers that feel them all.
//! ADR-040, docs/SEVERAL-MOONS.md. A run with one moon keeps
//! [`crate::wh::TwoBody`] and does not come here.
//!
//! Moons are kept relative to the planet, like the tracers. Each feels the
//! planet, the other moons, and the planet's own acceleration towards them:
//!
//! rᵢ″ = −G(M + mᵢ) rᵢ/|rᵢ|³ + Σⱼ≠ᵢ G mⱼ [ (rⱼ − rᵢ)/|rⱼ − rᵢ|³ − rⱼ/|rⱼ|³ ]
//!
//! [`Moons::step`] takes exactly one tracer step, from the stored state and
//! nothing else, so the moons' path does not depend on how steps are batched.
//! Inside it, Störmer's rule with Bulirsch–Stoer extrapolation runs to a fixed
//! error level, halving its own step in a close pass. It uses only `+ - * /`
//! and `sqrt`: a close pass between moons is chaotic, and the last bits of a
//! platform's `sin` must not decide how it ends.
//!
//! Two moons that touch merge ([`moon_radius`]). A moon that reaches the
//! planet or escapes is dropped. Each of these takes effect at the end of the
//! step it happens in and is reported as an [`Ended`].

use crate::comparison::closest_approach;
use crate::kepler::{KeplerError, kepler_drift};
use crate::wh::TwoBody;
use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, MOVE_R_MAX};
use cosmos_core::run4::{End, MoonEvent, MoonState};
use cosmos_core::state::Tracers;
use cosmos_core::{Vec3, detmath};

pub use cosmos_core::run4::MAX_MOONS;
/// One vector per moon.
type Each = [Vec3; MAX_MOONS];
/// Radius of the planet, in the ring's units: the disc the viewer draws.
pub const PLANET_RADIUS: f64 = 0.26;
/// An unbound moon farther out than this has escaped.
pub const ESCAPE_RADIUS: f64 = 10.0;
/// Largest accepted change between the last two extrapolations of one step,
/// relative to the distance (or speed).
const TOLERANCE: f64 = 1e-13;
/// The first try covers at most this much of the shortest time scale.
const START: f64 = 0.4;
/// Substeps of the successive Störmer passes.
const PASSES: [u32; 8] = [2, 4, 6, 8, 10, 12, 14, 16];
/// Smallest part of a tracer step that is tried.
const SMALLEST: f64 = 1.0 / (1u64 << 30) as f64;

/// Radius of a moon as dense as the planet. Two moons touch at the sum.
pub fn moon_radius(gm: f64, gm_central: f64) -> f64 {
    PLANET_RADIUS * detmath::cbrt(gm / gm_central)
}

/// One moon, relative to the planet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moon {
    /// Never reused within a run.
    pub id: u32,
    pub gm: f64,
    pub r: Vec3,
    pub v: Vec3,
}

impl Moon {
    /// As a run file spells it (G = 1).
    pub fn state(&self) -> MoonState {
        MoonState {
            id: self.id,
            mass: self.gm,
            pos: [self.r.x, self.r.y],
            vel: [self.v.x, self.v.y],
        }
    }

    /// The one moon of a run at time `t`, before others join it.
    pub fn first(orbit: &TwoBody, t: f64) -> Result<Self, KeplerError> {
        let (r, v) = orbit.orbit.state(t - orbit.epoch)?;
        let gm = orbit.gm_secondary;
        Ok(Self { id: 0, gm, r, v })
    }

    /// Semi-major axis and eccentricity of the orbit it would follow if there
    /// were only the planet. `None` if it would escape.
    pub fn orbit(&self, gm_central: f64) -> Option<(f64, f64)> {
        let mu = gm_central + self.gm;
        let (r, v) = (self.r, self.v);
        let inv_a = 2.0 / r.norm() - v.norm2() / mu;
        let e = (r * (v.norm2() - mu / r.norm()) - v * r.dot(v)) / mu;
        (inv_a > 0.0).then(|| (1.0 / inv_a, e.norm()))
    }

    /// `n` points along the orbit it would follow if there were only the
    /// planet, the last on the first. Nothing if it would escape.
    pub fn orbit_path(&self, gm_central: f64, n: usize) -> Vec<Vec3> {
        let mu = gm_central + self.gm;
        let (r, v) = (self.r, self.v);
        let inv_a = 2.0 / r.norm() - v.norm2() / mu;
        let h = r.x * v.y - r.y * v.x;
        if inv_a <= 0.0 || h == 0.0 {
            return Vec::new();
        }
        let a = 1.0 / inv_a;
        // Towards the near point, as long as the eccentricity.
        let e = (r * (v.norm2() - mu / r.norm()) - v * r.dot(v)) / mu;
        let ecc = e.norm();
        let x = if ecc > 1e-9 { e / ecc } else { r / r.norm() };
        let y = Vec3::new(-x.y, x.x, 0.0) * h.signum();
        let b = a * (1.0 - ecc * ecc).max(0.0).sqrt();
        let at = |i: usize| {
            let (s, c) = (std::f64::consts::TAU * i as f64 / (n - 1) as f64).sin_cos();
            x * (a * (c - ecc)) + y * (b * s)
        };
        (0..n).map(at).collect()
    }

    /// A circular orbit through `r`, in the ring plane and direction.
    pub fn circular(id: u32, gm: f64, r: Vec3, gm_central: f64) -> Self {
        let d = r.norm();
        let s = ((gm_central + gm) / d).sqrt() / d;
        let v = Vec3::new(-r.y * s, r.x * s, 0.0);
        Self { id, gm, r, v }
    }

    /// Farthest distance of the present orbit about the planet, or `None`
    /// when it is unbound.
    pub fn far_point(&self, gm_central: f64) -> Option<f64> {
        let mu = gm_central + self.gm;
        let (r, v) = (self.r, self.v);
        let d = r.norm();
        let inv_a = 2.0 / d - v.norm2() / mu;
        let e = (r * (v.norm2() / mu - 1.0 / d) - v * (r.dot(v) / mu)).norm();
        (inv_a > 0.0).then(|| (1.0 + e) / inv_a)
    }

    /// The distance within which a tracer is marked: 3 Hill radii, taken at
    /// the far point of the present orbit, capped at 1, as ADR-038 does.
    pub fn mark_radius(&self, gm_central: f64) -> f64 {
        let far = self.far_point(gm_central).unwrap_or(MOVE_R_MAX);
        let hill = detmath::cbrt(self.gm / (3.0 * gm_central));
        ENCOUNTER_HILL_FACTOR * hill * far.min(MOVE_R_MAX)
    }
}

impl From<&MoonState> for Moon {
    fn from(m: &MoonState) -> Self {
        Self {
            id: m.id,
            gm: m.mass,
            r: Vec3::new(m.pos[0], m.pos[1], 0.0),
            v: Vec3::new(m.vel[0], m.vel[1], 0.0),
        }
    }
}

/// How a moon left the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// Its mass and momentum went to this moon.
    Merged {
        into: u32,
    },
    HitPlanet,
    Escaped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ended {
    pub id: u32,
    pub fate: Fate,
}

impl Ended {
    /// As a run file spells it.
    pub fn event(&self, tick: u64) -> MoonEvent {
        let how = match self.fate {
            Fate::Merged { into } => End::Merged { into },
            Fate::HitPlanet => End::HitPlanet,
            Fate::Escaped => End::Escaped,
        };
        let id = self.id;
        MoonEvent::Ended { tick, id, how }
    }
}

/// The moons of a run at a step boundary.
#[derive(Clone, Debug, PartialEq)]
pub struct Moons {
    pub gm_central: f64,
    pub dt: f64,
    pub list: Vec<Moon>,
}

impl Moons {
    pub fn new(gm_central: f64, dt: f64, list: Vec<Moon>) -> Self {
        assert!(list.len() <= MAX_MOONS);
        Self {
            gm_central,
            dt,
            list,
        }
    }

    pub fn get(&self, id: u32) -> Option<&Moon> {
        self.list.iter().find(|m| m.id == id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Moon> {
        self.list.iter_mut().find(|m| m.id == id)
    }

    /// As a run file spells them, in order.
    pub fn states(&self) -> Vec<MoonState> {
        self.list.iter().map(Moon::state).collect()
    }

    /// Make the change `e` describes. A hand-over makes the first moon, and
    /// the end of a moon is not a change.
    pub fn change(&mut self, e: &MoonEvent) -> Result<(), &'static str> {
        const GONE: &str = "there is no such moon";
        match *e {
            MoonEvent::HandOver { ref first, .. } => self.list = vec![first.into()],
            MoonEvent::Add { ref moon, .. } => {
                if self.list.len() >= MAX_MOONS {
                    return Err("there are eight moons already");
                }
                self.list.push(moon.into());
            }
            MoonEvent::Mass { id, after, .. } => self.get_mut(id).ok_or(GONE)?.gm = after,
            MoonEvent::Move { id, pos, vel, .. } => {
                let m = self.get_mut(id).ok_or(GONE)?;
                m.r = Vec3::new(pos[0], pos[1], 0.0);
                m.v = Vec3::new(vel[0], vel[1], 0.0);
            }
            MoonEvent::Remove { id, .. } => {
                self.get(id).ok_or(GONE)?;
                self.list.retain(|m| m.id != id);
            }
            MoonEvent::Ended { .. } => {}
        }
        Ok(())
    }

    /// Where the moons will be `tau` later, for drawing between two steps:
    /// each on its present orbit about the planet.
    pub fn ahead(&self, tau: f64) -> Vec<Moon> {
        let one = |m: &Moon| {
            let mut m = *m;
            if tau > 0.0 {
                (m.r, m.v) = match kepler_drift(self.gm_central + m.gm, m.r, m.v, tau) {
                    Ok((r, v, _)) => (r, v),
                    Err(_) => (m.r + m.v * tau, m.v),
                };
            }
            m
        };
        self.list.iter().map(one).collect()
    }

    fn accelerations(&self, r: &Each, out: &mut Each) {
        let n = self.list.len();
        // The planet's own acceleration, which every moon sees reversed.
        let mut planet = Vec3::ZERO;
        for i in 0..n {
            let d2 = r[i].norm2();
            let pull = r[i] / (d2 * d2.sqrt());
            planet += pull * self.list[i].gm;
            out[i] = -(pull * self.gm_central);
        }
        for i in 0..n {
            out[i] -= planet;
            for j in i + 1..n {
                let d = r[j] - r[i];
                let d2 = d.norm2();
                if d2 == 0.0 {
                    // Massless moons in one place; others have merged.
                    continue;
                }
                let g = d / (d2 * d2.sqrt());
                out[i] += g * self.list[j].gm;
                out[j] -= g * self.list[i].gm;
            }
        }
    }

    /// The part of a tracer step to try first: under half the shortest time
    /// scale of the present state, so that few tries are wasted.
    fn first_part(&self) -> f64 {
        let mut shortest = f64::INFINITY;
        for (i, a) in self.list.iter().enumerate() {
            let cube = |d: Vec3| d.norm2() * d.norm();
            shortest = shortest.min(cube(a.r) / (self.gm_central + a.gm));
            for b in self.list[i + 1..].iter().filter(|b| a.gm + b.gm > 0.0) {
                shortest = shortest.min(cube(a.r - b.r) / (a.gm + b.gm));
            }
        }
        let mut part = 1.0;
        while part > SMALLEST && self.dt * part > START * shortest.sqrt() {
            part *= 0.5;
        }
        part
    }

    /// The changes of position and velocity over `h`, or `None` if the
    /// extrapolation has not settled and `force` is not set.
    fn attempt(&self, h: f64, force: bool) -> Option<[Each; 2]> {
        let n = self.list.len();
        let mut r0 = [Vec3::ZERO; MAX_MOONS];
        for (r, m) in r0.iter_mut().zip(&self.list) {
            *r = m.r;
        }
        let mut a0 = [Vec3::ZERO; MAX_MOONS];
        self.accelerations(&r0, &mut a0);
        let mut a = a0;
        // The last row of the extrapolation table, by column.
        let mut table = [[[Vec3::ZERO; MAX_MOONS]; 2]; PASSES.len()];
        for (k, &steps) in PASSES.iter().enumerate() {
            let s = h / steps as f64;
            let mut moved = [Vec3::ZERO; MAX_MOONS];
            let mut delta = moved;
            for i in 0..n {
                delta[i] = (self.list[i].v + a0[i] * (0.5 * s)) * s;
            }
            let mut at = r0;
            for step in 1..=steps {
                for i in 0..n {
                    moved[i] += delta[i];
                    at[i] = r0[i] + moved[i];
                }
                self.accelerations(&at, &mut a);
                if step < steps {
                    for i in 0..n {
                        delta[i] += a[i] * (s * s);
                    }
                }
            }
            let mut row = [moved, delta];
            for i in 0..n {
                row[1][i] = delta[i] / s + a[i] * (0.5 * s) - self.list[i].v;
            }
            let mut settled = k > 1;
            for c in 0..k {
                let q = steps as f64 / PASSES[k - 1 - c] as f64;
                let w = 1.0 / (q * q - 1.0);
                let above = table[c];
                table[c] = row;
                for i in 0..n {
                    let by = [0, 1].map(|x| (row[x][i] - above[x][i]) * w);
                    if c + 1 == k {
                        // A NaN must count as not settled.
                        let m = &self.list[i];
                        settled &= by[0].norm() <= TOLERANCE * m.r.norm()
                            && by[1].norm() <= TOLERANCE * m.v.norm();
                    }
                    row[0][i] += by[0];
                    row[1][i] += by[1];
                }
            }
            if settled || (force && k + 1 == PASSES.len()) {
                return Some(row);
            }
            table[k] = row;
        }
        None
    }

    /// Complete one tracer step. Returns the moons that ended in it, in order.
    pub fn step(&mut self) -> Vec<Ended> {
        let mut ended = Vec::new();
        // Moons just placed on top of each other.
        self.collide(self.list.clone(), 0.0, &mut ended);
        // Parts of the step, always a power of two, so these sums are exact.
        let (mut done, mut part) = (0.0f64, self.first_part());
        while done < 1.0 && !self.list.is_empty() {
            let h = self.dt * part;
            let Some(change) = self.attempt(h, part <= SMALLEST) else {
                part *= 0.5;
                continue;
            };
            let before = self.list.clone();
            for (i, m) in self.list.iter_mut().enumerate() {
                m.r += change[0][i];
                m.v += change[1][i];
            }
            self.collide(before, h, &mut ended);
            done += part;
            let next = self.first_part();
            while part < next && (done / (2.0 * part)).fract() == 0.0 {
                part *= 2.0;
            }
        }
        self.list.retain(|m| {
            let mu = self.gm_central + m.gm;
            let d = m.r.norm();
            let gone = d > ESCAPE_RADIUS && m.v.norm2() >= 2.0 * mu / d;
            if gone {
                ended.push(Ended {
                    id: m.id,
                    fate: Fate::Escaped,
                });
            }
            !gone
        });
        ended
    }

    /// End the moons that touched the planet or each other during the last
    /// `h`, which took them from `before` to the present list.
    fn collide(&mut self, mut before: Vec<Moon>, h: f64, ended: &mut Vec<Ended>) {
        let still = |x: &Moon| (x.r, x.v);
        let mut i = 0;
        while i < self.list.len() {
            if nearest(still(&before[i]), still(&self.list[i]), h, PLANET_RADIUS) {
                ended.push(Ended {
                    id: self.list[i].id,
                    fate: Fate::HitPlanet,
                });
                self.list.remove(i);
                before.remove(i);
            } else {
                i += 1;
            }
        }
        'again: loop {
            for i in 0..self.list.len() {
                for j in i + 1..self.list.len() {
                    let (a, b) = (self.list[i], self.list[j]);
                    let touch =
                        moon_radius(a.gm, self.gm_central) + moon_radius(b.gm, self.gm_central);
                    let apart = |x: &[Moon]| (x[j].r - x[i].r, x[j].v - x[i].v);
                    if !nearest(apart(&before), apart(&self.list), h, touch) {
                        continue;
                    }
                    // The heavier survives; of two equals, the older.
                    let b_wins = b.gm > a.gm || (b.gm == a.gm && b.id < a.id);
                    let (keep, drop) = if b_wins { (j, i) } else { (i, j) };
                    let merged = merge(self.list[keep], self.list[drop]);
                    ended.push(Ended {
                        id: self.list[drop].id,
                        fate: Fate::Merged { into: merged.id },
                    });
                    before[keep] = merge(before[keep], before[drop]);
                    self.list[keep] = merged;
                    self.list.remove(drop);
                    before.remove(drop);
                    continue 'again;
                }
            }
            return;
        }
    }
}

/// `a` with the mass and momentum of `b` added, at their centre of mass.
fn merge(a: Moon, b: Moon) -> Moon {
    let gm = a.gm + b.gm;
    let mix = |x: Vec3, y: Vec3| x + (y - x) * (b.gm / gm);
    Moon {
        id: a.id,
        gm,
        r: mix(a.r, b.r),
        v: mix(a.v, b.v),
    }
}

/// Whether the motion from (position, velocity) `a` to `b` over `h` comes
/// nearer the origin than `limit`, on the cubic through both ends.
fn nearest(a: (Vec3, Vec3), b: (Vec3, Vec3), h: f64, limit: f64) -> bool {
    let reach = limit + 1.5 * h * a.1.norm().max(b.1.norm());
    if limit <= 0.0 || a.0.norm().min(b.0.norm()) > reach {
        return false;
    }
    const PARTS: u32 = 32;
    let at = |k: u32| {
        let s = k as f64 / PARTS as f64;
        let t = 1.0 - s;
        a.0 * (t * t * (1.0 + 2.0 * s)) + a.1 * (h * s * t * t) + b.0 * (s * s * (1.0 + 2.0 * t))
            - b.1 * (h * s * s * t)
    };
    (0..PARTS).any(|k| closest_approach(at(k), at(k + 1)) < limit)
}

/// The tracer method of [`crate::wh::WhTracers`] with several moons: kick,
/// Kepler drift about the planet, kick. Independent tracers, so a caller may
/// split them over threads.
#[derive(Clone)]
pub struct MoonTracers {
    pub moons: Moons,
    pub r: Vec<Vec3>,
    pub v: Vec<Vec3>,
    /// Closest approach to any moon since the start, in units of that moon's
    /// [`Moon::mark_radius`]: under 1 means marked.
    pub near: Vec<f64>,
    /// A failed solve sets the tracer to NaN, as in the shipped kernels.
    pub failures: u64,
}

impl MoonTracers {
    /// Tracers given relative to the planet.
    pub fn new(moons: Moons, r: Vec<Vec3>, v: Vec<Vec3>) -> Self {
        let near = vec![f64::INFINITY; r.len()];
        let mut s = Self {
            moons,
            r,
            v,
            near,
            failures: 0,
        };
        s.measure_now();
        s
    }

    /// Tracers of a scenario whose body 0 is the planet.
    pub fn from_tracers(moons: Moons, t: &Tracers, planet: (Vec3, Vec3)) -> Self {
        let r = t.pos.iter().map(|x| *x - planet.0).collect();
        let v = t.vel.iter().map(|x| *x - planet.1).collect();
        Self::new(moons, r, v)
    }

    /// Count the present distances as approaches. Call it after changing a
    /// moon: a tracer whose first solve then fails measures nothing else.
    pub fn measure_now(&mut self) {
        for m in self.moons.list.iter().filter(|m| m.gm > 0.0) {
            let limit = m.mark_radius(self.moons.gm_central);
            for (r, c) in self.r.iter().zip(&mut self.near) {
                *c = c.min((m.r - *r).norm() / limit);
            }
        }
    }

    fn kick(&mut self, h: f64) {
        for m in &self.moons.list {
            let d2 = m.r.norm2();
            let indirect = m.r * (m.gm / (d2 * d2.sqrt()));
            for (r, v) in self.r.iter().zip(&mut self.v) {
                let d = m.r - *r;
                let d2 = d.norm2();
                *v += (d * (m.gm / (d2 * d2.sqrt())) - indirect) * h;
            }
        }
    }

    pub fn step(&mut self) -> Vec<Ended> {
        let dt = self.moons.dt;
        self.kick(0.5 * dt);
        let before = self.r.clone();
        for (r, v) in self.r.iter_mut().zip(&mut self.v) {
            match kepler_drift(self.moons.gm_central, *r, *v, dt) {
                Ok((r1, v1, _)) => (*r, *v) = (r1, v1),
                Err(_) => {
                    self.failures += r.is_finite() as u64;
                    *r = Vec3::new(f64::NAN, f64::NAN, f64::NAN);
                    *v = *r;
                }
            }
        }
        let old = self.moons.list.clone();
        let ended = self.moons.step();
        // A moon that ended is not measured in its last step.
        for m in self.moons.list.iter().filter(|m| m.gm > 0.0) {
            let from = old.iter().find(|o| o.id == m.id).expect("same moons").r;
            let limit = m.mark_radius(self.moons.gm_central);
            for (i, c) in self.near.iter_mut().enumerate() {
                let d = closest_approach(from - before[i], m.r - self.r[i]);
                *c = c.min(d / limit);
            }
        }
        self.kick(0.5 * dt);
        ended
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wh::WhTracers;
    use cosmos_core::replay::Header;

    fn at(id: u32, gm: f64, d: f64, turn: f64) -> Moon {
        let (s, c) = (turn * std::f64::consts::TAU).sin_cos();
        Moon::circular(id, gm, Vec3::new(d * c, d * s, 0.0), 1.0)
    }

    const DT: f64 = 0.16;

    /// One moon is an exact two-body problem, and its tracers are those of
    /// the shipped f64 method.
    #[test]
    fn one_moon_follows_the_two_body_orbit_and_the_shipped_method() {
        let (h, sc) = Header::ring_scenario(12, 256).unwrap();
        let mut wh = WhTracers::new(&sc.state, &sc.force, h.dt).unwrap();
        let (r, v) = wh.perturber.unwrap().orbit.state(0.0).unwrap();
        let moon = Moon {
            id: 0,
            gm: h.moon_mass,
            r,
            v,
        };
        let moons = Moons::new(1.0, h.dt, vec![moon]);
        let mut several = MoonTracers::new(moons, wh.r.clone(), wh.v.clone());
        for _ in 0..390 {
            wh.step();
            assert!(several.step().is_empty());
        }
        let off = (several.moons.list[0].r - wh.perturber_relative().unwrap()).norm();
        assert!(off < 1e-11, "{off:e}");
        for (a, b) in several.r.iter().zip(&wh.r) {
            assert!((*a - *b).norm() < 1e-10);
        }
    }

    #[test]
    fn the_orbit_path_goes_through_the_moon_and_where_it_goes_next() {
        for push in [1.0, 1.1, 0.8, -1.05] {
            let mut m = at(0, 1e-3, 0.7, 0.3);
            m.v = m.v * push + m.r * 0.1;
            let path = m.orbit_path(1.0, 4001);
            assert!((path[0] - path[4000]).norm() < 1e-12);
            let (a, e) = m.orbit(1.0).unwrap();
            let far = path.iter().map(|p| p.norm()).fold(0.0, f64::max);
            assert!((far - a * (1.0 + e)).abs() < 1e-6);
            for tau in [0.0, 0.5, 2.0] {
                let (r, _, _) = kepler_drift(1.0 + m.gm, m.r, m.v, tau).unwrap();
                let off = path.iter().map(|p| (*p - r).norm());
                assert!(off.fold(f64::INFINITY, f64::min) < 2e-3);
            }
            m.v = m.v * 2.0;
            assert!(m.orbit_path(1.0, 9).is_empty() && m.orbit(1.0).is_none());
        }
    }

    /// The barycentre moves uniformly and energy is kept, with moons that
    /// pass close to each other.
    #[test]
    fn energy_and_momentum_hold_through_close_passes() {
        let list = vec![
            at(0, 1e-6, 0.7, 0.0),
            at(1, 1e-6, 0.718, 0.3),
            at(2, 3e-5, 0.95, 0.4),
        ];
        let mut m = Moons::new(1.0, DT, list);
        let energy = |m: &Moons| {
            // The planet's velocity makes the total momentum zero.
            let total: f64 = 1.0 + m.list.iter().map(|x| x.gm).sum::<f64>();
            let p = m.list.iter().fold(Vec3::ZERO, |p, x| p + x.v * x.gm);
            let mut e = -0.5 * p.norm2() / total;
            for (i, a) in m.list.iter().enumerate() {
                e += a.gm * (0.5 * a.v.norm2() - 1.0 / a.r.norm());
                for b in &m.list[i + 1..] {
                    e -= a.gm * b.gm / (a.r - b.r).norm();
                }
            }
            e
        };
        let (start, mut near) = (energy(&m), f64::INFINITY);
        for _ in 0..4000 {
            assert!(m.step().is_empty());
            near = near.min((m.list[0].r - m.list[1].r).norm());
        }
        let hill = 0.7 * (2e-6f64 / 3.0).cbrt();
        assert!(near < 4.0 * hill, "no close pass: {near}, hill {hill}");
        let off = (energy(&m) / start - 1.0).abs();
        assert!(off < 1e-12, "{off:e}");
    }

    #[test]
    fn touching_moons_merge_and_keep_mass_and_momentum() {
        let mut a = at(4, 1e-5, 0.7, 0.0);
        let b = at(9, 2e-5, 0.72, 0.0);
        a.v += Vec3::new(0.2, 0.0, 0.0);
        let mut m = Moons::new(1.0, DT, vec![a, b]);
        let ended = m.step();
        let want = Ended {
            id: 4,
            fate: Fate::Merged { into: 9 },
        };
        assert_eq!(ended, [want]);
        assert_eq!((m.list.len(), m.list[0].id), (1, 9));
        assert!((m.list[0].gm - 3e-5).abs() < 1e-20);
        // The pair's centre of mass goes on as one moon would.
        let gone = merge(b, a);
        let mut one = Moons::new(1.0, DT, vec![gone]);
        one.step();
        assert!((one.list[0].r - m.list[0].r).norm() < 1e-4);
    }

    /// Placed on exactly the same point they would pull with infinite force.
    #[test]
    fn moons_in_one_place_merge_at_once() {
        for (a, b, left) in [(1e-5, 2e-5, 1), (1e-5, 0.0, 1), (0.0, 0.0, 2)] {
            let mut m = Moons::new(1.0, DT, vec![at(0, a, 0.7, 0.1), at(1, b, 0.7, 0.1)]);
            assert_eq!(m.step().len(), 2 - left);
            assert_eq!(m.list.len(), left);
            assert!(m.list.iter().all(|x| x.r.is_finite() && x.v.is_finite()));
        }
    }

    #[test]
    fn moons_that_reach_the_planet_or_escape_are_dropped() {
        let mut fall = at(0, 1e-5, 0.5, 0.0);
        fall.v = Vec3::new(-0.5, 0.3, 0.0);
        let mut away = at(1, 1e-5, 1.0, 0.5);
        away.v = away.v * 1.6;
        let mut m = Moons::new(1.0, DT, vec![fall, away]);
        let mut ended = Vec::new();
        for _ in 0..400 {
            ended.extend(m.step());
        }
        let fates: Vec<_> = ended.iter().map(|e| (e.id, e.fate)).collect();
        assert_eq!(fates, [(0, Fate::HitPlanet), (1, Fate::Escaped)]);
        assert!(m.list.is_empty() && m.step().is_empty());
    }

    /// A moon's path depends on the state alone, not on the caller's pauses.
    #[test]
    fn a_copy_goes_on_with_the_same_bits() {
        let list = (0..8).map(|k| at(k, 1e-6, 0.5 + 0.06 * k as f64, 0.13 * k as f64));
        let mut a = Moons::new(1.0, DT, list.collect());
        for _ in 0..100 {
            a.step();
        }
        let mut b = a.clone();
        for _ in 0..100 {
            a.step();
            b.step();
        }
        assert_eq!(a, b);
        assert_eq!(a.list.len(), 8);
    }

    #[test]
    fn mark_radius_is_the_rule_of_one_thrown_moon() {
        let m = at(0, 1e-5, 0.7, 0.0);
        let want = 3.0 * 0.7 * (1e-5f64 / 3.0).cbrt();
        assert!((m.mark_radius(1.0) / want - 1.0).abs() < 1e-12);
        let fast = Moon { v: m.v * 1.1, ..m };
        assert!(fast.far_point(1.0).unwrap() > 0.9);
        let faster = Moon { v: m.v * 1.6, ..m };
        assert_eq!(faster.far_point(1.0), None);
        let cap = 3.0 * (1e-5f64 / 3.0).cbrt();
        assert!((faster.mark_radius(1.0) / cap - 1.0).abs() < 1e-12);
    }
}
