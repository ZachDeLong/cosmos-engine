//! The picture: the gas, the stars behind it, and what the hole does to the light of
//! both.
//!
//! The gas is drawn as soft balls in any order. Each adds how much of the light behind
//! it it holds back, and its own light times that. The mean of that light, for as much
//! as all of them hold back together, is the picture: no sorting, and thick gas hides
//! what is behind it.
//!
//! Its light comes from its heat alone: [`light`].

use crate::{at, Flat};
use spirv_std::glam::{vec2, vec3, vec4, IVec2, Vec2, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;

#[path = "../../cosmos-sun/src/spread.rs"]
#[allow(dead_code)]
pub mod spread;

const PI: f32 = core::f32::consts::PI;

/// How finely the table of [`seen_at`] is made: steps of the angle around the hole, for
/// each half turn, and of the root of 2/r. After it come the ways of light from the sky.
pub const ANGLES: u32 = 192;
pub const RADII: u32 = 128;
pub const SKY: u32 = 1024;
/// Colours of hot bodies: how many, and the first and the last temperature.
pub const COLOURS: u32 = 512;
pub const COLDEST: f32 = 500.0;
pub const HOTTEST: f32 = 100_000.0;

/// The eye and how things are shown, std140.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Look {
    /// Tangents of half the field of view, across and up; pixels across and down.
    pub lens: Vec4,
    /// The picture's right, up and ahead. In w: the eye's distance from the hole, the
    /// angle of the shadow's edge, and the moment that is shown.
    pub right: Vec4,
    pub up: Vec4,
    pub ahead: Vec4,
    /// From the hole to the eye, a unit vector; w: whether the light is shifted.
    pub eye: Vec4,
    /// How much light a unit of mass on a unit of surface holds back; how many times too
    /// hot the gas is for its colours; how bright it is; and the light that all gas has.
    pub gas: Vec4,
    /// The entropy of the star's gas; g/cm^3 for a unit of density; the light of the
    /// stars; that of the Milky Way.
    pub more: Vec4,
    /// How strongly the light grows with the heat (1: as it does), the logarithm of the
    /// brightness that is shown as 1, the gas's exponent, and the mass of a piece.
    pub tone: Vec4,
    /// Units of time in a tick of the gas's clock, and the density at which cold gas has
    /// its light once. Then, if the stars are to look as in the hole's own picture
    /// (`cosmos-hole`, `star`), the width of a faint one in pixels, and their light.
    pub clock: Vec4,
    /// Towards the middle of the Milky Way, along it, and its north.
    pub middle: Vec4,
    pub along: Vec4,
    pub north: Vec4,
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Where a place is seen, as the angle from the hole's middle: a place at 1/r = `u`,
/// at the angle `turn` around the hole from the eye. Beyond half a turn its light has
/// gone around the other side.
fn seen_at(look: &Look, table: &[f32], turn: f32, u: f32) -> f32 {
    let far = turn > PI;
    let x = if far { turn - PI } else { turn } / PI * (ANGLES - 1) as f32;
    let x = x.max(0.0).min(ANGLES as f32 - 1.001);
    let y = ((2.0 * u).max(0.0).sqrt() * (RADII - 1) as f32).min(RADII as f32 - 1.001);
    let (i, j) = (x as u32, y as u32);
    let (s, t) = (x - i as f32, y - j as f32);
    let first = if far { ANGLES * RADII } else { 0 };
    // No closure here: one that holds a slice does not become valid SPIR-V.
    let k = first + j * ANGLES + i;
    let low = mix(at(table, k), at(table, k + 1), s);
    let high = mix(at(table, k + ANGLES), at(table, k + ANGLES + 1), s);
    let own = mix(low, high, t);
    if far {
        own
    } else {
        // The table holds what differs from light that goes straight.
        own + turn.sin().atan2(look.right.w * u - turn.cos())
    }
}

/// The temperature of gas with this density and heat from shocks, in kelvin: gas and
/// light share the heat, a T^4 + 3/2 rho k T / m = rho u.
pub fn kelvin(density: f32, heat: f32) -> f32 {
    // Heat of a gram over k/m for carbon and oxygen without electrons, 1.75 units.
    let gas = heat * 8.987_55e20 * 1.75 / (1.5 * 8.314_46e7);
    // rho u / a, fourth root, in two steps so that nothing overflows.
    let whole = (density * heat).max(1e-30);
    let light = (whole.sqrt() * (8.987_55e20f32 / 7.565_73e-15).sqrt()).sqrt();
    // Between the two the smaller one rules. Newton's way from there.
    let mut t = gas.min(light);
    let share = |t: f32| {
        let q = t / light.max(1e-20);
        (q * q * q * q, t / gas.max(1e-20))
    };
    let mut k = 0;
    while k < 3 {
        let (a, b) = share(t);
        t -= t * (a + b - 1.0) / (4.0 * a + b).max(1e-6);
        t = t.max(0.0);
        k += 1;
    }
    t
}

/// The light of gas as hot as this: the colour of a hot body, and its brightness, in
/// which differences are smaller than they are.
fn light(look: &Look, colours: &[Vec4], kelvin: f32) -> Vec3 {
    light_of(colours, kelvin, look.tone.y, look.tone.x)
}

/// `white`: the logarithm of the brightness that is shown as 1; `grows`: how strongly the
/// light grows with the heat, over how it really does.
pub fn light_of(colours: &[Vec4], kelvin: f32, white: f32, grows: f32) -> Vec3 {
    let k = kelvin.max(COLDEST).min(HOTTEST);
    let x = (k / COLDEST).ln() / (HOTTEST / COLDEST).ln() * (COLOURS - 1) as f32;
    let i = (x as u32).min(COLOURS - 2);
    let c = at(colours, i);
    let c = c + (at(colours, i + 1) - c) * (x - i as f32);
    let low = if kelvin < COLDEST {
        kelvin / COLDEST
    } else {
        1.0
    };
    c.truncate() * ((c.w - white) * grows).exp() * low * low
}

/// The shift of the light of something with the speed `v` at `x` towards `to`, for an
/// eye that hovers at 1/r = `far`: above 1 it looks hotter.
pub fn shift(x: Vec3, v: Vec3, to: Vec3, far: f32) -> f32 {
    let r = x.length();
    let n = x * (1.0 / r);
    let f = (1.0 - 2.0 / r).max(1e-3);
    let out = v.dot(n);
    // As someone sees it who hovers there.
    let own = (v - n * out) * (1.0 / f.sqrt()) + n * (out / f);
    let b2 = own.dot(own).min(0.98);
    let own = own * (b2 / own.dot(own).max(1e-20)).sqrt();
    (f / (1.0 - 2.0 * far)).sqrt() * (1.0 - b2).sqrt() / (1.0 - own.dot(to))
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

/// A soft ball as the eye sees it.
pub struct Ball {
    /// Where, on the picture from -1 to 1 times `w`.
    pub at: Vec4,
    pub uv: Vec2,
    /// How much brighter it must be drawn because it is drawn larger than it is (below
    /// 1), or 0 if it is not seen.
    pub share: f32,
    /// Its smaller radius in pixels.
    pub pixels: f32,
    /// How many times larger it looks than without the hole.
    pub more: f32,
}

/// `size`: its radius; `least`: the least radius in pixels.
pub fn ball(
    look: &Look,
    table: &[f32],
    x: Vec3,
    size: f32,
    vertex: u32,
    other: bool,
    least: f32,
) -> Ball {
    longer_ball(look, table, x, size, Vec3::ZERO, vertex, other, least)
}

/// The same, but it is longer in the direction of `way`: `k` times as long as it is thick if the
/// square of `way` is k^2 - 1. Its share is that of a round one with as much in it.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn longer_ball(
    look: &Look,
    table: &[f32],
    x: Vec3,
    size: f32,
    way: Vec3,
    vertex: u32,
    other: bool,
    least: f32,
) -> Ball {
    let none = Ball {
        at: vec4(2.0, 2.0, 0.0, 1.0),
        uv: Vec2::ZERO,
        share: 0.0,
        pixels: 0.0,
        more: 0.0,
    };
    let e = look.eye.truncate();
    let r = x.length();
    let u = 1.0 / r;
    let n = x * u;
    let cos = n.dot(e).max(-1.0).min(1.0);
    let across = n - e * cos;
    let sin = across.length().max(1e-5);
    let across = across * (1.0 / sin);
    let theta = sin.atan2(cos);
    let (turn, side) = if other {
        (2.0 * PI - theta, -1.0)
    } else {
        (theta, 1.0)
    };
    let psi = seen_at(look, table, turn, u);
    if psi <= 0.0 || psi > 1.4 {
        return none;
    }
    let (sin_psi, cos_psi) = (psi.sin(), psi.cos());
    let d = across * (side * sin_psi) - e * cos_psi;
    let z = d.dot(look.ahead.truncate());
    if z < 0.1 {
        return none;
    }
    // How large it looks along the line from the hole, and across it.
    let step = 0.01;
    let one = if turn + step < 2.0 * PI && (turn + step < PI || turn > PI) {
        step
    } else {
        -step
    };
    let by_turn = (seen_at(look, table, turn + one, u) - psi) / one;
    let more = 0.02 * u;
    let by_u = (seen_at(look, table, turn, u + more) - psi) / more;
    let along = size * u * (by_turn * by_turn + by_u * by_u * u * u).sqrt();
    let wide = size * u * sin_psi / sin;
    let pixel = 2.0 * look.lens.y / look.lens.w;
    let bigger = |a: f32| (a * a + least * least * pixel * pixel).sqrt().min(0.5);
    let (mut big_along, mut big_wide) = (bigger(along), bigger(wide));
    let c = corner(vertex) * 1.7;
    // The two directions on the picture.
    let own = across * side;
    let line = vec2(own.dot(look.right.truncate()), own.dot(look.up.truncate()));
    let mut line = line * (1.0 / line.length().max(1e-6));
    if way.dot(way) > 0.0 {
        // What a step along `way` is on the picture, in the same two directions.
        let around = way.dot(across * cos - e * sin) * side;
        let a = size * u * (by_turn * around - by_u * u * way.dot(n));
        let w = size * u * sin_psi / sin * way.dot(e.cross(across));
        // The picture of an ellipsoid is an ellipse: its two axes.
        let (aa, ww) = (big_along * big_along + a * a, big_wide * big_wide + w * w);
        let (half, both) = (0.5 * (aa - ww), a * w);
        let apart = (half * half + both * both).sqrt();
        let axis = if half >= 0.0 {
            vec2(half + apart, both)
        } else {
            vec2(both, apart - half)
        };
        let axis = axis * (1.0 / axis.length().max(1e-20));
        line = line * axis.x + vec2(-line.y, line.x) * axis.y;
        big_along = (0.5 * (aa + ww) + apart).sqrt().min(0.5);
        big_wide = (0.5 * (aa + ww) - apart).max(1e-12).sqrt().min(0.5);
    }
    let off = line * (c.x * big_along) + vec2(-line.y, line.x) * (c.y * big_wide);
    let px = d.dot(look.right.truncate()) / z + off.x;
    let py = d.dot(look.up.truncate()) / z + off.y;
    Ball {
        at: vec4(px / look.lens.x, py / look.lens.y, 0.5, 1.0),
        uv: c,
        share: along.min(0.5) * wide.min(0.5) / (big_along * big_wide),
        pixels: big_along.min(big_wide) / pixel,
        more: along * wide / (size * size * u * u),
    }
}

/// Pieces with a larger radius than this, in pixels, are drawn into a picture with a
/// quarter of the pixels along each side. They are soft, so nobody sees it, and there
/// are so many of them behind each other that it would cost most of the time.
pub const SOFT: f32 = 16.0;

/// Every piece twice: for light that comes the shorter way, and the other. Vertices 0 to
/// 5 are for the pieces that need every pixel, 6 to 11 for the others.
#[spirv(vertex)]
pub fn gas_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] table: &[f32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] colours: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] place: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] guess: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] dense: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] clock: &[u32],
    #[spirv(position)] out: &mut Vec4,
    out_uv: &mut Vec2,
    out_light: &mut Vec4,
) {
    let i = instance >> 1;
    let p = at(place, i);
    *out = vec4(2.0, 2.0, 0.0, 1.0);
    *out_uv = Vec2::ZERO;
    *out_light = Vec4::ZERO;
    if p.w <= 0.0 {
        return;
    }
    let v = at(guess, i);
    // The gas goes on in steps of changing length. The picture does not: every piece is
    // shown a little way before or after where it is.
    let late = look.ahead.w - at(clock, 0) as f32 * look.clock.x;
    let x = p.truncate() + v.truncate() * late.max(-4.0).min(4.0);
    let b = ball(look, table, x, p.w, vertex % 6, instance & 1 == 1, 0.7);
    if b.share <= 0.0 || (b.pixels > SOFT) != (vertex >= 6) {
        return;
    }
    let rho = at(dense, i).x;
    // The heat that shocks have made, without what the star had.
    let gamma = look.tone.z;
    let heat = (v.w - look.more.x).max(0.0) * rho.powf(gamma - 1.0) / (gamma - 1.0);
    let mut seen = kelvin(rho * look.more.y, heat) / look.gas.y;
    if look.eye.w > 0.0 {
        let to = (look.eye.truncate() * look.right.w - x).normalize();
        seen *= shift(x, v.truncate(), to, 1.0 / look.right.w);
    }
    // The pale light that only shows where cold gas is: gone where it glows by itself.
    let warm = seen / 900.0;
    let thick = (rho / look.clock.y).max(1e-6).powf(0.3).min(5.0);
    let cold = look.gas.w * thick / (1.0 + warm * warm);
    let own = light(look, colours, seen) + vec3(0.42, 0.66, 1.15) * cold;
    // The ball's mass over its cross-section: a bell curve as wide as the spline.
    let holds = look.gas.x * look.tone.w / (0.6 * PI * p.w * p.w) * b.share;
    *out = b.at;
    *out_uv = b.uv;
    *out_light = (own * look.gas.z).extend(holds);
}

