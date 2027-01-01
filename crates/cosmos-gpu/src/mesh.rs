//! Mesh gravity for the ring patch (docs/RING-PATCH-MESH.md).
//!
//! CubeCL 0.11.4 has no Fourier transform, so this file has its own:
//! [`rows`] and [`columns`] transform every line of a stack of square layers.
//! A cube takes one line. It works in shared memory with four points per
//! thread, so each pass reads and writes the mesh once.
//!
//! The mesh is real. Two layers share one complex layer, the lower one in its
//! real part, which makes 16 layers eight complex ones.

use crate::context::Client;
use crate::sizes::{Sizes, own_radius};
use crate::wh::{arg, upload_f32};
use cubecl::prelude::*;
use cubecl::server::Handle;
use std::f64::consts::{PI, TAU};
use std::sync::OnceLock;

/// A complex number: real part, imaginary part.
type C = Vector<f32, Const<2>>;

#[cube]
fn complex(re: f32, im: f32) -> C {
    let mut v = C::new(re);
    v.insert(1usize, im);
    v
}

#[cube]
fn times(a: C, b: C) -> C {
    let (ar, ai) = (a.extract(0usize), a.extract(1usize));
    let (br, bi) = (b.extract(0usize), b.extract(1usize));
    complex(ar * br - ai * bi, ar * bi + ai * br)
}

/// The four points of a line that one thread holds, a quarter line apart.
#[derive(CubeType, Clone, Copy)]
struct Four {
    a: C,
    b: C,
    c: C,
    d: C,
}

/// Fourier transform of four points, not scaled.
#[cube]
fn four(v: Four, #[comptime] back: bool) -> Four {
    let p = v.a + v.c;
    let q = v.a - v.c;
    let r = v.b + v.d;
    let t = v.b - v.d;
    let (re, im) = (t.extract(0usize), t.extract(1usize));
    // A quarter turn: times -i, or i on the way back.
    let mut s = complex(im, 0.0f32 - re);
    if comptime![back] {
        s = complex(0.0f32 - im, re);
    }
    Four {
        a: p + r,
        b: q + s,
        c: p - r,
        d: q - s,
    }
}

/// `waves[k]` = exp(-2 pi i k / n), or its mirror image on the way back.
#[cube]
fn wave(waves: &[C], k: u32, #[comptime] back: bool) -> C {
    let w = waves[k as usize];
    let mut im = w.extract(1usize);
    if comptime![back] {
        im = 0.0f32 - im;
    }
    complex(w.extract(0usize), im)
}

/// Transform a line of 2^`log2` points in shared memory (Stockham's order, so
/// nothing is left shuffled): a round of twos if `log2` is odd, then rounds of
/// fours. Thread `lane` brings points `lane` + 0, 1, 2 and 3 quarters, and gets
/// those of the result.
#[cube]
fn line(v: Four, waves: &[C], #[comptime] log2: u32, #[comptime] back: bool) -> Four {
    let len = comptime![1usize << log2];
    let quarter = comptime![1u32 << (log2 - 2)];
    let odd = comptime![log2 % 2];
    let rounds = comptime![log2 / 2];
    let mut one = Shared::<[C]>::new_slice(len);
    let mut two = Shared::<[C]>::new_slice(len);
    let lane = UNIT_POS;
    let mut a = v.a;
    let mut b = v.b;
    let mut c = v.c;
    let mut d = v.d;
    if comptime![odd == 1] {
        let to = lane * 2;
        let far = to + quarter * 2;
        one[to as usize] = a + c;
        one[(to + 1) as usize] = a - c;
        one[far as usize] = b + d;
        one[(far + 1) as usize] = b - d;
        sync_cube();
    }
    #[unroll]
    for k in 0..rounds {
        // The transforms so far are this long.
        let done = comptime![1u32 << (2 * k + odd)];
        // Which of the two buffers holds them.
        let first = comptime![(k + odd) % 2 == 1];
        if comptime![k + odd > 0] {
            let p = lane as usize;
            let q = (lane + quarter) as usize;
            let r = (lane + quarter * 2) as usize;
            let s = (lane + quarter * 3) as usize;
            if comptime![first] {
                a = one[p];
                b = one[q];
                c = one[r];
                d = one[s];
            } else {
                a = two[p];
                b = two[q];
                c = two[r];
                d = two[s];
            }
            let turn = (lane & (done - 1)) * (quarter / done);
            b = times(b, wave(waves, turn, back));
            c = times(c, wave(waves, turn * 2, back));
            d = times(d, wave(waves, turn * 3, back));
        }
        let v = four(Four { a, b, c, d }, back);
        a = v.a;
        b = v.b;
        c = v.c;
        d = v.d;
        if comptime![k + 1 < rounds] {
            let low = lane & (done - 1);
            let to = (lane - low) * 4 + low;
            let p = to as usize;
            let q = (to + done) as usize;
            let r = (to + done * 2) as usize;
            let s = (to + done * 3) as usize;
            if comptime![first] {
                two[p] = a;
                two[q] = b;
                two[r] = c;
                two[s] = d;
            } else {
                one[p] = a;
                one[q] = b;
                one[r] = c;
                one[s] = d;
            }
            sync_cube();
        }
    }
    Four { a, b, c, d }
}

/// Transform rows from row `from` on: the points of a row lie next to each
/// other.
#[cube(launch_unchecked)]
fn rows(
    mesh: &mut [C],
    waves: &[C],
    from: u32,
    scale: f32,
    #[comptime] log2: u32,
    #[comptime] back: bool,
) {
    let quarter = comptime![1u32 << (log2 - 2)];
    let a = (from + CUBE_POS as u32) * (quarter * 4) + UNIT_POS;
    let (b, c, d) = (a + quarter, a + quarter * 2, a + quarter * 3);
    let v = Four {
        a: mesh[a as usize],
        b: mesh[b as usize],
        c: mesh[c as usize],
        d: mesh[d as usize],
    };
    let v = line(v, waves, log2, back);
    let by = C::new(scale);
    mesh[a as usize] = v.a * by;
    mesh[b as usize] = v.b * by;
    mesh[c as usize] = v.c * by;
    mesh[d as usize] = v.d * by;
}

