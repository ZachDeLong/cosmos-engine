//! A trial of the contact search alone, for a ring patch whose pieces differ in
//! size (docs/RING-SIZES.md). No window, and nothing here is a simulation: the
//! places are made once, sorted on the processor, and only the pass that finds
//! and resolves contacts is timed. Results are in research/notes/ring-sizes.md.
//!
//! ```sh
//! cargo run --release -p cosmos-gpu --example patch_sizes -- 60000 1000000
//! ```
//!
//! Lengths are in root mean square radii, so a patch of `n` pieces is as wide at
//! a given optical depth as one of equal pieces.

use cosmos_gpu::GpuContext;
use cosmos_gpu::context::Client;
use cosmos_gpu::patch::{PASSES, Patch, Setup, scatter_start, side};
use cubecl::prelude::*;
use cubecl::server::Handle;
use std::f64::consts::PI;

type V4 = Vector<f32, Const<4>>;
const CUBE: u32 = 256;

/// Radii from `1` to `ratio` with as many of radius a as a^-3, over their root
/// mean square. Piece 0 is the largest: 1/a² falls evenly with the number.
#[derive(Clone, Copy)]
struct Sizes {
    base: f64,
    each: f64,
    least: f64,
    most: f64,
}

impl Sizes {
    fn new(n: usize, ratio: f64) -> Self {
        let mean = 2.0 * ratio.ln() / (1.0 - ratio.powi(-2));
        let (low, high) = (ratio.powi(-2) * mean, mean);
        Self {
            base: low,
            each: (high - low) / n as f64,
            least: mean.sqrt().recip(),
            most: ratio / mean.sqrt(),
        }
    }

    fn of(&self, number: usize) -> f64 {
        (self.base + self.each * (number as f64 + 0.5))
            .sqrt()
            .recip()
    }
}

/// One table of cells: those with radii up to `most`, `m` cells along a side,
/// whose first entry in the table of all is `first`.
struct Grid {
    m: u32,
    first: u32,
    most: f32,
}

/// Resolve all contacts at once, as `patch::contacts` does for equal ones. A piece
/// looks through every grid as far as the largest one there may touch it.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
fn search(
    pos: &[V4],
    vel: &[V4],
    start: &[u32],
    grids: &[f32],
    vel_to: &mut [V4],
    n: u32,
    size: f32,
    per: f32,
    shift: f32,
    base: f32,
    each: f32,
    push: f32,
    #[comptime] count: u32,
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
        let own = f32::inverse_sqrt(base + each * (p.extract(3usize) + 0.5f32));
        let mass = own * own * own;
        let mut du = 0.0f32;
        let mut dv = 0.0f32;
        let mut dw = 0.0f32;
        for g in 0..count {
            let cells = grids[(4u32 * g) as usize];
            let first = grids[(4u32 * g + 1u32) as usize] as u32;
            let reach = own + grids[(4u32 * g + 2u32) as usize];
            let m = cells as u32;
            let wide = size / cells;
            let gx = (x * per + 0.5f32) * cells;
            let mut column = f32::floor(gx - reach / wide);
            let last = f32::floor(gx + reach / wide);
            while column <= last {
                // Distance to the nearest edge of that column.
                let mut gap = 0.0f32;
                if column > gx {
                    gap = (column - gx) * wide;
                }
                if column + 1.0f32 < gx {
                    gap = (gx - column - 1.0f32) * wide;
                }
                let far = f32::sqrt(f32::max(reach * reach - gap * gap, 0.0f32));
                let mut col = column;
                let mut turn = 0.0f32;
                if col < 0.0f32 {
                    col += cells;
                    turn = 1.0f32;
                }
                if col >= cells {
                    col -= cells;
                    turn = -1.0f32;
                }
                let row = first + col as u32 * m;
                let px = x + turn * size;
                let mut py = y - turn * shift;
                py -= size * f32::round(py * per);
                let low = f32::floor(((py - far) * per + 0.5f32) * cells);
                let high = f32::floor(((py + far) * per + 0.5f32) * cells);
                #[unroll]
                for part in 0..2u32 {
                    let mut from = low;
                    let mut to = high;
                    let mut qy = py;
                    let mut any = true;
                    if comptime![part == 0] {
                        from = f32::max(from, 0.0f32);
                        to = f32::min(to, cells - 1.0f32);
                    } else {
                        any = false;
                        if low < 0.0f32 {
                            from = low + cells;
                            to = cells - 1.0f32;
                            qy = py + size;
                            any = true;
                        }
                        if high > cells - 1.0f32 {
                            from = 0.0f32;
                            to = high - cells;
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
                            let other =
                                f32::inverse_sqrt(base + each * (o.extract(3usize) + 0.5f32));
                            let touch = own + other;
                            if r2 < touch * touch && j != i && r2 > 0.0f32 {
                                let e = vel[j as usize];
                                let open = (u - e.extract(0usize)) * dx
                                    + (v - e.extract(1usize) - 1.5f32 * dx) * dy
                                    + (w - e.extract(2usize)) * dz;
                                if open < 0.0f32 {
                                    let r = f32::sqrt(r2);
                                    let heavy = other * other * other;
                                    let share = heavy / (heavy + mass);
                                    let part =
                                        f32::max(push * (touch - r), 0.0f32 - 0.5f32 * open / r);
                                    let give = share * (part - open / r) / r;
                                    du += give * dx;
                                    dv += give * dy;
                                    dw += give * dz;
                                }
                            }
                            j += 1u32;
                        }
                    }
                }
                column += 1.0f32;
            }
        }
        vel_to[i as usize] = v4(u + du, v + dv, w + dw, 0.0f32);
    }
}

