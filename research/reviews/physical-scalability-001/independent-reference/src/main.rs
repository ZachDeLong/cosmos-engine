//! Independent long-duration reference for Cosmos Engine ring trajectories.
//!
//!   independent-reference verify  [--threads N] [--out DIR] [--orbits K]
//!   independent-reference compare [--per-band K|all] [--until PERIODS]
//!                                 [--refs radau:1e-9,gbs:1e-13] [--tangent]
//!                                 [--wh 16,32,64] [--bands 3:2,4:3,control,2:1]
//!                                 [--threads N] [--out DIR]
//!
//! See README.md in this directory for the method, assumptions and the
//! pre-registered protocol.

mod gbs;
mod integrate;
mod lane;
mod orbit;
mod problem;
mod radau;
mod report;

use integrate::{Clock, Method, Stepper, advance_to};
use lane::{Epoch, Tracer, TracerRun};
use orbit::{Analytic, wrap};
use problem::{Kepler, Oscillator, System};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
}

fn flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn parse_method(s: &str) -> Method {
    let (kind, val) = s.split_once(':').expect("method kind:value");
    let x: f64 = val.parse().expect("number");
    match kind {
        "radau" => Method::Radau(x),
        "radau-fixed" => Method::RadauFixed(x),
        "gbs" => Method::Gbs(x),
        _ => panic!("unknown method {kind}"),
    }
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

fn git(args: &[&str]) -> String {
    std::process::Command::new("git")
        .args(args)
        .current_dir(repo_root())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn metadata(args: &[String], threads: usize) -> Value {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    json!({
        "tool": "independent-reference",
        "version": env!("CARGO_PKG_VERSION"),
        "args": args,
        "repo_head": git(&["rev-parse", "HEAD"]),
        "reference_dir_status": git(&["status", "--porcelain", "--", here.to_str().unwrap_or(".")]),
        "threads": threads,
        "available_parallelism": std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "profile": if cfg!(debug_assertions) { "debug" } else { "release" },
    })
}

fn write_out(out: &Path, name: &str, body: &str) {
    std::fs::create_dir_all(out).expect("out dir");
    std::fs::write(out.join(name), body).expect("write");
    eprintln!("wrote {}", out.join(name).display());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let threads: usize = arg(&args, "--threads")
        .map(|s| s.parse().unwrap())
        .unwrap_or_else(|| std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1));
    match args.first().map(String::as_str) {
        Some("verify") => verify(&args, threads),
        Some("compare") => compare(&args, threads),
        Some("setup-check") => setup_check(&args, threads),
        _ => {
            eprintln!("usage: independent-reference verify|compare [options] (see README.md)");
            std::process::exit(2);
        }
    }
}

// ---------------------------------------------------------------- verify

/// Order of the fixed-step Gauss–Radau scheme on x'' = −x over 10 periods.
fn oscillator_order() -> Value {
    let mut rows = Vec::new();
    let mut prev: Option<(f64, f64)> = None;
    for &n in &[3.0, 4.0, 5.0, 6.0, 8.0] {
        let sys = Oscillator::new(1.0);
        let dt = std::f64::consts::TAU / n;
        let mut st = Stepper::new(Method::RadauFixed(dt), 1, dt);
        let (mut x, mut v) = (vec![1.0], vec![0.0]);
        let mut clock = Clock::default();
        let t_end = 10.0 * std::f64::consts::TAU;
        advance_to(&mut st, &sys, &mut clock, &mut x, &mut v, t_end, |_, _, _, _| {});
        let err = ((x[0] - t_end.cos()).powi(2) + (v[0] + t_end.sin()).powi(2)).sqrt();
        let order = prev.map(|(pdt, perr)| (perr / err).ln() / (pdt / dt).ln());
        rows.push(json!({"steps_per_period": n, "error": err, "observed_order": order}));
        prev = Some((dt, err));
    }
    json!(rows)
}

struct KeplerCase {
    e: f64,
    orbits: f64,
    method: Method,
}

fn kepler_case(c: &KeplerCase) -> Value {
    let a = 0.7;
    let k = Analytic::new(1.0, a, c.e);
    let sys = Kepler::new(1.0);
    let (r0, v0) = k.state(0.0);
    let (mut x, mut v) = (r0.to_vec(), v0.to_vec());
    let period = std::f64::consts::TAU / k.n;
    let energy = |x: &[f64], v: &[f64]| {
        0.5 * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
            - 1.0 / (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt()
    };
    let e0 = energy(&x, &v);
    let mut st = Stepper::new(c.method, 3, period / 50.0);
    let mut clock = Clock::default();
    let start = Instant::now();
    let mut rows = Vec::new();
    let checkpoints: Vec<f64> = [10.0, 100.0, 1000.0, 10000.0, 20000.0]
        .into_iter()
        .filter(|&o| o <= c.orbits)
        .collect();
    let mut max_de = 0.0f64;
    for &o in &checkpoints {
        // Off-period sample (0.37 of an orbit later) so pericentre timing
        // errors are not hidden by sampling at the same phase.
        let t_end = (o + 0.37) * period;
        advance_to(&mut st, &sys, &mut clock, &mut x, &mut v, t_end, |_, _, x, v| {
            max_de = max_de.max(((energy(x, v) - e0) / e0).abs());
        });
        let (rx, _) = k.state(t_end);
        let dr = ((x[0] - rx[0]).powi(2) + (x[1] - rx[1]).powi(2) + (x[2] - rx[2]).powi(2)).sqrt() / a;
        let el = orbit::elements(1.0, [x[0], x[1], x[2]], [v[0], v[1], v[2]]);
        let ex = orbit::elements(1.0, rx, k.state(t_end).1);
        rows.push(json!({
            "orbits": o + 0.37,
            "position_error_over_a": dr,
            "da_over_a": ((el.a - a) / a).abs(),
            "de": (el.e - c.e).abs(),
            "dlambda_rad": wrap(el.lambda - ex.lambda).abs(),
            "dtheta_rad": wrap(el.theta - ex.theta).abs(),
            "max_rel_energy_error_so_far": max_de,
        }));
    }
    let (steps, rejected, extra) = st.counters();
    json!({
        "e": c.e,
        "a": a,
        "method": c.method.label(),
        "checkpoints": rows,
        "steps": steps,
        "steps_per_orbit": steps as f64 / c.orbits,
        "rejected": rejected,
        "extra_counter": extra,
        "force_evals": sys.evals(),
        "wall_seconds": start.elapsed().as_secs_f64(),
    })
}

fn verify(args: &[String], threads: usize) {
    let out = PathBuf::from(arg(args, "--out").unwrap_or_else(|| "runs/verify".into()));
    let orbits: f64 = arg(args, "--orbits").map(|s| s.parse().unwrap()).unwrap_or(20000.0);
    let methods: Vec<Method> = arg(args, "--refs")
        .unwrap_or_else(|| "radau:1e-7,radau:1e-8,radau:1e-9,radau:1e-10,gbs:1e-13,gbs:1e-14,gbs:1e-15".into())
        .split(',')
        .map(parse_method)
        .collect();
    let mut cases = Vec::new();
    for &e in &[0.0, 0.1, 0.5] {
        for &m in &methods {
            cases.push(KeplerCase { e, orbits, method: m });
        }
    }
    // High-eccentricity stress case, shorter.
    cases.push(KeplerCase {
        e: 0.9,
        orbits: orbits.min(1000.0),
        method: Method::Radau(1e-9),
    });
    cases.push(KeplerCase {
        e: 0.9,
        orbits: orbits.min(1000.0),
        method: Method::Gbs(1e-15),
    });
    let started = Instant::now();
    let results: Vec<Value> = {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let res = std::sync::Mutex::new(vec![Value::Null; cases.len()]);
        std::thread::scope(|s| {
            for _ in 0..threads.max(1) {
                s.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= cases.len() {
                            break;
                        }
                        let v = kepler_case(&cases[i]);
                        res.lock().unwrap()[i] = v;
                    }
                });
            }
        });
        res.into_inner().unwrap()
    };
    let osc = oscillator_order();
    let doc = json!({
        "metadata": metadata(args, threads),
        "wall_seconds": started.elapsed().as_secs_f64(),
        "oscillator_fixed_step_order": osc,
        "kepler": results,
    });
    write_out(&out, "verify.json", &serde_json::to_string_pretty(&doc).unwrap());
    let mut md = String::new();
    let _ = writeln!(md, "# Analytic two-body verification (generated)\n");
    let _ = writeln!(md, "Kepler problem, μ = 1, a = 0.7, pericentre on +x at t = 0; errors at the last checkpoint (orbits + 0.37).\n");
    let _ = writeln!(md, "| e | method | orbits | steps/orbit | \\|Δr\\|/a | \\|Δa\\|/a | \\|Δλ\\| rad | max rel. energy err | PC-capped or BS columns | wall s |");
    let _ = writeln!(md, "|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|");
    for r in doc["kepler"].as_array().unwrap() {
        let last = r["checkpoints"].as_array().unwrap().last().unwrap();
        let _ = writeln!(
            md,
            "| {} | {} | {:.2} | {:.1} | {:.2e} | {:.2e} | {:.2e} | {:.2e} | {} | {:.2} |",
            r["e"], r["method"].as_str().unwrap(), last["orbits"].as_f64().unwrap(),
            r["steps_per_orbit"].as_f64().unwrap(), last["position_error_over_a"].as_f64().unwrap(),
            last["da_over_a"].as_f64().unwrap(), last["dlambda_rad"].as_f64().unwrap(),
            last["max_rel_energy_error_so_far"].as_f64().unwrap(), r["extra_counter"],
            r["wall_seconds"].as_f64().unwrap()
        );
    }
    let _ = writeln!(md, "\nFixed-step Gauss–Radau on x'' = −x over 10 periods:\n");
    let _ = writeln!(md, "| steps/period | error | observed order |\n|---:|---:|---:|");
    for r in osc.as_array().unwrap() {
        let _ = writeln!(
            md,
            "| {} | {:.3e} | {} |",
            r["steps_per_period"], r["error"].as_f64().unwrap(),
            r["observed_order"].as_f64().map(|o| format!("{o:.2}")).unwrap_or("—".into())
        );
    }
    write_out(&out, "verify.md", &md);
}

