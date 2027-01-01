//! Where the planets are on a day (docs/FLIGHT.md, ADR-054): JPL's table of
//! approximate positions, our Moon, and the date of a run.
//!
//! **A new run has all planets and our Moon as bodies** ([`whole_on`], ADR-069). They
//! start from where JPL's Horizons has them on one day, 1 January 2027, and are brought
//! to the day of the run by the run's own steps.
//!
//! **A run saved before that** has the four giants as bodies, from the table below. In it
//! Mercury to Mars and the Moon are only drawn: they stay on their table orbits whatever
//! is thrown, and pull at nothing.
//!
//! Everything is measured from the Sun in the units of [`crate::belt`], along the
//! ecliptic of J2000: x to the spring equinox, z to its north.

use crate::belt::{AU, JUPITER, SATURN, TICKS, ellipse, long_step};
use crate::belt_run::{body, start};
use crate::moons::Moon;
use crate::system::{SHINES, System, star_radius};
use crate::whole::SUN_RADIUS;
use cosmos_core::belt_run::{Body, DAY, Look, Start};
use cosmos_core::{Vec3, detmath};
use std::f64::consts::TAU;

/// Kilometres in an astronomical unit, by definition of the IAU.
pub const AU_KM: f64 = 149_597_870.7;
/// Kilometres in the unit of length.
pub const UNIT_KM: f64 = AU * AU_KM;
/// Days that Gauss's year has for each radian: a planet without mass one
/// astronomical unit out goes round in 2π times this.
const GAUSS: f64 = 1.0 / 0.017_202_098_95;

/// Days in the unit of time. [`crate::belt::YEAR`] takes a year to be 0.1%
/// longer, which is right for the made-up belt's round numbers and not for a
/// date.
pub fn unit_days() -> f64 {
    AU * AU.sqrt() * GAUSS
}

/// The day, as a Julian date, `tick` ticks and a time `tau` after `start`.
pub fn date_at(start: f64, tick: u64, tau: f64) -> f64 {
    let step = long_step() / TICKS as f64;
    start + (tick as f64 * step + tau) * unit_days()
}

// ---------------------------------------------------------------- the table

/// A body that is drawn from the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum World {
    Mercury,
    Venus,
    Earth,
    Moon,
    Mars,
    Jupiter,
    Saturn,
    Uranus,
    Neptune,
}

/// What is known of a body, and used here.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    pub name: &'static str,
    /// Mean radius in kilometres: NASA's planetary fact sheets,
    /// <https://nssdc.gsfc.nasa.gov/planetary/planetfact.html>.
    pub radius_km: f64,
    /// The Sun's mass over its own: JPL,
    /// <https://ssd.jpl.nasa.gov/astro_par.html>.
    pub sun_over: f64,
}

impl World {
    /// Drawn, but not in a run of version 1.
    pub const DRAWN: [World; 5] = [
        World::Mercury,
        World::Venus,
        World::Earth,
        World::Moon,
        World::Mars,
    ];
    /// In every run, with their place in this list as their number.
    pub const GIANTS: [World; 4] = [World::Jupiter, World::Saturn, World::Uranus, World::Neptune];

    pub fn facts(self) -> Facts {
        let (name, radius_km, sun_over) = match self {
            World::Mercury => ("Mercury", 2_439.7, 6_023_600.0),
            World::Venus => ("Venus", 6_051.8, 408_523.71),
            World::Earth => ("Earth", 6_371.0, 332_946.05),
            World::Moon => ("Moon", 1_737.4, 332_946.05 * EARTH_OVER_MOON),
            World::Mars => ("Mars", 3_389.5, 3_098_708.0),
            World::Jupiter => ("Jupiter", 69_911.0, 1.0 / JUPITER),
            World::Saturn => ("Saturn", 58_232.0, 1.0 / SATURN),
            World::Uranus => ("Uranus", 25_362.0, 22_902.98),
            World::Neptune => ("Neptune", 24_622.0, 19_412.24),
        };
        Facts {
            name,
            radius_km,
            sun_over,
        }
    }

    pub fn gm(self) -> f64 {
        1.0 / self.facts().sun_over
    }

