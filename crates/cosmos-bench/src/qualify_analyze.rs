//! Verdicts for the release qualification trials (EXP-045) and the
//! release decision with EXP-044, exactly as
//! docs/validation/release-qualification-protocol.md fixes them.
//!
//! Inputs under DIR (written by `scripts/qualify.ps1`):
//! `meta.json`, `idle.gpu.csv`, `accuracy/accuracy.json`, and per trial
//! `trials/<N>/<workload>/trial-<k>.json` (viewer), `.gpu.csv`
//! (nvidia-smi), `.proc.csv` (process sampler) and, for trial 1 of the
//! stress workloads, `.replay.txt` (fresh-process replay of the saved
//! record). Writes `results.json` and `results.md` beside them.

use crate::qualify::{AccuracyOut, SCALES};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

pub const NORMAL: [&str; 5] = ["live", "playback", "compare1", "compare2", "edited"];
pub const STRESS: [&str; 2] = ["stress100", "stress300"];
pub const TRIALS: u32 = 5;

// Normal interactive floors (proposed release floors, retained).
pub const N1_P95_MS: f64 = 16.7;
pub const N2_MIN_RATE: f64 = 0.1;
// Seeking.
pub const K1_SEEK_P95_MS: f64 = 33.3;
pub const K2_MIN_SEEK_RATE: f64 = 60.0;
pub const K6_SHORT_SEEK_MS: f64 = 1000.0;
// Stress.
pub const T1_MAX_FRAME_MS: f64 = 250.0;
pub const T2_MIN_RATE: f64 = 10.0;
/// A frame longer than this is counted as a stall (reported).
pub const STALL_MS: f64 = 100.0;
/// EXP-047 O6: seek upload bytes within this fraction of the analytic sum.
pub const O6_UPLOAD_TOLERANCE: f64 = 0.01;

#[derive(Deserialize, Clone, Copy)]
struct Frame {
    /// Interval ending as this frame starts (historical estimator H).
    ms: f64,
    steps: u64,
    sync_ms: f64,
    /// EXP-047 Stage 0 fields (absent in Milestone 3 trial files).
    #[serde(default)]
    work_ms: Option<f64>,
    #[serde(default)]
    dispatches: Option<u64>,
    #[serde(default)]
    op_ms: Option<f64>,
    acquire_ms: f64,
    seeking: bool,
    limited: bool,
}

#[derive(Deserialize, Clone)]
struct Seek {
    expected_landing: u64,
    landed_tick: u64,
    moon_periods: f64,
    wall_ms: f64,
    restarted: bool,
    cancelled: bool,
    steps_after_cancel: u64,
    in_window: bool,
    /// EXP-047 (absent in Milestone 3 files).
    #[serde(default)]
    cold: Option<bool>,
}

#[derive(Deserialize)]
struct Counters {
    sync_calls: u64,
    sync_ms: f64,
    readback_bytes: u64,
    upload_bytes: u64,
    #[serde(default)]
    upload_wrapped: bool,
    /// EXP-047 O6 analytic model over the same interval (absent before F1).
    #[serde(default)]
    analytic_upload_bytes: Option<u64>,
}

/// Upload differences above this are a wrapped counter (Milestone 3 seek
/// trials recorded about 2e16 B after ring rebuilds reset the counter).
const UPLOAD_BYTES_IMPLAUSIBLE: u64 = 1 << 50;

/// Distribution of one frame-time estimator over the seek set (EXP-047).
#[derive(Serialize, Default, Clone)]
pub struct FrameStats {
    pub n: usize,
    pub p50: Option<f64>,
    pub p95: Option<f64>,
    pub p99: Option<f64>,
    pub max: Option<f64>,
    pub over_33ms: usize,
    pub over_100ms: usize,
}

fn frame_stats(v: &[f64]) -> FrameStats {
    let some = |q| (!v.is_empty()).then(|| pct(v, q));
    FrameStats {
        n: v.len(),
        p50: some(0.5),
        p95: some(0.95),
        p99: some(0.99),
        max: v.iter().copied().reduce(f64::max),
        over_33ms: v.iter().filter(|&&x| x > K1_SEEK_P95_MS).count(),
        over_100ms: v.iter().filter(|&&x| x > STALL_MS).count(),
    }
}

/// EXP-047 Stage 0 seek-frame attribution: H (Milestone 3's estimator,
/// unchanged), G (each seek frame's own interval: the next record's `ms`),
/// the frames' own in-frame work time, and rebuild frames under G.
#[derive(Serialize, Default, Clone)]
pub struct SeekAttribution {
    pub h: FrameStats,
    pub g: FrameStats,
    pub work: FrameStats,
    /// Seek frames whose next record falls outside the window (no G).
    pub g_missing: usize,
    /// Non-seek frames whose `ms` holds a seek frame's interval: the cost
    /// H leaves out (final and single-frame seeks).
    pub h_left_out: FrameStats,
    pub rebuild_frames: usize,
    pub rebuild_op_ms: FrameStats,
    pub rebuild_g: FrameStats,
    pub dispatches_per_seek_frame: FrameStats,
    pub k1_h_pass: bool,
    pub k1_g_pass: bool,
}

