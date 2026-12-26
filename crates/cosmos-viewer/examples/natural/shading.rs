//! Relief out of a picture's own light and shade, for moons that nobody has measured
//! the heights of (ADR-070, research/notes/moons.md).
//!
//! **Where the Sun stood.** The archives' maps are put together from pictures with the
//! Sun in many places, and no file says where. Craters tell: a bowl is dark on the side
//! of the Sun and bright across from it. In every stretch of ground round places with
//! such a pair vote on the way to the Sun, and neighbours agree on it.
//!
//! **How high.** For ground of one colour under a low Sun, how much brighter a place is
//! than what is around it says how steep it leans towards the Sun. Those slopes are put
//! together to heights by the least squares, in stretches of 22 degrees that overlap
//! (Pentland 1990). Slopes across the light leave no trace in a picture, and hardly any
//! come out. Heights that were measured, if there are some, are what it starts from.
//!
//! **Whether it is relief at all.** Round hills and bowls change three times as much along
//! the way of the light as across it. Spots of colour and noise change alike both ways, and
//! what is smeared may change only across. Each place says so for itself, and gets as much
//! relief as it deserves. How much is missing there is told too, for `craters.rs` to fill.
//!
//! **How steep in all** cannot be read off either: it is set for each moon, so that
//! half of the ground is as steep as `Relief::steep` says. What is explained by relief
//! is taken out of the colours, so that a crater is not lit twice.

use super::Plate;
use super::planet_map::way;
use super::rows::rows;
use std::f32::consts::PI;

/// Pixels along a stretch, and how far apart their middles are.
const N: usize = 512;
const APART: f64 = 8.0;
/// Where a stretch counts nothing any more, in degrees from its middle.
const REACH: f64 = 9.6;
const WAYS: usize = 36;

type V3 = [f64; 3];

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    a.map(|x| x / l)
}

/// Up, east and north at a latitude and longitude in radians.
fn stand(lat: f64, lon: f64) -> [V3; 3] {
    let ((sa, ca), (so, co)) = (lat.sin_cos(), lon.sin_cos());
    [
        [ca * co, ca * so, sa],
        [-so, co, 0.0],
        [-sa * co, -sa * so, ca],
    ]
}

/// A stretch of ground, laid flat.
struct Tile {
    lat: f64,
    lon: f64,
    axes: [V3; 3],
    /// Votes for the way to the Sun, counted from east to north.
    votes: [f32; WAYS],
    sun: f32,
    sure: f32,
    /// How much of its light and shade can be relief: less where the Sun stood high, for
    /// there a wall is hardly brighter than flat ground.
    slant: f32,
}

/// Heights in radii; how much brighter relief made a pixel, as a logarithm; how much of
/// the relief that such ground has is missing; and how much of the picture is only smeared.
struct Solved(Vec<[f32; 4]>);

/// What there is for a texel: height in radii beyond what is known, slopes of that to the
/// east and to the north, how much brighter relief had made it there, as a logarithm, and
/// the two shares of [`Solved`].
pub type Told = [f32; 6];

/// The mean of a square of `2 r + 1` pixels around each.
fn blurred(a: &[f32], n: usize, r: usize) -> Vec<f32> {
    let one = |a: &[f32]| -> Vec<f32> {
        // Along the rows, and turned over, so that twice makes both.
        let mut out = vec![0.0; n * n];
        for y in 0..n {
            let row = &a[y * n..(y + 1) * n];
            let at = |x: isize| row[x.clamp(0, n as isize - 1) as usize];
            let r = r as isize;
            let mut sum: f32 = (-r..=r).map(at).sum();
            for x in 0..n {
                out[x * n + y] = sum / (2 * r + 1) as f32;
                sum += at(x as isize + r + 1) - at(x as isize - r);
            }
        }
        out
    };
    one(&one(a))
}

