//! Four things to drag in among the planets, at the bottom of the picture as the moons are
//! in the ring: let go still they go round what is there, let go on the move they fly, and
//! what is dragged down onto them is put away. A click takes one too, and the next click
//! lets it go.

use super::*;
use crate::frame::{INK, PRESS, area, dashes};
use crate::render::planet_map;
use crate::tray::{Portraits, glow};
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, TextureHandle, vec2};

/// One of them.
pub(super) struct One {
    pub look: Look,
    pub name: &'static str,
    /// How large it lies there, in points.
    pub size: f32,
}

/// Not to scale: a true Moon beside a true Jupiter would be a dot.
pub(super) const LOT: [One; 4] = [
    One {
        look: Look(4),
        name: "A Moon",
        size: 20.0,
    },
    One {
        look: Look(3),
        name: "An Earth",
        size: 32.0,
    },
    One {
        look: Look(6),
        name: "A Jupiter",
        size: 50.0,
    },
    One {
        look: Look::STAR,
        name: "A star",
        size: 54.0,
    },
];

const WIDE: f32 = 82.0;
const HIGH: f32 = 82.0;
const FULL: &str = "There is no room for more. Put something away first.";

/// Their places: four, or as many as [`own::LOT`] has.
#[derive(Clone, Copy, Debug)]
pub(super) struct Places([Rect; own::LOT.len()], usize);

impl std::ops::Deref for Places {
    type Target = [Rect];

    fn deref(&self) -> &[Rect] {
        &self.0[..self.1]
    }
}

/// Where they are, in points.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lot {
    pub things: Places,
    /// Where something is put away.
    pub home: Rect,
}

impl Lot {
    /// In the middle of `screen`, above what begins at `floor`.
    #[cfg(test)]
    pub fn on(screen: Rect, floor: f32) -> Self {
        Self::of(LOT.len(), screen, floor)
    }

    /// The same for `n` things. More than four lie closer together in a small window: the
    /// time is at their left and the list at their right.
    pub fn of(n: usize, screen: Rect, floor: f32) -> Self {
        let most = (screen.width() - 440.0 - 184.0) / n as f32;
        let wide = match n > LOT.len() {
            true => most.clamp(44.0, WIDE),
            false => WIDE,
        };
        // In the middle, if the time has room beside it.
        let left = screen.center().x - 0.5 * wide * n as f32;
        let left = left.max(screen.left() + 440.0);
        let thing = |k: usize| {
            let at = egui::pos2(left + wide * k as f32, floor - HIGH - 4.0);
            Rect::from_min_size(at, vec2(wide, HIGH))
        };
        Self {
            things: Places(std::array::from_fn(thing), n),
            home: thing(0).union(thing(n - 1)).expand2(vec2(12.0, 0.0)),
        }
    }

    fn is_home(&self, p: Pos2) -> bool {
        // Below it there is only the line of time.
        self.home.contains(p) || p.y > self.home.bottom()
    }
}

fn layer() -> egui::LayerId {
    egui::LayerId::new(egui::Order::Middle, egui::Id::unique(("frame", "lot")))
}

/// Their pictures.
#[derive(Default)]
pub(super) struct Faces {
    portraits: Portraits,
    /// Those of [`own::LOT`].
    own: Portraits,
    star: Option<TextureHandle>,
}

impl Faces {
    fn now(&mut self, ctx: &egui::Context, lot: &'static [One]) -> Vec<TextureHandle> {
        let size = 2 * lot.iter().fold(0, |m, t| m.max(t.size as usize));
        let world = |look| World::of(look).map(planet_map::Body::from);
        let wanted = move |b| lot.iter().any(|t| world(t.look) == Some(b));
        let portraits = match lot.len() > LOT.len() {
            true => &mut self.own,
            false => &mut self.portraits,
        };
        portraits.now(ctx, size, wanted);
        let star = self.star.get_or_insert_with(|| {
            ctx.load_texture("a star", glow(size), egui::TextureOptions::LINEAR)
        });
        let one = |t: &One| match world(t.look) {
            Some(b) => portraits.of(b),
            None => star.clone(),
        };
        lot.iter().map(one).collect()
    }
}

