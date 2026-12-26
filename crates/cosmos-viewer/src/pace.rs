//! Calm time: a run goes at its usual speed or some steps slower or faster, in words a
//! player knows, and slower where the hand comes near a moon, so that it can be caught.
//!
//! What the hand does to time is for the picture alone. It never touches
//! [`Clock::speed`](crate::sim::Clock::speed), which the player sets.

/// Seconds in which the ring's outer moon goes round once at the usual speed.
pub const ROUND: f64 = 16.0;

/// Speeds beside the usual one, and what they are called.
const WORDS: [(f64, &str); 7] = [
    (0.125, "Very slow"),
    (0.25, "Slow"),
    (0.5, "A bit slower"),
    (1.0, "Normal"),
    (2.0, "Twice as fast"),
    (4.0, "Fast"),
    (8.0, "Very fast"),
];
/// The most orbits a second. Whoever wants to see what becomes of a ring needs many.
const MOST: f64 = 300.0;

/// Below this share of the speed it was asked for, a run says how fast it really goes.
pub const BEHIND: f64 = 0.85;

/// The next speed up or down from `speed`, where `usual` is the normal one: always twice
/// or half as fast as that, or the same again. `None` at the end of the scale.
pub fn next(speed: f64, usual: f64, up: bool) -> Option<f64> {
    let step = (speed / usual).log2();
    // One that was set to something in between goes to the next step proper.
    let to = match up {
        true => (step + 0.1).floor() + 1.0,
        false => (step - 0.1).ceil() - 1.0,
    };
    let new = usual * to.exp2();
    let slowest = usual * WORDS[0].0 * 0.999;
    let fits = if up { new <= MOST } else { new >= slowest };
    fits.then_some(new)
}

/// What `speed` is called.
pub fn word(speed: f64, usual: f64) -> &'static str {
    let away = |w: &(f64, &str)| (speed / usual / w.0).log2().abs();
    let near = WORDS.iter().min_by(|a, b| away(a).total_cmp(&away(b)));
    near.expect("words").1
}

/// `speed`, in orbits a second, as a player counts.
pub fn orbits(speed: f64) -> String {
    let seconds = 1.0 / speed;
    if seconds >= 1.5 {
        return format!("one orbit in {seconds:.0} s");
    }
    match speed.round() as u64 {
        ..=1 => "one orbit a second".into(),
        n => format!("{n} orbits a second"),
    }
}

/// Points from a moon's edge that count as near, how long the hand may have rested, and
/// how fast a moon then still goes over the screen, in points a second.
const NEAR: f64 = 90.0;
const RESTED: f64 = 1.1;
const CATCH: f64 = 42.0;
/// Time wakes up from this share of the speed after a moon was let go, in so many seconds.
const WAKES_FROM: f64 = 0.3;
const WAKES_IN: f64 = 1.1;

/// What the hand does to time.
#[derive(Clone, Debug)]
pub struct Hand {
    /// Where the pointer was in the last frame, and for how many seconds.
    at: (f64, f64),
    rested: f64,
    near: f64,
    wake: f64,
}

impl Default for Hand {
    fn default() -> Self {
        Self {
            at: (f64::NEG_INFINITY, 0.0),
            rested: f64::INFINITY,
            near: 1.0,
            wake: 1.0,
        }
    }
}

/// A moon on the screen: how many points the pointer is away from its edge, and how many
/// points a second it goes.
pub type Flies = (f64, f64);

impl Hand {
    /// A moon was let go: time wakes up by and by.
    pub fn let_go(&mut self) {
        self.wake = self.wake.min(WAKES_FROM);
    }

