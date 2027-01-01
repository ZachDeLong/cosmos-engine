//! The picture, host side. What each shader does is said in
//! `shaders/cosmos-gas/src/draw.rs`.

use crate::card::Card;
use crate::gas::Gas;
use crate::mist::{Seen, Spread, Volume};
use crate::night;
use glam::{DMat3, DQuat, DVec3, Vec3, Vec4};
use std::f64::consts::PI;

pub const ANGLES: usize = 192;
pub const RADII: usize = 128;
pub const SKY: usize = 1024;
const COLOURS: usize = 512;
const COLDEST: f64 = 500.0;
const HOTTEST: f64 = 100_000.0;
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Smaller copies of the picture, for the glare.
const COPIES: usize = 6;
/// The stars of the real sky, as the viewer has them (`cosmos-viewer/assets/STARS.md`).
const STARS: &[u8] = include_bytes!("../../cosmos-viewer/assets/stars.bin");

/// Where the eye is and what it sees.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    /// From the hole, in its mass.
    pub far: f64,
    /// Degrees around the hole, and above the plane of the star's way.
    pub round: f64,
    pub above: f64,
    /// Where in the picture the hole is: degrees to the right and up.
    pub aside: (f64, f64),
    /// The field of view, up, in degrees.
    pub open: f64,
    /// Seen from here instead of all that.
    pub exact: Option<View>,
}

/// The place of the eye, from the hole, and which way its picture lies: unit vectors. Light
/// of what is more than 80 degrees from the hole's middle is not drawn (`ball`).
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: DVec3,
    pub right: DVec3,
    pub up: DVec3,
    pub ahead: DVec3,
    /// The tangent of half the field of view, up.
    pub tan: f64,
}

impl Eye {
    pub fn view(&self) -> View {
        if let Some(view) = self.exact {
            return view;
        }
        let (sa, ca) = self.above.to_radians().sin_cos();
        let (sr, cr) = self.round.to_radians().sin_cos();
        let e = DVec3::new(ca * cr, ca * sr, sa);
        let right = DVec3::new(-sr, cr, 0.0);
        let up = e.cross(right);
        // Turned so that the hole is where it should be.
        let (x, y) = (
            self.aside.0.to_radians().tan(),
            self.aside.1.to_radians().tan(),
        );
        let ahead = (-e - right * x - up * y).normalize();
        let right = ahead.cross(up).normalize();
        View {
            eye: e * self.far,
            right,
            up: right.cross(ahead),
            ahead,
            tan: (0.5 * self.open.to_radians()).tan(),
        }
    }
}

impl Default for Eye {
    fn default() -> Self {
        Self {
            far: 120.0,
            round: -75.0,
            above: 30.0,
            aside: (0.0, 0.0),
            open: 42.0,
            exact: None,
        }
    }
}

/// How the gas is shown. All of this is a choice, not physics.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    /// How much light a unit of mass (over the star's) on a unit of surface holds back.
    pub thick: f64,
    /// How many times cooler the gas is shown than it is.
    pub cooler: f64,
    pub bright: f64,
    /// The light of gas that is not hot at all.
    pub ember: f64,
    /// How strongly the light grows with the heat, over how it really does.
    pub contrast: f64,
    /// The temperature on the screen whose light is shown as 1.
    pub white: f64,
    pub stars: f64,
    /// How wide a faint star is, in pixels of a picture with 1,080 lines, if they are to look
    /// as in the game; else 0. It gives `stars` another scale.
    pub dots: f64,
    pub sky: f64,
    pub glare: f64,
    pub shifted: bool,
    /// Gas that has spread out is drawn as a volume, in order, like this. Only after
    /// [`Draw::with_volume`]. None: every piece as a ball, in no order.
    pub spread: Option<Spread>,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            thick: 900.0,
            cooler: 3e4,
            bright: 2.0,
            ember: 0.1,
            contrast: 0.6,
            white: 6000.0,
            stars: 9.0,
            dots: 0.0,
            sky: 0.055,
            glare: 1.0,
            shifted: true,
            spread: None,
        }
    }
}

