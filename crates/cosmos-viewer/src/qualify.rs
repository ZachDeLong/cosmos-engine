//! Milestone 3 release qualification trials (EXP-045,
//! docs/validation/release-qualification-protocol.md).
//!
//! One process runs one trial of one workload: a warm-up, then a measured
//! window of fixed wall time, at 1920×1080 with the shipped present mode
//! (`AutoVsync`), the HUD, diagnostics and (for live workloads) recording
//! on. Every frame's wall time, steps, synchronous GPU→CPU waits, surface
//! acquire wait and seek state is kept; GPU physics and render timestamps
//! are sampled without blocking. External samplers (`scripts/qualify.ps1`)
//! add GPU utilization, power, memory and process memory, cut to the
//! measured window by the Unix-millisecond bounds written here.
//!
//! This module only drives and records. Pass or fail is decided by
//! `cosmos-bench qualify analyze` from the written files, against criteria
//! committed before the confirmatory trials.

use crate::camera::Camera;
use crate::sim::Clock;
use cosmos_reference::comparison::moon_period;
use serde::Serialize;
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Workload {
    /// Live recorded run, nominal moon, no edits.
    Live,
    /// Live recorded run at 5 moon periods per second (docs/SCALE-PUSH.md).
    Live5,
    /// Faithful playback of a recorded run.
    Playback,
    /// Playback with the no-moon control in lockstep.
    Compare1,
    /// Playback with the control and the unedited twin in lockstep.
    Compare2,
    /// Live recorded run with scripted moon-mass edits.
    Edited,
    /// Repeated timeline seeks over a recorded run, some cancelled.
    Seek,
    /// EXP-047: the seek cycle over a 10-minute record.
    SeekLong,
    /// EXP-047: the seek cycle with every keyframe dropped before each seek
    /// (tick 0 kept).
    SeekCold,
    /// EXP-047: the seek cycle with the control and unedited twin open.
    SeekCompare2,
    /// EXP-047: seeded random seeks with the keyframe cache capped at two
    /// keyframes per ring.
    SeekEvict,
    /// Live recorded run at 100 moon periods per second.
    Stress100,
    /// Live recorded run at 300 moon periods per second (slider maximum).
    Stress300,
}

impl Workload {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "live" => Self::Live,
            "live5" => Self::Live5,
            "playback" => Self::Playback,
            "compare1" => Self::Compare1,
            "compare2" => Self::Compare2,
            "edited" => Self::Edited,
            "seek" => Self::Seek,
            "seek-long" => Self::SeekLong,
            "seek-cold" => Self::SeekCold,
            "seek-compare2" => Self::SeekCompare2,
            "seek-evict" => Self::SeekEvict,
            "stress100" => Self::Stress100,
            "stress300" => Self::Stress300,
            _ => return None,
        })
    }

    pub fn needs_record(self) -> bool {
        matches!(self, Self::Playback | Self::Compare1 | Self::Compare2) || self.is_seek()
    }

    /// Every workload driven by the seek script.
    pub fn is_seek(self) -> bool {
        matches!(
            self,
            Self::Seek | Self::SeekLong | Self::SeekCold | Self::SeekCompare2 | Self::SeekEvict
        )
    }

    /// Twins opened at startup: Some(with the unedited twin).
    pub fn compare(self) -> Option<bool> {
        match self {
            Self::Compare1 => Some(false),
            Self::Compare2 | Self::SeekCompare2 => Some(true),
            _ => None,
        }
    }

    /// Requested speed in moon periods per wall second.
    pub fn speed(self) -> f64 {
        match self {
            Self::Live5 => 5.0,
            Self::Stress100 => 100.0,
            Self::Stress300 => 300.0,
            _ => 1.0,
        }
    }

    fn is_live(self) -> bool {
        matches!(
            self,
            Self::Live | Self::Live5 | Self::Edited | Self::Stress100 | Self::Stress300
        )
    }
}

/// Moon masses applied in turn by the edited workload, one every
/// [`EDIT_EVERY_S`] wall seconds from the start of the warm-up.
pub const EDIT_CYCLE: [f64; 4] = [6e-5, 0.0, 3e-5, 1e-5];
pub const EDIT_EVERY_S: f64 = 6.0;
/// Seek targets as fractions of the record (1.0 = final tick).
pub const SEEK_CYCLE: [f64; 6] = [1.0, 0.0, 0.5, 0.25, 1.0, 0.75];
/// Every fourth seek is cancelled once it has run this many frames (if it
/// is still running then; a seek that lands in one frame cannot be).
pub const CANCEL_EVERY: usize = 4;
pub const CANCEL_AFTER_FRAMES: u64 = 1;
/// Idle wall time between a landing and the next seek.
pub const SEEK_IDLE_S: f64 = 0.5;

