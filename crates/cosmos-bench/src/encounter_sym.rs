//! EXP-040: symmetric D (docs/validation/encounter-symmetric-d-protocol.md).
//!
//! ```text
//! cosmos-bench encounter-proto run-sym --out-dir research/archive/EXP-040
//! ```
//!
//! Parts A1 and P1–P4 run through EXP-037's pipeline with this study's
//! candidates; this module adds A2–A4, B, C and D and the decision.

use crate::encounter::{median, par_map, scenario_of, sci};
use crate::encounter_options::{
    Baseline, Criterion, FLAG, Perf, Ref, Row, Rv, SPP, STUDY, Study, Turnarounds, cands, dref,
    eligible, find, names, results_md, run_study, sch_d, sch_dref, schemes, study,
};
use crate::encounter_proto::{grid, round_trip_rv};
use crate::metadata;
use cosmos_core::Vec3;
use cosmos_reference::encounter::{
    self as enc, Family, Fixture, GM_MOON, GM_PLANET, Integrator, Method, from_rel, hill, to_rel,
};
use cosmos_reference::hybrid::{Config, Hybrid, Log, Rule, Scheme, Sub, Tracer, closest_estimate};
use cosmos_reference::kepler::kepler_drift;
use cosmos_reference::wh::{TwoBody, WhTracers};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

pub(crate) fn sch_dg(rule: Rule) -> Scheme {
    Scheme::Dg {
        stages: 4,
        sub: Sub::Sym {
            eta: 0.25,
            nmax: 1 << 14,
        },
        rule,
    }
}

fn sch_dgf() -> Scheme {
    Scheme::Dg {
        stages: 4,
        sub: Sub::Fixed(256),
        rule: Rule::Trial,
    }
}

const R1: Rule = Rule::Consistent { prescreen: 0.01 };
const R2: Rule = Rule::Band { u: 1e-3 };
const DGS: [&str; 4] = ["DG", "DG-R1", "DG-R2", "DG-F"];

pub fn run_sym(out: PathBuf) -> ExitCode {
    STUDY
        .set(Study {
            id: "EXP-040",
            names: vec!["WH", "D", "DG", "DG-R1", "DG-R2", "DG-F", "D_ref"],
            schemes: vec![
                Scheme::Wh,
                sch_d(),
                sch_dg(Rule::Trial),
                sch_dg(R1),
                sch_dg(R2),
                sch_dgf(),
                sch_dref(),
            ],
        })
        .ok()
        .expect("study set once");
    run_study(out)
}

/// Part P alone (EXP-040), for a controlled-load run: P1–P4 for D, DG and
/// DG-R1, with closest-approach classes from D_ref's minima.
pub fn perf_sym(out: PathBuf) -> ExitCode {
    STUDY
        .set(Study {
            id: "EXP-040",
            names: vec!["WH", "D", "DG", "DG-R1", "DG-R2", "DG-F", "D_ref"],
            schemes: vec![
                Scheme::Wh,
                sch_d(),
                sch_dg(Rule::Trial),
                sch_dg(R1),
                sch_dg(R2),
                sch_dgf(),
                sch_dref(),
            ],
        })
        .ok()
        .expect("study set once");
    let started = Instant::now();
    let all = enc::fixtures_v3();
    let set: Vec<Fixture> = all
        .iter()
        .filter(|f| f.reference && ["C", "F", "S", "HS"].contains(&f.family.name()))
        .cloned()
        .collect();
    let dmin: BTreeMap<String, Option<f64>> = par_map(set, |fx| {
        (
            fx.id.clone(),
            crate::encounter_proto::run_proto_r(fx, sch_dref(), FLAG, SPP, None).d_min_est,
        )
    })
    .into_iter()
    .collect();
    let gpu = std::env::var("COSMOS_NO_GPU").is_err();
    let perf = crate::encounter_options::part_p_with(&all, &dmin, gpu);
    #[derive(Serialize)]
    struct PerfOut<'a> {
        schema: &'a str,
        metadata: crate::metadata::Metadata,
        perf: &'a Perf,
    }
    std::fs::create_dir_all(&out).expect("mkdir");
    std::fs::write(
        out.join("perf.json"),
        serde_json::to_string(&PerfOut {
            schema: "cosmos-bench/exp-040-perf/v1",
            metadata: metadata::collect(),
            perf: &perf,
        })
        .expect("json")
            + "\n",
    )
    .expect("write");
    let b = Baseline {
        schema: String::new(),
        metadata: metadata::collect(),
        protocol: "docs/validation/encounter-symmetric-d-protocol.md".into(),
        hill_radius: hill(),
        criteria: Vec::new(),
        reversibility: Vec::new(),
        horseshoes: Vec::new(),
        perf,
        eligible: Vec::new(),
        decision: "Part P only (see results.md for the decision).".into(),
        predictions: Vec::new(),
        info_h: Vec::new(),
        rows: Vec::new(),
        deviations: Vec::new(),
    };
    let md = results_md(&b, &[], &[]);
    let part = md.find("## Part P").map(|i| &md[i..]).unwrap_or("");
    let part = part.split("\n## Deviations").next().unwrap_or(part);
    let md = format!("# EXP-040 Part P (generated, controlled-load run)\n\n{part}");
    std::fs::write(out.join("perf.md"), &md).expect("write");
    print!("{md}");
    eprintln!(
        "wrote {} ({:.0} s)",
        out.display(),
        started.elapsed().as_secs_f64()
    );
    ExitCode::SUCCESS
}

fn idx(name: &str) -> usize {
    names()
        .iter()
        .position(|n| *n == name)
        .expect("scheme name")
}

pub(crate) fn hybrid_for(fx: &Fixture, scheme: Scheme, radius: f64, dt: f64) -> (Hybrid, Tracer) {
    let sc = scenario_of(&[fx]);
    let wh = WhTracers::new(&sc.state, &sc.force, dt).expect("wh");
    (
        Hybrid::new(
            Config {
                scheme,
                r_flag: FLAG * hill(),
                radius,
            },
            wh.perturber.unwrap(),
        ),
        Tracer {
            r: wh.r[0],
            v: wh.v[0],
            alive: true,
        },
    )
}

/// RV1's population (EXP-037): non-sensitive, non-collisional, unabsorbed
/// point-mass fixtures in G, C, F, S and X.
pub(crate) fn rv_set(all: &[Fixture], refs: &BTreeMap<String, Ref>) -> Vec<Fixture> {
    all.iter()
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
        .collect()
}

// ---------------------------------------------------------------- Part A

/// (scheme, fixtures, with mismatch, matched median, matched max, worst
/// matched, mismatched max, RV1 on matched).
pub type A3Row = (String, usize, usize, f64, f64, String, f64, bool);
/// (scheme, solves, sweeps per solve, max sweeps, non-converged, substeps
/// per flagged step, max N, rejected fallbacks).
pub type A4Row = (String, u64, f64, u64, u64, f64, u64, u64);

#[derive(Serialize, Default)]
pub struct PartA {
    /// A2: fallback-only round trips over DG's flagged steps.
    pub a2_steps: usize,
    pub a2_median: f64,
    pub a2_max: f64,
    pub a2_over_1e12: usize,
    pub a2_n_differs: usize,
    pub a2_failures: usize,
    /// A3: (scheme, fixtures, with mismatch, matched median, matched max,
    /// worst matched, mismatched max, RV1 on matched).
    pub a3: Vec<A3Row>,
    /// A4: (scheme, solves, sweeps per solve, max sweeps, non-converged,
    /// substeps per flagged step, max N, rejected fallbacks).
    pub a4: Vec<A4Row>,
}

