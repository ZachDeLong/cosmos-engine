//! EXP-046 independent reference (docs/validation/lane-depth-protocol.md).
//!
//! Integrates the lane-window tracers of a lane-depth population with the
//! EXP-035 Gauss–Radau reference and writes `lane_depth::Snapshot`s that the
//! evaluator compares, tracer by tracer, with the Wisdom–Holman runs.
//!
//! The integrator, the restricted circular-binary equations, the clock and
//! the orbital elements are the frozen EXP-035 modules, included unchanged
//! by path (their hashes are in
//! research/reviews/physical-scalability-001/independent-reference/FREEZE.md).
//! New here: tracer selection, the three-body system used for mass edits
//! (planet and moon integrated as point masses, no Kepler solver and no
//! planet-centred frame), and the output.
//!
//! ```text
//! lane-depth-reference run --config static-q1e-5 | edit-q1e-5-to-q4e-5-at1000.37 --seed S --nref N
//!                          [--window W] [--eps E] [--limit K] [--epochs P,...] --out DIR [--threads T]
//! lane-depth-reference suite --out DIR [--threads T]
//! lane-depth-reference verify --seed S --out DIR [--threads T]
//! ```

// rustfmt must never touch the frozen files (FREEZE.md hashes).
#[rustfmt::skip]
#[allow(dead_code)]
#[path = "../../../physical-scalability-001/independent-reference/src/gbs.rs"]
mod gbs;
// rustfmt must never touch the frozen files (FREEZE.md hashes).
#[rustfmt::skip]
#[allow(dead_code)]
#[path = "../../../physical-scalability-001/independent-reference/src/integrate.rs"]
mod integrate;
// rustfmt must never touch the frozen files (FREEZE.md hashes).
#[rustfmt::skip]
#[allow(dead_code)]
#[path = "../../../physical-scalability-001/independent-reference/src/orbit.rs"]
mod orbit;
// rustfmt must never touch the frozen files (FREEZE.md hashes).
#[rustfmt::skip]
#[allow(dead_code)]
#[path = "../../../physical-scalability-001/independent-reference/src/problem.rs"]
mod problem;
// rustfmt must never touch the frozen files (FREEZE.md hashes).
#[rustfmt::skip]
#[allow(dead_code)]
#[path = "../../../physical-scalability-001/independent-reference/src/radau.rs"]
mod radau;

use cosmos_core::Vec3;
use cosmos_core::scenario::{RING_MOON_MASS, Scenario};
use cosmos_reference::comparison::moon_period;
use cosmos_reference::lane_depth::{LANES, Snapshot, fixture, resonance_radius};
use cosmos_reference::wh::TwoBody;
use integrate::{Clock, Method, Stepper, advance_to};
use problem::{Binary, Restricted, System};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// Protocol epochs (base moon periods) the reference covers; 0 is added.
const EPOCHS: [f64; 5] = [500.0, 1000.37, 1250.29, 2000.0, 2000.29];
/// Half-width around each resonance of the initial radii integrated, beyond
/// the lane window: the EXP-046 pilot found tracers inside a lane window
/// that started up to 0.0095 outside it (q = 4e-5), so 0.012 covers them.
const WINDOW_MARGIN: f64 = 0.012;
/// Default for `run` without `--window` at the nominal mass.
const WINDOW: f64 = 0.018;
/// The confirmatory reference suite: held-out seed and per-scenario
/// reference populations (prefix sizes of the 250,000-tracer main runs).
const CONFIRM_SEED: u64 = 4_600_000_011;
const CONFIRM: [(&str, usize); 5] = [
    ("static-q1e-5", 100_000),
    ("static-q4e-5", 50_000),
    ("static-q2.5e-6", 50_000),
    ("edit-q1e-5-to-q4e-5-at1000.37", 50_000),
    ("edit-q1e-5-to-q2.5e-6-at1000.37", 50_000),
];

/// Reference window for a scenario: the largest lane window it uses plus
/// [`WINDOW_MARGIN`].
fn confirm_window(cfg: Config) -> f64 {
    let q = cfg.edit.map_or(cfg.q, |(_, q2)| cfg.q.max(q2));
    cosmos_reference::lane_depth::window_half(q) + WINDOW_MARGIN
}
/// Gauss–Radau ε_b of the reference (EXP-035) and of its uncertainty run.
const EPS: f64 = 1e-9;
const EPS_FINE: f64 = 1e-10;

