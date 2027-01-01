//! The hand: it takes a moon from the ring or from the bottom of the picture, and lets
//! it go. Still, and the moon gets a round orbit. On the move, and it flies. Over the
//! bottom, and it is put away. Time waits meanwhile.
//!
//! A drag does it, and so do two clicks, for touchpads: one takes a thing from the
//! bottom, the next one lets it go. A click on a moon opens its card ([`crate::card`]).

use crate::aim::Sight;
use crate::card::{self, About, Card, Do, Shown};
use crate::deeds;
use crate::flick::Flick;
use crate::frame::{self, INK, InHand, Places, Then};
use crate::pace::Flies;
use crate::render::thrown::Line;
use crate::sim::MoonChange;
use crate::tray::{THINGS, USUAL};
use crate::{CLICK_POINTS, Gfx, MOON_DISC, flick_time, hud, orbit_path};
use cosmos_core::replay::{MOVE_R_MAX, MOVE_R_MIN, MoonMove};
use cosmos_core::scenario::{RING_R_MAX, RING_R_MIN};
use cosmos_gpu::compact::disc_radius;
use cosmos_reference::moons::{self, Moon};
use egui::{Align2, Color32, Pos2, Rect, Shape, Stroke, vec2};
use std::time::Instant;

/// The number of a moon from the bottom: no moon in a run ever has it.
pub const NEW: u32 = u32::MAX;

/// Which throws a run takes (ADR-037, ADR-038). This is the only place in which the hand
/// knows of limits. How hard the hardest flick is stands in `flick.rs`, and what a run
/// takes in the end is up to [`MoonMove`].
pub mod limits {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub enum Edge {
        Near,
        Far,
    }

    impl Edge {
        pub fn says(self) -> &'static str {
            match self {
                Self::Near => "No closer than this",
                Self::Far => "No farther than this",
            }
        }

        pub fn radius(self) -> f64 {
            match self {
                Self::Near => MOVE_R_MIN,
                Self::Far => MOVE_R_MAX,
            }
        }
    }

    /// `p`, or the nearest place straight out or in from there where a moon may be let
    /// go, and the edge that it then is at.
    pub fn place(p: [f64; 2]) -> ([f64; 2], Option<Edge>) {
        let r = p[0].hypot(p[1]);
        if r <= 1e-9 {
            return ([MOVE_R_MIN, 0.0], Some(Edge::Near));
        }
        let edge = match r {
            r if r < MOVE_R_MIN => Some(Edge::Near),
            r if r > MOVE_R_MAX => Some(Edge::Far),
            _ => None,
        };
        let k = r.clamp(MOVE_R_MIN, MOVE_R_MAX) / r;
        ([p[0] * k, p[1] * k], edge)
    }

    /// The motion of a moon of `mass` that is let go at `pos` with `push`, and the share
    /// of the push that it gets.
    pub fn throw(pos: [f64; 2], push: [f64; 2], mass: f64) -> (MoonMove, f64) {
        let round = MoonMove::circular(0, pos, mass);
        let m = MoonMove::thrown(0, pos, push, mass);
        let got = [0, 1].map(|k| m.vel[k] - round.vel[k]);
        let asked = push[0].hypot(push[1]);
        let share = match asked > 0.0 {
            true => got[0].hypot(got[1]) / asked,
            false => 1.0,
        };
        (m, share)
    }
}
use limits::Edge;

/// A moon in the hand (ADR-037, ADR-038).
#[derive(Clone, Debug)]
pub struct Drag {
    /// Which moon, or [`NEW`], and its mass.
    pub id: u32,
    pub mass: f64,
    /// Which of the [`THINGS`] it is, if it comes from the bottom.
    pub thing: Option<usize>,
    /// Where the moon would be put. Nowhere yet for one that was never over the ring.
    pub pos: Option<[f64; 2]>,
    /// The hand is past where a moon may be let go.
    pub edge: Option<Edge>,
    /// Moon minus pointer in the ring plane, so the moon does not jump.
    offset: [f64; 2],
    /// Pointer position of the press.
    from: (f64, f64),
    /// The pointer has moved enough to be a drag and not a click.
    pub started: bool,
    /// It was taken with a click, and the next one lets it go.
    pub sticky: bool,
    /// It is over the bottom, where moons are put away.
    pub home: bool,
    /// The pointer's recent motion: letting go while it moves is a throw.
    flick: Flick,
}

/// This far beside a moon a press is one on it, in points.
const REACH: f32 = 24.0;
/// A hand presses where the moon was when the eye saw it, or where it will be. So a moon
/// that moves is met this many seconds behind it, and before it. (Measured with a script
/// that is late too: research/notes/controls-2.md.)
const BEHIND: f32 = 0.5;
const AHEAD: f32 = 0.2;
/// While the screen asks for a moon it is easier to catch still.
const ASKED: f32 = 2.0;

/// A moon as the hand meets it.
#[derive(Clone, Copy, Debug)]
struct Meets {
    at: Pos2,
    /// Its radius, and how many points it goes in a second.
    r: f32,
    goes: egui::Vec2,
    /// Its name stands beside it.
    named: Option<Rect>,
}

impl Meets {
    /// The moon `m` while `speed` units of the ring's time go by in a second.
    fn new(m: &Moon, sight: &Sight, speed: f64, named: bool) -> Option<Self> {
        const SOON: f64 = 0.01;
        let r = [m.r.x, m.r.y];
        let at = sight.see_past_planet(r)?;
        let there = sight.see([r[0] + m.v.x * SOON, r[1] + m.v.y * SOON]);
        let goes = there.map_or(egui::Vec2::ZERO, |q| (q - at) * (speed / SOON) as f32);
        let large = sight.large(r, moons::disc_radius(m.gm));
        let named = named.then(|| {
            let (q, align) = beside(at, large, sight);
            align.anchor_size(q, vec2(52.0, 24.0))
        });
        Some(Self {
            at,
            r: large,
            goes,
            named,
        })
    }

