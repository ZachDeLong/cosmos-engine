//! The list of all worlds at the right of the picture: a click flies there, from anywhere,
//! so that nobody has to catch a dot that moves. And the way back in words, and how fast
//! time runs, with what makes it so.

use super::*;
use crate::frame::{FAINT, INK, PRESS};
use crate::render::flight::{self, PACES, goes_about, next_pace};
use cosmos_reference::named;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, vec2};

/// The fastest that can be asked for, in years a second.
pub(super) const FASTEST_PACE: f64 = 200.0;
/// How wide the list is, how high a line, and how far it stands from the edges.
const WIDE: f32 = 146.0;
const HIGH: f32 = 19.0;
const EDGE: f32 = 12.0;
/// The top right corner at the Sun has a button.
const UNDER_BUTTONS: f32 = 58.0;
/// The line of time and the words at the bottom stay clear.
const FOOT: f32 = 96.0;

/// A day a second. A switch for Zach to judge, and off (`BeltMode::wakes`): after a visit the
/// planets hardly move until somebody wants it faster, and with it they do again by themselves.
pub(super) const WAKES: f64 = 1.0 / 365.25;

/// Where a line leads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum To {
    /// To where one sees all planets.
    All,
    World(Who),
    /// The lesser known asteroids come out, or go in again.
    More,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Row {
    pub to: To,
    pub name: String,
    color: Color32,
    /// It goes round the one above.
    deep: bool,
}

/// The place where the list keeps whether it is folded away, as long as the program runs.
fn folded() -> egui::Id {
    egui::Id::unique("the list of worlds is folded")
}

/// Fold it away, or open it.
pub(super) fn fold(ctx: &egui::Context, away: bool) {
    ctx.data_mut(|d| d.insert_temp(folded(), away));
}

fn is_folded(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(folded())).unwrap_or(false)
}

/// A world's colour as a dot on black: as bright as its brightest part may be.
fn dot(linear: [f32; 3]) -> Color32 {
    let most = linear.into_iter().fold(1e-3, f32::max);
    let [r, g, b] = linear.map(|c| 0.75 * c / most);
    egui::Rgba::from_rgb(r, g, b).into()
}

/// What is in the list, from the top. The planets have their usual order, whatever became of
/// their orbits, and the one that the camera is `at` has its moons below it. `more`: all
/// asteroids with a name, not only the famous ones.
pub(super) fn rows(all: &[Thing], at: Who, more: bool) -> Vec<Row> {
    let row = |t: &Thing, deep: bool| Row {
        to: To::World(t.who),
        name: t.name.into(),
        color: match t.who {
            _ if t.star => Color32::from_rgb(255, 214, 140),
            Who::Rock(n) => dot(named::find(n).map_or(t.color, |f| f.color)),
            _ => dot(t.color),
        },
        deep,
    };
    // What waits in the ring is behind its door.
    let listed = |t: &&Thing| !matches!(t.who, Who::Own(_));
    let home = |t: &Thing| match t.who {
        Who::Rock(_) => None,
        who => goes_about(who, all),
    };
    let here = goes_about(at, all).unwrap_or(at);
    let mut list = vec![Row {
        to: To::All,
        name: "All planets".into(),
        color: Color32::TRANSPARENT,
        deep: false,
    }];
    let is_rock = |t: &&Thing| matches!(t.who, Who::Rock(_));
    let mut large: Vec<&Thing> = all.iter().filter(listed).filter(|t| !is_rock(t)).collect();
    // Those of the start have their places in the list by which world they are.
    large.sort_by_key(|t| match (t.who, t.face.map(|f| f.world)) {
        (Who::Sun, _) => (0, 0),
        (Who::Run(id), _) if id >= FIRST_NEW => (2, id),
        (_, Some(world)) => (1, world as u32),
        _ => (1, u32::MAX),
    });
    for t in large.iter().filter(|t| home(t).is_none()) {
        list.push(row(t, false));
        if t.who == here && t.who != Who::Sun {
            let its = large.iter().filter(|m| home(m) == Some(here));
            list.extend(its.map(|m| row(m, true)));
        }
    }
    let known = |t: &&Thing| match t.who {
        Who::Rock(n) => real::is_shown(n, f64::INFINITY) || t.who == at,
        _ => false,
    };
    let rocks: Vec<&Thing> = all.iter().filter(is_rock).collect();
    list.extend(rocks.iter().copied().filter(known).map(|t| row(t, false)));
    let others: Vec<_> = rocks.iter().copied().filter(|t| !known(t)).collect();
    if !others.is_empty() {
        list.push(Row {
            to: To::More,
            name: if more { "Fewer" } else { "More asteroids" }.into(),
            color: Color32::TRANSPARENT,
            deep: false,
        });
    }
    if more {
        list.extend(others.into_iter().map(|t| row(t, false)));
    }
    list
}

