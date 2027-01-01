//! The grade "Extreme" of a star, above those of `sun.rs`: loops, clouds and
//! jets as gas with depth, eruptions, a corona, and a camera with film in it.
//! The shaders are `extreme.rs` and `camera.rs` in `shaders/cosmos-sun`.
//!
//! It uses what `sun.rs` paints ahead and nothing of how that is drawn, so the
//! other grades stay as they are. A picture is drawn [`Finish::samples`] times,
//! each time from another place in the pixel and, for a film, at another moment
//! while the shutter is open. The same star, eruption and time give the same
//! picture.

use super::above::Above;
use super::*;

/// As in `shaders/cosmos-sun/src/extreme.rs`.
const LIGHTS: usize = 24;
const EXTRA: usize = 16 * (5 + 7 * BURSTS + LIGHTS);
/// Flares and eruptions that are drawn at a time. The shaders have the number too.
const BURSTS: usize = 12;
/// Eruptions that somebody asks for at a time: they have the first places.
pub const ASKED: usize = 2;
/// And of the Sun's own at most so many have a rope at a time: they come next.
const ROPES: usize = ASKED + 2;

/// Bundles that start at a large spot, and threads of each.
const BUNDLES: i32 = 34;
const EACH: i32 = 36;

/// What a click on the star's name says with this grade.
pub const HONEST: &str = "Drawn, not simulated. In the ember colours that NASA gives to \
                          ultraviolet light of 304 ångström, which hot helium sends out. As \
                          measured: heights, drops falling at 70 km/s, an eruption at 450 km/s. \
                          Made up or too much: how bright loops and corona are (far too bright), \
                          threads and jets thicker than real, bright points in minutes. A minute \
                          passes in a second.";

/// How finely this grade is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finish {
    /// Times that a picture is drawn, each a little to the side.
    pub samples: u32,
    /// Share of the pixels that gas is worked out for, along each side.
    pub gas: f32,
    /// Steps along a line of sight at most, and the shortest in Mm.
    pub steps: u32,
    pub least: f32,
    /// Grain of the film, in steps of 255.
    pub grain: f32,
    /// Pieces of a thread of a loop between two points of its path.
    pub finer: u32,
    /// Threads of the rope of an eruption, and pieces of each.
    pub threads: u32,
    pub pieces: u32,
}

impl Finish {
    /// For a window.
    pub const LIVE: Finish = Finish {
        samples: 1,
        gas: 0.5,
        steps: 110,
        least: 0.9,
        grain: 1.0,
        finer: 2,
        threads: 4200,
        pieces: 40,
    };
    /// What a slow card does with less of: share of the gas, and steps.
    /// A quick card has time for a second sample.
    const PACES: [(u32, f32, u32); 5] = [
        (2, 0.5, 110),
        (1, 0.5, 110),
        (1, 0.42, 90),
        (1, 0.34, 75),
        (1, 0.25, 60),
    ];

    /// Take less or more, by the time that pictures took in milliseconds with
    /// all their samples. Says whether it changed.
    pub fn pace(&mut self, took: f64, enough: f64) -> bool {
        let now = |p: &(u32, f32, u32)| p.0 <= self.samples && p.1 <= self.gas;
        let k = Self::PACES.iter().position(now).unwrap_or(0);
        let next = if took > enough && k + 1 < Self::PACES.len() {
            k + 1
        } else if k > 0 && took < enough * if k == 1 { 0.45 } else { 0.55 } {
            k - 1
        } else {
            return false;
        };
        (self.samples, self.gas, self.steps) = Self::PACES[next];
        true
    }

    /// For a film, however long it takes.
    pub const FILM: Finish = Finish {
        samples: 16,
        gas: 1.0,
        steps: 260,
        least: 0.55,
        grain: 1.6,
        finer: 5,
        threads: 8000,
        pieces: 90,
    };
}

/// How much there is of each part, 1 as meant. For trying things.
#[derive(Clone, Copy, Debug)]
pub struct Shares {
    pub jets: f32,
    pub clouds: f32,
    pub corona: f32,
    pub loops: f32,
    pub light: f32,
    pub spread: f32,
    pub exposure: f32,
}

impl Default for Shares {
    fn default() -> Self {
        Self {
            jets: 1.0,
            clouds: 1.0,
            corona: 1.0,
            loops: 1.0,
            light: 1.0,
            spread: 1.0,
            exposure: 1.0,
        }
    }
}

#[path = "sun_grass.rs"]
mod grass;
#[path = "sun_rope.rs"]
mod rope;
#[path = "sun_swing.rs"]
mod swing;
use grass::Grass;
pub use rope::Eruption;
#[allow(unused_imports)] // Not everyone that takes this file in chooses the kind.
pub use rope::Kind;

