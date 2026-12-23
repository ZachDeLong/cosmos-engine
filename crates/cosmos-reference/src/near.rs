//! Steps about a moon (ADR-046, docs/NEAR-MOON.md): how the ring is stepped in
//! a run in which a moon has been moved or others have joined it.
//!
//! The ring's method follows an exact orbit about the planet and adds the moon
//! as a kick. Close to the moon that kick is huge, and tracers fly out of the
//! ring that really stay. So a step that brings a tracer near a moon is taken
//! the other way round: an exact orbit about the moon ([`single::about_moon`]),
//! with the planet's tide and the other moons as the kick.
//!
//! [`Tracer`] does in f32 on the CPU what the kernel does on the GPU
//! (`cosmos-gpu/src/near.rs`), with the arithmetic of `wh_polar` for every
//! other step. The last bits differ, because the card rounds sines and
//! divisions its own way. [`control`] does it in f64 with the f64 method for
//! the other steps.

use crate::comparison::closest_approach;
use crate::kepler::kepler_drift;
use crate::moons::{Ended, Moon, Moons};
use crate::wh::TwoBody;
use cosmos_core::{Vec3, detmath};

/// A step is taken about a moon if the tracer would come within this many Hill
/// radii of it, going straight on.
pub const REACH: f64 = 1.0;

/// Farther out than this, a tracer that is unbound from the planet is lost.
/// Closer in a moon may still bring it back, so it is followed.
pub const GONE: f32 = 2.0;

/// Equal parts of a step about a moon: [`MOST_PARTS`] if a moon heavier than
/// this comes closer to the planet than half the ring's scale, where the tide
/// changes faster. Otherwise one is enough.
const HEAVY: f64 = 1.5e-4;
pub const MOST_PARTS: usize = 4;

fn parts_for(gm: f64, near: f64, gm_central: f64) -> usize {
    if gm > HEAVY * gm_central && near < 0.5 {
        MOST_PARTS
    } else {
        1
    }
}

/// In how many parts a step about one of these moons is taken now.
pub fn parts(moons: &[Moon], gm_central: f64) -> usize {
    let one = |m: &Moon| {
        let near = m.orbit(gm_central).map_or(0.0, |(a, e)| a * (1.0 - e));
        parts_for(m.gm, near, gm_central)
    };
    moons.iter().map(one).max().unwrap_or(1)
}

/// The same for the one moon on its exact orbit.
pub fn orbit_parts(p: &TwoBody) -> usize {
    parts_for(p.gm_secondary, p.orbit.a * (1.0 - p.orbit.e), p.gm_central)
}

/// The most [`parts`] can say for these moons before one is changed. Moons that
/// merge add up.
pub fn most_parts(moons: &Moons) -> usize {
    let all: f64 = moons.list.iter().map(|m| m.gm).sum();
    parts_for(all, 0.0, moons.gm_central)
}

type S = [f32; 2];

