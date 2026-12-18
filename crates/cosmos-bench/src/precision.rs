//! FP32 precision study, EXP-032 (docs/validation/fp32-precision-protocol.md).
//!
//! ```text
//! cosmos-bench precision probe  --out-dir research/archive/EXP-032/probe
//! cosmos-bench precision lab    --out-dir research/archive/EXP-032/lab
//! cosmos-bench precision screen --out-dir research/archive/EXP-032/screen --tag singles [--configs a,b]
//! cosmos-bench precision time   --out-dir research/archive/EXP-032/time --tag singles [--configs a,b]
//! cosmos-bench precision report --out-dir research/archive/EXP-032
//! ```
//!
//! Every step writes JSON into its own directory; `report` reads them all
//! and writes the tables and figures. Nothing here touches the tracked
//! Phase 2B baselines. A6 and A8 are evaluated with the formulas and
//! thresholds of `lanes.rs`, unchanged.

use crate::lanes::{
    CHUNK, MAIN, N, RefSnaps, SEEDS, SNAPS, band_mean_e, close, cpu_wh, planet_centred_r0,
    snap_step, subset_scenario, subset_slots,
};
use crate::metadata::{self, Metadata};
use crate::svg::{PALETTE, Plot, Series};
use cosmos_core::Vec3;
use cosmos_core::rng::Rng;
use cosmos_core::scenario::{self, RING_MOON_MASS, RING_PLANET_MASS, Scenario};
use cosmos_gpu::GpuContext;
use cosmos_gpu::lab::{LabCfg, LabSim};
use cosmos_gpu::ring::RingSim;
use cosmos_gpu::wh_x::XCfg;
use cosmos_reference::lanes::{elements, jacobi, resonance_radius, resonances, tails};
use cosmos_reference::wh::{TwoBody, WhTracers};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

/// Screening set size and its RNG seed (protocol).
pub const S_SIZE: usize = 32_768;
pub const S_RNG: u64 = 7;
const SEED: u64 = SEEDS[0];
const THREADS: usize = 16;

// ------------------------------------------------------------------ setup

/// Fixture, screening set S and the CPU f64 WH reference on S.
struct Study {
    full: Scenario,
    dt: f64,
    tb: TwoBody,
    /// Initial radius of every tracer (planet-centred).
    r0: Vec<f64>,
    /// The 256 A6 tracers (slot, band), in `subset_slots` order.
    subset: Vec<(usize, &'static str)>,
    /// S slots: the 256 first, then the random draw (ascending).
    s: Vec<usize>,
    /// Initial Jacobi constant per tracer of the full population.
    cj0: Vec<f64>,
    /// CPU f64 WH states on S at each snapshot, and relative Jacobi drift.
    cpu: RefSnaps,
}

fn draw_s(n: usize, exclude: &[usize]) -> Vec<usize> {
    let ex: std::collections::HashSet<usize> = exclude.iter().copied().collect();
    let mut pool: Vec<usize> = (0..n).filter(|i| !ex.contains(i)).collect();
    let mut rng = Rng::new(S_RNG);
    let k = S_SIZE - exclude.len();
    for i in 0..k {
        let j = i + (rng.next_u64() % (pool.len() - i) as u64) as usize;
        pool.swap(i, j);
    }
    let mut pick = pool[..k].to_vec();
    pick.sort_unstable();
    let mut s = exclude.to_vec();
    s.extend(pick);
    s
}

/// Jacobi constant of planet-centred states at time `t`, with the two-body
/// solution evaluated once (same arithmetic as `jacobi_planet_centred`).
fn jacobi_all(tb: &TwoBody, t: f64, states: impl Iterator<Item = (Vec3, Vec3)>) -> Vec<f64> {
    let ((rp, vp), (rm, _)) = tb.states(t).expect("two-body");
    let w = tb.orbit.n;
    let g = (tb.gm_central, tb.gm_secondary);
    states
        .map(|(r, v)| jacobi(w, g, r + rp, v + vp, rp, rm))
        .collect()
}

impl Study {
    fn new() -> Self {
        let t0 = Instant::now();
        let full = scenario::ring_fixture(N, SEED, true);
        let dt = full.period / 16.0;
        let r0 = planet_centred_r0(&full);
        let subset = subset_slots(&r0);
        let sub_idx: Vec<usize> = subset.iter().map(|x| x.0).collect();
        let s = draw_s(N, &sub_idx);
        let wh = WhTracers::new(&full.state, &full.force, dt).expect("wh");
        let tb = wh.perturber.unwrap();
        let p0 = full.state.massive.pos[0];
        let v0 = full.state.massive.vel[0];
        let cj0 = jacobi_all(
            &tb,
            0.0,
            full.state
                .tracers
                .pos
                .iter()
                .zip(&full.state.tracers.vel)
                .map(|(r, v)| (*r - p0, *v - v0)),
        );
        eprintln!("CPU f64 WH reference on S ({S_SIZE} tracers, {THREADS} threads)…");
        let chunk = S_SIZE.div_ceil(THREADS);
        let handles: Vec<_> = s
            .chunks(chunk)
            .map(|c| {
                let sc = subset_scenario(&full, c);
                std::thread::spawn(move || cpu_wh(&sc, dt))
            })
            .collect();
        let parts: Vec<RefSnaps> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        let mut cpu: RefSnaps = vec![(Vec::new(), Vec::new()); SNAPS.len()];
        for p in parts {
            for (k, (st, j)) in p.into_iter().enumerate() {
                cpu[k].0.extend(st);
                cpu[k].1.extend(j);
            }
        }
        eprintln!("  reference ready ({:.0} s)", t0.elapsed().as_secs_f64());
        Study {
            full,
            dt,
            tb,
            r0,
            subset,
            s,
            cj0,
            cpu,
        }
    }

