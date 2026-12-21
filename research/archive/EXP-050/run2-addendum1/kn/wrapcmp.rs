//! EXP-049 dump harness (docs/validation/phase-wrap-fix-registration.md),
//! reused by EXP-050 (docs/validation/phase-wrap-guard-protocol.md) with
//! `k2` and `gn` added.
//!
//! ```text
//! cosmos-bench wrapcmp k2 --out FILE [--refusals]
//! cosmos-bench wrapcmp gn --out FILE
//! cosmos-bench wrapcmp r1 --out DIR [--n 1024,100000]
//! cosmos-bench wrapcmp records --set NAME --records A,B,C --live-digests FILE --out DIR
//! cosmos-bench wrapcmp time --out FILE [--repeats K]
//! ```
//!
//! This file is built unchanged into two trees: the fixed build and the
//! comparator, `c29f913` plus this file and its registration in `main.rs`
//! (registration addendum A4). It therefore uses only APIs public at
//! `c29f913`. It writes raw readbacks and checksums; the comparison and
//! the verdicts are made by `wrapcheck` in the fixed build.
//!
//! - `r1`: boundary and control runs on `RingSim`, placed through the
//!   public `RingSim::step` as EXP-047 W did, with injected faults for the
//!   negative controls N1 (skip a step) and N4 (an extra step), the CPU f64
//!   `WhTracers` reference for R1b, per-tracer counter deltas for R1c and
//!   the dispatch split for R1d.
//! - `records`: every record replayed from tick 0 by seeks in five dispatch
//!   modes, `checksum_live` after every seek frame, raw readbacks at the
//!   checkpoints of the B1 table, and the viewer state digest at the end
//!   (B3).
//! - `time`: device time of single dispatches (P1).
use crate::metadata;
use cosmos_core::Vec3;
use cosmos_core::replay::{Replay, dispatches};
use cosmos_core::scenario::{Scenario, ring_fixture};
use cosmos_core::session::Session;
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::{ReplayMode, RingSim};
use cosmos_gpu::ring_session::{GpuRing, GpuRingError, SeekCandidates, hill_radius};
use cosmos_gpu::wh::DIAG_U;
use cosmos_reference::wh::WhTracers;
use serde::Serialize;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

const SEED: u64 = 20261217;
const ECC_SEED: u64 = 4_900_049;
const WRAP: u64 = 1 << 32;

fn sync(ctx: &GpuContext) {
    cubecl::future::block_on(ctx.client.sync()).expect("sync");
}

fn write_json<T: Serialize>(out: &Path, v: &T) {
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d).expect("output directory");
    }
    std::fs::write(out, serde_json::to_string_pretty(v).unwrap()).expect("write");
}

/// The release fixture (seed 20261217), `dt` = period / 16, as EXP-047 W.
fn fixture(n: usize) -> (Scenario, f64) {
    let sc = ring_fixture(n, SEED, true);
    let dt = sc.period / 16.0;
    (sc, dt)
}

/// R1a's eccentric population: the fixture's positions, with each
/// tracer's planet-relative tangential velocity scaled by a seeded factor
/// 1 ± (0.02 + 0.08 u), u uniform in [0, 1) (within [0.9, 1.1]).
fn eccentric(n: usize) -> (Scenario, f64) {
    let (mut sc, dt) = fixture(n);
    let pv = sc.state.massive.vel[0];
    let pp = sc.state.massive.pos[0];
    let mut x = ECC_SEED;
    let mut next = || {
        // splitmix64
        x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    };
    for i in 0..sc.state.tracers.pos.len() {
        let r = sc.state.tracers.pos[i] - pp;
        let v = sc.state.tracers.vel[i] - pv;
        let rh = r * (1.0 / r.norm());
        let vr = rh * v.dot(rh);
        let vt = v - vr;
        let sign = if next() < 0.5 { -1.0 } else { 1.0 };
        let f = 1.0 + sign * (0.02 + 0.08 * next());
        sc.state.tracers.vel[i] = pv + vr + vt * f;
    }
    (sc, dt)
}

fn ring(ctx: &GpuContext, sc: &Scenario, dt: f64) -> RingSim {
    RingSim::new(ctx, sc, dt, 3.0 * hill_radius(1e-5, 1.0)).expect("ring")
}

/// Raw readback of every mutable buffer, in the order state, outputs
/// (position then velocity), diagnostics, encounter minimum.
struct Raw {
    state: Vec<[f32; 4]>,
    pos: Vec<[f32; 4]>,
    vel: Vec<[f32; 4]>,
    diag: Vec<u32>,
    emin: Vec<f32>,
}

fn read_raw(ctx: &GpuContext, sim: &RingSim) -> Raw {
    sync(ctx);
    let c = &ctx.client;
    let (pos, vel) = sim.read_outputs(c);
    Raw {
        state: sim.read_state(c),
        pos,
        vel,
        diag: sim.read_diag(c),
        emin: sim.read_enc_min(c),
    }
}

fn write_raw(path: &Path, r: &Raw) {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path).expect("raw dump"));
    for v in [&r.state, &r.pos, &r.vel] {
        for q in v.iter() {
            for x in q {
                f.write_all(&x.to_bits().to_le_bytes()).unwrap();
            }
        }
    }
    for w in &r.diag {
        f.write_all(&w.to_le_bytes()).unwrap();
    }
    for x in &r.emin {
        f.write_all(&x.to_bits().to_le_bytes()).unwrap();
    }
}

