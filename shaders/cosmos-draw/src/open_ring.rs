//! The light of the ring the game starts with (research/notes/opening-ring-light.md). The
//! host is `cosmos-viewer/src/open_ring.rs`.
//!
//! The ring is a run of up to 100 million particles around a planet like Saturn. They have
//! been counted into an image, two counters a pixel (`cosmos_gpu::compact`, or [`splat_cs`]
//! for a small ring). From there on:
//!
//! 1. **How many there would be.** The ring starts even, so what lies on a pixel then follows
//!    from the camera alone ([`meets`]). Smaller and smaller copies of the counters carry both
//!    numbers ([`first_fs`]).
//! 2. **How many there are,** without the noise of counting ([`known_fs`]). From coarse to
//!    fine, and along the way a wave or a wake lies ([`lean_fs`]) before all round: where what was counted is farther from what is
//!    known so far than chance allows, the count is right, and otherwise what is known stays.
//!    Nothing is taken for a wave or a hole that chance could have made, and a hole that chance
//!    could not have made is one.
//! 3. **Light.** That many particles are ice of so much thickness, lit as Saturn's ring is
//!    (`saturn_ring.rs`): by the measured brightness of ice at each angle, with the planet's
//!    and the moons' shadows, and light from the planet's day side.
//!
//! Lengths are the ring's.

use crate::saturn_ring::{beyond_chance, grains_phase, phase, thrown};
use crate::stir::{self, Moon, Stirred};
use crate::{Frame, diverging, mark_color, past_ball, ray, ring_color, smoothstep as step};
use spirv_std::arch::atomic_i_add;
use spirv_std::glam::{UVec2, UVec3, Vec2, Vec3, Vec4, vec2, vec3, vec4};
use spirv_std::memory::{Scope, Semantics};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::{Image, Sampler};

type Flat = Image!(2D, type = f32, sampled);

const PI: f32 = core::f32::consts::PI;
const LIGHT: Vec3 = vec3(0.2126, 0.7152, 0.0722);
/// Counter's units of a particle (`UNITS` in cosmos-gpu). One that has splashed off a moon has
/// those of ten.
const UNITS: f32 = 16.0;
/// Up to so many particles the ring is counted by [`splat_cs`], and else by its own kernels
/// (`LARGE_RING`).
const SMALL: f32 = 1e6;
/// A share of the even ring that is not worth a word.
const FAINT: f32 = 0.05;
/// How thick the untouched ring is taken to be (its optical depth), or how much ice the particles
/// stand for. Not measured, chosen: thin enough that waves stand out on both sides of the ring
/// and low over it, and as thick as the C ring's thin parts.
pub(crate) const TAU: f32 = 0.12;
/// The square of the slopes that chance gives is about a quarter (`slope_fs`). From where on, against that, a
/// place is taken for stirred.
const STIRRED: (f32, f32) = (0.20, 0.38);
/// From how many standard deviations on something is taken for no chance, and when for sure.
const SURE: Vec2 = vec2(2.0, 3.5);
/// What chance hardly gets over: the square of a longest mean, taken together with its neighbours.
const BLOCK: f32 = 2.6;
/// How sure it has to be that something does not lie along the ring.
const LEAN: f32 = 0.5;
/// Smaller copies of the counters: from two pixels to 64.
const LEVELS: i32 = 6;

fn within(x: f32) -> f32 {
    x.max(0.0).min(1.0)
}

/// Where a line of sight comes to the ring's plane, and what a pixel is there.
pub(crate) struct Met {
    q: Vec2,
    r: f32,
    d: Vec3,
    /// In front of the camera.
    on: bool,
    away: f32,
    /// Sine of the height it comes in at.
    mu: f32,
    /// How wide the pixel is there, outwards.
    wide: f32,
    /// Particles on it, if the ring were as thick everywhere as it starts.
    pub(crate) each: f32,
    /// Radians of a pixel.
    px: f32,
}

pub(crate) fn meets(frame: &Frame, at: Vec2) -> Met {
    let d = ray(frame, vec4(at.x, at.y, 0.0, 0.0));
    let long = d.length();
    let d = d * (1.0 / long);
    let eye = frame.eye.truncate();
    let down = -d.z * if eye.z < 0.0 { -1.0 } else { 1.0 };
    let away = eye.z.abs().max(1e-5) / down.max(1e-9);
    let q = vec2(eye.x + d.x * away, eye.y + d.y * away);
    let r = q.length().max(1e-3);
    let mu = down.max(2e-3);
    let one = 2.0 * frame.up.w / frame.p0.y;
    let across = one / long * away;
    let flat = vec2(d.x, d.y).length().max(1e-6);
    let out_by = (q.x * d.x + q.y * d.y).abs() / (r * flat);
    let in_by = (1.0 - out_by * out_by).max(0.0).sqrt();
    let (from, to) = (frame.light.y, frame.light.z);
    let dense = frame.light.w / (PI * (to * to - from * from));
    Met {
        q,
        r,
        d,
        on: down > 1e-6 && away < 60.0,
        away,
        mu,
        wide: (out_by * across / mu).max(in_by * across).max(1e-6),
        each: dense * one * one * away * away / (long * long * long * mu),
        px: one / long,
    }
}

/// The share of a pixel that is over the ring as it starts.
fn inside(frame: &Frame, m: &Met) -> f32 {
    within((m.r - frame.light.y) / m.wide + 0.5) * within((frame.light.z - m.r) / m.wide + 0.5)
}

/// The share of a pixel in which neither the planet nor a moon stands before the plane.
fn open(frame: &Frame, discs: &[Vec4], m: &Met) -> f32 {
    let eye = frame.eye.truncate();
    let mut most = 0.0f32;
    let count = frame.outer.w as usize;
    let mut k = 0;
    while k <= count && k < 9 {
        let ball = discs[2 * k];
        let to = ball.truncate() - eye;
        let along = to.dot(m.d);
        if along > 0.0 {
            let miss = (to - m.d * along).length();
            let half = (ball.w * ball.w - miss * miss).max(0.0).sqrt();
            // How many pixels the ball's front stands over the plane, or under it.
            let front = (eye.z + m.d.z * (along - half)) * if eye.z < 0.0 { -1.0 } else { 1.0 };
            let over = if m.on {
                within(front / (m.px * along) + 0.5)
            } else {
                1.0
            };
            most = most.max(over * within((ball.w - miss) / (m.px * along) + 0.5));
        }
        k += 1;
    }
    1.0 - most
}

/// The first counter of a pixel, in particles.
fn unmarked(image: &[u32], size: (i32, i32), x: i32, y: i32) -> f32 {
    let (x, y) = kept(size, x, y);
    image[(y * size.0 + x) as usize] as f32 * (1.0 / UNITS)
}

/// The nearest pixel that has all of its light: a particle lies on up to four pixels, and one that
/// is not on the picture with all of them is not counted, so the outermost have less.
fn kept(size: (i32, i32), x: i32, y: i32) -> (i32, i32) {
    (x.max(1).min(size.0 - 2), y.max(1).min(size.1 - 2))
}

/// The two counters of a pixel, in particles.
fn counters(image: &[u32], size: (i32, i32), x: i32, y: i32) -> Vec2 {
    let (x, y) = kept(size, x, y);
    let at = (y * size.0 + x) as usize;
    let plane = (size.0 * size.1) as usize;
    vec2(image[at] as f32, image[at + plane] as f32) * (1.0 / UNITS)
}

/// The marked ones on a pixel of a small ring, and those of them that have splashed: they are in
/// the upper half of the counter ([`splat_cs`]).
fn marked(image: &[u32], size: (i32, i32), x: i32, y: i32) -> Vec2 {
    let (x, y) = kept(size, x, y);
    let c = image[(y * size.0 + x + size.0 * size.1) as usize];
    let flown = (c >> 16) as f32;
    vec2((c & 0xFFFF) as f32 + flown, flown) * (1.0 / UNITS)
}

// --------------------------------------------------------------- a small ring's counters