    /// How far `p` is from it, as a hand means it.
    fn away(&self, p: Pos2) -> f32 {
        let (from, way) = (self.at - self.goes * BEHIND, self.goes * (BEHIND + AHEAD));
        let share = (p - from).dot(way) / way.length_sq().max(1e-9);
        let away = (from + way * share.clamp(0.0, 1.0)).distance(p) - self.r;
        match self.named {
            Some(name) if name.contains(p) => away.min(6.0),
            _ => away,
        }
    }
}

/// Which of the `moons` a press at `p` is meant for, while `speed` units of time go by in
/// a second: one that is no more than `reach` away, and not behind the planet.
fn meant<'a>(
    moons: &'a [Moon],
    (sight, speed, named): (&Sight, f64, bool),
    p: Pos2,
    reach: f32,
) -> Option<&'a Moon> {
    let away = |m| Some((Meets::new(m, sight, speed, named)?.away(p), m));
    let near = moons.iter().filter_map(away);
    let near = near.min_by(|a, b| a.0.total_cmp(&b.0))?;
    (near.0 <= reach).then_some(near.1)
}

/// Where the name of a moon at `at` goes: on the side away from the planet, or on the other
/// if there is no room for it.
fn beside(at: Pos2, r: f32, sight: &Sight) -> (Pos2, Align2) {
    let (wide, need) = (sight.size.0 / sight.ppp, r + 14.0 + 60.0);
    let right = at.x + need <= wide && (at.x >= 0.5 * wide || at.x < need);
    let (side, align) = match right {
        true => (1.0, Align2::LEFT_CENTER),
        false => (-1.0, Align2::RIGHT_CENTER),
    };
    (at + vec2(side * (r + 14.0), 0.0), align)
}

/// What becomes of a moon that is let go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LetGo {
    Nothing,
    /// It was a click on a moon.
    Chosen,
    Away(u32),
    /// And the share of the throw that it gets.
    Flies(MoonChange, f64),
}

impl Drag {
    /// Another moon of this mass, that the next click lets go.
    pub fn copy(mass: f64, from: (f64, f64)) -> Self {
        Self {
            mass,
            thing: None,
            started: true,
            sticky: true,
            home: false,
            ..Self::new(0, from)
        }
    }

    /// Take the thing `k` at the bottom.
    pub fn new(k: usize, from: (f64, f64)) -> Self {
        Self {
            id: NEW,
            mass: THINGS[k].mass,
            thing: Some(k),
            pos: None,
            edge: None,
            offset: [0.0; 2],
            from,
            started: false,
            sticky: false,
            home: true,
            flick: Flick::default(),
        }
    }

    /// Take a moon of the ring, with the pointer over `p` in its plane.
    pub fn of(moon: &Moon, from: (f64, f64), p: [f64; 2]) -> Self {
        Self {
            id: moon.id,
            mass: moon.gm,
            thing: None,
            pos: Some([moon.r.x, moon.r.y]),
            offset: [moon.r.x - p[0], moon.r.y - p[1]],
            home: false,
            ..Self::new(0, from)
        }
    }

    /// The pointer is at `mouse`, in pixels of which `ppp` make a point, over `p` in the
    /// ring's plane or beside it.
    pub fn carry(
        &mut self,
        mouse: (f64, f64),
        ppp: f64,
        at: &Places,
        p: Option<[f64; 2]>,
        now: f64,
    ) {
        let (dx, dy) = (mouse.0 - self.from.0, mouse.1 - self.from.1);
        self.started |= dx.hypot(dy) > CLICK_POINTS * ppp;
        let point = egui::pos2((mouse.0 / ppp) as f32, (mouse.1 / ppp) as f32);
        self.home = at.is_home(point);
        // Off the plane (above the horizon) the moon stays where it was.
        if let Some(p) = p {
            // The flick follows the pointer, also past the allowed range.
            let p = [p[0] + self.offset[0], p[1] + self.offset[1]];
            self.flick.add(now, p);
            let (pos, edge) = limits::place(p);
            (self.pos, self.edge) = (Some(pos), edge);
        }
    }

    /// The left button goes `down` or up. Whether that lets the moon go.
    pub fn button(&mut self, down: bool) -> bool {
        if self.sticky || down {
            return down;
        }
        // A click on a thing at the bottom takes it.
        let click = self.id == NEW && !self.started;
        self.sticky = click;
        self.started |= click;
        !click
    }

    /// What the hand adds to the round orbit. After a click it holds still.
    pub fn push(&self, now: f64) -> [f64; 2] {
        match self.pos {
            Some(pos) if !self.sticky => self.flick.push(now, pos, self.mass),
            _ => [0.0; 2],
        }
    }

    /// What letting go does now.
    pub fn let_go(&self, now: f64) -> LetGo {
        let &Self { id, mass, .. } = self;
        match self.pos {
            _ if !self.started => LetGo::Chosen,
            _ if self.home && id == NEW => LetGo::Nothing,
            _ if self.home => LetGo::Away(id),
            None => LetGo::Nothing,
            Some(pos) => {
                let push = self.push(now);
                let share = limits::throw(pos, push, mass).1;
                let change = match id {
                    NEW => MoonChange::Add { mass, pos, push },
                    _ => MoonChange::Throw { id, pos, push },
                };
                LetGo::Flies(change, share)
            }
        }
    }
}

/// Of a throw that gets less than this share of what the hand gave, the game says so.
const TOLD: f64 = 0.7;
const HARDEST: &str = "That is as hard as a throw can be here.";
const FULL: &str = "Eight is the most there can be here. Put one away first.";
const WATCHED: &str = "This is a saved run. It can only be watched.";

impl Gfx {
    /// The places at the bottom of the picture, in points.
    pub(crate) fn places(&self) -> Places {
        Places::on(self.egui_ctx.content_rect())
    }

    /// The pointer, in points.
    pub(crate) fn points(&self) -> Pos2 {
        let ppp = f64::from(self.egui_ctx.pixels_per_point());
        egui::pos2((self.mouse.0 / ppp) as f32, (self.mouse.1 / ppp) as f32)
    }

