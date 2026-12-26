//! Undo: whatever the player does to the moons of a run can be taken back, and done
//! again after that.
//!
//! A run is its record, so nothing else has to be kept: the ring goes back to its start
//! and plays the record from before the deed ([`cosmos_core::session::Then`]). It ends
//! up with the same bits, as if the deed had never been. A deed that was done after
//! going back has dropped what came later; that is kept with it, and comes back too.

use crate::presets::Throw;
use crate::sim::{Clock, MoonChange};
use cosmos_core::session::Then;
use cosmos_core::timeline::Timeline;
use cosmos_gpu::GpuContext;

/// How many can be taken back, and how many events of long runs are kept for that.
const MOST: usize = 25;
const EVENTS: usize = 1_500_000;

/// Something the player did, or took back.
pub struct Deed {
    pub words: String,
    /// The run without it.
    then: Then,
    /// Simulated time that was shown past its last step.
    owed: f64,
    /// What its preset had still to do.
    throw: Option<Throw>,
    selected: u32,
}

#[derive(Default)]
pub struct Deeds {
    done: Vec<Deed>,
    /// The run with each deed, and the deed itself, which is one again once the run is
    /// that one again.
    undone: Vec<(Deed, Deed)>,
    /// How many there have ever been.
    count: u64,
}

impl Deeds {
    pub fn count(&self) -> u64 {
        self.count
    }

    /// Forget the oldest once they are too many, or take too much memory.
    fn trim(&mut self) {
        let held = |d: &Deed| d.then.holds();
        while self.done.len() > MOST
            || self.done.len() > 1 && self.done.iter().map(held).sum::<usize>() > EVENTS
        {
            self.done.remove(0);
        }
        while self.undone.len() > 1
            && self.undone.iter().map(|(d, _)| held(d)).sum::<usize>() > EVENTS
        {
            self.undone.remove(0);
        }
    }
}

/// What a moon is called: its number, from one.
pub fn name(id: u32) -> String {
    format!("Moon {}", id + 1)
}

/// What `change` did, as something that has been done. It was of the moon `id`, which
/// weighed `before`.
pub fn words(change: &MoonChange, id: u32, before: f64) -> String {
    let name = name(id);
    let thrown = |push: [f64; 2]| push != [0.0; 2];
    match *change {
        MoonChange::Add { push, .. } if thrown(push) => format!("{name} thrown in"),
        MoonChange::Add { .. } => format!("{name} added"),
        MoonChange::Mass { mass, .. } if mass > before => format!("{name} made bigger"),
        MoonChange::Mass { .. } => format!("{name} made smaller"),
        MoonChange::Throw { push, .. } if thrown(push) => format!("{name} thrown"),
        MoonChange::Throw { .. } => format!("{name} moved"),
        MoonChange::Remove { .. } => format!("{name} put away"),
        MoonChange::Steer { .. } => format!("{name} pushed"),
    }
}

impl Clock {
    /// The run before a change that is about to be made, as far as it can be undone.
    pub(crate) fn before_a_deed(&self) -> Option<Deed> {
        let then = self.run.now().filter(|_| self.seek.is_none())?;
        Some(self.deed(String::new(), then))
    }

    fn deed(&self, words: String, then: Then) -> Deed {
        Deed {
            words,
            then,
            owed: self.owed,
            throw: self.throw,
            selected: self.selected,
        }
    }

    pub(crate) fn has_done(&mut self, deed: Deed) {
        self.deeds.undone.clear();
        self.deeds.count += 1;
        self.deeds.done.push(deed);
        self.deeds.trim();
    }

    /// What was done last, if it can be taken back now.
    pub fn can_undo(&self) -> Option<&str> {
        let free = self.seek.is_none() && self.run.halted().is_none();
        let last = self.deeds.done.last().filter(|_| free);
        last.map(|d| d.words.as_str())
    }

    /// The same for what was taken back last.
    pub fn can_do_again(&self) -> Option<&str> {
        let free = self.seek.is_none() && self.run.halted().is_none();
        let last = self.deeds.undone.last().filter(|_| free);
        last.map(|(_, d)| d.words.as_str())
    }

    /// Take the last deed back. The run goes there as in a seek, and on from there if it
    /// was going. Returns what was undone.
    pub fn undo(&mut self, ctx: &GpuContext) -> Option<String> {
        self.can_undo()?;
        let now = self.run.all_of_it()?;
        let deed = self.deeds.done.pop()?;
        let now = self.deed(deed.words.clone(), now);
        let words = deed.words.clone();
        if self.turn_to(ctx, &deed) {
            self.deeds.undone.push((now, deed));
            self.deeds.trim();
        } else {
            self.deeds.done.push(deed);
            return None;
        }
        Some(words)
    }

