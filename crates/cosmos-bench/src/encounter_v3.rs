//! EXP-036: encounter reference revision 3
//! (docs/validation/encounter-reference-v3-protocol.md).
//!
//! ```text
//! cosmos-bench encounter --revision 3 --out-dir research/archive/EXP-036 [--no-gpu]
//! ```
//!
//! Changes against revision 2 (`encounter_v2.rs`): a Gauss–Legendre order-12
//! second method (W1), moon-relative construction of C, F and H (W2), the
//! symmetric-window deflection θ″ for F (W3) and an absorbing moon surface
//! with family H, HS and HR (W4). G, R, S and X are unchanged and checked for
//! bitwise reproduction of EXP-034 (R7″).

use crate::encounter::{
    CONTROL, SPP, WhOut, class_of, inner_period, median, par_map, run_gpu, run_wh, sci,
};
use crate::encounter_v2::{gpu_velocity_at, wh_velocity_at};
use crate::metadata::{self, Metadata};
use cosmos_gpu::GpuContext;
use cosmos_reference::encounter::{
    self as enc, Family, Fixture, GM_MOON, Method, Outcome, RefOpts, hill,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

pub(crate) const REFS3: [Method; 5] = [
    Method::Bs { tol: 1e-10 },
    Method::Bs { tol: 1e-12 },
    Method::Bs { tol: 1e-14 },
    Method::Gl { tol: 1e-13 },
    Method::Dp { tol: 1e-13 },
];
const BS12: usize = 1;
pub(crate) const BS14: usize = 2;
const GL: usize = 3;
const DP: usize = 4;
const SHADOW: Method = Method::Bs { tol: 1e-14 };
const SHADOW_EPS: f64 = 1e-10;
const SENSITIVE_A: f64 = 1e3;
const COLLISION: f64 = 1e-3; // r_H, point-mass fixtures only
const FAMILIES: [&str; 9] = ["G", "C", "F", "R", "S", "X", "H", "HS", "HR"];

#[derive(Serialize, Clone)]
pub struct Out {
    pub method: String,
    pub events: Vec<(f64, f64)>,
    pub a0: f64,
    pub e0: f64,
    pub da: f64,
    pub de: f64,
    pub jacobi_rel: Option<f64>,
    pub design_err: Option<f64>,
    pub design_err_rel: Option<f64>,
    pub pair_err: Option<f64>,
    pub failure: Option<(f64, f64)>,
    pub sample_v: Option<[f64; 2]>,
    pub window_v: Option<([f64; 2], [f64; 2])>,
    /// Absorption: (t_hit, ψ, v_hit).
    pub hit: Option<(f64, f64, f64)>,
    pub steps: u64,
    pub fevals: u64,
    pub y_end: Vec<f64>,
}

impl From<&Outcome> for Out {
    fn from(o: &Outcome) -> Self {
        Out {
            method: o.method.label(),
            events: o.events.iter().map(|e| (e.t, e.d)).collect(),
            a0: o.a0,
            e0: o.e0,
            da: o.da,
            de: o.de,
            jacobi_rel: o.jacobi_rel,
            design_err: o.design_err,
            design_err_rel: o.design_err_rel,
            pair_err: o.pair_err,
            failure: o.failure,
            sample_v: o.sample_v,
            window_v: o.window_v,
            hit: o.absorbed.map(|h| (h.t, h.psi, h.v)),
            steps: o.steps,
            fevals: o.fevals,
            y_end: o.y_end.to_vec(),
        }
    }
}

impl Out {
    pub(crate) fn d_min(&self) -> Option<f64> {
        self.events.iter().map(|e| e.1).reduce(f64::min)
    }
    fn first(&self) -> Option<f64> {
        self.events.first().map(|e| e.1)
    }
}

#[derive(Serialize, Clone)]
pub struct Fx {
    pub id: String,
    pub family: String,
    pub chaotic: bool,
    pub designed_d: Option<f64>,
    pub designed_v: Option<f64>,
    pub radius: f64,
    pub t_c: Option<f64>,
    pub duration: f64,
    /// θ″ window half-width τ (F).
    pub tau: Option<f64>,
    pub refs: Vec<Out>,
    /// θ″ per reference method (F): |φ_run − φ_control|, same method.
    pub theta2: Vec<Option<f64>>,
    /// θ′ per reference method (F, EXP-034 definition), reported only.
    pub theta1: Vec<Option<f64>>,
    pub controls: Vec<Out>,
    pub shadow: Out,
    pub amplification: Option<f64>,
    pub collisional: bool,
    pub sensitive: bool,
    /// R = 0 design-time check for absorbed H fixtures (BS 1e-14).
    pub design_check: Option<(f64, Option<f64>)>,
    pub wh: Vec<WhOut>,
    pub wh_theta2: Vec<Option<f64>>,
    pub gpu: Option<WhOut>,
    pub gpu_theta2: Option<f64>,
    pub wall_s: f64,
}

impl Fx {
    fn absorbed(&self, k: usize) -> bool {
        self.refs[k].hit.is_some()
    }
}

#[derive(Serialize)]
pub struct Criterion {
    pub id: String,
    pub family: String,
    pub pass: bool,
    pub detail: String,
}

#[derive(Serialize)]
pub struct Baseline {
    pub schema: String,
    pub metadata: Metadata,
    pub adapter: Option<String>,
    pub protocol: String,
    pub hill_radius: f64,
    pub dt16: f64,
    pub part_r: Vec<Criterion>,
    pub qualified: Vec<String>,
    pub predictions: Vec<Criterion>,
    pub part_b_absorption: Vec<Criterion>,
    pub part_s_on_baselines: Vec<Criterion>,
    pub fixtures: Vec<Fx>,
    pub deviations: Vec<String>,
}

// ----------------------------------------------------------------- helpers

fn signed_rot(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1])
}

fn ang_diff(a: f64, b: f64) -> f64 {
    let mut d = (a - b).rem_euclid(std::f64::consts::TAU);
    if d > std::f64::consts::PI {
        d = std::f64::consts::TAU - d;
    }
    d
}

fn angle(v: [f64; 2]) -> f64 {
    v[1].atan2(v[0])
}

