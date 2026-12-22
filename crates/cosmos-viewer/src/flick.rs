//! How fast the pointer was moving when it let the moon go (ADR-038).
//!
//! The record stores the velocity the moon was given, not the pointer's
//! motion, so everything here can be retuned without touching a saved run.

use cosmos_core::replay::{MoonMove, THROW_E_MAX};
use std::collections::VecDeque;

/// Time over which the pointer's motion is averaged, in seconds.
const WINDOW: f64 = 0.08;
/// Slower than this, in length units per second, counts as holding still.
const STILL: f64 = 0.2;
/// This speed adds [`THROW_E_MAX`] of the circular speed.
const FULL: f64 = 2.0;

/// The pointer's recent path in the ring plane.
#[derive(Clone, Debug, Default)]
pub struct Flick {
    samples: VecDeque<(f64, [f64; 2])>,
}

impl Flick {
    /// The pointer was at `p` at time `t` (seconds, never decreasing).
    pub fn add(&mut self, t: f64, p: [f64; 2]) {
        self.samples.push_back((t, p));
        // Keep one sample from before the window, to interpolate from.
        while self.samples.get(1).is_some_and(|s| s.0 <= t - WINDOW) {
            self.samples.pop_front();
        }
    }

    /// Mean pointer velocity over the [`WINDOW`] before `now`. A pointer that
    /// has stopped sends no samples, so this falls to zero on its own.
    pub fn velocity(&self, now: f64) -> [f64; 2] {
        let (Some(first), Some(last)) = (self.samples.front(), self.samples.back()) else {
            return [0.0; 2];
        };
        let start = now - WINDOW;
        let mut from = if start <= first.0 { first.1 } else { last.1 };
        for (a, b) in self.samples.iter().zip(self.samples.iter().skip(1)) {
            if a.0 <= start && start < b.0 {
                let s = (start - a.0) / (b.0 - a.0);
                from = [0, 1].map(|k| a.1[k] + s * (b.1[k] - a.1[k]));
            }
        }
        [0, 1].map(|k| (last.1[k] - from[k]) / WINDOW)
    }

    /// The velocity to add to the circular one for a moon of mass `mass` let
    /// go at `pos` at time `now`; zero when the pointer is held still.
    pub fn push(&self, now: f64, pos: [f64; 2], mass: f64) -> [f64; 2] {
        let v = self.velocity(now);
        if v[0].hypot(v[1]) < STILL {
            return [0.0; 2];
        }
        let c = MoonMove::circular(0, pos, mass).vel;
        let k = THROW_E_MAX * c[0].hypot(c[1]) / FULL;
        v.map(|x| x * k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const POS: [f64; 2] = [0.7, 0.0];

    /// Samples every `every` seconds until `until`, moving at `v`.
    fn moving(v: [f64; 2], every: f64, until: f64) -> Flick {
        let mut f = Flick::default();
        let mut t = 0.0;
        while t <= until + 1e-12 {
            f.add(t, [0.7 + v[0] * t, v[1] * t]);
            t += every;
        }
        f
    }

    #[test]
    fn a_steady_flick_reads_its_own_speed_at_any_sample_rate() {
        for every in [0.001, 0.008, 0.033, 0.1] {
            let f = moving([0.5, 2.0], every, 0.5);
            let last = f.samples.back().unwrap().0;
            let v = f.velocity(last);
            assert!((v[0] - 0.5).abs() < 1e-9 && (v[1] - 2.0).abs() < 1e-9);
        }
        let f = moving([0.0, 2.0], 0.008, 0.4);
        let p = f.push(0.4, POS, 0.0);
        assert!(p[0].abs() < 1e-12 && (p[1] - 0.3 / 0.7f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn stopping_or_creeping_before_letting_go_is_a_drag() {
        let f = moving([0.0, 2.0], 0.008, 0.4);
        assert_ne!(f.push(0.44, POS, 0.0), [0.0; 2]);
        assert_eq!(f.push(0.48, POS, 0.0), [0.0; 2]);
        assert_eq!(f.push(9.0, POS, 0.0), [0.0; 2]);
        let f = moving([0.1, 0.1], 0.008, 0.4);
        assert_eq!(f.push(0.4, POS, 0.0), [0.0; 2]);
        assert_eq!(Flick::default().push(1.0, POS, 0.0), [0.0; 2]);
        let mut one = Flick::default();
        one.add(0.0, POS);
        assert_eq!(one.push(0.0, POS, 0.0), [0.0; 2]);
    }

    #[test]
    fn samples_do_not_pile_up() {
        assert!(moving([0.0, 1.0], 0.001, 10.0).samples.len() < 100);
        // Two samples at one instant do not divide by zero.
        let mut f = Flick::default();
        for _ in 0..3 {
            f.add(1.0, POS);
        }
        f.add(1.0, [0.8, 0.0]);
        assert!(f.push(1.0, POS, 0.0)[0].is_finite());
    }
}
