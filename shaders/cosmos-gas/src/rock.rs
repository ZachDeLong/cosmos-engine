//! What rock and iron do under pressure and heat. The shaders and the host both include
//! this file, the host in f32 and in f64.
//!
//! The equation of state is Tillotson's (1962, General Atomic report GA-3216) in the form
//! and with the numbers of Reinhardt and Stadel 2017 (MNRAS 467, 4252, arXiv:1701.08296,
//! appendix A and table A1): iron after Benz et al. 1987, rock as the olivine of Marinova
//! et al. 2011. It is good for strong shocks and for thin vapour far from them. It knows
//! no melting and no boiling: between a liquid and a vapour it only mixes the two
//! pressures. Pressures below 0 are 0, for melt does not hold together under tension.
//!
//! Lengths in radii of the Earth, masses in its mass, G = 1.

#[allow(unused_imports)]
use super::{Float, R};

/// Units, in kg, m and s.
pub const EARTH: R = 5.972e24;
pub const RADIUS: R = 6.371e6;
/// GM/R of the Earth: joules in a kilogram for a unit of heat.
#[allow(clippy::excessive_precision)]
pub const HEAT: R = 6.256_317_3e7;
/// kg/m^3 for a unit of density: M/R^3 in two steps, so that f32 does not overflow.
pub const DENSE: R = (EARTH / RADIUS) / RADIUS / RADIUS;

/// Tillotson's numbers for one material, and its heat capacity.
#[derive(Clone, Copy)]
pub struct Rock {
    pub rho0: R,
    pub a: R,
    pub b: R,
    /// Its stiffness, and how that grows.
    pub one: R,
    pub two: R,
    pub u0: R,
    /// Heat at which it begins to boil, and at which all of it has.
    pub boils: R,
    pub gone: R,
    /// Kelvin for a unit of heat.
    pub kelvin: R,
    /// How much of `b` is left on the way of cold material under pressure, on average.
    pub stays: R,
}

const PRESSURE: R = DENSE * HEAT;

pub const IRON: Rock = Rock {
    rho0: 7860.0 / DENSE,
    a: 0.5,
    b: 1.5,
    one: 1.28e11 / PRESSURE,
    two: 1.05e11 / PRESSURE,
    u0: 9.5e6 / HEAT,
    boils: 1.42e6 / HEAT,
    gone: 8.45e6 / HEAT,
    kelvin: HEAT / 449.0,
    stays: 0.9,
};

pub const OLIVINE: Rock = Rock {
    rho0: 3500.0 / DENSE,
    a: 0.5,
    b: 1.4,
    one: 1.31e11 / PRESSURE,
    two: 4.9e10 / PRESSURE,
    u0: 5.5e8 / HEAT,
    boils: 4.5e6 / HEAT,
    gone: 1.5e7 / HEAT,
    kelvin: HEAT / 790.0,
    stays: 1.0,
};

/// Pressure and the speed of sound squared at a density and a heat, without the bounds
/// that [`push`] sets.
pub fn tillotson(m: &Rock, rho: R, u: R) -> (R, R) {
    let e = rho / m.rho0;
    let mu = e - 1.0;
    let w1 = u / (m.u0 * e * e);
    let w = w1 + 1.0;
    let share = m.b / w;
    // Pressed together, or cold.
    let p = (m.a + share) * rho * u + (m.one + m.two * mu) * mu;
    let by_rho = (m.a + share) * u + 2.0 * share * u * w1 / w + (m.one + 2.0 * m.two * mu) / m.rho0;
    let by_u = m.a * rho + share * rho / w;
    if rho >= m.rho0 || u <= m.boils {
        return (p, by_rho + p / (rho * rho) * by_u);
    }
    // No tension in the liquid of the mixture either. With it the mixture of a thin gas
    // would have a speed of sound without bounds.
    let (p, by_rho, by_u) = if p > 0.0 {
        (p, by_rho, by_u)
    } else {
        (0.0, 0.0, 0.0)
    };
    // Drawn out and hot.
    let x = 1.0 / e - 1.0;
    let bell = (-5.0 * x * x).exp();
    let fall = (-5.0 * x).exp();
    let wide = m.rho0 / (rho * rho);
    let own = share * rho * u + m.one * mu * fall;
    let q = m.a * rho * u + own * bell;
    let rate =
        share * u + 2.0 * share * u * w1 / w + m.one * fall * (1.0 / m.rho0 + 5.0 * mu * wide);
    let q_rho = m.a * u + bell * (rate + own * 10.0 * x * wide);
    let q_u = m.a * rho + bell * share * rho / w;
    if u >= m.gone {
        return (q, q_rho + q / (rho * rho) * q_u);
    }
    // Between the two: a mean, and no more than that.
    let t = (u - m.boils) / (m.gone - m.boils);
    let r = p + (q - p) * t;
    let r_rho = by_rho + (q_rho - by_rho) * t;
    let r_u = by_u + (q_u - by_u) * t + (q - p) / (m.gone - m.boils);
    (r, r_rho + r / (rho * rho) * r_u)
}

