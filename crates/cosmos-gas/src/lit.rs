//! The picture of a planet at its star, host side. What each shader does is said in
//! `shaders/cosmos-gas/src/lit.rs`. The star itself is the game's (`sun.rs`).

use crate::card::Card;
use crate::draw::{colours, hot, stars};
use crate::gas::{Gas, Pieces, TICKS};
use crate::sun::{Depth, Grade, Pipes, SUN_RADIUS, Screen, Seen, Spread, Star, Sun, View, endless};
use glam::{DMat3, DQuat, DVec3, Vec3, Vec4};

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const NEAR: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// Where the eye is and where it looks. Lengths in radii of the star.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    /// From the star's middle.
    pub far: f64,
    /// Degrees around the star, and above the plane of the planet's way.
    pub round: f64,
    pub above: f64,
    /// Where in the picture the star is: degrees to the right and up.
    pub aside: (f64, f64),
    /// The field of view, up, in degrees.
    pub open: f64,
    /// The picture is turned by so many degrees.
    pub tilt: f64,
}

impl Default for Eye {
    fn default() -> Self {
        Self {
            far: 5.2,
            round: -60.0,
            above: 24.0,
            aside: (0.0, 0.0),
            open: 42.0,
            tilt: 0.0,
        }
    }
}

/// How the gas is shown. All of this is a choice, not physics.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    /// How much light the star's mass on a unit of surface would hold back.
    pub thick: f64,
    /// How many times cooler than it is hot gas is shown.
    pub cooler: f64,
    /// How strongly its light grows with the heat, over how it really does.
    pub contrast: f64,
    pub bright: f64,
    /// Light of gas that the star shines on.
    pub shone: f64,
    /// Brightness of the star, and whether it is seen through a filter (0) or as by eye.
    pub star: f64,
    pub by_eye: f64,
    pub sky: f64,
    /// How deep one sees into the star.
    pub deep: f64,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            thick: 900.0,
            cooler: 45.0,
            contrast: 0.8,
            bright: 1.8,
            shone: 4.2,
            star: 0.9,
            by_eye: 0.0,
            sky: 3.0,
            deep: 0.03,
        }
    }
}

#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Lit {
    right: Vec4,
    up: Vec4,
    ahead: Vec4,
    eye: Vec4,
    size: Vec4,
    gas: Vec4,
    more: Vec4,
    tone: Vec4,
    own: Vec4,
}

struct Targets {
    size: (u32, u32),
    hdr: wgpu::TextureView,
    depth: wgpu::TextureView,
    front: wgpu::TextureView,
    gas: wgpu::TextureView,
    soft: wgpu::TextureView,
}

pub struct Scene {
    look: wgpu::Buffer,
    colours: wgpu::Buffer,
    dye: wgpu::Buffer,
    stars: wgpu::Buffer,
    many_stars: u32,
    smooth: wgpu::Sampler,
    sky_pipe: wgpu::RenderPipeline,
    front_pipe: wgpu::RenderPipeline,
    puff_pipe: wgpu::RenderPipeline,
    over_pipe: wgpu::RenderPipeline,
    pipes: Pipes,
    pub sun: Sun,
    spread: Spread,
    screen: Screen,
    targets: Option<Targets>,
    /// Pieces of the planet, and the entropies of both gases at first.
    of_planet: u32,
    entropy: (f64, f64),
}

/// Kelvin of gas with one GM/R of heat in each unit of mass: 3/2 k T / (0.6 m_H).
pub const KELVIN: f64 = 9.25e6;

/// The colour of hot gas, by the rule of the star's own picture: as through a filter, in
/// which the star is orange and what is hotter goes to white.
fn as_the_star(kelvin: f64) -> Option<DVec3> {
    let c = crate::sun::shown(kelvin, 5772.0, false);
    Some(c / c.dot(DVec3::new(0.2126, 0.7152, 0.0722)).max(1e-300))
}

/// The colour of a planet like Jupiter at a height above its equator (-1 to 1): pale
/// zones and brown belts. Made up; in the simulation it is only a dye.
fn band(z: f64) -> Vec3 {
    let zone = Vec3::new(0.90, 0.72, 0.52);
    let belt = Vec3::new(0.50, 0.24, 0.12);
    let pole = Vec3::new(0.42, 0.33, 0.28);
    let lat = z.clamp(-1.0, 1.0).asin();
    let wave = (lat * 11.0 + 0.9 * (lat * 3.0 + 0.6).sin()).sin();
    let t = (0.5 + 0.9 * wave).clamp(0.0, 1.0) as f32;
    let far = ((lat.abs() - 0.75) / 0.5).clamp(0.0, 1.0) as f32;
    belt.lerp(zone, t).lerp(pole, far)
}

