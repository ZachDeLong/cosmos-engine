//! A ring run driven one frame at a time, either recording what happens or
//! replaying a saved record faithfully (ADR-031, OPUS-REPLAY Run 2).
//!
//! The session owns a simulation backend (the GPU ring in the viewer, the
//! CPU f64 reference in headless controls) and is the only path through
//! which that backend is stepped or edited, so the record holds exactly the
//! successful mass edits and nonzero advances the backend executed, at the
//! step boundaries where they happened.
//!
//! **Atomic rejection.** A recording call is validated against the
//! [`Recorder`] before the backend is touched. A rejected mass or a backend
//! that refuses an edit leaves both the simulation and the record unchanged.
//! [`Session::open`] decodes, validates and regenerates the fixture (initial
//! hash, timestep, moon mass) before it builds a backend, and returns a new
//! session: the caller's running session is never modified by a failed
//! open.
//!
//! **Halting.** If a backend fails part way through an advance, or a replayed
//! edit is refused, the simulation no longer matches any record. The session
//! halts: it refuses further steps and edits, and says why.
//!
//! **Several moons** (ADR-040). A run keeps its one moon and today's code until
//! something needs the moons to pull on each other. The session then records a
//! hand-over first. Moons that end by themselves, for example by merging, are
//! recorded as they happen, and a playback halts if they end differently.
//!
//! **Steps about the moons** (ADR-046). A new run tells its backend, before the
//! first step, to step tracers by the newest method it has once a moon is moved
//! or others join. A playback tells it the method in the file.
//!
//! Display scheduling stays outside: the caller decides each frame's step
//! budget from wall time; the session never reads a clock.

use crate::replay::{
    Action, Event, Header, MoonMove, Player, Receipt, Recorder, Replay, ReplayError, check_limit,
    check_reach, is_valid_mass,
};
use crate::run4::{MoonEvent, MoonState, Start, TracerMethod, hash_moons};
use crate::scenario::Scenario;
use std::fmt;
use std::sync::Arc;

mod rewind;
pub use rewind::{Later, Then};

/// A ring simulation the session can step and edit.
pub trait RingBackend {
    type Error: fmt::Display + From<&'static str>;

    /// Complete `steps` (never zero) whole fixed steps as one batch. On
    /// error the session halts.
    fn advance(&mut self, steps: u64) -> Result<(), Self::Error>;

    /// Set the moon mass at the current step boundary. Called only with a
    /// finite, non-negative mass whose bits differ from the current mass.
    /// On error the backend must be unchanged.
    fn set_moon_mass(&mut self, mass: f64) -> Result<(), Self::Error>;

    /// Place the moon on the orbit `m` describes at the current step
    /// boundary (ADR-037, ADR-038) and apply its [`CloseRule`](crate::replay::CloseRule)
    /// from now on. On error the backend must be unchanged.
    fn move_moon(&mut self, m: &MoonMove) -> Result<(), Self::Error>;

    /// Complete consecutive recorded batches with no edit between them, in
    /// order (seeks only). `ends_frame`: the last batch handed out in this
    /// presentation frame is among them. The default advances once per
    /// batch; a backend may replay them otherwise only if the result is
    /// bitwise the same (EXP-047).
    fn advance_batches(&mut self, batches: &[u64], ends_frame: bool) -> Result<(), Self::Error> {
        let _ = ends_frame;
        for &b in batches {
            self.advance(b)?;
        }
        Ok(())
    }

    /// Restore the backend's own copy of its tick-0 state (EXP-047 B).
    /// `Ok(false)`: no copy is kept, so the caller rebuilds instead.
    fn restore_start(&mut self) -> Result<bool, Self::Error> {
        Ok(false)
    }

    /// The moons, once they pull on each other (ADR-040). `None` while the run
    /// has its one moon, and always for a backend that knows no others.
    fn moons(&self) -> Option<Vec<MoonState>> {
        None
    }

    /// Where the one moon is now, exactly, to record a hand-over.
    fn first_moon(&self) -> Result<MoonState, Self::Error> {
        Err(ONE_MOON.into())
    }

    /// At tick 0: start with these moons instead of the ring's own.
    fn start_moons(&mut self, moons: &[MoonState]) -> Result<(), Self::Error> {
        let _ = moons;
        Err(ONE_MOON.into())
    }

    /// Step tracers by `method` once a moon is moved or others join. Called
    /// before that has happened, or at the start of a run that starts with
    /// several moons. An error means that this simulation does not have the
    /// method, and changes nothing.
    fn set_method(&mut self, method: TracerMethod) -> Result<(), Self::Error> {
        match method {
            TracerMethod::Kicks => Ok(()),
            TracerMethod::AboutMoons => Err(ONLY_KICKS.into()),
            TracerMethod::Solid => Err(NOT_SOLID.into()),
        }
    }

    /// Change the moons at the current step boundary. Never called with
    /// [`MoonEvent::Ended`]. On error the backend must be unchanged.
    fn moon_event(&mut self, e: &MoonEvent) -> Result<(), Self::Error> {
        let _ = e;
        Err(ONE_MOON.into())
    }

    /// The moons that ended since the last call, as [`MoonEvent::Ended`].
    fn take_ended(&mut self) -> Vec<MoonEvent> {
        Vec::new()
    }
}

const ONE_MOON: &str = "this simulation takes one moon only";
const NOT_SOLID: &str = "this simulation has no solid moons";
/// How a new run steps tracers if nobody asks for solid moons.
const NEWEST: TracerMethod = TracerMethod::AboutMoons;
const ONLY_KICKS: &str = "this simulation has no steps about a moon";

/// Why a session call was refused.
#[derive(Debug, PartialEq)]
pub enum SessionError<E> {
    /// The record refused the input (invalid mass, overflow, bad file...).
    Replay(ReplayError),
    /// The backend refused or failed.
    Backend(E),
    /// Edits are not accepted during faithful playback.
    Playback,
    /// This session does not record (for example a candidate kernel).
    NotRecorded(&'static str),
    /// An earlier backend failure stopped the session.
    Halted(String),
    /// Seeking needs a replayed run.
    NotPlayback,
}

impl<E: fmt::Display> fmt::Display for SessionError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionError::Replay(e) => write!(f, "{e}"),
            SessionError::Backend(e) => write!(f, "simulation refused: {e}"),
            SessionError::Playback => {
                write!(f, "edits are disabled while a saved run is replaying")
            }
            SessionError::NotRecorded(why) => write!(f, "this run is not recorded: {why}"),
            SessionError::Halted(why) => write!(f, "run stopped after an error: {why}"),
            SessionError::NotPlayback => write!(f, "only a replayed run can seek"),
        }
    }
}

impl<E: fmt::Display + fmt::Debug> std::error::Error for SessionError<E> {}

impl<E> From<ReplayError> for SessionError<E> {
    fn from(e: ReplayError) -> Self {
        SessionError::Replay(e)
    }
}

/// What a session is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Live run, every edit and advance recorded.
    Recording,
    /// Live run that cannot be saved, with the reason.
    Unrecorded(&'static str),
    /// Faithful playback of a saved record.
    Playback,
    /// A live run that has gone back: its own record is being replayed until it
    /// goes on from here (ADR-041).
    LookingBack,
}

/// What one call to [`Session::frame`] executed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    /// Whole steps completed.
    pub steps: u64,
    /// Batches (backend advances) run.
    pub batches: u64,
    /// Mass edits and moon moves applied.
    pub edits: u64,
}

enum State {
    Recording(Box<Recorder>),
    Unrecorded {
        reason: &'static str,
        tick: u64,
        moon_mass: f64,
    },
    Playback {
        player: Player,
        tick: u64,
        moon_mass: f64,
    },
}

/// A ring run: a backend plus the record of what it has done.
pub struct Session<B> {
    backend: B,
    state: State,
    halted: Option<String>,
    /// The recorder of a live run that has gone back.
    aside: Option<Box<Recorder>>,
}

impl<B: RingBackend> Session<B> {
    /// Start recording a fresh run, with the newest [`TracerMethod`] that the
    /// backend has. `backend` must have been built from the
    /// fixture `header` describes ([`Header::ring_scenario`] gives both).
    pub fn record(backend: B, header: Header, receipt: Receipt) -> Result<Self, ReplayError> {
        let rec = Recorder::new(header, receipt)?;
        Ok(Self::recording(backend, rec))
    }

    fn recording(mut backend: B, mut rec: Recorder) -> Self {
        if backend.set_method(NEWEST).is_ok() {
            rec.set_method(NEWEST);
        }
        Self {
            backend,
            state: State::Recording(Box::new(rec)),
            halted: None,
            aside: None,
        }
    }

