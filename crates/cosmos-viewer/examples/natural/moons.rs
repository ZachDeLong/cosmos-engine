//! The moons' maps: which pictures, and what is done to them (ADR-070,
//! docs/PLANET-MAPS.md). Relief comes from measured heights where there are some, and
//! else from the pictures' own light and shade ([`super::shading`]).

use super::bared::{around, bared, grown};
use super::craters::Craters;
use super::planet_map::{self, FINER, Kind, Layer, way};
use super::rows::rows;
use super::shading::{Relief, Sun, Told};
use super::{
    Any, Edge, Plate, Size, byte, close, eight, heights, layer, light, same, save_jpeg, screen,
    source,
};
use super::{jpeg, tiff, tiff_as};
use cosmos_reference::small;
use jpeg_encoder::{ColorType, Encoder, QuantizationTableType, SamplingFactor};
use std::f64::consts::FRAC_PI_2;
use std::path::Path;

/// What the pictures of a moon become.
struct Moon<'a> {
    /// How bright each place is, as light.
    light: Plate,
    /// Heights that are known, in radii, and whether that is so everywhere.
    known: Option<Plate>,
    measured: bool,
    /// Hills that are made up, in radii, for ground that no picture shows well.
    made_up: Option<Plate>,
    /// Half its axes in kilometres: to its planet, along its way, to its north pole.
    axes: [f64; 3],
    /// The program knows these axes itself (`cosmos_reference::small`): what the map holds
    /// is over them.
    apart: bool,
    /// See [`Relief`]. Without: no relief is read out of the pictures.
    steep: Option<(f32, f32)>,
    /// Where the Sun stood, if that is known.
    sun: Option<Sun<'a>>,
    /// The mean of its colours comes out as this.
    mean: f32,
    /// How much of what is brighter or darker than two degrees around it is left: less
    /// where the ground has one colour, for there it is light and shade that no slope
    /// explained.
    spots: f32,
    /// How much of that is taken back for what is only some texels wide, where it is the
    /// archive's noise and the joins of its pictures.
    calm: f32,
    /// How far stretches with much contrast and with little are brought together, 0 to 1:
    /// where sharp pictures and blurred ones meet, the join shows less.
    level: f32,
    /// How much of the light and shade that a slope explains is taken out. The rest stays,
    /// for ground under a high Sun would be bare of all that the pictures show.
    baked_out: f32,
    /// How full of craters it is, 0 to 1: they are put where the pictures show no relief.
    full: f32,
    /// Where that may be: nowhere on ground that is known to have none.
    may: Option<&'a (dyn Fn(f64, f64) -> f32 + Sync)>,
    /// What red, green and blue of a place are against its light.
    tone: &'a (dyn Fn(f64, f64) -> [f32; 3] + Sync),
    /// Pixels along a face, and quality: slopes, colours, heights.
    slopes: (u32, u8),
    colours: (u32, u8),
    heights: (u32, u8),
}

type Texel = Told;

/// Every `by` times `by` of `size` times `size` made one.
fn fewer<const N: usize>(from: &[[f32; N]], size: usize, by: usize) -> Vec<[f32; N]> {
    let small = size / by;
    let share = 1.0 / (by * by) as f32;
    let mut out = vec![[0.0; N]; small * small];
    for (k, v) in from.iter().enumerate() {
        let to = &mut out[k / size / by * small + k % size / by];
        (0..N).for_each(|i| to[i] += v[i] * share);
    }
    out
}

fn put(kind: Kind, face: u32, range: f32, faces: [Vec<u8>; 6]) -> Layer {
    let bytes: usize = faces.iter().map(Vec::len).sum();
    println!(
        "  {kind:?}, {face} pixels a face: {:.2} MB",
        bytes as f64 / 1e6
    );
    Layer {
        kind,
        face,
        range,
        faces,
    }
}

/// Put made-up heights where relief is missing (`Told`), as slopes and heights. `h` has one
/// texel more all around.
fn fill(
    out: &mut [Texel],
    h: &[f32],
    (n, face): (usize, usize),
    by: f32,
    may: impl Fn(f64, f64) -> f32 + Sync,
) {
    let w = n + 2;
    rows(out, n, |y, row| {
        for (x, t) in row.iter_mut().enumerate() {
            let mut much = by * t[4];
            if much <= 0.0 {
                continue;
            }
            let k = (y + 1) * w + x + 1;
            // Along the face's own two ways, and from there to east and north.
            let at = |x: f64, y: f64| {
                let v = way(face, x, y, n as u32);
                let l = v.iter().map(|x| x * x).sum::<f64>().sqrt();
                v.map(|x| x / l)
            };
            let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
            let v = at(px, py);
            much *= may(v[2].asin(), v[1].atan2(v[0]));
            let less =
                |a: [f64; 3], b: [f64; 3]| -> [f64; 3] { std::array::from_fn(|i| a[i] - b[i]) };
            let a = less(at(px + 1.0, py), at(px - 1.0, py));
            let b = less(at(px, py + 1.0), at(px, py - 1.0));
            let flat = v[0].hypot(v[1]).max(1e-6);
            let east = [-v[1] / flat, v[0] / flat, 0.0];
            let north = [-v[2] * v[0] / flat, -v[2] * v[1] / flat, flat];
            let dot = |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| a[i] * b[i]).sum::<f64>();
            let (ae, an, be, bn) = (dot(a, east), dot(a, north), dot(b, east), dot(b, north));
            let (ha, hb) = ((h[k + 1] - h[k - 1]) as f64, (h[k + w] - h[k - w]) as f64);
            let det = ae * bn - an * be;
            let (se, sn) = ((ha * bn - hb * an) / det, (hb * ae - ha * be) / det);
            t[0] += much * h[k];
            t[1] += much * se as f32;
            t[2] += much * sn as f32;
        }
    });
}