/// Motion about a point of mass 1 (G = 1) for any kind of orbit, in one float
/// type.
///
/// Everything is measured from the closest point, in the universal variable x
/// with dx = dt / r. There the time since the closest point is q x + e G₃(x),
/// two terms of one sign, so no digits cancel however deep or fast the pass
/// is. With g₀, g₁ = G₀, G₁ at x/2:
/// r = q + 2 e g₁², r·v = 2 e g₀ g₁, tan(half the angle) = (1 + e) g₁ / (L g₀).
macro_rules! about {
    ($mod:ident, $t:ident, $terms:expr, $small:expr, $done:expr) => {
        pub mod $mod {
            use std::$t::consts::PI;

            /// Newton steps at most; about three are needed.
            pub const MOST: u32 = 12;

            /// Where a pass ends.
            #[derive(Clone, Copy, Debug, PartialEq)]
            pub struct End {
                pub s: [$t; 2],
                pub w: [$t; 2],
                /// Closest distance on the way.
                pub near: $t,
                pub steps: u32,
            }

            /// G₀ and G₁ at x/2, and G₃ at x: for a bound orbit of energy
            /// -alpha/2, cos(y x/2), sin(y x/2)/y and (x - sin(y x)/y)/alpha
            /// with y² = alpha.
            fn stumpff(alpha: $t, x: $t) -> ($t, $t, $t) {
                let z = 0.25 * alpha * x * x;
                if z.abs() < 0.3 {
                    let (mut a, mut b, mut c) = (1.0, 1.0, 1.0);
                    for n in (1..=$terms).rev() {
                        let n = (2 * n) as $t;
                        a = 1.0 - a * z / ((n - 1.0) * n);
                        b = 1.0 - b * z / (n * (n + 1.0));
                        c = 1.0 - c * 4.0 * z / ((n + 2.0) * (n + 3.0));
                    }
                    return (a, 0.5 * x * b, x * x * x / 6.0 * c);
                }
                let y = alpha.abs().sqrt();
                let (g0, g1) = if alpha > 0.0 {
                    let (s, c) = (0.5 * y * x).sin_cos();
                    (c, s / y)
                } else {
                    let up = (0.5 * y * x).exp();
                    let down = 1.0 / up;
                    (0.5 * (up + down), 0.5 * (up - down) / y)
                };
                (g0, g1, (x - 2.0 * g0 * g1) / alpha)
            }

            /// From position `s` and velocity `w`, a time `h` later. `None` if
            /// the tracer sits exactly on the moon.
            pub fn about_moon(s: [$t; 2], w: [$t; 2], h: $t) -> Option<End> {
                let r0 = (s[0] * s[0] + s[1] * s[1]).sqrt();
                let sigma = s[0] * w[0] + s[1] * w[1];
                let l = s[0] * w[1] - s[1] * w[0];
                let alpha = 2.0 / r0 - (w[0] * w[0] + w[1] * w[1]);
                let y = alpha.abs().sqrt();

                // The orbit: eccentricity and closest distance.
                let ec = 1.0 - alpha * r0;
                let e = if alpha > 0.0 {
                    (ec * ec + alpha * sigma * sigma).sqrt().max(1e-12)
                } else {
                    (1.0 - alpha * l * l).sqrt()
                };
                let q = l * l / (1.0 + e);

                // Where the tracer is on it, and the time since the closest point.
                let (g0, g1) = if ec >= 0.0 {
                    let g0 = (0.5 + 0.5 * ec / e).sqrt();
                    (g0, 0.5 * sigma / (e * g0))
                } else {
                    let g1 = (0.5 * (e - ec) / (e * alpha)).sqrt();
                    (0.5 * sigma.abs() / (e * g1), g1.copysign(sigma))
                };
                let z = alpha * g1 * g1;
                let x0 = if z.abs() < $small {
                    let far = 105.0 / 3456.0 + z * (945.0 / 42240.0 + z * (10395.0 / 599040.0));
                    let c = 1.0 / 6.0 + z * (3.0 / 40.0 + z * (15.0 / 336.0 + z * far));
                    2.0 * g1 * (1.0 + z * c)
                } else if alpha > 0.0 {
                    2.0 * (y * g1).atan2(g0) / y
                } else {
                    (2.0 * (y * g1.abs() + g0).ln() / y).copysign(g1)
                };
                let t0 = q * x0 + e * stumpff(alpha, x0).2;
                let t1 = t0 + h;
                let mut t = t1;
                if alpha > 0.0 {
                    let turn = 2.0 * PI / (alpha * y);
                    t -= turn * (t / turn).round();
                }

                // Solve q x + e G₃(x) = |t| from above, where Newton's rule only
                // comes down. Each bound leaves out something positive.
                let late = t.abs();
                let mut x = if alpha > 0.0 {
                    let cube = (late / (0.1013 * e)).powf(1.0 / 3.0);
                    cube.min(PI / y).min((alpha * y * late + e) / y)
                } else {
                    let cube = (6.0 * late / e).powf(1.0 / 3.0);
                    let far = y * cube;
                    if far > 1.0 {
                        let v = (y * y * y * late + far) / e;
                        cube.min((v + (v * v + 1.0).sqrt()).ln() / y)
                    } else {
                        cube
                    }
                };
                if late < x * q {
                    x = late / q;
                }
                let (mut a, mut b) = (1.0, 0.0);
                let mut steps = 0;
                while steps < MOST {
                    steps += 1;
                    let g3;
                    (a, b, g3) = stumpff(alpha, x);
                    let d = (q * x + e * g3 - late) / (q + 2.0 * e * b * b);
                    // Close enough to correct to first order.
                    let far = d * y > $done || d > $done * x;
                    if !far {
                        (a, b) = (a + 0.5 * d * alpha * b, b - 0.5 * d * a);
                        break;
                    }
                    x -= d;
                }
                let b = b.copysign(t);

                // Turn by the angle between the two places, and set the speeds.
                let r1 = q + 2.0 * e * b * b;
                let (c0, s0) = (l * g0, (1.0 + e) * g1);
                let (c1, s1) = (l * a, (1.0 + e) * b);
                let (p, m) = (c1 * c0 + s1 * s0, s1 * c0 - c1 * s0);
                let k = 1.0 / p.abs().max(m.abs());
                let (p, m) = (p * k, m * k);
                let n = 1.0 / (p * p + m * m);
                let (c, sn) = ((p * p - m * m) * n, 2.0 * p * m * n);
                let (ux, uy) = (s[0] / r0, s[1] / r0);
                let (ux, uy) = (c * ux - sn * uy, sn * ux + c * uy);
                let (out, round) = (2.0 * e * a * b / r1, l / r1);
                let end = End {
                    s: [ux * r1, uy * r1],
                    w: [ux * out - uy * round, uy * out + ux * round],
                    near: if t0 < 0.0 && t1 > 0.0 { q } else { r0.min(r1) },
                    steps,
                };
                (end.s[0] + end.s[1] + end.w[0] + end.w[1])
                    .is_finite()
                    .then_some(end)
            }
        }
    };
}

about!(single, f32, 5, 0.06, 2e-4);
about!(double, f64, 10, 0.002, 1e-8);

/// A moon at one moment, as a kernel gets it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Row {
    pub r: S,
    pub v: S,
    pub gm: f32,
    /// G m / |r|³.
    pub ind: f32,
    /// 1 / (marking distance)².
    pub mark: f32,
    /// (The distance within which steps are taken about it)².
    pub reach: f32,
}

impl Row {
    /// `limit`: the marking distance; `reach` in Hill radii. A moon without mass
    /// is skipped.
    pub fn new(m: &Moon, limit: f64, reach: f64) -> Self {
        let r = [m.r.x as f32, m.r.y as f32];
        let v = [m.v.x as f32, m.v.y as f32];
        if m.gm <= 0.0 {
            // Where it is still matters if it ended in the step before.
            return Self {
                r,
                v,
                ..Self::default()
            };
        }
        let d = m.r.norm();
        let near = reach * detmath::cbrt(m.gm / 3.0) * d;
        Self {
            r,
            v,
            gm: m.gm as f32,
            ind: (m.gm / (d * d * d)) as f32,
            mark: (1.0 / (limit * limit)) as f32,
            reach: (near * near) as f32,
        }
    }

    /// As the kernel reads it.
    pub fn words(&self) -> [f32; 8] {
        let Self { r, v, .. } = self;
        [
            r[0], r[1], self.gm, self.ind, self.mark, v[0], v[1], self.reach,
        ]
    }
}

/// The moons at every part of every step from `first` on, and at the end of the
/// last: `count` for each moment, and room for `parts` moments a step.
///
/// How many parts a step has depends only on the moons at its start. So it is
/// the same however many steps are followed at once, live and in a replay.
#[derive(Clone, Debug)]
pub struct Rows {
    pub first: u64,
    pub count: usize,
    pub parts: usize,
    pub rows: Vec<Row>,
    /// The same in f64, with each moon's marking distance.
    exact: Vec<(Moon, f64)>,
    /// The parts of each step.
    own: Vec<usize>,
}

