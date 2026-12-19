//! EXP-042: Sundman-time symmetric fallback
//! (docs/validation/encounter-sundman-protocol.md).
//!
//! ```text
//! cosmos-bench encounter-proto pilot-ds-deep --out-dir research/archive/EXP-042/pilot
//! ```

use crate::encounter::{median, par_map};
use cosmos_core::Vec3;
use cosmos_reference::encounter::{GM_MOON, GM_PLANET, hill};
use cosmos_reference::hybrid::{Config, Hybrid, Rule, Scheme, Sub};
use cosmos_reference::wh::TwoBody;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

/// The encounter fixtures' planet–moon pair (circular, unit separation).
pub(crate) fn pair() -> TwoBody {
    let q = GM_MOON / (GM_PLANET + GM_MOON);
    let om = (GM_PLANET + GM_MOON).sqrt();
    TwoBody::from_states(
        GM_PLANET,
        GM_MOON,
        (Vec3::new(-q, 0.0, 0.0), Vec3::new(0.0, -om * q, 0.0)),
        (
            Vec3::new(1.0 - q, 0.0, 0.0),
            Vec3::new(0.0, om * (1.0 - q), 0.0),
        ),
        0.0,
    )
    .expect("bound pair")
}

pub(crate) fn sch_ds(sigma: f64, nmax: u32, rule: Rule) -> Scheme {
    Scheme::Ds {
        stages: 4,
        sigma,
        nmax,
        rule,
    }
}

pub(crate) fn sch_dg_r2() -> Scheme {
    Scheme::Dg {
        stages: 4,
        sub: Sub::Sym {
            eta: 0.25,
            nmax: 1 << 14,
        },
        rule: Rule::Band { u: 1e-3 },
    }
}

/// A designed single-step pass: start time, planet-centred state, the
/// nominal impact parameter in r_H.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pass {
    pub t: f64,
    pub r: Vec3,
    pub v: Vec3,
    pub b: f64,
}

/// Straight-line design: the moon-relative path would pass at b·r_H with
/// the given speed, a fraction φ of the way through a base step h.
pub(crate) fn designed_passes(
    depths: &[f64],
    speeds: &[f64],
    phases: &[f64],
    times: &[f64],
    h: f64,
) -> Vec<Pass> {
    let tb = pair();
    let hy = Hybrid::new(
        Config {
            scheme: Scheme::Wh,
            r_flag: 5.0 * hill(),
            radius: 0.0,
        },
        tb,
    );
    let rh = hill();
    let mut out = Vec::new();
    for &b in depths {
        for &v in speeds {
            for &phi in phases {
                for &t in times {
                    for sgn in [1.0, -1.0] {
                        let (rm, vm) = hy.moon_state(t);
                        // Velocity along ±y, offset along x; rotate by the
                        // moon's phase so the geometry varies with t.
                        let ang = t;
                        let (c, s) = (ang.cos(), ang.sin());
                        let rot = |p: Vec3| Vec3::new(c * p.x - s * p.y, s * p.x + c * p.y, 0.0);
                        let rho = rot(Vec3::new(b * rh, -sgn * v * h * phi, 0.0));
                        let w = rot(Vec3::new(0.0, sgn * v, 0.0));
                        out.push(Pass {
                            t,
                            r: rho + rm,
                            v: w + vm,
                            b,
                        });
                    }
                }
            }
        }
    }
    out
}

/// One pass under one fallback: endpoint error against BS 10⁻¹³ (r_H),
/// round trip, N, solves, wall time; None on failure (with the reason).
#[derive(Clone, Debug)]
pub(crate) struct PassOut {
    pub ok: bool,
    pub reason: String,
    pub err_rh: f64,
    pub trip: f64,
    pub n_f: u32,
    pub n_b: u32,
    pub solves: u64,
    pub sync_max: u32,
    pub resid: f64,
    pub us: f64,
}

pub(crate) fn run_pass(scheme: Scheme, p: &Pass, h: f64, truth: &(Vec3, Vec3, f64)) -> PassOut {
    let hy = Hybrid::new(
        Config {
            scheme,
            r_flag: 5.0 * hill(),
            radius: 0.0,
        },
        pair(),
    );
    let rh = hill();
    let t0 = Instant::now();
    let (once, log) = hy.fallback_once(p.t, p.t + h, p.r, p.v);
    let us = t0.elapsed().as_secs_f64() * 1e6;
    let reason = |l: &cosmos_reference::hybrid::Log| {
        let names = ["not converged", "synchronization", "cap", "non-finite"];
        names
            .iter()
            .zip(l.ds_fail)
            .filter(|x| x.1 > 0)
            .map(|x| x.0.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let Some((r1, _v1, _m, n)) = once else {
        return PassOut {
            ok: false,
            reason: reason(&log),
            err_rh: f64::NAN,
            trip: f64::NAN,
            n_f: 0,
            n_b: 0,
            solves: log.gl_solves,
            sync_max: log.ds_max_sync,
            resid: log.ds_max_resid,
            us,
        };
    };
    let rt = hy.fallback_round_trip_log(p.t, p.t + h, p.r, p.v);
    let (trip, n_b) = match &rt {
        Ok(x) => (x.0, x.2),
        Err(_) => (f64::INFINITY, 0),
    };
    PassOut {
        ok: true,
        reason: String::new(),
        err_rh: (r1 - truth.0).norm() / rh,
        trip,
        n_f: n,
        n_b,
        solves: log.gl_solves,
        sync_max: log.ds_max_sync,
        resid: log.ds_max_resid,
        us,
    }
}

/// Independent truth: moon-centred Kepler drift–kick–drift with 2¹⁴
/// substeps, and its difference from 2¹⁶ substeps (r_H).
pub(crate) fn split_truth(p: &Pass, h: f64) -> Option<(Vec3, f64)> {
    let hy = Hybrid::new(
        Config {
            scheme: Scheme::D { tol: 1e-13 },
            r_flag: 5.0 * hill(),
            radius: 0.0,
        },
        pair(),
    );
    let a = hy.kepler_split_once(p.t, p.t + h, p.r, p.v, 1 << 14)?;
    let b = hy.kepler_split_once(p.t, p.t + h, p.r, p.v, 1 << 16)?;
    Some((b.0, (a.0 - b.0).norm() / hill()))
}

/// BS 10⁻¹³ and 10⁻¹⁴ on one pass (the reference and its self-check).
pub(crate) fn truth(p: &Pass, h: f64) -> Option<((Vec3, Vec3, f64), f64)> {
    let hy = Hybrid::new(
        Config {
            scheme: Scheme::D { tol: 1e-13 },
            r_flag: 5.0 * hill(),
            radius: 0.0,
        },
        pair(),
    );
    let a = hy.bs_once(p.t, p.t + h, p.r, p.v, 1e-13)?;
    let b = hy.bs_once(p.t, p.t + h, p.r, p.v, 1e-14)?;
    Some((a, (a.0 - b.0).norm() / hill()))
}

fn quant(mut v: Vec<f64>, q: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * q).round() as usize]
}

