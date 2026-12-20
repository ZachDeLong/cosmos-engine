//! The persistent GPU ring as a replay session backend (OPUS-REPLAY Run 2).
//!
//! [`GpuRing`] wraps an unchanged [`RingSim`]: the same buffers, kernel,
//! timestep and dispatch splitting. It adds only what the viewer already did
//! around a moon-mass edit (resize the diagnostic encounter radius to the
//! new Hill radius), so the viewer and the headless replay check share one
//! code path. The encounter radius feeds diagnostics only, never the
//! trajectories.

use crate::context::{Client, GpuContext};
use crate::ring::{ReplayMode, RingSim, Snapshot};
use crate::wh::CUBE;
use crate::wh_x::XCfg;
use cosmos_core::replay::{Header, Kernel};
use cosmos_core::scenario::{RING_MOON_A, RING_PLANET_MASS, Scenario};
use cosmos_core::session::RingBackend;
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

/// Candidate F: steps one frame's fused seek dispatches may take, per
/// ring: the incumbent tracer-step budget, and at most this many steps
/// (calibrated in Stage 1, see `FUSED_*` notes in the Stage 1 report).
pub const FUSED_MAX_STEPS_PER_FRAME: u64 = 4096;

/// How one frame's seek is budgeted for `Session::seek_toward_capped`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeekBudget {
    pub max_work: u64,
    pub batch_cost: u64,
    pub max_batches: u64,
}

impl SeekCandidates {
    /// Parse a comma-separated list of candidate IDs (`A'` or `A2` for A′;
    /// `none` or empty for the incumbent).
    pub fn parse(s: &str) -> Result<Self, String> {
        let mut c = Self::default();
        for t in s.split(',').map(str::trim).filter(|t| !t.is_empty()) {
            match t {
                "none" => {}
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
            return SeekBudget {
                max_work: work.min(FUSED_MAX_STEPS_PER_FRAME),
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
/// once by the viewer from `--seek-candidates`; unset = incumbent).
static DEFAULT_CANDIDATES: std::sync::OnceLock<SeekCandidates> = std::sync::OnceLock::new();

/// Set the process-wide seek candidates (first call wins).
pub fn set_default_candidates(c: SeekCandidates) {
    let _ = DEFAULT_CANDIDATES.set(c);
}

pub fn default_candidates() -> SeekCandidates {
    DEFAULT_CANDIDATES.get().copied().unwrap_or_default()
}

/// A [`RingSim`] driven through a [`cosmos_core::session::Session`].
pub struct GpuRing {
    pub sim: RingSim,
    client: Client,
    hill_factor: f64,
    g: f64,
    /// Replay mode for grouped seek batches (A′, D, F).
    pub mode: ReplayMode,
    /// Tick-0 snapshot (B).
    tick0: Option<Snapshot>,
}

impl GpuRing {
    /// Upload `sc` with fixed step `dt`. The encounter radius starts at
    /// `hill_factor` Hill radii of the initial moon at its orbital radius.
    /// `kernel` selects a candidate kernel (`None` = frozen `wh_polar`).
    pub fn new(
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
        let massive = &sc.state.massive;
        if massive.len() != 2 {
            return Err(GpuRingError(
                "the ring run needs a planet and a moon".into(),
            ));
        }
        let g = sc.force.g();
        let radius = hill_factor * hill_radius(g * massive.mass[1], RING_MOON_A);
        let sim = match kernel {
            Some(k) if !k.valid() => {
                return Err(GpuRingError(format!("invalid candidate kernel {k:?}")));
            }
            Some(k) => RingSim::new_x(ctx, sc, dt, radius, k),
            None => RingSim::new(ctx, sc, dt, radius),
        }
        .map_err(|e| GpuRingError(format!("ring setup: {e:?}")))?;
        Ok(Self {
            sim,
            client: ctx.client.clone(),
            hill_factor,
            g,
            mode: ReplayMode::default(),
            tick0: None,
        })
    }

    /// Apply seek candidates to a ring at tick 0: its replay mode, and for B
    /// a device snapshot of the tick-0 state.
    pub fn with_candidates(mut self, c: SeekCandidates) -> Self {
        self.mode = c.replay_mode();
        if c.restore && self.sim.step == 0 {
            self.tick0 = self.sim.snapshot(&self.client);
        }
        self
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
        match header.kernel {
            Kernel::WhPolar => {
                Ok(
                    Self::new(ctx, sc, header.dt, header.encounter_hill_factor, None)?
                        .with_candidates(c),
                )
            }
        }
    }

    pub fn client(&self) -> &Client {
        &self.client
    }
}

impl RingBackend for GpuRing {
    type Error = GpuRingError;

    fn advance(&mut self, steps: u64) -> Result<(), GpuRingError> {
        self.sim.advance(&self.client, steps);
        Ok(())
    }

    fn advance_batches(&mut self, batches: &[u64], ends_frame: bool) -> Result<(), GpuRingError> {
        self.sim
            .advance_batches(&self.client, batches, self.mode, ends_frame);
        Ok(())
    }

    fn restore_start(&mut self) -> Result<bool, GpuRingError> {
        match &self.tick0 {
            Some(s) => {
                self.sim.restore(&self.client, s);
                Ok(true)
            }
            None => Ok(false),
        }
    }

    fn set_moon_mass(&mut self, mass: f64) -> Result<(), GpuRingError> {
        let gm = self.g * mass;
        let r = self.sim.moon_relative(self.sim.time()).norm();
        self.sim
            .set_moon_gm(gm)
            .map_err(|e| GpuRingError(format!("moon edit: {e:?}")))?;
        self.sim.encounter_radius = self.hill_factor * hill_radius(gm, r);
        Ok(())
    }
}