/// A moon that is there no longer goes on alone, without mass, to where it
/// would be `tau` later. A tracer whose step about it has begun ends there.
fn alone(m: &Moon, gm_central: f64, dt: f64, tau: f64) -> Moon {
    let there = Moons::new(gm_central, dt, vec![*m]).ahead(tau);
    let r = m.r + m.v * tau;
    let there = there.first().copied().unwrap_or(Moon { r, ..*m });
    Moon { gm: 0.0, ..there }
}

impl Rows {
    fn new(first: u64, count: usize, parts: usize) -> Self {
        Self {
            first,
            count,
            parts,
            rows: Vec::new(),
            exact: Vec::new(),
            own: Vec::new(),
        }
    }

    fn put(&mut self, m: Moon, limit: f64, reach: f64) {
        self.rows.push(Row::new(&m, limit, reach));
        self.exact.push((m, limit));
    }

    /// Fill the room of a step that has `own` parts. A kernel sees by the mass
    /// that there is nothing here.
    fn fill(&mut self, own: usize) {
        self.own.push(own);
        let all = self.own.len() * self.parts * self.count;
        let gm = -1.0;
        self.rows.resize(
            all,
            Row {
                gm: gm as f32,
                ..Row::default()
            },
        );
        let (r, v) = (Vec3::ZERO, Vec3::ZERO);
        self.exact.resize(all, (Moon { id: 0, gm, r, v }, 1.0));
    }

    /// `steps` steps of several moons, which are moved. A moon that ends keeps
    /// its place without mass, and counts until the end of its step. `parts`:
    /// of every step, or `None` for what [`parts`] says of each.
    pub fn follow(
        moons: &mut Moons,
        first: u64,
        steps: u64,
        parts: Option<usize>,
        reach: f64,
        mut ended: impl FnMut(u64, Ended),
    ) -> Self {
        let (gm, dt) = (moons.gm_central, moons.dt);
        let room = parts.unwrap_or_else(|| most_parts(moons));
        let mut slots = moons.list.clone();
        let mut rows = Self::new(first, slots.len(), room);
        for k in 0..=steps {
            for m in &slots {
                rows.put(*m, m.mark_radius(gm), reach);
            }
            if k == steps {
                break;
            }
            let own = parts.unwrap_or_else(|| self::parts(&moons.list, gm));
            for part in 1..own {
                let tau = dt * part as f64 / own as f64;
                let then = moons.ahead(tau);
                for s in slots.clone() {
                    let there = then.iter().find(|m| m.id == s.id);
                    let m = there.copied().unwrap_or_else(|| alone(&s, gm, dt, tau));
                    rows.put(m, m.mark_radius(gm), reach);
                }
            }
            rows.fill(own);
            for e in moons.step() {
                ended(first + k + 1, e);
            }
            for s in &mut slots {
                match moons.get(s.id) {
                    Some(m) => *s = *m,
                    None if s.gm > 0.0 => *s = alone(s, gm, dt, dt),
                    None => {}
                }
            }
        }
        rows
    }

    /// The same for one moon on its exact orbit, with one marking distance.
    pub fn orbit(
        orbit: &TwoBody,
        limit: f64,
        dt: f64,
        first: u64,
        steps: u64,
        parts: Option<usize>,
        reach: f64,
    ) -> Self {
        let parts = parts.unwrap_or_else(|| orbit_parts(orbit));
        let mut rows = Self::new(first, 1, parts);
        for i in 0..=steps * parts as u64 {
            let t = (first as f64 + i as f64 / parts as f64) * dt;
            rows.put(Moon::first(orbit, t).expect("bound moon"), limit, reach);
        }
        rows.own = vec![parts; steps as usize];
        rows
    }

    /// The moons of the first step at a moment `tau` within it, for drawing, given
    /// those that are there then: each in the place that it has in every row. One
    /// that has ended by then goes on alone until the step is over.
    pub fn within(&self, then: &[Moon], gm_central: f64, dt: f64, tau: f64) -> Vec<Moon> {
        let slots = self.exact[..self.count].iter();
        let one = |(m, _): &(Moon, f64)| {
            let there = then.iter().find(|t| t.id == m.id).copied();
            there.unwrap_or_else(|| alone(m, gm_central, dt, tau))
        };
        slots.map(one).collect()
    }

    /// In how many parts step `step` is taken about a moon.
    fn own(&self, step: u64) -> usize {
        self.own[(step - self.first) as usize]
    }

    /// Where the moons are at `part` of step `step`, in `rows` and `exact`.
    fn place(&self, step: u64, part: usize) -> std::ops::Range<usize> {
        let k = (step - self.first) as usize;
        let part = match self.own.get(k) {
            // The end of a step is where the next one starts.
            Some(&own) if part == own => self.parts,
            _ => part,
        };
        let i = (k * self.parts + part) * self.count;
        i..i + self.count
    }

    fn at(&self, step: u64, part: usize) -> &[Row] {
        &self.rows[self.place(step, part)]
    }
}

/// What pulls at `r`, relative to the planet, besides the planet: the moons,
/// each less what it does to the planet itself.
fn pulls(moons: &[(Moon, f64)], r: Vec3) -> Vec3 {
    let mut all = Vec3::ZERO;
    for (m, _) in moons.iter().filter(|m| m.0.gm > 0.0) {
        let (d, q) = (m.r - r, m.r);
        all += (d / (d.norm2() * d.norm()) - q / (q.norm2() * q.norm())) * m.gm;
    }
    all
}