    fn s_r0(&self) -> Vec<f64> {
        self.s.iter().map(|&i| self.r0[i]).collect()
    }

    /// Indices into S of the three EB bands.
    fn bands(&self) -> Vec<(&'static str, Vec<usize>)> {
        let q = RING_MOON_MASS / RING_PLANET_MASS;
        let res = resonances();
        let at = |n: &str| resonance_radius(res.iter().find(|x| x.name == n).unwrap(), 1.0, q);
        let r = self.s_r0();
        let near = |x: f64| -> Vec<usize> {
            (0..r.len())
                .filter(|&i| (r[i] - x).abs() <= 0.002)
                .collect()
        };
        let ctrl: Vec<usize> = (0..r.len())
            .filter(|&i| {
                res.iter()
                    .all(|x| (r[i] - resonance_radius(x, 1.0, q)).abs() > 0.01)
            })
            .collect();
        vec![
            ("3:2", near(at("3:2"))),
            ("4:3", near(at("4:3"))),
            ("control", ctrl),
        ]
    }

    /// Positions in the 256 subset of each A6 band.
    fn a6_idx(&self, b: &str) -> Vec<usize> {
        self.subset
            .iter()
            .enumerate()
            .filter(|(_, s)| s.1 == b)
            .map(|(i, _)| i)
            .collect()
    }
}

// ---------------------------------------------------------------- metrics

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Metrics {
    pub label: String,
    /// "lab" (S only, f64 outputs) or "screen" (10⁶ tracers, f32 outputs).
    pub kind: String,
    pub config: String,
    pub snapshots: Vec<f64>,
    /// Median and p99 relative Jacobi drift over S per snapshot.
    pub jac_s: Vec<(f64, f64)>,
    /// Median, p99 and max over all 10⁶ tracers (screen runs).
    pub jac_all: Option<Vec<(f64, f64, f64)>>,
    /// J8 (median on S at 8,000), G = J8 / median at 1,000.37.
    pub j8: f64,
    pub g: f64,
    /// max |ē_GPU/ē_CPU − 1| over bands and snapshots, with the per-band
    /// series (band, t, ratio − 1).
    pub eb: f64,
    pub eb_series: Vec<(String, f64, f64)>,
    /// p99 per-tracer |Δa|/a over S at each snapshot; AP is the 8,000 value.
    pub ap_series: Vec<f64>,
    pub ap: f64,
    /// Longitude difference to CPU at 8,000: (p50, p99), radians.
    pub dl: (f64, f64),
    pub a6_pass: bool,
    pub a6_detail: String,
    /// (band, t, GPU mean e, CPU mean e) on the 256 subset.
    pub a6_bands: Vec<(String, f64, f64, f64)>,
    /// Per-snapshot p99 |Δa|/a on the 256 subset.
    pub a6_ap99: Vec<f64>,
    pub a8_pass: bool,
    pub a8_detail: String,
    pub newton_failures: u64,
    pub non_finite: u64,
    pub fallbacks: u64,
    pub wall_s: f64,
}

struct Observed {
    /// S states per snapshot (planet-centred).
    s_states: Vec<Vec<(Vec3, Vec3)>>,
    /// Relative Jacobi drift over all tracers per snapshot (screen runs).
    jac_all: Option<Vec<(f64, f64, f64)>>,
    newton_failures: u64,
    non_finite: u64,
    fallbacks: u64,
}

fn rel_jacobi(study: &Study, t: f64, states: &[(Vec3, Vec3)], slots: &[usize]) -> Vec<f64> {
    let cj = jacobi_all(&study.tb, t, states.iter().copied());
    cj.iter()
        .zip(slots)
        .map(|(c, &i)| ((c - study.cj0[i]) / study.cj0[i]).abs())
        .collect()
}

fn wrap(x: f64) -> f64 {
    let t = std::f64::consts::TAU;
    let y = x.rem_euclid(t);
    if y > std::f64::consts::PI { y - t } else { y }
}

fn evaluate(
    study: &Study,
    label: &str,
    kind: &str,
    config: &str,
    o: Observed,
    wall: f64,
) -> Metrics {
    let mu = RING_PLANET_MASS;
    let k1 = 1; // 1,000.37
    let mut jac_s = Vec::new();
    for (k, st) in o.s_states.iter().enumerate() {
        let t = snap_step(SNAPS[k], study.dt) as f64 * study.dt;
        let mut j = rel_jacobi(study, t, st, &study.s);
        let (m, p, _) = tails(&mut j);
        jac_s.push((m, p));
    }
    let j8 = jac_s[MAIN].0;
    let g = j8 / jac_s[k1].0;

    // EB on S bands.
    let mut eb = 0.0f64;
    let mut eb_series = Vec::new();
    for (name, idx) in study.bands() {
        for k in 0..SNAPS.len() {
            let ge = band_mean_e(&o.s_states[k], &idx);
            let ce = band_mean_e(&study.cpu[k].0, &idx);
            let d = ge / ce - 1.0;
            eb = eb.max(d.abs());
            eb_series.push((name.to_string(), SNAPS[k], d));
        }
    }
    // AP and Δλ on S.
    let mut ap_series = Vec::new();
    for k in 0..SNAPS.len() {
        let mut da: Vec<f64> = (0..S_SIZE)
            .map(|i| {
                let (ag, _) = elements(mu, o.s_states[k][i].0, o.s_states[k][i].1);
                let (ac, _) = elements(mu, study.cpu[k].0[i].0, study.cpu[k].0[i].1);
                ((ag - ac) / ac).abs()
            })
            .collect();
        ap_series.push(tails(&mut da).1);
    }
    let ap = ap_series[MAIN];
    let mut dl: Vec<f64> = (0..S_SIZE)
        .map(|i| {
            let g = o.s_states[MAIN][i].0;
            let c = study.cpu[MAIN].0[i].0;
            wrap(g.y.atan2(g.x) - c.y.atan2(c.x)).abs()
        })
        .collect();
    dl.sort_by(f64::total_cmp);
    let dl = (dl[dl.len() / 2], dl[(dl.len() * 99) / 100]);

    // A6, as in lanes.rs, on the 256 subset (the first 256 of S).
    let ns = study.subset.len();
    let mut a6 = true;
    let mut d6 = String::new();
    let mut a6_bands = Vec::new();
    for b in ["3:2", "4:3", "control"] {
        let idx = study.a6_idx(b);
        for k in 0..SNAPS.len() {
            let g = band_mean_e(&o.s_states[k][..ns], &idx);
            let c = band_mean_e(&study.cpu[k].0[..ns], &idx);
            if !close(g, c, 0.05, 2e-5) {
                a6 = false;
                let _ = write!(d6, "{b} t={} gpu {g:.3e} vs cpu {c:.3e}; ", SNAPS[k]);
            }
            a6_bands.push((b.to_string(), SNAPS[k], g, c));
        }
    }
    let mut a6_ap99 = Vec::new();
    for k in 0..SNAPS.len() {
        let mut da: Vec<f64> = (0..ns)
            .map(|i| {
                let (ag, _) = elements(mu, o.s_states[k][i].0, o.s_states[k][i].1);
                let (ac, _) = elements(mu, study.cpu[k].0[i].0, study.cpu[k].0[i].1);
                ((ag - ac) / ac).abs()
            })
            .collect();
        let (_, p99, _) = tails(&mut da);
        if p99 >= 1e-4 {
            a6 = false;
        }
        a6_ap99.push(p99);
    }
    if d6.is_empty() {
        d6 = "band mean e within tolerance at every snapshot".into();
    }
    let _ = write!(
        d6,
        "; per-tracer |Δa|/a p99 max {:.2e}",
        a6_ap99.iter().copied().fold(0.0, f64::max)
    );

    // A8, as in lanes.rs: over all 10⁶ tracers for screen runs; over S
    // for lab runs (labelled as such).
    let mut a8 = true;
    let mut d8 = String::new();
    let series: Vec<(f64, f64)> = match &o.jac_all {
        Some(v) => v.iter().map(|x| (x.0, x.1)).collect(),
        None => {
            d8.push_str("[over S] ");
            jac_s.clone()
        }
    };
    for (k, (m, p)) in series.iter().enumerate() {
        a8 &= *m < 1e-6 && *p < 1e-5;
        let _ = write!(d8, "t={}: median {m:.1e} p99 {p:.1e}; ", SNAPS[k]);
    }
    let growth = series[MAIN].0 / series[k1].0;
    a8 &= growth <= 2.0;
    let _ = write!(d8, "growth 1000.37→8000: ×{growth:.2}; ");
    let mut cpu_ok = true;
    for c in &study.cpu {
        let mut v = c.1[..ns].to_vec();
        cpu_ok &= tails(&mut v).0 < 1e-8;
    }
    a8 &= cpu_ok;
    let _ = write!(d8, "CPU WH median < 1e-8 at every snapshot: {cpu_ok}");

    Metrics {
        label: label.into(),
        kind: kind.into(),
        config: config.into(),
        snapshots: SNAPS.to_vec(),
        jac_s,
        jac_all: o.jac_all,
        j8,
        g,
        eb,
        eb_series,
        ap_series,
        ap,
        dl,
        a6_pass: a6,
        a6_detail: d6,
        a6_bands,
        a6_ap99,
        a8_pass: a8,
        a8_detail: d8,
        newton_failures: o.newton_failures,
        non_finite: o.non_finite,
        fallbacks: o.fallbacks,
        wall_s: wall,
    }
}

/// CPU f64 WH itself scored like a GPU run (the floor of every metric
/// except Jacobi, whose CPU floor is its WH truncation error).
fn cpu_metrics(study: &Study) -> Metrics {
    let o = Observed {
        s_states: study.cpu.iter().map(|x| x.0.clone()).collect(),
        jac_all: None,
        newton_failures: 0,
        non_finite: 0,
        fallbacks: 0,
    };
    evaluate(study, "CPU f64 WH", "reference", "cpu-wh-f64", o, 0.0)
}

// -------------------------------------------------------------------- runs

fn lab_run(ctx: &GpuContext, study: &Study, label: &str, cfg: LabCfg) -> Metrics {
    let t0 = Instant::now();
    let sc = subset_scenario(&study.full, &study.s);
    let mut sim = LabSim::new(ctx, &sc, study.dt, cfg, None).expect("lab");
    let mut s_states = Vec::new();
    for &tp in &SNAPS {
        let target = snap_step(tp, study.dt);
        while sim.step < target {
            sim.advance(&ctx.client, (target - sim.step).min(CHUNK));
        }
        let out = sim.read_outputs(&ctx.client);
        s_states.push(
            out.iter()
                .map(|o| (Vec3::new(o[0], o[1], 0.0), Vec3::new(o[2], o[3], 0.0)))
                .collect(),
        );
    }
    let (_, _, fails, nonfin) = sim.diagnostics(&ctx.client);
    let wall = t0.elapsed().as_secs_f64();
    eprintln!("  {label}: {wall:.0} s");
    evaluate(
        study,
        label,
        "lab",
        &cfg.label(),
        Observed {
            s_states,
            jac_all: None,
            newton_failures: fails,
            non_finite: nonfin,
            fallbacks: 0,
        },
        wall,
    )
}

/// Full 10⁶-tracer G1 run with the frozen baseline (`None`) or a candidate.
fn screen_run(ctx: &GpuContext, study: &Study, cfg: Option<XCfg>) -> Metrics {
    let t0 = Instant::now();
    let label = cfg
        .map(|c| c.label())
        .unwrap_or("baseline (frozen wh_polar)".into());
    let q = RING_MOON_MASS / RING_PLANET_MASS;
    let enc = 3.0 * (q / 3.0).cbrt();
    let mut sim = match cfg {
        Some(c) => RingSim::new_x(ctx, &study.full, study.dt, enc, c),
        None => RingSim::new(ctx, &study.full, study.dt, enc),
    }
    .expect("ring sim");
    let to3 = |p: &[f32; 4]| Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64);
    let mut s_states = Vec::new();
    let mut jac_all = Vec::new();
    let all: Vec<usize> = (0..N).collect();
    for &tp in &SNAPS {
        let target = snap_step(tp, study.dt);
        while sim.step < target {
            sim.advance(&ctx.client, (target - sim.step).min(CHUNK));
        }
        let (pos, vel) = sim.read_outputs(&ctx.client);
        let t = sim.time();
        let states: Vec<(Vec3, Vec3)> = (0..N).map(|i| (to3(&pos[i]), to3(&vel[i]))).collect();
        let mut j: Vec<f64> = rel_jacobi(study, t, &states, &all)
            .into_iter()
            .filter(|x| x.is_finite())
            .collect();
        jac_all.push(tails(&mut j));
        s_states.push(study.s.iter().map(|&i| states[i]).collect());
        eprintln!("  {label}: t = {tp} ({:.0} s)", t0.elapsed().as_secs_f64());
    }
    let sm = sim.summary(&ctx.client);
    let fb = if cfg.is_some() {
        sim.fallbacks(&ctx.client)
    } else {
        0
    };
    let wall = t0.elapsed().as_secs_f64();
    evaluate(
        study,
        &label,
        "screen",
        &label,
        Observed {
            s_states,
            jac_all: Some(jac_all),
            newton_failures: sm.newton_failures,
            non_finite: sm.non_finite_tracers,
            fallbacks: fb,
        },
        wall,
    )
}

