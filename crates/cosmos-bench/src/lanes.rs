//! Ring-lane validation runner (docs/validation/ring-lanes-protocol.md).
//!
//! ```text
//! cargo run --release -p cosmos-bench -- lanes
//! ```
//!
//! Writes baselines/phase2b-lanes.json, docs/validation/ring-lanes/results.md
//! and SVG figures next to it. Criteria A1–A9 are evaluated exactly as
//! pre-registered; nothing here adjusts a threshold.
//!
//! The EXP-032 rerun uses the same code with a candidate kernel, separate
//! output paths and an unseen-seed supplement:
//!
//! ```text
//! cosmos-bench lanes --out DIR/phase2b-lanes.json --fig-dir DIR --kernel X-… --unseen 90210417
//! ```

use crate::metadata::{self, Metadata};
use crate::svg::{PALETTE, Plot, Series};
use cosmos_core::Vec3;
use cosmos_core::scenario::{self, RING_MOON_MASS, RING_PLANET_MASS, Scenario};
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::RingSim;
use cosmos_gpu::wh_x::XCfg;
use cosmos_reference::comparison::moon_period;
use cosmos_reference::integrate::Rk4;
use cosmos_reference::lanes::{
    self, BINS, LOCATION_TOL, Lane, bin_center, bin_of, chi2_dof, deficit, elements, find_lanes,
    jacobi, jacobi_planet_centred, radial_counts, resonance_radius, resonances, step_alias_radii,
    surface_density, tails,
};
use cosmos_reference::wh::{TwoBody, WhTracers};
use serde::Serialize;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

pub(crate) const N: usize = 1_000_000;
pub(crate) const SEEDS: [u64; 3] = [20261217, 83001737, 1234567];
/// Snapshot times in base moon periods (protocol).
pub(crate) const SNAPS: [f64; 6] = [500.0, 1000.37, 2000.0, 4000.61, 8000.0, 8000.29];
pub(crate) const MAIN: usize = 4; // index of 8000.0
pub(crate) const STROBE: usize = 5; // index of 8000.29
pub(crate) const RK4_LAST: usize = 2; // RK4 covers snapshots 0..=2
pub(crate) const CHUNK: u64 = 2048;
const SUBSET_BAND: usize = 96;
const SUBSET_CTRL: usize = 64;

#[derive(Serialize, Clone)]
pub struct Snapshot {
    pub t_periods: f64,
    pub step: u64,
    pub counts_r: Vec<u64>,
    pub counts_a: Vec<u64>,
    /// Mean eccentricity per initial-radius bin (same bins as Σ).
    pub mean_e_by_r0: Vec<f64>,
    /// Relative Jacobi drift (median, p99, max); None without a moon.
    pub jacobi: Option<(f64, f64, f64)>,
    pub non_finite: u64,
    #[serde(skip)]
    pub subset: Vec<(Vec3, Vec3)>,
}

#[derive(Serialize, Clone)]
pub struct Run {
    pub id: String,
    pub seed: u64,
    pub steps_per_inner_orbit: u64,
    pub moon_a: Option<f64>,
    pub dt: f64,
    pub wall_s: f64,
    pub initial_counts_r: Vec<u64>,
    pub snapshots: Vec<Snapshot>,
    pub newton_failures: u64,
    pub encounter_tracers: u64,
}

pub(crate) fn subset_slots(r0: &[f64]) -> Vec<(usize, &'static str)> {
    let q = RING_MOON_MASS / RING_PLANET_MASS;
    let res = resonances();
    let at = |n: &str| resonance_radius(res.iter().find(|x| x.name == n).unwrap(), 1.0, q);
    lanes::subset(
        r0,
        &[(at("3:2"), SUBSET_BAND), (at("4:3"), SUBSET_BAND)],
        SUBSET_CTRL,
        1.0,
        q,
        0.01,
    )
}

pub(crate) fn planet_centred_r0(sc: &Scenario) -> Vec<f64> {
    let p = sc.state.massive.pos[0];
    sc.state
        .tracers
        .pos
        .iter()
        .map(|x| (*x - p).norm())
        .collect()
}

pub(crate) fn snap_step(t_periods: f64, dt: f64) -> u64 {
    (t_periods * moon_period() / dt).round() as u64
}

#[allow(clippy::too_many_arguments)]
fn gpu_run(
    ctx: &GpuContext,
    id: &str,
    seed: u64,
    spp: u64,
    moon_a: Option<f64>,
    subset: &[usize],
    kernel: Option<XCfg>,
) -> Run {
    let t0 = Instant::now();
    let sc = scenario::ring_fixture_moon(N, seed, moon_a.is_some(), moon_a.unwrap_or(1.0));
    let dt = sc.period / spp as f64;
    let r0 = planet_centred_r0(&sc);
    let q = RING_MOON_MASS / RING_PLANET_MASS;
    let a_m = moon_a.unwrap_or(1.0);
    // A massless-moon control still needs a RingSim moon; use the moon-off
    // scenario's single body by giving the sim a massless moon at a_m.
    let sim_sc = if moon_a.is_some() {
        sc.clone()
    } else {
        let mut s = scenario::ring_fixture_moon(N, seed, true, a_m);
        // Same tracers; massless moon: kicks vanish exactly.
        s.state.massive.mass[1] = f64::MIN_POSITIVE;
        s
    };
    let hill = a_m * (q / 3.0).cbrt();
    let enc = if moon_a.is_some() { 3.0 * hill } else { 0.0 };
    let mut sim = match kernel {
        Some(c) => RingSim::new_x(ctx, &sim_sc, dt, enc, c),
        None => RingSim::new(ctx, &sim_sc, dt, enc),
    }
    .expect("ring sim");
    if moon_a.is_none() {
        sim.set_moon_gm(0.0).expect("massless moon");
    }
    let tb: TwoBody = sim.two_body;
    // Initial Jacobi constants (exact f64 initial state).
    let p0 = sim_sc.state.massive.pos[0];
    let v0 = sim_sc.state.massive.vel[0];
    let cj0: Vec<f64> = if moon_a.is_some() {
        (0..N)
            .map(|i| {
                jacobi_planet_centred(
                    &tb,
                    0.0,
                    sim_sc.state.tracers.pos[i] - p0,
                    sim_sc.state.tracers.vel[i] - v0,
                )
            })
            .collect()
    } else {
        Vec::new()
    };
    let initial_counts_r = radial_counts(sim_sc.state.tracers.pos.iter().map(|x| *x - p0));
    let mut snaps = Vec::new();
    for &tp in &SNAPS {
        let target = snap_step(tp, dt);
        while sim.step < target {
            sim.advance(&ctx.client, (target - sim.step).min(CHUNK));
        }
        let (pos, vel) = sim.read_outputs(&ctx.client);
        let t = sim.time();
        let mut counts_a = vec![0u64; BINS];
        let mut esum = vec![0.0; BINS];
        let mut ecount = vec![0u64; BINS];
        let mut jrel = Vec::with_capacity(if moon_a.is_some() { N } else { 0 });
        let mut non_finite = 0;
        let to3 = |p: &[f32; 4]| Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64);
        for i in 0..N {
            let (r, v) = (to3(&pos[i]), to3(&vel[i]));
            if !(r.is_finite() && v.is_finite()) {
                non_finite += 1;
                continue;
            }
            let (a, e) = elements(RING_PLANET_MASS, r, v);
            if let Some(b) = bin_of(a) {
                counts_a[b] += 1;
            }
            if let Some(b) = bin_of(r0[i]) {
                esum[b] += e;
                ecount[b] += 1;
            }
            if moon_a.is_some() {
                let cj = jacobi_planet_centred(&tb, t, r, v);
                jrel.push(((cj - cj0[i]) / cj0[i]).abs());
            }
        }
        let counts_r = radial_counts(pos.iter().map(to3));
        let subset_states: Vec<(Vec3, Vec3)> = subset
            .iter()
            .map(|&i| (to3(&pos[i]), to3(&vel[i])))
            .collect();
        snaps.push(Snapshot {
            t_periods: tp,
            step: target,
            counts_r,
            counts_a,
            mean_e_by_r0: esum
                .iter()
                .zip(&ecount)
                .map(|(s, c)| if *c > 0 { s / *c as f64 } else { f64::NAN })
                .collect(),
            jacobi: (!jrel.is_empty()).then(|| tails(&mut jrel)),
            non_finite,
            subset: subset_states,
        });
        eprintln!(
            "  {id}: t = {tp} periods ({:.0} s)",
            t0.elapsed().as_secs_f64()
        );
    }
    let s = sim.summary(&ctx.client);
    Run {
        id: id.into(),
        seed,
        steps_per_inner_orbit: spp,
        moon_a,
        dt,
        wall_s: t0.elapsed().as_secs_f64(),
        initial_counts_r,
        snapshots: snaps,
        newton_failures: s.newton_failures,
        encounter_tracers: s.encounter_tracers,
    }
}