fn part_a(all: &[Fixture], refs: &BTreeMap<String, Ref>, rows: &[Row]) -> PartA {
    let set = rv_set(all, refs);
    let mut a = PartA::default();
    // A2
    let res = par_map(set.clone(), |fx| {
        let (_, dt) = grid(fx.duration, SPP);
        let (hy, mut tr) = hybrid_for(fx, sch_dg(Rule::Trial), 0.0, dt);
        let (n, _) = grid(fx.duration, SPP);
        let mut log = Log::default();
        let mut out = Vec::new();
        for k in 0..n {
            let (t0, t1) = (k as f64 * dt, (k + 1) as f64 * dt);
            let pre = tr;
            let b = log.flagged_steps;
            hy.step(t0, t1, dt, &mut tr, &mut log);
            if log.flagged_steps > b {
                out.push(hy.gl_fallback_round_trip(t0, t1, pre.r, pre.v));
            }
            if log.failed {
                break;
            }
        }
        out
    });
    let mut errs = Vec::new();
    for r in res.into_iter().flatten() {
        match r {
            Some((e, nf, nb)) => {
                errs.push(e);
                a.a2_n_differs += (nf != nb) as usize;
            }
            None => a.a2_failures += 1,
        }
    }
    a.a2_steps = errs.len() + a.a2_failures;
    a.a2_over_1e12 = errs.iter().filter(|&&e| e > 1e-12).count();
    a.a2_median = median(errs.clone());
    a.a2_max = errs.iter().cloned().fold(0.0, f64::max);
    // A3
    for name in ["D", "DG", "DG-R1", "DG-R2", "DG-F"] {
        let s = schemes()[idx(name)];
        let res = par_map(set.clone(), |fx| round_trip_rv(fx, s, FLAG, SPP));
        let (mut matched, mut mism) = (Vec::new(), Vec::new());
        let mut worst = (0.0f64, String::new());
        for (fx, r) in set.iter().zip(&res) {
            match r {
                Some((e, _, m, _)) if *m > 0 => mism.push(*e),
                Some((e, _, _, _)) => {
                    matched.push(*e);
                    if *e > worst.0 {
                        worst = (*e, fx.id.clone());
                    }
                }
                None => matched.push(f64::INFINITY),
            }
        }
        let (md, mx) = (
            median(matched.clone()),
            matched.iter().cloned().fold(0.0, f64::max),
        );
        a.a3.push((
            name.into(),
            matched.len() + mism.len(),
            mism.len(),
            md,
            mx,
            worst.1,
            mism.iter().cloned().fold(0.0, f64::max),
            md <= 1e-11 && mx <= 1e-9,
        ));
    }
    // A4
    for name in DGS {
        let k = idx(name);
        let mut g = [0u64; 7];
        let mut flagged = 0u64;
        for r in rows {
            let o = &r.runs[k];
            flagged += o.flagged_steps;
            for j in 0..7 {
                g[j] = if j == 3 || j == 5 {
                    g[j].max(o.gl[j])
                } else {
                    g[j] + o.gl[j]
                };
            }
        }
        a.a4.push((
            name.into(),
            g[0],
            g[1] as f64 / g[0].max(1) as f64,
            g[3],
            g[2],
            g[4] as f64 / flagged.max(1) as f64,
            g[5],
            g[6],
        ));
    }
    a
}

// ---------------------------------------------------------------- Part B

#[derive(Serialize, Default, Clone)]
pub struct Seam {
    pub scheme: String,
    pub tracers: usize,
    pub steps: u64,
    pub crossings: u64,
    pub mismatches: u64,
    pub rate_per_crossing: f64,
    pub tracers_with_mismatch: usize,
    pub max_err_mismatched: f64,
    pub max_err_matched: f64,
    pub failures: usize,
    /// First mismatches: (tracer, step, forward d̂ − r_f, backward d̂ − r_f,
    /// forward flagged), in r_H.
    pub examples: Vec<(String, u64, f64, f64, bool)>,
}

fn seams(all: &[Fixture]) -> Vec<Seam> {
    seams_for(all, &["D", "DG", "DG-R1", "DG-R2"])
}

/// B2's seam statistics for the named schemes of the current study.
pub(crate) fn seams_for(all: &[Fixture], which: &[&str]) -> Vec<Seam> {
    let s_all: Vec<Fixture> = all
        .iter()
        .filter(|f| f.family == Family::S)
        .cloned()
        .collect();
    let rh = hill();
    let rf = FLAG * rh;
    let mut out = Vec::new();
    for &name in which {
        let scheme = schemes()[idx(name)];
        let res = par_map(s_all.clone(), |fx| {
            let (n, dt) = grid(fx.duration, SPP);
            let (hy, start) = hybrid_for(fx, scheme, 0.0, dt);
            let mut tr = start;
            let mut log = Log::default();
            let trial_est = |hy: &Hybrid, t0: f64, t1: f64, h: f64, tr: &Tracer| {
                hy.wh_step(t0, t1, h, tr.r, tr.v)
                    .map(|(r, v)| {
                        let (a0, b0) = hy.rel_state(t0, tr.r, tr.v);
                        let (a1, b1) = hy.rel_state(t1, r, v);
                        closest_estimate(a0, b0, a1, b1, h)
                    })
                    .unwrap_or(0.0)
            };
            let mut fwd = Vec::with_capacity(n as usize);
            for k in 0..n {
                let (t0, t1) = (k as f64 * dt, (k + 1) as f64 * dt);
                let d = trial_est(&hy, t0, t1, dt, &tr);
                let b = log.flagged_steps;
                hy.step(t0, t1, dt, &mut tr, &mut log);
                fwd.push((log.flagged_steps > b, d));
            }
            let crossings = fwd.windows(2).filter(|w| w[0].0 != w[1].0).count() as u64;
            let mut mism = Vec::new();
            for k in (0..n).rev() {
                let (t1, t0) = ((k + 1) as f64 * dt, k as f64 * dt);
                let d = trial_est(&hy, t1, t0, -dt, &tr);
                let b = log.flagged_steps;
                hy.step(t1, t0, -dt, &mut tr, &mut log);
                let flagged = log.flagged_steps > b;
                let (ff, fd) = fwd[k as usize];
                if flagged != ff {
                    mism.push((k, (fd - rf) / rh, (d - rf) / rh, ff));
                }
            }
            let err = (tr.r - start.r).norm() / start.r.norm();
            (fx.id.clone(), n, crossings, mism, err, log.failed)
        });
        let mut s = Seam {
            scheme: name.into(),
            tracers: res.len(),
            ..Default::default()
        };
        for (id, n, c, m, e, failed) in &res {
            s.steps += n;
            s.crossings += c;
            s.mismatches += m.len() as u64;
            s.failures += *failed as usize;
            if m.is_empty() {
                s.max_err_matched = s.max_err_matched.max(*e);
            } else {
                s.tracers_with_mismatch += 1;
                s.max_err_mismatched = s.max_err_mismatched.max(*e);
                for x in m {
                    if s.examples.len() < 12 {
                        s.examples.push((id.clone(), x.0, x.1, x.2, x.3));
                    }
                }
            }
        }
        s.rate_per_crossing = s.mismatches as f64 / s.crossings.max(1) as f64;
        out.push(s);
    }
    out
}

// ---------------------------------------------------------------- Part C

/// Port of Codex's Verus-verified `cert.rs` executable functions
/// (Cosmos-Verus-pilot.zip): identical integer arithmetic. Only the
/// separating-axis skip is ported; the proofs are not re-run here.
mod cert {
    #[derive(Clone, Copy, Debug)]
    pub struct P {
        pub x: i32,
        pub y: i32,
        pub z: i32,
    }

    fn axis(a: i32, b: i32, d: i64) -> bool {
        (a as i64 > d && b as i64 > d) || ((a as i64) < -d && (b as i64) < -d)
    }

    pub fn may_skip(a: &P, b: &P, r: u32, e: u32, valid: bool) -> bool {
        if !valid {
            return false;
        }
        let d = r as i64 + e as i64;
        axis(a.x, b.x, d) || axis(a.y, b.y, d) || axis(a.z, b.z, d)
    }

    fn bound(a: i32, b: i32, m: i32) -> u32 {
        let residual = m as i64 - (b as i64 - a as i64);
        let mag = if residual < 0 { -residual } else { residual };
        ((mag + 3) / 4) as u32
    }

    fn max_of(u: u32, v: u32) -> u32 {
        if u > v { u } else { v }
    }

    fn axis_bound(a: i32, b: i32, m0: i32, m1: i32) -> u32 {
        max_of(bound(a, b, m0), bound(a, b, m1))
    }