fn within(a: f64, b: f64, rel: f64, abs: f64) -> bool {
    (a - b).abs() <= rel * b.abs() + abs
}

/// θ″ window half-width τ = min(3·d/v, 0.1) for F (W3).
pub(crate) fn tau_f(fx: &Fixture) -> Option<f64> {
    if fx.family != Family::F {
        return None;
    }
    Some((3.0 * fx.designed_d? / fx.designed_v?).min(0.1))
}

pub(crate) fn window_of(fx: &Fixture) -> Option<(f64, f64)> {
    let tau = tau_f(fx)?;
    let tc = fx.design?.0;
    Some((tc - tau, tc + tau))
}

/// EXP-034's θ′ sample time (reported only).
fn t_sample(fx: &Fixture) -> Option<f64> {
    if fx.family != Family::F {
        return None;
    }
    let (tc, _) = fx.design?;
    Some(tc + (100.0 * fx.designed_d? / fx.designed_v?).min(5.0))
}

/// Kolmogorov–Smirnov two-sample statistic and asymptotic p-value. The
/// series is not summed where it has not converged (λ < 0.3, p > 0.99999).
pub(crate) fn ks(mut a: Vec<f64>, mut b: Vec<f64>) -> (f64, f64) {
    a.sort_by(f64::total_cmp);
    b.sort_by(f64::total_cmp);
    let (n1, n2) = (a.len() as f64, b.len() as f64);
    let (mut i, mut j, mut d) = (0, 0, 0.0f64);
    while i < a.len() && j < b.len() {
        if a[i] <= b[j] {
            i += 1;
        } else {
            j += 1;
        }
        d = d.max((i as f64 / n1 - j as f64 / n2).abs());
    }
    let ne = n1 * n2 / (n1 + n2);
    let lam = (ne.sqrt() + 0.12 + 0.11 / ne.sqrt()) * d;
    if lam < 0.3 {
        return (d, 1.0);
    }
    let mut p = 0.0;
    for k in 1..=100 {
        let k = k as f64;
        p += 2.0 * (-1f64).powf(k - 1.0) * (-2.0 * k * k * lam * lam).exp();
    }
    (d, p.clamp(0.0, 1.0))
}

fn ln_fact(n: usize) -> f64 {
    (1..=n).map(|k| (k as f64).ln()).sum()
}

/// Two-sided Fisher exact test on absorbed counts: `a` of `n1` against `b`
/// of `n2`.
pub(crate) fn fisher(a: usize, n1: usize, b: usize, n2: usize) -> f64 {
    let k = a + b;
    let n = n1 + n2;
    let lp = |x: usize| {
        ln_fact(n1) - ln_fact(x) - ln_fact(n1 - x) + ln_fact(n2)
            - ln_fact(k - x)
            - ln_fact(n2 - (k - x))
            - (ln_fact(n) - ln_fact(k) - ln_fact(n - k))
    };
    let obs = lp(a);
    let lo = k.saturating_sub(n2);
    let hi = k.min(n1);
    (lo..=hi)
        .map(lp)
        .filter(|&l| l <= obs + 1e-9)
        .map(f64::exp)
        .sum::<f64>()
        .min(1.0)
}

// ---------------------------------------------------------------- criteria

/// R1″/R2″ per-fixture comparison of refs `ia` against `ib`.
fn compare(f: &Fx, ia: usize, ib: usize) -> Option<String> {
    let (a, b) = (&f.refs[ia], &f.refs[ib]);
    let mut bad = Vec::new();
    if f.sensitive {
        match (a.first(), b.first()) {
            (Some(x), Some(y)) if !within(x, y, 1e-4, 0.0) => {
                bad.push(format!("first d_min {x:.6e} vs {y:.6e}"))
            }
            (Some(_), None) | (None, Some(_)) if a.hit.is_none() && b.hit.is_none() => {
                bad.push("first event missing".into())
            }
            _ => {}
        }
        return (!bad.is_empty()).then(|| format!("{}: {}", f.id, bad.join(", ")));
    }
    if a.hit.is_some() != b.hit.is_some() {
        bad.push(format!(
            "classification {} vs {}",
            if a.hit.is_some() {
                "absorbed"
            } else {
                "survived"
            },
            if b.hit.is_some() {
                "absorbed"
            } else {
                "survived"
            }
        ));
    }
    if a.events.len() != b.events.len() {
        bad.push(format!(
            "event count {} vs {}",
            a.events.len(),
            b.events.len()
        ));
    } else {
        for (x, y) in a.events.iter().zip(&b.events) {
            if !within(x.1, y.1, 1e-4, 0.0) {
                bad.push(format!("d_min {:.6e} vs {:.6e}", x.1, y.1));
            }
        }
    }
    match (a.hit, b.hit) {
        (Some(x), Some(y)) => {
            if (x.0 - y.0).abs() > 1e-4 * f.radius / y.2 {
                bad.push(format!("t_hit {:.9e} vs {:.9e}", x.0, y.0));
            }
            if ang_diff(x.1, y.1) > 1e-4 {
                bad.push(format!("ψ {:.6e} vs {:.6e}", x.1, y.1));
            }
        }
        (None, None) => {
            if !within(a.da, b.da, 1e-3, 1e-9) {
                bad.push(format!("Δa {:.6e} vs {:.6e}", a.da, b.da));
            }
            if !within(a.de, b.de, 1e-3, 1e-8) {
                bad.push(format!("Δe {:.6e} vs {:.6e}", a.de, b.de));
            }
            if let (Some(x), Some(y)) = (f.theta2[ia], f.theta2[ib])
                && !within(x, y, 1e-3, 1e-7)
            {
                bad.push(format!("θ″ {x:.6e} vs {y:.6e}"));
            }
        }
        _ => {}
    }
    (!bad.is_empty()).then(|| format!("{}: {}", f.id, bad.join(", ")))
}

