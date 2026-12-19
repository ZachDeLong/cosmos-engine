//! EXP-046 evaluation: lane metrics, paired bootstrap comparisons, the
//! trust rule and the falsification checks of
//! docs/validation/lane-depth-protocol.md.
//!
//! Reads the main Wisdom–Holman runs (`--dir`), optionally the
//! independent reference (`--reference`, runs named `radau-…`) and GPU
//! runs (`--gpu`, runs named `gpu-…`), and writes one JSON report plus a
//! Markdown summary next to it.

// Bin-width index w addresses several parallel arrays (widths, counts,
// per-width profiles) at once.
#![allow(clippy::needless_range_loop)]

use crate::lane_depth::{
    CONFIRM_SEEDS, EDIT_AT, EPOCHS, LADDER_SPP, LONG_EPOCH, N_CONTROL, N_GPU, N_GPU_NESTED,
    N_LADDER64, N_MAIN, N_NESTED, PILOT_SEED, Spec, configs, epoch_label,
};
use cosmos_core::scenario::RING_MOON_MASS;
use cosmos_reference::lane_depth::{
    BIN_COUNTS, BIN_WIDTHS, Inputs, LANES, LaneMetrics, METRICS, Measured, PROTOCOL_BIN, Snapshot,
    density_bins, measure, resonance_radius, std_dev, window_half,
};
use cosmos_reference::lanes::{self, R_MAX, R_MIN};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// (scenario, epoch bits, lane index, metric index · 4 + bin-width index).
type Key = (String, usize, usize, usize);
/// Per-seed (value, σ) at the largest population.
type PerSeed = BTreeMap<Key, Vec<(f64, f64)>>;

// ---------------------------------------------------------------- tolerances

/// Tolerance τ of a lane metric. Relative metrics scale with `reference`
/// (the seed-mean value of that cell at the largest CPU population).
pub fn tolerance(metric: &str, reference: f64) -> f64 {
    match metric {
        "core" | "min" => 0.03,
        "centre" | "e_peak_r" => 5e-4,
        "width" => 0.2 * reference.abs(),
        "e_peak" | "e_core" => 0.05 * reference.abs(),
        _ => f64::NAN,
    }
}

/// Tolerance of the per-bin density deficit.
pub const TAU_DENSITY: f64 = 0.03;
/// Bootstrap replicates (excluding replicate 0).
pub const BOOT: u32 = 200;
/// Uncertainty calibration bounds on the pooled χ²/dof of seed scatter.
pub const CALIBRATION: (f64, f64) = (0.67, 1.5);
/// An error is shown (Fail rather than Unresolved) when it exceeds τ/2 by
/// this many σ: per lane metric, and per density bin.
pub const Z_SHOWN: f64 = 3.0;
pub const Z_SHOWN_BIN: f64 = 4.0;
/// Significance used by the existence and artefact checks.
pub const Z_LANE: f64 = 5.0;
/// Error-free order of WH truncation: err16 ≈ (4/3)|Δ(16, 32)|.
pub const RICHARDSON_32: f64 = 4.0 / 3.0;
/// Bound on control tracers changing bin (finest bins), and on |r − r0|.
pub const CONTROL_FLIP_FRACTION: f64 = 1e-5;
pub const CONTROL_MAX_DR: f64 = 1e-9;
/// A metric is binned if it depends on the bin width.
pub fn binned(metric: &str) -> bool {
    !matches!(metric, "core" | "e_core")
}

// ---------------------------------------------------------------- report

#[derive(Serialize, Clone, Debug)]
pub struct Value {
    /// cpu (f64 WH, the main runs) or gpu (large-population GPU runs).
    pub source: String,
    pub config: String,
    pub seed: u64,
    pub epoch: f64,
    pub n: usize,
    pub lane: String,
    pub metric: String,
    pub bin: f64,
    pub value: f64,
    pub sigma: f64,
    pub nan_fraction: f64,
}

#[derive(Serialize, Clone, Debug)]
pub struct Comparison {
    /// dt-32, dt-64, reference, reference-32, bin, strobe, gpu (paired
    /// GPU − CPU on the main population)
    pub kind: String,
    /// Population the comparison was made on: cpu or gpu (large GPU runs).
    pub source: String,
    pub config: String,
    pub seed: u64,
    pub epoch: f64,
    pub n: usize,
    pub lane: String,
    pub metric: String,
    pub bin: f64,
    pub delta: f64,
    pub sigma: f64,
    /// Error bound U compared with τ/2 (|Δ| + 2σ, scaled for dt-32).
    pub bound: f64,
    pub tol: f64,
    pub nan_fraction: f64,
    pub pass: bool,
    /// |Δ| − 3σ > τ/2 (scaled like the bound): an error shown at 3σ.
    pub significant: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct DensityRow {
    /// sampling, dt-32, dt-64, reference, strobe, gpu
    pub kind: String,
    pub source: String,
    pub config: String,
    pub seed: u64,
    pub epoch: f64,
    pub n: usize,
    pub bin: f64,
    /// Sampling: median σ(D_i) over density bins. Systematic: 99th
    /// percentile over bins of |ΔD_i| + 2σ(ΔD_i).
    pub statistic: f64,
    pub tol: f64,
    pub pass: bool,
    /// Paired comparisons: some bin has |ΔD_i| − 4σ > τ/2.
    pub significant: bool,
    pub bins: usize,
}

#[derive(Serialize, Clone, Debug)]
pub struct DensityTrust {
    pub config: String,
    pub epoch: f64,
    pub bin: f64,
    pub n_min_cpu: Option<usize>,
    pub truncation: Option<bool>,
    pub reference: Option<bool>,
    pub strobe: Option<bool>,
    pub gpu: Option<bool>,
    pub verdict: String,
    pub n_min_gpu: Option<usize>,
    pub gpu_strobe: Option<bool>,
    pub gpu_verdict: String,
    pub reasons: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Trust {
    pub config: String,
    pub epoch: f64,
    pub lane: String,
    pub metric: String,
    pub bin: f64,
    pub tol: f64,
    /// Smallest nested CPU population whose (calibrated) σ ≤ τ/2.
    pub n_min_cpu: Option<usize>,
    /// σ at the largest CPU population, and the population needed by
    /// σ ∝ N^(-1/2) from it.
    pub sigma_max_n: f64,
    pub n_needed: f64,
    pub truncation: Option<bool>,
    pub reference: Option<bool>,
    pub binning: Option<bool>,
    pub strobe: Option<bool>,
    /// Paired GPU − CPU agreement on the main population (G).
    pub gpu: Option<bool>,
    /// trusted | trusted-at-larger-n | convergence-only | not-trusted
    pub verdict: String,
    pub reasons: Vec<String>,
    /// GPU large-population verdict: smallest GPU population meeting
    /// σ ≤ τ/2, and binning and stroboscopic checks made on those runs.
    pub n_min_gpu: Option<usize>,
    pub gpu_binning: Option<bool>,
    pub gpu_strobe: Option<bool>,
    /// trusted-gpu | trusted-gpu-convergence-only | not-trusted | not-measured
    pub gpu_verdict: String,
    pub gpu_reasons: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Check {
    pub id: String,
    pub pass: bool,
    pub detail: String,
}

#[derive(Serialize, Default)]
pub struct Report {
    pub suite: String,
    pub status: String,
    pub boot: u32,
    pub values: Vec<Value>,
    pub comparisons: Vec<Comparison>,
    pub density: Vec<DensityRow>,
    pub calibration: BTreeMap<String, (f64, usize, bool)>,
    pub trust: Vec<Trust>,
    pub density_trust: Vec<DensityTrust>,
    pub checks: Vec<Check>,
    pub exploratory: Vec<String>,
    pub missing: Vec<String>,
}

// ---------------------------------------------------------------- runs

struct Layout {
    suite: String,
    seeds: Vec<u64>,
    n_main: usize,
    nested: Vec<usize>,
    epochs: Vec<f64>,
    ladder_seed: u64,
}

fn layout(suite: &str) -> Option<Layout> {
    match suite {
        "confirm" => Some(Layout {
            suite: suite.into(),
            seeds: CONFIRM_SEEDS.to_vec(),
            n_main: N_MAIN,
            nested: N_NESTED.to_vec(),
            epochs: EPOCHS.to_vec(),
            ladder_seed: CONFIRM_SEEDS[0],
        }),
        "pilot" => Some(Layout {
            suite: suite.into(),
            seeds: vec![PILOT_SEED],
            n_main: 100_000,
            nested: vec![25_000, 50_000, 100_000],
            epochs: EPOCHS.to_vec(),
            ladder_seed: PILOT_SEED,
        }),
        _ => None,
    }
}

fn spec(seed: u64, n: usize, (q, edit): (f64, Option<(f64, f64)>), spp: u64) -> Spec {
    Spec {
        seed,
        n,
        q,
        edit,
        control: false,
        spp,
        epochs: Vec::new(),
    }
}

fn config_label(c: (f64, Option<(f64, f64)>)) -> String {
    let name = spec(0, 0, c, 16).name();
    name[..name.find("-s0-").unwrap()].to_string()
}

/// Lane centres (resonance radii) for a scenario at an epoch: the mass in
/// effect then.
fn centres(c: (f64, Option<(f64, f64)>), epoch: f64) -> (f64, Vec<f64>, f64) {
    let q = match c.1 {
        Some((at, q2)) if epoch > at => q2,
        _ => c.0,
    };
    (
        q,
        LANES.iter().map(|l| resonance_radius(l, q)).collect(),
        window_half(q),
    )
}

/// A snapshot of run `name`, unless the run's `run.json` exists and does
/// not say `complete` (a run with Kepler failures; protocol: its cells are
/// not trusted, so they are reported missing).
fn load(dir: &Path, name: &str, epoch: f64) -> Option<Snapshot> {
    if let Ok(t) = std::fs::read_to_string(dir.join(name).join("run.json"))
        && serde_json::from_str::<serde_json::Value>(&t).map_or(true, |v| v["complete"] != true)
    {
        return None;
    }
    Snapshot::read(&dir.join(name).join(format!("{}.lds", epoch_label(epoch)))).ok()
}

/// Epochs measured for a scenario: the protocol epochs, plus 4000.61 for
/// the nominal static moon in the confirmatory suite.
fn epochs_of(lay: &Layout, c: (f64, Option<(f64, f64)>)) -> Vec<f64> {
    let mut eps = lay.epochs.clone();
    if c == (RING_MOON_MASS, None) && lay.suite == "confirm" {
        eps.push(LONG_EPOCH);
    }
    eps
}

/// Find the run directory in `dir` whose name starts with `prefix`.
fn find_run(dir: &Path, prefix: &str) -> Option<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(prefix))
        .collect();
    v.sort();
    v.into_iter().next()
}

// ---------------------------------------------------------------- bootstrap

fn boot(inp: &Inputs, c: &[f64], half: f64, reps: u32, threads: usize) -> Vec<Measured> {
    let next = std::sync::atomic::AtomicU32::new(0);
    let out = std::sync::Mutex::new(vec![None; reps as usize + 1]);
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if k > reps {
                        break;
                    }
                    let m = measure(inp, c, half, k);
                    out.lock().unwrap()[k as usize] = Some(m);
                }
            });
        }
    });
    out.into_inner()
        .unwrap()
        .into_iter()
        .map(|m| m.unwrap())
        .collect()
}

