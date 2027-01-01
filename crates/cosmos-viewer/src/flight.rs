//! The camera of a flight through the solar system (docs/FLIGHT.md, ADR-054).
//! Presentation only: it reads where bodies are and never changes a run.
//!
//! **A place is a body and an offset from it, in f64.** The camera belongs to the
//! body it is at and moves with it; otherwise Earth would be gone in a frame. The
//! graphics card is only told what is measured from the camera, so nothing there
//! shakes far from the Sun.
//!
//! **Speed follows the distance to what is near.** A flight divides the distance
//! to the body ahead by ten each second, and leaves the one behind likewise, only
//! faster. A click of the wheel goes 12% of the way.
//!
//! **The clock slows by itself at a planet** ([`calm`]): never faster than a moon
//! at the camera's distance goes round it in [`ROUND`] seconds, or than the planet
//! turns once in [`TURN`], and as soon as one sets out for it: Mercury would go round
//! the Sun a dozen times on the way. It never gets faster by itself, but for whoever goes with a
//! world that will hit something ([`Flight::ride`]): who leaves takes
//! the pace along ([`Flight::most`]), or all would whirl just when one looks for the
//! next place. A player can ask for more ([`Flight::allow`]), and a throw does
//! ([`Flight::rouse`]). How fast time runs is no part of a run, so it is the same
//! however one flies.

use super::flight_draw::light;
use super::planet_draw::{Face, airless};
use super::ring_draw::{self, RingNow};
use crate::camera::Roll;
use cosmos_core::Vec3;
use cosmos_core::belt_run::GHOST;
use cosmos_reference::coming::reach;
use cosmos_reference::planets::{UNIT_KM, World, unit_days};
use cosmos_reference::satellites::SATELLITES;
use cosmos_reference::turning::spin;
use glam::{DVec3, Mat4, Vec4};
use std::f64::consts::{PI, TAU};

/// What a camera can be at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Who {
    Sun,
    /// A body of the run, by its number.
    Run(u32),
    /// One that is only drawn.
    Drawn(World),
    /// An asteroid with a name, by its number.
    Rock(u32),
    /// A moon of a planet, by its place in `satellites::SATELLITES`.
    Moon(u32),
    /// A moon that the player has put into Saturn's ring, by its number there.
    Own(u32),
}

/// A body as the flight sees it, measured from the Sun in the belt's units.
#[derive(Clone, Copy, Debug)]
pub struct Thing {
    pub who: Who,
    pub r: DVec3,
    pub radius: f64,
    /// In Suns.
    pub gm: f64,
    /// It shines by itself.
    pub star: bool,
    pub color: [f32; 3],
    /// How it is turned, for its maps. Without, it has its plain colour.
    pub face: Option<Face>,
    pub name: &'static str,
}

impl Thing {
    /// Its shape as its own axes and half their lengths, if it is no ball.
    fn egg(&self) -> Option<([DVec3; 3], DVec3)> {
        let face = self.face.filter(|f| f.moon.is_some())?;
        let axes = DVec3::from(airless::axes(face.body()));
        (axes != DVec3::ONE).then_some((face.axes, axes * self.radius))
    }

    /// How far its ground is from its middle on the way `way`, without its mountains.
    pub fn ground(&self, way: DVec3) -> f64 {
        let Some((axes, long)) = self.egg() else {
            return self.radius;
        };
        let own = DVec3::from(axes.map(|a| a.dot(way)));
        own.length() / (own / long).length().max(1e-300)
    }

    /// Where a line from `eye` along the unit vector `way` passes nearest: how far along,
    /// by how many of its radii it misses the middle, and how long such a radius is there.
    pub fn passes(&self, eye: DVec3, way: DVec3) -> (f64, f64, f64) {
        let from = eye - self.r;
        let (axes, long) = self
            .egg()
            .unwrap_or(([DVec3::X, DVec3::Y, DVec3::Z], DVec3::splat(self.radius)));
        // Drawn out along its axes it is a ball, and a line stays a line.
        let own = |v: DVec3| DVec3::from(axes.map(|a| a.dot(v))) / long;
        let (e, d) = (own(from), own(way));
        let along = -e.dot(d) / d.length_squared();
        let miss = (e + d * along).length();
        let radius = (from + way * along).length() / miss.max(1e-300);
        (along, miss, radius)
    }

    /// Whether `planet` stands before the Sun, seen from here.
    pub fn is_dark_behind(&self, planet: &Self) -> bool {
        let (along, miss, _) = planet.passes(self.r, -self.r.normalize_or(DVec3::X));
        along > 0.0 && miss < 1.0
    }

    /// How near its middle a camera on the way `way` from there may come: a third of a
    /// radius above a planet, just over the mountains of a moon that has some, and as far
    /// above a star as 35,000 km are above the Sun.
    pub fn closest(&self, way: DVec3) -> f64 {
        let ground = self
            .face
            .filter(|f| f.moon.is_some() || f.world == World::Moon);
        let ground = ground.and_then(|f| airless::ground(f.body()));
        self.ground(way)
            * match ground {
                Some(g) => g.hills() + 0.012,
                None if self.star => 1.0503,
                None => 4.0 / 3.0,
            }
    }
}

pub fn find(all: &[Thing], who: Who) -> Option<&Thing> {
    all.iter().find(|t| t.who == who)
}

/// The Sun's radius in units of length.
pub fn sun_radius() -> f64 {
    695_700.0 / UNIT_KM
}

// ---------------------------------------------------------------- the view

/// What is seen: the camera's place from the Sun, its axes, and the image.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: DVec3,
    pub right: DVec3,
    pub up: DVec3,
    pub ahead: DVec3,
    /// Tangents of half the field of view, across and up.
    pub tan: [f64; 2],
    /// Pixels.
    pub size: [f64; 2],
}

/// How far away depth is 1: a few hundred metres.
pub const NEAR: f64 = 5e-10;

/// The unit vector with this yaw and pitch.
fn toward(yaw: f64, pitch: f64) -> DVec3 {
    let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
    DVec3::new(cp * cy, cp * sy, sp)
}

/// Yaw and pitch of a vector.
fn angles(d: DVec3) -> [f64; 2] {
    [d.y.atan2(d.x), d.z.atan2(d.x.hypot(d.y))]
}

impl View {
    /// `back`: yaw and pitch of the way from what is looked at to the eye.
    fn new(eye: DVec3, back: [f64; 2], fov_y: f64, size: (u32, u32)) -> Self {
        let ahead = -toward(back[0], back[1]);
        let right = ahead.cross(DVec3::Z).normalize_or(DVec3::X);
        let size = [size.0.max(1) as f64, size.1.max(1) as f64];
        let tan = (0.5 * fov_y).tan();
        Self {
            eye,
            right,
            up: right.cross(ahead),
            ahead,
            tan: [tan * size[0] / size[1], tan],
            size,
        }
    }

    /// `r` along the axes: right, up, ahead.
    pub fn seen(&self, r: DVec3) -> DVec3 {
        let d = r - self.eye;
        DVec3::new(d.dot(self.right), d.dot(self.up), d.dot(self.ahead))
    }

