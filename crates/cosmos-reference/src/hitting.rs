//! "Help me hit it": a throw that goes near something, bent a little so that it hits.
//!
//! Tried with the run's own days ([`crate::whole`]): where does it pass, by how much does
//! it miss, and then so much to the other side. What comes out is a speed like any other
//! that the hand gives, and it is recorded as one.

use crate::planets::unit_days;
use crate::system::System;
use crate::whole::time;
use cosmos_core::Vec3;
use cosmos_core::belt_run::{DAY, SUN};

/// Most that a throw is changed by, as a share of it, if the target stands still. One that
/// moves on is thrown at where it will be, for which the throw may be changed by its speed
/// too, but never by more than all of itself.
const MOST: f64 = 0.35;
/// Nothing is looked for longer than this, in days.
const LONGEST: f64 = 3.0 * 365.25;
const TRIES: usize = 12;

/// Where `id` comes closest to `target`.
enum Way {
    Hits,
    /// How far beside it, and when.
    Misses(Vec3, f64),
}

fn way(mut all: System, id: u32, target: u32) -> Option<Way> {
    let between = |all: &System| {
        let one = all.get(id)?;
        Some(match target {
            SUN => (one.r, one.v),
            t => all.get(t).map(|t| (one.r - t.r, one.v - t.v))?,
        })
    };
    let mut was = between(&all)?;
    let miss = |(r, v): (Vec3, Vec3)| r - v * (r.dot(v) / v.norm2().max(1e-300));
    let mut best = (was.0, was.0.norm(), 0.0);
    // As it would miss if nothing bent the way from there on, a day or two before.
    let mut before = miss(was);
    let (mut gone, day) = (0.0, time(DAY));
    while gone * unit_days() < LONGEST {
        let on = all.go_on(day);
        if on.stuck {
            return None;
        }
        for m in on.met {
            let (a, b) = (m.lost.id, m.kept.map_or(SUN, |k| k.id));
            if (a, b) == (id, target) || (a, b) == (target, id) {
                return Some(Way::Hits);
            }
        }
        // Another thing took one of them.
        let Some(now) = between(&all) else { break };
        // Both feel the others alike, so between two days one passes the other straight.
        let by = now.0 - was.0;
        let s = (-was.0.dot(by) / by.norm2().max(1e-300)).clamp(0.0, 1.0);
        let near = (was.0 + by * s).norm();
        if near < best.1 {
            // However much their pull bends the way near by, this is nothing only if they
            // go right at each other.
            best = (before, near, gone + s * day);
        }
        // It is past it.
        if now.0.norm() > 3.0 * best.1 && now.0.norm() > was.0.norm() && best.2 > 0.0 {
            break;
        }
        before = miss(was);
        (was, gone) = (now, gone + day);
    }
    (best.2 > 0.0).then_some(Way::Misses(best.0, best.2))
}

/// The speed that body `id` of `all` needs to hit `target` if its own is near enough to
/// that. `push`: the part of its speed that the hand gave.
pub fn help(all: &System, id: u32, target: u32, push: Vec3) -> Option<Vec3> {
    let own = all.get(id)?.v;
    let (hand, goes) = (push.norm(), all.get(target).map_or(0.0, |t| t.v.norm()));
    let most = hand.min(MOST * hand + goes);
    let mut v = own;
    // What change of the speed takes away what miss: at first as if nothing pulled, and
    // then as the tries show it (Broyden's rule).
    let mut turn: Option<Turn> = None;
    let mut last = (Vec3::ZERO, Vec3::ZERO);
    for _ in 0..TRIES {
        let mut then = all.clone();
        then.list.iter_mut().find(|b| b.id == id)?.v = v;
        let (by, when) = match way(then, id, target)? {
            Way::Hits => return Some(v),
            Way::Misses(by, when) => (by, when),
        };
        let mut t = turn.unwrap_or(Turn::plain(1.0 / when));
        if turn.is_some() {
            t.learn(last.0, by - last.1);
        }
        turn = Some(t);
        let step = t.of(by) * -1.0;
        last = (step, by);
        v += step;
        let away = (v - own).norm();
        if away.is_nan() || away > most {
            return None;
        }
    }
    None
}

/// Three rows of three numbers.
#[derive(Clone, Copy)]
struct Turn([Vec3; 3]);

impl Turn {
    fn plain(x: f64) -> Self {
        let [o, x] = [0.0, x];
        Self([Vec3::new(x, o, o), Vec3::new(o, x, o), Vec3::new(o, o, x)])
    }

    fn of(&self, a: Vec3) -> Vec3 {
        let [x, y, z] = self.0.map(|row| row.dot(a));
        Vec3::new(x, y, z)
    }

    /// The step `by` changed what is to be nothing by `f`.
    fn learn(&mut self, by: Vec3, f: Vec3) {
        let [a, b, c] = self.0;
        let row = a * by.x + b * by.y + c * by.z;
        let (of, all) = (self.of(f), row.dot(f));
        if all.abs() < 1e-3 * by.norm2() {
            return;
        }
        let off = (by - of) * (1.0 / all);
        self.0 = [a + row * off.x, b + row * off.y, c + row * off.z];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planets::{HORIZONS_DAY, World, whole_on};
    use crate::whole::SUN_RADIUS;
    use cosmos_core::belt_run::Body;

    /// Thrown a few degrees beside a planet that moves on, it hits it; thrown somewhere
    /// else, nobody meddles.
    #[test]
    fn a_throw_beside_a_planet_hits_it() {
        let list = whole_on(1, 1, HORIZONS_DAY).bodies;
        for (target, fast) in [
            (World::Jupiter.id(), 2.5),
            (World::Earth.id(), 2.0),
            (World::Mars.id(), 2.5),
            (SUN, 2.0),
        ] {
            let mut all = System::new(1.0, SUN_RADIUS, list.clone());
            let at = all.get(target).map_or(Vec3::ZERO, |b| b.r);
            // From outside, where nothing else is in the way.
            let out = if at == Vec3::ZERO {
                Vec3::new(0.0, 1.0, 0.0)
            } else {
                at
            };
            let from = at + out * (0.4 / out.norm()) + Vec3::new(0.05, 0.0, 0.02);
            let to = (at - from) * (fast / (at - from).norm());
            // Five degrees aside.
            let push = to + Vec3::new(-to.y, to.x, 0.0) * 0.09;
            all.list.push(Body {
                id: 100,
                look: World::Jupiter.look(),
                gm: 1e-3,
                radius: World::Jupiter.radius(),
                r: from,
                v: push,
            });
            let v = help(&all, 100, target, push).expect("it can be helped");
            assert!((v - push).norm() <= push.norm());
            all.list.iter_mut().find(|b| b.id == 100).unwrap().v = v;
            assert!(matches!(way(all.clone(), 100, target), Some(Way::Hits)));
            // The other way.
            all.list.iter_mut().find(|b| b.id == 100).unwrap().v = push * -1.0;
            assert_eq!(help(&all, 100, target, push * -1.0), None);
        }
    }
}
