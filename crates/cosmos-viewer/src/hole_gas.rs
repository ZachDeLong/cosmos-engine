//! The star that key 1 throws at the black hole, torn as gas (research/notes/gas-in-game.md).
//! Not with `--no-gas-star`, and not on built-in graphics.
//!
//! It falls at another hole, of 10,000 Suns: the one that is shown would swallow it whole.
//! The picture goes dark, that of the gas takes its place, and whatever was there before
//! waits as it was. Only one of the two is ever drawn, and only one of the two pacers runs.

use crate::hole::Hole;
use crate::hole_mode::{Honest, Pose};
use crate::hud::DIM;
use cosmos_gas::card::Card;
use cosmos_gas::draw::View;
use cosmos_gas::show::Show;
use cosmos_gas::throw::{LAWS, Record, SECONDS, Shares};
use egui::{Color32, RichText};
use glam::{DMat3, DQuat};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use winit::keyboard::{Key, NamedKey};

/// Seconds in which a picture goes dark, and in which the next one comes.
const DIMS: f64 = 0.4;
/// For how long the change of the hole is said large, and other things are said.
const LARGE: f64 = 6.5;
const SAID: f64 = 4.0;
/// Milliseconds of the card at once while the star comes to rest beside the picture.
const EACH: f64 = 5.0;
/// The eye at first: how far away, and where from the way of the star, which comes from the
/// right and is seen from above (degrees).
const FAR: f64 = 120.0;
const WIDE: f64 = 42.0;
const ROUND: f64 = -75.0;
const ABOVE: f64 = 30.0;
/// How near and how far the eye may go.
const NEAREST: f64 = 20.0;
const FARTHEST: f64 = 600.0;
/// Farther from the hole's middle than this, in degrees, the gas's picture has nothing.
const DRAWN: f64 = 79.0;
/// When the stream runs into itself, and when hardly any of it is still to come, in GM/c³: both
/// measured, the first with 100,000 to a million pieces.
const MEETS: f64 = 1_940.0;
const CLOUD: f64 = 4_000.0;
/// The slowest and the fastest the player may ask for.
const SPEEDS: (f64, f64) = (0.125, 4.0);

pub const HONEST: Honest = Honest {
    measured: "The 9,096 brightest stars.",
    worked_out: "Every piece of gas pushes on its neighbours, is heated where gas runs into gas, \
                 and falls as Einstein says around a hole that does not spin. The gas's own \
                 weight holds the star together, and then the stream until it is back at the \
                 hole: a smooth thin rope, with no time to break into clumps. How the hole \
                 bends the light and changes its colour. Bright gas is gas that was heated.",
    made_up: "The way of the star, a tight oval. A real one would come from far away: half of it \
              would fly off, and the rest would take far longer to come back. The colours are of \
              gas 30,000 times cooler, and 70,000 once it has spread, or it would shine in \
              X-rays. The stream before that is pale blue, as gas of its true heat looks, but \
              you see into it, where a real one is opaque. The threads in it are painted: they \
              go with the gas. Real gas would hide the hole: here you see far into it, and what \
              lies between you and the hole is thinned out. Once the gas has spread, all that is \
              finer than a piece of it is painted: threads that are drawn out as the gas is. \
              Whether there are holes of 10,000 Suns is not known. The Milky Way.",
    left_out: "Light that gets out and cools the gas, and light that presses on it. How long light \
               takes. Magnetism, burning, spin, and a disc that was there before. Where the gas \
               goes round for long, its slow swirls are not to be trusted.",
};

/// What is done once the gas is dark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Then {
    /// Nothing: what was there before goes on.
    Back,
    /// The same throw again.
    Again,
    /// Another star falls, or the eye flies.
    Star(usize),
    Fly,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// The hole that was there is shown.
    Away,
    /// It is, until the star has come to rest.
    Waits,
    /// It goes dark. Then the gas comes, or what was wished for meanwhile.
    Comes(Option<Then>),
    /// The gas is shown.
    Here,
    /// It goes dark.
    Leaves(Then),
}

/// What the hole's own mode has to do after a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    Nothing,
    /// The gas is gone; this comes now.
    Back(Then),
}

