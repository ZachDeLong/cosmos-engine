//! The faces of the moons that a player throws into a ring (ADR-070): which real moon
//! each looks like, how it is turned, the light it has from the planet and the ring, and
//! what a hit leaves on it. All of it is decoration: the run knows only masses and places.
//!
//! Everything here follows from the run's own numbers, so a pause, a replay and a way
//! back in time show the same picture.

use super::flight::{Thing, View, Who};
use super::planet_draw::Face;
use super::planet_draw::airless::{Around, Home, Hoop, Scar, best_out, locked};
use super::planet_map::Body;
use cosmos_core::Vec3;
use cosmos_core::replay::Event;
use cosmos_core::run4::MoonEvent;
use cosmos_core::scenario::RING_MOON_A;
use cosmos_reference::moons::{Impact, Moon, Moons, disc_radius};
use glam::DVec3;

/// A moon in the ring's units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Own {
    pub id: u32,
    pub at: DVec3,
    pub radius: f64,
    /// The radius that says whose face it has: what it was before it swallowed others, or it
    /// would be another moon from one picture to the next ([`Faces`]).
    pub face: f64,
}

impl Own {
    pub fn of(m: &Moon) -> Self {
        Self {
            id: m.id,
            at: along(m.r),
            radius: disc_radius(m.gm),
            face: disc_radius(m.gm),
        }
    }
}

/// Two moons that have just met are drawn as two for a moment (`impact::sinking`).
pub fn sink(own: &mut Vec<Own>, then: &Moons, tau: f64) {
    for s in super::impact::sinking(then, tau) {
        let Some(k) = own.iter().position(|o| o.id == s.into) else {
            continue;
        };
        (own[k].at, own[k].radius) = (along(s.from), s.radius);
        if own.len() < cosmos_reference::moons::MAX_MOONS {
            own.insert(
                k + 1,
                Own {
                    id: s.id,
                    at: along(s.at),
                    radius: s.small,
                    face: s.small,
                },
            );
        }
    }
}

/// How each of `own` moves along the ring, if it is one of `all`. One in the hand, and one that
/// has just gone into another, goes round with the ring.
pub fn speeds(own: &[Own], all: &[Moon]) -> Vec<[f64; 2]> {
    let one = |o: &Own| match all.iter().find(|m| m.id == o.id) {
        Some(m) => [m.v.x, m.v.y],
        None => {
            let r = o.at.length().max(1e-3);
            [-o.at.y, o.at.x].map(|x| x / (r * r.sqrt()))
        }
    };
    own.iter().map(one).collect()
}

/// How heavy a player made each moon of a run, for its face. Moons that swallow others get
/// heavier, and keep the face they had.
#[derive(Debug, Default)]
pub struct Faces {
    run: u64,
    /// So many events of the run have been read.
    read: usize,
    all: Vec<(u32, f64)>,
}

impl Faces {
    /// Read on in what has happened in run `run` so far: `events`.
    pub fn read(&mut self, run: u64, events: &[Event]) {
        if run != self.run || events.len() < self.read {
            *self = Self {
                run,
                ..Self::default()
            };
        }
        for e in &events[self.read..] {
            let (id, gm) = match e {
                Event::Edit(e) => (0, e.after),
                Event::Moons(MoonEvent::HandOver { first: m, .. })
                | Event::Moons(MoonEvent::Add { moon: m, .. }) => (m.id, m.mass),
                Event::Moons(MoonEvent::Mass { id, after, .. }) => (*id, *after),
                _ => continue,
            };
            self.all.retain(|m| m.0 != id);
            self.all.push((id, gm));
        }
        self.read = events.len();
    }

    /// Give each of `own` its face.
    pub fn put_on(&self, own: &mut [Own]) {
        for o in own {
            if let Some((_, gm)) = self.all.iter().find(|m| m.0 == o.id) {
                o.face = disc_radius(*gm);
            }
        }
    }
}

fn along(v: Vec3) -> DVec3 {
    DVec3::new(v.x, v.y, v.z)
}

/// Shares of the planet's mass from which on a moon looks like a middling one, and like
/// a large one. The ring's own moon has 1e-5.
const MIDDLING: f64 = 1.5e-5;
const LARGE: f64 = 6e-5;

const SMALL_ONES: [&str; 4] = ["Mimas", "Tethys", "Dione", "Enceladus"];
const MIDDLING_ONES: [&str; 3] = ["Rhea", "Europa", "Iapetus"];
const LARGE_ONES: [&str; 4] = ["Moon", "Ganymede", "Callisto", "Io"];

/// Whose face moon `id` has at this radius: its size says from which lot, its number
/// which of them, so that no two that follow each other are alike.
pub fn looks_like(id: u32, radius: f64) -> Body {
    let lot: &[&str] = if radius < disc_radius(MIDDLING) {
        &SMALL_ONES
    } else if radius < disc_radius(LARGE) {
        &MIDDLING_ONES
    } else {
        &LARGE_ONES
    };
    // The first that a player throws has number 1.
    let name = lot[(id as usize + lot.len() - 1) % lot.len()];
    Body::named(name).expect("a body with a map")
}

