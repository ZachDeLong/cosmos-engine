//! The persistent GPU ring as a replay session backend (OPUS-REPLAY Run 2).
//!
//! [`GpuRing`] wraps an unchanged [`RingSim`]: the same buffers, kernel,
//! timestep and dispatch splitting. It adds only what the viewer already did
//! around a moon-mass edit (resize the diagnostic encounter radius to the
//! new Hill radius), so the viewer and the headless replay check share one
//! code path. The encounter radius feeds diagnostics only, never the
//! trajectories, until the moon is moved: from then on it is also the radius
//! within which tracers are marked (ADR-038), or removed when a format 2
//! record is replayed (ADR-037). Whether tracers then take steps about the moon
//! is for the session to say ([`TracerMethod`], ADR-046).

use crate::compact;
use crate::context::{Client, GpuContext};
use crate::ring::{FUSE_MAX_STEPS, ReplayMode, RingSim, Snapshot};
use crate::wh::CUBE;
use crate::wh_x::XCfg;
use cosmos_core::Vec3;
use cosmos_core::replay::{Header, Kernel, MoonMove};
use cosmos_core::run4::{MoonEvent, MoonState, TracerMethod};
use cosmos_core::scenario::{RING_MOON_A, RING_PLANET_MASS, RingKind, Scenario};
use cosmos_core::session::{RingBackend, Session};
use cosmos_reference::moons::Moon;
use std::fmt;

/// Hill radius of a moon of G·m `gm_moon` at `distance` from the planet;
/// zero for a massless moon.
pub fn hill_radius(gm_moon: f64, distance: f64) -> f64 {
    if gm_moon <= 0.0 {
        return 0.0;
    }
    distance * (gm_moon / (3.0 * RING_PLANET_MASS)).cbrt()
}

/// Why the GPU ring could not be built or edited.
#[derive(Clone, Debug, PartialEq)]
pub struct GpuRingError(pub String);

impl fmt::Display for GpuRingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for GpuRingError {}

impl From<&'static str> for GpuRingError {
    fn from(why: &'static str) -> Self {
        Self(why.into())
    }
}

/// EXP-047 seek candidates (docs/validation/seek-performance-protocol.md).
/// All off is the incumbent. Only seeks change: live runs and normal-speed
/// playback never use them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeekCandidates {
    /// A′: one ephemeris upload per group of batches.
    pub lean: bool,
    /// A: explicit per-frame dispatch budget instead of a per-batch charge.
    pub cap: bool,
    /// B: tick-0 device snapshot restored on backward seeks.
    pub restore: bool,
    /// C: verified device-local keyframes.
    pub keyframes: bool,
    /// D: no drawable writes in a frame's intermediate seek dispatches.
    pub skip_draw: bool,
    /// F: consecutive recorded batches fused into one dispatch.
    pub fused: bool,
}

/// Seek work per frame in tracer-steps (incumbent): about 14 ms at the
/// measured 0.035 ns per tracer-step, 400 steps a frame at 1M tracers.
pub const SEEK_TRACER_STEPS_PER_FRAME: u64 = 400_000_000;
/// Incumbent per-batch charge in step-equivalents (milestone 3).
pub const SEEK_BATCH_COST_STEPS: u64 = 31;

/// Candidate A: target wall time of one frame's seek dispatches, and the
/// EXP-047 Stage 0 cost model of one one-step dispatch (cost.json): the
/// larger of a host floor and the full-state memory pass.
pub const CAP_FRAME_US: f64 = 16_000.0;
pub const CAP_HOST_US: f64 = 35.0;
pub const CAP_DEVICE_US_PER_MTRACER: f64 = 467.0;

/// Candidate F: steps one frame's fused seek dispatches may take. Target
/// wall time per frame, divided by the cost of one fused step: the larger
/// of a latency floor and a per-tracer cost, calibrated in EXP-047 Stage 1
/// (`seek-stage0 calibrate`, one-step batches, headless: 1.3 µs per step at
/// 10k, 6.2 at 100k, 55 at 1M), at most [`FUSED_MAX_STEPS_PER_FRAME`].
pub const FUSED_FRAME_US: f64 = 14_000.0;
pub const FUSED_STEP_US_FLOOR: f64 = 1.4;
pub const FUSED_STEP_US_PER_MTRACER: f64 = 58.0;
pub const FUSED_MAX_STEPS_PER_FRAME: u64 = 4096;

/// How one frame's seek is budgeted for `Session::seek_toward_capped`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeekBudget {
    pub max_work: u64,
    pub batch_cost: u64,
    pub max_batches: u64,
}

impl SeekCandidates {
    /// The incumbent seek path (Milestone 3, e10a02c): every candidate off.
    /// Kept for regression testing (`--seek-candidates incumbent`).
    pub const INCUMBENT: Self = Self {
        lean: false,
        cap: false,
        restore: false,
        keyframes: false,
        skip_draw: false,
        fused: false,
    };

    /// A′+A+B+D+F: the configuration frozen at EXP-047 F1, fully qualified
    /// for Milestone 4A at 10k, 100k and 1M tracers in Stage 2
    /// (docs/validation/seek-performance-stage2.md) and adopted by ADR-033
    /// as the viewer's default. A's cap is inactive under F (see
    /// [`SeekCandidates::budget`]); C is not part of it.
    pub const QUALIFIED: Self = Self {
        lean: true,
        cap: true,
        restore: true,
        keyframes: false,
        skip_draw: true,
        fused: true,
    };