impl BeltMode {
    /// What lies there.
    pub(super) fn things_below(&self) -> &'static [One] {
        match self.is_own() {
            true => &own::LOT,
            false => &LOT,
        }
    }

    /// One of them as it would be in the run. A star is as heavy as the panel says.
    fn new_one(&self, k: usize) -> Body {
        let look = self.things_below()[k].look;
        let gm = World::of(look).map_or(self.star, |w| w.gm());
        Body {
            id: FIRST_NEW - 1,
            look,
            gm,
            radius: radius_of(look, gm),
            r: Vec3::ZERO,
            v: Vec3::ZERO,
        }
    }

    fn can_take_new(&self, k: usize) -> bool {
        self.room_for(self.things_below()[k].look)
            && self.is_calm()
            && self.asleep.is_none()
            && !self.flight.flies()
    }

    /// Draw them above `floor`.
    pub(super) fn show_lot(&mut self, ctx: &egui::Context, floor: f32) {
        let things = self.things_below();
        let lot = Lot::of(things.len(), ctx.content_rect(), floor);
        self.lot = Some(lot);
        let faces = self.faces.now(ctx, things);
        let hand = self.held.as_ref().map(|h| (h.tray, h.home, h.moved));
        let ready = self.asleep.is_none() && self.maker.is_none();
        area(ctx, "lot", lot.home, |ui| {
            if let Some((None, home, true)) = hand {
                let rect = lot.home.shrink2(vec2(0.0, 3.0));
                let (fill, edge) = match home {
                    true => (PRESS.gamma_multiply(0.22), PRESS),
                    false => (Color32::from_black_alpha(90), INK.gamma_multiply(0.55)),
                };
                let p = ui.painter();
                p.rect_filled(rect, 14.0, fill);
                dashes(p, rect, 14.0, egui::Stroke::new(1.5, edge));
                let font = FontId::proportional(15.0);
                let text = "Let go here to put it away";
                p.text(rect.center(), Align2::CENTER_CENTER, text, font, INK);
                return;
            }
            for (k, (one, rect)) in things.iter().zip(lot.things.iter().copied()).enumerate() {
                let can = ready && self.room_for(one.look);
                let id = ui.scope_id().with(one.name);
                let r = ui.interact(rect, id, Sense::click_and_drag());
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, can, one.name));
                let up = ctx.animate_bool(r.id, can && r.hovered() && hand.is_none());
                let narrow = rect.width() < WIDE;
                let size = match narrow {
                    true => one.size.min(rect.width() - 12.0),
                    false => one.size,
                };
                let size = size * (1.0 + 0.09 * up);
                let middle = egui::pos2(rect.center().x, rect.top() + 32.0 - 4.0 * up);
                let share = match hand {
                    Some((Some(taken), ..)) if taken == k => 0.18,
                    _ if !can => 0.4,
                    _ => 1.0,
                };
                let place = Rect::from_center_size(middle, vec2(size, size));
                let ringed = things.len() > LOT.len() && one.look == World::Saturn.look();
                if ringed {
                    own::ring(ui.painter(), place, false, share);
                }
                picture(ui.painter(), &faces[k], place, share);
                if ringed {
                    own::ring(ui.painter(), place, true, share);
                }
                let words = egui::pos2(rect.center().x, rect.bottom() - 11.0);
                // Asteroids behind them would be read as part of them.
                let font = FontId::proportional(if narrow { 12.0 } else { 14.0 });
                let color = INK.gamma_multiply(if can { 1.0 } else { 0.5 });
                let p = ui.painter();
                let text = p.layout_no_wrap(one.name.into(), font, color);
                let at = Rect::from_center_size(words, text.size());
                p.rect_filled(
                    at.expand2(vec2(5.0, 1.0)),
                    4.0,
                    Color32::from_black_alpha(150),
                );
                p.galley(at.min, text, color);
                if hand.is_none() {
                    let gm = self.new_one(k).gm;
                    let text = match can {
                        true => format!("{}. Drag it out, or click to take it", heavy(gm)),
                        false => FULL.into(),
                    };
                    let r = r.on_hover_cursor(egui::CursorIcon::Grab);
                    r.on_hover_text(text);
                }
            }
        });
        // Not among the planets yet: it is at the pointer.
        if let Some(h) = self.held.as_ref().filter(|h| h.home)
            && let (Some(k), Some(at)) = (h.tray, self.pointer)
        {
            let over = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("new one"));
            let size = vec2(things[k].size, things[k].size);
            let place = Rect::from_center_size(at, size);
            picture(&ctx.layer_painter(over), &faces[k], place, 1.0);
        }
    }

    // ------------------------------------------------------------- the hand on them

    /// The left button goes down at `mouse`, over a panel or these things: whether it was
    /// for them. The next press after a click lets go of what that took.
    pub(super) fn presses_lot(
        &mut self,
        ctx: &egui::Context,
        view: &View,
        mouse: (f64, f64),
        scale: f64,
    ) -> bool {
        let p = Pos2::new((mouse.0 / scale) as f32, (mouse.1 / scale) as f32);
        let on_top = ctx.layer_id_at(p);
        if self.held.as_ref().is_some_and(|h| h.sticky) {
            // The buttons are for something else.
            let free = on_top.is_none_or(|l| l == layer() || l.order == egui::Order::Background);
            if free {
                self.pull(view, mouse, scale);
                self.let_go(true);
            }
            return true;
        }
        let lot = self.lot.filter(|_| on_top == Some(layer()));
        let Some(k) = lot.and_then(|l| l.things.iter().position(|r| r.contains(p))) else {
            return false;
        };
        if self.held.is_none() && self.can_take_new(k) {
            self.take_new(k, view, mouse);
            self.pointer = Some(p);
        }
        true
    }

    /// The left button goes up. Whether that was a click on one of these things, which is in
    /// the hand now until the next press.
    pub(super) fn keeps_new(&mut self) -> bool {
        let Some(h) = self.held.as_mut().filter(|h| h.tray.is_some() && !h.moved) else {
            return false;
        };
        (h.sticky, h.moved) = (true, true);
        true
    }

    fn take_new(&mut self, k: usize, view: &View, mouse: (f64, f64)) {
        // As far away as what one stands beside, or as what is in the middle.
        let beside = self.flight.leads_back(&self.things).is_some();
        let at = match beside {
            true => self.flight.at(),
            false => self.flight.middle(),
        };
        let here = flight::find(&self.things, at);
        let r = here.map_or(DVec3::ZERO, |t| t.r);
        let way = (r - view.eye).normalize_or(DVec3::Z);
        self.card = None;
        self.held = Some(Held {
            plane: hand::plane(view, way),
            tray: Some(k),
            home: true,
            ..Held::new(self.new_one(k), v(r), mouse)
        });
    }

    /// What is in the hand goes home, or is put away for good.
    pub(super) fn put_away(&mut self) {
        let Some(h) = self.held.as_ref() else { return };
        let (id, start, new) = (h.id, h.start, h.tray.is_some());
        let moon = h.moon;
        self.carry(start);
        self.held = None;
        match id {
            None if new => {}
            None if moon.is_some() => {
                let new = self.run.next_id();
                let from = moon.map_or(0, moons::id_of);
                let name = self.called(from);
                let deeds = self
                    .wake(from, new)
                    .map(|b| vec![b, Deed::Remove { id: new }]);
                let words = format!("putting {name} away");
                if deeds.is_some_and(|all| self.act_all(all, Some(&words))) {
                    self.say_for_a_while(super::say(&format!("{name} is put away")));
                }
            }
            None => self.waits = None,
            Some(id) => {
                let name = self.called(id);
                if self.act(Deed::Remove { id }) {
                    self.say_for_a_while(super::say(&format!("{name} is put away")));
                }
            }
        }
    }

    pub(super) fn is_home(&self, mouse: (f64, f64), scale: f64) -> bool {
        let p = Pos2::new((mouse.0 / scale) as f32, (mouse.1 / scale) as f32);
        self.lot.is_some_and(|l| l.is_home(p))
    }
}