/// Count the particles of a small ring into the image, as the kernels of a large one do
/// (`compact::add_light`): each has [`UNITS`].
#[spirv(compute(threads(64), entry_point_name = "open_splat_cs"))]
pub fn splat_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] pos: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] vel: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] discs: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] image: &mut [u32],
) {
    let i = (id.x + id.y * 65_535 * 64) as usize;
    if i >= frame.light.w as usize {
        return;
    }
    let p = pos[i];
    let v = vel[i];
    // Moved on by the part of a step that is only shown.
    let r2 = p.x * p.x + p.y * p.y;
    let omega = (p.x * v.y - p.y * v.x) / r2;
    let (s, c) = (omega * frame.p0.w).sin_cos();
    let (x, y) = (c * p.x - s * p.y, s * p.x + c * p.y);
    let clip = frame.view_proj * vec4(x, y, p.z, 1.0);
    let (wide, high) = (frame.p0.x, frame.p0.y);
    let fx = (clip.x / clip.w * 0.5 + 0.5) * wide - 0.5;
    let fy = (0.5 - clip.y / clip.w * 0.5) * high - 0.5;
    // All false for one that is lost, which is nowhere.
    if !(clip.w > 0.0 && fx >= 0.0 && fx < wide - 1.0 && fy >= 0.0 && fy < high - 1.0) {
        return;
    }
    let eye = frame.eye.truncate();
    let d = vec3(x, y, p.z) - eye;
    let a = d.dot(d);
    let count = frame.outer.w as usize;
    let mut k = 0;
    while k <= count && k < 9 {
        let ball = discs[2 * k];
        let o = eye - ball.truncate();
        let b = o.dot(d);
        let disc = b * b - a * (o.dot(o) - ball.w * ball.w);
        if disc > 0.0 {
            let t = (-b - disc.sqrt()) / a;
            if t > 0.0 && t < 1.0 {
                return;
            }
        }
        k += 1;
    }
    let (ix, iy) = (fx.floor(), fy.floor());
    // Splashed ice is seen by itself and moves smoothly, on four pixels. The rest is on its
    // nearest: the light takes many of them together, and adding is what costs here.
    let fine = if p.w > 1.5 { 4.0 } else { 1.0 };
    let px = ((fx - ix) * fine + 0.5) as u32 * (4.0 / fine) as u32;
    let py = ((fy - iy) * fine + 0.5) as u32 * (4.0 / fine) as u32;
    let row = wide as u32;
    let plane = row * high as u32;
    let at = iy as u32 * row + ix as u32;
    let shine = (p.w + 0.5) as u32;
    let radial = frame.p1.y > 0.5;
    // Those that have splashed are counted by themselves, in the upper half of the counter.
    let flown = !radial && p.w > 1.5;
    let shine = shine * if flown { 1 << 16 } else { 1 };
    let mut add = |at: u32, much: u32| {
        if much > 0 {
            let to = &mut image[at as usize];
            // SAFETY: nothing else in this shader touches the image.
            unsafe {
                atomic_i_add::<u32, { Scope::QueueFamily as u32 }, { Semantics::NONE.bits() }>(
                    to, much,
                );
            }
        }
    };
    let first = if !radial && v.w.max(p.w - 1.0) > 0.5 {
        at + plane
    } else {
        at
    };
    let four = [
        (0, (4 - px) * (4 - py) * shine),
        (1, px * (4 - py) * shine),
        (row, (4 - px) * py * shine),
        (row + 1, px * py * shine),
    ];
    add(first + four[0].0, four[0].1);
    add(first + four[1].0, four[1].1);
    add(first + four[2].0, four[2].1);
    add(first + four[3].0, four[3].1);
    if radial {
        let speed = (v.x * v.x + v.y * v.y).sqrt();
        let t = (p.x * v.x + p.y * v.y) / (r2.sqrt() * speed) * frame.p1.z;
        let q = ((t.max(-1.0).min(1.0) + 1.0) * 16.0 + 0.5) as u32;
        let second = at + plane;
        add(second + four[0].0, four[0].1 * q);
        add(second + four[1].0, four[1].1 * q);
        add(second + four[2].0, four[2].1 * q);
        add(second + four[3].0, four[3].1 * q);
    }
}

// ---------------------------------------------------------------------- smaller copies

/// The marked ice at a place between the pixels of a block of eight by eight.
fn between(block: [f32; 64], x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (a, b) = (x - i, y - j);
    let i = (i as i32).max(0).min(6) as usize;
    let k = (j as i32).max(0).min(6) as usize * 8 + i;
    (block[k] * (1.0 - a) + block[k + 1] * a) * (1.0 - b)
        + (block[k + 8] * (1.0 - a) + block[k + 9] * a) * b
}

/// How rough the marked ice is, an eighth as wide as the picture. A splashed particle counts for
/// ten, so where there are some the counters change from pixel to pixel by more than chance alone
/// makes them. A thin crest does so too, across, but not along itself, and splashed ice does it
/// every way: so only pixels that lie along the way of least change are compared. x: the square of
/// their differences, halved. y: how many marked ones lie there on a pixel. Taken together over
/// some of these places x is 0.20 y for ice that has not splashed (from 0.15 to 0.30 for 19 of
/// 20 places, in three stages) and 1.85 y for ice that has (`research/notes/opening-ring-light.md`).
#[spirv(fragment(entry_point_name = "open_rough_fs"))]
pub fn rough_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] image: &[u32],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    out: &mut Vec4,
) {
    *out = Vec4::ZERO;
    if frame.p1.y > 0.5 {
        return;
    }
    let size = (frame.p0.x as i32, frame.p0.y as i32);
    let (x, y) = (8 * (at.x as i32), 8 * (at.y as i32));
    // Splashed ice lies on two by two pixels, so none slips through these.
    let mut any = 0;
    let mut k = 0;
    while k < 16 {
        any |= second(image, size, x + 2 * (k % 4), y + 2 * (k / 4));
        k += 1;
    }
    if any > 0 {
        *out = if frame.light.w > SMALL && frame.inner.w > 1.5 {
            roughness(image, size, x, y)
        } else {
            // A small ring counts splashed ice by itself, and in others there may be none. This
            // only says that some is marked.
            vec4(0.0, 1.0, 0.0, 0.0)
        };
    }
}

/// The counter of marked ice on a pixel.
fn second(image: &[u32], size: (i32, i32), x: i32, y: i32) -> u32 {
    if x < 0 || y < 0 || x >= size.0 || y >= size.1 {
        return 0;
    }
    image[(y * size.0 + x + size.0 * size.1) as usize]
}

/// [`rough_fs`], for eight by eight pixels from `x`, `y` on.
fn roughness(image: &[u32], size: (i32, i32), x: i32, y: i32) -> Vec4 {
    let mut block = [0.0f32; 64];
    let mut k = 0;
    while k < 64 {
        block[k as usize] = second(image, size, x + k % 8, y + k / 8) as f32 * (1.0 / UNITS);
        k += 1;
    }
    // Which way it changes most, from the slopes of the means over four pixels.
    let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0);
    let mut k = 0;
    while k < 25 {
        let (i, j) = ((k % 5) as f32 + 1.5, (k / 5) as f32 + 1.5);
        let across = between(block, i + 1.0, j) - between(block, i - 1.0, j);
        let down = between(block, i, j + 1.0) - between(block, i, j - 1.0);
        xx += across * across;
        yy += down * down;
        xy += across * down;
        k += 1;
    }
    let turn = 0.5 * (2.0 * xy).atan2(xx - yy + 1e-9) + 0.5 * PI;
    let way = vec2(turn.cos(), turn.sin());
    let (mut sum, mut odd) = (0.0, 0.0);
    let mut row = -2;
    while row <= 2 {
        let mid = vec2(3.5, 3.5) + vec2(-way.y, way.x) * row as f32;
        let (mut last, mut before) = (0.0, 0.0);
        let mut k = 0;
        while k < 6 {
            let to = mid + way * (k as f32 - 2.5);
            let c = between(block, to.x, to.y);
            sum += c;
            if k > 1 {
                odd += (c - before) * (c - before);
            }
            (before, last) = (last, c);
            k += 1;
        }
        row += 1;
    }
    vec4(odd / 40.0, sum / 30.0, 0.0, 0.0)
}

/// How many pixels of the picture a tile is wide.
const TILE: f32 = 64.0;

/// The picture in tiles, for all passes after the smaller copies: only those are drawn in or
/// next to which the copies have anything. Most of the picture is sky, and on built-in graphics
/// sky alone took more time than the ring.
#[spirv(vertex(entry_point_name = "open_tiles_vs"))]
pub fn tiles_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] tile: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(descriptor_set = 0, binding = 4)] clear: &Sampler,
    #[spirv(descriptor_set = 0, binding = 9)] all: &Flat,
    #[spirv(position)] out_pos: &mut Vec4,
) {
    *out_pos = tile_at(vertex, tile, frame, clear, all, 0.0);
}

/// The same tiles, and those that only the light of what flies reaches ([`flies`]). `near`: more
/// than nothing where it does.
#[spirv(vertex(entry_point_name = "open_far_tiles_vs"))]
pub fn far_tiles_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] tile: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(descriptor_set = 0, binding = 4)] clear: &Sampler,
    #[spirv(descriptor_set = 0, binding = 9)] all: &Flat,
    #[spirv(position)] out_pos: &mut Vec4,
    #[spirv(flat)] near: &mut f32,
) {
    // What lies up to 160 pixels away, by the copy whose pixels are 128 wide.
    let size = vec2(frame.p0.x, frame.p0.y);
    let wide = (size.x / TILE).ceil() as u32;
    let from = vec2((tile % wide) as f32, (tile / wide) as f32);
    let mut some = 0.0f32;
    let mut k = 0;
    while k < 9 {
        let by = vec2((k % 3) as f32, (k / 3) as f32) * 2.0 - Vec2::splat(1.5);
        some = some.max(copy(all, clear, size, (from + by) * TILE, 7.0).z);
        k += 1;
    }
    *near = some;
    *out_pos = tile_at(vertex, tile, frame, clear, all, some);
}

/// The tiles of the ring itself where no moon stirs it: those of [`far_tiles_vs`].
#[allow(clippy::too_many_arguments)]
#[spirv(vertex(entry_point_name = "open_ring_tiles_vs"))]
pub fn ring_tiles_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] tile: u32,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] discs: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(descriptor_set = 0, binding = 4)] clear: &Sampler,
    #[spirv(descriptor_set = 0, binding = 9)] all: &Flat,
    #[spirv(position)] out_pos: &mut Vec4,
    #[spirv(flat)] near: &mut f32,
) {
    (*out_pos, *near) = ring_tile::<false>(vertex, tile, discs, frame, clear, all);
}

/// And the others, around a moon, where powder flies before it (`stir.rs`) and the counters may
/// have nothing.
#[allow(clippy::too_many_arguments)]
#[spirv(vertex(entry_point_name = "open_stirred_tiles_vs"))]
pub fn stirred_tiles_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] tile: u32,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] discs: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(descriptor_set = 0, binding = 4)] clear: &Sampler,
    #[spirv(descriptor_set = 0, binding = 9)] all: &Flat,
    #[spirv(position)] out_pos: &mut Vec4,
    #[spirv(flat)] near: &mut f32,
) {
    (*out_pos, *near) = ring_tile::<true>(vertex, tile, discs, frame, clear, all);
}

