//! At the Sun: what is around it on the screen, its own time, and eruptions
//! (research/notes/sun-in-game.md). How it is drawn is in `sun_near.rs`.
//!
//! **The Sun has its own time.** What happens on it takes minutes, and the planets go
//! round in years. So while there is nothing but the Sun in the picture, the planets and
//! asteroids wait, unless a thrown star is on its way.

use super::*;
use crate::flight_suns::near::{GoesOn, Want, Without, transits};
use crate::flight_suns::share_of_image;
use crate::frame::{self, FAINT, INK, PRESS, PRESS_HOVER};
use crate::sun::extreme::Kind;
use crate::sun::rhythm::{Event, class_name};
use crate::sun::{self, Activity};
use crate::sun_mode::Pose;
use cosmos_reference::planets::{UNIT_KM, unit_days};
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, vec2};

/// Minutes on the Sun in a second, what that is called, and how it is said.
const SPEEDS: [(f64, &str, &str); 8] = [
    (1.0 / 60.0, "Real time", "a second in a second"),
    (1.0 / 12.0, "Very slow", "5 seconds in a second"),
    (0.25, "Slow", "15 seconds in a second"),
    (0.5, "A bit slower", "30 seconds in a second"),
    (1.0, "Normal", "a minute in a second"),
    (2.0, "Twice as fast", "2 minutes in a second"),
    (4.0, "Fast", "4 minutes in a second"),
    (8.0, "Very fast", "8 minutes in a second"),
];
const NORMAL: i32 = 4;
/// Radius of the disc over the image's height at which one is there, and gone again.
const HERE: [f64; 2] = [0.14, 0.10];
/// Radius of the disc over the image's height at which somebody comes to the Sun: it is still
/// so small that nobody sees its time change.
const COMES: f64 = 0.02;
/// Height in the Sun's radii below which one is low over it.
const LOW_OVER: f64 = 0.5;

pub const FUSION: &str = "The fusion itself is hidden: it goes on deep inside, in the innermost \
                          quarter of the Sun, at 15 million degrees. What you see is its heat \
                          arriving at the surface, after some hundred thousand years on the way: \
                          it makes the ground boil and holds up everything above it.";
pub const REAL: &str = "Real: how large the Sun is, how high its loops and clouds reach, that gas \
                        rains down along loops at 70 km a second, and that an eruption that tears \
                        off climbs at some 450, while others fall back or are only a jet. The \
                        pieces it loses fall back with the Sun's true pull. How it looks was made \
                        after pictures of NASA's Solar Dynamics Observatory.";
pub const MADE_UP: &str = "Made up: which spots there are, and how an eruption tears loose and \
                           glows. All of it is drawn from formulas and not simulated. The glow \
                           around the Sun is shown far too bright: in truth it is a millionth of \
                           the Sun's light. The colours are given, not seen: this is ultraviolet \
                           light of 304 ångström, which helium of some 50,000 degrees sends out. \
                           No eye sees it, and NASA shows it from ember red to white. To the eye \
                           the Sun is white and almost blank. Time runs 60 times too fast, unless \
                           you slow it down to real time.";
pub const RHYTHM: &str = "Flares: how many there are, how large, and how fast their light goes up \
                          and down follows what satellites have counted and measured. Which group of \
                          spots flares and when is made up. The first time you come here, the hour \
                          is chosen so that a large flare begins soon.";
pub const GLOW: &str = "Ultraviolet light in given colours. The glow around the Sun is shown far too \
                        bright.";
pub const HEAT: &str = "The fusion is deep inside; this is its heat arriving at the surface.";
const FLARES: &str = "How often flares come and how their light goes up and down is as measured. \
                      Where and when is made up.";
const FALLS: &str = "The pieces fall back with the Sun's true pull. How an eruption tears loose \
                     and glows is made up.";
pub const HOW: &str =
    "Click the Sun's edge, and an eruption starts there. The wheel brings you closer.";
/// Why there is no button for an eruption.
pub const BUSY: &str = "Your graphics card is busy, so the Sun is shown simpler.";
const SIMPLER: &str = "This graphics card shows a simpler Sun, without eruptions.";
const OTHER: &str =
    "Loops and eruptions are only made for our own Sun. This one is another star now.";
const COMING: &str = "The Sun's loops and eruptions are being made ready.";

