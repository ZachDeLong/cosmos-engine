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
//! Two moons merge when the discs they are drawn as touch ([`disc_radius`]),
//! and a moon is dropped when its disc touches the planet's. So what is seen is
//! what happens; as dense as the planet, a moon would be a quarter that size
//! (ADR-040). A moon that escapes is dropped too. For the tracers each of these
//! takes effect at the end of the step it happens in, and is reported as an
//! [`Ended`]. [`Moons::ahead`] shows it at its moment within the step, and
//! [`Moons::impacts`] keeps it for drawing.

use crate::comparison::closest_approach;
use crate::kepler::{KeplerError, kepler_drift};
use crate::near::{self, Rows};
use crate::splash::leave;
use crate::wh::TwoBody;
use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, MOVE_R_MAX};
use cosmos_core::run4::{End, MoonEvent, MoonState};
use cosmos_core::scenario::{RING_MOON_MASS, RING_R_MAX};
use cosmos_core::state::Tracers;
use cosmos_core::{Vec3, detmath};

pub use cosmos_core::run4::MAX_MOONS;
/// One vector per moon.
type Each = [Vec3; MAX_MOONS];
/// Radius of the disc that stands for the planet, in the ring's units.
pub const PLANET_DISC: f64 = 0.30;
/// The same for a moon as heavy as the ring's own.
pub const MOON_DISC: f64 = 0.022;
/// How many tracer steps an [`Impact`] is kept for drawing: 2.5 periods of the
/// ring's own moon.
pub const IMPACT_STEPS: u64 = 98;
/// Farther ahead than this many steps [`Moons::ahead`] is a rough guess.
const MOST_AHEAD: f64 = 16.0;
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

/// The size of a moon's disc against that of the ring's own moon: as the cube
/// root of the mass, within limits, so that the lightest moon can be seen and
/// the heaviest does not cover the ring.
pub fn disc_scale(gm: f64) -> f64 {
    detmath::cbrt(gm / RING_MOON_MASS).clamp(0.4, 2.5)
}

/// The radius a moon is drawn with and touches other things at.
pub fn disc_radius(gm: f64) -> f64 {
    MOON_DISC * disc_scale(gm)
}

/// When bodies touch, and when one has escaped. The ring's moons merge at the
/// discs they are drawn as; planets have their own sizes, and a star that has
/// passed the Sun is still followed ([`crate::belt`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Discs {
    /// Radius of the body in the middle.
    pub planet: f64,
    /// Of a moon as heavy as the ring's own.
    pub moon: f64,
    /// An unbound moon farther out than this has escaped.
    pub escape: f64,
}

impl Discs {
    pub const RING: Self = Self {
        planet: PLANET_DISC,
        moon: MOON_DISC,
        escape: ESCAPE_RADIUS,
    };

    fn of(&self, gm: f64) -> f64 {
        self.moon * disc_scale(gm)
    }
}

/// Whether a moon's Hill radius is wider than its disc somewhere in the ring.
/// What comes that near a solid one has then not always hit it, and the kick it
/// gets is wrong. The disc stops growing with the mass, so this is so for three
/// or more of the heaviest moons merged (research/notes/solid-moons-far.md).
pub fn outgrows_its_disc(gm: f64) -> bool {
    detmath::cbrt(gm / 3.0) * RING_R_MAX > disc_radius(gm)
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

/// Two moons touching, or a moon touching the planet. Only for drawing: the
/// flash and debris are a function of this and the time since.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Impact {
    /// The moon that ended, and the one it went into unless that is the planet.
    pub id: u32,
    pub into: Option<u32>,
    /// Where they touched.
    pub pos: Vec3,
    /// The merged moon at that moment; the planet is still and has no mass here.
    pub r: Vec3,
    pub v: Vec3,
    /// From the survivor's centre towards the other's.
    pub normal: Vec3,
    /// Velocity of the moon that ended against the other.
    pub speed: Vec3,
    /// Of the motion against each other: ½ μ v².
    pub energy: f64,
    /// When, as a share of its step, and how many steps have ended since that
    /// one began.
    pub at: f64,
    pub steps: u64,
}

