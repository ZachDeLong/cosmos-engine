//! The asteroids with a name in the program (ADR-057): what is known of them, and
//! where they are in a run.
//!
//! They are not on the graphics card. Its f32 is good to some 100 km, and Ceres
//! has a radius of 470: one could not fly there without it shaking. So they take
//! the same steps here in f64 ([`Control`]), beside the run, and are drawn as
//! bodies. Like all asteroids they pull at nothing. No record holds them, because
//! they follow from it.

use crate::belt::{Control, Heavies, Moment, Push, Turn, faster, moment};
use crate::moons::Moon;
use cosmos_core::Vec3;
use std::f64::consts::PI;

/// What is known of one.
#[derive(Clone, Copy, Debug)]
pub struct Fact {
    /// Its number in the catalogue.
    pub number: u32,
    pub name: &'static str,
    /// Half the mean diameter. JPL's database of small bodies,
    /// <https://ssd-api.jpl.nasa.gov/doc/sbdb_query.html>, asked on 23 December
    /// 2026. Those beyond Neptune have none there: theirs are from Wikipedia's
    /// articles on them, read the same day, and good to a tenth or so. The credit is
    /// in packaging/KNOWN-ASTEROIDS.txt. Seven are from the papers that measured them since
    /// or better: Hygiea (Vernazza and others 2020), Kleopatra, Patroclus (without its companion), Toutatis, Chariklo,
    /// Donaldjohanson, Didymos (`small.rs`).
    pub radius_km: f64,
    /// Linear colour, by eye from its class.
    pub color: [f32; 3],
    /// Its name is shown from afar, too.
    pub known: bool,
}

const GREY: [f32; 3] = [0.30, 0.29, 0.28];
const DARK: [f32; 3] = [0.17, 0.165, 0.16];
const STONE: [f32; 3] = [0.46, 0.40, 0.33];
const RED: [f32; 3] = [0.30, 0.22, 0.17];
const ICE: [f32; 3] = [0.74, 0.73, 0.71];
const RUST: [f32; 3] = [0.55, 0.36, 0.26];

const fn fact(number: u32, name: &'static str, radius_km: f64, color: [f32; 3]) -> Fact {
    Fact {
        number,
        name,
        radius_km,
        color,
        known: false,
    }
}

const fn known(number: u32, name: &'static str, radius_km: f64, color: [f32; 3]) -> Fact {
    Fact {
        known: true,
        ..fact(number, name, radius_km, color)
    }
}

/// By number. A catalogue file may hold some of these and no others.
#[rustfmt::skip]
pub const FACTS: [Fact; 40] = [
    known(1, "Ceres", 469.7, GREY),
    known(2, "Pallas", 256.5, GREY),
    fact(3, "Juno", 123.3, STONE),
    known(4, "Vesta", 261.4, [0.56, 0.52, 0.46]),
    known(10, "Hygiea", 217.0, DARK),
    fact(16, "Psyche", 111.0, [0.42, 0.39, 0.35]),
    fact(21, "Lutetia", 49.0, GREY),
    fact(87, "Sylvia", 126.5, DARK),
    fact(153, "Hilda", 85.3, DARK),
    fact(216, "Kleopatra", 59.4, [0.42, 0.39, 0.35]),
    fact(243, "Ida", 16.0, STONE),
    fact(253, "Mathilde", 26.4, DARK),
    fact(433, "Eros", 8.42, STONE),
    fact(511, "Davida", 135.2, DARK),
    fact(588, "Achilles", 65.0, RED),
    fact(617, "Patroclus", 56.7, RED),
    fact(624, "Hektor", 112.5, RED),
    fact(704, "Interamnia", 153.2, DARK),
    fact(951, "Gaspra", 6.1, STONE),
    fact(2060, "Chiron", 83.0, GREY),
    fact(3200, "Phaethon", 3.12, [0.24, 0.26, 0.30]),
    fact(3548, "Eurybates", 31.9, DARK),
    fact(4179, "Toutatis", 1.35, STONE),
    fact(10199, "Chariklo", 124.4, DARK),
    fact(25143, "Itokawa", 0.165, STONE),
    fact(50000, "Quaoar", 558.0, RUST),
    fact(52246, "Donaldjohanson", 2.4, DARK),
    fact(65803, "Didymos", 0.3805, STONE),
    fact(90377, "Sedna", 497.5, RUST),
    fact(90482, "Orcus", 458.0, ICE),
    fact(99942, "Apophis", 0.17, STONE),
    fact(101955, "Bennu", 0.242, DARK),
    known(134340, "Pluto", 1188.3, [0.70, 0.58, 0.46]),
    fact(136108, "Haumea", 772.0, ICE),
    known(136199, "Eris", 1163.0, ICE),
    fact(136472, "Makemake", 715.0, [0.70, 0.56, 0.44]),
    fact(152830, "Dinkinesh", 0.36, STONE),
    fact(162173, "Ryugu", 0.448, DARK),
    fact(225088, "Gonggong", 615.0, RUST),
    fact(486958, "Arrokoth", 9.95, RUST),
];

