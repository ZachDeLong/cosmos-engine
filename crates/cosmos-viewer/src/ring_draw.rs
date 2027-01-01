//! Saturn's ring on the graphics card (docs/FLIGHT.md section 3, ADR-059). The map
//! and the formulas are in `ring_map.rs`, the shader is
//! `shaders/cosmos-draw/src/saturn_ring.rs`.
//!
//! **What the ring is now** is said in one place, [`RingNow`]: today's, or a map that
//! particles have left. The picture, the wheel, the mist, the names and the words all
//! ask that.
//!
//! **Three textures.** How thick the ice is, by distance and by angle, with all its
//! smaller sizes; how it looks, by distance; and today's ring for each kilometre,
//! which takes over close by. [`RingDraw::become_now`] puts in another map. Then the
//! third is not used, as it is today's.
//!
//! **Its particles** come as counters, one for each pixel. [`Copies`] makes smaller and
//! smaller copies of them before the picture, and beside them of how many particles there
//! would be, had nobody touched the ring. The shader draws the measured ring where the two
//! agree, and the particles where they do not.
//!
//! The ring is drawn after Saturn and after everything that one sees through it
//! (`flight_draw::pieces`). It knows by itself where Saturn stands before it.

use super::HDR_FORMAT;
use super::flight::{Thing, View};
use super::planet_draw::Face;
use super::ring_map::{self, FROM, Ice, MEASURED, TO, Today, WIDE};
use cosmos_gpu::render::{DRAW_SPV, rust_shader};
use cosmos_reference::planets::{UNIT_KM, World};
use cosmos_reference::turning::radii_km;
use glam::DVec3;
use std::sync::Arc;

/// Today's ring as it is carried in the program.
pub const FILE: &[u8] = include_bytes!("../assets/saturn-ring.bin");

const WORDS: usize = 108;
/// What the shader reads: `Ring` there.
pub type Band = [f32; WORDS];

/// Most moons of the player's own that the shader knows.
const MOONS: usize = 8;

/// How the ring is drawn from its own particles: `Grains` in the shader.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grains {
    /// How much of the ring is drawn from them: 0 is the map alone, 1 they alone.
    pub real: f32,
    /// Square kilometres of the ring's plane that a particle hides, and the units
    /// that the counters give it.
    pub hides_km2: f64,
    pub units: u32,
    /// How much of the grain shows, 0 to 1.
    pub grain: f32,
    /// The counters have the colours of velocities.
    pub radial: bool,
    /// Pixels of the counters' image.
    pub size: (u32, u32),
    /// Colour of those that passed close to a moon, if they are told apart.
    pub mark: Option<[f32; 3]>,
    pub brightness: f32,
    /// How much the ring still has the fine structure it was measured with, 0 to 1.
    pub as_measured: f32,
}

impl Grains {
    fn words(&self) -> [f32; 16] {
        let km = radius();
        let each = self.hides_km2 / (km * km) / self.units as f64;
        let [r, g, b] = self.mark.unwrap_or([0.0; 3]);
        let on = |x: bool| if x { 1.0 } else { 0.0 };
        [
            self.real,
            each as f32,
            self.grain,
            on(self.radial),
            self.size.0 as f32,
            self.size.1 as f32,
            self.units as f32,
            0.0,
            r,
            g,
            b,
            on(self.mark.is_some()),
            self.brightness,
            self.as_measured,
            0.0,
            0.0,
        ]
    }
}

/// Kilometres in a row of the fine map, and its rows.
const ROW: usize = WIDE as usize - 2;
const ROWS: usize = ((MEASURED.1 - MEASURED.0) as usize).div_ceil(ROW);
/// Half as thick as the ring looks from the side, in kilometres: its waves and
/// its tilted parts, not its pieces, which lie within some ten metres.
const HALF: f64 = 0.3;
/// Dust between the pieces, as a share of the ice, by eye. It only shows against
/// the light, and the F ring is mostly dust.
const DUST: f32 = 0.06;
const F_RING: f64 = 139_500.0;
/// The inner edge of the C ring, in kilometres.
const C_RING: f64 = 74_700.0;
/// Lengths of our own grooves in kilometres, and how deep they are.
const GROOVES: [(f64, f32); 6] = [
    (2.4, 0.45),
    (0.9, 0.45),
    (0.33, 0.4),
    (0.12, 0.35),
    (0.045, 0.3),
    (0.016, 0.3),
];

/// Saturn's radius at the equator, in kilometres: the ring's unit of length.
fn radius() -> f64 {
    radii_km(World::Saturn).0
}