/// A tile for the shader that stirs, or for the one that does not. Each goes to one of them only.
fn ring_tile<const STIRS: bool>(
    vertex: u32,
    tile: u32,
    discs: &[Vec4],
    frame: &Frame,
    clear: &Sampler,
    all: &Flat,
) -> (Vec4, f32) {
    let size = vec2(frame.p0.x, frame.p0.y);
    let wide = (size.x / TILE).ceil() as u32;
    let mid = (vec2((tile % wide) as f32, (tile / wide) as f32) + Vec2::splat(0.5)) * TILE;
    let mut some = 0.0f32;
    let mut stirs = false;
    let (reach, _) = stir::reach(discs);
    let radial = frame.p1.y > 0.5;
    let mut k = 1;
    while k <= frame.outer.w as usize && k < 9 {
        if discs[stir::FLOWS + k].w > 0.0 && !radial {
            let ball = discs[2 * k];
            let c = frame.view_proj * ball.truncate().extend(1.0);
            let at = vec2(0.5 + 0.5 * c.x / c.w, 0.5 - 0.5 * c.y / c.w) * size;
            let half = 0.5 * size.y * ball.w / (frame.up.w * c.w.abs().max(1e-6));
            if c.w < 2.0 * ball.w || (at - mid).length() < 2.7 * half + 0.75 * TILE {
                some = 1.0;
            }
            // Whatever has a pixel within its reach, and a little more, for a ball off the middle
            // of the picture looks larger.
            if c.w < 2.0 * ball.w || (at - mid).length() < 1.15 * reach * half + 0.75 * TILE {
                stirs = true;
            }
        }
        k += 1;
    }
    // And what holds the edge of a lane.
    let from = vec2((tile % wide) as f32, (tile / wide) as f32);
    let mut k = 0;
    while !stirs && !radial && discs[stir::FLOWS].z > 0.5 && k < 25 {
        let by = vec2((k % 5) as f32, (k / 5) as f32) * 0.5 - Vec2::splat(0.5);
        let c = copy(all, clear, size, (from + by) * TILE, 5.0);
        stirs = c.y > 0.0 && stir::is_lane(discs, c);
        k += 1;
    }
    if stirs != STIRS {
        return (vec4(-1.0, 1.0, 0.0, 1.0), 0.0);
    }
    let mut k = 0;
    while k < 9 {
        let by = vec2((k % 3) as f32, (k / 3) as f32) * 2.0 - Vec2::splat(1.5);
        some = some.max(copy(all, clear, size, (from + by) * TILE, 7.0).z);
        k += 1;
    }
    (tile_at(vertex, tile, frame, clear, all, some), some)
}

fn tile_at(vertex: u32, tile: u32, frame: &Frame, clear: &Sampler, all: &Flat, some: f32) -> Vec4 {
    let size = vec2(frame.p0.x, frame.p0.y);
    let wide = (size.x / TILE).ceil() as u32;
    let from = vec2((tile % wide) as f32, (tile / wide) as f32);
    // Places half a tile apart, on the copy whose pixels are half a tile wide.
    let mut some = some;
    let mut k = 0;
    while k < 25 {
        let by = vec2((k % 5) as f32, (k / 5) as f32) * 0.5 - Vec2::splat(0.5);
        let c = copy(all, clear, size, (from + by) * TILE, 5.0);
        some = some.max(c.x + c.y + c.z);
        k += 1;
    }
    let corner = vec2(
        (vertex == 1 || vertex > 3) as u32 as f32,
        (vertex > 1 && vertex != 4) as u32 as f32,
    );
    let corner = if some > 0.0 { corner } else { Vec2::ZERO };
    let to = (from + corner) * TILE / size;
    vec4(2.0 * to.x - 1.0, 1.0 - 2.0 * to.y, 0.0, 1.0)
}

/// Particles that would lie on a pixel, had nobody touched the ring.
fn there(frame: &Frame, discs: &[Vec4], at: Vec2) -> f32 {
    let mut m = meets(frame, at);
    // A pixel of the copy is two wide.
    m.wide *= 2.0;
    m.px *= 2.0;
    let much = if m.on { inside(frame, &m) } else { 0.0 };
    if much > 0.0 {
        much * m.each * open(frame, discs, &m)
    } else {
        0.0
    }
}

/// The first of the smaller copies, half as wide as the picture. How many particles lie in the
/// ring on one of its pixels; how many would, had nobody touched it; what has splashed off a
/// moon; and all that are marked, or the colours of velocities.
#[spirv(fragment(entry_point_name = "open_first_fs"))]
pub fn first_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] image: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] discs: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(descriptor_set = 0, binding = 3)] rough: &Flat,
    #[spirv(descriptor_set = 0, binding = 4)] clear: &Sampler,
    out: &mut Vec4,
) {
    let size = (frame.p0.x as i32, frame.p0.y as i32);
    let (x, y) = (2 * (at.x as i32), 2 * (at.y as i32));
    let whole = vec2(frame.p0.x, frame.p0.y);
    let near: Vec4 = rough.sample_by_lod(*clear, vec2(2.0 * at.x, 2.0 * at.y) / whole, 0.0);
    // Where none is marked half of the reading is saved.
    let marks = near.y > 0.0 || frame.p1.y > 0.5;
    let mut c = Vec2::ZERO;
    let mut k = 0;
    while k < 4 {
        let (x, y) = (x + k % 2, y + k / 2);
        if marks {
            c += counters(image, size, x, y) * 0.25;
        } else {
            c.x += unmarked(image, size, x, y) * 0.25;
        }
        k += 1;
    }
    let due = there(frame, discs, vec2(2.0 * at.x, 2.0 * at.y)).min(6e4);
    *out = if frame.p1.y > 0.5 {
        vec4(c.x, due, 0.0, c.y)
    } else if c.y > 0.0 && frame.light.w <= SMALL {
        let two = marked(image, size, x, y) + marked(image, size, x + 1, y);
        let all = two + marked(image, size, x, y + 1) + marked(image, size, x + 1, y + 1);
        let of = all * 0.25;
        c.y = of.x;
        vec4(c.x + of.x - of.y, due, of.y, of.x)
    } else if c.y > 0.0 {
        // Which share of the marked ice has splashed.
        let one = |x: f32, y: f32| -> Vec4 {
            let to = vec2(2.0 * at.x + 4.0 * x, 2.0 * at.y + 4.0 * y);
            rough.sample_by_lod(*clear, to / vec2(frame.p0.x, frame.p0.y), 0.0)
        };
        let some = one(-1.0, -0.4) + one(0.4, -1.0) + one(1.0, 0.4) + one(-0.4, 1.0);
        // So few places say little. One that has no more than there is around it is like what is
        // around it, and only what is denser, a thread, has a word of its own: splashed ice that
        // was taken for the ring's would shine as a pale shred, since it counts for ten. So has
        // what is smooth: the ring's ice beside a moon, with spray around it.
        let around = one(-5.0, -2.0) + one(2.0, -5.0) + one(5.0, 2.0) + one(-2.0, 5.0);
        let around = around + one(-8.0, 8.0) + one(8.0, 8.0) + one(8.0, -8.0) + one(-8.0, -8.0);
        let denser = 2.0 * some.y / around.y.max(1e-6);
        let around = around + some;
        let around = around.x / around.y.max(1e-6);
        let rough = some.x / some.y.max(1e-6);
        let alike = step(2.2, 1.3, denser) * step(0.35, 0.65, rough);
        let rough = rough + (around - rough) * alike;
        // Rougher than splashed ice alone can be are only filaments that cross each other, as a
        // moon leaves them after some turns. And none flies where the moons let ice through.
        let may = step(1.0, 2.0, frame.inner.w);
        let part = (rough - 0.20) / 1.65 * (1.0 - step(3.0, 6.0, rough)) * may;
        let least = within((part - 0.15) / 0.65);
        let most = within((part + 0.05) / 0.75);
        // Of what it can be the one that is nearest to an even ring.
        let more = c.x + c.y - due;
        let fits = (more / c.y).max(least).min(most);
        vec4(c.x + c.y * (1.0 - fits), due, c.y * fits, c.y)
    } else {
        vec4(c.x, due, 0.0, 0.0)
    };
}

/// Where the ring goes on to either side of a place: the circle through it, on the image.
/// The place itself, a quarter of a turn on, and the planet's middle, before the division by w.
#[derive(Copy, Clone)]
struct Along {
    here: Vec4,
    on: Vec4,
    middle: Vec4,
    size: Vec2,
    /// Radians that are a pixel long.
    pixel: f32,
    /// How far out it goes with each radian, as a share of the way from the planet: [`lean_fs`].
    lean: f32,
}

impl Along {
    fn new(frame: &Frame, at: Vec2, q: Vec2, m: &Met, lean: f32) -> Self {
        let all = frame.view_proj;
        let mut to = Self {
            here: all.x_axis * q.x + all.y_axis * q.y,
            on: all.y_axis * q.x - all.x_axis * q.y,
            middle: all.w_axis,
            size: vec2(frame.p0.x, frame.p0.y),
            pixel: 0.0,
            lean,
        };
        let small = 4.0 * m.px * m.away / m.r;
        to.pixel = small / (to.spot(small) - at).length().max(0.05);
        to
    }

    /// In pixels of the picture, after a turn by `t` radians, which is not much.
    fn spot(&self, t: f32) -> Vec2 {
        let t = t.max(-1.2).min(1.2);
        let t2 = t * t;
        let c = 1.0 - t2 * (0.5 - t2 * (1.0 / 24.0));
        let s = t * (1.0 - t2 * (1.0 / 6.0 - t2 * (1.0 / 120.0)));
        let out = t * self.lean;
        let out = 1.0 + out * (1.0 + 0.5 * out);
        let p = (self.here * c + self.on * s) * out + self.middle;
        let w = p.w.max(1e-5);
        vec2(
            (p.x / w * 0.5 + 0.5) * self.size.x,
            (0.5 - p.y / w * 0.5) * self.size.y,
        )
    }
}

