//! What stands around the ring while the panels are closed: where one is and how sure
//! that is at the top left, time at the bottom left, things to throw in the middle, and
//! the line of time under both. As in the mock-up of 23 December 2026
//! (research/notes/controls.md).

use crate::card::{self, Card, Shown};
use crate::hole_way::{self, TO_HOLE};
use crate::hud::{Actions, Display, count_text};
use crate::pace;
use crate::presets::PRESETS;
use crate::rewind::{Line, Mark};
use crate::sim::Clock;
use crate::tray::{self, THINGS};
use cosmos_core::run4::{End, MoonEvent};
use cosmos_core::scenario::RingKind;
use cosmos_core::timeline::Marker;
use cosmos_reference::comparison::moon_period;
use egui::{Align2, Color32, FontId, Pos2, Rect, Response, Sense, Stroke, vec2};

pub const INK: Color32 = Color32::from_rgb(241, 236, 226);
pub const FAINT: Color32 = Color32::from_rgb(179, 177, 172);
/// What can be pressed.
pub const PRESS: Color32 = Color32::from_rgb(158, 187, 224);
pub const PRESS_HOVER: Color32 = Color32::from_rgb(184, 207, 236);
pub const EDGE: Color32 = Color32::from_rgba_premultiplied(31, 31, 29, 33);
pub const GLASS: Color32 = Color32::from_rgb(13, 14, 18);
const BUTTON: Color32 = Color32::from_rgba_premultiplied(25, 26, 32, 209);
const BUTTON_HOVER: Color32 = Color32::from_rgb(64, 68, 80);

/// Where everything at the bottom is, for whoever draws it and for the hand.
#[derive(Clone, Copy, Debug)]
pub struct Places {
    pub foot: Rect,
    pub undo: Rect,
    pub slower: Rect,
    pub play: Rect,
    pub faster: Rect,
    pub words: Rect,
    pub things: [Rect; 3],
    /// Where a moon is put away.
    pub home: Rect,
    pub line: Rect,
}

impl Places {
    pub fn on(screen: Rect) -> Self {
        let (left, bottom) = (screen.left(), screen.bottom());
        let middle = bottom - 76.0;
        let round =
            |x: f32, size: f32| Rect::from_center_size(egui::pos2(x, middle), vec2(size, size));
        let words = Rect::from_min_size(egui::pos2(left + 256.0, middle - 22.0), vec2(120.0, 44.0));
        // In the middle, if the time has room beside it.
        let wide = 98.0 * THINGS.len() as f32;
        let from = (screen.center().x - 0.5 * wide).max(words.right() + 16.0);
        let thing = |k: usize| {
            let at = egui::pos2(from + 98.0 * k as f32, bottom - 148.0);
            Rect::from_min_size(at, vec2(98.0, 112.0))
        };
        let things = [thing(0), thing(1), thing(2)];
        Self {
            foot: Rect::from_min_max(egui::pos2(left, bottom - 156.0), screen.max),
            undo: round(left + 42.0, 44.0),
            slower: round(left + 102.0, 44.0),
            play: round(left + 164.0, 64.0),
            faster: round(left + 226.0, 44.0),
            words,
            things,
            home: things[0].union(things[2]).expand2(vec2(14.0, 0.0)),
            line: Rect::from_min_max(
                egui::pos2(left + 12.0, bottom - 36.0),
                egui::pos2(screen.right() - 20.0, bottom - 6.0),
            ),
        }
    }

    /// The thing at the bottom that a press at `p` takes.
    pub fn thing_at(&self, p: Pos2) -> Option<usize> {
        self.things.iter().position(|r| r.contains(p))
    }

    /// Whether a moon that is let go at `p` is put away.
    pub fn is_home(&self, p: Pos2) -> bool {
        self.home.with_min_y(self.home.top() + 8.0).contains(p) || p.y > self.line.top() - 4.0
    }
}

/// How much higher the ring stands because of the bottom ([`crate::camera::Camera::lift`]):
/// in the middle of what is free, and a bit more, because its near side looks so much larger
/// than its far one.
pub fn lift(screen: Rect) -> f32 {
    (1.5 * Places::on(screen).foot.height() / screen.height().max(1.0)).min(0.6)
}

/// The layer of the things at the bottom: a press belongs to them unless something else
/// lies over them.
pub fn things_layer() -> egui::LayerId {
    egui::LayerId::new(egui::Order::Middle, egui::Id::unique(("frame", "things")))
}

/// What the hand holds, for the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InHand {
    /// Which thing from the bottom, or a moon that was in the ring.
    pub thing: Option<usize>,
    pub at: Pos2,
    /// It would be put away here, or has not left the bottom yet.
    pub home: bool,
}

/// Something that is said for a while, and what can be done about it.
pub struct Said {
    text: String,
    button: Option<Then>,
    left: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Then {
    Undo,
    DoAgain,
    Planets,
}

/// Seconds that it stays.
const SAYS: f32 = 6.0;
/// And if there is something to click after it.
const OFFERS: f32 = 10.0;
/// Seconds until a hint comes, and how long the second one stays.
const HINT_AFTER: f32 = 0.7;
const HINT_STAYS: f32 = 16.0;
pub const HINTS: [&str; 3] = [
    "Drag a moon up into the ring",
    "Grab a moon, and let go while your hand is moving",
    "Click a moon to change it",
];

/// What the picture around the ring knows from frame to frame.
#[derive(Default)]
pub struct Front {
    pub balls: tray::Balls,
    /// The card at what was clicked, and the moon it is about as the picture shows it.
    pub card: Option<Card>,
    pub chosen: Option<Shown>,
    /// The names stand beside the moons.
    pub names: bool,
    /// A moon waits for a push.
    pub aims: bool,
    /// The player has opened a card, and has pulled an arrow.
    pub chose: bool,
    pub pulled: bool,
    /// What a new run has taken the place of, or an undo has: [`crate::past`].
    pub before: Option<&'static str>,
    pub after: Option<&'static str>,
    pub hand: Option<InHand>,
    /// In Saturn's ring: which day it is there.
    pub at_saturn: Option<String>,
    /// The view is close, or beside the ring.
    pub away: bool,
    /// One may go from here to the planets.
    pub planets: bool,
    /// The moon that is to be grabbed, on the screen, and how large the circle about it.
    pub target: Option<(Pos2, f32)>,
    /// It has yet to be said that there are planets.
    pub untold: bool,
    said: Option<Said>,
    /// A thing from the bottom is in the ring.
    pub added: bool,
    /// Seconds that the present hint is due, and which one that is.
    hint: f32,
    hint_of: usize,
    /// The second one has been there for long enough.
    second: bool,
}

impl Front {
    pub fn say(&mut self, text: impl Into<String>, button: Option<Then>) {
        self.said = Some(Said {
            text: text.into(),
            button,
            left: button.map_or(SAYS, |_| OFFERS),
        });
    }

    pub fn hush(&mut self) {
        self.said = None;
    }

    /// The size of a moon is in the hand.
    pub fn sizes(&self) -> bool {
        self.card.as_ref().is_some_and(|c| c.sizing().is_some())
    }