    /// The share of its speed that time has in this frame of `dt` seconds. The pointer is
    /// at `at`; `free`: it holds nothing, and could take one of `moons`.
    pub fn share(&mut self, dt: f64, at: (f64, f64), free: bool, moons: &[Flies]) -> f64 {
        let moved = (at.0 - self.at.0).hypot(at.1 - self.at.1) > 0.5;
        self.rested = if moved { 0.0 } else { self.rested + dt };
        self.at = at;
        self.wake = (self.wake + dt / WAKES_IN).min(1.0);
        let mut to = 1.0f64;
        if free && self.rested < RESTED {
            let near = moons.iter().filter(|m| m.0 < NEAR);
            to = near.fold(1.0, |to, m| to.min(CATCH / m.1.max(CATCH)));
        }
        let rate = if to < self.near { 16.0 } else { 3.0 };
        self.near += (to - self.near) * (1.0 - (-dt * rate).exp());
        self.near * self.wake * self.wake
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USUAL: f64 = 1.0 / ROUND;

    #[test]
    fn every_press_is_one_step_and_says_so() {
        let mut speed = USUAL;
        assert_eq!(
            (word(speed, USUAL), orbits(speed).as_str()),
            ("Normal", "one orbit in 16 s")
        );
        for (name, orbits_) in [
            ("Twice as fast", "one orbit in 8 s"),
            ("Fast", "one orbit in 4 s"),
            ("Very fast", "one orbit in 2 s"),
            ("Very fast", "one orbit a second"),
            ("Very fast", "2 orbits a second"),
        ] {
            speed = next(speed, USUAL, true).unwrap();
            assert_eq!(
                (word(speed, USUAL), orbits(speed).as_str()),
                (name, orbits_)
            );
        }
        while let Some(faster) = next(speed, USUAL, true) {
            speed = faster;
        }
        assert_eq!(speed, 256.0);
        let mut names = Vec::new();
        while let Some(slower) = next(speed, USUAL, false) {
            speed = slower;
            names.push(word(speed, USUAL));
        }
        assert_eq!(speed, USUAL / 8.0);
        assert_eq!(
            names[names.len() - 4..],
            ["Normal", "A bit slower", "Slow", "Very slow"]
        );
        // From in between, to the next one there is.
        assert_eq!(next(1.3 * USUAL, USUAL, true), Some(2.0 * USUAL));
        assert_eq!(next(1.3 * USUAL, USUAL, false), Some(USUAL));
        // Rounded by a slider it is still the same step.
        assert_eq!(next(0.06, USUAL, true), Some(2.0 * USUAL));
    }

    /// Near the hand a moon goes slowly enough to be caught, and nothing of that is left
    /// once the hand has rested, has gone or holds something.
    #[test]
    fn time_slows_down_near_the_hand() {
        let dt = 1.0 / 60.0;
        let mut hand = Hand::default();
        assert_eq!(hand.share(dt, (0.0, 0.0), true, &[(200.0, 400.0)]), 1.0);
        // It comes near one that flies at 210 points a second.
        let mut share = 1.0;
        for k in 0..30 {
            share = hand.share(
                dt,
                (f64::from(k), 0.0),
                true,
                &[(60.0, 210.0), (500.0, 9e3)],
            );
        }
        assert!((share - 0.2).abs() < 0.01, "{share}");
        // It rests there: the usual speed comes back without a jump.
        let mut last = share;
        for k in 0..240 {
            share = hand.share(dt, (29.0, 0.0), true, &[(60.0, 210.0)]);
            assert!(
                share <= last + 0.05 && (k > 60 || share < 0.21),
                "{k}: {share}"
            );
            last = share;
        }
        assert!(share > 0.98, "{share}");
        // A slow one is left as it is, and so is time while something is held.
        assert!(hand.share(dt, (31.0, 0.0), true, &[(0.0, 30.0)]) > 0.98);
        assert!(hand.share(dt, (33.0, 0.0), false, &[(0.0, 900.0)]) > 0.98);
    }

    #[test]
    fn time_wakes_up_after_a_throw() {
        let mut hand = Hand::default();
        hand.let_go();
        let first = hand.share(0.01, (0.0, 0.0), false, &[]);
        assert!((0.08..0.11).contains(&first), "{first}");
        let all: Vec<f64> = (0..80)
            .map(|_| hand.share(0.01, (0.0, 0.0), false, &[]))
            .collect();
        assert!(all.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(all[79], 1.0);
    }
}
