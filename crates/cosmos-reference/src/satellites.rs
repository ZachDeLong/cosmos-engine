//! Where large moons of Saturn, Jupiter and Neptune are on a day (ADR-059, ADR-070), for
//! pictures: they pull at nothing. One that is to be hit becomes a body of the run, which
//! begins as [`Satellite::state`] has it (research/notes/strength.md, stage 4).
//!
//! Each goes round on an ellipse that turns slowly, a little tilted to its planet's
//! equator. The numbers are a fit of my own, made on 23 December 2026, to 5,000
//! places of each between 1950 and 2100 from JPL's Horizons
//! (<https://ssd.jpl.nasa.gov/horizons/>, ephemeris SAT441). Mimas is off by up to
//! 1.1 degrees of its way round, Enceladus by 0.2 and the others by less than 0.15.
//! Mimas and Tethys pull at each other in step, so Mimas runs up to 43 degrees
//! ahead and behind within 71 years; that is in it as one wave.
//!
//! Iapetus, Jupiter's four and Triton came a day later, fitted in the same way to 5,004
//! places between 1950 and 2099 (ephemerides SAT441, JUP365 and NEP098), a fifth of which
//! were kept back to be tried afterwards. The worst were off by 0.9 degrees (Iapetus), 0.3
//! (Ganymede), and less than 0.1 (the others).

use crate::planets::{UNIT_KM, World, unit_days};
use crate::turning::axes;
use cosmos_core::Vec3;
use cosmos_core::belt_run::Look;

/// A moon of one of the planets.
#[derive(Clone, Copy, Debug)]
pub struct Satellite {
    pub name: &'static str,
    /// Its planet.
    pub of: World,
    /// Mean radius in kilometres and mass times G in km³/s²: JPL,
    /// <https://ssd.jpl.nasa.gov/sats/phys_par/>.
    pub radius_km: f64,
    pub gm_km: f64,
    /// It goes round against the planet's turning: its numbers are as seen from below.
    back: bool,
    way: Way,
}

/// Kilometres, radians and days from noon on 1 January 2000.
#[derive(Clone, Copy, Debug)]
struct Way {
    size: f64,
    /// Longitude then, and by how much it grows in a day.
    at: f64,
    by: f64,
    oval: f64,
    /// Where it is closest, and how far that moves in a century.
    closest: [f64; 2],
    tilt: f64,
    /// Where it rises through the equator, and how far that moves in a century.
    rises: [f64; 2],
    /// How the plane it goes about leans against the equator.
    lean: [f64; 2],
    /// A wave in its longitude: how large, how fast, and where it began.
    wave: [f64; 3],
}