// ------------------------------------------------------------------ timing

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Timing {
    pub label: String,
    pub kind: String,
    /// Device ns per tracer-step: median of the repetitions, and each one.
    pub ns_per_tracer_step: f64,
    pub reps: Vec<f64>,
    pub steps_per_dispatch: u64,
    pub tracers: usize,
    pub bytes_per_tracer: usize,
}

const REPS: usize = 3;
const TIMED: usize = 10;
const WARM: usize = 2;

fn time_ring(ctx: &GpuContext, full: &Scenario, dt: f64, cfg: Option<XCfg>) -> Timing {
    let mut sim = match cfg {
        Some(c) => RingSim::new_x(ctx, full, dt, 0.03, c),
        None => RingSim::new(ctx, full, dt, 0.03),
    }
    .expect("ring");
    let steps = CHUNK;
    for _ in 0..WARM {
        sim.advance(&ctx.client, steps);
    }
    cubecl::future::block_on(ctx.client.sync()).expect("sync");
    let mut reps = Vec::new();
    for _ in 0..REPS {
        let mut ms = 0.0;
        for _ in 0..TIMED {
            let (_, prof) = ctx
                .client
                .profile(|| sim.advance(&ctx.client, steps), "precision-time")
                .expect("profile");
            let ticks = cubecl::future::block_on(prof.resolve()).expect("device time");
            ms += ticks.duration().as_secs_f64() * 1e3;
        }
        reps.push(ms * 1e6 / (TIMED as f64 * steps as f64 * N as f64));
    }
    let mut sorted = reps.clone();
    sorted.sort_by(f64::total_cmp);
    Timing {
        label: cfg
            .map(|c| c.label())
            .unwrap_or("baseline (frozen wh_polar)".into()),
        kind: "f32".into(),
        ns_per_tracer_step: sorted[REPS / 2],
        reps,
        steps_per_dispatch: steps,
        tracers: N,
        bytes_per_tracer: sim.bytes_per_tracer(),
    }
}