    /// What undo would take back now.
    pub fn can_undo(&self, clock: &Clock) -> Option<String> {
        let words = clock.can_undo().or(self.before)?;
        Some(words.to_owned())
    }
}

/// A part of the screen that takes the pointer from the picture behind it.
pub fn area<R>(
    ctx: &egui::Context,
    name: &str,
    rect: Rect,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let area = egui::Area::new(egui::Id::unique(("frame", name)))
        .fixed_pos(rect.min)
        .constrain(false);
    let shown = area.show(ctx, |ui| {
        ui.set_min_size(rect.size());
        ui.set_max_size(rect.size());
        add(ui)
    });
    shown.inner
}

/// Black behind words, gone towards its edge.
pub fn shade(p: &egui::Painter, middle: Pos2, radii: egui::Vec2, dark: f32) {
    const ROUND: u32 = 48;
    let mut mesh = egui::Mesh::default();
    let black = |share: f32| Color32::from_black_alpha((255.0 * dark * share) as u8);
    mesh.colored_vertex(middle, black(1.0));
    let rings = [(0.35, 0.8), (0.7, 0.3), (1.0, 0.0)];
    for (far, share) in rings {
        for k in 0..ROUND {
            let (s, c) = (k as f32 / ROUND as f32 * std::f32::consts::TAU).sin_cos();
            mesh.colored_vertex(middle + radii * far * vec2(c, s), black(share));
        }
    }
    let at = |ring: u32, k: u32| 1 + ring * ROUND + k % ROUND;
    for k in 0..ROUND {
        mesh.add_triangle(0, at(0, k), at(0, k + 1));
        for ring in 0..rings.len() as u32 - 1 {
            mesh.add_triangle(at(ring, k), at(ring + 1, k), at(ring + 1, k + 1));
            mesh.add_triangle(at(ring, k), at(ring + 1, k + 1), at(ring, k + 1));
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Words with a dark edge, to be read on ice too.
pub fn soft(
    p: &egui::Painter,
    at: Pos2,
    align: Align2,
    text: &str,
    size: f32,
    color: Color32,
) -> Rect {
    let galley = p.layout_no_wrap(text.to_owned(), FontId::proportional(size), color);
    let rect = align.anchor_size(at, galley.size());
    shade(
        p,
        rect.center(),
        vec2(0.75 * rect.width() + 12.0, 1.1 * rect.height() + 6.0),
        0.85,
    );
    p.galley(rect.min, galley, color);
    rect
}

/// A round button with a picture that `icon` draws around the middle.
pub fn round(
    ui: &mut egui::Ui,
    rect: Rect,
    on: bool,
    name: &str,
    icon: impl FnOnce(&egui::Painter, Pos2, Color32),
) -> Response {
    let sense = if on { Sense::click() } else { Sense::hover() };
    let r = ui.interact(rect, ui.scope_id().with(name), sense);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, name));
    let hovered = on && r.hovered();
    let p = ui.painter();
    let radius = 0.5
        * rect.width()
        * if on && r.is_pointer_button_down_on() {
            0.94
        } else {
            1.0
        };
    let faint = if on { 1.0 } else { 0.32 };
    let fill = if hovered { BUTTON_HOVER } else { BUTTON };
    p.circle(
        rect.center(),
        radius,
        fill.gamma_multiply(faint),
        Stroke::new(1.0, EDGE.gamma_multiply(faint)),
    );
    icon(p, rect.center(), INK.gamma_multiply(faint));
    r
}

/// Two triangles beside each other that point to `to`: -1 or 1.
pub fn arrows(p: &egui::Painter, at: Pos2, to: f32, color: Color32) {
    for x in [-3.5, 3.5] {
        let tip = at + vec2(x + 3.5 * to, 0.0);
        let back = tip.x - 7.0 * to;
        let points = vec![
            tip,
            egui::pos2(back, at.y - 5.5),
            egui::pos2(back, at.y + 5.5),
        ];
        p.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
    }
}

/// An arrow that turns back.
pub fn turns_back(p: &egui::Painter, at: Pos2, color: Color32) {
    let pen = Stroke::new(2.0, color);
    let o = at + vec2(-10.0, -10.0);
    let on = |x: f32, y: f32| o + vec2(x, y);
    p.add(egui::Shape::line(
        vec![on(7.0, 3.5), on(3.0, 7.5), on(7.0, 11.5)],
        pen,
    ));
    let mut path = vec![on(3.4, 7.5), on(12.0, 7.5)];
    path.extend((1..=16).map(|k| {
        let (s, c) = (k as f32 / 16.0 * std::f32::consts::PI).sin_cos();
        on(12.0 + 4.6 * s, 12.1 - 4.6 * c)
    }));
    path.push(on(8.0, 16.7));
    p.add(egui::Shape::line(path, pen));
}

/// Something small that is drawn before a word.
pub type Icon<'a> = &'a dyn Fn(&egui::Painter, Pos2);

/// A word in a pill, with an icon before it or none.
pub fn pill(ui: &mut egui::Ui, right: Pos2, text: &str, icon: Option<Icon>) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.into(), FontId::proportional(14.5), INK);
    let before = if icon.is_some() { 25.0 } else { 0.0 };
    let size = vec2(galley.size().x + before + 28.0, 36.0);
    let rect = Rect::from_min_size(right - vec2(size.x, 0.0), size);
    let r = ui.interact(rect, ui.scope_id().with(text), Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let fill = match r.hovered() {
        true => Color32::from_rgb(52, 55, 64),
        false => Color32::from_rgba_premultiplied(9, 10, 13, 215),
    };
    let p = ui.painter();
    p.rect(
        rect,
        18.0,
        fill,
        Stroke::new(1.0, EDGE),
        egui::StrokeKind::Inside,
    );
    if let Some(icon) = icon {
        icon(p, egui::pos2(rect.left() + 23.0, rect.center().y));
    }
    let at = egui::pos2(
        rect.left() + 14.0 + before,
        rect.center().y - 0.5 * galley.size().y,
    );
    p.galley(at, galley, INK);
    r
}

fn film(p: &egui::Painter, at: Pos2) {
    let pen = Stroke::new(1.5, INK);
    let body = Rect::from_center_size(at - vec2(2.5, 0.0), vec2(10.0, 9.0));
    p.rect_stroke(body, 2.0, pen, egui::StrokeKind::Middle);
    let lens = [(2.8, -1.2), (7.5, -3.8), (7.5, 3.8), (2.8, 1.2)];
    let lens = lens.map(|(x, y)| at + vec2(x, y));
    p.add(egui::Shape::closed_line(lens.to_vec(), pen));
}

pub fn back_arrow(p: &egui::Painter, at: Pos2) {
    let pen = Stroke::new(1.7, INK);
    p.line_segment([at - vec2(6.0, 0.0), at + vec2(6.0, 0.0)], pen);
    let head = vec![
        at + vec2(-1.5, -4.5),
        at - vec2(6.0, 0.0),
        at + vec2(-1.5, 4.5),
    ];
    p.add(egui::Shape::line(head, pen));
}

const REAL: &str = "Real: every piece of ice and every moon follows the pull of the planet and of \
                    the moons. A moon wears the face of a real one of about its size, such as \
                    Mimas or our own, from pictures by NASA's spacecraft. Bright and dark bands \
                    in the untouched ring are cleaner and dirtier ice, as at Saturn.";
const MADE_UP: &str = "Made up: the moons themselves and their finest craters, how ice splashes \
                       off them, the powder and the torn ice close around them, how soft their \
                       shadows and the edges of their lanes are, the debris \
                       when they meet and the hole it leaves, and the planet: it is like \
                       Saturn and is not Saturn. Moons are drawn much too big. \
                       Missing: the ice does not feel other ice.";

/// The same where moons that meet hard break.
const BREAKS: &str = "When two moons hit each other hard, the crash of two real moons of ice as \
                      heavy as these is worked out, and shown four times larger and slower than \
                      it is, like the moons. From that come where the pieces go, when they \
                      break off, and what is left. The shape of each piece, the splinters and \
                      how thick the powder looks are drawn. Loose pieces go round the planet but \
                      pull at nothing, and fade after some hours.";
const MADE_UP_THEN: &str = "Made up: the moons themselves and their finest craters, how ice \
                            splashes off them, the powder and the torn ice close around them, \
                            how soft their shadows and the edges of their lanes are, and the \
                            planet: it is like Saturn and is not \
                            Saturn. Moons are drawn much too big. Missing: the ice does not feel \
                            other ice.";

/// Seconds in which another place comes out of the dark.
const COMES: f32 = 0.7;

fn came() -> egui::Id {
    egui::Id::unique("another place")
}

/// From now on there is another place in the window. The ring and the planets lie nowhere near
/// each other, so nothing leads from one picture to the next, and a cut would be a blow.
pub fn another_place(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(came(), std::time::Instant::now()));
}