/// What lies along the ring, in one more copy as fine as the first: the mean over five places
/// that are `pass.x` pixels of the picture apart. Waves, wakes and lanes are drawn out by the ring's own
/// turning, after twenty turns to some two hundred times as long as they are wide. Three such
/// passes one after the other, each with places five times as far apart, are the mean over 5,
/// 25 and 125 pixels of the copy. z: how much of what the five have of their own, against that
/// mean, is no chance ([`block`]).
#[spirv(fragment(entry_point_name = "open_along_fs"))]
pub fn along_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(descriptor_set = 0, binding = 3)] last: &Flat,
    #[spirv(descriptor_set = 0, binding = 4)] clear: &Sampler,
    #[spirv(uniform, descriptor_set = 0, binding = 5)] pass: &Vec4,
    #[spirv(descriptor_set = 0, binding = 6)] wide: &Flat,
    out: &mut Vec4,
) {
    let size = vec2(frame.p0.x, frame.p0.y);
    let at = vec2(2.0 * at.x, 2.0 * at.y);
    let mid: Vec4 = last.sample_by_lod(*clear, at / size, 0.0);
    let m = meets(frame, at);
    // How many pixels it is beyond the edges that the ring started with. Where ice may have gone,
    // an empty place is a place like others.
    let gone = (m.r - frame.light.z).max(frame.light.y - m.r) / m.wide;
    if !m.on || (mid.x + mid.y <= 1e-6 && gone > 40.0) {
        *out = vec4(mid.x, mid.y, 0.0, mid.w);
        return;
    }
    let lean: Vec4 = wide.sample_by_lod(*clear, at / size, 0.0);
    // The ring's edge lies along it, wherever it has gone.
    let along = Along::new(frame, at, m.q, &m, lean.y * step(-6.0, -12.0, gone));
    let by = along.pixel * pass.x;
    // What is beside the picture was not counted. At its edge the five places lie to one side, as
    // far as it takes: by whole steps the picture would have a seam at each.
    let rim = at.x.min(at.y).min(size.x - at.x).min(size.y - at.y);
    let slide = if rim < 2.2 * pass.x + 4.0 {
        over(&along, size, -2.0 * by, by) - over(&along, size, 2.0 * by, by)
    } else {
        0.0
    };
    let one = |k: f32| -> Vec4 {
        let k = k + slide;
        let to = along.spot(k * by) / size;
        if to.x > 0.0 && to.y > 0.0 && to.x < 1.0 && to.y < 1.0 {
            // Nor does what lies beyond the ring's edge say anything of what lies before it.
            let c = last.sample_by_lod(*clear, to, 0.0);
            if (c.y > 0.5 * m.each) == (mid.y > 0.5 * m.each) {
                c
            } else {
                mid
            }
        } else {
            mid
        }
    };
    let (a, b, c, d) = (one(-2.0), one(-1.0), one(1.0), one(2.0));
    let e = if slide == 0.0 { mid } else { one(0.0) };
    let sum = (e + a + b + c + d) * 0.2;
    // Each of them against that mean, in units of what chance makes.
    // Where none are expected they are expected to be as many as beside.
    let least = FAINT * m.each;
    let share = sum.x / (sum.y + least);
    let off = |c: Vec4| {
        let due = if gone > -3.0 {
            sum.x
        } else {
            (c.y + least) * share
        };
        let x = c.x - due;
        x * x / (due.max(sum.x * 0.2) + 1e-6)
    };
    let odd = (off(e) + off(a) + off(b) + off(c) + off(d)) * pass.y;
    // Few on a place are more often many by chance than their square says.
    let most = pass.z * (1.0 + 1.0 / (1.0 + 0.1 * sum.y * pass.y));
    *out = vec4(sum.x, sum.y, block(odd, most), sum.w);
}

/// How much of a difference is believed when several places in a row are asked together: `odd` is
/// the sum of their squares in units of chance, `most` what chance hardly ever gets over (James and
/// Stein's rule for a block of numbers; Cai 1999). Each by itself was asked before. Then a thread
/// that is not much stronger than chance is there at one place and gone at the next, in dashes. A
/// row of them changes slowly on the way along it, and so does what is shown.
fn block(odd: f32, most: f32) -> f32 {
    (1.0 - most / odd.max(1e-6)).max(0.0)
}

/// The next of the smaller copies. Of a small and very dense cloud of splashed ones no more is
/// counted than a wide mean needs ([`flies`]): it would else be large up to the very end of its
/// weights, and end there in a box. What is more is known from the finer copies.
#[spirv(fragment(entry_point_name = "open_next_fs"))]
pub fn next_fs(
    uv: Vec2,
    #[spirv(descriptor_set = 0, binding = 0)] last: &Flat,
    #[spirv(descriptor_set = 0, binding = 1)] smp: &Sampler,
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    out: &mut Vec4,
) {
    let size: UVec2 = last.query_size_lod(0);
    let by = vec2(1.0 / size.x as f32, 1.0 / size.y as f32);
    let one = |x: f32, y: f32| -> Vec4 { last.sample_by_lod(*smp, uv + vec2(x, y) * by, 0.0) };
    let a = 0.75;
    let mut c = (one(-a, -a) + one(a, -a) + one(-a, a) + one(a, a)) * 0.25;
    // How many pixels of the picture one of this copy is wide. The finest mean has all of it.
    let wide = 2.0 * frame.p0.x / size.x as f32;
    if wide > 6.0 && c.z > 0.0 {
        // A wide cloud goes on to both sides, one way at least.
        let across = one(-3.5, 0.0).z.min(one(3.5, 0.0).z);
        let along = one(0.0, -3.5).z.min(one(0.0, 3.5).z);
        let full = FULL * SHINE / (1.09 * 4.0) / (wide * wide);
        c.z = c.z.min(full.max(2.0 * across.max(along)));
    }
    *out = c;
}

/// How many splashed ones a mean is made of at most, if they do not go on around it.
const FULL: f32 = 64.0;

fn copy(copies: &Flat, smp: &Sampler, size: Vec2, at: Vec2, level: f32) -> Vec4 {
    copies.sample_by_lod(*smp, at / size, (level - 1.0).max(0.0))
}

/// The same rounder, for what is alone on the dark.
fn round(copies: &Flat, smp: &Sampler, size: Vec2, at: Vec2, level: f32) -> Vec4 {
    let by = 0.45 * level.exp2();
    let one = |x: f32, y: f32| copy(copies, smp, size, at + vec2(x, y) * by, level);
    (one(-1.0, -0.4) + one(0.4, -1.0) + one(1.0, 0.4) + one(-0.4, 1.0)) * 0.25
}

// --------------------------------------------------------------------------- how many

/// What is known of the ring around a pixel: its share of the even ring, and what lies there
/// besides, in particles on a pixel.
#[derive(Copy, Clone)]
struct Known {
    share: f32,
    more: f32,
}

/// The ring's share, and what lies there besides. Where the untouched ring has nothing there is no
/// share to learn, and it stays at what it `was`.
fn split(seen: f32, due: f32, was: f32) -> (f32, f32) {
    if due <= 1e-6 {
        (was, seen)
    } else if seen <= due {
        (seen / due, 0.0)
    } else {
        (1.0, seen - due)
    }
}

/// What `seen` particles on a pixel say, where `due` were to be expected, if they are counted
/// over `many` pixels. Taken as far as chance does not explain it. `least`: what may lie there
/// unnoticed, or a single stray one would be a find.
fn learn(now: Known, seen: f32, due: f32, many: f32, least: f32, sure: Vec2) -> Known {
    let thought = (now.share * due + now.more).max(least);
    let off = beyond_chance(seen * many, thought * many);
    take(now, seen, due, step(sure.x, sure.y, off))
}

/// So much of what is seen is taken over.
fn take(now: Known, seen: f32, due: f32, s: f32) -> Known {
    let (share, more) = split(seen, due, now.share);
    Known {
        share: now.share + (share - now.share) * s,
        more: now.more + (more - now.more) * s,
    }
}

/// How many steps `by` a place `t` on along the ring is beyond the picture's edge, up to four.
fn over(along: &Along, size: Vec2, t: f32, by: f32) -> f32 {
    let to = along.spot(t);
    let step = (to - along.spot(0.5 * t)).abs() * (2.0 * by / t.abs());
    let x = (1.0 - to.x).max(to.x - size.x + 1.0) / step.x.max(1e-3);
    let y = (1.0 - to.y).max(to.y - size.y + 1.0) / step.y.max(1e-3);
    x.max(y).max(0.0).min(4.0)
}

fn on_picture(at: Vec2) -> bool {
    at.x > 0.0 && at.y > 0.0 && at.x < 1.0 && at.y < 1.0
}

/// How far one of the longest means is from what is known, squared, in units of chance. Where it
/// is more, chance is taken to be `bar` times as large.
fn odd_one(now: Known, of: Vec2, least: f32, bar: f32) -> f32 {
    let thought = (now.share * of.y + now.more).max(least);
    let x = beyond_chance(of.x * 500.0, thought * 500.0);
    let much = if of.x > thought { bar } else { 1.0 };
    x * x / (much * much)
}

/// So much is taken over of what a mean has of its own against a longer one, `than`.
fn finer(now: Known, of: Vec2, than: Vec2, s: f32) -> Known {
    let (share, more) = split(of.x, of.y, now.share);
    let (share0, more0) = split(than.x, than.y, now.share);
    Known {
        share: (now.share + (share - share0) * s).max(0.0),
        more: (now.more + (more - more0) * s).max(0.0),
    }
}

/// The same from a coarse copy, which reaches over the ring's edge: it says how thick the ring
/// is, never that something lies beside it.
fn learn_wide(now: Known, c: Vec4, each: f32, many: f32, sure: Vec2) -> Known {
    let due = c.y;
    let thought = now.share * due;
    let off = beyond_chance(c.x * many, thought * many);
    let s = step(sure.x, sure.y, off) * step(0.15, 0.4, due / each);
    Known {
        share: now.share + (c.x / due.max(1e-6) - now.share) * s,
        more: 0.0,
    }
}

