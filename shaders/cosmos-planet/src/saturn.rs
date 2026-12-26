//! Saturn's clouds, haze and light (ADR-064).
//!
//! **How it throws light back** is Barkstrom's law, `(m m0 / (m + m0))^B / m`, with an
//! exponent and a strength for each angle between Sun and eye, fitted to Cassini's
//! own pictures at 16 to 142 degrees (research/notes/saturn-planet.md). An edge that
//! faces the Sun is so darker than its middle, and more so the farther the Sun is
//! aside: with one exponent for all angles the planet looked like a disc.
//!
//! **The haze** over the clouds keeps the light for a little way into the night and
//! makes the edge soft.
//!
//! **The clouds** are a layer of the map: how much brighter or darker a place is
//! than its latitude. What is finer than the pictures is made up here, from the
//! winds that they show, and only close by.

use crate::{Spot, step};
use core::f32::consts::PI;
use spirv_std::glam::{Vec3, vec2, vec3};
use spirv_std::num_traits::Float;

/// The clouds stand out by so much more than they do in Cassini's pictures, or a
/// screen would hardly show them.
const MORE: f32 = 3.0;
/// What sets their colour apart from white grows by less, or bright ones would be
/// yellow and dark ones violet.
const TONE: f32 = 1.3;
/// The largest of the made-up clouds, in kilometres: the map is as sharp as that.
const FIRST: f32 = 160.0;
/// Kilometres in a radius.
const KM: f32 = 60_268.0;
/// Light in the shadow of the dense B ring, against that beside it: Cassini, 23
/// April 2008, less what the sky beside the planet has in the same pictures.
const LEFT: f32 = 0.011;

/// Barkstrom's exponent, by powers of the angle between Sun and eye in half turns.
const BY: [Vec3; 4] = [
    vec3(1.669, 1.635, 1.455),
    vec3(-0.772, -0.992, -1.016),
    vec3(0.599, 1.287, 1.657),
    vec3(-0.483, -1.060, -1.295),
];
/// The logarithm of the brightness, likewise.
const AS: [Vec3; 5] = [
    vec3(0.038, 0.050, 0.048),
    vec3(-0.401, -0.641, -0.550),
    vec3(-0.555, -0.526, -1.131),
    vec3(-1.066, 0.095, 1.542),
    vec3(2.583, 1.662, 0.869),
];

/// `x`, but never below zero: it bends over a width of `w`.
fn bend(x: f32, w: f32) -> f32 {
    let t = x / w;
    if t > 12.0 {
        x
    } else {
        w * (1.0 + t.exp()).ln()
    }
}

/// How much light comes back from ground of the brightness 1, in red, green and
/// blue. `side`: the cosine of the angle between Sun and eye.
pub fn law(mu: f32, mu0: f32, side: f32) -> Vec3 {
    let a = side.max(-1.0).min(1.0).acos() * (1.0 / PI);
    // Nine degrees into the night the last of the light is gone.
    let (m, m0) = (bend(mu, 0.035), bend(mu0, 0.045) * step(-0.16, 0.03, mu0));
    let q = (2.0 * m * m0 / (m + m0)).max(1e-9).ln();
    // Exponents, and logarithms of how bright it is straight from above, against how
    // it is with the Sun behind the eye. Beyond 142 degrees the brightness goes to
    // Pioneer 11's (Dones et al. 1993).
    let b = BY[0] + (BY[1] + (BY[2] + BY[3] * a) * a) * a;
    let f = AS[0] + (AS[1] + (AS[2] + (AS[3] + AS[4] * a) * a) * a) * a;
    let one = |b: f32, f: f32| (b * q + f).exp() / m;
    vec3(one(b.x, f.x), one(b.y, f.y), one(b.z, f.z))
}

/// Light and shade from the ring: `shade` is what it lets through of the Sun.
pub fn shaded(shade: f32) -> f32 {
    LEFT + (1.0 - LEFT) * shade
}

/// What the map says of the clouds at a place, as logarithms: red and green, and
/// blue. `range`: what the largest number in it stands for.
pub fn clouds(map: [f32; 2], range: f32) -> [f32; 2] {
    let of = |v: f32| (v * 255.0 - 128.0) * (range / 127.0);
    [of(map[0]), of(map[1])]
}

/// Stir a whole number. Built-in graphics multiply those slowly, so it is once.
fn stir(h: u32) -> u32 {
    let h = h.wrapping_mul(0x9E37_79B1);
    h ^ (h >> 15)
}

/// Smooth noise from -1 to 1, about one feature per unit.
fn noise(p: Vec3) -> f32 {
    let low = p.floor();
    let f = p - low;
    let f = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let of = |x: f32| x as i32 as u32;
    let (x, y, z) = (of(low.x), of(low.y), of(low.z));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let end = |h: u32| (stir(h) >> 8) as f32 * (1.0 / 8_388_607.5) - 1.0;
    // Eight corners, and what is common to them once.
    let row = |h: u32| mix(end(h.wrapping_add(x)), end(h.wrapping_add(x + 1)), f.x);
    let sheet = |z: u32| {
        let h = stir(z);
        let (a, b) = (stir(h.wrapping_add(y)), stir(h.wrapping_add(y + 1)));
        mix(row(a), row(b), f.y)
    };
    mix(sheet(z), sheet(z + 1), f.z)
}

