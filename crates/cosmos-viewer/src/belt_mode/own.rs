//! A system of the player's own (research/notes/own-system.md; `--own-system` begins there): a
//! star, nothing else, and what is put in. The hand, the card, undo and the line of time are
//! those of the planets. Here is what is different: what lies at the bottom, names, words,
//! the panel, the way there and back, and how the look of a thing changes.

use super::lot::One;
use super::*;
use crate::frame::{FAINT, INK};
use crate::render::planet_draw::Face;
use cosmos_core::belt_run::{Event, GHOST, least_radius};
use cosmos_reference::own::{self, Told, Way};
use cosmos_reference::planets::date_at;
use cosmos_reference::satellites::{SATELLITES, look};
use cosmos_reference::system::Met;
use egui::{Color32, FontId, Pos2, Rect, Shape, Stroke, vec2};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

/// The file's name unless the player gives another.
pub const FILE: &str = "my-system.cosmosbelt";
/// 1 January 2000: the worlds begin turned as they were then.
const FIRST_DAY: f64 = 2_451_545.0;
/// The largest radius that a record lets anything have.
const LARGEST: f64 = 0.5;
/// Pieces of a circle.
const ROUND: usize = 96;

/// What can be put in, by its size.
pub(super) const LOT: [One; 7] = [
    One {
        look: Look(4),
        name: "Moon",
        size: 20.0,
    },
    One {
        look: Look(5),
        name: "Mars",
        size: 26.0,
    },
    One {
        look: Look(3),
        name: "Earth",
        size: 32.0,
    },
    One {
        look: Look(9),
        name: "Neptune",
        size: 38.0,
    },
    One {
        look: Look(7),
        name: "Saturn",
        size: 38.0,
    },
    One {
        look: Look(6),
        name: "Jupiter",
        size: 48.0,
    },
    One {
        look: Look::STAR,
        name: "Star",
        size: 50.0,
    },
];

const FIRST: &str = "Drag a world in from below. Let go, and it goes round the star.";
const NOTHING: &str = "There is nothing here now. Drag a star in from below, or press Undo.";
const THEN: &str = "Click a world to change it. Double-click it to go there: beside it you can \
                    give it a moon.";
const BESIDE: &str = "Drag a small one up from below and let go beside it: then it goes round it.";
pub(super) const HONEST: &str = "All of this is what you put in. How it moves is worked out as \
                                 for the real planets. The circles are how far three of those are \
                                 from our Sun.";
const REAL: [&str; 5] = [
    "Everything pulls at everything else, with its true mass, as the real planets do. From afar \
     a world is a dot, larger than it really is. What hits what goes by true sizes.",
    "What you let go still gets the speed that keeps it going round. Whether that lasts is up to \
     what else is there.",
    "Whatever you make a world look like, it stays as heavy as it was, and gets the size that \
     goes with that.",
    "Worlds of rock and moons break when they hit each other. Neptune, Saturn, Jupiter and stars \
     swallow what hits them.",
    "Left out: tides, how stars age, and that worlds are not quite round. The planets come \
     without their moons, and only the first Saturn has a ring.",
];
const GO: (&str, &str) = ("Your own system", "A star, and whatever you put there.");
const BACK: (&str, &str) = ("The real planets", "The solar system as it is today.");
const SURE: &str = "Click again to go. What you did here is not kept: Save it first, in the panel at the top left.";
const SURE_AGAIN: &str = "Once more, and you begin from nothing. What you did here is not kept: Save it first, in the panel at the top left.";
const SURE_OPEN: &str = "Click again to open it. What you did here is not kept: Save it first, in the panel at the top left.";
/// What a star that was put away has left behind: hardly anything.
const REST: &str = "what is left of the star";
/// To who pulls at the star in the middle.
const STAYS: &str = "This star stays in the middle: everything here is measured from it. Click it \
                     to change it.";

pub(super) struct Own {
    /// What the way back to the planets leads to.
    planets: Which,
    /// When somebody first wanted to go away from something they had done, and how.
    pub(super) asked: Option<(Ask, f64)>,
    /// A file was opened, and goes to its end by itself.
    ends: bool,
    /// What was done, as it is in a file: whoever goes away from that loses nothing.
    saved: Vec<Event>,
    /// The button went down on the star in the middle.
    pressed: bool,
    words: RefCell<Words>,
}