/// Transform columns from column `from` on: the points of a column are a row
/// apart.
#[cube(launch_unchecked)]
fn columns(mesh: &mut [C], waves: &[C], from: u32, #[comptime] log2: u32, #[comptime] back: bool) {
    let quarter = comptime![1u32 << (log2 - 2)];
    let side = quarter * 4;
    let at = from + CUBE_POS as u32;
    let layer = at / side;
    let a = layer * side * side + (at - layer * side) + UNIT_POS * side;
    let step = quarter * side;
    let (b, c, d) = (a + step, a + step * 2, a + step * 3);
    let v = Four {
        a: mesh[a as usize],
        b: mesh[b as usize],
        c: mesh[c as usize],
        d: mesh[d as usize],
    };
    let v = line(v, waves, log2, back);
    mesh[a as usize] = v.a;
    mesh[b as usize] = v.b;
    mesh[c as usize] = v.c;
    mesh[d as usize] = v.d;
}

/// The transform of a stack of complex layers, each 2^`log2` points a side.
pub struct Transform {
    log2: u32,
    layers: usize,
    waves: Handle,
}

impl Transform {
    /// `log2` is 4 to 11: two lines must fit into 32 KB of shared memory.
    pub fn new(client: &Client, log2: u32, layers: usize) -> Self {
        assert!((4..=11).contains(&log2) && layers > 0);
        let n = 1usize << log2;
        let waves: Vec<f32> = (0..n)
            .flat_map(|k| {
                let (s, c) = (TAU * k as f64 / n as f64).sin_cos();
                [c as f32, -s as f32]
            })
            .collect();
        Self {
            log2,
            layers,
            waves: upload_f32(client, &waves),
        }
    }

    pub fn side(&self) -> usize {
        1 << self.log2
    }

    /// Complex numbers in the whole stack.
    pub fn len(&self) -> usize {
        self.layers * self.side() * self.side()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Lines in the whole stack, each a cube of its own.
    fn lines(&self) -> usize {
        self.layers * self.side()
    }

    fn dim(&self) -> CubeDim {
        CubeDim::new_1d(1u32 << (self.log2 - 2))
    }

    /// Transform `mesh` along its rows, then multiply by `scale`.
    pub fn rows(&self, client: &Client, mesh: &Handle, scale: f32, back: bool) {
        self.some_rows(client, mesh, scale, back, Piece::ALL);
    }

    fn some_rows(&self, client: &Client, mesh: &Handle, scale: f32, back: bool, piece: Piece) {
        piece.of_cubes(self.lines(), |cubes, from| {
            // SAFETY: `mesh` holds `len` points and `waves` one line. A cube's
            // points lie inside its line, and there are as many cubes as lines.
            #[allow(unsafe_code)]
            unsafe {
                rows::launch_unchecked(
                    client,
                    cubes,
                    self.dim(),
                    arg(mesh, self.len()),
                    arg(&self.waves, self.side()),
                    from,
                    scale,
                    self.log2,
                    back,
                );
            }
        });
    }

    /// [`Self::rows`] on `nodes`, which has two counters per point of `mesh`.
    fn load(&self, client: &Client, nodes: &Handle, mesh: &Handle, unit: f32, piece: Piece) {
        piece.of_cubes(self.lines(), |cubes, from| {
            // SAFETY: as in `rows`, and `nodes` holds two sets of words as
            // large as `mesh`. The word below the second set is not read for
            // layer 0.
            #[allow(unsafe_code)]
            unsafe {
                load_rows::launch_unchecked(
                    client,
                    cubes,
                    self.dim(),
                    arg(nodes, self.len() * 2),
                    arg(mesh, self.len()),
                    arg(&self.waves, self.side()),
                    from,
                    self.layers as u32,
                    unit,
                    self.log2,
                );
            }
        });
    }

    /// Transform `mesh` along its columns.
    pub fn columns(&self, client: &Client, mesh: &Handle, back: bool) {
        self.some_columns(client, mesh, back, Piece::ALL);
    }

    fn some_columns(&self, client: &Client, mesh: &Handle, back: bool, piece: Piece) {
        piece.of_cubes(self.lines(), |cubes, from| {
            // SAFETY: as in `rows`.
            #[allow(unsafe_code)]
            unsafe {
                columns::launch_unchecked(
                    client,
                    cubes,
                    self.dim(),
                    arg(mesh, self.len()),
                    arg(&self.waves, self.side()),
                    from,
                    self.log2,
                    back,
                );
            }
        });
    }
}

/// A part of what a pass does, so that a long one can be spread over several
/// frames: `number` of `of` about equal pieces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Piece {
    pub number: u32,
    pub of: u32,
}

impl Piece {
    pub const ALL: Self = Self { number: 0, of: 1 };

    /// Call `launch` with a number of cubes and the first of them, so often
    /// that this piece of all `cubes` gets done. One dispatch takes at most
    /// 65,535.
    pub fn of_cubes(self, cubes: usize, launch: impl Fn(CubeCount, u32)) {
        let at = |k: u32| cubes * k as usize / self.of as usize;
        let (from, to) = (at(self.number), at(self.number + 1));
        for first in (from..to).step_by(65_535) {
            let count = (to - first).min(65_535) as u32;
            launch(CubeCount::Static(count, 1, 1), first as u32);
        }
    }

    /// [`Self::of_cubes`] for `threads` in cubes of `cube`: `launch` gets the
    /// first thread.
    pub fn of_threads(self, threads: usize, cube: u32, launch: impl Fn(CubeCount, u32)) {
        self.of_cubes(threads.div_ceil(cube as usize), |cubes, first| {
            launch(cubes, first * cube);
        });
    }
}

type V4 = Vector<f32, Const<4>>;
type V4U = Vector<u32, Const<4>>;

#[cube]
fn v4(a: f32, b: f32, c: f32, d: f32) -> V4 {
    let mut v = V4::new(a);
    v.insert(1usize, b);
    v.insert(2usize, c);
    v.insert(3usize, d);
    v
}

/// Threads per cube of the passes over particles.
const CUBE: u32 = 256;
/// The near pull reaches `REACH / a`, and `a` is `SHARP / h`, with `h` the
/// distance between nodes. Layers are `FLAT * h` apart.
const REACH: f64 = 2.2;
const SHARP: f64 = 0.65;
const FLAT: f64 = 0.8;
/// Steps of the kernel table, up to wave number 9 a.
const WAVES: usize = 4096;
/// Numbers of layers to choose from. Every one needs kernels of its own.
const STACKS: [usize; 12] = [16, 20, 24, 28, 32, 40, 48, 56, 64, 72, 80, 96];
/// Most layers of a mesh.
pub const MOST_LAYERS: usize = STACKS[STACKS.len() - 1];

/// The lowest of the four nodes on each axis that a particle touches, not yet
/// wrapped in x and y, and how far it is past the second one.
#[derive(CubeType, Clone, Copy)]
struct Spot {
    x: u32,
    y: u32,
    z: u32,
    tx: f32,
    ty: f32,
    tz: f32,
}

