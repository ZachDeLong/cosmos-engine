//! Shaders of a black hole (docs/BLACK-HOLE.md), authored in Rust and compiled
//! to SPIR-V with Rust-GPU. The host side is `crates/cosmos-viewer/src/hole.rs`.
//!
//! 1. `map_fs`: the disc's texture, once a frame: what matter has done to
//!    itself while it went round. `half_fs`: smaller copies of it.
//! 2. `hole_fs`: for every pixel, the way its light took (`kerr.rs`, exact, for a
//!    hole that spins), and what it met: gas of the disc, the sky with the real
//!    stars, or the hole.
//! 3. `fall_*` and `move_cs`: pieces of a star that came too near (`fall.rs`).
//! 4. `gather_fs`, `less_fs`, `more_fs`, `develop_fs`: a camera's exposure,
//!    glare and film (`film.rs`).
//!
//! There are two looks. The accurate one shows what was worked out, and only the
//! exposure is free. The movie look has a disc of a colour that somebody chose,
//! evened out so that both sides show. The ways of light are the same in both.

#![no_std]

use spirv_std::arch::Derivative;
use spirv_std::glam::{vec2, vec3, vec4, Vec2, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::{Image, Sampler};

/// `kerr.rs`, `matter.rs` and `aim.rs` name the ones that they use.
type R = f32;
type V = Vec3;

mod aim;
mod cells;
pub mod coarse;
pub mod disc;
pub mod fall;
pub mod film;
mod kerr;
mod matter;
#[path = "../../cosmos-sun/src/shape.rs"]
#[allow(dead_code)]
mod shape;

pub type Flat = Image!(2D, type = f32, sampled);
pub type Volume = Image!(3D, type = f32, sampled);

pub const PI: f32 = core::f32::consts::PI;
pub const TAU: f32 = core::f32::consts::TAU;

/// The hole as the eye sees it, std140, 304 bytes. Mirrored on the host.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Look {
    /// Tangents of half the field of view, across and up; the width of a pixel at
    /// distance 1; how many more rays a pixel gets that sees too much at once.
    pub lens: Vec4,
    /// Pixels across and down, and where in a pixel this picture looks.
    pub size: Vec4,
    /// The hole: spin, horizon, the horizon inside it, `Spin::dragged` at the eye.
    pub hole: Vec4,
    /// The eye: its direction from the hole, and 1/r.
    pub place: Vec4,
    /// How the light of a pixel starts: each times its direction (right, up,
    /// ahead) and 1 is a number: energy, change of 1/r, change of the direction.
    pub energy: Vec4,
    pub inward: Vec4,
    pub across: [Vec4; 3],
    /// Time at the eye less `Spin::tortoise` there, and with it, both less the
    /// time of the disc's map; that time; a number that changes with each picture.
    pub clocks: Vec4,
    /// Inner and outer radius of the disc, how thick it is over its radius, and
    /// how much of it light meets on its way straight through (0: no disc).
    pub disc: Vec4,
    /// 1 for the accurate look and 0 for the film's, exposure, brightness of the
    /// painted sky, and how much of the shift in frequency is shown (1: all).
    pub light: Vec4,
    /// The disc's surface: how much of the darkening towards the edge there is,
    /// how far its texture changes the temperature, how strong the texture is, and
    /// how much gas hangs above the disc.
    pub surface: Vec4,
    /// Logarithm of the brightness that is shown as 1, and how strongly
    /// differences in brightness show (1: as they are). Of the stars: their light,
    /// and how large they are in pixels.
    pub tone: Vec4,
    /// Pieces of a star: light of each, size, temperature, and how many.
    pub fall: Vec4,
    /// The light of the stars that are too close together to be told apart, and how
    /// long the steps of a ray are over the usual. Pixels from one ray to the next that
    /// is followed for several of them (`coarse.rs`; 0: none), and such rays in a row.
    pub more: Vec4,
    /// The galaxy: towards its middle, along its plane, and its north pole.
    pub middle: Vec4,
    pub along: Vec4,
    pub north: Vec4,
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn within(x: f32) -> f32 {
    x.max(0.0).min(1.0)
}

/// Columns of the table of colours, and the temperatures of its ends.
pub const COLOURS: u32 = 1024;
pub const COLDEST: f32 = 500.0;
pub const HOTTEST: f32 = 10_000_000.0;

const Y: Vec3 = vec3(0.2126, 0.7152, 0.0722);

/// Colour of something as hot as this, with a brightness of 1, and the logarithm
/// of its true brightness in candela per square metre.
pub fn tint(colours: &[Vec4], kelvin: f32) -> Vec4 {
    let long = (HOTTEST / COLDEST).ln();
    let hot = (kelvin / COLDEST).max(1.0).ln();
    let x = (hot / long * (COLOURS - 1) as f32).min(COLOURS as f32 - 1.001);
    let k = x as u32;
    let a = colours[k as usize];
    let b = colours[(k + 1) as usize];
    let mut c = a + (b - a) * (x - k as f32);
    // Hotter still, the colour stays and the light grows as the temperature.
    c.w += (hot - long).max(0.0);
    c
}

/// Its light on the picture: as bright as it is if `tone.y` is 1. With less, what
/// is ten times as bright is shown only ten to the power of that as bright.
pub fn glow(look: &Look, colours: &[Vec4], kelvin: f32) -> Vec3 {
    let c = tint(colours, kelvin);
    c.truncate() * (((c.w - look.tone.x) * look.tone.y).exp() * look.light.y)
}

/// One triangle over the whole picture.
#[spirv(vertex)]
pub fn full_vs(#[spirv(vertex_index)] i: u32, #[spirv(position)] out: &mut Vec4) {
    let x = if i == 1 { 3.0 } else { -1.0 };
    let y = if i == 2 { 3.0 } else { -1.0 };
    *out = vec4(x, y, 0.0, 1.0);
}

/// Direction of a pixel's light as the eye sees it, by the picture: right, up and
/// ahead, a unit vector.
fn sight(look: &Look, at: Vec2) -> Vec3 {
    let x = (2.0 * at.x / look.size.x - 1.0) * look.lens.x;
    let y = (1.0 - 2.0 * at.y / look.size.y) * look.lens.y;
    vec3(x, y, 1.0).normalize()
}

/// Where a ray met the disc.
#[derive(Copy, Clone)]
pub struct Hit {
    /// 1/r, and the direction from the hole there when the light left.
    pub u: f32,
    pub way: Vec2,
    /// How far the gas there has gone around since then.
    pub wind: f32,
    /// Shift of the light's frequency, and the cosine of its angle to the disc's
    /// axis for the gas.
    pub shift: f32,
    pub slant: f32,
    /// How many times it had crossed the plane of the disc before.
    pub order: f32,
}

const NONE: Hit = Hit {
    u: 1.0,
    way: Vec2::ZERO,
    wind: 0.0,
    shift: 1.0,
    slant: 1.0,
    order: -1.0,
};
/// How many times a ray's light is taken from the disc.
const HITS: usize = 3;

/// A ray and what it met.
struct Found {
    hits: [Hit; HITS],
    count: usize,
    /// Where on the sky it came from, if it did, and its energy far away.
    from: Vec3,
    sky: bool,
    energy: f32,
    /// How far it went around the hole.
    sweep: f32,
    /// What it met, in order, to see whether its neighbours met the same: `count`, 4
    /// for the sky, and from bit 3 on, for each time that it crossed the plane of the
    /// disc, 1 inside of it, 2 on it, 3 where it fades, 4 outside of it and 0 far
    /// outside.
    key: u32,
}

/// The ray that the eye sees in a direction, and its energy.
fn start(look: &Look, dir: Vec3) -> (kerr::Spin, kerr::Walk, f32) {
    let hole = kerr::Spin {
        a: look.hole.x,
        rim: look.hole.y,
        under: look.hole.z,
    };
    let d = dir.extend(1.0);
    let m = vec3(
        look.across[0].dot(d),
        look.across[1].dot(d),
        look.across[2].dot(d),
    );
    let e = look.energy.dot(d);
    let n = look.place.truncate();
    let walk = kerr::Walk::new(&hole, e, look.place.w, look.inward.dot(d), n, m);
    (hole, walk, e)
}

/// `fine`: how long its steps are over the usual.
fn follow(look: &Look, dir: Vec3, fine: f32) -> Found {
    let (hole, mut walk, e) = start(look, dir);
    walk.fine = fine;
    let mut found = Found {
        hits: [NONE; HITS],
        count: 0,
        from: Vec3::Z,
        sky: false,
        energy: e,
        sweep: 0.0,
        key: 0,
    };
    let there = look.disc.w > 0.0;
    let opaque = look.light.x > 0.5;
    let mut order = 0.0;
    let mut k = 0;
    while k < 16 {
        k += 1;
        let what = walk.next(hole.a, 400);
        if what == kerr::CROSSES {
            let hit = walk.hit;
            let r = 1.0 / hit.u.max(1e-6);
            if there && k < 10 {
                let class = if r <= look.disc.x {
                    1
                } else if r > 2.0 * look.disc.y {
                    // So far out that no neighbour can have met it instead.
                    0
                } else if r >= look.disc.y {
                    4
                } else if r < look.disc.y * (1.0 - disc::FADES) {
                    2
                } else {
                    3
                };
                found.key |= class << (3 * k);
            }
            if there && r > look.disc.x && r < look.disc.y && found.count < HITS {
                let swing = walk.swing(&hole, &hit, walk.hit_way, look.hole.w);
                let way = kerr::turned(hit.n, swing);
                let when = walk.when(&hole, &hit, walk.hit_way, (look.clocks.x, look.clocks.y));
                let shift = hole.shift(hit.u, e, walk.ray.l);
                found.hits[found.count] = Hit {
                    u: hit.u,
                    way: vec2(way.x, way.y),
                    wind: -hole.turning(hit.u) * when,
                    shift,
                    slant: within(shift * hit.m.z.abs() * hit.u),
                    order,
                };
                found.count += 1;
                // Nothing shines through it, but for its outermost edge.
                if opaque && r < look.disc.y * (1.0 - disc::FADES) {
                    break;
                }
            }
            order += 1.0;
        } else {
            if what == kerr::FAR && e > 0.0 {
                let swing = walk.swing(&hole, &walk.at, walk.way, look.hole.w);
                found.from = kerr::turned(walk.at.n, swing).normalize();
                found.sky = true;
            }
            break;
        }
    }
    found.key |= found.count as u32 | ((found.sky as u32) << 2);
    found.sweep = walk.gone * walk.ray.k.max(0.0).sqrt();
    found
}

/// The painted Milky Way: longitude across, latitude down, in the galaxy's own
/// directions. `dx` and `dy`: how the direction changes from pixel to pixel.
fn far_sky(look: &Look, sky: &Flat, wrap: &Sampler, dir: Vec3, dx: Vec3, dy: Vec3) -> Vec3 {
    let to = |v: Vec3| {
        vec3(
            v.dot(look.middle.truncate()),
            v.dot(look.along.truncate()),
            v.dot(look.north.truncate()),
        )
    };
    let g = to(dir);
    let (gx, gy) = (to(dx), to(dy));
    let flat = (g.x * g.x + g.y * g.y).max(1e-4);
    let uv = vec2(
        g.y.atan2(g.x) / TAU + 0.5,
        0.5 - g.z.max(-1.0).min(1.0).asin() / PI,
    );
    let slope = |d: Vec3| {
        let l = (g.x * d.y - g.y * d.x) / flat / TAU;
        let b = -d.z / flat.sqrt() / PI;
        vec2(l.max(-0.5).min(0.5), b.max(-0.5).min(0.5))
    };
    let c: Vec4 = sky.sample_by_gradient(*wrap, uv, slope(gx), slope(gy));
    c.truncate()
}

/// Where a star shows no more than this many times its width.
const WIDE: f32 = 2.6;

/// One star in a pixel. `across` and `up` say how far the star is from the
/// pixel's own direction, in pixels.
#[allow(clippy::too_many_arguments)]
fn star(
    look: &Look,
    colours: &[Vec4],
    stars: &[Vec4],
    k: u32,
    off: Vec2,
    area: f32,
    blue: f32,
) -> Vec3 {
    let kelvin = stars[(2 * k) as usize].w;
    let light = stars[(2 * k + 1) as usize];
    let own = tint(colours, kelvin);
    let seen = tint(colours, kelvin * mix(1.0, blue, look.light.w));
    let brighter = (seen.w - own.w).exp();
    let dot = look.tone.w;
    let far = off.dot(off);
    if look.light.x > 0.5 {
        // What reaches the eye, spread over a few pixels and no more.
        if far > WIDE * WIDE * dot * dot {
            return Vec3::ZERO;
        }
        let spread = (-0.5 * far / (dot * dot)).exp() / (TAU * dot * dot);
        return seen.truncate() * (light.y * brighter / area * spread * look.tone.z);
    }
    // Faint stars are brightened, by the same rule as in `stars.rs`: what is 100
    // times as bright is shown 25 times as bright.
    let more = (look.lens.z * look.lens.z / area).min(400.0);
    let gain = (more * brighter).max(1e-9).powf(0.7);
    let peak = light.x * gain * look.tone.z;
    let px = dot * (1.0 + peak.min(9.0)).sqrt();
    let d = far / (px * px);
    if d > WIDE * WIDE || peak < 2e-4 {
        return Vec3::ZERO;
    }
    let edge = (-0.5 * WIDE * WIDE).exp();
    seen.truncate() * (peak * ((-0.5 * d).exp() - edge))
}

/// Light from a direction of the sky. Where a pixel covers much of it, its stars
/// cannot be told apart, and come from a picture (`faint`).
#[allow(clippy::too_many_arguments)]
fn sky_light(
    look: &Look,
    colours: &[Vec4],
    picture: &Flat,
    faint: &Flat,
    wrap: &Sampler,
    stars: &[Vec4],
    cells: &[u32],
    from: Vec3,
    dx: Vec3,
    dy: Vec3,
    blue: f32,
) -> Vec3 {
    // The glow of the Milky Way has about the colour of something this hot.
    const KELVIN: f32 = 5000.0;
    let own = tint(colours, KELVIN);
    let seen = tint(colours, KELVIN * mix(1.0, blue, look.light.w));
    let shifted = seen.truncate() / own.truncate() * (seen.w - own.w).exp();
    let mut light = far_sky(look, picture, wrap, from, dx, dy) * shifted * look.light.z;

    let (a, b, c) = (dx.dot(dx), dx.dot(dy), dy.dot(dy));
    let area2 = (a * c - b * b).max(1e-24);
    let long = (0.5 * (a + c + ((a - c) * (a - c) + 4.0 * b * b).sqrt())).sqrt();
    // In the movie look bright stars are larger.
    let most = if look.light.x > 0.5 {
        1.0
    } else {
        let more = look.lens.z * look.lens.z / area2.sqrt();
        (1.0 + (2.3 * look.tone.z * more.powf(0.7)).min(9.0)).sqrt()
    };
    let reach = WIDE * look.tone.w * most * long;
    // A piece of the sky is never narrower than two degrees. The film's stars, of which
    // the faint ones are brightened, can still be told apart a bit longer.
    let limit = if look.light.x > 0.5 { 0.0175 } else { 0.034 };
    let close = 1.0 - shape::step(0.6, 1.0, reach / limit);
    if close < 1.0 {
        light += far_sky(look, faint, wrap, from, dx, dy)
            * shifted
            * (look.more.x * (1.0 - close));
    }
    if close <= 0.0 {
        return light;
    }
    let area = area2.sqrt();
    let side = if from.z.abs() < 0.8 { Vec3::Z } else { Vec3::X };
    let t = from.cross(side).normalize() * reach;
    let s = from.cross(t);
    // The pieces under the corners of a square around the place, and, if it is wider
    // than a piece, under the middles of its sides and its own middle.
    let many = if reach > 0.0175 { 9 } else { 4 };
    let mut pieces = [u32::MAX; 9];
    let mut sum = Vec3::ZERO;
    let mut j = 0;
    while j < many {
        let (x, y) = if many == 4 {
            ((2 * (j % 2)) as f32 - 1.0, (2 * (j / 2)) as f32 - 1.0)
        } else {
            ((j % 3) as f32 - 1.0, (j / 3) as f32 - 1.0)
        };
        let piece = cells::cell(from + t * x + s * y);
        let mut before = false;
        let mut k = 0;
        while k < j {
            before = before || pieces[k as usize] == piece;
            k += 1;
        }
        pieces[j as usize] = piece;
        j += 1;
        if before {
            continue;
        }
        let mut k = cells[piece as usize];
        let end = cells[(piece + 1) as usize];
        while k < end {
            let to = stars[(2 * k) as usize].truncate() - from;
            if to.dot(to) < 4.0 * reach * reach {
                let (p, q) = (to.dot(dx), to.dot(dy));
                let off = vec2(c * p - b * q, a * q - b * p) / area2;
                sum += star(look, colours, stars, k, off, area, blue);
            }
            k += 1;
        }
    }
    light + sum * close
}

/// Light that reaches a pixel.
#[spirv(fragment)]
pub fn hole_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] colours: &[Vec4],
    #[spirv(descriptor_set = 0, binding = 2)] map: &Flat,
    #[spirv(descriptor_set = 0, binding = 3)] sky: &Flat,
    #[spirv(descriptor_set = 0, binding = 4)] wrap: &Sampler,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] heat: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] stars: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] cells: &[u32],
    #[spirv(descriptor_set = 0, binding = 8)] faint: &Flat,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 9)] nodes: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 10)] marks: &[u32],
    out: &mut Vec4,
) {
    let middle = vec2(at.x + look.size.z, at.y + look.size.w);
    let first = coarse::found(look, nodes, marks, vec2(at.x, at.y), middle);

    // How far apart the rays of neighbouring pixels are: from the neighbours.
    let mut gx = [Vec2::ZERO; HITS];
    let mut gy = [Vec2::ZERO; HITS];
    let mut j = 0;
    while j < HITS {
        let hit = first.hits[j];
        let log = -hit.u.ln();
        let (lx, ly) = (log.dfdx(), log.dfdy());
        let (wx, wy) = (hit.way.dfdx(), hit.way.dfdy());
        let (tx, ty) = (hit.wind.dfdx(), hit.wind.dfdy());
        let (ox, oy) = (hit.order.dfdx(), hit.order.dfdy());
        let round = |w: Vec2| hit.way.x * w.y - hit.way.y * w.x;
        let x = vec2(round(wx) + tx, lx);
        let y = vec2(round(wy) + ty, ly);
        // A neighbour that met the disc another time, or not at all, says nothing.
        let little = vec2(0.002, 0.002);
        gx[j] = if ox == 0.0 { x } else { little };
        gy[j] = if oy == 0.0 { y } else { little };
        j += 1;
    }
    let (sx, sy) = (first.from.dfdx(), first.from.dfdy());
    let apart = first.sweep.dfdx().abs() + first.sweep.dfdy().abs();

    let mut light = Vec3::ZERO;
    let mut left = 1.0f32;
    let mut j = 0;
    while j < first.count {
        let fades = gx[j].y.abs() + gy[j].y.abs();
        let (glow, dark) = disc::meet(
            look, colours, heat, map, wrap, &first.hits[j], gx[j], gy[j], fades,
        );
        light += glow * left;
        left *= dark;
        j += 1;
    }
    let blue = 1.0 / first.energy.max(1e-3);
    // What lies behind a thick disc is not worth more rays.
    let open = left > 0.02 || look.light.x > 0.5;
    let around = first.sweep > 3.6;
    if first.sky && left > 0.002 {
        light += sky_light(
            look, colours, sky, faint, wrap, stars, cells, first.from, sx, sy, blue,
        ) * left;
    } else {
        left = 0.0;
    }

    // Close to the edge of the shadow a pixel sees the disc and the sky several
    // times over. There one ray says little: it gets more of them.
    let more = look.lens.w as u32;
    if apart > 0.35 && around && more > 0 && open {
        let start = shape::hash(at.x as i32, at.y as i32, look.clocks.w as i32);
        let other = shape::hash(at.x as i32, at.y as i32, look.clocks.w as i32 + 77);
        let wide = 0.5 * apart.min(1.0);
        let mut k = 0;
        while k < more {
            k += 1;
            let x = start + 0.754_877_7 * k as f32;
            let y = other + 0.569_840_3 * k as f32;
            let part = vec2(x - x.floor() - 0.5, y - y.floor() - 0.5);
            // Several of them are averaged: each may be a little less exact.
            let ray = follow(look, sight(look, middle + part), 1.3 * look.more.y);
            let mut left = 1.0f32;
            let mut j = 0;
            while j < ray.count {
                let hit = ray.hits[j];
                let to = vec2(wide, 0.3 * wide);
                // The edge gets soft by the mean of the rays.
                let (glow, dark) =
                    disc::meet(look, colours, heat, map, wrap, &hit, to, to, 0.0);
                light += glow * left;
                left *= dark;
                j += 1;
            }
            if ray.sky && left > 0.002 {
                let side = if ray.from.z.abs() < 0.8 { Vec3::Z } else { Vec3::X };
                let t = ray.from.cross(side).normalize() * (0.3 * wide);
                let s = ray.from.cross(t);
                light += sky_light(
                    look, colours, sky, faint, wrap, stars, cells, ray.from, t, s, blue,
                ) * left;
            }
        }
        light = light / (more + 1) as f32;
    }
    // A picture made for the stars has a disc that is brighter than any number here.
    *out = light.min(Vec3::splat(3e4)).extend(left);
}

