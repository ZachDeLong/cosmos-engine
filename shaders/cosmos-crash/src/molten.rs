//! A world after a large impact (research/notes/broken-look.md). Clouds of rock hide it and
//! glow at some 2,300 K, by night as by day. Later there is a crust, or steam over it. The
//! same function draws the pieces of a crash (`surface.rs`) and the globe that follows
//! (`shaders/cosmos-planet`), so that one turns into the other unseen.
//!
//! How hot and how long is worked out by the host. The clouds' pattern is made up.

use crate::noise::{cracks, many, noise, smooth};
use spirv_std::glam::{vec3, vec4, Vec3, Vec4};
#[allow(unused_imports)]
use spirv_std::num_traits::Float;

/// The light of a hot body as this picture shows it. The colour is close to that of a black
/// body, a little redder where it is dim. How bright: visible light grows with the heat T as
/// exp(-24,000 K / T); shown is that to the power of 0.6, or a picture could not hold it.
pub fn hot(kelvin: f32) -> Vec3 {
    let t = kelvin.max(700.0);
    let over = 1e-3 * (t - 2600.0).max(0.0);
    let low = t.min(2600.0);
    let green = (0.34 * (low / 2600.0).powf(2.6) + 0.17 * over).min(1.0);
    let blue = (0.08 * ((low - 1900.0).max(0.0) / 700.0).powf(1.6) + 0.18 * over).min(1.0);
    let bright = (2.6 * (14_400.0 * (1.0 / 2300.0 - 1.0 / t)).exp()).min(BRIGHTEST);
    // What is far too bright for a picture turns white in it, as on film.
    let own = vec3(1.0, green, blue);
    (own + (vec3(1.0, 0.88, 0.64) - own) * (0.6 * smooth(4.0, 16.0, bright))) * bright
}

/// Nothing is shown brighter.
const BRIGHTEST: f32 = 20.0;

/// Turned askew, by the same each time.
pub fn askew(x: Vec3) -> Vec3 {
    vec3(
        0.36 * x.x + 0.48 * x.y - 0.80 * x.z,
        -0.80 * x.x + 0.60 * x.y,
        0.48 * x.x + 0.64 * x.y + 0.60 * x.z,
    )
}

/// How many octaves, `most` at the most, are of use where a pixel is `px` wide: the first has
/// `fine` boxes to a length, and what is finer than a pixel only shimmers.
pub fn octaves(fine: f32, px: f32, most: u32) -> u32 {
    let k = 1.0 + (0.45 / (fine * px).max(1e-6)).log2() * 0.98;
    (k.max(1.0) as u32).min(most)
}

/// As `noise::many`, but the boxes of each octave lie another way. Where a ball touches their
/// sides one sees them, and if they all lie alike there are upright bars.
pub fn mixed(p: Vec3, octaves: u32) -> Vec4 {
    let mut sum = Vec4::ZERO;
    let (mut x, mut high, mut step) = (p, 0.5, 1.0);
    // How the place in the boxes changes along each axis.
    let (mut a, mut b, mut c) = (Vec3::X, Vec3::Y, Vec3::Z);
    let mut k = 0;
    while k < octaves {
        x = askew(x) * step + vec3(17.3, -9.1, 5.7);
        (a, b, c) = (askew(a) * step, askew(b) * step, askew(c) * step);
        let n = noise(x);
        let slope = n.truncate();
        sum += vec4(a.dot(slope), b.dot(slope), c.dot(slope), n.w) * high;
        high *= 0.5;
        step = 2.03;
        k += 1;
    }
    sum
}

/// The same without its slope.
pub fn mixed_high(p: Vec3, octaves: u32) -> f32 {
    let (mut sum, mut x, mut high, mut step) = (0.0, p, 0.5, 1.0);
    let mut k = 0;
    while k < octaves {
        x = askew(x) * step + vec3(17.3, -9.1, 5.7);
        sum += noise(x).w * high;
        high *= 0.5;
        step = 2.03;
        k += 1;
    }
    sum
}

/// Ground that throws all light back is so many times as bright under a sky full of rock at
/// 2,300 K as what `thrown_back` shows without loss: 95 times a white cloud in the Sun (that is
/// 1.5 in the picture), over the 0.153 at which a film begins to hold back.
pub const FILM: f32 = 930.0;

/// What a surface that throws back so much of each colour looks like in the light of rock that
/// glows at 2,300 K and fills `share` of its sky. Faint light is shown as sunlight is that is as
/// bright; more of it as on film, by its logarithm, up to the glow itself
/// (research/notes/first-contact.md).
pub fn thrown_back(albedo: Vec3, share: f32) -> Vec3 {
    let part = |a: f32| {
        (1.0 + FILM * (a.max(0.0) * share.max(0.0)).min(1.0)).ln() * (1.0 / (1.0 + FILM).ln())
    };
    // The hottest of it gives the colour.
    let own = hot(2600.0) * (hot(2300.0).x / hot(2600.0).x);
    own * vec3(part(albedo.x), part(albedo.y), part(albedo.z))
}