#[spirv(fragment)]
pub fn gas_fs(uv: Vec2, own: Vec4, out: &mut Vec4) {
    let holds = own.w * (-uv.dot(uv) / 0.6).exp();
    *out = (own.truncate() * holds).extend(holds);
}

/// One triangle over the whole picture.
#[spirv(vertex)]
pub fn full_vs(#[spirv(vertex_index)] i: u32, #[spirv(position)] out: &mut Vec4) {
    let x = if i == 1 { 3.0 } else { -1.0 };
    let y = if i == 2 { 3.0 } else { -1.0 };
    *out = vec4(x, y, 0.0, 1.0);
}

/// The gas over what is behind it.
#[spirv(fragment)]
pub fn over_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 0, binding = 0)] gas: &Flat,
    #[spirv(descriptor_set = 0, binding = 1)] smp: &spirv_std::Sampler,
    #[spirv(uniform, descriptor_set = 0, binding = 2)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 3)] soft: &Flat,
    out: &mut Vec4,
) {
    let uv = vec2(at.x / look.lens.z, at.y / look.lens.w);
    let c: Vec4 = gas.sample_by_lod(*smp, uv, 0.0);
    let d: Vec4 = soft.sample_by_lod(*smp, uv, 0.0);
    let c = c + d;
    let held = 1.0 - (-c.w).exp();
    *out = (c.truncate() * (held / c.w.max(1e-9))).extend(held);
}

