//! Bring an orbit from one day to another with the planets' pull (ADR-057).
//!
//! The Sun's part is exact, by Kepler's equation in universal variables; the
//! eight planets pull at the ends of each step, half of it before and half
//! after, from where JPL's table has them ([`crate::planets`]). A step is as
//! short as [`Carrier`] was told, and cut finer for an asteroid that passes near
//! a planet or runs fast near the Sun.
//!
//! Only `+ - * /`, square roots and [`cosmos_core::detmath`]: every platform
//! gives the same bits, because a run's start is made this way
//! ([`crate::known`]). Units are those of [`crate::belt`].

use crate::planets::{pulling, unit_days};
use cosmos_core::Vec3;

/// A step is cut into so many parts at most, a power of two.
const FINE: usize = 64;
/// How large the error of a step may be, as a share of the Sun's pull: the
/// square of the step over how fast a planet's pull changes, times how strong
/// it is. By trial, see the note: half as much changes no place by 100 km.
const FINE_ENOUGH: f64 = 1e-5;
/// Kepler's equation is given up after so many rounds. It takes three to six.
const ROUNDS: usize = 80;

#[derive(Clone, Copy)]
struct Planet {
    r: Vec3,
    v: Vec3,
    gm: f64,
    /// G m / |r|³.
    ind: f64,
}

/// Where the planets are on the way from one day to another.
pub struct Carrier {
    /// Units of time in a step, less than 0 on the way back.
    h: f64,
    steps: usize,
    /// At every [`FINE`]th of a step.
    rows: Vec<[Planet; 8]>,
}

/// (1 - z/12 (1 - z/30 …)) / 2 and so on: the functions c₀ to c₃ of Stumpff.
fn stumpff(z: f64) -> [f64; 4] {
    let (mut z, mut halved) = (z, 0);
    while z.abs() > 0.1 && halved < 40 {
        z *= 0.25;
        halved += 1;
    }
    let row = |c: &[f64]| c.iter().rev().fold(1.0, |sum, c| 1.0 - z / c * sum);
    let mut c3 = row(&[20.0, 42.0, 72.0, 110.0, 156.0, 210.0]) / 6.0;
    let mut c2 = row(&[12.0, 30.0, 56.0, 90.0, 132.0, 182.0]) / 2.0;
    let mut c1 = 1.0 - z * c3;
    let mut c0 = 1.0 - z * c2;
    for _ in 0..halved {
        c3 = (c2 + c0 * c3) * 0.25;
        c2 = c1 * c1 * 0.5;
        c1 *= c0;
        c0 = 2.0 * c0 * c0 - 1.0;
    }
    [c0, c1, c2, c3]
}

/// Along the orbit about the Sun for a time `t`. `None` if it goes through the
/// Sun or the numbers are none.
pub fn along(r: Vec3, v: Vec3, t: f64) -> Option<(Vec3, Vec3)> {
    if t < 0.0 {
        let (r, v) = along(r, v * -1.0, -t)?;
        return Some((r, v * -1.0));
    }
    let r0 = r.norm();
    let (sigma, v2) = (r.dot(v), v.dot(v));
    let alpha = 2.0 / r0 - v2;
    // How near it comes at most, and time runs no slower along the way.
    let turn = r.cross(v);
    let l2 = turn.dot(turn);
    let least = l2 / (1.0 + (1.0 - alpha * l2).max(0.0).sqrt());
    if !(least > 1e-12 && t.is_finite() && r0.is_finite()) {
        return None;
    }
    let (mut lo, mut hi) = (0.0, t / least);
    let (mut s, mut last) = ((t / r0).min(hi), f64::INFINITY);
    for _ in 0..ROUNDS {
        let [c0, c1, c2, c3] = stumpff(alpha * s * s);
        let (g1, g2, g3) = (s * c1, s * s * c2, s * s * s * c3);
        let late = r0 * g1 + sigma * g2 + g3 - t;
        let far = r0 * c0 + sigma * g1 + g2;
        if late > 0.0 {
            hi = s;
        } else {
            lo = s;
        }
        let by = late / far;
        // As near as it gets, and also where rounding keeps it from there.
        if by.abs() <= 1e-15 * s || by.abs() <= 1e-12 * s && by.abs() >= last {
            let (f, g) = (1.0 - g2 / r0, t - g3);
            let (df, dg) = (-g1 / (r0 * far), 1.0 - g2 / far);
            return Some((r * f + v * g, r * df + v * dg));
        }
        last = by.abs();
        // Newton's rule where it stays between the two, or half way.
        let next = s - by;
        s = if next > lo && next < hi {
            next
        } else {
            0.5 * (lo + hi)
        };
    }
    None
}

