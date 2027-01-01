//! How much of the ring patch's simulation each frame does, so that the picture
//! keeps its 60 frames a second (docs/RING-PATCH.md, section 7).
//!
//! If a step fits into a frame beside the drawing, whole steps are done when
//! they are due. If not, a step is spread over several frames, and time in the
//! patch goes on in proportion to the work done: slower than asked for, but
//! evenly. What each pass takes on this card is learned from its own clock.

use cosmos_gpu::Client;
use cosmos_gpu::patch::{Gravity, Patch};
use std::collections::BTreeMap;

/// A frame at 60 a second, in ms.
pub const FRAME: f64 = 1e3 / 60.0;
/// Kept free in every frame, because they are uneven.
const SPARE: f64 = 1.5;
/// Whole steps may use up this much of that before they are spread.
const LATE: f64 = 0.8;
/// The steps get this much of a frame, even if drawing takes all of it.
const LEAST: f64 = 3.0;
/// The longest that a piece of a pass should take, in ms.
const PIECE: f64 = 1.0;
/// A frame may do this much more than its share, to make up for one that did
/// less.
const OVER: f64 = 1.25;
/// How quickly costs follow what is measured. The first few times may correct
/// them at once, because what a new patch starts with is no more than a guess.
const LEARN: f64 = 0.2;
const FEW: u32 = 8;
/// How many times as long as it needs a step may seem to take. Clumps make it up
/// to twice as long. Beyond that, something else keeps the card or the processor
/// busy, and doing less would not help.
const MOST: f64 = 4.0;
/// No card is ten times as fast as the one that [`Steps::costs`] is about.
const FASTEST: f64 = 0.1;
/// A step between all pairs takes at most about so many times as long in pieces.
const CUT: f64 = 2.5;
/// So many frames in pieces until a whole step is tried again, at first and at
/// most.
const AGAIN: [u32; 2] = [30, 1800];

/// What is stepped: a patch, or a stand-in for one in tests.
pub trait Steps {
    /// Milliseconds of each pass of a step on some card.
    fn costs(&self) -> Vec<f64>;
    /// Whether a whole step always takes about as long, and one in pieces longer:
    /// the sum over all pairs.
    fn is_steady(&self) -> bool;
    fn whole(&mut self);
    /// Start a step whose passes are cut into so many pieces.
    fn begin(&mut self, pieces: &[u32]);
    /// The pass that is on, its next piece and how many it has.
    fn next(&self) -> Option<(usize, u32, u32)>;
    /// Do that piece. True if it was the last of the step.
    fn go_on(&mut self) -> bool;
}

pub struct OnCard<'a>(pub &'a mut Patch, pub &'a Client);

impl Steps for OnCard<'_> {
    fn costs(&self) -> Vec<f64> {
        self.0.costs()
    }

    fn is_steady(&self) -> bool {
        self.0.gravity() == Gravity::Pairs
    }

    fn whole(&mut self) {
        self.0.step(self.1);
    }

    fn begin(&mut self, pieces: &[u32]) {
        self.0.begin(self.1, pieces);
    }

    fn next(&self) -> Option<(usize, u32, u32)> {
        self.0.next_piece()
    }

    fn go_on(&mut self) -> bool {
        self.0.go_on(self.1)
    }
}

pub struct Pace {
    /// Milliseconds of each pass of a step on this card.
    costs: Vec<f64>,
    /// The sum of what [`Steps::costs`] says.
    plain: f64,
    /// How many times as long a whole step takes while nothing else is on. At
    /// first that is what it took when the patch was made. That may have been a
    /// bad moment, but no step can take less time than it needs. So this goes
    /// down as soon as one does, and up slowly.
    needs: f64,
    /// Costs and needs learned before gravity was switched, by the number of
    /// passes.
    others: BTreeMap<usize, (Vec<f64>, f64)>,
    /// How many times were measured.
    times: u32,
    again: Again,
    /// Milliseconds that drawing takes, and that the card waits for it.
    draw: f64,
    /// The passes of the last frame and what they were expected to take.
    done: Vec<(usize, f64)>,
    /// The last frame did whole steps, or none, and perhaps only to try one.
    whole: bool,
    trial: bool,
    steady: bool,
}

/// In pieces a step between all pairs takes longer, so from them nobody learns
/// that whole ones would fit. Now and then one is tried.
struct Again {
    /// Frames since the last one, and how many it takes until the next.
    waited: u32,
    patience: u32,
    /// How long a step in pieces seemed to take then.
    seemed: f64,
}

impl Again {
    const NEW: Self = Self {
        waited: 0,
        patience: AGAIN[0],
        seemed: 0.0,
    };

    /// Soon if something has changed for the better since the last one.
    fn is_due(&self, seems: f64) -> bool {
        self.waited >= self.patience || self.waited >= AGAIN[0] && seems < 0.8 * self.seemed
    }

    fn tried(&mut self, seems: f64) {
        *self = Self {
            waited: 0,
            patience: (2 * self.patience).min(AGAIN[1]),
            seemed: seems,
        };
    }
}

