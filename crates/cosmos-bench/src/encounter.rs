//! EXP-033 Parts R and B (docs/validation/encounter-protocol.md).
//!
//! ```text
//! cosmos-bench encounter --out-dir research/archive/EXP-033 [--no-gpu]
//! ```
//!
//! Part R qualifies the independent CPU f64 reference
//! (`cosmos_reference::encounter`); Part B measures the current
//! Wisdom–Holman paths against it. Part S criteria are evaluated on the
//! baselines for information only; they gate future solvers.

use crate::metadata::{self, Metadata};
use crate::svg::{PALETTE, Plot, Series};
use cosmos_core::Vec3;
use cosmos_core::scenario::Scenario;
use cosmos_core::state::{BodyId, ForceModel, Massive, State, Tracers};
use cosmos_gpu::GpuContext;
use cosmos_gpu::wh::{self as gwh, Variant};
use cosmos_reference::encounter::{
    self as enc, Event, Family, Fixture, GM_PLANET, Method, Outcome, hill,
};
use cosmos_reference::lanes::jacobi_planet_centred;
use cosmos_reference::wh::WhTracers;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

pub(crate) const THREADS: usize = 16;
/// Ring inner-edge period: the production step is this / 16.
pub(crate) fn inner_period() -> f64 {
    std::f64::consts::TAU * (0.55f64.powi(3) / GM_PLANET).sqrt()
}
pub(crate) const SPP: [u64; 6] = [16, 32, 64, 128, 256, 1024];
pub(crate) const REFS: [Method; 4] = [
    Method::Bs { tol: 1e-10 },
    Method::Bs { tol: 1e-12 },
    Method::Bs { tol: 1e-14 },
    Method::Dp { tol: 1e-13 },
];
pub(crate) const CONTROL: Method = Method::Bs { tol: 1e-12 };

// ------------------------------------------------------------- serialised

#[derive(Serialize, Clone)]
pub struct OutcomeOut {
    pub method: String,
    pub events: Vec<(f64, f64)>,
    pub d_min: Option<f64>,
    pub a0: f64,
    pub e0: f64,
    pub da: f64,
    pub de: f64,
    pub deflection: f64,
    pub jacobi_rel: Option<f64>,
    pub design_err: Option<f64>,
    pub pair_err: Option<f64>,
    /// Reference integration failure: (time, moon distance).
    pub failure: Option<(f64, f64)>,
    pub steps: u64,
    pub fevals: u64,
    pub y_end: Vec<f64>,
}

pub(crate) fn d_min(ev: &[Event]) -> Option<f64> {
    ev.iter().map(|e| e.d).reduce(f64::min)
}

impl From<&Outcome> for OutcomeOut {
    fn from(o: &Outcome) -> Self {
        OutcomeOut {
            method: o.method.label(),
            events: o.events.iter().map(|e| (e.t, e.d)).collect(),
            d_min: d_min(&o.events),
            a0: o.a0,
            e0: o.e0,
            da: o.da,
            de: o.de,
            deflection: o.deflection,
            jacobi_rel: o.jacobi_rel,
            design_err: o.design_err,
            pair_err: o.pair_err,
            failure: o.failure,
            steps: o.steps,
            fevals: o.fevals,
            y_end: o.y_end.to_vec(),
        }
    }
}

/// A WH-family measurement (CPU f64 at some resolution, or GPU f32).
#[derive(Serialize, Clone, Default)]
pub struct WhOut {
    pub label: String,
    pub dt: f64,
    pub failed: bool,
    /// Linear-closest-approach estimate between step endpoints (the flag's
    /// estimator): local minima below 3 r_H, and the overall minimum.
    pub events: Vec<(f64, f64)>,
    pub d_min_est: Option<f64>,
    pub flagged: bool,
    pub da: f64,
    pub de: f64,
    pub deflection: f64,
    pub jacobi_rel: Option<f64>,
    /// Planet-centred tracer position and velocity at the end.
    pub r_end: [f64; 2],
    pub v_end: [f64; 2],
}

#[derive(Serialize, Clone)]
pub struct FixtureOut {
    pub id: String,
    pub family: String,
    pub chaotic: bool,
    pub designed_d: Option<f64>,
    pub duration: f64,
    pub refs: Vec<OutcomeOut>,
    pub control: OutcomeOut,
    pub wh: Vec<WhOut>,
    pub gpu: Option<WhOut>,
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
    pub fixtures: Vec<FixtureOut>,
    pub deviations: Vec<String>,
}

// ----------------------------------------------------------------- helpers

pub(crate) fn scenario_of(fx: &[&Fixture]) -> Scenario {
    let y = &fx[0].y0;
    let s = fx[0].sys;
    let mut massive = Massive::default();
    massive.push(
        BodyId(0),
        s.gm_p,
        Vec3::new(y[0], y[1], 0.0),
        Vec3::new(y[6], y[7], 0.0),
    );
    massive.push(
        BodyId(1),
        s.gm_m,
        Vec3::new(y[2], y[3], 0.0),
        Vec3::new(y[8], y[9], 0.0),
    );
    let mut tracers = Tracers::default();
    for (k, f) in fx.iter().enumerate() {
        tracers.push(
            BodyId(2 + k as u32),
            Vec3::new(f.y0[4], f.y0[5], 0.0),
            Vec3::new(f.y0[10], f.y0[11], 0.0),
        );
    }
    Scenario {
        name: format!("encounter-{}", fx[0].id),
        state: State {
            step: 0,
            massive,
            tracers,
        },
        force: ForceModel::NEWTON_NBODY,
        period: inner_period(),
        seed: None,
    }
}

