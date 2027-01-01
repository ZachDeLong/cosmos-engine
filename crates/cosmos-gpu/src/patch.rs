//! A small patch of ring whose particles collide and attract each other
//! (docs/RING-PATCH.md).
//!
//! Equal hard spheres in a square that orbits with the ring. The square's
//! edges wrap, and the inner and outer edges slide past each other. Units:
//! particle radius 1, orbital rate 1. `x` points away from the planet, `y`
//! along the orbit, and `v` is the y velocity relative to the shear, so every
//! image of a particle has the same `v`. The reference is the CPU model
//! `research/notes/ring-patch.rs`.
//!
//! One step ([`Patch::step`]):
//!
//! 1. [`drift`]: the exact orbit between collisions, then the edges. Each
//!    particle adds one to its cell and remembers what was there before.
//! 2. [`reduce`] and [`scan`]: counts become the first slot of every cell.
//! 3. [`scatter`] and [`reorder`]: particles move to their cell's slots. The
//!    atomics of pass 1 hand out places in no fixed order, so [`reorder`]
//!    ranks the few particles of a cell by where they were before the step.
//!    The order, and with it every rounding error, is the same in every run.
//! 4. [`contacts`]: each particle looks through nine cells and adds up the
//!    full impulse of every contact, from the velocities before the pass.
//!
//! With gravity, pass 1 is split in two halves and [`gravity`] comes between
//! them: every particle feels the nearest image of every other one. For more
//! particles, or on slow cards, [`Patch::use_mesh`] puts [`crate::mesh`] in its
//! place. That needs them sorted, so they are sorted twice.
//!
//! A step that takes longer than a frame can be done piece by piece
//! ([`Patch::begin`], [`Patch::go_on`]). The result is the same.
//!
//! One large ball may be among the particles: [`boulder`].
//!
//! [`Patch::with_sizes`] makes a patch of pieces from small to large
//! ([`crate::sizes`]). The unit of length is then their root mean square radius.
//! Everything above holds, but for the search for contacts, which is
//! [`crate::sizes::contacts`], and that a pull goes with the mass of what pulls.

use crate::context::Client;
use crate::loading::{Progress, Stopped};
use crate::mesh::{Mesh, PARTS, Piece, Shape, Sorted};
use crate::sizes::{self, Sizes, own_radius};
use crate::wh::{arg, read_f32, read_u32, upload_f32, upload_u32};
use cosmos_core::rng::Rng;
use cubecl::bytes::Bytes;
use cubecl::prelude::*;
use cubecl::server::Handle;
use std::f64::consts::{PI, TAU};

#[path = "boulder.rs"]
pub mod boulder;
use boulder::{Body, Boulder, Moves, PARTS_OF_STEP, ShownBoulder};

/// Threads per cube in every kernel here.
pub(crate) const CUBE: u32 = 256;
/// Threads per cube, and particles staged at a time, in [`gravity`].
const TILE: u32 = 128;
/// Entries one cube sums in [`reduce`] and [`scan`].
pub(crate) const BLOCK: u32 = 1024;
const EACH: u32 = BLOCK / CUBE;
/// Cells are this wide or a little wider. One diameter is 2. The rest covers
/// rounding of a cell number, so touching particles are never two cells apart.
const CELL: f64 = 2.002;
/// With pieces of many sizes, cells are this many of the smallest radii wide. A
/// piece looks through as many as it has to (research/notes/ring-sizes.md).
const FINE_CELL: f64 = 6.0;
/// Most particles: a particle's number is kept in an f32.
pub const MOST: usize = 1 << 24;
/// Names of the passes timed by [`Patch::step_timed`].
pub const PASSES: [&str; 7] = [
    "half move",
    "gravity",
    "move and count",
    "sum counts",
    "place",
    "reorder",
    "contacts",
];
/// Numbers per slot in the measuring buffer.
const TALLY: usize = 4;

type V4 = Vector<f32, Const<4>>;

#[cube]
fn v4(a: f32, b: f32, c: f32, d: f32) -> V4 {
    let mut v = V4::new(a);
    v.insert(1usize, b);
    v.insert(2usize, c);
    v.insert(3usize, d);
    v
}

/// Cell number along one axis for `q` in [-size/2, size/2]. The ends go to the
/// end cells: a particle exactly on the outer edge must stay on that side,
/// because the other side's neighbours are found at another offset.
#[cube]
fn cell(q: f32, per: f32, m: u32) -> u32 {
    let c = f32::floor((q * per + 0.5f32) * f32::cast_from(m));
    let mut k = 0u32;
    if c > 0.0f32 {
        k = c as u32;
    }
    if k >= m {
        k = m - 1;
    }
    k
}

/// Hill's equations solved exactly over one step (`s` = sin dt, `c1` = 1 - cos
/// dt), then the edges. `per` is 1/size. `place` gets the cell and the number
/// of particles that entered it earlier in this pass, if `sort`.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
fn drift(
    pos: &mut [V4],
    vel: &mut [V4],
    count: &[Atomic<u32>],
    place: &mut [u32],
    n: u32,
    m: u32,
    dt: f32,
    s: f32,
    c1: f32,
    size: f32,
    per: f32,
    shift: f32,
    #[comptime] sort: bool,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let p = pos[i as usize];
        let q = vel[i as usize];
        let x = p.extract(0usize);
        let y = p.extract(1usize);
        let z = p.extract(2usize);
        let u = q.extract(0usize);
        let v = q.extract(1usize);
        let w = q.extract(2usize);
        let centre = x + 2.0f32 * v;
        let mut nx = x + 2.0f32 * v * c1 + u * s;
        let mut ny = y - 1.5f32 * centre * dt + 4.0f32 * v * s - 2.0f32 * u * c1;
        let nz = z - z * c1 + w * s;
        let k = f32::round(nx * per);
        nx -= k * size;
        ny += k * shift;
        ny -= size * f32::round(ny * per);
        pos[i as usize] = v4(nx, ny, nz, p.extract(3usize));
        vel[i as usize] = v4(
            u - u * c1 + 2.0f32 * v * s,
            v - v * c1 - 0.5f32 * u * s,
            w - w * c1 - z * s,
            0.0f32,
        );
        if comptime![sort] {
            let c = cell(nx, per, m) * m + cell(ny, per, m);
            let before = count[c as usize].fetch_add(1u32);
            place[(i * 2) as usize] = c;
            place[(i * 2 + 1) as usize] = before;
        }
    }
}

/// Add `kick` (particle mass times G times the step) times the sum of r/|r|³
/// towards the nearest image of every particle, for those from slot `from` on.
/// Closer than touching, a pair pulls with r/8, so a particle does not pull
/// itself.
///
/// Runs without CubeCL's bounds checks, which made it 38% slower.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn gravity(
    pos: &[V4],
    vel: &mut [V4],
    from: u32,
    n: u32,
    size: f32,
    per: f32,
    shift: f32,
    kick: f32,
    low: f32,
    span: f32,
    #[comptime] sized: bool,
) {
    let i = from + ABSOLUTE_POS as u32;
    let lane = UNIT_POS;
    let mut own = 1.0f32;
    let mut tile = Shared::<[V4]>::new_slice(TILE as usize);
    let mut x = 0.0f32;
    let mut y = 0.0f32;
    let mut z = 0.0f32;
    if i < n {
        let p = pos[i as usize];
        x = p.extract(0usize);
        y = p.extract(1usize);
        z = p.extract(2usize);
        if comptime![sized] {
            own = own_radius(p.extract(3usize), low, span);
        }
    }
    let mut ax = 0.0f32;
    let mut ay = 0.0f32;
    let mut az = 0.0f32;
    for t in 0..n.div_ceil(TILE) {
        let first = t * TILE;
        if first + lane < n {
            let mut o = pos[(first + lane) as usize];
            if comptime![sized] {
                // The radius in place of the number.
                o.insert(3usize, own_radius(o.extract(3usize), low, span));
            }
            tile[lane as usize] = o;
        }
        sync_cube();
        let mut last = n - first;
        if last > TILE {
            last = TILE;
        }
        for k in 0..last {
            let o = tile[k as usize];
            let mut dx = x - o.extract(0usize);
            let mut dy = y - o.extract(1usize);
            let dz = z - o.extract(2usize);
            let turn = f32::round(dx * per);
            dx -= turn * size;
            dy += turn * shift;
            dy -= size * f32::round(dy * per);
            let mut r2 = dx * dx + dy * dy + dz * dz;
            if comptime![sized] {
                let touch = own + o.extract(3usize);
                r2 = f32::max(r2, touch * touch);
            } else if r2 < 4.0f32 {
                r2 = 4.0f32;
            }
            let inv = f32::inverse_sqrt(r2);
            let mut f = inv * inv * inv;
            if comptime![sized] {
                let b = o.extract(3usize);
                f *= b * b * b;
            }
            ax -= f * dx;
            ay -= f * dy;
            az -= f * dz;
        }
        sync_cube();
    }
    if i < n {
        let q = vel[i as usize];
        vel[i as usize] = v4(
            q.extract(0usize) + kick * ax,
            q.extract(1usize) + kick * ay,
            q.extract(2usize) + kick * az,
            0.0f32,
        );
    }
}

