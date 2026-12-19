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
