//! Flying among the planets in the belt's window (docs/FLIGHT.md, ADR-054): what
//! there is to see and where, how it is lit, its names, and the date.

use super::{BeltMode, hand, real, worlds};
use crate::flight_suns;
use crate::hud::{ACCENT, DIM, WARN, grouped};
use crate::render::flight::find;
use crate::render::flight::{Thing, View, Who, goes_about, pace_text, sun_radius};
use crate::render::planet_draw::airless::{Around, Home, Hoop, locked};
use crate::render::planet_draw::{self, Face};
use crate::render::planet_map::Body as Mapped;
use crate::render::ring_draw::{self, RingNow, has_ring};
use crate::sun;
use cosmos_core::Vec3;
use cosmos_core::belt_run::{Body, FIRST_NEW, GHOST, Look};
use cosmos_core::saturn::{FROM_KM, TO_KM};
use cosmos_gpu::belt::{FINE_UNITS, Sight, Stand};
use cosmos_reference::belt::{AU, YEAR, years};
use cosmos_reference::planets::{UNIT_KM, World, date_at, date_text, place};
use cosmos_reference::satellites::{self, SATELLITES, Satellite};
use cosmos_reference::system::SHINES;
use egui::{Color32, FontId, Pos2, Rect, RichText};
use glam::{DVec2, DVec3};
use std::collections::HashMap;

mod moon_words;
pub(super) mod planet_words;

pub const STAR: &str = "the star";

/// Seconds for which the screen says that one has gone through the ring's plane.
const SAYS: f64 = 5.0;

/// So many points beside a dot is still on it.
const REACH: f64 = 14.0;
/// A disc of a larger radius, in points, is what others stand before.
const BEHIND_OTHERS: f64 = 40.0;

/// Each planet's plain colour, linear, for its dot and until its map is there. By
/// eye, from what is known of its light.
fn color(world: World) -> [f32; 3] {
    match world {
        World::Mercury => [0.42, 0.37, 0.32],
        World::Venus => [0.86, 0.74, 0.50],
        World::Earth => [0.16, 0.32, 0.68],
        World::Moon => [0.44, 0.43, 0.41],
        World::Mars => [0.66, 0.27, 0.12],
        World::Jupiter => [0.72, 0.54, 0.36],
        World::Saturn => [0.80, 0.64, 0.38],
        World::Uranus => [0.46, 0.74, 0.78],
        World::Neptune => [0.22, 0.42, 0.80],
    }
}

fn a_star(who: Who, r: DVec3, gm: f64, name: &'static str) -> Thing {
    Thing {
        who,
        r,
        radius: flight_suns::radius(gm) * sun_radius(),
        gm,
        star: true,
        // Its own, from its heat: `sun.rs`.
        color: [1.0; 3],
        face: None,
        name,
    }
}

/// A body of the run as it is drawn. `face`: how its maps are turned.
fn a_body(b: &Body, face: impl Fn(World) -> Option<Face>) -> Thing {
    let (who, r) = (Who::Run(b.id), d(b.r));
    // Runs of an earlier version have giants and stars, by their numbers.
    let world = match b.look {
        Look::NONE => World::GIANTS.get(b.id as usize).copied(),
        look => World::of(look),
    };
    if let Some(moon) = satellites::of(b.look) {
        // How it is turned is said later: that depends on its planet.
        return Thing {
            who,
            r,
            radius: b.radius,
            gm: b.gm,
            star: super::hand::is_star(b),
            color: moon_color(moon.name),
            face: None,
            name: moon.name,
        };
    }
    let Some(world) = world else {
        return a_star(who, r, b.gm, "Star");
    };
    let own = b.id < FIRST_NEW;
    let thing = Thing {
        gm: b.gm,
        name: if own {
            world.facts().name
        } else {
            another(world)
        },
        // Its axes are those of the real one, and there is one ring.
        ..a_world(
            who,
            world,
            r,
            face(world).filter(|_| own || world != World::Saturn),
        )
    };
    if b.look == Look::NONE {
        return thing;
    }
    Thing {
        radius: b.radius,
        star: super::hand::is_star(b),
        ..thing
    }
}

/// The name of one that was thrown.
fn another(world: World) -> &'static str {
    match world {
        World::Jupiter => "Another Jupiter",
        World::Earth => "Another Earth",
        World::Moon => "Another Moon",
        _ => "Another world",
    }
}

fn a_world(who: Who, world: World, r: DVec3, face: Option<Face>) -> Thing {
    Thing {
        who,
        r,
        radius: world.facts().radius_km / UNIT_KM,
        gm: world.gm(),
        star: false,
        color: color(world),
        face,
        name: world.facts().name,
    }
}

/// The planet itself among everything, not one like it that was thrown.
fn planet(of: World, all: &[Thing]) -> Option<&Thing> {
    let its = |t: &&Thing| t.face.is_some_and(|f| f.world == of && f.moon.is_none());
    all.iter()
        .filter(its)
        .find(|t| t.name == of.facts().name && !matches!(t.who, Who::Own(_)))
}

/// How a moon of a giant is turned and what stands around it, `from` its planet and going
/// there in a while to `ahead`.
fn dressed(m: &Satellite, home: Option<&Thing>, from: DVec3, ahead: DVec3) -> Option<Face> {
    let body = Mapped::named(m.name)?;
    let up = home
        .and_then(|h| h.face.as_ref())
        .map_or(DVec3::Z, |f| f.axes[2]);
    // Its own north is that of its orbit, on the side of its planet's.
    let own = from.cross(ahead).normalize_or(up);
    let own = if own.dot(up) < 0.0 { -own } else { own };
    let around = home.map_or(Around::default(), |home| {
        let ring = Hoop {
            up,
            from: FROM_KM as f64 / UNIT_KM,
            to: TO_KM as f64 / UNIT_KM,
            shade: 0.6,
            lends: 0.62,
        };
        Around {
            home: Some(Home {
                r: home.r,
                radius: home.radius,
                tint: light_of(m.of),
                ring: (m.of == World::Saturn).then_some(ring),
            }),
            ..Default::default()
        }
    });
    Some(Face::moon(body, locked(from, own), 0.0, around))
}

/// The moons of the giants on the day `date`, each beside its planet.
fn satellites(all: &[Thing], date: f64) -> Vec<Thing> {
    let one = |(k, m): (u32, Satellite)| {
        let home = planet(m.of, all)?;
        home.face.as_ref()?;
        let (from, ahead) = (d(m.place(date)), d(m.place(date + 0.02)));
        Some(Thing {
            who: Who::Moon(k),
            r: home.r + from,
            radius: m.radius_km / UNIT_KM,
            gm: m.gm(),
            star: false,
            color: moon_color(m.name),
            face: dressed(&m, Some(home), from, ahead),
            name: m.name,
        })
    };
    (0..).zip(SATELLITES).filter_map(one).collect()
}

/// The plain colour of a planet's moon, for its dot. By eye.
fn moon_color(name: &str) -> [f32; 3] {
    match name {
        "Mimas" => [0.60, 0.59, 0.57],
        "Enceladus" => [0.88, 0.89, 0.90],
        "Tethys" => [0.74, 0.73, 0.70],
        "Dione" => [0.62, 0.61, 0.59],
        "Rhea" => [0.64, 0.62, 0.59],
        "Titan" => [0.72, 0.48, 0.20],
        "Iapetus" => [0.36, 0.33, 0.29],
        "Io" => [0.70, 0.64, 0.36],
        "Europa" => [0.68, 0.63, 0.55],
        "Ganymede" => [0.44, 0.41, 0.37],
        "Callisto" => [0.24, 0.21, 0.18],
        _ => [0.70, 0.65, 0.62],
    }
}

/// What a planet throws back on its moons, as colour. By eye.
fn light_of(world: World) -> [f32; 3] {
    match world {
        World::Saturn => SATURN_LIGHT,
        World::Jupiter => [0.62, 0.53, 0.44],
        World::Neptune => [0.20, 0.34, 0.55],
        w => color(w),
    }
}

