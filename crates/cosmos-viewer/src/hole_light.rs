//! The light of what is near a black hole: how hot a thin disc is, from the
//! hole's mass, its spin and how much falls in, and what colour and brightness
//! something so hot has for an eye.
//!
//! The disc is that of Novikov and Thorne 1973 and Page and Thorne 1974: flat,
//! opaque, always fed at the same rate, on circles that only the hole's gravity
//! holds, with nothing that pulls at its inner edge. That edge is the last stable
//! circle.

use super::eye::Spin;
use glam::{DVec3, Vec4};
use std::sync::OnceLock;

// ------------------------------------------------------------------ colour

/// The curves of the CIE's standard observer of 1931, every 5 nm from 380 to
/// 780. See `assets/CIE.md`.
const CURVES: &str = include_str!("../assets/cie-1931.csv");

fn curves() -> &'static [[f64; 4]] {
    static ALL: OnceLock<Vec<[f64; 4]>> = OnceLock::new();
    ALL.get_or_init(|| {
        let line = |line: &str| {
            let mut all = line.split(',').map(|x| x.parse().expect("a number"));
            std::array::from_fn(|_| all.next().expect("four numbers"))
        };
        CURVES.lines().map(line).collect()
    })
}

/// Exact since 2019: Planck's constant, the speed of light, Boltzmann's constant.
const H: f64 = 6.626_070_15e-34;
const C: f64 = 299_792_458.0;
const K: f64 = 1.380_649e-23;
/// What a black body sends out from each square metre is this times the fourth
/// power of its temperature.
pub const SIGMA: f64 = 5.670_374_419e-8;

/// How a black body looks: CIE XYZ, with Y in candela per square metre.
pub fn black_body_xyz(kelvin: f64) -> DVec3 {
    let mut sum = DVec3::ZERO;
    for [nm, x, y, z] in curves() {
        let long = nm * 1e-9;
        let power = 2.0 * H * C * C / long.powi(5) / (H * C / (long * K * kelvin)).exp_m1();
        sum += DVec3::new(*x, *y, *z) * power;
    }
    // Lumens in a watt at 555 nm, and the curves' step in metres.
    sum * 683.002 * 5e-9
}

pub const Y: DVec3 = DVec3::new(0.2126, 0.7152, 0.0722);

/// The same in linear sRGB with a brightness of 1, and its true brightness in
/// candela per square metre. A colour that no screen can show loses what is
/// negative of it.
pub fn black_body(kelvin: f64) -> (DVec3, f64) {
    let xyz = black_body_xyz(kelvin);
    let rgb = DVec3::new(
        xyz.dot(DVec3::new(3.240_454_2, -1.537_138_5, -0.498_531_4)),
        xyz.dot(DVec3::new(-0.969_266_0, 1.876_010_8, 0.041_556_0)),
        xyz.dot(DVec3::new(0.055_643_4, -0.204_025_9, 1.057_225_2)),
    )
    .max(DVec3::ZERO);
    (rgb / rgb.dot(Y).max(1e-300), xyz.y)
}

const COLOURS: usize = 1024;
const COLDEST: f64 = 500.0;
const HOTTEST: f64 = 1e7;

/// Colours of brightness 1 and the logarithm of the true brightness, for the
/// shader.
pub fn colours() -> Vec<Vec4> {
    (0..COLOURS)
        .map(|i| {
            let x = i as f64 / (COLOURS - 1) as f64;
            let (c, y) = black_body(COLDEST * (HOTTEST / COLDEST).powf(x));
            c.as_vec3().extend(y.max(1e-30).ln() as f32)
        })
        .collect()
}

/// Brightness of something as hot as this, in candela per square metre. Above the
/// end of `colours` it grows as the temperature.
pub fn brightness(kelvin: f64) -> f64 {
    black_body_xyz(kelvin.min(HOTTEST)).y * (kelvin / HOTTEST).max(1.0)
}

/// The same for the strongest of a screen's three colours: a blue light needs more
/// room than its brightness says.
pub fn strongest(kelvin: f64) -> f64 {
    static ALL: OnceLock<Vec<f64>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let one = |c: &Vec4| f64::from(c.w) + f64::from(c.truncate().max_element()).ln();
        colours().iter().map(one).collect()
    });
    let x = (kelvin / COLDEST).max(1.0).ln() / (HOTTEST / COLDEST).ln() * (COLOURS - 1) as f64;
    let k = (x as usize).min(COLOURS - 2);
    // Hotter than the table goes the last piece of it goes on.
    (all[k] + (all[k + 1] - all[k]) * (x - k as f64)).exp()
}

