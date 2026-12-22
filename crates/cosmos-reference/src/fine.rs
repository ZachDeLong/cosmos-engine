//! A tracer near several moons, followed as closely as f64 allows: the reference
//! that the steps about the moons ([`crate::near`]) are measured against
//! (research/notes/near-moon.md, EXP-055).
//!
//! It shares nothing with them but the moons' own path. Störmer's rule,
//! extrapolated to order 16, with steps that are a share of the shortest time
//! scale of the present state. Halving that share says how far to trust it.

use crate::moons::{MAX_MOONS, Moon};
use cosmos_core::Vec3;

type P = [f64; 2];

fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn norm(a: P) -> f64 {
    dot(a, a).sqrt()
}
/// a + b s
fn add(a: P, b: P, s: f64) -> P {
    [a[0] + b[0] * s, a[1] + b[1] * s]
}
fn sub(a: P, b: P) -> P {
    add(a, b, -1.0)
}
fn flat(v: Vec3) -> P {
    [v.x, v.y]
}

/// Columns of the extrapolation: order 16.
const COLUMNS: usize = 8;
/// The moons relative to the planet, and last the tracer relative to one moon.
type Each = [P; MAX_MOONS + 1];

struct System<'a> {
    moons: &'a [Moon],
    /// The moon the tracer is measured from.
    base: usize,
}

impl System<'_> {
    fn force(&self, y: &Each) -> Each {
        let n = self.moons.len();
        let pull = |d: P, gm: f64| {
            let d2 = dot(d, d);
            let g = gm / (d2 * d2.sqrt());
            [d[0] * g, d[1] * g]
        };
        let mut a = [[0.0; 2]; MAX_MOONS + 1];
        let mut planet = [0.0; 2];
        for i in 0..n {
            planet = add(planet, pull(y[i], self.moons[i].gm), 1.0);
            a[i] = pull(y[i], -1.0);
        }
        for i in 0..n {
            a[i] = sub(a[i], planet);
            for j in 0..n {
                if i != j && self.moons[j].gm > 0.0 {
                    a[i] = add(a[i], pull(sub(y[j], y[i]), self.moons[j].gm), 1.0);
                }
            }
        }
        let (s, q) = (y[MAX_MOONS], y[self.base]);
        let mut t = add(
            pull(s, -self.moons[self.base].gm),
            pull(add(s, q, 1.0), -1.0),
            1.0,
        );
        t = add(t, pull(q, 1.0), 1.0);
        for i in (0..n).filter(|&i| i != self.base && self.moons[i].gm > 0.0) {
            let d = sub(y[i], q);
            t = add(
                t,
                sub(pull(sub(d, s), self.moons[i].gm), pull(d, self.moons[i].gm)),
                1.0,
            );
        }
        a[MAX_MOONS] = t;
        a
    }

    /// Störmer's rule with 1 to [`COLUMNS`] substeps, extrapolated to zero substep.
    fn step(&self, y: &Each, v: &Each, h: f64) -> (Each, Each) {
        let a0 = self.force(y);
        let used: Vec<usize> = (0..self.moons.len()).chain([MAX_MOONS]).collect();
        let mut table = [([[0.0; 2]; MAX_MOONS + 1], [[0.0; 2]; MAX_MOONS + 1]); COLUMNS];
        for j in 0..COLUMNS {
            let n = (j + 1) as f64;
            let s = h / n;
            let (mut x, mut d) = (*y, *v);
            for &i in &used {
                d[i] = add([0.0; 2], add(v[i], a0[i], 0.5 * s), s);
                x[i] = add(x[i], d[i], 1.0);
            }
            for _ in 1..=j {
                let a = self.force(&x);
                for &i in &used {
                    d[i] = add(d[i], a[i], s * s);
                    x[i] = add(x[i], d[i], 1.0);
                }
            }
            let a = self.force(&x);
            for &i in &used {
                d[i] = add([d[i][0] / s, d[i][1] / s], a[i], 0.5 * s);
            }
            table[j] = (x, d);
            // Neville's rule in the square of the substep.
            for l in (0..j).rev() {
                let ratio = (n / (l + 1) as f64).powi(2) - 1.0;
                let (up, old) = (table[l + 1], table[l]);
                for &i in &used {
                    table[l].0[i] = add(up.0[i], sub(up.0[i], old.0[i]), 1.0 / ratio);
                    table[l].1[i] = add(up.1[i], sub(up.1[i], old.1[i]), 1.0 / ratio);
                }
            }
        }
        table[0]
    }

    /// The shortest time scale: to orbit the planet, or to orbit or cross a moon.
    fn scale(&self, y: &Each, v: &Each) -> f64 {
        let q = y[self.base];
        let (s, w) = (y[MAX_MOONS], v[MAX_MOONS]);
        let meet = |d: P, v: P, gm: f64| {
            let d2 = dot(d, d);
            (d2 * d2.sqrt() / gm).min(d2 / dot(v, v))
        };
        let mut t2 = norm(add(s, q, 1.0)).powi(3);
        for (i, m) in self.moons.iter().enumerate().filter(|(_, m)| m.gm > 0.0) {
            t2 = t2.min(norm(y[i]).powi(3));
            let d = add(s, sub(q, y[i]), 1.0);
            t2 = t2.min(meet(d, add(w, sub(v[self.base], v[i]), 1.0), m.gm));
            for (k, o) in self.moons.iter().enumerate().skip(i + 1) {
                if o.gm > 0.0 {
                    t2 = t2.min(meet(sub(y[k], y[i]), sub(v[k], v[i]), m.gm + o.gm));
                }
            }
        }
        t2.sqrt()
    }
}

