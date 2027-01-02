//! What stands in the window: the choice of two worlds, the arrow and the way they will go,
//! what happened, and what is real and what is made up.

use crate::crash::{CLASSIC, Case};
#[cfg(test)]
use crate::live::Aim;
use crate::live::{Phase, Run, rate};
use crate::outcome::End;
use crate::stuff::Stuff;
use crate::world::{HOUR, KMS, Recipe, SECONDS};
use egui::{Align2, Color32, FontId, Pos2, RichText, Stroke, Ui};
use glam::{DVec3, Vec2};

/// Worlds to choose from: what each is called, and what it is.
pub const KINDS: [(&str, Recipe); 7] = [
    ("Moon", kind(0.0123, 0.02, 0.0)),
    ("Mars", kind(0.107, 0.24, 0.0)),
    ("Earth", kind(1.0, 0.32, 0.0)),
    ("Super-Earth", kind(4.0, 0.32, 0.0)),
    ("Icy moon", kind(0.025, 0.12, 0.46)),
    ("Mercury", kind(0.055, 0.68, 0.0)),
    ("No core", kind(0.5, 0.0, 0.0)),
];

const fn kind(mass: f64, iron: f64, ice: f64) -> Recipe {
    Recipe {
        mass,
        iron,
        ice,
        hot: false,
        day: 0.0,
        cool: None,
    }
}

const fn case(one: Recipe, other: Recipe, angle: f64, speed: f64) -> Case {
    Case {
        worlds: [one, other],
        angle,
        speed,
        ..CLASSIC
    }
}

/// Crashes to begin with.
pub const EXAMPLES: [(&str, Case); 6] = [
    ("The Moon is born", CLASSIC),
    (
        "Two alike merge",
        case(kind(0.5, 0.3, 0.0), kind(0.5, 0.3, 0.0), 30.0, 1.0),
    ),
    (
        "Hit and run",
        case(kind(0.8, 0.3, 0.0), kind(0.5, 0.3, 0.0), 50.0, 1.5),
    ),
    (
        "Blown apart",
        case(kind(0.6, 0.3, 0.0), kind(0.4, 0.3, 0.0), 5.0, 3.6),
    ),
    (
        "An icy moon falls on Mars",
        case(kind(0.107, 0.24, 0.0), kind(0.025, 0.12, 0.46), 40.0, 1.1),
    ),
    (
        "Mars hits a Super-Earth",
        case(kind(4.0, 0.32, 0.0), kind(0.107, 0.24, 0.0), 45.0, 1.3),
    ),
];

const REAL: &str = "Real: both worlds are pieces of iron, rock and ice that push on themselves, are \
                    heated by shocks, melt and boil as measured, and all attract each other, all the \
                    time. Sizes, masses, speeds and times fit each other. What glows does so by its \
                    own heat.";
const MADE_UP: &str = "Made up or shortened: the grain of the ground, the dark crust and its cracks, and \
                       the wisps are painted. A loose piece is a lump hundreds of kilometres wide; it \
                       is drawn as spray and dust. Heat is shown cooler than it is, and no light \
                       carries it away, so things glow for too long. Rock has no strength. There are no \
                       gas giants: our tables hold no hydrogen. Not settled: in fast blows straight on, up to a \
                       fifth of all mass more stays together here than a published rule says.";
const KEYS: &str = "Drag: turn · wheel: nearer, farther · Space: pause · R: aim again · X: cut open · \
                    1 to 6: examples · − and +: speed · F: camera leads · H: hide this · F11: whole \
                    screen · Esc: end";

const DIM: Color32 = Color32::from_gray(165);
const SOFT: Color32 = Color32::from_gray(215);
const AMBER: Color32 = Color32::from_rgb(240, 190, 100);
const BLUE: Color32 = Color32::from_rgb(150, 205, 255);

pub fn visuals() -> egui::Visuals {
    egui::Visuals::dark()
}

/// What was asked for in the panels.
pub enum Ask {
    Go,
    Stay,
    Again,
    Case(usize),
    Recipes([Recipe; 2]),
    Stuff(Stuff),
    /// An angle and a speed at the touch.
    Aim(f64, f64),
    /// The same, and let go at once.
    Once(f64, f64),
    Pause,
    Cut,
    Fast(f64),
    Lead,
}