/// Exploratory deep-pass pilot (EXP-042): designed passes from 10⁻¹ to
/// 10⁻⁷ r_H, disjoint from the regression and confirmation sets.
pub fn pilot_deep(out: PathBuf) -> ExitCode {
    let started = Instant::now();
    let h = 0.16018;
    let depths = [1e-1, 1e-2, 1e-3, 1e-4, 1e-5, 1e-6, 1e-7];
    let passes = designed_passes(
        &depths,
        &[0.05, 0.15, 0.3],
        &[0.3, 0.5, 0.7],
        &[3.0, 7.3],
        h,
    );
    eprintln!("pilot-ds-deep: {} passes; BS 1e-13/1e-14…", passes.len());
    let truths = par_map(passes.clone(), |p| truth(p, h));
    let splits = par_map(passes.clone(), |p| split_truth(p, h));
    let mut cands: Vec<(String, Scheme)> = vec![("DG-R2".into(), sch_dg_r2())];
    for sigma in [0.8, 0.4, 0.2, 0.1] {
        cands.push((
            format!("DS σ={sigma}"),
            sch_ds(sigma, 1 << 12, Rule::Band { u: 1e-3 }),
        ));
    }
    let mut md = String::new();
    let _ = writeln!(
        md,
        "# EXP-042 deep-pass pilot (exploratory, generated)\n\nDesigned single-step passes (straight-line impact parameter b, speeds 0.05/0.15/0.3, phases 0.3/0.5/0.7 of the step, two times, both directions); truth BS 10⁻¹³ moon-relative, checked against BS 10⁻¹⁴. Scores nothing.\n"
    );
    let bs_self: Vec<f64> = truths.iter().flatten().map(|x| x.1).collect();
    let _ = writeln!(
        md,
        "BS 10⁻¹³ vs 10⁻¹⁴ endpoint difference / r_H: median {:.1e}, max {:.1e}; BS failures {}.\n",
        median(bs_self.clone()),
        bs_self.iter().cloned().fold(0.0, f64::max),
        truths.iter().filter(|x| x.is_none()).count()
    );
    let sp: Vec<f64> = splits.iter().flatten().map(|x| x.1).collect();
    let _ = writeln!(
        md,
        "Kepler split 2¹⁴ vs 2¹⁶ substeps / r_H: median {:.1e}, max {:.1e}; failures {}.\n",
        median(sp.clone()),
        sp.iter().cloned().fold(0.0, f64::max),
        splits.iter().filter(|x| x.is_none()).count()
    );
    for &b in &depths {
        let d: Vec<f64> = passes
            .iter()
            .zip(truths.iter().zip(&splits))
            .filter(|(p, _)| p.b == b)
            .filter_map(|(_, (t, s))| Some((t.as_ref()?.0.0 - s.as_ref()?.0).norm() / hill()))
            .collect();
        let _ = writeln!(
            md,
            "- b = {b:.0e} r_H: BS 10⁻¹³ vs Kepler split / r_H median {:.1e}, max {:.1e} ({} passes)",
            median(d.clone()),
            d.iter().cloned().fold(0.0, f64::max),
            d.len()
        );
    }
    let _ = writeln!(md);
    let _ = writeln!(
        md,
        "| Fallback | b / r_H | Failures | Endpoint err vs Kepler split / r_H (median, max) | Round trip max | N max | N fwd≠bwd | Solves median (max) | µs median (max) | Most sync iterations | Largest sync residual |\n|---|---:|---:|---|---:|---:|---:|---|---|---:|---:|"
    );
    for (name, sch) in &cands {
        let t0 = Instant::now();
        let jobs: Vec<(Pass, (Vec3, Vec3, f64))> = passes
            .iter()
            .zip(&splits)
            .filter_map(|(p, t)| t.map(|t| (*p, (t.0, Vec3::new(0.0, 0.0, 0.0), 1.0))))
            .collect();
        // Sequential, so the wall times are single-thread costs.
        let outs: Vec<(f64, PassOut)> = jobs
            .iter()
            .map(|(p, t)| (p.b, run_pass(*sch, p, h, t)))
            .collect();
        if name == "DS σ=0.1" {
            let w = outs
                .iter()
                .zip(&jobs)
                .filter(|(o, _)| o.1.ok)
                .max_by(|a, b| a.0.1.resid.total_cmp(&b.0.1.resid));
            if let Some(((_, o), (p, _))) = w {
                eprintln!("worst sync: {p:?} -> {o:?}");
            }
        }
        for &b in &depths {
            let o: Vec<&PassOut> = outs.iter().filter(|x| x.0 == b).map(|x| &x.1).collect();
            let ok: Vec<&&PassOut> = o.iter().filter(|x| x.ok).collect();
            let fails = o.len() - ok.len();
            let reasons: Vec<String> = o
                .iter()
                .filter(|x| !x.ok)
                .map(|x| x.reason.clone())
                .collect();
            let err: Vec<f64> = ok.iter().map(|x| x.err_rh).collect();
            let _ = writeln!(
                md,
                "| {name} | {b:.0e} | {fails}{} | {:.1e}, {:.1e} | {:.1e} | {} | {} | {:.0} ({}) | {:.0} ({:.0}) | {} | {:.1e} |",
                if reasons.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", reasons.join("; "))
                },
                quant(err.clone(), 0.5),
                err.iter().cloned().fold(0.0, f64::max),
                ok.iter().map(|x| x.trip).fold(0.0, f64::max),
                ok.iter().map(|x| x.n_f).max().unwrap_or(0),
                ok.iter().filter(|x| x.n_f != x.n_b).count(),
                quant(ok.iter().map(|x| x.solves as f64).collect(), 0.5),
                ok.iter().map(|x| x.solves).max().unwrap_or(0),
                quant(ok.iter().map(|x| x.us).collect(), 0.5),
                ok.iter().map(|x| x.us).fold(0.0, f64::max),
                ok.iter().map(|x| x.sync_max).max().unwrap_or(0),
                ok.iter().map(|x| x.resid).fold(0.0, f64::max),
            );
        }
        eprintln!("  {name}: {:.1} s", t0.elapsed().as_secs_f64());
    }
    let _ = writeln!(md, "\nWall time {:.0} s.", started.elapsed().as_secs_f64());
    write_md(&out, "pilot-deep.md", &md);
    eprintln!("{md}");
    ExitCode::SUCCESS
}

pub(crate) fn write_md(dir: &Path, name: &str, md: &str) {
    std::fs::create_dir_all(dir).expect("mkdir");
    std::fs::write(dir.join(name), md).expect("write");
}

