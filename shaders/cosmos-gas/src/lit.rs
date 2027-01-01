//! The picture of a planet at its star: gas that the star shines on and that glows
//! where shocks have heated it, in front of the star that `shaders/cosmos-sun` draws.
//!
//! 1. `sky_vs`: the real stars, as points.
//! 2. `front_vs`: how near the front of thick gas is, for every pixel.
//! 3. `puff_vs`: every piece as a soft ball. The mean of their light is the picture, but
//!    what lies behind the front of thick gas counts less the deeper it lies: so a
//!    planet has a surface, and no sorting is needed.
//! 4. `over_fs`: onto what is behind.

use crate::draw::{light_of, COLDEST};
use crate::{at, Flat};
use spirv_std::arch::kill;
use spirv_std::glam::{vec2, vec3, vec4, IVec2, UVec4, Vec2, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// The eye and how things are shown, std140.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Lit {
    /// The picture's right, up and ahead, and the eye from the star's middle. In w: the
    /// tangents of half the field of view across and up, the moment that is shown, and
    /// units of time in a tick of the gas's clock.
    pub right: Vec4,
    pub up: Vec4,
    pub ahead: Vec4,
    pub eye: Vec4,
    /// Pixels across and down, how many pieces are the planet's, and the mass of one.
    pub size: Vec4,
    /// How much light a unit of mass on a unit of surface holds back; kelvin for a unit
    /// of heat, as shown; how strongly light grows with the heat (1: as it does); how
    /// bright the glow is.
    pub gas: Vec4,
    /// The entropy of the planet's gas and of the star's at first, how bright what the
    /// star shines on is, and the light of the stars behind.
    pub more: Vec4,
    /// The logarithm of the light that is shown as 1, the gas's exponent, how deep one
    /// sees into the star, and how much the bands of the planet show.
    pub tone: Vec4,
    /// The colour of the star's own gas where it is not hotter than the star.
    pub own: Vec4,
}

fn corner(i: u32) -> Vec2 {
    let x = if i == 1 || i == 2 || i == 4 {
        1.0
    } else {
        -1.0
    };
    let y = if i == 2 || i == 4 || i == 5 {
        1.0
    } else {
        -1.0
    };
    vec2(x, y)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).max(0.0).min(1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Right, up and ahead from the eye.
fn seen(look: &Lit, x: Vec3) -> Vec3 {
    let d = x - look.eye.truncate();
    vec3(
        d.dot(look.right.truncate()),
        d.dot(look.up.truncate()),
        d.dot(look.ahead.truncate()),
    )
}

/// Width of a pixel at distance 1.
fn pixel(look: &Lit) -> f32 {
    2.0 * look.up.w / look.size.y
}

/// Where a piece is at the moment that is shown.
fn now(look: &Lit, p: Vec4, v: Vec4, clock: u32) -> Vec3 {
    let late = look.ahead.w - clock as f32 * look.eye.w;
    p.truncate() + v.truncate() * late.max(-0.03).min(0.03)
}

/// How much light a piece holds back in its middle: a bell curve as wide as the spline.
fn holds(look: &Lit, h: f32) -> f32 {
    look.gas.x * look.size.w / (0.6 * core::f32::consts::PI * h * h)
}

#[spirv(vertex)]
pub fn sky_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Lit,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] stars: &[Vec4],
    #[spirv(position)] out: &mut Vec4,
    out_uv: &mut Vec2,
    out_light: &mut Vec4,
) {
    let d = at(stars, 2 * instance).truncate();
    let z = d.dot(look.ahead.truncate());
    let c = corner(vertex) * 1.7;
    let wide = 0.85 * pixel(look);
    let x = d.dot(look.right.truncate()) / z.max(1e-3) + c.x * wide;
    let y = d.dot(look.up.truncate()) / z.max(1e-3) + c.y * wide;
    *out = if z < 0.05 {
        vec4(2.0, 2.0, 0.0, 1.0)
    } else {
        vec4(x / look.right.w, y / look.up.w, 0.5, 1.0)
    };
    *out_uv = c;
    *out_light = at(stars, 2 * instance + 1) * look.more.w;
}

