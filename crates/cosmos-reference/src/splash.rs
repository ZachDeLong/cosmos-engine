//! How a ring particle leaves a solid moon it has run into
//! (docs/COLLISIONS.md, ADR-043).
//!
//! **This rule is invented.** At these speeds ice breaks and partly turns to
//! vapour. Here every particle stays one particle and leaves the surface with a
//! share of the speed it came with, scattered around the surface's normal. The
//! four numbers below decide what a splash looks like.
//!
//! The chance comes from the particle's number and the step, so a run repeats.
//! `cosmos_gpu::solid` does the same in f32.

use cosmos_core::Vec3;

/// The least and the most of its speed against the moon that a particle keeps.
/// The most must stay under 1: no hit may add energy.
pub const SLOWEST: f32 = 0.2;
pub const FASTEST: f32 = 0.6;
/// How far it is scattered from the surface's normal: 0 not at all, 1 over the
/// whole half of the sky, most of it near the normal (the cosine law).
pub const SCATTER: f32 = 1.0;
/// How many times brighter it is drawn from then on. Broken ice has far more
/// surface than the lump it came from. Only for drawing; 1 turns it off.
pub const SHINE: u32 = 10;
const _: () = assert!(0.0 <= SLOWEST && SLOWEST <= FASTEST && FASTEST < 1.0);
const _: () = assert!(0.0 <= SCATTER && SCATTER <= 1.0);

/// Three numbers in [0, 1) for a particle that is hit in a step, in 1/2²⁴, so
/// that f32 and f64 agree on them.
pub fn chances(particle: u32, step: u32) -> [f64; 3] {
    // `lowbias32` from skeeto/hash-prospector (Chris Wellons, Unlicense).
    let mix = |mut h: u32| {
        h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
        h = (h ^ (h >> 15)).wrapping_mul(0x846c_a68b);
        h ^ (h >> 16)
    };
    let first = mix(particle ^ mix(step));
    let next = |h: u32| mix(h.wrapping_add(0x9e37_79b9));
    let second = next(first);
    [first, second, next(second)].map(|h| (h >> 8) as f64 / (1 << 24) as f64)
}

/// The velocity a particle leaves with, given that it comes with, both seen
/// from the moon. `normal` points out of the surface.
pub fn leave(normal: Vec3, come: Vec3, particle: u32, step: u32) -> Vec3 {
    let [a, b, c] = chances(particle, step);
    let z = 2.0 * a - 1.0;
    let flat = (1.0 - z * z).max(0.0).sqrt();
    let (s, co) = (std::f64::consts::TAU * b).sin_cos();
    let way = normal + Vec3::new(flat * co, flat * s, z) * SCATTER as f64;
    let long = way.norm();
    let way = if long > 1e-3 { way / long } else { normal };
    let keep = SLOWEST as f64 + (FASTEST - SLOWEST) as f64 * c;
    way * (keep * come.norm())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It leaves outwards and slower than it came, and all of the range and of
    /// the half sky gets used.
    #[test]
    fn a_splash_goes_outwards_and_loses_speed() {
        let normal = Vec3::new(0.6, -0.8, 0.0);
        let come = Vec3::new(-0.2, 0.3, 0.01);
        let (mut mean, mut keeps, mut up) = (Vec3::ZERO, Vec::new(), 0.0);
        let n = 100_000;
        for i in 0..n {
            let v = leave(normal, come, i, 77);
            assert!(v.dot(normal) > 0.0);
            keeps.push(v.norm() / come.norm());
            mean += v / v.norm() / n as f64;
            up += (v.z / v.norm()).abs() / n as f64;
        }
        keeps.sort_by(f64::total_cmp);
        assert!((keeps[0] - SLOWEST as f64).abs() < 1e-3);
        assert!((keeps[n as usize - 1] - FASTEST as f64).abs() < 1e-3);
        // The cosine law, and with it 0.42 of the speed out of the plane.
        assert!((mean - normal * (2.0 / 3.0)).norm() < 0.01, "{mean:?}");
        assert!((0.38..0.47).contains(&up), "{up}");
    }

    #[test]
    fn neighbours_and_steps_get_different_chances() {
        let all: Vec<_> = (0..1000)
            .flat_map(|i| (0..10).map(move |k| chances(i, k)))
            .collect();
        for c in 0..3 {
            let mean = all.iter().map(|x| x[c]).sum::<f64>() / all.len() as f64;
            assert!((mean - 0.5).abs() < 0.015, "{mean}");
            // Not in step with the particle's number.
            let pairs = all.windows(11).map(|w| (w[0][c] - 0.5) * (w[10][c] - 0.5));
            assert!((pairs.sum::<f64>() / all.len() as f64).abs() < 0.004);
        }
        assert!(all.iter().flatten().all(|x| (0.0..1.0).contains(x)));
    }
}
