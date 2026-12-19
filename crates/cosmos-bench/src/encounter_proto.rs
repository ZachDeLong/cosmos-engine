//! Encounter-option prototypes D and E (EXP-037): shared runner and the
//! exploratory parameter pilot.
//!
//! ```text
//! cosmos-bench encounter-proto pilot --out-dir DIR
//! ```
//!
//! The pilot uses `cosmos_reference::encounter::pilot_fixtures()`, which is
//! disjoint from every EXP-033/036 fixture, against BS 10⁻¹² in
//! moon-relative coordinates. It only chooses settings; it scores nothing.

use crate::encounter::{inner_period, median, par_map, scenario_of, sci};
use crate::metadata::{self, Metadata};
use cosmos_core::Vec3;
use cosmos_reference::encounter::{self as enc, Family, Fixture, GM_PLANET, Method, RefOpts, hill};
use cosmos_reference::hybrid::{Config, Hybrid, Log, Scheme, Tracer};
use cosmos_reference::lanes::jacobi_planet_centred;
use cosmos_reference::wh::WhTracers;
use serde::Serialize;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

/// One prototype run on one fixture.
#[derive(Serialize, Clone, Debug)]
pub struct ProtoOut {
    pub label: String,
    pub dt: f64,
    pub failed: bool,
    pub minima: Vec<(f64, f64)>,
    pub d_min_est: Option<f64>,
    pub flagged: bool,
    pub flagged_steps: u64,
    pub moon_centric_steps: u64,
    pub invalid_trials: u64,
    pub work: u64,
    pub da: f64,
    pub de: f64,
    pub jacobi_rel: Option<f64>,
    /// Absorption: (t, ψ, v).
    pub hit: Option<(f64, f64, f64)>,
    /// Moon-relative velocity at the end (θ″ windows).
    pub v_rel_end: [f64; 2],
    /// Planet-centred end state (bitwise S7 checks).
    pub r_end: [f64; 2],
    pub v_end: [f64; 2],
    /// Contiguous flagged intervals: (start, end, moon distance at start).
    pub flag_spans: Vec<(f64, f64, f64)>,
    /// Wall time of each flagged base step, seconds (P1).
    #[serde(skip)]
    pub flagged_cost: Vec<f64>,
    /// Gauss–Legendre fallback: solves, sweeps, non-converged solves, most
    /// sweeps in one solve, substeps, largest N, rejected fallback runs.
    pub gl: [u64; 7],
    /// Sundman-time fallback (EXP-042): failures by reason (not converged,
    /// synchronization, cap, non-finite), synchronization iterations, most
    /// in one solve, σ halvings, most collocation solves in one flagged
    /// step; and the largest synchronization residual |t_N − t1|/|h|.
    pub ds: [u64; 8],
    pub ds_resid: f64,
    pub wall_s: f64,
}

impl ProtoOut {
    pub fn first(&self) -> Option<f64> {
        self.minima.first().map(|m| m.1)
    }
}

fn elements(r: Vec3, v: Vec3) -> (f64, f64) {
    let rn = r.norm();
    let v2 = v.norm2();
    let a = 1.0 / (2.0 / rn - v2 / GM_PLANET);
    let e = ((r * (v2 - GM_PLANET / rn)) - v * r.dot(v)) / GM_PLANET;
    (a, e.norm())
}

/// Number of base steps and step for a fixture at `spp` steps per inner
/// orbit over `t_end` (the run_wh convention).
pub fn grid(t_end: f64, spp: u64) -> (u64, f64) {
    let n = (t_end / (inner_period() / spp as f64)).round().max(1.0) as u64;
    (n, t_end / n as f64)
}

/// Run `scheme` on one fixture from t = 0 to `t_end` (default: the
/// fixture's duration) at `spp` steps per inner orbit, with the fixture's
/// moon radius.
#[allow(dead_code)]
pub fn run_proto(fx: &Fixture, scheme: Scheme, spp: u64, t_end: Option<f64>) -> ProtoOut {
    run_proto_r(fx, scheme, 3.0, spp, t_end)
}