/// The stars of the real sky, as points.
#[spirv(vertex)]
pub fn star_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] table: &[f32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] stars: &[Vec4],
    #[spirv(position)] out: &mut Vec4,
    out_uv: &mut Vec2,
    out_light: &mut Vec4,
) {
    let i = instance >> 1;
    let far = 1e6;
    let pixel = 2.0 * look.lens.y / look.lens.w;
    // As large as a tenth of a pixel, if the hole were not there.
    let x = at(stars, 2 * i).truncate() * far;
    let (size, other) = (0.1 * pixel * far, instance & 1 == 1);
    let b = ball(look, table, x, size, vertex, other, 0.8);
    if look.clock.z > 0.0 {
        let own = at(stars, 2 * i + 1) * (b.more.min(400.0).max(1e-9).powf(0.7) * look.clock.w);
        let peak = own.truncate().dot(vec3(0.2126, 0.7152, 0.0722));
        // Bright ones are wider. The bell curve of `star_fs` has half of its square's 0.6.
        let wide = look.clock.z * (1.0 + peak.min(9.0)).sqrt() / 0.3f32.sqrt();
        let b = ball(look, table, x, size, vertex, other, wide);
        *out = b.at;
        *out_uv = b.uv;
        *out_light = if b.share > 0.0 && peak > 2e-4 {
            own
        } else {
            Vec4::ZERO
        };
        return;
    }
    *out = b.at;
    *out_uv = b.uv;
    *out_light = at(stars, 2 * i + 1) * (b.share * 64.0 * look.more.z).min(4.0);
}

