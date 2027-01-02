//! The picture of the crash, host side. What each shader does is said in
//! `shaders/cosmos-crash`.

use crate::crash::Heap;
use crate::stuff::{Made, Stuff};
use crate::world::Recipe;
use cosmos_gas::card::Card;
use cosmos_gas::double::rock::{DENSE, OLIVINE};
use cosmos_gas::draw::{colours, hot, stars};
use cosmos_gas::gas::{Gas, TICKS};
use cosmos_gas::sun::{Depth, Pipes, Screen, Spread};
use glam::{DMat3, DQuat, DVec3, UVec4, Vec2, Vec3, Vec4};

/// The compiled shaders of `shaders/cosmos-crash`.
pub const CRASH_SPV: &[u8] = include_bytes!("../shaders/cosmos_crash.spv");

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const NEAR: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
const FINE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
/// Pixels of the picture from the Sun, along each side.
const SHADE: u32 = 1024;
/// Cells along a side of the map in `fell.rs`.
const FELL: u32 = 48;
/// Of the small picture in which the pieces of each body are added up.
const SUMS: (u32, u32) = (2, 5);
/// Bytes of what the shaders keep for each piece while they draw (`pieces::Seen`).
const SEEN: u64 = 80;

/// Where the eye is and where it looks. Lengths in radii of the Earth.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    /// What it looks at, and how far it is from that.
    pub to: DVec3,
    pub far: f64,
    /// Degrees around the z axis, and above the plane of the crash.
    pub round: f64,
    pub above: f64,
    /// Where in the picture that is: degrees to the right and up.
    pub aside: (f64, f64),
    /// The field of view, up, in degrees.
    pub open: f64,
    /// The picture is turned by so many degrees.
    pub tilt: f64,
    /// Seen from here instead; `to` and `far` still say what is looked at.
    pub exact: Option<View>,
}

impl Default for Eye {
    fn default() -> Self {
        Self {
            to: DVec3::ZERO,
            far: 14.0,
            round: -65.0,
            above: 28.0,
            aside: (0.0, 0.0),
            open: 38.0,
            tilt: 0.0,
            exact: None,
        }
    }
}

/// The place of the eye and which way its picture lies.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: DVec3,
    pub right: DVec3,
    pub up: DVec3,
    pub ahead: DVec3,
    /// The tangent of half the field of view, up.
    pub tan: f64,
}

fn towards(round: f64, above: f64) -> DVec3 {
    let (sa, ca) = above.to_radians().sin_cos();
    let (sr, cr) = round.to_radians().sin_cos();
    DVec3::new(ca * cr, ca * sr, sa)
}

impl Eye {
    pub fn view(&self) -> View {
        if let Some(view) = self.exact {
            return view;
        }
        let e = towards(self.round, self.above);
        let right = towards(self.round + 90.0, 0.0);
        let up = e.cross(right);
        let (x, y) = (
            self.aside.0.to_radians().tan(),
            self.aside.1.to_radians().tan(),
        );
        let ahead = (-e - right * x - up * y).normalize();
        let right = ahead.cross(up).normalize();
        let right = DQuat::from_axis_angle(ahead, self.tilt.to_radians()) * right;
        View {
            eye: self.to + e * self.far,
            right,
            up: right.cross(ahead),
            ahead,
            tan: (0.5 * self.open.to_radians()).tan(),
        }
    }
}

impl View {
    /// Where a place is in a picture of this size, in pixels, and how far ahead.
    pub fn on(&self, x: DVec3, size: Vec2) -> Option<Vec2> {
        let d = x - self.eye;
        let z = d.dot(self.ahead);
        if z < 0.05 {
            return None;
        }
        let half = 0.5 * f64::from(size.y) / self.tan;
        Some(Vec2::new(
            (0.5 * f64::from(size.x) + d.dot(self.right) / z * half) as f32,
            (0.5 * f64::from(size.y) - d.dot(self.up) / z * half) as f32,
        ))
    }

    /// How many pixels a ball around a place has from its middle to its edge.
    pub fn wide(&self, x: DVec3, radius: f64, size: Vec2) -> f32 {
        let far = (x - self.eye).dot(self.ahead).max(0.05);
        (radius / far * 0.5 * f64::from(size.y) / self.tan) as f32
    }

    /// Which way a pixel looks.
    pub fn ray(&self, at: Vec2, size: Vec2) -> DVec3 {
        let half = 0.5 * f64::from(size.y) / self.tan;
        let (x, y) = (
            f64::from(at.x - 0.5 * size.x) / half,
            f64::from(0.5 * size.y - at.y) / half,
        );
        (self.ahead + self.right * x + self.up * y).normalize()
    }

    /// Where a pixel meets the plane of the crash.
    pub fn plane(&self, at: Vec2, size: Vec2) -> Option<DVec3> {
        let ray = self.ray(at, size);
        let t = -self.eye.z / ray.z;
        (t > 0.0 && t < 500.0).then(|| self.eye + ray * t)
    }
}

/// How things are shown. All of this is a choice, not physics.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    /// Where the Sun is: degrees around the z axis and above the plane; how bright.
    pub sun: (f64, f64),
    pub bright_sun: f64,
    /// How many times cooler than it is hot matter is shown.
    pub cooler: f64,
    /// The heat that is shown as 1, in kelvin.
    pub white: f64,
    /// How strongly light grows with the heat, over how it really does.
    pub contrast: f64,
    pub glow: f64,
    /// How much light the Earth's mass on a unit of surface would hold back.
    pub thick: f64,
    pub sky: f64,
    /// How rough the painted crust is.
    pub rough: f64,
    /// Drops for a piece that flies by itself, and how bright they are.
    pub drops: f64,
    pub spray: f64,
    /// How thick its dust and its vapour are.
    pub dust: f64,
    pub vapour: f64,
    /// Inside another picture vapour and dust fill a box: cells along each side of it, how
    /// far it reaches from its middle, points for each piece, and how much light a piece
    /// holds back.
    pub cells: u32,
    pub reaches: f64,
    pub points: u32,
    pub haze: f64,
    pub shadows: bool,
    /// Cut open at the plane of the crash.
    pub cut: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            sun: (-45.0, 24.0),
            bright_sun: 5.5,
            cooler: 2.8,
            white: 2500.0,
            contrast: 0.6,
            glow: 0.75,
            thick: 1800.0,
            sky: 3.0,
            rough: 1.0,
            drops: 40.0,
            spray: 1.6,
            dust: 0.9,
            vapour: 0.4,
            cells: 160,
            reaches: 4.5,
            points: 24,
            haze: 2.2,
            shadows: true,
            cut: false,
        }
    }
}

/// Cells along the box of dust and vapour on graphics that are built in. The usual 160 take
/// them 22 ms a picture and these 6, and dust and vapour look nearly the same.
const FEWER_CELLS: u32 = 96;

