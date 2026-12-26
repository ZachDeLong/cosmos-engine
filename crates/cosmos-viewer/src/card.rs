//! The card at the thing that was clicked: what it is, and what can be done with it. And
//! the arrow at its moon, to be pulled ([`crate::aim`]).

use crate::aim::{Sight, arrow, words_in_view};
use crate::deeds;
use crate::frame::{self, FAINT, INK, PRESS};
use crate::hand;
use crate::hud::{Actions, Display};
use crate::sim::Clock;
use crate::tray;
use cosmos_core::run4::MAX_MOONS;
use cosmos_core::scenario::RingKind;
use cosmos_reference::moons::{Moon, disc_radius};
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, vec2};

/// What a card is about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum About {
    Moon(u32),
    Ice,
    Planet,
}

/// The lightest and the heaviest moon that a card makes, as shares of the planet's mass.
/// What a run takes goes farther both ways.
pub const SIZES: [f64; 2] = [4e-7, 3e-4];

pub struct Card {
    pub about: About,
    /// Where it was asked for. A card about a moon goes beside that.
    click: Pos2,
    /// It stays where it was put until it is opened anew.
    at: Option<Pos2>,
    size: egui::Vec2,
    /// The mass while the hand is on the slider, and whether it has let go since.
    slide: Option<(f64, bool)>,
}

impl Card {
    pub fn new(about: About, click: Pos2) -> Self {
        Self {
            about,
            click,
            at: None,
            size: egui::Vec2::ZERO,
            slide: None,
        }
    }

    /// The moon it is about.
    pub fn moon(&self) -> Option<u32> {
        match self.about {
            About::Moon(id) => Some(id),
            _ => None,
        }
    }

    /// The moon whose size the hand is changing, and its mass by now.
    pub fn sizing(&self) -> Option<(u32, f64)> {
        Some((self.moon()?, self.slide?.0))
    }

    /// Whether the hand is on the slider still.
    pub fn holds(&self) -> bool {
        self.slide.is_some_and(|s| !s.1)
    }

    /// The run has taken the new mass.
    pub fn settle(&mut self) {
        self.slide.take_if(|s| s.1);
    }

    /// Where it is on the screen.
    pub fn rect(&self) -> Option<Rect> {
        Some(Rect::from_min_size(self.at?, self.size))
    }

    /// Something else is going on at its moon. After that it looks for a place anew.
    pub fn step_aside(&mut self) {
        self.at = None;
    }
}

/// The moon of the card as the picture shows it.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub moon: Moon,
    /// Where it is, unless the planet stands before it, and how large, in points.
    pub at: Option<Pos2>,
    pub r: f32,
    /// How stretched its orbit is, if it has one.
    pub e: Option<f64>,
}

impl Shown {
    pub fn new(moon: Moon, sight: &Sight, planet: f64) -> Self {
        let r = [moon.r.x, moon.r.y];
        Self {
            moon,
            at: sight.see_past_planet(r),
            r: sight.large(r, disc_radius(moon.gm)),
            e: moon.orbit(planet).map(|o| o.1),
        }
    }
}

/// What a card asks for, of the moon it is about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    GoThere(u32),
    Push(u32),
    Copy(u32),
    PutAway(u32),
    /// Give it this mass.
    Weigh(u32, f64),
}

pub const WIDE: f32 = 310.0;
pub const PAD: f32 = 16.0;
/// Kept free above a card, for the name of the place and the buttons beside it.
const TOP: f32 = 62.0;

const ICE: &str = "In the real rings of Saturn: pieces from a grain of sand to a house. Here they \
                   are all alike.";
const PLANET: &str = "As heavy as Saturn, 95 times the Earth. It holds everything here in place.";
const WATCHED: &str = "This is a saved run. It can only be watched.";

/// The mass where the slider stands at `share` of its way, and back.
fn mass_at(share: f64) -> f64 {
    let [a, b] = SIZES;
    a * (b / a).powf(share.clamp(0.0, 1.0))
}

fn share_of(mass: f64) -> f64 {
    let [a, b] = SIZES;
    ((mass.max(1e-300) / a).ln() / (b / a).ln()).clamp(0.0, 1.0)
}

fn orbit_words(e: Option<f64>) -> &'static str {
    match e {
        None => "On its way out",
        Some(e) if e > 0.06 => "On a stretched orbit",
        Some(_) => "On a round orbit",
    }
}