/// The ring's own axes along the ecliptic: to where it rises through the
/// ecliptic, a quarter turn on, and Saturn's north. They do not turn with Saturn.
pub fn axes(face: &Face) -> [DVec3; 3] {
    let north = face.axes[2];
    let x = DVec3::Z.cross(north).normalize_or(DVec3::X);
    [x, north.cross(x), north]
}

/// How bright a picture of Saturn and its ring is taken: as they are while one
/// sees the day side, and longer on the way round to the night side, as a camera
/// there would. `eye` and `sun`: the ways from Saturn.
pub fn exposure(eye: DVec3, sun: DVec3) -> f64 {
    let angle = eye.angle_between(sun).to_degrees();
    let x = ((angle - 95.0) / 60.0).clamp(0.0, 1.0);
    1.0 + 7.0 * x * x * (3.0 - 2.0 * x)
}

/// The outer edge of the A ring, in kilometres.
pub const OUTER: f64 = 136_775.0;

/// Is a camera so high over the ring's plane on the side in the Sun?
pub fn sunny(saturn: &Thing, high: f64) -> bool {
    let north = saturn.face.map_or(DVec3::Z, |f| f.axes[2]);
    -saturn.r.dot(north) * high > 0.0
}

/// The ring as it is now: today's, or one that particles have left. A copy is the
/// same ring and costs nothing.
#[derive(Clone, Default)]
pub struct RingNow(Option<Arc<Filled>>);

/// A map that particles have filled, and all its sizes as the card has them.
struct Filled {
    ice: Ice,
    sizes: Vec<(u32, u32, Vec<u16>)>,
}

impl RingNow {
    /// The ring that this map is of. For a large one that takes some 50 ms: make it on
    /// another thread than the window's.
    pub fn filled(ice: Ice) -> Self {
        let sizes = sizes(&ice);
        Self(Some(Arc::new(Filled { ice, sizes })))
    }

    pub fn is_today(&self) -> bool {
        self.0.is_none()
    }

    fn same(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        }
    }

    /// What of `words` depends on which map is bound.
    fn fit(&self, words: &mut Band) {
        words[25] = (self.map_to() / radius()) as f32;
        // Only today's has a fine map besides, and one without angles.
        let today = self.is_today();
        words[29] = if today { 1.0 } else { 0.0 };
        words[40] = if today { WIDE as f32 } else { 0.0 };
    }

    /// Where the map ends that is looked up, in kilometres.
    pub fn map_to(&self) -> f64 {
        self.0.as_ref().map_or(TO, |f| f.ice.to)
    }

    /// How far out there may be ice, in kilometres.
    pub fn reach(&self) -> f64 {
        self.0.as_ref().map_or(MEASURED.1, |f| f.ice.to)
    }

    /// Kilometres in a place of its map, outwards.
    pub fn step(&self) -> f64 {
        self.0.as_ref().map_or(1.0, |f| f.ice.step())
    }

    /// How thick the ice is at `p`, kilometres from Saturn along the ring's own axes.
    pub fn thick(&self, p: DVec3) -> f64 {
        let km = p.x.hypot(p.y);
        match &self.0 {
            None => today().ice_at(km),
            Some(f) => f.ice.at(km, p.y.atan2(p.x)),
        }
    }
}

/// The ring as it was measured.
pub fn today() -> &'static Today {
    static TODAY: std::sync::OnceLock<Today> = std::sync::OnceLock::new();
    TODAY.get_or_init(|| Today::decode(FILE).expect("the ring in the program"))
}

/// Ice that no particle stands for: that of the thin F ring, which stays painted.
pub fn left_to_paint(km: f64) -> f64 {
    if km < F_RING {
        return 0.0;
    }
    today().ice_at(km)
}

/// `v` along the ring's own axes, in kilometres instead of units.
fn along(axes: &[DVec3; 3], v: DVec3) -> DVec3 {
    DVec3::from(axes.map(|a| a.dot(v))) * UNIT_KM
}

/// Where the straight way from `eye` to `to` goes through the ring's plane, along the
/// ring's own axes in kilometres. `None`: it does not. Places from Saturn, in units.
fn crosses(axes: &[DVec3; 3], eye: DVec3, to: DVec3) -> Option<DVec3> {
    let (a, b) = (axes[2].dot(eye), axes[2].dot(to));
    if a * b >= 0.0 {
        return None;
    }
    Some(along(axes, eye + (to - eye) * (a / (a - b))))
}

pub fn has_ring(t: &Thing) -> bool {
    t.face.is_some_and(|f| f.world == World::Saturn)
}