fn heavy(gm: f64) -> String {
    world_card::heavy(gm)
}

fn picture(p: &egui::Painter, of: &TextureHandle, at: Rect, share: f32) {
    let all = Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0));
    p.image(of.id(), at, all, Color32::WHITE.gamma_multiply(share));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// They keep off each other, the list and the line of time, also in a small window.
    #[test]
    fn there_is_room_for_them() {
        for (w, h) in [(1366.0, 768.0), (2560.0, 1440.0), (1024.0, 700.0)] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let lot = Lot::on(screen, h - 60.0);
            for (k, r) in lot.things.iter().enumerate() {
                assert!(lot.home.contains_rect(*r) && screen.contains_rect(*r));
                assert!(LOT[k].size < r.width() - 8.0 && LOT[k].size < 62.0);
                let after = lot.things.get(k + 1);
                assert!(after.is_none_or(|a| a.left() >= r.right()));
            }
            assert!(lot.home.bottom() <= h - 60.0);
            assert!(lot.home.right() < w - 170.0, "the list");
            assert!(lot.is_home(lot.home.center()) && lot.is_home(egui::pos2(9.0, h - 5.0)));
            assert!(!lot.is_home(egui::pos2(w / 2.0, lot.home.top() - 2.0)));
        }
    }

    /// The same for the seven of an own system. The four stay where they were.
    #[test]
    fn there_is_room_for_seven() {
        let n = own::LOT.len();
        for (w, h) in [(1366.0, 768.0), (2560.0, 1440.0), (1024.0, 700.0)] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let lot = Lot::of(n, screen, h - 60.0);
            assert_eq!(lot.things.len(), n);
            for (k, r) in lot.things.iter().enumerate() {
                assert!(lot.home.contains_rect(*r) && screen.contains_rect(*r));
                assert!(r.width() > 54.0, "{w}: room for a name");
                let after = lot.things.get(k + 1);
                assert!(after.is_none_or(|a| a.left() >= r.right() - 0.01));
            }
            assert!(lot.home.left() > 420.0, "the time");
            assert!(lot.home.right() < w - 170.0, "the list");
            let four = Lot::on(screen, h - 60.0);
            assert_eq!((four.things.len(), four.things[0].width()), (4, WIDE));
        }
    }

    /// Their pictures, to look at: `COSMOS_PICTURES` names a folder.
    #[test]
    #[ignore = "to look at"]
    fn pictures_of_the_four() {
        let folder = PathBuf::from(std::env::var_os("COSMOS_PICTURES").expect("a folder"));
        std::fs::create_dir_all(&folder).unwrap();
        for (name, image) in crate::tray::pictures(["Moon", "Earth", "Jupiter"], 108) {
            let file = std::fs::File::create(folder.join(format!("lot-{name}.png"))).unwrap();
            let mut png = png::Encoder::new(
                file,
                image.resolution()[0] as u32,
                image.resolution()[1] as u32,
            );
            png.set_color(png::ColorType::Rgba);
            let bytes: Vec<u8> = image.pixels().iter().flat_map(|c| c.to_array()).collect();
            let mut png = png.write_header().unwrap();
            png.write_image_data(&bytes).unwrap();
        }
    }
}