#[derive(Default)]
pub struct AtSun {
    /// The Sun is so near that it is what one looks at.
    pub here: bool,
    /// The picture is all Sun, and nothing of the belt has to be worked out for it.
    pub covers: bool,
    /// What somebody has just let go of on the Sun, or so that it hits it.
    pub(super) dropped: Option<u32>,
    /// What falls into the Sun while one is there or on the way there, or was dropped on it.
    pub(super) falls: Option<Falls>,
    pub paused: bool,
    /// Steps up or down from [`NORMAL`].
    speed: i32,
    pub numbers: bool,
    /// An eruption is wanted where it can be seen, and the camera has been sent there.
    wants: bool,
    sent: bool,
    /// Somebody has come to the Sun before.
    came: bool,
    /// Where and when the button went down.
    press: Option<((f64, f64), f64)>,
    /// Pixels of a point.
    points: f64,
    /// Somebody has started one.
    knows: bool,
}

/// A body that falls into the Sun: how far it is from the Sun's middle and how fast, in the
/// units of a run.
#[derive(Clone, Copy, Debug)]
pub(super) struct Falls {
    id: u32,
    far: f64,
    fast: f64,
}

/// Seconds in which it comes nearer by a factor of e, when one is there and on the way there:
/// so one sees it come and is not too late. Also when one has just dropped it on the Sun from
/// afar: then there is time to go there.
const COMES_IN: [f64; 2] = [2.5, 6.0];

/// Of all bodies the one that is in the Sun first, if none is touched: those that are on a
/// way that leads through it. Or only `told`, of which that is known: what pulls at it on
/// the way may still have to bring it there.
fn falls(all: &System, told: Option<u32>) -> Option<Falls> {
    let wide = if told.is_some() { 20.0 } else { 1.0 };
    let hits = |b: &&Body| {
        let (mass, far) = (all.sun + b.gm, b.r.norm());
        let turns = b.r.cross(b.v).norm2();
        let energy = 0.5 * b.v.norm2() - mass / far;
        let long = (1.0 + 2.0 * energy * turns / (mass * mass)).max(0.0).sqrt();
        // One that was just let go does not move yet, and one that was pushed outwards comes back.
        (told.is_some() || b.r.dot(b.v) <= 0.0)
            && turns / mass / (1.0 + long) < wide * (all.sun_radius + b.radius)
    };
    let one = |b: &Body| Falls {
        id: b.id,
        far: b.r.norm(),
        fast: b.v.norm(),
    };
    let real = all.sun > 2.0 * cosmos_core::belt_run::GHOST;
    let some = |f: &Falls| real && told.is_none_or(|id| id == f.id);
    let all = all.list.iter().filter(hits).map(one).filter(some);
    all.min_by(|a, b| (a.far / a.fast).total_cmp(&(b.far / b.fast)))
}

impl AtSun {
    /// The place in [`SPEEDS`] that is `by` from the present one, if there is one.
    fn step(&self, by: i32) -> Option<usize> {
        let to = usize::try_from(NORMAL + self.speed + by).ok()?;
        (to < SPEEDS.len()).then_some(to)
    }

    fn pace(&self) -> (f64, &'static str, &'static str) {
        SPEEDS[self.step(0).expect("never set to another")]
    }

    pub fn change_speed(&mut self, by: i32) {
        if self.step(by).is_some() {
            self.speed += by;
        }
    }
}

impl BeltMode {
    pub fn is_at_sun(&self) -> bool {
        self.at_sun.here
    }

    /// The Sun, or the star in the middle of an own system, if that is there.
    fn sun(&self) -> Option<Thing> {
        let sun = self.things.iter().find(|t| t.who == Who::Sun);
        sun.filter(|_| !self.is_own() || !self.is_middle_empty())
            .copied()
    }

    /// Height of the camera over the Sun's surface, in its radii.
    pub(super) fn over_sun(&self) -> f64 {
        let far = |t: Thing| (t.r - self.flight.eye()).length() / t.radius;
        self.sun().map_or(f64::INFINITY, |t| far(t) - 1.0)
    }

