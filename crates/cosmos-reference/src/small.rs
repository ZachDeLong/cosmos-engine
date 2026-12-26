//! The bodies of small worlds: how large they are each way, how they turn, how bright
//! they are and of what colour. Where they go is in [`crate::named`].
//!
//! Each number is from who measured it, and [`Seen`] says how well anybody has seen
//! the place. Sources: JPL's database of small bodies (asked on 25 December 2026) for
//! brightness, colour and days; the IAU's report of 2015 for the poles of Ceres, Vesta
//! and Pluto; DAMIT's shape models (CC BY 4.0) for how Pallas and Hygiea turn; and the papers
//! named at [`WORLDS`].

use cosmos_core::Vec3;

/// How well a world was ever seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    /// A spacecraft was there, and there is a map.
    Mapped,
    /// A spacecraft flew past or was there, and this program has no map of it: only the
    /// three axes are carried.
    Flown,
    /// Large telescopes on Earth saw its shape, and little on it.
    Shape,
    /// How long it is each way is known, from stars that it passed in front of or from how
    /// its light changes. Nobody saw it.
    Axes,
    /// It was never more than a dot: only its size, brightness and colour are known.
    Dot,
}

/// How it turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spin {
    /// As the IAU has it: right ascension and declination of the north pole, the angle of
    /// the prime meridian at J2000, all in degrees, and by how much that grows in a day.
    Known([f64; 4]),
    /// As DAMIT has it: ecliptic longitude and latitude of the pole in degrees, hours for
    /// a turn, the day on which the angle was zero, and how far the longest axis is turned
    /// from where the model counts from (`cosmos-viewer/examples/small_shapes.rs`).
    Model([f64; 5]),
    /// Right ascension and declination of the pole in degrees, and hours for a turn. Which
    /// side it shows when is ours.
    Pole([f64; 3]),
    /// The same by the pole's ecliptic longitude and latitude.
    Ecliptic([f64; 3]),
    /// Hours for a turn, below zero if it turns backwards. Where its pole points is not known.
    Hours(f64),
}

/// What a world is of, for what is made up on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// Rock and dust, old and full of craters.
    Rock,
    /// Fresh frost over ice: bright, even and smooth.
    Frost,
    /// A heap of boulders and gravel, with few craters.
    Rubble,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Small {
    pub name: &'static str,
    /// Half its axes in kilometres: through longitude 0, through 90° east, and through
    /// its north pole.
    pub axes: [f64; 3],
    pub spin: Spin,
    /// How much of the light it throws back when the Sun is behind who looks.
    pub albedo: f64,
    /// Magnitudes by which it is fainter in blue than in green. The Sun has 0.653.
    pub blue: f64,
    pub seen: Seen,
    pub ground: Ground,
    pub form: Form,
}

/// A part of a body, in kilometres: where its middle is from the body's, and half its axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lobe {
    pub at: [f64; 3],
    pub axes: [f64; 3],
}

/// What it looks like as a whole, before anything smaller. `ball`: the radius in kilometres
/// of a ball of its volume, where three axes do not say it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// As its three axes, or as [`Seen::Shape`] has it.
    Egg,
    /// A spinning top. The axes are its full width each way. How far it falls away beside the
    /// ridge on its equator follows from its volume. `wide`: how far in radians from the
    /// equator most of that is done. `corners`: how far the ridge itself is off a circle, as a
    /// square with round corners.
    Top { wide: f64, corners: f64, ball: f64 },
    /// Bodies that touch, or that look like it. The place where they do is the middle, so that
    /// all of the ground is seen from there. `melt`: how many kilometres wide they run into
    /// each other. `measured`: whether someone who saw it gave the lobes, or we set them after
    /// pictures within the measured length each way.
    Lobes {
        parts: &'static [Lobe],
        melt: f64,
        ball: f64,
        measured: bool,
    },
}

const fn lobe(at: [f64; 3], axes: [f64; 3]) -> Lobe {
    Lobe { at, axes }
}

