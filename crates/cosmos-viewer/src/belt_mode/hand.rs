//! The hand among the planets (ADR-067, ADR-069): it takes a planet, the Moon or a star,
//! wherever one stands, and lets it go. Time waits meanwhile. A line shows where it will
//! go if it is let go now, and words say how that ends. What was done can be taken back.
//!
//! In a run saved by an earlier version only the giants and stars can be taken.

use super::*;
use crate::hud::ACCENT as GOLD;
use cosmos_reference::belt_run::Mark;
use cosmos_reference::coming::{self as way, End as Coming};
use cosmos_reference::hitting;
use cosmos_reference::planets::{UNIT_KM, unit_days};
use cosmos_reference::system::Met;
use cosmos_reference::system::System;
use egui::{Color32, FontId, Pos2, Shape, Stroke};
use glam::DVec2;

/// A body can be taken while its disc is smaller than this share of the picture's height.
/// Larger, a drag turns the view: there is nothing beside it to begin one on.
pub(super) const HANDY: f64 = 0.42;
/// The same in a run saved by an earlier version, in points.
const HANDY_ONCE: f64 = 16.0;
/// A hand that goes slower than this, in units of the speed there, holds still.
const STILL: f64 = 0.1;
/// Moved by less than this share of its distance, a body keeps its own motion, and a
/// throw is added to that. Moved farther, it gets a round orbit where it is. The moons of the
/// giants keep theirs however far a throw begins: they lie so close together that it would
/// go anywhere but where the hand points.
const STAYS: f64 = 0.03;
/// Most deeds that can be taken back.
const DEEDS: usize = 25;
/// A press so near the middle of the Sun is on it, in points.
const ON_IT: f64 = 7.0;
/// How high the words and the time line at the bottom reach, in points.
const WORDS: f32 = 160.0;
/// Most pieces of the line that is drawn.
const PIECES: usize = 600;

/// The end of what is said while time waits, and no longer.
pub(super) const GO_ON: &str = "Press Space to go on.";
/// A dot that is taken a little beside it comes to the hand while that goes so many points.
const COMES: f64 = 25.0;
/// What is carried beside a planet keeps its distance for so many points, and then comes to
/// that of the planet while the pointer goes so many.
const DEEP: [f64; 2] = [30.0, 80.0];
/// Its largest radius, in points. What is larger stays where it was taken by.
const DOT: f64 = 12.0;

/// So many radians beside the way of the hand something is still meant.
const NEARLY: f64 = 0.16;

/// A hand presses where a world was when the eye saw it, or where it will be. So one that
/// moves is met this many seconds behind it, and before it, as in the ring (`hand.rs`
/// beside this folder).
const BEHIND: f64 = 0.5;
const AHEAD: f64 = 0.2;
/// Nothing that a hand could take goes so many pixels from one picture to the next.
const LEAPS: f64 = 60.0;

/// Where the bodies stood in the last pictures: when that was, and which was where.
pub type Seen = std::collections::VecDeque<(f64, Vec<(Who, DVec2)>)>;

/// Where a hand comes near a world, that goes no faster over the screen than so many points
/// a second. Out there a year is a second, and the Earth goes round in that.
const CALM: f64 = 30.0;
/// So near, in points: from where on that begins to be felt, and where it is so.
const NEAR: [f64; 2] = [120.0, 40.0];
/// Seconds after which a hand that rests wants nothing, and time goes on as before.
const RESTS: f64 = 2.5;

/// The pointer, and how much slower time goes for it.
#[derive(Default)]
pub struct NearHand {
    /// Where it is, pixels of a point there, and when it last moved.
    at: Option<((f64, f64), f64, f64)>,
    /// How many times slower, as a logarithm.
    slow: f64,
}

impl NearHand {
    /// `over`: it is over a panel.
    pub fn moved(&mut self, at: (f64, f64), scale: f64, over: bool, now: f64) {
        self.at = (!over).then_some((at, scale, now));
    }

    pub fn share(&self) -> f64 {
        (-self.slow).exp()
    }
}

/// How far `p` is from the line from `a` to `b`.
fn beside(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let way = b - a;
    let share = (p - a).dot(way) / way.length_squared().max(1e-9);
    (a + way * share.clamp(0.0, 1.0)).distance(p)
}

/// Around a place where something is let go.
struct There {
    /// It is a planet that holds things there, not the Sun.
    planet: bool,
    /// Its speed, and the way from it.
    v: Vec3,
    from: Vec3,
    /// How fast one goes round it there.
    pace: f64,
}

/// The run as it was before something was done, how far into the next step the picture was,
/// and what was done.
pub struct Before {
    mark: Mark,
    left: f64,
    words: String,
    /// What waited to be thrown, and what kind of thing that was.
    waits: Option<Vec3>,
    kind: (Look, f64, Option<Body>),
    /// It was a throw.
    throw: bool,
}

/// What was done, and what was taken back.
#[derive(Default)]
pub struct Done {
    back: Vec<Before>,
    again: Vec<Before>,
}

impl Done {
    pub(super) fn did(&mut self, before: Option<Before>) {
        self.again.clear();
        self.back.extend(before);
        let old = self.back.len().saturating_sub(DEEDS);
        self.back.drain(..old);
    }

    /// Whether the last thing that was done is a throw.
    pub fn throws(&self) -> bool {
        self.back.last().is_some_and(|b| b.throw)
    }

    /// What would be taken back now, and what would be done again.
    pub fn words(&self) -> [Option<&str>; 2] {
        [&self.back, &self.again].map(|all| all.last().map(|b| b.words.as_str()))
    }
}

/// Kilometres a second in the unit of speed.
pub fn km_s() -> f64 {
    UNIT_KM / (unit_days() * 86_400.0)
}

