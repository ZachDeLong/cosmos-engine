//! Going back in a live run (ADR-041).
//!
//! A run that looks back replays its own record, with the machinery that
//! replays files: [`Session::rewind`] and the seeks work on it. Its recorder is
//! kept, so nothing is lost, and going forward again works, until
//! [`Session::go_on`] records from the boundary shown. What came after is then
//! no longer part of the run, which saves and replays as if it had never been.

use super::{Frame, RingBackend, Session, SessionError, State, apply_grouped, check_actions};
use crate::replay::{Event, Player, Recorder};
use std::sync::Arc;

/// What came after the boundary a run went on from, for [`Session::take_back`].
pub struct Later {
    state: State,
    recorder: Box<Recorder>,
}

impl<B: RingBackend> Session<B> {
    /// Look back in this live run. It stays where it is, at the end of its own
    /// record, and can now seek in it.
    pub fn look_back(&mut self) -> Result<(), SessionError<B::Error>> {
        self.check_running()?;
        let State::Recording(rec) = &self.state else {
            return match self.state {
                State::Unrecorded { reason, .. } => Err(SessionError::NotRecorded(reason)),
                _ if self.aside.is_some() => Ok(()),
                _ => Err(SessionError::Playback),
            };
        };
        let back = State::Playback {
            tick: rec.tick(),
            moon_mass: rec.moon_mass(),
            player: Player::at_end(Arc::new(self.recorded(rec))),
        };
        if let State::Recording(rec) = std::mem::replace(&mut self.state, back) {
            self.aside = Some(rec);
        }
        Ok(())
    }

    /// Record again, from the boundary a run that looks back is at.
    pub fn go_on(&mut self) -> Result<Later, SessionError<B::Error>> {
        self.check_running()?;
        let State::Playback { player, .. } = &self.state else {
            return Err(SessionError::NotPlayback);
        };
        let whole = self.aside.as_ref().ok_or(SessionError::Playback)?;
        let rec = State::Recording(Box::new(whole.cut(player.position().0)?));
        let recorder = self.aside.take().expect("looking back");
        let state = std::mem::replace(&mut self.state, rec);
        Ok(Later { state, recorder })
    }

    /// Undo [`Session::go_on`] if nothing has been recorded since. Returns
    /// whether it did.
    pub fn take_back(&mut self, later: Later) -> bool {
        let State::Playback { player, .. } = &later.state else {
            return false;
        };
        let same = matches!(&self.state, State::Recording(rec)
            if rec.events().len() == player.position().0 && self.halted.is_none());
        if same {
            self.state = later.state;
            self.aside = Some(later.recorder);
        }
        same
    }

    /// Everything recorded so far, or the record being replayed.
    pub fn events(&self) -> &[Event] {
        match &self.state {
            State::Recording(rec) => rec.events(),
            State::Playback { player, .. } => player.replay().events(),
            State::Unrecorded { .. } => &[],
        }
    }

    /// How many of [`Session::events`] have happened to the simulation.
    pub fn place(&self) -> usize {
        match &self.state {
            State::Playback { player, .. } => player.position().0,
            _ => self.events().len(),
        }
    }