const fn lobes(parts: &'static [Lobe], melt: f64, ball: f64, measured: bool) -> Form {
    Form::Lobes {
        parts,
        melt,
        ball,
        measured,
    }
}

/// Porter and others 2026 (arXiv:2605.30069): the larger lobe is flat, the smaller one nearly
/// round. The neck is some 7 km across (arXiv:2103.10780).
const ARROKOTH: Form = lobes(
    &[
        lobe([-9.75, 0.0, 0.0], [10.07, 9.919, 6.863]),
        lobe([7.19, 0.0, 0.0], [7.52, 7.189, 6.8125]),
    ],
    1.6,
    9.948,
    true,
);
/// Marchis and others 2021 (arXiv:2108.07207), table 4. They give the neck only a length and
/// a volume; how thick it is follows from that.
const KLEOPATRA: Form = lobes(
    &[
        lobe([-69.9, 0.0, 0.2], [59.0, 47.0, 33.0]),
        lobe([79.8, -0.5, -0.9], [63.0, 39.5, 30.5]),
        lobe([3.0, 0.0, 0.0], [85.0, 33.5, 28.5]),
    ],
    16.0,
    59.4,
    true,
);
/// Two lobes of 220 to 183 (Marchis and others 2014, arXiv:1402.7336), within the dumb-bell of
/// Descamps 2015 (arXiv:1410.7962).
const HEKTOR: Form = lobes(
    &[
        lobe([-95.0, 0.0, 0.0], [155.0, 79.0, 73.0]),
        lobe([125.0, 0.0, 0.0], [129.0, 68.0, 64.0]),
    ],
    25.0,
    112.5,
    false,
);
/// Head and body. Lowry and others 2014 give two bodies for its weight (490 x 310 x 260 and
/// 230 x 200 x 180 m) that are thicker than what was seen (535 x 294 x 209 m).
const ITOKAWA: Form = lobes(
    &[
        lobe([-0.066, 0.0, 0.0], [0.2015, 0.147, 0.1045]),
        lobe([0.162, 0.03, 0.004], [0.1055, 0.104, 0.094]),
    ],
    0.04,
    0.165,
    false,
);
const TOUTATIS: Form = lobes(
    &[
        lobe([-0.75, 0.0, 0.0], [1.625, 1.2, 0.96]),
        lobe([1.35, 0.12, 0.05], [1.0, 0.82, 0.78]),
    ],
    0.25,
    1.35,
    false,
);
const DONALDJOHANSON: Form = lobes(
    &[
        lobe([-1.55, 0.0, 0.0], [2.85, 2.2, 1.55]),
        lobe([2.55, 0.0, 0.0], [1.85, 1.65, 1.4]),
    ],
    0.6,
    2.4,
    false,
);
/// Bent, and hollow on the side of the crater Psyche.
const EROS: Form = lobes(
    &[
        lobe([-7.2, -1.2, 0.0], [10.0, 4.6, 5.5]),
        lobe([7.4, -1.0, 0.0], [9.8, 4.6, 5.4]),
        lobe([0.0, 0.8, 0.0], [9.0, 4.8, 5.5]),
    ],
    2.0,
    8.42,
    false,
);
const IDA: Form = lobes(
    &[
        lobe([-12.0, 0.0, 0.0], [17.9, 12.7, 9.3]),
        lobe([13.4, -1.0, 0.3], [16.5, 11.2, 9.0]),
    ],
    5.0,
    16.0,
    false,
);

/// How bright these are was worked out from their size and how bright they are from here:
/// JPL's number belongs to another size.
pub const BRIGHTNESS_WORKED_OUT: [&str; 3] = ["Toutatis", "Donaldjohanson", "Hektor"];

/// Nobody was found who measured how blue these are. They have the mean of the others of
/// their kind in this table: 0.854 for stony ones (Juno, Ida, Eros, Gaspra), 0.685 for dark
/// ones (Ceres, Hygiea, Sylvia, Davida, Interamnia, Bennu, Hilda).
pub const COLOUR_BY_KIND: [&str; 8] = [
    "Mathilde",
    "Eurybates",
    "Donaldjohanson",
    "Ryugu",
    "Toutatis",
    "Didymos",
    "Dinkinesh",
    "Apophis",
];