/// Where the line of sight `ray` from `eye` meets the ice, from Saturn. `None`: it
/// does not, or Saturn is before it.
pub fn under(ring: &RingNow, saturn: &Thing, eye: DVec3, ray: DVec3) -> Option<DVec3> {
    let face = saturn.face.as_ref().filter(|_| has_ring(saturn))?;
    let from = eye - saturn.r;
    let axes = axes(face);
    let far = -axes[2].dot(from) / axes[2].dot(ray);
    let at = from + ray * far;
    if !(far > 0.0 && far.is_finite()) || ring.thick(along(&axes, at)) < 0.01 {
        return None;
    }
    // As if Saturn were round: for the hand that is enough.
    let near = -from.dot(ray) / ray.length_squared();
    let miss = (from + ray * near).length();
    let covered = miss < saturn.radius && near > 0.0 && far > near;
    (!covered).then_some(at)
}

/// Is `r` seen through the ring from `eye`? Both from the Sun.
pub fn before(ring: &RingNow, saturn: &Thing, eye: DVec3, r: DVec3) -> bool {
    let Some(face) = &saturn.face else {
        return false;
    };
    let at = crosses(&axes(face), eye - saturn.r, r - saturn.r);
    at.is_some_and(|p| p.length() < ring.reach())
}

/// How much of the light of something at `r` comes through the ring to `eye`.
pub fn comes_through(ring: &RingNow, saturn: &Thing, eye: DVec3, r: DVec3) -> f64 {
    let Some(face) = saturn.face.as_ref().filter(|_| has_ring(saturn)) else {
        return 1.0;
    };
    let axes = axes(face);
    let mu = axes[2].dot((r - eye).normalize_or(DVec3::Z)).abs();
    let at = crosses(&axes, eye - saturn.r, r - saturn.r);
    at.map_or(1.0, |p| ring_map::through(ring.thick(p), mu))
}

/// Where a camera at `eye` is, from Saturn along the ring's own axes, in kilometres:
/// z is how high it is over the ring's plane, below zero under it.
pub fn stands(saturn: &Thing, eye: DVec3) -> Option<DVec3> {
    Some(along(&axes(saturn.face.as_ref()?), eye - saturn.r))
}

/// How far that is from Saturn along the plane, and how high over it.
#[cfg(test)]
pub fn over(saturn: &Thing, eye: DVec3) -> Option<(f64, f64)> {
    stands(saturn, eye).map(|p| (p.x.hypot(p.y), p.z))
}

/// Everything that depends on where the camera is. `mist`: how much of the ring one
/// is flying through hides, 0 to 1. `moons`: the player's own, which lie in the ring.
/// `thrown`: its particles are drawn, and those that a moon threw out may be anywhere in
/// the picture. `None`: nothing of the ring is in view.
pub fn band(
    ring: &RingNow,
    view: &View,
    saturn: &Thing,
    sun: DVec3,
    mist: f64,
    moons: &[Thing],
    thrown: bool,
) -> Option<Band> {
    let face = saturn.face.as_ref().filter(|_| has_ring(saturn))?;
    let axes = axes(face);
    let own = |v: DVec3| axes.map(|a| a.dot(v));
    let km = radius();
    let unit = UNIT_KM / km;
    let from = view.eye - saturn.r;
    let (eye, sun) = (own(from * unit), own(sun.normalize_or(DVec3::Z)));
    let quad = match thrown {
        true => ALL,
        false => quad(view, saturn, &axes, ring.reach())?,
    };
    let along = eye[0].hypot(eye[1]);
    // The ice around one is in the light and in the shade by halves.
    let dark = 0.3 * exposure(from, -saturn.r);
    let bright = 1.75 * exposure(from, -saturn.r);
    let four = |[a, b, c]: [f64; 3], w: f64| [a, b, c, w].map(|x| x as f32);
    let (wide, high) = radii_km(World::Saturn);
    let mut out = vec![
        quad.map(|x| x as f32),
        four(axes[0].to_array(), high / wide),
        four(axes[1].to_array(), 0.0),
        four(axes[2].to_array(), km),
        four(eye, along),
        four(sun, 695_700.0 / (saturn.r.length() * UNIT_KM)),
        [FROM, TO, MEASURED.0, MEASURED.1].map(|x| (x / km) as f32),
        [bright as f32, 1.0, ROW as f32, ROWS as f32],
        [(HALF / km) as f32, 1.0, DUST, (F_RING / km) as f32],
        four([1.1 * dark * mist, dark * mist, 0.85 * dark * mist], mist),
        [
            WIDE as f32,
            WIDE as f32,
            moons.len().min(MOONS) as f32,
            (TO / km) as f32,
        ],
    ];
    out.extend(GROOVES.map(|(long, deep)| {
        let at = along * km / long;
        [at.floor() as f32, at.fract() as f32, long as f32, deep]
    }));
    let moon = |m: &Thing| four(own((m.r - view.eye) * unit), m.radius * unit);
    out.extend(moons.iter().take(MOONS).map(moon));
    let mut words = [0.0; WORDS];
    words[..4 * out.len()].copy_from_slice(out.as_flattened());
    let camera = [(view.right, view.tan[0]), (view.up, view.tan[1])];
    let camera = camera.map(|(v, tan)| four(own(v), tan));
    words[WORDS - 8..].copy_from_slice(camera.as_flattened());
    ring.fit(&mut words);
    Some(words)
}

