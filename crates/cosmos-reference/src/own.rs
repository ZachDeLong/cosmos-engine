//! A system that the player builds, from a star alone (research/notes/own-system.md): what
//! something that is put in goes round, how a new star takes the middle, and what all is
//! called. The run itself is one like any other ([`crate::belt_run`]).

use crate::coming::{NEAR, about, reach_in, rules};
use crate::planets::{World, unit_days};
use crate::satellites;
use crate::system::{SHINES, System};
use cosmos_core::Vec3;
use cosmos_core::belt_run::{Body, DAY, Deed, Event, GHOST, Look, SUN};
use cosmos_core::run4::End;
use std::collections::BTreeMap;
use std::ops::Range;

/// What lies nearer to the common middle than this share of the way there is gone round
/// together.
const INSIDE: f64 = 0.5;
/// Nearer to the middle than this nothing can be moved to: the record's limit.
const MIDDLE: f64 = 1e-7;

/// What something goes round at some place: its mass, where it is and how fast.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Centre {
    /// A world that holds it there, and not what is in the middle of all.
    pub planet: bool,
    pub gm: f64,
    pub r: Vec3,
    pub v: Vec3,
}

fn shines(b: &Body) -> bool {
    b.look == Look::STAR || b.gm >= SHINES
}

fn heaviest<'a>(some: impl Iterator<Item = &'a Body>) -> Option<&'a Body> {
    // Of two equals, the older.
    some.max_by(|a, b| a.gm.total_cmp(&b.gm).then(b.id.cmp(&a.id)))
}

/// What all goes round in place of the star in the middle, if that was put away: the heaviest
/// there is, but for `id`.
pub fn lead(all: &System, id: Option<u32>) -> Option<&Body> {
    let others = all.list.iter().filter(|b| id != Some(b.id));
    heaviest(others).filter(|_| is_vacant(all))
}

/// The same for the eye: the heaviest star that is left.
pub fn star_left(all: &System) -> Option<&Body> {
    let stars = all.list.iter().filter(|b| shines(b));
    heaviest(stars).filter(|_| is_vacant(all))
}

/// Whether there is no star at all: the next one is what is in the middle.
pub fn wants_a_star(all: &System) -> bool {
    is_vacant(all) && star_left(all).is_none()
}

/// What a body of the mass `gm` goes round if it is let go at `at`: the lightest world that
/// holds it, or else the star with all that lies well inside. `id`: its own number.
pub fn centre(all: &System, id: Option<u32>, gm: f64, at: Vec3) -> Centre {
    let lead = lead(all, id).map(|l| l.id);
    let others = all.list.iter();
    let others = others.filter(|b| id != Some(b.id) && lead != Some(b.id));
    let holds = |p: &&Body| p.gm > gm && (at - p.r).norm() < NEAR * reach_in(all, p);
    if let Some(p) = others.filter(holds).min_by(|a, b| a.gm.total_cmp(&b.gm)) {
        return Centre {
            planet: true,
            gm: p.gm,
            r: p.r,
            v: p.v,
        };
    }
    together(all, id, at).0
}

/// What lies well inside of `at`, taken together, and who that is: what is in the middle first,
/// or if nothing is there the heaviest. How far something is out is measured from the common
/// middle, so that it is the same all the way round two stars.
fn together(all: &System, id: Option<u32>, at: Vec3) -> (Centre, Vec<u32>) {
    let lead = lead(all, id);
    let mut who = vec![lead.map_or(SUN, |l| l.id)];
    let mut c = Centre {
        planet: false,
        gm: lead.map_or(all.sun, |l| l.gm),
        r: lead.map_or(Vec3::ZERO, |l| l.r),
        v: lead.map_or(Vec3::ZERO, |l| l.v),
    };
    let others = all.list.iter();
    let mut others: Vec<&Body> = others
        .filter(|b| id != Some(b.id) && b.id != who[0])
        .collect();
    let from = c.r;
    others.sort_by(|a, b| (a.r - from).norm2().total_cmp(&(b.r - from).norm2()));
    for b in others {
        // What is lighter still keeps what is right beside it.
        let own = NEAR * rules(b.gm, c.gm, c.r - b.r);
        if b.gm > c.gm && (at - c.r).norm() < own {
            continue;
        }
        let gm = c.gm + b.gm;
        let r = c.r + (b.r - c.r) * (b.gm / gm);
        if (b.r - r).norm() < INSIDE * (at - r).norm() {
            let v = c.v + (b.v - c.v) * (b.gm / gm);
            c = Centre { gm, r, v, ..c };
            who.push(b.id);
        }
    }
    (c, who)
}