pub(crate) fn elements_pc(mu: f64, r: Vec3, v: Vec3) -> (f64, f64) {
    let rn = r.norm();
    let v2 = v.norm2();
    let a = 1.0 / (2.0 / rn - v2 / mu);
    let e = ((r * (v2 - mu / rn)) - v * r.dot(v)) / mu;
    (a, e.norm())
}

/// Squared closest approach of linear motion a → b (relative positions).
pub(crate) fn closest(a: Vec3, b: Vec3) -> f64 {
    let e = b - a;
    let l2 = e.norm2();
    let s = if l2 > 0.0 {
        (-(a.dot(e)) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a + e * s).norm()
}

pub(crate) fn rel_angle(v: Vec3) -> f64 {
    v.y.atan2(v.x)
}

pub(crate) fn wrap_pi(x: f64) -> f64 {
    let mut d = x.rem_euclid(std::f64::consts::TAU);
    if d > std::f64::consts::PI {
        d = std::f64::consts::TAU - d;
    }
    d
}

/// CPU f64 WH on one fixture at `spp` steps per inner ring orbit.
pub(crate) fn run_wh(fx: &Fixture, spp: u64) -> WhOut {
    let sc = scenario_of(&[fx]);
    let n = (fx.duration / (inner_period() / spp as f64))
        .round()
        .max(1.0) as u64;
    let dt = fx.duration / n as f64;
    let mut wh = WhTracers::new(&sc.state, &sc.force, dt).expect("wh");
    let tb = wh.perturber.unwrap();
    let rh = hill();
    let (r0, v0) = (wh.r[0], wh.v[0]);
    let (a0, e0) = elements_pc(GM_PLANET, r0, v0);
    let ((_, vp0), (_, vm0)) = tb.states(0.0).unwrap();
    let ang0 = rel_angle(v0 - (vm0 - vp0));
    let c0 = fx.circular.then(|| jacobi_planet_centred(&tb, 0.0, r0, v0));
    let mut prev_rel = r0 - tb.relative(0.0).unwrap();
    let mut est: Vec<f64> = Vec::with_capacity(n as usize);
    let mut times = Vec::with_capacity(n as usize);
    for _ in 0..n {
        wh.step();
        let rel = wh.r[0] - tb.relative(wh.time()).unwrap();
        est.push(closest(prev_rel, rel));
        times.push(wh.time());
        prev_rel = rel;
    }
    let mut events = Vec::new();
    for k in 0..est.len() {
        let l = if k > 0 { est[k - 1] } else { f64::INFINITY };
        let r = if k + 1 < est.len() {
            est[k + 1]
        } else {
            f64::INFINITY
        };
        if est[k] < 3.0 * rh && est[k] <= l && est[k] < r {
            events.push((times[k], est[k]));
        }
    }
    let t = wh.time();
    let (r1, v1) = (wh.r[0], wh.v[0]);
    let failed = wh.kepler_failures > 0 || !(r1.is_finite() && v1.is_finite());
    let (a1, e1) = elements_pc(GM_PLANET, r1, v1);
    let ((_, vp1), (_, vm1)) = tb.states(t).unwrap();
    let ang1 = rel_angle(v1 - (vm1 - vp1));
    WhOut {
        label: format!("CPU f64 WH {spp}"),
        dt,
        failed,
        d_min_est: est.iter().copied().reduce(f64::min),
        flagged: est.iter().any(|&x| x < 3.0 * rh),
        events,
        da: a1 - a0,
        de: e1 - e0,
        deflection: wrap_pi(ang1 - ang0),
        jacobi_rel: c0.map(|c| ((jacobi_planet_centred(&tb, t, r1, v1) - c) / c).abs()),
        r_end: [r1.x, r1.y],
        v_end: [v1.x, v1.y],
    }
}

/// Frozen GPU f32 polar WH at 16 steps per inner orbit on a group of
/// fixtures that share their planet–moon state and duration.
pub(crate) fn run_gpu(ctx: &GpuContext, group: &[&Fixture]) -> Vec<WhOut> {
    let sc = scenario_of(group);
    let dur = group[0].duration;
    let n = (dur / (inner_period() / 16.0)).round().max(1.0) as u64;
    let res = gwh::run(
        ctx,
        Variant::Polar,
        &sc,
        n,
        1,
        dur,
        Some(3.0 * hill()),
        false,
        None,
    )
    .expect("gpu run");
    let wh = WhTracers::new(&sc.state, &sc.force, dur / n as f64).unwrap();
    let tb = wh.perturber.unwrap();
    let ((_, vp0), (_, vm0)) = tb.states(0.0).unwrap();
    let ((_, vp1), (_, vm1)) = tb.states(dur).unwrap();
    let mut flagged: BTreeMap<u32, f64> = BTreeMap::new();
    for e in &res.run.encounters {
        flagged.insert(e.tracer_id, e.min_distance);
    }
    (0..group.len())
        .map(|i| {
            let (r0, v0) = (wh.r[i], wh.v[i]);
            let (a0, e0) = elements_pc(GM_PLANET, r0, v0);
            let r1 = res.run.pos[1][i];
            let v1 = res.run.vel[1][i];
            let failed = !(r1.is_finite() && v1.is_finite());
            let (a1, e1) = elements_pc(GM_PLANET, r1, v1);
            let id = sc.state.tracers.id[i].0;
            let c0 = group[i]
                .circular
                .then(|| jacobi_planet_centred(&tb, 0.0, r0, v0));
            WhOut {
                label: "GPU f32 wh_polar 16".into(),
                dt: dur / n as f64,
                failed,
                events: Vec::new(),
                d_min_est: flagged.get(&id).copied(),
                flagged: flagged.contains_key(&id),
                da: a1 - a0,
                de: e1 - e0,
                deflection: wrap_pi(rel_angle(v1 - (vm1 - vp1)) - rel_angle(v0 - (vm0 - vp0))),
                jacobi_rel: c0.map(|c| ((jacobi_planet_centred(&tb, dur, r1, v1) - c) / c).abs()),
                r_end: [r1.x, r1.y],
                v_end: [v1.x, v1.y],
            }
        })
        .collect()
}

pub(crate) fn par_map<T: Sync, R: Send>(items: Vec<T>, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<Option<R>>> = Mutex::new((0..items.len()).map(|_| None).collect());
    std::thread::scope(|s| {
        for _ in 0..THREADS {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= items.len() {
                        break;
                    }
                    let r = f(&items[i]);
                    out.lock().unwrap()[i] = Some(r);
                }
            });
        }
    });
    out.into_inner()
        .unwrap()
        .into_iter()
        .map(|x| x.unwrap())
        .collect()
}