/// All that a moon could look like.
pub fn all_looks() -> impl Iterator<Item = Body> {
    let all = SMALL_ONES.iter().chain(&MIDDLING_ONES).chain(&LARGE_ONES);
    all.filter_map(|name| Body::named(name))
}

/// Where a hit left something on a moon: which one, the way there along its own axes,
/// how large, and how much of it is left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    id: u32,
    to: DVec3,
    radius: f32,
    hot: f32,
    there: f32,
}

/// The latest mark on each moon that swallowed another, `tau` past the step that `then`
/// is at (`impact::scene`).
pub fn marks(then: &Moons, tau: f64) -> Vec<Mark> {
    let rest = (tau / then.dt).fract() * then.dt;
    let mut all: Vec<Mark> = vec![];
    for i in then.impacts.iter().rev() {
        let one = mark(i, i.age(then.dt, rest));
        all.extend(one.filter(|m| all.iter().all(|o| o.id != m.id)));
    }
    all
}

fn mark(i: &Impact, age: f64) -> Option<Mark> {
    // In turns of the ring's own moon. The run forgets a hit after two and a half.
    let t = age / (std::f64::consts::TAU * RING_MOON_A.powf(1.5));
    let id = i.into.filter(|_| t >= 0.0)?;
    let axes = locked(along(i.r), DVec3::Z);
    let ease = |x: f64| x.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * x.clamp(0.0, 1.0));
    let there = ease((2.3 - t) / 1.5);
    (there > 0.0).then(|| Mark {
        id,
        to: DVec3::from(axes.map(|a| a.dot(along(i.normal)))),
        radius: (0.20 * super::impact::size(i).powf(0.6)).clamp(0.12, 0.36) as f32,
        hot: (3.2 * (-t / 0.45).exp() * super::impact::glows(i.speed.norm())) as f32,
        there: there as f32,
    })
}

/// Which moon has a thin line around its dark side, and how much of it, 0 to 1: the one that
/// is held or that the pointer is on. In the planet's shadow it could not be seen.
pub type Line = Option<(u32, f32)>;

/// The planet in the middle and its ring, in the ring's units, and where all of that is
/// among the places a [`View`] sees.
#[derive(Clone, Copy, Debug)]
pub struct Middle {
    pub r: DVec3,
    /// The ring's own axes there, and its unit.
    pub axes: [DVec3; 3],
    pub long: f64,
    /// The planet's radius, and from where to where the ring reaches.
    pub planet: f64,
    pub ring: [f64; 2],
    pub tint: [f32; 3],
    /// How much of the light the ring takes away.
    pub shade: f32,
    /// Light of the stars, from everywhere: next to none, or the dark side has no shape.
    pub dim: f32,
}

impl Middle {
    fn out(&self, v: DVec3) -> DVec3 {
        self.axes[0] * v.x + self.axes[1] * v.y + self.axes[2] * v.z
    }

    /// `moons` as things to be drawn. `line`: see [`Line`].
    pub fn things(&self, moons: &[Own], marks: &[Mark], line: Line) -> Vec<Thing> {
        let one = |m: &Own| {
            let far = |o: &&Own| o.at.distance_squared(m.at);
            let others = moons.iter().filter(|o| o.id != m.id);
            let other = others.min_by(|a, b| far(a).total_cmp(&far(b)));
            self.thing(m, other, marks, line)
        };
        moons.iter().map(one).collect()
    }

    fn thing(&self, m: &Own, other: Option<&Own>, marks: &[Mark], line: Line) -> Thing {
        let axes = locked(m.at, DVec3::Z).map(|a| self.out(a));
        let mark = marks.iter().find(|k| k.id == m.id);
        let around = Around {
            home: Some(Home {
                r: self.r,
                radius: self.planet * self.long,
                tint: self.tint,
                ring: Some(Hoop {
                    up: self.axes[2],
                    from: self.ring[0] * self.long,
                    to: self.ring[1] * self.long,
                    shade: self.shade,
                    // This ring is a tenth as thick as Saturn's and shown the brighter for it.
                    // A moon that got as much light from it as it seems to have looked like glass.
                    lends: 0.07,
                }),
            }),
            scar: mark.map(|k| Scar {
                to: axes[0] * k.to.x + axes[1] * k.to.y + axes[2] * k.to.z,
                radius: k.radius,
                hot: k.hot,
                there: k.there,
            }),
            dim: self.dim,
            line: line.filter(|l| l.0 == m.id).map_or(0.0, |l| l.1),
            other: other.map(|o| (self.r + self.out(o.at) * self.long, o.radius * self.long)),
        };
        let body = looks_like(m.id, m.face);
        Thing {
            who: Who::Own(m.id),
            r: self.r + self.out(m.at) * self.long,
            radius: m.radius * self.long,
            // It pulls at nothing here.
            gm: 1e-15,
            star: false,
            color: [0.62, 0.61, 0.60],
            face: Some(Face::moon(body, best_out(axes, body), 0.0, around)),
            name: "Your moon",
        }
    }
}

