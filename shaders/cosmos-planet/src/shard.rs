//! Moons of ice that break in the ring (research/notes/ring-moons-break.md). The host is
//! `cosmos-viewer/src/broken_moons.rs`.
//!
//! **From the run:** where each piece of the moons is, how fast, and how it was heated; from
//! that where each shard goes, how it turns and when it breaks off.
//! **Drawn:** that a shard is one hard block, what its broken sides look like, how the small
//! stuff looks, and how thick the powder is.
//!
//! The old ground has its map and is lit as a whole moon is (`moon.rs`), so that nothing jumps
//! when the shards take over. Broken ice is fresh and bright; the middle of a moon is rock.

use crate::moon::{lent, made_up, past_other, past_planet, rough, swept};
use crate::{Cube, Flat, Globe, Look, Spot, dust, step, within};
use spirv_std::Sampler;
use spirv_std::glam::{Mat4, UVec3, Vec2, Vec3, Vec4, ivec2, vec2, vec3, vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;

const PI: f32 = core::f32::consts::PI;



include!("../../cosmos-draw/src/orbit.rs");

/// Mirrored on the host.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Scene {
    pub view: Mat4,
    /// From the ring's places to the map of what stands in the Sun.
    pub shade: Mat4,
    /// w: tangent of half the field of view, across and up.
    pub right: Vec4,
    pub up: Vec4,
    /// w: how many pixels a length has at a distance of one.
    pub eye: Vec4,
    /// w: how bright a picture is taken.
    pub sun: Vec4,
    /// Where the middle of both was at the first of the two moments that the picture lies
    /// between. w: how much of the time between them is over.
    pub middle: Vec4,
    /// And at the second. w: that time.
    pub next: Vec4,
    /// The time since the last moment, once every piece is on its own way round the planet; 1
    /// if so; how many pieces; how many shards.
    pub time: Vec4,
    /// Pixels across and down, and of the picture of the powder.
    pub size: Vec4,
    /// Half the distance between two pieces as they lay in the moon; how much light one piece
    /// that is all powder stops, as an area; how wide the powder runs from its piece; the
    /// longest side of the smallest splinters.
    pub fine: Vec4,
    /// How far the map of the shadows reaches from its middle; how bright broken ice is; how
    /// many texels that map has; the time since the touch.
    pub reach: Vec4,
    /// What is a moon again, where it is now, and how it has turned since then.
    pub one: Vec4,
    pub one_turn: Vec4,
    pub two: Vec4,
    pub two_turn: Vec4,
    /// Balls about as large as what is whole. The ring draws their shadows itself. w: how large, 0
    /// for none.
    pub first_ball: Vec4,
    pub second_ball: Vec4,
    pub third_ball: Vec4,
    pub fourth_ball: Vec4,
}

/// A shard now. Mirrored on the host.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Placed {
    /// w: how much of its width is left.
    pub x: Vec4,
    /// What its own places are multiplied with. w: how far it is broken off; which moon; chance.
    pub a: Vec4,
    pub b: Vec4,
    pub c: Vec4,
    /// Its middle in the whole moon. w: its radius.
    pub from: Vec4,
}

/// A corner of the shards' triangles: its place in the whole moon and, in one word, the shard,
/// whether it lies on the old ground and which way is out.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Corner {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub word: u32,
}

/// A piece at one moment, around the middle of both.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Piece {
    /// w: MJ/kg it was heated by.
    pub x: Vec4,
    /// w: its shard as a number, and 8192 for each moon that it belongs to at last.
    pub v: Vec4,
}