impl Pace {
    /// `step_ms` is what a step took when the patch was made, and `draw` what
    /// drawing took last.
    pub fn new(steps: &impl Steps, step_ms: f64, draw: f64) -> Self {
        let plain = steps.costs();
        let all: f64 = plain.iter().sum();
        let slower = step_ms / all;
        Self {
            costs: plain.iter().map(|c| c * slower).collect(),
            plain: all,
            needs: slower,
            others: BTreeMap::new(),
            times: 0,
            again: Again::NEW,
            draw,
            done: Vec::new(),
            whole: true,
            trial: false,
            steady: steps.is_steady(),
        }
    }

    /// How long a step takes, in ms.
    pub fn step_ms(&self) -> f64 {
        self.costs.iter().sum()
    }

    /// How many times as long as [`Steps::costs`] says.
    pub fn slower(&self) -> f64 {
        self.step_ms() / self.plain
    }

    pub fn draw_ms(&self) -> f64 {
        self.draw
    }

    /// Milliseconds for steps in a frame that takes `draw` to draw.
    fn room_beside(draw: f64) -> f64 {
        (FRAME - SPARE - draw).max(LEAST)
    }

    /// Whether steps of this length, one every frame, leave enough time.
    pub fn keeps_up(&self, step_ms: f64) -> bool {
        step_ms <= FRAME - SPARE - self.draw
    }

    /// Gravity may have been switched, or a boulder needs more moves. A step takes
    /// other passes then.
    fn follow(&mut self, steps: &impl Steps) {
        let plain = steps.costs();
        if plain.len() == self.costs.len() || steps.next().is_some() {
            return;
        }
        let slower = self.slower();
        self.plain = plain.iter().sum();
        let new = || (plain.iter().map(|c| c * slower).collect(), self.needs);
        let (costs, needs) = self.others.remove(&plain.len()).unwrap_or_else(new);
        let old = (std::mem::replace(&mut self.costs, costs), self.needs);
        self.others.insert(old.0.len(), old);
        self.needs = needs;
        self.steady = steps.is_steady();
        self.again = Again::NEW;
        self.done.clear();
    }

    /// Do a frame's share. `asked` steps should pass in it. `part` is how far
    /// the picture is from the last step to the next, from 0 to 1. Returns how
    /// many steps pass.
    pub fn frame(&mut self, steps: &mut impl Steps, part: &mut f64, asked: f64) -> f64 {
        self.follow(steps);
        self.done.clear();
        let room = Self::room_beside(self.draw);
        let all = self.step_ms();
        let before = *part;
        let mut finished = 0.0;
        let whole = if self.steady {
            self.needs * self.plain
        } else {
            all
        };
        let fits = whole <= room + if self.whole { LATE } else { 0.0 };
        let mut again = false;
        if fits {
            self.again = Again::NEW;
        } else if self.steady {
            self.again.waited += 1;
            again = all < CUT * room && self.again.is_due(all);
        }
        self.whole = steps.next().is_none() && (fits || again);
        self.trial = self.whole && !fits;
        if self.whole {
            *part += asked;
            let most = (room / all).floor().max(1.0);
            finished = part.floor().min(most);
            for _ in 0..finished as u32 {
                steps.whole();
                self.done.extend(self.costs.iter().copied().enumerate());
            }
            *part -= finished;
            if again && finished > 0.0 {
                self.again.tried(all);
            }
        } else {
            let can = room / all;
            let share = asked.min(can);
            // If the picture is far ahead of the work, as after a whole step,
            // it goes slower until that has caught up.
            let ahead = *part - self.share(steps);
            let mut want = *part + share.min(OVER * can - ahead).max(0.25 * share);
            let (mut spent, mut mixed) = (0.0, false);
            loop {
                let Some((pass, piece, of)) = steps.next() else {
                    if want <= 0.0 || fits || again {
                        break;
                    }
                    if steps.costs().len() != self.costs.len() {
                        self.follow(steps);
                        mixed = true;
                    }
                    let pieces: Vec<u32> = (self.costs.iter())
                        .map(|c| (c / PIECE).ceil() as u32)
                        .collect();
                    steps.begin(&pieces);
                    continue;
                };
                // The last piece only once the picture has come that far.
                let last = pass + 1 == self.costs.len() && piece + 1 == of;
                if want < if last { 1.0 } else { self.share(steps) } {
                    break;
                }
                let cost = self.costs[pass] / f64::from(of);
                if spent > 0.0 && spent + cost > OVER * room {
                    break;
                }
                if steps.go_on() {
                    want -= 1.0;
                    finished += 1.0;
                }
                spent += cost;
                self.done.push((pass, cost));
            }
            if mixed {
                // Passes of two kinds of step: nothing to learn from their time.
                self.done.clear();
            }
            *part = want.max(0.0);
        }
        // A little late is only the frames' unevenness. What is just short of a step is none.
        if *part >= 1.0 {
            *part = 0.999;
        }
        finished + *part - before
    }

    /// The share of the step under way that is done.
    fn share(&self, steps: &impl Steps) -> f64 {
        steps.next().map_or(0.0, |(pass, piece, of)| {
            let now = self.costs[pass] * f64::from(piece) / f64::from(of);
            (self.costs[..pass].iter().sum::<f64>() + now) / self.step_ms()
        })
    }

