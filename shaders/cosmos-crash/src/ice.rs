//! Moons of ice that break (research/notes/ice-look.md). Broken ice is white and thick, and
//! only the Sun lights it. Nothing here is painted because of where or when it is: a pixel
//! shows what its pieces are made of, how hot they are, and how much light their matter stops.
//!
//! The order is that of `lib.rs`: `look_cs`, `sum_vs`, `front_vs` (of `surface.rs`), `puff_vs`,
//! then what is loose: `cloud.rs` and `chips.rs`, and `over_fs` at the end.
//!
//! Lengths are in radii of the larger moon (`look.hit.w`), not in those of the Earth.

use crate::bodies::{back, turn_of, turned, turned_back, Body, ROWS};
use crate::cloud::{far_along, light_in, Box3, ROUGH};
use crate::noise::{many_down_to, smooth};
use crate::pieces::{into, Args, Seen, COARSE, FINE, FRONT, THIN};
use crate::{at, corner, made, pixel, put, rock, seen, Cube, Flat, Look, Table};
use spirv_std::arch::kill;
use spirv_std::glam::{vec2, vec3, vec4, IVec2, UVec3, UVec4, Vec2, Vec3, Vec4};
#[allow(unused_imports)]
use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// Where the smaller moon is kept beside the larger one, so that places alone tell them apart
/// (`scene::dyed`).
const ASIDE: Vec3 = vec3(7.0, 3.0, -5.0);

/// From so far away the Sun looks on it (`scene::told`).
const FAR: f32 = 300.0;

/// The colour of clean broken ice: Enceladus sends back 0.97 times as much red as blue.
pub const PURE: Vec3 = vec3(0.985, 1.0, 1.012);
/// That of the rock inside.
const DARK: Vec3 = vec3(1.05, 1.0, 0.93);

/// How bright a thick heap of broken ice is if this share of all surfaces in it is rock. Light
/// that is thrown on many times meets the rock sooner or later: one percent makes it grey.
pub fn white(rock: f32) -> f32 {
    0.97 / (1.0 + 12.4 * rock.max(0.0).powf(0.68))
}

/// The same for ground, where rock alone has 0.13.
fn bare(rock: f32) -> f32 {
    0.13 + 0.76 * ((white(rock) - 0.0724) / 0.8976).max(0.0)
}

pub fn tint(rock: f32) -> Vec3 {
    PURE.lerp(DARK, rock.max(0.0).min(1.0).sqrt())
}

/// The light of a hot body beside sunlit ice, as the eye weighs it. `look.lit.z`: what one
/// candela on a square metre is worth in this picture.
pub fn hot(look: &Look, kelvin: f32) -> Vec3 {
    let much = (25.045 - 24_113.0 / kelvin.max(500.0)).exp() * look.lit.z;
    if much < 2e-4 {
        return Vec3::ZERO;
    }
    let low = smooth(900.0, 2600.0, kelvin);
    vec3(1.0, 0.16 + 0.42 * low, 0.02 + 0.22 * low * low) * (much / (1.0 + much / 12.0))
}

/// How warm a drop or a crust of some centimetres is after so long in the open: its own light
/// cools it, from 2,000 to 1,000 K in ten minutes. A unit of time has 13.4.
pub fn cooled(kelvin: f32, long: f32) -> f32 {
    let k = 1e-3 * kelvin.max(50.0);
    1e3 * (1.0 / (1.0 / (k * k * k) + 1.18 * long)).powf(1.0 / 3.0)
}

