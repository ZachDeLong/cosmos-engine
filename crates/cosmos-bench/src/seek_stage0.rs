//! EXP-047 Stage 0 (exploratory; docs/validation/seek-performance-protocol.md).
//!
//! ```text
//! cosmos-bench seek-stage0 wrap [--out target/exp-047/stage0/wrap.json]
//! cosmos-bench seek-stage0 cost [--out target/exp-047/stage0/cost.json] [--scales 10000,100000,1000000]
//! ```
//!
//! `wrap` checks the incumbent 2³² step wrap of `RingSim::advance` against
//! an independent CPU f64 Wisdom–Holman reference (`WhTracers`: Cartesian
//! universal-variable Kepler drift and kicks, sharing nothing with the GPU
//! kernel but the moon's two-body solution). Criteria W1–W4 of the protocol.
//!
//! `cost` measures the incumbent seek-path costs: per-dispatch host and
//! device time for one-step batches, device time against steps per
//! dispatch, the parts of a backward-seek rebuild, and the incumbent
//! headless replay ceiling for one-step recorded batches.

use crate::metadata;
use cosmos_core::Vec3;
use cosmos_core::hash::state_hash;
use cosmos_core::replay::dispatches;
use cosmos_core::scenario::{Scenario, ring_fixture};
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::RingSim;
use cosmos_gpu::ring_session::hill_radius;
use cosmos_gpu::wh::{DIAG_U, polar_init};
use cosmos_reference::wh::WhTracers;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const SEED: u64 = 20261217;
const WRAP: u64 = 1 << 32;

fn sync(ctx: &GpuContext) {
    cubecl::future::block_on(ctx.client.sync()).expect("sync");
}

fn fixture(n: usize) -> (Scenario, f64) {
    let sc = ring_fixture(n, SEED, true);
    let dt = sc.period / 16.0;
    (sc, dt)
}

fn ring(ctx: &GpuContext, sc: &Scenario, dt: f64) -> RingSim {
    RingSim::new(ctx, sc, dt, 3.0 * hill_radius(1e-5, 1.0)).expect("ring")
}

fn write_json<T: Serialize>(out: &Path, v: &T) {
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d).expect("output directory");
    }
    std::fs::write(out, serde_json::to_string_pretty(v).unwrap()).expect("write");
    println!("wrote {}", out.display());
}

// ------------------------------------------------------------------ wrap

#[derive(Serialize, Clone)]
struct Check {
    /// Absolute tick of the comparison.
    tick: u64,
    /// Steps the CPU clock claims since S₀.
    claimed_steps: u64,
    /// Smallest and largest per-tracer Newton-iteration increase since S₀
    /// (finite tracers). Every executed drift adds at least one.
    min_newton_delta: u64,
    max_newton_delta: u64,
    /// Tracers whose iteration count rose by less than `claimed_steps`.
    tracers_short_of_claim: usize,
    /// GPU against the CPU f64 reference, over finite tracers.
    max_dpos: f64,
    max_dvel: f64,
    /// Same, as the largest |Δ| of the planet-centred radius and of the
    /// azimuth (radians, wrapped), to separate a missing drift (azimuth
    /// error of about one step's mean motion) from a kick.
    max_dradius: f64,
    max_dazimuth: f64,
    nonfinite_gpu: usize,
    newton_failures_delta: u64,
    encounter_steps_delta: u64,
    /// Distinct first-encounter ticks (u32 as stored) among tracers that
    /// set one after S₀, and whether any equals 0 or the sentinel.
    enc_first_new: usize,
    enc_first_zero: usize,
}

#[derive(Serialize)]
struct Run {
    s0: u64,
    label: String,
    moon_gm: f64,
    schedule: Vec<u64>,
    dispatches_issued: u64,
    /// `cosmos_core::replay::dispatches` split of each batch, as (start, steps).
    core_split: Vec<(u64, u64)>,
    checks: Vec<Check>,
}