    pub fn envelope(a: &P, b: &P, m0: &P, m1: &P) -> u32 {
        max_of(
            axis_bound(a.x, b.x, m0.x, m1.x),
            max_of(
                axis_bound(a.y, b.y, m0.y, m1.y),
                axis_bound(a.z, b.z, m0.z, m1.z),
            ),
        )
    }

    pub fn skip_cubic(a: &P, b: &P, m0: &P, m1: &P, r: u32, valid: bool) -> bool {
        let e = envelope(a, b, m0, m1);
        may_skip(a, b, r, e, valid)
    }
}

/// Integer grid point in units `u`, rounded to nearest; None if not
/// representable.
fn grid_pt(v: Vec3, u: f64) -> Option<cert::P> {
    let c = |x: f64| {
        let q = (x / u).round();
        (q.is_finite() && q.abs() < i32::MAX as f64 - 2.0).then_some(q as i32)
    };
    Some(cert::P {
        x: c(v.x)?,
        y: c(v.y)?,
        z: c(v.z)?,
    })
}

/// The ported certificate on one step's endpoint data (moon-relative
/// positions and h·velocities), radius r_f: true = skip.
fn cert_skip(a: Vec3, wa: Vec3, b: Vec3, wb: Vec3, h: f64, rf: f64) -> bool {
    let u = rf / 8192.0;
    let p = (
        grid_pt(a, u),
        grid_pt(b, u),
        grid_pt(wa * h, u),
        grid_pt(wb * h, u),
    );
    match p {
        (Some(a), Some(b), Some(m0), Some(m1)) => {
            cert::skip_cubic(&a, &b, &m0, &m1, 8192 + 1, true)
        }
        _ => false,
    }
}

/// Physical-bridge variant (unverified extension): the separating-axis test
/// on accurate endpoints with margin A·h²/8 per axis, A bounding each
/// component of relative acceleration on a path outside r_f.
fn bridge_skip(a: Vec3, b: Vec3, h: f64, rf: f64, rm: f64) -> bool {
    let u = rf / 8192.0;
    let mut rho_max = a.norm().max(b.norm());
    let mut dev = 0.0;
    for _ in 0..4 {
        let a_bound =
            GM_MOON / (rf * rf) + 2.0 * GM_PLANET * rho_max / ((rm - rho_max).max(1e-3)).powi(3);
        dev = a_bound * h * h / 8.0;
        rho_max = a.norm().max(b.norm()) + dev * std::f64::consts::SQRT_2;
    }
    let e = (dev / u).ceil() + 1.0;
    if !(e.is_finite() && e < 1e9) {
        return false;
    }
    match (grid_pt(a, u), grid_pt(b, u)) {
        (Some(pa), Some(pb)) => cert::may_skip(&pa, &pb, 8192 + 1, e as u32, true),
        _ => false,
    }
}

#[derive(Serialize, Default, Clone)]
pub struct Obs {
    pub set: String,
    pub steps: u64,
    pub truth_inside: u64,
    pub trigger_flags: u64,
    pub trigger_misses: u64,
    pub trigger_false: u64,
    pub cert_refine: u64,
    pub cert_unsafe: u64,
    pub bridge_refine: u64,
    pub bridge_unsafe: u64,
    pub truth_failures: u64,
    pub examples: Vec<String>,
}

impl Obs {
    fn add(&mut self, other: &Obs) {
        self.steps += other.steps;
        self.truth_inside += other.truth_inside;
        self.trigger_flags += other.trigger_flags;
        self.trigger_misses += other.trigger_misses;
        self.trigger_false += other.trigger_false;
        self.cert_refine += other.cert_refine;
        self.cert_unsafe += other.cert_unsafe;
        self.bridge_refine += other.bridge_refine;
        self.bridge_unsafe += other.bridge_unsafe;
        self.truth_failures += other.truth_failures;
        for e in &other.examples {
            if self.examples.len() < 10 {
                self.examples.push(e.clone());
            }
        }
    }
}

/// Observe every base step of DG's forward run on one fixture (or only
/// the step containing `only_t`).
fn observe(fx: &Fixture, only_t: Option<f64>) -> Obs {
    let rh = hill();
    let rf = FLAG * rh;
    let (n, dt) = grid(fx.duration, SPP);
    let (hy, mut tr) = hybrid_for(fx, sch_dg(Rule::Trial), fx.radius, dt);
    let mut log = Log::default();
    let mut o = Obs::default();
    for k in 0..n {
        let (t0, t1) = (k as f64 * dt, (k + 1) as f64 * dt);
        if only_t.is_none_or(|t| t0 <= t && t <= t1) {
            o.steps += 1;
            let (a0, b0) = hy.rel_state(t0, tr.r, tr.v);
            let trial = hy.wh_step(t0, t1, dt, tr.r, tr.v);
            let (flag, cs) = match trial {
                Some((r, v)) => {
                    let (a1, b1) = hy.rel_state(t1, r, v);
                    (
                        closest_estimate(a0, b0, a1, b1, dt) < rf,
                        cert_skip(a0, b0, a1, b1, dt, rf),
                    )
                }
                None => (true, false),
            };
            let truth = hy.accurate_step(t0, t1, tr.r, tr.v);
            match truth {
                None => o.truth_failures += 1,
                Some((m, r1, v1)) => {
                    let (a1, _) = hy.rel_state(t1, r1, v1);
                    let rm = hy.moon_state(t0).0.norm().min(hy.moon_state(t1).0.norm());
                    let bs = bridge_skip(a0, a1, dt, rf, rm);
                    let inside = m < rf;
                    o.truth_inside += inside as u64;
                    o.trigger_flags += flag as u64;
                    o.cert_refine += (!cs) as u64;
                    o.bridge_refine += (!bs) as u64;
                    if inside && !flag {
                        o.trigger_misses += 1;
                        if o.examples.len() < 10 {
                            o.examples.push(format!(
                                "{} step {k}: true min {:.9} r_H, trigger estimate above r_f",
                                fx.id,
                                m / rh
                            ));
                        }
                    }
                    o.trigger_false += (!inside && flag) as u64;
                    o.cert_unsafe += (inside && cs) as u64;
                    o.bridge_unsafe += (inside && bs) as u64;
                }
            }
        }
        hy.step(t0, t1, dt, &mut tr, &mut log);
        if !tr.alive || log.failed {
            break;
        }
    }
    o
}

#[derive(Serialize, Default)]
pub struct PartC {
    pub scored: Obs,
    pub near_graze: Obs,
    /// Codex's 64 quadratic witnesses: (sampled misses of the 32 midpoint
    /// cases, sampled detections of the 32 on-sample cases, certificate
    /// unsafe skips, direction disagreements of the sampled estimator).
    pub witness: (u32, u32, u32, u32),
    /// S 3888 step 331: (forward trigger flagged, forward certificate skip,
    /// backward trigger flagged, backward certificate skip).
    pub s3888: Option<(bool, bool, bool, bool)>,
}

