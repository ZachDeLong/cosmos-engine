//! The card at a planet, the Moon, the Sun or a star that was clicked: how heavy it is,
//! how large, and what can be done with it. And the things to try with one click.

use super::*;
use crate::card::{AWAY, COPY, GO, PAD, PUSH, WIDE, button, glass, place};
use crate::frame::{FAINT, INK, PRESS};
use cosmos_core::belt_run::{GHOST, least_radius};
use cosmos_core::rng::Rng;
use cosmos_reference::coming::about;
use egui::{Color32, FontId, Pos2, Rect, Sense, Stroke, vec2};

/// The lightest and the heaviest that a card makes, in Suns: a tenth of the Moon, and a
/// star that hardly any is heavier than.
const MASSES: [f64; 2] = [3.7e-9, 30.0];
/// How much larger or smaller than its mass asks for something can be made.
const SIZES: [f64; 2] = [0.3, 10.0];
/// The Sun is gone: what is left weighs less than a small moon.
const NO_SUN: Deed = Deed::Mass {
    id: SUN,
    before: 1.0,
    after: GHOST,
    // As large as a small moon, too.
    radius: 7e-7,
};

/// Said while a push is waited for.
/// To who clicks what waits to be thrown.
const HOW: &str = "Drag it, and let go on the move: then it flies.";
pub const DRAG: &str = "Drag from it: the arrow is the push.";

/// The card of one body, or of the Sun.
pub struct Card {
    pub id: u32,
    click: Pos2,
    /// It stays where it was put.
    at: Option<Pos2>,
    /// What the hand on a slider asks for: which, and where that stands.
    slide: Option<(Row, f64)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Row {
    Mass,
    Size,
}

impl Card {
    pub fn new(id: u32, click: Pos2) -> Self {
        Self {
            id,
            click,
            at: None,
            slide: None,
        }
    }
}

/// What can be tried with one click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Try {
    /// The Moon falls on the Earth.
    Crash,
    NoSun,
    SecondSun,
    HeavyJupiter,
    LostMoon,
    Disorder,
    FallingJupiter,
    HalfSun,
}

impl Try {
    /// So many of [`Self::ALL`] are in plain sight, and the others under "More".
    pub const FIRST: usize = 4;
    pub const ALL: [(Self, &str, &str); 8] = [
        (
            Self::Crash,
            "The Moon falls on the Earth",
            "Slowed down until it comes down at a slant.",
        ),
        (
            Self::SecondSun,
            "A second Sun",
            "As heavy as ours, right through the planets.",
        ),
        (
            Self::FallingJupiter,
            "Jupiter falls inward",
            "It loses half its speed, and comes in as near as Venus.",
        ),
        (
            Self::HalfSun,
            "The Sun at half its weight",
            "Just light enough that it can hardly hold a planet.",
        ),
        (Self::NoSun, "The Sun gone", "Everything flies straight on."),
        (
            Self::HeavyJupiter,
            "Jupiter as heavy as the Sun",
            "And the others where they were.",
        ),
        (
            Self::LostMoon,
            "The Moon let go",
            "It goes half as fast again, and the Earth cannot hold it.",
        ),
        (
            Self::Disorder,
            "All planets thrown into disorder",
            "Each gets a push, another one every time.",
        ),
    ];
}

/// `x` between `a` and `b` on a scale where each part of the way is as much more.
fn share(x: f64, [a, b]: [f64; 2]) -> f64 {
    ((x.max(1e-300) / a).ln() / (b / a).ln()).clamp(0.0, 1.0)
}

fn at_share(share: f64, [a, b]: [f64; 2]) -> f64 {
    a * (b / a).powf(share.clamp(0.0, 1.0))
}

