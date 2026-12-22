//! Exploration (Tier 2): what steps about the moon cost on the GPU, and a
//! picture of what they change. See `research/notes/near-moon.md`.
//!
//! ```text
//! cargo run --release -p cosmos-gpu --example near_cost -- time 1000000,50000000 12
//! cargo run --release -p cosmos-gpu --example near_cost -- time 1000000 12 256 1024
//! cargo run --release -p cosmos-gpu --example near_cost -- pictures OUT
//! ```
//!
//! Times whole calls from the first command to an idle GPU, today's kernel and
//! the trial in turn on the same ring.

use cosmos_core::Vec3;
use cosmos_core::replay::{CloseRule, ENCOUNTER_HILL_FACTOR, Header};
use cosmos_core::session::RingBackend;
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::{CHUNK, View};
use cosmos_gpu::ring_session::GpuRing;
use cosmos_reference::moons::Moon;
use std::time::Instant;

const TAU: f64 = std::f64::consts::TAU;

/// The whole ring from above.
fn view(scale: [f32; 2], size: (u32, u32), tau: f64) -> View {
    let mut m = [0.0f32; 16];
    (m[0], m[5], m[10], m[15]) = (scale[0], scale[1], -0.01, 1.0);
    View {
        view_proj: m,
        eye: [0.0, 0.0, 50.0],
        planet_radius: 0.0,
        moon_radius: 0.0,
        tau,
        size,
        radial: false,
        gain: 100.0,
    }
}

/// Put the ring's moon on an orbit of size `a` and eccentricity `e`, at its
/// farthest point, with mass `gm`: what a throw in the viewer does.
fn place(ring: &mut GpuRing, gm: f64, a: f64, e: f64) {
    let far = a * (1.0 + e);
    let v = Moon::circular(0, gm, Vec3::new(far, 0.0, 0.0), 1.0).v * (1.0 - e).sqrt();
    let rule = CloseRule::Mark;
    let sim = &mut ring.sim;
    sim.set_moon_gm(gm).expect("mass");
    sim.move_moon(Vec3::new(far, 0.0, 0.0), v, rule)
        .expect("move");
    let hill = (gm / 3.0).cbrt() * rule.hill_distance(far, a, e);
    ring.sim.encounter_radius = ENCOUNTER_HILL_FACTOR * hill;
    let client = ring.client().clone();
    ring.sim.reset_closest(&client);
}

fn time(ctx: &GpuContext, n: u64, rounds: usize, more: &[u64]) {
    let (h, sc) = Header::ring_scenario(12, n).expect("ring");
    let new = GpuRing::compact(ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, CHUNK);
    let mut ring = new.expect("ring");
    drop(sc);
    let client = ctx.client.clone();
    let sync = || cubecl::future::block_on(client.sync()).expect("sync");
    let fresh = ring.sim.snapshot(&client).expect("snapshot");
    // Steps in one call, and whether it draws.
    let mut calls = vec![(1u64, true), (12, true), (1, false), (64, false)];
    if !more.is_empty() {
        calls = more.iter().map(|&steps| (steps, true)).collect();
    }
    println!("\n{n} tracers, {rounds} rounds, ms: least / median, today and trial");
    for (name, gm, a, e) in [
        ("own mass, parked", 1e-5, 0.7, 0.0),
        ("own mass, thrown", 1e-5, 0.7, 0.2),
        ("heaviest, parked", 3e-4, 0.7, 0.0),
        ("heaviest, thrown", 3e-4, 0.7, 0.2),
    ] {
        ring.sim.restore(&client, &fresh);
        place(&mut ring, gm, a, e);
        let before = ring.sim.snapshot(&client).expect("snapshot");
        let mut ms = vec![[Vec::new(), Vec::new()]; calls.len()];
        for round in 0..=rounds {
            for near in [false, true] {
                ring.sim.restore(&client, &before);
                if near {
                    ring.sim.use_near_kernel(&client, true);
                }
                // Compiles the kernels in round 0, and raises the clocks.
                let first = Instant::now();
                for draw in [true, false] {
                    if draw {
                        ring.sim.want_image(view([0.55, 0.98], (1920, 1080), 0.0));
                    }
                    ring.advance_batches(&[24], draw).expect("advance");
                }
                sync();
                if round == 0 && gm == 1e-5 && e == 0.0 {
                    let ms = first.elapsed().as_secs_f64() * 1e3;
                    let which = if near { "the trial" } else { "today's kernel" };
                    println!("first calls of {which}, 48 steps: {ms:.0} ms");
                }
                for (k, &(steps, draw)) in calls.iter().enumerate() {
                    let t = Instant::now();
                    if draw {
                        let tau = 1e-5 * (k + 1) as f64;
                        ring.sim.want_image(view([0.55, 0.98], (1920, 1080), tau));
                    }
                    ring.advance_batches(&[steps], draw).expect("advance");
                    sync();
                    if round > 0 {
                        ms[k][near as usize].push(t.elapsed().as_secs_f64() * 1e3);
                    }
                }
            }
        }
        print!("{name:18}");
        for ((steps, draw), v) in calls.iter().zip(&mut ms) {
            let mid = v.each_mut().map(|v| {
                v.sort_by(f64::total_cmp);
                (v[0], v[v.len() / 2])
            });
            print!(
                "  {steps}{}: {:.2}/{:.2} {:.2}/{:.2} x{:.2}",
                if *draw { "+draw" } else { "" },
                mid[0].0,
                mid[0].1,
                mid[1].0,
                mid[1].1,
                mid[1].1 / mid[0].1
            );
        }
        println!();
    }
}

