//! Phase 0A benchmark: accuracy sweeps and CPU throughput, written as a
//! machine-readable baseline.
//!
//! ```text
//! cargo run --release -p cosmos-bench -- run   [--out baselines/phase0a.json]
//! cargo run --release -p cosmos-bench -- check [baselines/phase0a.json]
//! cargo run --release -p cosmos-bench -- gpu   [--out baselines/phase0b.json]
//! cargo run --release -p cosmos-bench -- integrators [--out baselines/phase1-integrators.json]
//! cargo run --release -p cosmos-bench -- gpu-wh [--out baselines/phase1-gpu-wh.json]
//! cargo run --release -p cosmos-bench -- lanes  [--out baselines/phase2b-lanes.json]
//! cargo run --release -p cosmos-bench -- precision probe|lab|screen|time|report --out-dir DIR
//! cargo run --release -p cosmos-bench -- encounter [--revision 1|2|3] --out-dir DIR [--no-gpu]
//! cargo run --release -p cosmos-bench -- replay record|check|dump ...   (docs/REPLAY-VERIFY.md)
//! ```
//!
//! `run` measures everything and writes JSON plus a Markdown summary on stdout.
//! `check` recomputes the accuracy results (not timings) and compares them
//! with a baseline: exact equality for hashes, relative tolerance for floats.

mod encounter;
mod encounter_abs;
mod encounter_options;
mod encounter_proto;
mod encounter_sundman;
mod encounter_sym;
mod encounter_v2;
mod encounter_v3;
mod freeze;
mod gpu;
mod gpu_wh;
mod integrators;
mod lanes;
mod m2cost;
mod m2report;
mod metadata;
mod pair;
mod precision;
mod qualify;
mod qualify_analyze;
mod replay;
mod report;
mod seek_stage0;
mod seek_verify;
mod svg;
mod wrapcmp;

use cosmos_core::Softening;
use cosmos_core::scenario;
use cosmos_reference::Leapfrog;
use cosmos_reference::experiments::{self, BinaryMetrics};
use cosmos_reference::forces::{accel_pairwise, accel_tracers};
use report::*;
use std::hint::black_box;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

const BASELINE_DEFAULT: &str = "baselines/phase0a.json";
const SWEEP: [u64; 7] = [32, 64, 128, 256, 512, 1024, 2048];
const PERIODS: u64 = 10;
const ECCENTRICITY: f64 = 0.5;
const PLUMMER_N: usize = 1024;
const PLUMMER_SEED: u64 = 20261217;
const PLUMMER_EPS: f64 = 1.0 / 128.0;
const RING_TRACERS: usize = 1024;
const RING_SEED: u64 = 20261217;
const RING_PERIODS: u64 = 3;
const RING_SWEEP: [u64; 5] = [32, 64, 128, 256, 512];
const RING_RK4_SPP: u64 = 4096;

/// Plan §1 gates for the circular acceptance binary at 128/256/512 steps.
const GATE_STEPS: [u64; 3] = [128, 256, 512];
const GATE_COM: f64 = 1e-10;
const GATE_RATIO: (f64, f64) = (3.0, 5.0);

