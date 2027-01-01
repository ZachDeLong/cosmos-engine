//! Painted detail: noise that is the same everywhere it is asked for, with its slope.

use spirv_std::glam::{vec2, vec3, Vec2, Vec3, Vec4};
#[allow(unused_imports)]
use spirv_std::num_traits::Float;

fn mixed(x: i32, y: i32, z: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^ h >> 15
}

fn hash(x: i32, y: i32, z: i32) -> f32 {
    (mixed(x, y, z) >> 8) as f32 / 16_777_216.0
}

/// Smooth noise from -1 to 1 in w, and its slope in xyz.
pub fn noise(p: Vec3) -> Vec4 {
    let f = p.floor();
    let (i, j, k) = (f.x as i32, f.y as i32, f.z as i32);
    let t = p - f;
    let u = t * t * t * (t * (t * 6.0 - Vec3::splat(15.0)) + Vec3::splat(10.0));
    let d = t * t * (t * (t - Vec3::splat(2.0)) + Vec3::ONE) * 30.0;
    let a = hash(i, j, k);
    let b = hash(i + 1, j, k);
    let c = hash(i, j + 1, k);
    let e = hash(i, j, k + 1);
    let g = hash(i + 1, j + 1, k);
    let h = hash(i, j + 1, k + 1);
    let l = hash(i + 1, j, k + 1);
    let m = hash(i + 1, j + 1, k + 1);
    let k1 = b - a;
    let k2 = c - a;
    let k3 = e - a;
    let k4 = a - b - c + g;
    let k5 = a - c - e + h;
    let k6 = a - b - e + l;
    let k7 = m - a + b + c + e - g - h - l;
    let own = a
        + k1 * u.x
        + k2 * u.y
        + k3 * u.z
        + k4 * u.x * u.y
        + k5 * u.y * u.z
        + k6 * u.z * u.x
        + k7 * u.x * u.y * u.z;
    let slope = d * vec3(
        k1 + k4 * u.y + k6 * u.z + k7 * u.y * u.z,
        k2 + k5 * u.z + k4 * u.x + k7 * u.z * u.x,
        k3 + k6 * u.x + k5 * u.y + k7 * u.x * u.y,
    );
    (slope * 2.0).extend(own * 2.0 - 1.0)
}

/// Some octaves of it, each turned, half as high and about twice as fine.
pub fn many(p: Vec3, octaves: u32) -> Vec4 {
    let mut sum = Vec4::ZERO;
    let (mut high, mut fine) = (0.5, 1.0);
    let mut x = p;
    let mut k = 0;
    while k < octaves {
        let n = noise(x * fine);
        sum += (n.truncate() * (fine * high)).extend(n.w * high);
        high *= 0.5;
        fine *= 2.03;
        x += vec3(17.3, -9.1, 5.7);
        k += 1;
    }
    sum
}

/// The same without what is finer than can be told apart: `least` is the width of a pixel, or
/// how well the place is known, in the lengths of `p`. Drawn all the same it would be speckles,
/// and lines where the numbers have steps.
pub fn many_down_to(p: Vec3, octaves: u32, least: f32) -> Vec4 {
    let mut sum = Vec4::ZERO;
    let (mut high, mut fine) = (0.5, 1.0);
    let mut x = p;
    let mut k = 0;
    while k < octaves {
        let shows = smooth(0.8, 0.35, fine * least);
        if shows > 0.0 {
            let n = noise(x * fine);
            sum += (n.truncate() * (fine * high * shows)).extend(n.w * high * shows);
        }
        high *= 0.5;
        fine *= 2.03;
        x += vec3(17.3, -9.1, 5.7);
        k += 1;
    }
    sum
}

#[test]
fn what_is_finer_than_a_pixel_is_left_out() {
    let steep = |least: f32| {
        (0..200)
            .map(|k| many_down_to(vec3(k as f32 * 0.37, 1.3, -0.7), 6, least))
            .map(|n| n.truncate().length())
            .sum::<f32>()
    };
    for k in 0..50 {
        let p = vec3(k as f32 * 0.37, 1.3, -0.7);
        assert_eq!(many_down_to(p, 6, 0.0), many(p, 6));
        assert_eq!(many_down_to(p, 6, 1.0), Vec4::ZERO);
    }
    // Each octave is as steep as the one before, so without the fine ones it is smoother.
    assert!(steep(0.1) < 0.8 * steep(0.0) && steep(0.1) > 0.0);
}

/// Craters: how high the ground is at `p`, with its slope. One in every second cell.
pub fn craters(p: Vec3) -> Vec4 {
    let f = p.floor();
    let mut sum = Vec4::ZERO;
    let mut n = 0;
    while n < 27 {
        let (i, j, k) = (n % 3 - 1, n / 3 % 3 - 1, n / 9 - 1);
        let (x, y, z) = (f.x as i32 + i, f.y as i32 + j, f.z as i32 + k);
        let h = mixed(x, y, z);
        let part = |s: u32| (h >> s & 1023) as f32 / 1023.0;
        let at = vec3(x as f32, y as f32, z as f32)
            + Vec3::splat(0.5)
            + (vec3(part(0), part(10), part(20)) - Vec3::splat(0.5)) * 0.8;
        let wide = 0.16 + 0.42 * part(5) * part(5) * part(15);
        let d = p - at;
        let r = d.length() / wide;
        if r < 1.6 && r > 1e-4 {
            // A bowl, a rim and its slope outwards.
            let (high, rate) = if r < 1.0 {
                (-0.55 + 0.75 * r * r, 1.5 * r)
            } else {
                let t = (1.6 - r) / 0.6;
                (0.2 * t * t, -0.4 * t / 0.6)
            };
            sum += (d * (rate / (r * wide))).extend(high * wide);
        }
        n += 1;
    }
    sum
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).max(0.0).min(1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Plates: how far `p` is from the edge between the two nearest of them (0: on it), and a
/// number from 0 to 1 that each plate has for itself.
pub fn cracks(p: Vec3) -> Vec2 {
    let f = p.floor();
    let (mut first, mut second, mut own) = (9.0f32, 9.0f32, 0.0);
    let mut n = 0;
    while n < 27 {
        let (i, j, k) = (n % 3 - 1, n / 3 % 3 - 1, n / 9 - 1);
        let (x, y, z) = (f.x as i32 + i, f.y as i32 + j, f.z as i32 + k);
        let h = mixed(x, y, z);
        let part = |s: u32| (h >> s & 1023) as f32 / 1023.0;
        let at = vec3(x as f32, y as f32, z as f32) + vec3(part(0), part(10), part(20));
        let d = (p - at).length();
        if d < first {
            second = first;
            first = d;
            own = part(7);
        } else if d < second {
            second = d;
        }
        n += 1;
    }
    vec2(second - first, own)
}