    /// How long the card took for the last frame's steps and for drawing it, in
    /// ms, if it says.
    pub fn took(&mut self, steps: Option<f64>, draw: Option<f64>) {
        // While time stands still no frame does any steps, and what the last one
        // did must not count again.
        let done = std::mem::take(&mut self.done);
        let expected: f64 = done.iter().map(|d| d.1).sum();
        // A clock that shows no time at all is broken.
        if let Some(ms) = steps.filter(|ms| expected > 0.05 && *ms > 0.0) {
            let ratio = ms / expected;
            if self.times < FEW && ratio < 0.4 {
                // The first guess was far off, so all of it was.
                let by = ratio.max(0.1).powf(0.75);
                self.costs.iter_mut().for_each(|c| *c *= by);
            } else if !self.trial {
                // One odd frame must not count for much.
                let by = ratio.clamp(0.5, 2.0).powf(LEARN);
                let mut passes: Vec<usize> = done.iter().map(|d| d.0).collect();
                passes.sort_unstable();
                passes.dedup();
                passes.into_iter().for_each(|k| self.costs[k] *= by);
            }
            self.times = self.times.saturating_add(1);
            if self.whole && self.steady {
                let steps = (done.len() / self.costs.len()) as f64;
                let took = ms / (steps * self.plain);
                self.needs = match took < self.needs {
                    true => took,
                    false => self.needs + 0.02 * (took.min(1.5 * self.needs) - self.needs),
                };
            }
            let now = self.slower();
            self.needs = self.needs.min(now).max(FASTEST);
            let back = now.clamp(FASTEST, MOST * self.needs) / now;
            self.costs.iter_mut().for_each(|c| *c *= back);
        }
        if let Some(ms) = draw {
            let by = if ms > self.draw { 0.3 } else { 0.15 };
            self.draw += (ms.min(3.0 * self.draw + 1.0) - self.draw) * by;
        }
    }
}

/// How finely the picture is drawn: the share of the window's pixels along each
/// side. It stays at 1 unless a card takes very long for them, such as the one
/// built into a processor.
pub struct Fineness {
    share: f64,
    most: f64,
    aim: f64,
    /// Milliseconds that the pixels took in the last frames, and how many there
    /// were since the last change.
    ms: [f64; Fineness::JUDGE],
    frames: u32,
}

impl Default for Fineness {
    fn default() -> Self {
        Self {
            share: 1.0,
            most: Self::MOST,
            aim: Self::AIM,
            ms: [0.0; Self::JUDGE],
            frames: 0,
        }
    }
}

impl Fineness {
    /// Fewer pixels if they take longer than this, in ms, and then as many as
    /// should take the other.
    const MOST: f64 = 10.0;
    const AIM: f64 = 6.5;
    const LEAST: f64 = 0.4;
    /// Frames until a change is judged, by the middle one, and until there may be
    /// more pixels. The first two times may still be those from before it.
    const JUDGE: usize = 5;
    const PATIENCE: u32 = 120;

    /// With other limits than those, and `share` at first.
    pub fn new(share: f64, most: f64, aim: f64) -> Self {
        Self {
            share,
            most,
            aim,
            ..Self::default()
        }
    }

    pub fn share(&self) -> f64 {
        self.share
    }