    /// Where `r` is on the image in pixels, and how far ahead.
    pub fn place(&self, r: DVec3) -> Option<[f64; 3]> {
        let c = self.seen(r);
        (c.z > 0.0).then(|| {
            let x = c.x / (c.z * self.tan[0]);
            let y = c.y / (c.z * self.tan[1]);
            [
                (x + 1.0) * 0.5 * self.size[0],
                (1.0 - y) * 0.5 * self.size[1],
                c.z,
            ]
        })
    }

    /// The way through a pixel, one unit long along [`Self::ahead`].
    pub fn ray(&self, px: (f64, f64)) -> DVec3 {
        let x = (2.0 * px.0 / self.size[0] - 1.0) * self.tan[0];
        let y = (1.0 - 2.0 * px.1 / self.size[1]) * self.tan[1];
        self.ahead + self.right * x + self.up * y
    }

    /// Radians of a pixel in the middle of the image.
    pub fn pixel(&self) -> f64 {
        2.0 * self.tan[1] / self.size[1]
    }

    /// Radius of `t` on the image, in pixels.
    pub fn pixels(&self, t: &Thing) -> f64 {
        let d = (t.r - self.eye).length();
        t.radius / (self.pixel() * (d * d - t.radius * t.radius).max(1e-30).sqrt())
    }

    /// The projection for the card, of places from which `from` has been taken:
    /// the eye, or the eye as an f32 has it. Depth is 1 at [`NEAR`] and 0 at
    /// infinity, as everywhere.
    pub fn card(&self, from: DVec3) -> Mat4 {
        let off = self.eye - from;
        let row = |v: DVec3| v.as_vec3().extend(-v.dot(off) as f32);
        let near = Vec4::new(0.0, 0.0, 0.0, NEAR as f32);
        let (x, y) = (self.right / self.tan[0], self.up / self.tan[1]);
        Mat4::from_cols(row(x), row(y), near, row(self.ahead)).transpose()
    }

    /// Whether a nearer body stands before the middle of `t`.
    pub fn hidden(&self, t: &Thing, all: &[Thing]) -> bool {
        let to = t.r - self.eye;
        let far = to.length();
        let way = to / far;
        all.iter().filter(|o| o.who != t.who).any(|o| {
            let (along, miss, _) = o.passes(self.eye, way);
            along > 0.0 && along < far && miss < 1.0
        })
    }
}

// ---------------------------------------------------------------- the clock

/// Real seconds in which a moon at the camera's distance goes round, at the
/// fastest: for who looks, and for who has thrown something there.
const ROUND: f64 = 30.0;
const BRISK: f64 = 12.0;
/// Real seconds in which a planet beside the camera turns once, at the fastest. From
/// so many of its radii on it may be faster, as moons are farther out.
const TURN: f64 = 30.0;
const BESIDE: f64 = 6.0;

/// Years a second at which a moon at the distance of `eye` goes round the nearest body in
/// `round` seconds. The Sun and other stars do not count: one can wait there for a star.
fn rounds(eye: DVec3, all: &[Thing], round: f64) -> f64 {
    let years = unit_days() / 365.25;
    let one = |t: &Thing| {
        let d = (t.r - eye).length();
        TAU * (d * d * d / t.gm).sqrt() * years / round
    };
    let all = all.iter().filter(|t| !t.star).map(one);
    all.fold(f64::INFINITY, f64::min)
}

/// How fast time runs for a camera that comes to `eye`, at most, in years a second.
pub fn calm(eye: DVec3, all: &[Thing]) -> f64 {
    let turn = |t: &Thing| {
        let face = t.face?;
        let known = || face.moon.is_none().then(|| spin(face.world));
        let far = (t.r - eye).length() / (BESIDE * t.radius);
        let day = TAU / face.spins.or_else(known)?.abs() / 365.25;
        Some(day / TURN * far.max(1.0).powf(1.5))
    };
    let turns = all.iter().filter(|t| !t.star).filter_map(turn);
    turns.fold(rounds(eye, all, ROUND), f64::min)
}

/// The same for somebody who has thrown something there and wants to see what comes of it.
fn brisk(eye: DVec3, all: &[Thing]) -> f64 {
    rounds(eye, all, BRISK).max(calm(eye, all))
}

/// Hours in a year.
const HOURS: f64 = 24.0 * 365.25;
/// What one button makes slower and faster, in years a second: ten minutes, an hour, six,
/// a day, a week, a month, a year, and then ten times as much each.
pub const PACES: [f64; 9] = [
    1.0 / 6.0 / HOURS,
    1.0 / HOURS,
    6.0 / HOURS,
    1.0 / 365.25,
    7.0 / 365.25,
    MONTH,
    1.0,
    10.0,
    100.0,
];
pub const MONTH: f64 = 1.0 / 12.0;

/// The next of [`PACES`] from `years` a second.
pub fn next_pace(years: f64, up: bool) -> Option<f64> {
    match up {
        true => PACES.into_iter().find(|p| *p > 1.05 * years),
        false => PACES.into_iter().rev().find(|p| *p < 0.95 * years),
    }
}

/// A pace in words, from years a second.
pub fn pace_text(years: f64) -> String {
    let days = years * 365.25;
    let (n, one, many) = match days {
        d if d < 0.6 / 24.0 => (d * 1440.0, "minute", "minutes"),
        d if (6.8..7.2).contains(&d) => (1.0, "week", "weeks"),
        d if (29.0..32.0).contains(&d) => (1.0, "month", "months"),
        d if d < 2.0 => (d * 24.0, "hour", "hours"),
        d if d < 60.0 => (d, "day", "days"),
        d if d < 347.0 => (d / 30.44, "month", "months"),
        _ => (years, "year", "years"),
    };
    let text = match n {
        n if n < 0.95 => format!("{n:.1}"),
        n if n < 9.5 => format!("{:.1}", n).trim_end_matches(".0").to_string(),
        n => format!("{n:.0}"),
    };
    let word = if text == "1" { one } else { many };
    format!("{text} {word} a second")
}

// ---------------------------------------------------------------- the camera

/// What the camera looks at, from the body it is at, and from where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub target: DVec3,
    /// Of the way from there to the eye.
    pub yaw: f64,
    pub pitch: f64,
    pub distance: f64,
}

impl Pose {
    /// The eye, from the body.
    fn eye(&self) -> DVec3 {
        self.target + toward(self.yaw, self.pitch) * self.distance
    }

    /// A share `a` of the way to `to`.
    fn toward(&self, to: &Pose, a: f64) -> Pose {
        let lerp = |x: f64, y: f64| x + (y - x) * a;
        Pose {
            target: self.target.lerp(to.target, a),
            yaw: lerp(self.yaw, to.yaw),
            pitch: lerp(self.pitch, to.pitch),
            distance: lerp(self.distance.ln(), to.distance.ln()).exp(),
        }
    }
}

