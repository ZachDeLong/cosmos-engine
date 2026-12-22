//! Exploration (Tier 2) for ADR-040: what each extra moon costs. See
//! `research/notes/several-moons.md`.
//!
//! ```text
//! cargo run --release -p cosmos-gpu --example moon_cost -- 1000000 50000000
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

/// Median milliseconds of one call.
fn time(ring: &mut MoonRing, steps: u64, draw: bool, repeats: usize) -> f64 {
    let client = ring.ring.client().clone();
    let mut ms = Vec::new();
    for k in 0..repeats + 2 {
        cubecl::future::block_on(client.sync()).expect("sync");
        let t = Instant::now();
        let ended = ring.advance(&[steps], draw.then(view)).expect("advance");
        cubecl::future::block_on(client.sync()).expect("sync");
        assert!(ended.is_empty());
        // The first calls compile the kernel.
        if k > 1 {
            ms.push(t.elapsed().as_secs_f64() * 1e3);
        }
    }
    ms.sort_by(f64::total_cmp);
    ms[ms.len() / 2]
}

fn main() {
    let ctx = GpuContext::new().expect("GPU");
    println!("{}", ctx.adapter_summary());
    for n in std::env::args().skip(1) {
        let n: u64 = n.parse().expect("tracers");
        let (h, sc) = Header::ring_scenario(12, n).expect("ring");
        let mut ring = Some(MoonRing::new(&ctx, &sc, h.dt, CHUNK).expect("ring"));
        drop(sc);
        let repeats = if n > 5_000_000 { 15 } else { 41 };
        println!("\n{n} tracers, median of {repeats}, ms");
        println!(
            "{:14} {:>9} {:>9} {:>9} {:>14}",
            "moons", "1 step", "1 + draw", "32 steps", "ns/tracer-step"
        );
        let row = |what: &str, ring: &mut MoonRing| {
            let one = time(ring, 1, false, repeats);
            let draw = time(ring, 1, true, repeats);
            let many = time(ring, 32, false, repeats);
            let each = many * 1e6 / (32 * n) as f64;
            println!("{what:14} {one:9.3} {draw:9.3} {many:9.3} {each:14.5}");
        };
        let start = ring.as_mut().and_then(MoonRing::save).expect("snapshot");
        row("shipped", ring.as_mut().expect("ring"));
        for m in [1, 2, 3, 4, 6, MAX_MOONS] {
            let mut r = ring.take().expect("ring");
            r.restore(&start);
            r = r.with_moons(moons(m));
            row(&m.to_string(), &mut r);
            ring = Some(r);
        }
        // Again last, to see drift.
        let mut r = ring.take().expect("ring");
        r.restore(&start);
        row("shipped again", &mut r);
    }
}
