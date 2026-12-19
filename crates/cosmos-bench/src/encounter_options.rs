//! EXP-037: encounter options D and E (docs/validation/encounter-options-protocol.md).
//!
//! ```text
//! cosmos-bench encounter-proto run --out-dir research/archive/EXP-037
//! ```
//!
//! Reference outcomes are EXP-036's, read from its sealed archive; only the
//! R horseshoe turnarounds (unlimited event radius) are integrated here.

use crate::encounter::{median, par_map, sci};
use crate::encounter_proto::{ProtoOut, round_trip_rv, run_proto_r};
use crate::encounter_v3::{fisher, window_of};
use crate::metadata::{self, Metadata};
use cosmos_core::Vec3;
use cosmos_core::scenario::ring_fixture;
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::RingSim;
use cosmos_reference::encounter::{self as enc, Family, Fixture, Method, RefOpts, hill};
use cosmos_reference::hybrid::{Config, Hybrid, Log, Scheme, Tracer};
use cosmos_reference::wh::WhTracers;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

pub(crate) const FLAG: f64 = 5.0;
pub(crate) const SPP: u64 = 16;

pub(crate) fn sch_d() -> Scheme {
    Scheme::D { tol: 1e-11 }
}
fn sch_e() -> Scheme {
    Scheme::E {
        sub: 16,
        r_switch: hill(),
    }
}
pub(crate) fn sch_dref() -> Scheme {
    Scheme::D { tol: 1e-13 }
}
fn sch_c() -> Scheme {
    Scheme::C {
        r_in: 0.5 * hill(),
        r_out: 5.0 * hill(),
        tol: 1e-14,
    }
}

/// The schemes a run scores: WH first, candidates, D_ref last.
pub(crate) struct Study {
    pub(crate) id: &'static str,
    pub(crate) names: Vec<&'static str>,
    pub(crate) schemes: Vec<Scheme>,
}

pub(crate) static STUDY: std::sync::OnceLock<Study> = std::sync::OnceLock::new();

pub(crate) fn study() -> &'static Study {
    STUDY.get_or_init(|| Study {
        id: "EXP-037",
        names: vec!["WH", "D", "E", "D_ref"],
        schemes: vec![Scheme::Wh, sch_d(), sch_e(), sch_dref()],
    })
}

pub(crate) fn names() -> &'static [&'static str] {
    &study().names
}

pub(crate) fn schemes() -> Vec<Scheme> {
    study().schemes.clone()
}

/// Candidates measured in Part P (EXP-040 measures D, DG and DG-R1).
pub(crate) fn perf_cands() -> Vec<usize> {
    cands()
        .filter(|&k| study().id != "EXP-040" || ["D", "DG", "DG-R1"].contains(&names()[k]))
        .collect()
}

/// Index of D_ref.
pub(crate) fn dref() -> usize {
    study().names.len() - 1
}

/// Indices of the candidates.
pub(crate) fn cands() -> std::ops::Range<usize> {
    1..dref()
}

// ---------------------------------------------------------------- reference

#[derive(Clone, Debug, Serialize)]
pub struct Ref {
    pub sensitive: bool,
    pub collisional: bool,
    pub events: Vec<(f64, f64)>,
    pub da: f64,
    pub de: f64,
    pub jacobi: Option<f64>,
    pub hit: Option<(f64, f64, f64)>,
    pub theta2: Option<f64>,
    pub ctrl_window: Option<([f64; 2], [f64; 2])>,
}

impl Ref {
    fn d_min(&self) -> Option<f64> {
        self.events.iter().map(|e| e.1).reduce(f64::min)
    }
}

pub(crate) fn load_refs() -> BTreeMap<String, Ref> {
    let text = std::fs::read_to_string("research/archive/EXP-036/baseline.json")
        .expect("EXP-036 archive (run from the repository root)");
    let v: serde_json::Value = serde_json::from_str(&text).expect("json");
    let mut out = BTreeMap::new();
    for f in v["fixtures"].as_array().unwrap() {
        let r = &f["refs"][2];
        let ctrl = if f["family"] == "F" {
            serde_json::from_value(f["controls"][2]["window_v"].clone()).ok()
        } else {
            None
        };
        out.insert(
            f["id"].as_str().unwrap().to_string(),
            Ref {
                sensitive: f["sensitive"].as_bool().unwrap(),
                collisional: f["collisional"].as_bool().unwrap(),
                events: serde_json::from_value(r["events"].clone()).unwrap(),
                da: r["da"].as_f64().unwrap(),
                de: r["de"].as_f64().unwrap(),
                jacobi: r["jacobi_rel"].as_f64(),
                hit: serde_json::from_value(r["hit"].clone()).unwrap(),
                theta2: f["theta2"][2].as_f64(),
                ctrl_window: ctrl,
            },
        );
    }
    out
}

// --------------------------------------------------------------- per fixture

/// (Δa, Δe, θ″, failed) of one convergence run.
pub type ConvPoint = (f64, f64, Option<f64>, bool);
/// (scheme, turnarounds as (t, d), failed).
pub type SchemeTurns = (String, Vec<(f64, f64)>, bool);

#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub id: String,
    pub family: String,
    pub radius: f64,
    /// WH, D, E, D_ref at 16 steps.
    pub runs: Vec<ProtoOut>,
    /// θ″ for WH, D, E, D_ref (F only).
    pub theta2: Vec<Option<f64>>,
    /// D and E at 32, 64 and 128 steps (G, C, F): (Δa, Δe, θ″, failed).
    pub conv: Vec<Vec<ConvPoint>>,
    /// D_ref with the bulk at 1,024 steps (fidelity check).
    pub fidelity: Option<ProtoOut>,
    pub fidelity_theta2: Option<f64>,
}

fn signed_rot(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1])
}

fn theta2_of(fx: &Fixture, r: &Ref, scheme: Scheme, spp: u64) -> Option<f64> {
    let (ta, tb) = window_of(fx)?;
    let (c0, c1) = r.ctrl_window?;
    let a = run_proto_r(fx, scheme, FLAG, spp, Some(ta));
    let b = run_proto_r(fx, scheme, FLAG, spp, Some(tb));
    if a.failed || b.failed {
        return None;
    }
    Some((signed_rot(a.v_rel_end, b.v_rel_end) - signed_rot(c0, c1)).abs())
}

fn run_fixture(fx: &Fixture, r: &Ref) -> Row {
    let runs: Vec<ProtoOut> = schemes()
        .iter()
        .map(|&s| run_proto_r(fx, s, FLAG, SPP, None))
        .collect();
    let f = fx.family == Family::F;
    let theta2 = schemes()
        .iter()
        .map(|&s| f.then(|| theta2_of(fx, r, s, SPP)).flatten())
        .collect();
    let gcf = matches!(fx.family, Family::G | Family::C | Family::F);
    let conv = if gcf {
        cands()
            .map(|k| schemes()[k])
            .map(|s| {
                [32u64, 64, 128]
                    .iter()
                    .map(|&spp| {
                        let o = run_proto_r(fx, s, FLAG, spp, None);
                        let th = f.then(|| theta2_of(fx, r, s, spp)).flatten();
                        (o.da, o.de, th, o.failed)
                    })
                    .collect()
            })
            .collect()
    } else {
        Vec::new()
    };
    let fid = matches!(
        fx.family,
        Family::G | Family::C | Family::F | Family::X | Family::Hs
    );
    Row {
        id: fx.id.clone(),
        family: fx.family.name().into(),
        radius: fx.radius,
        runs,
        theta2,
        conv,
        fidelity: fid.then(|| run_proto_r(fx, sch_dref(), FLAG, 1024, None)),
        fidelity_theta2: (fid && f)
            .then(|| theta2_of(fx, r, sch_dref(), 1024))
            .flatten(),
    }
}

// ------------------------------------------------------------------ scoring

#[derive(Serialize)]
pub struct Criterion {
    pub id: String,
    pub family: String,
    pub scheme: String,
    pub pass: bool,
    pub detail: String,
}

pub(crate) fn within(a: f64, b: f64, rel: f64, abs: f64) -> bool {
    (a - b).abs() <= rel * b.abs() + abs
}

pub(crate) fn ang(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(std::f64::consts::TAU);
    d.min(std::f64::consts::TAU - d)
}

/// A comparison target: the reference (Layer A) or D_ref (Layer B).
pub(crate) struct Target {
    first: Option<f64>,
    d_min: Option<f64>,
    da: f64,
    de: f64,
    theta2: Option<f64>,
    hit: Option<(f64, f64, f64)>,
}