/// Where a card of `size` goes for something at `at` that has a radius of `r`: beside it
/// on the outer side, or above or below it at the edge, and always between the name of
/// the place and the buttons.
pub fn place(screen: Rect, floor: f32, size: egui::Vec2, at: Pos2, r: f32) -> Pos2 {
    const SIDE: f32 = 14.0;
    let gap = r + 74.0;
    let right = at.x > screen.center().x;
    let beside = |right: bool| match right {
        true => at.x + gap,
        false => at.x - gap - size.x,
    };
    let (left, end) = (screen.left() + SIDE, screen.right() - SIDE - size.x);
    let (top, low) = (screen.top() + TOP, floor - size.y);
    let mut p = egui::pos2(beside(right), at.y - 0.5 * size.y);
    if p.x < left || p.x > end {
        p.x = if right { end } else { left };
        if at.y - gap - size.y >= top {
            p.y = at.y - gap - size.y;
        } else if at.y + gap <= low {
            p.y = at.y + gap;
        } else {
            p.x = beside(!right);
        }
    }
    egui::pos2(
        p.x.min(end).max(left),
        // Rather over the buttons than without its own head.
        p.y.min(low).max(top),
    )
}

/// A picture of 22 points for a button.
fn icon(p: &egui::Painter, middle: Pos2, name: &str, color: Color32) {
    let pen = Stroke::new(1.7, color);
    let o = middle - vec2(11.0, 11.0);
    let at = |(x, y): (f32, f32)| o + vec2(x, y);
    let line = |points: &[(f32, f32)]| {
        p.add(Shape::line(points.iter().copied().map(at).collect(), pen));
    };
    match name {
        GO => {
            p.circle_stroke(at((11.0, 11.0)), 3.2, pen);
            line(&[(3.0, 7.0), (3.0, 3.0), (7.0, 3.0)]);
            line(&[(15.0, 3.0), (19.0, 3.0), (19.0, 7.0)]);
            line(&[(19.0, 15.0), (19.0, 19.0), (15.0, 19.0)]);
            line(&[(7.0, 19.0), (3.0, 19.0), (3.0, 15.0)]);
        }
        PUSH => {
            p.circle_stroke(at((6.0, 16.0)), 3.4, pen);
            line(&[(10.0, 12.0), (18.0, 4.0)]);
            line(&[(12.0, 4.0), (18.0, 4.0), (18.0, 10.0)]);
        }
        COPY => {
            p.circle_stroke(at((8.2, 8.2)), 5.2, pen);
            // Another one behind it.
            let round = (-10..=100).map(|k| {
                let (s, c) = (k as f32 * 0.0262 - 0.75).sin_cos();
                (13.0 + 5.2 * c, 13.0 + 5.2 * s)
            });
            let free = |q: &(f32, f32)| (q.0 - 8.2).hypot(q.1 - 8.2) > 6.9;
            line(&round.filter(free).collect::<Vec<_>>());
        }
        AWAY => {
            line(&[(4.0, 6.0), (18.0, 6.0)]);
            line(&[(8.5, 6.0), (8.5, 3.8), (13.5, 3.8), (13.5, 6.0)]);
            line(&[(6.0, 6.0), (6.9, 18.2), (15.1, 18.2), (16.0, 6.0)]);
            line(&[(9.4, 9.5), (9.4, 14.9)]);
            line(&[(12.6, 9.5), (12.6, 14.9)]);
        }
        _ => {
            line(&[(6.5, 6.5), (15.5, 15.5)]);
            line(&[(15.5, 6.5), (6.5, 15.5)]);
        }
    }
}

pub const GO: &str = "Go there";
pub const PUSH: &str = "Push";
pub const COPY: &str = "Copy";
pub const AWAY: &str = "Put away";
const CLOSE: &str = "Close";

/// A place on the card that can be pressed: a picture, and the word below it if `words`.
/// `rect` is on the screen.
pub fn button(ui: &mut egui::Ui, rect: Rect, name: &str, words: bool, on: bool) -> egui::Response {
    let sense = if on { Sense::click() } else { Sense::hover() };
    let r = ui.interact(rect, ui.scope_id().with(name), sense);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, name));
    let p = ui.painter();
    if on && r.hovered() {
        let share = if r.is_pointer_button_down_on() {
            0.3
        } else {
            0.18
        };
        p.rect_filled(rect, 10.0, PRESS.gamma_multiply(share));
    }
    let color = INK.gamma_multiply(if on { 1.0 } else { 0.35 });
    if words {
        icon(p, rect.center() - vec2(0.0, 9.0), name, color);
        let at = rect.center() + vec2(0.0, 15.0);
        let font = FontId::proportional(13.0);
        p.text(at, Align2::CENTER_CENTER, name, font, color);
    } else {
        icon(p, rect.center(), name, FAINT);
    }
    r
}