impl Moon<'_> {
    fn made(self, size: Size) -> Result<Vec<Layer>, Any> {
        let radius = (self.axes[0] * self.axes[1] * self.axes[2]).cbrt();
        // An egg: how far its surface is from its middle.
        let egg = |v: [f64; 3]| -> f64 {
            if self.apart {
                return 0.0;
            }
            let long = |v: [f64; 3]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
            let q: [f64; 3] = std::array::from_fn(|i| v[i] / self.axes[i]);
            long(v) / long(q) / radius - 1.0
        };
        let high = |lat: f64, lon: f64| -> f64 {
            let (lat, lon) = match lat {
                l if l > FRAC_PI_2 => (2.0 * FRAC_PI_2 - l, lon + 2.0 * FRAC_PI_2),
                l if l < -FRAC_PI_2 => (-2.0 * FRAC_PI_2 - l, lon + 2.0 * FRAC_PI_2),
                l => (l, lon),
            };
            let ((sa, ca), (so, co)) = (lat.sin_cos(), lon.sin_cos());
            let known = self.known.as_ref().map(|h| h.look::<1>(lat, lon)[0]);
            let more = self.made_up.as_ref().map(|h| h.look::<1>(lat, lon)[0]);
            egg([ca * co, ca * so, sa]) + (known.unwrap_or(0.0) + more.unwrap_or(0.0)) as f64
        };
        let full = self.slopes.0.max(self.colours.0);
        // There is nothing finer in the pictures, so a large map is one like the usual.
        let face_of = |usual: u32| size.face(usual).min(usual);
        let n = full as usize;
        let wide = FRAC_PI_2 / full as f64;
        // Height, slopes, and how much brighter relief made a place.
        let mut all: Vec<Vec<Texel>> = vec![];
        let mut paint: Vec<Vec<[f32; 3]>> = vec![];
        let soft = softened(&self.light, 90);
        // Half a degree: what is left of a picture that is smeared.
        let calm = softened(&self.light, 512);
        let close = softened(&self.light, 1024);
        let (loud, usual) = contrast(&close, &soft);
        let more = (self.full > 0.0).then(|| Craters::new(self.full, 11));
        // As steep as what comes out of the pictures.
        let by = more.as_ref().map_or(0.0, |c| {
            let h = c.face(0, n);
            let w = n + 2;
            let rise = |k: usize| (h[k + 1] - h[k - 1]) as f64 / (2.0 * wide);
            let some = (1..n)
                .step_by(5)
                .flat_map(|y| (1..n).step_by(5).map(move |x| y * w + x));
            let (sum, all) = some.fold((0.0, 0), |s, k| (s.0 + rise(k).powi(2), s.1 + 1));
            let is = (sum / all as f64).sqrt() as f32;
            println!("  made-up craters: slopes of {is:.3}");
            self.steep.map_or(0.0, |s| s.0) / is
        });
        let mut one = |face: usize, mut out: Vec<Texel>| {
            if let Some(craters) = &more {
                let h = craters.face(face, n);
                fill(&mut out, &h, (n, face), by, |lat, lon| {
                    self.may.map_or(1.0, |may| may(lat, lon))
                });
            }
            rows(&mut out, n, |y, row| {
                for (x, t) in row.iter_mut().enumerate() {
                    let v = way(face, x as f64 + 0.5, y as f64 + 0.5, full);
                    let (lat, lon) = (v[2].atan2(v[0].hypot(v[1])), v[1].atan2(v[0]));
                    let step = 0.5 * wide;
                    let aside = step / lat.cos().max(step);
                    t[0] += high(lat, lon) as f32;
                    t[1] += ((high(lat, lon + aside) - high(lat, lon - aside)) / wide) as f32;
                    t[2] += ((high(lat + step, lon) - high(lat - step, lon)) / wide) as f32;
                }
            });
            let mut colour = vec![[0.0f32; 3]; n * n];
            rows(&mut colour, n, |y, row| {
                for (x, to) in row.iter_mut().enumerate() {
                    let mut sum = 0.0;
                    for k in 0..4 {
                        let (dx, dy) = (0.25 + 0.5 * (k % 2) as f64, 0.25 + 0.5 * (k / 2) as f64);
                        let v = way(face, x as f64 + dx, y as f64 + dy, full);
                        let (lat, lon) = (v[2].atan2(v[0].hypot(v[1])), v[1].atan2(v[0]));
                        sum += 0.25 * self.light.look::<1>(lat, lon)[0];
                    }
                    let v = way(face, x as f64 + 0.5, y as f64 + 0.5, full);
                    let (lat, lon) = (v[2].atan2(v[0].hypot(v[1])), v[1].atan2(v[0]));
                    let smeared = out[y * n + x][5];
                    let grain = sum / close.look::<1>(lat, lon)[0].max(1e-3);
                    let grain = grain.clamp(0.6, 1.6).powf(self.calm * (1.0 - self.spots));
                    sum += smeared * (calm.look::<1>(lat, lon)[0] - sum);
                    let bare = (sum + 0.012) * (-self.baked_out * out[y * n + x][3]).exp() - 0.012;
                    let around = soft.look::<1>(lat, lon)[0].max(1e-3);
                    let here = loud.look::<1>(lat, lon)[0].max(1e-3).sqrt();
                    let level = (usual / here).powf(self.level).clamp(0.5, 1.6);
                    let bare = (bare.max(1e-3) / around).powf(self.spots * level);
                    let bare = around * bare * grain;
                    *to = (self.tone)(lat, lon).map(|c| c * bare);
                }
            });
            all.push(out);
            paint.push(colour);
        };
        match self.steep {
            Some((steep, trust)) => Relief {
                light: &self.light,
                known: self.known.as_ref(),
                measured: self.measured,
                size: full,
                steep,
                trust,
                sun: self.sun,
            }
            .faces(one),
            None => (0..6).for_each(|k| one(k, vec![[0.0; 6]; n * n])),
        }

        // Colours. The faces are a little unequal, which is no matter for a mean.
        let mut sum = 0.0f64;
        paint
            .iter()
            .flatten()
            .for_each(|c| sum += (0.21 * c[0] + 0.72 * c[1] + 0.07 * c[2]) as f64);
        let mean = (sum / (6 * n * n) as f64) as f32;
        println!("  mean light {mean:.3}");
        let by = self.mean / mean;
        let (face, fine) = (face_of(self.colours.0), size.fine(self.colours.1));
        let mut faces: [Vec<u8>; 6] = Default::default();
        for (to, c) in faces.iter_mut().zip(&paint) {
            let c = fewer(c, n, (full / face) as usize);
            let data: Vec<u8> = c
                .iter()
                .flat_map(|c| c.map(|v| byte(screen(shoulder(v * by)))))
                .collect();
            *to = match self.apart {
                true => save_even(&data, face, fine)?,
                false => save_jpeg(&data, face, face, true, fine)?,
            };
        }
        let mut layers = vec![put(Kind::Colour, face, 1.0, faces)];
        drop(paint);

        // Slopes: where it is steeper than all but a two-thousandth, it is cut.
        let mut some: Vec<f32> = all
            .iter()
            .flatten()
            .step_by(61)
            .map(|t| t[1].abs().max(t[2].abs()))
            .collect();
        some.sort_by(f32::total_cmp);
        let range = some[some.len() - some.len() / 2000].max(0.01);
        println!(
            "  slopes: half below {:.3}, cut at {range:.3}",
            some[some.len() / 2]
        );
        let (face, fine) = (face_of(self.slopes.0), size.fine(self.slopes.1));
        let mut faces: [Vec<u8>; 6] = Default::default();
        for (to, t) in faces.iter_mut().zip(&all) {
            let t = fewer(t, n, (full / face) as usize);
            let of = |v: usize| {
                t.iter()
                    .map(move |t| byte((t[v] / range * 127.0 + 128.0) / 255.0))
            };
            let data: Vec<u8> = of(1).chain(of(2)).collect();
            *to = save_jpeg(&data, face, 2 * face, false, fine)?;
        }
        layers.push(put(Kind::Slopes, face, range, faces));

        // Heights.
        let most = all.iter().flatten().map(|t| t[0].abs());
        let range = most.fold(1e-4f32, f32::max) * 1.001;
        println!(
            "  heights: up to {:.2} km from {radius:.1}",
            range as f64 * radius
        );
        let (face, fine) = (face_of(self.heights.0), size.fine(self.heights.1));
        let mut faces: [Vec<u8>; 6] = Default::default();
        for (to, t) in faces.iter_mut().zip(&all) {
            let t = fewer(t, n, (full / face) as usize);
            *to = in_two(
                &t.iter().map(|t| t[0] / range).collect::<Vec<_>>(),
                face,
                fine,
            )?;
        }
        layers.push(put(Kind::Heights, face, range, faces));
        Ok(layers)
    }
}