fn sha256_file(path: &Path) -> String {
    use sha2::{Digest, Sha256};
    let b = std::fs::read(path).expect("read dump");
    Sha256::digest(&b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

// ------------------------------------------------------------------ r1

#[derive(Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "kebab-case")]
enum Pop {
    Fixture,
    Eccentric,
}

#[derive(Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "kebab-case")]
enum Moon {
    /// G·m = 0 from step 0 (R1a).
    Off,
    /// The fixture's 1e-5.
    Nominal,
    /// Edited to 1e-3 at S₀.
    Heavy,
}

#[derive(Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "kebab-case")]
enum Fault {
    None,
    /// N1: the first claimed step is not dispatched.
    Skip,
    /// N4: one step more is dispatched than claimed.
    Extra,
}

#[derive(Serialize, Clone)]
struct Spec {
    id: String,
    pop: Pop,
    n: usize,
    s0: u64,
    moon: Moon,
    /// Encounter radius in units of r₀ (`None`: the fixture's 3 Hill radii).
    radius_r0: Option<f64>,
    schedule: Vec<u64>,
    fault: Fault,
    /// Raw readbacks after every batch (else at S₀ and the end only).
    dump_every_batch: bool,
}

#[derive(Serialize, Default)]
struct CounterDelta {
    /// Per-tracer delta since S₀ (wrapping u32), min and max over tracers.
    it_sum_min: u64,
    it_sum_max: u64,
    it_max_max: u32,
    fails_min: u64,
    fails_max: u64,
    enc_min: u64,
    enc_max: u64,
    nonfinite: usize,
}

#[derive(Serialize)]
struct Capture {
    /// Claimed absolute tick and steps since S₀.
    tick: u64,
    claimed: u64,
    /// GPU dispatches issued by this batch, and `dispatches()` for it.
    gpu_dispatches: u64,
    core_split: Vec<(u64, u64)>,
    max_dpos: f64,
    max_dvel: f64,
    /// Largest tracer–moon distance in the reference at this tick (r₀ = 1).
    max_moon_distance: f64,
    counters: CounterDelta,
    raw: Option<String>,
    raw_sha256: Option<String>,
}

#[derive(Serialize)]
struct RunOut {
    spec: Spec,
    /// Every tracer bound (negative planet-centred specific energy) in the
    /// reference at S₀ (R1c (i)).
    all_bound_at_s0: bool,
    min_specific_energy: f64,
    raw_s0: Option<String>,
    raw_s0_sha256: Option<String>,
    captures: Vec<Capture>,
}

fn counters(now: &[u32], base: &[u32]) -> CounterDelta {
    let n = now.len() / DIAG_U;
    let mut c = CounterDelta {
        it_sum_min: u64::MAX,
        fails_min: u64::MAX,
        enc_min: u64::MAX,
        ..Default::default()
    };
    for i in 0..n {
        let d = &now[i * DIAG_U..(i + 1) * DIAG_U];
        let b = &base[i * DIAG_U..(i + 1) * DIAG_U];
        let it = d[0].wrapping_sub(b[0]) as u64;
        let fl = d[2].wrapping_sub(b[2]) as u64;
        let en = d[3].wrapping_sub(b[3]) as u64;
        c.it_sum_min = c.it_sum_min.min(it);
        c.it_sum_max = c.it_sum_max.max(it);
        c.it_max_max = c.it_max_max.max(d[1]);
        c.fails_min = c.fails_min.min(fl);
        c.fails_max = c.fails_max.max(fl);
        c.enc_min = c.enc_min.min(en);
        c.enc_max = c.enc_max.max(en);
        if d[5] != 0 {
            c.nonfinite += 1;
        }
    }
    c
}

fn reference_error(raw: &Raw, cpu: &WhTracers) -> (f64, f64) {
    let (mut dp, mut dv) = (0.0f64, 0.0f64);
    for i in 0..raw.pos.len() {
        let (p, v) = (raw.pos[i], raw.vel[i]);
        let (r, w) = (cpu.r[i], cpu.v[i]);
        dp = dp.max(((p[0] as f64 - r.x).powi(2) + (p[1] as f64 - r.y).powi(2)).sqrt());
        dv = dv.max(((v[0] as f64 - w.x).powi(2) + (v[1] as f64 - w.y).powi(2)).sqrt());
    }
    (dp, dv)
}

fn max_moon_distance(sim: &RingSim, cpu: &WhTracers) -> f64 {
    let m = sim.moon_relative(cpu.step as f64 * sim.dt);
    cpu.r
        .iter()
        .map(|r| ((r.x - m.x).powi(2) + (r.y - m.y).powi(2)).sqrt())
        .fold(0.0, f64::max)
}

fn run_spec(ctx: &GpuContext, spec: &Spec, dir: &Path) -> RunOut {
    let (sc, dt) = match spec.pop {
        Pop::Fixture => fixture(spec.n),
        Pop::Eccentric => eccentric(spec.n),
    };
    let mut sim = ring(ctx, &sc, dt);
    if spec.moon == Moon::Off {
        sim.set_moon_gm(0.0).expect("moon off");
    }
    // Place the clock: a normal one-step dispatch ending at S₀ puts the
    // drawable outputs at S₀ (EXP-047 W).
    sim.step = spec.s0 - 1;
    sim.advance(&ctx.client, 1);
    assert_eq!(sim.step, spec.s0);
    if spec.moon == Moon::Heavy {
        sim.set_moon_gm(1e-3).expect("edit");
    }
    if let Some(r) = spec.radius_r0 {
        sim.encounter_radius = r;
    }
    let base = read_raw(ctx, &sim);
    let mut cpu = WhTracers::new(&sc.state, &sc.force, dt).expect("reference");
    cpu.step = spec.s0;
    cpu.perturber = Some(sim.two_body);
    for i in 0..sim.n {
        let (p, v) = (base.pos[i], base.vel[i]);
        cpu.r[i] = Vec3::new(p[0] as f64, p[1] as f64, 0.0);
        cpu.v[i] = Vec3::new(v[0] as f64, v[1] as f64, 0.0);
    }
    let gm_planet = cpu.gm_central;
    let min_e = cpu
        .r
        .iter()
        .zip(&cpu.v)
        .map(|(r, v)| 0.5 * v.dot(*v) - gm_planet / r.norm())
        .fold(f64::INFINITY, f64::min);
    let save = |raw: &Raw, name: &str| -> (String, String) {
        let p = dir.join(name);
        write_raw(&p, raw);
        let h = sha256_file(&p);
        (name.to_string(), h)
    };
    let (raw_s0, raw_s0_sha) = if spec.n <= 1024 || spec.dump_every_batch || spec.moon == Moon::Off
    {
        let (a, b) = save(&base, &format!("{}-s0.bin", spec.id));
        (Some(a), Some(b))
    } else {
        (None, None)
    };
    let mut caps = Vec::new();
    let mut claimed = 0u64;
    let last = spec.schedule.len() - 1;
    for (bi, &b) in spec.schedule.iter().enumerate() {
        let start = sim.step;
        let d0 = sim.dispatches;
        match (spec.fault, bi) {
            (Fault::Skip, 0) => {
                // N1: claim b steps, dispatch b − 1 after moving the clock.
                sim.step += 1;
                if b > 1 {
                    sim.advance(&ctx.client, b - 1);
                }
            }
            (Fault::Extra, x) if x == last => {
                // N4: dispatch b + 1, claim b.
                sim.advance(&ctx.client, b + 1);
                sim.step -= 1;
            }
            _ => sim.advance(&ctx.client, b),
        }
        claimed += b;
        for _ in 0..b {
            cpu.step();
        }
        let now = read_raw(ctx, &sim);
        let (dp, dv) = reference_error(&now, &cpu);
        let dump =
            spec.dump_every_batch || (bi == last && (spec.n <= 1024 || spec.moon == Moon::Off));
        let (raw, sha) = if dump {
            let (a, h) = save(&now, &format!("{}-b{bi:02}.bin", spec.id));
            (Some(a), Some(h))
        } else {
            (None, None)
        };
        caps.push(Capture {
            tick: start + b,
            claimed,
            gpu_dispatches: sim.dispatches - d0,
            core_split: dispatches(start, b).expect("split").collect(),
            max_dpos: dp,
            max_dvel: dv,
            max_moon_distance: max_moon_distance(&sim, &cpu),
            counters: counters(&now.diag, &base.diag),
            raw,
            raw_sha256: sha,
        });
    }
    RunOut {
        spec: spec.clone(),
        all_bound_at_s0: min_e < 0.0,
        min_specific_energy: min_e,
        raw_s0,
        raw_s0_sha256: raw_s0_sha,
        captures: caps,
    }
}

/// The registered R1 run list (addendum §2 R, N1, N3, N4; N3 is this list
/// run by the comparator build).
fn r1_specs(ns: &[usize]) -> Vec<Spec> {
    let b8 = [WRAP - 8, 2 * WRAP - 8];
    let c8 = [(1u64 << 30) - 8, (1u64 << 31) - 8];
    let b1 = [WRAP - 1];
    let c1 = [(1u64 << 30) - 1, (1u64 << 31) - 1];
    let ones = |k: usize| vec![1u64; k];
    let sched8: Vec<(&str, Vec<u64>)> = vec![
        ("one16", vec![16]),
        ("ones16", ones(16)),
        ("4-4-8", vec![4, 4, 8]),
        ("one8", vec![8]),
    ];
    let sched1: Vec<(&str, Vec<u64>)> = vec![
        ("one1", vec![1]),
        ("one2", vec![2]),
        ("one8", vec![8]),
        ("one16", vec![16]),
        ("ones16", ones(16)),
        ("4-4-8", vec![4, 4, 8]),
    ];
    let mut v = Vec::new();
    for &n in ns {
        for (pop, moon, tag) in [
            (Pop::Eccentric, Moon::Off, "ecc-off"),
            (Pop::Fixture, Moon::Nominal, "fix-nom"),
            (Pop::Fixture, Moon::Heavy, "fix-heavy"),
        ] {
            for (offs, scheds, control) in [
                (&b8[..], &sched8, false),
                (&c8[..], &sched8, true),
                (&b1[..], &sched1, false),
                (&c1[..], &sched1, true),
            ] {
                for &s0 in offs {
                    for (sn, s) in scheds.iter() {
                        v.push(Spec {
                            id: format!("n{n}-{tag}-s{s0}-{sn}"),
                            pop,
                            n,
                            s0,
                            moon,
                            radius_r0: None,
                            schedule: s.clone(),
                            fault: Fault::None,
                            // B1 offset controls: raw after every batch.
                            dump_every_batch: n <= 1024 || control,
                        });
                    }
                }
            }
            // N1 and N4 at the boundary and at a control.
            for s0 in [WRAP - 8, (1u64 << 30) - 8] {
                for (fault, fname) in [(Fault::Skip, "n1skip"), (Fault::Extra, "n4extra")] {
                    for (sn, s) in [("one16", vec![16u64]), ("ones16", ones(16))] {
                        v.push(Spec {
                            id: format!("n{n}-{tag}-s{s0}-{sn}-{fname}"),
                            pop,
                            n,
                            s0,
                            moon,
                            radius_r0: None,
                            schedule: s,
                            fault,
                            dump_every_batch: n <= 1024,
                        });
                    }
                }
            }
        }
        // R1c (iii): encounter radii above every tracer–moon distance and
        // effectively zero.
        for (moon, tag) in [(Moon::Nominal, "fix-nom"), (Moon::Heavy, "fix-heavy")] {
            for s0 in [WRAP - 8, WRAP - 1, 2 * WRAP - 8, (1u64 << 30) - 8] {
                for (r, rn) in [(10.0, "r10"), (1e-9, "r0")] {
                    for (sn, s) in [("one16", vec![16u64]), ("ones16", ones(16))] {
                        v.push(Spec {
                            id: format!("n{n}-{tag}-{rn}-s{s0}-{sn}"),
                            pop: Pop::Fixture,
                            n,
                            s0,
                            moon,
                            radius_r0: Some(r),
                            schedule: s,
                            fault: Fault::None,
                            dump_every_batch: false,
                        });
                    }
                }
            }
        }
    }
    v
}

#[derive(Serialize)]
struct R1Report {
    note: &'static str,
    metadata: metadata::Metadata,
    adapter: String,
    runs: Vec<RunOut>,
}

fn r1(args: &[String]) -> ExitCode {
    let mut out = None;
    let mut ns = vec![1024usize, 100_000];
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                out = args.get(i + 1).map(PathBuf::from);
                i += 1;
            }
            "--n" => {
                ns = args[i + 1].split(',').map(|x| x.parse().unwrap()).collect();
                i += 1;
            }
            o => {
                eprintln!("unknown argument {o}");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }
    let Some(dir) = out else {
        eprintln!("usage: cosmos-bench wrapcmp r1 --out DIR [--n 1024,100000]");
        return ExitCode::from(2);
    };
    std::fs::create_dir_all(&dir).expect("out dir");
    let ctx = GpuContext::new().expect("GPU");
    let specs = r1_specs(&ns);
    let mut runs = Vec::new();
    for (k, s) in specs.iter().enumerate() {
        let r = run_spec(&ctx, s, &dir);
        let l = r.captures.last().unwrap();
        println!(
            "[{}/{}] {}: |dr| {:.2e} |dv| {:.2e} it {}..{} fails {}..{} enc {}..{}",
            k + 1,
            specs.len(),
            s.id,
            l.max_dpos,
            l.max_dvel,
            l.counters.it_sum_min,
            l.counters.it_sum_max,
            l.counters.fails_min,
            l.counters.fails_max,
            l.counters.enc_min,
            l.counters.enc_max
        );
        runs.push(r);
    }
    write_json(
        &dir.join("r1.json"),
        &R1Report {
            note: "EXP-049 R1 runs (registration addendum §2). Raw dumps: state, outputs, diagnostics, \
                   encounter minimum as little-endian words; the CPU f64 WhTracers reference starts from \
                   the GPU's outputs at S0.",
            metadata: metadata::collect(),
            adapter: ctx.adapter_summary(),
            runs,
        },
    );
    ExitCode::SUCCESS
}

// ------------------------------------------------------------- records

/// The five dispatch modes of B1 (addendum A4).
fn modes() -> Vec<(&'static str, SeekCandidates)> {
    let p = |s: &str| SeekCandidates::parse(s).expect("mode");
    vec![
        ("incumbent", p("none")),
        ("A2", p("A2")),
        ("D", p("D")),
        ("F", p("F")),
        ("A2+D+F", p("A2,D,F")),
    ]
}

fn viewer_state_digest(state: &[[f32; 4]], moon_gm: f64) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |bytes: &[u8]| {
        for &b in bytes {
            h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for s in state {
        for x in s {
            eat(&x.to_bits().to_le_bytes());
        }
    }
    eat(&moon_gm.to_bits().to_le_bytes());
    h
}

#[derive(Serialize)]
struct RecordRun {
    record: String,
    mode: String,
    tracers: u64,
    final_tick: u64,
    frames: u64,
    /// File of little-endian (tick: u64, checksum: u64) pairs, one per
    /// seek frame, and its SHA-256.
    checksums: String,
    checksums_sha256: String,
    raw_end: Option<String>,
    raw_end_sha256: Option<String>,
    end_digest: String,
    live_digest: Option<String>,
    live_match: Option<bool>,
    /// With `--expect`: the tick of the first frame whose checksum differs
    /// from the other build's (the run stopped there).
    first_mismatch_tick: Option<u64>,
}

fn records(args: &[String]) -> ExitCode {
    let (mut set, mut recs, mut live, mut out) = (None, Vec::new(), None, None);
    // The other build's output directory: stop a run at its first checksum
    // mismatch, with a raw dump there; and a re-run's raw dump tick.
    let (mut expect, mut dump_at): (Option<PathBuf>, Option<(String, u64)>) = (None, None);
    let mut i = 0;
    while i < args.len() {
        let v = args.get(i + 1).cloned();
        match args[i].as_str() {
            "--set" => set = v,
            "--records" => recs = v.unwrap().split(',').map(PathBuf::from).collect(),
            "--live-digests" => live = v.map(PathBuf::from),
            "--out" => out = v.map(PathBuf::from),
            "--expect" => expect = v.map(PathBuf::from),
            "--dump-at" => {
                // TAG:TICK
                let v = v.unwrap();
                let (t, k) = v.rsplit_once(':').expect("--dump-at TAG:TICK");
                dump_at = Some((t.to_string(), k.parse().expect("tick")));
            }
            o => {
                eprintln!("unknown argument {o}");
                return ExitCode::from(2);
            }
        }
        i += 2;
    }
    let (Some(set), Some(dir)) = (set, out) else {
        eprintln!(
            "usage: cosmos-bench wrapcmp records --set NAME --records A,B --live-digests F --out DIR"
        );
        return ExitCode::from(2);
    };
    std::fs::create_dir_all(&dir).expect("out dir");
    let have_live = live.is_some();
    let mut missing_live = 0usize;
    let live_map: serde_json::Map<String, serde_json::Value> = live
        .map(|p| {
            serde_json::from_str(&std::fs::read_to_string(p).expect("live digests")).expect("json")
        })
        .unwrap_or_default();
    let ctx = GpuContext::new().expect("GPU");
    let mut runs = Vec::new();
    for path in &recs {
        let replay =
            Arc::new(Replay::decode(&std::fs::read(path).expect("record")).expect("decode"));
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let n = replay.header().tracers;
        let end = replay.final_tick();
        for (mname, cands) in modes() {
            let mut s = Session::play(Arc::clone(&replay), |r, sc| {
                cosmos_reference::replay::preflight(r, &sc).map_err(GpuRingError)?;
                GpuRing::for_record_with(&ctx, r.header(), &sc, cands)
            })
            .expect("play");
            let b = cands.budget(n as usize, 1);
            let tag = format!("{set}-{name}-{mname}");
            let ck_path = dir.join(format!("{tag}.checksums"));
            let mut ck = std::io::BufWriter::new(std::fs::File::create(&ck_path).unwrap());
            let theirs: Option<Vec<u8>> = expect
                .as_ref()
                .and_then(|d| std::fs::read(d.join(format!("{tag}.checksums"))).ok());
            let mut frames = 0u64;
            let mut mismatch = None;
            while !s.seek_done(end) {
                s.seek_toward_capped(end, b.max_work, b.batch_cost, b.max_batches)
                    .expect("seek frame");
                frames += 1;
                let c = s.backend().sim.checksum_live(&ctx.client);
                ck.write_all(&s.tick().to_le_bytes()).unwrap();
                ck.write_all(&c.to_le_bytes()).unwrap();
                let here = dump_at
                    .as_ref()
                    .is_some_and(|(t, k)| *t == tag && *k == s.tick());
                let k = (frames as usize - 1) * 16;
                let differs = theirs.as_ref().is_some_and(|o| {
                    o.get(k..k + 16)
                        != Some(&[s.tick().to_le_bytes(), c.to_le_bytes()].concat()[..])
                });
                if here || differs {
                    let p = dir.join(format!("{tag}-tick{}.bin", s.tick()));
                    write_raw(&p, &read_raw(&ctx, &s.backend().sim));
                    if differs {
                        println!(
                            "{tag}: checksum differs at frame {frames}, tick {}; run stopped",
                            s.tick()
                        );
                        mismatch = Some(s.tick());
                        break;
                    }
                }
            }
            drop(ck);
            let sim = &s.backend().sim;
            let raw = read_raw(&ctx, sim);
            let exhaustive = n <= 100_000 || mname == "incumbent" || mname == "A2+D+F";
            let (raw_end, raw_sha) = if exhaustive {
                let p = dir.join(format!("{tag}-end.bin"));
                write_raw(&p, &raw);
                (
                    Some(p.file_name().unwrap().to_string_lossy().to_string()),
                    Some(sha256_file(&p)),
                )
            } else {
                (None, None)
            };
            let d = viewer_state_digest(&raw.state, sim.moon_gm());
            let live = live_map
                .get(&name)
                .and_then(|v| v.as_str())
                .map(str::to_string);
            if live.is_none() {
                missing_live += 1;
            }
            let live_match = live
                .as_ref()
                .map(|l| u64::from_str_radix(l.trim_start_matches("0x"), 16).ok() == Some(d));
            println!(
                "{tag}: {frames} frames to tick {}, digest {d:#018x} live {:?}",
                s.tick(),
                live_match
            );
            runs.push(RecordRun {
                record: path.display().to_string(),
                mode: mname.into(),
                tracers: n,
                final_tick: s.tick(),
                frames,
                checksums: ck_path.file_name().unwrap().to_string_lossy().to_string(),
                checksums_sha256: sha256_file(&ck_path),
                raw_end,
                raw_end_sha256: raw_sha,
                end_digest: format!("{d:#018x}"),
                live_digest: live,
                live_match,
                first_mismatch_tick: mismatch,
            });
        }
    }
    #[derive(Serialize)]
    struct Out {
        note: &'static str,
        metadata: metadata::Metadata,
        adapter: String,
        set: String,
        runs: Vec<RecordRun>,
    }
    write_json(
        &dir.join(format!("records-{set}.json")),
        &Out {
            note: "EXP-049 B1/B3: each record replayed from tick 0 by seek frames in five dispatch modes; \
                   checksum_live after every frame; raw end readbacks at the B1 table's checkpoints.",
            metadata: metadata::collect(),
            adapter: ctx.adapter_summary(),
            set,
            runs,
        },
    );
    // A record without a live digest cannot be judged for B3: a harness
    // failure, not a pass (EXP-049 deviation D2).
    if have_live && missing_live > 0 {
        eprintln!("{missing_live} run(s) have no live digest in the given file");
        return ExitCode::from(3);
    }
    ExitCode::SUCCESS
}

// ---------------------------------------------------------------- time

#[derive(Serialize)]
struct Cell {
    cell: String,
    tracers: usize,
    steps: u64,
    fused: bool,
    /// Per-dispatch device time: the slope between a window of `R_LO` and a
    /// window of `R_HI` back-to-back dispatches (EXP-049 deviation D3).
    device_ms: Vec<f64>,
    window_lo_ms: Vec<f64>,
    window_hi_ms: Vec<f64>,
}

/// Window sizes of the P1 slope (EXP-049 deviation D3). A single profiled
/// dispatch is not timed reliably by `client.profile` on this backend (a
/// 10k fused 1,024-step dispatch of about 1 ms read 1 µs), while windows of
/// several back-to-back dispatches grow linearly in their count. The slope
/// between two window sizes cancels any fixed part the window misses.
const R_LO: usize = 2;
const R_HI: usize = 34;

fn invoke(ctx: &GpuContext, sim: &mut RingSim, steps: u64, is_fused: bool) {
    if is_fused {
        let fused = ReplayMode {
            shared_window: false,
            fused: true,
            skip_draw: false,
        };
        sim.advance_batches(&ctx.client, &vec![1; steps as usize], fused, true);
    } else {
        sim.advance(&ctx.client, steps);
    }
}

/// Device time of one profiled window of `reps` back-to-back dispatches.
fn window(ctx: &GpuContext, sim: &mut RingSim, steps: u64, is_fused: bool, reps: usize) -> f64 {
    sync(ctx);
    let (_, profile) = ctx
        .client
        .profile(
            || {
                for _ in 0..reps {
                    invoke(ctx, sim, steps, is_fused);
                }
            },
            "exp049-p1",
        )
        .expect("profile");
    let ticks = cubecl::future::block_on(profile.resolve()).expect("device time");
    ticks.duration().as_secs_f64() * 1e3
}

/// Wall time of `reps` dispatches between two syncs, per dispatch.
fn wall(ctx: &GpuContext, sim: &mut RingSim, steps: u64, is_fused: bool, reps: usize) -> f64 {
    sync(ctx);
    let t = std::time::Instant::now();
    for _ in 0..reps {
        invoke(ctx, sim, steps, is_fused);
    }
    sync(ctx);
    t.elapsed().as_secs_f64() * 1e3 / reps as f64
}

fn p1_cases(n: usize) -> Vec<(String, u64, bool)> {
    let mut cases = vec![
        (format!("{n}-one-step"), 1, false),
        (format!("{n}-fused-1024"), 1024, true),
    ];
    if n == 1_000_000 {
        cases.push((format!("{n}-fused-241"), 241, true));
    }
    cases
}

/// P1: per-dispatch device time, `repeats` samples per cell after one
/// warm-up each. One-step `wh_polar` dispatches at 10k, 100k and 1M; fused
/// 1,024-step dispatches at each scale; F's 241-step frame at 1M. With
/// `--calibrate`, one build's window times for 1, 2, 4, 8 and 16 dispatches
/// and the wall time per dispatch instead (the D3 method check; it compares
/// no builds).
fn time(args: &[String]) -> ExitCode {
    let (mut out, mut repeats, mut calibrate) = (None, 3usize, false);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => out = args.get(i + 1).map(PathBuf::from),
            "--repeats" => repeats = args[i + 1].parse().unwrap(),
            "--calibrate" => {
                calibrate = true;
                i += 1;
                continue;
            }
            o => {
                eprintln!("unknown argument {o}");
                return ExitCode::from(2);
            }
        }
        i += 2;
    }
    let Some(out) = out else {
        eprintln!("usage: cosmos-bench wrapcmp time --out FILE [--repeats K] [--calibrate]");
        return ExitCode::from(2);
    };
    let ctx = GpuContext::new().expect("GPU");
    if calibrate {
        #[derive(Serialize)]
        struct Cal {
            cell: String,
            reps: Vec<usize>,
            window_ms: Vec<Vec<f64>>,
            wall_ms_per_dispatch: Vec<f64>,
        }
        let reps = [1usize, 2, 4, 8, 16];
        let mut cals = Vec::new();
        for n in [10_000usize, 100_000, 1_000_000] {
            let (sc, dt) = fixture(n);
            let mut sim = ring(&ctx, &sc, dt);
            for (name, steps, is_fused) in p1_cases(n) {
                window(&ctx, &mut sim, steps, is_fused, 2);
                let window_ms: Vec<Vec<f64>> = reps
                    .iter()
                    .map(|&r| {
                        (0..repeats)
                            .map(|_| window(&ctx, &mut sim, steps, is_fused, r))
                            .collect()
                    })
                    .collect();
                let wall_ms_per_dispatch = (0..repeats)
                    .map(|_| wall(&ctx, &mut sim, steps, is_fused, 8))
                    .collect();
                println!("{name}: windows {window_ms:?} wall/dispatch {wall_ms_per_dispatch:?}");
                cals.push(Cal {
                    cell: name,
                    reps: reps.to_vec(),
                    window_ms,
                    wall_ms_per_dispatch,
                });
            }
        }
        #[derive(Serialize)]
        struct CalOut {
            metadata: metadata::Metadata,
            adapter: String,
            calibration: Vec<Cal>,
        }
        write_json(
            &out,
            &CalOut {
                metadata: metadata::collect(),
                adapter: ctx.adapter_summary(),
                calibration: cals,
            },
        );
        return ExitCode::SUCCESS;
    }
    let mut cells = Vec::new();
    for n in [10_000usize, 100_000, 1_000_000] {
        let (sc, dt) = fixture(n);
        let mut sim = ring(&ctx, &sc, dt);
        for (name, steps, is_fused) in p1_cases(n) {
            let (mut t, mut lo, mut hi) = (Vec::new(), Vec::new(), Vec::new());
            for k in 0..=repeats {
                let w_lo = window(&ctx, &mut sim, steps, is_fused, R_LO);
                let w_hi = window(&ctx, &mut sim, steps, is_fused, R_HI);
                if k > 0 {
                    lo.push(w_lo);
                    hi.push(w_hi);
                    t.push((w_hi - w_lo) / (R_HI - R_LO) as f64);
                }
            }
            cells.push(Cell {
                cell: name,
                tracers: n,
                steps,
                fused: is_fused,
                device_ms: t,
                window_lo_ms: lo,
                window_hi_ms: hi,
            });
        }
    }
    #[derive(Serialize)]
    struct Out {
        metadata: metadata::Metadata,
        adapter: String,
        method: &'static str,
        cells: Vec<Cell>,
    }
    write_json(
        &out,
        &Out {
            metadata: metadata::collect(),
            adapter: ctx.adapter_summary(),
            method: "slope of profiled windows of 2 and 34 back-to-back dispatches (EXP-049 D3)",
            cells,
        },
    );
    ExitCode::SUCCESS
}

