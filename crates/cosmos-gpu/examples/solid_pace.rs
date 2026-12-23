//! How long a graphics card is busy with solid moons, by its own clock, and
//! whether batches in pieces end like whole ones.
//!
//! Windows resets a driver after two seconds of one submission (ADR-046), so the
//! limits in `solid.rs` and the viewer's `sim.rs` go by these times.
//!
//! ```text
//! cargo run --release -p cosmos-gpu --example solid_pace -- time 1000000 16 64 100
//! cargo run --release -p cosmos-gpu --example solid_pace -- batches 1000000 256 1000
//! cargo run --release -p cosmos-gpu --example solid_pace -- same 1000000 60
//! ```
//!
//! - `time`: single dispatches of so many steps, with 1, 3 and 8 moons and with
//!   eight of the heaviest. One that the last says would take longer than a second
//!   is left out.
//! - `batches`: so many batches of one step, as a seek takes them, in pieces as they
//!   are and as other kernels get them, and the longest of a piece alone.
//! - `same`: for so many seconds with 1, 2, 3 and 8 moons, batches whole and in
//!   pieces, from one state. A checksum over every word that a step changes. The
//!   driver may try other versions of a kernel meanwhile
//!   (research/notes/ring-rounding.md).

use cosmos_core::Vec3;
use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Header};
use cosmos_core::run4::{MoonState, TracerMethod};
use cosmos_core::session::RingBackend;
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::View;
use cosmos_gpu::ring_session::GpuRing;
use cosmos_gpu::solid::MOST_WORK;
use cosmos_reference::moons::Moon;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

/// `count` moons in the ring, the first on its way through it.
fn moons(count: u32, gm: f64) -> Vec<MoonState> {
    let each = (0..count).map(|k| {
        let (s, c) = (k as f64 / count as f64 * std::f64::consts::TAU).sin_cos();
        let d = 0.5 + 0.055 * k as f64;
        let mut m = Moon::circular(k, gm, Vec3::new(d * c, d * s, 0.0), 1.0);
        if k == 0 {
            m.v = m.v * 1.1;
        }
        m.state()
    });
    each.collect()
}

fn view(k: u64) -> View {
    let mut m = [0.0f32; 16];
    (m[0], m[5], m[10], m[15]) = (0.55, 0.98, -0.01, 1.0);
    View {
        view_proj: m,
        eye: [0.0, 0.0, 50.0],
        planet_radius: 0.26,
        moon_radius: 0.022,
        tau: 1e-5 * k as f64,
        size: (1920, 1080),
        radial: false,
        gain: 100.0,
    }
}

/// Milliseconds that the card spends on `work`.
fn took(ctx: &GpuContext, work: impl FnOnce() + Send) -> f64 {
    let ((), prof) = ctx.client.profile(work, "steps").expect("profile");
    let took = cubecl::future::block_on(prof.resolve()).expect("a clock");
    took.duration().as_secs_f64() * 1e3
}

/// A ring some steps after these moons came into it.
fn ring(ctx: &GpuContext, n: u64, count: u32, gm: f64) -> GpuRing {
    let (h, sc) = Header::ring_scenario(12, n).expect("ring");
    let mut ring = GpuRing::new(ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, None).expect("ring");
    ring.set_method(TracerMethod::Solid).expect("solid");
    ring.start_moons(&moons(count, gm)).expect("moons");
    for _ in 0..20 {
        ring.advance(4).expect("advance");
        cubecl::future::block_on(ctx.client.sync()).expect("sync");
    }
    ring
}

fn left(ring: &GpuRing) -> usize {
    ring.sim.moons().map_or(0, |m| m.list.len())
}

const KINDS: [(u32, f64); 4] = [(1, 1e-5), (3, 1e-5), (8, 1e-6), (8, 3e-4)];

fn time(ctx: &GpuContext, n: u64, steps: &[u64]) {
    // Every call in one dispatch.
    MOST_WORK.store(u64::MAX, Relaxed);
    for (count, gm) in KINDS {
        let mut ring = ring(ctx, n, count, gm);
        let mut each = took(ctx, || ring.advance(4).expect("advance")) / 4.0;
        print!("{count} moons of {gm:e}:");
        for draw in [false, true] {
            for &steps in steps {
                if each * steps as f64 > 1000.0 {
                    print!("  {steps}: left out");
                    continue;
                }
                let calls = (1..4).map(|k| {
                    took(ctx, || {
                        if draw {
                            ring.sim.want_image(view(k));
                        }
                        ring.advance_batches(&[steps], draw).expect("advance");
                    })
                });
                let ms = calls.fold(0.0, f64::max);
                each = ms / steps as f64;
                let what = if draw { "+draw" } else { "" };
                print!("  {steps}{what}: {ms:.0} ms ({each:.2} each)");
            }
        }
        println!("; {} left", left(&ring));
    }
}

