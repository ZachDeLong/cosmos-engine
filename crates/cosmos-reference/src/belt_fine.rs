//! An asteroid among planets, followed as closely as f64 allows: the reference
//! for [`crate::belt`]. It shares nothing with it but the planets' own path.
//!
//! `fine.rs` of claude/near-moon, in space: Störmer's rule extrapolated to order
//! 16, with steps that are a share of the shortest time scale of the present
//! state. Halving that share says how far to trust it.

use crate::moons::{MAX_MOONS, Moon};
use cosmos_core::Vec3;

const COLUMNS: usize = 8;
/// The bodies relative to the Sun, and last the asteroid relative to one of
/// them.
type Each = [Vec3; MAX_MOONS + 1];

struct System<'a> {
    all: &'a [Moon],
    /// The body the asteroid is measured from.
    base: usize,
}

fn pull(d: Vec3, gm: f64) -> Vec3 {
    let d2 = d.norm2();
    d * (gm / (d2 * d2.sqrt()))
}

impl System<'_> {
    fn force(&self, y: &Each) -> Each {
        let n = self.all.len();
        let mut a = [Vec3::ZERO; MAX_MOONS + 1];
        let mut sun = Vec3::ZERO;
        for i in 0..n {
            sun += pull(y[i], self.all[i].gm);
            a[i] = pull(y[i], -1.0);
        }
        for i in 0..n {
            a[i] -= sun;
            for j in (0..n).filter(|&j| j != i) {
                a[i] += pull(y[j] - y[i], self.all[j].gm);
            }
        }
        let (s, q) = (y[MAX_MOONS], y[self.base]);
        let mut t = pull(s, -self.all[self.base].gm) + (pull(q, 1.0) - pull(s + q, 1.0));
        for i in (0..n).filter(|&i| i != self.base) {
            let d = y[i] - q;
            t += pull(d - s, self.all[i].gm) - pull(d, self.all[i].gm);
        }
        a[MAX_MOONS] = t;
        a
    }

    fn step(&self, y: &Each, v: &Each, h: f64) -> (Each, Each) {
        let a0 = self.force(y);
        let used: Vec<usize> = (0..self.all.len()).chain([MAX_MOONS]).collect();
        let mut table = [([Vec3::ZERO; MAX_MOONS + 1], [Vec3::ZERO; MAX_MOONS + 1]); COLUMNS];
        for j in 0..COLUMNS {
            let n = (j + 1) as f64;
            let s = h / n;
            let (mut x, mut d) = (*y, *v);
            for &i in &used {
                d[i] = (v[i] + a0[i] * (0.5 * s)) * s;
                x[i] += d[i];
            }
            for _ in 1..=j {
                let a = self.force(&x);
                for &i in &used {
                    d[i] += a[i] * (s * s);
                    x[i] += d[i];
                }
            }
            let a = self.force(&x);
            for &i in &used {
                d[i] = d[i] / s + a[i] * (0.5 * s);
            }
            table[j] = (x, d);
            for l in (0..j).rev() {
                let ratio = 1.0 / ((n / (l + 1) as f64).powi(2) - 1.0);
                let (up, old) = (table[l + 1], table[l]);
                for &i in &used {
                    table[l].0[i] = up.0[i] + (up.0[i] - old.0[i]) * ratio;
                    table[l].1[i] = up.1[i] + (up.1[i] - old.1[i]) * ratio;
                }
            }
        }
        table[0]
    }

    /// The shortest time scale: to orbit the Sun, or to orbit or cross a body.
    fn scale(&self, y: &Each, v: &Each) -> f64 {
        let q = y[self.base];
        let (s, w) = (y[MAX_MOONS], v[MAX_MOONS]);
        let meet = |d: Vec3, v: Vec3, gm: f64| {
            let d2 = d.norm2();
            (d2 * d2.sqrt() / gm).min(d2 / v.norm2())
        };
        let mut t2 = (s + q).norm().powi(3);
        for (i, m) in self.all.iter().enumerate() {
            t2 = t2.min(y[i].norm().powi(3));
            t2 = t2.min(meet(s + q - y[i], w + v[self.base] - v[i], m.gm));
            for (k, o) in self.all.iter().enumerate().skip(i + 1) {
                t2 = t2.min(meet(y[k] - y[i], v[k] - v[i], m.gm + o.gm));
            }
        }
        t2.sqrt()
    }
}