    /// Do again what was taken back last.
    pub fn do_again(&mut self, ctx: &GpuContext) -> Option<String> {
        self.can_do_again()?;
        let (with, deed) = self.deeds.undone.pop()?;
        let words = deed.words.clone();
        if !self.turn_to(ctx, &with) {
            self.deeds.undone.push((with, deed));
            return None;
        }
        self.deeds.done.push(deed);
        Some(words)
    }

    /// Be the run that `to` keeps. If that fails nothing has changed.
    fn turn_to(&mut self, ctx: &GpuContext, to: &Deed) -> bool {
        crate::frame_log::note(crate::frame_log::What::Undo);
        if let Err(e) = self.run.return_to(&to.then) {
            self.error = Some(e.to_string());
            return false;
        }
        let playing = !self.paused;
        self.timeline = self.run.replay().ok().map(|r| Timeline::new(&r));
        (self.throw, self.selected) = (to.throw, to.selected);
        (self.limit_reached, self.error) = (None, None);
        match self.request_seek(ctx, to.then.tick()) {
            Ok(_) => {
                self.owed_there = Some(to.owed);
                if let Some(s) = self.seek.as_mut() {
                    s.resume = playing;
                }
            }
            Err(e) => self.error = Some(e),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(c: &mut Clock, frames: usize) {
        for _ in 0..frames {
            let budget = c.plan(1.0 / 60.0);
            c.step(budget);
            assert!(c.error.is_none(), "{:?}", c.error);
        }
    }

    fn land(c: &mut Clock) {
        while c.seeking() {
            play(c, 1);
        }
    }

    /// Everything about a run that a player could see or save.
    fn look(c: &Clock) -> (u64, u64, usize, Vec<u8>) {
        let ring = c.run.backend();
        let sum = ring.sim.checksum_live(ring.client());
        let file = c.run.encode().unwrap();
        (c.run.tick(), sum, c.sim().edits.len(), file)
    }

    fn throw(id: u32, x: f64, push: [f64; 2]) -> MoonChange {
        let pos = [x, 0.0];
        MoonChange::Throw { id, pos, push }
    }

    /// A run with solid moons in which a player adds, throws, weighs and puts away. Each
    /// is taken back, and done again: the ring, the record and the file are the same to
    /// the last bit as before, and the run goes on from there.
    #[test]
    fn everything_a_player_did_is_taken_back_and_done_again() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
        assert!(c.want_solid(gpu, true));
        c.speed = 0.5;
        play(&mut c, 30);
        assert!(c.can_undo().is_none() && c.undo(gpu).is_none());
        let (mass, pos) = (2e-5, [0.0, 0.7]);
        let deeds = [
            (throw(0, 0.8, [-0.2, 0.0]), "Moon 1 thrown"),
            (
                MoonChange::Add {
                    mass,
                    pos,
                    push: [0.0; 2],
                },
                "Moon 2 added",
            ),
            (MoonChange::Mass { id: 1, mass: 1e-4 }, "Moon 2 made bigger"),
            (throw(1, 0.9, [0.0; 2]), "Moon 2 moved"),
            (MoonChange::Remove { id: 0 }, "Moon 1 put away"),
        ];
        let mut before = Vec::new();
        for (change, words) in deeds {
            before.push(look(&c));
            c.pending_moons.push(change);
            c.plan(0.0);
            assert_eq!(c.can_undo(), Some(words));
            play(&mut c, 20);
        }
        let end = look(&c);
        assert_eq!(c.moon_count(), 1);
        let mut after = Vec::new();
        for ((_, words), was) in deeds.iter().zip(&before).rev() {
            after.push(look(&c));
            assert_eq!(c.undo(gpu).as_deref(), Some(*words));
            assert!(c.undo(gpu).is_none(), "one after the other");
            land(&mut c);
            assert!(look(&c) == *was, "without {words}");
            assert!(!c.paused && !c.looking_back() && c.run.is_solid());
            assert_eq!(c.can_do_again(), Some(*words));
        }
        assert!(c.can_undo().is_none());
        for ((_, words), was) in deeds.iter().zip(after.iter().rev()) {
            // Time went on meanwhile, and nothing is lost by that.
            play(&mut c, 3);
            assert_eq!(c.do_again(gpu).as_deref(), Some(*words));
            land(&mut c);
            assert!(look(&c) == *was, "with {words}");
            assert_eq!(c.can_undo(), Some(*words));
        }
        assert!(look(&c) == end && c.can_do_again().is_none());

        // Another deed after an undo: what was undone is gone for good.
        c.paused = true;
        c.undo(gpu).unwrap();
        land(&mut c);
        assert!(c.paused, "it stands still if it did before");
        c.pending_moons.push(throw(1, 0.6, [0.0; 2]));
        c.plan(0.0);
        assert!(c.can_do_again().is_none() && c.can_undo() == Some("Moon 2 moved"));
    }

    /// Somebody goes back in time and throws the moon another way. That drops what came
    /// after, and undo brings it back.
    #[test]
    fn what_a_throw_in_the_past_dropped_comes_back() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
        c.speed = 0.5;
        play(&mut c, 60);
        c.pending_moons.push(throw(0, 0.8, [-0.2, 0.0]));
        play(&mut c, 60);
        let whole = look(&c);
        c.request_seek(gpu, 10).unwrap();
        land(&mut c);
        assert!(c.looking_back() && c.can_undo().is_some());
        let there = look(&c);
        c.pending_moons.push(throw(0, 0.7, [0.0; 2]));
        c.paused = false;
        play(&mut c, 40);
        assert!(look(&c).3 != whole.3 && !c.looking_back());
        c.undo(gpu).unwrap();
        land(&mut c);
        assert!(c.looking_back() && look(&c) == there);
        let end = c.timeline.as_ref().unwrap().final_tick;
        c.request_seek(gpu, end).unwrap();
        land(&mut c);
        assert!(look(&c) == whole && !c.looking_back());
        // And the first throw can be taken back still.
        assert_eq!(c.undo(gpu).as_deref(), Some("Moon 1 thrown"));
        land(&mut c);
        assert_eq!((c.sim().edits.len(), c.can_undo()), (0, None));
    }

