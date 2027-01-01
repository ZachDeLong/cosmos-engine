//! Gas that has spread out, as a volume (research/notes/gas-in-game.md, "The late cloud").
//!
//! Pieces that look large are laid into cells around the hole (`lay_vs`), and from the cells
//! each pixel's bent ray adds up light and what holds it back in the order in which it meets
//! them (`march_fs`). So one part of the cloud stands before another. Small pieces are still
//! drawn one by one (`near_vs`); a ray knows how far away they are.
//!
//! Below the size of a piece the gas knows nothing. There `march_fs` paints threads: noise at
//! the place where the gas was some time ago, back along the speeds that the pieces have on
//! the way (`settle_cs`). So the threads go with the gas, and are stretched as it
//! is. Before they are drawn out too far others take their place.

use crate::draw::{hash, kelvin, light_of, longer_ball, shift, Look};
use crate::law::{kept, pull};
use crate::{add, at, put, Flat};
use spirv_std::float::vec2_to_f16x2;
use spirv_std::glam::{uvec2, vec2, vec3, vec4, IVec2, UVec2, UVec3, Vec2, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::Sampler;

pub type Solid = spirv_std::Image!(3D, type = f32, sampled);

const PI: f32 = core::f32::consts::PI;

/// Cells along each side. A place x lies in them at x / (|x| + WARP), from -1 to 1: near the
/// hole they are fine, far out coarse, as the pieces are.
pub const SIDE: u32 = 96;
pub const WARP: f32 = 60.0;
/// How the layers of cells lie beside each other in a flat picture.
pub const ACROSS: u32 = 12;
/// No piece reaches over more layers than this.
pub const LAYERS: u32 = 7;
const WIDEST: f32 = 1.65;
const LEAST: f32 = 0.75;
/// Volumes that `settle_cs` writes: what the gas is, how fast it goes, how much each of the
/// four kinds of threads counts, and where those are looked up.
pub const VOLUMES: u32 = 7;
/// Beyond this there is next to nothing.
const OUT: f32 = 200.0;
/// Pieces with a larger radius than this, in pixels, are drawn with fewer.
const SOFT: f32 = 5.0;
/// Where a step adds less than this share of the light, no threads are painted.
const SEEN: f32 = 0.003;
/// The logarithms of 730 and 2,000 K on the screen: gas in the cells is seen from there on.
const COLD: (f32, f32) = (6.6, 7.6);

/// How it is shown, std140.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mist {
    /// Pixels of the picture that `march_fs` makes. How much light gas with the density
    /// `gas.x` holds back on a way of 1, and with which power of the density that grows.
    pub size: Vec4,
    /// A density (over the hole's mass and cubed length). How strong the threads are, how
    /// much hotter they are where they are dense, and how fine.
    pub gas: Vec4,
    /// For how long threads are drawn out, over the time in which neighbours go apart; the
    /// shortest of those times. From which share of the way to the hole on all of the gas is
    /// seen. How much of the gas is shown like this at all.
    pub flow: Vec4,
    /// The length of a step. 1 if places are kept as whole numbers, which are finer. From
    /// which share of the way to the hole on gas is seen. How strong the threads of the cold
    /// stream are.
    pub tone: Vec4,
    /// How much of what hot gas would hold back the cold gas of the stream does, and how
    /// brightly that glows. How much longer than thick its pieces are drawn, and how many pieces there are.
    pub lamp: Vec4,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).max(0.0).min(1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much of a piece with the reach `h` at `r` is laid into the cells: those that are
/// finer than the cells are drawn by themselves.
fn share(mist: &Mist, h: f32, r: f32) -> f32 {
    let cell = (r + WARP) * (2.0 / SIDE as f32);
    mist.flow.w * smooth(0.3, 0.7, h / cell)
}

/// The place of a piece at the moment that is shown.
fn shown(look: &Look, p: Vec4, v: Vec4, clock: u32) -> Vec3 {
    let late = look.ahead.w - clock as f32 * look.clock.x;
    p.truncate() + v.truncate() * late.max(-4.0).min(4.0)
}

/// The light of gas that looks as hot as this, and the pale light that only shows where cold
/// gas is: gone where it glows by itself. `pale`: how much of it, less where the gas is thin.
fn shines(look: &Look, colours: &[Vec4], seen: f32, rho: f32, pale: f32) -> Vec3 {
    let warm = seen / 900.0;
    let thick = (rho / look.clock.y).max(1e-6).powf(0.3).min(5.0);
    let cold = pale * look.gas.w * thick / (1.0 + warm * warm);
    (light_of(colours, seen, look.tone.y, look.tone.x) + vec3(0.42, 0.66, 1.15) * cold) * look.gas.z
}

/// The light of a piece that no shock has heated: of the star, and of the stream (`torn`: 1). The
/// stream still has the star's own heat, some 10,000 K and more. So its light has always the same
/// pale blue, and as thin hot gas does it shines as its density squared: for each piece as its
/// density. Not without end, or where the hole squeezes it there were nothing but white.
fn unheated(look: &Look, colours: &[Vec4], seen: f32, rho: f32, glows: f32, torn: f32) -> Vec3 {
    let warm = seen / 900.0;
    let dense = (rho / look.clock.y).max(1e-6);
    let star = dense.powf(0.3).min(5.0);
    let stream = glows * dense / (1.0 + glows * dense / 12.0);
    let cold = look.gas.w * (star + (stream - star) * torn) / (1.0 + warm * warm);
    (light_of(colours, seen, look.tone.y, look.tone.x) + vec3(0.42, 0.66, 1.15) * cold) * look.gas.z
}

/// Smooth noise from -1 to 1 with bumps as large as 1.
fn bumps(p: Vec3) -> f32 {
    let f = p.floor();
    let t = p - f;
    let t = t * t * (Vec3::splat(3.0) - 2.0 * t);
    let (i, j, k) = (f.x as i32, f.y as i32, f.z as i32);
    let row = |b: i32, c: i32| {
        let low = hash(i, j + b, k + c);
        low + (hash(i + 1, j + b, k + c) - low) * t.x
    };
    let flat = |c: i32| {
        let low = row(0, c);
        low + (row(1, c) - low) * t.y
    };
    let low = flat(0);
    2.0 * (low + (flat(1) - low) * t.z) - 1.0
}

/// The threads of the stream are painted: a piece belongs to one by its turn around the hole.
/// That stays with it, near enough, until something hits it, so a thread goes with the gas. And
/// gas with the same turn lies along the stream, so the threads do too. By the energy, which
/// changes along the stream, one passes slowly into the next.
fn thread(x: Vec3, v: Vec3) -> f32 {
    let (energy, turn) = kept(x, v, 1.0);
    let at = vec3(13.0 * turn.z + 210.0 * energy, 35.0 * turn.x, 35.0 * turn.y);
    let finer = vec3(30.0 * turn.z, 77.0 * turn.x, 77.0 * turn.y) + Vec3::splat(5.3);
    0.8 * bumps(at) + 0.5 * bumps(finer)
}

/// How hot a piece looks, without what its speed does to its light.
fn warmth(look: &Look, rho: f32, entropy: f32) -> f32 {
    let gamma = look.tone.z;
    let heat = (entropy - look.more.x).max(0.0) * rho.powf(gamma - 1.0) / (gamma - 1.0);
    kelvin(rho * look.more.y, heat) / look.gas.y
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

/// How a piece lies in the cells.
struct Laid {
    x: Vec3,
    r: f32,
    /// Its middle, half of its reach, and the first layer that it reaches: in cells.
    c: Vec3,
    wide: f32,
    first: f32,
    cell: f32,
}

fn laid(x: Vec3, h: f32) -> Laid {
    let r = x.length();
    let side = SIDE as f32;
    let cell = (r + WARP) * (2.0 / side);
    let c = (x * (1.0 / (r + WARP)) + Vec3::ONE) * (0.5 * side);
    let wide = (h / cell).max(LEAST).min(WIDEST);
    Laid {
        x,
        r,
        c,
        wide,
        first: (c.z - 2.0 * wide - 0.5).ceil(),
        cell,
    }
}

/// Who is drawn how: the pieces that are drawn by themselves, from 0 on, and from
/// `gas.count` on those that are laid into cells, once for each layer that they reach. In
/// `calls` how often: for `near_vs`, for its softer half, and for `lay_vs`.
#[spirv(compute(threads(64)))]
#[allow(clippy::too_many_arguments)]
pub fn list_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(uniform, descriptor_set = 0, binding = 1)] mist: &Mist,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] place: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] guess: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] clock: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] list: &mut [u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] calls: &mut [u32; 12],
) {
    let i = id.x;
    let count = mist.lamp.w as u32;
    if i >= count {
        return;
    }
    let p = at(place, i);
    if p.w <= 0.0 {
        return;
    }
    let x = shown(look, p, at(guess, i), at(clock, 0));
    let r = x.length();
    let much = if r < 2.0 { 0.0 } else { share(mist, p.w, r) };
    if much < 0.996 {
        // Each is drawn twice.
        let k = add(&mut calls[1], 2);
        add(&mut calls[5], 2);
        put(list, k >> 1, i);
    }
    if much > 0.0 {
        let l = laid(x, p.w);
        let last = (l.c.z + 2.0 * l.wide - 0.5).floor();
        let last = last
            .min(l.first + LAYERS as f32 - 1.0)
            .min(SIDE as f32 - 1.0);
        let from = l.first.max(0.0);
        let many = (last - from + 1.0).max(0.0) as u32;
        let first = add(&mut calls[9], many);
        let mut k = 0;
        while k < many {
            put(list, count + first + k, i << 8 | (from as u32 + k));
            k += 1;
        }
    }
}