#[spirv(vertex)]
pub fn front_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] i: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Lit,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] guess: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] clock: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] state: &[UVec4],
    #[spirv(position)] out: &mut Vec4,
    out_uv: &mut Vec2,
    out_near: &mut f32,
) {
    let p = at(place, i);
    *out = vec4(2.0, 2.0, 0.0, 1.0);
    *out_uv = Vec2::ZERO;
    *out_near = 0.0;
    if p.w <= 0.0 || at(state, i).z as f32 >= look.size.z || holds(look, p.w) < 0.35 {
        return;
    }
    let s = seen(look, now(look, p, at(guess, i), at(clock, 0)));
    if s.z < 0.05 {
        return;
    }
    let c = corner(vertex) * p.w.max(0.7 * pixel(look) * s.z);
    *out = vec4(
        (s.x + c.x) / look.right.w,
        (s.y + c.y) / look.up.w,
        0.5 * s.z,
        s.z,
    );
    *out_uv = corner(vertex);
    *out_near = 1.0 / s.z;
}

#[spirv(fragment)]
pub fn front_fs(uv: Vec2, near: f32, out: &mut Vec4) {
    if uv.dot(uv) > 1.0 {
        kill();
    }
    *out = Vec4::splat(near);
}

/// Pieces with a larger radius than this, in pixels, are drawn into a picture with a
/// quarter of the pixels along each side.
const SOFT: f32 = 16.0;

/// Vertices 0 to 5 are for the pieces that need every pixel, 6 to 11 for the others.
#[spirv(vertex)]
pub fn puff_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] i: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Lit,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] guess: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] clock: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] state: &[UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] colours: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] dense: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] lean: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] dye: &[Vec4],
    #[spirv(position)] out: &mut Vec4,
    out_uv: &mut Vec2,
    out_light: &mut Vec4,
    out_deep: &mut Vec4,
) {
    *out = vec4(2.0, 2.0, 0.0, 1.0);
    *out_uv = Vec2::ZERO;
    *out_light = Vec4::ZERO;
    *out_deep = Vec4::ZERO;
    let mut p = at(place, i);
    if p.w <= 0.0 {
        return;
    }
    let rho = at(dense, i).x;
    // Thin spray is drawn as wide as it is, though it does not push that far. It fades
    // away before a piece is alone: a ball by itself would be a dot, not gas.
    let alone = look.size.w / (core::f32::consts::PI * p.w * p.w * p.w);
    let near = smooth(1.3, 9.0, rho / alone);
    p.w =
        p.w.max((1.2 * (look.size.w / rho.max(1e-20)).powf(1.0 / 3.0)).min(0.35));
    let v = at(guess, i);
    let number = at(state, i).z;
    let of_planet = (number as f32) < look.size.z;
    let x = now(look, p, v, at(clock, 0));
    let r = x.length();
    // The heat that shocks have made, without what the gas had before.
    let before = if of_planet { look.more.x } else { look.more.y };
    let gamma = look.tone.y;
    let heat = (v.w - before).max(0.0) * rho.powf(gamma - 1.0) / (gamma - 1.0);
    let hot = heat * look.gas.y;
    let mut own = holds(look, p.w) * near;
    if !of_planet {
        // The star's gas at rest is not drawn: `cosmos-sun` draws the surface.
        // Where it is sparse it is drawn thinner than it is, so that the glow has no hard rim.
        // A choice for the eye; the planet's gas is drawn as thick as it is.
        own *= smooth(2500.0, 7000.0, hot).max(smooth(1.02, 1.08, r))
            * (rho * 1.6e3).min(1.0).powf(0.8);
    }
    if own < 1e-4 {
        return;
    }
    let s = seen(look, x);
    if s.z < 0.05 {
        return;
    }
    let one = pixel(look) * s.z;
    let wide = (p.w * p.w + 0.5 * one * one).sqrt();
    if (wide > SOFT * one) != (vertex >= 6) {
        return;
    }
    // Which way it faces, if it lies at a surface, and how the star shines on it.
    let g = at(lean, i).truncate();
    let steep = g.length() * p.w / rho.max(1e-30);
    let faces = -g.dot(-x) / (g.length() * r).max(1e-30);
    let day = (0.08 + 0.92 * faces).max(0.02);
    let shone = 0.45 + (day - 0.45) * smooth(0.25, 0.9, steep);
    let bands = at(dye, number).truncate();
    let mut c = if of_planet {
        bands * look.own.truncate().lerp(Vec3::ONE, 0.62) * (look.more.z * shone / (r * r).max(0.5))
    } else {
        look.own.truncate() * (0.3 * look.more.z / (r * r).max(0.8))
    };
    c += light_of(colours, hot, look.tone.x, look.gas.z)
        * look.gas.w
        * smooth(COLDEST, 2.0 * COLDEST, hot);
    let q = corner(vertex % 6) * 1.7;
    *out = vec4(
        (s.x + q.x * wide) / look.right.w,
        (s.y + q.y * wide) / look.up.w,
        0.5 * s.z,
        s.z,
    );
    *out_uv = q;
    *out_light = c.extend(own * p.w * p.w / (wide * wide));
    *out_deep = vec4(s.z, p.w, if vertex >= 6 { 4.0 } else { 1.0 }, 0.0);
}