/// Subset scenario (moon on, seed 1, a_m = 1) for the CPU references.
pub(crate) fn subset_scenario(full: &Scenario, slots: &[usize]) -> Scenario {
    let mut s = full.clone();
    let t = &full.state.tracers;
    s.state.tracers.id = slots.iter().map(|&i| t.id[i]).collect();
    s.state.tracers.pos = slots.iter().map(|&i| t.pos[i]).collect();
    s.state.tracers.vel = slots.iter().map(|&i| t.vel[i]).collect();
    s
}

/// Planet-centred subset states and Jacobi drift at each snapshot.
pub(crate) type RefSnaps = Vec<(Vec<(Vec3, Vec3)>, Vec<f64>)>;

pub(crate) fn cpu_wh(sc: &Scenario, dt: f64) -> RefSnaps {
    let mut wh = WhTracers::new(&sc.state, &sc.force, dt).expect("wh");
    let tb = wh.perturber.unwrap();
    let cj0: Vec<f64> = (0..wh.r.len())
        .map(|i| jacobi_planet_centred(&tb, 0.0, wh.r[i], wh.v[i]))
        .collect();
    let mut out = Vec::new();
    for &tp in &SNAPS {
        let target = snap_step(tp, dt);
        while wh.step < target {
            wh.step();
        }
        let t = wh.time();
        let states: Vec<(Vec3, Vec3)> = wh.r.iter().zip(&wh.v).map(|(r, v)| (*r, *v)).collect();
        let j = states
            .iter()
            .zip(&cj0)
            .map(|((r, v), c)| ((jacobi_planet_centred(&tb, t, *r, *v) - c) / c).abs())
            .collect();
        out.push((states, j));
    }
    out
}

pub(crate) fn rk4(sc: &Scenario, dt_wh: f64, refine: u64) -> RefSnaps {
    let dt = dt_wh / refine as f64;
    let mut s = sc.state.clone();
    let mut rk = Rk4::new();
    let omega = WhTracers::new(&sc.state, &sc.force, dt_wh)
        .unwrap()
        .perturber
        .unwrap()
        .orbit
        .n;
    let (gp, gm) = (sc.state.massive.mass[0], sc.state.massive.mass[1]);
    let cj = |s: &cosmos_core::State| -> Vec<f64> {
        let (rp, rm) = (s.massive.pos[0], s.massive.pos[1]);
        s.tracers
            .pos
            .iter()
            .zip(&s.tracers.vel)
            .map(|(r, v)| jacobi(omega, (gp, gm), *r, *v, rp, rm))
            .collect()
    };
    let cj0 = cj(&s);
    let mut out = Vec::new();
    let mut k = 0u64;
    for &tp in &SNAPS[..=RK4_LAST] {
        let target = snap_step(tp, dt_wh) * refine;
        while k < target {
            rk.step(&mut s, &sc.force, dt);
            k += 1;
        }
        let (p, v) = (s.massive.pos[0], s.massive.vel[0]);
        let states = s
            .tracers
            .pos
            .iter()
            .zip(&s.tracers.vel)
            .map(|(r, w)| (*r - p, *w - v))
            .collect();
        let j = cj(&s)
            .iter()
            .zip(&cj0)
            .map(|(c, c0)| ((c - c0) / c0).abs())
            .collect();
        out.push((states, j));
    }
    out
}

/// Serializable copy of [`Lane`] (cosmos-reference has no serde).
#[derive(Serialize, Clone)]
pub struct LaneOut {
    pub r: f64,
    pub z_min: f64,
    pub depth: f64,
    pub bins: usize,
    pub nearest: String,
    pub offset: f64,
}

impl From<&Lane> for LaneOut {
    fn from(l: &Lane) -> Self {
        LaneOut {
            r: l.r,
            z_min: l.z_min,
            depth: l.depth,
            bins: l.bins,
            nearest: l.nearest.into(),
            offset: l.offset,
        }
    }
}

fn outs(v: &[Lane]) -> Vec<LaneOut> {
    v.iter().map(LaneOut::from).collect()
}

#[derive(Serialize)]
pub struct Criterion {
    pub id: String,
    pub pass: bool,
    pub detail: String,
}

fn crit(id: &str, pass: bool, detail: String) -> Criterion {
    Criterion {
        id: id.into(),
        pass,
        detail,
    }
}

#[derive(Serialize)]
pub struct BandStat {
    pub band: String,
    pub t_periods: f64,
    pub gpu: f64,
    pub cpu_wh: f64,
    pub rk4_256: Option<f64>,
    pub rk4_512: Option<f64>,
}

#[derive(Serialize)]
pub struct LanesBaseline {
    pub schema: String,
    pub metadata: Metadata,
    pub adapter: String,
    pub snapshots_periods: Vec<f64>,
    pub moon_period: f64,
    pub step_alias_16: Vec<(f64, u32, u32)>,
    pub claimed_lanes: Vec<LaneOut>,
    pub lanes_by_run: Vec<(String, f64, Vec<LaneOut>)>,
    pub criteria: Vec<Criterion>,
    pub band_means: Vec<BandStat>,
    pub subset_a_rel_p99: Vec<(f64, f64)>,
    pub cpu_jacobi_median: Vec<(f64, f64)>,
    pub rk4_jacobi_median: Vec<(f64, f64, f64)>,
    pub runs: Vec<Run>,
    pub deviations: Vec<String>,
}

fn find(runs: &[Run], id: &str) -> usize {
    runs.iter()
        .position(|r| r.id == id)
        .unwrap_or_else(|| panic!("{id}"))
}

fn lanes_at(on: &Run, off: &Run, k: usize) -> Vec<Lane> {
    let (d, z) = deficit(&on.snapshots[k].counts_r, &off.snapshots[k].counts_r);
    let q = RING_MOON_MASS / RING_PLANET_MASS;
    find_lanes(&d, &z, on.moon_a.unwrap_or(1.0), q)
}

fn depth_sigma(on: &Run, off: &Run, k: usize, r: f64) -> (f64, f64) {
    let b = bin_of(r).unwrap();
    let (a, c) = (
        on.snapshots[k].counts_r[b] as f64,
        off.snapshots[k].counts_r[b] as f64,
    );
    let ratio = a / c;
    (ratio - 1.0, ratio * (1.0 / a + 1.0 / c).sqrt())
}

fn min_z_near(on: &Run, off: &Run, k: usize, r: f64) -> f64 {
    let (_, z) = deficit(&on.snapshots[k].counts_r, &off.snapshots[k].counts_r);
    let b = bin_of(r).unwrap();
    (b.saturating_sub(1)..=(b + 1).min(BINS - 1))
        .map(|i| z[i])
        .fold(f64::INFINITY, f64::min)
}

pub(crate) fn band_mean_e(states: &[(Vec3, Vec3)], idx: &[usize]) -> f64 {
    idx.iter()
        .map(|&i| elements(RING_PLANET_MASS, states[i].0, states[i].1).1)
        .sum::<f64>()
        / idx.len() as f64
}

pub(crate) fn close(a: f64, b: f64, rel: f64, abs: f64) -> bool {
    (a - b).abs() <= (rel * b.abs()).max(abs)
}

pub fn run(out: PathBuf) -> ExitCode {
    run_with(out, Path::new("docs/validation/ring-lanes"), None, None)
}