/// How heavy that is, in words.
pub fn heavy(gm: f64) -> String {
    let known = [
        (World::Moon.gm(), "the Moon"),
        (World::Mars.gm(), "Mars"),
        (World::Earth.gm(), "the Earth"),
        (World::Saturn.gm(), "Saturn"),
        (World::Jupiter.gm(), "Jupiter"),
        (1.0, "the Sun"),
    ];
    let lighter = known.iter().rev().find(|k| k.0 <= gm * 1.15);
    let (of, name) = lighter.unwrap_or(&known[0]);
    let how = match gm / of {
        x if x < 0.095 => format!("{:.1}% as", 100.0 * x),
        x if x < 0.45 => format!("{:.0}% as", 100.0 * x),
        ..0.6 => "Half as".into(),
        ..0.87 => "Not quite as".into(),
        ..1.15 => "As".into(),
        ..1.35 => return format!("A little heavier than {name}"),
        ..1.75 => "One and a half times as".into(),
        ..2.5 => "Twice as".into(),
        x => format!("{x:.0} times as"),
    };
    format!("{how} heavy as {name}")
}

/// How large, in words.
fn wide(radius: f64) -> String {
    let km = 2.0 * radius * cosmos_reference::planets::UNIT_KM;
    let digits = 10f64.powf((km.log10().floor() - 2.0).max(0.0));
    let km = (km / digits).round() * digits;
    match km {
        km if km >= 1e6 => format!("{:.3} million km across", km / 1e6)
            .replace("00 million", " million")
            .replace("0 million", " million"),
        km => format!("{} km across", grouped(km as u64)),
    }
}