/// The camera of the ring's own window.
pub fn view(
    eye: glam::Vec3,
    (right, up): (glam::Vec3, glam::Vec3),
    tan: [f32; 2],
    size: (u32, u32),
) -> View {
    let (right, up) = (right.as_dvec3(), up.as_dvec3());
    View {
        eye: eye.as_dvec3(),
        right,
        up,
        ahead: up.cross(right),
        tan: tan.map(f64::from),
        size: [size.0 as f64, size.1 as f64],
    }
}

#[cfg(test)]
mod tests {
    use super::super::planet_draw::airless::best_side;
    use super::*;

    /// Two small moons that have become one weigh as much as a middling one, and the one that is
    /// left keeps its face. It was another moon from one picture to the next.
    #[test]
    fn a_moon_that_swallows_another_keeps_its_face() {
        use cosmos_core::run4::{End, MoonState};
        let moon = |id| MoonState {
            id,
            mass: 1e-5,
            pos: [0.7, 0.0],
            vel: [0.0, 1.0],
        };
        let how = End::Merged { into: 0 };
        let mut all = vec![
            Event::Moons(MoonEvent::HandOver {
                tick: 0,
                first: moon(0),
            }),
            Event::Moons(MoonEvent::Add {
                tick: 0,
                moon: moon(1),
            }),
            Event::Advance(30),
            Event::Moons(MoonEvent::Ended {
                tick: 30,
                id: 1,
                how,
            }),
        ];
        let mut faces = Faces::default();
        let mut face = |all: &[Event], gm: f64| {
            faces.read(7, all);
            let mut own = [Own::of(&Moon {
                id: 0,
                gm,
                r: Vec3::new(0.7, 0.0, 0.0),
                v: Vec3::ZERO,
            })];
            faces.put_on(&mut own);
            looks_like(0, own[0].face)
        };
        let before = face(&all[..3], 1e-5);
        assert_eq!(face(&all, 2e-5), before);
        assert_ne!(
            looks_like(0, disc_radius(2e-5)),
            before,
            "or nothing is shown"
        );
        // One that the player makes heavier is another one, and on the way back it is not.
        all.push(Event::Moons(MoonEvent::Mass {
            tick: 31,
            id: 0,
            before: 2e-5,
            after: 1e-4,
        }));
        assert_ne!(face(&all, 1e-4), before);
        assert_eq!(face(&all[..3], 1e-5), before);
    }

    #[test]
    fn size_says_what_a_moon_looks_like() {
        let of = |id, gm| looks_like(id, disc_radius(gm)).name();
        assert_eq!(of(1, 4.06e-6), "Mimas");
        assert_eq!(of(1, 2.29e-5), "Rhea");
        assert_eq!(of(1, 1.29e-4), "Moon");
        // Those that follow each other are not alike, whatever the number.
        for id in [0, 1, 2, 7, u32::MAX - 1] {
            for gm in [4e-7, 2e-5, 3e-4] {
                assert_ne!(of(id, gm), of(id + 1, gm), "{id} {gm}");
            }
        }
    }

    /// A moon's best side looks away from the planet, and its axes stay a right-handed cross.
    #[test]
    fn the_best_side_is_away_from_the_planet() {
        let at = DVec3::new(0.6, -0.7, 0.0);
        for body in all_looks() {
            let [x, y, z] = best_out(locked(at, DVec3::Z), body);
            assert!((x.cross(y) - z).length() < 1e-12 && z.z > 0.999);
            let (s, c) = best_side(body).to_radians().sin_cos();
            assert!(
                (x * c + y * s).dot(at.normalize()) > 0.999,
                "{}",
                body.name()
            );
        }
    }

    /// A mark stays where it was made while the moon goes on round the planet, and what
    /// the run has forgotten was gone from the picture before.
    #[test]
    fn a_mark_stays_on_its_ground_and_fades() {
        let a = Moon::circular(0, 1e-5, Vec3::new(0.7, 0.0, 0.0), 1.0);
        let r = a.r + Vec3::new(0.08, 0.0, 0.0);
        // So fast that ice glows.
        let v = a.v - Vec3::new(1.0, 0.0, 0.0);
        let start = Moons::new(1.0, 0.16, vec![a, Moon { id: 1, r, v, ..a }]);
        let mut seen: Vec<Mark> = vec![];
        let mut last = 1.0;
        let mut step = start;
        for _ in 1..98 {
            step = step.at(0.16);
            let now = marks(&step.at(0.05), 0.05);
            assert!(now.len() <= 1);
            last = now.first().map_or(0.0, |m| m.there);
            seen.extend(now);
        }
        assert!(seen.len() > 20 && last == 0.0, "{} {last}", seen.len());
        assert!(seen.iter().all(|m| (m.to - seen[0].to).length() < 1e-9));
        assert!(
            seen.windows(2)
                .all(|w| w[1].hot < w[0].hot && w[1].there <= w[0].there)
        );
    }
}
