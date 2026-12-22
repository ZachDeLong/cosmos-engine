//! The four tests of the first ring patch step (docs/RING-PATCH.md, section
//! 6). No window. Results are in research/notes/ring-patch-gpu.md.
//!
//! ```sh
//! cargo run --release -p cosmos-gpu --example ring_patch -- check 0.5
//! cargo run --release -p cosmos-gpu --example ring_patch -- time 1.5 1000000
//! ```
//!
//! `check TAU [N] [SETTLE] [ORBITS]`: touching pairs against the CPU model,
//! dispersion and viscosity, and a second run compared bit for bit.
//! `time TAU N...`: milliseconds per step, and of each pass.

#[path = "../tests/patch_cpu/mod.rs"]
mod cpu;

use cosmos_gpu::GpuContext;
use cosmos_gpu::patch::{Bodies, PASSES, Patch, Setup, side};
use std::time::Instant;

const STEPS: u32 = 500;
/// Steps between samples of the velocities.
const EVERY: u32 = 50;

fn sync(ctx: &GpuContext) {
    cubecl::future::block_on(ctx.client.sync()).expect("sync");
}

fn setup(size: f64, measure: bool) -> Setup {
    Setup {
        size,
        steps: STEPS,
        restitution: 0.5,
        measure,
    }
}

fn median(v: &mut [f64], at: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * at).round() as usize]
}

/// Test 1. Leaves the patch's state as it was, in another memory order.
fn pairs(ctx: &GpuContext, patch: &mut Patch, size: f64, shifts: &[f64], what: &str) -> usize {
    let mut wrong = 0;
    for &shift in shifts {
        let gpu = patch.touching(&ctx.client, shift).expect("pairs");
        let b = patch.bodies(&ctx.client).by_number();
        let pos: Vec<[f32; 3]> = b.pos.iter().map(|p| [p[0], p[1], p[2]]).collect();
        let cpu = cpu::touching(&pos, size, shift as f32);
        let across = |v: &[[u32; 2]]| {
            v.iter()
                .filter(|p| cpu::gap(&pos, **p, size, shift as f32).1)
                .count()
        };
        let odd: Vec<_> = cpu
            .iter()
            .filter(|p| gpu.binary_search(p).is_err())
            .chain(gpu.iter().filter(|p| cpu.binary_search(p).is_err()))
            .collect();
        println!(
            "pairs {what} shift={shift:.3}: cpu {} gpu {} across the sliding edge {} different {}",
            cpu.len(),
            gpu.len(),
            across(&cpu),
            odd.len()
        );
        for p in &odd {
            let (gap, edge) = cpu::gap(&pos, **p, size, shift as f32);
            println!("  {p:?} gap {gap:.3e} across={edge}");
        }
        wrong += odd.len();
    }
    wrong
}

/// Dispersion tensor (xx, yy, zz, xy) about the mean motion.
fn spread(b: &Bodies) -> [f64; 4] {
    let n = b.vel.len() as f64;
    let mean: [f64; 3] =
        std::array::from_fn(|k| b.vel.iter().map(|v| v[k] as f64).sum::<f64>() / n);
    let mut s = [0.0; 4];
    for v in &b.vel {
        let d: [f64; 3] = std::array::from_fn(|k| v[k] as f64 - mean[k]);
        for (q, a) in s
            .iter_mut()
            .zip([d[0] * d[0], d[1] * d[1], d[2] * d[2], d[0] * d[1]])
        {
            *q += a / (n - 1.0);
        }
    }
    s
}

fn bits(b: &Bodies) -> Vec<[u32; 4]> {
    let all = b.pos.iter().chain(&b.vel);
    all.map(|v| v.map(f32::to_bits)).collect()
}