/// The dark that such a place comes out of: over the picture and below the panels.
pub fn out_of_the_dark(ctx: &egui::Context) {
    let since = ctx.data(|d| d.get_temp::<std::time::Instant>(came()));
    let Some(since) = since else { return };
    let left = 1.0 - since.elapsed().as_secs_f32() / COMES;
    if left <= 0.0 {
        return ctx.data_mut(|d| d.remove::<std::time::Instant>(came()));
    }
    let dark = Color32::from_black_alpha((255.0 * left * left * (3.0 - 2.0 * left)) as u8);
    let back = ctx.layer_painter(egui::LayerId::background());
    back.rect_filled(ctx.content_rect(), 0.0, dark);
    ctx.request_repaint();
}

/// Words that open what they mean below them.
pub fn opens(ui: &mut egui::Ui, text: &str, means: &[&str]) {
    let label = egui::RichText::new(text)
        .size(14.0)
        .color(FAINT)
        .underline();
    let label = egui::Label::new(label)
        .selectable(false)
        .sense(Sense::click());
    let label = ui
        .add(label)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    egui::Popup::from_toggle_button_response(&label)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(400.0)
        .show(|ui| {
            ui.set_max_width(400.0);
            for text in means {
                ui.add(egui::Label::new(*text).wrap());
            }
        });
}

/// The way from the ring to where the flight to the Sun begins.
pub const TO_PLANETS: &str = "To the planets";
/// How much of the ways on is seen while the screen asks for the first throw.
const CALM: f32 = 0.62;
/// Said once, when that has played out.
const OUT_THERE: &str = "There is a whole solar system out there.";

/// Where one is, how sure what one sees is, and the ways out.
fn head(
    ctx: &egui::Context,
    clock: &Clock,
    d: &mut Display,
    act: &mut Actions,
    warning: Option<(String, [String; 2])>,
) {
    let screen = ctx.content_rect();
    let back = ctx.layer_painter(egui::LayerId::background());
    // Bright ice may be behind it, and what stands here must always be readable.
    let corner = screen.min + vec2(130.0, 50.0);
    shade(&back, corner, vec2(400.0, 160.0), 0.9);
    let at_saturn = clock.kind() == RingKind::Saturn;
    let name = match (clock.is_playback(), at_saturn) {
        (true, _) => "A saved run",
        (_, true) => "Saturn's ring",
        (_, false) => "The ring",
    };
    let area = egui::Area::new(egui::Id::unique("name")).anchor(Align2::LEFT_TOP, [20.0, 16.0]);
    area.show(ctx, |ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.label(egui::RichText::new(name).size(24.0).color(INK));
        if let Some((line, means)) = &warning {
            crate::hud::note(ui, line, means);
        }
        match at_saturn {
            true => opens(
                ui,
                "What is real here?",
                &[crate::door::REAL, crate::door::NOT_REAL],
            ),
            false if d.breaks => {
                opens(ui, "What is real here?", &[REAL, BREAKS, MADE_UP_THEN]);
            }
            false => opens(ui, "What is real here?", &[REAL, MADE_UP]),
        }
        let many = format!("{} particles", count_text(clock.n));
        let text = match &d.front.at_saturn {
            Some(day) => format!("{day}, {many}"),
            None => many,
        };
        ui.label(egui::RichText::new(text).size(12.5).color(FAINT));
    });
    let right = Rect::from_min_size(
        egui::pos2(screen.right() - 250.0, screen.top() + 16.0),
        vec2(230.0, 36.0),
    );
    self::area(ctx, "right", right, |ui| {
        let panels = pill(ui, right.right_top(), "Numbers", None);
        let left = panels.rect.left_top() - vec2(8.0, 0.0);
        d.show_hud |= panels
            .on_hover_text("Everything there is to measure and to set (H)")
            .clicked();
        let what = match clock.paused && clock.run.place() < clock.run.events().len() {
            true => "the next",
            false => "the last",
        };
        let seconds = crate::clip::SECONDS;
        let hint = format!("Saves {what} {seconds} seconds as a video in your Videos folder (V)");
        act.save_clip |= pill(ui, left, "Save clip", Some(&film))
            .on_hover_text(hint)
            .clicked();
    });
    // One step back, the same that Esc takes, and the ways on. While the one thing to do is
    // to grab the moon, these are there and stay quiet.
    let mut ways = vec![];
    match at_saturn {
        true => ways.push(("Back to the planets", "Esc", true)),
        false if d.front.away => ways.push(("The whole ring", "Esc", true)),
        false => {}
    }
    if d.front.planets && !at_saturn {
        let hint = "The Sun, the planets and the asteroids. This ring waits for you.";
        ways.push((TO_PLANETS, hint, false));
        ways.push((TO_HOLE, hole_way::HINT, false));
    }
    let asks = d.guide.as_ref().is_some_and(|g| g.asks_for_the_moon());
    let clear = d.front.target.filter(|_| asks);
    let seen = if asks { CALM } else { 1.0 };
    let clicked = hole_way::pills(ctx, "ways", &ways, seen, clear);
    match clicked.map(|k| ways[k].0) {
        Some(TO_PLANETS) => act.to_planets = true,
        Some(TO_HOLE) => act.to_hole = true,
        Some(_) if at_saturn => act.leave_ring = true,
        Some(_) => act.reset_camera = true,
        None => {}
    }
}

/// Time as orbits of the moon that the ring begins with.
fn orbits(clock: &Clock, tick: u64) -> String {
    format!("{:.1} orbits", tick as f64 * clock.dt() / moon_period())
}

/// How a moon ended.
fn end(id: u32, how: End) -> String {
    use crate::deeds::name;
    match how {
        End::Merged { into } => format!("{} ran into {}", name(id), name(into)),
        End::HitPlanet => format!("{} fell into the planet", name(id)),
        End::Escaped => format!("{} is gone for good", name(id)),
    }
}

/// The same as a sentence, for whoever sees it happen.
pub fn ended(e: &MoonEvent) -> Option<String> {
    let MoonEvent::Ended { id, how, .. } = *e else {
        return None;
    };
    let now = match how {
        End::Merged { .. } => " Now they are one.",
        _ => "",
    };
    Some(format!("{}.{now}", end(id, how)))
}