/// Motion about a mass `gm` for a time `h`, and the closest distance on the way.
fn about_mass(gm: f64, r: Vec3, v: Vec3, h: f64) -> Option<(Vec3, Vec3, f64)> {
    let root = gm.sqrt();
    let end = double::about_moon([r.x, r.y], [v.x / root, v.y / root], h * root)?;
    let [x, y] = end.w.map(|w| w * root);
    let to = Vec3::new(end.s[0], end.s[1], 0.0);
    Some((to, Vec3::new(x, y, 0.0), end.near))
}

/// One step of a tracer in f64, about a moon if it would come near one: the
/// numerical control for the kernels, with the f64 method for other steps.
/// Position and velocity are relative to the planet, whose mass is 1. Returns
/// the smallest distance to a moon on the way, in marking distances. A tracer
/// that is lost gets NaN.
pub fn control(r: &mut Vec3, v: &mut Vec3, rows: &Rows, step: u64, dt: f64) -> f64 {
    let at = |step, part| &rows.exact[rows.place(step, part)];
    let (from, to) = (at(step, 0), at(step + 1, 0));
    let (r0, mut near) = (*r, f64::INFINITY);
    let mut best = f64::INFINITY;
    let mut about = None;
    for (j, (m, _)) in from.iter().enumerate().filter(|(_, m)| m.0.gm > 0.0) {
        let (d, d2) = (m.r - *r, (m.r - *r).norm2());
        let reach = REACH * detmath::cbrt(m.gm / 3.0) * m.r.norm();
        if d2 < best && closest_approach(d, d + (m.v - *v) * dt) < reach {
            (best, about) = (d2, Some(j));
        }
    }
    let end = if let Some(j) = about {
        let own = rows.own(step);
        let h = dt / own as f64;
        // The planet and the other moons, less what they do to this one.
        let tide = |part: usize, s: Vec3| {
            let all = at(step, part);
            let q = all[j].0.r;
            let others: Vec<_> = (0..all.len()).filter(|&i| i != j).map(|i| all[i]).collect();
            let planet = |x: Vec3| x * (-1.0 / (x.norm2() * x.norm()));
            planet(s + q) - planet(q) + pulls(&others, s + q) - pulls(&others, q)
        };
        let ((m, limit), end) = (from[j], to[j].0);
        let (mut s, mut w) = (*r - m.r, *v - m.v);
        let mut ok = true;
        for part in 0..own {
            w += tide(part, s) * (0.5 * h);
            let Some((s1, w1, d)) = about_mass(m.gm, s, w, h) else {
                ok = false;
                break;
            };
            near = near.min(d / limit);
            s = s1;
            w = w1 + tide(part + 1, s) * (0.5 * h);
        }
        ok.then_some((s + end.r, w + end.v))
    } else {
        let v0 = *v + pulls(from, *r) * (0.5 * dt);
        let solved = kepler_drift(1.0, *r, v0, dt).ok().map(|x| (x.0, x.1));
        let close = r.norm() < GONE as f64;
        let bound = 0.5 * v0.norm2() < 1.0 / r.norm();
        let other = || about_mass(1.0, *r, v0, dt).map(|x| (x.0, x.1));
        let end = solved.or_else(|| (close || bound).then(other).flatten());
        end.map(|(r, v)| (r, v + pulls(to, r) * (0.5 * dt)))
    };
    let nan = Vec3::new(f64::NAN, f64::NAN, f64::NAN);
    (*r, *v) = end
        .filter(|e| e.0.is_finite() && e.1.is_finite())
        .unwrap_or((nan, nan));
    for ((o, _), (m, limit)) in from.iter().zip(to).filter(|(_, m)| m.0.gm > 0.0) {
        near = near.min(closest_approach(o.r - r0, m.r - *r) / limit);
    }
    near
}

/// How a tracer is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    In,
    /// Unbound from the planet at the start of a step about it.
    Escaped,
    /// A solver did not come to an end.
    Failed,
}

/// Which float type the orbit about a moon is worked out in. The rest is f32.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    /// Never: the engine as it is.
    Off,
    Single,
    Double,
}

/// One tracer in the engine's compact layout.
#[derive(Clone, Copy, Debug)]
pub struct Tracer {
    pub dr: f32,
    pub u: f32,
    pub w: f32,
    pub ph: f32,
    pub r0: f32,
    pub vc: f32,
    pub h: f32,
    pub turn0: u32,
    pub rate: u32,
    /// Smallest (distance / marking distance)² to any moon.
    pub near: f32,
    pub fate: Fate,
    /// Parts of steps taken about a moon.
    pub about: u32,
    /// Newton steps in them.
    pub solves: u32,
}

const TURN24: f32 = std::f32::consts::TAU / 16_777_216.0;

fn turn_angle(base: u32) -> f32 {
    (base.wrapping_add(2_147_483_648) >> 8) as f32 * TURN24 - std::f32::consts::PI
}

/// Smallest distance², on the straight line from `a` to `b`, to the origin.
fn closest2(a: S, b: S) -> f32 {
    let e = [b[0] - a[0], b[1] - a[1]];
    let l2 = e[0] * e[0] + e[1] * e[1];
    let mut s = 0.0;
    if l2 > 0.0 {
        s = (-(a[0] * e[0] + a[1] * e[1]) / l2).clamp(0.0, 1.0);
    }
    let c = [a[0] + s * e[0], a[1] + s * e[1]];
    c[0] * c[0] + c[1] * c[1]
}

/// `gm` d / |d|³.
fn pull(gm: f32, d: S) -> S {
    let d2 = d[0] * d[0] + d[1] * d[1];
    let g = gm / (d2 * d2.sqrt());
    [d[0] * g, d[1] * g]
}

