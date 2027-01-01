//! What is told to the shader of a body without air (`shaders/cosmos-planet/src/moon.rs`,
//! ADR-070): its light, what stands around it, and how much of its ground is made up.

use super::{Body, World, made};
use cosmos_reference::small;
use glam::DVec3;

/// How a body's ground looks, apart from its maps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    /// How bright a picture is taken, as a camera would that is there.
    pub bright: f32,
    /// How much it is like snow (1) and not like dust (0).
    pub snow: f32,
    /// How many of a hundred cells of each size have a crater. A cell of a full ground is
    /// a quarter covered, and there are two for each place.
    pub craters: f32,
    /// Roughness against that of our Moon.
    pub rough: f32,
    /// Cells of the largest made-up craters along a face of the cube: such that they are
    /// a little larger than what the maps still show.
    pub cells: f32,
    /// By how much its slopes are steeper than in its map. Those that were read from light
    /// and shade are only right in shape, and a map of a size to be loaded keeps too little
    /// of the finest: set by eye beside Cassini's pictures.
    pub steeper: f32,
    /// How far it reaches, in its mean radii.
    pub reach: f64,
    /// Half its axes in mean radii: through longitude 0, through 90° east, and through its
    /// north pole. What its maps hold is over that.
    pub axes: [f64; 3],
    /// How high its highest ground is over that, in mean radii, if it is known apart from how
    /// deep its deepest is. 0: as high as deep.
    pub up: f32,
    /// It has lobes: its ground leans far from its axes, and one part shades the other.
    pub lobes: bool,
}

impl Ground {
    /// How high the highest of it may be over its shape, which is 1.
    pub fn hills(&self) -> f64 {
        self.reach / self.axes.into_iter().fold(0.0, f64::max)
    }
}

/// Shapes that are too far from a ball for a map of heights alone.
pub fn axes(body: Body) -> [f64; 3] {
    small::find(body.name()).map_or([1.0; 3], |w| w.axes.map(|a| a / w.radius_km()))
}