/// Noon on 1 January 2000.
const J2000: f64 = 2_451_545.0;

/// Where each number is from is in `research/notes/small-worlds.md`, with what was not found.
/// In short, and if nothing else is said JPL's database:
/// - Vesta's axes: an ellipsoid through the heights that Dawn measured, within 8%. Ceres' and
///   Pluto's: the IAU's.
/// - Pallas, Hygiea, Juno, Psyche, Sylvia, Davida, Interamnia, Phaethon: ellipsoids through
///   DAMIT's models. Poles of Lutetia, Ida, Eros, Gaspra and Itokawa: the IAU.
/// - Mathilde: Veverka and others 1999. Patroclus: Buie and others 2015, without its
///   companion. Chariklo: Morgado and others 2021 (arXiv:2107.07904). Haumea:
///   arXiv:2605.28636. Quaoar: arXiv:2610.30494, brightness arXiv:2607.06450. Makemake:
///   Brown 2013 (arXiv:1304.1041). Eris: Sicardy and others 2011.
/// - Donaldjohanson: Marchi and others 2026. Dinkinesh: Levison and others 2024
///   (arXiv:2406.19337). Didymos: Barnouin and others 2024. Toutatis: radar and Chang'e-2
///   (arXiv:1312.4329). Hektor: Descamps 2015, made as large as JPL has it.
/// - Colours beyond Jupiter: Hainaut and others 2012 (arXiv:1209.1896), but Arrokoth's from
///   how steep its spectrum is (Grundy and others 2020, arXiv:2002.06720: 27.5% per 100 nm)
///   and Gonggong's from Wikipedia. Itokawa's: a talk of 2001 from Mitaka.
/// - Brightness of Toutatis, Donaldjohanson and Hektor: worked out from their size and how
///   bright they are from here, because JPL's belongs to another size.
/// - Apophis: Pravec and others 2014, from how it tumbles. It turns about one axis here.
/// - Not found: colours of [`COLOUR_BY_KIND`]; the lobes where [`Form::Lobes`] says so.
#[rustfmt::skip]
pub const WORLDS: [Small; 40] = [
    Small { name: "Ceres", axes: [487.3, 487.3, 446.0],
        spin: Spin::Known([291.418, 66.764, 170.650, 952.1532]),
        albedo: 0.090, blue: 0.713, seen: Seen::Mapped, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Pallas", axes: [286.0, 266.7, 221.2],
        spin: Spin::Model([42.0, -15.0, 7.81322, 2_433_827.771_54, 5.7]),
        albedo: 0.155, blue: 0.635, seen: Seen::Shape, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Vesta", axes: [284.6, 277.7, 225.8],
        spin: Spin::Known([309.031, 42.235, 285.39, 1_617.332_942_8]),
        albedo: 0.4228, blue: 0.782, seen: Seen::Mapped, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Hygiea", axes: [224.7, 214.4, 212.0],
        spin: Spin::Model([307.0, -29.0, 13.825_59, 2_434_742.0, 93.8]),
        albedo: 0.0717, blue: 0.696, seen: Seen::Shape, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Pluto", axes: [1188.3, 1188.3, 1188.3],
        spin: Spin::Known([132.993, -6.163, 302.695, 56.362_522_5]),
        albedo: 0.60, blue: 0.867, seen: Seen::Mapped, ground: Ground::Frost, form: Form::Egg },
    Small { name: "Eris", axes: [1163.0, 1163.0, 1163.0],
        spin: Spin::Hours(378.86),
        albedo: 0.96, blue: 0.805, seen: Seen::Dot, ground: Ground::Frost, form: Form::Egg },
    Small { name: "Juno", axes: [141.9, 123.5, 107.0],
        spin: Spin::Model([105.0, 21.0, 7.209_53, 2_434_752.779_32, 151.9]),
        albedo: 0.214, blue: 0.824, seen: Seen::Shape, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Psyche", axes: [139.8, 118.9, 82.3],
        spin: Spin::Model([36.0, -10.0, 4.195_948, 2_457_357.447_2, 9.2]),
        albedo: 0.1203, blue: 0.729, seen: Seen::Shape, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Sylvia", axes: [173.0, 119.6, 97.8],
        spin: Spin::Model([72.0, 68.0, 5.183_641, 2_443_750.0, 6.8]),
        albedo: 0.046, blue: 0.71, seen: Seen::Shape, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Davida", axes: [160.4, 133.2, 115.6],
        spin: Spin::Model([300.0, 26.0, 5.129_365, 2_434_475.7, 68.7]),
        albedo: 0.076, blue: 0.717, seen: Seen::Shape, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Interamnia", axes: [163.7, 157.6, 139.3],
        spin: Spin::Model([87.0, 63.0, 8.712_337, 2_440_449.0, 16.2]),
        albedo: 0.078, blue: 0.645, seen: Seen::Shape, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Phaethon", axes: [3.548, 3.181, 2.691],
        spin: Spin::Model([318.0, -47.0, 3.603_957, 2_447_808.0, 73.0]),
        albedo: 0.1066, blue: 0.587, seen: Seen::Shape, ground: Ground::Rubble, form: Form::Egg },
    Small { name: "Lutetia", axes: [61.037, 50.948, 37.833],
        spin: Spin::Known([52.0, 12.0, 94.0, 1_057.751_5]),
        albedo: 0.19, blue: 0.686, seen: Seen::Flown, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Ida", axes: [29.9, 12.7, 9.3],
        spin: Spin::Known([168.76, -87.12, 274.05, 1_864.628_007]),
        albedo: 0.262, blue: 0.802, seen: Seen::Flown, ground: Ground::Rock, form: IDA },
    Small { name: "Mathilde", axes: [33.0, 24.0, 23.0],
        spin: Spin::Hours(417.7),
        albedo: 0.047, blue: 0.685, seen: Seen::Flown, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Eros", axes: [17.2, 5.6, 5.6],
        spin: Spin::Known([11.35, 17.22, 326.07, 1_639.388_647_45]),
        albedo: 0.25, blue: 0.921, seen: Seen::Flown, ground: Ground::Rock, form: EROS },
    Small { name: "Gaspra", axes: [9.301, 5.366, 4.548],
        spin: Spin::Known([9.47, 26.7, 83.67, 1_226.911_485]),
        albedo: 0.246, blue: 0.87, seen: Seen::Flown, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Itokawa", axes: [0.2675, 0.147, 0.1045],
        spin: Spin::Known([90.53, -66.3, 0.0, 712.143]),
        albedo: 0.27, blue: 0.89, seen: Seen::Flown, ground: Ground::Rubble, form: ITOKAWA },
    Small { name: "Toutatis", axes: [2.375, 1.2, 0.96],
        spin: Spin::Hours(176.0),
        albedo: 0.19, blue: 0.854, seen: Seen::Flown, ground: Ground::Rubble, form: TOUTATIS },
    Small { name: "Donaldjohanson", axes: [4.4, 2.2, 1.55],
        spin: Spin::Hours(252.6),
        albedo: 0.056, blue: 0.685, seen: Seen::Flown, ground: Ground::Rock, form: DONALDJOHANSON },
    Small { name: "Dinkinesh", axes: [0.40, 0.40, 0.35],
        spin: Spin::Hours(-3.7387),
        albedo: 0.27, blue: 0.854, seen: Seen::Flown, ground: Ground::Rubble, form: Form::Top { wide: 0.26, corners: 0.0, ball: 0.3595 } },
    Small { name: "Didymos", axes: [0.4390, 0.4214, 0.3126],
        spin: Spin::Hours(2.2593),
        albedo: 0.15, blue: 0.854, seen: Seen::Flown, ground: Ground::Rubble, form: Form::Top { wide: 0.19, corners: 0.0, ball: 0.3805 } },
    Small { name: "Bennu", axes: [0.2675, 0.2567, 0.2412],
        spin: Spin::Known([85.4522, -60.3678, 0.0, 2_011.145_7]),
        albedo: 0.044, blue: 0.64, seen: Seen::Flown, ground: Ground::Rubble, form: Form::Top { wide: 0.60, corners: 0.05, ball: 0.2422 } },
    Small { name: "Ryugu", axes: [0.502, 0.502, 0.438],
        spin: Spin::Known([96.3956, -66.3937, 0.0, 1131.98]),
        albedo: 0.045, blue: 0.685, seen: Seen::Flown, ground: Ground::Rubble, form: Form::Top { wide: 0.50, corners: 0.0, ball: 0.448 } },
    Small { name: "Arrokoth", axes: [17.273, 9.919, 6.911],
        spin: Spin::Pole([319.37, -25.588, 15.938]),
        albedo: 0.21, blue: 1.04, seen: Seen::Flown, ground: Ground::Frost, form: ARROKOTH },
    Small { name: "Kleopatra", axes: [135.0, 47.0, 33.0],
        spin: Spin::Ecliptic([74.1, 21.6, 5.385_282]),
        albedo: 0.1164, blue: 0.713, seen: Seen::Shape, ground: Ground::Rock, form: KLEOPATRA },
    Small { name: "Hektor", axes: [251.0, 79.0, 73.0],
        spin: Spin::Ecliptic([332.0, -32.0, 6.920_508]),
        albedo: 0.041, blue: 0.776, seen: Seen::Axes, ground: Ground::Rock, form: HEKTOR },
    Small { name: "Patroclus", axes: [63.5, 58.5, 49.0],
        spin: Spin::Hours(102.8),
        albedo: 0.047, blue: 0.677, seen: Seen::Axes, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Chariklo", axes: [143.8, 135.2, 99.1],
        spin: Spin::Pole([151.03, 41.60, 7.004]),
        albedo: 0.037, blue: 0.802, seen: Seen::Axes, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Hilda", axes: [85.3, 85.3, 85.3],
        spin: Spin::Hours(5.9585),
        albedo: 0.0618, blue: 0.669, seen: Seen::Dot, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Achilles", axes: [65.0, 65.0, 65.0],
        spin: Spin::Hours(7.306),
        albedo: 0.043, blue: 0.755, seen: Seen::Dot, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Chiron", axes: [83.0, 83.0, 83.0],
        spin: Spin::Hours(5.918),
        albedo: 0.15, blue: 0.704, seen: Seen::Dot, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Eurybates", axes: [31.9, 31.9, 31.9],
        spin: Spin::Hours(8.711),
        albedo: 0.052, blue: 0.685, seen: Seen::Dot, ground: Ground::Rock, form: Form::Egg },
    Small { name: "Apophis", axes: [0.2219, 0.1532, 0.1445],
        spin: Spin::Ecliptic([250.0, -75.0, 30.56]),
        albedo: 0.35, blue: 0.854, seen: Seen::Axes, ground: Ground::Rubble, form: Form::Egg },
    Small { name: "Haumea", axes: [1061.0, 844.0, 514.0],
        spin: Spin::Hours(3.9154),
        albedo: 0.51, blue: 0.631, seen: Seen::Axes, ground: Ground::Frost, form: Form::Egg },
    Small { name: "Makemake", axes: [717.0, 717.0, 711.0],
        spin: Spin::Hours(22.8266),
        albedo: 0.81, blue: 0.828, seen: Seen::Dot, ground: Ground::Frost, form: Form::Egg },
    Small { name: "Quaoar", axes: [620.7, 546.5, 511.5],
        spin: Spin::Hours(8.84),
        albedo: 0.125, blue: 0.958, seen: Seen::Axes, ground: Ground::Frost, form: Form::Egg },
    Small { name: "Sedna", axes: [497.5, 497.5, 497.5],
        spin: Spin::Hours(10.273),
        albedo: 0.32, blue: 1.131, seen: Seen::Dot, ground: Ground::Frost, form: Form::Egg },
    Small { name: "Orcus", axes: [458.0, 458.0, 458.0],
        spin: Spin::Hours(13.188),
        albedo: 0.23, blue: 0.664, seen: Seen::Dot, ground: Ground::Frost, form: Form::Egg },
    Small { name: "Gonggong", axes: [615.0, 615.0, 615.0],
        spin: Spin::Hours(22.4),
        albedo: 0.14, blue: 1.38, seen: Seen::Dot, ground: Ground::Frost, form: Form::Egg },
];