/// What Saturn throws back, as colour.
pub const SATURN_LIGHT: [f32; 3] = [0.66, 0.56, 0.42];

pub fn d(v: cosmos_core::Vec3) -> DVec3 {
    DVec3::new(v.x, v.y, v.z)
}

pub fn v(d: DVec3) -> cosmos_core::Vec3 {
    cosmos_core::Vec3::new(d.x, d.y, d.z)
}

/// How far the clocks here are ahead of universal time now, in days.
pub fn zone_here() -> f64 {
    chrono::Local::now().offset().local_minus_utc() as f64 / 86_400.0
}

/// How far it is from the thick of the belt.
fn aside(eye: DVec3) -> f64 {
    let flat = (eye.x.hypot(eye.y) - 2.75 / AU).abs() - 0.7 / AU;
    flat.max(0.0).hypot((eye.z.abs() - 0.35 / AU).max(0.0))
}

/// Light of asteroids: that of one at the distance 1, and what the card counts
/// it with. Seen from the start, the belt is as bright as it always was here,
/// whatever their number. Closer by, single ones come out of it, and the picture
/// gets darker so that the near ones do not blind: among them, one as far as
/// some dozen times the usual distance to the nearest is a faint star.
fn shine(eye: DVec3, asteroids: usize, tall: f64) -> (f64, Stand) {
    let n = asteroids.max(1) as f64;
    let home = 4.2f64;
    let whole = 2.6e5 * home * home / n;
    let away = aside(eye);
    // As many fewer are nearer, the farther apart they are.
    let apart = (1e7 / n).powf(2.0 / 3.0);
    let close = apart * (0.12 * away * away * away + 1.5e-3);
    let light = whole * close / (whole + close);
    // From close by there is more to tell apart than from afar.
    let steps = (16.0 / away.max(1.0).powi(2)).max(1.0);
    let gain = 16.0 * steps * away.max(0.3).powi(2);
    // No single one is brighter than a bright star.
    let most = (4.0 * gain / light).clamp(1.0, 8e6);
    let stand = Stand {
        eye: eye.as_vec3().to_array(),
        gain: gain as f32,
        most: most as f32,
        rush: 0.0,
        goes: [0.0; 3],
        sizes: [0.0; 2],
    };
    (tall * tall * light / (FINE_UNITS as f64 * gain), stand)
}

/// Said while the run cannot go on.
fn stands_still(why: &str) -> String {
    let why = why.trim_end_matches('.');
    format!("Time stands still: {why}. Ctrl + Z goes back, R begins again.")
}

/// Whether `t` fills a good part of the picture.
fn large(view: &View, t: &Thing) -> bool {
    view.pixels(t) > 60.0 && flight_suns::share_of_image(view, t) > 0.0
}

/// How much of the asteroids' light is left while Saturn and its ring fill the
/// picture. Behind them, towards the Sun, the belt would drown the ring's faint
/// light from behind. A camera that is set for the ring would show nothing of it.
fn beside_saturn(view: &View, saturn: &Thing) -> f64 {
    let ring = 2.35 * view.pixels(saturn) / (0.5 * view.size[1]);
    let x = ((ring - 0.1) / 0.6).clamp(0.0, 1.0);
    1.0 - 0.94 * x * x * (3.0 - 2.0 * x)
}

const GROOVES: &str = "Cassini measured this ring kilometre by kilometre. The grooves finer \
                       than that are drawn by us.";

/// The camera and the plane of Saturn's ring.
#[derive(Clone, Copy, Default)]
pub struct Plane {
    /// Where the camera was, as `ring_draw::stands` has it.
    was: Option<DVec3>,
    /// How much the ice that one flies through hides.
    pub mist: f64,
    /// Seconds since the last way through, and whether that was to the side in the
    /// Sun.
    crossed: Option<(f64, bool)>,
}

impl Plane {
    /// `dt` seconds later, with the camera at `eye`.
    pub fn update(&mut self, dt: f64, ring: &RingNow, saturn: Option<&Thing>, eye: DVec3) {
        self.mist *= (-dt / 0.22).exp();
        self.crossed = self.crossed.map(|c| (c.0 + dt, c.1)).filter(|c| c.0 < SAYS);
        let now = saturn.and_then(|t| ring_draw::stands(t, eye));
        let (Some(t), Some(now)) = (saturn, now) else {
            *self = Self::default();
            return;
        };
        // As much as the ice there hides from straight above, within a few
        // kilometres, or for a moment if one was faster than that.
        let much = |p: DVec3| 0.8 * (1.0 - (-2.0 * ring.thick(p)).exp());
        self.mist = self.mist.max(much(now) * (-(now.z / 4.0).powi(2)).exp());
        if let Some(was) = self.was.filter(|w| w.z * now.z < 0.0) {
            let there = was + (now - was) * (was.z / (was.z - now.z));
            self.mist = self.mist.max(much(there));
            // Far away nobody would know what that is about.
            if there.length() < 8.0 * ring_draw::OUTER {
                self.crossed = Some((0.0, ring_draw::sunny(t, now.z)));
            }
        }
        self.was = Some(now);
    }

    fn says(&self) -> Option<&'static str> {
        self.crossed.map(|c| match c.1 {
            true => "Through the plane of the ring, to its side in the Sun",
            false => "Through the plane of the ring, to its dark side",
        })
    }

    /// What to say to a camera that is so low over the ice that it sees more than the
    /// map has.
    fn grooves(&self, ring: &RingNow, view: &View) -> Option<String> {
        let near = |p: &DVec3| p.z.abs() * view.pixel() < 0.7 && ring.thick(*p) > 0.01;
        self.was.filter(near)?;
        Some(match ring.is_today() {
            true => GROOVES.into(),
            false => format!(
                "This is the ring as you left it, in steps of {:.0} km. The grooves finer than \
                 that are drawn by us.",
                ring.step()
            ),
        })
    }
}

/// Names on the screen: how far each has faded in, and where it was drawn last.
#[derive(Default)]
pub struct Names {
    pub(super) shown: HashMap<Who, (f32, Rect)>,
    /// What is real about the planet in view is told.
    pub about: bool,
    /// Venus without its clouds.
    pub bare: bool,
    /// The player's moons by their numbers, as in the ring.
    pub numbered: bool,
    /// The Sun is what one looks at, and its name is above.
    pub at_sun: bool,
    /// The list of worlds has also the lesser known asteroids.
    pub(super) more: bool,
    /// Where that list is, and on whose line the pointer stands.
    pub(super) list: Option<Rect>,
    /// The same of the things to try, at the left.
    pub(super) tries: Option<Rect>,
    pub(super) pointed: Option<Who>,
}

/// Where a name of that size may stand beside a body: right, left, over or under it.
fn sides(at: Pos2, radius: f32, size: egui::Vec2) -> [Rect; 4] {
    let away = radius.max(4.0) + 7.0;
    let half = 0.5 * size;
    [
        egui::vec2(away + half.x, 0.0),
        egui::vec2(-away - half.x, 0.0),
        egui::vec2(0.0, -away - half.y + 3.0),
        egui::vec2(0.0, away + half.y - 3.0),
    ]
    .map(|by| Rect::from_center_size(at + by, size))
}

/// The disc of a star on the screen, in points, and how far away it is.
struct Disc {
    at: Pos2,
    radius: f32,
    far: f64,
}

impl Disc {
    /// Whether the name `s` of something `away` lies on the star, though that something is
    /// behind it: one would take it to be before it.
    fn is_under(&self, s: &Rect, away: f64) -> bool {
        self.far < away && s.distance_to_pos(self.at) < self.radius
    }
}

fn discs(view: &View, things: &[Thing], ppp: f32) -> Vec<Disc> {
    let disc = |t: &Thing| {
        let [x, y, _] = view.place(t.r)?;
        Some(Disc {
            at: Pos2::new(x as f32 / ppp, y as f32 / ppp),
            radius: view.pixels(t) as f32 / ppp,
            far: (t.r - view.eye).length(),
        })
    };
    things.iter().filter(|t| t.star).filter_map(disc).collect()
}

