//! EXP-038 suites. See docs/validation/input-corrector-protocol.md.

use crate::integrate::{Clock, Method as RMethod, Stepper, advance_to};
use crate::lane::{self, Tracer, TracerRun};
use crate::orbit::{Elements, elements as oel, wrap};
use crate::problem::{Binary, System};
use crate::sim::{Ens, Op, Scheme, corrector, inverse, op_counts, rk4_restricted};
use cosmos_core::Vec3;
use cosmos_core::rng::Rng;
use cosmos_core::scenario::{self, RING_MOON_A, RING_MOON_MASS, RING_PLANET_MASS, Scenario};
use cosmos_reference::comparison::moon_period;
use cosmos_reference::kepler::KeplerOrbit;
use cosmos_reference::lanes as rl;
use cosmos_reference::wh::{TwoBody, WhTracers};
use std::cell::Cell;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

// ------------------------------------------------------------------ fixed

/// Seeds: two previously studied, two never used before this protocol.
pub const SEEDS: [u64; 4] = [20261217, 83001737, 70707071, 11235813];
pub const EDIT_SEEDS: [u64; 2] = [20261217, 70707071];
pub const N_FULL: usize = 1_000_000;
pub const S_SIZE: usize = 32_768;
pub const S_RNG: u64 = 7;
pub const CORR: u32 = 5;
/// Measured GPU weights of an incumbent step (review evidence.md §2.1).
pub const W_D: f64 = 0.87;
pub const W_K: f64 = 0.13;
/// Hop sub-step: Δt₁₆ / 256 (RK4, planet frame, exact two-body moon).
pub const HOP_DIV: f64 = 256.0;
/// Edit schedule (base moon periods → moon G·m) and checkpoints.
pub const EDITS: [(f64, f64); 3] = [(500.0, 4e-5), (1000.37, 0.0), (1500.0, 1e-5)];
pub const EDIT_CHECKS: [f64; 5] = [250.0, 750.0, 1250.0, 1750.0, 2000.0];
pub const SCAN_N: usize = 8192;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Incumbent: production KDK on the unshifted grid, no correction.
    Wh,
    /// Input-corrected production KDK on the grid shifted by −Δt/2;
    /// outputs synchronised by P = K(½)D(½) on a copy (IN) and, for FULL,
    /// also C⁻¹.
    InA,
    /// Input-corrected production KDK on the unshifted grid: x₀ =
    /// K(½)D(½)C(real(−Δt/2)); outputs are the KDK boundary state.
    InB,
    /// Verification only: DKD from C(real₀), outputs the mapping state.
    Dkd,
}

#[derive(Clone, Copy, Debug)]
pub struct Cfg {
    pub name: &'static str,
    pub spp: u64,
    pub kind: Kind,
}

pub fn main_cfgs() -> Vec<Cfg> {
    vec![
        Cfg { name: "WH16", spp: 16, kind: Kind::Wh },
        Cfg { name: "16-A", spp: 16, kind: Kind::InA },
        Cfg { name: "IN16-B", spp: 16, kind: Kind::InB },
        Cfg { name: "12-A", spp: 12, kind: Kind::InA },
        Cfg { name: "WH32", spp: 32, kind: Kind::Wh },
        Cfg { name: "WH8", spp: 8, kind: Kind::Wh },
        Cfg { name: "64-A", spp: 64, kind: Kind::InA },
    ]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EditMode {
    Naive,
    Remap,
}

// ------------------------------------------------------------------ args

pub struct Args {
    pub suite: String,
    pub out: PathBuf,
    pub threads: usize,
    pub seeds: Vec<u64>,
    /// Development check of the metric path (seed 7, small S). Not evidence.
    pub dev: bool,
}

fn args() -> Args {
    let mut it = std::env::args().skip(1);
    let suite = it.next().unwrap_or_default();
    let mut a = Args {
        suite,
        out: PathBuf::from("out"),
        threads: 8,
        seeds: SEEDS.to_vec(),
        dev: false,
    };
    while let Some(k) = it.next() {
        let v = it.next().expect("value");
        match k.as_str() {
            "--out" => a.out = PathBuf::from(v),
            "--threads" => a.threads = v.parse().unwrap(),
            "--seeds" => a.seeds = v.split(',').map(|s| s.parse().unwrap()).collect(),
            "--dev" => a.dev = v == "1",
            _ => panic!("unknown {k}"),
        }
    }
    a
}

pub fn main() {
    let a = args();
    std::fs::create_dir_all(&a.out).unwrap();
    let t = Instant::now();
    match a.suite.as_str() {
        "verify" => verify(&a),
        "main" => main_suite(&a),
        "polar" => polar(&a),
        "edits" => edits(&a),
        "scan" => scan(&a),
        "costs" => costs(&a),
        "smoke" => smoke(&a),
        _ => {
            eprintln!("usage: input-corrector verify|main|polar|edits|scan|costs|smoke --out DIR [--threads N] [--seeds a,b]");
            std::process::exit(2);
        }
    }
    let msg = format!("{}: {:.1} s wall, {} threads\n", a.suite, t.elapsed().as_secs_f64(), a.threads);
    eprint!("{msg}");
    append(&a.out, "timing.log", &msg);
}

fn append(dir: &Path, name: &str, s: &str) {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(name)).unwrap();
    f.write_all(s.as_bytes()).unwrap();
}

fn save(dir: &Path, name: &str, s: &str) {
    std::fs::write(dir.join(name), s).unwrap();
    eprintln!("wrote {}", dir.join(name).display());
}

fn header(title: &str, a: &Args) -> String {
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default()
    };
    let dirty = git(&["status", "--porcelain", "--", ":/research/reviews/gpu-efficiency-001/input-corrector"]);
    format!(
        "# {title}\n\nEXP-038 producer `input-corrector`, CPU f64, {} threads. HEAD `{}`; producer directory {}.\n\n",
        a.threads,
        git(&["rev-parse", "HEAD"]),
        if dirty.is_empty() { "clean" } else { "DIRTY" }
    )
}

// ------------------------------------------------------------------ setup

pub struct Sample {
    pub seed: u64,
    pub full: Scenario,
    /// Slots of the 304-tracer reference sample (A6 subset + 2:1 supplement)
    /// followed, for S, by the uniform draw.
    pub tracers: Vec<Tracer>,
    pub n_ref: usize,
    pub dt16: f64,
    pub epochs: Vec<lane::Epoch>,
    pub bin: Binary,
    pub moon: TwoBody,
    pub gm_c: f64,
    /// Planet-centred initial states.
    pub r0: Vec<Vec3>,
    pub v0: Vec<Vec3>,
}