/// Pieces, each once for each layer of cells that it reaches.
#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn lay_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(uniform, descriptor_set = 0, binding = 1)] mist: &Mist,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] place: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] guess: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] dense: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] lean: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] clock: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 9)] list: &[u32],
    #[spirv(position)] out: &mut Vec4,
    out_off: &mut Vec4,
    #[spirv(flat)] out_way: &mut Vec4,
    #[spirv(flat)] out_one: &mut Vec4,
    #[spirv(flat)] out_two: &mut Vec4,
) {
    let one = at(list, mist.lamp.w as u32 + instance);
    let (i, layer) = (one >> 8, (one & 255) as f32);
    let p = at(place, i);
    let v = at(guess, i);
    let l = laid(shown(look, p, v, at(clock, 0)), p.w);
    let (r, c, cell, wide) = (l.r, l.c, l.cell, l.wide);
    let much = share(mist, p.w, r);
    let side = SIDE as f32;
    let reach = 2.0 * wide;
    let up = layer + 0.5 - c.z;
    let half = (reach * reach - up * up).max(0.0).sqrt();
    let to = vec2(c.x, c.y) + corner(vertex) * half;
    let to = to.max(Vec2::ZERO).min(Vec2::splat(side));
    // Along the way to the hole a cell is longer than across it, so a piece is flatter there.
    let flat = ((r + WARP) / WARP).min(wide / 0.6).max(1.0);
    let volume = cell * cell * cell * (r + WARP) / WARP;
    let bell = (0.6 * PI).powf(1.5) * wide * wide * wide / flat;
    let own = much * look.tone.w / (bell * volume * mist.gas.x);
    let tile = vec2(
        (layer as u32 % ACROSS) as f32,
        (layer as u32 / ACROSS) as f32,
    ) * side
        + to;
    let size = vec2(
        (ACROSS * SIDE) as f32,
        (SIDE.div_ceil(ACROSS) * SIDE) as f32,
    );
    *out = vec4(
        2.0 * tile.x / size.x - 1.0,
        1.0 - 2.0 * tile.y / size.y,
        0.5,
        1.0,
    );
    *out_off = vec4(to.x - c.x, to.y - c.y, up, 0.0) * (1.0 / wide);
    *out_way = (l.x * (1.0 / r)).extend(flat * flat - 1.0);
    let rho = at(dense, i).x;
    let warm = warmth(look, rho, v.w).max(1.0).ln();
    *out_one = vec4(1.0, 4.0 * v.x, 4.0 * v.y, 4.0 * v.z) * own;
    *out_two = vec4(warm, at(lean, i).w, p.w.ln(), 0.0) * own;
}