fn metric_of(m: &LaneMetrics, i: usize) -> f64 {
    m.values()[i]
}

/// (value, σ, NaN fraction among replicates) of lane l, bin b, metric i.
fn stat(reps: &[Measured], l: usize, b: usize, i: usize) -> (f64, f64, f64) {
    let v: Vec<f64> = reps[1..]
        .iter()
        .map(|m| metric_of(&m.lanes[l][b], i))
        .collect();
    (
        metric_of(&reps[0].lanes[l][b], i),
        std_dev(&v),
        cosmos_reference::lane_depth::nan_fraction(&v),
    )
}

/// Paired difference a − b of lane metric i (bins ba, bb), its bootstrap
/// σ and NaN fraction.
fn diff(
    a: &[Measured],
    b: &[Measured],
    l: usize,
    ba: usize,
    bb: usize,
    i: usize,
) -> (f64, f64, f64) {
    let d: Vec<f64> = a[1..]
        .iter()
        .zip(&b[1..])
        .map(|(x, y)| metric_of(&x.lanes[l][ba], i) - metric_of(&y.lanes[l][bb], i))
        .collect();
    (
        metric_of(&a[0].lanes[l][ba], i) - metric_of(&b[0].lanes[l][bb], i),
        std_dev(&d),
        cosmos_reference::lane_depth::nan_fraction(&d),
    )
}

/// Density statistic over bins `bins` at width index b: sampling (median
/// σ(D_i)) for one run, or the 99th percentile of |ΔD_i| + 2σ(ΔD_i) for a
/// paired comparison (scaled by `scale`).
/// Returns (statistic, shown): for a paired comparison `shown` is the
/// largest scale · (|ΔD_i| − 4σ) over the bins, an error shown per bin at
/// 4σ (a family-wise level of a few percent over ≤ 600 bins).
fn density_stat(
    a: &[Measured],
    b: Option<&[Measured]>,
    w: usize,
    bins: &[usize],
    scale: f64,
) -> (f64, f64) {
    let mut v: Vec<f64> = Vec::with_capacity(bins.len());
    let mut lo: Vec<f64> = Vec::with_capacity(bins.len());
    for &i in bins {
        let reps: Vec<f64> = match b {
            None => a[1..].iter().map(|m| m.deficit[w][i]).collect(),
            Some(b) => a[1..]
                .iter()
                .zip(&b[1..])
                .map(|(x, y)| x.deficit[w][i] - y.deficit[w][i])
                .collect(),
        };
        let s = std_dev(&reps);
        let (x, l) = match b {
            None => (s, f64::NAN),
            Some(b) => {
                let d = (a[0].deficit[w][i] - b[0].deficit[w][i]).abs();
                (scale * (d + 2.0 * s), scale * (d - Z_SHOWN_BIN * s))
            }
        };
        if x.is_finite() {
            v.push(x);
            lo.push(l);
        }
    }
    if v.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    let q = if b.is_none() { 0.5 } else { 0.99 };
    let pick = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[((v.len() as f64 * q).ceil() as usize).clamp(1, v.len()) - 1]
    };
    let shown = lo.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (pick(v), shown)
}

fn all_density_bins(w: usize) -> Vec<usize> {
    density_bins(w).collect()
}

/// Density bins within the lane windows of `c`.
fn window_bins(w: usize, c: &[f64], half: f64) -> Vec<usize> {
    let nb = BIN_COUNTS[w];
    density_bins(w)
        .filter(|&i| {
            let r = R_MIN + (i as f64 + 0.5) * (R_MAX - R_MIN) / nb as f64;
            c.iter().any(|x| (r - x).abs() <= half)
        })
        .collect()
}

/// Density bins further than the window from every tabulated resonance
/// (any order) for mass ratios `qs`.
fn quiet_bins(w: usize, qs: &[f64]) -> Vec<usize> {
    let nb = BIN_COUNTS[w];
    let res = lanes::resonances();
    density_bins(w)
        .filter(|&i| {
            let r = R_MIN + (i as f64 + 0.5) * (R_MAX - R_MIN) / nb as f64;
            qs.iter().all(|&q| {
                res.iter()
                    .all(|x| (r - lanes::resonance_radius(x, 1.0, q)).abs() > window_half(q))
            })
        })
        .collect()
}

// ---------------------------------------------------------------- evaluate

struct Ctx<'a> {
    rep: Report,
    lay: Layout,
    dir: &'a Path,
    reference: Option<&'a Path>,
    gpu: Option<&'a Path>,
    reps: u32,
    threads: usize,
    /// Source tag for rows being produced: cpu or gpu.
    source: String,
}

/// Inputs from a snapshot with its initial radii as control.
fn inputs<'a>(s: &'a Snapshot, r0: &'a Snapshot) -> Inputs<'a> {
    assert_eq!(s.slots, r0.slots, "populations must match");
    Inputs {
        slots: &s.slots,
        r: &s.r,
        r_off: &r0.r,
        r0: &r0.r,
        e: &s.e,
    }
}