/// All of the image.
const ALL: [f64; 4] = [-1.0, -1.0, 1.0, 1.0];

/// The square on the image that the ring is in, from -1 to 1. `reach`: how far out
/// it goes, in kilometres.
fn quad(view: &View, saturn: &Thing, axes: &[DVec3; 3], reach: f64) -> Option<[f64; 4]> {
    let reach = reach / UNIT_KM;
    let from = view.eye - saturn.r;
    if (reach / from.length()) / view.pixel() < 0.8 {
        return None;
    }
    let (along, high) = (
        from.dot(axes[0]).hypot(from.dot(axes[1])),
        from.dot(axes[2]),
    );
    if along < 1.1 * reach && high.abs() < 0.3 * reach {
        return Some(ALL);
    }
    let mut out = [f64::INFINITY, f64::INFINITY, -f64::INFINITY, -f64::INFINITY];
    let mut ahead = 0;
    const N: usize = 96;
    for k in 0..N {
        let (s, c) = (k as f64 / N as f64 * std::f64::consts::TAU).sin_cos();
        // A little farther out, as between two of these the ring bulges.
        let r = saturn.r + (axes[0] * c + axes[1] * s) * (reach * 1.002);
        let at = view.seen(r);
        if at.z <= 1e-4 * reach {
            continue;
        }
        ahead += 1;
        let (x, y) = (at.x / (at.z * view.tan[0]), at.y / (at.z * view.tan[1]));
        out = [out[0].min(x), out[1].min(y), out[2].max(x), out[3].max(y)];
    }
    if ahead == 0 {
        return None;
    }
    if ahead < N {
        return Some(ALL);
    }
    let pad = [2.5 / view.size[0] * 2.0, 2.5 / view.size[1] * 2.0];
    let out = [
        out[0] - pad[0],
        out[1] - pad[1],
        out[2] + pad[0],
        out[3] + pad[1],
    ];
    let gone = out[0] > 1.0 || out[1] > 1.0 || out[2] < -1.0 || out[3] < -1.0;
    (!gone).then(|| out.map(|x| x.clamp(-1.0, 1.0)))
}

// ------------------------------------------------------------------ on the card

/// A number of 16 bits, as the card's textures have them.
fn half(x: f32) -> u16 {
    let x = x.clamp(-65_504.0, 65_504.0);
    let bits = x.abs().to_bits();
    let sign = if x < 0.0 { 0x8000 } else { 0 };
    let power = (bits >> 23) as i32 - 127 + 15;
    let part = bits & 0x7F_FFFF;
    let size = match power {
        ..=-11 => 0,
        // So small that they have fewer digits.
        -10..=0 => ((part | 0x80_0000) + (1 << (13 - power))) >> (14 - power),
        _ => (((power as u32) << 23 | part) + (1 << 12)) >> 13,
    };
    sign | size.min(0x7BFF) as u16
}

fn texture(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    (wide, high, sizes): (u32, u32, u32),
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("the ring's map"),
        size: wgpu::Extent3d {
            width: wide,
            height: high,
            depth_or_array_layers: 1,
        },
        mip_level_count: sizes,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn put(queue: &wgpu::Queue, to: &wgpu::Texture, size: u32, words: impl Iterator<Item = f32>) {
    let data: Vec<u8> = words.flat_map(|x| half(x).to_le_bytes()).collect();
    put_rows(queue, to, size, 0, (to.height() >> size).max(1), &data);
}

/// Hand `rows` rows of one size over, the first of which is `from`.
fn put_rows(queue: &wgpu::Queue, to: &wgpu::Texture, size: u32, from: u32, rows: u32, data: &[u8]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: to,
            mip_level: size,
            origin: wgpu::Origin3d {
                x: 0,
                y: from,
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        },
        data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(data.len() as u32 / rows),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width: (to.width() >> size).max(1),
            height: rows,
            depth_or_array_layers: 1,
        },
    );
}

/// The map in all its sizes: distances, angles, and the words.
fn sizes(ice: &Ice) -> Vec<(u32, u32, Vec<u16>)> {
    let words = |i: &Ice| i.tau.iter().map(|x| half(*x)).collect();
    let mut all = vec![(ice.wide, ice.round, words(ice))];
    let mut next = ice.smaller();
    while let Some(one) = next {
        all.push((one.wide, one.round, words(&one)));
        next = one.smaller();
    }
    all
}