    /// The thing at the bottom that the pointer is on.
    fn thing_at_pointer(&self) -> Option<usize> {
        let p = self.points();
        let seen = !self.display.show_hud && !self.display.bare;
        let top = self.egui_ctx.layer_id_at(p) == Some(frame::things_layer());
        self.places().thing_at(p).filter(|_| seen && top)
    }

    /// Whether a moon can be added now. Says why not.
    fn has_room(&mut self) -> bool {
        if self.clock.seeking() || self.enc.is_some() || self.qualify.is_some() {
            return false;
        }
        let full = self.clock.is_full();
        let why = match self.clock.is_playback() {
            true => Some(WATCHED),
            false => full.then_some(FULL),
        };
        if let Some(why) = why {
            self.display.front.say(why, None);
            return false;
        }
        self.clock.can_add_moon()
    }

    /// Take the thing `k` from the bottom, or say why not.
    fn take(&mut self, k: usize) -> bool {
        if !self.has_room() {
            return false;
        }
        self.end_aim(false);
        self.display.front.hush();
        self.display.front.card = None;
        self.drag = Some(Drag::new(k, self.mouse));
        true
    }

    /// The key for it: a moon is in the hand until the next click.
    pub(crate) fn take_by_key(&mut self) {
        if self.drag.is_none() && self.take(USUAL) {
            self.drag_to_pointer();
            if let Some(d) = self.drag.as_mut() {
                d.button(false);
            }
            self.hold_time();
        }
    }

    /// The left button. Whether that was about something in the hand.
    pub(crate) fn hand_button(&mut self, down: bool, over_ui: bool) -> bool {
        if self.drag.is_some() {
            let home = self.places().is_home(self.points());
            // The other buttons at the bottom work while a moon is in the hand.
            if down && over_ui && !home {
                return true;
            }
            self.drag_to_pointer();
            if self.drag.as_mut().is_some_and(|d| d.button(down)) {
                self.end_drag(true);
            }
            return true;
        }
        if !down {
            return false;
        }
        match self.thing_at_pointer() {
            Some(k) => _ = self.take(k),
            None if over_ui => return false,
            None if let Some(id) = self.arrow_at_pointer() => {
                self.pull_arrow(id);
                return true;
            }
            None => self.drag = self.drag_from_pointer(),
        }
        if let Some(d) = self.drag.as_ref().filter(|d| d.id != NEW) {
            self.clock.selected = d.id;
            self.display.front.hush();
        }
        self.hold_time();
        self.drag.is_some()
    }

    /// Time waits for a moon in the hand, as soon as it is more than a press on a thing.
    pub(crate) fn hold_time(&mut self) {
        let holds = |d: &Drag| d.id != NEW || d.started;
        let sizing = self.display.front.card.as_ref().is_some_and(Card::holds);
        self.clock.held = sizing || self.drag.as_ref().is_some_and(holds);
    }

    /// Units of the ring's time that go by in a second.
    fn time_goes(&self) -> f64 {
        let clock = &self.clock;
        if clock.paused || clock.held || clock.seeking() {
            return 0.0;
        }
        let slow = clock.slow.active().unwrap_or(f64::INFINITY);
        clock.speed.min(slow) * std::f64::consts::TAU
    }

    /// The moon that a press at the pointer is meant for.
    fn moon_at_pointer(&self) -> Option<Moon> {
        let moons = self.clock.sim().shown_moons(self.clock.tau());
        let (sight, speed) = (self.sight_in_points(), self.time_goes() * self.clock.hand);
        let named = self.display.front.names;
        let asked = self.display.guide.as_ref();
        let asked = asked.is_some_and(|g| g.asks_for_the_moon());
        let reach = REACH * if asked { ASKED } else { 1.0 };
        meant(&moons, (&sight, speed, named), self.points(), reach).copied()
    }

    /// The moon whose arrow the pointer is on.
    fn arrow_at_pointer(&self) -> Option<u32> {
        let shown = self.display.front.chosen.filter(|_| self.has_arrow())?;
        let on = card::on_arrow(&shown, &self.sight_in_points(), self.points());
        on.then_some(shown.moon.id)
    }

    /// Whether the chosen moon can be pushed by its arrow.
    pub(crate) fn has_arrow(&self) -> bool {
        self.drag.is_none() && self.aim.is_none() && self.clock.can_move_moon()
    }

    /// A press that was about nothing in the hand ends where it began: a click on the
    /// picture.
    pub(crate) fn clicked(&mut self) {
        let front = &self.display.front;
        if self.display.show_hud || self.display.bare || self.enc.is_some() {
            return;
        }
        let had = front.card.as_ref().map(|c| c.about);
        let about = match self.moon_at_pointer() {
            Some(m) => Some(About::Moon(m.id)),
            None => self.place_at_pointer(),
        };
        self.choose(about, had);
    }

    /// The planet or the ice, if the pointer is on one of them.
    fn place_at_pointer(&self) -> Option<About> {
        let (sight, p) = (self.sight_in_points(), self.points());
        let middle = sight.see([0.0; 2])?;
        if middle.distance(p) < sight.large([0.0; 2], sight.planet) {
            return Some(About::Planet);
        }
        let (vp, size) = self.view();
        let [x, y] = crate::camera::ring_plane(vp, self.mouse, size)?;
        let r = x.hypot(y);
        let ice = (RING_R_MIN - 0.02..RING_R_MAX + 0.02).contains(&r);
        ice.then_some(About::Ice)
    }

    /// Something was clicked, while there was a card about `had`.
    fn choose(&mut self, about: Option<About>, had: Option<About>) {
        const TWICE: f64 = 0.45;
        let (now, at) = (flick_time(), self.points());
        let last = std::mem::replace(&mut self.last_click, about.map(|a| (a, now)));
        let twice = last.is_some_and(|(a, t)| Some(a) == about && now - t < TWICE);
        self.display.front.card = None;
        match about {
            Some(About::Moon(id)) if twice => self.go_there(id),
            Some(About::Ice) if twice => self.see_the_ice(),
            // With a card open a click beside it only closes that.
            Some(a) if had.is_none_or(|h| h != a && matches!(a, About::Moon(_))) => {
                self.display.front.chose |= matches!(a, About::Moon(_));
                self.display.front.card = Some(Card::new(a, at));
                if let About::Moon(id) = a {
                    self.clock.selected = id;
                }
            }
            _ => {}
        }
    }

