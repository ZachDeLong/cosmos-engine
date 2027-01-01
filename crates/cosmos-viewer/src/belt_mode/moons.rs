//! Moons of the giants as bodies of the run (research/notes/strength.md, stage 4; a trial,
//! not with `--no-break-worlds`). They are pictures until a hand throws one, or something at one. Then it
//! begins as a body where it is drawn, and its picture is gone.

use super::*;
use cosmos_core::belt_run::Event;
use cosmos_reference::coming::reach_in;
use cosmos_reference::planets::date_at;
use cosmos_reference::satellites::{self, SATELLITES};

/// In what is asked about the time to come, moon `k` has the number `ASKED + k`: no body of a
/// run has one between those of the start and those that were put in.
const ASKED: u32 = 80;

/// What a part of a broken moon is called.
const PARTS: [&str; 12] = [
    "A piece of Mimas",
    "A piece of Enceladus",
    "A piece of Tethys",
    "A piece of Dione",
    "A piece of Rhea",
    "A piece of Titan",
    "A piece of Iapetus",
    "A piece of Io",
    "A piece of Europa",
    "A piece of Ganymede",
    "A piece of Callisto",
    "A piece of Triton",
];

/// Whether something of that look is a planet or a moon, and no star.
pub(crate) fn is_world(look: Look) -> bool {
    World::of(look).is_some() || satellites::of(look).is_some()
}

/// Whether it is a moon of one of the giants.
pub(super) fn is_moon(look: Look) -> bool {
    satellites::of(look).is_some()
}

/// What a world of that look is called in a sentence.
pub(super) fn name_of(look: Look) -> Option<&'static str> {
    let moon = satellites::of(look).map(|m| m.name);
    moon.or_else(|| World::of(look).map(|w| w.facts().name))
}

/// The moon that such a number stands for.
pub(super) fn asked(id: u32) -> Option<usize> {
    let k = id.checked_sub(ASKED)? as usize;
    (k < SATELLITES.len()).then_some(k)
}

pub(super) fn id_of(k: usize) -> u32 {
    ASKED + k as u32
}

/// Which of several deeds is what the player did: a moon that is woken comes before that.
pub(super) fn main_of(deeds: &[Deed]) -> Option<usize> {
    match deeds {
        [] => None,
        [
            Deed::Add(b),
            Deed::Add(_) | Deed::Move { .. } | Deed::Remove { .. },
            // What a copy is made of comes behind it.
            ..,
        ] if is_moon(b.look) => Some(1),
        _ => Some(0),
    }
}

/// What a body of the run is in the picture.
pub(super) fn who_of(id: u32) -> Who {
    asked(id).map_or(Who::Run(id), |k| Who::Moon(k as u32))
}

impl BeltMode {
    /// Whether a hand can take the moons and throw at them.
    pub(super) fn has_moons(&self) -> bool {
        self.worlds_break() && self.run.record().start().date.is_some()
    }

    /// Which of them are bodies of this run, or were.
    pub(super) fn are_bodies(&self) -> [bool; 12] {
        let mut all = [false; 12];
        // Not by the tick: a run can stand right before something that is done at that tick.
        for e in self.deeds_until_now() {
            if let Deed::Add(b) = e.deed
                && let Some(k) = satellites::number_of(b.look)
            {
                all[k] = true;
            }
        }
        all
    }

    pub(super) fn deeds_until_now(&self) -> &[Event] {
        let events = self.run.record().events();
        &events[..self.run.place().events.min(events.len())]
    }

