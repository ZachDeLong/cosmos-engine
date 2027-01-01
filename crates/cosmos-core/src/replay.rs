//! Replayable ring runs: a recorder, a versioned byte format and a faithful
//! playback planner (ADR-031).
//!
//! A run is the seeded ring fixture plus the ordered list of what happened to
//! it: nonzero advances of whole fixed steps, successful moon-mass edits and
//! moon moves (ADR-037, exploratory).
//! An advance of length `N` completes `N` steps. An edit at tick `K` happens
//! after `K` completed steps and before the next advance. Edits at the same
//! tick keep their order, including edits made while paused or at the
//! terminal tick. A no-op edit (same bits) is not recorded, a zero-step frame
//! records nothing, and pausing, wall time and display interpolation never
//! appear in the record. A reset starts a new [`Recorder`].
//!
//! **Exact.** The header (fixture identity, force model, kernel, timestep and
//! moon mass as IEEE-754 bit patterns, initial [`state_hash`]), the event
//! order, every advance length, every edit tick and before/after mass bits,
//! and the terminal tick. Two records are the same run only if these all
//! match; compare them with `==` or by their encoded bytes.
//!
//! **Numerical.** Positions and velocities produced by replaying a record.
//! The GPU kernel works in f32, a recorded batch may still be split at the
//! phase-clock wrap (see [`dispatches`]), and nothing here promises bitwise
//! equality across hardware or drivers. Compare physics at common completed
//! boundaries with declared tolerances.
//!
//! The planner is pure: no graphics, window or filesystem access. Machine and
//! build details live in the [`Receipt`], which does not take part in
//! validation. No GPU snapshots are stored; replay always starts from the
//! regenerated fixture, and [`Player::new`] refuses to start until that
//! fixture's initial hash, timestep and moon mass match the header bit for
//! bit.
//!
//! # Byte format, versions 1 to 3
//!
//! Little-endian throughout; `f64` values are stored as their bit patterns.
//!
//! ```text
//! magic            8 bytes  "COSMOSRP"
//! format version   u32      1 if the run never moves the moon, else 3
//!                           (2 in files written before ADR-038). Since
//!                           ADR-046 a new run that moves it is in version 5
//! generator ver.   u32      1 = ring_fixture(tracers, seed, with_moon = true).
//!                           2, Saturn's ring, is in formats 4 and 5 only
//! seed             u64
//! tracers          u64
//! units            u8       1 = N-body (G = 1)
//! softening        u8       0 = none, 1 = Plummer
//! softening eps    f64      0 unless Plummer
//! kernel           u8       1 = wh_polar
//! encounter factor f64      encounter radius in moon Hill radii
//! dt               f64
//! moon mass        f64      initial moon mass
//! initial hash     u64      state_hash of the generated initial state
//! receipt          3 × (u32 length, UTF-8 bytes): revision, backend, driver
//! event count      u64
//! events           seq u64, tag u8, then
//!                    tag 1 advance: steps u64
//!                    tag 2 edit:    tick u64, before f64, after f64
//!                    tag 3 move:    tick u64, x f64, y f64, vx f64, vy f64
//!                                   (versions 2 and 3 only)
//! final tick       u64
//! ```
//!
//! **Checksum.** These versions have no field for one, and v0.1.0 refuses a file
//! with anything added. So a file that has one ([`Replay::add_checksum`]) keeps
//! it where every reader accepts any text: its stored revision ends in
//! ` check:` and 16 hexadecimal digits, the FNV-1a hash of the whole file with
//! those digits as zeros. Files without it are read as they always were.
//!
//! Sequence numbers start at 0 and increase by one per event. A record
//! without a move is always written as version 1, byte for byte as before
//! moves existed; a version 2 or 3 file without a move is refused.
//!
//! Versions 2 and 3 have the same layout and differ in what a move means
//! ([`CloseRule`]). A version 2 move is circular, and tracers that then pass
//! close to the moon are removed (ADR-037). A version 3 move may be a throw
//! (ADR-038), and those tracers stay and are marked. A version 2 file is
//! still read, replayed and written back as version 2.
//!
//! Version 4 holds runs with several moons, and version 5 runs whose tracers
//! take steps about the moons. Their layout is in [`crate::run4`].

use crate::hash::{StableHasher, state_hash};
use crate::run4::{self, FORMAT_VERSION_METHOD, FORMAT_VERSION_MOONS};
use crate::run4::{Living, MoonEvent, MoonState, Several, Start, TracerMethod};
use crate::scenario::{RING_MOON_MASS, RING_PLANET_MASS, RingKind, Scenario, ring_of_kind};
use crate::state::{ForceModel, Softening};
use crate::units::Units;
use std::fmt;
use std::sync::Arc;

/// Leading bytes of every encoded record.
pub const MAGIC: [u8; 8] = *b"COSMOSRP";
/// Byte format version of a record without moon moves.
pub const FORMAT_VERSION: u32 = 1;
/// Byte format version of a record that moves the moon and removes tracers
/// that pass close to it (ADR-037). Read, but no longer recorded.
pub const FORMAT_VERSION_REMOVE: u32 = 2;
/// Byte format version of a record that moves or throws the moon and marks
/// tracers that pass close to it (ADR-038).
pub const FORMAT_VERSION_MARK: u32 = 3;
/// Where a moved moon may be placed, in planet-centred radius. The ring
/// spans 0.55 to 0.85 and the fixture moon orbits at 1.
pub const MOVE_R_MIN: f64 = 0.45;
pub const MOVE_R_MAX: f64 = 1.0;
/// How close to the planet the orbit of a moon that is pushed farther out than
/// that has to come (ADR-053). It keeps moons near the ring: a limit of the game,
/// and no word on how right a run is.
pub const PUSH_NEAR_MAX: f64 = 1.1;
/// Largest eccentricity of a thrown moon's orbit (ADR-038).
pub const THROW_E_MAX: f64 = 0.3;
/// Rounding allowed in a recorded move's radius, velocity and orbit.
const MOVE_TOLERANCE: f64 = 1e-9;
/// Fixture generator version: the standard ring with a moon from
/// [`crate::scenario::ring_fixture`]. Saturn's ring has [`RingKind::number`].
pub const GENERATOR_VERSION: u32 = 1;
/// Steps per orbit at the ring's inner edge.
pub const STEPS_PER_INNER_ORBIT: f64 = 16.0;
/// Encounter radius of the standard ring run, in moon Hill radii.
pub const ENCOUNTER_HILL_FACTOR: f64 = 3.0;
/// Largest tracer count accepted before regenerating a fixture.
pub const MAX_TRACERS: u64 = 1 << 27;
/// Largest number of events in one record.
pub const MAX_EVENTS: u64 = 1 << 24;
/// Largest receipt field, in bytes.
pub const MAX_RECEIPT_FIELD: u32 = 4096;
/// Period of the GPU's internal step clock (step indices wrap modulo 2³²).
pub const PHASE_CLOCK_WRAP: u64 = 1 << 32;
/// Precedes the checksum in the stored revision of formats 1 to 3.
const CHECK_MARK: &str = " check:";
/// Hexadecimal digits of the checksum.
const CHECK_DIGITS: usize = 16;
/// Most steps one GPU dispatch takes (`RingSim::advance`).
pub const MAX_DISPATCH_STEPS: u64 = u32::MAX as u64 / 2;

/// The last tick a session may reach (EXP-050, W-H). The shipped GPU
/// kernels record a first-encounter step S = k + 1 ≤ k1 in a u32 whose
/// `u32::MAX` means "none", and a dispatch ending at a multiple of 2³²
/// executes no steps (EXP-048). Every dispatch ending at or below
/// 2³² − 2 avoids both. This guards the defect; it does not fix it.
pub const LAST_SUPPORTED_TICK: u64 = PHASE_CLOCK_WRAP - 2;

/// The limit every guard checks: [`LAST_SUPPORTED_TICK`] in every
/// production build.
#[cfg(not(feature = "validation"))]
#[inline]
pub const fn effective_last_tick() -> u64 {
    LAST_SUPPORTED_TICK
}

#[cfg(feature = "validation")]
static VALIDATION_LIMIT: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(LAST_SUPPORTED_TICK);

/// The limit every guard checks. Validation builds only: lowered for the
/// process by [`set_validation_limit`] (EXP-050 G2), otherwise
/// [`LAST_SUPPORTED_TICK`].
#[cfg(feature = "validation")]
#[inline]
pub fn effective_last_tick() -> u64 {
    VALIDATION_LIMIT.load(std::sync::atomic::Ordering::Relaxed)
}

/// EXP-050 G2 (validation builds only): lower the limit every guard checks
/// for this process, so a genuine run from tick 0 reaches it. It can only
/// be lowered, never raised past [`LAST_SUPPORTED_TICK`].
#[cfg(feature = "validation")]
#[doc(hidden)]
pub fn set_validation_limit(limit: u64) {
    assert!(
        limit <= LAST_SUPPORTED_TICK,
        "the validation limit only lowers L"
    );
    VALIDATION_LIMIT.store(limit, std::sync::atomic::Ordering::Relaxed);
}

/// Check that `steps` steps from tick `start` end at or before
/// [`effective_last_tick`]; returns the end tick. The one predicate every
/// layer uses (EXP-050); u64 overflow is refused by the same check.
pub fn check_limit(start: u64, steps: u64) -> Result<u64, ReplayError> {
    let limit = effective_last_tick();
    match start.checked_add(steps) {
        Some(end) if end <= limit => Ok(end),
        _ => Err(ReplayError::BeyondSupportedLimit {
            start,
            steps,
            limit,
        }),
    }
}

