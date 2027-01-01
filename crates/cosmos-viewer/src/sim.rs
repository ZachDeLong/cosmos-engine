//! Simulation clock: decouples the fixed physics step from rendering.
//!
//! Real time accrues simulated time at the chosen speed; whole physics steps
//! are dispatched, the remainder becomes the display-only sub-step `tau`.
//! Under load the per-frame step budget caps the work and simulated time
//! slows down; the physics step is never enlarged.
//!
//! Every step and moon-mass edit goes through a [`Session`]: a live run
//! records the batches and edits it actually executed, and a loaded run file
//! is replayed faithfully (whole recorded batches, carried frame credit).
//! The wall clock only sets each frame's step budget; pausing, wall time and
//! `tau` never enter the record.

use crate::compare::Comparison;
use crate::loading;
use crate::presets::{self, PRESETS};
use crate::way::Way;
use cosmos_core::replay::Event;
use cosmos_core::replay::{MAX_ENCODED_BYTES, MAX_RECEIPT_FIELD, Receipt, Replay};
use cosmos_core::replay::{MOVE_R_MAX, MOVE_R_MIN, THROW_E_MAX};
use cosmos_core::run4::{MAX_MOONS, MoonEvent, TracerMethod};
use cosmos_core::scenario::RingKind;
use cosmos_core::session::{Mode, Session};
use cosmos_core::timeline::{Landing, Timeline};
use cosmos_gpu::GpuContext;
use cosmos_gpu::contacts;
use cosmos_gpu::loading::Progress;
use cosmos_gpu::ring::{RingSim, Summary};
use cosmos_gpu::ring_session::KeyframeOutcome;
use cosmos_gpu::ring_session::{
    GpuRing, GpuRingError, LARGE_RING, check_memory, check_solid_memory, check_spray_memory,
};
use cosmos_gpu::ring_session::{memory_for, memory_held, solid_memory};
use cosmos_gpu::wh_x::XCfg;
use cosmos_reference::comparison::moon_period;
use cosmos_reference::guides::MoonOrbit;
use cosmos_reference::moons::Moon;
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use cosmos_gpu::ring_session::hill_radius;

/// Physics steps per orbit at the ring's inner edge (Phase 1 operating point).
pub const STEPS_PER_INNER_ORBIT: f64 = 16.0;
/// Most physics steps dispatched in one frame.
pub const STEP_BUDGET: u64 = 1024;
/// The same once moons have been moved, with steps about them and with solid ones.
/// They are recorded in one batch and so come back as one when a run is played on
/// another computer. For a million tracers 1024 of them take integrated graphics
/// about as long as Windows lets a driver be busy, or longer. It costs no speed: an
/// RTX 5060 Ti takes 256 in 11 to 15 ms, which is 430 to 600 periods a second, and
/// 300 are the most on offer.
const CLOSE_STEP_BUDGET: u64 = 256;
/// The same for a large ring, in tracer-steps, if that is more than
/// [`FEW_STEPS`]. With fewer, a frame's fixed cost would begin to tell.
const LARGE_CLOSE_STEP_BUDGET: u64 = 400_000_000;
const FEW_STEPS: u64 = 16;
/// Steps that a frame or a few take, for [`Clock::soon`].
const SOON: usize = 32;
/// The longest that the steps of one frame may take, going by the last ones the
/// graphics card has timed: with the picture it still makes 60 frames a second.
/// Beyond that simulated time slows down, because a picture that stutters is worse.
const LONGEST_STEPS_MS: f64 = 9.0;
/// How many to take until the first ones have been timed, in tracer-steps: some 20 ms
/// on integrated graphics.
const FIRST_STEPS: u64 = 10_000_000;
/// One frame in so many has the card timed once its time is known, and each that took
/// longer than this, in seconds.
const TIMED_EVERY: u64 = 16;
const SLOW_FRAME: f64 = 0.025;
/// The longest frame that time makes up for, in seconds. After a longer one the ring
/// goes on from where it was, and does not take ever more steps to catch up.
const LONGEST_FRAME: f64 = 0.1;
/// Seconds over which [`Clock::keeps`] is taken.
const KEEPS_IN: f64 = 0.7;
/// The same for a large ring, in tracer-steps: about 30 ms of a frame on an
/// RTX 5060 Ti (research/notes/scale-ceiling.md). Past it simulated time slows
/// down, as it does past [`STEP_BUDGET`], instead of the frame rate collapsing.
const LARGE_STEP_BUDGET: u64 = 600_000_000;

/// Device bytes that must stay free beside a copy of a large ring, for its picture
/// and for whatever else comes.
const AHEAD_SPARE: u64 = 1 << 30;
/// Seconds that a step must last for a replay to be drawn on that copy, for a large
/// ring and for others. It takes every step twice.
const AHEAD_STEP: [f64; 2] = [1.0 / 30.0, 1.0 / 120.0];
/// Seconds until the speed is the usual one after an opening.
const EASE: f64 = 3.0;

/// Seconds until the free memory is asked for again, and that a copy is kept for
/// after it was last needed.
const ASK_AGAIN: f64 = 1.0;
const KEEP_AHEAD: f64 = 10.0;

/// Most steps a replay draws past its present state while it waits for a
/// recorded batch. The moons are exact that far ahead
/// ([`cosmos_reference::moons::Moons::at`]), and particles where there is room for
/// a copy of the ring ([`Clock::look_ahead`]). Otherwise they go round in circles.
pub const MOST_AHEAD: f64 = 15.9;

/// `work` steps of a ring with one moon, as steps of one with `moons`, which
/// take about a fifth longer for each further moon (docs/SEVERAL-MOONS.md).
fn with_moons(work: u64, moons: usize) -> u64 {
    (work * 5 / (4 + moons.max(1) as u64)).max(1)
}

/// Where to put another moon: the orbit in the ring farthest from the others',
/// and on it the place farthest from them.
pub fn free_place(moons: &[Moon]) -> [f64; 2] {
    let at = |r: f64, turn: f64| {
        let (s, c) = (turn * std::f64::consts::TAU).sin_cos();
        [r * c, r * s]
    };
    let best = |places: &mut dyn Iterator<Item = [f64; 2]>,
                apart: &dyn Fn([f64; 2], &Moon) -> f64| {
        let least = |p| moons.iter().map(|m| apart(p, m)).fold(9.0, f64::min);
        let better = |a: &[f64; 2], b: &[f64; 2]| least(*a).total_cmp(&least(*b));
        places.max_by(better).expect("places")
    };
    let orbits = &mut (0..=16).map(|k| at(0.9 - 0.025 * k as f64, 0.0));
    let r = best(orbits, &|p, m| (p[0] - m.r.norm()).abs())[0];
    let around = &mut (0..16).map(|k| at(r, k as f64 / 16.0));
    best(around, &|p, m| (p[0] - m.r.x).hypot(p[1] - m.r.y))
}

/// Most physics steps dispatched in one frame for `n` tracers and `moons`, which
/// are solid or stepped about (`close`), or neither.
pub fn step_budget(n: usize, moons: usize, close: bool) -> u64 {
    if n <= LARGE_RING {
        return if close {
            CLOSE_STEP_BUDGET
        } else {
            STEP_BUDGET
        };
    }
    let mut work = LARGE_STEP_BUDGET / n as u64;
    if close {
        work = work.min(FEW_STEPS.max(LARGE_CLOSE_STEP_BUDGET / n as u64));
    }
    with_moons(work, moons).clamp(1, STEP_BUDGET)
}

/// How many such steps `n` tracers may take in the next frame, if `timed` steps
/// took so many milliseconds, or if none have been timed yet.
fn affordable(n: usize, timed: Option<(u64, f64)>) -> u64 {
    let steps = match timed {
        // Past ten million particles a single step takes about as long as that, and most
        // of it only once for all steps of a frame. Time would nearly stand still.
        Some((steps, ms)) => {
            let most = LONGEST_STEPS_MS * (n as f64 / 1e7).clamp(1.0, 4.0);
            (steps as f64 * most / ms) as u64
        }
        None => FIRST_STEPS / n.max(1) as u64,
    };
    steps.max(1)
}
// Seek budgets (incumbent and EXP-047 candidates) live in
// `cosmos_gpu::ring_session::SeekCandidates::budget`, shared with the
// headless `cosmos-bench seek-verify`. The incumbent's: 400M tracer-steps a
// frame (about 14 ms at 0.035 ns per tracer-step) and 31 step-equivalents
// per recorded batch (each batch rewrites the whole state; milestone 3).

/// A seek in progress (package B): whole recorded batches toward `target`,
/// spread over frames. Edits are refused until it lands.
#[derive(Clone, Copy, Debug)]
pub struct Seek {
    pub landing: Landing,
    /// Resume playback after landing (the run was playing when asked).
    pub resume: bool,
    /// Replayed from the fixture (a backward seek).
    pub restarted: bool,
    pub started: std::time::Instant,
    pub frames: u64,
    pub steps: u64,
    /// The tick it started from.
    pub from: u64,
}

impl Seek {
    /// How far a seek that takes a while has come, at `tick` after `seconds`.
    pub fn progress(&self, tick: u64, seconds: f64) -> Option<String> {
        if seconds < 0.5 {
            return None;
        }
        let all = self.landing.tick.saturating_sub(self.from).max(1);
        let done = (tick.saturating_sub(self.from) as f64 / all as f64).min(1.0);
        let mut text = format!("Going to step {}: {:.0}%", self.landing.tick, 100.0 * done);
        // Too early to tell before that.
        if done > 0.03 && seconds > 1.0 {
            let left = (seconds * (1.0 - done) / done).ceil();
            text.push_str(&format!(", about {left} s left"));
        }
        Some(text + ". Esc stops here.")
    }
}

/// What moons that break ([`crate::breaking`]) ask of the clock for one picture.
#[derive(Clone, Debug)]
pub struct Due {
    /// How much of its speed time keeps.
    pub slow: f64,
    /// Ring time since the start of the run that may not be passed yet.
    pub until: Option<f64>,
    /// At this step the moon of this number is only what is left of it: mass, place, speed.
    #[allow(clippy::type_complexity)]
    pub take: Option<(u64, u32, Vec<(f64, [f64; 2], [f64; 2])>)>,
}

impl Default for Due {
    fn default() -> Self {
        Self {
            slow: 1.0,
            until: None,
            take: None,
        }
    }
}

/// A change of the moons, made at the next step boundary. Positions are
/// planet-centred; a push is added to the velocity of the circular orbit there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MoonChange {
    Add {
        mass: f64,
        pos: [f64; 2],
        push: [f64; 2],
    },
    Mass {
        id: u32,
        mass: f64,
    },
    Throw {
        id: u32,
        pos: [f64; 2],
        push: [f64; 2],
    },
    Remove {
        id: u32,
    },
    /// Give a moon that keeps its place another velocity ([`crate::aim`]). Both
    /// are those at the step boundary, not where it is shown.
    Steer {
        id: u32,
        pos: [f64; 2],
        vel: [f64; 2],
    },
}

impl MoonChange {
    pub const USAGE: &str = "FRAME:add,MASS,X,Y[,PX,PY], FRAME:mass,MOON,MASS, \
        FRAME:throw,MOON,X,Y[,PX,PY] or FRAME:remove,MOON";

    /// Without the `FRAME:`.
    pub fn parse(s: &str) -> Option<Self> {
        let (what, rest) = s.split_once(',')?;
        let rest: Option<Vec<f64>> = rest.split(',').map(|x| x.parse().ok()).collect();
        let id = |x: f64| x as u32;
        Some(match (what, &rest?[..]) {
            ("add", &[mass, x, y]) => Self::Add {
                mass,
                pos: [x, y],
                push: [0.0; 2],
            },
            ("add", &[mass, x, y, px, py]) => Self::Add {
                mass,
                pos: [x, y],
                push: [px, py],
            },
            ("mass", &[i, mass]) => Self::Mass { id: id(i), mass },
            ("throw", &[i, x, y]) => Self::Throw {
                id: id(i),
                pos: [x, y],
                push: [0.0; 2],
            },
            ("throw", &[i, x, y, px, py]) => Self::Throw {
                id: id(i),
                pos: [x, y],
                push: [px, py],
            },
            ("remove", &[i]) => Self::Remove { id: id(i) },
            _ => return None,
        })
    }
}

const _: () = assert!(STEPS_PER_INNER_ORBIT == cosmos_core::replay::STEPS_PER_INNER_ORBIT);