    /// Step tracers by `method` in this run instead of by the newest. Possible
    /// until a moon is first moved or others join ([`Session::can_use_method`]).
    pub fn use_method(&mut self, method: TracerMethod) -> Result<(), SessionError<B::Error>> {
        self.check_running()?;
        let allowed = self.can_use_method();
        let rec = match &mut self.state {
            State::Recording(rec) => rec,
            State::Unrecorded { reason, .. } => return Err(SessionError::NotRecorded(reason)),
            State::Playback { .. } => return Err(SessionError::Playback),
        };
        if !allowed {
            let (seq, why) = (rec.tick(), "a moon has been moved already");
            return Err(ReplayError::InvalidMove { seq, why }.into());
        }
        let set = self.backend.set_method(method);
        set.map_err(SessionError::Backend)?;
        rec.set_method(method);
        Ok(())
    }

    /// Whether [`Session::use_method`] is possible now: in a recorded live run
    /// in which no moon has been moved yet and none has joined, because until
    /// then every method steps the same way. In one that starts with its own
    /// moons, only before anything has happened.
    pub fn can_use_method(&self) -> bool {
        match &self.state {
            State::Recording(rec) => rec.events().is_empty() || !rec.uses_method(),
            _ => false,
        }
    }

    /// How tracers are stepped in this run once a moon is moved or others join.
    pub fn method(&self) -> TracerMethod {
        match (&self.state, &self.aside) {
            // Before its first move the record itself does not say.
            (State::Recording(rec), _) | (_, Some(rec)) => rec.method(),
            (State::Playback { player, .. }, None) => player.replay().method(),
            (State::Unrecorded { .. }, None) => TracerMethod::Kicks,
        }
    }

    /// [`Session::record`] of a run that starts with `moons` instead of the
    /// ring's own. `preset` is a name to show.
    pub fn record_with_moons(
        mut backend: B,
        header: Header,
        receipt: Receipt,
        preset: &str,
        moons: Vec<MoonState>,
    ) -> Result<Self, SessionError<B::Error>> {
        let rec = Recorder::with_moons(header, receipt, preset, moons.clone())?;
        backend.start_moons(&moons).map_err(SessionError::Backend)?;
        Ok(Self::recording(backend, rec))
    }

    /// A live run that is not recorded, for configurations the record
    /// cannot describe. `moon_mass` is the backend's initial moon mass.
    pub fn unrecorded(backend: B, moon_mass: f64, reason: &'static str) -> Self {
        Self {
            backend,
            state: State::Unrecorded {
                reason,
                tick: 0,
                moon_mass,
            },
            halted: None,
            aside: None,
        }
    }

    /// Decode and verify `bytes`, then build a backend from the regenerated
    /// fixture with `build` and start faithful playback from tick zero.
    /// Every check runs before `build` is called; nothing outside the
    /// returned session is modified.
    pub fn open<F>(bytes: &[u8], build: F) -> Result<Self, SessionError<B::Error>>
    where
        F: FnOnce(&Replay, Scenario) -> Result<B, B::Error>,
    {
        let replay = Arc::new(Replay::decode(bytes)?);
        Self::play(replay, build)
    }

    /// Start faithful playback of an already decoded record (for example to
    /// restart a replay from tick zero).
    pub fn play<F>(replay: Arc<Replay>, build: F) -> Result<Self, SessionError<B::Error>>
    where
        F: FnOnce(&Replay, Scenario) -> Result<B, B::Error>,
    {
        Self::play_made(replay, |r| {
            let scenario = r.scenario()?;
            let backend = build(r, scenario).map_err(SessionError::Backend)?;
            Ok((*r.header(), backend))
        })
    }

