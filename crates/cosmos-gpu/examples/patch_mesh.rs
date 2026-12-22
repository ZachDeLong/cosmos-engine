//! Mesh gravity for the ring patch (docs/RING-PATCH-MESH.md). No window. Results
//! are in research/notes/ring-patch-mesh-gpu.md and ring-patch-any-card.md.
//!
//! ```sh
//! cargo run --release -p cosmos-gpu --example patch_mesh -- fft
//! ```
//!
//! `fft`: the Fourier transform against an f64 one on the CPU, there and back,
//! and its time at 16 real layers of 256, 512 and 1,024 nodes a side.
//! `pull FILE...`: the pull on every particle of a state that
//! `ring-patch-mesh.rs` wrote, against that program's mesh at four offsets of
//! the edge.
//! `exact FILE...`: the same against the exact endless patch, which that program
//! keeps in FILE.exact64. `tile=K` before a file lays it out K times each way,
//! and `nodes=M,LAYERS` sets the shape of the mesh.
//! `time N...`: milliseconds per step and of each part, even and once wakes have
//! formed. `orbits=K` lets them form for K orbits (5), 0 for the even patch
//! only. `depth=D` and `hill=H` set the ring. `direct` times the sum over all
//! pairs instead.
//! `suits N...`: which gravity the program picks on this card.

#[path = "../tests/patch_mesh_cpu/mod.rs"]
mod cpu;
use cosmos_gpu::GpuContext;
use cosmos_gpu::loading::Progress;
use cosmos_gpu::mesh::{Mesh, PARTS, Shape, Transform};
use cosmos_gpu::patch::{Patch, Setup, scatter_start, side};
use cosmos_gpu::patch_fit::{fit, try_shapes};
use cubecl::prelude::*;
use std::f64::consts::TAU;
use std::time::Instant;

fn sync(ctx: &GpuContext) {
    cubecl::future::block_on(ctx.client.sync()).expect("sync");
}

/// Milliseconds per call of `job`: median, best and worst of 20 batches.
fn clock(ctx: &GpuContext, calls: usize, mut job: impl FnMut()) -> [f64; 3] {
    (0..calls).for_each(|_| job());
    sync(ctx);
    let mut wall: Vec<f64> = (0..20)
        .map(|_| {
            let t = Instant::now();
            (0..calls).for_each(|_| job());
            sync(ctx);
            t.elapsed().as_secs_f64() * 1e3 / calls as f64
        })
        .collect();
    wall.sort_by(f64::total_cmp);
    [wall[10], wall[0], wall[19]]
}

/// Transform along one line, by halves. Not scaled.
fn line(v: &[[f64; 2]], back: f64) -> Vec<[f64; 2]> {
    let n = v.len();
    if n == 1 {
        return v.to_vec();
    }
    let part = |from: usize| {
        line(
            &v.iter().copied().skip(from).step_by(2).collect::<Vec<_>>(),
            back,
        )
    };
    let (even, odd) = (part(0), part(1));
    let mut out = vec![[0.0; 2]; n];
    for k in 0..n / 2 {
        let (s, c) = (-back * TAU * k as f64 / n as f64).sin_cos();
        let [a, b] = odd[k];
        let t = [a * c - b * s, a * s + b * c];
        out[k] = [even[k][0] + t[0], even[k][1] + t[1]];
        out[k + n / 2] = [even[k][0] - t[0], even[k][1] - t[1]];
    }
    out
}

/// Both axes of one square layer.
fn layer(v: &[[f64; 2]], n: usize) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = v.chunks(n).flat_map(|r| line(r, 1.0)).collect();
    for x in 0..n {
        let column: Vec<[f64; 2]> = (0..n).map(|y| out[y * n + x]).collect();
        for (y, q) in line(&column, 1.0).into_iter().enumerate() {
            out[y * n + x] = q;
        }
    }
    out
}