fn check(ctx: &GpuContext, tau: f64, n: usize, settle: u32, orbits: u32) {
    let c = &ctx.client;
    let size = side(n, tau);
    let (pos, vel) = cpu::start(tau, size, 1);
    assert_eq!(pos.len(), n);
    println!("# tau={tau} n={n} size={size:.4} steps={STEPS} settle={settle} orbits={orbits}");
    let new = || Patch::new(c, setup(size, true), &pos, &vel).expect("patch");

    let shifts = [0.0, 0.31 * size, 0.5 * size, 0.99999 * size];
    let mut wrong = pairs(ctx, &mut new(), size, &shifts, "at the start");

    let clock = Instant::now();
    let mut p = new();
    for _ in 0..settle * STEPS {
        p.step(c);
    }
    p.tally(c);
    let blocks = 10;
    let mut rows = Vec::new();
    for _ in 0..blocks {
        let mut s = [0.0; 4];
        let steps = orbits * STEPS / blocks;
        for k in 1..=steps {
            p.step(c);
            if k % EVERY == 0 {
                for (a, b) in s.iter_mut().zip(spread(&p.bodies(c))) {
                    *a += b * (EVERY as f64 / steps as f64);
                }
            }
        }
        let (flow, hits) = p.tally(c);
        let per = n as f64 * steps as f64;
        let nu = 2.0 / 3.0 * (s[3] + flow / (per * p.dt()));
        let c2 = (s[0] + s[1] + s[2]) / 3.0;
        rows.push([c2, nu, s[0], s[1], s[2], s[3], hits * STEPS as f64 / per]);
    }
    let names = ["c2", "nu", "Wxx", "Wyy", "Wzz", "Wxy", "rate"];
    let mean = |r: &[[f64; 7]], k: usize| r.iter().map(|q| q[k]).sum::<f64>() / r.len() as f64;
    let mut line = String::from("physics");
    for (k, name) in names.iter().enumerate() {
        let m = mean(&rows, k);
        let var = rows.iter().map(|q| (q[k] - m).powi(2)).sum::<f64>();
        let e = (var / (blocks * (blocks - 1)) as f64).sqrt();
        line += &format!(" {name}={m:.4}~{e:.4}");
    }
    let (a, b) = rows.split_at(blocks as usize / 2);
    println!("{line} halves={:.4}/{:.4}", mean(a, 0), mean(b, 0));
    println!("first run took {:.1} s", clock.elapsed().as_secs_f64());

    let first = p.bodies(c);
    let mut again = new();
    for _ in 0..p.steps_done() {
        again.step(c);
    }
    let same = bits(&first) == bits(&again.bodies(c));
    println!(
        "second run after {} steps: same bits {same}",
        p.steps_done()
    );

    let mut shifts = shifts.to_vec();
    shifts.push(p.shift() as f64);
    wrong += pairs(ctx, &mut p, size, &shifts, "settled");
    println!("different pairs in all: {wrong}");
}

fn time(ctx: &GpuContext, tau: f64, n: usize) {
    let c = &ctx.client;
    let size = side(n, tau);
    let (pos, vel) = cpu::start(tau, size, 1);
    let mut p = Patch::new(c, setup(size, false), &pos, &vel).expect("patch");
    for k in 0..5 * STEPS {
        p.step(c);
        if k % 100 == 0 {
            sync(ctx);
        }
    }
    let s = spread(&p.bodies(c));
    sync(ctx);
    let mut wall = Vec::new();
    for _ in 0..20 {
        let t = Instant::now();
        for _ in 0..100 {
            p.step(c);
        }
        sync(ctx);
        wall.push(t.elapsed().as_secs_f64() * 10.0);
    }
    let (_, device) = c
        .profile(|| (0..100).for_each(|_| p.step(c)), "100 steps")
        .expect("profile");
    let device = cubecl::future::block_on(device.resolve()).expect("device timing");
    let device = device.duration().as_secs_f64() * 10.0;
    let mut passes = vec![Vec::new(); PASSES.len()];
    for _ in 0..60 {
        for (v, t) in passes.iter_mut().zip(p.step_timed(c)) {
            v.push(t);
        }
    }
    let parts: Vec<String> = PASSES
        .iter()
        .zip(&mut passes)
        .map(|(name, v)| format!("{name} {:.3}", median(v, 0.5)))
        .collect();
    println!(
        "time tau={tau} n={n}: {:.3} ms per step (best {:.3}, worst {:.3} of 20 batches of 100), GPU clock {device:.3}, c2={:.3} | {}",
        median(&mut wall, 0.5),
        median(&mut wall, 0.0),
        median(&mut wall, 1.0),
        (s[0] + s[1] + s[2]) / 3.0,
        parts.join(", ")
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |k: usize| args.get(k).and_then(|a| a.parse::<f64>().ok());
    let (Some(what), Some(tau)) = (args.first(), number(1)) else {
        eprintln!("check TAU [N] [SETTLE] [ORBITS] | time TAU N...");
        std::process::exit(2);
    };
    let ctx = GpuContext::new().expect("GPU");
    println!("# {}", ctx.adapter_summary());
    let whole = |k: usize, or: f64| number(k).unwrap_or(or);
    match what.as_str() {
        "check" => check(
            &ctx,
            tau,
            whole(2, 1e5) as usize,
            whole(3, 50.0) as u32,
            whole(4, 50.0) as u32,
        ),
        "time" => {
            for k in 2..args.len() {
                time(&ctx, tau, whole(k, 1e6) as usize);
            }
        }
        _ => eprintln!("unknown command {what}"),
    }
}