// ================================================================ Stage 1

use crate::encounter_options::{
    FLAG, Perf, Ref, SPP, STUDY, Study, load_refs, names, part_p_with, sch_d, sch_dref, schemes,
};
use crate::encounter_proto::{grid, round_trip_rv, run_proto_r};
use crate::encounter_sym::{hybrid_for, rv_set};
use crate::metadata;
use cosmos_reference::encounter::{self as enc, Fixture};
use cosmos_reference::hybrid::Log;
use serde::Serialize;
use std::collections::BTreeMap;

/// The candidate: Sundman-time GL8, σ = 0.4, nmax = 4,096, band 10⁻³.
pub(crate) fn sch_ds_cand() -> Scheme {
    sch_ds(0.4, 1 << 12, Rule::Band { u: 1e-3 })
}

pub(crate) fn set_study() {
    STUDY
        .set(Study {
            id: "EXP-042",
            names: vec!["WH", "D", "DG-R2", "DS", "D_ref"],
            schemes: vec![Scheme::Wh, sch_d(), sch_dg_r2(), sch_ds_cand(), sch_dref()],
        })
        .ok()
        .expect("study set once");
}

const FAIL_NAMES: [&str; 4] = ["not converged", "synchronization", "cap", "non-finite"];

/// EXP-040's 39 S8 failures (posthoc.md's first table).
pub(crate) fn r39_ids() -> Vec<String> {
    let text = std::fs::read_to_string("research/archive/EXP-040/posthoc/posthoc.md")
        .expect("EXP-040 post-hoc archive (run from the repository root)");
    let mut ids = Vec::new();
    for line in text.lines() {
        if line.starts_with("39 failures") {
            break;
        }
        if let Some(rest) = line.strip_prefix("| S ") {
            let id = rest.split('|').next().unwrap().trim();
            ids.push(format!("S {id}"));
        }
    }
    assert_eq!(ids.len(), 39, "regression list");
    ids
}

/// One flagged step checked against the Kepler split.
#[derive(Serialize, Clone, Debug)]
pub struct StepCheck {
    pub step: u64,
    /// |DS − split(2¹⁶)| / r_H.
    pub err_rh: f64,
    /// |split(2¹⁴) − split(2¹⁶)| / r_H.
    pub split_rh: f64,
    pub pass: bool,
}

/// Run `scheme` over a fixture (radius 0), checking every flagged step
/// against the Kepler split from the same start state.
pub(crate) fn split_checked(fx: &Fixture, scheme: Scheme) -> (Vec<StepCheck>, Log) {
    let rh = hill();
    let (n, dt) = grid(fx.duration, SPP);
    let (hy, mut tr) = hybrid_for(fx, scheme, 0.0, dt);
    let mut log = Log::default();
    let mut out = Vec::new();
    for k in 0..n {
        let (t0, t1) = (k as f64 * dt, (k + 1) as f64 * dt);
        let pre = tr;
        let b = log.flagged_steps;
        hy.step(t0, t1, dt, &mut tr, &mut log);
        if log.failed {
            break;
        }
        if log.flagged_steps > b {
            let a = hy.kepler_split_once(t0, t1, pre.r, pre.v, 1 << 14);
            let c = hy.kepler_split_once(t0, t1, pre.r, pre.v, 1 << 16);
            let (err, own) = match (a, c) {
                (Some(a), Some(c)) => ((tr.r - c.0).norm() / rh, (a.0 - c.0).norm() / rh),
                _ => (f64::NAN, f64::NAN),
            };
            out.push(StepCheck {
                step: k,
                err_rh: err,
                split_rh: own,
                pass: err <= (1e-6f64).max(10.0 * own),
            });
        }
    }
    (out, log)
}

/// (scheme, failed, failure reason, flagged steps, closest approach / r_H,
/// Δa, Δe).
pub type RunSummary = (String, bool, String, u64, Option<f64>, f64, f64);

#[derive(Serialize, Clone, Debug)]
pub struct R39Row {
    pub id: String,
    /// Per scheme (D, DG-R2, DS, D_ref): failed, reason, flagged steps,
    /// closest approach / r_H, Δa, Δe.
    pub runs: Vec<RunSummary>,
    /// DS solver: largest N, solves, sweeps per solve, sync iterations,
    /// most in one solve, largest residual, σ halvings, noise-floor stops,
    /// most solves in one step.
    pub ds_solver: (u64, u64, f64, u64, u64, f64, u64, u64, u64),
    pub checks: Vec<StepCheck>,
    pub checks_pass: bool,
    pub worst_err_rh: f64,
}

fn reason(o: &crate::encounter_proto::ProtoOut) -> String {
    FAIL_NAMES
        .iter()
        .zip(&o.ds[..4])
        .filter(|x| *x.1 > 0)
        .map(|x| format!("{} ×{}", x.0, x.1))
        .collect::<Vec<_>>()
        .join(", ")
}

fn r39(all: &[Fixture]) -> Vec<R39Row> {
    let ids = r39_ids();
    let set: Vec<Fixture> = ids
        .iter()
        .map(|id| {
            all.iter()
                .find(|f| &f.id == id)
                .expect("R39 fixture")
                .clone()
        })
        .collect();
    par_map(set, |fx| {
        let rh = hill();
        let runs: Vec<_> = (1..names().len())
            .map(|k| {
                let o = run_proto_r(fx, schemes()[k], FLAG, SPP, None);
                (names()[k], o)
            })
            .collect();
        let ds = &runs.iter().find(|x| x.0 == "DS").unwrap().1;
        let (checks, log) = split_checked(fx, sch_ds_cand());
        let worst = checks.iter().map(|c| c.err_rh).fold(0.0, f64::max);
        R39Row {
            id: fx.id.clone(),
            runs: runs
                .iter()
                .map(|(n, o)| {
                    (
                        n.to_string(),
                        o.failed,
                        reason(o),
                        o.flagged_steps,
                        o.d_min_est.map(|d| d / rh),
                        o.da,
                        o.de,
                    )
                })
                .collect(),
            ds_solver: (
                ds.gl[5],
                ds.gl[0],
                ds.gl[1] as f64 / ds.gl[0].max(1) as f64,
                ds.ds[4],
                ds.ds[5],
                ds.ds_resid,
                ds.ds[6],
                log.ds_floor,
                ds.ds[7],
            ),
            checks_pass: !ds.failed && checks.iter().all(|c| c.pass),
            worst_err_rh: worst,
            checks,
        }
    })
}

#[derive(Serialize, Default, Clone, Debug)]
pub struct A2 {
    pub population: String,
    pub steps: usize,
    pub failures: usize,
    pub median: f64,
    pub max: f64,
    pub over_1e12: usize,
    pub n_differs: usize,
    /// |Δs_f − Δs_b| / Δs_f: median, max.
    pub ds_rel: (f64, f64),
    /// Largest synchronization residual over both directions, and
    /// noise-floor stops.
    pub resid_max: f64,
    pub floor_stops: u64,
}