#[derive(Serialize)]
struct WrapReport {
    note: &'static str,
    metadata: metadata::Metadata,
    adapter: String,
    tracers: usize,
    dt: f64,
    runs: Vec<Run>,
}

struct Snap {
    pos: Vec<[f32; 4]>,
    vel: Vec<[f32; 4]>,
    diag: Vec<u32>,
}

fn snap(ctx: &GpuContext, sim: &RingSim) -> Snap {
    sync(ctx);
    let (pos, vel) = sim.read_outputs(&ctx.client);
    Snap {
        pos,
        vel,
        diag: sim.read_diag(&ctx.client),
    }
}

fn azimuth(x: f64, y: f64) -> f64 {
    y.atan2(x)
}

fn compare(now: &Snap, base: &Snap, cpu: &WhTracers, tick: u64, claimed: u64) -> Check {
    let n = now.pos.len();
    let (mut dp, mut dv, mut dr, mut da) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut nonfinite = 0;
    let (mut mn, mut mx) = (u64::MAX, 0u64);
    let mut short = 0;
    let (mut fails, mut enc) = (0u64, 0u64);
    let mut firsts = std::collections::BTreeSet::new();
    let mut zero = 0;
    for i in 0..n {
        let d = &now.diag[i * DIAG_U..(i + 1) * DIAG_U];
        let b = &base.diag[i * DIAG_U..(i + 1) * DIAG_U];
        fails += (d[2] - b[2]) as u64;
        enc += (d[3] - b[3]) as u64;
        if d[4] != b[4] {
            firsts.insert(d[4]);
            if d[4] == 0 {
                zero += 1;
            }
        }
        let p = now.pos[i];
        let v = now.vel[i];
        if d[5] != 0 || !p.iter().chain(v.iter()).all(|x| x.is_finite()) {
            nonfinite += 1;
            continue;
        }
        let it = (d[0] - b[0]) as u64;
        mn = mn.min(it);
        mx = mx.max(it);
        if it < claimed {
            short += 1;
        }
        let (gx, gy) = (p[0] as f64, p[1] as f64);
        let r = cpu.r[i];
        let w = cpu.v[i];
        dp = dp.max(((gx - r.x).powi(2) + (gy - r.y).powi(2)).sqrt());
        dv = dv.max(((v[0] as f64 - w.x).powi(2) + (v[1] as f64 - w.y).powi(2)).sqrt());
        dr = dr.max((gx.hypot(gy) - r.x.hypot(r.y)).abs());
        let mut a = azimuth(gx, gy) - azimuth(r.x, r.y);
        a = (a + std::f64::consts::PI).rem_euclid(2.0 * std::f64::consts::PI)
            - std::f64::consts::PI;
        da = da.max(a.abs());
    }
    Check {
        tick,
        claimed_steps: claimed,
        min_newton_delta: if mn == u64::MAX { 0 } else { mn },
        max_newton_delta: mx,
        tracers_short_of_claim: short,
        max_dpos: dp,
        max_dvel: dv,
        max_dradius: dr,
        max_dazimuth: da,
        nonfinite_gpu: nonfinite,
        newton_failures_delta: fails,
        encounter_steps_delta: enc,
        enc_first_new: firsts.len(),
        enc_first_zero: zero,
    }
}