/// Lab configurations (X-M) timed at 10⁶ tracers with short dispatches
/// (f64-heavy dispatches of 2,048 steps would exceed the driver watchdog).
fn time_lab(ctx: &GpuContext, full: &Scenario, dt: f64, cfg: LabCfg) -> Timing {
    let steps = 128u64;
    let mut sim = LabSim::new(ctx, full, dt, cfg, None).expect("lab");
    for _ in 0..WARM {
        sim.advance(&ctx.client, steps);
    }
    cubecl::future::block_on(ctx.client.sync()).expect("sync");
    let mut reps = Vec::new();
    for _ in 0..REPS {
        let mut ms = 0.0;
        for _ in 0..TIMED {
            let (_, prof) = ctx
                .client
                .profile(|| sim.advance(&ctx.client, steps), "precision-time-lab")
                .expect("profile");
            let ticks = cubecl::future::block_on(prof.resolve()).expect("device time");
            ms += ticks.duration().as_secs_f64() * 1e3;
        }
        reps.push(ms * 1e6 / (TIMED as f64 * steps as f64 * N as f64));
    }
    let mut sorted = reps.clone();
    sorted.sort_by(f64::total_cmp);
    // state 32, params 32, clock 8, θ₀ 8, outputs 32, diagnostics 16.
    Timing {
        label: format!("lab {}", cfg.label()),
        kind: "lab".into(),
        ns_per_tracer_step: sorted[REPS / 2],
        reps,
        steps_per_dispatch: steps,
        tracers: N,
        bytes_per_tracer: 128,
    }
}

// ----------------------------------------------------------------- outputs

#[derive(Serialize, Deserialize)]
pub struct StepOut {
    pub schema: String,
    pub step: String,
    pub metadata: Metadata,
    pub adapter: String,
    pub protocol: String,
    pub reference: Option<Metrics>,
    pub metrics: Vec<Metrics>,
    pub timings: Vec<Timing>,
    pub notes: Vec<String>,
}