fn hash(x: u32) -> u32 {
    let mut h = x.wrapping_mul(0x9e37_79b1);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

fn chance(x: u32) -> f32 {
    (hash(x) >> 8) as f32 / 16_777_216.0
}

fn way(x: u32) -> Vec3 {
    let z = 2.0 * chance(x) - 1.0;
    let t = 2.0 * PI * chance(x ^ 0x5bd1_e995);
    let r = (1.0 - z * z).max(0.0).sqrt();
    vec3(r * t.cos(), r * t.sin(), z)
}

fn unpacked(word: u32) -> Vec3 {
    let one = |k: u32| ((word >> k) & 511) as f32 / 255.0 - 1.0;
    let (x, y) = (one(0), one(9));
    let z = 1.0 - x.abs() - y.abs();
    let t = (-z).max(0.0);
    let x = x - if x >= 0.0 { t } else { -t };
    let y = y - if y >= 0.0 { t } else { -t };
    vec3(x, y, z).normalize()
}

const GROUND: u32 = 1 << 18;

/// Where every piece is now.
#[spirv(compute(threads(64), entry_point_name = "piece_cs"))]
pub fn piece_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] one: &[Piece],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] two: &[Piece],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] placed: &[Placed],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] out: &mut [Vec4],
) {
    let i = id.x as usize;
    if i >= scene.time.z as usize {
        return;
    }
    let (p, q) = (one[i], two[i]);
    let number = q.v.w as u32;
    let of = number >> 13;
    let place;
    let mut settles = 0.0;
    if scene.time.y > 0.5 && of > 0 {
        // It lies on what is a moon again: `one` has how it lay about its middle.
        let (at, turn) = if of == 1 {
            (scene.one, scene.one_turn)
        } else {
            (scene.two, scene.two_turn)
        };
        if at.w < 0.5 {
            // Gone, and so is all that lay on it.
            out[2 * i] = Vec4::ZERO;
            out[2 * i + 1] = Vec4::ZERO;
            return;
        }
        // It falls back onto the heap, and the powder settles.
        let falls = at.w - 1.0;
        let x = p.x.truncate() * (1.0 + (p.v.x - 1.0) * falls);
        settles = falls;
        let u = turn.truncate();
        place = at.truncate() + x + u.cross(u.cross(x) + x * turn.w) * 2.0;
    } else if scene.time.y > 0.5 {
        let mut v = Vec3::ZERO;
        place = drift(1.0, q.x.truncate(), q.v.truncate(), scene.time.x, &mut v);
    } else {
        let (t, dt) = (scene.middle.w, scene.next.w);
        let (t2, t3) = (t * t, t * t * t);
        let own = p.x.truncate() * (2.0 * t3 - 3.0 * t2 + 1.0)
            + p.v.truncate() * (dt * (t3 - 2.0 * t2 + t))
            + q.x.truncate() * (3.0 * t2 - 2.0 * t3)
            + q.v.truncate() * (dt * (t3 - t2));
        let middle = scene.middle.truncate();
        place = middle + (scene.next.truncate() - middle) * t + own;
    }
    // What its shard has lost is small stuff now.
    let shard = &placed[(number & 8191) as usize];
    let left = shard.x.w;
    // A crack makes it narrower too, and no powder.
    let gone = within((1.0 - left * left * left) * 1.02 - 0.02) * step(0.02, 0.25, shard.a.w);
    let heat = p.x.w + (q.x.w - p.x.w) * within(scene.middle.w);
    // On a heap rubble lies between the blocks and over them.
    out[2 * i] = place.extend(gone.max(0.6 * settles));
    // How far the pieces around it are by now, over how far they were.
    let apart = (place - shard.x.truncate()).length();
    let wide = 1.0 + (0.26 * apart / (shard.from.w * scene.fine.z).max(1e-6)).min(5.0);
    // Some parts of a moon are ground to powder far more than others: clumps and gaps.
    let c = chance((number & 8191) ^ 0x3d1);
    let powder = gone * (0.08 + 3.6 * c * c * c) * (1.0 - settles);
    // A direction is meaningful only for diverging material, before orbital drift.
    let mid = scene.middle.truncate().lerp(scene.next.truncate(), within(scene.middle.w));
    let expansion = step(0.6, 1.7, (place - mid).length() / scene.fine.z.max(1e-6));
    let stream = expansion.max(step(1.1, 3.0, wide)) * (1.0 - step(0.0, 0.3, scene.time.x));
    out[2 * i + 1] = vec4(scene.fine.x * wide, heat, powder, stream);
}

struct Lies {
    world: Vec3,
    rest: Vec3,
    n: Vec3,
    shard: usize,
    ground: bool,
}

fn lies(c: Corner, placed: &[Placed]) -> Lies {
    let shard = (c.word >> 19) as usize;
    let p = &placed[shard];
    let rest = vec3(c.x, c.y, c.z);
    let own = (rest - p.from.truncate()) * p.x.w;
    let world =
        p.x.truncate() + p.a.truncate() * own.x + p.b.truncate() * own.y + p.c.truncate() * own.z;
    Lies {
        world,
        rest,
        n: unpacked(c.word),
        shard,
        ground: c.word & GROUND != 0,
    }
}

#[spirv(vertex(entry_point_name = "shard_vs"))]
#[allow(clippy::too_many_arguments)]
pub fn shard_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] which: u32,
    #[spirv(uniform, descriptor_set = 2, binding = 0)] scene: &Scene,
    #[spirv(storage_buffer, descriptor_set = 2, binding = 1)] corners: &[Corner],
    #[spirv(storage_buffer, descriptor_set = 2, binding = 2)] placed: &[Placed],
    #[spirv(position)] out: &mut Vec4,
    out_world: &mut Vec3,
    out_rest: &mut Vec3,
    out_n: &mut Vec3,
    #[spirv(flat)] out_shard: &mut u32,
    #[spirv(flat)] out_ground: &mut u32,
    #[spirv(flat)] out_which: &mut u32,
) {
    let l = lies(corners[vertex as usize], placed);
    *out = scene.view * l.world.extend(1.0);
    *out_world = l.world;
    *out_rest = l.rest;
    *out_n = l.n;
    *out_shard = l.shard as u32;
    *out_ground = l.ground as u32;
    *out_which = which;
}

/// The shards alone, for the map of shadows and for what stands before the powder.
#[spirv(vertex(entry_point_name = "shard_shade_vs"))]
pub fn shard_shade_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] corners: &[Corner],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] placed: &[Placed],
    #[spirv(position)] out: &mut Vec4,
) {
    let l = lies(corners[vertex as usize], placed);
    *out = scene.shade * l.world.extend(1.0);
}

