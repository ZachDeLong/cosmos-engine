//! Corrector study (GPU efficiency review 001). See ../PROTOCOL.md.
//!
//!   cargo run --release -- smoke          # development checks, seed 7 only
//!   cargo run --release -- costs          # operator counts, no integration
//!   cargo run --release -- stage1         # pre-registered: 10-period sweep
//!   cargo run --release -- edits          # pre-registered: live mass edit
//!   cargo run --release -- outputs        # pre-registered: output semantics
//!   cargo run --release -- stage2         # pre-registered: 2000 periods
//!   cargo run --release -- stage3         # pre-registered: A8 CPU Jacobi floor
//!
//! Results are written to ../results/ as Markdown and CSV. Single-threaded.

mod sim;

use cosmos_core::Vec3;
use cosmos_core::scenario::{self, RING_PLANET_MASS};
use cosmos_reference::comparison::{
    self, Config, GATE_MOON_EFFECT_REL_RMS, GATE_P99_POS_REL, Method, RESONANCE_BAND,
    Run, Setup, moon_period,
};
use cosmos_reference::integrate::Rk4;
use cosmos_reference::lanes::{elements, jacobi_planet_centred};
use cosmos_reference::wh::{TwoBody, WhTracers};
use sim::{Ens, Op, Scheme, corrector, inverse, merged, op_counts, rk4_restricted};
use std::fmt::Write as _;
use std::time::Instant;

/// Measured GPU weights of one incumbent step (evidence.md §2.1): the moon
/// force and encounter test are ≈13% of a moon step, the drift ≈87%.
const W_DRIFT: f64 = 0.87;
const W_KICK: f64 = 0.13;

// ------------------------------------------------------------------ methods

#[derive(Clone, Copy, Debug, PartialEq)]
enum Edit {
    /// Keep the integrator's internal state; switch the moon (incumbent
    /// semantics, applied to every method).
    Naive,
    /// Corrected methods only: real = C⁻¹(y) with the old moon, switch,
    /// y = C(real) with the new moon.
    Remap,
}

#[derive(Clone, Copy, Debug)]
struct Spec {
    label: &'static str,
    scheme: Scheme,
    corr: Option<u32>,
    /// Apply the forward corrector to the initial state.
    input: bool,
    /// Report the internal (mapping) state instead of C⁻¹ of it.
    internal: bool,
    /// Run the corrector on the incumbent KDK grid shifted by −dt/2.
    kdk_shift: bool,
}

const fn spec(label: &'static str, scheme: Scheme, corr: Option<u32>) -> Spec {
    Spec {
        label,
        scheme,
        corr,
        input: true,
        internal: false,
        kdk_shift: false,
    }
}

fn stage1_specs() -> Vec<Spec> {
    vec![
        spec("WH (KDK replica)", Scheme::Kdk, None),
        spec("WH-DKD", Scheme::Dkd, None),
        spec("WHC3", Scheme::Dkd, Some(3)),
        spec("WHC5", Scheme::Dkd, Some(5)),
        spec("WHC7", Scheme::Dkd, Some(7)),
        spec("WHC11", Scheme::Dkd, Some(11)),
        Spec {
            input: false,
            ..spec("WHC5 output only", Scheme::Dkd, Some(5))
        },
        Spec {
            internal: true,
            ..spec("WHC5 internal", Scheme::Dkd, Some(5))
        },
        Spec {
            kdk_shift: true,
            ..spec("WHC5 on KDK grid", Scheme::Kdk, Some(5))
        },
        spec("SABA2", Scheme::Saba(2), None),
        spec("SABA3", Scheme::Saba(3), None),
        spec("SABA4", Scheme::Saba(4), None),
    ]
}

/// P = K(½) D(½): from a KDK boundary to the DKD synchronisation point.
fn p_half() -> Vec<Op> {
    vec![Op::K(0.5), Op::D(0.5)]
}

struct MethodRun {
    run: Run,
    /// Mean Newton iterations per executed drift (integration only).
    newton_mean: f64,
    failures: u64,
    cpu_s: f64,
    /// Final internal state (for output-semantics checks).
    final_internal: (Vec<Vec3>, Vec<Vec3>),
}

fn reported(ens: &Ens, s: &Spec) -> (Vec<Vec3>, Vec<Vec3>) {
    if s.corr.is_none() && !s.kdk_shift {
        return (ens.r.clone(), ens.v.clone());
    }
    let mut c = ens.clone();
    if s.kdk_shift {
        for op in p_half() {
            c.apply(op);
        }
    }
    if let (Some(p), false) = (s.corr, s.internal) {
        c.apply_closed(&corrector(p, -1.0));
    }
    (c.r, c.v)
}

#[allow(clippy::too_many_arguments)]
fn run_spec(
    sc: &scenario::Scenario,
    s: &Spec,
    n_steps: u64,
    n_out: u64,
    total_time: f64,
    edit: Option<(u64, f64, Edit)>,
) -> MethodRun {
    let t0 = Instant::now();
    let dt = total_time / n_steps as f64;
    let every = n_steps / n_out;
    let wh = WhTracers::new(&sc.state, &sc.force, dt).expect("WH setup");
    let mut ens = Ens::new(wh.gm_central, wh.perturber, wh.r.clone(), wh.v.clone(), dt);
    let mut pos = vec![wh.r.clone()];
    let mut vel = vec![wh.v.clone()];
    if let (Some(p), true) = (s.corr, s.input) {
        ens.apply_closed(&corrector(p, 1.0));
    }
    if s.kdk_shift {
        for op in inverse(&p_half()) {
            ens.apply(op);
        }
        ens.base = ens.off;
        ens.off = 0.0;
    }
    let step = s.scheme.step();
    for o in 1..=n_out {
        for _ in 0..every {
            ens.step(&step);
        }
        let (r, v) = reported(&ens, s);
        pos.push(r);
        vel.push(v);
        if let Some((at, gm, mode)) = edit
            && at == o
        {
            assert!(!s.kdk_shift, "edits on the shifted grid are not part of the protocol");
            match (mode, s.corr) {
                (Edit::Remap, Some(p)) => {
                    ens.apply_closed(&corrector(p, -1.0));
                    ens.edit_moon(gm);
                    ens.apply_closed(&corrector(p, 1.0));
                }
                _ => ens.edit_moon(gm),
            }
        }
    }
    let drifts = ens.counts.drifts.max(1);
    MethodRun {
        newton_mean: ens.counts.newton as f64 / drifts as f64,
        failures: ens.counts.failures,
        cpu_s: t0.elapsed().as_secs_f64(),
        final_internal: (ens.r.clone(), ens.v.clone()),
        run: Run {
            method: Method::External(s.label),
            with_moon: true,
            n_steps,
            dt,
            pos,
            vel,
            encounters: Vec::new(),
            kepler: None,
            final_hash: 0,
        },
    }
}