/// Lengths that a speed of 1 has as an arrow.
pub fn arrow(run: &Run) -> f64 {
    let falls = (2.0 * run.aim.all / run.aim.touch).sqrt();
    0.9 * run.aim.touch / falls
}

/// The speed at which the two would fall together, in km/s.
fn falls(run: &Run) -> f64 {
    (2.0 * run.aim.all / run.aim.touch).sqrt() * KMS
}

/// A mass in words that one can picture.
fn heavy(mass: f64) -> String {
    const MOON: f64 = 0.0123;
    const MARS: f64 = 0.107;
    for (one, name) in [(MOON, "our Moon"), (MARS, "Mars"), (1.0, "the Earth")] {
        if (mass / one - 1.0).abs() < 0.04 {
            return format!("as heavy as {name}");
        }
    }
    if mass < 0.6 * MARS {
        format!("{:.1} times our Moon", mass / MOON)
    } else if mass < 0.3 {
        format!("{:.1} times Mars", mass / MARS)
    } else {
        format!("{mass:.2} times the Earth")
    }
}

#[derive(Default)]
pub struct Panels {
    pub hidden: bool,
}

fn frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(Color32::from_black_alpha(165))
        .corner_radius(8)
        .inner_margin(12)
}

impl Panels {
    /// `size` and `mouse` in pixels of the window; `held`: the hand has the arrow.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        run: &Run,
        size: Vec2,
        mouse: Vec2,
        held: bool,
        each: f64,
        asks: &mut Vec<Ask>,
    ) {
        let aims = run.phase != Phase::Crash;
        if aims {
            aimed(ctx, run, size, mouse, held);
        }
        if self.hidden {
            return;
        }
        if aims {
            choose(ctx, run, asks);
            let_go(ctx, run, asks);
        } else {
            watch(ctx, run, asks);
        }
        egui::Area::new(egui::Id::unique("real"))
            .anchor(Align2::LEFT_BOTTOM, [14.0, -14.0])
            .show(ctx, |ui| {
                frame().show(ui, |ui| {
                    ui.set_max_width(560.0);
                    ui.label(RichText::new(REAL).size(12.0).color(SOFT));
                    ui.label(RichText::new(MADE_UP).size(12.0).color(DIM));
                    ui.label(
                        RichText::new(format!("{KEYS} · {:.0} pictures a second", 1e3 / each))
                            .size(12.0)
                            .color(DIM),
                    );
                });
            });
    }
}

/// 10,000,000: to the next thousand.
fn thousands(many: usize) -> String {
    let k = (many + 500) / 1000;
    if k >= 1000 {
        format!("{},{:03},000", k / 1000, k % 1000)
    } else {
        format!("{k},000")
    }
}

/// The two worlds and what they are made of.
fn choose(ctx: &egui::Context, run: &Run, asks: &mut Vec<Ask>) {
    egui::Area::new(egui::Id::unique("choose"))
        .anchor(Align2::LEFT_TOP, [14.0, 14.0])
        .show(ctx, |ui| {
            frame().show(ui, |ui| {
                ui.set_max_width(300.0);
                ui.label(
                    RichText::new("Two worlds collide")
                        .size(18.0)
                        .color(Color32::WHITE),
                );
                ui.label(RichText::new("Time waits. Choose, aim, let go.").color(DIM));
                ui.add_space(4.0);
                let mut both = run.recipes;
                for (k, name) in ["Larger", "Smaller"].into_iter().enumerate() {
                    ui.separator();
                    ui.push_id(k, |ui| world(ui, name, &mut both[k]));
                }
                if both[1].mass > both[0].mass {
                    both.swap(0, 1);
                }
                if both != run.recipes {
                    asks.push(Ask::Recipes(both));
                }
                // The older formula knows no ice.
                if both.iter().all(|r| r.ice == 0.0) {
                    let mut old = run.stuff == Stuff::Tillotson;
                    let words = "The older rock, to compare (knows no melting)";
                    if ui.checkbox(&mut old, words).changed() {
                        asks.push(Ask::Stuff(if old {
                            Stuff::Tillotson
                        } else {
                            Stuff::Tables
                        }));
                    }
                }
                ui.separator();
                ui.label(RichText::new("Or begin with one of these").color(DIM));
                ui.horizontal_wrapped(|ui| {
                    for (k, (name, _)) in EXAMPLES.iter().enumerate() {
                        if ui.button(*name).clicked() {
                            asks.push(Ask::Case(k));
                        }
                    }
                });
            });
        });
}