/// On what way a body is.
#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    /// Nothing is heavier, and the middle is empty: the others go round it.
    Leads,
    /// Round these, once in so many days.
    Round {
        whom: Vec<u32>,
        days: f64,
    },
    /// Nothing lets it go, but it does not go round anything.
    Astray,
    Leaves,
}

/// Of the body `b`, as things stand. Longer than some 30,000 years is no way round.
pub fn way(all: &System, b: &Body) -> Way {
    const FARTHEST: f64 = 200.0;
    let id = Some(b.id);
    let top = lead(all, id);
    if is_vacant(all) && top.is_none_or(|t| (t.gm, b.id) < (b.gm, t.id)) {
        return Way::Leads;
    }
    let holds = about(all, b);
    let held = all.get(holds);
    let (c, mut whom) = match held.filter(|p| top.is_none_or(|t| t.id != p.id)) {
        Some(p) => {
            let (gm, r, v) = (p.gm, p.r, p.v);
            let planet = true;
            (Centre { planet, gm, r, v }, vec![holds])
        }
        None => together(all, id, b.r),
    };
    // Its own mass is in it, as everywhere where two go round each other.
    let long = |gm: f64, r: Vec3, v: Vec3| {
        let long = 1.0 / (2.0 / r.norm() - v.norm2() / gm);
        (long > 0.0 && long < FARTHEST).then_some(long)
    };
    let gm = c.gm + b.gm;
    if let Some(a) = long(gm, b.r - c.r, b.v - c.v) {
        let days = std::f64::consts::TAU * (a * a * a / gm).sqrt() * unit_days();
        // Of those inside only stars are worth a word.
        let first = whom[0];
        whom.retain(|id| all.get(*id).is_none_or(shines));
        if whom.is_empty() {
            whom.push(first);
        }
        return Way::Round { whom, days };
    }
    let (mut gm, mut r, mut v) = (all.sun, Vec3::ZERO, Vec3::ZERO);
    for o in all.list.iter().filter(|o| o.id != b.id) {
        gm += o.gm;
        r += o.r * o.gm;
        v += o.v * o.gm;
    }
    let (r, v) = (r * (1.0 / gm), v * (1.0 / gm));
    match long(gm + b.gm, b.r - r, b.v - v) {
        Some(_) => Way::Astray,
        None => Way::Leaves,
    }
}

/// The speed with which a body of the mass `gm` goes round there from `at`, level.
pub fn round(c: &Centre, gm: f64, at: Vec3) -> Vec3 {
    let from = at - c.r;
    let flat = Vec3::new(-from.y, from.x, 0.0);
    let pace = ((c.gm + gm) / from.norm()).sqrt();
    match flat.norm() {
        long if long > 0.0 => c.v + flat * (pace / long),
        _ => c.v + Vec3::new(pace, 0.0, 0.0),
    }
}

/// Whether the star in the middle was put away.
pub fn is_vacant(all: &System) -> bool {
    all.sun <= 2.0 * GHOST
}