fn part_c(all: &[Fixture], rows: &[Row]) -> PartC {
    let ids: std::collections::BTreeSet<&str> = rows.iter().map(|r| r.id.as_str()).collect();
    let set: Vec<Fixture> = all
        .iter()
        .filter(|f| ids.contains(f.id.as_str()))
        .cloned()
        .collect();
    let mut c = PartC::default();
    c.scored.set = format!("{} scored fixtures, every base step", set.len());
    for o in par_map(set, |fx| observe(fx, None)) {
        c.scored.add(&o);
    }
    let ng = enc::near_graze_fixtures(FLAG * hill());
    c.near_graze.set = format!(
        "{} near-grazing passes about r_f, the step containing t_c",
        ng.len()
    );
    for o in par_map(ng, |fx| observe(fx, fx.design.map(|d| d.0))) {
        c.near_graze.add(&o);
    }
    // Witnesses: unit radius, unit step, quadratic paths (exact cubics).
    let (mut miss, mut det, mut unsafe_, mut dis) = (0, 0, 0, 0);
    for k in 0..32 {
        for shift in [0.0, 0.5] {
            let cc = (k as f64 + shift) / 32.0;
            let ep = |t: f64| {
                let x = t - cc;
                (
                    Vec3::new(x, 1.0 - 1.0 / 8192.0 + x * x, 0.0),
                    Vec3::new(1.0, 2.0 * x, 0.0),
                )
            };
            let (a, va) = ep(0.0);
            let (b, vb) = ep(1.0);
            let d = closest_estimate(a, va, b, vb, 1.0);
            let back = closest_estimate(b, vb, a, va, -1.0);
            dis += ((d < 1.0) != (back < 1.0)) as u32;
            if shift == 0.0 {
                det += (d < 1.0) as u32;
            } else {
                miss += (d >= 1.0) as u32;
            }
            unsafe_ += cert_skip(a, va, b, vb, 1.0, 1.0) as u32;
        }
    }
    c.witness = (miss, det, unsafe_, dis);
    // S 3888, step 331.
    if let Some(fx) = all.iter().find(|f| f.id == "S 3888") {
        let (n, dt) = grid(fx.duration, SPP);
        let rf = FLAG * hill();
        let (hy, mut tr) = hybrid_for(fx, sch_d(), 0.0, dt);
        let mut log = Log::default();
        let k0 = 331u64;
        let mut fwd = None;
        for k in 0..n {
            let (t0, t1) = (k as f64 * dt, (k + 1) as f64 * dt);
            if k == k0 {
                let (a0, b0) = hy.rel_state(t0, tr.r, tr.v);
                let (r, v) = hy.wh_step(t0, t1, dt, tr.r, tr.v).unwrap();
                let (a1, b1) = hy.rel_state(t1, r, v);
                fwd = Some((
                    closest_estimate(a0, b0, a1, b1, dt) < rf,
                    cert_skip(a0, b0, a1, b1, dt, rf),
                ));
            }
            hy.step(t0, t1, dt, &mut tr, &mut log);
            if k == k0 {
                let (a0, b0) = hy.rel_state(t1, tr.r, tr.v);
                let (r, v) = hy.wh_step(t1, t0, -dt, tr.r, tr.v).unwrap();
                let (a1, b1) = hy.rel_state(t0, r, v);
                let bwd = (
                    closest_estimate(a0, b0, a1, b1, -dt) < rf,
                    cert_skip(a0, b0, a1, b1, -dt, rf),
                );
                let f = fwd.unwrap();
                c.s3888 = Some((f.0, f.1, bwd.0, bwd.1));
                break;
            }
        }
    }
    c
}

// ---------------------------------------------------------------- Part D

/// EXP-038's input corrector (operators from research/reviews/
/// gpu-efficiency-001/correctors/src/sim.rs at 732da58). Coefficients:
/// Wisdom, Holman & Touma 1996, corrected in Wisdom 2006 (AJ 131, 2294),
/// appendix; REBOUND WHFast uses the same values.
#[allow(clippy::excessive_precision)]
mod c5 {
    #[derive(Clone, Copy)]
    pub enum Op {
        D(f64),
        K(f64),
    }
    const CA1: f64 = 0.41833001326703777398908601289259374469640768464934;
    const CA2: f64 = 0.83666002653407554797817202578518748939281536929867;
    const B51: f64 = -0.0083001986759332891664501193034244790614366604097090;
    const B52: f64 = 0.041500993379666445832250596517122395307183302048545;

    fn z(a: f64, b: f64) -> [Op; 5] {
        [Op::D(a), Op::K(-b), Op::D(-2.0 * a), Op::K(b), Op::D(a)]
    }

    /// Order-5 corrector; inv = +1 maps real → mapping, −1 the reverse.
    pub fn corrector(inv: f64) -> Vec<Op> {
        let pairs = [(CA2, B51), (CA1, B52)];
        let mut seq = Vec::new();
        for &(a, b) in &pairs {
            seq.extend(z(-a, -inv * b));
        }
        for &(a, b) in pairs.iter().rev() {
            seq.extend(z(a, inv * b));
        }
        seq
    }
}

/// One tracer under the corrector's operators, with time = (k + off)·dt.
struct Cs {
    r: Vec3,
    v: Vec3,
    t: f64,
    dt: f64,
    gm_p: f64,
    tb: TwoBody,
}

impl Cs {
    fn apply(&mut self, op: c5::Op) {
        match op {
            c5::Op::D(f) => {
                let (r, v, _) = kepler_drift(self.gm_p, self.r, self.v, f * self.dt).unwrap_or((
                    Vec3::new(f64::NAN, 0.0, 0.0),
                    Vec3::new(f64::NAN, 0.0, 0.0),
                    0,
                ));
                self.r = r;
                self.v = v;
                self.t += f * self.dt;
            }
            c5::Op::K(f) => {
                let rs = self.tb.relative(self.t).expect("bound");
                let gm = self.tb.gm_secondary;
                let rs3 = rs.norm2() * rs.norm();
                let indirect = rs * (gm / rs3);
                let d = rs - self.r;
                let d2 = d.norm2();
                let a = d * (gm / (d2 * d2.sqrt())) - indirect;
                self.v += a * (f * self.dt);
            }
        }
    }

    fn closed(&mut self, seq: &[c5::Op]) {
        let t = self.t;
        for &op in seq {
            self.apply(op);
        }
        self.t = t;
    }
}

/// Corrected WH16 (EXP-038 Kind::InA, FULL output): physical state at
/// k·dt after k steps.
fn corrected_wh(r: Vec3, v: Vec3, tb: TwoBody, dt: f64, k: u64) -> (Vec3, Vec3) {
    let mut s = Cs {
        r,
        v,
        t: 0.0,
        dt,
        gm_p: tb.gm_central,
        tb,
    };
    s.closed(&c5::corrector(1.0));
    s.apply(c5::Op::D(-0.5));
    s.apply(c5::Op::K(-0.5));
    for j in 0..k {
        s.t = (j as f64 - 0.5) * dt;
        s.apply(c5::Op::K(0.5));
        s.apply(c5::Op::D(1.0));
        s.apply(c5::Op::K(0.5));
    }
    s.t = (k as f64 - 0.5) * dt;
    s.apply(c5::Op::K(0.5));
    s.apply(c5::Op::D(0.5));
    s.t = k as f64 * dt;
    s.closed(&c5::corrector(-1.0));
    (s.r, s.v)
}

#[derive(Serialize, Default, Clone)]
pub struct Bulk {
    pub id: String,
    pub family: String,
    pub d_ref: f64,
    pub t_trig: f64,
    /// D1 position error at t_trig / d_ref: WH16, corrected WH16, WH1024.
    pub d1: [f64; 3],
    /// D2 d_min error from D_ref started at t_trig / d_ref: WH16,
    /// corrected, WH1024; and the reference-start d_min's own error.
    pub d2: [f64; 3],
    pub ref_start_err: f64,
    /// Reference moon distance at t_trig, in r_H (for the post-hoc split
    /// suggested by the corrector session: corrector validity near the moon).
    pub handoff_rh: f64,
}

fn first_min_after(hy: &Hybrid, mut tr: Tracer, k0: u64, n: u64, dt: f64) -> Option<f64> {
    if !(tr.r.is_finite() && tr.v.is_finite()) {
        return None;
    }
    let mut log = Log::default();
    for k in k0..n {
        hy.step(k as f64 * dt, (k + 1) as f64 * dt, dt, &mut tr, &mut log);
        if log.failed {
            return None;
        }
        if let Some(m) = log.minima.first() {
            return Some(m.1);
        }
    }
    None
}

fn part_d(all: &[Fixture], refs: &BTreeMap<String, Ref>, rows: &[Row]) -> Vec<Bulk> {
    let rh = hill();
    let k_dg = idx("DG");
    let work: Vec<(Fixture, f64, f64)> = rows
        .iter()
        .filter(|r| ["G", "C", "F", "X", "S"].contains(&r.family.as_str()))
        .filter_map(|r| {
            let rf = &refs[&r.id];
            if rf.sensitive || rf.collisional || rf.hit.is_some() {
                return None;
            }
            let ev = rf.events.first()?;
            if ev.1 < 0.05 * rh {
                return None;
            }
            let span = r.runs[k_dg]
                .flag_spans
                .iter()
                .find(|s| s.0 <= ev.0 && ev.0 <= s.1)?;
            let fx = all.iter().find(|f| f.id == r.id)?.clone();
            Some((fx, span.0, ev.1))
        })
        .collect();
    par_map(work, |w| bulk_one(&w.0, w.1, w.2))
}