    /// The Sun `dt` seconds later, before the camera and all else move on.
    pub(super) fn live_at_sun(&mut self, dt: f64, size: (u32, u32)) {
        let view = self.view(size);
        let Some(sun) = self.sun() else {
            // It was put away.
            (self.at_sun.here, self.at_sun.covers) = (false, false);
            return;
        };
        let disc = view.pixels(&sun) / view.size[1];
        let was = self.at_sun.here;
        self.at_sun.here = self.flight.at() == Who::Sun && disc > HERE[was as usize];
        let comes = self.at_sun.here || self.flight.comes_to_the_sun();
        let dropped = self.at_sun.dropped;
        self.at_sun.falls = match self.is_whole() && self.is_calm() {
            true if comes => falls(&self.system(), None),
            true if dropped.is_some() => falls(&self.system(), dropped),
            _ => None,
        };
        let falls = self.at_sun.falls;
        self.at_sun.dropped = dropped.filter(|id| falls.is_some_and(|f| f.id == *id || comes));
        if !was && self.at_sun.here {
            self.suns.near.try_again();
        }
        if was && !self.at_sun.here {
            let s = &mut self.at_sun;
            (s.paused, s.wants, s.sent) = (false, false, false);
        }
        self.suns.turn(dt, &view, &self.things);
        let runs = match (self.at_sun.here, self.at_sun.paused) {
            (true, true) => 0.0,
            (true, false) => self.at_sun.pace().0,
            _ => 1.0,
        };
        self.suns.near.ahead += dt * (runs - 1.0);
        if !self.at_sun.came && (self.flight.comes_to_the_sun() || disc > COMES) {
            self.at_sun.came = true;
            self.suns.arrive(view.eye - sun.r, self.lived);
        }
        let minutes = self.suns.minutes(self.lived);
        self.suns.near.go_on(dt, minutes);
        let full = self.suns.near.share() >= 1.0;
        // Whoever goes with a world that falls sees nothing but Sun behind it too, and that
        // world is not to wait.
        self.at_sun.covers = full
            && self.at_sun.here
            && self.maker.is_none()
            && self.seek.is_none()
            && self.held.is_none()
            && self.sky.is_none()
            && self.asleep.is_none();
        if !self.at_sun.here || self.flight.flies() || !self.suns.near.is_ready() {
            return;
        }
        if self.at_sun.wants {
            self.erupt(&view);
        }
    }

    /// Part of the picture where nothing stands before an eruption, in pixels.
    fn free(&self, view: &View) -> [f64; 4] {
        let (k, [w, h]) = (self.at_sun.points.max(1.0), view.size);
        [0.03 * w, 60.0 * k, 0.97 * w, h - 125.0 * k]
    }

    /// Years a second at which one sees what falls into the Sun come down.
    pub(super) fn falls_so_fast(&self) -> f64 {
        self.at_sun.falls.map_or(f64::INFINITY, |f| {
            // No slower than one that falls from rest is soon.
            let least = 0.7 * (1.0 / f.far).sqrt();
            let time = f.far / f.fast.max(least) * YEAR;
            time / COMES_IN[self.flight.flies() as usize]
        })
    }

    /// Something fell into the Sun at `way`: gas flies up there, if one is close by.
    pub(super) fn erupts_where(&mut self, way: DVec3) {
        if self.suns.near.share() > 0.5 && self.suns.near.is_ready() {
            let at = way.normalize_or(DVec3::X);
            self.suns.near.erupt(at, at.any_orthonormal_vector(), 1.0);
        }
    }

    /// Small worlds before the Sun, dark on it.
    fn show_transits(&self, ctx: &egui::Context, view: &View) {
        let ppp = ctx.pixels_per_point();
        let painter = ctx.layer_painter(egui::LayerId::background());
        let near = self.suns.near.share();
        for ([x, y], radius, much) in transits(view, &self.things) {
            let dark = Color32::from_rgb(9, 4, 2).gamma_multiply((near * much) as f32);
            let at = Pos2::new(x as f32 / ppp, y as f32 / ppp);
            painter.circle_filled(at, (radius as f32 / ppp).max(0.8), dark);
        }
    }

    /// Start the eruption that is wanted, or go first to where one can be seen.
    fn erupt(&mut self, view: &View) {
        let place = self.suns.best_place(view, self.free(view));
        if let Some((at, along)) = place {
            self.suns.near.erupt(at, along, 1.0);
        } else if !self.at_sun.sent {
            self.at_sun.sent = true;
            return self.flight.fly(Who::Sun, &self.things);
        }
        (self.at_sun.wants, self.at_sun.sent) = (false, false);
    }