    /// What the card at a moon asks for.
    pub(crate) fn do_with_moon(&mut self, what: Do) {
        match what {
            Do::GoThere(id) => self.go_there(id),
            Do::Push(id) => self.aim_by_click(id),
            Do::PutAway(id) => self.put_away(id),
            Do::Copy(id) => {
                let moons = self.clock.sim().shown_moons(self.clock.tau());
                let moon = moons.iter().find(|m| m.id == id);
                if let Some(mass) = moon.map(|m| m.gm)
                    && self.has_room()
                {
                    self.display.front.hush();
                    self.drag = Some(Drag::copy(mass, self.mouse));
                    self.drag_to_pointer();
                }
            }
            Do::Weigh(id, mass) => {
                self.clock.pending_moons.push(MoonChange::Mass { id, mass });
                self.hold_time();
            }
        }
    }

    pub(crate) fn put_away(&mut self, id: u32) {
        if !self.clock.can_move_moon() {
            return;
        }
        self.display.front.card = None;
        self.clock.pending_moons.push(MoonChange::Remove { id });
        let text = format!("{} is put away.", deeds::name(id));
        self.display.front.say(text, Some(Then::Undo));
    }

    /// The drag a press at the pointer would start, if the pointer is on a moon and the
    /// moon may be moved.
    pub(crate) fn drag_from_pointer(&self) -> Option<Drag> {
        if !self.clock.can_move_moon() || self.enc.is_some() || self.qualify.is_some() {
            return None;
        }
        let moon = self.moon_at_pointer()?;
        let (vp, size) = self.view();
        let p = crate::camera::ring_plane(vp, self.mouse, size)?;
        Some(Drag::of(&moon, self.mouse, p))
    }

    /// How the scene is seen, for the pointer.
    fn sight_in_points(&self) -> Sight {
        Sight {
            ppp: self.egui_ctx.pixels_per_point(),
            ..self.sight()
        }
    }

    pub(crate) fn drag_to_pointer(&mut self) {
        let (vp, size) = self.view();
        let p = crate::camera::ring_plane(vp, self.mouse, size);
        let (at, ppp) = (self.places(), f64::from(self.egui_ctx.pixels_per_point()));
        if let Some(d) = self.drag.as_mut() {
            d.carry(self.mouse, ppp, &at, p, flick_time());
        }
        self.hold_time();
    }

    /// End a drag: put the moon down, throw it or put it away, or leave it where it was.
    pub(crate) fn end_drag(&mut self, put: bool) {
        let Some(d) = self.drag.take() else { return };
        self.hold_time();
        let done = match put {
            true => d.let_go(flick_time()),
            false => LetGo::Nothing,
        };
        match done {
            LetGo::Nothing => {}
            LetGo::Chosen => {
                let had = self.display.front.card.as_ref().map(|c| c.about);
                match self.display.show_hud || self.display.bare {
                    true => {}
                    false => self.choose(Some(About::Moon(d.id)), had),
                }
            }
            LetGo::Away(id) => self.put_away(id),
            LetGo::Flies(change, share) => {
                self.clock.pending_moons.push(change);
                // Whoever lets something go wants to see it.
                self.clock.paused = false;
                self.hand.let_go();
                self.display.front.added |= d.id == NEW;
                if let Some(g) = self.display.guide.as_mut().filter(|_| d.id == NEW) {
                    g.took_another();
                }
                if share < TOLD {
                    self.display.front.say(HARDEST, None);
                }
            }
        }
    }

    /// Take the last deed back, or do `again` what was taken back.
    pub(crate) fn undo(&mut self, again: bool) {
        // Nor while the hand is on the slider of a card: what it lets go of would be gone.
        let slides = self.display.front.card.as_ref().is_some_and(|c| c.holds());
        if self.drag.is_some() || self.aim.is_some() || slides || self.door.is_leaving() {
            return;
        }
        let done = match again {
            false => self.clock.undo(&self.ctx),
            true => self.clock.do_again(&self.ctx),
        };
        if let Some(words) = done {
            match again {
                false => {
                    let text = format!("Undone: {words}");
                    let again = self.clock.has_undone().then_some(Then::DoAgain);
                    self.display.front.say(text, again);
                }
                true => self.display.front.hush(),
            }
            self.shows_another_moment();
        } else if self.turn_back_a_run(again) {
        } else if !again
            && !self.clock.seeking()
            && let Some(k) = self.clock.before_the_last_throw()
        {
            // Nothing was done here, but in the run there was: it is from a file, or
            // from an earlier visit.
            self.seek(k);
        }
    }

    /// The share of its speed that the hand leaves to time in this frame.
    pub(crate) fn hand_on_time(&mut self, dt: f64) -> f64 {
        const SOON: f64 = 0.01;
        let clock = &self.clock;
        let free = self.drag.is_none()
            && self.aim.is_none()
            && self.buttons == (false, false)
            && !clock.paused
            && !clock.held
            && clock.can_move_moon();
        let at = self.points();
        let mut flies: Vec<Flies> = Vec::new();
        if free {
            let sight = self.sight_in_points();
            let speed = self.time_goes();
            flies.extend(clock.sim().shown_moons(clock.tau()).iter().filter_map(|m| {
                let r = [m.r.x, m.r.y];
                let here = sight.see_past_planet(r)?;
                let there = sight.see([r[0] + m.v.x * SOON, r[1] + m.v.y * SOON])?;
                let away = here.distance(at) - sight.large(r, moons::disc_radius(m.gm));
                let goes = f64::from(here.distance(there)) / SOON * speed;
                Some((f64::from(away), goes))
            }));
        }
        self.hand
            .share(dt, (at.x.into(), at.y.into()), free, &flies)
    }

