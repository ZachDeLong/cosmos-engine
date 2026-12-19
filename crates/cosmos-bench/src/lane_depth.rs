//! EXP-046: CPU f64 Wisdom–Holman runs for the lane-depth protocol
//! (docs/validation/lane-depth-protocol.md) and their evaluation.
//!
//! ```text
//! cosmos-bench lane-depth integrate --seed S --n N --q Q [--edit-at P --edit-q Q2 | --control]
//!                                   [--spp 16|32|64|128] [--epochs P,...] --out DIR [--threads T]
//! cosmos-bench lane-depth suite pilot|confirm --out DIR [--threads T] [--only SUBSTRING]
//! cosmos-bench lane-depth evaluate pilot|confirm --dir DIR --out PATH [--boot B] [--threads T]
//! ```
//!
//! Each run writes `DIR/<run name>/t<epoch>.lds` (`lane_depth::Snapshot`)
//! for every epoch, including epoch 0, plus `run.json`. Runs are resumable:
//! a run whose `run.json` says `complete` is skipped by `suite`.

use crate::lanes::subset_scenario;
use crate::metadata;
use cosmos_core::scenario::{RING_MOON_MASS, Scenario};
use cosmos_reference::comparison::moon_period;
use cosmos_reference::lane_depth::{Snapshot, fixture};
use cosmos_reference::wh::WhTracers;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

/// One CPU f64 WH run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spec {
    pub seed: u64,
    pub n: usize,
    /// Moon mass ratio from tick 0 (the nominal mass for edits and controls).
    pub q: f64,
    /// Mass edit (epoch in base moon periods, mass ratio after).
    pub edit: Option<(f64, f64)>,
    /// Massless moon from tick 0 (the no-moon control).
    pub control: bool,
    /// Steps per inner orbit: 16 (production) or a power-of-two refinement.
    pub spp: u64,
    /// Output epochs in base moon periods, ascending; 0 is always written.
    pub epochs: Vec<f64>,
}

/// Epoch label used in file names: `t500`, `t1000.37`.
pub fn epoch_label(p: f64) -> String {
    format!("t{p}")
}

/// q as written in run names: `1e-5`, `2.5e-6`.
fn q_label(q: f64) -> String {
    format!("{q:e}")
}

impl Spec {
    pub fn name(&self) -> String {
        let tail = format!("s{}-n{}-spp{}", self.seed, self.n, self.spp);
        if self.control {
            format!("control-{tail}")
        } else if let Some((p, q2)) = self.edit {
            format!("edit-q{}-to-q{}-at{p}-{tail}", q_label(self.q), q_label(q2))
        } else {
            format!("static-q{}-{tail}", q_label(self.q))
        }
    }

    fn refine(&self) -> u64 {
        self.spp / 16
    }

    fn validate(&self) -> Result<(), String> {
        if self.spp < 16 || !self.spp.is_power_of_two() {
            return Err(format!("--spp {} is not 16 times a power of two", self.spp));
        }
        if self.n == 0 || self.n > u32::MAX as usize {
            return Err("--n out of range".into());
        }
        if !(self.q > 0.0 && self.q.is_finite()) {
            return Err("--q must be positive".into());
        }
        if self.control && (self.edit.is_some() || self.q.to_bits() != RING_MOON_MASS.to_bits()) {
            return Err("--control takes the nominal fixture and no edit".into());
        }
        if let Some((p, q2)) = self.edit {
            if self.q.to_bits() != RING_MOON_MASS.to_bits() {
                return Err("edits start from the nominal mass (the engine's fixture)".into());
            }
            if !(p > 0.0 && q2 >= 0.0 && q2.is_finite()) {
                return Err("bad --edit-at/--edit-q".into());
            }
        }
        if self.epochs.windows(2).any(|w| w[0] >= w[1]) || self.epochs.iter().any(|&p| p < 0.0) {
            return Err("--epochs must be ascending and non-negative".into());
        }
        Ok(())
    }
}

/// The step at 16 steps per inner orbit nearest `periods` base moon
/// periods (the ring-lanes rule).
pub fn step16(periods: f64, dt16: f64) -> u64 {
    (periods * moon_period() / dt16).round() as u64
}

fn scenario(spec: &Spec) -> Scenario {
    fixture(spec.n, spec.seed, spec.q)
}