    /// What is made up about the Sun as it is seen from afar: another one than ours has other
    /// colours.
    fn how_drawn(&self) -> &'static str {
        match self.sun().is_none_or(|t| crate::flight_suns::is_ours(&t)) {
            true => sun::HONEST_SUN,
            false => sun::HONEST,
        }
    }

    /// The button, the key or a script asks for an eruption.
    pub(super) fn want_eruption(&mut self) {
        self.at_sun.wants = self.suns.near.is_ready();
        self.at_sun.knows = true;
    }

    /// To where the loops over the largest spots are seen from low above the ground.
    pub(super) fn fly_to_loops(&mut self) {
        let Some(sun) = self.sun() else { return };
        let (eye, right, up) = Pose::edge(&sun::Star::sun()).axes();
        let (eye, ahead) = (eye * sun.radius, up.cross(right));
        let far = 0.35 * sun.radius;
        self.flight.stand(Who::Sun, eye, ahead, far, &self.things);
    }

    /// The left button went down or up. A click on the Sun's edge starts an eruption
    /// there; a drag turns the view, as everywhere.
    pub(super) fn press_at_sun(
        &mut self,
        down: bool,
        mouse: (f64, f64),
        size: (u32, u32),
        scale: f64,
    ) {
        let now = flick_time();
        if down {
            self.at_sun.press = self.at_sun.here.then_some((mouse, now));
            return;
        }
        let Some((at, since)) = self.at_sun.press.take() else {
            return;
        };
        let away = (mouse.0 - at.0).hypot(mouse.1 - at.1);
        let click = away < 5.0 * scale && now - since < 0.5;
        let may = self.at_sun.here && self.suns.near.is_ready() && !self.flight.flies();
        if !click || !may {
            return;
        }
        if let Some((at, along)) = self.suns.edge_at(&self.view(size), mouse) {
            self.suns.near.erupt(at, along, 1.0);
            self.at_sun.knows = true;
        }
    }

    /// What a key does at the Sun. False: the same as elsewhere.
    pub(super) fn key_at_sun(&mut self, key: &Key) -> bool {
        if !self.at_sun.here {
            return false;
        }
        match key {
            Key::Named(NamedKey::Space) => self.at_sun.paused ^= true,
            Key::Named(NamedKey::ArrowUp) => self.at_sun.change_speed(1),
            Key::Named(NamedKey::ArrowDown) => self.at_sun.change_speed(-1),
            // The planets' time is not on the screen.
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowRight) => {}
            Key::Character(c) => match c.as_str() {
                "]" => self.at_sun.change_speed(1),
                "[" => self.at_sun.change_speed(-1),
                "e" | "E" => self.want_eruption(),
                "l" | "L" => self.fly_to_loops(),
                "h" | "H" => self.at_sun.numbers ^= true,
                "1" | "2" | "3" if self.suns.near.is_ready() => {
                    let k = c.as_bytes()[0] - b'1';
                    self.suns.near.wish = Activity::ALL[k as usize];
                }
                "r" | "R" => {}
                _ => return false,
            },
            _ => return false,
        }
        true
    }

    /// Back among the planets, as Esc does.
    pub(super) fn leave_sun(&mut self) {
        if !self.flight.back(&self.things) {
            self.flight.home(&self.things);
        }
    }

    /// How active it is; and `extreme` or `plain`, whatever the card carries, for tests and
    /// pictures.
    pub(super) fn which_sun(&mut self, name: &str) {
        let near = &mut self.suns.near;
        match name {
            "extreme" => near.want = Want::Extreme,
            "plain" => near.want = Want::Plain,
            "quiet" => near.wish = Activity::Quiet,
            "active" => near.wish = Activity::Very,
            _ => near.wish = Activity::Usual,
        }
    }

    // ------------------------------------------------------------ on the screen

    pub(super) fn ui_at_sun(&mut self, ctx: &egui::Context, fps: f64, view: &View) {
        self.at_sun.points = f64::from(ctx.pixels_per_point());
        self.show_transits(ctx, view);
        self.show_flashes(ctx, view);
        self.names.at_sun = true;
        self.show_names(ctx, view);
        self.names.at_sun = false;
        self.sun_head(ctx);
        self.sun_words(ctx, view);
        self.sun_time(ctx);
        self.sun_deeds(ctx);
        self.sun_activity(ctx);
        if self.at_sun.numbers {
            self.sun_numbers(ctx, fps, view);
        }
    }

    /// Where one is, how sure what one sees is, and the way back.
    fn sun_head(&mut self, ctx: &egui::Context) {
        let screen = ctx.content_rect();
        let back = ctx.layer_painter(egui::LayerId::background());
        let corner = screen.min + vec2(110.0, 42.0);
        frame::shade(&back, corner, vec2(340.0, 130.0), 0.8);
        let area =
            egui::Area::new(egui::Id::unique("the Sun")).anchor(Align2::LEFT_TOP, [20.0, 16.0]);
        area.show(ctx, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.spacing_mut().item_spacing.y = 3.0;
            let name = if self.is_own() { "The star" } else { "The Sun" };
            ui.label(RichText::new(name).size(24.0).color(INK));
            match self.suns.near.is_ready() {
                true => {
                    let active = active(self.suns.near.activity);
                    frame::opens(
                        ui,
                        "What is real here?",
                        &[FUSION, REAL, active, RHYTHM, MADE_UP],
                    );
                }
                false => frame::opens(ui, "What is real here?", &[FUSION, self.how_drawn()]),
            }
        });
        let right = Rect::from_min_size(
            egui::pos2(screen.right() - 130.0, screen.top() + 16.0),
            vec2(110.0, 36.0),
        );
        frame::area(ctx, "the Sun's numbers", right, |ui| {
            let panel = frame::pill(ui, right.right_top(), "Numbers", None);
            let hint = "How high you are, and how fast it is drawn (H)";
            self.at_sun.numbers ^= panel.on_hover_text(hint).clicked();
        });
        let text = "Back to the planets";
        let font = FontId::proportional(14.5);
        // As wide as the pill, which is in the middle.
        let wide = back.layout_no_wrap(text.into(), font, INK).size().x + 53.0;
        let from = egui::pos2(screen.center().x - 0.5 * wide, screen.top() + 16.0);
        let rect = Rect::from_min_size(from, vec2(wide, 36.0));
        let go = frame::area(ctx, "from the Sun", rect, |ui| {
            let go = frame::pill(ui, rect.right_top(), text, Some(&frame::back_arrow));
            go.on_hover_text("Esc").clicked()
        });
        if go {
            self.leave_sun();
        }
    }

    /// Slower, stop or go on, faster, and the speed in words.
    fn sun_time(&mut self, ctx: &egui::Context) {
        let at = Row::on(ctx.content_rect());
        let rect = at.slower.union(at.play).union(at.words);
        let s = &mut self.at_sun;
        frame::area(ctx, "the Sun's time", rect, |ui| {
            for (rect, by, name, key) in [
                (at.slower, -1, "Slower", "Down arrow"),
                (at.faster, 1, "Faster", "Up arrow"),
            ] {
                let icon = |p: &egui::Painter, at: Pos2, color| {
                    frame::arrows(p, at, by as f32, color);
                };
                let button = frame::round(ui, rect, s.step(by).is_some(), name, icon);
                if button.on_hover_text(format!("{name} ({key})")).clicked() {
                    s.change_speed(by);
                }
            }
            s.paused ^= frame::play(ui, at.play, s.paused);
            let (_, word, says) = s.pace();
            let word = if s.paused { "Paused" } else { word };
            let p = ui.painter();
            plate(p, at.words.shrink2(vec2(8.0, 2.0)));
            let top = at.words.center_top();
            let one = |y: f32, text: &str, size: f32, color| {
                let font = FontId::proportional(size);
                p.text(top + vec2(0.0, y), Align2::CENTER_CENTER, text, font, color);
            };
            one(13.0, word, 16.5, INK);
            one(32.0, says, 12.5, FAINT);
        });
    }

    /// The eruption, and the way down to the loops or up again.
    fn sun_deeds(&mut self, ctx: &egui::Context) {
        let at = Row::on(ctx.content_rect());
        let low = self.over_sun() < LOW_OVER;
        let ready = self.suns.near.is_ready();
        let (mut erupts, mut goes) = (false, false);
        frame::area(ctx, "the Sun's deeds", at.deeds, |ui| {
            let mut from = at.deeds.left_top();
            if ready {
                let rect = Rect::from_min_size(from, vec2(132.0, 44.0));
                let hint = "Starts one where you can see it (E). Or click the Sun's edge.";
                erupts = large(ui, rect, "Eruption").on_hover_text(hint).clicked();
                from.x = rect.right() + 14.0;
            }
            let (text, hint) = match low {
                true => ("The whole Sun", "From farther away"),
                false => ("Down to the loops", "Low over the ground (L)"),
            };
            let font = FontId::proportional(14.5);
            let words = ui.painter().layout_no_wrap(text.into(), font, INK);
            let right = from + vec2(words.size().x + 28.0, 4.0);
            goes = frame::pill(ui, right, text, None)
                .on_hover_text(hint)
                .clicked();
        });
        if erupts {
            self.want_eruption();
        }
        match (goes, low) {
            (true, true) => self.flight.fly(Who::Sun, &self.things),
            (true, false) => self.fly_to_loops(),
            _ => {}
        }
    }

    /// How active the Sun is: three buttons beside each other.
    fn sun_activity(&mut self, ctx: &egui::Context) {
        let near = &mut self.suns.near;
        if !near.is_ready() {
            return;
        }
        let at = Row::on(ctx.content_rect()).activity;
        frame::area(ctx, "the Sun's activity", at, |ui| {
            let head = at.center_top() + vec2(0.0, -11.0);
            let font = FontId::proportional(12.5);
            let text = match near.is_changing() {
                true => "It is being painted…",
                false => "How active the Sun is",
            };
            let p = ui.painter().clone();
            let wide = p.layout_no_wrap(text.into(), font.clone(), FAINT).size();
            plate(&p, Rect::from_center_size(head, wide));
            p.text(head, Align2::CENTER_CENTER, text, font, FAINT);
            p.rect_filled(at, 0.5 * at.height(), PLATE);
            let wide = at.width() / 3.0;
            for (k, one) in Activity::ALL.into_iter().enumerate() {
                let (name, hint) = match one {
                    Activity::Quiet => ("Quiet", "As in 2009: hardly a spot, a flare in weeks (1)"),
                    Activity::Usual => ("Usual", "As on an average day of 2023 (2)"),
                    Activity::Very => ("Very active", "As in August 2024, at the peak (3)"),
                };
                let from = at.min + vec2(k as f32 * wide, 0.0);
                let rect = Rect::from_min_size(from, vec2(wide, at.height())).shrink(3.0);
                let r = ui.interact(rect, ui.scope_id().with(name), Sense::click());
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                let on = near.wish == one;
                if on || r.hovered() {
                    let fill = if on {
                        PRESS
                    } else {
                        Color32::from_rgb(38, 42, 54)
                    };
                    p.rect_filled(rect, 0.5 * rect.height(), fill);
                }
                let color = if on {
                    Color32::from_rgb(11, 13, 18)
                } else {
                    INK
                };
                let font = FontId::proportional(14.0);
                p.text(rect.center(), Align2::CENTER_CENTER, name, font, color);
                if r.on_hover_text(hint).clicked() {
                    near.wish = one;
                }
            }
        });
    }

    /// How old and how high the eruption is, what one could do, and what is made up.
    fn sun_words(&mut self, ctx: &egui::Context, view: &View) {
        const QUIET: Color32 = Color32::from_rgb(196, 202, 212);
        let screen = ctx.content_rect();
        let at = Row::on(screen);
        let p = ctx.layer_painter(egui::LayerId::background());
        let minutes = self.suns.minutes(self.lived);
        let ready = self.suns.near.is_ready();
        let goes_on = self.suns.goes_on(view, minutes).filter(|_| ready);
        let erupts = goes_on.map(|one| match one {
            GoesOn::Eruption(e) => {
                let since = minutes - e.began;
                let high = (e.top(since) / 10.0).round() as u64 * 10_000;
                let fast = (e.climbs(since) / 10.0).round() * 10.0;
                let how = if fast < 0.0 { "sinks" } else { "climbs" };
                let fast = fast.abs();
                let high = format!("{} km high, {how} {fast:.0} km a second", grouped(high));
                (age(e.kind, since), high)
            }
            GoesOn::Flare(e) => flare(&e, minutes - e.start),
        });
        let middle = egui::pos2(screen.center().x, at.deeds.top());
        let say = |up: f32, text: &str, size: f32, color| {
            let at = middle - vec2(0.0, up);
            let galley = p.layout_no_wrap(text.into(), FontId::proportional(size), color);
            let rect = Rect::from_center_size(at, galley.size());
            plate(&p, rect);
            p.galley(rect.min, galley, color);
        };
        let falls = self.at_sun.falls.map(|f| {
            let km = (f.far - self.system().sun_radius).max(0.0) * UNIT_KM;
            let km = match km {
                km if km < 1e6 => format!("{} km", grouped((km / 1e4).round() as u64 * 10_000)),
                km => format!("{:.1} million km", km / 1e6),
            };
            let what = format!("{} is falling into {}", self.called(f.id), self.called(SUN));
            let fast = f.fast * UNIT_KM / unit_days() / 86_400.0;
            (
                super::say(&what),
                format!("{km} to go, {fast:.0} km a second"),
            )
        });
        if let Some((what, how)) = &falls {
            let what = what.trim_end_matches('.');
            say(44.0, what, 18.0, INK);
            say(22.0, how, 13.5, QUIET);
        } else if let Some(said) = self.news.just_said(self.lived) {
            say(26.0, said, 15.0, WARN);
        } else if let Some((age, high)) = &erupts {
            say(44.0, age, 18.0, INK);
            say(22.0, high, 13.5, QUIET);
        } else if let Some(said) = &self.said {
            say(26.0, said, 15.0, WARN);
        } else if ready && !self.at_sun.knows && !self.flight.flies() {
            say(26.0, HOW, 15.0, QUIET);
        } else if let Some(why) = self.suns.near.without()
            && !self.flight.flies()
        {
            let text = match why {
                Without::Busy => BUSY,
                Without::Coming => COMING,
                Without::Never => SIMPLER,
                Without::Other => OTHER,
            };
            say(26.0, text, 15.0, QUIET);
        }
        // What is made up, for as long as it is to be seen.
        let in_view = self.sun().is_some_and(|t| share_of_image(view, &t) > 0.0);
        let small = match (in_view, &erupts) {
            (true, Some(_)) if matches!(goes_on, Some(GoesOn::Flare(_))) => {
                format!("{FLARES} {GLOW}")
            }
            (true, Some(_)) => format!("{FALLS} {GLOW}"),
            (true, None) if ready => format!("{HEAT} {GLOW}"),
            (true, None) => format!("{HEAT} {}", self.how_drawn()),
            (false, _) => match self.run.record().start().date {
                Some(day) => self.what_is_real(day),
                None => super::HONEST.into(),
            },
        };
        let wide = screen.width() - 40.0;
        let font = FontId::proportional(12.5);
        let mut job = egui::text::LayoutJob::simple(small, font, QUIET, wide);
        job.halign = egui::Align::Center;
        let galley = p.layout_job(job);
        let size = galley.size();
        let top = egui::pos2(screen.center().x, screen.bottom() - 8.0 - size.y);
        let middle = top + vec2(0.0, 0.5 * size.y);
        plate(&p, Rect::from_center_size(middle, size));
        p.galley(top, galley, QUIET);
    }

    fn sun_numbers(&mut self, ctx: &egui::Context, fps: f64, view: &View) {
        let near = &self.suns.near;
        let how = match near.finish().filter(|_| near.is_ready()) {
            Some(f) => format!(
                "Drawn {} a picture, gas in {:.0}% of the pixels",
                if f.samples > 1 { "twice" } else { "once" },
                100.0 * f.gas * f.gas
            ),
            None => "Drawn the simple way, without eruptions".into(),
        };
        // The Sun of a run may be larger than ours.
        let size = self
            .sun()
            .map_or(1.0, |t| t.radius / crate::render::flight::sun_radius());
        let high = self.over_sun() * size * sun::SUN_RADIUS * sun::KM;
        let day = self.date().map(|d| self.day_text(d));
        egui::Window::new(RichText::new("NUMBERS").color(ACCENT))
            .anchor(Align2::RIGHT_TOP, [-20.0, 64.0])
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                ui.label(format!("{fps:.0} fps"));
                ui.label(format!(
                    "{} km above the Sun",
                    grouped(high.max(0.0) as u64)
                ));
                let wide = view.pixel() * high;
                ui.label(format!("A pixel straight below is {wide:.0} km wide"));
                ui.label(how);
                if let Some(day) = day.filter(|_| self.at_sun.covers) {
                    let text = format!("The planets wait on {day}");
                    ui.label(RichText::new(text).color(DIM));
                }
            });
    }
}