impl Impact {
    fn of_moons(kept: Moon, lost: Moon, at: f64) -> Self {
        let one = merge(kept, lost);
        let (d, speed) = (lost.r - kept.r, lost.v - kept.v);
        let normal = [d, speed, kept.r].into_iter().find(|x| x.norm() > 0.0);
        let normal = normal.map_or(Vec3::ZERO, |x| x / x.norm());
        let shared = if one.gm > 0.0 {
            kept.gm * lost.gm / one.gm
        } else {
            0.0
        };
        // Placed inside each other they touch between their centres.
        let (a, b) = (disc_radius(kept.gm), disc_radius(lost.gm));
        Self {
            id: lost.id,
            into: Some(kept.id),
            pos: kept.r + d * (a / (a + b)),
            r: one.r,
            v: one.v,
            normal,
            speed,
            energy: 0.5 * shared * speed.norm2(),
            at,
            steps: 0,
        }
    }

    fn on_planet(m: Moon, at: f64, disc: f64) -> Self {
        let normal = m.r / m.r.norm();
        Self {
            id: m.id,
            into: None,
            pos: normal * disc,
            r: normal * disc,
            v: Vec3::ZERO,
            normal,
            speed: m.v,
            energy: 0.5 * m.gm * m.v.norm2(),
            at,
            steps: 0,
        }
    }

    /// Time since they touched, `tau` past the present step.
    pub fn age(&self, dt: f64, tau: f64) -> f64 {
        (self.steps as f64 - self.at) * dt + tau
    }

    /// How far off centre they met: 0 head-on, 1 a graze.
    pub fn graze(&self) -> f64 {
        let along = self.speed.dot(self.normal).abs() / self.speed.norm();
        if along.is_nan() {
            return 0.0;
        }
        (1.0 - along * along).max(0.0).sqrt()
    }
}

/// The moons of a run at a step boundary.
#[derive(Clone, Debug, PartialEq)]
pub struct Moons {
    pub gm_central: f64,
    pub dt: f64,
    pub list: Vec<Moon>,
    /// The last [`IMPACT_STEPS`] steps' impacts, oldest first.
    pub impacts: Vec<Impact>,
    pub discs: Discs,
    /// How many parts of a step may be tried before it is given up. Counted, not
    /// timed, so whether a run gets stuck follows from the run alone. A ring
    /// has no limit.
    pub most_tries: u32,
    /// A step was given up, and these moons are somewhere in the middle of it.
    pub stuck: bool,
}

impl Moons {
    pub fn new(gm_central: f64, dt: f64, list: Vec<Moon>) -> Self {
        assert!(list.len() <= MAX_MOONS);
        Self {
            gm_central,
            dt,
            list,
            impacts: Vec::new(),
            discs: Discs::RING,
            most_tries: u32::MAX,
            stuck: false,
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
            MoonEvent::Add { ref moon, .. } | MoonEvent::Split { ref moon, .. } => {
                if self.list.len() >= MAX_MOONS {
                    return Err("there are eight moons already");
                }
                self.list.push(moon.into());
            }
            MoonEvent::Left { ref moon, .. } => *self.get_mut(moon.id).ok_or(GONE)? = moon.into(),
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
            MoonEvent::Ended { .. } | MoonEvent::Density { .. } => {}
        }
        Ok(())
    }

    /// Where the moons will be `tau` later, for drawing between two steps.
    pub fn ahead(&self, tau: f64) -> Vec<Moon> {
        self.at(tau).list
    }