impl Style {
    /// With as many cells as the card can fill for each picture.
    pub fn fitting(card: &Card) -> Self {
        let mut own = Self::default();
        if card.is_built_in() {
            own.cells = FEWER_CELLS;
        }
        own
    }
}

/// The colour of the bare ground of a world.
fn ground(r: &Recipe) -> Vec3 {
    match r {
        r if r.mass < 0.05 => Vec3::new(0.135, 0.128, 0.122),
        r if r.mass < 0.3 => Vec3::new(0.200, 0.112, 0.070),
        r if r.iron < 0.01 => Vec3::new(0.185, 0.160, 0.125),
        r if r.mass > 2.0 => Vec3::new(0.105, 0.112, 0.125),
        _ => Vec3::new(0.140, 0.118, 0.100),
    }
}

/// What a picture needs to know about the moment, besides where the pieces are.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moment {
    /// Of the gas's own clock, close to where it is.
    pub time: f64,
    /// Units of time since the last picture.
    pub since: f64,
    /// While the two worlds come to rest: by how much each is shown aside from where it is.
    pub aside: Option<[DVec3; 2]>,
}

/// A body whose crust is painted: place, radius, speed, and how it turns: an axis times
/// radians in a unit of time.
#[derive(Clone, Copy, Debug, Default)]
pub struct Body {
    pub x: DVec3,
    pub radius: f64,
    pub v: DVec3,
    pub spin: DVec3,
}

#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Look {
    right: Vec4,
    up: Vec4,
    ahead: Vec4,
    eye: Vec4,
    size: Vec4,
    sun: Vec4,
    glow: Vec4,
    more: Vec4,
    knife: Vec4,
    how: Vec4,
    lumps: Vec4,
    heavy: Vec4,
    lit: Vec4,
    tables: UVec4,
    aside: [Vec4; 2],
    ground: [Vec4; 2],
    globe: [Vec4; 2],
    maps: [Vec4; 6],
    home: [Vec4; 3],
    inside: Vec4,
    hit: Vec4,
    haze: Vec4,
    cells: Vec4,
}

/// The maps of a world for the pieces of it.
#[derive(Clone)]
pub struct Map {
    pub colours: wgpu::TextureView,
    pub clouds: Option<wgpu::TextureView>,
    /// Slopes, east and north, and how steep the steepest is.
    pub slopes: Option<(wgpu::TextureView, f32)>,
    /// Texels along a face, and how brightly its colours are lit.
    pub face: f64,
    pub bright: f64,
}

/// The pieces as a layer of another picture ([`Scene::lay`]) and not one of their own.
pub struct Inside {
    /// The globes of the two as that picture has them, as large as it is.
    pub globes: wgpu::TextureView,
    pub maps: [Option<Map>; 2],
    pub at: At,
}

/// What changes from one picture to the next. Places and directions are those of the pieces.
#[derive(Clone, Copy, Debug, Default)]
pub struct At {
    /// Where each globe is, and how much of its light is taken for ground that has not moved.
    pub globe: [(DVec3, f64); 2],
    /// How large that of the smaller world is.
    pub wide: f64,
    /// Of the maps of each.
    pub axes: [[DVec3; 3]; 2],
    /// The ecliptic's.
    pub home: [DVec3; 3],
    /// How hot the clouds of rock glow, how much of a world they hide, and days since the hit.
    pub kelvin: f64,
    pub hidden: f64,
    pub days: f64,
    /// How much of the pieces shows, and how much of the globes lies under them.
    pub shows: f64,
    pub under: f64,
    /// From the middle of the larger world to where it was hit.
    pub hit: DVec3,
    /// How far away the Sun is, in km.
    pub from_sun: f64,
}

/// How long the card takes for each part of a picture, for measurements.
pub struct Marks {
    set: wgpu::QuerySet,
    times: wgpu::Buffer,
    names: std::cell::RefCell<Vec<&'static str>>,
}

impl Marks {
    const MOST: u32 = 24;

    /// The card has to have `TIMESTAMP_QUERY_INSIDE_ENCODERS`.
    pub fn new(card: &Card) -> Self {
        Self {
            set: card.device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("marks"),
                ty: wgpu::QueryType::Timestamp,
                count: Self::MOST,
            }),
            times: card.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("marks"),
                size: 8 * u64::from(Self::MOST),
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            names: Default::default(),
        }
    }

    /// Milliseconds of each part of the last picture that was sent.
    pub fn read(&self, card: &Card) -> Vec<(&'static str, f64)> {
        // Not in the commands of the picture: see `pace.rs` of cosmos-gas.
        let mut encoder = card.device.create_command_encoder(&Default::default());
        let many = self.names.borrow().len() as u32;
        encoder.resolve_query_set(&self.set, 0..many, &self.times, 0);
        card.queue.submit([encoder.finish()]);
        let all = card.read(&[&self.times]);
        let times: Vec<u64> = bytemuck::pod_collect_to_vec(&all[0]);
        let tick = f64::from(card.queue.get_timestamp_period()) * 1e-6;
        let names = self.names.borrow();
        let parts = names.iter().zip(times.windows(2)).skip(1);
        let parts = parts.map(|(n, _)| *n).zip(times.windows(2));
        parts
            .map(|(n, t)| (n, t[1].saturating_sub(t[0]) as f64 * tick))
            .collect()
    }
}

struct Targets {
    size: (u32, u32),
    inside: bool,
    hdr: wgpu::TextureView,
    front: wgpu::TextureView,
    sums: [wgpu::TextureView; 3],
    soft: [wgpu::TextureView; 3],
    cloud: wgpu::TextureView,
    /// The same from the volume, half as large as the picture.
    haze: wgpu::TextureView,
    /// Where there is fog of ice, in a sixteenth of its size.
    reach: wgpu::TextureView,
}

/// The box of `haze.rs`.
struct Volume {
    cells: u32,
    sums: wgpu::Buffer,
    /// What `light_cs` writes, and the same as a picture.
    halves: wgpu::Buffer,
    solid: wgpu::Texture,
    lit: wgpu::TextureView,
    grain: wgpu::TextureView,
    again: wgpu::Sampler,
    fill: wgpu::ComputePipeline,
    light: wgpu::ComputePipeline,
    draw: wgpu::RenderPipeline,
}

/// How much of the largest box is used where the eye sees this part of it: near by less, in
/// steps. Ice is smoothed over whole cells, and in steps its cloud would get wider all at once.
fn part_of_box(sees: f64, ice: bool) -> f64 {
    let part = match ice {
        true => 1.12 * sees,
        false => (1.25f64).powf(sees.log(1.25).ceil()),
    };
    part.min(1.0)
}