/// Smallest encoded event (seq + tag + advance length).
const MIN_EVENT_BYTES: u64 = 8 + 1 + 8;
/// Largest encoded event: in format 4, tag + tick + a whole moon.
const MAX_EVENT_BYTES: u64 = 1 + 8 + run4::MOON_BYTES;
const _: () = assert!(MAX_EVENT_BYTES >= 8 + 1 + 8 + 4 * 8, "a move in format 3");
/// Fixed header bytes before the receipt (see the layout above).
const HEADER_BYTES: u64 = 8 + 4 + 4 + 8 + 8 + 1 + 1 + 8 + 1 + 8 + 8 + 8 + 8;
/// Largest valid encoded record. Readers can refuse a longer file before
/// reading it into memory.
pub const MAX_ENCODED_BYTES: u64 = HEADER_BYTES
    + run4::MORE_HEADER_BYTES
    + 3 * (4 + MAX_RECEIPT_FIELD as u64)
    + 8
    + MAX_EVENTS * MAX_EVENT_BYTES
    + 8;

/// The integrator a record was made with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kernel {
    /// The frozen baseline `wh_polar` kernel.
    WhPolar,
}

/// Fixture identity, force model and integration settings of a run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Header {
    pub generator_version: u32,
    pub seed: u64,
    pub tracers: u64,
    pub force: ForceModel,
    pub kernel: Kernel,
    pub encounter_hill_factor: f64,
    pub dt: f64,
    /// Moon mass of the generated initial state.
    pub moon_mass: f64,
    /// [`state_hash`] of the generated initial state.
    pub initial_hash: u64,
}

impl Header {
    /// The standard ring with a moon: G = 1, moon mass 10⁻⁵,
    /// `dt = period / 16`, `wh_polar`. Generates the fixture once to record
    /// its initial hash.
    pub fn ring(seed: u64, tracers: u64) -> Result<Header, ReplayError> {
        Self::ring_scenario(seed, tracers).map(|(h, _)| h)
    }

    /// Like [`Header::ring`], and also return the generated fixture so a
    /// caller that simulates it does not generate it twice.
    pub fn ring_scenario(seed: u64, tracers: u64) -> Result<(Header, Scenario), ReplayError> {
        Self::scenario_of(RingKind::Standard, seed, tracers)
    }

    /// The same for a ring of this kind.
    pub fn scenario_of(
        kind: RingKind,
        seed: u64,
        tracers: u64,
    ) -> Result<(Header, Scenario), ReplayError> {
        check_tracers(tracers)?;
        let sc = ring_of_kind(kind, tracers as usize, seed);
        let header = Self::of(kind, seed, tracers, &sc, state_hash(&sc.state));
        Ok((header, sc))
    }

    /// Which ring this is.
    pub fn kind(&self) -> Result<RingKind, ReplayError> {
        let known = RingKind::ALL.into_iter();
        let mut same = known.filter(|k| k.number() == self.generator_version);
        same.next()
            .ok_or(ReplayError::UnsupportedGenerator(self.generator_version))
    }

    /// Refuse a ring that formats 1 to 3 do not know.
    fn is_standard(&self) -> Result<(), ReplayError> {
        match self.kind()? {
            RingKind::Standard => Ok(()),
            other => Err(ReplayError::UnsupportedGenerator(other.number())),
        }
    }

    /// What [`Header::ring_scenario`] says about the ring of `tracers` with
    /// this frame ([`crate::blocks::frame`], or a whole ring) and hash.
    pub fn of(
        kind: RingKind,
        seed: u64,
        tracers: u64,
        frame: &Scenario,
        initial_hash: u64,
    ) -> Header {
        Header {
            generator_version: kind.number(),
            seed,
            tracers,
            force: frame.force,
            kernel: Kernel::WhPolar,
            encounter_hill_factor: ENCOUNTER_HILL_FACTOR,
            dt: frame.period / STEPS_PER_INNER_ORBIT,
            moon_mass: frame.state.massive.mass[1],
            initial_hash,
        }
    }

    /// Cheap checks that need no fixture generation.
    pub fn validate(&self) -> Result<(), ReplayError> {
        self.kind()?;
        check_tracers(self.tracers)?;
        if self.force != ForceModel::NEWTON_NBODY {
            return Err(ReplayError::HeaderMismatch("force model"));
        }
        if self.encounter_hill_factor.to_bits() != ENCOUNTER_HILL_FACTOR.to_bits() {
            return Err(ReplayError::HeaderMismatch("encounter radius factor"));
        }
        if !(self.dt.is_finite() && self.dt > 0.0) {
            return Err(ReplayError::HeaderMismatch("timestep"));
        }
        if self.moon_mass.to_bits() != RING_MOON_MASS.to_bits() {
            return Err(ReplayError::HeaderMismatch("initial moon mass"));
        }
        Ok(())
    }

    /// Regenerate the fixture and check it against the header: initial hash,
    /// timestep and moon mass must match bit for bit. [`Player::new`] calls
    /// this before handing out any action.
    pub fn scenario(&self) -> Result<Scenario, ReplayError> {
        self.validate()?;
        let kind = self.kind()?;
        let sc = ring_of_kind(kind, self.tracers as usize, self.seed);
        let hash = state_hash(&sc.state);
        self.check(&Self::of(kind, self.seed, self.tracers, &sc, hash))?;
        Ok(sc)
    }

    /// Whether the ring just `made` from this seed and count is the recorded
    /// one: initial hash, timestep and moon mass must match bit for bit.
    pub fn check(&self, made: &Header) -> Result<(), ReplayError> {
        if made.generator_version != self.generator_version {
            return Err(ReplayError::UnsupportedGenerator(self.generator_version));
        }
        if (made.seed, made.tracers) != (self.seed, self.tracers) {
            return Err(ReplayError::HeaderMismatch("seed or tracer count"));
        }
        if made.initial_hash != self.initial_hash {
            return Err(ReplayError::HashMismatch {
                expected: self.initial_hash,
                found: made.initial_hash,
            });
        }
        if made.dt.to_bits() != self.dt.to_bits() {
            return Err(ReplayError::HeaderMismatch("timestep"));
        }
        if made.moon_mass.to_bits() != self.moon_mass.to_bits() {
            return Err(ReplayError::HeaderMismatch("initial moon mass"));
        }
        Ok(())
    }
}

/// Whether a run may have this many tracers.
pub fn check_tracers(tracers: u64) -> Result<(), ReplayError> {
    if tracers == 0 {
        return Err(ReplayError::ZeroTracers);
    }
    if tracers > MAX_TRACERS {
        return Err(ReplayError::TooLarge {
            what: "tracer count",
            found: tracers,
            limit: MAX_TRACERS,
        });
    }
    Ok(())
}

/// Where and how a run was made. Informational; never validated.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Receipt {
    pub revision: String,
    pub backend: String,
    pub driver: String,
}

/// A successful moon-mass change at a step boundary.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MassEdit {
    /// Completed steps before the edit.
    pub tick: u64,
    pub before: f64,
    pub after: f64,
}

/// What happens, from the first move on, to a tracer that passes within the
/// encounter radius of the moon. One record uses one rule throughout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseRule {
    /// It is removed for the rest of the run (format 2, ADR-037).
    Remove,
    /// It stays and is marked for the rest of the run (format 3, ADR-038).
    Mark,
}

impl CloseRule {
    /// The distance from the planet at which the moon's Hill radius is taken,
    /// for a moon now at distance `present` on an orbit of semi-major axis
    /// `a` and eccentricity `e`. Marking uses the farthest point, capped at 1,
    /// so an eccentric orbit marks too many tracers rather than too few.
    pub fn hill_distance(self, present: f64, a: f64, e: f64) -> f64 {
        match self {
            Self::Remove => present,
            Self::Mark => (a * (1.0 + e)).min(MOVE_R_MAX),
        }
    }
}

/// The moon placed on a new orbit at a step boundary (ADR-037, ADR-038).
/// Position and velocity are relative to the planet and in the ring plane.
/// The orbit runs in the ring's own direction. Under [`CloseRule::Remove`]
/// it is circular; under [`CloseRule::Mark`] it may have an eccentricity up
/// to [`THROW_E_MAX`] and come no closer to the planet than [`MOVE_R_MIN`].
/// It starts within [`MOVE_R_MAX`], or in format 5 farther out if the orbit
/// comes within [`PUSH_NEAR_MAX`] (ADR-053).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoonMove {
    /// Completed steps before the move.
    pub tick: u64,
    pub pos: [f64; 2],
    pub vel: [f64; 2],
    pub close: CloseRule,
}

impl MoonMove {
    /// A circular orbit through `pos` for a moon of mass `mass`.
    pub fn circular(tick: u64, pos: [f64; 2], mass: f64) -> Self {
        let r = pos[0].hypot(pos[1]);
        let v = ((RING_PLANET_MASS + mass) / r).sqrt();
        Self {
            tick,
            pos,
            vel: [-v * pos[1] / r, v * pos[0] / r],
            close: CloseRule::Mark,
        }
    }

    /// The orbit of a moon let go at `pos` with `push` added to the circular
    /// velocity. A push that gives an orbit the record
    /// would refuse is scaled back until it fits, so a valid position always
    /// gives a valid move. No push gives exactly the circular orbit.
    pub fn thrown(tick: u64, pos: [f64; 2], push: [f64; 2], mass: f64) -> Self {
        let circular = Self::circular(tick, pos, mass);
        let scaled = |s: f64| Self {
            vel: [circular.vel[0] + s * push[0], circular.vel[1] + s * push[1]],
            ..circular
        };
        if push == [0.0; 2] || !push.iter().all(|x| x.is_finite()) {
            return circular;
        }
        if scaled(1.0).check(0, mass).is_ok() {
            return scaled(1.0);
        }
        let (mut fits, mut too_far) = (0.0, 1.0);
        for _ in 0..60 {
            let s = 0.5 * (fits + too_far);
            if scaled(s).check(0, mass).is_ok() {
                fits = s;
            } else {
                too_far = s;
            }
        }
        scaled(fits)
    }