/// Fallback-only round trips on every flagged DS step of `set`.
fn a2(set: &[Fixture], label: &str) -> A2 {
    let res = par_map(set.to_vec(), |fx| {
        let (n, dt) = grid(fx.duration, SPP);
        let (hy, mut tr) = hybrid_for(fx, sch_ds_cand(), 0.0, dt);
        let mut log = Log::default();
        let mut out = Vec::new();
        for k in 0..n {
            let (t0, t1) = (k as f64 * dt, (k + 1) as f64 * dt);
            let pre = tr;
            let b = log.flagged_steps;
            hy.step(t0, t1, dt, &mut tr, &mut log);
            if log.flagged_steps > b {
                out.push(hy.fallback_round_trip_steps(t0, t1, pre.r, pre.v));
            }
            if log.failed {
                break;
            }
        }
        out
    });
    let mut a = A2 {
        population: label.into(),
        ..Default::default()
    };
    let (mut errs, mut dsr) = (Vec::new(), Vec::new());
    for r in res.into_iter().flatten() {
        match r {
            Ok((e, nf, nb, log, sf, sb)) => {
                errs.push(e);
                a.n_differs += (nf != nb) as usize;
                if nf == nb {
                    dsr.push((sf - sb).abs() / sf);
                }
                a.resid_max = a.resid_max.max(log.ds_max_resid);
                a.floor_stops += log.ds_floor;
            }
            Err(_) => a.failures += 1,
        }
    }
    a.steps = errs.len() + a.failures;
    a.median = median(errs.clone());
    a.max = errs.iter().cloned().fold(0.0, f64::max);
    a.over_1e12 = errs.iter().filter(|&&e| e > 1e-12).count();
    a.ds_rel = (median(dsr.clone()), dsr.iter().cloned().fold(0.0, f64::max));
    a
}

/// (scheme, fixtures, with mismatch, matched median, matched max, worst
/// matched, mismatched max, RV1 on matched).
pub type A3Row = (String, usize, usize, f64, f64, String, f64, bool);

fn a3(set: &[Fixture]) -> Vec<A3Row> {
    let mut out = Vec::new();
    for k in 1..names().len() - 1 {
        let s = schemes()[k];
        let res = par_map(set.to_vec(), |fx| round_trip_rv(fx, s, FLAG, SPP));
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
        out.push((
            names()[k].to_string(),
            matched.len() + mism.len(),
            mism.len(),
            md,
            mx,
            worst.1,
            mism.iter().cloned().fold(0.0, f64::max),
            md <= 1e-11 && mx <= 1e-9,
        ));
    }
    out
}

/// R39 P1 class: single-thread cost of every flagged step (sequential),
/// per scheme: (scheme, steps, median µs, max µs).
fn r39_cost(all: &[Fixture]) -> Vec<(String, usize, f64, f64)> {
    let ids = r39_ids();
    let mut out = Vec::new();
    for k in 1..names().len() - 1 {
        let mut v = Vec::new();
        for id in &ids {
            let fx = all.iter().find(|f| &f.id == id).unwrap();
            v.extend(run_proto_r(fx, schemes()[k], FLAG, SPP, None).flagged_cost);
        }
        out.push((
            names()[k].to_string(),
            v.len(),
            median(v.clone()) * 1e6,
            v.iter().cloned().fold(0.0, f64::max) * 1e6,
        ));
    }
    out
}

#[derive(Serialize)]
pub struct Stage1 {
    pub schema: String,
    pub metadata: metadata::Metadata,
    pub protocol: String,
    pub r39: Vec<R39Row>,
    pub r39_pass: bool,
    pub a2: Vec<A2>,
    pub a3: Vec<A3Row>,
    pub perf: Option<Perf>,
    pub r39_cost: Vec<(String, usize, f64, f64)>,
    /// (T1 reversibility lost, T2 prohibitive cost, detail).
    pub t1: (bool, String),
    pub t2: (Option<bool>, String),
    pub outcome: String,
    pub wall_s: f64,
}

pub fn stage1(out: PathBuf) -> ExitCode {
    set_study();
    let started = Instant::now();
    let all = enc::fixtures_v3();
    let refs: BTreeMap<String, Ref> = load_refs();
    eprintln!("EXP-042 stage 1a: R39 regression…");
    let r39 = r39(&all);
    let r39_pass = r39.iter().all(|r| r.checks_pass);
    eprintln!(
        "  R39 {} ({:.0} s)",
        if r39_pass { "passes" } else { "fails" },
        started.elapsed().as_secs_f64()
    );
    eprintln!("stage 1b: A2, A3…");
    let rv = rv_set(&all, &refs);
    let r39_fx: Vec<Fixture> = r39_ids()
        .iter()
        .map(|id| all.iter().find(|f| &f.id == id).unwrap().clone())
        .collect();
    let a2s = vec![a2(&rv, "RV1 population"), a2(&r39_fx, "R39")];
    let a3s = a3(&rv);
    let ds_a3 = a3s.iter().find(|x| x.0 == "DS").unwrap();
    let a2_steps: usize = a2s.iter().map(|a| a.steps).sum();
    let a2_diff: usize = a2s.iter().map(|a| a.n_differs).sum();
    let t1 = (
        !ds_a3.7 || a2_diff as f64 > 0.01 * a2_steps.max(1) as f64,
        format!(
            "A3 matched-decision RV1 for DS: median {:.2e}, max {:.2e} ({}); A2 N differs in {a2_diff} of {a2_steps} steps",
            ds_a3.3,
            ds_a3.4,
            if ds_a3.7 { "pass" } else { "fail" }
        ),
    );
    eprintln!("  T1: {} — {}", t1.0, t1.1);
    let (perf, cost, t2) = if std::env::var("COSMOS_SKIP_PERF").is_ok() {
        (
            None,
            Vec::new(),
            (None, "1c not run (COSMOS_SKIP_PERF)".to_string()),
        )
    } else {
        eprintln!("stage 1c: cost (controlled load)…");
        let set: Vec<Fixture> = all
            .iter()
            .filter(|f| f.reference && ["C", "F", "S", "HS"].contains(&f.family.name()))
            .cloned()
            .collect();
        let dmin: BTreeMap<String, Option<f64>> = par_map(set, |fx| {
            (
                fx.id.clone(),
                run_proto_r(fx, sch_dref(), FLAG, SPP, None).d_min_est,
            )
        })
        .into_iter()
        .collect();
        let perf = part_p_with(&all, &dmin, false);
        let cost = r39_cost(&all);
        let p2 = perf
            .p2
            .iter()
            .find(|x| x.0 == "DS" && x.1 == 4096 && x.2 == 16)
            .map(|x| x.3);
        let slow = perf
            .p1
            .iter()
            .filter(|x| x.0 == "DS")
            .map(|x| x.4)
            .chain(cost.iter().filter(|x| x.0 == "DS").map(|x| x.3))
            .fold(0.0, f64::max)
            / 1e3;
        let fired = p2.is_none_or(|p| p > 16.7) || slow > 16.7;
        (
            Some(perf),
            cost,
            (
                Some(fired),
                format!(
                    "DS P2 at 4,096 on 16 threads {} ms; slowest single flagged step {slow:.2} ms",
                    p2.map_or("n/a".into(), |p| format!("{p:.2}"))
                ),
            ),
        )
    };
    let outcome = if t1.0 {
        "Terminated: T1 (reversibility lost)."
    } else if t2.0 == Some(true) {
        "Terminated: T2 (prohibitively expensive)."
    } else if t2.0.is_none() {
        "T1 not triggered; T2 pending (1c not run)."
    } else {
        "Not terminated: proceed to Stage 2."
    };
    let s = Stage1 {
        schema: "cosmos-bench/exp-042-stage1/v1".into(),
        metadata: metadata::collect(),
        protocol: "docs/validation/encounter-sundman-protocol.md".into(),
        r39,
        r39_pass,
        a2: a2s,
        a3: a3s,
        perf,
        r39_cost: cost,
        t1,
        t2,
        outcome: outcome.into(),
        wall_s: started.elapsed().as_secs_f64(),
    };
    std::fs::create_dir_all(&out).expect("mkdir");
    std::fs::write(
        out.join("stage1.json"),
        serde_json::to_string(&s).expect("json") + "\n",
    )
    .expect("write");
    let md = stage1_md(&s);
    std::fs::write(out.join("stage1.md"), &md).expect("write");
    print!("{md}");
    eprintln!("wrote {} ({:.0} s)", out.display(), s.wall_s);
    ExitCode::SUCCESS
}