fn ease(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ------------------------------------------------------------------ spots that change

/// Features of noise that the outline of a spot goes on in a minute: it is
/// another one after some four hours.
pub const OUTLINES: f64 = 0.004;

/// The star with its spots as large as they are at a time. Each grows and
/// shrinks by a tenth in 10 to 25 hours.
pub fn changed(star: &Star, minutes: f64) -> Star {
    let mut out = star.clone();
    for (i, s) in out.spots.iter_mut().enumerate() {
        let own = |k: i32| f64::from(shape::hash(i as i32, k, 137));
        // Whole turns in [`AGE`], so that nothing jumps when that is over.
        let turns = (24.0 + 36.0 * own(0)).round();
        let phase = std::f64::consts::TAU * (turns * minutes / AGE + own(1));
        let size = 1.0 + 0.10 * phase.sin();
        s.umbra *= size;
        s.whole *= 1.0 + 0.6 * (size - 1.0);
    }
    out
}

// ------------------------------------------------------------------ light of the loops

/// A bundle of loops, as a light.
#[derive(Clone, Copy, Debug)]
struct Glow {
    feet: [Vec3; 2],
    top: Vec3,
    bright: f32,
    long: f32,
    number: f32,
    group: usize,
}

/// The bundles, and which one each thread belongs to.
fn glows(above: &Above, scale: f32) -> (Vec<Glow>, Vec<usize>) {
    let mut all: Vec<(i64, Glow)> = Vec::new();
    let mut whose = Vec::new();
    let mut known = std::collections::HashMap::new();
    for (i, rows) in above.threads.as_chunks::<2>().0.iter().enumerate() {
        let points = &above.points[i * above::LOOP_POINTS..][..above::LOOP_POINTS];
        let place = |k: usize| Vec3::from_slice(&points[k][..3]);
        let (number, group) = (rows[1][0], rows[1][2] as usize);
        let key = (group as i64) << 40 | (f64::from(number) * 1e9) as i64;
        let last = above::LOOP_POINTS - 1;
        let one = Glow {
            feet: [place(2), place(last - 2)],
            top: place(last / 2),
            bright: rows[0][0],
            long: rows[0][2] / scale,
            number,
            group,
        };
        let k = *known.entry(key).or_insert(all.len());
        match all.get_mut(k) {
            Some((_, g)) => g.bright += one.bright,
            None => all.push((key, one)),
        }
        whose.push(k);
    }
    (all.into_iter().map(|g| g.1).collect(), whose)
}

/// What a bundle does at a moment.
#[derive(Clone, Copy, Debug)]
struct Life {
    /// How bright it is, 0.7 on average, and how bright flares make it.
    bright: f32,
    flare: f32,
    /// How much of its gas rains down in it, 1 for much.
    rain: f32,
    /// How much of it is there at all: less while an eruption pulls it open.
    there: f32,
}

/// All bundles at a minute. A bundle is as good as steady for an hour or more. Then it is
/// heated: it lights up within minutes, and cools for some half an hour, a long one for
/// longer, and gas rains down in it. That goes on in one place or another all the time, more
/// so in a group that is busy, and flares light up those around them.
fn lives(all: &[Glow], minutes: f64, going_on: &[Eruption], star: &Star) -> Vec<Life> {
    let m = minutes;
    let scale = star.scale;
    let groups = all.iter().map(|g| g.group).max().map_or(0, |g| g + 1);
    let busy: Vec<f64> = (0..groups)
        .map(|g| rhythm::busy_group(star, g, m).sqrt().min(1.8))
        .collect();
    let mut out: Vec<Life> = (all.iter())
        .map(|g| {
            let seed = (g.number * 1e6) as i32 + g.group as i32;
            let own = |j: i32, k: i32| f64::from(shape::hash(seed, j, 307 + k));
            // Whole bundles come up and go again within hours.
            let slow = rhythm::wander(seed, m, 190.0);
            let mut life = 0.48 * (0.42 * slow).exp();
            let mut rain = 0.25;
            let every = 110.0 + 150.0 * own(0, 1);
            let cell = (m / every).floor();
            let long = f64::from(g.long);
            let (up, down) = (3.0 + 0.03 * long, 9.0 + 0.10 * long);
            for c in [cell - 1.0, cell] {
                let j = rhythm::stretch(c).wrapping_add(1);
                let t = m - (c + 0.8 * own(j, 2)) * every;
                if t <= 0.0 {
                    continue;
                }
                let much = 2.6 * own(j, 3).powi(3) * busy[g.group];
                let falls = (-(t - up).max(0.0) / down).exp();
                life += much * ease(0.0, up, t) * falls;
                rain += 0.8 * much.min(1.5) * ease(up, up + 0.7 * down, t) * falls;
            }
            Life {
                bright: life as f32,
                flare: 0.0,
                rain: rain as f32,
                there: 1.0,
            }
        })
        .collect();
    for e in going_on {
        let at = e.at * star.radius;
        let group = e.listed.map(|l| l.group);
        // Nothing is left of what was small.
        let since = e.flares_since(minutes - e.began);
        if e.is_over().is_some_and(|end| since > end) {
            continue;
        }
        for (g, life) in all.iter().zip(&mut out) {
            if group.is_some_and(|k| k != g.group) {
                continue;
            }
            let far = |p: Vec3| p.as_dvec3().distance(at) / scale;
            let far = far(g.feet[0]).min(far(g.feet[1]));
            if far > 260.0 {
                continue;
            }
            let long = f64::from(g.long);
            let own = |k| {
                f64::from(shape::hash(
                    (g.number * 1e6) as i32,
                    (e.own * 1e3) as i32,
                    k,
                ))
            };
            let (lit, other, rain) = e.lights_up(minutes, far, long, [own(331), own(332)]);
            life.flare += lit as f32;
            life.bright *= other as f32;
            life.rain += 1.6 * rain as f32;
            let high = ease(35.0, 95.0, long);
            if high > 0.0 {
                let gone = e.opens(minutes, g.top.as_dvec3().normalize());
                // Some give way, others stay where they are.
                let much = 0.95 * ease(0.35, 0.65, own(333));
                life.there *= 1.0 - (much * high * gone) as f32;
            }
        }
    }
    out
}

/// The lights of this moment around the eye, the strongest first: the bundles, and `others`.
/// What drops off the end of the list has faded to nothing by then.
fn lights(all: &[Glow], lives: &[Life], others: &[Vec4], eye: Vec3, star: &Star) -> Vec<Vec4> {
    let (r, scale) = (star.radius as f32, star.scale as f32);
    let seen = |p: Vec3, strong: f32| {
        let far = p.distance(eye) / (60.0 * scale);
        strong / (1.0 + far * far)
    };
    let others = others.iter().filter(|l| l.w > 0.0);
    let mut out: Vec<(f32, Vec4)> = others.map(|l| (seen(l.truncate(), l.w), *l)).collect();
    for (g, life) in all.iter().zip(lives) {
        // As `strand_vs` has it.
        let bright = (g.bright * life.bright + 3.0 * life.flare * g.bright.max(0.06)) * life.there;
        let top = g.top.length() - r;
        for (p, share, high) in [
            (g.feet[0], 0.5, 6.0 * scale),
            (g.feet[1], 0.5, 6.0 * scale),
            (g.top, 0.35, (0.8 * top).max(6.0 * scale)),
        ] {
            let p = p.normalize() * (r + high);
            out.push((seen(p, share * bright), p.extend(share * bright)));
        }
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    let least = out.get(LIGHTS).map_or(0.0, |l| l.0);
    out.truncate(LIGHTS);
    (out.into_iter())
        .map(|(seen, l)| {
            let fade = 1.0 - least / seen.max(1e-9);
            l.truncate().extend(l.w * fade)
        })
        .collect()
}

// ------------------------------------------------------------------ where the clouds are

/// Texels along a side of the six pictures that say where the nearest cloud is,
/// and how far away one is said to be at most, in Mm on the Sun.
const NEAR: u32 = 512;
/// Bytes that go to the card in one piece while the window shows pictures.
const AT_ONCE: usize = 4 << 20;
const FAR: f32 = 45.0;

/// The way that a texel of a cube map looks.
fn texel_dir(face: usize, a: f32, b: f32) -> Vec3 {
    match face {
        0 => Vec3::new(1.0, -b, -a),
        1 => Vec3::new(-1.0, -b, a),
        2 => Vec3::new(a, 1.0, b),
        3 => Vec3::new(a, -1.0, -b),
        4 => Vec3::new(a, -b, 1.0),
        _ => Vec3::new(-a, -b, -1.0),
    }
}

/// Where a direction is on a face, if it is before it.
fn on_face(face: usize, d: Vec3) -> Option<(f32, f32)> {
    let (m, a, b) = match face {
        0 => (d.x, -d.z, -d.y),
        1 => (-d.x, d.z, -d.y),
        2 => (d.y, d.x, d.z),
        3 => (-d.y, d.x, -d.z),
        4 => (d.z, d.x, -d.y),
        _ => (-d.z, -d.x, -d.y),
    };
    (m > 0.25).then(|| (a / m, b / m))
}

/// For every direction: how far the middle of the nearest cloud is, the way
/// along it, how high it is there, and how far with a side.
fn cloud_map(star: &Star, above: &Above) -> Vec<Vec<[f32; 4]>> {
    let (r, scale) = (star.radius as f32, star.scale as f32);
    let n = NEAR as usize;
    let rows = above.paths.as_chunks::<2>().0;
    std::thread::scope(|s| {
        let faces: Vec<_> = (0..6)
            .map(|face| {
                s.spawn(move || {
                    let mut out = vec![[FAR, 0.0, 0.0, FAR]; n * n];
                    for path in rows.as_chunks::<{ above::CLOUD_POINTS }>().0 {
                        for pair in path.windows(2) {
                            draw_near(&mut out, face, pair, r, scale);
                        }
                    }
                    out
                })
            })
            .collect();
        (faces.into_iter())
            .map(|f| f.join().expect("no panic"))
            .collect()
    })
}

fn draw_near(out: &mut [[f32; 4]], face: usize, pair: &[[[f32; 4]; 2]], r: f32, scale: f32) {
    let n = NEAR as i32;
    let place = |k: usize| Vec3::from_slice(&pair[k][0][..3]);
    let (a, b) = (place(0), place(1));
    let Some((u, v)) = on_face(face, 0.5 * (a + b)) else {
        return;
    };
    // A texel in the corner of a face covers less.
    let reach = FAR * scale + 0.5 * a.distance(b);
    let wide = reach / r * (1.0 + u * u + v * v) * 1.1;
    let range = |c: f32| {
        let to = |x: f32| ((x + 1.0) * 0.5 * n as f32) as i32;
        (to(c - wide).max(0), (to(c + wide) + 1).min(n - 1))
    };
    let ((x0, x1), (y0, y1)) = (range(u), range(v));
    let d = b - a;
    let long = d.length_squared().max(1e-9);
    let side = Vec3::from_slice(&pair[0][1][..3]);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let to = |k: i32| 2.0 * (k as f32 + 0.5) / n as f32 - 1.0;
            let p = texel_dir(face, to(x), to(y)).normalize() * r;
            let t = ((p - a).dot(d) / long).clamp(0.0, 1.0);
            let q = p - (a + d * t);
            let far = q.length() / scale;
            let old = &mut out[(y * n + x) as usize];
            if far >= old[0] {
                continue;
            }
            let mid = |k: usize, j: usize| pair[0][k][j] + (pair[1][k][j] - pair[0][k][j]) * t;
            let sense = if q.dot(side) < 0.0 { -1.0 } else { 1.0 };
            *old = [far, mid(0, 3) / scale, mid(1, 3), sense * far];
        }
    }
}

