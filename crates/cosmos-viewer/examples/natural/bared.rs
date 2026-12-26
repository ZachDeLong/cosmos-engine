//! Light and shade taken out of a mosaic whose ground was measured (Vesta, Ceres), so that
//! a crater is not lit twice: once by the Sun of the photograph and once by ours.
//!
//! Round every place the mosaic is held beside the measured slopes. How much brighter it is
//! for ground that leans to the east and to the north is a fit by least squares, and says
//! where the Sun stood in those pictures and how strong its light and shade is. That share is
//! divided out. What stood in black shadow told nothing: it gets the brightness around it.

use super::rows::rows;
use super::{Plate, close, noise};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Rows of the small pictures that the fit is made from: a sixth of a degree each.
const ROWS: usize = 1080;
/// Degrees between places with a fit of their own, and how far around each it looks.
const APART: f64 = 3.0;
const AROUND: f64 = 4.0;

fn plate(high: usize, of: impl Fn(f64, f64) -> f32 + Sync) -> Plate {
    let mut data = vec![0.0f32; 2 * high * high];
    rows(&mut data, 2 * high, |y, row| {
        let lat = (0.5 - (y as f64 + 0.5) / high as f64) * PI;
        for (x, to) in row.iter_mut().enumerate() {
            *to = of(lat, (x as f64 + 0.5) / high as f64 * PI);
        }
    });
    Plate {
        wide: 2 * high,
        high,
        values: 1,
        data,
        left: 0.0,
        middle: None,
    }
}

/// The mean around each place, `reach` radians to each side.
pub fn around(p: &Plate, reach: f64) -> Plate {
    let r = (reach / PI * p.high as f64).max(1.0);
    let mut out = p.clone();
    let (w, h) = (p.wide as isize, p.high as isize);
    // Along the rows, wider towards the poles, and then down.
    rows(&mut out.data, p.wide, |y, row| {
        let lat = (0.5 - (y as f64 + 0.5) / h as f64) * PI;
        let r = ((r / lat.cos().max(1e-3)) as isize).clamp(1, w / 2 - 1);
        let at = |x: isize| p.data[y * p.wide + x.rem_euclid(w) as usize] as f64;
        let mut sum: f64 = (-r..=r).map(at).sum();
        for x in 0..w {
            row[x as usize] = (sum / (2 * r + 1) as f64) as f32;
            sum += at(x + r + 1) - at(x - r);
        }
    });
    let across = out.data.clone();
    let r = r as isize;
    rows(&mut out.data, p.wide, |y, row| {
        for (x, to) in row.iter_mut().enumerate() {
            let sum: f32 = (-r..=r)
                .map(|d| {
                    let (y, x) = match y as isize + d {
                        // Over the pole and down on the other side.
                        y if y < 0 => (-1 - y, (x + p.wide / 2) % p.wide),
                        y if y >= h => (2 * h - 1 - y, (x + p.wide / 2) % p.wide),
                        y => (y, x),
                    };
                    across[y as usize * p.wide + x]
                })
                .sum();
            *to = sum / (2 * r + 1) as f32;
        }
    });
    out
}

/// How steep `high` (in radii) is to the east and to the north, over `step` radians.
pub fn lean(high: &Plate, lat: f64, lon: f64, step: f64) -> [f32; 2] {
    let h = |lat: f64, lon: f64| {
        let (lat, lon) = match lat {
            l if l > FRAC_PI_2 => (PI - l, lon + PI),
            l if l < -FRAC_PI_2 => (-PI - l, lon + PI),
            l => (l, lon),
        };
        high.look::<1>(lat, lon)[0]
    };
    let aside = step / lat.cos().max(step);
    let by = 0.5 / step as f32;
    [
        (h(lat, lon + aside) - h(lat, lon - aside)) * by,
        (h(lat + step, lon) - h(lat - step, lon)) * by,
    ]
}