/// How much of a long mean is taken: what is left of it when the part that chance has is taken
/// off (James and Stein's rule). Nothing up to 1.4 standard deviations, half of it at 2. The
/// shorter the mean, the more of them there are, and the surer it has to be.
fn long(off: f32) -> f32 {
    (1.0 - 2.0 / (off * off).max(1e-6)).max(0.0)
}

/// Which way the ring changes most, a quarter as wide as the picture: squares of the slopes of
/// its share, to be taken together over some pixels. Chance has no way of its own, so all that
/// it adds is the same for each. x, y: along twice the angle. w: how much it counts for.
#[spirv(fragment(entry_point_name = "open_slope_fs"))]
pub fn slope_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(descriptor_set = 0, binding = 3)] copies: &Flat,
    #[spirv(descriptor_set = 0, binding = 4)] clear: &Sampler,
    out: &mut Vec4,
) {
    let size = vec2(frame.p0.x, frame.p0.y);
    let at = vec2(4.0 * at.x, 4.0 * at.y);
    let a = copy(copies, clear, size, at + vec2(4.0, 0.0), 2.0);
    let b = copy(copies, clear, size, at - vec2(4.0, 0.0), 2.0);
    let c = copy(copies, clear, size, at + vec2(0.0, 4.0), 2.0);
    let d = copy(copies, clear, size, at - vec2(0.0, 4.0), 2.0);
    let least = a.y.min(b.y).min(c.y.min(d.y));
    let most = a.y.max(b.y).max(c.y.max(d.y));
    if least < 0.7 * most || most <= 1e-6 {
        // Over an edge of the ring, or of what stands before it.
        *out = Vec4::ZERO;
        return;
    }
    let x = a.x / a.y - b.x / b.y;
    let y = c.x / c.y - d.x / d.y;
    *out = vec4(x * x - y * y, 2.0 * x * y, x * x + y * y, 1.0) * least;
    out.w = 1.0;
}

/// An eighth as wide as the picture: x, the ring's share by the coarse copies. y, the way its
/// waves, wakes and lanes lie: how far out they go with each radian along the ring, as a share
/// of the way from the planet. A wake's crest leans by 1 / (3 pi n) after n turns against the
/// moon; what has been wound up for long lies along the ring, and so does what nobody can tell.
#[spirv(fragment(entry_point_name = "open_lean_fs"))]
pub fn lean_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(descriptor_set = 0, binding = 3)] copies: &Flat,
    #[spirv(descriptor_set = 0, binding = 4)] clear: &Sampler,
    #[spirv(descriptor_set = 0, binding = 5)] slopes: &Flat,
    out: &mut Vec4,
) {
    let size = vec2(frame.p0.x, frame.p0.y);
    let at = vec2(8.0 * at.x, 8.0 * at.y);
    let m = meets(frame, at);
    *out = vec4(1.0, 0.0, 0.0, 0.0);
    if !m.on || m.r > frame.light.z + 16.0 * m.wide || m.r < frame.light.y - 16.0 * m.wide {
        return;
    }
    let mut now = Known {
        share: 1.0,
        more: 0.0,
    };
    let sure = SURE;
    let mut level = LEVELS;
    while level >= 3 {
        let l = level as f32;
        let mid = round(copies, clear, size, at, l);
        now = learn_wide(now, mid, m.each, 1.6 * (2.0 * l).exp2(), sure);
        level -= 1;
    }
    // Along the ring and outwards, in pixels.
    let along = Along::new(frame, at, m.q, &m, 0.0);
    let small = along.pixel;
    let on = (along.spot(small) - along.spot(-small)) * 0.5;
    let up = Along::new(frame, at, m.q * (1.0 + small), &m, 0.0);
    let up = up.spot(0.0) - along.spot(0.0);
    // Over 32 by 32 pixels, and the middle 16 by 16 of them count five times.
    let mut all = Vec4::ZERO;
    let mut k = 0;
    while k < 16 {
        let (x, y) = ((k % 4) as f32 - 1.5, (k / 4) as f32 - 1.5);
        let much = if x.abs() < 1.0 && y.abs() < 1.0 {
            0.3125
        } else {
            0.0625
        };
        let c: Vec4 = slopes.sample_by_lod(*clear, (at + vec2(x, y) * 8.0) / size, 0.0);
        all += c * much;
        k += 1;
    }
    // Without a sign of its own it lies along the ring. Chance alone gives a square of a
    // quarter; this is what of that may be left over many places.
    let one = on.length().max(1e-6);
    let across = vec2(-on.y, on.x) * (1.0 / one);
    // Of few particles chance has more to say on the way things lie, and paths that bend with it
    // would draw curls.
    let sure = if frame.light.w <= SMALL {
        12.0 * LEAN
    } else {
        LEAN
    };
    let prior = 0.25 * sure * all.w;
    let x = all.x + prior * (across.x * across.x - across.y * across.y);
    let y = all.y + prior * 2.0 * across.x * across.y;
    let angle = 0.5 * y.atan2(x) + 0.5 * PI;
    let way = vec2(angle.cos(), angle.sin());
    let of = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
    let by = of(up, way);
    let lean = -of(on, way) / if by.abs() < 1e-4 { 1e-4 } else { by };
    // How much more its share changes from place to place than chance has it change.
    let stirred = step(STIRRED.0, STIRRED.1, all.z / all.w.max(1e-3));
    *out = vec4(now.share, lean.max(-0.6).min(0.6), stirred, 0.0);
}

/// The ring, half as wide as the picture, from the coarse to the fine: its share and what lies
/// there besides, and the colour of its velocities. The means along it are in `short` to
/// `longest`. `veil`: what flies there ([`flies`]), which is so soft that each of the four
/// pixels would have the same.
#[allow(clippy::too_many_arguments)]
#[spirv(fragment(entry_point_name = "open_known_fs"))]
pub fn known_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(descriptor_set = 0, binding = 3)] copies: &Flat,
    #[spirv(descriptor_set = 0, binding = 4)] clear: &Sampler,
    #[spirv(descriptor_set = 0, binding = 5)] short: &Flat,
    #[spirv(descriptor_set = 0, binding = 6)] longer: &Flat,
    #[spirv(descriptor_set = 0, binding = 7)] longest: &Flat,
    #[spirv(descriptor_set = 0, binding = 8)] wide: &Flat,
    #[spirv(flat)] flying: f32,
    out: &mut Vec4,
    veil: &mut f32,
) {
    let size = vec2(frame.p0.x, frame.p0.y);
    let at = vec2(2.0 * at.x, 2.0 * at.y);
    *veil = 0.0;
    let near = copy(copies, clear, size, at, 5.0);
    if flying > 0.0 {
        let empty = near.z <= 0.0 && copy(copies, clear, size, at, 7.0).z <= 0.0;
        *veil = flies(copies, clear, size, at, empty);
    }
    let m = meets(frame, at);
    *out = vec4(1.0, 0.0, 16.0, 0.0);
    if !m.on {
        return;
    }
    if near.x + near.y <= 1e-6 {
        return;
    }
    let sure = SURE;
    let first: Vec4 = wide.sample_by_lod(*clear, at / size, 0.0);
    let mut now = Known {
        share: first.x,
        more: 0.0,
    };
    // Ice may have gone beyond the edges that the ring started with. Just beside them a cell of the
    // copies has some of the ring in it, and only what is clearly more than that counts:
    // the fewer particles a pixel has, the more.
    let least = FAINT * m.each;
    let (from, to) = (frame.light.y, frame.light.z);
    let gone = (m.r - to).max(from - m.r) / m.wide;
    let far = step(4.0, 6.0, gone);
    let ring = first.x.min(1.0);
    let some = 0.08 + 0.12 / (1.0 + 2.0 * m.each);
    let there = |c: Vec4| -> Vec2 {
        if gone > -0.5 {
            vec2(
                c.x * step(some, some + 0.18, (c.x - ring * c.y) / m.each).max(far),
                0.0,
            )
        } else {
            vec2(c.x, c.y)
        }
    };
    // The colours of velocities, from as long a stretch as is all alike.
    let near = copy(copies, clear, size, at, 2.0);
    let mut hue = near.w / near.x.max(1e-4);
    // Whether anything is there that an even ring has not.
    let mut found = 0.0f32;
    let coarse = step(0.03, 0.12, (first.x - 1.0).abs()).max(first.z);
    if gone > -1.2 && gone < 3.0 {
        // At the edge and just beyond it the ring is as thick as a little way in, or a line of
        // the untouched ring would be left beyond a lane.
        let q = m.q * (m.r.min(to - 0.9 * m.wide).max(from + 0.9 * m.wide) / m.r);
        let p = frame.view_proj * vec4(q.x, q.y, 0.0, 1.0);
        let p = vec2(p.x / p.w * 0.5 + 0.5, 0.5 - p.y / p.w * 0.5);
        let c: Vec4 = longer.sample_by_lod(*clear, p, 0.0);
        if c.y > 0.1 * m.each {
            let off = beyond_chance(c.x * 100.0, now.share * c.y * 100.0);
            now.share += (c.x / c.y - now.share).min(0.0) * long(off / 1.5);
        }
    }
    // On the ring's own edge a stray one has to be surer than that, or it is set with beads.
    let bead = 4.0 * step(-3.0, -1.5, gone) * (1.0 - far);
    let bar = 1.0 + 0.35 * bead;
    // The longest mean against the coarse copies, asked together with the two next to it.
    let last: Vec4 = longest.sample_by_lod(*clear, at / size, 0.0);
    let along = Along::new(frame, at, m.q, &m, first.y * step(-6.0, -12.0, gone));
    let far = 250.0 * along.pixel;
    let (a, b) = (along.spot(-far) / size, along.spot(far) / size);
    let mut before = last;
    if on_picture(a) {
        before = longest.sample_by_lod(*clear, a, 0.0);
    }
    let mut after = last;
    if on_picture(b) {
        after = longest.sample_by_lod(*clear, b, 0.0);
    }
    let few = frame.light.w <= SMALL;
    let own = odd_one(now, there(last), least, bar);
    let a = odd_one(now, there(before), least, bar);
    let b = odd_one(now, there(after), least, bar);
    let s = block(own + a + b, 3.0 * (BLOCK - 0.5 * BLOCK * coarse));
    let of = there(last);
    now = take(now, of.x, of.y, s);
    found = found.max(s);
    hue += last.w / last.x.max(1e-4) - hue;
    // And what the shorter ones have of their own against it.
    let c25: Vec4 = longer.sample_by_lod(*clear, at / size, 0.0);
    let c5: Vec4 = short.sample_by_lod(*clear, at / size, 0.0);
    let of25 = there(c25);
    now = finer(now, of25, of, last.z);
    now = finer(now, there(c5), of25, c25.z);
    found = found.max(last.z).max(c25.z);
    hue += (c25.w / c25.x.max(1e-4) - hue) * last.z;
    hue += (c5.w / c5.x.max(1e-4) - hue) * c25.z;
    // What is round and small, asked place by place. Of few particles hardly any such place can be
    // told from chance, and its rim would be a curl on every thread.
    let mid = there(round(copies, clear, size, at, 2.0));
    now = learn(
        now,
        mid.x,
        mid.y,
        1.6 * 16.0,
        least,
        sure * if few { 2.0 } else { 1.0 } + Vec2::splat(1.0 + bead),
    );
    let mid = there(copy(copies, clear, size, at, 1.0));
    // Of so many places with so few on each, some have several times as many by chance.
    let more = if few { 6.0 } else { 2.0 };
    now = learn(
        now,
        mid.x,
        mid.y,
        5.0,
        least,
        sure + Vec2::splat(more + bead),
    );
    let found = found
        .max(10.0 * (now.share - 1.0).abs())
        .max(10.0 * now.more / m.each);
    *out = vec4(now.share, now.more, hue, within(found));
}

