//! Fragments of broken ice (research/notes/ice-look.md, F). A loose piece that never melted is
//! some 36 km wide and stands for many: by the law of how ice breaks its largest is half as
//! wide, the next 0.76, 0.64 and 0.57 of that. Each has flat faces, a lit side and a dark one.

use crate::bodies::Body;
use crate::cloud::{drawn, far_along, light_in, spread, Box3};
use crate::ice::{cooled, hot, tint};
use crate::noise::smooth;
use crate::pieces::{Seen, THIN};
use crate::thin::{dice, part};
use crate::{at, corner, pixel, seen, sunlit_by, Flat, Look};
use spirv_std::arch::kill;
use spirv_std::glam::{vec2, vec3, vec4, IVec2, Vec2, Vec3, Vec4};
#[allow(unused_imports)]
use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// How large the `k`th fragment is, over the largest: as many are larger than m as m^-0.8.
fn size(k: u32) -> f32 {
    (k as f32 + 1.0).powf(-0.40)
}

#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn chip_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] k: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(uniform, descriptor_set = 0, binding = 1)] lamp: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] all: &[Seen],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] lists: &[u32],
    #[spirv(descriptor_set = 0, binding = 4)] shade: &Flat,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] bodies: &[Body; 2],
    #[spirv(descriptor_set = 0, binding = 6)] front: &Flat,
    #[spirv(descriptor_set = 0, binding = 7)] cloud: &Box3,
    #[spirv(descriptor_set = 0, binding = 8)] smp: &spirv_std::Sampler,
    #[spirv(position)] out: &mut Vec4,
    out_uv: &mut Vec2,
    #[spirv(flat)] out_light: &mut Vec4,
    #[spirv(flat)] out_own: &mut Vec4,
) {
    *out = vec4(2.0, 2.0, 0.0, 1.0);
    *out_uv = Vec2::ZERO;
    *out_light = Vec4::ZERO;
    *out_own = Vec4::ZERO;
    let many = look.more.y as u32;
    let one = at(all, at(lists, THIN * (look.tables.w >> 1) + k / many));
    let solid = smooth(0.3, 0.8, one.out.w) * (1.0 - smooth(0.2, 0.6, one.heat.z));
    if solid < 0.02 {
        return;
    }
    let n = k % many;
    let h = dice(one.made.z as u32, n + 1);
    let g = dice(h, 77);
    let a = 6.2832 * part(h, 0);
    let z = 2.0 * part(h, 10) - 1.0;
    let flat = (1.0 - z * z).max(0.0).sqrt();
    let lump = one.made.y;
    let x = one.place.truncate()
        + vec3(flat * a.cos(), flat * a.sin(), z) * (spread(&one, bodies) * part(h, 20).powf(0.4))
        + drawn(&one, bodies) * (part(g, 0) + part(g, 10) - 1.0);
    let s = seen(look, x);
    if s.z < 0.05 * look.hit.w {
        return;
    }
    let u = (s.x / (s.z * look.right.w) * 0.5 + 0.5) * look.size.x;
    let w = (0.5 - s.y / (s.z * look.up.w) * 0.5) * look.size.y;
    if u < 0.0 || w < 0.0 || u >= look.size.x || w >= look.size.y {
        return;
    }
    // No two pieces broke alike.
    let luck = part(g, 20);
    let real = 0.26 * lump * size(n) * (0.25 + 0.75 * luck * luck);
    let first: Vec4 = front.fetch(IVec2::new((0.5 * u) as i32, (0.5 * w) as i32));
    if first.x > 0.0 && 1.0 / first.x < s.z + 0.5 * real {
        return;
    }
    let px = pixel(look) * s.z;
    let shown = real.max(0.75 * px);
    // Too small for a pixel it covers a part of one.
    let near = 0.45 * look.how.w;
    let cover = (real / shown) * (real / shown) * solid * smooth(0.4 * near, 0.7 * near, s.z);
    // The fog before it.
    let eye = look.eye.truncate() - x;
    let to = eye * (1.0 / eye.length());
    let clear = far_along(look, cloud, smp, x, to);
    let clear = (-(1.0 / clear - 1.0) * 0.9).exp();
    if cover * clear < 0.01 {
        return;
    }
    let sun = look.sun.truncate();
    let lit = far_along(look, cloud, smp, x, sun)
        * sunlit_by(lamp, shade, x, 0.02 * look.hit.w, 0.05 * look.hit.w);
    let q = corner(vertex) * 1.05;
    *out = vec4(
        (s.x + q.x * shown) / look.right.w,
        (s.y + q.y * shown) / look.up.w,
        0.5 * s.z,
        s.z,
    );
    *out_uv = q;
    let around = light_in(look, cloud, smp, x + to * look.haze.w);
    let lit = lit.max(around);
    let rocky = if one.made.x < -0.5 { 0.0 } else { 1.0 };
    let t = cooled(1e3 * one.heat.x, one.made.w);
    *out_light = vec4(lit, cover * clear, rocky, around);
    *out_own = vec4(part(g, 4) * 57.0, part(g, 14) * 41.0, shown / px, t);
}

/// The way that the `k`th face of a stone looks.
fn face(k: u32, seed: Vec2) -> Vec3 {
    let a = seed.x + 2.4 * k as f32 + 0.9 * (seed.y + 1.7 * k as f32).sin();
    let z = 1.0 - (2.0 * k as f32 + 1.0) / 11.0 + 0.09 * (seed.y * 1.3 + 2.9 * k as f32).sin();
    let r = (1.0 - z * z).max(0.0).sqrt();
    vec3(r * a.cos(), r * a.sin(), z)
}

/// A stone with flat faces: what is within all of eleven planes, seen from the front.
#[spirv(fragment)]
pub fn chip_fs(
    uv: Vec2,
    #[spirv(flat)] light: Vec4,
    #[spirv(flat)] own: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    out: &mut Vec4,
) {
    let from = vec3(uv.x, uv.y, 2.0);
    let (mut near, mut far, mut n) = (-9.0f32, 9.0f32, Vec3::Z);
    let mut k = 0;
    while k < 11 {
        let f = face(k, vec2(own.x, own.y));
        let deep = 0.62 + 0.2 * (own.x * 3.1 + 5.3 * k as f32).sin();
        // Along the ray -z: where it goes in or out of this plane.
        let t = (f.dot(from) - deep) / if f.z.abs() < 1e-3 { 1e-3 } else { f.z };
        if f.z > 0.0 {
            if t > near {
                near = t;
                n = f;
            }
        } else {
            far = far.min(t);
        }
        k += 1;
    }
    // Its edge as soft as a pixel.
    let cover = ((far - near) * own.z * 0.5 + 0.3).max(0.0).min(1.0);
    if cover <= 0.0 {
        kill();
    }
    let n = look.right.truncate() * n.x + look.up.truncate() * n.y - look.ahead.truncate() * n.z;
    // Its dark side has light from the fog around it.
    let day = n.dot(look.sun.truncate()).max(0.0);
    let day = (0.45 + 0.55 * day) * light.w + day * (light.x - light.w) + 0.03;
    let bright = 0.89 - 0.76 * light.z;
    let c = tint(light.z) * (bright * look.lit.w * look.sun.w * day) + hot(look, own.w) * light.z;
    let much = cover * light.y;
    *out = (c * much).extend(much);
}