    /// In the order of their numbers in a run where all are bodies. The giants come
    /// first, as in a run where only they are.
    pub const ALL: [World; 9] = [
        World::Jupiter,
        World::Saturn,
        World::Uranus,
        World::Neptune,
        World::Mercury,
        World::Venus,
        World::Earth,
        World::Moon,
        World::Mars,
    ];

    /// Its number in a run where all are bodies.
    pub fn id(self) -> u32 {
        let at = Self::ALL.iter().position(|w| *w == self);
        at.expect("one of them") as u32
    }

    /// How a run says what it looks like.
    pub fn look(self) -> Look {
        Look(1 + self as u8)
    }

    /// What looks like that. `None`: a star, or a run that does not say.
    pub fn of(look: Look) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.look() == look)
    }

    /// Radius in units of length.
    pub fn radius(self) -> f64 {
        self.facts().radius_km / UNIT_KM
    }
}

/// How large something of that look is when it has the mass `gm`, in units of length. A
/// rule of thumb: as dense as the real one if it is lighter, pressed together if it is
/// heavier, never much larger than Jupiter, and from 0.08 Suns on a star.
pub fn radius_of(look: Look, gm: f64) -> f64 {
    let real = match crate::satellites::of(look) {
        Some(moon) => Some((moon.radius(), moon.gm())),
        None => World::of(look).map(|w| (w.radius(), w.gm())),
    };
    let Some((own, real)) = real.filter(|_| gm < SHINES) else {
        return star_radius(gm);
    };
    let by = gm / real;
    if by <= 1.0 {
        return own * detmath::cbrt(by);
    }
    let most = (1.1 * World::Jupiter.radius()).max(own);
    (own * by.sqrt().sqrt()).min(most)
}

// ---------------------------------------------------------------- the bodies of a run

/// The day of [`HORIZONS`]: 1 January 2027, 0 h, in the time of the tables (TDB).
pub const HORIZONS_DAY: f64 = 2_461_406.5;

/// Place in au and speed in au a day from the middle of the Sun, along the ecliptic of
/// J2000, of [`World::ALL`]: JPL Horizons, <https://ssd.jpl.nasa.gov/horizons/>, from
/// DE441, asked on 24 December 2026. Jupiter to Neptune: the middle of the planet and
/// its moons.
#[rustfmt::skip]
const HORIZONS: [[f64; 6]; 9] = [
    [-3.991_350_126_604_693, 3.540_350_312_725_012, 0.074_594_718_178_262_21, -0.005_099_372_652_419_046, -0.005_298_151_322_023_849, 0.000_136_102_088_251_077_6], // Jupiter
    [9.120_719_959_429_772, 2.266_634_782_946_377, -0.402_536_277_152_518_9, -0.001_654_030_850_248_606, 0.005_399_382_194_025_046, -2.820_787_201_126_634e-05], // Saturn
    [8.604_630_194_873_007, 17.414_691_813_236_17, -0.046_890_735_837_609_36, -0.003_560_588_979_258_267, 0.001_555_904_477_486_941, 5.196_487_054_294_889e-05], // Uranus
    [29.820_431_826_553_37, 1.670_023_624_202_873, -0.721_599_956_137_728, -0.000_201_228_052_485_933_9, 0.003_149_537_033_321_096, -6.029_759_378_736_712e-05], // Neptune
    [0.068_641_697_605_006_59, -0.451_317_375_575_574_2, -0.043_179_120_068_153_5, 0.022_171_620_389_225_21, 0.005_672_314_007_044_796, -0.001_569_925_653_011_356], // Mercury
    [-0.561_359_063_733_635_5, 0.446_853_748_912_219_9, 0.038_531_300_127_587_18, -0.012_673_469_835_897_37, -0.015_927_446_754_860_5, 0.000_512_364_472_993_547_1], // Venus
    [-0.169_829_628_597_629_2, 0.968_567_000_878_125_1, -5.717_119_717_126_204e-05, -0.017_228_162_905_479_18, -0.003_030_489_842_189_599, 5.980_206_750_069_617e-07], // Earth
    [-0.172_208_449_213_871_6, 0.967_496_711_313_033_7, -0.000_267_655_614_620_352_3, -0.017_020_401_278_095_62, -0.003_568_721_980_060_503, -2.544_566_497_960_14e-05], // Moon
    [-1.024_376_958_261_713, 1.288_218_684_488_785, 0.052_113_393_590_159_56, -0.010_425_037_272_110_64, -0.007_517_927_993_924_311, 9.805_374_536_469_675e-05], // Mars
];