fn v3(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}
fn tov(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

/// The EXP-035 selection rule (lane::setup) for any seed, plus the S draw.
pub fn sample(seed: u64, with_s: bool) -> Sample {
    sample_n(seed, with_s, S_SIZE)
}

pub fn sample_n(seed: u64, with_s: bool, s_size: usize) -> Sample {
    let full = scenario::ring_fixture(N_FULL, seed, true);
    let p = full.state.massive.pos[0];
    let rr: Vec<f64> = full.state.tracers.pos.iter().map(|x| (*x - p).norm()).collect();
    let q = RING_MOON_MASS / RING_PLANET_MASS;
    let res = rl::resonances();
    let at = |n: &str| rl::resonance_radius(res.iter().find(|x| x.name == n).unwrap(), 1.0, q);
    let mut slots = rl::subset(&rr, &[(at("3:2"), 96), (at("4:3"), 96)], 64, 1.0, q, 0.01);
    let mut idx: Vec<usize> = (0..rr.len()).collect();
    let t21 = at("2:1");
    idx.sort_by(|&a, &b| (rr[a] - t21).abs().total_cmp(&(rr[b] - t21).abs()).then(a.cmp(&b)));
    let extra: Vec<(usize, &'static str)> = idx
        .into_iter()
        .filter(|i| !slots.iter().any(|s| s.0 == *i))
        .take(lane::SUPPLEMENT_21)
        .map(|i| (i, "2:1"))
        .collect();
    slots.extend(extra);
    let n_ref = slots.len();
    if with_s {
        // Uniform draw without replacement from the rest (partial Fisher–Yates).
        let taken: std::collections::HashSet<usize> = slots.iter().map(|s| s.0).collect();
        let mut pool: Vec<usize> = (0..N_FULL).filter(|i| !taken.contains(i)).collect();
        let mut rng = Rng::new(S_RNG);
        let need = s_size - n_ref;
        for k in 0..need {
            let j = k + (rng.next_u64() % (pool.len() - k) as u64) as usize;
            pool.swap(k, j);
        }
        slots.extend(pool[..need].iter().map(|&i| (i, "uniform")));
    }
    let tracers: Vec<Tracer> = slots
        .iter()
        .map(|&(slot, band)| Tracer {
            slot,
            band,
            r0: rr[slot],
            x0: v3(full.state.tracers.pos[slot]),
            v0: v3(full.state.tracers.vel[slot]),
        })
        .collect();
    let dt16 = full.period / 16.0;
    let epochs = lane::SNAPS
        .iter()
        .map(|&periods| {
            let step16 = (periods * moon_period() / dt16).round() as u64;
            lane::Epoch {
                periods,
                step16,
                t: step16 as f64 * dt16,
            }
        })
        .collect();
    let m = &full.state.massive;
    let bin = Binary::circular(m.mass[0], m.mass[1], RING_MOON_A);
    let wh = WhTracers::new(&full.state, &full.force, dt16).unwrap();
    let moon = wh.perturber.unwrap();
    let gm_c = wh.gm_central;
    let r0 = tracers.iter().map(|t| wh.r[t.slot]).collect();
    let v0 = tracers.iter().map(|t| wh.v[t.slot]).collect();
    Sample {
        seed,
        full,
        tracers,
        n_ref,
        dt16,
        epochs,
        bin,
        moon,
        gm_c,
        r0,
        v0,
    }
}

// ------------------------------------------------------------------ runs

pub type St = (Vec3, Vec3);

/// Outputs of one integration: per output time, per tracer.
#[derive(Clone, Default)]
pub struct Out {
    /// IN: mapping state (input-only); WH: its state; InB: boundary state.
    pub main: Vec<Vec<St>>,
    /// FULL (InA only): C⁻¹ of the synchronised mapping state.
    pub full: Option<Vec<Vec<St>>>,
    /// Realised edit times (InA naive: KDK boundaries; others: sync/boundary).
    pub edit_times: Vec<f64>,
    /// Edit discontinuities in the physical state, |Δr|/r₀ per tracer per edit.
    pub jumps: Vec<Vec<f64>>,
    pub t_init: f64,
    pub t_int: f64,
    pub t_out: f64,
    pub t_hop: f64,
    pub t_edit: f64,
    pub newton: u64,
    pub drifts: u64,
    pub failures: u64,
}

fn p_half() -> [Op; 2] {
    [Op::K(0.5), Op::D(0.5)]
}

/// Advance planet-centred states by τ with the hop integrator.
fn hop(gm_c: f64, moon: Option<TwoBody>, r: &mut [Vec3], v: &mut [Vec3], t0: f64, tau: f64, dt16: f64) {
    if tau == 0.0 {
        return;
    }
    let n = ((tau.abs() / (dt16 / HOP_DIV)).ceil() as u64).max(1);
    rk4_restricted(gm_c, moon, r, v, t0, tau / n as f64, n);
}

/// Index k of the last grid point k·Δt at or before T (exact when T is on
/// the grid to within 1e-12 relative).
fn grid_index(t: f64, dt: f64) -> u64 {
    let x = t / dt;
    let k = x.round();
    if (k * dt - t).abs() <= 1e-12 * t.abs().max(1.0) { k as u64 } else { x.floor() as u64 }
}

pub struct RunSpec<'a> {
    pub gm_c: f64,
    pub moon: TwoBody,
    pub r0: &'a [Vec3],
    pub v0: &'a [Vec3],
    pub period: f64,
    pub dt16: f64,
    pub cfg: Cfg,
    pub times: &'a [f64],
    pub edits: &'a [(f64, f64)],
    pub mode: EditMode,
}

/// Physical/mapping output of the current ensemble at its sync time.
fn sync_out(ens: &Ens, kind: Kind, full: bool) -> (Vec<Vec3>, Vec<Vec3>, Option<(Vec<Vec3>, Vec<Vec3>)>) {
    match kind {
        Kind::Wh | Kind::InB | Kind::Dkd => (ens.r.clone(), ens.v.clone(), None),
        Kind::InA => {
            let mut c = ens.clone();
            for op in p_half() {
                c.apply(op);
            }
            let f = full.then(|| {
                let mut d = c.clone();
                d.apply_closed(&corrector(CORR, -1.0));
                (d.r, d.v)
            });
            (c.r, c.v, f)
        }
    }
}

/// Integrate one chunk of tracers.
pub fn run_chunk(s: &RunSpec, lo: usize, hi: usize) -> Out {
    let cfg = s.cfg;
    let dt = s.period / cfg.spp as f64;
    let mut o = Out::default();
    let ti = Instant::now();
    let r: Vec<Vec3> = s.r0[lo..hi].to_vec();
    let v: Vec<Vec3> = s.v0[lo..hi].to_vec();
    let mut ens = Ens::new(s.gm_c, Some(s.moon), r, v, dt);
    match cfg.kind {
        Kind::Wh => {}
        Kind::Dkd => ens.apply_closed(&corrector(CORR, 1.0)),
        Kind::InA => {
            ens.apply_closed(&corrector(CORR, 1.0));
            for op in inverse(&p_half()) {
                ens.apply(op);
            }
            ens.base = ens.off;
            ens.off = 0.0;
        }
        Kind::InB => {
            hop(s.gm_c, Some(s.moon), &mut ens.r, &mut ens.v, 0.0, -0.5 * dt, s.dt16);
            ens.base = -0.5;
            ens.apply_closed(&corrector(CORR, 1.0));
            ens.apply(Op::D(0.5));
            ens.apply(Op::K(0.5));
            ens.base = 0.0;
            ens.off = 0.0;
        }
    }
    o.t_init = ti.elapsed().as_secs_f64();
    let step = match cfg.kind {
        Kind::Dkd => Scheme::Dkd.step(),
        _ => Scheme::Kdk.step(),
    };
    let want_full = cfg.kind == Kind::InA;
    let mut main_out = Vec::new();
    let mut full_out = Vec::new();
    let mut pending: Vec<(f64, f64)> = s.edits.to_vec();
    let mut n: u64 = 0;
    let r0n: Vec<f64> = s.r0[lo..hi].iter().map(|x| x.norm()).collect();
    for &t_out in s.times {
        let k = grid_index(t_out, dt);
        while n < k {
            let t0 = Instant::now();
            ens.step(&step);
            n += 1;
            o.t_int += t0.elapsed().as_secs_f64();
            // Edits due at this boundary or sync point.
            while let Some(&(te, gm)) = pending.first() {
                let tb = match (cfg.kind, s.mode) {
                    (Kind::InA, EditMode::Naive) => (n as f64 - 0.5) * dt,
                    _ => n as f64 * dt,
                };
                if tb + 1e-12 * tb.abs().max(1.0) < te {
                    break;
                }
                pending.remove(0);
                let te0 = Instant::now();
                apply_edit(&mut ens, cfg.kind, s.mode, gm, &r0n, &mut o);
                o.edit_times.push(ens.time() + if cfg.kind == Kind::InA && s.mode == EditMode::Remap { 0.5 * dt } else { 0.0 });
                o.t_edit += te0.elapsed().as_secs_f64();
            }
        }
        let t0 = Instant::now();
        let (mut r, mut v, f) = sync_out(&ens, cfg.kind, want_full);
        o.t_out += t0.elapsed().as_secs_f64();
        let s_time = k as f64 * dt;
        let tau = if (t_out - s_time).abs() <= 1e-12 * t_out.abs().max(1.0) { 0.0 } else { t_out - s_time };
        let th = Instant::now();
        hop(s.gm_c, ens.moon, &mut r, &mut v, s_time, tau, s.dt16);
        main_out.push(r.into_iter().zip(v).collect::<Vec<St>>());
        if let Some((mut fr, mut fv)) = f {
            hop(s.gm_c, ens.moon, &mut fr, &mut fv, s_time, tau, s.dt16);
            full_out.push(fr.into_iter().zip(fv).collect::<Vec<St>>());
        }
        o.t_hop += th.elapsed().as_secs_f64();
    }
    o.main = main_out;
    if want_full {
        o.full = Some(full_out);
    }
    o.newton = ens.counts.newton;
    o.drifts = ens.counts.drifts;
    o.failures = ens.counts.failures;
    o
}

/// Apply a moon-mass edit; records the physical-state jump per tracer.
fn apply_edit(ens: &mut Ens, kind: Kind, mode: EditMode, gm: f64, r0n: &[f64], o: &mut Out) {
    let phys = |e: &Ens| -> Vec<Vec3> {
        match kind {
            Kind::InA => {
                let mut c = e.clone();
                for op in p_half() {
                    c.apply(op);
                }
                c.apply_closed(&corrector(CORR, -1.0));
                c.r
            }
            _ => e.r.clone(),
        }
    };
    match (kind, mode) {
        (Kind::InA, EditMode::Remap) => {
            let before = phys(ens);
            for op in p_half() {
                ens.apply(op);
            }
            ens.apply_closed(&corrector(CORR, -1.0));
            ens.edit_moon(gm);
            ens.apply_closed(&corrector(CORR, 1.0));
            for op in inverse(&p_half()) {
                ens.apply(op);
            }
            ens.off = 0.0;
            let after = phys(ens);
            o.jumps.push(before.iter().zip(&after).zip(r0n).map(|((a, b), r)| (*a - *b).norm() / r).collect());
        }
        _ => {
            let before = phys(ens);
            ens.edit_moon(gm);
            let after = phys(ens);
            o.jumps.push(before.iter().zip(&after).zip(r0n).map(|((a, b), r)| (*a - *b).norm() / r).collect());
        }
    }
}

/// Run over all tracers in parallel chunks; outputs concatenated in order.
pub fn run(s: &RunSpec, threads: usize) -> Out {
    let n = s.r0.len();
    let k = threads.max(1).min(n.max(1));
    let bounds: Vec<(usize, usize)> = (0..k).map(|c| (c * n / k, (c + 1) * n / k)).collect();
    let res: Mutex<Vec<Option<Out>>> = Mutex::new(vec![None; k]);
    std::thread::scope(|sc| {
        for (c, &(lo, hi)) in bounds.iter().enumerate() {
            let res = &res;
            sc.spawn(move || {
                let o = run_chunk(s, lo, hi);
                res.lock().unwrap()[c] = Some(o);
            });
        }
    });
    let parts: Vec<Out> = res.into_inner().unwrap().into_iter().map(|x| x.unwrap()).collect();
    let mut o = Out {
        edit_times: parts[0].edit_times.clone(),
        ..Default::default()
    };
    let nt = s.times.len();
    o.main = vec![Vec::with_capacity(n); nt];
    let has_full = parts[0].full.is_some();
    if has_full {
        o.full = Some(vec![Vec::with_capacity(n); nt]);
    }
    o.jumps = vec![Vec::new(); parts[0].jumps.len()];
    for p in &parts {
        assert_eq!(p.edit_times, o.edit_times, "chunks disagree on edit times");
        for e in 0..nt {
            o.main[e].extend_from_slice(&p.main[e]);
            if let (Some(f), Some(pf)) = (o.full.as_mut(), p.full.as_ref()) {
                f[e].extend_from_slice(&pf[e]);
            }
        }
        for (j, jp) in o.jumps.iter_mut().zip(&p.jumps) {
            j.extend_from_slice(jp);
        }
        o.t_init += p.t_init;
        o.t_int += p.t_int;
        o.t_out += p.t_out;
        o.t_hop += p.t_hop;
        o.t_edit += p.t_edit;
        o.newton += p.newton;
        o.drifts += p.drifts;
        o.failures += p.failures;
    }
    o
}

/// Labelled output series of a run: IN/WH/… and FULL.
fn series(cfg: &Cfg, o: &Out) -> Vec<(String, Vec<Vec<St>>)> {
    match cfg.kind {
        Kind::InA => vec![
            (format!("IN{}", cfg.spp), o.main.clone()),
            (format!("FULL{}", cfg.spp), o.full.clone().unwrap()),
        ],
        _ => vec![(cfg.name.to_string(), o.main.clone())],
    }
}

// ------------------------------------------------------------------ reference

fn reference(smp: &Sample, n: usize, eps: f64, threads: usize, stride: usize) -> Vec<TracerRun> {
    let tr: Vec<Tracer> = smp.tracers[..n].iter().step_by(stride).cloned().collect();
    let times: Vec<f64> = smp.epochs.iter().map(|e| e.t).collect();
    lane::reference_all(smp.bin, &tr, RMethod::Radau(eps), &times, false, threads)
}

/// Planet-frame restricted system with a piecewise two-body moon (edits).
struct EditSys {
    gm_c: f64,
    moon: TwoBody,
    evals: Cell<u64>,
}

impl System for EditSys {
    fn dim(&self) -> usize {
        3
    }
    fn n_real(&self) -> usize {
        3
    }
    fn accel(&self, t: f64, x: &[f64], _v: &[f64], a: &mut [f64]) {
        self.evals.set(self.evals.get() + 1);
        let r = Vec3::new(x[0], x[1], x[2]);
        let r2 = r.norm2();
        let mut acc = r * (-self.gm_c / (r2 * r2.sqrt()));
        let gm = self.moon.gm_secondary;
        if gm > 0.0 {
            let rs = self.moon.relative(t).expect("bound");
            let d = rs - r;
            let d2 = d.norm2();
            acc += d * (gm / (d2 * d2.sqrt())) - rs * (gm / (rs.norm2() * rs.norm()));
        }
        a[0] = acc.x;
        a[1] = acc.y;
        a[2] = acc.z;
    }
    fn evals(&self) -> u64 {
        self.evals.get()
    }
}

/// Radau ε_b = 1e-9 with moon-mass edits at the given realised times.
fn reference_edits(gm_c: f64, moon0: TwoBody, r0: &[Vec3], v0: &[Vec3], edit_times: &[f64], gms: &[f64], checks: &[f64], threads: usize) -> Vec<Vec<St>> {
    let n = r0.len();
    let out: Mutex<Vec<Option<Vec<St>>>> = Mutex::new(vec![None; n]);
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..threads.max(1) {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= n {
                    break;
                }
                let mut x = vec![r0[i].x, r0[i].y, r0[i].z];
                let mut v = vec![v0[i].x, v0[i].y, v0[i].z];
                let period = std::f64::consts::TAU * (r0[i].norm().powi(3) / gm_c).sqrt();
                let mut st = Stepper::new(RMethod::Radau(1e-9), 3, period / 50.0);
                let mut clock = Clock::default();
                let mut moon = moon0;
                // Event list: edits and checks, in time order.
                let mut ev: Vec<(f64, Option<f64>)> = edit_times.iter().zip(gms).map(|(&t, &g)| (t, Some(g))).collect();
                ev.extend(checks.iter().map(|&t| (t, None)));
                ev.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.is_none().cmp(&b.1.is_none())));
                let mut res = Vec::new();
                for (t, g) in ev {
                    let sys = EditSys { gm_c, moon, evals: Cell::new(0) };
                    advance_to(&mut st, &sys, &mut clock, &mut x, &mut v, t, |_, _, _, _| {});
                    match g {
                        Some(g) => {
                            moon = moon.with_secondary_gm(t, g).expect("bound");
                            // New force field: restart the predictor.
                            st = Stepper::new(RMethod::Radau(1e-9), 3, period / 50.0);
                        }
                        None => res.push((Vec3::new(x[0], x[1], x[2]), Vec3::new(v[0], v[1], v[2]))),
                    }
                }
                out.lock().unwrap()[i] = Some(res);
            });
        }
    });
    let per: Vec<Vec<St>> = out.into_inner().unwrap().into_iter().map(|x| x.unwrap()).collect();
    // Transpose to [check][tracer].
    (0..checks.len()).map(|k| per.iter().map(|p| p[k]).collect()).collect()
}

