//! Comparisons, decomposition and cost accounting. Thresholds of the lane
//! protocol (A6) are applied unchanged and only reported, never re-gated.

use crate::lane::{Epoch, TracerRun, Tracer};
use crate::orbit::wrap;
use serde_json::{Value, json};

/// Order statistic with the lane code's convention: v[ceil(p n) − 1].
pub fn quantile(v: &mut [f64], p: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    v[((v.len() as f64 * p).ceil() as usize).clamp(1, v.len()) - 1]
}

pub fn bands(tracers: &[Tracer]) -> Vec<&'static str> {
    let mut b: Vec<&'static str> = Vec::new();
    for t in tracers {
        if !b.contains(&t.band) {
            b.push(t.band);
        }
    }
    b
}

pub fn band_mean_e(runs: &[TracerRun], tracers: &[Tracer], band: &str, k: usize) -> f64 {
    let v: Vec<f64> = runs
        .iter()
        .zip(tracers)
        .filter(|(_, t)| t.band == band)
        .map(|(r, _)| r.samples[k].el.e)
        .collect();
    v.iter().sum::<f64>() / v.len() as f64
}

/// Per-tracer differences between two runs at epoch k, restricted to a band
/// (or all bands when `band` is None).
pub struct Diff {
    pub da_rel: Vec<f64>,
    pub de: Vec<f64>,
    pub dlambda: Vec<f64>,
}

pub fn diff(a: &[TracerRun], b: &[TracerRun], tracers: &[Tracer], band: Option<&str>, k: usize) -> Diff {
    let mut d = Diff {
        da_rel: Vec::new(),
        de: Vec::new(),
        dlambda: Vec::new(),
    };
    for ((x, y), t) in a.iter().zip(b).zip(tracers) {
        if band.is_some_and(|bb| bb != t.band) {
            continue;
        }
        let (p, q) = (x.samples[k].el, y.samples[k].el);
        d.da_rel.push(((p.a - q.a) / q.a).abs());
        d.de.push((p.e - q.e).abs());
        d.dlambda.push(wrap(p.lambda - q.lambda).abs());
    }
    d
}

pub fn summary(mut v: Vec<f64>) -> Value {
    let n = v.len();
    let p50 = quantile(&mut v, 0.5);
    let p99 = quantile(&mut v, 0.99);
    let max = v.last().copied().unwrap_or(f64::NAN);
    json!({"n": n, "p50": p50, "p99": p99, "max": max})
}

pub fn diff_json(d: Diff) -> Value {
    json!({
        "da_rel": summary(d.da_rel),
        "de": summary(d.de),
        "dlambda_rad": summary(d.dlambda),
    })
}

/// Close in the A6 sense: |a − b| ≤ max(rel·|b|, abs).
pub fn a6_close(a: f64, b: f64) -> bool {
    (a - b).abs() <= (0.05 * b.abs()).max(2e-5)
}

/// A tracer is pointwise-sensitive at an epoch if an initial perturbation of
/// one f32 half-ulp in a unit-scale state (2⁻²⁴ ≈ 6e-8), propagated by the
/// linearised flow, would by itself move a by ≥ 10% of the A6 per-tracer
/// bound (1e-5): amp_a ≥ 1e-5 / 6e-8 ≈ 167.
pub const SENSITIVE_AMP: f64 = 1e-5 / 5.960_464_477_539_063e-8;

/// Decision rule of the protocol for one band mean at one epoch:
/// D = GPU − ref, F = GPU − CPU WH, T = CPU WH − ref, U = reference
/// uncertainty.
pub fn attribute(d: f64, f: f64, t: f64, u: f64) -> &'static str {
    if u >= 0.5 * d.abs() {
        "reference-uncertainty"
    } else if u > 0.1 * d.abs() {
        "unresolved (reference uncertainty > 10% of D)"
    } else if f.abs() >= 2.0 * t.abs() {
        "floating-point"
    } else if t.abs() >= 2.0 * f.abs() {
        "integration-truncation"
    } else {
        "mixed floating-point and truncation"
    }
}

/// MEGNO classes, fixed in the protocol.
pub fn chaos_class(mean_y: f64) -> &'static str {
    if !mean_y.is_finite() {
        "unknown"
    } else if mean_y <= 2.5 {
        "regular"
    } else if mean_y <= 5.0 {
        "ambiguous"
    } else {
        "chaotic"
    }
}

/// Cost record for one method over the sample, with a linear extrapolation
/// to `full_tracers` tracers and `full_periods` moon periods.
pub fn cost_json(
    label: &str,
    runs: &[TracerRun],
    tracers: &[Tracer],
    periods: f64,
    moon_period: f64,
    wall_total: f64,
    threads: usize,
    full_tracers: usize,
    full_periods: f64,
) -> Value {
    let cpu: f64 = runs.iter().map(|r| r.wall_s).sum();
    let steps: u64 = runs.iter().map(|r| r.steps).sum();
    let evals: u64 = runs.iter().map(|r| r.evals).sum();
    let orbits: f64 = tracers
        .iter()
        .map(|t| periods * moon_period / (std::f64::consts::TAU * t.r0.powf(1.5)))
        .sum();
    let per_tracer_period = cpu / (runs.len() as f64 * periods);
    let est_cpu = per_tracer_period * full_tracers as f64 * full_periods;
    json!({
        "method": label,
        "tracers": runs.len(),
        "periods": periods,
        "thread_seconds": cpu,
        "wall_seconds": wall_total,
        "threads": threads,
        "steps": steps,
        "force_evals": evals,
        "steps_per_inner_orbit": steps as f64 / orbits,
        "evals_per_step": evals as f64 / steps.max(1) as f64,
        "thread_seconds_per_tracer_per_period": per_tracer_period,
        "extrapolated_thread_hours_full": est_cpu / 3600.0,
        "extrapolated_wall_hours_full_at_threads": est_cpu / 3600.0 / threads as f64,
        "rejected": runs.iter().map(|r| r.rejected).sum::<u64>(),
        "extra_counter": runs.iter().map(|r| r.extra).sum::<u64>(),
        "min_dt": runs.iter().map(|r| r.min_dt).fold(f64::INFINITY, f64::min),
        "max_dt": runs.iter().map(|r| r.max_dt).fold(0.0, f64::max),
    })
}

/// GPU and CPU WH band means from the committed lane baseline.
pub struct Baseline {
    /// (band, t_periods, gpu, cpu_wh)
    pub band_means: Vec<(String, f64, f64, f64)>,
    pub subset_a_rel_p99: Vec<(f64, f64)>,
}

pub fn read_baseline(path: &std::path::Path) -> Option<Baseline> {
    let text = std::fs::read_to_string(path).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let band_means = v["band_means"]
        .as_array()?
        .iter()
        .map(|b| {
            (
                b["band"].as_str().unwrap_or("").to_string(),
                b["t_periods"].as_f64().unwrap_or(f64::NAN),
                b["gpu"].as_f64().unwrap_or(f64::NAN),
                b["cpu_wh"].as_f64().unwrap_or(f64::NAN),
            )
        })
        .collect();
    let subset_a_rel_p99 = v["subset_a_rel_p99"]
        .as_array()?
        .iter()
        .filter_map(|x| Some((x[0].as_f64()?, x[1].as_f64()?)))
        .collect();
    Some(Baseline {
        band_means,
        subset_a_rel_p99,
    })
}

pub fn epoch_json(e: &Epoch) -> Value {
    json!({"periods": e.periods, "step16": e.step16, "t": e.t})
}
