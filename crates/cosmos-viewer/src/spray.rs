//! A ring that stops the spray (ADR-048): what splashes off a solid moon can hit
//! the ring on its way up.
//!
//! That takes many short steps around the moon, all the more of them in a frame
//! the faster the run plays. A frame has only [`FRAME_MS`] for them, going by the
//! last ones that the graphics card has timed. If that is not enough, simulated
//! time slows down. From [`TOO_FAST`] on a live run does without, and its record
//! says so. A replay must do what the record says, so it only slows down.

use cosmos_gpu::contacts::{self, over_the_ring};
use cosmos_reference::moons::Moons;

/// Milliseconds of a frame for the short steps. What else there is to do for this
/// takes about one more.
const FRAME_MS: f64 = 4.0;
/// Short steps in a frame until the graphics card has timed some, and the fewest
/// on average that it takes on a slow one, so that the run never stands still.
const FIRST: f64 = 4.0;
const FEWEST: f64 = 0.25;
/// Moon periods a second.
pub const TOO_FAST: f64 = 3.0;
/// The slider starts from a thin ring.
const THIN: f64 = 0.1;
/// Seconds for which it says that time runs slower, after that is over, and over
/// which it takes the average of how fast it runs.
const SAID_FOR: f64 = 0.5;
const AVERAGE_S: f64 = 0.3;

#[derive(Clone, Debug)]
pub struct Spray {
    /// This ring does it.
    pub on: bool,
    /// The player wants that. A ring that has no room for it goes without, and the next
    /// one tries again.
    pub wanted: bool,
    /// The run on screen is a file whose ring does it.
    pub played: bool,
    /// The ring's optical depth, if so.
    pub depth: f64,
    /// The graphics card was asked for room since the ring last had what this takes.
    pub asked: bool,
    /// Milliseconds for a short step, as timed.
    each: Option<f64>,
    /// How fast the run plays instead of as fast as wanted, in periods a second,
    /// and for how many seconds more that is said.
    held: Option<(f64, f64)>,
}

impl Default for Spray {
    fn default() -> Self {
        Self {
            on: false,
            wanted: false,
            played: false,
            depth: THIN,
            asked: false,
            each: None,
            held: None,
        }
    }
}

impl Spray {
    /// What the player wants, for another run.
    pub fn again(&self) -> Self {
        Self {
            on: self.wanted,
            wanted: self.wanted,
            depth: self.depth,
            ..Self::default()
        }
    }

    /// Whether the graphics card will have to do it in the run on screen.
    pub fn is_needed(&self) -> bool {
        self.on || self.played
    }

    /// The optical depth for a live run at this speed: 0 if the spray passes
    /// through.
    pub fn density(&self, speed: f64) -> f64 {
        match self.on && speed < TOO_FAST {
            true => self.depth,
            false => 0.0,
        }
    }

    /// The card's time for a short step is known.
    pub fn is_timed(&self) -> bool {
        self.each.is_some()
    }

    /// The card has taken `ms` for so many short steps.
    pub fn timed(&mut self, steps: u32, ms: f64) {
        if steps > 0 && ms > 0.0 {
            let new = ms / steps as f64;
            self.each = Some(self.each.map_or(new, |old| 0.7 * old + 0.3 * new));
        }
    }

    /// How much simulated time a frame of `real` seconds may add, if it was to be
    /// `wanted`, with `owed` past the ring's present step already.
    pub fn hold(&mut self, moons: &Moons, owed: f64, wanted: f64, real: f64) -> f64 {
        let given = self.most(moons, owed, wanted);
        let real = real.max(1e-4);
        let speed = |time: f64| time / (real * std::f64::consts::TAU);
        // Frames differ, so what is said is their average.
        let share = 1.0 - (-real / AVERAGE_S).exp();
        self.held = match self.held {
            Some((old, left)) => {
                let left = if given < wanted {
                    SAID_FOR
                } else {
                    left - real
                };
                let now = old + (speed(given) - old) * share;
                (left > 0.0).then_some((now, left))
            }
            None => (given < wanted).then(|| (speed(wanted), SAID_FOR)),
        };
        given
    }