// ------------------------------------------------------------------ metrics

fn pct(mut v: Vec<f64>, q: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    let i = ((v.len() as f64 * q).ceil() as usize).clamp(1, v.len()) - 1;
    v[i]
}

#[derive(Clone, Debug, Default)]
struct Extra {
    /// Worst over outputs (from `first` on) of RMS moon-effect error.
    moon_pos: f64,
    moon_vel: f64,
    p99_pos: f64,
    p99_vel: f64,
    p99_da: f64,
    p99_de: f64,
    band_e: f64,
    /// Final-output Jacobi |ΔC/C| median and p99 (circular moon only).
    jac_med: f64,
    jac_p99: f64,
}

#[allow(clippy::too_many_arguments)]
fn extra(
    r0: &[f64],
    vcirc: &[f64],
    refm: &Run,
    refc: &Run,
    m: &Run,
    c: &Run,
    first: usize,
    jac: Option<(&TwoBody, &[f64], &[f64])>,
) -> Extra {
    let n = r0.len();
    let band: Vec<usize> = (0..n)
        .filter(|&i| (RESONANCE_BAND.0..=RESONANCE_BAND.1).contains(&r0[i]))
        .collect();
    let mut x = Extra::default();
    for k in first.max(1)..m.pos.len() {
        let (mp, mv, rp, rv) = (&m.pos[k], &m.vel[k], &refm.pos[k], &refm.vel[k]);
        let (cp, cv, rcp, rcv) = (&c.pos[k], &c.vel[k], &refc.pos[k], &refc.vel[k]);
        let (mut ep, mut sp, mut ev, mut sv) = (0.0, 0.0, 0.0, 0.0);
        let mut pe = Vec::with_capacity(n);
        let mut ve = Vec::with_capacity(n);
        let mut da = Vec::with_capacity(n);
        let mut de = Vec::with_capacity(n);
        let (mut eb_m, mut eb_r) = (0.0, 0.0);
        for i in 0..n {
            let dm = mp[i] - cp[i];
            let dr = rp[i] - rcp[i];
            ep += (dm - dr).norm2();
            sp += dr.norm2();
            let wm = mv[i] - cv[i];
            let wr = rv[i] - rcv[i];
            ev += (wm - wr).norm2();
            sv += wr.norm2();
            pe.push((mp[i] - rp[i]).norm() / r0[i]);
            ve.push((mv[i] - rv[i]).norm() / vcirc[i]);
            let (am, em) = elements(RING_PLANET_MASS, mp[i], mv[i]);
            let (ar, er) = elements(RING_PLANET_MASS, rp[i], rv[i]);
            da.push(((am - ar) / ar).abs());
            de.push((em - er).abs());
            if band.contains(&i) {
                eb_m += em;
                eb_r += er;
            }
        }
        x.moon_pos = x.moon_pos.max((ep / sp).sqrt());
        x.moon_vel = x.moon_vel.max((ev / sv).sqrt());
        x.p99_pos = x.p99_pos.max(pct(pe, 0.99));
        x.p99_vel = x.p99_vel.max(pct(ve, 0.99));
        x.p99_da = x.p99_da.max(pct(da, 0.99));
        x.p99_de = x.p99_de.max(pct(de, 0.99));
        if eb_r > 0.0 {
            x.band_e = x.band_e.max((eb_m / eb_r - 1.0).abs());
        }
    }
    if let Some((tb, c0, times)) = jac {
        let k = m.pos.len() - 1;
        let t = times[k];
        let j: Vec<f64> = (0..n)
            .map(|i| ((jacobi_planet_centred(tb, t, m.pos[k][i], m.vel[k][i]) - c0[i]) / c0[i]).abs())
            .collect();
        x.jac_med = pct(j.clone(), 0.5);
        x.jac_p99 = pct(j, 0.99);
    }
    x
}

fn jacobi0(sc: &scenario::Scenario) -> (TwoBody, Vec<f64>) {
    let wh = WhTracers::new(&sc.state, &sc.force, 1.0).unwrap();
    let tb = wh.perturber.unwrap();
    let c0 = (0..wh.r.len())
        .map(|i| jacobi_planet_centred(&tb, 0.0, wh.r[i], wh.v[i]))
        .collect();
    (tb, c0)
}

/// Drift-weighted cost per moon period, in incumbent WH steps, with
/// `outputs_per_period` corrected outputs.
fn cost_per_period(s: &Spec, spp: u64, inner_period: f64, outputs_per_period: f64) -> f64 {
    let steps = moon_period() * spp as f64 / inner_period;
    let (d, k) = s.scheme.per_step();
    let per_step = W_DRIFT * d as f64 + W_KICK * k as f64;
    steps * per_step + outputs_per_period * output_cost(s)
}

/// Weighted cost of producing one reported output.
fn output_cost(s: &Spec) -> f64 {
    let mut seq = Vec::new();
    if s.kdk_shift {
        seq.extend(p_half());
    }
    if let (Some(p), false) = (s.corr, s.internal) {
        seq.extend(corrector(p, -1.0));
    }
    let (d, k) = op_counts(&seq);
    W_DRIFT * d as f64 + W_KICK * k as f64
}

// ------------------------------------------------------------------ output

fn results_dir() -> std::path::PathBuf {
    let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("results");
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn save(name: &str, body: &str) {
    let p = results_dir().join(name);
    std::fs::write(&p, body).unwrap();
    eprintln!("wrote {}", p.display());
}

fn header(title: &str) -> String {
    let rev = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let protocol = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("PROTOCOL.md"),
    )
    .unwrap_or_default();
    let mut h = cosmos_core::hash::StableHasher::default();
    h.bytes(&protocol);
    format!(
        "# {title}\n\nGenerated by `corrector-study` (single thread, CPU f64). Engine HEAD `{rev}`. \
         PROTOCOL.md fingerprint (StableHasher over bytes) `{:016x}`.\n\n",
        h.finish()
    )
}

// ------------------------------------------------------------------ suites

const SEEDS: [u64; 3] = [20261217, 83001737, 51515151];
const SPPS: [u64; 7] = [4, 6, 8, 12, 16, 24, 32];
const N_STAGE1: usize = 1024;
const PERIODS_STAGE1: u64 = 10;
const REF_SPP: u64 = 2048;