/// `lean` tilts the mesh with the patch: in x and y + `lean` x it repeats.
/// `per` is 1/size and `up` 1/(distance between layers). Particles beyond the
/// layers count as at their end.
#[cube]
fn spot(p: V4, m: u32, lean: f32, per: f32, up: f32, #[comptime] layers: u32) -> Spot {
    let x = p.extract(0usize);
    let y = p.extract(1usize);
    let nodes = f32::cast_from(m);
    let gx = (x * per + 0.5f32) * nodes;
    let v = (y + lean * x) * per;
    let gy = (v - f32::round(v) + 0.5f32) * nodes;
    let end = comptime![layers as f32 * 0.5 - 2.0];
    let mut h = p.extract(2usize) * up;
    if h > end {
        h = end.runtime();
    }
    if h < 0.0f32 - end {
        h = 0.0f32 - end;
    }
    let gz = h + comptime![(layers as f32 - 1.0) * 0.5];
    let (fx, fy, fz) = (f32::floor(gx), f32::floor(gy), f32::floor(gz));
    // Always inside the stack, even for a position that is not a number.
    let mut z = fz as u32;
    if z < 1u32 {
        z = 1u32;
    }
    if z > comptime![layers - 3] {
        z = comptime![layers - 3].runtime();
    }
    Spot {
        x: fx as u32 + m - 1u32,
        y: fy as u32 + m - 1u32,
        z: z - 1u32,
        tx: gx - fx,
        ty: gy - fy,
        tz: gz - fz,
    }
}

/// Weights of the four nodes: a cubic spline.
#[cube]
fn weights(t: f32) -> V4 {
    let s = 1.0f32 - t;
    let sixth = 1.0f32 / 6.0f32;
    let a = s * s * s * sixth;
    let d = t * t * t * sixth;
    let b = (t * t * (3.0f32 * t - 6.0f32) + 4.0f32) * sixth;
    v4(a, b, 1.0f32 - a - b - d, d)
}

/// Their slopes.
#[cube]
fn slopes(t: f32) -> V4 {
    let s = 1.0f32 - t;
    let a = -0.5f32 * s * s;
    let d = 0.5f32 * t * t;
    let b = t * (1.5f32 * t - 2.0f32);
    v4(a, b, 0.0f32 - a - b - d, d)
}

/// Add every particle's weights to its 64 nodes, with 32 additions: layers next
/// to each other share a word. A particle's lowest layer can be even or odd, so
/// there are two sets of words, one that pairs layers 0 and 1 and one that pairs
/// 1 and 2. A weight of 1 counts as `units`, see [`Mesh::units`]. Whole numbers
/// add up to the same total in any order, so a run repeats bit for bit.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn spread(
    pos: &[V4],
    nodes: &[Atomic<u32>],
    from: u32,
    n: u32,
    m: u32,
    lean: f32,
    per: f32,
    up: f32,
    units: f32,
    low: f32,
    span: f32,
    #[comptime] layers: u32,
    #[comptime] sized: bool,
) {
    let i = from + ABSOLUTE_POS as u32;
    if i < n {
        let p = pos[i as usize];
        let mut units = units;
        if comptime![sized] {
            let own = own_radius(p.extract(3usize), low, span);
            units *= own * own * own;
        }
        let at = spot(p, m, lean, per, up, layers);
        let wx = weights(at.tx);
        let wy = weights(at.ty);
        let wz = weights(at.tz);
        let set = (at.z & 1u32) * comptime![layers / 2] + at.z / 2u32;
        #[unroll]
        for a in 0..4usize {
            let x = (at.x + comptime![a as u32]) & (m - 1u32);
            let w = wx.extract(a) * units;
            #[unroll]
            for c in 0..2usize {
                let row = ((set + comptime![c as u32]) * m + x) * m;
                let low = w * wz.extract(comptime![2 * c]);
                let high = w * wz.extract(comptime![2 * c + 1]);
                #[unroll]
                for b in 0..4usize {
                    let y = (at.y + comptime![b as u32]) & (m - 1u32);
                    let v = wy.extract(b);
                    let add = (low * v + 0.5f32) as u32 + (((high * v + 0.5f32) as u32) << 16u32);
                    nodes[(row + y) as usize].fetch_add(add);
                }
            }
        }
    }
}

/// [`rows`] on the counters, two layers to a complex one. Leaves them zero.
///
/// It reads all it needs before it writes, or every read would wait for the
/// one before.
#[cube(launch_unchecked)]
fn load_rows(
    nodes: &[u32],
    mesh: &mut [C],
    waves: &[C],
    from: u32,
    pairs: u32,
    unit: f32,
    #[comptime] log2: u32,
) {
    let quarter = comptime![1u32 << (log2 - 2)];
    let side = quarter * 4;
    let at = from + CUBE_POS as u32;
    let layer = at / side;
    let plane = side * side;
    // Layers 2 e and 2 e + 1 are together in the first set. In the second they
    // are the high half of word e - 1 and the low half of word e.
    let one = at * side + UNIT_POS;
    let two = one + pairs * plane;
    let below = two - plane;
    let first = layer == 0u32;
    let a = take(nodes, one, two, below, first, unit);
    let b = take(
        nodes,
        one + quarter,
        two + quarter,
        below + quarter,
        first,
        unit,
    );
    let c = take(
        nodes,
        one + quarter * 2,
        two + quarter * 2,
        below + quarter * 2,
        first,
        unit,
    );
    let d = take(
        nodes,
        one + quarter * 3,
        two + quarter * 3,
        below + quarter * 3,
        first,
        unit,
    );
    let v = line(Four { a, b, c, d }, waves, log2, false);
    mesh[one as usize] = v.a;
    mesh[(one + quarter) as usize] = v.b;
    mesh[(one + quarter * 2) as usize] = v.c;
    mesh[(one + quarter * 3) as usize] = v.d;
}

/// The totals of one node in layers 2 e and 2 e + 1, from the three words that
/// have a part of them.
#[cube]
fn take(nodes: &[u32], one: u32, two: u32, below: u32, first: bool, unit: f32) -> C {
    let p = nodes[one as usize];
    let q = nodes[two as usize];
    let mut low = p & 65535u32;
    if !first {
        low += nodes[below as usize] >> 16u32;
    }
    let high = (p >> 16u32) + (q & 65535u32);
    complex(f32::cast_from(low) * unit, f32::cast_from(high) * unit)
}