/// How high the loops of each group of spots reach, in Mm: the highest, and the
/// highest of the brighter half. To say how large they are.
#[allow(dead_code)]
pub fn loop_heights(star: &Star) -> Vec<[f64; 2]> {
    let all = glows(&Above::with(star, BUNDLES, EACH), star.scale as f32).0;
    let groups = star.spots.last().map_or(0, |s| s.group + 1);
    (0..groups)
        .map(|g| {
            let mut own: Vec<&Glow> = all.iter().filter(|l| l.group == g).collect();
            own.sort_by(|a, b| b.bright.total_cmp(&a.bright));
            let high = |l: &[&Glow]| {
                let tops = l.iter().map(|l| l.top.length() - star.radius as f32);
                f64::from(tops.fold(0.0, f32::max))
            };
            [high(&own), high(&own[..own.len().div_ceil(2)])]
        })
        .collect()
}

/// Where the clouds are: longitude and latitude of the middle in degrees, length
/// and height in Mm. To find views.
#[allow(dead_code)]
pub fn cloud_places(star: &Star) -> Vec<[f64; 4]> {
    let above = Above::with(star, 0, 1);
    let rows = above.paths.as_chunks::<2>().0;
    (rows.as_chunks::<{ above::CLOUD_POINTS }>().0.iter())
        .map(|path| {
            let n = Vec3::from_slice(&path[path.len() / 2][0][..3]).as_dvec3();
            let n = n.normalize();
            let tall = path.iter().map(|p| p[1][3]).fold(0.0, f32::max);
            let long = path.last().expect("there are points")[0][3];
            [
                n.y.atan2(n.x).to_degrees(),
                n.z.asin().to_degrees(),
                f64::from(long),
                f64::from(tall),
            ]
        })
        .collect()
}

// ------------------------------------------------------------------ pipelines and pictures

/// What one star needs besides its [`Sun`].
pub struct Rich {
    loops: wgpu::BindGroup,
    /// What each bundle of them does now.
    lives: wgpu::Buffer,
    groups: Vec<above::Group>,
    glows: Vec<Glow>,
    clouds: wgpu::TextureView,
}

/// Pictures of one size.
struct Frame {
    size: (u32, u32),
    gas_size: (u32, u32),
    gas: wgpu::TextureView,
    gas_group: wgpu::BindGroup,
    /// A sample, as light and not yet as colours of a screen.
    #[cfg_attr(not(test), allow(dead_code))]
    one_texture: wgpu::Texture,
    one: wgpu::TextureView,
    one_group: wgpu::BindGroup,
    depth: wgpu::TextureView,
    sum: wgpu::TextureView,
    sum_group: wgpu::BindGroup,
    /// Smaller copies: each, and itself to read.
    copies: Vec<(wgpu::TextureView, wgpu::BindGroup)>,
    wide_group: wgpu::BindGroup,
}

/// What the threads of eruptions are drawn from.
struct Ropes {
    axis: wgpu::Buffer,
    pieces: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// Whose pieces there are.
    whose: [Option<rope::Name>; ROPES],
    /// The ways of the pieces of those that there were last, and of one that a thread
    /// works out now.
    known: Vec<(rope::Name, Vec<u8>)>,
    coming: Option<(rope::Name, std::sync::mpsc::Receiver<Vec<u8>>)>,
    /// Those that are drawn now.
    now: [bool; ROPES],
}

