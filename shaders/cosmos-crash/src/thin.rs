//! What flies by itself. Such a piece is a lump hundreds of kilometres wide in the
//! simulation, and stands for a cloud of drops, stones, dust and vapour. It is drawn as
//! many small drops in the room that it has, and as a wide faint cloud, with about the light
//! of one lump: many of them together make a sheet.

use crate::bodies::{shone, Body};
use crate::noise::smooth;
use crate::pieces::{Seen, THIN};
use crate::{at, corner, cut, cuts, glow, pixel, seen, sunlit_once, Flat, Look};
use spirv_std::arch::kill;
use spirv_std::glam::{vec2, vec3, vec4, IVec2, Vec2, Vec3, Vec4};
#[allow(unused_imports)]
use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// Drops are never spread wider than so many lumps.
pub const WIDEST: f32 = 9.0;

/// How hot it is drawn: drops cool in some hours, and sooner where there are few of them to
/// keep each other warm. Painted.
pub fn cooled(one: &Seen) -> f32 {
    let thin = (one.speed.w / one.place.w.max(1e-6) - 1.5).max(0.0);
    let gone = 1.0 - (-one.made.w * (1.0 + 1.5 * thin) / 7.0).exp();
    1e3 * one.heat.x * (1.0 - 0.6 * gone)
}

/// The colour of its dust and stones.
fn pale(look: &Look, one: &Seen) -> Vec3 {
    if one.made.x > 0.5 {
        vec3(0.22, 0.22, 0.23)
    } else if one.made.x < -0.5 {
        vec3(0.62, 0.68, 0.74)
    } else {
        look.ground[0].truncate() * 1.3
    }
}

fn lit_all_round(
    look: &Look,
    lamp: &Look,
    shade: &Flat,
    shines: &Flat,
    bodies: &[Body; 2],
    x: Vec3,
    out: Vec3,
) -> Vec3 {
    // The side of a cloud that looks at the Sun is brighter than the other.
    let mut sun = look.sun.w * 0.3 * (0.6 + 0.9 * out.dot(look.sun.truncate())).max(0.1);
    if look.how.x > 0.5 {
        sun *= sunlit_once(lamp, shade, x);
    }
    Vec3::splat(sun + 0.004) + shone(shines, bodies, x, Vec3::ZERO)
}

/// Where the corner of a square goes that is drawn out along the way of a piece.
fn drawn_out(look: &Look, v: Vec3, wide: f32, q: Vec2) -> (Vec2, f32) {
    let way = vec2(v.dot(look.right.truncate()), v.dot(look.up.truncate())) * (0.35 * wide);
    let far = way.length();
    let long = far.min(1.2 * wide);
    let along = if far > 1e-6 {
        way * (1.0 / far)
    } else {
        vec2(1.0, 0.0)
    };
    let c = along * (q.x * (wide + long)) + vec2(-along.y, along.x) * (q.y * wide);
    (c, long)
}

#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn cloud_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] k: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(uniform, descriptor_set = 0, binding = 1)] lamp: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] colours: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] all: &[Seen],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] lists: &[u32],
    #[spirv(descriptor_set = 0, binding = 5)] shade: &Flat,
    #[spirv(descriptor_set = 0, binding = 6)] shines: &Flat,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] bodies: &[Body; 2],
    #[spirv(position)] out: &mut Vec4,
    out_uv: &mut Vec2,
    #[spirv(flat)] out_light: &mut Vec4,
    #[spirv(flat)] out_deep: &mut Vec2,
) {
    *out = vec4(2.0, 2.0, 0.0, 1.0);
    *out_uv = Vec2::ZERO;
    *out_light = Vec4::ZERO;
    *out_deep = Vec2::ZERO;
    let one = at(all, at(lists, THIN * (look.tables.w >> 1) + k));
    let x = one.place.truncate();
    let s = seen(look, x);
    if s.z < 0.05 {
        return;
    }
    let (room, lump, vapour) = (one.speed.w, one.place.w, one.heat.y);
    // Vapour fills the room and more, dust stays closer.
    let wide = (room * (0.9 + 0.5 * vapour)).max(lump).min(WIDEST * lump);
    let share = lump / wide;
    let thick = look.heavy.z * (1.0 - vapour) + look.heavy.w * vapour;
    // Far from all others there is too little of it to be seen as a cloud.
    let least = if look.inside.z > 0.5 { 1.9 } else { 3.5 };
    let lost = smooth(least, 2.6 * least, room / lump);
    let mut deep = share * share * smooth(0.1, 0.7, one.out.w) * thick * (1.0 - lost);
    if look.home[1].w > 0.0 {
        // What falls into the glowing clouds is part of them.
        let b = bodies[0].place;
        let high = (x - b.truncate()).length() / b.w.max(1e-3);
        deep *= 1.0 - (1.5 * look.home[1].w).min(1.0) * (1.0 - smooth(1.15, 2.2, high));
    }
    if deep < 2e-4 {
        return;
    }
    let from = lit_all_round(look, lamp, shade, shines, bodies, x, one.out.truncate());
    let t = cooled(&one);
    let own = pale(look, &one).lerp(vec3(0.24, 0.18, 0.14), vapour);
    let light = own * from + glow(look, colours, t) * (0.35 + 0.25 * vapour);
    // Close to the eye it would fill the picture.
    let near = smooth(1.0, 4.0, s.z / wide);
    let q = corner(vertex) * 1.9;
    let (c, long) = drawn_out(look, one.speed.truncate(), wide, q);
    *out = vec4(
        (s.x + c.x) / look.right.w,
        (s.y + c.y) / look.up.w,
        0.5 * s.z,
        s.z,
    );
    *out_uv = q;
    let deep = deep * near * wide / (wide + long);
    *out_light = (light * deep).extend(deep);
    *out_deep = vec2(s.z, wide);
}