/// The card, if there is one. It is not there while the hand holds something.
pub fn show(ctx: &egui::Context, clock: &Clock, d: &mut Display, act: &mut Actions) {
    if d.front.hand.is_some() || d.front.aims {
        d.front.card.iter_mut().for_each(Card::step_aside);
        return;
    }
    let Some(mut card) = d.front.card.take() else {
        return;
    };
    let shown = d.front.chosen;
    let stays = match (card.about, shown) {
        (About::Moon(_), Some(shown)) => moon(ctx, clock, d, act, &mut card, &shown),
        // It is no more.
        (About::Moon(_), None) => false,
        (About::Ice, _) => {
            // From Saturn's ring no way leads there yet.
            let leads = clock.kind() == RingKind::Standard;
            let way = leads.then_some("See the ice up close");
            thing(ctx, act, &mut card, "The ice", ICE, way)
        }
        (About::Planet, _) => {
            let name = match clock.kind() {
                RingKind::Saturn => "Saturn",
                RingKind::Standard => "The planet",
            };
            let text = match clock.kind() {
                RingKind::Saturn => {
                    "95 times as heavy as the Earth. It holds everything here in place."
                }
                RingKind::Standard => PLANET,
            };
            thing(ctx, act, &mut card, name, text, None)
        }
    };
    if stays {
        d.front.card = Some(card);
    }
}

/// The glass of a card and its name. Draws `add` on it, which gets where it begins, and
/// says whether the card stays.
pub fn glass(
    ctx: &egui::Context,
    rect: Rect,
    name: &str,
    add: impl FnOnce(&mut egui::Ui) -> bool,
) -> bool {
    frame::area(ctx, "card", rect, |ui| {
        // Between its buttons it is no way to the picture behind it either.
        ui.interact(rect, ui.scope_id().with("glass"), Sense::click_and_drag());
        let p = ui.painter();
        let edge = Stroke::new(1.0, frame::EDGE);
        p.rect(
            rect,
            14.0,
            frame::GLASS.gamma_multiply(0.94),
            edge,
            egui::StrokeKind::Inside,
        );
        let at = rect.min + vec2(PAD, 25.0);
        let font = FontId::proportional(19.0);
        p.text(at, Align2::LEFT_CENTER, name, font, INK);
        let x = egui::pos2(rect.right() - 24.0, rect.top() + 24.0);
        let x = Rect::from_center_size(x, vec2(32.0, 32.0));
        let closes = button(ui, x, CLOSE, false, true);
        let closes = closes.on_hover_text("Close (Esc)").clicked();
        add(ui) && !closes
    })
}

/// The lowest that a card may reach: what is said over the buttons stays free, if there is
/// room for that.
fn floor(screen: Rect, high: f32) -> f32 {
    let foot = frame::Places::on(screen).foot.top();
    let above = foot - 66.0;
    match above - high >= screen.top() + TOP {
        true => above,
        false => foot - 8.0,
    }
}

/// A card that only says something, with `way` to somewhere or none.
fn thing(
    ctx: &egui::Context,
    act: &mut Actions,
    card: &mut Card,
    name: &str,
    text: &str,
    way: Option<&str>,
) -> bool {
    let screen = ctx.content_rect();
    let font = FontId::proportional(14.5);
    let layer = ctx.layer_painter(egui::LayerId::background());
    let text = layer.layout(text.into(), font.clone(), INK, WIDE - 2.0 * PAD);
    let below = 48.0 + text.size().y + 14.0;
    let high = below + if way.is_some() { 48.0 } else { 0.0 };
    let size = vec2(WIDE, high);
    let click = card.click;
    let at = *card
        .at
        .get_or_insert_with(|| place(screen, floor(screen, high), size, click, -44.0));
    let rect = Rect::from_min_size(at, size);
    card.size = size;
    glass(ctx, rect, name, |ui| {
        ui.painter()
            .galley(rect.min + vec2(PAD, 48.0), text.clone(), INK);
        let Some(way) = way else { return true };
        let press = Rect::from_min_size(rect.min + vec2(PAD, below), vec2(WIDE - 2.0 * PAD, 36.0));
        let r = ui.interact(press, ui.scope_id().with(way), Sense::click());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, way));
        let share = if r.hovered() { 0.36 } else { 0.2 };
        let p = ui.painter();
        p.rect_filled(press, 12.0, PRESS.gamma_multiply(share));
        let words = p.layout_no_wrap(way.into(), font, INK);
        let left = press.center().x - 0.5 * (words.size().x + 28.0);
        icon(p, egui::pos2(left + 9.0, press.center().y), GO, INK);
        let y = press.center().y - 0.5 * words.size().y;
        p.galley(egui::pos2(left + 28.0, y), words, INK);
        let clicked = r
            .on_hover_text("This ring waits meanwhile. (Double-click)")
            .clicked();
        act.open_patch |= clicked;
        !clicked
    })
}