    pub fn radius(&self) -> f64 {
        self.pos[0].hypot(self.pos[1])
    }

    /// Semi-major axis and eccentricity for a moon of mass `mass`, or `None`
    /// unless the orbit is bound and runs in the ring's direction.
    pub fn shape(&self, mass: f64) -> Option<(f64, f64)> {
        let ([x, y], [vx, vy]) = (self.pos, self.vel);
        let mu = RING_PLANET_MASS + mass;
        let (r, v2) = (self.radius(), vx * vx + vy * vy);
        let a = 1.0 / (2.0 / r - v2 / mu);
        let (k, q) = (v2 / mu - 1.0 / r, (x * vx + y * vy) / mu);
        let e = (k * x - q * vx).hypot(k * y - q * vy);
        (x * vy - y * vx > 0.0 && a > 0.0 && e < 1.0).then_some((a, e))
    }

    /// Nearest and farthest distance from the planet when the moon was
    /// thrown; `None` for a circular orbit.
    pub fn thrown_range(&self, mass: f64) -> Option<[f64; 2]> {
        self.shape(mass)
            .filter(|&(_, e)| e > 1e-6)
            .map(|(a, e)| [a * (1.0 - e), a * (1.0 + e)])
    }

    /// Whether a run in format 5 takes this move of a moon of mass `mass`.
    pub fn fits(&self, mass: f64) -> bool {
        self.check(0, mass).is_ok()
    }

    /// Finite, in range, and an orbit the rule allows for the mass in effect.
    /// Whether the run may have a start this far out, [`check_reach`] says.
    pub(crate) fn check(&self, seq: u64, mass: f64) -> Result<(), ReplayError> {
        let bad = |why| Err(ReplayError::InvalidMove { seq, why });
        if !self.pos.iter().chain(&self.vel).all(|x| x.is_finite()) {
            return bad("position or velocity is not finite");
        }
        let r = self.radius();
        let (lo, hi) = (1.0 - MOVE_TOLERANCE, 1.0 + MOVE_TOLERANCE);
        if r < MOVE_R_MIN * lo {
            return bad(OUT_OF_REACH);
        }
        match self.close {
            CloseRule::Remove => {
                check_reach(seq, self.pos, TracerMethod::Kicks)?;
                let want = Self::circular(self.tick, self.pos, mass).vel;
                let off = (self.vel[0] - want[0]).hypot(self.vel[1] - want[1]);
                if off > MOVE_TOLERANCE * want[0].hypot(want[1]) {
                    return bad("the velocity is not that of a circular orbit");
                }
            }
            CloseRule::Mark => {
                let Some((a, e)) = self.shape(mass) else {
                    return bad("the orbit is unbound or runs against the ring");
                };
                if e > THROW_E_MAX + MOVE_TOLERANCE {
                    return bad("the orbit's eccentricity is over 0.3");
                }
                if a * (1.0 - e) < MOVE_R_MIN * lo {
                    return bad("the orbit comes closer to the planet than 0.45");
                }
                if is_far(self.pos) && a * (1.0 - e) > PUSH_NEAR_MAX * hi {
                    return bad("the orbit does not come within 1.1 of the planet");
                }
            }
        }
        Ok(())
    }
}

const OUT_OF_REACH: &str = "the radius is outside 0.45 to 1.0";

/// Whether a move starts farther out than [`MOVE_R_MAX`].
fn is_far(pos: [f64; 2]) -> bool {
    pos[0].hypot(pos[1]) > MOVE_R_MAX * (1.0 + MOVE_TOLERANCE)
}

/// Whether what is said of a run counts a push from this distance as one from
/// outside 1, which no test had (ADR-053). It is recorded at the last step
/// boundary, where a moon that was at 1 can be 0.05 farther out.
pub fn is_from_outside(radius: f64) -> bool {
    radius > MOVE_R_MAX + 0.05
}

/// Refuse a move from farther out than [`MOVE_R_MAX`] in a run by kicks. Its
/// file would be in a format that older programs read, and they know no such
/// move (ADR-053).
pub(crate) fn check_reach(
    seq: u64,
    pos: [f64; 2],
    method: TracerMethod,
) -> Result<(), ReplayError> {
    if is_far(pos) && method == TracerMethod::Kicks {
        let why = OUT_OF_REACH;
        return Err(ReplayError::InvalidMove { seq, why });
    }
    Ok(())
}

/// One recorded event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Complete this many whole steps (never zero).
    Advance(u64),
    Edit(MassEdit),
    Move(MoonMove),
    /// Only in a record with several moons (formats 4 and 5).
    Moons(MoonEvent),
}

/// Why a record or a recording call was rejected.
#[derive(Clone, Debug, PartialEq)]
pub enum ReplayError {
    /// The input ended inside a field.
    Truncated {
        offset: usize,
        needed: usize,
    },
    BadMagic,
    /// The file is a run of the asteroid belt ([`crate::belt_run`]).
    Belt,
    /// The file's checksum is not that of its contents.
    Damaged,
    UnsupportedVersion(u32),
    /// A [`TracerMethod`] this version does not have, by number.
    UnsupportedMethod(u32),
    /// A run with solid moons from a preview ([`run4::PREVIEW_METHOD`]).
    Preview,
    /// A method for the moons themselves that this version does not have.
    UnsupportedMoonMethod(u32),
    UnsupportedGenerator(u32),
    UnknownCode {
        field: &'static str,
        code: u8,
    },
    TrailingBytes {
        offset: usize,
        extra: usize,
    },
    TooLarge {
        what: &'static str,
        found: u64,
        limit: u64,
    },
    InvalidReceipt(&'static str),
    /// The standard ring run needs at least one tracer.
    ZeroTracers,
    /// Non-finite or negative (including −0) mass.
    InvalidMass {
        seq: u64,
        bits: u64,
    },
    /// An edit's before-value is not the mass in effect.
    InconsistentBefore {
        seq: u64,
        expected: u64,
        found: u64,
    },
    /// An edit that leaves the mass unchanged.
    NoOpEdit {
        seq: u64,
    },
    /// A moon move this version does not accept.
    InvalidMove {
        seq: u64,
        why: &'static str,
    },
    EditTickMismatch {
        seq: u64,
        expected: u64,
        found: u64,
    },
    ZeroAdvance {
        seq: u64,
    },
    /// The tick count would exceed `u64::MAX`.
    Overflow {
        seq: u64,
    },
    /// A sequence number repeated or went backwards.
    SequenceDuplicate {
        seq: u64,
    },
    SequenceGap {
        expected: u64,
        found: u64,
    },
    FinalTickMismatch {
        expected: u64,
        found: u64,
    },
    /// A dispatch plan whose end tick would exceed `u64::MAX`.
    DispatchOverflow {
        start: u64,
        steps: u64,
    },
    /// `steps` steps from tick `start` would pass the last tick the GPU step
    /// clock supports (EXP-050). The run is intact; nothing was done.
    BeyondSupportedLimit {
        start: u64,
        steps: u64,
        limit: u64,
    },
    HashMismatch {
        expected: u64,
        found: u64,
    },
    HeaderMismatch(&'static str),
}

impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use ReplayError::*;
        match self {
            Truncated { offset, needed } => write!(
                f,
                "replay ends early: {needed} more bytes needed at byte {offset}"
            ),
            BadMagic => write!(f, "not a Cosmos replay (bad magic bytes)"),
            Belt => write!(
                f,
                "this is a saved asteroid belt, not a ring. Open it in the asteroid belt"
            ),
            Damaged => write!(
                f,
                "the file is damaged or cut short: its checksum does not match"
            ),
            UnsupportedVersion(v) if *v > FORMAT_VERSION_METHOD => write!(
                f,
                "a newer version of this program made this run: its format is {v}, and this version reads {FORMAT_VERSION} to {FORMAT_VERSION_METHOD}"
            ),
            UnsupportedVersion(v) => write!(
                f,
                "replay format version {v} is not supported (expected {FORMAT_VERSION} to {FORMAT_VERSION_METHOD})"
            ),
            UnsupportedMethod(n) => write!(
                f,
                "another version of this program made this run: it steps the ring by method {n}, which this version does not have"
            ),
            Preview => write!(
                f,
                "a preview of this program made this run: its ring splashes off the moons in an earlier way, which this version does not have. The preview can still play it"
            ),
            UnsupportedMoonMethod(n) => write!(
                f,
                "another version of this program made this run: it moves the moons by method {n}, which this version does not have"
            ),
            UnsupportedGenerator(v) => write!(
                f,
                "fixture generator version {v} is not supported (expected {GENERATOR_VERSION})"
            ),
            UnknownCode { field, code } => write!(f, "unknown {field} code {code}"),
            TrailingBytes { offset, extra } => {
                write!(
                    f,
                    "{extra} unexpected bytes after the record at byte {offset}"
                )
            }
            TooLarge { what, found, limit } => {
                write!(f, "{what} {found} exceeds the limit {limit}")
            }
            InvalidReceipt(what) => write!(f, "invalid receipt: {what}"),
            ZeroTracers => write!(f, "tracer count must be at least 1"),
            InvalidMass { seq, bits } => write!(
                f,
                "event {seq}: mass {} must be finite and non-negative",
                f64::from_bits(*bits)
            ),
            InconsistentBefore {
                seq,
                expected,
                found,
            } => write!(
                f,
                "event {seq}: edit starts from mass {} but {} is in effect",
                f64::from_bits(*found),
                f64::from_bits(*expected)
            ),
            NoOpEdit { seq } => write!(f, "event {seq}: edit does not change the mass"),
            EditTickMismatch {
                seq,
                expected,
                found,
            } => write!(
                f,
                "event {seq}: edit says tick {found} but the advances reach tick {expected}"
            ),
            InvalidMove { seq, why } => write!(f, "event {seq}: bad moon move: {why}"),
            ZeroAdvance { seq } => write!(f, "event {seq}: advance of zero steps"),
            Overflow { seq } => write!(f, "event {seq}: tick count overflows u64"),
            SequenceDuplicate { seq } => {
                write!(f, "sequence number {seq} repeats or goes backwards")
            }
            SequenceGap { expected, found } => {
                write!(
                    f,
                    "sequence number {found} found where {expected} was expected"
                )
            }
            FinalTickMismatch { expected, found } => write!(
                f,
                "record ends at tick {found} but its events reach tick {expected}"
            ),
            DispatchOverflow { start, steps } => write!(
                f,
                "{steps} steps from tick {start} would pass tick {}",
                u64::MAX
            ),
            BeyondSupportedLimit {
                start,
                steps,
                limit,
            } => write!(
                f,
                "simulation limit: {steps} steps from tick {start} would pass tick {limit}, \
                 the last tick the GPU step clock supports (EXP-048, about 1.1e8 moon periods); \
                 nothing was done and the run is intact"
            ),
            HashMismatch { expected, found } => write!(
                f,
                "initial state hash {found:#018x} does not match the recorded {expected:#018x}; \
                 the fixture generator or seed differs"
            ),
            HeaderMismatch(what) => write!(f, "header {what} is not the standard ring run"),
        }
    }
}