fn part_r(fixtures: &[Fx], exp034: &BTreeMap<String, serde_json::Value>) -> Vec<Criterion> {
    let rh = hill();
    let mut out = Vec::new();
    for fam in FAMILIES {
        let all: Vec<&Fx> = fixtures.iter().filter(|f| f.family == fam).collect();
        if all.is_empty() {
            continue;
        }
        let coll: Vec<&&Fx> = all.iter().filter(|f| f.collisional).collect();
        let fs: Vec<&Fx> = all.iter().copied().filter(|f| !f.collisional).collect();
        let failed: Vec<String> = fs
            .iter()
            .filter(|f| {
                f.refs
                    .iter()
                    .chain(&f.controls)
                    .chain(std::iter::once(&f.shadow))
                    .any(|r| r.failure.is_some())
            })
            .map(|f| f.id.clone())
            .collect();
        out.push(Criterion {
            id: "R0″ completion".into(),
            family: fam.into(),
            pass: failed.is_empty(),
            detail: format!(
                "{} non-collisional fixtures; {} incomplete{}; collisional (excluded, V2): {}",
                fs.len(),
                failed.len(),
                if failed.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", failed.join(", "))
                },
                if coll.is_empty() {
                    "none".into()
                } else {
                    format!("{} ({})", coll.len(), {
                        let ids: Vec<String> = coll.iter().take(8).map(|f| f.id.clone()).collect();
                        ids.join(", ")
                    })
                }
            ),
        });
        let ok: Vec<&Fx> = fs
            .iter()
            .copied()
            .filter(|f| !failed.contains(&f.id))
            .collect();
        let pointwise: Vec<&Fx> = ok.iter().copied().filter(|f| !f.chaotic).collect();
        let n_sens = pointwise.iter().filter(|f| f.sensitive).count();
        for (id, ia, ib) in [
            ("R1″ self-convergence (BS 1e-12 vs 1e-14)", BS12, BS14),
            (
                "R2″ independent agreement (GL12 1e-13 vs BS 1e-14)",
                GL,
                BS14,
            ),
        ] {
            let bad: Vec<String> = pointwise
                .iter()
                .filter_map(|f| compare(f, ia, ib))
                .collect();
            let mut detail = format!(
                "{} of {} fixtures outside the bounds ({n_sens} sensitive: first event only){}",
                bad.len(),
                pointwise.len(),
                if bad.is_empty() {
                    String::new()
                } else {
                    format!(
                        ": {}",
                        bad.iter().take(5).cloned().collect::<Vec<_>>().join("; ")
                    )
                }
            );
            let mut pass = bad.is_empty();
            if ia == GL {
                let dist: Vec<&Fx> = ok
                    .iter()
                    .copied()
                    .filter(|f| f.sensitive || f.chaotic)
                    .collect();
                if dist.len() >= 8 {
                    let surv = |k: usize| -> Vec<f64> {
                        dist.iter()
                            .filter(|f| !f.absorbed(k))
                            .map(|f| f.refs[k].da)
                            .collect()
                    };
                    let (sa, sb) = (surv(GL), surv(BS14));
                    if sa.len() >= 2 && sb.len() >= 2 {
                        let (d, p) = ks(sa.clone(), sb.clone());
                        pass &= p >= 0.01;
                        let _ = write!(
                            detail,
                            "; survivors' Δa over {} / {} sensitive or chaotic fixtures: KS D = {d:.3}, p = {p:.3} (≥ 0.01)",
                            sa.len(),
                            sb.len()
                        );
                    }
                    if fam.starts_with('H') {
                        let na = dist.iter().filter(|f| f.absorbed(GL)).count();
                        let nb = dist.iter().filter(|f| f.absorbed(BS14)).count();
                        let p = fisher(na, dist.len(), nb, dist.len());
                        pass &= p >= 0.01;
                        let _ = write!(
                            detail,
                            "; absorbed {na} vs {nb} of {}: Fisher p = {p:.3} (≥ 0.01)",
                            dist.len()
                        );
                    }
                }
            }
            out.push(Criterion {
                id: id.into(),
                family: fam.into(),
                pass,
                detail,
            });
        }
        let circ: Vec<&Fx> = ok
            .iter()
            .copied()
            .filter(|f| f.refs[BS14].jacobi_rel.is_some() && !f.absorbed(BS14))
            .collect();
        if !circ.is_empty() {
            let (worst, wid) = circ
                .iter()
                .map(|f| (f.refs[BS14].jacobi_rel.unwrap(), f.id.clone()))
                .fold((0.0, String::new()), |m, x| if x.0 > m.0 { x } else { m });
            let pmax = circ
                .iter()
                .map(|f| f.refs[BS14].pair_err.unwrap())
                .fold(0.0, f64::max);
            out.push(Criterion {
                id: "R3″ invariants".into(),
                family: fam.into(),
                pass: worst <= 1e-8 && pmax <= 1e-10,
                detail: format!(
                    "worst Jacobi drift {worst:.1e} ({wid}) over {} survivors (≤ 1e-8); pair separation error {pmax:.1e} (≤ 1e-10)",
                    circ.len()
                ),
            });
        }
        if fam == "F" {
            let mut worst = 0.0f64;
            let mut d = String::new();
            for f in ok
                .iter()
                .filter(|f| f.designed_d.unwrap() <= 0.5 * rh + 1e-15)
            {
                let th = enc::two_body_window_rotation(
                    f.designed_d.unwrap(),
                    f.designed_v.unwrap(),
                    f.tau.unwrap(),
                );
                let m = f.theta2[BS14].unwrap();
                let r = m / th - 1.0;
                worst = worst.max(r.abs());
                let _ = write!(d, "{}: θ″ {m:.5e} vs {th:.5e} ({:+.2}%); ", f.id, 100.0 * r);
            }
            out.push(Criterion {
                id: "R4″ analytic (two-body window rotation, d ≤ 0.5 r_H)".into(),
                family: fam.into(),
                pass: worst <= 0.10,
                detail: format!("worst {:.2}%; {d}", 100.0 * worst),
            });
        }
        if fam == "G" {
            let mut worst = 0.0f64;
            let mut d = String::new();
            for f in ok.iter().filter(|f| f.id.ends_with("6.0")) {
                let th = enc::hill_delta_e(f.refs[BS14].a0 - 1.0);
                let r = f.refs[BS14].de.abs() / th - 1.0;
                worst = worst.max(r.abs());
                let _ = write!(
                    d,
                    "{}: |Δe| {:.3e} vs {th:.3e} ({:+.1}%); ",
                    f.id,
                    f.refs[BS14].de.abs(),
                    100.0 * r
                );
            }
            out.push(Criterion {
                id: "R4″ analytic (Hill, |b| = 6)".into(),
                family: fam.into(),
                pass: worst <= 0.20,
                detail: d,
            });
        }
        if fam == "H" {
            let mut bad = Vec::new();
            let mut worst_t = 0.0f64;
            let mut n_t = 0;
            for f in &ok {
                let tc = f.t_c.unwrap();
                let neg = f.id.contains("δ=-");
                let hit = f.refs[BS14].hit;
                match (neg, hit) {
                    (true, Some(h)) if h.0 <= tc => {}
                    (true, _) => bad.push(format!("{} not absorbed by t_c", f.id)),
                    (false, Some(h)) if h.0 <= tc => {
                        bad.push(format!("{} absorbed at {:.4} before t_c", f.id, h.0))
                    }
                    (false, _) => {}
                }
                if let (true, Some(h)) = (f.id.starts_with("H R=0.05"), hit)
                    && neg
                {
                    let t2 = enc::two_body_time_to_periapse(
                        f.designed_d.unwrap(),
                        f.designed_v.unwrap(),
                        f.radius,
                    );
                    let r = ((tc - h.0) / t2 - 1.0).abs();
                    worst_t = worst_t.max(r);
                    n_t += 1;
                    if r > 0.01 {
                        bad.push(format!(
                            "{} t_c − t_hit off two-body by {:.2}%",
                            f.id,
                            100.0 * r
                        ));
                    }
                }
            }
            out.push(Criterion {
                id: "R4″ analytic (absorption by design; R = 0.05 r_H timing)".into(),
                family: fam.into(),
                pass: bad.is_empty(),
                detail: format!(
                    "{} classification or timing failures; worst timing error {:.3}% over {n_t} absorbed R = 0.05 r_H fixtures (≤ 1%){}",
                    bad.len(),
                    100.0 * worst_t,
                    if bad.is_empty() {
                        String::new()
                    } else {
                        format!(": {}", bad.join("; "))
                    }
                ),
            });
        }
        if fam == "C" || fam == "F" || fam == "H" {
            let errs: Vec<(f64, Option<f64>)> = ok
                .iter()
                .map(|f| {
                    f.design_check.unwrap_or_else(|| {
                        (
                            f.refs[BS14].design_err.unwrap_or(f64::INFINITY),
                            f.refs[BS14].design_err_rel,
                        )
                    })
                })
                .collect();
            let m = errs.iter().map(|e| e.0).fold(0.0, f64::max);
            let mr = errs.iter().filter_map(|e| e.1).fold(0.0, f64::max);
            out.push(Criterion {
                id: "R5″ fixture construction".into(),
                family: fam.into(),
                pass: m <= 1e-9,
                detail: format!(
                    "max relative error at t_c {m:.1e} (≤ 1e-9); moon-relative norm (diagnostic) {mr:.1e}"
                ),
            });
        }
        let m = ok
            .iter()
            .map(|f| f.controls[0].da.abs().max(f.controls[0].de.abs()))
            .fold(0.0, f64::max);
        out.push(Criterion {
            id: "R6″ controls".into(),
            family: fam.into(),
            pass: m <= 1e-10,
            detail: format!("massless point moon: max |Δa|, |Δe| {m:.1e} (≤ 1e-10)"),
        });
        if ["G", "R", "S", "X"].contains(&fam) {
            let mut same = 0;
            let mut diff = Vec::new();
            for f in &all {
                let Some(old) = exp034.get(&f.id) else {
                    diff.push(format!("{} missing in EXP-034", f.id));
                    continue;
                };
                let b = &f.refs[BS14];
                let ev: Vec<(f64, f64)> = serde_json::from_value(old["events"].clone()).unwrap();
                let ok = ev == b.events
                    && old["da"].as_f64() == Some(b.da)
                    && old["de"].as_f64() == Some(b.de)
                    && old["jacobi_rel"].as_f64() == b.jacobi_rel;
                if ok {
                    same += 1;
                } else {
                    diff.push(f.id.clone());
                }
            }
            out.push(Criterion {
                id: "R7″ reproducibility (BS 1e-14 vs EXP-034, bitwise)".into(),
                family: fam.into(),
                pass: diff.is_empty(),
                detail: format!(
                    "{same} of {} identical{}",
                    all.len(),
                    if diff.is_empty() {
                        String::new()
                    } else {
                        format!(
                            "; differ: {}",
                            diff.iter().take(5).cloned().collect::<Vec<_>>().join(", ")
                        )
                    }
                ),
            });
        }
    }
    out
}