/// `sums[b]` = total of block `b` of `from`.
#[cube(launch)]
pub(crate) fn reduce(from: &[u32], sums: &mut [u32], len: u32) {
    let total = Shared::<[Atomic<u32>]>::new_slice(1usize);
    if UNIT_POS == 0u32 {
        total[0].store(0u32);
    }
    sync_cube();
    let first = ABSOLUTE_POS as u32 * EACH;
    let mut sum = 0u32;
    for k in 0..EACH {
        if first + k < len {
            sum += from[(first + k) as usize];
        }
    }
    total[0].fetch_add(sum);
    sync_cube();
    if UNIT_POS == 0u32 {
        sums[(first / BLOCK) as usize] = total[0].load();
    }
}

/// `into[k]` = total of `from` before `k`, given the totals before each block
/// in `base` (ignored unless `based`). Leaves `from` zero for the next step.
#[cube(launch)]
pub(crate) fn scan(
    from: &mut [u32],
    base: &[u32],
    into: &mut [u32],
    len: u32,
    #[comptime] based: bool,
) {
    let mut sh = Shared::<[u32]>::new_slice(CUBE as usize);
    let lane = UNIT_POS;
    let first = ABSOLUTE_POS as u32 * EACH;
    let mut sum = 0u32;
    for k in 0..EACH {
        if first + k < len {
            sum += from[(first + k) as usize];
        }
    }
    sh[lane as usize] = sum;
    sync_cube();
    // Each round adds the last total of the lower half to the upper half.
    for bit in 0..8u32 {
        if (lane >> bit) & 1u32 == 1u32 {
            let low = ((lane >> bit) << bit) - 1u32;
            sh[lane as usize] += sh[low as usize];
        }
        sync_cube();
    }
    let mut at = sh[lane as usize] - sum;
    if comptime![based] {
        at += base[(first / BLOCK) as usize];
    }
    for k in 0..EACH {
        if first + k < len {
            let c = from[(first + k) as usize];
            into[(first + k) as usize] = at;
            from[(first + k) as usize] = 0u32;
            at += c;
        }
    }
}

/// List the particles of each cell, in the order the atomics gave them.
#[cube(launch)]
fn scatter(place: &[u32], start: &[u32], list: &mut [u32], n: u32) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let c = place[(i * 2) as usize];
        list[(start[c as usize] + place[(i * 2 + 1) as usize]) as usize] = i;
    }
}

/// Move every particle to its cell, ordered inside the cell by its slot so far.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
fn reorder(
    place: &[u32],
    start: &[u32],
    list: &[u32],
    pos: &[V4],
    vel: &[V4],
    pos_to: &mut [V4],
    vel_to: &mut [V4],
    n: u32,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let c = place[(i * 2) as usize];
        let first = start[c as usize];
        let end = start[(c + 1) as usize];
        let mut to = first;
        for k in first..end {
            if list[k as usize] < i {
                to += 1u32;
            }
        }
        pos_to[to as usize] = pos[i as usize];
        vel_to[to as usize] = vel[i as usize];
    }
}

/// Resolve all contacts at once. `bounce` is (1 + restitution) / 2.
///
/// With `apart`, an approaching pair leaves at `push` times its overlap at
/// least, so that particles at rest on each other do not sink in.
///
/// With `measure`, `tally` gathers per slot this particle's half of the
/// outward flow of y momentum, its number of impulses and its deepest overlap.
/// With `listing`,
/// nothing moves: every touching pair is written to `found` instead, after a
/// count.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
fn contacts(
    pos: &[V4],
    vel: &[V4],
    start: &[u32],
    vel_to: &mut [V4],
    tally: &mut [f32],
    found: &[Atomic<u32>],
    n: u32,
    m: u32,
    size: f32,
    per: f32,
    shift: f32,
    bounce: f32,
    push: f32,
    room: u32,
    #[comptime] apart: bool,
    #[comptime] measure: bool,
    #[comptime] listing: bool,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let p = pos[i as usize];
        let x = p.extract(0usize);
        let y = p.extract(1usize);
        let z = p.extract(2usize);
        let q = vel[i as usize];
        let u = q.extract(0usize);
        let v = q.extract(1usize);
        let w = q.extract(2usize);
        let mut du = 0.0f32;
        let mut dv = 0.0f32;
        let mut dw = 0.0f32;
        let mut flow = 0.0f32;
        let mut hits = 0.0f32;
        let mut deep = 0.0f32;
        let cx = cell(x, per, m);
        for d in 0..3u32 {
            // The column of cells one in, the same, or one out. Past an edge it
            // is the far column, seen `turn` patches away.
            let mut col = cx + d;
            let mut turn = 0.0f32;
            if col == 0u32 {
                col = m;
                turn = 1.0f32;
            } else if col == m + 1u32 {
                col = 1u32;
                turn = -1.0f32;
            }
            col -= 1u32;
            let mut near = y - turn * shift;
            near -= size * f32::round(near * per);
            let cy = cell(near, per, m);
            // Cells cy-1 to cy+1 lie together in memory, unless they wrap.
            let row = col * m;
            let mut lo = cy;
            let mut hi = cy + 2u32;
            let mut extra = m;
            if cy == 0u32 {
                extra = m - 1u32;
            } else {
                lo = cy - 1u32;
            }
            if hi > m {
                hi = m;
                extra = 0u32;
            }
            for part in 0..2u32 {
                let mut j = 0u32;
                let mut end = 0u32;
                if part == 0u32 {
                    j = start[(row + lo) as usize];
                    end = start[(row + hi) as usize];
                } else if extra < m {
                    j = start[(row + extra) as usize];
                    end = start[(row + extra + 1u32) as usize];
                }
                while j < end {
                    let o = pos[j as usize];
                    let dx = x - o.extract(0usize) + turn * size;
                    let mut dy = y - o.extract(1usize) - turn * shift;
                    dy -= size * f32::round(dy * per);
                    let dz = z - o.extract(2usize);
                    let r2 = dx * dx + dy * dy + dz * dz;
                    if r2 < 4.0f32 && j != i {
                        if comptime![measure] {
                            let into = 2.0f32 - f32::sqrt(r2);
                            if into > deep {
                                deep = into;
                            }
                        }
                        if comptime![listing] {
                            let a = p.extract(3usize);
                            let b = o.extract(3usize);
                            if a < b {
                                let k = found[0].fetch_add(1u32);
                                if k < room {
                                    found[(1u32 + 2u32 * k) as usize].store(a as u32);
                                    found[(2u32 + 2u32 * k) as usize].store(b as u32);
                                }
                            }
                        } else if r2 > 0.0f32 {
                            let e = vel[j as usize];
                            let open = (u - e.extract(0usize)) * dx
                                + (v - e.extract(1usize) - 1.5f32 * dx) * dy
                                + (w - e.extract(2usize)) * dz;
                            if open < 0.0f32 {
                                let mut give = 0.0f32 - bounce * open / r2;
                                if comptime![apart] {
                                    // Half of (parting speed - opening speed), over r.
                                    let r = f32::sqrt(r2);
                                    let least = 0.5f32 * (push * (2.0f32 - r) - open / r) / r;
                                    if least > give {
                                        give = least;
                                    }
                                }
                                du += give * dx;
                                dv += give * dy;
                                dw += give * dz;
                                if comptime![measure] {
                                    flow += 0.5f32 * give * dx * dy;
                                    hits += 1.0f32;
                                }
                            }
                        }
                    }
                    j += 1u32;
                }
            }
        }
        if comptime![!listing] {
            vel_to[i as usize] = v4(u + du, v + dv, w + dw, 0.0f32);
            if comptime![measure] {
                let t = (i * 4) as usize;
                tally[t] += flow;
                tally[t + 1] += hits;
                if deep > tally[t + 2] {
                    tally[t + 2] = deep;
                }
            }
        }
    }
}

/// For drawing only: where every particle is `dt` after the last step, the cell
/// it was sorted into, and where in memory the particle with each number is.
/// This is [`drift`] without the edges, so at the end of the step a particle is
/// where the step itself takes it. Gravity's kick in the middle of a step is
/// left out, which is a gap of about 0.001 radii.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
fn between(
    pos: &[V4],
    vel: &[V4],
    shown: &mut [V4],
    cells: &mut [u32],
    slots: &mut [u32],
    n: u32,
    m: u32,
    dt: f32,
    s: f32,
    c1: f32,
    per: f32,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let p = pos[i as usize];
        let q = vel[i as usize];
        let x = p.extract(0usize);
        let y = p.extract(1usize);
        let z = p.extract(2usize);
        let u = q.extract(0usize);
        let v = q.extract(1usize);
        let w = q.extract(2usize);
        let centre = x + 2.0f32 * v;
        shown[i as usize] = v4(
            x + 2.0f32 * v * c1 + u * s,
            y - 1.5f32 * centre * dt + 4.0f32 * v * s - 2.0f32 * u * c1,
            z - z * c1 + w * s,
            p.extract(3usize),
        );
        cells[i as usize] = cell(x, per, m) * m + cell(y, per, m);
        let number = p.extract(3usize) as u32;
        slots[number as usize] = i;
    }
}