#[spirv(vertex(entry_point_name = "shard_deep_vs"))]
pub fn shard_deep_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] corners: &[Corner],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] placed: &[Placed],
    #[spirv(position)] out: &mut Vec4,
) {
    let l = lies(corners[vertex as usize], placed);
    *out = scene.view * l.world.extend(1.0);
}

/// How much of the Sun gets past the shards to `p`. The map holds depths, 1 next to the Sun.
fn sunlit(scene: &Scene, map: &Flat, p: Vec3, off: f32) -> f32 {
    sunlit_but(scene, map, p, off, Vec4::ZERO)
}

/// The same without the shards that lie in `ball`: a moon that is whole yet throws the soft shadow
/// it threw before ([`crate::moon::past_other`]).
fn sunlit_but(scene: &Scene, map: &Flat, p: Vec3, off: f32, ball: Vec4) -> f32 {
    let sun = scene.sun.truncate();
    let at = scene.shade * p.extend(1.0);
    let wide = scene.reach.z;
    let uv = vec2(0.5 + 0.5 * at.x, 0.5 - 0.5 * at.y) * wide - vec2(1.0, 1.0);
    if uv.x < 1.0 || uv.y < 1.0 || uv.x > wide - 4.0 || uv.y > wide - 4.0 {
        return 1.0;
    }
    let low = uv.floor();
    let part = uv - low;
    // What lies farther from the Sun than the map reaches is behind all that is in it.
    let own = (at.z + off / (2.0 * scene.reach.x)).max(0.0);
    let share = |k: i32, f: f32| {
        if k == 0 {
            1.0 - f
        } else if k == 1 {
            1.0
        } else {
            f
        }
    };
    let mut sum = 0.0;
    let mut k = 0;
    while k < 9 {
        let (x, y) = (k % 3, k / 3);
        let there: Vec4 = map.fetch(ivec2(low.x as i32 + x, low.y as i32 + y));
        let mut free = there.x <= own;
        if !free && ball.w > 0.0 {
            let by = p + sun * ((there.x - at.z) * 2.0 * scene.reach.x);
            free = (by - ball.truncate()).length() < 1.04 * ball.w;
        }
        if free {
            sum += share(x, part.x) * share(y, part.y);
        }
        k += 1;
    }
    sum * 0.25
}

/// The same on the ring, with an edge that is softer the farther away what throws the shadow
/// is. How much softer is by eye: the Sun is a dot at Saturn.
fn softly(scene: &Scene, map: &Flat, p: Vec3) -> f32 {
    const TAPS: i32 = 16;
    const FAR: f32 = 0.012;
    const SOFT: f32 = 0.11;
    let at = scene.shade * p.extend(1.0);
    let wide = scene.reach.z;
    let own = at.z.max(0.0);
    let tap = |k: i32, r: f32| {
        let turn = 2.399_963 * k as f32;
        let r = r / scene.reach.x * ((k as f32 + 0.5) / TAPS as f32).sqrt();
        let (x, y) = (at.x + r * turn.cos(), at.y + r * turn.sin());
        let (x, y) = ((0.5 + 0.5 * x) * wide, (0.5 - 0.5 * y) * wide);
        if x < 1.0 || y < 1.0 || x > wide - 2.0 || y > wide - 2.0 {
            return -1.0;
        }
        let there: Vec4 = map.fetch(ivec2(x as i32, y as i32));
        there.x
    };
    // How far off it is.
    let (mut sum, mut many) = (0.0, 0.0);
    let mut k = 0;
    while k < TAPS {
        let there = tap(k, FAR);
        if there > own {
            sum += there - own;
            many += 1.0;
        }
        k += 1;
    }
    if many < 0.5 {
        return 1.0;
    }
    let soft = (SOFT * 2.0 * scene.reach.x * sum / many).min(FAR);
    let mut clear = 0.0;
    let mut k = 0;
    while k < TAPS {
        if tap(k, soft) <= own {
            clear += 1.0 / TAPS as f32;
        }
        k += 1;
    }
    clear
}

/// How much of the Sun gets past the powder to `p`. The map holds how thick it is on the whole
/// way, and that times how deep it lies.
fn past_powder(scene: &Scene, map: &Flat, smp: &Sampler, p: Vec3) -> f32 {
    let at = scene.shade * p.extend(1.0);
    let uv = vec2(0.5 + 0.5 * at.x, 0.5 - 0.5 * at.y);
    let there: Vec4 = map.sample_by_lod(*smp, uv, 0.0);
    if there.x < 1e-4 {
        return 1.0;
    }
    let middle = there.y / there.x;
    // The part of it that lies nearer to the Sun.
    let wide = 0.35 * (there.z / there.x - middle * middle).max(0.0).sqrt() + 0.004;
    let part = step(-1.0, 1.0, (middle - at.z) / (4.0 * wide));
    let thick = there.x * part;
    // Ice sends most light on: it wanders through.
    0.35 * (-thick).exp() + 0.65 / (1.0 + 0.35 * thick)
}