/// What each piece looks like now, and into which lists it goes. Kept from one picture to the
/// next (`skins`): how much of it was ever molten, how long it has flown by itself, how long
/// it has lain open, and how much of it became vapour.
#[spirv(compute(threads(64)))]
#[allow(clippy::too_many_arguments)]
pub fn look_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] guess: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] clock: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] state: &[UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] dense: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] lean: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] tables: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] all: &mut [Seen],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 9)] skins: &mut [Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 10)] lists: &mut [u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 11)] args: &mut Args,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 12)] bodies: &[Body; 2],
) {
    let i = id.x;
    let count = look.tables.w >> 1;
    if i >= count {
        return;
    }
    let p = at(place, i);
    if p.w <= 0.0 {
        return;
    }
    let (v, e) = (at(guess, i), at(dense, i));
    let number = at(state, i).z;
    let iron = (number as f32) < look.size.z;
    let ice = (number as f32) >= look.lumps.w;
    let (heavy, lump, from, kind) = if iron {
        (look.heavy.x, look.lumps.x, look.tables.x, 1.0)
    } else if ice {
        (look.heavy.y, look.lumps.z, look.tables.z, -1.0)
    } else {
        (1.0, look.lumps.y, look.tables.y, 0.0)
    };
    let late = look.ahead.w - clock[0] as f32 * look.eye.w;
    let x = p.truncate() + v.truncate() * late.max(-0.05).min(0.05);
    let own = made::law::look(
        &Table { all: tables, from },
        e.x * heavy * rock::DENSE,
        v.w * rock::HEAT,
    );
    let g = at(lean, i).truncate();
    let edge = g.length() * p.w / e.x.max(1e-30);
    let room = (look.size.w / e.x.max(1e-20)).powf(1.0 / 3.0);
    // Broken ice hides what is behind it long after its pieces have parted.
    let alone = smooth(1.35, 2.20, room / lump);
    // Sheets that hang in front of the eye turn to fog, which is thinned out there. Not what
    // still belongs to one of the two.
    let from_eye = x - look.eye.truncate();
    let (a, b) = (bodies[0].place, bodies[1].place);
    let of_it = 1.5 - 0.6 * smooth(0.3, 1.0, 24.0 * look.home[2].w);
    let beside =
        ((x - a.truncate()).length() - of_it * a.w).min((x - b.truncate()).length() - of_it * b.w);
    let alone = if beside > 0.0 {
        alone.max(smooth(0.8, 0.6, from_eye.length() / look.how.w))
    } else {
        alone
    };
    // What flies close by the eye would hide all the rest.
    let close = from_eye.length() < 0.6 * look.how.w && alone > 0.03;

    let dt = look.how.z;
    let mut skin = at(skins, number).max(Vec4::ZERO);
    let molten = if own.vapour > 0.99 { 1.0 } else { own.melt };
    skin.x = skin.x.max(molten);
    skin.w = skin.w.max(own.vapour);
    skin.y = if alone > 0.5 {
        skin.y + dt
    } else {
        (skin.y - 4.0 * dt).max(0.0)
    };
    skin.z = if edge > 0.3 || alone > 0.5 {
        skin.z + dt
    } else {
        (skin.z - 4.0 * dt).max(0.0)
    };
    put(skins, number, skin);

    // Wide enough that neighbours melt into one surface, also when they begin to part.
    let wide = room.max(0.75 * lump).min(2.3 * lump) * (1.32 - 0.25 * alone);
    let sure = smooth(0.1, 0.5, edge);
    let out = g * (-sure / g.length().max(1e-20));
    put(
        all,
        i,
        Seen {
            place: x.extend(wide),
            out: out.extend(alone),
            heat: vec4(1e-3 * own.kelvin, skin.w, skin.x, skin.z),
            speed: v.truncate().extend(room),
            made: vec4(kind, lump, number as f32, skin.y),
        },
    );
    let s = seen(look, x);
    let one = pixel(look) * s.z;
    let rim = 3.0 * room.max(wide).min(9.0 * lump);
    let inside = s.z > 0.02 * look.hit.w
        && s.x.abs() < look.right.w * s.z * 1.02 + rim
        && s.y.abs() < look.up.w * s.z * 1.02 + rim;
    if edge > 0.1 && alone < 0.98 && !close {
        if alone < 0.6 {
            into(args, lists, count, FRONT, i);
        }
        let away = out.dot(x - look.eye.truncate()) > 0.45 * s.z;
        if inside && !away {
            let list = if wide > 16.0 * one { COARSE } else { FINE };
            into(args, lists, count, list, i);
        }
    }
    if alone > 0.02 && inside {
        into(args, lists, count, THIN, i);
    }
}

/// Which moon a piece came from.
fn second(dye: &[Vec4], one: &Seen) -> bool {
    at(dye, one.made.z as u32).x > 3.5
}