/// A line with a knob and a word before it. What the hand does to it: where it stands, and
/// whether that is where it lets go.
fn row(ui: &mut egui::Ui, rect: Rect, name: &str, share: f64, on: bool) -> Option<(f64, bool)> {
    let y = rect.center().y;
    let rail = Rect::from_min_max(
        egui::pos2(rect.left() + 58.0, y - 11.0),
        egui::pos2(rect.right() - 6.0, y + 11.0),
    );
    let sense = match on {
        true => Sense::click_and_drag(),
        false => Sense::hover(),
    };
    let r = ui.interact(rail.expand(6.0), ui.scope_id().with(name), sense);
    r.widget_info(|| egui::WidgetInfo::slider(on, share, name));
    let to = r
        .interact_pointer_pos()
        .map(|p| f64::from((p.x - rail.left()) / rail.width()).clamp(0.0, 1.0));
    let ends = r.drag_stopped() || r.clicked();
    let p = ui.painter();
    let faint = if on { 1.0 } else { 0.35 };
    let font = FontId::proportional(14.5);
    let left = egui::pos2(rect.left(), y);
    p.text(left, egui::Align2::LEFT_CENTER, name, font, FAINT);
    let knob = egui::pos2(rail.left() + to.unwrap_or(share) as f32 * rail.width(), y);
    let pen = |color: Color32| Stroke::new(4.0, color.gamma_multiply(faint));
    let [a, b] = [rail.left(), rail.right()].map(|x| egui::pos2(x, y));
    p.line_segment([a, b], pen(Color32::from_rgb(58, 60, 68)));
    p.line_segment([a, knob], pen(PRESS));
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

impl BeltMode {
    /// A click that took and moved nothing, `at` pixels.
    pub(super) fn clicked(&mut self, at: (f64, f64), size: (u32, u32), scale: f64) {
        if !self.is_whole() || self.is_at_sun() {
            return;
        }
        let click = Pos2::new((at.0 / scale) as f32, (at.1 / scale) as f32);
        let what = self.point_at(at, size, scale);
        let star = self.waits.and_then(|r| self.view(size).place(d(r)));
        let star = star.is_some_and(|p| (p[0] - at.0).hypot(p[1] - at.1) < 18.0 * scale);
        let name = self.names.shown.get(&Who::Run(FIRST_NEW - 1));
        if star || name.is_some_and(|n| n.0 > 0.3 && n.1.contains(click)) {
            self.say_for_a_while(HOW.into());
        }
        let id = match what {
            Some(Who::Sun) => Some(SUN),
            Some(Who::Run(id)) if id != FIRST_NEW - 1 => Some(id),
            _ => None,
        };
        (self.card, self.pushes) = (id.map(|id| Card::new(id, click)), None);
    }

    /// Mass, size and place of the body of a card.
    fn of_card(&self, id: u32) -> Option<(Body, System)> {
        let all = self.system();
        let sun = Body {
            id: SUN,
            look: Look::STAR,
            gm: all.sun,
            radius: all.sun_radius,
            r: Vec3::ZERO,
            v: Vec3::ZERO,
        };
        let b = if id == SUN {
            Some(sun)
        } else {
            all.get(id).copied()
        };
        b.filter(|b| b.gm > 2.0 * GHOST).map(|b| (b, all))
    }

    /// On what way it is, in words.
    fn way_words(&self, b: &Body, all: &System) -> String {
        if b.id == SUN {
            return "In the middle of everything".into();
        }
        if self.is_own() {
            return self.own_way_words(b, all);
        }
        let holds = about(all, b);
        let (gm, r, v) = match holds {
            SUN => (all.sun, b.r, b.v),
            id => all
                .get(id)
                .map_or((all.sun, b.r, b.v), |p| (p.gm, b.r - p.r, b.v - p.v)),
        };
        let whom = self.called(holds);
        let moon = Moon {
            id: 0,
            gm: b.gm,
            r,
            v,
        };
        match moon.orbit(gm) {
            Some((a, _)) if a < 200.0 => {
                let days = std::f64::consts::TAU * (a * a * a / (gm + b.gm)).sqrt();
                let days = days * cosmos_reference::planets::unit_days();
                format!("Goes round {whom} in {}", hand::span_text(days))
            }
            _ => "On its way out".into(),
        }
    }

    /// The card, if there is one. It is not there while the hand holds something.
    pub(super) fn show_card(&mut self, ctx: &egui::Context, view: &View) {
        if self.held.is_some() || self.seek.is_some() || !self.is_whole() {
            self.card.iter_mut().for_each(|c| c.at = None);
            return;
        }
        let Some(mut card) = self.card.take() else {
            return;
        };
        let Some((b, all)) = self.of_card(card.id) else {
            return;
        };
        let can = self.is_calm() && self.asleep.is_none();
        let screen = ctx.content_rect();
        // In a system of one's own a world can be of another type.
        let dresses = self.is_own() && b.look != Look::STAR;
        let breaks = self.worlds_break();
        let left = dresses && self.remnants().get(b.id).is_some();
        let size = vec2(WIDE, if dresses { 286.0 } else { 254.0 });
        let ppp = ctx.pixels_per_point();
        let who = if card.id == SUN {
            Who::Sun
        } else {
            Who::Run(card.id)
        };
        let thing = self.things.iter().find(|t| t.who == who);
        let on = thing.and_then(|t| Some((view.place(t.r)?, view.pixels(t))));
        let (beside, r) = on.map_or((card.click, 0.0), |([x, y, _], r)| {
            (Pos2::new(x as f32 / ppp, y as f32 / ppp), r as f32 / ppp)
        });
        let floor = screen.bottom() - 120.0;
        let free = worlds::clear_of(self.names.list, screen);
        let spot = || place(free, floor, size, beside, r.min(200.0) - 40.0);
        let at = *card.at.get_or_insert_with(spot);
        let rect = Rect::from_min_size(at, size);
        // Which one it is about, if that is not beside it any more.
        if on.is_some() {
            let near = rect.clamp(beside);
            let far = near.distance(beside);
            if far > r + 12.0 {
                let from = beside + (near - beside) * ((r + 8.0) / far);
                let p = ctx.layer_painter(egui::LayerId::background());
                let dark = Stroke::new(3.2, Color32::from_black_alpha(110));
                p.line_segment([from, near], dark);
                p.line_segment([from, near], Stroke::new(1.2, INK.gamma_multiply(0.75)));
            }
        }
        let name = match (card.id, thing) {
            (SUN, _) if self.is_own() => "The star",
            (SUN, _) => "The Sun",
            (_, Some(t)) => t.name,
            _ => "Star",
        };
        let gm = match card.slide {
            Some((Row::Mass, x)) => at_share(x, MASSES),
            _ => b.gm,
        };
        let natural = radius_of(b.look, gm);
        let by = match card.slide {
            Some((Row::Size, x)) => at_share(x, SIZES),
            _ => b.radius / radius_of(b.look, b.gm),
        };
        let words = [heavy(gm), wide(natural * by), self.way_words(&b, &all)];
        let full = !self.room();
        let mut deed = None;
        let mut then = None;
        let stays = glass(ctx, rect, name, |ui| {
            let edge = rect.left() + PAD;
            let p = ui.painter();
            for (k, text) in words.iter().enumerate() {
                let color = if k == 0 { INK } else { FAINT };
                let at = egui::pos2(edge, rect.top() + 55.0 + 21.0 * k as f32);
                let font = FontId::proportional(14.5);
                p.text(at, egui::Align2::LEFT_CENTER, text, font, color);
            }
            let line = |k: f32| {
                let at = egui::pos2(edge, rect.top() + 114.0 + 32.0 * k);
                Rect::from_min_size(at, vec2(WIDE - 2.0 * PAD, 30.0))
            };
            let mass = row(ui, line(0.0), "Mass", share(gm, MASSES), can);
            let size = row(ui, line(1.0), "Size", share(by, SIZES), can);
            let slid = mass.map(|m| (Row::Mass, m));
            let slid = slid.or(size.map(|s| (Row::Size, s)));
            if let Some((which, (x, done))) = slid {
                card.slide = (!done).then_some((which, x));
                if done {
                    let after = match which {
                        Row::Mass => at_share(x, MASSES),
                        Row::Size => b.gm,
                    };
                    let by = match which {
                        Row::Mass => by,
                        Row::Size => at_share(x, SIZES),
                    };
                    deed = Some(Deed::Mass {
                        id: b.id,
                        before: b.gm,
                        after,
                        radius: (radius_of(b.look, after) * by).max(least_radius(after)),
                    });
                }
            }
            if dresses {
                deed = Self::look_row(ui, line(2.0), &b, can, left, breaks).or(deed);
            }
            let cells = (WIDE - 16.0) / 4.0;
            let cell = |k: usize| {
                let at = egui::pos2(rect.left() + 8.0 + cells * k as f32, rect.bottom() - 66.0);
                Rect::from_min_size(at, vec2(cells, 58.0)).shrink2(vec2(2.0, 0.0))
            };
            let hint = "The view goes there and stays with it. (Double-click)";
            if button(ui, cell(0), GO, true, true)
                .on_hover_text(hint)
                .clicked()
            {
                then = Some(GO);
                return false;
            }
            let moves = can && b.id != SUN;
            let hint = "Time waits. Then drag an arrow from it.";
            if button(ui, cell(1), PUSH, true, moves)
                .on_hover_text(hint)
                .clicked()
            {
                then = Some(PUSH);
                return false;
            }
            let hint = match full {
                true => "There is no room for another one.",
                false => "Another one like it waits beside it. Take it and throw it.",
            };
            if button(ui, cell(2), COPY, true, can && !full)
                .on_hover_text(hint)
                .clicked()
            {
                then = Some(COPY);
                return false;
            }
            let hint = "Undo brings it back.";
            if button(ui, cell(3), AWAY, true, can)
                .on_hover_text(hint)
                .clicked()
            {
                deed = Some(match b.id {
                    SUN => no_sun(b.gm),
                    id => Deed::Remove { id },
                });
                return false;
            }
            true
        });
        if stays {
            self.card = Some(card);
        }
        if let Some(deed) = deed {
            self.act(deed);
        }
        match then {
            Some(GO) => self.flight.fly(who, &self.things),
            Some(PUSH) => {
                self.pushes = Some(b.id);
                self.paused = true;
                self.said = Some(DRAG.into());
            }
            Some(COPY) => {
                let far = (d(b.r) - view.eye).length();
                // Beside it, where both are in the picture.
                let off = far * view.tan[1] * 0.35;
                (self.kind, self.copied) = (b.look, Some(b));
                if !moons::is_world(b.look) {
                    self.star = b.gm;
                }
                self.waits = Some(b.r + v(view.right * off));
            }
            _ => {}
        }
    }

    /// What `which` does, all at once. It is taken back at once, too.
    pub(super) fn try_it(&mut self, which: Try) {
        if !self.is_calm() || !self.is_whole() {
            return;
        }
        let all = self.system();
        let after = 1.0;
        let deeds: Vec<Deed> = match which {
            Try::NoSun => vec![no_sun(all.sun)],
            Try::HalfSun => vec![Deed::Mass {
                id: SUN,
                before: all.sun,
                after: 0.5 * all.sun,
                radius: radius_of(Look::STAR, 0.5 * all.sun),
            }],
            Try::FallingJupiter => {
                let j = all.get(World::Jupiter.id());
                let to = |j: &Body| Deed::Move {
                    id: j.id,
                    r: j.r,
                    v: j.v * FALLS,
                };
                j.map(to).into_iter().collect()
            }
            Try::SecondSun if !self.room() => vec![],
            Try::SecondSun => {
                let star = for_me(self.run.next_id(), after);
                vec![Deed::Add(self.as_body(&star, Look::STAR))]
            }
            Try::HeavyJupiter => {
                let j = all.get(World::Jupiter.id());
                let to = |j: &Body| Deed::Mass {
                    id: j.id,
                    before: j.gm,
                    after,
                    radius: radius_of(j.look, after),
                };
                j.map(to).into_iter().collect()
            }
            Try::Crash => {
                let two = [World::Moon, World::Earth].map(|w| all.get(w.id()));
                let falls = |m, e| falling(m, e).map(|v| (m.id, m.r, v));
                let [Some(m), Some(e)] = two else {
                    self.said = Some(NOT_THERE.into());
                    return;
                };
                let Some((id, r, v)) = falls(m, e) else {
                    self.said = Some("The Moon is not beside the Earth any more.".into());
                    return;
                };
                vec![Deed::Move { id, r, v }]
            }
            Try::LostMoon => {
                let two = [World::Moon, World::Earth].map(|w| all.get(w.id()));
                let [Some(m), Some(e)] = two else {
                    self.said = Some(NOT_THERE.into());
                    return;
                };
                let v = e.v + (m.v - e.v) * 1.5;
                vec![Deed::Move {
                    id: m.id,
                    r: m.r,
                    v,
                }]
            }
            Try::Disorder => {
                let mut g = Rng::new(self.run.place().tick ^ self.tries);
                self.tries += 1;
                let planets = all.list.iter().filter(|b| World::of(b.look).is_some());
                let planets = planets.filter(|b| b.id != World::Moon.id());
                let push = |b: &Body| {
                    let turn = g.range(-1.2, 1.2);
                    let (s, c) = turn.sin_cos();
                    let by = g.range(0.55, 1.15);
                    let v = Vec3::new(b.v.x * c - b.v.y * s, b.v.x * s + b.v.y * c, b.v.z);
                    let v = v * by;
                    Deed::Move {
                        id: b.id,
                        r: b.r,
                        v,
                    }
                };
                planets.map(push).collect()
            }
        };
        if deeds.is_empty() {
            return;
        }
        let words = Try::ALL.iter().find(|t| t.0 == which).map_or("", |t| t.1);
        // Of what is moved itself the change is no news.
        let moved = |b: &Body| {
            deeds
                .iter()
                .any(|d| matches!(d, Deed::Move { id, .. } if *id == b.id))
        };
        let planets = all.list.iter().filter(|b| is_planet(b));
        let planets = planets.map(|b| (b.id, year_of(&all, b).filter(|_| !moved(b))));
        let planets = planets.collect();
        let from = self.run.place().tick;
        if self.act_all(deeds, Some(words)) {
            self.paused = false;
            self.tried = Some(Tried {
                which,
                from,
                planets,
                // Nobody waits ten years for that one.
                says: (which == Try::Crash).then(|| DAYS.into()),
            });
            match which {
                Try::Crash => {
                    self.flight.fly(Who::Run(World::Earth.id()), &self.things);
                    self.arrives = true;
                }
                // From where one sees it go: four times as far as the Moon is.
                Try::LostMoon => {
                    let earth = Who::Run(World::Earth.id());
                    self.flight.fly_near(earth, 2e-3, &self.things);
                    // Or the Moon is gone before anybody is there to see it.
                    self.arrives = true;
                }
                _ => self.flight.home(&self.things),
            }
            // As fast as it is right for where the camera goes now.
            self.rouse();
        }
    }
}

const DAYS: &str = "It comes down in about five days. Undo puts it back.";
const NOT_THERE: &str = "The Moon or the Earth is not there any more.";
/// The angle at which the Moon comes down, in degrees: half of all hits are steeper.
const SLANT: f64 = 45.0;

/// How fast `m` has to go, along its way round `e`, to touch it at [`SLANT`]: a fall of five
/// days for our Moon. `None`: it is not in its neighbourhood.
fn falling(m: &Body, e: &Body) -> Option<Vec3> {
    let (r, v) = (m.r - e.r, m.v - e.v);
    let (far, touch, gm) = (r.norm(), m.radius + e.radius, m.gm + e.gm);
    let beside = far > 3.0 * touch && far < 0.01 / cosmos_reference::belt::AU;
    let out = r * (1.0 / far);
    let across = v - out * v.dot(out);
    // From rest at that distance, but for what goes across.
    let arm = touch * SLANT.to_radians().sin();
    let falls = 2.0 * gm * (1.0 / touch - 1.0 / far);
    let slow = arm * (falls / (far * far - arm * arm)).sqrt();
    let way = across * (1.0 / across.norm());
    (beside && across.norm() > 0.0).then(|| e.v + way * slow)
}

/// Jupiter keeps so much of its speed, and then comes as near to the Sun as 0.74 au.
const FALLS: f64 = 0.5;
/// Years after which it is told what has become of the planets.
const TOLD_AFTER: f64 = 10.0;

/// What was tried last, and what came of it.
pub(super) struct Tried {
    pub which: Try,
    from: u64,
    /// The planets that were there, and how many days their years had, if they had any.
    planets: Vec<(u32, Option<f64>)>,
    pub says: Option<String>,
}

fn is_planet(b: &Body) -> bool {
    b.id < FIRST_NEW && b.id != World::Moon.id() && World::of(b.look).is_some()
}

/// Days in which `b` goes round the Sun, if it does.
fn year_of(all: &System, b: &Body) -> Option<f64> {
    let gm = all.sun + b.gm;
    let long = 1.0 / (2.0 / b.r.norm() - b.v.norm2() / gm);
    let round = std::f64::consts::TAU * (long.powi(3) / gm).sqrt();
    (long > 0.0).then(|| round * cosmos_reference::planets::unit_days())
}

/// "Mars", "Mars and Venus", "Mars, Venus and the Earth".
fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [all @ .., last] => format!("{} and {last}", all.join(", ")),
    }
}