fn write_json(dir: &Path, name: &str, v: &StepOut) {
    std::fs::create_dir_all(dir).expect("mkdir");
    let p = dir.join(name);
    std::fs::write(&p, serde_json::to_string_pretty(v).expect("json") + "\n").expect("write");
    eprintln!("wrote {}", p.display());
}

fn step_out(ctx: &GpuContext, step: &str) -> StepOut {
    StepOut {
        schema: "cosmos-bench/exp-032/v1".into(),
        step: step.into(),
        metadata: metadata::collect(),
        adapter: ctx.adapter_summary(),
        protocol: "docs/validation/fp32-precision-protocol.md".into(),
        reference: None,
        metrics: Vec::new(),
        timings: Vec::new(),
        notes: Vec::new(),
    }
}

/// Lab configurations of Part 1, in protocol order.
pub fn lab_configs() -> Vec<(String, LabCfg)> {
    let mut v = vec![
        ("all32".to_string(), LabCfg::ALL32),
        ("all64".to_string(), LabCfg::ALL64),
    ];
    for c in LabCfg::LETTERS {
        v.push((
            format!("inj-{c}"),
            LabCfg::ALL64.with(&c.to_string(), false),
        ));
    }
    for c in LabCfg::LETTERS {
        v.push((format!("res-{c}"), LabCfg::ALL32.with(&c.to_string(), true)));
    }
    v.push(("inj-CK".into(), LabCfg::ALL64.with("CK", false)));
    v.push(("res-CK".into(), LabCfg::ALL32.with("CK", true)));
    v
}

fn parse_lab(s: &str) -> Option<LabCfg> {
    // "lab:DVP" = all f32 except the listed components in f64.
    let rest = s.strip_prefix("lab:")?;
    Some(LabCfg::ALL32.with(rest, true))
}

pub const SINGLES: [&str; 8] = ["baseline", "X-I", "X-C", "X-P", "X-Pk", "X-V", "X-D", "X-E"];

fn ctx() -> Option<GpuContext> {
    match GpuContext::new() {
        Ok(c) => Some(c),
        Err(e) => {
            eprintln!("no GPU: {e}");
            None
        }
    }
}

pub fn run(args: &[String]) -> ExitCode {
    let mut out: Option<PathBuf> = None;
    let mut tag = "run".to_string();
    let mut configs: Option<Vec<String>> = None;
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out-dir" => out = it.next().map(PathBuf::from),
            "--tag" => tag = it.next().cloned().unwrap_or(tag),
            "--configs" => {
                configs = it
                    .next()
                    .map(|s| s.split(',').map(|x| x.trim().to_string()).collect())
            }
            x => {
                eprintln!("unknown argument {x}");
                return ExitCode::FAILURE;
            }
        }
    }
    let Some(out) = out else {
        eprintln!("--out-dir is required (keep EXP-032 outputs apart from tracked baselines)");
        return ExitCode::FAILURE;
    };
    match args.first().map(String::as_str) {
        Some("probe") => probe(&out),
        Some("lab") => {
            let Some(ctx) = ctx() else {
                return ExitCode::FAILURE;
            };
            let study = Study::new();
            let mut o = step_out(&ctx, "lab");
            o.reference = Some(cpu_metrics(&study));
            let wanted = configs.unwrap_or_default();
            for (label, cfg) in lab_configs() {
                if !wanted.is_empty() && !wanted.contains(&label) {
                    continue;
                }
                o.metrics.push(lab_run(&ctx, &study, &label, cfg));
            }
            for c in wanted.iter().filter(|c| c.starts_with("lab:")) {
                let cfg = parse_lab(c).expect("lab config");
                o.metrics.push(lab_run(&ctx, &study, c, cfg));
            }
            write_json(&out, &format!("lab-{tag}.json"), &o);
            ExitCode::SUCCESS
        }
        Some("screen") => {
            let Some(ctx) = ctx() else {
                return ExitCode::FAILURE;
            };
            let list = configs.unwrap_or(SINGLES.iter().map(|s| s.to_string()).collect());
            let study = Study::new();
            let mut o = step_out(&ctx, "screen");
            o.reference = Some(cpu_metrics(&study));
            for c in &list {
                if let Some(rest) = c.strip_prefix("lab:") {
                    let cfg = LabCfg::ALL32.with(rest, true);
                    o.metrics.push(lab_run(&ctx, &study, c, cfg));
                    continue;
                }
                let cfg = if c == "baseline" {
                    None
                } else {
                    Some(XCfg::parse(c).unwrap_or_else(|| panic!("config {c}")))
                };
                o.metrics.push(screen_run(&ctx, &study, cfg));
            }
            write_json(&out, &format!("screen-{tag}.json"), &o);
            ExitCode::SUCCESS
        }
        Some("time") => {
            let Some(ctx) = ctx() else {
                return ExitCode::FAILURE;
            };
            let list = configs.unwrap_or(SINGLES.iter().map(|s| s.to_string()).collect());
            let full = scenario::ring_fixture(N, SEED, true);
            let dt = full.period / 16.0;
            let mut o = step_out(&ctx, "time");
            for c in &list {
                let t = if let Some(rest) = c.strip_prefix("lab:") {
                    time_lab(&ctx, &full, dt, LabCfg::ALL32.with(rest, true))
                } else if c == "baseline" {
                    time_ring(&ctx, &full, dt, None)
                } else {
                    time_ring(&ctx, &full, dt, Some(XCfg::parse(c).expect("config")))
                };
                eprintln!(
                    "  {}: {:.4} ns per tracer-step",
                    t.label, t.ns_per_tracer_step
                );
                o.timings.push(t);
            }
            write_json(&out, &format!("time-{tag}.json"), &o);
            ExitCode::SUCCESS
        }
        Some("report") => report(&out),
        _ => {
            eprintln!(
                "usage: precision probe|lab|screen|time|report --out-dir DIR [--tag T] [--configs a,b]"
            );
            ExitCode::FAILURE
        }
    }
}