// ------------------------------------------------------------------ metrics

fn el(s: &St) -> Elements {
    oel(RING_PLANET_MASS, v3(s.0), v3(s.1))
}

pub fn q(v: &[f64], p: f64) -> f64 {
    let mut w: Vec<f64> = v.to_vec();
    w.sort_by(f64::total_cmp);
    if w.is_empty() {
        return f64::NAN;
    }
    w[((w.len() as f64 * p).ceil() as usize).clamp(1, w.len()) - 1]
}

#[derive(Clone, Default)]
pub struct PerTracer {
    pub da: Vec<f64>,
    pub de: Vec<f64>,
    pub dl: Vec<f64>,
    pub dr: Vec<f64>,
}

fn per_tracer(a: &[St], b: &[St], r0: &[f64]) -> PerTracer {
    let mut p = PerTracer::default();
    for i in 0..a.len() {
        let (ea, eb) = (el(&a[i]), el(&b[i]));
        p.da.push(((ea.a - eb.a) / eb.a).abs());
        p.de.push((ea.e - eb.e).abs());
        p.dl.push(wrap(ea.lambda - eb.lambda).abs());
        p.dr.push((a[i].0 - b[i].0).norm() / r0[i]);
    }
    p
}

fn band_mean_e(s: &[St], tr: &[Tracer], band: &str) -> f64 {
    let (mut sum, mut n) = (0.0, 0);
    for (x, t) in s.iter().zip(tr) {
        if t.band == band {
            sum += el(x).e;
            n += 1;
        }
    }
    sum / n as f64
}

pub fn a6_close(a: f64, b: f64) -> bool {
    // ring-lanes-protocol A6 (as in EXP-035 report.rs).
    (a - b).abs() <= (0.05 * b.abs()).max(2e-5)
}

fn jacobi_rel(tb: &TwoBody, t: f64, s: &[St], c0: &[f64]) -> Vec<f64> {
    s.iter()
        .zip(c0)
        .map(|(x, c)| ((rl::jacobi_planet_centred(tb, t, x.0, x.1) - c) / c).abs())
        .collect()
}