    /// The moons and impacts as they will be `tau` later if nothing is changed,
    /// for drawing: the step to come, stopped on the way. A merger therefore
    /// shows when the discs touch and not when the step ends. Far ahead, each
    /// moon is only moved along its present orbit about the planet.
    pub fn at(&self, tau: f64) -> Moons {
        let mut then = self.clone();
        let steps = tau / self.dt;
        if tau <= 0.0 {
            return then;
        }
        if steps < MOST_AHEAD {
            for _ in 0..steps as u32 {
                then.advance(1.0);
            }
            if steps.fract() > 0.0 {
                then.advance(steps.fract());
            }
            return then;
        }
        for m in &mut then.list {
            (m.r, m.v) = match kepler_drift(self.gm_central + m.gm, m.r, m.v, tau) {
                Ok((r, v, _)) => (r, v),
                Err(_) => (m.r + m.v * tau, m.v),
            };
        }
        then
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
        self.advance(1.0)
    }

    /// The first `stop` of one tracer step, a share of it. A whole step is 1;
    /// stopping earlier is for drawing only.
    fn advance(&mut self, stop: f64) -> Vec<Ended> {
        let mut ended = Vec::new();
        // Moons just placed on top of each other.
        self.collide(self.list.clone(), Part::START, &mut ended);
        // Parts of the step, always a power of two, so these sums are exact.
        let (mut done, mut part) = (0.0f64, self.first_part());
        let mut tries = 0;
        while done < stop && !self.list.is_empty() {
            if tries == self.most_tries {
                self.stuck = true;
                return ended;
            }
            tries += 1;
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
            let upto = ((stop - done) / part).min(1.0);
            let now = Part {
                from: done,
                size: part,
                h,
                upto,
            };
            self.collide(before, now, &mut ended);
            done += part;
            let next = self.first_part();
            while part < next && (done / (2.0 * part)).fract() == 0.0 {
                part *= 2.0;
            }
        }
        if stop < 1.0 {
            return ended;
        }
        self.list.retain(|m| {
            let mu = self.gm_central + m.gm;
            let d = m.r.norm();
            let gone = d > self.discs.escape && m.v.norm2() >= 2.0 * mu / d;
            if gone {
                ended.push(Ended {
                    id: m.id,
                    fate: Fate::Escaped,
                });
            }
            !gone
        });
        for i in &mut self.impacts {
            i.steps += 1;
        }
        self.impacts.retain(|i| i.steps <= IMPACT_STEPS);
        ended
    }

    /// End the moons whose discs touched the planet's or each other during
    /// `part`, which took them from `before` to the present list, in the order
    /// they touched. Merged moons go on along the path of their centre of mass.
    fn collide(&mut self, mut before: Vec<Moon>, part: Part, ended: &mut Vec<Ended>) {
        let mut from = 0.0;
        while let Some((at, i, j)) = self.next_contact(&before, &part, from) {
            from = at;
            let there = |k: usize| on_path(&before[k], &self.list[k], part.h, at);
            let when = part.from + part.size * at;
            let (a, fate) = (there(i), Fate::HitPlanet);
            let Some(j) = j else {
                self.impacts
                    .push(Impact::on_planet(a, when, self.discs.planet));
                let id = a.id;
                ended.push(Ended { id, fate });
                self.list.remove(i);
                before.remove(i);
                continue;
            };
            let b = there(j);
            // The heavier survives; of two equals, the older.
            let b_wins = b.gm > a.gm || (b.gm == a.gm && b.id < a.id);
            let (keep, drop) = if b_wins { (j, i) } else { (i, j) };
            let (kept, lost) = if b_wins { (b, a) } else { (a, b) };
            self.impacts.push(Impact::of_moons(kept, lost, when));
            ended.push(Ended {
                id: lost.id,
                fate: Fate::Merged { into: kept.id },
            });
            before[keep] = merge(before[keep], before[drop]);
            self.list[keep] = merge(self.list[keep], self.list[drop]);
            self.list.remove(drop);
            before.remove(drop);
        }
        if part.upto < 1.0 {
            for (b, m) in before.iter().zip(&mut self.list) {
                *m = on_path(b, m, part.h, part.upto);
            }
        }
    }

