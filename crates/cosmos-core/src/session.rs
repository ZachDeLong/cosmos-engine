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
//! Display scheduling stays outside: the caller decides each frame's step
//! budget from wall time; the session never reads a clock.

use crate::replay::{
    Action, Header, Player, Receipt, Recorder, Replay, ReplayError, is_valid_mass,
};
use crate::scenario::Scenario;
use std::fmt;
use std::sync::Arc;

/// A ring simulation the session can step and edit.
pub trait RingBackend {
    type Error: fmt::Display;

    /// Complete `steps` (never zero) whole fixed steps as one batch. On
    /// error the session halts.
    fn advance(&mut self, steps: u64) -> Result<(), Self::Error>;

    /// Set the moon mass at the current step boundary. Called only with a
    /// finite, non-negative mass whose bits differ from the current mass.
    /// On error the backend must be unchanged.
    fn set_moon_mass(&mut self, mass: f64) -> Result<(), Self::Error>;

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
}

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
}

/// What one call to [`Session::frame`] executed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    /// Whole steps completed.
    pub steps: u64,
    /// Batches (backend advances) run.
    pub batches: u64,
    /// Mass edits applied.
    pub edits: u64,
}

enum State {
    Recording(Recorder),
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
}

impl<B: RingBackend> Session<B> {
    /// Start recording a fresh run. `backend` must have been built from the
    /// fixture `header` describes ([`Header::ring_scenario`] gives both).
    pub fn record(backend: B, header: Header, receipt: Receipt) -> Result<Self, ReplayError> {
        Ok(Self {
            backend,
            state: State::Recording(Recorder::new(header, receipt)?),
            halted: None,
        })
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
        let (player, scenario) = Player::shared(replay)?;
        let backend = build(player.replay(), scenario).map_err(SessionError::Backend)?;
        let moon_mass = player.replay().header().moon_mass;
        Ok(Self {
            backend,
            state: State::Playback {
                player,
                tick: 0,
                moon_mass,
            },
            halted: None,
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

    /// Moon mass in effect.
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
            State::Recording(r) => Ok(r.replay()),
            State::Playback { player, .. } => Ok((**player.replay()).clone()),
            State::Unrecorded { reason, .. } => Err(SessionError::NotRecorded(reason)),
        }
    }

    /// Encoded record, ready to write to a file.
    pub fn encode(&self) -> Result<Vec<u8>, SessionError<B::Error>> {
        match &self.state {
            State::Recording(r) => Ok(r.replay().encode()),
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
                rec.check_advance(budget)?;
                if let Err(e) = self.backend.advance(budget) {
                    self.halted = Some(format!("advance of {budget} steps failed: {e}"));
                    return Err(SessionError::Backend(e));
                }
                rec.advance(budget)?;
                done.steps = budget;
                done.batches = 1;
            }
            State::Unrecorded { tick, .. } => {
                if budget == 0 {
                    return Ok(done);
                }
                let end = tick
                    .checked_add(budget)
                    .ok_or(ReplayError::Overflow { seq: 0 })?;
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
                let actions = player.frame(budget);
                apply(
                    &mut self.backend,
                    &mut self.halted,
                    tick,
                    moon_mass,
                    actions,
                    &mut done,
                )?;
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
                let actions = player.seek_frame_weighted(target, max_work, batch_cost);
                apply(
                    &mut self.backend,
                    &mut self.halted,
                    tick,
                    moon_mass,
                    actions,
                    &mut done,
                )?;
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
                let actions = player.seek_frame_capped(target, max_work, batch_cost, max_batches);
                apply_grouped(
                    &mut self.backend,
                    &mut self.halted,
                    tick,
                    moon_mass,
                    actions,
                    &mut done,
                )?;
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

/// A group of batches whose end tick overflows u64 (start, saturated total).
struct DispatchOverflow(u64, u64);

impl From<DispatchOverflow> for ReplayError {
    fn from(e: DispatchOverflow) -> Self {
        ReplayError::DispatchOverflow {
            start: e.0,
            steps: e.1,
        }
    }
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
    while i < actions.len() {
        match actions[i] {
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
            Action::Advance { start, .. } => {
                debug_assert_eq!(start, *tick);
                let mut j = i;
                let mut group = Vec::new();
                while let Some(Action::Advance { steps, .. }) = actions.get(j) {
                    group.push(*steps);
                    j += 1;
                }
                let ends_frame = last_advance.is_some_and(|l| l < j);
                // EXP-049 A3: the session's own accounting for the whole
                // group is checked before the backend runs any of it.
                let end = group
                    .iter()
                    .try_fold(start, |t, &b| t.checked_add(b))
                    .ok_or(DispatchOverflow(
                        start,
                        group.iter().fold(0u64, |a, &b| a.saturating_add(b)),
                    ))
                    .map_err(|e| SessionError::Replay(e.into()))?;
                if let Err(err) = backend.advance_batches(&group, ends_frame) {
                    *halted = Some(format!("replayed batches from tick {start} failed: {err}"));
                    return Err(SessionError::Backend(err));
                }
                let steps: u64 = end - start;
                *tick = end;
                done.steps += steps;
                done.batches += group.len() as u64;
                i = j;
            }
        }
    }
    Ok(())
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
    for action in actions {
        match action {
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
            Action::Advance { start, steps } => {
                debug_assert_eq!(start, *tick);
                // EXP-049 A3: checked before the backend runs.
                let end = start.checked_add(steps).ok_or(SessionError::Replay(
                    ReplayError::DispatchOverflow { start, steps },
                ))?;
                if let Err(err) = backend.advance(steps) {
                    *halted = Some(format!(
                        "replayed batch of {steps} steps from tick {start} failed: {err}"
                    ));
                    return Err(SessionError::Backend(err));
                }
                *tick = end;
                done.steps += steps;
                done.batches += 1;
            }
        }
    }
    Ok(())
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

    /// EXP-049 G1: the session refuses a group whose end tick overflows
    /// before the backend runs any of it (a valid prefix followed by an
    /// overflowing batch), and leaves its accounting untouched.
    #[test]
    fn overflowing_group_is_refused_before_the_backend() {
        let start = u64::MAX - 5;
        for grouped in [true, false] {
            let mut log = Log::default();
            let mut halted = None;
            let mut tick = start;
            let mut mass = 1e-5;
            let mut done = Frame::default();
            let actions = vec![
                Action::Advance { start, steps: 3 },
                Action::Advance {
                    start: start + 3,
                    steps: 10,
                },
            ];
            let r = if grouped {
                apply_grouped(
                    &mut log,
                    &mut halted,
                    &mut tick,
                    &mut mass,
                    actions,
                    &mut done,
                )
            } else {
                // `apply` runs batch by batch: the valid prefix runs, the
                // overflowing batch is refused before the backend sees it.
                apply(
                    &mut log,
                    &mut halted,
                    &mut tick,
                    &mut mass,
                    actions,
                    &mut done,
                )
            };
            assert!(matches!(
                r,
                Err(SessionError::Replay(ReplayError::DispatchOverflow { .. }))
            ));
            assert!(halted.is_none());
            if grouped {
                assert!(log.calls.is_empty(), "no batch of the group ran");
                assert_eq!(tick, start);
                assert_eq!(done, Frame::default());
            } else {
                assert_eq!(log.calls, vec![Event::Advance(3)]);
                assert_eq!(tick, start + 3);
            }
        }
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
}