// ------------------------------------------------------------------- probe

#[derive(Serialize)]
struct ProbeRow {
    range: (f64, f64),
    max_abs_sin: f64,
    max_abs_cos: f64,
    cpu_f32_max_abs_sin: f64,
    atan_max_rel: f64,
    norm_max: f64,
    norm_mean: f64,
}

#[derive(Serialize)]
struct ProbeOut {
    schema: String,
    metadata: Metadata,
    adapter: String,
    shader_f64: bool,
    trig: Vec<ProbeRow>,
    f64_math_max_err: (f64, f64),
    candidate_arith: String,
}

/// Pilot probes, made reproducible: GPU f32 transcendental accuracy, f64
/// support and software f64 accuracy, and the candidate arithmetic checks.
fn probe(out: &Path) -> ExitCode {
    let Some(ctx) = ctx() else {
        return ExitCode::FAILURE;
    };
    let mut rows = Vec::new();
    for (lo, hi) in [
        (-std::f64::consts::PI, std::f64::consts::PI),
        (0.2, 0.6),
        (-0.05, 0.05),
        (10.0, 20.0),
        (100.0, 200.0),
        (1000.0, 2000.0),
    ] {
        let n = 1 << 20;
        let x: Vec<f32> = (0..n)
            .map(|i| (lo + (hi - lo) * (i as f64 + 0.5) / n as f64) as f32)
            .collect();
        let o = cosmos_gpu::math64::trig_probe32(&ctx, &x);
        let mut r = ProbeRow {
            range: (lo, hi),
            max_abs_sin: 0.0,
            max_abs_cos: 0.0,
            cpu_f32_max_abs_sin: 0.0,
            atan_max_rel: 0.0,
            norm_max: 0.0,
            norm_mean: 0.0,
        };
        for (i, &a) in x.iter().enumerate() {
            let a64 = a as f64;
            let (s, c, t) = (o[i][0] as f64, o[i][1] as f64, o[i][2] as f64);
            r.max_abs_sin = r.max_abs_sin.max((s - a64.sin()).abs());
            r.max_abs_cos = r.max_abs_cos.max((c - a64.cos()).abs());
            r.cpu_f32_max_abs_sin = r
                .cpu_f32_max_abs_sin
                .max((a.sin() as f64 - a64.sin()).abs());
            r.atan_max_rel = r.atan_max_rel.max(((t - a64.atan()) / a64.atan()).abs());
            let d = s * s + c * c - 1.0;
            r.norm_max = r.norm_max.max(d.abs());
            r.norm_mean += d / n as f64;
        }
        rows.push(r);
    }
    let xs: Vec<f64> = (0..200_000)
        .map(|i| -1.0e4 + 2.0e4 * (i as f64 * 0.618_033_988_749_894_9).fract())
        .collect();
    let m = cosmos_gpu::math64::probe(&ctx, &xs);
    let (mut es, mut ea) = (0.0f64, 0.0f64);
    for (v, o) in xs.iter().zip(&m) {
        es = es.max((o[0] - v.sin()).abs()).max((o[1] - v.cos()).abs());
        ea = ea.max(((o[2] - v.atan()) / v.atan()).abs());
    }
    let p = ProbeOut {
        schema: "cosmos-bench/exp-032-probe/v1".into(),
        metadata: metadata::collect(),
        adapter: ctx.adapter_summary(),
        shader_f64: ctx.has_f64(),
        trig: rows,
        f64_math_max_err: (es, ea),
        candidate_arith:
            "see crates/cosmos-gpu/tests/wh_x.rs::candidate_arithmetic_survives_the_driver".into(),
    };
    std::fs::create_dir_all(out).expect("mkdir");
    std::fs::write(
        out.join("probe.json"),
        serde_json::to_string_pretty(&p).expect("json") + "\n",
    )
    .expect("write");
    eprintln!("wrote {}", out.join("probe.json").display());
    ExitCode::SUCCESS
}

// ------------------------------------------------------------------ report

fn load(dir: &Path, prefix: &str) -> Vec<StepOut> {
    let mut v = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return v;
    };
    let mut names: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
    names.sort();
    for p in names {
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        if name.starts_with(prefix) && name.ends_with(".json") {
            let s = std::fs::read_to_string(&p).expect("read");
            v.push(serde_json::from_str(&s).unwrap_or_else(|e| panic!("{name}: {e}")));
        }
    }
    v
}

fn sci(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.2e}")
    } else {
        "—".into()
    }
}

fn metrics_table(md: &mut String, ms: &[&Metrics], reference: Option<&Metrics>) {
    md.push_str("| Run | J8 (S) | G | EB | AP | Δλ p50 / p99 (rad) | A6 | A8 | Fallbacks |\n|---|---:|---:|---:|---:|---|---|---|---:|\n");
    if let Some(r) = reference {
        let _ = writeln!(
            md,
            "| {} | {} | {:.2} | {} | {} | {} / {} | — | — | — |",
            r.label,
            sci(r.j8),
            r.g,
            sci(r.eb),
            sci(r.ap),
            sci(r.dl.0),
            sci(r.dl.1)
        );
    }
    for m in ms {
        let _ = writeln!(
            md,
            "| {} | {} | {:.2} | {} | {} | {} / {} | {} | {} | {} |",
            m.label,
            sci(m.j8),
            m.g,
            sci(m.eb),
            sci(m.ap),
            sci(m.dl.0),
            sci(m.dl.1),
            if m.a6_pass { "pass" } else { "FAIL" },
            if m.a8_pass { "pass" } else { "FAIL" },
            m.fallbacks
        );
    }
}

