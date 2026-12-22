//! Slow motion while a thrown solid moon ploughs through the ring (ADR-043).
//!
//! At normal speed a moon crosses the ring in a third of a second. After each
//! throw the run therefore slows down once, shortly before the moon reaches the
//! ring, and speeds up again after it has left. A replay does the same.

use cosmos_core::scenario::{RING_PLANET_MASS, RING_R_MAX, RING_R_MIN};
use cosmos_gpu::ring::RingSim;
use cosmos_reference::moons::{Moon, disc_radius};
use std::f64::consts::TAU;

/// Moon periods per second in slow motion.
pub const SLOW: f64 = 0.1;
/// A moon this much faster or slower than the ring around it is thrown. One that
/// was set down goes with the ring and does not splash much.
const THROWN: f64 = 0.08;
/// Seconds before the moon arrives that the run starts to slow down.
const AHEAD_S: f64 = 0.4;
/// It stays slow for this many periods after the moon has left, to see the
/// splash rise, and for this many at most.
const AFTER: f64 = 0.12;
const AT_MOST: f64 = 0.6;
/// Seconds in which the speed changes by a factor e, down and up.
const DOWN_S: f64 = 0.08;
const UP_S: f64 = 0.45;

#[derive(Clone, Debug)]
pub struct Slow {
    /// The user wants it.
    pub on: bool,
    /// Changes of the moons seen so far. A new throw arms it.
    seen: usize,
    armed: bool,
    /// Slow since this time, and until this one at least.
    since: Option<(f64, f64)>,
    /// Between the wanted speed (0) and slow motion (1).
    share: f64,
}

impl Default for Slow {
    fn default() -> Self {
        Self {
            on: true,
            seen: 0,
            armed: false,
            since: None,
            share: 0.0,
        }
    }
}

/// Whether `m` is thrown and its disc is over the ring.
fn ploughs(m: &Moon) -> bool {
    let (r, disc) = (m.r.norm(), disc_radius(m.gm));
    let ring = RING_R_MIN - disc..RING_R_MAX + disc;
    let with = Moon::circular(0, m.gm, m.r, RING_PLANET_MASS).v;
    ring.contains(&r) && (m.v - with).norm() > THROWN
}

impl Slow {
    /// Whether the run is in slow motion now.
    pub fn active(&self) -> bool {
        self.share > 0.5
    }

    /// Forget everything, for a run at another place: a seek, or a new run.
    pub fn reset(&mut self, sim: &RingSim) {
        *self = Self {
            on: self.on,
            seen: sim.edits.len(),
            ..Self::default()
        };
    }

    /// The speed for a frame of `real` seconds, if the user wants `speed`, with
    /// `tau` the time past the ring's step.
    pub fn speed(&mut self, sim: &RingSim, tau: f64, speed: f64, real: f64) -> f64 {
        let new = sim.edits.get(self.seen..).unwrap_or_default();
        let thrown = new
            .iter()
            .any(|e| e.moved_to.is_some() || e.gm_before == 0.0);
        self.seen = sim.edits.len();
        if !self.on || !sim.splashes() {
            (self.armed, self.since, self.share) = (false, None, 0.0);
            return speed;
        }
        self.armed |= thrown;
        let now = sim.time() + tau;
        let soon = speed * TAU * AHEAD_S;
        let over = |ahead: f64| sim.shown_moons(tau + ahead).iter().any(ploughs);
        if self.armed && (0..=4).any(|k| over(soon * k as f64 / 4.0)) {
            self.armed = false;
            self.since = Some((now, now));
        }
        if let Some((from, until)) = &mut self.since {
            // Not there yet, or there.
            if over(0.0) || over(SLOW * TAU * AHEAD_S) {
                *until = now + AFTER * TAU;
            }
            let arriving = now < *from + soon.min(AT_MOST * TAU);
            if (now > *until && !arriving) || now > *from + AT_MOST * TAU {
                self.since = None;
            }
        }
        let (to, within) = match self.since {
            Some(_) => (1.0, DOWN_S),
            None => (0.0, UP_S),
        };
        self.share = to + (self.share - to) * (-real / within).exp();
        if speed <= SLOW {
            return speed;
        }
        // In between by factors, so that it looks even.
        speed * (SLOW / speed).powf(self.share)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_core::Vec3;

    #[test]
    fn only_a_thrown_moon_over_the_ring_ploughs() {
        let mut m = Moon::circular(0, 1e-5, Vec3::new(0.7, 0.0, 0.0), 1.0);
        assert!(!ploughs(&m), "it goes with the ring");
        m.v += Vec3::new(-0.2, 0.0, 0.0);
        assert!(ploughs(&m));
        m.r = Vec3::new(0.86, 0.0, 0.0);
        assert!(ploughs(&m), "its disc is over the edge");
        m.r = Vec3::new(0.95, 0.0, 0.0);
        assert!(!ploughs(&m));
    }
}