#[spirv(fragment)]
pub fn puff_fs(
    #[spirv(frag_coord)] frag: Vec4,
    uv: Vec2,
    own: Vec4,
    deep: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Lit,
    #[spirv(descriptor_set = 1, binding = 0)] front: &Flat,
    out: &mut Vec4,
) {
    let mut holds = own.w * (-uv.dot(uv) / 0.6).exp();
    let (px, py) = (frag.x * deep.z, frag.y * deep.z);
    let first: Vec4 = front.fetch(IVec2::new(px as i32, py as i32));
    if first.x > 0.0 {
        let behind = deep.x - 1.0 / first.x - 0.5 * deep.y;
        holds *= (-behind.max(0.0) / deep.y).exp().max(1e-4);
    }
    // The star hides what is behind it, and what is deep in it.
    let x = (2.0 * px / look.size.x - 1.0) * look.right.w;
    let y = (1.0 - 2.0 * py / look.size.y) * look.up.w;
    let d = look.ahead.truncate() + look.right.truncate() * x + look.up.truncate() * y;
    let e = look.eye.truncate();
    let (a, b, c) = (d.dot(d), e.dot(d), e.dot(e) - 1.0);
    let q = b * b - a * c;
    if q > 0.0 {
        let hit = (-b - q.sqrt()) / a;
        holds *= (-(deep.x - hit).max(0.0) / look.tone.z).exp();
    }
    *out = (own.truncate() * holds).extend(holds);
}

/// The gas over what is behind it.
#[spirv(fragment)]
pub fn over_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Lit,
    #[spirv(descriptor_set = 0, binding = 1)] gas: &Flat,
    #[spirv(descriptor_set = 0, binding = 2)] soft: &Flat,
    #[spirv(descriptor_set = 0, binding = 3)] smp: &spirv_std::Sampler,
    out: &mut Vec4,
) {
    let uv = vec2(at.x / look.size.x, at.y / look.size.y);
    let c: Vec4 = gas.sample_by_lod(*smp, uv, 0.0);
    let d: Vec4 = soft.sample_by_lod(*smp, uv, 0.0);
    let c = c + d;
    let held = 1.0 - (-c.w).exp();
    *out = (c.truncate() * (held / c.w.max(1e-9))).extend(held);
}
