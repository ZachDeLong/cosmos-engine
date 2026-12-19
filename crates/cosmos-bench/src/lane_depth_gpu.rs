//! EXP-046 GPU runs (Windows; docs/validation/lane-depth-protocol.md,
//! "GPU requirements"): the frozen production kernel on the same fixtures,
//! scenarios, edits and epochs as the CPU runs, written as
//! `lane_depth::Snapshot` files the evaluator pairs with them.
//!
//! ```text
//! cosmos-bench lane-depth-gpu suite --out DIR [--only SUBSTRING]
//! cosmos-bench lane-depth-gpu integrate --seed S --n N --q Q [--edit-at P --edit-q Q2] [--epochs P,...] --out DIR
//! ```
//!
//! Per the protocol: `r` is the f64 of the f32 polar radius `r0 * (1 + dr)`
//! (the milestone 2 D contract), `e` is `lanes::elements` on the f64 of the
//! f32 Cartesian outputs, slots run 0..N and epoch 0 is included. The kernel
//! is the default `wh_polar` (`RingSim::new`) at 16 steps per inner orbit;
//! an edit is applied at step16(1000.37), at the same step boundary as the
//! CPU runs. The run steps in advances of at most [`MAX_ADVANCE`] steps,
//! cut at epochs and at the edit; the schedule depends on the step counts
//! only, so a smaller population runs bitwise the same per tracer (V-G1). Runs are
//! named `gpu-<CPU run name>` and are resumable: a run whose `run.json`
//! says `complete` is skipped. No timing claim is made; wall time is kept
//! only as run metadata.

use crate::lane_depth::{
    CONFIRM_SEEDS, EPOCHS, LONG_EPOCH, N_GPU, N_MAIN, Spec, configs, epoch_label, step16,
};
use crate::metadata;
use cosmos_core::Vec3;
use cosmos_core::scenario::{RING_MOON_MASS, RING_PLANET_MASS};
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::RingSim;
use cosmos_gpu::ring_session::hill_radius;
use cosmos_reference::lane_depth::{Snapshot, fixture};
use cosmos_reference::lanes;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

#[derive(Serialize, Deserialize)]
struct GpuRunRecord {
    spec: Spec,
    name: String,
    /// Protocol: a run with Kepler-solve failures or non-finite tracers is
    /// not complete, and the evaluator treats it as missing.
    complete: bool,
    producer: String,
    kernel: String,
    adapter: String,
    dt16: f64,
    edit_step16: Option<u64>,
    epochs: Vec<EpochRecord>,
    newton_failures: u64,
    non_finite_tracers: u64,
    encounter_tracers: u64,
    dispatches: u64,
    wall_s: f64,
    metadata: metadata::Metadata,
}

#[derive(Serialize, Deserialize)]
struct EpochRecord {
    periods: f64,
    step16: u64,
    t: f64,
    file: String,
    non_finite: usize,
}

/// Most steps per `advance`. A single dispatch of 29,408 steps at 2M
/// tracers (about 2 s) tripped the Windows GPU timeout (TDR, nvlddmkm event
/// 153) on 19 December 2026; 1,024 steps is about 72 ms at 2M. The cap is
/// independent of the population, so a prefix population still runs
/// bitwise the same per tracer (V-G1).
pub const MAX_ADVANCE: u64 = 1024;

pub fn gpu_name(spec: &Spec) -> String {
    format!("gpu-{}", spec.name())
}

/// The snapshot of the current GPU state: polar radius and eccentricity
/// per the protocol, plus the count of non-finite values.
fn snapshot(ctx: &GpuContext, sim: &RingSim, s16: u64, t: f64) -> (Snapshot, usize) {
    let c = &ctx.client;
    let state = sim.read_state(c);
    let params = sim.read_params(c);
    let (pos, vel) = sim.read_outputs(c);
    let n = sim.n;
    let mut r = Vec::with_capacity(n);
    let mut e = Vec::with_capacity(n);
    let mut bad = 0usize;
    let mu = RING_PLANET_MASS;
    for i in 0..n {
        // The f32 polar radius in the kernel's operation order.
        let rho = params[i][0] * (1.0f32 + state[i][0]);
        let p = Vec3::new(pos[i][0] as f64, pos[i][1] as f64, pos[i][2] as f64);
        let v = Vec3::new(vel[i][0] as f64, vel[i][1] as f64, vel[i][2] as f64);
        let ecc = lanes::elements(mu, p, v).1 as f32;
        if !rho.is_finite() || !ecc.is_finite() {
            bad += 1;
        }
        r.push(rho as f64);
        e.push(ecc);
    }
    (
        Snapshot {
            t,
            step16: s16,
            slots: (0..n as u32).collect(),
            r,
            e,
        },
        bad,
    )
}