impl Ctx<'_> {
    fn missing(&mut self, what: String) {
        eprintln!("lane-depth evaluate: missing {what}");
        self.rep.missing.push(what);
    }

    #[allow(clippy::too_many_arguments)]
    fn compare_rows(
        &mut self,
        kind: &str,
        cfg: &str,
        seed: u64,
        epoch: f64,
        n: usize,
        a: &[Measured],
        b: &[Measured],
        scale: f64,
        refs: &BTreeMap<Key, f64>,
    ) {
        for (l, lane) in LANES.iter().enumerate() {
            for (i, metric) in METRICS.iter().enumerate() {
                for w in 0..4 {
                    if !binned(metric) && w != PROTOCOL_BIN {
                        continue;
                    }
                    let (d, s, nan) = diff(a, b, l, w, w, i);
                    let reference = refs
                        .get(&(cfg.to_string(), epoch.to_bits() as usize, l, i * 4 + w))
                        .copied()
                        .unwrap_or(f64::NAN);
                    let tol = tolerance(metric, reference);
                    let bound = scale * (d.abs() + 2.0 * s);
                    self.rep.comparisons.push(Comparison {
                        kind: kind.into(),
                        source: self.source.clone(),
                        config: cfg.into(),
                        seed,
                        epoch,
                        n,
                        lane: lane.to_string(),
                        metric: metric.to_string(),
                        bin: BIN_WIDTHS[w],
                        delta: d,
                        sigma: s,
                        bound,
                        tol,
                        nan_fraction: nan,
                        pass: bound <= tol / 2.0 && nan <= 0.05,
                        significant: false,
                    });
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn density_compare(
        &mut self,
        kind: &str,
        cfg: &str,
        seed: u64,
        epoch: f64,
        n: usize,
        a: &[Measured],
        b: &[Measured],
        scale: f64,
        bins: impl Fn(usize) -> Vec<usize>,
    ) {
        for w in 0..4 {
            let bb = bins(w);
            let (x, lower) = density_stat(a, Some(b), w, &bb, scale);
            self.rep.density.push(DensityRow {
                significant: lower > TAU_DENSITY / 2.0,
                kind: kind.into(),
                source: self.source.clone(),
                config: cfg.into(),
                seed,
                epoch,
                n,
                bin: BIN_WIDTHS[w],
                statistic: x,
                tol: TAU_DENSITY,
                pass: x <= TAU_DENSITY / 2.0,
                bins: bb.len(),
            });
        }
    }
}

pub fn run(pos: &[String], opts: &BTreeMap<String, String>, threads: usize) -> ExitCode {
    let (Some(suite), Some(dir), Some(out)) = (pos.first(), opts.get("dir"), opts.get("out"))
    else {
        eprintln!(
            "usage: cosmos-bench lane-depth evaluate pilot|confirm --dir DIR --out PATH [--reference DIR] [--gpu DIR] [--boot B]"
        );
        return ExitCode::from(2);
    };
    let Some(lay) = layout(suite) else {
        eprintln!("unknown suite {suite}");
        return ExitCode::from(2);
    };
    let reps = opts
        .get("boot")
        .and_then(|b| b.parse().ok())
        .unwrap_or(BOOT);
    let reference = opts.get("reference").map(PathBuf::from);
    let gpu = opts.get("gpu").map(PathBuf::from);
    let mut ctx = Ctx {
        rep: Report {
            suite: suite.clone(),
            status: if suite == "pilot" {
                "exploratory (pilot, development seed)".into()
            } else {
                "confirmatory (pre-registered)".into()
            },
            boot: reps,
            ..Default::default()
        },
        lay,
        dir: Path::new(dir),
        reference: reference.as_deref(),
        gpu: gpu.as_deref(),
        reps,
        threads,
        source: "cpu".into(),
    };
    evaluate(&mut ctx);
    let out = PathBuf::from(out);
    if let Some(p) = out.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    let json = serde_json::to_string_pretty(&ctx.rep).expect("json");
    if let Err(e) = std::fs::write(&out, json) {
        eprintln!("{}: {e}", out.display());
        return ExitCode::from(2);
    }
    let md = markdown(&ctx.rep);
    let _ = std::fs::write(out.with_extension("md"), md);
    eprintln!("wrote {} and .md", out.display());
    ExitCode::SUCCESS
}

fn evaluate(ctx: &mut Ctx) {
    let seeds = ctx.lay.seeds.clone();
    let epochs = ctx.lay.epochs.clone();
    let n_main = ctx.lay.n_main;
    let nominal = (RING_MOON_MASS, None);
    let mut cfgs = configs();
    if ctx.lay.suite == "pilot" {
        cfgs = vec![
            nominal,
            (4e-5, None),
            (2.5e-6, None),
            (RING_MOON_MASS, Some((EDIT_AT, 4e-5))),
        ];
    }
    // Seed-mean values at the largest population: references for relative
    // tolerances, keyed by (config, epoch bits, lane, metric·4 + bin).
    let mut refs: BTreeMap<Key, f64> = BTreeMap::new();
    // Per-seed values at n_main for calibration and predictions:
    // (config, epoch bits, lane, metric·4 + bin) → [(value, σ)].
    let mut per_seed: PerSeed = BTreeMap::new();
    // Main runs: values at nested N, binning and strobe comparisons.
    let dir = ctx.dir;
    let main_boot = runs_pass(
        ctx,
        dir,
        "",
        n_main,
        &ctx.lay.nested.clone(),
        &cfgs,
        &mut per_seed,
        Some(ctx.lay.ladder_seed),
    );
    for (k, v) in &per_seed {
        let f: Vec<f64> = v.iter().map(|x| x.0).filter(|x| x.is_finite()).collect();
        if !f.is_empty() {
            refs.insert(k.clone(), f.iter().sum::<f64>() / f.len() as f64);
        }
    }
    // Binning rows for the ladder seed (kept for the ladder below).
    let keys: Vec<(String, u64, usize)> = main_boot.keys().cloned().collect();
    for k in &keys {
        let m = main_boot[k].clone();
        bin_rows(
            ctx,
            &k.0,
            k.1,
            f64::from_bits(k.2 as u64),
            n_main,
            &m,
            &refs,
        );
    }
    // Calibration: pooled χ²/dof of seed scatter against bootstrap σ.
    calibrate(ctx, &per_seed, "");
    // Timestep ladder: 16 vs 32 on the ladder seed (whole main population);
    // nominal also 16 vs 64 on a prefix.
    let s0 = ctx.lay.ladder_seed;
    for &c in &cfgs {
        let cfg = config_label(c);
        let mut eps = epochs.clone();
        if c == nominal && ctx.lay.suite == "confirm" {
            eps.push(LONG_EPOCH);
        }
        let n32 = if ctx.lay.suite == "pilot" { 0 } else { n_main };
        let name32 = spec(s0, n32, c, LADDER_SPP).name();
        let n64 = if ctx.lay.suite == "pilot" {
            25_000
        } else {
            N_LADDER64
        };
        let name64 = spec(s0, n64, c, 64).name();
        let name16 = spec(s0, n_main, c, 16).name();
        let r0 = load(ctx.dir, &name16, 0.0);
        let mut dt_worst = (0.0f64, 0.0f64, 0.0f64);
        let had_32 = load(ctx.dir, &name32, 0.0).is_some();
        for &ep in &eps {
            let (_, cs, half) = centres(c, ep);
            let Some(m16) = main_boot
                .get(&(cfg.clone(), s0, ep.to_bits() as usize))
                .cloned()
            else {
                continue;
            };
            if let (Some(s32), Some(r0)) = (load(ctx.dir, &name32, ep), r0.as_ref()) {
                let m32 = boot(&inputs(&s32, r0), &cs, half, ctx.reps, ctx.threads);
                let mut qs = vec![c.0];
                if let Some((_, q2)) = c.1 {
                    qs.push(q2);
                }
                for &i in &quiet_bins(PROTOCOL_BIN, &qs) {
                    let d: Vec<f64> = m16[1..]
                        .iter()
                        .zip(&m32[1..])
                        .map(|(a, b)| a.deficit[PROTOCOL_BIN][i] - b.deficit[PROTOCOL_BIN][i])
                        .collect();
                    let s = std_dev(&d);
                    let delta = m16[0].deficit[PROTOCOL_BIN][i] - m32[0].deficit[PROTOCOL_BIN][i];
                    if s > 0.0 && (delta / s).abs() > dt_worst.0.abs() {
                        dt_worst = (delta / s, R_MIN + (i as f64 + 0.5) * 0.001, ep);
                    } else if s == 0.0 && delta != 0.0 {
                        dt_worst = (f64::INFINITY, R_MIN + (i as f64 + 0.5) * 0.001, ep);
                    }
                }
                ctx.compare_rows(
                    "dt-32",
                    &cfg,
                    s0,
                    ep,
                    n_main,
                    &m16,
                    &m32,
                    RICHARDSON_32,
                    &refs,
                );
                ctx.density_compare(
                    "dt-32",
                    &cfg,
                    s0,
                    ep,
                    n_main,
                    &m16,
                    &m32,
                    RICHARDSON_32,
                    all_density_bins,
                );
            } else if n32 > 0 {
                ctx.missing(format!("{name32} t{ep}"));
            }
            if let (Some(s64), Some(r0)) = (load(ctx.dir, &name64, ep), r0.as_ref()) {
                let r0p = r0.prefix(n64);
                let s16 = load(ctx.dir, &name16, ep).unwrap().prefix(n64);
                let a = boot(&inputs(&s16, &r0p), &cs, half, ctx.reps, ctx.threads);
                let b = boot(&inputs(&s64, &r0p), &cs, half, ctx.reps, ctx.threads);
                ctx.compare_rows("dt-64", &cfg, s0, ep, n64, &a, &b, 1.0, &refs);
                ctx.density_compare("dt-64", &cfg, s0, ep, n64, &a, &b, 1.0, all_density_bins);
            }
        }
        if had_32 {
            ctx.rep.checks.push(Check {
                id: format!("F3b no timestep feature {cfg}"),
                pass: dt_worst.0.abs() < Z_LANE,
                detail: format!(
                    "largest |z| of the paired 16 − 32 deficit difference outside resonance windows: {:.1} at r {:.4}, t{}",
                    dt_worst.0, dt_worst.1, dt_worst.2
                ),
            });
        }
    }
    // Independent reference: WH16 (and WH32) against Gauss–Radau on the
    // reference population.
    // Reference comparisons count only if the reference verification
    // (V-R1–V-R3, `verify.json` in the reference directory) passed.
    let verified = ctx.reference.is_some_and(|d| {
        std::fs::read_to_string(d.join("verify.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .is_some_and(|v| v["pass"] == true)
    });
    if ctx.reference.is_some() {
        ctx.rep.checks.push(Check {
            id: "V-R reference verification".into(),
            pass: verified,
            detail: "verify.json in the reference directory (V-R1–V-R3); reference comparisons are not measured unless it passes".into(),
        });
    }
    if let Some(rdir) = ctx.reference.filter(|_| verified) {
        for &c in &cfgs {
            let cfg = config_label(c);
            let Some(rname) = find_run(rdir, &format!("radau-{cfg}-s{s0}-")) else {
                ctx.missing(format!("radau-{cfg}-s{s0}"));
                continue;
            };
            let name16 = spec(s0, n_main, c, 16).name();
            let name32 = spec(s0, n_main, c, LADDER_SPP).name();
            let Some(r0full) = load(ctx.dir, &name16, 0.0) else {
                continue;
            };
            for &ep in &epochs {
                let Some(rs) = load(rdir, &rname, ep) else {
                    ctx.missing(format!("{rname} t{ep}"));
                    continue;
                };
                let (_, cs, half) = centres(c, ep);
                let r0 = r0full.restrict(&rs.slots);
                let Some(s16) = load(ctx.dir, &name16, ep) else {
                    continue;
                };
                let s16 = s16.restrict(&rs.slots);
                let mr = boot(&inputs(&rs, &r0), &cs, half, ctx.reps, ctx.threads);
                let m16 = boot(&inputs(&s16, &r0), &cs, half, ctx.reps, ctx.threads);
                let n = rs.len();
                ctx.compare_rows("reference", &cfg, s0, ep, n, &m16, &mr, 1.0, &refs);
                let cs2 = cs.clone();
                ctx.density_compare("reference", &cfg, s0, ep, n, &m16, &mr, 1.0, move |w| {
                    window_bins(w, &cs2, half)
                });
                if let Some(s32) = load(ctx.dir, &name32, ep) {
                    let s32 = s32.restrict(&rs.slots);
                    let m32 = boot(&inputs(&s32, &r0), &cs, half, ctx.reps, ctx.threads);
                    ctx.compare_rows("reference-32", &cfg, s0, ep, n, &m32, &mr, 1.0, &refs);
                }
                // Completeness: main-run tracers outside the reference
                // population that sit inside a lane window now.
                let full = load(ctx.dir, &name16, ep).unwrap();
                let nref = std::fs::read_to_string(rdir.join(&rname).join("run.json"))
                    .ok()
                    .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                    .and_then(|v| v["nref"].as_u64())
                    .map_or(0, |n| n as usize);
                let outside = (0..full.len())
                    .filter(|&i| {
                        (full.slots[i] as usize) < nref
                            && rs.slots.binary_search(&full.slots[i]).is_err()
                            && cs.iter().any(|c| (full.r[i] - c).abs() <= half)
                    })
                    .count();
                // Reported, not gated (protocol): always listed as passing.
                ctx.rep.checks.push(Check {
                    id: format!("V-C completeness (reported) {cfg} t{ep}"),
                    pass: true,
                    detail: format!("{outside} tracers outside the reference population are inside a lane window"),
                });
            }
        }
    }
    // GPU runs (Windows): paired with the CPU main runs, same population.
    let mut vg1: Vec<(String, bool)> = Vec::new();
    if let Some(gdir) = ctx.gpu {
        for &c in &cfgs {
            let cfg = config_label(c);
            for &seed in &seeds {
                let name16 = spec(seed, n_main, c, 16).name();
                let gname = format!("gpu-{name16}");
                let Some(r0) = load(ctx.dir, &name16, 0.0) else {
                    continue;
                };
                let big = format!("gpu-{}", spec(seed, N_GPU, c, 16).name());
                for ep in epochs_of(&ctx.lay, c) {
                    // The paired run, or the main-population prefix of the
                    // large run (tracers are independent; V-G1 checks it).
                    let paired = load(gdir, &gname, ep);
                    let prefix = load(gdir, &big, ep).map(|b| b.prefix(n_main));
                    if let (Some(a), Some(b)) = (&paired, &prefix) {
                        vg1.push((
                            format!("{gname} t{ep}"),
                            a.slots == b.slots && a.r == b.r && a.e == b.e,
                        ));
                    }
                    let g = paired.or(prefix);
                    let (Some(g), Some(s)) = (g, load(ctx.dir, &name16, ep)) else {
                        ctx.missing(format!("{gname} t{ep}"));
                        continue;
                    };
                    if g.slots != r0.slots {
                        ctx.missing(format!("{gname} t{ep} (tracer slots differ)"));
                        continue;
                    }
                    let (_, cs, half) = centres(c, ep);
                    let mg = boot(&inputs(&g, &r0), &cs, half, ctx.reps, ctx.threads);
                    let mc = boot(&inputs(&s, &r0), &cs, half, ctx.reps, ctx.threads);
                    ctx.compare_rows("gpu", &cfg, seed, ep, n_main, &mg, &mc, 1.0, &refs);
                    ctx.density_compare(
                        "gpu",
                        &cfg,
                        seed,
                        ep,
                        n_main,
                        &mg,
                        &mc,
                        1.0,
                        all_density_bins,
                    );
                }
            }
        }
    }
    if ctx.gpu.is_some() {
        ctx.rep.checks.push(Check {
            id: "V-G1 GPU prefix equals a separate main-population run".into(),
            pass: !vg1.is_empty() && vg1.iter().all(|x| x.1),
            detail: if vg1.is_empty() {
                "not measured: no separate 250,000-tracer GPU run alongside its large run".into()
            } else {
                format!(
                    "{} snapshot pairs compared, {} bitwise equal",
                    vg1.len(),
                    vg1.iter().filter(|x| x.1).count()
                )
            },
        });
    }
    // Large GPU runs (Windows): sampling, binning and stroboscopic checks
    // at populations the CPU cannot reach.
    if let Some(gdir) = ctx.gpu {
        ctx.source = "gpu".into();
        let mut per_seed_gpu = PerSeed::new();
        let _ = runs_pass(
            ctx,
            gdir,
            "gpu-",
            N_GPU,
            &N_GPU_NESTED,
            &cfgs,
            &mut per_seed_gpu,
            None,
        );
        calibrate(ctx, &per_seed_gpu, "gpu:");
        ctx.source = "cpu".into();
    }
    // Relative tolerances need the seed means, which exist only after the
    // main loop: set every comparison's τ and verdict here.
    for c in ctx.rep.comparisons.iter_mut() {
        let l = LANES.iter().position(|x| *x == c.lane).unwrap();
        let i = METRICS.iter().position(|x| *x == c.metric).unwrap();
        let w = BIN_WIDTHS.iter().position(|x| *x == c.bin).unwrap();
        let reference = refs
            .get(&(c.config.clone(), c.epoch.to_bits() as usize, l, i * 4 + w))
            .copied()
            .unwrap_or(f64::NAN);
        c.tol = tolerance(&c.metric, reference);
        c.pass = c.bound <= c.tol / 2.0 && c.nan_fraction <= 0.05;
        let scale = if c.kind == "dt-32" {
            RICHARDSON_32
        } else {
            1.0
        };
        c.significant = scale * (c.delta.abs() - Z_SHOWN * c.sigma) > c.tol / 2.0;
    }
    checks(ctx, &cfgs, &per_seed);
    trust(ctx, &cfgs, &refs);
    density_trust(ctx, &cfgs);
    exploratory(ctx, &per_seed);
}

/// Values at nested populations, binning and stroboscopic comparisons for
/// every scenario and seed of one set of runs (`prefix` + main run name in
/// `dir`). Returns the bootstrap of the `keep` seed's full population per
/// (scenario, epoch), for the timestep and reference comparisons.
#[allow(clippy::too_many_arguments)]
fn runs_pass(
    ctx: &mut Ctx,
    dir: &Path,
    prefix: &str,
    n_main: usize,
    nested: &[usize],
    cfgs: &[(f64, Option<(f64, f64)>)],
    per_seed: &mut PerSeed,
    keep: Option<u64>,
) -> BTreeMap<(String, u64, usize), Vec<Measured>> {
    let nominal = (RING_MOON_MASS, None);
    let seeds = ctx.lay.seeds.clone();
    let epochs = ctx.lay.epochs.clone();
    let mut main_boot = BTreeMap::new();
    for &c in cfgs {
        let cfg = config_label(c);
        let mut eps = epochs.clone();
        if c == nominal && ctx.lay.suite == "confirm" {
            eps.push(LONG_EPOCH);
        }
        for &seed in &seeds {
            let name = format!("{prefix}{}", spec(seed, n_main, c, 16).name());
            let Some(r0) = load(dir, &name, 0.0) else {
                ctx.missing(name.clone());
                continue;
            };
            let mut strobe: Vec<(f64, Vec<Measured>)> = Vec::new();
            for &ep in &eps {
                let Some(s) = load(dir, &name, ep) else {
                    ctx.missing(format!("{name} t{ep}"));
                    continue;
                };
                if s.slots != r0.slots {
                    ctx.missing(format!("{name} t{ep} (tracer slots differ from t0)"));
                    continue;
                }
                let (_, cs, half) = centres(c, ep);
                eprintln!("  {cfg} seed {seed} t{ep}");
                for &n in nested {
                    let sp = s.prefix(n);
                    let rp = r0.prefix(n);
                    let reps = if n == n_main { ctx.reps } else { ctx.reps / 2 };
                    let m = boot(&inputs(&sp, &rp), &cs, half, reps, ctx.threads);
                    for (l, lane) in LANES.iter().enumerate() {
                        for (i, metric) in METRICS.iter().enumerate() {
                            for w in 0..4 {
                                if !binned(metric) && w != PROTOCOL_BIN {
                                    continue;
                                }
                                let (v, sg, nan) = stat(&m, l, w, i);
                                ctx.rep.values.push(Value {
                                    source: ctx.source.clone(),
                                    config: cfg.clone(),
                                    seed,
                                    epoch: ep,
                                    n,
                                    lane: lane.to_string(),
                                    metric: metric.to_string(),
                                    bin: BIN_WIDTHS[w],
                                    value: v,
                                    sigma: sg,
                                    nan_fraction: nan,
                                });
                                if n == n_main {
                                    per_seed
                                        .entry((cfg.clone(), ep.to_bits() as usize, l, i * 4 + w))
                                        .or_default()
                                        .push((v, sg));
                                }
                            }
                        }
                    }
                    for w in 0..4 {
                        let (x, _) = density_stat(&m, None, w, &all_density_bins(w), 1.0);
                        ctx.rep.density.push(DensityRow {
                            significant: false,
                            kind: "sampling".into(),
                            source: ctx.source.clone(),
                            config: cfg.clone(),
                            seed,
                            epoch: ep,
                            n,
                            bin: BIN_WIDTHS[w],
                            statistic: x,
                            tol: TAU_DENSITY,
                            pass: x <= TAU_DENSITY / 2.0,
                            bins: all_density_bins(w).len(),
                        });
                    }
                    if n == n_main {
                        if ep == 2000.0 || ep == 2000.29 {
                            strobe.push((ep, m.clone()));
                        }
                        if Some(seed) == keep {
                            main_boot.insert((cfg.clone(), seed, ep.to_bits() as usize), m);
                        } else {
                            // Binning comparisons need only this run.
                            bin_rows(ctx, &cfg, seed, ep, n, &m, &BTreeMap::new());
                        }
                    }
                }
            }
            if let [(_, a), (_, b)] = &strobe[..] {
                let (b, a) = (a.clone(), b.clone());
                // Δ = m(2000.29) − m(2000); refs not yet complete here, so
                // relative tolerances are filled after the seed means.
                ctx.compare_rows(
                    "strobe",
                    &cfg,
                    seed,
                    2000.0,
                    n_main,
                    &a,
                    &b,
                    1.0,
                    &BTreeMap::new(),
                );
                ctx.density_compare(
                    "strobe",
                    &cfg,
                    seed,
                    2000.0,
                    n_main,
                    &a,
                    &b,
                    1.0,
                    all_density_bins,
                );
            }
        }
    }
    main_boot
}

/// Pooled χ²/dof of the seed scatter against the bootstrap σ, per metric
/// (protocol bin and binning-free metrics, epochs ≥ 500), stored under
/// `prefix` + metric.
fn calibrate(ctx: &mut Ctx, per_seed: &PerSeed, prefix: &str) {
    {
        let mut pool: BTreeMap<String, (f64, usize)> = BTreeMap::new();
        for ((cfg, ep, _, iw), v) in per_seed {
            let ep = f64::from_bits(*ep as u64);
            // Edited scenarios equal S-10 up to the edit: count those cells once.
            if ep < 500.0 || (cfg.starts_with("edit-") && ep <= EDIT_AT) {
                continue;
            }
            let (i, w) = (iw / 4, iw % 4);
            if binned(METRICS[i]) && w != PROTOCOL_BIN {
                continue;
            }
            let f: Vec<(f64, f64)> = v
                .iter()
                .copied()
                .filter(|x| x.0.is_finite() && x.1.is_finite() && x.1 > 0.0)
                .collect();
            if f.len() < 2 {
                continue;
            }
            let mean = f.iter().map(|x| x.0).sum::<f64>() / f.len() as f64;
            let var = f.iter().map(|x| x.1 * x.1).sum::<f64>() / f.len() as f64;
            let chi: f64 = f.iter().map(|x| (x.0 - mean).powi(2)).sum::<f64>() / var;
            let e = pool.entry(METRICS[i].to_string()).or_default();
            e.0 += chi;
            e.1 += f.len() - 1;
        }
        for (m, (chi, dof)) in pool {
            let r = chi / dof as f64;
            ctx.rep.calibration.insert(
                format!("{prefix}{m}"),
                (r, dof, (CALIBRATION.0..=CALIBRATION.1).contains(&r)),
            );
        }
    }
}

fn bin_rows(
    ctx: &mut Ctx,
    cfg: &str,
    seed: u64,
    ep: f64,
    n: usize,
    m: &[Measured],
    refs: &BTreeMap<Key, f64>,
) {
    // m(b) − m(b/2) for b = 0.001, 0.002, 0.004.
    for (l, lane) in LANES.iter().enumerate() {
        for (i, metric) in METRICS.iter().enumerate() {
            if !binned(metric) {
                continue;
            }
            for w in 1..4 {
                let (d, s, nan) = diff(m, m, l, w, w - 1, i);
                let reference = refs
                    .get(&(cfg.to_string(), ep.to_bits() as usize, l, i * 4 + w))
                    .copied()
                    .unwrap_or(f64::NAN);
                let tol = tolerance(metric, reference);
                let bound = d.abs() + 2.0 * s;
                ctx.rep.comparisons.push(Comparison {
                    kind: "bin".into(),
                    source: ctx.source.clone(),
                    config: cfg.into(),
                    seed,
                    epoch: ep,
                    n,
                    lane: lane.to_string(),
                    metric: metric.to_string(),
                    bin: BIN_WIDTHS[w],
                    delta: d,
                    sigma: s,
                    bound,
                    tol,
                    nan_fraction: nan,
                    pass: bound <= tol / 2.0 && nan <= 0.05,
                    significant: false,
                });
            }
        }
    }
}

fn mean_sigma(v: &[(f64, f64)]) -> (f64, f64) {
    let f: Vec<&(f64, f64)> = v.iter().filter(|x| x.0.is_finite()).collect();
    if f.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    let n = f.len() as f64;
    let mean = f.iter().map(|x| x.0).sum::<f64>() / n;
    let var = f.iter().map(|x| x.1 * x.1).sum::<f64>() / (n * n);
    (mean, var.sqrt())
}

fn checks(ctx: &mut Ctx, cfgs: &[(f64, Option<(f64, f64)>)], per_seed: &PerSeed) {
    let core = METRICS.iter().position(|m| *m == "core").unwrap();
    let centre = METRICS.iter().position(|m| *m == "centre").unwrap();
    let width = METRICS.iter().position(|m| *m == "width").unwrap();
    let e_core = METRICS.iter().position(|m| *m == "e_core").unwrap();
    let epochs = ctx.lay.epochs.clone();
    let late: Vec<f64> = epochs.iter().copied().filter(|&e| e >= 1000.37).collect();
    let late_of = |c| -> Vec<f64> {
        epochs_of(&ctx.lay, c)
            .into_iter()
            .filter(|&e| e >= 1000.37)
            .collect()
    };
    let n_seeds = ctx.lay.seeds.len();
    let static_cfgs: Vec<_> = cfgs.iter().copied().filter(|c| c.1.is_none()).collect();
    // F1 existence: core z < −5 in every seed, static masses, t ≥ 1000.37.
    for &c in &static_cfgs {
        let cfg = config_label(c);
        for (l, lane) in LANES.iter().enumerate() {
            // Every seed must give a finite z at every late epoch.
            let mut worst = f64::NEG_INFINITY;
            let mut complete = true;
            for &ep in &late_of(c) {
                let v = per_seed
                    .get(&(
                        cfg.clone(),
                        ep.to_bits() as usize,
                        l,
                        core * 4 + PROTOCOL_BIN,
                    ))
                    .cloned()
                    .unwrap_or_default();
                complete &= v.len() == n_seeds;
                for (x, s) in v {
                    let z = x / s;
                    complete &= z.is_finite();
                    worst = worst.max(z);
                }
            }
            ctx.rep.checks.push(Check {
                id: format!("F1 existence {cfg} {lane}"),
                pass: complete && worst < -Z_LANE,
                detail: format!(
                    "largest core z over seeds and epochs ≥ 1000.37: {worst:.1} (needs < −{Z_LANE})"
                ),
            });
        }
    }
    // F2 location: seed-mean centre (finest bin) within 5e-4 + 2σ of r_res(q).
    for &c in &static_cfgs {
        let cfg = config_label(c);
        for (l, lane) in LANES.iter().enumerate() {
            let rr = resonance_radius(lane, c.0);
            let mut worst = 0.0f64;
            let mut ok = true;
            for &ep in &late_of(c) {
                let v = per_seed
                    .get(&(cfg.clone(), ep.to_bits() as usize, l, centre * 4))
                    .cloned()
                    .unwrap_or_default();
                ok &= v.len() == n_seeds && v.iter().all(|x| x.0.is_finite());
                let (m, s) = mean_sigma(&v);
                let off = (m - rr).abs();
                worst = worst.max(off);
                ok &= off <= 5e-4 + 2.0 * s;
            }
            ctx.rep.checks.push(Check {
                id: format!("F2 location {cfg} {lane}"),
                pass: ok && worst.is_finite(),
                detail: format!(
                    "largest |centre − r_res| {worst:.5} (r_res {rr:.5}; bound 5e-4 + 2σ)"
                ),
            });
        }
    }
    // F5 mass ordering: e_core and width (protocol bin) increase with q.
    let qs: Vec<String> = [2.5e-6, 1e-5, 4e-5]
        .iter()
        .map(|&q| config_label((q, None)))
        .collect();
    if qs
        .iter()
        .all(|q| static_cfgs.iter().any(|c| config_label(*c) == *q))
    {
        for (l, lane) in LANES.iter().enumerate() {
            for (i, name) in [(e_core, "e_core"), (width, "width")] {
                let mut ok = true;
                let mut detail = String::new();
                for &ep in &late {
                    let ms: Vec<(f64, f64)> = qs
                        .iter()
                        .map(|q| {
                            per_seed
                                .get(&(q.clone(), ep.to_bits() as usize, l, i * 4 + PROTOCOL_BIN))
                                .map_or((f64::NAN, f64::NAN), |v| mean_sigma(v))
                        })
                        .collect();
                    for k in 0..2 {
                        let d = ms[k + 1].0 - ms[k].0;
                        let s = (ms[k].1.powi(2) + ms[k + 1].1.powi(2)).sqrt();
                        ok &= d > 2.0 * s;
                    }
                    let _ = write!(
                        detail,
                        "t{ep}: {:.4} < {:.4} < {:.4}; ",
                        ms[0].0, ms[1].0, ms[2].0
                    );
                }
                ctx.rep.checks.push(Check {
                    id: format!("F5 mass ordering {name} {lane}"),
                    pass: ok,
                    detail,
                });
            }
        }
    }
    // F3/F4 artefacts: no |z| > 5 outside every tabulated resonance window
    // in the 16-spp runs (protocol bin), and none in the paired 16 − 32
    // difference. Alias radii are listed with their z.
    for &c in cfgs {
        let cfg = config_label(c);
        let mut qs = vec![c.0];
        if let Some((_, q2)) = c.1 {
            qs.push(q2);
        }
        let quiet = quiet_bins(PROTOCOL_BIN, &qs);
        let mut worst = 0.0f64;
        let mut worst_at = 0.0;
        for &seed in &ctx.lay.seeds.clone() {
            let name = spec(seed, ctx.lay.n_main, c, 16).name();
            let Some(r0) = load(ctx.dir, &name, 0.0) else {
                continue;
            };
            for ep in epochs_of(&ctx.lay, c) {
                let Some(s) = load(ctx.dir, &name, ep) else {
                    continue;
                };
                // Paired: N_on − N_off = (tracers that entered the bin) −
                // (tracers that left it), variance ≈ entered + left.
                let mut moved_in = vec![0.0f64; 300];
                let mut moved_out = vec![0.0f64; 300];
                for k in 0..s.len() {
                    let (a, b) = (lanes::bin_of(s.r[k]), lanes::bin_of(r0.r[k]));
                    if a != b {
                        if let Some(a) = a {
                            moved_in[a] += 1.0;
                        }
                        if let Some(b) = b {
                            moved_out[b] += 1.0;
                        }
                    }
                }
                for &i in &quiet {
                    let v = moved_in[i] + moved_out[i];
                    if v > 0.0 {
                        let z = (moved_in[i] - moved_out[i]) / v.sqrt();
                        if z.abs() > worst.abs() {
                            worst = z;
                            worst_at = R_MIN + (i as f64 + 0.5) * 0.001;
                        }
                    }
                }
            }
        }
        ctx.rep.checks.push(Check {
            id: format!("F3 no unexplained feature {cfg}"),
            pass: worst.abs() < Z_LANE,
            detail: format!("largest |z| outside resonance windows (protocol bin, all seeds and epochs): {worst:.1} at r {worst_at:.4} (z = (entered − left)/√(entered + left))"),
        });
        let dt16 = cosmos_core::scenario::ring_fixture(1, 1, true).period / 16.0;
        let g = 1.0;
        let aliases = lanes::step_alias_radii(dt16, 1.0, g, g * c.0, 60);
        let shown: Vec<String> = aliases
            .iter()
            .filter(|a| quiet_bins(PROTOCOL_BIN, &qs).contains(&(((a.0 - R_MIN) / 0.001) as usize)))
            .map(|a| format!("{:.4} (j{} k{})", a.0, a.1, a.2))
            .collect();
        ctx.rep.checks.push(Check {
            id: format!("F4 alias radii {cfg}"),
            pass: worst.abs() < Z_LANE,
            detail: format!(
                "16-spp alias radii outside resonance windows: {}; covered by F3 (largest |z| {worst:.1})",
                shown.join(", ")
            ),
        });
    }
    // F6 controls: massless moon keeps every tracer at its initial radius.
    for &seed in &ctx.lay.seeds.clone() {
        let n = if ctx.lay.suite == "pilot" {
            25_000
        } else {
            N_CONTROL
        };
        let name = Spec {
            seed,
            n,
            q: RING_MOON_MASS,
            edit: None,
            control: true,
            spp: 16,
            epochs: Vec::new(),
        }
        .name();
        let Some(r0) = load(ctx.dir, &name, 0.0) else {
            ctx.missing(name);
            continue;
        };
        let mut flips = 0usize;
        let mut max_dr = 0.0f64;
        let mut count = 0usize;
        for &ep in &epochs {
            let Some(s) = load(ctx.dir, &name, ep) else {
                continue;
            };
            for i in 0..s.len() {
                max_dr = max_dr.max((s.r[i] - r0.r[i]).abs());
                let b = |r: f64| ((r - R_MIN) / ((R_MAX - R_MIN) / 600.0)).floor();
                if b(s.r[i]) != b(r0.r[i]) {
                    flips += 1;
                }
                count += 1;
            }
        }
        let frac = flips as f64 / count.max(1) as f64;
        ctx.rep.checks.push(Check {
            id: format!("F6 control seed {seed}"),
            pass: frac <= CONTROL_FLIP_FRACTION && max_dr <= CONTROL_MAX_DR && count > 0,
            detail: format!("{flips} bin changes in {count} tracer-epochs (finest bins), max |r − r0| {max_dr:.2e}"),
        });
    }
    // F7 edit identity: edited runs equal the nominal static run up to and
    // including the edit epoch.
    for &c in cfgs.iter().filter(|c| c.1.is_some()) {
        for &seed in &ctx.lay.seeds.clone() {
            let a = spec(seed, ctx.lay.n_main, c, 16).name();
            let b = spec(seed, ctx.lay.n_main, (RING_MOON_MASS, None), 16).name();
            let mut same = true;
            let mut seen = 0;
            for &ep in epochs.iter().filter(|&&e| e <= EDIT_AT) {
                match (load(ctx.dir, &a, ep), load(ctx.dir, &b, ep)) {
                    (Some(x), Some(y)) => {
                        same &= x.r == y.r && x.e == y.e;
                        seen += 1;
                    }
                    _ => same = false,
                }
            }
            ctx.rep.checks.push(Check {
                id: format!("F7 edit identity {} seed {seed}", config_label(c)),
                pass: same && seen > 0,
                detail: format!("bitwise equal to the unedited run at {seen} epochs ≤ {EDIT_AT}"),
            });
        }
    }
    // F8 calibration (CPU). GPU calibration is reported separately and is
    // not part of F8; density is not calibrated (F8 covers lane metrics).
    for (m, (r, dof, ok)) in ctx.rep.calibration.clone() {
        let gpu = m.starts_with("gpu:");
        ctx.rep.checks.push(Check {
            id: if gpu {
                format!("GPU calibration (reported) {}", &m[4..])
            } else {
                format!("F8 calibration {m}")
            },
            pass: ok,
            detail: format!(
                "pooled seed χ²/dof {r:.2} over {dof} dof (bounds {:?})",
                CALIBRATION
            ),
        });
    }
}

/// Outcome of the comparisons of one kind for one cell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Outcome {
    /// Every comparison bounds the error below τ/2 (|Δ| + 2σ ≤ τ/2).
    Pass,
    /// Not bounded, but no comparison shows an error above τ/2 at 2σ:
    /// more tracers would decide.
    Unresolved,
    /// Some comparison shows |Δ| − 3σ > τ/2 (density: a bin at 4σ).
    Fail,
}

fn outcome(rows: &[&Comparison]) -> Option<Outcome> {
    if rows.is_empty() {
        return None;
    }
    if rows.iter().all(|r| r.pass) {
        Some(Outcome::Pass)
    } else if rows.iter().any(|r| r.significant) {
        Some(Outcome::Fail)
    } else {
        Some(Outcome::Unresolved)
    }
}

fn as_pass(o: Option<Outcome>) -> Option<bool> {
    o.map(|o| o == Outcome::Pass)
}

/// Smallest population (of `source`) whose worst-seed σ, inflated by the
/// calibration, is ≤ τ/2; and the worst σ at the largest population.
#[allow(clippy::too_many_arguments)]
fn sampling(
    ctx: &Ctx,
    source: &str,
    nested: &[usize],
    cfg: &str,
    ep: f64,
    lane: &str,
    metric: &str,
    bin: f64,
    tol: f64,
) -> (Option<usize>, f64, bool) {
    // Inflation uses F8's (CPU) χ²/dof for every source, as registered.
    let _ = source;
    let key = metric.to_string();
    let infl = ctx
        .rep
        .calibration
        .get(&key)
        .map_or(1.0, |c| if c.0 > CALIBRATION.1 { c.0.sqrt() } else { 1.0 });
    let mut n_min = None;
    let mut sigma_top = f64::NAN;
    let mut nan_ok = false;
    let top = nested.iter().copied().max().unwrap_or(0);
    for &n in nested {
        let s: Vec<&Value> = ctx
            .rep
            .values
            .iter()
            .filter(|v| {
                v.source == source
                    && v.config == cfg
                    && v.epoch == ep
                    && v.n == n
                    && v.lane == lane
                    && v.metric == metric
                    && v.bin == bin
            })
            .collect();
        if s.is_empty() {
            continue;
        }
        let worst = s.iter().map(|v| v.sigma).fold(0.0, f64::max) * infl;
        let nan = s.iter().map(|v| v.nan_fraction).fold(0.0, f64::max);
        if n == top {
            sigma_top = worst;
            nan_ok = nan <= 0.05;
        }
        if n_min.is_none() && worst <= tol / 2.0 && nan <= 0.05 {
            n_min = Some(n);
        }
    }
    (n_min, sigma_top, nan_ok)
}

fn trust(ctx: &mut Ctx, cfgs: &[(f64, Option<(f64, f64)>)], refs: &BTreeMap<Key, f64>) {
    let n_main = ctx.lay.n_main;
    let nested = ctx.lay.nested.clone();
    let mut rows = Vec::new();
    for &c in cfgs {
        let cfg = config_label(c);
        let mut eps = ctx.lay.epochs.clone();
        if c == (RING_MOON_MASS, None) && ctx.lay.suite == "confirm" {
            eps.push(LONG_EPOCH);
        }
        for &ep in &eps {
            for (l, lane) in LANES.iter().enumerate() {
                for (i, metric) in METRICS.iter().enumerate() {
                    for w in 0..4 {
                        if !binned(metric) && w != PROTOCOL_BIN {
                            continue;
                        }
                        let bin = BIN_WIDTHS[w];
                        let reference = refs
                            .get(&(cfg.clone(), ep.to_bits() as usize, l, i * 4 + w))
                            .copied()
                            .unwrap_or(f64::NAN);
                        let tol = tolerance(metric, reference);
                        let (n_min, sigma_max, nan_ok) =
                            sampling(ctx, "cpu", &nested, &cfg, ep, lane, metric, bin, tol);
                        let n_needed = n_main as f64 * (2.0 * sigma_max / tol).powi(2);
                        let of = |kind: &str, source: &str| -> Option<Outcome> {
                            let rows: Vec<&Comparison> = ctx
                                .rep
                                .comparisons
                                .iter()
                                .filter(|r| {
                                    r.kind == kind
                                        && r.source == source
                                        && r.config == cfg
                                        && (r.epoch == ep || r.kind == "strobe")
                                        && r.lane == *lane
                                        && r.metric == *metric
                                        && r.bin == bin
                                })
                                .collect();
                            outcome(&rows)
                        };
                        let truncation = of("dt-32", "cpu");
                        let reference = of("reference", "cpu");
                        let ref_needed = ep <= 2000.29;
                        let bin_of = |source: &str| {
                            if !binned(metric) {
                                None
                            } else if w == 0 {
                                Some(Outcome::Unresolved)
                            } else {
                                of("bin", source)
                            }
                        };
                        let binning = bin_of("cpu");
                        let strobe = of("strobe", "cpu");
                        let gpu = of("gpu", "cpu");
                        // CPU verdict.
                        let mut reasons = Vec::new();
                        let mut hard = false;
                        let mut deferred = n_min.is_none();
                        if n_min.is_none() {
                            reasons.push(format!("sampling: σ {sigma_max:.2e} > τ/2 at {n_main}"));
                        }
                        for (o, name, required, can_defer) in [
                            (truncation, "truncation", true, false),
                            (reference, "reference", ref_needed, false),
                            (binning, "binning", binned(metric), true),
                            (strobe, "stroboscopic", true, true),
                        ] {
                            match o {
                                Some(Outcome::Pass) => {}
                                Some(Outcome::Fail) => {
                                    hard = true;
                                    reasons.push(format!("{name}: error > τ/2"));
                                }
                                Some(Outcome::Unresolved) if can_defer => {
                                    deferred = true;
                                    reasons.push(format!("{name}: unresolved at this N"));
                                }
                                Some(Outcome::Unresolved) => {
                                    hard = true;
                                    reasons.push(format!("{name}: unresolved"));
                                }
                                None if required => {
                                    hard = true;
                                    reasons.push(format!("{name}: not measured"));
                                }
                                None => {}
                            }
                        }
                        if w == 0 && binned(metric) {
                            reasons.push("finest bin: binning unverifiable".into());
                        }
                        if !nan_ok {
                            hard = true;
                            reasons.push("undefined in > 5% of replicates".into());
                        }
                        let verdict = if hard {
                            "not-trusted"
                        } else if deferred {
                            "trusted-at-larger-n"
                        } else if !ref_needed {
                            "convergence-only"
                        } else {
                            "trusted"
                        };
                        // GPU large-population verdict.
                        let gpu_nested: Vec<usize> = N_GPU_NESTED.to_vec();
                        let (n_min_gpu, sigma_gpu, gpu_nan_ok) =
                            sampling(ctx, "gpu", &gpu_nested, &cfg, ep, lane, metric, bin, tol);
                        let gpu_binning = bin_of("gpu");
                        let gpu_strobe = of("strobe", "gpu");
                        let mut gpu_reasons = Vec::new();
                        let measured = ctx.rep.values.iter().any(|v| {
                            v.source == "gpu"
                                && v.config == cfg
                                && v.epoch == ep
                                && v.lane == *lane
                                && v.metric == *metric
                                && v.bin == bin
                        });
                        let gpu_verdict = if !measured {
                            "not-measured".to_string()
                        } else {
                            for (o, name, required) in [
                                (truncation, "CPU truncation", true),
                                (reference, "CPU reference", ref_needed),
                                (gpu, "paired GPU − CPU", true),
                                (gpu_binning, "GPU binning", binned(metric)),
                                (gpu_strobe, "GPU stroboscopic", true),
                            ] {
                                match o {
                                    Some(Outcome::Pass) => {}
                                    None if !required => {}
                                    Some(o) => gpu_reasons.push(format!("{name}: {o:?}")),
                                    None => gpu_reasons.push(format!("{name}: not measured")),
                                }
                            }
                            if n_min_gpu.is_none() {
                                gpu_reasons.push(format!("GPU sampling: σ {sigma_gpu:.2e} > τ/2"));
                            }
                            if !gpu_nan_ok {
                                gpu_reasons.push("GPU: undefined in > 5% of replicates".into());
                            }
                            if !gpu_reasons.is_empty() {
                                "not-trusted".into()
                            } else if ref_needed {
                                "trusted-gpu".into()
                            } else {
                                "trusted-gpu-convergence-only".into()
                            }
                        };
                        rows.push(Trust {
                            config: cfg.clone(),
                            epoch: ep,
                            lane: lane.to_string(),
                            metric: metric.to_string(),
                            bin,
                            tol,
                            n_min_cpu: n_min,
                            sigma_max_n: sigma_max,
                            n_needed,
                            truncation: as_pass(truncation),
                            reference: as_pass(reference),
                            binning: as_pass(binning),
                            strobe: as_pass(strobe),
                            gpu: as_pass(gpu),
                            verdict: verdict.into(),
                            reasons,
                            n_min_gpu,
                            gpu_binning: as_pass(gpu_binning),
                            gpu_strobe: as_pass(gpu_strobe),
                            gpu_verdict,
                            gpu_reasons,
                        });
                    }
                }
            }
        }
    }
    ctx.rep.trust = rows;
}

fn density_outcome(rows: &[&DensityRow]) -> Option<Outcome> {
    if rows.is_empty() {
        None
    } else if rows.iter().all(|r| r.pass) {
        Some(Outcome::Pass)
    } else if rows.iter().any(|r| r.significant) {
        Some(Outcome::Fail)
    } else {
        Some(Outcome::Unresolved)
    }
}

/// The trust rule applied to the per-bin density deficit.
fn density_trust(ctx: &mut Ctx, cfgs: &[(f64, Option<(f64, f64)>)]) {
    let mut out = Vec::new();
    for &c in cfgs {
        let cfg = config_label(c);
        let mut eps = ctx.lay.epochs.clone();
        if c == (RING_MOON_MASS, None) && ctx.lay.suite == "confirm" {
            eps.push(LONG_EPOCH);
        }
        for &ep in &eps {
            for &bin in &BIN_WIDTHS {
                let rows = |kind: &str, source: &str| -> Vec<&DensityRow> {
                    ctx.rep
                        .density
                        .iter()
                        .filter(|r| {
                            r.kind == kind
                                && r.source == source
                                && r.config == cfg
                                && (r.epoch == ep || kind == "strobe")
                                && r.bin == bin
                        })
                        .collect()
                };
                let n_min = |source: &str| -> Option<usize> {
                    let s = rows("sampling", source);
                    let mut ns: Vec<usize> = s.iter().map(|r| r.n).collect();
                    ns.sort();
                    ns.dedup();
                    ns.into_iter()
                        .find(|&n| s.iter().filter(|r| r.n == n).all(|r| r.pass))
                };
                let truncation = density_outcome(&rows("dt-32", "cpu"));
                let reference = density_outcome(&rows("reference", "cpu"));
                let strobe = density_outcome(&rows("strobe", "cpu"));
                let gpu = density_outcome(&rows("gpu", "cpu"));
                let gpu_strobe = density_outcome(&rows("strobe", "gpu"));
                let (n_cpu, n_gpu) = (n_min("cpu"), n_min("gpu"));
                let ref_needed = ep <= 2000.29;
                let mut reasons = Vec::new();
                let mut hard = false;
                let mut deferred = n_cpu.is_none();
                for (o, name, required, can_defer) in [
                    (truncation, "truncation", true, false),
                    (reference, "reference (lane windows)", ref_needed, false),
                    (strobe, "stroboscopic", true, true),
                ] {
                    match o {
                        Some(Outcome::Pass) => {}
                        Some(Outcome::Fail) => {
                            hard = true;
                            reasons.push(format!("{name}: error > τ/2"));
                        }
                        Some(Outcome::Unresolved) if can_defer => {
                            deferred = true;
                            reasons.push(format!("{name}: unresolved at this N"));
                        }
                        Some(Outcome::Unresolved) => {
                            hard = true;
                            reasons.push(format!("{name}: unresolved"));
                        }
                        None if required => {
                            hard = true;
                            reasons.push(format!("{name}: not measured"));
                        }
                        None => {}
                    }
                }
                if n_cpu.is_none() {
                    reasons.push("sampling: median σ > τ/2 at every CPU N".into());
                }
                // As for binned lane metrics, the finest bin cannot be
                // checked against a finer one.
                if bin == BIN_WIDTHS[0] {
                    deferred = true;
                    reasons.push("finest bin: binning unverifiable".into());
                }
                let verdict = if hard {
                    "not-trusted"
                } else if deferred {
                    "trusted-at-larger-n"
                } else if !ref_needed {
                    "convergence-only"
                } else {
                    "trusted"
                };
                let gpu_verdict = if rows("sampling", "gpu").is_empty() {
                    "not-measured"
                } else if hard
                    || bin == BIN_WIDTHS[0]
                    || gpu != Some(Outcome::Pass)
                    || gpu_strobe != Some(Outcome::Pass)
                    || n_gpu.is_none()
                {
                    "not-trusted"
                } else if ref_needed {
                    "trusted-gpu"
                } else {
                    "trusted-gpu-convergence-only"
                };
                out.push(DensityTrust {
                    config: cfg.clone(),
                    epoch: ep,
                    bin,
                    n_min_cpu: n_cpu,
                    truncation: as_pass(truncation),
                    reference: as_pass(reference),
                    strobe: as_pass(strobe),
                    gpu: as_pass(gpu),
                    verdict: verdict.into(),
                    n_min_gpu: n_gpu,
                    gpu_strobe: as_pass(gpu_strobe),
                    gpu_verdict: gpu_verdict.into(),
                    reasons,
                });
            }
        }
    }
    ctx.rep.density_trust = out;
}

/// Labelled exploratory comparisons: an edited moon against the static
/// moon of its new mass, at the same time and at the same age.
fn exploratory(ctx: &mut Ctx, per_seed: &PerSeed) {
    let core = METRICS.iter().position(|m| *m == "core").unwrap();
    let e_core = METRICS.iter().position(|m| *m == "e_core").unwrap();
    for q2 in [4e-5, 2.5e-6] {
        let ecfg = config_label((RING_MOON_MASS, Some((EDIT_AT, q2))));
        let scfg = config_label((q2, None));
        for (l, lane) in LANES.iter().enumerate() {
            for (i, name) in [(core, "core"), (e_core, "e_core")] {
                let get = |cfg: &str, ep: f64| {
                    per_seed
                        .get(&(
                            cfg.to_string(),
                            ep.to_bits() as usize,
                            l,
                            i * 4 + PROTOCOL_BIN,
                        ))
                        .map(|v| mean_sigma(v))
                };
                if let (Some(e), Some(same_t), Some(same_age)) =
                    (get(&ecfg, 2000.0), get(&scfg, 2000.0), get(&scfg, 1000.37))
                {
                    ctx.rep.exploratory.push(format!(
                        "{ecfg} {lane} {name} at 2000: {:.4} ± {:.4}; static {scfg} at 2000 (same time): {:.4} ± {:.4}; at 1000.37 (≈ same age): {:.4} ± {:.4}",
                        e.0, e.1, same_t.0, same_t.1, same_age.0, same_age.1
                    ));
                }
            }
        }
    }
}

// ---------------------------------------------------------------- markdown

fn fmt_opt(x: Option<bool>) -> &'static str {
    match x {
        Some(true) => "pass",
        Some(false) => "fail",
        None => "–",
    }
}

pub fn markdown(r: &Report) -> String {
    let mut md = String::new();
    let _ = writeln!(
        md,
        "# EXP-046 lane metrics · {} evaluation\n\nStatus: {}. Bootstrap replicates: {}. Generated by `cosmos-bench lane-depth evaluate`.\n",
        r.suite, r.status, r.boot
    );
    if !r.missing.is_empty() {
        let _ = writeln!(
            md,
            "**Missing inputs ({}):** {}\n",
            r.missing.len(),
            r.missing.join("; ")
        );
    }
    let _ = writeln!(
        md,
        "## Checks\n\n| Check | Result | Detail |\n|---|---|---|"
    );
    for c in &r.checks {
        let _ = writeln!(
            md,
            "| {} | {} | {} |",
            c.id,
            if c.pass { "pass" } else { "**fail**" },
            c.detail
        );
    }
    let _ = writeln!(
        md,
        "\n## Uncertainty calibration\n\n| Metric | χ²/dof | dof | In bounds |\n|---|---:|---:|---|"
    );
    for (m, (x, dof, ok)) in &r.calibration {
        let _ = writeln!(
            md,
            "| {m} | {x:.2} | {dof} | {} |",
            if *ok { "yes" } else { "**no**" }
        );
    }
    // Trust summary: protocol bin and binning-free metrics, every epoch.
    let _ = writeln!(
        md,
        "\n## Trust (protocol bin 0.001 and binning-free metrics)\n\nVerdict per scenario, epoch, lane and metric. N: smallest CPU population meeting σ ≤ τ/2; N needed: from σ ∝ N^(-1/2) at the largest CPU population. GPU: verdict from the large GPU runs (needs the CPU truncation and reference checks and the paired GPU − CPU check).\n\n| Scenario | Epoch | Lane | Metric | τ | Verdict | N (CPU) | N needed | Trunc. | Ref. | Bin | Strobe | Paired GPU | GPU verdict | N (GPU) | Reasons |\n|---|---:|---|---|---:|---|---:|---:|---|---|---|---|---|---|---:|---|"
    );
    for t in r.trust.iter().filter(|t| t.bin == 0.001) {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {:.2e} | {} | {} | {:.2e} | {} | {} | {} | {} | {} | {} | {} | {} |",
            t.config,
            t.epoch,
            t.lane,
            t.metric,
            t.tol,
            t.verdict,
            t.n_min_cpu.map_or("–".into(), |n| n.to_string()),
            t.n_needed,
            fmt_opt(t.truncation),
            fmt_opt(t.reference),
            fmt_opt(t.binning),
            fmt_opt(t.strobe),
            fmt_opt(t.gpu),
            t.gpu_verdict,
            t.n_min_gpu.map_or("–".into(), |n| n.to_string()),
            t.reasons
                .iter()
                .chain(&t.gpu_reasons)
                .cloned()
                .collect::<Vec<_>>()
                .join("; ")
        );
    }
    let _ = writeln!(
        md,
        "\n## Density deficit trust\n\n| Scenario | Epoch | Bin | Verdict | N (CPU) | Trunc. | Ref. | Strobe | Paired GPU | GPU verdict | N (GPU) | Reasons |\n|---|---:|---:|---|---:|---|---|---|---|---|---:|---|"
    );
    for t in &r.density_trust {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            t.config,
            t.epoch,
            t.bin,
            t.verdict,
            t.n_min_cpu.map_or("–".into(), |n| n.to_string()),
            fmt_opt(t.truncation),
            fmt_opt(t.reference),
            fmt_opt(t.strobe),
            fmt_opt(t.gpu),
            t.gpu_verdict,
            t.n_min_gpu.map_or("–".into(), |n| n.to_string()),
            t.reasons.join("; ")
        );
    }
    let _ = writeln!(
        md,
        "\n## Density deficit (per bin)\n\n| Kind | Scenario | Seed | Epoch | N | Bin | Statistic | τ/2 | Pass |\n|---|---|---:|---:|---:|---:|---:|---:|---|"
    );
    for d in r.density.iter().filter(|d| {
        d.kind != "sampling" || d.n == *r.density.iter().map(|x| &x.n).max().unwrap_or(&0)
    }) {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} | {} | {:.4} | {:.3} | {} |",
            d.kind,
            d.config,
            d.seed,
            d.epoch,
            d.n,
            d.bin,
            d.statistic,
            d.tol / 2.0,
            if d.pass { "pass" } else { "fail" }
        );
    }
    if !r.exploratory.is_empty() {
        let _ = writeln!(md, "\n## Exploratory (not gated)\n");
        for e in &r.exploratory {
            let _ = writeln!(md, "- {e}");
        }
    }
    md
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(delta: f64, sigma: f64, tol: f64) -> Comparison {
        let bound = delta.abs() + 2.0 * sigma;
        Comparison {
            kind: "dt-32".into(),
            source: "cpu".into(),
            config: "static-q1e-5".into(),
            seed: 1,
            epoch: 2000.0,
            n: 1,
            lane: "3:2".into(),
            metric: "core".into(),
            bin: 0.001,
            delta,
            sigma,
            bound,
            tol,
            nan_fraction: 0.0,
            pass: bound <= tol / 2.0,
            significant: delta.abs() - Z_SHOWN * sigma > tol / 2.0,
        }
    }

    #[test]
    fn outcomes_separate_bounded_unresolved_and_shown_errors() {
        let ok = row(0.002, 0.003, 0.03);
        let noisy = row(0.01, 0.01, 0.03);
        let wrong = row(0.05, 0.005, 0.03);
        assert!(!row(0.03, 0.006, 0.03).significant);
        assert_eq!(outcome(&[&ok]), Some(Outcome::Pass));
        assert_eq!(outcome(&[&ok, &noisy]), Some(Outcome::Unresolved));
        assert_eq!(outcome(&[&noisy, &wrong]), Some(Outcome::Fail));
        assert_eq!(outcome(&[]), None);
    }

    #[test]
    fn incomplete_runs_are_missing() {
        let dir = std::env::temp_dir().join(format!("lane-eval-test-{}", std::process::id()));
        let run = dir.join("static-q1e-5-s1-n2-spp16");
        std::fs::create_dir_all(&run).unwrap();
        let snap = Snapshot {
            t: 0.0,
            step16: 0,
            slots: vec![0, 1],
            r: vec![0.6, 0.7],
            e: vec![0.0, 0.0],
        };
        snap.write(&run.join("t0.lds")).unwrap();
        // No run.json (a GPU run, say): readable.
        assert!(load(&dir, "static-q1e-5-s1-n2-spp16", 0.0).is_some());
        std::fs::write(run.join("run.json"), r#"{"complete": false}"#).unwrap();
        assert!(load(&dir, "static-q1e-5-s1-n2-spp16", 0.0).is_none());
        std::fs::write(run.join("run.json"), r#"{"complete": true}"#).unwrap();
        assert!(load(&dir, "static-q1e-5-s1-n2-spp16", 0.0).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tolerances_and_windows_follow_the_protocol() {
        assert_eq!(tolerance("core", 0.4), 0.03);
        assert_eq!(tolerance("centre", 0.76), 5e-4);
        assert!((tolerance("width", -0.003) - 6e-4).abs() < 1e-15);
        assert!((tolerance("e_core", 0.01) - 5e-4).abs() < 1e-15);
        let (q, cs, half) = centres((RING_MOON_MASS, Some((EDIT_AT, 4e-5))), 1000.37);
        assert_eq!((q, half), (RING_MOON_MASS, 0.006));
        let (q, _, half) = centres((RING_MOON_MASS, Some((EDIT_AT, 4e-5))), 1250.29);
        assert_eq!(q, 4e-5);
        assert!(half > 0.015 && half < 0.0152);
        assert_eq!(cs.len(), 3);
        // Quiet bins exclude every tabulated resonance window.
        let quiet = quiet_bins(PROTOCOL_BIN, &[RING_MOON_MASS]);
        for r in [0.6300, 0.7631, 0.8255, 0.7114, 0.7991, 0.6886] {
            let i = lanes::bin_of(r).unwrap();
            assert!(!quiet.contains(&i), "{r}");
        }
        assert!(quiet.contains(&lanes::bin_of(0.58).unwrap()));
        assert_eq!(config_label((4e-5, None)), "static-q4e-5");
        assert_eq!(
            config_label((RING_MOON_MASS, Some((EDIT_AT, 2.5e-6)))),
            "edit-q1e-5-to-q2.5e-6-at1000.37"
        );
    }
}