/// Zero counters from number 4 `from` on, four at a time. There are 4 `len`.
#[cube(launch_unchecked)]
fn clear(nodes: &mut [V4U], from: u32, len: u32) {
    let i = from + ABSOLUTE_POS as u32;
    if i < len {
        nodes[i as usize] = V4U::new(0u32);
    }
}

/// From density to potential: for every wave, a sum over all pairs of layers.
///
/// A complex layer holds two real ones. The waves (i, j) and (-i, -j) together
/// give both apart, so a thread does the two at once. `table` has a row per
/// wave number with the kernel at 0, 1, 2... layers, and one more row for the
/// mean. `sharp` undoes the smoothing by the spline.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn solve(
    mesh: &mut [C],
    table: &[f32],
    sharp: &[f32],
    from: u32,
    m: u32,
    lean: f32,
    rate: f32,
    scale: f32,
    mean: f32,
    #[comptime] pairs: u32,
) {
    let half = m / 2u32;
    let at = from + ABSOLUTE_POS as u32;
    let i = at / (half + 1u32);
    let j = at - i * (half + 1u32);
    let i2 = (m - i) & (m - 1u32);
    let j2 = (m - j) & (m - 1u32);
    if i < m && (j != j2 || i <= i2) {
        let layers = comptime![pairs as usize * 2];
        let mut x = f32::cast_from(i);
        if i >= half {
            x -= f32::cast_from(m);
        }
        let y = f32::cast_from(j);
        let x = x + lean * y;
        let k = f32::sqrt(x * x + y * y);
        let mut row = comptime![WAVES as u32 + 1].runtime();
        let mut part = 0.0f32;
        let mut by = mean;
        if i + j > 0u32 {
            let q = k * rate;
            by = 0.0f32;
            row = 0u32;
            if q < WAVES as f32 {
                let low = f32::floor(q);
                row = low as u32;
                part = q - low;
                by = scale * sharp[i as usize] * sharp[j as usize] / k;
            }
        }
        // The kernel at each distance, times half the scale.
        let mut kernel = Array::<f32>::new(layers);
        let first = row * layers as u32;
        let mut next = first;
        if row < WAVES as u32 {
            next = first + layers as u32;
        }
        let one = i * m + j;
        let two = i2 * m + j2;
        let mut re = Array::<f32>::new(layers);
        let mut im = Array::<f32>::new(layers);
        for d in 0..layers {
            let a = table[first as usize + d];
            let b = table[next as usize + d];
            kernel[d] = (a + part * (b - a)) * by;
        }
        for e in 0..pairs {
            let v = apart(
                mesh[(e * m * m + one) as usize],
                mesh[(e * m * m + two) as usize],
            );
            let low = (e * 2u32) as usize;
            re[low] = v.extract(0usize);
            im[low] = v.extract(1usize);
            re[low + 1] = v.extract(2usize);
            im[low + 1] = v.extract(3usize);
        }
        // Not unrolled: that is no faster, and takes 20 times as long to
        // compile.
        for e in 0..pairs {
            let low = (e * 2u32) as usize;
            let mut ar = 0.0f32;
            let mut ai = 0.0f32;
            let mut br = 0.0f32;
            let mut bi = 0.0f32;
            for d in 0..layers {
                let mut p = low - d;
                let mut q = low + 1 - d;
                if d > low {
                    p = d - low;
                    q = d - low - 1;
                }
                ar += kernel[p] * re[d];
                ai += kernel[p] * im[d];
                br += kernel[q] * re[d];
                bi += kernel[q] * im[d];
            }
            mesh[(e * m * m + one) as usize] = complex(ar - bi, ai + br);
            mesh[(e * m * m + two) as usize] = complex(ar + bi, br - ai);
        }
    }
}

/// Twice the waves of the two real layers in a complex one, from its own waves
/// `z` at (i, j) and `w` at (-i, -j): both parts of the lower, then the upper.
#[cube]
fn apart(z: C, w: C) -> V4 {
    let (zr, zi) = (z.extract(0usize), z.extract(1usize));
    let (wr, wi) = (w.extract(0usize), w.extract(1usize));
    v4(zr + wr, zi - wi, zi + wi, wr - zr)
}

/// Add the mesh's pull to every velocity: `flat` times the slopes of the
/// potential in x and y, `up_kick` times that in z.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn gather(
    pos: &[V4],
    vel: &mut [V4],
    mesh: &[C],
    from: u32,
    n: u32,
    m: u32,
    lean: f32,
    per: f32,
    up: f32,
    flat: f32,
    up_kick: f32,
    #[comptime] layers: u32,
) {
    let i = from + ABSOLUTE_POS as u32;
    if i < n {
        let at = spot(pos[i as usize], m, lean, per, up, layers);
        let wx = weights(at.tx);
        let wy = weights(at.ty);
        let wz = weights(at.tz);
        let sx = slopes(at.tx);
        let sy = slopes(at.ty);
        let sz = slopes(at.tz);
        // Layers come in twos. A particle's four are two of these, or three.
        let layer = at.z / 2u32;
        let odd = at.z & 1u32;
        let mut ax = 0.0f32;
        let mut ay = 0.0f32;
        let mut az = 0.0f32;
        #[unroll]
        for a in 0..4usize {
            let x = (at.x + comptime![a as u32]) & (m - 1u32);
            let mut f = 0.0f32;
            let mut fy = 0.0f32;
            let mut fz = 0.0f32;
            #[unroll]
            for b in 0..4usize {
                let y = (at.y + comptime![b as u32]) & (m - 1u32);
                let node = x * m + y;
                let p = mesh[(layer * m * m + node) as usize];
                let q = mesh[((layer + 1u32) * m * m + node) as usize];
                let (p0, p1) = (p.extract(0usize), p.extract(1usize));
                let (q0, q1) = (q.extract(0usize), q.extract(1usize));
                let mut value = wz.extract(0usize) * p0
                    + wz.extract(1usize) * p1
                    + wz.extract(2usize) * q0
                    + wz.extract(3usize) * q1;
                let mut slope = sz.extract(0usize) * p0
                    + sz.extract(1usize) * p1
                    + sz.extract(2usize) * q0
                    + sz.extract(3usize) * q1;
                if odd == 1u32 {
                    let r0 = mesh[((layer + 2u32) * m * m + node) as usize].extract(0usize);
                    value = wz.extract(0usize) * p1
                        + wz.extract(1usize) * q0
                        + wz.extract(2usize) * q1
                        + wz.extract(3usize) * r0;
                    slope = sz.extract(0usize) * p1
                        + sz.extract(1usize) * q0
                        + sz.extract(2usize) * q1
                        + sz.extract(3usize) * r0;
                }
                f += wy.extract(b) * value;
                fy += sy.extract(b) * value;
                fz += wy.extract(b) * slope;
            }
            ax += sx.extract(a) * f;
            ay += wx.extract(a) * fy;
            az += wx.extract(a) * fz;
        }
        ax += lean * ay;
        let q = vel[i as usize];
        vel[i as usize] = v4(
            q.extract(0usize) + flat * ax,
            q.extract(1usize) + flat * ay,
            q.extract(2usize) + up_kick * az,
            0.0f32,
        );
    }
}