/// What one particle adds to the map of [`cover`], spread over four squares.
const UNITS: f32 = 256.0;

/// For drawing only: count particles, by the area they cover, on a square grid that wraps with the patch,
/// `m` squares a side. Its columns lean with the sliding edge: a particle at
/// (x, y) is at (x, y + x `shift` / size), in parts of the side.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
fn cover(
    shown: &[V4],
    counts: &[Atomic<u32>],
    n: u32,
    m: u32,
    per: f32,
    lean: f32,
    low: f32,
    span: f32,
    #[comptime] sized: bool,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let p = shown[i as usize];
        let x = p.extract(0usize) * per;
        let y = p.extract(1usize) * per + x * lean;
        let nodes = f32::cast_from(m);
        let a = (x - f32::floor(x)) * nodes + nodes - 0.5f32;
        let b = (y - f32::floor(y)) * nodes + nodes - 0.5f32;
        let (fa, fb) = (f32::floor(a), f32::floor(b));
        let (ta, tb) = (a - fa, b - fb);
        let mut units = UNITS.runtime();
        if comptime![sized] {
            // By the area of its disc.
            let own = own_radius(p.extract(3usize), low, span);
            units *= own * own;
        }
        for k in 0..4u32 {
            let (da, db) = (k & 1u32, k / 2u32);
            let mut wa = 1.0f32 - ta;
            if da == 1u32 {
                wa = ta;
            }
            let mut wb = 1.0f32 - tb;
            if db == 1u32 {
                wb = tb;
            }
            let row = (fa as u32 + da) & (m - 1u32);
            let at = row * m + ((fb as u32 + db) & (m - 1u32));
            counts[at as usize].fetch_add((wa * wb * units + 0.5f32) as u32);
        }
    }
}

/// Counts become optical depths, `depth` for each unit, at the start of `map`.
/// Leaves the counts zero.
#[cube(launch)]
fn cover_depth(counts: &mut [u32], map: &mut [f32], len: u32, depth: f32) {
    let i = ABSOLUTE_POS as u32;
    if i < len {
        map[i as usize] = f32::cast_from(counts[i as usize]) * depth;
        counts[i as usize] = 0u32;
    }
}

/// The next coarser level of the map, `m` squares a side from entry `to` on:
/// means of four squares of the level that starts at `from`.
#[cube(launch)]
fn cover_level(map: &mut [f32], from: u32, to: u32, m: u32) {
    let i = ABSOLUTE_POS as u32;
    if i < m * m {
        let (row, line) = (i / m, i % m);
        let first = from + row * 4u32 * m + line * 2u32;
        let next = first + 2u32 * m;
        let sum = map[first as usize]
            + map[(first + 1u32) as usize]
            + map[next as usize]
            + map[(next + 1u32) as usize];
        map[(to + i) as usize] = 0.25f32 * sum;
    }
}

/// For drawing only: lists of the pieces larger than `least`, one for each square
/// of a coarse grid, `m` squares a side. `lists` starts with `m`, then has the first
/// piece of each square and then the next one after each piece, all of them as
/// place plus 1, or 0 for none.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
fn list_large(
    shown: &[V4],
    lists: &[Atomic<u32>],
    n: u32,
    m: u32,
    per: f32,
    shift: f32,
    least: f32,
    low: f32,
    span: f32,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let p = shown[i as usize];
        if own_radius(p.extract(3usize), low, span) > least {
            // What went over an edge is in the patch from the other side.
            let x = p.extract(0usize) * per;
            let k = f32::floor(x + 0.5f32);
            let y = (p.extract(1usize) + k * shift) * per;
            let y = y - f32::floor(y + 0.5f32);
            let at = cell(x - k, 1.0f32, m) * m + cell(y, 1.0f32, m);
            let next = lists[(1u32 + at) as usize].exchange(i + 1u32);
            lists[(1u32 + m * m + i) as usize].store(next);
        }
    }
}

/// How densely particles lie, seen from above, for what is too far away to see
/// single ones.
#[derive(Clone)]
pub struct Cover {
    /// Optical depths, f32: `side`² of the finest level, then a quarter as many
    /// of each coarser one, down to 2 a side. Rows are along y.
    pub map: Handle,
    pub side: u32,
}

impl Cover {
    /// Squares along the finest level for a patch `size` wide: two to four
    /// particle radii each.
    fn side(size: f64) -> u32 {
        ((size / 4.0).max(2.0) as u32).next_power_of_two().min(4096)
    }

    /// Entries of all levels.
    pub fn len(side: u32) -> usize {
        let levels = (1..=side.ilog2()).map(|k| 1usize << (2 * k));
        levels.sum()
    }
}

/// Buffers to draw a patch from ([`Patch::shown`]). Particles are in the order
/// of their cells.
#[derive(Clone)]
pub struct Shown {
    /// Position and number of each particle: 4 f32.
    pub pos: Handle,
    /// Cell of each particle at the last step, column (x) times `m` plus row.
    pub cells: Handle,
    /// Place in these buffers of the particle with each number.
    pub slots: Handle,
    /// First particle of each cell, and the end of the last: `m`² + 1 u32.
    pub start: Handle,
    pub cover: Cover,
    /// The large ones among pieces of many sizes, by where they are, and how many
    /// u32 that takes: see `list_large`.
    pub large: Option<(Handle, usize)>,
    pub boulder: Option<ShownBoulder>,
    /// Cells along one side.
    pub m: u32,
    /// How far the next patch outward has slid back, at the moment shown and
    /// at the last step.
    pub shift: f64,
    pub step_shift: f64,
    /// How many whole patches it had slid back before that.
    pub turns: i64,
}

/// See [`Shown::columns`].
#[cube(launch)]
fn columns(start: &[u32], of: &[u32], draws: &mut [u32], m: u32, count: u32) {
    let k = ABSOLUTE_POS as u32;
    if k < count {
        let first = start[(of[(3 * k) as usize] * m) as usize];
        let end = start[(of[(3 * k + 1) as usize] * m) as usize];
        draws[(4 * k) as usize] = 3u32;
        draws[(4 * k + 1) as usize] = end - first;
        draws[(4 * k + 2) as usize] = 0u32;
        draws[(4 * k + 3) as usize] = of[(3 * k + 2) as usize] + first;
    }
}

impl Shown {
    /// How to draw only the particles in some columns of cells, which lie next to
    /// each other in memory: for each of `of`, which is the first column, the one
    /// after the last and a number, the arguments of an indirect draw. It has
    /// three corners and one instance for each particle, counted from that number
    /// plus the particle's place.
    pub fn columns(&self, client: &Client, of: &[[u32; 3]]) -> Handle {
        assert!(of.iter().all(|c| c[0] < c[1] && c[1] <= self.m));
        let (m, count) = (self.m, of.len());
        let draws = client.empty(16 * count);
        let list = upload_u32(client, of.as_flattened());
        columns::launch(
            client,
            Patch::cubes(count),
            CubeDim::new_1d(CUBE),
            arg(&self.start, (m * m + 1) as usize),
            arg(&list, 3 * count),
            arg(&draws, 4 * count),
            m,
            count as u32,
        );
        draws
    }
}

/// Positions and velocities.
pub type Start = (Vec<[f32; 3]>, Vec<[f32; 3]>);

/// `n` particles to start from, spread evenly over a square of side `size`
/// without overlaps: positions and velocities for [`Patch::new`]. With gravity
/// they move just fast enough not to clump at once, as in the CPU model. The
/// layer is thick enough to leave room at any depth up to 2.
pub fn scatter_start(n: usize, size: f64, hill: f64, seed: u64) -> Start {
    scatter_watched(n, size, hill, seed, &Progress::default()).expect("nobody stops it")
}

/// [`scatter_start`], saying how far it is. 2 million take about a second.
pub fn scatter_watched(
    n: usize,
    size: f64,
    hill: f64,
    seed: u64,
    progress: &Progress,
) -> Result<Start, Stopped> {
    scatter_sized(n, size, hill, None, seed, progress)
}