#[spirv(fragment(entry_point_name = "shard_fs"))]
#[allow(clippy::too_many_arguments)]
pub fn shard_fs(
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] globes: &[Globe],
    #[spirv(uniform, descriptor_set = 0, binding = 1)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 2)] smp: &Sampler,
    #[spirv(descriptor_set = 1, binding = 0)] colours: &Cube,
    #[spirv(descriptor_set = 1, binding = 1)] slopes: &Cube,
    #[spirv(uniform, descriptor_set = 2, binding = 0)] scene: &Scene,
    #[spirv(storage_buffer, descriptor_set = 2, binding = 2)] placed: &[Placed],
    #[spirv(descriptor_set = 2, binding = 3)] shade: &Flat,
    #[spirv(descriptor_set = 2, binding = 4)] powder: &Flat,
    #[spirv(descriptor_set = 2, binding = 5)] plain: &Sampler,
    world: Vec3,
    rest: Vec3,
    normal: Vec3,
    #[spirv(flat)] shard: u32,
    #[spirv(flat)] ground: u32,
    #[spirv(flat)] which: u32,
    out: &mut Vec4,
) {
    let g = &globes[which as usize];
    let s = &placed[shard as usize];
    let wide = s.a.truncate().length();
    let by = 1.0 / wide.max(1e-9);
    let (a, b, c) = (s.a.truncate() * by, s.b.truncate() * by, s.c.truncate() * by);
    // Along the shard's own axes, in which it lies as it did in the whole moon.
    let own = |v: Vec3| vec3(v.dot(a), v.dot(b), v.dot(c));
    let away = world - scene.eye.truncate();
    let far = away.length();
    let ray = away * (1.0 / far);
    let (dir, sun) = (own(ray).normalize(), own(scene.sun.truncate()).normalize());
    // A pixel, in radii of the moon.
    let across = far / scene.eye.w * by;
    let mut n = normal.normalize();
    let old = ground != 0;
    let mut colour;
    let mut open = 1.0;
    let mut snow = 0.92;
    let slow = g.haze.w > 0.5;
    if old {
        n = rest.normalize();
        let mu = (-n.dot(dir)).max(0.0);
        let slide = |v: Vec3| {
            let v = own(v);
            let v = (v - dir * v.dot(dir)) * across;
            v + dir * (v.dot(n) / mu.max(0.06))
        };
        let (dx, dy) = (slide(look.right.truncate()), slide(-look.up.truncate()));
        let east = crate::unit_or(vec3(-n.y, n.x, 0.0), Vec3::X);
        let north = n.cross(east);
        let soft = (3.0 * (1.0 - g.spot.w)).exp2();
        let spot = Spot::turning(n, dx, dy, east, 0.0, soft, slow);
        colour = spot.read_close(colours, smp, g.haze.x).truncate();
        let mut lean = Vec3::ZERO;
        if g.has.x > 0.5 {
            let s = spot.read_close(slopes, smp, if slow { 0.0 } else { g.fall.w });
            let s = (vec2(s.x, s.y) * 255.0 - vec2(128.0, 128.0)) * (g.z.w / 127.0);
            let sure = step(0.0, 0.004, 1.0 - n.z.abs());
            lean = (east * s.x + north * s.y) * sure;
        }
        let coarse = (n - lean).normalize();
        let high = coarse.dot(sun);
        let flat = sun - coarse * high;
        let aside = flat.length().max(1e-4);
        let pixel = across / mu.max(0.12).sqrt();
        let mut slope = lean;
        if g.spot.w > 0.0 {
            let fine = made_up(g, n, flat * (1.0 / aside), high / aside, pixel, slow);
            slope += fine.lean * g.spot.w;
            colour *= fine.tone;
            open = fine.open;
        }
        let bare = step(0.10, 0.50, slope.length());
        colour *= 0.97 + (0.08 + 0.75 * g.band.w) * bare;
        snow = g.band.w;
        n = (n - slope).normalize();
    } else {
        // Broken ice: steps and hollows at every size down to a pixel.
        let mut lean = Vec3::ZERO;
        let mut tone = 0.0;
        let mut k = 0;
        let mut wave = 9.0;
        let mut much = 0.30;
        while k < 5 {
            // Not finer than two pixels.
            let shows = step(0.55, 0.25, wave * across);
            if shows > 0.0 {
                let r = rough(rest * wave + Vec3::splat(3.1 * k as f32));
                // Flat sides that meet in an edge, as ice breaks.
                let edge = if r.w < 0.0 { -1.0 } else { 1.0 };
                lean += r.truncate() * (edge * much * shows * 0.62);
                tone += r.w.abs() * much * shows;
            }
            wave *= 2.3;
            much *= 0.80;
            k += 1;
        }
        lean -= n * lean.dot(n);
        n = (n - lean).normalize();
        // Under the old ground lies a skin that is as dark as it, in the middle rock.
        let deep = 1.0 - rest.length();
        let fresh = vec3(1.0, 0.985, 0.955) * scene.reach.y * (0.86 + 0.35 * tone);
        let skin = g.own.truncate() * (0.75 + 0.3 * tone);
        colour = skin + (fresh - skin) * step(0.0, 0.035, deep - 0.02 * tone);
        let core = step(0.36, 0.29, rest.length() + 0.05 * tone);
        colour = colour + (vec3(0.17, 0.155, 0.14) - colour) * core;
        snow = snow + (0.2 - snow) * core;
    }
    let mu = (-n.dot(dir)).max(0.02);
    let mut lit = n.dot(sun).max(0.0) * open;
    let flat = (a * normal.x + b * normal.y + c * normal.z).normalize();
    // Where it is in the fixed axes of the moon that it came from.
    let body = |v: Vec3| {
        vec3(
            v.dot(g.x.truncate()),
            v.dot(g.y.truncate()),
            v.dot(g.z.truncate()),
        )
    };
    let at = g.eye.truncate() + body(ray) * (far * by);
    let there = body(a * n.x + b * n.y + c * n.z);
    // And from the middle of that moon, as it lay in it: the moon has flown on since it began.
    let lay = body(a * rest.x + b * rest.y + c * rest.z);
    let to_sun = g.sun.truncate();
    if lit > 0.0 {
        let slant = 1.0 - flat.dot(scene.sun.truncate()).max(0.0);
        let off = scene.reach.x * (0.0016 + 0.004 * slant);
        // The other moon, as far as it is whole.
        let other = if s.b.w > 0.5 { scene.first_ball } else { scene.second_ball };
        lit *= sunlit_but(scene, shade, world + flat * (0.6 * off), off, other);
        if other.w > 0.0 {
            let ragged = rough(lay.normalize() * 9.0).w;
            lit *= past_other(other, world, scene.sun.truncate(), wide, ragged);
        }
        lit *= past_powder(scene, powder, plain, world);
        lit *= past_planet(g, at, lay, to_sun, swept(g, lay.normalize()));
    }
    let mut light = Vec3::ZERO;
    if lit > 0.0 {
        let side = (-sun.dot(dir)).max(-1.0).min(1.0).acos() * (180.0 / PI);
        let dusty = dust(lit, mu, side);
        let ahead = 1.0 + 2.6 * step(105.0, 165.0, side);
        light = Vec3::splat((dusty + (lit * 1.05 - dusty) * snow) * ahead);
    }
    // Bright ice all round lights what lies in the shade a little: less once it is alone.
    light += lent(g, at, lay, there, to_sun);
    *out = (colour * light * g.sun.w).extend(1.0);
}