impl Ropes {
    /// The ways of the pieces of an eruption. To work them out takes longer than a frame has,
    /// so `beside` the window a thread does it, and until then there is nothing.
    fn ways(&mut self, e: &Eruption, star: &Star, beside: bool) -> Option<&[u8]> {
        let name = e.name();
        if !self.known.iter().any(|k| k.0 == name) {
            let made = if !beside {
                Some(put(e.pieces(star).as_flattened()))
            } else {
                match &self.coming {
                    Some((who, ways)) if *who == name => ways.try_recv().ok(),
                    _ => {
                        let (to, ways) = std::sync::mpsc::channel();
                        let (e, star) = (*e, star.clone());
                        // It has nothing to do with the card, so the program can end before it.
                        std::thread::spawn(move || {
                            let _ = to.send(put(e.pieces(&star).as_flattened()));
                        });
                        self.coming = Some((name, ways));
                        None
                    }
                }
            };
            self.known.push((name, made?));
            self.known.drain(..self.known.len().saturating_sub(ROPES));
        }
        self.known.iter().find(|k| k.0 == name).map(|k| &k.1[..])
    }
}

/// Copies of the picture for light that spreads, from half the size down.
const SPREADS: u32 = 8;

pub struct Extreme {
    pub finish: Finish,
    pub shares: Shares,
    /// Nobody waits for what takes longer than a frame has: for a window.
    pub beside: bool,
    /// Minutes of the Sun that pass in a second of the picture: what would swing too fast to
    /// be seen does not.
    pub pace: f64,
    depth: wgpu::TextureFormat,
    hdr: wgpu::TextureFormat,
    extra: wgpu::Buffer,
    extra_layout: wgpu::BindGroupLayout,
    /// With the clouds of the star, and with none.
    extra_group: wgpu::BindGroup,
    camera_group: wgpu::BindGroup,
    gas_pipe: wgpu::RenderPipeline,
    sky_pipe: wgpu::RenderPipeline,
    /// What a [`Veil`] takes and gives.
    veil_pipes: [wgpu::RenderPipeline; 2],
    body_pipe: wgpu::RenderPipeline,
    lay_pipe: wgpu::RenderPipeline,
    strand_pipe: wgpu::RenderPipeline,
    /// The rope of an eruption, its loops, and what falls back. And spicules.
    rope_pipes: [wgpu::RenderPipeline; 4],
    grass: Grass,
    ropes: Ropes,
    /// What the Sun does by itself, and what is drawn of it now.
    known: rhythm::Known,
    going_on: Vec<Eruption>,
    bursts: [Option<Eruption>; BURSTS],
    add_pipe: wgpu::RenderPipeline,
    wide_pipe: wgpu::RenderPipeline,
    camera_pipe: wgpu::RenderPipeline,
    rich: Rich,
    frame: Option<Frame>,
    /// Pictures drawn, for the grain of the film.
    drawn: u32,
}

/// What is seen at a moment while the shutter is open.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub view: View,
    /// From the eye to the star's middle, in Mm.
    pub middle: DVec3,
    pub minutes: f64,
    pub eye: f64,
    /// Brightness of the disc's middle, or as the camera finds it.
    pub light: Option<f64>,
    /// As [`Seen::outshine`].
    pub outshine: f64,
}

/// Numbers of Halton's row: evenly spread, whatever how many there are.
fn halton(mut i: u32, base: u32) -> f64 {
    let (mut f, mut r) = (1.0, 0.0);
    while i > 0 {
        f /= base as f64;
        r += f * (i % base) as f64;
        i /= base;
    }
    r
}

type Card<'a> = (&'a wgpu::Device, &'a wgpu::Queue);

/// What stands nearer than the star.
pub struct Before<'a> {
    /// Draws it into light, against the depth of the star. Once for a picture, over all of its
    /// samples together and before the film. In stages, what is far first: each veil is laid
    /// over the end of its stage, before anything nearer is there.
    #[allow(clippy::type_complexity)]
    pub draw:
        &'a mut dyn FnMut(&mut wgpu::CommandEncoder, &wgpu::TextureView, &wgpu::TextureView, usize),
    pub veils: &'a [Veil],
}

/// What the star does to a world that is hardly nearer than it: its glow lies before that
/// world too, and the camera is set for the star. Both are gone the more the world is in
/// front, so nothing jumps when one comes round from behind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Veil {
    /// Pixels: left, top, width and height.
    pub rect: [u32; 4],
    /// A little farther than the world.
    pub depth: f32,
    /// How much of the glow lies before it.
    pub glow: f64,
    /// How much of its own light is lost.
    pub lost: f64,
}

