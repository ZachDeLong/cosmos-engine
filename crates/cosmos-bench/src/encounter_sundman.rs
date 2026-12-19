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