/// Saturn's winds at a latitude in degrees, in degrees of longitude an hour to the
/// east, and how they change over a degree: hills fitted to what Cassini's pictures
/// of April 2008 show from one hour to the next.
fn wind(lat: f32) -> (f32, f32) {
    // Where, how wide, how fast: nearly exp(-t t), and cheaper. Written out: with a
    // table in a loop, built-in graphics took a third longer for the whole planet.
    let hill = |at: f32, wide: f32, fast: f32| {
        let t = (lat - at) * (1.0 / wide);
        let u = (1.0 - 0.25 * t * t).max(0.0);
        let v = fast * u * u * u;
        vec2(v * u, -2.0 * v * t * (1.0 / wide))
    };
    let all = hill(12.9, 12.6, 1.12)
        + hill(-9.5, 15.7, 1.36)
        + hill(29.8, 7.2, 0.25)
        + hill(47.4, 3.2, 0.56)
        + hill(63.5, 5.4, 0.49)
        + hill(-33.6, 3.6, 0.21)
        + hill(-49.0, 3.5, 0.63)
        + hill(-60.2, 3.0, 0.76)
        + hill(71.7, 4.4, -0.48);
    (all.x, all.y)
}

/// Clouds finer than any picture of the whole planet: made up, but drawn out by the
/// winds that were measured, each size for as long as its eddies may live, and laid
/// along the clouds that are in the map. `wide`: of a pixel on the ground, in
/// kilometres. `seen`: what the map has there. They are stronger than in nature:
/// Cassini's narrow camera saw 0.1% at 400 km and half of that at 100. `slow`: for
/// built-in graphics, one size and no wind.
pub fn made_up(n: Vec3, wide: f32, seen: f32, slow: bool) -> f32 {
    if wide > 0.2 * FIRST {
        return 0.0;
    }
    // More where the map is busy.
    let busy = 0.65 + (12.0 * seen.abs()).min(0.7);
    if slow {
        // The loop below for one size, plainly: it takes those a third of the time.
        let near = step(0.2, 0.06, wide * (2.0 / FIRST));
        let v = noise(vec3(n.x, n.y, 2.0 * n.z) * (KM / FIRST));
        return (v + 0.9 * (v * v - 0.1)) * (0.022 * near * busy);
    }
    let up = n.z.max(-1.0).min(1.0).asin();
    let (blows, by) = wind(up * (180.0 / PI));
    let mut sum = 0.0;
    let mut last = 14.0 * seen;
    let mut size = FIRST;
    let mut hours = 30.0;
    let mut much = 0.026;
    let mut k = 0;
    while k < 7 {
        // As fine as the wind has drawn it.
        let drawn = by * hours * 0.25;
        let fine = size / (1.0 + drawn * drawn).sqrt();
        let near = step(0.2, 0.06, wide / fine);
        if near <= 0.0 {
            // Nor is any smaller one seen.
            break;
        }
        {
            let (s, c) = (blows * hours * (PI / 180.0)).sin_cos();
            // Twice as long as wide before the wind takes it.
            let to = KM / size;
            let flat = vec3(n.x * c + n.y * s, n.y * c - n.x * s, 2.0 * up) * (0.5 * to);
            // The larger ones bend the smaller.
            let v = noise(flat + vec3(0.7 * last, -0.5 * last, 0.9 * last + 17.0 * k as f32));
            // Bright ones are small and dark ones wide, as in the map.
            sum += (v + 0.9 * (v * v - 0.1)) * much * near;
            last = v;
        }
        size *= 0.5;
        hours *= 0.62;
        much *= 0.86;
        k += 1;
    }
    sum * busy
}

/// Everything together: the light of a place in the Sun. `colour`: of its latitude.
#[allow(clippy::too_many_arguments)]
pub fn ground(
    colour: Vec3,
    map: [f32; 2],
    range: f32,
    n: Vec3,
    (mu, mu0, side): (f32, f32, f32),
    shade: f32,
    (wide, slow): (f32, bool),
) -> Vec3 {
    let [a, b] = clouds(map, range);
    let own = made_up(n, wide * KM, a, slow);
    // The haze hides them where one looks through more of it.
    let clear = step(0.0, 0.45, mu);
    let all = (2.0 * a + b) * (1.0 / 3.0);
    let grey = (all + own) * MORE;
    let of = |v: f32| ((grey + (v - all) * TONE) * clear).exp();
    let (a, b) = (of(a), of(b));
    colour * vec3(a, a, b) * law(mu, mu0, side) * shaded(shade)
}

/// The haze beyond the edge, seen from the side, as light and how much it hides.
/// `high`: over the edge, in radii. It gets thinner by a factor of e in 45 km, and
/// what is left of it high up is bluer (Sanchez-Lavega et al. 2020).
pub fn edge(colour: Vec3, high: f32, mu0: f32, side: f32) -> Vec3 {
    let thick = 1.6 * (-high * (KM / 45.0)).exp();
    let through = |t: f32| 1.0 - (-thick * t).exp();
    let there = vec3(through(0.9), through(1.0), through(1.15));
    colour * law(0.0, mu0, side) * there
}

/// Where the maps are read is the same for all planets.
pub(crate) fn wide(spot: &Spot) -> f32 {
    // Even angles: a step of 1 on a face is an eighth of a turn.
    0.25 * PI * spot.dx.length().max(spot.dy.length())
}