/// The ring today and with the trial after 20 periods, as the light counters:
/// u32, two planes (unmarked, marked) of 1100 × 1100.
fn pictures(ctx: &GpuContext, dir: &str) {
    let (h, sc) = Header::ring_scenario(12, 20_000_000).expect("ring");
    let steps = (20.0 * TAU / h.dt).round() as u64;
    std::fs::create_dir_all(dir).expect("folder");
    for (name, gm, a, e) in [
        ("parked", 3e-4, 0.7, 0.0),
        ("own", 1e-5, 0.7, 0.0),
        ("throw", 3e-4, 0.7, 0.2),
    ] {
        for near in [false, true] {
            let new = GpuRing::compact(ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, CHUNK);
            let mut ring = new.expect("ring");
            place(&mut ring, gm, a, e);
            if near {
                ring.sim.use_near_kernel(&ctx.client, true);
            }
            let mut left = steps;
            while left > 0 {
                let now = left.min(40);
                left -= now;
                if left == 0 {
                    ring.sim.want_image(view([0.8, 0.8], (1100, 1100), 0.0));
                }
                ring.advance_batches(&[now], left == 0).expect("advance");
            }
            let image = ring
                .sim
                .image(&ctx.client, view([0.8, 0.8], (1100, 1100), 0.0));
            let bytes = ctx.client.read_one(image.expect("large")).expect("read");
            let kind = if near { "trial" } else { "today" };
            std::fs::write(format!("{dir}/{name}-{kind}.u32"), &bytes[..]).expect("write");
            let sum = ring.sim.summary(&ctx.client);
            println!(
                "{name}, {kind}: {} lost, {} marked of 20M; moon at {:?}",
                sum.lost_tracers,
                sum.marked_tracers,
                ring.sim.moon_relative(steps as f64 * h.dt)
            );
        }
    }
}

fn main() {
    let ctx = GpuContext::new().expect("GPU");
    println!("{}", ctx.adapter_summary());
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["time", sizes, rounds, ref more @ ..] => {
            let more: Vec<u64> = more.iter().map(|s| s.parse().expect("steps")).collect();
            for n in sizes.split(',') {
                let (n, rounds) = (n.parse().expect("a size"), rounds.parse().expect("rounds"));
                time(&ctx, n, rounds, &more);
            }
        }
        ["pictures", dir] => pictures(&ctx, dir),
        _ => panic!("time SIZE[,SIZE] ROUNDS [STEPS ...], or pictures OUT"),
    }
}