/// [`scatter_watched`] for pieces of these sizes, or equal ones.
pub fn scatter_sized(
    n: usize,
    size: f64,
    hill: f64,
    sizes: Option<Sizes>,
    seed: u64,
    progress: &Progress,
) -> Result<Start, Stopped> {
    /// Particles between two looks at `progress`.
    const LOOK: usize = 4096;
    /// No particle.
    const NONE: u32 = u32::MAX;
    progress.start(n as u64);
    let mut rng = Rng::new(seed);
    let tau = n as f64 * PI / (size * size);
    // Near Toomre's Q = 2: 3.36 G times the mass per area, over the rate.
    let mass = sizes.map_or(1.0, |s| s.mass());
    let speed = match hill {
        0.0 => 1.0,
        _ => (2.0 * 3.36 * 12.0 * hill.powi(3) * tau * mass / PI).max(1.0),
    };
    let height = speed.max(2.7 * tau);
    let mut normal = {
        let mut rng = Rng::new(!seed);
        move || (-2.0 * rng.uniform_open0().ln()).sqrt() * (TAU * rng.uniform()).cos()
    };
    let largest = sizes.map_or(1.0, |s| s.most());
    let m = (size / (2.0 * largest)).floor().max(1.0) as usize;
    let place = |q: f64| (((q / size + 0.5) * m as f64) as usize).min(m - 1);
    // The last particle put into each cell, and the one put there before each.
    let mut last = vec![NONE; m * m];
    let mut before: Vec<u32> = Vec::with_capacity(n);
    let mut pos: Vec<[f32; 3]> = Vec::with_capacity(n);
    // The edges wrap without a slide: at the start the shift is zero.
    let near = |a: f32, b: f32| {
        let d = (a - b) as f64;
        d - size * (d / size).round()
    };
    // The large ones first, while there is room for them.
    let mut order: Vec<u32> = (0..n as u32).collect();
    let own = |i: u32| sizes.map_or(1.0, |s| s.radius(i));
    if sizes.is_some() {
        order.sort_by(|&a, &b| own(b).total_cmp(&own(a)));
    }
    let radii: Vec<f64> = match sizes {
        Some(_) => order.iter().map(|&i| own(i)).collect(),
        None => Vec::new(),
    };
    let radius = |k: usize| radii.get(k).copied().unwrap_or(1.0);
    for i in 0..n {
        if i % LOOK == 0 {
            progress.go_on()?;
            progress.add(LOOK as u64);
        }
        let mine = radius(i);
        let mut p = [0.0; 3];
        for _ in 0..200 {
            p = [
                ((rng.uniform() - 0.5) * size) as f32,
                ((rng.uniform() - 0.5) * size) as f32,
                (height * normal()) as f32,
            ];
            let (a, b) = (place(p[0] as f64), place(p[1] as f64));
            let hit = (0..9).any(|k| {
                let c = (a + m + k / 3 - 1) % m * m + (b + m + k % 3 - 1) % m;
                let mut j = last[c];
                while j != NONE {
                    let o = pos[j as usize];
                    let (dx, dy) = (near(p[0], o[0]), near(p[1], o[1]));
                    let apart = (mine + radius(j as usize)).powi(2);
                    if dx * dx + dy * dy + ((p[2] - o[2]) as f64).powi(2) < apart {
                        return true;
                    }
                    j = before[j as usize];
                }
                false
            });
            if !hit {
                break;
            }
        }
        let cell = place(p[0] as f64) * m + place(p[1] as f64);
        before.push(last[cell]);
        last[cell] = i as u32;
        pos.push(p);
    }
    if sizes.is_some() {
        let placed = pos.clone();
        for (&i, p) in order.iter().zip(placed) {
            pos[i as usize] = p;
        }
    }
    let vel = (0..n)
        .map(|_| {
            let (u, v, w) = (speed * normal(), 0.5 * speed * normal(), height * normal());
            [u as f32, v as f32, w as f32]
        })
        .collect();
    Ok((pos, vel))
}

/// What a patch is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setup {
    /// Side of the square, in particle radii.
    pub size: f64,
    /// Steps per orbit.
    pub steps: u32,
    /// Speed kept in a head-on collision, 0 to 1.
    pub restitution: f64,
    /// Add up momentum flow and impulses in every step, for [`Patch::tally`].
    pub measure: bool,
    /// Hill radius of a pair over the sum of its radii. 0 is no gravity.
    pub hill: f64,
    /// Whether particles bounce off each other.
    pub contacts: bool,
    /// Least speed at which a colliding pair parts, per unit of overlap.
    pub push: f64,
}

/// What happened since the last [`Patch::tally`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tally {
    /// Outward flow of y momentum through contacts.
    pub flow: f64,
    /// Pair impulses.
    pub hits: f64,
    /// The deepest overlap of any pair.
    pub deepest: f64,
}

/// Send `data` to the device in pieces and wait for each, so that a running
/// patch can use the device in between.
fn send(client: &Client, data: &[f32]) -> Handle {
    const PIECE: usize = 2 << 20;
    let bytes = f32::as_bytes(data);
    let all = client.empty(bytes.len());
    for (k, piece) in bytes.chunks(PIECE).enumerate() {
        let from = k * PIECE;
        let rest = bytes.len() - from - piece.len();
        let there = all.clone().offset_start(from as u64);
        let piece = Bytes::from_bytes_vec(piece.to_vec());
        client.write(&there.offset_end(rest as u64), piece);
        client.flush().expect("flush");
    }
    all
}

/// Side of the square that gives `n` particles the optical depth `tau`.
pub fn side(n: usize, tau: f64) -> f64 {
    (n as f64 * std::f64::consts::PI / tau).sqrt()
}

#[derive(Clone, Debug, PartialEq)]
pub struct PatchError(pub String);

impl std::fmt::Display for PatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PatchError {}

/// Positions with each particle's number, and velocities, in memory order.
#[derive(Clone, Debug, PartialEq)]
pub struct Bodies {
    pub pos: Vec<[f32; 4]>,
    pub vel: Vec<[f32; 4]>,
}

impl Bodies {
    /// The same bodies in the order they were given to [`Patch::new`].
    pub fn by_number(&self) -> Bodies {
        let mut order: Vec<usize> = (0..self.pos.len()).collect();
        order.sort_by_key(|&k| self.pos[k][3] as u32);
        Bodies {
            pos: order.iter().map(|&k| self.pos[k]).collect(),
            vel: order.iter().map(|&k| self.vel[k]).collect(),
        }
    }
}

/// How particles pull on each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gravity {
    Off,
    /// Every particle on every other one.
    Pairs,
    /// Near ones on each other, the rest through a mesh of this shape.
    Mesh(Shape),
}

/// What a step does, one after the other.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pass {
    /// Half of the motion, and whether particles are sorted after it.
    Half(bool),
    Sums,
    Place,
    Reorder,
    /// The pull between all pairs.
    Pairs,
    /// One of [`PARTS`] of the pull on a mesh.
    Mesh(usize),
    /// The rest of the motion, or all of it without gravity.
    Move,
    Contacts,
    /// Motion with a boulder, from one part of the step to another, in parts
    /// `of` which there are, and whether particles are sorted after it.
    Travel {
        from: u32,
        to: u32,
        of: u32,
        sort: bool,
    },
    /// Hand the particles as the contacts left them to the mesh.
    Settled,
}

impl Pass {
    /// Its place in [`PASSES`].
    fn index(self) -> usize {
        match self {
            Pass::Half(_) => 0,
            Pass::Pairs | Pass::Mesh(_) => 1,
            Pass::Move => 2,
            Pass::Sums => 3,
            Pass::Place => 4,
            Pass::Reorder => 5,
            Pass::Contacts => 6,
            Pass::Travel { sort: true, .. } => 2,
            Pass::Travel { .. } | Pass::Settled => 0,
        }
    }

    /// The passes of a step.
    fn all(gravity: Gravity, contacts: bool) -> Vec<Pass> {
        let sort = [Pass::Sums, Pass::Place, Pass::Reorder];
        let mut all = Vec::new();
        match gravity {
            Gravity::Off => {}
            Gravity::Pairs => all.extend([Pass::Half(false), Pass::Pairs]),
            Gravity::Mesh(_) => {
                all.push(Pass::Half(true));
                all.extend(sort);
                all.extend((0..PARTS.len()).map(Pass::Mesh));
            }
        }
        all.push(Pass::Move);
        if contacts {
            all.extend(sort);
            all.push(Pass::Contacts);
        }
        all
    }

    /// The passes of a step with a boulder: `each` moves, each with contacts, and
    /// the pull in the middle. That is between two moves, or in the middle of
    /// one, as without a boulder. For a mesh that takes one more sort, so with
    /// three moves or more it pulls before that move and not in its middle. The
    /// pulls are a step apart all the same.
    fn with_boulder(gravity: Gravity, each: u32) -> Vec<Pass> {
        let sort = [Pass::Sums, Pass::Place, Pass::Reorder];
        let travel = |from: u32, to: u32, sort: bool| Pass::Travel {
            from,
            to,
            of: 2 * each,
            sort,
        };
        let mut all = Vec::new();
        let go = |all: &mut Vec<Pass>, from: u32, to: u32| {
            all.push(travel(from, to, true));
            all.extend(sort);
            all.push(Pass::Contacts);
        };
        let half = each / 2;
        let meshed = matches!(gravity, Gravity::Mesh(_));
        let within = each % 2 == 1 && !(meshed && each > 1);
        if gravity == Gravity::Off {
            (0..each).for_each(|k| go(&mut all, 2 * k, 2 * k + 2));
            return all;
        }
        (0..half).for_each(|k| go(&mut all, 2 * k, 2 * k + 2));
        if within {
            all.push(travel(2 * half, each, meshed));
        }
        match gravity {
            Gravity::Mesh(_) if within => all.extend(sort),
            Gravity::Mesh(_) => all.push(Pass::Settled),
            _ => all.push(Pass::Pairs),
        }
        if meshed {
            all.extend((0..PARTS.len()).map(Pass::Mesh));
        }
        let mut from = half;
        if within {
            go(&mut all, each, 2 * half + 2);
            from += 1;
        }
        (from..each).for_each(|k| go(&mut all, 2 * k, 2 * k + 2));
        all
    }