/// How hot ground gets that has so much of its sky full of that: it gives off what it gets.
pub fn heated(share: f32) -> f32 {
    2300.0 * share.max(1e-6).min(1.0).powf(0.25)
}

/// Stirs a place on a ball, as winds do: along the lines of equal height of some noise, which
/// neither gather nor thin out what they carry; large whirls first, smaller ones in them.
fn stirred(n: Vec3, seed: f32) -> Vec3 {
    let mut p = n;
    let mut fine = 2.3;
    let mut k = 0;
    while k < 3 {
        let slope = mixed(p * fine + Vec3::splat(seed + 13.7 * k as f32), 1).truncate() * 2.0;
        p = (p + p.cross(slope) * (0.075 / fine)).normalize();
        fine *= 2.1;
        k += 1;
    }
    p
}

/// Billows: round where noise is high or low, with sharp creases between.
pub fn billows(p: Vec3, octaves: u32) -> f32 {
    let (mut p, mut sum, mut high, mut fine) = (p, 0.0, 0.5, 1.0);
    let mut k = 0;
    while k < octaves {
        sum += noise(p * fine + Vec3::splat(9.3 * k as f32)).w.abs() * high;
        high *= 0.58;
        fine *= 2.1;
        p = askew(p);
        k += 1;
    }
    sum
}

/// `n`: the way out of the ground, along the ecliptic. `mu`: its cosine with the way to the
/// eye. `days` since the hit, and `px` the width of a pixel in radii. Banks of rock clouds,
/// high and cool, and between them one sees down to where it is hot, as at a brown dwarf: no
/// even glow, or it would look like a star.
pub fn clouds(n: Vec3, mu: f32, kelvin: f32, days: f32, px: f32) -> Vec3 {
    // They change: slowly enough for a clock that runs hours a second.
    let slow = 0.5 * (1.0 + 4.0 * days).ln();
    let p = stirred(n, slow);
    let wide = mixed(p * 2.6 + Vec3::splat(5.0), octaves(2.6, px, 5));
    let own = mixed_high(p * 8.5 + wide.truncate() * 0.03, octaves(8.5, px, 7));
    let heads = billows(askew(n * 0.5 + p * 0.5) * 26.0, octaves(26.0, px, 5)) - 0.28;
    let bank = 0.9 * wide.w + 0.75 * own + 0.35 * heads;
    let shut = smooth(-0.24, 0.10, bank);
    // The tops of the banks are not all as high.
    let top = 0.735 + 0.10 * heads - 0.10 * own;
    let gap = 1.05 - 0.22 * (bank + 0.20).abs().min(0.5) + 0.16 * heads;
    let t = gap + (top - gap) * shut;
    // Aslant one sees less deep, where it is cooler.
    hot(kelvin * t * (0.86 + 0.14 * mu.max(0.0).powf(0.6)))
}

/// Light beside the edge of such a world, `far` of its radii beyond it: hot vapour over the
/// clouds. What spreads farther is glare, which the picture as a whole has.
pub fn halo(far: f32) -> Vec3 {
    let much = 0.45 * (-far / 0.010).exp() + 0.03 * (-far / 0.05).exp();
    // It ends somewhere.
    vec3(1.0, 0.20, 0.02) * (much * smooth(0.35, 0.21, far))
}

/// How far that reaches.
pub const HALO: f32 = 0.75;

/// Ground when that is over: `lit` is the Sun's light on it, `steam` how much of it is hidden
/// by clouds, `embers` how much of its cracks still glows.
pub fn crust(n: Vec3, lit: f32, steam: f32, embers: f32) -> Vec3 {
    let bent = many(n * 3.0, 3);
    let grain = many(n * 9.0, 5).w;
    let wide = cracks(n * 6.0 + bent.truncate() * 0.08);
    let open = (1.0 - smooth(0.0, 0.07, wide.x)) * embers;
    let slag = vec3(0.070, 0.062, 0.058) * (1.0 + 0.8 * grain + 0.4 * (wide.y - 0.5));
    let ground = slag.max(Vec3::splat(0.01)) * lit + hot(1500.0) * open;
    let veil = many(n * 2.4 + bent.truncate() * 0.3, 5).w;
    let white = vec3(0.78, 0.76, 0.72) * (0.85 + 0.35 * veil) * lit;
    ground + (white - ground) * steam
}