fn seek_attribution(frames: &[Frame]) -> SeekAttribution {
    let mut h = Vec::new();
    let mut g = Vec::new();
    let mut work = Vec::new();
    let mut left = Vec::new();
    let mut rb_op = Vec::new();
    let mut rb_g = Vec::new();
    let mut disp = Vec::new();
    let mut missing = 0;
    for (i, f) in frames.iter().enumerate() {
        if !f.seeking {
            continue;
        }
        h.push(f.ms);
        if let Some(w) = f.work_ms {
            work.push(w);
        }
        if let Some(d) = f.dispatches {
            disp.push(d as f64);
        }
        let next = frames.get(i + 1);
        match next {
            Some(n) => {
                g.push(n.ms);
                if !n.seeking {
                    left.push(n.ms);
                }
            }
            None => missing += 1,
        }
        if let Some(op) = f.op_ms.filter(|&x| x > 0.0) {
            rb_op.push(op);
            if let Some(n) = next {
                rb_g.push(n.ms);
            }
        }
    }
    let hs = frame_stats(&h);
    let gs = frame_stats(&g);
    SeekAttribution {
        k1_h_pass: hs.p95.is_some_and(|x| x <= K1_SEEK_P95_MS),
        k1_g_pass: gs.p95.is_some_and(|x| x <= K1_SEEK_P95_MS),
        h: hs,
        g: gs,
        work: frame_stats(&work),
        g_missing: missing,
        h_left_out: frame_stats(&left),
        rebuild_frames: rb_op.len(),
        rebuild_op_ms: frame_stats(&rb_op),
        rebuild_g: frame_stats(&rb_g),
        dispatches_per_seek_frame: frame_stats(&disp),
    }
}

/// Per-process GPU memory from `typeperf` (`<trial>.gpumem.csv`): columns
/// `\\HOST\GPU Process Memory(pid_<pid>_luid_…)\Dedicated Usage` and
/// `Shared Usage`, one row a second. Sums each kind over adapters (LUIDs)
/// and returns (dedicated max, dedicated mean, shared max) in MiB.
fn read_gpumem(path: &Path) -> Option<(f64, f64, f64)> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    let head: Vec<String> = lines
        .next()?
        .split("\",\"")
        .map(|s| s.trim_matches('"').to_string())
        .collect();
    let mut ded = Vec::new();
    let mut sha = Vec::new();
    for l in lines {
        let f: Vec<&str> = l.split("\",\"").map(|s| s.trim_matches('"')).collect();
        let (mut d, mut s, mut ok) = (0.0, 0.0, false);
        for (k, v) in f.iter().enumerate().skip(1) {
            let Ok(x) = v.trim().parse::<f64>() else {
                continue;
            };
            ok = true;
            match head.get(k) {
                Some(h) if h.ends_with("Dedicated Usage") => d += x,
                Some(h) if h.ends_with("Shared Usage") => s += x,
                _ => {}
            }
        }
        if ok {
            ded.push(d / 1048576.0);
            sha.push(s / 1048576.0);
        }
    }
    if ded.is_empty() {
        return None;
    }
    let mean = ded.iter().sum::<f64>() / ded.len() as f64;
    Some((
        ded.iter().copied().fold(0.0, f64::max),
        mean,
        sha.iter().copied().fold(0.0, f64::max),
    ))
}

#[derive(Deserialize)]
struct Digest {
    run: String,
    digest: String,
    tick: u64,
}

#[derive(Deserialize)]
struct Trial {
    workload: String,
    trial: u32,
    tracers: usize,
    measured_s: f64,
    window_unix_ms: (u128, u128),
    git_commit: String,
    git_dirty: bool,
    present_mode: String,
    surface: (u32, u32),
    refresh_hz: Option<f64>,
    dt: f64,
    moon_period: f64,
    init_clock_build_ms: f64,
    init_first_frame_ms: Option<f64>,
    frames: Vec<Frame>,
    physics_frame_ms: Vec<f64>,
    render_ms: Vec<f64>,
    seeks: Vec<Seek>,
    counters: Counters,
    end_digests: Vec<Digest>,
    run_error: Option<String>,
    halted: Option<String>,
    compare_error: Option<String>,
    non_finite_tracers: u64,
    newton_failures: u64,
    encounter_tracers: u64,
    save_ms: Option<f64>,
    save_bytes: Option<u64>,
}

#[derive(Deserialize)]
struct Meta {
    utc_offset_minutes: f64,
}

