//! What the ring and the planet that the game starts with are made to look like: two strips of
//! colour, made here when the program starts (research/notes/opening-ring-light.md).
//!
//! **The ice** ([`ice`]). The ring starts with the same amount of ice everywhere, and none of its
//! grooves are made up. But ice is not equally bright everywhere: in Saturn's rings some is clean
//! and some dirty, and how much light it throws back was measured apart from how much of it there
//! is. This ring's ice looks as Saturn's does at the same distance, when both end at the same
//! place. That is colour, and not a place with more or fewer particles.
//!
//! **The planet** ([`bands`]) is a world like Saturn and none that exists. How wide its bands are
//! and how little they differ is as there; where they lie is made up.

use super::ring_draw;
use super::ring_map::Today;
use cosmos_core::scenario::RING_R_MAX;

/// Places of the ice, and from where to where they reach (`LOOKS` in the shader).
pub const ICE: u32 = 2048;
const LOOKS: (f64, f64) = (0.46, 0.90);
/// Where Saturn's A ring ends, in kilometres.
const ENDS: f64 = 136_770.0;
/// Places from one pole to the other.
pub const BANDS: u32 = 1024;

const LIGHT: [f64; 3] = [0.2126, 0.7152, 0.0722];

fn light(c: [f64; 3]) -> f64 {
    c.iter().zip(LIGHT).map(|(a, b)| a * b).sum()
}

/// For each distance the colour, with the ring's usual luminance ([`super::Theme::ring`]), and
/// how bright the ice is against the mean of the ring.
pub fn ice(ring: &Today) -> Vec<[f32; 4]> {
    // In a gap there was nothing to measure, and beside it hardly anything: what is on both
    // sides stands for it. The outer edge is one as well.
    let known = |km: f64| km < ENDS - 40.0 && ring.ice_at(km) > 0.045;
    let bright = |km: f64| {
        let km = km.clamp(75_000.0, ENDS - 60.0);
        let near = |by: f64| {
            let mut to = km;
            while !(known(to) && known(to + 30.0 * by)) && (to - km).abs() < 900.0 {
                to += 10.0 * by;
            }
            to + 30.0 * by
        };
        if known(km) {
            return ring.bright_at(km);
        }
        let (a, b) = (near(-1.0), near(1.0).min(ENDS - 60.0));
        let t = (km - a) / (b - a).max(1.0);
        ring.bright_at(a) * (1.0 - t) + ring.bright_at(b) * t
    };
    let step = (LOOKS.1 - LOOKS.0) / ICE as f64;
    let r = |k: usize| LOOKS.0 + (k as f64 + 0.5) * step;
    let km = |r: f64| r * ENDS / RING_R_MAX;
    let one = |k: usize| {
        let all = [-0.375, -0.125, 0.125, 0.375].map(|by| bright(km(r(k) + by * step)));
        all.iter().sum::<f64>() / 4.0
    };
    let all: Vec<f64> = (0..ICE as usize).map(one).collect();
    // The mean over the ring's area is 1.
    let inside = |k: &usize| r(*k) > cosmos_core::scenario::RING_R_MIN && r(*k) < RING_R_MAX;
    let (mut sum, mut area) = (0.0, 0.0);
    for k in (0..all.len()).filter(inside) {
        (sum, area) = (sum + all[k] * r(k), area + r(k));
    }
    let mean = sum / area;
    let full = |(k, y): (usize, &f64)| {
        let c = ring_draw::stronger(ring.colour_at(km(r(k)).min(ENDS)));
        let by = 0.892 / light(c);
        let [r, g, b] = c.map(|x| (x * by) as f32);
        [r, g, b, (y / mean) as f32]
    };
    all.iter().enumerate().map(full).collect()
}

/// Where a band's middle is (degrees), its colour, and how stirred its clouds are.
type Band = (f64, [f64; 3], f64);
/// From the south pole to the north pole. Pale where clouds stand high, as at Saturn's equator,
/// brown between, greyer and greener towards the poles.
const PLAN: [Band; 25] = [
    (-90.0, [0.300, 0.310, 0.250], 0.3),
    (-80.0, [0.365, 0.360, 0.275], 0.5),
    (-74.0, [0.330, 0.310, 0.220], 0.8),
    (-67.0, [0.440, 0.410, 0.290], 0.7),
    (-60.0, [0.395, 0.340, 0.215], 1.0),
    (-53.0, [0.540, 0.480, 0.320], 0.7),
    (-46.0, [0.465, 0.385, 0.235], 1.1),
    (-38.5, [0.620, 0.540, 0.355], 0.8),
    (-32.0, [0.520, 0.420, 0.245], 1.2),
    (-25.0, [0.665, 0.565, 0.360], 0.8),
    (-17.5, [0.545, 0.425, 0.240], 1.3),
    (-10.0, [0.700, 0.595, 0.385], 0.9),
    (-2.0, [0.790, 0.700, 0.485], 0.5),
    (6.0, [0.760, 0.665, 0.450], 0.6),
    (12.5, [0.570, 0.440, 0.245], 1.3),
    (19.0, [0.680, 0.575, 0.365], 0.9),
    (26.0, [0.590, 0.475, 0.280], 1.2),
    (33.5, [0.660, 0.570, 0.375], 0.8),
    (41.0, [0.530, 0.440, 0.275], 1.1),
    (48.5, [0.590, 0.520, 0.350], 0.8),
    (56.0, [0.460, 0.395, 0.260], 1.0),
    (63.5, [0.490, 0.450, 0.315], 0.7),
    (71.0, [0.370, 0.345, 0.250], 0.8),
    (79.0, [0.385, 0.385, 0.300], 0.5),
    (90.0, [0.290, 0.305, 0.250], 0.3),
];