pub(crate) fn target_ref(r: &Ref) -> Target {
    Target {
        first: r.events.first().map(|e| e.1),
        d_min: r.d_min(),
        da: r.da,
        de: r.de,
        theta2: r.theta2,
        hit: r.hit,
    }
}

pub(crate) fn target_run(o: &ProtoOut, th: Option<f64>) -> Target {
    Target {
        first: o.first(),
        d_min: o.d_min_est,
        da: o.da,
        de: o.de,
        theta2: th,
        hit: o.hit,
    }
}

/// S1 for one measurement: None when outside the population.
pub(crate) fn s1(fam: &str, sens: bool, o: &ProtoOut, t: &Target) -> Option<bool> {
    if !["G", "C", "F", "X"].contains(&fam) {
        return None;
    }
    let rh = hill();
    let (est, truth) = if sens {
        (o.first(), t.first)
    } else {
        (o.d_min_est, t.d_min)
    };
    let d = truth.filter(|&d| d >= 0.05 * rh)?;
    Some(!o.failed && est.is_some_and(|x| (x - d).abs() / d <= 1e-3))
}

/// S2 for one measurement: None when outside the population.
pub(crate) fn s2(fam: &str, sens: bool, o: &ProtoOut, th: Option<f64>, t: &Target) -> Option<bool> {
    if sens || t.hit.is_some() || !["G", "C", "F", "X"].contains(&fam) {
        return None;
    }
    if o.failed || o.hit.is_some() {
        return Some(false);
    }
    Some(if fam == "F" {
        match (th, t.theta2) {
            (Some(x), Some(y)) => (x - y).abs() <= 1e-2 * y + 1e-6,
            _ => false,
        }
    } else {
        within(o.da, t.da, 1e-2, 1e-8) && within(o.de, t.de, 1e-2, 1e-7)
    })
}

/// S11 for one absorbed measurement.
pub(crate) fn s11(radius: f64, o: &ProtoOut, t: &Target) -> Option<bool> {
    let h = t.hit?;
    Some(
        o.hit
            .is_some_and(|x| (x.0 - h.0).abs() <= 1e-3 * radius / h.2 && ang(x.1, h.1) <= 1e-3),
    )
}

pub(crate) struct Tally {
    pass: usize,
    n: usize,
    bad: Vec<String>,
}

impl Tally {
    fn new() -> Self {
        Tally {
            pass: 0,
            n: 0,
            bad: Vec::new(),
        }
    }
    fn add(&mut self, id: &str, v: Option<bool>) {
        if let Some(ok) = v {
            self.n += 1;
            if ok {
                self.pass += 1;
            } else if self.bad.len() < 4 {
                self.bad.push(id.to_string());
            }
        }
    }
    fn ok(&self) -> bool {
        self.pass == self.n
    }
    fn detail(&self) -> String {
        format!(
            "{}/{}{}",
            self.pass,
            self.n,
            if self.bad.is_empty() {
                String::new()
            } else {
                format!(" (fails: {})", self.bad.join(", "))
            }
        )
    }
}

const SCORED: [&str; 8] = ["G", "C", "F", "X", "S", "HS", "HR", "H"];

/// Layer A (against the reference) or Layer B (against D_ref).
fn layer(rows: &[Row], refs: &BTreeMap<String, Ref>, b: bool) -> Vec<Criterion> {
    let mut out = Vec::new();
    for (k, name) in names().iter().enumerate() {
        if b && k == dref() {
            continue;
        }
        for fam in SCORED {
            let rs: Vec<&Row> = rows.iter().filter(|r| r.family == fam).collect();
            if rs.is_empty() {
                continue;
            }
            let (mut t1, mut t2, mut t11, mut t10) =
                (Tally::new(), Tally::new(), Tally::new(), Tally::new());
            let (mut sens_abs, mut sens_ref, mut sens_n) = (0, 0, 0);
            let mut fails = 0;
            for r in &rs {
                let rf = &refs[&r.id];
                let o = &r.runs[k];
                fails += o.failed as usize;
                let t = if b {
                    target_run(&r.runs[dref()], r.theta2[dref()])
                } else {
                    target_ref(rf)
                };
                t1.add(&r.id, s1(fam, rf.sensitive, o, &t));
                t2.add(&r.id, s2(fam, rf.sensitive, o, r.theta2[k], &t));
                if r.radius > 0.0 {
                    if rf.sensitive || fam == "HR" {
                        sens_n += 1;
                        sens_abs += o.hit.is_some() as usize;
                        sens_ref += t.hit.is_some() as usize;
                    } else {
                        t10.add(&r.id, Some(o.hit.is_some() == t.hit.is_some()));
                        t11.add(&r.id, s11(r.radius, o, &t));
                    }
                }
            }
            let mut push = |id: &str, pass: bool, detail: String| {
                out.push(Criterion {
                    id: format!("{}{id}", if b { "B·" } else { "A·" }),
                    family: fam.into(),
                    scheme: name.to_string(),
                    pass,
                    detail,
                })
            };
            if t1.n > 0 {
                push("S1", t1.ok(), t1.detail());
            }
            if t2.n > 0 {
                push("S2", t2.ok(), t2.detail());
            }
            if t10.n > 0 || sens_n > 0 {
                let p = if sens_n > 0 {
                    fisher(sens_abs, sens_n, sens_ref, sens_n)
                } else {
                    1.0
                };
                push(
                    "S10",
                    t10.ok() && p >= 0.01,
                    format!(
                        "non-sensitive {}; sensitive/ensemble absorbed {sens_abs} vs {sens_ref} of {sens_n}, Fisher p = {p:.3}",
                        t10.detail()
                    ),
                );
            }
            if t11.n > 0 {
                push("S11", t11.ok(), t11.detail());
            }
            if !b {
                push(
                    "S8 (reference set)",
                    fails == 0,
                    format!("{fails} failures"),
                );
            }
        }
    }
    out
}

fn s3(rows: &[Row], refs: &BTreeMap<String, Ref>) -> Vec<Criterion> {
    let mut out = Vec::new();
    for (k, name) in names().iter().enumerate().take(dref()) {
        for fam in ["G", "C", "F", "S", "HS"] {
            let j: Vec<f64> = rows
                .iter()
                .filter(|r| r.family == fam)
                .filter(|r| {
                    let rf = &refs[&r.id];
                    !rf.sensitive && rf.hit.is_none() && r.runs[k].hit.is_none()
                })
                .map(|r| {
                    if r.runs[k].failed {
                        f64::INFINITY
                    } else {
                        r.runs[k].jacobi_rel.unwrap_or(f64::INFINITY)
                    }
                })
                .collect();
            if j.is_empty() {
                continue;
            }
            let (m, x) = (median(j.clone()), j.iter().cloned().fold(0.0, f64::max));
            out.push(Criterion {
                id: "A·S3".into(),
                family: fam.into(),
                scheme: name.to_string(),
                pass: m <= 1e-7 && x <= 1e-6,
                detail: format!(
                    "median {} (≤ 1e-7), max {} (≤ 1e-6) over {}",
                    sci(m),
                    sci(x),
                    j.len()
                ),
            });
        }
    }
    out
}

fn s6(rows: &[Row], refs: &BTreeMap<String, Ref>) -> Vec<Criterion> {
    let rh = hill();
    let mut out = Vec::new();
    for (k, name) in names().iter().enumerate().take(dref()) {
        let (mut ok, mut n, mut late, mut miss) = (0, 0, Vec::new(), Vec::new());
        for r in rows {
            let rf = &refs[&r.id];
            // Sensitive fixtures are compared on their first event only
            // (EXP-034 V4): later events are not reproducible point-wise.
            let take = if rf.sensitive { 1 } else { usize::MAX };
            for ev in rf.events.iter().filter(|e| e.1 < 3.0 * rh).take(take) {
                n += 1;
                let sp = r.runs[k]
                    .flag_spans
                    .iter()
                    .find(|s| s.0 <= ev.0 && ev.0 <= s.1);
                match sp {
                    Some(s) if s.2 >= 2.0 * rh => ok += 1,
                    Some(_) => {
                        if late.len() < 4 {
                            late.push(r.id.clone())
                        }
                    }
                    None => {
                        if miss.len() < 4 {
                            miss.push(r.id.clone())
                        }
                    }
                }
            }
        }
        out.push(Criterion {
            id: "A·S6".into(),
            family: "all scored".into(),
            scheme: name.to_string(),
            pass: ok == n,
            detail: format!(
                "{ok}/{n} reference events in a flagged step that started at ≥ 2 r_H; missed: {:?}; late: {:?}",
                miss, late
            ),
        });
    }
    out
}

