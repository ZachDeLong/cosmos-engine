//! What will become of a body if nobody touches anything: where it goes, and in one of a
//! few cases how that ends. For whoever holds one in the hand (ADR-069).
//!
//! It is worked out with the days that the run itself will take from there
//! ([`crate::whole`]), so what it says is what happens, to the last bit. It is only told
//! what the run does by itself: whatever the player does later changes it.

use crate::planets::unit_days;
use crate::system::{Met, System};
use crate::whole::time;
use cosmos_core::Vec3;
use cosmos_core::belt_run::{Body, DAY, GHOST, SUN};

/// How it goes on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    /// Nothing to tell yet.
    Open,
    /// It goes round once in so many days, what it goes about.
    Round { days: f64 },
    /// It falls into that one, or that one into it: which is gone then.
    Hits {
        what: u32,
        gone: u32,
        days: f64,
        /// In units of speed.
        speed: f64,
    },
    /// It leaves the one it went about, and stays with the Sun.
    Loses { what: u32, days: f64 },
    /// It leaves everything.
    Leaves { days: f64 },
}

/// So far out, in units of length, something that does not come back has left: 60 au.
const OUT: f64 = 60.0 / crate::belt::AU;
/// Nothing is looked for longer than this, in days, and nothing after so many rounds.
const LONGEST: f64 = 80.0 * 365.25;
const ROUNDS: f64 = 4.0;
/// So near to a planet, as a share of how far that rules, one begins at it.
pub const NEAR: f64 = 0.4;
/// Parts that are tried for one answer: some ten seconds of a processor.
const TRIES: u32 = 1_000_000;
/// In one piece of the line it goes round by no more than so many radians. What is near a
/// planet goes round in less than a day, and then the line is bent between two days.
const BEND: f64 = 0.12;
/// Most points of the line that are kept. A longer line keeps every second one, then every
/// fourth, so that it still shows the whole way.
const POINTS: usize = 6000;

/// Follows one body into the time to come, day by day.
#[derive(Clone, Debug)]
pub struct Coming {
    all: System,
    id: u32,
    /// What it goes about: [`SUN`], or a planet by its number.
    pub about: u32,
    /// The places it comes to, day by day or closer together, from the middle of that, for
    /// one round.
    pub line: Vec<Vec3>,
    /// Places so far, and one in how many of them is kept.
    places: usize,
    every: usize,
    pub end: End,
    ticks: u64,
    turned: f64,
    tries: u32,
    done: bool,
}

/// The mass of `id` and where it is.
fn at(all: &System, id: u32) -> Option<(f64, Vec3, Vec3)> {
    if id == SUN {
        return Some((all.sun, Vec3::ZERO, Vec3::ZERO));
    }
    all.get(id).map(|b| (b.gm, b.r, b.v))
}

/// How far a body at `r` with the mass `gm` rules, in the presence of the Sun.
pub fn rules(sun: f64, gm: f64, r: Vec3) -> f64 {
    r.norm() * cosmos_core::detmath::cbrt(gm / (3.0 * sun))
}

/// How far something at `r` with the mass `gm` rules, where each of `others` has a mass and a
/// place too: as far as the middle and every one that is as heavy or heavier leave to it. A
/// middle that was put away takes nothing. If nobody does it rules everything.
pub fn reach(sun: f64, (gm, r): (f64, Vec3), others: impl Iterator<Item = (f64, Vec3)>) -> f64 {
    let middle = match sun > 2.0 * GHOST {
        true => rules(sun, gm, r),
        false => f64::INFINITY,
    };
    let others = others.filter(|q| q.0 >= gm && q.1 != r);
    others.fold(middle, |least, q| least.min(rules(q.0, gm, r - q.1)))
}

/// The same of the body `p` among `all`.
pub fn reach_in(all: &System, p: &Body) -> f64 {
    let others = all.list.iter().filter(|q| q.id != p.id);
    reach(all.sun, (p.gm, p.r), others.map(|q| (q.gm, q.r)))
}

/// What the body `b` goes about: the lightest that holds it, or the Sun.
pub fn about(all: &System, b: &Body) -> u32 {
    let holds = |p: &&Body| {
        let far = (b.r - p.r).norm();
        let free = 0.5 * (b.v - p.v).norm2() - (p.gm + b.gm) / far;
        p.id != b.id && p.gm > b.gm && free < 0.0 && far < 0.7 * reach_in(all, p)
    };
    let least = all.list.iter().filter(holds);
    least
        .min_by(|x, y| x.gm.total_cmp(&y.gm))
        .map_or(SUN, |p| p.id)
}