/// A start may be so many years from [`HORIZONS_DAY`]. Beyond that it takes too long to
/// get there, and the Moon would be anywhere on its orbit.
const FARTHEST_START: f64 = 150.0;

/// Everything on the day of the table.
fn on_horizons_day() -> System {
    let body = |(w, x): (World, [f64; 6])| {
        let speed = unit_days() / AU;
        Body {
            id: w.id(),
            look: w.look(),
            gm: w.gm(),
            radius: w.radius(),
            r: Vec3::new(x[0], x[1], x[2]) / AU,
            v: Vec3::new(x[3], x[4], x[5]) * speed,
        }
    };
    let all = World::ALL.into_iter().zip(HORIZONS).map(body);
    System::new(1.0, SUN_RADIUS, all.collect())
}

/// All planets and our Moon on the day `date`, brought there by the steps of a run.
pub fn all_on(date: f64) -> Vec<Body> {
    let mut all = on_horizons_day();
    let time = (date - HORIZONS_DAY) / unit_days();
    // Back in time is forward with all speeds turned round.
    let way = 1f64.copysign(time);
    all.list.iter_mut().for_each(|b| b.v = b.v * way);
    let (day, mut left) = (crate::whole::time(DAY), time.abs());
    while left > 0.0 {
        all.go(left.min(day));
        left -= day;
    }
    all.list.iter_mut().for_each(|b| b.v = b.v * way);
    all.list
}

/// The day that a run starts on which is to start on `date`.
pub fn day_of_start(date: f64) -> f64 {
    let far = FARTHEST_START * 365.25;
    date.clamp(HORIZONS_DAY - far, HORIZONS_DAY + far)
}

/// The made-up belt of `asteroids` in a solar system where everything is a body, on the
/// day `date` or as near to it as can be. Jupiter's companions are made around its real
/// place.
pub fn whole_on(seed: u64, asteroids: u64, date: f64) -> Start {
    let date = day_of_start(date);
    Start {
        whole: true,
        bodies: all_on(date),
        ..start_on(seed, asteroids, date)
    }
}

const EARTH_OVER_MOON: f64 = 81.300_57;

/// Size in au, how oval, tilt, mean longitude, longitude of the closest point and
/// of the ascending node in degrees; then what each changes by in a century.
type Row = ([f64; 6], [f64; 6]);

/// Table 1 of "Approximate Positions of the Planets", E. M. Standish, JPL,
/// <https://ssd.jpl.nasa.gov/planets/approx_pos.html>, as read on 22 December
/// 2026. Good from 1800 to 2050 to between 15″ and 10′, by its own account.
/// The third row is the middle of Earth and Moon.
#[rustfmt::skip]
const TABLE: [Row; 8] = [
    ([0.38709927, 0.20563593, 7.00497902, 252.25032350, 77.45779628, 48.33076593],
     [0.00000037, 0.00001906, -0.00594749, 149472.67411175, 0.16047689, -0.12534081]),
    ([0.72333566, 0.00677672, 3.39467605, 181.97909950, 131.60246718, 76.67984255],
     [0.00000390, -0.00004107, -0.00078890, 58517.81538729, 0.00268329, -0.27769418]),
    ([1.00000261, 0.01671123, -0.00001531, 100.46457166, 102.93768193, 0.0],
     [0.00000562, -0.00004392, -0.01294668, 35999.37244981, 0.32327364, 0.0]),
    ([1.52371034, 0.09339410, 1.84969142, -4.55343205, -23.94362959, 49.55953891],
     [0.00001847, 0.00007882, -0.00813131, 19140.30268499, 0.44441088, -0.29257343]),
    ([5.20288700, 0.04838624, 1.30439695, 34.39644051, 14.72847983, 100.47390909],
     [-0.00011607, -0.00013253, -0.00183714, 3034.74612775, 0.21252668, 0.20469106]),
    ([9.53667594, 0.05386179, 2.48599187, 49.95424423, 92.59887831, 113.66242448],
     [-0.00125060, -0.00050991, 0.00193609, 1222.49362201, -0.41897216, -0.28867794]),
    ([19.18916464, 0.04725744, 0.77263783, 313.23810451, 170.95427630, 74.01692503],
     [-0.00196176, -0.00004397, -0.00242939, 428.48202785, 0.40805281, 0.04240589]),
    ([30.06992276, 0.00859048, 1.77004347, -55.12002969, 44.96476227, 131.78422574],
     [0.00026291, 0.00005105, 0.00035372, 218.45945325, -0.32241464, -0.00508664]),
];