    /// Parse a comma-separated list of candidate IDs (`A'` or `A2` for A′;
    /// `none`, `incumbent` or empty for the incumbent; `qualified` for
    /// [`SeekCandidates::QUALIFIED`]).
    pub fn parse(s: &str) -> Result<Self, String> {
        let mut c = Self::default();
        for t in s.split(',').map(str::trim).filter(|t| !t.is_empty()) {
            match t {
                "none" | "incumbent" => {}
                "qualified" => {
                    let q = Self::QUALIFIED;
                    c.lean |= q.lean;
                    c.cap |= q.cap;
                    c.restore |= q.restore;
                    c.keyframes |= q.keyframes;
                    c.skip_draw |= q.skip_draw;
                    c.fused |= q.fused;
                }
                "A'" | "A′" | "A2" => c.lean = true,
                "A" => c.cap = true,
                "B" => c.restore = true,
                "C" => c.keyframes = true,
                "D" => c.skip_draw = true,
                "F" => c.fused = true,
                other => return Err(format!("unknown seek candidate {other:?}")),
            }
        }
        Ok(c)
    }

    /// Short label, e.g. `A′+B+F` or `incumbent`.
    pub fn label(&self) -> String {
        let mut v = Vec::new();
        for (on, id) in [
            (self.lean, "A′"),
            (self.cap, "A"),
            (self.restore, "B"),
            (self.keyframes, "C"),
            (self.skip_draw, "D"),
            (self.fused, "F"),
        ] {
            if on {
                v.push(id);
            }
        }
        if v.is_empty() {
            "incumbent".into()
        } else {
            v.join("+")
        }
    }

    pub fn replay_mode(&self) -> ReplayMode {
        ReplayMode {
            shared_window: self.lean,
            fused: self.fused,
            skip_draw: self.skip_draw,
        }
    }

    /// One frame's seek budget for `n` tracers replayed on `rings` rings
    /// (primary plus open twins). Landings never depend on it.
    pub fn budget(&self, n: usize, rings: u64) -> SeekBudget {
        let tracer_steps = n.max(1) as u64 * rings.max(1);
        let work = (SEEK_TRACER_STEPS_PER_FRAME / tracer_steps).max(1);
        if self.fused {
            let per = FUSED_STEP_US_FLOOR.max(FUSED_STEP_US_PER_MTRACER * n as f64 / 1e6);
            let steps = (FUSED_FRAME_US / (per * rings.max(1) as f64))
                .floor()
                .max(1.0) as u64;
            return SeekBudget {
                max_work: steps.min(FUSED_MAX_STEPS_PER_FRAME),
                batch_cost: 0,
                max_batches: u64::MAX,
            };
        }
        if self.cap {
            let per = CAP_HOST_US.max(CAP_DEVICE_US_PER_MTRACER * n as f64 / 1e6);
            let cap = (CAP_FRAME_US / (per * rings.max(1) as f64))
                .floor()
                .max(1.0) as u64;
            return SeekBudget {
                max_work: work,
                batch_cost: 0,
                max_batches: cap,
            };
        }
        SeekBudget {
            max_work: work,
            batch_cost: SEEK_BATCH_COST_STEPS,
            max_batches: u64::MAX,
        }
    }
}

/// Process-wide candidates for rings built by [`GpuRing::for_record`] (set
/// once by the viewer: `--seek-candidates`, or [`SeekCandidates::QUALIFIED`]
/// when the flag is absent, per ADR-033; unset, as in headless tools and
/// tests, = incumbent).
static DEFAULT_CANDIDATES: std::sync::OnceLock<SeekCandidates> = std::sync::OnceLock::new();

/// Set the process-wide seek candidates (first call wins).
pub fn set_default_candidates(c: SeekCandidates) {
    let _ = DEFAULT_CANDIDATES.set(c);
}

pub fn default_candidates() -> SeekCandidates {
    DEFAULT_CANDIDATES.get().copied().unwrap_or_default()
}

/// Most tracers a ring keeps in the plain form: the accuracy qualification
/// (EXP-044) ends here, and up to here nothing about a run changes.
pub const LARGE_RING: usize = 1_000_000;

/// Device bytes a large ring needs beyond its tracers: the upload of one
/// chunk, the image and the scene.
const LARGE_RING_SPARE: u64 = 640 << 20;

/// Device bytes a large ring keeps per tracer, its starting point included.
const LARGE_RING_EACH: u64 =
    (compact::BYTES_PER_TRACER + compact::SNAPSHOT_BYTES_PER_TRACER) as u64;

/// Device bytes that dropping a ring of `n` tracers gives back. Only a large
/// ring counts.
pub fn memory_held(n: u64) -> u64 {
    if n <= LARGE_RING as u64 {
        return 0;
    }
    n * LARGE_RING_EACH
}

/// Device bytes that solid moons add to a large ring of `n` tracers: a word for
/// each, twice with a saved starting point.
pub fn solid_memory(n: u64) -> u64 {
    if n <= LARGE_RING as u64 {
        return 0;
    }
    8 * n
}