/// The mosaic as its ground would look under an even light: brightness against what is
/// two degrees around it, about 1, and that brightness around it.
pub fn bared(light: &Plate, high: &Plate) -> (Plate, Plate) {
    let small = plate(ROWS, |lat, lon| {
        let part = PI / ROWS as f64 / 4.0;
        let one = |k: i32| {
            let (a, b) = ((k % 4) as f64 - 1.5, (k / 4) as f64 - 1.5);
            light.look::<1>(lat + a * part, lon + b * part)[0]
        };
        (0..16).map(one).sum::<f32>() / 16.0
    });
    let wide = around(&small, 2f64.to_radians());
    let step = 0.5 * PI / ROWS as f64;
    let leans: Vec<[f32; 2]> = {
        let mut out = vec![[0.0f32; 2]; 2 * ROWS * ROWS];
        rows(&mut out, 2 * ROWS, |y, row| {
            let lat = (0.5 - (y as f64 + 0.5) / ROWS as f64) * PI;
            for (x, to) in row.iter_mut().enumerate() {
                *to = lean(high, lat, (x as f64 + 0.5) / ROWS as f64 * PI, step);
            }
        });
        out
    };
    let count = (180.0 / APART) as usize;
    let mut fits = vec![[0.0f32; 2]; 2 * count * count];
    rows(&mut fits, 1, |k, to| {
        let lat = (0.5 - ((k / (2 * count)) as f64 + 0.5) / count as f64) * PI;
        let lon = ((k % (2 * count)) as f64 + 0.5) / count as f64 * PI;
        let reach = (2.2 * AROUND / 180.0 * ROWS as f64) as isize;
        let y0 = ((0.5 - lat / PI) * ROWS as f64) as isize;
        let (sa, ca) = lat.sin_cos();
        // Sums for 1, east, north.
        let mut m = [[0.0f64; 3]; 3];
        let mut v = [0.0f64; 3];
        for y in (y0 - reach).max(0)..(y0 + reach).min(ROWS as isize) {
            let la = (0.5 - (y as f64 + 0.5) / ROWS as f64) * PI;
            let across = (reach as f64 / la.cos().max(0.05)).min(ROWS as f64) as isize;
            let x0 = (lon / PI * ROWS as f64) as isize;
            let hop = (across / reach).max(1) as usize;
            for x in (x0 - across..x0 + across).step_by(2 * hop) {
                let lo = (x as f64 + 0.5) / ROWS as f64 * PI;
                let near = sa * la.sin() + ca * la.cos() * (lo - lon).cos();
                let far = near.clamp(-1.0, 1.0).acos().to_degrees() / AROUND;
                let at = y as usize * 2 * ROWS + x.rem_euclid(2 * ROWS as isize) as usize;
                let mean = wide.data[at];
                let bright = small.data[at] / mean.max(1e-3);
                // Black shadow, and night.
                if far > 2.2 || mean < 0.02 || bright < 0.35 {
                    continue;
                }
                let much = (-0.5 * far * far).exp();
                let l = [1.0, leans[at][0] as f64, leans[at][1] as f64];
                for i in 0..3 {
                    v[i] += much * l[i] * bright as f64;
                    (0..3).for_each(|j| m[i][j] += much * l[i] * l[j]);
                }
            }
        }
        // Not steeper than the ground tells: a little is held back.
        m[1][1] += 1e-4 * m[0][0] + 1e-9;
        m[2][2] += 1e-4 * m[0][0] + 1e-9;
        m[0][0] += 1e-9;
        for i in 0..3 {
            for j in 0..3 {
                if i != j {
                    let by = m[j][i] / m[i][i];
                    (0..3).for_each(|k| m[j][k] -= by * m[i][k]);
                    v[j] -= by * v[i];
                }
            }
        }
        to[0] = [1, 2].map(|i| (v[i] / m[i][i]) as f32);
    });
    let strong: f32 = fits.iter().map(|f| f[0].hypot(f[1])).sum::<f32>() / fits.len() as f32;
    println!("  light and shade against measured slopes: {strong:.2} for each unit of slope");
    let one = |i: usize| Plate {
        wide: 2 * count,
        high: count,
        values: 1,
        data: fits.iter().map(|f| f[i]).collect(),
        left: 0.0,
        middle: None,
    };
    let (east, north) = (one(0), one(1));
    let mut out = light.clone();
    let step = 0.5 * PI / light.high as f64;
    let (long, tall, left) = (light.wide, light.high, light.left);
    rows(&mut out.data, long, |y, row| {
        let lat = (0.5 - (y as f64 + 0.5) / tall as f64) * PI;
        for (x, to) in row.iter_mut().enumerate() {
            let lon = left + (x as f64 + 0.5) / long as f64 * TAU;
            let [e, n] = lean(high, lat, lon, step);
            let told = 1.0 + e * east.look::<1>(lat, lon)[0] + n * north.look::<1>(lat, lon)[0];
            let mean = wide.look::<1>(lat, lon)[0];
            let is = *to / mean.max(1e-3);
            let bare = is / told.clamp(0.3, 2.2);
            // In the dark, or nearly, nothing is told.
            let sure = close(0.25, 0.60, told) * close(0.12, 0.45, is) * close(0.015, 0.05, mean);
            *to = 1.0 + sure * (bare - 1.0);
        }
    });
    (out, wide)
}

/// [`noise::grown`] at a latitude and longitude. Made up.
pub fn grown(lat: f64, lon: f64, from_to: (f64, f64), keeps: f64, seed: u32) -> f32 {
    let v = [lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()];
    noise::grown(v, from_to, keeps, seed) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hilly ground of one colour, lit from one side, is one colour again.
    #[test]
    fn what_the_sun_did_is_taken_back() {
        let high = plate(720, |lat, lon| {
            0.004 * (40.0 * lat).sin() as f32 * (40.0 * lon).cos() as f32
        });
        let light = plate(720, |lat, lon| {
            let [e, n] = lean(&high, lat, lon, 0.001);
            0.4 * (1.0 + 1.5 * e - 0.8 * n)
        });
        let (bare, _) = bared(&light, &high);
        let off = |p: &Plate, by: f32| {
            let some = p.data[p.wide * 200..p.wide * 520].iter();
            let sum: f32 = some.clone().map(|v| (v * by - 1.0).powi(2)).sum();
            (sum / some.len() as f32).sqrt()
        };
        let (was, is) = (off(&light, 2.5), off(&bare, 1.0));
        assert!(was > 0.08 && is < 0.25 * was, "{was} {is}");
    }
}