fn ice_texture(device: &wgpu::Device, (wide, round): (u32, u32)) -> wgpu::Texture {
    let sizes = wide.max(round).ilog2() + 1;
    texture(device, wgpu::TextureFormat::R16Float, (wide, round, sizes))
}

/// A map on its way to the card, some rows a frame.
struct Coming {
    now: RingNow,
    texture: wgpu::Texture,
    /// The next row, and of which size.
    size: usize,
    row: u32,
}

impl Coming {
    fn new(device: &wgpu::Device, now: &RingNow) -> Option<Self> {
        let ice = &now.0.as_ref()?.ice;
        Some(Self {
            now: now.clone(),
            texture: ice_texture(device, (ice.wide, ice.round)),
            size: 0,
            row: 0,
        })
    }

    /// Hand over what fits into `room` bytes. True: that was all of it.
    fn go_on(&mut self, queue: &wgpu::Queue, room: &mut usize) -> bool {
        let filled = self.now.0.as_ref().expect("a map that was filled");
        while let Some((wide, round, words)) = filled.sizes.get(self.size) {
            let wide = *wide as usize;
            let rows = (*room / (2 * wide)).min((*round - self.row) as usize);
            if rows == 0 {
                return false;
            }
            let from = self.row as usize * wide;
            let bytes = words[from..from + rows * wide]
                .iter()
                .flat_map(|w| w.to_le_bytes());
            let data: Vec<u8> = bytes.collect();
            put_rows(
                queue,
                &self.texture,
                self.size as u32,
                self.row,
                rows as u32,
                &data,
            );
            *room -= data.len();
            self.row += rows as u32;
            if self.row == *round {
                (self.size, self.row) = (self.size + 1, 0);
            }
        }
        true
    }
}

/// The ring's colour stronger than Hubble measured it, by eye: beside the dark of
/// space and Saturn's gold the true one, a very pale cream, is taken for grey.
pub fn stronger(c: [f64; 3]) -> [f64; 3] {
    const MORE: f64 = 1.7;
    let light = |c: [f64; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let much = c.map(|x| x.powf(MORE));
    let by = light(c) / light(much);
    much.map(|x| x * by)
}

/// How the ice looks: colour times brightness, and what gets through besides, for
/// each place of a map as wide as [`WIDE`]. `gaps`: also where nothing was seen, so that ice
/// that is thrown there looks as the nearest does.
fn looks(ring: &Today, gaps: bool) -> Vec<[f32; 4]> {
    let inside = |km: f64| match km {
        km if !gaps => km.clamp(MEASURED.0, MEASURED.1 - 1.0),
        km if km < C_RING => C_RING,
        km if km > OUTER - 20.0 && km < F_RING => OUTER - 20.0,
        km if km > MEASURED.1 - 100.0 => OUTER - 20.0,
        km => km,
    };
    let one = |k: usize| {
        let km = Ice::middle(k, WIDE);
        let mean = |of: &dyn Fn(f64) -> f64| {
            let some = [-4.5, -1.5, 1.5, 4.5].map(|d| of(inside(km + d)));
            0.25 * some.iter().sum::<f64>()
        };
        let bright = mean(&|r| ring.bright_at(r));
        let more = mean(&|r| ring.more_at(r));
        let [r, g, b] = stronger(ring.colour_at(km)).map(|c| (c * bright) as f32);
        [r, g, b, more as f32]
    };
    (0..WIDE as usize).map(one).collect()
}

/// The same for all sizes of the map. Only particles need a colour where today's ring has
/// no ice, and they are not seen from so far that a place is longer than 1,500 km. In
/// smaller sizes a bright colour beside the ring would make it shimmer.
fn all_looks(ring: &Today) -> Vec<Vec<[f32; 4]>> {
    /// The last size with colours in the gaps.
    const PARTICLES: usize = 7;
    let mut looks = [looks(ring, true), looks(ring, false)];
    let sizes = WIDE.ilog2() as usize + 1;
    let one = |size: usize| {
        let this = looks[(size > PARTICLES) as usize].clone();
        for all in &mut looks {
            let pairs = all.as_chunks::<2>().0.iter();
            *all = pairs
                .map(|[a, b]| std::array::from_fn(|k| 0.5 * (a[k] + b[k])))
                .collect();
        }
        this
    };
    (0..sizes).map(one).collect()
}

/// How much of its thickness is left to the ice in each place of today's map, in all its
/// sizes, because it lies in ringlets finer than that: what [`Ice::today`] and
/// [`Ice::smaller`] leave of the plain mean. And how thick the F ring is there, which in a
/// map of particles lies among what a moon has thrown out.
fn lumps(ring: &Today, map: &Ice) -> Vec<Vec<[f32; 2]>> {
    let step = (TO - FROM) / map.wide as f64;
    let mean = |k: usize| {
        let km = |i: usize| FROM + (k as f64 + (i as f64 + 0.5) / 12.0) * step;
        // No thicker than particles are laid.
        let ice = |i: usize| ring.ice_at(km(i)).min(cosmos_core::saturn::THICKEST);
        (0..12).map(ice).sum::<f64>() as f32 / 12.0
    };
    let half = |m: &[f32]| -> Vec<f32> {
        let one = |m: &[f32]| m.iter().sum::<f32>() / m.len() as f32;
        m.chunks(2).map(one).collect()
    };
    let mut means: Vec<f32> = (0..map.wide as usize).map(mean).collect();
    let mut dusty: Vec<f32> = (0..map.wide as usize)
        .map(|k| ring_map::mean_over(Ice::middle(k, map.wide), step, &left_to_paint) as f32)
        .collect();
    let mut next = Some(map.clone());
    let mut all = vec![];
    while let Some(ice) = next {
        let left = |(t, m): (&f32, &f32)| if *m > 1e-4 { (t / m).min(1.0) } else { 1.0 };
        let left = ice.tau.iter().zip(&means).map(left);
        all.push(left.zip(&dusty).map(|(l, f)| [l, *f]).collect());
        (means, dusty) = (half(&means), half(&dusty));
        next = ice.smaller();
    }
    all
}

/// The ring's shader. A test may bring another build of it, to compare the two.
pub fn shader() -> std::borrow::Cow<'static, [u8]> {
    #[cfg(test)]
    if let Some(path) = std::env::var_os("COSMOS_RING_SPV") {
        return std::fs::read(path).expect("a shader").into();
    }
    DRAW_SPV.into()
}