/// As [`run_proto`] with the trigger radius `flag` in Hill radii.
pub fn run_proto_r(
    fx: &Fixture,
    scheme: Scheme,
    flag: f64,
    spp: u64,
    t_end: Option<f64>,
) -> ProtoOut {
    let t0 = Instant::now();
    let t_end = t_end.unwrap_or(fx.duration);
    let sc = scenario_of(&[fx]);
    let (n, dt) = grid(t_end, spp);
    let wh = WhTracers::new(&sc.state, &sc.force, dt).expect("wh");
    let tb = wh.perturber.unwrap();
    let hy = Hybrid::new(
        Config {
            scheme,
            r_flag: flag * hill(),
            radius: fx.radius,
        },
        tb,
    );
    let mut tr = Tracer {
        r: wh.r[0],
        v: wh.v[0],
        alive: true,
    };
    let (a0, e0) = elements(tr.r, tr.v);
    let c0 = fx
        .circular
        .then(|| jacobi_planet_centred(&tb, 0.0, tr.r, tr.v));
    let mut log = Log::default();
    let mut t_last = 0.0;
    let mut spans: Vec<(f64, f64, f64)> = Vec::new();
    let mut costs = Vec::new();
    let mut open = false;
    for k in 0..n {
        let (ta, tb_) = (k as f64 * dt, (k + 1) as f64 * dt);
        let before = log.flagged_steps;
        let (rm, _) = hy.moon_state(ta);
        let d0 = (tr.r - rm).norm();
        let c0 = Instant::now();
        hy.step(ta, tb_, dt, &mut tr, &mut log);
        let flagged = log.flagged_steps > before;
        if flagged {
            costs.push(c0.elapsed().as_secs_f64());
            if open {
                spans.last_mut().unwrap().1 = tb_;
            } else {
                spans.push((ta, tb_, d0));
            }
        }
        open = flagged;
        t_last = tb_;
        if !tr.alive || log.failed {
            break;
        }
    }
    let failed = log.failed || !(tr.r.is_finite() && tr.v.is_finite());
    let (a1, e1) = elements(tr.r, tr.v);
    let t_fin = log.hit.map(|h| h.t).unwrap_or(t_last);
    let (_, vm) = hy.moon_state(t_fin);
    let w = tr.v - vm;
    ProtoOut {
        label: format!("{} flag {flag} r_H {spp}", scheme.label()),
        dt,
        failed,
        d_min_est: log.minima.iter().map(|m| m.1).reduce(f64::min),
        flagged: log.flagged_steps > 0,
        flagged_steps: log.flagged_steps,
        moon_centric_steps: log.moon_centric_steps,
        invalid_trials: log.invalid_trials,
        work: log.fallback_work,
        minima: log.minima,
        da: a1 - a0,
        de: e1 - e0,
        jacobi_rel: c0.map(|c| ((jacobi_planet_centred(&tb, t_fin, tr.r, tr.v) - c) / c).abs()),
        hit: log.hit.map(|h| (h.t, h.psi, h.v)),
        v_rel_end: [w.x, w.y],
        r_end: [tr.r.x, tr.r.y],
        v_end: [tr.v.x, tr.v.y],
        flag_spans: spans,
        flagged_cost: costs,
        gl: [
            log.gl_solves,
            log.gl_sweeps,
            log.gl_nonconv,
            log.gl_max_sweeps as u64,
            log.gl_substeps,
            log.gl_max_n as u64,
            log.gl_rejected,
        ],
        ds: [
            log.ds_fail[0],
            log.ds_fail[1],
            log.ds_fail[2],
            log.ds_fail[3],
            log.ds_sync_iters,
            log.ds_max_sync as u64,
            log.ds_halved,
            log.ds_max_step_solves,
        ],
        ds_resid: log.ds_max_resid,
        wall_s: t0.elapsed().as_secs_f64(),
    }
}