#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Look {
    lens: Vec4,
    right: Vec4,
    up: Vec4,
    ahead: Vec4,
    eye: Vec4,
    gas: Vec4,
    more: Vec4,
    tone: Vec4,
    clock: Vec4,
    middle: Vec4,
    along: Vec4,
    north: Vec4,
}

/// The light of a body as hot as this: a screen's colour with a brightness of 1, and
/// the logarithm of its brightness. The eye's curves as Wyman, Sloan and Shirley (2013)
/// give them.
pub fn hot(kelvin: f64) -> (DVec3, f64) {
    let lobe = |nm: f64, at: f64, below: f64, above: f64| {
        let t = (nm - at) * if nm < at { below } else { above };
        (-0.5 * t * t).exp()
    };
    let mut sum = DVec3::ZERO;
    for k in 0..=80 {
        let nm = 380.0 + 5.0 * f64::from(k);
        let power = (nm / 560.0).powi(-5) / ((1.438_777e7 / (nm * kelvin)).exp() - 1.0);
        sum += power
            * DVec3::new(
                1.056 * lobe(nm, 599.8, 0.0264, 0.0323) + 0.362 * lobe(nm, 442.0, 0.0624, 0.0374)
                    - 0.065 * lobe(nm, 501.1, 0.0490, 0.0382),
                0.821 * lobe(nm, 568.8, 0.0213, 0.0247) + 0.286 * lobe(nm, 530.9, 0.0613, 0.0322),
                1.217 * lobe(nm, 437.0, 0.0845, 0.0278) + 0.681 * lobe(nm, 459.0, 0.0385, 0.0725),
            );
    }
    let rgb = DVec3::new(
        sum.dot(DVec3::new(3.2406, -1.5372, -0.4986)),
        sum.dot(DVec3::new(-0.9689, 1.8758, 0.0415)),
        sum.dot(DVec3::new(0.0557, -0.2040, 1.0570)),
    )
    .max(DVec3::ZERO);
    let own = rgb.dot(DVec3::new(0.2126, 0.7152, 0.0722)).max(1e-300);
    (rgb / own, sum.y.max(1e-300).ln())
}

/// The table of [`hot`] for the shaders, with other colours if `shown` has some.
pub fn colours(shown: impl Fn(f64) -> Option<DVec3>) -> Vec<Vec4> {
    (0..COLOURS)
        .map(|i| {
            let x = i as f64 / (COLOURS - 1) as f64;
            let kelvin = COLDEST * (HOTTEST / COLDEST).powf(x);
            let (c, l) = hot(kelvin);
            let c = shown(kelvin).unwrap_or(c);
            c.as_vec3().extend(l as f32)
        })
        .collect()
}

/// Direction and light of each star, two vectors each.
pub fn stars(turned: DMat3) -> Vec<Vec4> {
    turn_stars(&stars_of_the_sky(), turned)
}

fn turn_stars(all: &[(DVec3, Vec4)], turned: DMat3) -> Vec<Vec4> {
    all.iter()
        .flat_map(|(d, light)| [(turned * *d).as_vec3().extend(0.0), *light])
        .collect()
}

/// The same as they are in the sky (J2000). Their colours take a while.
fn stars_of_the_sky() -> Vec<(DVec3, Vec4)> {
    let (all, _) = STARS.as_chunks::<8>();
    let mut to = vec![];
    for b in all {
        let place = |i: usize| f32::from(u16::from_le_bytes([b[i], b[i + 1]])) / 32767.5 - 1.0;
        let number = |i: usize| f64::from(i16::from_le_bytes([b[i], b[i + 1]])) / 100.0;
        // The square folded into a ball: `unfold` of the viewer's stars.rs.
        let (x, y) = (place(0), place(2));
        let z = 1.0 - x.abs() - y.abs();
        let t = (-z).max(0.0);
        let d = Vec3::new(x - t.copysign(x), y - t.copysign(y), z).normalize();
        // Ballesteros 2012 for the temperature.
        let c = 0.92 * number(6).clamp(-0.4, 3.0);
        let (colour, _) = hot(4600.0 * (1.0 / (c + 1.7) + 1.0 / (c + 0.62)));
        let light = 0.9 * 10f64.powf(-0.28 * number(4));
        to.push((d.as_dvec3(), (colour * light).as_vec3().extend(0.0)));
    }
    to
}