/// S5 for D (k = 0) and E (k = 1).
fn s5(rows: &[Row], refs: &BTreeMap<String, Ref>) -> Vec<Criterion> {
    let mut out = Vec::new();
    let dts: Vec<f64> = [16.0, 32.0, 64.0, 128.0].iter().map(|s| 1.0 / s).collect();
    for (j, k) in cands().enumerate() {
        let name = names()[k];
        let mut med = Vec::new();
        for level in 0..4 {
            let mut errs = Vec::new();
            for r in rows.iter().filter(|r| !r.conv.is_empty()) {
                let rf = &refs[&r.id];
                if rf.sensitive || rf.hit.is_some() {
                    continue;
                }
                let (da, de, th, failed) = if level == 0 {
                    let o = &r.runs[k];
                    (o.da, o.de, r.theta2[k], o.failed)
                } else {
                    r.conv[j][level - 1]
                };
                if failed {
                    errs.push(f64::INFINITY);
                    continue;
                }
                if r.family == "F" {
                    if let (Some(x), Some(y)) = (th, rf.theta2) {
                        errs.push((x - y).abs() / (1e-2 * y + 1e-6));
                    }
                } else {
                    errs.push((da - rf.da).abs() / (1e-2 * rf.da.abs() + 1e-8));
                    errs.push((de - rf.de).abs() / (1e-2 * rf.de.abs() + 1e-7));
                }
            }
            med.push(median(errs));
        }
        let (xs, ys): (Vec<f64>, Vec<f64>) = dts
            .iter()
            .zip(&med)
            .map(|(d, m)| (d.ln(), m.max(1e-300).ln()))
            .unzip();
        let mx = xs.iter().sum::<f64>() / 4.0;
        let my = ys.iter().sum::<f64>() / 4.0;
        let slope = xs
            .iter()
            .zip(&ys)
            .map(|(x, y)| (x - mx) * (y - my))
            .sum::<f64>()
            / xs.iter().map(|x| (x - mx).powi(2)).sum::<f64>();
        out.push(Criterion {
            id: "A·S5".into(),
            family: "G, C, F".into(),
            scheme: name.to_string(),
            pass: slope >= 1.5 && med[3] <= 1.0,
            detail: format!(
                "median S2-normalized error at 16/32/64/128 steps: {}; slope {slope:.2} (≥ 1.5); at 128 ≤ 1",
                med.iter().map(|m| sci(*m)).collect::<Vec<_>>().join(" / ")
            ),
        });
    }
    out
}

/// D_ref with the bulk at 1,024 steps against the reference (reported).
fn fidelity(rows: &[Row], refs: &BTreeMap<String, Ref>) -> Vec<Criterion> {
    let mut out = Vec::new();
    for fam in ["G", "C", "F", "X", "HS"] {
        let (mut t1, mut t2, mut t11) = (Tally::new(), Tally::new(), Tally::new());
        for r in rows.iter().filter(|r| r.family == fam) {
            let Some(o) = &r.fidelity else { continue };
            let rf = &refs[&r.id];
            let t = target_ref(rf);
            t1.add(&r.id, s1(fam, rf.sensitive, o, &t));
            t2.add(&r.id, s2(fam, rf.sensitive, o, r.fidelity_theta2, &t));
            if !rf.sensitive && r.radius > 0.0 {
                t11.add(&r.id, s11(r.radius, o, &t));
            }
        }
        out.push(Criterion {
            id: "fidelity D_ref 1024".into(),
            family: fam.into(),
            scheme: "D_ref".into(),
            pass: t1.ok() && t2.ok() && t11.ok(),
            detail: format!(
                "S1 {}; S2 {}; S11 {}",
                t1.detail(),
                t2.detail(),
                t11.detail()
            ),
        });
    }
    out
}

// --------------------------------------------------------- horseshoes (S4)

#[derive(Serialize, Clone)]
pub struct Turnarounds {
    pub id: String,
    pub reference: Vec<(f64, f64)>,
    pub schemes: Vec<SchemeTurns>,
}

/// Local minima of the moon distance at any distance: from the fallback
/// where a flagged step recorded one, otherwise from the Hermite
/// interpolant of the step's endpoints.
fn proto_turnarounds(fx: &Fixture, scheme: Scheme) -> (Vec<(f64, f64)>, bool) {
    let sc = crate::encounter::scenario_of(&[fx]);
    let (n, dt) = crate::encounter_proto::grid(fx.duration, SPP);
    let wh = WhTracers::new(&sc.state, &sc.force, dt).unwrap();
    let hy = Hybrid::new(
        Config {
            scheme,
            r_flag: FLAG * hill(),
            radius: 0.0,
        },
        wh.perturber.unwrap(),
    );
    let mut tr = Tracer {
        r: wh.r[0],
        v: wh.v[0],
        alive: true,
    };
    let mut log = Log::default();
    let mut out = Vec::new();
    let rel = |t: f64, tr: &Tracer| {
        let (rm, vm) = hy.moon_state(t);
        (tr.r - rm, tr.v - vm)
    };
    let (mut a0, mut b0) = rel(0.0, &tr);
    for k in 0..n {
        let (ta, tb) = (k as f64 * dt, (k + 1) as f64 * dt);
        let m0 = log.minima.len();
        hy.step(ta, tb, dt, &mut tr, &mut log);
        if log.failed {
            return (out, true);
        }
        let (a1, b1) = rel(tb, &tr);
        if a0.dot(b0) < 0.0 && a1.dot(b1) >= 0.0 {
            if log.minima.len() > m0 {
                let m = log.minima[m0..]
                    .iter()
                    .cloned()
                    .fold((0.0, f64::INFINITY), |x, y| if y.1 < x.1 { y } else { x });
                out.push(m);
            } else {
                let mut best = (ta, f64::INFINITY);
                for j in 0..=64 {
                    let s = j as f64 / 64.0;
                    let (s2, s3) = (s * s, s * s * s);
                    let p: Vec3 = a0 * (2.0 * s3 - 3.0 * s2 + 1.0)
                        + b0 * (dt * (s3 - 2.0 * s2 + s))
                        + a1 * (-2.0 * s3 + 3.0 * s2)
                        + b1 * (dt * (s3 - s2));
                    if p.norm() < best.1 {
                        best = (ta + s * dt, p.norm());
                    }
                }
                out.push(best);
            }
        }
        (a0, b0) = (a1, b1);
    }
    (out, false)
}

fn s4(fixtures: &[Fixture]) -> (Vec<Criterion>, Vec<Turnarounds>) {
    let hs: Vec<Fixture> = fixtures
        .iter()
        .filter(|f| f.family == Family::R && !f.chaotic)
        .cloned()
        .collect();
    let res = par_map(hs.clone(), |fx| {
        let r = enc::run_reference_with(
            fx,
            Method::Bs { tol: 1e-14 },
            10.0,
            RefOpts {
                relative: true,
                ..Default::default()
            },
        );
        let reference: Vec<(f64, f64)> = r.events.iter().map(|e| (e.t, e.d)).collect();
        let schemes = schemes()
            .iter()
            .take(dref())
            .zip(names())
            .map(|(&s, &n)| {
                let (t, f) = proto_turnarounds(fx, s);
                (n.to_string(), t, f)
            })
            .collect();
        Turnarounds {
            id: fx.id.clone(),
            reference,
            schemes,
        }
    });
    let mut out = Vec::new();
    for (k, name) in names().iter().enumerate().take(dref()) {
        let mut ok = true;
        let mut detail = Vec::new();
        for t in &res {
            let (_, p, failed) = &t.schemes[k];
            let r = &t.reference;
            let spacing = if r.len() > 1 {
                (r[r.len() - 1].0 - r[0].0) / (r.len() - 1) as f64
            } else {
                f64::INFINITY
            };
            let mut worst_d = 0.0f64;
            let mut worst_t = 0.0f64;
            let same = p.len() == r.len() && !failed;
            if same {
                for (a, b) in p.iter().zip(r) {
                    worst_d = worst_d.max((a.1 - b.1).abs() / b.1);
                    worst_t = worst_t.max((a.0 - b.0).abs() / spacing);
                }
            }
            let pass = same && worst_d <= 0.01 && worst_t <= 0.01;
            ok &= pass;
            detail.push(format!(
                "{}: {} vs {} turnarounds, worst d {:.2e}, worst t {:.2e} of spacing {:.1}",
                t.id,
                p.len(),
                r.len(),
                worst_d,
                worst_t,
                spacing
            ));
        }
        out.push(Criterion {
            id: "A·S4".into(),
            family: "R horseshoes".into(),
            scheme: name.to_string(),
            pass: ok,
            detail: detail.join("; "),
        });
    }
    (out, res)
}