// ------------------------------------------------------------- EXP-050

/// The last supported tick of EXP-050, spelled out here because `c29f913`
/// (the comparator) has no such constant.
const EXP050_L: u64 = (1u64 << 32) - 2;

fn out_arg(args: &[String]) -> Option<PathBuf> {
    args.iter()
        .position(|a| a == "--out")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from)
}

#[derive(Serialize)]
struct Phase {
    phase: &'static str,
    dispatches: u64,
}

/// K2: the same successful dispatch schedule in both builds, run in a fresh
/// process with `CUBECL_DEBUG_LOG=<file>` so that every kernel compiled for
/// it is logged with its source. Every phase must dispatch (or compile) in
/// both builds; the dispatch counts per phase are recorded for comparison.
/// With `--refusals` (the candidate only), the EXP-050 refusals follow the
/// schedule, and the compilation log's length before and after them is
/// recorded: a refused request must add no dispatch and no log entry.
fn k2(args: &[String]) -> ExitCode {
    let Some(out) = out_arg(args) else {
        eprintln!("usage: cosmos-bench wrapcmp k2 --out FILE [--refusals]");
        return ExitCode::from(2);
    };
    let refusals = args.iter().any(|a| a == "--refusals");
    let log = std::env::var("CUBECL_DEBUG_LOG").ok();
    let ctx = GpuContext::new().expect("GPU");
    let (sc, dt) = fixture(10_000);
    let mut sim = ring(&ctx, &sc, dt);
    let mut phases = Vec::new();
    let mark = |sim: &RingSim, phases: &mut Vec<Phase>, phase: &'static str, d0: u64| {
        sync(&ctx);
        phases.push(Phase {
            phase,
            dispatches: sim.dispatches - d0,
        });
    };
    let frozen = ReplayMode::default();
    let shared = ReplayMode {
        shared_window: true,
        fused: false,
        skip_draw: false,
    };
    let fused_skip = ReplayMode {
        shared_window: true,
        fused: true,
        skip_draw: true,
    };
    let fused_draw = ReplayMode {
        shared_window: false,
        fused: true,
        skip_draw: false,
    };
    let d = sim.dispatches;
    sim.advance(&ctx.client, 1);
    mark(&sim, &mut phases, "advance one step", d);
    let d = sim.dispatches;
    sim.advance(&ctx.client, 8);
    mark(&sim, &mut phases, "advance eight steps", d);
    let d = sim.dispatches;
    sim.advance_batches(&ctx.client, &[4, 4], frozen, true);
    mark(&sim, &mut phases, "frozen batches [4, 4]", d);
    let d = sim.dispatches;
    sim.advance_batches(&ctx.client, &[4, 4], shared, true);
    mark(&sim, &mut phases, "shared-window batches [4, 4]", d);
    let d = sim.dispatches;
    sim.advance_batches(&ctx.client, &[1; 16], fused_skip, true);
    mark(&sim, &mut phases, "fused skip-draw batches [1 x 16]", d);
    let d = sim.dispatches;
    sim.advance_batches(&ctx.client, &[3, 5], fused_draw, false);
    mark(&sim, &mut phases, "fused drawing batches [3, 5]", d);
    sim.set_moon_gm(3e-5).expect("edit");
    let d = sim.dispatches;
    sim.advance(&ctx.client, 2);
    mark(&sim, &mut phases, "advance after an edit", d);
    let d = sim.dispatches;
    let snap = sim.snapshot(&ctx.client).expect("snapshot");
    sim.advance(&ctx.client, 3);
    sim.restore(&ctx.client, &snap);
    mark(&sim, &mut phases, "snapshot, advance, restore", d);
    let checksum = sim.checksum_live(&ctx.client);
    let prof = cosmos_gpu::profile::Profiler::new(&ctx.client);
    let hist_total = prof
        .histogram(&ctx.client, &sim)
        .expect("histogram")
        .hist
        .total();
    let summary = sim.summary(&ctx.client);
    sync(&ctx);
    let log_len = |path: &Option<String>| {
        path.as_ref()
            .and_then(|p| std::fs::metadata(p).ok())
            .map(|m| m.len())
    };
    let schedule_dispatches = sim.dispatches;
    let schedule_step = sim.step;
    let log_after_schedule = log_len(&log);
    #[derive(Serialize)]
    struct Refusal {
        request: String,
        refused: bool,
    }
    let mut refused = Vec::new();
    let mut log_after_refusals = None;
    let mut dispatches_after_refusals = None;
    let mut checksum_after_refusals = None;
    if refusals {
        sim.step = EXP050_L - 4;
        let d0 = sim.dispatches;
        let c0 = sim.checksum_live(&ctx.client);
        sync(&ctx);
        let l0 = log_len(&log);
        let quiet = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let mut try_req = |name: String, f: &mut dyn FnMut(&mut RingSim)| {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut sim)));
            refused.push(Refusal {
                request: name,
                refused: r.is_err(),
            });
        };
        try_req("advance 5 from L-4".into(), &mut |s| {
            s.advance(&ctx.client, 5)
        });
        try_req("advance u64::MAX from L-4".into(), &mut |s| {
            s.advance(&ctx.client, u64::MAX)
        });
        for (name, mode) in [
            ("frozen", frozen),
            ("shared", shared),
            ("fused skip-draw", fused_skip),
            ("fused drawing", fused_draw),
        ] {
            try_req(format!("{name} batches [2, 3] from L-4"), &mut |s| {
                s.advance_batches(&ctx.client, &[2, 3], mode, true)
            });
        }
        std::panic::set_hook(quiet);
        sync(&ctx);
        // Bracket only the refusals: the log is measured before the
        // checksum below launches (and profiles) another kernel.
        log_after_refusals = Some((l0, log_len(&log)));
        dispatches_after_refusals = Some(sim.dispatches - d0);
        checksum_after_refusals = Some(sim.checksum_live(&ctx.client) == c0);
    }
    #[derive(Serialize)]
    struct Out<'a> {
        note: &'static str,
        metadata: metadata::Metadata,
        adapter: String,
        cubecl_debug_log: Option<String>,
        phases: Vec<Phase>,
        schedule_dispatches: u64,
        schedule_step: u64,
        checksum: u64,
        histogram_total: u64,
        summary_encounter_steps: u64,
        log_bytes_after_schedule: Option<u64>,
        refusals: &'a [Refusal],
        dispatches_added_by_refusals: Option<u64>,
        state_unchanged_by_refusals: Option<bool>,
        log_bytes_before_and_after_refusals: Option<(Option<u64>, Option<u64>)>,
    }
    write_json(
        &out,
        &Out {
            note: "EXP-050 K2: one fixed successful dispatch schedule on the 10k release fixture; \
                   the CubeCL compilation log holds every kernel compiled for it.",
            metadata: metadata::collect(),
            adapter: ctx.adapter_summary(),
            cubecl_debug_log: log.clone(),
            phases,
            schedule_dispatches,
            schedule_step,
            checksum,
            histogram_total: hist_total,
            summary_encounter_steps: summary.encounter_steps,
            log_bytes_after_schedule: log_after_schedule,
            refusals: &refused,
            dispatches_added_by_refusals: dispatches_after_refusals,
            state_unchanged_by_refusals: checksum_after_refusals,
            log_bytes_before_and_after_refusals: log_after_refusals,
        },
    );
    ExitCode::SUCCESS
}