fn shares(md: &mut String, lab: &[Metrics]) {
    let get = |l: &str| lab.iter().find(|m| m.label == l);
    let (Some(a32), Some(a64)) = (get("all32"), get("all64")) else {
        return;
    };
    md.push_str("\nShares of the all32 excess, from injection runs: excess(inj-X) / excess(all32), with excess = M(run) − M(all64). Dominant ≥ 50%, negligible < 10%.\n\n| Component | J8 share | EB share | AP share | J8 rescue gain | EB rescue gain | AP rescue gain |\n|---|---:|---:|---:|---:|---:|---:|\n");
    let ex = |m: &Metrics| (m.j8 - a64.j8, m.eb - a64.eb, m.ap - a64.ap);
    let tot = ex(a32);
    let mut sum = (0.0, 0.0, 0.0);
    for c in ["C", "P", "V", "D", "K", "I", "CK"] {
        let (Some(inj), Some(res)) = (get(&format!("inj-{c}")), get(&format!("res-{c}"))) else {
            continue;
        };
        let e = ex(inj);
        if c.len() == 1 {
            sum.0 += e.0;
            sum.1 += e.1;
            sum.2 += e.2;
        }
        let gain = |a: f64, b: f64| 1.0 - b / a;
        let _ = writeln!(
            md,
            "| {c} | {:.1}% | {:.1}% | {:.1}% | {:.1}% | {:.1}% | {:.1}% |",
            100.0 * e.0 / tot.0,
            100.0 * e.1 / tot.1,
            100.0 * e.2 / tot.2,
            100.0 * gain(a32.j8, res.j8),
            100.0 * gain(a32.eb, res.eb),
            100.0 * gain(a32.ap, res.ap),
        );
    }
    let _ = writeln!(
        md,
        "| sum of six | {:.1}% | {:.1}% | {:.1}% | | | |",
        100.0 * sum.0 / tot.0,
        100.0 * sum.1 / tot.1,
        100.0 * sum.2 / tot.2
    );
    md.push_str("\nRescue gain = 1 − M(res-X)/M(all32): the fraction of the all32 value removed by computing X alone in f64.\n");
}

fn fig_series(
    dir: &Path,
    name: &str,
    title: &str,
    y: &str,
    ms: &[&Metrics],
    f: impl Fn(&Metrics) -> Vec<(f64, f64)>,
    reference: Option<&Metrics>,
) {
    let mut p = Plot::new(title, "time (moon periods)", y);
    p.log_y = true;
    p.markers = true;
    for (i, m) in ms.iter().enumerate() {
        let s = Series::new(m.label.clone(), f(m), PALETTE[i % PALETTE.len()]);
        p.series
            .push(if i >= PALETTE.len() { s.dashed() } else { s });
    }
    if let Some(r) = reference {
        p.series.push(
            Series::new(r.label.clone(), f(r), "#000000")
                .dashed()
                .thin(),
        );
    }
    p.save(&dir.join(name));
}