/// Behind words. The Sun's ground is so bright that the shade other places have is not enough
/// to read them; before the sky one hardly sees it.
const PLATE: Color32 = Color32::from_rgba_unmultiplied_const(13, 15, 21, 244);

fn plate(p: &egui::Painter, words: Rect) {
    p.rect_filled(words.expand2(vec2(12.0, 2.0)), 8.0, PLATE);
}

/// What is true of a Sun that is so active.
fn active(activity: Activity) -> &'static str {
    match activity {
        Activity::Quiet => {
            "Quiet: as in 2009, when most days had no spot at all. Flares of class C or more \
             come as often as they did that year: one in twelve days."
        }
        Activity::Usual => {
            "Usual: some ten groups of spots in all, about half of them on this side. Flares \
             come as often as on an average day of 2023: some nine of class C or more, and one \
             of class M. There can be hours without one."
        }
        Activity::Very => {
            "Very active: one side has the groups of spots of 8 August 2024, with the most \
             spots since 2002, by their places and sizes in the American summary of that day. \
             The other side, which nobody saw, is made up. Large flares, of class M and X, come \
             as often as from 5 to 11 August 2024: between four and five a day. Small ones are \
             more here than in the lists, which miss many in so bright a light."
        }
    }
}

/// What a flare is called, and how it goes on.
fn flare(e: &Event, since: f64) -> (String, String) {
    let what = match e.class {
        x if x >= 1e-4 => "the strongest of five classes",
        x if x >= 1e-5 => "the second strongest of five classes",
        _ => "the middle one of five classes",
    };
    let how = match since < e.curve.rise {
        true => "getting brighter",
        false => "past its peak",
    };
    let class = class_name(e.class);
    let old = match since as u32 {
        0 => "A flare begins".into(),
        1 => "A flare, 1 minute old".into(),
        n => format!("A flare, {n} minutes old"),
    };
    (old, format!("Class {class}, {what}, {how}"))
}

