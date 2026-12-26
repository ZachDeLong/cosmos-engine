//! Titan: an orange haze that hides the ground, and thin blue layers over it (ADR-070).
//!
//! Drawn after pictures of Cassini in the colours of the eye, by eye and not worked out:
//! the haze has next to no feature, its evening is soft because light seeps through it,
//! and beyond the edge there are a blue glow and one layer that stands off by itself, at a
//! height of some 400 to 500 km (Porco and others 2005; West and others 2011). With the Sun
//! behind it, all of that is a ring of light.

use crate::step;
use spirv_std::glam::{Vec3, vec3};
#[cfg(target_arch = "spirv")]
use spirv_std::num_traits::Float;

/// Heights over the haze that hides the ground, in its radii: how thin the air gets by a
/// factor of e, and where the layer is that stands off, and half of how thick it is.
const THIN: f32 = 0.013;
const OFF: f32 = 0.082;
const THICK: f32 = 0.006;

/// Nothing is left of its air so high up.
pub const HIGH: f32 = 0.12;

/// Colour of the haze by latitude (its sine): a little darker to the north, and more so
/// over the cap there. Not from a map, which would show its steps on so even a ball.
pub fn haze(z: f32) -> Vec3 {
    let cap = step(0.80, 0.97, z);
    let t = 1.0 - 0.05 * z - 0.10 * cap;
    vec3(0.72, 0.455, 0.170 * (1.0 + 0.10 * cap)) * t
}

/// `mu`, `mu0`: cosines of the angles to the eye and to the Sun. `side`: 1 with the Sun
/// behind the eye, -1 with it behind Titan.
pub fn ground(colour: Vec3, mu: f32, mu0: f32, side: f32) -> Vec3 {
    let mu = mu.max(0.02);
    // Light comes round the evening line, redder the farther.
    let round = ((mu0 + 0.16) / 1.16).max(0.0);
    let day = round * round.sqrt() * step(-0.16, 0.05, mu0);
    let far = step(0.25, -0.12, mu0);
    let low = vec3(1.0, 1.0 - 0.18 * far, 1.0 - 0.42 * far);
    // Darker to the edge from the front. From the side a long way through the haze is
    // brighter than a short one.
    let front = 0.32 * side.max(0.0) - 0.20 * (-side).max(0.0);
    let main = colour * low * (day * mu.powf(front));
    // The haze above, which is blue against it.
    let edge = 1.0 - mu;
    let edge = edge * edge * edge;
    let above = vec3(0.045, 0.075, 0.165) * (edge * lit(mu0) * ahead(side));
    main * (Vec3::ONE - vec3(0.42, 0.34, 0.16) * edge) + above
}

/// How much day there is so high up.
fn lit(mu0: f32) -> f32 {
    step(-0.42, 0.12, mu0) * (0.35 + 0.65 * step(-0.12, 0.35, mu0))
}

/// Fine haze throws most of its light on ahead.
fn ahead(side: f32) -> f32 {
    let on = (0.5 - 0.5 * side).max(0.0);
    0.42 + 0.14 * side * side + 6.5 * on * on * on * on * on
}

/// Beyond the edge, at the height `h` there.
pub fn beyond(colour: Vec3, h: f32, mu0: f32, side: f32) -> Vec3 {
    let near = (-h / (0.45 * THIN)).exp();
    let thin = (-h / (1.9 * THIN)).exp();
    let by = (h - OFF) / THICK;
    // Sharp above and with a long foot below.
    let by = if by < 0.0 { 0.42 * by } else { 1.3 * by };
    let layer = (-by * by).exp();
    let blue = vec3(0.075, 0.125, 0.270) * (0.95 * thin + 0.33 * layer);
    let gone = step(HIGH, 0.8 * HIGH, h);
    (colour * (0.16 * near) + blue) * (lit(mu0) * ahead(side) * gone)
}