/// GN: the G1 refusal probed from outside, in a form that compiles at
/// `c29f913`. A ring placed at L - 2 through the public `RingSim::step`
/// is asked for 3 steps (to 2^32 - 1); the comparator executes it, the
/// candidate refuses it before any dispatch. Ends at L run in both.
fn gn(args: &[String]) -> ExitCode {
    let Some(out) = out_arg(args) else {
        eprintln!("usage: cosmos-bench wrapcmp gn --out FILE");
        return ExitCode::from(2);
    };
    let ctx = GpuContext::new().expect("GPU");
    let (sc, dt) = fixture(1024);
    #[derive(Serialize)]
    struct Case {
        start: u64,
        steps: u64,
        executed: bool,
        dispatches_added: u64,
        step_after: u64,
    }
    let mut cases = Vec::new();
    let quiet = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    for (start, steps) in [
        (EXP050_L - 2, 2),
        (EXP050_L - 2, 3),
        (EXP050_L - 2, 4),
        (EXP050_L, 1),
    ] {
        let mut sim = ring(&ctx, &sc, dt);
        sim.step = start;
        let d0 = sim.dispatches;
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            sim.advance(&ctx.client, steps)
        }));
        sync(&ctx);
        cases.push(Case {
            start,
            steps,
            executed: r.is_ok(),
            dispatches_added: sim.dispatches - d0,
            step_after: sim.step,
        });
    }
    std::panic::set_hook(quiet);
    #[derive(Serialize)]
    struct Out {
        note: &'static str,
        metadata: metadata::Metadata,
        last_supported_tick: u64,
        cases: Vec<Case>,
    }
    write_json(
        &out,
        &Out {
            note: "EXP-050 GN: requests from L - 2 run on a ring placed through RingSim::step",
            metadata: metadata::collect(),
            last_supported_tick: EXP050_L,
            cases,
        },
    );
    ExitCode::SUCCESS
}

pub fn run(args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("k2") => k2(&args[1..]),
        Some("gn") => gn(&args[1..]),
        Some("r1") => r1(&args[1..]),
        Some("records") => records(&args[1..]),
        Some("time") => time(&args[1..]),
        _ => {
            eprintln!("usage: cosmos-bench wrapcmp k2|gn|r1|records|time ...");
            ExitCode::from(2)
        }
    }
}