fn world(ui: &mut Ui, name: &str, own: &mut Recipe) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).strong().color(Color32::WHITE));
        ui.label(RichText::new(heavy(own.mass)).color(SOFT));
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (name, kind) in KINDS {
            let same = (own.mass, own.iron, own.ice) == (kind.mass, kind.iron, kind.ice);
            if ui.selectable_label(same, name).clicked() {
                *own = Recipe {
                    hot: own.hot,
                    day: own.day,
                    ..kind
                };
            }
        }
    });
    egui::Grid::new("made").num_columns(2).show(ui, |ui| {
        ui.label("Mass, in Earths");
        if let Some(x) = settled(ui, "mass", own.mass, |x| {
            egui::Slider::new(x, 0.01..=5.0)
                .logarithmic(true)
                .max_decimals(3)
        }) {
            own.mass = x;
        }
        ui.end_row();
        let percent = |ui: &mut Ui, id: &str, now: f64, most: f64| {
            settled(ui, id, (100.0 * now).round(), |x| {
                egui::Slider::new(x, 0.0..=(100.0 * most).round())
                    .suffix(" %")
                    .max_decimals(0)
            })
            .map(|x| 0.01 * x)
        };
        ui.label("Iron");
        if let Some(x) = percent(ui, "iron", own.iron, 0.8 - own.ice) {
            own.iron = x;
        }
        ui.end_row();
        ui.label("Ice");
        if let Some(x) = percent(ui, "ice", own.ice, 0.8 - own.iron) {
            own.ice = x;
        }
        ui.end_row();
        ui.label("Turns once in");
        let day = if own.day == 0.0 { NO_TURN } else { own.day };
        if let Some(x) = settled(ui, "day", day, |x| {
            egui::Slider::new(x, 2.0..=NO_TURN).custom_formatter(|x, _| {
                if x > NO_TURN - 0.5 {
                    "not".to_owned()
                } else {
                    format!("{x:.1} h")
                }
            })
        }) {
            own.day = if x > NO_TURN - 0.5 { 0.0 } else { x };
        }
        ui.end_row();
    });
    ui.checkbox(&mut own.hot, "A sea of melt covers it");
}

/// The end of the slider for the turn: it does not turn.
const NO_TURN: f64 = 30.0;

/// A slider that only says its number when the hand has let go of it: worlds are made anew
/// for each.
fn settled(
    ui: &mut Ui,
    id: &str,
    from: f64,
    slider: impl for<'a> FnOnce(&'a mut f64) -> egui::Slider<'a>,
) -> Option<f64> {
    let id = ui.scope_id().with(id);
    let mut now = ui.data(|d| d.get_temp::<f64>(id)).unwrap_or(from);
    let answer = ui.add(slider(&mut now));
    if answer.dragged() || answer.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, now));
        return None;
    }
    ui.data_mut(|d| d.remove::<f64>(id));
    ((now - from).abs() > 1e-9 * from.abs().max(1.0)).then_some(now)
}