fn fft(ctx: &GpuContext) {
    let c = &ctx.client;
    let mut seed = 7u64;
    let mut random = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 40) as f64 / (1u64 << 24) as f64 - 0.5
    };
    for log2 in [4, 5, 8, 9, 10] {
        let n = 1usize << log2;
        let layers = 3;
        let t = Transform::new(c, log2, layers);
        let start: Vec<f32> = (0..t.len() * 2).map(|_| random() as f32).collect();
        let mesh = c.create_from_slice(f32::as_bytes(&start));
        let read = || f32::from_bytes(&c.read_one(mesh.clone()).expect("read")).to_vec();
        t.rows(c, &mesh, 1.0, false);
        t.columns(c, &mesh, false);
        let there = read();
        t.columns(c, &mesh, true);
        t.rows(c, &mesh, 1.0 / (n * n) as f32, true);
        let back = read();
        let rms = |v: &[f64]| (v.iter().map(|q| q * q).sum::<f64>() / v.len() as f64).sqrt();
        let mut off = Vec::new();
        let mut size = Vec::new();
        for (from, got) in start.chunks(2 * n * n).zip(there.chunks(2 * n * n)) {
            let v: Vec<[f64; 2]> = from.chunks(2).map(|q| [q[0] as f64, q[1] as f64]).collect();
            for (want, got) in layer(&v, n).iter().zip(got.chunks(2)) {
                for k in 0..2 {
                    size.push(want[k]);
                    off.push(got[k] as f64 - want[k]);
                }
            }
        }
        let trip: Vec<f64> = start
            .iter()
            .zip(&back)
            .map(|(a, b)| *b as f64 - *a as f64)
            .collect();
        let whole: Vec<f64> = start.iter().map(|q| *q as f64).collect();
        let worst = |v: &[f64]| v.iter().fold(0.0f64, |a, q| a.max(q.abs()));
        println!(
            "{n:4} x {n}: against f64 {:.2e} (worst {:.2e}), there and back {:.2e} (worst {:.2e}), relative to the root mean square",
            rms(&off) / rms(&size),
            worst(&off) / rms(&size),
            rms(&trip) / rms(&whole),
            worst(&trip) / rms(&whole)
        );
    }
    for log2 in [8, 9, 10] {
        let n = 1usize << log2;
        let t = Transform::new(c, log2, 8);
        let start: Vec<f32> = (0..t.len() * 2).map(|_| random() as f32).collect();
        let mesh = c.create_from_slice(f32::as_bytes(&start));
        let calls = 40;
        let scale = 1.0 / (n * n) as f32;
        let all = clock(ctx, calls, || {
            t.rows(c, &mesh, 1.0, false);
            t.columns(c, &mesh, false);
            t.columns(c, &mesh, true);
            t.rows(c, &mesh, scale, true);
        });
        let small = 1.0 / (n as f32).sqrt();
        let rows = clock(ctx, calls, || t.rows(c, &mesh, small, false));
        // Keep the numbers from growing: every other pass is the way back.
        let columns = clock(ctx, calls, || {
            t.columns(c, &mesh, false);
            t.columns(c, &mesh, true);
            t.rows(c, &mesh, 1.0 / n as f32 * small, false);
        });
        println!(
            "16 x {n} x {n}, there and back: {:.3} ms (best {:.3}, worst {:.3} of 20 batches of {calls}); one pass over rows {:.3}, over columns {:.3}",
            all[0],
            all[1],
            all[2],
            rows[0],
            0.5 * (columns[0] - rows[0])
        );
    }
}

/// Root mean square difference in % of the root mean square of `b`: all, in the
/// plane, vertical, then the worst 1% of particles and the worst.
fn gap(a: &[[f32; 3]], b: &[[f64; 3]]) -> String {
    let n = b.len() as f64;
    let size = (b.iter().flatten().map(|q| q * q).sum::<f64>() / n).sqrt() / 100.0;
    let rows: Vec<[f64; 3]> = a
        .iter()
        .zip(b)
        .map(|(a, b)| std::array::from_fn(|k| (a[k] as f64 - b[k]) / size))
        .collect();
    let rms = |ks: std::ops::Range<usize>| {
        (rows
            .iter()
            .flat_map(|r| &r[ks.clone()])
            .map(|q| q * q)
            .sum::<f64>()
            / n)
            .sqrt()
    };
    let mut each: Vec<f64> = rows
        .iter()
        .map(|r| r.iter().map(|q| q * q).sum::<f64>().sqrt())
        .collect();
    each.sort_by(f64::total_cmp);
    format!(
        "all {:.4}% plane {:.4} z {:.4} worst 1% {:.4} worst {:.4}",
        rms(0..3),
        rms(0..2),
        rms(2..3),
        each[each.len() * 99 / 100],
        each[each.len() - 1]
    )
}