// ------------------------------------------------------------------------------ light

/// How the side in the Sun is exposed, as in `saturn_ring.rs`.
const FILM: (f32, f32, f32) = (1.9, 0.028, 3.2);
/// By how much the last of these is less with each doubling of the particles beyond a million.
const FEWER: f32 = 0.12;
/// Fine dust between the pieces, as a share of the ice.
const DUST: f32 = 0.06;
/// Light in the planet's shadow, and longer exposure: as at Saturn (`HINT` and `exposure` there).
const HINT: f32 = 0.0005;
/// How much longer this ring is exposed than Saturn's, chosen by eye: it is a tenth as thick as
/// the A ring, and the Sun stands low.
const LIFT: f32 = 4.0;
/// The untouched ring never gets brighter than this, before the exposure of the picture: from low
/// above the lit side it is darker than the clouds beside it (Cassini, PIA10493, from 3 degrees).
const MOST: f32 = 0.36;
/// How much a splashed particle hides, against one of the ring: a veil as thin as at Saturn
/// (`SPRAY` there), where a particle stands for some twelve times as much ice.
const SPRAY: f32 = 0.15;
const GOLD: Vec3 = vec3(1.0, 0.84, 0.60);
/// How much of broken ice is fine dust: less than at Saturn, since what is taken for spray is
/// not always any (`first_fs`), and against the Sun that would shine out of the ring.
const FINE: f32 = 0.25;
/// How thick powder is at a moon's belt where the ring runs into it, over one radius (`stir.rs`).
/// By eye.
const POWDER: f32 = 1.1;
/// Beyond this angle between Sun and eye broken ice gets no darker, by eye.
const SIDE: f32 = 70.0;
/// How much light broken ice throws back, by eye.
const SPLINTERS: f32 = 0.83;

/// As a camera there would take it: longer on the way round to the night side.
pub(crate) fn longer(frame: &Frame) -> f32 {
    let eye = frame.eye.truncate();
    let cos = eye.dot(frame.sun.truncate()) / eye.length().max(1e-6);
    let angle = cos.max(-1.0).min(1.0).acos() * (180.0 / PI);
    1.0 + 3.5 * step(95.0, 155.0, angle)
}

/// Light of the planet's day side at `q`, against that of the Sun: a white ball's, half as
/// bright as white (`saturn_shine`). It comes in flat.
fn planet_shine(frame: &Frame, q: Vec2) -> f32 {
    let r = (q.length() / frame.eye.w).max(1.0);
    let sun = frame.sun.truncate();
    let cos = (q.x * sun.x + q.y * sun.y) / q.length().max(1e-6);
    let turn = cos.max(-1.0).min(1.0).acos();
    let lit = (turn.sin() + (PI - turn) * turn.cos()) / PI;
    0.10 * 0.33 * lit.max(0.0) / (r * r)
}

/// How the ice looks at a place, against the mean of the ring: its colour, and how bright it is.
/// As in Saturn's B and A rings, where that was measured apart from how much ice there is
/// (`open_look.rs`). `stirred`: a moon has been there, and ice of different places lies mixed.
fn look(frame: &Frame, looks: &Flat, clear: &Sampler, m: &Met, stirred: f32) -> (Vec3, f32) {
    let at = vec2((m.r - LOOKS.0) / (LOOKS.1 - LOOKS.0), 0.5);
    let lod = (m.wide * (2048.0 / (LOOKS.1 - LOOKS.0))).max(1.0).log2();
    let own: Vec4 = looks.sample_by_lod(*clear, at, lod);
    let mut c = own;
    if stirred > 0.0 {
        let wide: Vec4 = looks.sample_by_lod(*clear, at, lod.max(6.0));
        c += (wide - own) * (0.8 * stirred);
    }
    let bright = 1.0 + STAIN * (c.w - 1.0);
    if frame.inner.w % 2.0 > 0.5 {
        (c.truncate(), bright)
    } else {
        (ring_color(frame, m.r), bright)
    }
}

/// How much of that is shown. All of it would be louder than what a moon does to the ring, and
/// the darkest of it would be taken for a gap.
const STAIN: f32 = 0.65;
/// From where to where that is known.
const LOOKS: (f32, f32) = (0.46, 0.90);

/// The mean of what has splashed around a pixel, from 2^`level` pixels to each side, with a cubic
/// B-spline for a weight. It ends flat and shows nothing of the copy's grid. With linear weights
/// thick spray ended in boxes, since a little of very much is still much. Four samples, each
/// between two pixels of the copy ([`round`] has as many).
fn soft(copies: &Flat, clear: &Sampler, size: Vec2, at: Vec2, level: i32) -> f32 {
    let lod = level - 2;
    let less = (lod + 1) as u32;
    let wide = vec2(
        ((size.x as u32 + 1) >> less).max(1) as f32,
        ((size.y as u32 + 1) >> less).max(1) as f32,
    );
    let to = at / size * wide - Vec2::splat(0.5);
    let from = to.floor();
    let f = to - from;
    let (f2, f3) = (f * f, f * f * f);
    let first = Vec2::ONE - f;
    let first = first * first * first * (1.0 / 6.0);
    let second = Vec2::splat(4.0 / 6.0) - f2 + f3 * 0.5;
    let last = f3 * (1.0 / 6.0);
    let left = first + second;
    let right = Vec2::ONE - left;
    let a = (from - Vec2::splat(0.5) + second / left) / wide;
    let b = (from + Vec2::splat(1.5) + last / right) / wide;
    let one = |x: f32, y: f32| -> f32 {
        let c: Vec4 = copies.sample_by_lod(*clear, vec2(x, y), lod as f32);
        c.z
    };
    (one(a.x, a.y) * left.x + one(b.x, a.y) * right.x) * left.y
        + (one(a.x, b.y) * left.x + one(b.x, b.y) * right.x) * right.y
}

/// Splashed ice around a pixel, in particles on it. Each stands for a cloud of pieces, so their
/// light lies softly over many pixels, and only what chance does not explain is finer than that.
/// `empty`: there are none in the finer means.
///
/// Where a finer mean has fewer, no more is left than it still allows. Taking it or leaving it
/// would put a dark rim around every cloud: near by, the wide mean is large and is not believed,
/// and farther out it is small and is.
fn flies(copies: &Flat, clear: &Sampler, size: Vec2, at: Vec2, empty: bool) -> f32 {
    let mut some = soft(copies, clear, size, at, 7);
    if some <= 0.0 {
        return 0.0;
    }
    // On fewer pixels there are never enough of them to say more.
    let mut level = 6i32;
    while level >= 3 {
        let l = level as f32;
        let many = (1.09 / SHINE) * (2.0 * l).exp2();
        // Nor where not even one is to be expected.
        if some * many < 0.7 {
            break;
        }
        let here = if empty {
            0.0
        } else {
            soft(copies, clear, size, at, level)
        };
        if here < some {
            // Three times what chance does, and four times in the finer ones: there are so many of
            // them that some would be dark specks.
            // The root is flat at the start: a card samples in steps, and a mean that begins would
            // be seen.
            let k = if level >= 5 { 1.5 } else { 2.0 };
            let most = (here * many + 1.0).sqrt() - 1.0 + k;
            some = some.min(most * most / many);
        } else {
            let off = beyond_chance(here * many, some * many);
            some += (here - some) * step(2.0, 5.0, off);
        }
        level = if here > 0.0 { level - 1 } else { 0 };
    }
    some
}

/// How many particles of the ring a splashed one counts for.
const SHINE: f32 = 10.0;