fn report(dir: &Path) -> ExitCode {
    let probe: Option<serde_json::Value> = std::fs::read_to_string(dir.join("probe/probe.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());
    let labs = load(&dir.join("lab"), "lab-");
    let screens = load(&dir.join("screen"), "screen-");
    let times = load(&dir.join("time"), "time-");
    let mut md = String::from(
        "# EXP-032 results (generated)\n\nGenerated by `cosmos-bench precision report` from the JSON files in this directory. Protocol: [fp32-precision-protocol.md](../../../docs/validation/fp32-precision-protocol.md). Interpretation: [fp32-precision.md](../../../docs/validation/fp32-precision.md).\n\nMetric definitions (protocol Part 1): J8 = median relative Jacobi drift on S at 8,000 periods; G = J8 / median at 1,000.37; EB = max |ē_GPU/ē_CPU − 1| over the 3:2, 4:3 and control bands of S and all snapshots; AP = p99 per-tracer |Δa|/a on S at 8,000; Δλ = longitude difference to CPU f64 WH at 8,000. A6/A8 use the original formulas and thresholds; for lab runs A8 is evaluated over S (32,768 tracers) instead of 10⁶.\n\n",
    );
    if let Some(p) = &probe {
        md.push_str("## Pilot probes\n\n| Argument range | max \\|Δsin\\| | max \\|Δcos\\| | CPU f32 max \\|Δsin\\| | atan max rel | max \\|s²+c²−1\\| | mean s²+c²−1 |\n|---|---:|---:|---:|---:|---:|---:|\n");
        for r in p["trig"].as_array().into_iter().flatten() {
            let f = |k: &str| r[k].as_f64().unwrap_or(f64::NAN);
            let _ = writeln!(
                md,
                "| [{:.3}, {:.3}] | {} | {} | {} | {} | {} | {} |",
                r["range"][0].as_f64().unwrap_or(0.0),
                r["range"][1].as_f64().unwrap_or(0.0),
                sci(f("max_abs_sin")),
                sci(f("max_abs_cos")),
                sci(f("cpu_f32_max_abs_sin")),
                sci(f("atan_max_rel")),
                sci(f("norm_max")),
                sci(f("norm_mean"))
            );
        }
        let _ = writeln!(
            md,
            "\nSHADER_F64: {}. Software f64 sin/cos/atan on the GPU, max error over 2×10⁵ arguments in [−10⁴, 10⁴]: {} absolute (sin, cos), {} relative (atan).\n",
            p["shader_f64"],
            sci(p["f64_math_max_err"][0].as_f64().unwrap_or(f64::NAN)),
            sci(p["f64_math_max_err"][1].as_f64().unwrap_or(f64::NAN))
        );
    }
    let mut lab_all: Vec<Metrics> = labs.iter().flat_map(|l| l.metrics.clone()).collect();
    lab_all.dedup_by(|a, b| a.label == b.label);
    let lab_ref = labs.first().and_then(|l| l.reference.clone());
    if !lab_all.is_empty() {
        md.push_str("## Part 1: attribution (lab kernel, S = 32,768 tracers)\n\n");
        let refs: Vec<&Metrics> = lab_all.iter().collect();
        metrics_table(&mut md, &refs, lab_ref.as_ref());
        shares(&mut md, &lab_all);
        let pick = |names: &[&str]| -> Vec<&Metrics> {
            names
                .iter()
                .filter_map(|n| lab_all.iter().find(|m| m.label == *n))
                .collect()
        };
        let main = pick(&[
            "all32", "all64", "inj-C", "inj-P", "inj-V", "inj-D", "inj-K", "inj-I",
        ]);
        fig_series(
            dir,
            "fig-p1-lab-jacobi.svg",
            "Lab injections: median Jacobi drift on S",
            "median |ΔC/C|",
            &main,
            |m| {
                m.snapshots
                    .iter()
                    .zip(&m.jac_s)
                    .map(|(t, j)| (*t, j.0))
                    .collect()
            },
            lab_ref.as_ref(),
        );
        fig_series(
            dir,
            "fig-p2-lab-ap.svg",
            "Lab injections: p99 per-tracer |Δa|/a vs CPU f64 WH",
            "p99 |Δa|/a",
            &main,
            |m| {
                m.snapshots
                    .iter()
                    .zip(&m.ap_series)
                    .map(|(t, a)| (*t, a.max(1e-16)))
                    .collect()
            },
            None,
        );
        fig_series(
            dir,
            "fig-p3-lab-eb.svg",
            "Lab injections: 3:2 band mean e bias",
            "|ē_GPU/ē_CPU − 1| (3:2)",
            &main,
            |m| {
                m.eb_series
                    .iter()
                    .filter(|x| x.0 == "3:2")
                    .map(|x| (x.1, x.2.abs().max(1e-9)))
                    .collect()
            },
            None,
        );
    }
    let mut scr: Vec<Metrics> = screens.iter().flat_map(|l| l.metrics.clone()).collect();
    scr.dedup_by(|a, b| a.label == b.label);
    let scr_ref = screens.first().and_then(|l| l.reference.clone());
    if !scr.is_empty() {
        md.push_str("\n## Part 2: candidates (G1 seed 20261217, 10⁶ tracers; metrics on S, A8 over 10⁶)\n\n");
        let refs: Vec<&Metrics> = scr.iter().collect();
        metrics_table(&mut md, &refs, scr_ref.as_ref());
        md.push_str("\n### A6 and A8 detail\n\n");
        for m in &scr {
            let _ = writeln!(
                md,
                "- **{}** — A6 {}: {}. A8 {}: {}",
                m.label,
                if m.a6_pass { "pass" } else { "FAIL" },
                m.a6_detail,
                if m.a8_pass { "pass" } else { "FAIL" },
                m.a8_detail
            );
        }
        let f32s: Vec<&Metrics> = scr.iter().filter(|m| m.kind == "screen").collect();
        fig_series(
            dir,
            "fig-p4-screen-jacobi.svg",
            "Candidates: median Jacobi drift over 10⁶ tracers",
            "median |ΔC/C|",
            &f32s,
            |m| {
                m.snapshots
                    .iter()
                    .zip(m.jac_all.as_ref().unwrap())
                    .map(|(t, j)| (*t, j.0))
                    .collect()
            },
            None,
        );
        fig_series(
            dir,
            "fig-p5-screen-ap.svg",
            "Candidates: p99 per-tracer |Δa|/a on S",
            "p99 |Δa|/a",
            &f32s,
            |m| {
                m.snapshots
                    .iter()
                    .zip(&m.ap_series)
                    .map(|(t, a)| (*t, a.max(1e-16)))
                    .collect()
            },
            scr_ref.as_ref(),
        );
        fig_series(
            dir,
            "fig-p6-screen-eb.svg",
            "Candidates: 3:2 band mean e bias on S",
            "|ē_GPU/ē_CPU − 1| (3:2)",
            &f32s,
            |m| {
                m.eb_series
                    .iter()
                    .filter(|x| x.0 == "3:2")
                    .map(|x| (x.1, x.2.abs().max(1e-9)))
                    .collect()
            },
            None,
        );
    }
    let tim: Vec<Timing> = times.iter().flat_map(|t| t.timings.clone()).collect();
    if !tim.is_empty() {
        let base = tim
            .iter()
            .find(|t| t.label.starts_with("baseline"))
            .map(|t| t.ns_per_tracer_step);
        md.push_str("\n## Part 3: cost (10⁶ tracers, device time from timestamp queries)\n\n| Configuration | ns per tracer-step | × baseline | repetitions | steps per dispatch | bytes per tracer |\n|---|---:|---:|---|---:|---:|\n");
        for t in &tim {
            let _ = writeln!(
                md,
                "| {} | {:.4} | {} | {} | {} | {} |",
                t.label,
                t.ns_per_tracer_step,
                base.map(|b| format!("{:.2}", t.ns_per_tracer_step / b))
                    .unwrap_or("—".into()),
                t.reps
                    .iter()
                    .map(|x| format!("{x:.4}"))
                    .collect::<Vec<_>>()
                    .join(", "),
                t.steps_per_dispatch,
                t.bytes_per_tracer
            );
        }
    }
    std::fs::write(dir.join("results.md"), &md).expect("write");
    print!("{md}");
    eprintln!("wrote {}", dir.join("results.md").display());
    ExitCode::SUCCESS
}