fn counts_r(s: &[St]) -> Vec<u64> {
    let mut c = vec![0u64; rl::BINS];
    for x in s {
        if let Some(b) = rl::bin_of(x.0.norm()) {
            c[b] += 1;
        }
    }
    c
}

/// (centre bin, depth) of a lane: minimum of the 3-bin smoothed deficit
/// within ±6 bins of the predicted radius.
fn lane_cd(on: &[u64], off: &[u64], radius: f64) -> (usize, f64) {
    let d: Vec<f64> = (0..rl::BINS)
        .map(|b| if off[b] > 0 { on[b] as f64 / off[b] as f64 - 1.0 } else { 0.0 })
        .collect();
    let c = rl::bin_of(radius).unwrap();
    let (lo, hi) = (c.saturating_sub(6).max(1), (c + 6).min(rl::BINS - 2));
    let mut best = (c, f64::INFINITY);
    for b in lo..=hi {
        let s = (d[b - 1] + d[b] + d[b + 1]) / 3.0;
        if s < best.1 {
            best = (b, s);
        }
    }
    (best.0, -best.1)
}

fn fmt(x: f64) -> String {
    if x.is_nan() { "–".into() } else { format!("{x:.2e}") }
}

// ------------------------------------------------------------------ suites

fn spec_for<'a>(smp: &'a Sample, n: usize, cfg: Cfg, times: &'a [f64]) -> RunSpec<'a> {
    RunSpec {
        gm_c: smp.gm_c,
        moon: smp.moon,
        r0: &smp.r0[..n],
        v0: &smp.v0[..n],
        period: smp.full.period,
        dt16: smp.dt16,
        cfg,
        times,
        edits: &[],
        mode: EditMode::Naive,
    }
}

/// Main suite: per seed, the 304-tracer reference comparison and the
/// 32,768-tracer S comparison against FULL64.
fn main_suite(a: &Args) {
    let mut csv = String::from("seed,set,series,epoch,da_p50,da_p99,da_p999,da_max,de_p99,de_max,dl_p50,dl_p99,dl_max,dr_p99,e32,e43,ectl,e21,a6_ref,a6_wh16,jac_med,jac_p99,binchg,prof_rms,dc21,dd21,dc32,dd32,dc43,dd43,dc54,dd54\n");
    let mut md = header("EXP-038 main suite", a);
    let mut costs = String::from("seed,cfg,tracers,t_init,t_int,t_out,t_hop,newton_mean,failures\n");
    let s_size = if a.dev { 1024 } else { S_SIZE };
    for &seed in &a.seeds {
        let smp = sample_n(seed, true, s_size);
        let n_ref = smp.n_ref;
        let times: Vec<f64> = smp.epochs.iter().map(|e| e.t).collect();
        let tt = Instant::now();
        let rad = reference(&smp, n_ref, 1e-9, a.threads, 1);
        let rad10 = reference(&smp, n_ref, 1e-10, a.threads, 8);
        eprintln!("seed {seed}: Radau references {:.0} s", tt.elapsed().as_secs_f64());
        let refs: Vec<Vec<St>> = (0..times.len())
            .map(|k| rad.iter().map(|r| (tov(r.samples[k].r), tov(r.samples[k].v))).collect())
            .collect();
        let refs10: Vec<Vec<St>> = (0..times.len())
            .map(|k| rad10.iter().map(|r| (tov(r.samples[k].r), tov(r.samples[k].v))).collect())
            .collect();
        let r0n: Vec<f64> = smp.r0.iter().map(|x| x.norm()).collect();
        // Reference uncertainty U (Radau 1e-9 vs 1e-10 on every 8th tracer).
        let _ = writeln!(md, "## Seed {seed}\n\nRadau ε_b 1e-9 vs 1e-10 on {} tracers (U):\n\n| Epoch | p99 Δa/a | p99 Δe | p99 Δλ | max Δλ |\n|---:|---:|---:|---:|---:|", rad10.len());
        let r0s: Vec<f64> = r0n.iter().step_by(8).take(rad10.len()).copied().collect();
        for (k, e) in smp.epochs.iter().enumerate() {
            let sub: Vec<St> = refs[k].iter().step_by(8).copied().collect();
            let p = per_tracer(&refs10[k], &sub, &r0s);
            let _ = writeln!(md, "| {} | {} | {} | {} | {} |", e.periods, fmt(q(&p.da, 0.99)), fmt(q(&p.de, 0.99)), fmt(q(&p.dl, 0.99)), fmt(q(&p.dl, 1.0)));
            let _ = writeln!(csv, "{seed},U,radau1e-10,{},{},{},{},{},{},{},{},{},{},{},,,,,,,,,,,,,,,,,,", e.periods, q(&p.da, 0.5), q(&p.da, 0.99), q(&p.da, 0.999), q(&p.da, 1.0), q(&p.de, 0.99), q(&p.de, 1.0), q(&p.dl, 0.5), q(&p.dl, 0.99), q(&p.dl, 1.0), q(&p.dr, 0.99));
        }
        // All configurations on S.
        let mut all: Vec<(String, Vec<Vec<St>>)> = Vec::new();
        for cfg in main_cfgs() {
            let t = Instant::now();
            let o = run(&spec_for(&smp, s_size, cfg, &times), a.threads);
            eprintln!("seed {seed}: {} {:.0} s", cfg.name, t.elapsed().as_secs_f64());
            let _ = writeln!(costs, "{seed},{},{},{:.3},{:.3},{:.3},{:.3},{:.4},{}", cfg.name, s_size, o.t_init, o.t_int, o.t_out, o.t_hop, o.newton as f64 / o.drifts.max(1) as f64, o.failures);
            all.extend(series(&cfg, &o));
        }
        let get = |name: &str| all.iter().find(|x| x.0 == name).unwrap().1.clone();
        let wh16 = get("WH16");
        let full64 = get("FULL64");
        // Jacobi constants from the exact initial state.
        let c0: Vec<f64> = (0..s_size).map(|i| rl::jacobi_planet_centred(&smp.moon, 0.0, smp.r0[i], smp.v0[i])).collect();
        let off = counts_r(&smp.r0.iter().map(|x| (*x, Vec3::ZERO)).collect::<Vec<St>>());
        let q_ = RING_MOON_MASS / RING_PLANET_MASS;
        // Deviation D2: 5:4 (r = 0.862) lies outside the ring [0.55, 0.85) and is
        // reported as NaN; the protocol listed it in error.
        let lanes_r: Vec<f64> = ["2:1", "3:2", "4:3", "5:4"]
            .iter()
            .map(|n| rl::resonance_radius(rl::resonances().iter().find(|x| x.name == *n).unwrap(), 1.0, q_))
            .collect();
        let tr_ref = &smp.tracers[..n_ref];
        let _ = writeln!(md, "\n| Series | Epoch | p99 Δa/a | p99.9 Δa/a | max Δa/a | p99 Δe | p50 Δλ | p99 Δλ | max Δλ | ē 3:2 | ē 4:3 | ē ctl | ē 2:1 | A6 vs ref | A6 vs WH16 | Jac med (S) | Jac p99 (S) | bin chg (S) | Δdepth 3:2 (pp) |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|---:|---:|---:|---:|");
        let mut series_list: Vec<String> = all.iter().map(|x| x.0.clone()).collect();
        series_list.push("Radau".into());
        for name in &series_list {
            let ser: Option<Vec<Vec<St>>> = if name == "Radau" { None } else { Some(get(name)) };
            for (k, e) in smp.epochs.iter().enumerate() {
                let st: Vec<St> = match &ser {
                    Some(s) => s[k].clone(),
                    None => refs[k].clone(),
                };
                let st_ref: Vec<St> = st[..n_ref].to_vec();
                let p = per_tracer(&st_ref, &refs[k], &r0n[..n_ref]);
                let be = |b: &str| (band_mean_e(&st_ref, tr_ref, b) / band_mean_e(&refs[k], tr_ref, b) - 1.0).abs();
                let a6 = |other: &[St]| -> bool {
                    let bands_ok = ["3:2", "4:3", "control"].iter().all(|b| a6_close(band_mean_e(&st_ref, tr_ref, b), band_mean_e(other, tr_ref, b)));
                    let idx: Vec<usize> = (0..n_ref).filter(|&i| tr_ref[i].band != "2:1").collect();
                    let da: Vec<f64> = idx.iter().map(|&i| ((el(&st_ref[i]).a - el(&other[i]).a) / el(&other[i]).a).abs()).collect();
                    bands_ok && q(&da, 0.99) < 1e-4
                };
                let a6r = a6(&refs[k]);
                let a6w = a6(&wh16[k][..n_ref]);
                // S-level metrics (not for Radau, which covers only 304).
                let (jm, jp, bc, prms, lanes) = if name == "Radau" {
                    (f64::NAN, f64::NAN, f64::NAN, f64::NAN, vec![(f64::NAN, f64::NAN); 4])
                } else {
                    let j = jacobi_rel(&smp.moon, e.t, &st, &c0);
                    let cm = counts_r(&st);
                    let cr = counts_r(&full64[k]);
                    let chg = st.iter().zip(&full64[k]).filter(|(x, y)| rl::bin_of(x.0.norm()) != rl::bin_of(y.0.norm())).count() as f64 / s_size as f64;
                    let rms = ((0..rl::BINS).map(|b| ((cm[b] as f64 - cr[b] as f64) / (off[b].max(1) as f64)).powi(2)).sum::<f64>() / rl::BINS as f64).sqrt();
                    let lanes: Vec<(f64, f64)> = lanes_r
                        .iter()
                        .map(|&rad| {
                            if rl::bin_of(rad).is_none() {
                                return (f64::NAN, f64::NAN);
                            }
                            let (cmb, dm) = lane_cd(&cm, &off, rad);
                            let (crb, dr) = lane_cd(&cr, &off, rad);
                            (cmb as f64 - crb as f64, 100.0 * (dm - dr))
                        })
                        .collect();
                    (q(&j, 0.5), q(&j, 0.99), chg, rms, lanes)
                };
                let _ = writeln!(
                    md,
                    "| {name} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                    e.periods,
                    fmt(q(&p.da, 0.99)),
                    fmt(q(&p.da, 0.999)),
                    fmt(q(&p.da, 1.0)),
                    fmt(q(&p.de, 0.99)),
                    fmt(q(&p.dl, 0.5)),
                    fmt(q(&p.dl, 0.99)),
                    fmt(q(&p.dl, 1.0)),
                    fmt(be("3:2")),
                    fmt(be("4:3")),
                    fmt(be("control")),
                    fmt(be("2:1")),
                    if a6r { "pass" } else { "FAIL" },
                    if a6w { "pass" } else { "FAIL" },
                    fmt(jm),
                    fmt(jp),
                    fmt(bc),
                    if lanes[1].1.is_nan() { "–".into() } else { format!("{:+.2}", lanes[1].1) }
                );
                let _ = writeln!(
                    csv,
                    "{seed},ref,{name},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                    e.periods,
                    q(&p.da, 0.5),
                    q(&p.da, 0.99),
                    q(&p.da, 0.999),
                    q(&p.da, 1.0),
                    q(&p.de, 0.99),
                    q(&p.de, 1.0),
                    q(&p.dl, 0.5),
                    q(&p.dl, 0.99),
                    q(&p.dl, 1.0),
                    q(&p.dr, 0.99),
                    be("3:2"),
                    be("4:3"),
                    be("control"),
                    be("2:1"),
                    a6r,
                    a6w,
                    jm,
                    jp,
                    bc,
                    prms,
                    lanes[0].0,
                    lanes[0].1,
                    lanes[1].0,
                    lanes[1].1,
                    lanes[2].0,
                    lanes[2].1,
                    lanes[3].0,
                    lanes[3].1
                );
            }
        }
        // S-level error against FULL64 (all 32,768 tracers).
        let _ = writeln!(md, "\nAgainst FULL64 on all {s_size} S tracers:\n\n| Series | Epoch | p99 Δa/a | max Δa/a | p99 Δλ | max Δλ | p99 Δe |\n|---|---:|---:|---:|---:|---:|---:|");
        for (name, st) in &all {
            for (k, e) in smp.epochs.iter().enumerate() {
                let p = per_tracer(&st[k], &full64[k], &r0n);
                let _ = writeln!(md, "| {name} | {} | {} | {} | {} | {} | {} |", e.periods, fmt(q(&p.da, 0.99)), fmt(q(&p.da, 1.0)), fmt(q(&p.dl, 0.99)), fmt(q(&p.dl, 1.0)), fmt(q(&p.de, 0.99)));
                let _ = writeln!(csv, "{seed},S,{name},{},{},{},{},{},{},{},{},{},{},{},,,,,,,,,,,,,,,,,,", e.periods, q(&p.da, 0.5), q(&p.da, 0.99), q(&p.da, 0.999), q(&p.da, 1.0), q(&p.de, 0.99), q(&p.de, 1.0), q(&p.dl, 0.5), q(&p.dl, 0.99), q(&p.dl, 1.0), q(&p.dr, 0.99));
            }
        }
        // A8 ratio rule per series.
        let _ = writeln!(md, "\nA8 on S (median and p99 at every epoch; ratio = median at 8000 / median at 1000.37; CPU clause median < 1e-8):\n\n| Series | max median | max p99 | ratio | median < 1e-8 at all epochs |\n|---|---:|---:|---:|---|");
        for (name, st) in &all {
            let meds: Vec<f64> = smp.epochs.iter().enumerate().map(|(k, e)| q(&jacobi_rel(&smp.moon, e.t, &st[k], &c0), 0.5)).collect();
            let p99s: Vec<f64> = smp.epochs.iter().enumerate().map(|(k, e)| q(&jacobi_rel(&smp.moon, e.t, &st[k], &c0), 0.99)).collect();
            let mx = meds.iter().cloned().fold(0.0, f64::max);
            let _ = writeln!(md, "| {name} | {} | {} | {:.2} | {} |", fmt(mx), fmt(p99s.iter().cloned().fold(0.0, f64::max)), meds[4] / meds[1], if mx < 1e-8 { "yes" } else { "no" });
            let _ = writeln!(csv, "{seed},A8,{name},,{},{},{},,,,,,,,,,,,,,,,,,,,,,,,,", mx, p99s.iter().cloned().fold(0.0, f64::max), meds[4] / meds[1]);
        }
        md.push('\n');
        save(&a.out, &format!("main-{seed}.md"), &md);
        save(&a.out, "main.csv", &csv);
        save(&a.out, "main-costs.csv", &costs);
        md = header("EXP-038 main suite (continued)", a);
    }
}