fn wrap_run(
    ctx: &GpuContext,
    sc: &Scenario,
    dt: f64,
    s0: u64,
    label: &str,
    heavy: Option<f64>,
    schedule: &[u64],
) -> Run {
    let mut sim = ring(ctx, sc, dt);
    // A normal one-step dispatch ending at S₀ puts the drawable outputs at
    // S₀ (the clock is absolute in k mod 2³², so any S₀ is a valid start).
    sim.step = s0 - 1;
    sim.advance(&ctx.client, 1);
    assert_eq!(sim.step, s0);
    if let Some(gm) = heavy {
        sim.set_moon_gm(gm).expect("edit");
    }
    let base = snap(ctx, &sim);
    let mut cpu = WhTracers::new(&sc.state, &sc.force, dt).expect("reference");
    cpu.step = s0;
    cpu.perturber = Some(sim.two_body);
    for i in 0..sim.n {
        let p = base.pos[i];
        let v = base.vel[i];
        cpu.r[i] = Vec3::new(p[0] as f64, p[1] as f64, 0.0);
        cpu.v[i] = Vec3::new(v[0] as f64, v[1] as f64, 0.0);
    }
    let d0 = sim.dispatches;
    let mut checks = vec![compare(&base, &base, &cpu, s0, 0)];
    let mut core_split = Vec::new();
    for &b in schedule {
        core_split.extend(dispatches(sim.step, b).expect("split"));
        sim.advance(&ctx.client, b);
        for _ in 0..b {
            cpu.step();
        }
        let now = snap(ctx, &sim);
        checks.push(compare(&now, &base, &cpu, sim.step, sim.step - s0));
    }
    Run {
        s0,
        label: label.into(),
        moon_gm: sim.moon_gm(),
        schedule: schedule.to_vec(),
        dispatches_issued: sim.dispatches - d0,
        core_split,
        checks,
    }
}

fn wrap(out: &Path) -> ExitCode {
    let ctx = match GpuContext::new() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("no Vulkan GPU: {e}");
            return ExitCode::FAILURE;
        }
    };
    let n = 1024;
    let (sc, dt) = fixture(n);
    let schedules: [(&str, Vec<u64>); 4] = [
        ("one 16-step batch", vec![16]),
        ("sixteen 1-step batches", vec![1; 16]),
        ("4|4|8", vec![4, 4, 8]),
        ("8|8", vec![8, 8]),
    ];
    let offsets = [
        (WRAP - 8, "wrap 2^32-8"),
        ((1 << 31) - 8, "control 2^31-8"),
        ((1 << 30) - 8, "control 2^30-8"),
    ];
    let mut runs = Vec::new();
    for heavy in [None, Some(1e-3)] {
        for &(s0, what) in &offsets {
            for (name, sch) in &schedules {
                let label = format!(
                    "{what}, {name}, moon {}",
                    if heavy.is_some() {
                        "G·m 1e-3"
                    } else {
                        "nominal"
                    }
                );
                let r = wrap_run(&ctx, &sc, dt, s0, &label, heavy, sch);
                let last = r.checks.last().unwrap();
                println!(
                    "{label}: dispatches {}, claimed {} steps, newton Δ min {} max {}, short {}, \
                     |Δr| {:.2e} |Δv| {:.2e} Δradius {:.2e} Δazimuth {:.2e}, nonfinite {}",
                    r.dispatches_issued,
                    last.claimed_steps,
                    last.min_newton_delta,
                    last.max_newton_delta,
                    last.tracers_short_of_claim,
                    last.max_dpos,
                    last.max_dvel,
                    last.max_dradius,
                    last.max_dazimuth,
                    last.nonfinite_gpu
                );
                runs.push(r);
            }
        }
    }
    write_json(
        out,
        &WrapReport {
            note: "EXP-047 Stage 0 W (exploratory): incumbent RingSim::advance across the 2^32 step wrap \
                   against CPU f64 WhTracers started from the GPU's Cartesian outputs at S0. Checks after \
                   every batch of each schedule; the first check is S0 itself.",
            metadata: metadata::collect(),
            adapter: ctx.adapter_summary(),
            tracers: n,
            dt,
            runs,
        },
    );
    ExitCode::SUCCESS
}

// ------------------------------------------------------------------ cost