/// Where the two moons are and how they turn, as `bodies::sum_vs`, from every fourth piece.
/// Always the same ones, or their middle would tremble.
#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn sum_vs(
    #[spirv(vertex_index)] row: u32,
    #[spirv(instance_index)] i: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] all: &[Seen],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] bodies: &[Body; 2],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] dye: &[Vec4],
    #[spirv(position)] out: &mut Vec4,
    #[spirv(point_size)] size: &mut f32,
    #[spirv(flat)] own: &mut Vec4,
) {
    *out = vec4(2.0, 2.0, 0.0, 1.0);
    *size = 1.0;
    *own = Vec4::ZERO;
    let s = at(all, i);
    if s.place.w <= 0.0 || s.made.z as u32 & 3 != 0 {
        return;
    }
    let x = s.place.truncate();
    let b = if second(dye, &s) {
        bodies[1]
    } else {
        bodies[0]
    };
    let k = if second(dye, &s) { 1.0 } else { 0.0 };
    let d = x - b.place.truncate();
    if d.length() > 1.15 * b.place.w {
        return;
    }
    let mass = if s.made.x > 0.5 {
        look.heavy.x
    } else if s.made.x < -0.5 {
        look.heavy.y
    } else {
        1.0
    };
    let v = s.speed.truncate();
    *own = if row == 0 {
        (x * mass).extend(mass)
    } else if row == 1 {
        (v * mass).extend(0.0)
    } else {
        turn_of(&b, d, v, mass)
    };
    *out = vec4(
        k - 0.5,
        1.0 - (2.0 * row as f32 + 1.0) / ROWS as f32,
        0.0,
        1.0,
    );
}

/// The pieces at the surface as balls, for how far away the first of them is: from the eye and
/// from the Sun. As `surface::front_vs`, but ice hides what is behind it until it is fog.
#[spirv(vertex)]
pub fn front_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] k: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] all: &[Seen],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] lists: &[u32],
    #[spirv(position)] out: &mut Vec4,
    out_uv: &mut Vec2,
    out_near: &mut Vec2,
) {
    *out = vec4(2.0, 2.0, 0.0, 1.0);
    *out_uv = Vec2::ZERO;
    *out_near = Vec2::ZERO;
    let one = at(all, at(lists, FRONT * (look.tables.w >> 1) + k));
    let s = seen(look, one.place.truncate());
    // For the eye what is half fog does not count: one sees through it.
    let eye = s.z < 0.5 * FAR;
    if s.z < 0.02 * look.hit.w || eye && one.out.w > 0.3 {
        return;
    }
    // Nor for the Sun: what has turned to fog throws the shadow of fog (`cloud::far_along`), and
    // as a ball it would throw a second one, black and round.
    let solid = 1.0 - smooth(0.05, 0.3, one.out.w);
    if !eye && solid <= 0.0 {
        return;
    }
    let wide = one.place.w
        * 0.88
        * if eye {
            1.0 - 0.4 * smooth(0.25, 0.6, one.out.w)
        } else {
            solid
        };
    let c = corner(vertex) * (0.78 * wide).max(0.5 * pixel(look) * s.z);
    *out = vec4(
        (s.x + c.x) / look.right.w,
        (s.y + c.y) / look.up.w,
        0.5 * s.z,
        s.z,
    );
    *out_uv = corner(vertex);
    *out_near = vec2(s.z, 0.6 * wide);
}