/// What has become of `planets`, read from where all is now and how fast it goes.
fn what_became(
    all: &System,
    planets: &[(u32, Option<f64>)],
    called: impl Fn(u32) -> String,
) -> String {
    let mass: f64 = all.sun + all.list.iter().map(|b| b.gm).sum::<f64>();
    let (mut gone, mut leave, mut others, mut stay) = (vec![], vec![], vec![], 0);
    // The one whose year has changed most.
    let mut other: Option<(f64, String)> = None;
    for (id, year) in planets {
        let Some(b) = all.get(*id) else {
            gone.push(called(*id));
            continue;
        };
        let free = 0.5 * b.v.norm2() > mass / b.r.norm();
        match about(all, b) {
            SUN if free => leave.push(called(*id)),
            SUN => {
                stay += 1;
                if let (Some(was), Some(now)) = (*year, year_of(all, b)) {
                    let by = (now / was).ln().abs();
                    if by > other.as_ref().map_or(0.02, |o| o.0) {
                        let days = |d: f64| match d {
                            d if d < 1000.0 => format!("{d:.0} days"),
                            d => format!("{:.1} years", d / 365.25),
                        };
                        let who = called(*id);
                        let text =
                            format!("a year of {who} takes {} now, not {}", days(now), days(was));
                        other = Some((by, text));
                    }
                }
            }
            _ => others.push(called(*id)),
        }
    }
    let is = |n: usize, one: &'static str, many: &'static str| if n == 1 { one } else { many };
    let mut all = vec![];
    if !gone.is_empty() {
        all.push(format!(
            "{} {} gone",
            listed(&gone),
            is(gone.len(), "is", "are")
        ));
    }
    if !leave.is_empty() {
        let verb = is(leave.len(), "leaves", "leave");
        all.push(format!("{} {verb} for good", listed(&leave)));
    }
    if !others.is_empty() {
        let verb = is(others.len(), "goes", "go");
        all.push(format!("{} {verb} round something else", listed(&others)));
    }
    all.push(match (stay, planets.len()) {
        (0, _) => "None goes round the Sun any more".into(),
        (a, b) if a == b => format!("All {b} planets still go round the Sun"),
        (a, b) => format!("{a} of {b} still {} round the Sun", is(a, "goes", "go")),
    });
    // Something has come of it also if all are still there.
    if let Some((_, text)) = other.filter(|_| stay == planets.len()) {
        all.push(text);
    }
    let all: Vec<_> = all.iter().map(|s| super::say(s)).collect();
    all.join(" ")
}