pub struct Clock {
    /// Another one for each of them.
    pub id: u64,
    /// The run: GPU ring plus its record (or the record being replayed).
    pub run: Session<GpuRing>,
    pub n: usize,
    pub seed: u64,
    /// Candidate kernel (EXP-032); `None` = the frozen baseline.
    pub kernel: Option<XCfg>,
    pub paused: bool,
    /// Target speed in moon periods per real second.
    pub speed: f64,
    /// The share of that which the hand leaves near a moon ([`crate::pace::Hand`]).
    pub hand: f64,
    /// Moons that break are looked at more slowly.
    pub breaks: Due,
    /// A moon is in the hand: time goes on to the end of the present step and waits.
    pub held: bool,
    /// What the player did in this run, and can take back.
    pub deeds: crate::deeds::Deeds,
    /// Time to show past the step where a seek lands.
    pub(crate) owed_there: Option<f64>,
    /// It is on its way to another one: [`Clock::ease_to_usual_speed`].
    easing: Option<Easing>,
    /// Simulated time owed but not yet stepped (< dt after each frame).
    pub owed: f64,
    /// True when the last frame hit the step budget.
    pub limited: bool,
    /// The share of its speed that the run has kept of late, up to 1: less if the card or
    /// the pictures do not come along.
    pub keeps: f64,
    /// How particles are drawn between two steps.
    pub way: Way,
    /// Seconds that a step lasts at the present speed.
    step_s: f64,
    /// Where the last frame was: whole steps since the start.
    whole: u64,
    /// Seconds since the free memory was last asked for, and since the copy that
    /// goes ahead was last needed. See [`Clock::look_ahead`].
    asked: f64,
    unneeded: f64,
    /// The preset it started from, a place in [`PRESETS`].
    pub preset: usize,
    /// Slow motion while a thrown solid moon crosses the ring.
    pub slow: crate::slow::Slow,
    /// Whether the ring stops what splashes off a solid moon.
    pub spray: crate::spray::Spray,
    /// What the preset still has to do. Changing a moon cancels it.
    pub throw: Option<presets::Throw>,
    /// A new mass for the [`Clock::selected`] moon.
    pub pending_gm: Option<f64>,
    /// Further changes of the moons, in order, for the next step boundary.
    pub pending_moons: Vec<MoonChange>,
    /// For how many moons there are kernels. One more waits where it was let go until
    /// there are for it too, and the ring goes on.
    pub room_for: usize,
    /// For how many seconds a new moon has been waiting for that.
    pub waits: f64,
    /// The player has thrown or pushed a moon in this run.
    pub thrown: bool,
    /// The moon the controls are about. See [`Clock::selected`].
    pub selected: u32,
    pub summary: Summary,
    /// Tick at which `summary` was reduced.
    pub summary_tick: u64,
    /// Edits and moves applied when `summary` was reduced.
    pub summary_edits: usize,
    pub steps_last_frame: u64,
    /// The last steps the graphics card has timed, and how many milliseconds
    /// they took.
    pub timed: Option<(u64, f64)>,
    /// The thread that made this run has taken it to where the window opens. Its usual
    /// speed.
    pub opened: Option<f64>,
    /// Milliseconds a step, of the last few.
    costs: crate::way::Times,
    /// Run file a replay was opened from.
    pub source: Option<PathBuf>,
    /// Why a replay may differ from the run it was recorded from.
    pub may_differ: Option<String>,
    /// Last refused edit or failed step, for the HUD.
    pub error: Option<String>,
    /// The simulation limit was reached at this tick (EXP-050): the run is
    /// intact and paused there; not an error state.
    pub limit_reached: Option<u64>,
    /// Timeline of the record made so far, or of the one being replayed.
    pub timeline: Option<Timeline>,
    pub seek: Option<Seek>,
    /// Where the last seek landed, for the HUD.
    pub last_landing: Option<Landing>,
    /// The last seek was cancelled where `last_landing.tick` says.
    pub last_seek_cancelled: bool,
    /// One line about the last completed seek (time, frames, steps).
    pub seek_report: Option<String>,
    /// Twins replayed in lockstep for the comparison view.
    pub compare: Option<Comparison>,
    /// A seek landed this frame (take a profile sample now).
    pub landed: bool,
    /// Synchronous GPU→CPU waits and readbacks since this clock was built.
    pub sync: SyncStats,
    /// Upload bytes and dispatches of rings this clock has replaced
    /// (backward-seek rebuilds, closed or restarted comparisons), so the
    /// totals below never go backwards (EXP-047 Stage 0).
    pub retired_upload_bytes: u64,
    pub retired_dispatches: u64,
    /// EXP-047 O6: analytic upload bytes of retired rings.
    pub retired_analytic_upload_bytes: u64,
    /// Wall time of the ring rebuild done by the last backward seek
    /// request, taken by the frame record (EXP-047 Stage 0).
    pub last_rebuild_ms: Option<f64>,
    /// What that backward seek did: "rebuild", "restore" (B) or
    /// "keyframe" (C).
    pub last_seek_op: Option<&'static str>,
    /// Tick the last requested seek replays from (0, the current tick or a
    /// keyframe), for the K2 replayed span.
    pub last_seek_source: Option<u64>,
}

/// Seconds in which time gets to the end of a step once a moon is in the hand.
const GLIDE: f64 = 0.15;

/// A speed that changes by itself.
#[derive(Clone, Copy, Debug)]
struct Easing {
    from: f64,
    to: f64,
    seconds: f64,
    /// What it set last. If the player sets another speed, that stays.
    set: f64,
}

impl Easing {
    /// Whether `speed` is still the one it set. The slider rounds to hundredths.
    fn goes_on(&self, speed: f64) -> bool {
        (speed - self.set).abs() < 0.0051
    }
}

/// Blocking readbacks: count, wall time and bytes.
#[derive(Clone, Copy, Debug, Default)]
pub struct SyncStats {
    pub calls: u64,
    pub ms: f64,
    pub readback_bytes: u64,
}

/// The source revision this program was built from (`build.rs`), with "-dirty"
/// if there were uncommitted changes, or "unknown" if git could not say.
const REVISION: &str = env!("COSMOS_REVISION");

/// The same for benchmark reports: the full commit, and whether there were
/// uncommitted changes.
pub fn built_from() -> (String, bool) {
    let commit = env!("COSMOS_COMMIT").to_string();
    (commit, REVISION.ends_with("-dirty"))
}

/// Where this build ran: revision, adapter and driver. Informational.
pub fn receipt(ctx: &GpuContext) -> Receipt {
    let clip = |mut s: String| {
        let max = MAX_RECEIPT_FIELD as usize;
        if s.len() > max {
            let mut cut = max;
            while !s.is_char_boundary(cut) {
                cut -= 1;
            }
            s.truncate(cut);
        }
        s
    };
    let info = ctx.adapter.get_info();
    Receipt {
        revision: clip(format!("{REVISION} (cosmos-viewer)")),
        backend: clip(format!("{} ({:?})", info.name, info.backend)),
        driver: clip(format!("{} {}", info.driver, info.driver_info)),
    }
}

/// What to say about a run made by `made` and replayed by `here`, if it may
/// not play back exactly. That is only promised for the same build on the same
/// graphics card and driver.
pub fn may_differ(made: &Receipt, here: &Receipt) -> Option<String> {
    // Two builds of unknown source, or of a changed one, need not be the same.
    let vague = here.revision.starts_with("unknown") || here.revision.contains("-dirty");
    let build = match made.revision == here.revision {
        false => Some("a different build"),
        true => vague.then_some("an unidentified build"),
    };
    let card = (made.backend != here.backend).then_some("a different graphics card");
    let driver = (made.driver != here.driver).then_some("a different driver");
    let with: Vec<&str> = [build, card, driver].into_iter().flatten().collect();
    (!with.is_empty()).then(|| {
        let with = with.join(", ");
        format!("Recorded with {with}. It may not play back exactly.")
    })
}

impl Clock {
    /// A fresh live run of the standard ring from the preset at this place in
    /// [`PRESETS`]. It records unless `unrecorded`
    /// gives a reason, a candidate kernel is selected, or the tracer count is
    /// outside the record's limits. Refused if the GPU has no room for it.
    pub fn new(
        ctx: &GpuContext,
        n: usize,
        seed: u64,
        kernel: Option<XCfg>,
        unrecorded: Option<&'static str>,
        preset: usize,
    ) -> Result<Self, String> {
        if kernel.is_none() && unrecorded.is_none() {
            check_memory(ctx, n as u64).map_err(|e| e.to_string())?;
        }
        let progress = Progress::default();
        Self::make(ctx, n, seed, kernel, unrecorded, preset, &progress)
    }

    /// [`Clock::new`] for a caller that knows that there is room.
    pub fn make(
        ctx: &GpuContext,
        n: usize,
        seed: u64,
        kernel: Option<XCfg>,
        unrecorded: Option<&'static str>,
        preset: usize,
        progress: &Progress,
    ) -> Result<Self, String> {
        let chosen = &PRESETS[preset];
        let (header, sc, ring) =
            loading::fixture(ctx, chosen.kind, n, seed, kernel, unrecorded, progress)?;
        let reason = unrecorded
            .or(kernel.map(|_| "candidate kernels are not part of the run record"))
            .or(header
                .is_none()
                .then_some("tracer count outside the run record's limits"));
        let ring = match reason {
            Some(_) => ring,
            None => ring.with_candidates(crate::rewind::candidates()),
        };
        let run = match (reason, header) {
            (Some(why), _) if chosen.moons().is_some() => {
                return Err(format!("cannot start with other moons: {why}"));
            }
            (None, Some(h)) if let Some(moons) = chosen.moons() => {
                Session::record_with_moons(ring, h, receipt(ctx), chosen.name, moons)
                    .map_err(|e| e.to_string())?
            }
            (None, Some(h)) => Session::record(ring, h, receipt(ctx)).expect("standard header"),
            (reason, _) => Session::unrecorded(
                ring,
                sc.state.massive.mass[1],
                reason.unwrap_or("unrecorded"),
            ),
        };
        let mut new = Self::with_run(run, n, seed, kernel, None);
        new.timeline = new.run.replay().ok().map(|r| Timeline::new(&r));
        (new.preset, new.throw, new.speed) = (preset, chosen.throw, chosen.speed);
        Ok(new)
    }

    /// Device bytes for a new ring of up to `n` tracers in place of this one;
    /// as good as unlimited if that cannot be found out.
    pub fn room(&self, ctx: &GpuContext, n: usize) -> u64 {
        memory_for(ctx, n as u64).map_or(u64::MAX, |free| free + self.held())
    }

    /// Device bytes that dropping this run gives back, with a copy that goes ahead.
    /// Only a large ring counts.
    pub fn held(&self) -> u64 {
        let n = self.n as u64;
        let copy = match self.sim().is_compact() {
            true => self.sim().ahead_held(),
            false => 0,
        };
        let solid = if self.run.is_solid() {
            solid_memory(n)
        } else {
            0
        };
        memory_held(n) + solid + self.sim().spray_bytes() + copy
    }

    /// Replace this run by a new live run of `n` tracers from `preset`. On an
    /// error this one stays.
    #[cfg(test)]
    pub fn restart(
        &mut self,
        ctx: &GpuContext,
        n: usize,
        preset: usize,
        unrecorded: Option<&'static str>,
    ) -> Result<(), String> {
        *self = Self::new(ctx, n, self.seed, self.kernel, unrecorded, preset)?;
        Ok(())
    }

    fn with_run(
        run: Session<GpuRing>,
        n: usize,
        seed: u64,
        kernel: Option<XCfg>,
        source: Option<PathBuf>,
    ) -> Self {
        Self {
            n,
            seed,
            kernel,
            paused: false,
            speed: PRESETS[0].speed,
            hand: 1.0,
            breaks: Due::default(),
            held: false,
            id: {
                static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            },
            deeds: Default::default(),
            owed_there: None,
            easing: None,
            owed: 0.0,
            limited: false,
            keeps: 1.0,
            way: Way::default(),
            step_s: f64::INFINITY,
            whole: 0,
            asked: f64::INFINITY,
            unneeded: 0.0,
            preset: 0,
            slow: crate::slow::Slow::default(),
            spray: crate::spray::Spray::default(),
            throw: None,
            pending_gm: None,
            pending_moons: Vec::new(),
            room_for: MAX_MOONS,
            waits: 0.0,
            thrown: false,
            selected: 0,
            summary: Summary {
                min_moon_distance: f64::INFINITY,
                ..Default::default()
            },
            summary_tick: 0,
            summary_edits: 0,
            steps_last_frame: 0,
            timed: None,
            opened: None,
            costs: Default::default(),
            timeline: run.player().map(|p| Timeline::new(p.replay())),
            source,
            may_differ: None,
            error: None,
            limit_reached: None,
            seek: None,
            last_landing: None,
            last_seek_cancelled: false,
            seek_report: None,
            compare: None,
            landed: false,
            sync: SyncStats::default(),
            retired_upload_bytes: 0,
            retired_dispatches: 0,
            retired_analytic_upload_bytes: 0,
            last_rebuild_ms: None,
            last_seek_op: None,
            last_seek_source: None,
            run,
        }
    }

    /// Open a run file for faithful playback from tick zero. The file is
    /// size-checked, decoded, validated, its fixture regenerated and hash
    /// checked, and its edits preflighted before any GPU state is built. A
    /// tiny file can ask for a very large ring, so one that the GPU has no
    /// room for is refused before its fixture takes up main memory.
    /// Returns a new clock; on error nothing is changed.
    pub fn open(ctx: &GpuContext, path: &Path) -> Result<Self, String> {
        let room = |n, solid| {
            let free = memory_for(ctx, n);
            free.map_or(Ok(()), |free| loading::fits(n, solid, free))
        };
        let replay = Self::read(path, room)?;
        Self::open_read(ctx, path, replay, &Progress::default())
    }

    /// The first part of [`Clock::open`], where `room` sees to it that there is room for so
    /// many tracers, with solid moons or not.
    pub fn read(
        path: &Path,
        room: impl FnOnce(u64, bool) -> Result<(), String>,
    ) -> Result<Replay, String> {
        let shown = path.display();
        let len = std::fs::metadata(path)
            .map_err(|e| format!("cannot open {shown}: {e}"))?
            .len();
        if len > MAX_ENCODED_BYTES {
            return Err(format!(
                "{shown} is {len} bytes, larger than any valid run file ({MAX_ENCODED_BYTES})"
            ));
        }
        let bytes = std::fs::read(path).map_err(|e| format!("cannot read {shown}: {e}"))?;
        let replay = Replay::decode(&bytes).map_err(|e| format!("{shown}: {e}"))?;
        let solid = replay.method() == TracerMethod::Solid;
        room(replay.header().tracers, solid).map_err(|e| format!("{shown}: {e}"))?;
        Ok(replay)
    }

    /// The other part, for what has been read from `path`.
    pub fn open_read(
        ctx: &GpuContext,
        path: &Path,
        replay: Replay,
        progress: &Progress,
    ) -> Result<Self, String> {
        let shown = path.display();
        let dense = |e: &Event| matches!(e, Event::Moons(MoonEvent::Density { .. }));
        let (n, dt) = (replay.header().tracers, replay.header().dt);
        let dense = replay.events().iter().any(dense);
        let run =
            loading::play(ctx, Arc::new(replay), progress).map_err(|e| format!("{shown}: {e}"))?;
        // Beside the ring that is there now.
        if dense {
            check_spray_memory(ctx, n, dt).map_err(|e| format!("{shown}: {e}"))?;
        }
        let mut new = Self::from_playback(run, Some(path.to_path_buf()));
        let made = new.run.player().expect("playback").replay().receipt();
        new.may_differ = may_differ(made, &receipt(ctx));
        Ok(new)
    }