/// What the ray in the middle of a pixel met, as numbers, for tests: the way of
/// `hole_fs`, without colours. First 1 for the disc, 2 for the sky and 0 for the
/// hole. Then of the disc 1/r and the direction from the hole, or a direction of
/// the sky. Then of the disc the gas's way since, the shift, the slant and how
/// many times the ray had crossed its plane before; of the sky the energy far away
/// and how far the ray went around the hole.
#[spirv(fragment)]
pub fn probe_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 9)] nodes: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 10)] marks: &[u32],
    out: &mut Vec4,
    more: &mut Vec4,
) {
    let middle = vec2(at.x + look.size.z, at.y + look.size.w);
    let ray = coarse::found(look, nodes, marks, vec2(at.x, at.y), middle);
    *out = Vec4::ZERO;
    *more = Vec4::ZERO;
    if ray.count > 0 {
        let hit = ray.hits[0];
        *out = vec4(1.0, hit.u, hit.way.x, hit.way.y);
        *more = vec4(hit.wind, hit.shift, hit.slant, hit.order);
    } else if ray.sky {
        *out = vec4(2.0, ray.from.x, ray.from.y, ray.from.z);
        *more = vec4(ray.energy, ray.sweep, 0.0, 0.0);
    }
}

// -------------------------------------------- where a hole without spin shows it
//
// The falling star begins its search for a piece's picture there.