/// Noon on 1 January 2000.
const J2000: f64 = 2_451_545.0;
/// The table's century in which it holds: 1800 to 2050. An orbit keeps the shape
/// it has at the end of it, and only the place on it goes on.
const HOLDS: (f64, f64) = (-2.0, 0.5);

/// The Moon about Earth, on 1 January 2000 at noon: JPL's mean elements,
/// <https://ssd.jpl.nasa.gov/sats/elem/>. Kilometres, degrees, days and years;
/// the days in a month with one more digit from NASA's fact sheet on the Moon.
/// A mean ellipse is off by up to some 2° from the real Moon.
mod moon {
    pub const SIZE: f64 = 384_400.0;
    pub const OVAL: f64 = 0.0554;
    pub const TILT: f64 = 5.16;
    pub const NODE: f64 = 125.08;
    pub const CLOSEST: f64 = 318.15;
    pub const ANOMALY: f64 = 135.27;
    pub const MONTH: f64 = 27.3217;
    /// Years in which the closest point goes round once from the node, ahead,
    /// and the node, back.
    pub const CLOSEST_YEARS: f64 = 5.997;
    pub const NODE_YEARS: f64 = 18.600;
}

/// The sum of `x` degrees and `turns` turns, in radians within one turn.
fn angle(x: f64, turns: f64) -> f64 {
    (x / 360.0 + turns.fract()).rem_euclid(1.0) * TAU
}

/// Size in units of length, how oval, and the four angles of
/// [`ellipse`] in radians.
fn elements(row: usize, date: f64) -> (f64, f64, [f64; 4]) {
    let (at, by) = TABLE[row];
    let t = (date - J2000) / 36_525.0;
    let slow = t.clamp(HOLDS.0, HOLDS.1);
    let [a, e, tilt, mean, peri, node]: [f64; 6] =
        std::array::from_fn(|k| at[k] + by[k] * if k == 3 { 0.0 } else { slow });
    let angles = [
        tilt.to_radians(),
        node.to_radians(),
        peri.to_radians(),
        angle(mean, by[3] * t / 360.0),
    ];
    (a / AU, e, angles)
}

/// The Moon as seen from Earth.
fn moon_from_earth(date: f64) -> Vec3 {
    let days = date - J2000;
    let years = days / 365.25;
    let node = angle(moon::NODE, -years / moon::NODE_YEARS);
    let peri = angle(
        moon::NODE + moon::CLOSEST,
        years / moon::CLOSEST_YEARS - years / moon::NODE_YEARS,
    );
    let mean = angle(
        moon::NODE + moon::CLOSEST + moon::ANOMALY,
        days / moon::MONTH,
    );
    let tilt = moon::TILT.to_radians();
    ellipse(
        1.0,
        moon::SIZE / UNIT_KM,
        moon::OVAL,
        [tilt, node, peri, mean],
    )
    .0
}

/// Place, and for all but Earth and Moon speed, as if the Sun alone pulled.
fn state(world: World, date: f64) -> (Vec3, Vec3) {
    let row = match world {
        World::Mercury => 0,
        World::Venus => 1,
        World::Earth | World::Moon => 2,
        World::Mars => 3,
        World::Jupiter => 4,
        World::Saturn => 5,
        World::Uranus => 6,
        World::Neptune => 7,
    };
    let (a, e, angles) = elements(row, date);
    let (r, v) = ellipse(1.0 + world.gm(), a, e, angles);
    let share = match world {
        World::Earth => -1.0 / (1.0 + EARTH_OVER_MOON),
        World::Moon => EARTH_OVER_MOON / (1.0 + EARTH_OVER_MOON),
        _ => return (r, v),
    };
    (r + moon_from_earth(date) * share, v)
}