pub fn find(name: &str) -> Option<&'static Small> {
    WORLDS.iter().find(|w| w.name == name)
}

/// A number from 0 to 1 that belongs to a name.
fn dice(name: &str, salt: u64) -> f64 {
    let mut h = 0xcbf2_9ce4_8422_2325 ^ salt.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    for b in name.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    ((h ^ (h >> 27)) >> 11) as f64 / (1u64 << 53) as f64
}

impl Small {
    /// The radius of a ball of the same volume, in kilometres.
    pub fn radius_km(&self) -> f64 {
        match self.form {
            Form::Egg => self.axes.iter().product::<f64>().cbrt(),
            Form::Top { ball, .. } | Form::Lobes { ball, .. } => ball,
        }
    }

    /// Radians that it turns in a day: below zero to the west.
    pub fn pace(&self) -> f64 {
        match self.spin {
            Spin::Known([.., by]) => by.to_radians(),
            Spin::Model([_, _, hours, ..])
            | Spin::Pole([.., hours])
            | Spin::Ecliptic([.., hours])
            | Spin::Hours(hours) => std::f64::consts::TAU * 24.0 / hours,
        }
    }

    /// Its axes on the day `date` along the ecliptic of J2000: through longitude 0 and
    /// through 90° east on its equator, and through its north pole. Where nobody knows
    /// the pole it is one that belongs to the name, not far from upright.
    pub fn turned(&self, date: f64) -> [Vec3; 3] {
        // Whole turns first, so that no digits are lost.
        let since = |day: f64, by: f64| ((date - day) * by).rem_euclid(360.0);
        match self.spin {
            Spin::Known([ra, dec, at, by]) => {
                crate::turning::axes_of([ra, dec, at + since(J2000, by)])
            }
            Spin::Model([lon, lat, hours, day, turn]) => {
                upright(lon, lat, turn + since(day, 8640.0 / hours))
            }
            Spin::Pole([ra, dec, hours]) => {
                let at = 360.0 * dice(self.name, 3) + since(J2000, 8640.0 / hours);
                crate::turning::axes_of([ra, dec, at])
            }
            Spin::Ecliptic([lon, lat, hours]) => {
                let at = 360.0 * dice(self.name, 3);
                upright(lon, lat, at + since(J2000, 8640.0 / hours))
            }
            Spin::Hours(hours) => {
                let lon = 360.0 * dice(self.name, 1);
                let lat = 40.0 + 45.0 * dice(self.name, 2);
                let at = 360.0 * dice(self.name, 3);
                upright(lon, lat, at + since(J2000, 8640.0 / hours))
            }
        }
    }