/// Families whose R0″–R6″ all pass.
fn qualified(pr: &[Criterion]) -> Vec<String> {
    FAMILIES
        .iter()
        .filter(|fam| {
            pr.iter()
                .filter(|c| c.family == **fam && !c.id.starts_with("R7"))
                .all(|c| c.pass)
        })
        .map(|s| s.to_string())
        .collect()
}

fn predictions(fixtures: &[Fx], pr: &[Criterion], q: &[String]) -> Vec<Criterion> {
    let mut out = Vec::new();
    let pass_of = |fam: &str, id: &str| {
        pr.iter()
            .find(|c| c.family == fam && c.id.starts_with(id))
            .map(|c| c.pass)
    };
    let c_ns: Vec<&Fx> = fixtures
        .iter()
        .filter(|f| f.family == "C" && !f.collisional && !f.sensitive)
        .collect();
    let gl_worst = c_ns
        .iter()
        .map(|f| (f.refs[GL].da - f.refs[BS14].da).abs())
        .fold(0.0, f64::max);
    let r5 = fixtures
        .iter()
        .filter(|f| f.family == "C")
        .map(|f| f.refs[BS14].design_err.unwrap_or(f64::INFINITY))
        .fold(0.0, f64::max);
    out.push(Criterion {
        id: "U1".into(),
        family: "C".into(),
        pass: q.iter().any(|x| x == "C") && gl_worst <= 1e-11 && r5 <= 1e-11,
        detail: format!(
            "C qualified: {}; worst |Δa_GL − Δa_BS14| over {} non-sensitive fixtures {gl_worst:.1e} (≤ 1e-11); worst design error {r5:.1e} (≤ 1e-11)",
            q.iter().any(|x| x == "C"),
            c_ns.len()
        ),
    });
    let worst_f = pr
        .iter()
        .find(|c| c.family == "F" && c.id.starts_with("R4″"))
        .and_then(|c| {
            c.detail
                .strip_prefix("worst ")
                .and_then(|s| s.split('%').next())
                .and_then(|s| s.parse::<f64>().ok())
        })
        .unwrap_or(f64::INFINITY);
    out.push(Criterion {
        id: "U2".into(),
        family: "F".into(),
        pass: q.iter().any(|x| x == "F") && worst_f < 5.0,
        detail: format!(
            "F qualified: {}; worst R4″ discrepancy {worst_f:.2}% (< 5%)",
            q.iter().any(|x| x == "F")
        ),
    });
    let u3: Vec<String> = ["G", "R", "S", "X"]
        .iter()
        .map(|fam| {
            format!(
                "{fam}: R0″–R6″ {}, R7″ {}",
                if q.iter().any(|x| x == fam) {
                    "pass"
                } else {
                    "FAIL"
                },
                match pass_of(fam, "R7") {
                    Some(true) => "bitwise",
                    _ => "DIFFERS",
                }
            )
        })
        .collect();
    out.push(Criterion {
        id: "U3".into(),
        family: "G, R, S, X".into(),
        pass: ["G", "R", "S", "X"]
            .iter()
            .all(|fam| q.iter().any(|x| x == fam) && pass_of(fam, "R7") == Some(true)),
        detail: format!(
            "{} (R counts the horseshoes; the chaotic ensemble is a distribution)",
            u3.join("; ")
        ),
    });
    let h_ok = ["H", "HS", "HR"]
        .iter()
        .all(|fam| q.iter().any(|x| x == fam));
    out.push(Criterion {
        id: "U4".into(),
        family: "H, HS, HR".into(),
        pass: h_ok && pass_of("H", "R4″") == Some(true),
        detail: format!(
            "qualified: {}; designed classification (R4″): {}",
            ["H", "HS", "HR"]
                .iter()
                .map(|fam| format!(
                    "{fam} {}",
                    if q.iter().any(|x| x == fam) {
                        "yes"
                    } else {
                        "no"
                    }
                ))
                .collect::<Vec<_>>()
                .join(", "),
            match pass_of("H", "R4″") {
                Some(true) => "as designed",
                _ => "NOT as designed",
            }
        ),
    });
    let dp_bad: Vec<String> = c_ns
        .iter()
        .filter(|f| !within(f.refs[DP].da, f.refs[BS14].da, 1e-3, 1e-9))
        .map(|f| format!("{} ({:.1e})", f.id, (f.refs[DP].da - f.refs[BS14].da).abs()))
        .collect();
    out.push(Criterion {
        id: "U5".into(),
        family: "C".into(),
        pass: !dp_bad.is_empty(),
        detail: format!(
            "DP5 1e-13 outside the 1e-9 Δa floor on {} of {} non-sensitive C fixtures{}",
            dp_bad.len(),
            c_ns.len(),
            if dp_bad.is_empty() {
                String::new()
            } else {
                format!(": {}", dp_bad.join(", "))
            }
        ),
    });
    out
}

