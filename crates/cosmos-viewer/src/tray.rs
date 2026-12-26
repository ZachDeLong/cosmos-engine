//! The things that lie at the bottom of the ring's picture: three moons to drag out.
//! And how heavy a moon is, said by what a player knows.

use crate::render::planet_draw::{SMALL, SMALL_MOONS, airless};
use crate::render::planet_map::{self, Body, Kind, Layer, Map};
use crate::render::thrown::{all_looks, looks_like};
use cosmos_reference::moons::disc_radius;
use egui::{Color32, ColorImage, TextureHandle};
use glam::Vec3;
use std::sync::mpsc::{Receiver, channel};

/// A moon at the bottom.
pub struct Thing {
    pub name: &'static str,
    /// Its mass as a share of the planet's.
    pub mass: f64,
    /// How large it lies there, in points, and how far over its name.
    pub size: f32,
    pub over: f32,
}

/// As heavy as Saturn's moon Rhea, Pluto and our Moon, if the planet is Saturn.
pub const THINGS: [Thing; 3] = [
    Thing {
        name: "Small moon",
        mass: 4.06e-6,
        size: 28.0,
        over: 14.0,
    },
    Thing {
        name: "Moon",
        mass: 2.29e-5,
        size: 42.0,
        over: 9.0,
    },
    Thing {
        name: "Big moon",
        mass: 1.29e-4,
        size: 60.0,
        over: 3.0,
    },
];
/// The one that a key takes.
pub const USUAL: usize = 1;

/// Real ones, by their share of Saturn's mass (5.683e26 kg).
const KNOWN: [(f64, &str); 8] = [
    (6.6e-8, "Saturn's moon Mimas"),
    (1.9e-7, "Saturn's moon Enceladus"),
    (1.09e-6, "Saturn's moon Tethys"),
    (4.06e-6, "Saturn's moon Rhea"),
    (2.29e-5, "Pluto"),
    (8.45e-5, "Jupiter's moon Europa"),
    (1.29e-4, "our Moon"),
    (2.37e-4, "Saturn's moon Titan"),
];

/// How heavy a moon of this share of the planet's mass is.
pub fn heavy(mass: f64) -> String {
    let lighter = KNOWN.iter().rev().find(|k| k.0 <= mass * 1.15);
    let (of, name) = lighter.unwrap_or(&KNOWN[0]);
    let times = mass / of;
    let how = match times {
        ..0.6 => "Half as".into(),
        ..0.87 => "Not quite as".into(),
        ..1.15 => "As".into(),
        ..1.35 => return format!("A little heavier than {name}"),
        ..1.75 => "One and a half times as".into(),
        ..2.5 => "Twice as".into(),
        _ => format!("{times:.0} times as"),
    };
    format!("{how} heavy as {name}")
}

/// The same without whose moon that one is.
pub fn heavy_shortly(mass: f64) -> String {
    heavy(mass)
        .replace("Saturn's moon ", "")
        .replace("Jupiter's moon ", "")
}

/// A ball of `size` pixels in the Sun. `ground`: what is at a place on it, as light and
/// how it leans to the right and up.
fn ball(size: usize, ground: impl Fn(Vec3) -> ([f32; 3], [f32; 2])) -> ColorImage {
    const FINE: usize = 3;
    let sun = Vec3::new(-0.6, 0.5, 0.62).normalize();
    let r = size as f32 / 2.0 - 1.5;
    let pixel = |k: usize| {
        let (mut sum, mut hits) = ([0.0f32; 3], 0.0);
        for s in 0..FINE * FINE {
            let off = |k: usize| (k as f32 + 0.5) / FINE as f32;
            let x = (k % size) as f32 + off(s % FINE) - size as f32 / 2.0;
            let y = (k / size) as f32 + off(s / FINE) - size as f32 / 2.0;
            let (u, v) = (x / r, -y / r);
            let q2 = u * u + v * v;
            if q2 > 1.0 {
                continue;
            }
            let n = Vec3::new(u, v, (1.0 - q2).sqrt());
            let (colour, [right, up]) = ground(n);
            let lean = (n - Vec3::new(right, up, 0.0)).normalize();
            let light = lean.dot(sun).max(0.0).powf(0.8) * 1.15 + 0.06;
            (0..3).for_each(|i| sum[i] += colour[i] * light);
            hits += 1.0;
        }
        let of = |i: usize| {
            let v = (sum[i] / f32::max(hits, 1.0)).clamp(0.0, 1.0);
            (v.powf(1.0 / 2.2) * 255.0) as u8
        };
        let alpha = (255.0 * hits / (FINE * FINE) as f32) as u8;
        Color32::from_rgba_unmultiplied(of(0), of(1), of(2), alpha)
    };
    ColorImage::new([size, size], (0..size * size).map(pixel).collect())
}