#[derive(Serialize, Default, Clone)]
pub struct TrialOut {
    pub tracers: usize,
    pub workload: String,
    pub trial: u32,
    pub revision: String,
    pub dirty: bool,
    pub present_mode: String,
    pub surface: (u32, u32),
    pub refresh_hz: Option<f64>,
    pub frames: usize,
    pub measured_s: f64,
    pub frame_ms_p50: f64,
    pub frame_ms_p95: f64,
    pub frame_ms_p99: f64,
    pub frame_ms_max: f64,
    pub stalls_over_100ms: usize,
    pub limited_frames: usize,
    pub moon_periods_per_s: f64,
    pub steps_per_s: f64,
    pub gpu_physics_ms_median: Option<f64>,
    pub gpu_render_ms_median: Option<f64>,
    pub sync_calls: u64,
    pub sync_ms_total: f64,
    pub sync_ms_per_frame_p99: f64,
    pub acquire_ms_p50: f64,
    pub readback_bytes: u64,
    pub upload_bytes_per_s: f64,
    /// False if the viewer flagged a counter reset or the difference is
    /// implausible; `upload_bytes_per_s` is then not a measurement.
    pub upload_valid: bool,
    /// EXP-047 O6: bytes uploaded in the window, the analytic model's
    /// bytes over the same window, and |counted − analytic| / analytic.
    pub upload_bytes: u64,
    pub analytic_upload_bytes: Option<u64>,
    pub upload_analytic_rel_err: Option<f64>,
    /// The viewer process's exit code (`<trial>.exit`, EXP-047 runner).
    pub exit_code: Option<i32>,
    pub dispatches_per_s: Option<f64>,
    pub gpu_proc_dedicated_mib_max: Option<f64>,
    pub gpu_proc_dedicated_mib_mean: Option<f64>,
    pub gpu_proc_shared_mib_max: Option<f64>,
    pub seek_attribution: Option<SeekAttribution>,
    pub init_clock_build_ms: f64,
    pub init_first_frame_ms: Option<f64>,
    pub gpu_util_mean: Option<f64>,
    pub gpu_util_p95: Option<f64>,
    pub gpu_mem_mib_max: Option<f64>,
    pub gpu_mem_mib_over_idle: Option<f64>,
    pub power_w_mean: Option<f64>,
    pub energy_j: Option<f64>,
    pub energy_j_over_idle: Option<f64>,
    pub j_per_moon_period: Option<f64>,
    pub proc_working_set_mib_max: Option<f64>,
    pub proc_private_mib_max: Option<f64>,
    pub proc_cpu_percent_one_core: Option<f64>,
    pub save_ms: Option<f64>,
    pub save_bytes: Option<u64>,
    pub non_finite_tracers: u64,
    pub newton_failures: u64,
    pub encounter_tracers: u64,
    pub errors: Vec<String>,
    // Seek workload.
    pub seeks_in_window: usize,
    pub seek_frame_ms_p95: Option<f64>,
    pub seek_rate_median: Option<f64>,
    pub short_seek_ms_max: Option<f64>,
    pub cancels: usize,
    pub seek_restarts: usize,
    pub landing_mismatches: usize,
    pub steps_after_cancel: u64,
    /// EXP-047: completed seeks that replayed from tick 0 or the current
    /// tick (cold) or from a keyframe (warm), and their median wall times.
    pub seeks_cold: usize,
    pub seeks_warm: usize,
    pub seek_cold_ms_median: Option<f64>,
    pub seek_warm_ms_median: Option<f64>,
    pub seek_cold_rate_median: Option<f64>,
    // Stress.
    pub replay_digest_match: Option<bool>,
    pub checks: BTreeMap<String, bool>,
    pub pass: bool,
}

fn pct(v: &[f64], q: f64) -> f64 {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    v[((v.len() as f64 * q).ceil() as usize).clamp(1, v.len()) - 1]
}

fn median(v: &[f64]) -> Option<f64> {
    (!v.is_empty()).then(|| pct(v, 0.5))
}

/// Days since 1970-01-01 for a proleptic Gregorian date.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// nvidia-smi local timestamp "YYYY/MM/DD HH:MM:SS.mmm" → Unix ms.
fn smi_unix_ms(s: &str, utc_offset_min: f64) -> Option<f64> {
    let (date, time) = s.trim().split_once(' ')?;
    let d: Vec<i64> = date
        .split('/')
        .map(|x| x.parse().ok())
        .collect::<Option<_>>()?;
    let (hms, ms) = time.split_once('.').unwrap_or((time, "0"));
    let t: Vec<i64> = hms
        .split(':')
        .map(|x| x.parse().ok())
        .collect::<Option<_>>()?;
    let days = days_from_civil(d[0], d[1], d[2]);
    let secs = days * 86_400 + t[0] * 3600 + t[1] * 60 + t[2];
    Some(secs as f64 * 1e3 + ms.parse::<f64>().ok()? - utc_offset_min * 60_000.0)
}

/// (unix ms, util %, mem MiB, power W) rows.
fn read_gpu(path: &Path, off: f64) -> Vec<(f64, f64, f64, f64)> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split(',').map(str::trim).collect();
            if f.len() < 4 {
                return None;
            }
            Some((
                smi_unix_ms(f[0], off)?,
                f[1].parse().ok()?,
                f[2].parse().ok()?,
                f[3].parse().ok()?,
            ))
        })
        .collect()
}

