//! Which way a ring is drawn between two steps (research/notes/slow-motion.md).
//!
//! The exact way works out where every particle is within the step. The quick way
//! moves them round the planet at the distance they have, and they jump when the
//! step ends. The exact way is taken while two things hold:
//!
//! - **A step lasts long enough** for a jump at its end to be seen. How long it
//!   lasts depends on the speed alone.
//! - **It fits into a frame** on this card, going by the card's own clock. What the
//!   exact way takes is remembered while the quick one is on, and now and then it
//!   is timed again without being shown.
//!
//! So neither depends on the way that is taken now, and the two never take turns.

/// A frame at 60 a second, in ms.
const FRAME: f64 = 1e3 / 60.0;
/// How much longer a frame may take before the exact way is given up, beside what
/// may bring it back. Times differ by a tenth or so from frame to frame.
const OVER: f64 = 1.25;
/// On a card that needs longer than a frame anyway, the exact way may make a picture
/// longer by this share, and by this much before it is given up.
const LITTLE: [f64; 2] = [0.1, 0.35];
/// Seconds that a step lasts for the exact way to be worth it, and for it to stay.
const LONG: [f64; 2] = [1.0 / 30.0, 1.0 / 40.0];
/// Seconds until the exact way is timed again after it was too slow, at first and at
/// most. This makes one frame longer.
const AGAIN: [f64; 2] = [5.0, 60.0];
/// The same if it would have fitted the last time.
const SOON: f64 = 0.5;

/// The last few times of something, in ms. The middle one counts, so that one odd
/// frame does not.
#[derive(Clone, Copy, Debug, Default)]
pub struct Times {
    last: [f64; 3],
    many: usize,
}

impl Times {
    pub fn add(&mut self, ms: f64) {
        self.last[self.many % 3] = ms;
        self.many += 1;
    }

    pub fn middle(&self) -> Option<f64> {
        let mut all = self.last;
        all.sort_by(f64::total_cmp);
        (self.many >= 3).then_some(all[1])
    }
}

#[derive(Clone, Debug)]
pub struct Way {
    /// What the pass that places the particles takes, in the quick way and in the
    /// exact one.
    quick: Times,
    exact: Times,
    /// What the rest of a picture takes. It is the same in both ways.
    rest: Times,
    /// The two conditions.
    fits: bool,
    long: bool,
    /// Seconds since the exact way was too slow, or was last timed after that, and
    /// how long to wait.
    waited: f64,
    patience: f64,
}

impl Default for Way {
    /// Until it has been timed, the exact way is taken to fit.
    fn default() -> Self {
        Self {
            quick: Times::default(),
            exact: Times::default(),
            rest: Times::default(),
            fits: true,
            long: true,
            waited: 0.0,
            patience: AGAIN[0],
        }
    }
}

impl Way {
    /// Placing the particles the `exact` way or the quick one took `ms`.
    pub fn timed(&mut self, exact: bool, ms: f64) {
        if !exact {
            self.quick.add(ms);
            return self.judge();
        }
        self.exact.add(ms);
        let before = self.fits;
        self.judge();
        if !self.fits {
            self.waited = 0.0;
            self.patience = match before {
                true => AGAIN[0],
                false if self.would_fit(ms) => SOON,
                false => (2.0 * self.patience).clamp(AGAIN[0], AGAIN[1]),
            };
        }
    }

    /// Whether one of the two has hardly been timed yet.
    pub fn is_new(&self, exact: bool) -> bool {
        let times = if exact { &self.exact } else { &self.quick };
        times.middle().is_none()
    }

    /// The rest of a picture took `ms`.
    pub fn rest_took(&mut self, ms: f64) {
        self.rest.add(ms);
    }

    fn judge(&mut self) {
        if let Some(exact) = self.exact.middle() {
            self.fits = self.would_fit(exact);
        }
    }

    /// Whether the exact way fits into a frame if it takes `exact` ms.
    fn would_fit(&self, exact: f64) -> bool {
        let rest = self.rest.middle().unwrap_or(0.0);
        // Known only if it has been taken. It is none at all for a small ring.
        let quick = self.quick.middle().map_or(0.0, |q| q + rest);
        let (over, little) = match self.fits {
            true => (OVER, LITTLE[1]),
            false => (1.0, LITTLE[0]),
        };
        let most = (over * FRAME).max((1.0 + little) * quick.max(rest));
        exact + rest <= most
    }

    /// The exact way or the quick one, for a frame that took `real` seconds, if a
    /// step lasts `step` seconds or `always` counts as long enough.
    pub fn exact(&mut self, step: f64, always: bool, real: f64) -> bool {
        self.long = always || step >= LONG[self.long as usize];
        if self.long && !self.fits {
            self.waited += real;
        }
        self.long && self.fits
    }

