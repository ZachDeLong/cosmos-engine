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
//! them: every particle feels the nearest image of every other one.
//!
//! A trial, off unless [`Patch::use_mesh`] asks for it: [`crate::mesh`] in its
//! place, for more particles. It needs them sorted, so they are sorted twice.

use crate::context::Client;
use crate::mesh::{Mesh, PARTS, Sorted};
use crate::wh::{arg, read_f32, read_u32, upload_f32, upload_u32};
use cosmos_core::rng::Rng;
use cubecl::prelude::*;
use cubecl::server::Handle;
use std::f64::consts::{PI, TAU};

/// Threads per cube in every kernel here.
const CUBE: u32 = 256;
/// Threads per cube, and particles staged at a time, in [`gravity`].
const TILE: u32 = 128;
/// Entries one cube sums in [`reduce`] and [`scan`].
const BLOCK: u32 = 1024;
const EACH: u32 = BLOCK / CUBE;
/// Cells are this wide or a little wider. One diameter is 2. The rest covers
/// rounding of a cell number, so touching particles are never two cells apart.
const CELL: f64 = 2.002;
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
/// towards the nearest image of every particle. Closer than touching, a pair
/// pulls with r/8, so a particle does not pull itself.
///
/// Runs without CubeCL's bounds checks, which made it 38% slower.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn gravity(pos: &[V4], vel: &mut [V4], n: u32, size: f32, per: f32, shift: f32, kick: f32) {
    let i = ABSOLUTE_POS as u32;
    let lane = UNIT_POS;
    let mut tile = Shared::<[V4]>::new_slice(TILE as usize);
    let mut x = 0.0f32;
    let mut y = 0.0f32;
    let mut z = 0.0f32;
    if i < n {
        let p = pos[i as usize];
        x = p.extract(0usize);
        y = p.extract(1usize);
        z = p.extract(2usize);
    }
    let mut ax = 0.0f32;
    let mut ay = 0.0f32;
    let mut az = 0.0f32;
    for t in 0..n.div_ceil(TILE) {
        let first = t * TILE;
        if first + lane < n {
            tile[lane as usize] = pos[(first + lane) as usize];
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
            if r2 < 4.0f32 {
                r2 = 4.0f32;
            }
            let inv = f32::inverse_sqrt(r2);
            let f = inv * inv * inv;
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
fn reduce(from: &[u32], sums: &mut [u32], len: u32) {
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
fn scan(from: &mut [u32], base: &[u32], into: &mut [u32], len: u32, #[comptime] based: bool) {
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
    /// Cells along one side.
    pub m: u32,
    /// How far the next patch outward has slid back, at the moment shown and
    /// at the last step.
    pub shift: f64,
    pub step_shift: f64,
    /// How many whole patches it had slid back before that.
    pub turns: i64,
}

/// `n` particles to start from, spread evenly over a square of side `size`
/// without overlaps: positions and velocities for [`Patch::new`]. With gravity
/// they move just fast enough not to clump at once, as in the CPU model. The
/// layer is thick enough to leave room at any depth up to 2.
pub fn scatter_start(n: usize, size: f64, hill: f64, seed: u64) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let mut rng = Rng::new(seed);
    let tau = n as f64 * PI / (size * size);
    // Near Toomre's Q = 2: 3.36 G times the mass per area, over the rate.
    let speed = match hill {
        0.0 => 1.0,
        _ => (2.0 * 3.36 * 12.0 * hill.powi(3) * tau / PI).max(1.0),
    };
    let height = speed.max(2.7 * tau);
    let mut normal = {
        let mut rng = Rng::new(!seed);
        move || (-2.0 * rng.uniform_open0().ln()).sqrt() * (TAU * rng.uniform()).cos()
    };
    let m = (size / 2.0).floor().max(1.0) as usize;
    let place = |q: f64| (((q / size + 0.5) * m as f64) as usize).min(m - 1);
    let mut cells: Vec<Vec<u32>> = vec![Vec::new(); m * m];
    let mut pos: Vec<[f32; 3]> = Vec::with_capacity(n);
    // The edges wrap without a slide: at the start the shift is zero.
    let near = |a: f32, b: f32| {
        let d = (a - b) as f64;
        d - size * (d / size).round()
    };
    for i in 0..n {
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
                cells[c].iter().any(|&j| {
                    let o = pos[j as usize];
                    let (dx, dy) = (near(p[0], o[0]), near(p[1], o[1]));
                    dx * dx + dy * dy + ((p[2] - o[2]) as f64).powi(2) < 4.0
                })
            });
            if !hit {
                break;
            }
        }
        cells[place(p[0] as f64) * m + place(p[1] as f64)].push(i as u32);
        pos.push(p);
    }
    let vel = (0..n)
        .map(|_| {
            let (u, v, w) = (speed * normal(), 0.5 * speed * normal(), height * normal());
            [u as f32, v as f32, w as f32]
        })
        .collect();
    (pos, vel)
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

