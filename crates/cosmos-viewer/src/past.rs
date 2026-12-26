//! Undo for a new run: when one takes the place of the player's own, by Start again, with
//! another number of particles or from a file, that one is kept as its record, with all
//! that can be undone in it. It comes back the way a ring does that waited at Saturn:
//! made anew, and played to where it was ([`Clock::resume`]).

use crate::Gfx;
use crate::deeds::Deeds;
use crate::frame::Then;
use crate::loading::Job;
use crate::opening::Opening;
use crate::presets::Throw;
use crate::sim::Clock;
use cosmos_core::replay::Replay;
use cosmos_core::scenario::RingKind;
use std::sync::Arc;

/// How many are kept.
const MOST: usize = 4;

/// A run that another one took the place of.
pub struct Kept {
    replay: Arc<Replay>,
    /// Where it was in its record, and the time shown past that.
    tick: u64,
    owed: f64,
    deeds: Deeds,
    throw: Option<Throw>,
    selected: u32,
    thrown: bool,
    opening: Option<&'static Opening>,
    /// What was done to it, for whoever wants it back.
    words: &'static str,
}

impl Kept {
    /// `None` for a run that is not the player's own: one from a file, or without a record.
    pub fn of(
        clock: &mut Clock,
        opening: Option<&'static Opening>,
        words: &'static str,
    ) -> Option<Self> {
        if clock.is_playback() {
            return None;
        }
        Some(Self {
            replay: Arc::new(clock.run.replay().ok()?),
            tick: clock.run.tick(),
            owed: clock.owed,
            deeds: std::mem::take(&mut clock.deeds),
            throw: clock.throw,
            selected: clock.selected,
            thrown: clock.thrown,
            opening,
            words,
        })
    }

    /// `clock` is this run again, at the end of its record: make it what it was.
    pub fn finish(self, ctx: &cosmos_gpu::GpuContext, clock: &mut Clock) {
        clock.deeds = self.deeds;
        (clock.throw, clock.thrown) = (self.throw, self.thrown);
        clock.selected = self.selected;
        clock.owed = self.owed;
        // The player was looking back in it.
        if self.tick < clock.run.tick() && clock.request_seek(ctx, self.tick).is_ok() {
            clock.owed_there = Some(self.owed);
        }
    }
}

/// The runs before the one on the screen, and those that undo has put away.
#[derive(Default)]
pub struct Past {
    before: Vec<Kept>,
    after: Vec<Kept>,
    /// The one on its way back to the screen. It is in neither list, so whatever happens
    /// to those meanwhile, it is there when its ring is.
    coming: Option<Coming>,
    /// How much had been done in the run on the screen when it came back. Once more is
    /// done, what was undone is gone for good.
    done: u64,
}

struct Coming {
    kept: Kept,
    /// It had been undone.
    again: bool,
    /// Something new was done since: what had been undone does not go back to its list.
    late: bool,
}

impl Past {
    /// Take the last one off its list, to make its ring. `None` if there is none.
    fn call(&mut self, again: bool) -> Option<Arc<Replay>> {
        self.stays_away();
        let list = match again {
            true => &mut self.after,
            false => &mut self.before,
        };
        let kept = list.pop()?;
        let replay = Arc::clone(&kept.replay);
        let late = false;
        self.coming = Some(Coming { kept, again, late });
        Some(replay)
    }

    /// The run on the screen goes: for a new one, or for the one that was called.
    fn keep(&mut self, kept: Option<Kept>) {
        match &self.coming {
            None => {
                self.after.clear();
                Self::put(&mut self.before, kept);
            }
            Some(c) if c.again => Self::put(&mut self.before, kept),
            Some(_) => Self::put(&mut self.after, kept),
        }
    }

    /// The one that was called does not come after all, but can be again.
    fn stays_away(&mut self) {
        match self.coming.take() {
            Some(c) if !c.again => Self::put(&mut self.before, Some(c.kept)),
            Some(c) if !c.late => Self::put(&mut self.after, Some(c.kept)),
            _ => {}
        }
    }

    /// The one that was called is there: that one, what to say of it, and what to offer. A
    /// run from a file was not kept, so there is no way on to it again.
    fn arrive(&mut self) -> Option<(Kept, Option<String>, Option<Then>)> {
        let Coming { kept, again, .. } = self.coming.take()?;
        let text = (!again).then(|| format!("Undone: {}", kept.words.to_lowercase()));
        let offer = self.after.last().map(|_| Then::DoAgain);
        Some((kept, text, offer))
    }

    fn put(list: &mut Vec<Kept>, kept: Option<Kept>) {
        list.extend(kept);
        if list.len() > MOST {
            list.remove(0);
        }
    }

    /// What undo and its opposite would bring back.
    pub fn words(&self) -> [Option<&'static str>; 2] {
        [&self.before, &self.after].map(|l| l.last().map(|k| k.words))
    }