// --------------------------------------------------------------- criteria

fn rel_or_abs(a: f64, b: f64, rel: f64, abs: f64) -> bool {
    (a - b).abs() <= (rel * b.abs()).max(abs)
}

/// Final tracer state difference: (|Δr|/|r|, |Δv|/|v|), barycentric.
fn state_diff(a: &[f64], b: &[f64]) -> (f64, f64) {
    let dr = (a[4] - b[4]).hypot(a[5] - b[5]) / b[4].hypot(b[5]);
    let dv = (a[10] - b[10]).hypot(a[11] - b[11]) / b[10].hypot(b[11]);
    (dr, dv)
}

/// Compare two reference outcomes on O1–O4 (R1, R2). Returns the worst
/// violation description, if any.
fn compare_refs(
    a: &OutcomeOut,
    b: &OutcomeOut,
    rel: f64,
    abs: f64,
    fx: &FixtureOut,
) -> Option<String> {
    let mut bad = Vec::new();
    if a.events.len() != b.events.len() {
        bad.push(format!(
            "event count {} vs {}",
            a.events.len(),
            b.events.len()
        ));
    } else {
        for (x, y) in a.events.iter().zip(&b.events) {
            if !rel_or_abs(x.1, y.1, rel, abs) {
                bad.push(format!("d_min {:.6e} vs {:.6e}", x.1, y.1));
            }
        }
    }
    if !rel_or_abs(a.da, b.da, rel, abs) {
        bad.push(format!("Δa {:.6e} vs {:.6e}", a.da, b.da));
    }
    if !rel_or_abs(a.de, b.de, rel, abs) {
        bad.push(format!("Δe {:.6e} vs {:.6e}", a.de, b.de));
    }
    if fx.family == "F" && !rel_or_abs(a.deflection, b.deflection, rel, abs) {
        bad.push(format!("θ {:.6e} vs {:.6e}", a.deflection, b.deflection));
    }
    let (dr, dv) = state_diff(&a.y_end, &b.y_end);
    if dr > rel.max(abs) || dv > rel.max(abs) {
        bad.push(format!("final state {dr:.1e}/{dv:.1e}"));
    }
    (!bad.is_empty()).then(|| format!("{}: {}", fx.id, bad.join(", ")))
}

pub(crate) fn ks_pvalue(mut a: Vec<f64>, mut b: Vec<f64>) -> (f64, f64) {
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
    let mut p = 0.0;
    for k in 1..=100 {
        let k = k as f64;
        p += 2.0 * (-1f64).powf(k - 1.0) * (-2.0 * k * k * lam * lam).exp();
    }
    (d, p.clamp(0.0, 1.0))
}

/// Every reference integration of the fixture completed.
fn ref_ok(f: &FixtureOut) -> bool {
    f.refs.iter().all(|r| r.failure.is_none()) && f.control.failure.is_none()
}