/// What a mark on the line of time was, if a player did it or could see it.
fn mark(m: &Marker) -> Option<(String, bool)> {
    use crate::deeds::name;
    let thrown = |pos: [f64; 2], vel: [f64; 2]| {
        let r = pos[0].hypot(pos[1]);
        // On its round orbit it goes across its radius, and as fast as that needs.
        let along = (pos[0] * vel[0] + pos[1] * vel[1]).abs() / r;
        let speed = vel[0].hypot(vel[1]) * r.sqrt();
        along > 0.01 || (speed - 1.0).abs() > 0.01
    };
    let text = match m.moons {
        // The hit itself has its mark.
        Some(
            MoonEvent::HandOver { .. }
            | MoonEvent::Density { .. }
            | MoonEvent::Left { .. }
            | MoonEvent::Split { .. },
        ) => return None,
        Some(MoonEvent::Ended { id, how, .. }) => return Some((end(id, how), true)),
        Some(MoonEvent::Add { moon, .. }) => match thrown(moon.pos, moon.vel) {
            true => format!("{} thrown in", name(moon.id)),
            false => format!("{} added", name(moon.id)),
        },
        Some(MoonEvent::Move { id, pos, vel, .. }) => match thrown(pos, vel) {
            true => format!("{} thrown", name(id)),
            false => format!("{} moved", name(id)),
        },
        Some(MoonEvent::Mass {
            id, before, after, ..
        }) => match after > before {
            true => format!("{} made bigger", name(id)),
            false => format!("{} made smaller", name(id)),
        },
        Some(MoonEvent::Remove { id, .. }) => format!("{} put away", name(id)),
        None => match (m.moved_to, m.thrown) {
            (Some(_), Some(_)) => format!("{} thrown", name(0)),
            (Some(_), None) => format!("{} moved", name(0)),
            (None, _) if m.after > m.before => format!("{} made bigger", name(0)),
            (None, _) => format!("{} made smaller", name(0)),
        },
    };
    Some((text, false))
}

/// The large button that stops time or lets it go on. Whether it was clicked.
pub fn play(ui: &mut egui::Ui, rect: Rect, paused: bool) -> bool {
    let name = if paused { "Play" } else { "Pause" };
    let play = ui.interact(rect, ui.scope_id().with("play"), Sense::click());
    play.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let fill = if play.hovered() { PRESS_HOVER } else { PRESS };
    let p = ui.painter();
    let size = if play.is_pointer_button_down_on() {
        30.5
    } else {
        32.0
    };
    p.circle_filled(rect.center(), size, fill);
    let (c, dark) = (rect.center(), Color32::from_rgb(11, 13, 18));
    if paused {
        let points = [(-6.0, -10.0), (11.0, 0.0), (-6.0, 10.0)];
        let points = points.map(|(x, y)| c + vec2(x, y));
        let round = Stroke::new(2.0, dark);
        p.add(egui::Shape::convex_polygon(points.to_vec(), dark, round));
    } else {
        for x in [-4.5, 4.5] {
            let bar = Rect::from_center_size(c + vec2(x, 0.0), vec2(5.0, 18.0));
            p.rect_filled(bar, 1.4, dark);
        }
    }
    play.on_hover_text(format!("{name} (Space)")).clicked()
}

/// Undo, slower, play or pause, faster, and the speed in words.
fn time(ctx: &egui::Context, clock: &mut Clock, d: &Display, at: &Places, act: &mut Actions) {
    let rect = at.undo.union(at.play).union(at.words);
    let usual = PRESETS[clock.preset].speed;
    area(ctx, "time", rect, |ui| {
        // A run from a file, or one that was left and found again, was not made now, but
        // it goes back to before its last throw.
        let throw = clock
            .before_the_last_throw()
            .filter(|_| clock.seek.is_none());
        let undo = d.front.can_undo(clock);
        let undo = undo.map(|words| format!("Take back: {words}"));
        let undo = undo.or(throw.map(|_| "Go back to before the last throw".into()));
        let button = round(ui, at.undo, undo.is_some(), "Undo", turns_back);
        let hint = undo.map_or("Nothing to take back yet".into(), |t| {
            format!("{t} (Ctrl + Z)")
        });
        act.undo |= button.on_hover_text(hint).clicked();

        let to = clock.speed_to_be();
        for (rect, up, name) in [(at.slower, false, "Slower"), (at.faster, true, "Faster")] {
            let next = pace::next(to, usual, up);
            let icon = |p: &egui::Painter, at: Pos2, color| {
                arrows(p, at, if up { 1.0 } else { -1.0 }, color);
            };
            let key = if up { "Up arrow" } else { "Down arrow" };
            let button = round(ui, rect, next.is_some(), name, icon);
            if button.on_hover_text(format!("{name} ({key})")).clicked()
                && let Some(speed) = next
            {
                clock.speed = speed;
            }
        }

        // A moon that waits for a push stops time, and it goes on after.
        let waits = clock.held || d.front.aims;
        let paused = clock.paused && !waits;
        if play(ui, at.play, paused) {
            clock.toggle_pause();
        }

        let slow = clock.slow.active().filter(|s| *s < 0.95 * clock.speed);
        let slow = slow.filter(|_| !clock.paused);
        // What it really does, where that is less than it was asked for.
        let kept = clock.keeps;
        let behind = (kept < pace::BEHIND && !waits && !clock.paused).then_some(kept);
        let word = match (waits, clock.paused, slow, behind) {
            (true, ..) => "Time waits",
            (_, true, ..) => "Paused",
            (_, _, Some(_), _) => "Slow motion",
            (.., Some(_)) => "As fast as it can",
            _ => pace::word(to, usual),
        };
        let color = if slow.is_some() && !waits { PRESS } else { INK };
        let p = ui.painter();
        let text = |y: f32, text: &str, size: f32, color: Color32| {
            let at = at.words.center_top() + vec2(0.0, y);
            p.text(
                at,
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(size),
                color,
            );
        };
        text(13.0, word, 16.5, color);
        let speed = slow.unwrap_or(to) * behind.unwrap_or(1.0);
        text(32.0, &pace::orbits(speed), 12.5, FAINT);
    });
}