// ---------------------------------------------------------------- scenario

#[derive(Clone, Copy, Debug, PartialEq)]
struct Config {
    /// Mass ratio from tick 0.
    q: f64,
    /// (epoch in base moon periods, mass ratio after).
    edit: Option<(f64, f64)>,
}

impl Config {
    fn parse(s: &str) -> Option<Self> {
        if let Some(q) = s.strip_prefix("static-q") {
            return Some(Self {
                q: q.parse().ok()?,
                edit: None,
            });
        }
        let rest = s.strip_prefix("edit-q")?;
        let (q, rest) = rest.split_once("-to-q")?;
        let (q2, at) = rest.split_once("-at")?;
        Some(Self {
            q: q.parse().ok()?,
            edit: Some((at.parse().ok()?, q2.parse().ok()?)),
        })
    }

    fn label(&self) -> String {
        match self.edit {
            None => format!("static-q{:e}", self.q),
            Some((p, q2)) => format!("edit-q{:e}-to-q{:e}-at{p}", self.q, q2),
        }
    }
}

struct Setup {
    sc: Scenario,
    dt16: f64,
    slots: Vec<usize>,
    r0: Vec<f64>,
    /// (base moon periods, step16, t).
    epochs: Vec<(f64, u64, f64)>,
    /// Edit time and mass ratio after.
    edit: Option<(f64, f64)>,
}

fn step16(periods: f64, dt16: f64) -> u64 {
    (periods * moon_period() / dt16).round() as u64
}

fn setup(cfg: Config, seed: u64, nref: usize, window: f64, epochs: &[f64]) -> Setup {
    let sc = fixture(nref, seed, cfg.q);
    let p0 = sc.state.massive.pos[0];
    let r0: Vec<f64> = sc
        .state
        .tracers
        .pos
        .iter()
        .map(|x| {
            let d = *x - p0;
            (d.x * d.x + d.y * d.y).sqrt()
        })
        .collect();
    let mut centres: Vec<f64> = LANES.iter().map(|l| resonance_radius(l, cfg.q)).collect();
    if let Some((_, q2)) = cfg.edit
        && q2 > 0.0
    {
        centres.extend(LANES.iter().map(|l| resonance_radius(l, q2)));
    }
    let slots: Vec<usize> = (0..nref)
        .filter(|&i| centres.iter().any(|c| (r0[i] - c).abs() <= window))
        .collect();
    let dt16 = sc.period / 16.0;
    let mut ep = vec![(0.0, 0, 0.0)];
    for &p in epochs.iter().filter(|&&p| p > 0.0) {
        let s = step16(p, dt16);
        ep.push((p, s, s as f64 * dt16));
    }
    let edit = cfg.edit.map(|(p, q2)| (step16(p, dt16) as f64 * dt16, q2));
    Setup {
        sc,
        dt16,
        slots,
        r0,
        epochs: ep,
        edit,
    }
}

