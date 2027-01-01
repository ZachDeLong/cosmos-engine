//! What survives of rock (research/notes/first-contact.md): a piece of the run that never melted
//! and flies by itself is drawn as one broken block, dark, turning, with melt in its cracks, and
//! a few splinters beside it. The run knows no smaller ones, and none that is larger holds
//! together for an hour.

use crate::bodies::{shone, Body};
use crate::molten;
use crate::noise::{cracks, many, smooth};
use crate::pieces::{Seen, THIN};
use crate::thin::{dice, part, WIDEST};
use crate::{at, corner, pixel, seen, sunlit_once, Flat, Look};
use spirv_std::arch::kill;
use spirv_std::glam::{vec2, vec3, vec4, IVec2, Vec2, Vec3, Vec4};
#[allow(unused_imports)]
use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// The block, and splinters.
pub const EACH: u32 = 4;

/// Whether it is rock that never melted.
pub fn is_whole(one: &Seen) -> f32 {
    if one.made.x == 0.0 {
        smooth(-0.4, -0.8, one.heat.z)
    } else {
        0.0
    }
}

#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn stone_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] k: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(uniform, descriptor_set = 0, binding = 1)] lamp: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] all: &[Seen],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] lists: &[u32],
    #[spirv(descriptor_set = 0, binding = 5)] shade: &Flat,
    #[spirv(descriptor_set = 0, binding = 6)] shines: &Flat,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] bodies: &[Body; 2],
    #[spirv(descriptor_set = 0, binding = 8)] front: &Flat,
    #[spirv(position)] out: &mut Vec4,
    out_uv: &mut Vec2,
    #[spirv(flat)] out_light: &mut Vec4,
    #[spirv(flat)] out_own: &mut Vec4,
    #[spirv(flat)] out_from: &mut Vec4,
) {
    *out = vec4(2.0, 2.0, 0.0, 1.0);
    *out_uv = Vec2::ZERO;
    *out_light = Vec4::ZERO;
    *out_own = Vec4::ZERO;
    *out_from = Vec4::ZERO;
    let one = at(all, at(lists, THIN * (look.tables.w >> 1) + k / EACH));
    let solid = smooth(0.25, 0.7, one.out.w) * is_whole(&one);
    if solid < 0.02 {
        return;
    }
    let n = k % EACH;
    let h = dice(one.made.z as u32, n + 101);
    let g = dice(h, 77);
    let lump = look.lumps.y;
    // Of a piece as wide as it is high the block takes up to its whole width, most take half of
    // it. As many splinters
    // are heavier than m as m^-0.8 (research/notes/ice-look.md, F).
    let luck = part(g, 20);
    let real = if n == 0 {
        lump * (0.24 + 0.38 * luck * luck * luck)
    } else {
        lump * 0.30 * (n as f32 + 1.0).powf(-0.42) * (0.5 + 0.5 * luck)
    };
    let mut x = one.place.truncate();
    if n > 0 {
        let a = 6.2832 * part(h, 0);
        let z = 2.0 * part(h, 10) - 1.0;
        let r = (1.0 - z * z).max(0.0).sqrt();
        x += vec3(r * a.cos(), r * a.sin(), z)
            * (one.speed.w.min(WIDEST * lump) * (0.45 + 0.45 * part(h, 20)));
    }
    let s = seen(look, x);
    if s.z < 0.05 {
        return;
    }
    let u = (s.x / (s.z * look.right.w) * 0.5 + 0.5) * look.size.x;
    let w = (0.5 - s.y / (s.z * look.up.w) * 0.5) * look.size.y;
    if u < 0.0 || w < 0.0 || u >= look.size.x || w >= look.size.y {
        return;
    }
    let first: Vec4 = front.fetch(IVec2::new(u as i32, w as i32));
    let mut shown = solid;
    if first.x > 0.0 {
        shown *= smooth(-0.4, 0.6, (1.0 / first.x - s.z) / lump);
    }
    if look.home[1].w > 0.0 {
        // What has come down lies under the glowing clouds.
        let b = bodies[0].place;
        let high = (x - b.truncate()).length() / b.w.max(1e-3);
        shown *= 1.0 - look.home[1].w * (1.0 - smooth(1.005, 1.05, high));
    }
    let px = pixel(look) * s.z;
    let drawn = real.max(0.75 * px);
    let cover = (real / drawn) * (real / drawn) * shown * smooth(1.0, 4.0, s.z / real);
    if cover < 0.01 {
        return;
    }
    let q = corner(vertex) * 1.05;
    *out = vec4(
        (s.x + q.x * drawn) / look.right.w,
        (s.y + q.y * drawn) / look.up.w,
        0.5 * s.z,
        s.z,
    );
    *out_uv = q;
    let sun = if look.how.x > 0.5 {
        sunlit_once(lamp, shade, x)
    } else {
        1.0
    };
    // How much of its sky the melt fills, and from where.
    let to = bodies[0].place.truncate() - x;
    let share = shone(shines, bodies, x, to * (1.0 / to.length().max(1e-6))).x * (1.0 / 2.6);
    let t = 1e3 * one.heat.x * (1.0 - 0.35 * (1.0 - (-one.made.w / 6.0).exp()));
    *out_light = vec4(sun, cover, share, t);
    // It turns: as fast as what tore it off sheared it, once in one to four hours.
    let fast = (0.35 + 1.1 * part(g, 5)) * if part(h, 5) > 0.5 { 1.0 } else { -1.0 };
    *out_own = vec4(
        part(g, 4) * 57.0,
        part(g, 14) * 41.0,
        drawn / px,
        look.ahead.w * fast,
    );
    *out_from = to.extend(0.0);
}