/// What everything is called and what was done, worked out once for each record.
#[derive(Default)]
struct Words {
    of: Vec<Event>,
    told: Vec<Told>,
    /// The names after so many events.
    after: Option<usize>,
    names: BTreeMap<u32, &'static str>,
}

impl Own {
    pub fn new(planets: Which) -> Self {
        Self {
            planets,
            asked: None,
            ends: false,
            saved: vec![],
            pressed: false,
            words: Default::default(),
        }
    }
}

/// Names live as long as the program: there are few, and the same ones again and again.
fn kept(name: String) -> &'static str {
    static ALL: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut all = ALL.lock().expect("no panic while a name is kept");
    if let Some(name) = all.get(name.as_str()) {
        return name;
    }
    let name: &'static str = Box::leak(name.into_boxed_str());
    all.insert(name);
    name
}

/// How many things the player has done.
pub(super) fn by_hand(events: &[Event]) -> usize {
    own::told(events).iter().map(|t| t.by_hand).sum()
}

/// The file in `folder` with a name as [`FILE`] or one that saving again makes of it, which was
/// written last.
fn newest(folder: &Path) -> Option<String> {
    let (stem, kind) = FILE.split_once('.')?;
    let ours = |name: &str| {
        let own = name.strip_suffix(kind).and_then(|n| n.strip_suffix('.'));
        let rest = own.and_then(|n| n.strip_prefix(stem));
        rest.is_some_and(|r| {
            let number = r.strip_prefix('-').map(|n| n.parse::<u32>());
            r.is_empty() || matches!(number, Some(Ok(_)))
        })
    };
    let all = std::fs::read_dir(folder).ok()?.flatten();
    let all = all.filter_map(|f| {
        let name = f.file_name().into_string().ok()?;
        let when = f.metadata().ok()?.modified().ok()?;
        ours(&name).then_some((when, name))
    });
    all.max().map(|f| f.1)
}

/// What a world can look like: the planets from the Sun, then the moons.
pub(super) fn looks() -> Vec<Look> {
    let planets = (1..=Look::LAST_PLANET.0).map(Look);
    planets.chain((0..SATELLITES.len()).map(look)).collect()
}

/// The ring of the small Saturn at the bottom, in `at`: the part before the globe, or the one
/// behind it.
pub(super) fn ring(p: &egui::Painter, at: Rect, before: bool, share: f32) {
    let r = 0.5 * at.width();
    let on = |a: f32| at.center() + egui::Vec2::new(1.75 * r * a.cos(), 0.42 * r * a.sin());
    let from = if before { 0.0 } else { std::f32::consts::PI };
    let part = (0..=24).map(|k| on(from + std::f32::consts::PI * k as f32 / 24.0));
    let color = Color32::from_rgb(206, 184, 142).gamma_multiply(0.85 * share);
    p.add(Shape::line(part.collect(), Stroke::new(0.32 * r, color)));
}

impl BeltMode {
    /// Whether this is a system that the player builds.
    pub fn is_own(&self) -> bool {
        self.run.record().is_own()
    }

    // ------------------------------------------------------------- names

    /// What has happened up to where the run is.
    fn happened(&self) -> &[Event] {
        &self.run.record().events()[..self.run.place().events]
    }

    /// What `f` makes of all names and of what was done.
    fn with_words<T>(&self, f: impl FnOnce(&Words) -> T) -> T {
        let events = self.run.record().events();
        let n = self.run.place().events.min(events.len());
        let mut words = self.own.words.borrow_mut();
        if words.of != events {
            *words = Words {
                of: events.to_vec(),
                told: own::told(events),
                ..Words::default()
            };
        }
        if words.after != Some(n) {
            let names = own::names(&events[..n]).into_iter();
            words.names = names.map(|(id, name)| (id, kept(name))).collect();
            words.after = Some(n);
        }
        f(&words)
    }

    /// What was done, for the line of time.
    pub fn own_told(&self) -> Vec<Told> {
        self.with_words(|w| w.told.clone())
    }