/// Where `world` is on the day `date`, by the table.
pub fn place(world: World, date: f64) -> Vec3 {
    state(world, date).0
}

/// Everything that pulls at an asteroid beside the Sun, on the day `date`:
/// place, speed and mass. Earth and Moon count as one, in their middle.
pub fn pulling(date: f64) -> [(Vec3, Vec3, f64); 8] {
    let earth = World::Earth.gm() + World::Moon.gm();
    let all = [
        (0, World::Mercury.gm()),
        (1, World::Venus.gm()),
        (2, earth),
        (3, World::Mars.gm()),
        (4, World::Jupiter.gm()),
        (5, World::Saturn.gm()),
        (6, World::Uranus.gm()),
        (7, World::Neptune.gm()),
    ];
    all.map(|(row, gm)| {
        let (a, e, angles) = elements(row, date);
        let (r, v) = ellipse(1.0 + gm, a, e, angles);
        (r, v, gm)
    })
}

/// The giants as bodies of a run of version 1 that starts on the day `date`.
pub fn giants(date: f64) -> Vec<Moon> {
    let one = |(id, w): (u32, World)| {
        let (r, v) = state(w, date);
        Moon {
            id,
            gm: w.gm(),
            r,
            v,
        }
    };
    (0..).zip(World::GIANTS).map(one).collect()
}

/// The made-up belt of `asteroids` with only the giants as bodies, where they are on the
/// day `date`: a run of version 1.
pub fn start_on(seed: u64, asteroids: u64, date: f64) -> Start {
    let (_, _, [_, _, _, jupiter]) = elements(4, date);
    Start {
        jupiter,
        date: Some(date),
        bodies: giants(date).iter().map(body).collect(),
        ..start(seed, asteroids)
    }
}

// ---------------------------------------------------------------- the calendar

/// Midnight before 1 January 1970, as a Julian date.
const UNIX: f64 = 2_440_587.5;

/// The present moment by this computer's clock, in universal time: elsewhere the
/// calendar may be a day before or behind. The table wants another time scale
/// that is about a minute ahead, in which Earth moves 2,000 km.
pub fn today() -> f64 {
    let now = std::time::SystemTime::now();
    let since = now.duration_since(std::time::UNIX_EPOCH);
    UNIX + since.map_or(0.0, |d| d.as_secs_f64()) / 86_400.0
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Year, month from 1 and day of a Julian date in today's calendar, carried on
/// without end both ways.
pub fn calendar(date: f64) -> (i64, u32, u32) {
    // Days since 1 March of the year 0, in eras of 400 years.
    let day = (date - UNIX).floor() as i64 + 719_468;
    let (era, day) = (day.div_euclid(146_097), day.rem_euclid(146_097));
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let first = (153 * month + 2) / 5;
    let (month, next) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };
    (
        year + era * 400 + next,
        month as u32,
        (day - first + 1) as u32,
    )
}