/// Forward over the fixture's duration and back again with −dt, without a
/// surface: relative position and velocity error of the round trip, and
/// how many base steps took a different trigger decision backwards
/// (mismatches, steps).
pub fn round_trip_rv(
    fx: &Fixture,
    scheme: Scheme,
    flag: f64,
    spp: u64,
) -> Option<(f64, f64, u64, u64)> {
    let sc = scenario_of(&[fx]);
    let (n, dt) = grid(fx.duration, spp);
    let wh = WhTracers::new(&sc.state, &sc.force, dt).ok()?;
    let hy = Hybrid::new(
        Config {
            scheme,
            r_flag: flag * hill(),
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
    let mut fwd = Vec::with_capacity(n as usize);
    for k in 0..n {
        let b = log.flagged_steps;
        hy.step(k as f64 * dt, (k + 1) as f64 * dt, dt, &mut tr, &mut log);
        fwd.push(log.flagged_steps > b);
    }
    let mut mism = 0u64;
    for k in (0..n).rev() {
        let b = log.flagged_steps;
        hy.step((k + 1) as f64 * dt, k as f64 * dt, -dt, &mut tr, &mut log);
        mism += ((log.flagged_steps > b) != fwd[k as usize]) as u64;
    }
    if log.failed {
        return None;
    }
    Some((
        (tr.r - start.r).norm() / start.r.norm(),
        (tr.v - start.v).norm() / start.v.norm(),
        mism,
        n,
    ))
}

/// [`round_trip_rv`] without the decision count.
#[allow(dead_code)]
pub fn round_trip(fx: &Fixture, scheme: Scheme, flag: f64, spp: u64) -> Option<(f64, f64)> {
    round_trip_rv(fx, scheme, flag, spp).map(|x| (x.0, x.1))
}

// ------------------------------------------------------------------ pilot

#[derive(Serialize)]
struct PilotRow {
    config: String,
    s1: (usize, usize),
    s2: (usize, usize),
    s3_median: f64,
    s3_max: f64,
    absorption: (usize, usize),
    timing: (usize, usize),
    failures: usize,
    work_per_flagged_step: f64,
    flagged_steps: u64,
    /// Round-trip relative position error, median and max, over
    /// non-sensitive point-mass pilot fixtures.
    round_trip: (f64, f64),
    /// Steps decided differently backwards (RV2), and steps.
    rv2: (u64, u64),
    /// Gauss–Legendre sweeps per solve, non-converged solves, largest N.
    gl: (f64, u64, u64),
    /// Against D with BS 1e-13 on the same bulk (encounter-isolated):
    /// S1, S2 and S11 passes over their populations.
    layer_b: [(usize, usize); 3],
    /// Collocation solves per flagged step; Sundman-time fallback
    /// diagnostics summed (failure reasons, sync iterations, σ halvings) or
    /// maximal (most sync iterations, most solves in one step), and the
    /// largest synchronization residual.
    solves_per_flagged: f64,
    ds: [u64; 8],
    ds_resid: f64,
    wall_s: f64,
}

#[derive(Serialize)]
struct Pilot {
    schema: String,
    metadata: Metadata,
    design: String,
    rows: Vec<PilotRow>,
}

fn within(a: f64, b: f64, rel: f64, abs: f64) -> bool {
    (a - b).abs() <= rel * b.abs() + abs
}

pub fn pilot(out: PathBuf) -> ExitCode {
    let rh = hill();
    let mut schemes: Vec<(Scheme, f64)> = vec![(Scheme::Wh, 3.0)];
    for flag in [3.0, 5.0, 8.0, 12.0] {
        for tol in [1e-9, 1e-11] {
            schemes.push((Scheme::D { tol }, flag));
        }
        for sub in [8u32, 16, 32, 64] {
            for rs in [0.5, 1.0] {
                schemes.push((
                    Scheme::E {
                        sub,
                        r_switch: rs * rh,
                    },
                    flag,
                ));
            }
        }
    }
    pilot_with(out, schemes, "pilot")
}

/// Exploratory pilot for option C (EXP-039), same fixtures and scoring.
pub fn pilot_c(out: PathBuf) -> ExitCode {
    let rh = hill();
    let mut schemes: Vec<(Scheme, f64)> = vec![(Scheme::Wh, 5.0), (Scheme::D { tol: 1e-11 }, 5.0)];
    for r_out in [3.0, 4.0, 5.0] {
        for frac in [0.1, 0.3] {
            for tol in [1e-11, 1e-13, 1e-14] {
                schemes.push((
                    Scheme::C {
                        r_in: frac * r_out * rh,
                        r_out: r_out * rh,
                        tol,
                    },
                    5.0,
                ));
            }
        }
    }
    pilot_with(out, schemes, "pilot-c")
}

/// Exploratory pilot for symmetric D (EXP-040), same fixtures and scoring.
pub fn pilot_dg(out: PathBuf) -> ExitCode {
    use cosmos_reference::hybrid::{Rule, Sub};
    let mut schemes: Vec<(Scheme, f64)> = vec![(Scheme::D { tol: 1e-11 }, 5.0)];
    for stages in [4usize, 6] {
        for n in [16u32, 64, 256, 1024] {
            schemes.push((
                Scheme::Dg {
                    stages,
                    sub: Sub::Fixed(n),
                    rule: Rule::Trial,
                },
                5.0,
            ));
        }
        for eta in [0.5, 0.25, 0.1] {
            schemes.push((
                Scheme::Dg {
                    stages,
                    sub: Sub::Sym { eta, nmax: 1 << 14 },
                    rule: Rule::Trial,
                },
                5.0,
            ));
        }
    }
    for rule in [Rule::Consistent { prescreen: 0.01 }, Rule::Band { u: 1e-3 }] {
        schemes.push((
            Scheme::Dg {
                stages: 4,
                sub: Sub::Sym {
                    eta: 0.25,
                    nmax: 1 << 14,
                },
                rule,
            },
            5.0,
        ));
    }
    pilot_with(out, schemes, "pilot-dg")
}

/// Exploratory pilot for EXP-042 on EXP-037's disjoint pilot fixtures:
/// D, DG-R2 and the Sundman-time fallback at several σ.
pub fn pilot_ds(out: PathBuf) -> ExitCode {
    use cosmos_reference::hybrid::{Rule, Sub};
    let band = Rule::Band { u: 1e-3 };
    let mut schemes: Vec<(Scheme, f64)> = vec![
        (Scheme::D { tol: 1e-11 }, 5.0),
        (
            Scheme::Dg {
                stages: 4,
                sub: Sub::Sym {
                    eta: 0.25,
                    nmax: 1 << 14,
                },
                rule: band,
            },
            5.0,
        ),
    ];
    for sigma in [0.4, 0.2, 0.1, 0.05] {
        schemes.push((
            Scheme::Ds {
                stages: 4,
                sigma,
                nmax: 1 << 12,
                rule: band,
            },
            5.0,
        ));
    }
    schemes.push((
        Scheme::Ds {
            stages: 4,
            sigma: 0.1,
            nmax: 1 << 12,
            rule: Rule::Trial,
        },
        5.0,
    ));
    pilot_with(out, schemes, "pilot-ds")
}

fn pilot_with(out: PathBuf, schemes: Vec<(Scheme, f64)>, name: &str) -> ExitCode {
    let started = Instant::now();
    let rh = hill();
    let fixtures: Vec<Fixture> = enc::pilot_fixtures()
        .into_iter()
        .filter(|f| f.reference)
        .collect();
    eprintln!("pilot: {} fixtures; reference BS 1e-12…", fixtures.len());
    let opts = RefOpts {
        relative: true,
        ..Default::default()
    };
    let refs = par_map(fixtures.clone(), |fx| {
        let o = enc::run_reference_with(fx, Method::Bs { tol: 1e-12 }, 3.0 * rh, opts);
        let sh = enc::run_reference_with(
            fx,
            Method::Bs { tol: 1e-12 },
            3.0 * rh,
            RefOpts {
                relative: true,
                perturb: 1e-10,
                ..Default::default()
            },
        );
        let r0 = (fx.y0[4] - fx.y0[0]).hypot(fx.y0[5] - fx.y0[1]);
        let sens = match (o.absorbed, sh.absorbed) {
            (None, None) => {
                (sh.y_end[4] - o.y_end[4]).hypot(sh.y_end[5] - o.y_end[5]) / (1e-10 * r0) > 1e3
            }
            (Some(a), Some(b)) => (a.t - b.t).abs() * a.v > 1e3 * 1e-10 * r0,
            _ => true,
        };
        (o, sens)
    });
    let dref = par_map(fixtures.clone(), |fx| {
        run_proto_r(fx, Scheme::D { tol: 1e-13 }, 5.0, 16, None)
    });
    let mut rows = Vec::new();
    for (scheme, flag) in schemes {
        let t0 = Instant::now();
        let outs = par_map(fixtures.clone(), |fx| {
            run_proto_r(fx, scheme, flag, 16, None)
        });
        let trips = par_map(
            fixtures
                .iter()
                .zip(&refs)
                .filter(|(f, (_, sens))| f.radius == 0.0 && !*sens)
                .map(|(f, _)| f.clone())
                .collect(),
            |fx| round_trip_rv(fx, scheme, flag, 16),
        );
        let trip: Vec<f64> = trips
            .iter()
            .map(|t| t.map(|x| x.0).unwrap_or(f64::INFINITY))
            .collect();
        let rv2 = trips
            .iter()
            .flatten()
            .fold((0, 0), |a, x| (a.0 + x.2, a.1 + x.3));
        let gl = outs.iter().fold([0u64; 7], |mut a, o| {
            for k in 0..7 {
                a[k] = if k == 3 || k == 5 {
                    a[k].max(o.gl[k])
                } else {
                    a[k] + o.gl[k]
                };
            }
            a
        });
        let ds = outs.iter().fold([0u64; 8], |mut a, o| {
            for k in 0..8 {
                a[k] = if k == 5 || k == 7 {
                    a[k].max(o.ds[k])
                } else {
                    a[k] + o.ds[k]
                };
            }
            a
        });
        let ds_resid = outs.iter().map(|o| o.ds_resid).fold(0.0, f64::max);
        let (mut s1, mut s1n, mut s2, mut s2n, mut ab, mut abn, mut tm, mut tmn, mut fails) =
            (0, 0, 0, 0, 0, 0, 0, 0, 0);
        let mut jac = Vec::new();
        let mut lb = [(0usize, 0usize); 3];
        for ((fx, (_, sens)), (o, d)) in fixtures.iter().zip(&refs).zip(outs.iter().zip(&dref)) {
            let gcf = matches!(fx.family, Family::G | Family::C | Family::F);
            let (est, tru) = if *sens {
                (o.first(), d.first())
            } else {
                (o.d_min_est, d.d_min_est)
            };
            if let Some(t) = tru.filter(|&t| gcf && t >= 0.05 * rh) {
                lb[0].1 += 1;
                lb[0].0 += est.is_some_and(|x| (x - t).abs() / t <= 1e-3 && !o.failed) as usize;
            }
            if matches!(fx.family, Family::G | Family::C) && !*sens && d.hit.is_none() {
                lb[1].1 += 1;
                lb[1].0 += (!o.failed
                    && o.hit.is_none()
                    && within(o.da, d.da, 1e-2, 1e-8)
                    && within(o.de, d.de, 1e-2, 1e-7)) as usize;
            }
            if let Some(h) = d.hit.filter(|_| !*sens) {
                lb[2].1 += 1;
                lb[2].0 += o.hit.is_some_and(|x| {
                    let dpsi = (x.1 - h.1).rem_euclid(std::f64::consts::TAU);
                    (x.0 - h.0).abs() <= 1e-3 * fx.radius / h.2
                        && dpsi.min(std::f64::consts::TAU - dpsi) <= 1e-3
                }) as usize;
            }
        }
        let (mut work, mut fl) = (0u64, 0u64);
        for ((fx, (r, sens)), o) in fixtures.iter().zip(&refs).zip(&outs) {
            if r.failure.is_some() {
                continue;
            }
            fails += o.failed as usize;
            work += o.work;
            fl += o.flagged_steps;
            let gcf = matches!(fx.family, Family::G | Family::C | Family::F);
            let rd = if *sens {
                r.events.first().map(|e| e.d)
            } else {
                r.events.iter().map(|e| e.d).reduce(f64::min)
            };
            if let Some(d) = rd.filter(|&d| gcf && d >= 0.05 * rh) {
                s1n += 1;
                let est = if *sens { o.first() } else { o.d_min_est };
                s1 += est.is_some_and(|x| (x - d).abs() / d <= 1e-3 && !o.failed) as usize;
            }
            if fx.radius > 0.0 && !*sens {
                abn += 1;
                ab += (r.absorbed.is_some() == o.hit.is_some()) as usize;
                if let (Some(a), Some(b)) = (r.absorbed, o.hit) {
                    tmn += 1;
                    let dpsi = {
                        let d = (b.1 - a.psi).rem_euclid(std::f64::consts::TAU);
                        d.min(std::f64::consts::TAU - d)
                    };
                    tm += ((b.0 - a.t).abs() <= 1e-3 * fx.radius / a.v && dpsi <= 1e-3) as usize;
                }
            }
            if !*sens && r.absorbed.is_none() && o.hit.is_none() {
                if matches!(fx.family, Family::G | Family::C) {
                    s2n += 1;
                    s2 += (!o.failed
                        && within(o.da, r.da, 1e-2, 1e-8)
                        && within(o.de, r.de, 1e-2, 1e-7)) as usize;
                }
                if let Some(j) = o.jacobi_rel
                    && !o.failed
                {
                    jac.push(j);
                }
            }
        }
        let row = PilotRow {
            config: format!("{} flag {flag}", scheme.label()),
            s1: (s1, s1n),
            s2: (s2, s2n),
            s3_median: if jac.is_empty() {
                f64::NAN
            } else {
                median(jac.clone())
            },
            s3_max: jac.iter().cloned().fold(0.0, f64::max),
            absorption: (ab, abn),
            timing: (tm, tmn),
            failures: fails,
            work_per_flagged_step: work as f64 / fl.max(1) as f64,
            flagged_steps: fl,
            round_trip: (
                median(trip.clone()),
                trip.iter().cloned().fold(0.0, f64::max),
            ),
            rv2,
            gl: (gl[1] as f64 / gl[0].max(1) as f64, gl[2], gl[5]),
            layer_b: lb,
            solves_per_flagged: gl[0] as f64 / fl.max(1) as f64,
            ds,
            ds_resid,
            wall_s: t0.elapsed().as_secs_f64(),
        };
        if matches!(scheme, Scheme::Ds { .. }) {
            eprintln!(
                "    layer B {:?} solves/flagged {:.0} fail {:?} sync iters {} (max {}) halved {} max solves/step {} resid {:.1e}",
                row.layer_b,
                row.solves_per_flagged,
                &row.ds[..4],
                row.ds[4],
                row.ds[5],
                row.ds[6],
                row.ds[7],
                row.ds_resid
            );
        }
        eprintln!(
            "  {:24} S1 {}/{} S2 {}/{} J {:.1e}/{:.1e} abs {}/{} timing {}/{} fail {} work {:.0} trip {:.1e}/{:.1e} rv2 {}/{} gl {:.1} {} {} ({:.1} s)",
            row.config,
            row.s1.0,
            row.s1.1,
            row.s2.0,
            row.s2.1,
            row.s3_median,
            row.s3_max,
            row.absorption.0,
            row.absorption.1,
            row.timing.0,
            row.timing.1,
            row.failures,
            row.work_per_flagged_step,
            row.round_trip.0,
            row.round_trip.1,
            row.rv2.0,
            row.rv2.1,
            row.gl.0,
            row.gl.1,
            row.gl.2,
            row.wall_s
        );
        rows.push(row);
    }
    let p = Pilot {
        schema: "cosmos-bench/exp-037-pilot/v1".into(),
        metadata: metadata::collect(),
        design: "exploratory: parameter choice on pilot_fixtures(), disjoint from EXP-033/036 fixtures; scores nothing".into(),
        rows,
    };
    std::fs::create_dir_all(&out).expect("mkdir");
    std::fs::write(
        out.join(format!("{name}.json")),
        serde_json::to_string(&p).expect("json") + "\n",
    )
    .expect("write");
    let mut md = String::new();
    let _ = writeln!(
        md,
        "# EXP-037 pilot (exploratory, generated)\n\nPilot fixtures disjoint from EXP-033/036; reference BS 10⁻¹² (moon-relative); 16 steps per inner orbit. Populations as EXP-033 Part S: S1 on G, C and F events ≥ 0.05 r_H (first event for sensitive fixtures); S2 on non-sensitive G and C (Δa, Δe); S3 on non-sensitive survivors of every circular family; absorption (S10, S11 bounds) on non-sensitive H and HS. Round trip: non-sensitive point-mass fixtures. Flag radius in r_H.\n\n| Config | S1 | S2 | S3 median | S3 max | Absorbed class | Timing | Failures | Work per flagged step | Flagged steps | Round trip median (max) | RV2 | GL sweeps/solve, non-conv, max N | Layer B vs D(BS 1e-13): S1, S2, S11 | Wall s |\n|---|---|---|---:|---:|---|---|---:|---:|---:|---|---|---|---|---:|"
    );
    for r in &p.rows {
        let _ = writeln!(
            md,
            "| {} | {}/{} | {}/{} | {} | {} | {}/{} | {}/{} | {} | {:.0} | {} | {} ({}) | {}/{} | {:.1}, {}, {} | {}/{}, {}/{}, {}/{} | {:.1} |",
            r.config,
            r.s1.0,
            r.s1.1,
            r.s2.0,
            r.s2.1,
            sci(r.s3_median),
            sci(r.s3_max),
            r.absorption.0,
            r.absorption.1,
            r.timing.0,
            r.timing.1,
            r.failures,
            r.work_per_flagged_step,
            r.flagged_steps,
            sci(r.round_trip.0),
            sci(r.round_trip.1),
            r.rv2.0,
            r.rv2.1,
            r.gl.0,
            r.gl.1,
            r.gl.2,
            r.layer_b[0].0,
            r.layer_b[0].1,
            r.layer_b[1].0,
            r.layer_b[1].1,
            r.layer_b[2].0,
            r.layer_b[2].1,
            r.wall_s
        );
    }
    std::fs::write(out.join(format!("{name}.md")), &md).expect("write");
    print!("{md}");
    eprintln!(
        "wrote {} ({:.0} s)",
        out.display(),
        started.elapsed().as_secs_f64()
    );
    ExitCode::SUCCESS
}

pub fn run(args: &[String]) -> ExitCode {
    let mut out: Option<PathBuf> = None;
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out-dir" => out = it.next().map(PathBuf::from),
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
    match args.first().map(|s| s.as_str()) {
        Some("pilot") => pilot(out),
        Some("abs-stage0") => crate::encounter_abs::stage0(out),
        Some("abs-stage1") => crate::encounter_abs::stage1(out),
        Some("abs-time") => crate::encounter_abs::time(out),
        Some("abs-stage2") => crate::encounter_abs::stage2(out),
        Some("pilot-c") => pilot_c(out),
        Some("pilot-dg") => pilot_dg(out),
        Some("pilot-ds") => pilot_ds(out),
        Some("pilot-ds-deep") => crate::encounter_sundman::pilot_deep(out),
        Some("ds-stage1") => crate::encounter_sundman::stage1(out),
        Some("ds-stage2") => crate::encounter_sundman::stage2(out),
        Some("ds-posthoc") => crate::encounter_sundman::posthoc(out),
        Some("run") => crate::encounter_options::run(out),
        Some("run-c") => crate::encounter_options::run_c(out),
        Some("run-sym") => crate::encounter_sym::run_sym(out),
        Some("perf-sym") => crate::encounter_sym::perf_sym(out),
        Some("posthoc-sym") => crate::encounter_sym::posthoc_sym(out),
        Some("posthoc") => crate::encounter_options::posthoc(out),
        Some("s3888") => crate::encounter_options::diag_s3888(out),
        other => {
            eprintln!(
                "usage: encounter-proto pilot|pilot-c|pilot-dg|run|run-c|run-sym|perf-sym|posthoc|s3888 --out-dir DIR (got {other:?})"
            );
            ExitCode::FAILURE
        }
    }
}