/// Part B for H: how often each path's endpoint closest-approach estimate
/// falls below R, against reference absorptions (non-sensitive fixtures).
fn part_b_absorption(fixtures: &[Fx]) -> Vec<Criterion> {
    let mut out = Vec::new();
    for fam in ["H", "HS"] {
        let fs: Vec<&Fx> = fixtures
            .iter()
            .filter(|f| f.family == fam && !f.sensitive)
            .collect();
        if fs.is_empty() {
            continue;
        }
        let n_m = fs[0].wh.len();
        for k in 0..=n_m {
            let rows: Vec<(&WhOut, &Fx)> = fs
                .iter()
                .filter_map(|f| {
                    if k < n_m {
                        Some((&f.wh[k], *f))
                    } else {
                        f.gpu.as_ref().map(|g| (g, *f))
                    }
                })
                .collect();
            if rows.is_empty() {
                continue;
            }
            let (mut hit, mut miss, mut false_abs, mut n_abs) = (0, 0, 0, 0);
            for (w, f) in &rows {
                let est = w.d_min_est.is_some_and(|d| d < f.radius) || w.failed;
                let truth = f.absorbed(BS14);
                n_abs += truth as usize;
                match (truth, est) {
                    (true, true) => hit += 1,
                    (true, false) => miss += 1,
                    (false, true) => false_abs += 1,
                    _ => {}
                }
            }
            out.push(Criterion {
                id: format!("B-H {}", rows[0].0.label),
                family: fam.into(),
                pass: miss == 0 && false_abs == 0,
                detail: format!(
                    "{} fixtures, {n_abs} absorbed in the reference: detected {hit}, missed {miss}, false absorptions {false_abs}",
                    rows.len()
                ),
            });
        }
    }
    out
}

/// Amended S1/S2 (S2 for F uses θ″) for one measurement; S2 None when
/// sensitive or absorbed.
fn s12(w: &WhOut, theta2: Option<f64>, f: &Fx) -> (bool, Option<bool>) {
    let r = &f.refs[BS14];
    if w.failed {
        return (false, Some(false));
    }
    let s1 = if f.sensitive {
        match (w.events.first().map(|e| e.1).or(w.d_min_est), r.first()) {
            (_, None) => true,
            (Some(a), Some(b)) => (a - b).abs() / b <= 1e-3,
            (None, Some(_)) => false,
        }
    } else {
        match (w.d_min_est, r.d_min()) {
            (_, None) => true,
            (Some(a), Some(b)) => (a - b).abs() / b <= 1e-3,
            (None, Some(_)) => false,
        }
    };
    if f.sensitive || r.hit.is_some() {
        return (s1, None);
    }
    let s2 = if f.family == "F" {
        match (theta2, f.theta2[BS14]) {
            (Some(x), Some(y)) => (x - y).abs() <= 1e-2 * y + 1e-6,
            _ => false,
        }
    } else {
        within(w.da, r.da, 1e-2, 1e-8) && within(w.de, r.de, 1e-2, 1e-7)
    };
    (s1, Some(s2))
}