fn close(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much of each place's light and shade is relief, and how much of it is smeared.
fn judged(l: &[f32], n: usize, sun: f32) -> (Vec<f32>, Vec<f32>) {
    const STEP: usize = 3;
    let (cx, cy) = (sun.cos(), -sun.sin());
    let (mut along, mut across) = (vec![0.0f32; n * n], vec![0.0f32; n * n]);
    // Grains of noise are smaller than what is asked about.
    let l = blurred(l, n, 1);
    for y in STEP..n - STEP {
        for x in STEP..n - STEP {
            let k = y * n + x;
            let dx = l[k + STEP] - l[k - STEP];
            let dy = l[k + STEP * n] - l[k - STEP * n];
            along[k] = (dx * cx + dy * cy).powi(2);
            across[k] = (dy * cx - dx * cy).powi(2);
        }
    }
    let wide = |a: &[f32]| blurred(&blurred(a, n, 13), n, 13);
    let (a, b) = (wide(&along), wide(&across));
    let ratio: Vec<f32> = a.iter().zip(&b).map(|(a, b)| a / b.max(1e-9)).collect();
    (
        ratio.iter().map(|r| close(1.1, 2.3, *r)).collect(),
        ratio.iter().map(|r| 1.0 - close(0.6, 1.25, *r)).collect(),
    )
}

pub struct Relief<'a> {
    /// How bright each place is, as light.
    pub light: &'a Plate,
    /// Measured heights in radii, if there are some.
    pub known: Option<&'a Plate>,
    /// They were measured everywhere, so that only short waves are left to find.
    pub measured: bool,
    /// Pixels along a face of the cube.
    pub size: u32,
    /// What the slope towards the Sun is, taken as the root of the mean square.
    pub steep: f32,
    /// How much of what is brighter than its surroundings is taken for relief: 1 where
    /// the ground has one colour, less where it is spotted.
    pub trust: f32,
    /// Over which place the Sun stood, in radians, where that is known: how much of the
    /// ground at a latitude and longitude is from pictures with that Sun.
    pub sun: Option<Sun<'a>>,
}

pub struct Sun<'a> {
    pub over: (f64, f64),
    pub share: &'a (dyn Fn(f64, f64) -> f32 + Sync),
}

// ------------------------------------------------------------------ waves

#[derive(Clone, Copy, Default)]
struct C(f32, f32);

struct Waves {
    n: usize,
    turn: Vec<C>,
}

impl Waves {
    fn new(n: usize) -> Self {
        assert!(n.is_power_of_two());
        let of = |k: usize| {
            let a = -2.0 * std::f64::consts::PI * k as f64 / n as f64;
            C(a.cos() as f32, a.sin() as f32)
        };
        let turn = (0..n / 2).map(of).collect();
        Self { n, turn }
    }

    fn line(&self, a: &mut [C], back: bool) {
        let n = self.n;
        let bits = n.trailing_zeros();
        for i in 0..n {
            let j = i.reverse_bits() >> (usize::BITS - bits);
            if i < j {
                a.swap(i, j);
            }
        }
        let mut half = 1;
        while half < n {
            let step = n / (2 * half);
            for start in (0..n).step_by(2 * half) {
                for k in 0..half {
                    let C(wr, wi) = self.turn[k * step];
                    let wi = if back { -wi } else { wi };
                    let (C(ar, ai), C(br, bi)) = (a[start + k], a[start + k + half]);
                    let (tr, ti) = (br * wr - bi * wi, br * wi + bi * wr);
                    a[start + k] = C(ar + tr, ai + ti);
                    a[start + k + half] = C(ar - tr, ai - ti);
                }
            }
            half *= 2;
        }
    }

    fn flat(&self, a: &mut [C], back: bool) {
        let n = self.n;
        a.chunks_mut(n).for_each(|row| self.line(row, back));
        let mut col = vec![C::default(); n];
        for x in 0..n {
            (0..n).for_each(|y| col[y] = a[y * n + x]);
            self.line(&mut col, back);
            (0..n).for_each(|y| a[y * n + x] = col[y]);
        }
        if back {
            let by = 1.0 / (n * n) as f32;
            a.iter_mut().for_each(|c| *c = C(c.0 * by, c.1 * by));
        }
    }