/// Device bytes that a ring in the compact form needs with solid moons, whatever its
/// size, its picture and the room to make it included.
pub fn compact_need(n: u64) -> u64 {
    n * (LARGE_RING_EACH + 8) + LARGE_RING_SPARE
}

/// Refuse solid moons for a ring of `n` tracers that is there already, if the
/// device has no room for what they add.
pub fn check_solid_memory(ctx: &GpuContext, n: u64) -> Result<(), GpuRingError> {
    has_room(ctx, solid_memory(n), "for solid moons")
}

/// Refuse to let a large ring of `n` tracers with a time step `dt` stop what
/// splashes off solid moons, if the device has no room for that.
pub fn check_spray_memory(ctx: &GpuContext, n: u64, dt: f64) -> Result<(), GpuRingError> {
    let need = match n > LARGE_RING as u64 {
        true => crate::contacts::memory(n as usize, dt),
        false => 0,
    };
    has_room(ctx, need, "for a ring that stops the spray")
}

fn has_room(ctx: &GpuContext, need: u64, what: &str) -> Result<(), GpuRingError> {
    if need == 0 {
        return Ok(());
    }
    // Buffers of rings already dropped may still be held for reuse.
    let _ = ctx.client.memory_cleanup();
    if ctx.free_memory(need).is_none_or(|free| free >= need) {
        return Ok(());
    }
    Err(GpuRingError(format!(
        "not enough graphics memory {what}: {:.1} GB more is needed",
        need as f64 / 1e9
    )))
}

/// Free device bytes for a ring of `n` tracers beside what is in use, counted
/// up to what it needs with solid moons. `None` if it needs no check or none is
/// possible.
pub fn memory_for(ctx: &GpuContext, n: u64) -> Option<u64> {
    if n <= LARGE_RING as u64 {
        return None;
    }
    // Buffers of rings already dropped may still be held for reuse.
    let _ = ctx.client.memory_cleanup();
    ctx.free_memory(memory_held(n) + solid_memory(n) + LARGE_RING_SPARE)
}

/// Refuse a large ring of `n` tracers, with its saved starting point, if the
/// device has no room for it, and say how many would fit.
pub fn check_memory(ctx: &GpuContext, n: u64) -> Result<(), GpuRingError> {
    memory_for(ctx, n).map_or(Ok(()), |free| fits_memory(n, free))
}

/// [`check_memory`] with `free` device bytes.
pub fn fits_memory(n: u64, free: u64) -> Result<(), GpuRingError> {
    let need = memory_held(n) + LARGE_RING_SPARE;
    if n <= LARGE_RING as u64 || free >= need {
        return Ok(());
    }
    let gb = |b: u64| b as f64 / 1e9;
    // Never more than a run may have.
    let fits = (free.saturating_sub(LARGE_RING_SPARE) / LARGE_RING_EACH)
        .min(cosmos_core::replay::MAX_TRACERS)
        / 1_000_000;
    let advice = if fits > 1 {
        format!("Try {fits} million or fewer.")
    } else {
        "Try 1 million.".into()
    };
    Err(GpuRingError(format!(
        "not enough graphics memory for {:.1} million tracers: they need {:.1} GB and about {:.1} GB is free. {advice}",
        n as f64 / 1e6,
        gb(need),
        gb(free),
    )))
}

/// A [`RingSim`] driven through a [`cosmos_core::session::Session`].
pub struct GpuRing {
    pub sim: RingSim,
    /// The last moon that merged, escaped or reached the planet, for display.
    /// After going back to a keyframe it may lie ahead of the present step.
    pub last_ended: Option<MoonEvent>,
    client: Client,
    hill_factor: f64,
    g: f64,
    /// Replay mode for grouped seek batches (A′, D, F).
    pub mode: ReplayMode,
    /// Tick-0 snapshot (B, or C's pinned entry).
    tick0: Option<Snapshot>,
    /// Verified keyframes (C).
    pub keyframes: Option<KeyframeCache>,
    /// EXP-047 O6: the bytes this ring should have uploaded, from
    /// [`expected_upload_bytes`] and [`expected_setup_bytes`]. Compared with
    /// `sim.upload_bytes`, which counts at the write sites.
    pub analytic_upload_bytes: u64,
}

/// EXP-047 O6, analytic upload model: bytes a new ring of `n` tracers
/// uploads (state, parameters and encounter minimum as f32; clock and
/// diagnostics as u32): 16 + 16 + 4 + 8 + 32 bytes per tracer, plus the
/// one-entry ephemeris window (16 bytes) of the zero-step dispatch that
/// writes the tick-0 drawables.
pub fn expected_setup_bytes(n: u64) -> u64 {
    76 * n + 16
}