    /// Once a frame, with how much has been done in the run on the screen. One that only
    /// stands in for another is none of the player's, and says nothing about that.
    pub fn look(&mut self, done: u64, stands_in: bool) {
        if done != self.done && !stands_in {
            self.after.clear();
            self.done = done;
            if let Some(c) = &mut self.coming {
                c.late = true;
            }
        }
    }
}

fn place(kind: RingKind) -> usize {
    match kind {
        RingKind::Standard => 0,
        RingKind::Saturn => 1,
    }
}

impl Gfx {
    /// The run on the screen is about to go, for `job`.
    pub(crate) fn keep_run(&mut self, job: &Job) {
        let past = &mut self.past[place(self.clock.kind())];
        let words = match job {
            Job::Start(n, preset) if (*n, *preset) == (self.clock.n, self.clock.preset) => {
                "Started again"
            }
            Job::Start(..) => "A new run",
            Job::Open(_) => "Opened a saved run",
            // It goes by the same words to the other side.
            Job::Return { .. } => past.coming.as_ref().map_or("", |c| c.kept.words),
            Job::RestartReplay | Job::Resume(_) => return,
        };
        past.keep(Kept::of(&mut self.clock, self.opening, words));
    }

    /// Nothing is left to undo in this run itself: bring back the one before it, or the
    /// one that was undone. Whether there is one.
    pub(crate) fn turn_back_a_run(&mut self, again: bool) -> bool {
        if self.loader.is_loading() || self.clock.seeking() || self.door.is_leaving() {
            return false;
        }
        let past = &mut self.past[place(self.clock.kind())];
        let Some(replay) = past.call(again) else {
            return false;
        };
        self.display.front.hush();
        self.queue(Job::Return { replay, again });
        true
    }

    /// The run that was wanted back is on the screen.
    pub(crate) fn is_back(&mut self) {
        let past = &mut self.past[place(self.clock.kind())];
        if let Some((kept, text, offer)) = past.arrive() {
            self.opening = kept.opening;
            kept.finish(&self.ctx, &mut self.clock);
            if let Some(text) = text {
                self.display.front.say(text, offer);
            }
        }
        self.past[place(self.clock.kind())].done = self.clock.deeds.count();
        (self.display.solid, self.display.guide) = (self.clock.run.is_solid(), None);
    }

    /// The one that was wanted back does not come after all, but can be asked for again.
    pub(crate) fn stays_away(&mut self) {
        self.past.iter_mut().for_each(Past::stays_away);
        // The small run that stood in is the player's from now on.
        if self.stands_in {
            self.past[place(self.clock.kind())].done = self.clock.deeds.count();
        }
    }

    /// Tell the buttons what there is to go back to.
    pub(crate) fn look_at_past(&mut self) {
        let done = self.clock.deeds.count();
        let past = &mut self.past[place(self.clock.kind())];
        past.look(done, self.stands_in);
        let [before, after] = past.words();
        let free = !self.loader.is_loading() && !self.clock.seeking();
        self.display.front.before = before.filter(|_| free);
        self.display.front.after = after.filter(|_| free);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::MoonChange;
    use cosmos_gpu::loading::Progress;

    fn play(c: &mut Clock, frames: usize) {
        for _ in 0..frames {
            let budget = c.plan(1.0 / 60.0);
            c.step(budget);
            assert!(c.error.is_none(), "{:?}", c.error);
        }
    }

    fn look(c: &Clock) -> (u64, u64, Vec<u8>) {
        let ring = c.run.backend();
        let sum = ring.sim.checksum_live(ring.client());
        (c.run.tick(), sum, c.run.encode().unwrap())
    }

    fn land(c: &mut Clock) {
        while c.seeking() {
            play(c, 1);
        }
    }

    /// Start again, and undo: the ring, its record and its file are the same to the last
    /// bit, what was done in it can be undone still and done again, and it goes on. Also
    /// for one that looked back.
    #[test]
    fn a_run_comes_back_as_it_was() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        for looks_back in [false, true] {
            let mut c = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
            assert!(c.want_solid(gpu, true));
            c.speed = 0.5;
            play(&mut c, 30);
            let untouched = look(&c);
            let (id, pos, push) = (0, [0.8, 0.0], [-0.2, 0.0]);
            c.pending_moons.push(MoonChange::Throw { id, pos, push });
            play(&mut c, 30);
            let (mass, pos, push) = (2e-5, [0.0, 0.7], [0.0; 2]);
            c.pending_moons.push(MoonChange::Add { mass, pos, push });
            play(&mut c, 30);
            c.undo(gpu).unwrap();
            land(&mut c);
            play(&mut c, 5);
            let end = look(&c);
            if looks_back {
                c.request_seek(gpu, 10).unwrap();
                land(&mut c);
            }
            let was = look(&c);
            let kept = Kept::of(&mut c, None, "Started again").unwrap();
            c.restart(gpu, 4096, 0, None).unwrap();
            play(&mut c, 20);
            assert!(look(&c) != was && c.can_undo().is_none());
            let replay = Arc::clone(&kept.replay);
            let mut c = Clock::resume(gpu, replay, &Progress::default()).unwrap();
            assert!(look(&c) == end, "at its end first");
            kept.finish(gpu, &mut c);
            land(&mut c);
            assert!(look(&c) == was, "looks back: {looks_back}");
            assert_eq!(c.looking_back(), looks_back);
            assert_eq!(c.can_undo(), Some("Moon 1 thrown"));
            assert_eq!(c.can_do_again(), Some("Moon 2 added"));
            c.speed = 0.5;
            let undone = c.undo(gpu);
            assert!(undone.is_some(), "{looks_back}: {:?}", c.error);
            land(&mut c);
            assert!(look(&c) == untouched);
            c.do_again(gpu).unwrap();
            land(&mut c);
            assert!(look(&c) == was);
            c.paused = false;
            play(&mut c, 30);
            assert!(c.run.tick() > was.0);
        }
    }