fn stage1() {
    let mut md = header("Stage 1: ten moon periods, 1024 tracers, three seeds");
    let mut csv = String::from(
        "seed,method,spp,cost_per_period,moon_pos,moon_vel,p99_pos,p99_vel,p99_da,p99_de,band_e,jac_med,jac_p99,newton_mean,failures,cpu_s\n",
    );
    for seed in SEEDS {
        let cfg = Config {
            n_tracers: N_STAGE1,
            seed,
            moon_periods: PERIODS_STAGE1,
            steps_per_inner_orbit: vec![],
            reference_steps_per_inner_orbit: REF_SPP,
        };
        let setup = Setup::new(cfg);
        let t = Instant::now();
        let refm = setup.run(Method::Rk4, REF_SPP, true, false);
        let refc = setup.run(Method::Rk4, REF_SPP, false, false);
        let finem = setup.run(Method::Rk4, 2 * REF_SPP, true, false);
        let finec = setup.run(Method::Rk4, 2 * REF_SPP, false, false);
        eprintln!("seed {seed}: RK4 references {:.1} s", t.elapsed().as_secs_f64());
        let (tb, c0) = jacobi0(&setup.moon);
        let jac = Some((&tb, c0.as_slice(), setup.output_times.as_slice()));
        let floor = extra(&setup.r0, &setup.v_circ, &finem, &finec, &refm, &refc, 0, jac);
        let refj = floor.clone();
        let _ = writeln!(
            md,
            "## Seed {seed}\n\nReference RK4 at {REF_SPP} steps per inner orbit. Floor (RK4 {REF_SPP} against {}): \
             moon effect {:.2e}, p99 position {:.2e} r₀, p99 |Δa|/a {:.2e}. RK4 Jacobi |ΔC/C| median {:.2e}, p99 {:.2e}.\n",
            2 * REF_SPP,
            floor.moon_pos,
            floor.p99_pos,
            floor.p99_da,
            refj.jac_med,
            refj.jac_p99
        );
        md.push_str("| Method | spp | Cost/period | Moon effect pos | vel | p99 pos/r₀ | p99 vel | p99 Δa/a | p99 Δe | 2:1 band ē | Jacobi med | Jacobi p99 | Gates |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|\n");
        let ctrl: Vec<Run> = SPPS
            .iter()
            .map(|&spp| setup.run(Method::WisdomHolman, spp, false, false))
            .collect();
        for (si, &spp) in SPPS.iter().enumerate() {
            let n_steps = setup.steps(spp);
            // Incumbent from cosmos-reference, and the replica check.
            let inc = setup.run(Method::WisdomHolman, spp, true, false);
            for s in stage1_specs() {
                let mr = run_spec(&setup.moon, &s, n_steps, PERIODS_STAGE1, setup.total_time, None);
                if s.label.starts_with("WH (KDK") {
                    assert!(
                        mr.run.pos.last() == inc.pos.last() && mr.run.vel.last() == inc.vel.last(),
                        "KDK replica differs from cosmos-reference WH"
                    );
                }
                let x = extra(&setup.r0, &setup.v_circ, &refm, &refc, &mr.run, &ctrl[si], 0, jac);
                let cost = cost_per_period(&s, spp, setup.inner_period, 1.0);
                let gates = x.p99_pos < GATE_P99_POS_REL && x.moon_pos < GATE_MOON_EFFECT_REL_RMS;
                let _ = writeln!(
                    md,
                    "| {} | {spp} | {cost:.1} | {:.2e} | {:.2e} | {:.2e} | {:.2e} | {:.2e} | {:.2e} | {:.2e} | {:.2e} | {:.2e} | {} |",
                    s.label,
                    x.moon_pos,
                    x.moon_vel,
                    x.p99_pos,
                    x.p99_vel,
                    x.p99_da,
                    x.p99_de,
                    x.band_e,
                    x.jac_med,
                    x.jac_p99,
                    if gates { "pass" } else { "fail" }
                );
                let _ = writeln!(
                    csv,
                    "{seed},{},{spp},{cost:.3},{:e},{:e},{:e},{:e},{:e},{:e},{:e},{:e},{:e},{:.3},{},{:.3}",
                    s.label,
                    x.moon_pos,
                    x.moon_vel,
                    x.p99_pos,
                    x.p99_vel,
                    x.p99_da,
                    x.p99_de,
                    x.band_e,
                    x.jac_med,
                    x.jac_p99,
                    mr.newton_mean,
                    mr.failures,
                    mr.cpu_s
                );
            }
            eprintln!("seed {seed} spp {spp} done");
        }
        md.push('\n');
    }
    save("stage1.md", &md);
    save("stage1.csv", &csv);
}

/// Full-state RK4 with an instantaneous moon-mass edit at output `at`.
fn rk4_with_edit(setup: &Setup, spp: u64, with_moon: bool, at: u64, gm: f64) -> Run {
    let sc = if with_moon { &setup.moon } else { &setup.control };
    let n_steps = setup.steps(spp);
    let dt = setup.total_time / n_steps as f64;
    let every = n_steps / setup.cfg.moon_periods;
    let mut s = sc.state.clone();
    let mut rk = Rk4::new();
    let centred = |s: &cosmos_core::State| -> (Vec<Vec3>, Vec<Vec3>) {
        let (p, v) = (s.massive.pos[0], s.massive.vel[0]);
        (
            s.tracers.pos.iter().map(|x| *x - p).collect(),
            s.tracers.vel.iter().map(|x| *x - v).collect(),
        )
    };
    let (p, v) = centred(&s);
    let (mut pos, mut vel) = (vec![p], vec![v]);
    for k in 1..=n_steps {
        rk.step(&mut s, &sc.force, dt);
        if k % every == 0 {
            let (p, v) = centred(&s);
            pos.push(p);
            vel.push(v);
            if with_moon && k / every == at {
                s.massive.mass[1] = gm / sc.force.g();
            }
        }
    }
    Run {
        method: Method::Rk4,
        with_moon,
        n_steps,
        dt,
        pos,
        vel,
        encounters: Vec::new(),
        kepler: None,
        final_hash: 0,
    }
}

const EDIT_AT: u64 = 5;
const EDIT_GM: f64 = 4e-5;