fn batches(ctx: &GpuContext, n: u64, all: &[u64]) {
    let usual = MOST_WORK.load(Relaxed);
    println!("{} million tracer-steps to a piece", usual / 1_000_000);
    for (count, gm) in KINDS {
        let mut ring = ring(ctx, n, count, gm);
        // Each piece alone: none is longer than this many steps.
        let piece = (usual / n.min(8_000_000)).clamp(1, 1024);
        let longest = (0..4).map(|_| took(ctx, || ring.advance(piece).expect("advance")));
        let longest = longest.fold(0.0, f64::max);
        print!("{count} moons of {gm:e}: a piece of {piece} {longest:.0} ms;");
        for &steps in all {
            for work in [usual, 1_000_000_000] {
                // Not in one submission of more than a second.
                let whole = longest * work.min(steps * n) as f64 / (piece * n) as f64;
                if whole > 1000.0 {
                    continue;
                }
                MOST_WORK.store(work, Relaxed);
                let before = ring.sim.dispatches;
                let lot = vec![1; steps as usize];
                let ms = (0..6)
                    .map(|_| took(ctx, || ring.advance_batches(&lot, false).expect("advance")));
                let mut ms: Vec<f64> = ms.collect();
                ms.sort_by(f64::total_cmp);
                let pieces = (ring.sim.dispatches - before) / 6;
                print!("  {steps}: {:.1} ms in {pieces} dispatches", ms[2]);
            }
        }
        MOST_WORK.store(usual, Relaxed);
        println!("; {} left", left(&ring));
    }
}

fn same(ctx: &GpuContext, n: u64, seconds: f64) {
    let client = &ctx.client;
    let mut wrong = 0;
    for (count, gm) in [(1, 1e-5), (2, 1e-5), (3, 1e-5), (8, 1e-6)] {
        let mut ring = ring(ctx, n, count, gm);
        let start = ring.sim.snapshot(client).expect("snapshot");
        let lot = [61, 1, 40, 3];
        let end = |ring: &mut GpuRing, steps: u64| {
            MOST_WORK.store(steps.saturating_mul(n), Relaxed);
            ring.sim.restore(client, &start);
            let before = ring.sim.dispatches;
            ring.advance_batches(&lot, false).expect("advance");
            let dispatches = ring.sim.dispatches - before;
            (ring.sim.checksum_live(client), dispatches)
        };
        let whole = end(&mut ring, 1024);
        let (mut rounds, mut differ) = (0u64, 0u64);
        let since = Instant::now();
        while since.elapsed().as_secs_f64() < seconds {
            for steps in [1024, 25, 7, 1] {
                let now = end(&mut ring, steps);
                assert_eq!(now.1 > whole.1, steps < 1024, "{now:?} {whole:?}");
                differ += (now.0 != whole.0) as u64;
                rounds += 1;
            }
        }
        wrong += differ;
        println!(
            "{count} moons, {n} tracers: {rounds} rounds of {} steps, {differ} differ; {} left",
            lot.iter().sum::<u64>(),
            left(&ring)
        );
    }
    assert_eq!(wrong, 0);
}

fn main() {
    let ctx = GpuContext::new().expect("GPU");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |s: &String| s.parse::<u64>().expect("a number");
    let [what, n, rest @ ..] = &args[..] else {
        panic!("time TRACERS STEPS..., batches TRACERS STEPS... or same TRACERS SECONDS");
    };
    let (n, rest) = (number(n), rest.iter().map(number).collect::<Vec<_>>());
    println!("{}, {n} tracers", ctx.adapter_summary());
    match what.as_str() {
        "time" => time(&ctx, n, &rest),
        "batches" => batches(&ctx, n, &rest),
        "same" => same(&ctx, n, rest[0] as f64),
        other => panic!("{other}?"),
    }
}
