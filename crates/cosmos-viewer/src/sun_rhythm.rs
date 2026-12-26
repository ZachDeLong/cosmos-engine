//! The rhythm of the Sun: which flares and eruptions there are, over which spots, how
//! large, and how the light of each goes up and down (research/notes/sun-rhythm.md).
//!
//! All of it is a function of the star, its seed and the minute, so going back in time, a
//! film and a saved place show the same Sun. How often, how large and how long is as
//! measured. Which group flares and when is made up.

use super::extreme::Kind;
use super::*;

/// Flares of class C or more in a day, on the side that one sees, by how active the Sun is.
/// The satellites counted 0.08 in 2009 and 8.8 in 2023. For 5 to 11 August 2024 it is the
/// 4.6 a day of class M or more that this follows: the lists have 12 of class C or more, but
/// in so bright a light the small ones are not seen, and by the law of sizes there are 50.
pub const A_DAY: [f64; 3] = [0.08, 10.0, 50.0];

/// Watts a square metre of X-rays at the Earth: the smallest and the largest flare here, and
/// a class C1.
const LEAST: f64 = 2e-7;
const MOST: f64 = 4e-4;
pub const C1: f64 = 1e-6;
/// So many times fewer flares are ten times as large, as a power of ten: measured are 1.05
/// from C2 on and 1.12 from M1 on.
const POWER: f64 = 1.05;
/// Minutes that are drawn together.
const CELL: f64 = 30.0;
/// Minutes before a moment from which a flare still matters to its surroundings, and before
/// a flare in which it announces itself.
pub const PAST: f64 = 420.0;
pub const AHEAD: f64 = 45.0;

/// Minutes in which at most two ropes begin: each is seen for less than that.
const ROOM: f64 = 76.0;

/// How the light of a flare goes up and down, in minutes from its start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    /// To the peak, and from there to half of it.
    pub rise: f64,
    pub half: f64,
}

impl Curve {
    /// For one that somebody asks for: as of class M.
    pub const ASKED: Curve = Curve {
        rise: 5.0,
        half: 9.0,
    };

    /// Until next to nothing is left.
    pub fn lasts(&self) -> f64 {
        (self.rise + 10.0 * self.half).clamp(20.0, 260.0)
    }

    /// The light at `t`, 1 at the peak: steep up, half after [`Curve::half`], a fifth after
    /// two and a half times that, and slowly out.
    pub fn at(&self, t: f64) -> f64 {
        if t <= 0.0 {
            return 0.0;
        }
        let up = ease(0.0, self.rise, t).powf(0.85);
        let x = (t - self.rise).max(0.0) / self.half;
        let down = 0.75 * (-1.35 * x).exp2() + 0.25 * (-0.35 * x).exp2();
        let long = self.lasts();
        up * down * (1.0 - ease(0.7 * long, long, t))
    }
}

/// A flare, an eruption, or both.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    /// The group of spots, the place and the way of the line where its field turns over.
    pub group: usize,
    pub at: DVec3,
    pub along: DVec3,
    /// The minute at which its light begins to rise.
    pub start: f64,
    pub curve: Curve,
    /// X-rays at the peak in watts a square metre. An eruption without a flare has the size
    /// of one that would have come with such a flare.
    pub class: f64,
    pub flares: bool,
    pub erupts: Option<Kind>,
    /// A number from 0 to 20 that is its own.
    pub own: f64,
}

impl Event {
    /// As the satellites' lists have it: C2.3, M1.0.
    #[allow(dead_code)] // For lists.
    pub fn name(&self) -> String {
        if !self.flares {
            return "none".into();
        }
        class_name(self.class)
    }

    /// How bright its ribbons and loops are, 1 for a large one of class X: the light of the
    /// region goes up by half in a C2, to 3.5 times in an M7 and to 4 times in an X2.
    pub fn power(&self) -> f64 {
        match self.flares {
            true => by_class(self.class, [0.28, 0.42, 0.80, 1.10]),
            false => 0.20,
        }
    }