/// (unix ms, working set B, private B, cpu ms) rows.
fn read_proc(path: &Path) -> Vec<(f64, f64, f64, f64)> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|l| {
            let f: Vec<f64> = l
                .split(',')
                .map(|x| x.trim().parse().ok())
                .collect::<Option<_>>()?;
            (f.len() >= 4).then(|| (f[0], f[1], f[2], f[3]))
        })
        .collect()
}

fn energy(rows: &[(f64, f64, f64, f64)]) -> f64 {
    rows.windows(2)
        .map(|w| 0.5 * (w[0].3 + w[1].3) * (w[1].0 - w[0].0) * 1e-3)
        .sum()
}

struct Idle {
    power_w: f64,
    mem_mib: f64,
}

fn trial_out(
    t: &Trial,
    gpu: &[(f64, f64, f64, f64)],
    proc_: &[(f64, f64, f64, f64)],
    idle: &Idle,
    replay: Option<bool>,
    exit_code: Option<i32>,
) -> TrialOut {
    let ms: Vec<f64> = t.frames.iter().map(|f| f.ms).collect();
    let steps: u64 = t.frames.iter().map(|f| f.steps).sum();
    let periods = steps as f64 * t.dt / t.moon_period;
    let (w0, w1) = (t.window_unix_ms.0 as f64, t.window_unix_ms.1 as f64);
    let g: Vec<_> = gpu
        .iter()
        .copied()
        .filter(|r| r.0 >= w0 && r.0 <= w1)
        .collect();
    let p: Vec<_> = proc_
        .iter()
        .copied()
        .filter(|r| r.0 >= w0 && r.0 <= w1)
        .collect();
    let mut o = TrialOut {
        tracers: t.tracers,
        workload: t.workload.clone(),
        trial: t.trial,
        revision: t.git_commit.clone(),
        dirty: t.git_dirty,
        present_mode: t.present_mode.clone(),
        surface: t.surface,
        refresh_hz: t.refresh_hz,
        frames: ms.len(),
        measured_s: t.measured_s,
        frame_ms_p50: pct(&ms, 0.5),
        frame_ms_p95: pct(&ms, 0.95),
        frame_ms_p99: pct(&ms, 0.99),
        frame_ms_max: ms.iter().copied().fold(0.0, f64::max),
        stalls_over_100ms: ms.iter().filter(|&&x| x > STALL_MS).count(),
        limited_frames: t.frames.iter().filter(|f| f.limited).count(),
        moon_periods_per_s: periods / t.measured_s,
        steps_per_s: steps as f64 / t.measured_s,
        gpu_physics_ms_median: median(&t.physics_frame_ms),
        gpu_render_ms_median: median(&t.render_ms),
        sync_calls: t.counters.sync_calls,
        sync_ms_total: t.counters.sync_ms,
        sync_ms_per_frame_p99: pct(
            &t.frames.iter().map(|f| f.sync_ms).collect::<Vec<_>>(),
            0.99,
        ),
        acquire_ms_p50: pct(
            &t.frames.iter().map(|f| f.acquire_ms).collect::<Vec<_>>(),
            0.5,
        ),
        readback_bytes: t.counters.readback_bytes,
        upload_bytes_per_s: t.counters.upload_bytes as f64 / t.measured_s,
        upload_valid: !t.counters.upload_wrapped
            && t.counters.upload_bytes < UPLOAD_BYTES_IMPLAUSIBLE,
        upload_bytes: t.counters.upload_bytes,
        analytic_upload_bytes: t.counters.analytic_upload_bytes,
        upload_analytic_rel_err: t
            .counters
            .analytic_upload_bytes
            .map(|a| (t.counters.upload_bytes as f64 - a as f64).abs() / (a as f64).max(1.0)),
        exit_code,
        dispatches_per_s: t
            .frames
            .iter()
            .map(|f| f.dispatches)
            .sum::<Option<u64>>()
            .map(|d| d as f64 / t.measured_s),
        init_clock_build_ms: t.init_clock_build_ms,
        init_first_frame_ms: t.init_first_frame_ms,
        non_finite_tracers: t.non_finite_tracers,
        newton_failures: t.newton_failures,
        encounter_tracers: t.encounter_tracers,
        save_ms: t.save_ms,
        save_bytes: t.save_bytes,
        replay_digest_match: replay,
        ..Default::default()
    };
    if g.len() >= 2 {
        let util: Vec<f64> = g.iter().map(|r| r.1).collect();
        o.gpu_util_mean = Some(util.iter().sum::<f64>() / util.len() as f64);
        o.gpu_util_p95 = Some(pct(&util, 0.95));
        let mem = g.iter().map(|r| r.2).fold(0.0, f64::max);
        o.gpu_mem_mib_max = Some(mem);
        o.gpu_mem_mib_over_idle = Some(mem - idle.mem_mib);
        let e = energy(&g);
        let span = (g.last().unwrap().0 - g[0].0) * 1e-3;
        o.power_w_mean = Some(e / span.max(1e-9));
        o.energy_j = Some(e);
        o.energy_j_over_idle = Some(e - idle.power_w * span);
        if periods > 0.0 {
            o.j_per_moon_period = Some(e / periods);
        }
    }
    if p.len() >= 2 {
        o.proc_working_set_mib_max = Some(p.iter().map(|r| r.1).fold(0.0, f64::max) / 1048576.0);
        o.proc_private_mib_max = Some(p.iter().map(|r| r.2).fold(0.0, f64::max) / 1048576.0);
        let span = p.last().unwrap().0 - p[0].0;
        o.proc_cpu_percent_one_core = Some(100.0 * (p.last().unwrap().3 - p[0].3) / span.max(1e-9));
    }
    for (what, e) in [
        ("run error", &t.run_error),
        ("halted", &t.halted),
        ("comparison", &t.compare_error),
    ] {
        if let Some(e) = e {
            o.errors.push(format!("{what}: {e}"));
        }
    }
    // A trial fails its workload if the process exits nonzero (EXP-047
    // protocol, "Missing values"); older runs wrote no exit file.
    if let Some(c) = exit_code.filter(|&c| c != 0) {
        o.errors.push(format!("viewer exited {c}"));
    }
    let healthy = o.errors.is_empty() && t.non_finite_tracers == 0;
    let mut c = BTreeMap::new();
    let w = t.workload.as_str();
    if NORMAL.contains(&w) {
        c.insert("N1 p95 <= 16.7 ms".into(), o.frame_ms_p95 <= N1_P95_MS);
        c.insert(
            "N2 >= 0.1 moon periods/s".into(),
            o.moon_periods_per_s >= N2_MIN_RATE,
        );
        c.insert("N3 no errors, lockstep kept, no non-finite".into(), healthy);
    } else if w.starts_with("seek") {
        o.seek_attribution = Some(seek_attribution(&t.frames));
        let ws: Vec<&Seek> = t.seeks.iter().filter(|s| s.in_window).collect();
        o.seeks_in_window = ws.len();
        let seek_ms: Vec<f64> = t
            .frames
            .iter()
            .filter(|f| f.seeking)
            .map(|f| f.ms)
            .collect();
        o.seek_frame_ms_p95 = (!seek_ms.is_empty()).then(|| pct(&seek_ms, 0.95));
        let rates: Vec<f64> = ws
            .iter()
            .filter(|s| !s.cancelled && s.moon_periods >= 1.0)
            .map(|s| s.moon_periods / (s.wall_ms * 1e-3))
            .collect();
        o.seek_rate_median = median(&rates);
        let short: Vec<f64> = ws
            .iter()
            .filter(|s| !s.cancelled && s.moon_periods < 1.0)
            .map(|s| s.wall_ms)
            .collect();
        o.short_seek_ms_max = short.iter().copied().reduce(f64::max);
        let done: Vec<&&Seek> = ws.iter().filter(|s| !s.cancelled).collect();
        let cold: Vec<&&&Seek> = done.iter().filter(|s| s.cold != Some(false)).collect();
        let warm: Vec<&&&Seek> = done.iter().filter(|s| s.cold == Some(false)).collect();
        o.seeks_cold = cold.len();
        o.seeks_warm = warm.len();
        o.seek_cold_ms_median = median(&cold.iter().map(|s| s.wall_ms).collect::<Vec<_>>());
        o.seek_warm_ms_median = median(&warm.iter().map(|s| s.wall_ms).collect::<Vec<_>>());
        o.seek_cold_rate_median = median(
            &cold
                .iter()
                .filter(|s| s.moon_periods >= 1.0)
                .map(|s| s.moon_periods / (s.wall_ms * 1e-3))
                .collect::<Vec<_>>(),
        );
        o.cancels = ws.iter().filter(|s| s.cancelled).count();
        o.seek_restarts = ws.iter().filter(|s| s.restarted).count();
        o.landing_mismatches = ws
            .iter()
            .filter(|s| !s.cancelled && s.landed_tick != s.expected_landing)
            .count();
        o.steps_after_cancel = ws
            .iter()
            .filter(|s| s.cancelled)
            .map(|s| s.steps_after_cancel)
            .sum();
        c.insert(
            "K1 seek-frame p95 <= 33.3 ms".into(),
            o.seek_frame_ms_p95.is_some_and(|x| x <= K1_SEEK_P95_MS),
        );
        // EXP-047: K1 must also pass under the aligned estimator G where the
        // build records the aligned fields (not the incumbent control).
        if t.frames.iter().any(|f| f.work_ms.is_some()) {
            c.insert(
                "K1 (G) aligned seek-frame p95 <= 33.3 ms".into(),
                o.seek_attribution.as_ref().is_some_and(|a| a.k1_g_pass),
            );
        }
        c.insert(
            "K2 median seek rate >= 60 periods/s".into(),
            o.seek_rate_median.is_some_and(|x| x >= K2_MIN_SEEK_RATE),
        );
        // Not applicable when no seek ran long enough to be cancelled.
        c.insert(
            "K3 cancels stop at once (0 steps after)".into(),
            o.steps_after_cancel == 0,
        );
        c.insert(
            "K4 every landing is the timeline's landing".into(),
            o.landing_mismatches == 0 && ws.iter().any(|s| !s.cancelled),
        );
        c.insert("K5 no errors, no non-finite".into(), healthy);
        c.insert(
            "K6 short seeks land within 1 s".into(),
            o.short_seek_ms_max.is_none_or(|x| x <= K6_SHORT_SEEK_MS),
        );
    } else if STRESS.contains(&w) {
        c.insert(
            "T1 max frame <= 250 ms".into(),
            o.frame_ms_max <= T1_MAX_FRAME_MS,
        );
        c.insert(
            "T2 >= 10 moon periods/s".into(),
            o.moon_periods_per_s >= T2_MIN_RATE,
        );
        c.insert("T3 no errors, no non-finite".into(), healthy);
        if t.trial == 1 {
            c.insert(
                "T4 saved record replays to the live digest".into(),
                replay == Some(true),
            );
        }
    }
    o.pass = c.values().all(|&b| b);
    o.checks = c;
    o
}