const WAKES: Setup = Setup {
    size: 0.0,
    steps: 500,
    restitution: 0.5,
    measure: false,
    hill: 0.81,
    contacts: true,
    push: 0.0,
};

/// A patch at rest from a state file, with its own offset of the edge.
fn at_rest(ctx: &GpuContext, file: &str, tile: usize, shape: Option<Shape>) -> (Patch, f64, f32) {
    let head = std::fs::read_to_string(file).expect("state file");
    let hill = head
        .split_whitespace()
        .find_map(|w| w.strip_prefix("hill="))
        .and_then(|w| w.parse().ok())
        .filter(|h| *h > 0.0)
        .unwrap_or(0.81);
    let (pos, size, own) = cpu::read(file);
    let (pos, size, own) = if tile > 1 {
        cpu::laid_out(&pos, size, own, tile)
    } else {
        (pos, size, own)
    };
    let still = vec![[0.0; 3]; pos.len()];
    let setup = Setup {
        size,
        hill,
        ..WAKES
    };
    let mut p = Patch::new(&ctx.client, setup, &pos, &still).expect("patch");
    let shape = shape.unwrap_or_else(|| Shape::fit(size, pos.len(), hill));
    p.use_mesh(&ctx.client, Some(shape));
    (p, size, own)
}

fn shape_text(p: &Patch) -> String {
    let mesh = p.mesh().expect("mesh");
    format!(
        "n={} nodes {} layers {} spacing {:.2} reach {:.2}",
        p.len(),
        mesh.side(),
        mesh.layers(),
        p.setup().size / mesh.side() as f64,
        mesh.reach()
    )
}

fn name(file: &str) -> &str {
    file.rsplit(['/', '\\']).next().unwrap_or(file)
}

fn pull(ctx: &GpuContext, file: &str, tile: usize, shape: Option<Shape>) {
    let c = &ctx.client;
    let (mut p, size, own) = at_rest(ctx, file, tile, shape);
    for shift in [own, 0.0, 0.25 * size as f32, 0.73 * size as f32] {
        let gpu = p.pull(c, shift as f64);
        let at: Vec<[f32; 3]> = p.bodies(c).pos.iter().map(|q| [q[0], q[1], q[2]]).collect();
        let mesh = p.mesh().expect("mesh");
        let want = cpu::mesh_pull(&at, size, shift, mesh.side(), mesh.layers());
        println!(
            "{} {} shift={:.3}: against the CPU version {}",
            name(file),
            shape_text(&p),
            shift as f64 / size,
            gap(&gpu, &want)
        );
    }
}

fn exact(ctx: &GpuContext, file: &str, tile: usize, shape: Option<Shape>) {
    let (mut p, _, own) = at_rest(ctx, file, tile, shape);
    let gpu = p.pull(&ctx.client, own as f64);
    // Back to the order of the file.
    let mut by_number = vec![[0.0f32; 3]; gpu.len()];
    for (q, f) in p.bodies(&ctx.client).pos.iter().zip(&gpu) {
        by_number[q[3] as usize] = *f;
    }
    let want: Vec<[f64; 3]> = std::fs::read_to_string(format!("{file}.exact64"))
        .expect("run `ring-patch-mesh force FILE` first")
        .lines()
        .map(|l| {
            let mut q = l.split(' ').map(|w| w.parse().expect("number"));
            std::array::from_fn(|_| q.next().expect("three numbers"))
        })
        .collect();
    println!(
        "{} {}: against the endless patch {}",
        name(file),
        shape_text(&p),
        gap(&by_number, &want)
    );
}

/// Which ring to time, and for how many orbits it clumps first.
#[derive(Clone, Copy)]
struct Ring {
    depth: f64,
    hill: f64,
    orbits: u32,
    /// Gravity between all pairs.
    direct: bool,
}