/// Those of every piece of a planet around 0, in the order of their numbers, then of
/// `others` pieces of the star.
pub fn dyed(planet: &Pieces, others: usize) -> Vec<Vec4> {
    let wide = planet
        .place
        .iter()
        .map(|p| p.truncate().length())
        .fold(0.0, f32::max)
        .max(1e-9);
    planet
        .place
        .iter()
        .map(|p| {
            // What lies deep has the colour of what lies above it.
            let r = p.truncate().length().max(1e-9);
            let z = f64::from(p.z / r) * f64::from((r / wide).min(1.0)).powf(0.15);
            band(z).extend(0.0)
        })
        .chain(std::iter::repeat_n(Vec4::ONE, others))
        .collect()
}

impl Scene {
    pub fn new(
        card: &Card,
        out: wgpu::TextureFormat,
        planet: &Pieces,
        others: usize,
        entropy: (f64, f64),
        fine: bool,
    ) -> Self {
        let device = &card.device;
        let module = card.shaders();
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
        let pipe = |vs: &str, fs: &str, format, blend, depth: bool| {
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
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: depth.then(|| wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::Always),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let add = blend(One, wgpu::BlendOperation::Add);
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
        let sky = stars(DMat3::from_rotation_x(0.4));
        let depth = Depth {
            format: DEPTH,
            compare: wgpu::CompareFunction::GreaterEqual,
        };
        let pipes = Pipes::new(device, &card.queue, HDR, depth);
        let grade = if fine { Grade::FINE } else { pipes.grade() };
        let mut star = Star::sun();
        // Flares of its own would be taken for the planet's work.
        star.flares = false;
        let mut sun = Sun::new(device, &card.queue, &pipes, star, grade);
        if fine {
            sun.wait(device, &card.queue, &pipes);
        }
        Self {
            look: buffer("lit", &[0; size_of::<Lit>()], wgpu::BufferUsages::UNIFORM),
            colours: buffer(
                "colours",
                bytemuck::cast_slice(&colours(as_the_star)),
                storage,
            ),
            dye: buffer("dye", bytemuck::cast_slice(&dyed(planet, others)), storage),
            many_stars: sky.len() as u32 / 2,
            stars: buffer("stars", bytemuck::cast_slice(&sky), storage),
            smooth: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            sky_pipe: pipe("lit::sky_vs", "draw::star_fs", HDR, add, true),
            front_pipe: pipe(
                "lit::front_vs",
                "lit::front_fs",
                NEAR,
                blend(One, wgpu::BlendOperation::Max),
                false,
            ),
            puff_pipe: pipe("lit::puff_vs", "lit::puff_fs", HDR, add, false),
            over_pipe: pipe(
                "draw::full_vs",
                "lit::over_fs",
                HDR,
                blend(OneMinusSrcAlpha, wgpu::BlendOperation::Add),
                false,
            ),
            screen: Screen::new(device, &pipes, out),
            pipes,
            sun,
            spread: Spread::default(),
            targets: None,
            of_planet: planet.place.len() as u32,
            entropy,
        }
    }

    fn sized(&mut self, card: &Card, size: (u32, u32)) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let texture = |w: u32, h: u32, format| {
            card.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("lit"),
                    size: wgpu::Extent3d {
                        width: w.max(1),
                        height: h.max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        self.targets = Some(Targets {
            size,
            hdr: texture(size.0, size.1, HDR),
            depth: texture(size.0, size.1, DEPTH),
            front: texture(size.0, size.1, NEAR),
            gas: texture(size.0, size.1, HDR),
            soft: texture(size.0.div_ceil(4), size.1.div_ceil(4), HDR),
        });
    }

    /// One picture. `time`: the moment that is shown, if it is close to where the gas is;
    /// `minutes`: the time on the star's surface.
    #[allow(clippy::too_many_arguments)]
    pub fn picture(
        &mut self,
        card: &Card,
        encoder: &mut wgpu::CommandEncoder,
        gas: &Gas,
        time: f64,
        minutes: f64,
        eye: &Eye,
        style: &Style,
        out: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        self.sized(card, size);
        let (device, queue) = (&card.device, &card.queue);
        let (sa, ca) = eye.above.to_radians().sin_cos();
        let (sr, cr) = eye.round.to_radians().sin_cos();
        let e = DVec3::new(ca * cr, ca * sr, sa);
        let right = DVec3::new(-sr, cr, 0.0);
        let up = e.cross(right);
        let (x, y) = (
            eye.aside.0.to_radians().tan(),
            eye.aside.1.to_radians().tan(),
        );
        let ahead = (-e - right * x - up * y).normalize();
        let right = ahead.cross(up).normalize();
        let roll = DQuat::from_axis_angle(ahead, eye.tilt.to_radians());
        let right = roll * right;
        let up = right.cross(ahead);
        let tan = (0.5 * eye.open.to_radians()).tan();
        let tan = [tan * f64::from(size.0) / f64::from(size.1), tan];
        let f = |x: f64| x as f32;
        let own = {
            let c = crate::sun::shown(5772.0, 5772.0, style.by_eye > 0.5);
            c / c.max_element()
        };
        let look = Lit {
            right: right.as_vec3().extend(f(tan[0])),
            up: up.as_vec3().extend(f(tan[1])),
            ahead: ahead.as_vec3().extend(f(time)),
            eye: (e * eye.far)
                .as_vec3()
                .extend(gas.law.longest / TICKS as f32),
            size: Vec4::new(
                size.0 as f32,
                size.1 as f32,
                self.of_planet as f32,
                gas.mass,
            ),
            gas: Vec4::new(
                f(style.thick),
                f(KELVIN / style.cooler),
                f(style.contrast),
                f(style.bright),
            ),
            more: Vec4::new(
                f(self.entropy.0),
                f(self.entropy.1),
                f(style.shone),
                f(style.sky),
            ),
            tone: Vec4::new(f(hot(5772.0).1), gas.law.gamma, f(style.deep), 1.0),
            own: own.as_vec3().extend(0.0),
        };
        queue.write_buffer(&self.look, 0, bytemuck::bytes_of(&look));
        let near = (0.02 * (eye.far - 1.0).min(1.0) * SUN_RADIUS).max(0.1);
        let view = View {
            right,
            up,
            tan,
            size,
            clip: endless(right, up, tan, near),
            unit: 1.0,
        };
        let seen = Seen {
            view: &view,
            middle: -e * eye.far * SUN_RADIUS,
            turn: DQuat::IDENTITY,
            minutes,
            eye: style.by_eye,
            light: Some(style.star),
            outshine: 0.4,
        };
        self.sun.prepare(device, queue, encoder, &self.pipes, &seen);

        let t = self.targets.as_ref().expect("made above");
        let bind = |pipe: &wgpu::RenderPipeline, set, with: &[wgpu::BindingResource<'_>]| {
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
                layout: &pipe.get_bind_group_layout(set),
                entries: &entries,
            })
        };
        fn pass<'a>(
            encoder: &'a mut wgpu::CommandEncoder,
            to: &wgpu::TextureView,
            clear: bool,
            depth: Option<&wgpu::TextureView>,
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
                depth_stencil_attachment: depth.map(|view| {
                    wgpu::RenderPassDepthStencilAttachment {
                        view,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(0.0),
                            store: wgpu::StoreOp::Discard,
                        }),
                        stencil_ops: None,
                    }
                }),
                ..Default::default()
            })
        }
        use wgpu::BindingResource::{Sampler, TextureView};
        {
            let sky = bind(
                &self.sky_pipe,
                0,
                &[
                    self.look.as_entire_binding(),
                    self.stars.as_entire_binding(),
                ],
            );
            let mut p = pass(encoder, &t.hdr, true, Some(&t.depth));
            p.set_pipeline(&self.sky_pipe);
            p.set_bind_group(0, &sky, &[]);
            p.draw(0..6, 0..self.many_stars);
            self.sun.draw(&self.pipes, &mut p);
        }
        {
            let group = bind(
                &self.front_pipe,
                0,
                &[
                    self.look.as_entire_binding(),
                    gas.place.as_entire_binding(),
                    gas.guess.as_entire_binding(),
                    gas.clock.as_entire_binding(),
                    gas.state.as_entire_binding(),
                ],
            );
            let mut p = pass(encoder, &t.front, true, None);
            p.set_pipeline(&self.front_pipe);
            p.set_bind_group(0, &group, &[]);
            p.draw(0..6, 0..gas.count);
        }
        {
            let group = bind(
                &self.puff_pipe,
                0,
                &[
                    self.look.as_entire_binding(),
                    gas.place.as_entire_binding(),
                    gas.guess.as_entire_binding(),
                    gas.clock.as_entire_binding(),
                    gas.state.as_entire_binding(),
                    self.colours.as_entire_binding(),
                    gas.dense.as_entire_binding(),
                    gas.lean.as_entire_binding(),
                    self.dye.as_entire_binding(),
                ],
            );
            let front = bind(&self.puff_pipe, 1, &[TextureView(&t.front)]);
            for (to, which) in [(&t.gas, 0..6), (&t.soft, 6..12)] {
                let mut p = pass(encoder, to, true, None);
                p.set_pipeline(&self.puff_pipe);
                p.set_bind_group(0, &group, &[]);
                p.set_bind_group(1, &front, &[]);
                p.draw(which, 0..gas.count);
            }
        }
        {
            let over = bind(
                &self.over_pipe,
                0,
                &[
                    self.look.as_entire_binding(),
                    TextureView(&t.gas),
                    TextureView(&t.soft),
                    Sampler(&self.smooth),
                ],
            );
            let mut p = pass(encoder, &t.hdr, false, None);
            p.set_pipeline(&self.over_pipe);
            p.set_bind_group(0, &over, &[]);
            p.draw(0..3, 0..1);
        }
        self.spread
            .encode(device, encoder, &self.pipes, &t.hdr, size);
        self.screen
            .encode(device, encoder, &self.pipes, &t.hdr, out);
    }
}