/// The line after or before the one where the camera is `at`, among those that lead to one
/// world. `all`: it is where one sees all planets.
pub(super) fn beside(rows: &[Row], at: Who, all: bool, on: bool) -> Option<Who> {
    let worlds = rows.iter().filter_map(|r| match r.to {
        To::World(who) => Some(who),
        _ => None,
    });
    let worlds: Vec<Who> = worlds.collect();
    if all {
        return worlds.first().copied().filter(|_| on);
    }
    let now = worlds.iter().position(|w| *w == at)?;
    let next = if on { now + 1 } else { now.checked_sub(1)? };
    worlds.get(next).copied()
}

impl BeltMode {
    // ------------------------------------------------------------- the way there

    pub(super) fn rows(&self) -> Vec<Row> {
        let mut all = rows(&self.things, self.flight.at(), self.names.more);
        if self.is_own() && self.is_middle_empty() {
            // Nothing is where that line would lead.
            all.retain(|r| r.to != To::World(Who::Sun));
        }
        all
    }

    fn travel(&mut self, to: To) {
        if self.held.is_some() {
            return;
        }
        match to {
            To::All => self.flight.home(&self.things),
            To::More => self.names.more ^= true,
            // Two clicks are one.
            To::World(who) if self.flight.flies() && self.flight.at() == who => {}
            To::World(who) => {
                self.card = None;
                self.flight.fly(who, &self.things);
            }
        }
    }

    /// To the next world of the list, or the one before.
    pub(super) fn next_world(&mut self, on: bool) {
        let all = self.flight.leads_back(&self.things).is_none();
        if let Some(who) = beside(&self.rows(), self.flight.at(), all, on) {
            self.travel(To::World(who));
        }
    }

    /// Where the way back leads, if there is one.
    pub(super) fn back_words(&self) -> Option<String> {
        Some(match self.flight.leads_back(&self.things)? {
            Some(home) => {
                let name = flight::find(&self.things, home).map_or("there", |t| t.name);
                format!("Back to {name}")
            }
            None => "Back to all planets".into(),
        })
    }

