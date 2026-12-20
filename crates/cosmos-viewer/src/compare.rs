//! Side-by-side comparison of a replayed run with its derived twins
//! (milestone 2, package E).
//!
//! The no-moon control and, optionally, the unedited twin come from the
//! record (`cosmos_core::pair`): same fixture, same tracer labels, same
//! recorded batches. Each is a faithful playback on its own GPU ring and is
//! stepped in lockstep with the primary: every frame budget, seek call and
//! restart the primary gets, the twins get too, in the same frame. Because
//! the twins share the primary's advances, the same budget hands out the
//! same batches, so matched ticks are exact by construction; the tick of
//! every run is checked after each frame and a mismatch stops the
//! comparison with a visible error.
//!
//! Radial profiles are measured on the GPU (`cosmos_gpu::profile`, 303
//! u32 counters per run, no state readback) at chosen ticks: when the run
//! lands or pauses, and at most four times a second while it plays.

use cosmos_core::pair::Pair;
use cosmos_core::replay::Replay;
use cosmos_core::session::Session;
use cosmos_gpu::GpuContext;
use cosmos_gpu::profile::{ProfileSample, Profiler};
use cosmos_gpu::ring_session::{GpuRing, GpuRingError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Most profile samples per second while playing.
const SAMPLE_INTERVAL: Duration = Duration::from_millis(250);

/// Profiles of every run at one tick.
#[derive(Clone, Debug)]
pub struct Samples {
    pub tick: u64,
    pub primary: ProfileSample,
    pub control: ProfileSample,
    pub unedited: Option<ProfileSample>,
}

pub struct Comparison {
    pub pair: Pair,
    pub control: Session<GpuRing>,
    pub unedited: Option<Session<GpuRing>>,
    pub profiler: Profiler,
    pub samples: Option<Samples>,
    last_sample: Option<Instant>,
    /// A failure that stopped the comparison (the primary keeps running).
    pub error: Option<String>,
}

fn build(ctx: &GpuContext, replay: Arc<Replay>) -> Result<Session<GpuRing>, String> {
    Session::play(replay, |r, sc| {
        cosmos_reference::replay::preflight(r, &sc).map_err(GpuRingError)?;
        GpuRing::for_record(ctx, r.header(), &sc)
    })
    .map_err(|e| e.to_string())
}

impl Comparison {
    /// Derive the twins of `primary` and start their playbacks from tick 0.
    /// The caller brings them to the primary's tick with [`Comparison::seek`].
    pub fn new(ctx: &GpuContext, primary: &Replay, with_unedited: bool) -> Result<Self, String> {
        let pair = Pair::new(primary.clone()).map_err(|e| format!("cannot derive twins: {e}"))?;
        let control = build(ctx, Arc::clone(&pair.control))?;
        let unedited = if with_unedited {
            Some(build(ctx, Arc::clone(&pair.unedited))?)
        } else {
            None
        };
        Ok(Self {
            pair,
            control,
            unedited,
            profiler: Profiler::new(&ctx.client),
            samples: None,
            last_sample: None,
            error: None,
        })
    }

    pub fn runs_mut(&mut self) -> impl Iterator<Item = &mut Session<GpuRing>> {
        std::iter::once(&mut self.control).chain(self.unedited.as_mut())
    }

    /// Replay every twin from the fixture again (a backward seek).
    pub fn restart(&mut self, ctx: &GpuContext) -> Result<(), String> {
        self.control = build(ctx, Arc::clone(&self.pair.control))?;
        if self.unedited.is_some() {
            self.unedited = Some(build(ctx, Arc::clone(&self.pair.unedited))?);
        }
        self.samples = None;
        Ok(())
    }

    /// The same presentation frame the primary just ran.
    pub fn frame(&mut self, budget: u64) {
        if self.error.is_some() {
            return;
        }
        let mut err = None;
        for s in self.runs_mut() {
            if let Err(e) = s.frame(budget) {
                err = Some(format!("twin frame failed: {e}"));
            }
        }
        if err.is_some() {
            self.error = err;
        }
    }

    /// Return every twin to tick 0 from its own tick-0 copy (EXP-047 B),
    /// or rebuild the twins if a ring keeps no copy.
    pub fn rewind(&mut self, ctx: &GpuContext) -> Result<(), String> {
        let mut all = true;
        for s in self.runs_mut() {
            all &= s.rewind().map_err(|e| e.to_string())?;
        }
        self.samples = None;
        if all { Ok(()) } else { self.restart(ctx) }
    }

    /// The same seek call the primary just made.
    pub fn seek_toward(&mut self, target: u64, b: cosmos_gpu::ring_session::SeekBudget) {
        if self.error.is_some() {
            return;
        }
        let mut err = None;
        for s in self.runs_mut() {
            if let Err(e) = s.seek_toward_capped(target, b.max_work, b.batch_cost, b.max_batches) {
                err = Some(format!("twin seek failed: {e}"));
            }
        }
        if err.is_some() {
            self.error = err;
        }
    }

    /// Bring every twin to `target` in whole batches at once (used when the
    /// comparison is opened mid-run).
    pub fn catch_up(&mut self, target: u64) {
        while !self.seek_done(target) && self.error.is_none() {
            self.seek_toward(
                target,
                cosmos_gpu::ring_session::SeekBudget {
                    max_work: u64::MAX,
                    batch_cost: 0,
                    max_batches: u64::MAX,
                },
            );
        }
    }

    pub fn seek_done(&self, target: u64) -> bool {
        self.control.seek_done(target) && self.unedited.as_ref().is_none_or(|s| s.seek_done(target))
    }

    /// Stop with an error unless every twin is at the primary's tick.
    pub fn check_lockstep(&mut self, primary_tick: u64) {
        if self.error.is_some() {
            return;
        }
        let ticks: Vec<u64> = std::iter::once(&self.control)
            .chain(self.unedited.as_ref())
            .map(|s| s.tick())
            .collect();
        if ticks.iter().any(|&t| t != primary_tick) {
            self.error = Some(format!(
                "lockstep lost: primary at tick {primary_tick}, twins at {ticks:?}; comparison stopped"
            ));
        }
    }

    /// Measure all runs if due: always when `force`, otherwise when the tick
    /// changed and the last sample is older than [`SAMPLE_INTERVAL`].
    /// Returns the number of histograms read back (0 if none was due).
    pub fn maybe_sample(
        &mut self,
        ctx: &GpuContext,
        primary: &GpuRing,
        tick: u64,
        force: bool,
    ) -> u64 {
        if self.error.is_some() {
            return 0;
        }
        let fresh = self.samples.as_ref().is_some_and(|s| s.tick == tick);
        let recent = self
            .last_sample
            .is_some_and(|t| t.elapsed() < SAMPLE_INTERVAL);
        if fresh || (!force && recent) {
            return 0;
        }
        let c = &ctx.client;
        let take = |s: &GpuRing| self.profiler.histogram(c, &s.sim);
        let result = (|| -> Result<Samples, String> {
            Ok(Samples {
                tick,
                primary: take(primary).map_err(|e| e.to_string())?,
                control: take(self.control.backend()).map_err(|e| e.to_string())?,
                unedited: match &self.unedited {
                    Some(u) => Some(take(u.backend()).map_err(|e| e.to_string())?),
                    None => None,
                },
            })
        })();
        let n = 2 + self.unedited.is_some() as u64;
        match result {
            Ok(s) => self.samples = Some(s),
            Err(e) => self.error = Some(format!("profile failed: {e}")),
        }
        self.last_sample = Some(Instant::now());
        n
    }

    /// GPU dispatches issued to the twins' rings since they were built.
    pub fn dispatches(&self) -> u64 {
        std::iter::once(&self.control)
            .chain(self.unedited.as_ref())
            .map(|s| s.backend().sim.dispatches)
            .sum()
    }

    /// EXP-047 O6: the twins' analytic upload bytes since they were built.
    pub fn analytic_upload_bytes(&self) -> u64 {
        std::iter::once(&self.control)
            .chain(self.unedited.as_ref())
            .map(|s| s.backend().analytic_upload_bytes)
            .sum()
    }

    /// Bytes uploaded to the twins' rings since they were built.
    pub fn upload_bytes(&self) -> u64 {
        std::iter::once(&self.control)
            .chain(self.unedited.as_ref())
            .map(|s| s.backend().sim.upload_bytes)
            .sum()
    }
}
