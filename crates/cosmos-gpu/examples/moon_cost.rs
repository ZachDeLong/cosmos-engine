//! Exploration (Tier 2) for ADR-040: what each extra moon costs. See
//! `research/notes/several-moons.md`.
//!
//! ```text
//! cargo run --release -p cosmos-gpu --example moon_cost -- 1000000 50000000
//! cargo run --release -p cosmos-gpu --example moon_cost -- pictures OUT
//! ```
//!
//! Times whole calls from the first command to an idle GPU. `shipped` is
//! today's large-ring kernel with its one moon.

use cosmos_core::Vec3;
use cosmos_core::replay::Header;
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::{CHUNK, View};
use cosmos_gpu::moons::MoonRing;
use cosmos_reference::moons::{MAX_MOONS, Moon};
use std::time::Instant;

/// Light moons on spaced orbits, so that none ends and few tracers are lost.
fn moons(n: usize) -> Vec<Moon> {
    let one = |k: usize| {
        let (s, c) = (0.31 * k as f64 * std::f64::consts::TAU).sin_cos();
        let d = 0.5 + 0.06 * k as f64;
        Moon::circular(k as u32, 1e-7, Vec3::new(d * c, d * s, 0.0), 1.0)
    };
    (0..n).map(one).collect()
}

/// The whole ring from above at 1080p.
fn view() -> View {
    let mut m = [0.0f32; 16];
    (m[0], m[5], m[10], m[15]) = (0.55, 0.98, -0.01, 1.0);
    View {
        view_proj: m,
        eye: [0.0, 0.0, 50.0],
        planet_radius: 0.26,
        moon_radius: 0.022,
        tau: 0.0,
        size: (1920, 1080),
        radial: false,
        gain: 100.0,
    }
}

/// Four rings of 4M tracers from above, as the light counters: u32, two planes
/// (unmarked, marked) of 1000 × 1000.
fn pictures(ctx: &GpuContext, dir: &str) {
    let at = |id: u32, gm: f64, d: f64, turn: f64, speed: f64| {
        let (s, c) = (turn * std::f64::consts::TAU).sin_cos();
        let mut m = Moon::circular(id, gm, Vec3::new(d * c, d * s, 0.0), 1.0);
        m.v = m.v * speed;
        m
    };
    let light = |k: u32| at(k, 1e-6, 0.50 + 0.06 * k as f64, 0.31 * k as f64, 1.0);
    let sets = [
        (
            "two",
            vec![at(0, 1e-5, 0.62, 0.0, 1.0), at(1, 1e-5, 0.78, 0.3, 1.0)],
        ),
        ("eight", (0..8).map(light).collect()),
        (
            "sharing",
            vec![at(0, 1e-5, 0.7, 0.0, 1.0), at(1, 3e-6, 0.7035, 0.5, 1.0)],
        ),
        (
            "thrown",
            vec![at(0, 1e-5, 0.7, 0.7, 1.0), at(1, 1e-5, 0.62, 0.0, 1.1)],
        ),
    ];
    let (h, sc) = Header::ring_scenario(12, 4_000_000).expect("ring");
    let steps = (20.0 * std::f64::consts::TAU / h.dt).round() as u64;
    for (name, list) in sets {
        let ring = MoonRing::new(ctx, &sc, h.dt, CHUNK).expect("ring");
        let mut ring = ring.with_moons(list);
        let mut v = view();
        (v.view_proj[0], v.view_proj[5], v.size) = (1.05, 1.05, (1000, 1000));
        ring.advance(&[steps], Some(v)).expect("advance");
        let (image, _) = ring.image().expect("drawn");
        let bytes = ctx.client.read_one(image.clone()).expect("read");
        std::fs::create_dir_all(dir).expect("folder");
        std::fs::write(format!("{dir}/{name}.u32"), &bytes[..]).expect("write");
    }
}

/// Milliseconds from the first command to an idle GPU.
fn time(ring: &mut MoonRing, steps: u64, draw: bool) -> f64 {
    let client = ring.ring.client().clone();
    cubecl::future::block_on(client.sync()).expect("sync");
    let t = Instant::now();
    let ended = ring.advance(&[steps], draw.then(view)).expect("advance");
    cubecl::future::block_on(client.sync()).expect("sync");
    assert!(ended.is_empty());
    t.elapsed().as_secs_f64() * 1e3
}

fn main() {
    let ctx = GpuContext::new().expect("GPU");
    println!("{}", ctx.adapter_summary());
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [what, dir] = &args[..]
        && what == "pictures"
    {
        return pictures(&ctx, dir);
    }
    // Steps in one call, and whether it draws.
    let calls = [(1, false), (1, true), (32, false), (256, false)];
    let counts = [0, 1, 2, 3, 4, 6, MAX_MOONS];
    for n in args {
        let n: u64 = n.parse().expect("tracers");
        let (h, sc) = Header::ring_scenario(12, n).expect("ring");
        let mut ring = MoonRing::new(&ctx, &sc, h.dt, CHUNK).expect("ring");
        drop(sc);
        let start = ring.save().expect("snapshot");
        let rounds = if n > 5_000_000 { 12 } else { 40 };
        let mut ms = vec![vec![Vec::new(); calls.len()]; counts.len()];
        // Every count in every round, so a slow spell hits them all. The first
        // round compiles the kernels.
        for round in 0..=rounds {
            for (c, &m) in counts.iter().enumerate() {
                ring.restore(&start);
                if m > 0 {
                    ring = ring.with_moons(moons(m));
                }
                // Raises the clocks after the pause.
                let first = time(&mut ring, 32, false);
                if round == 0 {
                    println!("first call with {m} moons: {first:.0} ms");
                }
                for (k, &(steps, draw)) in calls.iter().enumerate() {
                    let t = time(&mut ring, steps, draw);
                    if round > 0 {
                        ms[c][k].push(t);
                    }
                }
            }
        }
        println!(
            "\n{n} tracers, {rounds} rounds: least / median ms. 0 moons = the shipped kernel with one."
        );
        println!(
            "moons         1 step    1 step + draw         32 steps        256 steps   ns/tracer-step (256)"
        );
        for (c, m) in counts.iter().enumerate() {
            print!("{m:5}");
            for v in &mut ms[c] {
                v.sort_by(f64::total_cmp);
                print!(" {:7.2} /{:7.2}", v[0], v[v.len() / 2]);
            }
            println!("   {:.5}", ms[c][3][0] * 1e6 / (256 * n) as f64);
        }
    }
}