/// EXP-047 O6, analytic upload model: bytes uploaded to replay `batches`
/// from tick `start` in `mode`, derived from the replay rules rather than
/// counted at the write sites. An ephemeris window covering `s` steps holds
/// `s + 1` four-float entries (16 bytes each).
///
/// - Without a replay mode, every batch goes through `RingSim::advance`,
///   whose dispatches are [`cosmos_core::replay::dispatches`].
/// - Otherwise a batch of 0 steps, of more than [`FUSE_MAX_STEPS`], or one
///   that reaches a multiple of 2³² does the same; every maximal run of other
///   batches uploads either one shared window over the whole run (A′) or one
///   window per dispatch (a dispatch is one batch, or with F consecutive
///   batches up to [`FUSE_MAX_STEPS`] steps), plus 4 bytes per batch end
///   when the replay kernel runs (F or D).
pub fn expected_upload_bytes(start: u64, batches: &[u64], mode: ReplayMode) -> u64 {
    let window = |steps: u64| 16 * (steps + 1);
    let incumbent = |at: u64, steps: u64| -> u64 {
        cosmos_core::replay::dispatches(at, steps)
            .map(|d| d.map(|(_, s)| window(s)).sum())
            .unwrap_or(0)
    };
    if mode == ReplayMode::default() {
        let mut at = start;
        let mut bytes = 0;
        for &b in batches {
            bytes += incumbent(at, b);
            at += b;
        }
        return bytes;
    }
    const WRAP: u64 = 1 << 32;
    let special = |at: u64, b: u64| b == 0 || b > FUSE_MAX_STEPS || at % WRAP + b >= WRAP;
    let mut at = start;
    let mut bytes = 0;
    let mut run: Vec<u64> = Vec::new();
    let flush = |run: &mut Vec<u64>, bytes: &mut u64| {
        if run.is_empty() {
            return;
        }
        let total: u64 = run.iter().sum();
        if mode.shared_window {
            *bytes += window(total);
        } else {
            let mut group = 0u64;
            for &b in run.iter() {
                if mode.fused && group > 0 && group + b <= FUSE_MAX_STEPS {
                    group += b;
                } else {
                    if group > 0 {
                        *bytes += window(group);
                    }
                    group = b;
                }
            }
            *bytes += window(group);
        }
        if mode.fused || mode.skip_draw {
            *bytes += 4 * run.len() as u64;
        }
        run.clear();
    };
    for &b in batches {
        if special(at, b) {
            flush(&mut run, &mut bytes);
            bytes += incumbent(at, b);
        } else {
            run.push(b);
        }
        at += b;
    }
    flush(&mut run, &mut bytes);
    bytes
}

/// Candidate C, frozen constants: the cache holds at most this many device
/// bytes across all rings (tick 0 included), keyframes are at least
/// [`KF_MIN_MOON_PERIODS`] of record apart and, at 1M tracers and above,
/// captured at most once per [`KF_MIN_WALL_S_LARGE`] of wall time.
/// Eviction: tick 0 pinned, then least recently restored or captured.
pub const KF_CAP_BYTES: u64 = 512 << 20;
pub const KF_MIN_MOON_PERIODS: f64 = 10.0;
pub const KF_MIN_WALL_S_LARGE: f64 = 2.0;
pub const KF_LARGE_TRACERS: usize = 1_000_000;

/// Keyframe counters for reporting (EXP-047 O5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct KeyframeStats {
    pub captures: u64,
    pub restores: u64,
    pub checks: u64,
    pub check_failures: u64,
    pub evictions: u64,
    pub invalidations: u64,
    pub bytes: u64,
    pub peak_bytes: u64,
}

struct Keyframe {
    snap: Snapshot,
    pos: (usize, u64),
    moon_mass: f64,
    checksum: u64,
    used: u64,
}

/// One ring's verified keyframes (EXP-047 C). Every keyframe is a device
/// copy taken at a recorded boundary of a faithful replay, with a checksum
/// of its words; a restore re-checks the stored copy and the restored
/// buffers before the player resumes there.
pub struct KeyframeCache {
    entries: Vec<Keyframe>,
    pub cap_bytes: u64,
    bytes_each: u64,
    clock: u64,
    last_capture: Option<std::time::Instant>,
    pub stats: KeyframeStats,
}

impl KeyframeCache {
    fn new(bytes_each: u64) -> Self {
        Self {
            entries: Vec::new(),
            cap_bytes: KF_CAP_BYTES,
            bytes_each,
            clock: 0,
            last_capture: None,
            stats: KeyframeStats::default(),
        }
    }

    /// Ticks held (besides the pinned tick 0).
    pub fn ticks(&self) -> Vec<u64> {
        self.entries.iter().map(|e| e.pos.1).collect()
    }

    fn account(&mut self) {
        self.stats.bytes = self.bytes_each * (1 + self.entries.len() as u64);
        self.stats.peak_bytes = self.stats.peak_bytes.max(self.stats.bytes);
    }

    /// Set the byte cap (shared across rings) and evict to fit.
    pub fn set_cap(&mut self, cap: u64) {
        self.cap_bytes = cap;
        self.evict();
    }

    fn evict(&mut self) {
        while !self.entries.is_empty()
            && self.bytes_each * (1 + self.entries.len() as u64) > self.cap_bytes
        {
            let lru = (0..self.entries.len())
                .min_by_key(|&i| self.entries[i].used)
                .unwrap();
            self.entries.swap_remove(lru);
            self.stats.evictions += 1;
        }
        self.account();
    }

    /// Drop every keyframe except tick 0 (the record, twins or ring changed).
    pub fn invalidate(&mut self) {
        if !self.entries.is_empty() {
            self.stats.invalidations += 1;
        }
        self.entries.clear();
        self.account();
    }
}

