//! Smooth noise in space, for ground that is made up: here for the program and for the tool
//! that makes maps.

use std::f64::consts::TAU;

/// Noise from -1 to 1 about 0, with hills about as wide as `p` counts one.
pub fn wave(p: [f64; 3], seed: u32) -> f64 {
    let f = p.map(f64::floor);
    let t: [f64; 3] = std::array::from_fn(|i| p[i] - f[i]);
    let u = t.map(|t| t * t * t * (t * (t * 6.0 - 15.0) + 10.0));
    let c = f.map(|f| f as i64 as u32);
    let dice = |i: u32| -> f64 {
        let at = |k: usize| c[k].wrapping_add(i >> k & 1);
        let mut h = at(0).wrapping_mul(0x8da6_b343)
            ^ at(1).wrapping_mul(0xd816_3841)
            ^ at(2).wrapping_mul(0xcb1a_b31f)
            ^ seed.wrapping_mul(0x9e37_79b1);
        h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
        h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
        ((h ^ (h >> 15)) & 0xffff) as f64 / 32_768.0 - 1.0
    };
    let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let line = |i: u32| mix(dice(i), dice(i + 1), u[0]);
    mix(
        mix(line(0), line(2), u[1]),
        mix(line(4), line(6), u[1]),
        u[2],
    )
}

/// Waves from `from` to `to` of them round the body in the direction `v`, each size `keeps`
/// times as strong as the one twice as large.
pub fn grown(v: [f64; 3], (from, to): (f64, f64), keeps: f64, seed: u32) -> f64 {
    let (mut sum, mut all, mut much, mut size, mut k) = (0.0, 0.0f64, 1.0, from / TAU, 0);
    while size * TAU <= to {
        sum += much * wave(v.map(|x| x * size + 17.3 * k as f64), seed + k);
        all += much * much;
        (much, size, k) = (much * keeps, size * 2.03, k + 1);
    }
    sum / all.sqrt().max(1e-9)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It has no steps, stays within its bounds, and is about as much up as down.
    #[test]
    fn noise_is_smooth_and_even() {
        let (mut sum, mut last) = (0.0, wave([0.0, 0.3, 0.7], 3));
        for k in 1..20_000 {
            let now = wave([k as f64 * 0.01, 0.3 + k as f64 * 0.003, 0.7], 3);
            assert!((now - last).abs() < 0.06 && now.abs() <= 1.0);
            (sum, last) = (sum + now, now);
        }
        assert!((sum / 20_000.0).abs() < 0.05);
    }
}