#[derive(Serialize, Deserialize)]
struct RunRecord {
    spec: Spec,
    name: String,
    complete: bool,
    dt16: f64,
    dt: f64,
    edit_step16: Option<u64>,
    epochs: Vec<EpochRecord>,
    kepler_failures: u64,
    threads: usize,
    wall_s: f64,
    tracer_steps: u64,
    ns_per_tracer_step_thread: f64,
    metadata: metadata::Metadata,
}

#[derive(Serialize, Deserialize)]
struct EpochRecord {
    periods: f64,
    step16: u64,
    t: f64,
    file: String,
}

/// Integrate one run and write its snapshots. Returns the run directory.
pub fn integrate(spec: &Spec, out: &Path, threads: usize) -> Result<PathBuf, String> {
    spec.validate()?;
    let dir = out.join(spec.name());
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let sc = scenario(spec);
    let dt16 = sc.period / 16.0;
    let refine = spec.refine();
    let dt = dt16 / refine as f64;
    let mut epochs = vec![0.0];
    epochs.extend(spec.epochs.iter().copied().filter(|&p| p > 0.0));
    let steps16: Vec<u64> = epochs.iter().map(|&p| step16(p, dt16)).collect();
    let edit = spec.edit.map(|(p, q2)| (step16(p, dt16) * refine, q2));
    let g = sc.force.g();
    let threads = threads.max(1).min(spec.n);
    let started = Instant::now();
    eprintln!(
        "lane-depth: {} ({} tracers, {threads} threads, to step {})",
        spec.name(),
        spec.n,
        steps16.last().unwrap() * refine
    );
    type Chunk = (Vec<(Vec<f64>, Vec<f32>)>, u64);
    let parts: Vec<Chunk> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads)
            .map(|t| {
                let lo = t * spec.n / threads;
                let hi = (t + 1) * spec.n / threads;
                let slots: Vec<usize> = (lo..hi).collect();
                let sub = subset_scenario(&sc, &slots);
                let steps16 = &steps16;
                let epochs = &epochs;
                let started = &started;
                s.spawn(move || {
                    let mut wh = WhTracers::new(&sub.state, &sub.force, dt).expect("wh");
                    if spec.control {
                        wh.set_perturber_gm(0.0).expect("control");
                    }
                    let mut edited = false;
                    let mut snaps = Vec::with_capacity(steps16.len());
                    for (k, &s16) in steps16.iter().enumerate() {
                        let target = s16 * refine;
                        loop {
                            if let Some((es, q2)) = edit
                                && !edited
                                && wh.step == es
                            {
                                wh.set_perturber_gm(g * q2).expect("edit");
                                edited = true;
                            }
                            if wh.step >= target {
                                break;
                            }
                            wh.step();
                        }
                        let snap = Snapshot::from_states(0.0, s16, Vec::new(), &wh.r, &wh.v);
                        snaps.push((snap.r, snap.e));
                        if t == 0 {
                            eprintln!(
                                "  t = {} periods ({:.0} s)",
                                epochs[k],
                                started.elapsed().as_secs_f64()
                            );
                        }
                    }
                    (snaps, wh.kepler_failures)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("thread")).collect()
    });
    let mut records = Vec::new();
    let mut failures = 0;
    for (k, &p) in epochs.iter().enumerate() {
        let mut r = Vec::with_capacity(spec.n);
        let mut e = Vec::with_capacity(spec.n);
        for (snaps, _) in &parts {
            r.extend_from_slice(&snaps[k].0);
            e.extend_from_slice(&snaps[k].1);
        }
        let s16 = steps16[k];
        let snap = Snapshot {
            t: (s16 * refine) as f64 * dt,
            step16: s16,
            slots: (0..spec.n as u32).collect(),
            r,
            e,
        };
        let file = format!("{}.lds", epoch_label(p));
        snap.write(&dir.join(&file))
            .map_err(|e| format!("{}: {e}", dir.join(&file).display()))?;
        records.push(EpochRecord {
            periods: p,
            step16: s16,
            t: snap.t,
            file,
        });
    }
    for (_, f) in &parts {
        failures += f;
    }
    let wall = started.elapsed().as_secs_f64();
    let tracer_steps = spec.n as u64 * steps16.last().unwrap() * refine;
    let rec = RunRecord {
        spec: spec.clone(),
        name: spec.name(),
        complete: failures == 0,
        dt16,
        dt,
        edit_step16: spec.edit.map(|(p, _)| step16(p, dt16)),
        epochs: records,
        kepler_failures: failures,
        threads,
        wall_s: wall,
        tracer_steps,
        ns_per_tracer_step_thread: wall * threads as f64 * 1e9 / tracer_steps.max(1) as f64,
        metadata: metadata::collect(),
    };
    let json = serde_json::to_string_pretty(&rec).expect("json");
    std::fs::write(dir.join("run.json"), json).map_err(|e| e.to_string())?;
    if failures > 0 {
        return Err(format!("{failures} Kepler drift failures"));
    }
    eprintln!("  done in {wall:.0} s");
    Ok(dir)
}