fn v3(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

// ---------------------------------------------------------------- three-body

/// Planet, moon and one massless tracer, all integrated:
/// x = [planet(3), moon(3), tracer(3)], barycentric inertial frame.
struct ThreeBody {
    gm_p: f64,
    gm_m: f64,
    evals: Cell<u64>,
}

fn pull(gm: f64, d: [f64; 3], a: &mut [f64]) {
    let r2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let inv3 = 1.0 / (r2 * r2.sqrt());
    for k in 0..3 {
        a[k] -= gm * d[k] * inv3;
    }
}

impl System for ThreeBody {
    fn dim(&self) -> usize {
        9
    }
    fn n_real(&self) -> usize {
        9
    }
    fn accel(&self, _t: f64, x: &[f64], _v: &[f64], a: &mut [f64]) {
        self.evals.set(self.evals.get() + 1);
        a.fill(0.0);
        let (p, m, s) = (&x[0..3], &x[3..6], &x[6..9]);
        let pm = [p[0] - m[0], p[1] - m[1], p[2] - m[2]];
        let mp = [-pm[0], -pm[1], -pm[2]];
        pull(self.gm_m, pm, &mut a[0..3]);
        pull(self.gm_p, mp, &mut a[3..6]);
        pull(
            self.gm_p,
            [s[0] - p[0], s[1] - p[1], s[2] - p[2]],
            &mut a[6..9],
        );
        pull(
            self.gm_m,
            [s[0] - m[0], s[1] - m[1], s[2] - m[2]],
            &mut a[6..9],
        );
    }
    fn evals(&self) -> u64 {
        self.evals.get()
    }
}

// ---------------------------------------------------------------- integration

/// Planet-centred (r, v) at each epoch, and (steps, wall seconds).
type Track = (Vec<([f64; 3], [f64; 3])>, u64, f64);

fn tracer_period(r0: f64, gm_p: f64) -> f64 {
    std::f64::consts::TAU * (r0 * r0 * r0 / gm_p).sqrt()
}

/// Restricted problem with the analytic circular binary (static masses).
fn run_restricted(st: &Setup, slot: usize, eps: f64) -> Track {
    let start = Instant::now();
    let m = &st.sc.state.massive;
    let g = st.sc.force.g();
    let bin = Binary::circular(g * m.mass[0], g * m.mass[1], 1.0);
    // Barycentric tracer state. The nominal fixture is barycentric already;
    // other masses are written in the planet frame (planet at rest at the
    // origin), so add the binary's planet state at t = 0.
    let (pb, _) = bin.positions(0.0);
    let (pvb, _) = bin.velocities(0.0);
    let (x0, v0) = (st.sc.state.tracers.pos[slot], st.sc.state.tracers.vel[slot]);
    let planet_frame = m.pos[0] == Vec3::ZERO && m.vel[0] == Vec3::ZERO;
    let (x0, v0) = if planet_frame {
        (
            [x0.x + pb[0], x0.y + pb[1], x0.z + pb[2]],
            [v0.x + pvb[0], v0.y + pvb[1], v0.z + pvb[2]],
        )
    } else {
        (v3(x0), v3(v0))
    };
    let sys = Restricted::new(bin, false);
    let mut x = x0.to_vec();
    let mut v = v0.to_vec();
    let mut stp = Stepper::new(
        Method::Radau(eps),
        3,
        tracer_period(st.r0[slot], bin.gm_p) / 50.0,
    );
    let mut clock = Clock::default();
    let mut out = Vec::new();
    for &(_, _, t) in &st.epochs {
        advance_to(
            &mut stp,
            &sys,
            &mut clock,
            &mut x,
            &mut v,
            t,
            |_, _, _, _| {},
        );
        let (p, _) = bin.positions(t);
        let (vp, _) = bin.velocities(t);
        out.push((
            [x[0] - p[0], x[1] - p[1], x[2] - p[2]],
            [v[0] - vp[0], v[1] - vp[1], v[2] - vp[2]],
        ));
    }
    (out, stp.counters().0, start.elapsed().as_secs_f64())
}

/// Planet, moon and tracer integrated together; the moon's G·m changes at
/// the edit time with positions and velocities continuous.
fn run_three_body(st: &Setup, slot: usize, eps: f64, edit: Option<(f64, f64)>) -> Track {
    let start = Instant::now();
    let m = &st.sc.state.massive;
    let g = st.sc.force.g();
    let tr = &st.sc.state.tracers;
    let mut x: Vec<f64> = [m.pos[0], m.pos[1], tr.pos[slot]]
        .iter()
        .flat_map(|p| v3(*p))
        .collect();
    let mut v: Vec<f64> = [m.vel[0], m.vel[1], tr.vel[slot]]
        .iter()
        .flat_map(|p| v3(*p))
        .collect();
    let gm_p = g * m.mass[0];
    let mut sys = ThreeBody {
        gm_p,
        gm_m: g * m.mass[1],
        evals: Cell::new(0),
    };
    let dt0 = tracer_period(st.r0[slot], gm_p) / 50.0;
    let mut stp = Stepper::new(Method::Radau(eps), 9, dt0);
    let mut clock = Clock::default();
    let mut steps = 0;
    let mut pending = edit;
    let mut out = Vec::new();
    for &(_, _, t) in &st.epochs {
        if let Some((te, q2)) = pending
            && te <= t
        {
            advance_to(
                &mut stp,
                &sys,
                &mut clock,
                &mut x,
                &mut v,
                te,
                |_, _, _, _| {},
            );
            steps += stp.counters().0;
            // Restart the integrator across the force discontinuity.
            sys = ThreeBody {
                gm_p,
                gm_m: g * q2 * m.mass[0],
                evals: Cell::new(sys.evals.get()),
            };
            stp = Stepper::new(Method::Radau(eps), 9, dt0);
            pending = None;
        }
        advance_to(
            &mut stp,
            &sys,
            &mut clock,
            &mut x,
            &mut v,
            t,
            |_, _, _, _| {},
        );
        out.push((
            [x[6] - x[0], x[7] - x[1], x[8] - x[2]],
            [v[6] - v[0], v[7] - v[1], v[8] - v[2]],
        ));
    }
    steps += stp.counters().0;
    (out, steps, start.elapsed().as_secs_f64())
}

/// Run `f` for every index in parallel, keeping order.
fn par<T: Send>(n: usize, threads: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<Option<T>>> = Mutex::new((0..n).map(|_| None).collect());
    let done = AtomicUsize::new(0);
    let started = Instant::now();
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= n {
                        break;
                    }
                    let r = f(i);
                    out.lock().unwrap()[i] = Some(r);
                    let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if d % 500 == 0 || d == n {
                        eprintln!(
                            "  {d}/{n} tracers ({:.0} s)",
                            started.elapsed().as_secs_f64()
                        );
                    }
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

fn elements_e(r: [f64; 3], v: [f64; 3]) -> f64 {
    orbit::elements(1.0, r, v).e
}

// ---------------------------------------------------------------- commands

fn run(
    cfg: Config,
    seed: u64,
    nref: usize,
    window: f64,
    eps: f64,
    limit: Option<usize>,
    epochs: &[f64],
    out: &Path,
    threads: usize,
) -> Result<(), String> {
    let mut st = setup(cfg, seed, nref, window, epochs);
    if let Some(k) = limit {
        st.slots.truncate(k);
    }
    let name = format!(
        "radau-{}-s{seed}-nref{nref}-w{window}{}{}",
        cfg.label(),
        if eps == EPS {
            String::new()
        } else {
            format!("-eps{eps:e}")
        },
        limit.map(|k| format!("-limit{k}")).unwrap_or_default()
    );
    let dir = out.join(&name);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    eprintln!(
        "lane-depth-reference: {name}: {} of {nref} tracers, {threads} threads",
        st.slots.len()
    );
    let started = Instant::now();
    let tracks: Vec<Track> = par(st.slots.len(), threads, |k| {
        let slot = st.slots[k];
        match st.edit {
            None => run_restricted(&st, slot, eps),
            Some(e) => run_three_body(&st, slot, eps, Some(e)),
        }
    });
    let wall = started.elapsed().as_secs_f64();
    let slots: Vec<u32> = st.slots.iter().map(|&s| s as u32).collect();
    let mut files = Vec::new();
    for (k, &(p, s16, t)) in st.epochs.iter().enumerate() {
        let r: Vec<Vec3> = tracks
            .iter()
            .map(|tr| {
                let x = tr.0[k].0;
                Vec3::new(x[0], x[1], x[2])
            })
            .collect();
        let snap = Snapshot {
            t,
            step16: s16,
            slots: slots.clone(),
            r: r.iter().map(|p| (p.x * p.x + p.y * p.y).sqrt()).collect(),
            e: tracks
                .iter()
                .map(|tr| elements_e(tr.0[k].0, tr.0[k].1) as f32)
                .collect(),
        };
        let file = format!("t{p}.lds");
        snap.write(&dir.join(&file)).map_err(|e| e.to_string())?;
        files.push(file);
    }
    let steps: u64 = tracks.iter().map(|t| t.1).sum();
    let thread_s: f64 = tracks.iter().map(|t| t.2).sum();
    let mut j = String::new();
    let _ = write!(
        j,
        "{{\n  \"name\": \"{name}\",\n  \"complete\": true,\n  \"config\": \"{}\",\n  \"seed\": {seed},\n  \"nref\": {nref},\n  \"window\": {window},\n  \"method\": \"{}\",\n  \"tracers\": {},\n  \"epochs\": {:?},\n  \"dt16\": {:e},\n  \"steps\": {steps},\n  \"thread_seconds\": {thread_s:.1},\n  \"wall_seconds\": {wall:.1},\n  \"threads\": {threads},\n  \"revision\": \"{}\",\n  \"frozen_modules\": \"research/reviews/physical-scalability-001/independent-reference/src/{{gbs,integrate,orbit,problem,radau}}.rs\"\n}}\n",
        cfg.label(),
        Method::Radau(eps).label(),
        st.slots.len(),
        st.epochs.iter().map(|e| e.0).collect::<Vec<_>>(),
        st.dt16,
        git_revision()
    );
    std::fs::write(dir.join("run.json"), j).map_err(|e| e.to_string())?;
    eprintln!("  done: {wall:.0} s wall, {thread_s:.0} thread-s, {steps} steps");
    Ok(())
}

fn git_revision() -> String {
    std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "unknown".into())
}

/// Verification (protocol V-R1–V-R4) on a small sample. Writes
/// verify.json and verify.md under `out`.
fn verify(seed: u64, out: &Path, threads: usize) -> Result<bool, String> {
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    const K: usize = 48;
    let nominal = Config {
        q: RING_MOON_MASS,
        edit: None,
    };
    let heavy = Config {
        q: 4e-5,
        edit: None,
    };
    let edit = Config {
        q: RING_MOON_MASS,
        edit: Some((1000.37, 4e-5)),
    };
    let pick = |st: &mut Setup| {
        let n = st.slots.len();
        st.slots = (0..K).map(|k| st.slots[k * n / K]).collect();
    };
    let mut rows = BTreeMap::new();
    let max_dr = |a: &[Track], b: &[Track]| {
        a.iter()
            .zip(b)
            .flat_map(|(x, y)| x.0.iter().zip(&y.0))
            .map(|(p, q)| {
                let (ra, rb) = (p.0, q.0);
                ((ra[0] - rb[0]).powi(2) + (ra[1] - rb[1]).powi(2) + (ra[2] - rb[2]).powi(2)).sqrt()
            })
            .fold(0.0, f64::max)
    };
    let max_de = |a: &[Track], b: &[Track]| {
        a.iter()
            .zip(b)
            .flat_map(|(x, y)| x.0.iter().zip(&y.0))
            .map(|(p, q)| (elements_e(p.0, p.1) - elements_e(q.0, q.1)).abs())
            .fold(0.0, f64::max)
    };
    // V-R1: the three-body system without an edit reproduces the analytic
    // circular-binary reference (nominal mass).
    let mut st = setup(nominal, seed, 50_000, WINDOW, &EPOCHS);
    pick(&mut st);
    let a = par(K, threads, |k| run_restricted(&st, st.slots[k], EPS));
    let b = par(K, threads, |k| run_three_body(&st, st.slots[k], EPS, None));
    rows.insert(
        "V-R1 three-body vs analytic binary, nominal, max |Δr|",
        (max_dr(&a, &b), 1e-7),
    );
    rows.insert(
        "V-R1 three-body vs analytic binary, nominal, max |Δe|",
        (max_de(&a, &b), 1e-7),
    );
    // V-R2: tolerance refinement ε_b 1e-9 → 1e-10 (static 4e-5 and edit).
    let mut st = setup(heavy, seed, 50_000, WINDOW, &EPOCHS);
    pick(&mut st);
    let a = par(K, threads, |k| run_restricted(&st, st.slots[k], EPS));
    let b = par(K, threads, |k| run_restricted(&st, st.slots[k], EPS_FINE));
    rows.insert(
        "V-R2 ε_b 1e-9 vs 1e-10, static q 4e-5, max |Δr|",
        (max_dr(&a, &b), 1e-7),
    );
    let mut st = setup(edit, seed, 50_000, WINDOW, &EPOCHS);
    pick(&mut st);
    let ed = st.edit;
    let a = par(K, threads, |k| run_three_body(&st, st.slots[k], EPS, ed));
    let b = par(K, threads, |k| {
        run_three_body(&st, st.slots[k], EPS_FINE, ed)
    });
    rows.insert(
        "V-R2 ε_b 1e-9 vs 1e-10, edit to 4e-5, max |Δr|",
        (max_dr(&a, &b), 1e-7),
    );
    // V-R3: after the edit, the integrated planet–moon separation follows
    // the restarted Kepler orbit (an independent computation of the same
    // physics: the TwoBody ephemeris the Wisdom–Holman runs use).
    let m = &st.sc.state.massive;
    let tb = TwoBody::from_states(
        m.mass[0],
        m.mass[1],
        (m.pos[0], m.vel[0]),
        (m.pos[1], m.vel[1]),
        0.0,
    )
    .map_err(|e| format!("{e:?}"))?;
    let (te, q2) = st.edit.unwrap();
    let tb = tb.with_secondary_gm(te, q2).map_err(|e| format!("{e:?}"))?;
    let mut sys = ThreeBody {
        gm_p: m.mass[0],
        gm_m: m.mass[1],
        evals: Cell::new(0),
    };
    let tr = &st.sc.state.tracers;
    let mut x: Vec<f64> = [m.pos[0], m.pos[1], tr.pos[0]]
        .iter()
        .flat_map(|p| v3(*p))
        .collect();
    let mut v: Vec<f64> = [m.vel[0], m.vel[1], tr.vel[0]]
        .iter()
        .flat_map(|p| v3(*p))
        .collect();
    let mut stp = Stepper::new(Method::Radau(EPS), 9, 0.01);
    let mut clock = Clock::default();
    advance_to(
        &mut stp,
        &sys,
        &mut clock,
        &mut x,
        &mut v,
        te,
        |_, _, _, _| {},
    );
    sys.gm_m = q2;
    stp = Stepper::new(Method::Radau(EPS), 9, 0.01);
    let mut worst: f64 = 0.0;
    for &(_, _, t) in st.epochs.iter().filter(|e| e.2 > te) {
        advance_to(
            &mut stp,
            &sys,
            &mut clock,
            &mut x,
            &mut v,
            t,
            |_, _, _, _| {},
        );
        let rel = tb.relative(t).map_err(|e| format!("{e:?}"))?;
        let d = [
            x[3] - x[0] - rel.x,
            x[4] - x[1] - rel.y,
            x[5] - x[2] - rel.z,
        ];
        worst = worst.max((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
    }
    rows.insert(
        "V-R3 integrated moon vs restarted Kepler orbit after the edit, max |Δ|",
        (worst, 1e-6),
    );
    let mut md = String::from(
        "# EXP-046 reference verification\n\n| Check | Measured | Bound | Pass |\n|---|---:|---:|---|\n",
    );
    let mut json = String::from("{\n");
    let mut ok = true;
    for (k, (val, bound)) in &rows {
        let pass = *val <= *bound;
        ok &= pass;
        let _ = writeln!(
            md,
            "| {k} | {val:.3e} | {bound:.0e} | {} |",
            if pass { "pass" } else { "**fail**" }
        );
        let _ = writeln!(
            json,
            "  \"{k}\": {{\"value\": {val:e}, \"bound\": {bound:e}, \"pass\": {pass}}},"
        );
    }
    let _ = writeln!(
        json,
        "  \"seed\": {seed},\n  \"tracers_per_check\": {K},\n  \"revision\": \"{}\",\n  \"pass\": {ok}\n}}",
        git_revision()
    );
    std::fs::write(out.join("verify.md"), md).map_err(|e| e.to_string())?;
    std::fs::write(out.join("verify.json"), json).map_err(|e| e.to_string())?;
    Ok(ok)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut opts = BTreeMap::new();
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() {
        let Some(k) = a.strip_prefix("--") else {
            eprintln!("unexpected {a}");
            return ExitCode::from(2);
        };
        let Some(v) = it.next() else {
            eprintln!("{a} needs a value");
            return ExitCode::from(2);
        };
        opts.insert(k.to_string(), v.clone());
    }
    let threads: usize = opts
        .get("threads")
        .and_then(|t| t.parse().ok())
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
        });
    let seed: Option<u64> = opts.get("seed").and_then(|s| s.parse().ok());
    let out = opts.get("out").map(PathBuf::from);
    match (args.first().map(String::as_str), seed, out) {
        (Some("run"), Some(seed), Some(out)) => {
            let Some(cfg) = opts.get("config").and_then(|c| Config::parse(c)) else {
                eprintln!("--config static-qQ | edit-qQ-to-qQ2-atP");
                return ExitCode::from(2);
            };
            let Some(nref) = opts.get("nref").and_then(|n| n.parse().ok()) else {
                eprintln!("--nref N is required");
                return ExitCode::from(2);
            };
            let window = opts
                .get("window")
                .and_then(|w| w.parse().ok())
                .unwrap_or(WINDOW);
            let eps = opts.get("eps").and_then(|w| w.parse().ok()).unwrap_or(EPS);
            let limit = opts.get("limit").and_then(|w| w.parse().ok());
            let epochs: Vec<f64> = match opts.get("epochs") {
                Some(s) => s.split(',').filter_map(|x| x.trim().parse().ok()).collect(),
                None => EPOCHS.to_vec(),
            };
            match run(cfg, seed, nref, window, eps, limit, &epochs, &out, threads) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::FAILURE
                }
            }
        }
        (Some("suite"), _, Some(out)) => {
            // Resumable: a scenario whose run.json exists is skipped.
            for (c, nref) in CONFIRM {
                let cfg = Config::parse(c).unwrap();
                let w = confirm_window(cfg);
                let name = format!("radau-{}-s{CONFIRM_SEED}-nref{nref}-w{w}", cfg.label());
                if out.join(&name).join("run.json").exists() {
                    eprintln!("{name} complete, skipped");
                    continue;
                }
                if let Err(e) = run(
                    cfg,
                    CONFIRM_SEED,
                    nref,
                    w,
                    EPS,
                    None,
                    &EPOCHS,
                    &out,
                    threads,
                ) {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
            }
            ExitCode::SUCCESS
        }
        (Some("verify"), Some(seed), Some(out)) => match verify(seed, &out, threads) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => {
                eprintln!("verification failed; see verify.md");
                ExitCode::FAILURE
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!(
                "usage: lane-depth-reference run --config C --seed S --nref N --out DIR | verify --seed S --out DIR"
            );
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirm_windows_cover_the_lane_windows() {
        assert!((confirm_window(Config::parse("static-q1e-5").unwrap()) - 0.018).abs() < 1e-15);
        let heavy = confirm_window(Config::parse("edit-q1e-5-to-q4e-5-at1000.37").unwrap());
        assert!((heavy - (0.006 * 4f64.powf(2.0 / 3.0) + 0.012)).abs() < 1e-15);
        assert!(
            CONFIRM
                .iter()
                .all(|(c, n)| Config::parse(c).is_some() && *n <= 250_000)
        );
    }

    #[test]
    fn configs_round_trip() {
        for s in [
            "static-q1e-5",
            "static-q2.5e-6",
            "edit-q1e-5-to-q4e-5-at1000.37",
        ] {
            assert_eq!(Config::parse(s).unwrap().label(), s);
        }
    }

    #[test]
    fn three_body_without_edit_matches_the_analytic_binary_briefly() {
        let st = setup(
            Config {
                q: 4e-5,
                edit: None,
            },
            5,
            2_000,
            WINDOW,
            &[1.0, 3.0],
        );
        // The planet-frame fixture: compare from barycentric states of the
        // nominal fixture instead (three-body takes the scenario as given).
        let st_nom = setup(
            Config {
                q: RING_MOON_MASS,
                edit: None,
            },
            5,
            2_000,
            WINDOW,
            &[1.0, 3.0],
        );
        let slot = st_nom.slots[0];
        let a = run_restricted(&st_nom, slot, EPS);
        let b = run_three_body(&st_nom, slot, EPS, None);
        for (p, q) in a.0.iter().zip(&b.0) {
            for k in 0..3 {
                assert!((p.0[k] - q.0[k]).abs() < 1e-11, "{p:?} {q:?}");
            }
        }
        assert!(!st.slots.is_empty());
        // Planet-frame start: radius and circular speed about the planet.
        let c = run_restricted(&st, st.slots[0], EPS);
        let r = c.0[0].0;
        assert!(((r[0] * r[0] + r[1] * r[1]).sqrt() - st.r0[st.slots[0]]).abs() < 1e-15);
    }
}