/// Part D for one reference event whose first flagged step starts at t_trig.
fn bulk_one(fx: &Fixture, t_trig: f64, d_ref: f64) -> Bulk {
    let rh = hill();
    let (n, dt) = grid(fx.duration, SPP);
    let k = (t_trig / dt).round() as u64;
    let sc = scenario_of(&[fx]);
    let wh0 = WhTracers::new(&sc.state, &sc.force, dt).unwrap();
    let tb = wh0.perturber.unwrap();
    // Reference state at k·dt.
    let mut integ = Integrator::new_relative(fx.sys, Method::Bs { tol: 1e-14 });
    let yr = from_rel(&integ.integrate(0.0, &to_rel(&fx.y0), k as f64 * dt, &mut |_, _| {}));
    let rr = Vec3::new(yr[4] - yr[0], yr[5] - yr[1], 0.0);
    let vr = Vec3::new(yr[10] - yr[6], yr[11] - yr[7], 0.0);
    // WH16 and WH1024.
    let mut wh = WhTracers::new(&sc.state, &sc.force, dt).unwrap();
    for _ in 0..k {
        wh.step();
    }
    let mut wh64 = WhTracers::new(&sc.state, &sc.force, dt / 64.0).unwrap();
    for _ in 0..64 * k {
        wh64.step();
    }
    let corr = corrected_wh(wh0.r[0], wh0.v[0], tb, dt, k);
    let bulks = [(wh.r[0], wh.v[0]), corr, (wh64.r[0], wh64.v[0])];
    let hy = Hybrid::new(
        Config {
            scheme: sch_dref(),
            r_flag: FLAG * rh,
            radius: 0.0,
        },
        tb,
    );
    let start = |r: Vec3, v: Vec3| Tracer { r, v, alive: true };
    let d_from_ref = first_min_after(&hy, start(rr, vr), k, n, dt);
    let mut b = Bulk {
        id: fx.id.clone(),
        family: fx.family.name().into(),
        d_ref,
        t_trig: k as f64 * dt,
        ..Default::default()
    };
    b.ref_start_err = d_from_ref
        .map(|d| (d - d_ref).abs() / d_ref)
        .unwrap_or(f64::INFINITY);
    b.handoff_rh = (Vec3::new(yr[4] - yr[2], yr[5] - yr[3], 0.0)).norm() / rh;
    for (j, (r, v)) in bulks.iter().enumerate() {
        b.d1[j] = if r.is_finite() && v.is_finite() {
            (*r - rr).norm() / d_ref
        } else {
            f64::INFINITY
        };
        b.d2[j] = match (first_min_after(&hy, start(*r, *v), k, n, dt), d_from_ref) {
            (Some(x), Some(y)) => (x - y).abs() / d_ref,
            _ => f64::INFINITY,
        };
    }
    b
}

// ----------------------------------------------------------- B1 diagnostic

fn s3888_md(all: &[Fixture]) -> String {
    let mut md = String::from(
        "# EXP-040 Part B1: S 3888 forward and backward step data (generated)\n\nEvery step whose backward trigger decision differs from the forward one. Distances in r_H; r_f = 5 r_H.\n\n| Scheme | Step | Forward start distance | Forward d̂ − r_f | Forward method | Backward start distance | Backward d̂ − r_f | Backward method | Round-trip error |\n|---|---:|---:|---:|---|---:|---:|---|---:|\n",
    );
    let Some(fx) = all.iter().find(|f| f.id == "S 3888") else {
        return md;
    };
    let rh = hill();
    let rf = FLAG * rh;
    let (n, dt) = grid(fx.duration, SPP);
    for name in ["D", "DG", "DG-R1", "DG-R2"] {
        let (hy, start) = hybrid_for(fx, schemes()[idx(name)], 0.0, dt);
        let mut tr = start;
        let mut log = Log::default();
        let est = |hy: &Hybrid, t0: f64, t1: f64, h: f64, tr: &Tracer| {
            hy.wh_step(t0, t1, h, tr.r, tr.v)
                .map(|(r, v)| {
                    let (a0, b0) = hy.rel_state(t0, tr.r, tr.v);
                    let (a1, b1) = hy.rel_state(t1, r, v);
                    closest_estimate(a0, b0, a1, b1, h)
                })
                .unwrap_or(0.0)
        };
        let mut fwd = Vec::new();
        for k in 0..n {
            let (t0, t1) = (k as f64 * dt, (k + 1) as f64 * dt);
            let d0 = (tr.r - hy.moon_state(t0).0).norm();
            let e = est(&hy, t0, t1, dt, &tr);
            let b = log.flagged_steps;
            hy.step(t0, t1, dt, &mut tr, &mut log);
            fwd.push((log.flagged_steps > b, e, d0));
        }
        let mut rows = Vec::new();
        for k in (0..n).rev() {
            let (t1, t0) = ((k + 1) as f64 * dt, k as f64 * dt);
            let d1 = (tr.r - hy.moon_state(t1).0).norm();
            let e = est(&hy, t1, t0, -dt, &tr);
            let b = log.flagged_steps;
            hy.step(t1, t0, -dt, &mut tr, &mut log);
            let f = log.flagged_steps > b;
            let (ff, fe, fd0) = fwd[k as usize];
            if f != ff {
                rows.push((k, fd0, fe, ff, d1, e, f));
            }
        }
        let err = (tr.r - start.r).norm() / start.r.norm();
        if rows.is_empty() {
            let _ = writeln!(md, "| {name} | none | | | | | | | {} |", sci(err));
        }
        for (k, fd0, fe, ff, d1, e, f) in rows {
            let m = |b: bool| if b { "fallback" } else { "WH" };
            let _ = writeln!(
                md,
                "| {name} | {k} | {:.9} | {:+.3e} | {} | {:.9} | {:+.3e} | {} | {} |",
                fd0 / rh,
                (fe - rf) / rh,
                m(ff),
                d1 / rh,
                (e - rf) / rh,
                m(f),
                sci(err)
            );
        }
    }
    md
}

// ------------------------------------------------------------------ finish