/// The angle of the shadow's edge for an eye that hovers at `far`.
pub fn shadow(far: f64) -> f64 {
    (27f64.sqrt() * (1.0 - 2.0 / far).sqrt() / far).asin()
}

/// How the hole bends light, for an eye at `far`: see `seen_at` and `sky_fs`. Every ray
/// follows u'' = 3 u^2 - u, exact for a hole that does not turn. On several threads, because
/// an eye that comes nearer needs it for every picture.
pub fn bent(far: f64) -> Vec<f32> {
    let edge = shadow(far);
    let u0 = 1.0 / far;
    // Rays from the middle outwards, closest together at the edge of the shadow.
    let mut rays: Vec<f64> = vec![];
    let close = |k: usize, n: usize| 1e-7f64.powf(1.0 - k as f64 / n as f64);
    for k in (0..240).rev() {
        rays.push(edge * (1.0 - 0.999 * close(k, 239)));
    }
    let out = (PI - 1e-4) / edge - 1.0;
    for k in 0..900 {
        rays.push(edge * (1.0 + (1e-7f64.ln() + (out / 1e-7).ln() * k as f64 / 899.0).exp()));
    }
    let steps = 2;
    let turn = PI / (ANGLES - 1) as f64;
    let h = turn / f64::from(steps);
    let columns = 2 * (ANGLES - 1) + 1;
    // 1/r of each ray at each angle around the hole. It falls from ray to ray.
    let mut at = vec![0.0f64; rays.len() * columns];
    // Where light from the sky comes from: how far around when 1/r is 0.
    let mut skies = vec![0.0f64; rays.len()];
    let one = |psi: f64, at: &mut [f64], sky_of: &mut f64| {
        let (mut u, mut w) = (u0, u0 * (1.0 - 2.0 * u0).sqrt() * psi.cos() / psi.sin());
        let mut sky = None;
        let mut turned = 0.0;
        for own in at.iter_mut() {
            *own = u;
            for _ in 0..steps {
                if u > 0.6 || u < -0.3 {
                    // Gone. It stays in order with the others.
                    u += w.signum() * 1e-3 * (1.0 + w.abs().min(1e3));
                    continue;
                }
                let a = |u: f64| 3.0 * u * u - u;
                let (k1, l1) = (w, a(u));
                let (k2, l2) = (w + 0.5 * h * l1, a(u + 0.5 * h * k1));
                let (k3, l3) = (w + 0.5 * h * l2, a(u + 0.5 * h * k2));
                let (k4, l4) = (w + h * l3, a(u + h * k3));
                let before = u;
                u += h / 6.0 * (k1 + 2.0 * (k2 + k3) + k4);
                w += h / 6.0 * (l1 + 2.0 * (l2 + l3) + l4);
                if u < 0.0 && sky.is_none() {
                    sky = Some(turned + h * before / (before - u));
                }
                turned += h;
            }
        }
        // Beyond two half turns go on just for the sky.
        while sky.is_none() && (0.0..0.6).contains(&u) && turned < 40.0 {
            let (k1, l1) = (w, 3.0 * u * u - u);
            let (um, wm) = (u + 0.5 * h * k1, w + 0.5 * h * l1);
            let before = u;
            u += h * wm;
            w += h * (3.0 * um * um - um);
            if u < 0.0 {
                sky = Some(turned + h * before / (before - u));
            }
            turned += h;
        }
        *sky_of = sky.unwrap_or(turned);
    };
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    let part = rays.len().div_ceil(threads);
    std::thread::scope(|s| {
        let all = (rays.chunks(part))
            .zip(at.chunks_mut(part * columns))
            .zip(skies.chunks_mut(part));
        for ((rays, at), skies) in all {
            let one = &one;
            s.spawn(move || {
                for ((psi, at), sky) in rays.iter().zip(at.chunks_mut(columns)).zip(skies) {
                    one(*psi, at, sky);
                }
            });
        }
    });
    let mut table = vec![0.0f32; 2 * ANGLES * RADII + SKY];
    for half in 0..2 {
        for i in 0..ANGLES {
            let c = half * (ANGLES - 1) + i;
            let angle = c as f64 * turn;
            // From the largest 1/r down, which is from the first ray on.
            let mut k = 0;
            for j in (0..RADII).rev() {
                let v = j as f64 / (RADII - 1) as f64;
                let u = 0.5 * v * v;
                while k + 2 < rays.len() && at[(k + 1) * columns + c] > u {
                    k += 1;
                }
                let (a, b) = (at[k * columns + c], at[(k + 1) * columns + c]);
                let f = if (a - b).abs() > 1e-30 {
                    ((a - u) / (a - b)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let psi = rays[k] + (rays[k + 1] - rays[k]) * f;
                let own = if half == 0 {
                    psi - angle.sin().atan2(far * u - angle.cos())
                } else {
                    psi
                };
                table[(half * RADII + j) * ANGLES + i] = own as f32;
            }
        }
    }
    let mut k = 240;
    for i in 0..SKY {
        let x = 1e-5 * ((PI / edge) / 1e-5).powf(i as f64 / (SKY - 1) as f64);
        let psi = edge * (1.0 + x);
        while k + 2 < rays.len() && rays[k + 1] < psi {
            k += 1;
        }
        let f = ((psi - rays[k]) / (rays[k + 1] - rays[k])).clamp(0.0, 1.0);
        table[2 * ANGLES * RADII + i] = (skies[k] + (skies[k + 1] - skies[k]) * f) as f32;
    }
    table
}

struct Targets {
    size: (u32, u32),
    gas: wgpu::TextureView,
    /// Large soft pieces, with a quarter of the pixels along each side.
    soft: wgpu::TextureView,
    hdr: wgpu::TextureView,
    copies: Vec<wgpu::TextureView>,
}

pub struct Draw {
    look: wgpu::Buffer,
    table: wgpu::Buffer,
    colours: wgpu::Buffer,
    stars: wgpu::Buffer,
    all_stars: Vec<(DVec3, Vec4)>,
    night: wgpu::TextureView,
    around: wgpu::Sampler,
    galaxy: DMat3,
    smooth: wgpu::Sampler,
    gas_pipe: wgpu::RenderPipeline,
    over_pipe: wgpu::RenderPipeline,
    star_pipe: wgpu::RenderPipeline,
    sky_pipe: wgpu::RenderPipeline,
    less_pipe: wgpu::RenderPipeline,
    more_pipe: wgpu::RenderPipeline,
    film_pipe: wgpu::RenderPipeline,
    targets: Option<Targets>,
    pub volume: Option<Volume>,
    /// The distance that the table is for.
    made_for: f64,
}

fn add(src: wgpu::BlendFactor, dst: wgpu::BlendFactor) -> Option<wgpu::BlendState> {
    let one = wgpu::BlendComponent {
        src_factor: src,
        dst_factor: dst,
        operation: wgpu::BlendOperation::Add,
    };
    Some(wgpu::BlendState {
        color: one,
        alpha: one,
    })
}

/// The painted sky with its smaller copies, in halves of a float.
fn milky_way(card: &Card) -> wgpu::TextureView {
    let all = night::paint();
    let size = |wide: u32| wgpu::Extent3d {
        width: wide,
        height: wide / 2,
        depth_or_array_layers: 1,
    };
    let texture = card.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("milky way"),
        size: size(all[0].0),
        mip_level_count: all.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgb9e5Ufloat,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    for (level, (wide, picture)) in all.iter().enumerate() {
        let data: Vec<u32> = picture.iter().map(|c| shared(*c)).collect();
        card.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(&data),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * wide),
                rows_per_image: None,
            },
            size(*wide),
        );
    }
    texture.create_view(&Default::default())
}