/// What the mesh gives a pair, over the distance: [1 - erfc(q) - 2 q
/// exp(-q²) / sqrt(pi)] / q³ with `x` = q², good to 4e-6 up to x = 2.2².
#[cube]
fn given(x: f32) -> f32 {
    let mut v = 9.050_075_5e-5f32 - 3.579_217_3e-6f32 * x;
    v = v * x - 1.057_632_5e-3f32;
    v = v * x + 7.775_679e-3f32;
    v = v * x - 4.091_955_3e-2f32;
    v = v * x + 0.160_700_63f32;
    v = v * x - 0.451_242_3f32;
    v * x + 0.752_248_76f32
}

/// Add the pull of every pair closer than `reach`, less what the mesh gave.
/// Overlapping pairs pull as if just touching, as in [`crate::patch`].
///
/// `pos` is sorted into `cells` x `cells` cells, and `start` has the first
/// particle of each. The cells of a column lie together, so a column is one
/// run of particles, or two where it wraps.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn near(
    pos: &[V4],
    start: &[u32],
    vel: &mut [V4],
    from: u32,
    n: u32,
    cells: u32,
    size: f32,
    per: f32,
    shift: f32,
    kick: f32,
    reach: f32,
    sharp: f32,
    columns: u32,
    // The law of the sizes.
    base: f32,
    span: f32,
    #[comptime] sized: bool,
) {
    let i = from + ABSOLUTE_POS as u32;
    if i < n {
        let p = pos[i as usize];
        let x = p.extract(0usize);
        let y = p.extract(1usize);
        let z = p.extract(2usize);
        let mut mine = 1.0f32;
        if comptime![sized] {
            mine = own_radius(p.extract(3usize), base, span);
        }
        let count = f32::cast_from(cells);
        let wide = size / count;
        let reach2 = reach * reach;
        let a2 = sharp * sharp;
        let a3 = a2 * sharp;
        // Where the particle is in units of cells.
        let gx = (x * per + 0.5f32) * count;
        let own = f32::floor(gx);
        let mut ax = 0.0f32;
        let mut ay = 0.0f32;
        let mut az = 0.0f32;
        for d in 0..2u32 * columns + 1u32 {
            let off = f32::cast_from(d) - f32::cast_from(columns);
            // Distance to the nearest edge of that column.
            let mut gap = 0.0f32;
            if off > 0.0f32 {
                gap = (own + off - gx) * wide;
            }
            if off < 0.0f32 {
                gap = (gx - own - off - 1.0f32) * wide;
            }
            let left = reach2 - gap * gap;
            if left > 0.0f32 {
                let far = f32::sqrt(left);
                // Past an edge it is a far column, seen `turn` patches away.
                let mut column = own + off;
                let mut turn = 0.0f32;
                if column < 0.0f32 {
                    column += count;
                    turn = 1.0f32;
                }
                if column >= count {
                    column -= count;
                    turn = -1.0f32;
                }
                let row = column as u32 * cells;
                let px = x + turn * size;
                let mut py = y - turn * shift;
                py -= size * f32::round(py * per);
                let low = f32::floor(((py - far) * per + 0.5f32) * count);
                let high = f32::floor(((py + far) * per + 0.5f32) * count);
                // The run inside the patch, then what is left of it past the
                // lower or the upper edge.
                #[unroll]
                for part in 0..2u32 {
                    let mut from = low;
                    let mut to = high;
                    let mut qy = py;
                    let mut any = true;
                    if comptime![part == 0] {
                        if from < 0.0f32 {
                            from = 0.0f32;
                        }
                        if to > count - 1.0f32 {
                            to = count - 1.0f32;
                        }
                    } else {
                        any = false;
                        if low < 0.0f32 {
                            from = low + count;
                            to = count - 1.0f32;
                            qy = py + size;
                            any = true;
                        }
                        if high > count - 1.0f32 {
                            from = 0.0f32;
                            to = high - count;
                            qy = py - size;
                            any = true;
                        }
                    }
                    if any {
                        let mut j = start[(row + from as u32) as usize];
                        let end = start[(row + to as u32 + 1u32) as usize];
                        while j < end {
                            let o = pos[j as usize];
                            let dx = px - o.extract(0usize);
                            let dy = qy - o.extract(1usize);
                            let dz = z - o.extract(2usize);
                            let r2 = dx * dx + dy * dy + dz * dz;
                            if r2 < reach2 {
                                let mut c2 = r2;
                                let mut mass = 1.0f32;
                                if comptime![sized] {
                                    let b = own_radius(o.extract(3usize), base, span);
                                    let touch = mine + b;
                                    c2 = f32::max(c2, touch * touch);
                                    mass = b * b * b;
                                } else if c2 < 4.0f32 {
                                    c2 = 4.0f32;
                                }
                                let inv = f32::inverse_sqrt(c2);
                                let mut f = inv * inv * inv - a3 * given(a2 * r2);
                                if comptime![sized] {
                                    f *= mass;
                                }
                                ax -= f * dx;
                                ay -= f * dy;
                                az -= f * dz;
                            }
                            j += 1u32;
                        }
                    }
                }
            }
        }
        let q = vel[i as usize];
        vel[i as usize] = v4(
            q.extract(0usize) + kick * ax,
            q.extract(1usize) + kick * ay,
            q.extract(2usize) + kick * az,
            0.0f32,
        );
    }
}

/// exp(x²) erfc(x) for x >= 0: a series below 2, a continued fraction above.
fn erfcx(x: f64) -> f64 {
    if x < 2.0 {
        let (mut term, mut sum, mut n) = (x, x, 0.0);
        while term > 1e-17 * sum {
            n += 1.0;
            term *= 2.0 * x * x / (2.0 * n + 1.0);
            sum += term;
        }
        return (x * x).exp() - 2.0 / PI.sqrt() * sum;
    }
    let f = (1..=60).rev().fold(x, |f, k| x + 0.5 * k as f64 / f);
    1.0 / (PI.sqrt() * f)
}