fn edits() {
    let mut md = header("Live moon-mass edit: 1e-5 → 4e-5 at moon period 5, ten periods, 1024 tracers");
    md.push_str("Errors are the worst over outputs 6–10 (after the edit), against full-state RK4 with the same instantaneous edit.\n\n");
    let mut csv = String::from("seed,method,edit,spp,moon_pos,p99_pos,p99_da,p99_de\n");
    for seed in [SEEDS[0], SEEDS[2]] {
        let setup = Setup::new(Config {
            n_tracers: N_STAGE1,
            seed,
            moon_periods: PERIODS_STAGE1,
            steps_per_inner_orbit: vec![],
            reference_steps_per_inner_orbit: REF_SPP,
        });
        let refm = rk4_with_edit(&setup, REF_SPP, true, EDIT_AT, EDIT_GM);
        let refc = setup.run(Method::Rk4, REF_SPP, false, false);
        let finem = rk4_with_edit(&setup, 2 * REF_SPP, true, EDIT_AT, EDIT_GM);
        let finec = setup.run(Method::Rk4, 2 * REF_SPP, false, false);
        let floor = extra(&setup.r0, &setup.v_circ, &finem, &finec, &refm, &refc, EDIT_AT as usize + 1, None);
        let _ = writeln!(
            md,
            "## Seed {seed}\n\nReference floor after the edit: moon effect {:.2e}, p99 position {:.2e}.\n\n| Method | Edit | spp | Moon effect pos | p99 pos/r₀ | p99 Δa/a | p99 Δe |\n|---|---|---:|---:|---:|---:|---:|",
            floor.moon_pos, floor.p99_pos
        );
        for spp in [8u64, 16] {
            let ctrl = setup.run(Method::WisdomHolman, spp, false, false);
            let n_steps = setup.steps(spp);
            let cases = [
                (spec("WH (KDK replica)", Scheme::Kdk, None), Edit::Naive),
                (spec("WHC3", Scheme::Dkd, Some(3)), Edit::Naive),
                (spec("WHC3", Scheme::Dkd, Some(3)), Edit::Remap),
                (spec("WHC5", Scheme::Dkd, Some(5)), Edit::Naive),
                (spec("WHC5", Scheme::Dkd, Some(5)), Edit::Remap),
                (spec("SABA3", Scheme::Saba(3), None), Edit::Naive),
            ];
            for (s, mode) in cases {
                let mr = run_spec(
                    &setup.moon,
                    &s,
                    n_steps,
                    PERIODS_STAGE1,
                    setup.total_time,
                    Some((EDIT_AT, EDIT_GM, mode)),
                );
                let x = extra(&setup.r0, &setup.v_circ, &refm, &refc, &mr.run, &ctrl, EDIT_AT as usize + 1, None);
                let _ = writeln!(
                    md,
                    "| {} | {:?} | {spp} | {:.2e} | {:.2e} | {:.2e} | {:.2e} |",
                    s.label, mode, x.moon_pos, x.p99_pos, x.p99_da, x.p99_de
                );
                let _ = writeln!(
                    csv,
                    "{seed},{},{:?},{spp},{:e},{:e},{:e},{:e}",
                    s.label, mode, x.moon_pos, x.p99_pos, x.p99_da, x.p99_de
                );
            }
        }
        md.push('\n');
    }
    save("edits.md", &md);
    save("edits.csv", &csv);
}

fn outputs() {
    let mut md = header("Output semantics and frequency");
    let setup = Setup::new(Config {
        n_tracers: N_STAGE1,
        seed: SEEDS[0],
        moon_periods: PERIODS_STAGE1,
        steps_per_inner_orbit: vec![],
        reference_steps_per_inner_orbit: REF_SPP,
    });
    let s = spec("WHC5", Scheme::Dkd, Some(5));
    let spp = 16;
    let n_steps = setup.steps(spp);
    // (a) Copy semantics: the internal trajectory cannot depend on output count.
    let a = run_spec(&setup.moon, &s, n_steps, PERIODS_STAGE1, setup.total_time, None);
    let b = run_spec(&setup.moon, &s, n_steps, 1, setup.total_time, None);
    let same = a.final_internal == b.final_internal && a.run.pos.last() == b.run.pos.last();
    let _ = writeln!(
        md,
        "(a) Copy semantics, WHC5 at {spp}: final internal and reported states with 10 outputs and with 1 output are bitwise {}.\n",
        if same { "identical" } else { "DIFFERENT" }
    );
    // (b) In-place synchronisation every step (C⁻¹ then C), in f64 and with
    // the real state rounded through f32 (a GPU that stores reported
    // coordinates in f32 and resumes from them).
    let dt = setup.total_time / n_steps as f64;
    let wh = WhTracers::new(&setup.moon.state, &setup.moon.force, dt).unwrap();
    let mk = || {
        let mut e = Ens::new(wh.gm_central, wh.perturber, wh.r.clone(), wh.v.clone(), dt);
        e.apply_closed(&corrector(5, 1.0));
        e
    };
    let step = Scheme::Dkd.step();
    let (mut copy, mut inplace, mut f32trip) = (mk(), mk(), mk());
    let r32 = |x: Vec3| Vec3::new(x.x as f32 as f64, x.y as f32 as f64, x.z as f32 as f64);
    for _ in 0..n_steps {
        copy.step(&step);
        inplace.step(&step);
        inplace.apply_closed(&corrector(5, -1.0));
        inplace.apply_closed(&corrector(5, 1.0));
        f32trip.step(&step);
        f32trip.apply_closed(&corrector(5, -1.0));
        for i in 0..f32trip.r.len() {
            f32trip.r[i] = r32(f32trip.r[i]);
            f32trip.v[i] = r32(f32trip.v[i]);
        }
        f32trip.apply_closed(&corrector(5, 1.0));
    }
    let dev = |e: &Ens| -> f64 {
        (0..e.r.len())
            .map(|i| (e.r[i] - copy.r[i]).norm() / setup.r0[i])
            .fold(0.0, f64::max)
    };
    let _ = writeln!(
        md,
        "(b) Synchronising in place every step for {n_steps} steps (WHC5, {spp}): max |Δr|/r₀ against copy semantics {:.2e} in f64; {:.2e} when the real state passes through f32 at every step.\n",
        dev(&inplace),
        dev(&f32trip)
    );
    // (c) Amortised cost against output frequency.
    md.push_str("(c) Drift-weighted cost per moon period (incumbent WH step = 1) against outputs per moon period. Steps per moon period at 16 spp ≈ 39.2.\n\n| Method | spp | 0.01 | 0.1 | 1 | 10 | every step |\n|---|---:|---:|---:|---:|---:|---:|\n");
    for (s, spp) in [
        (spec("WH (KDK replica)", Scheme::Kdk, None), 16),
        (spec("WHC3", Scheme::Dkd, Some(3)), 8),
        (spec("WHC5", Scheme::Dkd, Some(5)), 8),
        (spec("WHC5", Scheme::Dkd, Some(5)), 16),
        (
            Spec {
                kdk_shift: true,
                ..spec("WHC5 on KDK grid", Scheme::Kdk, Some(5))
            },
            8,
        ),
        (spec("WHC11", Scheme::Dkd, Some(11)), 8),
    ] {
        let spp_steps = moon_period() * spp as f64 / setup.inner_period;
        let _ = writeln!(
            md,
            "| {} | {spp} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} |",
            s.label,
            cost_per_period(&s, spp, setup.inner_period, 0.01),
            cost_per_period(&s, spp, setup.inner_period, 0.1),
            cost_per_period(&s, spp, setup.inner_period, 1.0),
            cost_per_period(&s, spp, setup.inner_period, 10.0),
            cost_per_period(&s, spp, setup.inner_period, spp_steps),
        );
    }
    save("outputs.md", &md);
}