/// A picture of ground that is nearly of one colour: its colour is kept to one step in 256,
/// or a grey world gets pink and green stains.
fn save_even(data: &[u8], wide: u32, quality: u8) -> Result<Vec<u8>, Any> {
    let mut out = vec![];
    let mut e = Encoder::new(&mut out, quality);
    e.set_progressive(true);
    e.set_optimized_huffman_tables(true);
    e.set_sampling_factor(SamplingFactor::F_2_2);
    // The table is scaled with the quality as the usual one is.
    let by = if quality < 50 {
        5000 / quality as u32
    } else {
        200 - 2 * quality as u32
    };
    let even = [(200 / by.max(1)).clamp(1, 255) as u16; 64];
    e.set_quantization_tables(
        QuantizationTableType::Default,
        QuantizationTableType::Custom(Box::new(even)),
    );
    e.encode(data, wide as u16, wide as u16, ColorType::Rgb)?;
    Ok(out)
}

/// White stays below white, without a hard edge.
fn shoulder(v: f32) -> f32 {
    if v < 0.7 {
        v
    } else {
        0.7 + 0.3 * (1.0 - (-(v - 0.7) / 0.3).exp())
    }
}

/// Heights from -1 to 1 as a coarse picture, and what is left over after the JPEG of it
/// as a fine one below ([`Kind::Heights`]).
fn in_two(h: &[f32], face: u32, fine: u8) -> Result<Vec<u8>, Any> {
    let coarse: Vec<u8> = h
        .iter()
        .map(|h| (h * 127.0 + 128.5).clamp(0.0, 255.0) as u8)
        .collect();
    let mut data = coarse.clone();
    data.resize(2 * coarse.len(), 128);
    let first = save_jpeg(&data, face, 2 * face, false, fine)?;
    // As the program will see it.
    let layer = Layer {
        kind: Kind::Heights,
        face,
        range: 1.0,
        faces: std::array::from_fn(|_| first.clone()),
    };
    let seen = planet_map::pixels(&layer, 0)?;
    for (k, h) in h.iter().enumerate() {
        let left = h * 127.0 + 128.0 - seen[2 * k] as f32;
        data[coarse.len() + k] = (left * FINER + 128.5).clamp(0.0, 255.0) as u8;
    }
    save_jpeg(&data, face, 2 * face, false, fine)
}

/// Paul Schenk's maps of Saturn's moons in infrared, green and ultraviolet. His page
/// does not say where they begin: at 0 degrees east, to a quarter of a degree, by the
/// maps of the USGS and the DLR, which say it (research/notes/moons.md).
fn cassini(raw: &Path, name: &str, by: usize, white: [f32; 2]) -> Result<(Plate, Plate), Any> {
    let path = source(raw, &format!("{name}-colour"))?;
    let of = |v: f64| light(v as f32 / 255.0);
    // Mimas is turned there by 4 degrees against the map of the DLR, on which Herschel is
    // where the IAU has it, and which is the sharper one.
    let (grey, left) = if name == "mimas" {
        let path = source(raw, "mimas-dlr")?;
        let mut grey = tiff(&path, by, Edge::InFile, of)?;
        herschel(raw, &mut grey)?;
        (grey, 4.0)
    } else {
        let mix = Some([0.35, 0.45, 0.2]);
        (tiff_as(&path, by, Edge::Page(0.0), of, mix)?, 0.0)
    };
    let mut tone = tiff(&path, 8, Edge::Page(left), of)?;
    // An eye sees neither the infrared nor the ultraviolet: about half of the way from
    // green to the one, and a third to the other.
    tone.change(|_, _, c| {
        let g = c[1].max(1e-3);
        [
            (c[0].max(1e-3) / g).powf(0.5).ln(),
            0.0,
            (c[2].max(1e-3) / g).powf(0.35).ln(),
        ]
    });
    // The maps were balanced each for itself. The whole moon gets the colour that it has
    // to the eye (`white`, by eye after Cassini's pictures in natural colours), and its
    // places keep a part of what sets them apart.
    let (mut sum, mut all) = ([0.0f64; 2], 0.0f64);
    for y in 0..tone.high {
        let share = tone.lat_lon(0, y).0.cos();
        for x in 0..tone.wide {
            let c = tone.at(x, y);
            sum = [sum[0] + share * c[0] as f64, sum[1] + share * c[2] as f64];
            all += share;
        }
    }
    let mean = sum.map(|s| (s / all) as f32);
    // The blue of Mimas begins and ends where its pictures do: none of it is kept.
    let calm = if name == "mimas" { 0.0 } else { 1.0 };
    tone.change(|_, _, c| {
        // Along the way from blue ice to red dust. Green and violet are no colours of
        // such ground, but of filters that were taken from different sides.
        let x = calm * (0.6 * (c[0] - mean[0]) - 0.4 * (c[2] - mean[1]));
        let (red, blue) = (white[0] * (0.8 * x).exp(), white[1] * (-1.2 * x).exp());
        let y = 0.21 * red + 0.72 + 0.07 * blue;
        [red / y, 1.0 / y, blue / y]
    });
    Ok((grey, tone.round_poles()))
}

/// Where a place is in Cassini's best view of Mimas, in radii to the right and down, and how
/// much the map takes from there: nothing that is seen too much aslant or is too near the
/// night on the right.
fn best_view(lat: f64, lon: f64) -> (f64, f64, f32) {
    let ((sa, ca), (so, co)) = (
        (-11f64).to_radians().sin_cos(),
        212f64.to_radians().sin_cos(),
    );
    let ((z, v), (s, c)) = (lat.sin_cos(), lon.sin_cos());
    let (p, q) = (v * c, v * s);
    let ahead = p * co + q * so;
    let (x, y) = (q * co - p * so, sa * ahead - z * ca);
    let up = ca * ahead + sa * z;
    let share = close(0.32, 0.55, up as f32) * (1.0 - close(0.60, 0.80, x as f32));
    (x, y, share)
}

