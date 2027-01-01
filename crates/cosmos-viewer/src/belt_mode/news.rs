//! What happens among the bodies by itself, told as it happens: a flash and a sentence
//! where two meet, and a sentence when a moon is lost, a planet leaves, or one comes so
//! near to another that it would be torn apart. None of that is part of the run.

use super::*;
use cosmos_reference::coming::about;
use cosmos_reference::system::Met;
use egui::{Color32, Pos2};
use std::collections::BTreeMap;

/// Seconds that a flash lasts, and a sentence stays.
const FLASH: f64 = 2.2;
const STAYS: f64 = 9.0;
/// Frames between two looks.
const EVERY: usize = 6;
/// So many looks in a row something has to be so before it is told.
const SURE: u32 = 3;
/// So far out, in units of length, something that does not come back has left: 60 au.
const OUT: f64 = 60.0 / AU;

struct Flash {
    /// The one that is left, and the way from its middle to where the other met it.
    at: u32,
    way: DVec3,
    /// How much was in it, from 0 to 1.
    strong: f32,
    since: f64,
}

/// What a body was doing when it was last told.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    GoesRound(u32),
    Leaves,
}

#[derive(Default)]
pub struct News {
    flashes: Vec<Flash>,
    said: Option<(String, f64)>,
    /// What each does, what it may do now, and for how many looks.
    does: BTreeMap<u32, (Does, Does, u32)>,
    /// Who is told to have hit something. The record knows it only when the asteroids'
    /// step is at its end, and that can be 65 days later.
    heard: Vec<u32>,
    /// What has met before now is not told: the run was somewhere else.
    pub(super) knows: bool,
    /// Pairs of which one was told that it would be torn apart.
    torn: Vec<(u32, u32)>,
    looks: usize,
    /// What is said for a while only, and since when.
    passes: Option<(String, f64)>,
}

/// So many seconds.
const PASSES: f64 = 14.0;

impl News {
    /// The run is somewhere else: nothing of that is new.
    pub(super) fn forget(&mut self) {
        let passes = self.passes.take();
        *self = Self {
            passes,
            ..Self::default()
        };
    }

    /// The player did something: what comes of it is new, also that a moon is let go.
    pub(super) fn begin(&mut self) {
        self.said = None;
        self.torn.clear();
        self.knows = true;
    }

    /// What was said last, if that was just now.
    pub(super) fn just_said(&self, now: f64) -> Option<&str> {
        let (text, since) = self.passes.as_ref()?;
        (now - since < STAYS).then_some(text)
    }

    pub(super) fn words(&self, now: f64) -> Option<&str> {
        let (text, since) = self.said.as_ref()?;
        (now - since < STAYS).then_some(text)
    }
}

/// How near `small` may come to something of the mass `gm` and the radius `radius` before
/// that pulls it apart: Roche's limit for something that nothing but its own weight holds.
fn roche(small: &Body, gm: f64) -> f64 {
    2.44 * small.radius * (gm / small.gm).cbrt()
}

impl BeltMode {
    /// Say it for a while, unless something else is to be said before.
    pub(super) fn say_for_a_while(&mut self, text: String) {
        self.news.passes = Some((text.clone(), self.lived));
        self.said = Some(text);
    }

    pub(super) fn let_words_pass(&mut self) {
        if !self.paused {
            self.said.take_if(|said| said.ends_with(super::hand::GO_ON));
        }
        let now = self.lived;
        if let Some((text, _)) = self.news.passes.take_if(|p| now - p.1 > PASSES) {
            self.said.take_if(|said| *said == text);
        }
    }

    /// What has met by now, as the picture shows it.
    pub(super) fn hear(&mut self) {
        if !self.is_whole() || !self.is_calm() {
            return;
        }
        let met = self.run.belt().heavies().all_at(self.tau());
        for m in met.into_iter().flat_map(|(_, met)| met) {
            self.met(&m.met, self.news.knows);
        }
        self.news.knows = true;
    }

    /// The record has it now that `id` met something.
    pub(super) fn ended(&mut self, id: u32, how: End) {
        let whole = self.run.belt().heavies().whole.as_ref();
        let met = whole.and_then(|w| w.lately.iter().rev().find(|m| m.met.lost.id == id));
        match met.map(|m| m.met) {
            Some(met) => self.met(&met, true),
            None => self.say_for_a_while(self.end_text(id, how)),
        }
    }

    fn met(&mut self, met: &Met, tell: bool) {
        if self.news.heard.contains(&met.lost.id) {
            return;
        }
        self.news.heard.push(met.lost.id);
        if tell {
            self.say_for_a_while(self.met_text(met));
            // The pieces show it themselves.
            if !self.broken.shows() {
                self.flash(met);
            }
        }
    }

