//! Which way a planet or our Moon is turned on a day: its north pole and its
//! prime meridian (ADR-056).
//!
//! The numbers are those of the IAU's working group of 2015 (Archinal et al.
//! 2018, <https://doi.org/10.1007/s10569-017-9805-5>), copied from NASA's file of
//! them, <https://naif.jpl.nasa.gov/pub/naif/generic_kernels/pck/pck00011.tpc>,
//! read on 23 December 2026. Left out: Mercury's librations and the parts of
//! Mars, Jupiter and Neptune below 0.001°.
//!
//! Longitudes are counted to the east from the prime meridian, for the giants
//! the one that turns with their magnetic fields (System III), for Neptune the
//! IAU's of 2015. Their clouds drift by it.

use crate::planets::World;
use cosmos_core::Vec3;

/// Noon on 1 January 2000.
const J2000: f64 = 2_451_545.0;
/// Seconds that the time of the tables is ahead of the clocks: Earth turns by
/// 0.29° in them.
const AHEAD: f64 = 69.2;
/// Tilt of Earth's axis against the ecliptic of J2000, in degrees.
const TILT: f64 = 23.439_279_4;

/// Radii at the equator and at the poles in kilometres, from the same file.
pub fn radii_km(world: World) -> (f64, f64) {
    match world {
        World::Mercury => (2_440.53, 2_438.26),
        World::Venus => (6_051.8, 6_051.8),
        World::Earth => (6_378.136_6, 6_356.751_9),
        World::Moon => (1_737.4, 1_737.4),
        World::Mars => (3_396.19, 3_376.20),
        World::Jupiter => (71_492.0, 66_854.0),
        World::Saturn => (60_268.0, 54_364.0),
        World::Uranus => (25_559.0, 24_973.0),
        World::Neptune => (24_764.0, 24_341.0),
    }
}

/// Our Moon's angles and what they add to its pole and its meridian, in degrees:
/// at J2000, by the day, then for right ascension, declination and meridian.
#[rustfmt::skip]
const MOON: [[f64; 5]; 13] = [
    [125.045, -0.052_992_1, -3.8787, 1.5419, 3.5610],
    [250.089, -0.105_984_2, -0.1204, 0.0239, 0.1208],
    [260.008, 13.012_000_9, 0.0700, -0.0278, -0.0642],
    [176.625, 13.340_715_4, -0.0172, 0.0068, 0.0158],
    [357.529, 0.985_600_3, 0.0, 0.0, 0.0252],
    [311.589, 26.405_708_4, 0.0072, -0.0029, -0.0066],
    [134.963, 13.064_993_0, 0.0, 0.0009, -0.0047],
    [276.617, 0.328_714_6, 0.0, 0.0, -0.0046],
    [34.226, 1.748_487_7, 0.0, 0.0, 0.0028],
    [15.134, -0.158_976_3, -0.0052, 0.0008, 0.0052],
    [119.743, 0.003_609_6, 0.0, 0.0, 0.0040],
    [239.961, 0.164_357_3, 0.0, 0.0, 0.0019],
    [25.053, 12.959_008_8, 0.0043, -0.0009, -0.0044],
];

/// Right ascension and declination of the north pole, the angle of the prime
/// meridian, all in degrees, and by how much that grows in a day.
fn angles(world: World, date: f64) -> [f64; 4] {
    let d = date - J2000 + AHEAD / 86_400.0;
    // The tables hold for some centuries. The poles stay where they are then,
    // and only the turning goes on.
    let t = (d / 36_525.0).clamp(-10.0, 10.0);
    let near = t * 36_525.0;
    let sin = |a: f64| a.to_radians().sin();
    let cos = |a: f64| a.to_radians().cos();
    match world {
        World::Mercury => [
            281.0103 - 0.0328 * t,
            61.4155 - 0.0049 * t,
            329.5988,
            6.138_510_8,
        ],
        World::Venus => [272.76, 67.16, 160.20, -1.481_368_8],
        World::Earth => [-0.641 * t, 90.0 - 0.557 * t, 190.147, 360.985_623_5],
        World::Moon => {
            let mut a = [
                269.9949 + 0.0031 * t,
                66.5392 + 0.0130 * t,
                38.3213,
                13.176_358_15,
            ];
            for [at, by, ra, dec, w] in MOON {
                let e = at + by * near;
                a[0] += ra * sin(e);
                a[1] += dec * cos(e);
                a[2] += w * sin(e);
            }
            a
        }
        World::Mars => [
            317.269_202 - 0.109_275_47 * t + 0.419_057 * sin(79.398_797 + 0.504_261_5 * t),
            54.432_516 - 0.058_271_05 * t + 1.591_274 * cos(166.325_722 + 0.504_261_5 * t),
            176.049_863 + 0.584_542 * sin(95.391_654 + 0.504_261_5 * t),
            350.891_982_443_297,
        ],
        World::Jupiter => [
            268.056_595 - 0.006_499 * t,
            64.495_303 + 0.002_413 * t,
            284.95,
            870.536,
        ],
        World::Saturn => [40.589 - 0.036 * t, 83.537 - 0.004 * t, 38.90, 810.793_902_4],
        World::Uranus => [257.311, -15.175, 203.81, -501.160_092_8],
        World::Neptune => {
            let n = 357.85 + 52.316 * t;
            [
                299.36 + 0.70 * sin(n),
                43.46 - 0.51 * cos(n),
                249.978 - 0.48 * sin(n),
                541.139_775_7,
            ]
        }
    }
}