#[spirv(fragment)]
pub fn cloud_fs(
    #[spirv(frag_coord)] frag: Vec4,
    uv: Vec2,
    #[spirv(flat)] light: Vec4,
    #[spirv(flat)] deep: Vec2,
    #[spirv(descriptor_set = 1, binding = 0)] front: &Flat,
    out: &mut Vec4,
) {
    let mut own = (-uv.dot(uv) / 0.75).exp() - 0.008;
    let first: Vec4 = front.fetch(IVec2::new((frag.x * 4.0) as i32, (frag.y * 4.0) as i32));
    if first.x > 0.0 {
        // How much of it lies before the surface.
        let before = (1.0 / first.x - deep.x) / deep.y;
        own *= smooth(-1.0, 1.0, before);
    }
    if own < 1e-5 {
        kill();
    }
    *out = light * own;
}

pub fn dice(a: u32, b: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9e37_79b1) ^ b.wrapping_mul(0x85eb_ca77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^ h >> 15
}

pub fn part(h: u32, s: u32) -> f32 {
    (h >> s & 1023) as f32 / 1023.0
}

/// Where something is `late` units of time from now that falls around a world as heavy as the
/// Earth for its size, and how fast.
fn falls(x: Vec3, v: Vec3, wide: f32, late: f32) -> (Vec3, Vec3) {
    let gm = wide * wide * wide;
    let dt = 0.25 * late;
    let (mut x, mut v) = (x, v);
    let mut k = 0;
    while k < 4 {
        x += v * (0.5 * dt);
        let r = x.length().max(0.6 * wide);
        v -= x * (gm * dt / (r * r * r));
        x += v * (0.5 * dt);
        k += 1;
    }
    (x, v)
}

/// How far from its middle a drop is drawn.
const EDGE: f32 = 1.6;

/// A triangle around the square of [`corner`]: half as many corners to work out, and what
/// matters with tens of millions of drops is their corners. What is outside the square is left
/// out in [`spray_fs`].
fn around(i: u32) -> Vec2 {
    vec2(
        if i == 1 { 3.0 } else { -1.0 },
        if i == 2 { 3.0 } else { -1.0 },
    )
}