impl BeltMode {
    /// After ten years it is told what came of the last thing that was tried.
    pub(super) fn tell_what_came(&mut self) {
        let now = self.run.place().tick;
        let calm = self.is_calm();
        let Some(t) = self.tried.as_mut() else { return };
        if now < t.from {
            self.tried = None;
            return;
        }
        // That one is over within days.
        if t.which == Try::Crash {
            return;
        }
        let past = years(now - t.from) >= TOLD_AFTER;
        if !past {
            t.says = None;
        } else if calm && t.says.is_none() {
            let (planets, which) = (std::mem::take(&mut t.planets), t.which);
            let says = what_became(&self.system(), &planets, |id| self.called(id));
            let says = format!("After {TOLD_AFTER:.0} years: {says}");
            self.say_for_a_while(says.clone());
            if let Some(t) = self.tried.as_mut().filter(|t| t.which == which) {
                (t.planets, t.says) = (planets, Some(says));
            }
        }
    }
}

/// The Sun, which weighs `before`, is gone.
fn no_sun(before: f64) -> Deed {
    match NO_SUN {
        Deed::Mass {
            id, after, radius, ..
        } => Deed::Mass {
            id,
            before,
            after,
            radius,
        },
        d => d,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_heavy_and_how_large_in_words() {
        for (gm, says) in [
            (World::Earth.gm(), "As heavy as the Earth"),
            (World::Uranus.gm(), "15 times as heavy as the Earth"),
            (1.0, "As heavy as the Sun"),
            (0.5, "524 times as heavy as Jupiter"),
            (10.0, "10 times as heavy as the Sun"),
            (3.7e-9, "10% as heavy as the Moon"),
        ] {
            assert_eq!(heavy(gm), says);
        }
        assert_eq!(wide(World::Earth.radius()), "12,700 km across");
        for x in [0.0, 0.3, 1.0] {
            assert!((share(at_share(x, MASSES), MASSES) - x).abs() < 1e-12);
        }
    }

    /// What is told of the starts is so in the sums of the planets themselves, and it is
    /// something: with nothing done all eight stay.
    #[test]
    fn what_comes_of_the_starts() {
        let ten = |change: &dyn Fn(&mut System)| {
            let start = cosmos_reference::planets::whole_on(0, 1, 2_461_400.5);
            let sun = cosmos_reference::whole::SUN_RADIUS;
            let mut all = System::new(1.0, sun, start.bodies);
            let planets = all.list.iter().filter(|b| is_planet(b));
            let own = |b: &Body| year_of(&all, b).filter(|_| b.id != World::Jupiter.id());
            let planets: Vec<_> = planets.map(|b| (b.id, own(b))).collect();
            change(&mut all);
            assert_eq!(planets.len(), 8);
            all.go(TOLD_AFTER * YEAR);
            let name = |id: u32| World::ALL[id as usize].facts().name.to_string();
            what_became(&all, &planets, name)
        };
        let still = ten(&|_| {});
        assert_eq!(still, "All 8 planets still go round the Sun.");
        let half = ten(&|all| all.sun = 0.5);
        let falls = ten(&|all| {
            let j = all.list.iter_mut().find(|b| b.id == World::Jupiter.id());
            let j = j.unwrap();
            j.v = j.v * FALLS;
        });
        println!("half: {half}\nfalls: {falls}");
        assert!(half.contains("for good"), "{half}");
        assert!(
            falls.contains("A year of ") && falls.contains(" now, not "),
            "{falls}"
        );
    }
}