    /// The run of `replay` as whoever saved it left it: at its end, live, and with all of
    /// its past to go back to. The caller sees to it that there is room.
    pub fn resume(
        ctx: &GpuContext,
        replay: Arc<Replay>,
        progress: &Progress,
    ) -> Result<Self, String> {
        // It keeps a copy of its start, as a live run does.
        let keeps = crate::rewind::candidates();
        let run = loading::play_with(ctx, Arc::clone(&replay), keeps, progress)?;
        let mut new = Self::from_playback(run, None);
        new.may_differ = may_differ(replay.receipt(), &receipt(ctx));
        let end = replay.final_tick();
        // The bar begins again: this can take longer than making the ring did.
        progress.start(end);
        while !new.run.seek_done(end) {
            progress.go_on().map_err(|e| e.to_string())?;
            let b = new.seek_budget();
            let before = new.run.tick();
            new.run
                .seek_toward_capped(end, b.max_work, b.batch_cost, b.max_batches)
                .map_err(|e| e.to_string())?;
            // One piece at a time, so that the window can draw in between.
            cubecl::future::block_on(ctx.client.sync()).map_err(|e| format!("{e:?}"))?;
            progress.add(new.run.tick() - before);
        }
        new.run.take_over(receipt(ctx)).map_err(|e| e.to_string())?;
        new.back_at_the_end();
        Ok(new)
    }

    /// Start the current replay again from tick zero (a seek is a replay
    /// from the fixture). `None` when this is not a playback.
    #[cfg(test)]
    pub fn restart_replay(&self, ctx: &GpuContext) -> Option<Result<Self, String>> {
        Some(self.again()?(ctx, &Progress::default()))
    }

    /// What [`Clock::restart_replay`] does, to be done on another thread.
    pub fn again(
        &self,
    ) -> Option<impl FnOnce(&GpuContext, &Progress) -> Result<Self, String> + Send + use<>> {
        let replay = Arc::clone(self.run.player()?.replay());
        let (source, may_differ) = (self.source.clone(), self.may_differ.clone());
        Some(move |ctx: &GpuContext, progress: &Progress| {
            let run = loading::play(ctx, replay, progress)?;
            Ok(Self {
                may_differ,
                ..Self::from_playback(run, source)
            })
        })
    }

    fn from_playback(run: Session<GpuRing>, source: Option<PathBuf>) -> Self {
        let replay = run.player().expect("playback").replay();
        let h = *replay.header();
        let kind = h.kind().expect("checked");
        let name = replay.several().map_or("", |s| &s.preset);
        let preset = presets::named(kind, name);
        let dense = |e: &Event| matches!(e, Event::Moons(MoonEvent::Density { .. }));
        let played = replay.events().iter().any(dense);
        let mut new = Self::with_run(run, h.tracers as usize, h.seed, None, source);
        new.preset = preset;
        new.spray.played = played;
        new
    }

    /// Write the record to `path` (whole file or nothing: written beside
    /// it, then renamed). Returns a confirmation for the HUD.
    pub fn save(&self, path: &Path) -> Result<String, String> {
        let shown = path.display();
        let mut replay = self.run.replay().map_err(|e| e.to_string())?;
        if !self.is_playback() {
            // A replayed file is written back as it was.
            replay.add_checksum();
        }
        write_file(path, &replay.encode())?;
        Ok(format!(
            "saved {} events to tick {} in {shown}",
            replay.events().len(),
            replay.final_tick()
        ))
    }

    pub fn sim(&self) -> &RingSim {
        &self.run.backend().sim
    }

    /// Which ring this is.
    pub fn kind(&self) -> RingKind {
        PRESETS[self.preset].kind
    }

    pub fn dt(&self) -> f64 {
        self.sim().dt
    }

    /// How many moons there are now.
    pub fn moon_count(&self) -> usize {
        self.sim().moons().map_or(1, |m| m.list.len())
    }