/// One drop or stone of a piece that flies by itself.
#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn spray_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] k: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(uniform, descriptor_set = 0, binding = 1)] lamp: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] colours: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] all: &[Seen],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] lists: &[u32],
    #[spirv(descriptor_set = 0, binding = 5)] shade: &Flat,
    #[spirv(descriptor_set = 0, binding = 6)] shines: &Flat,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] bodies: &[Body; 2],
    #[spirv(descriptor_set = 0, binding = 8)] front: &Flat,
    #[spirv(position)] out: &mut Vec4,
    out_uv: &mut Vec2,
    #[spirv(flat)] out_light: &mut Vec4,
) {
    *out = vec4(2.0, 2.0, 0.0, 1.0);
    *out_uv = Vec2::ZERO;
    *out_light = Vec4::ZERO;
    let many = look.more.y as u32;
    let one = at(all, at(lists, THIN * (look.tables.w >> 1) + k / many));
    let solid = smooth(0.25, 0.9, one.out.w) * (1.0 - smooth(0.2, 0.7, one.heat.y));
    if solid < 0.02 {
        return;
    }
    let h = dice(one.made.z as u32, k % many + 1);
    let g = dice(h, 77);
    // Somewhere in its room, most of them near the middle, and drawn out along its way.
    let a = 6.2832 * part(h, 0);
    let z = 2.0 * part(h, 10) - 1.0;
    let far = part(h, 20);
    let out_of = (1.0 - z * z).max(0.0).sqrt();
    let lump = one.place.w;
    let room = one.speed.w.min(WIDEST * lump);
    let wide = room * (0.25 + 1.05 * far * far.sqrt());
    let v = one.speed.truncate();
    let fast = v.length();
    let way = v * (1.0 / fast.max(1e-6));
    let long = if look.inside.z > 0.5 { 2.6 } else { 0.9 };
    let mut x = one.place.truncate();
    let mut goes = way;
    let aside = vec3(out_of * a.cos(), out_of * a.sin(), z);
    // How fast it comes down.
    let mut sinks = 0.0;
    // What is alone is drawn out along the way that it falls on: it left with not quite one
    // speed, and what is faster is ahead.
    let b = bodies[0].place;
    let alone = if look.inside.z > 0.5 && b.w > 0.0 {
        // After some hours they are dots again: a stroke costs more than it shows.
        smooth(1.8, 4.5, one.speed.w / lump) * smooth(27.0, 14.0, one.made.w)
    } else {
        0.0
    };
    if alone > 0.0 {
        let late = (part(g, 0) + part(g, 10) - 1.0) * (0.10 + 0.22 * one.made.w.min(3.0)) * alone;
        // What a piece stands for flies apart as the pieces do: what is off its middle by so much
        // has got there since it was torn off, and is so much faster to that side. To all sides
        // alike, so the push of all is that of the piece (research/notes/first-contact.md).
        let off = aside * (0.75 * wide * alone);
        let more = off * (1.0 / (one.made.w + 0.35));
        let from = v - bodies[0].speed.truncate() + more;
        let (x1, v1) = falls(x - b.truncate() + off, from, b.w, late);
        x = b.truncate() + x1;
        goes = v1 * (1.0 / v1.length().max(1e-6));
        sinks = -v1.dot(x1) / x1.length().max(1e-6);
    }
    x += aside * (wide * (1.0 - alone))
        + way * (room * long * (part(g, 0) + part(g, 10) - 1.0) * fast.min(1.0) * (1.0 - alone));
    if cuts(look) && cut(look, x) > 0.0 {
        return;
    }
    let s = seen(look, x);
    if s.z < 0.05 {
        return;
    }
    // Behind a surface it is not seen.
    let u = (s.x / (s.z * look.right.w) * 0.5 + 0.5) * look.size.x;
    let w = (0.5 - s.y / (s.z * look.up.w) * 0.5) * look.size.y;
    if u < 0.0 || w < 0.0 || u >= look.size.x || w >= look.size.y {
        return;
    }
    let first: Vec4 = front.fetch(IVec2::new(u as i32, w as i32));
    let mut shown = 1.0;
    if first.x > 0.0 {
        // What falls onto a surface belongs to it.
        shown = smooth(1.0, 4.0, (1.0 / first.x - s.z) / lump);
        if shown <= 0.0 {
            return;
        }
    }
    // What comes down lights up again where the air was, some hundred kilometres up.
    let mut enters = 0.0;
    if look.inside.z > 0.5 && b.w > 0.0 {
        let high = (x - b.truncate()).length() / b.w;
        enters = smooth(1.09, 1.02, high) * smooth(0.10, 0.35, sinks);
        shown *= 1.0 - look.home[1].w * (1.0 - smooth(1.005, 1.05, high)) * (1.0 - 0.8 * enters);
    }
    // Few are large.
    let size = part(g, 20);
    let size = if look.inside.z > 0.5 {
        0.012 + 0.07 * size * size * size * size
    } else {
        0.025 + 0.13 * size * size * size * size
    };
    let px = pixel(look) * s.z;
    let real = lump * size;
    let drawn = real.max(0.6 * px).min(2.6 * px);
    // All drops of a piece have as much surface as a ball of it, and some more.
    let light = (real / drawn).min(1.0);
    let lost = smooth(3.5, WIDEST, one.speed.w / lump);
    let few = if look.inside.z > 0.5 { 0.22 } else { 1.0 };
    let light = light
        * light
        * solid
        * shown
        * (1.0 - 0.75 * lost * (1.0 - alone))
        * look.lit.x
        * few
        * (1.0 + alone * (0.6 + 9.0 * smooth(1.2, 3.5, one.made.w)))
        * (1.0 + 5.0 * enters);
    if light < 0.004 {
        return;
    }
    let from = lit_all_round(look, lamp, shade, shines, bodies, x, one.out.truncate());
    // Small ones cool first.
    let t = cooled(&one) * (0.80 + 0.35 * part(g, 5) + 0.8 * size);
    let t = t.max(2250.0 * enters);
    let own = pale(look, &one) * from * 0.8 + glow(look, colours, t);
    let q = around(vertex) * EDGE;
    // A stroke along its way: together they are a curved trail.
    let on = vec2(
        goes.dot(look.right.truncate()),
        goes.dot(look.up.truncate()),
    );
    let far = on.length().max(1e-4);
    let on = on * (1.0 / far);
    let stroke = drawn
        + alone * far * 0.030 * (0.3 + part(h, 5)) * (0.35 + 0.65 * smooth(0.3, 2.0, one.made.w));
    let light = light * (drawn / stroke).sqrt();
    let c = on * (q.x * stroke) + vec2(-on.y, on.x) * (q.y * drawn);
    *out = vec4(
        (s.x + c.x) / look.right.w,
        (s.y + c.y) / look.up.w,
        0.5 * s.z,
        s.z,
    );
    *out_uv = q;
    *out_light = (own * light).extend(light.min(1.0));
}

#[spirv(fragment)]
pub fn spray_fs(uv: Vec2, #[spirv(flat)] light: Vec4, out: &mut Vec4) {
    let own = (-uv.dot(uv) / 0.7).exp();
    if own < 0.02 || uv.x > EDGE || uv.y > EDGE {
        kill();
    }
    *out = light * own;
}