fn costs() {
    let mut md = header("Operator counts (merged sequences)");
    md.push_str("| Sequence | Drifts | Kicks | Weighted (WH step = 1) |\n|---|---:|---:|---:|\n");
    let row = |md: &mut String, name: String, seq: &[Op]| {
        let (d, k) = op_counts(seq);
        let _ = writeln!(md, "| {name} | {d} | {k} | {:.2} |", W_DRIFT * d as f64 + W_KICK * k as f64);
    };
    for p in [3u32, 5, 7, 11] {
        row(&mut md, format!("C{p}⁻¹ (output from DKD state)"), &corrector(p, -1.0));
        let mut s = p_half();
        s.extend(corrector(p, -1.0));
        row(&mut md, format!("C{p}⁻¹ ∘ P (output from KDK state)"), &s);
        row(&mut md, format!("C{p} (initial state, DKD)"), &corrector(p, 1.0));
        let (d1, k1) = op_counts(&corrector(p, -1.0));
        let (d2, k2) = op_counts(&corrector(p, 1.0));
        let _ = writeln!(
            md,
            "| C{p}⁻¹ then C{p} (remap at an edit; the moon differs between halves, so nothing cancels) | {} | {} | {:.2} |",
            d1 + d2,
            k1 + k2,
            W_DRIFT * (d1 + d2) as f64 + W_KICK * (k1 + k2) as f64
        );
    }
    for n in [2usize, 3, 4] {
        let mut two = Scheme::Saba(n).step();
        two.extend(Scheme::Saba(n).step());
        let (d, k) = op_counts(&two);
        let _ = writeln!(md, "| SABA{n}, two steps merged | {d} | {k} | {:.2} |", W_DRIFT * d as f64 + W_KICK * k as f64);
    }
    md.push_str("\nMerged C5⁻¹ sequence: ");
    let _ = writeln!(md, "{:?}", merged(&corrector(5, -1.0)));
    save("costs.md", &md);
}

/// Long horizon: 96 tracers in three bands, 2000 moon periods.
fn stage2(posthoc: bool) {
    const PERIODS: u64 = 2000;
    const OUT: u64 = 8; // every 250 periods
    let mut md = header(if posthoc {
        "POST-HOC stage 2 extension: input-only correction at 16 spp, 2000 moon periods (exploratory, written after the confirmatory runs)"
    } else {
        "Stage 2: 2000 moon periods, 96 tracers in three bands, seed 20261217"
    });
    let big = scenario::ring_fixture(16384, SEEDS[0], true);
    let wh = WhTracers::new(&big.state, &big.force, 1.0).unwrap();
    let bands = [(0.62, 0.645, "2:1"), (0.69, 0.71, "control"), (0.755, 0.772, "3:2")];
    let mut idx = Vec::new();
    for &(lo, hi, _) in &bands {
        let pick: Vec<usize> = (0..wh.r.len())
            .filter(|&i| (lo..hi).contains(&wh.r[i].norm()))
            .take(32)
            .collect();
        assert_eq!(pick.len(), 32);
        idx.extend(pick);
    }
    let mut sc = big.clone();
    let t = &big.state.tracers;
    sc.state.tracers.id = idx.iter().map(|&i| t.id[i]).collect();
    sc.state.tracers.pos = idx.iter().map(|&i| t.pos[i]).collect();
    sc.state.tracers.vel = idx.iter().map(|&i| t.vel[i]).collect();
    let r0: Vec<f64> = idx.iter().map(|&i| wh.r[i].norm()).collect();
    let vcirc: Vec<f64> = r0.iter().map(|r| (1.0 / r).sqrt()).collect();
    let total = PERIODS as f64 * moon_period();
    let inner = big.period;
    let times: Vec<f64> = (0..=OUT).map(|k| k as f64 * total / OUT as f64).collect();
    let (tb, c0) = jacobi0(&sc);

    // Reference: restricted RK4, independent of the split.
    let rk_run = |spp: u64, tracers: &[usize]| -> Run {
        let n_steps = comparison::steps_for(spp, PERIODS, inner).div_ceil(OUT) * OUT;
        let dt = total / n_steps as f64;
        let w = WhTracers::new(&sc.state, &sc.force, dt).unwrap();
        let mut r: Vec<Vec3> = tracers.iter().map(|&i| w.r[i]).collect();
        let mut v: Vec<Vec3> = tracers.iter().map(|&i| w.v[i]).collect();
        let (mut pos, mut vel) = (vec![r.clone()], vec![v.clone()]);
        let per = n_steps / OUT;
        for o in 0..OUT {
            rk4_restricted(w.gm_central, w.perturber, &mut r, &mut v, o as f64 * per as f64 * dt, dt, per);
            pos.push(r.clone());
            vel.push(v.clone());
        }
        Run {
            method: Method::Rk4,
            with_moon: true,
            n_steps,
            dt,
            pos,
            vel,
            encounters: Vec::new(),
            kepler: None,
            final_hash: 0,
        }
    };
    let all: Vec<usize> = (0..96).collect();
    let few: Vec<usize> = (0..96).step_by(6).collect();
    let tt = Instant::now();
    let refm = rk_run(2048, &all);
    let refine_a = rk_run(2048, &few);
    let refine_b = rk_run(4096, &few);
    eprintln!("stage2 references {:.1} s", tt.elapsed().as_secs_f64());
    // Control (no moon) is exact Kepler for every method: use Kepler orbits.
    let kep: Vec<_> = (0..96)
        .map(|i| cosmos_reference::kepler::KeplerOrbit::from_state(1.0, wh.r[idx[i]], wh.v[idx[i]]).unwrap())
        .collect();
    let ctrl_for = |ids: &[usize]| -> Run {
        let pos: Vec<Vec<Vec3>> = times
            .iter()
            .map(|&t| ids.iter().map(|&i| kep[i].state(t).unwrap().0).collect())
            .collect();
        let vel: Vec<Vec<Vec3>> = times
            .iter()
            .map(|&t| ids.iter().map(|&i| kep[i].state(t).unwrap().1).collect())
            .collect();
        Run {
            method: Method::Rk4,
            with_moon: false,
            n_steps: 0,
            dt: 0.0,
            pos,
            vel,
            encounters: Vec::new(),
            kepler: None,
            final_hash: 0,
        }
    };
    let ctrl = ctrl_for(&all);
    let r0f: Vec<f64> = few.iter().map(|&i| r0[i]).collect();
    let vcf: Vec<f64> = few.iter().map(|&i| vcirc[i]).collect();
    let floor = extra(&r0f, &vcf, &refine_b, &ctrl_for(&few), &refine_a, &ctrl_for(&few), 0, None);
    let rj = extra(&r0, &vcirc, &refm, &ctrl, &refm, &ctrl, 0, Some((&tb, &c0, &times)));
    let _ = writeln!(
        md,
        "Reference: restricted RK4 at 2048 spp. Floor (2048 against 4096 on 16 tracers): p99 position {:.2e} r₀, p99 |Δa|/a {:.2e}, p99 |Δe| {:.2e}, moon effect {:.2e}. RK4 Jacobi |ΔC/C| median {:.2e}, p99 {:.2e} at 2000 periods.\n",
        floor.p99_pos, floor.p99_da, floor.p99_de, floor.moon_pos, rj.jac_med, rj.jac_p99
    );
    md.push_str("Band-mean ē columns are the worst over outputs of |ē/ē_ref − 1| in each band.\n\n| Method | spp | Cost/period | Moon effect | p99 pos/r₀ | p99 Δa/a | p99 Δe | ē 2:1 | ē control | ē 3:2 | Jacobi med | Jacobi p99 |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n");
    let mut csv = String::from("method,spp,moon_pos,p99_pos,p99_da,p99_de,e21,ectl,e32,jac_med,jac_p99\n");
    let internal = |spp: u64| {
        (
            Spec {
                internal: true,
                ..spec("WHC5 internal", Scheme::Dkd, Some(5))
            },
            spp,
        )
    };
    let extension = [
        (spec("WH (KDK replica)", Scheme::Kdk, None), 16u64),
        internal(16),
        internal(12),
        (spec("WHC5", Scheme::Dkd, Some(5)), 16),
    ];
    let confirmatory = [
        (spec("WH (KDK replica)", Scheme::Kdk, None), 16u64),
        (spec("WH (KDK replica)", Scheme::Kdk, None), 8),
        (spec("WHC3", Scheme::Dkd, Some(3)), 8),
        (spec("WHC3", Scheme::Dkd, Some(3)), 16),
        (spec("WHC5", Scheme::Dkd, Some(5)), 8),
        (spec("WHC5", Scheme::Dkd, Some(5)), 12),
        (spec("WHC5", Scheme::Dkd, Some(5)), 16),
        (
            Spec {
                internal: true,
                ..spec("WHC5 internal", Scheme::Dkd, Some(5))
            },
            8,
        ),
        (spec("SABA3", Scheme::Saba(3), None), 16),
        (spec("WHC11", Scheme::Dkd, Some(11)), 64),
    ];
    let runs: Vec<(Spec, u64)> = if posthoc { extension.to_vec() } else { confirmatory.to_vec() };
    for (s, spp) in runs {
        let n_steps = comparison::steps_for(spp, PERIODS, inner).div_ceil(OUT) * OUT;
        let mr = run_spec(&sc, &s, n_steps, OUT, total, None);
        let x = extra(&r0, &vcirc, &refm, &ctrl, &mr.run, &ctrl, 0, Some((&tb, &c0, &times)));
        // Band-mean eccentricity error per band.
        let mut eb = [0.0f64; 3];
        for k in 1..=OUT as usize {
            for (b, e) in eb.iter_mut().enumerate() {
                let (mut sm, mut sr) = (0.0, 0.0);
                for i in b * 32..(b + 1) * 32 {
                    sm += elements(1.0, mr.run.pos[k][i], mr.run.vel[k][i]).1;
                    sr += elements(1.0, refm.pos[k][i], refm.vel[k][i]).1;
                }
                *e = e.max((sm / sr - 1.0).abs());
            }
        }
        let cost = cost_per_period(&s, spp, inner, OUT as f64 / PERIODS as f64);
        let _ = writeln!(
            md,
            "| {} | {spp} | {cost:.1} | {:.2e} | {:.2e} | {:.2e} | {:.2e} | {:.2e} | {:.2e} | {:.2e} | {:.2e} | {:.2e} |",
            s.label, x.moon_pos, x.p99_pos, x.p99_da, x.p99_de, eb[0], eb[1], eb[2], x.jac_med, x.jac_p99
        );
        let _ = writeln!(
            csv,
            "{},{spp},{:e},{:e},{:e},{:e},{:e},{:e},{:e},{:e},{:e}",
            s.label, x.moon_pos, x.p99_pos, x.p99_da, x.p99_de, eb[0], eb[1], eb[2], x.jac_med, x.jac_p99
        );
        eprintln!("stage2 {} {spp} done ({:.1} s)", s.label, mr.cpu_s);
    }
    let stem = if posthoc { "posthoc-stage2" } else { "stage2" };
    save(&format!("{stem}.md"), &md);
    save(&format!("{stem}.csv"), &csv);
}

