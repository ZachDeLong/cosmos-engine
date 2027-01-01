//! The way to the black hole and back, from the ring and from the planets. It is made
//! beside the window, and what one came from waits under it as it was left.

use crate::Gfx;
use crate::frame::{self, INK};
use crate::hole_mode::{HoleMode, Plan};
use egui::{FontId, Rect, vec2};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

pub const TO_HOLE: &str = "To the black hole";
pub const HINT: &str = "A black hole to fly around and to throw a star at. All of this waits \
                        for you.";
const COMES: &str = "The black hole is coming.";
const FAILED: &str = "The black hole did not open.";

/// Where one goes from, and comes back to.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Side {
    #[default]
    Ring,
    Planets,
}

impl Side {
    pub fn back(self) -> &'static str {
        match self {
            Self::Ring => "Back to the ring",
            Self::Planets => "Back to the planets",
        }
    }
}

/// Something that is made on a thread of its own, and where it was asked for.
pub struct Way<T> {
    coming: Option<(Side, Receiver<T>)>,
}

impl<T> Default for Way<T> {
    fn default() -> Self {
        Self { coming: None }
    }
}

/// What a frame finds.
#[derive(Debug, PartialEq)]
pub enum News<T> {
    Nothing,
    There(T),
    Failed,
}

impl<T: Send + 'static> Way<T> {
    /// Have it made, unless it is on its way already. Says whether it began.
    pub fn ask(&mut self, from: Side, make: impl FnOnce() -> T + Send + 'static) -> bool {
        if let Some((asked, _)) = &mut self.coming {
            *asked = from;
            return false;
        }
        let (tell, coming) = channel();
        crate::beside::spawn(move || {
            crate::turns::after_the_picture();
            // Nobody waits for it once the window is closed.
            let _ = tell.send(make());
        });
        self.coming = Some((from, coming));
        true
    }

    /// Who has gone somewhere else meanwhile is not carried off.
    pub fn look(&mut self, here: Side) -> News<T> {
        let Some((from, coming)) = &self.coming else {
            return News::Nothing;
        };
        let news = match coming.try_recv() {
            Err(TryRecvError::Empty) => return News::Nothing,
            Err(TryRecvError::Disconnected) => News::Failed,
            Ok(_) if *from != here => News::Nothing,
            Ok(made) => News::There(made),
        };
        self.coming = None;
        news
    }

    pub fn is_coming(&self) -> bool {
        self.coming.is_some()
    }

    pub fn forget(&mut self) {
        self.coming = None;
    }
}

/// Where one can go from the ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Door {
    Ice,
    Hole,
    Planets,
}

/// Whoever clicks `door` wants to go there, and no longer to where an earlier click led.
pub fn only<I, H: Send + 'static, P: Send + 'static>(
    door: Door,
    ice: &mut Option<I>,
    hole: &mut Way<H>,
    planets: &mut Way<P>,
) {
    if door != Door::Ice {
        *ice = None;
    }
    if door != Door::Hole {
        hole.forget();
    }
    if door != Door::Planets {
        planets.forget();
    }
}

/// How wide a pill with these words is.
pub fn wide(ctx: &egui::Context, text: &str, icon: bool) -> f32 {
    let painter = ctx.layer_painter(egui::LayerId::background());
    let font = FontId::proportional(14.5);
    let words = painter.layout_no_wrap(text.into(), font, INK).size().x;
    words + if icon { 53.0 } else { 28.0 }
}

/// Kept free at each side of the top for the name of the place and the other buttons.
const SIDES: f32 = 300.0;