/// The planet that `b` begins at, also if that cannot hold it, or the Sun.
fn from_where(all: &System, b: &Body) -> u32 {
    let near = |p: &&Body| {
        let far = (b.r - p.r).norm();
        p.id != b.id && p.gm > b.gm && far < NEAR * reach_in(all, p)
    };
    let least = all.list.iter().filter(near);
    let least = least.min_by(|x, y| x.gm.total_cmp(&y.gm));
    least.map_or_else(|| about(all, b), |p| p.id)
}

impl Coming {
    /// Of the body `id` from here on.
    pub fn new(all: System, id: u32) -> Self {
        let about = all.get(id).map_or(SUN, |b| from_where(&all, b));
        let mut new = Self {
            all,
            id,
            about,
            line: vec![],
            places: 0,
            every: 1,
            end: End::Open,
            ticks: 0,
            turned: 0.0,
            tries: 0,
            done: false,
        };
        new.line.extend(new.seen_from_there().map(|x| x.0));
        new.done = new.line.is_empty();
        new
    }

    /// Place and speed from what it goes about.
    fn seen_from_there(&self) -> Option<(Vec3, Vec3)> {
        let ((_, r, v), (_, p, q)) = (at(&self.all, self.id)?, at(&self.all, self.about)?);
        Some((r - p, v - q))
    }

    pub fn days(&self) -> f64 {
        time(self.ticks) * unit_days()
    }

    pub fn done(&self) -> bool {
        self.done
    }

    /// A day more.
    pub fn go(&mut self) {
        if self.done {
            return;
        }
        let before = self.seen_from_there();
        let was = self.days();
        let gone = self.all.go_on(time(DAY));
        self.ticks += DAY;
        self.tries += gone.tries;
        // Such a one is not followed for ever.
        self.done |= gone.stuck || self.tries > TRIES;
        if self.hits(&gone.met, was, before) {
            self.done = true;
            return;
        }
        let Some((r, v)) = self.seen_from_there() else {
            // What it went about has gone into something else.
            self.done = true;
            return;
        };
        if !matches!(self.end, End::Round { .. }) {
            self.draw(before, was, time(DAY), r);
        }
        self.look_out(r, v);
        let days = self.days();
        let enough = match self.end {
            End::Round { days: one } => days > ROUNDS * one && days > 400.0,
            _ => false,
        };
        self.done |= enough;
        if !self.done && days > LONGEST {
            self.done = true;
            self.far_round(r, v);
        }
    }

    /// What takes longer round the Sun than is looked for: how long, by the ellipse that it
    /// is on by then, with the mass of all others in the middle.
    fn far_round(&mut self, r: Vec3, v: Vec3) {
        let gm: f64 = self.all.sun + self.all.list.iter().map(|b| b.gm).sum::<f64>();
        let energy = 0.5 * v.norm2() - gm / r.norm();
        if self.end == End::Open && self.edge().is_infinite() && energy < 0.0 {
            let a = -0.5 * gm / energy;
            let days = std::f64::consts::TAU * (a * a * a / gm).sqrt() * unit_days();
            self.end = End::Round { days };
        }
    }

    fn keep(&mut self, place: Vec3) {
        if self.line.len() >= POINTS {
            let mut k = 0;
            self.line.retain(|_| {
                k += 1;
                k % 2 == 1
            });
            self.every *= 2;
        }
        self.places += 1;
        if self.places.is_multiple_of(self.every) {
            self.line.push(place);
        }
    }

    /// The line from the place and speed `from`, at the day `was`, to `to` a time `long`
    /// later. In between it goes as if nothing else pulled, and what that is off by at the
    /// end is shared out.
    fn draw(&mut self, from: Option<(Vec3, Vec3)>, was: f64, long: f64, to: Vec3) {
        let Some((r, v)) = from else { return };
        let mass = |id| at(&self.all, id).map_or(0.0, |x| x.0);
        let root = (mass(self.about) + mass(self.id)).max(1e-30).sqrt();
        let on = |t: f64| {
            let w = v * (1.0 / root);
            let e = crate::belt::about([r.x, r.y, r.z], [w.x, w.y, w.z], t * root)?;
            let [s, w] = [e.s, e.w].map(|[x, y, z]| Vec3::new(x, y, z));
            Some((s, w * root))
        };
        let off = on(long).map_or(Vec3::ZERO, |e| to - e.0);
        let (mut t, mut here, mut last) = (0.0, (r, v), r);
        for _ in 0..POINTS {
            let (r, v) = here;
            t += BEND * r.norm2() / r.cross(v).norm().max(1e-30);
            let next = if t < long { on(t) } else { None };
            let place = next.map_or(to, |e| e.0 + off * (t / long));
            t = if next.is_some() { t } else { long };
            self.keep(place);
            // Radians round from piece to piece.
            self.turned += last.cross(place).norm().atan2(last.dot(place));
            last = place;
            if self.turned >= std::f64::consts::TAU {
                let days = was + t * unit_days();
                self.end = End::Round { days };
                return;
            }
            let Some(next) = next else { return };
            here = next;
        }
    }

