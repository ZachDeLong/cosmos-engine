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

/// What is taken back while a moon waits for the ring. It has no number yet.
const COMING: &str = "the moon that was coming";
/// The same for another change, if both come within one picture.
const CHANGE: &str = "The last change";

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
        match self.pending_moons.last().filter(|_| free) {
            Some(MoonChange::Add { .. }) => return Some(COMING),
            Some(_) => return Some(CHANGE),
            None => {}
        }
        let last = self.deeds.done.last().filter(|_| free);
        last.map(|d| d.words.as_str())
    }

    /// The same for what was taken back last. A moon that waits is a new deed already, and
    /// would be left behind.
    pub fn can_do_again(&self) -> Option<&str> {
        let free = self.seek.is_none() && self.run.halted().is_none();
        let free = free && self.pending_moons.is_empty();
        let last = self.deeds.undone.last().filter(|_| free);
        last.map(|(_, d)| d.words.as_str())
    }

    /// Whether something that was taken back can be done again.
    pub fn has_undone(&self) -> bool {
        !self.deeds.undone.is_empty()
    }

    /// Take the last deed back. The run goes there as in a seek, and on from there if it
    /// was going. Returns what was undone. A moon that the ring has not taken yet goes
    /// first, and the run does not change.
    pub fn undo(&mut self, ctx: &GpuContext) -> Option<String> {
        let words = self.can_undo()?.to_string();
        if self.pending_moons.pop().is_some() {
            self.deeds.undone.clear();
            return Some(words);
        }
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
    use cosmos_core::replay::Event;
    use cosmos_core::rng::Rng;
    use cosmos_core::run4::{MAX_MOONS, MoonEvent};
    use cosmos_gpu::loading::Progress;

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

    /// A moon that waits for its kernels is taken back before what the ring has taken, and
    /// whoever goes to another moment leaves it behind. It came to the ring in the middle of
    /// the way back, was refused, and the run ended with an error.
    #[test]
    fn a_moon_that_waits_is_taken_back_first() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        assert!(c.want_solid(gpu, true));
        (c.speed, c.slow.on) = (40.0, false);
        c.room_for = 2;
        let add = |k: usize| {
            let (pos, push) = ([0.0, 0.5 + 0.1 * k as f64], [0.0; 2]);
            let mass = 1e-9;
            MoonChange::Add { mass, pos, push }
        };
        play(&mut c, 5);
        assert!(c.run.tick() > 0);
        for round in 0..2 {
            c.pending_moons.extend([0, 1, 2].map(add));
            play(&mut c, 5);
            assert_eq!((c.moon_count(), c.pending_moons.len()), (2, 2));
            if round == 1 {
                break;
            }
            let was = c.run.tick();
            for left in [1, 0] {
                assert_eq!(c.undo(gpu).as_deref(), Some(COMING));
                assert_eq!((c.pending_moons.len(), c.moon_count()), (left, 2));
                assert!(!c.seeking() && !c.has_undone() && c.run.tick() == was);
            }
            assert_eq!(c.undo(gpu).as_deref(), Some("Moon 2 added"));
            assert!(c.has_undone());
            land(&mut c);
            assert_eq!(c.moon_count(), 1);
        }
        c.request_seek(gpu, 0).unwrap();
        land(&mut c);
        c.room_for = cosmos_core::run4::MAX_MOONS;
        play(&mut c, 5);
        assert_eq!((c.moon_count(), c.pending_moons.len()), (1, 0));
    }

    /// The masses of the moons that were ever added to this run, in order, and when.
    fn added(events: &[Event]) -> Vec<(u64, u64)> {
        let adds = |e: &Event| match e {
            Event::Moons(MoonEvent::Add { tick, moon }) => Some((*tick, moon.mass.to_bits())),
            _ => None,
        };
        events.iter().filter_map(adds).collect()
    }

    /// Throws, undo, going back in time, saving and opening at random, while kernels are
    /// there or not. A moon that was added waits, or is in the record: none is lost, none
    /// comes twice, and nothing is refused. What is taken back leaves the file as it was.
    /// `COSMOS_MIX` is the number of runs, and `COSMOS_MIX_FIRST` the first of them.
    #[test]
    fn no_moon_is_lost_whatever_a_player_does() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let set = |name, or| std::env::var(name).map_or(or, |v| v.parse().unwrap());
        let (first, runs) = (set("COSMOS_MIX_FIRST", 0), set("COSMOS_MIX", 3));
        let path = std::env::temp_dir().join(format!("mix-{}.cosmosrp", std::process::id()));
        let mut did = std::collections::BTreeMap::<&str, u32>::new();
        for seed in first..first + runs {
            let mut rng = Rng::new(seed);
            let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
            assert!(c.want_solid(gpu, true));
            (c.speed, c.slow.on) = (10.0, false);
            c.room_for = 1;
            // The files from before each deed, and those with it. Moons that wait.
            let (mut done, mut undone) = (Vec::new(), Vec::new());
            let mut waits = Vec::<u64>::new();
            let (mut weight, mut most) = (0, 0);
            for turn in 0..120 {
                let at = format!("run {seed}, turn {turn}");
                let mut pick = |n: usize| (rng.uniform() * n as f64) as usize;
                // In every other run moons crowd in, and what was undone is often done again.
                let dice = match pick(2) {
                    0 if seed % 2 == 1 => 0,
                    0 if !undone.is_empty() => 10,
                    _ => pick(16),
                };
                let what = match dice {
                    0..=4 if c.can_add_moon() => {
                        weight += 1;
                        let mass = 1e-9 * (1.0 + weight as f64 / 1024.0);
                        let pos = [0.0, 0.45 + 0.05 * pick(10) as f64];
                        let push = [0.0; 2];
                        c.pending_moons.push(MoonChange::Add { mass, pos, push });
                        waits.push(mass.to_bits());
                        "add"
                    }
                    // One at a time: a moon that is put away cannot be thrown.
                    5 | 6 if c.pending_moons.len() == waits.len() => {
                        let all = c.sim().shown_moons(0.0);
                        let Some(m) = all.get(pick(all.len().max(1))) else {
                            continue;
                        };
                        let id = m.id;
                        c.pending_moons.push(match pick(3) {
                            0 => MoonChange::Remove { id },
                            1 => MoonChange::Mass { id, mass: 2e-9 },
                            _ => throw(id, 0.6 + 0.05 * pick(5) as f64, [0.0; 2]),
                        });
                        "change"
                    }
                    7..=9 => {
                        let (with, was) = (c.run.encode().unwrap(), waits.len());
                        match c.undo(gpu).as_deref() {
                            Some(COMING) => {
                                waits.pop().expect(&at);
                                undone.clear();
                                assert!(c.run.encode().unwrap() == with, "{at}");
                                "undo of one that waits"
                            }
                            Some(CHANGE) => {
                                assert!(!c.seeking(), "{at}");
                                undone.clear();
                                "undo of a change at once"
                            }
                            Some(_) => {
                                assert_eq!(was, 0, "{at}: a moon that waits goes first");
                                land(&mut c);
                                let before: Vec<u8> = done.pop().expect(&at);
                                assert!(c.run.encode().unwrap() == before, "{at}");
                                undone.push((with, before));
                                "undo"
                            }
                            None => continue,
                        }
                    }
                    10 => {
                        if c.do_again(gpu).is_none() {
                            let free = c.pending_moons.is_empty();
                            assert!(!free || undone.is_empty(), "{at}");
                            continue;
                        }
                        assert!(waits.is_empty(), "{at}: a moon that waits is lost");
                        land(&mut c);
                        let (with, before) = undone.pop().expect(&at);
                        assert!(c.run.encode().unwrap() == with, "{at}");
                        done.push(before);
                        "again"
                    }
                    11 => {
                        let end = c.timeline.as_ref().expect("recorded").final_tick;
                        let to = match pick(3) {
                            0 => end,
                            _ => pick(end as usize + 1) as u64,
                        };
                        let (before, was) = (added(c.run.events()), c.run.tick());
                        c.request_seek(gpu, to).unwrap();
                        let moved = c.seeking();
                        land(&mut c);
                        assert_eq!(added(c.run.events()), before, "{at}");
                        if moved {
                            waits.clear();
                        } else {
                            assert_eq!(c.run.tick(), was, "{at}");
                        }
                        c.paused = false;
                        "seek"
                    }
                    12 => {
                        let _ = std::fs::remove_file(&path);
                        c.save(&path).unwrap();
                        let replay = Clock::read(&path, |_, _| Ok(())).unwrap();
                        assert_eq!(added(replay.events()), added(c.run.events()), "{at}");
                        if pick(2) == 0 {
                            let progress = Progress::default();
                            let new = Clock::resume(gpu, replay.into(), &progress).unwrap();
                            assert_eq!(added(new.run.events()), added(c.run.events()), "{at}");
                            c = new;
                            (c.speed, c.slow.on, c.room_for) = (10.0, false, 1);
                            (done, undone, waits) = Default::default();
                            "open"
                        } else {
                            "save"
                        }
                    }
                    // Kernels come, or a moon more needs others.
                    13 => {
                        c.room_for = MAX_MOONS;
                        "kernels"
                    }
                    14 => {
                        c.room_for = c.moon_count() + pick(2);
                        "no kernels"
                    }
                    _ => "wait",
                };
                *did.entry(what).or_default() += 1;
                for _ in 0..pick(4) {
                    let (before, was) = (added(c.run.events()), c.run.encode().unwrap());
                    let (count, tick, past) = (c.deeds.count(), c.run.tick(), c.looking_back());
                    play(&mut c, 1);
                    most = most.max(c.moon_count() + c.moons_waiting().count());
                    assert!(most <= MAX_MOONS, "{at}: {most} moons");
                    let left: Vec<_> = c.moons_waiting().map(|(_, m)| m.to_bits()).collect();
                    let came = waits.len() - left.len();
                    assert_eq!(left, waits[came..], "{at}");
                    // Whoever changes something in the past drops what came later.
                    let deed = c.deeds.count() > count;
                    let stays = |a: &&(u64, u64)| !(deed && past) || a.0 <= tick;
                    let mut want: Vec<_> = before.iter().filter(stays).map(|a| a.1).collect();
                    want.extend(waits.drain(..came));
                    let now: Vec<_> = added(c.run.events()).iter().map(|a| a.1).collect();
                    if deed && past {
                        // At that very tick both are possible.
                        assert!(now.ends_with(&want[want.len() - came..]), "{at}");
                    } else {
                        assert_eq!(now, want, "{at}");
                    }
                    if deed {
                        done.push(was);
                        undone.clear();
                    }
                    if done.len() > MOST {
                        done.remove(0);
                    }
                }
            }
            assert!(
                seed % 2 == 0 || most == MAX_MOONS,
                "run {seed}: {most} moons"
            );
            c.room_for = MAX_MOONS;
            play(&mut c, 3);
            assert_eq!(c.moons_waiting().count(), 0, "run {seed}: all have come");
        }
        let _ = std::fs::remove_file(&path);
        println!("{runs} runs from {first}: {did:?}");
        for what in [
            "add",
            "undo of one that waits",
            "undo",
            "again",
            "seek",
            "open",
        ] {
            assert!(did.contains_key(what), "{what} never came: {did:?}");
        }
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
