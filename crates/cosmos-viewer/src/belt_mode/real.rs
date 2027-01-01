//! The known asteroids in the belt's window (ADR-057), but for those whose orbits are
//! too uncertain: where their file is, what the screen says about them, and how they
//! are lit.

use super::BeltMode;
use crate::hud::grouped;
use crate::render::flight::{Thing, Who};
use crate::render::planet_draw::airless::Around;
use crate::render::planet_draw::{self, Face};
use crate::render::planet_map::Body;
use cosmos_reference::belt::Asteroid;
use cosmos_reference::known::{self, Known};
use cosmos_reference::named::{self, Fact};
use cosmos_reference::planets::UNIT_KM;
use cosmos_reference::small::{self, Seen};
use glam::DVec3;
use std::sync::{Arc, OnceLock};

/// Which asteroids a run starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// Every one whose orbit is known well enough.
    Known,
    MadeUp(usize),
    /// None: a system that the player builds.
    Own,
}

/// The file that came with the program, read once. An error is for the player:
/// there is none, or it is damaged.
pub fn installed() -> Result<Arc<Known>, String> {
    static FOUND: OnceLock<Result<Arc<Known>, String>> = OnceLock::new();
    let find = || match known::file() {
        Some(path) => Known::open(&path).map(Arc::new),
        None => Err(format!(
            "the file {} is missing. It belongs beside the program",
            known::FILE
        )),
    };
    FOUND.get_or_init(find).clone()
}

/// How much more light a large asteroid gives than a small one. What a class of
/// half a magnitude gives in truth is 1.58 times the next: then Ceres would be a
/// million times brighter than most, and those would be black. This is less than
/// half of that on a scale of magnitudes, by eye: some thousand large ones stand
/// out of the dust.
const CONTRAST: f32 = 0.45 * 0.4605;
/// The real belt is narrower than the made-up one. With as much light in all it
/// would be one white ring.
pub const LIGHT: f64 = 0.6;
/// How far a camera is from asteroids whose dots and names it is shown, in units
/// of length: 1.3 au. Famous ones have theirs from anywhere.
const NEAR: f64 = 0.25;

/// What [`cosmos_gpu::belt::Stand::sizes`] is for these: on average each gives
/// the light of one that has no class.
pub fn sizes(all: &[Asteroid]) -> [f32; 2] {
    let mut count = [0u64; 64];
    all.iter().for_each(|a| count[a.class() as usize] += 1);
    let each = |c: usize| (-(c as f64) * CONTRAST as f64).exp();
    let light: f64 = (1..64).map(|c| count[c] as f64 * each(c)).sum();
    let many: u64 = count[1..].iter().sum();
    if many == 0 {
        return [0.0; 2];
    }
    let mean = light / many as f64;
    [(-mean.ln() / CONTRAST as f64) as f32, CONTRAST]
}

/// A named asteroid as something to fly to.
/// `day`: that of the picture, `pace`: how many go by in a second.
fn a_rock(fact: &'static Fact, r: DVec3, eye: DVec3, (day, pace): (f64, f64)) -> Thing {
    let radius = fact.radius_km / UNIT_KM;
    // From afar it is a dot that stands out of the belt. As its disc grows it
    // takes on its own colour.
    let near = ((radius / (r - eye).length() - 3e-4) / 1e-3).clamp(0.0, 1.0) as f32;
    let dot = if fact.known {
        [1.7, 1.55, 1.3]
    } else {
        [0.9, 0.82, 0.7]
    };
    Thing {
        who: Who::Rock(fact.number),
        r,
        radius,
        gm: fact.gm(),
        star: false,
        face: face(fact.name, day, pace),
        color: std::array::from_fn(|k| dot[k] + (fact.color[k] - dot[k]) * near),
        name: fact.name,
    }
}

/// How it is turned on that day, if its ground can be drawn.
pub(super) fn face(name: &str, day: f64, pace: f64) -> Option<Face> {
    let (body, small) = (Body::named(name)?, small::find(name)?);
    let axes = small.turned(day).map(super::flying::d);
    let turns = planet_draw::smears(small.pace(), pace);
    Some(Face::moon(body, axes, turns, Around::default()))
}

/// Whether a rock and its name are shown to a camera so far from it.
pub fn is_shown(number: u32, far: f64) -> bool {
    named::find(number).is_some_and(|f| f.known || far < NEAR)
}

/// A diameter for a player.
fn size_text(km: f64) -> String {
    match km {
        km if km < 1.0 => format!("{:.0} m", (km * 100.0).round() * 10.0),
        km if km < 20.0 => format!("{km:.0} km"),
        km => format!("{:.0} km", (km / 10.0).round() * 10.0),
    }
}