fn part_r(fixtures: &[FixtureOut]) -> Vec<Criterion> {
    let mut out = Vec::new();
    let fams = ["G", "C", "F", "R", "S", "X"];
    for fam in fams {
        let all: Vec<&FixtureOut> = fixtures.iter().filter(|f| f.family == fam).collect();
        if all.is_empty() {
            continue;
        }
        let failed: Vec<String> = all
            .iter()
            .filter(|f| !ref_ok(f))
            .map(|f| {
                let (m, (t, d)) = f
                    .refs
                    .iter()
                    .chain(std::iter::once(&f.control))
                    .find_map(|r| r.failure.map(|x| (r.method.clone(), x)))
                    .unwrap();
                format!(
                    "{} ({m}: step underflow at t = {t:.1}, moon distance {:.1e} r_H)",
                    f.id,
                    d / hill()
                )
            })
            .collect();
        out.push(Criterion {
            id: "R0 reference completion".into(),
            family: fam.into(),
            pass: failed.is_empty(),
            detail: if failed.is_empty() {
                format!("all {} fixtures integrated by every method", all.len())
            } else {
                format!(
                    "{} of {} excluded: {}",
                    failed.len(),
                    all.len(),
                    failed.join("; ")
                )
            },
        });
        let fs: Vec<&FixtureOut> = all.into_iter().filter(|f| ref_ok(f)).collect();
        if fs.is_empty() {
            continue;
        }
        let nonchaotic: Vec<&&FixtureOut> = fs.iter().filter(|f| !f.chaotic).collect();
        // R1: BS 1e-12 vs 1e-14.
        let bad: Vec<String> = nonchaotic
            .iter()
            .filter_map(|f| compare_refs(&f.refs[1], &f.refs[2], 1e-9, 1e-12, f))
            .collect();
        out.push(Criterion {
            id: "R1 self-convergence".into(),
            family: fam.into(),
            pass: bad.is_empty(),
            detail: if bad.is_empty() {
                format!(
                    "{} fixtures within 1e-9 relative / 1e-12 absolute",
                    nonchaotic.len()
                )
            } else {
                format!(
                    "{} of {} fail: {}",
                    bad.len(),
                    nonchaotic.len(),
                    bad.iter().take(4).cloned().collect::<Vec<_>>().join("; ")
                )
            },
        });
        // R2: DP5 1e-13 vs BS 1e-14.
        let bad: Vec<String> = nonchaotic
            .iter()
            .filter_map(|f| compare_refs(&f.refs[3], &f.refs[2], 1e-8, 1e-11, f))
            .collect();
        let mut detail = if bad.is_empty() {
            format!(
                "{} fixtures within 1e-8 relative / 1e-11 absolute",
                nonchaotic.len()
            )
        } else {
            format!(
                "{} of {} fail: {}",
                bad.len(),
                nonchaotic.len(),
                bad.iter().take(4).cloned().collect::<Vec<_>>().join("; ")
            )
        };
        let chaotic: Vec<&&FixtureOut> = fs.iter().filter(|f| f.chaotic).collect();
        if !chaotic.is_empty() {
            let (d, p) = ks_pvalue(
                chaotic.iter().map(|f| f.refs[3].da).collect(),
                chaotic.iter().map(|f| f.refs[2].da).collect(),
            );
            let _ = write!(
                detail,
                "; chaotic ensemble (distribution only): KS D = {d:.3}, p = {p:.3}"
            );
        }
        out.push(Criterion {
            id: "R2 independent agreement".into(),
            family: fam.into(),
            pass: bad.is_empty(),
            detail,
        });
        // R3: invariants at 1e-14.
        let circ: Vec<&&FixtureOut> = fs
            .iter()
            .filter(|f| f.refs[2].jacobi_rel.is_some())
            .collect();
        if !circ.is_empty() {
            let jmax = circ
                .iter()
                .map(|f| f.refs[2].jacobi_rel.unwrap())
                .fold(0.0, f64::max);
            let pmax = circ
                .iter()
                .map(|f| f.refs[2].pair_err.unwrap())
                .fold(0.0, f64::max);
            out.push(Criterion {
                id: "R3 invariants".into(),
                family: fam.into(),
                pass: jmax <= 1e-11 && pmax <= 1e-10,
                detail: format!("max Jacobi drift {jmax:.1e} (≤1e-11), max pair separation error {pmax:.1e} (≤1e-10)"),
            });
        }
        // R4 analytic limits.
        if fam == "F" {
            let mut worst = 0.0f64;
            let mut d = String::new();
            for f in &fs {
                let v: f64 =
                    f.id.split("v=")
                        .nth(1)
                        .unwrap()
                        .split(' ')
                        .next()
                        .unwrap()
                        .parse()
                        .unwrap();
                let th = enc::hyperbolic_deflection(f.designed_d.unwrap(), v);
                let r = f.refs[2].deflection / th - 1.0;
                worst = worst.max(r.abs());
                let _ = write!(
                    d,
                    "{}: {:.3e} vs {:.3e} ({:+.1}%); ",
                    f.id,
                    f.refs[2].deflection,
                    th,
                    100.0 * r
                );
            }
            out.push(Criterion {
                id: "R4 analytic limit".into(),
                family: fam.into(),
                pass: worst <= 0.10,
                detail: d,
            });
        }
        if fam == "G" {
            let mut worst = 0.0f64;
            let mut d = String::new();
            for f in fs.iter().filter(|f| f.id.ends_with("6.0")) {
                let da = f.refs[2].a0 - 1.0;
                let th = enc::hill_delta_e(da);
                let r = f.refs[2].de.abs() / th - 1.0;
                worst = worst.max(r.abs());
                let _ = write!(
                    d,
                    "{}: |Δe| {:.3e} vs 2.24 q (a/Δa)² {:.3e} ({:+.1}%); ",
                    f.id,
                    f.refs[2].de.abs(),
                    th,
                    100.0 * r
                );
            }
            out.push(Criterion {
                id: "R4 analytic limit".into(),
                family: fam.into(),
                pass: worst <= 0.20,
                detail: d,
            });
        }
        // R5 design.
        if fam == "C" || fam == "F" {
            let m = fs
                .iter()
                .map(|f| f.refs[2].design_err.unwrap())
                .fold(0.0, f64::max);
            out.push(Criterion {
                id: "R5 fixture construction".into(),
                family: fam.into(),
                pass: m <= 1e-9,
                detail: format!("max relative error at t_c {m:.1e} (≤1e-9)"),
            });
        }
        // R6 controls.
        let m = fs
            .iter()
            .map(|f| f.control.da.abs().max(f.control.de.abs()))
            .fold(0.0, f64::max);
        out.push(Criterion {
            id: "R6 controls".into(),
            family: fam.into(),
            pass: m <= 1e-12,
            detail: format!("massless moon: max |Δa|, |Δe| {m:.1e} (≤1e-12); geometric minima are not deflections"),
        });
    }
    out
}