/// Rows and columns of the table that says where the hole shows a place:
/// columns are the angle at the hole between the place and the eye, from 0 to 3
/// pi, rows go with the square root of 2/r.
pub const ANGLES: u32 = 385;
pub const RADII: u32 = 97;

/// Where the light of a place comes from.
pub struct Image2 {
    /// Angle to the way straight to the hole.
    pub psi: f32,
    /// b du/dphi of its ray there, from -1 (straight out) to 1, and how u changes
    /// with `psi`.
    pub lean: f32,
    pub du: f32,
    /// How late it is.
    pub late: f32,
}

/// The place at angle `phi` and `u` = 1/r by the table. `phi` may be more than
/// half a turn: light that went the other way round, or once around it all.
pub fn image(table: &[Vec4], r0: f32, phi: f32, u: f32) -> Image2 {
    let x = (phi / (3.0 * PI) * (ANGLES - 1) as f32)
        .max(0.0)
        .min(ANGLES as f32 - 1.001);
    let y = ((2.0 * u).max(0.0).sqrt() * (RADII - 1) as f32).min(RADII as f32 - 1.001);
    let (i, j) = (x as u32, y as u32);
    let (s, t) = (x - i as f32, y - j as f32);
    let one = |i: u32, j: u32| table[(j * ANGLES + i) as usize];
    let low = one(i, j).lerp(one(i + 1, j), s);
    let high = one(i, j + 1).lerp(one(i + 1, j + 1), s);
    let c = low.lerp(high, t);
    Image2 {
        psi: c.x + straight(r0, phi, u),
        lean: c.y,
        du: c.z,
        late: c.w,
    }
}

/// Where the place would be seen if light went straight; past half a turn, where
/// the edge of the shadow is. The table holds the rest.
pub fn straight(r0: f32, phi: f32, u: f32) -> f32 {
    if phi > PI {
        return 0.0;
    }
    let f = (1.0 - 2.0 / r0).sqrt();
    (f * phi.sin()).atan2(r0 * u - phi.cos())
}

pub fn corner(i: u32) -> Vec2 {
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