fn main() -> ExitCode {
    #[allow(unused_mut)]
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // EXP-050, validation builds only: a leading `--validation-limit TICK`
    // lowers the last supported tick for this process.
    #[cfg(feature = "validation")]
    if args.first().map(String::as_str) == Some("--validation-limit") {
        let n: u64 = args[1].parse().expect("--validation-limit TICK");
        cosmos_core::replay::set_validation_limit(n);
        eprintln!("validation build: effective last tick {n}");
        args.drain(..2);
    }
    match args.first().map(String::as_str) {
        Some("run") => {
            let mut out = PathBuf::from(BASELINE_DEFAULT);
            let mut it = args.iter().skip(1);
            while let Some(a) = it.next() {
                match a.as_str() {
                    "--out" => out = PathBuf::from(it.next().expect("--out needs a path")),
                    other => {
                        eprintln!("unknown argument {other}");
                        return ExitCode::from(2);
                    }
                }
            }
            run(out)
        }
        Some("gpu") => {
            let out = match args.get(1).map(String::as_str) {
                Some("--out") => PathBuf::from(args.get(2).expect("--out needs a path")),
                None => PathBuf::from("baselines/phase0b.json"),
                Some(other) => {
                    eprintln!("unknown argument {other}");
                    return ExitCode::from(2);
                }
            };
            gpu::run(out)
        }
        Some("precision") => precision::run(&args[1..]),
        Some("replay") => replay::run(&args[1..]),
        Some("m2-cost") => m2cost::run(&args[1..]),
        Some("qualify") => qualify::run(&args[1..]),
        Some("seek-stage0") => seek_stage0::run(&args[1..]),
        Some("wrapcmp") => wrapcmp::run(&args[1..]),
        Some("seek-verify") => seek_verify::run(&args[1..]),
        Some("freeze") => freeze::run(&args[1..]),
        Some("encounter") => encounter::run(&args[1..]),
        Some("encounter-proto") => encounter_proto::run(&args[1..]),
        Some("lanes-f64") => lanes::explore_f64(PathBuf::from("baselines/phase2b-lanes-e1.json")),
        Some("lanes") => {
            let mut out = PathBuf::from("baselines/phase2b-lanes.json");
            let mut fig_dir: Option<PathBuf> = None;
            let mut kernel = None;
            let mut unseen = None;
            let mut it = args.iter().skip(1);
            while let Some(a) = it.next() {
                let v = it.next();
                match (a.as_str(), v) {
                    ("--out", Some(v)) => out = PathBuf::from(v),
                    ("--fig-dir", Some(v)) => fig_dir = Some(PathBuf::from(v)),
                    ("--kernel", Some(v)) => match cosmos_gpu::wh_x::XCfg::parse(v) {
                        Some(k) => kernel = Some(k),
                        None => {
                            eprintln!("unknown kernel {v}");
                            return ExitCode::from(2);
                        }
                    },
                    ("--unseen", Some(v)) => unseen = v.parse::<u64>().ok(),
                    (other, _) => {
                        eprintln!("unknown or incomplete argument {other}");
                        return ExitCode::from(2);
                    }
                }
            }
            match fig_dir {
                None if kernel.is_none() && unseen.is_none() => lanes::run(out),
                None => {
                    eprintln!("--kernel/--unseen need --fig-dir (keep the tracked figures)");
                    ExitCode::from(2)
                }
                Some(d) => lanes::run_with(out, &d, kernel, unseen),
            }
        }
        Some("gpu-wh") => {
            let out = match args.get(1).map(String::as_str) {
                Some("--out") => PathBuf::from(args.get(2).expect("--out needs a path")),
                None => PathBuf::from("baselines/phase1-gpu-wh.json"),
                Some(other) => {
                    eprintln!("unknown argument {other}");
                    return ExitCode::from(2);
                }
            };
            gpu_wh::run(out)
        }
        Some("integrators") => {
            let out = match args.get(1).map(String::as_str) {
                Some("--out") => PathBuf::from(args.get(2).expect("--out needs a path")),
                None => PathBuf::from("baselines/phase1-integrators.json"),
                Some(other) => {
                    eprintln!("unknown argument {other}");
                    return ExitCode::from(2);
                }
            };
            integrators::run(out)
        }
        Some("check") => {
            let path = args
                .get(1)
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(BASELINE_DEFAULT));
            check(path)
        }
        _ => {
            eprintln!(
                "usage: cosmos-bench run [--out PATH] | check [PATH] | gpu [--out PATH] | integrators [--out PATH]"
            );
            ExitCode::from(2)
        }
    }
}