    /// Tell the picture and Saturn's window what the hand holds.
    pub(crate) fn show_hand(&mut self) {
        let at = self.points();
        let held = self.drag.as_ref().filter(|d| d.started || d.id == NEW);
        self.display.front.hand = held.map(|d| InHand {
            thing: d.thing,
            at,
            home: d.home || d.pos.is_none(),
        });
        self.door.hand = self.moon_in_hand();
        self.outline.go(self.moon_meant(), Instant::now());
        self.door.outline = self.outline.line();
        self.display.front.aims = self.aim.is_some();
        self.show_chosen();
    }

    /// The moon that is held, or that a press would take hold of.
    fn moon_meant(&self) -> Option<u32> {
        if self.enc.is_some() || self.display.bare || self.aim.is_some() {
            return None;
        }
        if let Some((id, ..)) = self.moon_in_hand() {
            return Some(match id {
                NEW => self.clock.run.next_moon(),
                id => id,
            });
        }
        if let Some(d) = &self.drag {
            return Some(d.id).filter(|id| *id != NEW);
        }
        let over_ui =
            self.egui_ctx.egui_wants_pointer_input() || self.egui_ctx.is_pointer_over_egui();
        self.drag_from_pointer().filter(|_| !over_ui).map(|d| d.id)
    }

    /// What the picture shows of the moon whose card is open.
    fn show_chosen(&mut self) {
        self.hold_time();
        let front = &mut self.display.front;
        front.chosen = None;
        if self.display.show_hud {
            front.card = None;
        }
        let Some(card) = front.card.as_mut() else {
            return;
        };
        if self.clock.pending_moons.is_empty() {
            card.settle();
        }
        let (Some(id), sizing) = (card.moon(), card.sizing()) else {
            return;
        };
        let moons = self.clock.sim().shown_moons(self.clock.tau());
        let planet = self.clock.sim().two_body.gm_central;
        let sight = self.sight_in_points();
        self.display.front.chosen = moons.iter().find(|m| m.id == id).map(|m| {
            let gm = sizing.map_or(m.gm, |s| s.1);
            Shown::new(Moon { gm, ..*m }, &sight, planet)
        });
    }

    /// The moon in the hand as it is drawn: its number, its place and its mass.
    pub(crate) fn moon_in_hand(&self) -> Option<(u32, [f64; 2], f64)> {
        let Some(d) = self.drag.as_ref() else {
            // Its size is in the hand.
            let sizes = self.display.front.card.as_ref().and_then(Card::sizing);
            let shown = self.display.front.chosen.filter(|_| sizes.is_some())?;
            let m = shown.moon;
            return Some((m.id, [m.r.x, m.r.y], m.gm));
        };
        let d = Some(d).filter(|d| d.started)?;
        let shown = d.id != NEW || !d.home;
        shown.then_some((d.id, d.pos?, d.mass))
    }
}

/// The thin line around the moon that is held or pointed at: whose it is, and how much of it
/// there is. It comes and goes softly.
#[derive(Default)]
pub struct Outline {
    about: Option<u32>,
    much: f32,
    last: Option<Instant>,
}

impl Outline {
    /// Seconds in which it comes or goes.
    const SOFT: f32 = 0.15;

    pub fn line(&self) -> Line {
        self.about.map(|id| (id, self.much)).filter(|l| l.1 > 0.0)
    }

    fn go(&mut self, to: Option<u32>, now: Instant) {
        let last = self.last.replace(now).unwrap_or(now);
        let step = now.duration_since(last).as_secs_f32() / Self::SOFT;
        if to == self.about {
            let most = if to.is_some() { 1.0 } else { 0.0 };
            self.much = (self.much + step).min(most);
        } else {
            self.much -= step;
            if self.much <= 0.0 {
                (self.about, self.much) = (to, 0.0);
            }
        }
    }
}

/// `points` in the picture, in one piece or more: not where they are behind the planet, or
/// where something `hides` them.
pub fn seen(points: &[[f64; 2]], sight: &Sight, hides: impl Fn(Pos2) -> bool) -> Vec<Vec<Pos2>> {
    let mut all = vec![Vec::new()];
    for p in points {
        match sight.see_past_planet(*p).filter(|p| !hides(*p)) {
            Some(p) => all.last_mut().expect("one").push(p),
            None => all.push(Vec::new()),
        }
    }
    all.retain(|run| run.len() > 1);
    all
}

/// The way that a moon would go.
pub fn white_way(p: &egui::Painter, way: &[Vec<Pos2>]) {
    for run in way {
        let dark = Stroke::new(4.2, Color32::from_black_alpha(120));
        p.add(Shape::line(run.clone(), dark));
        p.add(Shape::line(run.clone(), Stroke::new(2.2, Color32::WHITE)));
    }
}

/// The moon in the hand: the way it would go, and where it has to stop.
pub fn paint(ctx: &egui::Context, d: &Drag, sight: &Sight, planet: f64) {
    let Some(pos) = d.pos.filter(|_| d.started && !d.home) else {
        return;
    };
    let Some(at) = sight.see(pos) else { return };
    let r = sight.large(pos, f64::from(disc_radius(MOON_DISC, d.mass)));
    let p = ctx.layer_painter(egui::LayerId::background());
    let (m, _) = limits::throw(pos, d.push(flick_time()), d.mass);
    // It begins and ends at the ring round the moon, and does not cross that.
    let ring = |q: Pos2| q.distance(at) < r + 7.0;
    white_way(&p, &seen(&orbit_path(planet, &m, d.mass), sight, ring));
    p.circle_stroke(at, r + 7.0, Stroke::new(2.0, Color32::WHITE));
    let text = match (d.edge, d.sticky) {
        (Some(edge), _) => {
            let round = (0..=240).map(|k| {
                let (s, c) = (f64::from(k) / 240.0 * std::f64::consts::TAU).sin_cos();
                [edge.radius() * c, edge.radius() * s]
            });
            let round: Vec<_> = round.collect();
            let faint = Stroke::new(1.4, frame::PRESS.gamma_multiply(0.75));
            for run in seen(&round, sight, ring) {
                p.extend(Shape::dashed_line(&run, faint, 3.0, 5.0));
            }
            edge.says()
        }
        (None, true) => "Click to let go",
        (None, false) => return,
    };
    let over = at - vec2(0.0, r + 14.0);
    frame::soft(&p, over, Align2::CENTER_BOTTOM, text, 15.0, INK);
}