/// Smaller and smaller copies of the particles' counters.
struct Copies {
    first: wgpu::RenderPipeline,
    next: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    /// For counters of this many pixels.
    of: (u32, u32),
    all: wgpu::Texture,
}

impl Copies {
    /// From two pixels to 128.
    const SIZES: u32 = 7;
    const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

    fn new(device: &wgpu::Device, module: &wgpu::ShaderModule) -> Self {
        let pipe = |fs: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: None,
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("tone_vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(Self::FORMAT.into())],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            first: pipe("counts_first_fs"),
            next: pipe("counts_next_fs"),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("the particles' counters"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            of: (0, 0),
            all: Self::texture(device, (1, 1)),
        }
    }

    fn texture(device: &wgpu::Device, (wide, high): (u32, u32)) -> wgpu::Texture {
        let half = (wide.div_ceil(2), high.div_ceil(2));
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("the particles' counters"),
            size: wgpu::Extent3d {
                width: half.0,
                height: half.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: Self::SIZES.min(half.0.max(half.1).ilog2() + 1),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Self::FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
    }

    /// Of the counters in `image`, which are `size` pixels. They have to be on their way to
    /// the card already.
    fn make(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        [ring, grains]: [&wgpu::Buffer; 2],
        size: (u32, u32),
        image: wgpu::BufferBinding<'_>,
        (maps, sampler): ([&wgpu::Texture; 2], &wgpu::Sampler),
    ) {
        if self.of != size {
            (self.of, self.all) = (size, Self::texture(device, size));
        }
        let view = |k: u32| {
            self.all.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: k,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut image = Some(image);
        let maps = maps.map(|m| m.create_view(&Default::default()));
        for k in 0..self.all.mip_level_count() {
            let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
            let last = (k > 0).then(|| view(k - 1));
            let (pipe, entries) = match &last {
                None => {
                    let image = image.take().expect("only once");
                    let entries = vec![
                        entry(0, ring.as_entire_binding()),
                        entry(1, grains.as_entire_binding()),
                        entry(2, wgpu::BindingResource::Buffer(image)),
                        entry(3, wgpu::BindingResource::Sampler(sampler)),
                        entry(4, wgpu::BindingResource::TextureView(&maps[0])),
                        entry(5, wgpu::BindingResource::TextureView(&maps[1])),
                    ];
                    (&self.first, entries)
                }
                Some(last) => {
                    let entries = vec![
                        entry(0, wgpu::BindingResource::TextureView(last)),
                        entry(1, wgpu::BindingResource::Sampler(&self.sampler)),
                    ];
                    (&self.next, entries)
                }
            };
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("the particles' counters"),
                layout: &pipe.get_bind_group_layout(0),
                entries: &entries,
            });
            let to = view(k);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("the particles' counters"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &to,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
    }
}

pub struct RingDraw {
    copies: Copies,
    pipe: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    bind: wgpu::BindGroup,
    /// The same with the particles' counters of this picture.
    with_grains: Option<wgpu::BindGroup>,
    words: wgpu::Buffer,
    grains: wgpu::Buffer,
    /// In place of counters where there are none.
    no_image: wgpu::Buffer,
    pub sampler: wgpu::Sampler,
    /// The ring that `ice` is of.
    now: RingNow,
    coming: Option<Coming>,
    ice: wgpu::Texture,
    today: wgpu::Texture,
    dye: wgpu::Texture,
    fine: wgpu::Texture,
    lumps: wgpu::Texture,
    shows: bool,
    /// It has not been drawn yet. The first picture draws it without size, so that
    /// the card gets to know the program before anybody flies there.
    fresh: bool,
}

impl RingDraw {
    /// `camera`: what all planets are drawn with, see `planet_draw`. Their shader is not
    /// needed: the ring has its own.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _planets: &wgpu::ShaderModule,
        camera: &wgpu::Buffer,
    ) -> Self {
        let module = &rust_shader(device, "the ring (rust-gpu)", &shader());
        let ring = Today::decode(FILE).expect("the ring in the program");
        let map = Ice::today(&ring);
        let ice = ice_texture(device, (map.wide, map.round));
        for (k, (_, round, words)) in sizes(&map).iter().enumerate() {
            let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
            put_rows(queue, &ice, k as u32, 0, *round, &bytes);
        }
        let sizes = WIDE.ilog2() + 1;
        let many = wgpu::TextureFormat::Rgba16Float;
        let dye = texture(device, many, (WIDE, 1, sizes));
        let all = all_looks(&ring);
        for (size, one) in all.iter().enumerate() {
            put(queue, &dye, size as u32, one.iter().flatten().copied());
        }
        let looks = &all[0];
        let fine = texture(device, many, (ROW as u32 + 2, ROWS as u32, 1));
        // Beside what the coarse map has there.
        let step = (TO - FROM) / WIDE as f64;
        let coarse = |km: f64| {
            let x = (km - FROM) / step - 0.5;
            let (k, t) = (x.floor() as usize, x.fract());
            let [_, g, _] = stronger(ring.colour_at(km));
            (looks[k][1] as f64 * (1.0 - t) + looks[k + 1][1] as f64 * t) / g
        };
        let one = |k: usize| {
            let km = MEASURED.0 + (k / (ROW + 2) * ROW + k % (ROW + 2)) as f64;
            let by = ring.bright_at(km) / coarse(km).max(1e-3);
            let by = if km < MEASURED.1 - 1.0 { by } else { 1.0 };
            [ring.ice_at(km), by.min(4.0), ring.more_at(km), 0.0].map(|x| x as f32)
        };
        put(queue, &fine, 0, (0..(ROW + 2) * ROWS).flat_map(one));
        let few = texture(device, wgpu::TextureFormat::Rg16Float, (WIDE, 1, sizes));
        for (k, one) in lumps(&ring, &map).iter().enumerate() {
            put(queue, &few, k as u32, one.iter().flatten().copied());
        }

        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        };
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let map_kind = Self::map();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("the ring"),
            entries: &[
                entry(0, uniform),
                entry(1, uniform),
                entry(2, Self::sampling()),
                entry(3, map_kind),
                entry(4, map_kind),
                entry(5, map_kind),
                entry(6, uniform),
                entry(
                    7,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(8, map_kind),
                entry(9, map_kind),
                entry(10, Self::sampling()),
                entry(11, map_kind),
            ],
        });
        let whole = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("the ring"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("the ring"),
            layout: Some(&whole),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("saturn_ring_vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("saturn_ring_fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: super::DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let buffer = |size: usize, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("the ring"),
                size: size as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let words = buffer(WORDS * 4, wgpu::BufferUsages::UNIFORM);
        // Zeros: the map alone.
        let grains = buffer(64, wgpu::BufferUsages::UNIFORM);
        let no_image = buffer(16, wgpu::BufferUsages::STORAGE);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("the ring's map"),
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            // In a map with angles a place is some seven times as long as wide.
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let copies = Copies::new(device, module);
        let bind = bind(
            device,
            &layout,
            [&words, camera, &grains],
            [&sampler, &copies.sampler],
            [&ice, &dye, &fine, &few, &copies.all, &ice],
            no_image.as_entire_buffer_binding(),
        );
        Self {
            copies,
            pipe,
            layout,
            bind,
            with_grains: None,
            words,
            grains,
            no_image,
            sampler,
            now: RingNow::default(),
            coming: None,
            today: ice.clone(),
            ice,
            dye,
            fine,
            lumps: few,
            shows: false,
            fresh: true,
        }
    }

    /// What a map is bound as, here and for the planets, on which its shadow falls.
    pub fn map() -> wgpu::BindingType {
        wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        }
    }

    pub fn sampling() -> wgpu::BindingType {
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)
    }