pub(crate) fn class_of(d: Option<f64>) -> &'static str {
    let rh = hill();
    match d.map(|x| x / rh) {
        None => "none (>3 r_H)",
        Some(x) if x >= 2.0 => "≥2",
        Some(x) if x >= 1.0 => "1–2",
        Some(x) if x >= 0.5 => "0.5–1",
        Some(x) if x >= 0.2 => "0.2–0.5",
        Some(_) => "<0.2",
    }
}

/// S1 and S2 (G, C, F) for one method measurement against the reference.
fn s12(w: &WhOut, r: &OutcomeOut, fam: &str) -> (bool, bool) {
    if w.failed {
        return (false, false);
    }
    let s1 = match (w.d_min_est, r.d_min) {
        (Some(a), Some(b)) => (a - b).abs() / b <= 1e-3,
        (None, None) => true,
        _ => false,
    };
    let s2 = if fam == "F" {
        (w.deflection - r.deflection).abs() <= 1e-2 * r.deflection + 1e-6
    } else {
        (w.da - r.da).abs() <= 1e-2 * r.da.abs() + 1e-8
            && (w.de - r.de).abs() <= 1e-2 * r.de.abs() + 1e-7
    };
    (s1, s2)
}

fn predictions(fixtures: &[FixtureOut]) -> Vec<Criterion> {
    let rh = hill();
    let mut out = Vec::new();
    // P1.
    let mut ok = true;
    let mut d = String::new();
    for f in fixtures
        .iter()
        .filter(|f| ["G", "C", "F"].contains(&f.family.as_str()))
    {
        let r = &f.refs[2];
        let (s1, s2) = s12(&f.wh[0], r, &f.family);
        let close = r.d_min.is_some_and(|x| x < rh);
        let far_grazer = f.family == "G" && (f.id.ends_with("4.0") || f.id.ends_with("6.0"));
        if close && s1 && s2 {
            ok = false;
            let _ = write!(d, "{} meets S1/S2 at 16 steps; ", f.id);
        }
        if far_grazer && !(s1 && s2) {
            ok = false;
            let _ = write!(d, "{} fails S1/S2 at 16 steps (S1 {s1}, S2 {s2}); ", f.id);
        }
    }
    out.push(Criterion {
        id: "P1".into(),
        family: "G,C,F".into(),
        pass: ok,
        detail: if d.is_empty() { "held".into() } else { d },
    });
    // P2.
    let mut ok = true;
    let mut d = String::new();
    for f in fixtures
        .iter()
        .filter(|f| ["G", "C", "F"].contains(&f.family.as_str()))
    {
        let r = &f.refs[2];
        if r.d_min.is_some_and(|x| x <= 0.1 * rh + 1e-15) {
            let w = f.wh.last().unwrap();
            let (s1, s2) = s12(w, r, &f.family);
            if s1 && s2 {
                ok = false;
                let _ = write!(d, "{} passes S1 and S2 at 1024 steps; ", f.id);
            }
        }
    }
    out.push(Criterion {
        id: "P2 (plateau clause)".into(),
        family: "G,C,F".into(),
        pass: ok,
        detail: if d.is_empty() {
            "held: every d_min ≤ 0.1 r_H fixture fails S1 or S2 at 1024 steps".into()
        } else {
            d
        },
    });
    // P3.
    let mut miss = 0;
    let mut n_ev = 0;
    let mut over_ok = true;
    let mut d = String::new();
    for f in fixtures.iter().filter(|f| f.gpu.is_some() && !f.chaotic) {
        let r = &f.refs[2];
        let g = f.gpu.as_ref().unwrap();
        if r.d_min.is_some() {
            n_ev += 1;
            if !g.flagged {
                miss += 1;
                let _ = write!(d, "missed {}; ", f.id);
            }
            if let (Some(est), Some(dm)) = (g.d_min_est, r.d_min)
                && f.family == "F"
            {
                {
                    let v: f64 =
                        f.id.split("v=")
                            .nth(1)
                            .unwrap()
                            .split(' ')
                            .next()
                            .unwrap()
                            .parse()
                            .unwrap();
                    if v * g.dt > dm && est / dm - 1.0 <= 0.10 {
                        over_ok = false;
                        let _ = write!(
                            d,
                            "{}: estimate only {:+.1}% off; ",
                            f.id,
                            100.0 * (est / dm - 1.0)
                        );
                    }
                }
            }
        }
    }
    out.push(Criterion {
        id: "P3".into(),
        family: "G,C,F,S,X".into(),
        pass: miss == 0 && over_ok,
        detail: format!("{miss} missed of {n_ev} reference events; {d}"),
    });
    out
}