/// How far `world` turns in a day, in radians: below zero to the west.
pub fn spin(world: World) -> f64 {
    angles(world, J2000)[3].to_radians()
}

/// The axes of `world` on the day `date`, along the ecliptic of J2000 as in
/// [`crate::planets`]: through longitude 0 and through 90° east on its equator,
/// and through its north pole.
pub fn axes(world: World, date: f64) -> [Vec3; 3] {
    let [ra, dec, at, by] = angles(world, date);
    let d = date - J2000 + AHEAD / 86_400.0;
    // Whole turns first, so that no digits are lost.
    axes_of([ra, dec, at + (d * by).rem_euclid(360.0)])
}

/// The same for a pole at a right ascension and a declination, and the angle of the prime
/// meridian, in degrees.
pub fn axes_of([ra, dec, at]: [f64; 3]) -> [Vec3; 3] {
    let w = at.to_radians();
    let ((sr, cr), (sd, cd)) = (ra.to_radians().sin_cos(), dec.to_radians().sin_cos());
    let (sw, cw) = w.sin_cos();
    // Where its equator crosses Earth's from the south, and a quarter turn on.
    let node = [-sr, cr, 0.0];
    let next = [-cr * sd, -sr * sd, cd];
    let pole = [cr * cd, sr * cd, sd];
    let mix = |a: f64, b: f64| -> [f64; 3] { std::array::from_fn(|k| node[k] * a + next[k] * b) };
    let (se, ce) = TILT.to_radians().sin_cos();
    let ecliptic = |[x, y, z]: [f64; 3]| Vec3::new(x, y * ce + z * se, z * ce - y * se);
    [mix(cw, sw), mix(-sw, cw), pole].map(ecliptic)
}