pub struct GasStar {
    card: Card,
    making: Option<Receiver<Box<Show>>>,
    /// How much of the star's rest is done, in percent.
    rested: Arc<AtomicU32>,
    pub show: Option<Box<Show>>,
    stage: Stage,
    /// The star lies where it begins and has not moved.
    fresh: bool,
    /// How dark it is, 0 to 1.
    pub dark: f64,
    pub record: Option<Record>,
    pub goal: Pose,
    pub now: Pose,
    first: Pose,
    /// Seconds since the throw, and what is said for a while.
    since: f64,
    said: Option<(&'static str, f64)>,
    /// Width of the picture over its height.
    aspect: f64,
    /// What the throw says about the hole that was there.
    why: Option<&'static str>,
}

/// The game's card as the gas takes it.
pub fn card(ctx: &cosmos_gpu::GpuContext) -> Card {
    Card {
        instance: ctx.instance.clone(),
        adapter: ctx.adapter.clone(),
        device: ctx.device.clone(),
        queue: ctx.queue.clone(),
    }
}

/// From the axes of the gas to those of the hole's place, so that an eye which sees the hole
/// like this sees the way of the star as [`ROUND`] and [`ABOVE`] say.
pub fn turned(eye: &Pose) -> DQuat {
    let axes = |round: f64, above: f64| {
        let s = crate::hole::Seen::at(1.0, above, round);
        DMat3::from_cols(s.right, s.up, s.eye)
    };
    let to = axes(eye.round, eye.above) * axes(ROUND, ABOVE).transpose();
    DQuat::from_mat3(&to).normalize()
}

/// How the gas sees what this eye sees.
pub fn view(eye: &Pose, turn: DQuat) -> View {
    let (s, back) = (eye.seen(), turn.inverse());
    View {
        eye: back * s.eye,
        right: back * s.right,
        up: back * s.up,
        ahead: back * s.up.cross(s.right),
        tan: s.tan,
    }
}

impl GasStar {
    /// The star is made and comes to rest on a thread of its own. `hole`: for its painted sky.
    pub fn new(card: Card, hole: &Hole, format: wgpu::TextureFormat, pieces: usize) -> Self {
        let (send, get) = channel();
        let (own, night) = (card.clone(), hole.night());
        let rested = Arc::new(AtomicU32::new(0));
        let tell = rested.clone();
        crate::beside::spawn(move || {
            // Not after all others, as other such threads: this one is in the driver again and
            // again. If a busy processor has no turn for it there, every picture waits for it,
            // up to a third of a second. But first the giant's first pictures.
            let rest = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
            rest(300);
            let between = |done: f64| {
                tell.store((100.0 * done.min(1.0)) as u32, Ordering::Relaxed);
                rest(1);
            };
            let mut show = Show::in_game(&own, pieces, format, EACH, between, night);
            show.warm(&own, format, EACH, || rest(12));
            // Nobody waits for it once the hole is left.
            let _ = send.send(Box::new(show));
        });
        Self::waiting(card, Some(get), rested, None)
    }

    fn waiting(
        card: Card,
        making: Option<Receiver<Box<Show>>>,
        rested: Arc<AtomicU32>,
        show: Option<Box<Show>>,
    ) -> Self {
        Self {
            card,
            making,
            rested,
            show,
            stage: Stage::Away,
            fresh: true,
            dark: 0.0,
            record: None,
            goal: Pose::START,
            now: Pose::START,
            first: Pose::START,
            since: 0.0,
            said: None,
            aspect: 16.0 / 9.0,
            why: None,
        }
    }

    /// With a star that is ready.
    #[cfg(test)]
    pub fn with(card: Card, show: Show) -> Self {
        Self::waiting(card, None, Arc::default(), Some(Box::new(show)))
    }

    /// Whether the star still comes to rest, and takes a part of the card.
    pub fn is_making(&self) -> bool {
        self.making.is_some()
    }

    /// Whether it falls, or will once it is ready.
    pub fn is_asked(&self) -> bool {
        self.stage != Stage::Away
    }

    /// Whether the hole that was there waits as it is.
    pub fn is_on(&self) -> bool {
        matches!(self.stage, Stage::Comes(_) | Stage::Here | Stage::Leaves(_))
    }

    /// Whether the picture is that of the gas.
    pub fn is_shown(&self) -> bool {
        matches!(self.stage, Stage::Here | Stage::Leaves(_))
    }

    /// Key 1 at a hole that does not spin. `why`: what is wrong with that hole. False: there is
    /// no gas, because the card failed.
    pub fn throw(&mut self, why: Option<&'static str>) -> bool {
        if self.making.is_none() && self.show.is_none() {
            return false;
        }
        if self.stage == Stage::Away {
            (self.stage, self.since, self.said) = (Stage::Waits, 0.0, None);
            self.why = why;
        }
        true
    }

    /// Whoever wants something else no longer waits for the star.
    pub fn forget(&mut self) {
        if self.stage == Stage::Waits {
            self.stage = Stage::Away;
        }
    }