#[derive(Serialize)]
struct DispatchRow {
    tracers: usize,
    /// Host time to issue one one-step `advance` (ephemeris, upload,
    /// launch), no synchronisation, median over batches of 256.
    host_us_per_dispatch: f64,
    /// Wall time per one-step dispatch including the final sync, for runs
    /// of 256 (pipelined throughput).
    wall_us_per_dispatch: f64,
    /// Device time of one one-step dispatch (profiled), median and p95.
    device_us_median: f64,
    device_us_p95: f64,
    /// Bytes one dispatch reads and writes per the kernel's buffers.
    bytes_per_dispatch: u64,
    achieved_gb_per_s: f64,
    /// Device time against steps per dispatch.
    device_us_by_steps: Vec<(u64, f64)>,
    /// Incumbent headless ceiling for one-step recorded batches.
    one_step_moon_periods_per_s: f64,
}

#[derive(Serialize)]
struct RebuildRow {
    tracers: usize,
    fixture_ms: f64,
    hash_ms: f64,
    wh_setup_ms: f64,
    polar_init_ms: f64,
    ring_new_synced_ms: f64,
    total_backward_seek_ms: f64,
}

#[derive(Serialize)]
struct CostReport {
    note: &'static str,
    metadata: metadata::Metadata,
    adapter: String,
    steps_per_moon_period: f64,
    dispatch: Vec<DispatchRow>,
    rebuild: Vec<RebuildRow>,
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn p95(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * 0.95).round() as usize]
}

fn device_us(ctx: &GpuContext, sim: &mut RingSim, steps: u64, reps: usize) -> Vec<f64> {
    let mut v = Vec::with_capacity(reps);
    for _ in 0..reps {
        sync(ctx);
        let (_, p) = ctx
            .client
            .profile(|| sim.advance(&ctx.client, steps), "advance")
            .expect("profile");
        let t = cubecl::future::block_on(p.resolve()).expect("device timing");
        v.push(t.duration().as_secs_f64() * 1e6);
    }
    v
}