fn accuracy() -> Accuracy {
    let circular: Vec<BinaryRow> = SWEEP
        .iter()
        .map(|&s| experiments::circular_binary_run(s, PERIODS))
        .map(BinaryRow::from)
        .collect();
    let eccentric: Vec<BinaryRow> = SWEEP
        .iter()
        .map(|&s| {
            experiments::eccentric_binary_run(ECCENTRICITY, s, PERIODS)
                .unwrap_or_else(|e| panic!("Kepler reference failed: {e:?}"))
        })
        .map(BinaryRow::from)
        .collect();
    let snap = experiments::plummer_snapshot(
        PLUMMER_N,
        PLUMMER_SEED,
        Softening::Plummer { eps: PLUMMER_EPS },
    );
    let ring = experiments::ring_convergence(
        RING_TRACERS,
        RING_SEED,
        RING_PERIODS,
        &RING_SWEEP,
        RING_RK4_SPP,
    );
    let gates = gates(&circular);
    Accuracy {
        circular_binary: with_ratios(circular),
        eccentric_binary: EccentricSweep {
            e: ECCENTRICITY,
            rows: with_ratios(eccentric),
        },
        plummer_snapshot: snap.into(),
        ring_vs_rk4: ring.into(),
        gates,
    }
}

impl From<BinaryMetrics> for BinaryRow {
    fn from(m: BinaryMetrics) -> Self {
        BinaryRow {
            steps_per_period: m.steps_per_period,
            periods: m.periods,
            dt: m.dt,
            max_pos_err: m.max_pos_err,
            max_phase_err: m.max_phase_err,
            peak_rel_energy_err: m.peak_rel_energy_err,
            peak_rel_lz_err: m.peak_rel_lz_err,
            max_com_drift: m.max_com_drift,
            all_finite: m.all_finite,
            pos_err_ratio_vs_prev: None,
        }
    }
}

fn with_ratios(mut rows: Vec<BinaryRow>) -> Vec<BinaryRow> {
    for i in 1..rows.len() {
        rows[i].pos_err_ratio_vs_prev = Some(rows[i - 1].max_pos_err / rows[i].max_pos_err);
    }
    rows
}

fn gates(rows: &[BinaryRow]) -> Vec<Gate> {
    let mut g = Vec::new();
    let pick: Vec<&BinaryRow> = GATE_STEPS
        .iter()
        .map(|s| rows.iter().find(|r| r.steps_per_period == *s).unwrap())
        .collect();
    for r in &pick {
        g.push(Gate::new(
            format!("circular {} spp: finite", r.steps_per_period),
            r.all_finite,
            "all states finite".into(),
        ));
        g.push(Gate::new(
            format!("circular {} spp: barycentre", r.steps_per_period),
            r.max_com_drift <= GATE_COM,
            format!("{:.3e} <= {GATE_COM:e}", r.max_com_drift),
        ));
    }
    for w in pick.windows(2) {
        let ratio = w[0].max_pos_err / w[1].max_pos_err;
        g.push(Gate::new(
            format!(
                "circular {}->{} spp: error ratio",
                w[0].steps_per_period, w[1].steps_per_period
            ),
            (GATE_RATIO.0..=GATE_RATIO.1).contains(&ratio),
            format!("{ratio:.4} in [{}, {}]", GATE_RATIO.0, GATE_RATIO.1),
        ));
    }
    g
}

/// Median of `reps` timed runs of `f`, after one warm-up, in seconds.
fn time_median(reps: usize, mut f: impl FnMut()) -> (f64, Vec<f64>) {
    f();
    let mut v: Vec<f64> = (0..reps)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed().as_secs_f64()
        })
        .collect();
    let raw = v.clone();
    v.sort_by(f64::total_cmp);
    (v[v.len() / 2], raw)
}