fn time(ctx: &GpuContext, n: usize, shape: Option<Shape>, ring: Ring) {
    let c = &ctx.client;
    let Ring {
        depth,
        hill,
        orbits,
        direct,
    } = ring;
    let size = side(n, depth);
    let (pos, vel) = scatter_start(n, size, hill, 1);
    let setup = Setup {
        size,
        hill,
        ..WAKES
    };
    let mut p = Patch::new(c, setup, &pos, &vel).expect("patch");
    let shape = shape.unwrap_or_else(|| Shape::fit(size, n, hill));
    p.use_mesh(c, (!direct).then_some(shape));
    let batch = |p: &mut Patch, steps: usize| {
        let t = Instant::now();
        (0..steps).for_each(|_| p.step(c));
        sync(ctx);
        t.elapsed().as_secs_f64() * 1e3 / steps as f64
    };
    // A slow card gets fewer steps: about 0.2 s a batch.
    (0..2).for_each(|_| {
        batch(&mut p, 2);
    });
    let steps = ((200.0 / batch(&mut p, 2)) as usize).clamp(1, 50);
    let whole = |p: &mut Patch| {
        let mut wall: Vec<f64> = (0..20).map(|_| batch(p, steps)).collect();
        wall.sort_by(f64::total_cmp);
        format!(
            "{:.3} ms (best {:.3}, worst {:.3} of 20 batches of {steps})",
            wall[10], wall[0], wall[19]
        )
    };
    for orbits in [0, orbits] {
        let what = match orbits {
            0 => "even".into(),
            k => format!("wakes, after {k} orbits"),
        };
        for k in 0..orbits * 500 {
            p.step(c);
            if k % 50 == 0 {
                sync(ctx);
            }
        }
        if direct {
            println!("n={n} {what}, all pairs: step {}", whole(&mut p));
            break;
        }
        let calls = steps.min(20);
        let runs: Vec<[f64; PARTS.len()]> = (0..9).map(|_| p.time_parts(c, calls)).collect();
        let parts: Vec<f64> = (0..PARTS.len())
            .map(|k| {
                let mut v: Vec<f64> = runs.iter().map(|r| r[k]).collect();
                v.sort_by(f64::total_cmp);
                v[4]
            })
            .collect();
        let mesh = p.mesh().expect("mesh");
        let shape = format!(
            "nodes {} layers {} reach {:.2}, {} MB",
            mesh.side(),
            mesh.layers(),
            mesh.reach(),
            mesh.shape().bytes() / 1_000_000
        );
        println!("n={n} {what}, {shape}: step {}", whole(&mut p));
        let list: Vec<String> = PARTS
            .iter()
            .zip(&parts)
            .map(|(n, t)| format!("{n} {t:.3}"))
            .collect();
        println!(
            "   the pull {:.3}: {}",
            parts.iter().sum::<f64>(),
            list.join(", ")
        );
        if ring.orbits == 0 {
            break;
        }
    }
}

/// Which gravity suits this card, for one ring after another, and how long that
/// takes to find out.
fn suits(ctx: &GpuContext, n: usize, ring: Ring) {
    let size = side(n, ring.depth);
    let (pos, vel) = scatter_start(n, size, ring.hill, 1);
    let setup = Setup {
        size,
        hill: ring.hill,
        ..WAKES
    };
    let mut p = Patch::new(&ctx.client, setup, &pos, &vel).expect("patch");
    for _ in 0..3 {
        let clock = Instant::now();
        let fit = fit(&ctx.client, &mut p, ring.hill, &Progress::default()).expect("fit");
        println!(
            "n={n} depth {} hill {}: {fit:.2?}; found out in {:.0} ms",
            ring.depth,
            ring.hill,
            clock.elapsed().as_secs_f64() * 1e3
        );
        let all = try_shapes(&ctx.client, &mut p, ring.hill, &Progress::default());
        println!("   {:.2?}", all.expect("shapes"));
    }
}

/// How long the device is busy with taking memory and data for a large patch.
fn uploads(ctx: &GpuContext) {
    let c = &ctx.client;
    let mut held = Vec::new();
    let mut time = |what: &str, job: &dyn Fn() -> cubecl::server::Handle| {
        let clock = Instant::now();
        held.push(job());
        c.flush().expect("flush");
        println!("{what}: {:.1} ms", clock.elapsed().as_secs_f64() * 1e3);
    };
    let data = vec![1u8; 32_000_000];
    for _ in 0..3 {
        time("take 32 MB", &|| c.empty(32_000_000));
        time("take 67 MB", &|| c.empty(67_108_864));
        time("send 32 MB", &|| c.create_from_slice(&data));
        time("send 4 MB", &|| c.create_from_slice(&data[..4_000_000]));
        time("send 1 MB", &|| c.create_from_slice(&data[..1_000_000]));
    }
    drop(held);
    let clock = Instant::now();
    c.memory_cleanup().expect("cleanup");
    println!(
        "give all back: {:.1} ms",
        clock.elapsed().as_secs_f64() * 1e3
    );
}