/// The protocol run with a candidate kernel (`None` = frozen baseline),
/// figures and results.md in `fig_dir`, and optionally an unseen-seed
/// supplement (EXP-032 Part 4) written to `fig_dir/unseen-seed-<seed>.json`.
pub fn run_with(
    out: PathBuf,
    fig_dir: &Path,
    kernel: Option<XCfg>,
    unseen: Option<u64>,
) -> ExitCode {
    let meta = metadata::collect();
    let ctx = match GpuContext::new() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("no GPU: {e}");
            return ExitCode::FAILURE;
        }
    };
    let started = Instant::now();
    // Subset (seed 1, fixed by initial radius) and CPU references in the background.
    let full1 = scenario::ring_fixture(N, SEEDS[0], true);
    let r0_1 = planet_centred_r0(&full1);
    let slots_named = subset_slots(&r0_1);
    let slots: Vec<usize> = slots_named.iter().map(|s| s.0).collect();
    let sub = subset_scenario(&full1, &slots);
    let dt16 = full1.period / 16.0;
    let (s1, s2, s3) = (sub.clone(), sub.clone(), sub.clone());
    let wh_thread = std::thread::spawn(move || cpu_wh(&s1, dt16));
    let rk256 = std::thread::spawn(move || rk4(&s2, dt16, 16));
    let rk512 = std::thread::spawn(move || rk4(&s3, dt16, 32));

    // GPU experiments (G0–G3).
    let mut runs = Vec::new();
    for (i, &seed) in SEEDS.iter().enumerate() {
        let sub_idx: &[usize] = if i == 0 { &slots } else { &[] };
        eprintln!("G1 seed {seed}");
        runs.push(gpu_run(
            &ctx,
            &format!("G1-s{seed}"),
            seed,
            16,
            Some(1.0),
            sub_idx,
            kernel,
        ));
        eprintln!("G0 seed {seed}");
        runs.push(gpu_run(
            &ctx,
            &format!("G0-s{seed}"),
            seed,
            16,
            None,
            &[],
            kernel,
        ));
    }
    for spp in [32, 64] {
        eprintln!("G2 {spp} steps");
        runs.push(gpu_run(
            &ctx,
            &format!("G2-{spp}"),
            SEEDS[0],
            spp,
            Some(1.0),
            &[],
            kernel,
        ));
        runs.push(gpu_run(
            &ctx,
            &format!("G2-{spp}-off"),
            SEEDS[0],
            spp,
            None,
            &[],
            kernel,
        ));
    }
    for a_m in [0.95, 1.08] {
        eprintln!("G3 a_m = {a_m}");
        runs.push(gpu_run(
            &ctx,
            &format!("G3-a{a_m}"),
            SEEDS[0],
            16,
            Some(a_m),
            &[],
            kernel,
        ));
    }
    eprintln!("waiting for CPU references…");
    let cpu = wh_thread.join().expect("cpu wh");
    let r256 = rk256.join().expect("rk4 256");
    let r512 = rk512.join().expect("rk4 512");

    // ---------------------------------------------------------------- criteria
    let q = RING_MOON_MASS / RING_PLANET_MASS;
    let g1 = |s: u64| &runs[find(&runs, &format!("G1-s{s}"))];
    let g0 = |s: u64| &runs[find(&runs, &format!("G0-s{s}"))];
    let claimed = lanes_at(g1(SEEDS[0]), g0(SEEDS[0]), MAIN);
    let mut criteria = Vec::new();
    let mut lanes_by_run = Vec::new();
    for &s in &SEEDS {
        for (k, &t) in SNAPS.iter().enumerate() {
            lanes_by_run.push((format!("G1-s{s}"), t, outs(&lanes_at(g1(s), g0(s), k))));
        }
    }

    // A1: lanes in every seed; controls flat.
    {
        let mut ok = !claimed.is_empty();
        let mut d = String::new();
        for l in &claimed {
            for &s in &SEEDS {
                let found = lanes_at(g1(s), g0(s), MAIN)
                    .into_iter()
                    .find(|x| (x.r - l.r).abs() <= 0.002);
                match found {
                    Some(f) => {
                        let _ =
                            write!(d, "{} r={:.4} seed {s}: z={:.1}; ", l.nearest, f.r, f.z_min);
                    }
                    None => {
                        ok = false;
                        let _ = write!(d, "{} r={:.4} MISSING in seed {s}; ", l.nearest, l.r);
                    }
                }
            }
        }
        for &s in &SEEDS {
            let c = g0(s);
            let (_, z) = deficit(&c.snapshots[MAIN].counts_r, &c.initial_counts_r);
            let zmax = z[lanes::EDGE_GUARD..BINS - lanes::EDGE_GUARD]
                .iter()
                .fold(0.0f64, |m, v| m.max(v.abs()));
            ok &= zmax <= 5.0;
            let _ = write!(d, "control seed {s}: max|z|={zmax:.2}; ");
        }
        criteria.push(crit("A1 statistics", ok, d));
    }
    // A2: locations.
    {
        let ok = !claimed.is_empty() && claimed.iter().all(|l| l.offset.abs() <= LOCATION_TOL);
        let d = claimed
            .iter()
            .map(|l| {
                format!(
                    "r={:.4} → {} offset {:+.4} (z={:.1}, depth {:.1}%)",
                    l.r,
                    l.nearest,
                    l.offset,
                    l.z_min,
                    l.depth * 100.0
                )
            })
            .collect::<Vec<_>>()
            .join("; ");
        criteria.push(crit("A2 location", ok, d));
    }
    // A3: scaling with a_m.
    {
        let mut ok = true;
        let mut d = String::new();
        let base = g0(SEEDS[0]);
        for a_m in [0.95, 1.08] {
            let run = &runs[find(&runs, &format!("G3-a{a_m}"))];
            let found = lanes_at(run, base, MAIN);
            for res in resonances().iter().filter(|r| r.order == 1) {
                let x = resonance_radius(res, a_m, q);
                if !(0.555..=0.845).contains(&x) {
                    continue;
                }
                let hit = found.iter().find(|l| (l.r - x).abs() <= LOCATION_TOL);
                ok &= hit.is_some();
                let _ = write!(
                    d,
                    "a_m={a_m} {} pred {:.4}: {}; ",
                    res.name,
                    x,
                    hit.map(|l| format!("lane {:.4} z={:.1}", l.r, l.z_min))
                        .unwrap_or("NONE".into())
                );
            }
            for l in &claimed {
                let explained = resonances()
                    .iter()
                    .any(|r| (resonance_radius(r, a_m, q) - l.r).abs() <= LOCATION_TOL);
                if !explained {
                    let z = min_z_near(run, base, MAIN, l.r);
                    ok &= z > lanes::LANE_Z;
                    let _ = write!(
                        d,
                        "a_m={a_m} old {} r={:.4}: min z={:.1}; ",
                        l.nearest, l.r, z
                    );
                }
            }
        }
        criteria.push(crit("A3 scaling", ok, d));
    }
    // A4: timestep convergence.
    {
        let mut ok = true;
        let mut d = String::new();
        let (on16, off16) = (g1(SEEDS[0]), g0(SEEDS[0]));
        for spp in [32u64, 64] {
            let on = &runs[find(&runs, &format!("G2-{spp}"))];
            let off = &runs[find(&runs, &format!("G2-{spp}-off"))];
            let found = lanes_at(on, off, MAIN);
            for l in &claimed {
                match found.iter().find(|x| (x.r - l.r).abs() <= 0.002) {
                    Some(f) => {
                        let (d1, s1) = depth_sigma(on16, off16, MAIN, l.r);
                        let (d2, s2) = depth_sigma(on, off, MAIN, l.r);
                        let nsig = (d1 - d2).abs() / (s1 * s1 + s2 * s2).sqrt();
                        ok &= nsig <= 3.0;
                        let _ = write!(
                            d,
                            "{spp} steps {}: r={:.4}, depth {:.1}% vs {:.1}% ({nsig:.1}σ); ",
                            l.nearest,
                            f.r,
                            d2 * 100.0,
                            d1 * 100.0
                        );
                    }
                    None => {
                        ok = false;
                        let _ = write!(d, "{spp} steps {}: MISSING; ", l.nearest);
                    }
                }
            }
        }
        let on64 = &runs[find(&runs, "G2-64")];
        let off64 = &runs[find(&runs, "G2-64-off")];
        let chi = chi2_dof(
            &on16.snapshots[MAIN].counts_r,
            &off16.snapshots[MAIN].counts_r,
            &on64.snapshots[MAIN].counts_r,
            &off64.snapshots[MAIN].counts_r,
        );
        ok &= chi < 2.0;
        let _ = write!(d, "χ²/dof(16 vs 64) = {chi:.2}");
        criteria.push(crit("A4 timestep", ok, d));
    }
    // A5: stroboscopic.
    {
        let (on, off) = (g1(SEEDS[0]), g0(SEEDS[0]));
        let later = lanes_at(on, off, STROBE);
        let mut ok = true;
        let mut d = String::new();
        for l in &claimed {
            match later.iter().find(|x| (x.r - l.r).abs() <= 0.002) {
                Some(f) => {
                    let (d1, s1) = depth_sigma(on, off, MAIN, l.r);
                    let (d2, s2) = depth_sigma(on, off, STROBE, l.r);
                    let nsig = (d1 - d2).abs() / (s1 * s1 + s2 * s2).sqrt();
                    ok &= nsig <= 3.0;
                    let _ = write!(
                        d,
                        "{}: r={:.4} at 8000.29, depth Δ {nsig:.1}σ; ",
                        l.nearest, f.r
                    );
                }
                None => {
                    ok = false;
                    let _ = write!(d, "{}: MISSING at 8000.29; ", l.nearest);
                }
            }
        }
        criteria.push(crit("A5 stroboscopic", ok, d));
    }
    // A6–A8 on the subset.
    let gpu1 = g1(SEEDS[0]);
    let bands = ["3:2", "4:3", "control"];
    let idx_of = |b: &str| -> Vec<usize> {
        slots_named
            .iter()
            .enumerate()
            .filter(|(_, s)| s.1 == b)
            .map(|(i, _)| i)
            .collect()
    };
    let mut band_means = Vec::new();
    let mut a6 = true;
    let mut a7 = true;
    let mut d6 = String::new();
    let mut d7 = String::new();
    for b in bands {
        let idx = idx_of(b);
        for k in 0..SNAPS.len() {
            let g = band_mean_e(&gpu1.snapshots[k].subset, &idx);
            let c = band_mean_e(&cpu[k].0, &idx);
            let (x256, x512) = if k <= RK4_LAST {
                (
                    Some(band_mean_e(&r256[k].0, &idx)),
                    Some(band_mean_e(&r512[k].0, &idx)),
                )
            } else {
                (None, None)
            };
            if !close(g, c, 0.05, 2e-5) {
                a6 = false;
                let _ = write!(d6, "{b} t={} gpu {g:.3e} vs cpu {c:.3e}; ", SNAPS[k]);
            }
            if let (Some(p), Some(r)) = (x256, x512) {
                if !close(p, r, 0.01, 0.0) {
                    a7 = false;
                    let _ = write!(d7, "{b} t={} rk256 {p:.4e} vs rk512 {r:.4e}; ", SNAPS[k]);
                }
                for (name, v) in [("gpu", g), ("cpu", c)] {
                    if !close(v, r, 0.05, 2e-5) {
                        a7 = false;
                        let _ = write!(d7, "{b} t={} {name} {v:.3e} vs rk512 {r:.3e}; ", SNAPS[k]);
                    }
                }
            }
            band_means.push(BandStat {
                band: b.into(),
                t_periods: SNAPS[k],
                gpu: g,
                cpu_wh: c,
                rk4_256: x256,
                rk4_512: x512,
            });
        }
    }
    let mut subset_a_rel_p99 = Vec::new();
    for k in 0..SNAPS.len() {
        let mut da: Vec<f64> = (0..slots.len())
            .map(|i| {
                let (ag, _) = elements(
                    RING_PLANET_MASS,
                    gpu1.snapshots[k].subset[i].0,
                    gpu1.snapshots[k].subset[i].1,
                );
                let (ac, _) = elements(RING_PLANET_MASS, cpu[k].0[i].0, cpu[k].0[i].1);
                ((ag - ac) / ac).abs()
            })
            .collect();
        let (_, p99, _) = tails(&mut da);
        if p99 >= 1e-4 {
            a6 = false;
        }
        subset_a_rel_p99.push((SNAPS[k], p99));
    }
    if d6.is_empty() {
        d6 = "band mean e within tolerance at every snapshot".into();
    }
    let _ = write!(
        d6,
        "; per-tracer |Δa|/a p99 max {:.2e}",
        subset_a_rel_p99.iter().map(|x| x.1).fold(0.0, f64::max)
    );
    criteria.push(crit("A6 GPU f32 vs CPU f64 WH", a6, d6));
    if d7.is_empty() {
        d7 = "RK4 refined within 1%; GPU and CPU WH within 5% of RK4-512 at 500, 1000.37, 2000"
            .into();
    }
    criteria.push(crit("A7 RK4 reference", a7, d7));
    // A8 Jacobi.
    {
        let mut ok = true;
        let mut d = String::new();
        for (k, s) in gpu1.snapshots.iter().enumerate() {
            let (m, p, _) = s.jacobi.unwrap();
            ok &= m < 1e-6 && p < 1e-5;
            let _ = write!(d, "t={}: GPU median {m:.1e} p99 {p:.1e}; ", SNAPS[k]);
        }
        let m1 = gpu1.snapshots[1].jacobi.unwrap().0;
        let m8 = gpu1.snapshots[MAIN].jacobi.unwrap().0;
        ok &= m8 <= 2.0 * m1;
        let _ = write!(d, "growth 1000.37→8000: ×{:.2}; ", m8 / m1);
        for (k, c) in cpu.iter().enumerate() {
            let mut v = c.1.clone();
            let (m, _, _) = tails(&mut v);
            ok &= m < 1e-8;
            if k == MAIN {
                let _ = write!(d, "CPU WH median at 8000: {m:.1e}");
            }
        }
        criteria.push(crit("A8 Jacobi", ok, d));
    }
    // A9 eccentricity signature.
    {
        let e = &gpu1.snapshots[MAIN].mean_e_by_r0;
        let mut ok = !claimed.is_empty();
        let mut d = String::new();
        for l in &claimed {
            let res = resonances()
                .into_iter()
                .find(|r| r.name == l.nearest)
                .unwrap();
            let x = resonance_radius(&res, 1.0, q);
            let lo = bin_of(x - 0.01).unwrap_or(0);
            let hi = bin_of(x + 0.01).unwrap_or(BINS - 1);
            let peak = (lo..=hi).max_by(|&a, &b| e[a].total_cmp(&e[b])).unwrap();
            let off = bin_center(peak) - x;
            ok &= off.abs() <= LOCATION_TOL;
            let _ = write!(
                d,
                "{}: e peak {:.2e} at {:.4} (offset {off:+.4}); ",
                l.nearest,
                e[peak],
                bin_center(peak)
            );
        }
        criteria.push(crit("A9 eccentricity", ok, d));
    }

    let cpu_jacobi_median = cpu
        .iter()
        .enumerate()
        .map(|(k, c)| {
            let mut v = c.1.clone();
            (SNAPS[k], tails(&mut v).0)
        })
        .collect();
    let rk4_jacobi_median = (0..=RK4_LAST)
        .map(|k| {
            let (mut a, mut b) = (r256[k].1.clone(), r512[k].1.clone());
            (SNAPS[k], tails(&mut a).0, tails(&mut b).0)
        })
        .collect();

    let b = LanesBaseline {
        schema: "cosmos-bench/phase2b-lanes/v1".into(),
        metadata: meta,
        adapter: ctx.adapter_summary(),
        snapshots_periods: SNAPS.to_vec(),
        moon_period: moon_period(),
        step_alias_16: step_alias_radii(dt16, 1.0, RING_PLANET_MASS, RING_MOON_MASS, 60),
        claimed_lanes: outs(&claimed),
        lanes_by_run,
        criteria,
        band_means,
        subset_a_rel_p99,
        cpu_jacobi_median,
        rk4_jacobi_median,
        runs,
        deviations: vec![
            "Protocol table hand-rounded 7:5 (0.79892 → exact 0.79906) and 7:4 (0.68833 → exact 0.68858); the code uses exact values. Both differences are < 0.0003, a tenth of the 0.003 location tolerance.".into(),
            "Moon-off GPU controls run with a massless moon (G·m = 0) so the same RingSim code path is used; kicks vanish exactly.".into(),
        ],
    };
    let mut b = b;
    if let Some(k) = kernel {
        b.deviations.push(format!(
            "EXP-032 rerun: every GPU run uses the candidate kernel {} (wh_polar_x) instead of the frozen wh_polar.",
            k.label()
        ));
    }
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d).expect("mkdir");
    }
    std::fs::write(&out, serde_json::to_string(&b).expect("json") + "\n").expect("write");
    std::fs::create_dir_all(fig_dir).expect("mkdir");
    figures(&b, fig_dir, &cpu, &r256, &r512, &idx_of);
    let md = results_md(&b);
    std::fs::write(fig_dir.join("results.md"), &md).expect("write md");
    print!("{md}");
    eprintln!(
        "\nWrote {} and {} ({:.0} s)",
        out.display(),
        fig_dir.join("results.md").display(),
        started.elapsed().as_secs_f64()
    );
    if let Some(seed) = unseen {
        // Self-check: the stand-alone A6/A8 evaluation must reproduce the
        // inline criteria on seed 1 before it is applied to the new seed.
        let (c6, c8, ..) = a6_a8(
            &b.runs[find(&b.runs, &format!("G1-s{}", SEEDS[0]))],
            &cpu,
            &slots_named,
        );
        let inline6 = b.criteria.iter().find(|c| c.id.starts_with("A6")).unwrap();
        let inline8 = b.criteria.iter().find(|c| c.id.starts_with("A8")).unwrap();
        assert_eq!(
            (c6.pass, &c6.detail),
            (inline6.pass, &inline6.detail),
            "A6 replica"
        );
        assert_eq!(
            (c8.pass, &c8.detail),
            (inline8.pass, &inline8.detail),
            "A8 replica"
        );
        unseen_supplement(&ctx, kernel, seed, &b.claimed_lanes, fig_dir);
    }
    ExitCode::SUCCESS
}