#[derive(Serialize)]
struct WorkloadSummary {
    tracers: usize,
    workload: String,
    trials: usize,
    pass_all: bool,
    frame_ms_p50_median: f64,
    frame_ms_p95_worst: f64,
    frame_ms_p99_worst: f64,
    frame_ms_max_worst: f64,
    moon_periods_per_s_min: f64,
    gpu_util_mean: Option<f64>,
    gpu_mem_mib_max: Option<f64>,
    power_w_mean: Option<f64>,
    j_per_moon_period_median: Option<f64>,
    failed_checks: Vec<String>,
}

#[derive(Serialize)]
struct ScaleVerdict {
    tracers: usize,
    accuracy_pass: Option<bool>,
    normal_pass: bool,
    seek_pass: bool,
    stress_pass: bool,
    limited_release: bool,
    full_release: bool,
}

#[derive(Serialize)]
struct Results {
    schema: &'static str,
    revision: String,
    /// EXP-047: "pass: pin <sha>" for a confirmatory run whose meta.json
    /// matched the pin's freeze.json, else "not confirmatory".
    freeze_check: String,
    trials_found: usize,
    idle_power_w: f64,
    idle_gpu_mem_mib: f64,
    trials: Vec<TrialOut>,
    workloads: Vec<WorkloadSummary>,
    scales: Vec<ScaleVerdict>,
    largest_full_release: Option<usize>,
    largest_limited_release: Option<usize>,
}

