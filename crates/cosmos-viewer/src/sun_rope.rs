//! Eruptions of the grade "Extreme": where the rope of an eruption lies at a time, how
//! thick and how bright it is, what the ground below it does, and the ways of the pieces
//! that fall back. `shaders/cosmos-sun/src/rope.rs` draws threads along all that.
//!
//! Made up after films of the real ones (NASA's SDO at 304 A: 16 April 2012, 31 August
//! 2012, 7 June 2011): it lies there and swells, lets go, and climbs faster and faster
//! with both feet on the ground. Only the pieces follow a law: the Sun's pull.

use super::rhythm::{Curve, Event};
use super::*;

/// As in `shaders/cosmos-sun/src/rope.rs`.
pub(super) const AXIS: usize = 48;
pub(super) const FALLS: usize = 16;
/// Pieces that can fall back in one eruption.
pub(super) const PIECES: usize = 5000;

/// What becomes of an eruption.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// It tears off, high up, and leaves the Sun.
    Leaves,
    /// It climbs, stops, and all of it comes down again.
    Falls,
    /// A narrow spout that shoots up and sinks back.
    Jet,
}

/// Minutes that the ground glows where a piece has landed. The shaders have the number too.
const SPLASHES: f64 = 1.7;

/// What sets an eruption apart from all others: when it began, its own number, its kind.
pub(super) type Name = (f64, f64, Kind);

/// A flare, with a rope of cool gas that lifts off or without one. Or such a rope with hardly
/// any flare.
#[derive(Clone, Copy, Debug)]
pub struct Eruption {
    /// Where, and towards which side its feet are: unit vectors along the star's
    /// axes.
    pub at: DVec3,
    pub along: DVec3,
    /// The star's minute at which it begins.
    pub began: f64,
    /// Size, 1 for a large one.
    pub size: f64,
    /// Sets its pattern apart from others.
    pub own: f64,
    /// How much of it is seen: less while another one takes its place.
    pub share: f64,
    pub kind: Kind,
    /// Whether there is a rope.
    pub rope: bool,
    /// How its light goes up and down and how much of it there is, for one that the Sun
    /// makes by itself. Without: somebody asked for it, and it is over within an hour.
    pub listed: Option<Listed>,
}

/// What is known of a flare of the Sun's own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listed {
    pub curve: Curve,
    pub power: f64,
    pub group: usize,
    /// How much of its gas rains down in its loops, and for how many minutes.
    pub rain: (f64, f64),
}

/// Minutes that an eruption is seen, and until it takes off.
pub const LASTS: f64 = 56.0;
pub(super) const WAITS: f64 = 5.0;
/// Minutes in which the rope of one that comes by itself rises out of the haze before that,
/// and in which one that is asked for does.
const COMES: f64 = 20.0;
const COMES_SOON: f64 = 1.6;
/// Mm a minute, slowly at first: 20 km/s, and then 450 km/s, as they have on
/// average.
const SLOW: f64 = 1.2;
const FAST: f64 = 27.0;
/// Minutes in which it comes to its speed.
const TURN: f64 = 1.7;

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

impl Eruption {
    pub fn new(at: DVec3, along: DVec3, began: f64, size: f64) -> Self {
        let at = at.normalize();
        let along = (along - at * along.dot(at)).normalize_or(at.any_orthonormal_vector());
        let own = f64::from(shape::hash((began * 7.0) as i32, 5, 3)) * 20.0;
        Self {
            at,
            along,
            began,
            size,
            own,
            share: 1.0,
            kind: Kind::Leaves,
            rope: true,
            listed: None,
        }
    }

    /// One of the Sun's own.
    pub fn listed(e: &Event) -> Self {
        Self {
            at: e.at,
            along: e.along,
            // Its light goes up when the rope lets go.
            began: e.start - (WAITS - 1.0),
            size: e.size(),
            own: e.own,
            share: 1.0,
            kind: e.erupts.unwrap_or(Kind::Leaves),
            rope: e.erupts.is_some(),
            listed: Some(Listed {
                curve: e.curve,
                power: e.power(),
                group: e.group,
                rain: e.rain(),
            }),
        }
    }