impl GpuRing {
    /// Upload `sc` with fixed step `dt`. The encounter radius starts at
    /// `hill_factor` Hill radii of the initial moon at its orbital radius.
    /// `kernel` selects a candidate kernel (`None` = frozen `wh_polar`).
    ///
    /// Above [`LARGE_RING`] tracers the frozen kernel's compact twin takes over
    /// (ADR-039), with the same states bit for bit, if the device has room.
    pub fn new(
        ctx: &GpuContext,
        sc: &Scenario,
        dt: f64,
        hill_factor: f64,
        kernel: Option<XCfg>,
    ) -> Result<Self, GpuRingError> {
        if kernel.is_none() && sc.state.tracers.len() > LARGE_RING {
            return Self::compact(ctx, sc, dt, hill_factor, compact::CHUNK);
        }
        Self::plain(ctx, sc, dt, hill_factor, kernel)
    }

    /// A ring in the compact form whatever its size, in chunks of `chunk`
    /// tracers.
    pub fn compact(
        ctx: &GpuContext,
        sc: &Scenario,
        dt: f64,
        hill_factor: f64,
        chunk: usize,
    ) -> Result<Self, GpuRingError> {
        let n = sc.state.tracers.len() as u64;
        if n == 0 {
            return Err(GpuRingError("a ring needs at least one tracer".into()));
        }
        let radius = Self::first_radius(sc, hill_factor)?;
        check_memory(ctx, n)?;
        let sim = RingSim::new_compact(ctx, sc, dt, radius, chunk)
            .map_err(|e| GpuRingError(format!("ring setup: {e:?}")))?;
        Ok(Self::with_sim(ctx, sc, hill_factor, sim))
    }

    /// A large ring from its device state, with the planet and the moon of
    /// `frame`.
    pub(crate) fn of_chunks(
        ctx: &GpuContext,
        frame: &Scenario,
        dt: f64,
        hill_factor: f64,
        chunks: Vec<compact::Chunk>,
    ) -> Result<Self, GpuRingError> {
        let radius = Self::first_radius(frame, hill_factor)?;
        let store = compact::Compact::of(&ctx.client, chunks);
        let sim = RingSim::from_compact(&ctx.client, frame, dt, radius, store)
            .map_err(|e| GpuRingError(format!("ring setup: {e:?}")))?;
        Ok(Self::with_sim(ctx, frame, hill_factor, sim))
    }

    /// The encounter radius of the initial moon.
    fn first_radius(sc: &Scenario, hill_factor: f64) -> Result<f64, GpuRingError> {
        let massive = &sc.state.massive;
        if massive.len() != 2 {
            return Err(GpuRingError(
                "the ring run needs a planet and a moon".into(),
            ));
        }
        let gm = sc.force.g() * massive.mass[1];
        Ok(hill_factor * hill_radius(gm, RING_MOON_A))
    }

    fn with_sim(ctx: &GpuContext, sc: &Scenario, hill_factor: f64, sim: RingSim) -> Self {
        let n = sim.n as u64;
        Self {
            analytic_upload_bytes: match &sim.compact {
                Some(c) => c.expected_setup_bytes(),
                None => expected_setup_bytes(n),
            },
            sim,
            last_ended: None,
            client: ctx.client.clone(),
            hill_factor,
            g: sc.force.g(),
            mode: ReplayMode::default(),
            tick0: None,
            keyframes: None,
        }
    }

    /// [`GpuRing::new`] with the plain buffers at any size one dispatch can
    /// step.
    pub fn plain(
        ctx: &GpuContext,
        sc: &Scenario,
        dt: f64,
        hill_factor: f64,
        kernel: Option<XCfg>,
    ) -> Result<Self, GpuRingError> {
        let n = sc.state.tracers.len() as u64;
        let groups = n.div_ceil(CUBE as u64);
        let limit = ctx.device.limits().max_compute_workgroups_per_dimension as u64;
        if n == 0 || groups > limit {
            return Err(GpuRingError(format!(
                "{n} tracers need {groups} workgroups; this device allows 1 to {limit}"
            )));
        }
        let radius = Self::first_radius(sc, hill_factor)?;
        let sim = match kernel {
            Some(k) if !k.valid() => {
                return Err(GpuRingError(format!("invalid candidate kernel {k:?}")));
            }
            Some(k) => RingSim::new_x(ctx, sc, dt, radius, k),
            None => RingSim::new(ctx, sc, dt, radius),
        }
        .map_err(|e| GpuRingError(format!("ring setup: {e:?}")))?;
        Ok(Self::with_sim(ctx, sc, hill_factor, sim))
    }

    /// Apply seek candidates to a ring at tick 0: its replay mode, and for B
    /// a device snapshot of the tick-0 state.
    pub fn with_candidates(mut self, c: SeekCandidates) -> Self {
        self.mode = c.replay_mode();
        if (c.restore || c.keyframes) && self.sim.step == 0 {
            self.tick0 = self.sim.snapshot(&self.client);
        }
        if c.keyframes && self.tick0.is_some() {
            let mut k = KeyframeCache::new(self.sim.snapshot_bytes());
            k.account();
            self.keyframes = Some(k);
        }
        self
    }