fn cost(out: &Path, scales: &[usize]) -> ExitCode {
    let ctx = match GpuContext::new() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("no Vulkan GPU: {e}");
            return ExitCode::FAILURE;
        }
    };
    let (_, dt0) = fixture(16);
    // Moon at radius 1 around G·M = 1 with G·m = 1e-5.
    let moon_period = 2.0 * std::f64::consts::PI / (1.0f64 + 1e-5).sqrt();
    let steps_per_period = moon_period / dt0;
    let mut dispatch = Vec::new();
    let mut rebuild = Vec::new();
    for &n in scales {
        // Rebuild parts (what a backward seek does today), three repeats.
        let mut parts = [vec![], vec![], vec![], vec![], vec![]];
        let mut keep = None;
        for _ in 0..3 {
            sync(&ctx);
            let t = Instant::now();
            let sc = ring_fixture(n, SEED, true);
            parts[0].push(t.elapsed().as_secs_f64() * 1e3);
            let t = Instant::now();
            std::hint::black_box(state_hash(&sc.state));
            parts[1].push(t.elapsed().as_secs_f64() * 1e3);
            let dt = sc.period / 16.0;
            let t = Instant::now();
            let wh = WhTracers::new(&sc.state, &sc.force, dt).unwrap();
            parts[2].push(t.elapsed().as_secs_f64() * 1e3);
            let t = Instant::now();
            std::hint::black_box(polar_init(&wh, dt).unwrap());
            parts[3].push(t.elapsed().as_secs_f64() * 1e3);
            let t = Instant::now();
            let sim = ring(&ctx, &sc, dt);
            sync(&ctx);
            parts[4].push(t.elapsed().as_secs_f64() * 1e3);
            keep = Some((sc, dt, sim));
        }
        let m: Vec<f64> = parts.iter_mut().map(|p| median(p)).collect();
        let row = RebuildRow {
            tracers: n,
            fixture_ms: m[0],
            hash_ms: m[1],
            wh_setup_ms: m[2],
            polar_init_ms: m[3],
            ring_new_synced_ms: m[4],
            total_backward_seek_ms: m[0] + m[1] + m[4],
        };
        println!(
            "rebuild n={n}: fixture {:.1} ms, hash {:.1}, WH setup {:.1}, polar init {:.1}, RingSim::new+sync {:.1} (includes WH setup and polar init), total ≈ {:.1}",
            row.fixture_ms,
            row.hash_ms,
            row.wh_setup_ms,
            row.polar_init_ms,
            row.ring_new_synced_ms,
            row.total_backward_seek_ms
        );
        rebuild.push(row);

        let (_, _, mut sim) = keep.unwrap();
        sim.advance(&ctx.client, 64);
        sync(&ctx);
        // Host issue time and pipelined wall time for runs of one-step
        // dispatches.
        let mut host = Vec::new();
        let mut wall = Vec::new();
        for _ in 0..12 {
            sync(&ctx);
            let t = Instant::now();
            for _ in 0..256 {
                sim.advance(&ctx.client, 1);
            }
            let h = t.elapsed().as_secs_f64();
            sync(&ctx);
            let w = t.elapsed().as_secs_f64();
            host.push(h / 256.0 * 1e6);
            wall.push(w / 256.0 * 1e6);
        }
        let mut dev = device_us(&ctx, &mut sim, 1, 64);
        let mut by_steps = Vec::new();
        for s in [1u64, 2, 4, 8, 16, 64, 256] {
            let mut d = device_us(&ctx, &mut sim, s, 24);
            by_steps.push((s, median(&mut d)));
        }
        let bytes = n as u64 * 160;
        let dev_med = median(&mut dev.clone());
        let wall_med = median(&mut wall);
        let row = DispatchRow {
            tracers: n,
            host_us_per_dispatch: median(&mut host),
            wall_us_per_dispatch: wall_med,
            device_us_median: dev_med,
            device_us_p95: p95(&mut dev),
            bytes_per_dispatch: bytes,
            achieved_gb_per_s: bytes as f64 / (dev_med * 1e-6) / 1e9,
            device_us_by_steps: by_steps,
            one_step_moon_periods_per_s: 1e6 / wall_med / steps_per_period,
        };
        println!(
            "dispatch n={n}: host {:.1} µs, pipelined wall {:.1} µs, device {:.1} µs (p95 {:.1}), {:.0} GB/s, \
             one-step replay ceiling {:.1} periods/s; device by steps {:?}",
            row.host_us_per_dispatch,
            row.wall_us_per_dispatch,
            row.device_us_median,
            row.device_us_p95,
            row.achieved_gb_per_s,
            row.one_step_moon_periods_per_s,
            row.device_us_by_steps
        );
        dispatch.push(row);
    }
    write_json(
        out,
        &CostReport {
            note: "EXP-047 Stage 0 cost model (exploratory), incumbent path, headless, no window or \
                   presentation. Pipelined wall time is issue plus final sync over runs of 256 one-step \
                   dispatches. bytes_per_dispatch = 160 B per tracer (state, params, clock, diagnostics \
                   and encounter minimum read; state, diagnostics, minimum and drawable outputs written).",
            metadata: metadata::collect(),
            adapter: ctx.adapter_summary(),
            steps_per_moon_period: steps_per_period,
            dispatch,
            rebuild,
        },
    );
    ExitCode::SUCCESS
}

// ------------------------------------------------------------ calibrate

#[derive(Serialize)]
struct CalRow {
    tracers: usize,
    mode: String,
    steps_per_frame: u64,
    /// Wall time to issue and complete one frame's batches (one-step
    /// recorded batches), median and max of 9 after 2 warm-ups.
    wall_ms_median: f64,
    wall_ms_max: f64,
    periods_per_s: f64,
}