impl BeltMode {
    /// How far time has got, also beyond the next step, if that is short now.
    pub fn date_reached(&self) -> Option<f64> {
        let start = self.run.record().start().date?;
        Some(date_at(start, self.run.place().tick, self.left))
    }

    /// The day it is in the picture, if the run began on one.
    pub fn date(&self) -> Option<f64> {
        let (tick, tau) = self.drawn_at();
        let start = self.run.record().start().date?;
        Some(date_at(start, tick, tau))
    }

    /// The tick that the picture is of, and how long after it.
    pub(super) fn drawn_at(&self) -> (u64, f64) {
        match &self.sky {
            Some(sky) => sky.tick(),
            None => (self.run.place().tick, self.tau()),
        }
    }

    /// The day that the calendar on the wall has at `date`, which is in universal time:
    /// in Greenwich it may still be yesterday or already tomorrow.
    pub fn day_text(&self, date: f64) -> String {
        date_text(date + self.zone)
    }

    /// What `tick` is called.
    pub fn when(&self, tick: u64) -> String {
        match self.run.record().start().date {
            Some(start) => self.day_text(date_at(start, tick, 0.0)),
            None => format!("Year {:.1}", years(tick)),
        }
    }

    /// Everything that can be flown to, where it is in the picture.
    pub fn everything(&self) -> Vec<Thing> {
        let now = self.system();
        let sun = Thing {
            radius: now.sun_radius,
            star: now.sun >= SHINES,
            ..a_star(Who::Sun, DVec3::ZERO, now.sun, "Sun")
        };
        let mut all = vec![sun];
        // Without a date nobody knows which way they are turned: then as today.
        let date = self.date();
        let day = date.unwrap_or_else(|| self.day_drawn());
        let pace = if self.paused {
            0.0
        } else {
            self.pace() * 365.25
        };
        let face = |w| Some(Face::new(w, day, pace, self.names.bare));
        all.extend(now.list.iter().map(|b| a_body(b, face)));
        for b in &now.list {
            let Some(m) = satellites::of(b.look) else {
                continue;
            };
            let home = planet(m.of, &all).copied();
            // Without its planet it keeps the side to the Sun.
            let first = self
                .host(&now, b)
                .map_or((Vec3::ZERO, Vec3::ZERO), |p| (p.r, p.v));
            let (from, goes) = (d(b.r - first.0), d(b.v - first.1));
            let soon = from + goes * (1e-3 * from.length() / goes.length().max(1e-12));
            if let Some(t) = all.iter_mut().find(|t| t.who == Who::Run(b.id)) {
                t.face = dressed(m, home.as_ref(), from, soon);
                t.name = self.moon_name(b).unwrap_or(t.name);
            }
        }
        if self.is_own() {
            self.own_things(&mut all, face);
        }
        self.turn_remnants(&mut all, pace);
        self.burn(&mut all);
        if let Some(date) = date {
            if !self.is_whole() {
                let one = |w| a_world(Who::Drawn(w), w, d(place(w, date)), face(w));
                all.extend(World::DRAWN.map(one));
            }
            let gone = self.are_bodies();
            let mut moons = satellites(&all, date);
            moons.retain(|t| !matches!(t.who, Who::Moon(k) if gone[k as usize]));
            if let Some((k, at)) = self.held.as_ref().and_then(|h| Some((h.moon?, h.at))) {
                let own = moons.iter_mut().find(|t| t.who == Who::Moon(k as u32));
                own.into_iter().for_each(|t| t.r = d(at));
            }
            all.extend(moons);
        }
        all.extend(self.own_moons(&all));
        all.extend(self.rocks());
        all
    }

    /// Years a second: what was asked for, or less near a planet and where a hand comes
    /// near one.
    pub fn pace(&self) -> f64 {
        if let Some(pace) = self.broken.pace() {
            return pace;
        }
        if self.is_riding() {
            return self.flight.pace() * self.near.share();
        }
        let most = self.falls_so_fast().min(self.flight.pace());
        self.speed.min(most) * self.near.share()
    }

    /// The star that waits, or is in the hand.
    fn waiting(&self) -> Option<Thing> {
        let day = self.day_drawn();
        let face = |w| Some(Face::new(w, day, 0.0, false));
        let held = self.held.as_ref();
        let held = held.filter(|h| h.id.is_none() && h.moon.is_none());
        // One that looks like a moon keeps the same side to the Sun.
        let a_body = |b: &Body| {
            let (from, mut t) = (d(b.r), a_body(b, face));
            if let Some(m) = satellites::of(b.look) {
                let ahead = from + DVec3::Z.cross(from) * 1e-3;
                t.face = dressed(m, None, from, ahead);
            }
            t
        };
        if let Some(h) = held.filter(|h| h.tray.is_some() && !h.home) {
            return Some(a_body(&Body { r: h.at, ..h.body }));
        }
        let held = held.filter(|h| h.tray.is_none()).map(|h| h.at);
        let r = held.or(self.waits).filter(|_| self.room_for(self.kind))?;
        let who = Who::Run(FIRST_NEW - 1);
        if let Some(b) = self.copied.filter(|b| b.look == self.kind) {
            let mut t = a_body(&Body {
                id: FIRST_NEW - 1,
                r: v(d(r)),
                ..b
            });
            if self.is_own() {
                // Also a star, which else has the size of its mass.
                t.radius = b.radius;
            }
            return Some(t);
        }
        Some(match World::of(self.kind).filter(|_| self.is_whole()) {
            Some(w) => a_world(who, w, d(r), Some(Face::new(w, self.day, 0.0, false))),
            None => a_star(who, d(r), self.star, STAR),
        })
    }

    /// Move the camera on, with the bodies where they are now.
    pub(super) fn move_camera(&mut self, dt: f64) {
        self.things = self.everything();
        self.stay_at_moons();
        self.go_along();
        self.stay_beside_the_middle();
        self.finds_the_middle();
        self.turn_to_what_is_left();
        self.flight.update(dt, self.speed, &self.things);
        self.calm_down();
        self.ran = if self.paused { 0.0 } else { self.pace() };
        let saturn = self.things.iter().find(|t| has_ring(t));
        let ring = &self.flight.ring;
        self.plane.update(dt, ring, saturn, self.flight.eye());
        // How fast time runs here, in its units a second, and how much one is
        // among the asteroids. Eased, or they would all flash on a pause.
        let stands = self.paused || self.maker.is_some();
        let runs = if stands { 0.0 } else { self.pace() / YEAR };
        self.rush.0 += (runs - self.rush.0) * (1.0 - (-6.0 * dt).exp());
        let far = aside(self.flight.eye()) / 0.4;
        self.rush.1 = (1.0 - far).clamp(0.0, 1.0);
    }

    /// Tell the card where the camera stands.
    pub(super) fn aim(&mut self, size: (u32, u32)) {
        let view = self.flight.view(size);
        let (_, mut stand) = self.shine(&view);
        // As far as one is among them. From afar the belt is one light, and that
        // does not depend on how fast it turns.
        // Only a point of each streak is drawn, and that keeps more than its
        // share of the light: half of it at 12 pixels a frame.
        let frame = self.rush.1 / (12.0 * 60.0 * view.pixel());
        stand.rush = (self.rush.0 * frame) as f32;
        stand.goes = (self.flight.speed() * frame).as_vec3().to_array();
        stand.sizes = self.sizes;
        let eye = glam::Vec3::from_array(stand.eye).as_dvec3();
        let see = Sight {
            view_proj: view.card(eye).to_cols_array(),
            size,
            tau: 0.0,
        };
        let belt = self.run.belt_mut();
        belt.stand(Some(stand));
        belt.look(Some(see));
    }

    /// Light of each unit in the counters, and how they are filled.
    pub(super) fn shine(&self, view: &View) -> (f64, Stand) {
        let (each, stand) = shine(view.eye, self.asteroids(), view.size[1] / 1080.0);
        let light = match self.run.record().start().catalogue {
            // Among them there is no ring.
            Some(_) => real::LIGHT + (1.0 - real::LIGHT) * self.rush.1,
            None => 1.0,
        };
        let saturn = self.things.iter().find(|t| has_ring(t));
        let light = light * saturn.map_or(1.0, |t| beside_saturn(view, t));
        (each * light, stand)
    }