// --------------------------------------------------------------- compare

fn select(tracers: &[Tracer], per_band: Option<usize>, bands: &[String]) -> Vec<Tracer> {
    let all_bands = report::bands(tracers);
    let mut out = Vec::new();
    for b in all_bands {
        if !bands.is_empty() && !bands.iter().any(|x| x == b) {
            continue;
        }
        let members: Vec<&Tracer> = tracers.iter().filter(|t| t.band == b).collect();
        match per_band {
            None => out.extend(members.into_iter().cloned()),
            Some(k) => {
                for i in 0..k.min(members.len()) {
                    out.push(members[i * members.len() / k.min(members.len())].clone());
                }
            }
        }
    }
    out
}

fn compare(args: &[String], threads: usize) {
    let out = PathBuf::from(arg(args, "--out").unwrap_or_else(|| "runs/compare".into()));
    let per_band = match arg(args, "--per-band").as_deref() {
        None | Some("all") => None,
        Some(k) => Some(k.parse::<usize>().unwrap()),
    };
    let until: f64 = arg(args, "--until").map(|s| s.parse().unwrap()).unwrap_or(8000.29);
    let refs: Vec<Method> = arg(args, "--refs")
        .unwrap_or_else(|| "radau:1e-9".into())
        .split(',')
        .map(parse_method)
        .collect();
    let wh_levels: Vec<u64> = arg(args, "--wh")
        .unwrap_or_else(|| "16".into())
        .split(',')
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<u64>().unwrap() / 16)
        .collect();
    let band_filter: Vec<String> = arg(args, "--bands")
        .map(|s| s.split(',').map(String::from).collect())
        .unwrap_or_default();
    let tangent = flag(args, "--tangent");

    let t_setup = Instant::now();
    let setup = lane::setup();
    let tracers = select(&setup.tracers, per_band, &band_filter);
    let epochs: Vec<Epoch> = setup.epochs.iter().copied().filter(|e| e.periods <= until).collect();
    let epoch_t: Vec<f64> = epochs.iter().map(|e| e.t).collect();
    eprintln!(
        "setup {:.1}s: {} tracers, epochs {:?}",
        t_setup.elapsed().as_secs_f64(),
        tracers.len(),
        epochs.iter().map(|e| e.periods).collect::<Vec<_>>()
    );
    let last_periods = epochs.last().map(|e| e.periods).unwrap_or(0.0);
    let moon_period = cosmos_reference::comparison::moon_period();

    let mut runs: Vec<(String, Vec<TracerRun>)> = Vec::new();
    let mut costs = Vec::new();
    for (i, &m) in refs.iter().enumerate() {
        let tan = tangent && i == 0;
        let started = Instant::now();
        let r = lane::reference_all(setup.bin, &tracers, m, &epoch_t, tan, threads);
        let wall = started.elapsed().as_secs_f64();
        let label = m.label() + if tan { "+tangent" } else { "" };
        eprintln!("{label}: {wall:.1}s wall");
        costs.push(report::cost_json(
            &label, &r, &tracers, last_periods, moon_period, wall, threads, setup.tracers.len(), 8000.29,
        ));
        runs.push((label, r));
    }
    for &lvl in &wh_levels {
        let (r, wall) = lane::wh_all(&setup, &tracers, lvl, &epochs, threads);
        let label = format!("wh{}", 16 * lvl);
        eprintln!("{label}: {wall:.1}s wall");
        costs.push(json!({"method": label, "wall_seconds": wall, "threads": threads,
            "steps_per_tracer": r.first().map(|x| x.steps), "kepler_failures": r.iter().map(|x| x.extra).sum::<u64>()}));
        runs.push((label, r));
    }

    let primary = &runs[0];
    let bands = report::bands(&tracers);
    let full_bands: BTreeMap<&str, bool> = bands
        .iter()
        .map(|&b| {
            let have = tracers.iter().filter(|t| t.band == b).count();
            let total = setup.tracers.iter().filter(|t| t.band == b).count();
            (b, have == total)
        })
        .collect();
    let baseline = report::read_baseline(&repo_root().join("baselines/phase2b-lanes.json"));

    let mut per_epoch = Vec::new();
    let mut md = String::new();
    let _ = writeln!(md, "# Independent reference comparison (generated)\n");
    let _ = writeln!(
        md,
        "Primary reference: `{}`. Tracers: {} ({}). Epochs (base moon periods): {:?}. Matched output time t = step16 · Δt₁₆.\n",
        primary.0,
        tracers.len(),
        bands.iter().map(|b| format!("{b}: {}", tracers.iter().filter(|t| t.band == *b).count())).collect::<Vec<_>>().join(", "),
        epochs.iter().map(|e| e.periods).collect::<Vec<_>>()
    );
    for (k, ep) in epochs.iter().enumerate() {
        let mut band_rows = Vec::new();
        for &b in &bands {
            let mut means = serde_json::Map::new();
            for (label, r) in &runs {
                means.insert(label.clone(), json!(report::band_mean_e(r, &tracers, b, k)));
            }
            let reference = report::band_mean_e(&primary.1, &tracers, b, k);
            let mut diffs = serde_json::Map::new();
            for (label, r) in runs.iter().skip(1) {
                diffs.insert(label.clone(), report::diff_json(report::diff(r, &primary.1, &tracers, Some(b), k)));
            }
            let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
            for (r, t) in primary.1.iter().zip(&tracers) {
                if t.band == b {
                    *classes.entry(report::chaos_class(r.samples[k].megno)).or_default() += 1;
                }
            }
            let amp: Vec<f64> = primary
                .1
                .iter()
                .zip(&tracers)
                .filter(|(_, t)| t.band == b)
                .map(|(r, _)| r.samples[k].amp_a)
                .collect();
            let sensitive = amp.iter().filter(|&&x| x >= report::SENSITIVE_AMP).count();
            let megno: Vec<f64> = primary
                .1
                .iter()
                .zip(&tracers)
                .filter(|(_, t)| t.band == b)
                .map(|(r, _)| r.samples[k].megno)
                .collect();
            // Decomposition against the committed GPU/CPU-WH band means, only
            // for complete A6 bands at protocol epochs.
            let mut decomposition = Value::Null;
            if full_bands[b] {
                if let Some(bl) = &baseline {
                    if let Some((_, _, gpu, cpu)) = bl
                        .band_means
                        .iter()
                        .find(|x| x.0 == b && (x.1 - ep.periods).abs() < 1e-9)
                    {
                        let wh16 = runs.iter().find(|x| x.0 == "wh16").map(|x| report::band_mean_e(&x.1, &tracers, b, k));
                        let ref_unc = runs
                            .iter()
                            .skip(1)
                            .filter(|x| !x.0.starts_with("wh"))
                            .map(|x| (report::band_mean_e(&x.1, &tracers, b, k) - reference).abs())
                            .fold(0.0, f64::max);
                        decomposition = json!({
                            "gpu": gpu,
                            "cpu_wh_baseline": cpu,
                            "wh16_rerun_minus_baseline": wh16.map(|w| w - cpu),
                            "reference": reference,
                            "reference_uncertainty": ref_unc,
                            "fp_gpu_minus_cpuwh": gpu - cpu,
                            "truncation_cpuwh_minus_ref": cpu - reference,
                            "total_gpu_minus_ref": gpu - reference,
                            "attribution": report::attribute(gpu - reference, gpu - cpu, cpu - reference, ref_unc),
                            "a6_formula_gpu_vs_ref": report::a6_close(*gpu, reference),
                            "a6_formula_cpuwh_vs_ref": report::a6_close(*cpu, reference),
                        });
                    }
                }
            }
            band_rows.push(json!({
                "band": b,
                "complete_band": full_bands[b],
                "mean_e": means,
                "diff_vs_primary": diffs,
                "megno_classes": classes,
                "megno_mean_y": report::summary(megno),
                "amp_a": report::summary(amp),
                "pointwise_sensitive": sensitive,
                "decomposition": decomposition,
            }));
        }
        let all_diffs: serde_json::Map<String, Value> = runs
            .iter()
            .skip(1)
            .map(|(label, r)| (label.clone(), report::diff_json(report::diff(r, &primary.1, &tracers, None, k))))
            .collect();
        // A6 formulas, thresholds unchanged, applied with the independent
        // reference in place of CPU WH. Reported, not a gate of this study.
        let a6_bands = ["3:2", "4:3", "control"];
        let a6_complete = a6_bands.iter().all(|b| full_bands.get(b).copied().unwrap_or(false));
        let mut a6 = serde_json::Map::new();
        if a6_complete {
            for (label, r) in runs.iter().skip(1) {
                let mut all = Vec::new();
                let mut suitable = Vec::new();
                for ((x, y), t) in r.iter().zip(&primary.1).zip(&tracers) {
                    if !a6_bands.contains(&t.band) {
                        continue;
                    }
                    let d = ((x.samples[k].el.a - y.samples[k].el.a) / y.samples[k].el.a).abs();
                    all.push(d);
                    if y.samples[k].amp_a < report::SENSITIVE_AMP {
                        suitable.push(d);
                    }
                }
                let bands_ok = a6_bands.iter().all(|b| {
                    report::a6_close(report::band_mean_e(r, &tracers, b, k), report::band_mean_e(&primary.1, &tracers, b, k))
                });
                let p99 = report::quantile(&mut all.clone(), 0.99);
                a6.insert(label.clone(), json!({
                    "per_tracer_da_rel_p99": p99,
                    "per_tracer_pass": p99 < 1e-4,
                    "per_tracer_da_rel_p99_pointwise_suitable_only": report::quantile(&mut suitable.clone(), 0.99),
                    "n_suitable": suitable.len(),
                    "band_means_pass": bands_ok,
                }));
            }
            if let Some(bl) = &baseline {
                if let Some((_, p)) = bl.subset_a_rel_p99.iter().find(|x| (x.0 - ep.periods).abs() < 1e-9) {
                    a6.insert("baseline_gpu_vs_cpuwh_da_rel_p99".into(), json!(p));
                }
            }
        }
        per_epoch.push(json!({"epoch": report::epoch_json(ep), "bands": band_rows, "all_tracers": all_diffs, "a6_formula_vs_reference": a6}));
    }

    // Per-tracer table (final epoch) for sensitivity inspection.
    let k_last = epochs.len() - 1;
    let tracer_rows: Vec<Value> = tracers
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let mut row = json!({"slot": t.slot, "band": t.band, "r0": t.r0});
            let o = row.as_object_mut().unwrap();
            for (label, r) in &runs {
                let s = r[i].samples[k_last];
                o.insert(label.clone(), json!({"a": s.el.a, "e": s.el.e, "lambda": s.el.lambda, "megno": s.megno, "ftle": s.ftle, "amp_a": s.amp_a, "r_planet_centred": s.r, "v_planet_centred": s.v}));
            }
            row
        })
        .collect();

    let doc = json!({
        "metadata": metadata(args, threads),
        "epochs": epochs.iter().map(report::epoch_json).collect::<Vec<_>>(),
        "primary": primary.0,
        "costs": costs,
        "per_epoch": per_epoch,
        "tracers_final_epoch": tracer_rows,
    });
    write_out(&out, "compare.json", &serde_json::to_string_pretty(&doc).unwrap());

    // Human-readable summary.
    let _ = writeln!(md, "## Cost\n\n| method | thread s | wall s | steps/inner orbit | evals/step | rejected | extra | thread-h extrapolated to 304 tracers × 8000.29 periods |\n|---|---:|---:|---:|---:|---:|---:|---:|");
    for c in &costs {
        let f = |k: &str| c[k].as_f64().map(|x| format!("{x:.3}")).unwrap_or("—".into());
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} | {} | {} | {} |",
            c["method"].as_str().unwrap(), f("thread_seconds"), f("wall_seconds"), f("steps_per_inner_orbit"),
            f("evals_per_step"), c["rejected"], c["extra_counter"], f("extrapolated_thread_hours_full")
        );
    }
    for pe in doc["per_epoch"].as_array().unwrap() {
        let _ = writeln!(md, "\n## t = {} moon periods\n", pe["epoch"]["periods"]);
        let _ = writeln!(md, "| band | run | mean e | p50 \\|Δa\\|/a vs primary | p99 \\|Δa\\|/a | p99 \\|Δe\\| | p50 \\|Δλ\\| rad | p99 \\|Δλ\\| rad |\n|---|---|---:|---:|---:|---:|---:|---:|");
        for br in pe["bands"].as_array().unwrap() {
            let b = br["band"].as_str().unwrap();
            for (label, mean) in br["mean_e"].as_object().unwrap() {
                let d = &br["diff_vs_primary"][label];
                let g = |a: &str, q: &str| d[a][q].as_f64().map(|x| format!("{x:.2e}")).unwrap_or("—".into());
                let _ = writeln!(
                    md,
                    "| {b} | {label} | {:.6e} | {} | {} | {} | {} | {} |",
                    mean.as_f64().unwrap(), g("da_rel", "p50"), g("da_rel", "p99"), g("de", "p99"), g("dlambda_rad", "p50"), g("dlambda_rad", "p99")
                );
            }
            let _ = writeln!(md, "| {b} | MEGNO ⟨Y⟩ (primary) | p50 {:.2}, p99 {:.2}, max {:.2} | classes {} | a-sensitivity p50 {:.1e}, max {:.1e} | pointwise-sensitive {} | | |",
                br["megno_mean_y"]["p50"].as_f64().unwrap_or(f64::NAN),
                br["megno_mean_y"]["p99"].as_f64().unwrap_or(f64::NAN),
                br["megno_mean_y"]["max"].as_f64().unwrap_or(f64::NAN),
                br["megno_classes"],
                br["amp_a"]["p50"].as_f64().unwrap_or(f64::NAN),
                br["amp_a"]["max"].as_f64().unwrap_or(f64::NAN),
                br["pointwise_sensitive"]);
            if !br["decomposition"].is_null() {
                let d = &br["decomposition"];
                let _ = writeln!(md, "| {b} | decomposition | GPU−ref {:.2e} = fp (GPU−CPU WH) {:.2e} + truncation (CPU WH−ref) {:.2e}; ref uncertainty {:.2e}; WH16 rerun − baseline {} | attribution: {} | A6 formula GPU vs ref: {} | | |",
                    d["total_gpu_minus_ref"].as_f64().unwrap(), d["fp_gpu_minus_cpuwh"].as_f64().unwrap(),
                    d["truncation_cpuwh_minus_ref"].as_f64().unwrap(), d["reference_uncertainty"].as_f64().unwrap(),
                    d["wh16_rerun_minus_baseline"], d["attribution"].as_str().unwrap_or("?"), d["a6_formula_gpu_vs_ref"]);
            }
        }
    }
    for pe in doc["per_epoch"].as_array().unwrap() {
        let a6 = &pe["a6_formula_vs_reference"];
        if a6.as_object().is_some_and(|o| !o.is_empty()) {
            let _ = writeln!(md, "\nA6 formulas against the independent reference at t = {} (reported only): {}", pe["epoch"]["periods"], a6);
        }
    }
    write_out(&out, "compare.md", &md);
}