#[spirv(fragment)]
pub fn lay_fs(
    off: Vec4,
    #[spirv(flat)] way: Vec4,
    #[spirv(flat)] one: Vec4,
    #[spirv(flat)] two: Vec4,
    out: &mut Vec4,
    more: &mut Vec4,
) {
    let d = off.truncate();
    let along = d.dot(way.truncate());
    let far = d.dot(d) + along * along * way.w;
    // Nothing at the edge, so that no layer comes or goes at once.
    let w = ((-far / 0.6).exp() - 0.00127).max(0.0);
    *out = one * w;
    *more = two * w;
}

/// The middle of a cell.
fn middle(id: UVec3) -> Vec3 {
    let q = (vec3(id.x as f32, id.y as f32, id.z as f32) + Vec3::splat(0.5)) * (2.0 / SIDE as f32)
        - Vec3::ONE;
    let s = q.length();
    q * (WARP / (1.0 - s).max(0.02))
}

/// Where the threads of gas that is at `y` are looked up.
fn looked_up(y: Vec3) -> Vec3 {
    y * (1.0 / (y.length() + 25.0))
}

/// From -1 to 1 in 16 bits. (spirv-std's own needs a set of instructions that is not used
/// here.)
fn vec2_to_snorm2x16(v: Vec2) -> u32 {
    let one = |x: f32| ((x.max(-1.0).min(1.0) * 32_767.0).round() as i32 as u32) & 0xffff;
    one(v.x) | one(v.y) << 16
}

fn halves(v: Vec4) -> UVec2 {
    uvec2(vec2_to_f16x2(vec2(v.x, v.y)), vec2_to_f16x2(vec2(v.z, v.w)))
}

/// How fast neighbours at `r` go apart: r times the change of the turning speed.
fn shears(r: f32) -> f32 {
    1.5 / (r * r.sqrt())
}

/// How fast the gas in a cell is drawn out, by the speed of the cells beside it.
fn parts(first: &Flat, id: UVec3, own: Vec3) -> f32 {
    let speed = |x: u32, y: u32, z: u32| {
        let at = IVec2::new(
            (z % ACROSS * SIDE + x) as i32,
            (z / ACROSS * SIDE + y) as i32,
        );
        let a: Vec4 = first.fetch(at);
        if a.x > 1e-4 {
            vec3(a.y, a.z, a.w) * (0.25 / a.x)
        } else {
            own
        }
    };
    let most = SIDE - 1;
    // How long the way is to the cell before and to the one after.
    let r = middle(id).length();
    let long = (r + WARP) * (2.0 / SIDE as f32) * 2.0;
    let one = 1.0 / long;
    let x = (speed((id.x + 1).min(most), id.y, id.z) - speed(id.x - id.x.min(1), id.y, id.z)) * one;
    let y = (speed(id.x, (id.y + 1).min(most), id.z) - speed(id.x, id.y - id.y.min(1), id.z)) * one;
    let z = (speed(id.x, id.y, (id.z + 1).min(most)) - speed(id.x, id.y, id.z - id.z.min(1))) * one;
    // Without what only turns.
    let whole = x.x * x.x + y.y * y.y + z.z * z.z;
    let (a, b, c) = (x.y + y.x, x.z + z.x, y.z + z.y);
    (2.0 * whole + a * a + b * b + c * c).sqrt()
}