// ------------------------------------------------------- S7, S8 (4,096)

fn full_population(fixtures: &[Fixture]) -> Vec<Criterion> {
    let mut out = Vec::new();
    for fam in [Family::S, Family::Hs] {
        let all: Vec<Fixture> = fixtures
            .iter()
            .filter(|f| f.family == fam)
            .cloned()
            .collect();
        let runs = par_map(all.clone(), |fx| {
            schemes()
                .iter()
                .take(dref())
                .map(|&s| run_proto_r(fx, s, FLAG, SPP, None))
                .collect::<Vec<_>>()
        });
        for k in cands() {
            let name = names()[k];
            let (mut never, mut same, mut fails) = (0, 0, 0);
            for r in &runs {
                let o = &r[k];
                fails += o.failed as usize;
                if o.flagged_steps == 0 {
                    never += 1;
                    same += (o.r_end == r[0].r_end && o.v_end == r[0].v_end) as usize;
                }
            }
            out.push(Criterion {
                id: "A·S7".into(),
                family: fam.name().into(),
                scheme: name.to_string(),
                pass: same == never,
                detail: format!(
                    "{same} of {never} never-flagged tracers bitwise equal to CPU WH (of {})",
                    runs.len()
                ),
            });
            out.push(Criterion {
                id: "A·S8".into(),
                family: fam.name().into(),
                scheme: name.to_string(),
                pass: fails == 0,
                detail: format!("{fails} failures over {}", runs.len()),
            });
        }
    }
    out
}

// --------------------------------------------------------------- reversibility

#[derive(Serialize, Clone)]
pub struct Rv {
    pub scheme: String,
    pub n: usize,
    pub median: f64,
    pub max: f64,
    pub worst: String,
    pub mismatched_steps: u64,
    pub steps: u64,
    pub failures: usize,
}

fn reversibility(fixtures: &[Fixture], refs: &BTreeMap<String, Ref>) -> (Vec<Criterion>, Vec<Rv>) {
    let set: Vec<Fixture> = fixtures
        .iter()
        .filter(|f| {
            matches!(
                f.family,
                Family::G | Family::C | Family::F | Family::S | Family::X
            ) && f.reference
        })
        .filter(|f| {
            let r = &refs[&f.id];
            !r.sensitive && !r.collisional && r.hit.is_none()
        })
        .cloned()
        .collect();
    let mut crit = Vec::new();
    let mut rvs = Vec::new();
    for (k, name) in names().iter().enumerate().take(dref()) {
        let s = schemes()[k];
        let res = par_map(set.clone(), |fx| round_trip_rv(fx, s, FLAG, SPP));
        let mut errs = Vec::new();
        let (mut mism, mut steps, mut fails) = (0, 0, 0);
        let mut worst = (0.0f64, String::new());
        for (fx, r) in set.iter().zip(&res) {
            match r {
                Some((e, _, m, n)) => {
                    errs.push(*e);
                    mism += m;
                    steps += n;
                    if *e > worst.0 {
                        worst = (*e, fx.id.clone());
                    }
                }
                None => {
                    errs.push(f64::INFINITY);
                    fails += 1;
                }
            }
        }
        let (m, x) = (
            median(errs.clone()),
            errs.iter().cloned().fold(0.0, f64::max),
        );
        crit.push(Criterion {
            id: "RV1".into(),
            family: "G, C, F, S, X".into(),
            scheme: name.to_string(),
            pass: m <= 1e-11 && x <= 1e-9,
            detail: format!(
                "round-trip position error median {} (≤ 1e-11), max {} (≤ 1e-9; worst {}) over {}; RV2 {mism} of {steps} steps decided differently backwards",
                sci(m),
                sci(x),
                worst.1,
                errs.len()
            ),
        });
        rvs.push(Rv {
            scheme: name.to_string(),
            n: errs.len(),
            median: m,
            max: x,
            worst: worst.1,
            mismatched_steps: mism,
            steps,
            failures: fails,
        });
    }
    (crit, rvs)
}

// ------------------------------------------------------------------ Part P

#[derive(Serialize, Clone, Default)]
pub struct Perf {
    pub p1: Vec<(String, String, usize, f64, f64)>,
    pub p2: Vec<(String, usize, usize, f64)>,
    pub p2_busiest: (usize, usize),
    pub p3_step_ms: (f64, f64),
    pub p3_always_on_ms: (f64, f64, usize),
    pub p3_move: Vec<(usize, f64, f64, f64, f64)>,
    pub p4: Vec<(String, f64, f64, f64, f64, f64, usize)>,
    pub p4_spawn_ms: f64,
    pub adapter: Option<String>,
}

pub(crate) fn pct(mut v: Vec<f64>, q: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    if v.is_empty() {
        return f64::NAN;
    }
    v[((v.len() - 1) as f64 * q).round() as usize]
}