    /// The numbers of moons that a run which is played again has after this one, soonest
    /// first.
    pub fn recorded(&self) -> impl Iterator<Item = usize> + '_ {
        self.recorded_within(u64::MAX)
    }

    fn recorded_within(&self, steps: u64) -> impl Iterator<Item = usize> + '_ {
        let player = self.run.player().into_iter();
        player.flat_map(move |p| p.moons_ahead(self.moon_count(), steps))
    }

    /// How many moons there will be in the next few frames, one number for each step, and
    /// whether one ploughs through the ring then. Moons merge and leave, and then the ring
    /// needs other kernels. In a run that is played again they also come.
    pub fn soon(&self) -> Vec<(usize, bool)> {
        let within = match self.seek {
            Some(_) => self.seek_budget().max_work,
            None => (SOON as u64).max(2 * self.steps_last_frame),
        };
        // Whether one ploughs then is not worked out: it may.
        let mut all: Vec<_> = self.recorded_within(within).map(|m| (m, true)).collect();
        let Some(moons) = self.sim().moons() else {
            all.push((1, false));
            return all;
        };
        let mut ahead = moons.clone();
        for _ in 0..SOON {
            all.push((ahead.list.len(), contacts::plan(&ahead).is_some()));
            ahead.step();
        }
        all.push((ahead.list.len(), false));
        all
    }

    /// The moon the controls are about, as it is drawn now: the one chosen, or
    /// what it merged into, or if that is gone the first. `None` if there are no
    /// moons.
    pub fn selected(&self) -> Option<Moon> {
        let all = self.sim().shown_moons(self.tau());
        let id = self.heir();
        all.iter().find(|m| m.id == id).or(all.first()).copied()
    }

    /// The number of the moon chosen, or of the one it has just become part of.
    fn heir(&self) -> u32 {
        let then = self.sim().shown_impacts(self.tau());
        let mut id = self.selected;
        for i in then.iter().flat_map(|m| &m.impacts) {
            id = i.into.filter(|_| i.id == id).unwrap_or(id);
        }
        id
    }

    /// The mass of the [`Clock::selected`] moon.
    pub fn moon_mass(&self) -> f64 {
        match self.sim().moons() {
            Some(_) => self.selected().map_or(0.0, |m| m.gm),
            None => self.run.moon_mass(),
        }
    }

    /// The [`Clock::selected`] moon's present orbit, once a moon has been
    /// moved or added in this run.
    pub fn moved_orbit(&self) -> Option<MoonOrbit> {
        if let Some(all) = self.sim().moons() {
            let orbit = self.selected().and_then(|m| m.orbit(all.gm_central));
            // None at all, or one that escapes: no orbit to guide by.
            let (a, e) = orbit.unwrap_or((1.0, 1.0));
            return Some(MoonOrbit { a, e });
        }
        let o = self.sim().two_body.orbit;
        self.sim()
            .moon_moved()
            .then_some(MoonOrbit { a: o.a, e: o.e })
    }

    /// Add a moon where there is room, at the next step boundary.
    pub fn add_moon(&mut self, mass: f64) {
        let pos = free_place(&self.sim().shown_moons(self.tau()));
        let push = [0.0; 2];
        self.pending_moons.push(MoonChange::Add { mass, pos, push });
    }

    /// Whether every place for a moon is taken. Those that still wait have theirs.
    pub fn is_full(&self) -> bool {
        self.moon_count() + self.moons_waiting().count() >= MAX_MOONS
    }

    /// Whether another moon has a place left.
    pub fn can_add_moon(&self) -> bool {
        self.can_move_moon() && !self.is_full()
    }

    /// Whether a moon is on an orbit that no throw may give it: more eccentric,
    /// or closer to the planet or farther out. Other moons can do that, and a push
    /// from outside 1 (ADR-053).
    pub fn moon_out_of_range(&self) -> bool {
        let out = |(a, e): (f64, f64)| {
            let near = a * (1.0 - e);
            !(MOVE_R_MIN * 0.98..MOVE_R_MAX * 1.02).contains(&near) || e > THROW_E_MAX * 1.03
        };
        match self.sim().moons() {
            Some(all) => all
                .list
                .iter()
                .any(|m| m.orbit(all.gm_central).is_none_or(out)),
            None => self.moved_orbit().is_some_and(|o| out((o.a, o.e))),
        }
    }

    /// Whether [`Clock::want_solid`] can change anything now: before a moon is first
    /// moved, also in a run that went back to there.
    pub fn can_want_solid(&self) -> bool {
        match self.looking_back() {
            true => self.seek.is_none() && (self.run.place() == 0 || !self.sim().moon_moved()),
            false => self.run.can_use_method(),
        }
    }

    /// Make the moons solid or not, as far as this run still allows: once they
    /// pull on each other it stays as it is. In a run that looks back this drops
    /// what came after. Returns whether it is as wanted.
    pub fn want_solid(&mut self, ctx: &GpuContext, on: bool) -> bool {
        if self.run.is_solid() == on || !self.can_want_solid() {
            return self.run.is_solid() == on;
        }
        let room = match on {
            true => check_solid_memory(ctx, self.n as u64).map_err(|e| e.to_string()),
            false => Ok(()),
        };
        let before = self.before_a_deed();
        let later = self.go_on();
        let done = room.and_then(|()| self.run.set_solid(on).map_err(|e| e.to_string()));
        if let Err(e) = &done {
            self.error = Some(e.clone());
            self.went_on(later);
        } else if later.is_some() {
            self.catch_up();
            self.drop_later();
            if let Some(mut deed) = before {
                deed.words = "Solid moons switched".into();
                self.has_done(deed);
            }
        }
        done.is_ok()
    }

    /// Let the ring stop the spray or not. Returns whether it is as wanted: there
    /// may be no room for it on the graphics card.
    pub fn want_spray(&mut self, ctx: &GpuContext, on: bool) -> bool {
        let room = match on {
            true => check_spray_memory(ctx, self.n as u64, self.dt()),
            false => Ok(()),
        };
        self.let_spray(on, room.map_err(|e| e.to_string()))
    }

    /// The same, with `room` for it or why there is none.
    fn let_spray(&mut self, on: bool, room: Result<(), String>) -> bool {
        self.spray.wanted = on;
        self.spray.on = on && room.is_ok();
        self.spray.asked = self.sim().splashes() || !self.pending_moons.is_empty();
        if let Err(e) = room {
            self.error = Some(e);
        }
        self.spray.on == on
    }

    /// In a new run, do as the player wanted in the one before.
    pub fn begin_spray(&mut self, ctx: &GpuContext, before: &crate::spray::Spray) {
        self.spray = before.again();
        if self.kind() == RingKind::Saturn {
            // There it has no switch.
            (self.spray.on, self.spray.wanted) = (false, false);
        }
        self.want_spray(ctx, self.spray.on);
    }

    /// Whether the ring will take graphics memory to stop the spray from the coming frame
    /// on. Since the player asked for that there may have become too little: ask again. So
    /// at the first throw, and at the next one after going back to before it, for that
    /// gives the memory back.
    pub fn spray_begins(&mut self) -> bool {
        let (sim, thrown) = (self.sim(), !self.pending_moons.is_empty());
        if sim.spray_bytes() > 0 || !(sim.splashes() || thrown) {
            self.spray.asked = false;
            return false;
        }
        let soon = thrown || sim.density() > 0.0;
        let live = self.run.mode() == Mode::Recording && self.run.is_solid();
        live && self.spray.on && soon && !self.spray.asked
    }

    /// Put it into the record whether the spray hits the ring at this `speed`.
    fn let_it_spray(&mut self, speed: f64) {
        if self.run.mode() != Mode::Recording || !self.sim().splashes() {
            return;
        }
        if let Err(e) = self.run.set_density(self.spray.density(speed)) {
            self.spray.on = false;
            self.error = Some(e.to_string());
        }
    }

    pub fn is_playback(&self) -> bool {
        self.run.mode() == Mode::Playback
    }

    /// Whether the user may move the moon now: only in a recorded live run.
    pub fn can_move_moon(&self) -> bool {
        matches!(self.run.mode(), Mode::Recording | Mode::LookingBack)
            && self.run.halted().is_none()
            && self.seek.is_none()
    }

    /// The diagnostics no longer describe the run after a move: another
    /// orbit or mass is in effect. Always false before the first move.
    pub fn summary_outdated(&self) -> bool {
        self.sim().moon_moved() && self.summary_edits != self.sim().edits.len()
    }

    /// Step budget for `real_dt` seconds of wall time. Applies a pending
    /// moon-mass edit first, at the current step boundary, through the run
    /// (recorded, or refused during playback).
    pub fn plan(&mut self, real_dt: f64) -> u64 {
        let wait = self.moons_that_wait();
        self.waits = match wait.is_empty() {
            true => 0.0,
            false => self.waits + real_dt,
        };
        let budget = self.plan_with_these(real_dt);
        self.pending_moons.extend(wait);
        budget
    }

    /// Where the new moons are that the ring has not taken yet, and their masses.
    pub fn moons_waiting(&self) -> impl Iterator<Item = ([f64; 2], f64)> + '_ {
        self.pending_moons.iter().filter_map(|c| match *c {
            MoonChange::Add { mass, pos, .. } => Some((pos, mass)),
            _ => None,
        })
    }

    /// Take out the new moons that have to wait, in order. See [`Clock::room_for`].
    fn moons_that_wait(&mut self) -> Vec<MoonChange> {
        if self.seek.is_some() || self.room_for >= MAX_MOONS {
            // Whatever cannot come is refused then, and the player hears of it.
            return vec![];
        }
        let mut count = self.moon_count();
        let waits = |c: &mut MoonChange| {
            let adds = matches!(c, MoonChange::Add { .. });
            count += adds as usize;
            adds && count > self.room_for
        };
        self.pending_moons.extract_if(.., waits).collect()
    }

    fn plan_with_these(&mut self, real_dt: f64) -> u64 {
        self.selected = self.heir();
        // A run that looks back plays its record until the player changes a moon.
        let change = self.pending_gm.is_some() || !self.pending_moons.is_empty();
        let takes = change && self.takes_all();
        let mut deed = change.then(|| self.before_a_deed()).flatten();
        let mut words = None;
        let later = change.then(|| self.go_on()).flatten();
        if later.is_some() && takes {
            self.catch_up();
        }
        if let Some(gm) = self.pending_gm.take() {
            if self.seek.is_some() {
                self.error = Some("moon edit refused: a seek is in progress".into());
                return 0;
            }
            // G = 1 in the ring's N-body units: G·m and m are the same bits.
            self.throw = None;
            let (id, before) = self.selected().map_or((0, 0.0), |m| (m.id, m.gm));
            match self.run.edit_mass_of(id, gm) {
                // At the limit the message stays (EXP-050).
                Ok(_) => {
                    let mass = MoonChange::Mass { id, mass: gm };
                    words = Some(crate::deeds::words(&mass, id, before));
                    self.error = self
                        .limit_reached
                        .map(|limit| limit_message(limit, self.run.mode()))
                }
                Err(e) => self.error = Some(format!("moon edit refused: {e}")),
            }
        }
        let own = self.pending_moons.len();
        if own > 0 {
            self.throw = None;
        }
        if let Some(t) = self.throw.take_if(|t| t.tick <= self.run.tick()) {
            let all = self.sim().shown_moons(0.0);
            let throw = all
                .iter()
                .find(|m| m.id == t.id)
                .map(|m| MoonChange::Throw {
                    id: t.id,
                    pos: [m.r.x, m.r.y],
                    push: [m.v.x * t.forward, m.v.y * t.forward],
                });
            self.pending_moons.extend(throw);
        }
        crate::frame_log::note_if(!self.pending_moons.is_empty(), crate::frame_log::What::Moon);
        for (k, change) in std::mem::take(&mut self.pending_moons)
            .into_iter()
            .enumerate()
        {
            let throws = matches!(change, MoonChange::Throw { .. } | MoonChange::Steer { .. });
            if self.seek.is_some() {
                self.error = Some("moon change refused: a seek is in progress".into());
                return 0;
            }
            let at_limit = |c: &Self| {
                let limit = c.limit_reached?;
                Some(limit_message(limit, c.run.mode()))
            };
            let (id, before) = match change {
                MoonChange::Add { .. } => (0, 0.0),
                MoonChange::Mass { id, .. }
                | MoonChange::Throw { id, .. }
                | MoonChange::Remove { id }
                | MoonChange::Steer { id, .. } => {
                    let all = self.sim().shown_moons(0.0);
                    (id, all.iter().find(|m| m.id == id).map_or(0.0, |m| m.gm))
                }
            };
            let adds = matches!(change, MoonChange::Add { .. });
            let done = match change {
                MoonChange::Add { mass, pos, push } => {
                    self.run.add_moon(mass, pos, push).map(|id| {
                        self.selected = id;
                        self.owed = 0.0;
                    })
                }
                MoonChange::Mass { id, mass } => self.run.edit_mass_of(id, mass).map(|_| ()),
                MoonChange::Throw { id, pos, push } => {
                    // Show the moon exactly where it was put.
                    let done = self.run.throw_moon_of(id, pos, push);
                    done.inspect(|_| self.owed = 0.0)
                }
                MoonChange::Remove { id } => self.run.remove_moon(id),
                MoonChange::Steer { id, pos, vel } => self.run.steer_moon(id, pos, vel),
            };
            match done {
                Ok(()) => {
                    self.error = at_limit(self);
                    self.thrown |= throws && k < own;
                    let id = if adds { self.selected } else { id };
                    words = Some(crate::deeds::words(&change, id, before));
                }
                Err(e) => {
                    self.error = Some(format!("moon change refused: {e}"));
                    break;
                }
            }
        }
        let dropped = self.went_on(later);
        if let Some(mut deed) = deed.take().filter(|_| dropped || words.is_some()) {
            deed.words = words.unwrap_or_else(|| "The last change".into());
            self.has_done(deed);
        }
        self.take_what_is_left();
        // A step in a record that is played again may be a long one.
        let glides = self.held && self.owed > 0.0 && self.run.mode() == Mode::Recording;
        // A moon that was let go in the past belongs there. The old record stands still
        // until the ring has taken it, or moons of later would take its place.
        let past = self.waits > 0.0 && self.looking_back();
        if self.paused || self.seek.is_some() || self.held && !glides || past {
            self.limited = false;
            return 0;
        }
        self.ease(real_dt);
        let tau = self.tau();
        let sim = &self.run.backend().sim;
        let speed = self.slow.speed(sim, tau, self.speed, real_dt);
        self.let_it_spray(speed);
        let speed = speed * self.hand * self.breaks.slow;
        let real = real_dt.min(LONGEST_FRAME);
        let mut later = real * speed * moon_period();
        if self.sim().density() > 0.0
            && let Some(moons) = self.run.backend().sim.moons()
        {
            later = self.spray.hold(moons, self.owed, later, real);
        }
        let dt = self.dt();
        if self.held {
            // A change of the moons comes at the end of a step. It is there soon, and
            // then nothing jumps when the moon is let go.
            later = later
                .max(real / GLIDE * dt)
                .min(dt * (1.0 + 1e-9) - self.owed);
        }
        if let Some(until) = self.breaks.until {
            let now = self.run.tick() as f64 * dt + self.owed;
            later = later.min(until - now).max(0.0);
        }
        let had = self.owed;
        self.owed += later;
        let mut steps = (self.owed / dt).floor() as u64;
        if self.held && steps > 0 {
            (steps, self.owed) = (1, dt);
        }
        let close = self.sim().steps_about_moons() || self.sim().splashes();
        let most = step_budget(self.n, self.moon_count(), close);
        let most = most.min(affordable(self.n, self.timed));
        self.limited = steps > most;
        if self.limited {
            steps = most;
            // Drop the debt beyond one step: simulated time slows instead.
            self.owed = steps as f64 * dt + dt * 0.999;
        }
        if later > 0.0 && !self.held {
            // One long picture is no reason to speak of it.
            let kept = ((self.owed - had) / later).max(0.0) * real / real_dt;
            self.keeps += (kept.min(1.0) - self.keeps) * (1.0 - (-real / KEEPS_IN).exp());
        }
        self.owed -= steps as f64 * dt;
        if let Some(t) = self.throw {
            // Stop where the preset throws a moon, at any speed.
            let left = t.tick.saturating_sub(self.run.tick());
            if left < steps {
                steps = left;
                self.owed = 0.0;
            }
        }
        if let Some((tick, ..)) = self.breaks.take
            && self.run.mode() == Mode::Recording
        {
            // What a break leaves is taken at its own step.
            let left = tick.saturating_sub(self.run.tick());
            if left > 0 && left < steps {
                steps = left;
                self.owed = 0.0;
            }
        }
        let steps = self.clamp_to_limit(steps);
        self.step_s = dt / (speed * moon_period());
        self.choose_way(steps, real_dt);
        steps
    }

    /// The moon that two were made into is from this step on what their break has left.
    fn take_what_is_left(&mut self) {
        let Some((tick, id, left)) = &self.breaks.take else {
            return;
        };
        if self.run.mode() != Mode::Recording || self.run.tick() != *tick || self.seek.is_some() {
            return;
        }
        let events = self.run.events();
        let here = events
            .iter()
            .rev()
            .take_while(|e| !matches!(e, Event::Advance(_)));
        let told = here.filter(|e| match e {
            Event::Moons(MoonEvent::Left { moon, .. }) => moon.id == *id,
            Event::Moons(MoonEvent::Remove { id: gone, .. }) => gone == id,
            _ => false,
        });
        if told.count() > 0 || self.sim().moons().is_none_or(|m| m.get(*id).is_none()) {
            return;
        }
        // Not more moons than the ring can have.
        let room = MAX_MOONS + 1 - self.moon_count();
        let left = left[..left.len().min(room)].to_vec();
        let id = *id;
        if let Err(e) = self.run.break_moon(id, &left) {
            self.error = Some(format!("the moons did not break: {e}"));
        }
    }

    /// Whether this one of the `frames` can do without having the card timed. To open and
    /// close a measurement costs submissions of their own, and whoever brings its result
    /// may hold up the picture: in 50 million torn particles one in a hundred took 19.5 ms
    /// instead of 12. Where pictures take long anyway, what they need is to be known soon.
    pub fn is_quick(&self, frames: u64, real: f64) -> bool {
        real < SLOW_FRAME && !frames.is_multiple_of(TIMED_EVERY)
    }

    /// Whether to have the card timed for `steps` in this frame: [`affordable`] goes by it.
    pub fn wants_time(&self, frames: u64, steps: u64, real: f64) -> bool {
        let known = self.costs.middle().is_some();
        let like = self
            .timed
            .is_some_and(|(n, _)| steps <= 2 * n && n <= 2 * steps);
        !(known && like && self.is_quick(frames, real))
    }

    /// The card took `ms` for so many steps of a frame.
    pub fn took(&mut self, steps: u64, ms: f64) {
        if ms > 0.0 {
            self.costs.add(ms / steps as f64);
            let each = self.costs.middle().unwrap_or(ms / steps as f64);
            self.timed = Some((steps, each * steps as f64));
        }
    }

    /// Choose how to draw from here on, with `steps` to take in this frame of `real`
    /// seconds. The two ways agree at a step, and the later after it, the more they
    /// differ. So the quick one starts only where a step has just ended. The exact one
    /// starts at once: the particles jump then, but not as far as they would have
    /// jumped at the end of the step.
    fn choose_way(&mut self, steps: u64, real: f64) {
        // A solid moon ploughs through a small ring at any speed, and a frame that
        // is late in a step would show particles inside it.
        let always = self.n <= LARGE_RING && self.sim().splashes();
        let exact = self.way.exact(self.step_s, always, real);
        // On the copy that goes ahead, steps end within a recorded batch too.
        let due = self.due(steps);
        let on = match self.sim().may_go_ahead() {
            true => (self.tau_after(steps) / self.dt() + 1e-9) as u64,
            false => 0,
        };
        let whole = self.run.tick() + due + on;
        let ends = std::mem::replace(&mut self.whole, whole) != whole;
        if exact != self.sim().draws_finely() && (exact || ends) {
            self.sim().draw_finely(exact);
        }
    }

    /// EXP-050: a live run asks for at most the steps left before the last
    /// supported tick (a smaller whole request, never a partial batch),
    /// then pauses there with a message. A replay never passes it: records
    /// past the limit are refused when opened.
    fn clamp_to_limit(&mut self, steps: u64) -> u64 {
        if self.is_playback() || self.looking_back() || steps == 0 {
            return steps;
        }
        let limit = cosmos_core::replay::effective_last_tick();
        let tick = self.run.tick();
        let room = limit.saturating_sub(tick);
        if steps < room {
            return steps;
        }
        self.paused = true;
        self.owed = 0.0;
        self.limit_reached = Some(limit);
        self.error = Some(limit_message(limit, self.run.mode()));
        room
    }

    /// Steps [`Clock::step`] would complete with this budget (a seek in
    /// progress counts as due).
    pub fn due(&self, budget: u64) -> u64 {
        match self.seek {
            Some(s) if !self.run.seek_done(s.landing.tick) => 1,
            _ => self.run.steps_due(budget),
        }
    }

    /// This frame's seek budget for this population and candidates.
    /// Every ring stepped in lockstep (primary and twins) shares it.
    pub fn seek_budget(&self) -> cosmos_gpu::ring_session::SeekBudget {
        let rings = 1 + self
            .compare
            .as_ref()
            .map_or(0, |c| 1 + c.unedited.is_some() as u64);
        let mut b = cosmos_gpu::ring_session::default_candidates().budget(self.n, rings);
        b.max_work = with_moons(b.max_work, self.moon_count());
        b
    }

    /// Start a seek to tick `k` of the record: it lands on the last
    /// recorded boundary at or before `k`. A seek behind the current tick
    /// replays from the start (a copy the GPU kept, or a new ring); a seek
    /// ahead continues in whole recorded batches. A live run then waits there
    /// until the player goes on ([`Clock::go_on`]).
    pub fn request_seek(&mut self, ctx: &GpuContext, k: u64) -> Result<Landing, String> {
        let Some(timeline) = &self.timeline else {
            return Err("this run is not recorded".into());
        };
        if let Some(why) = self.run.halted() {
            return Err(format!("cannot seek a stopped run: {why}"));
        }
        let landing = timeline.landing(k);
        let live = !self.is_playback();
        if live {
            if self.run.mode() == Mode::Recording && landing.tick == self.run.tick() {
                return Ok(landing);
            }
            self.run.look_back().map_err(|e| e.to_string())?;
            self.limit_reached = None;
        }
        let resume = match self.seek {
            Some(s) => s.resume,
            None => !self.paused && !live,
        };
        self.paused |= live;
        let op_t = std::time::Instant::now();
        // C: start from the newest verified keyframe all rings hold, if it
        // saves replay; a keyframe that fails verification forces tick 0.
        let kf = if cosmos_gpu::ring_session::default_candidates().keyframes {
            let mut rings: Vec<&mut Session<GpuRing>> = vec![&mut self.run];
            if let Some(c) = self.compare.as_mut() {
                rings.extend(c.runs_mut());
            }
            cosmos_gpu::ring_session::restore_common_keyframe(&mut rings, landing.tick)?
        } else {
            KeyframeOutcome::Unused
        };
        let restarted = match kf {
            KeyframeOutcome::Restored(t) => {
                self.last_seek_op = Some("keyframe");
                self.last_rebuild_ms = Some(op_t.elapsed().as_secs_f64() * 1e3);
                self.last_seek_source = Some(t);
                false
            }
            KeyframeOutcome::NeedsReset => true,
            KeyframeOutcome::Unused => landing.tick < self.run.tick(),
        };
        if !matches!(kf, KeyframeOutcome::Restored(_)) {
            self.last_seek_source = Some(if restarted { 0 } else { self.run.tick() });
        }
        if restarted {
            let rebuild_t = op_t;
            // B: restore the rings' own tick-0 copies; otherwise rebuild.
            let rewound = self.run.rewind().map_err(|e| e.to_string())?;
            if !rewound && live {
                return Err("this run kept no copy of its start".into());
            }
            if !rewound {
                self.retire_rings(true);
                let replay = Arc::clone(self.run.player().expect("playback").replay());
                let run = Session::play(replay, |r, sc| build_for_record(ctx, r, sc))
                    .map_err(|e| e.to_string())?;
                self.run = run;
            }
            self.last_seek_op = Some(if rewound { "restore" } else { "rebuild" });
            self.summary = Summary {
                min_moon_distance: f64::INFINITY,
                ..Default::default()
            };
            self.summary_tick = 0;
            if let Some(c) = self.compare.as_mut() {
                let r = if rewound {
                    c.rewind(ctx)
                } else {
                    c.restart(ctx)
                };
                if let Err(e) = r {
                    c.error = Some(e);
                }
            }
            self.last_rebuild_ms = Some(rebuild_t.elapsed().as_secs_f64() * 1e3);
        }
        self.owed = 0.0;
        self.error = None;
        // What the ring has not taken yet was done at another moment.
        self.pending_moons.clear();
        self.seek = Some(Seek {
            landing,
            resume,
            restarted,
            started: std::time::Instant::now(),
            frames: 0,
            steps: 0,
            from: self.last_seek_source.unwrap_or(0),
        });
        self.last_landing = None;
        self.last_seek_cancelled = false;
        self.owed_there = None;
        Ok(landing)
    }

    /// After a seek to the start was asked for: wait there with nothing done yet, not even
    /// what was changed before the first step.
    pub(crate) fn wait_at_the_start(&mut self) -> Result<(), String> {
        if self.run.place() > 0 && !self.run.rewind().map_err(|e| e.to_string())? {
            return Err("this run kept no copy of its start".into());
        }
        self.seek = None;
        self.slow.reset(&self.run.backend().sim);
        Ok(())
    }

    /// Open the comparison view: derive the twins of the replayed record and
    /// bring them to the current tick in whole recorded batches. Carried
    /// frame credit is dropped first so every run receives the same frames
    /// from here on.
    pub fn open_compare(&mut self, ctx: &GpuContext, with_unedited: bool) -> Result<(), String> {
        let Some(player) = self.run.player() else {
            return Err("the comparison needs a replayed run: save this run and open it".into());
        };
        if let Some(why) = self.run.halted() {
            return Err(format!("cannot compare a stopped run: {why}"));
        }
        if self.n > LARGE_RING {
            return Err("the comparison is limited to 1 million tracers".into());
        }
        if self.kind() != RingKind::Standard {
            return Err("the comparison is for the standard ring".into());
        }
        let replay = Arc::clone(player.replay());
        let tick = self.run.tick();
        // Drop carried credit (no batch fits a zero-step seek at this tick).
        self.run.seek_toward(tick, 0).map_err(|e| e.to_string())?;
        let mut c = Comparison::new(ctx, &replay, with_unedited)?;
        c.catch_up(tick);
        c.check_lockstep(tick);
        if let Some(e) = &c.error {
            return Err(e.clone());
        }
        self.retire_compare();
        self.compare = Some(c);
        self.set_keyframe_caps();
        self.landed = true;
        Ok(())
    }

    /// A seek landed or was cancelled since profiles were last sampled.
    pub fn landed_this_frame(&self) -> bool {
        self.landed
    }

    /// Take profile samples for the comparison when due.
    pub fn sample_profiles(&mut self, ctx: &GpuContext) {
        let force = self.landed || self.paused;
        self.landed = false;
        let tick = self.run.tick();
        if let Some(c) = self.compare.as_mut()
            && self.seek.is_none()
        {
            let t = std::time::Instant::now();
            let n = c.maybe_sample(ctx, self.run.backend(), tick, force);
            if n > 0 {
                self.sync.calls += n;
                self.sync.ms += t.elapsed().as_secs_f64() * 1e3;
                self.sync.readback_bytes += n * cosmos_reference::profile::COUNTERS as u64 * 4;
            }
        }
    }

    /// Bytes uploaded to every ring (primary and twins) this clock has
    /// driven, including rings since replaced: initial states and ephemeris
    /// windows. Monotonic across backward-seek rebuilds.
    pub fn upload_bytes(&self) -> u64 {
        self.retired_upload_bytes
            + self.sim().upload_bytes
            + self.compare.as_ref().map_or(0, |c| c.upload_bytes())
    }

    /// EXP-047 O6: the bytes every ring this clock has driven should have
    /// uploaded by the analytic model (`expected_upload_bytes`), monotonic
    /// like [`Clock::upload_bytes`].
    pub fn analytic_upload_bytes(&self) -> u64 {
        self.retired_analytic_upload_bytes
            + self.run.backend().analytic_upload_bytes
            + self
                .compare
                .as_ref()
                .map_or(0, |c| c.analytic_upload_bytes())
    }

    /// GPU dispatches issued to every ring this clock has driven,
    /// monotonic like [`Clock::upload_bytes`].
    pub fn dispatches(&self) -> u64 {
        self.retired_dispatches
            + self.sim().dispatches
            + self.compare.as_ref().map_or(0, |c| c.dispatches())
    }

    /// Count the current rings' totals as retired before they are replaced
    /// (`twins`: the comparison's rings are replaced too).
    fn retire_rings(&mut self, twins: bool) {
        self.retired_upload_bytes += self.sim().upload_bytes;
        self.retired_dispatches += self.sim().dispatches;
        self.retired_analytic_upload_bytes += self.run.backend().analytic_upload_bytes;
        if twins && let Some(c) = self.compare.as_ref() {
            self.retired_upload_bytes += c.upload_bytes();
            self.retired_dispatches += c.dispatches();
            self.retired_analytic_upload_bytes += c.analytic_upload_bytes();
        }
    }

    /// C: invalidate every ring's keyframes and share the byte cap among
    /// the rings now open (after a comparison opens or closes).
    pub fn set_keyframe_caps(&mut self) {
        let rings = 1 + self
            .compare
            .as_ref()
            .map_or(0, |c| 1 + c.unedited.is_some() as u64);
        let cap = cosmos_gpu::ring_session::KF_CAP_BYTES / rings;
        let mut all: Vec<&mut Session<GpuRing>> = vec![&mut self.run];
        if let Some(c) = self.compare.as_mut() {
            all.extend(c.runs_mut());
        }
        for s in all {
            if let Some(k) = s.playback_backend_mut().and_then(|r| r.keyframes.as_mut()) {
                k.invalidate();
                k.set_cap(cap);
            }
        }
    }

    fn all_runs_mut(&mut self) -> Vec<&mut Session<GpuRing>> {
        let mut all: Vec<&mut Session<GpuRing>> = vec![&mut self.run];
        if let Some(c) = self.compare.as_mut() {
            all.extend(c.runs_mut());
        }
        all
    }

    /// C: drop every ring's keyframes except tick 0 (seek-cold workload).
    pub fn invalidate_keyframes(&mut self) {
        for s in self.all_runs_mut() {
            if let Some(k) = s.playback_backend_mut().and_then(|r| r.keyframes.as_mut()) {
                k.invalidate();
            }
        }
    }

    /// C: cap every ring's cache at tick 0 plus `n` keyframes (seek-evict).
    pub fn cap_keyframes_per_ring(&mut self, n: u64) {
        for s in self.all_runs_mut() {
            if let Some(r) = s.playback_backend_mut() {
                let each = r.sim.snapshot_bytes();
                if let Some(k) = r.keyframes.as_mut() {
                    k.set_cap(each * (1 + n));
                }
            }
        }
    }

    /// C keyframe counters summed over the rings, and device bytes held by
    /// tick-0 snapshots and keyframes (B, C), for the trial record.
    pub fn keyframe_report(&self) -> (Option<cosmos_gpu::ring_session::KeyframeStats>, u64) {
        let mut runs: Vec<&Session<GpuRing>> = vec![&self.run];
        if let Some(c) = self.compare.as_ref() {
            runs.push(&c.control);
            if let Some(u) = c.unedited.as_ref() {
                runs.push(u);
            }
        }
        let mut sum: Option<cosmos_gpu::ring_session::KeyframeStats> = None;
        let mut bytes = 0;
        for s in runs {
            let r = s.backend();
            bytes += r.snapshot_bytes();
            if let Some(k) = r.keyframes.as_ref() {
                let t = sum.get_or_insert_with(Default::default);
                t.captures += k.stats.captures;
                t.restores += k.stats.restores;
                t.checks += k.stats.checks;
                t.check_failures += k.stats.check_failures;
                t.evictions += k.stats.evictions;
                t.invalidations += k.stats.invalidations;
                t.bytes += k.stats.bytes;
                t.peak_bytes += k.stats.peak_bytes;
                bytes += k.stats.bytes.saturating_sub(r.sim.snapshot_bytes());
            }
        }
        (sum, bytes)
    }

    /// Count the comparison's rings as retired before it is closed or
    /// replaced.
    pub fn retire_compare(&mut self) {
        if let Some(c) = self.compare.as_ref() {
            self.retired_upload_bytes += c.upload_bytes();
            self.retired_dispatches += c.dispatches();
            self.retired_analytic_upload_bytes += c.analytic_upload_bytes();
        }
    }

    /// The labelled report of this run (package F): `numbers` as the HUD
    /// shows them, the comparison's latest profiles, run identity and the
    /// model's limits. Needs a recorded or replayed run.
    pub fn report(
        &self,
        numbers: Vec<cosmos_gpu::report::Number>,
        machine: String,
    ) -> Result<cosmos_gpu::report::Report, String> {
        use cosmos_gpu::report::{Report, profile_out};
        let replay = match self.run.player() {
            Some(p) => (**p.replay()).clone(),
            None => self.run.replay().map_err(|e| e.to_string())?,
        };
        let tl = Timeline::new(&replay);
        let profiles = self
            .compare
            .as_ref()
            .and_then(|c| c.samples.as_ref())
            .map(|s| {
                vec![profile_out(
                    replay.header(),
                    tl.epoch_at(s.tick),
                    s.tick,
                    &s.primary.hist,
                    &s.control.hist,
                    s.unedited.as_ref().map(|u| &u.hist),
                )]
            })
            .unwrap_or_default();
        let source = self
            .source
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "live run in cosmos-viewer".into());
        let mut r = Report::new(
            "cosmos-viewer",
            &replay,
            &source,
            machine,
            self.run.tick(),
            numbers,
            profiles,
        );
        r.status = self
            .limit_reached
            .map(|limit| limit_message(limit, self.run.mode()));
        Ok(r)
    }

    /// Write [`Clock::report`] as JSON to `path`.
    pub fn export_report(
        &self,
        path: &Path,
        numbers: Vec<cosmos_gpu::report::Number>,
        machine: String,
    ) -> Result<String, String> {
        let r = self.report(numbers, machine)?;
        let json = serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?;
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        }
        std::fs::write(path, json).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        Ok(format!(
            "report: {} numbers, {} profile(s) at tick {} in {}",
            r.numbers.len(),
            r.profiles.len(),
            r.tick,
            path.display()
        ))
    }

    /// Stop a running seek where it is. Every seek frame ends on a recorded
    /// boundary with that boundary's edits applied (and twins in lockstep),
    /// so the state shown is exactly linear playback to this tick. The run
    /// stays paused there. Returns the tick, or `None` if no seek runs.
    pub fn cancel_seek(&mut self) -> Option<u64> {
        let s = self.seek.take()?;
        let tick = self.run.tick();
        self.last_landing = Some(Landing {
            requested: s.landing.requested,
            tick,
        });
        self.last_seek_cancelled = true;
        self.paused = true;
        self.landed = true;
        self.seek_report = Some(format!(
            "seek to tick {} cancelled at {} after {:.0} ms over {} frames ({} steps, {} tracers)",
            s.landing.requested,
            tick,
            s.started.elapsed().as_secs_f64() * 1e3,
            s.frames,
            s.steps,
            self.n
        ));
        Some(tick)
    }

    /// True while a seek runs. A seek is not cancellable: it always lands
    /// on a recorded boundary, so no partial state is ever shown.
    pub fn seeking(&self) -> bool {
        self.seek.is_some()
    }

    /// Run this frame's physics with `budget` steps: one recorded batch in a
    /// live run, or the edits and whole recorded batches a replay can
    /// afford. Returns the steps completed.
    pub fn step(&mut self, budget: u64) -> u64 {
        if let Some(s) = self.seek.as_mut() {
            s.frames += 1;
            let s = *s;
            let target = s.landing.tick;
            let b = self.seek_budget();
            let result =
                self.run
                    .seek_toward_capped(target, b.max_work, b.batch_cost, b.max_batches);
            if let Some(c) = self.compare.as_mut() {
                c.seek_toward(target, b);
                c.check_lockstep(self.run.tick());
            }
            if cosmos_gpu::ring_session::default_candidates().keyframes && result.is_ok() {
                let mut rings: Vec<&mut Session<GpuRing>> = vec![&mut self.run];
                if let Some(c) = self.compare.as_mut() {
                    rings.extend(c.runs_mut());
                }
                cosmos_gpu::ring_session::capture_keyframes(&mut rings);
            }
            let steps = match result {
                Ok(f) => f.steps,
                Err(e) => {
                    self.error = Some(e.to_string());
                    self.seek = None;
                    return 0;
                }
            };
            if let Some(live) = self.seek.as_mut() {
                live.steps += steps;
            }
            if self.run.seek_done(target) {
                debug_assert_eq!(self.run.tick(), target);
                let s = self.seek.take().expect("seeking");
                self.seek_report = Some(format!(
                    "seek to tick {} landed at {} in {:.0} ms over {} frames ({} steps{}, {} tracers)",
                    s.landing.requested,
                    s.landing.tick,
                    s.started.elapsed().as_secs_f64() * 1e3,
                    s.frames,
                    s.steps,
                    if s.restarted {
                        ", replayed from the fixture"
                    } else {
                        ""
                    },
                    self.n
                ));
                self.last_landing = Some(s.landing);
                self.paused = !s.resume;
                self.landed = true;
                self.slow.reset(&self.run.backend().sim);
                self.back_at_the_end();
                let owed = self.owed_there.take();
                if let Some(owed) = owed.filter(|_| self.run.mode() == Mode::Recording) {
                    self.owed = owed.clamp(0.0, 0.999 * self.dt());
                }
            }
            return steps;
        }
        let result = self.run.frame(budget);
        self.back_at_the_end();
        if result.is_ok()
            && let Some(c) = self.compare.as_mut()
        {
            c.frame(budget);
            c.check_lockstep(self.run.tick());
        }
        if let Some(tl) = self.timeline.as_mut() {
            tl.follow(self.run.events());
        }
        match result {
            Ok(f) => f.steps,
            Err(e) => {
                self.error = Some(e.to_string());
                0
            }
        }
    }

    /// Display-only time past the present step.
    pub fn tau(&self) -> f64 {
        self.tau_after(0)
    }

    /// Bring the speed to the one that runs of this preset start with, by and by.
    pub fn ease_to_usual_speed(&mut self) {
        self.easing = Some(Easing {
            from: self.speed,
            to: PRESETS[self.preset].speed,
            seconds: 0.0,
            set: self.speed,
        });
    }

    /// The speed, or the one it is on its way to.
    pub fn speed_to_be(&self) -> f64 {
        let on = self.easing.filter(|e| e.goes_on(self.speed));
        on.map_or(self.speed, |e| e.to)
    }

    /// A frame of `real` seconds on the way there.
    fn ease(&mut self, real: f64) {
        self.easing.take_if(|e| !e.goes_on(self.speed));
        let Some(e) = self.easing.as_mut() else {
            return;
        };
        e.seconds += real.min(0.25);
        let x = (e.seconds / EASE).min(1.0);
        e.set = e.from * (e.to / e.from).powf(x * x * (3.0 - 2.0 * x));
        self.speed = e.set;
        self.easing.take_if(|e| e.seconds >= EASE);
    }

    /// The most steps to draw past the present one. Where a splash goes is worked out
    /// for the coming step only, so without the copy that goes ahead that is as far.
    pub fn most_ahead(&self) -> f64 {
        match self.sim().splashes() && !self.sim().may_go_ahead() {
            true => 0.999,
            false => MOST_AHEAD,
        }
    }

    /// Before every frame, once [`Clock::plan`] has given its `budget`: let a replay
    /// that waits for a recorded batch of several steps be drawn on a copy of the
    /// ring that goes ahead, or give that copy up. The frame before took `real`
    /// seconds. Another ring may be `loading`: then the room is for that one.
    pub fn look_ahead(&mut self, ctx: &GpuContext, budget: u64, real: f64, loading: bool) {
        self.asked += real;
        self.unneeded += real;
        let sim = self.sim();
        let there = sim.has_gone_ahead();
        // Whole steps past the present one.
        let carried = self.run.player().and_then(|p| p.carried(budget));
        let past = self.seek.is_none() && carried.is_some_and(|steps| steps > 0);
        let slow = self.step_s >= AHEAD_STEP[(self.n <= LARGE_RING) as usize];
        if past && (slow || there && sim.may_go_ahead()) {
            if !there {
                self.go_ahead(ctx, loading);
            }
            self.unneeded = 0.0;
            return;
        }
        if !slow {
            sim.go_ahead(false);
        }
        // Whoever is loading counts on what this ring held when that began.
        if self.unneeded > KEEP_AHEAD && sim.ahead_held() > 0 && !loading {
            sim.drop_ahead(&ctx.client);
        }
    }

    /// Draw on that copy from here on if there is room for one.
    fn go_ahead(&mut self, ctx: &GpuContext, loading: bool) {
        // One from before the ring stopped the spray, or before a moon was moved, is of
        // no use any more.
        if self.sim().ahead_held() > 0 {
            self.sim().drop_ahead(&ctx.client);
            self.asked = f64::INFINITY;
        }
        // Asking makes the library give back what it keeps for later.
        if loading || self.asked < ASK_AGAIN {
            return self.sim().go_ahead(false);
        }
        self.asked = 0.0;
        self.sim().go_ahead(self.has_room_ahead(ctx));
    }

    fn has_room_ahead(&self, ctx: &GpuContext) -> bool {
        let sim = self.sim();
        if !sim.is_compact() || sim.has_gone_ahead() {
            return true;
        }
        let _ = ctx.client.memory_cleanup();
        let need = sim.ahead_bytes() + AHEAD_SPARE;
        ctx.free_memory(need).is_none_or(|free| free >= need)
    }

    /// For a clip, whose pictures may lie anywhere between two recorded steps: draw
    /// all of it the exact way, and on that copy if there is room for one. Before
    /// anything else is decided about the clip.
    pub fn draw_for_clip(&mut self, ctx: &GpuContext) {
        self.sim().draw_finely(true);
        self.sim().go_ahead(self.has_room_ahead(ctx));
    }

    /// What [`Clock::tau`] will be once [`Clock::step`] has had this budget.
    /// Live it is under one step. A replay waits for whole recorded batches, so
    /// there it may be several.
    pub fn tau_after(&self, budget: u64) -> f64 {
        let dt = self.dt();
        let part = self.owed.clamp(0.0, dt * 0.999);
        let most = self.most_ahead();
        match self.run.player() {
            Some(_) if self.seek.is_some() => 0.0,
            Some(p) => p
                .carried(budget)
                .map_or(0.0, |steps| (steps as f64 * dt + part).min(most * dt)),
            None => part,
        }
    }

    pub fn moon_periods_elapsed(&self) -> f64 {
        self.sim().time() / moon_period()
    }
}