/// The names beside the moons, but not of the one that is `held`.
pub fn names(ctx: &egui::Context, moons: &[Moon], sight: &Sight, held: Option<u32>) {
    let p = ctx.layer_painter(egui::LayerId::background());
    // The buttons at the bottom have that place to themselves.
    let foot = Places::on(ctx.content_rect()).foot;
    for m in moons.iter().filter(|m| Some(m.id) != held) {
        let at = [m.r.x, m.r.y];
        let Some(q) = sight.see_past_planet(at) else {
            continue;
        };
        let r = sight.large(at, f64::from(disc_radius(MOON_DISC, m.gm)));
        let (q, align) = beside(q, r, sight);
        if foot.contains(q) {
            continue;
        }
        frame::soft(&p, q, align, &deeds::name(m.id), 14.0, INK);
    }
}

/// Whoever is quicker than this many seconds needs no sign.
const QUICK: f64 = 0.3;

/// A small arc that goes round each moon, at `moons` with their masses, that has waited for
/// the ring for so many `seconds`: it has been let go, and comes soon.
pub fn waiting(ctx: &egui::Context, moons: &[([f64; 2], f64)], seconds: f64, sight: &Sight) {
    if seconds < QUICK {
        return;
    }
    let p = ctx.layer_painter(egui::LayerId::background());
    let shown = ((seconds - QUICK) / 0.2).min(1.0) as f32;
    let turn = 3.5 * seconds;
    for &(pos, mass) in moons {
        let Some(at) = sight.see_past_planet(pos) else {
            continue;
        };
        let r = sight.large(pos, f64::from(disc_radius(MOON_DISC, mass))) + 6.0;
        let arc = (0..=16).map(|k| {
            let (sin, cos) = (turn + 0.11 * f64::from(k)).sin_cos();
            at + r * vec2(cos as f32, sin as f32)
        });
        let arc: Vec<_> = arc.collect();
        let dark = Stroke::new(3.4, Color32::from_black_alpha(110).gamma_multiply(shown));
        p.add(Shape::line(arc.clone(), dark));
        p.add(Shape::line(
            arc,
            Stroke::new(1.6, INK.gamma_multiply(0.8 * shown)),
        ));
    }
}

/// The place of a moon in the hand, its orbit, how close to it tracers are marked, and
/// that in numbers.
pub type Numbers = ([f64; 2], Vec<[f64; 2]>, f64, String);