impl Extreme {
    /// `depth` as for `pipes`, `window`: format of what comes out. `rest` as in [`Rich::new`].
    pub fn new(
        (device, queue): Card<'_>,
        pipes: &Pipes,
        hdr: wgpu::TextureFormat,
        depth: Depth,
        window: wgpu::TextureFormat,
        (star, rest): (&Star, &dyn Fn()),
        finish: Finish,
    ) -> Self {
        use wgpu::TextureViewDimension::Cube;
        let extra_layout = layout(
            device,
            "extreme",
            &[
                (0, buffer_type(true, false)),
                (1, picture_type(Cube)),
                (2, buffer_type(false, false)),
            ],
        );
        let camera_layout = layout(device, "camera", &[(0, buffer_type(true, false))]);
        let look = Some(&pipes.look_layout);
        let extra = Some(&extra_layout);
        let flat = Some(&pipes.flat_layout);
        let spread = Some(&pipes.spread_layout);
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let part = |src_factor, dst_factor| wgpu::BlendComponent {
            src_factor,
            dst_factor,
            operation: wgpu::BlendOperation::Add,
        };
        use wgpu::BlendFactor::{Constant, One, Zero};
        let share = part(Constant, One);
        // Over what is nearer than the star, and nothing else.
        let nearer = Depth {
            compare: wgpu::CompareFunction::Less,
            ..depth
        };
        let only_light = |color| {
            let alpha = part(Zero, One);
            Some(wgpu::BlendState { color, alpha })
        };
        let sum = wgpu::BlendState {
            color: share,
            alpha: share,
        };
        let pipe = |vs, fs, groups: &[_], format, blend, depth| {
            Pipe {
                vs,
                fs,
                groups,
                formats: &[format],
                blend,
                topology: match fs {
                    "extreme::strand_fs" | "rope::thread_fs" => {
                        wgpu::PrimitiveTopology::TriangleStrip
                    }
                    _ => TRIANGLES,
                },
                depth,
            }
            .build(device, &pipes.module)
        };
        let full = "full_vs";
        let always = Depth {
            compare: wgpu::CompareFunction::Always,
            ..depth
        };
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("extreme"),
            size: EXTRA as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let rich = Rich::new(device, queue, pipes, star, rest);
        let rows = |label, rows: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: 16 * rows as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let axis = rows("ropes", ROPES * 3 * rope::AXIS);
        let pieces = rows("pieces", ROPES * rope::PIECES * rope::FALLS);
        let ropes = Ropes {
            group: bind(
                device,
                &pipes.loop_layout,
                &[
                    (0, axis.as_entire_binding()),
                    (1, pieces.as_entire_binding()),
                ],
            ),
            axis,
            pieces,
            whose: [None; ROPES],
            known: vec![],
            coming: None,
            now: [false; ROPES],
        };
        let threads = |vs| {
            pipe(
                vs,
                "rope::thread_fs",
                &[look, Some(&pipes.loop_layout), extra],
                hdr,
                over,
                Some((depth, false)),
            )
        };
        Self {
            rope_pipes: [
                "rope::rope_vs",
                "rope::arcade_vs",
                "rope::rain_vs",
                "rope::grass_vs",
            ]
            .map(threads),
            grass: Grass::new(device, pipes),
            ropes,
            known: Default::default(),
            going_on: vec![],
            bursts: [None; BURSTS],
            pace: 1.0,
            finish,
            shares: Shares::default(),
            beside: false,
            depth: depth.format,
            hdr,
            extra_group: bind(
                device,
                &extra_layout,
                &[
                    (0, buffer.as_entire_binding()),
                    (1, wgpu::BindingResource::TextureView(&rich.clouds)),
                    (2, rich.lives.as_entire_binding()),
                ],
            ),
            camera_group: bind(device, &camera_layout, &[(0, buffer.as_entire_binding())]),
            extra: buffer,
            gas_pipe: pipe(
                full,
                "extreme::gas_fs",
                &[look, None, extra],
                hdr,
                None,
                None,
            ),
            sky_pipe: pipe(
                "around_vs",
                "extreme::sky_fs",
                &[look, None, extra],
                hdr,
                over,
                Some((depth, false)),
            ),
            veil_pipes: [
                pipe(
                    full,
                    "camera::add_fs",
                    &[spread],
                    hdr,
                    only_light(part(Zero, Constant)),
                    Some((nearer, false)),
                ),
                pipe(
                    "around_vs",
                    "extreme::sky_fs",
                    &[look, None, extra],
                    hdr,
                    only_light(share),
                    Some((nearer, false)),
                ),
            ],
            body_pipe: pipe(
                full,
                "extreme::body_fs",
                &[look, None, extra],
                hdr,
                over,
                Some((depth, true)),
            ),
            lay_pipe: pipe(
                full,
                "extreme::lay_fs",
                &[look, flat],
                hdr,
                over,
                Some((always, false)),
            ),
            strand_pipe: pipe(
                "extreme::strand_vs",
                "extreme::strand_fs",
                &[look, Some(&pipes.loop_layout), extra],
                hdr,
                Some(ADD),
                Some((depth, false)),
            ),
            add_pipe: pipe(full, "camera::add_fs", &[spread], hdr, Some(sum), None),
            wide_pipe: pipe(
                full,
                "camera::wide_fs",
                &[spread],
                SPREAD_FORMAT,
                over,
                None,
            ),
            camera_pipe: pipe(
                full,
                "camera::camera_fs",
                &[spread, flat, Some(&camera_layout)],
                window,
                None,
                None,
            ),
            rich,
            extra_layout,
            frame: None,
            drawn: 0,
        }
    }

    /// Another star's loops and clouds from now on.
    pub fn put(&mut self, device: &wgpu::Device, rich: Rich) {
        self.extra_group = bind(
            device,
            &self.extra_layout,
            &[
                (0, self.extra.as_entire_binding()),
                (1, wgpu::BindingResource::TextureView(&rich.clouds)),
                (2, rich.lives.as_entire_binding()),
            ],
        );
        self.rich = rich;
    }

    /// Give back what only a picture needs, until there is one again.
    pub fn rest(&mut self) {
        self.frame = None;
    }