/// The viewer's simulation-limit message (EXP-050).
pub fn limit_message(limit: u64, mode: Mode) -> String {
    let what = match mode {
        Mode::Recording => "Save it, or go back in it.",
        Mode::Playback | Mode::LookingBack => "Seek or rewind within it.",
        Mode::Unrecorded(_) => "It is not recorded, so it cannot be saved or rewound.",
    };
    format!(
        "Simulation limit: tick {limit} is the last tick the GPU step clock supports \
         (EXP-048, about 1.1e8 moon periods). This run is intact. {what}"
    )
}

/// Body of the on-screen limit notification (EXP-050 addendum 1): short,
/// and only actions this kind of session has.
pub fn limit_notice(limit: u64, mode: Mode) -> String {
    let what = match mode {
        Mode::Recording => {
            "The run is paused and intact. Save it to keep it, or go back on the \
             timeline. Reset simulation starts a new run."
        }
        Mode::Unrecorded(_) => {
            "The run is paused and intact, and you can still inspect it. It is not \
             recorded, so it cannot be saved or rewound. Reset simulation starts a new run."
        }
        Mode::Playback | Mode::LookingBack => {
            "The run is paused and intact. Rewind or seek on the timeline."
        }
    };
    format!("Step {limit} is the last step this version supports. {what}")
}