fn stage1_md(s: &Stage1) -> String {
    let mut md = String::new();
    let _ = writeln!(
        md,
        "# EXP-042 Stage 1 (generated)\n\nProtocol: `{}`. Outcome: **{}**\n",
        s.protocol, s.outcome
    );
    let _ = writeln!(md, "## 1a · Regression (R39)\n");
    let _ = writeln!(
        md,
        "R39 {}: {} of 39 complete without failure under DS with every flagged step within max(10⁻⁶ r_H, 10× the Kepler split's own error).\n",
        if s.r39_pass {
            "**passes**"
        } else {
            "**fails**"
        },
        s.r39.iter().filter(|r| r.checks_pass).count()
    );
    let fails = |name: &str| {
        s.r39
            .iter()
            .filter(|r| r.runs.iter().any(|x| x.0 == name && x.1))
            .count()
    };
    let _ = writeln!(
        md,
        "Failures over the 39: D {}, DG-R2 {}, DS {}, D_ref {}.\n",
        fails("D"),
        fails("DG-R2"),
        fails("DS"),
        fails("D_ref")
    );
    let _ = writeln!(
        md,
        "| Tracer | DS | DS reason | Flagged | DS d_min / r_H | D_ref d_min / r_H | Checked steps | Worst \\|DS − split\\| / r_H | Split's own / r_H (max) | Max N | Solves | Sweeps/solve | Sync iters (max) | Max sync residual | σ halvings | Floor stops | DS Δa − D_ref Δa | DS Δe − D_ref Δe |\n|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|"
    );
    for r in &s.r39 {
        let get = |n: &str| r.runs.iter().find(|x| x.0 == n).unwrap();
        let (ds, dr) = (get("DS"), get("D_ref"));
        let f = |x: Option<f64>| x.map_or("—".into(), |d| format!("{d:.3e}"));
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} | {} | {} | {:.1e} | {:.1e} | {} | {} | {:.1} | {} ({}) | {:.1e} | {} | {} | {:.1e} | {:.1e} |",
            r.id,
            if ds.1 {
                "FAIL"
            } else if r.checks_pass {
                "pass"
            } else {
                "check fails"
            },
            if ds.2.is_empty() { "—" } else { &ds.2 },
            ds.3,
            f(ds.4),
            f(dr.4),
            r.checks.len(),
            r.worst_err_rh,
            r.checks.iter().map(|c| c.split_rh).fold(0.0, f64::max),
            r.ds_solver.0,
            r.ds_solver.1,
            r.ds_solver.2,
            r.ds_solver.3,
            r.ds_solver.4,
            r.ds_solver.5,
            r.ds_solver.6,
            r.ds_solver.7,
            ds.5 - dr.5,
            ds.6 - dr.6,
        );
    }
    let _ = writeln!(
        md,
        "\n## 1b · Symmetry\n\n**A2, fallback-only round trips** (DS):\n"
    );
    let _ = writeln!(
        md,
        "| Population | Steps | Failures | Median | Max | > 10⁻¹² | N fwd ≠ bwd | \\|Δs_f − Δs_b\\|/Δs (median, max) | Max sync residual | Floor stops |\n|---|---:|---:|---:|---:|---:|---:|---|---:|---:|"
    );
    for a in &s.a2 {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {:.2e} | {:.2e} | {} | {} | {:.1e}, {:.1e} | {:.1e} | {} |",
            a.population,
            a.steps,
            a.failures,
            a.median,
            a.max,
            a.over_1e12,
            a.n_differs,
            a.ds_rel.0,
            a.ds_rel.1,
            a.resid_max,
            a.floor_stops
        );
    }
    let _ = writeln!(
        md,
        "\n**A3, matched-decision RV1** (no decision replayed):\n\n| Scheme | Fixtures | With mismatch | Matched median | Matched max | Worst matched | Mismatched max | RV1 on matched |\n|---|---:|---:|---:|---:|---|---:|---|"
    );
    for r in &s.a3 {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {:.2e} | {:.2e} | {} | {:.2e} | {} |",
            r.0,
            r.1,
            r.2,
            r.3,
            r.4,
            r.5,
            r.6,
            if r.7 { "pass" } else { "fail" }
        );
    }
    let _ = writeln!(
        md,
        "\n**T1:** {} — {}\n",
        if s.t1.0 { "triggered" } else { "not triggered" },
        s.t1.1
    );
    let _ = writeln!(md, "## 1c · Cost\n");
    if let Some(p) = &s.perf {
        let _ = writeln!(
            md,
            "**P1, single-thread CPU per flagged step (µs):**\n\n| Scheme | Class | Steps | Median | Max |\n|---|---|---:|---:|---:|"
        );
        for x in &p.p1 {
            let _ = writeln!(
                md,
                "| {} | {} | {} | {:.1} | {:.1} |",
                x.0, x.1, x.2, x.3, x.4
            );
        }
        for x in &s.r39_cost {
            let _ = writeln!(
                md,
                "| {} | R39 (all flagged steps) | {} | {:.1} | {:.1} |",
                x.0, x.1, x.2, x.3
            );
        }
        let _ = writeln!(
            md,
            "\n**P2, one base step of k simultaneous encounters (copies of the busiest S step, {} flagged of {}):**\n\n| Scheme | k | Threads | ms |\n|---|---:|---:|---:|",
            p.p2_busiest.0, p.p2_busiest.1
        );
        for x in &p.p2 {
            let _ = writeln!(md, "| {} | {} | {} | {:.3} |", x.0, x.1, x.2, x.3);
        }
    } else {
        let _ = writeln!(md, "Not run.");
    }
    let _ = writeln!(
        md,
        "\n**T2:** {} — {}\n\nWall time {:.0} s.",
        match s.t2.0 {
            Some(true) => "triggered",
            Some(false) => "not triggered",
            None => "pending",
        },
        s.t2.1,
        s.wall_s
    );
    md
}