impl std::error::Error for ReplayError {}

/// A mass the record accepts: finite and non-negative, excluding −0.
pub fn is_valid_mass(m: f64) -> bool {
    m.is_finite() && !m.is_sign_negative()
}

/// Check an event list against a header; returns the final tick.
fn validate_events(header: &Header, events: &[Event]) -> Result<u64, ReplayError> {
    header.validate()?;
    if events.len() as u64 > MAX_EVENTS {
        return Err(ReplayError::TooLarge {
            what: "event count",
            found: events.len() as u64,
            limit: MAX_EVENTS,
        });
    }
    let mut tick = 0u64;
    let mut mass = header.moon_mass;
    let mut rule = None;
    for (i, ev) in events.iter().enumerate() {
        let seq = i as u64;
        match *ev {
            Event::Advance(0) => return Err(ReplayError::ZeroAdvance { seq }),
            Event::Advance(n) => {
                tick = tick.checked_add(n).ok_or(ReplayError::Overflow { seq })?;
            }
            Event::Edit(e) => {
                if e.tick != tick {
                    return Err(ReplayError::EditTickMismatch {
                        seq,
                        expected: tick,
                        found: e.tick,
                    });
                }
                for m in [e.before, e.after] {
                    if !is_valid_mass(m) {
                        return Err(ReplayError::InvalidMass {
                            seq,
                            bits: m.to_bits(),
                        });
                    }
                }
                if e.before.to_bits() != mass.to_bits() {
                    return Err(ReplayError::InconsistentBefore {
                        seq,
                        expected: mass.to_bits(),
                        found: e.before.to_bits(),
                    });
                }
                if e.after.to_bits() == e.before.to_bits() {
                    return Err(ReplayError::NoOpEdit { seq });
                }
                mass = e.after;
            }
            Event::Move(m) => {
                if m.tick != tick {
                    return Err(ReplayError::EditTickMismatch {
                        seq,
                        expected: tick,
                        found: m.tick,
                    });
                }
                if *rule.get_or_insert(m.close) != m.close {
                    return Err(ReplayError::InvalidMove {
                        seq,
                        why: "earlier moves treat close tracers differently",
                    });
                }
                m.check(seq, mass)?;
            }
            Event::Moons(_) => {
                return Err(ReplayError::InvalidMove {
                    seq,
                    why: "this record has one moon",
                });
            }
        }
    }
    Ok(tick)
}

pub(crate) fn validate_receipt(r: &Receipt) -> Result<(), ReplayError> {
    for s in [&r.revision, &r.backend, &r.driver] {
        if s.len() as u64 > MAX_RECEIPT_FIELD as u64 {
            return Err(ReplayError::TooLarge {
                what: "receipt field length",
                found: s.len() as u64,
                limit: MAX_RECEIPT_FIELD as u64,
            });
        }
    }
    Ok(())
}

/// The checksum of a file given in parts, as formats 1 to 3 store it.
fn check_digits(parts: &[&[u8]]) -> String {
    let mut h = StableHasher::default();
    parts.iter().for_each(|part| h.bytes(part));
    format!("{:016x}", h.finish())
}

/// A validated run record.
#[derive(Clone, Debug, PartialEq)]
pub struct Replay {
    header: Header,
    receipt: Receipt,
    events: Vec<Event>,
    final_tick: u64,
    /// What a run with several moons has besides.
    several: Option<Several>,
    /// How tracers are stepped after the first move or the hand-over.
    method: TracerMethod,
    /// Formats 1 to 3: the file carries a checksum. The others always do.
    checksum: bool,
}

impl Replay {
    /// Validate and assemble a record.
    pub fn new(header: Header, events: Vec<Event>, receipt: Receipt) -> Result<Self, ReplayError> {
        header.is_standard()?;
        validate_receipt(&receipt)?;
        let final_tick = validate_events(&header, &events)?;
        Ok(Self {
            header,
            receipt,
            events,
            final_tick,
            several: None,
            method: TracerMethod::Kicks,
            checksum: false,
        })
    }

    /// Validate and assemble a record with several moons.
    pub fn with_moons(
        header: Header,
        several: Several,
        events: Vec<Event>,
        receipt: Receipt,
    ) -> Result<Self, ReplayError> {
        validate_receipt(&receipt)?;
        let final_tick = run4::validate(&header, &several, &events)?;
        Ok(Self {
            header,
            receipt,
            events,
            final_tick,
            several: Some(several),
            method: TracerMethod::Kicks,
            checksum: false,
        })
    }

    /// This record for a run whose tracers are stepped by `method` after the
    /// first move or the hand-over. Refused for a run that has neither, which
    /// is stepped the same way by all, and for one that removes tracers. Solid
    /// moons always pull on each other once one has been thrown. By kicks no move
    /// may start farther out than 1 (ADR-053); nothing before this checks that.
    pub fn with_method(mut self, method: TracerMethod) -> Result<Self, ReplayError> {
        let marks = |m: MoonMove| m.close == CloseRule::Mark;
        let thrown_alone = self.several.is_none() || self.moves().next().is_some();
        if method == TracerMethod::Solid && thrown_alone {
            return Err(ReplayError::HeaderMismatch("list of moons"));
        }
        let dense = |e: &Event| matches!(e, Event::Moons(MoonEvent::Density { .. }));
        if method != TracerMethod::Solid && self.events.iter().any(dense) {
            return Err(ReplayError::HeaderMismatch("density of the ring"));
        }
        if method != TracerMethod::Kicks {
            if self.several.is_none() && !self.moves().next().is_some_and(marks) {
                return Err(ReplayError::HeaderMismatch("format version"));
            }
            self.checksum = false;
        }
        for (seq, pos) in self.places() {
            check_reach(seq, pos, method)?;
        }
        self.method = method;
        Ok(self)
    }