/// The start: 22 au from the Sun, all of the belt in view.
pub const HOME: Pose = Pose {
    target: DVec3::ZERO,
    yaw: -1.57,
    pitch: 0.72,
    distance: 4.2,
};
pub const FOV_Y: f64 = 38.0 * PI / 180.0;
/// Steepest pitch.
const STEEP: f64 = 1.53;
/// Farthest from what is looked at.
const FARTHEST: f64 = 40.0;
/// The share of the image's height that a body fills on arrival.
const FILLS: f64 = 2.0 / 3.0;
/// How far from Saturn a flight there ends, in its mean radii: the ring takes up
/// most of the picture's width then. How high over the ring's side in the Sun, and
/// how far round from the Sun, in radians: Saturn's shadow lies across the ring
/// and the ring's across Saturn.
const SEES_RING: f64 = 4.9;
const OVER_RING: f64 = 0.25;
const BESIDE_SUN: f64 = 0.58;
/// How near the wheel goes to the ring along the line of sight: 15 km.
const LOW: f64 = 15.0 / UNIT_KM;
/// The distance ahead is divided by ten each second, that behind multiplied by
/// ten in two thirds of one.
const AHEAD: f64 = std::f64::consts::LN_10;
const BEHIND: f64 = 1.5 * AHEAD;
/// So many powers of ten from both ends nothing of them is more than a dot. From there on,
/// and wholly one power farther, it goes `QUICK` times as fast.
const DOTS: f64 = 1.8 * AHEAD;
const QUICK: f64 = 5.0;
/// No flight is longer than this, in seconds.
const LONGEST: f64 = 6.5;
/// Seconds to pick up speed and to come to rest.
const START: f64 = 0.4;
const STOP: f64 = 0.7;
/// Seconds in which the clock slows on the way to a planet. Then the view turns.
const SLOWS: f64 = 0.35;
/// Time gets faster by a factor of e in one part of so many of a second.
const RISES: f64 = 4.0;
/// With so many seconds left to a hit there is no time to get slower by and by.
const SOON: f64 = 1.5;
/// Seconds in which speed that is left over dies out.
const DRIFT: f64 = 0.22;
/// How far that takes one between two bodies, at most, over the distance to the
/// second: as far as a click of the wheel. At many years a second planets race.
const GLIDE: f64 = 0.12;

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// `x` within half a turn of `near`.
fn within(x: f64, near: f64) -> f64 {
    near + (x - near + PI).rem_euclid(TAU) - PI
}

/// What `far` times the distance at an end takes from there or to there, in natural
/// logarithms at the usual speed.
fn spends(far: f64) -> f64 {
    let u = far.ln_1p();
    let x = (u - DOTS) / AHEAD;
    let quick = match x {
        ..0.0 => 0.0,
        ..1.0 => x * x * x * (1.0 - 0.5 * x),
        _ => x - 0.5,
    };
    u - (1.0 - 1.0 / QUICK) * AHEAD * quick
}

/// How far along a straight way of length `long` one is: the speed is that of a
/// fixed share a second of the distance `a` behind and `b` ahead of its ends, and more
/// where both ends are dots.
#[derive(Clone, Copy, Debug)]
struct Way {
    a: f64,
    b: f64,
    long: f64,
    /// Shares a second.
    behind: f64,
    ahead: f64,
    /// Seconds in all, with those to start and to stop.
    time: f64,
}

impl Way {
    fn new(a: f64, b: f64, long: f64) -> Self {
        let mut way = Self {
            a,
            b,
            long: long.max(1e-12),
            behind: BEHIND,
            ahead: AHEAD,
            time: 0.0,
        };
        let most = LONGEST - 0.5 * (START + STOP);
        let quick = way.since(0.0) / most;
        let slow = way.since(0.0) / (0.5 * (START + STOP));
        // Too far goes faster, and too near slower.
        let by = quick.max(1.0) * slow.min(1.0);
        (way.behind, way.ahead) = (way.behind * by, way.ahead * by);
        way.time = way.since(0.0) + 0.5 * (START + STOP);
        way
    }

    /// Seconds at full speed until `left` is left.
    fn since(&self, left: f64) -> f64 {
        let gone = self.long - left;
        spends(gone / self.a) / self.behind
            + (spends(self.long / self.b) - spends(left / self.b)) / self.ahead
    }