/// What pulls a tracer at `s` from moon `j` away from that moon's own path:
/// the planet, and the other moons.
fn tide(moons: &[Row], j: usize, s: S) -> S {
    let q = moons[j].r;
    let (a, b) = (pull(1.0, [s[0] + q[0], s[1] + q[1]]), pull(1.0, q));
    let mut out = [b[0] - a[0], b[1] - a[1]];
    for (i, o) in moons.iter().enumerate() {
        if i != j && o.gm > 0.0 {
            let d = [o.r[0] - q[0], o.r[1] - q[1]];
            let (a, b) = (pull(o.gm, [d[0] - s[0], d[1] - s[1]]), pull(o.gm, d));
            out = [out[0] + (a[0] - b[0]), out[1] + (a[1] - b[1])];
        }
    }
    out
}

impl Tracer {
    /// On a circular orbit at `r`, with steps of `dt`.
    pub fn circular(r: [f64; 2], dt: f64) -> Self {
        let turn = |angle: f64| {
            let t = angle / std::f64::consts::TAU;
            (((t - t.floor()) * 4_294_967_296.0).round() as u64 % 4_294_967_296) as u32
        };
        let r0 = r[0].hypot(r[1]);
        let vc = (1.0 / r0).sqrt();
        let h = dt * vc / r0;
        Self {
            dr: 0.0,
            u: 0.0,
            w: 0.0,
            ph: 0.0,
            r0: r0 as f32,
            vc: vc as f32,
            h: h as f32,
            turn0: turn(r[1].atan2(r[0])),
            rate: turn(h),
            near: f32::MAX,
            fate: Fate::In,
            about: 0,
            solves: 0,
        }
    }

    fn clock(&self, k: u64) -> f32 {
        turn_angle(self.turn0.wrapping_add((k as u32).wrapping_mul(self.rate)))
    }

    /// Position and velocity relative to the planet at step `k`.
    pub fn state(&self, k: u64) -> ([f64; 2], [f64; 2]) {
        let (s, c) = ((self.clock(k) + self.ph) as f64).sin_cos();
        let r = self.r0 as f64 * (1.0 + self.dr as f64);
        let vc = self.vc as f64;
        let (vr, vt) = (vc * self.u as f64, vc * (1.0 + self.w as f64));
        ([r * c, r * s], [vr * c - vt * s, vr * s + vt * c])
    }

    /// Steps `k0` to `k1` in one batch of time step `dt`.
    pub fn advance(&mut self, moons: &Rows, k0: u64, k1: u64, dt: f64, how: About) {
        if self.fate != Fate::In || k1 == k0 {
            return;
        }
        let dt = dt as f32;
        // Cosine, sine and distance now, and the pull of all moons.
        let place = |t: &Self, k: u64| {
            let (s, c) = (t.clock(k) + t.ph).sin_cos();
            (c, s, t.r0 * (1.0 + t.dr))
        };
        let all = |rows: &[Row], (c, s, rr): (f32, f32, f32)| {
            let mut a = [0.0f32; 2];
            for m in rows.iter().filter(|m| m.gm > 0.0) {
                let g = pull(m.gm, [m.r[0] - rr * c, m.r[1] - rr * s]);
                a[0] += g[0] - m.r[0] * m.ind;
                a[1] += g[1] - m.r[1] * m.ind;
            }
            a
        };
        let kick = |t: &mut Self, a: S, (c, s, _): (f32, f32, f32), hk: f32| {
            t.u += (a[0] * c + a[1] * s) * hk;
            t.w += (a[1] * c - a[0] * s) * hk;
        };
        let half = 0.5 * dt / self.vc;

        let mut at = place(self, k0);
        let mut a = all(moons.at(k0, 0), at);
        for m in moons.at(k0, 0).iter().filter(|m| m.gm > 0.0) {
            let d = [m.r[0] - at.2 * at.0, m.r[1] - at.2 * at.1];
            self.near = self.near.min((d[0] * d[0] + d[1] * d[1]) * m.mark);
        }
        let mut close = self.wanted(moons.at(k0, 0), at, dt, how);
        if close.is_none() {
            kick(self, a, at, half);
        }
        for k in k0..k1 {
            let was = at;
            match close {
                Some(j) => self.about(moons, j, k, at, dt, how),
                None => self.drift(k, at, dt, how),
            }
            if self.fate != Fate::In {
                self.dr = f32::NAN;
                return;
            }
            at = place(self, k + 1);
            let (old, now) = (moons.at(k, 0), moons.at(k + 1, 0));
            a = all(now, at);
            for (o, m) in old.iter().zip(now).filter(|(_, m)| m.gm > 0.0) {
                let from = [o.r[0] - was.2 * was.0, o.r[1] - was.2 * was.1];
                let to = [m.r[0] - at.2 * at.0, m.r[1] - at.2 * at.1];
                self.near = self.near.min(closest2(from, to) * m.mark);
            }
            // The next step is about a moon if this kick would be too large.
            let closing = close.is_none();
            close = None;
            if k + 1 < k1 {
                close = self.wanted(now, at, dt, how);
            }
            // The closing half of this step and the opening half of the next,
            // each only if that step is about the planet.
            let opening = k + 1 < k1 && close.is_none();
            let hk = match (closing, opening) {
                (true, true) => dt / self.vc,
                (false, false) => continue,
                _ => half,
            };
            kick(self, a, at, hk);
        }
    }

    /// The moon to take the next step about: the nearest of those that the
    /// tracer would come within reach of, going straight on.
    fn wanted(&self, moons: &[Row], at: (f32, f32, f32), dt: f32, how: About) -> Option<usize> {
        if how == About::Off {
            return None;
        }
        let (c, s, rr) = at;
        let (u, w) = (self.vc * self.u, self.vc * (1.0 + self.w));
        let v = [u * c - w * s, u * s + w * c];
        let (mut best, mut out) = (f32::MAX, None);
        for (j, m) in moons.iter().enumerate().filter(|(_, m)| m.gm > 0.0) {
            let d = [m.r[0] - rr * c, m.r[1] - rr * s];
            let e = [(m.v[0] - v[0]) * dt, (m.v[1] - v[1]) * dt];
            let d2 = d[0] * d[0] + d[1] * d[1];
            let l2 = e[0] * e[0] + e[1] * e[1];
            let b = -(d[0] * e[0] + d[1] * e[1]);
            // Within reach now, at the end, or in between.
            let near = d2 < m.reach
                || d2 - 2.0 * b + l2 < m.reach
                || (b > 0.0 && b < l2 && (d2 - m.reach) * l2 < b * b);
            if near && d2 < best {
                (best, out) = (d2, Some(j));
            }
        }
        out
    }