/// Splinters: so many for each piece.
const SPLINTERS: u32 = 5;

fn corner(vertex: u32) -> Vec2 {
    let i = vertex % 6;
    let right = i == 1 || i == 2 || i == 4;
    let top = i == 2 || i == 4 || i == 5;
    vec2(
        if right { 1.0 } else { -1.0 },
        if top { 1.0 } else { -1.0 },
    )
}

#[spirv(vertex(entry_point_name = "splinter_vs"))]
#[allow(clippy::too_many_arguments)]
pub fn splinter_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] pieces: &[Vec4],
    #[spirv(descriptor_set = 0, binding = 2)] shade: &Flat,
    #[spirv(descriptor_set = 0, binding = 3)] powder: &Flat,
    #[spirv(descriptor_set = 0, binding = 4)] plain: &Sampler,
    #[spirv(position)] out: &mut Vec4,
    out_at: &mut Vec2,
    #[spirv(flat)] out_seed: &mut u32,
    #[spirv(flat)] out_turn: &mut Vec4,
    #[spirv(flat)] out_light: &mut Vec2,
) {
    let i = instance / SPLINTERS;
    let seed = hash(instance.wrapping_add(77));
    let (p, q) = (pieces[2 * i as usize], pieces[2 * i as usize + 1]);
    // Outside of the picture, all six in one place.
    *out = vec4(2.0, 2.0, 0.5, 1.0);
    *out_at = Vec2::ZERO;
    *out_seed = seed;
    *out_turn = Vec4::ZERO;
    *out_light = Vec2::ZERO;
    // Hot ice leaves none: it is water, and then frost.
    let melts = step(0.35, 1.0, q.y);
    if p.w * (1.0 - melts) <= chance(seed ^ 3) {
        return;
    }
    let offset = way(seed) * (chance(seed ^ 11).powf(0.5) * 1.35 * q.x);
    let radial = away(scene, p.truncate());
    let to = offset + (radial * (3.2 * radial.dot(offset)) - 0.8 * offset) * q.w;
    let x = p.truncate() + to;
    // Many small ones and few large ones, by the law of the shards.
    let size = scene.fine.w * (1.0 - 0.52 * q.w) * (0.004 + chance(seed ^ 5)).powf(-1.0 / 2.85);
    let clip = scene.view * x.extend(1.0);
    if clip.w <= 0.0 {
        return;
    }
    let pixels = size * scene.eye.w / clip.w;
    // Smaller than a pixel it is a pixel that is less bright.
    let shown = pixels.max(0.75);
    let c = corner(vertex);
    let by = vec2(2.0 / scene.size.x, 2.0 / scene.size.y) * (shown + 0.5);
    *out = clip + vec4(c.x * by.x, c.y * by.y, 0.0, 0.0) * clip.w;
    *out_at = c * ((shown + 0.5) / shown);
    let part = pixels / shown;
    let lit = sunlit(scene, shade, x, 0.0) * past_powder(scene, powder, plain, x);
    *out_light = vec2(lit * past(scene, x), part * part);
    // How it tumbles: once round in this much time, more slowly the larger it is.
    let spin = (chance(seed ^ 7) - 0.5) * 90.0 * (scene.fine.w / size).sqrt();
    *out_turn = way(seed ^ 9).extend(spin * scene.reach.w);
}