/// polar_init survival (requirement 4).
fn polar(a: &Args) {
    let mut md = header("EXP-038 polar_init survival", a);
    let mut csv = String::from("seed,variant,angle,rt_dr_p99,rt_dr_max,rt_dv_p99,rt_dv_max,da_rms,da_max,dn_rep_rms,dn_rep_max,dn_corr_rms\n");
    md.push_str("Variants: P0 = production `polar_init` of the physical state (t = 0). Pb = `polar_init` of the corrected mapping state x₀ = P⁻¹C(real₀) at t = −Δt/2 (relative to the corrected state). Pc = production r₀, v_c, h and clock rate from the physical orbit, clock origin turn(θ₀ − h/2), and the corrected state encoded in the residuals (relative to the original orbit). Reconstruction uses the f32 values in f64 arithmetic; \"32-bit\" uses the full clock, \"kernel\" the 24-bit `turn_angle` truncation. Δn_rep is the GPU's effective mean-motion error relative to the intended state's osculating n: per step ω = rate·2π/2³² + h_f32 (ia^{3/2} − 1), ia from the f32 residuals. Δn_corr is the correction itself: n(C(real₀))/n(real₀) − 1 at t = 0.\n\n| Seed | Variant | Angle | p99 |Δr|/r₀ | max |Δr|/r₀ | p99 |Δv|/v_c | RMS δa/a | max δa/a | RMS Δn_rep | max Δn_rep | RMS Δn_corr |\n|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|\n");
    for &seed in &a.seeds {
        let smp = sample(seed, true);
        let n = S_SIZE;
        let dt = smp.dt16;
        // Corrected mapping states.
        let mut ens = Ens::new(smp.gm_c, Some(smp.moon), smp.r0.clone(), smp.v0.clone(), dt);
        ens.apply_closed(&corrector(CORR, 1.0));
        let (cr, cv) = (ens.r.clone(), ens.v.clone());
        for op in inverse(&p_half()) {
            ens.apply(op);
        }
        let (xa, va) = (ens.r.clone(), ens.v.clone());
        let mut wh = WhTracers::new(&smp.full.state, &smp.full.force, dt).unwrap();
        let mk = |wh: &mut WhTracers, r: &[Vec3], v: &[Vec3]| {
            wh.r = r.to_vec();
            wh.v = v.to_vec();
            cosmos_gpu::wh::polar_init(wh, dt).unwrap()
        };
        let p0 = mk(&mut wh, &smp.r0[..n], &smp.v0[..n]);
        let pb = mk(&mut wh, &xa, &va);
        // Pc: production parameters, corrected residuals.
        let mut pc = p0.clone();
        for i in 0..n {
            let r0 = smp.r0[i].norm();
            let vc = (smp.gm_c / r0).sqrt();
            let h = dt * vc / r0;
            let th0 = smp.r0[i].y.atan2(smp.r0[i].x);
            let turn0 = cosmos_gpu::wh::turn(th0 - 0.5 * h);
            let x = xa[i];
            let v = va[i];
            let rn = x.norm();
            let ang = x.y.atan2(x.x);
            let phi = wrap(ang - turn0 as f64 * std::f64::consts::TAU / 4294967296.0);
            pc.0[4 * i] = (rn / r0 - 1.0) as f32;
            pc.0[4 * i + 1] = (x.dot(v) / (rn * vc)) as f32;
            pc.0[4 * i + 2] = ((x.x * v.y - x.y * v.x) / (rn * vc) - 1.0) as f32;
            pc.0[4 * i + 3] = phi as f32;
            pc.2[2 * i] = turn0;
        }
        let dn_corr: Vec<f64> = (0..n)
            .map(|i| {
                let a1 = oel(1.0, v3(cr[i]), v3(cv[i])).a;
                let a0 = oel(1.0, v3(smp.r0[i]), v3(smp.v0[i])).a;
                (a0 / a1).powf(1.5) - 1.0
            })
            .collect();
        let rms = |v: &[f64]| (v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64).sqrt();
        let mx = |v: &[f64]| v.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        for (label, pi, xr, vr) in [("P0", &p0, &smp.r0[..n], &smp.v0[..n]), ("Pb", &pb, &xa[..], &va[..]), ("Pc", &pc, &xa[..], &va[..])] {
            let (st, pa, cl) = pi;
            for kernel_angle in [false, true] {
                let mut dr = Vec::new();
                let mut dv = Vec::new();
                let mut da = Vec::new();
                let mut dn = Vec::new();
                for i in 0..n {
                    let (r0f, vcf, hf) = (pa[4 * i] as f64, pa[4 * i + 1] as f64, pa[4 * i + 2] as f64);
                    let (d_r, u, w, ph) = (st[4 * i] as f64, st[4 * i + 1] as f64, st[4 * i + 2] as f64, st[4 * i + 3] as f64);
                    let (turn0, rate) = (cl[2 * i], cl[2 * i + 1]);
                    let clock = if kernel_angle {
                        let shifted = turn0.wrapping_add(2147483648u32) >> 8;
                        shifted as f64 * std::f64::consts::TAU / 16_777_216.0 - std::f64::consts::PI
                    } else {
                        turn0 as f64 * std::f64::consts::TAU / 4294967296.0
                    };
                    let th = clock + ph;
                    let (s, c) = th.sin_cos();
                    let rr = r0f * (1.0 + d_r);
                    let x = Vec3::new(rr * c, rr * s, 0.0);
                    let v = Vec3::new(vcf * (u * c - (1.0 + w) * s), vcf * (u * s + (1.0 + w) * c), 0.0);
                    let rn = xr[i].norm();
                    dr.push((x - xr[i]).norm() / rn);
                    dv.push((v - vr[i]).norm() / (smp.gm_c / rn).sqrt());
                    let ai = oel(1.0, v3(xr[i]), v3(vr[i])).a;
                    let ar = oel(1.0, v3(x), v3(v)).a;
                    da.push((ar - ai) / ai);
                    let ia = 1.0 + (-2.0 * d_r / (1.0 + d_r) - (2.0 * w + w * w + u * u));
                    let omega = rate as f64 * std::f64::consts::TAU / 4294967296.0 + hf * (ia.powf(1.5) - 1.0);
                    let n_int = ai.powf(-1.5);
                    dn.push(omega / dt / n_int - 1.0);
                }
                let ang = if kernel_angle { "kernel" } else { "32-bit" };
                let _ = writeln!(md, "| {seed} | {label} | {ang} | {} | {} | {} | {} | {} | {} | {} | {} |", fmt(q(&dr, 0.99)), fmt(q(&dr, 1.0)), fmt(q(&dv, 0.99)), fmt(rms(&da)), fmt(mx(&da)), fmt(rms(&dn)), fmt(mx(&dn)), fmt(rms(&dn_corr)));
                let _ = writeln!(csv, "{seed},{label},{ang},{},{},{},{},{},{},{},{},{}", q(&dr, 0.99), q(&dr, 1.0), q(&dv, 0.99), q(&dv, 1.0), rms(&da), mx(&da), rms(&dn), mx(&dn), rms(&dn_corr));
            }
        }
        eprintln!("polar seed {seed} done");
    }
    save(&a.out, "polar.md", &md);
    save(&a.out, "polar.csv", &csv);
}

