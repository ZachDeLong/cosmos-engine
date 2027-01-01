//! The bodies of a run in which everything is one (ADR-069): how [`crate::system`]
//! and the asteroids' steps go together.
//!
//! **The bodies go day by day**, a 64th of the long step at a time, from the last
//! change the player made. That does not depend on anything else, so neither the
//! asteroids' steps nor who looks when can change where a planet is. Days that were
//! worked out are kept for a while ([`Road`]), because several ask for the same ones:
//! whoever plans the next steps, takes them, and draws what lies between.
//!
//! **The asteroids** feel the Sun and what is at least [`PULLS`] heavy, at the ends of
//! their own steps, as ever. The kernel has the Sun in the middle with the mass 1. If
//! something falls into the Sun, or the player moves or weighs it, all of them are
//! measured from the new one ([`Push`]).
//!
//! **The Sun is pushed about** by all that is heavy. The kernel knows its acceleration at
//! the ends of a step only, which is no good while something heavy falls into it: that
//! pulls hardest in the last hours. How the Sun really moved follows from where the
//! common middle of all is, so whenever that differs from what the kernel took it for
//! by more than [`SLIP`], the asteroids are told so by a [`Push`] as well.
//!
//! **What the player does** may happen at any tick. The asteroids' step ends there
//! ([`Whole::until`]), and so does the day.

use crate::belt::{Heavies, Push, Stepped, TICKS, Turn, long_step};
use crate::moons::{Ended, Fate, Moon};
use crate::system::{Met, System};
use cosmos_core::Vec3;
use cosmos_core::belt_run::{Body, DAY, Deed, SUN};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Asteroids feel what is at least so heavy, in Suns: three times the Earth. What
/// leaving out the others does to them is in research/notes/whole-system.md.
pub const PULLS: f64 = 1e-5;
/// And no more than so many bodies, the heaviest: the kernel's words have no room for
/// the number of another one.
pub const MOST_PULL: usize = 14;
/// The kernel may be wrong about the Sun's speed by so much a step, in units in which its
/// mass is 1: 1.3 m/s. About its place by the same number: 78,000 km.
const SLIP: f64 = 1e-4;
/// Days that are kept: eleven years.
const KEPT: usize = 4096;
/// Radius of the Sun: 695,700 km.
pub const SUN_RADIUS: f64 = 695_700.0 / (crate::belt::AU * 149_597_870.7);
/// Two things may be put into each other, but not so much that nothing is between
/// their middles: this share of their radii has to be.
const APART: f64 = 0.02;

/// Parts that are tried in one step of the asteroids, all its days together: half a second
/// of a processor. Beyond that a run ends, as with [`crate::system::MOST_TRIES`].
const STEP_TRIES: u32 = 40_000;

/// Units of time in so many ticks.
pub fn time(ticks: u64) -> f64 {
    ticks as f64 * (long_step() / TICKS as f64)
}

/// Whole ticks in so much time.
pub fn ticks(time: f64) -> u64 {
    (time / self::time(1)) as u64
}

/// A day of the bodies.
#[derive(Clone, Debug)]
struct Day {
    met: Arc<[Met]>,
    end: Arc<System>,
    tries: u32,
    /// They cannot be followed to its end.
    stuck: bool,
}

impl Day {
    fn after(from: &System, ticks: u64) -> Self {
        let mut end = from.clone();
        let gone = end.go_on(time(ticks));
        Self {
            met: gone.met.into(),
            end: Arc::new(end),
            tries: gone.tries,
            stuck: gone.stuck,
        }
    }
}

/// The days that follow each other from one change to the next, as far as they were
/// worked out, and the tick at which the first of them begins.
#[derive(Debug, Default)]
struct Road {
    days: Mutex<(u64, VecDeque<Day>)>,
    /// Somebody works out more of them, up to that tick.
    laid: AtomicBool,
    to: AtomicU64,
}