    /// Whether `t` has a dot and a name from here.
    pub(super) fn shows(&self, t: &Thing) -> bool {
        let far = (t.r - self.flight.eye()).length();
        match t.who {
            // Nothing is left of it.
            Who::Sun => t.gm > 2.0 * GHOST,
            Who::Rock(n) => real::is_shown(n, far),
            // Once it is a little apart from its planet: some 15 pixels.
            Who::Moon(k) => SATELLITES[k as usize].far() > 0.01 * far,
            Who::Own(_) => crate::saturn::LONG > 0.01 * far,
            _ => true,
        }
    }

    /// Everything that is drawn.
    pub(super) fn scene(&self) -> Vec<Thing> {
        let mut all = self.things.clone();
        all.retain(|t| self.shows(t));
        all.extend(self.waiting());
        all
    }

    /// The body under the pointer or its name, in pixels.
    pub(super) fn point_at(&self, px: (f64, f64), size: (u32, u32), scale: f64) -> Option<Who> {
        let near = || self.flight.pick(px, size, REACH * scale, &self.things);
        self.point_with(px, size, scale, near)
    }

    /// The same for a click. A hand presses where a world was when the eye saw it, or where it
    /// will be, so one that moves is also there. And a moon before its planet is meant, not
    /// the planet.
    pub(super) fn meant(&self, px: (f64, f64), size: (u32, u32), scale: f64) -> Option<Who> {
        let near = || {
            let view = self.flight.view(size);
            let hand = DVec2::new(px.0, px.1);
            let near = self
                .things
                .iter()
                .filter(|t| self.shows(t))
                .filter_map(|t| {
                    let p = view.place(t.r)?;
                    let large = view.pixels(t);
                    let way = self.beside_its_way(t.who, DVec2::new(p[0], p[1]), hand);
                    let off = (way - large).max(0.0);
                    (off < REACH * scale && !view.hidden(t, &self.things))
                        .then_some((off, large, t))
                });
            let near: Vec<_> = near.collect();
            let small = near.iter().filter(|n| n.1 < BEHIND_OTHERS * scale);
            let small: Vec<_> = small.collect();
            let all = if small.is_empty() {
                near.iter().collect()
            } else {
                small
            };
            let least = all.iter().map(|n| n.0).fold(f64::INFINITY, f64::min);
            // Of a planet and its moon in one dot, the planet.
            let same = all.into_iter().filter(|n| n.0 < least + 3.0);
            same.max_by(|a, b| a.1.total_cmp(&b.1)).map(|n| n.2.who)
        };
        self.point_with(px, size, scale, near)
    }

    /// The Sun, a name, or what is `near`.
    fn point_with(
        &self,
        px: (f64, f64),
        size: (u32, u32),
        scale: f64,
        near: impl FnOnce() -> Option<Who>,
    ) -> Option<Who> {
        let at = Pos2::new((px.0 / scale) as f32, (px.1 / scale) as f32);
        // A planet's name may pass over the Sun, or the planet itself beside it.
        let view = self.flight.view(size);
        let on_it = |t: &Thing| {
            let away = |p: [f64; 3]| (p[0] - px.0).hypot(p[1] - px.1);
            let near = view.pixels(t).max(5.0 * scale);
            t.who == Who::Sun
                && self.shows(t)
                && view.place(t.r).is_some_and(|p| away(p) < near)
                && !view.hidden(t, &self.things)
        };
        if self.things.iter().any(on_it) {
            return Some(Who::Sun);
        }
        let named = self.names.shown.iter();
        // The star that waits has a name too, but it is there to be thrown.
        let mut named = named.filter(|(who, (a, rect))| {
            *a > 0.3 && rect.contains(at) && find(&self.things, **who).is_some()
        });
        // One's own moon is part of the ring, and that is behind the door.
        let there = |who: &Who| !matches!(who, Who::Own(_));
        let gone = |who: &Who| find(&self.things, *who).is_some_and(|t| !self.shows(t));
        let who = named.next().map(|n| *n.0).or_else(near);
        who.filter(there).filter(|w| *w != Who::Sun || !gone(w))
    }