/// How far along the line of sight the first ball is, or a long way.
fn first_ball(frame: &Frame, discs: &[Vec4], d: Vec3) -> f32 {
    let eye = frame.eye.truncate();
    let mut first = 1e6f32;
    let mut k = 0;
    while k <= frame.outer.w as usize && k < 9 {
        let ball = discs[2 * k];
        let to = ball.truncate() - eye;
        let along = to.dot(d);
        let miss = to - d * along;
        let deep = ball.w * ball.w - miss.dot(miss);
        if along > 0.0 && deep > 0.0 {
            first = first.min(along - deep.sqrt());
        }
        k += 1;
    }
    first
}

/// A number from 0 to 1 for each pixel, even over any few of them that lie together (Jimenez
/// 2014).
fn dither(at: Vec2) -> f32 {
    let x = 0.067_110_56 * at.x.floor() + 0.005_837_15 * at.y.floor();
    let x = 52.982_918 * (x - x.floor());
    x - x.floor()
}

/// How much wider the edge of a moon's shadow gets with each length it falls. By eye: the Sun alone
/// would make it 0.005, which is sharp from here, and a layer of ice has no sharp shadow.
const WIDENS: f32 = 0.075;
/// How much of the Sun's light there still is in it: from the planet, and thrown on by the ice around.
/// By eye, and more than the planet alone gives (`planet_shine`).
const SEEPS: f32 = 0.045;

/// How many places are looked at for how much of the ring is left around one.
const TAKES: usize = 14;

/// Where a place in the ring's plane is on the image.
fn on_image(frame: &Frame, q: Vec2, size: Vec2) -> Vec2 {
    let c = frame.view_proj * vec4(q.x, q.y, 0.0, 1.0);
    let w = c.w.max(1e-4);
    vec2(0.5 + 0.5 * c.x / w, 0.5 - 0.5 * c.y / w) * size
}

/// How much of the ring is still there around a moon, by the copy as wide as it is, and whether
/// it stands in the ring at all.
fn around(frame: &Frame, copies: &Flat, clear: &Sampler, size: Vec2, ball: Vec4) -> f32 {
    let r = vec2(ball.x, ball.y).length();
    let (from, to) = (frame.light.y, frame.light.z);
    let soft = 0.8 * ball.w;
    let within = step(from - soft, from + soft, r) * (1.0 - step(to - soft, to + soft, r));
    let c = frame.view_proj * ball.truncate().extend(1.0);
    if within <= 0.0 || c.w <= 1e-4 {
        return within;
    }
    let at = vec2(0.5 + 0.5 * c.x / c.w, 0.5 - 0.5 * c.y / c.w) * size;
    let half = 0.5 * size.y * ball.w / (frame.up.w * c.w);
    let c = copy(
        copies,
        clear,
        size,
        at,
        (2.0 * half).max(2.0).log2().min(7.0),
    );
    within * stir::share(c)
}

/// The ring where no moon stirs it.
#[spirv(fragment(entry_point_name = "open_ring_fs"))]
pub fn ring_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] image: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] discs: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(descriptor_set = 0, binding = 3)] copies: &Flat,
    #[spirv(descriptor_set = 0, binding = 4)] clear: &Sampler,
    #[spirv(descriptor_set = 0, binding = 5)] known: &Flat,
    #[spirv(descriptor_set = 0, binding = 6)] veils: &Flat,
    #[spirv(descriptor_set = 0, binding = 7)] looks: &Flat,
    out: &mut Vec4,
) {
    ring::<false>(
        at,
        image,
        discs,
        frame,
        (copies, known, veils, looks),
        clear,
        out,
    );
}

/// The ring around a moon.
#[spirv(fragment(entry_point_name = "open_stirred_ring_fs"))]
pub fn stirred_ring_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] image: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] discs: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(descriptor_set = 0, binding = 3)] copies: &Flat,
    #[spirv(descriptor_set = 0, binding = 4)] clear: &Sampler,
    #[spirv(descriptor_set = 0, binding = 5)] known: &Flat,
    #[spirv(descriptor_set = 0, binding = 6)] veils: &Flat,
    #[spirv(descriptor_set = 0, binding = 7)] looks: &Flat,
    out: &mut Vec4,
) {
    ring::<true>(
        at,
        image,
        discs,
        frame,
        (copies, known, veils, looks),
        clear,
        out,
    );
}