    /// Where each move of a moon starts, with its place among the events.
    fn places(&self) -> impl Iterator<Item = (u64, [f64; 2])> + '_ {
        let place = |(seq, e): (u64, &Event)| match *e {
            Event::Move(MoonMove { pos, .. }) | Event::Moons(MoonEvent::Move { pos, .. }) => {
                Some((seq, pos))
            }
            _ => None,
        };
        (0..).zip(&self.events).filter_map(place)
    }

    /// Whether a moon is pushed from outside 1 ([`is_from_outside`]).
    pub fn pushes_from_outside(&self) -> bool {
        self.places()
            .any(|(_, p)| is_from_outside(p[0].hypot(p[1])))
    }

    /// How tracers are stepped after the first move or the hand-over.
    pub fn method(&self) -> TracerMethod {
        self.method
    }

    /// What a run with several moons has besides; `None` for a run that only
    /// ever has the ring's own moon.
    pub fn several(&self) -> Option<&Several> {
        self.several.as_ref()
    }

    /// Store what a recording backend's moons are at the final tick.
    pub(crate) fn set_final_moons(&mut self, moons: &[MoonState]) {
        if let Some(s) = &mut self.several {
            s.moons_hash = run4::hash_moons(moons);
        }
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    pub fn receipt(&self) -> &Receipt {
        &self.receipt
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Ticks completed when the run ended.
    pub fn final_tick(&self) -> u64 {
        self.final_tick
    }

    /// Successful mass edits in order.
    pub fn edits(&self) -> impl Iterator<Item = MassEdit> + '_ {
        self.events.iter().filter_map(|e| match e {
            Event::Edit(m) => Some(*m),
            _ => None,
        })
    }

    /// Moon moves in order.
    pub fn moves(&self) -> impl Iterator<Item = MoonMove> + '_ {
        self.events.iter().filter_map(|e| match e {
            Event::Move(m) => Some(*m),
            _ => None,
        })
    }

    /// The byte format this record is written in.
    pub fn format_version(&self) -> u32 {
        if self.several.is_some() || self.method != TracerMethod::Kicks {
            return self.method.format_version();
        }
        match self.moves().next().map(|m| m.close) {
            None => FORMAT_VERSION,
            Some(CloseRule::Remove) => FORMAT_VERSION_REMOVE,
            Some(CloseRule::Mark) => FORMAT_VERSION_MARK,
        }
    }

    /// Advance lengths in order.
    pub fn advances(&self) -> impl Iterator<Item = u64> + '_ {
        self.events.iter().filter_map(|e| match e {
            Event::Advance(n) => Some(*n),
            _ => None,
        })
    }

    /// Largest recorded batch: faithful playback needs a frame budget at
    /// least this large to make progress.
    pub fn max_batch(&self) -> u64 {
        self.advances().max().unwrap_or(0)
    }

    /// Regenerate and verify the initial fixture (see [`Header::scenario`]).
    pub fn scenario(&self) -> Result<Scenario, ReplayError> {
        self.header.scenario()
    }

    /// Give the encoded file a checksum. A record decoded from a file with one
    /// has it already. Without this, formats 1 to 3 are written without one,
    /// byte for byte as before checksums existed.
    pub fn add_checksum(&mut self) {
        let room = MAX_RECEIPT_FIELD as usize - CHECK_MARK.len() - CHECK_DIGITS;
        let own = self.format_version() >= FORMAT_VERSION_MOONS;
        self.checksum = !own && self.receipt.revision.len() <= room;
    }

    /// Encode in [`Replay::format_version`].
    pub fn encode(&self) -> Vec<u8> {
        if self.format_version() >= FORMAT_VERSION_MOONS {
            return run4::encode(self);
        }
        let h = &self.header;
        let mut out = Vec::with_capacity(128 + self.events.len() * 33);
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&self.format_version().to_le_bytes());
        out.extend_from_slice(&h.generator_version.to_le_bytes());
        out.extend_from_slice(&h.seed.to_le_bytes());
        out.extend_from_slice(&h.tracers.to_le_bytes());
        out.push(match h.force.units {
            Units::NBody => 1,
        });
        let (code, eps) = match h.force.softening {
            Softening::None => (0u8, 0.0f64),
            Softening::Plummer { eps } => (1, eps),
        };
        out.push(code);
        out.extend_from_slice(&eps.to_bits().to_le_bytes());
        out.push(match h.kernel {
            Kernel::WhPolar => 1,
        });
        for v in [h.encounter_hill_factor, h.dt, h.moon_mass] {
            out.extend_from_slice(&v.to_bits().to_le_bytes());
        }
        out.extend_from_slice(&h.initial_hash.to_le_bytes());
        let mut revision = self.receipt.revision.clone();
        if self.checksum {
            revision += CHECK_MARK;
            revision.extend(['0'; CHECK_DIGITS]);
        }
        let digits_end = out.len() + 4 + revision.len();
        for s in [&revision, &self.receipt.backend, &self.receipt.driver] {
            out.extend_from_slice(&(s.len() as u32).to_le_bytes());
            out.extend_from_slice(s.as_bytes());
        }
        out.extend_from_slice(&(self.events.len() as u64).to_le_bytes());
        for (i, ev) in self.events.iter().enumerate() {
            out.extend_from_slice(&(i as u64).to_le_bytes());
            match *ev {
                Event::Advance(n) => {
                    out.push(1);
                    out.extend_from_slice(&n.to_le_bytes());
                }
                Event::Edit(e) => {
                    out.push(2);
                    out.extend_from_slice(&e.tick.to_le_bytes());
                    out.extend_from_slice(&e.before.to_bits().to_le_bytes());
                    out.extend_from_slice(&e.after.to_bits().to_le_bytes());
                }
                Event::Move(m) => {
                    out.push(3);
                    out.extend_from_slice(&m.tick.to_le_bytes());
                    for v in m.pos.iter().chain(&m.vel) {
                        out.extend_from_slice(&v.to_bits().to_le_bytes());
                    }
                }
                Event::Moons(_) => unreachable!("only in formats 4 and 5"),
            }
        }
        out.extend_from_slice(&self.final_tick.to_le_bytes());
        if self.checksum {
            let digits = check_digits(&[&out]);
            out[digits_end - CHECK_DIGITS..digits_end].copy_from_slice(digits.as_bytes());
        }
        out
    }

    /// Decode and validate. Does not regenerate the fixture; call
    /// [`Replay::scenario`] before simulating to check the initial hash.
    pub fn decode(bytes: &[u8]) -> Result<Self, ReplayError> {
        let mut r = Reader { bytes, pos: 0 };
        let magic = r.take(MAGIC.len())?;
        if magic == crate::belt_run::MAGIC {
            return Err(ReplayError::Belt);
        }
        if magic != MAGIC {
            return Err(ReplayError::BadMagic);
        }
        let version = r.u32()?;
        let close = match version {
            FORMAT_VERSION => None,
            FORMAT_VERSION_REMOVE => Some(CloseRule::Remove),
            FORMAT_VERSION_MARK => Some(CloseRule::Mark),
            FORMAT_VERSION_MOONS | FORMAT_VERSION_METHOD => return run4::decode(bytes),
            _ => return Err(ReplayError::UnsupportedVersion(version)),
        };
        let generator_version = r.u32()?;
        let seed = r.u64()?;
        let tracers = r.u64()?;
        let units = match r.u8()? {
            1 => Units::NBody,
            code => {
                return Err(ReplayError::UnknownCode {
                    field: "units",
                    code,
                });
            }
        };
        let soft_code = r.u8()?;
        let eps = r.f64()?;
        let softening = match soft_code {
            0 if eps.to_bits() == 0 => Softening::None,
            0 => return Err(ReplayError::HeaderMismatch("softening length")),
            1 => Softening::Plummer { eps },
            code => {
                return Err(ReplayError::UnknownCode {
                    field: "softening",
                    code,
                });
            }
        };
        let kernel = match r.u8()? {
            1 => Kernel::WhPolar,
            code => {
                return Err(ReplayError::UnknownCode {
                    field: "kernel",
                    code,
                });
            }
        };
        let encounter_hill_factor = r.f64()?;
        let dt = r.f64()?;
        let moon_mass = r.f64()?;
        let initial_hash = r.u64()?;
        let header = Header {
            generator_version,
            seed,
            tracers,
            force: ForceModel { units, softening },
            kernel,
            encounter_hill_factor,
            dt,
            moon_mass,
            initial_hash,
        };
        header.validate()?;
        let mut revision = r.string()?;
        let digits_end = r.pos;
        let mark = revision.len().checked_sub(CHECK_MARK.len() + CHECK_DIGITS);
        let mark = mark.filter(|&at| revision.as_bytes()[at..].starts_with(CHECK_MARK.as_bytes()));
        if let Some(mark) = mark {
            let (before, rest) = bytes.split_at(digits_end - CHECK_DIGITS);
            let (digits, after) = rest.split_at(CHECK_DIGITS);
            let zeros = [b'0'; CHECK_DIGITS];
            if check_digits(&[before, &zeros, after]).as_bytes() != digits {
                return Err(ReplayError::Damaged);
            }
            revision.truncate(mark);
        }
        let receipt = Receipt {
            revision,
            backend: r.string()?,
            driver: r.string()?,
        };

        let count = r.u64()?;
        if count > MAX_EVENTS {
            return Err(ReplayError::TooLarge {
                what: "event count",
                found: count,
                limit: MAX_EVENTS,
            });
        }
        // Each event takes at least MIN_EVENT_BYTES: refuse before allocating.
        let remaining = (bytes.len() - r.pos) as u64;
        if count * MIN_EVENT_BYTES > remaining {
            return Err(ReplayError::Truncated {
                offset: r.pos,
                needed: (count * MIN_EVENT_BYTES - remaining) as usize,
            });
        }
        let mut events = Vec::with_capacity(count as usize);
        for expected in 0..count {
            let seq = r.u64()?;
            if seq < expected {
                return Err(ReplayError::SequenceDuplicate { seq });
            }
            if seq > expected {
                return Err(ReplayError::SequenceGap {
                    expected,
                    found: seq,
                });
            }
            events.push(match (r.u8()?, close) {
                (1, _) => Event::Advance(r.u64()?),
                (2, _) => Event::Edit(MassEdit {
                    tick: r.u64()?,
                    before: r.f64()?,
                    after: r.f64()?,
                }),
                (3, Some(close)) => Event::Move(MoonMove {
                    tick: r.u64()?,
                    pos: [r.f64()?, r.f64()?],
                    vel: [r.f64()?, r.f64()?],
                    close,
                }),
                (code, _) => {
                    return Err(ReplayError::UnknownCode {
                        field: "event",
                        code,
                    });
                }
            });
        }
        let final_tick = r.u64()?;
        if r.pos != bytes.len() {
            return Err(ReplayError::TrailingBytes {
                offset: r.pos,
                extra: bytes.len() - r.pos,
            });
        }
        let replay = Replay::new(header, events, receipt)?;
        let mut replay = replay.with_method(TracerMethod::Kicks)?;
        replay.checksum = mark.is_some();
        if replay.format_version() != version {
            return Err(ReplayError::HeaderMismatch("format version"));
        }
        if replay.final_tick != final_tick {
            return Err(ReplayError::FinalTickMismatch {
                expected: replay.final_tick,
                found: final_tick,
            });
        }
        Ok(replay)
    }
}