/// Follow an asteroid that starts at `r` with speed `v` from the Sun through
/// the steps of `path`: how long each is, and the bodies at its start. They
/// start each step there and move by themselves within it. Returns where it is
/// at the start of each step in `outs`, which go up; the last may be the end.
pub fn follow(
    (mut r, mut v): (Vec3, Vec3),
    path: &[(f64, Vec<Moon>)],
    outs: &[usize],
    share: f64,
) -> Vec<(Vec3, Vec3)> {
    let mut found = vec![];
    let last = outs[outs.len() - 1];
    for (k, (dt, all)) in path.iter().enumerate() {
        if outs.contains(&k) {
            found.push((r, v));
        }
        if k == last {
            break;
        }
        let mut y = [Vec3::ZERO; MAX_MOONS + 1];
        let mut u = y;
        for (i, m) in all.iter().enumerate() {
            (y[i], u[i]) = (m.r, m.v);
        }
        let mut sys = System { all, base: 0 };
        (y[MAX_MOONS], u[MAX_MOONS]) = (r - y[0], v - u[0]);
        let mut now = 0.0;
        while now < *dt {
            // Measure from the body that pulls hardest.
            let (q, uq) = (y[sys.base], u[sys.base]);
            let force = |i: usize| all[i].gm / (y[MAX_MOONS] + q - y[i]).norm2();
            let best = (0..all.len()).max_by(|&a, &b| force(a).total_cmp(&force(b)));
            let best = best.unwrap_or(0);
            if best != sys.base {
                y[MAX_MOONS] += q - y[best];
                u[MAX_MOONS] += uq - u[best];
                sys.base = best;
            }
            let mut h = share * sys.scale(&y, &u);
            let end = now + h >= *dt;
            if end {
                h = dt - now;
            }
            (y, u) = sys.step(&y, &u, h);
            now = if end { *dt } else { now + h };
        }
        r = y[MAX_MOONS] + y[sys.base];
        v = u[MAX_MOONS] + u[sys.base];
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::belt::{Heavies, JUPITER, ellipse};
    use crate::kepler::kepler_drift;

    /// Without a pull it is an orbit about the Sun, and a close pass does not
    /// depend on the step.
    #[test]
    fn an_orbit_and_a_close_pass() {
        let (r, v) = ellipse(1.0, 0.6, 0.2, [0.2, 1.0, 2.0, 3.0]);
        let path = |gm: f64| {
            let (r, v) = ellipse(1.0 + gm, 0.7, 0.3, [0.02, 1.0, 0.0, 3.0]);
            Heavies::new(vec![Moon { id: 0, gm, r, v }]).follow(40)
        };
        let light = path(1e-20);
        let end = follow((r, v), &light, &[40], 0.25)[0];
        let t: f64 = light[..40].iter().map(|x| x.0).sum();
        let want = kepler_drift(1.0, r, v, t).unwrap();
        assert!((end.0 - want.0).norm() + (end.1 - want.1).norm() < 1e-10);

        let heavy = path(JUPITER);
        let m = heavy[0].1[0];
        let near = (
            m.r + Vec3::new(0.0, 0.004, 0.003),
            m.v + Vec3::new(0.3, 0.0, 0.1),
        );
        let [a, b] = [0.25, 0.12].map(|share| follow(near, &heavy, &[40], share)[0]);
        assert!((a.0 - b.0).norm() < 1e-9, "{a:?} {b:?}");
    }
}