/// Write `bytes` as a whole file or not at all ([`write_whole`]), in a folder that is
/// made if it is missing.
pub fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    write_whole(path, |file| file.write_all(bytes))
}

/// Write the file at `path` beside it first, so that it is whole or not there. If
/// that fails, as on a full disk, nothing is left behind.
fn write_whole(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> Result<(), String> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".partial");
    let tmp = PathBuf::from(tmp);
    let written = File::create(&tmp).and_then(|mut file| write(&mut file));
    let done = match written {
        Ok(()) => std::fs::rename(&tmp, path)
            .map_err(|e| format!("cannot replace {}: {e}", path.display())),
        Err(e) => Err(format!("cannot write {}: {e}", tmp.display())),
    };
    done.inspect_err(|_| _ = std::fs::remove_file(&tmp))
}

/// `path`, or if that file exists the first of `path-2`, `path-3`, … that does
/// not, so that saving never replaces an earlier run.
pub fn unused_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    // Saving again as "run-2" gives "run-3", not "run-2-2".
    let (base, from) = stem
        .rsplit_once('-')
        .and_then(|(b, k)| Some((b, k.parse::<u32>().ok()?.checked_add(1)?)))
        .unwrap_or((&stem, 2));
    (from..)
        .map(|k| {
            let mut name = format!("{base}-{k}");
            if let Some(e) = path.extension() {
                name = format!("{name}.{}", e.to_string_lossy());
            }
            path.with_file_name(name)
        })
        .find(|p| !p.exists())
        .expect("an unused name")
}