    /// [`Session::play`] with a backend whose ring was not made from a
    /// [`Scenario`]. `make` also returns the header of the ring it made, which
    /// has to be the record's.
    pub fn play_made<F>(replay: Arc<Replay>, make: F) -> Result<Self, SessionError<B::Error>>
    where
        F: FnOnce(&Replay) -> Result<(Header, B), SessionError<B::Error>>,
    {
        // EXP-050: the record format allows any u64 tick, but no session
        // runs past the last tick the GPU step clock supports. Refused
        // before the fixture or the backend is built.
        check_limit(0, replay.final_tick())?;
        replay.header().validate()?;
        let player = Player::unchecked(replay);
        let (made, mut backend) = make(player.replay())?;
        player.replay().header().check(&made)?;
        let method = player.replay().method();
        backend.set_method(method).map_err(SessionError::Backend)?;
        if let Some(Start::Moons(list)) = player.replay().several().map(|s| &s.start) {
            backend.start_moons(list).map_err(SessionError::Backend)?;
        }
        let moon_mass = player.replay().header().moon_mass;
        Ok(Self {
            backend,
            state: State::Playback {
                player,
                tick: 0,
                moon_mass,
            },
            halted: None,
            aside: None,
        })
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Mutable backend access for an unrecorded run only (for example a
    /// benchmark that steps the simulation itself). Recording and playback
    /// sessions return `None`, so nothing can step them behind the record.
    pub fn unrecorded_backend_mut(&mut self) -> Option<&mut B> {
        match self.state {
            State::Unrecorded { .. } => Some(&mut self.backend),
            _ => None,
        }
    }

    pub fn mode(&self) -> Mode {
        match &self.state {
            State::Recording(_) => Mode::Recording,
            State::Unrecorded { reason, .. } => Mode::Unrecorded(reason),
            State::Playback { .. } if self.aside.is_some() => Mode::LookingBack,
            State::Playback { .. } => Mode::Playback,
        }
    }

    /// Steps completed through this session.
    pub fn tick(&self) -> u64 {
        match &self.state {
            State::Recording(r) => r.tick(),
            State::Unrecorded { tick, .. } | State::Playback { tick, .. } => *tick,
        }
    }

    /// Every moon, once they pull on each other; `None` in a run with the
    /// ring's one moon.
    pub fn moons(&self) -> Option<Vec<MoonState>> {
        self.backend.moons()
    }

    /// Moon mass in effect, in a run with one moon.
    pub fn moon_mass(&self) -> f64 {
        match &self.state {
            State::Recording(r) => r.moon_mass(),
            State::Unrecorded { moon_mass, .. } | State::Playback { moon_mass, .. } => *moon_mass,
        }
    }

    /// Why the session stopped, if it did.
    pub fn halted(&self) -> Option<&str> {
        self.halted.as_deref()
    }

    /// The player during playback (progress, credit, next batch).
    pub fn player(&self) -> Option<&Player> {
        match &self.state {
            State::Playback { player, .. } => Some(player),
            _ => None,
        }
    }

    /// True once a playback has handed out its last event.
    pub fn is_finished(&self) -> bool {
        self.player().is_some_and(Player::is_finished)
    }

    /// The record: what has been recorded so far, or the record being
    /// replayed (unchanged by playback).
    pub fn replay(&self) -> Result<Replay, SessionError<B::Error>> {
        match &self.state {
            State::Recording(r) => Ok(self.recorded(r)),
            State::Playback { player, .. } => Ok((**player.replay()).clone()),
            State::Unrecorded { reason, .. } => Err(SessionError::NotRecorded(reason)),
        }
    }

    fn recorded(&self, r: &Recorder) -> Replay {
        let mut replay = r.replay();
        if let Some(moons) = self.backend.moons() {
            replay.set_final_moons(&moons);
        }
        replay
    }

    /// Encoded record, ready to write to a file.
    pub fn encode(&self) -> Result<Vec<u8>, SessionError<B::Error>> {
        match &self.state {
            State::Recording(r) => Ok(self.recorded(r).encode()),
            State::Playback { player, .. } => Ok(player.replay().encode()),
            State::Unrecorded { reason, .. } => Err(SessionError::NotRecorded(reason)),
        }
    }

    /// Steps the next [`Session::frame`] with this budget would complete.
    pub fn steps_due(&self, budget: u64) -> u64 {
        if self.halted.is_some() {
            return 0;
        }
        match &self.state {
            State::Recording(_) | State::Unrecorded { .. } => budget,
            State::Playback { player, .. } => player.steps_due(budget),
        }
    }

    fn check_running(&self) -> Result<(), SessionError<B::Error>> {
        match &self.halted {
            Some(why) => Err(SessionError::Halted(why.clone())),
            None => Ok(()),
        }
    }

    /// Change the moon mass at the current step boundary (live runs only).
    /// Returns `Ok(false)` for a no-op. On any error the simulation and the
    /// record are unchanged.
    pub fn edit_moon_mass(&mut self, mass: f64) -> Result<bool, SessionError<B::Error>> {
        self.check_running()?;
        match &mut self.state {
            State::Recording(rec) => {
                if !rec.check_moon_mass(mass)? {
                    return Ok(false);
                }
                self.backend
                    .set_moon_mass(mass)
                    .map_err(SessionError::Backend)?;
                let recorded = rec.set_moon_mass(mass)?;
                debug_assert!(recorded);
                Ok(true)
            }
            State::Unrecorded {
                moon_mass, tick, ..
            } => {
                if !is_valid_mass(mass) {
                    return Err(SessionError::Replay(ReplayError::InvalidMass {
                        seq: *tick,
                        bits: mass.to_bits(),
                    }));
                }
                if mass.to_bits() == moon_mass.to_bits() {
                    return Ok(false);
                }
                self.backend
                    .set_moon_mass(mass)
                    .map_err(SessionError::Backend)?;
                *moon_mass = mass;
                Ok(true)
            }
            State::Playback { .. } => Err(SessionError::Playback),
        }
    }

    /// Place the moon at `pos` (planet-centred, in the ring plane) moving at
    /// `vel` at the current step boundary. Recorded live runs only. On any
    /// error the simulation and the record are unchanged.
    pub fn place_moon(
        &mut self,
        pos: [f64; 2],
        vel: [f64; 2],
    ) -> Result<MoonMove, SessionError<B::Error>> {
        self.check_running()?;
        match &mut self.state {
            State::Recording(rec) if rec.is_solid() => {
                Err(SessionError::Replay(ReplayError::InvalidMove {
                    seq: rec.tick(),
                    why: "a solid moon is thrown by its number",
                }))
            }
            State::Recording(rec) => {
                let m = rec.check_place(pos, vel)?;
                self.backend.move_moon(&m).map_err(SessionError::Backend)?;
                Ok(rec.place_moon(pos, vel)?)
            }
            State::Unrecorded { reason, .. } => Err(SessionError::NotRecorded(reason)),
            State::Playback { .. } => Err(SessionError::Playback),
        }
    }

    /// [`Session::place_moon`] on the circular orbit through `pos`, which is not
    /// farther out than 1.
    pub fn move_moon(&mut self, pos: [f64; 2]) -> Result<MoonMove, SessionError<B::Error>> {
        check_reach(self.tick(), pos, TracerMethod::Kicks)?;
        self.place_moon(pos, MoonMove::circular(0, pos, self.moon_mass()).vel)
    }

    /// Let the moon go at `pos` with `push` added to the circular velocity,
    /// scaled back if needed ([`MoonMove::thrown`]). Not from farther out than 1.
    pub fn throw_moon(
        &mut self,
        pos: [f64; 2],
        push: [f64; 2],
    ) -> Result<MoonMove, SessionError<B::Error>> {
        check_reach(self.tick(), pos, TracerMethod::Kicks)?;
        self.place_moon(pos, MoonMove::thrown(0, pos, push, self.moon_mass()).vel)
    }

    /// Whether ring particles splash off the moons once one has been thrown.
    pub fn is_solid(&self) -> bool {
        self.method() == TracerMethod::Solid
    }

    /// Let ring particles splash off the moons, or not (ADR-043), as far as
    /// [`Session::can_use_method`] says. With it on, the first throw is a
    /// hand-over.
    pub fn set_solid(&mut self, on: bool) -> Result<(), SessionError<B::Error>> {
        self.check_running()?;
        if on == self.is_solid() {
            return Ok(());
        }
        if on {
            return self.use_method(TracerMethod::Solid);
        }
        self.use_method(NEWEST)
            .or_else(|_| self.use_method(TracerMethod::Kicks))
    }

    /// Change the moons at the current step boundary, in a recorded live run.
    /// If the run still has its one moon, the hand-over comes first. On an
    /// error in the changes nothing has happened.
    fn change_moons(&mut self, changes: &[MoonEvent]) -> Result<(), SessionError<B::Error>> {
        self.check_running()?;
        let rec = match &mut self.state {
            State::Recording(rec) => rec,
            State::Unrecorded { reason, .. } => return Err(SessionError::NotRecorded(reason)),
            State::Playback { .. } => return Err(SessionError::Playback),
        };
        let mut events = Vec::new();
        if !rec.has_several() {
            let first = self.backend.first_moon().map_err(SessionError::Backend)?;
            let tick = rec.tick();
            events.push(MoonEvent::HandOver { tick, first });
        }
        events.extend_from_slice(changes);
        rec.check_moon_events(&events)?;
        for (k, e) in events.iter().enumerate() {
            if let Err(err) = self.backend.moon_event(e) {
                if k > 0 {
                    self.halted = Some(format!("changing the moons failed: {err}"));
                }
                return Err(SessionError::Backend(err));
            }
            rec.moon_event(*e)?;
        }
        Ok(())
    }

    /// The number that the next moon will get, if one can be put in now.
    pub fn next_moon(&self) -> u32 {
        match &self.state {
            State::Recording(rec) => rec.next_moon(),
            _ => 0,
        }
    }

    /// Add a moon at `pos` on the circular orbit there with `push` added, as
    /// [`Session::throw_moon`] does. Returns its number.
    pub fn add_moon(
        &mut self,
        mass: f64,
        pos: [f64; 2],
        push: [f64; 2],
    ) -> Result<u32, SessionError<B::Error>> {
        let tick = self.tick();
        let id = self.next_moon();
        let vel = MoonMove::thrown(tick, pos, push, mass).vel;
        let moon = MoonState { id, mass, pos, vel };
        self.change_moons(&[MoonEvent::Add { tick, moon }])?;
        Ok(id)
    }

    /// The ring's optical depth for what splashes off solid moons, or 0 if that
    /// passes through it.
    pub fn density(&self) -> f64 {
        match &self.state {
            State::Recording(rec) => rec.density(),
            State::Playback { player, .. } => {
                let happened = &player.replay().events()[..player.position().0];
                let last = happened.iter().rev().find_map(|e| match e {
                    Event::Moons(MoonEvent::Density { depth, .. }) => Some(*depth),
                    _ => None,
                });
                last.unwrap_or(0.0)
            }
            State::Unrecorded { .. } => 0.0,
        }
    }

    /// Let what splashes off solid moons hit a ring of the optical depth `depth`
    /// from now on, or with 0 pass through it (ADR-048). Only once a solid moon
    /// has been thrown. Returns whether that changes anything.
    pub fn set_density(&mut self, depth: f64) -> Result<bool, SessionError<B::Error>> {
        let tick = self.tick();
        let refuse = |why| Err(ReplayError::InvalidMove { seq: tick, why }.into());
        if !self.is_solid() {
            return refuse("only what splashes off a solid moon can hit the ring");
        }
        if matches!(&self.state, State::Recording(rec) if !rec.has_several()) {
            return refuse("no moon has been thrown yet");
        }
        // One way to write 0.
        let depth = depth + 0.0;
        if depth.to_bits() == self.density().to_bits() {
            return Ok(false);
        }
        self.change_moons(&[MoonEvent::Density { tick, depth }])?;
        Ok(true)
    }

    /// Two moons that became moon `id` have broken: `left` is what holds together of them,
    /// the largest first, with mass, place and speed. Without any the moon is gone.
    pub fn break_moon(
        &mut self,
        id: u32,
        left: &[(f64, [f64; 2], [f64; 2])],
    ) -> Result<(), SessionError<B::Error>> {
        let tick = self.tick();
        let next = self.next_moon();
        let mut events = vec![];
        for (k, &(mass, pos, vel)) in (0..).zip(left) {
            let id = if k == 0 { id } else { next + k - 1 };
            let moon = MoonState { id, mass, pos, vel };
            events.push(match k {
                0 => MoonEvent::Left { tick, moon },
                _ => MoonEvent::Split { tick, moon },
            });
        }
        if events.is_empty() {
            events.push(MoonEvent::Remove { tick, id });
        }
        self.change_moons(&events)
    }

    /// Take moon `id` out of the run.
    pub fn remove_moon(&mut self, id: u32) -> Result<(), SessionError<B::Error>> {
        let tick = self.tick();
        self.change_moons(&[MoonEvent::Remove { tick, id }])
    }

    /// [`Session::edit_moon_mass`] for moon `id`. The ring's one moon is 0.
    pub fn edit_mass_of(&mut self, id: u32, after: f64) -> Result<bool, SessionError<B::Error>> {
        let before = match &self.state {
            State::Recording(rec) if rec.has_several() => rec.mass_of(id),
            _ if id == 0 => return self.edit_moon_mass(after),
            _ => None,
        };
        if before.map(f64::to_bits) == Some(after.to_bits()) {
            return Ok(false);
        }
        self.change_moons(&[MoonEvent::Mass {
            tick: self.tick(),
            id,
            before: before.unwrap_or(0.0),
            after,
        }])?;
        Ok(true)
    }

    /// [`Session::throw_moon`] for moon `id`. The ring's one moon is 0.
    pub fn throw_moon_of(
        &mut self,
        id: u32,
        pos: [f64; 2],
        push: [f64; 2],
    ) -> Result<(), SessionError<B::Error>> {
        let mass = match &self.state {
            State::Recording(rec) if rec.has_several() || rec.is_solid() => {
                rec.mass_of(id).unwrap_or(0.0)
            }
            _ if id == 0 => return self.throw_moon(pos, push).map(|_| ()),
            _ => 0.0,
        };
        let tick = self.tick();
        check_reach(tick, pos, TracerMethod::Kicks)?;
        let vel = MoonMove::thrown(tick, pos, push, mass).vel;
        self.change_moons(&[MoonEvent::Move { tick, id, pos, vel }])
    }

    /// Put moon `id` at `pos` with exactly the velocity `vel`. Unlike a throw this
    /// may start farther out than 1, if the orbit comes within 1.1 (ADR-053).
    /// The ring's one moon is 0.
    pub fn steer_moon(
        &mut self,
        id: u32,
        pos: [f64; 2],
        vel: [f64; 2],
    ) -> Result<(), SessionError<B::Error>> {
        let several =
            matches!(&self.state, State::Recording(rec) if rec.has_several() || rec.is_solid());
        if id == 0 && !several {
            return self.place_moon(pos, vel).map(|_| ());
        }
        let tick = self.tick();
        self.change_moons(&[MoonEvent::Move { tick, id, pos, vel }])
    }

    /// At the end of a record the moons must be exactly where they were.
    fn check_end(&mut self, done: &Frame) -> Result<(), SessionError<B::Error>> {
        let State::Playback { player, .. } = &self.state else {
            return Ok(());
        };
        let Some(several) = player.replay().several() else {
            return Ok(());
        };
        if !player.is_finished() || done.steps + done.edits == 0 {
            return Ok(());
        }
        let moons = self.backend.moons().unwrap_or_default();
        if hash_moons(&moons) == several.moons_hash {
            return Ok(());
        }
        let why = "the moons did not end where the file says".to_string();
        self.halted = Some(why.clone());
        Err(SessionError::Halted(why))
    }

    /// Run one presentation frame with a budget of `budget` steps.
    ///
    /// A live run completes exactly `budget` steps as one batch (zero does
    /// nothing). A playback adds `budget` to its credit and runs the edits
    /// and whole recorded batches it can afford ([`Player::frame`]); with a
    /// zero budget it still applies edits due at the current boundary.
    pub fn frame(&mut self, budget: u64) -> Result<Frame, SessionError<B::Error>> {
        self.check_running()?;
        let mut done = Frame::default();
        match &mut self.state {
            State::Recording(rec) => {
                if budget == 0 {
                    return Ok(done);
                }
                // EXP-050: the limit first, before the recorder or backend.
                check_limit(rec.tick(), budget)?;
                rec.check_advance(budget)?;
                if let Err(e) = self.backend.advance(budget) {
                    self.halted = Some(format!("advance of {budget} steps failed: {e}"));
                    return Err(SessionError::Backend(e));
                }
                rec.advance(budget)?;
                for e in self.backend.take_ended() {
                    if let Err(e) = rec.moon_event(e) {
                        self.halted = Some(format!("the end of a moon was not recorded: {e}"));
                        return Err(e.into());
                    }
                }
                done.steps = budget;
                done.batches = 1;
            }
            State::Unrecorded { tick, .. } => {
                if budget == 0 {
                    return Ok(done);
                }
                // EXP-050: also refuses u64 overflow.
                let end = check_limit(*tick, budget)?;
                if let Err(e) = self.backend.advance(budget) {
                    self.halted = Some(format!("advance of {budget} steps failed: {e}"));
                    return Err(SessionError::Backend(e));
                }
                *tick = end;
                done.steps = budget;
                done.batches = 1;
            }
            State::Playback {
                player,
                tick,
                moon_mass,
            } => {
                let saved = player.clone();
                let actions = player.frame(budget);
                if let Err(e) = check_actions(*tick, &actions) {
                    *player = saved;
                    return Err(e.into());
                }
                apply(
                    &mut self.backend,
                    &mut self.halted,
                    tick,
                    moon_mass,
                    actions,
                    &mut done,
                )?;
                self.check_end(&done)?;
            }
        }
        Ok(done)
    }

    /// Playback only: move toward tick `target` in whole recorded batches,
    /// at most `max_steps` steps this call (one batch always runs if it fits
    /// `target`), dropping carried frame credit ([`Player::seek_frame`]).
    /// Edits recorded at the boundary reached are applied. A target behind
    /// the current tick needs a fresh playback from the fixture first
    /// ([`Session::play`]); here it does nothing. Call until
    /// [`Session::seek_done`].
    pub fn seek_toward(
        &mut self,
        target: u64,
        max_steps: u64,
    ) -> Result<Frame, SessionError<B::Error>> {
        self.seek_toward_weighted(target, max_steps, 0)
    }

    /// [`Session::seek_toward`] where each batch also costs `batch_cost`
    /// steps of the `max_work` budget ([`Player::seek_frame_weighted`]).
    /// Where the batches land does not depend on the weights.
    pub fn seek_toward_weighted(
        &mut self,
        target: u64,
        max_work: u64,
        batch_cost: u64,
    ) -> Result<Frame, SessionError<B::Error>> {
        self.check_running()?;
        let mut done = Frame::default();
        match &mut self.state {
            State::Playback {
                player,
                tick,
                moon_mass,
            } => {
                let saved = player.clone();
                let actions = player.seek_frame_weighted(target, max_work, batch_cost);
                if let Err(e) = check_actions(*tick, &actions) {
                    *player = saved;
                    return Err(e.into());
                }
                apply(
                    &mut self.backend,
                    &mut self.halted,
                    tick,
                    moon_mass,
                    actions,
                    &mut done,
                )?;
                self.check_end(&done)?;
                Ok(done)
            }
            _ => Err(SessionError::NotPlayback),
        }
    }

    /// [`Session::seek_toward_weighted`] with at most `max_batches` batches
    /// this call (EXP-047 A), and consecutive batches between edits handed
    /// to [`RingBackend::advance_batches`] as groups (EXP-047 A′, D, F).
    /// Landings and edits are exactly those of `seek_toward_weighted`.
    pub fn seek_toward_capped(
        &mut self,
        target: u64,
        max_work: u64,
        batch_cost: u64,
        max_batches: u64,
    ) -> Result<Frame, SessionError<B::Error>> {
        self.check_running()?;
        let mut done = Frame::default();
        match &mut self.state {
            State::Playback {
                player,
                tick,
                moon_mass,
            } => {
                let saved = player.clone();
                let actions = player.seek_frame_capped(target, max_work, batch_cost, max_batches);
                if let Err(e) = check_actions(*tick, &actions) {
                    *player = saved;
                    return Err(e.into());
                }
                apply_grouped(
                    &mut self.backend,
                    &mut self.halted,
                    tick,
                    moon_mass,
                    actions,
                    &mut done,
                )?;
                self.check_end(&done)?;
                Ok(done)
            }
            _ => Err(SessionError::NotPlayback),
        }
    }

    /// Playback only: return to tick zero by the backend's own tick-0 copy
    /// (EXP-047 B), as [`Session::play`] of the same record would start.
    /// `Ok(false)` if the backend keeps no copy (nothing changed).
    pub fn rewind(&mut self) -> Result<bool, SessionError<B::Error>> {
        self.check_running()?;
        match &mut self.state {
            State::Playback {
                player,
                tick,
                moon_mass,
            } => {
                let restored = match self.backend.restore_start() {
                    Ok(r) => r,
                    Err(e) => {
                        self.halted = Some(format!("restoring the tick-0 state failed: {e}"));
                        return Err(SessionError::Backend(e));
                    }
                };
                if restored {
                    player.rewind();
                    *tick = 0;
                    *moon_mass = player.replay().header().moon_mass;
                }
                Ok(restored)
            }
            _ => Err(SessionError::NotPlayback),
        }
    }

    /// Playback only: the player's position and the moon mass in effect,
    /// to resume with [`Session::restore_position`] (EXP-047 C keyframes).
    pub fn playback_position(&self) -> Option<((usize, u64), f64)> {
        match &self.state {
            State::Playback {
                player, moon_mass, ..
            } => Some((player.position(), *moon_mass)),
            _ => None,
        }
    }

    /// Playback only: the backend, to copy its state into a keyframe. The
    /// caller must not step or edit it (that would leave the record).
    pub fn playback_backend_mut(&mut self) -> Option<&mut B> {
        match self.state {
            State::Playback { .. } => Some(&mut self.backend),
            _ => None,
        }
    }

    /// The backend, for whoever puts all of it aside while nobody looks and brings it
    /// back as it was before anything else is done here.
    pub fn waiting_backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Playback only: let `restore` put the backend back into the state it
    /// had at `pos` (from [`Session::playback_position`] of this record);
    /// if it reports success, the player resumes there with `moon_mass`.
    /// `Ok(false)` from `restore` must leave the backend unchanged.
    pub fn restore_position<F>(
        &mut self,
        pos: (usize, u64),
        moon_mass: f64,
        restore: F,
    ) -> Result<bool, SessionError<B::Error>>
    where
        F: FnOnce(&mut B) -> Result<bool, B::Error>,
    {
        self.check_running()?;
        match &mut self.state {
            State::Playback {
                player,
                tick,
                moon_mass: m,
            } => {
                let ok = match restore(&mut self.backend) {
                    Ok(ok) => ok,
                    Err(e) => {
                        self.halted = Some(format!("restoring a keyframe failed: {e}"));
                        return Err(SessionError::Backend(e));
                    }
                };
                if ok {
                    player.set_position(pos);
                    *tick = pos.1;
                    *m = moon_mass;
                }
                Ok(ok)
            }
            _ => Err(SessionError::NotPlayback),
        }
    }

    /// True when a playback has reached the last boundary at or before
    /// `target` with its edits applied (always true for a live run).
    pub fn seek_done(&self, target: u64) -> bool {
        match &self.state {
            State::Playback { player, .. } => player.seek_done(target),
            _ => true,
        }
    }
}

/// EXP-050: check a whole request of playback actions against the limit
/// before any of it runs (edits included), so a refusal leaves the backend,
/// the tick and (restored by the caller) the player as they were.
fn check_actions(start: u64, actions: &[Action]) -> Result<(), ReplayError> {
    let mut t = start;
    for a in actions {
        if let Action::Advance { steps, .. } = *a {
            t = check_limit(t, steps)?;
        }
    }
    Ok(())
}

/// Follow one recorded change of the moons, or compare a recorded end with
/// `due`, the ends that happened in the last advance.
fn apply_moons<B: RingBackend>(
    backend: &mut B,
    halted: &mut Option<String>,
    due: &mut Vec<MoonEvent>,
    e: &MoonEvent,
    done: &mut Frame,
) -> Result<(), SessionError<B::Error>> {
    if let MoonEvent::Ended { .. } = e {
        if due.first() != Some(e) {
            let why = format!("the file says {e:?}, which did not happen again");
            *halted = Some(why.clone());
            return Err(SessionError::Halted(why));
        }
        due.remove(0);
        return Ok(());
    }
    nothing_due(halted, due)?;
    if let Err(err) = backend.moon_event(e) {
        *halted = Some(format!("replayed {e:?} failed: {err}"));
        return Err(SessionError::Backend(err));
    }
    done.edits += 1;
    Ok(())
}

/// A moon that ended must be in the file.
fn nothing_due<E>(halted: &mut Option<String>, due: &[MoonEvent]) -> Result<(), SessionError<E>> {
    let Some(e) = due.first() else {
        return Ok(());
    };
    let why = format!("{e:?} is not in the file");
    *halted = Some(why.clone());
    Err(SessionError::Halted(why))
}

/// [`apply`], with each run of consecutive advances handed to the backend as
/// one [`RingBackend::advance_batches`] call.
fn apply_grouped<B: RingBackend>(
    backend: &mut B,
    halted: &mut Option<String>,
    tick: &mut u64,
    moon_mass: &mut f64,
    actions: Vec<Action>,
    done: &mut Frame,
) -> Result<(), SessionError<B::Error>> {
    let last_advance = actions
        .iter()
        .rposition(|a| matches!(a, Action::Advance { .. }));
    let mut i = 0;
    let mut due = Vec::new();
    while i < actions.len() {
        match actions[i] {
            Action::Moons(e) => {
                apply_moons(backend, halted, &mut due, &e, done)?;
                i += 1;
            }
            Action::Edit(e) => {
                if let Err(err) = backend.set_moon_mass(e.after) {
                    *halted = Some(format!(
                        "replayed edit at tick {} to mass {:e} failed: {err}",
                        e.tick, e.after
                    ));
                    return Err(SessionError::Backend(err));
                }
                *moon_mass = e.after;
                done.edits += 1;
                i += 1;
            }
            Action::Move(m) => {
                if let Err(err) = backend.move_moon(&m) {
                    *halted = Some(format!(
                        "replayed moon move at tick {} failed: {err}",
                        m.tick
                    ));
                    return Err(SessionError::Backend(err));
                }
                done.edits += 1;
                i += 1;
            }
            Action::Advance { start, .. } => {
                nothing_due(halted, &due)?;
                debug_assert_eq!(start, *tick);
                let mut j = i;
                let mut group = Vec::new();
                while let Some(Action::Advance { steps, .. }) = actions.get(j) {
                    group.push(*steps);
                    j += 1;
                }
                let ends_frame = last_advance.is_some_and(|l| l < j);
                if let Err(err) = backend.advance_batches(&group, ends_frame) {
                    *halted = Some(format!("replayed batches from tick {start} failed: {err}"));
                    return Err(SessionError::Backend(err));
                }
                due = backend.take_ended();
                let steps: u64 = group.iter().sum();
                *tick = start + steps;
                done.steps += steps;
                done.batches += group.len() as u64;
                i = j;
            }
        }
    }
    nothing_due(halted, &due)
}

/// Execute playback actions on the backend, halting the session on failure.
fn apply<B: RingBackend>(
    backend: &mut B,
    halted: &mut Option<String>,
    tick: &mut u64,
    moon_mass: &mut f64,
    actions: Vec<Action>,
    done: &mut Frame,
) -> Result<(), SessionError<B::Error>> {
    let mut due = Vec::new();
    for action in actions {
        match action {
            Action::Moons(e) => apply_moons(backend, halted, &mut due, &e, done)?,
            Action::Edit(e) => {
                if let Err(err) = backend.set_moon_mass(e.after) {
                    *halted = Some(format!(
                        "replayed edit at tick {} to mass {:e} failed: {err}",
                        e.tick, e.after
                    ));
                    return Err(SessionError::Backend(err));
                }
                *moon_mass = e.after;
                done.edits += 1;
            }
            Action::Move(m) => {
                if let Err(err) = backend.move_moon(&m) {
                    *halted = Some(format!(
                        "replayed moon move at tick {} failed: {err}",
                        m.tick
                    ));
                    return Err(SessionError::Backend(err));
                }
                done.edits += 1;
            }
            Action::Advance { start, steps } => {
                nothing_due(halted, &due)?;
                debug_assert_eq!(start, *tick);
                if let Err(err) = backend.advance(steps) {
                    *halted = Some(format!(
                        "replayed batch of {steps} steps from tick {start} failed: {err}"
                    ));
                    return Err(SessionError::Backend(err));
                }
                due = backend.take_ended();
                *tick = start + steps;
                done.steps += steps;
                done.batches += 1;
            }
        }
    }
    nothing_due(halted, &due)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::{Event, MassEdit};

    /// Logs what the session asked for; can be told to fail.
    #[derive(Default, Debug)]
    struct Log {
        calls: Vec<Event>,
        tick: u64,
        mass: f64,
        refuse_mass_above: Option<f64>,
        fail_advance_at: Option<u64>,
        refuse_moves: bool,
        /// Steps tracers by any method, and not only by kicks.
        any_method: bool,
    }

    impl RingBackend for Log {
        type Error = String;
        fn advance(&mut self, steps: u64) -> Result<(), String> {
            assert!(steps > 0);
            if self.fail_advance_at.is_some_and(|t| t == self.tick) {
                return Err("device lost".into());
            }
            self.tick += steps;
            self.calls.push(Event::Advance(steps));
            Ok(())
        }
        fn set_moon_mass(&mut self, mass: f64) -> Result<(), String> {
            assert!(is_valid_mass(mass) && mass.to_bits() != self.mass.to_bits());
            if self.refuse_mass_above.is_some_and(|m| mass > m) {
                return Err("unbound moon".into());
            }
            self.calls.push(Event::Edit(MassEdit {
                tick: self.tick,
                before: self.mass,
                after: mass,
            }));
            self.mass = mass;
            Ok(())
        }
        fn move_moon(&mut self, m: &MoonMove) -> Result<(), String> {
            assert_eq!(m.tick, self.tick);
            if self.refuse_moves {
                return Err("unbound moon".into());
            }
            self.calls.push(Event::Move(*m));
            Ok(())
        }
        fn set_method(&mut self, method: TracerMethod) -> Result<(), String> {
            match self.any_method || method == TracerMethod::Kicks {
                true => Ok(()),
                false => Err(ONLY_KICKS.into()),
            }
        }
        fn first_moon(&self) -> Result<MoonState, String> {
            let MoonMove { pos, vel, .. } = MoonMove::circular(0, [1.0, 0.0], self.mass);
            let (id, mass) = (0, self.mass);
            Ok(MoonState { id, mass, pos, vel })
        }
        fn moon_event(&mut self, e: &MoonEvent) -> Result<(), String> {
            self.calls.push(Event::Moons(*e));
            Ok(())
        }
    }

    fn live(seed: u64) -> Session<Log> {
        let header = Header::ring(seed, 16).unwrap();
        let log = Log {
            mass: header.moon_mass,
            ..Default::default()
        };
        Session::record(log, header, Receipt::default()).unwrap()
    }

    fn open(bytes: &[u8]) -> Result<Session<Log>, SessionError<String>> {
        Session::open(bytes, |r, sc| {
            assert_eq!(sc.state.tracers.len() as u64, r.header().tracers);
            Ok(Log {
                mass: r.header().moon_mass,
                ..Default::default()
            })
        })
    }

    #[test]
    fn backend_sees_exactly_the_record() {
        let mut s = live(12);
        s.frame(0).unwrap();
        s.frame(150).unwrap();
        assert!(s.edit_moon_mass(6e-5).unwrap());
        assert!(!s.edit_moon_mass(6e-5).unwrap());
        s.frame(250).unwrap();
        let r = s.replay().unwrap();
        assert_eq!(s.backend().calls, r.events());
        assert_eq!(r.final_tick(), 400);
    }

    #[test]
    fn rejected_edits_change_nothing() {
        let mut s = live(1);
        s.backend.refuse_mass_above = Some(1.0);
        s.frame(10).unwrap();
        let before = s.encode().unwrap();
        for bad in [f64::NAN, -1e-5, -0.0, f64::INFINITY] {
            assert!(matches!(
                s.edit_moon_mass(bad),
                Err(SessionError::Replay(ReplayError::InvalidMass { .. }))
            ));
        }
        assert_eq!(
            s.edit_moon_mass(2.0),
            Err(SessionError::Backend("unbound moon".into()))
        );
        assert_eq!(s.encode().unwrap(), before);
        assert_eq!(s.backend().calls, vec![Event::Advance(10)]);
        assert_eq!(s.moon_mass().to_bits(), 1e-5f64.to_bits());
        // Still running: a later valid edit is recorded.
        assert!(s.edit_moon_mass(0.0).unwrap());
        assert_eq!(s.backend().calls, s.replay().unwrap().events());
    }

    #[test]
    fn failed_advance_halts_without_recording() {
        let mut s = live(1);
        s.backend.fail_advance_at = Some(5);
        s.frame(5).unwrap();
        assert!(matches!(s.frame(3), Err(SessionError::Backend(_))));
        assert!(s.halted().is_some());
        assert!(matches!(s.frame(1), Err(SessionError::Halted(_))));
        assert!(matches!(
            s.edit_moon_mass(0.0),
            Err(SessionError::Halted(_))
        ));
        assert_eq!(s.replay().unwrap().events(), &[Event::Advance(5)]);
        assert_eq!(s.steps_due(10), 0);
    }

    #[test]
    fn open_rejects_bad_files_before_building_and_leaves_the_running_session() {
        let mut running = live(12);
        running.frame(150).unwrap();
        running.edit_moon_mass(6e-5).unwrap();
        let snapshot = running.encode().unwrap();
        let good = snapshot.clone();

        let mut bad_files = vec![good[..good.len() - 1].to_vec(), b"not a replay".to_vec()];
        let mut b = good.clone();
        b[67] ^= 1; // initial hash
        bad_files.push(b);
        let mut b = good.clone();
        b[8] = 2; // format version
        bad_files.push(b);
        for bytes in &bad_files {
            let built = std::cell::Cell::new(false);
            let r: Result<Session<Log>, _> = Session::open(bytes, |_, _| {
                built.set(true);
                Ok(Log::default())
            });
            assert!(r.is_err());
            assert!(!built.get(), "backend built for a rejected file");
        }
        // The running session is untouched and keeps recording.
        assert_eq!(running.encode().unwrap(), snapshot);
        running.frame(250).unwrap();
        assert_eq!(running.tick(), 400);

        // A backend that cannot be built is reported, nothing else happens.
        let r: Result<Session<Log>, _> = Session::open(&good, |_, _| Err("no device".into()));
        assert_eq!(r.err(), Some(SessionError::Backend("no device".into())));
    }

    #[test]
    fn playback_reproduces_the_record_and_refuses_edits() {
        let mut s = live(12);
        s.edit_moon_mass(0.0).unwrap();
        s.frame(150).unwrap();
        s.edit_moon_mass(6e-5).unwrap();
        s.frame(250).unwrap();
        s.edit_moon_mass(1e-5).unwrap();
        let bytes = s.encode().unwrap();

        let mut p = open(&bytes).unwrap();
        assert_eq!(p.mode(), Mode::Playback);
        assert_eq!(p.edit_moon_mass(3e-5), Err(SessionError::Playback));
        // Paused frame applies the tick-0 edit only.
        assert_eq!(
            p.frame(0).unwrap(),
            Frame {
                steps: 0,
                batches: 0,
                edits: 1
            }
        );
        assert_eq!(p.steps_due(149), 0);
        assert_eq!(p.steps_due(150), 150);
        assert_eq!(p.steps_due(400), 400);
        let mut total = Frame::default();
        while !p.is_finished() {
            let f = p.frame(7).unwrap();
            total.steps += f.steps;
            total.batches += f.batches;
            total.edits += f.edits;
        }
        assert_eq!(
            total,
            Frame {
                steps: 400,
                batches: 2,
                edits: 2
            }
        );
        assert_eq!(p.backend().calls, s.backend().calls);
        assert_eq!(p.tick(), 400);
        assert_eq!(p.moon_mass().to_bits(), 1e-5f64.to_bits());
        assert_eq!(p.encode().unwrap(), bytes);
    }

    #[test]
    fn replayed_edit_failure_halts_playback() {
        let mut s = live(1);
        s.frame(3).unwrap();
        s.edit_moon_mass(5.0).unwrap();
        s.frame(3).unwrap();
        let bytes = s.encode().unwrap();
        let mut p: Session<Log> = Session::open(&bytes, |r, _| {
            Ok(Log {
                mass: r.header().moon_mass,
                refuse_mass_above: Some(1.0),
                ..Default::default()
            })
        })
        .unwrap();
        assert!(matches!(p.frame(100), Err(SessionError::Backend(_))));
        assert!(p.halted().unwrap().contains("tick 3"));
        assert_eq!(p.tick(), 3);
    }

    #[test]
    fn unrecorded_runs_step_but_cannot_be_saved() {
        let mut s = Session::unrecorded(
            Log {
                mass: 1e-5,
                ..Default::default()
            },
            1e-5,
            "candidate kernel",
        );
        s.frame(4).unwrap();
        assert!(s.edit_moon_mass(0.0).unwrap());
        assert!(!s.edit_moon_mass(0.0).unwrap());
        assert!(s.edit_moon_mass(-1.0).is_err());
        assert_eq!(s.tick(), 4);
        assert_eq!(s.mode(), Mode::Unrecorded("candidate kernel"));
        assert_eq!(
            s.encode().err(),
            Some(SessionError::NotRecorded("candidate kernel"))
        );
        assert!(s.unrecorded_backend_mut().is_some());
        assert!(live(1).unrecorded_backend_mut().is_none());
    }

    /// A record with split batches and edits at 0, mid-run and the end.
    fn seek_record() -> Vec<u8> {
        let mut s = live(11);
        assert!(s.edit_moon_mass(0.0).unwrap());
        for n in [1, 7, 13, 50] {
            s.frame(n).unwrap();
        }
        assert!(s.edit_moon_mass(6e-5).unwrap());
        assert!(s.edit_moon_mass(3e-5).unwrap());
        for n in [3, 99, 1, 26, 200] {
            s.frame(n).unwrap();
        }
        assert!(s.edit_moon_mass(1e-5).unwrap());
        s.encode().unwrap()
    }

    fn state(s: &Session<Log>) -> (Vec<Event>, u64, u64, u64) {
        (
            s.backend().calls.clone(),
            s.backend().tick,
            s.backend().mass.to_bits(),
            s.tick(),
        )
    }

    /// Package B exit check on the session: a seek to K lands on the last
    /// boundary at or before K with the same backend calls as linear
    /// playback to K under three presentation schedules, for every K.
    /// EXP-047: the capped, grouped seek lands where the weighted seek
    /// lands, and the backend sees the same batches in the same order (the
    /// default `advance_batches` advances once per batch); `rewind` without a
    /// tick-0 copy changes nothing.
    #[test]
    fn capped_grouped_seek_equals_weighted_seek() {
        let bytes = seek_record();
        let r = Replay::decode(&bytes).unwrap();
        let t = crate::timeline::Timeline::new(&r);
        for k in (0..=405u64).step_by(7) {
            let mut w = open(&bytes).unwrap();
            while !w.seek_done(k) {
                w.seek_toward_weighted(k, 30, 11).unwrap();
            }
            for (max, cost, cap) in [(30, 11, u64::MAX), (u64::MAX, 0, 1), (500, 0, 3), (1, 0, 2)] {
                let mut s = open(&bytes).unwrap();
                let mut calls = 0;
                while !s.seek_done(k) {
                    s.seek_toward_capped(k, max, cost, cap).unwrap();
                    calls += 1;
                    assert!(calls <= 400, "seek must make progress");
                }
                assert_eq!(state(&s), state(&w), "k={k} cap {cap}");
                assert_eq!(s.backend().calls, w.backend().calls, "k={k} cap {cap}");
                assert_eq!(s.tick(), t.landing(k).tick);
            }
            assert!(!w.rewind().unwrap());
            assert_eq!(w.tick(), t.landing(k).tick);
        }
    }

    #[test]
    fn seek_equals_linear_playback_under_three_schedules() {
        let bytes = seek_record();
        let r = Replay::decode(&bytes).unwrap();
        let t = crate::timeline::Timeline::new(&r);
        assert_eq!(t.final_tick, 400);
        for k in 0..=405u64 {
            let land = t.landing(k);
            // All at once.
            let mut a = open(&bytes).unwrap();
            a.frame(k).unwrap();
            // One step per frame (a zero frame first, as a paused viewer).
            let mut b = open(&bytes).unwrap();
            b.frame(0).unwrap();
            for _ in 0..k {
                b.frame(1).unwrap();
            }
            // Irregular budgets 0..=120 with pauses, summing to k.
            let mut c = open(&bytes).unwrap();
            let mut left = k;
            let mut x = k.wrapping_mul(2654435761) | 1;
            while left > 0 {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let n = (x % 121).min(left);
                c.frame(n).unwrap();
                left -= n;
            }
            c.frame(0).unwrap();
            let want = state(&a);
            assert_eq!(state(&b), want, "k={k} one-step");
            assert_eq!(state(&c), want, "k={k} irregular");
            assert_eq!(a.tick(), land.tick, "k={k}");
            assert_eq!(
                a.moon_mass().to_bits(),
                t.mass_at(land.tick).to_bits(),
                "k={k}"
            );
            for (max, cost) in [(1, 0), (7, 0), (u64::MAX, 0), (30, 11)] {
                let mut s = open(&bytes).unwrap();
                let mut calls = 0;
                while !s.seek_done(k) {
                    s.seek_toward_weighted(k, max, cost).unwrap();
                    calls += 1;
                    assert!(calls <= 20, "seek must make progress");
                }
                assert_eq!(state(&s), want, "k={k} seek max {max}");
                assert_eq!(s.player().unwrap().credit(), 0);
            }
            // Forward seek from a partly played run, with carried credit.
            let mut f = open(&bytes).unwrap();
            f.frame(k / 3 + 5).unwrap();
            if f.tick() <= land.tick {
                while !f.seek_done(k) {
                    f.seek_toward(k, 64).unwrap();
                }
                assert_eq!(state(&f), want, "k={k} forward seek");
            }
        }
    }

    #[test]
    fn seek_after_landing_plays_on_like_linear_playback() {
        let bytes = seek_record();
        let mut s = open(&bytes).unwrap();
        while !s.seek_done(160) {
            s.seek_toward(160, u64::MAX).unwrap();
        }
        assert_eq!(s.tick(), 74);
        let mut lin = open(&bytes).unwrap();
        lin.frame(s.tick()).unwrap();
        // Same budgets from the landing tick onward give the same calls.
        for n in [0, 5, 40, 0, 300, 1] {
            s.frame(n).unwrap();
            lin.frame(n).unwrap();
            assert_eq!(state(&s), state(&lin));
        }
        assert!(s.is_finished());
    }

    #[test]
    fn live_runs_cannot_seek() {
        let mut s = live(12);
        assert_eq!(s.seek_toward(10, 10).err(), Some(SessionError::NotPlayback));
        assert!(s.seek_done(10));
    }

    // ---------------------------------------------------------------- EXP-050 G1
    //
    // Actual-boundary refusal at the real last supported tick L = 2^32 - 2,
    // with the counting `Log` backend (no reduced limit): every refused
    // request leaves the backend, the tick, the record and the player as
    // they were, does not halt, and the session stays usable.

    use crate::replay::{LAST_SUPPORTED_TICK as L, MAX_EVENTS, Replay, check_limit};

    fn is_limit<E>(r: &Result<Frame, SessionError<E>>) -> bool {
        matches!(
            r,
            Err(SessionError::Replay(
                ReplayError::BeyondSupportedLimit { .. }
            ))
        )
    }

    /// Ends at L - 1 and L succeed; L + 1 (2^32 - 1), 2^32 and u64 overflow
    /// are refused, by the one predicate every layer uses.
    #[test]
    fn exp050_predicate_is_exact_at_the_real_limit() {
        assert_eq!(L, (1u64 << 32) - 2);
        assert_eq!(check_limit(L - 3, 2), Ok(L - 1));
        assert_eq!(check_limit(L - 3, 3), Ok(L));
        assert_eq!(check_limit(L, 0), Ok(L));
        for (start, steps) in [(L - 3, 4), (L, 1), (L, 2), (0, u64::MAX), (u64::MAX, 1)] {
            assert_eq!(
                check_limit(start, steps),
                Err(ReplayError::BeyondSupportedLimit {
                    start,
                    steps,
                    limit: L
                }),
                "{start} + {steps}"
            );
        }
    }

    /// A recording at the real limit: refused requests change nothing and
    /// do not halt; the run stays usable, editable and saveable.
    #[test]
    fn exp050_recording_refuses_at_the_real_limit_and_stays_usable() {
        let mut s = live(7);
        s.frame(L - 3).unwrap();
        for bad in [4, 5, 1 << 33, u64::MAX] {
            let calls = s.backend().calls.clone();
            let bytes = s.encode().unwrap();
            let r = s.frame(bad);
            assert!(is_limit(&r), "{bad}: {r:?}");
            assert_eq!(s.tick(), L - 3);
            assert_eq!(s.backend().calls, calls, "no backend call");
            assert_eq!(s.encode().unwrap(), bytes, "nothing recorded");
            assert!(s.halted().is_none());
        }
        s.frame(2).unwrap();
        assert_eq!(s.tick(), L - 1);
        s.frame(1).unwrap();
        assert_eq!(s.tick(), L);
        assert!(is_limit(&s.frame(1)));
        // Usable at L: zero-step frames, edits and saving still work.
        assert_eq!(s.frame(0).unwrap(), Frame::default());
        assert!(s.edit_moon_mass(3e-5).unwrap());
        let r = s.replay().unwrap();
        assert_eq!(r.final_tick(), L);
        assert_eq!(s.backend().calls, r.events());
        // The saved record opens and plays to L.
        let mut p = open(&s.encode().unwrap()).unwrap();
        p.frame(u64::MAX).unwrap();
        assert_eq!(p.tick(), L);
        assert!(p.is_finished());
        assert_eq!(p.backend().calls, r.events());
    }

    /// An unrecorded run refuses the same way and keeps its restrictions.
    #[test]
    fn exp050_unrecorded_refuses_at_the_real_limit() {
        let mut s = Session::unrecorded(
            Log {
                mass: 1e-5,
                ..Default::default()
            },
            1e-5,
            "test",
        );
        s.frame(L - 1).unwrap();
        let calls = s.backend().calls.clone();
        for bad in [2, 3, u64::MAX] {
            assert!(is_limit(&s.frame(bad)));
            assert_eq!(s.tick(), L - 1);
            assert_eq!(s.backend().calls, calls);
            assert!(s.halted().is_none());
        }
        s.frame(1).unwrap();
        assert_eq!(s.tick(), L);
        assert!(is_limit(&s.frame(1)));
        assert!(s.edit_moon_mass(2e-5).unwrap());
        // Existing restrictions are unchanged.
        assert!(matches!(s.replay(), Err(SessionError::NotRecorded(_))));
        assert!(matches!(
            s.seek_toward(0, 10),
            Err(SessionError::NotPlayback)
        ));
        assert!(matches!(s.rewind(), Err(SessionError::NotPlayback)));
    }

    fn record(events: Vec<Event>) -> Replay {
        Replay::new(Header::ring(7, 16).unwrap(), events, Receipt::default()).unwrap()
    }

    /// A record ending exactly at L plays, seeks and lands there; records
    /// ending at L + 1, 2^32 or later are refused when opened, before any
    /// backend exists. The record format itself is unchanged.
    #[test]
    fn exp050_records_open_up_to_the_real_limit_only() {
        let ok = record(vec![
            Event::Advance(L - 5),
            Event::Advance(3),
            Event::Edit(MassEdit {
                tick: L - 2,
                before: 1e-5,
                after: 2e-5,
            }),
            Event::Advance(2),
        ]);
        assert_eq!(ok.final_tick(), L);
        let mut a = open(&ok.encode()).unwrap();
        let f = a.seek_toward_capped(L - 2, u64::MAX, 0, 8).unwrap();
        assert_eq!((a.tick(), f.batches), (L - 2, 2));
        a.seek_toward_weighted(L, u64::MAX, 0).unwrap();
        assert_eq!(a.tick(), L);
        assert!(a.is_finished());
        // Past the end of the record nothing runs; nothing is refused.
        assert_eq!(a.frame(u64::MAX).unwrap(), Frame::default());

        let mut built = 0;
        for end in [L + 1, 1u64 << 32, (1u64 << 32) + 7, u64::MAX] {
            let bad = record(vec![Event::Advance(L - 5), Event::Advance(end - (L - 5))]);
            assert_eq!(bad.final_tick(), end);
            let r = Session::<Log>::open(&bad.encode(), |_, _| {
                built += 1;
                Ok(Log::default())
            });
            assert!(matches!(
                r,
                Err(SessionError::Replay(
                    ReplayError::BeyondSupportedLimit { .. }
                ))
            ));
        }
        assert_eq!(built, 0, "no backend was built for a refused record");
    }

    /// The defensive playback check: a whole request of actions, edits
    /// included, is refused before any of it runs.
    #[test]
    fn exp050_playback_actions_are_checked_whole() {
        let actions = vec![
            Action::Advance {
                start: L - 3,
                steps: 2,
            },
            Action::Edit(MassEdit {
                tick: L - 1,
                before: 1e-5,
                after: 2e-5,
            }),
            Action::Advance {
                start: L - 1,
                steps: 2,
            },
        ];
        assert!(matches!(
            check_actions(L - 3, &actions),
            Err(ReplayError::BeyondSupportedLimit { .. })
        ));
        assert_eq!(check_actions(L - 3, &actions[..2]), Ok(()));
    }

    /// MAX_EVENTS (the record-format limit) and L (the GPU clock limit) are
    /// different refusals with different errors.
    #[test]
    fn exp050_max_events_and_the_clock_limit_are_distinct() {
        let mut s = live(7);
        s.frame(10).unwrap();
        if let State::Recording(rec) = &mut s.state {
            rec.set_phantom_events(MAX_EVENTS - 2); // plus the one real event
        }
        s.frame(5).unwrap(); // the last event the format allows
        let calls = s.backend().calls.clone();
        let r = s.frame(5);
        assert!(
            matches!(
                r,
                Err(SessionError::Replay(ReplayError::TooLarge {
                    what: "event count",
                    ..
                }))
            ),
            "{r:?}"
        );
        assert_eq!(s.backend().calls, calls);
        assert!(s.halted().is_none());
        assert!(!is_limit(&r));
        // The clock limit is its own error.
        let mut t = live(7);
        t.frame(L).unwrap();
        assert!(is_limit(&t.frame(1)));
    }

    #[test]
    fn moves_are_applied_recorded_and_replayed_in_order() {
        let mut s = live(12);
        s.frame(150).unwrap();
        let a = s.move_moon([0.7, 0.0]).unwrap();
        s.edit_moon_mass(6e-5).unwrap();
        s.frame(40).unwrap();
        let b = s.move_moon([0.0, -0.6]).unwrap();
        s.frame(10).unwrap();
        assert_eq!((a.tick, b.tick), (150, 190));
        assert!(a.vel[1] > 0.0 && b.vel[0] > 0.0, "counter-clockwise");
        let bytes = s.encode().unwrap();
        let mut p = open(&bytes).unwrap();
        let f = p.frame(200).unwrap();
        assert_eq!((f.steps, f.edits), (200, 3));
        assert_eq!(p.backend().calls, s.backend().calls);
        // The same by a seek, grouped as the viewer groups it.
        let mut q = open(&bytes).unwrap();
        while !q.seek_done(190) {
            q.seek_toward_capped(190, 64, 0, 4).unwrap();
        }
        assert_eq!(q.backend().calls[..], s.backend().calls[..5]);
        assert_eq!(p.move_moon([0.7, 0.0]), Err(SessionError::Playback));
        // A throw is a move with another velocity.
        s.throw_moon([0.7, 0.0], [0.0, 0.1]).unwrap();
        let m = s.replay().unwrap().moves().last().unwrap();
        assert_eq!(m, MoonMove::thrown(200, [0.7, 0.0], [0.0, 0.1], 6e-5));
        assert_eq!(s.backend().calls.last(), Some(&Event::Move(m)));
    }

    /// Only a push of a moon that is on its way may begin farther out than 1, and
    /// not in a run by kicks (ADR-053). A moon that is dragged, thrown or added
    /// still has to be within.
    #[test]
    fn only_a_push_begins_far_out() {
        let (far, vel, back) = ([1.3, 0.0], [0.0, 0.8], [0.0, -0.1]);
        // From here even a round orbit would be close enough for a push.
        let edge = [1.05, 0.0];
        for method in [
            TracerMethod::Kicks,
            TracerMethod::AboutMoons,
            TracerMethod::Solid,
        ] {
            let mut s = live(12);
            s.backend.any_method = true;
            s.use_method(method).unwrap();
            s.frame(5).unwrap();
            for others in [false, true] {
                if others {
                    s.add_moon(1e-6, [0.6, 0.0], [0.0; 2]).unwrap();
                }
                let (before, calls) = (s.encode().unwrap(), s.backend().calls.clone());
                assert!(s.throw_moon_of(0, far, back).is_err());
                assert!(s.throw_moon_of(0, far, [0.0; 2]).is_err());
                assert!(s.throw_moon_of(0, edge, [0.0; 2]).is_err());
                assert!(s.move_moon(edge).is_err());
                assert!(s.add_moon(1e-6, far, back).is_err());
                assert!(s.add_moon(1e-6, edge, [0.0; 2]).is_err());
                if method == TracerMethod::Kicks {
                    assert!(s.steer_moon(0, far, vel).is_err());
                }
                assert_eq!(s.encode().unwrap(), before, "{method:?}");
                assert_eq!(s.backend().calls, calls);
                if method != TracerMethod::Kicks {
                    s.steer_moon(0, far, vel).unwrap();
                    let bytes = s.encode().unwrap();
                    assert_eq!(bytes[8], 5, "the format");
                    let last = *Replay::decode(&bytes).unwrap().events().last().unwrap();
                    let (pos, tick, id) = (far, 5, 0);
                    match method == TracerMethod::Solid || others {
                        true => {
                            let e = MoonEvent::Move { tick, id, pos, vel };
                            assert_eq!(last, Event::Moons(e));
                        }
                        false => {
                            assert!(matches!(last, Event::Move(m) if (m.pos, m.vel) == (far, vel)));
                        }
                    }
                    assert_eq!(s.backend().calls.last(), Some(&last));
                }
            }
        }
    }

    #[test]
    fn refused_moves_change_nothing() {
        let mut s = live(12);
        s.frame(5).unwrap();
        let before = s.encode().unwrap();
        let calls = s.backend().calls.clone();
        for pos in [
            [0.3, 0.0],
            [0.0, 1.2],
            [0.0, 0.0],
            [f64::NAN, 0.7],
            [0.7, f64::INFINITY],
        ] {
            let e = s.move_moon(pos).unwrap_err();
            assert!(
                matches!(e, SessionError::Replay(ReplayError::InvalidMove { .. })),
                "{pos:?}: {e:?}"
            );
        }
        let backward = s.place_moon([0.7, 0.0], [0.0, -1.195]);
        assert!(matches!(backward, Err(SessionError::Replay(_))));
        s.backend.refuse_moves = true;
        assert!(matches!(
            s.move_moon([0.7, 0.0]),
            Err(SessionError::Backend(_))
        ));
        assert_eq!(s.encode().unwrap(), before);
        assert_eq!(s.backend().calls, calls);
        assert!(s.halted().is_none());
        let mut u = Session::unrecorded(Log::default(), 1e-5, "candidate");
        assert_eq!(
            u.move_moon([0.7, 0.0]),
            Err(SessionError::NotRecorded("candidate"))
        );
    }
}