    pub(super) fn name(&self) -> Name {
        (self.began, self.own, self.kind)
    }

    /// The kind that its own number gives it: half of them tear off, and of the others most
    /// climb and fall back whole. Made up, but all three are common on the Sun.
    pub fn any_kind(self) -> Self {
        let kind = match self.draw(19) {
            x if x < 0.5 => Kind::Leaves,
            x if x < 0.8 => Kind::Falls,
            _ => Kind::Jet,
        };
        self.of_kind(kind)
    }

    /// The same, but of another kind.
    pub fn of_kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }

    /// Over a group of spots, along the line where its field turns over.
    pub fn over(star: &Star, group: usize, began: f64, size: f64) -> Self {
        let own = || star.spots.iter().filter(|s| s.group == group);
        let pair: Vec<DVec3> = own().take(2).map(|s| s.at).collect();
        let up = (pair[0] + pair[1]).normalize();
        Self::new(up, up.cross(pair[0] - pair[1]), began, size)
    }

    /// Whether its rope is there, or what is left of it.
    pub fn seen(&self, minutes: f64) -> bool {
        let first = COMES_SOON - self.comes_in();
        self.rope && (first..LASTS).contains(&(minutes - self.began))
    }

    fn comes_in(&self) -> f64 {
        match self.listed {
            Some(_) => COMES,
            None => COMES_SOON,
        }
    }

    /// Minutes since its light began to rise.
    pub fn flares_since(&self, since: f64) -> f64 {
        since - (WAITS - 1.0)
    }

    /// A number from 0 to 1 that is its own.
    fn draw(&self, k: i32) -> f64 {
        f64::from(shape::hash((self.own * 1000.0) as i32, k, 211))
    }

    /// Half the way between its feet, in Mm on the Sun.
    pub(super) fn half(&self) -> f64 {
        self.size
            * match self.kind {
                Kind::Jet => 7.0,
                _ => mix(38.0, 58.0, self.draw(1)),
            }
    }

    /// How high its top is after so many minutes, in Mm on the Sun.
    pub fn top(&self, since: f64) -> f64 {
        let grows = |t: f64| TURN * (1.0 + ((t - WAITS) / TURN).exp()).ln();
        let climbed = grows(since) - grows(0.0);
        let first = 20.0 + SLOW * since;
        self.size
            * match self.kind {
                Kind::Leaves => first + (FAST - SLOW) * climbed,
                // As a stone that is thrown, but slower down than up.
                Kind::Falls | Kind::Jet => {
                    let (most, time) = match self.kind {
                        Kind::Jet => (mix(90.0, 170.0, self.draw(2)), 9.0),
                        _ => (mix(110.0, 170.0, self.draw(2)), 13.0),
                    };
                    let x = climbed / time;
                    let down = if x < 1.0 { 1.0 } else { 0.55 };
                    let y = 1.0 - (down * (x - 1.0)).powi(2);
                    // It comes to rest on the ground and does not go through it.
                    let y = 0.5 * (y + (y * y + 0.004).sqrt());
                    20.0 * (1.0 - ease(1.0, 2.6, x)) + 4.0 + most * y
                }
            }
    }

    /// How fast that rises, in km a second on the Sun.
    pub fn climbs(&self, since: f64) -> f64 {
        (self.top(since + 0.05) - self.top(since - 0.05)) / 0.1 * 1000.0 / 60.0
    }

    /// How bright the two ribbons and the loops between them are: up in two minutes as it
    /// lets go, and down again in the course of an hour.
    pub(super) fn strong(&self, since: f64) -> f64 {
        let t = self.flares_since(since);
        if let Some(l) = self.listed {
            return self.share * l.power * l.curve.at(t);
        }
        let most = match self.kind {
            Kind::Leaves => 1.0,
            Kind::Falls => 0.75,
            Kind::Jet => 0.55,
        };
        let falls =
            0.72 * (-(t - 3.0).max(0.0) / 5.0).exp() + 0.28 * (-(t - 3.0).max(0.0) / 28.0).exp();
        most * self.share
            * self.size.min(1.2)
            * ease(0.0, 2.4, t)
            * falls
            * (1.0 - ease(LASTS - 12.0, LASTS, since))
    }

    /// How bright the loops between the ribbons get. How each of them goes up and down again
    /// the shader works out.
    fn arcade(&self, since: f64) -> f64 {
        let (most, over) = match self.listed {
            Some(l) => (l.power, 1.0),
            None => {
                let most = match self.kind {
                    Kind::Leaves => 1.0,
                    Kind::Falls => 0.75,
                    Kind::Jet => 0.55,
                };
                let over = 1.0 - ease(LASTS - 12.0, LASTS, since);
                (most * self.size.min(1.2), over)
            }
        };
        // So bright that the single loops are still to be told apart.
        0.48 * self.share * over * most.powf(0.7)
    }

    /// How far apart the ribbons end up, in Mm from the line between them, and the minutes
    /// in which they get halfway there. They start with 10 to 50 km/s and slow down.
    pub(super) fn spreads(&self) -> (f64, f64) {
        let far = match (self.kind, self.rope) {
            (Kind::Jet, true) => 7.0,
            (_, true) => 34.0,
            // Held down by the field above it.
            _ => 20.0,
        };
        let halfway = self.listed.map_or(13.0, |l| 1.2 * l.curve.rise.max(5.0));
        (self.size * far, halfway)
    }

    /// How far the ribbons are from the line between them, in Mm: they run apart fast at
    /// first and slower later.
    pub(super) fn apart(&self, since: f64) -> f64 {
        let (far, halfway) = self.spreads();
        let x = self.flares_since(since).max(0.0) / halfway;
        far * (0.09 + x / (1.0 + x))
    }

    /// How much it announces itself: small places along the line where the field turns over
    /// light up, more and more of them in the last half hour.
    fn gathers(&self, since: f64) -> f64 {
        let t = self.flares_since(since);
        self.listed.map_or(0.0, |l| {
            let comes = 0.3 * ease(-42.0, -22.0, t) + 0.7 * ease(-24.0, -2.0, t);
            0.9 * l.power * comes * (1.0 - ease(2.0, 9.0, t))
        })
    }

    /// How much darker the ground around it is afterwards.
    fn dims(&self, since: f64) -> f64 {
        let t = self.flares_since(since);
        let most = match (self.rope, self.kind) {
            (true, Kind::Leaves) => 0.42,
            (true, _) => 0.20,
            _ => 0.15,
        };
        let power = self.listed.map_or(1.0, |l| l.power.min(1.0));
        let over = match self.listed {
            Some(_) => 1.0 - ease(70.0, 260.0, t),
            None => 1.0 - ease(LASTS - 20.0, LASTS, since),
        };
        most * power * self.share * ease(1.0, 25.0, t) * over
    }

    /// How much there is to see of it, to choose the most of many.
    pub(super) fn weight(&self, minutes: f64) -> f64 {
        let since = minutes - self.began;
        let t = self.flares_since(since);
        let long = self.listed.map_or(LASTS, |l| l.curve.lasts() + 60.0);
        let loops = self.arcade(since) * ease(0.0, 3.0, t) * (1.0 - ease(0.5 * long, long, t));
        let rope = if self.seen(minutes) { 1.0 } else { 0.0 };
        self.strong(since) + 0.5 * loops + self.gathers(since) + self.dims(since) + rope
    }

    /// Minutes after which nothing is left of it, if it is a small one.
    pub(super) fn is_over(&self) -> Option<f64> {
        let small = self.listed.filter(|l| l.power < 0.6);
        small.map(|l| l.curve.lasts() + 60.0)
    }

    /// What it does to a bundle of loops of a length in Mm that is `far` Mm away from it: how
    /// bright it lights it up, how much brighter or darker the bundle is for hours after it,
    /// and how much rains down in it. `own`: two numbers of the bundle.
    pub(super) fn lights_up(
        &self,
        minutes: f64,
        far: f64,
        long: f64,
        own: [f64; 2],
    ) -> (f64, f64, f64) {
        let t = self.flares_since(minutes - self.began);
        let reach = 14.0 + 62.0 * self.size;
        let near = (-(far / reach).powi(2)).exp();
        if near < 1e-3 {
            return (0.0, 1.0, 0.0);
        }
        let power = self.listed.map_or(0.9, |l| l.power) * self.share;
        // The short ones first, and in the same order they cool again.
        let (lag, up, slow) = (1.0 + 0.10 * long, 3.0 + 0.03 * long, 7.0 + 0.10 * long);
        let after = t - lag - up;
        let glows = ease(lag, lag + up, t) * (-after.max(0.0) / slow).exp();
        let most = power * near * (-long / 200.0).exp() * (0.15 + 1.5 * own[0] * own[0]);
        // The field is another one than before: some go dark and others come up.
        // After a small one not for long.
        let end = self.is_over().unwrap_or(400.0);
        let other = near * power.min(1.0) * ease(0.0, 30.0, t) * (1.0 - ease(0.5 * end, end, t));
        let other = 1.0 + other * (0.25 + 1.7 * own[1] * own[1] - 1.0);
        // Before it all of them swell a little.
        let swells = 0.30 * power * near * ease(-40.0, 0.0, t) * (1.0 - ease(4.0, 30.0, t));
        let (rain, lasts) = self.listed.map_or((0.8, 40.0), |l| l.rain);
        let rain = rain * near * ease(0.0, 0.6 * slow, after) * (1.0 - ease(lasts, 1.6 * lasts, t));
        (most * glows, other * (1.0 + swells), rain)
    }

    /// How far it has pulled the high loops over a place open.
    pub(super) fn opens(&self, minutes: f64, to: DVec3) -> f64 {
        if !self.seen(minutes) || self.kind != Kind::Leaves {
            return 0.0;
        }
        let since = minutes - self.began;
        let near = ease(
            1.0 - 0.045 * self.size,
            1.0 - 0.025 * self.size,
            self.at.dot(to),
        );
        self.share * near * ease(3.5, 8.0, since) * (1.0 - ease(44.0, 54.0, since))
    }

    /// How much of the light that one looks at it adds, for the camera: it takes a moment
    /// to get used to a flash.
    pub(super) fn dazzles(&self, since: f64) -> f64 {
        self.strong(since - 0.35)
    }

    /// The middle of the rope: for each of [`AXIS`] points the place in Mm along the
    /// star's axes and how thick the rope is, a way across it and how bright it is, and
    /// the other way across and how dense.
    pub(super) fn axis(&self, star: &Star, since: f64) -> Vec<[f32; 4]> {
        let (r, scale) = (star.radius, star.scale);
        let (top, half) = (self.top(since), self.half());
        let (up, along) = (self.at, self.along);
        let side = up.cross(along);
        let jet = self.kind == Kind::Jet;
        let at_first = 20.0 * self.size;
        let grown = (top / at_first).max(1.0);
        let sign = |k: i32| if self.draw(k) < 0.5 { -1.0 } else { 1.0 };
        // It opens like a bulb, bends to a side, and turns around itself.
        let bulb = if jet {
            0.0
        } else {
            mix(0.35, 0.75, self.draw(3)) * (top / half - 1.0).max(0.0).powf(0.85)
        };
        let lean = sign(4) * mix(0.05, 0.55, self.draw(5)) * ease(20.0, 160.0, top);
        let aside = sign(6) * mix(0.0, 0.35, self.draw(7)) * ease(20.0, 200.0, top);
        let writhe = sign(8) * mix(0.2, 0.95, self.draw(9)) * ease(30.0, 420.0, top);
        let uneven = sign(10) * mix(0.1, 0.4, self.draw(11));
        let kink = sign(14) * mix(0.04, 0.17, self.draw(15)) * top * ease(30.0, 240.0, top);
        let kinks = mix(0.8, 1.9, self.draw(16));
        let one_side = sign(17) * mix(0.15, 0.6, self.draw(18));
        // Its bends only grow with it. They were another one every half hour, and it waved.
        let wave = |s: f64, k: i32| {
            let p = Vec3::new(2.6 * s as f32, 0.45 + k as f32 * 3.7, self.own as f32 * 5.0);
            f64::from(shape::noise(p, k))
        };
        // As long as it lies low it winds along the ground.
        let lies = 1.0 - ease(26.0 * self.size, 90.0 * self.size, top);
        let low = 7.0 * self.size * lies;
        let winds = |s: f64| {
            let at = |f: f64, k: f64| Vec3::new((f * s) as f32, k as f32, self.own as f32 * 3.0);
            f64::from(shape::noise(at(2.1, 0.3), 3))
                + 0.6 * f64::from(shape::noise(at(5.3, 7.7), 3))
        };
        let place = |s: f64| {
            let (sn, cs) = (std::f64::consts::PI * s).sin_cos();
            let sn = sn.max(0.0);
            let z = top * sn;
            let x = -(half + bulb * half * sn * sn) * cs;
            let part = z / top.max(1.0);
            let bend = 0.13 * top * sn;
            let (tn, tc) = (writhe * part).sin_cos();
            let x = x + aside * z + bend * wave(s, 0);
            let y = lean * z + bend * wave(s, 1) + low * 1.6 * winds(s) * sn.sqrt();
            let z = z + 0.6 * bend * wave(s, 2);
            // The whole of it kinks, as a cord that is wound too tight.
            let (kn, kc) = (std::f64::consts::TAU * kinks * s + self.own).sin_cos();
            let (y, z) = (y + kink * sn * kc, z + 0.7 * kink * sn * kn);
            let g = up * r + (along * (x * tc - y * tn) + side * (x * tn + y * tc)) * scale;
            // Its feet are under the ground.
            let deep = 5.0 * (1.0 - sn).powi(10);
            g * ((r + (z - deep) * scale) / g.length())
        };
        let thick = self.size * if jet { 2.6 } else { 5.0 }
            + if jet { 0.030 } else { 0.105 } * (top - at_first).max(0.0);
        // A thin line on the ground until it lets go, with ends that run out.
        let thick = thick.min(75.0) * (1.0 - 0.35 * lies);
        // Hot while it takes off, from below; later only embers are left.
        let hot =
            ease(WAITS - 2.0, WAITS + 1.5, since) * (-(since - WAITS - 4.0).max(0.0) / 9.0).exp();
        let comes = ease(COMES_SOON - self.comes_in(), COMES_SOON, since)
            * self.share
            * (1.0 - ease(LASTS - 16.0, LASTS - 1.0, since));
        let falls_back = match self.kind {
            Kind::Leaves => 1.0,
            _ => 1.0 - ease(24.0, 40.0, since),
        };
        // It thins out as it grows.
        let thin = (1.0 / grown).powf(0.40);
        let mut out = Vec::with_capacity(3 * AXIS);
        let mut across = side;
        for i in 0..AXIS {
            let s = i as f64 / (AXIS - 1) as f64;
            let p = place(s);
            let on = (place((s + 0.01).min(1.0)) - place((s - 0.01).max(0.0))).normalize();
            // Turned as little as can be from the point before.
            across = (across - on * across.dot(on)).normalize_or(on.any_orthonormal_vector());
            let other = on.cross(across);
            let sn = (std::f64::consts::PI * s).sin().max(0.0);
            let z = (p.length() - r) / scale;
            let wide = 0.12 + 0.88 * (z / top.max(1.0)).clamp(0.0, 1.0).powf(1.15);
            // The legs get thinner as they empty.
            let wide = wide * mix(1.0, 0.45, ease(12.0, 40.0, since) * (1.0 - sn));
            let wide = wide * (1.0 + uneven * (2.0 * s - 1.0));
            let low = (-z.max(0.0) / (16.0 + 0.20 * top)).exp();
            let left = 1.0 + one_side * (2.0 * s - 1.0);
            let glow = comes * falls_back * left * thin * (0.26 + hot * (0.60 + 1.7 * low));
            let dense = comes * falls_back * left * (1.0 / grown).powf(0.55);
            let dense = dense
                * mix(
                    1.0,
                    sn * (0.75 + 0.5 * winds(3.0 * s)).clamp(0.2, 1.0),
                    lies,
                );
            let row = |v: DVec3, w: f64| v.as_vec3().extend(w as f32).to_array();
            out.push(row(p, thick * wide * scale));
            out.push(row(across, glow));
            out.push(row(other, dense));
        }
        out
    }

    /// The ways of the pieces that fall back, [`FALLS`] places each: thrown off by the rope
    /// as it climbs, and from then on only pulled, by the star's own mass. The fourth
    /// numbers of the first places are the size in Mm, the light, and from when to when
    /// it falls.
    pub(super) fn pieces(&self, star: &Star) -> Vec<[f32; 4]> {
        // The pull at the Sun's surface, 274 m/s2, in Mm a minute squared.
        const PULL: f64 = 0.986;
        let (r, scale) = (star.radius, star.scale);
        let mut out = vec![[0.0f32; 4]; PIECES * FALLS];
        // The rope at a few moments; pieces come off between them.
        let (from, to) = (
            WAITS + 1.5,
            if self.kind == Kind::Leaves {
                22.0
            } else {
                26.0
            },
        );
        let moments = 24;
        let when = |k: usize| mix(from, to, k as f64 / (moments - 1) as f64);
        let ropes: Vec<_> = (0..moments).map(|k| self.axis(star, when(k))).collect();
        let soon: Vec<_> = (0..moments)
            .map(|k| self.axis(star, when(k) + 0.1))
            .collect();
        let v3 = |a: &[f32; 4]| DVec3::new(a[0] as f64, a[1] as f64, a[2] as f64);
        for (i, way) in out.as_chunks_mut::<FALLS>().0.iter_mut().enumerate() {
            // They come off in streams of some twenty-six, one after the other.
            let cloud = (i / 26) as i32;
            let own = |k: i32| f64::from(shape::hash(i as i32, k, (self.own * 100.0) as i32 + 17));
            let of = |k: i32| f64::from(shape::hash(cloud, k, (self.own * 100.0) as i32 + 19));
            let k = ((of(1).powf(1.3) * moments as f64) as usize).min(moments - 1);
            let start = when(k) + 2.2 * own(2);
            let s = (0.10 + 0.80 * of(3) + 0.05 * (own(3) - 0.5)).clamp(0.05, 0.95);
            let at = (s * (AXIS - 1) as f64).round() as usize;
            let (p, q) = (&ropes[k][3 * at..], &soon[k][3 * at..]);
            let thick = p[0][3] as f64;
            let a = (of(4) + 0.12 * own(4)) * std::f64::consts::TAU;
            let b = thick * (of(5).sqrt() + 0.12 * own(5));
            let mut p0 = v3(&p[0]) + (v3(&p[1]) * a.cos() + v3(&p[2]) * a.sin()) * b;
            let speed = (v3(&q[0]) - v3(&p[0])) / 0.1;
            let any = DVec3::new(own(6) - 0.5, own(7) - 0.5, own(8) - 0.5);
            let some = DVec3::new(of(6) - 0.5, of(7) - 0.5, of(8) - 0.5);
            let mut v = speed * (0.15 + 0.75 * of(9)) + any * (1.3 * scale) + some * (17.0 * scale);
            p0 *= (r + 1.0).max(p0.length()) / p0.length();
            // Until it lands or nobody looks any more.
            let pull = |p: DVec3| -p * (PULL * scale * r * r / p.length().powi(3));
            let dt = 0.25;
            let mut path = vec![p0];
            let mut p = p0;
            while path.len() < 300 && start + path.len() as f64 * dt < LASTS - SPLASHES {
                v += pull(p) * (0.5 * dt);
                p += v * dt;
                v += pull(p) * (0.5 * dt);
                path.push(p);
                if p.length() < r {
                    break;
                }
            }
            let n = path.len() - 1;
            let mut long = n as f64;
            if n > 0 && path[n].length() < r {
                // Where it goes through the ground.
                let (a, b) = (path[n - 1].length() - r, path[n].length() - r);
                long = (n - 1) as f64 + a / (a - b).max(1e-9);
            }
            let end = start + long * dt;
            let landed = path[n].length() < r;
            for (j, out) in way.iter_mut().enumerate() {
                let f = long * j as f64 / (FALLS - 1) as f64;
                let k = (f as usize).min(n.saturating_sub(1));
                let p = path[k].lerp(path[(k + 1).min(n)], f - k as f64);
                *out = p.as_vec3().extend(0.0).to_array();
            }
            let size = mix(0.35, 2.3, own(10).powi(2)) * mix(0.5, 1.3, of(10)) * self.size.sqrt();
            way[0][3] = size as f32;
            way[1][3] = mix(0.25, 1.0, own(11).powi(2)) as f32;
            way[2][3] = start as f32;
            // Those that do not come down in time are not shown at all.
            way[3][3] = if landed { end } else { -1.0 } as f32;
        }
        out
    }

    /// The rows of it in the uniform `Extra` of the shaders.
    pub(super) fn rows(&self, star: &Star, since: f64) -> [[f32; 4]; 7] {
        let v = |v: DVec3, w: f64| v.as_vec3().extend(w as f32).to_array();
        let t = since - WAITS;
        // A wave of some 700 km/s, faint after a quarter of the star.
        let far = 42.0 * t.max(0.0);
        let wave = match (self.rope, self.kind) {
            (false, _) => 0.0,
            (_, Kind::Leaves) => self.size.min(1.0),
            _ => 0.5 * self.size.min(1.0),
        };
        let wave = 1.5 * wave * self.share * ease(0.0, 1.0, t) * (-(t.max(0.0)) / 11.0).exp();
        let streams = (-(since - WAITS).max(0.0) / 26.0).exp();
        let turns = mix(1.3, 2.4, self.draw(13)) * mix(1.0, 0.35, ease(WAITS, 26.0, since));
        let tears = match self.kind {
            Kind::Leaves => self.share,
            _ => -self.share,
        };
        let tears = if self.rope { tears } else { 0.0 };
        let (spreads, halfway) = self.spreads();
        let rain = self.listed.map_or(0.6, |l| l.rain.0);
        [
            v(self.at * star.radius, since),
            v(self.along, self.top(since)),
            v(self.at, self.half()),
            v(
                DVec3::new(turns, self.apart(since), self.strong(since)),
                self.own,
            ),
            v(DVec3::new(far, wave, streams), tears),
            v(
                DVec3::new(self.arcade(since), self.flares_since(since), spreads),
                halfway,
            ),
            v(DVec3::new(self.dims(since), self.gathers(since), rain), 1.0),
        ]
    }

    /// Lights that it is to its surroundings: along the line below it, and the rope.
    pub(super) fn lights(&self, star: &Star, since: f64) -> [Vec4; 3] {
        let strong = self.strong(since);
        let r = star.radius;
        let (up, along) = (self.at, self.along);
        let half = self.half() * star.scale;
        let at = |x: f64, high: f64, w: f64| {
            let g = (up * r + along * (x * half)).normalize() * (r + high * star.scale);
            g.as_vec3().extend(w as f32)
        };
        let high = 0.6 * self.apart(since) + 6.0;
        let size = self.size.min(1.0);
        let rope = if self.rope { 14.0 * strong } else { 0.0 };
        let top = self.top(since).max(1.0);
        [
            at(-0.45, high, 22.0 * strong * size),
            at(0.45, high, 22.0 * strong * size),
            at(0.0, 0.7 * top, rope * (20.0 / (20.0 + top))),
        ]
    }
}
