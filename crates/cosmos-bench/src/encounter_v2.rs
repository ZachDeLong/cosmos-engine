//! EXP-034: revised encounter reference and qualification
//! (docs/validation/encounter-reference-v2-protocol.md).
//!
//! ```text
//! cosmos-bench encounter --revision 2 --out-dir research/archive/EXP-034 [--no-gpu]
//! ```
//!
//! Same fixtures, integrators, tolerances and Part B methods as EXP-033
//! (`encounter.rs`, which stays the `--revision 1` default). Changes:
//! moon-relative tracer coordinates (V1), a collisional exclusion (V2), the
//! control-subtracted deflection θ′ (V3), a shadow-run sensitivity rule (V4)
//! and reference bounds one tenth of the Part S bounds (V5).

use crate::encounter::{
    CONTROL, REFS, SPP, WhOut, class_of, inner_period, ks_pvalue, median, par_map, run_gpu, run_wh,
    scenario_of, sci,
};
use crate::metadata::{self, Metadata};
use cosmos_core::Vec3;
use cosmos_gpu::GpuContext;
use cosmos_gpu::wh::{self as gwh, Variant};
use cosmos_reference::encounter::{
    self as enc, Family, Fixture, GM_MOON, Method, Outcome, RefOpts, hill,
};
use cosmos_reference::wh::WhTracers;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const SHADOW: Method = Method::Bs { tol: 1e-14 };
const SHADOW_EPS: f64 = 1e-10;
const SENSITIVE_A: f64 = 1e3;
const COLLISION: f64 = 1e-3; // r_H
const BS14: usize = 2;
const DP: usize = 3;
/// EXP-033 worst Jacobi drift (R3 detail) in G and S, for Q3.
const EXP033_JACOBI: [(&str, f64); 2] = [("G", 7.7e-10), ("S", 5.1e-8)];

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
    pub pair_err: Option<f64>,
    pub failure: Option<(f64, f64)>,
    pub sample_v: Option<[f64; 2]>,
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
            pair_err: o.pair_err,
            failure: o.failure,
            sample_v: o.sample_v,
            steps: o.steps,
            fevals: o.fevals,
            y_end: o.y_end.to_vec(),
        }
    }
}