    /// The first contact at or after the share `from` of a part: when, which
    /// moon, and with which other. `None` in its place is the planet.
    fn next_contact(
        &self,
        before: &[Moon],
        part: &Part,
        from: f64,
    ) -> Option<(f64, usize, Option<usize>)> {
        let mut first: Option<(f64, usize, Option<usize>)> = None;
        let mut take = |at: Option<f64>, i, j| {
            if let Some(at) = at.filter(|&at| at <= part.upto)
                && first.is_none_or(|f| at < f.0)
            {
                first = Some((at, i, j));
            }
        };
        let still = |x: &Moon| (x.r, x.v);
        for (i, a) in self.list.iter().enumerate() {
            let reach = self.discs.of(a.gm);
            let ends = [still(&before[i]), still(a)];
            let touch = self.discs.planet + reach;
            take(contact(ends, part.h, touch, from), i, None);
            for (j, b) in self.list.iter().enumerate().skip(i + 1) {
                let apart = |x: &Moon, y: &Moon| (y.r - x.r, y.v - x.v);
                let ends = [apart(&before[i], &before[j]), apart(a, b)];
                let touch = reach + self.discs.of(b.gm);
                take(contact(ends, part.h, touch, from), i, Some(j));
            }
        }
        first
    }
}

/// A part of a tracer step: where it starts and its size as shares of the
/// step, its length in time, and the share of it that is wanted.
struct Part {
    from: f64,
    size: f64,
    h: f64,
    upto: f64,
}

impl Part {
    /// Before anything has moved.
    const START: Self = Self {
        from: 0.0,
        size: 0.0,
        h: 0.0,
        upto: 1.0,
    };
}

/// `a` with the mass and momentum of `b` added, at their centre of mass, or
/// halfway if neither has any mass.
fn merge(a: Moon, b: Moon) -> Moon {
    let gm = a.gm + b.gm;
    let share = if gm > 0.0 { b.gm / gm } else { 0.5 };
    let mix = |x: Vec3, y: Vec3| x + (y - x) * share;
    Moon {
        id: a.id,
        gm,
        r: mix(a.r, b.r),
        v: mix(a.v, b.v),
    }
}

/// `b` as it was at the share `s` of the last `h`, which took it there from
/// `a`: on the cubic through both ends.
fn on_path(a: &Moon, b: &Moon, h: f64, s: f64) -> Moon {
    if h == 0.0 {
        return *b;
    }
    let t = 1.0 - s;
    let slope = (b.r - a.r) * (6.0 * s * t / h);
    Moon {
        r: cubic([(a.r, a.v), (b.r, b.v)], h, s),
        v: slope + a.v * (t * (1.0 - 3.0 * s)) + b.v * (s * (3.0 * s - 2.0)),
        ..*b
    }
}

/// The place at the share `s` of a motion between two (position, velocity).
fn cubic([a, b]: [(Vec3, Vec3); 2], h: f64, s: f64) -> Vec3 {
    let t = 1.0 - s;
    a.0 * (t * t * (1.0 + 2.0 * s)) + a.1 * (h * s * t * t) + b.0 * (s * s * (1.0 + 2.0 * t))
        - b.1 * (h * s * s * t)
}