/// How they are to meet, and the button.
fn let_go(ctx: &egui::Context, run: &Run, asks: &mut Vec<Ask>) {
    egui::Area::new(egui::Id::unique("go"))
        .anchor(Align2::RIGHT_BOTTOM, [-14.0, -14.0])
        .show(ctx, |ui| {
            frame().show(ui, |ui| {
                ui.set_max_width(380.0);
                let fall = falls(run);
                match run.aim.meets {
                    Some((angle, speed)) => {
                        ui.label(
                            RichText::new(format!("They touch at {:.1} km/s", speed * fall))
                                .size(18.0)
                                .color(Color32::WHITE),
                        );
                        ui.label(RichText::new(how(angle, speed)).color(SOFT));
                        let (mut a, mut s) = (angle.abs(), speed);
                        egui::Grid::new("aim").num_columns(2).show(ui, |ui| {
                            ui.label("Angle");
                            ui.add(
                                egui::Slider::new(&mut a, 0.0..=88.0)
                                    .suffix("°")
                                    .max_decimals(1),
                            );
                            ui.end_row();
                            ui.label("Times the fall");
                            ui.add(egui::Slider::new(&mut s, 1.0..=6.0).max_decimals(2));
                            ui.end_row();
                            ui.label("km/s");
                            let mut own = s * fall;
                            let drag = egui::DragValue::new(&mut own)
                                .speed(0.05)
                                .range(fall..=6.0 * fall)
                                .max_decimals(2);
                            if ui.add(drag).changed() {
                                s = own / fall;
                            }
                            ui.end_row();
                        });
                        if (a - angle.abs()).abs() > 1e-6 || (s - speed).abs() > 1e-6 {
                            asks.push(Ask::Aim(a, s.max(1.0)));
                        }
                        if speed * fall < 2.0 {
                            ui.label(
                                RichText::new(
                                    "Slower than 2 km/s: our tables for rock are less right \
                                     here than for hard blows.",
                                )
                                .color(AMBER),
                            );
                        }
                    }
                    None => {
                        ui.label(
                            RichText::new("They miss each other")
                                .size(18.0)
                                .color(AMBER),
                        );
                        ui.label(
                            RichText::new(format!(
                                "They pass at {:.1} times the distance at which they would touch.",
                                run.aim.near
                            ))
                            .color(SOFT),
                        );
                        if ui.button("Make them meet").clicked() {
                            asks.push(Ask::Aim(45.0, 1.2));
                        }
                    }
                }
                let few = run.worlds.heaps[1].pieces.len();
                if few < 1500 {
                    ui.label(
                        RichText::new(format!(
                            "The smaller one is only {few} pieces: what happens to it is rough."
                        ))
                        .color(AMBER),
                    );
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if run.goes {
                        ui.add(egui::Spinner::new());
                        ui.label("They come to rest first …");
                        if ui.button("Wait").clicked() {
                            asks.push(Ask::Stay);
                        }
                    } else {
                        let go = egui::Button::new(
                            RichText::new("Let go").size(18.0).color(Color32::WHITE),
                        )
                        .fill(Color32::from_rgb(150, 70, 30))
                        .min_size(egui::vec2(120.0, 34.0));
                        if ui.add(go).clicked() {
                            asks.push(Ask::Go);
                        }
                        let pull = "or pull the arrow first";
                        ui.label(RichText::new(pull).color(DIM));
                    }
                });
            });
        });
}

/// How they will meet, in words.
fn how(angle: f64, speed: f64) -> String {
    let way = match angle.abs() {
        a if a < 12.0 => "head-on",
        a if a < 38.0 => "a little to the side",
        a if a < 62.0 => "aslant, as most do",
        _ => "only grazing",
    };
    let fast = match speed {
        s if s < 1.05 => "as fast as they would fall together".to_owned(),
        s => format!("{s:.1} times as fast as a fall together"),
    };
    format!("{:.0}°, {way}; {fast}", angle.abs())
}