/// Scheduled, repeated edits and the zero-moon control (requirement 6).
fn edits(a: &Args) {
    let mut md = header("EXP-038 edits and zero-moon control", a);
    let mut csv = String::from("seed,series,mode,check,da_p99,de_p99,dl_p50,dl_p99,dl_max,dr_p99\n");
    let t0 = moon_period();
    let checks: Vec<f64> = EDIT_CHECKS.iter().map(|p| p * t0).collect();
    let sched: Vec<(f64, f64)> = EDITS.iter().map(|&(p, g)| (p * t0, g)).collect();
    for &seed in &a.seeds {
        let smp = sample(seed, false);
        let n = smp.n_ref;
        let r0n: Vec<f64> = smp.r0.iter().map(|x| x.norm()).collect();
        let cases = [
            (Cfg { name: "WH16", spp: 16, kind: Kind::Wh }, EditMode::Naive),
            (Cfg { name: "16-A", spp: 16, kind: Kind::InA }, EditMode::Naive),
            (Cfg { name: "16-A", spp: 16, kind: Kind::InA }, EditMode::Remap),
            (Cfg { name: "IN16-B", spp: 16, kind: Kind::InB }, EditMode::Naive),
            (Cfg { name: "12-A", spp: 12, kind: Kind::InA }, EditMode::Remap),
        ];
        let mut refcache: Vec<(Vec<f64>, Vec<Vec<St>>)> = Vec::new();
        let _ = writeln!(md, "## Seed {seed}, {n} tracers\n\nSchedule (moon periods → G·m): 500 → 4e-5, 1000.37 → 0, 1500 → 1e-5. Each method applies an edit at its first boundary (naive) or synchronisation point (remap) at or after the scheduled time; the Radau reference applies it at that realised time.\n\n| Series | Mode | Edit costs (thread-s) | Jump p99 |Δr|/r₀ per edit | Check | p99 Δa/a | p99 Δe | p50 Δλ | p99 Δλ | max Δλ |\n|---|---|---:|---|---:|---:|---:|---:|---:|---:|");
        for (cfg, mode) in cases {
            let mut spec = spec_for(&smp, n, cfg, &checks);
            spec.edits = &sched;
            spec.mode = mode;
            let o = run(&spec, a.threads);
            let key = o.edit_times.clone();
            let refs = if let Some(x) = refcache.iter().find(|x| x.0 == key) {
                x.1.clone()
            } else {
                let gms: Vec<f64> = sched.iter().map(|x| x.1).collect();
                let r = reference_edits(smp.gm_c, smp.moon, &smp.r0[..n], &smp.v0[..n], &key, &gms, &checks, a.threads);
                refcache.push((key.clone(), r.clone()));
                r
            };
            let jumps: Vec<String> = o.jumps.iter().map(|j| fmt(q(j, 0.99))).collect();
            for (label, st) in series(&cfg, &o) {
                for (k, &ck) in EDIT_CHECKS.iter().enumerate() {
                    let p = per_tracer(&st[k], &refs[k], &r0n[..n]);
                    let _ = writeln!(md, "| {label} | {mode:?} | {:.3} | {} | {ck} | {} | {} | {} | {} | {} |", o.t_edit, jumps.join(" / "), fmt(q(&p.da, 0.99)), fmt(q(&p.de, 0.99)), fmt(q(&p.dl, 0.5)), fmt(q(&p.dl, 0.99)), fmt(q(&p.dl, 1.0)));
                    let _ = writeln!(csv, "{seed},{label},{mode:?},{ck},{},{},{},{},{},{}", q(&p.da, 0.99), q(&p.de, 0.99), q(&p.dl, 0.5), q(&p.dl, 0.99), q(&p.dl, 1.0), q(&p.dr, 0.99));
                }
            }
            eprintln!("edits {seed} {} {mode:?} done; realised {:?}", cfg.name, o.edit_times.iter().map(|t| t / t0).collect::<Vec<_>>());
        }
        // Zero-moon control: moon G·m = 0 from t = 0, compared with exact Kepler.
        let moon0 = smp.moon.with_secondary_gm(0.0, 0.0).unwrap();
        let kep: Vec<KeplerOrbit> = (0..n).map(|i| KeplerOrbit::from_state(smp.gm_c, smp.r0[i], smp.v0[i]).unwrap()).collect();
        let _ = writeln!(md, "\nZero-moon control (G·m = 0 from t = 0) against the exact Kepler orbit, max |Δr|/r₀ over tracers:\n\n| Series | 250 | 2000 |\n|---|---:|---:|");
        for cfg in [
            Cfg { name: "WH16", spp: 16, kind: Kind::Wh },
            Cfg { name: "16-A", spp: 16, kind: Kind::InA },
            Cfg { name: "IN16-B", spp: 16, kind: Kind::InB },
            Cfg { name: "12-A", spp: 12, kind: Kind::InA },
        ] {
            let mut spec = spec_for(&smp, n, cfg, &checks);
            spec.moon = moon0;
            let o = run(&spec, a.threads);
            for (label, st) in series(&cfg, &o) {
                let err = |k: usize| -> f64 { (0..n).map(|i| (st[k][i].0 - kep[i].state(checks[k]).unwrap().0).norm() / r0n[i]).fold(0.0, f64::max) };
                let _ = writeln!(md, "| {label} | {} | {} |", fmt(err(0)), fmt(err(4)));
                let _ = writeln!(csv, "{seed},{label},zero-moon,2000,{},,,,,", err(4));
            }
        }
        md.push('\n');
    }
    save(&a.out, "edits.md", &md);
    save(&a.out, "edits.csv", &csv);
}