    pub fn ice(&self) -> wgpu::TextureView {
        self.ice.create_view(&Default::default())
    }

    /// Where the map ends that is bound now, in kilometres.
    pub fn map_to(&self) -> f64 {
        self.now.map_to()
    }

    /// Whether the picture has this ring already.
    pub fn is(&self, now: &RingNow) -> bool {
        self.now.same(now)
    }

    /// Take over what the ring is `now`, with at most `room` bytes in this frame: a map
    /// of 2,048 by 2,048 has 11 MB, and until it is there the old one is drawn. True: it
    /// is another one than before, and who has bound the old map has to bind it anew.
    pub fn become_now(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: &wgpu::Buffer,
        now: &RingNow,
        room: &mut usize,
    ) -> bool {
        if self.now.same(now) {
            self.coming = None;
            return false;
        }
        if self.coming.as_ref().is_none_or(|c| !c.now.same(now)) {
            self.coming = Coming::new(device, now);
        }
        if let Some(c) = &mut self.coming
            && !c.go_on(queue, room)
        {
            return false;
        }
        self.now = now.clone();
        self.ice = match self.coming.take() {
            Some(c) => c.texture,
            None => self.today.clone(),
        };
        self.bind = self.bound(device, camera, self.no_image.as_entire_buffer_binding());
        true
    }