/// A speed as people say it.
pub(super) fn speed_text(units: f64) -> String {
    match units * km_s() {
        x if x < 9.95 => format!("{x:.1} km/s"),
        x => format!("{x:.0} km/s"),
    }
}

/// A span of time as people say it.
pub fn span_text(days: f64) -> String {
    let (n, one, many) = match days {
        d if d < 2.0 => (d * 24.0, "hour", "hours"),
        d if d < 100.0 => (d, "day", "days"),
        d if d < 700.0 => (d / 30.44, "month", "months"),
        d => (d / 365.25, "year", "years"),
    };
    let text = match n {
        n if n < 9.5 && many == "years" => format!("{n:.1}").trim_end_matches(".0").to_string(),
        n => grouped(n.round().max(1.0) as u64),
    };
    format!("{text} {}", if text == "1" { one } else { many })
}

/// `world` in a sentence.
fn with_article(world: World) -> &'static str {
    match world {
        World::Earth => "the Earth",
        World::Moon => "the Moon",
        w => w.facts().name,
    }
}

impl Held {
    /// `body`, new and at `r`, in the hand at `mouse`.
    pub(super) fn new(body: Body, r: Vec3, mouse: (f64, f64)) -> Self {
        Self {
            arrow: None,
            id: None,
            body,
            at: r,
            start: r,
            plane: [DVec3::X, DVec3::Y],
            offset: [0.0; 2],
            from: mouse,
            last: mouse,
            path: 0.0,
            comes: false,
            onto: None,
            into: None,
            since: flick_time(),
            moved: false,
            moon: None,
            tray: None,
            home: false,
            sticky: false,
            flick: Flick::default(),
        }
    }
}

/// Things are pulled in the planets' plane, unless that is seen from the side. `way`: where
/// they are from the camera.
pub(super) fn plane(view: &View, way: DVec3) -> [DVec3; 2] {
    match way.z.abs() > 0.2 {
        true => [DVec3::X, DVec3::Y],
        false => [view.right, view.up],
    }
}

impl BeltMode {
    /// Where what all goes round is in the picture: the Sun, but for some own systems.
    fn middle_now(&self) -> DVec3 {
        let middle = flight::find(&self.things, self.flight.middle());
        middle.map_or(DVec3::ZERO, |t| t.r)
    }

    /// What number `id` is called in a sentence.
    pub(super) fn called(&self, id: u32) -> String {
        if self.is_own() {
            return self.own_called(id);
        }
        if id == SUN {
            return "the Sun".into();
        }
        if let Some(world) = World::ALL.get(id as usize) {
            return with_article(*world).into();
        }
        if let Some(k) = moons::asked(id) {
            return cosmos_reference::satellites::SATELLITES[k].name.into();
        }
        let added = self
            .run
            .record()
            .events()
            .iter()
            .find_map(|e| match e.deed {
                Deed::Add(b) if b.id == id => Some(b),
                _ => None,
            });
        match added.map(|b| (World::of(b.look), self.moon_name(&b))) {
            Some((Some(world), _)) => format!("the other {}", world.facts().name),
            Some((None, Some(moon))) => moon.replace("A piece", "a piece"),
            _ => STAR.into(),
        }
    }