/// Radial scan for step-size resonances (requirement 9).
fn scan(a: &Args) {
    let mut md = header("EXP-038 radial scan for timestep-induced resonances", a);
    let base = sample(SEEDS[0], false);
    let n = SCAN_N;
    let gold = std::f64::consts::PI * (3.0 - 5f64.sqrt());
    let mut r0 = Vec::with_capacity(n);
    let mut v0 = Vec::with_capacity(n);
    for i in 0..n {
        let r = 0.55 + 0.30 * (i as f64 + 0.5) / n as f64;
        let th = i as f64 * gold;
        let (s, c) = th.sin_cos();
        let vc = (base.gm_c / r).sqrt();
        r0.push(Vec3::new(r * c, r * s, 0.0));
        v0.push(Vec3::new(-vc * s, vc * c, 0.0));
    }
    let times: Vec<f64> = base.epochs.iter().map(|e| e.t).collect();
    let mut runs: Vec<(String, Vec<Vec<St>>)> = Vec::new();
    for cfg in [
        Cfg { name: "WH16", spp: 16, kind: Kind::Wh },
        Cfg { name: "16-A", spp: 16, kind: Kind::InA },
        Cfg { name: "12-A", spp: 12, kind: Kind::InA },
        Cfg { name: "WH12", spp: 12, kind: Kind::Wh },
        Cfg { name: "8-A", spp: 8, kind: Kind::InA },
        Cfg { name: "64-A", spp: 64, kind: Kind::InA },
    ] {
        let spec = RunSpec {
            gm_c: base.gm_c,
            moon: base.moon,
            r0: &r0,
            v0: &v0,
            period: base.full.period,
            dt16: base.dt16,
            cfg,
            times: &times,
            edits: &[],
            mode: EditMode::Naive,
        };
        let o = run(&spec, a.threads);
        runs.extend(series(&cfg, &o));
        eprintln!("scan {} done", cfg.name);
    }
    let refr = runs.iter().find(|x| x.0 == "FULL64").unwrap().1.clone();
    let r0n: Vec<f64> = r0.iter().map(|x| x.norm()).collect();
    // Predicted step-alias radii: (j n − m n_m) Δt = 2πk, |j − m| ≤ 2, j ≤ 25.
    let n_m = ((1.0 + RING_MOON_MASS) / 1.0f64).sqrt();
    for spp in [8u64, 12, 16] {
        let dt = base.full.period / spp as f64;
        let mut rad = Vec::new();
        for j in 1..=25i64 {
            for m in (j - 2).max(0)..=(j + 2) {
                for k in -60i64..=60 {
                    if k == 0 {
                        continue;
                    }
                    let nn = (std::f64::consts::TAU * k as f64 / dt + m as f64 * n_m) / j as f64;
                    if nn > 0.0 {
                        let r = nn.powf(-2.0 / 3.0);
                        if (0.55..=0.85).contains(&r) {
                            rad.push(format!("{r:.4} (j={j}, m={m}, k={k})"));
                        }
                    }
                }
            }
        }
        rad.sort();
        let _ = writeln!(md, "Predicted alias radii at {spp} spp: {}\n", if rad.is_empty() { "none".into() } else { rad.join(", ") });
    }
    // Error profile in 60 radial bins at 2000 and 8000.29.
    let nb = 60;
    let mut csv = String::from("series,epoch,bin_lo,da_med,da_p99,dl_med,dl_p99\n");
    for &k in &[2usize, 5] {
        let _ = writeln!(md, "### Epoch {} periods: per-bin p99 |Δa|/a and median |Δλ| against FULL64\n", base.epochs[k].periods);
        let names: Vec<String> = runs.iter().map(|x| x.0.clone()).filter(|x| x != "FULL64").collect();
        let _ = writeln!(md, "| r₀ bin | {} |\n|---|{}", names.iter().map(|n| format!("{n} Δa p99 | {n} Δλ med")).collect::<Vec<_>>().join(" | "), "---:|".repeat(2 * names.len()));
        let mut flags = Vec::new();
        let mut table: Vec<Vec<(f64, f64)>> = Vec::new();
        for name in &names {
            let st = &runs.iter().find(|x| &x.0 == name).unwrap().1[k];
            let p = per_tracer(st, &refr[k], &r0n);
            let mut col = Vec::new();
            for b in 0..nb {
                let lo = 0.55 + 0.30 * b as f64 / nb as f64;
                let idx: Vec<usize> = (0..n).filter(|&i| ((r0n[i] - 0.55) / 0.30 * nb as f64) as usize == b).collect();
                let da: Vec<f64> = idx.iter().map(|&i| p.da[i]).collect();
                let dl: Vec<f64> = idx.iter().map(|&i| p.dl[i]).collect();
                col.push((q(&da, 0.99), q(&dl, 0.5)));
                let _ = writeln!(csv, "{name},{},{lo:.3},{},{},{},{}", base.epochs[k].periods, q(&da, 0.5), q(&da, 0.99), q(&dl, 0.5), q(&dl, 0.99));
            }
            // Localised excess: a bin over 5× the median of its ±5 neighbours.
            for b in 0..nb {
                let neigh: Vec<f64> = (b.saturating_sub(5)..(b + 6).min(nb)).filter(|&x| x != b).map(|x| col[x].0).collect();
                let m = q(&neigh, 0.5);
                if col[b].0 > 5.0 * m {
                    flags.push(format!("{name} r₀ {:.3}–{:.3}: {:.1}×", 0.55 + 0.005 * b as f64, 0.555 + 0.005 * b as f64, col[b].0 / m));
                }
            }
            table.push(col);
        }
        for b in 0..nb {
            let _ = writeln!(md, "| {:.3} | {} |", 0.55 + 0.005 * b as f64, table.iter().map(|c| format!("{} | {}", fmt(c[b].0), fmt(c[b].1))).collect::<Vec<_>>().join(" | "));
        }
        let _ = writeln!(md, "\nLocalised excesses (bin p99 |Δa|/a > 5× the median of its ±5 neighbours): {}\n", if flags.is_empty() { "none".into() } else { flags.join("; ") });
    }
    save(&a.out, "scan.md", &md);
    save(&a.out, "scan.csv", &csv);
}

/// Cost breakdown (requirement 8): single thread, 4096 tracers, 3 repeats.
fn costs(a: &Args) {
    let mut md = header("EXP-038 cost breakdown", a);
    let smp = sample(SEEDS[0], true);
    let n = 4096;
    let periods = 100.0;
    let times = [periods * moon_period()];
    md.push_str("Single thread, 4096 tracers of S (seed 20261217), 100 moon periods, one output at the end, three repeats (minimum reported). Times are per tracer.\n\n| Config | init µs | integration µs per moon period | output µs | hop µs | GPU-weighted init (steps) | GPU-weighted per period | GPU-weighted per output |\n|---|---:|---:|---:|---:|---:|---:|---:|\n");
    let steps_per_period = |spp: u64| moon_period() * spp as f64 / smp.full.period;
    let w = |seq: &[Op]| {
        let (d, k) = op_counts(seq);
        W_D * d as f64 + W_K * k as f64
    };
    let mut init_c = corrector(CORR, 1.0);
    init_c.extend(inverse(&p_half()));
    let mut out_c = p_half().to_vec();
    out_c.extend(corrector(CORR, -1.0));
    let mut rows = Vec::new();
    for cfg in main_cfgs() {
        let mut best = [f64::INFINITY; 4];
        for _ in 0..3 {
            let o = run(&spec_for(&smp, n, cfg, &times), 1);
            let v = [o.t_init, o.t_int / periods, o.t_out, o.t_hop];
            for (b, x) in best.iter_mut().zip(v) {
                *b = b.min(x * 1e6 / n as f64);
            }
        }
        let (gi, go) = match cfg.kind {
            Kind::Wh => (0.0, 0.0),
            Kind::InA => (w(&init_c), w(&out_c)),
            Kind::InB => (w(&corrector(CORR, 1.0)) + 1.0, 0.0),
            Kind::Dkd => (w(&corrector(CORR, 1.0)), 0.0),
        };
        let gp = steps_per_period(cfg.spp);
        let _ = writeln!(md, "| {} | {:.2} | {:.2} | {:.2} | {:.2} | {gi:.2} | {gp:.1} | {go:.2} |", cfg.name, best[0], best[1], best[2], best[3]);
        rows.push((cfg, best, gi, gp, go));
    }
    // Break-even horizons against WH16.
    let wh = rows.iter().find(|r| r.0.name == "WH16").unwrap();
    md.push_str("\nBreak-even horizon against WH16 (moon periods until the initialisation overhead is repaid by cheaper steps; ∞ if the config costs more per period):\n\n| Config | CPU measured | GPU-weighted |\n|---|---:|---:|\n");
    for r in &rows {
        let be = |init: f64, per: f64, init0: f64, per0: f64| if per < per0 { (init - init0) / (per0 - per) } else { f64::INFINITY };
        let _ = writeln!(md, "| {} | {:.2} | {:.2} |", r.0.name, be(r.1[0], r.1[1], wh.1[0], wh.1[1]), be(r.2, r.3, wh.2, wh.3));
    }
    let (d, k) = op_counts(&init_c);
    let (d2, k2) = op_counts(&out_c);
    let _ = writeln!(md, "\nOperator counts: input transform C₅ then P⁻¹ = {d} drifts + {k} kicks; FULL output P then C₅⁻¹ = {d2} drifts + {k2} kicks; remap at an edit = P, C₅⁻¹, C₅, P⁻¹ (unmergeable across the edit).");
    save(&a.out, "costs.md", &md);
}