#[derive(Serialize)]
pub struct Extras {
    pub part_a: PartA,
    pub seams: Vec<Seam>,
    pub part_c: PartC,
    pub part_d: Vec<Bulk>,
    pub eligible: Vec<(String, bool, Vec<String>)>,
    pub decision: String,
    pub predictions: Vec<(String, bool, String)>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn finish(
    out: PathBuf,
    started: Instant,
    criteria: Vec<Criterion>,
    rvs: Vec<Rv>,
    horse: Vec<Turnarounds>,
    perf: Perf,
    info_h: Vec<Criterion>,
    rows: Vec<Row>,
    all: &[Fixture],
    refs: &BTreeMap<String, Ref>,
) -> ExitCode {
    eprintln!("  Part A extras…");
    let part_a = part_a(all, refs, &rows);
    eprintln!("  Part B seams on 4,096 S round trips…");
    let seams = seams(all);
    eprintln!("  Part C observation…");
    let part_c = part_c(all, &rows);
    eprintln!("  Part D bulk accuracy…");
    let part_d = part_d(all, refs, &rows);
    let s3888 = s3888_md(all);
    let elig: Vec<(String, bool, Vec<String>)> = DGS
        .iter()
        .map(|n| {
            let (ok, bad) = eligible(&criteria, n);
            (n.to_string(), ok, bad)
        })
        .collect();
    let p2_16k = |n: &str| {
        perf.p2
            .iter()
            .find(|x| x.0 == n && x.1 == 4096 && x.2 == 16)
            .map(|x| x.3)
    };
    let a3_of = |n: &str| {
        part_a
            .a3
            .iter()
            .find(|x| x.0 == n)
            .map(|x| x.7)
            .unwrap_or(false)
    };
    let decision = if let Some(best) = elig.iter().filter(|x| x.1).min_by(|a, b| {
        p2_16k(&a.0)
            .unwrap_or(f64::INFINITY)
            .total_cmp(&p2_16k(&b.0).unwrap_or(f64::INFINITY))
    }) {
        format!(
            "Rule 2: {} is eligible{}. Recommend it for architectural review (ADR-029, provisional); no production adoption.",
            best.0,
            p2_16k(&best.0)
                .map(|m| format!(" (P2 at 4,096 simultaneous encounters on 16 threads: {m:.1} ms)"))
                .unwrap_or_default()
        )
    } else {
        let best = elig.iter().min_by_key(|x| x.2.len()).cloned().unwrap();
        let only_rv1 = best.2.iter().all(|g| g.starts_with("RV1"));
        let lb_ok = !best.2.iter().any(|g| g.starts_with("B·"));
        if only_rv1 && a3_of(&best.0) {
            format!(
                "Rule 3: no DG variant is eligible. The best ({}) fails only RV1 and passes it on matched-decision fixtures (A3): the fallback is time-symmetric and the switching seam is the remaining obstacle. Next: a changeover whose two sides agree at the seam (C's smooth split with the symmetric Gauss–Legendre inner integrator).",
                best.0
            )
        } else if !a3_of(&best.0) || !lb_ok {
            format!(
                "Rule 4: no DG variant is eligible, and the best ({}) fails A3 or Layer B ({}). Next: a regularized symmetric inner integrator (Sundman-time Gauss–Legendre).",
                best.0,
                best.2.join("; ")
            )
        } else {
            format!(
                "No rule applies cleanly: no DG variant is eligible; the best ({}) fails {}. Reported for review.",
                best.0,
                best.2.join("; ")
            )
        }
    };
    // Predictions.
    let mut pr: Vec<(String, bool, String)> = Vec::new();
    let pass_all = |name: &str, ids: &[&str]| {
        ids.iter()
            .all(|id| find(&criteria, id, name).iter().all(|x| x.pass))
    };
    let y1 = pass_all(
        "DG",
        &[
            "B·S1",
            "B·S2",
            "B·S10",
            "B·S11",
            "A·S3",
            "A·S6",
            "A·S7",
            "A·S8",
            "A·S8 (reference set)",
            "A·S10",
        ],
    );
    pr.push((
        "Y1".into(),
        y1,
        format!("DG passes Layer B, S3, S6, S7, S8 and S10: {y1}"),
    ));
    let y2 = !pass_all("DG-F", &["A·S8", "A·S8 (reference set)"]);
    pr.push(("Y2".into(), y2, format!("DG-F fails S8: {y2}")));
    let y3 = a3_of("DG") && !a3_of("D");
    pr.push((
        "Y3".into(),
        y3,
        format!("matched-decision RV1: DG {}, D {}", a3_of("DG"), a3_of("D")),
    ));
    let rv1 = |n: &str| {
        find(&criteria, "RV1", n)
            .first()
            .map(|x| x.pass)
            .unwrap_or(false)
    };
    let dg_3888 = s3888
        .lines()
        .any(|l| l.starts_with("| DG | ") && !l.contains("| none |"));
    let y4 = !rv1("DG") && dg_3888;
    pr.push((
        "Y4".into(),
        y4,
        format!(
            "DG fails RV1: {}; DG mismatches at S 3888: {dg_3888}",
            !rv1("DG")
        ),
    ));
    let r1_3888 = s3888
        .lines()
        .any(|l| l.starts_with("| DG-R1 | ") && !l.contains("| none |"));
    let all_mism = seams.iter().all(|s| s.mismatches > 0);
    pr.push((
        "Y5".into(),
        !r1_3888 && all_mism,
        format!(
            "DG-R1 mismatch at S 3888: {r1_3888}; every rule has a mismatch over 4,096 round trips: {all_mism} ({})",
            seams
                .iter()
                .map(|s| format!("{} {}", s.scheme, s.mismatches))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    ));
    let same_n = 1.0 - part_a.a2_n_differs as f64 / part_a.a2_steps.max(1) as f64;
    pr.push((
        "Y6".into(),
        part_a.a2_max <= 1e-12 && same_n >= 0.99 && part_a.a2_failures == 0,
        format!(
            "fallback-only max {} (≤ 1e-12), same N in {:.4} of {} steps, failures {}",
            sci(part_a.a2_max),
            same_n,
            part_a.a2_steps,
            part_a.a2_failures
        ),
    ));
    let med = |s: &str| {
        let v: Vec<f64> = perf.p1.iter().filter(|x| x.0 == s).map(|x| x.3).collect();
        if v.is_empty() { f64::NAN } else { median(v) }
    };
    pr.push((
        "Y7".into(),
        med("DG") >= 2.0 * med("D"),
        format!(
            "median of P1 class medians: DG {:.1} µs, D {:.1} µs",
            med("DG"),
            med("D")
        ),
    ));
    let c = &part_c;
    let syn_miss = c.near_graze.trigger_misses + c.witness.0 as u64;
    let unsafe_all = c.scored.cert_unsafe
        + c.scored.bridge_unsafe
        + c.near_graze.cert_unsafe
        + c.near_graze.bridge_unsafe
        + c.witness.2 as u64;
    let y8 = syn_miss >= 1 && unsafe_all == 0 && c.scored.cert_refine >= 2 * c.scored.trigger_flags;
    pr.push((
        "Y8".into(),
        y8,
        format!(
            "synthetic trigger misses {syn_miss}; unsafe skips {unsafe_all}; certificate refines {} vs trigger flags {}",
            c.scored.cert_refine, c.scored.trigger_flags
        ),
    ));
    let deep: Vec<&Bulk> = part_d
        .iter()
        .filter(|b| b.family != "S" && b.d_ref < 0.2 * hill())
        .collect();
    let lost = deep.iter().filter(|b| b.d2[0] > 1e-3).count();
    let d1w = median(part_d.iter().map(|b| b.d1[0]).collect());
    let d1c = median(part_d.iter().map(|b| b.d1[1]).collect());
    pr.push((
        "Y9".into(),
        2 * lost >= deep.len() && !deep.is_empty() && d1c * 10.0 <= d1w,
        format!(
            "WH16 loses > 1e-3 of d_min in {lost} of {} deep G/C/F/X events; median D1: WH16 {}, corrected {}",
            deep.len(),
            sci(d1w),
            sci(d1c)
        ),
    ));
    pr.push((
        "Y10".into(),
        false,
        "evaluated from Part E (cosmos-viewer frame benchmark) in the report".into(),
    ));
    pr.push((
        "Y11".into(),
        decision.starts_with("Rule 3"),
        format!("outcome: {}", decision.split(':').next().unwrap_or("")),
    ));
    let extras = Extras {
        part_a,
        seams,
        part_c,
        part_d,
        eligible: elig.clone(),
        decision: decision.clone(),
        predictions: pr.clone(),
    };
    let b = Baseline {
        schema: "cosmos-bench/exp-040/v1".into(),
        metadata: metadata::collect(),
        protocol: "docs/validation/encounter-symmetric-d-protocol.md".into(),
        hill_radius: hill(),
        criteria,
        reversibility: rvs,
        horseshoes: horse,
        perf,
        eligible: elig.iter().filter(|x| x.1).map(|x| x.0.clone()).collect(),
        decision: decision.clone(),
        predictions: Vec::new(),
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
    std::fs::write(
        out.join("extras.json"),
        serde_json::to_string(&extras).expect("json") + "\n",
    )
    .expect("write");
    std::fs::write(out.join("s3888.md"), &s3888).expect("write");
    let mut md = results_md(&b, &[], &[]).replace(
        "# EXP-037: encounter options D and E (generated)",
        "# EXP-040: symmetric D (generated)",
    );
    md.push_str(&extras_md(&extras));
    std::fs::write(out.join("results.md"), &md).expect("write");
    print!("{md}");
    eprintln!(
        "wrote {} ({:.0} s)",
        out.display(),
        started.elapsed().as_secs_f64()
    );
    let _ = (cands(), dref(), study());
    ExitCode::SUCCESS
}

fn extras_md(e: &Extras) -> String {
    let mut md = String::new();
    let _ = writeln!(
        md,
        "\n## Eligibility (EXP-037 gates)\n\n| Variant | Eligible | Gate failures |\n|---|---|---|"
    );
    for (n, ok, bad) in &e.eligible {
        let _ = writeln!(
            md,
            "| {n} | {} | {} |",
            if *ok { "yes" } else { "no" },
            bad.join("; ")
        );
    }
    let _ = writeln!(md, "\n**Decision.** {}\n", e.decision);
    let _ = writeln!(
        md,
        "## Predictions\n\n| Id | Held | Detail |\n|---|---|---|"
    );
    for (id, ok, d) in &e.predictions {
        let _ = writeln!(
            md,
            "| {id} | {} | {} |",
            if *ok { "held" } else { "**did not hold**" },
            d.replace('|', "\\|")
        );
    }
    let a = &e.part_a;
    let _ = writeln!(
        md,
        "\n## Part A\n\n**A2 fallback-only round trips** (DG's flagged steps, RV1 population): {} steps, median {}, max {}, {} above 1e-12, forward and backward N differ in {}, failures {}.\n\n**A3 RV1 by decision matching** (no replay):\n\n| Scheme | Fixtures | With a mismatch | Matched median | Matched max (worst) | Mismatched max | RV1 on matched |\n|---|---:|---:|---:|---|---:|---|",
        a.a2_steps,
        sci(a.a2_median),
        sci(a.a2_max),
        a.a2_over_1e12,
        a.a2_n_differs,
        a.a2_failures
    );
    for x in &a.a3 {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} ({}) | {} | {} |",
            x.0,
            x.1,
            x.2,
            sci(x.3),
            sci(x.4),
            x.5,
            sci(x.6),
            if x.7 { "pass" } else { "FAIL" }
        );
    }
    let _ = writeln!(
        md,
        "\n**A4 collocation solves** (scored reference set, 16 steps):\n\n| Variant | Solves | Sweeps per solve | Max sweeps | Non-converged | Substeps per flagged step | Max N | Rejected fallbacks |\n|---|---:|---:|---:|---:|---:|---:|---:|"
    );
    for x in &a.a4 {
        let _ = writeln!(
            md,
            "| {} | {} | {:.2} | {} | {} | {:.1} | {} | {} |",
            x.0, x.1, x.2, x.3, x.4, x.5, x.6, x.7
        );
    }
    let _ = writeln!(
        md,
        "\n## Part B · seams over 4,096 S round trips\n\n| Scheme | Steps | Trigger crossings | Mismatches | Per crossing | Tracers with a mismatch | Max error, mismatched | Max error, matched | Failures |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|"
    );
    for s in &e.seams {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            s.scheme,
            s.steps,
            s.crossings,
            s.mismatches,
            sci(s.rate_per_crossing),
            s.tracers_with_mismatch,
            sci(s.max_err_mismatched),
            sci(s.max_err_matched),
            s.failures
        );
    }
    let _ = writeln!(
        md,
        "\nMismatch examples (forward and backward trial d̂ − r_f in r_H):\n"
    );
    for s in &e.seams {
        for x in &s.examples {
            let _ = writeln!(
                md,
                "- {} {} step {}: forward {:+.3e} ({}), backward {:+.3e}",
                s.scheme,
                x.0,
                x.1,
                x.2,
                if x.4 { "fallback" } else { "WH" },
                x.3
            );
        }
    }
    let c = &e.part_c;
    let _ = writeln!(
        md,
        "\n## Part C · certificate observation\n\n| Set | Steps | Truth inside r_f | Trigger flags | Trigger misses | Trigger false alarms | Certificate refines | Certificate unsafe skips | Bridge refines | Bridge unsafe skips | Truth failures |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"
    );
    for o in [&c.scored, &c.near_graze] {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            o.set,
            o.steps,
            o.truth_inside,
            o.trigger_flags,
            o.trigger_misses,
            o.trigger_false,
            o.cert_refine,
            o.cert_unsafe,
            o.bridge_refine,
            o.bridge_unsafe,
            o.truth_failures
        );
    }
    for o in [&c.scored, &c.near_graze] {
        for x in &o.examples {
            let _ = writeln!(md, "- {x}");
        }
    }
    let _ = writeln!(
        md,
        "\nCodex's quadratic witnesses: sampled trigger missed {} of 32 midpoint cases and detected {} of 32 on-sample cases; certificate unsafe skips {}; sampled direction disagreements {}.\n\nS 3888 step 331 (forward trigger flagged, forward certificate skip, backward trigger flagged, backward certificate skip): {:?}.",
        c.witness.0, c.witness.1, c.witness.2, c.witness.3, c.s3888
    );
    let _ = writeln!(
        md,
        "\n## Part D · accuracy lost before the trigger\n\nPer reference event at the start of its first flagged step. D1: position error / d_ref. D2: d_min error of D_ref started from the bulk state, relative to D_ref started from the reference state, / d_ref.\n\n| Family | Class | Events | D1 WH16 median (max) | D1 corrected | D1 WH1024 | D2 WH16 median (max) | D2 corrected | D2 WH1024 | D2 > 1e-3: WH16 / corrected / WH1024 |\n|---|---|---:|---|---|---|---|---|---|---|"
    );
    let rh = hill();
    for fam in ["G", "C", "F", "X", "S"] {
        for (cls, lo, hi) in [
            ("< 0.2 r_H", 0.0, 0.2),
            ("0.2–1 r_H", 0.2, 1.0),
            ("≥ 1 r_H", 1.0, f64::INFINITY),
        ] {
            let v: Vec<&Bulk> = e
                .part_d
                .iter()
                .filter(|b| b.family == fam && b.d_ref >= lo * rh && b.d_ref < hi * rh)
                .collect();
            if v.is_empty() {
                continue;
            }
            let col = |f: &dyn Fn(&Bulk) -> f64| {
                let xs: Vec<f64> = v.iter().map(|b| f(b)).collect();
                format!(
                    "{} ({})",
                    sci(median(xs.clone())),
                    sci(xs.iter().cloned().fold(0.0, f64::max))
                )
            };
            let over = |j: usize| v.iter().filter(|b| b.d2[j] > 1e-3).count();
            let _ = writeln!(
                md,
                "| {fam} | {cls} | {} | {} | {} | {} | {} | {} | {} | {} / {} / {} |",
                v.len(),
                col(&|b| b.d1[0]),
                col(&|b| b.d1[1]),
                col(&|b| b.d1[2]),
                col(&|b| b.d2[0]),
                col(&|b| b.d2[1]),
                col(&|b| b.d2[2]),
                over(0),
                over(1),
                over(2)
            );
        }
    }
    // Post-hoc presentation (suggested by the corrector session, not in the
    // protocol): D1 split by the moon distance at the handoff.
    let _ = writeln!(
        md,
        "\n**Post-hoc split of D1 by moon distance at the handoff** (corrected WH16 is an expansion about the Kepler flow and may break down near the moon):\n\n| Handoff distance | Events | D1 WH16 median (max) | D1 corrected median (max) | Events where corrected is worse than WH16 |\n|---|---:|---|---|---:|"
    );
    for (lab, lo, hi) in [("< 3 r_H", 0.0, 3.0), ("≥ 3 r_H", 3.0, f64::INFINITY)] {
        let v: Vec<&Bulk> = e
            .part_d
            .iter()
            .filter(|b| b.handoff_rh >= lo && b.handoff_rh < hi)
            .collect();
        if v.is_empty() {
            continue;
        }
        let col = |j: usize| {
            let xs: Vec<f64> = v.iter().map(|b| b.d1[j]).collect();
            format!(
                "{} ({})",
                sci(median(xs.clone())),
                sci(xs.iter().cloned().fold(0.0, f64::max))
            )
        };
        let worse = v.iter().filter(|b| b.d1[1] > b.d1[0]).count();
        let _ = writeln!(
            md,
            "| {lab} | {} | {} | {} | {worse} |",
            v.len(),
            col(0),
            col(1)
        );
    }
    md
}

