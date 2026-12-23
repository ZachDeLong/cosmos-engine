//! Slow motion while a thrown solid moon ploughs through the ring (ADR-043).
//!
//! At normal speed a moon crosses the ring in a third of a second. After each
//! throw the run therefore slows down shortly before the moon reaches the ring,
//! and speeds up again after it has left. When it comes round and goes through
//! once more the run slows down half as much, and then no more until the next
//! throw. A replay does the same, and so does a run that goes back to before a
//! hit or into the middle of one.

use cosmos_core::scenario::{RING_PLANET_MASS, RING_R_MAX, RING_R_MIN};
use cosmos_gpu::ring::{Edit, RingSim};
use cosmos_reference::moons::{Moon, Moons, disc_radius};
use std::f64::consts::TAU;

/// Moon periods per second in slow motion, for the first pass through the ring
/// after a throw and the second.
const SLOW: [f64; 2] = [0.1, 0.2];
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
/// Most steps to look back for passes, about fifty periods.
const BACK: u64 = 2000;

#[derive(Clone, Debug)]
pub struct Slow {
    /// The user wants it.
    pub on: bool,
    /// Changes of the moons seen so far.
    seen: usize,
    /// Passes still to be shown slowly.
    left: usize,
    /// Slow since this time, and until this one at least.
    since: Option<(f64, f64)>,
    /// Between the wanted speed (0) and slow motion (1).
    share: f64,
    /// The run was just put at another place. If a moon is about to hit there,
    /// it starts in slow motion.
    fresh: bool,
}

impl Default for Slow {
    fn default() -> Self {
        Self {
            on: true,
            seen: 0,
            left: 0,
            since: None,
            share: 0.0,
            fresh: false,
        }
    }
}

/// Whether this put a moon somewhere: a throw, a move or a new moon.
fn throws(e: &Edit) -> bool {
    e.moved_to.is_some() || e.gm_before == 0.0
}

/// Whether `m` is thrown and its disc is over the ring.
fn ploughs(m: &Moon) -> bool {
    let (r, disc) = (m.r.norm(), disc_radius(m.gm));
    let ring = RING_R_MIN - disc..RING_R_MAX + disc;
    let with = Moon::circular(0, m.gm, m.r, RING_PLANET_MASS).v;
    ring.contains(&r) && (m.v - with).norm() > THROWN
}

/// How often thrown moons have gone through the ring since the last throw, up to
/// as often as is shown slowly. One that is there now does not count yet. The
/// moons are followed back along their way.
fn passes(sim: &RingSim) -> usize {
    let last = sim.edits.iter().rev().find(|e| throws(e));
    let (Some(moons), Some(last)) = (sim.moons(), last) else {
        return SLOW.len();
    };
    let turned = |list: &[Moon]| -> Vec<Moon> {
        let turn = |m: &Moon| Moon { v: -m.v, ..*m };
        list.iter().map(turn).collect()
    };
    let mut back = Moons::new(moons.gm_central, moons.dt, turned(&moons.list));
    let apart = (AFTER * TAU / moons.dt) as u64;
    // Steps since one was over the ring.
    let mut clear = match moons.list.iter().any(ploughs) {
        true => 0,
        false => apart,
    };
    let mut passes = 0;
    for _ in 0..(sim.step - last.step).min(BACK) {
        back.step();
        if !turned(&back.list).iter().any(ploughs) {
            clear += 1;
            continue;
        }
        passes += (clear >= apart) as usize;
        clear = 0;
        if passes == SLOW.len() {
            break;
        }
    }
    passes
}

impl Slow {
    /// The speed it slows down to now, if it does.
    pub fn active(&self) -> Option<f64> {
        (self.share > 0.5).then(|| self.pass())
    }

    /// The speed of the present pass, or of the last one.
    fn pass(&self) -> f64 {
        SLOW[(SLOW.len() - 1).saturating_sub(self.left)]
    }

    /// The run is at another place, after a seek.
    pub fn reset(&mut self, sim: &RingSim) {
        *self = Self {
            on: self.on,
            seen: sim.edits.len(),
            left: SLOW.len() - passes(sim),
            fresh: true,
            ..Self::default()
        };
    }

    /// The speed for a frame of `real` seconds, if the user wants `speed`, with
    /// `tau` the time past the ring's step.
    pub fn speed(&mut self, sim: &RingSim, tau: f64, speed: f64, real: f64) -> f64 {
        let new = sim.edits.get(self.seen..).unwrap_or_default();
        let thrown = new.iter().any(throws);
        self.seen = sim.edits.len();
        let fresh = std::mem::take(&mut self.fresh) && !thrown;
        if !self.on || !sim.splashes() {
            (self.left, self.since, self.share) = (0, None, 0.0);
            return speed;
        }
        if thrown {
            self.left = SLOW.len();
            self.since = None;
        }
        let now = sim.time() + tau;
        let soon = speed * TAU * AHEAD_S;
        let over = |ahead: f64| sim.shown_moons(tau + ahead).iter().any(ploughs);
        // A pass is over, and the run back at speed, before the next one counts.
        let ready = self.since.is_none() && (self.share < 0.05 || thrown);
        if self.left > 0 && ready && (0..=4).any(|k| over(soon * k as f64 / 4.0)) {
            self.left -= 1;
            self.since = Some((now, now));
            if fresh {
                self.share = 1.0;
            }
        }
        let slow = self.pass();
        if let Some((from, until)) = &mut self.since {
            // Not there yet, or there.
            if over(0.0) || over(slow * TAU * AHEAD_S) {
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
        if speed <= slow {
            return speed;
        }
        // In between by factors, so that it looks even.
        speed * (slow / speed).powf(self.share)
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