/// Smooth noise along a line, from -1 to 1, about one hill per unit, the same each time.
fn hills(x: f64, seed: u32) -> f64 {
    let at = |k: i64| {
        let mut h = (k as u32).wrapping_mul(0x9E37_79B1) ^ seed.wrapping_mul(0x85EB_CA6B);
        h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
        (h ^ (h >> 15)) as f64 / u32::MAX as f64 * 2.0 - 1.0
    };
    let low = x.floor();
    let t = x - low;
    let t = t * t * (3.0 - 2.0 * t);
    at(low as i64) * (1.0 - t) + at(low as i64 + 1) * t
}

/// The planet's clouds from pole to pole: colour, and how stirred they are.
pub fn bands() -> Vec<[f32; 4]> {
    let one = |k: usize| {
        let up = (k as f64 + 0.5) / BANDS as f64 * 180.0 - 90.0;
        let n = PLAN.iter().rposition(|b| b.0 <= up).unwrap_or(0);
        let (a, b) = (PLAN[n], PLAN[(n + 1).min(PLAN.len() - 1)]);
        let t = ((up - a.0) / (b.0 - a.0).max(1e-9)).clamp(0.0, 1.0);
        // The edge of a band is a jet, narrower than the band.
        let t = ((t - 0.5) * 1.7 + 0.5).clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        // Finer ones in all of them, as Cassini saw them: each a little lighter or darker.
        let fine = 0.040 * hills(up / 2.3, 1) + 0.032 * hills(up / 0.9, 2);
        let fine = fine + 0.018 * hills(up / 0.38, 3);
        let warm = 0.5 * fine + 0.012 * hills(up / 3.1, 4);
        let mix = |x: f64, y: f64| x + (y - x) * t;
        let c: [f64; 3] = std::array::from_fn(|i| {
            let lean = [-0.6, 0.0, 1.2][i];
            // Stronger than it is, as our Saturn (`planet_maps`): the true ones are paler.
            (mix(a.1[i], b.1[i]) * (1.0 + fine + lean * warm)).powf(1.3) * [1.15, 1.05, 0.98][i]
        });
        [c[0], c[1], c[2], mix(a.2, b.2)].map(|x| x as f32)
    };
    (0..BANDS as usize).map(one).collect()
}

/// All smaller sizes of a strip after it, each the mean of two places of the last.
pub fn sizes(mut strip: Vec<[f32; 4]>) -> Vec<Vec<[f32; 4]>> {
    let mut all = vec![];
    while strip.len() > 1 {
        let pairs = strip.as_chunks::<2>().0.iter();
        let next = pairs.map(|[a, b]| std::array::from_fn(|k| 0.5 * (a[k] + b[k])));
        let next = next.collect();
        all.push(std::mem::replace(&mut strip, next));
    }
    all.push(strip);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ice's brightness says nothing of how much there is, so on the whole it changes
    /// nothing, and no gap of Saturn's shows in it.
    #[test]
    fn the_ice_has_no_gaps() {
        let ring = Today::decode(ring_draw::FILE).unwrap();
        let all = ice(&ring);
        let mean = all.iter().map(|c| c[3]).sum::<f32>() / all.len() as f32;
        assert!((mean - 1.0).abs() < 0.1, "{mean}");
        for (k, c) in all.iter().enumerate() {
            // Where the ring starts nothing may look like a gap. Farther in is the C ring, whose
            // ice is as dark as an eighth of the mean.
            let r = LOOKS.0 + (k as f64 + 0.5) / ICE as f64 * (LOOKS.1 - LOOKS.0);
            let least = if r < cosmos_core::scenario::RING_R_MIN {
                0.12
            } else {
                0.35
            };
            assert!(c.iter().all(|x| (least..2.2).contains(x)), "{k}: {c:?}");
            let y = light([c[0], c[1], c[2]].map(f64::from));
            assert!((y - 0.892).abs() < 1e-3, "{k}: {y}");
        }
    }
}