pub(crate) fn build_for_record(
    ctx: &GpuContext,
    r: &cosmos_core::replay::Replay,
    sc: cosmos_core::scenario::Scenario,
) -> Result<GpuRing, GpuRingError> {
    cosmos_reference::replay::preflight(r, &sc).map_err(GpuRingError)?;
    GpuRing::for_record(ctx, r.header(), &sc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_core::Vec3;

    /// Cargo builds this again after every commit, so the revision is never an
    /// old one. (Outside a repository there is nothing to compare with.)
    #[test]
    fn the_revision_is_that_of_the_source() {
        let git = std::process::Command::new("git")
            .args(["describe", "--always", "--abbrev=12"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output();
        let now = git.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
        if let Ok(now) = now
            && REVISION != "unknown"
        {
            assert_eq!(REVISION.trim_end_matches("-dirty"), now);
            let (commit, dirty) = built_from();
            assert!(commit.len() >= 40 && dirty == (REVISION != now), "{commit}");
        }
    }

    #[test]
    fn a_run_from_elsewhere_may_not_play_back_exactly() {
        let here = Receipt {
            revision: "0123456789ab (cosmos-viewer)".into(),
            backend: "Card A (Vulkan)".into(),
            driver: "Maker 1.0".into(),
        };
        assert_eq!(may_differ(&here, &here), None);
        let says = |made: &Receipt, here: &Receipt, what: &str| {
            let text = may_differ(made, here).unwrap();
            assert!(text.contains(&format!("with {what}. ")), "{text}");
        };
        let mut made = here.clone();
        made.driver = "Maker 1.1".into();
        says(&made, &here, "a different driver");
        made.backend = "Card B (Vulkan)".into();
        says(
            &made,
            &here,
            "a different graphics card, a different driver",
        );
        // What v0.1.0 wrote.
        made.revision = "unknown (cosmos-viewer)".into();
        says(
            &made,
            &here,
            "a different build, a different graphics card, a different driver",
        );
        // The same name, but not surely the same program.
        for name in ["unknown", "0123456789ab-dirty"] {
            let vague = Receipt {
                revision: format!("{name} (cosmos-viewer)"),
                ..here.clone()
            };
            says(&vague, &vague, "an unidentified build");
        }
    }

    /// The warning comes with the opened file, is kept when it starts again,
    /// and does not stop the replay.
    #[test]
    fn a_file_from_elsewhere_opens_with_a_warning() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let path = std::env::temp_dir().join(format!("cosmos-elsewhere-{}", std::process::id()));
        let mut live = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        live.run.frame(3).unwrap();
        let run = live.run.replay().unwrap();
        for driver in [receipt(gpu).driver, "another".into()] {
            let other = driver == "another";
            let by = Receipt {
                driver,
                ..receipt(gpu)
            };
            let file = Replay::new(*run.header(), run.events().to_vec(), by).unwrap();
            std::fs::write(&path, file.encode()).unwrap();
            let mut clock = Clock::open(gpu, &path).unwrap();
            let warned = |c: &Clock| c.may_differ.as_ref().is_some_and(|t| t.contains("driver"));
            assert_eq!(warned(&clock), other, "{:?}", clock.may_differ);
            clock.run.frame(3).unwrap();
            assert_eq!(clock.run.tick(), 3);
            let again = clock.restart_replay(gpu).unwrap().unwrap();
            assert_eq!(again.may_differ, clock.may_differ);
        }
        std::fs::remove_file(&path).unwrap();
        assert_eq!(live.may_differ, None);
    }

    /// A file with solid moons from a preview is refused by name, and neither the
    /// file nor the run on screen is touched.
    #[test]
    fn a_solid_run_from_a_preview_is_refused() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let path = std::env::temp_dir().join(format!("cosmos-preview-{}", std::process::id()));
        let mut live = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        assert!(live.want_solid(gpu, true));
        live.run
            .throw_moon_of(0, [0.95, 0.0], [-0.28, 0.0])
            .unwrap();
        live.run.frame(3).unwrap();
        live.save(&path).unwrap();
        // Previews wrote the same, but as method 2 of format 4.
        let mut file = std::fs::read(&path).unwrap();
        let name = u32::from_le_bytes(file[20..24].try_into().unwrap()) as usize;
        let method = 24 + name + 4 + 8 + 8 + 3 * 8 + 8;
        assert_eq!((file[8], file[method]), (5, 4));
        (file[8], file[method]) = (4, 2);
        let end = file.len() - 8;
        let mut sum = cosmos_core::hash::StableHasher::default();
        sum.bytes(&file[..end]);
        file[end..].copy_from_slice(&sum.finish().to_le_bytes());
        std::fs::write(&path, &file).unwrap();
        let no = Clock::open(gpu, &path).err().unwrap();
        assert!(
            no.contains("a preview of this program made this run"),
            "{no}"
        );
        assert!(std::fs::read(&path).unwrap() == file);
        std::fs::remove_file(&path).unwrap();
        live.run.frame(1).unwrap();
        assert_eq!((live.run.tick(), live.error), (4, None));
    }

    #[test]
    fn a_long_seek_says_how_far_it_is() {
        let landing = Landing {
            requested: 505,
            tick: 500,
        };
        let seek = Seek {
            landing,
            resume: false,
            restarted: false,
            started: std::time::Instant::now(),
            frames: 0,
            steps: 0,
            from: 100,
        };
        assert_eq!(seek.progress(300, 0.4), None, "over before it can be read");
        let text = |tick, seconds| seek.progress(tick, seconds).unwrap();
        assert_eq!(text(100, 9.0), "Going to step 500: 0%. Esc stops here.");
        let half = "Going to step 500: 50%, about 6 s left. Esc stops here.";
        assert_eq!(text(300, 6.0), half);
        assert!(text(500, 12.0).contains("100%, about 0 s left"));
    }

    #[test]
    fn scripted_moon_changes_parse() {
        let pos = [0.7, -0.1];
        let add = |push| {
            Some(MoonChange::Add {
                mass: 1e-5,
                pos,
                push,
            })
        };
        assert_eq!(MoonChange::parse("add,1e-5,0.7,-0.1"), add([0.0; 2]));
        assert_eq!(
            MoonChange::parse("add,1e-5,0.7,-0.1,0.1,0.2"),
            add([0.1, 0.2])
        );
        let mass = 3e-5;
        assert_eq!(
            MoonChange::parse("mass,2,3e-5"),
            Some(MoonChange::Mass { id: 2, mass })
        );
        assert_eq!(
            MoonChange::parse("remove,2"),
            Some(MoonChange::Remove { id: 2 })
        );
        for bad in ["add", "add,1", "throw,1,2", "remove,x", "sink,1", ""] {
            assert_eq!(MoonChange::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn another_moon_goes_where_there_is_room() {
        let mut moons = vec![Moon::circular(0, 1e-5, Vec3::new(1.0, 0.0, 0.0), 1.0)];
        for id in 1..8 {
            let [x, y] = free_place(&moons);
            let r = x.hypot(y);
            assert!((0.499..0.901).contains(&r));
            let near = moons.iter().map(|m| (m.r.norm() - r).abs());
            assert!(near.fold(9.0, f64::min) > 0.04, "{id}: {r}");
            moons.push(Moon::circular(id, 1e-5, Vec3::new(x, y, 0.0), 1.0));
        }
    }

    /// The ring stood for 16 s: seven moons waited, and it for the kernels of all of them.
    #[test]
    fn a_moon_without_kernels_waits_and_the_ring_goes_on() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        assert!(c.want_solid(gpu, true));
        (c.speed, c.slow.on) = (40.0, false);
        for k in 0..9 {
            let turn = k as f64 * 0.7;
            let pos = [0.6 * turn.cos(), 0.6 * turn.sin()];
            let push = [-1.2 * turn.sin(), 1.2 * turn.cos()];
            let mass = 1e-9;
            c.pending_moons.push(MoonChange::Add { mass, pos, push });
        }
        // The ring's own moon is the first.
        for room in [1, 3, 4, 7] {
            c.room_for = room;
            let before = c.run.tick();
            for frame in 0.. {
                let steps = c.plan(0.1).min(before + 6 - c.run.tick());
                assert!(frame < 1000 && c.error.is_none(), "{:?}", c.error);
                c.run.frame(steps).unwrap();
                if c.run.tick() == before + 6 {
                    break;
                }
            }
            assert_eq!(c.moon_count(), room);
            assert_eq!(c.pending_moons.len(), 10 - room);
            assert!(c.waits > 0.05);
            // They come in the order in which they were let go.
            let next = &c.pending_moons[0];
            let turn = (room - 1) as f64 * 0.7;
            assert!(matches!(next, MoonChange::Add { pos, .. } if pos[0] == 0.6 * turn.cos()));
        }
        // One too many does not wait for ever.
        c.room_for = MAX_MOONS;
        c.plan(1.0);
        assert_eq!((c.moon_count(), c.pending_moons.len()), (MAX_MOONS, 0));
        assert!(c.error.is_some() && c.waits == 0.0);
    }

    /// The throw of a preset comes at the same step at any speed, and changing
    /// a moon first cancels it.
    #[test]
    fn a_preset_throws_its_moon_once() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let preset = PRESETS.iter().position(|p| p.throw.is_some()).unwrap();
        let at = PRESETS[preset].throw.unwrap().tick;
        let mut ends = Vec::new();
        for (speed, touch) in [(3.0, false), (40.0, false), (40.0, true)] {
            let mut c = Clock::new(gpu, 256, 7, None, None, preset).unwrap();
            c.speed = speed;
            if touch {
                c.pending_gm = Some(2e-5);
            }
            while c.run.tick() < at + 200 {
                let steps = c.plan(0.1).min(at + 200 - c.run.tick());
                c.run.frame(steps).unwrap();
                assert!(c.error.is_none(), "{:?}", c.error);
            }
            let m = c.sim().moons().unwrap().list[1];
            assert_eq!(m.orbit(1.0).unwrap().1 > 0.2, !touch);
            ends.push(m);
        }
        assert_eq!(ends[0], ends[1]);
    }

    /// A solid moon thrown into the ring crosses it in slow motion, the second
    /// time less slowly, and after that at full speed. Not at all if the user
    /// turned that off or the moons are not solid.
    #[test]
    fn a_thrown_solid_moon_brings_slow_motion_twice() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let run = |slow: bool, solid: bool| {
            let mut c = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
            c.slow.on = slow;
            assert!(c.want_solid(gpu, solid));
            c.speed = 0.5;
            c.pending_moons = vec![MoonChange::Throw {
                id: 0,
                pos: [0.95, 0.0],
                push: [-0.28, 0.0],
            }];
            // Frames with the moon over the ring, for each time it goes through.
            let mut passes: Vec<u32> = Vec::new();
            let mut over = false;
            for _ in 0..2400 {
                let budget = c.plan(1.0 / 60.0);
                c.step(budget);
                assert!(c.error.is_none(), "{:?}", c.error);
                let r = c.sim().shown_moons(c.tau())[0].r.norm();
                let now = r < 0.86;
                if now && !over {
                    passes.push(0);
                }
                over = now;
                *passes.last_mut().unwrap_or(&mut 0) += now as u32;
            }
            // The last pass may not be over.
            passes.pop();
            passes
        };
        let (slow, fast, never) = (run(true, true), run(false, true), run(true, false));
        println!("frames in each pass: {slow:?} with slow motion, {fast:?} without");
        let usual = fast[2];
        assert!(slow[0] > 3 * usual && slow[1] > 3 * usual / 2 && slow[1] < slow[0]);
        assert!(slow[2..].iter().all(|&n| n < usual + usual / 4), "{slow:?}");
        assert_eq!(never[..2], fast[..2]);
    }

    /// A ring is drawn with every particle on its way through the step while a step
    /// lasts two frames or more at 60 a second, however long frames take, and a small
    /// one with solid moons always. The quick way starts only where a step ends.
    #[test]
    fn a_ring_is_drawn_finely_while_steps_last_long_enough() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        for (n, solid) in [(4096, false), (4096, true), (LARGE_RING + 1, true)] {
            let mut c = Clock::new(gpu, n, 7, None, None, 0).unwrap();
            c.slow.on = false;
            assert!(c.want_solid(gpu, solid));
            let (id, pos, push) = (0, [0.95, 0.0], [-0.28, 0.0]);
            c.pending_moons.push(MoonChange::Throw { id, pos, push });
            // A period takes about 39 steps. At 0.9 both will do.
            let all = [(0.03, true), (0.9, true), (2.0, false), (0.9, false)];
            for (speed, fine) in all.into_iter().chain([(0.5, true), (0.03, true)]) {
                c.speed = speed;
                for frame in 0..60 {
                    let was = c.sim().draws_finely();
                    let real = [1.0 / 60.0, 1.0 / 360.0][frame % 2];
                    let budget = c.plan(real);
                    let now = c.sim().draws_finely();
                    let steps = c.step(budget);
                    assert!(c.error.is_none(), "{:?}", c.error);
                    let to_quick = was && !now;
                    assert!(!to_quick || steps > 0 || c.run.tick() == 0, "{frame}");
                }
                let want = fine || solid && n <= LARGE_RING;
                assert_eq!(c.sim().draws_finely(), want, "{n} at {speed}");
            }
        }
    }

    /// What a frame takes on a card, in ms: the rest of the picture, placing the
    /// particles in the quick way and in the exact one, and a step.
    struct Card {
        rest: f64,
        place: [f64; 2],
        step: f64,
    }

    /// Play for `seconds` on `card`. Returns how long the exact way was on, and how
    /// often that changed.
    fn play_on(c: &mut Clock, card: &Card, seconds: f64) -> (f64, u32) {
        let (mut time, mut on, mut changes, mut ms) = (0.0, 0.0, 0, 16.0);
        while time < seconds {
            let was = c.sim().draws_finely();
            let budget = c.plan(ms * 1e-3);
            let steps = c.step(budget);
            assert!(c.error.is_none(), "{:?}", c.error);
            let exact = c.sim().draws_finely();
            changes += (was != exact) as u32;
            // As the window does: while a step draws, or the other way is shown.
            let place = card.place[exact as usize];
            ms = card.rest + place + steps as f64 * card.step;
            c.way.rest_took(card.rest);
            if steps == 0 {
                c.way.timed(exact, place);
            }
            if c.way.tries() {
                c.way.timed(true, card.place[1]);
                ms += card.place[1];
            }
            time += ms * 1e-3;
            on += if exact { ms * 1e-3 } else { 0.0 };
        }
        (on, changes)
    }

    /// Where the card is the limit, frames take longer in the exact way. That alone
    /// must not call for the other one, at any speed: each change shows.
    #[test]
    fn the_two_ways_do_not_take_turns() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        // Eight moons in 50 million (research/notes/slow-motion.md), and a card that
        // is half as fast.
        for slower in [1.0, 2.0] {
            let card = Card {
                rest: 1.0 * slower,
                place: [6.6 * slower, 11.3 * slower],
                step: 7.6 * slower,
            };
            for speed in (0..16).map(|k| 0.2 + 0.1 * k as f64) {
                let mut c = Clock::new(gpu, LARGE_RING + 1, 7, None, None, 0).unwrap();
                (c.slow.on, c.speed) = (false, speed);
                let (_, changes) = play_on(&mut c, &card, 6.0);
                assert!(changes <= 2, "{changes} changes at {speed} on {slower}");
            }
        }
    }

    /// If the exact way does not fit into a frame, a small ring is drawn the quick way
    /// as well, at every speed. It comes back when there is time for it.
    #[test]
    fn a_slow_card_gets_the_quick_way() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        for solid in [false, true] {
            let slow = Card {
                rest: 14.0,
                place: [if solid { 4.0 } else { 0.0 }, 24.0],
                step: 3.0,
            };
            let mut c = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
            c.slow.on = false;
            assert!(c.want_solid(gpu, solid));
            let (id, pos, push) = (0, [0.95, 0.0], [-0.28, 0.0]);
            c.pending_moons.push(MoonChange::Throw { id, pos, push });
            for speed in [0.1, 0.03, 0.5, 4.0] {
                c.speed = speed;
                let (on, changes) = play_on(&mut c, &slow, 5.0);
                let most = if speed == 0.1 { 0.6 } else { 0.0 };
                assert!(on <= most, "{on} seconds in long frames at {speed}");
                assert!(changes <= 2);
            }
            c.speed = 0.1;
            let place = [slow.place[0] / 10.0, 2.4];
            let fast = Card {
                rest: 2.0,
                place,
                step: 0.3,
            };
            let (on, changes) = play_on(&mut c, &fast, 130.0);
            assert!(on > 50.0 && changes == 1, "{on} seconds, {changes} changes");
        }
    }

    /// A run of a large ring with a solid moon that is thrown into it, recorded in
    /// batches of `batch` steps, from its file.
    fn in_batches(gpu: &GpuContext, batch: u64, solid: bool) -> Clock {
        let mut c = Clock::new(gpu, LARGE_RING + 1, 7, None, None, 0).unwrap();
        assert!(c.want_solid(gpu, solid));
        let (id, pos, push) = (0, [0.95, 0.0], [-0.28, 0.0]);
        c.pending_moons.push(MoonChange::Throw { id, pos, push });
        c.plan(0.0);
        (0..12).for_each(|_| assert_eq!(c.run.frame(batch).unwrap().steps, batch));
        let name = format!("cosmos-batches-{}-{batch}", std::process::id());
        let path = std::env::temp_dir().join(name);
        c.save(&path).unwrap();
        drop(c);
        let again = Clock::open(gpu, &path).unwrap();
        std::fs::remove_file(&path).unwrap();
        again
    }

    /// A frame as the window has it.
    fn frame(c: &mut Clock, gpu: &GpuContext, loading: bool) -> f64 {
        let real = 1.0 / 60.0;
        let budget = c.plan(real);
        c.look_ahead(gpu, budget, real, loading);
        c.step(budget);
        assert!(c.error.is_none(), "{:?}", c.error);
        let mut m = [0.0f32; 16];
        (m[0], m[5], m[15]) = (0.9, 0.9, 1.0);
        let view = cosmos_gpu::compact::View {
            view_proj: m,
            eye: [0.0, 0.0, 50.0],
            planet_radius: 0.3,
            moon_radius: 0.02,
            tau: c.tau(),
            size: (320, 240),
            radial: false,
            gain: 10.0,
        };
        c.sim().image(&gpu.client, view).expect("a large ring");
        c.run.tick() as f64 + c.tau() / c.dt()
    }

    /// A replay that is slowed down in the middle of a recorded batch goes on in the
    /// exact way in the next frame, not after the batch, and time in it never stands
    /// still or jumps. Fast again, it stays on the copy until the batch is over.
    #[test]
    fn a_replay_slowed_down_glides_at_once() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        for solid in [true, false] {
            let mut c = in_batches(gpu, 9, solid);
            (c.slow.on, c.speed) = (false, 2.0);
            // Some way into the second batch.
            while c.run.tick() < 9 || c.run.player().unwrap().carried(0).unwrap() < 2 {
                frame(&mut c, gpu, false);
            }
            assert!(!c.sim().draws_finely() && !c.sim().has_gone_ahead());
            assert_eq!(c.run.tick(), 9);
            c.speed = 0.1;
            let mut last = frame(&mut c, gpu, false);
            assert!(c.sim().draws_finely() && c.sim().has_gone_ahead());
            assert!(last > 11.0 && c.run.tick() == 9, "{last}");
            let each = c.speed * moon_period() / 60.0 / c.dt();
            for k in 0..240 {
                if k == 200 {
                    // As far as that may be past the present step.
                    c.speed = 0.5;
                }
                let now = frame(&mut c, gpu, false);
                let went = now - last;
                let most = if k < 200 { each } else { 5.0 * each };
                assert!(went > 0.5 * most && went < 1.5 * most, "{k}: {went} steps");
                assert!(c.sim().draws_finely(), "{k}");
                last = now;
            }
        }
    }

    /// The copy that goes ahead is not made while another ring is loading, counts as
    /// memory that this one holds, and is given back when it has not been needed for a
    /// while.
    #[test]
    fn the_copy_that_goes_ahead_leaves_room_for_others() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let reserved = || {
            let all = gpu.client.memory_report(cubecl::MemoryScope::Device);
            all.usage().bytes_reserved
        };
        let mut c = in_batches(gpu, 9, true);
        (c.slow.on, c.speed) = (false, 0.1);
        let without = c.held();
        for _ in 0..90 {
            frame(&mut c, gpu, true);
            assert!(!c.sim().has_gone_ahead() && !c.sim().may_go_ahead());
            // Without it a solid moon waits for the end of the batch.
            assert!(c.tau() < c.dt());
        }
        assert_eq!(c.held(), without);
        for _ in 0..90 {
            frame(&mut c, gpu, false);
        }
        assert!(c.sim().has_gone_ahead());
        let each = (c.held() - without) / c.n as u64;
        assert!((24..40).contains(&each), "{each} bytes a particle");
        let with = reserved();
        // Not needed at this speed.
        c.speed = 8.0;
        for _ in 0..13 {
            frame(&mut c, gpu, false);
        }
        c.paused = true;
        for _ in 0..620 {
            frame(&mut c, gpu, true);
        }
        assert!(c.sim().has_gone_ahead() && c.held() > without);
        frame(&mut c, gpu, false);
        assert!(!c.sim().has_gone_ahead() && c.held() == without);
        assert!(reserved() + 24_000_000 < with, "{} of {with}", reserved());
    }

    /// On a slow graphics card time slows down while the ring stops the spray, and
    /// what comes out is the same. A run that gets too fast goes on without, and
    /// that is in its file.
    #[test]
    fn a_ring_that_stops_the_spray_does_so_on_any_card() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let path = std::env::temp_dir().join(format!("cosmos-spray-{}", std::process::id()));
        let mut runs = Vec::new();
        for ms in [0.01, 5.0] {
            let mut c = Clock::new(gpu, 100_000, 7, None, None, 0).unwrap();
            assert!(c.want_solid(gpu, true) && c.want_spray(gpu, true));
            (c.speed, c.slow.on) = (1.0, false);
            c.pending_moons = vec![MoonChange::Throw {
                id: 0,
                pos: [0.95, 0.0],
                push: [-0.28, 0.0],
            }];
            let mut frames = 0;
            let mut play = |c: &mut Clock, to: u64| {
                while c.run.tick() < to {
                    (0..60).for_each(|_| c.spray.timed(1, ms));
                    let budget = c.plan(1.0 / 60.0).min(to - c.run.tick());
                    c.step(budget);
                    c.sim().sprites(&gpu.client, c.tau());
                    assert!(c.error.is_none(), "{:?}", c.error);
                    frames += 1;
                }
            };
            play(&mut c, 8);
            assert_eq!(c.run.density(), 0.1, "from the throw on");
            // Later the frames take several steps at a time, and how many also
            // depends on the card.
            let hit = c.sim().checksum_live(&gpu.client);
            c.speed = 4.0;
            play(&mut c, 30);
            assert_eq!(c.run.density(), 0.0, "too fast");
            let end = c.sim().checksum_live(&gpu.client);
            c.save(&path).unwrap();
            let mut again = Clock::open(gpu, &path).unwrap();
            while !again.run.player().unwrap().is_finished() {
                again.run.frame(4).unwrap();
            }
            assert_eq!(again.sim().checksum_live(&gpu.client), end);
            runs.push((frames, hit));
        }
        std::fs::remove_file(&path).unwrap();
        println!(
            "frames: {} on a fast card, {} on a slow one",
            runs[0].0, runs[1].0
        );
        assert!(runs[1].0 > 2 * runs[0].0, "time slows down");
        assert_eq!(runs[0].1, runs[1].1);
    }

    /// A large ring may have no room to stop the spray. The next one tries again.
    #[test]
    fn a_ring_without_room_for_the_spray_does_not_turn_it_off() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let new = || Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        let mut large = new();
        large.spray.depth = 0.7;
        assert!(!large.let_spray(true, Err("no room".into())));
        assert_eq!(large.error.take().as_deref(), Some("no room"));
        assert!(!large.spray.on);
        let mut small = new();
        small.begin_spray(gpu, &large.spray);
        assert!(small.spray.on && small.spray.depth == 0.7 && small.error.is_none());
        // Until the player turns it off.
        assert!(small.want_spray(gpu, false));
        let mut next = new();
        next.begin_spray(gpu, &small.spray);
        assert!(!next.spray.on);
    }

    /// Whether there is room for the spray is asked each time the ring is about to take
    /// some: at the first throw, and at the next one after going back to before it, which
    /// gives that back.
    #[test]
    fn room_for_the_spray_is_asked_for_again_after_going_back() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 50_000, 7, None, None, 0).unwrap();
        assert!(c.want_solid(gpu, true) && c.want_spray(gpu, true));
        (c.speed, c.slow.on) = (1.0, false);
        assert!(!c.spray_begins(), "nothing has been thrown");
        // From outside, and right in the ring, where the moon hits it at once.
        for (d, push) in [
            (0.95, [-0.28, 0.0]),
            (0.7, [-0.3, 0.0]),
            (0.95, [-0.28, 0.0]),
        ] {
            let (id, pos) = (0, [d, 0.0]);
            c.pending_moons.push(MoonChange::Throw { id, pos, push });
            let mut asked = 0;
            while c.sim().spray_bytes() == 0 {
                // As in the window.
                if c.spray_begins() {
                    asked += 1;
                    assert!(c.want_spray(gpu, true));
                }
                let budget = c.plan(1.0 / 60.0);
                c.step(budget);
            }
            assert_eq!(asked, 1, "thrown at {d}");
            assert!(!c.spray_begins() && c.run.density() > 0.0);
            c.request_seek(gpu, 0).unwrap();
            while c.seeking() {
                c.step(0);
            }
            assert_eq!(c.sim().spray_bytes(), 0);
            c.paused = false;
        }
    }

    /// Two moons collide in slow motion. Every frame of the replay shows what
    /// that frame of the run did: moons between two steps, and the merger and
    /// its flash in the frame in which the discs touch.
    #[test]
    fn a_replayed_collision_looks_the_same_in_every_frame() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 2).unwrap();
        (c.speed, c.selected) = (0.05, 1);
        let first = [0.72, 0.0];
        let still = [0.0; 2];
        c.pending_moons = vec![
            MoonChange::Throw {
                id: 0,
                pos: first,
                push: still,
            },
            MoonChange::Add {
                mass: 1e-5,
                pos: [0.85, 0.05],
                push: [-0.25, 0.0],
            },
        ];
        let play = |c: &mut Clock| {
            let frame = |_| {
                let budget = c.plan(1.0 / 60.0);
                let tau = c.tau_after(budget);
                c.step(budget);
                assert!(c.error.is_none(), "{:?}", c.error);
                assert_eq!(tau, c.tau(), "the large ring was drawn for this");
                let moons = c.sim().shown_moons(tau);
                let impacts = c.sim().shown_impacts(tau);
                let drawn = impacts.map(|m| crate::render::impact::scene(&m, tau));
                (c.run.tick(), tau, moons, drawn.unwrap_or_default())
            };
            (0..240).map(frame).collect::<Vec<_>>()
        };
        let live = play(&mut c);
        assert_eq!(c.selected().unwrap().id, 0, "what it merged into");
        let hit = live.iter().position(|f| !f.3.is_empty()).unwrap();
        for (k, f) in live.iter().enumerate() {
            assert_eq!(f.2.len(), if k < hit { 2 } else { 1 }, "frame {k}");
        }
        // Moons move in every frame, though a step takes about thirty.
        for w in live[..hit].windows(2) {
            assert_ne!(w[0].2[0].r, w[1].2[0].r);
        }
        // They touched within a step, long before it ended.
        assert_eq!(live[hit].0, live[hit + 5].0);
        assert_eq!(live[hit].0, live[hit - 1].0);

        let path = std::env::temp_dir().join(format!("impact-{}.cosmosrp", std::process::id()));
        c.save(&path).unwrap();
        let mut again = Clock::open(gpu, &path).unwrap();
        std::fs::remove_file(&path).unwrap();
        again.speed = c.speed;
        let again = play(&mut again);
        // The run was saved between two steps; its last step is the end.
        let end = live.iter().position(|f| f.0 == c.run.tick()).unwrap();
        for (k, (a, b)) in live.iter().zip(&again).take(end).enumerate() {
            assert_eq!(a, b, "frame {k}");
        }
    }

    #[test]
    fn only_large_rings_get_a_smaller_step_budget() {
        for n in [1, 10_000, LARGE_RING] {
            assert_eq!(step_budget(n, 1, true), 256);
            assert_eq!(step_budget(n, 8, false), STEP_BUDGET);
        }
        assert_eq!(step_budget(LARGE_RING + 1, 1, false), 599);
        assert_eq!(step_budget(50_000_000, 0, false), 12);
        assert_eq!(step_budget(50_000_000, 1, false), 12);
        assert_eq!(step_budget(5_000_000, 1, false), 120);
        assert_eq!(step_budget(5_000_000, 1, true), 80);
        assert_eq!(step_budget(50_000_000, 1, true), 12);
        assert_eq!(step_budget(50_000_000, 8, false), 5);
        assert_eq!(step_budget(usize::MAX, 1, true), 1);
    }

    /// The card is timed until its speed is known, when much more or less is asked of it,
    /// in slow pictures, and else only now and then.
    #[test]
    fn the_card_is_timed_only_as_often_as_needed() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        let quick = 1.0 / 60.0;
        for _ in 0..3 {
            assert!(c.wants_time(1, 4, quick));
            c.took(4, 2.0);
        }
        assert!(!c.wants_time(1, 4, quick) && !c.wants_time(17, 8, quick));
        assert!(c.wants_time(32, 4, quick));
        assert!(c.wants_time(1, 9, quick) && c.wants_time(1, 1, quick));
        assert!(c.wants_time(1, 4, 0.05));
    }

    /// A slow card takes fewer steps once moons have been moved, solid ones or not,
    /// and a fast one all it is asked for as soon as it has shown how fast it is.
    #[test]
    fn slow_cards_take_fewer_steps_with_moved_moons() {
        // 50M on an RTX 5060 Ti: one step in 8 ms, then twelve in 32.
        assert_eq!(affordable(50_000_000, None), 1);
        assert_eq!(affordable(50_000_000, Some((1, 8.0))), 4);
        assert_eq!(affordable(50_000_000, Some((12, 32.0))), 13);
        // 1M on integrated graphics.
        assert_eq!(affordable(1_000_000, None), 10);
        assert_eq!(affordable(1_000_000, Some((30, 56.0))), 4);
        assert_eq!(affordable(1_000_000, Some((1, 500.0))), 1);
        assert_eq!(affordable(1_000, None), 10_000);

        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        for solid in [false, true] {
            let mut c = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
            assert!(c.want_solid(gpu, solid));
            c.speed = 1e4;
            assert_eq!(c.plan(0.2), STEP_BUDGET, "no moon has moved");
            // A million on an RTX 5060 Ti and on integrated graphics.
            for (ms, most) in [(5.0, STEP_BUDGET), (60.0, 153), (1255.0, 7)] {
                c.timed = Some((1024, ms));
                assert_eq!((c.plan(0.2), c.limited), (most, true));
            }
            c.timed = None;
            let (pos, push) = ([0.7, 0.0], [0.0; 2]);
            c.pending_moons.push(MoonChange::Throw { id: 0, pos, push });
            assert_eq!(c.plan(0.2), CLOSE_STEP_BUDGET, "solid: {solid}");
            assert_eq!(c.sim().splashes(), solid);
            c.timed = Some((256, 1000.0));
            assert_eq!((c.plan(0.2), c.limited), (2, true));
            // One odd time, as when another program has the card, changes nothing.
            c.timed = None;
            for ms in [18.0, 18.0, 900.0, 18.0] {
                c.took(256, ms);
            }
            assert_eq!(c.plan(0.2), 128);
        }
    }

    /// Times that say nothing, as when something else has the card, slow a run down for
    /// less than a second after they are over, and never stop it.
    #[test]
    fn a_run_is_soon_back_at_its_speed_after_absurd_times() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        for (hz, speed) in [(60.0, 2.0), (360.0, 2.0), (60.0, 100.0)] {
            // Seconds from the start on, in which the card says such times.
            for absurd in [0.02, 0.3, 2.0] {
                let mut c = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
                c.speed = speed;
                let real = 1.0 / hz;
                let mut after = 0.0;
                for frame in 0..(4.0 * hz) as u64 {
                    let now = frame as f64 * real;
                    let steps = c.plan(real);
                    if c.limited {
                        assert!(steps > 0, "it never stops");
                        after = now - absurd;
                    }
                    if steps > 0 && c.wants_time(frame, steps, real) {
                        let ms = if now < absurd {
                            2000.0
                        } else {
                            0.01 * steps as f64
                        };
                        c.took(steps, ms);
                    }
                }
                assert!(after < 1.0, "{after} s after {absurd} s, {hz} Hz, {speed}");
            }
        }
    }

    /// With the panels closed it said 256 orbits a second on a card that made 30.
    #[test]
    fn a_run_knows_how_much_of_its_speed_it_keeps() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
        let frames = |c: &mut Clock, n: usize, dt: f64| {
            (0..n).for_each(|_| {
                c.plan(dt);
            });
            c.keeps
        };
        assert_eq!(frames(&mut c, 300, 1.0 / 60.0), 1.0, "at the usual speed");
        // One picture that takes long.
        c.plan(0.34);
        assert!(c.keeps > 0.88, "{}", c.keeps);
        frames(&mut c, 300, 1.0 / 60.0);
        // The card can do 8 steps a frame, and is asked for three times as many.
        let dt = c.dt();
        c.timed = Some((1024, 1024.0 * 32.0 / 8.0));
        let most = affordable(c.n, c.timed) as f64;
        c.speed = 3.0 * most * dt * 60.0 / moon_period();
        let keeps = frames(&mut c, 300, 1.0 / 60.0);
        assert!((keeps - 1.0 / 3.0).abs() < 0.02, "{keeps}");
        // Again as fast as it was asked to.
        c.speed = 0.5 * most * dt * 60.0 / moon_period();
        assert!(frames(&mut c, 300, 1.0 / 60.0) > 0.98);
        c.speed *= 0.1;
        // Pictures that take twice as long as time is given for.
        let keeps = frames(&mut c, 50, 2.0 * LONGEST_FRAME);
        assert!((keeps - 0.5).abs() < 0.02, "{keeps}");
    }

    /// A disk that is full half way leaves the file that was there, and no other.
    #[test]
    fn a_failed_save_leaves_nothing_behind() {
        let dir = std::env::temp_dir().join(format!("cosmos-full-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("ring-run.cosmosrp");
        write_whole(&path, |f| f.write_all(b"the first")).unwrap();
        let e = write_whole(&path, |f| {
            f.write_all(b"half")?;
            Err(io::ErrorKind::StorageFull.into())
        });
        assert!(e.unwrap_err().starts_with("cannot write"));
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
        assert_eq!(left.len(), 1, "{left:?}");
        assert_eq!(std::fs::read(&path).unwrap(), b"the first");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn saving_again_takes_the_next_unused_name() {
        let dir = std::env::temp_dir().join(format!("cosmos-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut path = dir.join("ring-run.cosmosrp");
        for want in ["ring-run", "ring-run-2", "ring-run-3"] {
            path = unused_path(&path);
            assert_eq!(path, dir.join(format!("{want}.cosmosrp")));
            std::fs::write(&path, "").unwrap();
        }
        let first = dir.join("ring-run.cosmosrp");
        assert_eq!(unused_path(&first), dir.join("ring-run-4.cosmosrp"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A count that does not fit is refused before the running ring is
    /// touched, a small and a large one alike.
    #[test]
    fn a_refused_count_leaves_the_run_as_it_was() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut clock = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        for n in [512, LARGE_RING + 1] {
            clock.restart(gpu, n, 0, None).unwrap();
            assert_eq!((clock.n, clock.run.tick()), (n, 0));
            clock.run.frame(3).unwrap();
            let e = clock.restart(gpu, 1 << 40, 0, None).unwrap_err();
            assert!(e.contains("not enough graphics memory"), "{e}");
            assert_eq!((clock.n, clock.run.tick()), (n, 3));
        }
    }
}
