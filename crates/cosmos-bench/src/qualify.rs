//! Milestone 3 release qualification (docs/validation/
//! release-qualification-protocol.md).
//!
//! ```text
//! cosmos-bench qualify accuracy --out DIR        # EXP-044, GPU required
//! cosmos-bench qualify analyze  --dir DIR        # EXP-045 trials -> verdicts
//! ```
//!
//! `accuracy` runs the smooth-ring gate of docs/SCIENTIFIC_REQUIREMENTS.md
//! through the shipped GPU path (`RingSim`, the frozen `wh_polar` kernel at
//! the release timestep) at 10k, 100k and 1M tracers, under two batch
//! schedules, against a refined RK4 reference on a fixed 1,024-tracer
//! sample. `analyze` reads the trial files written by `cosmos-viewer
//! --qualify` and the external samples written by `scripts/qualify.ps1`
//! and applies the pre-registered criteria. Neither changes a threshold.

use crate::metadata;
use cosmos_core::Vec3;
use cosmos_core::scenario::{Scenario, ring_fixture};
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::RingSim;
use cosmos_gpu::ring_session::hill_radius;
use cosmos_reference::comparison::{
    self, Accuracy, Config, GATE_MOON_EFFECT_REL_RMS, GATE_P99_POS_REL, GATE_REF_FRACTION, Method,
    Reference, Run, Setup, moon_period,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub const SEED: u64 = 20261217;
pub const SCALES: [usize; 3] = [10_000, 100_000, 1_000_000];
pub const SAMPLE: usize = 1024;
pub const OUTPUTS: u64 = 10;
/// RK4 reference steps per release step (2048 vs 16 steps per inner orbit).
pub const REF_FACTOR: u64 = 128;
/// Schedule S2: batch lengths cycled, cut at each output.
pub const S2_CYCLE: [u64; 5] = [1, 2, 3, 5, 8];

fn usage() -> ExitCode {
    eprintln!(
        "usage: cosmos-bench qualify accuracy --out DIR\n       cosmos-bench qualify analyze --dir DIR"
    );
    ExitCode::from(2)
}

pub fn run(args: &[String]) -> ExitCode {
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .map(PathBuf::from)
    };
    match args.first().map(String::as_str) {
        Some("accuracy") => match flag("--out") {
            // --smoke SEED: exploratory check of the harness on another seed
            // at 10k only; never confirmatory.
            Some(d) => match flag("--smoke").and_then(|s| s.to_str()?.parse::<u64>().ok()) {
                Some(seed) => accuracy(&d, seed, &SCALES[..1]),
                None => accuracy(&d, SEED, &SCALES),
            },
            None => usage(),
        },
        Some("analyze") => match flag("--dir") {
            Some(d) => crate::qualify_analyze::analyze(&d),
            None => usage(),
        },
        _ => usage(),
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct AccRow {
    pub tracers: usize,
    pub schedule: String,
    pub dispatches: u64,
    pub p99_pos_rel: f64,
    pub max_pos_rel: f64,
    pub p99_pos_rel_resonance: f64,
    pub p99_vel_rel: f64,
    pub max_vel_rel: f64,
    pub max_phase_rad: f64,
    pub failed_tracers: usize,
    pub moon_effect_pos_rel_rms: f64,
    pub moon_effect_vel_rel_rms: f64,
    pub control_p99_pos_rel_vs_kepler: f64,
    pub vs_cpu_wh_p99_pos_rel: f64,
    pub vs_cpu_wh_moon_effect_rel_rms: f64,
    pub sample_non_finite: bool,
    pub population_non_finite_tracers: u64,
    pub population_newton_failures: u64,
    pub population_encounter_tracers: u64,
    pub population_min_moon_distance: f64,
    pub pass_a1_position: bool,
    pub pass_a2_moon_effect: bool,
    pub pass_a4_finite: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct ScaleOut {
    pub tracers: usize,
    pub dt: f64,
    pub steps_per_output: u64,
    pub total_steps: u64,
    pub sample_ids: usize,
    pub control_ic_max_diff: f64,
    pub reference_steps: u64,
    pub reference_refinement: f64,
    pub reference_moon_effect_rms: f64,
    pub reference_control_p99_vs_kepler: f64,
    pub pass_a3_reference: bool,
    pub rows: Vec<AccRow>,
    pub pass: bool,
}

#[derive(Serialize, Deserialize)]
pub struct AccuracyOut {
    pub schema: String,
    pub experiment: String,
    pub metadata: metadata::Metadata,
    pub adapter: String,
    pub seed: u64,
    pub moon_periods: u64,
    pub gates: (f64, f64, f64),
    pub scales: Vec<ScaleOut>,
}

/// Planet-centred tracer positions and velocities.
fn centred(sc: &Scenario) -> (Vec<Vec3>, Vec<Vec3>) {
    let p = sc.state.massive.pos[0];
    let v = sc.state.massive.vel[0];
    (
        sc.state.tracers.pos.iter().map(|x| *x - p).collect(),
        sc.state.tracers.vel.iter().map(|x| *x - v).collect(),
    )
}

fn pick(sc: &Scenario, idx: &[usize]) -> Scenario {
    let mut s = sc.clone();
    let t = &sc.state.tracers;
    s.state.tracers.id = idx.iter().map(|&i| t.id[i]).collect();
    s.state.tracers.pos = idx.iter().map(|&i| t.pos[i]).collect();
    s.state.tracers.vel = idx.iter().map(|&i| t.vel[i]).collect();
    s
}

/// A GPU run of the full population, sampled at every output.
fn gpu_run(
    ctx: &GpuContext,
    sc: &Scenario,
    dt: f64,
    massless: bool,
    m: u64,
    idx: &[usize],
    cycle: Option<&[u64]>,
) -> (Run, u64, cosmos_gpu::ring::Summary, u64) {
    let c = &ctx.client;
    let mut sim = RingSim::new(ctx, sc, dt, 3.0 * hill_radius(1e-5, 1.0)).expect("ring");
    if massless {
        sim.set_moon_gm(0.0).expect("massless moon");
    }
    let mut pos = Vec::new();
    let mut vel = Vec::new();
    let mut take = |sim: &RingSim| {
        let (p, v) = sim.read_outputs(c);
        pos.push(
            idx.iter()
                .map(|&i| Vec3::new(p[i][0] as f64, p[i][1] as f64, p[i][2] as f64))
                .collect::<Vec<_>>(),
        );
        vel.push(
            idx.iter()
                .map(|&i| Vec3::new(v[i][0] as f64, v[i][1] as f64, v[i][2] as f64))
                .collect::<Vec<_>>(),
        );
    };
    take(&sim);
    let mut dispatches = 0u64;
    let mut k = 0usize;
    for _ in 0..OUTPUTS {
        let mut left = m;
        while left > 0 {
            let n = match cycle {
                None => left,
                Some(cyc) => {
                    let n = cyc[k % cyc.len()].min(left);
                    k += 1;
                    n
                }
            };
            sim.advance(c, n);
            dispatches += 1;
            left -= n;
        }
        take(&sim);
    }
    let summary = sim.summary(c);
    let non_finite = sim
        .read_state(c)
        .iter()
        .filter(|s| s.iter().any(|x| !x.is_finite()))
        .count() as u64;
    let run = Run {
        method: Method::External("gpu-ringsim-wh-polar"),
        with_moon: !massless,
        n_steps: OUTPUTS * m,
        dt,
        pos,
        vel,
        encounters: Vec::new(),
        kepler: None,
        final_hash: 0,
    };
    (run, dispatches, summary, non_finite)
}

fn row(
    tracers: usize,
    schedule: &str,
    dispatches: u64,
    a: &Accuracy,
    b: &Accuracy,
    summary: &cosmos_gpu::ring::Summary,
    non_finite: u64,
) -> AccRow {
    AccRow {
        tracers,
        schedule: schedule.into(),
        dispatches,
        p99_pos_rel: a.p99_pos_rel,
        max_pos_rel: a.max_pos_rel,
        p99_pos_rel_resonance: a.p99_pos_rel_resonance,
        p99_vel_rel: a.p99_vel_rel,
        max_vel_rel: a.max_vel_rel,
        max_phase_rad: a.max_phase_rad,
        failed_tracers: a.failed_tracers,
        moon_effect_pos_rel_rms: a.moon_effect_pos_rel_rms,
        moon_effect_vel_rel_rms: a.moon_effect_vel_rel_rms,
        control_p99_pos_rel_vs_kepler: a.control_p99_pos_rel,
        vs_cpu_wh_p99_pos_rel: b.p99_pos_rel,
        vs_cpu_wh_moon_effect_rel_rms: b.moon_effect_pos_rel_rms,
        sample_non_finite: a.non_finite,
        population_non_finite_tracers: non_finite,
        population_newton_failures: summary.newton_failures,
        population_encounter_tracers: summary.encounter_tracers,
        population_min_moon_distance: summary.min_moon_distance,
        pass_a1_position: !a.non_finite && a.p99_pos_rel < GATE_P99_POS_REL,
        pass_a2_moon_effect: !a.non_finite && a.moon_effect_pos_rel_rms < GATE_MOON_EFFECT_REL_RMS,
        pass_a4_finite: !a.non_finite && non_finite == 0 && summary.non_finite_tracers == 0,
    }
}

fn accuracy(out: &Path, seed: u64, scales_run: &[usize]) -> ExitCode {
    let ctx = match GpuContext::new() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("no Vulkan GPU: {e}");
            return ExitCode::FAILURE;
        }
    };
    if out.exists() {
        eprintln!("{} exists; use a fresh output directory", out.display());
        return ExitCode::from(2);
    }
    std::fs::create_dir_all(out).expect("output directory");
    let mut scales = Vec::new();
    for &n in scales_run {
        eprintln!("N = {n}: fixtures…");
        let moon = ring_fixture(n, seed, true);
        let control = ring_fixture(n, seed, false);
        let (mp, mv) = centred(&moon);
        let (cp, cv) = centred(&control);
        let ic_diff = mp
            .iter()
            .zip(&cp)
            .map(|(a, b)| (*a - *b).norm())
            .chain(mv.iter().zip(&cv).map(|(a, b)| (*a - *b).norm()))
            .fold(0.0, f64::max);
        let dt = moon.period / 16.0;
        let m = (moon_period() / dt).round() as u64;
        let k_steps = OUTPUTS * m;
        let total = k_steps as f64 * dt;
        let idx: Vec<usize> = (0..SAMPLE).map(|k| k * n / SAMPLE).collect();
        let mut setup = Setup::from_scenarios(
            Config {
                n_tracers: SAMPLE,
                seed,
                moon_periods: OUTPUTS,
                steps_per_inner_orbit: vec![16],
                reference_steps_per_inner_orbit: 2048,
            },
            pick(&moon, &idx),
            pick(&control, &idx),
        );
        setup.total_time = total;
        setup.output_times = (0..=OUTPUTS).map(|k| (k * m) as f64 * dt).collect();
        let enc = Some(setup.encounter_radius);
        eprintln!(
            "N = {n}: RK4 reference ({} steps) and refinement…",
            k_steps * REF_FACTOR
        );
        let r_moon = comparison::run(
            Method::Rk4,
            &setup.moon,
            k_steps * REF_FACTOR,
            OUTPUTS,
            total,
            enc,
        );
        let r_fine = comparison::run(
            Method::Rk4,
            &setup.moon,
            2 * k_steps * REF_FACTOR,
            OUTPUTS,
            total,
            None,
        );
        let r_ctrl = comparison::run(
            Method::Rk4,
            &setup.control,
            k_steps * REF_FACTOR,
            OUTPUTS,
            total,
            None,
        );
        let mut refine = 0.0f64;
        for (a, b) in r_moon.pos.iter().zip(&r_fine.pos) {
            for i in 0..SAMPLE {
                refine = refine.max((a[i] - b[i]).norm() / setup.r0[i]);
            }
        }
        let last = r_moon.pos.len() - 1;
        let signal = ((0..SAMPLE)
            .map(|i| (r_moon.pos[last][i] - r_ctrl.pos[last][i]).norm2())
            .sum::<f64>()
            / SAMPLE as f64)
            .sqrt();
        let ctrl_kepler = setup.control_vs_kepler(&r_ctrl).0;
        let reference = Reference {
            moon: r_moon,
            control: r_ctrl,
            self_rel_diff: refine,
            moon_effect_rms_final: signal,
            control_p99_vs_kepler: ctrl_kepler,
        };
        eprintln!("N = {n}: CPU f64 WH at the release step…");
        let cpu = Reference::from_runs(
            comparison::run(
                Method::WisdomHolman,
                &setup.moon,
                k_steps,
                OUTPUTS,
                total,
                None,
            ),
            comparison::run(
                Method::WisdomHolman,
                &setup.control,
                k_steps,
                OUTPUTS,
                total,
                None,
            ),
        );
        let mut rows = Vec::new();
        for (name, cycle) in [
            ("S1 one batch per output", None),
            ("S2 batches 1,2,3,5,8", Some(&S2_CYCLE[..])),
        ] {
            eprintln!("N = {n}: GPU {name}…");
            let (gm, disp, sum, nf) = gpu_run(&ctx, &moon, dt, false, m, &idx, cycle);
            let (gc, _, _, nfc) = gpu_run(&ctx, &moon, dt, true, m, &idx, cycle);
            let a = setup.accuracy(&reference, &gm, &gc);
            let b = setup.accuracy(&cpu, &gm, &gc);
            let r = row(n, name, disp, &a, &b, &sum, nf + nfc);
            eprintln!(
                "  p99 {:.3e} (gate {GATE_P99_POS_REL:e}), moon effect {:.3e} (gate {GATE_MOON_EFFECT_REL_RMS:e}), non-finite {}",
                r.p99_pos_rel, r.moon_effect_pos_rel_rms, r.population_non_finite_tracers
            );
            rows.push(r);
        }
        let a3 = refine < GATE_REF_FRACTION * GATE_P99_POS_REL;
        let pass = a3
            && rows
                .iter()
                .all(|r| r.pass_a1_position && r.pass_a2_moon_effect && r.pass_a4_finite);
        eprintln!(
            "N = {n}: reference refinement {refine:.3e} → {}",
            if pass { "PASS" } else { "FAIL" }
        );
        scales.push(ScaleOut {
            tracers: n,
            dt,
            steps_per_output: m,
            total_steps: k_steps,
            sample_ids: SAMPLE,
            control_ic_max_diff: ic_diff,
            reference_steps: k_steps * REF_FACTOR,
            reference_refinement: refine,
            reference_moon_effect_rms: signal,
            reference_control_p99_vs_kepler: ctrl_kepler,
            pass_a3_reference: a3,
            rows,
            pass,
        });
    }
    let o = AccuracyOut {
        schema: "cosmos-bench/qualify-accuracy/v1".into(),
        experiment: if seed == SEED {
            "EXP-044".into()
        } else {
            "EXP-044 harness smoke (exploratory)".into()
        },
        metadata: metadata::collect(),
        adapter: ctx.adapter_summary(),
        seed,
        moon_periods: OUTPUTS,
        gates: (
            GATE_P99_POS_REL,
            GATE_MOON_EFFECT_REL_RMS,
            GATE_REF_FRACTION,
        ),
        scales,
    };
    let path = out.join("accuracy.json");
    std::fs::write(&path, serde_json::to_string_pretty(&o).expect("json")).expect("write");
    println!("wrote {}", path.display());
    if o.scales.iter().all(|s| s.pass) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