    fn fit(&mut self, device: &wgpu::Device, pipes: &Pipes, size: (u32, u32)) {
        let part = |n: u32| ((n as f32 * self.finish.gas).ceil() as u32).max(1);
        let gas_size = (part(size.0), part(size.1));
        let same = |f: &Frame| f.size == size && f.gas_size == gas_size;
        if self.frame.as_ref().is_some_and(same) {
            return;
        }
        let make = |label, (width, height), format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
        };
        let see = |texture: &wgpu::Texture| texture.create_view(&Default::default());
        let read = |view: &wgpu::TextureView| {
            use wgpu::BindingResource::{Sampler, TextureView};
            let entries = [(0, TextureView(view)), (1, Sampler(&pipes.smooth))];
            bind(device, &pipes.spread_layout, &entries)
        };
        let flat = |view: &wgpu::TextureView| {
            let view = wgpu::BindingResource::TextureView(view);
            bind(device, &pipes.flat_layout, &[(0, view)])
        };
        let gas = see(&make("gas", gas_size, self.hdr));
        let one_texture = make("a sample", size, self.hdr);
        let one = see(&one_texture);
        let sum = see(&make("samples", size, self.hdr));
        let copies: Vec<_> = (0..SPREADS)
            .map(|k| {
                let less = |n: u32| (n >> (k + 1)).max(1);
                let small = (less(size.0), less(size.1));
                let view = see(&make("spread far", small, SPREAD_FORMAT));
                let group = read(&view);
                (view, group)
            })
            .collect();
        self.frame = Some(Frame {
            size,
            gas_size,
            gas_group: flat(&gas),
            gas,
            one_group: read(&one),
            one_texture,
            one,
            depth: see(&make("depth", size, self.depth)),
            sum_group: read(&sum),
            sum,
            wide_group: flat(&copies[0].0),
            copies,
        });
    }

    /// Draw a picture into `to`. `seen` is asked for each sample with how far
    /// the shutter is, from 0 to 1. `behind` draws what lies behind the star,
    /// and has to clear the picture. The card gets a piece of work for every
    /// sample. `eruptions` are those that somebody asked for: what the Sun does by
    /// itself follows from the star and the minute.
    #[allow(clippy::too_many_arguments)]
    pub fn picture(
        &mut self,
        (device, queue): Card<'_>,
        pipes: &Pipes,
        sun: &mut Sun,
        seen: &dyn Fn(f64) -> Moment,
        eruptions: &[Eruption],
        behind: &mut dyn FnMut(
            &mut wgpu::CommandEncoder,
            &wgpu::TextureView,
            &wgpu::TextureView,
            &View,
        ),
        clock: Option<&mut crate::gpu_time::GpuTime>,
        to: &wgpu::TextureView,
    ) -> wgpu::SubmissionIndex {
        self.picture_with(
            (device, queue),
            pipes,
            sun,
            seen,
            eruptions,
            behind,
            None,
            clock,
            to,
        )
    }

    /// The same, with something before the star.
    #[allow(clippy::too_many_arguments)]
    pub fn picture_with(
        &mut self,
        (device, queue): Card<'_>,
        pipes: &Pipes,
        sun: &mut Sun,
        seen: &dyn Fn(f64) -> Moment,
        eruptions: &[Eruption],
        behind: &mut dyn FnMut(
            &mut wgpu::CommandEncoder,
            &wgpu::TextureView,
            &wgpu::TextureView,
            &View,
        ),
        mut before: Option<Before<'_>>,
        mut clock: Option<&mut crate::gpu_time::GpuTime>,
        to: &wgpu::TextureView,
    ) -> wgpu::SubmissionIndex {
        let size = seen(0.0).view.size;
        self.fit(device, pipes, size);
        self.drawn = (self.drawn + 1) % 4096;
        let n = self.finish.samples.max(1);
        let mut last = None;
        for k in 0..n {
            // The first sample is in the middle of the pixel and of the time.
            let place = |base| (halton(k + 1, base) - 0.5) * if n > 1 { 1.0 } else { 0.0 };
            let open = if n > 1 { halton(k + 1, 5) } else { 0.5 };
            let now = seen(open);
            sun.alive = true;
            // Here there can be many, and none of them is the one of the other grades.
            sun.flare = Some(Flare {
                group: 0,
                strong: 0.0,
                since: 0.0,
            });
            self.choose(&sun.star, eruptions, &now);
            let one = Seen {
                view: &now.view,
                middle: now.middle,
                turn: DQuat::IDENTITY,
                minutes: now.minutes,
                eye: now.eye,
                light: now.light,
                outshine: now.outshine,
            };
            let mut enc = device.create_command_encoder(&Default::default());
            if let Some(c) = clock.as_mut().filter(|_| k == 0) {
                c.mark(&mut enc, "paint");
            }
            sun.prepare(device, queue, &mut enc, pipes, &one);
            sun.flare = None;
            self.lay_ropes(queue, &sun.star, now.minutes);
            self.grass.grow(queue, &sun.star, &now, self.shares.jets);
            let lives = lives(&self.rich.glows, now.minutes, &self.going_on, &sun.star);
            let words = self.words(sun, &now, &lives, [place(2), place(3)], k);
            queue.write_buffer(&self.extra, 0, &put(&words));
            let (star, all) = (&sun.star, &self.rich.glows);
            let swings = swing::swings(all, now.minutes, &self.going_on, star, self.pace);
            let row = |(l, aside): (&Life, &f32)| {
                [l.bright, l.flare, l.rain, l.there, *aside, 0.0, 0.0, 0.0]
            };
            let rows: Vec<f32> = lives.iter().zip(&swings).flat_map(row).collect();
            queue.write_buffer(&self.rich.lives, 0, &put(&rows));
            let f = self.frame.as_ref().expect("made");
            if let Some(c) = clock.as_mut().filter(|_| k == 0) {
                c.mark(&mut enc, "gas");
            }
            {
                let mut pass = paint_pass(&mut enc, "gas", &[&f.gas], None, true);
                pass.set_pipeline(&self.gas_pipe);
                pass.set_bind_group(0, sun.group(), &[]);
                pass.set_bind_group(2, &self.extra_group, &[]);
                pass.draw(0..3, 0..1);
            }
            behind(&mut enc, &f.one, &f.depth, &now.view);
            if let Some(c) = clock.as_mut().filter(|_| k == 0) {
                c.mark(&mut enc, "star");
            }
            self.scene(&mut enc, sun, now, before.is_some() && k + 1 == n);
            if let Some(c) = clock.as_mut().filter(|_| k == 0) {
                c.mark(&mut enc, "camera");
            }
            if n > 1 {
                let mut pass = paint_pass(&mut enc, "add", &[&f.sum], None, k == 0);
                pass.set_pipeline(&self.add_pipe);
                pass.set_blend_constant(wgpu::Color {
                    r: 1.0 / n as f64,
                    g: 1.0 / n as f64,
                    b: 1.0 / n as f64,
                    a: 1.0 / n as f64,
                });
                pass.set_bind_group(0, &f.one_group, &[]);
                pass.draw(0..3, 0..1);
            }
            if let Some(b) = before.as_mut().filter(|_| k + 1 == n) {
                self.stand_before(&mut enc, sun, b);
            }
            if k + 1 == n {
                self.develop(&mut enc, pipes, to);
            }
            if let Some(c) = clock.as_mut().filter(|_| k == 0) {
                c.end(&mut enc);
            }
            last = Some(queue.submit([enc.finish()]));
            if let Some(c) = clock.as_mut().filter(|_| k == 0) {
                c.after_submit();
            }
        }
        last.expect("there is a sample")
    }

    /// What goes on at a moment, and what of it is drawn: what is asked for, the ropes, and
    /// of the rest what is seen most.
    fn choose(&mut self, star: &Star, asked: &[Eruption], now: &Moment) {
        let minutes = now.minutes;
        let own = self.known.around(star, minutes);
        self.going_on.clear();
        self.going_on.extend(asked.iter().take(ASKED));
        self.going_on.extend(own.iter().map(Eruption::listed));
        self.bursts = [None; BURSTS];
        let eye = -now.middle;
        let edge = star.radius / eye.length();
        let mut ropes = ASKED;
        let mut rest: Vec<(f64, Eruption)> = vec![];
        for (k, e) in self.going_on.iter().enumerate() {
            if k < asked.len().min(ASKED) {
                self.bursts[k] = Some(*e).filter(|e| e.seen(minutes));
            } else if e.seen(minutes) && ropes < ROPES {
                self.bursts[ropes] = Some(*e);
                ropes += 1;
            } else {
                // The loops of one behind the edge can still stand over it.
                let turned = e.at.dot(eye) / eye.length();
                let weight = e.weight(minutes) * ease(edge - 0.35, edge - 0.10, turned);
                if weight > 1e-4 {
                    rest.push((weight, *e));
                }
            }
        }
        rest.sort_by(|a, b| b.0.total_cmp(&a.0));
        let places = BURSTS - ROPES;
        // What drops off the end has faded to nothing by then.
        let least = rest.get(places).map_or(0.0, |r| r.0);
        for (k, (weight, mut e)) in rest.into_iter().take(places).enumerate() {
            e.share *= 1.0 - least / weight;
            self.bursts[ROPES + k] = Some(e);
        }
    }

    /// Where the ropes are now, and once for each eruption the ways of its pieces.
    fn lay_ropes(&mut self, queue: &wgpu::Queue, star: &Star, minutes: f64) {
        for k in 0..ROPES {
            let one = self.bursts[k].as_ref().filter(|e| e.seen(minutes));
            self.ropes.now[k] = one.is_some();
            let Some(e) = one else { continue };
            let axis = e.axis(star, minutes - e.began);
            let at = (k * 16 * 3 * rope::AXIS) as u64;
            queue.write_buffer(&self.ropes.axis, at, &put(axis.as_flattened()));
            let who = Some(e.name());
            if self.ropes.whose[k] != who {
                // One can move to the other's place in the list.
                self.ropes.whose[k] = None;
                let to = self.ropes.pieces.clone();
                if let Some(ways) = self.ropes.ways(e, star, self.beside) {
                    let at = (k * 16 * rope::PIECES * rope::FALLS) as u64;
                    queue.write_buffer(&to, at, ways);
                    self.ropes.whose[k] = who;
                }
            }
        }
    }

    /// Everything into the picture of one sample. `keep`: its depth is needed after it.
    fn scene(&self, enc: &mut wgpu::CommandEncoder, sun: &Sun, now: Moment, keep: bool) {
        let f = self.frame.as_ref().expect("made");
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("star"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &f.one,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &f.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: match keep {
                        true => wgpu::StoreOp::Store,
                        false => wgpu::StoreOp::Discard,
                    },
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, sun.group(), &[]);
        pass.set_bind_group(2, &self.extra_group, &[]);
        pass.set_pipeline(&self.sky_pipe);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&self.body_pipe);
        pass.draw(0..3, 0..1);
        if sun.disc > 26.0 {
            pass.set_pipeline(&self.lay_pipe);
            pass.set_bind_group(1, &f.gas_group, &[]);
            pass.draw(0..3, 0..1);
        }
        if self.grass.now > 0 {
            pass.set_pipeline(&self.rope_pipes[3]);
            pass.set_bind_group(1, &self.grass.group, &[]);
            pass.draw(0..12, 0..self.grass.now * grass::BLADES);
        }
        let bursts = self.bursts.iter().enumerate();
        let bursts = bursts.filter_map(|(k, e)| Some((k, e.as_ref()?)));
        for (k, e) in bursts.filter(|_| sun.disc > 26.0) {
            let first = (k as u32) << 16;
            pass.set_bind_group(1, &self.ropes.group, &[]);
            let (threads, long) = (self.finish.threads, 2 * (self.finish.pieces + 1));
            let rope = k < ROPES && self.ropes.now[k];
            let rains = rope && self.ropes.whose[k].is_some();
            // A small one has fewer loops.
            let loops = (threads as f64 * 0.6 * e.size.clamp(0.12, 1.0)) as u32;
            let all = [
                (if rope { threads } else { 0 }, long),
                (loops, long),
                (if rains { rope::PIECES as u32 } else { 0 }, 24),
            ];
            let all = self.rope_pipes.iter().zip(all);
            for (pipe, (many, points)) in all.filter(|(_, a)| a.0 > 0) {
                pass.set_pipeline(pipe);
                pass.draw(0..points, first..first + many);
            }
        }
        if sun.disc > 40.0 {
            pass.set_pipeline(&self.strand_pipe);
            pass.set_bind_group(1, &self.rich.loops, &[]);
            pass.set_bind_group(2, &self.extra_group, &[]);
            let eye = -now.middle;
            for g in &self.rich.groups {
                if g.seen(eye, sun.star.radius) {
                    let rows = (above::LOOP_POINTS as u32 - 1) * self.finish.finer + 1;
                    pass.draw(0..2 * rows, g.threads.clone());
                }
            }
        }
    }

    /// What stands before the star, over all samples.
    fn stand_before(&self, enc: &mut wgpu::CommandEncoder, sun: &Sun, before: &mut Before<'_>) {
        let f = self.frame.as_ref().expect("made");
        // The first pipe reads nothing that counts, but not what is drawn into.
        let (whole, other) = match self.finish.samples > 1 {
            true => (&f.sum, &f.one_group),
            false => (&f.one, &f.sum_group),
        };
        for (k, veil) in before.veils.iter().enumerate() {
            (before.draw)(enc, whole, &f.depth, k);
            self.lay_veil(enc, sun, (whole, other), veil);
        }
        (before.draw)(enc, whole, &f.depth, before.veils.len());
    }

    fn lay_veil(
        &self,
        enc: &mut wgpu::CommandEncoder,
        sun: &Sun,
        (whole, other): (&wgpu::TextureView, &wgpu::BindGroup),
        v: &Veil,
    ) {
        let f = self.frame.as_ref().expect("made");
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("veil"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: whole,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &f.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let (w, h) = f.size;
        let [x, y, wide, high] = v.rect;
        pass.set_scissor_rect(x, y, wide, high);
        // All that is drawn gets this depth, and is only seen before what is nearer.
        pass.set_viewport(0.0, 0.0, w as f32, h as f32, v.depth, v.depth);
        let much = |x: f64| wgpu::Color {
            r: x,
            g: x,
            b: x,
            a: x,
        };
        if v.lost > 0.0 {
            pass.set_pipeline(&self.veil_pipes[0]);
            pass.set_blend_constant(much(1.0 - v.lost));
            pass.set_bind_group(0, other, &[]);
            pass.draw(0..3, 0..1);
        }
        pass.set_pipeline(&self.veil_pipes[1]);
        pass.set_blend_constant(much(v.glow));
        pass.set_bind_group(0, sun.group(), &[]);
        pass.set_bind_group(2, &self.extra_group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Bright light spreads, and film turns it into colour.
    fn develop(&self, enc: &mut wgpu::CommandEncoder, pipes: &Pipes, to: &wgpu::TextureView) {
        let f = self.frame.as_ref().expect("made");
        let whole = match self.finish.samples > 1 {
            true => &f.sum_group,
            false => &f.one_group,
        };
        for (k, (view, _)) in f.copies.iter().enumerate() {
            let mut pass = paint_pass(enc, "less", &[view], None, true);
            pass.set_pipeline(&pipes.less_pipe);
            pass.set_bind_group(0, if k == 0 { whole } else { &f.copies[k - 1].1 }, &[]);
            pass.draw(0..3, 0..1);
        }
        for pair in f.copies.windows(2).rev() {
            let mut pass = paint_pass(enc, "wide", &[&pair[0].0], None, false);
            pass.set_pipeline(&self.wide_pipe);
            pass.set_bind_group(0, &pair[1].1, &[]);
            pass.draw(0..3, 0..1);
        }
        let mut pass = paint_pass(enc, "camera", &[to], None, true);
        pass.set_pipeline(&self.camera_pipe);
        pass.set_bind_group(0, whole, &[]);
        pass.set_bind_group(1, &f.wide_group, &[]);
        pass.set_bind_group(2, &self.camera_group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// The uniform `Extra` of the shaders.
    fn words(
        &self,
        sun: &Sun,
        now: &Moment,
        lives: &[Life],
        shift: [f64; 2],
        sample: u32,
    ) -> Vec<f32> {
        let (star, s) = (&sun.star, &self.shares);
        let f = self.frame.as_ref().expect("made");
        let four = |a: f64, b: f64, c: f64, d: f64| [a as f32, b as f32, c as f32, d as f32];
        let eye = -now.middle;
        let mut rows: Vec<[f32; 4]> = vec![
            [
                shift[0] as f32,
                shift[1] as f32,
                sample as f32,
                f.size.0 as f32 / f.gas_size.0 as f32,
            ],
            four(
                self.finish.least as f64,
                self.finish.steps as f64,
                LIGHTS as f64,
                // In a window the grain stands still when time does.
                self.drawn as f64,
            ),
            // From close by spicules are blades of their own.
            [
                s.jets * (1.0 - self.grass.share),
                s.clouds,
                s.corona,
                s.loops,
            ],
        ];
        let mut dazzled: f64 = 0.0;
        let mut own = vec![];
        for one in &self.bursts {
            match one.as_ref().map(|e| (e, now.minutes - e.began)) {
                Some((e, t)) => {
                    rows.extend(e.rows(star, t));
                    own.extend(e.lights(star, t));
                    // Only a flash that one can see.
                    let turned = e.at.dot(eye.normalize());
                    let edge = star.radius / eye.length();
                    // The camera hardly gives way to those that come by themselves: the Sun
                    // around them is not to go dark.
                    let gives = if e.listed.is_some() { 0.2 } else { 1.0 };
                    dazzled = dazzled.max(gives * e.dazzles(t) * ease(edge - 0.5, edge, turned));
                }
                None => rows.extend([[0.0; 4]; 7]),
            }
        }
        let glow = lights(&self.rich.glows, lives, &own, eye.as_vec3(), star);
        // As a camera that finds its light, and in the flash more of it spreads.
        let exposure = 0.68 / (1.0 + 0.42 * dazzled as f32) * s.exposure;
        let spread = (0.16 + 0.10 * dazzled as f32) * s.spread;
        rows.push([exposure, spread, 0.30, self.finish.grain]);
        rows.push([
            self.finish.finer as f32,
            self.finish.pieces as f32,
            0.0,
            rope::PIECES as f32,
        ]);
        for k in 0..LIGHTS {
            let l = glow.get(k).copied().unwrap_or_default();
            rows.push(l.truncate().extend(l.w * s.light).to_array());
        }
        debug_assert_eq!(rows.len() * 16, EXTRA);
        rows.into_flattened()
    }

    /// Paint all that a moment needs, in pieces that a slow card can take one
    /// after the other.
    pub fn paint_ahead(card: Card<'_>, pipes: &Pipes, sun: &mut Sun, now: &Moment) {
        let wait = || {
            let done = card.0.poll(wgpu::PollType::wait_indefinitely());
            done.expect("poll");
        };
        Self::paint_with(card, pipes, sun, now, &wait);
    }

    /// The same, with `rest` after each of them.
    pub fn paint_with(
        (device, queue): Card<'_>,
        pipes: &Pipes,
        sun: &mut Sun,
        now: &Moment,
        rest: &dyn Fn(),
    ) {
        (sun.map.exact, sun.grains.exact) = (true, true);
        loop {
            let seen = Seen {
                view: &now.view,
                middle: now.middle,
                turn: DQuat::IDENTITY,
                minutes: now.minutes,
                eye: now.eye,
                light: now.light,
                outshine: 1.0,
            };
            let mut enc = device.create_command_encoder(&Default::default());
            sun.prepare(device, queue, &mut enc, pipes, &seen);
            queue.submit([enc.finish()]);
            rest();
            if sun.painted == [0; 2] {
                sun.painted_in = [1.0; 2];
                sun.risen = 1.0;
                (sun.map.exact, sun.grains.exact) = (false, false);
                return;
            }
        }
    }
}

impl Rich {
    /// `rest` comes after every piece that the card gets. All at once was some 60 MB, and
    /// went with the window's next picture: that one took 36 to 52 ms.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipes: &Pipes,
        star: &Star,
        rest: &dyn Fn(),
    ) -> Self {
        let given = || {
            queue.submit([]);
            rest();
        };
        let mut above = Above::with(star, BUNDLES, EACH);
        let (glows, whose) = glows(&above, star.scale as f32);
        // The shader asks for the bundle, not for the group.
        let threads = above.threads.as_chunks_mut::<2>().0;
        for (thread, k) in threads.iter_mut().zip(&whose) {
            thread[1][2] = *k as f32;
        }
        let lives = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("what the loops do"),
            size: 32 * glows.len().max(1) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let rows = |label, rows: &[[f32; 4]]| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: 16 * rows.len().max(2) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            for (k, piece) in put(rows.as_flattened()).chunks(AT_ONCE).enumerate() {
                queue.write_buffer(&buffer, (k * AT_ONCE) as u64, piece);
                given();
            }
            buffer
        };
        let (points, threads) = (
            rows("strands", &above.points),
            rows("threads", &above.threads),
        );
        let loops = bind(
            device,
            &pipes.loop_layout,
            &[
                (0, points.as_entire_binding()),
                (1, threads.as_entire_binding()),
            ],
        );
        let near = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("where the clouds are"),
            size: wgpu::Extent3d {
                width: NEAR,
                height: NEAR,
                depth_or_array_layers: 6,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        for (face, texels) in cloud_map(star, &above).iter().enumerate() {
            let bytes: Vec<u8> = (texels.as_flattened().iter())
                .flat_map(|x| signed_half(*x).to_le_bytes())
                .collect();
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: face as u32,
                    },
                    ..near.as_image_copy()
                },
                &bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(8 * NEAR),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: NEAR,
                    height: NEAR,
                    depth_or_array_layers: 1,
                },
            );
            given();
        }
        Self {
            loops,
            lives,
            glows,
            groups: above.groups,
            clouds: near.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::Cube),
                ..Default::default()
            }),
        }
    }
}

fn signed_half(x: f32) -> u16 {
    half_float(x.abs() as f64) | if x < 0.0 { 0x8000 } else { 0 }
}

#[cfg(test)]
#[path = "sun/extreme_tests.rs"]
mod tests;