/// Pills side by side in the middle of the top, in as many rows as it takes: words, a hint
/// and whether they lead back. `seen`: how much of them. `clear`: a circle that is to be
/// clicked itself; a row that would lie over it is not there. Which one was clicked.
pub fn pills(
    ctx: &egui::Context,
    id: &str,
    all: &[(&str, &str, bool)],
    seen: f32,
    clear: Option<(egui::Pos2, f32)>,
) -> Option<usize> {
    const APART: f32 = 8.0;
    let screen = ctx.content_rect();
    let room = screen.width() - 2.0 * SIDES;
    // Each row: how wide, and what is in it with its width.
    let mut rows: Vec<(f32, Vec<(usize, f32)>)> = vec![];
    for (k, p) in all.iter().enumerate() {
        let w = wide(ctx, p.0, p.2);
        match rows.last_mut().filter(|r| r.0 + APART + w <= room) {
            Some(row) => {
                row.0 += APART + w;
                row.1.push((k, w));
            }
            None => rows.push((w, vec![(k, w)])),
        }
    }
    let mut clicked = None;
    for (n, (whole, row)) in rows.iter().enumerate() {
        let top = screen.top() + 16.0 + 42.0 * n as f32;
        let from = egui::pos2(screen.center().x - 0.5 * whole, top);
        let rect = Rect::from_min_size(from, vec2(*whole, 36.0));
        if clear.is_some_and(|(at, r)| rect.distance_to_pos(at) < r) {
            continue;
        }
        frame::area(ctx, &format!("{id} {n}"), rect, |ui| {
            // Whoever comes near sees them whole.
            let near = ui.rect_contains_pointer(rect);
            ui.set_opacity(if near { 1.0 } else { seen });
            let mut left = from.x;
            for (k, w) in row {
                let (text, hint, back) = all[*k];
                left += w;
                let arrow: Option<frame::Icon> = if back { Some(&frame::back_arrow) } else { None };
                let pill = frame::pill(ui, egui::pos2(left, top), text, arrow);
                if pill.on_hover_text(hint).clicked() {
                    clicked = Some(*k);
                }
                left += APART;
            }
        });
    }
    clicked
}

impl Gfx {
    /// To the black hole, if `asked` or on the way already: once a frame, from `from`.
    pub fn go_to_hole(&mut self, asked: bool, from: Side) {
        if asked {
            let (ice, planets) = (&mut self.ice, &mut self.to_planets);
            only(Door::Hole, ice, &mut self.to_hole, planets);
            let (device, queue) = (self.ctx.device.clone(), self.ctx.queue.clone());
            let format = self.config.format;
            let built_in = self.ctx.adapter.get_info().device_type != wgpu::DeviceType::DiscreteGpu;
            let gas = (self.gas_star && !built_in).then(|| crate::hole_gas::card(&self.ctx));
            let made = move || {
                let plan = Plan::default();
                let made = HoleMode::new(&device, &queue, format, &plan, built_in);
                match gas {
                    Some(card) => made.with_gas(card, format, &plan),
                    None => made,
                }
            };
            self.to_hole.ask(from, made);
        }
        match self.to_hole.look(from) {
            // On slow graphics the first time takes longer than words stay.
            News::Nothing if self.to_hole.is_coming() => self.say_of_hole(from, Some(COMES)),
            News::Nothing => {}
            News::There(made) => {
                self.say_of_hole(from, None);
                match (from, &mut self.belt) {
                    (Side::Planets, Some(belt)) => belt.let_go_of_all(),
                    _ => self.end_aim_and_drag(),
                }
                self.open_hole(made.coming_from(from));
            }
            News::Failed => self.say_of_hole(from, Some(FAILED)),
        }
    }