fn moon(
    ctx: &egui::Context,
    clock: &Clock,
    d: &mut Display,
    act: &mut Actions,
    card: &mut Card,
    shown: &Shown,
) -> bool {
    let screen = ctx.content_rect();
    let id = shown.moon.id;
    let watched = clock.is_playback();
    let can = clock.can_move_moon();
    let high = if watched { 176.0 } else { 204.0 };
    let size = vec2(WIDE, high);
    let floor = floor(screen, high);
    let beside = shown.at.unwrap_or(card.click);
    let at = *card
        .at
        .get_or_insert_with(|| place(screen, floor, size, beside, shown.r));
    let rect = Rect::from_min_size(at, size);
    card.size = size;
    // Which moon it is about, if that is not beside it any more.
    if let Some(m) = shown.at {
        let near = rect.clamp(m);
        let far = near.distance(m);
        if far > shown.r + 12.0 {
            let from = m + (near - m) * ((shown.r + 8.0) / far);
            let p = ctx.layer_painter(egui::LayerId::background());
            p.line_segment(
                [from, near],
                Stroke::new(3.2, Color32::from_black_alpha(110)),
            );
            p.line_segment([from, near], Stroke::new(1.2, INK.gamma_multiply(0.75)));
        }
    }
    let mass = card.slide.map_or(shown.moon.gm, |s| s.0);
    _ = d.front.balls.now(ctx, 0);
    let ball = d.front.balls.of(id, mass);
    let full = clock.moon_count() >= MAX_MOONS;
    glass(ctx, rect, &deeds::name(id), |ui| {
        let left = rect.left() + PAD;
        let font = FontId::proportional(14.5);
        let p = ui.painter();
        let line = |text: String, color| p.layout_no_wrap(text, font.clone(), color);
        let mut heavy = line(tray::heavy(mass), INK);
        if heavy.size().x > WIDE - 2.0 * PAD {
            heavy = line(tray::heavy_shortly(mass), INK);
        }
        p.galley(egui::pos2(left, rect.top() + 46.0), heavy, INK);
        let orbit = line(orbit_words(shown.e).into(), FAINT);
        p.galley(egui::pos2(left, rect.top() + 67.0), orbit, FAINT);
        if watched {
            let text = line(WATCHED.into(), FAINT);
            p.galley(egui::pos2(left, rect.top() + 88.0), text, FAINT);
        } else {
            let row = Rect::from_min_size(
                egui::pos2(left, rect.top() + 94.0),
                vec2(WIDE - 2.0 * PAD, 34.0),
            );
            let slid = size_row(ui, row, mass, can, &ball);
            if let Some((to, done)) = slid {
                card.slide = Some((to, done));
                if done {
                    act.card = Some(Do::Weigh(id, to));
                }
            }
        }
        let wide = (WIDE - 16.0) / 4.0;
        let cell = |k: usize| {
            let at = egui::pos2(rect.left() + 8.0 + wide * k as f32, rect.bottom() - 66.0);
            Rect::from_min_size(at, vec2(wide, 58.0)).shrink2(vec2(2.0, 0.0))
        };
        let go = button(ui, cell(0), GO, true, true);
        if go
            .on_hover_text("The view goes there and stays with it. (Double-click)")
            .clicked()
        {
            act.card = Some(Do::GoThere(id));
            return false;
        }
        if watched {
            return true;
        }
        let push = button(ui, cell(1), PUSH, true, can);
        if push
            .on_hover_text("Time waits. Point, and click. (Right drag)")
            .clicked()
        {
            act.card = Some(Do::Push(id));
        }
        let copy = button(ui, cell(2), COPY, true, can && !full);
        let hint = match full {
            true => "Eight is the most there can be here.",
            false => "Puts another one like it in your hand.",
        };
        if copy.on_hover_text(hint).clicked() {
            act.card = Some(Do::Copy(id));
            return false;
        }
        let away = button(ui, cell(3), AWAY, true, can);
        if away
            .on_hover_text("Or drag it back to the bottom. (Delete)")
            .clicked()
        {
            act.card = Some(Do::PutAway(id));
            return false;
        }
        true
    })
}