    /// `dt` seconds later. `eye`: where the hole is seen from that is shown now.
    pub fn step(&mut self, dt: f64, eye: &Pose) -> Does {
        if let Some(get) = &self.making {
            match get.try_recv() {
                Ok(show) => (self.show, self.making) = (Some(show), None),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    // Then the star that is no gas falls.
                    self.making = None;
                    if self.stage == Stage::Waits {
                        self.stage = Stage::Away;
                        return Does::Back(Then::Star(0));
                    }
                }
            }
        }
        self.since += dt;
        if let Some((_, left)) = &mut self.said {
            *left -= dt;
            if *left <= 0.0 {
                self.said = None;
            }
        }
        if self.stage == Stage::Waits && self.show.is_some() {
            (self.stage, self.since) = (Stage::Comes(None), 0.0);
        }
        let darker = matches!(self.stage, Stage::Comes(_) | Stage::Leaves(_));
        let by = if darker { dt } else { -dt } / DIMS;
        self.dark = (self.dark + by).clamp(0.0, 1.0);
        self.now = self.now.toward(&self.goal, 1.0 - (-14.0 * dt).exp());
        if self.dark < 1.0 {
            return Does::Nothing;
        }
        match self.stage {
            Stage::Comes(None) => self.begin(eye),
            Stage::Leaves(Then::Again) => {
                self.again();
                self.stage = Stage::Here;
            }
            Stage::Leaves(then) | Stage::Comes(Some(then)) => {
                self.stage = Stage::Away;
                self.again();
                if then == Then::Back {
                    self.said = Some(("Back where you were.", SAID));
                }
                return Does::Back(then);
            }
            _ => {}
        }
        Does::Nothing
    }

    fn begin(&mut self, eye: &Pose) {
        let turn = turned(eye);
        self.first = Pose {
            far: FAR,
            up: 0.0,
            aside: 0.0,
            wide: WIDE,
            ..*eye
        };
        (self.goal, self.now) = (self.first, self.first);
        self.stage = Stage::Here;
        self.again();
        let show = self.show.as_mut().expect("the star is there");
        (show.fast, show.paused) = (1.0, false);
        show.draw.sky_turned(&self.card, turn);
        self.record = Some(Record {
            throw: show.throw,
            turn,
            pieces: show.gas.count,
            laws: LAWS,
            shares: None,
        });
    }

    /// The star lies at the beginning of its way again.
    fn again(&mut self) {
        let Some(show) = &mut self.show else {
            return;
        };
        if !self.fresh {
            show.again(&self.card);
            self.fresh = true;
        }
        if let Some(record) = &mut self.record {
            record.shares = None;
        }
    }

    /// The next picture, `dt` seconds after the last one. `then` adds to it. Nothing waits for
    /// the card here but the gas's own pacer.
    pub fn draw(
        &mut self,
        hole: &mut Hole,
        out: &wgpu::TextureView,
        size: (u32, u32),
        dt: f64,
        then: impl FnOnce(&mut wgpu::CommandEncoder),
    ) {
        self.aspect = f64::from(size.0) / f64::from(size.1.max(1));
        let (Some(show), Some(record)) = (&mut self.show, &mut self.record) else {
            return;
        };
        show.eye.exact = Some(view(&self.now, record.turn));
        let (device, queue) = (&self.card.device, &self.card.queue);
        self.fresh = false;
        // One camera: the hole's film, and not the trial's own.
        show.frame_as(&self.card, dt, size, |_, enc, light| {
            hole.develop_light(device, queue, enc, light, out, size, 1.0);
            then(enc);
        });
        if show.shares.is_some() {
            record.shares = show.shares;
        }
    }

    pub fn drag(&mut self, dx: f64, dy: f64) {
        self.goal.drag(dx, dy);
    }

    pub fn look(&mut self, dx: f64, dy: f64, lines: f64) {
        self.goal.look(dx, dy, lines);
        // The corners of the picture stay where there is something to see.
        let tan = (0.5 * self.goal.wide.to_radians()).tan();
        let corner = (tan * self.aspect.hypot(1.0)).atan().to_degrees();
        let most = (DRAWN - corner).max(0.0);
        let own = self.goal.up.hypot(self.goal.aside);
        if own > most {
            self.goal.up *= most / own;
            self.goal.aside *= most / own;
        }
    }

    pub fn zoom(&mut self, steps: f64) {
        self.goal.zoom(steps);
        self.goal.far = self.goal.far.clamp(NEAREST, FARTHEST);
    }

