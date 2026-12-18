//! Phase 1 integrator comparison: leapfrog vs Wisdom–Holman over ten moon
//! periods on the ring fixture, against an RK4 reference.
//!
//! ```text
//! cargo run --release -p cosmos-bench -- integrators [--out baselines/phase1-integrators.json]
//! ```

use crate::metadata::{self, Metadata};
use cosmos_reference::comparison::{
    self, Config, ENCOUNTER_HILL_RADII, GATE_MOON_EFFECT_REL_RMS, GATE_P99_POS_REL,
    GATE_REF_FRACTION, Method, RESONANCE_BAND, Setup,
};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

const N_TRACERS: usize = 1024;
const SEED: u64 = 20261217;
const MOON_PERIODS: u64 = 10;
const SWEEP: [u64; 10] = [8, 16, 32, 64, 128, 256, 512, 1024, 2048, 4096];
const REFERENCE_SPP: u64 = 2048;
const TIMING_REPEATS: usize = 3;

#[derive(Serialize, Deserialize)]
pub struct IntegratorBaseline {
    pub schema: String,
    pub metadata: Metadata,
    pub setup: SetupInfo,
    pub reference: ReferenceInfo,
    pub rows: Vec<Row>,
    pub matched: Vec<Matched>,
    pub notes: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub struct SetupInfo {
    pub n_tracers: usize,
    pub seed: u64,
    pub moon_periods: u64,
    pub moon_period: f64,
    pub inner_orbit_period: f64,
    pub output_times: Vec<f64>,
    pub resonance_band: (f64, f64),
    pub tracers_in_resonance_band: usize,
    pub encounter_radius: f64,
    pub encounter_hill_radii: f64,
    pub gate_p99_pos_rel: f64,
    pub gate_reference_fraction: f64,
    pub gate_moon_effect_rel_rms: f64,
}

#[derive(Serialize, Deserialize)]
pub struct ReferenceInfo {
    pub method: String,
    pub steps_per_inner_orbit: u64,
    pub n_steps: u64,
    pub refinement_max_rel_diff: f64,
    pub refinement_ok: bool,
    pub moon_effect_rms_final: f64,
    pub control_p99_vs_exact_kepler: f64,
    pub encounters: usize,
}

#[derive(Serialize, Deserialize)]
pub struct Row {
    pub method: String,
    pub steps_per_inner_orbit_nominal: u64,
    pub steps_per_inner_orbit_actual: f64,
    pub n_steps: u64,
    pub dt: f64,
    pub p99_pos_rel: f64,
    pub max_pos_rel: f64,
    pub p99_pos_rel_resonance: f64,
    pub p99_vel_rel: f64,
    pub max_vel_rel: f64,
    pub max_phase_rad: f64,
    pub failed_tracers: usize,
    pub failed_ids_head: Vec<u32>,
    pub moon_effect_pos_rel_rms: f64,
    pub moon_effect_vel_rel_rms: f64,
    pub control_p99_pos_rel: f64,
    pub control_max_pos_rel: f64,
    pub non_finite: bool,
    pub encounters: usize,
    pub encounter_head: Vec<(u32, u64, f64)>,
    pub kepler_mean_iterations: Option<f64>,
    pub kepler_max_iterations: Option<u32>,
    pub kepler_failures: Option<u64>,
    pub pass_position_gate: bool,
    pub pass_moon_effect_gate: bool,
    pub wall_s_samples: Vec<f64>,
    pub wall_s: f64,
    pub ns_per_tracer_step: f64,
    pub ns_per_tracer_moon_period: f64,
    pub replay_identical: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Matched {
    pub criterion: String,
    pub method: String,
    pub cheapest_passing_steps_per_inner_orbit: Option<u64>,
    pub ns_per_tracer_moon_period: Option<f64>,
    /// Single-thread CPU f64 extrapolation for a million tracers.
    pub wall_s_per_moon_period_1m_tracers: Option<f64>,
}

fn row(setup: &Setup, reference: &comparison::Reference, method: Method, spp: u64) -> Row {
    let moon = setup.run(method, spp, true, true);
    let control = setup.run(method, spp, false, false);
    let acc = setup.accuracy(reference, &moon, &control);
    let mut samples = Vec::new();
    let mut identical = true;
    for _ in 0..TIMING_REPEATS {
        let (s, h) = setup.timed_replay(method, spp);
        samples.push(s);
        identical &= h == moon.final_hash;
    }
    let wall = samples.iter().copied().fold(f64::INFINITY, f64::min);
    let n = setup.r0.len() as f64;
    let per_step = wall * 1e9 / (moon.n_steps as f64 * n);
    let per_period = wall * 1e9 / (n * MOON_PERIODS as f64);
    Row {
        method: method.label().into(),
        steps_per_inner_orbit_nominal: spp,
        steps_per_inner_orbit_actual: moon.n_steps as f64 * setup.inner_period / setup.total_time,
        n_steps: moon.n_steps,
        dt: moon.dt,
        p99_pos_rel: acc.p99_pos_rel,
        max_pos_rel: acc.max_pos_rel,
        p99_pos_rel_resonance: acc.p99_pos_rel_resonance,
        p99_vel_rel: acc.p99_vel_rel,
        max_vel_rel: acc.max_vel_rel,
        max_phase_rad: acc.max_phase_rad,
        failed_tracers: acc.failed_tracers,
        failed_ids_head: acc.failed_ids.clone(),
        moon_effect_pos_rel_rms: acc.moon_effect_pos_rel_rms,
        moon_effect_vel_rel_rms: acc.moon_effect_vel_rel_rms,
        control_p99_pos_rel: acc.control_p99_pos_rel,
        control_max_pos_rel: acc.control_max_pos_rel,
        non_finite: acc.non_finite,
        encounters: moon.encounters.len(),
        encounter_head: moon
            .encounters
            .iter()
            .take(8)
            .map(|e| (e.tracer_id, e.step, e.min_distance))
            .collect(),
        kepler_mean_iterations: moon.kepler.map(|k| k.mean_iterations),
        kepler_max_iterations: moon.kepler.map(|k| k.max_iterations),
        kepler_failures: moon.kepler.map(|k| k.failures),
        pass_position_gate: !acc.non_finite && acc.p99_pos_rel < GATE_P99_POS_REL,
        pass_moon_effect_gate: !acc.non_finite
            && acc.moon_effect_pos_rel_rms < GATE_MOON_EFFECT_REL_RMS,
        wall_s_samples: samples,
        wall_s: wall,
        ns_per_tracer_step: per_step,
        ns_per_tracer_moon_period: per_period,
        replay_identical: identical,
    }
}

fn matched(rows: &[Row], method: Method, criterion: &str, pass: impl Fn(&Row) -> bool) -> Matched {
    let best = rows
        .iter()
        .filter(|r| r.method == method.label() && pass(r))
        .min_by(|a, b| {
            a.ns_per_tracer_moon_period
                .total_cmp(&b.ns_per_tracer_moon_period)
        });
    Matched {
        criterion: criterion.into(),
        method: method.label().into(),
        cheapest_passing_steps_per_inner_orbit: best.map(|r| r.steps_per_inner_orbit_nominal),
        ns_per_tracer_moon_period: best.map(|r| r.ns_per_tracer_moon_period),
        wall_s_per_moon_period_1m_tracers: best.map(|r| r.ns_per_tracer_moon_period * 1e-9 * 1e6),
    }
}

pub fn run(out: PathBuf) -> ExitCode {
    let meta = metadata::collect();
    let setup = Setup::new(Config {
        n_tracers: N_TRACERS,
        seed: SEED,
        moon_periods: MOON_PERIODS,
        steps_per_inner_orbit: SWEEP.to_vec(),
        reference_steps_per_inner_orbit: REFERENCE_SPP,
    });
    eprintln!(
        "reference (RK4 at {REFERENCE_SPP} and {} steps/inner orbit)…",
        2 * REFERENCE_SPP
    );
    let reference = setup.reference();
    let ref_ok = reference.self_rel_diff < GATE_REF_FRACTION * GATE_P99_POS_REL;

    let mut rows = Vec::new();
    for method in [Method::Leapfrog, Method::WisdomHolman] {
        for &spp in &SWEEP {
            eprintln!("{} {spp}…", method.label());
            rows.push(row(&setup, &reference, method, spp));
        }
    }
    let mut m = Vec::new();
    for method in [Method::Leapfrog, Method::WisdomHolman] {
        m.push(matched(&rows, method, "position p99 < 1e-3 r0", |r| {
            r.pass_position_gate
        }));
        m.push(matched(
            &rows,
            method,
            "position gate and moon effect < 1%",
            |r| r.pass_position_gate && r.pass_moon_effect_gate,
        ));
    }
    let band = setup
        .r0
        .iter()
        .filter(|r| (RESONANCE_BAND.0..=RESONANCE_BAND.1).contains(*r))
        .count();
    let b = IntegratorBaseline {
        schema: "cosmos-bench/phase1-integrators/v1".into(),
        metadata: meta,
        setup: SetupInfo {
            n_tracers: N_TRACERS,
            seed: SEED,
            moon_periods: MOON_PERIODS,
            moon_period: comparison::moon_period(),
            inner_orbit_period: setup.inner_period,
            output_times: setup.output_times.clone(),
            resonance_band: RESONANCE_BAND,
            tracers_in_resonance_band: band,
            encounter_radius: setup.encounter_radius,
            encounter_hill_radii: ENCOUNTER_HILL_RADII,
            gate_p99_pos_rel: GATE_P99_POS_REL,
            gate_reference_fraction: GATE_REF_FRACTION,
            gate_moon_effect_rel_rms: GATE_MOON_EFFECT_REL_RMS,
        },
        reference: ReferenceInfo {
            method: "rk4 (barycentric, full force, independent gather order)".into(),
            steps_per_inner_orbit: REFERENCE_SPP,
            n_steps: reference.moon.n_steps,
            refinement_max_rel_diff: reference.self_rel_diff,
            refinement_ok: ref_ok,
            moon_effect_rms_final: reference.moon_effect_rms_final,
            control_p99_vs_exact_kepler: reference.control_p99_vs_kepler,
            encounters: reference.moon.encounters.len(),
        },
        rows,
        matched: m,
        notes: vec![
            "Identical seeded initial conditions and output times (every moon period) for every run; errors are planet-centred.".into(),
            "Leapfrog integrates planet, moon and tracers barycentrically. Wisdom-Holman drifts tracers on exact Kepler orbits about the planet and kicks them with the moon's direct and indirect terms; the planet-moon pair follows its exact two-body orbit.".into(),
            "Moon effect = (moon run − no-moon run), compared with the same difference in the reference; this isolates how well the moon-driven disturbance is captured.".into(),
            "Timings: single-threaded CPU f64, minimum of repeated unobserved replays (outputs recorded, no encounter checks); replays must reproduce the observed run's final state bit for bit.".into(),
        ],
    };
    let json = serde_json::to_string_pretty(&b).expect("serialize");
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).expect("mkdir");
    }
    std::fs::write(&out, json + "\n").expect("write");
    print!("{}", markdown(&b));
    println!("\nWrote {}", out.display());
    if ref_ok {
        ExitCode::SUCCESS
    } else {
        eprintln!("reference refinement exceeds its gate; results are not trustworthy");
        ExitCode::FAILURE
    }
}

