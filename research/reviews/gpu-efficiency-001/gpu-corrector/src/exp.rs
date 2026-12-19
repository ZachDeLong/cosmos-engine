//! EXP-041 suites. See docs/validation/gpu-corrector-protocol.md.

use crate::integrate::Method as RMethod;
use crate::lane::{self, Tracer};
use crate::orbit::{elements as oel, wrap};
use crate::sim::{Ens, Op, corrector, rk4_restricted};
use crate::study::{self, Cfg, EditMode, Kind, RunSpec, St};
use cosmos_core::Vec3;
use cosmos_core::scenario::{self, RING_MOON_MASS, RING_PLANET_MASS, Scenario};
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::RingSim;
use cosmos_gpu::wh_x::{XCfg, x_init};
use cosmos_reference::lanes as rl;
use cosmos_reference::wh::{TwoBody, WhTracers};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

pub const SEEDS: [u64; 5] = [20261217, 83001737, 70707071, 11235813, 90210417];
pub const N_FULL: usize = 1_000_000;
pub const CHUNK: u64 = 2048;
pub const CORR: u32 = 5;
pub const HOP_DIV: f64 = 256.0;
pub const KERNEL: &str = "X-D+X-E";
pub const SCAN_N: usize = 8192;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GCfg {
    pub name: &'static str,
    pub spp: u64,
    /// None: frozen production wh_polar (RingSim::new).
    pub xde: bool,
    pub gb: bool,
    pub primary: bool,
}

pub fn gpu_cfgs() -> Vec<GCfg> {
    vec![
        GCfg { name: "WP16", spp: 16, xde: false, gb: false, primary: false },
        GCfg { name: "XDE16", spp: 16, xde: true, gb: false, primary: false },
        GCfg { name: "XDE16-GB", spp: 16, xde: true, gb: true, primary: true },
        GCfg { name: "WP16-GB", spp: 16, xde: false, gb: true, primary: false },
        GCfg { name: "XDE12-GB", spp: 12, xde: true, gb: true, primary: false },
    ]
}

// ------------------------------------------------------------------ args

pub struct Args {
    pub suite: String,
    pub out: PathBuf,
    pub threads: usize,
    pub seeds: Vec<u64>,
    pub dev: bool,
}