impl Volume {
    /// What `light_cs` wrote as a picture.
    fn copy(&self, encoder: &mut wgpu::CommandEncoder) {
        encoder.copy_buffer_to_texture(
            wgpu::TexelCopyBufferInfo {
                buffer: &self.halves,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    // Cells come in thirty-twos: rows have to begin at every 256 bytes.
                    bytes_per_row: Some(8 * self.cells),
                    rows_per_image: Some(self.cells),
                },
            },
            self.solid.as_image_copy(),
            self.solid.size(),
        );
    }
}

/// Cells of the noise along each side.
const GRAIN: u32 = 96;

fn solid(
    card: &Card,
    side: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    card.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("haze"),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: side,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format,
        usage: usage | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

/// Noise that fits onto itself on all sides, 0 to 1 around 0.5: two of it.
fn grain() -> Vec<u8> {
    let hash = |x: u32, y: u32, z: u32, seed: u32| {
        let mut h = x.wrapping_mul(0x8da6_b343)
            ^ y.wrapping_mul(0xd816_3841)
            ^ z.wrapping_mul(0xcb1a_b31f)
            ^ seed.wrapping_mul(0x9e37_79b1);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2c1b_3c6d);
        h ^= h >> 12;
        h = h.wrapping_mul(0x297a_2d39);
        ((h ^ h >> 15) >> 8) as f32 / 16_777_216.0
    };
    // One octave with so many cells along a side.
    let one = |p: Vec3, cells: u32, seed: u32| {
        let q = p * cells as f32;
        let f = q.floor();
        let t = q - f;
        let u = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        let mut sum = 0.0;
        for k in 0..8u32 {
            let d = [k & 1, k >> 1 & 1, k >> 2];
            let on = |d: u32, u: f32| if d == 1 { u } else { 1.0 - u };
            let w = on(d[0], u.x) * on(d[1], u.y) * on(d[2], u.z);
            let i = |f: f32, d: u32| (f as u32 + d) % cells;
            sum += w * hash(i(f.x, d[0]), i(f.y, d[1]), i(f.z, d[2]), seed);
        }
        sum
    };
    let n = GRAIN;
    let mut all = Vec::with_capacity((2 * n * n * n) as usize);
    for i in 0..n * n * n {
        let p = Vec3::new((i % n) as f32, (i / n % n) as f32, (i / n / n) as f32);
        let p = (p + 0.5) / n as f32;
        for seed in [1, 50] {
            // Sharp where it is high: billows.
            let (mut sum, mut high) = (0.0, 0.5);
            for k in 0..4 {
                let v = one(p, 4 << k, seed + k);
                sum += high
                    * if k == 0 {
                        v
                    } else {
                        1.0 - (2.0 * v - 1.0).abs()
                    };
                high *= 0.55;
            }
            all.push(((sum - 0.15).clamp(0.0, 1.0) * 255.0) as u8);
        }
    }
    all
}

/// How the sums of all groups of 64 pieces become one, 64 by 64 (`bodies::gather_cs`).
struct Gather {
    parts: wgpu::Buffer,
    gather: wgpu::ComputePipeline,
    total: wgpu::ComputePipeline,
    /// For each step how many groups there are after it, and what it reads and writes.
    steps: Vec<(u32, wgpu::BindGroup)>,
    last: wgpu::BindGroup,
    /// What is copied into the small picture.
    rows: wgpu::Buffer,
}

impl Gather {
    fn new(card: &Card, pipes: [wgpu::ComputePipeline; 2], room: u32) -> Self {
        let device = &card.device;
        let [gather, total] = pipes;
        let mut levels = vec![(0, room.div_ceil(64))];
        while let Some(&(from, many)) = levels.last().filter(|l| l.1 > 1) {
            levels.push((from + many, many.div_ceil(64)));
        }
        let all = levels.last().map_or(0, |l| l.0 + l.1);
        let parts = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sums of the pieces"),
            size: 16 * u64::from(SUMS.0 * SUMS.1 * all),
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let level = |from: u32, many: u32, into: u32| {
            let own = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("level of the sums"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let data = UVec4::new(from, many, into, 0);
            card.queue.write_buffer(&own, 0, bytemuck::bytes_of(&data));
            own
        };
        let steps = (levels.windows(2))
            .map(|l| {
                let own = level(l[0].0, l[0].1, l[1].0);
                let with = [&parts, &own].map(|b| b.as_entire_binding());
                let group = bound(device, &gather.get_bind_group_layout(0), &with);
                (l[1].1, group)
            })
            .collect();
        let own = level(all - 1, 1, 0);
        let rows = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sums, to be copied"),
            size: 256 * u64::from(SUMS.1),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let with = [&parts, &own, &rows].map(|b| b.as_entire_binding());
        let last = bound(device, &total.get_bind_group_layout(0), &with);
        Self {
            parts,
            gather,
            total,
            steps,
            last,
            rows,
        }
    }

    fn encode(&self, encoder: &mut wgpu::CommandEncoder, to: &wgpu::TextureView) {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.gather);
        for (many, group) in &self.steps {
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(*many, 1, 1);
        }
        pass.set_pipeline(&self.total);
        pass.set_bind_group(0, &self.last, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        drop(pass);
        encoder.copy_buffer_to_texture(
            wgpu::TexelCopyBufferInfo {
                buffer: &self.rows,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: None,
                },
            },
            to.texture().as_image_copy(),
            to.texture().size(),
        );
    }
}

pub struct Scene {
    look: wgpu::Buffer,
    lamp: wgpu::Buffer,
    colours: wgpu::Buffer,
    dye: wgpu::Buffer,
    skins: wgpu::Buffer,
    seen: wgpu::Buffer,
    lists: wgpu::Buffer,
    args: wgpu::Buffer,
    bodies: wgpu::Buffer,
    /// The maps of `fell.rs`, one for each world: their sums, and the maps.
    fell: [wgpu::Buffer; 2],
    fell_pipes: [wgpu::ComputePipeline; 3],
    stars: wgpu::Buffer,
    many_stars: u32,
    smooth: wgpu::Sampler,
    look_pipe: wgpu::ComputePipeline,
    args_pipe: wgpu::ComputePipeline,
    bodies_pipe: wgpu::ComputePipeline,
    gather: Gather,
    sky_pipe: wgpu::RenderPipeline,
    front_pipe: wgpu::RenderPipeline,
    puff_pipe: wgpu::RenderPipeline,
    cloud_pipe: wgpu::RenderPipeline,
    over_pipe: wgpu::RenderPipeline,
    spray_pipe: wgpu::RenderPipeline,
    stone_pipe: wgpu::RenderPipeline,
    lay_pipe: wgpu::RenderPipeline,
    /// How much of the layer is laid over the other picture.
    share: wgpu::Buffer,
    /// How maps are read, and what stands in for one that there is not.
    round: wgpu::Sampler,
    no_map: wgpu::TextureView,
    no_globe: wgpu::TextureView,
    pub inside: Option<Inside>,
    pub marks: Option<Marks>,
    pipes: Pipes,
    spread: Spread,
    screen: Screen,
    shade: wgpu::TextureView,
    /// What the pieces of each body add up to.
    sums: wgpu::TextureView,
    targets: Option<Targets>,
    volume: Option<Volume>,
    module: wgpu::ShaderModule,
    ground: [Vec3; 2],
    /// The larger one has ice on top (research/notes/ice-look.md), and what that is drawn with.
    icy: bool,
    ice: Option<ice::Pipes>,
    /// How large each of them is at first.
    wide: [f32; 2],
    /// How far every piece was from the middle of its world when it was laid out.
    far: Vec<f32>,
    stuff: Stuff,
}