/// A candidate's name, prototype, base step and per-step flagged states.
type Sched = (&'static str, Hybrid, f64, Vec<Vec<(usize, Tracer)>>);

/// Flagged pre-step states per base step for the 4,096 S tracers.
#[allow(clippy::type_complexity)]
pub(crate) fn schedule(
    fixtures: &[Fixture],
    scheme: Scheme,
) -> (Hybrid, f64, Vec<Vec<(usize, Tracer)>>) {
    let s: Vec<Fixture> = fixtures
        .iter()
        .filter(|f| f.family == Family::S)
        .cloned()
        .collect();
    let sc = crate::encounter::scenario_of(&[&s[0]]);
    let (n, dt) = crate::encounter_proto::grid(s[0].duration, SPP);
    let wh = WhTracers::new(&sc.state, &sc.force, dt).unwrap();
    let hy = Hybrid::new(
        Config {
            scheme,
            r_flag: FLAG * hill(),
            radius: 0.0,
        },
        wh.perturber.unwrap(),
    );
    let per: Vec<Vec<(usize, Tracer)>> = par_map((0..s.len()).collect(), |&j| {
        let sc = crate::encounter::scenario_of(&[&s[j]]);
        let w = WhTracers::new(&sc.state, &sc.force, dt).unwrap();
        let mut tr = Tracer {
            r: w.r[0],
            v: w.v[0],
            alive: true,
        };
        let mut log = Log::default();
        let mut out = Vec::new();
        for k in 0..n {
            let pre = tr;
            let b = log.flagged_steps;
            hy.step(k as f64 * dt, (k + 1) as f64 * dt, dt, &mut tr, &mut log);
            if log.flagged_steps > b {
                out.push((k as usize, pre));
            }
        }
        out
    });
    let mut steps: Vec<Vec<(usize, Tracer)>> = vec![Vec::new(); n as usize];
    for (j, list) in per.into_iter().enumerate() {
        for (k, tr) in list {
            steps[k].push((j, tr));
        }
    }
    (hy, dt, steps)
}

/// Fallback work for one base step over `items`, on `threads` threads.
pub(crate) fn fallback(
    hy: &Hybrid,
    k: usize,
    dt: f64,
    items: &[(usize, Tracer)],
    threads: usize,
) -> f64 {
    let t0 = Instant::now();
    let chunk = items.len().div_ceil(threads.max(1)).max(1);
    std::thread::scope(|s| {
        for c in items.chunks(chunk) {
            s.spawn(move || {
                for (_, tr) in c {
                    let mut t = *tr;
                    let mut log = Log::default();
                    hy.step(k as f64 * dt, (k + 1) as f64 * dt, dt, &mut t, &mut log);
                    std::hint::black_box(&t);
                }
            });
        }
    });
    t0.elapsed().as_secs_f64()
}

pub(crate) fn part_p(fixtures: &[Fixture], rows: &[Row], gpu: bool) -> Perf {
    let dmin: BTreeMap<String, Option<f64>> = rows
        .iter()
        .map(|r| (r.id.clone(), r.runs[dref()].d_min_est))
        .collect();
    part_p_with(fixtures, &dmin, gpu)
}

/// Part P with closest-approach classes from D_ref's minima by fixture id.
pub(crate) fn part_p_with(
    fixtures: &[Fixture],
    dmin: &BTreeMap<String, Option<f64>>,
    gpu: bool,
) -> Perf {
    let mut perf = Perf::default();
    // P1: single-thread cost per flagged step (sequential reruns).
    let rh = hill();
    for k in perf_cands() {
        let (name, s) = (names()[k], schemes()[k]);
        for fam in ["C", "F", "S", "HS"] {
            let mut by: BTreeMap<String, Vec<f64>> = BTreeMap::new();
            for fx in fixtures
                .iter()
                .filter(|f| f.reference && f.family.name() == fam)
            {
                let cls = dmin
                    .get(&fx.id)
                    .copied()
                    .flatten()
                    .map(|d| {
                        if d < 0.2 * rh {
                            "< 0.2 r_H"
                        } else if d < 1.0 * rh {
                            "0.2–1 r_H"
                        } else {
                            "≥ 1 r_H"
                        }
                    })
                    .unwrap_or("no event");
                let o = run_proto_r(fx, s, FLAG, SPP, None);
                by.entry(cls.into()).or_default().extend(o.flagged_cost);
            }
            for (cls, v) in by {
                if v.is_empty() {
                    continue;
                }
                perf.p1.push((
                    name.into(),
                    format!("{fam} {cls}"),
                    v.len(),
                    median(v.clone()) * 1e6,
                    v.iter().cloned().fold(0.0, f64::max) * 1e6,
                ));
            }
        }
    }
    // Empty-spawn cost of the 16-thread scope used below.
    let spawn: Vec<f64> = (0..50)
        .map(|_| {
            let t0 = Instant::now();
            std::thread::scope(|s| {
                for _ in 0..16 {
                    s.spawn(|| {});
                }
            });
            t0.elapsed().as_secs_f64()
        })
        .collect();
    perf.p4_spawn_ms = median(spawn) * 1e3;
    // P2: scaling on the busiest S step.
    let sched: Vec<Sched> = perf_cands()
        .into_iter()
        .map(|k| {
            let (hy, dt, sc) = schedule(fixtures, schemes()[k]);
            (names()[k], hy, dt, sc)
        })
        .collect();
    let dt = sched[0].2;
    let (kmax, busiest) = sched[0]
        .3
        .iter()
        .enumerate()
        .map(|(k, v)| (k, v.len()))
        .max_by_key(|x| x.1)
        .unwrap();
    perf.p2_busiest = (kmax, busiest);
    let base = &sched[0].3[kmax];
    for (name, hy, _, _) in &sched {
        for k in [1usize, 16, 256, 4096, 16384] {
            let items: Vec<(usize, Tracer)> = (0..k).map(|i| base[i % base.len()]).collect();
            for threads in [1usize, 4, 16] {
                let reps: Vec<f64> = (0..5)
                    .map(|_| fallback(hy, kmax, dt, &items, threads))
                    .collect();
                perf.p2
                    .push((name.to_string(), k, threads, median(reps) * 1e3));
            }
        }
    }
    if !gpu {
        return perf;
    }
    let Ok(ctx) = GpuContext::new() else {
        return perf;
    };
    perf.adapter = Some(ctx.adapter_summary());
    let client = &ctx.client;
    let n_ring = 1_000_000usize;
    let sc = ring_fixture(n_ring + 4096, 37, true);
    let dt_ring = sc.period / 16.0;
    let mut sim = RingSim::new(&ctx, &sc, dt_ring, 3.0 * rh).expect("ring");
    let sync = || cubecl::future::block_on(client.sync()).expect("sync");
    // P3: one base step, always-on compaction, data movement.
    let mut step_t = Vec::new();
    let mut on_t = Vec::new();
    let mut on_n = 0;
    for rep in 0..220 {
        let t0 = Instant::now();
        sim.advance(client, 1);
        sync();
        let t1 = Instant::now();
        let ids = sim.flag_compact(client, FLAG * rh, sim.n);
        let t2 = Instant::now();
        if rep >= 20 {
            step_t.push((t1 - t0).as_secs_f64() * 1e3);
            on_t.push((t2 - t1).as_secs_f64() * 1e3);
            on_n = ids.len();
        }
    }
    perf.p3_step_ms = (median(step_t.clone()), pct(step_t, 0.99));
    perf.p3_always_on_ms = (median(on_t.clone()), pct(on_t, 0.99), on_n);
    for nf in [1usize, 16, 256, 4096, 16384, 65536] {
        let idx: Vec<u32> = (0..nf as u32).collect();
        let (mut g, mut w) = (Vec::new(), Vec::new());
        let reps = if nf >= 16384 { 70 } else { 220 };
        for rep in 0..reps {
            let t0 = Instant::now();
            let (f, u) = sim.gather(client, &idx);
            let t1 = Instant::now();
            sim.scatter(client, &idx, &f, &u);
            let t2 = Instant::now();
            if rep >= 20 {
                g.push((t1 - t0).as_secs_f64() * 1e3);
                w.push((t2 - t1).as_secs_f64() * 1e3);
            }
        }
        perf.p3_move.push((
            nf,
            median(g.clone()),
            pct(g, 0.99),
            median(w.clone()),
            pct(w, 0.99),
        ));
    }
    // P4: end-to-end through the S window, synchronously each step.
    for (name, hy, _, sc) in &sched {
        let (mut tot, mut cpu) = (Vec::new(), Vec::new());
        let mut nmax = 0;
        for (k, items) in sc.iter().enumerate() {
            let t0 = Instant::now();
            sim.advance(client, 1);
            let _ = sim.flag_compact(client, FLAG * rh, sim.n);
            let ids: Vec<u32> = items.iter().map(|(j, _)| (n_ring + j) as u32).collect();
            let (f, u) = sim.gather(client, &ids);
            let c0 = Instant::now();
            if !items.is_empty() {
                fallback(hy, k, dt, items, 16);
            }
            let c1 = Instant::now();
            sim.scatter(client, &ids, &f, &u);
            sync();
            tot.push(t0.elapsed().as_secs_f64() * 1e3);
            cpu.push((c1 - c0).as_secs_f64() * 1e3);
            nmax = nmax.max(items.len());
        }
        perf.p4.push((
            name.to_string(),
            median(tot.clone()),
            pct(tot.clone(), 0.99),
            tot.iter().cloned().fold(0.0, f64::max),
            median(cpu.clone()),
            cpu.iter().cloned().fold(0.0, f64::max),
            nmax,
        ));
    }
    perf
}

// --------------------------------------------------------------------- run

#[derive(Serialize)]
pub struct Baseline {
    pub schema: String,
    pub metadata: Metadata,
    pub protocol: String,
    pub hill_radius: f64,
    pub criteria: Vec<Criterion>,
    pub reversibility: Vec<Rv>,
    pub horseshoes: Vec<Turnarounds>,
    pub perf: Perf,
    pub eligible: Vec<String>,
    pub decision: String,
    pub predictions: Vec<Criterion>,
    pub info_h: Vec<Criterion>,
    pub rows: Vec<Row>,
    pub deviations: Vec<String>,
}

pub(crate) fn eligible(c: &[Criterion], name: &str) -> (bool, Vec<String>) {
    let gates = |x: &Criterion| {
        x.scheme == name
            && (x.id.starts_with("B·S1")
                || x.id.starts_with("B·S2")
                || x.id.starts_with("B·S10")
                || x.id.starts_with("B·S11")
                || x.id == "A·S3"
                || x.id == "A·S6"
                || x.id == "A·S7"
                || x.id.starts_with("A·S8")
                || x.id.starts_with("A·S10")
                || x.id == "RV1")
            && x.family != "H"
    };
    let bad: Vec<String> = c
        .iter()
        .filter(|x| gates(x) && !x.pass)
        .map(|x| format!("{} {}", x.id, x.family))
        .collect();
    (bad.is_empty(), bad)
}

pub fn run(out: PathBuf) -> ExitCode {
    run_study(out)
}

/// EXP-039: option C against the same reference, gates and Part P.
pub fn run_c(out: PathBuf) -> ExitCode {
    STUDY
        .set(Study {
            id: "EXP-039",
            names: vec!["WH", "C", "D_ref"],
            schemes: vec![Scheme::Wh, sch_c(), sch_dref()],
        })
        .ok()
        .expect("study set once");
    run_study(out)
}

pub(crate) fn run_study(out: PathBuf) -> ExitCode {
    let started = Instant::now();
    let rh = hill();
    let refs = load_refs();
    let all = enc::fixtures_v3();
    let qualified = |f: &Fixture| match f.family {
        Family::R => !f.chaotic,
        Family::H => false,
        _ => true,
    };
    let set: Vec<Fixture> = all
        .iter()
        .filter(|f| f.reference && qualified(f) && f.family != Family::R)
        .filter(|f| !refs[&f.id].collisional)
        .cloned()
        .collect();
    eprintln!("{}: {} scored fixtures…", study().id, set.len());
    let rows: Vec<Row> = par_map(set.clone(), |fx| run_fixture(fx, &refs[&fx.id]));
    eprintln!("  fixtures done ({:.0} s)", started.elapsed().as_secs_f64());
    let h_info: Vec<Fixture> = all
        .iter()
        .filter(|f| f.family == Family::H && !refs[&f.id].collisional)
        .cloned()
        .collect();
    let h_rows: Vec<Row> = par_map(h_info, |fx| run_fixture(fx, &refs[&fx.id]));
    let mut criteria = layer(&rows, &refs, false);
    criteria.extend(layer(&rows, &refs, true));
    criteria.extend(s3(&rows, &refs));
    criteria.extend(s5(&rows, &refs));
    criteria.extend(s6(&rows, &refs));
    criteria.extend(fidelity(&rows, &refs));
    eprintln!("  S4 horseshoes…");
    let (c4, horse) = s4(&all);
    criteria.extend(c4);
    eprintln!("  S7/S8 on all 4,096 S and HS…");
    criteria.extend(full_population(&all));
    eprintln!("  reversibility…");
    let (crv, rvs) = reversibility(&all, &refs);
    criteria.extend(crv);
    let mut info_h = layer(&h_rows, &refs, false);
    for c in info_h.iter_mut() {
        c.family = "H (information)".into();
    }
    eprintln!("  Part P ({:.0} s)…", started.elapsed().as_secs_f64());
    let gpu = std::env::var("COSMOS_NO_GPU").is_err();
    // EXP-040 measures Part P separately under controlled load (perf-sym).
    let perf = if std::env::var("COSMOS_SKIP_PERF").is_ok() {
        eprintln!("  Part P skipped (COSMOS_SKIP_PERF)");
        Perf::default()
    } else {
        part_p(&all, &rows, gpu)
    };
    if study().id == "EXP-039" {
        return finish_c(out, started, criteria, rvs, horse, perf, info_h, rows);
    }
    if study().id == "EXP-042" {
        return crate::encounter_sundman::finish(out, started, criteria, rvs, rows, &all);
    }
    if study().id == "EXP-040" {
        return crate::encounter_sym::finish(
            out, started, criteria, rvs, horse, perf, info_h, rows, &all, &refs,
        );
    }
    let (ed, bd) = eligible(&criteria, "D");
    let (ee, be) = eligible(&criteria, "E");
    let p4_d = perf.p4.iter().find(|x| x.0 == "D").map(|x| x.3);
    let decision = if ee {
        "Rule 2: E is eligible. Recommend E for a GPU-resident prototype under a new ID; the CPU f64 path stays the development fallback.".to_string()
    } else if ed {
        match p4_d {
            Some(m) if m <= 16.7 => format!(
                "Rule 3: only D is eligible and P4's maximum per-step latency is {m:.2} ms ≤ 16.7 ms. Recommend D with a CPU fallback."
            ),
            Some(m) => format!(
                "Rule 3: only D is eligible, but P4's maximum is {m:.2} ms > 16.7 ms. C is warranted."
            ),
            None => "Rule 3: only D is eligible; P4 was not measured.".into(),
        }
    } else {
        "Rule 4: neither candidate is eligible. C is warranted.".into()
    };
    let mut el = Vec::new();
    if ed {
        el.push("D".to_string());
    }
    if ee {
        el.push("E".to_string());
    }
    let predictions = predictions(&criteria, &perf, &el, &bd, &be);
    let b = Baseline {
        schema: "cosmos-bench/exp-037/v1".into(),
        metadata: metadata::collect(),
        protocol: "docs/validation/encounter-options-protocol.md".into(),
        hill_radius: rh,
        criteria,
        reversibility: rvs,
        horseshoes: horse,
        perf,
        eligible: el,
        decision,
        predictions,
        info_h,
        rows,
        deviations: vec![
            "S6 for sensitive fixtures uses the first reference event only (EXP-034 V4), and the information-only H table now includes family H. Both runner fixes (after d81fc00) were made after the first run had completed, but before any of its criteria were read; the first run was discarded. The S6 change follows V4's definition; the H change affects information-only output.".into(),
        ],
    };
    std::fs::create_dir_all(&out).expect("mkdir");
    std::fs::write(
        out.join("baseline.json"),
        serde_json::to_string(&b).expect("json") + "\n",
    )
    .expect("write");
    let md = results_md(&b, &bd, &be);
    std::fs::write(out.join("results.md"), &md).expect("write");
    print!("{md}");
    eprintln!(
        "wrote {} ({:.0} s)",
        out.display(),
        started.elapsed().as_secs_f64()
    );
    ExitCode::SUCCESS
}

/// EXP-039 decision rule and predictions (docs/validation/encounter-option-c-protocol.md).
#[allow(clippy::too_many_arguments)]
fn finish_c(
    out: PathBuf,
    started: Instant,
    criteria: Vec<Criterion>,
    rvs: Vec<Rv>,
    horse: Vec<Turnarounds>,
    perf: Perf,
    info_h: Vec<Criterion>,
    rows: Vec<Row>,
) -> ExitCode {
    let (ec, bc) = eligible(&criteria, "C");
    let p4 = perf.p4.iter().find(|x| x.0 == "C").map(|x| x.3);
    let decision = match (ec, p4) {
        (true, Some(m)) if m <= 16.7 => format!(
            "Rule 2: C is eligible and P4's maximum per-step latency is {m:.2} ms ≤ 16.7 ms. Recommend C with a CPU f64 fallback as the provisional encounter solver."
        ),
        (true, Some(m)) => format!(
            "Rule 3: C is eligible, but P4's maximum is {m:.2} ms > 16.7 ms: a GPU-resident inner integrator is needed."
        ),
        (true, None) => "Rule 2/3: C is eligible; P4 was not measured.".into(),
        (false, _) => format!(
            "Rule 4: C is not eligible ({}). No prototype meets every gate; the tradeoff goes to review.",
            bc.join("; ")
        ),
    };
    let find_pass = |id: &str| find(&criteria, id, "C").iter().all(|x| x.pass);
    let mut predictions = Vec::new();
    let mut push = |id: &str, pass: bool, detail: String| {
        predictions.push(Criterion {
            id: id.into(),
            family: String::new(),
            scheme: String::new(),
            pass,
            detail,
        })
    };
    push(
        "W1",
        find_pass("RV1"),
        format!("RV1 for C: {}", find_pass("RV1")),
    );
    push(
        "W2",
        find_pass("A·S3"),
        format!("S3 for C: {}", find_pass("A·S3")),
    );
    let b1_fail = find(&criteria, "B·S1", "C")
        .iter()
        .any(|x| !x.pass && (x.family == "G" || x.family == "C"));
    push(
        "W3",
        b1_fail && !ec,
        format!("Layer B S1 fails on G or C: {b1_fail}; C eligible: {ec}"),
    );
    let w4 = ["A·S10", "A·S6", "A·S7", "A·S8"]
        .iter()
        .all(|id| find_pass(id));
    push("W4", w4, format!("S6, S7, S8 and S10 all pass: {w4}"));
    let med = |s: &str| {
        let v: Vec<f64> = perf.p1.iter().filter(|x| x.0 == s).map(|x| x.3).collect();
        if v.is_empty() { f64::NAN } else { median(v) }
    };
    let p4c = p4.unwrap_or(f64::NAN);
    push(
        "W5",
        med("C") > 5.7 && p4c > 13.4,
        format!(
            "C median of class medians {:.1} µs (D in EXP-037: 5.7); C P4 max {p4c:.2} ms (D in EXP-037: 13.41)",
            med("C")
        ),
    );
    push(
        "W6",
        find_pass("A·S4"),
        format!("S4 for C: {}", find_pass("A·S4")),
    );
    let b = Baseline {
        schema: "cosmos-bench/exp-039/v1".into(),
        metadata: metadata::collect(),
        protocol: "docs/validation/encounter-option-c-protocol.md".into(),
        hill_radius: hill(),
        criteria,
        reversibility: rvs,
        horseshoes: horse,
        perf,
        eligible: if ec { vec!["C".into()] } else { vec![] },
        decision,
        predictions,
        info_h,
        rows,
        deviations: vec![],
    };
    std::fs::create_dir_all(&out).expect("mkdir");
    std::fs::write(
        out.join("baseline.json"),
        serde_json::to_string(&b).expect("json") + "\n",
    )
    .expect("write");
    let md = results_md(&b, &bc, &[]).replace(
        "# EXP-037: encounter options D and E (generated)",
        "# EXP-039: encounter option C (generated)",
    );
    std::fs::write(out.join("results.md"), &md).expect("write");
    print!("{md}");
    eprintln!(
        "wrote {} ({:.0} s)",
        out.display(),
        started.elapsed().as_secs_f64()
    );
    ExitCode::SUCCESS
}

pub(crate) fn find<'a>(c: &'a [Criterion], id: &str, scheme: &str) -> Vec<&'a Criterion> {
    c.iter()
        .filter(|x| {
            (if id.ends_with('·') {
                x.id.starts_with(id)
            } else {
                x.id == id
            }) && x.scheme == scheme
        })
        .collect()
}