/// Whether `dir` holds a complete run of `spec`.
pub fn is_complete(spec: &Spec, out: &Path) -> bool {
    let path = out.join(spec.name()).join("run.json");
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    match serde_json::from_str::<RunRecord>(&text) {
        Ok(r) => r.complete && r.spec == *spec,
        Err(_) => false,
    }
}

// ---------------------------------------------------------------- suites

/// Held-out seeds of the confirmatory suite, never used before EXP-046.
pub const CONFIRM_SEEDS: [u64; 4] = [4_600_000_011, 4_600_000_023, 4_600_000_037, 4_600_000_041];
/// The development seed (used by the ring-lanes study and the pilot).
pub const PILOT_SEED: u64 = 20_261_217;
/// Static moon masses.
pub const MASSES: [f64; 3] = [2.5e-6, 1e-5, 4e-5];
/// Mass edits from the nominal moon, at [`EDIT_AT`] periods.
pub const EDITS: [f64; 2] = [4e-5, 2.5e-6];
pub const EDIT_AT: f64 = 1000.37;
/// Output epochs in base moon periods (0 is always added). 2000 and
/// 2000.29 are the stroboscopic pair.
pub const EPOCHS: [f64; 5] = [500.0, 1000.37, 1250.29, 2000.0, 2000.29];
/// The nominal static runs continue to this epoch as well.
pub const LONG_EPOCH: f64 = 4000.61;
/// Population of every main run (all seeds and scenarios).
pub const N_MAIN: usize = 250_000;
/// Nested sizes for the sampling study (prefixes of the main population).
pub const N_NESTED: [usize; 4] = [31_250, 62_500, 125_000, 250_000];
/// Timestep ladder: every scenario at 32 steps per inner orbit on the
/// first seed (the main population); the nominal static mass also at 64 on
/// a smaller prefix, to check second-order convergence.
pub const LADDER_SPP: u64 = 32;
pub const N_LADDER64: usize = 100_000;
/// Windows GPU runs (f32 polar WH16, same seeds, scenarios and epochs):
/// paired runs at [`N_MAIN`] and large runs at this population, whose
/// nested prefixes give the GPU sampling study.
pub const N_GPU: usize = 2_000_000;
pub const N_GPU_NESTED: [usize; 4] = [250_000, 500_000, 1_000_000, 2_000_000];
/// No-moon controls (massless moon) per seed.
pub const N_CONTROL: usize = 50_000;

/// The five scenarios: three static masses, then the two edits.
pub fn configs() -> Vec<(f64, Option<(f64, f64)>)> {
    let mut v: Vec<(f64, Option<(f64, f64)>)> = MASSES.iter().map(|&q| (q, None)).collect();
    v.extend(
        EDITS
            .iter()
            .map(|&q2| (RING_MOON_MASS, Some((EDIT_AT, q2)))),
    );
    v
}