/// Verification of conventions (requirement 3).
fn verify(a: &Args) {
    let mut md = header("EXP-038 verification of conventions", a);
    let smp = sample(SEEDS[0], false);
    let n = smp.n_ref;
    // V8: sample rule reproduces EXP-035's lane::setup.
    let l = lane::setup();
    let same = l.tracers.iter().map(|t| t.slot).collect::<Vec<_>>() == smp.tracers.iter().map(|t| t.slot).collect::<Vec<_>>()
        && l.epochs.iter().zip(&smp.epochs).all(|(x, y)| x.t == y.t);
    let _ = writeln!(md, "V8 sample and epochs equal EXP-035 lane::setup for seed 20261217: {}", if same { "yes" } else { "NO" });
    // V1: KDK replica equals WhTracers bit for bit over 2000 steps.
    let mut sc = smp.full.clone();
    let t = &smp.full.state.tracers;
    let slots: Vec<usize> = smp.tracers.iter().map(|x| x.slot).collect();
    sc.state.tracers.id = slots.iter().map(|&i| t.id[i]).collect();
    sc.state.tracers.pos = slots.iter().map(|&i| t.pos[i]).collect();
    sc.state.tracers.vel = slots.iter().map(|&i| t.vel[i]).collect();
    let mut wh = WhTracers::new(&sc.state, &sc.force, smp.dt16).unwrap();
    for _ in 0..2000 {
        wh.step();
    }
    let mut ens = Ens::new(smp.gm_c, Some(smp.moon), smp.r0.clone(), smp.v0.clone(), smp.dt16);
    let kdk = Scheme::Kdk.step();
    for _ in 0..2000 {
        ens.step(&kdk);
    }
    let _ = writeln!(md, "V1 production KDK replica equals cosmos-reference WhTracers after 2000 steps: {}", if ens.r == wh.r && ens.v == wh.v { "bitwise" } else { "DIFFERENT" });
    // V2: shifted ephemeris via the TwoBody epoch equals evaluation at (k − ½)Δt.
    let mut shifted = smp.moon;
    shifted.epoch += 0.5 * smp.dt16;
    let mut dmax = 0.0f64;
    for k in 0..200_000u64 {
        let a1 = shifted.relative(k as f64 * smp.dt16).unwrap();
        let a2 = smp.moon.relative((k as f64 - 0.5) * smp.dt16).unwrap();
        dmax = dmax.max((a1 - a2).norm());
    }
    let _ = writeln!(md, "V2 ephemeris on the shifted grid (TwoBody epoch + Δt/2 sampled at kΔt against (k − ½)Δt), 200,000 steps: max |Δr_moon| {dmax:.2e}");
    // V3: conjugacy — InA mapping output equals the DKD mapping state.
    let times: Vec<f64> = smp.epochs.iter().take(2).map(|e| e.t).collect();
    let ia = run(&spec_for(&smp, n, Cfg { name: "16-A", spp: 16, kind: Kind::InA }, &times), a.threads);
    let dk = run(&spec_for(&smp, n, Cfg { name: "DKD16", spp: 16, kind: Kind::Dkd }, &times), a.threads);
    let r0n: Vec<f64> = smp.r0.iter().map(|x| x.norm()).collect();
    for k in 0..2 {
        let d = (0..n).map(|i| (ia.main[k][i].0 - dk.main[k][i].0).norm() / r0n[i]).fold(0.0, f64::max);
        let _ = writeln!(md, "V3 production-KDK shifted grid synchronised by P against DKD from C(real₀), epoch {}: max |Δr|/r₀ {d:.2e}", smp.epochs[k].periods);
    }
    // V4: mapping transform round trip.
    let mut e = Ens::new(smp.gm_c, Some(smp.moon), smp.r0.clone(), smp.v0.clone(), smp.dt16);
    e.apply_closed(&corrector(CORR, 1.0));
    let moved = (0..n).map(|i| (e.r[i] - smp.r0[i]).norm() / r0n[i]).fold(0.0, f64::max);
    e.apply_closed(&corrector(CORR, -1.0));
    let back = (0..n).map(|i| (e.r[i] - smp.r0[i]).norm() / r0n[i]).fold(0.0, f64::max);
    let _ = writeln!(md, "V4 C₅ moves positions by up to {moved:.2e} r₀; C₅⁻¹∘C₅ returns within {back:.2e} r₀");
    // V5: copy semantics — outputs do not perturb the trajectory.
    let one = run(&spec_for(&smp, n, Cfg { name: "16-A", spp: 16, kind: Kind::InA }, &times[1..]), a.threads);
    let _ = writeln!(md, "V5 final mapping output with 2 outputs and with 1 output: {}", if one.main[0] == ia.main[1] { "bitwise identical" } else { "DIFFERENT" });
    // V6: InB against InA physical agreement (input-only both).
    let ib = run(&spec_for(&smp, n, Cfg { name: "IN16-B", spp: 16, kind: Kind::InB }, &times), a.threads);
    for k in 0..2 {
        let d: Vec<f64> = (0..n).map(|i| (ib.main[k][i].0 - ia.main[k][i].0).norm() / r0n[i]).collect();
        let _ = writeln!(md, "V6 IN16-B against IN16-A at epoch {}: p99 |Δr|/r₀ {:.2e}, max {:.2e}", smp.epochs[k].periods, q(&d, 0.99), q(&d, 1.0));
    }
    // V7: hop accuracy — hop forward then back.
    let mut r = smp.r0[..n].to_vec();
    let mut v = smp.v0[..n].to_vec();
    hop(smp.gm_c, Some(smp.moon), &mut r, &mut v, 0.0, 0.7 * smp.dt16, smp.dt16);
    hop(smp.gm_c, Some(smp.moon), &mut r, &mut v, 0.7 * smp.dt16, -0.7 * smp.dt16, smp.dt16);
    let d = (0..n).map(|i| (r[i] - smp.r0[i]).norm() / r0n[i]).fold(0.0, f64::max);
    let _ = writeln!(md, "V7 hop (RK4, Δt₁₆/256 sub-steps) forward 0.7Δt₁₆ and back: max |Δr|/r₀ {d:.2e}");
    save(&a.out, "verify.md", &md);
}

/// Development only (seed 7, tiny): the producer runs end to end.
fn smoke(a: &Args) {
    let mut smp = sample(7, false);
    smp.epochs.truncate(1);
    smp.epochs[0] = lane::Epoch { periods: 5.0, step16: 0, t: 5.0 * moon_period() };
    let times = [smp.epochs[0].t];
    let n = 32;
    let mut md = header("EXP-038 smoke (seed 7, 32 tracers, 5 periods; development only)", a);
    let rad = reference(&smp, n, 1e-9, a.threads, 1);
    let refs: Vec<St> = rad.iter().map(|r| (tov(r.samples[0].r), tov(r.samples[0].v))).collect();
    let r0n: Vec<f64> = smp.r0.iter().map(|x| x.norm()).collect();
    for cfg in main_cfgs() {
        let o = run(&spec_for(&smp, n, cfg, &times), a.threads);
        for (label, st) in series(&cfg, &o) {
            let p = per_tracer(&st[0], &refs, &r0n[..n]);
            let _ = writeln!(md, "{label}: p99 Δλ {} p99 Δa/a {}", fmt(q(&p.dl, 0.99)), fmt(q(&p.da, 0.99)));
        }
    }
    save(&a.out, "smoke.md", &md);
}