    /// The list. It is one of the panels: pictures without them do not have it.
    pub(super) fn show_worlds(&mut self, ctx: &egui::Context, view: &View) {
        (self.names.pointed, self.names.list) = (None, None);
        if !self.show_hud || self.maker.is_some() {
            return;
        }
        let screen = ctx.content_rect();
        let top = screen.top()
            + if self.is_at_sun() {
                UNDER_BUTTONS
            } else {
                EDGE
            };
        let folded = is_folded(ctx);
        let from = egui::pos2(screen.right() - EDGE - WIDE, top);
        let mut go = None;
        let area = egui::Area::new(egui::Id::unique("worlds"))
            .fixed_pos(from)
            .constrain(false)
            .show(ctx, |ui| {
                // Or it could never get longer than it was: after it was folded away, or
                // where a planet has more moons.
                ui.set_max_height(screen.bottom() - FOOT - top);
                // Saturn's rings may be right behind it.
                let back = egui::Frame::new()
                    .fill(Color32::from_black_alpha(if folded { 150 } else { 215 }))
                    .corner_radius(9.0)
                    .inner_margin(egui::Margin::symmetric(4, 4));
                back.show(ui, |ui| {
                    ui.set_width(WIDE - 8.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if head(ui, folded) {
                        fold(ctx, !folded);
                    }
                    if folded {
                        return;
                    }
                    let high = screen.bottom() - FOOT - top - HIGH - 12.0;
                    let here = self.flight.at();
                    let all = self.flight.leads_back(&self.things).is_none();
                    egui::ScrollArea::vertical()
                        .max_height(high.max(3.0 * HIGH))
                        .show(ui, |ui| {
                            for r in self.rows() {
                                let on = match r.to {
                                    To::All => all,
                                    To::World(who) => who == here && !all,
                                    To::More => false,
                                };
                                let (over, clicked) = line(ui, &r, on);
                                if let (true, To::World(who)) = (over, r.to) {
                                    self.names.pointed = Some(who);
                                }
                                go = clicked.then_some(r.to).or(go);
                            }
                        });
                });
            });
        self.names.list = Some(area.response.rect);
        self.point_out(ctx, view);
        if let Some(to) = go {
            self.travel(to);
        }
    }

    /// Where the world is on whose line the pointer stands.
    fn point_out(&self, ctx: &egui::Context, view: &View) {
        // Not while one flies there or is there: that is in the middle.
        let other = self.names.pointed.filter(|who| *who != self.flight.at());
        let Some(t) = other.and_then(|who| flight::find(&self.things, who)) else {
            return;
        };
        let ppp = ctx.pixels_per_point();
        let r = view.pixels(t) as f32 / ppp;
        if let Some([x, y, _]) = view.place(t.r).filter(|_| r < 200.0) {
            let at = Pos2::new(x as f32 / ppp, y as f32 / ppp);
            let p = ctx.layer_painter(egui::LayerId::background());
            p.circle_stroke(at, r.max(4.0) + 6.0, egui::Stroke::new(1.6, PRESS));
        }
    }

    // ------------------------------------------------------------- how fast time runs

    /// The player wants so many years a second.
    pub(super) fn ask_pace(&mut self, years: f64) {
        self.ends_ride();
        self.speed = years.clamp(PACES[0], FASTEST_PACE);
        (self.own_speed, self.roused, self.slowed) = (f64::NAN, false, None);
        self.flight.allow(self.speed, &self.things);
    }

    pub fn change_pace(&mut self, faster: bool) {
        if self.broken.shows() {
            // Then the pieces set the time.
            return self.broken.hurry(faster);
        }
        if let Some(to) = next_pace(self.asked_pace(), faster) {
            self.ask_pace(to);
        }
    }

    /// Whether [`Self::change_pace`] has something to do.
    pub fn can_change_pace(&self, faster: bool) -> bool {
        match self.broken.shows() {
            true => self.broken.can(faster),
            false => next_pace(self.asked_pace(), faster).is_some(),
        }
    }

    /// Time waits until the camera is where it flies.
    pub fn waits_to_arrive(&self) -> bool {
        self.arrives && self.flight.flies()
    }

    pub fn is_roused(&self) -> bool {
        self.roused
    }

    /// Something was thrown, and time gets fast enough to see what comes of it, unless the
    /// player has said how fast it is to run.
    pub(super) fn rouse(&mut self) {
        if self.speed != self.own_speed {
            return;
        }
        let to = self.flight.rouse(&self.things).min(1.0);
        if to > 1.2 * self.speed {
            (self.speed, self.own_speed, self.roused) = (to, to, true);
            self.slowed = None;
        }
    }

    /// Where the camera is or goes, time has to be slower: it stays so from now on.
    pub(super) fn calm_down(&mut self) {
        let most = self.flight.most();
        if self.held.is_none() && self.speed > most && !self.ride.stays {
            (self.speed, self.own_speed) = (most, most);
            self.roused &= self.flight.is_roused();
            self.slowed = Some(self.flight.at());
        }
        let own = self.speed == self.own_speed && self.held.is_none();
        if self.wakes && own && self.speed < WAKES && self.is_slow_far_away() {
            (self.speed, self.own_speed) = (WAKES, WAKES);
        }
    }

    /// All planets are to be seen, and time is still as slow as it was beside one of them.
    pub fn is_slow_far_away(&self) -> bool {
        let far = !self.flight.flies() && self.flight.leads_back(&self.things).is_none();
        far && self.slowed.is_some()
    }

    /// Why time runs as it does, for the end of the pace in words.
    pub(super) fn why_so(&self) -> String {
        if let Some((what, _)) = self.ride.now {
            return format!("until it hits {}", self.called(what));
        }
        let name = |who| flight::find(&self.things, who).map(|t| t.name);
        match self.slowed {
            _ if self.roused => "for your throw".into(),
            Some(_) if self.is_slow_far_away() => match self.speed == WAKES {
                true => "faster again".into(),
                false => "still slow".into(),
            },
            // Beside a moon that is the planet's doing as often as its own.
            Some(who) if who == self.flight.at() && !self.flight.flies() => {
                name(who).map_or(String::new(), |n| format!("slow beside {n}"))
            }
            _ => String::new(),
        }
    }
}

/// The first line: what this is, and a click folds it. Whether it was clicked.
fn head(ui: &mut egui::Ui, folded: bool) -> bool {
    let size = vec2(ui.available_width(), HIGH);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Worlds"));
    let color = if r.hovered() { INK } else { FAINT };
    let p = ui.painter();
    let font = FontId::proportional(13.5);
    let at = rect.left_center() + vec2(6.0, 0.0);
    p.text(at, Align2::LEFT_CENTER, "Worlds", font, color);
    let c = rect.right_center() - vec2(10.0, 0.0);
    let shape = match folded {
        true => [vec2(-4.0, -2.5), vec2(4.0, -2.5), vec2(0.0, 3.0)],
        false => [vec2(-4.0, 2.5), vec2(0.0, -3.0), vec2(4.0, 2.5)],
    };
    let shape = shape.map(|v| c + v).to_vec();
    p.add(egui::Shape::convex_polygon(
        shape,
        color,
        egui::Stroke::NONE,
    ));
    let hint = "All worlds. A click flies there. , and . go to the one before and the next.";
    r.on_hover_text(hint).clicked()
}

/// One line. Whether the pointer is over it, and whether it was clicked.
fn line(ui: &mut egui::Ui, row: &Row, here: bool) -> (bool, bool) {
    let size = vec2(ui.available_width(), HIGH);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &row.name));
    let p = ui.painter();
    if here || r.hovered() {
        let much = if here { 0.16 } else { 0.09 };
        p.rect_filled(rect, 5.0, INK.gamma_multiply(much));
    }
    let left = rect.left() + if row.deep { 26.0 } else { 12.0 };
    let middle = rect.center().y;
    let size = if row.deep { 3.2 } else { 4.2 };
    p.circle_filled(egui::pos2(left, middle), size, row.color);
    let color = match (here || r.hovered(), row.to) {
        (true, _) => INK,
        (_, To::World(_)) => Color32::from_rgb(196, 202, 212),
        _ => FAINT,
    };
    let at = egui::pos2(left + 11.0, middle);
    let font = FontId::proportional(13.5);
    p.text(at, Align2::LEFT_CENTER, &row.name, font, color);
    let mut r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
    if let To::World(Who::Rock(n)) = row.to
        && let Some(hint) = real::rock_hint(n)
    {
        r = r.on_hover_text(hint);
    }
    (r.hovered(), r.clicked())
}