impl Fact {
    /// Its mass in Suns, as if it were twice as dense as water. It pulls at
    /// nothing; this only slows the clock for a camera beside it.
    pub fn gm(&self) -> f64 {
        const SUN_KG: f64 = 1.988_4e30;
        let r = self.radius_km * 1e3;
        4.0 / 3.0 * PI * r * r * r * 2000.0 / SUN_KG
    }
}

/// What a player should know at one of them.
pub fn note(number: u32) -> Option<&'static str> {
    // It passes 38,000 km from Earth on 13 April 2029, and that turns its orbit.
    (number == 99_942)
        .then_some("Wrong after its pass by Earth in April 2029: here Earth pulls at nothing.")
}

pub fn find(number: u32) -> Option<&'static Fact> {
    let at = FACTS.binary_search_by_key(&number, |f| f.number).ok()?;
    Some(&FACTS[at])
}

/// Some asteroids that step beside a run.
#[derive(Clone, Debug, Default)]
pub struct Named {
    all: Vec<(u32, Control)>,
    /// How long the last step was, or the next at the start.
    before: f64,
}

impl Named {
    /// With their numbers, places and speeds at the start of a run of `h`.
    pub fn new(all: &[(u32, Vec3, Vec3)], h: &Heavies) -> Self {
        let all = all.iter().map(|&(n, r, v)| (n, Control::new(r, v)));
        Self {
            all: all.collect(),
            before: h.dt(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// `n` steps from the moment `h`, as the belt takes them.
    pub fn advance(&mut self, mut h: Heavies, n: usize) {
        if self.is_empty() || n == 0 {
            return;
        }
        for _ in 0..n {
            let (sun, dt) = (h.sun(), h.dt());
            let (now, before) = moment(sun, dt, &h.moons.list, self.before);
            let done = h.step_in_place();
            let (next, last) = moment(sun, h.dt(), &done.there, dt);
            for (_, c) in &mut self.all {
                c.step(before, &now, &next);
            }
            self.before = dt;
            if let Some(turn) = done.turn {
                self.turn(last, &next, &turn);
                self.before = h.dt();
            }
        }
    }

    fn turn(&mut self, before: f64, now: &Moment<f64>, turn: &Turn) {
        for (_, c) in &mut self.all {
            c.settle(before, now, &turn.slots);
            if turn.push != Push::NONE {
                c.push(&turn.push);
            }
        }
    }

    /// The bodies `was` become those of `h`.
    pub fn change(&mut self, was: &Heavies, h: &Heavies, turn: &Turn) {
        let (now, before) = moment(was.sun(), was.dt(), &was.moons.list, self.before);
        self.turn(before, &now, turn);
        self.before = h.dt();
    }

    /// Their numbers and where they are `tau` into the step that starts at `h`.
    /// `shown`: where the bodies are then.
    pub fn places(&self, h: &Heavies, tau: f64, shown: &[Moon]) -> Vec<(u32, Vec3)> {
        let (now, before) = moment(h.sun(), h.dt(), &h.moons.list, self.before);
        let tau = tau * faster(h.sun());
        let one = |(n, c): &(u32, Control)| Some((*n, c.place(before, &now, tau, shown)?));
        self.all.iter().filter_map(one).collect()
    }
}