    /// The same in as few words as the marks on the bar have.
    pub(crate) fn short_name(&self, id: u32) -> &'static str {
        let events = self.run.record().events().iter();
        let mut added = events.filter_map(|e| match e.deed {
            Deed::Add(b) if b.id == id => Some(b),
            _ => None,
        });
        let added = added.next();
        let moon = added.and_then(|b| self.moon_name(&b));
        let other = || added.and_then(|b| moons::name_of(b.look));
        moon.or_else(other).unwrap_or_else(|| name(id))
    }

    /// How `deed` is called when it is taken back.
    fn words_of(&self, deed: &Deed) -> String {
        if let Some(words) = self.own_words(deed) {
            return words;
        }
        match *deed {
            Deed::Add(b) if self.is_own() => {
                format!("the new {}", moons::name_of(b.look).unwrap_or("star"))
            }
            Deed::Look { id, .. } => format!("the new look of {}", self.called(id)),
            Deed::Add(b) => match (World::of(b.look), moons::name_of(b.look)) {
                (Some(w), _) => format!("another {}", w.facts().name),
                (None, Some(moon)) => format!("the throw of {moon}"),
                _ => "the star".into(),
            },
            Deed::Move { id, .. } => format!("the throw of {}", self.called(id)),
            Deed::Mass { id, .. } => format!("the new weight of {}", self.called(id)),
            Deed::Remove { id } => format!("putting {} away", self.called(id)),
            Deed::Remnant { .. } | Deed::Ended { .. } => String::new(),
        }
    }

    /// The run as it is, before `deed`.
    pub(super) fn now_as_mark(&self, deed: &Deed, words: Option<&str>) -> Before {
        let own = || self.words_of(deed);
        Before {
            mark: self.run.mark(),
            left: self.left,
            words: words.map_or_else(own, |w| format!("\u{201c}{w}\u{201d}")),
            waits: self.waits,
            kind: (self.kind, self.star, self.copied),
            throw: words.is_none() && matches!(deed, Deed::Add(_) | Deed::Move { .. }),
        }
    }

    /// Take the last deed back, or do the last one that was taken back `again`.
    pub fn undo(&mut self, ctx: &GpuContext, again: bool) {
        if !self.is_calm() {
            return;
        }
        let (from, to) = match again {
            false => (&mut self.done.back, &mut self.done.again),
            true => (&mut self.done.again, &mut self.done.back),
        };
        let Some(b) = from.pop() else { return };
        to.push(Before {
            mark: self.run.mark(),
            left: self.left,
            words: b.words.clone(),
            waits: self.waits,
            kind: (self.kind, self.star, self.copied),
            throw: b.throw,
        });
        (self.kind, self.star, self.copied) = b.kind;
        (self.card, self.pushes) = (None, None);
        // Time runs as it did, but no longer for a throw.
        self.roused = false;
        self.rest();
        // For the end of the record; before it the seek knows.
        self.over = b.left;
        self.opened = false;
        if !self.run.return_to(&b.mark) {
            self.make_again(ctx);
        }
        // To look at, and to try it another way.
        self.paused = true;
        self.seek = Some(Seek {
            goal: b.mark.goal(),
            from: self.run.place().tick,
            started: Instant::now(),
            left: Some(b.left),
            waits: b.waits,
        });
        // What was tried is not to be said any more.
        let text = |t: &world_card::Tried| {
            let mut all = world_card::Try::ALL.iter();
            all.find(|a| a.0 == t.which).map_or("", |a| a.1)
        };
        self.tried.take_if(|t| !again && b.words.contains(text(t)));
        let what = if again { "Done again" } else { "Taken back" };
        self.said = Some(format!("{what}: {}. {GO_ON}", b.words));
    }

    /// The run is at the last step before `goal`. The picture goes on to that itself, or
    /// to where it was.
    pub(super) fn go_the_rest(&mut self, seek: &Seek) {
        if let Some(left) = seek.left {
            self.left = left;
        } else if self.is_whole() && self.run.is_behind() {
            let on = seek.goal.tick.saturating_sub(self.run.place().tick);
            self.left = whole::time(on).min(self.run.belt().heavies().dt());
        }
    }

    /// What is said when body `id` is gone.
    pub(super) fn end_text(&self, id: u32, how: End) -> String {
        let who = self.called(id);
        say(&match how {
            End::HitPlanet => format!("{} swallowed {who}", self.called(SUN)),
            End::Merged { into } => format!("{who} fell into {}", self.called(into)),
            End::Escaped => format!("{who} is gone"),
        })
    }

    /// Two that met, in words.
    pub(super) fn met_text(&self, met: &Met) -> String {
        let (who, speed) = (self.called(met.lost.id), speed_text(met.speed));
        let Some(kept) = met.kept else {
            let into = self.met_in_the_middle(met);
            return say(&format!("{who} fell into {into} at {speed}"));
        };
        let into = self.called(kept.id);
        let worlds = !is_star(&kept) && !is_star(&met.lost);
        let left = match worlds {
            // What is left is told when it is over.
            true if self.broken.is_of(met.lost.id) => "",
            true if self.breaks_later(met) => " What is left shows when the other hit is over.",
            true => " One world is left.",
            _ => "",
        };
        format!("{}{left}", say(&format!("{who} hit {into} at {speed}")))
    }

    // ------------------------------------------------------------- in the hand

    /// Time goes slower where a hand comes near a world, so that it can be taken.
    pub(super) fn slow_for_the_hand(&mut self, dt: f64, size: (u32, u32)) {
        let mut to = 0.0f64;
        let hand = self.near.at.filter(|h| self.lived - h.2 < RESTS);
        if let Some(((x, y), scale, _)) = hand.filter(|_| self.is_whole() && !self.flight.flies()) {
            let view = self.view(size);
            let all = self.bodies();
            // What the camera goes along with stands still in the picture.
            let along = all.iter().find(|b| self.flight.at() == Who::Run(b.id));
            let along = along.map_or(DVec3::ZERO, |b| d(b.v));
            let asked = self.asked_pace().min(self.flight.pace()) / YEAR;
            let bodies = all
                .iter()
                .map(|b| (Who::Run(b.id), d(b.r), (d(b.v) - along) * asked));
            // The moons of the other planets and the asteroids are not followed by the run:
            // as fast as they went in the last frame.
            let ran = asked * YEAR / self.ran.max(1e-12);
            let here = self.flight.goes(self.flight.at());
            let others = self.things.iter().filter(|t| match t.who {
                Who::Moon(_) | Who::Rock(_) => self.ran > 0.0 && self.shows(t),
                _ => false,
            });
            let others = others.map(|t| (t.who, t.r, (self.flight.goes(t.who) - here) * ran));
            for (who, r, v) in bodies.chain(others) {
                let Some(at) = view.place(r) else {
                    continue;
                };
                // Its name is as good as the dot.
                let name = self.names.shown.get(&who).filter(|n| n.0 > 0.3);
                let hand = Pos2::new((x / scale) as f32, (y / scale) as f32);
                let name = name.map_or(f64::INFINITY, |n| n.1.distance_to_pos(hand).into());
                let away = ((at[0] - x).hypot(at[1] - y) / scale).min(name);
                let near = ((NEAR[0] - away) / (NEAR[0] - NEAR[1])).clamp(0.0, 1.0);
                let far = (r - view.eye).length();
                let goes = v.length() / (far * view.pixel() * scale);
                to = to.max(near * (goes / CALM).max(1.0).ln());
            }
        }
        // Quickly slower, and gently faster again.
        let rate = if to > self.near.slow { 14.0 } else { 3.0 };
        self.near.slow += (to - self.near.slow) * (1.0 - (-rate * dt).exp());
    }

    /// Keep where the bodies are in this picture.
    pub(super) fn remember(&mut self, view: &View) {
        let now = self.lived;
        let bodies = self.bodies().into_iter().map(|b| (Who::Run(b.id), d(b.r)));
        let others = self.things.iter().map(|t| (t.who, t.r));
        let others = others.filter(|(who, _)| !matches!(who, Who::Run(_) | Who::Sun));
        let all = bodies.chain(others).filter_map(|(who, r)| {
            let p = view.place(r)?;
            Some((who, DVec2::new(p[0], p[1])))
        });
        let all = all.collect();
        self.seen.retain(|s| now - s.0 <= BEHIND && s.0 < now);
        self.seen.push_back((now, all));
    }

    /// How far `p` is from the way that `who` went over the screen just now and goes on, if
    /// it is at `at`.
    pub(super) fn beside_its_way(&self, who: Who, at: DVec2, p: DVec2) -> f64 {
        let mut least = at.distance(p);
        let (mut last, mut soon) = (at, at);
        for (then, all) in self.seen.iter().rev() {
            // Where time was turned back, it leaps.
            let was = all.iter().find(|s| s.0 == who).map(|s| s.1);
            let Some(was) = was.filter(|w| w.distance(last) < LEAPS) else {
                break;
            };
            least = least.min(beside(p, was, last));
            last = was;
            let ago = self.lived - then;
            if ago > 0.0 && ago <= 0.1 {
                soon = at + (at - was) * (AHEAD / ago);
            }
        }
        least.min(beside(p, at, soon))
    }

    /// Take the body or the waiting star nearest to the pointer, if one is within
    /// `reach` pixels and does not fill the picture. `scale`: pixels of a point.
    pub(super) fn take(&mut self, view: &View, mouse: (f64, f64), reach: f64, scale: f64) -> bool {
        let star = self.waits.filter(|_| self.room_for(self.kind));
        let star = star.map(|r| {
            let (id, gm, v) = (FIRST_NEW - 1, self.star_mass(), Vec3::ZERO);
            (None, None, self.as_body(&Moon { id, gm, r, v }, self.kind))
        });
        let handy = match self.is_whole() {
            true => HANDY * view.size[1],
            false => HANDY_ONCE * scale,
        };
        // A press on the Sun is not one on what goes round it.
        let there = self.system().sun > 2.0 * cosmos_core::belt_run::GHOST;
        let sun = view.place(DVec3::ZERO).filter(|_| there);
        let sun = sun.map(|s| (s[0] - mouse.0).hypot(s[1] - mouse.1));
        let sun = sun.filter(|s| *s < ON_IT * scale);
        let all = self.bodies().into_iter().map(|b| (Some(b.id), None, b));
        let moons = self.free_moons().into_iter();
        let moons = moons.map(|b| (None, moons::asked(b.id), b));
        let near = all.chain(moons).chain(star).filter_map(|(id, moon, b)| {
            let at = view.place(d(b.r))?;
            let (at, p) = (DVec2::new(at[0], at[1]), DVec2::new(mouse.0, mouse.1));
            if sun.is_some_and(|s| at.distance(p) > s) {
                return None;
            }
            let who = id.map(Who::Run).or(moon.map(|k| Who::Moon(k as u32)));
            let away = match who {
                Some(who) => self.beside_its_way(who, at, p),
                None => at.distance(p),
            };
            let thing = self.things.iter().find(|t| Some(t.who) == who);
            let large = thing.map_or(0.0, |t| view.pixels(t));
            let there = thing.is_none_or(|t| !view.hidden(t, &self.things));
            let away = (away - large).max(0.0);
            (away < reach && large < handy && there).then_some((away, large, id, moon, b))
        });
        // Of two in one dot, the larger.
        let near: Vec<_> = near.collect();
        let least = near.iter().map(|n| n.0).fold(f64::INFINITY, f64::min);
        let same = near.into_iter().filter(|n| n.0 < least + 3.0);
        let Some((_, large, id, moon, b)) = same.max_by(|a, b| a.1.total_cmp(&b.1)) else {
            return false;
        };
        // Pulled in the planets' plane, unless that is seen from the side.
        let r = b.r;
        let way = (d(r) - view.eye).normalize_or(DVec3::Z);
        let plane = plane(view, way);
        let Some(p) = on_plane(view, plane, d(r), mouse, self.middle_now()) else {
            return false;
        };
        let arrow = id.filter(|id| self.pushes == Some(*id)).map(|_| {
            // A quarter of the picture is as fast as things go round there.
            let far = (d(r) - view.eye).length();
            let long = 0.25 * view.size[1] * view.pixel() * far;
            (r, self.there(id, &b, r).pace / long)
        });
        self.held = Some(Held {
            arrow,
            id,
            plane,
            offset: [plane[0].dot(d(r)) - p[0], plane[1].dot(d(r)) - p[1]],
            comes: large < DOT * scale,
            moon,
            ..Held::new(b, r, mouse)
        });
        true
    }

    /// Beside a planet that is seen from the side the hand goes along the picture. What it
    /// carries a way there comes to the planet's distance, and so it is as far from that as
    /// it looks; a flick leaves it where it was. How far before the picture's plane through that planet `h` is then, and the
    /// planet's place.
    fn how_deep(&self, h: &Held, view: &View, mouse: (f64, f64)) -> Option<(DVec3, f64)> {
        let Who::Run(host) = self.flight.at() else {
            return None;
        };
        if h.id == Some(host) || h.arrow.is_some() || h.plane != [view.right, view.up] {
            return None;
        }
        let all = self.system();
        let host = all.get(host)?;
        let (middle, back) = (d(host.r), view.right.cross(view.up));
        let p = view.place(middle)?;
        let away = |q: (f64, f64)| (p[0] - q.0).hypot(p[1] - q.1);
        let deep = back.dot(d(h.start) - middle);
        let carried = (-(h.path - DEEP[0]).max(0.0) / DEEP[1]).exp();
        let deep = deep * (away(mouse) / away(h.from).max(1.0)).min(carried);
        // On the disc it is in front of the planet, and not in it.
        let near = 1.1 * (host.radius + h.body.radius);
        let aside = on_plane(
            view,
            h.plane,
            middle + back * deep,
            mouse,
            self.middle_now(),
        )?;
        let aside = (aside[0] - view.right.dot(middle)).hypot(aside[1] - view.up.dot(middle));
        let least = (near * near - aside * aside).max(0.0).sqrt();
        Some((middle, if deep.abs() < least { least } else { deep }))
    }

    /// `scale`: pixels of a point.
    pub(super) fn pull(&mut self, view: &View, mouse: (f64, f64), scale: f64) {
        let point = Pos2::new((mouse.0 / scale) as f32, (mouse.1 / scale) as f32);
        self.pointer = Some(point);
        let home = self.is_home(mouse, scale);
        let onto = self.onto(view, mouse, scale).filter(|_| !home);
        let deep = self
            .held
            .as_ref()
            .and_then(|h| self.how_deep(h, view, mouse));
        let middle_now = self.middle_now();
        let Some(h) = &mut self.held else { return };
        let slow = flick_time() - h.since > TWICE.0;
        let least = scale * if slow { PULLS } else { TWICE.1 };
        h.moved |= (mouse.0 - h.from.0).hypot(mouse.1 - h.from.1) > least;
        if !h.moved {
            return;
        }
        h.home = home && h.arrow.is_none();
        if h.home && h.tray.is_some() {
            h.last = mouse;
            return;
        }
        let mut at = d(h.at);
        if let Some((middle, deep)) = deep {
            let back = view.right.cross(view.up);
            at += back * (deep - back.dot(at - middle));
        }
        let went = (mouse.0 - h.last.0).hypot(mouse.1 - h.last.1) / scale;
        h.last = mouse;
        h.path += went;
        if h.comes {
            h.offset = h.offset.map(|x| x * (-went / COMES).exp());
        }
        if let Some(p) = on_plane(view, h.plane, at, mouse, middle_now) {
            let p = [p[0] + h.offset[0], p[1] + h.offset[1]];
            h.flick.add(flick_time(), p);
            let [a, b] = h.plane;
            let mut to = at + a * (p[0] - a.dot(at)) + b * (p[1] - b.dot(at));
            let on = onto.filter(|_| h.arrow.is_none());
            (h.onto, h.into) = (on.map(|t| t.v), on.map(|t| t.id));
            if let Some(t) = onto.filter(|_| h.arrow.is_none()) {
                // A pixel is far wider than what is there: right beside it.
                let way = (to - d(t.r)).normalize_or(DVec3::X);
                to = d(t.r) + way * (3.0 * (t.radius + h.body.radius));
            }
            if let Some(arrow) = &mut h.arrow {
                arrow.0 = v(to);
                return;
            }
            self.carry(v(to));
        }
    }

    /// The Sun or the world on whose dot the pointer holds something, if that is not where
    /// it was taken.
    fn onto(&self, view: &View, mouse: (f64, f64), scale: f64) -> Option<Body> {
        let h = self.held.as_ref().filter(|h| h.moved && self.is_whole())?;
        let all = self.system();
        let sun = Body {
            id: SUN,
            look: Look::STAR,
            gm: all.sun,
            radius: all.sun_radius,
            r: Vec3::ZERO,
            v: Vec3::ZERO,
        };
        let real = |b: &Body| h.id != Some(b.id) && b.gm > 2.0 * cosmos_core::belt_run::GHOST;
        let near = all.list.iter().copied().chain([sun]).filter(real);
        let near = near.chain(self.moons_to_hit(h));
        let near = near.filter_map(|b| {
            let p = view.place(d(b.r))?;
            let away = |q: (f64, f64)| (p[0] - q.0).hypot(p[1] - q.1) / scale;
            let far = (d(b.r) - view.eye).length();
            let dot = b.radius / (far * view.pixel() * scale) < DOT;
            (dot && away(mouse) < ON_IT && away(h.from) > 3.0 * ON_IT).then_some((away(mouse), b))
        });
        near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|n| n.1)
    }

    /// Put what is in the hand at `to`. A camera that belongs to that body does
    /// not go along, or the body would run away from the pointer.
    pub(super) fn carry(&mut self, to: Vec3) {
        let Some(h) = &mut self.held else { return };
        let by = d(to - h.at);
        h.at = to;
        let moon = h.moon.map(|k| Who::Moon(k as u32));
        let Some(who) = h.id.map(Who::Run).or(moon) else {
            return;
        };
        for t in self.things.iter_mut().filter(|t| t.who == who) {
            t.r += by;
        }
        self.flight.carried(who, by);
    }

    /// The motion that `h` gets if it is let go now, and whether the hand holds still.
    /// `None`: it is the star, which then waits where it is.
    pub(super) fn thrown_now(&self, h: &Held) -> Option<(Vec3, bool)> {
        // After a click the hand holds still.
        let [x, y] = match h.sticky {
            true => [0.0; 2],
            false => h.flick.velocity(flick_time()),
        };
        let far = (d(h.at) - self.flight.eye()).length();
        let push = thrown(h.plane[0] * x + h.plane[1] * y, far);
        let star = !moons::is_world(h.body.look);
        if !self.is_whole() {
            let still = push.norm() < STILL;
            let round = Moon::circular(0, h.body.gm, Vec3::new(h.at.x, h.at.y, 0.0), 1.0).v;
            let add = if still { Vec3::ZERO } else { push };
            return match h.id {
                None if still => None,
                None => Some((push, false)),
                Some(_) => Some((round + add, still)),
            };
        }
        let There {
            planet,
            v,
            from,
            pace,
        } = self.there(h.id, &h.body, h.at);
        if let Some((tip, per)) = h.arrow {
            let push = (tip - h.at) * per;
            let most = 3.0 * pace;
            let push = push * (most / push.norm().max(most));
            return Some((h.body.v + push, false));
        }
        // Around a planet all goes slower, and so does a hand there.
        let slow = if planet { pace } else { 1.0 };
        let push = push * slow;
        let still = push.norm() < STILL * slow;
        let add = if still { Vec3::ZERO } else { push };
        if let Some(v) = h.onto.filter(|_| still) {
            return Some((v, true));
        }
        if h.id.is_none() && star && h.tray.is_none() {
            return (!still).then_some((add, false));
        }
        let was = h.id.is_some() || h.moon.is_some();
        let own = was && (h.at - h.start).norm() < STAYS * from.norm();
        let own = own || (self.is_real_moon(h.body.look) && !still);
        let base = match own {
            true => h.body.v,
            false => {
                let flat = Vec3::new(-from.y, from.x, 0.0);
                let long = flat.norm();
                v + if long > 0.0 {
                    flat * (pace / long)
                } else {
                    Vec3::new(pace, 0.0, 0.0)
                }
            }
        };
        Some((base + add, still))
    }

    /// What something at `at` goes about there, if it is let go.
    fn there(&self, id: Option<u32>, b: &Body, at: Vec3) -> There {
        let all = all_of(self.run.belt().heavies(), self.tau());
        if self.is_own() {
            return self.there_in_own(&all, id, b, at);
        }
        let sun = all.sun;
        let holds = |p: &&Body| {
            let far = (at - p.r).norm();
            id != Some(p.id) && p.gm > b.gm && far < way::NEAR * way::reach_in(&all, p)
        };
        let least = all.list.iter().filter(holds);
        let least = least.min_by(|a, b| a.gm.total_cmp(&b.gm));
        let (gm, r, v) = least.map_or((sun, Vec3::ZERO, Vec3::ZERO), |p| (p.gm, p.r, p.v));
        let from = at - r;
        There {
            planet: least.is_some(),
            v,
            from,
            // Also where nothing holds anything any more there is a pace.
            pace: ((gm + b.gm) / from.norm()).sqrt().max(0.02),
        }
    }

    /// The same in a system of the player's own, where there may be several stars or none.
    fn there_in_own(&self, all: &System, id: Option<u32>, b: &Body, at: Vec3) -> There {
        let c = cosmos_reference::own::centre(all, id, b.gm, at);
        let from = at - c.r;
        // The star that all goes round, new or moved, goes round nothing itself, and keeps the
        // motion that it has.
        let lead = cosmos_reference::own::star_left(all).is_some_and(|s| Some(s.id) == id);
        if lead || self.is_new_middle(b.look) {
            return There {
                planet: false,
                v: b.v,
                from,
                pace: 1e-9,
            };
        }
        There {
            planet: c.planet,
            v: c.v,
            from,
            pace: ((c.gm + b.gm) / from.norm()).sqrt().max(0.02),
        }
    }

    /// What it is thrown at if the hand is helped, and the part of its speed that is from the
    /// hand.
    fn target(&self, h: &Held, v: Vec3) -> Option<(u32, Vec3)> {
        self.aimed(h, v)
            .filter(|_| self.helps && !self.will_be_middle(h))
    }

    /// Whether `h` is a new star that will be the one in the middle, wherever it is let go.
    fn will_be_middle(&self, h: &Held) -> bool {
        h.id.is_none() && self.is_new_middle(h.body.look)
    }

    /// Whether something of that look is or was a moon of one of the giants. In a system of the
    /// player's own a world only looks like one.
    fn is_real_moon(&self, look: Look) -> bool {
        moons::is_moon(look) && !self.is_own()
    }

    /// What it is thrown at, if that lies nearly in the way of the hand, and the part of
    /// its speed that is from the hand.
    fn aimed(&self, h: &Held, v: Vec3) -> Option<(u32, Vec3)> {
        let there = self.there(h.id, &h.body, h.at);
        let was = h.id.is_some() || h.moon.is_some();
        let own = was && (h.at - h.start).norm() < STAYS * there.from.norm();
        let own = own || self.is_real_moon(h.body.look);
        let push = match (own || h.arrow.is_some(), was) {
            (true, _) => v - h.body.v,
            (false, false) => v,
            _ => v - there.v,
        };
        let all = all_of(self.run.belt().heavies(), self.tau());
        let [a, b] = h.plane;
        let flat = |x: Vec3| [a.dot(d(x)), b.dot(d(x))];
        let [x, y] = flat(push);
        // Also what the way goes by a finger's width beside, as the picture is now.
        let finger = 0.035 * (d(h.at) - self.flight.eye()).length();
        let aside = |r: Vec3| {
            let [p, q] = flat(r - h.at);
            let (off, along) = (x * q - y * p, x * p + y * q);
            let by = off.atan2(along).abs();
            match along > 0.0 && off.abs() < finger * x.hypot(y) && by < 0.7 {
                true => by.min(0.99 * NEARLY),
                false => by,
            }
        };
        let sun = (all.sun > 1e-3).then_some((SUN, aside(Vec3::ZERO)));
        let bodies = all.list.iter().filter(|b| h.id != Some(b.id));
        let bodies = bodies.map(|b| (b.id, aside(b.r)));
        // Moons do not lie in the plane in which the hand goes. What counts is where they are
        // seen in it.
        let (eye, up) = (self.flight.eye(), a.cross(b));
        let seen = |r: Vec3| {
            let way = d(r) - eye;
            let share = up.dot(d(h.at) - eye) / up.dot(way);
            match share.is_finite() && share > 0.0 {
                true => flying::v(eye + way * share),
                false => r,
            }
        };
        let moons = self.moons_to_hit(h).into_iter();
        let moons = moons.map(|b| (b.id, aside(seen(b.r))));
        let near = bodies.chain(moons).chain(sun).filter(|t| t.1 < NEARLY);
        let near = near.min_by(|a, b| a.1.total_cmp(&b.1))?;
        Some((near.0, push))
    }

    /// Let go: a throw if the pointer moves, otherwise the star waits where it
    /// is, and a planet goes round from there.
    pub(super) fn let_go(&mut self, put: bool) {
        let told = self.told.take();
        self.coming.hush();
        self.pushes = self.pushes.filter(|_| !put);
        self.said.take_if(|said| said == world_card::DRAG);
        if let Some(h) = self.held.as_ref().filter(|h| !put || !h.moved) {
            self.carry(h.start);
            self.held = None;
        }
        if self.held.as_ref().is_some_and(|h| h.home) {
            return self.put_away();
        }
        let Some(h) = self.held.take() else { return };
        let Some((v, still)) = self.thrown_now(&h) else {
            self.waits = Some(h.at);
            return;
        };
        // The moon that it is thrown at or let go on is to be there.
        let at = match still {
            true => h.into,
            false => self.aimed(&h, v).map(|a| a.0),
        };
        let next = self.run.next_id();
        let woken = at.and_then(|id| self.wake(id, next));
        let v = match self.is_whole() && !still {
            true => self.helped(&h, v, told.as_ref()),
            false => v,
        };
        let put = Moon {
            id: h.id.unwrap_or(next + u32::from(woken.is_some())),
            gm: h.body.gm,
            r: h.at,
            v,
        };
        // The deed is done at the last step, or in the middle of one a little before the
        // picture.
        let put = match self.is_whole() {
            true => {
                let ago = self.tau() - whole::time(whole::ticks(self.tau()));
                match self.is_real_moon(h.body.look) || woken.is_some() {
                    true => self.earlier_at_planet(put, ago),
                    false => Moon {
                        r: put.r - put.v * ago,
                        ..put
                    },
                }
            }
            false => earlier(put, self.tau()),
        };
        let sun = 5.0 * (self.system().sun_radius + h.body.radius);
        let on_it = h.onto.is_some() && still && h.at.norm() < sun;
        // Also what was said to hit it: there is to be time to go there.
        let id = h.id.unwrap_or(FIRST_NEW - 1);
        let told = told.filter(|a| a.id == id).map(|a| a.end);
        let hits = matches!(told, Some(Coming::Hits { what: SUN, .. }));
        self.at_sun.dropped = (on_it || hits && self.is_whole()).then_some(put.id);
        if h.tray.is_some() || h.moon.is_some() {
            let Moon { id, r, v, .. } = put;
            self.put_with(Body { id, r, v, ..h.body }, woken);
            if let Some(k) = h.moon {
                let from = Who::Moon(k as u32);
                if !self.bodies_now().iter().any(|b| b.id == id) {
                    self.flight.carried(from, d(h.start - h.at));
                } else if !still && self.flight.at() == from {
                    // Whoever stands beside it would see everything else fly away.
                    self.flight.back(&self.things);
                    self.rouse();
                }
            }
            return;
        }
        let Some(id) = h.id else {
            return self.put_with(self.as_body(&put, h.body.look), woken);
        };
        if !self.bodies_now().iter().any(|b| b.id == id) {
            return;
        }
        let Moon { r, v, .. } = put;
        let deeds = woken.into_iter().chain([Deed::Move { id, r, v }]);
        if !self.act_all(deeds.collect(), None) {
            self.flight.carried(Who::Run(id), d(h.start - h.at));
        } else if self.at_sun.dropped.is_some() {
            let who = self.called(id);
            let sun = self.called(SUN);
            let text = format!("{who} is falling into {sun}. Double-click {sun} to watch");
            self.say_for_a_while(super::say(&text));
        } else if self.is_whole() && !still && h.arrow.is_none() && self.flight.at() == Who::Run(id)
        {
            // Whoever stands beside it would see everything else fly away.
            self.flight.back(&self.things);
            self.rouse();
        }
    }

    /// `v`, bent a little if the hand is helped to hit something. If the last picture said
    /// what comes of it, it is that.
    fn helped(&self, h: &Held, v: Vec3, told: Option<&coming::Answer>) -> Vec3 {
        let at = self.target(h, v);
        let Some((target, push)) = at else {
            return v;
        };
        let bend = |v: Vec3| {
            let (all, id) = self.all_with(h, v, Some(target));
            hitting::help(&all, id, target, push)
        };
        let told = told.filter(|a| a.id == h.id.unwrap_or(FIRST_NEW - 1));
        let same = coming::Coming::as_told(told, v, at, bend);
        same.or_else(|| bend(v)).unwrap_or(v)
    }

    /// Everything, with `h` let go now with the speed `v`, and its number. `at`: with that one
    /// too, if it is a moon that is no body yet.
    fn all_with(&self, h: &Held, v: Vec3, at: Option<u32>) -> (System, u32) {
        let mut all = all_of(self.run.belt().heavies(), self.tau());
        all.list.extend(at.and_then(|id| self.moon_asked(id)));
        let id = h.id.unwrap_or(FIRST_NEW - 1);
        let b = Body {
            id,
            r: h.at,
            v,
            ..h.body
        };
        match all.list.iter_mut().find(|x| x.id == id) {
            Some(x) => *x = b,
            None => all.list.push(b),
        }
        (all, id)
    }

    // ------------------------------------------------------------- what will come

    /// Ask what would become of what is in the hand if it was let go now.
    pub(super) fn look_ahead(&mut self) {
        let Some(h) = self.held.as_ref().filter(|h| h.moved && self.is_whole()) else {
            return;
        };
        let comes = self.thrown_now(h);
        let Some((v, still)) = comes.filter(|_| !h.home && !self.will_be_middle(h)) else {
            return self.coming.hush();
        };
        let at = self.target(h, v).filter(|_| !still);
        let on = match still {
            true => h.into,
            false => self.aimed(h, v).map(|a| a.0),
        };
        let (all, id) = self.all_with(h, v, on);
        self.coming.ask(all, id, at);
    }

    /// That in words.
    fn coming_text(&self, about: u32, end: Coming) -> Option<(String, bool)> {
        let what = self.called(about);
        Some(match end {
            Coming::Open => return None,
            // Nothing is there that it could go round.
            Coming::Round { .. } if about == SUN && self.is_own() && self.is_middle_empty() => {
                return None;
            }
            Coming::Round { days } => (format!("Goes round {what} in {}", span_text(days)), false),
            Coming::Hits {
                what, days, speed, ..
            } => {
                let (what, speed) = (self.called(what), speed_text(speed));
                (
                    format!("Hits {what} in {} at {speed}", span_text(days)),
                    true,
                )
            }
            Coming::Loses { what, days } => {
                let what = self.called(what);
                (format!("Leaves {what} in {}", span_text(days)), true)
            }
            Coming::Leaves { days } => {
                let whole = if self.is_own() {
                    ""
                } else {
                    " the solar system"
                };
                let text = format!("Leaves{whole}. Gone in {}", span_text(days));
                (text, true)
            }
        })
    }

    /// The line and the words, over the picture and under the panels.
    pub(super) fn show_coming(&mut self, ctx: &egui::Context, view: &View) {
        self.told = None;
        let Some(h) = self.held.as_ref().filter(|h| h.moved && !h.home) else {
            return;
        };
        let ppp = ctx.pixels_per_point();
        let painter = ctx.layer_painter(egui::LayerId::background());
        let point = |r: DVec3| {
            let [x, y, _] = view.place(r)?;
            Some(Pos2::new(x as f32 / ppp, y as f32 / ppp))
        };
        let id = h.id.unwrap_or(FIRST_NEW - 1);
        // An arrow stays when the hand rests, so there the last answer may come late. A
        // throw is let go on the move, and what is said then has to be true of it.
        let shown = match h.arrow {
            Some(_) => self.coming.answer(),
            None => self.coming.answer_that_holds(),
        };
        let shown = shown.filter(|a| a.id == id);
        self.told.clone_from(&shown);
        if let Some(a) = &shown {
            let about = match a.about {
                SUN => DVec3::ZERO,
                id => match self.things.iter().find(|t| t.who == moons::who_of(id)) {
                    Some(t) => t.r,
                    None => DVec3::ZERO,
                },
            };
            let every = a.line.len().div_ceil(PIECES).max(1);
            let last = a.line.last().copied();
            let some = a.line.iter().copied().step_by(every).chain(last);
            let mut piece: Vec<Pos2> = vec![];
            let bad = matches!(a.end, Coming::Hits { .. });
            let tone = if bad {
                Color32::from_rgb(255, 138, 96)
            } else {
                GOLD
            };
            let draw = |piece: &mut Vec<Pos2>| {
                let line = std::mem::take(piece);
                if line.len() > 1 {
                    let dark = Stroke::new(3.5, Color32::from_black_alpha(130));
                    painter.add(Shape::line(line.clone(), dark));
                    painter.add(Shape::line(line, Stroke::new(1.6, tone)));
                }
            };
            for r in some {
                match point(about + d(r)) {
                    Some(p) => piece.push(p),
                    None => draw(&mut piece),
                }
            }
            draw(&mut piece);
            if let Some(p) = last.filter(|_| bad).and_then(|r| point(about + d(r))) {
                painter.circle_stroke(p, 7.0, Stroke::new(2.0, tone));
            }
        }
        let Some(at) = point(d(h.at)) else { return };
        if let Some(tip) = h.arrow.and_then(|a| point(d(a.0))) {
            painter.arrow(
                at,
                tip - at,
                Stroke::new(5.0, Color32::from_black_alpha(140)),
            );
            painter.arrow(at, tip - at, Stroke::new(2.4, Color32::WHITE));
        }
        let text = shown.and_then(|a| self.coming_text(a.about, a.end));
        // Until it is known what comes of it.
        let how = match (h.arrow, h.sticky) {
            _ if self.will_be_middle(h) => "It will be the star in the middle",
            (Some(_), _) => "Let go to push it that way",
            (_, true) => "Click where it is to go",
            _ => "Let go on the move to throw it",
        };
        let (text, bad) = text.unwrap_or((how.into(), false));
        let tone = match bad {
            true => Color32::from_rgb(255, 178, 140),
            false => Color32::from_rgb(236, 232, 222),
        };
        let galley = painter.layout_no_wrap(text, FontId::proportional(16.0), tone);
        let room = ctx.content_rect().shrink(8.0);
        let mut to = at + egui::vec2(-0.5 * galley.size().x, 26.0);
        to.x = to.x.clamp(
            room.left(),
            (room.right() - galley.size().x).max(room.left()),
        );
        // Not over the words at the bottom.
        if to.y + galley.size().y > room.bottom() - WORDS {
            to.y = at.y - 26.0 - galley.size().y;
        }
        to.y = to.y.clamp(room.top(), room.bottom() - galley.size().y);
        let back = egui::Rect::from_min_size(to, galley.size()).expand2(egui::vec2(10.0, 5.0));
        painter.rect_filled(back, 5.0, Color32::from_black_alpha(215));
        painter.galley(to, galley, tone);
    }

    /// Mass of what waits to be thrown.
    pub(super) fn star_mass(&self) -> f64 {
        let copied = self.copied.filter(|c| c.look == self.kind);
        let own = || World::of(self.kind).map_or(self.star, |w| w.gm());
        copied.map_or_else(own, |c| c.gm)
    }
}

/// Whether it shines by itself.
pub fn is_star(b: &Body) -> bool {
    !moons::is_world(b.look) || b.gm >= cosmos_reference::system::SHINES
}

/// All of `h`, which may be of a run of an earlier version.
pub fn all_of(h: &cosmos_reference::belt::Heavies, tau: f64) -> System {
    match h.all_at(tau) {
        Some((all, _)) => all,
        None => {
            let list = h.shown(tau).iter().map(body).collect();
            System::new(1.0, whole::SUN_RADIUS, list)
        }
    }
}
