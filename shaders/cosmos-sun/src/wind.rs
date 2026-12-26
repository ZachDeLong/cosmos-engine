//! A Wolf-Rayet star. Its light comes from inside its own wind, so it has no
//! edge, grains or spots: gas that streams away in clumps, dense and opaque
//! inside, thin further out. Light from thin gas goes with the density squared,
//! and the density with the distance squared, so what a line of sight gathers
//! goes with the third power of how far it passes.

use crate::shape::{hash, step};
use crate::{depth_of, four, light, sight, Flat, Look, Volume};
use spirv_std::glam::{vec2, vec3, vec4, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::Sampler;

/// How much denser than its surroundings the wind is at `p`, in the star's
/// radii. It streams outward: two patterns take turns, each is carried along
/// for a while and is new when it is not seen.
fn clumps(p: Vec3, r: f32, t: f32, fine: bool, volume: &Volume, wrap: &Sampler) -> f32 {
    let u = p * (1.0 / r);
    let way = r.max(0.3).ln();
    let mut sum = 0.0;
    let mut k = 0;
    while k < 2 {
        let age = t / 14.0 + 0.5 * k as f32;
        let round = age.floor();
        let old = age - round;
        let i = round as i32;
        let own = vec3(hash(i, k, 21), hash(i, k, 22), hash(i, k, 23)) * 32.0;
        k += 1;
        // Clumps are drawn out along the way they go.
        let q = u * (7.0 + 1.5 * way - 1.7 * old) + own;
        let a = four(volume, wrap, q);
        let b = four(volume, wrap, q * 2.13 + Vec3::splat(5.0));
        let mut one = 0.62 * a.x + 0.36 * b.y;
        if fine {
            one += 0.24 * four(volume, wrap, q * 4.6 + Vec3::splat(3.0)).z;
        }
        sum += one * (core::f32::consts::PI * old).sin();
    }
    // Two arms that the turning star winds up.
    let round = u.y.atan2(u.x);
    let flat = 1.0 - u.z * u.z;
    let arms = (2.0 * round + 3.2 * way - 0.12 * t + 0.9 * sum).cos() * flat;
    (2.3 * sum + 0.45 * arms - 0.25).exp()
}

#[spirv(fragment)]
pub fn wind_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 5)] colours: &Flat,
    #[spirv(descriptor_set = 0, binding = 6)] wrap: &Sampler,
    #[spirv(descriptor_set = 0, binding = 7)] smp: &Sampler,
    out: &mut Vec4,
) {
    // In fewer pixels than the image has: all of it is soft.
    let at = vec4(at.x * look.tint.w, at.y * look.hot.w, 0.0, 1.0);
    let s = sight(look, at);
    // Smaller than a pixel it is a dot whose light goes with its area.
    let least = 0.75 * s.pixel * look.tint.w * s.along.abs();
    let to = 1.0 / look.star.x.max(least);
    let small = (look.star.x * to) * (look.star.x * to);
    let (near, along) = (s.near * to, s.along * to);
    let miss = s.miss * to;
    let soft = s.pixel * look.tint.w * s.along.abs() * to;
    let b0 = (miss * miss + 0.12).sqrt();
    // Steps that grow with the distance from the star, out to where nothing is
    // left to see.
    const FAR: f32 = 9.0;
    if miss > FAR || along < -FAR {
        *out = Vec4::ZERO;
        return;
    }
    let steps = look.grid.x;
    let wide = {
        let x = FAR / b0;
        (x + (x * x + 1.0).sqrt()).ln()
    };
    let each = 2.0 * wide / steps;
    let fine = soft < 0.05 && steps > 15.0;
    let mut left = 1.0f32;
    let mut sum = Vec3::ZERO;
    let mut i = 0.0;
    while i < steps && i < 256.0 && left > 0.01 {
        let u = -wide + (i + 0.5) * each;
        i += 1.0;
        let e = u.exp();
        let (sinh, cosh) = (0.5 * (e - 1.0 / e), 0.5 * (e + 1.0 / e));
        let way = b0 * sinh;
        if way < -along {
            // Behind the eye.
            continue;
        }
        let p = near + s.dir * way;
        let r = (b0 * b0 + way * way).sqrt();
        let long = b0 * cosh * each;
        let calm = step(0.35, 1.5, r);
        let clump = clumps(p, p.length().max(1e-3), look.when.x, fine, volume, wrap);
        let more = 1.0 + (clump - 1.0) * calm;
        let thick = 0.43 / (r * r * r * r) * more;
        let share = 1.0 - (-thick * long).exp();
        // Hotter further in, and one sees further in between the clumps.
        let boil = 1.0 + 0.085 * (clump + 0.2).ln() * (1.0 - step(1.2, 2.6, r));
        let heat = 1.36 / (1.0 + 1.05 * r * r).powf(0.36) * boil;
        // The brightest is nearly white, as to an eye that it dazzles.
        let c = light(look, heat, colours, smp);
        let grey = c.dot(vec3(0.2126, 0.7152, 0.0722));
        let c = c.lerp(Vec3::splat(grey), 0.85 * step(0.92, 1.22, heat));
        sum += c * (left * share);
        left *= 1.0 - share;
    }
    let grain = 1.0 + 0.02 * (hash(at.x as i32, at.y as i32, 7) - 0.5);

    *out = (sum * (look.shown.x * grain * small)).extend((1.0 - left) * small);
}

/// That, enlarged to the image.
#[spirv(fragment)]
pub fn join_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 7)] smp: &Sampler,
    #[spirv(descriptor_set = 1, binding = 0)] small: &Flat,
    out: &mut Vec4,
) {
    let uv = vec2(at.x / look.size.x, at.y / look.size.y);
    *out = small.sample_by_lod(*smp, uv, 0.0);
}

/// Only the depth of what nobody sees through.
#[spirv(fragment(depth_replacing))]
pub fn core_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(frag_depth)] depth: &mut f32,
    out: &mut Vec4,
) {
    let s = sight(look, at);
    if s.along <= 0.0 || s.miss > 0.8 * look.star.x {
        spirv_std::arch::kill();
    }
    *out = Vec4::ZERO;
    *depth = depth_of(look, s.dir * s.along);
}