/// What the list of worlds says of an asteroid: how large it is, and what to know about it.
pub(super) fn rock_hint(number: u32) -> Option<String> {
    let fact = named::find(number)?;
    let size = format!("{} across", size_text(2.0 * fact.radius_km));
    Some(match named::note(number) {
        Some(note) => format!("{size}. {note}"),
        None => size,
    })
}

impl BeltMode {
    /// The asteroids with a name, where they are in the picture.
    pub(super) fn rocks(&self) -> Vec<Thing> {
        let (tau, eye) = (self.tau(), self.flight.eye());
        let belt = self.run.belt();
        let some = belt.named(tau, &belt.belt().shown(tau));
        let pace = if self.paused {
            0.0
        } else {
            self.pace() * 365.25
        };
        let when = (self.date().unwrap_or(self.day), pace);
        let one = |(n, r): (u32, _)| Some(a_rock(named::find(n)?, super::flying::d(r), eye, when));
        some.into_iter().filter_map(one).collect()
    }

    /// What of the picture is real, small, on the screen.
    pub(super) fn what_is_real(&self, day: f64) -> String {
        let start = self.run.record().start();
        let n = start.asteroids as usize;
        let known = self.known.as_ref().filter(|_| start.catalogue.is_some());
        let Some(known) = known.map(|k| k.as_ref()) else {
            return format!(
                "{} asteroids, all made up, and so is what you throw. The planets began where \
                 they stood on {}.",
                grouped(n as u64),
                self.day_text(day)
            );
        };
        if let Who::Rock(n) = self.flight.at()
            && let Some(fact) = named::find(n)
        {
            let what = match small::find(fact.name).map(|s| s.seen) {
                Some(Seen::Mapped) => "looks as a spacecraft saw it.",
                Some(Seen::Shape) => "has its measured shape. Its ground is made up.",
                Some(Seen::Flown) => {
                    "is as long each way as measured, and what it is known for is there. The \
                     rest of its ground is made up."
                }
                Some(Seen::Axes) => "is as long each way as measured. All else on it is made up.",
                Some(Seen::Dot) => {
                    "has its measured size, brightness and colour. Its ground is made up."
                }
                None => "is drawn as a plain ball of its mean diameter.",
            };
            let ball = format!("{} {what}", fact.name);
            return named::note(n).map_or(ball.clone(), |note| format!("{ball} {note}"));
        }
        format!(
            "{} real asteroids where their orbits put them on {}, and the planets and our Moon, \
             moved on from there by this program. What you throw is made up.",
            grouped(known.count() as u64),
            self.day_text(day)
        )
    }

    /// The same with where it is from, for the panel.
    pub(super) fn credit(&self) -> Option<String> {
        self.run.record().start().catalogue?;
        let k = self.known.as_ref()?;
        Some(format!(
            "Orbits: {}. {} of the {} it holds are known well enough to be shown. Of 34 compared \
             with JPL half were within 5,000 km and the farthest was 9 million off.",
            k.source,
            grouped(k.count() as u64),
            grouped(k.of)
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_reference::belt::Moment;

    /// Large asteroids are brighter, all together give the light they would give
    /// if they were alike, and those without a class are not touched.
    #[test]
    fn light_goes_by_size_and_stays_as_much_in_all() {
        let now = Moment::<f64>::new(0.1, &[]);
        let (r, v) = (
            cosmos_core::Vec3::new(1.0, 0.0, 0.0),
            cosmos_core::Vec3::new(0.0, 1.0, 0.0),
        );
        let one = Asteroid::new(r, v, &now);
        let all: Vec<_> = (0..64u8)
            .flat_map(|c| vec![one.of_class(c); 1 + 30 * c as usize])
            .collect();
        let [middle, by] = sizes(&all);
        let light = |c: u8| ((middle - c as f32) * by).exp() as f64;
        assert!((light(10) / light(11) - 1.23).abs() < 0.01);
        let some = all.iter().filter(|a| a.class() > 0);
        let sum: f64 = some.clone().map(|a| light(a.class())).sum();
        assert!((sum / some.count() as f64 - 1.0).abs() < 1e-3);
        assert_eq!(sizes(&[one; 5]), [0.0; 2]);
    }

    #[test]
    fn diameters_are_written_as_people_say_them() {
        for (km, text) in [
            (0.484, "480 m"),
            (6.25, "6 km"),
            (939.4, "940 km"),
            (2376.6, "2380 km"),
        ] {
            assert_eq!(size_text(km), text);
        }
    }
}