    /// The passes that work on every pixel took so many ms in the last frame.
    pub fn took(&mut self, ms: f64) {
        self.ms[self.frames as usize % Self::JUDGE] = ms;
        self.frames += 1;
        if (self.frames as usize) < Self::JUDGE {
            return;
        }
        let mut last = self.ms;
        last.sort_unstable_by(f64::total_cmp);
        let ms = last[Self::JUDGE / 2];
        let aim = self.share * (self.aim / ms.max(0.1)).sqrt();
        let aim = ((aim * 20.0).floor() / 20.0).clamp(Self::LEAST, 1.0);
        let fewer = ms > self.most && aim < self.share;
        let more = aim > self.share + 0.08 && self.frames >= Self::PATIENCE;
        if fewer || more {
            (self.share, self.frames) = (aim, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A patch that is not there. Its card takes `slower` times as long as the
    /// costs say, and some passes much longer than they do.
    struct Fake {
        costs: Vec<f64>,
        real: Vec<f64>,
        /// How many times as long a step in pieces takes.
        cut: f64,
        now: Option<(usize, u32, Vec<u32>)>,
        steps: u32,
        /// After every so many steps the last passes are done once more or once
        /// less, as with a boulder that needs another number of moves.
        changes: u32,
        /// How many times as long as the first time they take then.
        more: f64,
        /// The longer steps have no sum over all pairs: gravity is switched.
        switched: bool,
        /// Milliseconds of work since the last frame.
        spent: f64,
    }

    impl Fake {
        fn new(slower: f64) -> Self {
            let costs = vec![0.3, 0.2, 0.2, 0.4, 0.6, 0.5, 1.0, 4.0, 0.3, 0.6];
            let odd = [1.0, 1.6, 0.6, 1.0];
            let real = costs.iter().enumerate();
            let real = real.map(|(k, c)| c * slower * odd[k % 4]).collect();
            Self {
                costs,
                real,
                cut: 1.0,
                now: None,
                steps: 0,
                changes: u32::MAX,
                more: 1.0,
                switched: false,
                spent: 0.0,
            }
        }

        fn stepped(&mut self) {
            self.steps += 1;
            if self.steps.is_multiple_of(self.changes) {
                self.do_last_passes(if self.costs.len() > 10 { 1 } else { 2 });
            }
        }

        fn do_last_passes(&mut self, times: usize) {
            for (all, more) in [(&mut self.costs, 1.0), (&mut self.real, self.more)] {
                all.truncate(10);
                let last: Vec<f64> = all[6..].iter().map(|ms| ms * more).collect();
                (1..times).for_each(|_| all.extend(&last));
            }
        }
    }

    impl Steps for Fake {
        fn costs(&self) -> Vec<f64> {
            self.costs.clone()
        }

        fn is_steady(&self) -> bool {
            self.cut > 1.0 && !(self.switched && self.costs.len() > 10)
        }

        fn whole(&mut self) {
            assert!(self.now.is_none());
            self.spent += self.real.iter().sum::<f64>();
            self.stepped();
        }

        fn begin(&mut self, pieces: &[u32]) {
            assert!(self.now.is_none() && pieces.len() == self.costs.len());
            self.now = Some((0, 0, pieces.to_vec()));
        }

        fn next(&self) -> Option<(usize, u32, u32)> {
            let (pass, piece, of) = self.now.as_ref()?;
            Some((*pass, *piece, of[*pass]))
        }

        fn go_on(&mut self) -> bool {
            let cut = if self.is_steady() { self.cut } else { 1.0 };
            let (pass, piece, of) = self.now.as_mut().expect("begun");
            self.spent += cut * self.real[*pass] / f64::from(of[*pass]);
            *piece += 1;
            if *piece == of[*pass] {
                (*pass, *piece) = (*pass + 1, 0);
            }
            if *pass == of.len() {
                self.now = None;
                self.stepped();
                return true;
            }
            false
        }
    }

    /// Steps passed a frame, the longest frame and the largest change from one
    /// frame to the next in how much time passes, after the first 60 of
    /// `frames`.
    fn run(fake: &mut Fake, draw: f64, asked: f64, frames: usize) -> (f64, f64, f64) {
        let step_ms = fake.real.iter().sum();
        run_from(step_ms, fake, draw, asked, frames)
    }

    fn run_from(
        step_ms: f64,
        fake: &mut Fake,
        draw: f64,
        asked: f64,
        frames: usize,
    ) -> (f64, f64, f64) {
        let mut pace = Pace::new(fake, step_ms, draw);
        let (mut part, mut all, mut longest, mut uneven) = (0.0, 0.0, 0.0f64, 0.0f64);
        let mut last = 0.0;
        for k in 0..frames {
            fake.spent = 0.0;
            let passed = pace.frame(fake, &mut part, asked);
            assert!((0.0..1.0).contains(&part) && passed >= -1e-9);
            pace.took(Some(fake.spent), Some(draw));
            if k >= 60 {
                all += passed;
                longest = longest.max(draw + fake.spent);
                uneven = uneven.max((passed - last).abs());
            }
            last = passed;
        }
        (all / (frames - 60) as f64, longest, uneven)
    }

    /// What fits is done in whole steps, exactly as fast as asked for.
    #[test]
    fn a_quick_step_is_done_whole() {
        for asked in [0.013, 0.5, 1.0] {
            let mut fake = Fake::new(1.0);
            let (speed, longest, uneven) = run(&mut fake, 3.0, asked, 660);
            assert!((speed / asked - 1.0).abs() < 1e-6, "{speed} of {asked}");
            assert!(longest < FRAME && uneven < 1e-9);
            assert!((f64::from(fake.steps) - 660.0 * asked).abs() <= 1.0);
        }
    }

    /// Steps too long for a frame: the picture stays smooth, and time goes on
    /// slower but evenly, as fast as the card can.
    #[test]
    fn a_long_step_is_spread_over_frames() {
        for (slower, draw) in [(1.9, 3.0), (3.5, 5.0), (20.0, 9.0), (30.0, 12.0)] {
            let mut fake = Fake::new(slower);
            let real: f64 = fake.real.iter().sum();
            let (speed, longest, uneven) = run(&mut fake, draw, 1.0, 3000);
            let can = Pace::room_beside(draw) / real;
            let what = format!("{speed} of {can}, {longest} ms, {slower} times slower");
            assert!((speed / can - 1.0).abs() < 0.04, "{what}");
            assert!(longest < FRAME + 0.6, "{what}");
            assert!(uneven < 0.25 * can, "{uneven}: {what}");
            let steps = f64::from(fake.steps) / 3000.0;
            assert!((steps / can - 1.0).abs() < 0.05, "{what}");
        }
    }

    /// A boulder changes how many passes a step has, also in the middle of a
    /// frame. Each kind of step runs as fast as it can alone, evenly, and no frame
    /// does more than it may. What each pass takes is learned for each kind, and
    /// from that kind only, though both begin with a guess that is far off.
    #[test]
    fn steps_may_change_on_the_way() {
        for (slower, asked) in [(1.0, 1.0), (1.9, 1.0), (3.5, 1.0), (1.9, 0.3)] {
            let mut fake = Fake::new(slower);
            fake.changes = 7;
            let short: f64 = fake.real.iter().sum();
            let long = short + fake.real[6..].iter().sum::<f64>();
            let (speed, longest, _) = run(&mut fake, 3.0, asked, 3000);
            let room = Pace::room_beside(3.0);
            let [a, b] = [short, long].map(|ms| asked.min(room / ms));
            let can = 2.0 * a * b / (a + b);
            let what = format!("{speed} of {can}, longest {longest} ms");
            assert!(longest < 3.0 + OVER * room + 0.5, "{what}");
            assert!((speed / can - 1.0).abs() < 0.04, "{what}");

            let mut fake = Fake::new(slower);
            fake.changes = 7;
            let mut pace = Pace::new(&fake, short, 3.0);
            let (mut part, mut since) = (0.0, 0);
            for k in 0..3000 {
                let kind = fake.costs.len();
                fake.spent = 0.0;
                let passed = pace.frame(&mut fake, &mut part, asked);
                pace.took(Some(fake.spent), Some(3.0));
                since = if fake.costs.len() == kind {
                    since + 1
                } else {
                    0
                };
                // After whole steps the picture is ahead of the work, and time
                // waits for it in one frame.
                let least = if since == 1 { 0.25 } else { 0.98 };
                let passed = passed / if kind == 10 { a } else { b };
                let even = (least..1.02).contains(&passed);
                assert!(
                    k < 60 || even,
                    "{passed} in frame {k}, {since} after a change"
                );
            }
            let other = pace.others.values().next().expect("the other kind");
            for costs in [&pace.costs, &other.0] {
                let real = Fake::new(slower).real;
                let real = real.iter().chain(&real[6..]);
                let sums = costs
                    .iter()
                    .zip(real)
                    .fold([0.0; 2], |s, (a, b)| [s[0] + a, s[1] + b]);
                assert!(
                    (sums[0] / sums[1] - 1.0).abs() < 0.05,
                    "{sums:?} ms, {slower} {asked}"
                );
            }
        }
    }

    /// The sum over all pairs with a boulder that comes and goes, as in the
    /// default patch. A step fits whole without it, but not with it, because its
    /// passes take longer than the costs say. Each kind is judged by itself.
    #[test]
    fn all_pairs_with_a_boulder_now_and_then() {
        let mut fake = Fake::new(0.85);
        (fake.cut, fake.changes, fake.more) = (1.35, 7, 2.0);
        let short: f64 = fake.real.iter().sum();
        let long = short + 2.0 * fake.real[6..].iter().sum::<f64>();
        let room = Pace::room_beside(3.0);
        assert!(short < room && long > room + LATE);
        let mut pace = Pace::new(&fake, short, 3.0);
        let (mut part, mut all, mut longest) = (0.0, 0.0, 0.0f64);
        for k in 0..3000 {
            fake.spent = 0.0;
            let passed = pace.frame(&mut fake, &mut part, 1.0);
            pace.took(Some(fake.spent), Some(3.0));
            if k >= 600 {
                all += passed;
                longest = longest.max(3.0 + fake.spent);
            }
        }
        let (speed, slow) = (all / 2400.0, room / (1.35 * long));
        let can = 2.0 * slow / (1.0 + slow);
        let what = format!("{speed} of {can}, longest {longest} ms");
        assert!(longest < 3.0 + OVER * room + 0.5, "{what}");
        assert!((speed / can - 1.0).abs() < 0.06, "{what}");
    }

    /// Steps with a number of moves that is new begin with what is known of the
    /// card from the others.
    #[test]
    fn a_new_kind_of_step_begins_with_a_good_guess() {
        let mut fake = Fake::new(2.0);
        fake.cut = 1.35;
        let mut pace = Pace::new(&fake, fake.real.iter().sum(), 3.0);
        for times in [2, 4, 1, 3] {
            fake.do_last_passes(times);
            pace.follow(&fake);
            let real: f64 = fake.real.iter().sum();
            for guess in [pace.step_ms(), pace.needs * pace.plain] {
                let what = format!("{times} times: {guess} ms, really {real}");
                assert!((guess / real - 1.0).abs() < 0.05, "{what}");
            }
        }
    }

    /// Drawing may take longer than a frame. Time still goes on.
    #[test]
    fn steps_get_a_part_of_every_frame() {
        let (speed, longest, _) = run(&mut Fake::new(3.0), 40.0, 1.0, 3000);
        assert!(speed > 0.1 && longest < 40.0 + 2.0 * LEAST, "{speed}");
    }

    /// An ordinary screen shows 60 pictures a second, and whatever is left of a
    /// frame goes to waiting for it, in one part of the frame or another. That
    /// is not drawing: the default patch and 1 and 2 million particles run at
    /// full speed, with times as on an RTX 5060 Ti.
    #[test]
    fn waiting_for_the_screen_is_no_work() {
        use crate::patch_mode::{GETTING_READY, SCREEN, SHOWING, STEPS_TAKEN, WAITING, work};
        use cosmos_gpu::mesh::Shape;
        use cosmos_gpu::patch::{side, step_ms};
        let mesh = |n: usize| {
            let size = side(n, 0.5);
            step_ms(n, size, Gravity::Mesh(Shape::fit(size, n, 0.9)))
        };
        let (million, two) = (mesh(1_000_000), mesh(2_000_000));
        let mut slow = Vec::new();
        for (what, step, cut, draw) in [
            ("60,000", 13.1, 1.35, 1.7),
            ("1 million", million, 1.0, 3.0),
            ("2 million", two, 1.0, 4.2),
        ] {
            for waits in [WAITING, SCREEN, SHOWING, "after the frame"] {
                let mut fake = Fake::new(1.0);
                let all: f64 = fake.real.iter().sum();
                fake.real.iter_mut().for_each(|ms| *ms *= step / all);
                fake.cut = cut;
                let mut pace = Pace::new(&fake, step, 3.0);
                let (mut part, mut passed, mut time) = (0.0, 0.0, 0.0);
                let mut screens = 1.0;
                for k in 0..900 {
                    fake.spent = 0.0;
                    let now = pace.frame(&mut fake, &mut part, screens);
                    let busy = fake.spent + draw;
                    if k >= 120 {
                        passed += now;
                        time += screens;
                    }
                    screens = (busy / FRAME).ceil();
                    let wait = screens * FRAME - busy;
                    let parts = [
                        (STEPS_TAKEN, fake.spent),
                        (GETTING_READY, 0.0),
                        (WAITING, 0.0),
                        (SHOWING, 0.1 * draw),
                        (SCREEN, 0.0),
                        ("light", 0.9 * draw),
                    ];
                    let parts = parts.map(|(name, ms)| match name == waits {
                        true => (name, ms + wait),
                        false => (name, ms),
                    });
                    // A driver that waits while it is handed work holds up the
                    // processor for as long.
                    let late = if waits == SHOWING { wait } else { 0.0 };
                    let (steps, drawing) = work(&parts, [0.1, 0.1 + late]);
                    pace.took(steps, Some(drawing));
                }
                let speed = passed / time;
                if speed < 0.99 {
                    let draw = pace.draw_ms();
                    slow.push(format!(
                        "{what}, {step:.1} ms, waiting in \"{waits}\": speed {speed:.2}, \
                         drawing {draw:.1} ms"
                    ));
                }
            }
        }
        assert!(slow.is_empty(), "{slow:#?}");
    }

    /// Cards slower than an RTX 5060 Ti that still get the sum over all pairs
    /// run at full speed with it. Only between 1.36 and 1.39 times slower they do
    /// not: see `LONGEST`.
    #[test]
    fn whoever_gets_all_pairs_keeps_up() {
        use cosmos_gpu::patch_fit::LONGEST;
        // What the pull, a whole step and drawing take on that card, measured.
        let (pull, step, draw) = (9.5, 10.1, 1.65);
        let all = (100..200).step_by(5).map(|s| f64::from(s) / 100.0);
        let with_pairs: Vec<f64> = all.filter(|s| s * pull < LONGEST).collect();
        assert!(with_pairs.len() > 5);
        for slower in with_pairs {
            let mut fake = Fake::new(1.0);
            let all: f64 = fake.real.iter().sum();
            fake.real
                .iter_mut()
                .for_each(|ms| *ms *= slower * step / all);
            fake.cut = 1.35;
            let (speed, longest, _) = run(&mut fake, slower * draw, 1.0, 900);
            assert!(speed > 0.99, "{speed:.2}, {slower} times slower");
            assert!(longest < FRAME, "{longest:.2} ms");
        }
    }

    /// During a pause, or with a boulder in hand, the card does no steps. That
    /// says nothing about how long they take, and afterwards all goes on as
    /// before.
    #[test]
    fn a_pause_teaches_nothing() {
        for (slower, cut) in [(1.0, 1.35), (1.9, 1.0), (1.9, 1.35), (3.5, 1.0)] {
            let mut fake = Fake::new(slower);
            fake.cut = cut;
            let real: f64 = fake.real.iter().sum();
            let mut pace = Pace::new(&fake, real, 3.0);
            let mut part = 0.0;
            let mut go = |pace: &mut Pace| {
                let mut longest = 0.0f64;
                for _ in 0..300 {
                    fake.spent = 0.0;
                    pace.frame(&mut fake, &mut part, 1.0);
                    pace.took(Some(fake.spent), Some(3.0));
                    longest = longest.max(3.0 + fake.spent);
                }
                longest
            };
            let before = go(&mut pace);
            let (ms, needs) = (pace.step_ms(), pace.needs);
            (0..600).for_each(|_| pace.took(Some(0.01), Some(3.0)));
            assert_eq!((pace.step_ms(), pace.needs), (ms, needs));
            let after = go(&mut pace);
            assert!(after < before + 0.1, "{before} ms, then {after} ms");
        }
    }

    /// In slow motion a long step has many frames, and none is long.
    #[test]
    fn slow_motion_spreads_the_work_evenly() {
        let (speed, longest, uneven) = run(&mut Fake::new(3.0), 3.0, 0.05, 3000);
        assert!((speed - 0.05).abs() < 1e-3, "{speed}");
        assert!(longest < 6.0 && uneven < 1e-6, "{longest} {uneven}");
    }

    /// Clumps make a step longer than it was at first. That is found out.
    #[test]
    fn a_step_that_gets_longer_is_noticed() {
        let mut fake = Fake::new(2.5);
        let real: f64 = fake.real.iter().sum();
        let (speed, longest, _) = run_from(0.6 * real, &mut fake, 3.0, 1.0, 600);
        assert!(longest < FRAME + 0.6, "{longest} ms");
        assert!((speed * real / Pace::room_beside(3.0) - 1.0).abs() < 0.03);
    }

    /// The sum over all pairs takes longer in pieces. A few slow frames may not
    /// leave it in pieces for ever. Nor if gravity was off at first.
    #[test]
    fn all_pairs_go_back_to_whole_steps() {
        for switched in [false, true] {
            all_pairs_go_back(switched);
        }
    }

    fn all_pairs_go_back(switched: bool) {
        let mut fake = Fake::new(1.3);
        (fake.cut, fake.switched) = (2.0, switched);
        if switched {
            fake.do_last_passes(2);
            fake.changes = 40;
        }
        let real: f64 = fake.real.iter().sum();
        let mut pace = Pace::new(&fake, real, 2.0);
        let (mut part, mut late, mut passed) = (0.0, 0, 0.0);
        for k in 0..400 {
            if fake.costs.len() == 10 {
                fake.changes = u32::MAX;
            }
            // By then gravity is on.
            assert!(k < 90 || fake.is_steady());
            fake.spent = 0.0;
            let now = pace.frame(&mut fake, &mut part, 1.0);
            // Something else is on for a while.
            let draw = if (100..130).contains(&k) { 9.0 } else { 2.0 };
            pace.took(Some(fake.spent), Some(draw));
            late += (k >= 200 && (now - 1.0).abs() > 1e-9) as u32;
            passed += if (105..130).contains(&k) { now } else { 0.0 };
        }
        assert_eq!(late, 0, "it stayed in pieces, switched: {switched}");
        assert!(passed < 20.0, "{passed} steps while there was no time");
    }

    /// If every frame waits for another program, however little is done, time
    /// does not come to a stop.
    #[test]
    fn a_busy_card_does_not_stop_time() {
        let mut fake = Fake::new(1.5);
        let real: f64 = fake.real.iter().sum();
        let mut pace = Pace::new(&fake, real, 3.0);
        let (mut part, mut passed) = (0.0, 0.0);
        for k in 0..2000 {
            fake.spent = 0.0;
            let now = pace.frame(&mut fake, &mut part, 1.0);
            passed += if k >= 1000 { now } else { 0.0 };
            pace.took(Some(fake.spent + 30.0), Some(3.0));
        }
        let can = Pace::room_beside(3.0) / real;
        assert!(passed / 1000.0 > 0.2 * can, "{passed} steps");
        // And it goes back to normal afterwards.
        for _ in 0..200 {
            fake.spent = 0.0;
            pace.frame(&mut fake, &mut part, 1.0);
            pace.took(Some(fake.spent), Some(3.0));
        }
        assert!((pace.step_ms() / real - 1.0).abs() < 0.1);
    }

    /// Speed in each of so many frames, as a share of what was asked for. The
    /// card may take longer for the steps in some of them than they need.
    fn speeds(
        pace: &mut Pace,
        fake: &mut Fake,
        frames: usize,
        late: impl Fn(usize) -> f64,
    ) -> Vec<f64> {
        let mut part = 0.0;
        let mut one = |k| {
            fake.spent = 0.0;
            let passed = pace.frame(fake, &mut part, 1.0);
            pace.took(
                Some(fake.spent)
                    .filter(|ms| *ms > 0.0)
                    .map(|ms| ms + late(k)),
                Some(2.0),
            );
            passed
        };
        (0..frames).map(&mut one).collect()
    }

    /// One absurd time, as when another program has the card for a second, is
    /// forgotten at once. So is a whole second of them within the next one.
    #[test]
    fn an_absurd_time_is_soon_forgotten() {
        for cut in [1.0, 2.0] {
            for (many, lost) in [(1, 6.0), (60, 75.0)] {
                let mut fake = Fake::new(1.2);
                fake.cut = cut;
                let real: f64 = fake.real.iter().sum();
                let mut pace = Pace::new(&fake, real, 2.0);
                let late = |k| {
                    if (100..100 + many).contains(&k) {
                        921.0
                    } else {
                        0.0
                    }
                };
                let speeds = speeds(&mut pace, &mut fake, 300, late);
                let what = format!("cut {cut}, {many} times");
                assert!(
                    speeds[100 + many + 60..]
                        .iter()
                        .all(|s| (s - 1.0).abs() < 1e-9),
                    "{what}"
                );
                let all: f64 = speeds.iter().sum();
                assert!(300.0 - all < lost, "{what}: {all}");
                assert!(
                    (pace.step_ms() / real - 1.0).abs() < 0.1,
                    "{what}: {}",
                    pace.step_ms()
                );
            }
        }
    }

    /// The time that a new patch starts with was measured beside the old one,
    /// perhaps at a bad moment. That is found out within a second.
    #[test]
    fn an_absurd_first_time_is_found_out() {
        for cut in [1.0, 2.0] {
            for slower in [1.4, 3.0, 90.0] {
                let mut fake = Fake::new(1.2);
                fake.cut = cut;
                let real: f64 = fake.real.iter().sum();
                let mut pace = Pace::new(&fake, slower * real, 2.0);
                let speeds = speeds(&mut pace, &mut fake, 200, |_| 0.0);
                let slow = speeds[60..]
                    .iter()
                    .filter(|s| (*s - 1.0).abs() > 1e-9)
                    .count();
                assert_eq!(slow, 0, "cut {cut}, {slower} times: {speeds:.2?}");
            }
        }
    }

    /// The same if whatever is on goes on for two seconds with the new patch.
    #[test]
    fn a_busy_start_is_made_up_for() {
        for cut in [1.0, 2.0] {
            let mut fake = Fake::new(1.2);
            fake.cut = cut;
            let real: f64 = fake.real.iter().sum();
            let mut pace = Pace::new(&fake, 4.0 * real, 2.0);
            let late = |k| if k < 120 { 20.0 } else { 0.0 };
            let speeds = speeds(&mut pace, &mut fake, 300, late);
            let slow = speeds[180..].iter().filter(|s| (*s - 1.0).abs() > 1e-9);
            assert_eq!(slow.count(), 0, "cut {cut}: {speeds:.2?}");
        }
    }

    /// If whole steps never fit, each one that is tried again makes a long
    /// frame. There are few of those.
    #[test]
    fn what_never_fits_is_seldom_tried() {
        let mut fake = Fake::new(1.7);
        fake.cut = 1.3;
        let real: f64 = fake.real.iter().sum();
        assert!(real > Pace::room_beside(4.0) + LATE);
        let mut pace = Pace::new(&fake, real, 4.0);
        let (mut part, mut long) = (0.0, 0);
        for k in 0..3600 {
            fake.spent = 0.0;
            pace.frame(&mut fake, &mut part, 1.0);
            pace.took(Some(fake.spent), Some(4.0));
            long += (k >= 30 && fake.spent + 4.0 > FRAME + 0.6) as u32;
        }
        assert!((1..=8).contains(&long), "{long} long frames in a minute");
    }

    /// Whoever asks for more than fits gets what fits.
    #[test]
    fn asking_for_more_gets_what_fits() {
        let mut fake = Fake::new(0.3);
        let (speed, longest, _) = run(&mut fake, 3.0, 20.0, 660);
        assert!(speed > 3.5 && longest < FRAME, "{speed} in {longest} ms");
    }

    /// Time stands still while nothing is asked for.
    #[test]
    fn nothing_asked_nothing_done() {
        for slower in [1.0, 10.0] {
            let mut fake = Fake::new(slower);
            assert_eq!(run(&mut fake, 3.0, 0.0, 100).0, 0.0);
            assert_eq!((fake.steps, fake.now), (0, None));
        }
    }

    /// A slow card gets fewer pixels within a few frames, and keeps that number.
    /// A quick one always gets all.
    #[test]
    fn slow_cards_draw_fewer_pixels() {
        for (full, share) in [(1.5, 1.0..=1.0), (9.0, 1.0..=1.0), (43.0, 0.4..=0.5)] {
            let mut f = Fineness::default();
            let mut changes = 0;
            for k in 0..2000 {
                let before = f.share();
                f.took(full * before * before);
                changes += (f.share() != before) as u32;
                assert!(
                    k < 10 || share.contains(&f.share()),
                    "{full}: {}",
                    f.share()
                );
            }
            assert!(changes <= 1, "{changes} changes for {full} ms");
        }
        // One absurd time changes nothing.
        let mut f = Fineness::default();
        for k in 0..500 {
            f.took(if k % 100 == 50 { 921.0 } else { 1.5 });
            assert_eq!(f.share(), 1.0);
        }
        // The view gets easy again.
        let mut f = Fineness::default();
        (0..50).for_each(|_| f.took(40.0 * f.share() * f.share()));
        assert!(f.share() < 0.5);
        (0..2000).for_each(|_| f.took(5.0 * f.share() * f.share()));
        assert_eq!(f.share(), 1.0);
    }

    /// While whole steps fit, all of the time asked for passes, also where a step is nearly due:
    /// up to a thousandth of one was lost there.
    #[test]
    fn nothing_is_lost_just_before_a_step() {
        let mut fake = Fake::new(0.2);
        let step_ms = fake.real.iter().sum();
        let mut pace = Pace::new(&fake, step_ms, 1.0);
        let mut part = 0.0;
        for asked in [0.9995, 0.0004, 0.5, 0.49999, 0.0001, 0.24] {
            let passed = pace.frame(&mut fake, &mut part, asked);
            assert!((passed - asked).abs() < 1e-12, "{passed} of {asked}");
            assert!((0.0..1.0).contains(&part), "{part}");
        }
    }
}