/// Names keep clear of it.
pub(super) fn clear_of(list: Option<Rect>, inside: Rect) -> Rect {
    match list {
        Some(l) if l.height() > 2.0 * HIGH => inside.with_max_x(inside.right().min(l.left() - 8.0)),
        _ => inside,
    }
}

#[cfg(test)]
mod tests {
    use super::super::flying::tests::sky;
    use super::*;

    fn who(all: &[Thing], name: &str) -> Who {
        all.iter().find(|t| t.name == name).expect("there").who
    }

    fn names(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|r| r.name.as_str()).collect()
    }

    /// Zach's walk of 25 December 2026, from Saturn to Pluto: every world on it has a line in
    /// the list where one stands then, so each is one click away.
    #[test]
    fn every_world_of_the_walk_is_one_click_away() {
        let all = sky(2_461_400.5);
        let walk = [
            "Saturn", "Mimas", "Titan", "Jupiter", "Io", "Pallas", "Pluto", "Triton",
        ];
        for two in walk.windows(2) {
            let list = rows(&all, who(&all, two[0]), false);
            let there = names(&list).contains(&two[1]);
            // Neptune's moon comes out at Neptune.
            assert_eq!(there, two[1] != "Triton", "{two:?}");
        }
        let list = rows(&all, who(&all, "Saturn"), false);
        assert_eq!(
            names(&list),
            [
                "All planets",
                "Sun",
                "Mercury",
                "Venus",
                "Earth",
                "Mars",
                "Jupiter",
                "Saturn",
                "Mimas",
                "Enceladus",
                "Tethys",
                "Dione",
                "Rhea",
                "Titan",
                "Iapetus",
                "Uranus",
                "Neptune",
                "Pallas",
                "Pluto",
                "Eris",
                "More asteroids",
            ]
        );
        assert_eq!(
            rows(&all, who(&all, "Rhea"), false),
            list,
            "the same at its moon"
        );
        let more = rows(&all, who(&all, "Saturn"), true);
        assert_eq!(names(&more)[20..], ["Fewer", "Juno"]);
        assert!(names(&rows(&all, who(&all, "Juno"), false)).contains(&"Juno"));
        assert!(names(&rows(&all, who(&all, "Moon"), false)).contains(&"Moon"));
        // It ends above the line of time in a small window.
        let high = list.len() as f32 * HIGH + HIGH + 8.0;
        assert!(EDGE + high < 768.0 - FOOT, "{high}");
    }

    /// The keys go along the list as it stands there.
    #[test]
    fn the_next_world_and_the_one_before() {
        let all = sky(2_461_400.5);
        let go = |at: &str, everything: bool, on: bool| {
            let at = who(&all, at);
            let next = beside(&rows(&all, at, false), at, everything, on)?;
            all.iter().find(|t| t.who == next).map(|t| t.name)
        };
        assert_eq!(go("Sun", true, true), Some("Sun"));
        assert_eq!(go("Sun", true, false), None);
        assert_eq!(go("Sun", false, true), Some("Mercury"));
        assert_eq!(go("Saturn", false, true), Some("Mimas"));
        assert_eq!(go("Iapetus", false, true), Some("Uranus"));
        assert_eq!(go("Mimas", false, false), Some("Saturn"));
        assert_eq!(go("Saturn", false, false), Some("Jupiter"));
        assert_eq!(go("Eris", false, true), None);
    }
}