/// Three lights in 32 bits: nine for each and one exponent for all.
fn shared(c: Vec3) -> u32 {
    let c = c.clamp(Vec3::ZERO, Vec3::splat(60_000.0));
    let most = c.max_element().max(1e-5);
    // 2^e is above the largest: its nine bits are used well.
    let e = (most.log2().floor() as i32 + 1).max(-15);
    let one = |x: f32| ((x / 2f32.powi(e - 9)).round() as u32).min(511);
    one(c.x) | one(c.y) << 9 | one(c.z) << 18 | ((e + 15) as u32) << 27
}

fn bind(
    device: &wgpu::Device,
    pipe: &wgpu::RenderPipeline,
    with: &[wgpu::BindingResource<'_>],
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
        layout: &pipe.get_bind_group_layout(0),
        entries: &entries,
    })
}

fn pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    to: &wgpu::TextureView,
    clear: bool,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: to,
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
        })],
        ..Default::default()
    })
}

impl Draw {
    pub fn new(card: &Card, out: wgpu::TextureFormat) -> Self {
        Self::under(card, out, None)
    }

    /// `night`: the painted Milky Way, from whoever has it already.
    pub fn under(card: &Card, out: wgpu::TextureFormat, night: Option<wgpu::TextureView>) -> Self {
        let device = &card.device;
        let module = card.shaders();
        let pipe = |vs: &str, fs: &str, format, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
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
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        use wgpu::BlendFactor::{One, OneMinusSrcAlpha};
        let more = add(One, One);
        let buffer = |name: &str, data: &[u8], usage| {
            let own = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(name),
                size: data.len() as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            card.queue.write_buffer(&own, 0, data);
            own
        };
        let storage = wgpu::BufferUsages::STORAGE;
        let colours = colours(|_| None);
        let first = Eye::default();
        let (turned, galaxy) = night::turned(first.round, first.above);
        let all_stars = stars_of_the_sky();
        let stars = turn_stars(&all_stars, turned);
        Self {
            look: buffer("look", &[0; size_of::<Look>()], wgpu::BufferUsages::UNIFORM),
            table: buffer(
                "bent light",
                &vec![0; 4 * (2 * ANGLES * RADII + SKY)],
                storage,
            ),
            colours: buffer("colours", bytemuck::cast_slice(&colours), storage),
            stars: buffer("stars", bytemuck::cast_slice(&stars), storage),
            all_stars,
            night: night.unwrap_or_else(|| milky_way(card)),
            around: device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: 8,
                ..Default::default()
            }),
            galaxy,
            smooth: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            gas_pipe: pipe("draw::gas_vs", "draw::gas_fs", HDR, more),
            over_pipe: pipe(
                "draw::full_vs",
                "draw::over_fs",
                HDR,
                add(One, OneMinusSrcAlpha),
            ),
            star_pipe: pipe("draw::star_vs", "draw::star_fs", HDR, more),
            sky_pipe: pipe("draw::full_vs", "draw::sky_fs", HDR, None),
            less_pipe: pipe("draw::full_vs", "draw::spread::less_fs", HDR, None),
            more_pipe: pipe(
                "draw::full_vs",
                "draw::spread::more_fs",
                HDR,
                add(wgpu::BlendFactor::Constant, One),
            ),
            film_pipe: pipe("draw::full_vs", "draw::film_fs", out, None),
            targets: None,
            volume: None,
            made_for: 0.0,
        }
    }

    /// The same, for [`Style::spread`].
    pub fn with_volume(self, card: &Card) -> Self {
        Self {
            volume: Some(Volume::new(card)),
            ..self
        }
    }

    /// The sky as the game has it (`night::as_in_the_game`).
    pub fn sky_of_the_game(&mut self, card: &Card, turn: f64, lean: f64) {
        self.sky(card, night::as_in_the_game(turn, lean));
    }

    /// The sky of the game for a star whose way is turned by this from the axes of the
    /// gas to those of the hole there.
    pub fn sky_turned(&mut self, card: &Card, way: DQuat) {
        self.sky(card, night::turned_in_the_game(way));
    }

    fn sky(&mut self, card: &Card, (turned, galaxy): (DMat3, DMat3)) {
        self.galaxy = galaxy;
        let stars = turn_stars(&self.all_stars, turned);
        card.queue
            .write_buffer(&self.stars, 0, bytemuck::cast_slice(&stars));
    }

    fn sized(&mut self, card: &Card, size: (u32, u32)) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let texture = |w: u32, h: u32| {
            card.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("light"),
                    size: wgpu::Extent3d {
                        width: w.max(1),
                        height: h.max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: HDR,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        self.targets = Some(Targets {
            size,
            gas: texture(size.0, size.1),
            soft: texture(size.0.div_ceil(4), size.1.div_ceil(4)),
            hdr: texture(size.0, size.1),
            copies: (1..=COPIES)
                .map(|k| texture(size.0 >> k, size.1 >> k))
                .collect(),
        });
    }

    /// One picture of the gas. `entropy`: of the star's gas at first; `suns`: the hole's
    /// mass; `time`: the moment that is shown, if it is close to where the gas is.
    #[allow(clippy::too_many_arguments)]
    pub fn picture(
        &mut self,
        card: &Card,
        encoder: &mut wgpu::CommandEncoder,
        gas: &Gas,
        entropy: f64,
        suns: f64,
        star: f64,
        time: f64,
        eye: &Eye,
        style: &Style,
        out: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        self.light(
            card, encoder, gas, entropy, suns, star, time, eye, style, size,
        );
        self.develop(card, encoder, style.glare, out);
    }

    /// The light of that picture, before glare and film.
    #[allow(clippy::too_many_arguments)]
    pub fn light(
        &mut self,
        card: &Card,
        encoder: &mut wgpu::CommandEncoder,
        gas: &Gas,
        entropy: f64,
        suns: f64,
        star: f64,
        time: f64,
        eye: &Eye,
        style: &Style,
        size: (u32, u32),
    ) -> wgpu::TextureView {
        self.sized(card, size);
        let View {
            eye,
            right,
            up,
            ahead,
            tan,
        } = eye.view();
        let far = eye.length();
        let e = eye / far;
        if (self.made_for - far).abs() > 1e-9 * far {
            self.made_for = far;
            card.queue
                .write_buffer(&self.table, 0, bytemuck::cast_slice(&bent(far)));
        }
        let (w, h) = (f64::from(size.0), f64::from(size.1));
        // GM/c^2 in cm, and a gram of the hole over that cubed.
        let cm = 1.476_625e5 * suns;
        let density = 1.988_41e33 * suns / cm.powi(3);
        // The star's radius and density: a ball with this exponent has 0.4242 M^(1/3) R
        // for its entropy.
        let radius = entropy / (0.4242 * star.cbrt());
        let own_density = 3.0 * star / (4.0 * PI * radius.powi(3));
        // The tones go over to those of spread gas as it spreads.
        let mut style = *style;
        if let Some(s) = style.spread {
            style.cooler = s.between(style.cooler, s.cooler);
            style.bright = s.between(style.bright, s.bright) * s.exposure(far);
            style.white = s.between(style.white, s.white);
            style.contrast = s.between(style.contrast, s.contrast);
            style.ember = s.between(style.ember, s.ember);
        }
        let style = &style;
        let white = hot(style.white).1;
        let f = |x: f64| x as f32;
        let look = Look {
            lens: Vec4::new(f(tan * w / h), f(tan), size.0 as f32, size.1 as f32),
            right: right.as_vec3().extend(f(far)),
            up: up.as_vec3().extend(f(shadow(far))),
            ahead: ahead.as_vec3().extend(f(time)),
            eye: e.as_vec3().extend(if style.shifted { 1.0 } else { 0.0 }),
            gas: Vec4::new(
                f(style.thick / star),
                f(style.cooler),
                f(style.bright),
                f(style.ember),
            ),
            more: Vec4::new(f(entropy), f(density), f(style.stars), f(style.sky)),
            tone: Vec4::new(f(style.contrast), f(white), gas.law.gamma, gas.mass),
            clock: Vec4::new(
                gas.law.longest / crate::gas::TICKS as f32,
                f(2e-3 * own_density),
                f(style.dots * (h / 1080.0).max(0.7)),
                f(style.stars),
            ),
            middle: self.galaxy.x_axis.as_vec3().extend(0.0),
            along: self.galaxy.y_axis.as_vec3().extend(0.0),
            north: self.galaxy.z_axis.as_vec3().extend(0.0),
        };
        card.queue
            .write_buffer(&self.look, 0, bytemuck::bytes_of(&look));
        let t = self.targets.as_ref().expect("made above");
        let bind = |pipe: &wgpu::RenderPipeline, with: &[wgpu::BindingResource<'_>]| {
            bind(&card.device, pipe, with)
        };
        use wgpu::BindingResource::{Sampler, TextureView};
        let mut volume = self.volume.as_mut().zip(style.spread);
        if let Some((volume, spread)) = &mut volume {
            let seen = Seen {
                look: &self.look,
                table: &self.table,
                colours: &self.colours,
            };
            volume.draw(card, encoder, gas, &seen, star, style.thick, spread, size);
        } else {
            let with = [
                self.look.as_entire_binding(),
                self.table.as_entire_binding(),
                self.colours.as_entire_binding(),
                gas.place.as_entire_binding(),
                gas.guess.as_entire_binding(),
                gas.dense.as_entire_binding(),
                gas.clock.as_entire_binding(),
            ];
            let group = bind(&self.gas_pipe, &with);
            for (to, which) in [(&t.gas, 0..6), (&t.soft, 6..12)] {
                let mut p = pass(encoder, to, true);
                p.set_pipeline(&self.gas_pipe);
                p.set_bind_group(0, &group, &[]);
                p.draw(which, 0..2 * gas.count);
            }
        }
        {
            let sky = bind(
                &self.sky_pipe,
                &[
                    self.look.as_entire_binding(),
                    self.table.as_entire_binding(),
                    TextureView(&self.night),
                    Sampler(&self.around),
                ],
            );
            let stars = bind(
                &self.star_pipe,
                &[
                    self.look.as_entire_binding(),
                    self.table.as_entire_binding(),
                    self.stars.as_entire_binding(),
                ],
            );
            let over = bind(
                &self.over_pipe,
                &[
                    TextureView(&t.gas),
                    Sampler(&self.smooth),
                    self.look.as_entire_binding(),
                    TextureView(&t.soft),
                ],
            );
            let mut p = pass(encoder, &t.hdr, true);
            p.set_pipeline(&self.sky_pipe);
            p.set_bind_group(0, &sky, &[]);
            p.draw(0..3, 0..1);
            p.set_pipeline(&self.star_pipe);
            p.set_bind_group(0, &stars, &[]);
            p.draw(0..6, 0..2 * self.all_stars.len() as u32);
            if let Some((volume, _)) = volume {
                volume.join(card, &mut p, &self.look);
            } else {
                p.set_pipeline(&self.over_pipe);
                p.set_bind_group(0, &over, &[]);
                p.draw(0..3, 0..1);
            }
        }
        t.hdr.clone()
    }

    /// Glare and film: from the light to the screen.
    pub fn develop(
        &self,
        card: &Card,
        encoder: &mut wgpu::CommandEncoder,
        glare: f64,
        out: &wgpu::TextureView,
    ) {
        use wgpu::BindingResource::{Sampler, TextureView};
        let t = self.targets.as_ref().expect("there was light");
        let bind = |pipe: &wgpu::RenderPipeline, with: &[wgpu::BindingResource<'_>]| {
            bind(&card.device, pipe, with)
        };
        let mut from = &t.hdr;
        for c in &t.copies {
            let group = bind(&self.less_pipe, &[TextureView(from), Sampler(&self.smooth)]);
            let mut p = pass(encoder, c, true);
            p.set_pipeline(&self.less_pipe);
            p.set_bind_group(0, &group, &[]);
            p.draw(0..3, 0..1);
            from = c;
        }
        // `more_fs` gives 0.62 of the smaller copy; the constant says how much is added.
        let all: Vec<_> = std::iter::once(&t.hdr).chain(&t.copies).collect();
        for k in (0..COPIES).rev() {
            let (to, from) = (all[k], all[k + 1]);
            let group = bind(&self.more_pipe, &[TextureView(from), Sampler(&self.smooth)]);
            let mut p = pass(encoder, to, false);
            p.set_pipeline(&self.more_pipe);
            p.set_bind_group(0, &group, &[]);
            let share = if k == 0 { 0.12 * glare } else { 1.0 };
            p.set_blend_constant(wgpu::Color {
                r: share,
                g: share,
                b: share,
                a: share,
            });
            p.draw(0..3, 0..1);
        }
        let group = bind(&self.film_pipe, &[TextureView(&t.hdr)]);
        let mut p = pass(encoder, out, true);
        p.set_pipeline(&self.film_pipe);
        p.set_bind_group(0, &group, &[]);
        p.draw(0..3, 0..1);
    }
}