/// Whether the planet stands before `p`.
fn hidden(scene: &Scene, p: Vec3) -> bool {
    let eye = scene.eye.truncate();
    let way = p - eye;
    let t = within(-eye.dot(way) / way.dot(way));
    (eye + way * t).length() < 0.30
}

/// How much sunlight gets past the planet. It has a radius of 0.30 around 0.
fn past(scene: &Scene, p: Vec3) -> f32 {
    let sun = scene.sun.truncate();
    let along = p.dot(sun);
    if along >= 0.0 {
        return 1.0;
    }
    let off = (p - sun * along).length() * (1.0 / 0.30);
    let soft = 0.015 - 0.1 * along;
    step(1.0 - soft, 1.0 + soft, off)
}

/// Turned about `axis` by an angle.
fn turned(v: Vec3, axis: Vec3, by: f32) -> Vec3 {
    let (s, c) = (by.sin(), by.cos());
    v * c + axis.cross(v) * s + axis * (axis.dot(v) * (1.0 - c))
}

/// A splinter: a block with nine flat sides that lie by chance, seen from the eye.
#[spirv(fragment(entry_point_name = "splinter_fs"))]
#[allow(clippy::too_many_arguments)]
pub fn splinter_fs(
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    at: Vec2,
    #[spirv(flat)] seed: u32,
    #[spirv(flat)] turn: Vec4,
    #[spirv(flat)] light: Vec2,
    out: &mut Vec4,
) {
    let mut near = -9.0;
    let mut far = 9.0;
    let mut n = Vec3::Z;
    let mut k = 0;
    while k < 9 {
        let mut side = way(seed.wrapping_add(131 * k));
        // Opposite sides, or it would be open.
        if k == 1 || k == 3 || k == 5 {
            side = -way(seed.wrapping_add(131 * (k - 1)) ^ 0) + side * 0.35;
        }
        let side = turned(side.normalize(), turn.truncate(), turn.w);
        let deep = 0.42 + 0.5 * chance(seed.wrapping_add(17 * k));
        let rest = deep - side.x * at.x - side.y * at.y;
        if side.z > 1e-3 {
            // Towards the eye is up.
            let z = rest / side.z;
            if z < far {
                far = z;
                n = side;
            }
        } else if side.z < -1e-3 {
            near = near.max(rest / side.z);
        } else if rest < 0.0 {
            spirv_std::arch::kill();
        }
        k += 1;
    }
    if near >= far {
        spirv_std::arch::kill();
    }
    let back = scene.up.truncate().cross(scene.right.truncate()) * -1.0;
    let n = scene.right.truncate() * n.x + scene.up.truncate() * n.y + back * n.z;
    let lit = n.dot(scene.sun.truncate()).max(0.0) * light.x;
    let ice = vec3(1.0, 0.985, 0.955) * scene.reach.y * (0.55 + 0.45 * chance(seed ^ 21));
    let rgb = ice * ((lit * 1.05 + 0.004) * scene.sun.w);
    *out = (rgb * light.y).extend(light.y);
}

