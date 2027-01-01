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
use cosmos_reference::moons::MAX_MOONS;
use flight_draw::FlightPass;
use glam::{Mat3, Mat4, Vec3};
use impact::ImpactPass;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

// Here and not in `main.rs`: `examples/scale_ceiling.rs` includes this file.
#[path = "beside.rs"]
pub mod beside;
#[path = "broken_moons.rs"]
pub mod broken_moons;
#[path = "flight.rs"]
pub mod flight;
#[path = "flight_draw.rs"]
pub mod flight_draw;
#[path = "glare.rs"]
pub mod glare;
#[path = "harmonics.rs"]
pub mod harmonics;
#[path = "impact.rs"]
pub mod impact;
#[path = "noise.rs"]
pub mod noise;
#[path = "open_look.rs"]
pub mod open_look;
#[path = "open_ring.rs"]
pub mod open_ring;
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
            // The mean of Saturn's B ring and of its A ring as Hubble saw them, as much stronger
            // as in `ring_draw`.
            Theme::Saturn => [
                Vec3::new(1.329, 1.098, 0.730),
                Vec3::new(1.261, 1.081, 0.764),
            ],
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

/// Two moons that break, for one picture ([`Renderer::set_broken`]).
pub struct Breaks<'a> {
    /// Another one for every course.
    pub id: u64,
    pub course: &'a cosmos_crash::course::Course,
    pub mesh: &'a broken_moons::Mesh,
    pub time: f64,
    pub left: [broken_moons::Where; 2],
    pub were: [thrown::Own; 2],
    /// How much of what is loose is gone from the picture.
    pub fades: f64,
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
    /// The light counters of a large ring, already drawn for this view, and how many tracers
    /// it has.
    Light(wgpu::BufferBinding<'a>, u32),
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

    fn bytes(
        &self,
        planet_radius: f32,
        theme: Theme,
        tint: bool,
        turn: f32,
        ring: [f32; 3],
    ) -> Vec<u8> {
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
        f.extend_from_slice(&[self.light, RING_R_MIN as f32, RING_R_MAX as f32, ring[0]]);
        let eye = self.eye();
        f.extend_from_slice(&[eye.x, eye.y, eye.z, planet_radius]);
        f.extend_from_slice(&[sun.x, sun.y, sun.z, turn]);
        let [inner, outer] = theme.ring();
        let hide = !tint as u32 as f32;
        // Its own colours, and whether ice can be in flight.
        let own = (theme == Theme::Saturn) as u32 as f32;
        for (c, w) in [
            (inner, own + 2.0 * ring[2]),
            (outer, ring[1]),
            (theme.mark(), hide),
        ] {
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
    /// Made once two moons break.
    broken: Option<broken_moons::BrokenPass>,
    /// The two as they were, for the light on their pieces.
    breaks: Vec<flight::Thing>,
    flight: FlightPass,
    /// Something in the next picture glows by its own heat, and its light spreads.
    pub glows: bool,
    pub glare: Option<glare::Glare>,
    /// Built-in graphics: what is painted around moons takes fewer looks.
    slow: bool,
    /// Radius of the planet's disc, from [`Renderer::set_discs`].
    planet_radius: f32,
    /// The light of the ring, and how many tracers that has.
    open: open_ring::OpenRing,
    tracers: u32,
    /// Ice can splash off the moons in the ring, so some of a large ring may be in flight.
    pub splashes: bool,
    /// How many discs and orbits there are to draw.
    disc_count: u32,
    /// Balls that only hide what lies behind them and throw a shadow on the ring: what is still
    /// whole of moons that break.
    whole: Vec<(Vec3, f32)>,
    /// How each of them moves along the ring, and how much of it there is, 0 to 1.
    whole_flows: Vec<[f32; 3]>,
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
            source: wgpu::util::make_spirv(&ring_draw::shader()),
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
        let discs = buf("discs", (3 * (1 + MAX_MOONS) * 16) as u64, sto);
        let orbit = buf("orbits", (MAX_MOONS * ORBIT_POINTS * 16) as u64, sto);

        let one_storage = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("storage+frame"),
            entries: &[storage_entry(0), uniform_entry()],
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
        let open = open_ring::OpenRing::new((device, queue), &module, [&uniform, &discs]);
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
            broken: None,
            breaks: vec![],
            flight,
            glows: false,
            glare: None,
            planet_radius: 0.0,
            slow: device.adapter_info().device_type != wgpu::DeviceType::DiscreteGpu,
            open,
            tracers: 0,
            splashes: true,
            disc_count: 0,
            whole: vec![],
            whole_flows: vec![],
            line: None,
            moons: vec![],
            orbit_count: 0,
            uniform,
            sky_uniform,
            discs,
            orbit,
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
        self.whole.truncate(1 + MAX_MOONS - discs.len());
        let mut data = Vec::new();
        for (c, r, col) in discs {
            for v in [c[0], c[1], c[2], *r, col[0], col[1], col[2], 0.0] {
                data.extend_from_slice(&v.to_le_bytes());
            }
        }
        for (at, r) in &self.whole {
            data.extend_from_slice(bytemuck::bytes_of(&[
                at.x, at.y, at.z, *r, 0.0, 0.0, 0.0, 0.0,
            ]));
        }
        // None of them does anything to the ring until `set_flows` says so.
        data.resize(3 * (1 + MAX_MOONS) * 16, 0);
        queue.write_buffer(&self.discs, 0, &data);
    }

    /// How each moon among the discs moves, in the same order, at the time `t` of the run: what it
    /// stirs of the ring around it follows from that. Call it after [`Self::set_discs`].
    pub fn set_flows(&self, queue: &wgpu::Queue, speeds: &[[f64; 2]], t: f64) {
        assert_eq!(speeds.len() + 1, self.disc_count as usize);
        let turn = (t / open_ring::CHURNS).rem_euclid(64.0) as f32;
        // The edges of lanes are torn where the card has the time.
        let mut rows = vec![[self.slow as u32 as f32, turn, !self.slow as u32 as f32, 0.0]];
        rows.extend(speeds.iter().map(|v| [v[0] as f32, v[1] as f32, turn, 1.0]));
        // What is still whole of moons that break, or a moon again, goes on doing it.
        rows.extend(
            (self.whole.iter().zip(&self.whole_flows)).map(|(_, f)| [f[0], f[1], turn, f[2]]),
        );
        let data: Vec<u8> = rows
            .as_flattened()
            .iter()
            .flat_map(|x| x.to_le_bytes())
            .collect();
        queue.write_buffer(&self.discs, (2 * (1 + MAX_MOONS) * 16) as u64, &data);
    }

    /// Towards the Sun, in the axes of the ring's window.
    pub fn sun(&self) -> Vec3 {
        glam::Quat::from_rotation_z(self.turn) * SUN.normalize()
    }

    /// The moons among the discs, in the same order, with what they look like. Call it after
    /// [`Self::set_discs`]: without it, and until their maps are there, they are plain.
    pub fn set_moons(&mut self, moons: &[thrown::Own], marks: &[thrown::Mark]) {
        assert_eq!(moons.len() + 1, self.disc_count as usize);
        let middle = self.around_moons();
        self.moons = middle.things(moons, marks, self.line);
    }

    fn around_moons(&self) -> thrown::Middle {
        thrown::Middle {
            r: glam::DVec3::ZERO,
            axes: glam::DVec3::AXES,
            long: 1.0,
            planet: self.planet_radius as f64,
            ring: [RING_R_MIN, RING_R_MAX],
            // The planet's bands, about.
            tint: [0.62, 0.52, 0.40],
            // What the untouched ring keeps from the light.
            shade: 1.0 - (-open_ring::TAU / SUN.normalize().z).exp(),
            dim: 0.002,
        }
    }

    /// Two moons that break are drawn from now on: which course, `time` after its pieces
    /// began, where those are that it left (if the ring has them), and the two moons as they
    /// were then. Or none.
    pub fn set_broken(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        what: Option<Breaks<'_>>,
    ) {
        self.breaks.clear();
        self.whole.clear();
        let shown = what
            .as_ref()
            .and_then(|b| broken_moons::Shown::of(b.course, b.time, b.left, b.fades));
        let (Some(b), Some(shown)) = (what, shown) else {
            self.broken.iter_mut().for_each(|b| b.clear());
            return;
        };
        self.breaks = self.around_moons().things(&b.were, &[], None);
        self.whole = shown.whole.clone();
        self.whole_flows = shown.flows.clone();
        let planets = &self.flight.planets;
        (self.broken)
            .get_or_insert_with(|| broken_moons::BrokenPass::new(device, planets))
            .set(device, queue, b.id, (b.course, b.mesh), shown);
    }

    /// Moons may break later on. What draws that takes the card a tenth of a second to make:
    /// now, and not in the picture in which they do.
    pub fn moons_may_break(&mut self, device: &wgpu::Device) {
        let pass = broken_moons::BrokenPass::new(device, &self.flight.planets);
        self.broken.get_or_insert(pass);
    }

    /// The axes of a moon's map as it is drawn.
    pub fn axes_of(&self, moon: &thrown::Own) -> [glam::DVec3; 3] {
        let own = self.around_moons().things(&[*moon], &[], None);
        own[0].face.expect("a moon has a face").axes
    }

    /// Tell the card about them. Whether there are any.
    fn moons_for(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        frame: &FrameUniform,
        size: (u32, u32),
    ) -> bool {
        if self.moons.is_empty() && self.breaks.is_empty() || !self.bodies {
            return false;
        }
        let tan = [0, 1].map(|k| frame.view_proj.row(k).truncate().length_recip());
        let view = thrown::view(frame.eye(), (frame.right, frame.up), tan, size);
        let near = frame.view_proj.row(2).w as f64;
        let sun = self.sun().as_dvec3();
        let ball = |t| flight_draw::ball_from(&view, t, sun, near).and_then(|b| b.globe());
        let mut globes: Vec<_> = self.moons.iter().map(ball).collect();
        // Of those that break only the light on them is wanted, wherever they were.
        globes.extend(self.breaks.iter().map(|t| {
            let face = t.face.as_ref()?;
            let spot = [0.0, 0.0, view.pixels(t) as f32];
            let own = planet_draw::globe(
                &view,
                t,
                face,
                sun,
                [-1.0, -1.0, 1.0, 1.0],
                (1.0, spot, 0.0),
            );
            Some((face.body(), own))
        }));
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
        let on = [self.uniform.clone(), self.discs.clone()];
        let on = on.each_ref();
        let own;
        let image = match ring {
            RingSource::Light(image, n) => {
                self.tracers = n;
                image
            }
            RingSource::Sprites([pos, vel], n) => {
                self.tracers = n;
                let small = open_ring::Small { pos, vel, n };
                own = self.open.count(device, encoder, on, size, small);
                own.as_entire_buffer_binding()
            }
        };
        let (ring, planet) = self.open.prepare(device, encoder, on, size, image);
        // Without a planet there is no shadow of one.
        let radius = if self.bodies {
            self.planet_radius
        } else {
            1e-6
        };
        self.impacts.prepare((device, queue), encoder, frame, size);
        let faces = self.moons_for((device, queue), frame, size);
        let sun = self.sun();
        if let Some(b) = self.broken.as_mut().filter(|b| b.is_on()) {
            let bright = planet_draw::airless::ground(self.breaks[0].face.expect("a face").body());
            let light = (sun, bright.map_or(1.0, |g| g.bright));
            b.prepare(
                (device, queue),
                encoder,
                frame,
                size,
                light,
                self.disc_count - 1,
            );
        }
        let place = |me: &Self, pass: &mut wgpu::RenderPass| {
            if me.bodies {
                let plain = |pass: &mut wgpu::RenderPass, some| {
                    pass.set_bind_group(0, &me.disc_bind, &[]);
                    pass.set_pipeline(&me.disc_pipe);
                    pass.draw(0..6, some);
                };
                me.open.draw_planet(pass, &planet);
                if !faces {
                    plain(pass, 1..me.disc_count);
                }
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
            let broken = me.broken.as_ref().filter(|b| b.is_on() && me.bodies);
            if let Some(b) = broken {
                b.draw_behind(pass, &me.flight.planets);
            }
            if show_orbit {
                me.draw_orbits(pass);
            }
            me.open.draw(pass, &ring);
            if let Some(b) = broken {
                b.draw(pass);
            }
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
            source: wgpu::util::make_spirv(&ring_draw::shader()),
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

    /// The bodies of the next [`Self::encode_flight`], told to the card already, for
    /// [`Self::globes_alone`].
    pub fn tell_flight(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        frame: &FrameUniform,
        size: (u32, u32),
        pieces: &flight_draw::Pieces,
    ) {
        let four = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
        let across = |k: usize| 1.0 / frame.view_proj.row(k).truncate().length();
        let camera = (
            four(frame.right, across(0)),
            four(frame.up, across(1)),
            size,
        );
        self.flight.set(device, queue, camera, pieces, None);
    }

    /// Some of those bodies on nothing, before the tone map: into `light`, which is
    /// [`HDR_FORMAT`].
    pub fn globes_alone(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        light: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        some: &[u32],
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("globes that break"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: light,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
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
        for &k in some {
            self.flight.draw_balls(&mut pass, &(k..k + 1));
        }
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
        self.open.forget();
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
        self.open.forget();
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
        if std::mem::take(&mut self.glows) {
            let glare = (self.glare).get_or_insert_with(|| glare::Glare::new(device));
            glare.encode(device, encoder, &t.hdr, size);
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
        let moons = self.disc_count.max(1) as f32 - 1.0 + self.whole.len() as f32;
        let ring = [self.tracers as f32, moons, self.splashes as u32 as f32];
        let bytes = |f: &FrameUniform| f.bytes(radius, self.theme, tint, turn, ring);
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
        self.open.draw_planet_alone(&mut pass);
        pass.set_bind_group(0, &self.disc_bind, &[]);
        pass.set_pipeline(&self.halo_pipe);
        pass.draw(0..6, 0..1);
    }
}

#[cfg(test)]
#[path = "broken_tests.rs"]
mod broken_tests;
#[cfg(test)]
#[path = "open_tests.rs"]
mod open_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{Camera, Pose};

    pub(super) fn seen_from(cam: &Camera, size: (u32, u32)) -> FrameUniform {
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
                // The haze is thin: from close by it is gone a few pixels from the outline, and
                // that steep fall is no edge.
                let outline = ahead && lowest < 1.0 + 6.0 * pixel;
                glow.push((!hit && !edge && !outline).then_some((added, along / R)));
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

    /// A body of a few pixels is brightest in its middle by day, and its marker makes no ring
    /// around it.
    #[test]
    fn a_tiny_ball_is_a_dot_and_no_ring() {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let (device, queue) = (&ctx.device, &ctx.queue);
        let mut renderer = Renderer::new(device, queue, wgpu::TextureFormat::Rgba8UnormSrgb);
        let size = (64u32, 64u32);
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
        let views = [&hdr, &depth].map(|t| t.create_view(&Default::default()));
        let [right, up, ahead] = [glam::DVec3::X, glam::DVec3::Z, glam::DVec3::Y];
        let view = flight::View {
            eye: glam::DVec3::ZERO,
            right,
            up,
            ahead,
            tan: [0.02; 2],
            size: [size.0 as f64, size.1 as f64],
        };
        let vp = view.card(view.eye);
        let frame = FrameUniform {
            view_proj: vp,
            right: right.as_vec3(),
            up: up.as_vec3(),
            viewport: [size.0 as f32, size.1 as f32],
            sprite_px: 1.0,
            tau: 0.0,
            intensity: 1.0,
            color_mode: 0.0,
            color_gain: 1.0,
            exposure: 1.0,
            line: [0.0; 4],
            light: 0.0,
        };
        for want in [0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 6.0] {
            // In the middle of a pixel, with the Sun behind the camera and in front of it.
            let at = ahead + (right - up) * (0.5 * view.pixel());
            let one = flight::Thing {
                who: flight::Who::Run(1),
                r: at,
                radius: want * view.pixel(),
                gm: 0.0,
                star: false,
                color: [0.5; 3],
                face: None,
                name: "",
            };
            for (sun, day) in [(-ahead, true), (ahead, false)] {
                let ball = flight_draw::ball(&view, &one, sun).expect("in view");
                let pieces = flight_draw::Pieces {
                    balls: vec![ball],
                    ..Default::default()
                };
                let mut enc = device.create_command_encoder(&Default::default());
                let onto = Onto {
                    device,
                    queue,
                    encoder: &mut enc,
                    view: &views[0],
                    size,
                };
                renderer.encode_film(onto, &views[1], &frame, &pieces, |f, pass| {
                    f.draw_balls(pass, &(0..1))
                });
                let c = crate::bench::encode_capture(device, &mut enc, &hdr);
                queue.submit([enc.finish()]);
                c.buffer
                    .slice(..)
                    .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
                device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .expect("poll");
                let data = c.buffer.slice(..).get_mapped_range().expect("mapped");
                let light = |x: i32, y: i32| {
                    let row = &data[(y as u32 * c.row) as usize..];
                    rgb(row.as_chunks::<8>().0[x as usize]).y
                };
                let (mut around, middle) = (0.0f32, light(32, 32));
                for (i, j) in (-9..=9).flat_map(|i| (-9..=9).map(move |j| (i, j))) {
                    if (i * i + j * j) as f64 > (0.8 * want).max(1.0).powi(2) {
                        around = around.max(light(32 + i, 32 + j));
                    }
                }
                println!("{want} pixels, day {day}: {middle} in the middle, {around} around");
                // By night a ball that is large enough to be seen by itself is dark, and its
                // marker goes.
                if day || want < 2.0 {
                    assert!(middle > 0.1, "{want} pixels, day {day}: nothing there");
                    assert!(around <= 1.05 * middle, "{want} pixels, day {day}: a ring");
                }
            }
        }
    }

    /// A hole in the particles is a hole in the picture, ice that crowds together is brighter,
    /// and an even ring stays even: what the ring's drawing takes for chance is no more than that.
    #[test]
    fn a_hole_in_the_first_ring_is_a_hole_in_its_picture() {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let (device, queue) = (&ctx.device, &ctx.queue);
        let size = (960u32, 540u32);
        let mut renderer = Renderer::new(device, queue, wgpu::TextureFormat::Rgba8UnormSrgb);
        (renderer.bodies, renderer.theme) = (false, Theme::Saturn);
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let onto = target.create_view(&Default::default());
        // From straight above, three times as far away as the ring is large.
        let view = flight::View {
            eye: glam::DVec3::Z * 3.0,
            right: glam::DVec3::X,
            up: glam::DVec3::Y,
            ahead: -glam::DVec3::Z,
            tan: [0.32 * size.0 as f64 / size.1 as f64, 0.32],
            size: [size.0 as f64, size.1 as f64],
        };
        let mut frame = seen_from(&Camera::new(), size);
        frame.view_proj = view.card(view.eye) * Mat4::from_translation(-view.eye.as_vec3());
        (frame.right, frame.up) = (Vec3::X, Vec3::Y);
        // As the game starts.
        (frame.intensity, frame.exposure) = (0.018, 1.3);
        let pixel = 2.0 * 0.32 * 3.0 / size.1 as f64;
        let spot = |x: f64, y: f64| {
            let (i, j) = (x / pixel, y / pixel);
            (i + 0.5 * size.0 as f64 - 0.5, 0.5 * size.1 as f64 - 0.5 - j)
        };
        // On the side of the Sun: an empty lane, an empty spot, and a lane with twice as many.
        let turn = |x: f64, y: f64| x.atan2(-y).abs();
        let within = |x: f64, y: f64, by: f64| {
            let r = x.hypot(y);
            let lane = |a: f64, b: f64| r > a + by && r < b - by && turn(x, y) < 1.0 - by / r;
            let hole = lane(0.690, 0.712) || x.hypot(y + 0.63) < 0.022 - by;
            (hole, lane(0.760, 0.778))
        };
        const N: u32 = 3_000_000;
        let mut picture = |holes: bool, any: bool| -> Vec<f32> {
            let (wide, plane) = (size.0 as usize, (size.0 * size.1) as usize);
            let mut counters = vec![0u32; 2 * plane];
            let mut state = 1u64;
            let mut chance = || {
                // SplitMix64.
                state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
                let z = (state ^ (state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                (z ^ (z >> 31)) as f64 / 2f64.powi(64)
            };
            let square = |r: f32| (r as f64).powi(2);
            let (from, to) = (square(RING_R_MIN as f32), square(RING_R_MAX as f32));
            for _ in 0..if any { N } else { 0 } {
                let r = (from + (to - from) * chance()).sqrt();
                let (s, c) = (chance() * std::f64::consts::TAU).sin_cos();
                let (hole, crowd) = within(r * c, r * s, 0.0);
                if holes && hole {
                    continue;
                }
                // 16 for each particle, on four pixels (`compact::add_light`).
                let (x, y) = spot(r * c, r * s);
                let (i, j) = (x.floor(), y.floor());
                let a = ((x - i) * 4.0).round() as u32;
                let b = ((y - j) * 4.0).round() as u32;
                let at = j as usize * wide + i as usize;
                let much = if holes && crowd { 2 } else { 1 };
                for (k, w) in [
                    (at, (4 - a) * (4 - b)),
                    (at + 1, a * (4 - b)),
                    (at + wide, (4 - a) * b),
                    (at + wide + 1, a * b),
                ] {
                    counters[k] += much * w;
                }
            }
            let bytes: Vec<u8> = counters.iter().flat_map(|c| c.to_le_bytes()).collect();
            let image = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: bytes.len() as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            queue.write_buffer(&image, 0, &bytes);
            let ring = RingSource::Light(image.as_entire_buffer_binding(), N);
            let mut enc = device.create_command_encoder(&Default::default());
            renderer.encode(device, queue, &mut enc, &onto, size, &frame, ring, false);
            let c = crate::bench::encode_capture(device, &mut enc, &target);
            queue.submit([enc.finish()]);
            c.buffer
                .slice(..)
                .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("poll");
            let data = c.buffer.slice(..).get_mapped_range().expect("mapped");
            let light = |y: u32| {
                let row = &data[(y * c.row) as usize..];
                let row: Vec<f32> = row.as_chunks::<4>().0[..wide]
                    .iter()
                    .map(|p| (p[1] as f32 / 255.0).powf(2.2))
                    .collect();
                row
            };
            (0..size.1).flat_map(light).collect()
        };
        let [bare, even, seen] =
            [(false, false), (false, true), (true, true)].map(|(holes, any)| picture(holes, any));
        // Light over that of the sky: in the hole, in the crowd, and where nothing was done.
        let (mut hole, mut crowd, mut rest) = ([0.0f64; 3], [0.0f64; 3], [0.0f64; 4]);
        let (mut beyond, mut most) = (0.0f64, 0.0f64);
        for (k, (&b, (&e, &s))) in bare.iter().zip(even.iter().zip(&seen)).enumerate() {
            let at = |k: usize, of: u32| k as f64 + 0.5 - 0.5 * of as f64;
            let (i, j) = (k % size.0 as usize, k / size.0 as usize);
            let (x, y) = (at(i, size.0) * pixel, -at(j, size.1) * pixel);
            let r = x.hypot(y);
            let (e, s) = ((e - b) as f64, (s - b) as f64);
            // Two pixels beyond the ring's edges there is nothing.
            if (RING_R_MIN - 2.0 * pixel..RING_R_MAX + 2.0 * pixel).contains(&r) {
                most = most.max(e);
            } else {
                beyond = beyond.max(e);
            }
            let (inside, near) = (within(x, y, 1.5 * pixel), within(x, y, -4.0 * pixel));
            let sum =
                |of: &mut [f64; 3]| (of[0], of[1], of[2]) = (of[0] + e, of[1] + s, of[2] + 1.0);
            if inside.0 {
                sum(&mut hole);
            } else if inside.1 {
                sum(&mut crowd);
            } else if !near.0 && !near.1 && turn(x, y) < 1.2 && (0.57..0.83).contains(&r) {
                let off = (s - e).abs();
                let beside = (even[k + 5] - bare[k + 5]) as f64;
                rest = [
                    rest[0] + e,
                    rest[1] + off,
                    rest[2] + (e - beside).abs(),
                    rest[3] + 1.0,
                ];
            }
        }
        let share = |of: [f64; 3]| of[1] / of[0];
        let grain = rest[2] / rest[0];
        println!(
            "beyond the edges {:.3} of the most, hole {:.3} of {} pixels, crowd {:.2} of {}, elsewhere {:.4} apart, even ring {grain:.3}",
            beyond / most,
            share(hole),
            hole[2],
            share(crowd),
            crowd[2],
            rest[1] / rest[0]
        );
        assert!(hole[2] > 500.0 && crowd[2] > 500.0, "too few pixels");
        assert!(
            even[270 * 960 + 480] <= bare[270 * 960 + 480] + 0.01,
            "ice in the middle"
        );
        assert!(beyond < 0.03 * most, "ice beyond the ring's edges");
        assert!(share(hole).abs() < 0.1, "a hole is painted over");
        assert!(share(crowd) > 1.3, "ice that crowds together does not show");
        assert!(
            rest[1] / rest[0] < 0.05,
            "a hole changes what is far from it"
        );
        // So dark, one step of the picture is a tenth of the light.
        assert!(grain < 0.10, "an even ring has a pattern");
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
