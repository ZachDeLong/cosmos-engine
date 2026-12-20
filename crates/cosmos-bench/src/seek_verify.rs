//! EXP-047 verification battery (docs/validation/seek-performance-protocol.md,
//! V1–V3 and the twins; V6 lives in `crates/cosmos-gpu/tests/replay_modes.rs`).
//!
//! ```text
//! cosmos-bench seek-verify --cands LIST --records A.cosmosrp,B.cosmosrp
//!     [--twins] [--grid N] [--random N] [--seed S] [--out PATH]
//! ```
//!
//! The candidate path is driven as the viewer drives it: frames of
//! `Session::seek_toward_capped` under `SeekCandidates::budget`, backward
//! seeks by `Session::rewind` (B) or a fresh `Session::play`, cancels after a
//! number of frames. The reference is the incumbent (no candidates)
//! replaying once per batch, forward only. At every landing and cancel point
//! the candidate's full device state (tracer state, diagnostics, encounter
//! minimum, drawable outputs) and CPU fields (tick, moon G·m and mass bits,
//! two-body elements, edit list, encounter radius) are compared with the
//! reference at the same boundary through two independent 64-bit digests of
//! the raw words (a mismatch in either is a failure).

use crate::metadata;
use cosmos_core::pair::Pair;
use cosmos_core::replay::Replay;
use cosmos_core::rng::Rng;
use cosmos_core::session::Session;
use cosmos_core::timeline::Timeline;
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring_session::{
    GpuRing, GpuRingError, KeyframeOutcome, KeyframeStats, SeekCandidates, capture_keyframes,
    restore_common_keyframe,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

/// Digests of one full capture, per component.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
struct Capture {
    tick: u64,
    state: (u64, u64),
    diag: (u64, u64),
    enc_min: (u64, u64),
    outputs: (u64, u64),
    cpu: (u64, u64),
    /// The viewer's `state_digest` (raw state bits and moon G·m), for V3.
    state_digest: u64,
}

fn digest2(words: impl Iterator<Item = u32> + Clone) -> (u64, u64) {
    let mut a: u64 = 0xcbf2_9ce4_8422_2325;
    for w in words.clone() {
        for b in w.to_le_bytes() {
            a = (a ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    // Independent second digest: splitmix-style position-dependent sum.
    let mut s: u64 = 0;
    for (i, w) in words.enumerate() {
        let mut z = (w as u64) ^ ((i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        s = s.wrapping_add(z).rotate_left(1);
    }
    (a, s)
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

fn capture(ctx: &GpuContext, s: &Session<GpuRing>) -> Capture {
    let c = &ctx.client;
    cubecl::future::block_on(c.sync()).expect("sync");
    let sim = &s.backend().sim;
    let st = sim.read_state(c);
    let (p, v) = sim.read_outputs(c);
    let diag = sim.read_diag(c);
    let em = sim.read_enc_min(c);
    let cpu = format!(
        "{} {} {:?} {:?} {:#x} {} {:#x}",
        sim.step,
        sim.moon_gm().to_bits(),
        sim.two_body,
        sim.edits,
        sim.encounter_radius.to_bits(),
        s.tick(),
        s.moon_mass().to_bits()
    );
    let cpu_words: Vec<u32> = cpu.bytes().map(u32::from).collect();
    Capture {
        tick: s.tick(),
        state: digest2(st.iter().flatten().map(|x| x.to_bits())),
        diag: digest2(diag.iter().copied()),
        enc_min: digest2(em.iter().map(|x| x.to_bits())),
        outputs: digest2(p.iter().chain(v.iter()).flatten().map(|x| x.to_bits())),
        cpu: digest2(cpu_words.iter().copied()),
        state_digest: viewer_state_digest(&st, sim.moon_gm()),
    }
}

/// EXP-049 R3: every ring this run builds (rebuilds included) is re-based
/// at this absolute step (validation builds only).
#[cfg(feature = "validation")]
static OFFSET: std::sync::OnceLock<u64> = std::sync::OnceLock::new();

fn play(
    ctx: &GpuContext,
    replay: &Arc<Replay>,
    c: SeekCandidates,
) -> Result<Session<GpuRing>, String> {
    Session::play(Arc::clone(replay), |r, sc| {
        cosmos_reference::replay::preflight(r, &sc).map_err(GpuRingError)?;
        #[allow(unused_mut)]
        let mut g = GpuRing::for_record_with(ctx, r.header(), &sc, c)?;
        #[cfg(feature = "validation")]
        if let Some(&s0) = OFFSET.get() {
            g.rebase_for_validation(s0)?;
        }
        Ok(g)
    })
    .map_err(|e| e.to_string())
}

/// The candidate path, driven like the viewer.
struct Driver<'a> {
    ctx: &'a GpuContext,
    replay: Arc<Replay>,
    cands: SeekCandidates,
    session: Session<GpuRing>,
    rings: u64,
    rewinds: u64,
    rebuilds: u64,
    frames: u64,
    /// C test options: byte cap per ring, corrupt the best keyframe before
    /// every k-th seek, invalidate before every k-th seek.
    kf_cap: Option<u64>,
    corrupt_every: Option<u64>,
    invalidate_every: Option<u64>,
    seeks: u64,
    keyframe_restores: u64,
    corruptions: u64,
    resets: u64,
}

impl Driver<'_> {
    fn new_session(&mut self) -> Result<(), String> {
        self.session = play(self.ctx, &self.replay, self.cands)?;
        self.apply_cap();
        Ok(())
    }

    fn apply_cap(&mut self) {
        if let Some(cap) = self.kf_cap
            && let Some(k) = self
                .session
                .playback_backend_mut()
                .and_then(|r| r.keyframes.as_mut())
        {
            k.set_cap(cap);
        }
    }

    fn keyframe_stats(&self) -> Option<KeyframeStats> {
        self.session.backend().keyframes.as_ref().map(|k| k.stats)
    }
    /// Seek to `landing` (a recorded boundary), stopping after
    /// `cancel_after` frames if still running. Returns the tick reached.
    fn seek(&mut self, landing: u64, cancel_after: Option<u64>) -> Result<u64, String> {
        self.seeks += 1;
        let mut reset = landing < self.session.tick();
        if self.cands.keyframes {
            if self
                .invalidate_every
                .is_some_and(|k| self.seeks.is_multiple_of(k))
                && let Some(c) = self
                    .session
                    .playback_backend_mut()
                    .and_then(|r| r.keyframes.as_mut())
            {
                c.invalidate();
            }
            if self
                .corrupt_every
                .is_some_and(|k| self.seeks.is_multiple_of(k))
            {
                // Corrupt the keyframe the restore will pick (newest after
                // the seek's own source), so every injection is exercised.
                let current = self.session.tick();
                let source = if current <= landing { current } else { 0 };
                let ring = self.session.playback_backend_mut().unwrap();
                let best = ring
                    .keyframes
                    .as_ref()
                    .map(|k| k.ticks())
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|&t| t <= landing && t > source)
                    .max();
                if let Some(t) = best {
                    let buf = (self.seeks % 5) as usize;
                    if ring.corrupt_keyframe(t, buf, (self.seeks * 7 % 32) as u32) {
                        self.corruptions += 1;
                    }
                }
            }
            match restore_common_keyframe(&mut [&mut self.session], landing)? {
                KeyframeOutcome::Restored(_) => {
                    self.keyframe_restores += 1;
                    reset = false;
                }
                KeyframeOutcome::NeedsReset => {
                    self.resets += 1;
                    reset = true;
                }
                KeyframeOutcome::Unused => {}
            }
        }
        if reset {
            if self.session.rewind().map_err(|e| e.to_string())? {
                self.rewinds += 1;
            } else {
                self.new_session()?;
                self.rebuilds += 1;
            }
        }
        let n = self.replay.header().tracers as usize;
        let b = self.cands.budget(n, self.rings);
        let mut frames = 0;
        while !self.session.seek_done(landing) {
            self.session
                .seek_toward_capped(landing, b.max_work, b.batch_cost, b.max_batches)
                .map_err(|e| e.to_string())?;
            if self.cands.keyframes {
                capture_keyframes(&mut [&mut self.session]);
            }
            frames += 1;
            self.frames += 1;
            if cancel_after.is_some_and(|c| frames >= c) {
                break;
            }
        }
        // A zero-frame seek still applies the edits due at the landing.
        if frames == 0 {
            self.session
                .seek_toward_capped(landing, 0, 0, 0)
                .map_err(|e| e.to_string())?;
        }
        Ok(self.session.tick())
    }
}

#[derive(Serialize, Default)]
struct RunReport {
    record: String,
    run: String,
    tracers: u64,
    final_tick: u64,
    boundaries: usize,
    candidate_captures: usize,
    v1_landings: usize,
    v2_seeks: usize,
    v2_cancels: usize,
    keyframe_restores: u64,
    keyframe_resets: u64,
    injected_corruptions: u64,
    keyframes: Option<KeyframeStats>,
    rewinds: u64,
    rebuilds: u64,
    frames: u64,
    mismatches: BTreeMap<String, usize>,
    first_mismatch: Option<String>,
    /// V3: end-state digest of the candidate path against the record's
    /// live digest (when its trial JSON is beside it) and the reference.
    final_digest: String,
    live_digest: Option<String>,
    v3_live_match: Option<bool>,
    /// A one-bit change injected into the candidate's state at the end was
    /// reported as a state mismatch (and nothing else changed).
    power_check_detected: bool,
    pass: bool,
}

#[derive(Serialize)]
struct Report {
    note: &'static str,
    metadata: metadata::Metadata,
    adapter: String,
    candidates: String,
    /// EXP-049 R3: the absolute step every ring was re-based at.
    #[serde(skip_serializing_if = "Option::is_none")]
    offset: Option<u64>,
    grid: usize,
    random: usize,
    seed: u64,
    runs: Vec<RunReport>,
    pass: bool,
}

fn live_digest(record: &Path) -> Option<String> {
    let text = std::fs::read_to_string(record.with_extension("json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    v["end_digests"]
        .as_array()?
        .iter()
        .find(|d| d["run"] == "primary")
        .and_then(|d| d["digest"].as_str().map(str::to_string))
}

/// Keyframe test options (C, V5).
#[derive(Clone, Copy, Default)]
struct KfOpts {
    kf_cap: Option<u64>,
    corrupt_every: Option<u64>,
    invalidate_every: Option<u64>,
}

#[allow(clippy::too_many_arguments)]
fn verify_run(
    ctx: &GpuContext,
    record: &Path,
    run: &str,
    replay: Arc<Replay>,
    cands: SeekCandidates,
    grid: usize,
    random: usize,
    seed: u64,
    live: Option<String>,
    opts: KfOpts,
) -> Result<RunReport, String> {
    let tl = Timeline::new(&replay);
    let n = replay.header().tracers;
    let (grid, random) = if n >= 1_000_000 {
        (grid.min(16), random.min(50))
    } else {
        (grid, random)
    };
    let mut rep = RunReport {
        record: record.display().to_string(),
        run: run.into(),
        tracers: n,
        final_tick: tl.final_tick,
        boundaries: tl.boundaries.len(),
        live_digest: live.clone(),
        ..Default::default()
    };
    let mut caps: Vec<Capture> = Vec::new();
    let mut drv = Driver {
        ctx,
        replay: Arc::clone(&replay),
        cands,
        session: play(ctx, &replay, cands)?,
        rings: 1,
        rewinds: 0,
        rebuilds: 0,
        frames: 0,
        kf_cap: opts.kf_cap,
        corrupt_every: opts.corrupt_every,
        invalidate_every: opts.invalidate_every,
        seeks: 0,
        keyframe_restores: 0,
        corruptions: 0,
        resets: 0,
    };
    drv.apply_cap();
    // V1: every edit boundary and the boundaries either side, evenly spaced
    // boundaries and the final tick, ascending, then a descending pass of
    // every fourth (backward seeks: B's restore or a rebuild).
    let b = &tl.boundaries;
    let mut ticks: Vec<u64> = Vec::new();
    for m in &tl.markers {
        let i = b.partition_point(|&x| x < m.tick);
        for j in [i.saturating_sub(1), i, (i + 1).min(b.len() - 1)] {
            ticks.push(b[j]);
        }
    }
    for k in 0..grid {
        ticks.push(b[k * (b.len() - 1) / grid.max(1)]);
    }
    ticks.push(tl.final_tick);
    ticks.sort_unstable();
    ticks.dedup();
    for &t in &ticks {
        let got = drv.seek(t, None)?;
        if got != t {
            return Err(format!("{run}: V1 seek to {t} landed at {got}"));
        }
        caps.push(capture(ctx, &drv.session));
    }
    rep.v1_landings = ticks.len();
    let final_cap = *caps.last().unwrap();
    rep.final_digest = format!("{:#018x}", final_cap.state_digest);
    for &t in ticks.iter().rev().step_by(4) {
        drv.seek(t, None)?;
        caps.push(capture(ctx, &drv.session));
        rep.v1_landings += 1;
    }
    // V2: seeded random seeks, a quarter cancelled after 1–4 frames; the
    // frame budget alternates between one ring and three (twins open).
    let mut rng = Rng::new(seed ^ n);
    for _ in 0..random {
        let target = rng.next_u64() % (tl.final_tick + 1);
        let landing = tl.landing(target).tick;
        let cancel = rng
            .next_u64()
            .is_multiple_of(4)
            .then(|| 1 + rng.next_u64() % 4);
        drv.rings = if rng.next_u64().is_multiple_of(2) {
            1
        } else {
            3
        };
        let got = drv.seek(landing, cancel)?;
        if cancel.is_none() && got != landing {
            return Err(format!("{run}: V2 seek to {landing} landed at {got}"));
        }
        if cancel.is_some() && got != landing {
            rep.v2_cancels += 1;
        }
        caps.push(capture(ctx, &drv.session));
        rep.v2_seeks += 1;
    }
    // Detection power: flip the lowest bit of one state word of the
    // candidate at its last capture tick; that capture must mismatch.
    {
        let c = &ctx.client;
        let sim = &drv.session.backend().sim;
        let (mut f, u) = sim.gather(c, &[0]);
        f[1] = f32::from_bits(f[1].to_bits() ^ 1);
        sim.scatter(c, &[0], &f, &u);
    }
    let injected = capture(ctx, &drv.session);
    rep.candidate_captures = caps.len();
    rep.keyframe_restores = drv.keyframe_restores;
    rep.keyframe_resets = drv.resets;
    rep.injected_corruptions = drv.corruptions;
    rep.keyframes = drv.keyframe_stats();
    rep.rewinds = drv.rewinds;
    rep.rebuilds = drv.rebuilds;
    rep.frames = drv.frames;
    drop(drv);

    // Reference: the incumbent, once per batch, forward through every tick
    // the candidate was captured at.
    let mut need: Vec<u64> = caps.iter().map(|c| c.tick).collect();
    need.sort_unstable();
    need.dedup();
    let mut reference = play(ctx, &replay, SeekCandidates::default())?;
    let mut want: BTreeMap<u64, Capture> = BTreeMap::new();
    for &t in &need {
        while !reference.seek_done(t) {
            reference
                .seek_toward(t, u64::MAX)
                .map_err(|e| e.to_string())?;
        }
        if reference.tick() != t {
            return Err(format!(
                "{run}: reference reached {} for {t}",
                reference.tick()
            ));
        }
        want.insert(t, capture(ctx, &reference));
    }
    for c in &caps {
        let w = &want[&c.tick];
        for (name, a, b) in [
            ("state", c.state, w.state),
            ("diagnostics", c.diag, w.diag),
            ("encounter_min", c.enc_min, w.enc_min),
            ("outputs", c.outputs, w.outputs),
            ("cpu", c.cpu, w.cpu),
        ] {
            if a != b {
                *rep.mismatches.entry(name.into()).or_default() += 1;
                rep.first_mismatch
                    .get_or_insert_with(|| format!("{name} at tick {}", c.tick));
            }
        }
    }
    let w = &want[&injected.tick];
    rep.power_check_detected = injected.state != w.state && injected.diag == w.diag;
    rep.v3_live_match = live.map(|d| d == rep.final_digest);
    let ref_final = want[&tl.final_tick].state_digest;
    // V5: every injected corruption must have been caught.
    let caught = rep.keyframes.map_or(0, |k| k.check_failures);
    rep.pass = rep.power_check_detected
        && rep.mismatches.is_empty()
        && caught >= rep.injected_corruptions
        && rep.v3_live_match != Some(false)
        && ref_final == final_cap.state_digest;
    Ok(rep)
}

pub fn run(args: &[String]) -> ExitCode {
    let usage = "usage: cosmos-bench seek-verify --cands LIST --records A,B [--twins] \
                 [--grid N] [--random N] [--seed S] [--out PATH]\n\
                 [--live-digests FILE.json] [--require-live]";
    let mut cands = None;
    let mut records: Vec<PathBuf> = Vec::new();
    let mut twins = false;
    let mut grid = 64usize;
    let mut random = 200usize;
    let mut seed = 47u64;
    let mut opts = KfOpts::default();
    let mut out = PathBuf::from("target/exp-047/stage1/verify.json");
    // Stage 2: live end digests supplied by file name (the archived
    // Milestone 3 records and the receipted confirmation records have no
    // trial JSON beside them), and V3 required for every primary run.
    let mut live_map: std::collections::BTreeMap<String, String> = Default::default();
    let mut require_live = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().unwrap_or_default();
        match a.as_str() {
            "--cands" => cands = Some(val()),
            "--records" => records = val().split(',').map(PathBuf::from).collect(),
            "--twins" => twins = true,
            "--grid" => grid = val().parse().expect("--grid N"),
            "--random" => random = val().parse().expect("--random N"),
            "--seed" => seed = val().parse().expect("--seed S"),
            "--kf-cap-mib" => opts.kf_cap = Some(val().parse::<u64>().expect("MiB") << 20),
            "--kf-cap-keyframes" => {
                // Set per run below from the ring's snapshot size.
                opts.kf_cap = Some(u64::MAX - val().parse::<u64>().expect("N"))
            }
            "--corrupt-every" => opts.corrupt_every = Some(val().parse().expect("K")),
            "--invalidate-every" => opts.invalidate_every = Some(val().parse().expect("K")),
            "--out" => out = PathBuf::from(val()),
            "--live-digests" => {
                let p = val();
                let v: serde_json::Value = match std::fs::read_to_string(&p)
                    .ok()
                    .and_then(|t| serde_json::from_str(&t).ok())
                {
                    Some(v) => v,
                    None => {
                        eprintln!("{p}: unreadable live digest map");
                        return ExitCode::from(2);
                    }
                };
                for (k, d) in v.as_object().into_iter().flatten() {
                    if let Some(d) = d.as_str() {
                        live_map.insert(k.clone(), d.to_string());
                    }
                }
            }
            "--require-live" => require_live = true,
            #[cfg(feature = "validation")]
            "--offset" => {
                let s0: u64 = val().parse().expect("--offset S0");
                OFFSET.set(s0).expect("one offset");
            }
            other => {
                eprintln!("unknown argument {other}\n{usage}");
                return ExitCode::from(2);
            }
        }
    }
    let Some(cands) = cands else {
        eprintln!("{usage}");
        return ExitCode::from(2);
    };
    let cands = match SeekCandidates::parse(&cands) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let ctx = match GpuContext::new() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("no Vulkan GPU: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut runs = Vec::new();
    let mut failed = false;
    for path in &records {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("{}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        };
        let replay = match Replay::decode(&bytes) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("{}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        };
        let live = path
            .file_name()
            .and_then(|f| live_map.get(&*f.to_string_lossy()).cloned())
            .or_else(|| live_digest(path));
        // A re-based run (EXP-049 R3) has no live digest to match.
        #[cfg(feature = "validation")]
        let live = if OFFSET.get().is_some() { None } else { live };
        if require_live && live.is_none() {
            eprintln!("{}: no live end digest (V3 required)", path.display());
            return ExitCode::FAILURE;
        }
        let mut set: Vec<(String, Arc<Replay>, Option<String>)> = Vec::new();
        if twins {
            let pair = Pair::new(replay).expect("twins");
            set.push(("primary".into(), pair.primary, live.clone()));
            set.push(("control".into(), pair.control, None));
            set.push(("unedited".into(), pair.unedited, None));
        } else {
            set.push(("primary".into(), Arc::new(replay), live.clone()));
        }
        for (name, r, live) in set {
            let t = std::time::Instant::now();
            let mut o = opts;
            if let Some(c) = o.kf_cap.filter(|&c| c > u64::MAX - 1000) {
                // --kf-cap-keyframes N: tick 0 plus N keyframes of this ring.
                let n = r.header().tracers;
                let each = n * 84;
                o.kf_cap = Some(each * (1 + (u64::MAX - c)));
            }
            match verify_run(&ctx, path, &name, r, cands, grid, random, seed, live, o) {
                Ok(rep) => {
                    println!(
                        "{} {} n={}: {} captures (V1 {}, V2 {} with {} cancels), {} rewinds, {} rebuilds, \
                         {} keyframe restores, {} resets, {} corruptions, kf {:?}; \
                         mismatches {:?}; final {} live {:?} → {} ({:.0} s)",
                        path.display(),
                        name,
                        rep.tracers,
                        rep.candidate_captures,
                        rep.v1_landings,
                        rep.v2_seeks,
                        rep.v2_cancels,
                        rep.rewinds,
                        rep.rebuilds,
                        rep.keyframe_restores,
                        rep.keyframe_resets,
                        rep.injected_corruptions,
                        rep.keyframes,
                        rep.mismatches,
                        rep.final_digest,
                        rep.live_digest,
                        if rep.pass { "PASS" } else { "FAIL" },
                        t.elapsed().as_secs_f64()
                    );
                    failed |= !rep.pass;
                    runs.push(rep);
                }
                Err(e) => {
                    eprintln!("{} {name}: {e}", path.display());
                    failed = true;
                }
            }
        }
    }
    let report = Report {
        note: "EXP-047 verification battery (V1–V3 and twins). Captures compared through two \
               independent 64-bit digests per component of the raw read-back words.",
        metadata: metadata::collect(),
        adapter: ctx.adapter_summary(),
        candidates: cands.label(),
        #[cfg(feature = "validation")]
        offset: OFFSET.get().copied(),
        #[cfg(not(feature = "validation"))]
        offset: None,
        grid,
        random,
        seed,
        runs,
        pass: !failed,
    };
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d).expect("output directory");
    }
    std::fs::write(&out, serde_json::to_string_pretty(&report).unwrap()).expect("write");
    println!(
        "wrote {} → {}",
        out.display(),
        if failed { "FAIL" } else { "PASS" }
    );
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