    /// C: whether a keyframe is due at the current tick: none held within
    /// [`KF_MIN_MOON_PERIODS`] of it (tick 0 counts), and for large rings
    /// none captured in the last [`KF_MIN_WALL_S_LARGE`].
    pub fn keyframe_due(&self) -> bool {
        let Some(k) = &self.keyframes else {
            return false;
        };
        let min = (KF_MIN_MOON_PERIODS * cosmos_reference::comparison::moon_period() / self.sim.dt)
            .ceil() as u64;
        let t = self.sim.step;
        if t < min || k.entries.iter().any(|e| e.pos.1.abs_diff(t) < min) {
            return false;
        }
        !(self.sim.n >= KF_LARGE_TRACERS
            && k.last_capture
                .is_some_and(|l| l.elapsed().as_secs_f64() < KF_MIN_WALL_S_LARGE))
    }

    /// C: capture a keyframe of the current state at player position `pos`
    /// with `moon_mass` in effect, then evict to the cap.
    pub fn capture_keyframe(&mut self, pos: (usize, u64), moon_mass: f64) {
        debug_assert_eq!(pos.1, self.sim.step);
        let Some(snap) = self.sim.snapshot(&self.client) else {
            return;
        };
        let checksum = self.sim.checksum(&self.client, &snap);
        let Some(k) = self.keyframes.as_mut() else {
            return;
        };
        k.clock += 1;
        k.entries.push(Keyframe {
            snap,
            pos,
            moon_mass,
            checksum,
            used: k.clock,
        });
        k.stats.captures += 1;
        k.last_capture = Some(std::time::Instant::now());
        k.evict();
    }

    /// C: put the ring back at keyframe `tick` after verifying the stored
    /// copy and the restored buffers against the capture checksum. Returns
    /// the position and moon mass to resume at, or `None` (keyframe absent
    /// or failed; a failed one is discarded and the ring is then not at
    /// any recorded state, so the caller must restore or rebuild it).
    pub fn restore_keyframe(&mut self, tick: u64) -> Option<((usize, u64), f64)> {
        let k = self.keyframes.as_mut()?;
        let i = k.entries.iter().position(|e| e.pos.1 == tick)?;
        let e = k.entries.swap_remove(i);
        k.stats.checks += 1;
        if self.sim.checksum(&self.client, &e.snap) != e.checksum {
            let k = self.keyframes.as_mut().unwrap();
            k.stats.check_failures += 1;
            k.account();
            return None;
        }
        self.sim.restore(&self.client, &e.snap);
        let ok = self.sim.checksum_live(&self.client) == e.checksum;
        let k = self.keyframes.as_mut().unwrap();
        k.stats.checks += 1;
        if !ok {
            k.stats.check_failures += 1;
            k.account();
            return None;
        }
        k.clock += 1;
        k.stats.restores += 1;
        let out = (e.pos, e.moon_mass);
        k.entries.push(Keyframe { used: k.clock, ..e });
        k.account();
        Some(out)
    }

    /// Verification test only (V5): corrupt one bit of keyframe `tick`.
    pub fn corrupt_keyframe(&mut self, tick: u64, buf: usize, bit: u32) -> bool {
        let Some(k) = self.keyframes.as_ref() else {
            return false;
        };
        let Some(e) = k.entries.iter().find(|e| e.pos.1 == tick) else {
            return false;
        };
        self.sim
            .corrupt_snapshot_word(&self.client, &e.snap, buf, bit);
        true
    }

    /// See [`RingSim::with_buffers`], with the saved start.
    pub(crate) fn with_buffers<R>(
        &mut self,
        does: impl FnOnce(Vec<&mut cubecl::server::Handle>) -> R,
    ) -> R {
        self.sim.with_buffers(self.tick0.as_mut(), does)
    }

    /// Device bytes held by the tick-0 snapshot (B).
    pub fn snapshot_bytes(&self) -> u64 {
        self.tick0.as_ref().map_or(0, |_| self.sim.snapshot_bytes())
    }

    /// The ring a verified record describes (its fixture, timestep,
    /// encounter factor and kernel).
    pub fn for_record(
        ctx: &GpuContext,
        header: &Header,
        sc: &Scenario,
    ) -> Result<Self, GpuRingError> {
        Self::for_record_with(ctx, header, sc, default_candidates())
    }

    /// [`GpuRing::for_record`] with explicit seek candidates.
    pub fn for_record_with(
        ctx: &GpuContext,
        header: &Header,
        sc: &Scenario,
        c: SeekCandidates,
    ) -> Result<Self, GpuRingError> {
        let kind = header.kind().map_err(|e| GpuRingError(e.to_string()))?;
        let (dt, factor) = (header.dt, header.encounter_hill_factor);
        let mut ring = match (header.kernel, kind) {
            (Kernel::WhPolar, RingKind::Standard) => Self::new(ctx, sc, dt, factor, None)?,
            // Always in the form that is drawn from counters.
            (Kernel::WhPolar, RingKind::Saturn) => {
                Self::compact(ctx, sc, dt, factor, compact::CHUNK)?
            }
        };
        ring.sim.be_of(kind);
        Ok(ring.with_candidates(c))
    }

    /// The bytes stepping `batches` should upload, by the analytic model.
    fn uploads(&self, start: u64, batches: &[u64], mode: ReplayMode) -> u64 {
        if self.sim.is_compact() {
            return compact::expected_upload_bytes(batches);
        }
        expected_upload_bytes(start, batches, mode)
    }