/// `None`: it has air, or no ground.
///
/// The numbers of craters follow what was counted. Old ground is as full as can be on
/// the Moon's highlands, Mercury, Mimas, Tethys, Rhea, Iapetus and Callisto, where each
/// new crater wipes out an old one (Hartmann 1984; Kirchoff and Schenk 2010). Dione has
/// some half of that, Ganymede a fifth, and Europa, Io, Triton and most of Enceladus next to
/// none (Zahnle and others 2003). From memory, and one number for a whole moon.
pub fn ground(body: Body) -> Option<Ground> {
    let of = |bright, snow, craters: f32, rough, cells| {
        Some(Ground {
            bright,
            snow,
            craters: craters / 100.0,
            rough,
            cells,
            steeper: 1.0,
            reach: 1.02,
            axes: axes(body),
            up: 0.0,
            lobes: false,
        })
    };
    let ground = match body.name() {
        "Mercury" => of(3.6, 0.0, 70.0, 1.0, 150.0),
        "Moon" => of(2.1, 0.0, 70.0, 1.0, 150.0),
        "Mimas" => of(1.55, 0.35, 90.0, 1.0, 110.0),
        "Enceladus" => of(1.45, 0.50, 12.0, 0.8, 145.0),
        "Tethys" => of(1.65, 0.45, 85.0, 0.9, 145.0),
        "Dione" => of(1.60, 0.35, 45.0, 0.9, 145.0),
        "Rhea" => of(1.60, 0.35, 85.0, 0.9, 130.0),
        "Iapetus" => of(1.45, 0.20, 85.0, 1.0, 115.0),
        "Io" => of(1.65, 0.30, 0.0, 0.7, 115.0),
        "Europa" => of(1.65, 0.40, 2.0, 0.8, 115.0),
        "Ganymede" => of(1.65, 0.25, 30.0, 0.9, 100.0),
        "Callisto" => of(1.75, 0.10, 80.0, 1.0, 100.0),
        "Triton" => of(1.55, 0.45, 3.0, 0.8, 90.0),
        "Phobos" => of(2.0, 0.0, 80.0, 1.0, 100.0),
        "Deimos" => of(2.0, 0.0, 50.0, 0.7, 30.0),
        "Miranda" | "Ariel" | "Umbriel" | "Titania" | "Oberon" => of(1.6, 0.2, 60.0, 1.0, 60.0),
        "Pluto" => of(1.45, 0.35, 4.0, 0.5, 110.0),
        "Charon" => of(1.55, 0.25, 50.0, 0.9, 100.0),
        // As long exposed as Callisto, the darkest of the planets' moons.
        "Ceres" => of(2.25, 0.05, 60.0, 0.9, 110.0),
        "Vesta" => of(1.60, 0.05, 60.0, 0.9, 110.0),
        "Pallas" => of(1.75, 0.0, 80.0, 0.7, 100.0),
        "Hygiea" => of(2.50, 0.0, 80.0, 0.7, 100.0),
        "Eris" => of(1.45, 0.45, 4.0, 0.35, 100.0),
        // Ice, but dark and dusty to look at. Darker than the others here as it is there.
        "Arrokoth" => of(0.95, 0.05, 4.0, 0.45, 100.0),
        // Titan has air.
        name => small::find(name).and_then(|s| {
            // Each as long exposed as it is dark, Callisto being the measure.
            let bright = (0.27 / s.light()).clamp(1.55, 3.4);
            match s.ground {
                small::Ground::Rock => of(bright, 0.0, 80.0, 0.7, 100.0),
                small::Ground::Frost => of(bright, 0.40, 4.0, 0.35, 100.0),
                // Fewer than a hundred craters were found on all of it (Murdoch and others 2015).
                small::Ground::Rubble if name == "Itokawa" => of(bright, 0.0, 2.0, 1.0, 60.0),
                small::Ground::Rubble => of(bright, 0.0, 15.0, 1.0, 60.0),
            }
        }),
    };
    let made = made::makes(body.name());
    ground.map(|g| Ground {
        up: made.map_or(0.0, made::tallest),
        lobes: made.is_some_and(|s| matches!(s.form, small::Form::Lobes { .. })),
        steeper: match body.name() {
            "Mimas" => 1.0,
            "Tethys" | "Dione" | "Rhea" | "Iapetus" => 1.1,
            "Europa" | "Ganymede" | "Callisto" | "Triton" => 1.25,
            _ => 1.0,
        },
        reach: match body.name() {
            // Shaped like potatoes.
            "Phobos" => 1.35,
            "Deimos" => 1.45,
            "Mimas" => 1.10,
            "Enceladus" | "Iapetus" => 1.05,
            _ => g.axes.into_iter().fold(0.0, f64::max) * hills(body),
        },
        ..g
    })
}

/// How high the highest ground may be over a body's shape, against that.
fn hills(body: Body) -> f64 {
    match body.name() {
        "Vesta" => 1.09,
        // Lumps, lobes and ridges: no layer holds more.
        name => made::makes(name).map_or(1.02, |s| 1.0 + made::tallest(s) as f64),
    }
}

/// A place where something fell on it: decoration, as the flash above it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scar {
    /// The way there from the middle of the moon, along the same axes as the moon's.
    pub to: DVec3,
    /// Of the hole, in the moon's radii.
    pub radius: f32,
    /// How brightly it glows, and how much of the hole there is, 0 to 1.
    pub hot: f32,
    pub there: f32,
}

/// What a moon goes round, for its light and its shadows. All ways are along the axes
/// that the moon's own are given in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Home {
    /// Where its middle is, and its radius.
    pub r: DVec3,
    pub radius: f64,
    /// What it throws back, as colour.
    pub tint: [f32; 3],
    pub ring: Option<Hoop>,
}

/// The planet's ring as a moon meets it: flat, with one thickness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hoop {
    pub up: DVec3,
    pub from: f64,
    pub to: f64,
    /// How much light it takes away, and how much it lends.
    pub shade: f32,
    pub lends: f32,
}