/// When a motion over `h` first comes within `limit` of the origin, at or
/// after the share `from`, as a share of `h`.
fn contact(ends: [(Vec3, Vec3); 2], h: f64, limit: f64, from: f64) -> Option<f64> {
    let [a, b] = ends;
    let reach = limit + 1.5 * h * a.1.norm().max(b.1.norm());
    if a.0.norm().min(b.0.norm()) > reach {
        return None;
    }
    const PARTS: u32 = 32;
    let share = |k: u32| k as f64 / PARTS as f64;
    let mut p = (from, cubic(ends, h, from));
    if p.1.norm() < limit {
        return Some(from);
    }
    for k in (1..=PARTS).filter(|&k| share(k) > from) {
        let q = (share(k), cubic(ends, h, share(k)));
        if closest_approach(p.1, q.1) < limit {
            // Where the straight line between the two enters the circle.
            let d = q.1 - p.1;
            let (dd, pd) = (d.norm2(), p.1.dot(d));
            let root = pd * pd - dd * (p.1.norm2() - limit * limit);
            let s = ((-pd - root.max(0.0).sqrt()) / dd).clamp(0.0, 1.0);
            return Some(p.0 + (q.0 - p.0) * s);
        }
        p = q;
    }
    None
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
    /// Tracers splash off the moons ([`crate::splash`]).
    pub solid: bool,
    /// The step they are at, which decides how they splash.
    pub step: u32,
    /// How often each tracer has hit a moon, and the velocity all hits together
    /// gave them.
    pub hits: Vec<u32>,
    pub push: Vec3,
    /// Take steps about the moons ([`near::control`]). Off unless set.
    pub about: bool,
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
            solid: false,
            step: 0,
            hits: Vec::new(),
            push: Vec3::ZERO,
            about: false,
        };
        s.hits = vec![0; s.r.len()];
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
            // Inside its disc a solid moon pulls as a ball of even density does,
            // less and less towards the middle. Only tracers that it was set down
            // on are there. A point would throw them out of the ring.
            let least = match self.solid {
                true => disc_radius(m.gm).powi(2),
                false => 0.0,
            };
            for (r, v) in self.r.iter().zip(&mut self.v) {
                let d = m.r - *r;
                let d2 = d.norm2().max(least);
                *v += (d * (m.gm / (d2 * d2.sqrt())) - indirect) * h;
            }
        }
    }

    /// If tracer `i` met a moon's disc on its way from `from` in this step, let
    /// it splash off there and fly on for the rest of the step. The moons were
    /// at `old`. One that ended in this step is not there to be hit.
    fn splash(&mut self, i: usize, from: (Vec3, Vec3), old: &[Moon]) {
        let (dt, gm) = (self.moons.dt, self.moons.gm_central);
        if !self.r[i].is_finite() {
            return;
        }
        let mut first: Option<(f64, &Moon, &Moon)> = None;
        for new in &self.moons.list {
            let was = old.iter().find(|o| o.id == new.id).expect("same moons");
            let ends = [
                (from.0 - was.r, from.1 - was.v),
                (self.r[i] - new.r, self.v[i] - new.v),
            ];
            let at = contact(ends, dt, disc_radius(was.gm), 0.0);
            if let Some(at) = at
                && first.is_none_or(|f| at < f.0)
            {
                first = Some((at, was, new));
            }
        }
        let Some((at, was, new)) = first else { return };
        let Ok((r, v, _)) = kepler_drift(gm, from.0, from.1, at * dt) else {
            return;
        };
        let moon = on_path(was, new, dt, at);
        let normal = (r - moon.r) / (r - moon.r).norm();
        let come = v - moon.v;
        // It may start inside, where a moon was just placed or has grown. Then
        // it goes to the surface, unless it is on its way out.
        if come.dot(normal) >= 0.0 {
            return;
        }
        let r = moon.r + normal * disc_radius(was.gm);
        let out = moon.v + leave(normal, come, i as u32, self.step);
        self.hits[i] += 1;
        self.push += out - v;
        (self.r[i], self.v[i]) = match kepler_drift(gm, r, out, (1.0 - at) * dt) {
            Ok((r, v, _)) => (r, v),
            Err(_) => {
                self.failures += 1;
                (Vec3::new(f64::NAN, f64::NAN, f64::NAN), out * f64::NAN)
            }
        };
    }

    pub fn step(&mut self) -> Vec<Ended> {
        let dt = self.moons.dt;
        if self.about {
            let mut ended = Vec::new();
            let say = |_, e| ended.push(e);
            let rows = Rows::follow(&mut self.moons, 0, 1, None, near::REACH, say);
            for ((r, v), c) in self.r.iter_mut().zip(&mut self.v).zip(&mut self.near) {
                let was = r.is_finite();
                *c = c.min(near::control(r, v, &rows, 0, dt));
                self.failures += (was && !r.is_finite()) as u64;
            }
            return ended;
        }
        self.kick(0.5 * dt);
        let (before, speeds) = (self.r.clone(), self.v.clone());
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
        if self.solid {
            for i in 0..self.r.len() {
                self.splash(i, (before[i], speeds[i]), &old);
            }
        }
        self.step = self.step.wrapping_add(1);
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
    /// pass as close to each other as their discs let them.
    #[test]
    fn energy_and_momentum_hold_through_close_passes() {
        let list = vec![
            at(0, 1e-6, 0.7, 0.0),
            at(1, 1e-6, 0.73, 0.3),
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
        assert!(near < 6.0 * hill, "no close pass: {near}, hill {hill}");
        let off = (energy(&m) / start - 1.0).abs();
        assert!(off < 1e-12, "{off:e}");
    }

    #[test]
    fn touching_moons_merge_and_keep_mass_and_momentum() {
        let mut a = at(4, 1e-5, 0.7, 0.0);
        let b = at(9, 2e-5, 0.76, 0.0);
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

    /// Placed on exactly the same point they would pull with infinite force,
    /// and massless moons have discs too.
    #[test]
    fn moons_in_one_place_merge_at_once() {
        for (a, b, left) in [(1e-5, 2e-5, 1), (1e-5, 0.0, 1), (0.0, 0.0, 1)] {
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

    /// Across the ring a disc covers the moon's Hill radius for every mass that a
    /// player can set, and for two of the heaviest merged. With a smaller
    /// disc a kick that is far too large could reach particles that do not touch
    /// the moon (research/notes/heavy-moon.md).
    #[test]
    fn a_disc_is_wider_than_the_hill_radius_across_the_ring() {
        let heaviest = 3e-4;
        for k in 0..=1000 {
            let gm = 1e-7 * (2.0 * heaviest / 1e-7f64).powf(k as f64 / 1000.0);
            assert!(!outgrows_its_disc(gm), "{gm:e}");
        }
        assert!(outgrows_its_disc(3.0 * heaviest));
    }

    /// Two moons on course for each other, `aside` radii off centre.
    fn crash(aside: f64) -> Moons {
        let a = at(0, 1e-5, 0.7, 0.0);
        let mut b = at(1, 1e-5, 0.8, 0.0);
        b.r = a.r + Vec3::new(0.08, aside * MOON_DISC, 0.0);
        b.v = a.v + Vec3::new(-0.3, 0.0, 0.0);
        Moons::new(1.0, DT, vec![a, b])
    }

    /// A pair that is about to touch, one step before it merges, and when in
    /// that step.
    fn about_to_touch(aside: f64) -> (Moons, f64) {
        let mut m = crash(aside);
        for _ in 0..40 {
            let before = m.clone();
            if !m.step().is_empty() {
                return (before, m.impacts[0].at * DT);
            }
        }
        panic!("no contact");
    }

    /// They merge when the discs that are drawn touch: not before, and never
    /// after going through each other.
    #[test]
    fn moons_merge_the_moment_their_discs_touch() {
        for aside in [0.0, 0.7, 1.5] {
            let (m, touch) = about_to_touch(aside);
            assert!(touch > 0.01 * DT && touch < 0.99 * DT, "{touch}");
            let apart = |tau| {
                let list = m.ahead(tau);
                (list.len() == 2).then(|| (list[0].r - list[1].r).norm())
            };
            for k in 0..=100 {
                let tau = touch * k as f64 / 100.0 - 1e-9;
                let gap = apart(tau).unwrap() - 2.0 * MOON_DISC;
                // The path is taken as straight over 1/32 of a part.
                assert!(gap > -1e-6, "{gap:e} at {tau}");
            }
            assert!(apart(touch - 1e-6).unwrap() < 2.0 * MOON_DISC + 1e-6);
            assert_eq!(apart(touch + 1e-9), None);
        }
        // Discs that pass each other by a little do not touch.
        let mut m = crash(4.0);
        assert!((0..40).all(|_| m.step().is_empty()));
    }

    /// The merged moon starts where the pair's centre of mass is, is no
    /// smaller than either, and the drawing joins up with the next step.
    #[test]
    fn a_merger_is_drawn_without_a_jump_of_the_centre() {
        let (m, touch) = about_to_touch(0.5);
        let centre = |list: &[Moon]| {
            let gm: f64 = list.iter().map(|m| m.gm).sum();
            list.iter().fold(Vec3::ZERO, |c, m| c + m.r * (m.gm / gm))
        };
        let (a, b) = (m.ahead(touch - 1e-9), m.ahead(touch + 1e-9));
        assert!((centre(&a) - centre(&b)).norm() < 1e-8);
        assert!(disc_radius(b[0].gm) > disc_radius(a[0].gm));
        // From an impact seen on the way to the one kept after the step.
        let (seen, mut done) = (m.at(DT * 0.999_999), m.clone());
        done.step();
        assert!((seen.list[0].r - done.list[0].r).norm() < 1e-6);
        let [x, y] = [&seen, &done].map(|m| m.impacts[0]);
        assert_eq!(Impact { steps: 1, ..x }, y);
        assert!((x.age(DT, DT) - y.age(DT, 0.0)).abs() < 1e-15);
        // Several steps ahead is what those steps give.
        for _ in 0..5 {
            done.step();
        }
        assert_eq!(m.at(6.0 * DT), done);
        // Very light and very heavy moons keep the size of the limits.
        assert_eq!(disc_radius(1e-7), disc_radius(2e-7));
        assert_eq!(disc_radius(2e-4), disc_radius(4e-4));
    }

    #[test]
    fn an_impact_says_how_hard_and_how_far_off_centre() {
        let of = |aside| {
            let (mut m, _) = about_to_touch(aside);
            m.step();
            m.impacts[0]
        };
        let (head_on, graze) = (of(0.0), of(1.8));
        assert!(head_on.graze() < 0.3, "{}", head_on.graze());
        assert!(graze.graze() > 0.75, "{}", graze.graze());
        for i in [head_on, graze] {
            assert_eq!((i.id, i.into), (1, Some(0)));
            assert!((i.pos - i.r).norm() < 1e-12, "equal moons meet halfway");
            let want = 0.25e-5 * i.speed.norm2();
            assert!((i.energy / want - 1.0).abs() < 1e-12);
        }
        // They are forgotten once there is nothing left to draw.
        let (mut m, _) = about_to_touch(0.0);
        for k in 0..IMPACT_STEPS + 1 {
            m.step();
            assert_eq!(m.impacts.len(), (k < IMPACT_STEPS) as usize);
        }
    }

    /// The disc and not the centre of the moon reaches the planet's disc.
    #[test]
    fn a_moon_ends_when_its_disc_touches_the_planet() {
        let mut fall = at(0, 1e-5, 0.5, 0.0);
        fall.v = Vec3::new(-0.5, 0.3, 0.0);
        let mut m = Moons::new(1.0, DT, vec![fall]);
        let mut last = m.clone();
        while m.step().is_empty() {
            last = m.clone();
        }
        let i = m.impacts[0];
        assert_eq!((i.into, i.pos.norm()), (None, PLANET_DISC));
        let just = last.ahead(i.at * DT - 1e-7)[0].r.norm();
        assert!((just - PLANET_DISC - MOON_DISC).abs() < 1e-5, "{just}");
    }

    /// Of three moons the two that touch first merge first.
    #[test]
    fn contacts_are_taken_in_the_order_they_happen() {
        let (m, _) = about_to_touch(0.0);
        let [a, b] = [m.list[0], m.list[1]];
        let gap = (b.r - a.r).norm() - 2.0 * MOON_DISC;
        // Listed first, but reaching the second moon later.
        let mut late = a;
        late.id = 2;
        late.r = b.r + (b.r - a.r) * ((2.0 * MOON_DISC + 1.5 * gap) / (b.r - a.r).norm());
        late.v = b.v + (b.v - a.v);
        let mut three = Moons::new(1.0, DT, vec![late, a, b]);
        for _ in 0..20 {
            three.step();
        }
        let who: Vec<_> = three.impacts.iter().map(|i| (i.id, i.into)).collect();
        assert_eq!(who, [(1, Some(0)), (2, Some(0))]);
        assert_eq!(three.list.len(), 1);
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

    /// A solid moon that is set down in the ring loses none of the tracers it
    /// covers, however heavy it is. As a point it threw out some of them in the
    /// first step.
    #[test]
    fn a_solid_moon_keeps_what_it_is_set_down_on() {
        let (h, sc) = Header::ring_scenario(3, 200_000).unwrap();
        for gm in [1e-5, 3e-4] {
            let m = &sc.state.massive;
            let moon = at(0, gm, 0.7, 0.0);
            let all = MoonTracers::from_tracers(
                Moons::new(1.0, h.dt, vec![moon]),
                &sc.state.tracers,
                (m.pos[0], m.vel[0]),
            );
            let near = |r: &Vec3| (*r - moon.r).norm() < 1.5 * disc_radius(gm);
            let some = all.r.iter().zip(&all.v).filter(|(r, _)| near(r));
            let (r, v): (Vec<_>, Vec<_>) = some.map(|(r, v)| (*r, *v)).unzip();
            let lost = |solid| {
                let mut t = MoonTracers::new(all.moons.clone(), r.clone(), v.clone());
                t.solid = solid;
                (0..40).for_each(|_| assert!(t.step().is_empty()));
                let gone =
                    |(r, v): (&Vec3, &Vec3)| !r.is_finite() || 0.5 * v.norm2() > 1.0 / r.norm();
                t.r.iter().zip(&t.v).filter(|&x| gone(x)).count()
            };
            println!("{gm:e}: {} there, a point loses {}", r.len(), lost(false));
            assert_eq!(lost(true), 0);
            assert!(r.len() > 300 && lost(false) > 0);
        }
    }

    /// A ring with a moon thrown through it. No tracer goes through the moon,
    /// no hit gives energy seen from it, and steps of a quarter the length hit
    /// as many tracers and push them as hard.
    #[test]
    fn a_thrown_solid_moon_sweeps_a_lane() {
        let run = |finer: u32| {
            let (h, sc) = Header::ring_scenario(12, 20_000).unwrap();
            let mut moon = at(0, 1e-5, 0.95, 0.0);
            moon.v += moon.r * -0.3;
            let moons = Moons::new(1.0, h.dt / finer as f64, vec![moon]);
            let m = &sc.state.massive;
            let planet = (m.pos[0], m.vel[0]);
            let mut t = MoonTracers::from_tracers(moons, &sc.state.tracers, planet);
            t.solid = true;
            for _ in 0..12 * finer {
                let hits = t.hits.clone();
                assert!(t.step().is_empty());
                let m = t.moons.list[0];
                for (i, r) in t.r.iter().enumerate() {
                    let d = (*r - m.r).norm();
                    // A step ends just outside or, pulled back, very near it.
                    assert!(d > 0.9 * MOON_DISC || t.hits[i] > hits[i], "{i} at {d}");
                }
            }
            let some = t.hits.iter().filter(|&&n| n > 0).count();
            let up = t.r.iter().map(|r| r.z.abs()).fold(0.0, f64::max);
            (some as f64, t.push, up)
        };
        let ((a, push, up), (b, finer, _)) = (run(1), run(4));
        println!("{a} and {b} tracers hit, pushes {push:?} and {finer:?}, highest {up}");
        assert!(a > 150.0 && (a / b - 1.0).abs() < 0.03, "{a} {b}");
        assert!((push - finer).norm() < 0.05 * push.norm());
        assert!((0.02..0.3).contains(&up), "{up}");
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