    /// What is known, in a line.
    pub fn text(&self) -> String {
        let ms = |t: &Times| t.middle().map_or("?".into(), |ms| format!("{ms:.2}"));
        let (quick, exact, rest) = (ms(&self.quick), ms(&self.exact), ms(&self.rest));
        let now = if self.long && self.fits {
            "exact"
        } else {
            "quick"
        };
        format!("{now} way, which takes {quick} ms quick, {exact} exact, the rest {rest}")
    }

    /// Whether to time the exact way in this frame, though the quick one is shown.
    pub fn tries(&self) -> bool {
        self.long && !self.fits && self.waited >= self.patience
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A card on which the two ways and the rest of a picture take so many ms.
    struct Card {
        quick: f64,
        exact: f64,
        rest: f64,
    }

    impl Card {
        /// Play for `seconds` with steps that last `step` seconds. Returns for how
        /// many of them the exact way was on, and how often that changed.
        fn play(&self, way: &mut Way, seconds: f64, step: f64) -> (f64, u32) {
            let (mut time, mut on, mut changes) = (0.0, 0.0, 0);
            let mut exact = way.exact(step, false, 0.0);
            let mut k = 0u32;
            while time < seconds {
                k += 1;
                // Frames are uneven.
                let odd = 1.0 + 0.1 * (k as f64 * 2.4).sin();
                let took = if exact { self.exact } else { self.quick } * odd;
                way.rest_took(self.rest * odd);
                way.timed(exact, took);
                let mut frame = took + self.rest * odd;
                if way.tries() {
                    way.timed(true, self.exact * odd);
                    frame += self.exact * odd;
                }
                let real = frame.max(1e3 / 360.0) * 1e-3;
                time += real;
                on += if exact { real } else { 0.0 };
                let next = way.exact(step, false, real);
                changes += (next != exact) as u32;
                exact = next;
            }
            (on, changes)
        }
    }

    /// Whatever the two ways take, they do not take turns: the frame time that comes
    /// of one never calls for the other.
    #[test]
    fn the_ways_do_not_take_turns() {
        for quick in [0.0, 1.0, 5.5, 6.6, 12.0, 15.0, 20.0, 40.0] {
            for more in [0.1, 0.5, 2.0, 4.0, 5.4, 7.0, 9.0, 12.0, 25.0] {
                for rest in [0.3, 1.0, 5.0, 20.0] {
                    for step in [0.01, 0.02, 0.024, 0.03, 0.034, 0.04, 0.1, 1.0] {
                        let exact = quick + more;
                        let card = Card { quick, exact, rest };
                        let (_, changes) = card.play(&mut Way::default(), 60.0, step);
                        assert!(changes <= 2, "{quick} {exact} {rest} {step}: {changes}");
                    }
                }
            }
        }
    }

    /// What does not fit into a frame is given up within a second. If the card gets
    /// faster, or has less else to do, it comes back.
    #[test]
    fn a_slow_card_takes_the_quick_way() {
        let slow = Card {
            quick: 0.0,
            exact: 25.0,
            rest: 12.0,
        };
        let mut way = Way::default();
        let (on, _) = slow.play(&mut way, 1.0, 0.8);
        assert!(on < 0.3, "{on} seconds in long frames");
        let (on, _) = slow.play(&mut way, 120.0, 0.8);
        assert_eq!(on, 0.0);
        let fast = Card { exact: 2.0, ..slow };
        let (on, changes) = fast.play(&mut way, 240.0, 0.8);
        assert!(on > 30.0 && changes == 1, "{on} seconds");
        // Where a frame is long anyway, a little more does not matter.
        let long = Card {
            quick: 20.0,
            exact: 21.0,
            rest: 20.0,
        };
        let (on, _) = long.play(&mut Way::default(), 60.0, 0.8);
        assert!(on > 50.0, "{on} seconds");
    }

    /// Timing the exact way again costs little.
    #[test]
    fn a_slow_card_is_not_asked_often() {
        let mut way = Way::default();
        (0..3).for_each(|_| way.timed(true, 40.0));
        let mut tries = 0;
        for _ in 0..60 * 300 {
            assert!(!way.exact(1.0, false, 1.0 / 60.0));
            if way.tries() {
                way.timed(true, 40.0);
                tries += 1;
            }
        }
        assert!((5..12).contains(&tries), "{tries} times in five minutes");
        // Not at all where nobody would want it.
        for _ in 0..60 * 300 {
            way.exact(0.001, false, 1.0 / 60.0);
            assert!(!way.tries());
        }
    }
}