#[spirv(vertex(entry_point_name = "powder_vs"))]
#[allow(clippy::too_many_arguments)]
pub fn powder_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] pieces: &[Vec4],
    #[spirv(descriptor_set = 0, binding = 2)] shade: &Flat,
    #[spirv(descriptor_set = 0, binding = 3)] powder: &Flat,
    #[spirv(descriptor_set = 0, binding = 4)] plain: &Sampler,
    #[spirv(position)] out: &mut Vec4,
    out_at: &mut Vec2,
    #[spirv(flat)] out_much: &mut Vec4,
    out_high: &mut f32,
) {
    let (p, q) = (pieces[2 * instance as usize], pieces[2 * instance as usize + 1]);
    *out = vec4(2.0, 2.0, 0.5, 1.0);
    *out_at = Vec2::ZERO;
    *out_much = Vec4::ZERO;
    *out_high = 0.0;
    let x = p.truncate();
    let clip = scene.view * x.extend(1.0);
    if q.z <= 0.0 || clip.w <= 0.0 || hidden(scene, x) {
        return;
    }
    // What was melted leaves finer grains, which hide more.
    let much = q.z * (1.0 + 2.5 * step(0.35, 1.0, q.y));
    let r = q.x * 1.7;
    let pixels = (r * scene.eye.w * scene.size.w / scene.size.y / clip.w).max(1.0);
    let r = r.max(pixels * clip.w * scene.size.y / (scene.eye.w * scene.size.w));
    let c = corner(vertex) * 2.2;
    let radial = away(scene, x);
    let axis = vec2(scene.right.truncate().dot(radial), scene.up.truncate().dot(radial));
    let pos = footprint(c, axis, q.w);
    let world = x + (scene.right.truncate() * pos.x + scene.up.truncate() * pos.y) * r;
    *out = scene.view * world.extend(1.0);
    *out_at = c;
    // Seen as thick as it is in the middle of the puff.
    let thick = scene.fine.y * much / (PI * r * r);
    // Light goes on and on between grains of ice, also to where the Sun does not shine.
    let past_it = past_powder(scene, powder, plain, x);
    let lit = (0.12 + 0.88 * sunlit(scene, shade, x, 0.0)) * past_it * past_it.sqrt();
    // Of a thick cloud one sees the side that is nearer: what lies nearer counts for more.
    let t = within(scene.middle.w);
    let middle = scene.middle.truncate() * (1.0 - t) + scene.next.truncate() * t;
    let look = (middle - scene.eye.truncate()).normalize();
    let nearer = (middle - x).dot(look) / (0.22 * scene.reach.x);
    let counts = nearer.max(-4.0).min(4.0).exp();
    *out_much = vec4(thick, lit * past(scene, x), q.y, counts);
    // Before the ring or behind it, as the eye sees it: over the plane, in radii of the puff.
    let side = if scene.eye.z < 0.0 { -1.0 } else { 1.0 };
    *out_high = world.z * side / r;
}

/// Thick, and thick times light, of what lies behind the ring and before it.
#[spirv(fragment(entry_point_name = "powder_fs"))]
pub fn powder_fs(
    at: Vec2,
    #[spirv(flat)] much: Vec4,
    high: f32,
    behind: &mut Vec4,
    front: &mut Vec4,
) {
    let thick = much.x * (-at.dot(at)).exp();
    if thick < 1e-5 {
        spirv_std::arch::kill();
    }
    let part = step(-0.9, 0.9, high);
    let all = vec4(thick, thick * much.y * much.w, thick * within(much.z), thick * much.w);
    *behind = all * (1.0 - part);
    *front = all * part;
}

// Project the measured separation from the collision centre into each view.
fn away(scene: &Scene, x: Vec3) -> Vec3 {
    let mid = scene.middle.truncate().lerp(scene.next.truncate(), within(scene.middle.w));
    let delta = x - mid;
    delta * (1.0 / delta.length().max(scene.fine.z))
}

// Elongate the projected kernel along expansion and narrow it across the
// stream. Reciprocal axes keep its area and integrated opacity unchanged.
fn footprint(c: Vec2, axis: Vec2, stream: f32) -> Vec2 {
    let sq = axis.dot(axis);
    let stretch = 3.5 * stream;
    let ratio = 1.0 + stretch * sq;
    c / ratio + axis * (axis.dot(c) * (stretch * (1.0 + 1.0 / ratio)))
}

#[test]
fn projected_powder_preserves_area_even_when_viewed_end_on() {
    for axis in [Vec2::ZERO, Vec2::X, Vec2::Y, vec2(0.6, -0.8), vec2(0.1, 0.3)] {
        for stream in [0.0, 0.25, 0.75, 1.0] {
            let a = footprint(Vec2::X, axis, stream);
            let b = footprint(Vec2::Y, axis, stream);
            assert!((a.x * b.y - a.y * b.x - 1.0).abs() < 1e-5);
            if stream == 0.0 || axis == Vec2::ZERO {
                assert_eq!((a, b), (Vec2::X, Vec2::Y));
            } else {
                assert!(footprint(axis, axis, stream).length() > axis.length());
            }
        }
    }
}

/// The powder as the Sun sees it.
#[spirv(vertex(entry_point_name = "powder_shade_vs"))]
pub fn powder_shade_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] pieces: &[Vec4],
    #[spirv(position)] out: &mut Vec4,
    out_at: &mut Vec2,
    #[spirv(flat)] out_much: &mut Vec2,
) {
    let (p, q) = (pieces[2 * instance as usize], pieces[2 * instance as usize + 1]);
    let at = scene.shade * p.truncate().extend(1.0);
    let c = corner(vertex) * 2.2;
    let r = (q.x * 1.7).max(scene.reach.x / 220.0);
    let much = q.z * (1.0 + 2.5 * step(0.35, 1.0, q.y));
    let axis = scene.shade * away(scene, p.truncate()).extend(0.0);
    let pos = footprint(c, vec2(axis.x, axis.y) * scene.reach.x, q.w);
    *out = vec4(at.x + pos.x * r / scene.reach.x, at.y + pos.y * r / scene.reach.x, 0.5, 1.0);
    if q.z <= 0.0 {
        *out = vec4(2.0, 2.0, 0.5, 1.0);
    }
    *out_at = c;
    *out_much = vec2(scene.fine.y * much / (PI * r * r), at.z);
}