/// Light of a star of magnitude 0 (V) where it arrives, in lux, above the air.
pub const MAGNITUDE_0: f64 = 2.54e-6;

// ------------------------------------------------------------------ the disc

/// What a thin disc sends out from each piece of each face, times 4 pi, for
/// matter that falls in at a rate of 1, with the hole's mass and the speed of
/// light 1: equation 15n of Page and Thorne 1974, over the radius.
pub fn flux(spin: Spin, r: f64) -> f64 {
    let a = spin.a;
    let (x, x0) = (r.sqrt(), spin.last_circle().sqrt());
    if x <= x0 {
        return 0.0;
    }
    // Where x³ - 3 x + 2 a is 0.
    let third = std::f64::consts::PI / 3.0;
    let part = a.acos() / 3.0;
    let roots = [
        2.0 * (part - third).cos(),
        2.0 * (part + third).cos(),
        -2.0 * part.cos(),
    ];
    let mut sum = x - x0 - 1.5 * a * (x / x0).ln();
    for k in 0..3 {
        let (one, two, three) = (roots[k], roots[(k + 1) % 3], roots[(k + 2) % 3]);
        // Without spin one of them is 0, and so is its share.
        if one.abs() > 1e-9 {
            let share = 3.0 * (one - a).powi(2) / (one * (one - two) * (one - three));
            sum -= share * ((x - one) / (x0 - one)).ln();
        }
    }
    let below = x * x * (x * x * x - 3.0 * x + 2.0 * a);
    1.5 * sum.max(0.0) / below / r
}

/// The Sun's mass as a length, G M / c², in metres, and its power of that name in
/// watts: the light that would push away what falls on one solar mass.
pub const SUN: f64 = 1_476.625;
const SUN_KG: f64 = 1.988_41e30;
/// 4 pi G M m c / sigma for hydrogen.
pub const EDDINGTON: f64 = 1.257_1e31;
const YEAR: f64 = 3.155_76e7;

/// How much falls in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fed {
    /// So much that the disc would shine with this share of the Eddington light.
    Eddington(f64),
    /// In solar masses a year.
    SunsAYear(f64),
}

/// The hole and its food, apart from its spin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matter {
    pub suns: f64,
    pub fed: Fed,
}

impl Matter {
    /// What a disc makes of the mass that falls through it: the share that is
    /// bound on the last circle. A few percent of that light fall into the hole.
    pub fn yields(spin: Spin) -> f64 {
        let x = spin.last_circle().sqrt();
        let a = spin.a;
        let energy =
            (x * x * x - 2.0 * x + a) / (x.powf(1.5) * (x * x * x - 3.0 * x + 2.0 * a).sqrt());
        1.0 - energy
    }

    /// Kilograms a second.
    pub fn rate(&self, spin: Spin) -> f64 {
        match self.fed {
            Fed::Eddington(share) => share * EDDINGTON * self.suns / (Self::yields(spin) * C * C),
            Fed::SunsAYear(x) => x * SUN_KG / YEAR,
        }
    }

    /// Light of the disc over the Eddington light.
    pub fn eddington(&self, spin: Spin) -> f64 {
        self.rate(spin) * C * C * Self::yields(spin) / (EDDINGTON * self.suns)
    }

    /// How hot the disc would be at some radius if it shone as a black body.
    pub fn kelvin(&self, spin: Spin, r: f64) -> f64 {
        let area = 4.0 * std::f64::consts::PI * (self.suns * SUN).powi(2);
        (self.rate(spin) * C * C / area * flux(spin, r) / SIGMA)
            .sqrt()
            .sqrt()
    }

    /// G M / c³ in seconds: one unit of time.
    pub fn second(&self) -> f64 {
        self.suns * SUN / C
    }
}

/// How much hotter than that its light looks: electrons in its upper layers pass
/// on light from deeper down, more of it the hotter the disc is. It is fainter by
/// the fourth power of this. Done and others 2012 (arXiv:1107.5429), equations 1
/// and 2.
pub fn hardening(kelvin: f64) -> f64 {
    if kelvin < 3e4 {
        1.0
    } else if kelvin < 1e5 {
        (kelvin / 3e4).powf(0.82)
    } else {
        (72.0 / (kelvin * 8.617_333e-8)).powf(1.0 / 9.0)
    }
}

pub const HEATS: usize = 1024;