#[derive(Clone, Debug)]
pub struct Plan {
    pub workload: Workload,
    pub warmup_s: f64,
    pub trial_s: f64,
    pub trial: u32,
    pub out: PathBuf,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct FrameRec {
    /// Wall time since the previous frame, ms: the interval that ends as
    /// this frame starts, so it measures the *preceding* frame's work and
    /// presentation (historical estimator H, EXP-047). The aligned
    /// estimator G attributes the next record's `ms` to this frame.
    pub ms: f64,
    pub steps: u64,
    /// Synchronous GPU→CPU waits in this frame (diagnostics and profile
    /// readbacks), ms.
    pub sync_ms: f64,
    /// Wait in `get_current_texture` (presentation pacing), ms.
    pub acquire_ms: f64,
    pub seeking: bool,
    pub limited: bool,
    /// This frame's own wall time from the start of `redraw` to after
    /// present (EXP-047 Stage 0).
    pub work_ms: f64,
    /// GPU dispatches issued to all rings in this frame.
    pub dispatches: u64,
    /// Seek operation done in this frame besides replay ("rebuild" for a
    /// backward seek's fixture rebuild) and its wall time, ms.
    pub seek_op: &'static str,
    pub op_ms: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct SeekRec {
    pub requested: u64,
    pub expected_landing: u64,
    pub from_tick: u64,
    pub landed_tick: u64,
    pub moon_periods: f64,
    pub frames: u64,
    pub wall_ms: f64,
    pub restarted: bool,
    pub cancelled: bool,
    /// Steps executed after the cancel request (must be 0).
    pub steps_after_cancel: u64,
    pub in_window: bool,
    /// Tick the seek replays from (0 after a rebuild, else the current
    /// tick) and whether no stored state shortened it (always cold in the
    /// incumbent, which keeps no keyframes).
    pub source_tick: u64,
    pub cold: bool,
}

pub enum Request {
    None,
    Seek(u64),
    Cancel,
}

#[derive(Default, Serialize)]
pub struct Counters {
    pub sync_calls: u64,
    pub sync_ms: f64,
    pub readback_bytes: u64,
    pub upload_bytes: u64,
    /// The end value was below the start value (a counter reset): the
    /// difference is invalid and `upload_bytes` is 0 (EXP-047 O6).
    pub upload_wrapped: bool,
    /// EXP-047 O6: the analytic model's bytes over the same interval
    /// (`GpuRing::analytic_upload_bytes`), to compare with `upload_bytes`.
    pub analytic_upload_bytes: u64,
    pub dispatches: u64,
    pub steps: u64,
    pub moon_periods: f64,
}

pub struct Driver {
    pub plan: Plan,
    t: f64,
    measuring: bool,
    pub done: bool,
    pub frames: Vec<FrameRec>,
    pub seeks: Vec<SeekRec>,
    window_unix_ms: (u128, u128),
    window_start: Option<Instant>,
    measured_s: f64,
    start: Counters,
    pub end: Counters,
    next_edit: usize,
    seek_n: usize,
    seek_open: Option<(SeekRec, Instant, u64)>,
    idle_since: f64,
    cancel_at_steps: Option<u64>,
    pub first_frame_ms: Option<f64>,
}

pub fn unix_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

impl Driver {
    pub fn new(plan: Plan) -> Self {
        Self {
            plan,
            t: 0.0,
            measuring: false,
            done: false,
            frames: Vec::new(),
            seeks: Vec::new(),
            window_unix_ms: (0, 0),
            window_start: None,
            measured_s: 0.0,
            start: Counters::default(),
            end: Counters::default(),
            next_edit: 0,
            seek_n: 0,
            seek_open: None,
            idle_since: 0.0,
            cancel_at_steps: None,
            first_frame_ms: None,
        }
    }

    pub fn measuring(&self) -> bool {
        self.measuring
    }

    pub fn window_unix_ms(&self) -> (u128, u128) {
        self.window_unix_ms
    }

    pub fn measured_s(&self) -> f64 {
        self.measured_s
    }

    /// Start-of-frame script: speed, camera, edits and seeks. `counters`
    /// snapshots the cumulative counters at this point.
    pub fn tick(
        &mut self,
        dt: f64,
        clock: &mut Clock,
        cam: &mut Camera,
        counters: Counters,
    ) -> Request {
        if self.done {
            return Request::None;
        }
        let w = self.plan.workload;
        cam.goal.yaw += (0.15 * dt) as f32;
        clock.speed = w.speed();
        if !w.is_seek() {
            clock.paused = false;
        }
        self.t += dt;
        if !self.measuring && self.t >= self.plan.warmup_s {
            self.measuring = true;
            self.window_start = Some(Instant::now());
            self.window_unix_ms.0 = unix_ms();
            self.start = counters;
        } else if self.measuring
            && self
                .window_start
                .is_some_and(|s| s.elapsed().as_secs_f64() >= self.plan.trial_s)
        {
            self.measured_s = self.window_start.map_or(0.0, |s| s.elapsed().as_secs_f64());
            self.window_unix_ms.1 = unix_ms();
            self.end = counters;
            self.done = true;
            return Request::None;
        }
        if w == Workload::Edited {
            let due = (self.t / EDIT_EVERY_S).floor() as usize;
            if due > self.next_edit {
                clock.pending_gm = Some(EDIT_CYCLE[self.next_edit % EDIT_CYCLE.len()]);
                self.next_edit += 1;
            }
        }
        if w.is_seek() {
            return self.seek_script(clock);
        }
        Request::None
    }

    fn seek_script(&mut self, clock: &mut Clock) -> Request {
        let tick = clock.run.tick();
        if let Some((rec, started, frames0)) = self.seek_open.as_mut() {
            let frames = clock.seek.map_or(0, |s| s.frames);
            if clock.seek.is_none() {
                // Landed or cancelled.
                rec.landed_tick = tick;
                rec.frames = frames.max(*frames0);
                rec.wall_ms = started.elapsed().as_secs_f64() * 1e3;
                rec.cancelled = clock.last_seek_cancelled;
                if let Some(at) = self.cancel_at_steps.take() {
                    rec.steps_after_cancel = clock.run.tick().saturating_sub(at);
                }
                if let Some(tl) = &clock.timeline {
                    let from = tl.landing(rec.from_tick).tick;
                    // The replayed span starts at the seek's actual source:
                    // tick 0 after a rebuild or restore, the current tick,
                    // or a keyframe (EXP-047 K2).
                    let source =
                        clock
                            .last_seek_source
                            .unwrap_or(if rec.restarted { 0 } else { from });
                    rec.source_tick = source;
                    rec.cold = source == 0 || source == from;
                    rec.restarted = source < from || (rec.restarted && source == 0);
                    let span = rec.landed_tick.abs_diff(source);
                    rec.moon_periods = span as f64 * clock.dt() / moon_period();
                }
                self.seeks.push(rec.clone());
                self.seek_open = None;
                self.idle_since = self.t;
                return Request::None;
            }
            *frames0 = frames;
            let cancel_this = (self.seek_n - 1) % CANCEL_EVERY == CANCEL_EVERY - 1;
            if cancel_this && frames >= CANCEL_AFTER_FRAMES && self.cancel_at_steps.is_none() {
                self.cancel_at_steps = Some(clock.run.tick());
                return Request::Cancel;
            }
            return Request::None;
        }
        if self.t - self.idle_since < SEEK_IDLE_S {
            return Request::None;
        }
        let Some(tl) = &clock.timeline else {
            return Request::None;
        };
        let target = if self.plan.workload == Workload::SeekEvict {
            // Seeded random targets (seed 47 and the trial number).
            let mut x = (47u64 ^ (self.plan.trial as u64) << 32) ^ (self.seek_n as u64 + 1);
            x = x.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            x ^= x >> 31;
            x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
            x ^= x >> 29;
            x % (tl.final_tick + 1)
        } else {
            let f = SEEK_CYCLE[self.seek_n % SEEK_CYCLE.len()];
            (f * tl.final_tick as f64).round() as u64
        };
        // Nothing to do if already there; take the next target.
        let landing = tl.landing(target).tick;
        self.seek_n += 1;
        if landing == tick {
            return Request::None;
        }
        if self.plan.workload == Workload::SeekCold {
            clock.invalidate_keyframes();
        }
        if self.plan.workload == Workload::SeekEvict && self.seek_n == 1 {
            clock.cap_keyframes_per_ring(2);
        }
        self.seek_open = Some((
            SeekRec {
                requested: target,
                expected_landing: landing,
                from_tick: tick,
                landed_tick: tick,
                moon_periods: 0.0,
                frames: 0,
                wall_ms: 0.0,
                restarted: landing < tick,
                cancelled: false,
                steps_after_cancel: 0,
                in_window: self.measuring,
                source_tick: if landing < tick { 0 } else { tick },
                cold: true,
            },
            Instant::now(),
            0,
        ));
        Request::Seek(target)
    }

    /// End-of-frame record.
    pub fn frame(&mut self, rec: FrameRec) {
        if self.first_frame_ms.is_none() {
            self.first_frame_ms = Some(crate::process_ms());
        }
        if self.measuring && !self.done {
            self.frames.push(rec);
        }
    }

    pub fn counters_delta(&self) -> Counters {
        Counters {
            sync_calls: self.end.sync_calls - self.start.sync_calls,
            sync_ms: self.end.sync_ms - self.start.sync_ms,
            readback_bytes: self.end.readback_bytes - self.start.readback_bytes,
            upload_bytes: self
                .end
                .upload_bytes
                .saturating_sub(self.start.upload_bytes),
            upload_wrapped: self.end.upload_bytes < self.start.upload_bytes,
            analytic_upload_bytes: self
                .end
                .analytic_upload_bytes
                .saturating_sub(self.start.analytic_upload_bytes),
            dispatches: self.end.dispatches.saturating_sub(self.start.dispatches),
            steps: self.end.steps.saturating_sub(self.start.steps),
            moon_periods: self.end.moon_periods - self.start.moon_periods,
        }
    }

    pub fn is_live(&self) -> bool {
        self.plan.workload.is_live()
    }
}