/// Every piece at a surface as a soft disc.
#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn puff_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] k: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] all: &[Seen],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] lists: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] dye: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] bodies: &[Body; 2],
    #[spirv(position)] out: &mut Vec4,
    out_uv: &mut Vec2,
    #[spirv(flat)] out_faces: &mut Vec4,
    #[spirv(flat)] out_dye: &mut Vec4,
    #[spirv(flat)] out_heat: &mut Vec4,
    #[spirv(flat)] out_deep: &mut Vec4,
) {
    let list = vertex / 6;
    let one = at(all, at(lists, list * (look.tables.w >> 1) + k));
    let x = one.place.truncate();
    let s = seen(look, x);
    let own = one.place.w;
    let px = pixel(look) * s.z;
    let wide = (own * own + 0.5 * px * px).sqrt();
    let q = corner(vertex % 6) * 1.7;
    *out = vec4(
        (s.x + q.x * wide) / look.right.w,
        (s.y + q.y * wide) / look.up.w,
        0.5 * s.z,
        s.z,
    );
    *out_uv = q;
    let part = 1.0 - one.out.w;
    *out_faces = one
        .out
        .truncate()
        .extend(1.4 * part * own * own / (wide * wide));
    // How far it has come from its place in its moon, which may turn: that is the same for all
    // of a part that holds together.
    let first = at(dye, one.made.z as u32);
    let body = if first.x > 3.5 { bodies[1] } else { bodies[0] };
    // Near nothing, or the numbers of the picture are too coarse for it.
    let (aside, other) = if first.x > 3.5 {
        (ASIDE, 1.0)
    } else {
        (Vec3::ZERO, 0.0)
    };
    *out_dye = (first.truncate() - aside - back(&body, x)).extend(s.z - look.how.w);
    let rocky = if one.made.x < -0.5 { 0.0 } else { 1.0 };
    let kelvin = 1e-3 * cooled(1e3 * one.heat.x, one.heat.w);
    let changed = one.heat.z.max(smooth(0.05, 0.4, one.out.w));
    *out_heat = vec4(kelvin * rocky, rocky, changed, other);
    let sure = one.out.truncate().length().min(1.0);
    *out_deep = vec4(s.z, own, if list == COARSE { 4.0 } else { 1.0 }, 1.0 - sure);
}

#[spirv(fragment)]
#[allow(clippy::too_many_arguments)]
pub fn puff_fs(
    #[spirv(frag_coord)] frag: Vec4,
    uv: Vec2,
    #[spirv(flat)] faces: Vec4,
    #[spirv(flat)] dye: Vec4,
    #[spirv(flat)] heat: Vec4,
    #[spirv(flat)] deep: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 1, binding = 0)] front: &Flat,
    #[spirv(descriptor_set = 1, binding = 1)] smp: &spirv_std::Sampler,
    out_faces: &mut Vec4,
    out_dye: &mut Vec4,
    out_heat: &mut Vec4,
) {
    let r2 = uv.dot(uv);
    let mut own = faces.w * smooth(2.8, 1.6, r2) * (-r2 / 0.6).exp();
    if own < 1e-3 {
        kill();
    }
    let at = vec2(frag.x * deep.z / look.size.x, frag.y * deep.z / look.size.y);
    let first: Vec4 = front.sample_by_lod(*smp, at, 0.0);
    if first.x > 0.0 {
        let behind = deep.x - 1.0 / first.x - 0.65 * deep.y;
        own *= (-1.5 * behind.max(0.0) / deep.y).exp();
    }
    if own < 1e-3 {
        kill();
    }
    let ball = look.right.truncate() * uv.x + look.up.truncate() * uv.y
        - look.ahead.truncate() * (1.0 - r2 / 2.9).max(0.0).sqrt();
    let n = faces.truncate() + ball * deep.w;
    *out_faces = (n * own).extend(own);
    *out_dye = dye * own;
    *out_heat = heat * own;
}

/// Laid out as the maps are: every texel covers the same angle.
fn even(n: Vec3) -> Vec3 {
    let a = n.abs();
    let q = n * (1.0 / a.x.max(a.y).max(a.z).max(1e-9));
    vec3(q.x.atan(), q.y.atan(), q.z.atan()) * (4.0 / core::f32::consts::PI)
}

/// Old ground: its colour, and its slope as a vector along the ground, both by its map. `own`:
/// the place in its moon. `wide`: the width of a pixel there, in radians.
fn mapped(
    [x, y, z]: [Vec4; 3],
    colours: &Cube,
    slopes: &Cube,
    smp: &spirv_std::Sampler,
    own: Vec3,
    wide: f32,
) -> (Vec3, Vec3) {
    let n = vec3(
        own.dot(x.truncate()),
        own.dot(y.truncate()),
        own.dot(z.truncate()),
    );
    let n = n * (1.0 / n.length().max(1e-6));
    let at = even(n);
    let lod = (wide * y.w * core::f32::consts::FRAC_2_PI).max(1.0).log2();
    let c: Vec4 = colours.sample_by_lod(*smp, at, lod);
    let mut lean = Vec3::ZERO;
    if z.w > 0.0 {
        let s: Vec4 = slopes.sample_by_lod(*smp, at, lod);
        let s = (vec2(s.x, s.y) * 255.0 - Vec2::splat(128.0)) * (z.w / 127.0);
        let flat = (n.x * n.x + n.y * n.y).sqrt();
        let east = vec3(-n.y, n.x, 0.0) * (1.0 / flat.max(1e-4));
        let north = n.cross(east);
        let own = (east * s.x + north * s.y) * smooth(0.0, 0.09, flat);
        lean = x.truncate() * own.x + y.truncate() * own.y + z.truncate() * own.z;
    }
    (c.truncate() * x.w, lean)
}

