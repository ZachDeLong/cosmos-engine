//! The real night sky, as seen from Saturn: 9,096 stars from the Bright Star
//! Catalogue, turned so that the engine's ring lies in Saturn's ring plane.
//! Presentation only. See `docs/REAL-STARS.md` for the choices, and
//! `assets/STARS.md` for the source, credit and licence of the table.

use glam::{Mat3, Vec2, Vec3};

/// Written by `examples/star_table.rs`, in the catalogue's order.
pub const TABLE: &[u8] = include_bytes!("../assets/stars.bin");
/// Bytes per star, all little-endian: the direction as two `u16` (see
/// [`unfold`]), then V and B−V in hundredths of a magnitude as `i16`.
pub const STRIDE: usize = 8;

/// Rows turn a J2000 direction into the engine's x, y and z. z is Saturn's
/// north pole (IAU 2015: right ascension 40.589°, declination 83.537°). The
/// turn about z puts the sun of late November 2022 where the viewer has it.
const ROWS: [Vec3; 3] = [
    Vec3::new(-0.535464, -0.837650, 0.107802),
    Vec3::new(0.840221, -0.541276, -0.032386),
    Vec3::new(0.085479, 0.073236, 0.993645),
];

#[derive(Clone, Copy, Debug)]
pub struct Star {
    /// Unit vector in J2000 equatorial coordinates.
    pub dir: Vec3,
    /// Visual magnitude.
    pub v: f32,
    /// Colour index B−V.
    pub bv: f32,
}

/// A point of the square [-1, 1]² to a direction: the octahedral map, which
/// spreads directions almost evenly over the square.
pub fn unfold(p: Vec2) -> Vec3 {
    let z = 1.0 - p.x.abs() - p.y.abs();
    let t = (-z).max(0.0);
    let side = |a: f32| a - t.copysign(a);
    Vec3::new(side(p.x), side(p.y), z).normalize()
}

pub fn decode(table: &[u8]) -> Vec<Star> {
    let (stars, rest) = table.as_chunks::<STRIDE>();
    assert!(rest.is_empty(), "the star table has a partial entry");
    stars
        .iter()
        .map(|b| {
            let coord = |i| f32::from(u16::from_le_bytes([b[i], b[i + 1]])) / 32767.5 - 1.0;
            let hundredths = |i| f32::from(i16::from_le_bytes([b[i], b[i + 1]])) / 100.0;
            Star {
                dir: unfold(Vec2::new(coord(0), coord(2))),
                v: hundredths(4),
                bv: hundredths(6),
            }
        })
        .collect()
}

/// A J2000 direction in the engine's axes.
pub fn to_world(dir: Vec3) -> Vec3 {
    Mat3::from_cols(ROWS[0], ROWS[1], ROWS[2]).transpose() * dir
}

/// Turns a direction along the ecliptic of J2000, in which planets are given,
/// into the engine's axes: so one sky serves the solar system and Saturn's ring.
pub fn from_ecliptic() -> Mat3 {
    let tilt = Mat3::from_rotation_x(23.439_28_f32.to_radians());
    Mat3::from_cols(ROWS[0], ROWS[1], ROWS[2]).transpose() * tilt
}

/// Light at a star's centre. A true scale would have 0.4 for 0.28, which
/// leaves the faintest stars too dark to see: this brightens faint stars.
pub fn light(v: f32) -> f32 {
    0.9 * 10f32.powf(-0.28 * v)
}