    fn own_name(&self, id: u32) -> &'static str {
        self.with_words(|w| w.names.get(&id).copied().unwrap_or("Something"))
    }

    /// What number `id` is called in a sentence.
    pub(super) fn own_called(&self, id: u32) -> String {
        let all = self.run.belt().heavies().all();
        if id == SUN && all.is_some_and(own::is_vacant) {
            return REST.into();
        }
        match self.own_name(id) {
            "Star" => "the star".into(),
            name @ ("Earth" | "Moon") => format!("the {name}"),
            name => name.replacen("A piece", "a piece", 1),
        }
    }

    /// What `met` fell into, if that was the middle.
    pub(super) fn met_in_the_middle(&self, met: &Met) -> String {
        match self.is_own() && met.sun <= 2.0 * GHOST {
            true => REST.into(),
            false => self.called(SUN),
        }
    }

    /// How `deed` is called when it is taken back, if there are other words for it here.
    pub(super) fn own_words(&self, deed: &Deed) -> Option<String> {
        let gone = |gm: f64| gm <= 2.0 * GHOST;
        match *deed {
            _ if !self.is_own() => None,
            Deed::Move { id: SUN, .. } => Some("the new star".into()),
            Deed::Mass {
                id: SUN, before, ..
            } if gone(before) => Some("the new star".into()),
            Deed::Mass { id: SUN, after, .. } if gone(after) => {
                Some(format!("putting {} away", self.called(SUN)))
            }
            _ => None,
        }
    }

    /// Give all their names and their sizes, and Saturn its face and its ring: of several the
    /// one that has looked like that for the longest time, for there is one ring.
    pub(super) fn own_things(&self, all: &mut [Thing], face: impl Fn(World) -> Option<Face>) {
        let bodies = self.system().list;
        let size = |id| bodies.iter().find(|b| b.id == id).map(|b| b.radius);
        let saturns = own::by_look(self.happened(), World::Saturn.look());
        let first = saturns.into_iter().find(|id| size(*id).is_some());
        for t in all {
            match t.who {
                Who::Sun => t.name = self.own_name(SUN),
                Who::Run(id) => {
                    t.name = self.own_name(id);
                    t.radius = size(id).unwrap_or(t.radius);
                    if Some(id) == first {
                        t.face = face(World::Saturn);
                    }
                }
                _ => {}
            }
        }
    }

    /// What all goes round, for the view and the circles: the star in the middle, or if that was
    /// put away the heaviest that is left.
    pub(super) fn finds_the_middle(&mut self) {
        let own = self.is_own();
        self.flight.many_stars = own;
        if own {
            let left = own::star_left(&self.system()).map(|b| Who::Run(b.id));
            self.flight
                .goes_round(left.unwrap_or(Who::Sun), &self.things);
        }
    }

    /// The day by which worlds are turned where there is no date.
    pub(super) fn day_drawn(&self) -> f64 {
        match self.is_own() {
            true => date_at(FIRST_DAY, self.run.place().tick, self.tau()),
            false => self.day,
        }
    }

    // ------------------------------------------------------------- putting in

    /// What `b` does if it is put in now: a star in a system without one is its middle.
    pub(super) fn puts(&self, b: &Body) -> Vec<Deed> {
        let all = self.run.belt().heavies().all();
        match all.filter(|_| self.is_new_middle(b.look)) {
            Some(all) => own::into_the_middle(all, b),
            None => {
                let of = self.copied_remnant(b);
                let of = of.map(|of| Deed::Remnant { id: b.id, of });
                [Deed::Add(*b)].into_iter().chain(of).collect()
            }
        }
    }

    /// Whether the star in the middle was put away.
    pub(super) fn is_middle_empty(&self) -> bool {
        own::is_vacant(&self.system())
    }

    /// Whether something of that look would become the middle of an own system, where it goes
    /// round nothing.
    pub(super) fn is_new_middle(&self, look: Look) -> bool {
        let all = self.run.belt().heavies().all();
        self.is_own() && look == Look::STAR && all.is_some_and(own::wants_a_star)
    }

    /// The button went down on nothing that can be taken: perhaps on the star in the middle.
    pub(super) fn presses_the_middle(&mut self, size: (u32, u32), scale: f64) {
        let on = |b: &Self| {
            let at = b.down.and_then(|at| b.point_at(at, size, scale));
            at == Some(Who::Sun)
        };
        self.own.pressed = self.is_own() && !self.is_at_sun() && on(self);
    }

    /// The pointer goes on from there. Whoever pulls at that star is told why it stays.
    pub(super) fn pulls_the_middle(&mut self, mouse: (f64, f64), scale: f64) {
        let went = |at: (f64, f64)| (at.0 - mouse.0).hypot(at.1 - mouse.1) > TWICE.1 * scale;
        if self.own.pressed && self.down.is_some_and(went) {
            self.own.pressed = false;
            self.say_for_a_while(STAYS.into());
        }
    }

    // ------------------------------------------------------------- the way there and back

    /// Who can go where, for the top of the screen.
    pub(super) fn own_way(&self) -> (&'static str, &'static str, bool) {
        let (text, hint) = if self.is_own() { BACK } else { GO };
        (text, hint, false)
    }

    /// Whether something was done here that is in no file.
    pub(super) fn is_unsaved(&self) -> bool {
        let events = self.run.record().events();
        !events.is_empty() && self.own.saved != events
    }

    /// `events` are in a file.
    pub(super) fn is_kept(&mut self, events: Vec<Event>) {
        self.own.saved = events;
    }

    /// Whether somebody has asked for `ask` twice, if what they did would be gone by it. The
    /// first time it is said that it takes two.
    fn asks_twice(&mut self, ask: Ask, text: &str) -> bool {
        let now = flick_time();
        let last = self.own.asked.take();
        if !self.is_unsaved() || last.is_some_and(|(a, t)| a == ask && now - t < LEAVE) {
            return true;
        }
        self.own.asked = Some((ask, now));
        self.say_for_a_while(text.into());
        false
    }

    /// Whether to begin again or to open a file now. To begin again among the planets takes one
    /// press, as ever.
    pub(super) fn is_sure(&mut self, ask: Ask) -> bool {
        let text = match ask {
            Ask::Open => SURE_OPEN,
            _ => SURE_AGAIN,
        };
        let at_once = !self.is_own() && ask == Ask::Again;
        at_once || self.maker.is_some() || self.asks_twice(ask, text)
    }

    /// That was clicked. What somebody has done here is gone then, so it takes two.
    pub(super) fn goes_own_way(&mut self) {
        let ask = Ask::Choose(match self.is_own() {
            true => self.own.planets,
            false => Which::Own,
        });
        if self.asks_twice(ask, SURE) {
            self.asked = Some(ask);
        }
    }

    /// Another kind of run is about to begin than there was: the camera is where it begins,
    /// and the file has the name that such a one has, unless it is the one that is `opened`.
    /// For an own system that is the newest there is: Open leads back to it, and saving gives
    /// it a name of its own.
    pub(super) fn comes_from_elsewhere(&mut self, to_own: bool, opened: bool) {
        if self.is_own() == to_own {
            return;
        }
        let mut flight = Flight::new();
        flight.ring = self.flight.ring.clone();
        self.flight = flight;
        (self.card, self.pushes, self.copied, self.tried) = (None, None, None, None);
        self.kind = Look::STAR;
        // What is said of a file was about the other one.
        self.file_status = None;
        if !opened {
            self.path = match to_own {
                true => newest(Path::new(".")).unwrap_or(FILE.into()),
                false => super::FILE.into(),
            };
        }
    }

    /// Nothing has happened yet, and time waits for the first thing.
    pub(super) fn waits_for_first(&mut self) {
        self.paused |= self.is_own() && self.run.record().events().is_empty();
    }

    /// Whoever opens their system wants it as they left it.
    pub(super) fn opens(&mut self, record: &Record) {
        self.own.ends = record.is_own() && !record.events().is_empty();
        self.own.saved = record.events().to_vec();
    }

    /// All is there: on to the end of the file.
    pub(super) fn goes_to_the_end(&mut self, ctx: &GpuContext) {
        if std::mem::take(&mut self.own.ends) && self.is_own() && self.run.is_behind() {
            self.go(ctx, Goal::ON);
        }
    }

    // ------------------------------------------------------------- on the screen

    /// What to do next, while nobody has done it.
    pub(super) fn own_hint(&self) -> Option<String> {
        let all = self.system();
        if own::is_vacant(&all) && all.list.is_empty() {
            return Some(NOTHING.into());
        }
        let events = self.happened();
        let beside = match self.flight.at() {
            // Where one sees all of them one is beside none.
            who if who == self.flight.middle() => None,
            Who::Run(id) if !self.flight.flies() => all.get(id),
            _ => None,
        };
        // Once somebody has more than a few things, they know how.
        let few = events.iter().filter(|e| e.deed.is_change()).count() < 4;
        let hint = match beside {
            _ if events.is_empty() || all.list.is_empty() => FIRST,
            _ if !few => return None,
            Some(b) if !hand::is_star(b) => BESIDE,
            Some(_) => return None,
            None => THEN,
        };
        Some(hint.into())
    }

    /// Three circles in the plane where things are put: how far worlds are from our Sun.
    pub(super) fn show_circles(&self, ctx: &egui::Context, view: &View) {
        let far = self.flight.leads_back(&self.things).is_none() && !self.flight.flies();
        if !self.is_own() || !self.show_hud || !far || self.is_at_sun() {
            return;
        }
        // Without a star there is nothing that they could be round.
        let middle = flight::find(&self.things, self.flight.middle());
        let Some(middle) = middle.filter(|t| t.gm > 2.0 * GHOST).map(|t| t.r) else {
            return;
        };
        let ppp = ctx.pixels_per_point();
        let painter = ctx.layer_painter(egui::LayerId::background());
        let screen = ctx.content_rect();
        let holds = self.held.is_some();
        let tone = INK.gamma_multiply(if holds { 0.30 } else { 0.13 });
        let on = |far: f64, k: usize| {
            let (s, c) = (std::f64::consts::TAU * k as f64 / ROUND as f64).sin_cos();
            let [x, y, _] = view.place(middle + DVec3::new(far * c, far * s, 0.0))?;
            Some(Pos2::new(x as f32 / ppp, y as f32 / ppp))
        };
        for (au, name) in [(1.0, "Earth"), (5.2, "Jupiter"), (30.1, "Neptune")] {
            let far = au / AU;
            let mut line = vec![];
            for k in 0..=ROUND {
                line.extend(on(far, k));
            }
            // Behind the camera there is no place on the screen.
            if line.len() <= ROUND {
                continue;
            }
            let low = line.iter().copied().max_by(|a, b| a.y.total_cmp(&b.y));
            painter.add(Shape::line(line, Stroke::new(1.0, tone)));
            if let Some(p) = low.filter(|p| screen.shrink(20.0).contains(*p)) {
                let font = FontId::proportional(11.5);
                let text = format!("As far as {name}");
                let tone = FAINT.gamma_multiply(if holds { 0.9 } else { 0.5 });
                let at = p + vec2(0.0, 3.0);
                painter.text(at, egui::Align2::CENTER_TOP, text, font, tone);
            }
        }
    }

    /// What there is, and for how much more there is room. The star in the middle takes none of
    /// that.
    pub(super) fn how_many(&self) -> String {
        let all = self.system();
        let n = all.list.len();
        let more = MOST_BODIES.saturating_sub(n);
        let there = n + usize::from(!own::is_vacant(&all));
        let things = if there == 1 { "thing" } else { "things" };
        match more {
            0 if own::wants_a_star(&all) => format!("{there} {things}, room for a star"),
            0 => format!("{there} {things}, no room for more"),
            _ => format!("{there} {things}, room for {more} more"),
        }
    }

    /// On what way `b` is, in words.
    pub(super) fn own_way_words(&self, b: &Body, all: &System) -> String {
        match own::way(all, b) {
            Way::Leads if hand::is_star(b) => "In the middle of everything".into(),
            Way::Leads => "Goes round nothing".into(),
            Way::Round { whom, days } => {
                let whom = match whom[..] {
                    [one] => self.called(one),
                    [_, _] => "both stars".into(),
                    _ => format!("{} stars", whom.len()),
                };
                format!("Goes round {whom} in {}", hand::span_text(days))
            }
            Way::Astray => "On no steady way".into(),
            Way::Leaves => "On its way out".into(),
        }
    }

    /// The panel's inside.
    pub(super) fn own_controls(&mut self, ui: &mut egui::Ui, fps: f64) {
        ui.set_max_width(270.0);
        ui.label(format!("{fps:.0} fps  ·  {}", self.how_many()));
        ui.separator();
        self.file_controls(ui, "Your system in a file", "Open");
        ui.separator();
        self.throw_controls(ui);
        self.pace_controls(ui);
        ui.separator();
        ui.collapsing("What is real here?", |ui| {
            for text in REAL {
                ui.label(RichText::new(text).small());
            }
        });
        let text = "Wheel: nearer. Drag: around. Right drag: look around. Ctrl + Z takes \
                    back what you did. Space: pause, R: again from nothing, C: everything in \
                    view, H: hide this, Esc: back.";
        ui.label(RichText::new(text).color(DIM).small());
    }

    /// The row of a card that says what type of world `b` is, in `rect`. What it is to be
    /// from now on, if somebody has said so. If it is larger or smaller than its mass asks for,
    /// it stays so by as much. `left`: it is what a hit has left, `breaks`: worlds break here.
    pub(super) fn look_row(
        ui: &mut egui::Ui,
        rect: Rect,
        b: &Body,
        can: bool,
        left: bool,
        breaks: bool,
    ) -> Option<Deed> {
        let font = FontId::proportional(14.5);
        let at = egui::pos2(rect.left(), rect.center().y);
        ui.painter()
            .text(at, egui::Align2::LEFT_CENTER, TYPE, font, FAINT);
        let to = Rect::from_min_max(egui::pos2(rect.left() + 92.0, rect.top() + 3.0), rect.max);
        let mut new = b.look;
        let builder = egui::UiBuilder::new().max_rect(to);
        ui.scope_builder(builder, |ui| {
            ui.add_enabled_ui(can, |ui| {
                egui::ComboBox::from_id_salt("looks like")
                    .width(to.width() - 8.0)
                    .selected_text(own::kind(b.look))
                    .show_ui(ui, |ui| {
                        ui.set_max_width(to.width());
                        for text in what_it_does(left, breaks) {
                            ui.label(RichText::new(text).color(DIM).small());
                        }
                        ui.separator();
                        for look in looks() {
                            ui.selectable_value(&mut new, look, type_text(look, b.gm, breaks));
                        }
                    });
            });
        });
        (new != b.look).then(|| dress(b, new))
    }
}