pub fn integrate(ctx: &GpuContext, spec: &Spec, out: &Path) -> Result<PathBuf, String> {
    if spec.spp != 16 || spec.control {
        return Err("GPU runs use the production 16-step kernel and no control".into());
    }
    let name = gpu_name(spec);
    let dir = out.join(&name);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let started = Instant::now();
    let sc = fixture(spec.n, spec.seed, spec.q);
    let dt16 = sc.period / 16.0;
    let mut epochs = vec![0.0];
    epochs.extend(spec.epochs.iter().copied().filter(|&p| p > 0.0));
    let steps16: Vec<u64> = epochs.iter().map(|&p| step16(p, dt16)).collect();
    let edit = spec.edit.map(|(p, q2)| (step16(p, dt16), q2));
    let g = sc.force.g();
    let gm0 = g * sc.state.massive.mass[1];
    let mut sim = RingSim::new(ctx, &sc, dt16, 3.0 * hill_radius(gm0, 1.0))
        .map_err(|e| format!("ring setup: {e:?}"))?;
    eprintln!(
        "lane-depth-gpu: {name} ({} tracers, to step {})",
        spec.n,
        steps16.last().unwrap()
    );
    let mut edited = false;
    let mut records = Vec::new();
    let mut non_finite_total = 0usize;
    for (k, &s16) in steps16.iter().enumerate() {
        // Same rule as the CPU runs: an edit due at the current step is
        // applied before stepping on, and before a snapshot at that step.
        loop {
            if let Some((es, q2)) = edit
                && !edited
                && sim.step == es
            {
                sim.set_moon_gm(g * q2)
                    .map_err(|e| format!("edit: {e:?}"))?;
                edited = true;
            }
            if sim.step >= s16 {
                break;
            }
            let stop = match edit {
                Some((es, _)) if !edited && es > sim.step && es < s16 => es,
                _ => s16,
            };
            sim.advance(&ctx.client, (stop - sim.step).min(MAX_ADVANCE));
        }
        let t = s16 as f64 * dt16;
        let (snap, bad) = snapshot(ctx, &sim, s16, t);
        non_finite_total += bad;
        let file = format!("{}.lds", epoch_label(epochs[k]));
        snap.write(&dir.join(&file))
            .map_err(|e| format!("{}: {e}", dir.join(&file).display()))?;
        eprintln!(
            "  t = {} periods, step {s16} ({:.0} s)",
            epochs[k],
            started.elapsed().as_secs_f64()
        );
        records.push(EpochRecord {
            periods: epochs[k],
            step16: s16,
            t,
            file,
            non_finite: bad,
        });
    }
    let sum = sim.summary(&ctx.client);
    let complete = sum.newton_failures == 0 && sum.non_finite_tracers == 0 && non_finite_total == 0;
    let rec = GpuRunRecord {
        spec: spec.clone(),
        name: name.clone(),
        complete,
        producer: format!(
            "cosmos-bench lane-depth-gpu (RingSim, frozen wh_polar, f32, advances of at most {MAX_ADVANCE} steps)"
        ),
        kernel: "wh_polar (default), 16 steps per inner orbit".into(),
        adapter: ctx.adapter_summary(),
        dt16,
        edit_step16: edit.map(|(s, _)| s),
        epochs: records,
        newton_failures: sum.newton_failures,
        non_finite_tracers: sum.non_finite_tracers,
        encounter_tracers: sum.encounter_tracers,
        dispatches: sim.dispatches,
        wall_s: started.elapsed().as_secs_f64(),
        metadata: metadata::collect(),
    };
    std::fs::write(
        dir.join("run.json"),
        serde_json::to_string_pretty(&rec).expect("json"),
    )
    .map_err(|e| e.to_string())?;
    if !complete {
        return Err(format!(
            "{} Kepler failures, {} non-finite tracers",
            sum.newton_failures,
            sum.non_finite_tracers.max(non_finite_total as u64)
        ));
    }
    Ok(dir)
}