/// A date as a player reads it.
pub fn date_text(date: f64) -> String {
    let (y, m, d) = calendar(date);
    match y {
        1..100_000 => format!("{d} {} {y}", MONTHS[m as usize - 1]),
        ..=0 => format!("{d} {} {} BC", MONTHS[m as usize - 1], 1 - y),
        _ => format!("Year {y}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::belt::Heavies;

    /// 22 December 2026, 0 h.
    const DAY: f64 = 2_461_396.5;

    fn longitude(r: Vec3) -> f64 {
        r.y.atan2(r.x).to_degrees().rem_euclid(360.0)
    }

    /// The Sun stands at the winter solstice as seen from Earth on the day of the
    /// solstice, which is on 21 December 2026 at 20:50 UTC: Earth is at 90°,
    /// less what the equinox has moved since 2000 (0.37°).
    #[test]
    fn earth_is_where_the_seasons_say() {
        let solstice = place(World::Earth, 2_461_396.368);
        let off = longitude(solstice) - (90.0 - 26.97 * 0.013_969);
        assert!(off.abs() < 0.02, "{off}°");
        // Closest to the Sun in the first days of January.
        let far = |d: f64| place(World::Earth, d).norm();
        let near = (0..366).min_by(|&a, &b| far(DAY + a as f64).total_cmp(&far(DAY + b as f64)));
        assert!((10..17).contains(&near.unwrap()), "{near:?}");
        assert!((far(DAY + 12.0) * AU - 0.9833).abs() < 2e-4);
    }

    /// A full Moon on 24 December 2026 at 1:28 UTC: it stands opposite the Sun.
    #[test]
    fn the_moon_is_full_when_it_is() {
        let full = 2_461_398.561;
        let (earth, moon) = (place(World::Earth, full), place(World::Moon, full));
        let away = (moon - earth).norm() * UNIT_KM;
        assert!((360_000.0..406_000.0).contains(&away), "{away} km");
        let off = longitude(moon - earth) - longitude(earth);
        let off = (off + 180.0).rem_euclid(360.0) - 180.0;
        assert!(off.abs() < 3.0, "{off}°");
    }

    /// The planets keep their distances, and the giants set out along the
    /// table's own way.
    #[test]
    fn the_planets_are_on_their_orbits() {
        for (w, near, far) in [
            (World::Mercury, 0.307, 0.467),
            (World::Venus, 0.718, 0.729),
            (World::Earth, 0.983, 1.017),
            (World::Mars, 1.381, 1.667),
            (World::Jupiter, 4.95, 5.46),
            (World::Saturn, 9.0, 10.1),
            (World::Uranus, 18.2, 20.2),
            (World::Neptune, 29.7, 30.4),
        ] {
            for k in 0..40 {
                let r = place(w, DAY + k as f64 * 211.0).norm() * AU;
                assert!((near..far).contains(&r), "{w:?} at {r} au");
            }
        }
        // Two years on, stepped as the run does it, against the table.
        let mut h = Heavies::new(giants(DAY));
        while date_at(DAY, h.tick, 0.0) < DAY + 730.0 {
            h.step();
        }
        let then = date_at(DAY, h.tick, 0.0);
        for (m, w) in h.moons.list.iter().zip(World::GIANTS) {
            let off = (m.r - place(w, then)).norm() / m.r.norm();
            // The other giants pull too, and the table allows for that over
            // centuries only: 10′ are 0.003.
            assert!(off < 1.5e-3, "{w:?}: {off}");
        }
    }

    #[test]
    fn a_run_can_start_on_a_day() {
        let s = start_on(0, 1000, DAY);
        let r = cosmos_core::belt_run::Record::new(s.clone(), Default::default());
        assert!(r.is_ok(), "{r:?}");
        assert_eq!((s.bodies.len(), s.date), (4, Some(DAY)));
        let j = s.bodies[0].r;
        let off = (j.y.atan2(j.x) - s.jupiter).rem_euclid(TAU);
        assert!(off.min(TAU - off) < 0.1, "mean and true: {off}");
    }

    #[test]
    fn long_after_the_table_the_orbits_keep_their_shape() {
        for years in [1e3, 1e6, 1.9e8] {
            for w in World::DRAWN {
                let r = place(w, DAY + years * 365.25).norm() * AU;
                assert!((0.3..1.7).contains(&r), "{w:?} after {years}: {r}");
            }
        }
    }

    #[test]
    fn dates_are_read_as_we_write_them() {
        assert_eq!(calendar(J2000), (2000, 1, 1));
        assert_eq!(date_text(DAY), "22 December 2026");
        assert_eq!(date_text(DAY + 0.9), "22 December 2026");
        assert_eq!(date_text(DAY + 10.0), "1 January 2027");
        assert_eq!(calendar(UNIX), (1970, 1, 1));
        assert_eq!(calendar(2_451_604.0), (2000, 2, 29));
        assert_eq!(calendar(1_721_425.5), (1, 1, 1));
        assert_eq!(date_text(1_721_424.5), "31 December 1 BC");
        assert_eq!(date_text(DAY + 1e8), "Year 275817");
        // The unit of time: Jupiter's sidereal year is 4332.59 days.
        let (a, _, _) = elements(4, J2000);
        let year = TAU * (a * a * a / (1.0 + JUPITER)).sqrt() * unit_days();
        assert!((year - 4332.6).abs() < 1.0, "{year}");
    }
}