pub struct Patch {
    setup: Setup,
    n: usize,
    /// Cells along one side.
    m: u32,
    step: u64,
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
    /// Made by the first [`Patch::shown`].
    drawn: Option<[Handle; 3]>,
    /// Whether gravity goes over a mesh, a shape asked for by hand, and the
    /// mesh in use with its shape.
    meshed: bool,
    mesh_shape: Option<(u32, usize)>,
    mesh: Option<((u32, usize), Mesh)>,
}

impl Patch {
    /// Positions outside the square are wrapped on the first step.
    pub fn new(
        client: &Client,
        setup: Setup,
        pos: &[[f32; 3]],
        vel: &[[f32; 3]],
    ) -> Result<Self, PatchError> {
        let n = pos.len();
        let refuse = |why: &str| Err(PatchError(why.into()));
        if n == 0 || n > MOST || vel.len() != n {
            return refuse("a patch takes 1 to 16,777,216 particles, each with a velocity");
        }
        // Three cells are the fewest whose neighbours are all different.
        let m = (setup.size / CELL).floor();
        if !(3.0..=16384.0).contains(&m) {
            return refuse("the patch must be 6.006 to 32,768 particle radii wide");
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
        Ok(Self {
            setup,
            n,
            m,
            step: 0,
            shift: 0.0,
            pos: upload_f32(client, &packed),
            pos_other: words(n * 4),
            vel: upload_f32(client, &speeds),
            vel_other: words(n * 4),
            count: upload_u32(client, &vec![0; entries]),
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
            meshed: false,
            mesh_shape: None,
            mesh: None,
        })
    }

    /// Whether to put gravity on a mesh from the next step on, instead of
    /// adding up all pairs. A trial (docs/RING-PATCH-MESH.md).
    pub fn use_mesh(&mut self, on: bool) {
        self.meshed = on;
        self.mesh = None;
    }

    /// For tests: 2^`shape.0` nodes a side and `shape.1` layers, instead of
    /// what [`Mesh::shape`] finds fitting.
    pub fn shape_mesh(&mut self, shape: Option<(u32, usize)>) {
        self.mesh_shape = shape;
    }

    /// The mesh for this strength of gravity, if one is wanted.
    fn fit_mesh(&mut self, client: &Client) {
        if !self.meshed || self.setup.hill == 0.0 {
            return;
        }
        let fitting = || Mesh::shape(self.setup.size, self.n, self.setup.hill);
        let shape = self.mesh_shape.unwrap_or_else(fitting);
        if self.mesh.as_ref().is_none_or(|(s, _)| *s != shape) {
            self.mesh = None;
            let made = Mesh::new(client, self.setup.size, shape.0, shape.1);
            self.mesh = Some((shape, made));
        }
    }

    /// The mesh in use, once a step or a pull has made it.
    pub fn mesh(&self) -> Option<&Mesh> {
        self.mesh.as_ref().map(|(_, m)| m)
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
        self.setup.hill = hill;
        self.setup.restitution = restitution;
        self.setup.push = push;
    }

    pub fn steps_done(&self) -> u64 {
        self.step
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

    fn pass_gravity(&self, client: &Client, vel: &Handle, kick: f64) {
        let n = self.n;
        // SAFETY: `pos` and `vel` hold `n` particles, and the kernel reads and
        // writes them only below `n`. `lane` and `k` stay below TILE, the
        // length of the shared tile. Every loop ends.
        #[allow(unsafe_code)]
        unsafe {
            gravity::launch_unchecked(
                client,
                CubeCount::Static((n as u32).div_ceil(TILE), 1, 1),
                CubeDim::new_1d(TILE),
                arg(&self.pos, n),
                arg(vel, n),
                n as u32,
                self.setup.size as f32,
                (1.0 / self.setup.size) as f32,
                self.shift as f32,
                kick as f32,
            );
        }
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

    /// Slide the edges to where they are `steps` steps after the start.
    fn slide(&mut self, steps: f64) {
        let slid = 1.5 * self.setup.size * (steps * self.dt());
        self.shift = slid.rem_euclid(self.setup.size);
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

    /// One step, handing each pass and its place in [`PASSES`] to `run`.
    fn passes(&mut self, client: &Client, mut run: impl FnMut(usize, &(dyn Fn() + Sync))) {
        self.fit_mesh(client);
        let dt = self.dt();
        let mut left = dt;
        if self.setup.hill > 0.0 {
            left = 0.5 * dt;
            self.slide(self.step as f64 + 0.5);
            // G times one particle's mass is 12 times the Hill ratio cubed.
            let kick = 12.0 * self.setup.hill.powi(3) * dt;
            if let Some(mesh) = self.mesh() {
                run(0, &|| self.pass_drift(client, left, true));
                run(3, &|| self.pass_sums(client));
                run(4, &|| self.pass_scatter(client));
                run(5, &|| self.pass_reorder(client));
                run(1, &|| {
                    mesh.pull(client, &self.sorted(&self.vel_other), self.shift, kick);
                });
                self.keep_sorted();
            } else {
                run(0, &|| self.pass_drift(client, left, false));
                run(1, &|| self.pass_gravity(client, &self.vel, kick));
            }
        }
        self.step += 1;
        self.slide(self.step as f64);
        run(2, &|| self.pass_drift(client, left, self.setup.contacts));
        if self.setup.contacts {
            run(3, &|| self.pass_sums(client));
            run(4, &|| self.pass_scatter(client));
            run(5, &|| self.pass_reorder(client));
            run(6, &|| self.pass_contacts(client, None));
            self.finish();
        }
    }

    /// Enqueue one step.
    pub fn step(&mut self, client: &Client) {
        self.passes(client, |_, pass| pass());
    }

    /// One step with the device time of each of [`PASSES`], in milliseconds.
    /// The gravity pass comes out far too short, so time whole steps for that.
    pub fn step_timed(&mut self, client: &Client) -> [f64; PASSES.len()] {
        let mut times = [0.0; PASSES.len()];
        self.passes(client, |k, pass| {
            let (_, p) = client.profile(pass, PASSES[k]).expect("profile");
            let t = cubecl::future::block_on(p.resolve()).expect("device timing");
            times[k] += t.duration().as_secs_f64() * 1e3;
        });
        times
    }

    /// The sum of r/|r|³ on every particle, in memory order, with the next
    /// patch outward slid back by `shift`. Changes nothing but the shift, or
    /// with a mesh the memory order too.
    pub fn pull(&mut self, client: &Client, shift: f64) -> Vec<[f32; 3]> {
        self.shift = shift.rem_euclid(self.setup.size);
        let still = upload_f32(client, &vec![0.0; self.n * 4]);
        self.fit_mesh(client);
        if let Some(mesh) = self.mesh() {
            self.pass_sort(client);
            mesh.pull(client, &self.sorted(&still), self.shift, 1.0);
            self.keep_sorted();
        } else {
            self.pass_gravity(client, &still, 1.0);
        }
        let got = read_f32(client, &still, self.n * 4);
        let rows = got.as_chunks::<4>().0.iter();
        rows.map(|v| [v[0], v[1], v[2]]).collect()
    }

    /// Milliseconds of each of [`PARTS`], wall time over `calls` in a row, with
    /// the mesh. Changes nothing but the memory order.
    pub fn time_parts(&mut self, client: &Client, calls: usize) -> [f64; PARTS.len()] {
        self.fit_mesh(client);
        let wait = || cubecl::future::block_on(client.sync()).expect("sync");
        let still = upload_f32(client, &vec![0.0; self.n * 4]);
        self.pass_sort(client);
        let mesh = self.mesh().expect("a patch with gravity on a mesh");
        let sorted = self.sorted(&still);
        mesh.pull(client, &sorted, self.shift, 0.0);
        let times = std::array::from_fn(|k| {
            wait();
            let t = std::time::Instant::now();
            (0..calls).for_each(|_| mesh.part(client, &sorted, self.shift, 0.0, k));
            wait();
            t.elapsed().as_secs_f64() * 1e3 / calls as f64
        });
        // Leave the counters at zero.
        mesh.part(client, &sorted, self.shift, 0.0, 1);
        self.keep_sorted();
        times
    }

    /// All touching pairs of the current positions with the next patch outward
    /// slid back by `shift`, by particle number, lower first, sorted. Memory
    /// order changes; positions and velocities do not, beyond wrapping.
    pub fn touching(&mut self, client: &Client, shift: f64) -> Result<Vec<[u32; 2]>, PatchError> {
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
    /// it sorts them, which changes their order in memory.
    pub fn shown(&mut self, client: &Client, ahead: f64) -> Shown {
        assert!(self.setup.contacts, "only a patch with contacts is sorted");
        let n = self.n;
        let [pos, cells, slots] = self
            .drawn
            .get_or_insert_with(|| [16, 4, 4].map(|bytes| client.empty(n * bytes)))
            .clone();
        if self.step == 0 {
            self.pass_sort(client);
            self.keep_sorted();
        }
        between::launch(
            client,
            Self::cubes(n),
            CubeDim::new_1d(CUBE),
            arg(&self.pos, n),
            arg(&self.vel, n),
            arg(&pos, n),
            arg(&cells, n),
            arg(&slots, n),
            n as u32,
            self.m,
            ahead as f32,
            ahead.sin() as f32,
            (2.0 * (0.5 * ahead).sin().powi(2)) as f32,
            (1.0 / self.setup.size) as f32,
        );
        let slid = 1.5 * (self.step as f64 * self.dt() + ahead);
        Shown {
            pos,
            cells,
            slots,
            start: self.start.clone(),
            m: self.m,
            shift: slid.rem_euclid(1.0) * self.setup.size,
            step_shift: self.shift,
            turns: slid.div_euclid(1.0) as i64,
        }
    }

    /// Read everything back, in memory order.
    pub fn bodies(&self, client: &Client) -> Bodies {
        let read = |h: &Handle| read_f32(client, h, self.n * 4).as_chunks::<4>().0.to_vec();
        Bodies {
            pos: read(&self.pos),
            vel: read(&self.vel),
        }
    }

    /// Totals since the last call (needs [`Setup::measure`]).
    pub fn tally(&mut self, client: &Client) -> Tally {
        assert!(self.setup.measure, "this patch does not measure");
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