    pub fn client(&self) -> &Client {
        &self.client
    }

    /// EXP-050 G1: re-base a fresh replay ring at absolute step `s0`, so
    /// that record tick t runs at ring step `s0 + t` (validation builds
    /// only). The tick-0 snapshot (B) is retaken at `s0`; C is refused.
    #[cfg(feature = "validation")]
    #[doc(hidden)]
    pub fn rebase_for_validation(&mut self, s0: u64) -> Result<(), GpuRingError> {
        if self.keyframes.is_some() {
            return Err(GpuRingError("rebase: keyframes (C) not supported".into()));
        }
        self.sim.place_for_validation(&self.client, s0);
        // The zero-step refresh uploads one ephemeris entry.
        if !self.sim.is_compact() {
            self.analytic_upload_bytes += 16;
        }
        if self.tick0.is_some() {
            self.tick0 = self.sim.snapshot(&self.client);
        }
        Ok(())
    }
}

impl RingBackend for GpuRing {
    type Error = GpuRingError;

    fn advance(&mut self, steps: u64) -> Result<(), GpuRingError> {
        // EXP-050: the ring refuses before any dispatch; counters move only
        // after success.
        let (start, moons) = (self.sim.step, self.sim.moon_upload_bytes(&[steps]));
        let before = self.sim.upload_bytes;
        self.sim
            .try_advance(&self.client, steps)
            .map_err(|e| GpuRingError(format!("advance: {e:?}")))?;
        self.analytic_upload_bytes += match moons {
            // A ring that stops the spray takes its steps in other groups.
            Some(_) if self.sim.density() > 0.0 => self.sim.upload_bytes - before,
            Some(bytes) => bytes,
            None => self.uploads(start, &[steps], ReplayMode::default()),
        };
        Ok(())
    }

    fn advance_batches(&mut self, batches: &[u64], ends_frame: bool) -> Result<(), GpuRingError> {
        // EXP-050: the whole request is validated before any batch runs or
        // any counter moves.
        let (start, moons) = (self.sim.step, self.sim.moon_upload_bytes(batches));
        let before = self.sim.upload_bytes;
        self.sim
            .try_advance_batches(&self.client, batches, self.mode, ends_frame)
            .map_err(|e| GpuRingError(format!("advance_batches: {e:?}")))?;
        self.analytic_upload_bytes += match moons {
            // A ring that stops the spray takes its steps in other groups.
            Some(_) if self.sim.density() > 0.0 => self.sim.upload_bytes - before,
            Some(bytes) => bytes,
            None => self.uploads(start, batches, self.mode),
        };
        Ok(())
    }

