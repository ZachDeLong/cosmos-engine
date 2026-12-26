//! Scene renderer. Every pipeline uses the Rust-GPU shaders in
//! `shaders/cosmos-draw`; ring sprites read the simulation's own storage
//! buffers each frame (no copy, no read-back). A large ring has drawn itself
//! into an image of counters instead (`cosmos_gpu::compact`), which is added
//! to the scene.
//!
//! Passes: HDR scene (stars, then what a place puts before them: for the ring
//! planet and moon impostors with depth, moon orbits, additive ring sprites,
//! impacts; for a flight `flight_draw`) → tone map to the surface → HUD. GPU time for the
//! scene and tone-map passes comes from timestamp queries read back a few
//! frames later without blocking.

use cosmos_core::scenario::{RING_R_MAX, RING_R_MIN};
use cosmos_gpu::render::DRAW_SPV;
use cosmos_reference::moons::MAX_MOONS;
use flight_draw::FlightPass;
use glam::{Mat3, Mat4, Vec3};
use impact::ImpactPass;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

// Here and not in `main.rs`: `examples/scale_ceiling.rs` includes this file.
#[path = "beside.rs"]
pub mod beside;
#[path = "flight.rs"]
pub mod flight;
#[path = "flight_draw.rs"]
pub mod flight_draw;
#[path = "harmonics.rs"]
pub mod harmonics;
#[path = "impact.rs"]
pub mod impact;
#[path = "noise.rs"]
pub mod noise;
#[path = "planet_draw.rs"]
pub mod planet_draw;
#[path = "planet_map.rs"]
pub mod planet_map;
#[path = "ring_draw.rs"]
pub mod ring_draw;
#[path = "ring_map.rs"]
pub mod ring_map;
#[path = "stars.rs"]
pub mod stars;
#[path = "thrown.rs"]
pub mod thrown;

pub const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Depth of what is infinitely far away; close by it is 1. The ring patch has it
/// the same way, so that all of them can draw into one picture (ADR-054).
const FAR: f32 = 0.0;
pub const ORBIT_POINTS: usize = 512;
const QUERY_SLOTS: usize = 4;
/// Towards the sun, in world space (z is the ring's normal). Decoration: from
/// the starting view it lights the planet from the left, low over the ring.
const SUN: Vec3 = Vec3::new(0.03, -0.95, 0.21);

/// The ring's colours by density. Decoration: nothing here is simulated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Saturn,
    Ice,
    Grey,
    /// The asteroid belt (`belt_mode`), not to choose for a ring.
    Belt,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::Saturn, Theme::Ice, Theme::Grey];

    pub fn name(self) -> &'static str {
        match self {
            Theme::Saturn => "Saturn",
            Theme::Ice => "Ice",
            Theme::Grey => "Grey",
            Theme::Belt => "Belt",
        }
    }

    pub fn parse(s: &str) -> Option<Theme> {
        Theme::ALL
            .into_iter()
            .find(|t| t.name().eq_ignore_ascii_case(s))
    }

    /// Linear colour at the ring's starting inner and outer edge. Both have
    /// the same luminance, so only the density changes the brightness.
    pub fn ring(self) -> [Vec3; 2] {
        let ends = match self {
            Theme::Saturn => [Vec3::new(1.0, 0.62, 0.34), Vec3::new(1.0, 0.82, 0.58)],
            Theme::Ice => [Vec3::new(0.34, 0.62, 1.0), Vec3::new(0.70, 0.90, 1.0)],
            Theme::Grey => [Vec3::new(0.86, 0.89, 1.0); 2],
            Theme::Belt => [Vec3::new(1.0, 0.80, 0.56); 2],
        };
        ends.map(|c| c * (0.892 / luminance(c)))
    }

    /// Linear colour of tracers that passed close to a moved moon (ADR-038).
    /// It marks unreliable paths, so it has to stand out from [`Theme::ring`].
    pub fn mark(self) -> Vec3 {
        match self {
            Theme::Saturn => Vec3::new(0.16, 0.62, 1.45),
            Theme::Ice => Vec3::new(1.35, 0.50, 0.14),
            Theme::Grey => Vec3::new(1.0, 0.56, 0.30),
            // What is no longer bound to the Sun.
            Theme::Belt => Vec3::new(0.50, 0.72, 1.0),
        }
    }
}

/// Relative luminance of a linear sRGB colour.
fn luminance(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

/// Host mirror of the shader `Frame` uniform (std140, 256 bytes).
#[derive(Clone, Copy, Debug)]
pub struct FrameUniform {
    pub view_proj: Mat4,
    pub right: Vec3,
    pub up: Vec3,
    pub viewport: [f32; 2],
    pub sprite_px: f32,
    pub tau: f32,
    pub intensity: f32,
    pub color_mode: f32,
    pub color_gain: f32,
    pub exposure: f32,
    pub line: [f32; 4],
    /// Light per counter unit of a large ring's image.
    pub light: f32,
}

/// Where a picture goes.
pub struct Onto<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub view: &'a wgpu::TextureView,
    pub size: (u32, u32),
}