/// The things at the bottom. The hand takes them ([`crate::hand`]).
fn things(ctx: &egui::Context, clock: &Clock, d: &mut Display, at: &Places) {
    let balls = d.front.balls.now(ctx, clock.run.next_moon());
    let hand = d.front.hand;
    let full = clock.is_full();
    let whole = at.things[0].union(at.things[2]);
    area(ctx, "things", whole, |ui| {
        let p = ui.painter().clone();
        if let Some(h) = hand.filter(|h| h.thing.is_none()) {
            // A moon from the ring is in the hand: here it is put away.
            let rect = at
                .home
                .with_min_y(at.home.top() + 18.0)
                .shrink2(vec2(0.0, 2.0));
            let (fill, edge) = match h.home {
                true => (PRESS.gamma_multiply(0.22), PRESS),
                false => (Color32::from_black_alpha(90), INK.gamma_multiply(0.55)),
            };
            let p = ctx.layer_painter(ui.layer_id());
            p.rect_filled(rect, 14.0, fill);
            dashes(&p, rect, 14.0, Stroke::new(1.5, edge));
            for (y, text) in [(-10.0, "Let go here"), (10.0, "to put it away")] {
                let at = rect.center() + vec2(0.0, y);
                p.text(
                    at,
                    Align2::CENTER_CENTER,
                    text,
                    FontId::proportional(15.0),
                    INK,
                );
            }
            return;
        }
        // The thin arc that they lie on, not as far as the words for the speed.
        let more = (whole.left() - at.words.right() - 14.0).min(50.0);
        let arc = (0..=40).map(|k| {
            let x = k as f32 / 40.0;
            let y = 70.0 + 13.0 * 4.0 * x * (1.0 - x);
            egui::pos2(
                whole.left() - more + x * (whole.width() + 2.0 * more),
                whole.top() + y,
            )
        });
        let arc = arc.collect::<Vec<_>>();
        let behind = ctx.layer_painter(egui::LayerId::background());
        behind.add(egui::Shape::line(
            arc,
            Stroke::new(1.2, INK.gamma_multiply(0.3)),
        ));
        for (k, (thing, rect)) in THINGS.iter().zip(at.things).enumerate() {
            let r = ui.interact(
                rect,
                ui.scope_id().with(thing.name),
                Sense::click_and_drag(),
            );
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !full, thing.name));
            let taken = hand.is_some_and(|h| h.thing == Some(k));
            let up = ctx.animate_bool(r.id, r.hovered() && hand.is_none());
            let size = thing.size * (1.0 + 0.09 * up);
            let foot = rect.bottom() - 22.0 - thing.over - 7.0 * up;
            let middle = egui::pos2(rect.center().x, foot - 0.5 * thing.size);
            let share = if taken {
                0.18
            } else if full {
                0.4
            } else {
                1.0
            };
            p.image(
                balls[k].id(),
                Rect::from_center_size(middle, vec2(size, size)),
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE.gamma_multiply(share),
            );
            let words = egui::pos2(rect.center().x, rect.bottom() - 11.0);
            let color = INK.gamma_multiply(if full { 0.5 } else { 1.0 });
            p.text(
                words,
                Align2::CENTER_CENTER,
                thing.name,
                FontId::proportional(14.0),
                color,
            );
            if hand.is_none() {
                let r = r.on_hover_cursor(egui::CursorIcon::Grab);
                r.on_hover_text(format!(
                    "{}. Drag it out, or click to take it",
                    tray::heavy(thing.mass)
                ));
            }
        }
    });
    // Not over the ring yet: it is at the pointer.
    if let Some(InHand {
        thing: Some(k),
        at,
        home: true,
    }) = hand
    {
        let over = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("in hand"));
        let size = THINGS[k].size;
        ctx.layer_painter(over).image(
            balls[k].id(),
            Rect::from_center_size(at, vec2(size, size)),
            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
}

/// A dashed line around `rect`, with round corners.
pub fn dashes(p: &egui::Painter, rect: Rect, round: f32, pen: Stroke) {
    let mut path = Vec::new();
    for (k, corner) in [
        rect.right_top() + vec2(-round, round),
        rect.right_bottom() - vec2(round, round),
        rect.left_bottom() + vec2(round, -round),
        rect.left_top() + vec2(round, round),
    ]
    .into_iter()
    .enumerate()
    {
        for q in 0..=6 {
            let turn = (k as f32 - 1.0 + q as f32 / 6.0) * std::f32::consts::FRAC_PI_2;
            path.push(corner + round * vec2(turn.cos(), turn.sin()));
        }
    }
    path.push(path[0]);
    p.extend(egui::Shape::dashed_line(&path, pen, 6.0, 5.0));
}

/// The line of time.
fn line(ctx: &egui::Context, clock: &mut Clock, d: &mut Display, at: &Places, act: &mut Actions) {
    let Some(tl) = clock.timeline.take() else {
        return;
    };
    let tick = clock.run.tick();
    area(ctx, "line", at.line, |ui| {
        let track = at.line.with_max_x(at.line.right() - 126.0);
        let marks = tl.markers.iter().filter_map(|m| {
            let (text, ended) = mark(m)?;
            Some(Mark {
                tick: m.tick,
                before: m.tick.saturating_sub(1),
                text,
                ended,
            })
        });
        let line = Line {
            now: tick,
            end: tl.final_tick,
            marks: marks.collect(),
        };
        let resp = ui.interact(track, ui.scope_id().with("line"), Sense::click_and_drag());
        let say = |tick| orbits(clock, tick);
        if let Some(tick) = line.show(ui, track, resp, &mut d.scrub, say) {
            act.seek = Some(tick);
        }
        let back = clock.looking_back() || clock.is_playback();
        let now = tick as f64 * clock.dt() / moon_period();
        let text = match back {
            true => format!("{now:.1} of {}", orbits(clock, tl.final_tick)),
            false => orbits(clock, tick),
        };
        let right = egui::pos2(at.line.right(), at.line.center().y + 1.0);
        let font = FontId::proportional(14.0);
        ui.painter()
            .text(right, Align2::RIGHT_CENTER, text, font, INK);
    });
    clock.timeline = Some(tl);
}

/// One thing at a time over the bottom: what this moment asks for, what was just done, or
/// what one could do.
fn words(ctx: &egui::Context, clock: &Clock, d: &mut Display, at: &Places, act: &mut Actions) {
    // As it was, and not what egui expects: that is wrong at more than 60 frames a second.
    let dt = ctx.input(|i| i.unstable_dt).min(0.1);
    if let Some(s) = d.front.said.as_mut() {
        s.left -= dt;
    }
    d.front.said.take_if(|s| s.left <= 0.0);
    // Not over what was just said, nor over the way back from the past.
    let free = d.front.said.is_none() && !clock.looking_back() && clock.seek.is_none();
    if d.front.untold && d.front.planets && free {
        d.front.untold = false;
        d.front.say(OUT_THERE, Some(Then::Planets));
    }
    // While something is in the hand, its own words are enough.
    if d.front.hand.is_some() || d.front.aims {
        return;
    }
    if clock.seek.is_some() {
        // In an opened file nothing can be lost.
        let text = match clock.is_playback() {
            true => "Going there.",
            false => "Nothing is lost until you do something new.",
        };
        act.cancel_seek |= says(ctx, at, text, Some("Stop"));
    } else if let Some(s) = &d.front.said {
        let name = s.button.map(|b| match b {
            Then::Undo => "Undo",
            Then::DoAgain => "Do it again",
            Then::Planets => TO_PLANETS,
        });
        if says(ctx, at, &s.text, name) {
            act.undo |= s.button == Some(Then::Undo);
            act.do_again |= s.button == Some(Then::DoAgain);
            act.to_planets |= s.button == Some(Then::Planets);
            d.front.hush();
        }
    } else if clock.looking_back() {
        let what = match clock.paused {
            true => "You went back. Play shows it again.",
            false => "You see again what happened.",
        };
        let text = format!("{what} Do something new, and it goes on from here.");
        if says(ctx, at, &text, Some("Back to the end")) {
            act.seek = clock.timeline.as_ref().map(|t| t.final_tick);
        }
    } else {
        hint(ctx, clock, d, at, dt);
    }
}