fn part_s_baselines(fixtures: &[FixtureOut]) -> Vec<Criterion> {
    let mut out = Vec::new();
    let labels: Vec<String> = fixtures[0].wh.iter().map(|w| w.label.clone()).collect();
    for (k, label) in labels.iter().enumerate() {
        for fam in ["G", "C", "F", "X"] {
            let fs: Vec<&FixtureOut> = fixtures
                .iter()
                .filter(|f| f.family == fam && !f.chaotic)
                .collect();
            if fs.is_empty() {
                continue;
            }
            let (mut s1, mut s2, mut fails) = (0, 0, 0);
            for f in &fs {
                let (a, b) = s12(&f.wh[k], &f.refs[2], fam);
                s1 += a as usize;
                s2 += b as usize;
                fails += f.wh[k].failed as usize;
            }
            out.push(Criterion {
                id: format!("S1/S2 {label}"),
                family: fam.into(),
                pass: s1 == fs.len() && s2 == fs.len(),
                detail: format!("S1 {s1}/{n}, S2 {s2}/{n}, failures {fails}", n = fs.len()),
            });
        }
    }
    for fam in ["G", "C", "F", "S", "X"] {
        let fs: Vec<&FixtureOut> = fixtures
            .iter()
            .filter(|f| f.family == fam && f.gpu.is_some())
            .collect();
        if fs.is_empty() {
            continue;
        }
        let (mut s1, mut s2, mut fails, mut flag_ok, mut ev) = (0, 0, 0, 0, 0);
        let mut jac: Vec<f64> = Vec::new();
        for f in &fs {
            let g = f.gpu.as_ref().unwrap();
            let (a, b) = s12(g, &f.refs[2], fam);
            s1 += a as usize;
            s2 += b as usize;
            fails += g.failed as usize;
            if f.refs[2].d_min.is_some() {
                ev += 1;
                flag_ok += g.flagged as usize;
            }
            if let Some(j) = g.jacobi_rel {
                jac.push(j);
            }
        }
        jac.sort_by(f64::total_cmp);
        out.push(Criterion {
            id: "S1/S2/S3/S6/S8 GPU f32 wh_polar 16".into(),
            family: fam.into(),
            pass: false,
            detail: format!(
                "S1 {s1}/{n}, S2 {s2}/{n}, flagged {flag_ok}/{ev} reference events, failures {fails}, Jacobi median {} max {}",
                jac.get(jac.len() / 2).map(|x| format!("{x:.1e}")).unwrap_or("—".into()),
                jac.last().map(|x| format!("{x:.1e}")).unwrap_or("—".into()),
                n = fs.len()
            ),
        });
    }
    out
}

// --------------------------------------------------------------------- run

