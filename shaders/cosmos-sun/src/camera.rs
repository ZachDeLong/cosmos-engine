//! The camera of the grade "Extreme": several samples of a picture are put
//! together, bright light spreads far, and film turns light into colour.

use crate::extreme::Extra;
use crate::shape::{hash, step};
use crate::Flat;
use spirv_std::glam::{vec2, vec3, IVec2, UVec2, Vec2, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::Sampler;

/// One sample more onto the sum. The share of each is the blend's constant.
#[spirv(fragment)]
pub fn add_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 0, binding = 0)] one: &Flat,
    out: &mut Vec4,
) {
    let c: Vec4 = one.fetch(IVec2::new(at.x as i32, at.y as i32));
    // What is not a number would stay.
    *out = c
        .truncate()
        .max(Vec3::ZERO)
        .min(Vec3::splat(200.0))
        .extend(1.0);
}

/// The smaller copy enlarged onto the larger one, so that every size of copy
/// has its part. Its share is the alpha.
#[spirv(fragment)]
pub fn wide_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 0, binding = 0)] smaller: &Flat,
    #[spirv(descriptor_set = 0, binding = 1)] smp: &Sampler,
    out: &mut Vec4,
) {
    *out = (soft(vec2(at.x, at.y) * 0.5, smaller, smp) * 0.60).extend(0.60);
}

fn soft(at: Vec2, from: &Flat, smp: &Sampler) -> Vec3 {
    let size: UVec2 = from.query_size_lod(0);
    let to = vec2(1.0 / size.x as f32, 1.0 / size.y as f32);
    let one = |x: f32, y: f32| -> Vec3 {
        let c: Vec4 = from.sample_by_lod(*smp, (at + vec2(x, y)) * to, 0.0);
        c.truncate()
    };
    let sides = one(-1.0, 0.0) + one(1.0, 0.0) + one(0.0, -1.0) + one(0.0, 1.0);
    let corners = one(-1.0, -1.0) + one(1.0, -1.0) + one(-1.0, 1.0) + one(1.0, 1.0);
    one(0.0, 0.0) * 0.25 + sides * 0.125 + corners * 0.0625
}

/// Light onto film: the colour of the other grades (`screen_fs`), but dark
/// places keep their depth, and what is very bright goes through gold to white.
fn film(c: Vec3) -> Vec3 {
    // Much red light stains the green and then the blue layer too, so an ember that is
    // bright enough is gold, and then white. White light stays as it is.
    let red = c.x.max(1e-4);

    let c = vec3(
        c.x,
        c.y + (1.0 - (c.y / red).min(1.0)) * 0.20 * red * step(1.0, 14.0, red),
        c.z + (1.0 - (c.z / red).min(1.0)) * 0.24 * red * step(4.0, 34.0, red),
    );
    let curve = |x: f32| {
        let k = 1.0 + 0.5 * x;
        let y = 1.0 - 1.0 / (k * k);
        // A toe.
        y * (y + 0.02) / (y + 0.075)
    };
    let l = c.dot(vec3(0.2126, 0.7152, 0.0722));
    let kept = c * (curve(l) / l.max(1e-6));
    let each = vec3(curve(c.x), curve(c.y), curve(c.z));
    let keep = 0.62 * (1.0 - step(1.2, 9.0, l));
    each.lerp(kept, keep)
}

#[spirv(fragment)]
pub fn camera_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 0, binding = 0)] sum: &Flat,
    #[spirv(descriptor_set = 0, binding = 1)] smp: &Sampler,
    #[spirv(descriptor_set = 1, binding = 0)] wide: &Flat,
    #[spirv(uniform, descriptor_set = 2, binding = 0)] x: &Extra,
    out: &mut Vec4,
) {
    let c: Vec4 = sum.fetch(IVec2::new(at.x as i32, at.y as i32));
    let size: UVec2 = sum.query_size_lod(0);
    let size = vec2(size.x as f32, size.y as f32);
    let far = soft(vec2(at.x, at.y) * 0.5, wide, smp);
    // Light that has gone through the film and back is redder.
    let far = far * vec3(1.08, 0.94, 0.80);
    let share = x.camera.y;
    let c = c.truncate() * (1.0 - share) + far * share;
    let q = (vec2(at.x, at.y) - size * 0.5) * (1.0 / size.y);
    let shade = 1.0 - x.camera.z * (q.dot(q) * 1.1).min(1.0);
    let light = x.camera.x * shade;
    let m = film(crate::fire::gild(c * light, light))
        .max(Vec3::ZERO)
        .min(Vec3::ONE);
    // Grain of film, which also hides the steps of dark gradients.
    let seed = x.march.w as i32;
    let n =
        hash(at.x as i32, at.y as i32, 1 + seed) + hash(at.x as i32, at.y as i32, 977 + seed) - 1.0;
    let l = m.dot(vec3(0.2126, 0.7152, 0.0722)).sqrt();
    let much = 1.0 / 255.0 + x.camera.w * (0.35 + l * (1.0 - l) * 2.0) / 255.0;
    // The factor is the slope of the transfer curve.
    let slope = vec3(m.x.sqrt(), m.y.sqrt(), m.z.sqrt()) * 1.9 + Vec3::splat(0.077);
    *out = (m + slope * (0.7 * n * much)).extend(1.0);
}