/// EXP-047 Stage 1 development calibration (exploratory): wall time of one
/// frame of one-step recorded batches replayed by each mode, headless.
fn calibrate(out: &Path, scales: &[usize]) -> ExitCode {
    use cosmos_gpu::ring::ReplayMode;
    let ctx = match GpuContext::new() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("no Vulkan GPU: {e}");
            return ExitCode::FAILURE;
        }
    };
    let (_, dt0) = fixture(16);
    let moon_period = 2.0 * std::f64::consts::PI / (1.0f64 + 1e-5).sqrt();
    let spp = moon_period / dt0;
    let modes = [
        ("incumbent", ReplayMode::default()),
        (
            "A′",
            ReplayMode {
                shared_window: true,
                ..Default::default()
            },
        ),
        (
            "D",
            ReplayMode {
                skip_draw: true,
                ..Default::default()
            },
        ),
        (
            "F",
            ReplayMode {
                fused: true,
                ..Default::default()
            },
        ),
        (
            "F+D",
            ReplayMode {
                fused: true,
                skip_draw: true,
                ..Default::default()
            },
        ),
        (
            "A′+F+D",
            ReplayMode {
                shared_window: true,
                fused: true,
                skip_draw: true,
            },
        ),
    ];
    let mut rows = Vec::new();
    for &n in scales {
        let (sc, dt) = fixture(n);
        let mut sim = ring(&ctx, &sc, dt);
        for (name, mode) in modes {
            for k in [16u64, 64, 256, 512, 1024, 2048, 4096] {
                let incumbent_like = !mode.fused;
                if incumbent_like && n >= 1_000_000 && k > 512 {
                    continue;
                }
                let batches = vec![1u64; k as usize];
                let mut v = Vec::new();
                for rep in 0..11 {
                    sync(&ctx);
                    let t = Instant::now();
                    sim.advance_batches(&ctx.client, &batches, mode, true);
                    sync(&ctx);
                    if rep >= 2 {
                        v.push(t.elapsed().as_secs_f64() * 1e3);
                    }
                }
                let med = median(&mut v.clone());
                let row = CalRow {
                    tracers: n,
                    mode: name.into(),
                    steps_per_frame: k,
                    wall_ms_median: med,
                    wall_ms_max: v.iter().copied().fold(0.0, f64::max),
                    periods_per_s: k as f64 / spp / (med * 1e-3),
                };
                println!(
                    "n={n} {name:>9} {k:>5} steps: {:.2} ms (max {:.2}), {:.0} periods/s",
                    row.wall_ms_median, row.wall_ms_max, row.periods_per_s
                );
                rows.push(row);
            }
        }
    }
    write_json(out, &rows);
    ExitCode::SUCCESS
}

pub fn run(args: &[String]) -> ExitCode {
    let usage = "usage: cosmos-bench seek-stage0 wrap|cost [--out PATH] [--scales N,N,...]";
    let Some(cmd) = args.first() else {
        eprintln!("{usage}");
        return ExitCode::from(2);
    };
    let mut out = None;
    let mut scales = vec![10_000usize, 100_000, 1_000_000];
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => out = Some(PathBuf::from(it.next().expect("--out needs a path"))),
            "--scales" => {
                scales = it
                    .next()
                    .expect("--scales needs a list")
                    .split(',')
                    .map(|s| s.parse().expect("tracer count"))
                    .collect()
            }
            other => {
                eprintln!("unknown argument {other}\n{usage}");
                return ExitCode::from(2);
            }
        }
    }
    match cmd.as_str() {
        "calibrate" => calibrate(
            &out.unwrap_or_else(|| PathBuf::from("target/exp-047/stage1/calibrate.json")),
            &scales,
        ),
        "wrap" => wrap(&out.unwrap_or_else(|| PathBuf::from("target/exp-047/stage0/wrap.json"))),
        "cost" => cost(
            &out.unwrap_or_else(|| PathBuf::from("target/exp-047/stage0/cost.json")),
            &scales,
        ),
        _ => {
            eprintln!("{usage}");
            ExitCode::from(2)
        }
    }
}