fn predictions(
    c: &[Criterion],
    p: &Perf,
    el: &[String],
    bd: &[String],
    be: &[String],
) -> Vec<Criterion> {
    let mut out = Vec::new();
    let mut push = |id: &str, pass: bool, detail: String| {
        out.push(Criterion {
            id: id.into(),
            family: String::new(),
            scheme: String::new(),
            pass,
            detail,
        })
    };
    let s1_ok = |s: &str| find(c, "A·S1", s).iter().all(|x| x.pass);
    let fails =
        |id: &str, s: &str, fam: &str| find(c, id, s).iter().any(|x| x.family == fam && !x.pass);
    let v1 = s1_ok("D")
        && s1_ok("E")
        && fails("A·S2", "D", "C")
        && fails("A·S2", "E", "C")
        && fails("A·S11", "D", "HS")
        && fails("A·S11", "E", "HS");
    push(
        "V1",
        v1,
        format!(
            "A·S1 all pass: D {}, E {}; A·S2 fails on C: D {}, E {}; A·S11 fails on HS: D {}, E {}",
            s1_ok("D"),
            s1_ok("E"),
            fails("A·S2", "D", "C"),
            fails("A·S2", "E", "C"),
            fails("A·S11", "D", "HS"),
            fails("A·S11", "E", "HS")
        ),
    );
    let b_ok = |s: &str| find(c, "B·", s).iter().all(|x| x.pass);
    push(
        "V2",
        b_ok("D") && b_ok("E"),
        format!("Layer B all pass: D {}, E {}", b_ok("D"), b_ok("E")),
    );
    let rv = |s: &str| find(c, "RV1", s).first().map(|x| x.pass).unwrap_or(false);
    let rv_max_fail = |s: &str| find(c, "RV1", s).first().is_some_and(|x| !x.pass);
    push(
        "V3",
        rv("E") && rv_max_fail("D") && rv_max_fail("WH"),
        format!("RV1 pass: E {}, D {}, WH {}", rv("E"), rv("D"), rv("WH")),
    );
    let s3_ok = |s: &str| find(c, "A·S3", s).iter().all(|x| x.pass);
    push(
        "V4",
        s3_ok("D") && s3_ok("E"),
        format!("S3: D {}, E {}", s3_ok("D"), s3_ok("E")),
    );
    let s10 = |s: &str| find(c, "A·S10", s).iter().all(|x| x.pass);
    push(
        "V5",
        s10("D") && s10("E") && !s10("WH"),
        format!("S10: D {}, E {}, WH {}", s10("D"), s10("E"), s10("WH")),
    );
    let med = |s: &str| {
        let v: Vec<f64> = p.p1.iter().filter(|x| x.0 == s).map(|x| x.3).collect();
        if v.is_empty() { f64::NAN } else { median(v) }
    };
    let worst_d =
        p.p1.iter()
            .filter(|x| x.0 == "D")
            .map(|x| x.4)
            .fold(0.0, f64::max);
    push(
        "V6",
        med("E") <= med("D") / 3.0 && worst_d >= 10.0 * med("D"),
        format!(
            "median of class medians: E {:.1} µs, D {:.1} µs; D worst {:.1} µs",
            med("E"),
            med("D"),
            worst_d
        ),
    );
    let mv4096 = p
        .p3_move
        .iter()
        .find(|x| x.0 == 4096)
        .map(|x| x.1 + x.3)
        .unwrap_or(f64::NAN);
    push(
        "V7",
        p.p3_always_on_ms.0 >= 0.1 && mv4096 <= 2.0,
        format!(
            "always-on {:.3} ms (≥ 0.1); 4,096 records gather + scatter {:.3} ms (≤ 2)",
            p.p3_always_on_ms.0, mv4096
        ),
    );
    let d4 =
        p.p4.iter()
            .find(|x| x.0 == "D")
            .map(|x| x.3)
            .unwrap_or(f64::NAN);
    push("V8", d4 <= 16.7, format!("D P4 max {d4:.2} ms (≤ 16.7)"));
    push(
        "V9",
        el.iter().any(|x| x == "E"),
        format!("eligible: {:?}; D fails {:?}; E fails {:?}", el, bd, be),
    );
    out
}