/// Radius of a place in the table of heat.
pub fn heat_radius(inner: f64, outer: f64, k: usize) -> f64 {
    let x = k as f64 / (HEATS - 1) as f64;
    inner * (outer / inner).powf(x * x)
}

/// Where a disc about this hole is hottest, and `flux` there.
pub fn hottest(spin: Spin) -> (f64, f64) {
    let inner = spin.last_circle();
    let (mut a, mut b) = (inner, 3.0 * inner + 4.0);
    while b - a > 1e-9 {
        let (c, d) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
        if flux(spin, c) < flux(spin, d) {
            a = c;
        } else {
            b = d;
        }
    }
    (a, flux(spin, a))
}

// ------------------------------------------------------------------ known holes

/// A hole that somebody measured, or a typical one.
pub struct Known {
    pub name: &'static str,
    pub suns: f64,
    pub fed: Fed,
    pub spin: f64,
    /// Where its disc ends in the accurate look, in GM/c². Chosen, but not farther out
    /// than such a disc may hold together (research/notes/disc-edge.md).
    pub ends: f64,
    /// What was measured of it, and by whom.
    pub measured: &'static str,
    /// Whether a thin disc is what is really there.
    pub thin: bool,
    pub really: &'static str,
}

/// Where a disc ends if nothing else is said: so that there is a picture.
pub const EDGE: f64 = 23.5;
/// The first hole that the accurate look shows.
pub const FIRST: usize = 2;

pub const KNOWN: [Known; 5] = [
    Known {
        name: "A quasar",
        suns: 1e9,
        fed: Fed::Eddington(0.1),
        spin: 0.7,
        ends: EDGE,
        measured: "Nobody's in particular: a billion Suns that shine with a tenth of the most \
                   they could, as many quasars do. The spin is chosen.",
        thin: true,
        really: "A thin disc is what most of them are thought to have. Hot gas above it, which \
                 makes X-rays, is left out.",
    },
    Known {
        name: "Cygnus X-1",
        suns: 21.2,
        fed: Fed::Eddington(0.02),
        spin: 0.998,
        ends: EDGE,
        measured: "Mass: 21.2 ± 2.2 Suns (Miller-Jones and others 2021). Light: 2% of the most it \
                   could. Spin: more than 0.9985 (Zhao and others 2021), read off a disc like \
                   this one, so it is only as good as that disc.",
        thin: true,
        really: "In its bright, soft state it is thought to have a thin disc, with hot gas around \
                 it that is left out. Most of the time it is in another state.",
    },
    Known {
        name: "A giant, hardly fed",
        suns: 4e10,
        fed: Fed::Eddington(0.01),
        spin: 0.0,
        ends: 90.0,
        measured: "Nobody's in particular. As heavy as the heaviest that was weighed by its stars, \
                   in the galaxy Holm 15A (Mehrgan and others 2019), but that one is not known to \
                   have a disc. Food and spin are chosen.",
        thin: true,
        really: "About so little food is the least with which discs are seen to be thin \
                 (Maccarone 2003, for holes of a few Suns). The heavier a hole and the less it \
                 eats, the cooler its disc: this one is not blue any more. Its disc ends at 90 \
                 GM/c² here. Somewhere between 30 and 200 its own weight would tear it up; \
                 where, nobody can say, and one estimate has it at about 20 (King 2016).",
    },
    Known {
        name: "M87*",
        suns: 6.5e9,
        fed: Fed::SunsAYear(1e-3),
        spin: 0.9,
        ends: EDGE,
        measured: "Mass: 6.5 billion Suns. It swallows 0.0003 to 0.002 Suns a year (Event Horizon \
                   Telescope 2019 and 2021). Its spin is not known: this one is chosen.",
        thin: false,
        really: "There is no thin disc. What falls in is so thin and hot that it hardly shines in \
                 visible light. This is what a thin disc with the same food would look like.",
    },
    Known {
        name: "Sagittarius A*",
        suns: 4.297e6,
        fed: Fed::SunsAYear(7e-9),
        spin: 0.9,
        ends: EDGE,
        measured: "Mass: 4.297 million Suns (GRAVITY 2022). It swallows 0.000000005 to 0.00000001 \
                   Suns a year (Event Horizon Telescope 2022). Its spin is not known: this one is \
                   chosen.",
        thin: false,
        really: "There is no thin disc. What falls in is so thin and hot that it hardly shines in \
                 visible light. This is what a thin disc with the same food would look like.",
    },
];