/// A small moon, a large one, and between them the size. What the hand does to it: the
/// mass, and whether that is where it lets go.
fn size_row(
    ui: &mut egui::Ui,
    row: Rect,
    mass: f64,
    on: bool,
    ball: &egui::TextureHandle,
) -> Option<(f64, bool)> {
    let y = row.center().y;
    let (small, big) = (13.0, 27.0);
    let rail = Rect::from_min_max(
        egui::pos2(row.left() + small + 16.0, y - 11.0),
        egui::pos2(row.right() - big - 16.0, y + 11.0),
    );
    let sense = if on {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let r = ui.interact(
        rail.expand2(vec2(8.0, 4.0)),
        ui.scope_id().with("size"),
        sense,
    );
    let share = share_of(mass);
    r.widget_info(|| egui::WidgetInfo::slider(on, share, "Size"));
    let to = r
        .interact_pointer_pos()
        .map(|p| mass_at(f64::from((p.x - rail.left()) / rail.width())));
    let ends = r.drag_stopped() || r.clicked();
    let share = to.map_or(share, share_of) as f32;
    let p = ui.painter();
    let faint = if on { 1.0 } else { 0.35 };
    for (x, size) in [
        (row.left() + 0.5 * small, small),
        (row.right() - 0.5 * big, big),
    ] {
        p.image(
            ball.id(),
            Rect::from_center_size(egui::pos2(x, y), vec2(size, size)),
            Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
            Color32::WHITE.gamma_multiply(faint),
        );
    }
    let knob = egui::pos2(rail.left() + share * rail.width(), y);
    let ends_of = |x: f32| egui::pos2(x, y);
    let pen = |color: Color32| Stroke::new(4.0, color.gamma_multiply(faint));
    p.line_segment(
        [ends_of(rail.left()), ends_of(rail.right())],
        pen(Color32::from_rgb(58, 60, 68)),
    );
    p.line_segment([ends_of(rail.left()), knob], pen(PRESS));
    let large = if r.hovered() || r.dragged() {
        10.0
    } else {
        9.0
    };
    p.circle_filled(knob, large, INK.gamma_multiply(faint));
    let r = r.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    let to = to.filter(|_| r.dragged() || ends)?;
    Some((to, ends))
}

/// Where the arrow of a chosen moon starts, and its tip: along the moon's way.
fn stub(shown: &Shown, sight: &Sight) -> Option<[Pos2; 2]> {
    const SOON: f64 = 0.01;
    let (at, m) = (shown.at?, &shown.moon);
    let there = sight.see([m.r.x + m.v.x * SOON, m.r.y + m.v.y * SOON])?;
    let way = (there - at).normalized();
    // Seen from right behind it does not go anywhere.
    let way = if way.is_finite() && way != egui::Vec2::ZERO {
        way
    } else {
        vec2(1.0, 0.0)
    };
    let from = at + way * (shown.r + 10.0);
    Some([from, from + way * 46.0])
}

/// Whether a press at `p` is one on that arrow.
pub fn on_arrow(shown: &Shown, sight: &Sight, p: Pos2) -> bool {
    stub(shown, sight).is_some_and(|[_, tip]| tip.distance(p) < 20.0)
}

/// The chosen moon in the picture: the way it goes, a ring round it, and the arrow if it
/// can be `pushed`, with a word on what that is for if `told`. `over` is the pointer, and
/// `under` where the card is.
pub fn paint(
    ctx: &egui::Context,
    shown: &Shown,
    sight: &Sight,
    planet: f64,
    (pushed, told, over): (bool, bool, Option<Pos2>),
    under: Option<Rect>,
) {
    let p = ctx.layer_painter(egui::LayerId::background());
    let Some(at) = shown.at else { return };
    let ring = |q: Pos2| q.distance(at) < shown.r + 7.0;
    let path = shown.moon.orbit_path(planet, 257);
    let path: Vec<_> = path.iter().map(|r| [r.x, r.y]).collect();
    if shown.e.is_some() {
        for run in hand::seen(&path, sight, ring) {
            let dark = Stroke::new(3.0, Color32::from_black_alpha(90));
            p.extend(Shape::dashed_line(&run, dark, 3.0, 5.0));
            let pen = Stroke::new(1.5, Color32::WHITE.gamma_multiply(0.8));
            p.extend(Shape::dashed_line(&run, pen, 3.0, 5.0));
        }
    }
    p.circle_stroke(at, shown.r + 7.0, Stroke::new(1.6, Color32::WHITE));
    let Some([from, tip]) = stub(shown, sight).filter(|_| pushed) else {
        return;
    };
    // The moon is on its way behind its own card.
    if under.is_some_and(|card| card.expand(16.0).contains(tip)) {
        return;
    }
    let hovered = over.is_some_and(|q| on_arrow(shown, sight, q));
    let wide = if hovered { 4.0 } else { 3.0 };
    arrow(&p, from, tip, wide, Color32::WHITE);
    if hovered || told {
        let text = if told {
            "Pull it any way you like"
        } else {
            "Pull"
        };
        // On the side where the arrow is not.
        let (off, align) = match tip.y > at.y + 0.5 * shown.r {
            true => (-shown.r - 14.0, Align2::CENTER_BOTTOM),
            false => (shown.r + 14.0, Align2::CENTER_TOP),
        };
        let free = under.map_or(Rect::NOTHING, |card| card.expand(4.0));
        words_in_view(&p, at + vec2(0.0, off), align, text, sight, free);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [(f32, f32); 4] = [
        (853.0, 480.0),
        (1024.0, 576.0),
        (1280.0, 720.0),
        (1600.0, 960.0),
    ];

    /// Wherever the moon is: the card is on the screen, under the name of the place and
    /// over the buttons at the bottom. And beside the moon, not on it, on every screen
    /// with room for both.
    #[test]
    fn a_card_is_beside_its_moon_and_off_the_buttons() {
        for (w, h) in SCREENS {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let foot = frame::Places::on(screen).foot.top();
            let size = vec2(WIDE, 204.0);
            for i in 0..=20 {
                for k in 0..=20 {
                    let at = egui::pos2(w * i as f32 / 20.0, foot * k as f32 / 20.0);
                    let p = place(screen, floor(screen, size.y), size, at, 12.0);
                    let rect = Rect::from_min_size(p, size);
                    assert!(rect.left() >= 14.0 && rect.right() <= w - 14.0, "{rect:?}");
                    assert!(rect.top() >= TOP && rect.bottom() <= foot, "{w}: {rect:?}");
                    let far = rect.clamp(at).distance(at);
                    assert!(far > 24.0, "{w}: {at:?} {rect:?}");
                }
            }
        }
    }

    #[test]
    fn the_slider_goes_from_a_small_moon_to_a_big_one() {
        for mass in [4e-7, 1e-6, 2.29e-5, 3e-4] {
            assert!((mass_at(share_of(mass)) / mass - 1.0).abs() < 1e-12);
        }
        assert_eq!((share_of(0.0), share_of(1.0)), (0.0, 1.0));
        let step = |k: u32| mass_at(f64::from(k) / 100.0);
        assert!((0..100).all(|k| step(k) < step(k + 1)));
        for t in &tray::THINGS {
            assert!((SIZES[0]..SIZES[1]).contains(&t.mass));
        }
    }

    /// However heavy: the words for it are on one line.
    #[test]
    fn what_a_card_says_fits_on_it() {
        let ctx = egui::Context::default();
        crate::hud::style(&ctx);
        let mut widest: (f32, String) = Default::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            for k in 0..=300 {
                let mass = mass_at(f64::from(k) / 300.0);
                let font = FontId::proportional(14.5);
                let wide = |text: String| {
                    ui.painter()
                        .layout_no_wrap(text, font.clone(), INK)
                        .size()
                        .x
                };
                let whole = wide(tray::heavy(mass));
                let shown = match whole > WIDE - 2.0 * PAD {
                    true => tray::heavy_shortly(mass),
                    false => tray::heavy(mass),
                };
                let wide = wide(shown.clone());
                if wide > widest.0 {
                    widest = (wide, shown);
                }
            }
        });
        out.textures_delta.clear();
        assert!(widest.0 <= WIDE - 2.0 * PAD, "{widest:?}");
        assert_eq!(orbit_words(Some(0.01)), "On a round orbit");
        assert_eq!(orbit_words(Some(0.2)), "On a stretched orbit");
        assert_eq!(orbit_words(None), "On its way out");
    }
}