#[rustfmt::skip]
pub const SATELLITES: [Satellite; 12] = [
    Satellite { name: "Mimas", of: World::Saturn, radius_km: 198.2, gm_km: 2.503, back: false, way: Way {
        size: 185_529.1, at: 2.800_039_4, by: 6.667_061_639, oval: 0.019_658_7,
        closest: [2.541_454, 638.067_29], tilt: 0.027_458_1, rises: [3.019_772, -637.162_88],
        lean: [-2.83e-5, -1.52e-5], wave: [0.756_706_5, 2.436_006_8e-4, 2.455_173_7] } },
    Satellite { name: "Enceladus", of: World::Saturn, radius_km: 252.1, gm_km: 7.210, back: false, way: Way {
        size: 238_035.1, at: 3.181_168_3, by: 4.585_536_667, oval: 0.004_747_5,
        closest: [2.997_317, 215.444_47], tilt: 0.000_143_9, rises: [5.981_244, -265.768_15],
        lean: [-3.69e-5, -1.02e-5], wave: [0.004_545_1, 1.557_677_2e-3, 1.282_662_1] } },
    Satellite { name: "Tethys", of: World::Saturn, radius_km: 531.1, gm_km: 41.214, back: false, way: Way {
        size: 294_673.2, at: 3.288_086_9, by: 3.328_306_418, oval: 0.000_133_4,
        closest: [5.547_589, 125.793_46], tilt: 0.019_045_9, rises: [4.534_982, -126.124_76],
        lean: [-5.14e-5, -2.9e-6], wave: [0.036_390_5, 2.433_869_9e-4, 5.598_524_8] } },
    Satellite { name: "Dione", of: World::Saturn, radius_km: 561.4, gm_km: 73.116, back: false, way: Way {
        size: 377_415.7, at: 3.087_728_1, by: 2.295_717_617, oval: 0.002_199_0,
        closest: [3.744_763, 53.711_55], tilt: 0.000_485_6, rises: [5.065_813, -53.645_55],
        lean: [-1.157e-4, 3.25e-5], wave: [0.000_356_9, 1.558_444_1e-3, 4.390_304_3] } },
    Satellite { name: "Rhea", of: World::Saturn, radius_km: 763.5, gm_km: 153.942, back: false, way: Way {
        size: 527_067.4, at: 0.910_621_5, by: 1.390_853_678, oval: 0.000_142_9,
        closest: [4.261_988, 18.251_25], tilt: 0.005_794_9, rises: [6.125_980, -17.550_10],
        lean: [-5.572e-4, 2.407e-4], wave: [0.0; 3] } },
    Satellite { name: "Titan", of: World::Saturn, radius_km: 2_574.7, gm_km: 8_978.137, back: false, way: Way {
        size: 1_221_825.6, at: 0.131_943_9, by: 0.394_042_569_6, oval: 0.028_735_8,
        closest: [3.561_442, 0.901_31], tilt: 0.005_767_4, rises: [0.431_317, -0.865_20],
        lean: [-8.093_4e-3, 7.970_2e-3], wave: [1.862e-4, 5.859_021e-4, 2.415_735_3] } },
    Satellite { name: "Iapetus", of: World::Saturn, radius_km: 734.3, gm_km: 120.515, back: false, way: Way {
        size: 3_551_580.5, at: 1.556_264_0, by: 0.079_202_113_498, oval: 0.028_432_4,
        closest: [4.192_106, 0.171_13], tilt: 0.262_552_5, rises: [4.784_650, -0.064_94],
        lean: [-4.804e-4, 0.096_95], wave: [1.170_3e-3, 5.929_207e-4, 2.347_951_2] } },
    Satellite { name: "Io", of: World::Jupiter, radius_km: 1821.49, gm_km: 5959.915, back: false, way: Way {
        size: 421_765.7, at: 0.348_145_4, by: 3.551_552_316_39, oval: 0.004_127_5,
        closest: [0.856_298, -471.423_62], tilt: 0.000_626_7, rises: [4.547_600, -84.668_62],
        lean: [2.655e-5, 3.059e-5], wave: [-1.102_5e-4, 1.299_795_95e-2, 4.150_770_0] } },
    Satellite { name: "Europa", of: World::Jupiter, radius_km: 1560.8, gm_km: 3202.712, back: false, way: Way {
        size: 671_060.8, at: 3.743_834_1, by: 1.769_322_720_64, oval: 0.009_299_9,
        closest: [3.997_948, -471.423_42], tilt: 0.008_124_0, rises: [3.211_020, -20.800_40],
        lean: [1.411e-4, 2.470e-4], wave: [9.487_8e-4, 1.301_612_25e-2, 3.896_005_1] } },
    Satellite { name: "Ganymede", of: World::Jupiter, radius_km: 2631.2, gm_km: 9887.833, back: false, way: Way {
        size: 1_070_427.8, at: 3.870_886_8, by: 0.878_207_922_536, oval: 0.000_610_5,
        closest: [0.855_078, -471.425_41], tilt: 0.003_335_7, rises: [0.964_419, -4.469_67],
        lean: [5.68e-4, 1.095e-3], wave: [-4.178e-5, 1.341_030_05e-2, 3.373_981_2] } },
    Satellite { name: "Callisto", of: World::Jupiter, radius_km: 2410.3, gm_km: 7179.283, back: false, way: Way {
        size: 1_882_708.0, at: 1.413_173_3, by: 0.376_486_244_279, oval: 0.007_335_1,
        closest: [6.178_070, 1.151_98], tilt: 0.005_746_0, rises: [5.197_583, -0.778_84],
        lean: [6.673e-3, 5.689e-3], wave: [-5.592_4e-4, 1.450_058e-3, 0.345_389_0] } },
    Satellite { name: "Triton", of: World::Neptune, radius_km: 1352.6, gm_km: 1428.495, back: true, way: Way {
        size: 354_758.8, at: 4.201_046_2, by: 1.069_141_088_63, oval: 0.000_126_6,
        closest: [4.524_145, 0.720_69], tilt: 0.393_900_9, rises: [0.038_633, -0.910_60],
        lean: [-6.548e-4, -1.609e-3], wave: [1.535_6e-5, 8.526_53e-4, 0.221_008_5] } },
];

/// Kilometres cubed over seconds squared for the Sun.
const SUN_KM: f64 = 1.327_124_4e11;

/// What a run says of a body that looks like the first of [`SATELLITES`].
const FIRST_LOOK: u8 = Look::LAST_PLANET.0 + 1;

/// The place in [`SATELLITES`] of what looks like that.
pub fn number_of(look: Look) -> Option<usize> {
    let k = usize::from(look.0.checked_sub(FIRST_LOOK)?);
    (k < SATELLITES.len()).then_some(k)
}