pub fn run(args: &[String]) -> ExitCode {
    let mut out: Option<PathBuf> = None;
    let mut gpu = true;
    let mut revision = 1;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out-dir" => out = it.next().map(PathBuf::from),
            "--no-gpu" => gpu = false,
            "--revision" => revision = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            x => {
                eprintln!("unknown argument {x}");
                return ExitCode::FAILURE;
            }
        }
    }
    let Some(out) = out else {
        eprintln!("--out-dir is required");
        return ExitCode::FAILURE;
    };
    match revision {
        1 => {}
        2 => return crate::encounter_v2::run(out, gpu),
        3 => return crate::encounter_v3::run(out, gpu),
        r => {
            eprintln!("unknown --revision {r} (1 = EXP-033, 2 = EXP-034, 3 = EXP-036)");
            return ExitCode::FAILURE;
        }
    }
    let started = Instant::now();
    let rh = hill();
    eprintln!("building fixtures…");
    let all = enc::fixtures();
    let refset: Vec<Fixture> = all.iter().filter(|f| f.reference).cloned().collect();
    eprintln!(
        "{} fixtures, {} in the reference set; reference and CPU WH on {THREADS} threads…",
        all.len(),
        refset.len()
    );
    let done = AtomicUsize::new(0);
    let total = refset.len();
    let mut results: Vec<FixtureOut> = par_map(refset.clone(), |fx| {
        let t0 = Instant::now();
        let refs: Vec<OutcomeOut> = REFS
            .iter()
            .map(|m| OutcomeOut::from(&enc::run_reference(fx, *m, 3.0 * rh)))
            .collect();
        let control = OutcomeOut::from(&enc::run_reference(&fx.control(), CONTROL, 3.0 * rh));
        let wh: Vec<WhOut> = SPP.iter().map(|&s| run_wh(fx, s)).collect();
        let k = done.fetch_add(1, Ordering::Relaxed) + 1;
        if k.is_multiple_of(32) || k == total {
            eprintln!("  {k}/{total} ({:.0} s)", started.elapsed().as_secs_f64());
        }
        FixtureOut {
            id: fx.id.clone(),
            family: fx.family.name().into(),
            chaotic: fx.chaotic,
            designed_d: fx.designed_d,
            duration: fx.duration,
            refs,
            control,
            wh,
            gpu: None,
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
                // Single-tracer groups for G, C, F; whole families for S, X.
                for fam in [Family::G, Family::C, Family::F] {
                    for fx in all.iter().filter(|f| f.family == fam) {
                        let g = run_gpu(&ctx, &[fx]);
                        results[by_id[&fx.id]].gpu = Some(g[0].clone());
                    }
                }
                for fam in [Family::S, Family::X] {
                    let group: Vec<&Fixture> = all.iter().filter(|f| f.family == fam).collect();
                    let g = run_gpu(&ctx, &group);
                    for (fx, w) in group.iter().zip(g) {
                        if let Some(&i) = by_id.get(&fx.id) {
                            results[i].gpu = Some(w);
                        }
                    }
                }
            }
            Err(e) => eprintln!("no GPU ({e}); GPU baseline skipped"),
        }
    }

    let qualified: Vec<FixtureOut> = results.iter().filter(|f| ref_ok(f)).cloned().collect();
    let b = Baseline {
        schema: "cosmos-bench/exp-033/v1".into(),
        metadata: metadata::collect(),
        adapter,
        protocol: "docs/validation/encounter-protocol.md".into(),
        hill_radius: rh,
        dt16: inner_period() / 16.0,
        part_r: part_r(&results),
        predictions: predictions(&qualified),
        part_s_on_baselines: part_s_baselines(&qualified),
        fixtures: results,
        deviations: vec![
            "R6's 'no O1 events' clause is ill-posed: a massless moon still has geometric distance minima. It is evaluated as no deflection (|Δa|, |Δe| ≤ 1e-12); the minima are reported.".into(),
            "The GPU baseline (Part B) covers G, C, F, S and X; R (2,000 periods) is CPU WH only.".into(),
            "Part B WH runs use one tracer per fixture; GPU runs group S (4,096) and X (256), whose fixtures share the planet–moon state and duration. Only the S reference subsample is scored.".into(),
            "The protocol did not anticipate reference integration failure: with point masses and no moon radius, a tracer can pass close enough to the moon that the adaptive step underflows (1e-14). Such fixtures are recorded under R0 with the time and moon distance and excluded from R1–R6, Part B and Part S (the protocol's rule for a fixture whose reference is not qualified).".into(),
        ],
    };
    std::fs::create_dir_all(&out).expect("mkdir");
    std::fs::write(
        out.join("baseline.json"),
        serde_json::to_string(&b).expect("json") + "\n",
    )
    .expect("write");
    figures(&b, &out);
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

// ---------------------------------------------------------------- reports

pub(crate) fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

pub(crate) fn sci(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.2e}")
    } else {
        "—".into()
    }
}