    /// Whether it has met something. `was`: days at the beginning of this one, and `from`
    /// where it was then and how fast.
    fn hits(&mut self, met: &[Met], was: f64, from: Option<(Vec3, Vec3)>) -> bool {
        for m in met {
            let kept = m.kept.map_or(SUN, |k| k.id);
            if m.lost.id != self.id && kept != self.id {
                continue;
            }
            let what = if kept == self.id { m.lost.id } else { kept };
            if let Some(k) = at(&self.all, self.about) {
                let place = if m.kept.is_none() {
                    Vec3::ZERO
                } else {
                    m.lost.r
                };
                self.draw(from, was, m.at, place - k.1);
                if self.line.last() != Some(&(place - k.1)) {
                    self.line.push(place - k.1);
                }
            }
            self.end = End::Hits {
                what,
                gone: m.lost.id,
                days: was + m.at * unit_days(),
                speed: m.speed,
            };
            return true;
        }
        false
    }

    /// How far what it goes about rules. Nothing takes anything from what is in the middle, or
    /// from the heaviest if nothing is there.
    fn edge(&self) -> f64 {
        let about = self.all.get(self.about);
        about.map_or(f64::INFINITY, |p| reach_in(&self.all, p))
    }

    /// Whether it goes away for good.
    fn look_out(&mut self, r: Vec3, v: Vec3) {
        let days = self.days();
        let edge = self.edge();
        if edge.is_finite() {
            if r.norm() > 1.5 * edge {
                self.end = End::Loses {
                    what: self.about,
                    days,
                };
                self.done = true;
            }
            return;
        }
        let gm: f64 = self.all.sun + self.all.list.iter().map(|b| b.gm).sum::<f64>();
        let far = r.norm();
        if far > OUT && 0.5 * v.norm2() > gm / far && r.dot(v) > 0.0 {
            self.end = End::Leaves { days };
            self.done = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planets::{HORIZONS_DAY, World, all_on, radius_of};
    use crate::whole::SUN_RADIUS;
    use cosmos_core::belt_run::Look;

    fn today() -> System {
        System::new(1.0, SUN_RADIUS, all_on(HORIZONS_DAY))
    }

    fn all_of(all: System, id: u32) -> Coming {
        let mut c = Coming::new(all, id);
        while !c.done() {
            c.go();
        }
        c
    }

    #[test]
    fn planets_go_round_the_sun_and_the_moon_round_the_earth() {
        for (w, days, about) in [
            (World::Mercury, 88.0, SUN),
            (World::Earth, 365.3, SUN),
            (World::Jupiter, 4333.0, SUN),
            (World::Moon, 27.4, World::Earth.id()),
        ] {
            let c = all_of(today(), w.id());
            let End::Round { days: is } = c.end else {
                panic!("{w:?}: {:?}", c.end)
            };
            assert!((is - days).abs() < 1.5 + 0.01 * days, "{w:?}: {is}");
            assert_eq!(c.about, about);
            // The Moon goes round by more than one piece in a day.
            let pieces = if w == World::Moon { 60.0 } else { is };
            assert!((c.line.len() as f64 - pieces).abs() < 0.03 * is + 9.0);
        }
    }

    /// The far planets take longer than the line has points, and Uranus and Neptune longer
    /// than is looked for. It is said all the same, and the line goes all the way round.
    #[test]
    fn a_far_planet_goes_round_too() {
        for (w, days) in [
            (World::Saturn, 10_759.0),
            (World::Uranus, 30_687.0),
            (World::Neptune, 60_190.0),
        ] {
            let c = all_of(today(), w.id());
            let End::Round { days: is } = c.end else {
                panic!("{w:?}: {:?}", c.end)
            };
            println!("{w:?}: {is:.0} days, {} points", c.line.len());
            assert!((is / days - 1.0).abs() < 0.03, "{w:?}: {is}");
            assert!((POINTS / 3..=POINTS).contains(&c.line.len()));
            let step = c.line.windows(2).map(|w| (w[1] - w[0]).norm());
            assert!(step.fold(0.0, f64::max) < 0.01 * c.line[0].norm());
            if w == World::Saturn {
                let gap = (*c.line.last().unwrap() - c.line[0]).norm();
                assert!(gap < 0.03 * c.line[0].norm(), "not closed: {gap}");
            }
        }
        // Thrown outwards, so that it comes back after some hundred years.
        let mut all = today();
        let k = all.list.iter().position(|b| b.id == World::Saturn.id());
        let b = &mut all.list[k.unwrap()];
        b.v = b.v * 1.3;
        let c = all_of(all, World::Saturn.id());
        assert!(
            matches!(c.end, End::Round { days } if days > 40_000.0),
            "{:?}",
            c.end
        );
    }

    /// Close to a planet it goes round in hours, and the line and the words say so.
    #[test]
    fn what_goes_round_in_less_than_a_day_is_told_so() {
        for far in [3.0, 6.0, 12.0] {
            let mut all = today();
            let earth = *all.get(World::Earth.id()).unwrap();
            let m = all.list.iter().position(|b| b.id == World::Moon.id());
            let r = far * earth.radius;
            let gm = earth.gm + all.list[m.unwrap()].gm;
            all.list[m.unwrap()].r = earth.r + Vec3::new(r, 0.0, 0.0);
            all.list[m.unwrap()].v = earth.v + Vec3::new(0.0, (gm / r).sqrt(), 0.0);
            let c = all_of(all, World::Moon.id());
            let is = std::f64::consts::TAU * (r * r * r / gm).sqrt() * unit_days();
            let End::Round { days } = c.end else {
                panic!("{far}: {:?}", c.end)
            };
            assert!((days / is - 1.0).abs() < 0.03, "{far}: {days} and not {is}");
            assert!((45..70).contains(&c.line.len()), "{far}: {}", c.line.len());
            let long = c.line.windows(2).map(|w| (w[1] - w[0]).norm() / r);
            assert!(long.fold(0.0, f64::max) < 0.15, "{far}: a corner");
        }
    }

    /// And the run then does what was said.
    #[test]
    fn it_says_what_will_happen() {
        let mut all = today();
        let earth = World::Earth.id();
        let k = all.list.iter().position(|b| b.id == earth).unwrap();
        all.list[k].v = Vec3::ZERO;
        let c = all_of(all.clone(), earth);
        let End::Hits {
            what: SUN,
            gone,
            days,
            speed,
        } = c.end
        else {
            panic!("{:?}", c.end)
        };
        // From rest at one distance: the 5.66th part of a year.
        assert!(gone == earth && (days - 64.0).abs() < 2.0, "{days}");
        let km_s = speed * crate::planets::UNIT_KM / (unit_days() * 86_400.0);
        assert!((km_s - 614.0).abs() < 4.0, "{km_s}");
        let mut then = 0.0;
        let met = loop {
            if let Some(m) = all.go(time(DAY)).first() {
                break *m;
            }
            then += time(DAY) * unit_days();
        };
        assert!((then + met.at * unit_days() - days).abs() < 1e-9);

        // Thrown away for good.
        let mut all = today();
        all.list[k].v = all.list[k].v * 2.0;
        let c = all_of(all, earth);
        assert!(matches!(c.end, End::Leaves { .. }), "{:?}", c.end);
        // The Moon let go.
        let mut all = today();
        let moon = World::Moon.id();
        let m = all.list.iter().position(|b| b.id == moon).unwrap();
        let v = all.list[k].v;
        all.list[m].v = v + (all.list[m].v - v) * 1.6;
        let c = all_of(all, moon);
        let lost = matches!(c.end, End::Loses { what, .. } if what == earth);
        assert!(lost, "{:?}", c.end);
        // A star straight at Jupiter.
        let mut all = today();
        let j = all.list[0];
        all.list.push(Body {
            id: 100,
            look: Look::STAR,
            gm: 0.5,
            radius: radius_of(Look::STAR, 0.5),
            r: j.r + Vec3::new(0.0, 0.0, 0.3),
            v: j.v - Vec3::new(0.0, 0.0, 1.0),
        });
        let c = all_of(all, 100);
        let hit = matches!(
            c.end,
            End::Hits {
                what: 0,
                gone: 0,
                ..
            }
        );
        assert!(hit, "{:?}", c.end);
    }
}