/// From the sums of `lay_fs` to what the gas is in each cell, and where it was.
#[spirv(compute(threads(4, 4, 4)))]
pub fn settle_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(uniform, descriptor_set = 0, binding = 1)] mist: &Mist,
    #[spirv(descriptor_set = 0, binding = 2)] first: &Flat,
    #[spirv(descriptor_set = 0, binding = 3)] second: &Flat,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] cells: &mut [UVec2],
    // As the picture before left it.
    #[spirv(descriptor_set = 0, binding = 5)] went: &Solid,
    #[spirv(descriptor_set = 0, binding = 6)] smp: &Sampler,
) {
    let here = IVec2::new(
        (id.z % ACROSS * SIDE + id.x) as i32,
        (id.z / ACROSS * SIDE + id.y) as i32,
    );
    let a: Vec4 = first.fetch(here);
    let b: Vec4 = second.fetch(here);
    let own = (id.z * SIDE + id.y) * SIDE + id.x;
    let all = SIDE * SIDE * SIDE;
    let x = middle(id);
    let r = x.length();
    let (mut gas, mut goes, mut counts) = (vec4(0.0, 6.0, 0.0, 1.0), Vec4::ZERO, Vec4::ZERO);
    let there = a.x > 1e-6 && r > 2.2 && r < 1000.0;
    if there {
        let one = 1.0 / a.x;
        gas = vec4(a.x, b.x * one, b.y * one, b.z * one);
        goes = (vec3(a.y, a.z, a.w) * (0.25 * one)).extend(1.0);
    }
    let tears = if there {
        (0.6 * parts(first, id, goes.truncate())).max(shears(r))
    } else {
        shears(r.max(2.5))
    };
    // Threads live as long as it takes to draw them out by so much, in steps of 2. Two kinds
    // take the even steps and two the odd ones. A kind counts nothing where its step changes,
    // and nothing when it begins anew.
    let own_shears = shears(r.max(2.5));
    let lives = (mist.flow.x / own_shears).max(mist.flow.y);
    let step = (lives / mist.flow.y).log2();
    let mut k = 0;
    while k < 4 {
        let odd = (k >> 1) as f32;
        let own_step = 2.0 * ((step - odd) * 0.5 + 0.5).floor() + odd;
        let near = smooth(0.35, 0.65, 1.0 - (step - own_step).abs());
        let long = mist.flow.y * own_step.exp2();
        let part = look.ahead.w / long + 0.5 * (k & 1) as f32 + 0.13 * own_step + 8.0;
        let part = part - part.floor();
        let mut y = x;
        if there {
            y = before(went, smp, x, goes.truncate(), part * long);
            let bell = (PI * part).sin();
            let much = near * bell * bell;
            if k == 0 {
                counts.x = much;
            } else if k == 1 {
                counts.y = much;
            } else if k == 2 {
                counts.z = much;
            } else {
                counts.w = much;
            }
        }
        // How much finer the threads have become since.
        let drawn = 1.0 + part * long * tears;
        let to = looked_up(y).extend(1.0 / drawn);
        let to = if mist.tone.y > 0.5 {
            uvec2(
                vec2_to_snorm2x16(vec2(to.x, to.y)),
                vec2_to_snorm2x16(vec2(to.z, to.w)),
            )
        } else {
            halves(to)
        };
        put(cells, (3 + k) * all + own, to);
        k += 1;
    }
    put(cells, own, halves(gas));
    put(cells, all + own, halves(goes));
    put(cells, 2 * all + own, halves(counts));
}

/// The speed of the gas at `x`, and `v` where there is none.
fn speed_at(went: &Solid, smp: &Sampler, x: Vec3, v: Vec3) -> Vec3 {
    let uvw = x * (0.5 / (x.length() + WARP)) + Vec3::splat(0.5);
    let own: Vec4 = went.sample_by_lod(*smp, uvw, 0.0);
    let there = smooth(0.2, 0.8, own.w);
    v + (own.truncate() * (1.0 / own.w.max(0.1)) - v) * there
}

/// Where gas that is at `x` with the speed `v` was: back along the speeds of the gas on its way.
/// So the threads go as the gas does, whatever pushes it. Where there is no gas it fell freely.
fn before(went: &Solid, smp: &Sampler, x: Vec3, v: Vec3, time: f32) -> Vec3 {
    const STEPS: u32 = 8;
    let h = time / STEPS as f32;
    let (mut x, mut v) = (x, v);
    let mut k = 0;
    while k < STEPS {
        let half = speed_at(went, smp, x - v * (0.5 * h), v);
        x -= half * h;
        // Never so near that a step is too long for the hole's pull.
        let r = x.length().max(0.1);
        let x0 = x * (r.max(4.0) / r);
        v = speed_at(went, smp, x, v - pull(x0, v, 1.0) * h);
        k += 1;
    }
    x
}

