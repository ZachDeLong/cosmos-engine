//! What published rules say about two worlds that meet, to hold ours against them. Worked
//! out from the equations in the papers; no code of others.
//!
//! LS12: Leinhardt and Stewart 2012 (ApJ 745, 79, arXiv:1106.6084). G12: Genda, Kokubo and
//! Ida 2012 (ApJ 744, 137, arXiv:1109.4330), their equation 16 as Stewart and Leinhardt 2012
//! (ApJ 751, 32, arXiv:1109.4588) repeat it. M09: Marcus et al. 2009 (ApJ 700, L118,
//! arXiv:0907.0234). M10: Marcus et al. 2010 (ApJ 719, L45, arXiv:1007.3212).

use cosmos_gas::double::rock::{EARTH, RADIUS};
use std::f64::consts::PI;

const G: f64 = 6.6743e-11;

/// Two worlds, SI units inside: masses, radii, the sine of the angle at the touch.
#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub m: [f64; 2],
    pub r: [f64; 2],
    pub b: f64,
}

/// What LS12 say becomes of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Regime {
    Merge,
    /// Touch, part, fall back.
    GrazeAndMerge,
    HitAndRun,
    /// The larger one grows, or shrinks.
    Grows,
    Shrinks,
    BlownApart,
}

/// Numbers of LS12 for bodies as large as planets.
const C: f64 = 1.9;
const MU: f64 = 0.36;

impl Pair {
    /// Masses and radii in those of the Earth, the larger world first.
    pub fn new(m: [f64; 2], r: [f64; 2], angle: f64) -> Self {
        Self {
            m: m.map(|m| m * EARTH),
            r: r.map(|r| r * RADIUS),
            b: angle.to_radians().sin().abs(),
        }
    }

    fn all(&self) -> f64 {
        self.m[0] + self.m[1]
    }

    /// The speed of a fall together from far away, m/s.
    pub fn escape(&self) -> f64 {
        (2.0 * G * self.all() / (self.r[0] + self.r[1])).sqrt()
    }

    /// Whether less than half of the smaller one is in the way of the larger (LS12, 6).
    pub fn grazes(&self) -> bool {
        self.b > self.r[0] / (self.r[0] + self.r[1])
    }

    /// The share of the smaller one that meets the larger (LS12, 7 to 11).
    pub fn meets(&self) -> f64 {
        let r = self.r[1];
        let l = (self.r[0] + r) * (1.0 - self.b);
        if l >= 2.0 * r {
            1.0
        } else {
            (3.0 * r * l * l - l * l * l) / (4.0 * r * r * r)
        }
    }

    fn reduced(&self, share: f64) -> f64 {
        let (m, n) = (self.m[0], share * self.m[1]);
        m * n / (m + n)
    }

    /// Energy of the blow over all mass at a speed, J/kg (LS12, 1).
    pub fn energy(&self, v: f64) -> f64 {
        0.5 * self.reduced(1.0) * v * v / self.all()
    }

    /// The radius of all of it with the density of water (LS12, M09).
    fn ball(&self) -> f64 {
        (3.0 * self.all() / (4.0 * PI * 1000.0)).cbrt()
    }

    /// The energy with which half of the mass gets away (LS12, 15, 23 and 28).
    pub fn halves(&self) -> f64 {
        let same = C * 0.8 * PI * 1000.0 * G * self.ball().powi(2);
        let g = self.m[1] / self.m[0];
        let head = same * ((g + 1.0).powi(2) / (4.0 * g)).powf(2.0 / (3.0 * MU) - 1.0);
        head * (self.reduced(1.0) / self.reduced(self.meets())).powf(2.0 - 1.5 * MU)
    }

    /// The same for a head-on blow after M09 and M10: 1e-4 R^1.2 V^0.8 in cm and cm/s.
    pub fn halves_by_marcus(&self) -> f64 {
        // Q = 1/2 mu V^2 / M must be that at the speed at which half gets away.
        let k = 1e-4 * (100.0 * self.ball()).powf(1.2);
        let a = 0.5 * self.reduced(1.0) / self.all();
        let v = (k / a).powf(1.0 / 1.2);
        // erg/g
        a * v * v * 1e-4
    }

    /// The speed, over [`Self::escape`], of a blow with `q` times the energy that halves.
    pub fn speed(&self, q: f64) -> f64 {
        (2.0 * q * self.halves() * self.all() / self.reduced(1.0)).sqrt() / self.escape()
    }

    /// Below this speed, over [`Self::escape`], two worlds that graze stay together (G12).
    pub fn parts(&self) -> f64 {
        let z = (self.m[0] - self.m[1]) / self.all();
        let t = (1.0 - self.b).powf(2.5);
        2.43 * z * z * t - 0.0408 * z * z + 1.86 * t + 1.08
    }

    /// The largest body over all mass (LS12, 5 and 44).
    pub fn largest(&self, speed: f64) -> f64 {
        let q = self.energy(speed * self.escape()) / self.halves();
        largest(q)
    }

    pub fn regime(&self, speed: f64) -> Regime {
        let own = self.largest(speed);
        // Slower than it takes to get away from the larger one and what it meets.
        let met = self.m[0] + self.meets() * self.m[1];
        let merges = (2.0 * G * met / (self.r[0] + self.r[1])).sqrt() / self.escape();
        if speed <= merges {
            Regime::Merge
        } else if own < 0.1 {
            Regime::BlownApart
        } else if own < self.m[0] / self.all() {
            Regime::Shrinks
        } else if !self.grazes() {
            Regime::Grows
        } else if speed < self.parts() {
            Regime::GrazeAndMerge
        } else {
            Regime::HitAndRun
        }
    }
}

pub fn largest(q: f64) -> f64 {
    if q < 1.8 {
        1.0 - 0.5 * q
    } else {
        0.1 * (q / 1.8).powf(-1.5)
    }
}

/// The share of iron in the largest body after a blow with `q` times the energy that halves
/// (M09, equation 3, for worlds with 33% of iron).
pub fn iron(q: f64) -> f64 {
    (0.33 + 0.25 * q.powf(1.65)).min(1.0)
}

/// The share that is not ice in the largest body, for worlds that are half ice (M10, 3).
pub fn dry(q: f64) -> f64 {
    (0.5 + 0.25 * q.powf(1.2)).min(1.0)
}
