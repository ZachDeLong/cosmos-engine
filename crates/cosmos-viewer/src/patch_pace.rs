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
/// How quickly costs follow what is measured, and how far from what a step took
/// at first. Clumps make it up to twice as long. Beyond that, something else
/// keeps the card or the processor busy, and doing less would not help.
const LEARN: f64 = 0.2;
const RANGE: std::ops::RangeInclusive<f64> = 0.3..=4.0;

/// What is stepped: a patch, or a stand-in for one in tests.
pub trait Steps {
    /// Milliseconds of each pass of a step on some card.
    fn costs(&self) -> Vec<f64>;
    /// Whether a whole step always takes as long as at first, and one in pieces
    /// longer: the sum over all pairs.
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
    /// The sum of what [`Steps::costs`] says, and how many times as long a step
    /// took at first.
    plain: f64,
    first: f64,
    /// Costs learned before gravity was switched, by the number of passes.
    others: BTreeMap<usize, Vec<f64>>,
    /// Milliseconds that drawing takes, and that the card waits for it.
    draw: f64,
    /// The passes of the last frame and what they were expected to take.
    done: Vec<(usize, f64)>,
    /// The last frame did whole steps, or none.
    whole: bool,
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
            first: slower,
            others: BTreeMap::new(),
            draw,
            done: Vec::new(),
            whole: true,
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
        let new = plain.iter().map(|c| c * slower).collect();
        let new = self.others.remove(&plain.len()).unwrap_or(new);
        let old = std::mem::replace(&mut self.costs, new);
        self.others.insert(old.len(), old);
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
        let whole = match steps.is_steady() {
            true => self.first * self.plain,
            false => all,
        };
        let fits = whole <= room + if self.whole { LATE } else { 0.0 };
        self.whole = steps.next().is_none() && fits;
        if self.whole {
            *part += asked;
            let most = (room / all).floor().max(1.0);
            finished = part.floor().min(most);
            for _ in 0..finished as u32 {
                steps.whole();
                self.done.extend(self.costs.iter().copied().enumerate());
            }
            *part -= finished;
        } else {
            let can = room / all;
            let share = asked.min(can);
            // If the picture is far ahead of the work, as after a whole step,
            // it goes slower until that has caught up.
            let ahead = *part - self.share(steps);
            let mut want = *part + share.min(OVER * can - ahead).max(0.25 * share);
            let mut spent = 0.0;
            loop {
                let Some((pass, piece, of)) = steps.next() else {
                    // A step of another kind starts with the next frame.
                    let same = steps.costs().len() == self.costs.len();
                    if want <= 0.0 || fits || !same {
                        break;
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
            *part = want.max(0.0);
        }
        // A little late is only the frames' unevenness.
        *part = part.min(0.999);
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
        let expected: f64 = self.done.iter().map(|d| d.1).sum();
        if let Some(ms) = steps.filter(|_| expected > 0.05) {
            // One odd frame must not count for much.
            let by = (ms / expected).clamp(0.5, 2.0).powf(LEARN);
            let mut passes: Vec<usize> = self.done.iter().map(|d| d.0).collect();
            passes.sort_unstable();
            passes.dedup();
            passes.into_iter().for_each(|k| self.costs[k] *= by);
            let now = self.slower();
            let within = (now / self.first).clamp(*RANGE.start(), *RANGE.end());
            let back = within * self.first / now;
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
    /// Milliseconds that the pixels take, smoothed, and for how many frames.
    ms: f64,
    frames: u32,
}

impl Default for Fineness {
    fn default() -> Self {
        Self {
            share: 1.0,
            ms: 0.0,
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
    /// Frames until a change is judged, and until there may be more pixels.
    const JUDGE: u32 = 4;
    const PATIENCE: u32 = 120;

    pub fn share(&self) -> f64 {
        self.share
    }

    /// The passes that work on every pixel took so many ms in the last frame.
    pub fn took(&mut self, ms: f64) {
        self.frames += 1;
        self.ms = match self.frames {
            // The first times may still be those of the share before.
            0..=2 => ms,
            _ => self.ms + (ms - self.ms) * 0.3,
        };
        let aim = self.share * (Self::AIM / self.ms.max(0.1)).sqrt();
        let aim = ((aim * 20.0).floor() / 20.0).clamp(Self::LEAST, 1.0);
        let fewer = self.ms > Self::MOST && self.frames >= Self::JUDGE && aim < self.share;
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
                spent: 0.0,
            }
        }
    }

    impl Steps for Fake {
        fn costs(&self) -> Vec<f64> {
            self.costs.clone()
        }

        fn is_steady(&self) -> bool {
            self.cut > 1.0
        }

        fn whole(&mut self) {
            assert!(self.now.is_none());
            self.steps += 1;
            self.spent += self.real.iter().sum::<f64>();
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
            let (pass, piece, of) = self.now.as_mut().expect("begun");
            self.spent += self.cut * self.real[*pass] / f64::from(of[*pass]);
            *piece += 1;
            if *piece == of[*pass] {
                (*pass, *piece) = (*pass + 1, 0);
            }
            if *pass == of.len() {
                self.now = None;
                self.steps += 1;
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

    /// Drawing may take longer than a frame. Time still goes on.
    #[test]
    fn steps_get_a_part_of_every_frame() {
        let (speed, longest, _) = run(&mut Fake::new(3.0), 40.0, 1.0, 3000);
        assert!(speed > 0.1 && longest < 40.0 + 2.0 * LEAST, "{speed}");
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
    /// leave it in pieces for ever.
    #[test]
    fn all_pairs_go_back_to_whole_steps() {
        let mut fake = Fake::new(1.3);
        fake.cut = 2.0;
        let real: f64 = fake.real.iter().sum();
        let mut pace = Pace::new(&fake, real, 2.0);
        let (mut part, mut late, mut passed) = (0.0, 0, 0.0);
        for k in 0..400 {
            fake.spent = 0.0;
            let now = pace.frame(&mut fake, &mut part, 1.0);
            // Something else is on for a while.
            let draw = if (100..130).contains(&k) { 9.0 } else { 2.0 };
            pace.took(Some(fake.spent), Some(draw));
            late += (k >= 200 && (now - 1.0).abs() > 1e-9) as u32;
            passed += if (105..130).contains(&k) { now } else { 0.0 };
        }
        assert_eq!(late, 0, "it stayed in pieces");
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
        // The view gets easy again.
        let mut f = Fineness::default();
        (0..50).for_each(|_| f.took(40.0 * f.share() * f.share()));
        assert!(f.share() < 0.5);
        (0..2000).for_each(|_| f.took(5.0 * f.share() * f.share()));
        assert_eq!(f.share(), 1.0);
    }
}
