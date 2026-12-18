//! Phase 1 GPU tracer baseline: Wisdom–Holman in f32 on the GPU, Cartesian
//! and polar-residual, against RK4 and CPU f64 WH separately.
//!
//! ```text
//! cargo run --release -p cosmos-bench -- gpu-wh [--out baselines/phase1-gpu-wh.json]
//! ```

use crate::metadata::{self, Metadata};
use cosmos_gpu::GpuContext;
use cosmos_gpu::wh::{self as gwh, Variant};
use cosmos_reference::comparison::{
    Accuracy, Config, GATE_MOON_EFFECT_REL_RMS, GATE_P99_POS_REL, GATE_REF_FRACTION, Method,
    Reference, Setup,
};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

const SEEDS: [u64; 2] = [20261217, 83001737];
const VALIDATION_N: usize = 1024;
const VALIDATION_SPP: [u64; 4] = [8, 16, 32, 64];
const OPERATING_SPP: u64 = 16;
const SCALE_N: [usize; 3] = [10_000, 100_000, 1_000_000];
const SAMPLE: usize = 1024;
const MOON_PERIODS: u64 = 10;
const REFERENCE_SPP: u64 = 2048;
const VARIANTS: [Variant; 2] = [Variant::Cartesian, Variant::Polar];

#[derive(Serialize, Deserialize)]
pub struct GpuWhBaseline {
    pub schema: String,
    pub metadata: Metadata,
    pub adapter: String,
    pub gates: Gates,
    pub validation: Vec<ValidationRow>,
    pub scaling: Vec<ScaleRow>,
    pub notes: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Gates {
    pub p99_pos_rel: f64,
    pub moon_effect_rel_rms: f64,
    pub reference_fraction: f64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Acc {
    pub p99_pos_rel: f64,
    pub max_pos_rel: f64,
    pub p99_vel_rel: f64,
    pub max_vel_rel: f64,
    pub moon_effect_pos_rel_rms: f64,
    pub moon_effect_vel_rel_rms: f64,
    pub failed_tracers: usize,
    pub non_finite: bool,
}

impl From<&Accuracy> for Acc {
    fn from(a: &Accuracy) -> Self {
        Acc {
            p99_pos_rel: a.p99_pos_rel,
            max_pos_rel: a.max_pos_rel,
            p99_vel_rel: a.p99_vel_rel,
            max_vel_rel: a.max_vel_rel,
            moon_effect_pos_rel_rms: a.moon_effect_pos_rel_rms,
            moon_effect_vel_rel_rms: a.moon_effect_vel_rel_rms,
            failed_tracers: a.failed_tracers,
            non_finite: a.non_finite,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Diag {
    pub newton_mean: f64,
    pub newton_max: u32,
    pub newton_failures: u64,
    pub failed_tracers: u64,
    pub non_finite_tracers: u64,
    pub encounter_tracers: u64,
    pub encounter_steps: u64,
    pub min_moon_distance: f64,
}

impl From<&gwh::Diagnostics> for Diag {
    fn from(d: &gwh::Diagnostics) -> Self {
        Diag {
            newton_mean: d.newton_iterations as f64 / d.drifts.max(1) as f64,
            newton_max: d.newton_max,
            newton_failures: d.failures,
            failed_tracers: d.failed_tracers,
            non_finite_tracers: d.non_finite_tracers,
            encounter_tracers: d.encounter_tracers,
            encounter_steps: d.encounter_steps,
            min_moon_distance: d.min_moon_distance,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct ValidationRow {
    pub seed: u64,
    pub method: String,
    pub steps_per_inner_orbit: u64,
    pub n_steps: u64,
    pub vs_rk4: Acc,
    /// Representation error: same algorithm, f32 GPU vs f64 CPU.
    pub vs_cpu_wh: Option<Acc>,
    /// No-moon control against exact Kepler orbits (p99, max) / r₀.
    pub control_p99_pos_rel: f64,
    pub control_max_pos_rel: f64,
    pub pass_position: bool,
    pub pass_moon_effect: bool,
    pub diag: Option<Diag>,
    pub cpu_encounters: Option<usize>,
    pub replay_identical: Option<bool>,
    pub reference_refinement: f64,
}

#[derive(Serialize, Deserialize)]
pub struct ScaleRow {
    pub method: String,
    pub n_tracers: usize,
    pub steps_per_inner_orbit: u64,
    pub n_steps: u64,
    pub sample: usize,
    pub sample_vs_rk4: Acc,
    pub sample_vs_cpu_wh: Acc,
    pub sample_control_p99_pos_rel: f64,
    pub pass_position: bool,
    pub pass_moon_effect: bool,
    pub diag: Diag,
    pub upload_bytes: u64,
    pub upload_ms: f64,
    pub readback_bytes_timed_run: u64,
    pub device_ms: f64,
    pub launch_wall_ms: f64,
    pub device_ns_per_tracer_step: f64,
    pub moon_periods_per_wall_s: f64,
    pub cpu_f64_wh_ms_estimated: f64,
    pub replay_identical: bool,
}

fn gpu_run(
    ctx: &GpuContext,
    v: Variant,
    s: &Setup,
    spp: u64,
    moon: bool,
    observe: bool,
    keep: Option<&[usize]>,
) -> gwh::GpuWhResult {
    let sc = if moon { &s.moon } else { &s.control };
    gwh::run(
        ctx,
        v,
        sc,
        s.steps(spp),
        s.cfg.moon_periods,
        s.total_time,
        moon.then_some(s.encounter_radius),
        observe,
        keep,
    )
    .unwrap_or_else(|e| panic!("{} failed: {e:?}", v.label()))
}

fn passes(a: &Accuracy) -> (bool, bool) {
    (
        !a.non_finite && a.p99_pos_rel < GATE_P99_POS_REL,
        !a.non_finite && a.moon_effect_pos_rel_rms < GATE_MOON_EFFECT_REL_RMS,
    )
}

fn validation(ctx: &GpuContext, rows: &mut Vec<ValidationRow>, passing: &mut Vec<Variant>) {
    for &seed in &SEEDS {
        let s = Setup::new(Config {
            n_tracers: VALIDATION_N,
            seed,
            moon_periods: MOON_PERIODS,
            steps_per_inner_orbit: VALIDATION_SPP.to_vec(),
            reference_steps_per_inner_orbit: REFERENCE_SPP,
        });
        eprintln!("seed {seed}: RK4 reference…");
        let reference = s.reference();
        for &spp in &VALIDATION_SPP {
            let cpu_m = s.run(Method::WisdomHolman, spp, true, true);
            let cpu_c = s.run(Method::WisdomHolman, spp, false, false);
            let a = s.accuracy(&reference, &cpu_m, &cpu_c);
            let (pp, pm) = passes(&a);
            rows.push(ValidationRow {
                seed,
                method: "cpu-wh-f64".into(),
                steps_per_inner_orbit: spp,
                n_steps: cpu_m.n_steps,
                vs_rk4: (&a).into(),
                vs_cpu_wh: None,
                control_p99_pos_rel: a.control_p99_pos_rel,
                control_max_pos_rel: a.control_max_pos_rel,
                pass_position: pp,
                pass_moon_effect: pm,
                diag: None,
                cpu_encounters: Some(cpu_m.encounters.len()),
                replay_identical: None,
                reference_refinement: reference.self_rel_diff,
            });
            let cpu_ref = Reference::from_runs(cpu_m, cpu_c);
            for &v in &VARIANTS {
                eprintln!("seed {seed} {} {spp}…", v.label());
                let gm = gpu_run(ctx, v, &s, spp, true, true, None);
                let gc = gpu_run(ctx, v, &s, spp, false, true, None);
                let replay = gpu_run(ctx, v, &s, spp, true, false, None);
                let a = s.accuracy(&reference, &gm.run, &gc.run);
                let b = s.accuracy(&cpu_ref, &gm.run, &gc.run);
                let (pp, pm) = passes(&a);
                if seed == SEEDS[0] && spp == OPERATING_SPP && pp && pm && !passing.contains(&v) {
                    passing.push(v);
                }
                rows.push(ValidationRow {
                    seed,
                    method: v.label().into(),
                    steps_per_inner_orbit: spp,
                    n_steps: gm.run.n_steps,
                    vs_rk4: (&a).into(),
                    vs_cpu_wh: Some((&b).into()),
                    control_p99_pos_rel: a.control_p99_pos_rel,
                    control_max_pos_rel: a.control_max_pos_rel,
                    pass_position: pp,
                    pass_moon_effect: pm,
                    diag: Some((&gm.diag).into()),
                    cpu_encounters: None,
                    replay_identical: Some(replay.run.final_hash == gm.run.final_hash),
                    reference_refinement: reference.self_rel_diff,
                });
            }
        }
    }
}

fn scaling(ctx: &GpuContext, variants: &[Variant], cpu_ns_per_tracer_step: f64) -> Vec<ScaleRow> {
    let mut out = Vec::new();
    for &n in &SCALE_N {
        eprintln!("N = {n}: fixture, RK4 and CPU WH on a {SAMPLE}-tracer sample…");
        let full = Setup::new(Config {
            n_tracers: n,
            seed: SEEDS[0],
            moon_periods: MOON_PERIODS,
            steps_per_inner_orbit: vec![OPERATING_SPP],
            reference_steps_per_inner_orbit: REFERENCE_SPP,
        });
        let idx: Vec<usize> = (0..SAMPLE).map(|k| k * n / SAMPLE).collect();
        let sub = full.subset(&idx);
        let reference = sub.reference();
        let cpu_ref = Reference::from_runs(
            sub.run(Method::WisdomHolman, OPERATING_SPP, true, true),
            sub.run(Method::WisdomHolman, OPERATING_SPP, false, false),
        );
        for &v in variants {
            eprintln!("N = {n}: {}…", v.label());
            let gm = gpu_run(ctx, v, &full, OPERATING_SPP, true, true, Some(&idx));
            let gc = gpu_run(ctx, v, &full, OPERATING_SPP, false, true, Some(&idx));
            let a = sub.accuracy(&reference, &gm.run, &gc.run);
            let b = sub.accuracy(&cpu_ref, &gm.run, &gc.run);
            let timed = gpu_run(ctx, v, &full, OPERATING_SPP, true, false, Some(&idx));
            let t = &timed.timing;
            let steps = timed.run.n_steps;
            let (pp, pm) = passes(&a);
            out.push(ScaleRow {
                method: v.label().into(),
                n_tracers: n,
                steps_per_inner_orbit: OPERATING_SPP,
                n_steps: steps,
                sample: SAMPLE,
                sample_vs_rk4: (&a).into(),
                sample_vs_cpu_wh: (&b).into(),
                sample_control_p99_pos_rel: a.control_p99_pos_rel,
                pass_position: pp,
                pass_moon_effect: pm,
                diag: (&gm.diag).into(),
                upload_bytes: t.upload_bytes,
                upload_ms: t.upload_ms,
                readback_bytes_timed_run: t.readback_bytes,
                device_ms: t.device_ms,
                launch_wall_ms: t.launch_wall_ms,
                device_ns_per_tracer_step: t.device_ms * 1e6 / (n as f64 * steps as f64),
                moon_periods_per_wall_s: MOON_PERIODS as f64 / (t.launch_wall_ms * 1e-3),
                cpu_f64_wh_ms_estimated: cpu_ns_per_tracer_step * n as f64 * steps as f64 * 1e-6,
                replay_identical: timed.run.final_hash == gm.run.final_hash,
            });
        }
    }
    out
}

/// CPU f64 WH cost per tracer-step at the operating point (min of 3).
fn cpu_wh_cost() -> f64 {
    let s = Setup::new(Config {
        n_tracers: VALIDATION_N,
        seed: SEEDS[0],
        moon_periods: MOON_PERIODS,
        steps_per_inner_orbit: vec![OPERATING_SPP],
        reference_steps_per_inner_orbit: REFERENCE_SPP,
    });
    (0..3)
        .map(|_| {
            let t = Instant::now();
            let r = s.run(Method::WisdomHolman, OPERATING_SPP, true, false);
            t.elapsed().as_secs_f64() * 1e9 / (r.n_steps as f64 * VALIDATION_N as f64)
        })
        .fold(f64::INFINITY, f64::min)
}

pub fn run(out: PathBuf) -> ExitCode {
    let meta = metadata::collect();
    let ctx = match GpuContext::new() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("no GPU: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut validation_rows = Vec::new();
    let mut passing = Vec::new();
    validation(&ctx, &mut validation_rows, &mut passing);
    let cpu_ns = cpu_wh_cost();
    let scale = scaling(&ctx, &passing, cpu_ns);
    let b = GpuWhBaseline {
        schema: "cosmos-bench/phase1-gpu-wh/v1".into(),
        metadata: meta,
        adapter: ctx.adapter_summary(),
        gates: Gates {
            p99_pos_rel: GATE_P99_POS_REL,
            moon_effect_rel_rms: GATE_MOON_EFFECT_REL_RMS,
            reference_fraction: GATE_REF_FRACTION,
        },
        validation: validation_rows,
        scaling: scale,
        notes: vec![
            format!("Validation: {VALIDATION_N} original fixture tracers, seeds {SEEDS:?}, {MOON_PERIODS} moon periods, outputs every moon period. RK4 reference at {REFERENCE_SPP} steps per inner orbit, refined against 2x."),
            "vs_rk4 is the physics gate. vs_cpu_wh compares the same algorithm in f32 GPU against f64 CPU (representation error only).".into(),
            format!("Scaling uses the variants that pass both gates at {OPERATING_SPP} steps per inner orbit on the first seed. Accuracy at scale is measured on {SAMPLE} evenly spaced tracers; diagnostics (failures, non-finite, encounters) cover every tracer."),
            "Timed runs: one dispatch per output interval (10), no intermediate read-back, final state read once for the replay hash. Device time from timestamp queries; launch wall time includes submission, sync and the final read.".into(),
            format!("CPU f64 WH estimate: {cpu_ns:.1} ns per tracer-step single-thread, measured at {VALIDATION_N} tracers."),
            "Moon positions are exact two-body f64 values rounded to f32 per kick epoch and uploaded once per run.".into(),
        ],
    };
    let json = serde_json::to_string_pretty(&b).expect("serialize");
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).expect("mkdir");
    }
    std::fs::write(&out, json + "\n").expect("write");
    print!("{}", markdown(&b));
    println!("\nWrote {}", out.display());
    ExitCode::SUCCESS
}

fn mark(p: bool) -> &'static str {
    if p { " ✓" } else { " ✗" }
}

pub fn markdown(b: &GpuWhBaseline) -> String {
    let mut o = String::new();
    let m = &b.metadata;
    let _ = writeln!(o, "# Phase 1 GPU Wisdom–Holman tracers\n");
    let _ = writeln!(
        o,
        "commit `{}`{} · {} · {} · {}\n\nGates: position p99 < {} r₀; moon effect RMS < {}. ✓/✗ mark the gates against RK4.\n",
        m.git_commit,
        if m.git_dirty { " (dirty)" } else { "" },
        m.rustc,
        m.build_profile,
        b.adapter,
        b.gates.p99_pos_rel,
        b.gates.moon_effect_rel_rms
    );
    let _ = writeln!(
        o,
        "## Validation, {VALIDATION_N} tracers\n\n| Seed | Method | Steps/inner orbit | p99 pos vs RK4 | p99 vel vs RK4 | Moon effect vs RK4 | p99 pos vs CPU WH | Moon effect vs CPU WH | No-moon p99 vs Kepler | Newton mean/max/fail | Non-finite | Encounter tracers | Replay |\n\
         |---:|---|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---|"
    );
    for r in &b.validation {
        let (cpu_p, cpu_m) = r
            .vs_cpu_wh
            .as_ref()
            .map(|a| {
                (
                    format!("{:.2e}", a.p99_pos_rel),
                    format!("{:.2e}", a.moon_effect_pos_rel_rms),
                )
            })
            .unwrap_or(("–".into(), "–".into()));
        let (nw, nf, enc) = match &r.diag {
            Some(d) => (
                format!(
                    "{:.2}/{}/{}",
                    d.newton_mean, d.newton_max, d.newton_failures
                ),
                d.non_finite_tracers.to_string(),
                d.encounter_tracers.to_string(),
            ),
            None => (
                "–".into(),
                "–".into(),
                r.cpu_encounters.map(|x| x.to_string()).unwrap_or_default(),
            ),
        };
        let _ = writeln!(
            o,
            "| {} | {} | {} | {:.2e}{} | {:.2e} | {:.2e}{} | {} | {} | {:.2e} | {} | {} | {} | {} |",
            r.seed,
            r.method,
            r.steps_per_inner_orbit,
            r.vs_rk4.p99_pos_rel,
            mark(r.pass_position),
            r.vs_rk4.p99_vel_rel,
            r.vs_rk4.moon_effect_pos_rel_rms,
            mark(r.pass_moon_effect),
            cpu_p,
            cpu_m,
            r.control_p99_pos_rel,
            nw,
            nf,
            enc,
            match r.replay_identical {
                Some(true) => "identical",
                Some(false) => "DIFFERS",
                None => "–",
            }
        );
    }
    let _ = writeln!(
        o,
        "\n## Scaling at {OPERATING_SPP} steps per inner orbit (accuracy on {SAMPLE} evenly spaced tracers)\n\n\
         | Method | Tracers | p99 pos vs RK4 | Moon effect vs RK4 | p99 pos vs CPU WH | Newton fail | Non-finite | Device ms | Launch wall ms | Upload MB / ms | Device ns / tracer-step | Moon periods / wall s | CPU f64 WH 1-thread (est.) | Replay |\n\
         |---|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---|"
    );
    for r in &b.scaling {
        let _ = writeln!(
            o,
            "| {} | {} | {:.2e}{} | {:.2e}{} | {:.2e} | {} | {} | {:.2} | {:.2} | {:.1} / {:.0} | {:.3} | {:.1} | {:.0} ms | {} |",
            r.method,
            r.n_tracers,
            r.sample_vs_rk4.p99_pos_rel,
            mark(r.pass_position),
            r.sample_vs_rk4.moon_effect_pos_rel_rms,
            mark(r.pass_moon_effect),
            r.sample_vs_cpu_wh.p99_pos_rel,
            r.diag.newton_failures,
            r.diag.non_finite_tracers,
            r.device_ms,
            r.launch_wall_ms,
            r.upload_bytes as f64 / 1e6,
            r.upload_ms,
            r.device_ns_per_tracer_step,
            r.moon_periods_per_wall_s,
            r.cpu_f64_wh_ms_estimated,
            if r.replay_identical {
                "identical"
            } else {
                "DIFFERS"
            }
        );
    }
    for n in &b.notes {
        let _ = writeln!(o, "\n- {n}");
    }
    o
}
