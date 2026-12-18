//! Baseline schema, Markdown summary and baseline comparison.

use crate::metadata::Metadata;
use cosmos_reference::experiments::{RingConvergence, SnapshotMetrics};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt::Write;

#[derive(Serialize, Deserialize)]
pub struct Baseline {
    pub schema: String,
    pub metadata: Metadata,
    pub config: Config,
    pub accuracy_wall_s: f64,
    pub accuracy: Accuracy,
    pub throughput: Throughput,
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub struct Config {
    pub units: String,
    pub integrator: String,
    pub binary_steps_per_period: Vec<u64>,
    pub binary_periods: u64,
    pub eccentricity: f64,
    pub plummer_n: usize,
    pub plummer_seed: u64,
    pub plummer_softening_eps: f64,
    pub ring_tracers: usize,
    pub ring_seed: u64,
    pub ring_periods: u64,
    pub ring_steps_per_period: Vec<u64>,
    pub ring_rk4_steps_per_period: u64,
}

impl Config {
    pub fn current() -> Self {
        use crate::*;
        Config {
            units: cosmos_core::Units::NBody.label().into(),
            integrator: "leapfrog-kdk fixed-step f64".into(),
            binary_steps_per_period: SWEEP.to_vec(),
            binary_periods: PERIODS,
            eccentricity: ECCENTRICITY,
            plummer_n: PLUMMER_N,
            plummer_seed: PLUMMER_SEED,
            plummer_softening_eps: PLUMMER_EPS,
            ring_tracers: RING_TRACERS,
            ring_seed: RING_SEED,
            ring_periods: RING_PERIODS,
            ring_steps_per_period: RING_SWEEP.to_vec(),
            ring_rk4_steps_per_period: RING_RK4_SPP,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Accuracy {
    pub circular_binary: Vec<BinaryRow>,
    pub eccentric_binary: EccentricSweep,
    pub plummer_snapshot: Snapshot,
    pub ring_vs_rk4: Ring,
    pub gates: Vec<Gate>,
}

#[derive(Serialize, Deserialize)]
pub struct BinaryRow {
    pub steps_per_period: u64,
    pub periods: u64,
    pub dt: f64,
    pub max_pos_err: f64,
    pub max_phase_err: f64,
    pub peak_rel_energy_err: f64,
    pub peak_rel_lz_err: f64,
    pub max_com_drift: f64,
    pub all_finite: bool,
    pub pos_err_ratio_vs_prev: Option<f64>,
}

#[derive(Serialize, Deserialize)]
pub struct EccentricSweep {
    pub e: f64,
    pub rows: Vec<BinaryRow>,
}

#[derive(Serialize, Deserialize)]
pub struct Snapshot {
    pub n: usize,
    pub seed: u64,
    pub softening_eps: f64,
    /// Hex string so JSON readers without 64-bit integers keep every bit.
    pub state_hash: String,
    pub energy: f64,
    pub virial_ratio: f64,
    pub max_order_rel_diff: f64,
    pub net_force_residual_pairwise: f64,
    pub net_force_residual_reverse: f64,
}

impl From<SnapshotMetrics> for Snapshot {
    fn from(m: SnapshotMetrics) -> Self {
        Snapshot {
            n: m.n,
            seed: m.seed,
            softening_eps: m.softening_eps,
            state_hash: format!("{:016x}", m.state_hash),
            energy: m.energy,
            virial_ratio: m.virial_ratio,
            max_order_rel_diff: m.max_order_rel_diff,
            net_force_residual_pairwise: m.net_force_residual_pairwise,
            net_force_residual_reverse: m.net_force_residual_reverse,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Ring {
    pub n_tracers: usize,
    pub seed: u64,
    pub periods: u64,
    pub rk4_steps_per_period: u64,
    pub rk4_self_rel_diff: f64,
    pub rows: Vec<RingRow>,
}

#[derive(Serialize, Deserialize)]
pub struct RingRow {
    pub steps_per_period: u64,
    pub max_tracer_rel_err: f64,
    pub p99_tracer_rel_err: f64,
    pub moon_err: f64,
}

impl From<RingConvergence> for Ring {
    fn from(r: RingConvergence) -> Self {
        Ring {
            n_tracers: r.n_tracers,
            seed: r.seed,
            periods: r.periods,
            rk4_steps_per_period: r.rk4_steps_per_period,
            rk4_self_rel_diff: r.rk4_self_rel_diff,
            rows: r
                .rows
                .into_iter()
                .map(|x| RingRow {
                    steps_per_period: x.steps_per_period,
                    max_tracer_rel_err: x.max_tracer_rel_err,
                    p99_tracer_rel_err: x.p99_tracer_rel_err,
                    moon_err: x.moon_err,
                })
                .collect(),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Gate {
    pub name: String,
    pub pass: bool,
    pub detail: String,
}

impl Gate {
    pub fn new(name: String, pass: bool, detail: String) -> Self {
        Gate { name, pass, detail }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Throughput {
    pub note: String,
    pub direct_force: Vec<DirectForceTiming>,
    pub leapfrog_tracers: Vec<TracerTiming>,
}

#[derive(Serialize, Deserialize)]
pub struct DirectForceTiming {
    pub n: usize,
    pub evals_per_sample: usize,
    pub median_ms_per_eval: f64,
    pub ns_per_pair: f64,
    pub samples_s: Vec<f64>,
}

#[derive(Serialize, Deserialize)]
pub struct TracerTiming {
    pub n_tracers: usize,
    pub n_massive: usize,
    pub steps_per_inner_period: u64,
    pub median_ms_per_step: f64,
    pub ns_per_tracer_step: f64,
    pub tracer_force_only_ms: f64,
    pub moon_periods_per_wall_second: f64,
    pub samples_s: Vec<f64>,
}

fn ratio(r: Option<f64>) -> String {
    r.map(|x| format!("{x:.3}")).unwrap_or_else(|| "–".into())
}

fn binary_table(out: &mut String, rows: &[BinaryRow]) {
    out.push_str(
        "| Steps/period | Max pos err | Ratio | Max phase err (rad) | Peak rel ΔE | Peak rel ΔLz | Max COM drift |\n\
         |---:|---:|---:|---:|---:|---:|---:|\n",
    );
    for r in rows {
        let _ = writeln!(
            out,
            "| {} | {:.6e} | {} | {:.3e} | {:.4e} | {:.1e} | {:.1e} |",
            r.steps_per_period,
            r.max_pos_err,
            ratio(r.pos_err_ratio_vs_prev),
            r.max_phase_err,
            r.peak_rel_energy_err,
            r.peak_rel_lz_err,
            r.max_com_drift
        );
    }
}

pub fn markdown(b: &Baseline) -> String {
    let mut o = String::new();
    let m = &b.metadata;
    let _ = writeln!(o, "# Cosmos Engine Phase 0A baseline\n");
    let _ = writeln!(
        o,
        "commit `{}`{} · {} · {} · CPU {} ({} threads) · GPU {} · {}\n",
        m.git_commit,
        if m.git_dirty { " (dirty)" } else { "" },
        m.rustc,
        m.build_profile,
        m.cpu,
        m.logical_cpus,
        m.gpu,
        m.os
    );
    let a = &b.accuracy;
    let _ = writeln!(
        o,
        "## Circular binary, {} periods\n",
        a.circular_binary[0].periods
    );
    binary_table(&mut o, &a.circular_binary);
    let _ = writeln!(
        o,
        "\n## Eccentric binary e = {}, vs analytic Kepler, {} periods\n",
        a.eccentric_binary.e, a.eccentric_binary.rows[0].periods
    );
    binary_table(&mut o, &a.eccentric_binary.rows);

    let s = &a.plummer_snapshot;
    let _ = writeln!(
        o,
        "\n## Plummer force snapshot\n\nN = {}, seed {}, ε = {}, IC hash `{}`  \n\
         E = {:.6}, 2K/|W| = {:.4}  \n\
         max |a_pair − a_reverse| / |a| = {:.2e}  \n\
         net force residual: pairwise {:.2e}, reverse-gather {:.2e}",
        s.n,
        s.seed,
        s.softening_eps,
        s.state_hash,
        s.energy,
        s.virial_ratio,
        s.max_order_rel_diff,
        s.net_force_residual_pairwise,
        s.net_force_residual_reverse
    );

    let r = &a.ring_vs_rk4;
    let _ = writeln!(
        o,
        "\n## Ring fixture vs RK4, {} tracers, {} inner periods\n\n\
         RK4 at {} steps/period, self-difference vs 2× steps: {:.2e} (relative to r₀)\n\n\
         | Steps/inner period | Max tracer err / r₀ | p99 tracer err / r₀ | Moon err |\n|---:|---:|---:|---:|",
        r.n_tracers, r.periods, r.rk4_steps_per_period, r.rk4_self_rel_diff
    );
    for x in &r.rows {
        let _ = writeln!(
            o,
            "| {} | {:.4e} | {:.4e} | {:.3e} |",
            x.steps_per_period, x.max_tracer_rel_err, x.p99_tracer_rel_err, x.moon_err
        );
    }

    let _ = writeln!(o, "\n## Gates\n");
    for g in &a.gates {
        let _ = writeln!(
            o,
            "- {} {} — {}",
            if g.pass { "PASS" } else { "FAIL" },
            g.name,
            g.detail
        );
    }

    let t = &b.throughput;
    let _ = writeln!(
        o,
        "\n## CPU throughput (single thread)\n\n{}\n\n| N | ms / force eval | ns / pair |\n|---:|---:|---:|",
        t.note
    );
    for d in &t.direct_force {
        let _ = writeln!(
            o,
            "| {} | {:.3} | {:.2} |",
            d.n, d.median_ms_per_eval, d.ns_per_pair
        );
    }
    let _ = writeln!(
        o,
        "\n| Tracers | ms / leapfrog step | ns / tracer-step | Moon periods / wall s (128 steps/inner period) |\n|---:|---:|---:|---:|"
    );
    for x in &t.leapfrog_tracers {
        let _ = writeln!(
            o,
            "| {} | {:.2} | {:.2} | {:.4} |",
            x.n_tracers, x.median_ms_per_step, x.ns_per_tracer_step, x.moon_periods_per_wall_second
        );
    }
    o
}

/// Compare two accuracy results field by field. Integers, strings and bools
/// must match exactly; floats within `rel` relative (plus 1e-15 absolute).
/// Gate `detail` strings are skipped (formatted text); gate `pass` is compared.
pub fn compare(base: &Accuracy, now: &Accuracy, rel: f64) -> Vec<String> {
    let a = serde_json::to_value(base).expect("serialize");
    let b = serde_json::to_value(now).expect("serialize");
    let mut out = Vec::new();
    walk("accuracy", &a, &b, rel, &mut out);
    out
}

fn walk(path: &str, a: &Value, b: &Value, rel: f64, out: &mut Vec<String>) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for (k, va) in x {
                if k == "detail" {
                    continue;
                }
                match y.get(k) {
                    Some(vb) => walk(&format!("{path}.{k}"), va, vb, rel, out),
                    None => out.push(format!("{path}.{k}: missing")),
                }
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            if x.len() != y.len() {
                out.push(format!("{path}: length {} vs {}", x.len(), y.len()));
                return;
            }
            for (i, (va, vb)) in x.iter().zip(y).enumerate() {
                walk(&format!("{path}[{i}]"), va, vb, rel, out);
            }
        }
        (Value::Number(x), Value::Number(y)) => {
            if let (Some(p), Some(q)) = (x.as_u64(), y.as_u64()) {
                if p != q {
                    out.push(format!("{path}: {p} vs {q}"));
                }
            } else {
                let (p, q) = (x.as_f64().unwrap(), y.as_f64().unwrap());
                if (p - q).abs() > rel * p.abs().max(q.abs()) + 1e-15 {
                    out.push(format!("{path}: {p:e} vs {q:e}"));
                }
            }
        }
        _ => {
            if a != b {
                out.push(format!("{path}: {a} vs {b}"));
            }
        }
    }
}