    /// How large it is, 1 for a large one.
    pub fn size(&self) -> f64 {
        match self.flares {
            true => by_class(self.class, [0.20, 0.36, 0.74, 1.08]),
            false => by_class(self.class, [0.6, 0.75, 0.95, 1.05]),
        }
    }

    /// How much gas rains down in its loops, and until how many minutes after its start.
    /// Rain was seen after 26% of flares of class C, 72% of M and 95% of X, for 15, 74 and
    /// 171 minutes.
    pub fn rain(&self) -> (f64, f64) {
        let some = by_class(self.class, [0.1, 0.26, 0.72, 0.95]);
        let much = ease(some, some - 0.2, self.own / 20.0);
        let lasts = by_class(self.class, [10.0, 15.0, 74.0, 171.0]);
        let much = if self.flares { much } else { 0.3 };
        (much, 2.0 * self.curve.rise + lasts)
    }
}

pub fn class_name(watts: f64) -> String {
    let (letter, one) = match watts {
        x if x >= 9.95e-5 => ("X", 1e-4),
        x if x >= 9.95e-6 => ("M", 1e-5),
        x if x >= 9.95e-7 => ("C", 1e-6),
        _ => ("B", 1e-7),
    };
    format!("{letter}{:.1}", watts / one)
}

fn ease(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A number with a bell curve's spread around nothing, from two even ones.
fn bell(a: f64, b: f64) -> f64 {
    (-2.0 * a.max(1e-7).ln()).sqrt() * (std::f64::consts::TAU * b).cos()
}

/// Something between the values for B5, C, M and X.
fn by_class(class: f64, of: [f64; 4]) -> f64 {
    let at = [5e-7f64, 3e-6, 2.2e-5, 2e-4].map(f64::ln);
    let x = class.ln().clamp(at[0], at[3]);
    let k = (0..2).find(|&k| x < at[k + 1]).unwrap_or(2);
    of[k] + (of[k + 1] - of[k]) * (x - at[k]) / (at[k + 1] - at[k])
}

/// A group of spots, as a source of flares.
#[derive(Clone, Copy, Debug)]
struct Source {
    at: DVec3,
    along: DVec3,
    /// How far the spots of the two signs are from each other, in Mm.
    apart: f64,
    /// Flares a minute, all sizes, on average.
    rate: f64,
    seed: i32,
}

fn sources(star: &Star) -> Vec<Source> {
    let groups = star.spots.last().map_or(0, |s| s.group + 1);
    let mut all: Vec<Source> = (0..groups)
        .map(|g| {
            let mut own = star.spots.iter().filter(|s| s.group == g);
            let (a, b) = (own.next().expect("a spot"), own.next().expect("two"));
            let at = (a.at + b.at).normalize();
            let seed = star.seed * 613 + g as i32 * 7 + 1;
            let draw = |k: i32| f64::from(shape::hash(seed, k, 401));
            // A tenth of the groups make more than half of the flares.
            let lively = (0.9 * bell(draw(0), draw(1))).clamp(-1.6, 1.8).exp();
            Source {
                at,
                along: at.cross(a.at - b.at).normalize(),
                apart: a.at.distance(b.at) / star.scale,
                rate: a.umbra * a.umbra * lively,
                seed,
            }
        })
        .collect();
    // So many on the side that one sees, and the other side goes with it.
    let face = place(FACE, 0.0);
    let seen = all.iter().filter(|s| s.at.dot(face) > 0.0);
    let sum: f64 = seen.map(|s| s.rate).sum();
    let all_sizes = star.a_day / 1440.0 * (C1 / LEAST).powf(POWER);
    let k = if sum > 0.0 { all_sizes / sum } else { 0.0 };
    all.iter_mut().for_each(|s| s.rate *= k);
    all
}

/// How busy a group is at a minute, 1 on average: it changes over hours, and that is what
/// makes the flares come in crowds.
fn busy(seed: i32, minutes: f64) -> f64 {
    (0.80 * wander(seed, minutes, 375.0) - 0.24).exp()
}

/// The number of a stretch of time, for [`shape::hash`]. It comes again after a hundred
/// thousand years.
pub fn stretch(k: f64) -> i32 {
    k as i64 as i32
}

/// Something that goes up and down around nothing without a rule, another way every `every`
/// minutes, and never the same way twice. The surface of the star starts over after [`AGE`]
/// because the card counts its minutes in short numbers; what is worked out here need not.
pub fn wander(seed: i32, minutes: f64, every: f64) -> f64 {
    let x = minutes / every;
    let at = |k: f64| {
        let own = |j: i32| f64::from(shape::hash(stretch(k), j, seed.wrapping_add(907)));
        bell(own(1), own(2)).clamp(-2.5, 2.5)
    };
    let k = x.floor();
    at(k) + (at(k + 1.0) - at(k)) * ease(0.0, 1.0, x - k)
}

/// How busy the group is that a place belongs to, for the loops there.
pub fn busy_group(star: &Star, group: usize, minutes: f64) -> f64 {
    busy(star.seed * 613 + group as i32 * 7 + 1, minutes)
}

/// All that begins from minute `from` until `to`, in order.
pub fn list(star: &Star, from: f64, to: f64) -> Vec<Event> {
    let mut out = Vec::new();
    if !star.flares || star.a_day <= 0.0 {
        return out;
    }
    let sources = sources(star);
    // More on both sides: whether there is room for a rope depends on the others.
    let cells = [from - ROOM, to + ROOM].map(|m| (m / CELL).floor() as i64);
    for cell in cells[0]..=cells[1] {
        let k = stretch(cell as f64);
        for (group, s) in sources.iter().enumerate() {
            let begins = cell as f64 * CELL;
            let many = s.rate * CELL * busy(s.seed, begins + 0.5 * CELL);
            let draw = |j: i32| f64::from(shape::hash(k, j, s.seed + 701));
            // As many as come by chance (Knuth).
            let (least, mut left, mut n) = ((-many).exp(), draw(0), 0);
            while left > least && n < 12 {
                n += 1;
                left *= draw(n);
            }
            for i in 0..n {
                out.push(one(star, group, s, begins, &|j| draw(100 + 40 * i + j)));
            }
            // Clouds that lift off by themselves, without a flare.
            if draw(20) < quiet_ones(star, s) * CELL * busy(s.seed + 9, begins) {
                out.push(cloud(star, group, s, begins, &|j| draw(60 + j)));
            }
        }
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    // There can be two ropes at a time: of three the least has none.
    let much = |e: &Event| e.class * if e.flares { 1.0 } else { 0.1 };
    let ropes = out.iter().filter(|e| e.erupts.is_some());
    let ropes: Vec<(f64, f64)> = ropes.map(|e| (e.start, much(e))).collect();
    for e in out.iter_mut().filter(|e| e.erupts.is_some()) {
        let more = |r: &&(f64, f64)| (e.start - r.0).abs() < ROOM && r.1 > much(e);
        if ropes.iter().filter(more).count() >= 2 {
            e.erupts = None;
        }
    }
    out.retain(|e| (from..to).contains(&e.start) && (e.flares || e.erupts.is_some()));
    out
}

/// Eruptions a minute without a flare: two a day on the side that one sees in a year like
/// 2023, and one in three days in one like 2009.
fn quiet_ones(star: &Star, s: &Source) -> f64 {
    let a_day = 2.0 * (star.a_day / 10.0).powf(0.4);
    let share = s.rate / (star.a_day / 1440.0 * (C1 / LEAST).powf(POWER));
    a_day / 1440.0 * share
}

/// Whether a flare throws gas off. Of those in the lists 13 to 20% of class C do, 50 to 71%
/// of class M and 80 to 100% of class X. The lists miss many small ones, so of all of class C
/// it is fewer.
fn throws(class: f64) -> f64 {
    let x = (class / 1e-5).log10();
    1.0 / (1.0 + (0.2 - if x < 0.0 { 3.0 } else { 2.4 } * x).exp())
}

fn one(star: &Star, group: usize, s: &Source, begins: f64, draw: &dyn Fn(i32) -> f64) -> Event {
    // The power law from the smallest to the largest.
    let most = 1.0 - (LEAST / MOST).powf(POWER);
    let class = LEAST * (1.0 - draw(1) * most).powf(-1.0 / POWER);
    let spread = |k: i32| (0.62 * bell(draw(k), draw(k + 1))).clamp(-1.0, 1.5).exp();
    let curve = Curve {
        rise: (by_class(class, [5.0, 6.0, 11.0, 16.0]) * spread(2)).clamp(2.5, 60.0),
        half: (by_class(class, [5.0, 6.0, 8.0, 10.0]) * spread(4)).clamp(3.0, 40.0),
    };
    let erupts = if draw(6) < throws(class) {
        Some(Kind::Leaves)
    } else {
        // Some climb and fall back, some are only a spout.
        match draw(7) {
            x if class > 3e-6 && x < 0.22 => Some(Kind::Falls),
            x if class > 8e-7 && x > 0.93 => Some(Kind::Jet),
            _ => None,
        }
    };
    // Small ones are anywhere along the line where the field turns over, large ones over
    // the middle of it.
    let far = s.apart * (1.0 - by_class(class, [0.0, 0.25, 0.75, 1.0]));
    let across = s.at.cross(s.along);
    let off = s.along * ((draw(8) - 0.5) * 1.1 * far) + across * ((draw(9) - 0.5) * 0.8 * far);
    let at = (s.at * star.radius + off * star.scale).normalize();
    let turn = (draw(10) - 0.5) * (1.6 - by_class(class, [0.2, 0.6, 1.2, 1.4]));
    let along = s.along * turn.cos() + across * turn.sin();
    Event {
        group,
        at,
        along: (along - at * along.dot(at)).normalize(),
        start: begins + CELL * draw(0),
        curve,
        class,
        flares: true,
        erupts,
        own: 20.0 * draw(11),
    }
}

/// A long cloud beside the spots that lifts off.
fn cloud(star: &Star, group: usize, s: &Source, begins: f64, draw: &dyn Fn(i32) -> f64) -> Event {
    let across = s.at.cross(s.along);
    let turn = std::f64::consts::TAU * draw(1);
    let way = s.along * turn.cos() + across * turn.sin();
    let far = (0.8 * s.apart + 40.0 + 60.0 * draw(2)) * star.scale;
    let at = (s.at * star.radius + way * far).normalize();
    let along = across * turn.cos() - s.along * turn.sin();
    Event {
        group,
        at,
        along: (along - at * along.dot(at)).normalize(),
        start: begins + CELL * draw(0),
        curve: Curve {
            rise: 18.0 + 14.0 * draw(3),
            half: 22.0 + 16.0 * draw(4),
        },
        class: 1e-5 * (3.0f64).powf(2.0 * draw(5) - 1.0),
        flares: false,
        erupts: Some(match draw(6) {
            x if x < 0.6 => Kind::Leaves,
            x if x < 0.9 => Kind::Falls,
            _ => Kind::Jet,
        }),
        own: 20.0 * draw(7),
    }
}

/// The list around a minute, so that it is not worked out for every picture.
#[derive(Default)]
pub struct Known {
    of: Option<(i64, i32, f64, usize)>,
    events: Vec<Event>,
}

impl Known {
    /// All that matters at a minute, and a little more: what is under way, has been a while
    /// ago, or announces itself.
    pub fn around(&mut self, star: &Star, minutes: f64) -> &[Event] {
        let cell = (minutes / CELL).floor();
        let of = (cell as i64, star.seed, star.a_day, star.spots.len());
        if self.of != Some(of) {
            let (from, to) = (cell * CELL, (cell + 1.0) * CELL);
            self.events = list(star, from - PAST, to + AHEAD);
            self.of = Some(of);
        }
        &self.events
    }
}

#[cfg(test)]
#[path = "sun/rhythm_tests.rs"]
mod tests;