/// Lay Cassini's best view of Mimas, with the crater Herschel, over the map: six pictures
/// of 13 February 2010, 240 m a pixel, as if seen from far away over 11 degrees south,
/// 212 degrees east. Its places were found again on the map by what they look like, in 52
/// stretches, and these two sums of powers take one to the other: half of them fit within
/// 0.6 degrees, a tenth misses by more than 1.5 (research/notes/moons.md).
fn herschel(raw: &Path, map: &mut Plate) -> Result<(), Any> {
    // By 1, y, y2, y3, x, xy, xy2, x2, x2y, x3.
    const TO: [[f64; 10]; 2] = [
        [
            1016.07, -20.91, -17.70, -0.50, 778.73, 6.77, -0.91, -9.97, -0.74, 1.66,
        ],
        [
            1006.76, 876.66, -10.32, -4.36, -1.33, 14.46, 1.45, 0.77, 3.44, 1.44,
        ],
    ];
    let of = |v: f64| light(v as f32 / 255.0);
    let path = source(raw, "mimas-herschel")?;
    let photo = tiff(&path, 1, Edge::Page(0.0), of)?;
    let (n, wide) = (map.wide, map.wide);
    let mut over = Plate {
        wide,
        high: map.high,
        values: 1,
        data: vec![0.0; wide * map.high],
        left: map.left,
        middle: None,
    };
    let mut much = vec![0.0f32; over.data.len()];
    let places: Vec<(f64, f64)> = (0..over.data.len())
        .map(|k| map.lat_lon(k % n, k / n))
        .collect();
    for (k, (lat, lon)) in places.iter().enumerate() {
        let (x, y, share) = best_view(*lat, *lon);
        if share <= 0.0 {
            continue;
        }
        let t = [
            1.0,
            y,
            y * y,
            y * y * y,
            x,
            x * y,
            x * y * y,
            x * x,
            x * x * y,
            x * x * x,
        ];
        let [px, py] = TO.map(|c| c.iter().zip(t).map(|(a, b)| a * b).sum::<f64>());
        if px < 0.0 || py < 0.0 || px >= 1998.0 || py >= 1998.0 {
            continue;
        }
        let (x0, y0) = (px as usize, py as usize);
        let (fx, fy) = (px.fract() as f32, py.fract() as f32);
        let at = |x: usize, y: usize| photo.at(x, y)[0];
        let high = at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx;
        let low = at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx;
        over.data[k] = high * (1.0 - fy) + low * fy;
        much[k] = share;
    }
    // As bright as the map is around there: the picture has day and evening in it.
    let (theirs, ours) = (softened(&over, 60), softened(map, 60));
    for (k, (lat, lon)) in places.into_iter().enumerate() {
        if much[k] > 0.0 {
            let by = ours.look::<1>(lat, lon)[0] / theirs.look::<1>(lat, lon)[0].max(1e-3);
            map.data[k] += much[k] * (over.data[k] * by - map.data[k]);
        }
    }
    Ok(())
}

/// A basin that is too wide for light and shade to tell its depth: where it is, how wide
/// and how deep, and how high the mountain in its middle, in kilometres.
struct Basin(f64, f64, f64, f64, f64);

/// Known basins as heights in radii. From the literature, and from memory.
fn basins(radius: f64, all: &[Basin]) -> Plate {
    const HIGH: usize = 720;
    let mut data = vec![0.0f32; 2 * HIGH * HIGH];
    for (k, to) in data.iter_mut().enumerate() {
        let lat = FRAC_PI_2 - (k / (2 * HIGH)) as f64 / HIGH as f64 * 2.0 * FRAC_PI_2;
        let lon = (k % (2 * HIGH)) as f64 / HIGH as f64 * 2.0 * FRAC_PI_2;
        for Basin(at, east, wide, deep, peak) in all {
            let (a, e) = (at.to_radians(), east.to_radians());
            let near = lat.sin() * a.sin() + lat.cos() * a.cos() * (lon - e).cos();
            let q = near.clamp(-1.0, 1.0).acos() * radius / (0.5 * wide);
            // A flat floor, a wall, a rim that falls off outside.
            let wall = close(0.55, 1.0, q as f32) as f64;
            let rim = 0.1 * deep * (-((q - 1.0) / 0.22).powi(2)).exp();
            let hill = peak * (-(q / 0.13).powi(2)).exp();
            *to += ((deep * (wall - 1.0) + rim + hill) / radius) as f32;
        }
    }
    let plate = Plate {
        wide: 2 * HIGH,
        high: HIGH,
        values: 1,
        data,
        left: 0.0,
        middle: None,
    };
    plate.round_poles()
}

fn saturns(
    raw: &Path,
    size: Size,
    name: &str,
    axes: [f64; 3],
    (steep, trust, mean, spots, full): (f32, f32, f32, f32, f32),
    white: [f32; 2],
    known: &[Basin],
) -> Result<Vec<Layer>, Any> {
    let (light, tone) = cassini(raw, name, 1, white)?;
    let radius = (axes[0] * axes[1] * axes[2]).cbrt();
    Moon {
        light: light.round_poles(),
        known: (!known.is_empty()).then(|| basins(radius, known)),
        measured: false,
        made_up: None,
        axes,
        apart: false,
        steep: Some((steep, trust)),
        sun: (name == "mimas").then_some(Sun {
            over: (2f64.to_radians(), 200f64.to_radians()),
            share: &|lat, lon| best_view(lat, lon).2,
        }),
        mean,
        spots,
        calm: 0.0,
        level: 0.0,
        baked_out: 0.75,
        full,
        may: None,
        tone: &|lat, lon| tone.look::<3>(lat, lon),
        slopes: (2048, 42),
        colours: (2048, 60),
        heights: (1024, 42),
    }
    .made(size)
}

/// A grey mosaic of the USGS, its gaps filled. `power`: how much more contrast it gets.
fn mosaic(raw: &Path, folder: &str, power: f32) -> Result<Plate, Any> {
    let of = |v: f64| (v as f32 / 255.0).powf(power);
    let mut grey = tiff(&source(raw, folder)?, 1, Edge::InFile, of)?;
    grey.fill(|_, _, v| v[0] > 0.002);
    Ok(grey.round_poles())
}

/// How far each stretch of three degrees differs from what is two degrees around it: the
/// mean square, as a logarithm of light, and the usual root of it.
fn contrast(close: &Plate, soft: &Plate) -> (Plate, f32) {
    let mut each = close.clone();
    let (wide, high) = (close.wide, close.high);
    rows(&mut each.data, wide, |y, row| {
        let lat = (0.5 - (y as f64 + 0.5) / high as f64) * 2.0 * FRAC_PI_2;
        for (x, v) in row.iter_mut().enumerate() {
            let lon = close.left + (x as f64 + 0.5) / wide as f64 * 4.0 * FRAC_PI_2;
            let around = soft.look::<1>(lat, lon)[0].max(1e-3);
            *v = (v.max(1e-3) / around).ln().powi(2);
        }
    });
    let loud = softened(&each, 60);
    let mut some = loud.data.clone();
    some.sort_by(f32::total_cmp);
    let usual = some[some.len() / 2].max(1e-6).sqrt();
    (loud, usual)
}

/// The same picture with so many rows.
fn softened(grey: &Plate, high: usize) -> Plate {
    let mut soft = vec![0.0f32; 2 * high * high];
    let mut some = vec![0.0f32; 2 * high * high];
    let (bx, by) = (
        grey.wide as f64 / (2 * high) as f64,
        grey.high as f64 / high as f64,
    );
    for y in 0..grey.high {
        for x in 0..grey.wide {
            let k = (y as f64 / by) as usize * 2 * high + (x as f64 / bx) as usize;
            soft[k] += grey.data[y * grey.wide + x];
            some[k] += 1.0;
        }
    }
    let data = soft.iter().zip(some).map(|(v, n)| v / n.max(1.0)).collect();
    let soft = Plate {
        wide: 2 * high,
        high,
        values: 1,
        data,
        left: grey.left,
        middle: None,
    };
    soft.round_poles()
}

/// Colours by eye for a map that has none: what is `dark` and what is `bright` between
/// these two.
fn grey_tone(
    grey: &Plate,
    dark: [f32; 3],
    bright: [f32; 3],
    (from, to): (f32, f32),
) -> impl Fn(f64, f64) -> [f32; 3] + Sync + use<> {
    // From a small picture, so that light and shade of the relief do not turn colour.
    let soft = softened(grey, 180);
    move |lat, lon| {
        let v = soft.look::<1>(lat, lon)[0];
        let t = close(from, to, v);
        std::array::from_fn(|k| dark[k] + (bright[k] - dark[k]) * t)
    }
}