pub fn suite(name: &str) -> Option<Vec<Spec>> {
    let spec = |seed, n, (q, edit): (f64, Option<(f64, f64)>), spp, epochs: &[f64]| Spec {
        seed,
        n,
        q,
        edit,
        control: false,
        spp,
        epochs: epochs.to_vec(),
    };
    let control = |seed, n, epochs: &[f64]| Spec {
        seed,
        n,
        q: RING_MOON_MASS,
        edit: None,
        control: true,
        spp: 16,
        epochs: epochs.to_vec(),
    };
    match name {
        // Exploratory: development seed, small populations, to 2000.29.
        "pilot" => {
            let ep = &EPOCHS[..];
            let nominal = (RING_MOON_MASS, None);
            let edit = (RING_MOON_MASS, Some((EDIT_AT, EDITS[0])));
            Some(vec![
                spec(PILOT_SEED, 100_000, nominal, 16, ep),
                spec(PILOT_SEED, 100_000, edit, 16, ep),
                spec(PILOT_SEED, 100_000, (4e-5, None), 16, ep),
                spec(PILOT_SEED, 100_000, (2.5e-6, None), 16, ep),
                spec(PILOT_SEED, 25_000, nominal, 64, ep),
                control(PILOT_SEED, 25_000, ep),
            ])
        }
        "confirm" => {
            let nominal = (RING_MOON_MASS, None);
            let mut long = EPOCHS.to_vec();
            long.push(LONG_EPOCH);
            let mut v = Vec::new();
            for &seed in &CONFIRM_SEEDS {
                for c in configs() {
                    let ep = if c == nominal { &long[..] } else { &EPOCHS[..] };
                    v.push(spec(seed, N_MAIN, c, 16, ep));
                }
            }
            let s0 = CONFIRM_SEEDS[0];
            for c in configs() {
                let ep = if c == nominal { &long[..] } else { &EPOCHS[..] };
                v.push(spec(s0, N_MAIN, c, LADDER_SPP, ep));
            }
            v.push(spec(s0, N_LADDER64, nominal, 64, &EPOCHS));
            for &seed in &CONFIRM_SEEDS {
                v.push(control(seed, N_CONTROL, &EPOCHS));
            }
            Some(v)
        }
        _ => None,
    }
}

// ---------------------------------------------------------------- CLI

fn usage() -> ExitCode {
    eprintln!(
        "usage: cosmos-bench lane-depth integrate --seed S --n N --q Q [--edit-at P --edit-q Q2 | --control] [--spp K] [--epochs P,...] --out DIR [--threads T]\n       cosmos-bench lane-depth suite pilot|confirm --out DIR [--threads T] [--only SUBSTRING]\n       cosmos-bench lane-depth evaluate pilot|confirm --dir DIR --out PATH [--boot B] [--threads T] [--reference DIR] [--gpu DIR]"
    );
    ExitCode::from(2)
}

fn default_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
}