/// Where every piece was in its own world at first: the grain of the crust goes with it.
fn dyed(heap: &Heap, room: usize) -> Vec<Vec4> {
    let middles = [false, true].map(|t| heap.middle(|i| heap.theia[i] == t).0);
    dyed_around(heap, middles, room)
}

fn dyed_around(heap: &Heap, middles: [DVec3; 2], room: usize) -> Vec<Vec4> {
    let mut all: Vec<Vec4> = (heap.pieces.iter().zip(&heap.theia))
        .map(|(p, &t)| {
            let own = p.x - middles[usize::from(t)];
            // Another part of the noise for the other world; `over_fs` knows it by that.
            let aside = if t {
                DVec3::new(7.0, 3.0, -5.0)
            } else {
                DVec3::ZERO
            };
            (own + aside).as_vec3().extend(if t { 1.0 } else { 0.0 })
        })
        .collect();
    all.resize(room, Vec4::ZERO);
    all
}

fn empty_cube(device: &wgpu::Device) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("no map"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 6,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    })
}

fn texture(card: &Card, w: u32, h: u32, format: wgpu::TextureFormat) -> wgpu::TextureView {
    card.device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("crash"),
            size: wgpu::Extent3d {
                width: w.max(1),
                height: h.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: match cfg!(test) {
                true => wgpu::TextureUsages::COPY_SRC,
                false => wgpu::TextureUsages::empty(),
            } | wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

/// The picture for [`SUMS`]. It is copied from what `total_cs` writes, or moons of ice draw into it.
fn small_sums(card: &Card) -> wgpu::TextureView {
    use wgpu::TextureUsages as U;
    card.device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("sums"),
            size: wgpu::Extent3d {
                width: SUMS.0,
                height: SUMS.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FINE,
            usage: U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_DST | U::COPY_SRC,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

type Resource<'a> = wgpu::BindingResource<'a>;

/// All bindings of a set, from 0 on.
fn bound(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    with: &[Resource<'_>],
) -> wgpu::BindGroup {
    let entries: Vec<_> = with
        .iter()
        .enumerate()
        .map(|(k, r)| wgpu::BindGroupEntry {
            binding: k as u32,
            resource: r.clone(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &entries,
    })
}

fn pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    to: &[&wgpu::TextureView],
    clear: bool,
) -> wgpu::RenderPass<'a> {
    let all: Vec<_> = to
        .iter()
        .map(|view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: if clear {
                        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                },
            })
        })
        .collect();
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &all,
        ..Default::default()
    })
}

mod ice;