    /// A key while the hole that was there waits. False: it means what it always does.
    pub fn key(&mut self, key: &Key) -> bool {
        let Key::Character(c) = key else {
            let space = *key == Key::Named(NamedKey::Space);
            if let Some(show) = self.show.as_mut().filter(|_| space) {
                show.paused ^= true;
            }
            return space;
        };
        match c.as_str() {
            "h" | "H" => return false,
            "0" => self.leave(Then::Back),
            "1" => self.leave(Then::Again),
            "2" => self.leave(Then::Star(1)),
            "3" => self.leave(Then::Star(2)),
            "f" | "F" => self.leave(Then::Fly),
            "c" | "C" => self.goal = self.first,
            "g" | "G" => self.said = Some(("One cannot fall in while there is gas.", SAID)),
            "[" => self.faster(0.5),
            "]" => self.faster(2.0),
            // The others are for a disc, and there is none.
            _ => {}
        }
        true
    }

    fn faster(&mut self, by: f64) {
        if let Some(show) = &mut self.show {
            show.fast = (show.fast * by).clamp(SPEEDS.0, SPEEDS.1);
        }
    }

    /// It goes dark, and then comes what was wished for last.
    pub fn leave(&mut self, then: Then) {
        self.stage = match self.stage {
            Stage::Here | Stage::Leaves(_) => Stage::Leaves(then),
            Stage::Comes(_) => Stage::Comes(Some(then).filter(|t| *t != Then::Again)),
            other => other,
        };
    }