/// A layer of a map, and the pixels of its six faces.
type Faces<'a> = (&'a Layer, Vec<Vec<u8>>);

/// A picture of a moon by its small map, its best side to the front.
fn portrait(map: &Map, size: usize) -> Result<ColorImage, String> {
    let faces = |kind| -> Result<Option<Faces>, String> {
        let Some(layer) = map.layer(kind) else {
            return Ok(None);
        };
        let all: Result<_, _> = (0..6).map(|f| planet_map::pixels(layer, f)).collect();
        Ok(Some((layer, all?)))
    };
    let colour = faces(Kind::Colour)?.ok_or("it has no colours")?;
    let slopes = faces(Kind::Slopes)?;
    let read = |(layer, faces): &Faces, n: Vec3, values: usize, v: usize| {
        let (face, s, t) = planet_map::spot(n.as_dvec3().to_array());
        let wide = layer.face as usize;
        let at = |s: f64| (s * wide as f64 - 0.5).clamp(0.0, wide as f64 - 1.001);
        let (x, y) = (at(s), at(t));
        let of = |dx, dy| {
            let texel = (y as usize + dy) * wide + x as usize + dx;
            faces[face][texel * values + v] as f64
        };
        let (fx, fy) = (x.fract(), y.fract());
        let row = |dy| of(0, dy) * (1.0 - fx) + of(1, dy) * fx;
        (row(0) * (1.0 - fy) + row(1) * fy) as f32
    };
    let east = airless::best_side(map.body) as f32;
    let (s, c) = east.to_radians().sin_cos();
    let (right, up, front) = (Vec3::new(-s, c, 0.0), Vec3::Z, Vec3::new(c, s, 0.0));
    let bright = airless::ground(map.body).map_or(1.5, |g| g.bright);
    Ok(ball(size, |n| {
        let own = right * n.x + up * n.y + front * n.z;
        let light = std::array::from_fn(|v| (read(&colour, own, 3, v) / 255.0).powf(2.2) * bright);
        let mut lean = [0.0; 2];
        if let Some(slopes) = &slopes {
            let of = |v| (read(slopes, own, 2, v) - 128.0) / 127.0 * slopes.0.range;
            let east = Vec3::new(-own.y, own.x, 0.0).normalize_or(Vec3::Y);
            let steep = east * of(0) + own.cross(east) * of(1);
            lean = [steep.dot(right), steep.dot(up)];
        }
        (light, lean)
    }))
}

/// A star of `size` pixels: brightest in its middle, with a glow about it.
pub fn glow(size: usize) -> ColorImage {
    let half = size as f32 / 2.0;
    let pixel = |k: usize| {
        let x = (k % size) as f32 + 0.5 - half;
        let y = (k / size) as f32 + 0.5 - half;
        let q = x.hypot(y) / half;
        // The disc is so large, and beyond it is light alone.
        const DISC: f32 = 0.62;
        let edge = ((DISC - q) * half + 0.5).clamp(0.0, 1.0);
        let up = (1.0 - (q / DISC).min(1.0).powi(2)).sqrt();
        let halo = 0.55 * ((1.0 - q) / (1.0 - DISC)).clamp(0.0, 1.0).powi(2);
        let of = |mid: f32, rim: f32| edge * (rim + (mid - rim) * up) + (1.0 - edge) * halo * rim;
        let [r, g, b] = [of(1.0, 1.0), of(0.95, 0.68), of(0.82, 0.3)];
        let to = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
        // The glow adds to what is behind it.
        Color32::from_rgba_premultiplied(to(r), to(g), to(b), to(edge))
    };
    ColorImage::new([size, size], (0..size * size).map(pixel).collect())
}

/// Pictures of worlds by their small maps, made beside the window. Grey until then.
#[derive(Default)]
pub struct Portraits {
    coming: Option<Receiver<Vec<(Body, ColorImage)>>>,
    made: Vec<(Body, TextureHandle)>,
    grey: Option<TextureHandle>,
}