/// Pieces that are too fine for the cells, each twice as in `draw::gas_vs`. Those of the cold
/// stream are drawn out along their way: so they are no grains, and what differs across the
/// stream stays sharp.
#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn near_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(uniform, descriptor_set = 0, binding = 1)] mist: &Mist,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] place: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] guess: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] dense: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] clock: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] table: &[f32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] colours: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 9)] list: &[u32],
    #[spirv(position)] out: &mut Vec4,
    out_uv: &mut Vec2,
    #[spirv(flat)] out_light: &mut Vec4,
    #[spirv(flat)] out_far: &mut Vec2,
) {
    let i = at(list, instance >> 1);
    let p = at(place, i);
    *out = vec4(2.0, 2.0, 0.0, 1.0);
    *out_uv = Vec2::ZERO;
    *out_light = Vec4::ZERO;
    *out_far = Vec2::ZERO;
    let v = at(guess, i);
    let x = shown(look, p, v, at(clock, 0));
    let much = 1.0 - share(mist, p.w, x.length());
    if much <= 0.004 {
        return;
    }
    let other = instance & 1 == 1;
    let rho = at(dense, i).x;
    let mut seen = warmth(look, rho, v.w);
    // How much it belongs to the stream: cold, and no longer a star.
    let cold = smooth(1500.0, 300.0, seen);
    let thin = smooth(60.0, 15.0, rho / look.clock.y);
    let torn = cold * thin;
    let wide = p.w;
    // Around the hole it is squeezed, and warm for that: not each piece by as much, and drawn
    // round they would look like confetti.
    let warm = smooth(25_000.0, 6000.0, seen) * smooth(30.0, 20.0, x.length()) * thin;
    let long = 1.0 + mist.lamp.z * torn.max(warm);
    let way =
        v.truncate() * ((long * long - 1.0) / v.truncate().dot(v.truncate()).max(1e-12)).sqrt();
    let b = longer_ball(look, table, x, wide, way, vertex % 6, other, 0.7);
    // The softer ones, and how far away all of them are, go into a picture with a quarter of
    // the pixels along each side.
    let soft = b.pixels > SOFT;
    if b.share <= 0.0 || (vertex < 6 && soft) {
        return;
    }
    let eye = look.eye.truncate() * look.right.w;
    if look.eye.w > 0.0 {
        let to = (eye - x).normalize();
        seen *= shift(x, v.truncate(), to, 1.0 / look.right.w);
    }
    let holds = look.gas.x * look.tone.w / (0.6 * PI * wide * wide) * b.share * much;
    let holds = holds * (1.0 + (mist.lamp.x - 1.0) * torn);
    // A thread is denser, and brighter for that.
    let own = mist.tone.w * torn;
    let own = if own > 0.0 {
        (own * thread(x, v.truncate())).exp()
    } else {
        1.0
    };
    let holds = holds * own.powf(0.65);
    *out = b.at;
    *out_uv = b.uv;
    *out_light = (unheated(look, colours, seen, rho, mist.lamp.y, torn) * own).extend(holds);
    let far = if other {
        look.right.w + x.length()
    } else {
        (eye - x).length()
    };
    *out_far = vec2(far, if soft { 1.0 } else { 0.0 });
}

#[spirv(fragment)]
pub fn near_fs(uv: Vec2, #[spirv(flat)] own: Vec4, #[spirv(flat)] _far: Vec2, out: &mut Vec4) {
    let holds = own.w * (-uv.dot(uv) / 0.6).exp();
    *out = (own.truncate() * holds).extend(holds);
}

/// The light of the softer pieces, and the distance of all.
#[spirv(fragment)]
pub fn soft_fs(
    uv: Vec2,
    #[spirv(flat)] own: Vec4,
    #[spirv(flat)] far: Vec2,
    out: &mut Vec4,
    depth: &mut Vec4,
) {
    let holds = own.w * (-uv.dot(uv) / 0.6).exp();
    *out = (own.truncate() * holds).extend(holds) * far.y;
    *depth = vec4(0.01 * far.x * holds, holds, 0.0, 0.0);
}

/// Four neighbours look at four places within a step, each a bit off, so that steps do not
/// show as lines. `join_fs` takes the mean of them.
fn dither(p: Vec4) -> f32 {
    let (x, y) = (p.x as u32 & 1, p.y as u32 & 1);
    let off = 0.067_110_56 * p.x.floor() + 0.005_837_15 * p.y.floor();
    let off = 52.982_918 * (off - off.floor());
    (((x ^ y) * 2 + y) as f32 + 0.3 + 0.4 * (off - off.floor())) * 0.25
}