pub(crate) fn results_md(b: &Baseline, bd: &[String], be: &[String]) -> String {
    let mut md = String::new();
    let _ = writeln!(
        md,
        "# EXP-037: encounter options D and E (generated)\n\nGenerated by `cosmos-bench encounter-proto {}`. Protocol: [{}](../../../{}). Schemes: {}. D_ref = BS 1e-13; 16 steps per inner orbit.\n\n**Decision.** {}\n\nEligible: {:?}. Gate failures: {:?} {:?}.\n",
        if study().id == "EXP-039" {
            "run-c"
        } else {
            "run"
        },
        b.protocol.rsplit('/').next().unwrap_or(""),
        b.protocol,
        study()
            .schemes
            .iter()
            .zip(names())
            .map(|(s, n)| format!("{n} = {}", s.label()))
            .collect::<Vec<_>>()
            .join("; "),
        b.decision,
        b.eligible,
        bd,
        be
    );
    let _ = writeln!(
        md,
        "## Criteria\n\n| Id | Family | Scheme | Pass | Detail |\n|---|---|---|---|---|"
    );
    for c in &b.criteria {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} |",
            c.id,
            c.family,
            c.scheme,
            if c.pass { "pass" } else { "**FAIL**" },
            c.detail.replace('|', "\\|")
        );
    }
    let _ = writeln!(
        md,
        "\n## Predictions\n\n| Id | Held | Detail |\n|---|---|---|"
    );
    for c in &b.predictions {
        let _ = writeln!(
            md,
            "| {} | {} | {} |",
            c.id,
            if c.pass { "held" } else { "**did not hold**" },
            c.detail.replace('|', "\\|")
        );
    }
    let p = &b.perf;
    let _ = writeln!(
        md,
        "\n## Part P\n\nAdapter: {}\n\n**P1** CPU time per flagged base step, single thread (µs):\n\n| Scheme | Class | Steps | Median | Max |\n|---|---|---:|---:|---:|",
        p.adapter.clone().unwrap_or("none".into())
    );
    for x in &p.p1 {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {:.1} | {:.1} |",
            x.0, x.1, x.2, x.3, x.4
        );
    }
    let _ = writeln!(
        md,
        "\n**P2** One base step for k flagged tracers (copies of the busiest S step: step {}, {} tracers), median of 5 (ms):\n\n| Scheme | k | Threads | ms |\n|---|---:|---:|---:|",
        p.p2_busiest.0, p.p2_busiest.1
    );
    for x in &p.p2 {
        let _ = writeln!(md, "| {} | {} | {} | {:.3} |", x.0, x.1, x.2, x.3);
    }
    let _ = writeln!(
        md,
        "\n**P3** 1,000,000-tracer ring: one `wh_polar` step {:.3} ms (p99 {:.3}); always-on compaction + count readback {:.3} ms (p99 {:.3}; {} ring tracers flagged).\n\n| Records | Gather + readback ms (p99) | Upload + scatter ms (p99) |\n|---:|---|---|",
        p.p3_step_ms.0,
        p.p3_step_ms.1,
        p.p3_always_on_ms.0,
        p.p3_always_on_ms.1,
        p.p3_always_on_ms.2
    );
    for x in &p.p3_move {
        let _ = writeln!(
            md,
            "| {} | {:.3} ({:.3}) | {:.3} ({:.3}) |",
            x.0, x.1, x.2, x.3, x.4
        );
    }
    let _ = writeln!(
        md,
        "\n**P4** End-to-end per base step through the S window (625 steps), 4,096 S tracers in the ring, 16 threads (16-thread spawn alone: {:.3} ms):\n\n| Scheme | Median ms | p99 ms | Max ms | CPU median ms | CPU max ms | Max flagged |\n|---|---:|---:|---:|---:|---:|---:|",
        p.p4_spawn_ms
    );
    for x in &p.p4 {
        let _ = writeln!(
            md,
            "| {} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {} |",
            x.0, x.1, x.2, x.3, x.4, x.5, x.6
        );
    }
    let _ = writeln!(md, "\n## Deviations\n");
    for d in &b.deviations {
        let _ = writeln!(md, "- {d}");
    }
    let _ = writeln!(
        md,
        "\n## Designed H passes (information only; H unqualified)\n\n| Id | Scheme | Pass | Detail |\n|---|---|---|---|"
    );
    for c in &b.info_h {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} |",
            c.id,
            c.scheme,
            if c.pass { "pass" } else { "fail" },
            c.detail
        );
    }
    md
}