fn throughput() -> Throughput {
    let mut direct = Vec::new();
    for &n in &[256usize, 1024, 4096] {
        let sc = scenario::plummer(n, PLUMMER_SEED, Softening::Plummer { eps: PLUMMER_EPS });
        let mut a = vec![cosmos_core::Vec3::ZERO; n];
        let reps = 5;
        let inner = (4096 * 4096 / (n * n)).max(1);
        let (med, raw) = time_median(reps, || {
            for _ in 0..inner {
                accel_pairwise(black_box(&sc.state.massive), &sc.force, &mut a);
            }
            black_box(&a);
        });
        let per_eval = med / inner as f64;
        let pairs = (n * (n - 1) / 2) as f64;
        direct.push(DirectForceTiming {
            n,
            evals_per_sample: inner,
            median_ms_per_eval: per_eval * 1e3,
            ns_per_pair: per_eval * 1e9 / pairs,
            samples_s: raw,
        });
    }

    let mut tracer_runs = Vec::new();
    for &n in &[100_000usize, 1_000_000] {
        let sc = scenario::ring_fixture(n, RING_SEED, true);
        let spp = 128u64;
        let dt = sc.period / spp as f64;
        let steps = 20u64;
        let mut acc = vec![cosmos_core::Vec3::ZERO; n];
        let (force_med, _) = time_median(3, || {
            accel_tracers(
                black_box(&sc.state.massive),
                &sc.state.tracers.pos,
                &sc.force,
                &mut acc,
            );
            black_box(&acc);
        });
        let mut s = sc.state.clone();
        let mut lf = Leapfrog::new();
        let (step_med, raw) = time_median(5, || {
            for _ in 0..steps {
                lf.step(&mut s, &sc.force, dt);
            }
            black_box(&s);
        });
        let per_step = step_med / steps as f64;
        // Moon period is 2π; the step is quoted per inner-edge period.
        let steps_per_moon_period = std::f64::consts::TAU / dt;
        tracer_runs.push(TracerTiming {
            n_tracers: n,
            n_massive: sc.state.massive.len(),
            steps_per_inner_period: spp,
            median_ms_per_step: per_step * 1e3,
            ns_per_tracer_step: per_step * 1e9 / n as f64,
            tracer_force_only_ms: force_med * 1e3,
            moon_periods_per_wall_second: 1.0 / (per_step * steps_per_moon_period),
            samples_s: raw,
        });
    }

    Throughput {
        note: "Single-threaded CPU f64 reference. Not an engine performance claim; \
               this is the baseline Phase 0B GPU kernels are compared against."
            .into(),
        direct_force: direct,
        leapfrog_tracers: tracer_runs,
    }
}

fn run(out: PathBuf) -> ExitCode {
    let meta = metadata::collect();
    if meta.build_profile != "release" {
        eprintln!(
            "warning: timings from a {} build are not meaningful",
            meta.build_profile
        );
    }
    let t0 = Instant::now();
    let accuracy = accuracy();
    let acc_s = t0.elapsed().as_secs_f64();
    let throughput = throughput();
    let baseline = Baseline {
        schema: "cosmos-bench/phase0a/v1".into(),
        metadata: meta,
        config: Config::current(),
        accuracy_wall_s: acc_s,
        accuracy,
        throughput,
    };
    let json = serde_json::to_string_pretty(&baseline).expect("serialize");
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).expect("create output dir");
    }
    std::fs::write(&out, json + "\n").expect("write baseline");
    print!("{}", report::markdown(&baseline));
    println!("\nWrote {}", out.display());
    if baseline.accuracy.gates.iter().all(|g| g.pass) {
        ExitCode::SUCCESS
    } else {
        eprintln!("one or more gates FAILED");
        ExitCode::FAILURE
    }
}

fn check(path: PathBuf) -> ExitCode {
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("cannot read {}: {e}", path.display());
            return ExitCode::from(2);
        }
    };
    let base: Baseline = serde_json::from_str(&text).expect("parse baseline");
    if base.config != Config::current() {
        eprintln!("baseline config differs from this build's config; cannot compare");
        return ExitCode::FAILURE;
    }
    let now = accuracy();
    let problems = report::compare(&base.accuracy, &now, 1e-9);
    if problems.is_empty() {
        println!(
            "OK: accuracy results match {} (hashes exact, floats within 1e-9 relative)",
            path.display()
        );
        ExitCode::SUCCESS
    } else {
        for p in &problems {
            eprintln!("MISMATCH {p}");
        }
        ExitCode::FAILURE
    }
}