fn erfc(x: f64) -> f64 {
    if x < 0.0 {
        2.0 - erfc(-x)
    } else {
        (-x * x).exp() * erfcx(x)
    }
}

/// The kernel between two layers `layers` apart, times the wave number `k`.
/// Lengths are in units of the distance between nodes, so it is the same for
/// every mesh.
fn between(k: f64, layers: f64) -> f64 {
    let z = layers * FLAT;
    let (h, t) = (0.5 * k / SHARP, SHARP * z);
    let up = (-h * h - t * t).exp() * erfcx(h + t);
    PI * (up + (-k * z).exp() * erfc(h - t))
}

/// The same for the mean density, without the constant that pulls nowhere.
fn between_means(layers: f64) -> f64 {
    let (z, t) = (layers * FLAT, SHARP * layers * FLAT);
    -TAU * (z * (1.0 - erfc(t)) + (-t * t).exp() / (SHARP * PI.sqrt()))
}

/// The rows of [`solve`]'s table: wave numbers 0 to 9 a, then the mean.
fn kernel_table(layers: usize) -> Vec<f32> {
    static WHOLE: OnceLock<Vec<f32>> = OnceLock::new();
    let whole = WHOLE.get_or_init(whole_table);
    let rows = whole.chunks(MOST_LAYERS);
    rows.flat_map(|r| &r[..layers]).copied().collect()
}

/// [`kernel_table`] for the most layers. The smoothing by the spline in z is
/// taken out.
fn whole_table() -> Vec<f32> {
    // Dividing by the spline's transform twice is a sum over nearby layers,
    // whose weights fall by a factor of 3.7 per layer.
    const NEAR: usize = 24;
    const RING: usize = 128;
    let undo: Vec<f64> = (0..=NEAR)
        .map(|n| {
            let wave = |j: usize| {
                let turn = TAU * j as f64 / RING as f64;
                let smooth = (4.0 + 2.0 * turn.cos()) / 6.0;
                (turn * n as f64).cos() / (smooth * smooth)
            };
            (0..RING).map(wave).sum::<f64>() / RING as f64
        })
        .collect();
    let row = |f: &dyn Fn(f64) -> f64| -> Vec<f32> {
        let at: Vec<f64> = (0..MOST_LAYERS + NEAR).map(|q| f(q as f64)).collect();
        let sharp = |q: usize| {
            let one = |n: usize| undo[n] * (at[q + n] + at[q.abs_diff(n)]);
            undo[0] * at[q] + (1..=NEAR).map(one).sum::<f64>()
        };
        (0..MOST_LAYERS).map(|q| sharp(q) as f32).collect()
    };
    let step = 9.0 * SHARP / WAVES as f64;
    let mut table: Vec<f32> = (0..=WAVES)
        .flat_map(|q| row(&|z| between(q as f64 * step, z)))
        .collect();
    table.extend(row(&between_means));
    table
}

/// Names of the parts of one pull, in order.
pub const PARTS: [&str; 9] = [
    "spread",
    "rows there",
    "clear",
    "columns there",
    "solve",
    "columns back",
    "rows back",
    "read the mesh",
    "near pairs",
];

/// Nodes along a side of a mesh, as a power of two, and layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub log2: u32,
    pub layers: usize,
}

/// What a pull costs on a card, in milliseconds.
struct Costs {
    /// The passes over 16 layers of 32 to 2,048 nodes a side.
    mesh: [f64; 7],
    /// For a million particles: each of them, more if there are few per node,
    /// and a pair closer than the near reach.
    each: f64,
    thin: f64,
    pair: f64,
}

/// Two cards of very different kinds: an RTX 5060 Ti, and the graphics built
/// into a Ryzen 7 9700X. The first has a cache that holds up to 512 nodes a
/// side. The second is 20 to 30 times slower, and 60 times on large meshes,
/// because it shares the processor's memory.
const CARDS: [Costs; 2] = [
    Costs {
        mesh: [0.02, 0.03, 0.05, 0.13, 0.44, 2.6, 10.4],
        each: 0.46,
        thin: 0.0,
        pair: 0.0084,
    },
    Costs {
        mesh: [0.08, 0.255, 0.99, 4.2, 29.0, 165.0, 700.0],
        each: 12.7,
        thin: 41.0,
        pair: 0.156,
    },
];

/// The critical wavelength in particle radii, for `n` particles in a patch
/// `size` wide: about how far apart clumps form.
pub fn wavelength(size: f64, n: usize, hill: f64) -> f64 {
    let depth = n as f64 * PI / (size * size);
    48.0 * PI * hill.powi(3) * depth
}

impl Shape {
    /// The shape that should be fastest on an RTX 5060 Ti for a patch `size`
    /// wide of `n` particles with this Hill ratio. Fewer nodes mean more near
    /// pairs, and a pull that is a little less exact
    /// (research/notes/ring-patch-any-card.md).
    pub fn fit(size: f64, n: usize, hill: f64) -> Self {
        Self::fit_to(&CARDS[0], size, n, hill)
    }

    /// [`Self::fit`] first, and what should be fastest on built-in graphics if
    /// that is another one. Which is better on a card, only trying them shows.
    pub fn candidates(size: f64, n: usize, hill: f64) -> Vec<Self> {
        let mut all: Vec<_> = (CARDS.iter())
            .map(|c| Self::fit_to(c, size, n, hill))
            .collect();
        all.dedup();
        all
    }

    fn fit_to(card: &Costs, size: f64, n: usize, hill: f64) -> Self {
        let fit = |k: usize| {
            let log2 = k as u32 + 5;
            let apart = size / f64::from(1u32 << log2);
            let needed = 0.6 * wavelength(size, n, hill) / (FLAT * apart) + 4.0;
            let enough = STACKS.iter().find(|s| **s as f64 + 0.5 > needed);
            let layers = *enough.unwrap_or(&MOST_LAYERS);
            let shape = Self { log2, layers };
            let cost = match shape.fits(size) {
                true => card.of(shape, size, n),
                false => f64::MAX,
            };
            (cost, shape)
        };
        let best = (0..card.mesh.len())
            .map(fit)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        best.expect("seven to choose from").1
    }

    /// How far pairs are added by hand, in a patch `size` wide.
    fn reach(self, size: f64) -> f64 {
        REACH / SHARP * size / f64::from(1u32 << self.log2)
    }

    /// Whether a patch `size` wide is large enough for it.
    fn fits(self, size: f64) -> bool {
        size > 2.0 * self.reach(size) + 8.0
    }

    /// Bytes of the buffers of a mesh of this shape.
    pub fn bytes(self) -> usize {
        let side = 1usize << self.log2;
        self.layers / 2 * side * side * 16 + ((WAVES + 2) * self.layers + side * 3) * 4
    }