/// Say `text`, with a button after it or none. Whether that was clicked.
pub fn says(ctx: &egui::Context, at: &Places, text: &str, button: Option<&str>) -> bool {
    let font = FontId::proportional(15.0);
    let back = ctx.layer_painter(egui::LayerId::background());
    let words = back.layout_no_wrap(text.into(), font.clone(), INK);
    let name = button.map(|b| (b, back.layout_no_wrap(b.into(), font, PRESS_HOVER)));
    let more = name
        .as_ref()
        .map_or(18.0, |(_, g)| g.size().x + 26.0 + 14.0 + 9.0);
    let size = vec2(18.0 + words.size().x + more, 46.0);
    let rect = Align2::CENTER_BOTTOM.anchor_size(at.foot.center_top() - vec2(0.0, 10.0), size);
    area(ctx, "said", rect, |ui| {
        let p = ui.painter();
        p.rect(
            rect,
            20.0,
            GLASS,
            Stroke::new(1.0, EDGE),
            egui::StrokeKind::Inside,
        );
        let y = |g: &egui::Galley| rect.center().y - 0.5 * g.size().y;
        p.galley(
            egui::pos2(rect.left() + 18.0, y(&words)),
            words.clone(),
            INK,
        );
        let Some((name, galley)) = name else {
            return false;
        };
        let size = vec2(galley.size().x + 26.0, 30.0);
        let press = Align2::RIGHT_CENTER.anchor_size(rect.right_center() - vec2(9.0, 0.0), size);
        let r = ui.interact(press, ui.scope_id().with(name), Sense::click());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        let share = if r.hovered() { 0.36 } else { 0.2 };
        let p = ui.painter();
        p.rect_filled(press, 15.0, PRESS.gamma_multiply(share));
        p.galley(egui::pos2(press.left() + 13.0, y(&galley)), galley, INK);
        r.clicked()
    })
}

/// What to do, until somebody has done it.
fn hint(ctx: &egui::Context, clock: &Clock, d: &mut Display, at: &Places, dt: f32) {
    let guided = match &d.guide {
        Some(g) => g.says_back(),
        None => false,
    };
    let which = if guided {
        None
    } else if d.front.card.is_some()
        || d.guide.as_ref().is_some_and(|g| !g.is_over())
        || !clock.can_move_moon()
    {
        d.front.hint = 0.0;
        return;
    } else if !d.front.added && !clock.is_full() {
        Some(0)
    } else if !d.thrown && clock.moon_count() > 0 && !d.front.second {
        Some(1)
    } else if !d.front.chose && clock.moon_count() > 0 {
        Some(2)
    } else {
        return;
    };
    let text = match which {
        Some(k) => HINTS[k],
        None => "Drag this line back, and throw it another way",
    };
    let which = which.unwrap_or(HINTS.len());
    if which != d.front.hint_of {
        // The next one comes at once, if one was there already.
        (d.front.hint_of, d.front.hint) = (which, d.front.hint.min(HINT_AFTER));
    }
    d.front.hint += dt;
    d.front.second |= which == 1 && d.front.hint > HINT_AFTER + HINT_STAYS;
    let shown = ((d.front.hint - HINT_AFTER) / 0.5).clamp(0.0, 1.0);
    if shown > 0.0 {
        let p = ctx.layer_painter(egui::LayerId::background());
        let at = at.foot.center_top() - vec2(0.0, 12.0);
        // Saturn may be right behind it, as bright as the words.
        shade(&p, at - vec2(0.0, 10.0), vec2(290.0, 52.0), 0.75 * shown);
        soft(
            &p,
            at,
            Align2::CENTER_BOTTOM,
            text,
            18.0,
            INK.gamma_multiply(shown),
        );
    }
}

/// All of it, with the panels closed. `warning` is the note about a run whose moon has
/// been moved, and what it means.
pub fn show(
    ctx: &egui::Context,
    clock: &mut Clock,
    d: &mut Display,
    act: &mut Actions,
    warning: Option<(String, [String; 2])>,
) {
    let at = Places::on(ctx.content_rect());
    darken(ctx, &at);
    d.thrown |= clock.thrown;
    head(ctx, clock, d, act, warning);
    line(ctx, clock, d, &at, act);
    time(ctx, clock, d, &at, act);
    things(ctx, clock, d, &at);
    words(ctx, clock, d, &at, act);
    card::show(ctx, clock, d, act);
    d.layout.timeline = clock.timeline.is_some().then_some(at.foot);
}