/// A colour picture's tones against its light, with less of them (`much`), and `white` as
/// what was white.
fn calmed(much: f32, white: [f32; 3]) -> impl Fn(usize, usize, &[f32]) -> [f32; 3] + Sync {
    move |_, _, c| {
        let y = (0.21 * c[0] + 0.72 * c[1] + 0.07 * c[2]).max(1e-3);
        std::array::from_fn(|k| (c[k].max(1e-4) / y).powf(much) * white[k])
    }
}

/// Measured heights as a layer: `of` makes radii over the mean ball of them.
pub fn raised(
    plate: &Plate,
    of: impl Fn(f32) -> f32 + Sync,
    face: u32,
    fine: u8,
) -> Result<Layer, Any> {
    let mut all = vec![];
    for k in 0..6 {
        let mut out = vec![0.0f32; (face * face) as usize];
        rows(&mut out, face as usize, |y, row| {
            for (x, to) in row.iter_mut().enumerate() {
                for s in 0..16 {
                    let (dx, dy) = (0.125 + 0.25 * (s % 4) as f64, 0.125 + 0.25 * (s / 4) as f64);
                    let v = way(k, x as f64 + dx, y as f64 + dy, face);
                    let (lat, lon) = (v[2].atan2(v[0].hypot(v[1])), v[1].atan2(v[0]));
                    *to += of(plate.look::<1>(lat, lon)[0]) / 16.0;
                }
            }
        });
        all.push(out);
    }
    let range = all.iter().flatten().fold(1e-4f32, |m, h| m.max(h.abs())) * 1.001;
    let mut faces: [Vec<u8>; 6] = Default::default();
    for (to, h) in faces.iter_mut().zip(&all) {
        *to = in_two(&h.iter().map(|h| h / range).collect::<Vec<_>>(), face, fine)?;
    }
    Ok(put(Kind::Heights, face, range, faces))
}