    fn flash(&mut self, met: &Met) {
        let all = self.system();
        let sun = (SUN, Vec3::ZERO, all.sun_radius);
        let (at, middle, radius) = met.kept.map_or(sun, |k| (k.id, k.r, k.radius));
        // Where they touch.
        let share = radius / (radius + met.lost.radius);
        if at == SUN {
            self.erupts_where(d(met.lost.r));
        }
        // By its energy, on a scale where ten times as much is a step more.
        let strong = (met.lost.gm.max(1e-12) * met.speed * met.speed).log10();
        self.news.flashes.push(Flash {
            at,
            way: d(met.lost.r - middle) * share,
            strong: ((strong + 11.0) / 11.0).clamp(0.25, 1.0) as f32,
            since: self.lived,
        });
    }

    /// Look at what has changed, now and then.
    pub(super) fn watch(&mut self) {
        let now = self.lived;
        self.news.flashes.retain(|f| now - f.since < FLASH);
        self.news.looks += 1;
        if !self.news.looks.is_multiple_of(EVERY) || !self.is_whole() || !self.is_calm() {
            return;
        }
        let all = self.system();
        let mass: f64 = all.sun + all.list.iter().map(|b| b.gm).sum::<f64>();
        let mut told = None;
        // Where the middle is empty, from the star that is left.
        let lead = cosmos_reference::own::lead(&all, None).filter(|_| self.is_own());
        let (r, v) = lead.map_or((Vec3::ZERO, Vec3::ZERO), |l| (l.r, l.v));
        for b in all
            .list
            .iter()
            .filter(|b| lead.is_none_or(|l| l.id != b.id))
        {
            let (r, v) = (b.r - r, b.v - v);
            let far = r.norm();
            let free = 0.5 * v.norm2() > mass / far;
            let does = match free && far > OUT && r.dot(v) > 0.0 {
                true => Does::Leaves,
                false => Does::GoesRound(about(&all, b)),
            };
            let entry = self.news.does.entry(b.id).or_insert((does, does, 0));
            if entry.0 == does {
                (entry.1, entry.2) = (does, 0);
                continue;
            }
            entry.2 = if entry.1 == does { entry.2 + 1 } else { 1 };
            entry.1 = does;
            if entry.2 >= SURE {
                told = Some((b.id, entry.0, does));
                (entry.0, entry.2) = (does, 0);
            }
        }
        self.news.does.retain(|id, _| all.get(*id).is_some());
        if let Some((id, was, does)) = told {
            let who = self.called(id);
            let text = match (was, does) {
                (_, Does::Leaves) if self.is_own() => format!("{who} leaves for good"),
                (_, Does::Leaves) => format!("{who} leaves the solar system for good"),
                (Does::GoesRound(old), Does::GoesRound(SUN)) if old != SUN => match all.get(old) {
                    Some(_) => format!("{} has lost {who}", self.called(old)),
                    None => format!("{who} goes on alone"),
                },
                (_, Does::GoesRound(new)) if new != SUN => {
                    format!("{} has caught {who}", self.called(new))
                }
                _ => return,
            };
            self.news.said = Some((say(&text), now));
            return;
        }
        // Those that would be torn apart.
        let near = |small: &Body, gm: f64, radius: f64, far: f64| {
            far < roche(small, gm) && far > radius + small.radius && gm > 3.0 * small.gm
        };
        let sun = |b: &&Body| near(b, all.sun, all.sun_radius, b.r.norm());
        let by_sun = all.list.iter().find(sun).map(|b| (b.id, SUN));
        let pairs = all
            .list
            .iter()
            .flat_map(|a| all.list.iter().map(move |b| (a, b)));
        let mut pairs = pairs.filter(|(a, b)| a.id != b.id);
        let pair = pairs.find(|(a, b)| near(a, b.gm, b.radius, (a.r - b.r).norm()));
        let pair = pair.map(|(a, b)| (a.id, b.id)).or(by_sun);
        // Those that are about to break do so in the picture.
        let pair = pair.filter(|_| !self.broken.is_near());
        if let Some((small, by)) = pair.filter(|p| !self.news.torn.contains(p)) {
            self.news.torn.push((small, by));
            let (small, by) = (self.called(small), self.called(by));
            let text = format!("{small} is so near to {by} that it would be torn apart");
            let text = format!("{}. That is not worked out here.", say(&text));
            self.news.said = Some((text.replace("..", "."), now));
        }
    }

