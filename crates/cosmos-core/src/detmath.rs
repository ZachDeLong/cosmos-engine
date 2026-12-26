//! Deterministic math built only from correctly rounded IEEE-754 operations.
//!
//! Platform `cbrt`/`powf` may differ in the last bit between libms. These
//! versions use `+ - * /` only, in a fixed order, so they give identical bits
//! everywhere. They are not guaranteed correctly rounded, only reproducible.
//!
//! The polynomials of sine, cosine, logarithm, exponential and arc tangent are
//! those of FreeBSD's msun (Sun Microsystems 1993).

/// Cube root of a finite non-negative number.
pub fn cbrt(x: f64) -> f64 {
    assert!(x.is_finite() && x >= 0.0, "cbrt domain: {x}");
    if x == 0.0 {
        return 0.0;
    }
    // Scale into [1, 8) by exact powers of two (8 = 2^3, so the root scales by 2).
    let mut m = x;
    let mut scale = 1.0;
    while m >= 8.0 {
        m *= 0.125;
        scale *= 2.0;
    }
    while m < 1.0 {
        m *= 8.0;
        scale *= 0.5;
    }
    // cbrt(m) ∈ [1, 2). Newton from 1.5 reaches full precision in ≤ 6 steps;
    // a fixed count keeps the operation sequence identical for every input.
    let mut y = 1.5;
    for _ in 0..8 {
        y -= (y * y * y - m) / (3.0 * y * y);
    }
    y * scale
}

/// `c[0] + c[1] z + c[2] z² + …`
fn poly(z: f64, c: &[f64]) -> f64 {
    c.iter().rev().fold(0.0, |sum, &c| sum * z + c)
}