impl Scene {
    /// For a gas with `room` pieces, not all of which need to be there.
    pub fn new(card: &Card, out: wgpu::TextureFormat, room: usize) -> Self {
        let device = &card.device;
        // SAFETY: every index in the shaders is below a count that the buffers were made
        // for, and every loop ends (`shaders/cosmos-crash`).
        #[allow(unsafe_code)]
        let module = unsafe {
            device.create_shader_module_trusted(
                wgpu::ShaderModuleDescriptor {
                    label: Some("crash"),
                    source: wgpu::util::make_spirv(CRASH_SPV),
                },
                wgpu::ShaderRuntimeChecks::unchecked(),
            )
        };
        use wgpu::BlendFactor::{One, OneMinusSrcAlpha};
        let blend = |dst, operation| {
            let one = wgpu::BlendComponent {
                src_factor: One,
                dst_factor: dst,
                operation,
            };
            Some(wgpu::BlendState {
                color: one,
                alpha: one,
            })
        };
        let onto = |vs: &str, fs: &str, format, blend, many: usize, points: bool, depth| {
            let target = Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(vs),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &vec![target; many],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: if points {
                        wgpu::PrimitiveTopology::PointList
                    } else {
                        wgpu::PrimitiveTopology::TriangleList
                    },
                    ..Default::default()
                },
                depth_stencil: depth,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let drawn = |vs: &str, fs: &str, format, blend, many, points| {
            onto(vs, fs, format, blend, many, points, None)
        };
        let any_depth = wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        };
        let summed = |name: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module: &module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let add = blend(One, wgpu::BlendOperation::Add);
        let over = blend(OneMinusSrcAlpha, wgpu::BlendOperation::Add);
        let empty = |name: &str, size: u64, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(name),
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            })
        };
        let buffer = |name: &str, data: &[u8], usage| {
            let own = empty(name, data.len() as u64, usage);
            card.queue.write_buffer(&own, 0, data);
            own
        };
        let storage = wgpu::BufferUsages::STORAGE;
        let sky = stars(DMat3::from_rotation_x(0.9) * DMat3::from_rotation_z(2.1));
        let pipes = Pipes::new(
            device,
            &card.queue,
            HDR,
            Depth {
                format: wgpu::TextureFormat::Depth32Float,
                compare: wgpu::CompareFunction::GreaterEqual,
            },
        );
        let zero = [0; size_of::<Look>()];
        let n = room as u64;
        let sums = small_sums(card);
        let gather = ["bodies::gather_cs", "bodies::total_cs"].map(summed);
        let gather = Gather::new(card, gather, room as u32);
        Self {
            look: buffer("look", &zero, wgpu::BufferUsages::UNIFORM),
            lamp: buffer("lamp", &zero, wgpu::BufferUsages::UNIFORM),
            colours: buffer("colours", bytemuck::cast_slice(&colours(|_| None)), storage),
            dye: empty("dye", 16 * n, storage),
            skins: empty("skins", 16 * n, storage),
            seen: empty("seen", SEEN * n, storage),
            lists: empty("lists", 16 * n, storage),
            args: empty("args", 96, storage | wgpu::BufferUsages::INDIRECT),
            bodies: empty("bodies", 128, storage),
            fell: ["fell, sums", "fell"]
                .map(|n| empty(n, 6 * 16 * u64::from(FELL * FELL), storage)),
            fell_pipes: ["fell::fell_cs", "fell::blur_cs", "fell::fire_cs"].map(summed),
            many_stars: sky.len() as u32 / 2,
            stars: buffer("stars", bytemuck::cast_slice(&sky), storage),
            smooth: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            look_pipe: summed("pieces::look_cs"),
            args_pipe: summed("pieces::args_cs"),
            bodies_pipe: summed("bodies::bodies_cs"),
            gather,
            sky_pipe: drawn("sky_vs", "sky_fs", HDR, add, 1, false),
            front_pipe: drawn(
                "surface::front_vs",
                "surface::broken_front_fs",
                NEAR,
                blend(One, wgpu::BlendOperation::Max),
                1,
                false,
            ),
            puff_pipe: drawn("surface::puff_vs", "surface::puff_fs", HDR, add, 3, false),
            cloud_pipe: drawn("thin::cloud_vs", "thin::cloud_fs", HDR, add, 1, false),
            over_pipe: drawn("full_vs", "surface::over_fs", HDR, over, 1, false),
            spray_pipe: drawn("thin::spray_vs", "thin::spray_fs", HDR, over, 1, false),
            stone_pipe: drawn("stones::stone_vs", "stones::stone_fs", HDR, over, 1, false),
            lay_pipe: onto("full_vs", "lay_fs", HDR, over, 1, false, Some(any_depth)),
            share: empty("share of the layer", 16, wgpu::BufferUsages::UNIFORM),
            round: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            no_map: empty_cube(device),
            no_globe: texture(card, 1, 1, HDR),
            inside: None,
            marks: None,
            screen: Screen::new(device, &pipes, out),
            pipes,
            spread: Spread::default(),
            shade: texture(card, SHADE, SHADE, NEAR),
            sums,
            targets: None,
            volume: None,
            module: module.clone(),
            ground: [Vec3::splat(0.1); 2],
            icy: false,
            ice: None,
            wide: [1.0; 2],
            far: vec![],
            stuff: Stuff::Tables,
        }
    }

    /// Two new worlds: the grain of their crusts goes with the pieces as they lie now.
    pub fn begin(&mut self, card: &Card, heap: &Heap, recipes: &[Recipe; 2]) {
        let room = (self.dye.size() / 16) as usize;
        let dye = dyed(heap, room);
        card.queue
            .write_buffer(&self.dye, 0, bytemuck::cast_slice(&dye));
        self.ground = recipes.each_ref().map(ground);
        self.icy = recipes[0].is_icy();
        // The mean of what lies outermost, for a few pieces stand out.
        self.wide = [0.0, 1.0].map(|t| {
            let mut far: Vec<f32> = (dye.iter().zip(&heap.pieces))
                .filter(|(d, _)| d.w == t)
                .map(|(d, _)| {
                    let aside = Vec3::new(7.0, 3.0, -5.0) * t;
                    (d.truncate() - aside).length()
                })
                .collect();
            far.sort_by(f32::total_cmp);
            let top = far.len() * 97 / 100;
            far.get(top).copied().unwrap_or(1.0).max(1e-3)
        });
        let aside = |d: &Vec4| Vec3::new(7.0, 3.0, -5.0) * d.w;
        let far = dye.iter().take(heap.pieces.len());
        self.far = far.map(|d| (d.truncate() - aside(d)).length()).collect();
        self.stuff = heap.stuff;
        self.fresh(card, heap, recipes);
    }

    /// The same worlds, but their ground lies as the pieces do now. How deep each piece is stays
    /// as it was laid out: the size of the map was set for that, and at rest they lie closer.
    pub fn turned(&self, card: &Card, heap: &Heap) {
        let middles = [false, true].map(|t| heap.middle(|i| heap.theia[i] == t).0);
        let mut heap = heap.clone();
        for ((p, &t), &far) in heap.pieces.iter_mut().zip(&heap.theia).zip(&self.far) {
            let middle = middles[usize::from(t)];
            p.x = middle + (p.x - middle).normalize_or_zero() * f64::from(far);
        }
        let dye = dyed_around(&heap, middles, (self.dye.size() / 16) as usize);
        card.queue
            .write_buffer(&self.dye, 0, bytemuck::cast_slice(&dye));
    }

    /// Their crusts are as they were at first.
    pub fn fresh(&self, card: &Card, heap: &Heap, recipes: &[Recipe; 2]) {
        let room = (self.skins.size() / 16) as usize;
        // On a sea of melt there is some crust already.
        let mut skins: Vec<Vec4> = (heap.theia.iter())
            .map(|&t| {
                let hot = recipes[usize::from(t)].hot;
                Vec4::new(if hot { 0.55 } else { -1.0 }, 0.0, 0.0, 0.0)
            })
            .collect();
        skins.resize(room, Vec4::NEG_X);
        card.queue
            .write_buffer(&self.skins, 0, bytemuck::cast_slice(&skins));
    }

    /// What a picture needs besides the pieces and no other place knows: where the bodies are,
    /// the crusts, and the maps of `fell.rs`. For checks that draw one moment again.
    pub fn kept(&self) -> [&wgpu::Buffer; 3] {
        [&self.bodies, &self.skins, &self.fell[1]]
    }

    /// Where the two bodies are from now on.
    pub fn bodies(&self, card: &Card, both: &[Body; 2]) {
        let all: Vec<Vec4> = both
            .iter()
            .flat_map(|b| {
                [
                    b.x.as_vec3().extend(b.radius as f32),
                    b.v.as_vec3().extend(0.0),
                    b.spin.as_vec3().extend(0.0),
                    // Not turned yet.
                    Vec4::W,
                ]
            })
            .collect();
        card.queue
            .write_buffer(&self.bodies, 0, bytemuck::cast_slice(&all));
    }

    fn sized(&mut self, card: &Card, size: (u32, u32)) {
        let inside = self.inside.is_some();
        if (self.targets.as_ref()).is_some_and(|t| t.size == size && t.inside == inside) {
            return;
        }
        // As in `is_ice`: by itself, or out of sight, ice is drawn like rock.
        let icy = self.icy && inside;
        let (w, h) = size;
        let (v, k) = (w.div_ceil(4), h.div_ceil(4));
        self.targets = Some(Targets {
            size,
            inside,
            hdr: texture(card, w, h, HDR),
            front: match icy {
                true => texture(card, w.div_ceil(2), h.div_ceil(2), ice::NEAR),
                false => texture(card, w, h, NEAR),
            },
            sums: [(); 3].map(|()| texture(card, w, h, HDR)),
            soft: [(); 3].map(|()| texture(card, v, k, HDR)),
            cloud: texture(card, v, k, HDR),
            haze: match inside {
                true if icy => texture(card, w.div_ceil(ice::ROUGH), h.div_ceil(ice::ROUGH), HDR),
                true => texture(card, w.div_ceil(2), h.div_ceil(2), HDR),
                false => texture(card, 1, 1, HDR),
            },
            reach: match icy {
                true => texture(card, ice::coarse(size).0, ice::coarse(size).1, HDR),
                false => texture(card, 1, 1, HDR),
            },
        });
    }

    /// What the volume needs, for so many cells. It takes some hundredths of a second, so
    /// it is better done before the first picture.
    pub fn ready(&mut self, card: &Card, cells: u32) {
        if self.icy && self.ice.is_none() {
            self.ice = Some(ice::Pipes::new(&card.device, &self.module));
        }
        let cells = if self.icy { ice::cells(cells) } else { cells };
        if self.volume.as_ref().is_some_and(|v| v.cells == cells) {
            return;
        }
        assert!(cells.is_multiple_of(32), "{cells} cells");
        let device = &card.device;
        let compute = |name: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module: &self.module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let draw = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("haze"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &self.module,
                entry_point: Some("full_vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &self.module,
                entry_point: Some("haze::haze_fs"),
                compilation_options: Default::default(),
                targets: &[Some(HDR.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let grain = {
            use wgpu::util::DeviceExt;
            let side = wgpu::Extent3d {
                width: GRAIN,
                height: GRAIN,
                depth_or_array_layers: GRAIN,
            };
            let texture = device.create_texture_with_data(
                &card.queue,
                &wgpu::TextureDescriptor {
                    label: Some("wisps"),
                    size: side,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D3,
                    format: wgpu::TextureFormat::Rg8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                Default::default(),
                &grain(),
            );
            texture.create_view(&Default::default())
        };
        let lit = solid(card, cells, HDR, wgpu::TextureUsages::COPY_DST);
        self.volume = Some(Volume {
            cells,
            sums: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("haze"),
                size: 12 * u64::from(cells).pow(3),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            halves: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("haze, lit"),
                size: 8 * u64::from(cells).pow(3),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            lit: lit.create_view(&Default::default()),
            solid: lit,
            grain,
            again: device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                address_mode_w: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            fill: compute("haze::fill_cs"),
            light: compute("haze::light_cs"),
            draw,
        });
    }

    /// The box around what the eye looks at. It moves by whole cells, or all in it would
    /// shimmer.
    fn boxed(&self, eye: &Eye, style: &Style) -> (Vec4, Vec4) {
        let v = eye.view();
        let n = f64::from((self.volume.as_ref()).map_or(style.cells, |v| v.cells));
        let part = (1.7 * eye.far * v.tan).max(0.5) / style.reaches;
        let half = part_of_box(part, self.is_ice()) * style.reaches;
        let cell = 2.0 * half / n;
        let middle = v.eye + v.ahead * eye.far;
        let corner = ((middle - half) / cell).round() * cell;
        (
            corner.as_vec3().extend(cell as f32),
            Vec4::new(
                n as f32,
                2.2 * n as f32,
                style.points as f32,
                style.haze as f32,
            ),
        )
    }

    /// The two views and all numbers for the shaders.
    fn told(
        &self,
        card: &Card,
        gas: &Gas,
        moment: &Moment,
        eye: &Eye,
        style: &Style,
        size: (u32, u32),
    ) {
        let v = eye.view();
        let f = |x: f64| x as f32;
        let wide = |v: DVec3, w: f64| v.as_vec3().extend(w as f32);
        let two = gas.law.rock.expect("rock and iron");
        let sun = towards(style.sun.0, style.sun.1);
        let tick = gas.law.longest / TICKS as f32;
        let one = f64::from(gas.mass);
        let lump = |m: Made| {
            let rho = match self.stuff {
                Stuff::Tables => m.matter().rest() / DENSE,
                Stuff::Tillotson if m == Made::Iron => cosmos_gas::double::rock::IRON.rho0,
                Stuff::Tillotson => OLIVINE.rho0,
            };
            f((one * self.stuff.ratio(m) / rho).cbrt())
        };
        let from = two.tables.unwrap_or_default();
        let aside = moment.aside.unwrap_or_default();
        let own = |on: bool| f(f64::from(u8::from(on)));
        let look = Look {
            right: wide(v.right, v.tan * f64::from(size.0) / f64::from(size.1)),
            up: wide(v.up, v.tan),
            ahead: wide(v.ahead, moment.time),
            eye: v.eye.as_vec3().extend(tick),
            size: Vec4::new(size.0 as f32, size.1 as f32, two.iron as f32, gas.mass),
            sun: wide(sun, style.bright_sun),
            glow: Vec4::new(
                f(style.cooler),
                f(hot(style.white).1),
                f(style.contrast),
                f(style.glow),
            ),
            more: Vec4::new(
                f(style.thick),
                f(style.drops.max(1.0)),
                f(style.sky),
                f(style.rough),
            ),
            knife: if style.cut {
                Vec3::Z.extend(0.0)
            } else {
                Vec4::ZERO
            },
            how: Vec4::new(
                own(style.shadows),
                own(style.cut),
                f(moment.since),
                f(eye.far),
            ),
            lumps: Vec4::new(
                lump(Made::Iron),
                lump(Made::Rock),
                lump(Made::Ice),
                two.ice as f32,
            ),
            heavy: Vec4::new(two.ratio, two.ice_ratio, f(style.dust), f(style.vapour)),
            lit: Vec4::new(f(style.spray), 0.0, 0.0, 0.0),
            tables: UVec4::new(
                from[0],
                from[1],
                from[2],
                gas.count << 1 | u32::from(two.tables.is_some()),
            ),
            aside: [
                aside[0].as_vec3().extend(own(moment.aside.is_some())),
                aside[1].as_vec3().extend(0.0),
            ],
            ground: std::array::from_fn(|k| self.ground[k].extend(self.wide[k])),
            haze: self.boxed(eye, style).0,
            cells: self.boxed(eye, style).1,
            ..self.within(style)
        };
        let look = match (self.is_ice(), &self.inside) {
            (true, Some(inside)) => self.of_ice(look, &inside.at, style),
            _ => look,
        };
        card.queue
            .write_buffer(&self.look, 0, bytemuck::bytes_of(&look));
        // From far away the Sun sees everything around what the eye looks at.
        let across = sun.cross(DVec3::Z).normalize();
        let least = if self.is_ice() { 0.1 } else { 1.0 };
        let half = (1.1 * eye.far * v.tan * 1.8).clamp(least, 14.0);
        let lamp = Look {
            right: wide(across, half / 300.0),
            up: wide(across.cross(-sun), half / 300.0),
            ahead: wide(-sun, moment.time),
            eye: (eye.to + sun * 300.0).as_vec3().extend(tick),
            size: Vec4::new(SHADE as f32, SHADE as f32, two.iron as f32, gas.mass),
            ..look
        };
        card.queue
            .write_buffer(&self.lamp, 0, bytemuck::bytes_of(&lamp));
        // Vertices, how often, the first vertex.
        let args: [[u32; 4]; 6] = [
            [6, 0, 0, 0],
            [6, 0, 6, 0],
            [6, 0, 12, 0],
            [6, 0, 0, 0],
            // The drops: one triangle each.
            [3, 0, 0, 0],
            [6, 0, 0, 0],
        ];
        card.queue
            .write_buffer(&self.args, 0, bytemuck::cast_slice(&args));
    }

    /// What the shaders know of the picture around this one.
    fn within(&self, style: &Style) -> Look {
        let mut look = <Look as bytemuck::Zeroable>::zeroed();
        let Some(inside) = &self.inside else {
            return look;
        };
        let (at, f) = (&inside.at, |x: f64| x as f32);
        look.globe = at.globe.map(|(x, share)| x.as_vec3().extend(f(share)));
        for (k, map) in inside.maps.iter().enumerate() {
            let w = map.as_ref().map_or([0.0; 3], |m| {
                let clouds = f64::from(u8::from(m.clouds.is_some()));
                [m.bright / style.bright_sun, m.face, clouds]
            });
            for (n, w) in w.into_iter().enumerate() {
                look.maps[3 * k + n] = at.axes[k][n].as_vec3().extend(f(w));
            }
        }
        let w = [1e-3 * at.kelvin, at.hidden, at.days];
        look.home = std::array::from_fn(|k| at.home[k].as_vec3().extend(f(w[k])));
        look.hit = at.hit.as_vec3().extend(0.0);
        look.inside = Vec4::new(f(at.shows), f(at.under), 1.0, f(at.wide));
        look
    }

    /// Of the last picture.
    pub fn size(&self) -> (u32, u32) {
        self.targets.as_ref().map_or((0, 0), |t| t.size)
    }

    /// Lay `share` of the last picture over another one, with a depth. That is as large as
    /// `onto` says; a smaller picture is stretched over it.
    pub fn lay(&self, card: &Card, pass: &mut wgpu::RenderPass, share: f64, onto: (u32, u32)) {
        let Some(t) = &self.targets else { return };
        let each = |own: u32, onto: u32| own as f32 / onto.max(1) as f32;
        let (x, y) = (each(t.size.0, onto.0), each(t.size.1, onto.1));
        let share = Vec4::new(share as f32, x, y, 0.0);
        card.queue
            .write_buffer(&self.share, 0, bytemuck::bytes_of(&share));
        let with = [
            self.share.as_entire_binding(),
            wgpu::BindingResource::TextureView(&t.hdr),
        ];
        let group = bound(&card.device, &self.lay_pipe.get_bind_group_layout(0), &with);
        pass.set_pipeline(&self.lay_pipe);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// One picture of `gas`.
    /// What came since the last mark has this name.
    fn mark(&self, encoder: &mut wgpu::CommandEncoder, name: &'static str) {
        let Some(m) = &self.marks else { return };
        let mut names = m.names.borrow_mut();
        if name == "begin" {
            names.clear();
        }
        encoder.write_timestamp(&m.set, names.len() as u32);
        names.push(name);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn picture(
        &mut self,
        card: &Card,
        encoder: &mut wgpu::CommandEncoder,
        gas: &Gas,
        moment: &Moment,
        eye: &Eye,
        style: &Style,
        out: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        self.sized(card, size);
        if self.inside.is_some() {
            self.ready(card, style.cells);
        }
        self.told(card, gas, moment, eye, style, size);
        self.mark(encoder, "begin");
        if self.is_ice() {
            return self.picture_of_ice(card, encoder, gas, style);
        }
        let device = &card.device;
        let t = self.targets.as_ref().expect("made above");
        use wgpu::BindingResource::{Sampler, TextureView};
        let bind = |pipe: &wgpu::RenderPipeline, set, with: &[Resource<'_>]| {
            bound(device, &pipe.get_bind_group_layout(set), with)
        };
        let compute = |pipe: &wgpu::ComputePipeline, with: &[Resource<'_>]| {
            bound(device, &pipe.get_bind_group_layout(0), with)
        };
        {
            let all = [
                &self.look,
                &gas.place,
                &gas.guess,
                &gas.clock,
                &gas.state,
                &gas.dense,
                &gas.lean,
                &gas.tables,
                &self.seen,
                &self.skins,
                &self.lists,
                &self.args,
                &self.bodies,
                &self.colours,
                &self.dye,
                &self.gather.parts,
            ]
            .map(|b| b.as_entire_binding());
            let look = compute(&self.look_pipe, &all);
            let args = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.args_pipe.get_bind_group_layout(0),
                entries: &[(0, &self.look), (11, &self.args)].map(|(binding, b)| {
                    wgpu::BindGroupEntry {
                        binding,
                        resource: b.as_entire_binding(),
                    }
                }),
            });
            let mut p = encoder.begin_compute_pass(&Default::default());
            p.set_pipeline(&self.look_pipe);
            p.set_bind_group(0, &look, &[]);
            gas.over_all(&mut p);
            p.set_pipeline(&self.args_pipe);
            p.set_bind_group(0, &args, &[]);
            p.dispatch_workgroups(1, 1, 1);
        }
        self.mark(encoder, "look");
        {
            let all = [
                self.look.as_entire_binding(),
                self.bodies.as_entire_binding(),
                TextureView(&self.sums),
            ];
            let group = compute(&self.bodies_pipe, &all);
            self.gather.encode(encoder, &self.sums);
            let mut p = encoder.begin_compute_pass(&Default::default());
            p.set_pipeline(&self.bodies_pipe);
            p.set_bind_group(0, &group, &[]);
            p.dispatch_workgroups(1, 1, 1);
        }
        {
            let sky = [&self.look, &self.stars].map(|b| b.as_entire_binding());
            let sky = bind(&self.sky_pipe, 0, &sky);
            let mut p = pass(encoder, &[&t.hdr], true);
            p.set_pipeline(&self.sky_pipe);
            p.set_bind_group(0, &sky, &[]);
            if self.inside.is_none() {
                p.draw(0..6, 0..self.many_stars);
            }
        }
        self.mark(encoder, "bodies, sky");
        for (look, to, on) in [
            (&self.look, &t.front, true),
            (&self.lamp, &self.shade, style.shadows),
        ] {
            let all = [look, &self.seen, &self.lists].map(|b| b.as_entire_binding());
            let group = bind(&self.front_pipe, 0, &all);
            let mut p = pass(encoder, &[to], true);
            if on {
                p.set_pipeline(&self.front_pipe);
                p.set_bind_group(0, &group, &[]);
                p.draw_indirect(&self.args, 0);
            }
            drop(p);
            self.mark(encoder, "front or shade");
        }
        {
            let all = [&self.look, &self.seen, &self.lists, &self.dye, &self.bodies]
                .map(|b| b.as_entire_binding());
            let group = bind(&self.puff_pipe, 0, &all);
            let front = bind(&self.puff_pipe, 1, &[TextureView(&t.front)]);
            for (to, args) in [(&t.sums, 16), (&t.soft, 32)] {
                let mut p = pass(encoder, &to.each_ref(), true);
                p.set_pipeline(&self.puff_pipe);
                p.set_bind_group(0, &group, &[]);
                p.set_bind_group(1, &front, &[]);
                p.draw_indirect(&self.args, args);
                drop(p);
                self.mark(encoder, "puffs");
            }
        }
        let thin = [
            self.look.as_entire_binding(),
            self.lamp.as_entire_binding(),
            self.colours.as_entire_binding(),
            self.seen.as_entire_binding(),
            self.lists.as_entire_binding(),
            TextureView(&self.shade),
            TextureView(&self.sums),
            self.bodies.as_entire_binding(),
            TextureView(&t.front),
        ];
        if let (Some(v), true) = (&self.volume, self.inside.is_some()) {
            let fill = [&self.look, &self.seen, &self.bodies, &v.sums];
            let fill = compute(&v.fill, &fill.map(|b| b.as_entire_binding()));
            let light = [
                self.look.as_entire_binding(),
                self.lamp.as_entire_binding(),
                v.sums.as_entire_binding(),
                TextureView(&self.shade),
                v.halves.as_entire_binding(),
            ];
            let light = compute(&v.light, &light);
            encoder.clear_buffer(&v.sums, 0, None);
            let [sums, map] = &self.fell;
            encoder.clear_buffer(sums, 0, None);
            let fell = [&self.look, &self.seen, &self.bodies, sums];
            let fell = compute(&self.fell_pipes[0], &fell.map(|b| b.as_entire_binding()));
            let blur = [sums, map, &self.look, &self.bodies].map(|b| b.as_entire_binding());
            let fire = compute(&self.fell_pipes[2], &blur[..2]);
            let blur = compute(&self.fell_pipes[1], &blur);
            // Each in a pass of its own: all in one, some runs of the program took 0.7 ms longer.
            let (n, wide) = (v.cells.div_ceil(4), FELL.div_ceil(8));
            let [falls, blurs, fires] = &self.fell_pipes;
            for (pipe, group, many) in [
                (&v.fill, &fill, None),
                (&v.light, &light, Some([n, n, n])),
                (falls, &fell, None),
                (fires, &fire, Some([(FELL * FELL).div_ceil(64), 1, 1])),
                (blurs, &blur, Some([wide, wide, 2])),
            ] {
                let mut p = encoder.begin_compute_pass(&Default::default());
                p.set_pipeline(pipe);
                p.set_bind_group(0, group, &[]);
                match many {
                    // A group for every 64 pieces.
                    None => gas.over_all(&mut p),
                    Some([x, y, z]) => p.dispatch_workgroups(x, y, z),
                }
            }
            self.mark(encoder, "box");
            v.copy(encoder);
            let all = [
                self.look.as_entire_binding(),
                self.bodies.as_entire_binding(),
                self.colours.as_entire_binding(),
                TextureView(&v.lit),
                Sampler(&self.smooth),
                TextureView(&v.grain),
                Sampler(&v.again),
                TextureView(&t.front),
                TextureView(&self.sums),
            ];
            let group = bind(&v.draw, 0, &all);
            let mut p = pass(encoder, &[&t.haze], true);
            p.set_pipeline(&v.draw);
            p.set_bind_group(0, &group, &[]);
            p.draw(0..3, 0..1);
        } else {
            let group = bind(&self.cloud_pipe, 0, &thin[..8]);
            let front = bind(&self.cloud_pipe, 1, &[TextureView(&t.front)]);
            let mut p = pass(encoder, &[&t.cloud], true);
            p.set_pipeline(&self.cloud_pipe);
            p.set_bind_group(0, &group, &[]);
            p.set_bind_group(1, &front, &[]);
            p.draw_indirect(&self.args, 48);
        }
        self.mark(encoder, "haze");
        {
            let one = bind(
                &self.over_pipe,
                0,
                &[
                    self.look.as_entire_binding(),
                    self.lamp.as_entire_binding(),
                    self.colours.as_entire_binding(),
                    Sampler(&self.smooth),
                    TextureView(&self.shade),
                    TextureView(&self.sums),
                    self.bodies.as_entire_binding(),
                    self.fell[1].as_entire_binding(),
                ],
            );
            let sums: Vec<_> = (t.sums.iter().chain(&t.soft))
                .chain([match self.inside.is_some() {
                    true => &t.haze,
                    false => &t.cloud,
                }])
                .map(TextureView)
                .collect();
            let two = bind(&self.over_pipe, 1, &sums);
            let map = |k: usize| self.inside.as_ref().and_then(|i| i.maps[k].as_ref());
            let colours = |k| map(k).map_or(&self.no_map, |m| &m.colours);
            let clouds = |k| {
                map(k)
                    .and_then(|m| m.clouds.as_ref())
                    .unwrap_or(&self.no_map)
            };
            let globes = self.inside.as_ref().map_or(&self.no_globe, |i| &i.globes);
            let three = bind(
                &self.over_pipe,
                2,
                &[
                    TextureView(globes),
                    Sampler(&self.round),
                    TextureView(colours(0)),
                    TextureView(clouds(0)),
                    TextureView(colours(1)),
                    TextureView(clouds(1)),
                ],
            );
            let drops = bind(&self.spray_pipe, 0, &thin);
            let stones = self.inside.is_some().then(|| {
                let layout = self.stone_pipe.get_bind_group_layout(0);
                let with = [0, 1, 3, 4, 5, 6, 7, 8].map(|k| wgpu::BindGroupEntry {
                    binding: k,
                    resource: thin[k as usize].clone(),
                });
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &layout,
                    entries: &with,
                })
            });
            let mut p = pass(encoder, &[&t.hdr], false);
            p.set_pipeline(&self.over_pipe);
            p.set_bind_group(0, &one, &[]);
            p.set_bind_group(1, &two, &[]);
            p.set_bind_group(2, &three, &[]);
            p.draw(0..3, 0..1);
            if self.inside.as_ref().is_none_or(|i| i.at.shows > 0.99) {
                p.set_pipeline(&self.spray_pipe);
                p.set_bind_group(0, &drops, &[]);
                p.draw_indirect(&self.args, 64);
                if let Some(stones) = &stones {
                    p.set_pipeline(&self.stone_pipe);
                    p.set_bind_group(0, stones, &[]);
                    p.draw_indirect(&self.args, 80);
                }
            }
        }
        self.mark(encoder, "over, spray");
        if self.inside.is_some() {
            return;
        }
        self.spread
            .encode(device, encoder, &self.pipes, &t.hdr, size);
        self.screen
            .encode(device, encoder, &self.pipes, &t.hdr, out);
    }
}