/// Vesta and Ceres as Dawn saw and measured them: heights everywhere, and one colour for the
/// whole of each, for no map of their true colours may be passed on. To the eye they are
/// nearly even in colour (NASA's words to PIA19977 for Ceres).
fn dawns(raw: &Path, name: &str, size: Size) -> Result<Vec<Layer>, Any> {
    let is = small::find(name).ok_or("not in the table")?;
    let vesta = name == "Vesta";
    // Vesta's file has metres from her middle, that of Ceres metres over a ball of 470 km.
    let (dem, over) = match vesta {
        true => ("vesta-dem", 0.0),
        false => ("ceres-dem", 470_000.0),
    };
    let radii = is.axes.map(|a| a * 1e3);
    let mut high = tiff(&source(raw, dem)?, 2, Edge::InFile, same)?;
    let all = is.axes.iter().copied().fold(0.0, f64::max) * 1.2e3;
    high = heights(high, (0.6 * all - over) as f32, (all - over) as f32);
    let places = high.clone();
    high.change(|x, y, h| {
        let (lat, lon) = places.lat_lon(x, y);
        let v = [lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()];
        let q: f64 = (0..3)
            .map(|i| (v[i] / radii[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        [((h[0] as f64 + over) * q - 1.0) as f32]
    });
    drop(places);
    let high = high.round_poles();
    let of = |v: f64| v as f32 / 255.0;
    let (folder, by) = match vesta {
        true => ("vesta-mosaic", 3),
        false => ("ceres-mosaic-20", 1),
    };
    let mut grey = tiff(&source(raw, folder)?, by, Edge::InFile, of)?;
    grey.fill(|_, _, v| v[0] > 0.012);
    let grey = grey.round_poles();
    let (mut bare, wide) = bared(&grey, &high);
    // Bright and dark lands: what is 20 degrees wide and less. The rest was the Sun, which
    // stood lower the farther from the equator.
    let land = around(&wide, 12f64.to_radians());
    let places = bare.clone();
    bare.change(|x, y, v| {
        let (lat, lon) = places.lat_lon(x, y);
        let land = wide.look::<1>(lat, lon)[0] / land.look::<1>(lat, lon)[0].max(1e-3);
        // Close to the poles the Sun was too low to tell.
        let sunny = close(0.96, 0.84, lat.abs().sin() as f32);
        let more = if vesta { 1.6 } else { 1.0 };
        let mut v = (v[0] * land.clamp(0.4, 2.5)).powf(more * sunny);
        if !vesta && v > 1.35 {
            // Salt in Occator and elsewhere is five times as bright as the ground, and the
            // mosaic has it as white and no more (Li and others 2016).
            v += 2.6 * close(1.25, 2.3, v);
        }
        [0.1 * v.min(4.5)]
    });
    let tint = is.tint(1.0);
    Moon {
        light: bare,
        known: Some(high),
        measured: true,
        made_up: None,
        axes: is.axes,
        apart: true,
        steep: None,
        sun: None,
        mean: is.light(),
        spots: 1.0,
        calm: 0.0,
        level: 0.0,
        baked_out: 0.0,
        full: 0.0,
        may: None,
        tone: &|_, _| tint,
        slopes: (2048, 40),
        colours: (2048, 78),
        heights: (1024, 60),
    }
    .made(size)
}

/// Where a picture is blurred, 0 to 1: nothing finer than half a degree differs there from
/// what is around it. Seen from far away, and to be filled with what is made up.
fn blurry(grey: &Plate) -> Plate {
    let few = softened(grey, 1440);
    let mean = around(&few, 0.35f64.to_radians());
    let mut off = few.clone();
    off.change(|x, y, v| {
        let mean = mean.data[y * mean.wide + x].max(1e-3);
        [((v[0] - mean) / mean).abs()]
    });
    let mut off = around(&around(&off, 1.5f64.to_radians()), 1.5f64.to_radians());
    off.data
        .iter_mut()
        .for_each(|v| *v = close(0.030, 0.008, *v));
    off
}

/// Pluto by New Horizons. South of 30 to 38 degrees it was winter night: what is there is
/// made up. Where it is rust and where pale comes from a picture that shows it far too strong
/// (PIA11707); how strong it is, from the picture in natural colours of 2018.
fn pluto(raw: &Path, size: Size) -> Result<Vec<Layer>, Any> {
    let is = small::find("Pluto").ok_or("not in the table")?;
    let mut high = tiff(&source(raw, "pluto-dem")?, 3, Edge::InFile, same)?;
    // Far from what was measured the ground is level, and hills there are made up.
    let known = {
        let mut seen = high.clone();
        seen.change(|_, _, h| [if h[0].abs() < 12_000.0 { 1.0 } else { 0.0 }]);
        let mut few = softened(&seen, 1440);
        few.data
            .iter_mut()
            .for_each(|v| *v = if *v > 0.99 { 1.0 } else { 0.0 });
        around(&around(&few, 1f64.to_radians()), 1f64.to_radians())
    };
    let known = |lat: f64, lon: f64| close(0.55, 1.0, known.look::<1>(lat, lon)[0]);
    // The dark lands are black in the mosaic. They throw back a tenth, and the ice of Sputnik
    // some nine tenths (Buratti and others 2017).
    let of = |v: f64| v as f32 / 255.0;
    let mut grey = tiff(&source(raw, "pluto-mosaic")?, 3, Edge::InFile, of)?;
    // How far a place is within what was seen.
    let mut seen = grey.clone();
    // All north of 27 degrees south was seen, black or not.
    let north = |y: usize| (y as f64) < grey.high as f64 * 117.0 / 180.0;
    seen.change(|_, y, v| [if north(y) || v[0] > 0.006 { 1.0 } else { 0.0 }]);
    let mut small_seen = softened(&seen, 720);
    small_seen
        .data
        .iter_mut()
        .for_each(|v| *v = if *v > 0.98 { 1.0 } else { 0.0 });
    let soft = around(&around(&small_seen, 2f64.to_radians()), 2f64.to_radians());
    let dark = |lat: f64, lon: f64| 1.0 - close(0.80, 1.0, soft.look::<1>(lat, lon)[0]);
    let places = Plate {
        data: vec![],
        ..grey.clone()
    };
    grey.fill(|x, y, v| {
        let (lat, lon) = places.lat_lon(x, y);
        let seen = v[0] > 0.006 || (y as f64) < places.high as f64 * 117.0 / 180.0;
        seen && small_seen.look::<1>(lat, lon)[0] > 0.98
    });
    let mut grey = grey.round_poles();
    let blurry = blurry(&grey);
    grey.change(|x, y, v| {
        let (lat, lon) = places.lat_lon(x, y);
        // Sputnik's ice is plain and was seen well: nothing is put there.
        let coarse = blurry.look::<1>(lat, lon)[0] * (1.0 - known(lat, lon));
        let much = dark(lat, lon);
        // Bright and dark lands, and smaller things in them.
        let lands = grown(lat, lon, (5.0, 40.0), 0.6, 5);
        let small = grown(lat, lon, (40.0, 2500.0), 0.80, 23);
        let made = (0.75 * much * lands + 0.30 * much.max(coarse) * small).exp();
        [(0.035 + v[0]).powf(1.25) * made]
    });
    let mut c = jpeg(&source(raw, "pluto-color")?, 2, true)?;
    c.left = -2.0 * FRAC_PI_2;
    let there = |c: &[f32]| c[0] > 0.002;
    c.fill(|_, y, v| there(v) && y as f64 * 180.0 / 1481.0 < 117.0);
    c.change(|_, _, c| {
        let ln = |k: usize| (c[k].max(2e-3) / c[1].max(2e-3)).ln();
        // Along the way from pale to rust: greens and violets are of the filters.
        let x = (0.5 * ln(0) - 0.5 * ln(2)).clamp(-0.1, 1.0);
        [x, 0.0, 0.0]
    });
    let c = c.round_poles();
    let dim = softened(&grey, 1440);
    // Red and blue against green in six regions of New Horizons' picture in natural colours
    // ("True Colors of Pluto", NASA 2018), by least squares, Sputnik and the dark
    // land counting more: it leaves 3 % there and 9 % at most. None was paler than the bounds.
    let natural = |lat: f64, lon: f64| {
        let x = c.look::<3>(lat, lon)[0];
        let dark = dim.look::<1>(lat, lon)[0].max(0.01).ln() / 1.25;
        [
            (-0.023 + 0.415 * x - 0.107 * dark).exp().max(1.08),
            (-0.032 - 0.448 * x + 0.127 * dark).exp().min(0.875),
        ]
    };
    let (mut sum, mut all) = ([0.0f64; 2], 0.0);
    for y in 0..c.high {
        let share = c.lat_lon(0, y).0.cos();
        for x in 0..c.wide {
            let (lat, lon) = c.lat_lon(x, y);
            let v = natural(lat, lon);
            // As light: bright ground counts for more.
            let share = share * dim.look::<1>(lat, lon)[0] as f64;
            sum = [sum[0] + share * v[0] as f64, sum[1] + share * v[1] as f64];
            all += share;
        }
    }
    let mean = sum.map(|s| (s / all) as f32);
    // Telescopes on Earth measured the same colour for all of it.
    let tint = is.tint(1.0);
    let far = [
        mean[0] / (tint[0] / tint[1]) - 1.0,
        mean[1] / (tint[2] / tint[1]) - 1.0,
    ];
    println!(
        "  red and blue {:+.1} % and {:+.1} % off what is seen from Earth",
        100.0 * far[0],
        100.0 * far[1]
    );
    if far.iter().any(|f| f.abs() > 0.08) {
        return Err("Pluto has another colour than from Earth".into());
    }
    let tone = |lat: f64, lon: f64| {
        let [r, b] = natural(lat, lon);
        let y = 0.21 * r + 0.72 + 0.07 * b;
        [r / y, 1.0 / y, b / y]
    };
    high.fill(|x, y, h| {
        let (lat, lon) = places.lat_lon(x, y);
        h[0].abs() < 12_000.0 && known(lat, lon) > 0.0
    });
    let mut high = high.round_poles();
    let (even, calm) = {
        let few = softened(&high, 1440);
        let even = around(&around(&few, 1.4f64.to_radians()), 1.4f64.to_radians());
        (even, around(&few, 3f64.to_radians()))
    };
    let radius = is.radius_km() * 1e3;
    high.change(|x, y, h| {
        let (lat, lon) = places.lat_lon(x, y);
        let (sure, calm) = (known(lat, lon), calm.look::<1>(lat, lon)[0]);
        let hills = 1_500.0 * grown(lat, lon, (12.0, 2500.0), 0.58, 41);
        // On plain ice two pictures cannot be laid over each other well: bumps there are no
        // hills but noise (Moore and others 2016 have it flat within a hundred metres).
        let plain = blurry.look::<1>(lat, lon)[0];
        let is = h[0] + plain * (even.look::<1>(lat, lon)[0] - h[0]);
        let h = calm + (is - calm) * sure + hills * (1.0 - sure);
        [(h as f64 / radius) as f32]
    });
    Moon {
        light: grey,
        known: Some(high),
        measured: true,
        made_up: None,
        axes: is.axes,
        apart: true,
        steep: Some((0.055, 0.6)),
        sun: None,
        mean: is.light(),
        spots: 1.0,
        calm: 0.0,
        level: 0.0,
        baked_out: 0.5,
        full: 0.18,
        may: Some(&|lat, lon| 1.0 - known(lat, lon)),
        tone: &tone,
        slopes: (2048, 30),
        colours: (2048, 78),
        heights: (1024, 42),
    }
    .made(size)
}

/// Two pictures that meet along a longitude, brought to one brightness there: each comes
/// half the way, and less the farther from the join, up to 14 degrees off.
fn level_join<const N: usize>(map: &mut Plate, lon: f64, (south, north): (f64, f64)) {
    let places = Plate {
        data: vec![],
        ..map.clone()
    };
    let deg = map.wide as f64 / 360.0;
    let off = |x: usize, y: usize| {
        let turn = (places.lat_lon(x, y).1.to_degrees() - lon).rem_euclid(360.0);
        if turn > 180.0 { turn - 360.0 } else { turn }
    };
    // How much brighter it is to the east, for each row and then for all within 2 degrees.
    let steps: Vec<[f32; N]> = (0..map.high)
        .map(|y| {
            let (mut sum, mut some) = ([[0.0f32; N]; 2], [0.0f32; 2]);
            for x in 0..map.wide {
                let d = off(x, y);
                if (0.3..3.0).contains(&d.abs()) {
                    let side = usize::from(d > 0.0);
                    some[side] += 1.0;
                    (0..N).for_each(|k| sum[side][k] += map.at(x, y)[k]);
                }
            }
            std::array::from_fn(|k| {
                let mean = |i: usize| (sum[i][k] / some[i].max(1.0)).max(1e-3);
                (mean(1) / mean(0)).ln()
            })
        })
        .collect();
    let few = (2.0 * deg) as usize;
    let even: Vec<[f32; N]> = (0..steps.len())
        .map(|y| {
            let near = &steps[y.saturating_sub(few)..(y + few + 1).min(steps.len())];
            std::array::from_fn(|k| near.iter().map(|s| s[k]).sum::<f32>() / near.len() as f32)
        })
        .collect();
    map.change::<N>(|x, y, c| {
        let (d, lat) = (off(x, y), places.lat_lon(x, y).0.to_degrees());
        let there = close(south as f32, south as f32 + 5.0, lat as f32)
            * close(north as f32, north as f32 - 5.0, lat as f32);
        let much = 0.5 * there * close(14.0, 0.0, d.abs() as f32);
        std::array::from_fn(|k| c[k] * (-(d.signum() as f32) * much * even[y][k]).exp())
    });
}

/// Triton by Voyager 2. It saw a third of it sharply. More than another third it saw ten to
/// twenty times as coarsely, and north of some 45 degrees nothing, for it was winter night
/// there. Where nothing finer than ten kilometres is to be seen there are low hills and
/// spots that are made up, and so is all of the north.
fn triton(raw: &Path, size: Size) -> Result<Vec<Layer>, Any> {
    let path = source(raw, "triton-color")?;
    let of = |v: f64| light(v as f32 / 255.0);
    let mut grey = tiff_as(&path, 1, Edge::InFile, of, Some([0.21, 0.72, 0.07]))?;
    let mut seen = grey.clone();
    seen.change(|_, _, v| [if v[0] > 0.002 { 1.0 } else { 0.0 }]);
    let reach = 1.6f64.to_radians();
    let seen = around(&around(&softened(&seen, 720), reach), reach);
    grey.fill(|_, _, v| v[0] > 0.002);
    let mut grey = grey.round_poles();
    level_join::<1>(&mut grey, -36.0, (-22.0, 14.0));
    // How much there is between three and ten kilometres.
    let sharp = {
        let mut fine = softened(&grey, 1440);
        let wide = softened(&grey, 360);
        let places = Plate {
            data: vec![],
            ..fine.clone()
        };
        fine.change(|x, y, v| {
            let (lat, lon) = places.lat_lon(x, y);
            let wide = wide.look::<1>(lat, lon)[0].max(1e-3);
            [((v[0] - wide) / wide).abs()]
        });
        let few = softened(&fine, 360);
        around(&around(&few, 2f64.to_radians()), 2f64.to_radians())
    };
    let unseen = |lat: f64, lon: f64| 1.0 - close(0.45, 0.98, seen.look::<1>(lat, lon)[0]);
    let bare = |lat: f64, lon: f64| {
        let coarse = 1.0 - close(0.016, 0.050, sharp.look::<1>(lat, lon)[0]);
        coarse.max(unseen(lat, lon))
    };
    let mut share = [0.0f64; 3];
    for v in (0..20_000).map(|k| {
        let z = 1.0 - (2 * k + 1) as f64 / 20_000.0;
        (z.asin(), k as f64 * 2.399_963_229_7)
    }) {
        let (none, coarse) = (unseen(v.0, v.1) as f64, bare(v.0, v.1) as f64);
        share[0] += none / 200.0;
        share[1] += (coarse - none) / 200.0;
        share[2] += (1.0 - coarse) / 200.0;
    }
    println!(
        "  not seen {:.0} %, seen coarsely {:.0} %, sharply {:.0} %",
        share[0], share[1], share[2]
    );
    let places = Plate {
        data: vec![],
        ..grey.clone()
    };
    grey.change(|x, y, v| {
        let (lat, lon) = places.lat_lon(x, y);
        let much = bare(lat, lon);
        if much <= 0.0 {
            return [v[0]];
        }
        let lands = grown(lat, lon, (6.0, 50.0), 0.6, 5);
        let small = grown(lat, lon, (50.0, 3000.0), 0.78, 23);
        [v[0] * (0.55 * unseen(lat, lon) * lands + 0.26 * much * small).exp()]
    });
    // Ridges around shallow pits some forty kilometres wide, as in the ground that it is
    // named for (the cantaloupe), and low hills: a few hundred metres.
    let mut hills = Plate {
        wide: 8192,
        high: 4096,
        values: 1,
        data: vec![0.0; 8192 * 4096],
        left: -2.0 * FRAC_PI_2,
        middle: None,
    };
    let places = Plate {
        data: vec![],
        ..hills.clone()
    };
    hills.change(|x, y, _| {
        let (lat, lon) = places.lat_lon(x, y);
        let much = bare(lat, lon);
        if much <= 0.0 {
            return [0.0];
        }
        let pits = 1.0 - 2.2 * grown(lat, lon, (150.0, 320.0), 0.5, 71).abs();
        let here = close(-0.25, 0.35, grown(lat, lon, (4.0, 12.0), 0.6, 83));
        let low = grown(lat, lon, (260.0, 1700.0), 0.62, 41);
        let there = 0.35 + 0.65 * unseen(lat, lon);
        let metres = 560.0 * low + 520.0 * pits * here * there;
        [much * metres / 1_352_600.0]
    });
    let mut c = tiff(&path, 4, Edge::InFile, of)?;
    c.fill(|_, _, c| c.iter().sum::<f32>() > 0.01);
    level_join::<3>(&mut c, -36.0, (-22.0, 14.0));
    // From blue frost to pink. The north is filled in, and was green.
    c.change(|_, _, c| {
        let ln = |k: usize| (c[k].max(1e-3) / c[1].max(1e-3)).ln();
        let x = (0.30 * ln(0) - 0.20 * ln(2)).clamp(-0.25, 0.25);
        let (red, blue) = (1.05 * (0.6 * x).exp(), 0.93 * (-0.8 * x).exp());
        let y = 0.21 * red + 0.72 + 0.07 * blue;
        [red / y, 1.0 / y, blue / y]
    });
    let c = c.round_poles();
    Moon {
        light: grey,
        known: None,
        measured: false,
        made_up: Some(hills),
        axes: [1352.6; 3],
        apart: false,
        steep: Some((0.05, 0.6)),
        sun: None,
        mean: 0.36,
        spots: 1.0,
        calm: 0.0,
        level: 0.0,
        baked_out: 1.0,
        full: 0.00,
        may: None,
        tone: &|lat, lon| c.look::<3>(lat, lon),
        slopes: (2048, 24),
        colours: (2048, 76),
        heights: (512, 60),
    }
    .made(size)
}

/// Half axes of these moons: the IAU's report of 2015, from NASA's file of its numbers
/// (pck00011.tpc).
pub fn made(raw: &Path, name: &str, size: Size) -> Result<Vec<Layer>, Any> {
    match name {
        "Mimas" => {
            let egg = [207.8, 196.7, 190.6];
            saturns(
                raw,
                size,
                &name.to_lowercase(),
                egg,
                (0.17, 1.0, 0.27, 1.7, 0.9),
                [1.0, 0.98],
                &[Basin(1.4, 248.2, 139.0, 10.0, 7.0)],
            )
        }
        "Tethys" => {
            let egg = [538.4, 528.3, 526.3];
            saturns(
                raw,
                size,
                &name.to_lowercase(),
                egg,
                (0.15, 1.0, 0.31, 1.35, 0.85),
                [1.0, 0.96],
                &[Basin(32.8, 231.1, 445.0, 8.0, 3.0)],
            )
        }
        "Dione" => {
            let egg = [563.4, 561.3, 559.6];
            saturns(
                raw,
                size,
                &name.to_lowercase(),
                egg,
                (0.12, 0.85, 0.28, 1.3, 0.45),
                [1.02, 0.93],
                &[],
            )
        }
        "Rhea" => {
            let egg = [765.0, 763.1, 762.4];
            saturns(
                raw,
                size,
                &name.to_lowercase(),
                egg,
                (0.14, 1.0, 0.28, 1.35, 0.85),
                [1.03, 0.92],
                &[
                    Basin(34.2, 208.3, 360.0, 6.0, 2.0),
                    Basin(13.8, 175.4, 480.0, 5.0, 0.0),
                ],
            )
        }
        "Iapetus" => {
            let egg = [745.7, 745.7, 712.1];
            saturns(
                raw,
                size,
                &name.to_lowercase(),
                egg,
                (0.15, 0.6, 0.24, 1.1, 0.85),
                [1.07, 0.84],
                &[
                    Basin(16.9, 331.6, 580.0, 9.0, 0.0),
                    Basin(-40.5, 95.3, 504.0, 8.0, 0.0),
                ],
            )
        }
        "Enceladus" => {
            let (light, tone) = cassini(raw, "enceladus", 1, [0.98, 1.02])?;
            let h = tiff(&source(raw, "enceladus-dem")?, 1, Edge::InFile, same)?;
            let mut h = heights(h, -8_000.0, 8_000.0).round_poles();
            h.data.iter_mut().for_each(|h| *h /= 252_100.0);
            Moon {
                light: light.round_poles(),
                known: Some(h),
                measured: true,
                made_up: None,
                axes: [256.6, 251.4, 248.3],
                apart: false,
                steep: Some((0.10, 1.0)),
                sun: None,
                mean: 0.42,
                spots: 1.2,
                calm: 0.0,
                level: 0.0,
                baked_out: 0.6,
                full: 0.00,
                may: None,
                tone: &|lat, lon| tone.look::<3>(lat, lon),
                slopes: (2048, 30),
                colours: (1024, 82),
                heights: (1024, 42),
            }
            .made(size)
        }
        "Europa" => {
            // Bright ice is white, and what has come up through it is brown.
            let grey = mosaic(raw, "europa-mosaic", 1.4)?;
            let tone = grey_tone(&grey, [1.22, 0.965, 0.70], [1.02, 1.0, 0.95], (0.32, 0.52));
            Moon {
                light: grey,
                known: None,
                measured: false,
                made_up: None,
                axes: [1562.6, 1560.3, 1559.5],
                apart: false,
                steep: Some((0.05, 0.6)),
                sun: None,
                mean: 0.36,
                spots: 1.75,
                calm: 1.0,
                level: 0.0,
                baked_out: 0.7,
                full: 0.00,
                may: None,
                tone: &tone,
                slopes: (2048, 26),
                colours: (2048, 69),
                heights: (512, 60),
            }
            .made(size)
        }
        "Ganymede" => {
            let mut c = tiff(&source(raw, "ganymede-color")?, 4, Edge::InFile, eight)?;
            c.fill(|_, _, c| c.iter().sum::<f32>() > 0.01);
            c.change(calmed(0.3, [1.09, 0.99, 0.87]));
            let c = c.round_poles();
            Moon {
                light: mosaic(raw, "ganymede-mosaic", 1.25)?,
                known: None,
                measured: false,
                made_up: None,
                axes: [2631.2; 3],
                apart: false,
                steep: Some((0.07, 0.6)),
                sun: None,
                mean: 0.24,
                spots: 2.1,
                calm: 1.0,
                level: 0.5,
                baked_out: 0.7,
                full: 0.30,
                may: None,
                tone: &|lat, lon| c.look::<3>(lat, lon),
                slopes: (2048, 26),
                colours: (2048, 69),
                heights: (512, 60),
            }
            .made(size)
        }
        "Callisto" => {
            let grey = mosaic(raw, "callisto-mosaic", 1.15)?;
            let tone = grey_tone(&grey, [1.13, 0.98, 0.84], [1.03, 1.0, 0.95], (0.15, 0.45));
            Moon {
                light: grey,
                known: None,
                measured: false,
                made_up: None,
                axes: [2410.3; 3],
                apart: false,
                steep: Some((0.08, 0.7)),
                sun: None,
                mean: 0.155,
                spots: 2.2,
                calm: 1.0,
                level: 0.8,
                baked_out: 0.7,
                full: 0.80,
                may: None,
                tone: &tone,
                slopes: (2048, 26),
                colours: (2048, 68),
                heights: (512, 60),
            }
            .made(size)
        }
        "Io" => {
            let path = source(raw, "io-color")?;
            let of = |v: f64| light(v as f32 / 255.0);
            let grey = tiff_as(&path, 1, Edge::InFile, of, Some([0.21, 0.72, 0.07]))?;
            let mut c = tiff(&path, 2, Edge::InFile, of)?;
            c.change(calmed(0.72, [1.0, 1.0, 1.06]));
            let c = c.round_poles();
            Moon {
                light: grey.round_poles(),
                known: None,
                measured: false,
                made_up: None,
                axes: [1829.4, 1819.4, 1815.7],
                apart: false,
                steep: None,
                sun: None,
                mean: 0.36,
                spots: 1.0,
                calm: 0.0,
                level: 0.0,
                baked_out: 1.0,
                full: 0.00,
                may: None,
                tone: &|lat, lon| c.look::<3>(lat, lon),
                slopes: (512, 60),
                colours: (2048, 69),
                heights: (128, 70),
            }
            .made(size)
        }
        "Triton" => triton(raw, size),
        "Vesta" | "Ceres" => dawns(raw, name, size),
        "Pluto" => pluto(raw, size),
        "Titan" => {
            // The small dot and nothing else: near by the shader has the haze's colour
            // (`titan.rs`), by eye after Cassini's pictures.
            // The north is a little darker, and its cap more so.
            let of = |lat: f64, _: f64, _: f64| {
                let s = lat.sin() as f32;
                let cap = close(0.80, 0.97, s);
                let t = 1.0 - 0.05 * s - 0.10 * cap;
                [0.72 * t, 0.455 * t, 0.170 * t * (1.0 + 0.10 * cap)]
            };
            Ok(vec![layer(Kind::Colour, 128, 1.0, 97, of)?])
        }
        _ => Err(format!("nobody has said how to make {name}").into()),
    }
}