/// Post-hoc (after EXP-037's confirmatory run): per-fixture round-trip
/// errors for D and E on the RV1 population, separating fixtures whose
/// trigger decided differently backwards.
pub fn posthoc(out: PathBuf) -> ExitCode {
    let refs = load_refs();
    let all = enc::fixtures_v3();
    let set: Vec<Fixture> = all
        .iter()
        .filter(|f| {
            matches!(
                f.family,
                Family::G | Family::C | Family::F | Family::S | Family::X
            ) && f.reference
        })
        .filter(|f| {
            let r = &refs[&f.id];
            !r.sensitive && !r.collisional && r.hit.is_none()
        })
        .cloned()
        .collect();
    let mut md = String::from(
        "# EXP-037 post-hoc: round-trip reversibility by trigger symmetry (generated)\n\nPost-hoc analysis, after the confirmatory run. Same population and settings as RV1.\n\n| Scheme | Fixtures | With a mismatched decision | Max error, mismatched | Median, matched | Max, matched | Worst matched |\n|---|---:|---:|---:|---:|---:|---|\n",
    );
    for (name, s) in [("D", sch_d()), ("E", sch_e())] {
        let res = par_map(set.clone(), |fx| round_trip_rv(fx, s, FLAG, SPP));
        let (mut matched, mut mism) = (Vec::new(), Vec::new());
        let mut worst = (0.0f64, String::new());
        for (fx, r) in set.iter().zip(&res) {
            let Some((e, _, m, _)) = r else { continue };
            if *m > 0 {
                mism.push(*e);
            } else {
                matched.push(*e);
                if *e > worst.0 {
                    worst = (*e, fx.id.clone());
                }
            }
        }
        let _ = writeln!(
            md,
            "| {name} | {} | {} | {} | {} | {} | {} |",
            matched.len() + mism.len(),
            mism.len(),
            sci(mism.iter().cloned().fold(0.0, f64::max)),
            sci(median(matched.clone())),
            sci(matched.iter().cloned().fold(0.0, f64::max)),
            worst.1
        );
    }
    std::fs::create_dir_all(&out).expect("mkdir");
    std::fs::write(out.join("posthoc-reversibility.md"), &md).expect("write");
    print!("{md}");
    ExitCode::SUCCESS
}

/// Exploratory (EXP-040 Part B): reproduce the S 3888 reversal failure and
/// print the forward and backward step data at every mismatched decision.
pub fn diag_s3888(out: PathBuf) -> ExitCode {
    let fx = enc::fixtures_v3()
        .into_iter()
        .find(|f| f.id == "S 3888")
        .expect("S 3888");
    let sc = crate::encounter::scenario_of(&[&fx]);
    let (n, dt) = crate::encounter_proto::grid(fx.duration, SPP);
    let wh = WhTracers::new(&sc.state, &sc.force, dt).unwrap();
    let rh = hill();
    let mut md = String::from("# S 3888 reversal diagnostic (exploratory, generated)\n\n");
    for (name, scheme) in [("D", sch_d()), ("E", sch_e())] {
        let hy = Hybrid::new(
            Config {
                scheme,
                r_flag: FLAG * rh,
                radius: 0.0,
            },
            wh.perturber.unwrap(),
        );
        let start = Tracer {
            r: wh.r[0],
            v: wh.v[0],
            alive: true,
        };
        let mut tr = start;
        let mut log = Log::default();
        let mut fwd: Vec<(Tracer, bool, f64)> = Vec::new();
        for k in 0..n {
            let (t0, t1) = (k as f64 * dt, (k + 1) as f64 * dt);
            let pre = tr;
            let trial = hy.wh_step(t0, t1, dt, pre.r, pre.v);
            let dh = trial
                .map(|(r, v)| {
                    let (a0, b0) = hy.rel_state(t0, pre.r, pre.v);
                    let (a1, b1) = hy.rel_state(t1, r, v);
                    cosmos_reference::hybrid::closest_estimate(a0, b0, a1, b1, dt)
                })
                .unwrap_or(0.0);
            let b = log.flagged_steps;
            hy.step(t0, t1, dt, &mut tr, &mut log);
            fwd.push((pre, log.flagged_steps > b, dh));
        }
        let end = tr;
        let mut mism = Vec::new();
        for k in (0..n).rev() {
            let (t1, t0) = ((k + 1) as f64 * dt, k as f64 * dt);
            let pre = tr;
            let trial = hy.wh_step(t1, t0, -dt, pre.r, pre.v);
            let dh = trial
                .map(|(r, v)| {
                    let (a0, b0) = hy.rel_state(t1, pre.r, pre.v);
                    let (a1, b1) = hy.rel_state(t0, r, v);
                    cosmos_reference::hybrid::closest_estimate(a0, b0, a1, b1, -dt)
                })
                .unwrap_or(0.0);
            let b = log.flagged_steps;
            hy.step(t1, t0, -dt, &mut tr, &mut log);
            let flagged = log.flagged_steps > b;
            let (fpre, fflag, fdh) = fwd[k as usize];
            if flagged != fflag {
                mism.push((k, fpre, fflag, fdh, pre, trial, dh, flagged, tr));
            }
        }
        let err = (tr.r - start.r).norm() / start.r.norm();
        let _ = writeln!(
            md,
            "## {name}\n\n{n} steps of {dt:.6}; trigger r_f = {:.9e} (5 r_H). Round-trip relative position error {err:.3e}; {} mismatched decisions; end state r = ({:.17e}, {:.17e}).\n",
            FLAG * rh,
            mism.len(),
            end.r.x,
            end.r.y
        );
        for (k, fpre, fflag, fdh, bpre, btrial, bdh, bflag, bpost) in mism {
            let (t0, t1) = (k as f64 * dt, (k + 1) as f64 * dt);
            let (rm0, _) = hy.moon_state(t0);
            let (rm1, _) = hy.moon_state(t1);
            let ftrial = hy.wh_step(t0, t1, dt, fpre.r, fpre.v).unwrap();
            let _ = writeln!(
                md,
                "Step {k} (t {t0:.6} → {t1:.6}).\n\n| | Forward (from x at t0) | Backward (from y at t1) |\n|---|---|---|\n| Start state r | ({:.17e}, {:.17e}) | ({:.17e}, {:.17e}) |\n| Start state v | ({:.17e}, {:.17e}) | ({:.17e}, {:.17e}) |\n| Moon distance at start / r_H | {:.9} | {:.9} |\n| WH trial endpoint r | ({:.17e}, {:.17e}) | ({:.17e}, {:.17e}) |\n| Moon distance at trial end / r_H | {:.9} | {:.9} |\n| Trigger estimate d̂ / r_H | {:.12} | {:.12} |\n| d̂ − r_f (absolute) | {:+.6e} | {:+.6e} |\n| Selected method | {} | {} |\n| Backward result vs forward start: Δr | | {:.3e} |\n",
                fpre.r.x,
                fpre.r.y,
                bpre.r.x,
                bpre.r.y,
                fpre.v.x,
                fpre.v.y,
                bpre.v.x,
                bpre.v.y,
                (fpre.r - rm0).norm() / rh,
                (bpre.r - rm1).norm() / rh,
                ftrial.0.x,
                ftrial.0.y,
                btrial.map(|x| x.0.x).unwrap_or(f64::NAN),
                btrial.map(|x| x.0.y).unwrap_or(f64::NAN),
                (ftrial.0 - rm1).norm() / rh,
                btrial.map(|x| (x.0 - rm0).norm() / rh).unwrap_or(f64::NAN),
                fdh / rh,
                bdh / rh,
                fdh - FLAG * rh,
                bdh - FLAG * rh,
                if fflag { "fallback" } else { "WH" },
                if bflag { "fallback" } else { "WH" },
                (bpost.r - fpre.r).norm()
            );
            let (yb, _) = (bpre.r, bpre.v);
            let _ = writeln!(
                md,
                "Forward accepted y − forward WH trial: |Δr| = {:.3e}. The backward decision is evaluated on (y, W⁻¹(y)), not on (y, x): |W⁻¹(y) − x| = {:.3e}.\n",
                (yb - ftrial.0).norm(),
                btrial.map(|x| (x.0 - fpre.r).norm()).unwrap_or(f64::NAN)
            );
        }
    }
    std::fs::create_dir_all(&out).expect("mkdir");
    std::fs::write(out.join("s3888.md"), &md).expect("write");
    print!("{md}");
    ExitCode::SUCCESS
}