    fn bound(
        &self,
        device: &wgpu::Device,
        camera: &wgpu::Buffer,
        image: wgpu::BufferBinding<'_>,
    ) -> wgpu::BindGroup {
        bind(
            device,
            &self.layout,
            [&self.words, camera, &self.grains],
            [&self.sampler, &self.copies.sampler],
            [
                &self.ice,
                &self.dye,
                &self.fine,
                &self.lumps,
                &self.copies.all,
                &self.today,
            ],
            image,
        )
    }

    /// For the next picture. `None`: the ring is not in it. `grains`: its own particles
    /// and the counters they are in, two planes of `u32` as large as the picture.
    pub fn set(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: &wgpu::Buffer,
        band: Option<&Band>,
        grains: Option<(Grains, wgpu::BufferBinding<'_>)>,
    ) {
        self.shows = band.is_some() || self.fresh;
        if !self.shows {
            return;
        }
        self.fresh = false;
        let bytes = |w: &[f32]| w.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        let mut words = band.copied().unwrap_or([0.0; WORDS]);
        if band.is_some() {
            // A new map may still be on its way.
            self.now.fit(&mut words);
        }
        queue.write_buffer(&self.words, 0, &bytes(&words));
        let made = grains.as_ref().map_or([0.0; 16], |g| g.0.words());
        queue.write_buffer(&self.grains, 0, &bytes(&made));
        self.with_grains = grains.map(|(g, image)| {
            let about = [&self.words, &self.grains];
            let maps = ([&self.today, &self.lumps], &self.sampler);
            let from = image.clone();
            self.copies.make(device, queue, about, g.size, from, maps);
            self.bound(device, camera, image)
        });
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        if self.shows {
            pass.set_pipeline(&self.pipe);
            let bind = self.with_grains.as_ref().unwrap_or(&self.bind);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..6, 0..1);
        }
    }
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    [words, camera, grains]: [&wgpu::Buffer; 3],
    [sampler, clear]: [&wgpu::Sampler; 2],
    maps: [&wgpu::Texture; 6],
    image: wgpu::BufferBinding<'_>,
) -> wgpu::BindGroup {
    let views = maps.map(|m| m.create_view(&Default::default()));
    let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("the ring"),
        layout,
        entries: &[
            entry(0, words.as_entire_binding()),
            entry(1, camera.as_entire_binding()),
            entry(2, wgpu::BindingResource::Sampler(sampler)),
            entry(3, wgpu::BindingResource::TextureView(&views[0])),
            entry(4, wgpu::BindingResource::TextureView(&views[1])),
            entry(5, wgpu::BindingResource::TextureView(&views[2])),
            entry(6, grains.as_entire_binding()),
            entry(7, wgpu::BindingResource::Buffer(image)),
            entry(8, wgpu::BindingResource::TextureView(&views[3])),
            entry(9, wgpu::BindingResource::TextureView(&views[4])),
            entry(10, wgpu::BindingResource::Sampler(clear)),
            entry(11, wgpu::BindingResource::TextureView(&views[5])),
        ],
    })
}

#[cfg(test)]
#[path = "ring_draw/tests.rs"]
mod tests;