/// Pressure and speed of sound as the pieces feel them: no tension, and never slower
/// than a tenth of the sound in the cold material.
pub fn push(m: &Rock, rho: R, u: R) -> (R, R) {
    let (p, c2) = tillotson(m, rho, u);
    (p.max(0.0), c2.max(0.01 * m.one / m.rho0).sqrt())
}

/// The heat that cold material has only because it is pressed together: du/drho = P/rho^2
/// from its own density on. With b/w = b, which holds as long as u is small beside u0, the
/// solution is a sum of powers. Good to 4% for iron and rock as dense as in the middle of
/// the Earth (`crates/cosmos-crash/tests/known.rs`).
pub fn cold(m: &Rock, rho: R) -> R {
    let e = (rho / m.rho0).max(1.0);
    let g = m.a + m.b * m.stays;
    let (p, q, r) = (m.two, m.one - 2.0 * m.two, m.two - m.one);
    let x = e.powf(-g);
    let at = |x: R, e: R| p * x * e / (1.0 - g) - q * x / g - r * x / e / (1.0 + g);
    (at(x, e) - at(1.0, 1.0)) / x / m.rho0
}

/// How hot it is, in kelvin. Tillotson does not say; this is the heat above that of cold
/// material over the heat capacity. Where rock boils the heat goes into the vapour, and
/// it gets no hotter until all of it has: that holds for what is less dense than at rest.
#[allow(clippy::manual_clamp)]
pub fn kelvin(m: &Rock, rho: R, u: R) -> R {
    let own = (u - cold(m, rho)).max(0.0);
    let thin = ((1.0 - rho / m.rho0) * 5.0).max(0.0).min(1.0);
    let over = (own - m.boils).max(0.0);
    let hidden = over.min(m.gone - m.boils) * 0.8;
    (own - hidden * thin) * m.kelvin
}

/// What the last number of `dense` holds for rock and iron, in one word: the speed of
/// sound to 10 bits, how strong friction is there, whether it is iron or ice (the bit for
/// the sign), and how often its step is halved.
#[derive(Copy, Clone)]
pub struct Mark {
    pub sound: f32,
    pub friction: f32,
    pub iron: bool,
    pub ice: bool,
    pub bin: u32,
}

impl Mark {
    #[inline]
    pub fn pack(&self) -> f32 {
        let own = self.sound.to_bits() & !0x3fff;
        let friction = (self.friction * 255.0 + 0.5) as u32 & 255;
        let made = (self.ice as u32) << 31 | (self.iron as u32) << 5;
        f32::from_bits(own | friction << 6 | made | self.bin.min(31))
    }

    #[inline]
    pub fn open(w: f32) -> Self {
        let own = w.to_bits();
        Self {
            sound: f32::from_bits(own & 0x7fff_c000),
            friction: (own >> 6 & 255) as f32 / 255.0,
            iron: own >> 5 & 1 != 0,
            ice: own >> 31 != 0,
            bin: own & 31,
        }
    }
}