/// What has to be done so that `star` is what is in the middle, where nothing is any more.
/// All others stay where they are and go on as they did.
pub fn into_the_middle(all: &System, star: &Body) -> Vec<Deed> {
    let (r, v) = (star.r, star.v);
    let there = (r.norm() > MIDDLE).then_some(Deed::Move { id: SUN, r, v });
    let weigh = Deed::Mass {
        id: SUN,
        before: all.sun,
        after: star.gm,
        radius: star.radius,
    };
    there.into_iter().chain([weigh]).collect()
}

/// What something with that look is called.
pub fn kind(look: Look) -> &'static str {
    match (World::of(look), satellites::of(look)) {
        (Some(w), _) => w.facts().name,
        (_, Some(moon)) => moon.name,
        _ => "Star",
    }
}

/// What a part of something is called, before its name.
pub const PIECE: &str = "A piece of ";

/// Two worlds that hit each other and broke: the one that is left, and the other.
#[derive(Clone, Copy)]
struct Hit([u32; 2]);

/// Longest time from the step in which two are one to when it is written down what is left.
const LATER: u64 = 2 * DAY;

/// If what was done from `events[from]` on is not the player's, but what is left of two that
/// broke by themselves (`cosmos_crash::handover::after`): the one that is left gets another
/// mass and place right after it has met the other, and the pieces are put in.
fn broke(events: &[Event], from: usize) -> Option<Hit> {
    let [Event { tick, deed: one }, Event { deed: two, .. }, ..] = events[from..] else {
        return None;
    };
    let (Deed::Mass { id, .. }, Deed::Move { id: same, .. }) = (one, two) else {
        return None;
    };
    let ends = events[..from].iter().rev();
    let mut ends = ends.take_while(|e| !e.deed.is_change() && e.tick + LATER >= tick);
    let other = ends.find_map(|e| match e.deed {
        Deed::Ended {
            id: lost,
            how: End::Merged { into },
        } if into == id => Some(lost),
        _ => None,
    })?;
    (id == same && id != SUN).then_some(Hit([id, other]))
}

/// What all are called, event by event.
struct Names {
    given: [u32; 256],
    all: BTreeMap<u32, (Look, String)>,
}

impl Names {
    fn new() -> Self {
        let mut given = [0; 256];
        given[Look::STAR.0 as usize] = 1;
        let all = BTreeMap::from([(SUN, (Look::STAR, kind(Look::STAR).into()))]);
        Self { given, all }
    }

    fn of(&self, id: u32) -> String {
        let known = self.all.get(&id);
        known.map_or_else(|| "Something".into(), |n| n.1.clone())
    }

    fn take(&mut self, deed: &Deed, hit: Option<Hit>) {
        let (id, look) = match *deed {
            Deed::Add(b) => (b.id, b.look),
            Deed::Look { id, look, .. } => (id, look),
            _ => return,
        };
        // Another size of the same.
        if self.all.get(&id).is_some_and(|n| n.0 == look) {
            return;
        }
        let of = hit.filter(|_| matches!(deed, Deed::Add(_)));
        let of = of.and_then(|h| {
            h.0.iter()
                .find_map(|id| self.all.get(id).filter(|n| n.0 == look))
        });
        let name = match of {
            Some((_, whole)) => format!("{PIECE}{}", whole.strip_prefix(PIECE).unwrap_or(whole)),
            None => {
                let n = &mut self.given[look.0 as usize];
                *n += 1;
                match *n {
                    1 => kind(look).into(),
                    n => format!("{} {n}", kind(look)),
                }
            }
        };
        self.all.insert(id, (look, name));
    }
}

/// What was done at one tick, in the order of time: ends come first there, and are none of it.
fn doings(events: &[Event]) -> impl Iterator<Item = Range<usize>> {
    let mut from = 0;
    std::iter::from_fn(move || {
        while events.get(from).is_some_and(|e| !e.deed.is_change()) {
            from += 1;
        }
        let first = events.get(from)?;
        let same = |e: &&Event| e.deed.is_change() && e.tick == first.tick;
        let all = from..from + events[from..].iter().take_while(same).count();
        from = all.end;
        Some(all)
    })
}