    /// What happens, in a few words.
    fn title(&self) -> &'static str {
        let time = self.show.as_ref().map_or(0.0, |s| s.time);
        let torn = self.record.as_ref().map_or(0.0, |r| r.throw.torn_at());
        match time {
            t if t < torn => "A white dwarf falls towards the hole",
            t if t < MEETS => "Torn apart and drawn out into a stream",
            t if t < CLOUD => "The stream runs into itself and heats up",
            _ => "What is left goes round the hole as a cloud",
        }
    }

    pub fn name(&self, ui: &mut egui::Ui, told: &mut bool) {
        ui.horizontal(|ui| {
            let name = RichText::new(self.title()).size(22.0);
            let label = egui::Label::new(name.color(Color32::from_gray(235)));
            let label = ui.add(label.sense(egui::Sense::click()));
            let label = label.on_hover_cursor(egui::CursorIcon::PointingHand);
            let look = RichText::new("MOVIE LOOK").strong();
            ui.label(look.color(Color32::from_rgb(232, 178, 96)));
            let what = ui.link("What is real here?");
            if label.clicked() || what.clicked() {
                *told ^= true;
            }
        });
        let line = |ui: &mut egui::Ui, text: String| {
            ui.label(RichText::new(text).color(Color32::from_gray(200)));
        };
        line(ui, format!("Another hole: 10,000 Suns. {}", self.when()));
        if let Some(text) = self.shares().filter(|_| self.dark < 1.0) {
            line(ui, text);
        }
        if let Some((text, _)) = self.said {
            line(ui, text.into());
        } else if let Some(show) = &self.show {
            line(ui, haste(show).into());
        }
    }

    /// What the hole that was there says of the gas, if anything.
    pub fn word(&self) -> Option<String> {
        match self.stage {
            Stage::Waits => {
                let done = self.rested.load(Ordering::Relaxed);
                Some(format!("The star is being made: {done}%. Then it falls."))
            }
            _ => self.said.map(|s| s.0.into()),
        }
    }

    fn when(&self) -> String {
        let Some(show) = &self.show else {
            return String::new();
        };
        let seconds = show.time * SECONDS * show.throw.hole;
        let long = match seconds.round() {
            1.0 => "1 second".into(),
            s if s < 120.0 => format!("{s:.0} seconds"),
            s => format!("{:.0} minutes {:.0} seconds", (s / 60.0).floor(), s % 60.0),
        };
        format!("{long} after the throw.")
    }

    /// What has become of the star, once there is something to say.
    fn shares(&self) -> Option<String> {
        let shares = self.record.as_ref()?.shares?;
        (shares.time > MEETS).then(|| in_words(&shares))
    }

    /// How fast it goes.
    fn speed(show: &Show) -> String {
        if show.paused {
            return "Stopped".into();
        }
        let asked = show.fast * (show.rate)(show.time);
        let all = if show.really < 0.9 * asked {
            ": all the card can do"
        } else {
            ""
        };
        match show.really {
            x if x < 0.93 => format!("{:.1} times slower than life{all}", 1.0 / x.max(1e-3)),
            x if x < 1.07 => format!("As fast as life{all}"),
            x => format!("{x:.1} times as fast as life{all}"),
        }
    }

    pub fn panel(&mut self, ui: &mut egui::Ui, fps: f64) {
        ui.set_max_width(282.0);
        ui.label(format!("{fps:.0} fps  ·  trial"));
        let Some(show) = &self.show else {
            return;
        };
        let far = self.now.far;
        ui.label(format!("{far:.0} GM/c² from its middle"));
        let km = far * show.throw.hole * cosmos_gas::throw::KM;
        ui.label(
            RichText::new(format!("{:.2} million km", km / 1e6))
                .color(DIM)
                .small(),
        );
        ui.separator();
        ui.label(Self::speed(show));
        let thousands = f64::from(show.gas.count) / 1e3;
        ui.label(format!("{thousands:.0},000 pieces of gas"));
        ui.label("The star: 0.6 Suns, a third larger than the Earth");
        let stopped = show.paused;
        ui.add_space(4.0);
        let mut does = None;
        ui.horizontal(|ui| {
            for (text, key) in [
                (if stopped { "Go on" } else { "Stop" }, " "),
                ("Again", "1"),
                ("Slower", "["),
                ("Faster", "]"),
            ] {
                if ui.button(text).clicked() {
                    does = Some(key);
                }
            }
        });
        if ui.button("Back to the first hole  (0)").clicked() {
            does = Some("0");
        }
        match does {
            Some(" ") => _ = self.key(&Key::Named(NamedKey::Space)),
            Some(c) => _ = self.key(&Key::Character(c.into())),
            None => {}
        }
        ui.separator();
        let keys = "Drag: around it. Wheel: nearer. Right drag: look aside. C: as at first. Space: \
                    stop. [ ]: slower, faster. 1: again. 0: back. 2, 3: other stars, not as gas. H: \
                    hide this. Esc: back.";
        ui.label(RichText::new(keys).color(DIM).small());
    }

    /// The dark between two pictures, under everything else, and what is said large.
    pub fn over(&self, ui: &egui::Context) {
        if self.dark > 0.0 {
            let x = self.dark;
            let dark = x * x * (3.0 - 2.0 * x);
            let painter = ui.layer_painter(egui::LayerId::background());
            let colour = Color32::from_black_alpha((255.0 * dark).round() as u8);
            painter.rect_filled(ui.content_rect(), 0.0, colour);
        }
        let ends = matches!(self.stage, Stage::Leaves(_) | Stage::Comes(Some(_)));
        if !self.is_on() || ends || self.since > LARGE {
            return;
        }
        let seen = (self.since / DIMS).min((LARGE - self.since) / 1.0).min(1.0);
        let down = 0.14 * ui.content_rect().height();
        egui::Area::new(egui::Id::unique("another hole"))
            .anchor(egui::Align2::CENTER_TOP, [0.0, down])
            .interactable(false)
            .show(ui, |ui| {
                ui.set_opacity(seen.clamp(0.0, 1.0) as f32);
                ui.vertical_centered(|ui| {
                    let large = RichText::new("Another hole: 10,000 Suns").size(30.0);
                    ui.label(large.color(Color32::from_gray(240)));
                    if let Some(why) = self.why {
                        let why = RichText::new(why);
                        ui.label(why.size(18.0).color(Color32::from_gray(205)));
                    }
                });
            });
    }
}

/// How to see more of it sooner, if there is a way.
fn haste(show: &Show) -> &'static str {
    let asked = show.fast * (show.rate)(show.time);
    match show.really >= 0.9 * asked {
        _ if show.paused => "Space: go on.",
        true if show.fast < SPEEDS.1 => "]: faster. 1: again. 0: back.",
        true => "1: again. 0: back.",
        false => "The card cannot go faster. 1: again. 0: back.",
    }
}

/// What has become of the star, in words. The numbers make 100 together.
pub fn in_words(shares: &Shares) -> String {
    let tenths = |x: f64| (1e3 * x).round();
    let (eaten, gone) = (tenths(shares.eaten), tenths(shares.gone()));
    let percent = |x: f64| match x {
        0.0 => "Nothing".into(),
        1e3 => "All of it".into(),
        x => format!("{:.1}%", x / 10.0),
    };
    let bound = percent(1e3 - eaten - gone);
    let (eaten, gone) = (percent(eaten), percent(gone));
    format!("{eaten} is swallowed. {bound} goes round the hole. {gone} flies off for good.")
}