/// Post-hoc (after EXP-040's confirmatory run): (1) the S tracers where a
/// DG variant fails, with D's closest approach and the subdivision the
/// symmetric rule would need; (2) seam statistics with failed tracers
/// separated from genuine decision mismatches.
pub fn posthoc_sym(out: PathBuf) -> ExitCode {
    let all = enc::fixtures_v3();
    let s_all: Vec<Fixture> = all
        .iter()
        .filter(|f| f.family == Family::S)
        .cloned()
        .collect();
    let rh = hill();
    let rf = FLAG * rh;
    let mut md = String::from(
        "# EXP-040 post-hoc: S8 failures and seam statistics (generated)\n\nPost-hoc analyses after the confirmatory run; not scored.\n\n## DG-R1 failures on the 4,096 point-mass S tracers\n\n| Tracer | D's closest approach / r_H | Failure time | Collisional (< 1e-3 r_H) |\n|---|---:|---:|---|\n",
    );
    let res = par_map(s_all.clone(), |fx| {
        let a = crate::encounter_proto::run_proto_r(fx, sch_dg(R1), FLAG, SPP, None);
        if !a.failed {
            return None;
        }
        let d = crate::encounter_proto::run_proto_r(fx, sch_d(), FLAG, SPP, None);
        let tfail = a.flag_spans.last().map(|s| s.0).unwrap_or(f64::NAN);
        Some((fx.id.clone(), d.d_min_est, tfail))
    });
    let fails: Vec<_> = res.into_iter().flatten().collect();
    let coll = fails
        .iter()
        .filter(|f| f.1.is_some_and(|d| d < 1e-3 * rh))
        .count();
    for (id, d, t) in &fails {
        let _ = writeln!(
            md,
            "| {id} | {} | {t:.3} | {} |",
            d.map(|x| format!("{:.3e}", x / rh)).unwrap_or("—".into()),
            if d.is_some_and(|x| x < 1e-3 * rh) {
                "yes"
            } else {
                "no"
            }
        );
    }
    let _ = writeln!(
        md,
        "\n{} failures; {coll} of them pass within 1e-3 r_H of the point-mass moon (EXP-034's collisional threshold).\n\n## Seams excluding failed tracers (4,096 S round trips)\n\n| Scheme | Tracers kept | Failed tracers | Crossings | Mismatches | Per crossing | Max error, mismatched | Max error, matched |\n|---|---:|---:|---:|---:|---:|---:|---:|",
        fails.len()
    );
    for name in ["D", "DG", "DG-R1", "DG-R2"] {
        let scheme = schemes_of(name);
        let res = par_map(s_all.clone(), |fx| {
            let (n, dt) = grid(fx.duration, SPP);
            let (hy, start) = hybrid_for(fx, scheme, 0.0, dt);
            let mut tr = start;
            let mut log = Log::default();
            let mut fwd = Vec::with_capacity(n as usize);
            for k in 0..n {
                let b = log.flagged_steps;
                hy.step(k as f64 * dt, (k + 1) as f64 * dt, dt, &mut tr, &mut log);
                fwd.push(log.flagged_steps > b);
            }
            let failed_fwd = log.failed;
            let crossings = fwd.windows(2).filter(|w| w[0] != w[1]).count() as u64;
            let mut mism = 0u64;
            for k in (0..n).rev() {
                let b = log.flagged_steps;
                hy.step((k + 1) as f64 * dt, k as f64 * dt, -dt, &mut tr, &mut log);
                mism += ((log.flagged_steps > b) != fwd[k as usize]) as u64;
            }
            let err = (tr.r - start.r).norm() / start.r.norm();
            (failed_fwd || log.failed, crossings, mism, err)
        });
        let kept: Vec<_> = res.iter().filter(|r| !r.0).collect();
        let cr: u64 = kept.iter().map(|r| r.1).sum();
        let mm: u64 = kept.iter().map(|r| r.2).sum();
        let mx_m = kept
            .iter()
            .filter(|r| r.2 > 0)
            .map(|r| r.3)
            .fold(0.0, f64::max);
        let mx_k = kept
            .iter()
            .filter(|r| r.2 == 0)
            .map(|r| r.3)
            .fold(0.0, f64::max);
        let _ = writeln!(
            md,
            "| {name} | {} | {} | {cr} | {mm} | {} | {} | {} |",
            kept.len(),
            res.len() - kept.len(),
            sci(mm as f64 / cr.max(1) as f64),
            sci(mx_m),
            sci(mx_k)
        );
    }
    let _ = rf;
    std::fs::create_dir_all(&out).expect("mkdir");
    std::fs::write(out.join("posthoc.md"), &md).expect("write");
    print!("{md}");
    ExitCode::SUCCESS
}