/// Two shaders, for what moons do to the ring makes it a third dearer on built-in graphics for
/// every pixel, even where it does nothing: the shader is so much larger. Where the two meet they
/// say the same, since at its reach a moon does nothing any more.
#[inline(always)]
fn ring<const STIRS: bool>(
    at: Vec4,
    image: &[u32],
    discs: &[Vec4],
    frame: &Frame,
    (copies, known, veils, looks): (&Flat, &Flat, &Flat, &Flat),
    clear: &Sampler,
    out: &mut Vec4,
) {
    let size = vec2(frame.p0.x, frame.p0.y);
    let whole = (size.x as i32, size.y as i32);
    let at = vec2(at.x, at.y);
    let near = copy(copies, clear, size, at, 5.0);
    let m = meets(frame, at);
    let edge = if m.on { inside(frame, &m) } else { 0.0 };
    let mut veil: Vec4 = veils.sample_by_lod(*clear, at / size, 0.0);
    let radial = frame.p1.y > 0.5;
    let sun = frame.sun.truncate();
    let eye = frame.eye.truncate();
    // What moons do to the ring right around them.
    let mut stirred = Stirred::CALM;
    let mut dust = Vec2::ZERO;
    let moons = if STIRS && !radial {
        frame.outer.w as usize
    } else {
        0
    };
    let (reach, cloud) = stir::reach(discs);
    // How the ice lies in strands: for what a pixel covers of the ring, along it and outwards.
    let mut n = Vec2::ZERO;
    if STIRS && !radial && m.on && edge > 0.0 && stir::has_strands(discs, moons, m.q) {
        let round = vec2(-m.q.y, m.q.x) * (1.0 / m.r);
        let sight = vec2(m.d.x, m.d.y);
        let sight = sight * (1.0 / sight.length().max(1e-4));
        let short = m.px * m.away;
        let (s, c) = (sight.dot(round).abs(), (sight.x * round.y - sight.y * round.x).abs());
        let long = short / m.mu;
        n = stir::strands(discs, m.q, long * s + short * c, long * c + short * s);
    }
    let mut k = 1;
    while k <= moons && k < 9 {
        let ball = discs[2 * k];
        let to = ball.truncate() - eye;
        let along = to.dot(m.d);
        let miss = (to - m.d * along).length();
        if discs[stir::FLOWS + k].w > 0.0 && along > 0.0 && miss < reach * ball.w {
            let moon = Moon::new(discs, k);
            let pixel = m.px * along;
            if m.on {
                stirred = stirred.by(&moon, m.q, m.wide.max(pixel), n);
            }
            if miss < cloud * ball.w {
                let end = first_ball(frame, discs, m.d);
                let grain = 0.5 + 0.15 * (dither(at) - 0.5);
                let one = stir::powder(&moon, (eye, m.d), end, sun, pixel, grain);
                let much = around(frame, copies, clear, size, ball);
                let day = past_ball(ball.truncate(), Vec3::ZERO, frame.eye.w, sun, 0.3 * ball.w);
                dust += vec2(one.x, one.y * day) * much;
            }
        }
        k += 1;
    }
    // How much of the ring is left at the edge of a lane, taken together over how far it thins
    // out, and how much ice lies where there is some.
    let (mut left, mut full) = (1.0f32, 1.0f32);
    if STIRS && !radial && m.on && near.y > 0.0 && stir::is_lane(discs, near) {
        let (mut sum, mut heavy) = (0.0f32, 0.0f32);
        let away = |by: Vec2| on_image(frame, m.q + by, size);
        let (one, two) = (away(vec2(stir::THINS, 0.0)) - at, away(vec2(0.0, stir::THINS)) - at);
        // Turned for each pixel, or the steps of so few would be seen.
        let turn = 2.0 * PI * dither(at);
        // As fine as they lie apart.
        let level = (0.6 * (one.length() * two.length()).sqrt()).max(2.0).log2().min(5.0);
        let mut k = 0;
        while k < TAKES {
            let part = (k as f32 + 0.5) / TAKES as f32;
            let a = turn + 2.399_963 * k as f32;
            let by = (one * a.cos() + two * a.sin()) * part.sqrt();
            let s = stir::share(copy(copies, clear, size, at + by, level));
            sum += s;
            heavy += s * s;
            k += 1;
        }
        full = heavy / sum.max(1e-3);
        left = within(sum / TAKES as f32 * 1.12);
        // Splashed ice in it flies in clumps and not as one round cloud.
        let clumps = (0.9 * n.x + 0.8 * n.y).exp();
        veil.x *= 1.0 + (0.75 * clumps - 1.0) * (1.0 - left);
        left = stir::frayed(left, n.x);
    }
    let flying = veil.x > 1e-4;
    if !flying && near.x + near.y <= 1e-5 && edge <= 0.0 && dust.x < 1e-3 {
        spirv_std::arch::kill();
    }
    // The player's own brightness, against the usual one; and Saturn's ring is taken 1.75 times
    // as bright at an exposure of 1, where this place has 1.3.
    let lift = LIFT * 1.75 / 1.3 * longer(frame);
    let bright = frame.p1.x / 0.018 * lift;
    let tau = TAU;
    let grain = 0.03;
    let cos = m.d.dot(sun);
    let degrees = (-cos).max(-1.0).min(1.0).acos() * (180.0 / PI);
    let back = phase(degrees);
    let on = grains_phase(cos);
    let first = copy(copies, clear, size, at, 1.0);
    let mut raw = if radial || first.w > 0.0 {
        counters(image, whole, at.x as i32, at.y as i32)
    } else {
        // None is marked here, which saves half of the reading.
        vec2(unmarked(image, whole, at.x as i32, at.y as i32), 0.0)
    };
    // Of the marked ones here, those that fly.
    let mut alone = 0.0;
    if !radial && frame.light.w <= SMALL && first.w > 0.0 {
        let of = marked(image, whole, at.x as i32, at.y as i32);
        (raw.y, alone) = (of.x, of.y);
    }
    let seen = open(frame, discs, &m);
    let mut light = Vec3::ZERO;
    let mut hides = 0.0;
    // The Sun's light at the ring's plane, and for what flies over it.
    let mut day = 1.0;
    let mut flies_by_day = 1.0;
    let mut hue = 16.0;

    let ice = m.on && (edge > 0.0 || near.x + near.y > 1e-6);
    if ice || m.on && flying {
        day = past_ball(m.q.extend(0.0), Vec3::ZERO, frame.eye.w, sun, 0.5 * m.wide);
        flies_by_day = day;
        // Stirred ice stands over the plane or under it, and is met there.
        let lifted = eye + m.d * (m.away * (1.0 - stirred.over / eye.z.abs().max(1e-4)));
        let soft = 0.5 * m.wide + 1.3 * stirred.high;
        let mut shade = 1.0;
        let mut k = 1;
        while k <= frame.outer.w as usize && k < 9 {
            let ball = discs[2 * k];
            // Ice that stands over the plane and under it softens the edge, the more the farther
            // the shadow falls.
            let far = (ball.truncate() - lifted).dot(sun).max(0.0);
            let soft = soft + 0.05 * ball.w + WIDENS * far;
            shade *= past_ball(lifted, ball.truncate(), ball.w, sun, soft);
            if flying {
                // What flies is anywhere over the plane, so the plane's own shadow has to do.
                // Low over the ring `lifted` is radii away, and in and out of the shadow.
                // Its edge is as soft: a knife's edge ran through the dark lane and over the moons.
                let q = m.q.extend(0.0);
                let far = (ball.truncate() - q).dot(sun).max(0.0);
                let soft = 0.5 * m.wide + 0.05 * ball.w + WIDENS * far;
                let past = past_ball(q, ball.truncate(), ball.w, sun, soft);
                flies_by_day *= SEEPS + (1.0 - SEEPS) * past;
            }
            k += 1;
        }
        day *= SEEPS + (1.0 - SEEPS) * stir::frayed(shade, 0.7 * n.x);
    }
    if ice {
        let part = first.z / first.w.max(1e-6);
        let rest = if radial { 0.0 } else { 1.0 - part };
        let mut own = raw.x
            + if frame.light.w <= SMALL {
                raw.y - alone
            } else {
                raw.y * rest
            };
        let due = m.each * edge * seen;
        let mut c: Vec4 = known.sample_by_lod(*clear, at / size, 0.0);
        if left < 1.0 {
            // As thick as the ice beside it, and less of it.
            c.x = full;
        }
        let now = Known {
            share: c.x,
            more: c.y,
        };
        hue = c.z;
        // How much of the pixel the ring fills. Where that is only a part, at its edge and beside
        // what stands in it, what lies there is as thick as elsewhere and covers less.
        let part = edge * seen;
        let mut cover = (part + (1.0 - part) * within(now.more / (0.5 * m.each))).max(1e-3);
        if seen <= 0.0 {
            // Behind a moon, but for what is spread to there from beside it.
            cover = 0.0;
        }
        let (from, to) = (frame.light.y, frame.light.z);
        let gone = (m.r - to).max(from - m.r) / m.wide;
        let mut n = (now.share * due + now.more) / cover.max(1e-3);
        if part <= 0.0 || part > 0.99 {
            // Over so many pixels a particle is spread.
            let many = if frame.light.w > SMALL { 2.25 } else { 1.0 };
            let off = beyond_chance(own * many, n.max(FAINT * m.each) * many);
            let off = step(5.5, 7.5, off) * (1.0 - step(-0.5, 0.5, gone) + step(1.5, 2.5, gone));
            // A single pixel says nothing of the soft edge of a lane.
            n += (own - n) * if left < 1.0 { 0.0 } else { off };
        } else {
            own = n;
        }
        // What the single pixel has of it: enough that it is not smooth as paint, and never a spark.
        let least = 0.035 * n;
        let n = (n + ((own - n) * grain).max(-least).min(least)).max(0.0) * stirred.much;
        // Ice of this thickness.
        let thick = tau * n / m.each.max(1e-9);
        let high = sun.z.abs().max(1e-3);
        let same = sun.z * frame.eye.z > 0.0;
        let (colour, stain) = look(frame, looks, clear, &m, c.w);
        let grey = colour * 0.85 + Vec3::splat(0.15);
        let ice = colour * back + grey * (on * DUST);
        let much = thrown(thick, high, m.mu, same);
        // Exposed like film, as Saturn's ring. The untouched ring says how bright; what has more
        // light than that gets brighter still, and what has less darker, so that waves stand out.
        let even = thrown(tau, high, m.mu, same) * ice.dot(LIGHT);
        let y = much * ice.dot(LIGHT);
        let level = FILM.0 * even / (even + FILM.1);
        // Low over the ring much ice lies along the line of sight. It gets bright there and not
        // white, or nothing in it could be told apart.
        let level = level / (1.0 + level * even * lift / MOST);
        // Of what few particles say only the sure part is believed, so what is shown of a wave is
        // less than there is. The more there are, the less has to be made up for.
        let film = FILM.2 - FEWER * (frame.light.w * 1e-6).max(1.0).log2();
        let film = if same { film } else { film + 0.75 };
        // The longer the way of the light through the ice, the less more ice adds to it (the slope of
        // `thrown`): low over the ring next to nothing. The print is as much harder there, as far
        // as chance allows.
        let deep = tau / high + tau / m.mu;
        let slope = deep / (deep.exp() - 1.0).max(1e-6);
        let film = film * (0.65 / slope.max(1e-3)).max(1.0).min(1.7);
        let more = (y / even.max(1e-9)).max(0.0).powf(film - 1.0);
        let c = ice * (much * level * more * stain);
        let shut = 1.0 - (-thick / m.mu).exp();
        let from = m.q.dot(vec2(m.d.x, m.d.y)) / m.r;
        let turn = from.max(-1.0).min(1.0).acos() * (180.0 / PI);
        let gold = planet_shine(frame, m.q) * shut * phase(turn);
        // As much as at Saturn for the ring as it starts, whose thinness the exposure makes up for.
        let hint = HINT * shut / (1.0 - (-tau / m.mu).exp());
        let hint = hint * (1.0 - day) * (frame.eye.w / m.r).powi(2);
        light = c * day + colour * GOLD * gold + grey * hint;
        let cover = cover * stirred.left * left;
        light *= cover;
        hides = shut * cover;
        if !radial && frame.mark.w < 0.5 {
            // Those that have passed close to a moon.
            let c = first;
            let part = within(c.w / (c.x + c.z).max(1e-6));
            let y = light.dot(LIGHT);
            light = light * (1.0 - part) + mark_color(frame, m.r) * (y * part);
        }
    }

    // What flies.
    if frame.light.w > SMALL {
        alone = raw.y * first.z / first.w.max(1e-6);
    }
    // An eighth of it is the single piece's own.
    // Not where a moon stands before it. The simulation leaves out what is behind one, but it has
    // one ball of two moons that touch, while they are drawn as they break.
    let some = if flying {
        (0.88 * veil.x + 0.12 * alone) * seen
    } else {
        0.0
    };
    if some > 1e-4 && !radial {
        // How much of a pixel one of them hides: as far away as the plane is there, or as the
        // planet.
        let away = m.away.min(frame.eye.truncate().length());
        let (from, to) = (frame.light.y, frame.light.z);
        let one = tau * PI * (to * to - from * from) / frame.light.w;
        let each = SPRAY * one / (m.px * m.px * away * away);
        // Splashed ice begins in rags at the moon as well, and not along the line where the
        // ring's plane cuts it.
        let y = (1.0 - (-2.0 * each * some).exp()) * stirred.left;
        // It is the ring's own ice, freshly broken. Pieces so small throw light more evenly than
        // the large ones, which hardly shine from the side.
        // Ice from all over the ring lies there mixed.
        let mixed: Vec4 = looks.sample_by_lod(*clear, vec2(0.46, 0.5), 9.0);
        let tint = if frame.inner.w % 2.0 > 0.5 {
            mixed.truncate()
        } else {
            ring_color(frame, m.r)
        };
        let tint = tint * (SPLINTERS / tint.dot(LIGHT).max(1e-3));
        let back = phase(degrees.min(SIDE));
        let ice = tint * (FINE * on + 0.4 * back) * (0.125 * y * 1.6 * flies_by_day);
        light = light * (1.0 - 0.5 * y) + ice;
        hides += (1.0 - hides) * 0.5 * y;
    }

    if dust.x > 1e-3 {
        // Powder and chips that the ring throws up where it strikes a moon: the same broken ice.
        let mixed: Vec4 = looks.sample_by_lod(*clear, vec2(0.46, 0.5), 9.0);
        let tint = if frame.inner.w % 2.0 > 0.5 {
            mixed.truncate()
        } else {
            ring_color(frame, m.r)
        };
        let tint = tint * (SPLINTERS / tint.dot(LIGHT).max(1e-3));
        let y = 1.0 - (-POWDER * dust.x).exp();
        let lit = 0.12 + 0.88 * dust.y / dust.x;
        let ice = tint * (FINE * on + 0.4 * phase(degrees.min(SIDE))) * (0.125 * y * lit);
        light = light * (1.0 - y) + ice;
        hides += (1.0 - hides) * y;
    }

    if radial {
        // Blue goes in and amber out.
        let t = hue / 16.0 - 1.0;
        let y = hides;
        light = diverging(t.max(-1.0).min(1.0)) * (0.7 * y);
    }
    light *= bright;
    if hides <= 0.0005 && light.x + light.y + light.z <= 0.0002 {
        spirv_std::arch::kill();
    }
    *out = light.extend(within(hides));
}