/// One of the four kinds of threads at a place: how strong, times `much`.
#[inline]
#[allow(clippy::too_many_arguments)]
fn threads(
    from: &Solid,
    smp: &Sampler,
    grain: &Solid,
    again: &Sampler,
    uvw: Vec3,
    much: f32,
    fine: f32,
    own: Vec4,
    many: f32,
    kind: f32,
) -> f32 {
    if much <= 0.0 {
        return 0.0;
    }
    let y: Vec4 = from.sample_by_lod(*smp, uvw, 0.0);
    let to = y.truncate() * many + vec3(0.37, 0.11, 0.23) * kind;
    let n: Vec4 = grain.sample_by_lod(*again, to, 0.0);
    // Nothing finer than what is looked at.
    let f = 1.4 * fine / y.w.max(0.16);
    let f = f * f;
    let lets = |wave: f32| {
        let f = f / (wave * wave);
        1.0 / (1.0 + f * f)
    };
    let both = own * vec4(lets(1.0), lets(0.5), lets(0.25), lets(0.125));
    let sum = n.dot(both);
    let finer = lets(0.0625);
    if finer < 0.2 {
        return much * sum;
    }
    // Close by there is more to be seen.
    let to = to * 16.0 + vec3(0.5, 0.2, 0.7);
    let n: Vec4 = grain.sample_by_lod(*again, to, 0.0);
    let finer = smooth(0.2, 0.5, finer) * finer;
    let both = n.x * 0.9 * finer + n.y * 0.75 * lets(0.03125);
    much * (sum + own.w * both)
}

/// The light of the cells along the ray through this place in the picture: before the pieces
/// that are drawn by themselves, and behind them. In w: how much gets through. It is added.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn march<const THREADS: bool>(
    frag: Vec2,
    late: f32,
    look: &Look,
    mist: &Mist,
    colours: &[Vec4],
    smp: &Sampler,
    again: &Sampler,
    gas: &Solid,
    goes: &Solid,
    counts: &Solid,
    from_0: &Solid,
    from_1: &Solid,
    from_2: &Solid,
    from_3: &Solid,
    grain: &Solid,
    depth: &Flat,
    front: &mut Vec4,
    back: &mut Vec4,
) {
    let uv = vec2(frag.x / mist.size.x, frag.y / mist.size.y);
    let pieces: Vec4 = depth.sample_by_lod(*smp, uv, 0.0);
    let sheet = if pieces.y > 1e-5 {
        100.0 * pieces.x / pieces.y
    } else {
        1e9
    };
    let pixel = 2.0 * look.lens.y / mist.size.y;
    let e = look.eye.truncate();
    let far = look.right.w;
    let px = (2.0 * uv.x - 1.0) * look.lens.x;
    let py = (1.0 - 2.0 * uv.y) * look.lens.y;
    let d = look.right.truncate() * px + look.up.truncate() * py + look.ahead.truncate();
    let d = d.normalize();
    // From what the eye measures to the way in the places that are counted here.
    let out = e * d.dot(e);
    let mut d = (out * (1.0 - 2.0 / far).sqrt() + (d - out)).normalize();
    let mut x = e * far;
    let turn = x.cross(d);
    let turn = turn.dot(turn);
    let mut gone = 0.0;
    if far > OUT {
        // Straight on to where there is gas.
        let to = -x.dot(d);
        let near = OUT * OUT - turn;
        if near <= 0.0 || to <= 0.0 {
            *front += vec4(0.0, 0.0, 0.0, 1.0);
            *back += vec4(0.0, 0.0, 0.0, 1.0);
            return;
        }
        gone = to - near.sqrt();
        x += d * gone;
    }
    // The gas close to the eye is shown thinner, and before the hole all that lies there.
    let hole = smooth(2.2 * 27.0, 27.0, turn);
    let open = vec2(mist.tone.z, mist.flow.z);
    let open = open + (vec2(0.95, 1.13) - open) * hole;
    let (mut light, mut through) = (Vec3::ZERO, 1.0);
    let mut first = vec4(0.0, 0.0, 0.0, 1.0);
    let mut is_behind = false;
    let mut k = 0;
    while k < 220 {
        let r = x.length();
        if r < 2.06 || (r > OUT * 1.01 && x.dot(d) > 0.0) || through < 0.015 {
            break;
        }
        // Finer close to the eye, but not where the gas is not shown.
        let ds = mist.tone.x * (1.1 * r + 4.5);
        let hidden = open.x * far - gone;
        let ds = if hidden > 0.0 {
            (2.0 * ds).min(hidden + 0.1 * ds)
        } else {
            ds * (0.4 + gone * 0.011).min(1.0)
        };
        // Half a kick, a step, half a kick: light turns as in u'' + u = 3 u^2.
        let r5 = r * r * r * r * r;
        let d1 = d - x * (1.5 * ds * turn / r5);
        let part_way = 0.25 + 0.5 * late;
        let to = x + d1 * (ds * part_way);
        let ro = to.length().max(2.0);
        let s = gone + ds * part_way;
        if !is_behind && s > sheet {
            is_behind = true;
            first = light.extend(through);
            light = Vec3::ZERO;
            through = 1.0;
        }
        let uvw = to * (0.5 / (ro + WARP)) + Vec3::splat(0.5);
        let own: Vec4 = if hidden > 0.0 {
            Vec4::ZERO
        } else {
            gas.sample_by_lod(*smp, uvw, 0.0)
        };
        if own.x > 2e-4 {
            let clear = smooth(open.x, open.y, s / far);
            // Cold gas holds next to nothing back: its atoms are whole.
            let clear = clear * smooth(COLD.0, COLD.1, own.y);
            let plain = mist.size.z * clear * (mist.size.w * own.x.ln()).exp();
            // Without them as much light as they have together: most is from the dense ones.
            let mut painted = if THREADS { 0.0 } else { 0.35 };
            // Where next to nothing is added nobody sees threads.
            if THREADS && mist.gas.y > 0.0 && plain * ds * through > SEEN {
                let w: Vec4 = counts.sample_by_lod(*smp, uvw, 0.0);
                let w = (w - Vec4::splat(0.05)).max(Vec4::ZERO);
                // The length of a wave of the coarsest threads before they are drawn out:
                // nothing larger than a piece.
                let many = mist.gas.w;
                let long = (ro + 25.0) / (3.0 * many);
                let size = long / own.w.exp();
                let part = |wave: f32| smooth(6.0, 3.0, size * wave);
                let bands = vec4(part(1.0), part(0.5), 0.95 * part(0.25), part(0.125));
                let fine = (pixel * s).max(0.27 * ds) / long;
                // They are finer than the step, so at two places of it.
                let mut sum = 0.0;
                let mut half = 0;
                while half < 2 {
                    let to = x + d1 * (ds * 0.5 * (late + half as f32));
                    let uvw = to * (0.5 / (to.length() + WARP)) + Vec3::splat(0.5);
                    sum += threads(from_0, smp, grain, again, uvw, w.x, fine, bands, many, 0.0)
                        + threads(from_1, smp, grain, again, uvw, w.y, fine, bands, many, 1.0)
                        + threads(from_2, smp, grain, again, uvw, w.z, fine, bands, many, 2.0)
                        + threads(from_3, smp, grain, again, uvw, w.w, fine, bands, many, 3.0);
                    half += 1;
                }
                painted = 0.5 * sum / (w.dot(w) + 1e-4).sqrt()
                    * smooth(SEEN, 3.0 * SEEN, plain * ds * through);
            }
            let goes: Vec4 = goes.sample_by_lod(*smp, uvw, 0.0);
            let holds = plain * (mist.gas.y * painted).exp();
            let mut seen = (own.y + mist.gas.z * painted).exp();
            if look.eye.w > 0.0 {
                seen *= shift(to, goes.truncate(), d1.normalize() * -1.0, 1.0 / far);
            }
            let shines = shines(look, colours, seen, own.x * mist.gas.x, 0.08);
            let lets = (-holds * ds).exp();
            light += shines * (through * (1.0 - lets));
            through *= lets;
        }
        x += d1 * ds;
        let r = x.length();
        let r5 = r * r * r * r * r;
        d = d1 - x * (1.5 * ds * turn / r5);
        gone += ds;
        k += 1;
    }
    let last = light.extend(through);
    if is_behind {
        *front += first;
        *back += last;
    } else {
        *front += last;
        *back += vec4(0.0, 0.0, 0.0, 1.0);
    }
}