/// Smallest distance to the origin on the segment a-b, squared.
fn closest2(a: P, b: P) -> f64 {
    let e = sub(b, a);
    let s = (-dot(a, e) / dot(e, e).max(1e-300)).clamp(0.0, 1.0);
    let c = add(a, e, s);
    dot(c, c)
}

/// A tracer after a step, relative to the planet.
#[derive(Clone, Copy, Debug)]
pub struct State {
    pub r: P,
    pub v: P,
    /// Smallest (distance / marking distance)² to any moon so far.
    pub near: f64,
}

/// Follow a tracer that starts at `r` with velocity `v`, relative to the planet,
/// and say how it is after each of the engine's steps in `outs`, which go up.
/// `moons`: at the start of every step, after any change made there; one without
/// mass is skipped. They start each step there and move by themselves within it.
pub fn follow(
    (mut r, mut v): (P, P),
    moons: &[Vec<Moon>],
    outs: &[u64],
    share: f64,
    dt: f64,
) -> Vec<State> {
    let mut found = vec![];
    let mut near = f64::INFINITY;
    for (k, moons) in moons.iter().enumerate().take(outs[outs.len() - 1] as usize) {
        let marks: Vec<f64> = moons.iter().map(|m| m.mark_radius(1.0).powi(-2)).collect();
        let (mut y, mut u): (Each, Each) = Default::default();
        for (i, m) in moons.iter().enumerate() {
            (y[i], u[i]) = (flat(m.r), flat(m.v));
        }
        let mut sys = System { moons, base: 0 };
        (y[MAX_MOONS], u[MAX_MOONS]) = (sub(r, y[0]), sub(v, u[0]));
        let mut now = 0.0;
        while now < dt {
            // Measure from the moon that pulls hardest.
            let (q, uq) = (y[sys.base], u[sys.base]);
            let to = |i: usize| add(y[MAX_MOONS], sub(q, y[i]), 1.0);
            let force = |i: usize| moons[i].gm / dot(to(i), to(i));
            let best = (0..moons.len()).max_by(|&a, &b| force(a).total_cmp(&force(b)));
            let best = best.unwrap_or(0);
            if best != sys.base {
                y[MAX_MOONS] = to(best);
                u[MAX_MOONS] = add(u[MAX_MOONS], sub(uq, u[best]), 1.0);
                sys.base = best;
            }
            let mut h = share * sys.scale(&y, &u);
            let last = now + h >= dt;
            if last {
                h = dt - now;
            }
            let (y1, u1) = sys.step(&y, &u, h);
            for i in (0..moons.len()).filter(|&i| moons[i].gm > 0.0) {
                let from = add(y[MAX_MOONS], sub(y[sys.base], y[i]), 1.0);
                let to = add(y1[MAX_MOONS], sub(y1[sys.base], y1[i]), 1.0);
                near = near.min(closest2(from, to) * marks[i]);
            }
            (y, u) = (y1, u1);
            now = if last { dt } else { now + h };
        }
        r = add(y[MAX_MOONS], y[sys.base], 1.0);
        v = add(u[MAX_MOONS], u[sys.base], 1.0);
        if outs.contains(&(k as u64 + 1)) {
            found.push(State { r, v, near });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kepler::kepler_drift;
    use crate::moons::Moons;

    const DT: f64 = 0.16;

    fn path(mass: f64, steps: usize) -> Vec<Vec<Moon>> {
        let moon = Moon::circular(0, mass, Vec3::new(0.7, 0.0, 0.0), 1.0);
        let mut m = Moons::new(1.0, DT, vec![moon]);
        let mut all = vec![m.list.clone()];
        for _ in 0..steps {
            m.step();
            all.push(m.list.clone());
        }
        all
    }

    /// Without a moon's pull it is an orbit about the planet, and a pass at a
    /// tenth of a Hill radius does not depend on the step.
    #[test]
    fn an_orbit_and_a_close_pass() {
        let (r, v) = ([0.0, 0.62], [-1.3, 0.1]);
        let far = follow((r, v), &path(0.0, 40), &[7, 40], 0.25, DT);
        let up = |a: P| Vec3::new(a[0], a[1], 0.0);
        for (s, k) in far.iter().zip([7.0, 40.0]) {
            let (want, speed, _) = kepler_drift(1.0, up(r), up(v), k * DT).unwrap();
            let off = (up(s.r) - want).norm() + (up(s.v) - speed).norm();
            assert!(off < 1e-10, "{off}");
        }

        let mass = 1e-5;
        let hill = (mass / 3.0f64).cbrt() * 0.7;
        let start = (
            [0.7 + 0.1 * hill, 0.0],
            [0.05, (1.0 / 0.7f64).sqrt() + 0.05],
        );
        let moons = path(mass, 20);
        let [a, b] = [0.25, 0.12].map(|share| follow(start, &moons, &[20], share, DT)[0]);
        assert!(
            a.near < 1e-2 && (a.r[0] - b.r[0]).hypot(a.r[1] - b.r[1]) < 1e-9,
            "{a:?} {b:?}"
        );
    }
}