#[spirv(fragment)]
pub fn star_fs(uv: Vec2, own: Vec4, out: &mut Vec4) {
    *out = (own.truncate() * (-uv.dot(uv) / 0.6).exp()).extend(0.0);
}

pub fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

/// The direction of the sky from which the light in a pixel comes, or nothing: the hole.
fn from_sky(look: &Look, table: &[f32], px: f32, py: f32) -> Vec4 {
    let x = (2.0 * px / look.lens.z - 1.0) * look.lens.x;
    let y = (1.0 - 2.0 * py / look.lens.w) * look.lens.y;
    let d = look.right.truncate() * x + look.up.truncate() * y + look.ahead.truncate();
    let d = d.normalize();
    let e = look.eye.truncate();
    let cos = (-d.dot(e)).max(-1.0).min(1.0);
    let across = d + e * cos;
    let sin = across.length().max(1e-6);
    let psi = sin.atan2(cos);
    let edge = look.up.w;
    if psi <= edge {
        return Vec4::ZERO;
    }
    // The table goes from close to the edge of the shadow (1e-5 of it) to behind the eye.
    let t = ((psi / edge - 1.0).max(1e-5) / 1e-5).ln() / ((PI / edge) / 1e-5).ln();
    let t = (t * (SKY - 1) as f32).min(SKY as f32 - 1.001);
    let k = t as u32;
    let first = 2 * ANGLES * RADII;
    let turn = mix(at(table, first + k), at(table, first + k + 1), t - k as f32);
    (across * (turn.sin() / sin) + e * turn.cos()).extend(1.0)
}