fn opt<T: std::fmt::Display>(x: Option<T>) -> String {
    x.map(|v| v.to_string()).unwrap_or_else(|| "–".into())
}

pub fn markdown(b: &IntegratorBaseline) -> String {
    let mut o = String::new();
    let m = &b.metadata;
    let s = &b.setup;
    let r = &b.reference;
    let _ = writeln!(
        o,
        "# Phase 1 integrator comparison: leapfrog vs Wisdom–Holman\n"
    );
    let _ = writeln!(
        o,
        "commit `{}`{} · {} · {} · CPU {}\n",
        m.git_commit,
        if m.git_dirty { " (dirty)" } else { "" },
        m.rustc,
        m.build_profile,
        m.cpu
    );
    let _ = writeln!(
        o,
        "{} tracers (seed {}), {} moon periods (T_moon = {:.6}, inner orbit {:.6}), outputs every moon period. \
         {} tracers in the 2:1 resonance band {:?}. Encounter flag radius {:.4} ({} Hill radii).\n\n\
         Gates fixed before the sweep: position p99 < {} r₀; reference refinement < {} of that; moon effect RMS < {}.\n\n\
         Reference: RK4 at {} steps/inner orbit ({} steps). Refinement change vs ×2: {:.2e} r₀ ({}). \
         RK4 no-moon vs exact Kepler: p99 {:.2e} r₀. Reference RMS moon displacement after {} periods: {:.3e}. Reference encounters: {}.\n",
        s.n_tracers,
        s.seed,
        s.moon_periods,
        s.moon_period,
        s.inner_orbit_period,
        s.tracers_in_resonance_band,
        s.resonance_band,
        s.encounter_radius,
        s.encounter_hill_radii,
        s.gate_p99_pos_rel,
        s.gate_reference_fraction,
        s.gate_moon_effect_rel_rms,
        r.steps_per_inner_orbit,
        r.n_steps,
        r.refinement_max_rel_diff,
        if r.refinement_ok { "ok" } else { "FAILS" },
        r.control_p99_vs_exact_kepler,
        s.moon_periods,
        r.moon_effect_rms_final,
        r.encounters
    );
    let _ = writeln!(
        o,
        "## Accuracy\n\n| Method | Steps/inner orbit | p99 pos err / r₀ | Max | Resonance p99 | p99 vel err / v_c | Max phase (rad) | Moon effect pos RMS | Moon effect vel RMS | No-moon p99 vs Kepler | Failed tracers | Encounters | Kepler iters mean/max/fail |\n\
         |---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|"
    );
    for x in &b.rows {
        let _ = writeln!(
            o,
            "| {} | {} | {:.2e}{} | {:.2e} | {:.2e} | {:.2e} | {:.2e} | {:.2e}{} | {:.2e} | {:.2e} | {} | {} | {} |",
            x.method,
            x.steps_per_inner_orbit_nominal,
            x.p99_pos_rel,
            if x.pass_position_gate { " ✓" } else { "" },
            x.max_pos_rel,
            x.p99_pos_rel_resonance,
            x.p99_vel_rel,
            x.max_phase_rad,
            x.moon_effect_pos_rel_rms,
            if x.pass_moon_effect_gate { " ✓" } else { "" },
            x.moon_effect_vel_rel_rms,
            x.control_p99_pos_rel,
            x.failed_tracers,
            x.encounters,
            match (
                x.kepler_mean_iterations,
                x.kepler_max_iterations,
                x.kepler_failures
            ) {
                (Some(a), Some(b), Some(c)) => format!("{a:.2}/{b}/{c}"),
                _ => "–".into(),
            }
        );
    }
    let _ = writeln!(
        o,
        "\n## Cost (single-thread CPU f64)\n\n| Method | Steps/inner orbit | Steps | ns / tracer-step | ns / tracer / moon period | Replay identical |\n|---|---:|---:|---:|---:|---|"
    );
    for x in &b.rows {
        let _ = writeln!(
            o,
            "| {} | {} | {} | {:.1} | {:.0} | {} |",
            x.method,
            x.steps_per_inner_orbit_nominal,
            x.n_steps,
            x.ns_per_tracer_step,
            x.ns_per_tracer_moon_period,
            if x.replay_identical { "yes" } else { "NO" }
        );
    }
    let _ = writeln!(
        o,
        "\n## Runtime at matched accuracy\n\n| Criterion | Method | Cheapest passing steps/inner orbit | ns / tracer / moon period | s / moon period for 1M tracers (1 thread, extrapolated) |\n|---|---|---:|---:|---:|"
    );
    for x in &b.matched {
        let _ = writeln!(
            o,
            "| {} | {} | {} | {} | {} |",
            x.criterion,
            x.method,
            opt(x.cheapest_passing_steps_per_inner_orbit),
            opt(x.ns_per_tracer_moon_period.map(|v| format!("{v:.0}"))),
            opt(x
                .wall_s_per_moon_period_1m_tracers
                .map(|v| format!("{v:.3}")))
        );
    }
    for n in &b.notes {
        let _ = writeln!(o, "\n- {n}");
    }
    o
}