    /// The share of the way that is left after `t` seconds.
    fn left(&self, t: f64) -> f64 {
        let t = t.clamp(0.0, self.time);
        let whole = self.since(0.0);
        let at = if t < START {
            0.5 * t * t / START
        } else if t > self.time - STOP {
            whole - 0.5 * (self.time - t).powi(2) / STOP
        } else {
            t - 0.5 * START
        };
        if at >= whole {
            return 0.0;
        }
        // `since` falls as `left` grows. Halving in the logarithm of the
        // distance keeps the digits at the far end.
        let (mut lo, mut hi) = (self.b.ln(), (self.b + self.long).ln());
        for _ in 0..70 {
            let mid = 0.5 * (lo + hi);
            if self.since(mid.exp() - self.b) > at {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        ((0.5 * (lo + hi)).exp() - self.b).clamp(0.0, self.long) / self.long
    }
}

/// A flight under way.
#[derive(Clone, Copy, Debug)]
struct Trip {
    /// The body it leaves, and the eye from there at the start.
    from: Who,
    start: DVec3,
    to: Who,
    end: Pose,
    /// From how far beside the Sun's side it arrives. The body goes round the
    /// Sun meanwhile, and its day with it.
    day: Option<f64>,
    /// The yaw of the side it comes from, if it goes to one that is known for something: it
    /// bends round to there all the way, not at the end.
    comes: Option<f64>,
    way: Way,
    /// A bend to one side, so as not to go through anything.
    arc: DVec3,
    /// The view at the start, and the last yaw of the way to the target.
    turn: [f64; 2],
    yaw: f64,
    /// Years a second at the start, and on arrival at most.
    pace: (f64, f64),
    time: f64,
}

/// From how far beside the Sun's side, and from how high, one sees the Moon beside the Earth
/// when `to` is the Earth and `end` the place to stand. `None`: only from its night side, or
/// there is no Moon. `day`: the way to its light.
fn with_the_moon(to: Who, end: &Pose, all: &[Thing], day: DVec3) -> Option<[f64; 2]> {
    /// The farthest round from the Sun's side: half of what one sees is day there.
    const FARTHEST: i32 = 28;
    let is = |t: &&Thing, w| t.face.is_some_and(|f| f.world == w);
    let earth = all.iter().find(|t| t.who == to && is(t, World::Earth))?;
    let moon = all.iter().find(|t| is(t, World::Moon))?;
    let sun = angles(day)[0];
    // In no window it is wider over its height than that in ours.
    let tan = (0.5 * FOV_Y).tan();
    let ways = (-FARTHEST..=FARTHEST).flat_map(|k| (-5..=6).map(move |p| (k, p)));
    let ways = ways.filter_map(|(k, p)| {
        let (off, pitch) = (0.05 * k as f64, 0.08 * p as f64);
        let place = Pose {
            yaw: sun + off,
            pitch,
            ..*end
        };
        let view = View::new(earth.r + place.eye(), [sun + off, pitch], FOV_Y, (3, 2));
        let c = view.seen(moon.r);
        let (x, y) = (c.x / c.z / tan, c.y / c.z / tan);
        // Beside the disc, and clear of the words at the top and at the bottom.
        let clear = c.z > 0.0 && x.abs() < 1.2 && (-0.45..0.7).contains(&y);
        // A little from above, or the ways round it would be lines.
        let away = (off.abs() - 0.95).abs() + (pitch - 0.32).abs();
        (clear && x.hypot(y) > FILLS + 0.12).then_some((away, [off, pitch]))
    });
    let best = ways.min_by(|a, b| a.0.total_cmp(&b.0));
    best.map(|b| b.1)
}

/// From how far beside the Sun's side, and from how high, one sees what a body is known for,
/// as well as the day allows, with its light in the direction `day`. Part of it is in the night, as from everywhere else.
fn with_its_face(to: Who, all: &[Thing], day: DVec3) -> Option<[f64; 2]> {
    let t = all.iter().find(|t| t.who == to)?;
    let face = t.face?;
    let [east, north] = airless::known_for(face.body())?.map(f64::to_radians);
    let ((s, c), (up, flat)) = (east.sin_cos(), north.sin_cos());
    let known = (face.axes[0] * c + face.axes[1] * s) * flat + face.axes[2] * up;
    let (sun, noon) = (angles(day)[0], day.normalize());
    let ways = (-24..=24).flat_map(|k| (-20..=20).map(move |p| [0.05 * k as f64, 0.05 * p as f64]));
    let ways = ways.filter_map(|[off, pitch]| {
        let way = toward(sun + off, pitch);
        // As far beside the Sun as `fly_near` goes.
        let lit = (0.36..0.74).contains(&way.dot(noon));
        // A little from above where that is as good.
        lit.then_some((way.dot(known) - 0.1 * (pitch - 0.27).abs(), [off, pitch]))
    });
    let best = ways.max_by(|a, b| a.0.total_cmp(&b.0));
    best.map(|b| b.1)
}

/// Where the eye is when a share `left` of the way is left.
fn along(p0: DVec3, p1: DVec3, arc: DVec3, left: f64) -> DVec3 {
    p1 + (p0 - p1) * left + arc * (4.0 * left * (1.0 - left))
}

/// The same about the middle `r1` of where it goes, ever nearer, from the yaw `yaw` to `end`.
/// `share`: of the time that has gone.
fn round(p0: DVec3, r1: DVec3, end: &Pose, yaw: f64, (share, left): (f64, f64)) -> DVec3 {
    let (from, w) = (p0 - r1, smooth(share));
    let pitch = angles(from)[1];
    let way = toward(yaw + (end.yaw - yaw) * w, pitch + (end.pitch - pitch) * w);
    r1 + way * (end.distance + (from.length() - end.distance) * left)
}

pub struct Flight {
    /// The body the camera belongs to.
    at: Who,
    /// What all goes round, and what the overview is of: the Sun, or in a system of the
    /// player's own without one the heaviest star that is left.
    middle: Who,
    /// Day is where the brightest star stands, which need not be the one in the middle.
    pub many_stars: bool,
    goal: Pose,
    now: Pose,
    /// The view turned away from the target, by right drag.
    look: [f64; 2],
    looks: [f64; 2],
    /// Speed left over from another body or a flight, a real second.
    drift: DVec3,
    trip: Option<Trip>,
    /// The view from among the planets to go back to.
    overview: Pose,
    /// A body was gone to, also if it is the Sun.
    visits: bool,
    /// Bodies in the last frame and how fast each moved in it, a real second.
    was: Vec<(Who, DVec3, DVec3)>,
    /// The eye, the same way.
    eye: (DVec3, DVec3),
    back: [f64; 2],
    /// Years a second that time runs at.
    pace: f64,
    /// How many times faster than [`calm`] it may run here, because somebody wants it.
    over: f64,
    /// What it has been slowed to by where the camera is or goes.
    most: f64,
    /// Years a second for whoever goes with a world to its end, in place of all that.
    ride: Option<f64>,
    /// At the pace that it has all would be over at once.
    late: bool,
    /// It was so, and time is still faster than it is to be without.
    eases: bool,
    /// Has anybody flown yet?
    pub flown: bool,
    /// Somebody has chosen how far away to be since the two at which the camera is have met.
    chosen: bool,
    /// How far away that was as they met.
    met_from: f64,
    /// Saturn's ring as it is now. The wheel comes down on it.
    pub ring: RingNow,
    /// Whoever comes from the ring of particles may have had another way up.
    roll: Roll,
}

impl Flight {
    pub fn new() -> Self {
        Self {
            at: Who::Sun,
            middle: Who::Sun,
            many_stars: false,
            goal: HOME,
            now: HOME,
            look: [0.0; 2],
            looks: [0.0; 2],
            drift: DVec3::ZERO,
            trip: None,
            overview: HOME,
            visits: false,
            was: vec![],
            eye: (HOME.eye(), DVec3::ZERO),
            back: [HOME.yaw, HOME.pitch],
            pace: f64::INFINITY,
            over: 1.0,
            most: f64::INFINITY,
            ride: None,
            late: false,
            eases: false,
            flown: false,
            chosen: false,
            met_from: HOME.distance,
            ring: RingNow::default(),
            roll: Roll::default(),
        }
    }

    /// Somebody else leads the camera: it stands as `view` says and belongs to `who`,
    /// which is at `r`. From here one can fly on at any time.
    pub fn led(&mut self, view: &View, who: Who, r: DVec3) {
        let [yaw, pitch] = angles(-view.ahead);
        // What is looked at is beside the body.
        let to = r - view.eye;
        let distance = to.dot(view.ahead).max(0.2 * to.length());
        let here = Pose {
            target: view.eye + view.ahead * distance - r,
            yaw,
            pitch,
            distance,
        };
        self.leave_overview();
        (self.goal, self.now, self.at, self.trip) = (here, here, who, None);
        (self.look, self.looks, self.drift) = ([0.0; 2], [0.0; 2], DVec3::ZERO);
        (self.eye, self.back) = ((view.eye, DVec3::ZERO), [yaw, pitch]);
        let plain = View::new(view.eye, self.back, FOV_Y, (1, 1));
        self.roll = Roll::of(view.up.dot(plain.right).atan2(view.up.dot(plain.up)));
        self.was.clear();
        self.flown = true;
    }

    /// Stand at `eye` and look past `r`, by so many radians to the side and up.
    #[cfg(test)]
    pub fn look_from(&mut self, eye: DVec3, r: DVec3, past: [f64; 2]) {
        let [yaw, pitch] = angles(eye - r);
        let distance = (eye - r).length();
        *self = Self {
            ring: std::mem::take(&mut self.ring),
            ..Self::new()
        };
        self.goal = Pose {
            target: eye - toward(yaw, pitch) * distance,
            yaw,
            pitch,
            distance,
        };
        (self.now, self.look, self.looks) = (self.goal, past, past);
        self.eye.0 = eye;
        self.back = [yaw + past[0], pitch + past[1]];
    }

    pub fn at(&self) -> Who {
        self.trip.map_or(self.at, |t| t.to)
    }

    pub fn flies(&self) -> bool {
        self.trip.is_some()
    }

    /// On the way to the Sun itself, and not to where one sees all planets.
    pub fn comes_to_the_sun(&self) -> bool {
        let near = |t: Trip| t.to == Who::Sun && t.end.distance < 100.0 * sun_radius();
        self.trip.is_some_and(near)
    }

    pub fn eye(&self) -> DVec3 {
        self.eye.0
    }

    /// How fast the eye goes, a real second.
    pub fn speed(&self) -> DVec3 {
        self.eye.1
    }

    /// Years a second: what was asked for, or less near a planet.
    pub fn pace(&self) -> f64 {
        self.pace
    }

    /// The fastest that is right for where the camera is or goes. Whoever asks for a pace
    /// asks for no more than this from now on.
    pub fn most(&self) -> f64 {
        self.most
    }

    /// The player wants `years` a second here, also if that is a whirl.
    pub fn allow(&mut self, years: f64, all: &[Thing]) {
        self.over = (years / calm(self.eye.0, all)).max(1.0);
    }

    /// It may run faster here than one who only looks would like.
    pub fn is_roused(&self) -> bool {
        self.over > 1.0
    }

    /// Something was thrown: time may run as fast as one likes to see that, here or where
    /// the camera is going. How fast that is.
    pub fn rouse(&mut self, all: &[Thing]) -> f64 {
        let end = |t: Trip| self.place_of(all, t.to) + t.end.eye();
        let eye = self.trip.map_or(self.eye.0, end);
        let to = brisk(eye, all);
        self.over = (to / calm(eye, all)).max(1.0);
        if let Some(t) = self.trip.as_mut() {
            t.pace.1 = to;
        }
        to
    }

    /// Time runs so many years a second, whatever is right for one who only looks. `left`: the
    /// years to the end of it.
    pub fn ride(&mut self, years: Option<f64>, left: f64) {
        self.ride = years;
        self.late = left < SOON * self.pace;
        self.eases |= years.is_some();
    }

    /// It is to run as calmly again as for one who only looks.
    pub fn calms(&mut self) {
        self.over = 1.0;
    }

    fn set_pace(&mut self, dt: f64, asked: f64, all: &[Thing]) {
        self.most = self.over * calm(self.eye.0, all);
        let mut most = asked;
        if let Some(t) = self.trip {
            // A flight slows it to what will do on arrival, and never speeds it up:
            // the planet behind would swing round the Sun and the camera with it.
            let (from, to) = t.pace;
            most = most.min(from);
            if to < from {
                let share = smooth(t.time / SLOWS);
                self.most = self.most.min(from * (to / from).powf(share));
            }
        }
        // Down at once, and up by and by: from hours to a year in two seconds.
        let most = self.ride.unwrap_or(most.min(self.most));
        let by = (RISES * dt).exp();
        // To a ride and after it down by and by too, but at once if what was thrown from near by
        // would be there before it is seen.
        let least = match (self.ride, self.eases) {
            (Some(_), _) if self.late => 0.0,
            (Some(_), _) | (None, true) => self.pace / by,
            _ => 0.0,
        };
        self.pace = most.min(self.pace.max(1e-9) * by).max(least);
        self.eases = self.ride.is_some() || self.pace > most;
    }

    pub fn view(&self, size: (u32, u32)) -> View {
        let mut view = View::new(self.eye.0, self.back, FOV_Y, size);
        (view.right, view.up) = self.roll.lean(view.right, view.up);
        view
    }

    /// Where a body was in the last frame, and its speed.
    fn before(&self, who: Who) -> (DVec3, DVec3) {
        let found = self.was.iter().find(|w| w.0 == who);
        found.map_or((DVec3::ZERO, DVec3::ZERO), |w| (w.1, w.2))
    }

    /// How fast a body went in the last frame, a real second.
    pub fn goes(&self, who: Who) -> DVec3 {
        self.before(who).1
    }

    fn place_of(&self, all: &[Thing], who: Who) -> DVec3 {
        find(all, who).map_or_else(|| self.before(who).0, |t| t.r)
    }

    /// Belong to another body from now on. Nothing jumps: what is seen moves on
    /// as before for a moment.
    fn hand_over(&mut self, to: Who, all: &[Thing]) {
        let by = self.place_of(all, self.at) - self.place_of(all, to);
        self.goal.target += by;
        self.now.target += by;
        self.drift += self.before(self.at).1 - self.before(to).1;
        let far = (self.place_of(all, to) - self.eye.0).length();
        self.drift = self.drift.clamp_length_max(GLIDE * far / DRIFT);
        self.at = to;
    }

    /// A hand holds `who` and has put it `by` from where it was. The camera stays
    /// where it is, also if it belongs to that body.
    pub fn carried(&mut self, who: Who, by: DVec3) {
        for w in self.was.iter_mut().filter(|w| w.0 == who) {
            w.1 += by;
        }
        if self.at == who {
            self.goal.target -= by;
            self.now.target -= by;
        }
        if let Some(t) = self.trip.as_mut().filter(|t| t.from == who) {
            t.start -= by;
        }
    }

    /// Something has hit the body at which the camera is.
    pub fn is_hit(&mut self) {
        let far = self.trip.map_or(self.goal, |t| t.end).distance;
        (self.chosen, self.met_from) = (false, far);
    }

    /// Farther away from `who`, to `far` from it, where a cloud would close in around the
    /// camera; at most three times as far as it was. Not once somebody has used the wheel,
    /// for then they know where they want to be.
    pub fn steps_back(&mut self, who: Who, far: f64) {
        let far = far.min(3.0 * self.met_from);
        if self.at == who && self.trip.is_none() && !self.chosen && self.goal.distance < far {
            self.goal.distance = far;
        }
    }

    /// Fly to the body that the camera belongs to if it is not in the middle of the picture any
    /// more: what is left of a world that broke. Not if somebody has used the wheel since.
    pub fn finds_again(&mut self, all: &[Thing]) {
        let to = self.place_of(all, self.at) - self.eye.0;
        let ahead = -toward(self.back[0], self.back[1]);
        if self.trip.is_none() && !self.chosen && to.angle_between(ahead) > 0.3 * FOV_Y {
            self.fly(self.at, all);
        }
    }

    /// What was `from` is `to` from now on: nothing moves.
    pub fn becomes(&mut self, from: Who, to: Who) {
        let own = self.was.iter_mut().map(|w| &mut w.0).chain([&mut self.at]);
        let trip = self.trip.iter_mut().flat_map(|t| [&mut t.from, &mut t.to]);
        own.chain(trip)
            .filter(|w| **w == from)
            .for_each(|w| *w = to);
    }

    pub fn middle(&self) -> Who {
        self.middle
    }

    /// `who` is in the middle from now on. Whoever looks at all of them goes there, and looks
    /// from the same side; so does whoever was at a star that is gone.
    pub fn goes_round(&mut self, who: Who, all: &[Thing]) {
        let was = std::mem::replace(&mut self.middle, who);
        if self.trip.map_or(self.at, |t| t.to) != was {
            return;
        }
        let gone = find(all, was).is_none_or(|t| t.gm <= 2.0 * GHOST);
        let end = match (self.visits, self.trip) {
            (true, _) if gone => self.overview,
            (false, Some(t)) if who != was => t.end,
            (false, None) if who != was => self.goal,
            _ => return,
        };
        self.visits = false;
        self.set_out(who, end, None, all);
    }

    /// The way from `r` to where its light comes from.
    fn day(&self, all: &[Thing], r: DVec3) -> DVec3 {
        let light = match self.many_stars {
            true => light(all, r),
            false => -r,
        };
        if light == DVec3::ZERO { -r } else { light }
    }

    /// Keep the overview before leaving it.
    fn leave_overview(&mut self) {
        if self.at == self.middle && !self.visits && self.trip.is_none() {
            self.overview = self.goal;
        }
        self.visits = true;
    }

    // ------------------------------------------------------------ flights

    /// Fly to a body.
    pub fn fly(&mut self, to: Who, all: &[Thing]) {
        self.fly_near(to, 0.0, all);
    }

    /// The same, but it stops at least `least` from its middle: also what goes round it
    /// is in view.
    pub fn fly_near(&mut self, to: Who, least: f64, all: &[Thing]) {
        let Some(t) = find(all, to) else { return };
        let mut distance = t.radius / (FILLS * (0.5 * FOV_Y).tan()).atan().sin();
        let from = angles(self.eye.0 - t.r);
        let [mut yaw, mut pitch] = from;
        let mut day = None;
        let light = self.day(all, t.r);
        if t.star {
            pitch = pitch.clamp(-1.0, 1.0);
        } else {
            // Where a part of it is in the night, but most is not.
            let sun = angles(light);
            let off = within(yaw, sun[0]) - sun[0];
            let off = off.abs().clamp(0.75, 1.2).copysign(off);
            (yaw, day) = (sun[0] + off, Some(off));
            pitch = pitch.clamp(0.12, 0.42);
        }
        let its = with_its_face(to, all, light);
        if let Some([off, high]) = its {
            (yaw, day, pitch) = (angles(light)[0] + off, Some(off), high);
        }
        if let Some(way) = t
            .face
            .and_then(|f| over_the_ring(&f, light, self.eye.0 - t.r))
        {
            [yaw, pitch] = angles(way);
            let sun = angles(light)[0];
            day = Some(within(yaw, sun) - sun);
            distance = SEES_RING * t.radius;
        }
        let distance = distance.max(least);
        (self.chosen, self.met_from) = (false, distance);
        self.leave_overview();
        self.flown = true;
        let end = Pose {
            target: DVec3::ZERO,
            yaw,
            pitch,
            distance,
        };
        self.set_out(to, end, day, all);
        if its.is_some() {
            self.bend(all);
        }
    }

    /// Fly to a place at `to` itself: the eye `eye` from its middle, looking along the unit
    /// vector `ahead`, and turning about what is `far` before it.
    pub fn stand(&mut self, to: Who, eye: DVec3, ahead: DVec3, far: f64, all: &[Thing]) {
        if find(all, to).is_none() {
            return;
        }
        let [yaw, pitch] = angles(-ahead);
        self.leave_overview();
        self.flown = true;
        let end = Pose {
            target: eye + ahead * far,
            yaw,
            pitch,
            distance: far,
        };
        self.set_out(to, end, None, all);
    }

    /// Where [`Self::back`] leads: to that body, or without one to all of them.
    /// `None`: the camera is there.
    pub fn leads_back(&self, all: &[Thing]) -> Option<Option<Who>> {
        match goes_about(self.at(), all) {
            Some(home) => Some(Some(home)),
            None => self.visits.then_some(None),
        }
    }

    /// Back to the body this one goes about, or to the overview. False if the
    /// camera is there.
    pub fn back(&mut self, all: &[Thing]) -> bool {
        if let Some(home) = goes_about(self.at(), all) {
            self.fly(home, all);
            return true;
        }
        if !self.visits {
            return false;
        }
        self.visits = false;
        self.set_out(self.middle, self.overview, None, all);
        true
    }

    /// Back to where it all began.
    pub fn home(&mut self, all: &[Thing]) {
        self.visits = false;
        self.overview = HOME;
        self.set_out(self.middle, HOME, None, all);
    }

    fn set_out(&mut self, to: Who, end: Pose, day: Option<f64>, all: &[Thing]) {
        self.roll.level();
        self.over = 1.0;
        let from = match self.trip {
            Some(t) if t.way.left(t.time) < 0.5 => t.to,
            Some(t) => t.from,
            None => self.at,
        };
        let (eye, r0, r1) = (self.eye.0, self.place_of(all, from), self.place_of(all, to));
        let p1 = r1 + end.eye();
        let long = (eye - p1).length();
        let height = |p: DVec3| {
            let h = |t: &Thing| (t.r - p).length() - t.ground(p - t.r);
            let least = all.iter().map(h).fold(f64::INFINITY, f64::min);
            least.max(1e-7)
        };
        let way = Way::new(height(eye), height(p1), long);
        self.drift = self.eye.1 - self.before(from).1;
        // The speed of a seek or of another belt is not one to keep.
        let most = 2.0 * height(eye) / DRIFT;
        self.drift = self.drift.clamp_length_max(most);
        self.trip = Some(Trip {
            from,
            start: eye - r0,
            to,
            end,
            day,
            comes: None,
            way,
            arc: arc(|(_, left)| along(eye, p1, DVec3::ZERO, left), &way, all),
            turn: self.back,
            yaw: self.back[0],
            pace: (self.pace, calm(p1, all)),
            time: 0.0,
        });
    }

    /// Go round to the side one lands at all the way, and round what is in between.
    fn bend(&mut self, all: &[Thing]) {
        let Some(mut t) = self.trip else { return };
        let (p0, r1) = (self.eye.0, self.place_of(all, t.to));
        let yaw = within(angles(p0 - r1)[0], t.end.yaw);
        t.comes = Some(yaw);
        let way = |at: (f64, f64)| round(p0, r1, &t.end, yaw, at);
        t.arc = arc(way, &t.way, all);
        self.trip = Some(t);
    }

    fn go_on(&mut self, mut t: Trip, dt: f64, all: &[Thing]) -> Option<Trip> {
        t.time += dt;
        t.start += self.drift * dt;
        let (r0, r1) = (self.place_of(all, t.from), self.place_of(all, t.to));
        let light = self.day(all, r1);
        let done = t.time >= t.way.time;
        let left = if done { 0.0 } else { t.way.left(t.time) };
        // As soon as time is slow enough for the Moon, or the side that is known, to be
        // there still on arrival.
        if (t.time - dt..t.time).contains(&SLOWS)
            && t.day.is_some()
            && let Some([off, pitch]) =
                with_the_moon(t.to, &t.end, all, light).or_else(|| with_its_face(t.to, all, light))
        {
            (t.day, t.end.pitch) = (Some(off), pitch);
        }
        if let Some(off) = t.day {
            t.end.yaw = within(angles(light)[0] + off, t.end.yaw);
        }
        let (p0, p1) = (r0 + t.start, r1 + t.end.eye());
        let eye = match t.comes.as_mut() {
            None => along(p0, p1, t.arc, left),
            Some(was) => {
                // Which way round is settled as soon as it is known where to.
                let near = if t.time < SLOWS + dt { t.end.yaw } else { *was };
                *was = within(angles(p0 - r1)[0], near);
                let at = (t.time / t.way.time, left);
                round(p0, r1, &t.end, *was, at) + t.arc * (4.0 * left * (1.0 - left))
            }
        };
        self.eye.0 = outside(eye, all);
        // Turn to where it goes, and keep that in the middle.
        let to = angles(self.eye.0 - r1 - t.end.target);
        // The shorter way round, until it begins.
        let begun = t.time > SLOWS;
        t.yaw = within(to[0], if begun { t.yaw } else { t.turn[0] });
        let w = smooth((t.time - SLOWS) / (0.4 * t.way.time).min(1.5));
        let mix = |a: f64, b: f64| a + (b - a) * w;
        self.back = [
            mix(t.turn[0], t.yaw),
            mix(t.turn[1], to[1].clamp(-STEEP, STEEP)),
        ];
        if !done {
            return Some(t);
        }
        self.at = t.to;
        let end = Pose {
            yaw: within(t.end.yaw, self.back[0]),
            ..t.end
        };
        (self.goal, self.now) = (end, end);
        (self.look, self.looks) = ([0.0; 2], [0.0; 2]);
        self.drift = DVec3::ZERO;
        None
    }

    // ------------------------------------------------------------ each frame

    /// `dt` real seconds later, with the bodies where they are now. `asked`: how
    /// fast time should run, in years a second.
    pub fn update(&mut self, dt: f64, asked: f64, all: &[Thing]) {
        let speed = |now: DVec3, was: DVec3| match dt > 0.0 {
            true => (now - was) / dt,
            false => DVec3::ZERO,
        };
        let gone = |who| find(all, who).is_none();
        // A star may fall into something. Without a body to be at or to go to,
        // stay where that was.
        match self.trip {
            Some(t) if gone(t.to) => self.stay(all),
            Some(t) if gone(t.from) => self.leave_from_there(all),
            None if gone(self.at) => self.stay(all),
            _ => {}
        }
        let was = self.eye.0;
        self.roll.ease(dt);
        if let Some(t) = self.trip.take() {
            self.trip = self.go_on(t, dt, all);
        } else {
            let a = 1.0 - (-14.0 * dt).exp();
            self.goal.target += self.drift * dt;
            self.now.target += self.drift * dt;
            self.now = self.now.toward(&self.goal, a);
            for k in 0..2 {
                self.looks[k] += (self.look[k] - self.looks[k]) * a;
            }
            let r = self.place_of(all, self.at);
            self.eye.0 = outside(r + self.now.eye(), all);
            self.back = [
                self.now.yaw + self.looks[0],
                (self.now.pitch + self.looks[1]).clamp(-STEEP, STEEP),
            ];
        }
        self.drift *= (-dt / DRIFT).exp();
        self.set_pace(dt, asked, all);
        if dt > 0.0 {
            self.eye.1 = speed(self.eye.0, was);
        }
        let next = all.iter().map(|t| {
            let known = self.was.iter().find(|w| w.0 == t.who);
            let v = known.map_or(DVec3::ZERO, |w| match dt > 0.0 {
                true => speed(t.r, w.1),
                false => w.2,
            });
            (t.who, t.r, v)
        });
        self.was = next.collect();
    }

    /// What a flight left is gone. It goes on, from the same place at what is in the middle.
    fn leave_from_there(&mut self, all: &[Thing]) {
        let Some(mut t) = self.trip else { return };
        let ((r, v), sun) = (self.before(t.from), self.before(self.middle));
        t.start += r - self.place_of(all, self.middle);
        t.from = self.middle;
        let far = (self.eye.0 - r).length();
        self.drift = (self.drift + v - sun.1).clamp_length_max(GLIDE * far / DRIFT);
        self.trip = Some(t);
    }

    /// Belong to the Sun from where the camera is, looking the same way.
    fn stay(&mut self, all: &[Thing]) {
        let eye = self.eye.0 - self.place_of(all, self.middle);
        let far = (eye.length() * 0.5).clamp(1e-3, FARTHEST);
        let here = Pose {
            target: eye - toward(self.back[0], self.back[1]) * far,
            yaw: self.back[0],
            pitch: self.back[1],
            distance: far,
        };
        (self.goal, self.now, self.at) = (here, here, self.middle);
        (self.look, self.looks) = ([0.0; 2], [0.0; 2]);
        (self.trip, self.drift) = (None, DVec3::ZERO);
        // And then back among the planets.
        self.visits = false;
        self.set_out(self.middle, self.overview, None, all);
    }

    // ------------------------------------------------------------ the hand

    /// Turn about what is looked at, by a drag of (`dx`, `dy`) pixels.
    pub fn orbit(&mut self, dx: f64, dy: f64, all: &[Thing]) {
        // Low over a planet the ground would race by.
        let high = find(all, self.at).map_or(1.0, |t| {
            let eye = self.goal.eye();
            ((eye.length() - t.ground(eye)) / (3.2 * t.radius)).clamp(0.02, 1.0)
        });
        self.goal.yaw -= dx * 0.006 * high;
        self.goal.pitch = (self.goal.pitch + dy * 0.006 * high).clamp(-STEEP, STEEP);
        self.roll.level();
        self.keep_outside(all);
    }

    /// Look around from where the camera is: the picture goes with the pointer.
    pub fn look(&mut self, dx: f64, dy: f64, pixel: f64) {
        // Looking steeply up or down, a turn moves the middle less.
        self.look[0] += dx * pixel / self.back[1].cos().max(0.25);
        let pitch = self.goal.pitch + self.look[1] - dy * pixel;
        self.look[1] = pitch.clamp(-STEEP, STEEP) - self.goal.pitch;
    }

    fn keep_outside(&mut self, all: &[Thing]) {
        let r = self.place_of(all, self.at);
        let eye = r + self.goal.eye();
        self.goal.target += outside(eye, all) - eye;
    }

    /// Nearer or farther by `steps` clicks of the wheel. What is under the
    /// pointer stays there, and if that is a body the camera goes over to it.
    pub fn zoom(
        &mut self,
        steps: f64,
        over: Option<Who>,
        px: (f64, f64),
        size: (u32, u32),
        all: &[Thing],
    ) {
        if self.trip.is_some() || !steps.is_finite() {
            return;
        }
        self.chosen = true;
        if steps < 0.0 {
            return self.farther(-steps, all);
        }
        if let Some(who) = over.filter(|w| *w != self.at || *w == self.middle) {
            self.leave_overview();
            if who != self.at {
                self.over = 1.0;
                self.hand_over(who, all);
            }
        }
        let r = self.place_of(all, self.at);
        let eye = r + self.goal.eye();
        let back = [
            self.goal.yaw + self.look[0],
            (self.goal.pitch + self.look[1]).clamp(-STEEP, STEEP),
        ];
        let mut view = View::new(eye, back, FOV_Y, size);
        (view.right, view.up) = self.roll.lean(view.right, view.up);
        let ray = view.ray(px);
        // The point under the pointer, from the body.
        let own = find(all, self.at).filter(|t| over == Some(t.who));
        let depth = own.map_or(self.goal.distance, |t| (t.r - eye).dot(view.ahead));
        // The ring under the pointer, if one is close enough to see it large. It is
        // come upon like a ground, only that it can be flown through elsewhere.
        let ring = find(all, self.at).filter(|t| view.pixels(t) > 60.0);
        let ring = ring.and_then(|t| ring_draw::under(&self.ring, t, eye, ray));
        let under = match (ring, own) {
            (Some(at), _) => at,
            // A dot, or a small disc: straight for it.
            (_, Some(t)) if view.pixels(t) < 12.0 => DVec3::ZERO,
            _ => eye + ray * depth.max(0.0) - r,
        };
        let radius = find(all, self.at).map_or(sun_radius(), |t| t.radius);
        let least = if ring.is_some() { 0.0 } else { 0.3 * radius };
        if ring.is_some() && (under + r - eye).length() < LOW {
            return;
        }
        let k = 0.88f64.powf(steps);
        let nearer = |k: f64| Pose {
            target: under + (self.goal.target - under) * k,
            distance: self.goal.distance * k,
            ..self.goal
        };
        let room = |p: &Pose| outside(r + p.eye(), all) == r + p.eye();
        // As near as the ground allows.
        let (mut near, mut far) = (k, 1.0);
        if !room(&nearer(k)) {
            for _ in 0..40 {
                let mid = 0.5 * (near + far);
                if room(&nearer(mid)) {
                    far = mid;
                } else {
                    near = mid;
                }
            }
            self.goal = nearer(far);
            return;
        }
        let kept = k.max((least / self.goal.distance).min(1.0));
        self.goal = nearer(kept);
        // So close to nothing at all, it goes on straight ahead.
        self.goal.target += ray.normalize() * (least * (1.0 - k / kept));
        self.keep_outside(all);
    }

    fn farther(&mut self, steps: f64, all: &[Thing]) {
        let k = 0.88f64.powf(-steps);
        self.goal.distance = (self.goal.distance * k).min(FARTHEST);
        // What was looked at beside the body, and to the side, is let go. From low
        // over the ring one goes straight back first, and not along it to Saturn.
        let near = match find(all, self.at).is_some_and(ring_draw::has_ring) {
            true => (1.5 * self.goal.distance / self.goal.target.length().max(1e-12)).min(1.0),
            false => 1.0,
        };
        let keep = 0.9f64.powf(steps * near);
        self.goal.target *= keep;
        self.look = self.look.map(|x| x * keep);
        self.leave_far_behind(all);
        self.keep_outside(all);
    }

    /// Far enough from a body the camera belongs to what that goes about.
    fn leave_far_behind(&mut self, all: &[Thing]) {
        let up = match self.at {
            w if w == self.middle => {
                // Out here one is among the planets again.
                self.visits &= self.goal.distance < 1.0;
                return;
            }
            w => goes_about(w, all).unwrap_or(self.middle),
        };
        let away = (self.place_of(all, self.at) - self.place_of(all, up)).length();
        if self.goal.eye().length() > 0.35 * away {
            self.hand_over(up, all);
            self.visits = up != self.middle;
        }
    }

    // ------------------------------------------------------------ what is where

    /// The body under a pointer, or nearest to it within `reach` pixels.
    pub fn pick(&self, px: (f64, f64), size: (u32, u32), reach: f64, all: &[Thing]) -> Option<Who> {
        let view = self.view(size);
        let near = all.iter().filter_map(|t| {
            let p = view.place(t.r)?;
            // Of its outline, whatever its shape.
            let (along, miss, radius) = t.passes(view.eye, view.ray(px).normalize());
            let off = if miss < 1.0 && along > 0.0 {
                -1.0
            } else {
                let wide = view.pixels(t) * radius / t.radius;
                (p[0] - px.0).hypot(p[1] - px.1) - wide
            };
            (off < reach && !view.hidden(t, all)).then_some((off.max(0.0), t))
        });
        let near: Vec<_> = near.collect();
        let least = near.iter().map(|n| n.0).fold(f64::INFINITY, f64::min);
        // Of a planet and its moon in one dot, the planet.
        let same = near.iter().filter(|n| n.0 < least + 3.0);
        same.max_by(|a, b| a.1.radius.total_cmp(&b.1.radius))
            .map(|n| n.1.who)
    }
}

/// For Saturn with its light in the direction `day`: the way from there to where its ring looks
/// best, on the side of that light that a camera at `eye` from there is on.
fn over_the_ring(face: &Face, day: DVec3, eye: DVec3) -> Option<DVec3> {
    if face.world != World::Saturn {
        return None;
    }
    let north = ring_draw::axes(face)[2];
    let sun = day.normalize();
    let high = north.dot(sun);
    let to_sun = (sun - north * high).normalize_or(DVec3::X);
    let beside = north.cross(to_sun);
    let beside = beside * 1f64.copysign(beside.dot(eye));
    let along = to_sun * BESIDE_SUN.cos() + beside * BESIDE_SUN.sin();
    let up = north * 1f64.copysign(high);
    Some(along * OVER_RING.cos() + up * OVER_RING.sin())
}

/// `p`, or if that is too close to a body or in it, straight up from there.
fn outside(p: DVec3, all: &[Thing]) -> DVec3 {
    let mut p = p;
    for t in all {
        let d = p - t.r;
        let (far, least) = (d.length(), t.closest(d));
        if far < least {
            p = t.r + d.normalize_or(DVec3::Z) * least;
        }
    }
    p
}

/// A bend for the way from `p0` to `p1` that keeps clear of every body: up over
/// the planets' plane if that will do.
fn arc(at: impl Fn((f64, f64)) -> DVec3, way: &Way, all: &[Thing]) -> DVec3 {
    let (p0, p1) = (at((0.0, 1.0)), at((1.0, 0.0)));
    let line = (p0 - p1).normalize_or(DVec3::X);
    let up = (DVec3::Z - line * line.z).normalize_or(DVec3::X);
    let side = line.cross(up);
    let long = way.long;
    let clear = |arc: DVec3| {
        let mut least = f64::INFINITY;
        for k in 0..=120 {
            let share = k as f64 / 120.0;
            let left = way.left(way.time * share);
            let p = at((share, left)) + arc * (4.0 * left * (1.0 - left));
            for t in all {
                least = least.min((p - t.r).length() / t.closest(p - t.r));
            }
        }
        least
    };
    // At either end it may already be as close as can be.
    let want = 1.3f64
        .min(0.98 * clear_at(p0, all))
        .min(0.98 * clear_at(p1, all));
    let mut best = (0.0, DVec3::ZERO);
    for by in [
        up * 0.10,
        up * 0.22,
        side * 0.15,
        side * -0.15,
        up * 0.45,
        up * -0.25,
        side * 0.5,
        side * -0.5,
    ] {
        let far = clear(by * long);
        if far >= want {
            return by * long;
        }
        if far > best.0 {
            best = (far, by * long);
        }
    }
    best.1
}

/// The planet that a moon goes about. One that has left its planet goes about none.
pub fn goes_about(who: Who, all: &[Thing]) -> Option<Who> {
    match who {
        Who::Run(_) => {
            let t = find(all, who)?;
            let sun = find(all, Who::Sun).map_or(1.0, |s| s.gm);
            let place = |r: DVec3| Vec3::new(r.x, r.y, r.z);
            let run = || all.iter().filter(|p| matches!(p.who, Who::Run(_)));
            let rules = |p: &Thing| {
                let others = run().filter(|q| q.who != p.who);
                reach(sun, (p.gm, place(p.r)), others.map(|q| (q.gm, place(q.r))))
            };
            let holds = |p: &&Thing| {
                p.who != who
                    && !p.star
                    && p.gm > 5.0 * t.gm
                    && (p.r - t.r).length() < 0.6 * rules(p)
            };
            let least = run().filter(holds).min_by(|a, b| a.gm.total_cmp(&b.gm));
            least.filter(|_| !t.star).map(|p| p.who)
        }
        Who::Drawn(World::Moon) => Some(Who::Drawn(World::Earth)),
        Who::Moon(k) => {
            let of = SATELLITES[k as usize].of;
            let its = |t: &&Thing| t.face.is_some_and(|f| f.world == of && f.moon.is_none());
            all.iter().find(its).map(|t| t.who)
        }
        Who::Own(_) => all.iter().find(|t| ring_draw::has_ring(t)).map(|t| t.who),
        _ => None,
    }
}

fn clear_at(p: DVec3, all: &[Thing]) -> f64 {
    let far = |t: &Thing| (p - t.r).length() / t.closest(p - t.r);
    all.iter().map(far).fold(f64::INFINITY, f64::min)
}

#[cfg(test)]
#[path = "flight/tests.rs"]
mod tests;
