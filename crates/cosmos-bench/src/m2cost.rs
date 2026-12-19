//! Milestone 2 development costs (docs/MILESTONE-2-PLAN.md): the GPU radial
//! histogram per sample, and lockstep stepping of a primary and a control
//! ring. Development numbers only: no release floor or claim rests on them.
//!
//! ```text
//! cosmos-bench m2-cost [--out target/milestone2/m2-cost.json]
//! ```

use crate::metadata;
use cosmos_core::scenario::ring_fixture;
use cosmos_gpu::GpuContext;
use cosmos_gpu::profile::Profiler;
use cosmos_gpu::ring::RingSim;
use cosmos_gpu::ring_session::hill_radius;
use serde::Serialize;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

const SIZES: [usize; 2] = [100_000, 1_000_000];
/// Steps per frame for the lockstep rows: the viewer's 960 fps operating
/// point needs about 1; a 60 fps display owes about 16 at the same rate.
const FRAME_STEPS: [u64; 3] = [1, 8, 16];
const REPS: usize = 60;

#[derive(Serialize)]
struct HistRow {
    tracers: usize,
    device_ms_median: f64,
    device_ms_p95: f64,
    wall_ms_median: f64,
    wall_ms_p95: f64,
    readback_bytes: usize,
}

#[derive(Serialize)]
struct StepRow {
    tracers: usize,
    steps_per_frame: u64,
    /// Device time of the submitted work (ephemeris upload and kernel).
    single_device_ms_median: f64,
    lockstep_device_ms_median: f64,
    lockstep_over_single: f64,
}

#[derive(Serialize)]
struct Report {
    note: &'static str,
    metadata: metadata::Metadata,
    histogram: Vec<HistRow>,
    stepping: Vec<StepRow>,
}

fn pct(v: &mut [f64], q: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * q).round() as usize]
}

fn sync(ctx: &GpuContext) {
    cubecl::future::block_on(ctx.client.sync()).expect("sync");
}

fn sim(ctx: &GpuContext, n: usize) -> RingSim {
    let sc = ring_fixture(n, 12, true);
    RingSim::new(ctx, &sc, sc.period / 16.0, 3.0 * hill_radius(1e-5, 1.0)).expect("ring")
}

pub fn run(args: &[String]) -> ExitCode {
    let mut out = PathBuf::from("target/milestone2/m2-cost.json");
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => out = PathBuf::from(it.next().expect("--out needs a path")),
            other => {
                eprintln!("unknown argument {other}\nusage: cosmos-bench m2-cost [--out PATH]");
                return ExitCode::from(2);
            }
        }
    }
    let ctx = match GpuContext::new() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("no Vulkan GPU: {e}");
            return ExitCode::FAILURE;
        }
    };
    let prof = Profiler::new(&ctx.client);
    let mut histogram = Vec::new();
    let mut stepping = Vec::new();
    for &n in &SIZES {
        let mut a = sim(&ctx, n);
        a.advance(&ctx.client, 64);
        // Warm up.
        for _ in 0..5 {
            prof.histogram(&ctx.client, &a).unwrap();
        }
        let mut dev = Vec::new();
        for _ in 0..REPS {
            sync(&ctx);
            let (_, p) = ctx
                .client
                .profile(
                    || {
                        prof.launch(&ctx.client, &a).unwrap();
                    },
                    "radial_hist",
                )
                .expect("profile");
            let t = cubecl::future::block_on(p.resolve()).expect("device timing");
            dev.push(t.duration().as_secs_f64() * 1e3);
        }
        let mut wall = Vec::new();
        for _ in 0..REPS {
            sync(&ctx);
            let t = Instant::now();
            let h = prof.histogram(&ctx.client, &a).unwrap();
            wall.push(t.elapsed().as_secs_f64() * 1e3);
            assert_eq!(h.hist.total(), n as u64);
        }
        let row = HistRow {
            tracers: n,
            device_ms_median: pct(&mut dev.clone(), 0.5),
            device_ms_p95: pct(&mut dev, 0.95),
            wall_ms_median: pct(&mut wall.clone(), 0.5),
            wall_ms_p95: pct(&mut wall, 0.95),
            readback_bytes: cosmos_reference::profile::COUNTERS * 4,
        };
        println!(
            "histogram n={n}: device {:.3} ms median ({:.3} p95), end-to-end with readback {:.3} ms median ({:.3} p95)",
            row.device_ms_median, row.device_ms_p95, row.wall_ms_median, row.wall_ms_p95
        );
        histogram.push(row);

        let mut b = sim(&ctx, n);
        b.set_moon_gm(0.0).unwrap();
        b.advance(&ctx.client, 64);
        for &k in &FRAME_STEPS {
            let mut single = Vec::new();
            let mut lock = Vec::new();
            let device = |f: &mut (dyn FnMut() + Send)| -> f64 {
                sync(&ctx);
                let (_, p) = ctx.client.profile(&mut *f, "advance").expect("profile");
                let t = cubecl::future::block_on(p.resolve()).expect("device timing");
                t.duration().as_secs_f64() * 1e3
            };
            for rep in 0..REPS {
                // Alternate the order so clock ramps do not favour one side.
                let mut one = || a.advance(&ctx.client, k);
                let s1 = if rep % 2 == 0 {
                    Some(device(&mut one))
                } else {
                    None
                };
                let mut two = || {
                    a.advance(&ctx.client, k);
                    b.advance(&ctx.client, k);
                };
                lock.push(device(&mut two));
                let mut one = || a.advance(&ctx.client, k);
                single.push(s1.unwrap_or_else(|| device(&mut one)));
            }
            let s = pct(&mut single, 0.5);
            let l = pct(&mut lock, 0.5);
            println!(
                "stepping n={n} steps/frame={k}: device single {s:.3} ms, lockstep pair {l:.3} ms ({:.2}x)",
                l / s
            );
            stepping.push(StepRow {
                tracers: n,
                steps_per_frame: k,
                single_device_ms_median: s,
                lockstep_device_ms_median: l,
                lockstep_over_single: l / s,
            });
        }
    }
    let report = Report {
        note: "Development measurement for milestone 2 (GPU busy with nothing else assumed, not verified). Histogram wall times include upload of the zeroed counters, launch, readback and a sync. Stepping times are device timings from the backend profiler around the submitted advance work. Not a release floor or claim.",
        metadata: metadata::collect(),
        histogram,
        stepping,
    };
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).ok();
    }
    match std::fs::write(&out, serde_json::to_string_pretty(&report).unwrap()) {
        Ok(()) => {
            println!("wrote {}", out.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("cannot write {}: {e}", out.display());
            ExitCode::from(2)
        }
    }
}