fn is_complete(spec: &Spec, out: &Path) -> bool {
    std::fs::read_to_string(out.join(gpu_name(spec)).join("run.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<GpuRunRecord>(&t).ok())
        .is_some_and(|r| r.complete && r.spec == *spec)
}

/// The GPU suite: every held-out seed and scenario at N_GPU, then the V-G1
/// run (first seed, nominal static moon, N_MAIN) whose snapshots must equal
/// the N_MAIN prefix of its large run bitwise.
pub fn suite() -> Vec<Spec> {
    let nominal = (RING_MOON_MASS, None);
    let mut long = EPOCHS.to_vec();
    long.push(LONG_EPOCH);
    let spec = |seed, n, (q, edit): (f64, Option<(f64, f64)>)| Spec {
        seed,
        n,
        q,
        edit,
        control: false,
        spp: 16,
        epochs: if (q, edit) == nominal {
            long.clone()
        } else {
            EPOCHS.to_vec()
        },
    };
    let mut v = Vec::new();
    for &seed in &CONFIRM_SEEDS {
        for c in configs() {
            v.push(spec(seed, N_GPU, c));
        }
    }
    v.push(spec(CONFIRM_SEEDS[0], N_MAIN, nominal));
    v
}

fn usage() -> ExitCode {
    eprintln!(
        "usage: cosmos-bench lane-depth-gpu suite --out DIR [--only SUBSTRING]\n       cosmos-bench lane-depth-gpu integrate --seed S --n N --q Q [--edit-at P --edit-q Q2] [--epochs P,...] --out DIR"
    );
    ExitCode::from(2)
}

pub fn run(args: &[String]) -> ExitCode {
    let Some(cmd) = args.first() else {
        return usage();
    };
    let mut opts = std::collections::BTreeMap::<String, String>::new();
    let mut it = args[1..].iter();
    while let Some(a) = it.next() {
        let (Some(k), Some(v)) = (a.strip_prefix("--"), it.next()) else {
            return usage();
        };
        opts.insert(k.to_string(), v.clone());
    }
    let Some(out) = opts.get("out").map(PathBuf::from) else {
        return usage();
    };
    let specs = match cmd.as_str() {
        "suite" => suite(),
        "integrate" => {
            let num = |k: &str| opts.get(k).and_then(|v| v.parse::<f64>().ok());
            let (Some(seed), Some(n), Some(q)) = (num("seed"), num("n"), num("q")) else {
                return usage();
            };
            let edit = match (num("edit-at"), num("edit-q")) {
                (None, None) => None,
                (Some(a), Some(q2)) => Some((a, q2)),
                _ => return usage(),
            };
            let epochs = match opts.get("epochs") {
                None => EPOCHS.to_vec(),
                Some(s) => match s.split(',').map(|x| x.trim().parse::<f64>()).collect() {
                    Ok(v) => v,
                    Err(_) => return usage(),
                },
            };
            vec![Spec {
                seed: seed as u64,
                n: n as usize,
                q,
                edit,
                control: false,
                spp: 16,
                epochs,
            }]
        }
        _ => return usage(),
    };
    let ctx = match GpuContext::new() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("no Vulkan GPU: {e}");
            return ExitCode::FAILURE;
        }
    };
    let only = opts.get("only");
    let mut failed = 0;
    for spec in &specs {
        if only.is_some_and(|o| !gpu_name(spec).contains(o.as_str())) {
            continue;
        }
        if is_complete(spec, &out) {
            eprintln!("lane-depth-gpu: {} complete, skipped", gpu_name(spec));
            continue;
        }
        if let Err(e) = integrate(&ctx, spec, &out) {
            eprintln!("lane-depth-gpu: {}: {e}", gpu_name(spec));
            failed += 1;
        }
    }
    if failed > 0 {
        eprintln!("lane-depth-gpu: {failed} run(s) failed");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suite_names_match_the_evaluator() {
        let names: Vec<String> = suite().iter().map(gpu_name).collect();
        assert_eq!(names.len(), 21);
        assert!(names.contains(&"gpu-static-q1e-5-s4600000011-n2000000-spp16".to_string()));
        assert!(
            names.contains(
                &"gpu-edit-q1e-5-to-q4e-5-at1000.37-s4600000011-n2000000-spp16".to_string()
            )
        );
        assert!(names.contains(&"gpu-static-q1e-5-s4600000011-n250000-spp16".to_string()));
        let long = suite()
            .into_iter()
            .filter(|s| s.epochs.contains(&LONG_EPOCH))
            .count();
        assert_eq!(
            long, 5,
            "the nominal static runs, including V-G1, reach 4000.61"
        );
    }
}