    /// A name beside each body, where there is room for it.
    pub(super) fn show_names(&mut self, ctx: &egui::Context, view: &View) {
        let ppp = ctx.pixels_per_point();
        let painter = ctx.layer_painter(egui::LayerId::background());
        let dt = ctx.input(|i| i.stable_dt).min(0.1);
        let screen = ctx.content_rect();
        let under = ctx.pointer_latest_pos();
        // In the ring the buttons at the bottom have that place to themselves.
        let foot = (self.names.numbered || self.names.at_sun)
            .then(|| crate::frame::Places::on(screen).foot);
        let bar = self.lot.map(|_| crate::frame::Places::on(screen));
        let buttons = bar.map(|b| b.undo.union(b.play).union(b.words).expand(10.0));
        let mut taken: Vec<Rect> = foot
            .into_iter()
            .chain(buttons)
            .chain(bar.map(|b| b.line))
            .chain(self.names.list)
            .chain(self.names.tries)
            // The head of the panel above those, and the ways back in the middle.
            .chain(
                self.names
                    .tries
                    .map(|r| r.with_max_y(r.top()).with_min_y(screen.top())),
            )
            .chain((!self.names.at_sun).then(|| self.ways_out(screen)))
            .chain(self.lot.map(|l| l.home))
            .collect();
        let mut dots: Vec<(Pos2, f32)> = vec![];
        let mut next = HashMap::new();
        let waiting = self.waiting();
        // What matters more gets its name first.
        let rank = |t: &Thing| match (t.who, t.face.map(|f| f.world)) {
            (Who::Run(id), _) if id >= FIRST_NEW - 1 => 0,
            (Who::Sun, _) => 1,
            (_, Some(World::Earth)) => 3,
            (_, Some(World::Moon)) | (Who::Moon(_) | Who::Own(_), _) => 7,
            (_, Some(World::Mars)) => 4,
            (_, Some(World::Venus)) => 5,
            (_, Some(World::Mercury)) => 6,
            // The famous ones before the others.
            (Who::Rock(n), _) if real::is_shown(n, f64::INFINITY) => 8,
            (Who::Rock(_), _) => 9,
            _ => 2,
        };
        // While a planet fills the picture, the star's words would stand across it,
        // and so would Saturn's own name across its ring: the line below has it.
        let fills = |t: &Thing| t.face.is_some() && large(view, t);
        let waiting = waiting.filter(|_| !self.things.iter().any(fills));
        let mut all: Vec<Thing> = self.things.iter().copied().chain(waiting).collect();
        let saturn = self.things.iter().find(|t| has_ring(t)).copied();
        // What the ring hides has no name in front of it.
        let ring = self.flight.ring.clone();
        let open = |s: &Thing, t: &Thing| ring_draw::comes_through(&ring, s, view.eye, t.r);
        let veiled = |t: &Thing| saturn.is_some_and(|s| open(&s, t) < 0.25);
        // One from the bottom row that is in the hand has no name yet.
        let new = self.held.as_ref().is_some_and(|h| h.tray.is_some());
        let says = |t: &Thing| {
            t.who == Who::Own(crate::hand::NEW) || new && t.who == Who::Run(FIRST_NEW - 1)
        };
        all.retain(|t| !(has_ring(t) && fills(t)) && !says(t));
        all.retain(|t| !self.broken.is_only_a_middle(t.who));
        if self.names.at_sun {
            // Only what one may know in its sky.
            all.retain(|t| {
                let moon = t.face.is_some_and(|f| f.world == World::Moon);
                matches!(t.who, Who::Run(_) | Who::Drawn(_)) && !moon
            });
        }
        all.sort_by_key(rank);
        let discs = discs(view, &self.things, ppp);
        for t in &all {
            // Its name may still reach into the picture, but it has one at the edge.
            if self.is_beyond(t, view, ppp, screen) {
                continue;
            }
            let Some([x, y, _]) = view.place(t.r) else {
                continue;
            };
            let at = Pos2::new(x as f32 / ppp, y as f32 / ppp);
            let radius = view.pixels(t) as f32 / ppp;
            let before = self.names.shown.get(&t.who).copied();
            let text: String = match t.who {
                Who::Run(id) if id == FIRST_NEW - 1 => match t.star {
                    true if self.is_own() => "Throw this star".into(),
                    true => "Throw this star at the Sun".into(),
                    false => format!("Throw this {} at something", t.name),
                },
                // In the ring there may be several.
                Who::Own(id) if self.names.numbered => crate::deeds::name(id),
                _ => t.name.into(),
            };
            let font = FontId::proportional(14.0);
            let galley = painter.layout_no_wrap(text, font, Color32::PLACEHOLDER);
            let sides = sides(at, radius, galley.size());
            let planet = t.face.is_some() && matches!(t.who, Who::Run(_) | Who::Drawn(_));
            // The side it is on, until it has faded there: then the first with room. In the
            // belt all have theirs on the right.
            let nearest = |r: Rect| {
                let far = |s: &Rect| (s.min - r.min).length();
                (0..4).min_by(|a, b| far(&sides[*a]).total_cmp(&far(&sides[*b])))
            };
            let away = (t.r - view.eye).length();
            let over = |s: &Rect| discs.iter().any(|d| d.is_under(s, away));
            let room = |s: &Rect| {
                screen.contains_rect(*s)
                    && !over(s)
                    && !taken.iter().any(|r| r.intersects(s.expand(3.0)))
            };
            let on = before.filter(|b| planet && b.0 > 0.1);
            let on = on.and_then(|b| nearest(b.1));
            let free = || planet.then(|| sides.iter().position(room)).flatten();
            let side = on.or_else(free).unwrap_or(0);
            let rect = sides[side];
            let to = rect.min;
            let was = before.map_or(0.0, |b| b.0);
            // One that is there gives way a little later than it comes.
            let slack = if was > 0.0 { -2.0 } else { 3.0 };
            // A rock has a ring about its dot, and that needs room too.
            let ringed = matches!(t.who, Who::Rock(_)) && radius < 3.0;
            let whole = match ringed {
                true => rect.union(Rect::from_center_size(at, egui::vec2(14.0, 14.0))),
                false => rect,
            };
            let test = whole.expand(slack);
            let beside = |p: &(Pos2, f32)| p.0.distance(at) < 9.0 + slack && p.1 >= radius;
            // One that has no dot from here has a name under the pointer only.
            let pointed = under.is_some_and(|p| p.distance(at) < 12.0);
            let hides = !pointed && !self.shows(t);
            let clear = screen.intersects(rect)
                && !hides
                && !over(&rect)
                && !view.hidden(t, &self.things)
                && !veiled(t)
                && !taken.iter().any(|r| r.intersects(test))
                && !dots.iter().any(beside);
            if !hides {
                dots.push((at, radius));
            }
            let goal = if clear { 1.0 } else { 0.0 };
            let alpha = was + (goal - was) * (1.0 - (-9.0 * dt).exp());
            if !clear && (alpha < 0.02 || !screen.intersects(rect)) {
                continue;
            }
            if clear {
                taken.push(whole);
            }
            next.insert(t.who, (alpha, rect));
            let tone = match (t.star, t.who) {
                (true, Who::Run(_)) => Color32::from_rgb(255, 178, 132),
                (_, Who::Own(_)) if self.names.numbered => crate::frame::INK,
                _ => Color32::from_rgb(196, 202, 212),
            };
            let shade = Color32::BLACK.gamma_multiply(0.8 * alpha);
            let shift = egui::vec2(1.0, 1.0);
            if ringed {
                // Its dot would be lost in the belt.
                painter.circle_stroke(at, 5.5, egui::Stroke::new(2.5, shade));
                painter.circle_stroke(at, 5.5, egui::Stroke::new(1.2, tone.gamma_multiply(alpha)));
            }
            if self.names.numbered && matches!(t.who, Who::Own(_)) {
                // The player's moon is over ice and cloud as bright as its name.
                let dark = Color32::BLACK.gamma_multiply(0.55 * alpha);
                painter.rect_filled(rect.expand2(egui::vec2(8.0, 3.0)), 8.0, dark);
            }
            painter.galley_with_override_text_color(to + shift, galley.clone(), shade);
            painter.galley_with_override_text_color(to, galley, tone.gamma_multiply(alpha));
        }
        self.names_beyond(&painter, view, (ppp, screen, dt), taken, &mut next);
        self.names.shown = next;
    }

    /// Where names at the edge may stand: clear of the buttons at the top and of the words and
    /// the line of time below.
    fn inside(screen: Rect) -> Rect {
        Rect::from_min_max(
            screen.min + egui::vec2(16.0, 92.0),
            screen.max - egui::vec2(16.0, 170.0),
        )
    }

    /// Whether this one is not in the picture and has its name at the edge.
    /// One behind the buttons at the top or the list at the left cannot be seen either.
    pub(super) fn is_beyond(&self, t: &Thing, view: &View, ppp: f32, screen: Rect) -> bool {
        let none = self.names.at_sun || self.names.numbered || self.flight.flies();
        let Some(world) = t.face.map(|f| f.world).filter(|_| !none) else {
            return false;
        };
        let at = self.flight.at();
        let here = find(&self.things, at).and_then(|t| t.face).map(|f| f.world);
        let run = matches!(t.who, Who::Run(_) | Who::Drawn(_));
        let wanted = run
            && t.who != at
            && match (at, here) {
                (Who::Sun, _) => world != World::Moon,
                (_, Some(World::Earth)) => world == World::Moon,
                (_, Some(World::Moon)) => world == World::Earth,
                _ => false,
            };
        let whole = Rect::from_min_size(Pos2::ZERO, screen.size()).shrink(2.0);
        let place = view.place(t.r);
        let place = place.map(|[x, y, _]| Pos2::new(x as f32 / ppp, y as f32 / ppp));
        let row = self.ways_out(screen);
        let covered = |p| row.contains(p) || self.names.tries.is_some_and(|r| r.contains(p));
        let seen = place.is_some_and(|p| whole.contains(p) && !covered(p));
        wanted && Self::inside(screen).is_positive() && !seen
    }

    /// The buttons at the top that lead elsewhere.
    fn ways_out(&self, screen: Rect) -> Rect {
        let middle = egui::pos2(screen.center().x, screen.top() + 28.0);
        let back = self.flight.leads_back(&self.things).is_some();
        let wide = if back { 680.0 } else { 500.0 };
        Rect::from_center_size(middle, egui::vec2(wide, 56.0))
    }