/// Development checks on seed 7 (never a confirmatory seed).
fn smoke() {
    let mut md = header("Smoke checks (development, seed 7, 64 tracers)");
    let cfg = Config {
        n_tracers: 64,
        seed: 7,
        moon_periods: 2,
        steps_per_inner_orbit: vec![],
        reference_steps_per_inner_orbit: 1024,
    };
    let setup = Setup::new(cfg);
    // 1. Replica.
    let spp = 16;
    let n = setup.steps(spp);
    let inc = setup.run(Method::WisdomHolman, spp, true, false);
    let rep = run_spec(&setup.moon, &spec("rep", Scheme::Kdk, None), n, 2, setup.total_time, None);
    let _ = writeln!(
        md,
        "1. KDK replica against cosmos-reference WH at {spp}: final state bitwise {}.",
        if rep.run.pos.last() == inc.pos.last() && rep.run.vel.last() == inc.vel.last() {
            "identical"
        } else {
            "DIFFERENT"
        }
    );
    // 2. Corrector inverse.
    let dt = setup.total_time / n as f64;
    let wh = WhTracers::new(&setup.moon.state, &setup.moon.force, dt).unwrap();
    for p in [3u32, 5, 7, 11] {
        let mut e = Ens::new(wh.gm_central, wh.perturber, wh.r.clone(), wh.v.clone(), dt);
        e.apply_closed(&corrector(p, 1.0));
        let moved = (0..64).map(|i| (e.r[i] - wh.r[i]).norm()).fold(0.0, f64::max);
        e.apply_closed(&corrector(p, -1.0));
        let back = (0..64).map(|i| (e.r[i] - wh.r[i]).norm()).fold(0.0, f64::max);
        let _ = writeln!(md, "2. C{p} moves positions by up to {moved:.2e}; C{p}⁻¹∘C{p} returns within {back:.2e}.");
    }
    // 3. Restricted RK4 against the full-state RK4.
    let full = setup.run(Method::Rk4, 1024, true, false);
    let mut r = wh.r.clone();
    let mut v = wh.v.clone();
    let n_rk = setup.steps(1024);
    let dtr = setup.total_time / n_rk as f64;
    let w = WhTracers::new(&setup.moon.state, &setup.moon.force, dtr).unwrap();
    rk4_restricted(w.gm_central, w.perturber, &mut r, &mut v, 0.0, dtr, n_rk);
    let d = (0..64)
        .map(|i| (r[i] - full.pos.last().unwrap()[i]).norm())
        .fold(0.0, f64::max);
    let _ = writeln!(md, "3. Restricted RK4 against full-state RK4 at 1024 spp, 2 periods: max |Δr| {d:.2e}.");
    // 4. Convergence slopes of the moon effect against RK4 at 1024.
    let refm = full;
    let refc = setup.run(Method::Rk4, 1024, false, false);
    md.push_str("\n4. Moon-effect error against RK4 (1024 spp), 2 periods:\n\n| Method | 8 | 16 | 32 | slope 8→16 | slope 16→32 |\n|---|---:|---:|---:|---:|---:|\n");
    for s in [
        spec("WH (KDK replica)", Scheme::Kdk, None),
        spec("WH-DKD", Scheme::Dkd, None),
        spec("WHC3", Scheme::Dkd, Some(3)),
        spec("WHC5", Scheme::Dkd, Some(5)),
        spec("WHC3 sign-flipped", Scheme::Dkd, Some(3)),
        Spec {
            kdk_shift: true,
            ..spec("WHC5 on KDK grid", Scheme::Kdk, Some(5))
        },
        spec("SABA2", Scheme::Saba(2), None),
    ] {
        let mut errs = Vec::new();
        for spp in [8u64, 16, 32] {
            let n = setup.steps(spp);
            let c = setup.run(Method::WisdomHolman, spp, false, false);
            let mr = if s.label == "WHC3 sign-flipped" {
                // Deliberately wrong convention: C⁻¹ at input, C at output.
                let mut sw = s;
                sw.corr = None;
                let dt = setup.total_time / n as f64;
                let w = WhTracers::new(&setup.moon.state, &setup.moon.force, dt).unwrap();
                let mut e = Ens::new(w.gm_central, w.perturber, w.r.clone(), w.v.clone(), dt);
                e.apply_closed(&corrector(3, -1.0));
                let mut pos = vec![w.r.clone()];
                let mut vel = vec![w.v.clone()];
                let step = Scheme::Dkd.step();
                for _ in 0..2 {
                    for _ in 0..n / 2 {
                        e.step(&step);
                    }
                    let mut c2 = e.clone();
                    c2.apply_closed(&corrector(3, 1.0));
                    pos.push(c2.r);
                    vel.push(c2.v);
                }
                let _ = sw;
                Run {
                    method: Method::External("flip"),
                    with_moon: true,
                    n_steps: n,
                    dt,
                    pos,
                    vel,
                    encounters: vec![],
                    kepler: None,
                    final_hash: 0,
                }
            } else {
                run_spec(&setup.moon, &s, n, 2, setup.total_time, None).run
            };
            errs.push(extra(&setup.r0, &setup.v_circ, &refm, &refc, &mr, &c, 0, None).moon_pos);
        }
        let _ = writeln!(
            md,
            "| {} | {:.2e} | {:.2e} | {:.2e} | {:.2} | {:.2} |",
            s.label,
            errs[0],
            errs[1],
            errs[2],
            (errs[0] / errs[1]).log2(),
            (errs[1] / errs[2]).log2()
        );
    }
    save("smoke.md", &md);
}