    /// A preset's own throw is not the player's. A change before it cancels it, and
    /// without that change it is still to come.
    #[test]
    fn a_presets_throw_is_not_undone_but_comes_again() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 1024, 7, None, None, 4).unwrap();
        c.speed = 6.0;
        play(&mut c, 30);
        c.pending_moons.push(throw(0, 0.6, [0.0; 2]));
        play(&mut c, 30);
        assert!(c.throw.is_none());
        c.undo(gpu).unwrap();
        land(&mut c);
        assert!(c.throw.is_some());
        play(&mut c, 500);
        assert_eq!((c.sim().edits.len(), c.can_undo()), (1, None));
    }

    /// Only so many, and an opened file has none.
    #[test]
    fn a_long_run_forgets_its_first_deeds() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        for k in 0..MOST + 5 {
            let mass = 1e-5 * (1.0 + (k % 2) as f64);
            c.pending_moons.push(throw(0, 0.8, [0.0; 2]));
            c.pending_moons.push(MoonChange::Mass { id: 0, mass });
            play(&mut c, 40);
        }
        for _ in 0..MOST {
            c.undo(gpu).unwrap();
            land(&mut c);
        }
        assert!(c.undo(gpu).is_none() && c.sim().edits.len() > 5);
    }

    /// With a moon in the hand time goes on to the end of a step and waits there, so
    /// that nothing jumps when it is let go.
    #[test]
    fn time_waits_for_the_hand_where_a_step_ends() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        for before in [7, 11, 20, 33] {
            play(&mut c, before);
            let (from, tick) = (c.tau(), c.run.tick());
            c.held = true;
            let mut last = from;
            for _ in 0..12 {
                play(&mut c, 1);
                let now = c.tau() + (c.run.tick() - tick) as f64 * c.dt();
                assert!((last..last + 0.2 * c.dt()).contains(&now), "{last} {now}");
                last = now;
            }
            assert_eq!(c.tau(), 0.0, "{before}");
            assert!(c.run.tick() <= tick + 1);
            let still = c.run.tick();
            play(&mut c, 60);
            assert_eq!((c.run.tick(), c.tau()), (still, 0.0));
            c.held = false;
        }
        // Once round takes a quarter of a minute, and near the hand longer.
        let seconds = |c: &mut Clock| {
            let at = |c: &Clock| {
                (c.sim().time() + c.tau()) / cosmos_reference::comparison::moon_period()
            };
            let from = at(c);
            play(c, 240);
            4.0 / (at(c) - from)
        };
        let round = seconds(&mut c);
        assert!((round - crate::pace::ROUND).abs() < 0.01, "{round}");
        c.hand = 0.25;
        let round = seconds(&mut c);
        assert!((round - 4.0 * crate::pace::ROUND).abs() < 0.01, "{round}");
        assert_eq!(c.speed, 1.0 / crate::pace::ROUND);
    }
}