/// One ray for each pixel.
#[spirv(fragment)]
#[allow(clippy::too_many_arguments)]
pub fn march_fs(
    #[spirv(frag_coord)] frag: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(uniform, descriptor_set = 0, binding = 1)] mist: &Mist,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] colours: &[Vec4],
    #[spirv(descriptor_set = 0, binding = 3)] smp: &Sampler,
    #[spirv(descriptor_set = 0, binding = 4)] again: &Sampler,
    #[spirv(descriptor_set = 0, binding = 5)] gas: &Solid,
    #[spirv(descriptor_set = 0, binding = 6)] goes: &Solid,
    #[spirv(descriptor_set = 0, binding = 7)] counts: &Solid,
    #[spirv(descriptor_set = 0, binding = 8)] from_0: &Solid,
    #[spirv(descriptor_set = 0, binding = 9)] from_1: &Solid,
    #[spirv(descriptor_set = 0, binding = 10)] from_2: &Solid,
    #[spirv(descriptor_set = 0, binding = 11)] from_3: &Solid,
    #[spirv(descriptor_set = 0, binding = 12)] grain: &Solid,
    #[spirv(descriptor_set = 0, binding = 13)] depth: &Flat,
    front: &mut Vec4,
    back: &mut Vec4,
) {
    (*front, *back) = (Vec4::ZERO, Vec4::ZERO);
    let at = vec2(frag.x, frag.y);
    march::<true>(
        at,
        dither(frag),
        look,
        mist,
        colours,
        smp,
        again,
        gas,
        goes,
        counts,
        from_0,
        from_1,
        from_2,
        from_3,
        grain,
        depth,
        front,
        back,
    );
}