/// What the planets do to the speed at `r` in a unit of time, less what they do
/// to the Sun.
fn pull(planets: &[Planet; 8], r: Vec3) -> Vec3 {
    let mut a = Vec3::ZERO;
    for p in planets {
        let d = p.r - r;
        let d2 = d.dot(d);
        a += d * (p.gm / (d2 * d2.sqrt())) - p.r * p.ind;
    }
    a
}

/// In how many parts to take a step of `h` from here.
fn parts(planets: &[Planet; 8], r: Vec3, v: Vec3, h: f64) -> usize {
    let r2 = r.dot(r);
    let mut worst = 0.0f64;
    for p in planets {
        let (d, w) = (p.r - r, (p.v - v) * h);
        // As near as it comes on the way, going straight on.
        let (d2, w2, b) = (d.dot(d), w.dot(w), -d.dot(w));
        let nearer = match b {
            b if b <= 0.0 => 0.0,
            b if b >= w2 => 2.0 * b - w2,
            b => b * b / w2,
        };
        let near = (d2 - nearer).max(1e-10);
        worst = worst.max(w2 / near * p.gm * r2 / near);
        // How fast the pull changes because the asteroid goes round the Sun.
        worst = worst.max(v.dot(v) * h * h / r2 * p.gm * r2 / near);
    }
    let mut n = 1;
    while n < FINE && worst > FINE_ENOUGH * (n * n) as f64 {
        n *= 2;
    }
    n
}

impl Carrier {
    /// From the day `from` to the day `to`, both Julian dates, in steps of at
    /// most `days`.
    pub fn new(from: f64, to: f64, days: f64) -> Self {
        let steps = ((to - from).abs() / days).ceil() as usize;
        let fine = (steps * FINE).max(1) as f64;
        let row = |k: usize| {
            let day = from + (to - from) * k as f64 / fine;
            pulling(day).map(|(r, v, gm)| {
                let d = r.norm();
                let ind = gm / (d * d * d);
                Planet { r, v, gm, ind }
            })
        };
        Self {
            h: (to - from) / unit_days() / steps.max(1) as f64,
            steps,
            rows: (0..=steps * FINE).map(row).collect(),
        }
    }