/// What kind of eruption it is, as soon as one can tell, and how long ago it began.
fn age(kind: Kind, since: f64) -> String {
    let minutes = match since.max(0.0) as u32 {
        0 => return "An eruption begins".into(),
        1 => "1 minute".into(),
        n => format!("{n} minutes"),
    };
    let what = match kind {
        _ if since < 9.0 => "An eruption",
        Kind::Leaves => "An eruption that tears off",
        Kind::Falls => "An eruption that falls back",
        Kind::Jet => "A jet",
    };
    format!("{what}, {minutes} old")
}

/// A button that is the first thing to press.
fn large(ui: &mut egui::Ui, rect: Rect, text: &str) -> egui::Response {
    let r = ui.interact(rect, ui.scope_id().with(text), Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let fill = if r.hovered() { PRESS_HOVER } else { PRESS };
    let p = ui.painter();
    let rect = match r.is_pointer_button_down_on() {
        true => rect.shrink(1.0),
        false => rect,
    };
    p.rect(rect, 22.0, fill, Stroke::NONE, egui::StrokeKind::Inside);
    let font = FontId::proportional(17.0);
    let dark = Color32::from_rgb(11, 13, 18);
    p.text(rect.center(), Align2::CENTER_CENTER, text, font, dark);
    r
}

/// Where the buttons at the bottom are.
struct Row {
    slower: Rect,
    play: Rect,
    faster: Rect,
    words: Rect,
    deeds: Rect,
    activity: Rect,
}

impl Row {
    fn on(screen: Rect) -> Self {
        let (left, middle) = (screen.left(), screen.bottom() - 82.0);
        let round =
            |x: f32, size: f32| Rect::from_center_size(egui::pos2(x, middle), vec2(size, size));
        let words = Rect::from_min_size(egui::pos2(left + 198.0, middle - 22.0), vec2(150.0, 44.0));
        // In the middle, if the time has room beside it.
        const WIDE: f32 = 300.0;
        let from = (screen.center().x - 0.5 * WIDE).max(words.right() + 16.0);
        // Beside that, or above it if there is no room.
        let (wide, right) = (290.0, screen.right() - 20.0);
        let up = if right - wide < from + WIDE + 8.0 {
            84.0
        } else {
            0.0
        };
        let activity = egui::pos2(right - wide, middle - 18.0 - up);
        Self {
            slower: round(left + 42.0, 44.0),
            play: round(left + 104.0, 64.0),
            faster: round(left + 166.0, 44.0),
            words,
            deeds: Rect::from_min_size(egui::pos2(from, middle - 22.0), vec2(WIDE, 44.0)),
            activity: Rect::from_min_size(activity, vec2(wide, 36.0)),
        }
    }
}