#[spirv(fragment(entry_point_name = "powder_shade_fs"))]
pub fn powder_shade_fs(at: Vec2, #[spirv(flat)] much: Vec2, out: &mut Vec4) {
    let thick = much.x * (-at.dot(at)).exp();
    *out = vec4(thick, thick * much.y, thick * much.y * much.y, 1.0);
}

#[spirv(vertex(entry_point_name = "powder_veil_vs"))]
pub fn powder_veil_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(position)] out: &mut Vec4,
    out_uv: &mut Vec2,
) {
    let x = if vertex == 1 { 3.0 } else { -1.0 };
    let y = if vertex == 2 { 3.0 } else { -1.0 };
    *out = vec4(x, y, 0.5, 1.0);
    *out_uv = vec2(0.5 + 0.5 * x, 0.5 - 0.5 * y);
}

#[spirv(fragment(entry_point_name = "powder_veil_fs"))]
pub fn powder_veil_fs(
    uv: Vec2,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(descriptor_set = 0, binding = 1)] map: &Flat,
    #[spirv(descriptor_set = 0, binding = 2)] smp: &Sampler,
    out: &mut Vec4,
) {
    let c: Vec4 = map.sample_by_lod(*smp, uv, 0.0);
    if c.x < 2e-4 {
        spirv_std::arch::kill();
    }
    // Where hardly any is left nothing is seen of it: no fog without an end.
    let hides = 1.0 - (-c.x * c.x / (c.x + 0.10)).exp();
    let lit = c.y / c.w.max(1e-6);
    // Which way the Sun shines on it: grains throw light ahead.
    let ray = scene.up.truncate().cross(scene.right.truncate())
        + scene.right.truncate() * ((2.0 * uv.x - 1.0) * scene.right.w)
        + scene.up.truncate() * ((1.0 - 2.0 * uv.y) * scene.up.w);
    let cos = ray.normalize().dot(scene.sun.truncate());
    let g = 0.55;
    let thrown = (1.0 - g * g) / (1.0 + g * g - 2.0 * g * cos).max(1e-3).powf(1.5);
    // In a thick cloud the light forgets where it came from.
    let much = 0.52 + (0.22 * thrown - 0.22) * (-0.5 * c.x).exp();
    let ice = vec3(1.0, 0.98, 0.945) * scene.reach.y;
    *out = (ice * (hides * (lit * much * 1.8 + 0.0015) * scene.sun.w)).extend(hides);
}

/// How much of the Sun's light there still is in a shadow on the ring: as in `open_ring.rs`.
const SEEPS: f32 = 0.045;

/// How much sunlight gets past a ball to the ring at `p`, about as `ring` in `open_ring.rs` has it.
fn past_whole(ball: Vec4, p: Vec3, sun: Vec3) -> f32 {
    let to = ball.truncate() - p;
    let along = to.dot(sun);
    if ball.w <= 0.0 || along <= 0.0 {
        return 1.0;
    }
    let off = (to - sun * along).length();
    let soft = 0.05 * ball.w + 0.08 * along;
    step(ball.w - soft, ball.w + soft, off)
}

/// The shadow of all of it on the ring: a square in the ring's plane.
#[spirv(vertex(entry_point_name = "on_ring_vs"))]
pub fn on_ring_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(position)] out: &mut Vec4,
    out_world: &mut Vec3,
) {
    let c = corner(vertex);
    let t = within(scene.middle.w);
    let middle = scene.middle.truncate() * (1.0 - t) + scene.next.truncate() * t;
    let sun = scene.sun.truncate();
    // As far as shadows fall from the height of the map's reach.
    let r = scene.reach.x * (1.0 + 1.0 / sun.z.abs().max(0.2));
    let world = vec3(middle.x + c.x * r, middle.y + c.y * r, 0.0);
    *out = scene.view * world.extend(1.0);
    *out_world = world;
}

#[spirv(fragment(entry_point_name = "on_ring_fs"))]
pub fn on_ring_fs(
    world: Vec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(descriptor_set = 0, binding = 2)] shade: &Flat,
    #[spirv(descriptor_set = 0, binding = 3)] powder: &Flat,
    #[spirv(descriptor_set = 0, binding = 4)] plain: &Sampler,
    out: &mut Vec4,
) {
    let r = world.length();
    let there = step(0.545, 0.56, r) * step(0.856, 0.84, r);
    // Under the balls the ring is dark already, and no light is taken twice.
    let sun = scene.sun.truncate();
    let balls = past_whole(scene.first_ball, world, sun)
        * past_whole(scene.second_ball, world, sun)
        * past_whole(scene.third_ball, world, sun)
        * past_whole(scene.fourth_ball, world, sun);
    let seeps = |lit: f32| SEEPS + (1.0 - SEEPS) * lit;
    let shards = softly(scene, shade, world).min(balls);
    let lit = seeps(shards) / seeps(balls) * past_powder(scene, powder, plain, world);
    let dark = (1.0 - lit) * there;
    if dark < 0.003 {
        spirv_std::arch::kill();
    }
    *out = vec4(0.0, 0.0, 0.0, dark);
}