/// The A8 CPU clause: median relative Jacobi deviation of CPU f64
/// integrators on a uniform sample, at 1000 and 2000 moon periods.
fn stage3() {
    const N: usize = 4096;
    const PERIODS: u64 = 2000;
    const OUT: u64 = 2;
    let mut md = header("Stage 3: CPU f64 Jacobi floor (A8 CPU clause), 4096 tracers, 2000 moon periods");
    md.push_str("Median and p99 of |C(t) − C(0)| / |C(0)| over all tracers, C from the exact initial state. A8 requires the CPU f64 WH median below 1e-8.\n\n| Seed | Method | spp | Median 1000 | p99 1000 | Median 2000 | p99 2000 | CPU s |\n|---:|---|---:|---:|---:|---:|---:|---:|\n");
    let mut csv = String::from("seed,method,spp,med1000,p99_1000,med2000,p99_2000\n");
    for seed in [20261217u64, 90210417] {
        let sc = scenario::ring_fixture(N, seed, true);
        let (tb, c0) = jacobi0(&sc);
        let inner = sc.period;
        let total = PERIODS as f64 * moon_period();
        let runs = [
            (spec("WH (KDK replica)", Scheme::Kdk, None), 16u64),
            (spec("WH (KDK replica)", Scheme::Kdk, None), 8),
            (spec("WHC5", Scheme::Dkd, Some(5)), 16),
            (
                Spec {
                    internal: true,
                    ..spec("WHC5 internal", Scheme::Dkd, Some(5))
                },
                16,
            ),
            (spec("WHC5", Scheme::Dkd, Some(5)), 8),
        ];
        for (s, spp) in runs {
            let n_steps = comparison::steps_for(spp, PERIODS, inner).div_ceil(OUT) * OUT;
            let mr = run_spec(&sc, &s, n_steps, OUT, total, None);
            let mut row = Vec::new();
            for k in 1..=OUT as usize {
                let t = k as f64 * total / OUT as f64;
                let j: Vec<f64> = (0..N)
                    .map(|i| {
                        ((jacobi_planet_centred(&tb, t, mr.run.pos[k][i], mr.run.vel[k][i]) - c0[i])
                            / c0[i])
                            .abs()
                    })
                    .collect();
                row.push(pct(j.clone(), 0.5));
                row.push(pct(j, 0.99));
            }
            let _ = writeln!(
                md,
                "| {seed} | {} | {spp} | {:.2e} | {:.2e} | {:.2e} | {:.2e} | {:.1} |",
                s.label, row[0], row[1], row[2], row[3], mr.cpu_s
            );
            let _ = writeln!(
                csv,
                "{seed},{},{spp},{:e},{:e},{:e},{:e}",
                s.label, row[0], row[1], row[2], row[3]
            );
            eprintln!("stage3 {seed} {} {spp} ({:.1} s)", s.label, mr.cpu_s);
        }
    }
    save("stage3.md", &md);
    save("stage3.csv", &csv);
}