/// Latitude and longitude in degrees of the point of `world` that has a body at
/// `to` overhead, as seen from its middle.
pub fn below(world: World, date: f64, to: Vec3) -> (f64, f64) {
    let [x, y, z] = axes(world, date).map(|a| a.dot(to) / to.norm());
    (z.asin().to_degrees(), y.atan2(x).to_degrees())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planets::place;

    /// 22 December 2026, 0 h.
    const DAY: f64 = 2_461_396.5;
    const ALL: [World; 9] = [
        World::Mercury,
        World::Venus,
        World::Earth,
        World::Moon,
        World::Mars,
        World::Jupiter,
        World::Saturn,
        World::Uranus,
        World::Neptune,
    ];

    fn sun_over(world: World, date: f64) -> (f64, f64) {
        below(world, date, place(world, date) * -1.0)
    }

    /// The axes stand square on each other and are not mirrored.
    #[test]
    fn axes_are_a_turn() {
        for w in ALL {
            for k in 0..50 {
                let [x, y, z] = axes(w, DAY + k as f64 * 97.3);
                for (a, b) in [(x, y), (y, z), (z, x)] {
                    assert!(a.dot(b).abs() < 1e-12 && (a.norm() - 1.0).abs() < 1e-12);
                }
                assert!((x.cross(y) - z).norm() < 1e-12, "{w:?}");
            }
        }
    }

    /// Where on Earth the Sun is overhead, by another way: the Naval Observatory's
    /// short formulas for the Sun and for how far Earth has turned
    /// (<https://aa.usno.navy.mil/faq/sun_approx>), good to about 0.01°. The IAU's
    /// line for Earth leaves out that its axis nods, some 0.005°.
    #[test]
    fn noon_at_greenwich() {
        for k in 0..200 {
            let date = DAY + k as f64 * 3.77;
            let days = date - J2000;
            let g = (357.529 + 0.985_600_28 * days).to_radians();
            let at = 280.459 + 0.985_647_36 * days;
            let sun = (at + 1.915 * g.sin() + 0.020 * (2.0 * g).sin()).to_radians();
            let tilt = (23.439 - 0.000_000_36 * days).to_radians();
            let ra = (tilt.cos() * sun.sin()).atan2(sun.cos()).to_degrees();
            let turned = 280.460_618_37 + 360.985_647_366_29 * days;
            let lon = (ra - turned + 180.0).rem_euclid(360.0) - 180.0;
            let lat = (tilt.sin() * sun.sin()).asin().to_degrees();
            let (la, lo) = sun_over(World::Earth, date);
            let off = (lo - lon + 180.0).rem_euclid(360.0) - 180.0;
            assert!(
                off.abs() < 0.12 && (la - lat).abs() < 0.02,
                "{off}, {la} {lat}"
            );
        }
        // On the solstice the Sun is over the southern tropic, and at an equinox
        // over the equator: 20 March 2027, 20:25 UTC.
        let (lat, _) = sun_over(World::Earth, 2_461_396.368);
        assert!((lat + 23.436).abs() < 0.01, "{lat}");
        let (lat, _) = sun_over(World::Earth, 2_461_485.351);
        assert!(lat.abs() < 0.02, "{lat}");
    }

    /// The Moon shows us one side, give or take its rocking: up to 7.9° east and
    /// west and 6.9° north and south, and 2° for our mean orbit of it.
    #[test]
    fn the_moon_shows_its_near_side() {
        let mut most = [0.0f64; 2];
        for k in 0..800 {
            let date = DAY + k as f64;
            let to = place(World::Earth, date) - place(World::Moon, date);
            let (lat, lon) = below(World::Moon, date, to);
            most = [most[0].max(lat.abs()), most[1].max(lon.abs())];
        }
        assert!(most[0] > 5.5 && most[0] < 7.2, "{most:?}");
        assert!(most[1] > 5.0 && most[1] < 10.5, "{most:?}");
    }

    /// Mars had its northern spring equinox on 12 November 2024, and its southern
    /// solstice, the Sun 25.2° south, is 251 sols after 29 May 2025.
    #[test]
    fn mars_has_its_seasons() {
        let (lat, _) = sun_over(World::Mars, 2_460_626.9);
        assert!(lat.abs() < 0.3, "{lat}");
        let north = sun_over(World::Mars, 2_460_824.5).0;
        assert!((north - 25.19).abs() < 0.1, "{north}");
        // A sol is 24 h 39 min 35 s.
        let a = sun_over(World::Mars, DAY).1;
        let b = sun_over(World::Mars, DAY + 88_775.24 / 86_400.0).1;
        assert!(((a - b + 540.0).rem_euclid(360.0) - 180.0).abs() < 0.5);
    }

    /// Venus and Uranus turn backwards, because a planet's north is by the IAU's rule
    /// the pole above the ecliptic (above the plane in which all planets go round, to
    /// be exact). Uranus lies on its side. Saturn's south pole points at Delta Octantis.
    #[test]
    fn the_odd_ones_are_odd() {
        assert!(spin(World::Venus) < 0.0 && spin(World::Uranus) < 0.0);
        let up = |w| axes(w, DAY)[2].z;
        assert!(up(World::Venus) > 0.99);
        // 97.7 degrees by the way it turns, so 82.3 by its north.
        assert!((up(World::Uranus) - 82.28f64.to_radians().cos()).abs() < 0.01);
        assert!((up(World::Saturn) - 0.8825).abs() < 0.002);
        // Uranus: Voyager 2 passed on 24 January 1986 and saw the south in the Sun. The
        // equinox was on 7 December 2007. Now it is the north's turn, with its longest
        // day in 2030, and Hubble's map of 2026 has all of it and little of the south.
        for (date, lats) in [
            (2_446_455.0, -83.0..-80.0),
            (2_454_441.5, -0.5..0.5),
            (DAY, 60.0..80.0),
            (2_462_600.0, 81.5..82.5),
        ] {
            let (lat, _) = sun_over(World::Uranus, date);
            assert!(lats.contains(&lat), "{date}: {lat}");
        }
    }

    #[test]
    fn long_ago_and_far_ahead_there_is_an_answer() {
        for w in ALL {
            for date in [-1e9, 0.0, 1e9, 1e13] {
                let a = axes(w, date);
                assert!(a.iter().all(|v| (v.norm() - 1.0).abs() < 1e-9), "{w:?}");
            }
        }
    }
}