/// After they were let go.
fn watch(ctx: &egui::Context, run: &Run, asks: &mut Vec<Ask>) {
    let hours = run.touched() / HOUR;
    egui::Area::new(egui::Id::unique("watch"))
        .anchor(Align2::LEFT_TOP, [14.0, 14.0])
        .show(ctx, |ui| {
            frame().show(ui, |ui| {
                ui.set_max_width(330.0);
                let when = if hours < 0.0 {
                    format!("{:.0} minutes before they touch", -60.0 * hours)
                } else if hours < 1.0 {
                    format!("{:.0} minutes after they touched", 60.0 * hours)
                } else {
                    format!("{hours:.1} hours after they touched")
                };
                ui.label(RichText::new(when).size(18.0).color(Color32::WHITE));
                let [a, b] = [&run.worlds.earth, &run.worlds.theia].map(|w| w.recipe.mass);
                ui.label(RichText::new(format!("{} and {}", heavy(a), heavy(b))).color(SOFT));
                if let Some((angle, speed)) = run.aim.meets {
                    let fast = speed * falls(run);
                    ui.label(
                        RichText::new(format!("{:.0}°, {fast:.1} km/s", angle.abs())).color(SOFT),
                    );
                }
                let speed = if run.paused {
                    "Paused".to_owned()
                } else {
                    let slow = run.really < 0.9 * run.fast;
                    let why = if slow { " (all the card can do)" } else { "" };
                    let own = run.really * rate(run.touched()) * SECONDS;
                    // Millions of pieces are slow: there each one counts.
                    let step = if own < 20.0 { 1.0 } else { 10.0 };
                    format!(
                        "{:.0} times as fast as life{why}",
                        (own / step).round() * step
                    )
                };
                ui.label(RichText::new(speed).color(DIM));
                let many = thousands(run.first.0.pieces.len());
                ui.label(RichText::new(format!("{many} pieces")).color(DIM));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button("Aim again").clicked() {
                        asks.push(Ask::Again);
                    }
                    if ui
                        .button(if run.paused { "Go on" } else { "Pause" })
                        .clicked()
                    {
                        asks.push(Ask::Pause);
                    }
                    let cut = if run.style.cut { "Whole" } else { "Cut open" };
                    if ui.button(cut).clicked() {
                        asks.push(Ask::Cut);
                    }
                    if !run.led && ui.button("Lead").clicked() {
                        asks.push(Ask::Lead);
                    }
                });
                ui.horizontal(|ui| {
                    for (fast, name) in [
                        (0.25, "¼×"),
                        (0.5, "½×"),
                        (1.0, "1×"),
                        (2.0, "2×"),
                        (4.0, "4×"),
                    ] {
                        if ui.selectable_label(run.fast == fast, name).clicked() {
                            asks.push(Ask::Fast(fast));
                        }
                    }
                });
                if let Some((angle, speed)) = run.aim.meets {
                    ui.label(RichText::new("Once more, but").color(DIM));
                    ui.horizontal(|ui| {
                        let a = angle.abs();
                        if ui.button("straighter").clicked() {
                            asks.push(Ask::Once((a - 5.0).max(0.0), speed));
                        }
                        if ui.button("more aslant").clicked() {
                            asks.push(Ask::Once((a + 5.0).min(85.0), speed));
                        }
                        if ui.button("slower").clicked() {
                            asks.push(Ask::Once(a, (0.9 * speed).max(1.0)));
                        }
                        if ui.button("faster").clicked() {
                            asks.push(Ask::Once(a, (1.1 * speed).min(6.0)));
                        }
                    });
                }
            });
        });
    // What happened, once it can be told.
    if let Some(v) = &run.verdict
        && told(run)
    {
        egui::Area::new(egui::Id::unique("verdict"))
            .anchor(Align2::CENTER_TOP, [0.0, 26.0])
            .show(ctx, |ui| {
                frame().show(ui, |ui| {
                    ui.set_max_width(560.0);
                    ui.label(RichText::new(&v.words).size(20.0).color(Color32::WHITE));
                    if v.end == End::Merged && hours < 12.0 {
                        ui.label(RichText::new("So far: much still falls back.").color(DIM));
                    }
                });
            });
    }
}

/// Before this nobody can say how it ends.
fn told(run: &Run) -> bool {
    run.touched() > 3.0 * HOUR
}