// ================================================================ Stage 2

use crate::encounter_options::{Criterion, Row, Rv, eligible};
use crate::encounter_sym::{Seam, seams_for};

pub fn stage2(out: PathBuf) -> ExitCode {
    set_study();
    crate::encounter_options::run_study(out)
}

/// One confirmation fixture: per scheme (WH, D, DG-R2, DS, D_ref) the run
/// summary, plus DS's Kepler-split checks where required.
#[derive(Serialize, Clone, Debug)]
pub struct ConfirmRow {
    pub id: String,
    pub runs: Vec<RunSummary>,
    /// Never flagged under DS and bitwise equal to CPU WH at the end.
    pub never_flagged_bitwise: Option<bool>,
    pub designed_q: Option<f64>,
    pub checked: bool,
    pub checks: Vec<StepCheck>,
    pub checks_pass: bool,
    pub ds_solver: (u64, u64, f64, u64),
}

fn confirm() -> Vec<ConfirmRow> {
    let rh = hill();
    par_map(enc::confirm_fixtures(), |fx| {
        let outs: Vec<_> = (0..names().len())
            .map(|k| (names()[k], run_proto_r(fx, schemes()[k], FLAG, SPP, None)))
            .collect();
        let get = |n: &str| &outs.iter().find(|x| x.0 == n).unwrap().1;
        let (ds, dr, wh) = (get("DS"), get("D_ref"), get("WH"));
        let is_d = fx.id.starts_with("U-D");
        let collisional = dr.d_min_est.is_some_and(|d| d < 1e-3 * rh);
        let checked = is_d || collisional;
        let (checks, _) = if checked && !ds.failed {
            split_checked(fx, sch_ds_cand())
        } else {
            (Vec::new(), Log::default())
        };
        ConfirmRow {
            id: fx.id.clone(),
            runs: outs
                .iter()
                .map(|(n, o)| {
                    (
                        n.to_string(),
                        o.failed,
                        reason(o),
                        o.flagged_steps,
                        o.d_min_est.map(|d| d / rh),
                        o.da,
                        o.de,
                    )
                })
                .collect(),
            never_flagged_bitwise: (ds.flagged_steps == 0)
                .then(|| ds.r_end == wh.r_end && ds.v_end == wh.v_end),
            designed_q: fx.designed_d.filter(|_| is_d).map(|d| d / rh),
            checked,
            checks_pass: !ds.failed && checks.iter().all(|c| c.pass),
            checks,
            ds_solver: (ds.gl[5], ds.gl[0], ds.ds_resid, ds.ds[6]),
        }
    })
}

/// (scheme, solves, sweeps per solve, max sweeps, non-converged, substeps
/// per flagged step, max N, DS failures by reason, sync iterations, max
/// sync residual, σ halvings).
pub type SolverRow = (
    String,
    u64,
    f64,
    u64,
    u64,
    f64,
    u64,
    [u64; 4],
    u64,
    f64,
    u64,
);

#[derive(Serialize)]
pub struct Stage2 {
    pub schema: String,
    pub metadata: metadata::Metadata,
    pub protocol: String,
    pub criteria: Vec<Criterion>,
    pub reversibility: Vec<Rv>,
    /// (scheme, eligible, failing gates).
    pub eligibility: Vec<(String, bool, Vec<String>)>,
    pub seams: Vec<Seam>,
    pub confirm: Vec<ConfirmRow>,
    /// C1 (no DS failures on U-S and U-D), C2 (split checks pass).
    pub c1: (bool, String),
    pub c2: (bool, String),
    /// A4-style solver statistics over the scored fixtures, per scheme:
    /// (scheme, solves, sweeps per solve, max sweeps, non-converged,
    /// substeps per flagged step, max N, failures by reason, sync
    /// iterations, max sync residual, σ halvings).
    pub solver: Vec<SolverRow>,
    /// Stage 3 gate, with Stage 1's results read from its archive.
    pub stage3: (bool, String),
    pub wall_s: f64,
}

