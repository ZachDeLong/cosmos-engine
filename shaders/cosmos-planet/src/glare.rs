//! What glows by its own heat spreads a little over the picture, as in a lens or an eye:
//! smaller and smaller copies of it, put together again. Sunlit ground does not.

use crate::Flat;
use spirv_std::Sampler;
use spirv_std::glam::{UVec2, Vec2, Vec3, Vec4, vec2, vec4};
#[allow(unused_imports)]
use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// How much of the light goes astray.
const SHARE: f32 = 0.13;

#[spirv(vertex)]
pub fn all_vs(#[spirv(vertex_index)] i: u32, #[spirv(position)] out: &mut Vec4) {
    let x = if i == 1 { 3.0 } else { -1.0 };
    let y = if i == 2 { 3.0 } else { -1.0 };
    *out = vec4(x, y, 0.0, 1.0);
}

/// Only what is bright and redder than sunlit clouds, or brighter than those ever are.
fn hot(c: Vec4) -> Vec3 {
    // What is not a number would spread too.
    let c = c.truncate().max(Vec3::ZERO).min(Vec3::splat(30.0));
    let step = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).max(0.0).min(1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let red = step(0.35, 0.70, (c.x - c.z) / c.x.max(1e-4)) * step(0.25, 1.2, c.x);
    c * red.max(step(4.0, 8.0, c.x))
}

fn less(at: Vec4, larger: &Flat, smp: &Sampler, first: bool) -> Vec4 {
    let size: UVec2 = larger.query_size_lod(0);
    let to = vec2(1.0 / size.x as f32, 1.0 / size.y as f32);
    let one = |x: f32, y: f32| -> Vec3 {
        let uv = (vec2(at.x, at.y) * 2.0 + vec2(x, y)) * to;
        let c: Vec4 = larger.sample_by_lod(*smp, uv, 0.0);
        if first { hot(c) } else { c.truncate() }
    };
    let middle = one(-1.0, -1.0) + one(1.0, -1.0) + one(-1.0, 1.0) + one(1.0, 1.0);
    let sides = one(-2.0, 0.0) + one(2.0, 0.0) + one(0.0, -2.0) + one(0.0, 2.0);
    let corners = one(-2.0, -2.0) + one(2.0, -2.0) + one(-2.0, 2.0) + one(2.0, 2.0);
    (middle * 0.125 + one(0.0, 0.0) * 0.125 + sides * 0.0625 + corners * 0.03125).extend(1.0)
}

#[spirv(fragment)]
pub fn first_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 0, binding = 0)] larger: &Flat,
    #[spirv(descriptor_set = 0, binding = 1)] smp: &Sampler,
    out: &mut Vec4,
) {
    *out = less(at, larger, smp, true);
}

#[spirv(fragment)]
pub fn less_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 0, binding = 0)] larger: &Flat,
    #[spirv(descriptor_set = 0, binding = 1)] smp: &Sampler,
    out: &mut Vec4,
) {
    *out = less(at, larger, smp, false);
}

fn more(at: Vec4, smaller: &Flat, smp: &Sampler) -> Vec3 {
    let size: UVec2 = smaller.query_size_lod(0);
    let to = vec2(1.0 / size.x as f32, 1.0 / size.y as f32);
    let one = |x: f32, y: f32| -> Vec3 {
        let uv: Vec2 = (vec2(at.x, at.y) * 0.5 + vec2(x, y)) * to;
        let c: Vec4 = smaller.sample_by_lod(*smp, uv, 0.0);
        c.truncate()
    };
    let sides = one(-1.0, 0.0) + one(1.0, 0.0) + one(0.0, -1.0) + one(0.0, 1.0);
    let corners = one(-1.0, -1.0) + one(1.0, -1.0) + one(-1.0, 1.0) + one(1.0, 1.0);
    one(0.0, 0.0) * 0.25 + sides * 0.125 + corners * 0.0625
}

/// The smaller copy over the larger one. Its share is the alpha.
#[spirv(fragment)]
pub fn more_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 0, binding = 0)] smaller: &Flat,
    #[spirv(descriptor_set = 0, binding = 1)] smp: &Sampler,
    out: &mut Vec4,
) {
    *out = (more(at, smaller, smp) * 0.6).extend(0.6);
}

/// Added to the picture itself.
#[spirv(fragment)]
pub fn last_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 0, binding = 0)] smaller: &Flat,
    #[spirv(descriptor_set = 0, binding = 1)] smp: &Sampler,
    out: &mut Vec4,
) {
    *out = (more(at, smaller, smp) * SHARE).extend(0.0);
}