/// Sine and cosine of an angle of up to a million radians.
pub fn sin_cos(x: f64) -> (f64, f64) {
    assert!(x.abs() <= 1e6, "sin_cos domain: {x}");
    // A quarter turn in three parts, the first two short enough that a whole
    // number of them is exact.
    const PARTS: [f64; 3] = [
        1.570_796_326_734_125_6,
        6.077_100_506_303_966e-11,
        2.022_266_248_795_950_6e-21,
    ];
    let quarters = (x * std::f64::consts::FRAC_2_PI).round_ties_even();
    let r = PARTS.iter().fold(x, |r, p| r - quarters * p);
    let z = r * r;
    let s = poly(
        z,
        &[
            -1.666_666_666_666_663_2e-1,
            8.333_333_333_322_49e-3,
            -1.984_126_982_985_795e-4,
            2.755_731_370_707_006_8e-6,
            -2.505_076_025_340_686_3e-8,
            1.589_690_995_211_55e-10,
        ],
    );
    let c = poly(
        z,
        &[
            4.166_666_666_666_66e-2,
            -1.388_888_888_887_411e-3,
            2.480_158_728_947_673e-5,
            -2.755_731_435_139_066_3e-7,
            2.087_572_321_298_175e-9,
            -1.135_964_755_778_819_5e-11,
        ],
    );
    let (s, c) = (r + r * z * s, 1.0 - (0.5 * z - z * z * c));
    match (quarters as i64).rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// ln 2 in two parts, the first short enough that a whole number of it is exact.
const LN2: [f64; 2] = [6.931_471_803_691_238e-1, 1.908_214_929_270_587_7e-10];

/// Natural logarithm of a normal positive number.
pub fn ln(x: f64) -> f64 {
    assert!(x.is_normal() && x > 0.0, "ln domain: {x}");
    // x = m 2^k with m between √½ and √2.
    let bits = x.to_bits();
    let mut k = (bits >> 52) as i64 - 1023;
    let mut m = f64::from_bits(bits & 0x000f_ffff_ffff_ffff | 0x3ff0_0000_0000_0000);
    if m > std::f64::consts::SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    let f = m - 1.0;
    let s = f / (2.0 + f);
    let z = s * s;
    let r = z * poly(
        z,
        &[
            6.666_666_666_666_735e-1,
            3.999_999_999_940_942e-1,
            2.857_142_874_366_239e-1,
            2.222_219_843_214_978_4e-1,
            1.818_357_216_161_805e-1,
            1.531_383_769_920_937_3e-1,
            1.479_819_860_511_658_6e-1,
        ],
    );
    let half = 0.5 * f * f;
    let k = k as f64;
    k * LN2[0] - ((half - (s * (half + r) + k * LN2[1])) - f)
}

/// e to the power of `x`; 0 where that is too small for a normal number.
pub fn exp(x: f64) -> f64 {
    assert!(x <= 709.0, "exp domain: {x}");
    if x < -708.0 {
        return 0.0;
    }
    let k = (x * std::f64::consts::LOG2_E).round_ties_even();
    let (high, low) = (x - k * LN2[0], k * LN2[1]);
    let r = high - low;
    let z = r * r;
    let c = r - z * poly(
        z,
        &[
            1.666_666_666_666_66e-1,
            -2.777_777_777_701_559_3e-3,
            6.613_756_321_437_934e-5,
            -1.653_390_220_546_525_2e-6,
            4.138_136_797_057_238_5e-8,
        ],
    );
    let y = 1.0 - ((low - r * c / (2.0 - c)) - high);
    y * f64::from_bits(((k as i64 + 1023) as u64) << 52)
}

/// The angle of the direction (`x`, `y`), between -π and π.
pub fn atan2(y: f64, x: f64) -> f64 {
    use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};
    let (a, b) = (y.abs(), x.abs());
    if a == 0.0 && b == 0.0 {
        return 0.0;
    }
    // The angle of the smaller side against the larger, less one of 45° if it
    // is over half of that.
    let (low, high) = (a.min(b), a.max(b));
    let t = low / high;
    let (from, t) = match t > 0.414_213_562_373_095_03 {
        true => (FRAC_PI_4, (low - high) / (low + high)),
        false => (0.0, t),
    };
    let z = t * t;
    let r = poly(
        z,
        &[
            3.333_333_333_333_293e-1,
            -1.999_999_999_987_648_3e-1,
            1.428_571_427_250_346_6e-1,
            -1.111_111_040_546_235_6e-1,
            9.090_887_133_436_507e-2,
            -7.691_876_205_044_83e-2,
            6.661_073_137_387_531e-2,
            -5.833_570_133_790_573_5e-2,
            4.976_877_994_615_932_4e-2,
            -3.653_157_274_421_691_6e-2,
            1.628_582_011_536_578_2e-2,
        ],
    );
    let mut angle = from + (t - t * z * r);
    if a > b {
        angle = FRAC_PI_2 - angle;
    }
    if x < 0.0 {
        angle = PI - angle;
    }
    if y < 0.0 { -angle } else { angle }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against the platform's library, relative to 1 or to the result.
    #[test]
    fn close_to_libm() {
        let mut g = crate::rng::Rng::new(1);
        let mut off = [0.0f64; 5];
        for _ in 0..1_000_000 {
            let x = g.range(-60.0, 60.0);
            let (s, c) = sin_cos(x);
            off[0] = off[0].max((s - x.sin()).abs());
            off[1] = off[1].max((c - x.cos()).abs());
            let u = g.uniform_open0();
            off[2] = off[2].max((ln(u) - u.ln()).abs() / u.ln().abs().max(1e-300));
            off[3] = off[3].max((exp(x) / x.exp() - 1.0).abs());
            let (y, x) = (g.range(-2.0, 2.0), g.range(-2.0, 2.0));
            off[4] = off[4].max((atan2(y, x) - y.atan2(x)).abs());
        }
        println!(
            "sin {:e}, cos {:e}, ln {:e}, exp {:e}, atan2 {:e}",
            off[0], off[1], off[2], off[3], off[4]
        );
        assert!(off.iter().all(|&x| x < 1e-15), "{off:?}");
        assert!((sin_cos(1e6).0 - 1e6f64.sin()).abs() < 1e-14);
    }

    #[test]
    fn corners() {
        assert_eq!(sin_cos(0.0), (0.0, 1.0));
        assert_eq!((ln(1.0), exp(0.0), exp(-1e9)), (0.0, 1.0, 0.0));
        assert_eq!(atan2(0.0, 0.0), 0.0);
        let half = std::f64::consts::PI;
        assert_eq!((atan2(0.0, -1.0), atan2(1.0, 0.0)), (half, half / 2.0));
        assert_eq!((atan2(-1.0, 0.0), atan2(0.0, 1.0)), (-half / 2.0, 0.0));
    }

    /// The bits themselves. If these change, every made-up belt does.
    #[test]
    fn the_same_everywhere() {
        let mut h = crate::hash::StableHasher::default();
        let mut g = crate::rng::Rng::new(2);
        for _ in 0..10_000 {
            let x = g.range(-30.0, 30.0);
            let (s, c) = sin_cos(x);
            let u = g.uniform_open0();
            for y in [s, c, ln(u), exp(x), atan2(x, u), cbrt(u)] {
                h.f64(y);
            }
        }
        assert_eq!(h.finish(), 0xad85_2687_7ea0_8a82);
    }

    #[test]
    fn matches_libm_within_two_ulp() {
        let mut x = 1e-300_f64;
        while x < 1e300 {
            let a = cbrt(x);
            let b = x.cbrt();
            let ulp = b * f64::EPSILON;
            assert!((a - b).abs() <= 2.0 * ulp, "x={x} ours={a} libm={b}");
            x *= 1.37;
        }
    }

    #[test]
    fn exact_cubes() {
        for k in 0..50 {
            let k = k as f64;
            assert_eq!(cbrt(k * k * k), k);
        }
    }
}