/// Human-readable listing: every exact field with its IEEE-754 bit pattern,
/// then one line per event with the ticks it spans. For inspection only;
/// the byte encoding is the record.
impl fmt::Display for Replay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let h = &self.header;
        let bits = |v: f64| format!("{v:e} ({:#018x})", v.to_bits());
        writeln!(f, "Cosmos replay, format {}", self.format_version())?;
        writeln!(
            f,
            "fixture     ring generator {}, seed {}, {} tracers, with moon",
            h.generator_version, h.seed, h.tracers
        )?;
        let soft = match h.force.softening {
            Softening::None => "unsoftened".to_string(),
            Softening::Plummer { eps } => format!("Plummer eps {}", bits(eps)),
        };
        writeln!(f, "force       N-body units (G = 1), {soft}")?;
        writeln!(
            f,
            "kernel      wh_polar, dt {}, encounter radius {} R_Hill",
            bits(h.dt),
            bits(h.encounter_hill_factor)
        )?;
        if self.method == TracerMethod::AboutMoons {
            writeln!(f, "            then wh_near: close steps about the moons")?;
        }
        writeln!(f, "moon mass   {}", bits(h.moon_mass))?;
        writeln!(f, "state hash  {:#018x}", h.initial_hash)?;
        writeln!(
            f,
            "receipt     revision {:?}, backend {:?}, driver {:?}",
            self.receipt.revision, self.receipt.backend, self.receipt.driver
        )?;
        if let Some(s) = &self.several {
            writeln!(f, "preset      {:?}", s.preset)?;
            if let Start::Moons(list) = &s.start {
                list.iter()
                    .try_for_each(|m| writeln!(f, "moon        {m:?}"))?;
            }
            writeln!(f, "moons hash  {:#018x}", s.moons_hash)?;
        }
        writeln!(
            f,
            "events      {}, final tick {}",
            self.events.len(),
            self.final_tick
        )?;
        let mut tick = 0u64;
        for (i, ev) in self.events.iter().enumerate() {
            match *ev {
                Event::Advance(n) => {
                    let end = tick.saturating_add(n);
                    writeln!(f, "  #{i:<6} advance {n:>12}   ticks {tick} -> {end}")?;
                    tick = end;
                }
                Event::Edit(e) => writeln!(
                    f,
                    "  #{i:<6} edit at tick {}: moon mass {} -> {}",
                    e.tick,
                    bits(e.before),
                    bits(e.after)
                )?,
                Event::Move(m) => writeln!(
                    f,
                    "  #{i:<6} move at tick {}: moon to ({}, {}), velocity ({}, {})",
                    m.tick,
                    bits(m.pos[0]),
                    bits(m.pos[1]),
                    bits(m.vel[0]),
                    bits(m.vel[1])
                )?,
                Event::Moons(m) => writeln!(f, "  #{i:<6} {m:?}")?,
            }
        }
        Ok(())
    }
}

pub(crate) struct Reader<'a> {
    pub bytes: &'a [u8],
    pub pos: usize,
}

impl<'a> Reader<'a> {
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], ReplayError> {
        let left = self.bytes.len() - self.pos;
        if n > left {
            return Err(ReplayError::Truncated {
                offset: self.pos,
                needed: n - left,
            });
        }
        let s = &self.bytes[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], ReplayError> {
        let mut a = [0u8; N];
        a.copy_from_slice(self.take(N)?);
        Ok(a)
    }

    pub fn u8(&mut self) -> Result<u8, ReplayError> {
        Ok(self.array::<1>()?[0])
    }

    pub fn u32(&mut self) -> Result<u32, ReplayError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub fn u64(&mut self) -> Result<u64, ReplayError> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    pub fn f64(&mut self) -> Result<f64, ReplayError> {
        Ok(f64::from_bits(self.u64()?))
    }

    pub fn string(&mut self) -> Result<String, ReplayError> {
        let len = self.u32()?;
        if len > MAX_RECEIPT_FIELD {
            return Err(ReplayError::TooLarge {
                what: "receipt field length",
                found: len as u64,
                limit: MAX_RECEIPT_FIELD as u64,
            });
        }
        let raw = self.take(len as usize)?;
        String::from_utf8(raw.to_vec()).map_err(|_| ReplayError::InvalidReceipt("not UTF-8"))
    }
}

/// Records a run as it happens. Call [`Recorder::set_moon_mass`] and
/// [`Recorder::advance`] at the same step boundaries the simulation uses.
#[derive(Clone, Debug)]
pub struct Recorder {
    header: Header,
    receipt: Receipt,
    events: Vec<Event>,
    tick: u64,
    moon_mass: f64,
    /// Every moon, and whether they pull on each other yet.
    moons: Living,
    preset: String,
    start: Start,
    /// How the simulation steps tracers once a moon is moved or others join.
    method: TracerMethod,
    /// Tests only: events counted as already recorded, so the
    /// [`MAX_EVENTS`] refusal can be reached without 2²⁴ allocations.
    #[cfg(test)]
    phantom_events: u64,
}

impl Recorder {
    pub fn new(header: Header, receipt: Receipt) -> Result<Self, ReplayError> {
        header.is_standard()?;
        Self::begin(header, receipt)
    }

    fn begin(header: Header, receipt: Receipt) -> Result<Self, ReplayError> {
        header.validate()?;
        validate_receipt(&receipt)?;
        Ok(Self {
            moon_mass: header.moon_mass,
            moons: Living::new(&header, &Start::Ring)?,
            preset: String::new(),
            start: Start::Ring,
            method: TracerMethod::Kicks,
            header,
            receipt,
            events: Vec::new(),
            tick: 0,
            #[cfg(test)]
            phantom_events: 0,
        })
    }