/// (band, t, GPU mean e, CPU mean e).
type BandMean = (String, f64, f64, f64);

/// A6 and A8 for one G1 run with its subset and CPU WH reference, the same
/// formulas and thresholds as the inline evaluation in [`run_with`].
fn a6_a8(
    gpu1: &Run,
    cpu: &RefSnaps,
    slots_named: &[(usize, &'static str)],
) -> (Criterion, Criterion, Vec<BandMean>, Vec<f64>) {
    let idx_of = |b: &str| -> Vec<usize> {
        slots_named
            .iter()
            .enumerate()
            .filter(|(_, s)| s.1 == b)
            .map(|(i, _)| i)
            .collect()
    };
    let mut a6 = true;
    let mut d6 = String::new();
    let mut bands = Vec::new();
    for b in ["3:2", "4:3", "control"] {
        let idx = idx_of(b);
        for k in 0..SNAPS.len() {
            let g = band_mean_e(&gpu1.snapshots[k].subset, &idx);
            let c = band_mean_e(&cpu[k].0, &idx);
            if !close(g, c, 0.05, 2e-5) {
                a6 = false;
                let _ = write!(d6, "{b} t={} gpu {g:.3e} vs cpu {c:.3e}; ", SNAPS[k]);
            }
            bands.push((b.to_string(), SNAPS[k], g, c));
        }
    }
    let mut ap = Vec::new();
    for k in 0..SNAPS.len() {
        let mut da: Vec<f64> = (0..slots_named.len())
            .map(|i| {
                let (ag, _) = elements(
                    RING_PLANET_MASS,
                    gpu1.snapshots[k].subset[i].0,
                    gpu1.snapshots[k].subset[i].1,
                );
                let (ac, _) = elements(RING_PLANET_MASS, cpu[k].0[i].0, cpu[k].0[i].1);
                ((ag - ac) / ac).abs()
            })
            .collect();
        let (_, p99, _) = tails(&mut da);
        if p99 >= 1e-4 {
            a6 = false;
        }
        ap.push(p99);
    }
    if d6.is_empty() {
        d6 = "band mean e within tolerance at every snapshot".into();
    }
    let _ = write!(
        d6,
        "; per-tracer |Δa|/a p99 max {:.2e}",
        ap.iter().copied().fold(0.0, f64::max)
    );
    let mut ok = true;
    let mut d = String::new();
    for (k, s) in gpu1.snapshots.iter().enumerate() {
        let (m, p, _) = s.jacobi.unwrap();
        ok &= m < 1e-6 && p < 1e-5;
        let _ = write!(d, "t={}: GPU median {m:.1e} p99 {p:.1e}; ", SNAPS[k]);
    }
    let m1 = gpu1.snapshots[1].jacobi.unwrap().0;
    let m8 = gpu1.snapshots[MAIN].jacobi.unwrap().0;
    ok &= m8 <= 2.0 * m1;
    let _ = write!(d, "growth 1000.37→8000: ×{:.2}; ", m8 / m1);
    for (k, c) in cpu.iter().enumerate() {
        let mut v = c.1.clone();
        let (m, _, _) = tails(&mut v);
        ok &= m < 1e-8;
        if k == MAIN {
            let _ = write!(d, "CPU WH median at 8000: {m:.1e}");
        }
    }
    (
        crit("A6 GPU f32 vs CPU f64 WH", a6, d6),
        crit("A8 Jacobi", ok, d),
        bands,
        ap,
    )
}

#[derive(Serialize)]
struct Unseen {
    schema: String,
    seed: u64,
    kernel: String,
    criteria: Vec<Criterion>,
    lanes_at_8000: Vec<LaneOut>,
    band_means: Vec<BandMean>,
    subset_a_rel_p99: Vec<f64>,
    runs: Vec<Run>,
    notes: Vec<String>,
}

/// EXP-032 Part 4: G1/G0 for an unseen seed; A1 (lanes at the claimed
/// radii, flat control) and A6/A8 on that seed's own subset and CPU WH.
fn unseen_supplement(
    ctx: &GpuContext,
    kernel: Option<XCfg>,
    seed: u64,
    claimed: &[LaneOut],
    dir: &Path,
) {
    eprintln!("unseen seed {seed}: CPU WH reference and GPU runs");
    let full = scenario::ring_fixture(N, seed, true);
    let r0 = planet_centred_r0(&full);
    let slots_named = subset_slots(&r0);
    let slots: Vec<usize> = slots_named.iter().map(|s| s.0).collect();
    let sub = subset_scenario(&full, &slots);
    let dt16 = full.period / 16.0;
    let wh = std::thread::spawn(move || cpu_wh(&sub, dt16));
    let on = gpu_run(
        ctx,
        &format!("G1-s{seed}"),
        seed,
        16,
        Some(1.0),
        &slots,
        kernel,
    );
    let off = gpu_run(ctx, &format!("G0-s{seed}"), seed, 16, None, &[], kernel);
    let cpu = wh.join().expect("cpu wh");
    let found = lanes_at(&on, &off, MAIN);
    let mut ok = !claimed.is_empty();
    let mut d = String::new();
    for l in claimed {
        match found.iter().find(|x| (x.r - l.r).abs() <= 0.002) {
            Some(f) => {
                let _ = write!(d, "{} r={:.4}: z={:.1}; ", l.nearest, f.r, f.z_min);
            }
            None => {
                ok = false;
                let _ = write!(d, "{} r={:.4} MISSING; ", l.nearest, l.r);
            }
        }
    }
    let (_, z) = deficit(&off.snapshots[MAIN].counts_r, &off.initial_counts_r);
    let zmax = z[lanes::EDGE_GUARD..BINS - lanes::EDGE_GUARD]
        .iter()
        .fold(0.0f64, |m, v| m.max(v.abs()));
    ok &= zmax <= 5.0;
    let _ = write!(d, "control max|z|={zmax:.2}");
    let (c6, c8, bands, ap) = a6_a8(&on, &cpu, &slots_named);
    let u = Unseen {
        schema: "cosmos-bench/exp-032-unseen/v1".into(),
        seed,
        kernel: kernel.map(|k| k.label()).unwrap_or("baseline".into()),
        criteria: vec![crit(&format!("A1 statistics [seed {seed}]"), ok, d), c6, c8],
        lanes_at_8000: outs(&found),
        band_means: bands,
        subset_a_rel_p99: ap,
        runs: vec![on, off],
        notes: vec![
            "A6 and A8 use the seed's own 256-tracer subset (same selection rule) and CPU f64 WH reference; A7 (RK4) is not repeated for this seed.".into(),
        ],
    };
    let p = dir.join(format!("unseen-seed-{seed}.json"));
    std::fs::write(&p, serde_json::to_string(&u).expect("json") + "\n").expect("write");
    for c in &u.criteria {
        println!(
            "{} {}: {}",
            c.id,
            if c.pass { "PASS" } else { "FAIL" },
            c.detail
        );
    }
    eprintln!("wrote {}", p.display());
}

fn figures(
    b: &LanesBaseline,
    dir: &Path,
    cpu: &RefSnaps,
    r256: &RefSnaps,
    r512: &RefSnaps,
    idx_of: &dyn Fn(&str) -> Vec<usize>,
) {
    let q = RING_MOON_MASS / RING_PLANET_MASS;
    let runs = &b.runs;
    let get = |id: &str| &runs[find(runs, id)];
    let res_lines = |a_m: f64| -> Vec<(f64, String)> {
        resonances()
            .iter()
            .map(|r| (resonance_radius(r, a_m, q), r.name.to_string()))
            .collect()
    };
    let prof = |on: &Run, off: &Run, k: usize| -> Vec<(f64, f64)> {
        let (d, _) = deficit(&on.snapshots[k].counts_r, &off.snapshots[k].counts_r);
        (0..BINS).map(|i| (bin_center(i), d[i] * 100.0)).collect()
    };
    let sigma5 = |on: &Run, off: &Run, k: usize| -> f64 {
        let mid = BINS / 2;
        let (_, s) = depth_sigma(on, off, k, bin_center(mid));
        s * 500.0
    };
    let s1 = SEEDS[0];
    let (on1, off1) = (get(&format!("G1-s{s1}")), get(&format!("G0-s{s1}")));

    // 1. Surface density.
    let mut p = Plot::new(
        "Radial surface density at 8,000 moon periods (seed 20261217, 16 steps/orbit)",
        "planet-centred radius r",
        "Σ(r) / Σ₀",
    );
    let sd = |c: &[u64]| -> Vec<(f64, f64)> {
        surface_density(c, N)
            .iter()
            .enumerate()
            .map(|(i, v)| (bin_center(i), *v))
            .collect()
    };
    p.series.push(Series::new(
        "moon on",
        sd(&on1.snapshots[MAIN].counts_r),
        PALETTE[0],
    ));
    p.series.push(
        Series::new(
            "moon off (control)",
            sd(&off1.snapshots[MAIN].counts_r),
            PALETTE[5],
        )
        .thin(),
    );
    p.vlines = res_lines(1.0);
    p.save(&dir.join("fig1-surface-density.svg"));

    // 2. Deficit across seeds.
    let mut p = Plot::new(
        "Moon-induced density deficit at 8,000 periods, three seeds",
        "r",
        "D(r) = N_on/N_off − 1  (%)",
    );
    for (i, &s) in SEEDS.iter().enumerate() {
        let (on, off) = (get(&format!("G1-s{s}")), get(&format!("G0-s{s}")));
        p.series
            .push(Series::new(format!("seed {s}"), prof(on, off, MAIN), PALETTE[i]).thin());
    }
    let s5 = sigma5(on1, off1, MAIN);
    p.band = Some((-s5, s5, "±5σ (Poisson)".into()));
    p.vlines = res_lines(1.0);
    p.save(&dir.join("fig2-deficit-seeds.svg"));

    // 3. Timestep convergence.
    let mut p = Plot::new(
        "Timestep convergence at 8,000 periods (seed 20261217)",
        "r",
        "D(r)  (%)",
    );
    p.series
        .push(Series::new("16 steps/inner orbit", prof(on1, off1, MAIN), PALETTE[0]).thin());
    p.series
        .push(Series::new("32", prof(get("G2-32"), get("G2-32-off"), MAIN), PALETTE[1]).thin());
    p.series
        .push(Series::new("64", prof(get("G2-64"), get("G2-64-off"), MAIN), PALETTE[2]).thin());
    p.band = Some((-s5, s5, "±5σ".into()));
    p.vlines = res_lines(1.0);
    p.save(&dir.join("fig3-timestep.svg"));

    // 4. Moon radius scaling.
    let mut p = Plot::new(
        "Lanes follow the moon: deficit vs r / a_m",
        "r / a_m",
        "D  (%)",
    );
    for (i, a_m) in [0.95, 1.0, 1.08].iter().enumerate() {
        let on = if *a_m == 1.0 {
            on1
        } else {
            get(&format!("G3-a{a_m}"))
        };
        let pts = prof(on, off1, MAIN)
            .into_iter()
            .map(|(r, d)| (r / a_m, d))
            .collect();
        p.series
            .push(Series::new(format!("a_m = {a_m}"), pts, PALETTE[i]).thin());
    }
    p.vlines = resonances()
        .iter()
        .filter(|r| r.order == 1)
        .map(|r| (r.ratio, r.name.to_string()))
        .collect();
    p.save(&dir.join("fig4-moon-radius.svg"));

    // 5. Eccentricity by initial radius, and a-distribution deficit.
    let mut p = Plot::new(
        "Mean osculating eccentricity by initial radius (seed 20261217)",
        "initial radius r₀",
        "mean e",
    );
    for (i, k) in [0usize, 2, MAIN].iter().enumerate() {
        let e = &on1.snapshots[*k].mean_e_by_r0;
        p.series.push(Series::new(
            format!("t = {} periods", SNAPS[*k]),
            (0..BINS).map(|j| (bin_center(j), e[j])).collect(),
            PALETTE[i],
        ));
    }
    p.log_y = true;
    p.vlines = res_lines(1.0);
    p.save(&dir.join("fig5-eccentricity.svg"));
    let mut p = Plot::new(
        "Semi-major-axis distribution vs radial distribution (8,000 periods)",
        "a or r",
        "deficit vs control  (%)",
    );
    let (da, _) = deficit(
        &on1.snapshots[MAIN].counts_a,
        &off1.snapshots[MAIN].counts_a,
    );
    p.series
        .push(Series::new("radius r", prof(on1, off1, MAIN), PALETTE[0]).thin());
    p.series.push(
        Series::new(
            "semi-major axis a",
            (0..BINS).map(|i| (bin_center(i), da[i] * 100.0)).collect(),
            PALETTE[1],
        )
        .thin(),
    );
    p.vlines = res_lines(1.0);
    p.save(&dir.join("fig6-a-vs-r.svg"));

    // 7. Lane depth vs time.
    let mut p = Plot::new(
        "Lane depth over time (seed 20261217; includes non-integer snapshot times)",
        "time (moon periods)",
        "D at resonance bin  (%)",
    );
    for (i, name) in ["2:1", "3:2", "4:3"].iter().enumerate() {
        let x = resonance_radius(
            &resonances().into_iter().find(|r| r.name == *name).unwrap(),
            1.0,
            q,
        );
        let pts = (0..SNAPS.len())
            .map(|k| (SNAPS[k], depth_sigma(on1, off1, k, x).0 * 100.0))
            .collect();
        p.series.push(Series::new(*name, pts, PALETTE[i]));
    }
    p.markers = true;
    p.save(&dir.join("fig7-depth-vs-time.svg"));

    // 8. Subset band mean e: GPU / CPU WH / RK4.
    let mut p = Plot::new(
        "Subset band mean eccentricity: GPU f32 WH, CPU f64 WH, RK4",
        "time (moon periods)",
        "band mean e",
    );
    let gpu1 = on1;
    for (i, band) in ["3:2", "4:3", "control"].iter().enumerate() {
        let idx = idx_of(band);
        let g = (0..SNAPS.len())
            .map(|k| (SNAPS[k], band_mean_e(&gpu1.snapshots[k].subset, &idx)))
            .collect();
        let c = (0..SNAPS.len())
            .map(|k| (SNAPS[k], band_mean_e(&cpu[k].0, &idx)))
            .collect();
        let r = (0..=RK4_LAST)
            .map(|k| (SNAPS[k], band_mean_e(&r512[k].0, &idx)))
            .collect();
        p.series
            .push(Series::new(format!("{band} GPU"), g, PALETTE[i]));
        p.series
            .push(Series::new(format!("{band} CPU WH"), c, PALETTE[i]).dashed());
        p.series
            .push(Series::new(format!("{band} RK4-512"), r, PALETTE[i]).thin());
    }
    let _ = r256;
    p.log_y = true;
    p.markers = true;
    p.save(&dir.join("fig8-subset-references.svg"));

    // 9. Jacobi drift.
    let mut p = Plot::new(
        "Jacobi constant drift (relative)",
        "time (moon periods)",
        "|ΔC_J / C_J|",
    );
    p.series.push(Series::new(
        "GPU f32 median (1M)",
        gpu1.snapshots
            .iter()
            .map(|s| (s.t_periods, s.jacobi.unwrap().0))
            .collect(),
        PALETTE[0],
    ));
    p.series.push(
        Series::new(
            "GPU f32 p99 (1M)",
            gpu1.snapshots
                .iter()
                .map(|s| (s.t_periods, s.jacobi.unwrap().1))
                .collect(),
            PALETTE[0],
        )
        .dashed(),
    );
    p.series.push(Series::new(
        "CPU f64 WH median (subset)",
        b.cpu_jacobi_median.clone(),
        PALETTE[1],
    ));
    p.series.push(Series::new(
        "RK4-512 median (subset)",
        b.rk4_jacobi_median.iter().map(|x| (x.0, x.2)).collect(),
        PALETTE[2],
    ));
    p.log_y = true;
    p.markers = true;
    p.save(&dir.join("fig9-jacobi.svg"));
}

fn results_md(b: &LanesBaseline) -> String {
    let mut o = String::new();
    let m = &b.metadata;
    let _ = writeln!(
        o,
        "# Ring lanes: generated results\n\nGenerated by `cargo run --release -p cosmos-bench -- lanes` · commit `{}`{} · {} · {}\n\nProtocol: [../ring-lanes-protocol.md](../ring-lanes-protocol.md) · Interpretation: [../ring-lanes.md](../ring-lanes.md) · Data: `baselines/phase2b-lanes.json`\n",
        m.git_commit,
        if m.git_dirty { " (dirty)" } else { "" },
        m.rustc,
        b.adapter
    );
    let _ = writeln!(
        o,
        "## Acceptance criteria\n\n| Criterion | Result | Measurement |\n|---|---|---|"
    );
    for c in &b.criteria {
        let _ = writeln!(
            o,
            "| {} | {} | {} |",
            c.id,
            if c.pass { "PASS" } else { "**FAIL**" },
            c.detail.replace('|', "/")
        );
    }
    let _ = writeln!(
        o,
        "\n## Lanes at 8,000 moon periods (seed 20261217, z < −5)\n\n| r | Nearest resonance | Offset | z | Depth | Bins |\n|---:|---|---:|---:|---:|---:|"
    );
    for l in &b.claimed_lanes {
        let _ = writeln!(
            o,
            "| {:.4} | {} | {:+.4} | {:.1} | {:.1}% | {} |",
            l.r,
            l.nearest,
            l.offset,
            l.z_min,
            l.depth * 100.0,
            l.bins
        );
    }
    let _ = writeln!(
        o,
        "\n## Lanes by seed and time\n\n| Run | t (periods) | Lanes (r · resonance · z) |\n|---|---:|---|"
    );
    for (id, t, ls) in &b.lanes_by_run {
        let s = ls
            .iter()
            .map(|l| format!("{:.4} · {} · {:.1}", l.r, l.nearest, l.z_min))
            .collect::<Vec<_>>()
            .join("; ");
        let _ = writeln!(
            o,
            "| {id} | {t} | {} |",
            if s.is_empty() { "none".into() } else { s }
        );
    }
    let _ = writeln!(
        o,
        "\n## Subset band mean eccentricity\n\n| Band | t | GPU f32 | CPU f64 WH | RK4-256 | RK4-512 |\n|---|---:|---:|---:|---:|---:|"
    );
    for s in &b.band_means {
        let f = |x: Option<f64>| x.map(|v| format!("{v:.4e}")).unwrap_or("–".into());
        let _ = writeln!(
            o,
            "| {} | {} | {:.4e} | {:.4e} | {} | {} |",
            s.band,
            s.t_periods,
            s.gpu,
            s.cpu_wh,
            f(s.rk4_256),
            f(s.rk4_512)
        );
    }
    let _ = writeln!(
        o,
        "\n## Jacobi drift\n\n| t | GPU median (1M) | GPU p99 | GPU max | CPU f64 WH median (subset) |\n|---:|---:|---:|---:|---:|"
    );
    let g = &b.runs[find(&b.runs, &format!("G1-s{}", SEEDS[0]))];
    for (k, s) in g.snapshots.iter().enumerate() {
        let (a, p, x) = s.jacobi.unwrap();
        let _ = writeln!(
            o,
            "| {} | {a:.2e} | {p:.2e} | {x:.2e} | {:.2e} |",
            s.t_periods, b.cpu_jacobi_median[k].1
        );
    }
    let _ = writeln!(
        o,
        "\nRK4 median drift (256 / 512 steps): {}",
        b.rk4_jacobi_median
            .iter()
            .map(|x| format!("t={} {:.1e} / {:.1e}", x.0, x.1, x.2))
            .collect::<Vec<_>>()
            .join("; ")
    );
    let _ = writeln!(
        o,
        "\n## Runs\n\n| Run | Seed | Steps/inner orbit | a_m | Wall s | Newton failures | Encounter tracers | Non-finite at 8,000 |\n|---|---:|---:|---|---:|---:|---:|---:|"
    );
    for r in &b.runs {
        let _ = writeln!(
            o,
            "| {} | {} | {} | {} | {:.0} | {} | {} | {} |",
            r.id,
            r.seed,
            r.steps_per_inner_orbit,
            r.moon_a.map(|a| a.to_string()).unwrap_or("off".into()),
            r.wall_s,
            r.newton_failures,
            r.encounter_tracers,
            r.snapshots[MAIN].non_finite
        );
    }
    let near = b
        .step_alias_16
        .iter()
        .filter(|(r, _, _)| b.claimed_lanes.iter().any(|l| (l.r - r).abs() <= 0.003))
        .map(|(r, j, k)| format!("r={r:.4} (j={j}, k={k})"))
        .collect::<Vec<_>>();
    let _ = writeln!(
        o,
        "\n## Step-size aliasing at 16 steps/inner orbit\n\n{} alias radii with j ≤ 60 fall in the ring; the lowest harmonic is j = {}. Within 0.003 of a claimed lane: {}.\n",
        b.step_alias_16.len(),
        b.step_alias_16.iter().map(|x| x.1).min().unwrap_or(0),
        if near.is_empty() {
            "none".into()
        } else {
            near.join(", ")
        }
    );
    let _ = writeln!(o, "## Figures\n");
    for f in [
        "fig1-surface-density",
        "fig2-deficit-seeds",
        "fig3-timestep",
        "fig4-moon-radius",
        "fig5-eccentricity",
        "fig6-a-vs-r",
        "fig7-depth-vs-time",
        "fig8-subset-references",
        "fig9-jacobi",
    ] {
        let _ = writeln!(o, "![{f}]({f}.svg)\n");
    }
    let _ = writeln!(o, "## Deviations from the protocol\n");
    for d in &b.deviations {
        let _ = writeln!(o, "- {d}");
    }
    o
}

// ------------------------------------------------------------ exploratory E1
//
// Post-hoc (not pre-registered): A6 compares band means of 96 coherently
// librating tracers, which is phase-sensitive. E1 asks the distribution-level
// question directly: on identical tracers, do GPU f32 and CPU f64 WH produce
// the same lane profiles and eccentricity distributions?

const E1_N: usize = 200_000;
const E1_THREADS: usize = 16;

#[derive(Serialize)]
pub struct E1Snapshot {
    pub t_periods: f64,
    pub counts_f32: Vec<u64>,
    pub counts_f64: Vec<u64>,
    pub mean_e_f32: Vec<f64>,
    pub mean_e_f64: Vec<f64>,
    pub chi2_dof: f64,
    pub lanes_f32: Vec<LaneOut>,
    pub lanes_f64: Vec<LaneOut>,
    pub mean_e_rel_rms: f64,
}

fn e_by_r0(states: &[(Vec3, Vec3)], r0: &[f64]) -> Vec<f64> {
    let mut s = vec![0.0; BINS];
    let mut c = vec![0u64; BINS];
    for (i, (r, v)) in states.iter().enumerate() {
        if let Some(b) = bin_of(r0[i]) {
            s[b] += elements(RING_PLANET_MASS, *r, *v).1;
            c[b] += 1;
        }
    }
    s.iter()
        .zip(&c)
        .map(|(a, n)| if *n > 0 { a / *n as f64 } else { f64::NAN })
        .collect()
}

pub fn explore_f64(out: PathBuf) -> ExitCode {
    let started = Instant::now();
    let ctx = match GpuContext::new() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("no GPU: {e}");
            return ExitCode::FAILURE;
        }
    };
    let sc = scenario::ring_fixture(E1_N, SEEDS[0], true);
    let dt = sc.period / 16.0;
    let r0 = planet_centred_r0(&sc);
    let p0 = sc.state.massive.pos[0];
    // Moon-off reference: circular Kepler orbits keep their radius (G0 showed
    // |z| ≤ 0.04), so the initial radial counts serve as the control.
    let control = radial_counts(sc.state.tracers.pos.iter().map(|x| *x - p0));

    // CPU f64 WH in parallel chunks (tracers are independent).
    eprintln!("E1: CPU f64 WH on {E1_N} tracers, {E1_THREADS} threads…");
    let chunks: Vec<Vec<usize>> = (0..E1_THREADS)
        .map(|t| (t * E1_N / E1_THREADS..(t + 1) * E1_N / E1_THREADS).collect())
        .collect();
    let cpu: Vec<Vec<Vec<(Vec3, Vec3)>>> = std::thread::scope(|s| {
        let hs: Vec<_> = chunks
            .iter()
            .map(|c| {
                let sub = subset_scenario(&sc, c);
                s.spawn(move || {
                    let mut wh = WhTracers::new(&sub.state, &sub.force, dt).expect("wh");
                    let mut snaps = Vec::new();
                    for &tp in &SNAPS {
                        let target = snap_step(tp, dt);
                        while wh.step < target {
                            wh.step();
                        }
                        snaps.push(wh.r.iter().zip(&wh.v).map(|(r, v)| (*r, *v)).collect());
                    }
                    snaps
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("thread")).collect()
    });
    eprintln!(
        "E1: CPU done ({:.0} s); GPU f32…",
        started.elapsed().as_secs_f64()
    );
    let mut sim = RingSim::new(&ctx, &sc, dt, 0.0).expect("sim");
    let mut snaps = Vec::new();
    for (k, &tp) in SNAPS.iter().enumerate() {
        let target = snap_step(tp, dt);
        while sim.step < target {
            sim.advance(&ctx.client, (target - sim.step).min(CHUNK));
        }
        let (pos, vel) = sim.read_outputs(&ctx.client);
        let to3 = |p: &[f32; 4]| Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64);
        let g: Vec<(Vec3, Vec3)> = pos
            .iter()
            .zip(&vel)
            .map(|(p, v)| (to3(p), to3(v)))
            .collect();
        let c: Vec<(Vec3, Vec3)> = cpu.iter().flat_map(|ch| ch[k].iter().copied()).collect();
        let cf32 = radial_counts(g.iter().map(|x| x.0));
        let cf64 = radial_counts(c.iter().map(|x| x.0));
        let q = RING_MOON_MASS / RING_PLANET_MASS;
        let (d32, z32) = deficit(&cf32, &control);
        let (d64, z64) = deficit(&cf64, &control);
        let ef32 = e_by_r0(&g, &r0);
        let ef64 = e_by_r0(&c, &r0);
        let (mut num, mut den) = (0.0, 0.0);
        for i in 0..BINS {
            if ef64[i].is_finite() && ef32[i].is_finite() {
                num += (ef32[i] - ef64[i]).powi(2);
                den += ef64[i].powi(2);
            }
        }
        // Counts of the two runs share initial conditions, so a Poisson χ²
        // between them is conservative (it overstates independent noise).
        let chi = chi2_dof(&cf32, &control, &cf64, &control);
        snaps.push(E1Snapshot {
            t_periods: tp,
            mean_e_rel_rms: (num / den).sqrt(),
            chi2_dof: chi,
            lanes_f32: outs(&find_lanes(&d32, &z32, 1.0, q)),
            lanes_f64: outs(&find_lanes(&d64, &z64, 1.0, q)),
            counts_f32: cf32,
            counts_f64: cf64,
            mean_e_f32: ef32,
            mean_e_f64: ef64,
        });
        eprintln!("E1: t = {tp}");
    }
    let mut o = String::new();
    let _ = writeln!(
        o,
        "# E1 (post-hoc): distribution convergence, GPU f32 vs CPU f64 WH\n\nNot pre-registered. {E1_N} identical tracers (seed {}), 16 steps per inner orbit. The moon-off control is the initial radial distribution. Generated by `cargo run --release -p cosmos-bench -- lanes-f64` ({:.0} s).\n\n| t (periods) | χ²/dof of deficit profiles | Mean-e profile relative RMS difference | Lanes f32 (r · res · z · depth) | Lanes f64 |\n|---:|---:|---:|---|---|",
        SEEDS[0],
        started.elapsed().as_secs_f64()
    );
    let fmt = |v: &[LaneOut]| {
        v.iter()
            .map(|l| {
                format!(
                    "{:.4} · {} · {:.1} · {:.1}%",
                    l.r,
                    l.nearest,
                    l.z_min,
                    l.depth * 100.0
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    };
    for s in &snaps {
        let _ = writeln!(
            o,
            "| {} | {:.3} | {:.2}% | {} | {} |",
            s.t_periods,
            s.chi2_dof,
            s.mean_e_rel_rms * 100.0,
            fmt(&s.lanes_f32),
            fmt(&s.lanes_f64)
        );
    }
    let dir = Path::new("docs/validation/ring-lanes");
    std::fs::create_dir_all(dir).expect("mkdir");
    let last = snaps.iter().find(|s| s.t_periods == SNAPS[MAIN]).unwrap();
    let mut p = Plot::new(
        "E1: deficit at 8,000 periods, identical tracers, GPU f32 vs CPU f64 WH",
        "r",
        "D(r)  (%)",
    );
    let prof = |c: &[u64]| -> Vec<(f64, f64)> {
        let (d, _) = deficit(c, &control);
        (0..BINS).map(|i| (bin_center(i), d[i] * 100.0)).collect()
    };
    p.series
        .push(Series::new("GPU f32 polar WH", prof(&last.counts_f32), PALETTE[0]).thin());
    p.series.push(
        Series::new("CPU f64 WH", prof(&last.counts_f64), PALETTE[1])
            .thin()
            .dashed(),
    );
    p.vlines = resonances()
        .iter()
        .map(|r| {
            (
                resonance_radius(r, 1.0, RING_MOON_MASS / RING_PLANET_MASS),
                r.name.to_string(),
            )
        })
        .collect();
    p.save(&dir.join("fig10-e1-f32-vs-f64.svg"));
    let mut p = Plot::new(
        "E1: mean eccentricity by initial radius at 8,000 periods",
        "r₀",
        "mean e",
    );
    p.series.push(
        Series::new(
            "GPU f32",
            (0..BINS)
                .map(|i| (bin_center(i), last.mean_e_f32[i]))
                .collect(),
            PALETTE[0],
        )
        .thin(),
    );
    p.series.push(
        Series::new(
            "CPU f64",
            (0..BINS)
                .map(|i| (bin_center(i), last.mean_e_f64[i]))
                .collect(),
            PALETTE[1],
        )
        .thin()
        .dashed(),
    );
    p.log_y = true;
    p.save(&dir.join("fig11-e1-eccentricity.svg"));
    let _ = writeln!(
        o,
        "\n![E1 deficit](fig10-e1-f32-vs-f64.svg)\n\n![E1 eccentricity](fig11-e1-eccentricity.svg)"
    );
    std::fs::write(dir.join("e1-results.md"), &o).expect("write");
    std::fs::write(&out, serde_json::to_string(&snaps).expect("json") + "\n").expect("write");
    print!("{o}");
    ExitCode::SUCCESS
}