impl Out {
    fn d_min(&self) -> Option<f64> {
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
    pub duration: f64,
    pub t_sample: Option<f64>,
    pub refs: Vec<Out>,
    /// θ′ per reference method (F): angle between run and same-method
    /// control moon-relative velocity at t_s.
    pub theta: Vec<Option<f64>>,
    pub controls: Vec<Out>,
    pub shadow: Out,
    pub amplification: Option<f64>,
    pub collisional: bool,
    pub sensitive: bool,
    pub wh: Vec<WhOut>,
    /// θ′ of each WH resolution against the reference BS 1e-14 control.
    pub wh_theta: Vec<Option<f64>>,
    pub gpu: Option<WhOut>,
    pub gpu_theta: Option<f64>,
    pub wall_s: f64,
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
    pub predictions: Vec<Criterion>,
    pub part_s_on_baselines: Vec<Criterion>,
    pub fixtures: Vec<Fx>,
    pub deviations: Vec<String>,
}

fn angle(v: [f64; 2]) -> f64 {
    v[1].atan2(v[0])
}

fn ang_diff(a: f64, b: f64) -> f64 {
    let mut d = (a - b).rem_euclid(std::f64::consts::TAU);
    if d > std::f64::consts::PI {
        d = std::f64::consts::TAU - d;
    }
    d
}

fn t_sample(fx: &Fixture) -> Option<f64> {
    if fx.family != Family::F {
        return None;
    }
    let (tc, _) = fx.design?;
    Some(tc + (100.0 * fx.designed_d? / fx.designed_v?).min(5.0))
}

/// WH run ending exactly at `t_end`, returning the moon-relative velocity.
pub(crate) fn wh_velocity_at(fx: &Fixture, spp: u64, t_end: f64) -> Option<[f64; 2]> {
    let sc = scenario_of(&[fx]);
    let n = (t_end / (inner_period() / spp as f64)).round().max(1.0) as u64;
    let mut wh = WhTracers::new(&sc.state, &sc.force, t_end / n as f64).ok()?;
    let tb = wh.perturber.unwrap();
    for _ in 0..n {
        wh.step();
    }
    let ((_, vp), (_, vm)) = tb.states(wh.time()).ok()?;
    let v = wh.v[0] - (vm - vp);
    v.is_finite().then_some([v.x, v.y])
}

pub(crate) fn gpu_velocity_at(ctx: &GpuContext, fx: &Fixture, t_end: f64) -> Option<[f64; 2]> {
    let sc = scenario_of(&[fx]);
    let n = (t_end / (inner_period() / 16.0)).round().max(1.0) as u64;
    let res = gwh::run(ctx, Variant::Polar, &sc, n, 1, t_end, None, false, None).ok()?;
    let wh = WhTracers::new(&sc.state, &sc.force, t_end / n as f64).ok()?;
    let tb = wh.perturber.unwrap();
    let ((_, vp), (_, vm)) = tb.states(t_end).ok()?;
    let v: Vec3 = res.run.vel[1][0] - (vm - vp);
    v.is_finite().then_some([v.x, v.y])
}

// ---------------------------------------------------------------- criteria

fn within(a: f64, b: f64, rel: f64, abs: f64) -> bool {
    (a - b).abs() <= rel * b.abs() + abs
}

/// R1′/R2′ per-fixture comparison of `a` against `b` (the finer).
fn compare(f: &Fx, ia: usize, ib: usize) -> Option<String> {
    let (a, b) = (&f.refs[ia], &f.refs[ib]);
    let mut bad = Vec::new();
    if f.sensitive {
        match (a.first(), b.first()) {
            (Some(x), Some(y)) if !within(x, y, 1e-4, 0.0) => {
                bad.push(format!("first d_min {x:.6e} vs {y:.6e}"))
            }
            (Some(_), None) | (None, Some(_)) => bad.push("first event missing".into()),
            _ => {}
        }
    } else {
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
        if !within(a.da, b.da, 1e-3, 1e-9) {
            bad.push(format!("Δa {:.6e} vs {:.6e}", a.da, b.da));
        }
        if !within(a.de, b.de, 1e-3, 1e-8) {
            bad.push(format!("Δe {:.6e} vs {:.6e}", a.de, b.de));
        }
        if let (Some(x), Some(y)) = (f.theta[ia], f.theta[ib])
            && !within(x, y, 1e-3, 1e-7)
        {
            bad.push(format!("θ′ {x:.6e} vs {y:.6e}"));
        }
    }
    (!bad.is_empty()).then(|| format!("{}: {}", f.id, bad.join(", ")))
}

fn part_r(fixtures: &[Fx]) -> Vec<Criterion> {
    let rh = hill();
    let mut out = Vec::new();
    for fam in ["G", "C", "F", "R", "S", "X"] {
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
            id: "R0′ completion".into(),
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
                    coll.iter()
                        .map(|f| f.id.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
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
            ("R1′ self-convergence (BS 1e-12 vs 1e-14)", 1usize, BS14),
            (
                "R2′ independent agreement (DP5 1e-13 vs BS 1e-14)",
                DP,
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
            if ia == DP {
                let dist: Vec<&Fx> = ok
                    .iter()
                    .copied()
                    .filter(|f| f.sensitive || f.chaotic)
                    .collect();
                if dist.len() >= 8 {
                    let (d, p) = ks_pvalue(
                        dist.iter().map(|f| f.refs[DP].da).collect(),
                        dist.iter().map(|f| f.refs[BS14].da).collect(),
                    );
                    pass &= p >= 0.01;
                    let _ = write!(
                        detail,
                        "; distribution over {} sensitive/chaotic fixtures: KS D = {d:.3}, p = {p:.3} (≥ 0.01)",
                        dist.len()
                    );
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
            .filter(|f| f.refs[BS14].jacobi_rel.is_some())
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
                id: "R3′ invariants".into(),
                family: fam.into(),
                pass: worst <= 1e-8 && pmax <= 1e-10,
                detail: format!(
                    "worst Jacobi drift {worst:.1e} ({wid}) (≤ 1e-8); pair separation error {pmax:.1e} (≤ 1e-10)"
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
                let th = enc::hyperbolic_deflection(f.designed_d.unwrap(), f.designed_v.unwrap());
                let m = f.theta[BS14].unwrap();
                let r = m / th - 1.0;
                worst = worst.max(r.abs());
                let _ = write!(d, "{}: θ′ {m:.4e} vs {th:.4e} ({:+.2}%); ", f.id, 100.0 * r);
            }
            out.push(Criterion {
                id: "R4′ analytic (hyperbola, d ≤ 0.5 r_H)".into(),
                family: fam.into(),
                pass: worst <= 0.10,
                detail: d,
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
                id: "R4′ analytic (Hill, |b| = 6)".into(),
                family: fam.into(),
                pass: worst <= 0.20,
                detail: d,
            });
        }
        if fam == "C" || fam == "F" {
            let m = ok
                .iter()
                .map(|f| f.refs[BS14].design_err.unwrap())
                .fold(0.0, f64::max);
            out.push(Criterion {
                id: "R5′ fixture construction".into(),
                family: fam.into(),
                pass: m <= 1e-9,
                detail: format!("max relative error at t_c {m:.1e} (≤ 1e-9)"),
            });
        }
        let m = ok
            .iter()
            .map(|f| f.controls[0].da.abs().max(f.controls[0].de.abs()))
            .fold(0.0, f64::max);
        out.push(Criterion {
            id: "R6′ controls".into(),
            family: fam.into(),
            pass: m <= 1e-10,
            detail: format!("massless moon (BS 1e-12): max |Δa|, |Δe| {m:.1e} (≤ 1e-10)"),
        });
    }
    out
}

/// Amended S1/S2 for one method measurement (EXP-034 Part S amendments).
/// Returns (S1, Some(S2)) — S2 is None for sensitive fixtures.
fn s12(w: &WhOut, theta: Option<f64>, f: &Fx) -> (bool, Option<bool>) {
    let r = &f.refs[BS14];
    if w.failed {
        return (false, Some(false));
    }
    // S1's population is reference events: without one it does not apply.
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
    if f.sensitive {
        return (s1, None);
    }
    let s2 = if f.family == "F" {
        match (theta, f.theta[BS14]) {
            (Some(x), Some(y)) => (x - y).abs() <= 1e-2 * y + 1e-6,
            _ => false,
        }
    } else {
        within(w.da, r.da, 1e-2, 1e-8) && within(w.de, r.de, 1e-2, 1e-7)
    };
    (s1, Some(s2))
}

fn predictions(fixtures: &[Fx], part_r: &[Criterion]) -> Vec<Criterion> {
    let rh = hill();
    let q = |f: &&Fx| !f.collisional;
    let mut out = Vec::new();
    out.push(Criterion {
        id: "Q1 reference qualifies".into(),
        family: "all".into(),
        pass: part_r.iter().all(|c| c.pass),
        detail: {
            let bad: Vec<String> = part_r
                .iter()
                .filter(|c| !c.pass)
                .map(|c| format!("{} {}", c.id, c.family))
                .collect();
            if bad.is_empty() {
                "R0′–R6′ pass in every family".into()
            } else {
                format!("failing: {}", bad.join(", "))
            }
        },
    });
    let coll: Vec<String> = fixtures
        .iter()
        .filter(|f| f.collisional)
        .map(|f| f.id.clone())
        .collect();
    let allowed = ["R chaotic k=1", "R chaotic k=26", "R chaotic k=29"];
    out.push(Criterion {
        id: "Q2 collisional set".into(),
        family: "all".into(),
        pass: coll.iter().all(|c| allowed.contains(&c.as_str())),
        detail: format!(
            "collisional: {}",
            if coll.is_empty() {
                "none".into()
            } else {
                coll.join(", ")
            }
        ),
    });
    let mut ok3 = true;
    let mut d3 = String::new();
    for (fam, old) in EXP033_JACOBI {
        let worst = fixtures
            .iter()
            .filter(|f| f.family == fam && !f.collisional)
            .filter_map(|f| f.refs[BS14].jacobi_rel)
            .fold(0.0, f64::max);
        ok3 &= worst <= old / 100.0;
        let _ = write!(
            d3,
            "{fam}: {worst:.1e} vs EXP-033 {old:.1e} (×{:.0} lower); ",
            old / worst
        );
    }
    out.push(Criterion {
        id: "Q3 Jacobi improvement ≥ 100×".into(),
        family: "G,S".into(),
        pass: ok3,
        detail: d3,
    });
    let mut ok4 = true;
    let mut d4 = String::new();
    for f in fixtures.iter().filter(q).filter(|f| !f.chaotic) {
        let deep = f.refs[BS14].d_min().is_some_and(|d| d < 0.2 * rh);
        let multi = f.family == "S" && f.refs[BS14].events.len() > 1;
        let calm = f.id.starts_with("R horseshoe")
            || (f.family == "G" && ["3.0", "4.0", "6.0"].iter().any(|b| f.id.ends_with(b)));
        if (deep || multi) && !f.sensitive {
            ok4 = false;
            let _ = write!(
                d4,
                "{} not sensitive (A = {:.1e}); ",
                f.id,
                f.amplification.unwrap_or(f64::NAN)
            );
        }
        if calm && f.sensitive {
            ok4 = false;
            let _ = write!(
                d4,
                "{} sensitive (A = {:.1e}); ",
                f.id,
                f.amplification.unwrap_or(f64::NAN)
            );
        }
    }
    let n_sens = fixtures.iter().filter(q).filter(|f| f.sensitive).count();
    out.push(Criterion {
        id: "Q4 sensitivity classes".into(),
        family: "all".into(),
        pass: ok4,
        detail: format!(
            "{n_sens} sensitive fixtures; {}",
            if d4.is_empty() {
                "as predicted".into()
            } else {
                d4
            }
        ),
    });
    // Q5: EXP-033 P1–P3 rescored against the qualified reference (amended S).
    let gcf: Vec<&Fx> = fixtures
        .iter()
        .filter(q)
        .filter(|f| ["G", "C", "F"].contains(&f.family.as_str()))
        .collect();
    let mut ok = true;
    let mut d = String::new();
    for f in &gcf {
        let (s1, s2) = s12(&f.wh[0], f.wh_theta[0], f);
        let both = s1 && s2.unwrap_or(true);
        let close = f.refs[BS14].d_min().is_some_and(|x| x < rh);
        let far = f.family == "G" && (f.id.ends_with("4.0") || f.id.ends_with("6.0"));
        if close && both {
            ok = false;
            let _ = write!(d, "{} meets S1/S2 at 16; ", f.id);
        }
        if far && !both {
            ok = false;
            let _ = write!(d, "{} fails at 16 (S1 {s1}, S2 {s2:?}); ", f.id);
        }
    }
    out.push(Criterion {
        id: "Q5/P1".into(),
        family: "G,C,F".into(),
        pass: ok,
        detail: if d.is_empty() { "held".into() } else { d },
    });
    let mut ok = true;
    let mut d = String::new();
    for f in gcf.iter().filter(|f| {
        f.refs[BS14]
            .d_min()
            .is_some_and(|x| x <= 0.1 * rh * (1.0 + 1e-9))
    }) {
        let (s1, s2) = s12(f.wh.last().unwrap(), *f.wh_theta.last().unwrap(), f);
        if s1 && s2.unwrap_or(true) {
            ok = false;
            let _ = write!(d, "{} passes at 1024; ", f.id);
        }
    }
    out.push(Criterion {
        id: "Q5/P2".into(),
        family: "G,C,F".into(),
        pass: ok,
        detail: if d.is_empty() { "held".into() } else { d },
    });
    let mut miss = Vec::new();
    let mut n = 0;
    let mut over = true;
    let mut d = String::new();
    for f in fixtures.iter().filter(q).filter(|f| f.gpu.is_some()) {
        let g = f.gpu.as_ref().unwrap();
        if let Some(dm) = f.refs[BS14].d_min() {
            n += 1;
            if !g.flagged {
                miss.push(f.id.clone());
            }
            if let (Some(est), Some(v)) = (g.d_min_est, f.designed_v)
                && f.family == "F"
                && v * g.dt > dm
                && est / dm - 1.0 <= 0.10
            {
                over = false;
                let _ = write!(d, "{}: {:+.1}%; ", f.id, 100.0 * (est / dm - 1.0));
            }
        }
    }
    out.push(Criterion {
        id: "Q5/P3".into(),
        family: "G,C,F,S,X".into(),
        pass: miss.is_empty() && over,
        detail: format!(
            "{} missed of {n} ({}); d_min estimate within 10% where predicted >10%: {}",
            miss.len(),
            miss.join(", "),
            if d.is_empty() { "none".into() } else { d }
        ),
    });
    out
}

fn part_s(fixtures: &[Fx]) -> Vec<Criterion> {
    let mut out = Vec::new();
    let q: Vec<&Fx> = fixtures
        .iter()
        .filter(|f| !f.collisional && !f.chaotic)
        .collect();
    let n_m = q[0].wh.len();
    for k in 0..=n_m {
        for fam in ["G", "C", "F", "S", "X"] {
            let fs: Vec<&&Fx> = q.iter().filter(|f| f.family == fam).collect();
            let rows: Vec<(&WhOut, Option<f64>, &Fx)> = fs
                .iter()
                .filter_map(|f| {
                    if k < n_m {
                        Some((&f.wh[k], f.wh_theta[k], **f))
                    } else {
                        f.gpu.as_ref().map(|g| (g, f.gpu_theta, **f))
                    }
                })
                .collect();
            if rows.is_empty() || (k < n_m && fam == "S" && k != 0 && k != n_m - 1) {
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
                if f.refs[BS14].d_min().is_some() {
                    ev += 1;
                    flags += w.flagged as usize;
                }
            }
            out.push(Criterion {
                id: format!("S1/S2/S6/S8 {label}"),
                family: fam.into(),
                pass: s1 == rows.len() && s2 == s2n && flags == ev && fails == 0,
                detail: format!(
                    "S1 {s1}/{}, S2 {s2}/{s2n} (sensitive excluded), flagged {flags}/{ev} events, failures {fails}",
                    rows.len()
                ),
            });
        }
    }
    out
}

// --------------------------------------------------------------------- run

pub fn run(out: PathBuf, gpu: bool) -> ExitCode {
    let started = Instant::now();
    let rh = hill();
    eprintln!("building fixtures (EXP-034)…");
    let all = enc::fixtures();
    let refset: Vec<Fixture> = all.iter().filter(|f| f.reference).cloned().collect();
    let total = refset.len();
    eprintln!("{} fixtures, {total} in the reference set…", all.len());
    let done = AtomicUsize::new(0);
    let mut results: Vec<Fx> = par_map(refset, |fx| {
        let t0 = Instant::now();
        let ts = t_sample(fx);
        let opts = RefOpts {
            relative: true,
            sample_at: ts,
            perturb: 0.0,
            window: None,
        };
        let refs: Vec<Out> = REFS
            .iter()
            .map(|m| Out::from(&enc::run_reference_with(fx, *m, 3.0 * rh, opts)))
            .collect();
        let ctrl_fx = fx.control();
        let controls: Vec<Out> = if fx.family == Family::F {
            REFS.iter()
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
        let theta: Vec<Option<f64>> = (0..REFS.len())
            .map(
                |k| match (refs[k].sample_v, controls.get(k).and_then(|c| c.sample_v)) {
                    (Some(a), Some(b)) if fx.family == Family::F => {
                        Some(ang_diff(angle(a), angle(b)))
                    }
                    _ => None,
                },
            )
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
        let amplification = (b.failure.is_none() && shadow.failure.is_none()).then(|| {
            (shadow.y_end[4] - b.y_end[4]).hypot(shadow.y_end[5] - b.y_end[5]) / (SHADOW_EPS * r0)
        });
        let collisional = refs.iter().chain(std::iter::once(&shadow)).any(|r| {
            r.d_min().is_some_and(|d| d < COLLISION * rh)
                || r.failure.is_some_and(|(_, d)| d < COLLISION * rh)
        });
        let sensitive = amplification.is_some_and(|a| a > SENSITIVE_A);
        let wh: Vec<WhOut> = SPP.iter().map(|&s| run_wh(fx, s)).collect();
        let ctrl_v = controls
            .get(BS14)
            .or(controls.first())
            .and_then(|c| c.sample_v);
        let wh_theta: Vec<Option<f64>> = SPP
            .iter()
            .map(|&s| {
                let ts = ts?;
                let v = wh_velocity_at(fx, s, ts)?;
                Some(ang_diff(angle(v), angle(ctrl_v?)))
            })
            .collect();
        let k = done.fetch_add(1, Ordering::Relaxed) + 1;
        if k.is_multiple_of(64) || k == total {
            eprintln!("  {k}/{total} ({:.0} s)", started.elapsed().as_secs_f64());
        }
        Fx {
            id: fx.id.clone(),
            family: fx.family.name().into(),
            chaotic: fx.chaotic,
            designed_d: fx.designed_d,
            designed_v: fx.designed_v,
            duration: fx.duration,
            t_sample: ts,
            refs,
            theta,
            controls,
            shadow,
            amplification,
            collisional,
            sensitive,
            wh,
            wh_theta,
            gpu: None,
            gpu_theta: None,
            wall_s: t0.elapsed().as_secs_f64(),
        }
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
                for fam in [Family::G, Family::C, Family::F] {
                    for fx in all.iter().filter(|f| f.family == fam) {
                        let i = by_id[&fx.id];
                        results[i].gpu = Some(run_gpu(&ctx, &[fx])[0].clone());
                        if let Some(ts) = t_sample(fx) {
                            let cv = results[i].controls[BS14].sample_v;
                            results[i].gpu_theta = gpu_velocity_at(&ctx, fx, ts)
                                .zip(cv)
                                .map(|(a, b)| ang_diff(angle(a), angle(b)));
                        }
                    }
                }
                for fam in [Family::S, Family::X] {
                    let group: Vec<&Fixture> = all.iter().filter(|f| f.family == fam).collect();
                    for (fx, w) in group.iter().zip(run_gpu(&ctx, &group)) {
                        if let Some(&i) = by_id.get(&fx.id) {
                            results[i].gpu = Some(w);
                        }
                    }
                }
            }
            Err(e) => eprintln!("no GPU ({e}); GPU baseline skipped"),
        }
    }

    let pr = part_r(&results);
    let b = Baseline {
        schema: "cosmos-bench/exp-034/v1".into(),
        metadata: metadata::collect(),
        adapter,
        protocol: "docs/validation/encounter-reference-v2-protocol.md".into(),
        hill_radius: rh,
        dt16: inner_period() / 16.0,
        predictions: predictions(&results, &pr),
        part_s_on_baselines: part_s(&results),
        part_r: pr,
        fixtures: results,
        deviations: vec![
            "The GPU baseline covers G, C, F, S and X (R is CPU WH only), as in EXP-033. GPU θ′ uses a second GPU run ending exactly at t_s.".into(),
            "For sensitive fixtures the GPU's first-event estimate is its overall minimum (the flag records only the minimum).".into(),
            "Scoring fix before the recorded run: S1 now applies only to fixtures with a reference event (its pre-registered population). The first EXP-034 run, and EXP-033's P1 and Part S information tables, also scored S1 on fixtures without one; Part R and R′ are unaffected.".into(),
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

/// Relative error measures (d_min, Δe or θ′, Δa) of one measurement.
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
        match (th, f.theta[BS14]) {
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
        "# EXP-034: revised encounter reference (generated)\n\nGenerated by `cosmos-bench encounter --revision 2`. Protocol: [encounter-reference-v2-protocol.md](../../../docs/validation/encounter-reference-v2-protocol.md). r_H = {:.6}; Δt₁₆ = {:.5}; moon G·m = {GM_MOON:e}.\n",
        b.hill_radius, b.dt16
    );
    md.push_str("## Part R′: qualification\n\n| Criterion | Family | Result | Detail |\n|---|---|---|---|\n");
    for c in &b.part_r {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} |",
            c.id,
            c.family,
            if c.pass { "pass" } else { "**FAIL**" },
            c.detail
        );
    }
    md.push_str(
        "\n## Predictions\n\n| Prediction | Scope | Result | Detail |\n|---|---|---|---|\n",
    );
    for c in &b.predictions {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} |",
            c.id,
            c.family,
            if c.pass { "held" } else { "**did not hold**" },
            c.detail
        );
    }
    md.push_str("\n## Sensitivity (V4) and collisional (V2) classes\n\n| Family | Fixtures | Collisional | Sensitive | Amplification median | max |\n|---|---:|---:|---:|---:|---:|\n");
    for fam in ["G", "C", "F", "R", "S", "X"] {
        let fs: Vec<&Fx> = b.fixtures.iter().filter(|f| f.family == fam).collect();
        let a: Vec<f64> = fs.iter().filter_map(|f| f.amplification).collect();
        let _ = writeln!(
            md,
            "| {fam} | {} | {} | {} | {} | {} |",
            fs.len(),
            fs.iter().filter(|f| f.collisional).count(),
            fs.iter().filter(|f| f.sensitive).count(),
            sci(median(a.clone())),
            sci(a.iter().copied().fold(0.0, f64::max))
        );
    }
    md.push_str("\n## Part B against the qualified reference (BS 1e-14, moon-relative)\n\nMedian (max) relative errors by family and closest-approach class. Non-sensitive, non-collisional fixtures; d_min is the method's linear-closest-approach estimate; the middle column is Δe (G, C, S, X) or θ′ (F). Floors 1e-7 (Δe) and 1e-8 (Δa) in the denominator; ∞ marks failed runs.\n\n| Family | Class | n | Method | d_min err | Δe / θ′ err | Δa err | Flagged | Failures |\n|---|---|---:|---|---|---|---|---:|---:|\n");
    let classes = ["none (>3 r_H)", "≥2", "1–2", "0.5–1", "0.2–0.5", "<0.2"];
    for fam in ["G", "C", "F", "R", "S", "X"] {
        for cl in classes {
            let fs: Vec<&Fx> = b
                .fixtures
                .iter()
                .filter(|f| {
                    f.family == fam
                        && !f.chaotic
                        && !f.collisional
                        && !f.sensitive
                        && class_of(f.refs[BS14].d_min()) == cl
                })
                .collect();
            if fs.is_empty() {
                continue;
            }
            let n_wh = fs[0].wh.len();
            for k in [0usize, 2, 4, n_wh - 1, n_wh] {
                let rows: Vec<(&WhOut, Option<f64>, &Fx)> = fs
                    .iter()
                    .filter_map(|f| {
                        if k < n_wh {
                            Some((&f.wh[k], f.wh_theta[k], *f))
                        } else {
                            f.gpu.as_ref().map(|g| (g, f.gpu_theta, *f))
                        }
                    })
                    .collect();
                if rows.is_empty() {
                    continue;
                }
                let e: Vec<(f64, f64, f64)> = rows.iter().map(|(w, t, f)| errs(w, *t, f)).collect();
                let fmt = |v: Vec<f64>| {
                    let mx = v.iter().copied().fold(0.0, f64::max);
                    format!("{} ({})", sci(median(v)), sci(mx))
                };
                let _ = writeln!(
                    md,
                    "| {fam} | {cl} | {} | {} | {} | {} | {} | {} | {} |",
                    rows.len(),
                    rows[0].0.label,
                    fmt(e.iter().map(|x| x.0).collect()),
                    fmt(e.iter().map(|x| x.1).collect()),
                    fmt(e.iter().map(|x| x.2).collect()),
                    rows.iter().filter(|r| r.0.flagged).count(),
                    rows.iter().filter(|r| r.0.failed).count(),
                );
            }
        }
    }
    md.push_str("\n### Sensitive fixtures: Δa distributions against the reference (two-sample KS)\n\n| Family | n | Method | KS D | p |\n|---|---:|---|---:|---:|\n");
    for fam in ["G", "C", "F", "S", "X"] {
        let fs: Vec<&Fx> = b
            .fixtures
            .iter()
            .filter(|f| f.family == fam && f.sensitive && !f.collisional)
            .collect();
        if fs.len() < 8 {
            continue;
        }
        let n_wh = fs[0].wh.len();
        for k in [0usize, n_wh - 1] {
            let (d, p) = ks_pvalue(
                fs.iter().map(|f| f.wh[k].da).collect(),
                fs.iter().map(|f| f.refs[BS14].da).collect(),
            );
            let _ = writeln!(
                md,
                "| {fam} | {} | {} | {d:.3} | {p:.3} |",
                fs.len(),
                fs[0].wh[k].label
            );
        }
    }
    md.push_str("\n## Amended Part S evaluated on the baselines (information only)\n\n| Criterion | Family | All pass | Detail |\n|---|---|---|---|\n");
    for c in &b.part_s_on_baselines {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} |",
            c.id,
            c.family,
            if c.pass { "yes" } else { "no" },
            c.detail
        );
    }
    md.push_str("\n## Reference cost (BS 1e-14, moon-relative)\n\n| Family | Fixtures | steps (median) | f evals (median) | wall s per fixture, all runs (median) |\n|---|---:|---:|---:|---:|\n");
    for fam in ["G", "C", "F", "R", "S", "X"] {
        let fs: Vec<&Fx> = b.fixtures.iter().filter(|f| f.family == fam).collect();
        let _ = writeln!(
            md,
            "| {fam} | {} | {:.0} | {:.0} | {:.2} |",
            fs.len(),
            median(fs.iter().map(|f| f.refs[BS14].steps as f64).collect()),
            median(fs.iter().map(|f| f.refs[BS14].fevals as f64).collect()),
            median(fs.iter().map(|f| f.wall_s).collect())
        );
    }
    md.push_str("\n## Deviations\n\n");
    for d in &b.deviations {
        let _ = writeln!(md, "- {d}");
    }
    md
}