/// The arrow, the way the two will go, and where they touch.
fn aimed(ctx: &egui::Context, run: &Run, size: Vec2, mouse: Vec2, held: bool) {
    let p = ctx.layer_painter(egui::LayerId::background());
    let scale = ctx.pixels_per_point();
    let view = run.eye.view();
    let on = |x: DVec3| -> Option<Pos2> {
        let at = view.on(x, size)? / scale;
        Some(Pos2::new(at.x, at.y))
    };
    let [a, b] = run.stand();
    // Both move around their common middle.
    let (m, n) = (run.worlds.earth.mass, run.worlds.theia.mass);
    let all = m + n;
    let mut way = vec![];
    let mut aim = run.aim;
    aim.follow(|x, _| way.push(x));
    let middle = (a * m + b * n) / all;
    let miss = run.aim.meets.is_none();
    let colour = if miss { AMBER } else { BLUE };
    for (share, wide, faint) in [(m / all, 2.0, 0.85), (-n / all, 1.5, 0.35)] {
        let line: Vec<Pos2> = way.iter().filter_map(|x| on(middle + *x * share)).collect();
        for part in line.windows(2).step_by(2) {
            p.line_segment(
                [part[0], part[1]],
                Stroke::new(wide, colour.gamma_multiply(faint)),
            );
        }
    }
    let ring = |x: DVec3, radius: f64, stroke: Stroke| {
        if let Some(at) = on(x) {
            p.circle_stroke(at, view.wide(x, radius, size) / scale, stroke);
        }
    };
    if let (Some(x), false) = (way.last(), miss) {
        let thin = Stroke::new(1.5, colour.gamma_multiply(0.6));
        let (one, other) = (middle - *x * (n / all), middle + *x * (m / all));
        ring(one, run.worlds.earth.radius, thin);
        ring(other, run.worlds.theia.radius, thin);
        let r = run.worlds.earth.radius / run.aim.touch;
        if let Some(at) = on(one + (other - one) * r) {
            p.circle_filled(at, 4.0, Color32::WHITE);
        }
    }
    // The arrow.
    let tip = b + run.aim.v * arrow(run);
    let (Some(from), Some(to)) = (on(b), on(tip)) else {
        return;
    };
    let mouse = Pos2::new(mouse.x / scale, mouse.y / scale);
    let near = held || to.distance(mouse) < 34.0 / scale;
    let own = if near { Color32::WHITE } else { AMBER };
    let d = to - from;
    if d.length() > 4.0 {
        let e = d.normalized();
        let side = egui::vec2(-e.y, e.x);
        p.line_segment([from, to - e * 10.0], Stroke::new(4.0, own));
        p.add(egui::Shape::convex_polygon(
            vec![
                to + e * 4.0,
                to - e * 14.0 + side * 9.0,
                to - e * 14.0 - side * 9.0,
            ],
            own,
            Stroke::NONE,
        ));
    }
    p.circle_stroke(
        to,
        if near { 17.0 } else { 14.0 },
        Stroke::new(1.5, own.gamma_multiply(0.7)),
    );
    let text = format!("{:.1} km/s now", run.aim.v.length() * KMS);
    let font = FontId::proportional(14.0);
    p.text(
        to + egui::vec2(22.0, 0.0),
        Align2::LEFT_CENTER,
        text,
        font.clone(),
        own,
    );
    for (x, w) in [(a, &run.worlds.earth), (b, &run.worlds.theia)] {
        if let Some(at) = on(x) {
            let under = view.wide(x, w.radius, size) / scale + 14.0;
            p.text(
                at + egui::vec2(0.0, under),
                Align2::CENTER_CENTER,
                heavy(w.recipe.mass),
                font.clone(),
                SOFT,
            );
        }
    }
    if run.waits() {
        let at = Pos2::new(0.5 * size.x / scale, 24.0);
        let text = "The worlds come to rest while you aim";
        p.text(at, Align2::CENTER_CENTER, text, font, DIM);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crash::Worlds;

    /// Every world that the sliders can ask for can be made, and every example meets as it
    /// says.
    #[test]
    fn millions_have_two_commas() {
        assert_eq!(thousands(99_990), "100,000");
        assert_eq!(thousands(1_000_000), "1,000,000");
        assert_eq!(thousands(10_000_400), "10,000,000");
    }

    #[test]
    fn all_choices_can_be_made() {
        for mass in [0.01, 0.1, 1.0, 5.0] {
            for (iron, ice) in [(0.0, 0.0), (0.8, 0.0), (0.0, 0.8), (0.4, 0.4), (0.3, 0.01)] {
                for hot in [false, true] {
                    let own = Recipe {
                        hot,
                        ..kind(mass, iron, ice)
                    };
                    let w = crate::world::World::new(&own, Stuff::Tables);
                    assert!((w.mass / mass - 1.0).abs() < 1e-3, "{own:?}: {}", w.mass);
                    println!("{mass} {iron} {ice} {hot}: {:.3} wide", w.radius);
                    assert!(w.radius > 0.1 && w.radius < 3.0, "{own:?}: {}", w.radius);
                }
            }
        }
        for (name, case) in EXAMPLES {
            let worlds = Worlds::of(&case.worlds, 5_000, Stuff::Tables);
            let asked = Aim::at(case.angle, case.speed, &worlds);
            let (angle, speed) = Aim::from(asked.x, asked.v, &worlds).meets.expect(name);
            assert!((angle.abs() - case.angle).abs() < 0.5, "{name}: {angle}");
            assert!((speed / case.speed - 1.0).abs() < 0.01, "{name}: {speed}");
        }
    }
}