/// Light that ground throws to the eye, over that of a white wall which faces the Sun: as
/// `moon_fs` of the globes has it, so that one does not see where they give way. `snow`: how
/// much it is like snow and not like dust.
fn thrown(n: Vec3, sun: Vec3, dir: Vec3, snow: f32) -> f32 {
    let lit = n.dot(sun).max(0.0);
    let seen = (-n.dot(dir)).max(0.06);
    let side = (-sun.dot(dir)).max(-1.0).min(1.0).acos() * (180.0 / core::f32::consts::PI);
    let a = side.min(140.0);
    let l = (1.0 + a * (-0.019 + a * (2.42e-4 - 1.46e-6 * a)))
        .max(0.0)
        .min(1.0);
    let dusty = 2.0 * l * lit / (lit + seen).max(0.02) + (1.0 - l) * lit;
    let ahead = 1.0 + 2.6 * smooth(105.0, 165.0, side);
    (dusty + (lit * 1.05 - dusty) * snow) * ahead
}

/// How much of the Sun reaches a place past everything thick, by the picture from the Sun.
/// `soft`: how far behind it something has to be to lie in its shadow.
fn past_matter(lamp: &Look, shade: &Flat, x: Vec3, soft: f32) -> f32 {
    crate::sunlit(lamp, shade, x, soft)
}