    /// Record a run that starts with these moons instead of the ring's own.
    /// `preset` is a name to show.
    pub fn with_moons(
        header: Header,
        receipt: Receipt,
        preset: &str,
        moons: Vec<MoonState>,
    ) -> Result<Self, ReplayError> {
        let mut rec = Self::begin(header, receipt)?;
        rec.start = Start::Moons(moons);
        rec.moons = Living::new(&header, &rec.start)?;
        rec.preset = preset.into();
        Ok(rec)
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    /// Say how the simulation steps tracers once a moon is moved or others
    /// join. Not once that has happened ([`Recorder::uses_method`]).
    pub fn set_method(&mut self, method: TracerMethod) {
        self.method = method;
    }

    pub fn method(&self) -> TracerMethod {
        self.method
    }

    /// Whether the moons pull on each other: from then on every change is a
    /// [`MoonEvent`].
    pub fn has_several(&self) -> bool {
        self.moons.several
    }

    /// Whether tracers splash off the moons once they pull on each other.
    pub fn is_solid(&self) -> bool {
        self.method == TracerMethod::Solid
    }

    /// Whether a moon has been moved or others have joined it. Until then every
    /// method steps tracers the same way.
    pub fn uses_method(&self) -> bool {
        let moved = |e: &Event| matches!(e, Event::Move(_));
        self.moons.several || self.events.iter().any(moved)
    }

    /// The ring's optical depth for what splashes off solid moons.
    pub fn density(&self) -> f64 {
        self.moons.density
    }

    /// How many moons there are.
    pub fn moon_count(&self) -> usize {
        self.moons.alive.len()
    }

    /// The number the next added moon gets.
    pub fn next_moon(&self) -> u32 {
        self.moons.next
    }

    /// The mass of moon `id`, if it is there.
    pub fn mass_of(&self, id: u32) -> Option<f64> {
        let found = self.moons.alive.iter().find(|m| m.0 == id);
        found.map(|m| m.1)
    }

    fn several(&self) -> Option<Several> {
        self.moons.several.then(|| Several {
            preset: self.preset.clone(),
            start: self.start.clone(),
            moons_hash: 0,
        })
    }

    /// Check, without recording, that these may happen now, one after the
    /// other.
    pub fn check_moon_events(&self, events: &[MoonEvent]) -> Result<(), ReplayError> {
        let mut moons = self.moons.clone();
        for (k, e) in (0..).zip(events) {
            let seq = self.room()? + k;
            moons.take(seq, &Event::Moons(*e))?;
            if let MoonEvent::Move { pos, .. } = *e {
                check_reach(seq, pos, self.method)?;
            }
        }
        Ok(())
    }

    /// Record `e`. On error the recorder is unchanged.
    pub fn moon_event(&mut self, e: MoonEvent) -> Result<(), ReplayError> {
        self.check_moon_events(&[e])?;
        self.push(Event::Moons(e));
        Ok(())
    }

    /// Record a checked event.
    fn push(&mut self, e: Event) {
        let seq = self.events.len() as u64;
        self.moons.take(seq, &e).expect("a checked event");
        self.events.push(e);
    }

    /// Changes that name no moon are for a run with one.
    fn check_one_moon(&self) -> Result<(), ReplayError> {
        if !self.moons.several {
            return Ok(());
        }
        Err(ReplayError::InvalidMove {
            seq: self.events.len() as u64,
            why: "this run has several moons",
        })
    }

    /// Tests only: count `n` events as already recorded (see
    /// `phantom_events`).
    #[cfg(test)]
    pub(crate) fn set_phantom_events(&mut self, n: u64) {
        self.phantom_events = n;
    }

    /// Completed steps so far.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// The recorder of a run that `replay` is a file of, at its end. `receipt`: where it
    /// goes on.
    pub(crate) fn of(replay: &Replay, receipt: Receipt) -> Result<Self, ReplayError> {
        let start = replay.several().map_or(&Start::Ring, |s| &s.start);
        let mut whole = Self::begin(replay.header, receipt)?;
        whole.moons = Living::new(&replay.header, start)?;
        whole.start = start.clone();
        whole.preset = replay.several().map_or("", |s| &s.preset).into();
        whole.method = replay.method;
        whole.events.clone_from(&replay.events);
        whole.cut(replay.events.len())
    }

    /// This recorder as it was after its first `events` events.
    pub(crate) fn cut(&self, events: usize) -> Result<Self, ReplayError> {
        let mut new = self.clone();
        new.events.clear();
        new.tick = 0;
        new.moon_mass = self.header.moon_mass;
        new.moons = Living::new(&self.header, &self.start)?;
        for &e in &self.events[..events] {
            match e {
                Event::Advance(steps) => new.tick += steps,
                Event::Edit(m) => new.moon_mass = m.after,
                Event::Move(_) | Event::Moons(_) => {}
            }
            new.push(e);
        }
        Ok(new)
    }

    /// Moon mass in effect.
    pub fn moon_mass(&self) -> f64 {
        self.moon_mass
    }

    fn room(&self) -> Result<u64, ReplayError> {
        #[cfg(not(test))]
        let seq = self.events.len() as u64;
        #[cfg(test)]
        let seq = self.events.len() as u64 + self.phantom_events;
        if seq >= MAX_EVENTS {
            return Err(ReplayError::TooLarge {
                what: "event count",
                found: seq + 1,
                limit: MAX_EVENTS,
            });
        }
        Ok(seq)
    }

    /// Check, without recording, that [`Recorder::advance`] would accept
    /// `steps`; returns the tick it would reach. Lets a caller validate
    /// before it touches the simulation.
    pub fn check_advance(&self, steps: u64) -> Result<u64, ReplayError> {
        if steps == 0 {
            return Ok(self.tick);
        }
        let seq = self.room()?;
        self.tick
            .checked_add(steps)
            .ok_or(ReplayError::Overflow { seq })
    }

    /// Record `steps` completed steps. Zero records nothing. On error the
    /// recorder is unchanged.
    pub fn advance(&mut self, steps: u64) -> Result<(), ReplayError> {
        let tick = self.check_advance(steps)?;
        if steps > 0 {
            self.tick = tick;
            self.push(Event::Advance(steps));
        }
        Ok(())
    }

    /// Check, without recording, whether [`Recorder::set_moon_mass`] would
    /// accept `mass`: `Ok(true)` for an edit, `Ok(false)` for a no-op.
    pub fn check_moon_mass(&self, mass: f64) -> Result<bool, ReplayError> {
        self.check_one_moon()?;
        let seq = self.events.len() as u64;
        if !is_valid_mass(mass) {
            return Err(ReplayError::InvalidMass {
                seq,
                bits: mass.to_bits(),
            });
        }
        if mass.to_bits() == self.moon_mass.to_bits() {
            return Ok(false);
        }
        self.room()?;
        Ok(true)
    }

    /// Record a moon-mass edit at the current tick. Returns `Ok(false)` for
    /// a no-op (same bits) and records nothing. On error the recorder is
    /// unchanged.
    pub fn set_moon_mass(&mut self, mass: f64) -> Result<bool, ReplayError> {
        if !self.check_moon_mass(mass)? {
            return Ok(false);
        }
        self.push(Event::Edit(MassEdit {
            tick: self.tick,
            before: self.moon_mass,
            after: mass,
        }));
        self.moon_mass = mass;
        Ok(true)
    }

    /// Check, without recording, that the moon may be placed at `pos` moving
    /// at `vel` now; returns the move to apply.
    pub fn check_place(&self, pos: [f64; 2], vel: [f64; 2]) -> Result<MoonMove, ReplayError> {
        let m = MoonMove {
            tick: self.tick,
            pos,
            vel,
            close: CloseRule::Mark,
        };
        self.check_one_moon()?;
        let seq = self.events.len() as u64;
        m.check(seq, self.moon_mass)?;
        check_reach(seq, pos, self.method)?;
        self.room()?;
        Ok(m)
    }

    /// Record placing the moon at `pos` moving at `vel` at the current tick.
    /// On error the recorder is unchanged.
    pub fn place_moon(&mut self, pos: [f64; 2], vel: [f64; 2]) -> Result<MoonMove, ReplayError> {
        let m = self.check_place(pos, vel)?;
        self.push(Event::Move(m));
        Ok(m)
    }

    /// [`Recorder::place_moon`] on the circular orbit through `pos`.
    pub fn move_moon(&mut self, pos: [f64; 2]) -> Result<MoonMove, ReplayError> {
        self.place_moon(pos, MoonMove::circular(self.tick, pos, self.moon_mass).vel)
    }

    /// The record so far. The recorder can keep going. With several moons
    /// their final state is not known here: `Session::replay` adds it.
    pub fn replay(&self) -> Replay {
        Replay {
            header: self.header,
            receipt: self.receipt.clone(),
            events: self.events.clone(),
            final_tick: self.tick,
            several: self.several(),
            method: if self.uses_method() {
                self.method
            } else {
                TracerMethod::Kicks
            },
            checksum: false,
        }
    }
}

/// One thing to do during faithful playback.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// Apply this edit now, at the current step boundary.
    Edit(MassEdit),
    /// Place the moon now, at the current step boundary.
    Move(MoonMove),
    /// Change one of several moons now, or for [`MoonEvent::Ended`] check
    /// that the last advance ended it.
    Moons(MoonEvent),
    /// Run one recorded batch from tick `start` as a single advance.
    Advance { start: u64, steps: u64 },
}

/// Faithful playback: hands out recorded events in order, one frame at a
/// time, never splitting or merging recorded batches.
#[derive(Clone, Debug)]
pub struct Player {
    replay: Arc<Replay>,
    next: usize,
    tick: u64,
    credit: u64,
}

impl Player {
    /// Regenerate and verify the initial fixture (see [`Header::scenario`]),
    /// then start from tick zero with no credit. Returns the verified
    /// scenario to simulate from; a mismatched hash or timestep is an error
    /// before any action exists. Seeking means starting a new player.
    pub fn new(replay: &Replay) -> Result<(Self, Scenario), ReplayError> {
        Self::shared(Arc::new(replay.clone()))
    }

    /// [`Player::new`] without copying the record.
    pub fn shared(replay: Arc<Replay>) -> Result<(Self, Scenario), ReplayError> {
        let scenario = replay.scenario()?;
        Ok((Self::unchecked(replay), scenario))
    }

    /// From tick zero, for a caller that checks the fixture.
    pub(crate) fn unchecked(replay: Arc<Replay>) -> Self {
        Self {
            replay,
            next: 0,
            tick: 0,
            credit: 0,
        }
    }

    /// A player that has handed out all of `replay`, for a simulation that has
    /// just made it.
    pub(crate) fn at_end(replay: Arc<Replay>) -> Self {
        Self {
            next: replay.events.len(),
            tick: replay.final_tick,
            credit: 0,
            replay,
        }
    }

    /// Every event that is left before number `end` of the record, with no
    /// credit. Changes at the boundary where that is may stay behind.
    pub(crate) fn take_until(&mut self, end: usize) -> Vec<Action> {
        self.credit = 0;
        let mut out = Vec::new();
        while self.next < end.min(self.replay.events.len()) {
            out.push(match self.replay.events[self.next] {
                Event::Edit(e) => Action::Edit(e),
                Event::Move(m) => Action::Move(m),
                Event::Moons(m) => Action::Moons(m),
                Event::Advance(steps) => {
                    let start = self.tick;
                    // Validated records cannot overflow.
                    self.tick += steps;
                    Action::Advance { start, steps }
                }
            });
            self.next += 1;
        }
        out
    }

    /// The record being played.
    pub fn replay(&self) -> &Arc<Replay> {
        &self.replay
    }

    /// Ticks completed by the actions handed out so far.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Frame budget given but not yet spent, carried to later frames.
    pub fn credit(&self) -> u64 {
        self.credit
    }

    pub fn is_finished(&self) -> bool {
        self.next == self.replay.events.len()
    }

    /// How many moons there are after each recorded change of that number, `now` being the
    /// present one: as far as a batch that starts at most `steps` from here.
    pub fn moons_ahead(&self, now: usize, steps: u64) -> impl Iterator<Item = usize> + '_ {
        let last = self.tick.saturating_add(steps);
        let (mut tick, mut moons) = (self.tick, now);
        let ahead = self.replay.events[self.next..].iter();
        let near = ahead.take_while(move |e| match e {
            Event::Advance(n) => {
                let start = tick;
                tick = tick.saturating_add(*n);
                start <= last
            }
            _ => true,
        });
        near.filter_map(move |e| {
            let before = moons;
            moons = match e {
                Event::Moons(MoonEvent::HandOver { .. }) => 1,
                Event::Moons(MoonEvent::Add { .. } | MoonEvent::Split { .. }) => moons + 1,
                Event::Moons(MoonEvent::Remove { .. } | MoonEvent::Ended { .. }) => {
                    moons.saturating_sub(1)
                }
                _ => moons,
            };
            (moons != before).then_some(moons)
        })
    }

    /// Length of the next recorded batch, if any remains.
    pub fn next_batch(&self) -> Option<u64> {
        self.replay.events[self.next..]
            .iter()
            .find_map(|e| match e {
                Event::Advance(n) => Some(*n),
                _ => None,
            })
    }

    /// Steps that [`Player::frame`] would hand out for `budget`, without
    /// changing anything.
    pub fn steps_due(&self, budget: u64) -> u64 {
        let mut credit = self.credit.saturating_add(budget);
        let mut due = 0u64;
        for ev in &self.replay.events[self.next..] {
            if let Event::Advance(n) = *ev {
                if n > credit {
                    break;
                }
                credit -= n;
                due = due.saturating_add(n);
            }
        }
        due
    }

    /// Steps into the next recorded batch once [`Player::frame`] has had this
    /// budget: how far the replay's time is past the state it shows. `None` if
    /// no batch is left by then.
    pub fn carried(&self, budget: u64) -> Option<u64> {
        let mut credit = self.credit.saturating_add(budget);
        for ev in &self.replay.events[self.next..] {
            if let Event::Advance(n) = *ev {
                if n > credit {
                    return Some(credit);
                }
                credit -= n;
            }
        }
        None
    }

    /// Actions for one frame that adds `budget` steps of credit. Unspent
    /// credit carries over (saturating at `u64::MAX`), so many small frames
    /// add up to a whole batch: 400 one-step frames run batches of 150 and
    /// 250 at frames 150 and 400. Edits due at the current boundary are
    /// always handed out (they cost no steps); whole batches follow while the
    /// credit covers them. A batch that does not fit waits, so ticks handed
    /// out never exceed the total budget given and a paused (zero-budget)
    /// frame never advances.
    pub fn frame(&mut self, budget: u64) -> Vec<Action> {
        self.credit = self.credit.saturating_add(budget);
        let mut out = Vec::new();
        while let Some(ev) = self.replay.events.get(self.next) {
            match *ev {
                Event::Edit(e) => out.push(Action::Edit(e)),
                Event::Move(m) => out.push(Action::Move(m)),
                Event::Moons(m) => out.push(Action::Moons(m)),
                Event::Advance(n) => {
                    if n > self.credit {
                        break;
                    }
                    // Validated records cannot overflow.
                    let Some(end) = self.tick.checked_add(n) else {
                        break;
                    };
                    out.push(Action::Advance {
                        start: self.tick,
                        steps: n,
                    });
                    self.credit -= n;
                    self.tick = end;
                }
            }
            self.next += 1;
        }
        out
    }
}