pub fn analyze(dir: &Path) -> ExitCode {
    let meta_text = std::fs::read_to_string(dir.join("meta.json")).ok();
    let meta: Meta = match meta_text
        .as_deref()
        .and_then(|t| serde_json::from_str(t).ok())
    {
        Some(m) => m,
        None => {
            eprintln!("{}: missing or invalid meta.json", dir.display());
            return ExitCode::from(2);
        }
    };
    // EXP-047 protocol "Freeze" step 5: a confirmatory run is scored only if
    // its meta.json pin and blobs match the pin's freeze.json.
    let meta_value: serde_json::Value = meta_text
        .as_deref()
        .and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or_default();
    let freeze_check = match crate::freeze::repo_root(dir)
        .and_then(|repo| crate::freeze::check_run_meta(&repo, &meta_value))
    {
        Ok(None) => "not confirmatory".to_string(),
        Ok(Some(pin)) => format!("pass: pin {pin}"),
        Err(e) if meta_value["exp047"].is_null() => format!("not confirmatory ({e})"),
        Err(e) => {
            eprintln!(
                "{}: refusing to score a confirmatory run: {e}",
                dir.display()
            );
            return ExitCode::from(3);
        }
    };
    let off = meta.utc_offset_minutes;
    let idle_rows = read_gpu(&dir.join("idle.gpu.csv"), off);
    let idle = Idle {
        power_w: if idle_rows.len() >= 2 {
            energy(&idle_rows) / ((idle_rows.last().unwrap().0 - idle_rows[0].0) * 1e-3)
        } else {
            0.0
        },
        mem_mib: idle_rows.iter().map(|r| r.2).fold(0.0, f64::max),
    };
    let mut trials = Vec::new();
    let workloads: Vec<&str> = NORMAL
        .iter()
        .chain(&["seek"])
        // EXP-047 seek workloads: scored with the K criteria; Milestone 3's
        // release rule below still reads only its own eight workloads.
        .chain(&["seek-long", "seek-cold", "seek-compare2", "seek-evict"])
        .chain(&STRESS)
        .copied()
        .collect();
    for &n in &SCALES {
        for &w in &workloads {
            for k in 1..=TRIALS {
                let base = dir.join(format!("trials/{n}/{w}/trial-{k}"));
                let Some(t) = std::fs::read_to_string(base.with_extension("json"))
                    .ok()
                    .and_then(|s| serde_json::from_str::<Trial>(&s).ok())
                else {
                    continue;
                };
                let gpu = read_gpu(&base.with_extension("gpu.csv"), off);
                let pr = read_proc(&base.with_extension("proc.csv"));
                let gm = read_gpumem(&base.with_extension("gpumem.csv"));
                let replay = std::fs::read_to_string(base.with_extension("replay.txt"))
                    .ok()
                    .map(|txt| {
                        let want = t.end_digests.iter().find(|d| d.run == "primary");
                        want.is_some_and(|d| {
                            txt.contains(&format!(
                                "final state digest {} at tick {}",
                                d.digest, d.tick
                            ))
                        })
                    });
                let exit = std::fs::read_to_string(base.with_extension("exit"))
                    .ok()
                    .and_then(|s| s.trim().parse::<i32>().ok());
                let mut out = trial_out(&t, &gpu, &pr, &idle, replay, exit);
                if let Some((dmax, dmean, smax)) = gm {
                    out.gpu_proc_dedicated_mib_max = Some(dmax);
                    out.gpu_proc_dedicated_mib_mean = Some(dmean);
                    out.gpu_proc_shared_mib_max = Some(smax);
                }
                trials.push(out);
            }
        }
    }
    let revision = trials
        .first()
        .map(|t| t.revision.clone())
        .unwrap_or_default();
    let mut summaries = Vec::new();
    for &n in &SCALES {
        for &w in &workloads {
            let ts: Vec<&TrialOut> = trials
                .iter()
                .filter(|t| t.tracers == n && t.workload == w)
                .collect();
            if ts.is_empty() {
                continue;
            }
            let f = |g: &dyn Fn(&TrialOut) -> f64| ts.iter().map(|t| g(t)).collect::<Vec<_>>();
            let opt = |g: &dyn Fn(&TrialOut) -> Option<f64>| {
                let v: Vec<f64> = ts.iter().filter_map(|t| g(t)).collect();
                median(&v)
            };
            let mut failed: Vec<String> = ts
                .iter()
                .flat_map(|t| {
                    t.checks
                        .iter()
                        .filter(|(_, ok)| !**ok)
                        .map(move |(k, _)| format!("trial {}: {k}", t.trial))
                })
                .collect();
            if ts.len() < TRIALS as usize {
                failed.push(format!("only {} of {TRIALS} trials", ts.len()));
            }
            summaries.push(WorkloadSummary {
                tracers: n,
                workload: w.into(),
                trials: ts.len(),
                pass_all: failed.is_empty(),
                frame_ms_p50_median: median(&f(&|t| t.frame_ms_p50)).unwrap_or(f64::NAN),
                frame_ms_p95_worst: f(&|t| t.frame_ms_p95).into_iter().fold(0.0, f64::max),
                frame_ms_p99_worst: f(&|t| t.frame_ms_p99).into_iter().fold(0.0, f64::max),
                frame_ms_max_worst: f(&|t| t.frame_ms_max).into_iter().fold(0.0, f64::max),
                moon_periods_per_s_min: f(&|t| t.moon_periods_per_s)
                    .into_iter()
                    .fold(f64::INFINITY, f64::min),
                gpu_util_mean: opt(&|t| t.gpu_util_mean),
                gpu_mem_mib_max: opt(&|t| t.gpu_mem_mib_max),
                power_w_mean: opt(&|t| t.power_w_mean),
                j_per_moon_period_median: opt(&|t| t.j_per_moon_period),
                failed_checks: failed,
            });
        }
    }
    let acc: Option<AccuracyOut> = std::fs::read_to_string(dir.join("accuracy/accuracy.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());
    let mut scales = Vec::new();
    for &n in &SCALES {
        let pass = |ws: &[&str]| {
            ws.iter().all(|w| {
                summaries
                    .iter()
                    .any(|s| s.tracers == n && s.workload == *w && s.pass_all)
            })
        };
        let accuracy_pass = acc
            .as_ref()
            .and_then(|a| a.scales.iter().find(|s| s.tracers == n))
            .map(|s| s.pass);
        let normal = pass(&NORMAL);
        let seek = pass(&["seek"]);
        let stress = pass(&STRESS);
        let limited = accuracy_pass == Some(true) && normal;
        scales.push(ScaleVerdict {
            tracers: n,
            accuracy_pass,
            normal_pass: normal,
            seek_pass: seek,
            stress_pass: stress,
            limited_release: limited,
            full_release: limited && seek && stress,
        });
    }
    let largest =
        |f: &dyn Fn(&ScaleVerdict) -> bool| scales.iter().filter(|s| f(s)).map(|s| s.tracers).max();
    let results = Results {
        schema: "cosmos-bench/qualify-results/v1",
        revision,
        freeze_check,
        trials_found: trials.len(),
        idle_power_w: idle.power_w,
        idle_gpu_mem_mib: idle.mem_mib,
        largest_full_release: largest(&|s| s.full_release),
        largest_limited_release: largest(&|s| s.limited_release),
        trials,
        workloads: summaries,
        scales,
    };
    std::fs::write(
        dir.join("results.json"),
        serde_json::to_string_pretty(&results).expect("json"),
    )
    .expect("write results.json");
    std::fs::write(dir.join("results.md"), markdown(&results, acc.as_ref()))
        .expect("write results.md");
    println!("{}", markdown(&results, acc.as_ref()));
    ExitCode::SUCCESS
}

fn yn(b: bool) -> &'static str {
    if b { "pass" } else { "FAIL" }
}

fn opt(v: Option<f64>, digits: usize) -> String {
    v.map_or("–".into(), |x| format!("{x:.digits$}"))
}

fn markdown(r: &Results, acc: Option<&AccuracyOut>) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "# Release qualification results\n\nRevision `{}` · {} trial files · idle board power {:.1} W, idle GPU memory {:.0} MiB\n",
        r.revision, r.trials_found, r.idle_power_w, r.idle_gpu_mem_mib
    );
    let _ = writeln!(
        s,
        "## Scorecard\n\n| Tracers | Accuracy (EXP-044) | Normal interactive | Seek | Stress | Limited release | Full release |\n|---|---|---|---|---|---|---|"
    );
    for v in &r.scales {
        let a = match v.accuracy_pass {
            Some(b) => yn(b),
            None => "not run",
        };
        let _ = writeln!(
            s,
            "| {} | {a} | {} | {} | {} | {} | {} |",
            v.tracers,
            yn(v.normal_pass),
            yn(v.seek_pass),
            yn(v.stress_pass),
            yn(v.limited_release),
            yn(v.full_release)
        );
    }
    let _ = writeln!(
        s,
        "\nLargest full-release configuration: {}. Largest limited (interactive) release: {}.\n",
        r.largest_full_release
            .map_or("none".into(), |n| n.to_string()),
        r.largest_limited_release
            .map_or("none".into(), |n| n.to_string())
    );
    if let Some(a) = acc {
        let _ = writeln!(
            s,
            "## Accuracy (EXP-044, ten moon periods, 1,024-tracer sample vs RK4)\n\n| Tracers | Schedule | p99 Δr/r₀ | moon effect RMS | refinement | non-finite (all) | Kepler failures | encounter tracers | pass |\n|---|---|---|---|---|---|---|---|---|"
        );
        for sc in &a.scales {
            for row in &sc.rows {
                let _ = writeln!(
                    s,
                    "| {} | {} | {:.3e} | {:.3e} | {:.2e} | {} | {} | {} | {} |",
                    sc.tracers,
                    row.schedule,
                    row.p99_pos_rel,
                    row.moon_effect_pos_rel_rms,
                    sc.reference_refinement,
                    row.population_non_finite_tracers,
                    row.population_newton_failures,
                    row.population_encounter_tracers,
                    yn(row.pass_a1_position
                        && row.pass_a2_moon_effect
                        && row.pass_a4_finite
                        && sc.pass_a3_reference)
                );
            }
        }
        s.push('\n');
    }
    let _ = writeln!(
        s,
        "## Workloads (five 30 s trials each)\n\n| Tracers | Workload | p50 (median) | p95 (worst) | p99 (worst) | max (worst) | periods/s (min) | GPU util | GPU mem MiB | power W | J/period | verdict |\n|---|---|---|---|---|---|---|---|---|---|---|---|"
    );
    for w in &r.workloads {
        let _ = writeln!(
            s,
            "| {} | {} | {:.2} | {:.2} | {:.2} | {:.1} | {:.3} | {} | {} | {} | {} | {} |",
            w.tracers,
            w.workload,
            w.frame_ms_p50_median,
            w.frame_ms_p95_worst,
            w.frame_ms_p99_worst,
            w.frame_ms_max_worst,
            w.moon_periods_per_s_min,
            opt(w.gpu_util_mean, 0),
            opt(w.gpu_mem_mib_max, 0),
            opt(w.power_w_mean, 1),
            opt(w.j_per_moon_period_median, 2),
            if w.pass_all {
                "pass".to_string()
            } else {
                format!("FAIL: {}", w.failed_checks.join("; "))
            }
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(ms: f64, seeking: bool) -> Frame {
        Frame {
            ms,
            steps: 0,
            sync_ms: 0.0,
            work_ms: None,
            dispatches: None,
            op_ms: None,
            acquire_ms: 0.0,
            seeking,
            limited: false,
        }
    }

    /// H takes each seek frame's own record (the preceding interval); G
    /// takes the next record, so the final seek frame's cost (45 ms here)
    /// counts under G and is the cost H leaves out.
    #[test]
    fn aligned_estimator_shifts_by_one_frame() {
        let frames = [
            f(2.0, false),
            f(2.0, true),
            f(40.0, true),
            f(45.0, false),
            f(2.0, false),
        ];
        let a = seek_attribution(&frames);
        assert_eq!(a.h.n, 2);
        assert_eq!(a.h.max, Some(40.0));
        assert_eq!(a.g.n, 2);
        assert_eq!(a.g.p50, Some(40.0));
        assert_eq!(a.g.max, Some(45.0));
        assert_eq!(a.h_left_out.max, Some(45.0));
        assert_eq!(a.g_missing, 0);
        assert!(!a.k1_g_pass);
        assert!(!a.k1_h_pass);
        let last = [f(2.0, false), f(10.0, true)];
        assert_eq!(seek_attribution(&last).g_missing, 1);
    }
}
