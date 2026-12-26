//! What is very bright spreads a little, as in a lens or an eye: smaller and
//! smaller copies of the picture, put together again.

use crate::Flat;
use spirv_std::glam::{vec2, IVec2, UVec2, Vec2, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::Sampler;

fn at_least_zero(c: Vec4) -> Vec3 {
    // What is not a number would spread too.
    c.truncate().max(Vec3::ZERO).min(Vec3::splat(64.0))
}

/// Half the size. Thirteen looks, so that a bright thread does not flicker as
/// it moves over the pixels.
#[spirv(fragment)]
pub fn less_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 0, binding = 0)] larger: &Flat,
    #[spirv(descriptor_set = 0, binding = 1)] smp: &Sampler,
    out: &mut Vec4,
) {
    let size: UVec2 = larger.query_size_lod(0);
    let to = vec2(1.0 / size.x as f32, 1.0 / size.y as f32);
    let one = |x: f32, y: f32| -> Vec3 {
        let uv = (vec2(at.x, at.y) * 2.0 + vec2(x, y)) * to;
        at_least_zero(larger.sample_by_lod(*smp, uv, 0.0))
    };
    let middle = one(-1.0, -1.0) + one(1.0, -1.0) + one(-1.0, 1.0) + one(1.0, 1.0);
    let sides = one(-2.0, 0.0) + one(2.0, 0.0) + one(0.0, -2.0) + one(0.0, 2.0);
    let corners = one(-2.0, -2.0) + one(2.0, -2.0) + one(-2.0, 2.0) + one(2.0, 2.0);
    *out = (middle * 0.125 + one(0.0, 0.0) * 0.125 + sides * 0.0625 + corners * 0.03125).extend(1.0);
}

/// The smaller copy, enlarged smoothly. Its share is the alpha.
#[spirv(fragment)]
pub fn more_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 0, binding = 0)] smaller: &Flat,
    #[spirv(descriptor_set = 0, binding = 1)] smp: &Sampler,
    out: &mut Vec4,
) {
    *out = enlarged(at, smaller, smp, 0.62);
}

/// Onto the picture itself.
#[spirv(fragment)]
pub fn last_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 0, binding = 0)] smaller: &Flat,
    #[spirv(descriptor_set = 0, binding = 1)] smp: &Sampler,
    out: &mut Vec4,
) {
    *out = enlarged(at, smaller, smp, 0.15);
}

fn enlarged(at: Vec4, smaller: &Flat, smp: &Sampler, share: f32) -> Vec4 {
    let size: UVec2 = smaller.query_size_lod(0);
    let to = vec2(1.0 / size.x as f32, 1.0 / size.y as f32);
    let one = |x: f32, y: f32| -> Vec3 {
        let uv: Vec2 = (vec2(at.x, at.y) * 0.5 + vec2(x, y)) * to;
        let c: Vec4 = smaller.sample_by_lod(*smp, uv, 0.0);
        c.truncate()
    };
    let sides = one(-1.0, 0.0) + one(1.0, 0.0) + one(0.0, -1.0) + one(0.0, 1.0);
    let corners = one(-1.0, -1.0) + one(1.0, -1.0) + one(-1.0, 1.0) + one(1.0, 1.0);
    let c = one(0.0, 0.0) * 0.25 + sides * 0.125 + corners * 0.0625;
    (c * share).extend(share)
}

/// From light to an sRGB window, as `tone_fs` in `cosmos-draw` does it.
#[spirv(fragment)]
pub fn screen_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 0, binding = 0)] hdr: &Flat,
    out: &mut Vec4,
) {
    let c: Vec4 = hdr.fetch(IVec2::new(at.x as i32, at.y as i32));
    let c = c.truncate();
    let curve = |x: f32| {
        let k = 1.0 + 0.5 * x;
        1.0 - 1.0 / (k * k)
    };
    let l = c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let kept = c * (curve(l) / l.max(1e-6));
    let each = Vec3::new(curve(c.x), curve(c.y), curve(c.z));
    let m = each.lerp(kept, 0.6).max(Vec3::ZERO).min(Vec3::ONE);
    // Half a step of noise hides the bands of dark gradients. The factor is the
    // slope of the transfer curve.
    let n = (crate::shape::hash(at.x as i32, at.y as i32, 1) - 0.5) / 255.0;
    let step = Vec3::new(m.x.sqrt(), m.y.sqrt(), m.z.sqrt()) * 1.9 + Vec3::splat(0.077);
    *out = (m + step * n).extend(1.0);
}