    fn most(&self, moons: &Moons, owed: f64, wanted: f64) -> f64 {
        let dt = moons.dt;
        let mut ahead = moons.clone();
        for k in 0..=((owed + wanted) / dt) as u64 {
            if let Some(plan) = contacts::plan(&ahead) {
                let steps = self.each.map_or(FIRST, |ms| (FRAME_MS / ms).max(FEWEST));
                let begins = (k as f64 * dt - owed).max(0.0);
                let most = begins + steps * dt / plan.parts as f64;
                if wanted <= most {
                    return wanted;
                }
                // The frame in which the ring takes its step has enough to do. The
                // next short step waits for the one after it.
                let left = dt - owed;
                return match k == 0 && most > left {
                    true => left + 1e-9 * dt,
                    false => most,
                };
            }
            ahead.step();
        }
        wanted
    }

    /// How fast the run plays, in periods a second, if that is slower than wanted.
    pub fn held(&self) -> Option<f64> {
        self.held.map(|h| h.0)
    }
}

/// Whether the spray passes through because a second moon is over the ring.
pub fn too_many(moons: &Moons) -> bool {
    over_the_ring(moons).len() > 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_core::Vec3;
    use cosmos_reference::moons::Moon;

    fn thrown() -> Moons {
        let mut m = Moon::circular(0, 1e-5, Vec3::new(0.95, 0.0, 0.0), 1.0);
        m.v += Vec3::new(-0.28, 0.0, 0.0);
        Moons::new(1.0, 0.16, vec![m])
    }

    /// A frame has room for a few short steps, by what they took before. Until the
    /// moon is there time runs as fast as it should.
    #[test]
    fn time_slows_down_only_in_the_ring_and_only_as_far_as_needed() {
        let mut moons = thrown();
        let mut s = Spray::default();
        let (dt, frame) = (moons.dt, 1.0 / 60.0);
        assert!(contacts::plan(&moons).is_none());
        // Three steps ahead it is in the ring.
        let first = s.hold(&moons, 0.0, 9.0 * dt, frame);
        assert!(first > dt && first < 9.0 * dt && s.held().is_some());
        while contacts::plan(&moons).is_none() {
            moons.step();
        }
        let part = dt / contacts::plan(&moons).unwrap().parts as f64;
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(near(s.hold(&moons, 0.3 * dt, dt, frame), FIRST * part));
        let end = s.hold(&moons, 0.9 * dt, dt, frame);
        assert!(
            end > 0.1 * dt && end < 0.1001 * dt,
            "no farther than the step"
        );
        s.timed(4, 8.0);
        assert!(near(s.hold(&moons, 0.3 * dt, dt, frame), 2.0 * part));
        assert_eq!(s.hold(&moons, 0.3 * dt, 1.9 * part, frame), 1.9 * part);
        // It is said a while longer, and then no more.
        assert!(s.held().is_some());
        for _ in 0..40 {
            s.hold(&moons, 0.0, part, frame);
        }
        assert!(s.held().is_none());
        // What it says is how fast it goes on average.
        for _ in 0..200 {
            s.hold(&moons, 0.0, dt, frame);
        }
        let speed = 2.0 * part / (frame * std::f64::consts::TAU);
        assert!((s.held().unwrap() / speed - 1.0).abs() < 1e-3);
        // However slow the card, it goes on.
        (0..60).for_each(|_| s.timed(1, 500.0));
        assert!(near(s.hold(&moons, 0.0, dt, frame), FEWEST * part));
    }

    #[test]
    fn too_fast_a_run_does_without() {
        let mut s = Spray::default();
        assert_eq!(s.density(0.5), 0.0);
        (s.on, s.wanted) = (true, true);
        assert_eq!([0.1, 2.9, 3.0].map(|v| s.density(v)), [THIN, THIN, 0.0]);
        assert!(s.again().on && s.again().each.is_none());
    }

    #[test]
    fn a_second_moon_over_the_ring_is_one_too_many() {
        let mut moons = thrown();
        moons
            .list
            .push(Moon::circular(1, 1e-6, Vec3::new(0.0, 0.7, 0.0), 1.0));
        assert!(!too_many(&moons));
        while over_the_ring(&moons).len() < 2 {
            moons.step();
        }
        assert!(too_many(&moons) && contacts::plan(&moons).is_none());
    }
}