/// The way that the `k`th face of a stone looks.
fn face(k: u32, seed: Vec2) -> Vec3 {
    let a = seed.x + 2.4 * k as f32 + 0.9 * (seed.y + 1.7 * k as f32).sin();
    let z = 1.0 - (2.0 * k as f32 + 1.0) / 13.0 + 0.10 * (seed.y * 1.3 + 2.9 * k as f32).sin();
    let r = (1.0 - z * z).max(0.0).sqrt();
    vec3(r * a.cos(), r * a.sin(), z)
}

/// `v` turned about the axis `n` by the angle whose cosine and sine these are.
fn about(v: Vec3, n: Vec3, c: f32, s: f32) -> Vec3 {
    v * c + n.cross(v) * s + n * (n.dot(v) * (1.0 - c))
}

/// A broken block: what is within all of thirteen planes, rough, and cracked.
#[spirv(fragment)]
pub fn stone_fs(
    uv: Vec2,
    #[spirv(flat)] light: Vec4,
    #[spirv(flat)] own: Vec4,
    #[spirv(flat)] from: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    out: &mut Vec4,
) {
    let axis = face(5, vec2(own.y, own.x));
    let (s, c) = (own.w.sin(), own.w.cos());
    // The ray as the stone has it.
    let start = about(vec3(uv.x, uv.y, 2.0), axis, c, -s);
    let ray = about(vec3(0.0, 0.0, -1.0), axis, c, -s);
    let (mut near, mut far, mut n) = (-9.0f32, 9.0f32, Vec3::Z);
    let mut k = 0;
    while k < 13 {
        let f = face(k, vec2(own.x, own.y));
        // Longer than it is wide.
        let deep = (0.56 + 0.17 * (own.x * 3.1 + 5.3 * k as f32).sin()) * (1.0 + 0.28 * f.x * f.x);
        let on = f.dot(ray);
        let t = (deep - f.dot(start)) / if on.abs() < 1e-3 { 1e-3 } else { on };
        if on < 0.0 {
            if t > near {
                near = t;
                n = f;
            }
        } else {
            far = far.min(t);
        }
        k += 1;
    }
    let cover = ((far - near) * own.z * 0.5 + 0.3).max(0.0).min(1.0);
    if cover <= 0.0 {
        kill();
    }
    let p = start + ray * near;
    let seed = vec3(own.x, own.y, 3.0);
    // As much detail as it has pixels.
    let rough = if own.z > 2.5 {
        many(p * 2.3 + seed, if own.z > 9.0 { 4 } else { 2 })
    } else {
        Vec4::ZERO
    };
    let n = (n - rough.truncate() * 0.22).normalize();
    let n = about(n, axis, c, s);
    let n = look.right.truncate() * n.x + look.up.truncate() * n.y - look.ahead.truncate() * n.z;
    let albedo = vec3(0.095, 0.085, 0.078) * (1.0 + 1.1 * rough.w).max(0.35);
    let day = look.sun.w * n.dot(look.sun.truncate()).max(0.0) * light.x;
    let to = from.truncate() * (1.0 / from.truncate().length().max(1e-6));
    let share = light.z * (0.25 + 0.75 * n.dot(to)).max(0.0);
    let mut all = albedo * (day + 0.012) + molten::thrown_back(albedo, share);
    // It is as hot inside as the run has it; the outside has cooled.
    let gap = cracks(p * 1.55 + seed + rough.truncate() * 0.06).x;
    let wide = 0.055 + 0.6 / own.z.max(1.0);
    let open = (1.0 - smooth(0.25 * wide, wide, gap)) * smooth(0.25, -0.15, rough.w);
    all += molten::hot(light.w.max(900.0) * 1.12) * (open * (0.055 / wide).min(1.0));
    let much = cover * light.y;
    *out = (all * much).extend(much);
}