    /// Its colour as light, its mean brightness as `mean`: from how much fainter it is in
    /// blue than the Sun. Red is not in the table; on such ground it goes the other way by
    /// two thirds as much.
    ///
    /// Everybody knows Arrokoth in the red of New Horizons' pictures, which is much stronger
    /// than what was measured: red to green to blue as 2.45 to 1 to 0.5 against 1.25 to 1 to
    /// 0.7. It is drawn half way between, and its card says so.
    pub fn tint(&self, mean: f32) -> [f32; 3] {
        let off = (self.blue - 0.653) as f32;
        let c = match self.name {
            "Arrokoth" => [1.75, 1.0, 0.60],
            _ => [10f32.powf(0.4 * 0.65 * off), 1.0, 10f32.powf(-0.4 * off)],
        };
        let y = 0.21 * c[0] + 0.72 * c[1] + 0.07 * c[2];
        c.map(|c| c * mean / y)
    }

    /// How bright it is drawn: the maps of the planets' moons, set by eye beside Voyager's,
    /// Galileo's and Cassini's pictures, follow the root of what was measured. Then two
    /// worlds side by side differ less than in truth, as on film, and in the right order.
    pub fn light(&self) -> f32 {
        0.40 * (self.albedo as f32).sqrt()
    }
}