/// How long the first call of each part takes, which compiles its kernels, for
/// one shape after another. The driver may know them from an earlier run.
fn first_calls(ctx: &GpuContext) {
    let c = &ctx.client;
    let n = 1000;
    for (log2, layers) in [(7, 16), (8, 40), (9, 16), (10, 16)] {
        let size = 4.0 * f64::from(1u32 << log2);
        let (pos, vel) = scatter_start(n, size, 0.81, 1);
        let mut p = Patch::new(c, Setup { size, ..WAKES }, &pos, &vel).expect("patch");
        p.step(c);
        p.use_mesh(c, Some(Shape { log2, layers }));
        sync(ctx);
        let mut call = |k| {
            let clock = Instant::now();
            p.rehearse_gravity(c, k);
            sync(ctx);
            clock.elapsed().as_secs_f64() * 1e3
        };
        let first: Vec<f64> = (0..PARTS.len()).map(&mut call).collect();
        let list: Vec<String> = PARTS
            .iter()
            .zip(&first)
            .enumerate()
            .map(|(k, (name, ms))| format!("{name} {:.0}", ms - call(k)))
            .collect();
        println!(
            "{} nodes, {layers} layers, ms to compile: {}",
            1 << log2,
            list.join(", ")
        );
    }
}

/// How long the first mesh takes to make, and the next one with another shape.
fn make(ctx: &GpuContext) {
    for (what, layers) in [("first", 16), ("second", 48), ("third", 64)] {
        let clock = Instant::now();
        let mesh = Mesh::new(&ctx.client, 1000.0, Shape { log2: 9, layers });
        sync(ctx);
        println!(
            "the {what} mesh, {} layers: {:.0} ms",
            mesh.layers(),
            clock.elapsed().as_secs_f64() * 1e3
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ctx = GpuContext::new().expect("GPU");
    println!("# {}", ctx.adapter_summary());
    match args.first().map(String::as_str) {
        Some("fft") => fft(&ctx),
        Some("make") => make(&ctx),
        Some("compile") => first_calls(&ctx),
        Some("uploads") => uploads(&ctx),
        Some(what @ ("pull" | "exact" | "time" | "suits")) => {
            let (mut tile, mut shape) = (1, None);
            let mut ring = Ring {
                depth: 0.5,
                hill: WAKES.hill,
                orbits: 5,
                direct: false,
            };
            for a in &args[1..] {
                if let Some(k) = a.strip_prefix("tile=") {
                    tile = k.parse().expect("tile=K");
                } else if a == "direct" {
                    ring.direct = true;
                } else if let Some(k) = a.strip_prefix("orbits=") {
                    ring.orbits = k.parse().expect("orbits=K");
                } else if let Some(k) = a.strip_prefix("depth=") {
                    ring.depth = k.parse().expect("depth=D");
                } else if let Some(k) = a.strip_prefix("hill=") {
                    ring.hill = k.parse().expect("hill=H");
                } else if let Some(k) = a.strip_prefix("nodes=") {
                    let (m, k) = k.split_once(',').expect("nodes=M,LAYERS");
                    let m: u32 = m.parse().expect("nodes");
                    shape = Some(Shape {
                        log2: m.ilog2(),
                        layers: k.parse().expect("layers"),
                    });
                } else if what == "pull" {
                    pull(&ctx, a, tile, shape);
                } else if what == "exact" {
                    exact(&ctx, a, tile, shape);
                } else if what == "suits" {
                    suits(&ctx, a.parse().expect("a number of particles"), ring);
                } else {
                    time(&ctx, a.parse().expect("a number of particles"), shape, ring);
                }
            }
        }
        _ => eprintln!(
            "fft | make | compile | pull FILE... | exact FILE... | time N... | suits N..."
        ),
    }
}