    /// Milliseconds on an RTX 5060 Ti, about, for `n` particles in a patch
    /// `size` wide.
    fn cost(self, n: usize, size: f64, gravity: Gravity) -> f64 {
        let millions = n as f64 * 1e-6;
        let cost = match self {
            Pass::Pairs => (n as f64).powi(2) / 3.5e8,
            Pass::Mesh(k) => match gravity {
                Gravity::Mesh(shape) => shape.costs(size, n)[k],
                _ => 0.0,
            },
            Pass::Half(_) | Pass::Move => 0.15 * millions,
            Pass::Sums => 0.08 * millions,
            Pass::Place => 0.1 * millions,
            Pass::Reorder => 0.17 * millions,
            Pass::Contacts => 0.22 * millions,
            Pass::Travel { .. } => 0.2 * millions,
            Pass::Settled => 0.0,
        };
        // A pass over almost nothing still takes some time.
        cost + 0.002
    }
}

/// About how many milliseconds a step takes on an RTX 5060 Ti, for `n`
/// particles in a patch `size` wide.
pub fn step_ms(n: usize, size: f64, gravity: Gravity) -> f64 {
    let passes = Pass::all(gravity, true).into_iter();
    passes.map(|p| p.cost(n, size, gravity)).sum()
}

/// A step that is done piece by piece.
struct UnderWay {
    /// Its passes, and into how many pieces each is cut.
    passes: Vec<(Pass, u32)>,
    /// The pass that is on, and its next piece.
    pass: usize,
    piece: u32,
    /// The patch before the step, to draw it: positions, velocities, first
    /// particle of each cell, and the shift.
    before: [Handle; 3],
    shift: f64,
    /// The boulder before the step.
    boulder: Option<Handle>,
    /// Settings for the next step.
    then: Setup,
    then_moves: Moves,
}

pub struct Patch {
    setup: Setup,
    /// Of its pieces, or `None` if all have radius 1.
    sizes: Option<Sizes>,
    n: usize,
    /// Cells along one side.
    m: u32,
    step: u64,
    /// Parts of a step done since, [`PARTS_OF_STEP`] to one. Only with a boulder.
    parts: u32,
    shift: f64,
    pos: Handle,
    pos_other: Handle,
    vel: Handle,
    vel_other: Handle,
    count: Handle,
    start: Handle,
    /// Block totals and the totals before each block, and the same one level up.
    sums: [Handle; 2],
    bases: [Handle; 2],
    place: Handle,
    list: Handle,
    tally: Handle,
    /// Made by the first [`Patch::shown`]: for [`between`], and the counts and
    /// the map of [`Cover`].
    drawn: Option<([Handle; 3], [Handle; 2])>,
    /// [`Shown::large`].
    large: Option<Handle>,
    /// Gravity goes over it if there is one.
    mesh: Option<Mesh>,
    under_way: Option<UnderWay>,
    most_pieces: u32,
    /// Room for [`UnderWay::before`], once it was needed.
    spare: Option<[Handle; 3]>,
    boulder: Option<Body>,
    moves: Moves,
    /// Where the boulder is drawn, once there was one.
    ball: Option<Handle>,
    /// A boulder that is not in the ring yet ([`Self::show_boulder`]).
    preview: Option<Boulder>,
}

impl Patch {
    /// Positions outside the square are wrapped on the first step.
    pub fn new(
        client: &Client,
        setup: Setup,
        pos: &[[f32; 3]],
        vel: &[[f32; 3]],
    ) -> Result<Self, PatchError> {
        Self::with_sizes(client, setup, None, pos, vel)
    }

    /// A patch of pieces of these sizes. Lengths, also in `setup`, are in root mean
    /// square radii.
    pub fn with_sizes(
        client: &Client,
        setup: Setup,
        sizes: Option<Sizes>,
        pos: &[[f32; 3]],
        vel: &[[f32; 3]],
    ) -> Result<Self, PatchError> {
        let n = pos.len();
        let refuse = |why: &str| Err(PatchError(why.into()));
        if n == 0 || n > MOST || vel.len() != n {
            return refuse("a patch takes 1 to 16,777,216 particles, each with a velocity");
        }
        // Three cells are the fewest whose neighbours are all different.
        let m = (setup.size / Self::cell(sizes)).floor();
        if !(3.0..=16384.0).contains(&m) {
            return refuse("the patch must be 6.006 to 32,768 particle radii wide");
        }
        // The two largest must not touch both ways around.
        if sizes.is_some_and(|s| setup.size < 5.0 * s.most() + 2.0 * Self::cell(sizes)) {
            return refuse("the patch is too small for its largest pieces");
        }
        if setup.steps == 0 || !(0.0..=1.0).contains(&setup.restitution) {
            return refuse("steps per orbit must be positive and restitution 0 to 1");
        }
        if !(0.0..=10.0).contains(&setup.hill) || !(0.0..=1000.0).contains(&setup.push) {
            return refuse("the Hill ratio must be 0 to 10 and the push 0 to 1000");
        }
        if !pos.iter().chain(vel).flatten().all(|q| q.is_finite()) {
            return refuse("positions and velocities must be finite");
        }
        let m = m as u32;
        let entries = (m * m + 1) as usize;
        let blocks = entries.div_ceil(BLOCK as usize);
        let tops = blocks.div_ceil(BLOCK as usize);
        let packed: Vec<f32> = pos
            .iter()
            .enumerate()
            .flat_map(|(i, p)| [p[0], p[1], p[2], i as f32])
            .collect();
        let speeds: Vec<f32> = vel.iter().flat_map(|v| [v[0], v[1], v[2], 0.0]).collect();
        let words = |k: usize| client.empty(k * 4);
        let count = words(entries);
        crate::compact::fill(client, &count, 0, entries, 0);
        Ok(Self {
            setup,
            sizes,
            n,
            m,
            step: 0,
            parts: 0,
            shift: 0.0,
            pos: send(client, &packed),
            pos_other: words(n * 4),
            vel: send(client, &speeds),
            vel_other: words(n * 4),
            count,
            start: words(entries),
            sums: [words(blocks), words(tops)],
            bases: [words(blocks), words(tops)],
            place: words(n * 2),
            list: words(n),
            tally: upload_f32(
                client,
                &vec![0.0; if setup.measure { n * TALLY } else { TALLY }],
            ),
            drawn: None,
            large: None,
            mesh: None,
            under_way: None,
            most_pieces: u32::MAX,
            spare: None,
            boulder: None,
            moves: Moves::default(),
            ball: None,
            preview: None,
        })
    }

    /// Device bytes that `n` particles in a patch `size` wide take, with a mesh
    /// of this shape, drawing and steps in pieces included.
    pub fn bytes(n: usize, size: f64, sizes: Option<Sizes>, mesh: Option<Shape>) -> u64 {
        let cells = (size / Self::cell(sizes)).floor().powi(2) as u64;
        // Four and two copies of positions and velocities, two and one words
        // to sort by, and six for drawing.
        let drawn = 4 * Cover::len(2 * Cover::side(size)) as u64;
        n as u64 * (4 * 16 + 2 * 16 + 3 * 4 + 6 * 4)
            + 3 * 4 * cells
            + drawn
            + sizes.map_or(0, |s| {
                4 * (n as u64 + ((size / (1.1 * s.most())).powi(2) as u64).max(16) + 1)
            })
            + mesh.map_or(0, |m| m.bytes() as u64)
    }

    /// Put gravity on a mesh of this shape from the next step on, instead of
    /// adding up all pairs, or go back to that (docs/RING-PATCH-MESH.md).
    pub fn use_mesh(&mut self, client: &Client, shape: Option<Shape>) {
        self.assert_whole();
        self.mesh = None;
        self.mesh = shape.map(|s| Mesh::with_sizes(client, self.setup.size, s, self.sizes));
    }

    /// How wide cells are at least.
    fn cell(sizes: Option<Sizes>) -> f64 {
        sizes.map_or(CELL, |s| FINE_CELL * s.least())
    }

    pub fn sizes(&self) -> Option<Sizes> {
        self.sizes
    }