/// WH16 band means on the complete A6 subset against the committed baseline
/// (setup identity: same fixture, subset, Δt and epochs). No reference run.
fn setup_check(args: &[String], threads: usize) {
    let until: f64 = arg(args, "--until").map(|s| s.parse().unwrap()).unwrap_or(500.0);
    let setup = lane::setup();
    let tracers: Vec<Tracer> = setup.tracers.iter().filter(|t| t.band != "2:1").cloned().collect();
    let epochs: Vec<Epoch> = setup.epochs.iter().copied().filter(|e| e.periods <= until).collect();
    let (runs, wall) = lane::wh_all(&setup, &tracers, 1, &epochs, threads);
    let bl = report::read_baseline(&repo_root().join("baselines/phase2b-lanes.json")).expect("baseline");
    let mut worst = 0.0f64;
    for (k, ep) in epochs.iter().enumerate() {
        for b in ["3:2", "4:3", "control"] {
            let mine = report::band_mean_e(&runs, &tracers, b, k);
            let base = bl.band_means.iter().find(|x| x.0 == b && (x.1 - ep.periods).abs() < 1e-9).unwrap().3;
            let rel = ((mine - base) / base).abs();
            worst = worst.max(rel);
            println!("t={} {b}: rerun {mine:.17e} baseline {base:.17e} rel {rel:.2e}", ep.periods);
        }
    }
    println!("tracers {} wall {wall:.2}s worst relative difference {worst:.2e}", tracers.len());
}