impl Player {
    /// Seek actions toward `target`: carried frame credit is dropped, then
    /// edits due at the current boundary and whole recorded batches that end
    /// at or before `target` are handed out, at most `max_steps` steps per
    /// call except that one batch always runs if it fits `target` (a
    /// recorded batch is never split). Edits recorded at the boundary where
    /// this stops are included, as linear playback includes them. Call
    /// repeatedly until [`Player::seek_done`]; nothing here depends on how
    /// the calls are spread over frames.
    pub fn seek_frame(&mut self, target: u64, max_steps: u64) -> Vec<Action> {
        self.seek_frame_weighted(target, max_steps, 0)
    }

    /// [`Player::seek_frame`] where each batch also costs `batch_cost` steps
    /// of the `max_work` budget (a dispatch's fixed cost), so many small
    /// recorded batches do not overrun a frame.
    pub fn seek_frame_weighted(
        &mut self,
        target: u64,
        max_work: u64,
        batch_cost: u64,
    ) -> Vec<Action> {
        self.seek_frame_capped(target, max_work, batch_cost, u64::MAX)
    }

    /// [`Player::seek_frame_weighted`] that also hands out at most
    /// `max_batches` batches per call (EXP-047 candidate A: an explicit
    /// per-frame dispatch budget). As with the work budget, one batch always
    /// runs if it fits `target`. Where the batches land does not depend on
    /// either budget.
    pub fn seek_frame_capped(
        &mut self,
        target: u64,
        max_work: u64,
        batch_cost: u64,
        max_batches: u64,
    ) -> Vec<Action> {
        let max_steps = max_work;
        self.credit = 0;
        let mut out = Vec::new();
        let mut spent = 0u64;
        let mut batches = 0u64;
        while let Some(ev) = self.replay.events.get(self.next) {
            match *ev {
                Event::Edit(e) => out.push(Action::Edit(e)),
                Event::Move(m) => out.push(Action::Move(m)),
                Event::Moons(m) => out.push(Action::Moons(m)),
                Event::Advance(n) => {
                    let Some(end) = self.tick.checked_add(n) else {
                        break;
                    };
                    let cost = n.saturating_add(batch_cost);
                    if end > target
                        || (spent > 0
                            && (spent.saturating_add(cost) > max_steps || batches >= max_batches))
                    {
                        break;
                    }
                    out.push(Action::Advance {
                        start: self.tick,
                        steps: n,
                    });
                    spent = spent.saturating_add(cost);
                    batches += 1;
                    self.tick = end;
                }
            }
            self.next += 1;
        }
        out
    }

    /// Go back to tick zero with no credit, as a fresh player of the same
    /// already-verified record (EXP-047 B: the backend restored its own
    /// tick-0 state, so the fixture is not regenerated).
    pub fn rewind(&mut self) {
        self.next = 0;
        self.tick = 0;
        self.credit = 0;
    }

    /// Event index and tick, to restore with [`Player::set_position`]
    /// (EXP-047 C keyframes).
    pub fn position(&self) -> (usize, u64) {
        (self.next, self.tick)
    }

    /// Resume at a position from [`Player::position`] of this record, with
    /// no credit.
    pub fn set_position(&mut self, (next, tick): (usize, u64)) {
        self.next = next;
        self.tick = tick;
        self.credit = 0;
    }

    /// True once no further recorded batch ends at or before `target` and
    /// no edit is due at the current boundary.
    pub fn seek_done(&self, target: u64) -> bool {
        match self.replay.events.get(self.next) {
            None => true,
            Some(Event::Edit(_) | Event::Move(_) | Event::Moons(_)) => false,
            Some(Event::Advance(n)) => self.tick.checked_add(*n).is_none_or(|end| end > target),
        }
    }
}

/// GPU dispatches for one batch of `steps` from tick `start`: split where the
/// 2³² phase clock wraps and at [`MAX_DISPATCH_STEPS`], as `RingSim::advance`
/// does. Yields `(start, steps)` pairs lazily. The absolute tick never wraps:
/// a batch ending past `u64::MAX` is refused.
pub fn dispatches(start: u64, steps: u64) -> Result<Dispatches, ReplayError> {
    if start.checked_add(steps).is_none() {
        return Err(ReplayError::DispatchOverflow { start, steps });
    }
    Ok(Dispatches { start, left: steps })
}

/// Iterator returned by [`dispatches`].
#[derive(Clone, Debug)]
pub struct Dispatches {
    start: u64,
    left: u64,
}

impl Iterator for Dispatches {
    type Item = (u64, u64);

    fn next(&mut self) -> Option<(u64, u64)> {
        if self.left == 0 {
            return None;
        }
        let room = PHASE_CLOCK_WRAP - self.start % PHASE_CLOCK_WRAP;
        let now = self.left.min(room).min(MAX_DISPATCH_STEPS);
        let item = (self.start, now);
        // Checked when the iterator was made: start + left fits in u64.
        self.start += now;
        self.left -= now;
        Some(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_receipt() {
        let mut rec = Recorder::new(
            Header::ring(3, 8).unwrap(),
            Receipt {
                revision: "abc".into(),
                backend: "cpu".into(),
                driver: String::new(),
            },
        )
        .unwrap();
        rec.advance(5).unwrap();
        assert!(rec.set_moon_mass(2e-5).unwrap());
        assert!(!rec.set_moon_mass(2e-5).unwrap());
        let r = rec.replay();
        let back = Replay::decode(&r.encode()).unwrap();
        assert_eq!(back, r);
        assert_eq!(back.final_tick(), 5);
        back.scenario().unwrap();
    }

    #[test]
    fn huge_event_count_is_refused_before_allocating() {
        let r = Recorder::new(Header::ring(3, 8).unwrap(), Receipt::default())
            .unwrap()
            .replay();
        let mut b = r.encode();
        let at = b.len() - 16;
        b[at..at + 8].copy_from_slice(&(MAX_EVENTS).to_le_bytes());
        assert!(matches!(
            Replay::decode(&b),
            Err(ReplayError::Truncated { .. })
        ));
    }

    #[test]
    fn dispatches_split_at_wrap() {
        let d: Vec<_> = dispatches(PHASE_CLOCK_WRAP - 3, 10).unwrap().collect();
        assert_eq!(d, vec![(PHASE_CLOCK_WRAP - 3, 3), (PHASE_CLOCK_WRAP, 7)]);
        let end: Vec<_> = dispatches(u64::MAX - 2, 2).unwrap().collect();
        assert_eq!(end, vec![(u64::MAX - 2, 2)]);
        assert_eq!(
            dispatches(u64::MAX - 1, 2).unwrap_err(),
            ReplayError::DispatchOverflow {
                start: u64::MAX - 1,
                steps: 2
            }
        );
    }

    #[test]
    fn zero_tracers_are_refused() {
        assert_eq!(Header::ring(3, 0), Err(ReplayError::ZeroTracers));
        let mut h = Header::ring(3, 8).unwrap();
        h.tracers = 0;
        assert_eq!(h.validate(), Err(ReplayError::ZeroTracers));
    }

    #[test]
    fn player_verifies_and_carries_credit() {
        let mut rec = Recorder::new(Header::ring(12, 8).unwrap(), Receipt::default()).unwrap();
        rec.advance(150).unwrap();
        rec.set_moon_mass(6e-5).unwrap();
        rec.advance(250).unwrap();
        let r = rec.replay();
        let (mut p, _) = Player::new(&r).unwrap();
        let mut ran = Vec::new();
        for frame in 1..=400u64 {
            for a in p.frame(1) {
                ran.push((frame, a));
            }
        }
        assert!(p.is_finished());
        assert_eq!(p.credit(), 0);
        assert_eq!(ran.len(), 3);
        assert_eq!(
            ran[0],
            (
                150,
                Action::Advance {
                    start: 0,
                    steps: 150
                }
            )
        );
        assert!(matches!(ran[1], (150, Action::Edit(_))));
        assert_eq!(
            ran[2],
            (
                400,
                Action::Advance {
                    start: 150,
                    steps: 250
                }
            )
        );

        let mut bad = r.clone();
        bad.header.dt *= 2.0;
        assert_eq!(
            Player::new(&bad).unwrap_err(),
            ReplayError::HeaderMismatch("timestep")
        );
        bad = r.clone();
        bad.header.initial_hash ^= 1;
        assert!(matches!(
            Player::new(&bad),
            Err(ReplayError::HashMismatch { .. })
        ));
    }
}