    /// One whole step about moon `j`, from a state with no kick outstanding to
    /// another.
    fn about(&mut self, rows: &Rows, j: usize, k: u64, at: (f32, f32, f32), dt: f32, how: About) {
        let (c, s, rr) = at;
        let (u, w) = (self.vc * self.u, self.vc * (1.0 + self.w));
        let m = rows.at(k, 0)[j];
        let root = m.gm.sqrt();
        let own = rows.own(k);
        let h = dt / own as f32;
        let mut p = [rr * c - m.r[0], rr * s - m.r[1]];
        let mut x = [u * c - w * s - m.v[0], u * s + w * c - m.v[1]];
        let kick = |x: S, g: S| [x[0] + g[0] * (0.5 * h), x[1] + g[1] * (0.5 * h)];
        let mut g = tide(rows.at(k, 0), j, p);
        for part in 1..=own {
            x = kick(x, g);
            let y = [x[0] / root, x[1] / root];
            let end = match how {
                About::Double => {
                    let wide = |a: S| a.map(|x| x as f64);
                    let e = double::about_moon(wide(p), wide(y), h as f64 * root as f64);
                    e.map(|e| single::End {
                        s: e.s.map(|x| x as f32),
                        w: e.w.map(|x| x as f32),
                        near: e.near as f32,
                        steps: e.steps,
                    })
                }
                _ => single::about_moon(p, y, h * root),
            };
            let Some(end) = end else {
                self.fate = Fate::Failed;
                return;
            };
            self.about += 1;
            self.solves += end.steps;
            self.near = self.near.min(end.near * end.near * m.mark);
            p = end.s;
            g = tide(rows.at(k, part), j, p);
            x = kick([end.w[0] * root, end.w[1] * root], g);
        }
        let m = rows.at(k + 1, 0)[j];
        let r = [p[0] + m.r[0], p[1] + m.r[1]];
        self.set(k + 1, r, [x[0] + m.v[0], x[1] + m.v[1]]);
    }

    /// Take position `r` and velocity `v` relative to the planet at step `k`.
    fn set(&mut self, k: u64, r: S, v: S) {
        let d = (r[0] * r[0] + r[1] * r[1]).sqrt();
        let n = [r[0] / d, r[1] / d];
        self.dr = d / self.r0 - 1.0;
        self.u = (v[0] * n[0] + v[1] * n[1]) / self.vc;
        self.w = (v[1] * n[0] - v[0] * n[1]) / self.vc - 1.0;
        let (s, c) = self.clock(k).sin_cos();
        self.ph = (n[1] * c - n[0] * s).atan2(n[0] * c + n[1] * s);
    }