/// Linear sRGB colour of luminance 1: a black body at the temperature that
/// B−V suggests (Ballesteros 2012, arXiv:1201.1809).
pub fn color(bv: f32) -> Vec3 {
    // A few carbon stars are redder than the formula was made for.
    let b = 0.92 * bv.clamp(-0.4, 3.0);
    let kelvin = 4600.0 * (1.0 / (b + 1.7) + 1.0 / (b + 0.62));
    // The CIE 1931 curves as sums of Gaussians (Wyman, Sloan and Shirley 2013).
    let lobe = |nm: f32, centre: f32, below: f32, above: f32| {
        let t = (nm - centre) * if nm < centre { below } else { above };
        (-0.5 * t * t).exp()
    };
    let mut xyz = Vec3::ZERO;
    for step in 0..=80u8 {
        let nm = 380.0 + 5.0 * f32::from(step);
        let power = (nm / 560.0).powi(-5) / ((1.438_777e7 / (nm * kelvin)).exp() - 1.0);
        xyz += power
            * Vec3::new(
                1.056 * lobe(nm, 599.8, 0.0264, 0.0323) + 0.362 * lobe(nm, 442.0, 0.0624, 0.0374)
                    - 0.065 * lobe(nm, 501.1, 0.0490, 0.0382),
                0.821 * lobe(nm, 568.8, 0.0213, 0.0247) + 0.286 * lobe(nm, 530.9, 0.0613, 0.0322),
                1.217 * lobe(nm, 437.0, 0.0845, 0.0278) + 0.681 * lobe(nm, 459.0, 0.0385, 0.0725),
            );
    }
    let rgb = Vec3::new(
        xyz.dot(Vec3::new(3.2406, -1.5372, -0.4986)),
        xyz.dot(Vec3::new(-0.9689, 1.8758, 0.0415)),
        xyz.dot(Vec3::new(0.0557, -0.2040, 1.0570)),
    )
    .max(Vec3::ZERO);
    rgb / rgb.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

/// What the shader reads for each star, two `vec4`: its direction in the
/// engine's axes and 0, then its linear light and 0.
pub fn instances() -> Vec<[f32; 8]> {
    decode(TABLE)
        .iter()
        .map(|s| {
            let d = to_world(s.dir);
            let c = color(s.bv) * light(s.v);
            [d.x, d.y, d.z, 0.0, c.x, c.y, c.z, 0.0]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    /// Seen from the solar system the ecliptic's north pole is in Draco, and the
    /// Sun stands at Spica's ecliptic length, 203.8°, late in October.
    #[test]
    fn the_sky_stands_right_over_the_ecliptic() {
        let turn = from_ecliptic();
        // Right ascension 270°, declination 66.56°.
        let pole = to_world(Vec3::new(0.0, -0.397_777, 0.917_482));
        assert!((turn * Vec3::Z).distance(pole) < 1e-4);
        assert!((turn * Vec3::X).distance(to_world(Vec3::X)) < 1e-5);
        // Spica: 13 h 25 min 11.6 s, -11° 9' 41"; ecliptic 203.84°, -2.05°.
        let of = |a: f32, d: f32| {
            let (a, d) = (a.to_radians(), d.to_radians());
            Vec3::new(d.cos() * a.cos(), d.cos() * a.sin(), d.sin())
        };
        let spica = to_world(of(201.298, -11.161));
        assert!((turn * of(203.84, -2.05)).distance(spica) < 1e-3);
    }

    /// Catalogue numbers (HR) that are not stars: novae, clusters, a galaxy.
    const NOT_STARS: [usize; 14] = [
        92, 95, 182, 1057, 1841, 2472, 2496, 3515, 3671, 6309, 6515, 7189, 7539, 8296,
    ];

    /// The star with this HR number, checked by its catalogue magnitude.
    fn star(hr: usize, v: f32) -> Star {
        let skipped = NOT_STARS.iter().filter(|&&n| n < hr).count();
        let s = decode(TABLE)[hr - 1 - skipped];
        assert!((s.v - v).abs() < 1e-4, "HR {hr} has magnitude {}", s.v);
        s
    }

    fn degrees(a: Vec3, b: Vec3) -> f32 {
        a.cross(b).length().atan2(a.dot(b)).to_degrees()
    }

    #[test]
    fn the_table_is_the_one_the_catalogue_gives() {
        let hash: String = Sha256::digest(TABLE)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            hash,
            "859babb63da64b40d52570d34babb80a096b0d3135e197c305c630f4b70853b4"
        );
        let stars = decode(TABLE);
        assert_eq!(stars.len(), 9096);
        assert_eq!(stars.iter().filter(|s| s.v < 6.505).count(), 8404);
        let brightest = stars.iter().map(|s| s.v).fold(f32::MAX, f32::min);
        assert_eq!(brightest, star(2491, -1.46).v, "Sirius is the brightest");
    }

    /// Delta Octantis is known as Saturn's southern pole star.
    #[test]
    fn delta_octantis_is_over_saturns_south_pole() {
        let off = |s: &Star| degrees(to_world(s.dir), Vec3::NEG_Z);
        let delta = off(&star(5339, 4.32));
        assert!((delta - 0.449).abs() < 0.005, "{delta}° from -z");
        let nearest = decode(TABLE).iter().map(off).fold(f32::MAX, f32::min);
        assert_eq!(nearest, delta);
    }

    /// A mirrored sky could still have the right pole, but not this sign.
    #[test]
    fn the_sky_is_not_mirrored() {
        let [betelgeuse, rigel, sirius] =
            [(2061, 0.50), (1713, 0.12), (2491, -1.46)].map(|(hr, v)| to_world(star(hr, v).dir));
        let turn = betelgeuse.cross(rigel).dot(sirius);
        assert!((turn - 0.1262).abs() < 2e-4, "{turn}");
    }

    /// The turn keeps lengths, and brings the pole and the sun of November
    /// 2022, as seen from Saturn, to where the viewer has them.
    #[test]
    fn the_turn_matches_the_pole_and_the_viewers_sun() {
        let equatorial = |ra: f32, dec: f32| {
            let (ra, dec) = (ra.to_radians(), dec.to_radians());
            Vec3::new(dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin())
        };
        for (i, a) in ROWS.iter().enumerate() {
            for (j, b) in ROWS.iter().enumerate() {
                assert!((a.dot(*b) - f32::from(i == j)).abs() < 2e-6);
            }
        }
        assert!(degrees(to_world(equatorial(40.589, 83.537)), Vec3::Z) < 0.001);
        // The Milky Way's north pole, as `sky_fs` has it.
        let galaxy = Vec3::new(0.680, -0.637, 0.364);
        assert!(degrees(to_world(equatorial(192.859, 27.128)), galaxy) < 0.05);
        // `render::SUN`.
        let sun = Vec3::new(0.03, -0.95, 0.21);
        assert!(degrees(to_world(equatorial(147.64, 14.44)), sun) < 0.02);
    }

    #[test]
    fn light_and_colour_are_as_documented() {
        for (bv, want) in [(0.0, [0.87, 0.99, 1.44]), (1.5, [1.46, 0.92, 0.48])] {
            let got = color(bv);
            assert!(
                (got - Vec3::from_array(want)).abs().max_element() < 0.006,
                "{got}"
            );
        }
        let all = instances();
        for i in &all {
            let [x, y, z, _, r, g, b, _] = *i;
            assert!((Vec3::new(x, y, z).length() - 1.0).abs() < 1e-5);
            assert!(
                r > 0.0 && g > 0.0 && b >= 0.0 && r.max(g).max(b) < 10.0,
                "{i:?}"
            );
        }
        assert_eq!(all.len() * size_of::<[f32; 8]>(), 291_072);
    }
}