    /// What a body that looks like a moon of a giant is called: that moon itself and what is as
    /// heavy have its name, all else is a part of it.
    pub(super) fn moon_name(&self, b: &Body) -> Option<&'static str> {
        let k = satellites::number_of(b.look)?;
        let events = self.run.record().events().iter();
        let first = events.filter_map(|e| match e.deed {
            Deed::Add(o) if o.look == b.look => Some(o.id),
            _ => None,
        });
        let own = first.take(1).any(|id| id == b.id) || b.gm == SATELLITES[k].gm();
        Some(if own { SATELLITES[k].name } else { PARTS[k] })
    }

    /// The bodies that were woken because something was thrown at them: nobody threw those.
    pub(super) fn woken(&self) -> Vec<u32> {
        if self.is_own() {
            // There only looks like moons are.
            return vec![];
        }
        let pairs = self.deeds_until_now().windows(2);
        let pairs = pairs.filter(|p| p[0].tick == p[1].tick);
        let woken = pairs.filter_map(|p| match main_of(&[p[0].deed, p[1].deed]) {
            Some(1) => match p[0].deed {
                Deed::Add(b) => Some(b.id),
                _ => None,
            },
            _ => None,
        });
        woken.collect()
    }

    /// A camera that stands at a moon stays there when that becomes a body of the run, and when
    /// it is a picture again because that was taken back.
    pub(super) fn stay_at_moons(&mut self) {
        if !self.has_moons() {
            return;
        }
        let mut now = [None; 12];
        for b in self.bodies_now().iter().rev() {
            if let Some(k) = satellites::number_of(b.look) {
                now[k] = Some(Who::Run(b.id));
            }
        }
        for t in &self.things {
            if let Who::Moon(k) = t.who {
                now[k as usize] = Some(t.who);
            }
        }
        for (was, now) in self.moons_are.iter_mut().zip(now) {
            let Some(now) = now else { continue };
            let picture = |w| matches!(w, Who::Moon(_));
            if let Some(was) = *was
                && picture(was) != picture(now)
            {
                self.flight.becomes(was, now);
            }
            *was = Some(now);
        }
    }

    /// Moon `k` as a body among `all`, which are as they stand a time `tau` after the last
    /// step, to be where it is drawn `ahead` later.
    fn moon_among(&self, k: usize, all: &System, tau: f64, ahead: f64) -> Option<Body> {
        let moon = SATELLITES[k];
        let start = self.run.record().start().date?;
        let home = all.get(moon.of.id())?;
        let date = date_at(start, self.run.place().tick, tau + ahead);
        let (r, v) = moon.state_before(date, ahead);
        Some(Body {
            id: id_of(k),
            look: satellites::look(k),
            gm: moon.gm(),
            radius: moon.radius(),
            r: home.r + r,
            v: home.v + v,
        })
    }

    /// Those that can be taken or hit from here: still pictures, and apart from their planet
    /// for the eye.
    pub(super) fn free_moons(&self) -> Vec<Body> {
        if !self.has_moons() || !self.room() {
            return vec![];
        }
        let (all, tau) = (self.system(), self.tau());
        let held = self.held.as_ref().and_then(|h| h.moon);
        let shown = self.things.iter().filter(|t| self.shows(t));
        let shown = shown.filter_map(|t| match t.who {
            Who::Moon(k) if Some(k as usize) != held => Some(k as usize),
            _ => None,
        });
        shown
            .filter_map(|k| self.moon_among(k, &all, tau, 0.0))
            .collect()
    }

    /// Those that `h` can be thrown at: there has to be room for both, and what a planet
    /// carries along is not in its way.
    pub(super) fn moons_to_hit(&self, h: &Held) -> Vec<Body> {
        let new = usize::from(h.id.is_none());
        if self.bodies_now().len() + new + 1 > MOST_BODIES {
            return vec![];
        }
        let mut all = self.free_moons();
        all.retain(|b| {
            let k = asked(b.id);
            k != h.moon && k.map(|k| SATELLITES[k].of.id()) != h.id
        });
        all
    }

    /// What `id` is, if it is a body or one of the moons that can become one.
    pub(super) fn moon_asked(&self, id: u32) -> Option<Body> {
        let k = asked(id)?;
        self.moon_among(k, &self.system(), self.tau(), 0.0)
    }

    /// Put `b` in, after the moon that it is thrown at.
    pub(super) fn put_with(&mut self, b: Body, woken: Option<Deed>) {
        if self.asleep.is_some() {
            self.said = Some(visit::ASLEEP.into());
        } else if self.room_for(b.look) && self.is_calm() {
            let deeds = woken.into_iter().chain(self.puts(&b));
            if self.act_all(deeds.collect(), None) {
                // Also if it is in the middle now, and nothing new.
                self.waits = None;
            }
        }
    }

    /// `m` as it was a time `ago`, on its way about the planet that it is at. Straight back it
    /// would be some hundred kilometres beside that, and miss what it is thrown at.
    pub(super) fn earlier_at_planet(&self, m: Moon, ago: f64) -> Moon {
        let (now, then) = (self.tau(), self.tau() - ago);
        let [all, was] = [now, then].map(|t| hand::all_of(self.run.belt().heavies(), t));
        let holds = |p: &&Body| {
            let far = (m.r - p.r).norm();
            p.id != m.id && p.gm > 1e2 * m.gm && far < reach_in(&all, p)
        };
        let home = all.list.iter().filter(holds);
        let home = home.min_by(|a, b| a.gm.total_cmp(&b.gm));
        let Some((home, old)) = home.and_then(|h| Some((h, was.get(h.id)?))) else {
            return Moon {
                r: m.r - m.v * ago,
                ..m
            };
        };
        let gm = home.gm + m.gm;
        let (r, v) = satellites::before(m.r - home.r, m.v - home.v, gm, ago);
        Moon {
            r: old.r + r,
            v: old.v + v,
            ..m
        }
    }

    /// The deed that makes a body of the moon `id`, as number `new`, where the next deed is
    /// done: at a tick, a little before the picture.
    pub(super) fn wake(&self, id: u32, new: u32) -> Option<Deed> {
        let k = asked(id)?;
        let tau = whole::time(whole::ticks(self.tau()));
        let all = hand::all_of(self.run.belt().heavies(), tau);
        if self.bodies_now().len() + 1 > MOST_BODIES {
            return None;
        }
        let b = self.moon_among(k, &all, tau, self.tau() - tau)?;
        Some(Deed::Add(Body { id: new, ..b }))
    }
}