fn args() -> Args {
    let mut it = std::env::args().skip(1);
    let mut a = Args {
        suite: it.next().unwrap_or_default(),
        out: PathBuf::from("out"),
        threads: 16,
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
        "timing" => timing(&a),
        "scan" => scan(&a),
        _ => {
            eprintln!("usage: gpu-corrector verify|main|timing|scan --out DIR [--threads N] [--seeds a,b] [--dev 1]");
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

fn sh(cmd: &str, args: &[&str]) -> String {
    std::process::Command::new(cmd)
        .args(args)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn gpu_state() -> String {
    sh(
        "nvidia-smi",
        &["--query-gpu=name,driver_version,utilization.gpu,power.draw,clocks.sm,temperature.gpu", "--format=csv,noheader"],
    )
}

fn header(title: &str, a: &Args, ctx: Option<&GpuContext>) -> String {
    let dirty = sh("git", &["status", "--porcelain", "--", ":/research/reviews/gpu-efficiency-001/gpu-corrector"]);
    format!(
        "# {title}\n\nEXP-041 producer `gpu-corrector`, {} CPU threads. HEAD `{}`; producer directory {}. Adapter: {}. nvidia-smi at start: {}.{}\n\n",
        a.threads,
        sh("git", &["rev-parse", "HEAD"]),
        if dirty.is_empty() { "clean" } else { "DIRTY" },
        ctx.map(|c| c.adapter_summary()).unwrap_or_else(|| "–".into()),
        gpu_state(),
        if a.dev { " **DEV MODE: not evidence.**" } else { "" }
    )
}

// ------------------------------------------------------------------ helpers

fn v3(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}
fn tov(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}
fn el(s: &St) -> crate::orbit::Elements {
    oel(RING_PLANET_MASS, v3(s.0), v3(s.1))
}
pub fn q(v: &[f64], p: f64) -> f64 {
    study::q(v, p)
}
fn fmt(x: f64) -> String {
    if x.is_nan() { "–".into() } else { format!("{x:.3e}") }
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

/// Band mean e over the tracers of `band` (cosmos-bench lanes::band_mean_e
/// formula: osculating e about the planet, arithmetic mean).
fn band_mean_e(s: &[St], tr: &[Tracer], band: &str) -> f64 {
    let idx: Vec<usize> = (0..tr.len()).filter(|&i| tr[i].band == band).collect();
    idx.iter().map(|&i| rl::elements(RING_PLANET_MASS, s[i].0, s[i].1).1).sum::<f64>() / idx.len() as f64
}

/// The original A6 (cosmos-bench lanes::a6_a8): band means of 3:2, 4:3 and
/// controls within max(5%, 2e-5), and per-tracer p99 |Δa|/a < 1e-4, over
/// the 256-tracer subset, at one snapshot. Returns (pass, p99).
fn a6(gpu: &[St], cpu: &[St], tr: &[Tracer]) -> (bool, f64, Vec<(String, f64, f64)>) {
    let n = tr.iter().filter(|t| t.band != "2:1").count();
    let mut ok = true;
    let mut bands = Vec::new();
    for b in ["3:2", "4:3", "control"] {
        let g = band_mean_e(&gpu[..n], &tr[..n], b);
        let c = band_mean_e(&cpu[..n], &tr[..n], b);
        ok &= (g - c).abs() <= (0.05 * c.abs()).max(2e-5);
        bands.push((b.to_string(), g, c));
    }
    let da: Vec<f64> = (0..n)
        .map(|i| {
            let ag = rl::elements(RING_PLANET_MASS, gpu[i].0, gpu[i].1).0;
            let ac = rl::elements(RING_PLANET_MASS, cpu[i].0, cpu[i].1).0;
            ((ag - ac) / ac).abs()
        })
        .collect();
    let mut s = da.clone();
    let (_, p99, _) = rl::tails(&mut s);
    ok &= p99 < 1e-4;
    (ok, p99, bands)
}

fn jacobi_rel(tb: &TwoBody, t: f64, r: &[Vec3], v: &[Vec3], c0: &[f64], threads: usize) -> Vec<f64> {
    let ((rp, vp), (rm, _)) = tb.states(t).expect("two-body");
    let omega = tb.orbit.n;
    let n = r.len();
    let k = threads.max(1);
    let out: Mutex<Vec<Vec<f64>>> = Mutex::new(vec![Vec::new(); k]);
    std::thread::scope(|s| {
        for c in 0..k {
            let out = &out;
            s.spawn(move || {
                let (lo, hi) = (c * n / k, (c + 1) * n / k);
                let v_: Vec<f64> = (lo..hi)
                    .map(|i| {
                        let cj = rl::jacobi(omega, (tb.gm_central, tb.gm_secondary), r[i] + rp, v[i] + vp, rp, rm);
                        ((cj - c0[i]) / c0[i]).abs()
                    })
                    .collect();
                out.lock().unwrap()[c] = v_;
            });
        }
    });
    out.into_inner().unwrap().concat()
}

fn hop(gm_c: f64, moon: Option<TwoBody>, r: &mut [Vec3], v: &mut [Vec3], t0: f64, tau: f64, dt16: f64) {
    if tau == 0.0 {
        return;
    }
    let n = ((tau.abs() / (dt16 / HOP_DIV)).ceil() as u64).max(1);
    rk4_restricted(gm_c, moon, r, v, t0, tau / n as f64, n);
}

/// The G-B transform (EXP-038 Kind::InB initialisation, operation for
/// operation): real(−Δt/2) by the RK4 hop, C₅ at −Δt/2, then D(½), K(½).
/// Returns planet-centred states for the production grid at t = 0.
pub fn gb_transform(gm_c: f64, moon: TwoBody, r: &[Vec3], v: &[Vec3], dt: f64, dt16: f64, threads: usize) -> (Vec<Vec3>, Vec<Vec3>) {
    let n = r.len();
    let k = threads.max(1).min(n.max(1));
    let out: Mutex<Vec<Option<(Vec<Vec3>, Vec<Vec3>)>>> = Mutex::new(vec![None; k]);
    std::thread::scope(|s| {
        for c in 0..k {
            let out = &out;
            s.spawn(move || {
                let (lo, hi) = (c * n / k, (c + 1) * n / k);
                let mut e = Ens::new(gm_c, Some(moon), r[lo..hi].to_vec(), v[lo..hi].to_vec(), dt);
                hop(gm_c, Some(moon), &mut e.r, &mut e.v, 0.0, -0.5 * dt, dt16);
                e.base = -0.5;
                e.apply_closed(&corrector(CORR, 1.0));
                e.apply(Op::D(0.5));
                e.apply(Op::K(0.5));
                out.lock().unwrap()[c] = Some((e.r, e.v));
            });
        }
    });
    let parts = out.into_inner().unwrap();
    let mut rr = Vec::with_capacity(n);
    let mut vv = Vec::with_capacity(n);
    for p in parts {
        let (a, b) = p.unwrap();
        rr.extend(a);
        vv.extend(b);
    }
    (rr, vv)
}

/// A scenario whose planet-centred tracer states are (r, v).
fn with_states(full: &Scenario, r: &[Vec3], v: &[Vec3]) -> Scenario {
    let mut s = full.clone();
    let (p0, v0) = (full.state.massive.pos[0], full.state.massive.vel[0]);
    s.state.tracers.pos = r.iter().map(|x| *x + p0).collect();
    s.state.tracers.vel = v.iter().map(|x| *x + v0).collect();
    s
}

fn grid_index(t: f64, dt: f64) -> u64 {
    let x = t / dt;
    let k = x.round();
    if (k * dt - t).abs() <= 1e-12 * t.abs().max(1.0) { k as u64 } else { x.floor() as u64 }
}

pub struct GpuOut {
    /// Planet-centred f64 states of the tracked slots at each epoch time
    /// (hopped from the grid point when off-grid).
    pub tracked: Vec<Vec<St>>,
    /// Jacobi |ΔC/C| median and p99 over all tracers at each epoch.
    pub jac: Vec<(f64, f64)>,
    pub nonfinite: Vec<usize>,
    /// Zero-step drawable output of the tracked slots (before any step).
    pub zero: Vec<St>,
    pub init_s: f64,
    pub run_s: f64,
    pub summary: String,
}

/// One GPU run of `sc` (all tracers) with outputs at `times`.
#[allow(clippy::too_many_arguments)]
pub fn gpu_run(ctx: &GpuContext, sc: &Scenario, g: &GCfg, times: &[f64], step16: Option<&[u64]>, tracked: &[usize], c0: &[f64], tb0: &TwoBody, dt16: f64, threads: usize) -> GpuOut {
    let client = &ctx.client;
    let dt = sc.period / g.spp as f64;
    let hill = (RING_MOON_MASS / (3.0 * RING_PLANET_MASS)).cbrt();
    let t0 = Instant::now();
    let mut sim = if g.xde {
        RingSim::new_x(ctx, sc, dt, 3.0 * hill, XCfg::parse(KERNEL).unwrap()).expect("sim")
    } else {
        RingSim::new(ctx, sc, dt, 3.0 * hill).expect("sim")
    };
    cubecl::future::block_on(client.sync()).expect("sync");
    let init_s = t0.elapsed().as_secs_f64();
    let to = |p: &[f32; 4], v: &[f32; 4]| (Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64), Vec3::new(v[0] as f64, v[1] as f64, v[2] as f64));
    let (p, v) = sim.read_outputs(client);
    let zero: Vec<St> = tracked.iter().map(|&i| to(&p[i], &v[i])).collect();
    let tr = Instant::now();
    let mut out = GpuOut {
        tracked: Vec::new(),
        jac: Vec::new(),
        nonfinite: Vec::new(),
        zero,
        init_s,
        run_s: 0.0,
        summary: String::new(),
    };
    for (e, &t) in times.iter().enumerate() {
        let k = match (g.spp, step16) {
            (16, Some(s)) => s[e],
            _ => grid_index(t, dt),
        };
        while sim.step < k {
            sim.advance(client, (k - sim.step).min(CHUNK));
        }
        let (p, v) = sim.read_outputs(client);
        let rs: Vec<Vec3> = p.iter().map(|x| Vec3::new(x[0] as f64, x[1] as f64, x[2] as f64)).collect();
        let vs: Vec<Vec3> = v.iter().map(|x| Vec3::new(x[0] as f64, x[1] as f64, x[2] as f64)).collect();
        out.nonfinite.push(rs.iter().zip(&vs).filter(|(a, b)| !(a.is_finite() && b.is_finite())).count());
        let tg = k as f64 * dt;
        let j = jacobi_rel(tb0, tg, &rs, &vs, c0, threads);
        out.jac.push((q(&j, 0.5), q(&j, 0.99)));
        let mut tr_r: Vec<Vec3> = tracked.iter().map(|&i| rs[i]).collect();
        let mut tr_v: Vec<Vec3> = tracked.iter().map(|&i| vs[i]).collect();
        let tau = if (t - tg).abs() <= 1e-12 * t.abs().max(1.0) { 0.0 } else { t - tg };
        hop(tb0.gm_central, Some(sim.two_body), &mut tr_r, &mut tr_v, tg, tau, dt16);
        out.tracked.push(tr_r.into_iter().zip(tr_v).collect());
    }
    out.run_s = tr.elapsed().as_secs_f64();
    let s = sim.summary(client);
    out.summary = format!("{s:?}");
    out
}

// ------------------------------------------------------------------ verify

/// V1–V4: reproduction of the archived baselines and of EXP-038's G-B.
fn verify(a: &Args) {
    let ctx = GpuContext::new().expect("GPU");
    let mut md = header("EXP-041 verification", a, Some(&ctx));
    let seed = SEEDS[0];
    let smp = study::sample(seed, false);
    let n_ref = smp.n_ref;
    let tr = &smp.tracers[..n_ref];
    let times: Vec<f64> = smp.epochs.iter().map(|e| e.t).collect();
    let steps: Vec<u64> = smp.epochs.iter().map(|e| e.step16).collect();
    // V4: CPU WH16 on R reproduces the lane baseline's cpu_wh band means.
    let cpu = cpu_series(&smp, Kind::Wh, 16, &times, a.threads, false);
    let wh = WhTracers::new(&smp.full.state, &smp.full.force, smp.dt16).unwrap();
    let tb0 = wh.perturber.unwrap();
    let c0: Vec<f64> = (0..N_FULL).map(|i| rl::jacobi_planet_centred(&tb0, 0.0, wh.r[i], wh.v[i])).collect();
    let slots: Vec<usize> = tr.iter().map(|t| t.slot).collect();
    // V1, V2: production wh_polar and X-D+X-E reproduce the archived per-tracer p99 (GPU vs CPU WH, 256 subset).
    let base_p99 = [2.981294399559969e-06, 6.482640618318346e-06, 2.5481789808275278e-05, 8.2053074089122e-05, 0.00037384744437676045, 0.0004047263507106138];
    let xde_p99 = [8.835991846200562e-07, 1.2231750900090116e-06, 3.2115089906259945e-06, 8.13405107245786e-06, 3.422127925280506e-05, 2.9246144436535246e-05];
    for (g, refv, label, src) in [
        (gpu_cfgs()[0], base_p99, "V1 production wh_polar", "baselines/phase2b-lanes.json"),
        (gpu_cfgs()[1], xde_p99, "V2 X-D+X-E", "research/archive/EXP-032/rerun/phase2b-lanes.json"),
    ] {
        let o = gpu_run(&ctx, &smp.full, &g, &times, Some(&steps), &slots, &c0, &tb0, smp.dt16, a.threads);
        let mut worst = 0.0f64;
        let mut vals = Vec::new();
        for k in 0..times.len() {
            let (_, p99, _) = a6(&o.tracked[k], &cpu[k], tr);
            worst = worst.max((p99 / refv[k] - 1.0).abs());
            vals.push(format!("{p99:.4e}"));
        }
        let _ = writeln!(md, "{label}: per-tracer p99 |Δa|/a (GPU vs CPU WH16, 256 subset) by epoch {}; max relative difference from {src}: {worst:.2e} ({})", vals.join(", "), if worst <= 0.01 { "pass" } else { "FAIL" });
    }
    // V3: the G-B transform equals EXP-038 IN16-B's initialisation.
    let gbr = gb_transform(smp.gm_c, smp.moon, &smp.r0[..n_ref], &smp.v0[..n_ref], smp.dt16, smp.dt16, a.threads);
    let mut wh_gb = WhTracers::new(&subset_scenario(&smp.full, &slots, Some(&gbr)).state, &smp.full.force, smp.dt16).unwrap();
    while wh_gb.step < smp.epochs[0].step16 {
        wh_gb.step();
    }
    let inb = cpu_series(&smp, Kind::InB, 16, &times[..1], a.threads, false);
    let d = (0..n_ref).map(|i| (wh_gb.r[i] - inb[0][i].0).norm()).fold(0.0, f64::max);
    let _ = writeln!(md, "V3 G-B transform then CPU WH16 to epoch 500 against EXP-038 IN16-B at 500: max |Δr| {d:.2e} ({})", if d == 0.0 { "bitwise, pass" } else { "FAIL" });
    save(&a.out, "verify.md", &md);
}

/// Subset scenario of `slots`, optionally with planet-centred states replaced.
fn subset_scenario(full: &Scenario, slots: &[usize], states: Option<&(Vec<Vec3>, Vec<Vec3>)>) -> Scenario {
    let mut s = full.clone();
    let t = &full.state.tracers;
    s.state.tracers.id = slots.iter().map(|&i| t.id[i]).collect();
    s.state.tracers.pos = slots.iter().map(|&i| t.pos[i]).collect();
    s.state.tracers.vel = slots.iter().map(|&i| t.vel[i]).collect();
    if let Some((r, v)) = states {
        let (p0, v0) = (full.state.massive.pos[0], full.state.massive.vel[0]);
        s.state.tracers.pos = r.iter().map(|x| *x + p0).collect();
        s.state.tracers.vel = v.iter().map(|x| *x + v0).collect();
    }
    s
}

/// CPU f64 series on R via the EXP-038 producer; `full` selects FULL output.
fn cpu_series(smp: &study::Sample, kind: Kind, spp: u64, times: &[f64], threads: usize, full: bool) -> Vec<Vec<St>> {
    let n = smp.n_ref;
    let spec = RunSpec {
        gm_c: smp.gm_c,
        moon: smp.moon,
        r0: &smp.r0[..n],
        v0: &smp.v0[..n],
        period: smp.full.period,
        dt16: smp.dt16,
        cfg: Cfg { name: "cpu", spp, kind },
        times,
        edits: &[],
        mode: EditMode::Naive,
    };
    let o = study::run(&spec, threads);
    if full { o.full.unwrap() } else { o.main }
}

// ------------------------------------------------------------------ main

fn main_suite(a: &Args) {
    let ctx = GpuContext::new().expect("GPU");
    let mut md = header("EXP-041 main suite", a, Some(&ctx));
    let mut csv = String::from("seed,series,ref,epoch,dl_p50,dl_p99,dl_max,da_p50,da_p99,da_max,de_p99,e32,e43,ectl,e21,a6_wh16,a6_wh16_p99,a6_full16,a6_full16_p99,jac_med,jac_p99,nonfinite\n");
    let mut runs = String::from("seed,series,init_s,run_s,summary\n");
    let mut cpuj = String::from("seed,ref,epoch,subset_jac_med\n");
    for &seed in &a.seeds {
        let smp = study::sample(seed, false);
        let n_ref = smp.n_ref;
        let tr = &smp.tracers[..n_ref];
        let mut times: Vec<f64> = smp.epochs.iter().map(|e| e.t).collect();
        let mut steps: Vec<u64> = smp.epochs.iter().map(|e| e.step16).collect();
        if a.dev {
            times.truncate(2);
            steps.truncate(2);
        }
        let r0n: Vec<f64> = smp.r0.iter().map(|x| x.norm()).collect();
        let tt = Instant::now();
        let rad = lane::reference_all(smp.bin, tr, RMethod::Radau(1e-9), &times, false, a.threads);
        let refs: Vec<Vec<St>> = (0..times.len()).map(|k| rad.iter().map(|r| (tov(r.samples[k].r), tov(r.samples[k].v))).collect()).collect();
        let cpu_wh = cpu_series(&smp, Kind::Wh, 16, &times, a.threads, false);
        let cpu_full = cpu_series(&smp, Kind::InA, 16, &times, a.threads, true);
        eprintln!("seed {seed}: references {:.0} s", tt.elapsed().as_secs_f64());
        // CPU subset Jacobi medians (A8 CPU clause; G4).
        let tb_s = smp.moon;
        let c0_ref: Vec<f64> = (0..n_ref).map(|i| rl::jacobi_planet_centred(&tb_s, 0.0, smp.r0[i], smp.v0[i])).collect();
        let n6 = tr.iter().filter(|t| t.band != "2:1").count();
        let mut g4 = true;
        let mut wh_clause = true;
        for (k, &t) in times.iter().enumerate() {
            for (label, s) in [("CPU WH16", &cpu_wh[k]), ("CPU FULL16", &cpu_full[k])] {
                let j: Vec<f64> = (0..n6).map(|i| ((rl::jacobi_planet_centred(&tb_s, t, s[i].0, s[i].1) - c0_ref[i]) / c0_ref[i]).abs()).collect();
                let m = q(&j, 0.5);
                if label == "CPU FULL16" {
                    g4 &= m < 1e-8;
                } else {
                    wh_clause &= m < 1e-8;
                }
                let _ = writeln!(cpuj, "{seed},{label},{},{m:e}", smp.epochs[k].periods);
            }
        }
        // All tracers: physical initial states and Jacobi constants.
        let wh = WhTracers::new(&smp.full.state, &smp.full.force, smp.dt16).unwrap();
        let tb0 = wh.perturber.unwrap();
        let c0: Vec<f64> = (0..N_FULL).map(|i| rl::jacobi_planet_centred(&tb0, 0.0, wh.r[i], wh.v[i])).collect();
        let slots: Vec<usize> = tr.iter().map(|t| t.slot).collect();
        let _ = writeln!(md, "## Seed {seed}\n\nCPU subset (256) Jacobi median < 1e-8 at every epoch: CPU WH16 {}, CPU FULL16 {}.\n\n| Series | Ref | Epoch | p50 Δλ | p99 Δλ | max Δλ | p99 Δa/a | max Δa/a | p99 Δe | ē 3:2 | ē 4:3 | ē ctl | ē 2:1 | A6 vs WH16 | A6 vs FULL16 | Jac med | Jac p99 | non-finite |\n|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|---:|---:|---:|", if wh_clause { "yes" } else { "no" }, if g4 { "yes" } else { "no" });
        let mut gb_cache: Option<(Vec<Vec3>, Vec<Vec3>)> = None;
        for g in gpu_cfgs() {
            let sc = if g.gb {
                let dt = smp.full.period / g.spp as f64;
                let st = if g.spp == 16 {
                    if gb_cache.is_none() {
                        gb_cache = Some(gb_transform(wh.gm_central, tb0, &wh.r, &wh.v, dt, smp.dt16, a.threads));
                    }
                    gb_cache.clone().unwrap()
                } else {
                    gb_transform(wh.gm_central, tb0, &wh.r, &wh.v, dt, smp.dt16, a.threads)
                };
                with_states(&smp.full, &st.0, &st.1)
            } else {
                smp.full.clone()
            };
            let t = Instant::now();
            let o = gpu_run(&ctx, &sc, &g, &times, Some(&steps), &slots, &c0, &tb0, smp.dt16, a.threads);
            eprintln!("seed {seed}: {} {:.0} s", g.name, t.elapsed().as_secs_f64());
            let _ = writeln!(runs, "{seed},{},{:.3},{:.3},\"{}\"", g.name, o.init_s, o.run_s, o.summary);
            for (k, e) in smp.epochs.iter().take(times.len()).enumerate() {
                let st = &o.tracked[k];
                for (rname, rs) in [("Radau", &refs[k]), ("CPU WH16", &cpu_wh[k]), ("CPU FULL16", &cpu_full[k])] {
                    let p = per_tracer(st, rs, &r0n[..n_ref]);
                    let be = |b: &str| (band_mean_e(st, tr, b) / band_mean_e(rs, tr, b) - 1.0).abs();
                    let (a6w, a6wp, _) = a6(st, &cpu_wh[k], tr);
                    let (a6f, a6fp, _) = a6(st, &cpu_full[k], tr);
                    let (jm, jp) = o.jac[k];
                    if rname == "Radau" {
                        let _ = writeln!(md, "| {} | {rname} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} ({}) | {} ({}) | {} | {} | {} |", g.name, e.periods, fmt(q(&p.dl, 0.5)), fmt(q(&p.dl, 0.99)), fmt(q(&p.dl, 1.0)), fmt(q(&p.da, 0.99)), fmt(q(&p.da, 1.0)), fmt(q(&p.de, 0.99)), fmt(be("3:2")), fmt(be("4:3")), fmt(be("control")), fmt(be("2:1")), if a6w { "pass" } else { "FAIL" }, fmt(a6wp), if a6f { "pass" } else { "FAIL" }, fmt(a6fp), fmt(jm), fmt(jp), o.nonfinite[k]);
                    }
                    let _ = writeln!(csv, "{seed},{},{rname},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}", g.name, e.periods, q(&p.dl, 0.5), q(&p.dl, 0.99), q(&p.dl, 1.0), q(&p.da, 0.5), q(&p.da, 0.99), q(&p.da, 1.0), q(&p.de, 0.99), be("3:2"), be("4:3"), be("control"), be("2:1"), a6w, a6wp, a6f, a6fp, jm, jp, o.nonfinite[k]);
                }
            }
            // G7: representation of the G-B state, all tracers (16 spp only).
            if g.gb && g.spp == 16 && g.xde {
                let (gr, gv) = gb_cache.clone().unwrap();
                let rep = representation(&smp, &wh, &gr, &gv, smp.dt16);
                let zr: Vec<f64> = (0..n_ref).map(|i| (o.zero[i].0 - gr[slots[i]]).norm() / gr[slots[i]].norm()).collect();
                let _ = writeln!(md, "\nG7 representation for {} (seed {seed}, all {N_FULL} tracers): {rep}. GPU zero-step drawable against the intended G-B state (R tracers): p99 |Δr|/r₀ {}, max {}.\n", g.name, fmt(q(&zr, 0.99)), fmt(q(&zr, 1.0)));
                let _ = writeln!(csv, "{seed},{},G7-zero-step,0,,{},{},,,,,,,,,,,,,,,", g.name, q(&zr, 0.99), q(&zr, 1.0));
            }
        }
        md.push('\n');
        save(&a.out, "main.md", &md);
        save(&a.out, "main.csv", &csv);
        save(&a.out, "runs.csv", &runs);
        save(&a.out, "cpu-jacobi.csv", &cpuj);
    }
}

/// G7: x_init (X-D+X-E) of the G-B states, reconstructed in f64.
fn representation(smp: &study::Sample, wh_phys: &WhTracers, gr: &[Vec3], gv: &[Vec3], dt: f64) -> String {
    let mut wh = WhTracers::new(&smp.full.state, &smp.full.force, dt).unwrap();
    wh.r = gr.to_vec();
    wh.v = gv.to_vec();
    let xi = x_init(&wh, dt, XCfg::parse(KERNEL).unwrap()).expect("x_init");
    let n = gr.len();
    let tau = std::f64::consts::TAU;
    let mut dr32 = Vec::with_capacity(n);
    let mut dr24 = Vec::with_capacity(n);
    let mut dn_rep = Vec::with_capacity(n);
    let mut dn_corr = Vec::with_capacity(n);
    for i in 0..n {
        let (r0f, vcf, hf) = (xi.params[4 * i] as f64, xi.params[4 * i + 1] as f64, xi.params[4 * i + 2] as f64);
        let (di, dv, es, ph) = (xi.state[4 * i] as f64, xi.state[4 * i + 1] as f64, xi.state[4 * i + 2] as f64, xi.state[4 * i + 3] as f64);
        let (turn0, rate) = (xi.clock[2 * i], xi.clock[2 * i + 1]);
        let ia = 1.0 + di;
        let u = es / ia.sqrt();
        let w = (1.0 + dv - u * u).sqrt() - 1.0;
        for kernel in [false, true] {
            let clock = if kernel {
                ((turn0.wrapping_add(2147483648u32) >> 8) as f64) * tau / 16_777_216.0 - std::f64::consts::PI
            } else {
                turn0 as f64 * tau / 4294967296.0
            };
            let th = clock + ph;
            let (s, c) = th.sin_cos();
            let x = Vec3::new(r0f * c, r0f * s, 0.0);
            let d = (x - gr[i]).norm() / gr[i].norm();
            if kernel { dr24.push(d) } else { dr32.push(d) }
        }
        let _ = (vcf, u, w);
        let a_int = rl::elements(1.0, gr[i], gv[i]).0;
        let omega = rate as f64 * tau / 4294967296.0 + hf * (ia.powf(1.5) - 1.0);
        dn_rep.push(omega / dt / a_int.powf(-1.5) - 1.0);
        let a_phys = rl::elements(1.0, wh_phys.r[i], wh_phys.v[i]).0;
        dn_corr.push((a_phys / a_int).powf(1.5) - 1.0);
    }
    let rms = |v: &[f64]| (v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64).sqrt();
    format!(
        "round trip p99 |Δr|/r₀ {} (32-bit clock), {} (24-bit kernel angle); RMS Δn_rep {}, RMS Δn_corr {} (ratio {:.3})",
        fmt(q(&dr32, 0.99)),
        fmt(q(&dr24, 0.99)),
        fmt(rms(&dn_rep)),
        fmt(rms(&dn_corr)),
        rms(&dn_rep) / rms(&dn_corr)
    )
}

// ------------------------------------------------------------------ timing

/// G5, G8, G9: steady-state device time, end-to-end initialisation latency
/// at 10⁶ tracers, break-even.
fn timing(a: &Args) {
    let ctx = GpuContext::new().expect("GPU");
    let client = &ctx.client;
    let mut md = header("EXP-041 timing", a, Some(&ctx));
    let seed = SEEDS[0];
    let tf = Instant::now();
    let full = scenario::ring_fixture(N_FULL, seed, true);
    let t_fixture = tf.elapsed().as_secs_f64();
    let dt16 = full.period / 16.0;
    let hill = (RING_MOON_MASS / (3.0 * RING_PLANET_MASS)).cbrt();
    let xde = XCfg::parse(KERNEL).unwrap();
    // Warm-up: shader compilation.
    {
        let _s = RingSim::new_x(&ctx, &full, dt16, 3.0 * hill, xde).unwrap();
        let _p = RingSim::new(&ctx, &full, dt16, 3.0 * hill).unwrap();
        cubecl::future::block_on(client.sync()).unwrap();
    }
    let _ = writeln!(md, "Fixture generation (10⁶ tracers, CPU, not part of either path): {t_fixture:.3} s.\n\n### Initialisation latency at 10⁶ tracers (seconds, minimum of 3)\n\n| Component | 16 spp | 12 spp |\n|---|---:|---:|");
    let mut rows: Vec<(String, f64, f64)> = Vec::new();
    let mut best = |label: &str, f: &mut dyn FnMut(f64) -> f64| {
        let mut b = [f64::INFINITY; 2];
        for (j, spp) in [16u64, 12].iter().enumerate() {
            for _ in 0..3 {
                b[j] = b[j].min(f(full.period / *spp as f64));
            }
        }
        rows.push((label.to_string(), b[0], b[1]));
    };
    let wh = WhTracers::new(&full.state, &full.force, dt16).unwrap();
    let tb0 = wh.perturber.unwrap();
    best("WhTracers setup (planet-centred states, f64)", &mut |dt| {
        let t = Instant::now();
        let _w = WhTracers::new(&full.state, &full.force, dt).unwrap();
        t.elapsed().as_secs_f64()
    });
    best(&format!("G-B transform, {} threads", a.threads), &mut |dt| {
        let t = Instant::now();
        let _ = gb_transform(wh.gm_central, tb0, &wh.r, &wh.v, dt, dt16, a.threads);
        t.elapsed().as_secs_f64()
    });
    best("G-B transform, 1 thread", &mut |dt| {
        let t = Instant::now();
        let _ = gb_transform(wh.gm_central, tb0, &wh.r, &wh.v, dt, dt16, 1);
        t.elapsed().as_secs_f64()
    });
    best("RingSim::new_x X-D+X-E (x_init, upload, zero-step dispatch, sync), baseline states", &mut |dt| {
        let t = Instant::now();
        let _s = RingSim::new_x(&ctx, &full, dt, 3.0 * hill, xde).unwrap();
        cubecl::future::block_on(client.sync()).unwrap();
        t.elapsed().as_secs_f64()
    });
    best("End to end G-B: transform + scenario + RingSim::new_x + sync", &mut |dt| {
        let t = Instant::now();
        let (r, v) = gb_transform(wh.gm_central, tb0, &wh.r, &wh.v, dt, dt16, a.threads);
        let sc = with_states(&full, &r, &v);
        let _s = RingSim::new_x(&ctx, &sc, dt, 3.0 * hill, xde).unwrap();
        cubecl::future::block_on(client.sync()).unwrap();
        t.elapsed().as_secs_f64()
    });
    for (l, x, y) in &rows {
        let _ = writeln!(md, "| {l} | {x:.3} | {y:.3} |");
    }
    // Steady state: 10 dispatches of 2048 steps after 2 warm-up dispatches.
    let _ = writeln!(md, "\n### Steady-state stepping at 10⁶ tracers (wall time with device sync around 10 dispatches of 2048 steps; 3 repeats)\n\n| Series | ns per tracer-step (min) | repeats | device ms per moon period |\n|---|---:|---|---:|");
    let mut per_period = std::collections::HashMap::new();
    for g in gpu_cfgs() {
        let dt = full.period / g.spp as f64;
        let sc = if g.gb {
            let (r, v) = gb_transform(wh.gm_central, tb0, &wh.r, &wh.v, dt, dt16, a.threads);
            with_states(&full, &r, &v)
        } else {
            full.clone()
        };
        let mut sim = if g.xde { RingSim::new_x(&ctx, &sc, dt, 3.0 * hill, xde).unwrap() } else { RingSim::new(&ctx, &sc, dt, 3.0 * hill).unwrap() };
        sim.advance(client, 2 * CHUNK);
        cubecl::future::block_on(client.sync()).unwrap();
        let mut reps = Vec::new();
        for _ in 0..3 {
            let t = Instant::now();
            for _ in 0..10 {
                sim.advance(client, CHUNK);
            }
            cubecl::future::block_on(client.sync()).unwrap();
            reps.push(t.elapsed().as_secs_f64() * 1e9 / (10.0 * CHUNK as f64 * N_FULL as f64));
        }
        let m = reps.iter().cloned().fold(f64::INFINITY, f64::min);
        let steps_pp = cosmos_reference::comparison::moon_period() / dt;
        let ms = m * 1e-9 * N_FULL as f64 * steps_pp * 1e3;
        per_period.insert(g.name, ms);
        let _ = writeln!(md, "| {} | {m:.4} | {} | {ms:.3} |", g.name, reps.iter().map(|x| format!("{x:.4}")).collect::<Vec<_>>().join(", "));
    }
    let xde16 = per_period["XDE16"];
    let gb16 = per_period["XDE16-GB"];
    let gb12 = per_period["XDE12-GB"];
    let init_extra16 = rows[4].1 - rows[3].1;
    let init_extra12 = rows[4].2 - rows[3].1;
    let _ = writeln!(
        md,
        "\nG5: XDE16-GB / XDE16 per-step time ratio {:.4}.\n\nBreak-even (initialisation overhead ÷ per-period device saving against XDE16, in moon periods): 16 spp G-B: overhead {init_extra16:.3} s, saving {:.3} ms per period → {}; 12 spp G-B (experimental): overhead {init_extra12:.3} s, saving {:.3} ms per period → {}.\n\nnvidia-smi at end: {}.",
        gb16 / xde16,
        xde16 - gb16,
        if xde16 - gb16 > 1e-9 { format!("{:.0}", init_extra16 / ((xde16 - gb16) * 1e-3)) } else { "none (no per-period saving)".into() },
        xde16 - gb12,
        if xde16 - gb12 > 0.0 { format!("{:.0}", init_extra12 / ((xde16 - gb12) * 1e-3)) } else { "none".into() },
        gpu_state()
    );
    save(&a.out, "timing.md", &md);
}

// ------------------------------------------------------------------ scan

/// G6 alias band: 8192 circular tracers on a uniform r₀ grid, GPU XDE16,
/// XDE16-GB and XDE12-GB against CPU f64 FULL64.
fn scan(a: &Args) {
    let ctx = GpuContext::new().expect("GPU");
    let mut md = header("EXP-041 radial scan (G6, experimental 12 spp)", a, Some(&ctx));
    let base = scenario::ring_fixture(SCAN_N, SEEDS[0], true);
    let dt16 = base.period / 16.0;
    let wh = WhTracers::new(&base.state, &base.force, dt16).unwrap();
    let tb0 = wh.perturber.unwrap();
    let gold = std::f64::consts::PI * (3.0 - 5f64.sqrt());
    let mut r0 = Vec::with_capacity(SCAN_N);
    let mut v0 = Vec::with_capacity(SCAN_N);
    for i in 0..SCAN_N {
        let r = 0.55 + 0.30 * (i as f64 + 0.5) / SCAN_N as f64;
        let (s, c) = (i as f64 * gold).sin_cos();
        let vc = (wh.gm_central / r).sqrt();
        r0.push(Vec3::new(r * c, r * s, 0.0));
        v0.push(Vec3::new(-vc * s, vc * c, 0.0));
    }
    let smp = study::sample(SEEDS[0], false);
    let mut times: Vec<f64> = smp.epochs.iter().map(|e| e.t).collect();
    let mut steps: Vec<u64> = smp.epochs.iter().map(|e| e.step16).collect();
    if a.dev {
        times.truncate(1);
        steps.truncate(1);
    }
    // CPU reference FULL64 on the scan tracers.
    let spec = RunSpec {
        gm_c: wh.gm_central,
        moon: tb0,
        r0: &r0,
        v0: &v0,
        period: base.period,
        dt16,
        cfg: Cfg { name: "64-A", spp: 64, kind: Kind::InA },
        times: &times,
        edits: &[],
        mode: EditMode::Naive,
    };
    let refs = study::run(&spec, a.threads).full.unwrap();
    let c0: Vec<f64> = (0..SCAN_N).map(|i| rl::jacobi_planet_centred(&tb0, 0.0, r0[i], v0[i])).collect();
    let all: Vec<usize> = (0..SCAN_N).collect();
    let r0n: Vec<f64> = r0.iter().map(|x| x.norm()).collect();
    let nb = 60;
    let mut csv = String::from("series,epoch,bin_lo,da_p99,dl_med\n");
    for g in [gpu_cfgs()[1], gpu_cfgs()[2], gpu_cfgs()[4]] {
        let sc = if g.gb {
            let (r, v) = gb_transform(wh.gm_central, tb0, &r0, &v0, base.period / g.spp as f64, dt16, a.threads);
            with_states(&base, &r, &v)
        } else {
            with_states(&base, &r0, &v0)
        };
        let o = gpu_run(&ctx, &sc, &g, &times, Some(&steps), &all, &c0, &tb0, dt16, a.threads);
        for (k, e) in smp.epochs.iter().take(times.len()).enumerate() {
            let p = per_tracer(&o.tracked[k], &refs[k], &r0n);
            let mut col = Vec::new();
            for b in 0..nb {
                let idx: Vec<usize> = (0..SCAN_N).filter(|&i| ((r0n[i] - 0.55) / 0.30 * nb as f64) as usize == b).collect();
                let da: Vec<f64> = idx.iter().map(|&i| p.da[i]).collect();
                let dl: Vec<f64> = idx.iter().map(|&i| p.dl[i]).collect();
                col.push((q(&da, 0.99), q(&dl, 0.5)));
                let _ = writeln!(csv, "{},{},{:.3},{},{}", g.name, e.periods, 0.55 + 0.005 * b as f64, q(&da, 0.99), q(&dl, 0.5));
            }
            let mut flags = Vec::new();
            for b in 0..nb {
                let neigh: Vec<f64> = (b.saturating_sub(5)..(b + 6).min(nb)).filter(|&x| x != b).map(|x| col[x].0).collect();
                let m = q(&neigh, 0.5);
                if col[b].0 > 5.0 * m {
                    flags.push(format!("r₀ {:.3}–{:.3}: {:.1}×", 0.55 + 0.005 * b as f64, 0.555 + 0.005 * b as f64, col[b].0 / m));
                }
            }
            let inner: Vec<f64> = (0..SCAN_N).filter(|&i| r0n[i] < 0.62).map(|i| p.da[i]).collect();
            let outer: Vec<f64> = (0..SCAN_N).filter(|&i| r0n[i] >= 0.62).map(|i| p.da[i]).collect();
            let _ = writeln!(md, "{} at {} periods: p99 |Δa|/a r₀ < 0.62 {}, r₀ ≥ 0.62 {}; median |Δλ| {}; localised excesses: {}", g.name, e.periods, fmt(q(&inner, 0.99)), fmt(q(&outer, 0.99)), fmt(q(&p.dl, 0.5)), if flags.is_empty() { "none".into() } else { flags.join("; ") });
        }
    }
    save(&a.out, "scan.md", &md);
    save(&a.out, "scan.csv", &csv);
}