/// What else there is to know about a moon.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Around {
    pub home: Option<Home>,
    pub scar: Option<Scar>,
    /// Light that comes from everywhere: that of the stars.
    pub dim: f32,
    /// How much there is of a thin line around its dark side, for one in the hand.
    pub line: f32,
    /// The nearest other moon, which may stand in its Sun: its middle and radius.
    pub other: Option<(DVec3, f64)>,
}

/// The last 32 numbers for a body, from `home` on. `own` turns to its axes, `r` is its
/// middle and `long` its radius. The heights' range comes later, with the map.
pub fn words(
    ground: &Ground,
    around: &Around,
    r: DVec3,
    long: f64,
    own: impl Fn(DVec3) -> [f64; 3],
) -> [f32; 32] {
    let with = |[a, b, c]: [f64; 3], w: f32| [a as f32, b as f32, c as f32, w];
    let mut home = [0.0; 4];
    let mut tint = [0.0, 0.0, 0.0, around.dim];
    let mut plane = [0.0; 4];
    let mut band = [0.0, 0.0, 0.0, ground.snow];
    if let Some(h) = around.home {
        home = with(own((h.r - r) / long), (h.radius / long) as f32);
        tint[..3].copy_from_slice(&h.tint);
        if let Some(ring) = h.ring {
            plane = with(own(ring.up), ring.shade);
            band[..3].copy_from_slice(&[
                (ring.from / long) as f32,
                (ring.to / long) as f32,
                ring.lends,
            ]);
        }
    }
    let rough = [ground.craters, ground.rough, ground.cells, 0.0];
    let (mut scar, mut heat) = ([0.0; 4], [0.0, 0.0, around.line, 0.0]);
    heat[3] = f32::from(ground.lobes);
    if let Some(s) = around.scar {
        scar = with(own(s.to.normalize_or(DVec3::X)), s.radius);
        (heat[0], heat[1]) = (s.hot, s.there);
    }
    let egg = with(ground.axes.map(|a| 1.0 / a), ground.up);
    let all = [home, tint, plane, band, rough, scar, heat, egg];
    std::array::from_fn(|k| all[k / 4][k % 4])
}

/// The axes of a moon at `from` its planet that always shows it the same side, and
/// whose north is `up` or near it: through the side towards the planet, through the
/// side behind it as it goes round with the planet, and north.
pub fn locked(from: DVec3, up: DVec3) -> [DVec3; 3] {
    let x = (-from).normalize_or(DVec3::X);
    let y = up.cross(x).normalize_or(x.any_orthonormal_vector());
    [x, y, x.cross(y)]
}

/// East of which longitude, in degrees, a body is best to look at: where its pictures are
/// sharp and what it is known for is seen. Herschel on Mimas, Odysseus on Tethys, the
/// cliffs of Dione, both halves of Iapetus, Pele on Io, and the near side of our Moon.
pub fn best_side(body: Body) -> f64 {
    known_for(body).map_or(10.0, |[east, _]| east)
}

/// The same with how far north of the equator, of those of which that is known.
pub fn known_for(body: Body) -> Option<[f64; 2]> {
    let east = match body.name() {
        // Sputnik Planitia, the heart.
        "Pluto" => return Some([168.0, 20.0]),
        "Mimas" => 235.0,
        "Tethys" => 240.0,
        "Dione" => 100.0,
        "Enceladus" | "Ganymede" => 180.0,
        "Rhea" => 270.0,
        "Europa" => 190.0,
        "Iapetus" => 150.0,
        "Callisto" => 240.0,
        "Io" => 130.0,
        "Ceres" => 239.0,
        "Vesta" => 200.0,
        _ => return None,
    };
    Some([east, 0.0])
}

/// [`locked`] axes turned about north, so that a body's best side is away from the planet:
/// that is where one looks from who throws it.
pub fn best_out([x, y, z]: [DVec3; 3], body: Body) -> [DVec3; 3] {
    let (s, c) = best_side(body).to_radians().sin_cos();
    [y * s - x * c, -(x * s + y * c), z]
}

/// Bodies with a rule of their own keep it: this is about all others.
pub fn is(body: Body) -> bool {
    ground(body).is_some() && !matches!(body.world(), Some(World::Earth | World::Mars))
}