    /// The names of planets that are not in the picture stand at its edge, on the side where
    /// they are: a stranger does not know that Neptune is there at all, or where the Moon is
    /// when they stand beside the Earth.
    pub(super) fn names_beyond(
        &self,
        painter: &egui::Painter,
        view: &View,
        (ppp, screen, dt): (f32, Rect, f32),
        mut taken: Vec<Rect>,
        next: &mut HashMap<Who, (f32, Rect)>,
    ) {
        let inside = worlds::clear_of(self.names.list, Self::inside(screen));
        let beyond = |t: &&Thing| self.is_beyond(t, view, ppp, screen);
        for t in self.things.iter().filter(beyond) {
            let c = view.seen(t.r);
            let way = egui::vec2((c.x / view.tan[0]) as f32, (-c.y / view.tan[1]) as f32);
            let way = (way * screen.size()).normalized();
            let font = FontId::proportional(14.0);
            let galley = painter.layout_no_wrap(t.name.into(), font, Color32::PLACEHOLDER);
            // With room for the arrow, on the side it points to.
            const ARROW: f32 = 14.0;
            let half = 0.5 * (galley.size() + egui::vec2(ARROW, 0.0));
            let room = inside.shrink2(half);
            // From the middle to the edge.
            let long = |w: f32, h: f32| {
                if w.abs() > 1e-4 {
                    h / w.abs()
                } else {
                    f32::MAX
                }
            };
            let far = long(way.x, 0.5 * room.width()).min(long(way.y, 0.5 * room.height()));
            let edge = room.center() + way * far;
            // One that stands there already is passed.
            let step = match (edge.x - room.left())
                .abs()
                .min((edge.x - room.right()).abs())
                < 1.0
            {
                true => egui::vec2(0.0, 24.0),
                false => egui::vec2(galley.size().x + 14.0, 0.0),
            };
            // As far as past the list at the left.
            let ways = (0..30).map(|k| if k % 2 == 1 { k / 2 + 1 } else { -k / 2 });
            let mut rects = ways
                .map(|k| Rect::from_center_size(room.clamp(edge + step * k as f32), 2.0 * half));
            let free = |r: &Rect| !taken.iter().any(|x| x.intersects(r.expand(3.0)));
            let Some(rect) = rects.find(free) else {
                continue;
            };
            taken.push(rect);
            let was = self.names.shown.get(&t.who).map_or(0.0, |s| s.0);
            let alpha = was + (1.0 - was) * (1.0 - (-9.0 * dt).exp());
            next.insert(t.who, (alpha, rect));
            let tone = Color32::from_rgb(196, 202, 212).gamma_multiply(0.85 * alpha);
            let shade = Color32::BLACK.gamma_multiply(0.8 * alpha);
            let shift = egui::vec2(1.0, 1.0);
            let (text, tip) = match way.x < 0.0 {
                true => (rect.min + egui::vec2(ARROW, 0.0), rect.left() + 5.0),
                false => (rect.min, rect.right() - 5.0),
            };
            let tip = Pos2::new(tip, rect.center().y);
            let aside = 0.8 * way.rot90();
            let corners = [way, aside - way * 0.6, -aside - way * 0.6].map(|c| tip + c * 5.0);
            let shape = egui::Shape::convex_polygon(corners.to_vec(), tone, egui::Stroke::NONE);
            painter.add(shape);
            painter.galley_with_override_text_color(text + shift, galley.clone(), shade);
            painter.galley_with_override_text_color(text, galley, tone);
        }
    }

    /// The day, and while the run is back in time also the one it is back from.
    pub fn date_words(&self) -> String {
        let now = self.when(self.run.place().tick);
        let now = self.date().map_or(now, |date| self.day_text(date));
        match self.run.is_behind() {
            true => format!("{now}, back from {}", self.when(self.run.record().end())),
            false => now,
        }
    }

    /// How fast time runs, and why.
    pub fn pace_words(&self) -> (String, String) {
        if let Some(words) = self.broken.words() {
            return (pace_text(self.pace()), words);
        }
        (pace_text(self.pace() * self.reached), self.why_so())
    }

    /// Both in one line.
    #[cfg(test)]
    pub fn time_text(&self) -> String {
        let now = self.date_words();
        if self.paused || self.run.is_behind() {
            return now;
        }
        let (pace, why) = self.pace_words();
        let why = if why.is_empty() {
            why
        } else {
            format!(", {why}")
        };
        format!("{now}  ·  {pace}{why}")
    }

    /// Something is in the hand, and time waits for it.
    pub fn holds(&self) -> bool {
        self.held.is_some()
    }

    /// What Undo would take back, and what it has taken back.
    pub fn done_words(&self) -> [Option<&str>; 2] {
        self.done.words()
    }

    /// Beside a world, until something was done: that it can be thrown from here too.
    fn how_here(&self, view: &View) -> Option<String> {
        let Who::Run(id) = self.flight.at() else {
            return None;
        };
        let fresh = self.is_whole() && !self.flight.flies() && self.done.words()[0].is_none();
        let t = self.things.iter().find(|t| t.who == Who::Run(id))?;
        let handy = view.pixels(t) < hand::HANDY * view.size[1];
        (fresh && handy).then(|| {
            let it = self.called(id);
            format!(
                "Drag {it} to throw it, or click it to change it. Drag beside it to look around."
            )
        })
    }

    /// At a moon that is dark because its planet stands before the Sun: why it is.
    fn in_a_shadow(&self) -> Option<String> {
        let at = self.flight.at();
        let home = goes_about(at, &self.things).filter(|_| !self.flight.flies())?;
        let find = |who| self.things.iter().find(|t| t.who == who);
        let (moon, planet) = (find(at)?, find(home)?);
        moon.is_dark_behind(planet).then(|| {
            let (moon, planet) = (moon.name, planet.name);
            format!("{moon} is in {planet}'s shadow now. Faster takes it back into the light.")
        })
    }