/// The ring of light around the shadow is thinner than a pixel. So there it is four rays, and no
/// threads: in the ring one sees all of the gas around the hole at once.
#[spirv(fragment)]
#[allow(clippy::too_many_arguments)]
pub fn ring_fs(
    #[spirv(frag_coord)] frag: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(uniform, descriptor_set = 0, binding = 1)] mist: &Mist,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] colours: &[Vec4],
    #[spirv(descriptor_set = 0, binding = 3)] smp: &Sampler,
    #[spirv(descriptor_set = 0, binding = 4)] again: &Sampler,
    #[spirv(descriptor_set = 0, binding = 5)] gas: &Solid,
    #[spirv(descriptor_set = 0, binding = 6)] goes: &Solid,
    #[spirv(descriptor_set = 0, binding = 7)] counts: &Solid,
    #[spirv(descriptor_set = 0, binding = 8)] from_0: &Solid,
    #[spirv(descriptor_set = 0, binding = 9)] from_1: &Solid,
    #[spirv(descriptor_set = 0, binding = 10)] from_2: &Solid,
    #[spirv(descriptor_set = 0, binding = 11)] from_3: &Solid,
    #[spirv(descriptor_set = 0, binding = 12)] grain: &Solid,
    #[spirv(descriptor_set = 0, binding = 13)] depth: &Flat,
    front: &mut Vec4,
    back: &mut Vec4,
) {
    (*front, *back) = (Vec4::ZERO, Vec4::ZERO);
    let px = (2.0 * frag.x / mist.size.x - 1.0) * look.lens.x;
    let py = (1.0 - 2.0 * frag.y / mist.size.y) * look.lens.y;
    let far = look.right.w;
    let d = look.right.truncate() * px + look.up.truncate() * py + look.ahead.truncate();
    let sine = d.normalize().cross(look.eye.truncate()).length();
    let edge = (27.0 * (1.0 - 2.0 / far)).sqrt() / far;
    let pixel = 2.0 * look.lens.y / mist.size.y;
    let off = (sine - edge) / pixel;
    if off < -1.0 || off > 1.5 || look.eye.truncate().dot(d) > 0.0 {
        spirv_std::arch::kill();
    }
    let mut ray = 0;
    while ray < 4 {
        // Four places that no two of share a line or a column.
        let off = vec2(
            (ray as f32 - 1.5) * 0.25,
            ((ray * 2 + ray / 2) % 4) as f32 * 0.25 - 0.375,
        );
        let at = vec2(frag.x, frag.y) + off;
        march::<false>(
            at,
            dither(frag),
            look,
            mist,
            colours,
            smp,
            again,
            gas,
            goes,
            counts,
            from_0,
            from_1,
            from_2,
            from_3,
            grain,
            depth,
            front,
            back,
        );
        ray += 1;
    }
    *front *= 0.25;
    *back *= 0.25;
}

/// Cells, pieces and cells over what is behind them: adds the light, and multiplies what is
/// there by w.
#[spirv(fragment)]
pub fn join_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 1)] smp: &Sampler,
    #[spirv(descriptor_set = 0, binding = 2)] gas: &Flat,
    #[spirv(descriptor_set = 0, binding = 3)] soft: &Flat,
    #[spirv(descriptor_set = 0, binding = 4)] front: &Flat,
    #[spirv(descriptor_set = 0, binding = 5)] back: &Flat,
    #[spirv(uniform, descriptor_set = 0, binding = 6)] mist: &Mist,
    out: &mut Vec4,
) {
    let uv = vec2(at.x / look.lens.z, at.y / look.lens.w);
    let a: Vec4 = gas.sample_by_lod(*smp, uv, 0.0);
    let b: Vec4 = soft.sample_by_lod(*smp, uv, 0.0);
    let c = a + b;
    let lets = (-c.w).exp();
    let own = c.truncate() * ((1.0 - lets) / c.w.max(1e-9));
    // The mean over neighbours of the volume's picture. Each is laid over the pieces before:
    // where one has pieces in it and the next has none, all of its light is before them.
    let to = uv * vec2(mist.size.x, mist.size.y) - Vec2::splat(0.5);
    let first = to.floor();
    let part = to - first;
    let (mut light, mut through, mut k) = (Vec3::ZERO, 0.0, 0);
    let from = (part - Vec2::splat(0.5)).ceil() - Vec2::ONE;
    while k < 9 {
        let step = from + vec2((k % 3) as f32, (k / 3) as f32);
        let off = step - part;
        // Two pixels wide, and as much on each side as it takes to be even.
        let w = (1.5 - off.x.abs()).max(0.0).min(1.0) * (1.5 - off.y.abs()).max(0.0).min(1.0);
        if w > 0.0 {
            let own_at = first + step;
            let own_at = own_at
                .max(Vec2::ZERO)
                .min(vec2(mist.size.x - 1.0, mist.size.y - 1.0));
            let own_at = IVec2::new(own_at.x as i32, own_at.y as i32);
            let f: Vec4 = front.fetch(own_at);
            let g: Vec4 = back.fetch(own_at);
            light += (f.truncate() + (own + g.truncate() * lets) * f.w) * (0.25 * w);
            through += f.w * g.w * 0.25 * w;
        }
        k += 1;
    }
    *out = light.extend(lets * through);
}