fn part_s(fixtures: &[Fx]) -> Vec<Criterion> {
    let mut out = Vec::new();
    let q: Vec<&Fx> = fixtures
        .iter()
        .filter(|f| !f.collisional && !f.chaotic && !f.wh.is_empty())
        .collect();
    if q.is_empty() {
        return out;
    }
    let n_m = q[0].wh.len();
    for k in 0..=n_m {
        for fam in ["C", "F", "H", "HS"] {
            let fs: Vec<&&Fx> = q.iter().filter(|f| f.family == fam).collect();
            let rows: Vec<(&WhOut, Option<f64>, &Fx)> = fs
                .iter()
                .filter_map(|f| {
                    if k < n_m {
                        Some((&f.wh[k], f.wh_theta2[k], **f))
                    } else {
                        f.gpu.as_ref().map(|g| (g, f.gpu_theta2, **f))
                    }
                })
                .collect();
            if rows.is_empty() || (fam == "HS" && k != 0 && k < n_m) {
                continue;
            }
            let label = rows[0].0.label.clone();
            let (mut s1, mut s2, mut s2n, mut fails, mut flags, mut ev) = (0, 0, 0, 0, 0, 0);
            for (w, th, f) in &rows {
                let (a, b) = s12(w, *th, f);
                s1 += a as usize;
                if let Some(b) = b {
                    s2n += 1;
                    s2 += b as usize;
                }
                fails += w.failed as usize;
                if f.refs[BS14].d_min().is_some() || f.refs[BS14].hit.is_some() {
                    ev += 1;
                    flags += w.flagged as usize;
                }
            }
            out.push(Criterion {
                id: format!("S1/S2/S6/S8 {label}"),
                family: fam.into(),
                pass: s1 == rows.len() && s2 == s2n && flags == ev && fails == 0,
                detail: format!(
                    "S1 {s1}/{}, S2 {s2}/{s2n} (sensitive and absorbed excluded), flagged {flags}/{ev} events, failures {fails}",
                    rows.len()
                ),
            });
        }
    }
    out
}

// --------------------------------------------------------------------- run