pub(super) const TYPE: &str = "World type";
const CHANGES: &str = "Changes its look, its size and what it is made of. Its mass stays.";
const FORGETS: &str = "A hit has left this one. As another type it forgets what it was made of and how it turned. Ctrl + Z brings that back.";

/// What another type changes, said before it is chosen.
fn what_it_does(left: bool, breaks: bool) -> impl Iterator<Item = &'static str> {
    let forgets = (left && breaks).then_some(FORGETS);
    std::iter::once(CHANGES).chain(forgets)
}

/// A type in the list, for a world of the mass `gm`.
fn type_text(look: Look, gm: f64, breaks: bool) -> String {
    let kind = own::kind(look);
    match breaks && cosmos_crash::handover::usual(look, gm).is_none() {
        true => format!("{kind}  (does not break)"),
        false => kind.into(),
    }
}

/// `b` is of the type `look` from now on.
fn dress(b: &Body, look: Look) -> Deed {
    let by = b.radius / radius_of(b.look, b.gm);
    let radius = (radius_of(look, b.gm) * by).min(LARGEST);
    Deed::Look {
        id: b.id,
        look,
        radius: radius.max(least_radius(b.gm)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The panel begins with the system that was saved last, and only with such a one.
    #[test]
    fn the_newest_system_is_named() {
        let dir = std::env::temp_dir().join(format!("own-newest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(newest(&dir), None);
        let long_ago = std::time::SystemTime::now() - Duration::from_secs(1000);
        let names = [
            "my-system-3.cosmosbelt",
            "my-system.cosmosbelt",
            "my-system-2.cosmosbelt",
            "my-system-of-old.cosmosbelt",
            "my-system-9.txt",
            "belt-run.cosmosbelt",
        ];
        for (k, name) in names.iter().enumerate() {
            let file = std::fs::File::create(dir.join(name)).unwrap();
            let when = long_ago + Duration::from_secs(10 * k as u64);
            file.set_modified(when).unwrap();
        }
        assert_eq!(newest(&dir).as_deref(), Some("my-system-2.cosmosbelt"));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(newest(&dir), None);
    }

    /// Whoever was made twice as large is twice as large with another look too.
    #[test]
    fn a_new_look_keeps_a_size_made_by_hand() {
        let (earth, mars) = (World::Earth, World::Mars.look());
        let natural = radius_of(mars, earth.gm());
        for by in [1.0, 2.0, 0.5, 1e6, 1e-6] {
            let b = Body {
                id: 100,
                look: earth.look(),
                gm: earth.gm(),
                radius: earth.radius() * by,
                r: Vec3::ZERO,
                v: Vec3::ZERO,
            };
            let Deed::Look { id, look, radius } = dress(&b, mars) else {
                panic!("it is another look")
            };
            assert_eq!((id, look), (100, mars));
            let least = least_radius(b.gm);
            let is = (natural * by).clamp(least, LARGEST);
            assert!((radius / is - 1.0).abs() < 1e-12, "{by}");
        }
    }
}