/// The moon that looks like that.
pub fn of(look: Look) -> Option<&'static Satellite> {
    static ALL: [Satellite; 12] = SATELLITES;
    ALL.get(number_of(look)?)
}

/// How a run says that a body looks like number `k` of [`SATELLITES`].
pub fn look(k: usize) -> Look {
    debug_assert!(k < SATELLITES.len());
    Look(FIRST_LOOK + k as u8)
}

/// Where something was a time `ago` that is now at `r` from the mass `gm` and goes with the
/// speed `v`, and how fast it went.
pub fn before(r: Vec3, v: Vec3, gm: f64, ago: f64) -> (Vec3, Vec3) {
    // Back in time is forward with the speed turned round.
    let root = gm.sqrt();
    let w = v * (-1.0 / root);
    match crate::belt::about([r.x, r.y, r.z], [w.x, w.y, w.z], ago * root) {
        Some(e) if ago > 0.0 => {
            let [s, w] = [e.s, e.w].map(|[x, y, z]| Vec3::new(x, y, z));
            (s, w * -root)
        }
        _ => (r, v),
    }
}

/// Days before and after a moment, between which a moon's speed is taken.
const BESIDE: f64 = 1e-3;

impl Satellite {
    /// In units of length.
    pub fn radius(&self) -> f64 {
        self.radius_km / UNIT_KM
    }

    /// The same for a body that begins a time `ago` before that day, so that it is where it is
    /// drawn when the day has come.
    pub fn state_before(&self, date: f64, ago: f64) -> (Vec3, Vec3) {
        let (r, v) = self.state(date);
        before(r, v, self.of.gm() + self.gm(), ago)
    }

    /// Where it is on the day `date`, seen from its planet, and how fast a body has to begin
    /// there to go on as the ellipse does. In a run planets are balls. The real ones are flat,
    /// which pulls more, so near them a moon goes faster than a ball could hold on that way:
    /// Mimas by a 700th.
    pub fn state(&self, date: f64) -> (Vec3, Vec3) {
        let v = self.place(date + BESIDE) - self.place(date - BESIDE);
        let real = self.way.by * unit_days();
        let ball = ((self.of.gm() + self.gm()) / self.far().powi(3)).sqrt();
        let v = v * (unit_days() / (2.0 * BESIDE)) * (ball / real);
        (self.place(date), v)
    }

    /// Its mass in Suns.
    pub fn gm(&self) -> f64 {
        self.gm_km / SUN_KM
    }

    /// How far it is from its planet, in units of length.
    pub fn far(&self) -> f64 {
        self.way.size / UNIT_KM
    }

    /// Where it is on the day `date`, from its planet's middle, along the ecliptic.
    pub fn place(&self, date: f64) -> Vec3 {
        let w = &self.way;
        let days = date - 2_451_545.0;
        // For some centuries. After that it only goes on round.
        let t = (days / 36_525.0).clamp(-10.0, 10.0);
        let long = w.at + w.by * days + w.wave[0] * (w.wave[1] * days + w.wave[2]).sin();
        let closest = w.closest[0] + w.closest[1] * t;
        let mean = (long - closest).rem_euclid(std::f64::consts::TAU);
        let mut e = mean;
        for _ in 0..6 {
            e -= (e - w.oval * e.sin() - mean) / (1.0 - w.oval * e.cos());
        }
        let (x, y) = (
            w.size * (e.cos() - w.oval),
            w.size * (1.0 - w.oval * w.oval).sqrt() * e.sin(),
        );
        // Turned to where it is closest, and tilted about where it rises.
        let rises = w.rises[0] + w.rises[1] * t;
        let (s, c) = (closest - rises).sin_cos();
        let (u, v) = (x * c - y * s, x * s + y * c);
        let (st, ct) = w.tilt.sin_cos();
        let (v, z) = (v * ct, v * st);
        let (s, c) = rises.sin_cos();
        let (x, y) = (u * c - v * s, u * s + v * c);
        let [px, py] = w.lean;
        let (x, y, z) = (x + px * z, y + py * z, z - px * x - py * y);
        let (y, z) = if self.back { (-y, -z) } else { (y, z) };
        // From where the planet's equator crosses Earth's: as the fit counts.
        let north = axes(self.of, date)[2];
        let earth = Vec3::new(0.0, TILT.to_radians().sin(), TILT.to_radians().cos());
        let node = earth.cross(north);
        let node = node * (1.0 / node.norm());
        let next = north.cross(node);
        (node * x + next * y + north * z) * (1.0 / UNIT_KM)
    }
}