fn load_exp034() -> BTreeMap<String, serde_json::Value> {
    let p = "research/archive/EXP-034/baseline.json";
    let Ok(text) = std::fs::read_to_string(p) else {
        eprintln!("warning: {p} not found; R7″ cannot be scored");
        return BTreeMap::new();
    };
    let v: serde_json::Value = serde_json::from_str(&text).expect("EXP-034 json");
    v["fixtures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["id"].as_str().unwrap().to_string(), f["refs"][2].clone()))
        .collect()
}

/// Reference outcomes for one fixture (all Part R″ inputs).
fn reference_fixture(fx: &Fixture) -> Fx {
    let t0 = Instant::now();
    let rh = hill();
    let win = window_of(fx);
    let ts = t_sample(fx);
    let opts = RefOpts {
        relative: true,
        sample_at: ts,
        perturb: 0.0,
        window: win,
    };
    let refs: Vec<Out> = REFS3
        .iter()
        .map(|m| Out::from(&enc::run_reference_with(fx, *m, 3.0 * rh, opts)))
        .collect();
    let ctrl_fx = fx.control();
    let controls: Vec<Out> = if fx.family == Family::F {
        REFS3
            .iter()
            .map(|m| Out::from(&enc::run_reference_with(&ctrl_fx, *m, 3.0 * rh, opts)))
            .collect()
    } else {
        vec![Out::from(&enc::run_reference_with(
            &ctrl_fx,
            CONTROL,
            3.0 * rh,
            opts,
        ))]
    };
    let theta2: Vec<Option<f64>> = (0..REFS3.len())
        .map(|k| {
            let (a0, a1) = refs[k].window_v?;
            let (b0, b1) = controls.get(k)?.window_v?;
            Some((signed_rot(a0, a1) - signed_rot(b0, b1)).abs())
        })
        .collect();
    let theta1: Vec<Option<f64>> = (0..REFS3.len())
        .map(|k| {
            let a = refs[k].sample_v?;
            let b = controls.get(k)?.sample_v?;
            Some(ang_diff(angle(a), angle(b)))
        })
        .collect();
    let shadow = Out::from(&enc::run_reference_with(
        fx,
        SHADOW,
        3.0 * rh,
        RefOpts {
            relative: true,
            sample_at: None,
            perturb: SHADOW_EPS,
            window: None,
        },
    ));
    let b = &refs[BS14];
    let r0 = (fx.y0[4] - fx.y0[0]).hypot(fx.y0[5] - fx.y0[1]);
    let bound = SENSITIVE_A * SHADOW_EPS * r0;
    let (amplification, sensitive) = if b.failure.is_some() || shadow.failure.is_some() {
        (None, false)
    } else {
        match (b.hit, shadow.hit) {
            (Some(x), Some(y)) => {
                let sep = fx.radius * ang_diff(x.1, y.1) + x.2 * (x.0 - y.0).abs();
                (Some(sep / (SHADOW_EPS * r0)), sep > bound)
            }
            (None, None) => {
                let a = (shadow.y_end[4] - b.y_end[4]).hypot(shadow.y_end[5] - b.y_end[5])
                    / (SHADOW_EPS * r0);
                (Some(a), a > SENSITIVE_A)
            }
            _ => (None, true),
        }
    };
    let collisional = fx.radius == 0.0
        && refs.iter().chain(std::iter::once(&shadow)).any(|r| {
            r.d_min().is_some_and(|d| d < COLLISION * rh)
                || r.failure.is_some_and(|(_, d)| d < COLLISION * rh)
        });
    let design_check = (fx.design.is_some() && b.hit.is_some()).then(|| {
        let mut f0 = fx.clone();
        f0.radius = 0.0;
        let o = enc::run_reference_with(
            &f0,
            Method::Bs { tol: 1e-14 },
            3.0 * rh,
            RefOpts {
                relative: true,
                ..Default::default()
            },
        );
        (o.design_err.unwrap_or(f64::INFINITY), o.design_err_rel)
    });
    Fx {
        id: fx.id.clone(),
        family: fx.family.name().into(),
        chaotic: fx.chaotic,
        designed_d: fx.designed_d,
        designed_v: fx.designed_v,
        radius: fx.radius,
        t_c: fx.design.map(|d| d.0),
        duration: fx.duration,
        tau: tau_f(fx),
        refs,
        theta2,
        theta1,
        controls,
        shadow,
        amplification,
        collisional,
        sensitive,
        design_check,
        wh: Vec::new(),
        wh_theta2: Vec::new(),
        gpu: None,
        gpu_theta2: None,
        wall_s: t0.elapsed().as_secs_f64(),
    }
}

pub fn run(out: PathBuf, gpu: bool) -> ExitCode {
    let started = Instant::now();
    let rh = hill();
    eprintln!("building fixtures (EXP-036)…");
    let all = enc::fixtures_v3();
    let refset: Vec<Fixture> = all.iter().filter(|f| f.reference).cloned().collect();
    let total = refset.len();
    eprintln!("{} fixtures, {total} in the reference set…", all.len());
    let done = AtomicUsize::new(0);
    let mut results: Vec<Fx> = par_map(refset, |fx| {
        let mut r = reference_fixture(fx);
        if matches!(fx.family, Family::C | Family::F | Family::H | Family::Hs) {
            r.wh = SPP.iter().map(|&s| run_wh(fx, s)).collect();
            let ctrl = r
                .controls
                .get(BS14)
                .or(r.controls.first())
                .and_then(|c| c.window_v);
            r.wh_theta2 = SPP
                .iter()
                .map(|&s| {
                    let (ta, tb) = window_of(fx)?;
                    let (c0, c1) = ctrl?;
                    let a = wh_velocity_at(fx, s, ta)?;
                    let b = wh_velocity_at(fx, s, tb)?;
                    Some((signed_rot(a, b) - signed_rot(c0, c1)).abs())
                })
                .collect();
        }
        let k = done.fetch_add(1, Ordering::Relaxed) + 1;
        if k.is_multiple_of(64) || k == total {
            eprintln!("  {k}/{total} ({:.0} s)", started.elapsed().as_secs_f64());
        }
        r
    });

    let mut adapter = None;
    if gpu {
        match GpuContext::new() {
            Ok(ctx) => {
                adapter = Some(ctx.adapter_summary());
                eprintln!("GPU baseline (frozen wh_polar, 16 steps)…");
                let by_id: BTreeMap<String, usize> = results
                    .iter()
                    .enumerate()
                    .map(|(i, f)| (f.id.clone(), i))
                    .collect();
                for fam in [Family::C, Family::F, Family::H] {
                    for fx in all.iter().filter(|f| f.family == fam) {
                        let i = by_id[&fx.id];
                        results[i].gpu = Some(run_gpu(&ctx, &[fx])[0].clone());
                        if let Some((ta, tb)) = window_of(fx) {
                            let c = results[i].controls[BS14].window_v;
                            let a = gpu_velocity_at(&ctx, fx, ta);
                            let b = gpu_velocity_at(&ctx, fx, tb);
                            results[i].gpu_theta2 = match (a, b, c) {
                                (Some(a), Some(b), Some((c0, c1))) => {
                                    Some((signed_rot(a, b) - signed_rot(c0, c1)).abs())
                                }
                                _ => None,
                            };
                        }
                    }
                }
                let group: Vec<&Fixture> = all.iter().filter(|f| f.family == Family::Hs).collect();
                for (fx, w) in group.iter().zip(run_gpu(&ctx, &group)) {
                    if let Some(&i) = by_id.get(&fx.id) {
                        results[i].gpu = Some(w);
                    }
                }
            }
            Err(e) => eprintln!("no GPU ({e}); GPU baseline skipped"),
        }
    }

    let exp034 = load_exp034();
    let pr = part_r(&results, &exp034);
    let q = qualified(&pr);
    let b = Baseline {
        schema: "cosmos-bench/exp-036/v1".into(),
        metadata: metadata::collect(),
        adapter,
        protocol: "docs/validation/encounter-reference-v3-protocol.md".into(),
        hill_radius: rh,
        dt16: inner_period() / 16.0,
        predictions: predictions(&results, &pr, &q),
        part_b_absorption: part_b_absorption(&results),
        part_s_on_baselines: part_s(&results),
        qualified: q,
        part_r: pr,
        fixtures: results,
        deviations: vec![
            "Part B covers only the changed families (C, F, H, HS); G, R, S and X baselines stand from EXP-034. The GPU baseline adds H and HS.".into(),
            "GPU θ″ uses two further GPU runs ending exactly at t_c ± τ.".into(),
            "KS p-values use the asymptotic Kolmogorov series, taken as 1 where it has not converged (λ < 0.3); EXP-034's runner summed the series unconditionally.".into(),
            "The first run of the committed producer (590c8d0) crashed in R5″ scoring before writing any output (an eagerly evaluated unwrap for absorbed H fixtures). Fixed in 4d7fe6b; nothing else changed.".into(),
            "R7″ scoring fix after the 4d7fe6b run: serde_json's default float parser can round EXP-034's archived values one ulp off, so R7″ reported differences where there were none (an exact float comparison of both JSON files found all 560 G, R, S and X outcomes identical). cosmos-bench now enables serde_json's float_roundtrip feature. The reference data are unchanged; only R7″ and U3 are rescored.".into(),
        ],
    };
    std::fs::create_dir_all(&out).expect("mkdir");
    std::fs::write(
        out.join("baseline.json"),
        serde_json::to_string(&b).expect("json") + "\n",
    )
    .expect("write");
    let md = results_md(&b);
    std::fs::write(out.join("results.md"), &md).expect("write");
    print!("{md}");
    eprintln!(
        "wrote {} ({:.0} s)",
        out.display(),
        started.elapsed().as_secs_f64()
    );
    ExitCode::SUCCESS
}

/// Relative error measures (d_min, Δe or θ″, Δa) of one measurement.
fn errs(w: &WhOut, th: Option<f64>, f: &Fx) -> (f64, f64, f64) {
    let r = &f.refs[BS14];
    if w.failed {
        return (f64::INFINITY, f64::INFINITY, f64::INFINITY);
    }
    let ed = match (w.d_min_est, r.d_min()) {
        (Some(a), Some(b)) => (a - b).abs() / b,
        (None, None) => 0.0,
        _ => f64::INFINITY,
    };
    let ee = if f.family == "F" {
        match (th, f.theta2[BS14]) {
            (Some(a), Some(b)) => (a - b).abs() / b,
            _ => f64::INFINITY,
        }
    } else {
        (w.de - r.de).abs() / r.de.abs().max(1e-7)
    };
    let ea = (w.da - r.da).abs() / r.da.abs().max(1e-8);
    (ed, ee, ea)
}

fn results_md(b: &Baseline) -> String {
    let mut md = String::new();
    let _ = writeln!(
        md,
        "# EXP-036: encounter reference revision 3 (generated)\n\nGenerated by `cosmos-bench encounter --revision 3`. Protocol: [encounter-reference-v3-protocol.md](../../../docs/validation/encounter-reference-v3-protocol.md). r_H = {:.6}; Δt₁₆ = {:.5}; moon G·m = {GM_MOON:e}.\n",
        b.hill_radius, b.dt16
    );
    let _ = writeln!(md, "Qualified families: **{}**\n", b.qualified.join(", "));
    let _ = writeln!(
        md,
        "## Part R″\n\n| Family | Criterion | Pass | Detail |\n|---|---|---|---|"
    );
    for c in &b.part_r {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} |",
            c.family,
            c.id,
            if c.pass { "pass" } else { "**FAIL**" },
            c.detail.replace('|', "\\|")
        );
    }
    let _ = writeln!(
        md,
        "\n## Predictions\n\n| Id | Family | Held | Detail |\n|---|---|---|---|"
    );
    for c in &b.predictions {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} |",
            c.id,
            c.family,
            if c.pass { "held" } else { "**did not hold**" },
            c.detail.replace('|', "\\|")
        );
    }
    let _ = writeln!(
        md,
        "\n## Part B · existing flag as an absorption detector\n\n| Family | Method | No error | Detail |\n|---|---|---|---|"
    );
    for c in &b.part_b_absorption {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} |",
            c.family,
            c.id.trim_start_matches("B-H "),
            if c.pass { "yes" } else { "no" },
            c.detail
        );
    }
    let _ = writeln!(
        md,
        "\n## Part B · errors by distance class (non-sensitive, survivors)\n\nMedian (max) relative errors against BS 10⁻¹⁴. F's middle column is θ″.\n\n| Family | Method | Class | n | d_min | Δe or θ″ | Δa |\n|---|---|---|---:|---:|---:|---:|"
    );
    for fam in ["C", "F", "H", "HS"] {
        let fs: Vec<&Fx> = b
            .fixtures
            .iter()
            .filter(|f| f.family == fam && !f.sensitive && !f.collisional && !f.absorbed(BS14))
            .collect();
        if fs.is_empty() || fs[0].wh.is_empty() {
            continue;
        }
        let n_m = fs[0].wh.len();
        for k in 0..=n_m {
            if k > 0 && k < n_m && k != n_m - 1 {
                continue;
            }
            let mut by: BTreeMap<&str, Vec<(f64, f64, f64)>> = BTreeMap::new();
            let mut label = String::new();
            for f in &fs {
                let (w, th) = if k < n_m {
                    (&f.wh[k], f.wh_theta2[k])
                } else {
                    match &f.gpu {
                        Some(g) => (g, f.gpu_theta2),
                        None => continue,
                    }
                };
                label = w.label.clone();
                by.entry(class_of(f.refs[BS14].d_min()))
                    .or_default()
                    .push(errs(w, th, f));
            }
            for (cls, v) in by {
                let mx = |s: &dyn Fn(&(f64, f64, f64)) -> f64| {
                    let xs: Vec<f64> = v.iter().map(s).collect();
                    (median(xs.clone()), xs.iter().cloned().fold(0.0, f64::max))
                };
                let (d, e, a) = (mx(&|x| x.0), mx(&|x| x.1), mx(&|x| x.2));
                let _ = writeln!(
                    md,
                    "| {fam} | {label} | {cls} | {} | {} ({}) | {} ({}) | {} ({}) |",
                    v.len(),
                    sci(d.0),
                    sci(d.1),
                    sci(e.0),
                    sci(e.1),
                    sci(a.0),
                    sci(a.1)
                );
            }
        }
    }
    let _ = writeln!(
        md,
        "\n## Amended Part S on the baselines (information)\n\n| Family | Measurement | All pass | Detail |\n|---|---|---|---|"
    );
    for c in &b.part_s_on_baselines {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} |",
            c.family,
            c.id.trim_start_matches("S1/S2/S6/S8 "),
            if c.pass { "yes" } else { "no" },
            c.detail
        );
    }
    let _ = writeln!(
        md,
        "\n## H fixtures (BS 10⁻¹⁴)\n\n| Fixture | Absorbed at | ψ | v_hit | First d_min / r_H | Sensitive |\n|---|---:|---:|---:|---:|---|"
    );
    for f in b.fixtures.iter().filter(|f| f.family == "H") {
        let r = &f.refs[BS14];
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} | {} |",
            f.id,
            r.hit.map(|h| format!("{:.6}", h.0)).unwrap_or("—".into()),
            r.hit.map(|h| format!("{:.4}", h.1)).unwrap_or("—".into()),
            r.hit.map(|h| format!("{:.4}", h.2)).unwrap_or("—".into()),
            r.first()
                .map(|d| format!("{:.5}", d / b.hill_radius))
                .unwrap_or("—".into()),
            if f.sensitive { "yes" } else { "no" }
        );
    }
    for fam in ["HS", "HR"] {
        let fs: Vec<&Fx> = b.fixtures.iter().filter(|f| f.family == fam).collect();
        let n_abs = fs.iter().filter(|f| f.absorbed(BS14)).count();
        let n_gl = fs.iter().filter(|f| f.absorbed(GL)).count();
        let _ = writeln!(
            md,
            "\n{fam}: {n_abs} of {} absorbed (BS 10⁻¹⁴), {n_gl} (GL12); {} sensitive.",
            fs.len(),
            fs.iter().filter(|f| f.sensitive).count()
        );
    }
    let _ = writeln!(md, "\n## Deviations\n");
    for d in &b.deviations {
        let _ = writeln!(md, "- {d}");
    }
    md
}