/// POST-HOC (written after the confirmatory results): explain P5, P9 and
/// the 8-spp floor. Not part of the pre-registration.
fn posthoc() {
    let mut md = header("Post-hoc diagnostics (written after the confirmatory runs; exploratory)");
    let setup = Setup::new(Config {
        n_tracers: N_STAGE1,
        seed: SEEDS[0],
        moon_periods: PERIODS_STAGE1,
        steps_per_inner_orbit: vec![],
        reference_steps_per_inner_orbit: REF_SPP,
    });
    let refm = setup.run(Method::Rk4, REF_SPP, true, false);
    let lon = |p: Vec3| p.y.atan2(p.x);
    let wrap = |x: f64| (x + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;

    // A. Initial-condition mismatch → mean-motion offset → linear phase drift.
    md.push_str("## A. Does the uncorrected start explain the incumbent's error?\n\nFor each tracer, δa = a(C₅⁻¹(real₀)) − a(real₀). This is the semimajor-axis offset of the orbit that an uncorrected start effectively follows. Prediction: along-track error ≈ −(3/2)(δa/a)·n·t. Measured: longitude error against RK4 at 16 spp, RMS over tracers.\n\n");
    let spp = 16;
    let n_steps = setup.steps(spp);
    let dt = setup.total_time / n_steps as f64;
    let wh = WhTracers::new(&setup.moon.state, &setup.moon.force, dt).unwrap();
    let mut e = Ens::new(wh.gm_central, wh.perturber, wh.r.clone(), wh.v.clone(), dt);
    e.apply_closed(&corrector(5, -1.0));
    let da: Vec<f64> = (0..wh.r.len())
        .map(|i| {
            let a1 = elements(1.0, e.r[i], e.v[i]).0;
            let a0 = elements(1.0, wh.r[i], wh.v[i]).0;
            (a1 - a0) / a0
        })
        .collect();
    let rms = |v: &[f64]| (v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64).sqrt();
    let _ = writeln!(md, "RMS δa/a over 1024 tracers: {:.2e}; max {:.2e}.\n", rms(&da), da.iter().fold(0.0f64, |m, x| m.max(x.abs())));
    md.push_str("| Moon period | Predicted RMS Δλ | WH-DKD RMS Δλ | WHC5 internal RMS Δλ | WHC5 reported RMS Δλ |\n|---:|---:|---:|---:|---:|\n");
    let runs: Vec<Run> = [
        spec("WH-DKD", Scheme::Dkd, None),
        Spec {
            internal: true,
            ..spec("WHC5 internal", Scheme::Dkd, Some(5))
        },
        spec("WHC5", Scheme::Dkd, Some(5)),
    ]
    .iter()
    .map(|s| run_spec(&setup.moon, s, n_steps, PERIODS_STAGE1, setup.total_time, None).run)
    .collect();
    for k in [1usize, 2, 5, 10] {
        let t = setup.output_times[k];
        let pred: Vec<f64> = (0..da.len())
            .map(|i| -1.5 * da[i] * setup.r0[i].powf(-1.5) * t)
            .collect();
        let meas = |r: &Run| -> f64 {
            let v: Vec<f64> = (0..da.len())
                .map(|i| wrap(lon(r.pos[k][i]) - lon(refm.pos[k][i])))
                .collect();
            rms(&v)
        };
        let _ = writeln!(
            md,
            "| {k} | {:.2e} | {:.2e} | {:.2e} | {:.2e} |",
            rms(&pred),
            meas(&runs[0]),
            meas(&runs[1]),
            meas(&runs[2])
        );
    }
    // Correlation between predicted and measured per-tracer drift at 10.
    let k = 10;
    let t = setup.output_times[k];
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for i in 0..da.len() {
        let x = -1.5 * da[i] * setup.r0[i].powf(-1.5) * t;
        let y = wrap(lon(runs[0].pos[k][i]) - lon(refm.pos[k][i]));
        sxy += x * y;
        sxx += x * x;
        syy += y * y;
    }
    let _ = writeln!(
        md,
        "\nPer-tracer correlation, predicted against WH-DKD Δλ at period 10: {:.3}; regression slope {:.3}.\n",
        sxy / (sxx * syy).sqrt(),
        sxy / sxx
    );

    // B. Where is the 8-spp floor? Per-radius moon-effect error.
    md.push_str("## B. Radial structure of the residual error\n\nRMS over tracers in each 0.02 radial bin of |(m − c) − (R − R_c)| at the final output, divided by the global RMS reference displacement. Step-alias radii (j (n − n_m) dt = 2πk, j ≤ 12) are listed for each spp.\n\n");
    let refc = setup.run(Method::Rk4, REF_SPP, false, false);
    let mut header_row = String::from("| r₀ bin |");
    let mut cols: Vec<Vec<f64>> = Vec::new();
    for (s, spp) in [
        (spec("WH", Scheme::Kdk, None), 8u64),
        (spec("WHC5", Scheme::Dkd, Some(5)), 8),
        (spec("WHC5", Scheme::Dkd, Some(5)), 12),
        (spec("WHC5", Scheme::Dkd, Some(5)), 16),
    ] {
        let n = setup.steps(spp);
        let mr = run_spec(&setup.moon, &s, n, PERIODS_STAGE1, setup.total_time, None).run;
        let c = setup.run(Method::WisdomHolman, spp, false, false);
        let k = mr.pos.len() - 1;
        let sref: f64 = (0..1024).map(|i| (refm.pos[k][i] - refc.pos[k][i]).norm2()).sum::<f64>() / 1024.0;
        let mut col = vec![0.0; 15];
        let mut cnt = vec![0usize; 15];
        for i in 0..1024 {
            let b = (((setup.r0[i] - 0.55) / 0.02) as usize).min(14);
            let err = ((mr.pos[k][i] - c.pos[k][i]) - (refm.pos[k][i] - refc.pos[k][i])).norm2();
            col[b] += err;
            cnt[b] += 1;
        }
        for b in 0..15 {
            col[b] = (col[b] / cnt[b].max(1) as f64 / sref).sqrt();
        }
        cols.push(col);
        let _ = write!(header_row, " {} {spp} |", s.label);
        let dts = setup.total_time / n as f64;
        let alias = cosmos_reference::lanes::step_alias_radii(dts, 1.0, 1.0, 1e-5, 12);
        let _ = writeln!(
            md,
            "Alias radii at {spp} spp: {}",
            alias
                .iter()
                .map(|(r, j, k)| format!("{r:.3} ({j},{k})"))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    md.push('\n');
    md.push_str(&header_row);
    md.push_str("\n|---|---:|---:|---:|---:|\n");
    for b in 0..15 {
        let _ = writeln!(
            md,
            "| {:.2}–{:.2} | {:.2e} | {:.2e} | {:.2e} | {:.2e} |",
            0.55 + 0.02 * b as f64,
            0.57 + 0.02 * b as f64,
            cols[0][b],
            cols[1][b],
            cols[2][b],
            cols[3][b]
        );
    }
    save("posthoc.md", &md);
}

fn main() {
    let cmd = std::env::args().nth(1).unwrap_or_default();
    let t = Instant::now();
    match cmd.as_str() {
        "smoke" => smoke(),
        "costs" => costs(),
        "stage1" => stage1(),
        "edits" => edits(),
        "outputs" => outputs(),
        "stage2" => stage2(false),
        "posthoc-stage2" => stage2(true),
        "stage3" => stage3(),
        "posthoc" => posthoc(),
        _ => {
            eprintln!("usage: corrector-study smoke|costs|stage1|edits|outputs|stage2|stage3");
            std::process::exit(2);
        }
    }
    eprintln!("{cmd}: {:.1} s", t.elapsed().as_secs_f64());
}