fn schemes_of(name: &str) -> Scheme {
    match name {
        "D" => sch_d(),
        "DG" => sch_dg(Rule::Trial),
        "DG-R1" => sch_dg(R1),
        "DG-R2" => sch_dg(R2),
        _ => sch_dgf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The non-vacuity checks in Codex's cert.rs main(), on the port.
    #[test]
    fn certificate_port_reproduces_the_verus_main_checks() {
        use cert::{P, may_skip, skip_cubic};
        let a = P {
            x: -3968,
            y: 10113,
            z: 0,
        };
        let b = P {
            x: 4224,
            y: 10369,
            z: 0,
        };
        let m = P {
            x: 8192,
            y: -7936,
            z: 0,
        };
        let n = P {
            x: 8192,
            y: 8448,
            z: 0,
        };
        assert!(!skip_cubic(&a, &b, &m, &n, 8192, true));
        let far = P {
            x: i32::MIN,
            y: 0,
            z: 0,
        };
        let zero = P { x: 0, y: 0, z: 0 };
        assert!(skip_cubic(&far, &far, &zero, &zero, 8192, true));
        assert!(!may_skip(&far, &far, 8192, 2048, false));
        assert!(!may_skip(&a, &b, 8192, 1921, true));
        assert!(!may_skip(&far, &far, u32::MAX, u32::MAX, true));
        let other = P {
            x: i32::MAX,
            y: 0,
            z: 0,
        };
        assert!(!may_skip(&far, &other, 1, 0, true));
    }

    /// Far from the moon, the ported input corrector cuts WH16's position
    /// error against WH at 64× the step by at least ten.
    #[test]
    fn corrector_port_reduces_far_field_error() {
        use cosmos_core::scenario::ring_fixture;
        let sc = ring_fixture(4, 11, true);
        let dt = sc.period / 16.0;
        let k = 400u64;
        let mut wh = WhTracers::new(&sc.state, &sc.force, dt).unwrap();
        let tb = wh.perturber.unwrap();
        let (r0, v0) = (wh.r.clone(), wh.v.clone());
        for _ in 0..k {
            wh.step();
        }
        let mut fine = WhTracers::new(&sc.state, &sc.force, dt / 64.0).unwrap();
        for _ in 0..64 * k {
            fine.step();
        }
        for i in 0..4 {
            let (rc, _) = corrected_wh(r0[i], v0[i], tb, dt, k);
            let e16 = (wh.r[i] - fine.r[i]).norm();
            let ec = (rc - fine.r[i]).norm();
            assert!(
                ec * 10.0 < e16,
                "tracer {i}: corrected {ec:e} vs WH16 {e16:e}"
            );
        }
    }

    /// Part D survives an unbound planet-centred orbit (non-finite bulks)
    /// and gives finite numbers on an ordinary close pass.
    #[test]
    fn bulk_loss_handles_unbound_and_ordinary_passes() {
        let all = enc::fixtures_v3();
        let unbound = all.iter().find(|f| f.id == "C d=0.05 κ=3 s=+1").unwrap();
        let b = bulk_one(unbound, 28.0, 0.05 * hill());
        assert!(
            b.d1.iter()
                .all(|x| x.is_nan() || x.is_infinite() || x.is_finite())
        );
        let ok = all.iter().find(|f| f.id == "C d=0.5 κ=3 s=+1").unwrap();
        let b = bulk_one(ok, 29.0, 0.5 * hill());
        assert!(
            b.d1.iter().all(|x| x.is_finite()) && b.d2.iter().all(|x| x.is_finite()),
            "{:?} {:?}",
            b.d1,
            b.d2
        );
    }

    #[test]
    fn observation_runs_on_a_fixture() {
        let all = enc::fixtures_v3();
        let fx = all.iter().find(|f| f.id == "G b=+2.5").unwrap();
        let o = observe(fx, None);
        assert!(
            o.steps > 100 && o.truth_failures == 0,
            "{} {}",
            o.steps,
            o.truth_failures
        );
        assert_eq!(o.trigger_misses, 0);
        assert_eq!(o.cert_unsafe + o.bridge_unsafe, 0);
    }
}