    /// Milliseconds of each of [`PARTS`] on an RTX 5060 Ti, about.
    pub(crate) fn costs(self, size: f64, n: usize) -> [f64; PARTS.len()] {
        let card = &CARDS[0];
        let mesh = card.mesh[self.log2 as usize - 5] * self.layers as f64 / 16.0;
        let millions = n as f64 * 1e-6;
        let near = card.of(self, size, n) - mesh;
        let [there, clear, columns, solve, back] = [0.15, 0.06, 0.27, 0.13, 0.12].map(|x| x * mesh);
        [
            0.6 * millions,
            there,
            clear,
            columns,
            solve,
            columns,
            back,
            0.18 * millions,
            near,
        ]
    }
}

impl Costs {
    /// All of a pull on `n` particles in a patch `size` wide, except what every
    /// shape takes.
    fn of(&self, shape: Shape, size: f64, n: usize) -> f64 {
        let depth = n as f64 * PI / (size * size);
        let nodes = f64::from(1u32 << shape.log2).powi(2);
        let thin = self.thin * (nodes / n as f64).sqrt();
        let pairs = self.pair * depth * shape.reach(size).powi(2);
        let mesh = self.mesh[shape.log2 as usize - 5] * shape.layers as f64 / 16.0;
        mesh + n as f64 * 1e-6 * (self.each + thin + pairs)
    }
}

/// The sorted particles that [`Mesh::pull`] works on.
pub(crate) struct Sorted<'a> {
    pub pos: &'a Handle,
    pub vel: &'a Handle,
    /// First particle of each cell, and the number of particles.
    pub start: &'a Handle,
    pub n: usize,
    /// Cells along one side of the patch.
    pub cells: u32,
}

/// Gravity on a mesh plus near pairs by hand, for one size of patch.
pub struct Mesh {
    size: f64,
    shape: Shape,
    /// Of the particles, if they are not equal.
    sizes: Option<Sizes>,
    transform: Transform,
    nodes: Handle,
    mesh: Handle,
    table: Handle,
    sharp: Handle,
}

impl Mesh {
    pub fn new(client: &Client, size: f64, shape: Shape) -> Self {
        Self::with_sizes(client, size, shape, None)
    }

    /// For pieces of these sizes. The pull of each is that of its mass.
    pub fn with_sizes(client: &Client, size: f64, shape: Shape, sizes: Option<Sizes>) -> Self {
        let layers = shape.layers;
        assert!(layers.is_multiple_of(2) && (8..=MOST_LAYERS).contains(&layers));
        assert!(shape.fits(size), "the patch is too small for this mesh");
        let transform = Transform::new(client, shape.log2, layers / 2);
        let side = transform.side();
        let sharp: Vec<f32> = (0..side)
            .map(|i| {
                let smooth = (4.0 + 2.0 * (TAU * i as f64 / side as f64).cos()) / 6.0;
                (1.0 / (smooth * smooth)) as f32
            })
            .collect();
        let nodes = client.empty(transform.len() * 8);
        crate::compact::fill(client, &nodes, 0, transform.len() * 2, 0);
        Self {
            size,
            shape,
            sizes,
            nodes,
            mesh: client.empty(transform.len() * 8),
            table: upload_f32(client, &kernel_table(layers)),
            sharp: upload_f32(client, &sharp),
            transform,
        }
    }

    pub fn shape(&self) -> Shape {
        self.shape
    }

    /// Nodes along one side.
    pub fn side(&self) -> usize {
        self.transform.side()
    }

    pub fn layers(&self) -> usize {
        self.shape.layers
    }

    /// What the counters call a weight of 1. They have 16 bits, so it is as
    /// large as fits twice the particles that can touch each other in a node's
    /// share of space: 64% of it filled, 0.153 particles per cubic radius, or as much
    /// mass in pieces of many sizes.
    fn units(&self) -> f32 {
        let apart = self.size / self.side() as f64;
        let mut most = 2.0 * 0.153 * FLAT * apart.powi(3);
        // A large piece in the middle of a node gives it up to 8/27 of its mass.
        most += self.sizes.map_or(0.0, |s| 0.3 * s.most().powi(3));
        2f32.powi((65_536.0 / most).log2().floor() as i32)
    }

    /// How far pairs are added by hand.
    pub fn reach(&self) -> f64 {
        self.shape.reach(self.size)
    }