    /// In a run that is being replayed: go ahead to when exactly `place` of its
    /// events had happened. Unlike a seek this can stop between a step and a
    /// change of the moons right after it. A place behind this one is refused.
    pub fn replay_to(&mut self, place: usize) -> Result<Frame, SessionError<B::Error>> {
        self.check_running()?;
        let mut done = Frame::default();
        let State::Playback {
            player,
            tick,
            moon_mass,
        } = &mut self.state
        else {
            return Err(SessionError::NotPlayback);
        };
        if place < player.position().0 {
            return Err(SessionError::NotPlayback);
        }
        let saved = player.clone();
        let actions = player.take_until(place);
        if let Err(e) = check_actions(*tick, &actions) {
            *player = saved;
            return Err(e.into());
        }
        let (backend, halted) = (&mut self.backend, &mut self.halted);
        apply_grouped(backend, halted, tick, moon_mass, actions, &mut done)?;
        self.check_end(&done)?;
        Ok(done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::{Header, MassEdit, MoonMove, Receipt, Replay};
    use crate::run4::{MoonEvent, MoonState};
    use crate::session::Mode;

    /// Keeps what was done to it, as its state.
    #[derive(Default)]
    struct Log {
        done: Vec<Event>,
        tick: u64,
        moons: Option<Vec<MoonState>>,
        /// Set by an edit of the one moon.
        mass: Option<f64>,
        /// Refuses moves.
        stuck: bool,
    }

    impl RingBackend for Log {
        type Error = String;
        fn advance(&mut self, steps: u64) -> Result<(), String> {
            self.tick += steps;
            self.done.push(Event::Advance(steps));
            Ok(())
        }
        fn set_moon_mass(&mut self, after: f64) -> Result<(), String> {
            let tick = self.tick;
            let before = self.mass.replace(after).unwrap_or(1e-5);
            self.done.push(Event::Edit(MassEdit {
                tick,
                before,
                after,
            }));
            Ok(())
        }
        fn move_moon(&mut self, m: &MoonMove) -> Result<(), String> {
            if self.stuck {
                return Err("stuck".into());
            }
            self.done.push(Event::Move(*m));
            Ok(())
        }
        fn restore_start(&mut self) -> Result<bool, String> {
            *self = Self::default();
            Ok(true)
        }
        fn moons(&self) -> Option<Vec<MoonState>> {
            self.moons.clone()
        }
        fn first_moon(&self) -> Result<MoonState, String> {
            Ok(MoonState {
                id: 0,
                mass: self.mass.unwrap_or(1e-5),
                pos: [1.0, 0.0],
                vel: [0.0, 1.0],
            })
        }
        fn moon_event(&mut self, e: &MoonEvent) -> Result<(), String> {
            let all = self.moons.get_or_insert_default();
            match e {
                MoonEvent::HandOver { first, .. } => all.push(*first),
                MoonEvent::Add { moon, .. } => all.push(*moon),
                MoonEvent::Remove { id, .. } => all.retain(|m| m.id != *id),
                _ => {}
            }
            self.done.push(Event::Moons(*e));
            Ok(())
        }
    }

    fn live() -> Session<Log> {
        let header = Header::ring(12, 16).unwrap();
        Session::record(Log::default(), header, Receipt::default()).unwrap()
    }

    /// One of the things a player does, by number. Not where it ends: going
    /// back to there would do the next one too.
    fn act(s: &mut Session<Log>, k: usize) {
        s.frame(2).unwrap();
        match k {
            2 => _ = s.edit_mass_of(0, 6e-5).unwrap(),
            4 => s.throw_moon_of(0, [0.7, 0.0], [0.1, 0.2]).unwrap(),
            6 => _ = s.add_moon(1e-6, [0.0, 0.6], [0.0; 2]).unwrap(),
            8 => _ = s.edit_mass_of(1, 2e-6).unwrap(),
            9 => s.remove_moon(0).unwrap(),
            _ => {}
        }
        s.frame(1 + 7 * k as u64 % 5).unwrap();
    }

    fn back_to(s: &mut Session<Log>, tick: u64) {
        s.look_back().unwrap();
        assert_eq!(s.mode(), Mode::LookingBack);
        if tick < s.tick() {
            assert!(s.rewind().unwrap());
        }
        while !s.seek_done(tick) {
            s.seek_toward_capped(tick, 3, 0, 2).unwrap();
        }
        assert_eq!(s.tick(), tick);
    }

    /// Go back from the end to after each action and do the rest again: the
    /// same record, the same state and the same file as without going back.
    #[test]
    fn going_back_and_doing_the_same_leaves_no_trace() {
        let mut plain = live();
        let mut ends = Vec::new();
        for k in 0..12 {
            act(&mut plain, k);
            ends.push(plain.tick());
        }
        let file = plain.encode().unwrap();
        for (k, &tick) in ends.iter().enumerate() {
            let mut s = live();
            (0..12).for_each(|k| act(&mut s, k));
            back_to(&mut s, tick);
            assert_eq!(s.encode().unwrap(), file, "nothing is lost yet");
            s.go_on().unwrap();
            assert_eq!((s.mode(), s.tick()), (Mode::Recording, tick));
            (k + 1..12).for_each(|k| act(&mut s, k));
            assert_eq!(s.encode().unwrap(), file, "from {tick}");
            assert_eq!(s.backend().done, plain.backend().done);
            assert_eq!(s.backend().moons, plain.backend().moons);
            assert_eq!(s.moon_mass(), plain.moon_mass());
        }
    }

    #[test]
    fn going_forward_again_and_on_from_the_end_changes_nothing() {
        let mut s = live();
        (0..12).for_each(|k| act(&mut s, k));
        let (file, end) = (s.encode().unwrap(), s.tick());
        for stop in [0, 9, end] {
            let stop = s.seek_landing(stop);
            back_to(&mut s, stop);
            back_to(&mut s, end);
            assert!(s.is_finished() && s.halted().is_none());
        }
        s.go_on().unwrap();
        assert_eq!((s.mode(), s.encode().unwrap()), (Mode::Recording, file));
        assert_eq!(s.backend().done, s.events());
    }

    /// Every place in the record can be shown again, also the one between a step
    /// and the change after it.
    #[test]
    fn every_moment_of_a_run_comes_back() {
        let mut s = live();
        let mut seen = Vec::new();
        let look = |s: &Session<Log>| (s.place(), s.tick(), s.backend().done.clone());
        for k in 0..12 {
            s.frame(3).unwrap();
            seen.push(look(&s));
            act(&mut s, k);
            seen.push(look(&s));
        }
        let (file, end) = (s.encode().unwrap(), s.tick());
        back_to(&mut s, 0);
        for then in &seen {
            s.replay_to(then.0).unwrap();
            assert_eq!(&look(&s), then);
        }
        assert!(s.replay_to(0).is_err(), "only ahead");
        assert_eq!((s.tick(), s.is_finished()), (end, true));
        s.go_on().unwrap();
        assert_eq!(s.encode().unwrap(), file);
        assert!(s.replay_to(1000).is_err(), "it is live again");
    }

    #[test]
    fn a_new_change_replaces_what_came_after() {
        let mut s = live();
        (0..12).for_each(|k| act(&mut s, k));
        let stop = s.seek_landing(12);
        back_to(&mut s, stop);
        let kept = s.go_on().unwrap();
        drop(kept);
        s.throw_moon_of(0, [0.6, 0.1], [0.0; 2]).unwrap();
        s.frame(40).unwrap();
        let r = Replay::decode(&s.encode().unwrap()).unwrap();
        assert_eq!(r.final_tick(), stop + 40);
        assert_eq!(s.backend().done, r.events());
    }

    #[test]
    fn a_refused_change_can_leave_everything_as_it_was() {
        let mut s = live();
        (0..6).for_each(|k| act(&mut s, k));
        let file = s.encode().unwrap();
        back_to(&mut s, 2);
        s.backend.stuck = true;
        let later = s.go_on().unwrap();
        assert!(s.throw_moon([0.7, 0.0], [0.0; 2]).is_err());
        assert!(s.take_back(later));
        assert_eq!((s.mode(), s.tick()), (Mode::LookingBack, 2));
        assert_eq!(s.encode().unwrap(), file);
        // Too late once something has happened.
        let later = s.go_on().unwrap();
        s.frame(1).unwrap();
        assert!(!s.take_back(later));
        assert_eq!((s.mode(), s.tick()), (Mode::Recording, 3));
    }

    #[test]
    fn only_a_recorded_live_run_can_go_back() {
        let mut s = Session::unrecorded(Log::default(), 1e-5, "test");
        assert!(matches!(s.look_back(), Err(SessionError::NotRecorded(_))));
        let mut s = live();
        assert!(matches!(s.go_on(), Err(SessionError::NotPlayback)));
        s.frame(5).unwrap();
        let bytes = s.encode().unwrap();
        let mut file = Session::open(&bytes, |_, _| Ok(Log::default())).unwrap();
        assert!(matches!(file.look_back(), Err(SessionError::Playback)));
        assert!(matches!(file.go_on(), Err(SessionError::Playback)));
        assert_eq!(file.mode(), Mode::Playback);
    }

    impl Session<Log> {
        fn seek_landing(&self, tick: u64) -> u64 {
            let r = self.replay().unwrap();
            crate::timeline::Timeline::new(&r).landing(tick).tick
        }
    }
}