    /// The program ended here: something was done while the run that had been undone was on
    /// its way back, and that cleared the list it was to be taken from.
    #[test]
    fn a_deed_while_a_run_comes_back_does_not_lose_it() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        let mut kept = |words| Kept::of(&mut c, None, words);
        let with_one_undone = |kept: Option<Kept>| Past {
            after: kept.into_iter().collect(),
            ..Default::default()
        };
        // Ctrl + Y, and then a moon is thrown before it is there.
        let mut past = with_one_undone(kept("Started again"));
        assert!(past.call(true).is_some());
        past.look(1, false);
        past.keep(kept("Started again"));
        let coming = past.coming.take().expect("it comes all the same");
        assert_eq!(coming.kept.words, "Started again");
        assert_eq!(past.words(), [Some("Started again"), None]);
        // If it is stopped after that deed, it is as gone as the others that were undone.
        let mut past = with_one_undone(kept("Started again"));
        past.call(true).unwrap();
        past.look(1, false);
        past.stays_away();
        assert_eq!(past.words(), [None, None]);
        // Without one it is back in its place.
        let mut past = with_one_undone(kept("Started again"));
        past.call(true).unwrap();
        past.look(0, false);
        past.stays_away();
        assert_eq!(past.words(), [None, Some("Started again")]);
        // One to go back to stays, whatever is done.
        let mut past = Past::default();
        past.keep(kept("A new run"));
        past.call(false).unwrap();
        past.look(1, false);
        past.stays_away();
        assert_eq!(past.words(), [Some("A new run"), None]);
        // And where there is none, nothing happens.
        assert!(past.call(true).is_none() && past.coming.is_none());
    }

    /// After an opened file was taken back, "Do it again" did nothing.
    #[test]
    fn only_what_was_kept_can_be_done_again() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        for kept in [true, false] {
            let mut past = Past::default();
            past.keep(Kept::of(&mut c, None, "Opened a saved run"));
            past.call(false).unwrap();
            // The file's own run is none of the player's.
            let on_screen = Kept::of(&mut c, None, "Opened a saved run");
            past.keep(on_screen.filter(|_| kept));
            let (_, text, offer) = past.arrive().unwrap();
            assert_eq!(text.unwrap(), "Undone: opened a saved run");
            assert_eq!(offer.is_some(), kept);
            // To do it again needs no words.
            if kept {
                past.call(true).unwrap();
                past.keep(Kept::of(&mut c, None, "Opened a saved run"));
                assert!(past.arrive().unwrap().1.is_none());
            }
        }
    }

    /// With little memory a small run stands in for the one on its way. It has no deeds, and
    /// so all that was undone before was gone.
    #[test]
    fn a_run_that_stands_in_clears_nothing() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        let mut kept = |words| Kept::of(&mut c, None, words);
        let mut past = Past {
            after: [kept("Started again"), kept("A new run")]
                .into_iter()
                .flatten()
                .collect(),
            done: 5,
            ..Default::default()
        };
        past.call(true).unwrap();
        past.keep(kept("A new run"));
        past.look(0, true);
        assert_eq!(past.words(), [Some("A new run"), Some("Started again")]);
        past.stays_away();
        assert_eq!(past.after.len(), 2, "both that were undone");
        // A run of the player's own does.
        past.look(0, false);
        assert_eq!(past.words(), [Some("A new run"), None]);
    }

    /// So many are kept, and what was undone goes once something new is done.
    #[test]
    fn what_was_undone_goes_with_the_next_deed() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        let mut past = Past::default();
        for _ in 0..MOST + 2 {
            let kept = Kept::of(&mut c, None, "A new run");
            Past::put(&mut past.before, kept);
        }
        assert_eq!(past.before.len(), MOST);
        let kept = Kept::of(&mut c, None, "Started again");
        Past::put(&mut past.after, kept);
        past.look(c.deeds.count(), false);
        assert_eq!(past.words(), [Some("A new run"), Some("Started again")]);
        let mass = 1e-5;
        c.pending_moons.push(MoonChange::Mass { id: 0, mass });
        c.plan(0.0);
        past.look(c.deeds.count(), false);
        assert_eq!(past.words(), [Some("A new run"), None]);
    }
}