impl Road {
    /// How far the days are known, and how all stand then. `None`: none is, or nobody
    /// can follow them any further.
    fn end(&self) -> Option<(u64, Arc<System>)> {
        let road = self.days.lock().expect("no panic while days are looked up");
        let last = road.1.back().filter(|d| !d.stuck)?;
        Some((road.0 + road.1.len() as u64 * DAY, last.end.clone()))
    }

    /// Put `day`, which begins at `tick`, behind the others if it is the next.
    fn put(&self, tick: u64, day: Day) {
        let mut road = self.days.lock().expect("no panic while days are looked up");
        // Whoever went back in time begins it anew.
        if road.1.is_empty() || tick < road.0 {
            road.1.clear();
            road.0 = tick;
        }
        if tick == road.0 + road.1.len() as u64 * DAY {
            road.1.push_back(day);
            if road.1.len() > KEPT {
                road.1.pop_front();
                road.0 += DAY;
            }
        }
    }

    /// Work on it beside everything else until it is as long as is wanted, or nobody
    /// goes on it any more.
    fn lay(self: Arc<Self>) {
        while Arc::strong_count(&self) > 1
            && let Some((tick, end)) = self.end()
            && tick < self.to.load(Relaxed)
        {
            self.put(tick, Day::after(&end, DAY));
        }
        self.laid.store(false, Relaxed);
    }

    /// The day that begins at `tick`, if it was worked out.
    fn known(&self, tick: u64) -> Option<Day> {
        let road = self.days.lock().expect("no panic while days are looked up");
        let k = (tick.checked_sub(road.0)? / DAY) as usize;
        road.1.get(k).cloned()
    }

    /// The day that begins at `tick`, where all stand as in `from`.
    fn day(&self, tick: u64, from: &System) -> Day {
        if let Some(day) = self.known(tick) {
            return day;
        }
        let day = Day::after(from, DAY);
        self.put(tick, day.clone());
        day
    }
}

#[derive(Clone, Debug)]
pub struct Whole {
    /// All of them at the tick of the [`Heavies`].
    pub now: Arc<System>,
    /// The tick at which the player does something next. The step before ends there.
    pub until: Option<u64>,
    /// The last few that met: to be told, and no part of the run's state.
    pub lately: Vec<Late>,
    road: Arc<Road>,
}

/// How many of these are kept.
const LATELY: usize = 16;

#[cfg(test)]
impl Whole {
    /// All days that are kept.
    pub fn forget(&mut self) {
        self.road = Arc::default();
    }
}

/// Something that met something, and at which tick that has happened for the record.
#[derive(Clone, Copy, Debug)]
pub struct Meeting {
    /// Units of time after the beginning of the step.
    pub at: f64,
    pub met: Met,
}

/// Something that met something a while ago, and how all stood shortly before.
#[derive(Clone, Debug)]
pub struct Late {
    /// The time since the start of the run.
    pub at: f64,
    pub met: Met,
    /// Everything at the beginning of that day, and when that was.
    pub from: Arc<System>,
    pub begun: f64,
}

fn fate(met: &Met) -> Ended {
    Ended {
        id: met.lost.id,
        fate: match met.kept {
            Some(to) => Fate::Merged { into: to.id },
            None => Fate::HitPlanet,
        },
    }
}

/// Where each of `was` is in `list`.
fn slots(was: &[Moon], list: &[Moon]) -> Vec<Option<usize>> {
    let here = |m: &Moon| list.iter().position(|x| x.id == m.id);
    was.iter().map(here).collect()
}

/// Where the Sun is by now, seen from where it would be had nothing met it.
#[derive(Clone, Copy, Default)]
struct Drift {
    r: Vec3,
    v: Vec3,
    since: f64,
}

impl Drift {
    fn at(&self, t: f64) -> Vec3 {
        self.r + self.v * (t - self.since)
    }

    fn add(&mut self, t: f64, (r, v): (Vec3, Vec3)) {
        (self.r, self.v, self.since) = (self.at(t) + r, self.v + v, t);
    }
}