/// What every body is called, by what has happened up to now: "Earth", the next one "Earth 2".
/// The star in the middle is the first star. Whoever looks like something else is called after
/// that, and a part of something is "A piece of Earth". Of whole worlds a name is never given
/// twice, also if its owner is gone.
pub fn names(events: &[Event]) -> BTreeMap<u32, String> {
    let mut names = Names::new();
    for some in doings(events) {
        let hit = broke(events, some.start);
        events[some].iter().for_each(|e| names.take(&e.deed, hit));
    }
    names.all.into_iter().map(|(id, n)| (id, n.1)).collect()
}

/// The same of one.
pub fn name(events: &[Event], id: u32) -> String {
    let name = names(events).remove(&id);
    name.unwrap_or_else(|| "Something".into())
}

/// What was done at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    pub tick: u64,
    pub text: String,
    /// How many things of it the player did.
    pub by_hand: usize,
}

/// Most that is named one by one of what was done at one moment.
const NAMED: usize = 3;

/// All that was done in words, one line for each moment.
pub fn told(events: &[Event]) -> Vec<Told> {
    let mut names = Names::new();
    let one = |some: Range<usize>| {
        let hit = broke(events, some.start);
        let mut all: Vec<String> = vec![];
        let mut by_hand = 0;
        for e in &events[some.clone()] {
            names.take(&e.deed, hit);
            let who = |id| names.of(id);
            let text = match e.deed {
                // The first two are what is left of the larger one.
                Deed::Mass { id, .. } if hit.is_some_and(|h| h.0[0] == id) && all.is_empty() => {
                    all.push(format!("{} broke", who(id)));
                    continue;
                }
                Deed::Move { id, .. } if hit.is_some_and(|h| h.0[0] == id) && all.len() == 1 => {
                    continue;
                }
                Deed::Add(b) if hit.is_some() && who(b.id).starts_with(PIECE) => continue,
                Deed::Add(b) => format!("{} put in", who(b.id)),
                // Its mass comes next, and says the same.
                Deed::Move { id: SUN, .. } => continue,
                Deed::Mass {
                    id: SUN, before, ..
                } if before <= 2.0 * GHOST => "A new star".into(),
                Deed::Mass { id: SUN, after, .. } if after <= 2.0 * GHOST => {
                    format!("{} put away", who(SUN))
                }
                Deed::Move { id, .. } => format!("{} taken and let go", who(id)),
                Deed::Mass { id, .. } => format!("{} changed", who(id)),
                Deed::Remove { id } => format!("{} put away", who(id)),
                Deed::Look { id, .. } => format!("{} from now on", who(id)),
                // Its mass, or that it is there, has said it.
                Deed::Remnant { .. } | Deed::Ended { .. } => continue,
            };
            by_hand += 1;
            if !all.contains(&text) {
                all.push(text);
            }
        }
        let more = all.len().saturating_sub(NAMED);
        let text = match more {
            0 | 1 => all.join(", "),
            _ => format!("{} and {more} more", all[..NAMED].join(", ")),
        };
        let tick = events[some.start].tick;
        Told {
            tick,
            text,
            by_hand,
        }
    };
    doings(events).map(one).collect()
}

/// Who has the look `look` now, whoever has had it longest first.
pub fn by_look(events: &[Event], look: Look) -> Vec<u32> {
    let mut all = vec![];
    for e in events {
        let (id, now) = match e.deed {
            Deed::Add(b) => (b.id, b.look),
            Deed::Look { id, look, .. } => (id, look),
            Deed::Remove { id } | Deed::Ended { id, .. } => (id, Look::NONE),
            _ => continue,
        };
        match now == look {
            true if !all.contains(&id) => all.push(id),
            true => {}
            false => all.retain(|x| *x != id),
        }
    }
    all
}

#[cfg(test)]
mod tests;