/// Relative error measures of a WH measurement against the reference.
fn errs(w: &WhOut, r: &OutcomeOut, fam: &str) -> (f64, f64, f64) {
    if w.failed {
        return (f64::INFINITY, f64::INFINITY, f64::INFINITY);
    }
    let ed = match (w.d_min_est, r.d_min) {
        (Some(a), Some(b)) => (a - b).abs() / b,
        (None, None) => 0.0,
        _ => f64::INFINITY,
    };
    let ee = if fam == "F" {
        (w.deflection - r.deflection).abs() / r.deflection.max(1e-300)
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
        "# EXP-033 Parts R and B (generated)\n\nGenerated by `cosmos-bench encounter`. Protocol: [encounter-protocol.md](../../../docs/validation/encounter-protocol.md). r_H = {:.6}; production step Δt₁₆ = {:.5}.\n",
        b.hill_radius, b.dt16
    );
    md.push_str("## Part R: reference qualification\n\n| Criterion | Family | Result | Detail |\n|---|---|---|---|\n");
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
    md.push_str("\n## Pre-registered predictions\n\n| Prediction | Families | Result | Detail |\n|---|---|---|---|\n");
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
    md.push_str("\n## Part B: current paths against the reference (BS 1e-14)\n\nMedian (max) relative errors by family and reference closest-approach class (d_min / r_H). d_min is the method's linear-closest-approach estimate; Δe is the deflection angle for F. Errors use floors of 1e-7 (Δe) and 1e-8 (Δa) in the denominator. ∞ marks failed runs.\n\n| Family | Class | n | Method | d_min err | Δe (θ) err | Δa err | Flagged | Failures |\n|---|---|---:|---|---|---|---|---:|---:|\n");
    let fams = ["G", "C", "F", "R", "S", "X"];
    let classes = ["none (>3 r_H)", "≥2", "1–2", "0.5–1", "0.2–0.5", "<0.2"];
    for fam in fams {
        for cl in classes {
            let fs: Vec<&FixtureOut> = b
                .fixtures
                .iter()
                .filter(|f| {
                    f.family == fam && !f.chaotic && ref_ok(f) && class_of(f.refs[2].d_min) == cl
                })
                .collect();
            if fs.is_empty() {
                continue;
            }
            let n_methods = fs[0].wh.len() + usize::from(fs[0].gpu.is_some());
            for k in 0..n_methods {
                let ws: Vec<(&WhOut, &OutcomeOut)> = fs
                    .iter()
                    .filter_map(|f| {
                        let w = if k < f.wh.len() {
                            Some(&f.wh[k])
                        } else {
                            f.gpu.as_ref()
                        };
                        w.map(|w| (w, &f.refs[2]))
                    })
                    .collect();
                if ws.is_empty() {
                    continue;
                }
                if k > 0 && k < fs[0].wh.len() - 1 && k != 2 && k != 4 {
                    continue; // table shows 16, 64, 256, 1024 and GPU; JSON has all
                }
                let e: Vec<(f64, f64, f64)> = ws.iter().map(|(w, r)| errs(w, r, fam)).collect();
                let fmt = |v: Vec<f64>| {
                    let mx = v.iter().copied().fold(0.0, f64::max);
                    format!("{} ({})", sci(median(v)), sci(mx))
                };
                let flagged = ws.iter().filter(|(w, _)| w.flagged).count();
                let failures = ws.iter().filter(|(w, _)| w.failed).count();
                let _ = writeln!(
                    md,
                    "| {fam} | {cl} | {} | {} | {} | {} | {} | {flagged} | {failures} |",
                    ws.len(),
                    ws[0].0.label,
                    fmt(e.iter().map(|x| x.0).collect()),
                    fmt(e.iter().map(|x| x.1).collect()),
                    fmt(e.iter().map(|x| x.2).collect()),
                );
            }
        }
    }
    md.push_str("\n## Part S criteria evaluated on the baselines (information only)\n\n| Criterion | Family | All pass | Detail |\n|---|---|---|---|\n");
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
    md.push_str("\n## Reference cost\n\n| Family | Fixtures | BS 1e-14 steps (median) | f evals (median) | DP5 1e-13 steps (median) | wall s per fixture (median, all runs) |\n|---|---:|---:|---:|---:|---:|\n");
    for fam in fams {
        let fs: Vec<&FixtureOut> = b.fixtures.iter().filter(|f| f.family == fam).collect();
        if fs.is_empty() {
            continue;
        }
        let _ = writeln!(
            md,
            "| {fam} | {} | {:.0} | {:.0} | {:.0} | {:.2} |",
            fs.len(),
            median(fs.iter().map(|f| f.refs[2].steps as f64).collect()),
            median(fs.iter().map(|f| f.refs[2].fevals as f64).collect()),
            median(fs.iter().map(|f| f.refs[3].steps as f64).collect()),
            median(fs.iter().map(|f| f.wall_s).collect()),
        );
    }
    md.push_str("\n## Deviations\n\n");
    for d in &b.deviations {
        let _ = writeln!(md, "- {d}");
    }
    md
}

fn figures(b: &Baseline, dir: &Path) {
    // WH Δe error against Δt for C fixtures by designed distance.
    let mut p = Plot::new(
        "CPU f64 WH through designed close encounters (C, κ = 3, s = +1)",
        "steps per inner ring orbit",
        "relative Δe error",
    );
    p.log_y = true;
    p.markers = true;
    for (i, f) in b
        .fixtures
        .iter()
        .filter(|f| f.family == "C" && f.id.contains("κ=3 s=+1"))
        .enumerate()
    {
        let pts: Vec<(f64, f64)> =
            f.wh.iter()
                .zip(SPP)
                .map(|(w, s)| (s as f64, errs(w, &f.refs[2], "C").1.clamp(1e-12, 1e6)))
                .collect();
        p.series
            .push(Series::new(f.id.clone(), pts, PALETTE[i % PALETTE.len()]));
    }
    p.save(&dir.join("fig-b1-wh-convergence.svg"));
    // Estimated d_min error against reference d_min.
    let mut p = Plot::new(
        "Closest-approach estimate (linear, step endpoints) against the reference",
        "reference d_min / r_H",
        "relative d_min error",
    );
    p.log_y = true;
    p.markers = true;
    let rh = b.hill_radius;
    for (k, (label, pick)) in [("CPU WH 16", 0usize), ("CPU WH 256", 4), ("CPU WH 1024", 5)]
        .iter()
        .enumerate()
    {
        let mut pts: Vec<(f64, f64)> = b
            .fixtures
            .iter()
            .filter(|f| ["G", "C", "F"].contains(&f.family.as_str()))
            .filter_map(|f| {
                let r = f.refs[2].d_min?;
                let w = &f.wh[*pick];
                let e = errs(w, &f.refs[2], &f.family).0;
                e.is_finite().then_some((r / rh, e.max(1e-12)))
            })
            .collect();
        pts.sort_by(|a, b| a.0.total_cmp(&b.0));
        p.series.push(Series::new(*label, pts, PALETTE[k]).thin());
    }
    p.save(&dir.join("fig-b2-dmin-estimate.svg"));
}