    /// Place and speed at the end of the way. `None` if it falls into the Sun.
    pub fn carry(&self, r: Vec3, v: Vec3) -> Option<(Vec3, Vec3)> {
        let (mut r, mut v) = (r, v);
        for k in 0..self.steps {
            let at = k * FINE;
            let n = parts(&self.rows[at], r, v, self.h);
            let (h, by) = (self.h / n as f64, FINE / n);
            v += pull(&self.rows[at], r) * (0.5 * h);
            for i in 1..=n {
                (r, v) = along(r, v, h)?;
                let share = if i == n { 0.5 } else { 1.0 };
                v += pull(&self.rows[at + i * by], r) * (share * h);
            }
        }
        Some((r, v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::belt::{AU, ellipse};
    use crate::mpcorb::{Line, day_of, read};
    use crate::planets::UNIT_KM;
    use cosmos_core::rng::Rng;
    use std::f64::consts::TAU;

    /// 23 December 2026.
    fn day() -> f64 {
        day_of(2026, 12, 23).unwrap()
    }

    /// Lines of the Minor Planet Center's file of 22 December 2026, and where
    /// JPL Horizons has the same asteroids on the 23rd, in au from the Sun along
    /// the ecliptic of J2000, asked on that day.
    const KNOWN: [(&[u8], [f64; 3]); 4] = [
        (
            b"00001    3.34  0.15 K2669 274.41935   73.29420   80.24863   10.58803  0.0796923  0.21430445   2.7655526  0 E2026-SD4  7376 127 1801-2026 0.82 M-v 30k MPCORBFIT  4000      (1) Ceres              20260922",
            [-0.5904340605403738, 2.539779720434615, 0.1891622816680379],
        ),
        (
            b"00004    3.25  0.15 K2669  81.19019  151.46856  103.70135    7.14393  0.0902037  0.27161836   2.3613660  0 E2026-U73  7672 113 1821-2026 0.84 M-p 18k MPCORBFIT  4000      (4) Vesta              20261023",
            [2.004089999511305, 1.50026103460286, -0.2885675845508361],
        ),
        (
            b"00433   10.39  0.15 K2669  62.51145  178.91814  304.26797   10.82855  0.2228780  0.55970463   1.4582437  0 E2026-TG8 18065  59 1893-2026 0.61 M-v 3Ek MPCORBFIT  1804    (433) Eros               20260919",
            [0.8520069954045284, -1.564213741705321, -0.03378705613790232],
        ),
        (
            b"99942   19.00  0.15 K2669 175.33041  126.67957  203.89365    3.34100  0.1911492  1.11263811   0.9223592  0 E2026-T09  9417  13 2004-2021 0.50 M-v 3Ek Pan        8802  (99942) Apophis            20210520",
            [0.7415958201623327, 0.2749890972994851, 0.002856588138391023],
        ),
    ];

    fn off(a: Vec3, [x, y, z]: [f64; 3]) -> f64 {
        (a - Vec3::new(x, y, z) * (1.0 / AU)).norm() * UNIT_KM
    }

    fn carried(l: &Line, days: f64) -> Vec3 {
        let (r, v) = l.state();
        Carrier::new(l.epoch, day(), days).carry(r, v).unwrap().0
    }

    /// 197 days on, and where JPL has them. The Sun alone would leave Ceres
    /// thousands of kilometres away.
    #[test]
    fn asteroids_come_to_where_jpl_has_them() {
        for (line, jpl) in KNOWN {
            let l = read(line).unwrap();
            let [a, b] = [2.0, 16.0].map(|days| off(carried(&l, days), jpl));
            assert!(
                a < 150.0 && b < 300.0,
                "{:?}: {a:.0} and {b:.0} km",
                l.number
            );
        }
        let l = read(KNOWN[0].0).unwrap();
        let (r, v) = l.state();
        let alone = along(r, v, (day() - l.epoch) / unit_days()).unwrap().0;
        assert!(off(alone, KNOWN[0].1) > 5000.0);
    }

    /// Any orbit, for any time, ahead and back: as on the ellipse, and as it was.
    #[test]
    fn the_suns_part_is_exact() {
        let mut g = Rng::new(3);
        for _ in 0..20_000 {
            let a = g.range(0.1, 60.0);
            let e = g.range(0.0, 0.999);
            let mut turn = || g.range(0.0, TAU);
            let angles = [0.5 * turn(), turn(), turn(), turn()];
            let t = turn() - 3.0;
            let (r, v) = ellipse(1.0, a, e, angles);
            let [tilt, node, peri, mean] = angles;
            let then = mean + t * (a * a * a).sqrt().recip();
            let (r1, v1) = ellipse(1.0, a, e, [tilt, node, peri, then]);
            let (r2, v2) = along(r, v, t).unwrap_or_else(|| panic!("{a} {e} {t}"));
            // Through a point near the Sun, digits are lost.
            let near = a * (1.0 - e);
            let digits = 1e-12 * (1.0 + (a / near).powi(2));
            assert!(
                (r2 - r1).norm() < digits * a,
                "{a} {e} {t}: {:e}",
                (r2 - r1).norm()
            );
            assert!((v2 - v1).norm() < digits * 10.0 * v1.norm().max(1.0));
        }
        // Past the Sun and away, there and back.
        let (r, v) = (Vec3::new(0.5, 0.1, 0.0), Vec3::new(-1.0, 3.0, 0.2));
        let (r1, v1) = along(r, v, 7.0).unwrap();
        let (r2, _) = along(r1, v1, -7.0).unwrap();
        assert!(r1.norm() > 10.0 && (r2 - r).norm() < 1e-12);
        // Straight in.
        assert_eq!(along(r, r * -1.0, 1.0), None);
        assert_eq!(along(r, v * f64::NAN, 1.0), None);
    }

    /// Steps are cut near a planet: one that flies by Earth ends where ten times
    /// as many steps take it.
    #[test]
    fn a_close_pass_is_followed() {
        let from = day();
        let (at, speed, _) = pulling(from + 40.0)[2];
        // Past Earth at 300,000 km after 40 days, at 9 km/s.
        let by = Vec3::new(0.2, 0.1, -0.2);
        let r = at + Vec3::new(3e5 / UNIT_KM, 0.0, 0.0);
        let back = Carrier::new(from + 40.0, from, 0.05);
        let (r, v) = back.carry(r, speed + by).unwrap();
        let there = |days| {
            Carrier::new(from, from + 100.0, days)
                .carry(r, v)
                .unwrap()
                .0
        };
        let fine = there(0.1);
        let off = (there(16.0) - fine).norm() * UNIT_KM;
        let alone = along(r, v, 100.0 / unit_days()).unwrap().0;
        let bent = (alone - fine).norm() * UNIT_KM;
        assert!(bent > 500_000.0 && off < 0.01 * bent, "{bent} {off}");
    }
}