/// Axes for a pole at an ecliptic longitude and latitude and a turn about it, in degrees
/// (Kaasalainen and others 2001, as DAMIT's documentation has it).
fn upright(lon: f64, lat: f64, turn: f64) -> [Vec3; 3] {
    let (sl, cl) = lon.to_radians().sin_cos();
    let (sb, cb) = (90.0 - lat).to_radians().sin_cos();
    let (st, ct) = turn.to_radians().sin_cos();
    // Turned about z, then leaned over y, then turned about z.
    let of = |x: f64, y: f64, z: f64| {
        let (x, y) = (x * ct - y * st, x * st + y * ct);
        let (x, z) = (x * cb + z * sb, z * cb - x * sb);
        Vec3::new(x * cl - y * sl, x * sl + y * cl, z)
    };
    [of(1.0, 0.0, 0.0), of(0.0, 1.0, 0.0), of(0.0, 0.0, 1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::named;

    const DAY: f64 = 2_461_399.5;

    /// Both tables say the same size, and every name is one that can be flown to.
    #[test]
    fn they_are_as_large_as_the_list_of_names_says() {
        for w in &WORLDS {
            let f = named::FACTS.iter().find(|f| f.name == w.name).unwrap();
            let by = w.radius_km() / f.radius_km;
            // By this much it would be drawn larger or smaller than it is.
            assert!((by - 1.0).abs() < 0.01, "{}: {by}", w.name);
        }
    }

    /// The axes stand upright on each other, and a day later the body has turned as far as
    /// it turns in a day.
    #[test]
    fn they_turn_about_their_poles() {
        for w in &WORLDS {
            let ([x, y, z], [a, ..]) = (w.turned(DAY), w.turned(DAY + 0.01));
            for (p, q, is) in [(x, y, 0.0), (y, z, 0.0), (x, x, 1.0), (z, z, 1.0)] {
                assert!((p.dot(q) - is).abs() < 1e-12, "{}", w.name);
            }
            assert!((x.cross(y) - z).norm() < 1e-12);
            let turned = a.dot(y).atan2(a.dot(x));
            let want = w.pace() * 0.01;
            let off = (turned - want + 9.0 * std::f64::consts::PI)
                .rem_euclid(std::f64::consts::TAU)
                - std::f64::consts::PI;
            assert!(off.abs() < 1e-6, "{}: {turned} {want}", w.name);
        }
    }

    /// DAMIT's pole of Pallas and the IAU's, which is 33° -3° by right ascension and
    /// declination, are the same within what is known.
    #[test]
    fn two_who_measured_the_pole_of_pallas_agree() {
        let [_, _, z] = find("Pallas").unwrap().turned(DAY);
        let [_, _, iau] = crate::turning::axes_of([33.0, -3.0, 0.0]);
        assert!(z.dot(iau).acos().to_degrees() < 14.0);
    }

    /// Bright ones are bright, and none is brighter than snow.
    #[test]
    fn brightness_keeps_its_order() {
        let light = |n: &str| find(n).unwrap().light();
        assert!(light("Eris") < 0.45 && light("Eris") > light("Pluto"));
        assert!(light("Pluto") > light("Vesta") && light("Vesta") > light("Pallas"));
        assert!(light("Pallas") > light("Ceres") && light("Ceres") > light("Hygiea"));
        let [r, g, b] = find("Vesta").unwrap().tint(0.3);
        assert!(r > g && g > b && b > 0.8 * g);
    }
}