impl Heavies {
    /// All bodies of a run of version 2.
    pub fn of_all(list: Vec<Body>) -> Self {
        let now = System::new(1.0, SUN_RADIUS, list);
        let mut h = Self::new(vec![]);
        // There may be more of them than [`Moons`] can step by itself, which it never does
        // here.
        h.moons.list = now.pulling(PULLS, MOST_PULL);
        h.whole = Some(Whole {
            now: Arc::new(now),
            until: None,
            lately: vec![],
            road: Arc::default(),
        });
        h
    }

    /// Let a step end at `tick` at the latest: in a run of version 2, for what the player
    /// does then.
    pub fn until(&mut self, tick: Option<u64>) {
        if let Some(w) = &mut self.whole {
            w.until = tick;
        }
    }

    /// Let the bodies' next `days` be worked out beside everything else, so that whoever
    /// steps finds them there. It makes no difference but in time.
    pub fn look_ahead(&self, days: f64) {
        let Some(w) = &self.whole else { return };
        let most = (KEPT / 2) as f64;
        let to = self.tick + days.clamp(0.0, most) as u64 * DAY;
        w.road.to.store(to, Relaxed);
        if w.road.known(self.tick).is_none() {
            w.road.day(self.tick, &w.now);
        }
        let Some((known, _)) = w.road.end() else {
            return;
        };
        // Not a thread for every few of them.
        if known >= self.tick + (to - self.tick) / 2 || w.road.laid.swap(true, Relaxed) {
            return;
        }
        let road = w.road.clone();
        let thread = std::thread::Builder::new().name("the road ahead".into());
        if thread.spawn(move || road.lay()).is_err() {
            w.road.laid.store(false, Relaxed);
        }
    }

    /// How far from now all bodies are known, up to `wanted`, and whether nobody can follow
    /// them any further than that. What is missing is worked out, a day at least, and no
    /// other is begun after `by`. So whoever draws or steps need not wait for longer.
    pub fn reach(&self, wanted: f64, by: Instant) -> (f64, bool) {
        let Some(w) = &self.whole else {
            return (wanted, false);
        };
        let (mut tick, mut now, mut begun) = (self.tick, w.now.clone(), false);
        loop {
            let far = time(tick - self.tick);
            if far >= wanted {
                return (wanted, false);
            }
            let next = match w.road.known(tick) {
                Some(day) => day,
                None if begun && Instant::now() >= by => return (far, false),
                None => {
                    begun = true;
                    w.road.day(tick, &now)
                }
            };
            if next.stuck {
                return (far, true);
            }
            (now, tick) = (next.end, tick + DAY);
        }
    }

    /// Everything that has mass, where all of that is known.
    pub fn all(&self) -> Option<&System> {
        self.whole.as_ref().map(|w| &*w.now)
    }