#[cube]
fn v4(a: f32, b: f32, c: f32, d: f32) -> V4 {
    let mut v = V4::new(a);
    v.insert(1usize, b);
    v.insert(2usize, c);
    v.insert(3usize, d);
    v
}

/// Pieces without overlaps in a layer as thick as a settled one, or gathered in
/// slanted bands three times as dense, as clumps are.
fn places(sizes: &Sizes, n: usize, size: f64, clumped: bool, high: f64) -> Vec<[f32; 4]> {
    let mut state = 7u64;
    let mut luck = || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let h = (state ^ (state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((h ^ (h >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    };
    let m = (size / (2.0 * sizes.most)).floor() as usize;
    let mut cells: Vec<Vec<u32>> = vec![Vec::new(); m * m];
    let mut all: Vec<[f32; 4]> = Vec::with_capacity(n);
    let bands = (size / 60.0).round().max(1.0);
    for k in 0..n {
        let own = sizes.of(k);
        let mut p = [0.0; 3];
        for _ in 0..400 {
            let across = if clumped {
                ((luck() * bands).floor() + 0.33 * luck()) / bands
            } else {
                luck()
            };
            let along = luck();
            // Slanted by whole bands over the patch, so that it still wraps.
            let x = (across + along * (bands / 3.0).round() / bands).rem_euclid(1.0);
            let normal = (-2.0 * (1.0 - luck()).ln()).sqrt() * (2.0 * PI * luck()).cos();
            p = [(x - 0.5) * size, (along - 0.5) * size, high * normal];
            let at = |q: f64| (((q / size + 0.5) * m as f64) as usize).min(m - 1);
            let (a, b) = (at(p[0]), at(p[1]));
            let free = (0..9).all(|c| {
                let cell = (a + m + c / 3 - 1) % m * m + (b + m + c % 3 - 1) % m;
                cells[cell].iter().all(|&j| {
                    let o = all[j as usize];
                    let near = |d: f64| d - size * (d / size).round();
                    let (dx, dy) = (near(p[0] - o[0] as f64), near(p[1] - o[1] as f64));
                    let dz = p[2] - o[2] as f64;
                    dx * dx + dy * dy + dz * dz >= (own + sizes.of(j as usize)).powi(2)
                })
            });
            if free {
                break;
            }
        }
        let at = |q: f64| (((q / size + 0.5) * m as f64) as usize).min(m - 1);
        cells[at(p[0]) * m + at(p[1])].push(k as u32);
        all.push([p[0] as f32, p[1] as f32, p[2] as f32, k as f32]);
    }
    all
}

struct Sorted {
    pos: Vec<[f32; 4]>,
    start: Vec<u32>,
    grids: Vec<Grid>,
}

/// Sort into one grid for every range of radii in `up_to`, with cells `wide[k]`.
fn sort(all: &[[f32; 4]], sizes: &Sizes, size: f64, up_to: &[f64], wide: &[f64]) -> Sorted {
    let mut out = Sorted {
        pos: Vec::with_capacity(all.len()),
        start: Vec::new(),
        grids: Vec::new(),
    };
    let mut from = 0.0;
    for (&most, &wide) in up_to.iter().zip(wide) {
        let m = (size / wide).floor() as u32;
        let mut mine: Vec<(u32, [f32; 4])> = (all.iter())
            .filter(|p| (from..most).contains(&sizes.of(p[3] as usize)))
            .map(|p| {
                let at = |q: f32| (((q as f64 / size + 0.5) * m as f64) as u32).min(m - 1);
                (at(p[0]) * m + at(p[1]), *p)
            })
            .collect();
        mine.sort_by_key(|p| p.0);
        out.grids.push(Grid {
            m,
            first: out.start.len() as u32,
            most: most.min(sizes.most) as f32,
        });
        let base = out.pos.len();
        let mut k = 0;
        for cell in 0..=m * m {
            while k < mine.len() && mine[k].0 < cell {
                k += 1;
            }
            out.start.push((base + k) as u32);
        }
        out.pos.extend(mine.into_iter().map(|p| p.1));
        from = most;
    }
    assert_eq!(out.pos.len(), all.len());
    out
}

fn upload(client: &Client, data: &[f32]) -> Handle {
    client.create_from_slice(f32::as_bytes(data))
}

fn arg(h: &Handle, len: usize) -> BufferArg {
    // SAFETY: every buffer here is made with this length just before.
    #[allow(unsafe_code)]
    unsafe {
        BufferArg::from_raw_parts(h.clone(), len)
    }
}

/// Median milliseconds of the pass, and the velocities it leaves, by number.
fn time(
    client: &Client,
    s: &Sorted,
    vel: &[[f32; 3]],
    sizes: &Sizes,
    size: f64,
) -> (f64, Vec<[f32; 3]>) {
    let n = s.pos.len();
    let pos = upload(client, s.pos.as_flattened());
    let speeds: Vec<[f32; 4]> = (s.pos.iter())
        .map(|p| {
            let v = vel[p[3] as usize];
            [v[0], v[1], v[2], 0.0]
        })
        .collect();
    let speeds = upload(client, speeds.as_flattened());
    let start = client.create_from_slice(u32::as_bytes(&s.start));
    let grids: Vec<f32> = (s.grids.iter())
        .flat_map(|g| [g.m as f32, g.first as f32, g.most, 0.0])
        .collect();
    let table = upload(client, &grids);
    let to = client.empty(n * 16);
    let run = || {
        search::launch(
            client,
            CubeCount::Static((n as u32).div_ceil(CUBE), 1, 1),
            CubeDim::new_1d(CUBE),
            arg(&pos, n),
            arg(&speeds, n),
            arg(&start, s.start.len()),
            arg(&table, grids.len()),
            arg(&to, n),
            n as u32,
            size as f32,
            (1.0 / size) as f32,
            (0.31 * size) as f32,
            sizes.base as f32,
            sizes.each as f32,
            10.0,
            s.grids.len() as u32,
        );
    };
    let mut times = Vec::new();
    for _ in 0..80 {
        let (_, p) = client.profile(run, "search").expect("profile");
        let t = cubecl::future::block_on(p.resolve()).expect("device timing");
        times.push(t.duration().as_secs_f64() * 1e3);
    }
    times.sort_by(f64::total_cmp);
    let got = client.read_one(to).expect("read");
    let got = f32::from_bytes(&got).as_chunks::<4>().0.to_vec();
    let mut by_number = vec![[0.0; 3]; n];
    for (p, v) in s.pos.iter().zip(got) {
        by_number[p[3] as usize] = [v[0], v[1], v[2]];
    }
    (times[times.len() / 2], by_number)
}

/// Today's passes over equal pieces, settled for two orbits: median of each.
fn today(client: &Client, n: usize, depth: f64) -> [f64; PASSES.len()] {
    let size = side(n, depth);
    let (pos, vel) = scatter_start(n, size, 0.0, 11);
    let setup = Setup {
        size,
        steps: 500,
        restitution: 0.5,
        measure: false,
        hill: 0.0,
        contacts: true,
        push: 10.0,
    };
    let mut patch = Patch::new(client, setup, &pos, &vel).expect("patch");
    for k in 0..1000 {
        patch.step(client);
        if k % 50 == 0 {
            cubecl::future::block_on(client.sync()).expect("sync");
        }
    }
    let mut all: [Vec<f64>; PASSES.len()] = Default::default();
    for _ in 0..80 {
        for (v, t) in all.iter_mut().zip(patch.step_timed(client)) {
            v.push(t);
        }
    }
    all.map(|mut v| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    })
}

fn main() {
    let counts: Vec<usize> = (std::env::args().skip(1))
        .map(|a| a.parse().expect("a number of pieces"))
        .collect();
    let ctx = GpuContext::new().expect("a card");
    let client = &ctx.client;
    let depth = 0.5;
    for &n in &counts {
        let was = today(client, n, depth);
        let passes: Vec<String> = (PASSES.iter().zip(was))
            .map(|(name, ms)| format!("{name} {ms:.3}"))
            .collect();
        println!("# {n} equal pieces, depth {depth}: {}", passes.join(", "));
        let size = side(n, depth);
        for ratio in [5.0, 10.0, 20.0] {
            let sizes = Sizes::new(n, ratio);
            let (low, top) = (sizes.least, sizes.most);
            for clumped in [false, true] {
                let high = if clumped { 1.2 * top } else { 0.9 * top };
                let all = places(&sizes, n, size, clumped, high);
                let speed =
                    |k: usize, c: usize| (((k * 37 + c * 11) % 101) as f32 / 50.0 - 1.0) * 1.5;
                let vel: Vec<[f32; 3]> = (0..n)
                    .map(|k| [speed(k, 0), speed(k, 1), speed(k, 2)])
                    .collect();
                // Cells as wide as the two largest together, then finer ones.
                let mut ways = vec![(vec![9.0 * top], vec![2.002 * top])];
                for wide in [3.0, 4.0, 6.0] {
                    ways.push((vec![9.0 * top], vec![wide * low]));
                }
                for split in [2.0, 2.5, 3.5] {
                    let at = split * low;
                    ways.push((vec![at, 9.0 * top], vec![2.0 * at, 2.0 * top]));
                    ways.push((vec![at, 9.0 * top], vec![1.0 * at, 1.0 * top]));
                }
                if ratio > 6.0 {
                    let (a, b) = (2.2 * low, 5.0 * low);
                    ways.push((vec![a, b, 9.0 * top], vec![2.0 * a, 2.0 * b, 2.0 * top]));
                    ways.push((vec![a, b, 9.0 * top], vec![a, b, top]));
                }
                let mut first: Option<Vec<[f32; 3]>> = None;
                for (up_to, wide) in ways {
                    let s = sort(&all, &sizes, size, &up_to, &wide);
                    let (ms, got) = time(client, &s, &vel, &sizes, size);
                    // Every way finds the same contacts, up to rounding.
                    let off = first.as_ref().map_or(0.0, |f| {
                        let gaps = f.as_flattened().iter().zip(got.as_flattened());
                        gaps.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
                    });
                    let hit = (got.as_flattened().iter())
                        .zip(vel.as_flattened())
                        .filter(|(a, b)| a != b)
                        .count();
                    first.get_or_insert(got);
                    let cells: Vec<String> = (s.grids.iter())
                        .map(|g| format!("{:.2}", size / g.m as f64))
                        .collect();
                    println!(
                        "n={n} sizes 1 to {ratio} clumped={clumped} grids={} cells={}: \
                         {ms:.3} ms, {:.2} x today; entries {}, changed {}, apart {off:.1e}",
                        s.grids.len(),
                        cells.join("+"),
                        ms / was[6],
                        s.start.len(),
                        hit / 3,
                    );
                }
            }
        }
    }
}
