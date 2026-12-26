//! Saturn's ring as a start of its own (docs/FLIGHT.md, step 4, ADR-063).
//!
//! **Units.** The simulation measures the ring in units of its own: the planet's mass
//! is 1, G is 1, and the standard ring ends at 0.85. Here that edge is the outer edge of
//! Saturn's A ring, so all that a player knows of distances and masses stays as it is.
//!
//! **Where the particles are.** As many for each square kilometre as Cassini found ice
//! there: the thickness that the star Beta Centauri showed behind the ring, kilometre by
//! kilometre (docs/SATURN-RING.md). Particles stand for ice, not for its pieces, and all
//! for the same amount. So the C, B and A rings, the Cassini Division and the gaps are
//! there at the start, and nothing but the planet and the player's moons acts on them.
//! The thin F ring beyond them has so little ice that it would get one particle in
//! ten thousand. It has none, and stays painted.
//!
//! The table comes from the file that the painted ring is drawn from, and a run names it
//! by its checksum. With `+ - * /` and square roots alone a seed gives the same bits
//! everywhere.

use crate::hash::StableHasher;
use crate::scenario::RING_R_MAX;
use std::sync::OnceLock;

/// Kilometres in the ring's unit of length.
pub const KM: f64 = 136_775.0 / RING_R_MAX;
/// Kilometres cubed over seconds squared: JPL, <https://ssd.jpl.nasa.gov/planets/phys_par.html>.
pub const GM_KM: f64 = 37_931_206.234;
/// Saturn's radius at its equator, in the ring's units: what a falling moon hits.
pub const DISC: f64 = 60_268.0 / KM;
/// Between which distances there are particles, in kilometres: from inside the C ring to
/// the empty space beyond the A ring.
pub const FROM_KM: usize = 74_000;
pub const TO_KM: usize = 139_000;
/// Thicker than this counts as this. Light no longer tells the difference, and in the
/// middle of the B ring, where hardly any starlight came through, neither did Cassini.
pub const THICKEST: f64 = 3.0;

/// The measured ring, as the viewer carries it: `ring_map.rs` there reads all of it.
const FILE: &[u8] = include_bytes!("../../cosmos-viewer/assets/saturn-ring.bin");
/// What comes before the thickness in it, and what the largest number there stands for.
const HEAD: usize = 8;
const MOST: f64 = 10.0;

/// Days in the ring's unit of time. Saturn's ring turns as it does in truth.
pub fn unit_days() -> f64 {
    (KM * KM * KM / GM_KM).sqrt() / 86_400.0
}

struct Table {
    /// Square kilometres that the ice hides, seen from straight above, from [`FROM_KM`]
    /// to the end of each kilometre.
    hidden: Vec<f64>,
    check: u64,
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let words = TO_KM - FROM_KM + 1;
        let bytes = &FILE[HEAD..HEAD + 2 * words];
        let mut check = StableHasher::default();
        check.bytes(b"cosmos-saturn-v1");
        check.bytes(bytes);
        let thick = |b: &[u8; 2]| {
            let x = u16::from_le_bytes(*b) as f64 / 65_535.0;
            (x * x * MOST).min(THICKEST)
        };
        let tau: Vec<f64> = bytes.as_chunks::<2>().0.iter().map(thick).collect();
        let mut sum = 0.0;
        let one = |(k, pair): (usize, &[f64])| {
            let r = (FROM_KM + k) as f64;
            sum += 0.5 * (pair[0] + pair[1]) * std::f64::consts::PI * (2.0 * r + 1.0);
            sum
        };
        Table {
            hidden: tau.windows(2).enumerate().map(one).collect(),
            check: check.finish(),
        }
    })
}

/// Names the measurement that the particles are laid out by.
pub fn check() -> u64 {
    table().check
}

/// Square kilometres of the ring's plane that each of `n` particles stands for.
pub fn hides_km2(n: usize) -> f64 {
    table().hidden.last().expect("a ring") / n.max(1) as f64
}

/// The distance from the planet's middle within which a share `u` of the ice lies, 0 to
/// 1: for an even random number, where a particle goes.
pub fn radius(u: f64) -> f64 {
    let hidden = &table().hidden;
    let to = u * hidden[hidden.len() - 1];
    let k = hidden.partition_point(|h| *h <= to).min(hidden.len() - 1);
    let before = if k == 0 { 0.0 } else { hidden[k - 1] };
    // Evenly over the ring that this kilometre is.
    let all = hidden[k] - before;
    let part = if all > 0.0 { (to - before) / all } else { 0.0 };
    let (a, b) = ((FROM_KM + k) as f64, (FROM_KM + k + 1) as f64);
    (a * a + (b * b - a * a) * part).sqrt() / KM
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts of the ring have their measured shares of particles, and the gaps none.
    #[test]
    fn particles_lie_where_the_ice_was_measured() {
        const N: usize = 1_000_000;
        let all: Vec<f64> = (0..N)
            .map(|k| radius((k as f64 + 0.5) / N as f64) * KM)
            .collect();
        assert!(all.windows(2).all(|w| w[0] <= w[1]));
        let within = |a: f64, b: f64| all.iter().filter(|r| (a..b).contains(*r)).count();
        let share = |a, b| within(a, b) as f64 / N as f64;
        // The shares by another program, from the same file.
        let rings = [
            ("C", 74_658.0, 91_975.0, 0.020),
            ("B", 91_975.0, 117_507.0, 0.797),
            ("Cassini Division", 117_507.0, 122_340.0, 0.013),
            ("A", 122_340.0, 136_780.0, 0.170),
        ];
        for (name, a, b, want) in rings {
            let have = share(a, b);
            assert!((have - want).abs() < 0.002, "{name}: {have}");
        }
        for (name, a, b) in [
            ("Encke", 133_450.0, 133_560.0),
            ("Keeler", 136_490.0, 136_504.0),
            ("Huygens", 117_600.0, 117_780.0),
            ("beyond the A ring", 137_000.0, 139_001.0),
        ] {
            assert_eq!(within(a, b), 0, "{name}");
        }
        assert!((hides_km2(10_000_000) / 5_013.0 - 1.0).abs() < 1e-3);
        for u in [0.0, 1.0 - f64::EPSILON, 1.0] {
            assert!((0.45..0.8651).contains(&radius(u)), "{u}: {}", radius(u));
        }
    }

    #[test]
    fn it_turns_as_the_real_one() {
        // A piece of ice in the A ring at 129,500 km, by Kepler: 13.2 hours.
        let r = 129_500.0 / KM;
        let hours = std::f64::consts::TAU * (r * r * r).sqrt() * unit_days() * 24.0;
        assert!((hours - 13.2).abs() < 0.1, "{hours}");
        assert!((DISC - 0.3745).abs() < 1e-4);
    }
}