    /// `wh_polar`'s step about the planet, without the kicks. Where it gives up,
    /// the other solver goes on: it takes any orbit.
    fn drift(&mut self, k: u64, at: (f32, f32, f32), dt: f32, how: About) {
        let (dr, u, w, h) = (self.dr, self.u, self.w, self.h);
        let r1 = 1.0 + dr;
        let dv = 2.0 * w + w * w + u * u;
        let di = -2.0 * dr / r1 - dv;
        let ia = 1.0 + di;
        let root = ia.sqrt();
        let (ec, es) = (dr + r1 * dv, r1 * u * root);
        let dm = h * (di * root + di / (root + 1.0));
        let mut dz = dm;
        let mut found = false;
        for _ in 0..if ia > 0.0 { 16 } else { 0 } {
            let (sn, cs) = (h + dz).sin_cos();
            let delta = (dz - dm - ec * sn + es * (1.0 - cs)) / (1.0 - ec * cs + es * sn);
            dz -= delta;
            found = delta.abs() <= 4.0 * f32::EPSILON * (1.0 + dz.abs());
            if found {
                break;
            }
        }
        if !found {
            let (c, s, rr) = at;
            let (u, w) = (self.vc * u, self.vc * (1.0 + w));
            let v = [u * c - w * s, u * s + w * c];
            let follow = how != About::Off && (ia > 0.0 || rr < GONE);
            match single::about_moon([rr * c, rr * s], v, dt).filter(|_| follow) {
                Some(e) => self.set(k + 1, e.s, e.w),
                None if ia > 0.0 => self.fate = Fate::Failed,
                None => self.fate = Fate::Escaped,
            }
            return;
        }
        let (sn, cs) = (h + dz).sin_cos();
        let (ec2, es2) = (ec * cs - es * sn, ec * sn + es * cs);
        let rp = (-ec2 - di) / ia;
        self.u = es2 / ((1.0 + rp) * root);
        self.w = (dr + r1 * w - rp) / (1.0 + rp);
        let kk = 1.0 + (1.0 - ec * ec - es * es).sqrt();
        let corr = 2.0 * ((es2 / (kk - ec2)).atan() - (es / (kk - ec)).atan());
        self.dr = rp;
        self.ph += dz + corr;
        if !(self.dr.is_finite() && self.u.is_finite() && self.w.is_finite() && self.ph.is_finite())
        {
            self.fate = Fate::Failed;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_core::rng::Rng;
    use cosmos_core::scenario::TAU;

    /// A pass as a tracer near a moon of mass `m` could have it, in units in
    /// which the moon's mass is 1: place, velocity and time.
    fn pass(g: &mut Rng) -> ([f64; 2], [f64; 2], f64) {
        let log = |g: &mut Rng, lo: f64, hi: f64| (g.range(lo.ln(), hi.ln())).exp();
        let m = log(g, 1e-7, 3e-4);
        let hill = (m / 3.0f64).cbrt();
        let r = hill * log(g, 1e-4, 5.0);
        let (a, b) = (g.range(0.0, 6.3), g.range(0.0, 6.3));
        // From rest to well past the speed of falling from far away.
        let fall = (2.0 * m / r).sqrt();
        let v = g.range(0.0, 1.5) * fall + g.range(0.0, 0.6) * (g.uniform() < 0.7) as u32 as f64;
        let root = m.sqrt();
        let h = root * g.range(0.02, 0.17);
        (
            [r * a.cos(), r * a.sin()],
            [v * b.cos() / root, v * b.sin() / root],
            h,
        )
    }

    fn off(a: [f64; 2], b: [f64; 2]) -> f64 {
        (a[0] - b[0]).hypot(a[1] - b[1])
    }

    const DT: f64 = 0.16;

    /// A moon let go at its farthest point, at `turn` turns.
    fn moon(id: u32, gm: f64, a: f64, e: f64, turn: f64) -> Moon {
        let (s, c) = (turn * TAU).sin_cos();
        let far = a * (1.0 + e);
        let mut m = Moon::circular(id, gm, Vec3::new(far * c, far * s, 0.0), 1.0);
        m.v = m.v * (1.0 - e).sqrt();
        m
    }

    /// Tracers on circular orbits all over the ring.
    fn ring(n: usize, seed: u64) -> Vec<[f64; 2]> {
        let mut g = Rng::new(seed);
        let one = |_| {
            let r = g.range(0.55 * 0.55, 0.85 * 0.85).sqrt();
            let (s, c) = g.range(0.0, TAU).sin_cos();
            [r * c, r * s]
        };
        (0..n).map(one).collect()
    }

    /// In how many parts a step is taken depends on the moons at its start and
    /// not on how many steps are followed at once. A replay follows many. Two
    /// moons merge here to one that needs more parts, and another comes close to
    /// the planet and leaves again.
    #[test]
    fn the_parts_of_a_step_do_not_depend_on_the_batch() {
        let merging = vec![
            moon(0, 1e-4, 0.49, 0.0, 0.0),
            moon(1, 1e-4, 0.52, 0.0, 0.06),
        ];
        let swinging = vec![
            moon(0, 2e-4, 0.62, 0.194, 0.0),
            moon(1, 3e-4, 0.85, 0.1, 0.4),
        ];
        for (list, name) in [(merging, "merging"), (swinging, "swinging")] {
            let start = Moons::new(1.0, DT, list);
            assert_eq!(most_parts(&start), MOST_PARTS);
            let steps = 400;
            let whole = {
                let mut m = start.clone();
                Rows::follow(&mut m, 0, steps, None, REACH, |_, _| {})
            };
            let kinds: std::collections::BTreeSet<_> = whole.own.iter().collect();
            assert_eq!(kinds.len(), 2, "{name}: both kinds of step");
            let tracers: Vec<Tracer> = ring(300, 4)
                .iter()
                .map(|r| Tracer::circular(*r, DT))
                .collect();
            let (mut a, mut b) = (tracers.clone(), tracers);
            let mut m = start.clone();
            for k in 0..steps {
                let one = Rows::follow(&mut m, k, 1, None, REACH, |_, _| {});
                for (a, b) in a.iter_mut().zip(&mut b) {
                    a.advance(&one, k, k + 1, DT, About::Single);
                    b.advance(&whole, k, k + 1, DT, About::Single);
                }
            }
            let bits = |t: &Tracer| [t.dr, t.u, t.w, t.ph, t.near].map(f32::to_bits);
            assert!(a.iter().zip(&b).all(|(a, b)| bits(a) == bits(b)), "{name}");
        }
    }

    /// A tracer whose step about a moon is on its way when that moon merges goes
    /// on from where it is.
    #[test]
    fn a_tracer_survives_the_end_of_the_moon_it_goes_about() {
        let list = vec![moon(0, 1e-5, 0.7, 0.0, 0.0), moon(1, 1e-5, 0.735, 0.0, 0.1)];
        let mut m = Moons::new(1.0, DT, list);
        let mut end = None;
        let mut k = 0;
        while end.is_none() {
            let before = m.clone();
            let rows = Rows::follow(&mut m, k, 1, None, REACH, |_, e| end = Some(e));
            if let Some(e) = &end {
                let gone = *before.get(e.id).unwrap();
                for turn in 0..16 {
                    // At rest half a Hill radius from the moon that ends.
                    let (s, c) = (turn as f64 / 16.0 * TAU).sin_cos();
                    let d = 0.5 * (1e-5f64 / 3.0).cbrt() * 0.7;
                    let (mut r, mut v) = (gone.r + Vec3::new(c * d, s * d, 0.0), gone.v);
                    control(&mut r, &mut v, &rows, k, DT);
                    let other = m.list[0];
                    // Near what is left, at about its speed.
                    let (off, slip) = ((r - other.r).norm(), (v - other.v).norm());
                    assert!(off < 0.04 && slip < 0.15, "{turn}: {off} {slip}");
                }
            }
            k += 1;
            assert!(k < 200, "they merge at step 31");
        }
    }

    /// The f64 control and the f32 method agree tracer by tracer until a close
    /// pass has made the rounding large, and on what is lost.
    #[test]
    fn the_control_agrees_with_f32() {
        let start = ring(4000, 9);
        let mut m = Moons::new(1.0, DT, vec![moon(0, 1e-5, 0.7, 0.1, 0.0)]);
        let steps = 780;
        let rows = Rows::follow(&mut m, 0, steps, None, REACH, |_, _| {});
        let (mut near, mut lost, mut off) = (0, [0; 2], Vec::new());
        for p in start {
            let mut t = Tracer::circular(p, DT);
            t.advance(&rows, 0, steps, DT, About::Single);
            let d = p[0].hypot(p[1]);
            let s = d.powf(-1.5);
            let mut r = Vec3::new(p[0], p[1], 0.0);
            let mut v = Vec3::new(-p[1] * s, p[0] * s, 0.0);
            let mut c = f64::INFINITY;
            for k in 0..steps {
                c = c.min(control(&mut r, &mut v, &rows, k, DT));
            }
            near += (t.near < 1.0) as usize;
            lost[0] += (t.fate != Fate::In) as usize;
            lost[1] += !r.is_finite() as usize;
            if t.near > 1.0 && c > 1.0 {
                let (q, _) = t.state(steps);
                off.push((q[0] - r.x).hypot(q[1] - r.y));
            }
        }
        off.sort_by(f64::total_cmp);
        let most = off[off.len() * 99 / 100];
        println!("{near} came close, lost {lost:?}, 99% of the others within {most:.1e}");
        assert!(near > 1000 && off.len() > 500);
        assert_eq!(lost, [0, 0]);
        assert!(most < 1e-3);
    }

    #[test]
    fn double_agrees_with_the_library_and_with_itself() {
        let mut g = Rng::new(5);
        let mut errors = [vec![], vec![], vec![]];
        for _ in 0..200_000 {
            let (s, w, h) = pass(&mut g);
            let one = double::about_moon(s, w, h).unwrap();
            let size = one.s[0].hypot(one.s[1]).max(s[0].hypot(s[1]));
            // Two parts make a whole, and going back returns.
            let half = double::about_moon(s, w, 0.3 * h).unwrap();
            let two = double::about_moon(half.s, half.w, 0.7 * h).unwrap();
            let back = double::about_moon(one.s, one.w, -h).unwrap();
            errors[0].push(off(two.s, one.s) / size);
            errors[1].push(off(back.s, s) / size);
            let v = |a: [f64; 2]| Vec3::new(a[0], a[1], 0.0);
            if let Ok((r, _, _)) = kepler_drift(1.0, v(s), v(w), h) {
                errors[2].push(off([r.x, r.y], one.s) / size);
            }
        }
        // Stopping almost on the moon loses digits whatever the method does, so
        // not the very last.
        for (e, what) in errors.iter_mut().zip(["in parts", "back", "library"]) {
            e.sort_by(f64::total_cmp);
            let p = |x: f64| e[((e.len() - 1) as f64 * x) as usize];
            println!(
                "{what}: {} passes, median {:.0e}, 99.9% {:.0e}",
                e.len(),
                p(0.5),
                p(0.999)
            );
            assert!(e.len() > 20_000 && p(0.5) < 1e-12 && p(0.999) < 1e-9);
        }
    }

    /// S1 of the note, on fewer passes; `--ignored` runs all ten million.
    fn single_never_fails(n: usize) {
        let mut g = Rng::new(6);
        let (mut most, mut steps) = (0, 0u64);
        let mut errors = Vec::new();
        for i in 0..n {
            let (s, w, h) = pass(&mut g);
            let one = |a: [f64; 2]| a.map(|x| x as f32);
            let (s, w, h) = (one(s), one(w), h as f32);
            let e = single::about_moon(s, w, h).unwrap_or_else(|| panic!("{s:?} {w:?} {h}"));
            most = most.max(e.steps);
            steps += e.steps as u64;
            assert!(e.steps < single::MOST, "{s:?} {w:?} {h}");
            if i % 10 == 0 {
                let wide = |a: [f32; 2]| a.map(|x| x as f64);
                let (s, w, h) = (wide(s), wide(w), h as f64);
                let t = double::about_moon(s, w, h).unwrap();
                let size = t.s[0].hypot(t.s[1]).max(s[0].hypot(s[1]));
                // How far apart the exact answers for neighbouring f32 inputs are.
                let mut spread = 6e-8 * size;
                for (a, b) in [(1.0 + 6e-8, 1.0), (1.0, 1.0 + 6e-8)] {
                    let near = double::about_moon([s[0] * a, s[1]], [w[0], w[1] * b], h).unwrap();
                    spread = spread.max(off(near.s, t.s));
                }
                errors.push(off(wide(e.s), t.s) / spread);
            }
        }
        errors.sort_by(f64::total_cmp);
        let p = |x: f64| errors[((errors.len() - 1) as f64 * x) as usize];
        println!(
            "Newton steps: {:.2} on average, {most} at most; error in units of what rounding the \
             input does: median {:.1}, 99% {:.0}, 99.9% {:.0}, most {:.0}",
            steps as f64 / n as f64,
            p(0.5),
            p(0.99),
            p(0.999),
            p(1.0)
        );
        assert!(p(0.99) < 100.0);
    }

    #[test]
    fn single_never_fails_on_random_passes() {
        single_never_fails(300_000);
    }

    #[test]
    #[ignore = "ten million passes"]
    fn single_never_fails_on_ten_million_passes() {
        single_never_fails(10_000_000);
    }

    #[test]
    fn edges() {
        for s in [[0.01f32, 0.0], [0.0, -0.3]] {
            // Falling straight in and out again, at rest, and a circle.
            for w in [[-20.0f32, 0.0], [0.0, 0.0], [0.0, 10.0], [0.0, 14.142_136]] {
                for h in [1e-7f32, 1e-4, 1e-2, 0.5] {
                    let e = single::about_moon(s, w, h).expect("a place");
                    let r0 = s[0].hypot(s[1]);
                    let (r1, energy) = (e.s[0].hypot(e.s[1]), |s: S, w: S| {
                        0.5 * (w[0] * w[0] + w[1] * w[1]) - 1.0 / s[0].hypot(s[1])
                    });
                    let (a, b) = (energy(s, w), energy(e.s, e.w));
                    assert!(
                        (a - b).abs() < 1e-3 / r0.min(r1),
                        "{s:?} {w:?} {h}: {a} {b}"
                    );
                }
            }
        }
        assert!(single::about_moon([0.0, 0.0], [1.0, 0.0], 0.1).is_none());
    }
}