    /// [`Sizes::law`], or zeros that nobody reads.
    fn law(&self) -> [f32; 2] {
        self.sizes.map_or([0.0; 2], |s| s.law())
    }

    pub fn mesh(&self) -> Option<&Mesh> {
        self.mesh.as_ref()
    }

    pub fn len(&self) -> usize {
        self.n
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    pub fn setup(&self) -> &Setup {
        &self.setup
    }

    /// Change the strength of gravity (0 is off), the bounciness and the push
    /// from the next step on.
    pub fn change(&mut self, hill: f64, restitution: f64, push: f64) {
        assert!((0.0..=10.0).contains(&hill) && (0.0..=1000.0).contains(&push));
        assert!((0.0..=1.0).contains(&restitution));
        let setup = Setup {
            hill,
            restitution,
            push,
            ..self.setup
        };
        match &mut self.under_way {
            Some(u) => u.then = setup,
            None => self.setup = setup,
        }
    }

    pub fn steps_done(&self) -> u64 {
        self.step
    }

    /// The time of the last step, in steps of the usual length.
    pub fn now(&self) -> f64 {
        self.step as f64 + f64::from(self.parts) / f64::from(PARTS_OF_STEP)
    }

    /// Length of the next step, in steps of the usual length.
    pub fn stride(&self) -> f64 {
        1.0 / f64::from(self.moves.shorter)
    }

    /// A step has been done.
    fn count_step(&mut self) {
        let parts = self.parts + PARTS_OF_STEP / self.moves.shorter;
        self.step += u64::from(parts / PARTS_OF_STEP);
        self.parts = parts % PARTS_OF_STEP;
    }

    /// How far the next patch outward has slid back, in [0, size).
    pub fn shift(&self) -> f32 {
        self.shift as f32
    }

    /// Length of one step in units of 1/(orbital rate).
    pub fn dt(&self) -> f64 {
        TAU / self.setup.steps as f64
    }

    fn entries(&self) -> usize {
        (self.m * self.m + 1) as usize
    }

    fn cubes(count: usize) -> CubeCount {
        CubeCount::Static((count as u32).div_ceil(CUBE), 1, 1)
    }

    fn pass_drift(&self, client: &Client, dt: f64, sort: bool) {
        let n = self.n;
        drift::launch(
            client,
            Self::cubes(n),
            CubeDim::new_1d(CUBE),
            arg(&self.pos, n),
            arg(&self.vel, n),
            arg(&self.count, self.entries()),
            arg(&self.place, n * 2),
            n as u32,
            self.m,
            dt as f32,
            dt.sin() as f32,
            (2.0 * (0.5 * dt).sin().powi(2)) as f32,
            self.setup.size as f32,
            (1.0 / self.setup.size) as f32,
            self.shift as f32,
            sort,
        );
    }

    fn pass_gravity(&self, client: &Client, vel: &Handle, kick: f64, piece: Piece) {
        let n = self.n;
        piece.of_threads(n, TILE, |cubes, from| {
            // SAFETY: `pos` and `vel` hold `n` particles, and the kernel reads
            // and writes them only below `n`. `lane` and `k` stay below TILE,
            // the length of the shared tile. Every loop ends.
            #[allow(unsafe_code)]
            unsafe {
                gravity::launch_unchecked(
                    client,
                    cubes,
                    CubeDim::new_1d(TILE),
                    arg(&self.pos, n),
                    arg(vel, n),
                    from,
                    n as u32,
                    self.setup.size as f32,
                    (1.0 / self.setup.size) as f32,
                    self.shift as f32,
                    kick as f32,
                    self.law()[0],
                    self.law()[1],
                    self.sizes.is_some(),
                );
            }
        });
    }

    fn sum_blocks(&self, client: &Client, from: &Handle, to: &Handle, len: usize) {
        let blocks = len.div_ceil(BLOCK as usize);
        reduce::launch(
            client,
            CubeCount::Static(blocks as u32, 1, 1),
            CubeDim::new_1d(CUBE),
            arg(from, len),
            arg(to, blocks),
            len as u32,
        );
    }

    fn sum_before(
        &self,
        client: &Client,
        from: &Handle,
        base: Option<&Handle>,
        to: &Handle,
        len: usize,
    ) {
        let blocks = len.div_ceil(BLOCK as usize);
        scan::launch(
            client,
            CubeCount::Static(blocks as u32, 1, 1),
            CubeDim::new_1d(CUBE),
            arg(from, len),
            // Without a base, any buffer that is not written here.
            arg(base.unwrap_or(&self.list), base.map_or(1, |_| blocks)),
            arg(to, len),
            len as u32,
            base.is_some(),
        );
    }

    fn pass_sums(&self, client: &Client) {
        let entries = self.entries();
        let blocks = entries.div_ceil(BLOCK as usize);
        self.sum_blocks(client, &self.count, &self.sums[0], entries);
        if blocks > BLOCK as usize {
            self.sum_blocks(client, &self.sums[0], &self.sums[1], blocks);
            let tops = blocks.div_ceil(BLOCK as usize);
            // At most 16,384² cells, so 257 tops: one block.
            self.sum_before(client, &self.sums[1], None, &self.bases[1], tops);
            let base = Some(&self.bases[1]);
            self.sum_before(client, &self.sums[0], base, &self.bases[0], blocks);
        } else {
            self.sum_before(client, &self.sums[0], None, &self.bases[0], blocks);
        }
        self.sum_before(
            client,
            &self.count,
            Some(&self.bases[0]),
            &self.start,
            entries,
        );
    }

    fn pass_scatter(&self, client: &Client) {
        let n = self.n;
        scatter::launch(
            client,
            Self::cubes(n),
            CubeDim::new_1d(CUBE),
            arg(&self.place, n * 2),
            arg(&self.start, self.entries()),
            arg(&self.list, n),
            n as u32,
        );
    }

    fn pass_reorder(&self, client: &Client) {
        let n = self.n;
        reorder::launch(
            client,
            Self::cubes(n),
            CubeDim::new_1d(CUBE),
            arg(&self.place, n * 2),
            arg(&self.start, self.entries()),
            arg(&self.list, n),
            arg(&self.pos, n),
            arg(&self.vel, n),
            arg(&self.pos_other, n),
            arg(&self.vel_other, n),
            n as u32,
        );
    }

    fn pass_contacts(&self, client: &Client, found: Option<(&Handle, usize)>) {
        let n = self.n;
        let measure = self.setup.measure;
        // Without a list, any buffer that is not written here fills its place.
        let (found_to, words) = found.unwrap_or((&self.place, 1));
        if let Some(sizes) = self.sizes {
            let [low, span] = sizes.law();
            sizes::contacts::launch(
                client,
                Self::cubes(n),
                CubeDim::new_1d(CUBE),
                arg(&self.pos_other, n),
                arg(&self.vel_other, n),
                arg(&self.start, self.entries()),
                arg(&self.vel, n),
                arg(&self.tally, if measure { n * TALLY } else { TALLY }),
                arg(found_to, words),
                n as u32,
                self.m,
                self.setup.size as f32,
                (1.0 / self.setup.size) as f32,
                self.shift as f32,
                self.setup.restitution as f32,
                self.setup.push as f32,
                (words / 2) as u32,
                low,
                span,
                // A little more than the largest, for rounding of the edges of
                // cells.
                (sizes.most() + 0.002) as f32,
                measure && found.is_none(),
                found.is_some(),
            );
            return;
        }
        contacts::launch(
            client,
            Self::cubes(n),
            CubeDim::new_1d(CUBE),
            arg(&self.pos_other, n),
            arg(&self.vel_other, n),
            arg(&self.start, self.entries()),
            arg(&self.vel, n),
            arg(&self.tally, if measure { n * TALLY } else { TALLY }),
            arg(found_to, words),
            n as u32,
            self.m,
            self.setup.size as f32,
            (1.0 / self.setup.size) as f32,
            self.shift as f32,
            (0.5 * (1.0 + self.setup.restitution)) as f32,
            self.setup.push as f32,
            (words / 2) as u32,
            self.setup.push > 0.0,
            measure && found.is_none(),
            found.is_some(),
        );
    }

    /// How far the edges have slid `steps` usual steps from now.
    fn slid(&self, steps: f64) -> f64 {
        let slid = 1.5 * self.setup.size * ((self.now() + steps) * self.dt());
        slid.rem_euclid(self.setup.size)
    }

    fn slide(&mut self, steps: f64) {
        self.shift = self.slid(steps);
    }

    /// The sorted copy becomes the state. `vel` was written by the contacts.
    fn finish(&mut self) {
        std::mem::swap(&mut self.pos, &mut self.pos_other);
    }

    /// The particles as [`Self::pass_reorder`] left them.
    fn sorted<'a>(&'a self, vel: &'a Handle) -> Sorted<'a> {
        Sorted {
            pos: &self.pos_other,
            vel,
            start: &self.start,
            n: self.n,
            cells: self.m,
        }
    }

    /// The sorted copies become the state.
    fn keep_sorted(&mut self) {
        self.finish();
        std::mem::swap(&mut self.vel, &mut self.vel_other);
    }

    /// What a step does with the present settings.
    fn passes(&self) -> Vec<Pass> {
        self.passes_with(self.moves.each)
    }

    /// And if a boulder moved so often in it.
    fn passes_with(&self, each: u32) -> Vec<Pass> {
        match self.boulder {
            Some(_) => Pass::with_boulder(self.gravity(), each),
            None => Pass::all(self.gravity(), self.setup.contacts),
        }
    }

    /// How particles pull on each other at present.
    pub fn gravity(&self) -> Gravity {
        match &self.mesh {
            _ if self.setup.hill == 0.0 => Gravity::Off,
            None => Gravity::Pairs,
            Some(mesh) => Gravity::Mesh(mesh.shape()),
        }
    }

    /// About how many milliseconds each pass of a step takes on an RTX 5060 Ti
    /// with the present settings. What they take on another card is in
    /// proportion, more or less.
    pub fn costs(&self) -> Vec<f64> {
        self.costs_with(self.moves.each)
    }

    /// And if a boulder moved so often in it.
    pub fn costs_with(&self, each: u32) -> Vec<f64> {
        let cost = |p: Pass| p.cost(self.n, self.setup.size, self.gravity());
        self.passes_with(each).into_iter().map(cost).collect()
    }

    fn dispatch(&self, client: &Client, pass: Pass, piece: Piece) {
        let dt = self.dt() * self.stride();
        // G times one particle's mass is 12 times the Hill ratio cubed.
        let kick = 12.0 * self.setup.hill.powi(3) * dt;
        match pass {
            Pass::Half(sort) => self.pass_drift(client, 0.5 * dt, sort),
            Pass::Sums => self.pass_sums(client),
            Pass::Place => self.pass_scatter(client),
            Pass::Reorder => self.pass_reorder(client),
            Pass::Pairs => self.pass_gravity(client, &self.vel, kick, piece),
            Pass::Mesh(k) => {
                let mesh = self.mesh.as_ref().expect("a mesh");
                let sorted = self.sorted(&self.vel_other);
                mesh.part(client, &sorted, self.shift, kick, k, piece);
            }
            Pass::Move => {
                let left = if self.setup.hill > 0.0 { 0.5 * dt } else { dt };
                self.pass_drift(client, left, self.setup.contacts);
            }
            Pass::Contacts => self.pass_contacts(client, None),
            Pass::Travel { from, to, of, sort } => {
                let at = |k: u32| f64::from(k) / f64::from(of) * self.stride();
                self.pass_travel(client, at(from), at(to), sort);
            }
            Pass::Settled => {}
        }
    }

    /// What has to happen before the first piece of a pass.
    fn before(&mut self, pass: Pass) {
        match pass {
            // The pull is that in the middle of the step.
            Pass::Half(_) => self.slide(0.5 * self.stride()),
            Pass::Move => self.slide(self.stride()),
            Pass::Travel { to, of, .. } => {
                self.slide(f64::from(to) / f64::from(of) * self.stride());
            }
            _ => {}
        }
    }

    /// And after the last one.
    fn after(&mut self, pass: Pass) {
        match pass {
            Pass::Mesh(k) if k + 1 == PARTS.len() => self.keep_sorted(),
            Pass::Settled => self.keep_sorted(),
            Pass::Contacts => self.finish(),
            _ => {}
        }
    }

    fn assert_whole(&self) {
        assert!(self.under_way.is_none(), "in the middle of a step");
    }

    /// Enqueue one step.
    pub fn step(&mut self, client: &Client) {
        self.assert_whole();
        for pass in self.passes() {
            self.before(pass);
            self.dispatch(client, pass, Piece::ALL);
            self.after(pass);
        }
        self.count_step();
    }

    /// One step with the device time of each of [`PASSES`], in milliseconds.
    /// The gravity pass comes out far too short, so time whole steps for that.
    pub fn step_timed(&mut self, client: &Client) -> [f64; PASSES.len()] {
        self.assert_whole();
        let mut times = [0.0; PASSES.len()];
        for pass in self.passes() {
            self.before(pass);
            let (this, k) = (&*self, pass.index());
            let run = || this.dispatch(client, pass, Piece::ALL);
            let (_, p) = client.profile(run, PASSES[k]).expect("profile");
            let t = cubecl::future::block_on(p.resolve()).expect("device timing");
            times[k] += t.duration().as_secs_f64() * 1e3;
            self.after(pass);
        }
        self.count_step();
        times
    }

    /// Do pass `k` of the pull and drop the result, so that its kernels are
    /// compiled before gravity is turned on. False if there is none. Only after
    /// a step.
    pub fn rehearse_gravity(&self, client: &Client, k: usize) -> bool {
        self.assert_whole();
        match &self.mesh {
            Some(mesh) if k < PARTS.len() => {
                // Sorted a moment ago, and nothing reads these velocities.
                let sorted = self.sorted(&self.vel_other);
                mesh.part(client, &sorted, self.shift, 0.0, k, Piece::ALL);
            }
            None if k == 0 => self.try_pairs(client, 64),
            _ => return false,
        }
        true
    }

    /// Into how many pieces to cut the pull between all pairs at most
    /// ([`crate::patch_fit::Fit::most_pieces`]).
    pub fn cut_pairs(&mut self, most: u32) {
        self.most_pieces = most;
    }

    /// Start the next step, to be done by calls of [`Self::go_on`]. Its passes
    /// are cut into so many pieces, those that can be. Until the last piece is
    /// done, the patch counts and shows as it was. Needs contacts.
    pub fn begin(&mut self, client: &Client, pieces: &[u32]) {
        self.assert_whole();
        assert!(self.setup.contacts, "only a patch with contacts is sorted");
        let passes = self.passes();
        assert_eq!(passes.len(), pieces.len());
        let (n, entries) = (self.n, self.entries());
        let [mut pos, mut vel, start] = (self.spare.take())
            .unwrap_or_else(|| [n * 16, n * 16, entries * 4].map(|b| client.empty(b)));
        crate::compact::copy(client, &self.pos, &pos, n * 4);
        crate::compact::copy(client, &self.vel, &vel, n * 4);
        if self.now() == 0.0 {
            // Nothing has been sorted yet, so there is no table of cells to draw
            // it by. Only the copies get sorted: the sum over all pairs adds up
            // in the order in memory, and has to give the same bits as in a
            // whole step.
            std::mem::swap(&mut self.pos, &mut pos);
            std::mem::swap(&mut self.vel, &mut vel);
            self.pass_sort(client);
            std::mem::swap(&mut self.pos, &mut pos);
            std::mem::swap(&mut self.vel, &mut vel);
            std::mem::swap(&mut self.pos_other, &mut pos);
            std::mem::swap(&mut self.vel_other, &mut vel);
        }
        // The step makes a new table of cells, so the old one can stay.
        let start = std::mem::replace(&mut self.start, start);
        let cut = |(pass, &k): (Pass, &u32)| match pass {
            Pass::Pairs => (pass, k.clamp(1, self.most_pieces)),
            Pass::Mesh(_) => (pass, k.max(1)),
            // The others are short.
            _ => (pass, 1),
        };
        self.under_way = Some(UnderWay {
            passes: passes.into_iter().zip(pieces).map(cut).collect(),
            pass: 0,
            piece: 0,
            before: [pos, vel, start],
            shift: self.shift,
            boulder: self.boulder.as_ref().map(|b| {
                let to = Body::room(client);
                b.copy(client, &to);
                to
            }),
            then: self.setup,
            then_moves: self.moves,
        });
    }

    /// The pass that is on in the step under way, its next piece, and how many
    /// it has. `None` between steps.
    pub fn next_piece(&self) -> Option<(usize, u32, u32)> {
        let u = self.under_way.as_ref()?;
        Some((u.pass, u.piece, u.passes[u.pass].1))
    }

    /// Do the next piece of the step under way. True if that was the last one.
    pub fn go_on(&mut self, client: &Client) -> bool {
        let u = self.under_way.as_ref().expect("a step under way");
        let ((pass, of), number) = (u.passes[u.pass], u.piece);
        let last = u.pass + 1 == u.passes.len();
        if number == 0 {
            self.before(pass);
        }
        self.dispatch(client, pass, Piece { number, of });
        let u = self.under_way.as_mut().expect("as before");
        if number + 1 < of {
            u.piece += 1;
            return false;
        }
        (u.pass, u.piece) = (u.pass + 1, 0);
        self.after(pass);
        if last {
            let u = self.under_way.take().expect("as before");
            self.count_step();
            self.setup = u.then;
            self.moves = u.then_moves;
            self.spare = Some(u.before);
        }
        last
    }

    /// Do what is left of a step under way.
    pub fn finish_step(&mut self, client: &Client) {
        while self.under_way.is_some() {
            self.go_on(client);
        }
    }

    /// The sum of r/|r|³ on every particle, in memory order, with the next
    /// patch outward slid back by `shift`. Changes nothing but the shift, or
    /// with a mesh the memory order too.
    pub fn pull(&mut self, client: &Client, shift: f64) -> Vec<[f32; 3]> {
        self.assert_whole();
        self.shift = shift.rem_euclid(self.setup.size);
        let still = upload_f32(client, &vec![0.0; self.n * 4]);
        if self.mesh.is_some() {
            self.pass_sort(client);
            let mesh = self.mesh.as_ref().expect("a mesh");
            mesh.pull(client, &self.sorted(&still), self.shift, 1.0);
            self.keep_sorted();
        } else {
            self.pass_gravity(client, &still, 1.0, Piece::ALL);
        }
        let got = read_f32(client, &still, self.n * 4);
        let rows = got.as_chunks::<4>().0.iter();
        rows.map(|v| [v[0], v[1], v[2]]).collect()
    }

    /// Enqueue a piece of the pull between all pairs, one of `of` or the
    /// smallest there is, and drop the result. To time it.
    pub(crate) fn try_pairs(&self, client: &Client, of: u32) {
        let still = client.empty(self.n * 16);
        let of = of.min((self.n as u32).div_ceil(TILE));
        self.pass_gravity(client, &still, 0.0, Piece { number: 0, of });
    }

    /// Milliseconds of each of [`PARTS`], wall time over `calls` in a row, with
    /// the mesh. Changes nothing but the memory order.
    pub fn time_parts(&mut self, client: &Client, calls: usize) -> [f64; PARTS.len()] {
        self.assert_whole();
        let wait = || cubecl::future::block_on(client.sync()).expect("sync");
        let still = upload_f32(client, &vec![0.0; self.n * 4]);
        self.pass_sort(client);
        let mesh = self.mesh.as_ref().expect("a patch with gravity on a mesh");
        let sorted = self.sorted(&still);
        let part = |k| mesh.part(client, &sorted, self.shift, 0.0, k, Piece::ALL);
        (0..PARTS.len()).for_each(part);
        let times = std::array::from_fn(|k| {
            wait();
            let t = std::time::Instant::now();
            (0..calls).for_each(|_| part(k));
            wait();
            t.elapsed().as_secs_f64() * 1e3 / calls as f64
        });
        // Leave the counters at zero.
        part(2);
        self.keep_sorted();
        times
    }

    /// All touching pairs of the current positions with the next patch outward
    /// slid back by `shift`, by particle number, lower first, sorted. Memory
    /// order changes; positions and velocities do not, beyond wrapping.
    pub fn touching(&mut self, client: &Client, shift: f64) -> Result<Vec<[u32; 2]>, PatchError> {
        self.assert_whole();
        self.shift = shift.rem_euclid(self.setup.size);
        self.pass_sort(client);
        let words = 1 + 2 * (self.n * 16).max(1 << 16);
        let found = upload_u32(client, &vec![0; words]);
        self.pass_contacts(client, Some((&found, words)));
        self.keep_sorted();
        let got = read_u32(client, &found, words);
        let count = got[0] as usize;
        if count > words / 2 {
            return Err(PatchError(format!("{count} touching pairs do not fit")));
        }
        let mut pairs: Vec<[u32; 2]> = got[1..1 + 2 * count].as_chunks::<2>().0.to_vec();
        pairs.sort_unstable();
        Ok(pairs)
    }

    /// Sort without moving. The sorted copies are in the other buffers.
    fn pass_sort(&self, client: &Client) {
        self.pass_drift(client, 0.0, true);
        self.pass_sums(client);
        self.pass_scatter(client);
        self.pass_reorder(client);
    }

    /// Everything needed to draw the patch `ahead` of the last step, a time in
    /// units of 1/(orbital rate) from 0 to [`Patch::dt`]. Needs contacts, which
    /// sort the particles. Changes nothing, except that before the first step
    /// it sorts them, which changes their order in memory. In the middle of a
    /// step it draws the patch before that.
    pub fn shown(&mut self, client: &Client, ahead: f64) -> Shown {
        assert!(self.setup.contacts, "only a patch with contacts is sorted");
        let n = self.n;
        let side = Cover::side(self.setup.size);
        let squares = (side * side) as usize;
        let ([pos, cells, slots], [counts, map]) = self
            .drawn
            .get_or_insert_with(|| {
                let counts = client.empty(squares * 4);
                crate::compact::fill(client, &counts, 0, squares, 0);
                let map = client.empty(Cover::len(side) * 4);
                let each = [16, 4, 4].map(|bytes| client.empty(n * bytes));
                (each, [counts, map])
            })
            .clone();
        if self.now() == 0.0 && self.under_way.is_none() {
            self.pass_sort(client);
            self.keep_sorted();
        }
        let (now, start, step_shift) = match &self.under_way {
            Some(u) => ([&u.before[0], &u.before[1]], &u.before[2], u.shift),
            None => ([&self.pos, &self.vel], &self.start, self.shift),
        };
        let (now, start) = (now.map(Handle::clone), start.clone());
        let boulder = self.drawn_boulder(client);
        match &boulder {
            Some(b) if self.has_boulder() => {
                let to = [&pos, &cells, &slots];
                self.pass_between(client, &now, to, b, step_shift, ahead);
            }
            _ => between::launch(
                client,
                Self::cubes(n),
                CubeDim::new_1d(CUBE),
                arg(&now[0], n),
                arg(&now[1], n),
                arg(&pos, n),
                arg(&cells, n),
                arg(&slots, n),
                n as u32,
                self.m,
                ahead as f32,
                ahead.sin() as f32,
                (2.0 * (0.5 * ahead).sin().powi(2)) as f32,
                (1.0 / self.setup.size) as f32,
            ),
        }
        let slid = 1.5 * (self.now() * self.dt() + ahead);
        let size = self.setup.size;
        cover::launch(
            client,
            Self::cubes(n),
            CubeDim::new_1d(CUBE),
            arg(&pos, n),
            arg(&counts, squares),
            n as u32,
            side,
            (1.0 / size) as f32,
            slid.rem_euclid(1.0) as f32,
            self.law()[0],
            self.law()[1],
            self.sizes.is_some(),
        );
        let large = self.sizes.map(|sizes| {
            // Light is looked for up to 2.2 radii of the largest away: two squares.
            let squares = ((size / (1.1 * sizes.most())) as u32).max(4);
            let heads = 1 + (squares * squares) as usize;
            let len = heads + n;
            let lists = self.large.get_or_insert_with(|| client.empty(4 * len));
            crate::compact::fill(client, lists, 0, 1, squares);
            crate::compact::fill(client, lists, 1, heads - 1, 0);
            list_large::launch(
                client,
                Self::cubes(n),
                CubeDim::new_1d(CUBE),
                arg(&pos, n),
                arg(lists, len),
                n as u32,
                squares,
                (1.0 / size) as f32,
                (slid.rem_euclid(1.0) * size) as f32,
                sizes.large() as f32,
                sizes.law()[0],
                sizes.law()[1],
            );
            (lists.clone(), len)
        });
        let all = Cover::len(side);
        let square = (size / f64::from(side)).powi(2);
        cover_depth::launch(
            client,
            Self::cubes(squares),
            CubeDim::new_1d(CUBE),
            arg(&counts, squares),
            arg(&map, all),
            squares as u32,
            (PI / square) as f32 / UNITS,
        );
        let (mut from, mut m) = (0, side);
        while m > 2 {
            let to = from + m * m;
            m /= 2;
            cover_level::launch(
                client,
                Self::cubes((m * m) as usize),
                CubeDim::new_1d(CUBE),
                arg(&map, all),
                from,
                to,
                m,
            );
            from = to;
        }
        Shown {
            pos,
            cells,
            slots,
            start,
            cover: Cover { map, side },
            large,
            boulder,
            m: self.m,
            shift: slid.rem_euclid(1.0) * size,
            step_shift,
            turns: slid.div_euclid(1.0) as i64,
        }
    }

    /// Read everything back, in memory order.
    pub fn bodies(&self, client: &Client) -> Bodies {
        self.assert_whole();
        let read = |h: &Handle| read_f32(client, h, self.n * 4).as_chunks::<4>().0.to_vec();
        Bodies {
            pos: read(&self.pos),
            vel: read(&self.vel),
        }
    }

    /// Totals since the last call (needs [`Setup::measure`]).
    pub fn tally(&mut self, client: &Client) -> Tally {
        assert!(self.setup.measure, "this patch does not measure");
        self.assert_whole();
        let got = read_f32(client, &self.tally, self.n * TALLY);
        self.tally = upload_f32(client, &vec![0.0; self.n * TALLY]);
        let mut t = Tally {
            flow: 0.0,
            hits: 0.0,
            deepest: 0.0,
        };
        for q in got.as_chunks::<TALLY>().0 {
            t.flow += q[0] as f64;
            t.hits += 0.5 * q[1] as f64;
            t.deepest = t.deepest.max(q[2] as f64);
        }
        t
    }
}