/// The painted Milky Way, bent by the hole.
#[spirv(fragment)]
pub fn sky_fs(
    #[spirv(frag_coord)] frag: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] table: &[f32],
    #[spirv(descriptor_set = 0, binding = 2)] night: &Flat,
    #[spirv(descriptor_set = 0, binding = 3)] smp: &spirv_std::Sampler,
    out: &mut Vec4,
) {
    *out = vec4(0.0, 0.0, 0.0, 1.0);
    let from = from_sky(look, table, frag.x, frag.y);
    if from.w < 0.5 {
        return;
    }
    // How it changes from pixel to pixel; at the edge of the shadow very much.
    let right = from_sky(look, table, frag.x + 1.0, frag.y);
    let down = from_sky(look, table, frag.x, frag.y + 1.0);
    let g = galactic(look, from);
    let dx = galactic(look, right) - g;
    let dy = galactic(look, down) - g;
    let flat = (g.x * g.x + g.y * g.y).max(1e-4);
    let uv = vec2(
        g.y.atan2(g.x) / (2.0 * PI) + 0.5,
        0.5 - g.z.max(-1.0).min(1.0).asin() / PI,
    );
    let c: Vec4 = night.sample_by_gradient(*smp, uv, slope(g, dx, flat), slope(g, dy, flat));
    *out = (c.truncate() * look.more.w).extend(1.0);
}

fn galactic(look: &Look, from: Vec4) -> Vec3 {
    let d = from.truncate();
    vec3(
        d.dot(look.middle.truncate()),
        d.dot(look.along.truncate()),
        d.dot(look.north.truncate()),
    )
}

fn slope(g: Vec3, d: Vec3, flat: f32) -> Vec2 {
    let l = (g.x * d.y - g.y * d.x) / flat / (2.0 * PI);
    let b = -d.z / flat.sqrt() / PI;
    vec2(l.max(-0.5).min(0.5), b.max(-0.5).min(0.5))
}

/// From light to the screen: what is very bright goes to white, as on film.
#[spirv(fragment)]
pub fn film_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 0, binding = 0)] hdr: &Flat,
    out: &mut Vec4,
) {
    let c: Vec4 = hdr.fetch(IVec2::new(at.x as i32, at.y as i32));
    let c = c.truncate().max(Vec3::ZERO).min(Vec3::splat(1e4));
    // Bright light spills over a little into the other two colours.
    let l = c.dot(vec3(0.2126, 0.7152, 0.0722));
    let c = c + (Vec3::splat(l) - c) * (0.12 * l / (l + 3.0));
    let one = |x: f32| 1.0 - (-1.15 * x).exp();
    let m = vec3(one(c.x), one(c.y), one(c.z));
    let n = (hash(at.x as i32, at.y as i32, 7) - 0.5) / 255.0;
    let step = vec3(m.x.sqrt(), m.y.sqrt(), m.z.sqrt()) * 1.9 + Vec3::splat(0.077);
    *out = (m + step * n).extend(1.0);
}