/// What the ring is drawn from.
pub enum RingSource<'a> {
    /// Position and velocity buffers and the tracer count: one sprite each.
    Sprites([wgpu::BufferBinding<'a>; 2], u32),
    /// The light counters of a large ring, already drawn for this view.
    Light(wgpu::BufferBinding<'a>),
}

/// What [`Renderer::encode_saturn`] draws the ring from.
pub struct SaturnRing<'a> {
    pub grains: ring_draw::Grains,
    /// The counters that its particles are in.
    pub image: wgpu::BufferBinding<'a>,
    /// Those of the asteroids, if they are to be seen.
    pub dust: Option<wgpu::BufferBinding<'a>>,
    /// The ring's own axes along the ecliptic.
    pub axes: [glam::DVec3; 3],
    pub show_orbit: bool,
}

impl FrameUniform {
    /// Where the camera is: the point that projects to zero across, up and in
    /// depth from the eye.
    fn eye(&self) -> Vec3 {
        let vp = self.view_proj.as_dmat4();
        let rows = [0, 1, 3].map(|i| vp.row(i));
        let m = glam::DMat3::from_cols_array_2d(&rows.map(|r| r.truncate().to_array()));
        let at = glam::DVec3::from_array(rows.map(|r| -r.w));
        (m.transpose().inverse() * at).as_vec3()
    }

    /// The same view in the axes of the sky, which `sky` turns to.
    fn turned(&self, sky: Mat3) -> Self {
        Self {
            view_proj: self.view_proj * Mat4::from_mat3(sky.transpose()),
            right: sky * self.right,
            up: sky * self.up,
            ..*self
        }
    }

    fn bytes(&self, planet_radius: f32, theme: Theme, tint: bool, turn: f32) -> Vec<u8> {
        // Tangents of half the field of view, from the projection's scale.
        let tan = |row: usize| self.view_proj.row(row).truncate().length_recip();
        let sun = glam::Quat::from_rotation_z(turn) * SUN.normalize();
        let mut f = Vec::with_capacity(64);
        f.extend_from_slice(&self.view_proj.to_cols_array());
        f.extend_from_slice(&[self.right.x, self.right.y, self.right.z, tan(0)]);
        f.extend_from_slice(&[self.up.x, self.up.y, self.up.z, tan(1)]);
        f.extend_from_slice(&[self.viewport[0], self.viewport[1], self.sprite_px, self.tau]);
        f.extend_from_slice(&[
            self.intensity,
            self.color_mode,
            self.color_gain,
            self.exposure,
        ]);
        f.extend_from_slice(&self.line);
        f.extend_from_slice(&[self.light, RING_R_MIN as f32, RING_R_MAX as f32, 0.0]);
        let eye = self.eye();
        f.extend_from_slice(&[eye.x, eye.y, eye.z, planet_radius]);
        f.extend_from_slice(&[sun.x, sun.y, sun.z, turn]);
        let [inner, outer] = theme.ring();
        let hide = !tint as u32 as f32;
        for (c, w) in [(inner, 0.0), (outer, 0.0), (theme.mark(), hide)] {
            f.extend_from_slice(&[c.x, c.y, c.z, w]);
        }
        f.iter().flat_map(|x| x.to_le_bytes()).collect()
    }
}

struct Targets {
    hdr: wgpu::TextureView,
    depth: wgpu::TextureView,
    tone_bind: wgpu::BindGroup,
    size: (u32, u32),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SlotState {
    Free,
    /// Copy recorded in this frame's encoder.
    Encoded,
    /// `map_async` requested after submit.
    Mapping,
}

struct QuerySlot {
    readback: wgpu::Buffer,
    ready: Arc<AtomicBool>,
    state: SlotState,
}

pub struct Renderer {
    pub theme: Theme,
    /// Tell tracers that passed close to a moon apart by colour.
    pub tint: bool,
    /// Draw the planet and the moons.
    pub bodies: bool,
    /// How far the view has turned with a moon in radians.
    pub turn: f32,
    /// What moons that hit something leave to draw.
    pub impacts: ImpactPass,
    flight: FlightPass,
    /// Radius of the planet's disc, from [`Renderer::set_discs`].
    planet_radius: f32,
    /// How many discs and orbits there are to draw.
    disc_count: u32,
    /// The moon that has a line around it. Set it before [`Self::set_moons`].
    pub line: thrown::Line,
    /// The moons of them with their faces, from [`Renderer::set_moons`].
    moons: Vec<flight::Thing>,
    orbit_count: u32,
    uniform: wgpu::Buffer,
    /// The same for the sky and its stars, in their own axes.
    sky_uniform: wgpu::Buffer,
    discs: wgpu::Buffer,
    orbit: wgpu::Buffer,
    ring_layout: wgpu::BindGroupLayout,
    ring_pipe: wgpu::RenderPipeline,
    light_layout: wgpu::BindGroupLayout,
    light_pipe: wgpu::RenderPipeline,
    disc_bind: wgpu::BindGroup,
    sky_bind: wgpu::BindGroup,
    sky_pipe: wgpu::RenderPipeline,
    star_bind: wgpu::BindGroup,
    star_pipe: wgpu::RenderPipeline,
    star_count: u32,
    disc_pipe: wgpu::RenderPipeline,
    halo_pipe: wgpu::RenderPipeline,
    line_bind: wgpu::BindGroup,
    line_pipe: wgpu::RenderPipeline,
    tone_layout: wgpu::BindGroupLayout,
    tone_pipe: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    targets: Option<Targets>,
    queries: Option<(wgpu::QuerySet, wgpu::Buffer)>,
    slots: Vec<QuerySlot>,
    slot: usize,
    period_ns: f32,
    /// Most recent GPU time of scene + tone-map passes, in ms.
    pub gpu_render_ms: Option<f64>,
}

fn storage_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn uniform_entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 2,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

#[allow(clippy::too_many_arguments)]
fn pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::BindGroupLayout,
    vs: &str,
    fs: &str,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
    topology: wgpu::PrimitiveTopology,
    depth: Option<(bool, wgpu::CompareFunction)>,
) -> wgpu::RenderPipeline {
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(vs),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(vs),
        layout: Some(&pl),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vs),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology,
            ..Default::default()
        },
        depth_stencil: depth.map(|(write, compare)| wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// What brings the light of a picture to the screen's colours.
fn tone_pipe(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let tri = wgpu::PrimitiveTopology::TriangleList;
    pipeline(
        device, module, layout, "tone_vs", "tone_fs", format, None, tri, None,
    )
}

impl Renderer {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_format: wgpu::TextureFormat,
    ) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cosmos-draw (rust-gpu)"),
            source: wgpu::util::make_spirv(DRAW_SPV),
        });
        let buf = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let frame = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let uniform = buf("frame", 256, frame);
        let sky_uniform = buf("sky frame", 256, frame);
        let sto = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        let discs = buf("discs", (2 * (1 + MAX_MOONS) * 16) as u64, sto);
        let orbit = buf("orbits", (MAX_MOONS * ORBIT_POINTS * 16) as u64, sto);

        let ring_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ring"),
            entries: &[storage_entry(0), storage_entry(1), uniform_entry()],
        });
        let one_storage = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("storage+frame"),
            entries: &[storage_entry(0), uniform_entry()],
        });
        let light_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ring light"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ..storage_entry(0)
                },
                uniform_entry(),
            ],
        });
        let tone_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tone"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                uniform_entry(),
            ],
        });
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let tri = wgpu::PrimitiveTopology::TriangleList;
        let ring_pipe = pipeline(
            device,
            &module,
            &ring_layout,
            "ring_vs",
            "ring_fs",
            HDR_FORMAT,
            Some(additive),
            tri,
            Some((false, wgpu::CompareFunction::GreaterEqual)),
        );
        // The ring was left out where the planet or a moon hides it.
        let light_pipe = pipeline(
            device,
            &module,
            &light_layout,
            "tone_vs",
            "light_fs",
            HDR_FORMAT,
            Some(additive),
            tri,
            Some((false, wgpu::CompareFunction::Always)),
        );
        // Covers every pixel, so it also clears the image.
        let sky_pipe = pipeline(
            device,
            &module,
            &one_storage,
            "tone_vs",
            "sky_fs",
            HDR_FORMAT,
            None,
            tri,
            Some((false, wgpu::CompareFunction::Always)),
        );
        let star_pipe = pipeline(
            device,
            &module,
            &one_storage,
            "star_vs",
            "star_fs",
            HDR_FORMAT,
            Some(additive),
            tri,
            Some((false, wgpu::CompareFunction::Always)),
        );
        let disc_pipe = pipeline(
            device,
            &module,
            &one_storage,
            "disc_vs",
            "disc_fs",
            HDR_FORMAT,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            tri,
            Some((true, wgpu::CompareFunction::Greater)),
        );
        let halo_pipe = pipeline(
            device,
            &module,
            &one_storage,
            "disc_vs",
            "halo_fs",
            HDR_FORMAT,
            Some(additive),
            tri,
            Some((false, wgpu::CompareFunction::GreaterEqual)),
        );
        let line_pipe = pipeline(
            device,
            &module,
            &one_storage,
            "line_vs",
            "line_fs",
            HDR_FORMAT,
            Some(additive),
            wgpu::PrimitiveTopology::LineStrip,
            Some((false, wgpu::CompareFunction::GreaterEqual)),
        );
        let tone_pipe = tone_pipe(device, &module, &tone_layout, surface_format);
        let impacts = ImpactPass::new(device, &module);
        let flight = FlightPass::new((device, queue), &module, &uniform, additive);
        let bind = |buffer: &wgpu::Buffer, uniform: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &one_storage,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: uniform.as_entire_binding(),
                    },
                ],
            })
        };
        let disc_bind = bind(&discs, &uniform);
        let sky_bind = bind(&discs, &sky_uniform);
        let line_bind = bind(&orbit, &uniform);
        let sky = stars::instances();
        let words = sky.as_flattened().iter();
        let star_data: Vec<u8> = words.flat_map(|x| x.to_le_bytes()).collect();
        let star_buf = buf("stars", star_data.len() as u64, sto);
        queue.write_buffer(&star_buf, 0, &star_data);
        let star_bind = bind(&star_buf, &sky_uniform);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let queries = device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY)
            .then(|| {
                let set = device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("render timestamps"),
                    ty: wgpu::QueryType::Timestamp,
                    count: 2,
                });
                let resolve = buf(
                    "timestamp resolve",
                    16,
                    wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                );
                (set, resolve)
            });
        let slots = (0..QUERY_SLOTS)
            .map(|_| QuerySlot {
                readback: buf(
                    "timestamp readback",
                    16,
                    wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                ),
                ready: Arc::new(AtomicBool::new(false)),
                state: SlotState::Free,
            })
            .collect();
        Self {
            theme: Theme::default(),
            tint: true,
            bodies: true,
            turn: 0.0,
            impacts,
            flight,
            planet_radius: 0.0,
            disc_count: 0,
            line: None,
            moons: vec![],
            orbit_count: 0,
            uniform,
            sky_uniform,
            discs,
            orbit,
            ring_layout,
            ring_pipe,
            light_layout,
            light_pipe,
            disc_bind,
            sky_bind,
            sky_pipe,
            star_bind,
            star_pipe,
            star_count: sky.len() as u32,
            disc_pipe,
            halo_pipe,
            line_bind,
            line_pipe,
            tone_layout,
            tone_pipe,
            sampler,
            targets: None,
            queries,
            slots,
            slot: 0,
            period_ns: queue.get_timestamp_period(),
            gpu_render_ms: None,
        }
    }

    fn ensure_targets(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let tex = |format, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let hdr = tex(
            HDR_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let depth = tex(DEPTH_FORMAT, wgpu::TextureUsages::RENDER_ATTACHMENT);
        let tone_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tone"),
            layout: &self.tone_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&hdr),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.uniform.as_entire_binding(),
                },
            ],
        });
        self.targets = Some(Targets {
            hdr,
            depth,
            tone_bind,
            size,
        });
    }

    /// Upload the moons' orbits (planet-centred, world units):
    /// [`ORBIT_POINTS`] points of one, then of the next. A shorter list is one
    /// orbit, repeated.
    pub fn set_orbit(&mut self, queue: &wgpu::Queue, points: &[[f32; 3]]) {
        self.orbit_count = points.len().div_ceil(ORBIT_POINTS).min(MAX_MOONS) as u32;
        let words = self.orbit_count as usize * ORBIT_POINTS;
        let data: Vec<u8> = points
            .iter()
            .cycle()
            .take(words)
            .flat_map(|p| [p[0], p[1], p[2], 1.0])
            .flat_map(f32::to_le_bytes)
            .collect();
        queue.write_buffer(&self.orbit, 0, &data);
    }

    /// The planet and up to [`MAX_MOONS`] moons: (centre, radius, colour).
    pub fn set_discs(&mut self, queue: &wgpu::Queue, discs: &[([f32; 3], f32, [f32; 3])]) {
        assert!((1..=1 + MAX_MOONS).contains(&discs.len()));
        self.planet_radius = discs[0].1;
        self.disc_count = discs.len() as u32;
        self.moons.clear();
        let mut data = Vec::new();
        for (c, r, col) in discs {
            for v in [c[0], c[1], c[2], *r, col[0], col[1], col[2], 0.0] {
                data.extend_from_slice(&v.to_le_bytes());
            }
        }
        queue.write_buffer(&self.discs, 0, &data);
    }

    /// Towards the Sun, in the axes of the ring's window.
    pub fn sun(&self) -> Vec3 {
        glam::Quat::from_rotation_z(self.turn) * SUN.normalize()
    }

    /// The moons among the discs, in the same order, with what they look like. Call it after
    /// [`Self::set_discs`]: without it, and until their maps are there, they are plain.
    pub fn set_moons(&mut self, moons: &[thrown::Own], marks: &[thrown::Mark]) {
        assert_eq!(moons.len() + 1, self.disc_count as usize);
        let middle = thrown::Middle {
            r: glam::DVec3::ZERO,
            axes: glam::DVec3::AXES,
            long: 1.0,
            planet: self.planet_radius as f64,
            ring: [RING_R_MIN, RING_R_MAX],
            // The planet's bands, about.
            tint: [0.62, 0.52, 0.40],
            shade: 0.78,
            dim: 0.002,
        };
        self.moons = middle.things(moons, marks, self.line);
    }

    /// Tell the card about them. Whether there are any.
    fn moons_for(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        frame: &FrameUniform,
        size: (u32, u32),
    ) -> bool {
        if self.moons.is_empty() || !self.bodies {
            return false;
        }
        let tan = [0, 1].map(|k| frame.view_proj.row(k).truncate().length_recip());
        let view = thrown::view(frame.eye(), (frame.right, frame.up), tan, size);
        let near = frame.view_proj.row(2).w as f64;
        let sun = self.sun().as_dvec3();
        let ball = |t| flight_draw::ball_from(&view, t, sun, near).and_then(|b| b.globe());
        let globes: Vec<_> = self.moons.iter().map(ball).collect();
        let four = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
        let camera = (four(frame.right, tan[0]), four(frame.up, tan[1]), size);
        self.flight
            .planets
            .prepare_globes(device, queue, camera, &globes);
        true
    }

    /// Encode the scene and tone map into `surface_view`. `ring` binds the
    /// simulation's own buffers at their offsets.
    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        surface_view: &wgpu::TextureView,
        size: (u32, u32),
        frame: &FrameUniform,
        ring: RingSource<'_>,
        show_orbit: bool,
    ) {
        let (layout, pipe, buffers, draw) = match ring {
            RingSource::Sprites(b, n) => (&self.ring_layout, &self.ring_pipe, b.to_vec(), (6, n)),
            RingSource::Light(b) => (&self.light_layout, &self.light_pipe, vec![b], (3, 1)),
        };
        let mut entries: Vec<_> = (0..)
            .zip(buffers)
            .map(|(binding, b)| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::Buffer(b),
            })
            .collect();
        entries.push(wgpu::BindGroupEntry {
            binding: 2,
            resource: self.uniform.as_entire_binding(),
        });
        let ring_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ring"),
            layout,
            entries: &entries,
        });
        // Without a planet there is no shadow of one.
        let radius = if self.bodies {
            self.planet_radius
        } else {
            1e-6
        };
        self.impacts.prepare((device, queue), encoder, frame, size);
        let pipe = pipe.clone();
        let faces = self.moons_for((device, queue), frame, size);
        let place = |me: &Self, pass: &mut wgpu::RenderPass| {
            if me.bodies {
                let plain = |pass: &mut wgpu::RenderPass, some| {
                    pass.set_bind_group(0, &me.disc_bind, &[]);
                    pass.set_pipeline(&me.disc_pipe);
                    pass.draw(0..6, some);
                };
                plain(pass, 0..if faces { 1 } else { me.disc_count });
                for k in 0..if faces { me.disc_count - 1 } else { 0 } {
                    if !me.flight.planets.draw(pass, k) {
                        plain(pass, k + 1..k + 2);
                    }
                }
                pass.set_bind_group(0, &me.disc_bind, &[]);
                // The planet's atmosphere; it hides nothing.
                pass.set_pipeline(&me.halo_pipe);
                pass.draw(0..6, 0..1);
            }
            me.impacts.draw_behind(pass, false);
            if show_orbit {
                me.draw_orbits(pass);
            }
            pass.set_pipeline(&pipe);
            pass.set_bind_group(0, &ring_bind, &[]);
            pass.draw(0..draw.0, 0..draw.1);
            me.impacts.draw(pass);
        };
        let onto = Onto {
            device,
            queue,
            encoder,
            view: surface_view,
            size,
        };
        self.picture(onto, frame, Mat3::IDENTITY, radius, place);
    }

    /// Maps that are on their way are not waited for any more.
    pub fn stop_loading(&mut self) {
        self.flight.planets.stop_loading();
    }

    /// The flight is over: what only it needs leaves the card.
    pub fn end_flight(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.flight.planets.give_back(device, queue);
    }

    /// Draw into pictures of another format from now on, and hand back what that takes
    /// the place of.
    pub fn draw_into(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> wgpu::RenderPipeline {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cosmos-draw (rust-gpu)"),
            source: wgpu::util::make_spirv(DRAW_SPV),
        });
        let new = tone_pipe(device, &module, &self.tone_layout, format);
        std::mem::replace(&mut self.tone_pipe, new)
    }

    /// And back.
    pub fn draw_as_before(&mut self, tone: wgpu::RenderPipeline) {
        self.tone_pipe = tone;
    }

    /// Whether Saturn is drawn with this ring already.
    pub fn has_ring(&self, now: &ring_draw::RingNow) -> bool {
        self.flight.planets.has_ring(now)
    }

    /// The planets' maps.
    #[allow(dead_code)]
    pub fn planets(&self) -> &planet_draw::Planets {
        &self.flight.planets
    }

    #[cfg(test)]
    pub fn planets_mut(&mut self) -> &mut planet_draw::Planets {
        &mut self.flight.planets
    }

    /// A flight's picture: the asteroids' counters in `image` and the bodies.
    /// `frame` has the camera at zero. `solid` draws the pieces and what else there is
    /// in their order.
    pub fn encode_flight(
        &mut self,
        onto: Onto<'_>,
        frame: &FrameUniform,
        image: wgpu::BufferBinding<'_>,
        pieces: &flight_draw::Pieces,
        solid: impl FnOnce(&FlightPass, &mut wgpu::RenderPass),
    ) {
        let four = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
        // The tangents of half the field of view: the length of these rows of the
        // projection is one over them.
        let across = |k: usize| 1.0 / frame.view_proj.row(k).truncate().length();
        let camera = (
            four(frame.right, across(0)),
            four(frame.up, across(1)),
            onto.size,
        );
        self.flight
            .set(onto.device, onto.queue, camera, pieces, None);
        let dust = self.flight.dust(onto.device, &self.uniform, image);
        let place = |me: &Self, pass: &mut wgpu::RenderPass| {
            me.flight.draw_dust(pass, &dust);
            solid(&me.flight, pass);
        };
        self.picture(onto, frame, stars::from_ecliptic(), 1e-6, place);
    }

    /// The ring of particles at Saturn (docs/FLIGHT.md, step 4): the same picture as a
    /// flight's, but that the ring is made of them. `frame` is that of the ring's own
    /// window, in its axes and units, for the moons' orbits and for what a collision
    /// leaves; `view` the same camera among the planets.
    pub fn encode_saturn(
        &mut self,
        onto: Onto<'_>,
        frame: &FrameUniform,
        view: &flight::View,
        saturn: SaturnRing<'_>,
        pieces: &flight_draw::Pieces,
        solid: impl FnOnce(&FlightPass, &mut wgpu::RenderPass),
    ) {
        let four = |v: glam::DVec3, w: f64| {
            let v = v.as_vec3();
            [v.x, v.y, v.z, w as f32]
        };
        let camera = (
            four(view.right, view.tan[0]),
            four(view.up, view.tan[1]),
            onto.size,
        );
        self.impacts
            .prepare((onto.device, onto.queue), onto.encoder, frame, onto.size);
        let grains = Some((saturn.grains, saturn.image));
        self.flight
            .set(onto.device, onto.queue, camera, pieces, grains);
        let dust = saturn
            .dust
            .map(|image| self.flight.dust(onto.device, &self.uniform, image));
        let axes = saturn.axes.map(|a| a.as_vec3());
        let sky = stars::from_ecliptic() * Mat3::from_cols(axes[0], axes[1], axes[2]);
        let place = |me: &Self, pass: &mut wgpu::RenderPass| {
            if let Some(dust) = &dust {
                me.flight.draw_dust(pass, dust);
            }
            solid(&me.flight, pass);
            me.impacts.draw_behind(pass, true);
            if saturn.show_orbit {
                me.draw_orbits(pass);
            }
            me.impacts.draw(pass);
        };
        self.picture(onto, frame, sky, 1e-6, place);
    }

    fn draw_orbits(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.line_pipe);
        pass.set_bind_group(0, &self.line_bind, &[]);
        let points = ORBIT_POINTS as u32;
        for i in 0..self.orbit_count {
            pass.draw(i * points..(i + 1) * points, 0..1);
        }
    }

    /// A flight's picture without asteroids and before the tone map, for films
    /// (`examples/planet_film.rs`): light, into `onto.view`, which is [`HDR_FORMAT`].
    #[allow(dead_code)]
    pub fn encode_film(
        &mut self,
        onto: Onto<'_>,
        depth: &wgpu::TextureView,
        frame: &FrameUniform,
        pieces: &flight_draw::Pieces,
        solid: impl FnOnce(&FlightPass, &mut wgpu::RenderPass),
    ) {
        let four = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
        let across = |k: usize| 1.0 / frame.view_proj.row(k).truncate().length();
        let camera = (
            four(frame.right, across(0)),
            four(frame.up, across(1)),
            onto.size,
        );
        self.flight
            .set(onto.device, onto.queue, camera, pieces, None);
        let sky = stars::from_ecliptic();
        self.set_frame(onto.queue, frame, sky, 1e-6, self.tint, self.turn);
        let mut pass = onto.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("film"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: onto.view,
                depth_slice: None,
                resolve_target: None,
                ops: Default::default(),
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(FAR),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.draw_sky(&mut pass);
        solid(&self.flight, &mut pass);
    }

    /// What stands before what [`Self::encode_film`] and somebody else have drawn, with the
    /// same frame and the same pieces, over `light` and against `depth`.
    pub fn encode_before(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        light: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        solid: impl FnOnce(&FlightPass, &mut wgpu::RenderPass),
    ) {
        let kept = wgpu::StoreOp::Store;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("before"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: light,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: kept,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: kept,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        solid(&self.flight, &mut pass);
    }

    /// The sky, what `place` puts before it, and the tone map. All places draw
    /// into the same pass, with one depth buffer: near is 1 and [`FAR`] is 0.
    fn picture(
        &mut self,
        onto: Onto<'_>,
        frame: &FrameUniform,
        sky: Mat3,
        radius: f32,
        place: impl FnOnce(&Self, &mut wgpu::RenderPass),
    ) {
        let Onto {
            device,
            queue,
            encoder,
            view: surface_view,
            size,
        } = onto;
        self.ensure_targets(device, size);
        self.set_frame(queue, frame, sky, radius, self.tint, self.turn);
        let t = self.targets.as_ref().unwrap();
        let ts = |begin: bool| {
            self.queries
                .as_ref()
                .map(|(set, _)| wgpu::RenderPassTimestampWrites {
                    query_set: set,
                    beginning_of_pass_write_index: begin.then_some(0),
                    end_of_pass_write_index: (!begin).then_some(1),
                })
        };
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.hdr,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(FAR),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: ts(true),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.draw_sky(&mut pass);
            place(self, &mut pass);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("tone map"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: surface_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: ts(false),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.tone_pipe);
            pass.set_bind_group(0, &t.tone_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        // Resolve timestamps into a free slot; read it back frames later.
        if let Some((set, resolve)) = &self.queries {
            let s = &mut self.slots[self.slot];
            if s.state == SlotState::Free {
                encoder.resolve_query_set(set, 0..2, resolve, 0);
                encoder.copy_buffer_to_buffer(resolve, 0, &s.readback, 0, 16);
                s.state = SlotState::Encoded;
            }
        }
    }

    /// Upload the view, for what is near and for the sky.
    fn set_frame(
        &self,
        queue: &wgpu::Queue,
        frame: &FrameUniform,
        sky: Mat3,
        radius: f32,
        tint: bool,
        turn: f32,
    ) {
        let bytes = |f: &FrameUniform| f.bytes(radius, self.theme, tint, turn);
        queue.write_buffer(&self.uniform, 0, &bytes(frame));
        queue.write_buffer(&self.sky_uniform, 0, &bytes(&frame.turned(sky)));
    }

    /// The haze of the Milky Way and the stars.
    fn draw_sky(&self, pass: &mut wgpu::RenderPass) {
        pass.set_bind_group(0, &self.sky_bind, &[]);
        pass.set_pipeline(&self.sky_pipe);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&self.star_pipe);
        pass.set_bind_group(0, &self.star_bind, &[]);
        pass.draw(0..6, 0..self.star_count);
    }

    /// Call after submit: start mapping this frame's slot and harvest any
    /// slot whose mapping has completed. Never blocks.
    pub fn after_submit(&mut self) {
        if self.queries.is_none() {
            return;
        }
        let s = &mut self.slots[self.slot];
        if s.state == SlotState::Encoded {
            let flag = s.ready.clone();
            s.readback
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |r| {
                    if r.is_ok() {
                        flag.store(true, Ordering::Release);
                    }
                });
            s.state = SlotState::Mapping;
        }
        self.slot = (self.slot + 1) % QUERY_SLOTS;
        for s in &mut self.slots {
            if s.state == SlotState::Mapping && s.ready.load(Ordering::Acquire) {
                {
                    let data = s.readback.slice(..).get_mapped_range().expect("mapped");
                    let a = u64::from_le_bytes(data[0..8].try_into().unwrap());
                    let b = u64::from_le_bytes(data[8..16].try_into().unwrap());
                    if b > a {
                        self.gpu_render_ms = Some((b - a) as f64 * self.period_ns as f64 * 1e-6);
                    }
                }
                s.readback.unmap();
                s.ready.store(false, Ordering::Release);
                s.state = SlotState::Free;
            }
        }
    }

    /// Only the sky and the planet, without rings, into an HDR image: what lies
    /// behind the ring patch (`patch_draw`). Sun and stars are turned by `turn`.
    #[allow(clippy::too_many_arguments)]
    pub fn encode_backdrop(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        hdr: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        frame: &FrameUniform,
        planet: [f32; 3],
        radius: f32,
        turn: f32,
    ) {
        self.set_discs(queue, &[(planet, radius, [0.50, 0.46, 0.41])]);
        self.set_frame(queue, frame, Mat3::IDENTITY, radius, false, turn);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("backdrop"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: hdr,
                depth_slice: None,
                resolve_target: None,
                ops: Default::default(),
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(FAR),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.draw_sky(&mut pass);
        pass.set_bind_group(0, &self.disc_bind, &[]);
        pass.set_pipeline(&self.disc_pipe);
        pass.draw(0..6, 0..1);
        pass.set_pipeline(&self.halo_pipe);
        pass.draw(0..6, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{Camera, Pose};

    fn seen_from(cam: &Camera, size: (u32, u32)) -> FrameUniform {
        let viewport = [size.0 as f32, size.1 as f32];
        let (view_proj, right, up) = cam.matrices(viewport[0] / viewport[1]);
        FrameUniform {
            view_proj,
            right,
            up,
            viewport,
            sprite_px: 1.0,
            tau: 0.0,
            intensity: 1.0,
            color_mode: 0.0,
            color_gain: 1.0,
            exposure: 1.0,
            line: [0.0; 4],
            light: 0.0,
        }
    }

    /// Linear colour of a pixel of [`HDR_FORMAT`], for finite values.
    fn rgb(pixel: [u8; 8]) -> Vec3 {
        let half = |i: usize| {
            let x = u16::from_le_bytes([pixel[i], pixel[i + 1]]) as i32;
            let (power, part) = ((x >> 10) & 31, (x & 1023) as f32 / 1024.0);
            let size = part + (power > 0) as i32 as f32;
            (1 - (x >> 15) * 2) as f32 * size * 2f32.powi(power.max(1) - 15)
        };
        Vec3::new(half(0), half(2), half(4))
    }

    /// A sphere is drawn where a line of sight meets it ahead of the camera and
    /// nowhere else, wherever it is, and its glow has no hard edge. It used to fill half the view behind the
    /// camera's back, and to vanish close by when its centre was behind.
    #[test]
    fn a_sphere_is_drawn_exactly_where_it_is_seen() {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let (device, queue) = (&ctx.device, &ctx.queue);
        let mut renderer = Renderer::new(device, queue, wgpu::TextureFormat::Rgba8UnormSrgb);
        let size = (192u32, 108u32);
        renderer.ensure_targets(device, size);
        let make = |format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: usage | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
        };
        let hdr = make(HDR_FORMAT, wgpu::TextureUsages::COPY_SRC);
        let depth = make(DEPTH_FORMAT, wgpu::TextureUsages::empty());
        let (hdr_view, depth_view) = (
            hdr.create_view(&Default::default()),
            depth.create_view(&Default::default()),
        );
        let mut picture = |cam: &Camera, centre: Vec3, radius: f32| -> Vec<[u8; 8]> {
            let frame = seen_from(cam, size);
            let mut enc = device.create_command_encoder(&Default::default());
            let at = centre.to_array();
            renderer.encode_backdrop(
                queue,
                &mut enc,
                &hdr_view,
                &depth_view,
                &frame,
                at,
                radius,
                0.0,
            );
            let c = crate::bench::encode_capture(device, &mut enc, &hdr);
            queue.submit([enc.finish()]);
            c.buffer
                .slice(..)
                .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("poll");
            let data = c.buffer.slice(..).get_mapped_range().expect("mapped");
            data.chunks(c.row as usize)
                .flat_map(|row| row.as_chunks::<8>().0[..size.0 as usize].to_vec())
                .collect()
        };

        const R: f32 = 0.3;
        let mut poses = Vec::new();
        // The big ring's view of a moon, looking down past the planet, as in the
        // recording that showed the fault.
        for k in 0..12 {
            let (s, c) = (k as f32 * std::f32::consts::TAU / 12.0).sin_cos();
            let target = Vec3::new(0.72 * c, 0.72 * s, 0.0);
            poses.push((target, -1.0, 0.65, 0.75, Vec3::ZERO));
        }
        // As in the ring patch's backdrop, whose camera only turns: from right
        // above the clouds to where the patch starts, here on the day side.
        for away in [1.012, 1.2, 1.64] {
            for k in 0..12 {
                for pitch in [-1.5, -0.8, 0.0, 0.8, 1.5] {
                    let yaw = k as f32 * std::f32::consts::TAU / 12.0;
                    let planet = Vec3::new(0.0, R * away, 0.0);
                    poses.push((Vec3::ZERO, yaw, pitch, 1e-3, planet));
                }
            }
        }
        // Inside it, where there is nothing to see.
        poses.push((Vec3::ZERO, 0.3, 0.4, 0.1, Vec3::ZERO));

        let (mut most, mut beside, mut behind) = (0, 0, 0);
        for (target, yaw, pitch, distance, planet) in poses {
            let mut cam = Camera::new();
            cam.now = Pose {
                target,
                yaw,
                pitch,
                distance,
            };
            let with = picture(&cam, planet, R);
            let without = picture(&cam, Vec3::new(0.0, 0.0, 1e3), 1e-6);
            let (_, right, up) = cam.matrices(16.0 / 9.0);
            let to = planet - cam.eye();
            let tan = (cam.fov_y * 0.5).tan();
            let (w, h) = (size.0 as f32, size.1 as f32);
            let mut seen = 0;
            // The light added at pixels that do not show the sphere, and how far
            // ahead they pass it.
            let mut glow = Vec::with_capacity(with.len());
            for (i, (a, b)) in with.iter().zip(&without).enumerate() {
                let (x, y) = (i as u32 % size.0, i as u32 / size.0);
                let x = (2.0 * (x as f32 + 0.5) / w - 1.0) * tan * w / h;
                let y = (1.0 - 2.0 * (y as f32 + 0.5) / h) * tan;
                let dir = (up.cross(right) + right * x + up * y).normalize();
                let along = to.dot(dir);
                let miss = (to - dir * along).length() / R;
                let ahead = along > 0.0 && to.length() > R;
                let pixel = 2.0 * tan / h * along / R;
                let hit = ahead && miss < 1.0;
                let lowest = if ahead { miss } else { to.length() / R };
                let edge = lowest > 1.0 - 2.0 * pixel && lowest < 1.0 + 2.0 * pixel;
                let added = rgb(*a) - rgb(*b);
                glow.push((!hit && !edge).then_some((added, along / R)));
                // Not the soft edge, nor the glow around it.
                if edge || !hit && lowest > 1.0 && lowest < 1.25 {
                    continue;
                }
                seen += hit as u32;
                assert_eq!(
                    a != b,
                    hit,
                    "pixel {i}, yaw {yaw}, pitch {pitch}, from {:?} to {planet:?}",
                    cam.eye()
                );
            }
            let row = size.0 as usize;
            let next = |i: usize| [(i % row).checked_sub(1).map(|_| i - 1), i.checked_sub(row)];
            for (i, j) in (0..glow.len()).flat_map(|i| next(i).map(|j| (i, j))) {
                let Some((a, b)) = j.and_then(|j| glow[i].zip(glow[j])) else {
                    continue;
                };
                // Near the outline the glow is steep, but not here.
                if a.1.min(b.1) < 0.3 {
                    let step = (a.0 - b.0).abs().max_element();
                    assert!(step < 0.03, "{step} at {i}, yaw {yaw}, pitch {pitch}");
                }
            }
            let forward = to.dot(up.cross(right));
            most = most.max(seen);
            beside += (forward > 0.0 && seen == 0) as u32;
            behind += (forward < 0.0 && seen > 0) as u32;
        }
        // The poses hold every case.
        assert!(most == size.0 * size.1, "{most} pixels at most");
        assert!(beside > 5 && behind > 5, "{beside} beside, {behind} behind");
    }

    #[test]
    fn the_eye_comes_from_the_projection() {
        let mut cam = Camera::new();
        for (yaw, pitch, distance) in [(-0.6, 0.52, 2.7), (2.0, -1.5, 0.1), (0.3, 0.01, 40.0)] {
            cam.now.yaw = yaw;
            cam.now.pitch = pitch;
            cam.now.distance = distance;
            cam.now.target = Vec3::new(0.4, -0.2, 0.0);
            let off = seen_from(&cam, (1600, 1000)).eye().distance(cam.eye());
            assert!(off < 1e-5 * (1.0 + distance), "{off:e} at {distance}");
        }
    }

    /// Marked tracers have unreliable paths, so their colour must differ
    /// clearly from the ring's in every theme, at both ends of the ring.
    #[test]
    fn the_mark_stands_out_in_every_theme() {
        // Shares of red, green and blue, which brightness does not change.
        let hue = |c: Vec3| c / (c.x + c.y + c.z);
        let grey = hue(Theme::Grey.mark()).distance(hue(Theme::Grey.ring()[0]));
        for theme in Theme::ALL {
            let [inner, outer] = theme.ring();
            assert!((luminance(inner) - luminance(outer)).abs() < 1e-5);
            for ring in [inner, outer] {
                let d = hue(theme.mark()).distance(hue(ring));
                assert!(d >= grey, "{theme:?}: {d} against {grey} for grey");
            }
        }
    }
}