    fn say_of_hole(&mut self, from: Side, what: Option<&'static str>) {
        match (from, &mut self.belt) {
            (Side::Planets, Some(belt)) => belt.say_of_hole(COMES, what),
            _ => match what {
                Some(text) => self.display.front.say(text, None),
                None => self.display.front.hush(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Clock;
    use crate::state_digest;
    use std::time::{Duration, Instant};

    fn wait<T: Send + 'static>(way: &mut Way<T>, here: Side) -> News<T> {
        let begun = Instant::now();
        loop {
            match way.look(here) {
                News::Nothing if way.coming.is_some() => {}
                news => return news,
            }
            assert!(begun.elapsed() < Duration::from_secs(120));
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// It comes to where it was asked for and nowhere else, also after a second click,
    /// and what breaks while it is made does not break the window.
    #[test]
    fn it_comes_to_where_it_was_asked_for() {
        let mut way = Way::default();
        assert_eq!(way.look(Side::Ring), News::Nothing);
        assert!(way.ask(Side::Ring, || 1) && !way.ask(Side::Ring, || 2));
        assert_eq!(wait(&mut way, Side::Ring), News::There(1));
        assert!(way.ask(Side::Ring, || 3));
        assert_eq!(wait(&mut way, Side::Planets), News::Nothing);
        assert!(way.ask(Side::Ring, || 4) && !way.ask(Side::Planets, || 5));
        assert_eq!(wait(&mut way, Side::Planets), News::There(4));
        assert!(way.ask(Side::Ring, || panic!("this one is meant")));
        assert_eq!(wait(&mut way, Side::Ring), News::Failed);
        assert!(way.ask(Side::Ring, || 6));
        way.forget();
        assert_eq!(way.look(Side::Ring), News::Nothing);
    }

    /// Of two doors that are clicked one after the other the second one is gone through,
    /// whichever they are and in whichever order they are ready. The same one twice comes.
    #[test]
    fn the_last_door_clicked_is_the_one() {
        let doors = [Door::Ice, Door::Hole, Door::Planets];
        for first in doors {
            for last in doors {
                let (mut ice, mut hole, mut planets) = (None, Way::default(), Way::default());
                for door in [first, last] {
                    only(door, &mut ice, &mut hole, &mut planets);
                    match door {
                        Door::Ice => ice = Some(()),
                        Door::Hole => _ = hole.ask(Side::Ring, || ()),
                        Door::Planets => _ = planets.ask(Side::Ring, || ()),
                    }
                }
                let hole = wait(&mut hole, Side::Ring) == News::There(());
                let planets = wait(&mut planets, Side::Ring) == News::There(());
                let came = [ice.is_some(), hole, planets];
                assert_eq!(came, doors.map(|d| d == last), "{first:?}, then {last:?}");
            }
        }
    }

    /// There and back twice, from the ring and from the planets, while the ring's own
    /// buffers are on the same card: each time there is a hole to see, its button leads
    /// back to where one came from, and the ring has the bits that it was left with.
    #[test]
    fn there_and_back_twice() {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut clock = Clock::new(ctx, 4096, 7, None, None, 0).unwrap();
        // A frame of a new ring may be shorter than a step.
        let play = |c: &mut Clock| -> u64 {
            let frame = |_| {
                let budget = c.plan(1.0 / 60.0);
                c.step(budget)
            };
            (0..60).map(frame).sum()
        };
        assert!(play(&mut clock) > 0);
        let ring = |c: &Clock| state_digest(&ctx.client, c.sim());
        let left = ring(&clock);
        let mut way = Way::default();
        for from in [Side::Ring, Side::Planets] {
            let (device, queue) = (ctx.device.clone(), ctx.queue.clone());
            let format = wgpu::TextureFormat::Rgba8UnormSrgb;
            let make = move || HoleMode::new(&device, &queue, format, &Plan::default(), true);
            assert!(way.ask(from, make));
            let News::There(made) = wait(&mut way, from) else {
                panic!("it did not come");
            };
            let mut hole = made.coming_from(from);
            assert!(hole.light_of_a_picture(ctx) > 1.0, "all is dark");
            assert!(hole.leaves_by(from.back()), "{from:?}");
            drop(hole);
            assert_eq!(ring(&clock), left, "{from:?}");
        }
        assert!(play(&mut clock) > 0);
        assert_ne!(ring(&clock), left, "and it goes on");
    }
}