    fn there(&self, a: &[f32]) -> Vec<C> {
        let mut c: Vec<C> = a.iter().map(|x| C(*x, 0.0)).collect();
        self.flat(&mut c, false);
        c
    }

    fn back(&self, mut a: Vec<C>) -> Vec<f32> {
        self.flat(&mut a, true);
        a.into_iter().map(|c| c.0).collect()
    }

    /// Radians for each pixel across and down, of wave `k`.
    fn long(&self, k: usize) -> (f32, f32) {
        let one = |k: usize| {
            let k = if 2 * k > self.n {
                k as f32 - self.n as f32
            } else {
                k as f32
            };
            2.0 * PI * k / self.n as f32
        };
        (one(k % self.n), one(k / self.n))
    }
}

/// 1 in the middle, and 0 at the edge without a step.
fn taper(k: usize, n: usize) -> f32 {
    let d = (k.min(n - 1 - k) as f32 + 0.5) / (0.09 * n as f32);
    if d >= 1.0 {
        1.0
    } else {
        0.5 - 0.5 * (PI * d).cos()
    }
}

// ------------------------------------------------------------------ the way to the Sun

/// Votes of all places that look like a bowl: as strong as they look like one.
fn vote(w: &Waves, l: &[f32]) -> [f32; WAYS] {
    let n = w.n;
    let mut votes = [0.0; WAYS];
    let square: Vec<f32> = l.iter().map(|x| x * x).collect();
    let (all, all2) = (w.there(l), w.there(&square));
    for r in [5.0f32, 7.0, 10.0, 14.0, 20.0] {
        // What a bowl of this size looks like with the light from across and from
        // below, and the ground that it is told apart from.
        let (mut east, mut south, mut disc) = (
            vec![0.0f32; n * n],
            vec![0.0f32; n * n],
            vec![0.0f32; n * n],
        );
        let (mut count, mut power) = (0.0f32, 0.0f32);
        let m = (1.35 * r) as isize + 1;
        for y in -m..=m {
            for x in -m..=m {
                let q = ((x * x + y * y) as f32).sqrt() / r;
                if q >= 1.3 || q == 0.0 {
                    continue;
                }
                // Turned round, as the product of waves wants it.
                let at =
                    (-y).rem_euclid(n as isize) as usize * n + (-x).rem_euclid(n as isize) as usize;
                let wall = if q < 1.0 { q.sqrt() } else { -0.35 };
                let (cx, cy) = (x as f32 / (q * r), y as f32 / (q * r));
                (east[at], south[at], disc[at]) = (wall * cx, wall * cy, 1.0);
                count += 1.0;
                power += (wall * cx).powi(2);
            }
        }
        let by = |a: &[C], kernel: &[f32]| -> Vec<f32> {
            let k = w.there(kernel);
            let of = |(a, b): (&C, &C)| C(a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
            w.back(a.iter().zip(&k).map(of).collect())
        };
        let (e, s) = (by(&all, &east), by(&all, &south));
        let (mean, mean2) = (by(&all, &disc), by(&all2, &disc));
        let like = |k: usize| {
            let var = (mean2[k] - mean[k] * mean[k] / count).max(1e-6);
            let by = 1.0 / (power * var).sqrt();
            (e[k] * by, s[k] * by)
        };
        let strong: Vec<f32> = (0..n * n)
            .map(|k| {
                let (a, b) = like(k);
                a.hypot(b)
            })
            .collect();
        let near = (0.45 * r) as isize;
        let edge = m as usize;
        for y in edge..n - edge {
            for x in edge..n - edge {
                let k = y * n + x;
                let a = strong[k];
                if a <= 0.62 {
                    continue;
                }
                let best = (-near..=near).all(|dy| {
                    (-near..=near).all(|dx| {
                        let to = (k as isize + dy * n as isize + dx) as usize;
                        strong[to] <= a
                    })
                });
                if !best {
                    continue;
                }
                // Bright across from the Sun.
                let (ex, so) = like(k);
                let way = so.atan2(-ex).rem_euclid(2.0 * PI);
                let bin = (way / (2.0 * PI) * WAYS as f32) as usize % WAYS;
                votes[bin] += (a - 0.59) * r.sqrt();
            }
        }
    }
    votes
}

// ------------------------------------------------------------------ the whole ball

impl Relief<'_> {
    fn tiles(&self) -> Vec<Tile> {
        let rows = (180.0 / APART).ceil() as usize;
        let mut all = vec![];
        for r in 0..rows {
            let lat = -90.0 + 180.0 * (r as f64 + 0.5) / rows as f64;
            let count = (360.0 * lat.to_radians().cos() / APART).ceil().max(3.0) as usize;
            for k in 0..count {
                let lon = 360.0 * (k as f64 + 0.5 * (r % 2) as f64) / count as f64;
                let (lat, lon) = (lat.to_radians(), lon.to_radians());
                all.push(Tile {
                    lat,
                    lon,
                    axes: stand(lat, lon),
                    votes: [0.0; WAYS],
                    sun: 0.0,
                    sure: 0.0,
                    slant: 1.0,
                });
            }
        }
        all
    }

    /// Radians of a pixel in the middle of a face.
    fn step(&self) -> f64 {
        std::f64::consts::FRAC_PI_2 / self.size as f64
    }

    /// A stretch of `plate`, `n` pixels wide that are `by` steps long each.
    fn flat(&self, plate: &Plate, t: &Tile, n: usize, by: f64) -> Vec<f32> {
        let step = self.step() * by;
        let mut out = Vec::with_capacity(n * n);
        for y in 0..n {
            for x in 0..n {
                let a = (x as f64 + 0.5 - n as f64 / 2.0) * step;
                let b = (n as f64 / 2.0 - y as f64 - 0.5) * step;
                let v: V3 =
                    std::array::from_fn(|i| t.axes[0][i] + a * t.axes[1][i] + b * t.axes[2][i]);
                let (lat, lon) = (v[2].atan2(v[0].hypot(v[1])), v[1].atan2(v[0]));
                out.push(plate.look::<1>(lat, lon)[0]);
            }
        }
        out
    }

    /// How much brighter each pixel is than what is around it, as a logarithm.
    fn beside(&self, w: &Waves, t: &Tile, by: f64) -> Vec<f32> {
        let n = w.n;
        let mut l = self.flat(self.light, t, n, by);
        l.iter_mut().for_each(|v| *v = (v.max(0.0) + 0.012).ln());
        let mean = l.iter().sum::<f32>() / l.len() as f32;
        for (k, v) in l.iter_mut().enumerate() {
            *v = (*v - mean) * taper(k % n, n) * taper(k / n, n);
        }
        // Waves longer than a third of a stretch are colour and not relief.
        let cut = 2.0 * PI / (n as f32 * 0.36);
        let mut a = w.there(&l);
        for (k, c) in a.iter_mut().enumerate() {
            let (x, y) = w.long(k);
            let keep = 1.0 - (-(x * x + y * y) / (cut * cut)).exp();
            *c = C(c.0 * keep, c.1 * keep);
        }
        w.back(a)
    }

    /// Where the Sun stood over every stretch.
    fn suns(&self, tiles: &mut [Tile]) {
        let w = Waves::new(N / 2);
        rows(tiles, 1, |_, t| {
            let l = self.beside(&w, &t[0], 2.0);
            t[0].votes = vote(&w, &l);
        });
        // Neighbours vote too: each counts from its own north.
        let bin = 2.0 * std::f64::consts::PI / WAYS as f64;
        let mut suns = vec![];
        for t in tiles.iter() {
            let mut sum = [0.0f64; WAYS];
            for u in tiles.iter() {
                let far = dot(t.axes[0], u.axes[0])
                    .clamp(-1.0, 1.0)
                    .acos()
                    .to_degrees();
                if far > 20.0 {
                    continue;
                }
                let much = (-(far / 7.0).powi(2)).exp();
                let apart = (u.lon - t.lon + 3.0 * std::f64::consts::PI)
                    .rem_euclid(2.0 * std::f64::consts::PI)
                    - std::f64::consts::PI;
                let turn = apart * (0.5 * (t.lat + u.lat)).sin();
                for (k, v) in u.votes.iter().enumerate() {
                    let at = ((k as f64 + 0.5) * bin + turn).rem_euclid(WAYS as f64 * bin) / bin;
                    for (j, s) in sum.iter_mut().enumerate() {
                        let off = (at - j as f64 - 0.5 + 1.5 * WAYS as f64).rem_euclid(WAYS as f64)
                            - 0.5 * WAYS as f64;
                        *s += much * *v as f64 * (-0.5 * (off / 1.8).powi(2)).exp();
                    }
                }
            }
            let best = (0..WAYS)
                .max_by(|a, b| sum[*a].total_cmp(&sum[*b]))
                .unwrap();
            let across = sum[(best + WAYS / 2) % WAYS];
            let mean = sum.iter().sum::<f64>() / WAYS as f64;
            // Between the best three.
            let (a, b, c) = (
                sum[(best + WAYS - 1) % WAYS],
                sum[best],
                sum[(best + 1) % WAYS],
            );
            let shift = 0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-9);
            let sun = ((best as f64 + 0.5 + shift) * bin) as f32;
            let lead = ((b - across) / b.max(1e-9)) * (b / mean.max(1e-9) / 4.0).min(1.0);
            suns.push((sun, if b > 0.02 { lead as f32 } else { 0.0 }));
        }
        for (t, (sun, sure)) in tiles.iter_mut().zip(suns) {
            (t.sun, t.sure) = (sun, sure);
            let Some(known) = &self.sun else { continue };
            if (known.share)(t.lat, t.lon) < 0.5 {
                continue;
            }
            let to = stand(known.over.0, known.over.1)[0];
            let [up, east, north] = t.axes.map(|a| dot(a, to));
            (t.sun, t.sure) = (north.atan2(east) as f32, 1.0);
            let slope = east.hypot(north) / up.max(0.1);
            t.slant = (slope / 0.75).min(1.0) as f32;
        }
    }

    fn solve(&self, w: &Waves, t: &Tile, usual: f32) -> Solved {
        let step = self.step() as f32;
        let mut l = self.beside(w, t, 1.0);
        let start = self.known.map(|h| {
            let mut h = self.flat(h, t, N, 1.0);
            let mean = h.iter().sum::<f32>() / h.len() as f32;
            for (k, v) in h.iter_mut().enumerate() {
                *v = (*v - mean) * taper(k % N, N) * taper(k / N, N) / step;
            }
            w.there(&h)
        });
        // The lower the Sun, the stronger light and shade: each stretch goes a part of
        // the way to the same relief. No farther, or what is only blurred turns to hair.
        let own = (l.iter().map(|v| v * v).sum::<f32>() / l.len() as f32).sqrt();
        let strong = own.max(0.25 * usual).powf(0.2) * usual.powf(0.8) / self.steep;
        // Black shadows and white slopes are held back, and unsure stretches kept low.
        let trust = self.trust * (t.sure * 2.5).min(1.0) * t.slant;
        let (relief, smeared) = judged(&l, N, t.sun);
        // Where its own light was very low a picture has long black and white walls, and no
        // telling what is between them: less of it counts, and round craters break it up.
        let loud: Vec<f32> = l.iter().map(|v| v * v).collect();
        let loud = blurred(&blurred(&loud, N, 13), N, 13);
        let low: Vec<f32> = loud
            .iter()
            .map(|v| close(1.1, 1.9, v.sqrt() / usual))
            .collect();
        for (k, v) in l.iter_mut().enumerate() {
            let most = 2.4 * usual * (1.0 - 0.45 * low[k]);
            *v = most * (*v / most).tanh() * relief[k] * (1.0 - 0.25 * low[k]);
        }
        // What such ground has of slopes, and what comes out of the picture.
        let has: Vec<f32> = l.iter().map(|v| (v * trust / strong).powi(2)).collect();
        let has = blurred(&blurred(&has, N, 13), N, 13);
        let lacks = |k: usize| {
            let is = has[k] / (self.steep * self.steep);
            (1.0 - is).max(0.0).sqrt().max(0.6 * low[k])
        };
        let there = w.there(&l);
        let (cx, cy) = (t.sun.cos(), -t.sun.sin());
        let soft = (2.0 * PI / (0.36 * N as f32)).powi(2) * 0.12;
        let mut high = vec![C::default(); N * N];
        let mut glow = vec![C::default(); N * N];
        for k in 0..N * N {
            let (x, y) = w.long(k);
            // Lean towards the Sun: less height that way.
            let g = -(x * cx + y * cy);
            let all = x * x + y * y;
            let has = start.as_ref().map_or(C::default(), |s| s[k]);
            // G is i g; what the known heights explain comes off first.
            let told = C(-g * has.1, g * has.0);
            let s = C(
                there[k].0 * trust / strong - told.0,
                there[k].1 * trust / strong - told.1,
            );
            let by = if self.measured {
                // Measured ground gives way only where it is smooth: short waves.
                let fine = 1.0 - (-all / 0.10).exp();
                1.3 * g / (g * g + 0.3 * all + soft) * fine
            } else {
                // Waves along the way of the light hardly show in a picture: what looks like
                // them is colour, and would be drawn out to streaks.
                1.5 * g / (g * g + 0.5 * all + soft)
            };
            // Times -i g.
            let h = C(has.0 + by * s.1, has.1 - by * s.0);
            // What the picture says besides the heights that are known.
            high[k] = C(h.0 - has.0, h.1 - has.1);
            glow[k] = C(-g * h.1 * strong, g * h.0 * strong);
        }
        let (high, glow) = (w.back(high), w.back(glow));
        Solved(
            high.into_iter()
                .zip(glow)
                .enumerate()
                .map(|(k, (h, g))| [h * step, g, lacks(k), smeared[k]])
                .collect(),
        )
    }

    /// For each face of the cube, by texel.
    pub fn faces(&self, mut each: impl FnMut(usize, Vec<Told>)) {
        let mut tiles = self.tiles();
        self.suns(&mut tiles);
        let tiles = tiles;
        let sure = tiles.iter().filter(|t| t.sure > 0.3).count();
        println!(
            "  relief from light and shade: the way to the Sun is clear in {sure} of {} stretches",
            tiles.len()
        );
        let wide = Waves::new(N);
        // The usual contrast, over some of the stretches.
        let mut some: Vec<f32> = vec![0.0; tiles.len().div_ceil(7)];
        rows(&mut some, 1, |k, to| {
            let l = self.beside(&wide, &tiles[7 * k], 1.0);
            to[0] = (l.iter().map(|v| v * v).sum::<f32>() / l.len() as f32).sqrt();
        });
        some.sort_by(f32::total_cmp);
        let usual = some[some.len() / 2];
        println!("  its contrast: {usual:.3}");
        let size = self.size as usize;
        let reach = REACH.to_radians();
        for face in 0..6 {
            let middle = unit(way(face, size as f64 / 2.0, size as f64 / 2.0, self.size));
            let near: Vec<&Tile> = tiles
                .iter()
                // From the middle of a face to its corner are 54.7 degrees.
                .filter(|t| dot(t.axes[0], middle) > (55.0f64.to_radians() + reach).cos())
                .collect();
            let mut solved: Vec<Option<Solved>> = near.iter().map(|_| None).collect();
            rows(&mut solved, 1, |k, to| {
                to[0] = Some(self.solve(&wide, near[k], usual));
            });
            let solved: Vec<Solved> = solved.into_iter().flatten().collect();
            let step = self.step();
            let look = |v: V3, some: &[usize]| -> [f32; 4] {
                let (mut sum, mut all) = ([0.0f32; 4], 0.0f32);
                for &k in some {
                    let t = near[k];
                    let up = dot(v, t.axes[0]);
                    let far = up.clamp(-1.0, 1.0).acos() / reach;
                    if far >= 1.0 {
                        continue;
                    }
                    let x = dot(v, t.axes[1]) / up / step + N as f64 / 2.0 - 0.5;
                    let y = N as f64 / 2.0 - 0.5 - dot(v, t.axes[2]) / up / step;
                    let (x0, y0) = (x as usize, y as usize);
                    if x < 0.0 || y < 0.0 || x0 + 1 >= N || y0 + 1 >= N {
                        continue;
                    }
                    let (fx, fy) = (x.fract() as f32, y.fract() as f32);
                    let much = (0.5 + 0.5 * (std::f64::consts::PI * far).cos()) as f32;
                    let s = &solved[k].0;
                    let at = y0 * N + x0;
                    for i in 0..4 {
                        let up = s[at][i] * (1.0 - fx) + s[at + 1][i] * fx;
                        let low = s[at + N][i] * (1.0 - fx) + s[at + N + 1][i] * fx;
                        sum[i] += much * (up * (1.0 - fy) + low * fy);
                    }
                    all += much;
                }
                sum.map(|s| s / all.max(1e-6))
            };
            const BLOCK: usize = 32;
            let mut out: Vec<Told> = vec![[0.0; 6]; size * size];
            rows(&mut out, size, |y, row| {
                for (b, part) in row.chunks_mut(BLOCK).enumerate() {
                    let mid = (b * BLOCK + BLOCK / 2) as f64;
                    let mid = unit(way(face, mid, y as f64, self.size));
                    let wide = (reach + (BLOCK as f64) * step).cos();
                    let some: Vec<usize> = (0..near.len())
                        .filter(|k| dot(near[*k].axes[0], mid) > wide)
                        .collect();
                    for (x, to) in part.iter_mut().enumerate() {
                        let px = (b * BLOCK + x) as f64 + 0.5;
                        let v = unit(way(face, px, y as f64 + 0.5, self.size));
                        let (lat, lon) = (v[2].atan2(v[0].hypot(v[1])), v[1].atan2(v[0]));
                        let [_, east, north] = stand(lat, lon);
                        let aside = |a: V3, by: f64| {
                            let v = std::array::from_fn(|i| v[i] + a[i] * by * 0.5 * step);
                            look(unit(v), &some)[0]
                        };
                        let [h, glow, lacks, smeared] = look(v, &some);
                        let by = 1.0 / step as f32;
                        *to = [
                            h,
                            (aside(east, 1.0) - aside(east, -1.0)) * by,
                            (aside(north, 1.0) - aside(north, -1.0)) * by,
                            glow,
                            lacks,
                            smeared,
                        ];
                    }
                }
            });
            each(face, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bowls under a light from the east are relief, round spots are none, and what is
    /// drawn out along the light is smeared.
    #[test]
    fn relief_spots_and_smears_are_told_apart() {
        let n = 128;
        let picture = |of: &dyn Fn(f32, f32) -> f32| -> Vec<f32> {
            (0..n * n)
                .map(|k| {
                    let to = |v: usize| (v % 32) as f32 - 15.5;
                    of(to(k % n) / 6.0, to(k / n) / 6.0)
                })
                .collect()
        };
        let mean = |a: &[f32]| a.iter().sum::<f32>() / a.len() as f32;
        // How a round hill leans towards the light, a spot, and a spot four times as long.
        let hill = |x: f32, y: f32| x * (-x * x - y * y).exp();
        let spot = |x: f32, y: f32| (-x * x - y * y).exp();
        let long = |x: f32, y: f32| (-x * x / 16.0 - y * y).exp();
        let (relief, smeared) = judged(&picture(&hill), n, 0.0);
        assert!(
            mean(&relief) > 0.8 && mean(&smeared) < 0.05,
            "{}",
            mean(&relief)
        );
        let (relief, _) = judged(&picture(&spot), n, 0.0);
        assert!(mean(&relief) < 0.1, "{}", mean(&relief));
        let (relief, smeared) = judged(&picture(&long), n, 0.0);
        assert!(
            mean(&relief) < 0.05 && mean(&smeared) > 0.9,
            "{}",
            mean(&smeared)
        );
    }
}