    /// The flashes, over the picture.
    pub(super) fn show_flashes(&self, ctx: &egui::Context, view: &View) {
        let ppp = ctx.pixels_per_point();
        let painter = ctx.layer_painter(egui::LayerId::background());
        for f in &self.news.flashes {
            let who = if f.at == SUN {
                Who::Sun
            } else {
                Who::Run(f.at)
            };
            let Some(t) = self.things.iter().find(|t| t.who == who) else {
                continue;
            };
            let Some([x, y, _]) = view.place(t.r + f.way) else {
                continue;
            };
            // Behind the edge of a large disc only what stands over it is seen, and that is
            // dimmer.
            let share = seen_share(view.eye - t.r, f.way);
            if share <= 0.0 {
                continue;
            }
            let at = Pos2::new(x as f32 / ppp, y as f32 / ppp);
            let x = ((self.lived - f.since) / FLASH) as f32;
            // Up at once, far too bright for the picture, and slowly down.
            let bright = share * (x * 30.0).min(1.0) * (1.0 - x).powi(3);
            let disc = view.pixels(t) as f32 / ppp;
            let wide = 30.0 + 90.0 * f.strong + 0.8 * disc;
            glow(&painter, at, wide * (0.5 + 0.5 * x.sqrt()), bright);
            // A thin ring runs away from it.
            let ring = 6.0 + wide * 2.2 * x.powf(0.6);
            let soft = (bright * 120.0) as u8;
            let color =
                Color32::from_rgba_premultiplied(soft, (soft as f32 * 0.8) as u8, soft / 2, 0);
            painter.circle_stroke(at, ring, egui::Stroke::new(1.5, color));
        }
    }
}

/// How much one sees, from `eye`, of a flash at `way`, both from the middle of a globe that
/// it stands on: all on this side, and nothing far behind the edge.
fn seen_share(eye: DVec3, way: DVec3) -> f32 {
    let over = way.normalize_or_zero().dot(eye.normalize_or_zero());
    let edge = (way.length() / eye.length()).min(1.0);
    ((over - edge + 0.35) / 0.35).clamp(0.0, 1.0) as f32
}

/// Light around `at`, added to the picture. Where there is more than the picture can show it
/// is white; as it fades it turns golden and red.
fn glow(p: &egui::Painter, at: Pos2, wide: f32, bright: f32) {
    const ROUND: u32 = 48;
    const RINGS: u32 = 14;
    let mut mesh = egui::Mesh::default();
    let light = |far: f32| {
        // A bright middle with a wide skirt that ends at the edge.
        let fall = 1.0 / (1.0 + (far * 9.0).powi(2)) - 1.0 / 82.0;
        let l = 6.0 * bright * fall;
        let of = |share: f32| ((1.0 - (-l * share).exp()) * 255.0) as u8;
        // No cover, only light.
        Color32::from_rgba_premultiplied(of(1.0), of(0.55), of(0.22), 0)
    };
    mesh.colored_vertex(at, light(0.0));
    for ring in 1..=RINGS {
        let far = (ring as f32 / RINGS as f32).powf(1.6);
        for k in 0..ROUND {
            let (s, c) = (k as f32 * std::f32::consts::TAU / ROUND as f32).sin_cos();
            mesh.colored_vertex(at + egui::vec2(c, s) * (far * wide), light(far));
        }
    }
    for k in 0..ROUND {
        let next = (k + 1) % ROUND;
        mesh.add_triangle(0, 1 + k, 1 + next);
        for ring in 0..RINGS - 1 {
            let (a, b) = (1 + ring * ROUND, 1 + (ring + 1) * ROUND);
            mesh.add_triangle(a + k, b + k, b + next);
            mesh.add_triangle(a + k, b + next, a + next);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flash on the far side of the Sun does not shine through it.
    #[test]
    fn a_flash_behind_the_edge_is_not_seen() {
        let eye = DVec3::X * 3.0;
        let at = |angle: f64| DVec3::new(angle.cos(), angle.sin(), 0.0);
        assert_eq!(seen_share(eye, at(0.3)), 1.0);
        // The edge is where the cosine is a third.
        assert!(seen_share(eye, at(1.23)) > 0.95);
        let little = seen_share(eye, at(1.4));
        assert!(little > 0.3 && little < 0.7, "{little}");
        assert_eq!(seen_share(eye, at(2.0)), 0.0);
        // Of a dot one sees both sides.
        assert!(seen_share(eye * 1e4, at(1.5)) > 0.9);
    }

    /// The Moon would break at 18,000 km from the middle of the Earth; Saturn's rings are
    /// inside of that line for ice.
    #[test]
    fn where_things_are_torn_apart() {
        let body = |w: World| Body {
            id: 0,
            look: w.look(),
            gm: w.gm(),
            radius: w.radius(),
            r: Vec3::ZERO,
            v: Vec3::ZERO,
        };
        let km = roche(&body(World::Moon), World::Earth.gm());
        let km = km * cosmos_reference::planets::UNIT_KM;
        assert!((17_500.0..19_000.0).contains(&km), "{km}");
    }
}