/// The picture gets dark towards the bottom, or nobody could read what is there.
pub fn darken(ctx: &egui::Context, at: &Places) {
    let p = ctx.layer_painter(egui::LayerId::background());
    let mut dark = egui::Mesh::default();
    for (share, black) in [(0.0, 0.86), (0.3, 0.86), (0.62, 0.55), (1.0, 0.0)] {
        let y = at.foot.bottom() - share * at.foot.height();
        let i = dark.vertices.len() as u32;
        for x in [at.foot.left(), at.foot.right()] {
            let black = Color32::from_black_alpha((255.0 * black) as u8);
            dark.colored_vertex(egui::pos2(x, y), black);
        }
        if i > 0 {
            dark.add_triangle(i - 2, i - 1, i);
            dark.add_triangle(i - 1, i + 1, i);
        }
    }
    p.add(egui::Shape::mesh(dark));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::{self, Stats};
    use crate::sim::MoonChange;

    /// It says how fast it goes, and not how fast it was asked to.
    #[test]
    fn a_run_that_cannot_keep_up_says_so() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut clock = Clock::new(gpu, 1024, 7, None, None, 0).unwrap();
        clock.speed = 256.0;
        let says = |s: &mut Seen, words: [&str; 2]| {
            s.frame(1.0 / 60.0, vec![]);
            let all: Vec<_> = s.words.iter().map(|w| w.0.as_str()).collect();
            assert!(
                words.iter().all(|w| all.contains(w)),
                "{words:?} in {all:?}"
            );
        };
        let mut s = Seen::new(&mut clock, (1280.0, 720.0));
        says(&mut s, ["Very fast", "256 orbits a second"]);
        s.clock.keeps = 0.125;
        says(&mut s, ["As fast as it can", "32 orbits a second"]);
        s.clock.paused = true;
        says(&mut s, ["Paused", "256 orbits a second"]);
    }

    /// The window as a player has it with the panels closed.
    struct Seen<'a> {
        ctx: egui::Context,
        size: egui::Vec2,
        time: f64,
        clock: &'a mut Clock,
        d: Display,
        act: Actions,
        words: Vec<(String, Rect)>,
    }

    impl<'a> Seen<'a> {
        fn new(clock: &'a mut Clock, size: (f32, f32)) -> Self {
            let ctx = egui::Context::default();
            hud::style(&ctx);
            let d = Display {
                show_hud: false,
                ..Default::default()
            };
            let mut s = Self {
                ctx,
                size: size.into(),
                time: 0.0,
                clock,
                d,
                act: Actions::default(),
                words: vec![],
            };
            (0..3).for_each(|_| s.frame(1.0 / 60.0, vec![]));
            s
        }

        fn at(&self) -> Places {
            Places::on(Rect::from_min_size(Pos2::ZERO, self.size))
        }

        /// A frame. What was asked for in it is in `act`, unless nothing was.
        fn frame(&mut self, dt: f64, events: Vec<egui::Event>) {
            self.time += dt;
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let mut act = Actions::default();
            let mut out = self.ctx.run_ui(raw, |ui| {
                act = hud::ui(ui.ctx(), self.clock, &mut self.d, &Stats::default());
            });
            out.textures_delta.clear();
            self.act.undo |= act.undo;
            self.act.card = act.card.or(self.act.card);
            self.act.open_patch |= act.open_patch;
            self.act.do_again |= act.do_again;
            self.act.leave_ring |= act.leave_ring;
            self.act.to_planets |= act.to_planets;
            self.act.to_hole |= act.to_hole;
            self.act.reset_camera |= act.reset_camera;
            self.words.clear();
            for s in &out.shapes {
                if let egui::Shape::Text(t) = &s.shape {
                    let text = t.galley.text().to_owned();
                    self.words.push((text, t.visual_bounding_rect()));
                }
            }
        }

        fn click(&mut self, pos: Pos2) {
            self.act = Actions::default();
            self.frame(1.0 / 60.0, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                let click = egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                };
                self.frame(1.0 / 60.0, vec![click]);
            }
        }

        fn find(&self, text: &str) -> Option<Rect> {
            self.words.iter().find(|w| w.0.contains(text)).map(|w| w.1)
        }

        #[track_caller]
        fn click_on(&mut self, text: &str) {
            let at = self.find(text);
            let at = at.unwrap_or_else(|| panic!("{text}: {:?}", self.words));
            self.click(at.center());
        }
    }

    const SCREENS: [(f32, f32); 5] = [
        (1024.0, 576.0),
        // 1280x720 at 150%, and a small window.
        (853.0, 480.0),
        (1280.0, 720.0),
        (1366.0, 768.0),
        (1600.0, 960.0),
    ];

    /// Everything at the bottom is on the screen and nothing lies on anything else.
    #[test]
    fn the_places_at_the_bottom_keep_off_each_other() {
        for (w, h) in SCREENS {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let at = Places::on(screen);
            let [a, b, c] = at.things;
            let all = [
                at.undo, at.slower, at.play, at.faster, at.words, a, b, c, at.line,
            ];
            for (i, r) in all.iter().enumerate() {
                assert!(at.foot.contains_rect(*r), "{w}: {i} {r:?}");
                for (k, s) in all[..i].iter().enumerate() {
                    let both = r.intersect(*s);
                    let free = both.width() <= 0.0 || both.height() <= 0.0;
                    assert!(free, "{w}: {i} {r:?} on {k} {s:?}");
                }
            }
            for (k, r) in at.things.iter().enumerate() {
                assert_eq!(at.thing_at(r.center()), Some(k));
                assert!(at.is_home(r.center()));
            }
            assert!(!at.is_home(screen.center()) && !at.is_home(at.play.center()));
        }
    }

    /// The whole round orbit of the farthest moon there may be stands over the buttons, and
    /// under the name of the place, on every screen from where the ring is usually seen.
    #[test]
    fn a_far_moon_does_not_go_behind_the_buttons() {
        for (w, h) in SCREENS {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let foot = Places::on(screen).foot.top();
            let mut camera = crate::Camera::new();
            let mut lowest = |lift: f32| {
                camera.lift_to(lift, None);
                let (view, _, _) = camera.matrices(w / h);
                let y = |k: i32, r: f32| {
                    let (s, c) = (k as f32 * 0.05).sin_cos();
                    let at = crate::guides::project(view, r * c, r * s, (w, h), 1.0);
                    at.unwrap().y
                };
                let far = (0..126).map(|k| y(k, 1.0));
                let (low, high) = far.fold((0.0f32, h), |(a, b), y| (a.max(y), b.min(y)));
                // As stretched as a throw makes it: on the screen, over the dark.
                assert!(lift == 0.0 || (0..126).all(|k| y(k, 1.3) < h));
                (low, high)
            };
            let (low, high) = lowest(lift(screen));
            println!("{w}x{h}: {low} of {foot}, {high}");
            assert!(
                low < foot + 0.02 * h && high > 10.0,
                "{w}x{h}: {low} {high}"
            );
            assert!(lowest(0.0).0 > foot, "{w}x{h}: that is what this is for");
        }
    }

    /// The buttons for time do what they show, the speed is said in words, and undo can be
    /// pressed once there is something to take back.
    #[test]
    fn the_big_buttons_work() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        for size in SCREENS {
            let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
            let mut s = Seen::new(&mut c, size);
            let at = s.at();
            assert!(s.find("Normal").is_some() && s.find("one orbit in 16 s").is_some());
            s.click(at.play.center());
            assert!(s.clock.paused);
            s.frame(0.02, vec![]);
            assert!(s.find("Paused").is_some(), "{:?}", s.words);
            s.click(at.play.center());
            assert!(!s.clock.paused);
            let usual = s.clock.speed;
            s.click(at.faster.center());
            assert_eq!(s.clock.speed, 2.0 * usual);
            s.frame(0.02, vec![]);
            assert!(s.find("one orbit in 8 s").is_some(), "{:?}", s.words);
            s.click(at.slower.center());
            s.click(at.slower.center());
            assert_eq!(s.clock.speed, 0.5 * usual);
            s.frame(0.02, vec![]);
            assert!(s.find("one orbit in 32 s").is_some(), "{:?}", s.words);

            s.click(at.undo.center());
            assert!(!s.act.undo, "nothing was done yet");
            let (id, pos, push) = (0, [0.7, 0.0], [0.0; 2]);
            let throw = MoonChange::Throw { id, pos, push };
            s.clock.pending_moons.push(throw);
            s.clock.plan(0.0);
            s.click(at.undo.center());
            assert!(s.act.undo && !s.act.do_again);
        }
    }

    /// The card at a moon: heavy in words, a slider that changes the moon when it is let go
    /// and tells the picture before, and four buttons. In a saved run it can only be read.
    #[test]
    fn the_card_at_a_moon_does_what_it_says() {
        use crate::card::{About, Do, SIZES, Shown};
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        for size in SCREENS {
            let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
            let gm = 2.29e-5;
            c.pending_gm = Some(gm);
            c.plan(0.0);
            let mut s = Seen::new(&mut c, size);
            let at = egui::pos2(0.8 * size.0, 0.3 * size.1);
            let open = |s: &mut Seen| {
                let moon = s.clock.sim().shown_moons(0.0)[0];
                s.d.front.chosen = Some(Shown {
                    moon,
                    at: Some(at),
                    r: 9.0,
                    e: Some(0.0),
                });
                s.d.front.card = Some(Card::new(About::Moon(0), at));
                (0..3).for_each(|_| s.frame(0.02, vec![]));
            };
            open(&mut s);
            for text in ["Moon 1", "As heavy as Pluto", "On a round orbit"] {
                assert!(s.find(text).is_some(), "{text} at {size:?}: {:?}", s.words);
            }
            let free = s.at().foot.top();
            for (text, what, stays) in [
                ("Go there", Do::GoThere(0), false),
                ("Push", Do::Push(0), true),
                ("Copy", Do::Copy(0), false),
                ("Put away", Do::PutAway(0), false),
            ] {
                open(&mut s);
                assert!(s.find(text).unwrap().bottom() < free, "{size:?}");
                s.click_on(text);
                assert_eq!(s.act.card, Some(what), "{size:?}");
                assert_eq!(s.d.front.card.is_some(), stays, "{text}");
            }

            // The knob goes to the right end, step by step, with the button down.
            open(&mut s);
            let row = s.find("Moon 1").unwrap().left_top();
            let words = s.find("On a round orbit").unwrap();
            let y = words.bottom() + 24.0;
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            let x = |k: f32| egui::pos2(row.x + 140.0 + 30.0 * k, y);
            s.act.card = None;
            s.frame(0.02, vec![egui::Event::PointerMoved(x(0.0))]);
            s.frame(0.02, vec![button(x(0.0), true)]);
            for k in 1..=8 {
                s.frame(0.02, vec![egui::Event::PointerMoved(x(k as f32))]);
            }
            let card = s.d.front.card.as_ref().unwrap();
            assert!(card.holds() && s.act.card.is_none(), "{size:?}");
            let (id, mass) = card.sizing().unwrap();
            assert!(id == 0 && (mass / SIZES[1] - 1.0).abs() < 1e-9, "{mass}");
            assert!(
                s.find("heavier than Saturn's moon Titan").is_some(),
                "{:?}",
                s.words
            );
            s.frame(0.02, vec![button(x(8.0), false)]);
            assert_eq!(s.act.card, Some(Do::Weigh(0, mass)));
            assert!(!s.d.front.card.as_ref().unwrap().holds());

            s.click_on("Moon 1");
            assert!(
                s.d.front.card.is_some(),
                "the card is no way to the picture"
            );
            // Gone with its moon.
            s.d.front.chosen = None;
            s.frame(0.02, vec![]);
            assert!(s.d.front.card.is_none());
            // And the ice leads up close.
            s.d.front.card = Some(Card::new(About::Ice, at));
            (0..3).for_each(|_| s.frame(0.02, vec![]));
            assert!(s.find("The ice").is_some());
            s.click_on("See the ice up close");
            assert!(s.act.open_patch && s.d.front.card.is_none());
        }
    }

    /// What was just done is said for some seconds, however many pictures a second there
    /// are, and its button works.
    #[test]
    fn what_was_done_is_said_for_a_while_with_a_way_back() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        let mut s = Seen::new(&mut c, (1280.0, 720.0));
        for rate in [30.0, 60.0, 1000.0] {
            s.d.front.say("Moon 2 is put away.", Some(Then::Undo));
            // It is there from the second frame on.
            s.frame(1.0 / rate, vec![]);
            let mut seconds = 1.0 / rate;
            loop {
                s.frame(1.0 / rate, vec![]);
                if s.find("Moon 2 is put away.").is_none() {
                    break;
                }
                seconds += 1.0 / rate;
            }
            assert!(
                (seconds - f64::from(OFFERS)).abs() < 0.1,
                "{rate}: {seconds}"
            );
        }
        s.d.front.say("Moon 2 is put away.", Some(Then::Undo));
        s.frame(0.02, vec![]);
        s.frame(0.02, vec![]);
        s.click_on("Undo");
        s.frame(0.02, vec![]);
        assert!(s.act.undo && s.find("Moon 2 is").is_none());
        s.d.front.say("Undone: Moon 2 added", Some(Then::DoAgain));
        s.frame(0.02, vec![]);
        s.frame(0.02, vec![]);
        s.click_on("Do it again");
        assert!(s.act.do_again && !s.act.undo);
    }

    /// Moons that meet, fall or fly away are spoken of in a sentence.
    #[test]
    fn it_is_said_how_a_moon_ended() {
        let said = |how| {
            ended(&MoonEvent::Ended {
                tick: 9,
                id: 0,
                how,
            })
            .unwrap()
        };
        let one = "Moon 1 ran into Moon 3. Now they are one.";
        assert_eq!(said(End::Merged { into: 2 }), one);
        assert_eq!(said(End::HitPlanet), "Moon 1 fell into the planet.");
        assert_eq!(said(End::Escaped), "Moon 1 is gone for good.");
        assert_eq!(ended(&MoonEvent::Remove { tick: 9, id: 0 }), None);
    }

    /// The ways on are there from the first moment, calmly, and nothing at the top lies on
    /// anything else, also with a moved moon and close to one: at 1280x720, at 125% and at
    /// 150% of it. After the first throw it is said once that there are planets.
    #[test]
    fn the_ways_on_are_there_from_the_start() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        for size in [(1280.0, 720.0), (1024.0, 576.0), (853.0, 480.0)] {
            let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
            let o = &crate::opening::OPENINGS[0];
            o.begin(gpu, &mut c);
            let guide = crate::opening::Guide::new(o, &c);
            let mut s = Seen::new(&mut c, size);
            (s.d.guide, s.d.front.planets) = (Some(guide), true);
            for away in [false, true] {
                s.d.front.away = away;
                (0..3).for_each(|_| s.frame(0.02, vec![]));
                let top = |w: &&(String, Rect)| w.1.top() < 120.0;
                let all: Vec<_> = s.words.iter().filter(top).cloned().collect();
                let names = [TO_PLANETS, TO_HOLE, "Numbers", "Save clip", "Exploratory"];
                for name in names.iter().chain(away.then_some(&"The whole ring")) {
                    assert!(s.find(name).is_some(), "{name}, {size:?}: {all:?}");
                }
                for (k, (a, at)) in all.iter().enumerate() {
                    for (b, other) in &all[k + 1..] {
                        let apart = !at.intersects(*other);
                        assert!(apart, "{a} and {b} at {size:?}: {at:?}, {other:?}");
                    }
                }
            }
            s.click_on(TO_HOLE);
            assert!(s.act.to_hole && !s.act.to_planets);
            // The moon that is to be grabbed is under it: a click there is for the moon.
            let at = s.find(TO_HOLE).unwrap().center();
            s.d.front.target = Some((at, 24.0));
            s.frame(0.02, vec![]);
            assert!(s.find(TO_HOLE).is_none());
            s.click(at);
            assert!(!s.act.to_hole && !s.act.to_planets);
            s.d.front.target = Some((at + vec2(0.0, 200.0), 24.0));
            (0..3).for_each(|_| s.frame(0.02, vec![]));
            assert!(s.find(TO_HOLE).is_some());
            assert!(s.find(OUT_THERE).is_none());
            (s.d.guide, s.d.front.untold) = (None, true);
            (0..3).for_each(|_| s.frame(0.02, vec![]));
            let said = s.find(OUT_THERE).expect("it is said");
            assert!(said.left() > 0.0 && said.right() < size.0);
            (0..60).for_each(|_| s.frame(0.1, vec![]));
            assert!(s.find(OUT_THERE).is_some());
            (0..60).for_each(|_| s.frame(0.1, vec![]));
            assert!(s.find(OUT_THERE).is_none() && !s.d.front.untold, "once");
        }
    }

    /// The way back from Saturn's ring, and to the whole ring from close by, is a button.
    #[test]
    fn there_is_always_a_way_back() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, 256, 7, None, None, 0).unwrap();
        let mut s = Seen::new(&mut c, (1280.0, 720.0));
        assert!(s.find("Back to the planets").is_none() && s.find("The whole ring").is_none());
        s.d.front.away = true;
        s.frame(0.02, vec![]);
        s.frame(0.02, vec![]);
        s.click_on("The whole ring");
        assert!(s.act.reset_camera && !s.act.leave_ring);
        assert!(s.find(TO_PLANETS).is_none());
        (s.d.front.away, s.d.front.planets) = (false, true);
        s.frame(0.02, vec![]);
        s.frame(0.02, vec![]);
        s.click_on(TO_PLANETS);
        assert!(s.act.to_planets && !s.act.to_hole);
        s.click_on(TO_HOLE);
        assert!(s.act.to_hole && !s.act.to_planets);
        let mut c = Clock::new(gpu, 256, 7, None, None, crate::presets::SATURN).unwrap();
        let mut s = Seen::new(&mut c, (1280.0, 720.0));
        s.d.front.at_saturn = Some("4 May 2027".into());
        s.frame(0.02, vec![]);
        s.frame(0.02, vec![]);
        assert!(s.find("Saturn's ring").is_some() && s.find("4 May 2027").is_some());
        s.click_on("Back to the planets");
        assert!(s.act.leave_ring && !s.act.reset_camera);
    }
}