    fn restore_start(&mut self) -> Result<bool, GpuRingError> {
        match &self.tick0 {
            Some(s) => {
                self.sim.restore(&self.client, s);
                self.last_ended = None;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    fn set_moon_mass(&mut self, mass: f64) -> Result<(), GpuRingError> {
        let gm = self.g * mass;
        // Before a move this is where the moon is, as it always was.
        let r = self.sim.moon_relative(self.sim.time()).norm();
        self.sim
            .set_moon_gm(gm)
            .map_err(|e| GpuRingError(format!("moon edit: {e:?}")))?;
        let o = &self.sim.two_body.orbit;
        let rule = self.sim.close_rule();
        let d = rule.map_or(r, |rule| rule.hill_distance(r, o.a, o.e));
        self.sim.encounter_radius = self.hill_factor * hill_radius(gm, d);
        self.sim.reset_closest(&self.client);
        Ok(())
    }

    fn move_moon(&mut self, m: &MoonMove) -> Result<(), GpuRingError> {
        self.sim
            .move_moon(
                Vec3::new(m.pos[0], m.pos[1], 0.0),
                Vec3::new(m.vel[0], m.vel[1], 0.0),
                m.close,
            )
            .map_err(|e| GpuRingError(format!("moon move: {e:?}")))?;
        self.sim
            .begin_steps_about(&self.client)
            .map_err(|e| GpuRingError(format!("moon move: {e:?}")))?;
        let o = &self.sim.two_body.orbit;
        let d = m.close.hill_distance(m.radius(), o.a, o.e);
        self.sim.encounter_radius = self.hill_factor * hill_radius(self.sim.moon_gm(), d);
        self.sim.reset_closest(&self.client);
        Ok(())
    }

    fn moons(&self) -> Option<Vec<MoonState>> {
        self.sim.moons().map(|m| m.states())
    }

    fn first_moon(&self) -> Result<MoonState, GpuRingError> {
        let m = Moon::first(&self.sim.two_body, self.sim.time());
        m.map(|m| m.state())
            .map_err(|e| GpuRingError(format!("hand-over: {e:?}")))
    }

    fn start_moons(&mut self, moons: &[MoonState]) -> Result<(), GpuRingError> {
        self.hand_over(moons.iter().map(Moon::from).collect())?;
        // The copy taken when the ring was built has the ring's own moon. It
        // goes first: there may be no room for both.
        if self.tick0.take().is_some() {
            self.tick0 = self.sim.snapshot(&self.client);
        }
        Ok(())
    }

    fn set_method(&mut self, method: TracerMethod) -> Result<(), GpuRingError> {
        self.sim
            .set_method(&self.client, method)
            .map_err(|e| GpuRingError(format!("method: {e:?}")))?;
        // The copy of a run that starts with several moons has their buffers. The
        // old one goes first, as in `start_moons`.
        if self.sim.moons().is_some() && self.tick0.take().is_some() {
            self.tick0 = self.sim.snapshot(&self.client);
        }
        Ok(())
    }

    fn moon_event(&mut self, e: &MoonEvent) -> Result<(), GpuRingError> {
        if let MoonEvent::HandOver { first, .. } = e {
            return self.hand_over(vec![first.into()]);
        }
        if let MoonEvent::Density { depth, .. } = e {
            let set = self.sim.set_density(*depth);
            return set.map_err(|e| GpuRingError(format!("density: {e:?}")));
        }
        Ok(self.sim.change_moons(e)?)
    }

    fn take_ended(&mut self) -> Vec<MoonEvent> {
        let ended = self.sim.take_ended();
        self.last_ended = ended.last().copied().or(self.last_ended);
        ended
    }
}

impl GpuRing {
    fn hand_over(&mut self, moons: Vec<Moon>) -> Result<(), GpuRingError> {
        self.sim
            .hand_over(&self.client, moons)
            .map_err(|e| GpuRingError(format!("hand-over: {e:?}")))
    }
}

/// What [`restore_common_keyframe`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyframeOutcome {
    /// Every ring now replays from this keyframe tick.
    Restored(u64),
    /// No keyframe helps; nothing changed.
    Unused,
    /// A keyframe failed verification part way: some rings are at no
    /// recorded state, so every ring must go back to tick 0 (rewind or
    /// rebuild) before the seek replays.
    NeedsReset,
}

/// C: before a seek to `landing`, move every ring (primary first, then
/// twins, all in lockstep) to the newest keyframe all of them hold that
/// lies after the source the seek would otherwise replay from (the current
/// tick if not past `landing`, else tick 0) and at or before `landing`.
/// Each restore is verified ([`GpuRing::restore_keyframe`]); a failed one
/// is discarded and the next older common keyframe is tried.
pub fn restore_common_keyframe(
    rings: &mut [&mut Session<GpuRing>],
    landing: u64,
) -> Result<KeyframeOutcome, String> {
    let Some(first) = rings.first() else {
        return Ok(KeyframeOutcome::Unused);
    };
    let current = first.tick();
    let source = if current <= landing { current } else { 0 };
    let mut common: Option<Vec<u64>> = None;
    for r in rings.iter() {
        let t = r
            .backend()
            .keyframes
            .as_ref()
            .map(KeyframeCache::ticks)
            .unwrap_or_default();
        common = Some(match common {
            None => t,
            Some(c) => c.into_iter().filter(|x| t.contains(x)).collect(),
        });
    }
    let mut ticks: Vec<u64> = common
        .unwrap_or_default()
        .into_iter()
        .filter(|&t| t > source && t <= landing)
        .collect();
    ticks.sort_unstable_by(|a, b| b.cmp(a));
    let mut touched = false;
    for t in ticks {
        let mut all = true;
        for r in rings.iter_mut() {
            let Some(ring) = r.playback_backend_mut() else {
                return Err("keyframes need a playback".into());
            };
            touched = true;
            match ring.restore_keyframe(t) {
                Some((pos, mass)) => {
                    r.restore_position(pos, mass, |_| Ok(true))
                        .map_err(|e| e.to_string())?;
                }
                None => {
                    all = false;
                    break;
                }
            }
        }
        if all {
            return Ok(KeyframeOutcome::Restored(t));
        }
    }
    Ok(if touched {
        KeyframeOutcome::NeedsReset
    } else {
        KeyframeOutcome::Unused
    })
}

/// C: after a seek frame, capture a keyframe in every ring if the primary
/// says one is due (all rings are at the same tick).
pub fn capture_keyframes(rings: &mut [&mut Session<GpuRing>]) {
    let due = rings.first().is_some_and(|r| r.backend().keyframe_due());
    if !due {
        return;
    }
    for r in rings.iter_mut() {
        let Some((pos, mass)) = r.playback_position() else {
            continue;
        };
        if let Some(ring) = r.playback_backend_mut() {
            ring.capture_keyframe(pos, mass);
        }
    }
}

#[cfg(test)]
mod seek_candidates_tests {
    use super::SeekCandidates;

    #[test]
    fn qualified_is_the_frozen_release_candidate() {
        // research/archive/EXP-047/freeze.json: --seek-candidates A2,A,B,D,F.
        let frozen = SeekCandidates::parse("A2,A,B,D,F").unwrap();
        assert_eq!(SeekCandidates::QUALIFIED, frozen);
        assert_eq!(SeekCandidates::QUALIFIED.label(), "A′+A+B+D+F");
        assert_eq!(SeekCandidates::parse("qualified").unwrap(), frozen);
    }

    #[test]
    fn incumbent_spellings_turn_everything_off() {
        for s in ["", "none", "incumbent"] {
            assert_eq!(SeekCandidates::parse(s).unwrap(), SeekCandidates::INCUMBENT);
        }
        assert_eq!(SeekCandidates::INCUMBENT, SeekCandidates::default());
        assert_eq!(SeekCandidates::INCUMBENT.label(), "incumbent");
    }
}