    /// Do `piece` of one of [`PARTS`]. `shift` is how far the next patch outward
    /// has slid back, and `kick` the factor of the pull.
    pub(crate) fn part(
        &self,
        client: &Client,
        s: &Sorted,
        shift: f64,
        kick: f64,
        part: usize,
        piece: Piece,
    ) {
        let (n, side, layers) = (s.n, self.side(), self.layers() as u32);
        let h = self.size / side as f64;
        let turn = shift / self.size;
        let lean = (turn - turn.round()) as f32;
        let per = (1.0 / self.size) as f32;
        let up = (1.0 / (FLAT * h)) as f32;
        let words = self.transform.len();
        let sized = self.sizes.is_some();
        let [low, span] = self.sizes.map_or([0.0; 2], |s| s.law());
        let dim = CubeDim::new_1d(CUBE);
        match part {
            0 => piece.of_threads(n, CUBE, |cubes, from| {
                // SAFETY: `pos` holds `n` particles. `spot` gives nodes that
                // wrap into the mesh in x and y, and four layers inside it.
                #[allow(unsafe_code)]
                unsafe {
                    spread::launch_unchecked(
                        client,
                        cubes,
                        dim,
                        arg(s.pos, n),
                        arg(&self.nodes, words * 2),
                        from,
                        n as u32,
                        side as u32,
                        lean,
                        per,
                        up,
                        self.units(),
                        low,
                        span,
                        layers,
                        sized,
                    );
                }
            }),
            1 => {
                let unit = 1.0 / self.units();
                self.transform
                    .load(client, &self.nodes, &self.mesh, unit, piece);
            }
            // `nodes` holds two words per point of the mesh, so half as many
            // vectors of four as there are points.
            2 => piece.of_threads(words / 2, CUBE, |cubes, from| {
                // SAFETY: threads past the last vector do nothing.
                #[allow(unsafe_code)]
                unsafe {
                    let nodes = arg(&self.nodes, words / 2);
                    clear::launch_unchecked(client, cubes, dim, nodes, from, words as u32 / 2);
                }
            }),
            3 => (self.transform).some_columns(client, &self.mesh, false, piece),
            4 => {
                let step = 9.0 * SHARP / WAVES as f64;
                piece.of_threads(side * (side / 2 + 1), CUBE, |cubes, from| {
                    // SAFETY: a thread reads and writes two waves of every
                    // layer, both below `side` on each axis, and rows inside
                    // the table.
                    #[allow(unsafe_code)]
                    unsafe {
                        solve::launch_unchecked(
                            client,
                            cubes,
                            dim,
                            arg(&self.mesh, words),
                            arg(&self.table, (WAVES + 2) * self.layers()),
                            arg(&self.sharp, side),
                            from,
                            side as u32,
                            lean,
                            (TAU / (side as f64 * step)) as f32,
                            (0.25 / (PI * self.size)) as f32,
                            (0.5 * h / (self.size * self.size)) as f32,
                            layers / 2,
                        );
                    }
                });
            }
            5 => (self.transform).some_columns(client, &self.mesh, true, piece),
            6 => (self.transform).some_rows(client, &self.mesh, 1.0, true, piece),
            7 => piece.of_threads(n, CUBE, |cubes, from| {
                // SAFETY: as for `spread`. `vel` holds `n` particles.
                #[allow(unsafe_code)]
                unsafe {
                    gather::launch_unchecked(
                        client,
                        cubes,
                        dim,
                        arg(s.pos, n),
                        arg(s.vel, n),
                        arg(&self.mesh, words),
                        from,
                        n as u32,
                        side as u32,
                        lean,
                        per,
                        up,
                        (kick / h) as f32,
                        (kick / (FLAT * h)) as f32,
                        layers,
                    );
                }
            }),
            _ => piece.of_threads(n, CUBE, |cubes, from| {
                let wide = self.size / f64::from(s.cells);
                // SAFETY: columns and cells wrap into the patch, and `start`
                // has one entry more than there are cells, none above `n`.
                #[allow(unsafe_code)]
                unsafe {
                    near::launch_unchecked(
                        client,
                        cubes,
                        dim,
                        arg(s.pos, n),
                        arg(s.start, (s.cells * s.cells + 1) as usize),
                        arg(s.vel, n),
                        from,
                        n as u32,
                        s.cells,
                        self.size as f32,
                        per,
                        shift as f32,
                        kick as f32,
                        self.reach() as f32,
                        (SHARP / h) as f32,
                        (self.reach() / wide).ceil() as u32,
                        low,
                        span,
                        sized,
                    );
                }
            }),
        }
    }

    /// Add `kick` times the pull on every particle to its velocity.
    pub(crate) fn pull(&self, client: &Client, s: &Sorted, shift: f64, kick: f64) {
        (0..PARTS.len()).for_each(|k| self.part(client, s, shift, kick, k, Piece::ALL));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shapes behind the measured speeds, and more layers where wakes are
    /// thicker.
    #[test]
    fn shapes_follow_the_patch() {
        let size = |n: usize, depth: f64| (n as f64 * PI / depth).sqrt();
        let shape = |n: usize, depth: f64, hill: f64| {
            let s = Shape::fit(size(n, depth), n, hill);
            (1u32 << s.log2, s.layers)
        };
        assert_eq!(shape(60_000, 0.5, 0.81), (128, 16));
        assert_eq!(shape(100_000, 0.5, 0.81), (256, 16));
        assert_eq!(shape(300_000, 0.5, 0.81), (512, 16));
        assert_eq!(shape(1_000_000, 0.5, 0.81), (512, 16));
        assert_eq!(shape(2_000_000, 0.5, 0.81), (1024, 16));
        assert!(shape(1_000_000, 2.0, 0.9).1 >= 48);
        // Everything the viewer offers has nodes as far apart as those whose
        // pull was checked, and room for the thickest wakes.
        let mut apart = Vec::new();
        for n in [5_000, 15_000, 30_000, 60_000, 250_000, 1_000_000, 2_000_000] {
            for depth in [0.1, 0.2, 0.5, 1.0, 2.0] {
                let size = size(n, depth);
                for s in Shape::candidates(size, n, 0.9) {
                    let h = size / f64::from(1u32 << s.log2);
                    let needed = 0.6 * wavelength(size, n, 0.9) / (FLAT * h) + 4.0;
                    assert!(
                        s.fits(size) && s.layers as f64 + 0.5 > needed,
                        "{n} {depth}"
                    );
                    apart.push(h);
                }
            }
        }
        apart.sort_by(f64::total_cmp);
        let (least, most) = (apart[0], apart[apart.len() - 1]);
        eprintln!("nodes {least:.2} to {most:.2} radii apart");
        assert!(least > 2.0 && most < 15.6, "{least} to {most}");
        // Built-in graphics were fastest with these, of all that were tried.
        for (n, nodes) in [
            (60_000, 128),
            (100_000, 128),
            (250_000, 256),
            (500_000, 256),
            (1_000_000, 512),
        ] {
            let all = Shape::candidates(size(n, 0.5), n, 0.81);
            let best = Shape {
                log2: u32::ilog2(nodes),
                layers: 16,
            };
            assert!(
                all.len() <= 2 && *all.last().unwrap() == best,
                "{n}: {all:?}"
            );
        }
    }

    /// The pieces of a pass are all of it, each cube once.
    #[test]
    fn pieces_make_the_whole() {
        for (cubes, of) in [(1, 1), (7, 3), (3, 7), (200_000, 1), (200_000, 5)] {
            let done = std::cell::RefCell::new(Vec::new());
            for number in 0..of {
                Piece { number, of }.of_cubes(cubes, |count, from| {
                    let CubeCount::Static(count, 1, 1) = count else {
                        panic!("{count:?}")
                    };
                    assert!(count > 0 && count <= 65_535);
                    done.borrow_mut().extend(from..from + count);
                });
            }
            assert!(done.into_inner().into_iter().eq(0..cubes as u32));
        }
    }

    /// Two layers close together attract as a sheet would from far away: the
    /// kernel times k goes to 2 pi at small k.
    #[test]
    fn the_kernel_has_its_limits() {
        assert!((between(0.0, 3.0) - TAU).abs() < 1e-12);
        assert!(between(9.0 * SHARP, 0.0) < 1e-7);
        // On both sides of 2, where erfc changes its formula.
        for (x, known) in [
            (0.1, 0.887_537_084),
            (1.0, 0.157_299_207),
            (1.99, 0.004_889),
            (2.01, 0.004_478),
            (4.0, 1.541_726e-8),
        ] {
            assert!((erfc(x) / known - 1.0).abs() < 1e-3, "{x}: {}", erfc(x));
        }
    }
}