pub(crate) fn finish(
    out: PathBuf,
    started: Instant,
    criteria: Vec<Criterion>,
    rvs: Vec<Rv>,
    rows: Vec<Row>,
    all: &[Fixture],
) -> ExitCode {
    let elig: Vec<(String, bool, Vec<String>)> = ["D", "DG-R2", "DS"]
        .iter()
        .map(|n| {
            let (ok, bad) = eligible(&criteria, n);
            (n.to_string(), ok, bad)
        })
        .collect();
    eprintln!("  2b seams on 4,096 S round trips…");
    let seams = seams_for(all, &["D", "DG-R2", "DS"]);
    eprintln!(
        "  2c unseen confirmation ({:.0} s)…",
        started.elapsed().as_secs_f64()
    );
    let confirm = confirm();
    let ds_fail = |prefix: &str| {
        confirm
            .iter()
            .filter(|c| c.id.starts_with(prefix))
            .filter(|c| c.runs.iter().any(|x| x.0 == "DS" && x.1))
            .count()
    };
    let (fu_s, fu_d) = (ds_fail("U-S"), ds_fail("U-D"));
    let c1 = (
        fu_s == 0 && fu_d == 0,
        format!("DS failures: U-S {fu_s} of 4,096, U-D {fu_d} of 108"),
    );
    let checked: Vec<&ConfirmRow> = confirm.iter().filter(|c| c.checked).collect();
    let bad = checked.iter().filter(|c| !c.checks_pass).count();
    let c2 = (
        bad == 0,
        format!(
            "{} of {} checked fixtures (U-D and collisional U-S) pass the Kepler-split check ({} flagged steps)",
            checked.len() - bad,
            checked.len(),
            checked.iter().map(|c| c.checks.len()).sum::<usize>()
        ),
    );
    let solver = (1..names().len() - 1)
        .map(|k| {
            let (mut g, mut d) = ([0u64; 7], [0u64; 8]);
            let (mut flagged, mut resid) = (0u64, 0.0f64);
            for r in &rows {
                let o = &r.runs[k];
                flagged += o.flagged_steps;
                resid = resid.max(o.ds_resid);
                for j in 0..7 {
                    g[j] = if j == 3 || j == 5 {
                        g[j].max(o.gl[j])
                    } else {
                        g[j] + o.gl[j]
                    };
                }
                for j in 0..8 {
                    d[j] = if j == 5 || j == 7 {
                        d[j].max(o.ds[j])
                    } else {
                        d[j] + o.ds[j]
                    };
                }
            }
            (
                names()[k].to_string(),
                g[0],
                g[1] as f64 / g[0].max(1) as f64,
                g[3],
                g[2],
                g[4] as f64 / flagged.max(1) as f64,
                g[5],
                [d[0], d[1], d[2], d[3]],
                d[4],
                resid,
                d[6],
            )
        })
        .collect();
    // Stage 3 gate.
    let s1: Option<serde_json::Value> =
        std::fs::read_to_string("research/archive/EXP-042/stage1/stage1.json")
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
    let ds_ok = elig.iter().any(|x| x.0 == "DS" && x.1);
    let stage3 = match &s1 {
        Some(v) => {
            let r39 = v["r39_pass"].as_bool().unwrap_or(false);
            let t1 = v["t1"][0].as_bool().unwrap_or(true);
            let t2 = v["t2"][0].as_bool();
            let go = ds_ok && r39 && !t1 && t2 == Some(false) && c1.0 && c2.0;
            (
                go,
                format!(
                    "DS eligible {ds_ok}; R39 {r39}; T1 {t1}; T2 {t2:?}; C1 {}; C2 {}",
                    c1.0, c2.0
                ),
            )
        }
        None => (false, "Stage 1 results not found".into()),
    };
    let s = Stage2 {
        schema: "cosmos-bench/exp-042-stage2/v1".into(),
        metadata: metadata::collect(),
        protocol: "docs/validation/encounter-sundman-protocol.md".into(),
        criteria,
        reversibility: rvs,
        eligibility: elig,
        seams,
        confirm,
        c1,
        c2,
        solver,
        stage3,
        wall_s: started.elapsed().as_secs_f64(),
    };
    std::fs::create_dir_all(&out).expect("mkdir");
    std::fs::write(
        out.join("stage2.json"),
        serde_json::to_string(&s).expect("json") + "\n",
    )
    .expect("write");
    let md = stage2_md(&s);
    std::fs::write(out.join("stage2.md"), &md).expect("write");
    print!("{md}");
    eprintln!("wrote {} ({:.0} s)", out.display(), s.wall_s);
    ExitCode::SUCCESS
}

fn stage2_md(s: &Stage2) -> String {
    let mut md = String::new();
    let _ = writeln!(
        md,
        "# EXP-042 Stage 2 (generated)\n\nProtocol: `{}`.\n",
        s.protocol
    );
    let _ = writeln!(md, "## 2a · Eligibility (EXP-037's gates, unchanged)\n");
    for (n, ok, bad) in &s.eligibility {
        let _ = writeln!(
            md,
            "- **{n}**: {}{}",
            if *ok { "eligible" } else { "not eligible" },
            if bad.is_empty() {
                String::new()
            } else {
                format!(" — fails {}", bad.join("; "))
            }
        );
    }
    let _ = writeln!(
        md,
        "\n| Criterion | Family | Scheme | Pass | Detail |\n|---|---|---|---|---|"
    );
    for c in &s.criteria {
        if c.scheme == "WH" || c.scheme == "D_ref" {
            continue;
        }
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} |",
            c.id,
            c.family,
            c.scheme,
            if c.pass { "pass" } else { "**fail**" },
            c.detail
        );
    }
    let _ = writeln!(
        md,
        "\n**RV1:**\n\n| Scheme | Fixtures | Median | Max | Worst | Mismatched steps | Steps | Failures |\n|---|---:|---:|---:|---|---:|---:|---:|"
    );
    for r in &s.reversibility {
        let _ = writeln!(
            md,
            "| {} | {} | {:.2e} | {:.2e} | {} | {} | {} | {} |",
            r.scheme, r.n, r.median, r.max, r.worst, r.mismatched_steps, r.steps, r.failures
        );
    }
    let _ = writeln!(
        md,
        "\n**Solver statistics (scored fixtures):**\n\n| Scheme | Solves | Sweeps/solve | Max sweeps | Non-converged | Substeps/flagged | Max N | DS failures (not conv., sync, cap, non-finite) | Sync iterations | Max sync residual | σ halvings |\n|---|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|"
    );
    for x in &s.solver {
        let _ = writeln!(
            md,
            "| {} | {} | {:.2} | {} | {} | {:.1} | {} | {:?} | {} | {:.1e} | {} |",
            x.0, x.1, x.2, x.3, x.4, x.5, x.6, x.7, x.8, x.9, x.10
        );
    }
    let _ = writeln!(
        md,
        "\n## 2b · Seams (round trips of all 4,096 S tracers)\n\n| Scheme | Tracers | Steps | Crossings | Mismatches | Per crossing | Tracers with mismatch | Max err (mismatched) | Max err (matched) | Failures |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|"
    );
    for x in &s.seams {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} | {:.2e} | {} | {:.2e} | {:.2e} | {} |",
            x.scheme,
            x.tracers,
            x.steps,
            x.crossings,
            x.mismatches,
            x.rate_per_crossing,
            x.tracers_with_mismatch,
            x.max_err_mismatched,
            x.max_err_matched,
            x.failures
        );
    }
    let _ = writeln!(md, "\n## 2c · Unseen confirmation\n");
    let _ = writeln!(
        md,
        "- **C1** {}: {}",
        if s.c1.0 { "passes" } else { "**fails**" },
        s.c1.1
    );
    let _ = writeln!(
        md,
        "- **C2** {}: {}",
        if s.c2.0 { "passes" } else { "**fails**" },
        s.c2.1
    );
    for fam in ["U-S", "U-D"] {
        let rows: Vec<&ConfirmRow> = s.confirm.iter().filter(|c| c.id.starts_with(fam)).collect();
        let f = |n: &str| {
            rows.iter()
                .filter(|c| c.runs.iter().any(|x| x.0 == n && x.1))
                .count()
        };
        let _ = writeln!(
            md,
            "- {fam}: failures D {}, DG-R2 {}, DS {}, D_ref {} (of {})",
            f("D"),
            f("DG-R2"),
            f("DS"),
            f("D_ref"),
            rows.len()
        );
    }
    let nf: Vec<bool> = s
        .confirm
        .iter()
        .filter_map(|c| c.never_flagged_bitwise)
        .collect();
    let _ = writeln!(
        md,
        "- Never-flagged U-S tracers bitwise equal to CPU WH under DS: {} of {}",
        nf.iter().filter(|x| **x).count(),
        nf.len()
    );
    let _ = writeln!(
        md,
        "\n**U-D, and U-S tracers checked against the Kepler split:**\n\n| Fixture | Designed q / r_H | DS d_min / r_H | D_ref d_min / r_H | DS | Reason | Flagged | Checked steps | Worst \\|DS − split\\| / r_H | Split's own (max) | Max N | Solves | Max sync residual | σ halvings |\n|---|---:|---:|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|"
    );
    for c in s.confirm.iter().filter(|c| c.checked) {
        let get = |n: &str| c.runs.iter().find(|x| x.0 == n).unwrap();
        let (ds, dr) = (get("DS"), get("D_ref"));
        let f = |x: Option<f64>| x.map_or("—".into(), |d| format!("{d:.3e}"));
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {:.1e} | {:.1e} | {} | {} | {:.1e} | {} |",
            c.id,
            f(c.designed_q),
            f(ds.4),
            f(dr.4),
            if ds.1 {
                "FAIL"
            } else if c.checks_pass {
                "pass"
            } else {
                "check fails"
            },
            if ds.2.is_empty() { "—" } else { &ds.2 },
            ds.3,
            c.checks.len(),
            c.checks.iter().map(|x| x.err_rh).fold(0.0, f64::max),
            c.checks.iter().map(|x| x.split_rh).fold(0.0, f64::max),
            c.ds_solver.0,
            c.ds_solver.1,
            c.ds_solver.2,
            c.ds_solver.3
        );
    }
    let _ = writeln!(
        md,
        "\n## Stage 3 gate\n\n{} — {}\n\nWall time {:.0} s.",
        if s.stage3.0 {
            "**Run Stage 3**"
        } else {
            "**Stage 3 not run**"
        },
        s.stage3.1,
        s.wall_s
    );
    md
}