impl Portraits {
    /// Those that are `wanted`, of `size` pixels.
    pub fn now(
        &mut self,
        ctx: &egui::Context,
        size: usize,
        wanted: impl Fn(Body) -> bool + Send + 'static,
    ) {
        let options = egui::TextureOptions {
            mipmap_mode: Some(egui::TextureFilter::Linear),
            ..egui::TextureOptions::LINEAR
        };
        if self.grey.is_none() {
            let plain = ball(size, |_| ([0.62, 0.61, 0.60], [0.0; 2]));
            self.grey = Some(ctx.load_texture("a moon", plain, options));
            let (tell, coming) = channel();
            self.coming = Some(coming);
            let ctx = ctx.clone();
            crate::beside::spawn(move || {
                _ = tell.send(portraits(size, wanted));
                ctx.request_repaint();
            });
        }
        if let Some(all) = self.coming.as_ref().and_then(|c| c.try_recv().ok()) {
            let load = |(b, i): (Body, ColorImage)| (b, ctx.load_texture(b.name(), i, options));
            self.made = all.into_iter().map(load).collect();
            self.coming = None;
        }
    }

    pub fn of(&self, body: Body) -> TextureHandle {
        let made = self.made.iter().find(|m| m.0 == body).map(|m| &m.1);
        made.or(self.grey.as_ref()).expect("made first").clone()
    }
}

fn portraits(size: usize, wanted: impl Fn(Body) -> bool) -> Vec<(Body, ColorImage)> {
    let all = [SMALL, SMALL_MOONS].map(planet_map::split);
    let maps = all.into_iter().flatten().flatten();
    let one = |m: Map| Some((m.body, portrait(&m, size).ok()?));
    maps.filter(|m| wanted(m.body)).filter_map(one).collect()
}

/// The pictures of these worlds and of a star, for a test to save.
#[cfg(test)]
pub fn pictures(names: [&'static str; 3], size: usize) -> Vec<(&'static str, ColorImage)> {
    let all = portraits(size, |b| names.contains(&b.name()));
    let all = all.into_iter().map(|(b, i)| (b.name(), i));
    all.chain([("star", glow(size))]).collect()
}

/// The [`THINGS`] as they will look in the ring: the next one that is thrown has the face
/// it lies there with.
#[derive(Default)]
pub struct Balls(Portraits);

impl Balls {
    /// `next`: the number the next moon gets.
    pub fn now(&mut self, ctx: &egui::Context, next: u32) -> [TextureHandle; 3] {
        // Sharp also on a dense screen.
        let size = 2 * THINGS.iter().fold(0, |m, t| m.max(t.size as usize));
        self.0.now(ctx, size, |b| all_looks().any(|l| l == b));
        THINGS.each_ref().map(|t| self.of(next, t.mass))
    }

    /// Moon `id` of this mass.
    pub fn of(&self, id: u32, mass: f64) -> TextureHandle {
        self.0.of(looks_like(id, disc_radius(mass)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moon_is_as_heavy_as_one_that_everybody_knows() {
        let all = THINGS.map(|t| heavy(t.mass));
        assert_eq!(
            all,
            [
                "As heavy as Saturn's moon Rhea",
                "As heavy as Pluto",
                "As heavy as our Moon"
            ]
        );
        assert_eq!(heavy(3e-8), "Half as heavy as Saturn's moon Mimas");
        assert_eq!(heavy(1e-5), "Twice as heavy as Saturn's moon Rhea");
        assert_eq!(heavy(2.9e-5), "A little heavier than Pluto");
        assert_eq!(heavy(1.6e-5), "4 times as heavy as Saturn's moon Rhea");
        assert_eq!(heavy(2.9e-4), "A little heavier than Saturn's moon Titan");
    }

    /// Each could be thrown: a run takes it, and none is so heavy that the game has to
    /// warn of what it does.
    #[test]
    fn every_thing_can_be_thrown() {
        for t in &THINGS {
            assert!(cosmos_core::replay::is_valid_mass(t.mass), "{}", t.name);
            assert!((1e-7..=3e-4).contains(&t.mass));
        }
        assert!(THINGS.windows(2).all(|w| w[0].mass < w[1].mass));
    }
}