/// What the picture says with the panels open.
pub fn numbers(d: &Drag, planet: f64) -> Option<Numbers> {
    let pos = d.pos.filter(|_| d.started && !d.home)?;
    let (m, _) = limits::throw(pos, d.push(flick_time()), d.mass);
    let (a, e) = m.shape(d.mass).unwrap_or((m.radius(), 0.0));
    let far = m.close.hill_distance(m.radius(), a, e);
    let factor = cosmos_core::replay::ENCOUNTER_HILL_FACTOR;
    let limit = factor * crate::sim::hill_radius(d.mass, far);
    let text = hud::drag_text(&m, d.mass, limit);
    Some((pos, orbit_path(planet, &m, d.mass), limit, text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_core::replay::{Header, Receipt, Recorder};

    const SCREEN: egui::Rect = egui::Rect {
        min: Pos2::ZERO,
        max: egui::pos2(1280.0, 720.0),
    };

    /// A hand over a ring that is seen straight from above, 300 points for its radius,
    /// around the middle of the picture.
    struct Table {
        d: Drag,
        at: Places,
        now: f64,
        ppp: f64,
    }

    fn over(p: Pos2) -> [f64; 2] {
        let c = SCREEN.center();
        [f64::from(p.x - c.x) / 300.0, f64::from(c.y - p.y) / 300.0]
    }

    impl Table {
        fn new(d: impl Fn((f64, f64)) -> Drag, from: Pos2, ppp: f64) -> Self {
            Self {
                d: d((f64::from(from.x) * ppp, f64::from(from.y) * ppp)),
                at: Places::on(SCREEN),
                now: 0.0,
                ppp,
            }
        }

        /// To `to` in `seconds`, with a move every 10 ms.
        fn go(&mut self, from: Pos2, to: Pos2, seconds: f64) {
            let n = (seconds * 100.0) as u32;
            for k in 1..=n {
                let p = from + (to - from) * (k as f32 / n as f32);
                self.now += 0.01;
                let mouse = (f64::from(p.x) * self.ppp, f64::from(p.y) * self.ppp);
                let (at, now) = (self.at, self.now);
                self.d.carry(mouse, self.ppp, &at, Some(over(p)), now);
            }
        }
    }

    const MOON: Pos2 = egui::pos2(850.0, 360.0);

    fn moon() -> Moon {
        let r = over(MOON);
        Moon::circular(3, 1e-5, cosmos_core::Vec3::new(r[0], r[1], 0.0), 1.0)
    }

    fn run() -> Recorder {
        Recorder::new(Header::ring(12, 512).unwrap(), Receipt::default()).unwrap()
    }

    /// The line around a moon comes and goes softly, and never jumps to another one.
    #[test]
    fn the_line_around_a_moon_is_soft() {
        let mut line = Outline::default();
        let mut now = Instant::now();
        let mut last: Line = None;
        let mut most = [0.0f32; 2];
        for to in [None, Some(1), Some(2), None] {
            for _ in 0..30 {
                now += std::time::Duration::from_millis(16);
                line.go(to, now);
                let is = line.line();
                let much = |l: Line, id| l.filter(|l| l.0 == id).map_or(0.0, |l| l.1);
                for id in [1, 2] {
                    assert!((much(is, id) - much(last, id)).abs() < 0.12);
                    let most = &mut most[id as usize - 1];
                    *most = most.max(much(is, id));
                }
                last = is;
            }
            assert_eq!(last, to.map(|id| (id, 1.0)));
        }
        assert_eq!(most, [1.0; 2]);
    }

    /// From the bottom into the ring: let go still and it orbits, on the move and it
    /// flies, over the bottom and nothing was taken. On any screen.
    #[test]
    fn a_thing_from_the_bottom_orbits_flies_or_goes_back() {
        for (ppp, k) in [(1.0, 0), (1.0, 1), (1.0, 2), (1.5, 1)] {
            let from = Places::on(SCREEN).things[k].center();
            assert_eq!(Places::on(SCREEN).thing_at(from), Some(k));
            let there = egui::pos2(640.0, 180.0);
            let mut t = Table::new(|p| Drag::new(k, p), from, ppp);
            t.go(from, there, 0.5);
            assert!(!t.d.home && t.d.button(false));
            // It has rested in the hand.
            let LetGo::Flies(MoonChange::Add { mass, pos, push }, share) = t.d.let_go(t.now + 0.2)
            else {
                panic!("{:?}", t.d);
            };
            assert_eq!((mass, push, share), (THINGS[k].mass, [0.0; 2], 1.0));
            assert!(
                (pos[1] - 0.6).abs() < 1e-6 && pos[0].abs() < 1e-6,
                "{pos:?}"
            );

            // On the move.
            t.now += 0.2;
            let past = there - vec2(60.0, 0.0);
            t.go(there, past, 0.1);
            let LetGo::Flies(MoonChange::Add { pos, push, .. }, _) = t.d.let_go(t.now) else {
                panic!("{:?}", t.d);
            };
            assert!(push[0] < -0.05 && push[1].abs() < 1e-3, "{push:?}");
            let vel = limits::throw(pos, push, 1e-5).0.vel;
            run().place_moon(pos, vel).unwrap();

            // And back down.
            t.go(past, from + vec2(20.0, 5.0), 0.3);
            assert!(t.d.home);
            assert_eq!(t.d.let_go(t.now), LetGo::Nothing);
        }
    }

    /// For a touchpad: a click takes a thing, the next one lets it go, and always onto a
    /// round orbit, however fast the finger is.
    #[test]
    fn a_click_takes_a_thing_and_the_next_lets_it_go() {
        let from = Places::on(SCREEN).things[1].center();
        let mut t = Table::new(|p| Drag::new(1, p), from, 1.5);
        t.go(from, from + vec2(3.0, 2.0), 0.1);
        assert!(!t.d.started && !t.d.button(false), "it stays in the hand");
        assert!(t.d.sticky && t.d.started);
        t.go(from, egui::pos2(640.0, 180.0), 0.05);
        assert!(!t.d.button(false) && t.d.button(true));
        let LetGo::Flies(MoonChange::Add { push, .. }, _) = t.d.let_go(t.now) else {
            panic!("{:?}", t.d);
        };
        assert_eq!(push, [0.0; 2]);
        // A second click where it lay puts it back.
        let mut t = Table::new(|p| Drag::new(1, p), from, 1.0);
        assert!(!t.d.button(false));
        t.go(from, from, 0.02);
        assert!(t.d.button(true));
        assert_eq!(t.d.let_go(t.now), LetGo::Nothing);
    }

    /// A moon of the ring: a click only chooses it, a drag moves it without a jump, and
    /// over the bottom it is put away.
    #[test]
    fn a_moon_is_chosen_moved_or_put_away() {
        let press = MOON + vec2(4.0, 0.0);
        let mut t = Table::new(|p| Drag::of(&moon(), p, over(press)), press, 1.0);
        t.go(press, press + vec2(4.0, 3.0), 0.1);
        assert!(t.d.button(false));
        assert_eq!(t.d.let_go(t.now), LetGo::Chosen);
        let to = MOON + vec2(-20.0, -100.0);
        t.go(press, to, 0.3);
        let LetGo::Flies(change, share) = t.d.let_go(t.now + 0.2) else {
            panic!("{:?}", t.d);
        };
        let MoonChange::Throw { id: 3, pos, push } = change else {
            panic!("{change:?}");
        };
        let want = over(to - vec2(4.0, 0.0));
        assert!((pos[0] - want[0]).hypot(pos[1] - want[1]) < 1e-6);
        assert_eq!((push, share), ([0.0; 2], 1.0));
        t.go(to, Places::on(SCREEN).things[0].center(), 0.3);
        assert_eq!(t.d.let_go(t.now), LetGo::Away(3));
        // The line of time is the bottom too.
        t.go(to, egui::pos2(1200.0, 715.0), 0.3);
        assert_eq!(t.d.let_go(t.now), LetGo::Away(3));
    }

    fn sight(camera: &crate::Camera, ppp: f32) -> Sight {
        let size = (1366.0, 768.0);
        Sight {
            view: camera.matrices(size.0 / size.1).0,
            eye: camera.eye(),
            size,
            ppp,
            planet: moons::PLANET_DISC,
        }
    }

    fn round(id: u32, x: f64) -> Moon {
        Moon::circular(id, 1e-5, cosmos_core::Vec3::new(x, 0.0, 0.0), 1.0)
    }

    /// All of a moon's disc can be grabbed, however large it looks, and a bit around
    /// it. A press farther away turns the view.
    #[test]
    fn a_near_miss_still_grabs_the_moon() {
        let all = [round(0, 0.8), round(1, 0.65)];
        for (distance, ppp) in [(2.6, 1.0), (0.5, 1.0), (0.5, 1.5)] {
            let mut camera = crate::Camera::new();
            camera.now.target = glam::Vec3::new(0.8, 0.0, 0.0);
            camera.now.distance = distance;
            let sight = sight(&camera, ppp);
            let at = sight.see([0.8, 0.0]).unwrap();
            let disc = sight.large([0.8, 0.0], moons::disc_radius(1e-5));
            assert!((disc * ppp > 30.0) == (distance < 1.0), "{disc}");
            let still = (&sight, 0.0, false);
            let press = |away: f32| meant(&all, still, at + vec2(0.0, away), REACH).map(|m| m.id);
            assert_eq!([0.0, disc, disc + 23.0].map(press), [Some(0); 3]);
            assert_eq!(press(disc + 25.0), None);
            // Of two, the one whose disc is nearer.
            let other = sight.see([0.65, 0.0]).unwrap();
            let between = |part: f32| {
                let p = at + (other - at) * part;
                meant(&all, still, p, 1e9).map(|m| m.id)
            };
            assert_eq!([0.0, 0.4, 0.6, 1.0].map(between), [0, 0, 1, 1].map(Some));
            // At the edge of the picture its name stands on the other side.
            let wide = sight.size.0 / sight.ppp;
            for (x, on) in [
                (30.0, Align2::LEFT_CENTER),
                (wide - 30.0, Align2::RIGHT_CENTER),
            ] {
                assert_eq!(beside(egui::pos2(x, 90.0), 12.0, &sight).1, on);
            }
            // The name beside it is the moon too.
            let (name, side) = beside(at, disc, &sight);
            let name = side.anchor_size(name, vec2(80.0, 10.0)).center();
            let bare = meant(&all, still, name, REACH);
            assert_ne!(bare.map(|m| m.id), Some(0));
            let named = meant(&all, (&sight, 0.0, true), name, REACH);
            assert_eq!(named.map(|m| m.id), Some(0));
        }
    }

    /// One that flies is caught where the eye saw it half a second ago, and where
    /// the hand meant to meet it. Beside its way a press turns the view, as ever.
    #[test]
    fn a_moon_that_flies_is_caught_by_a_late_hand() {
        let sight = sight(&crate::Camera::new(), 1.0);
        let m = round(0, 0.7);
        // At the usual speed, and as slow as the hand makes it.
        let usual = std::f64::consts::TAU / crate::pace::ROUND;
        for speed in [usual, 0.25 * usual] {
            let at = |seconds: f64| {
                let a = seconds * speed * 0.7f64.powf(-1.5);
                sight.see([0.7 * a.cos(), 0.7 * a.sin()]).unwrap()
            };
            let press = |p| meant(&[m], (&sight, speed, false), p, REACH).is_some();
            let far = at(0.0).distance(at(-0.5));
            assert!(speed < usual || far > 40.0, "{far}");
            for late in [-0.35, -0.2, 0.0, 0.2] {
                assert!(press(at(late)), "{late}");
            }
            let way = (at(0.05) - at(-0.05)).normalized();
            let beside = at(0.0) + way.rot90() * (REACH + 14.0);
            assert!(!press(beside));
            assert!(!press(at(-0.5) - way * (REACH + 14.0)));
        }
    }

    /// One behind the planet cannot be seen, so a press there turns the view.
    #[test]
    fn a_moon_behind_the_planet_is_left_alone() {
        let press = |pitch: f32| {
            let mut camera = crate::Camera::new();
            camera.now = crate::camera::Pose {
                target: glam::Vec3::ZERO,
                yaw: 0.0,
                pitch,
                distance: 2.6,
            };
            // On the side of the planet where the moon is not.
            if camera.eye().x < 0.0 {
                camera.now.yaw = std::f32::consts::PI;
            }
            let sight = sight(&camera, 1.0);
            assert!(sight.eye.y.abs() < 1e-3, "{}", sight.eye);
            let at = sight.see([-0.6, 0.0]).unwrap();
            meant(&[round(0, -0.6)], (&sight, 0.0, false), at, REACH).is_some()
        };
        assert_eq!([0.1, 1.2].map(press), [false, true]);
    }

    /// Another one like it: in the hand from the start, until the next click, and put back
    /// at the bottom it was nothing.
    #[test]
    fn a_copy_goes_where_the_next_click_is() {
        let from = egui::pos2(300.0, 200.0);
        let mut t = Table::new(|p| Drag::copy(7e-5, p), from, 1.0);
        t.go(from, egui::pos2(640.0, 180.0), 0.05);
        assert!(!t.d.button(false) && t.d.button(true));
        let LetGo::Flies(MoonChange::Add { mass, push, .. }, _) = t.d.let_go(t.now) else {
            panic!("{:?}", t.d);
        };
        assert_eq!((mass, push), (7e-5, [0.0; 2]));
        t.go(from, Places::on(SCREEN).things[1].center(), 0.2);
        assert_eq!(t.d.let_go(t.now), LetGo::Nothing);
    }

    /// Past the edge the moon stays at it, and the picture says which one that is. The
    /// hardest throw is one that a run takes.
    #[test]
    fn whatever_the_hand_does_is_something_that_a_run_takes() {
        for i in 0..200 {
            let a = i as f64 * 0.7;
            for r in [0.0, 1e-12, 0.1, 0.45, 0.7, 1.0, 3.0, 1e6] {
                let (p, edge) = limits::place([r * a.cos(), r * a.sin()]);
                run().move_moon(p).unwrap();
                match edge {
                    Some(e) => {
                        assert!((p[0].hypot(p[1]) - e.radius()).abs() < 1e-9);
                        assert_eq!(e == Edge::Near, r < 0.5, "{r}");
                    }
                    None => assert!((p[0] - r * a.cos()).abs() < 1e-12),
                }
                let (m, share) = limits::throw(p, [3.0 * a.sin(), 2.0], 1e-5);
                run().place_moon(m.pos, m.vel).unwrap();
                assert!(share < TOLD);
            }
        }
        assert_eq!(limits::throw([0.7, 0.0], [0.0; 2], 1e-5).1, 1.0);
        let gentle = limits::throw([0.7, 0.0], [0.0, 0.1], 1e-5).1;
        assert!((gentle - 1.0).abs() < 1e-9, "{gentle}");
    }
}