// ================================================================ post hoc

/// Post hoc (EXP-042, after Stage 1 terminated): what made DS's A3 round
/// trip infinite and A2 fail on the RV1 population. Forward and backward
/// runs of every RV1 fixture under DS; for each failure, the step, time,
/// direction, moon distance, speed, failure reason and solver log.
pub fn posthoc(out: PathBuf) -> ExitCode {
    set_study();
    let rh = hill();
    let all = enc::fixtures_v3();
    let refs = load_refs();
    let rv = rv_set(&all, &refs);
    let res = par_map(rv, |fx| {
        let (n, dt) = grid(fx.duration, SPP);
        let (hy, start) = hybrid_for(fx, sch_ds_cand(), 0.0, dt);
        let mut tr = start;
        let mut log = Log::default();
        let mut lines = Vec::new();
        let mut a2_fail = Vec::new();
        let mut dir_fail = None;
        for k in 0..n {
            let (t0, t1) = (k as f64 * dt, (k + 1) as f64 * dt);
            let pre = tr;
            let b = log.flagged_steps;
            let before = log.ds_fail;
            hy.step(t0, t1, dt, &mut tr, &mut log);
            if log.flagged_steps > b
                && let Err(l) = hy.fallback_round_trip_steps(t0, t1, pre.r, pre.v)
            {
                let (rho, w) = hy.rel_state(t0, pre.r, pre.v);
                a2_fail.push(format!(
                    "A2 step {k} t={t0:.4}: |ρ|={:.4e} r_H |w|={:.4e}; reasons {:?}, halvings {}, max N {}",
                    rho.norm() / rh,
                    w.norm(),
                    l.ds_fail,
                    l.ds_halved,
                    l.gl_max_n
                ));
            }
            if log.failed {
                let (rho, w) = hy.rel_state(t0, pre.r, pre.v);
                let r: Vec<u64> = (0..4).map(|j| log.ds_fail[j] - before[j]).collect();
                dir_fail = Some(format!(
                    "forward fails at step {k} t={t0:.4}: |ρ|={:.4e} r_H |w|={:.4e} |r|={:.4e}; reasons {r:?}; σ halvings {}; max sweeps {}",
                    rho.norm() / rh,
                    w.norm(),
                    pre.r.norm(),
                    log.ds_halved,
                    log.gl_max_sweeps
                ));
                break;
            }
        }
        if let Some(d) = dir_fail {
            lines.push(d);
        }
        lines.extend(a2_fail);
        (fx.id.clone(), lines)
    });
    let mut md = String::from(
        "# EXP-042 post hoc: DS failures on RV1's population (exploratory, generated)\n\nRun after Stage 1 terminated; scores nothing.\n\n",
    );
    for (id, lines) in res.iter().filter(|x| !x.1.is_empty()) {
        let _ = writeln!(md, "- **{id}**");
        for l in lines {
            let _ = writeln!(md, "  - {l}");
        }
    }
    // A3 for D, DG-R2 and DS without the fixtures where DS failed.
    let failed: Vec<String> = res
        .iter()
        .filter(|x| x.1.iter().any(|l| l.starts_with("forward fails")))
        .map(|x| x.0.clone())
        .collect();
    let rv2: Vec<Fixture> = rv_set(&all, &refs)
        .into_iter()
        .filter(|f| !failed.contains(&f.id))
        .collect();
    let _ = writeln!(
        md,
        "\n## A3 without DS's failing fixtures ({}), post hoc\n\n| Scheme | Fixtures | With mismatch | Matched median | Matched max | Worst matched | RV1 on matched |\n|---|---:|---:|---:|---:|---|---|",
        failed.join(", ")
    );
    for r in a3(&rv2) {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {:.2e} | {:.2e} | {} | {} |",
            r.0,
            r.1,
            r.2,
            r.3,
            r.4,
            r.5,
            if r.7 { "pass" } else { "fail" }
        );
    }
    write_md(&out, "posthoc.md", &md);
    print!("{md}");
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stage 1's checks run on a pilot fixture (exploratory set, not the
    /// regression or confirmation fixtures).
    #[test]
    fn stage1_checks_run_on_a_pilot_fixture() {
        let fx = enc::pilot_fixtures()
            .into_iter()
            .find(|f| f.id.starts_with("P-C d=0.07"))
            .unwrap();
        let (checks, log) = split_checked(&fx, sch_ds_cand());
        assert!(!log.failed);
        assert!(!checks.is_empty());
        assert!(checks.iter().all(|c| c.pass), "{checks:?}");
        let a = a2(std::slice::from_ref(&fx), "pilot");
        assert_eq!(a.failures, 0);
        assert_eq!(a.n_differs, 0);
        assert!(a.max < 1e-12, "{a:?}");
    }
}