    pub(crate) fn step_whole(&mut self) -> Stepped {
        let (from, ticks) = (self.tick, self.stride());
        let whole = self.whole.as_mut().expect("a run of version 2");
        // All of its days first: if they cannot be followed, nothing has changed.
        let (mut days, mut at, mut tries) = (vec![], from, 0);
        while at < from + ticks {
            let some = (from + ticks - at).min(DAY);
            let begin = days.last().map_or(&whole.now, |d: &(u64, Day)| &d.1.end);
            let day = match some {
                DAY => whole.road.day(at, begin),
                _ => Day::after(begin, some),
            };
            tries += day.tries;
            if day.stuck || tries > STEP_TRIES {
                self.moons.stuck = true;
                return Stepped {
                    ended: vec![],
                    there: self.moons.list.clone(),
                    turn: None,
                };
            }
            at += some;
            days.push((some, day));
        }
        let (sun, was) = (self.moons.gm_central, std::mem::take(&mut self.moons.list));
        let (mut ended, mut drift) = (vec![], Drift::default());
        // Those that are gone, as they were seen from the old Sun, and when.
        let mut gone: Vec<(f64, Body)> = vec![];
        let long = time(ticks);
        // The Sun, seen from the common middle, and how it is pulled.
        let (r0, v0) = whole.now.sun_from_middle();
        let pulled = |all: &[Moon]| {
            let one = |m: &Moon| m.r * (m.gm / (m.r.norm2() * m.r.norm()));
            all.iter().map(one).fold(Vec3::ZERO, |a, b| a + b)
        };
        let first = pulled(&was);
        for (some, day) in days {
            let begun = time(self.tick - from);
            if some < DAY {
                whole.road = Arc::default();
            }
            self.tick += some;
            for met in &*day.met {
                let at = begun + met.at;
                let lost = Body {
                    r: met.lost.r + drift.at(at),
                    v: met.lost.v + drift.v,
                    ..met.lost
                };
                gone.push((at, lost));
                met.push.into_iter().for_each(|p| drift.add(at, p));
                ended.push((self.tick, fate(met)));
                let day = time(self.tick - some);
                whole.lately.push(Late {
                    at: day + met.at,
                    met: *met,
                    from: whole.now.clone(),
                    begun: day,
                });
            }
            whole.now = day.end;
        }
        let old = whole.lately.len().saturating_sub(LATELY);
        whole.lately.drain(..old);
        let now = &whole.now;
        let shift = drift.at(long);
        let there = |m: &Moon| {
            if let Some(g) = now.get(m.id) {
                return Moon {
                    id: m.id,
                    gm: g.gm,
                    r: g.r + shift,
                    v: g.v + drift.v,
                };
            }
            let lost = gone.iter().find(|x| x.1.id == m.id);
            let (at, g) = lost.expect("one that is not there has ended");
            Moon {
                id: m.id,
                gm: 0.0,
                r: g.r + g.v * (long - at),
                v: g.v,
            }
        };
        let there: Vec<Moon> = was.iter().map(there).collect();
        self.moons.list = now.pulling(PULLS, MOST_PULL);
        self.moons.gm_central = now.sun;
        let same = was.len() == self.moons.list.len()
            && was.iter().zip(&self.moons.list).all(|(a, b)| a.id == b.id);
        let (r1, v1) = now.sun_from_middle();
        let push = Push {
            r: r1 - r0 - v0 * long - first * (0.5 * long * long),
            v: (v1 - v0 - (first + pulled(&there)) * (0.5 * long)) * (1.0 / sun.sqrt()),
            scale: (sun / now.sun).sqrt(),
        };
        let slipped = push.r.norm().max(push.v.norm()) > SLIP;
        let pushed = ended.iter().any(|e| e.1.fate == Fate::HitPlanet) || slipped;
        let turn = (!same || pushed).then(|| Turn {
            slots: slots(&was, &self.moons.list),
            push: if pushed { push } else { Push::NONE },
        });
        Stepped { ended, there, turn }
    }

    /// Everything as it is `tau` into the next step, and what has met since it began.
    /// `None` in a run of version 1.
    pub fn all_at(&self, tau: f64) -> Option<(System, Vec<Meeting>)> {
        let mut met = vec![];
        let now = self.walk(tau, |begun, _, some| {
            let one = |m: &Met| Meeting {
                at: begun + m.at,
                met: *m,
            };
            met.extend(some.iter().map(one));
        })?;
        Some((now, met))
    }

    /// What has met until `tau` into the next step, as far back as that is kept. The oldest
    /// comes first.
    pub fn past(&self, tau: f64) -> Vec<Late> {
        let Some(whole) = &self.whole else {
            return vec![];
        };
        let mut all = whole.lately.clone();
        let here = time(self.tick);
        self.walk(tau, |begun, from, some| {
            all.extend(some.iter().map(|m| Late {
                at: here + begun + m.at,
                met: *m,
                from: from.clone(),
                begun: here + begun,
            }));
        });
        all
    }