/// Tilt of Earth's axis against the ecliptic of J2000, in degrees.
const TILT: f64 = 23.439_279_4;

#[cfg(test)]
mod tests {
    use super::*;

    /// Places from their planets in kilometres along the ecliptic, by Horizons: on 12
    /// December 2026 and on 2 September 2034. They were not among those fitted.
    #[rustfmt::skip]
    const SEEN: [[[f64; 3]; 2]; 12] = [
        [[-67_599.0, -151_122.1, 90_906.3], [40_345.2, 158_172.0, -87_686.3]],
        [[-230_305.4, 62_444.0, -10_434.1], [-130_541.9, -169_771.1, 101_603.5]],
        [[72_740.0, 249_423.8, -139_080.6], [232_875.2, 149_176.2, -101_617.1]],
        [[45_578.5, -334_428.0, 170_667.0], [132_438.5, 307_696.5, -174_079.9]],
        [[455_652.4, 213_286.9, -155_758.4], [-337_829.0, 371_442.4, -161_726.8]],
        [[-1_051_438.0, -547_374.2, 386_812.7], [-1_214_389.2, 320_202.1, -43_118.1]],
        [[-1_916_125.5, -2_901_056.4, 1_051_508.9], [566_560.5, 3_361_750.2, -878_512.4]],
        [[398_049.5, 135_528.6, 10_634.8], [246_587.9, 339_673.7, 15_858.2]],
        [[672_176.0, -77_514.9, 11_110.2], [446_454.6, 508_939.2, 19_443.9]],
        [[333_655.4, 1_016_559.9, 43_750.9], [-777_441.4, 737_976.3, 15_323.7]],
        [[1_696_805.7, -789_729.4, -1_917.5], [1_609_826.4, -957_453.0, -8_320.8]],
        [[-84_817.1, -288_295.8, -188_610.6], [135_713.3, -178_519.6, -274_948.2]],
    ];
    const DAYS: [f64; 2] = [2_461_386.714_748_785, 2_464_206.894_651_539];

    #[test]
    fn moons_are_where_jpl_has_them() {
        for (moon, seen) in SATELLITES.iter().zip(SEEN) {
            for (day, [x, y, z]) in DAYS.into_iter().zip(seen) {
                let is = moon.place(day) * UNIT_KM;
                let off = (is - Vec3::new(x, y, z)).norm() / moon.way.size;
                let most = match moon.name {
                    "Mimas" => 1.2,
                    "Iapetus" => 0.9,
                    "Enceladus" | "Ganymede" => 0.3,
                    _ => 0.15,
                };
                let off = off.to_degrees();
                assert!(off < most, "{}: {off} degrees", moon.name);
            }
        }
    }

    /// As a body a moon goes on from where it is drawn: at first on the same spot, and a day
    /// later within 1% of the size of its orbit (research/notes/strength.md, point 18).
    #[test]
    fn a_moon_that_becomes_a_body_stays_on_its_way() {
        use crate::planets::{HORIZONS_DAY, all_on};
        use crate::system::System;
        use crate::whole::SUN_RADIUS;
        use cosmos_core::belt_run::Body;
        for (k, moon) in SATELLITES.iter().enumerate() {
            assert_eq!(number_of(look(k)), Some(k));
            assert_eq!(of(look(k)).unwrap().name, moon.name);
            let mut all = all_on(HORIZONS_DAY);
            let home = *all.iter().find(|b| b.id == moon.of.id()).unwrap();
            let (r, v) = moon.state(HORIZONS_DAY);
            all.push(Body {
                id: 100,
                look: look(k),
                gm: moon.gm(),
                radius: moon.radius(),
                r: home.r + r,
                v: home.v + v,
            });
            let mut all = System::new(1.0, SUN_RADIUS, all);
            assert!(all.go(1.0 / unit_days()).is_empty());
            let from = all.get(100).unwrap().r - all.get(home.id).unwrap().r;
            let off = (from - moon.place(HORIZONS_DAY + 1.0)).norm() / moon.far();
            println!(
                "{}: {:.3}% of its orbit off after a day",
                moon.name,
                100.0 * off
            );
            assert!(off < 0.01, "{}: {off}", moon.name);
        }
        assert!(of(World::Neptune.look()).is_none() && of(Look::STAR).is_none());
        assert!(of(Look::NONE).is_none());
    }

    #[test]
    fn at_any_time_there_is_an_answer() {
        for moon in SATELLITES {
            for day in [-1e9, 0.0, 2_461_397.0, 1e9, 1e13] {
                let far = moon.place(day).norm() / moon.far();
                assert!((0.95..1.05).contains(&far), "{} {day}: {far}", moon.name);
            }
        }
    }
}