pub fn run(args: &[String]) -> ExitCode {
    let Some(cmd) = args.first() else {
        return usage();
    };
    let mut opts = std::collections::BTreeMap::<String, String>::new();
    let mut flags = Vec::new();
    let mut positional = Vec::new();
    let mut it = args[1..].iter();
    while let Some(a) = it.next() {
        if a == "--control" {
            flags.push(a.clone());
        } else if let Some(k) = a.strip_prefix("--") {
            let Some(v) = it.next() else {
                eprintln!("{a} needs a value");
                return usage();
            };
            opts.insert(k.to_string(), v.clone());
        } else {
            positional.push(a.clone());
        }
    }
    let threads = match opts.get("threads").map(|t| t.parse::<usize>()) {
        None => default_threads(),
        Some(Ok(t)) if t > 0 => t,
        _ => return usage(),
    };
    match cmd.as_str() {
        "integrate" => {
            let num = |k: &str| opts.get(k).map(|v| v.parse::<f64>());
            let spec = (|| -> Result<Spec, String> {
                let p = |k: &str| -> Result<f64, String> {
                    num(k)
                        .ok_or(format!("--{k} is required"))?
                        .map_err(|e| format!("--{k}: {e}"))
                };
                let edit = match (num("edit-at"), num("edit-q")) {
                    (None, None) => None,
                    (Some(Ok(a)), Some(Ok(q))) => Some((a, q)),
                    _ => return Err("--edit-at and --edit-q go together".into()),
                };
                let epochs = match opts.get("epochs") {
                    None => EPOCHS.to_vec(),
                    Some(s) => s
                        .split(',')
                        .map(|x| x.trim().parse::<f64>().map_err(|e| e.to_string()))
                        .collect::<Result<_, _>>()?,
                };
                Ok(Spec {
                    seed: p("seed")? as u64,
                    n: p("n")? as usize,
                    q: p("q")?,
                    edit,
                    control: flags.iter().any(|f| f == "--control"),
                    spp: opts
                        .get("spp")
                        .map_or(Ok(16), |s| s.parse())
                        .map_err(|e| format!("--spp: {e}"))?,
                    epochs,
                })
            })();
            let (Ok(spec), Some(out)) = (spec.clone(), opts.get("out")) else {
                if let Err(e) = spec {
                    eprintln!("{e}");
                }
                return usage();
            };
            match integrate(&spec, Path::new(out), threads) {
                Ok(_) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("lane-depth: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "suite" => {
            let (Some(name), Some(out)) = (positional.first(), opts.get("out")) else {
                return usage();
            };
            let Some(specs) = suite(name) else {
                return usage();
            };
            let out = Path::new(out);
            let only = opts.get("only");
            let mut failed = 0;
            for spec in &specs {
                if only.is_some_and(|o| !spec.name().contains(o.as_str())) {
                    continue;
                }
                if is_complete(spec, out) {
                    eprintln!("lane-depth: {} complete, skipped", spec.name());
                    continue;
                }
                // A failed run is recorded (run.json says incomplete) and
                // the suite continues; the evaluator treats it as missing.
                if let Err(e) = integrate(spec, out, threads) {
                    eprintln!("lane-depth: {}: {e}", spec.name());
                    failed += 1;
                }
            }
            if failed > 0 {
                eprintln!("lane-depth: {failed} run(s) failed");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        "evaluate" => crate::lane_depth_eval::run(&positional, &opts, threads),
        _ => usage(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_suites() {
        let s = suite("confirm").unwrap();
        // 4 seeds × 5 scenarios, 5 at 32 spp, 1 at 64, 4 controls.
        assert_eq!(s.len(), 20 + 5 + 1 + 4);
        let mut names: Vec<String> = s.iter().map(Spec::name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), s.len());
        assert!(
            names.contains(&"edit-q1e-5-to-q4e-5-at1000.37-s4600000011-n250000-spp16".to_string())
        );
        assert!(names.contains(&"static-q2.5e-6-s4600000041-n250000-spp16".to_string()));
        assert!(s.iter().all(|x| x.validate().is_ok()));
        assert!(suite("pilot").unwrap().iter().all(|x| x.seed == PILOT_SEED));
        assert!(!CONFIRM_SEEDS.contains(&PILOT_SEED));
    }

    #[test]
    fn epochs_land_on_identical_times_across_the_ladder() {
        let sc = fixture(8, 1, RING_MOON_MASS);
        let dt16 = sc.period / 16.0;
        for &p in &EPOCHS {
            let s = step16(p, dt16);
            for refine in [2u64, 4, 8] {
                let dt = dt16 / refine as f64;
                assert_eq!(
                    ((s * refine) as f64 * dt).to_bits(),
                    (s as f64 * dt16).to_bits()
                );
            }
        }
    }

    #[test]
    fn integrate_writes_resumable_snapshots_and_edits_match_the_replay_semantics() {
        let out = std::env::temp_dir().join(format!("lane-depth-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out);
        let spec = Spec {
            seed: 3,
            n: 37,
            q: RING_MOON_MASS,
            edit: Some((0.5, 4e-5)),
            control: false,
            spp: 16,
            epochs: vec![0.5, 1.0],
        };
        let dir = integrate(&spec, &out, 3).unwrap();
        assert!(is_complete(&spec, &out));
        let a = Snapshot::read(&dir.join("t1.lds")).unwrap();
        assert_eq!(a.len(), 37);
        // Same run on one thread, stepping by hand with the edit applied
        // at the step boundary, as CpuRing applies a recorded edit.
        let sc = fixture(37, 3, RING_MOON_MASS);
        let dt = sc.period / 16.0;
        let mut wh = WhTracers::new(&sc.state, &sc.force, dt).unwrap();
        let es = step16(0.5, dt);
        while wh.step < step16(1.0, dt) {
            if wh.step == es {
                wh.set_perturber_gm(4e-5).unwrap();
            }
            wh.step();
        }
        let b = Snapshot::from_states(0.0, 0, Vec::new(), &wh.r, &wh.v);
        assert_eq!(a.r, b.r);
        assert_eq!(a.e, b.e);
        let z = Snapshot::read(&dir.join("t0.lds")).unwrap();
        assert!(z.e.iter().all(|&e| e < 1e-12));
        let _ = std::fs::remove_dir_all(&out);
    }
}