    /// Everything as it is `tau` into the next step. `take` is told of each day on the way
    /// when it begins, how all stand then, and what meets.
    fn walk(&self, tau: f64, mut take: impl FnMut(f64, &Arc<System>, &[Met])) -> Option<System> {
        let whole = self.whole.as_ref()?;
        let (mut now, mut tick) = (whole.now.clone(), self.tick);
        let day = time(DAY);
        let mut begun = 0.0;
        while tau - begun >= day {
            let next = whole.road.day(tick, &now);
            if next.stuck {
                // Nobody knows how it goes on.
                return Some((*now).clone());
            }
            take(begun, &now, &next.met);
            now = next.end;
            tick += DAY;
            begun = time(tick - self.tick);
        }
        let mut end = (*now).clone();
        let last = end.go(tau - begun);
        take(begun, &now, &last);
        Some(end)
    }

    pub(crate) fn shown_whole(&self, tau: f64) -> Vec<Moon> {
        let (all, met) = self.all_at(tau).expect("a run of version 2");
        let one = |m: &Moon| {
            // One that is gone is where what it went into is.
            let mut id = m.id;
            for x in met.iter().filter(|x| x.met.lost.id == m.id) {
                id = x.met.kept.map_or(SUN, |k| k.id);
            }
            match all.get(id) {
                Some(g) => Moon {
                    id: m.id,
                    ..crate::belt_run::moon(g)
                },
                None => Moon {
                    r: Vec3::ZERO,
                    v: Vec3::ZERO,
                    ..*m
                },
            }
        };
        self.moons.list.iter().map(one).collect()
    }

    /// Do `deed` in a run of version 2, and say what becomes of the asteroids. If it is
    /// refused nothing has changed.
    pub(crate) fn change_whole(&mut self, deed: &Deed) -> Result<Turn, &'static str> {
        const GONE: &str = "there is no such body";
        let whole = self.whole.as_ref().expect("a run of version 2");
        let mut now = (*whole.now).clone();
        let (sun, was) = (self.sun(), self.moons.list.clone());
        let mut push = Push::NONE;
        let at = |now: &System, id| now.list.iter().position(|g| g.id == id).ok_or(GONE);
        match *deed {
            Deed::Add(b) => now.list.push(b),
            Deed::Move { id: SUN, r, v } => {
                for g in &mut now.list {
                    (g.r, g.v) = (g.r - r, g.v - v);
                }
                push.r = r;
                push.v = v * (1.0 / sun.sqrt());
            }
            Deed::Move { id, r, v } => {
                let k = at(&now, id)?;
                (now.list[k].r, now.list[k].v) = (r, v);
            }
            Deed::Mass {
                id, after, radius, ..
            } => {
                if id == SUN {
                    (now.sun, now.sun_radius) = (after, radius);
                    push.scale = (sun / after).sqrt();
                } else {
                    let k = at(&now, id)?;
                    (now.list[k].gm, now.list[k].radius) = (after, radius);
                }
            }
            Deed::Remove { id } => {
                let k = at(&now, id)?;
                now.list.remove(k);
            }
            Deed::Look { id, look, radius } => {
                let k = at(&now, id)?;
                (now.list[k].look, now.list[k].radius) = (look, radius);
            }
            // No orbit depends on it.
            Deed::Remnant { id, .. } => {
                at(&now, id)?;
            }
            // It has happened by itself.
            Deed::Ended { .. } => {}
        }
        for (k, a) in now.list.iter().enumerate() {
            let inside = |d: Vec3, reach: f64| {
                let far = d.norm();
                !(far > APART * reach && far.is_finite())
            };
            let pair = |b: &Body| inside(a.r - b.r, a.radius + b.radius);
            if inside(a.r, a.radius + now.sun_radius) || now.list[..k].iter().any(pair) {
                return Err("it would be right in the middle of another");
            }
        }
        let lately = whole.lately.clone();
        self.moons.list = now.pulling(PULLS, MOST_PULL);
        self.moons.gm_central = now.sun;
        self.whole = Some(Whole {
            now: Arc::new(now),
            until: None,
            lately,
            road: Arc::default(),
        });
        let slots = slots(&was, &self.moons.list);
        Ok(Turn { slots, push })
    }
}