    /// What is made up, small, and once how to fly. `up`: points from below.
    pub(super) fn show_words(&mut self, ctx: &egui::Context, view: &View, up: f32) {
        // What fills the picture says what it is. Not what is behind the camera.
        let large = |t: &&Thing| large(view, t);
        let star = self.things.iter().any(|t| t.star && large(&t));
        let near = |a: &&Thing, b: &&Thing| view.pixels(a).total_cmp(&view.pixels(b));
        let planet = self.things.iter().filter(large).max_by(near);
        let planet = planet.filter(|t| t.face.is_some() && !star).copied();
        let words = match self.run.record().start().date {
            _ if star => {
                let ours =
                    |t: &Thing| t.who == Who::Sun && large(&t) && crate::flight_suns::is_ours(t);
                let ours = self.things.iter().any(ours);
                if ours { sun::HONEST_SUN } else { sun::HONEST }.to_string()
            }
            _ if planet.is_some() => String::new(),
            Some(day) => self.what_is_real(day),
            None if self.is_own() => super::own::HONEST.to_string(),
            None => super::HONEST.to_string(),
        };
        let words = self.plane.grooves(&self.flight.ring, view).unwrap_or(words);
        const QUIET: Color32 = Color32::from_rgb(196, 202, 212);
        let line = if self.maker.is_some() {
            let share = 100 * self.run.belt().belt().len() / self.asteroids().max(1);
            let start = self.run.record().start();
            let text = match (start.catalogue, start.date) {
                _ if self.is_made() => "Getting the graphics card ready".into(),
                (Some(_), Some(day)) => format!(
                    "Taking {} asteroids along their orbits to {}",
                    grouped(start.asteroids),
                    self.day_text(day)
                ),
                _ => format!("Making the belt: {share}%"),
            };
            Some((text, QUIET))
        } else if self.waits_for_card {
            Some((crate::kernels::WAITS.into(), QUIET))
        } else if self.broken.waits() {
            Some((self.broken.waits_for().into(), QUIET))
        } else if let Some(said) = &self.said {
            Some((said.clone(), WARN))
        } else if let Some(why) = self.run.halted() {
            // For as long as it stands still, and not only until something else is said.
            Some((stands_still(why), WARN))
        } else if let Some(news) = self.news.words(self.lived) {
            Some((news.to_string(), WARN))
        } else {
            let what = match self.run.record().start().catalogue {
                Some(_) => "the Sun, a planet or a named asteroid",
                None => "the Sun or a planet",
            };
            let how = format!("Double-click {what} to fly there. Esc brings you back.");
            let how = match self.is_whole() {
                true => format!("Drag any planet, or a new one from below, to throw it. {how}"),
                false => how,
            };
            let fresh = !self.flight.flown && self.done.words()[0].is_none();
            let how = match self.is_own() {
                true => self.own_hint(),
                false => fresh.then_some(how).or_else(|| self.how_here(view)),
            };
            let how = how.or_else(|| self.in_a_shadow());
            let crossed = self.plane.says().map(String::from);
            how.or(crossed).map(|text| (text, QUIET))
        };
        let mut up = up;
        if let Some(planet) = planet {
            up += self.show_about(ctx, &planet, up);
        }
        up += self.show_door(ctx, up);
        let area = egui::Area::new(egui::Id::unique("belt words"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -up])
            .interactable(false);
        area.show(ctx, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            // Asteroids behind the words would be read as part of them.
            let back = egui::Frame::new()
                .fill(Color32::from_black_alpha(244))
                .corner_radius(4.0)
                .inner_margin(egui::Margin::symmetric(10, 4));
            ui.vertical_centered(|ui| {
                if line.is_none() && words.is_empty() {
                    return;
                }
                back.show(ui, |ui| {
                    if let Some((text, color)) = line {
                        ui.label(RichText::new(text).size(15.0).color(color));
                    }
                    if !words.is_empty() {
                        ui.label(RichText::new(words).color(DIM).size(12.0));
                    }
                });
            });
        });
    }

    /// One line below a planet that fills the picture, and after a click what is
    /// real about it. Says how high that is, in points.
    fn show_about(&mut self, ctx: &egui::Context, t: &Thing, up: f32) -> f32 {
        let (name, face) = (t.name, t.face.expect("a face"));
        let yours = matches!(t.who, Who::Own(_));
        let broken = self.broken.about(t.who);
        let names = &mut self.names;
        let today = self.flight.ring.is_today();
        let area = egui::Area::new(egui::Id::unique("about a planet"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -up]);
        let shown = area.show(ctx, |ui| {
            ui.set_max_width(520.0);
            ui.vertical(|ui| {
                if names.about {
                    let w = match (broken, face.moon) {
                        (Some(w), _) => w,
                        (None, Some(body)) => moon_words::words(body, yours),
                        (None, None) => planet_words::words(face.world, face.bare, today),
                    };
                    egui::Frame::window(ui.style()).show(ui, |ui| {
                        ui.label(RichText::new(w.real));
                        ui.label(RichText::new(w.drawn).color(DIM));
                        if !w.credit.is_empty() {
                            let credit = format!("Pictures: {}", w.credit);
                            ui.label(RichText::new(credit).color(DIM).small());
                        }
                        if let Some(trouble) = planet_draw::trouble(face.body()) {
                            ui.label(RichText::new(trouble).color(WARN).small());
                        }
                    });
                }
                // Readable also over a bright ground.
                let shade = Color32::from_black_alpha(225);
                let row = egui::Frame::new().fill(shade).corner_radius(4.0);
                let row = row.inner_margin(egui::vec2(8.0, 3.0));
                row.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let text = match names.about {
                            true => "Close".to_string(),
                            false => format!("{name}: what is real here?"),
                        };
                        let link =
                            |text: String| egui::Label::new(RichText::new(text).color(ACCENT));
                        let click = egui::Sense::click();
                        let hand = egui::CursorIcon::PointingHand;
                        if ui
                            .add(link(text).sense(click))
                            .on_hover_cursor(hand)
                            .clicked()
                        {
                            names.about ^= true;
                        }
                        if face.world == World::Venus {
                            // A button: as one more link beside the first nobody found it.
                            let text = match names.bare {
                                true => "Put the clouds back",
                                false => "See the ground below, by radar",
                            };
                            ui.add_space(14.0);
                            let text = RichText::new(text).color(Color32::WHITE);
                            let button = egui::Button::new(text)
                                .fill(ACCENT.gamma_multiply(0.35))
                                .stroke(egui::Stroke::new(1.0, ACCENT));
                            if ui.add(button).on_hover_cursor(hand).clicked() {
                                names.bare ^= true;
                            }
                        }
                    })
                });
            });
        });
        shown.response.rect.height() + 4.0
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// The belt is as bright from the start as it was with one brightness for
    /// all, and gets darker without a step on the way in.
    #[test]
    fn asteroids_come_out_of_the_light_one_by_one() {
        for n in [1_000_000, 10_000_000, 50_000_000] {
            // Light of one asteroid at the distance `d` from the eye.
            let one = |eye: DVec3, d: f64| {
                let (each, stand) = shine(eye, n, 1.0);
                let much = (stand.gain as f64 / (d * d)).clamp(1.0, stand.most as f64);
                each * FINE_UNITS as f64 * much
            };
            let start = DVec3::new(0.0, -3.16, 2.77);
            let was = 2.6e5 / n as f64;
            let share = one(start, 4.2) / was;
            assert!((0.4..1.05).contains(&share), "{n}: {share}");
            // Straight down into the belt.
            let mut last = f64::NAN;
            for k in 0..=1000 {
                let x = k as f64 / 1000.0;
                let eye = start.lerp(DVec3::new(0.0, -0.53, 0.0), x);
                let light = one(eye, 0.5);
                if k > 0 {
                    assert!(
                        (light / last - 1.0).abs() < 0.05,
                        "{n} at {x}: {last} {light}"
                    );
                }
                last = light;
                assert!(one(eye, 1e-7) < 4.5, "never blinding");
            }
        }
    }

    /// The Sun, the planets, their moons and three small worlds on the day `date`, without a
    /// run. The small ones are only roughly where they should be.
    pub fn sky(date: f64) -> Vec<Thing> {
        let sun = a_star(Who::Sun, DVec3::ZERO, 1.0, "Sun");
        let face = |w| Some(Face::new(w, date, 0.0, false));
        let mut all = vec![sun];
        all.extend(World::ALL.map(|w| a_world(Who::Run(w.id()), w, d(place(w, date)), face(w))));
        all.extend(satellites(&all, date));
        let small = |number, far: f64, long: f64, lat: f64| {
            let (l, b) = (long.to_radians(), lat.to_radians());
            let way = DVec3::new(b.cos() * l.cos(), b.cos() * l.sin(), b.sin());
            let fact = cosmos_reference::named::find(number).expect("known");
            Thing {
                who: Who::Rock(number),
                r: way * far / AU,
                radius: fact.radius_km / UNIT_KM,
                gm: fact.gm(),
                star: false,
                color: [1.0; 3],
                face: super::super::real::face(fact.name, date, 0.0),
                name: fact.name,
            }
        };
        all.push(small(2, 2.77, 200.0, 20.0));
        all.push(small(3, 2.67, 90.0, 10.0));
        all.push(small(134340, 35.5, 305.0, -4.0));
        all.push(small(136199, 95.6, 25.0, -11.5));
        all
    }

    /// Mimas goes through Saturn's shadow in every round. It lies 3.08 radii of Saturn out and
    /// the Sun 9 to 15 degrees beside its orbit then, so that takes 6 to 10% of the round.
    /// Iapetus passes beside it.
    #[test]
    fn mimas_is_dark_for_a_while() {
        const TRIES: usize = 4000;
        let mut dark = [0; 2];
        for k in 0..TRIES {
            let all = sky(2_461_400.5 + 0.0317 * k as f64);
            let called = |name| all.iter().find(|t| t.name == name).unwrap();
            for (n, moon) in ["Mimas", "Iapetus"].into_iter().enumerate() {
                dark[n] += usize::from(called(moon).is_dark_behind(called("Saturn")));
            }
        }
        let share = dark[0] as f64 / TRIES as f64;
        println!("{share:.3} of the time, and {} times", dark[1]);
        assert!((0.06..0.1).contains(&share) && dark[1] == 0);
    }

    /// Wherever one comes from and on whatever day: what a world is known for is in the picture
    /// on arrival and lit, unless it is in the night. The way there leads through nothing and
    /// never swings round.
    #[test]
    fn a_flight_lands_before_what_a_world_is_known_for() {
        use crate::render::flight::{Flight, MONTH, goes_about};
        use crate::render::planet_draw::airless::known_for;
        const FRAME: f64 = 1.0 / 60.0;
        let (mut lit, mut dark, mut longest, mut nearest) = (0, 0, 0.0f64, f64::INFINITY);
        for day in 0..12 {
            let first = 2_461_400.5 + 11.3 * day as f64;
            let all = sky(first);
            let famous = |t: &&Thing| t.face.is_some_and(|f| known_for(f.body()).is_some());
            for to in all.iter().filter(famous).map(|t| t.who) {
                for from in [None, goes_about(to, &all)] {
                    let (mut date, mut f) = (first, Flight::new());
                    let mut go = |f: &mut Flight| {
                        date += FRAME * f.pace().min(MONTH) * 365.25;
                        let all = sky(date);
                        f.update(FRAME, MONTH, &all);
                        all
                    };
                    let mut all = go(&mut f);
                    if let Some(home) = from {
                        f.fly(home, &all);
                        while f.flies() {
                            all = go(&mut f);
                        }
                    }
                    f.fly(to, &all);
                    let (mut frames, mut was) = (0, None::<DVec3>);
                    while f.flies() {
                        all = go(&mut f);
                        frames += 1;
                        let ahead = f.view((1600, 960)).ahead;
                        let turn = was.map_or(1.0, |w| w.dot(ahead).min(1.0)).acos();
                        assert!(
                            turn.to_degrees() < 5.0,
                            "{to:?}: {} degrees",
                            turn.to_degrees()
                        );
                        was = Some(ahead);
                        // Clear of all, also of what it leaves.
                        for t in &all {
                            let away = f.eye() - t.r;
                            nearest = nearest.min(away.length() / t.closest(away));
                        }
                    }
                    longest = longest.max(frames as f64 * FRAME);
                    let t = find(&all, to).unwrap();
                    let face = t.face.unwrap();
                    let [east, north] = known_for(face.body()).unwrap().map(f64::to_radians);
                    let (s, c) = east.sin_cos();
                    let known = (face.axes[0] * c + face.axes[1] * s) * north.cos()
                        + face.axes[2] * north.sin();
                    let seen = (f.eye() - t.r).normalize().dot(known);
                    let day = known.dot(-t.r.normalize());
                    if day > 0.1 {
                        lit += 1;
                        assert!(seen > 0.55, "{}, {day:.2} in the day: {seen:.2}", t.name);
                    } else {
                        dark += 1;
                    }
                }
            }
        }
        println!(
            "{lit} lit, {dark} in the night, the longest flight {longest:.1} s, as near to \
             something as {nearest:.2}"
        );
        assert!(lit > 100 && nearest > 1.1);
    }

    /// The walk of somebody who has never played, on the processor alone: how fast time runs
    /// and the worlds go over the screen, how often a double click meets what was meant, and
    /// how long the flights take. The planets go as in their tables.
    #[test]
    #[ignore = "a measurement; prints tables"]
    fn a_walk_from_saturn_to_pluto() {
        use crate::render::flight::{Flight, MONTH};
        const SIZE: (u32, u32) = (2560, 1440);
        const FRAME: f64 = 1.0 / 60.0;
        let who = |name: &str| {
            let all = sky(2_461_400.5);
            all.iter().find(|t| t.name == name).unwrap().who
        };
        let mut date = 2_461_400.5;
        let mut f = Flight::new();
        // As the window has it: what the camera slows stays slow.
        let asked = std::cell::Cell::new(MONTH);
        let mut go = |f: &mut Flight, seconds: f64| {
            for _ in 0..(seconds / FRAME).round() as usize {
                date += FRAME * f.pace().min(asked.get()) * 365.25;
                f.update(FRAME, asked.get(), &sky(date));
                asked.set(asked.get().min(f.most()));
            }
            date
        };
        go(&mut f, 0.1);
        // Flights: as one has to go today, and straight there.
        for way in [
            vec![
                "Saturn", "Mimas", "Saturn", "Titan", "Saturn", "", "Jupiter", "Io", "Jupiter", "",
                "Pallas", "", "Pluto",
            ],
            vec![
                "Saturn", "Mimas", "Titan", "Jupiter", "Io", "Pallas", "Pluto",
            ],
        ] {
            let mut sum = 0.0;
            for name in way {
                let all = sky(go(&mut f, 0.0));
                match name {
                    "" => assert!(f.back(&all)),
                    name => f.fly(who(name), &all),
                }
                let mut n = 0;
                while f.flies() {
                    go(&mut f, FRAME);
                    n += 1;
                }
                let took = n as f64 * FRAME;
                sum += took;
                let pace = f.pace().min(asked.get());
                println!(
                    "to {:<8} {took:>4.1} s, then {}",
                    if name.is_empty() { "overview" } else { name },
                    pace_text(pace)
                );
                go(&mut f, 1.0);
            }
            println!("all flights: {sum:.1} s\n");
        }
        // What one sees and meets, at a planet and after so many clicks of the wheel out.
        for (home, moons, day) in [
            (
                "Saturn",
                vec!["Mimas", "Tethys", "Rhea", "Titan", "Iapetus"],
                0.444,
            ),
            (
                "Jupiter",
                vec!["Io", "Europa", "Ganymede", "Callisto"],
                0.414,
            ),
        ] {
            for out in [0, 5, 10, 15, 20, 30, 40] {
                let mut f = Flight::new();
                asked.set(MONTH);
                go(&mut f, 0.1);
                let all = sky(go(&mut f, 0.0));
                f.fly(who(home), &all);
                while f.flies() {
                    go(&mut f, FRAME);
                }
                for _ in 0..out {
                    let all = sky(go(&mut f, 0.0));
                    f.zoom(-1.0, None, (0.0, 0.0), SIZE, &all);
                    go(&mut f, 0.05);
                }
                go(&mut f, 2.0);
                let pace = f.pace().min(asked.get());
                let days = pace * 365.25;
                println!(
                    "{home}, {out} clicks out, at {:?}: {}, its own day takes {:.2} s",
                    f.at(),
                    pace_text(pace),
                    day / days
                );
                for moon in &moons {
                    let (moon, mut seen, mut met, mut other, mut speed) = (who(moon), 0, 0, 0, 0.0);
                    const TRIES: usize = 60;
                    for k in 0..TRIES {
                        go(&mut f, 0.31);
                        let all = sky(go(&mut f, 0.0));
                        let view = f.view(SIZE);
                        let t = find(&all, moon).unwrap();
                        let on = view.place(t.r).filter(|p| {
                            (0.0..2560.0).contains(&p[0]) && (0.0..1440.0).contains(&p[1])
                        });
                        let Some(p) = on.filter(|_| !view.hidden(t, &all)) else {
                            continue;
                        };
                        seen += 1;
                        // The eye is a quarter of a second behind, and the second click comes
                        // 0.18 s after the first.
                        let angle = k as f64 * 2.4;
                        let hand = (p[0] + 4.0 * angle.cos(), p[1] + 4.0 * angle.sin());
                        go(&mut f, FRAME);
                        let all = sky(go(&mut f, 0.0));
                        let q = f.view(SIZE).place(find(&all, moon).unwrap().r).unwrap_or(p);
                        speed += (q[0] - p[0]).hypot(q[1] - p[1]) / FRAME;
                        go(&mut f, 0.25 + 0.18 - FRAME);
                        let all = sky(go(&mut f, 0.0));
                        match f.pick(hand, SIZE, 14.0, &all) {
                            Some(w) if w == moon => met += 1,
                            Some(_) => other += 1,
                            None => {}
                        }
                    }
                    let name = SATELLITES[match moon {
                        Who::Moon(k) => k as usize,
                        _ => 0,
                    }]
                    .name;
                    println!(
                        "   {name:<9} in the picture {:>3.0}%, {:>6.0} points a second, met {met}, another {other}, of {seen}",
                        100.0 * seen as f64 / TRIES as f64,
                        speed / (seen.max(1)) as f64
                    );
                }
            }
        }
        // From the start.
        let mut f = Flight::new();
        asked.set(MONTH);
        go(&mut f, 0.1);
        for name in [
            "Mercury", "Earth", "Mars", "Jupiter", "Saturn", "Pallas", "Pluto", "Eris",
        ] {
            let all = sky(go(&mut f, 0.0));
            let p = f.view(SIZE).place(find(&all, who(name)).unwrap().r);
            go(&mut f, FRAME);
            let all = sky(go(&mut f, 0.0));
            let q = f.view(SIZE).place(find(&all, who(name)).unwrap().r);
            if let (Some(p), Some(q)) = (p, q) {
                println!(
                    "start: {name:<8} at {:.0}, {:.0}: {:.0} points a second",
                    p[0],
                    p[1],
                    (q[0] - p[0]).hypot(q[1] - p[1]) / FRAME
                );
            } else {
                println!("start: {name} is behind");
            }
        }
    }
}