#[spirv(fragment)]
#[allow(clippy::too_many_arguments)]
pub fn over_fs(
    #[spirv(frag_coord)] frag: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(uniform, descriptor_set = 0, binding = 1)] lamp: &Look,
    #[spirv(descriptor_set = 0, binding = 2)] smp: &spirv_std::Sampler,
    #[spirv(descriptor_set = 0, binding = 3)] shade: &Flat,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] bodies: &[Body; 2],
    #[spirv(descriptor_set = 0, binding = 5)] cloud: &Box3,
    #[spirv(descriptor_set = 1, binding = 0)] faces: &Flat,
    #[spirv(descriptor_set = 1, binding = 1)] dye: &Flat,
    #[spirv(descriptor_set = 1, binding = 2)] heat: &Flat,
    #[spirv(descriptor_set = 1, binding = 3)] soft_faces: &Flat,
    #[spirv(descriptor_set = 1, binding = 4)] soft_dye: &Flat,
    #[spirv(descriptor_set = 1, binding = 5)] soft_heat: &Flat,
    #[spirv(descriptor_set = 1, binding = 6)] fog: &Flat,
    #[spirv(descriptor_set = 2, binding = 0)] globes: &Flat,
    #[spirv(descriptor_set = 2, binding = 1)] round: &spirv_std::Sampler,
    #[spirv(descriptor_set = 2, binding = 2)] colours_a: &Cube,
    #[spirv(descriptor_set = 2, binding = 3)] slopes_a: &Cube,
    #[spirv(descriptor_set = 2, binding = 4)] colours_b: &Cube,
    #[spirv(descriptor_set = 2, binding = 5)] slopes_b: &Cube,
    out: &mut Vec4,
) {
    let uv = vec2(frag.x / look.size.x, frag.y / look.size.y);
    let to = IVec2::new(frag.x as i32, frag.y as i32);
    let a: Vec4 = faces.fetch(to);
    let b: Vec4 = soft_faces.sample_by_lod(*smp, uv, 0.0);
    let f = a + b;
    // Neighbours looked at it at other depths: together they know more.
    let mut c = Vec4::ZERO;
    let mut k = 0;
    while k < 4 {
        let (i, j) = ((k & 1) as f32 * 2.0 - 1.0, (k >> 1) as f32 * 2.0 - 1.0);
        let off = vec2(0.6 * i + 0.2 * j, 0.6 * j - 0.2 * i);
        let at = vec2(frag.x, frag.y) * (1.0 / ROUGH) + off;
        let size = vec2((look.size.x / ROUGH).ceil(), (look.size.y / ROUGH).ceil());
        let one: Vec4 = fog.sample_by_lod(*smp, vec2(at.x / size.x, at.y / size.y), 0.0);
        c += one * 0.25;
        k += 1;
    }
    let globe: Vec4 = globes.fetch(to);
    let under = look.inside.y;
    if f.w < 1e-3 && c.w < 1e-4 && globe.w * under <= 0.0 {
        kill();
    }
    let unit = look.hit.w;
    let (mut light, mut held) = (Vec3::ZERO, 0.0);
    // Behind thick fog nobody sees what the ground is like.
    if f.w > 1e-3 && c.w < 0.985 {
        let sx = (2.0 * uv.x - 1.0) * look.right.w;
        let sy = (1.0 - 2.0 * uv.y) * look.up.w;
        let ray = look.ahead.truncate() + look.right.truncate() * sx + look.up.truncate() * sy;
        let dir = ray * (1.0 / ray.length());
        let of = |to: IVec2| -> Vec4 {
            let a: Vec4 = dye.fetch(to);
            let at = vec2(
                (to.x as f32 + 0.5) / look.size.x,
                (to.y as f32 + 0.5) / look.size.y,
            );
            let b: Vec4 = soft_dye.sample_by_lod(*smp, at, 0.0);
            let k: Vec4 = faces.fetch(to);
            let l: Vec4 = soft_faces.sample_by_lod(*smp, at, 0.0);
            let much = k.w + l.w;
            let own = (a + b) * (1.0 / much.max(1e-3));
            own.truncate().extend(if much > 0.15 { own.w } else { 1e6 })
        };
        // How another way the ground beside it has come. Beyond an edge there is none, or it is
        // that of something else: then that on the other side.
        let far_from = |by: IVec2, d: Vec4, most: f32| -> Vec3 {
            let mut there = of(to + by);
            if (there.w - d.w).abs() >= most {
                there = of(to - by);
            }
            let same = if (there.w - d.w).abs() < most {
                1.0
            } else {
                0.0
            };
            (there.truncate() - d.truncate()) * same
        };
        let a: Vec4 = dye.fetch(to);
        let b: Vec4 = soft_dye.sample_by_lod(*smp, uv, 0.0);
        let mut d = (a + b) * (1.0 / f.w);
        let near = d.w + look.how.w;
        let a: Vec4 = heat.fetch(to);
        let b: Vec4 = soft_heat.sample_by_lod(*smp, uv, 0.0);
        let h = (a + b) * (1.0 / f.w);
        let mut n = f.truncate() * (1.0 / f.truncate().length().max(1e-9));
        let mut x = look.eye.truncate() + ray * near;
        let px = near * pixel(look);

        // How much of what is seen here came from the second moon. Where both lie in one pixel
        // after the touch all is broken.
        let hours = 24.0 * look.home[2].w;
        let mut other = h.w > 0.5;
        let mut seen = 1.0;
        let still = 1.0 - smooth(0.02, 0.06, hours);
        if still > 0.0 {
            // The discs of the nearer one reach out over its edge: there one sees the other.
            let k = if other { 1 } else { 0 };
            let from = x - bodies[k].place.truncate();
            let aside = (from - dir * from.dot(dir)).length();
            if aside > look.ground[k].w + 0.45 * look.lumps.z {
                other = !other;
                d = Vec3::ZERO.extend(d.w);
                let whole = look.ground[1 - k].w + 0.45 * look.lumps.z;
                let from = x - bodies[1 - k].place.truncate();
                let aside = from - dir * from.dot(dir);
                let far = aside.length();
                let ball = aside - dir * (whole * whole - far * far).max(0.0).sqrt();
                x = bodies[1 - k].place.truncate() + ball;
                n = ball * (1.0 / whole);
                if far > whole {
                    seen = 1.0 - still;
                }
            }
        }
        let mixed = smooth(0.02, 0.12, h.w.min(1.0 - h.w)) * smooth(0.02, 0.08, hours);
        let k = if other { 1 } else { 0 };
        let body = if other { bodies[1] } else { bodies[0] };
        let size = look.ground[k].w;
        // Half numbers have steps, and one would see them as rings in the grain of the ground.
        let q = vec2(frag.x, frag.y);
        let any = vec3(
            q.dot(vec2(0.754_877_67, 0.569_840_3)).fract(),
            q.dot(vec2(0.819_172_5, 0.671_043_6)).fract(),
            q.dot(vec2(0.569_840_3, 0.754_877_67)).fract(),
        ) - Vec3::splat(0.5);
        x += dir * (any.x * d.w.abs() * 1e-3);
        let mut from_middle = d.truncate() + back(&body, x) + any * (d.truncate().length() * 1e-3);
        let deep = from_middle.length() / size;

        // Ground is broken where neighbours have not come the same way.
        let step = (1.1 * look.lumps.z / px).max(1.0).min(24.0);
        let wide = step * px;
        let most = 4.0 * wide;
        let one = far_from(IVec2::new(step as i32, 0), d, most);
        let two = far_from(IVec2::new(0, step as i32), d, most);
        let apart = (one.dot(one).min(100.0 * wide * wide) + two.dot(two).min(100.0 * wide * wide))
            .sqrt()
            / wide;
        let broken = smooth(0.22, 0.75, apart)
            .max(mixed)
            .max(smooth(0.05, 0.35, h.z))
            .max(smooth(0.93, 0.86, deep));

        // The pieces lie half their width below the ground, and their discs reach out beyond
        // its edge. As long as it is as it was, one knows exactly where the ray meets it.
        let whole = size + 0.45 * look.lumps.z;
        let there = turned(&body, from_middle);
        let aside = there - dir * there.dot(dir);
        let far = aside.length();
        let ball = aside - dir * (whole * whole - far * far).max(0.0).sqrt();
        let edge = smooth(0.55, 0.35, -n.dot(dir));
        // But where other ground begins behind that edge a hole would be left.
        let lump = look.lumps.z;
        let past = aside * (3.5 * lump / (px * far.max(1e-6)));
        let past = IVec2::new(
            past.dot(look.right.truncate()) as i32,
            -past.dot(look.up.truncate()) as i32,
        );
        let behind = if of(to + past).w > 1e5 {
            0.0
        } else {
            smooth(0.08, 0.14, hours)
        };
        let edge = edge * (1.0 - behind);
        let outside = smooth(whole - 0.5 * px, whole + 0.5 * px, far) * (1.0 - broken) * edge;
        x = x.lerp(body.place.truncate() + ball, still * (1.0 - broken));
        from_middle = from_middle.lerp(turned_back(&body, ball), 1.0 - broken);

        // Fresh ice, with as much rock in it as is seen.
        let rocky = h.y.max(0.0).min(1.0);
        let mut albedo = tint(rocky) * (bare(rocky) * look.lit.w);
        let mut snow = 0.9 - 0.7 * rocky;
        let clear = smooth(0.05, 0.40, -n.dot(dir));
        // Finer than a piece nobody knows its shape, only that it is rough.
        // Nor what is finer than a pixel, or than the steps of the numbers that say where it is.
        let fine = px / (-n.dot(dir)).max(0.2);
        let least = fine + 1e-3 * (d.truncate().length() + d.w.abs());
        let mut grain = many_down_to(from_middle * (9.0 / unit), 6, least * (9.0 / unit));
        // Where matter from far apart has come to lie side by side, the place that it is from
        // leaps from pixel to pixel, and the pattern would be squeezed into lines: none there.
        if broken > 0.0 {
            let a = far_from(IVec2::new(2, 0), d, most) * 0.5;
            let b = far_from(IVec2::new(0, 2), d, most) * 0.5;
            let wide = (one.length_squared() + two.length_squared()).sqrt() / step;
            let leaps = (a.length_squared() + b.length_squared()).sqrt().max(wide);
            grain *= 1.0 - smooth(0.3, 1.2, leaps / fine) * broken;
        }
        let mut lean = turned(&body, grain.truncate()) * (0.20 * (1.0 - 0.6 * h.z) * clear);
        // Its hollows are darker: light finds its way out of them late.
        albedo *= (1.0 + 0.30 * grain.w.min(0.3)).max(0.72).min(1.1);
        if broken < 0.999 && look.maps[3 * k].w > 0.0 {
            let up = from_middle * (1.0 / from_middle.length().max(1e-6));
            let now = turned(&body, up);
            // It is as round as it was, if its pieces lie so.
            let round_yet = smooth(0.70, 0.90, n.dot(now)) * (1.0 - broken);
            n = n.lerp(now, round_yet).normalize();
            let facing = (-n.dot(dir)).max(0.12);
            let wide = px / (size * facing);
            let (own, slope) = if other {
                let map = [look.maps[3], look.maps[4], look.maps[5]];
                mapped(map, colours_b, slopes_b, round, up, wide)
            } else {
                let map = [look.maps[0], look.maps[1], look.maps[2]];
                mapped(map, colours_a, slopes_a, round, up, wide)
            };
            albedo = own.lerp(albedo, broken);
            snow = 0.35 + (snow - 0.35) * broken;
            lean = turned(&body, slope).lerp(lean, broken);
        }
        let lean = lean - n * lean.dot(n);
        let bumped = (n - lean).normalize();

        let sun = look.sun.truncate();
        // `x` lies at the middles of the pieces, and what stands before the Sun are balls
        // around them.
        // The lower the Sun the farther behind a lump its shadow falls. The ground is known to
        // about a lump, broken ground to two, so what stands out by less throws none, however
        // low the Sun: it would be the round shadow of a single piece.
        let low = n.dot(sun).max(0.08).min(1.0);
        let above = x + n * (lump * (1.0 + broken));
        let mut lit = past_matter(lamp, shade, above, 0.5 * lump / low);
        // While both are still balls their shadows are known exactly.
        if still > 0.0 {
            let ball = if other {
                bodies[0].place
            } else {
                bodies[1].place
            };
            let own = past_ball_of(look, x, sun, ball);
            lit += (own - lit) * still;
        }
        let day = lit;
        lit *= smooth(-0.04, 0.06, n.dot(sun));
        let mut through = 1.0;
        if day > 0.01 {
            through = far_along(look, cloud, smp, x + n * (0.02 * unit), sun);
        }
        // A hollow in fresh ice has the light of the slopes around it, which throw back nearly
        // all of theirs: it is darker than they are, and not black.
        let slope = thrown(bumped, sun, dir, snow);
        let slope = slope + (0.45 * thrown(n, sun, dir, snow) - slope).max(0.0) * broken * snow;
        light = albedo * (look.sun.w * slope * lit * through);
        // Not quite black: ice around it is in the Sun.
        let around = light_in(look, cloud, smp, x + n * (2.0 * lump));
        light += albedo * ((0.004 + around * (1.0 - lit * through)) * look.sun.w);
        light += hot(look, 1e3 * h.x / rocky.max(0.05)) * smooth(0.05, 0.5, rocky);

        // Ground that has not moved is still that of the globe.
        let g = look.globe[k];
        let off = d
            .truncate()
            .length()
            .max((body.place.truncate() - g.truncate()).length())
            / unit;
        let keep =
            g.w * (1.0 - broken) * (1.0 - smooth(0.02, 0.05, off)) * smooth(0.5, 1.0, globe.w);
        light = light.lerp(globe.truncate() * (0.02 + 0.98 * day * through), keep);
        // The rim of what is broken is ragged.
        let rim = 0.12 + broken * (0.12 + 0.45 * (0.5 + 1.6 * grain.w).max(0.0).min(1.0));
        held = smooth(rim, rim + 0.3, 1.0 - (-0.9 * f.w).exp());
        held *= (1.0 - outside) * seen;
    }
    light = light * (held * (1.0 - c.w)) + c.truncate();
    held += (1.0 - held) * c.w;
    let under = under * (1.0 - held * look.inside.x);
    light = light * look.inside.x + globe.truncate() * under;
    held = held * look.inside.x + globe.w * under;
    if held < 1e-4 {
        kill();
    }
    *out = light.extend(held);
}

/// `past_ball` with the Sun as wide as it is seen from there.
fn past_ball_of(look: &Look, x: Vec3, sun: Vec3, ball: Vec4) -> f32 {
    if ball.w <= 0.0 {
        return 1.0;
    }
    let d = ball.truncate() - x;
    let along = d.dot(sun);
    if along <= 0.0 {
        return 1.0;
    }
    let soft = look.lit.y * along + 0.002 * look.hit.w;
    smooth(ball.w - soft, ball.w + soft, (d - sun * along).length())
}
