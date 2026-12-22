//! Draws a ring patch (`cosmos_gpu::patch`) as lit spheres, with as many of
//! its images around it as the view needs. The shaders are Rust too, in
//! `shaders/cosmos-patch`; that file says what each pass does. Particles are
//! read from the simulation's own buffers.

use crate::camera::{Camera, Pose};
use crate::render::{DEPTH_FORMAT, FrameUniform, HDR_FORMAT, Renderer};
use cosmos_gpu::GpuContext;
use cosmos_gpu::patch::Shown;
use cosmos_gpu::render::SharedAllocation;
use glam::{DVec2, Mat4, Vec3, Vec4};

/// SPIR-V built from `shaders/cosmos-patch` (see README.md, GPU).
pub const PATCH_SPV: &[u8] = include_bytes!("../shaders/cosmos_patch.spv");
/// Particle radii in one of the camera's units, so that [`Camera`]'s limits
/// reach from a few particles to a few patches.
pub const UNIT: f32 = 100.0;

/// Pixels along the two sun maps and the map from above.
const MAP: u32 = 2048;
const NEAR_MAP: u32 = 4096;
/// Width of a texel of the first sun map in pixels of the image, in the middle
/// of the view. The map is used in part when all of it would be finer.
const SUN_TEXEL: f32 = 2.4;
const TOP: u32 = 1024;
const TOP_LEVELS: u32 = 9;
/// Most images of the patch, and most spheres sent to the GPU, in one frame.
const IMAGES: usize = 1024;
const SPHERES: usize = 5_000_000;
/// Sizes of the blurred picture, from half the image down, and its strength.
const BLURS: u32 = 5;
const GLOW: f32 = 0.06;
/// Radius in pixels below which spheres give way to the far ring.
const SMALLEST: f32 = 1.25;
/// Up to this many particles, those on the edges of the maps are drawn on both
/// sides. With more, one particle is about a texel there.
const EDGES: u32 = 200_000;

/// Decoration: the sun and the stars are turned this much from where the big
/// ring has them.
const TURN: f32 = 0.25;
/// Towards the sun. The same side as `render::SUN` after that turn, but higher,
/// so that wakes do not lie in each other's shadow.
const SUN: Vec3 = Vec3::new(0.52, -0.74, 0.43);
/// Radius of the planet's disc in the backdrop's units, as in the big ring.
const PLANET: f32 = 0.30;

/// What one frame shows.
pub struct Scene<'a> {
    pub shown: &'a Shown,
    pub particles: usize,
    /// Side of the patch in particle radii.
    pub size: f64,
    pub camera: &'a Camera,
    /// Distance to the planet's centre over the planet's radius.
    pub distance: f32,
    pub exposure: f32,
}

struct Targets {
    size: (u32, u32),
    /// Which sphere each pixel shows: image times particles + slot + 1.
    #[cfg(test)]
    id_texture: wgpu::Texture,
    hdr: wgpu::TextureView,
    depth: wgpu::TextureView,
    ids: wgpu::TextureView,
    shade_bind: wgpu::BindGroup,
    final_bind: wgpu::BindGroup,
    /// Every blurred size, and what it is made from.
    blurs: Vec<(wgpu::TextureView, wgpu::BindGroup)>,
}

pub struct PatchDraw {
    uniform: wgpu::Buffer,
    images: wgpu::Buffer,
    data_layout: wgpu::BindGroupLayout,
    shade_layout: wgpu::BindGroupLayout,
    final_layout: wgpu::BindGroupLayout,
    shrink_layout: wgpu::BindGroupLayout,
    sun_pipe: wgpu::RenderPipeline,
    near_pipe: wgpu::RenderPipeline,
    top_pipe: wgpu::RenderPipeline,
    shrink_pipe: wgpu::RenderPipeline,
    ball_pipe: wgpu::RenderPipeline,
    shade_pipe: wgpu::RenderPipeline,
    final_pipe: wgpu::RenderPipeline,
    sun_map: wgpu::TextureView,
    near_map: wgpu::TextureView,
    top_map: wgpu::TextureView,
    top_levels: Vec<wgpu::TextureView>,
    top_depth: wgpu::TextureView,
    sun_bind: wgpu::BindGroup,
    shrink_binds: Vec<wgpu::BindGroup>,
    sampler: wgpu::Sampler,
    edge_sampler: wgpu::Sampler,
    targets: Option<Targets>,
    /// Images of the patch drawn in the last frame.
    pub drawn: usize,
}

const BOTH: wgpu::ShaderStages = wgpu::ShaderStages::VERTEX_FRAGMENT;

fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: BOTH,
        ty,
        count: None,
    }
}

fn buffer(uniform: bool) -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty: match uniform {
            true => wgpu::BufferBindingType::Uniform,
            false => wgpu::BufferBindingType::Storage { read_only: true },
        },
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

fn texture(sample_type: wgpu::TextureSampleType) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    }
}

const RAW: wgpu::TextureSampleType = wgpu::TextureSampleType::Float { filterable: false };
const SMOOTH: wgpu::TextureSampleType = wgpu::TextureSampleType::Float { filterable: true };

/// A pipeline of the patch's shaders.
struct Pipe<'a> {
    vs: &'a str,
    fs: &'a str,
    groups: &'a [Option<&'a wgpu::BindGroupLayout>],
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
    depth: bool,
}

impl Pipe<'_> {
    fn build(self, device: &wgpu::Device, module: &wgpu::ShaderModule) -> wgpu::RenderPipeline {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(self.fs),
            bind_group_layouts: self.groups,
            immediate_size: 0,
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.fs),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(self.vs),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(self.fs),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.format,
                    blend: self.blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: self.depth.then(|| wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        })
    }
}

fn make_texture(
    device: &wgpu::Device,
    label: &str,
    size: (u32, u32),
    levels: u32,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    entries: &[(u32, wgpu::BindingResource<'_>)],
) -> wgpu::BindGroup {
    let entries: Vec<_> = entries
        .iter()
        .map(|(binding, resource)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ring patch"),
        layout,
        entries: &entries,
    })
}

/// One render pass with one colour target.
fn pass<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    label: &str,
    view: &wgpu::TextureView,
    clear: Option<wgpu::Color>,
    depth: Option<&wgpu::TextureView>,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: clear.map_or(wgpu::LoadOp::Load, wgpu::LoadOp::Clear),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: depth.map(|view| wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Discard,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// Where the images of a patch lie: `x + size, y - shift` and `y + size`.
pub fn image_offset(size: f64, shift: f64, kx: i32, ky: i32) -> DVec2 {
    DVec2::new(kx as f64 * size, ky as f64 * size - kx as f64 * shift)
}

/// The images in front of the camera and within `reach` radii of it, nearest
/// first. `view_proj` and `eye` are in radii.
fn images_in_view(size: f64, shift: f64, view_proj: Mat4, eye: Vec3, reach: f32) -> Vec<Vec4> {
    // The patch's own half diagonal, with room for its height.
    let round = 0.7072 * size as f32 + 30.0;
    let rows = [0, 1, 2, 3].map(|k| view_proj.row(k));
    let planes = [
        rows[3] + rows[0],
        rows[3] - rows[0],
        rows[3] + rows[1],
        rows[3] - rows[1],
        rows[2],
    ];
    let seen = |at: Vec3| {
        planes
            .iter()
            .all(|p| p.dot(at.extend(1.0)) > -round * p.truncate().length())
    };
    let far = (reach + round) as f64;
    let span = |c: f64| {
        let k = |q: f64| (q / size).clamp(-1e4, 1e4) as i32;
        k(c - far) - 1..=k(c + far) + 1
    };
    let mut out = Vec::new();
    for kx in span(eye.x as f64) {
        let slid = eye.y as f64 + kx as f64 * shift;
        for ky in span(slid) {
            let at = image_offset(size, shift, kx, ky).as_vec2().extend(0.0);
            let away = (at - eye).length();
            if away < reach + round && seen(at) {
                out.push(at.extend(away));
            }
        }
    }
    out.sort_by(|a, b| a.w.total_cmp(&b.w));
    out
}

impl PatchDraw {
    pub fn new(ctx: &GpuContext, surface: wgpu::TextureFormat) -> Self {
        let device = &ctx.device;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cosmos-patch (rust-gpu)"),
            source: wgpu::util::make_spirv(PATCH_SPV),
        });
        let make = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let uniform = make("patch view", 208, wgpu::BufferUsages::UNIFORM);
        let images = make(
            "patch images",
            16 * IMAGES as u64,
            wgpu::BufferUsages::STORAGE,
        );
        let layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ring patch"),
                entries,
            })
        };
        let data: Vec<_> = (0..5).map(|k| entry(k, buffer(k == 0))).collect();
        let data_layout = layout(&data);
        let smp = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let sun = [entry(0, texture(RAW)), entry(1, texture(RAW))];
        let top = [entry(2, texture(SMOOTH)), entry(3, smp)];
        let ids = entry(4, texture(wgpu::TextureSampleType::Uint));
        let sun_layout = layout(&sun);
        let shrink_layout = layout(&top);
        let shade_layout = layout(&[sun[0], sun[1], top[0], top[1], ids]);
        let final_layout = layout(&[top[0], top[1], ids, entry(5, texture(RAW))]);

        // The sun maps keep the highest point, which takes a blend. Not every
        // card can blend 32 bits; 16 are enough to look right.
        let fine = wgpu::Features::FLOAT32_BLENDABLE;
        let height = match device.features().contains(fine) {
            true => wgpu::TextureFormat::R32Float,
            false => wgpu::TextureFormat::R16Float,
        };
        let highest = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Max,
        };
        let highest = Some(wgpu::BlendState {
            color: highest,
            alpha: highest,
        });
        let build = |vs, fs, groups: &[Option<&wgpu::BindGroupLayout>], format, blend, depth| {
            let pipe = Pipe {
                vs,
                fs,
                groups,
                format,
                blend,
                depth,
            };
            pipe.build(device, &module)
        };
        let d = Some(&data_layout);
        let sun_pipe = build("sun_vs", "sun_fs", &[d], height, highest, false);
        let near_pipe = build("near_vs", "sun_fs", &[d], height, highest, false);
        let groups = [d, Some(&sun_layout)];
        let top_pipe = build("top_vs", "top_fs", &groups, HDR_FORMAT, None, true);
        let groups = [None, Some(&shrink_layout)];
        let shrink_pipe = build("full_vs", "shrink_fs", &groups, HDR_FORMAT, None, false);
        let id_format = wgpu::TextureFormat::R32Uint;
        let ball_pipe = build("ball_vs", "ball_fs", &[d], id_format, None, true);
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let groups = [d, Some(&shade_layout)];
        let shade_pipe = build("full_vs", "shade_fs", &groups, HDR_FORMAT, over, false);
        let groups = [d, Some(&final_layout)];
        let final_pipe = build("full_vs", "final_fs", &groups, surface, None, false);

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 16,
            ..Default::default()
        });
        let map = |label, size| {
            make_texture(device, label, (size, size), 1, height).create_view(&Default::default())
        };
        let sun_map = map("sun map", MAP);
        let near_map = map("near sun map", NEAR_MAP);
        let top_size = (TOP, TOP);
        let top = make_texture(device, "patch from above", top_size, TOP_LEVELS, HDR_FORMAT);
        let top_levels: Vec<_> = (0..TOP_LEVELS)
            .map(|k| {
                top.create_view(&wgpu::TextureViewDescriptor {
                    base_mip_level: k,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let depth = make_texture(device, "top depth", top_size, 1, DEPTH_FORMAT);
        let view = wgpu::BindingResource::TextureView;
        let sun_bind = bind(
            device,
            &sun_layout,
            &[(0, view(&sun_map)), (1, view(&near_map))],
        );
        let shrink_binds = top_levels[..TOP_LEVELS as usize - 1]
            .iter()
            .map(|level| {
                let smp = wgpu::BindingResource::Sampler(&sampler);
                bind(device, &shrink_layout, &[(2, view(level)), (3, smp)])
            })
            .collect();
        Self {
            uniform,
            images,
            data_layout,
            shade_layout,
            final_layout,
            shrink_layout,
            sun_pipe,
            near_pipe,
            top_pipe,
            shrink_pipe,
            ball_pipe,
            shade_pipe,
            final_pipe,
            sun_map,
            near_map,
            top_map: top.create_view(&Default::default()),
            top_levels,
            top_depth: depth.create_view(&Default::default()),
            sun_bind,
            shrink_binds,
            sampler,
            edge_sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            targets: None,
            drawn: 0,
        }
    }

    fn ensure_targets(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let make = |label, format| {
            make_texture(device, label, size, 1, format).create_view(&Default::default())
        };
        let hdr = make("patch light", HDR_FORMAT);
        let id_format = wgpu::TextureFormat::R32Uint;
        let id_texture = make_texture(device, "patch spheres", size, 1, id_format);
        let ids = id_texture.create_view(&Default::default());
        let view = wgpu::BindingResource::TextureView;
        let shade_bind = bind(
            device,
            &self.shade_layout,
            &[
                (0, view(&self.sun_map)),
                (1, view(&self.near_map)),
                (2, view(&self.top_map)),
                (3, wgpu::BindingResource::Sampler(&self.sampler)),
                (4, view(&ids)),
            ],
        );
        let half = ((size.0 / 2).max(1), (size.1 / 2).max(1));
        let levels = BLURS.min(half.0.min(half.1).ilog2() + 1);
        let blurred = make_texture(device, "patch glow", half, levels, HDR_FORMAT);
        let level = |k| {
            blurred.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: k,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let smp = wgpu::BindingResource::Sampler(&self.edge_sampler);
        let blurs = (0..levels)
            .map(|k| {
                let from = if k == 0 { hdr.clone() } else { level(k - 1) };
                let from = wgpu::BindingResource::TextureView(&from);
                let from = [(2, from), (3, smp.clone())];
                (level(k), bind(device, &self.shrink_layout, &from))
            })
            .collect();
        let blurred = blurred.create_view(&Default::default());
        let final_bind = bind(
            device,
            &self.final_layout,
            &[
                (2, view(&blurred)),
                (3, smp),
                (4, view(&ids)),
                (5, view(&hdr)),
            ],
        );
        self.targets = Some(Targets {
            size,
            #[cfg(test)]
            id_texture,
            hdr,
            depth: make("patch depth", DEPTH_FORMAT),
            ids,
            shade_bind,
            final_bind,
            blurs,
        });
    }

    /// Record everything into `encoder`, ending in `surface`. `backdrop` draws
    /// the sky and the planet.
    pub fn encode(
        &mut self,
        ctx: &GpuContext,
        backdrop: &mut Renderer,
        encoder: &mut wgpu::CommandEncoder,
        surface: &wgpu::TextureView,
        size: (u32, u32),
        scene: &Scene<'_>,
    ) {
        self.ensure_targets(&ctx.device, size);
        let (n, side) = (scene.particles as u32, scene.size as f32);
        let aspect = size.0 as f32 / size.1 as f32;
        let (view_proj, right, up) = scene.camera.matrices(aspect);
        let view_proj = view_proj * Mat4::from_scale(Vec3::splat(1.0 / UNIT));
        let eye = scene.camera.eye() * UNIT;
        let tan = (0.5 * scene.camera.fov_y).tan();
        let pixel = 2.0 * tan / size.1 as f32;

        // Leave the smallest spheres to the far ring, and more of them if there
        // would be too many.
        let mut smallest = SMALLEST;
        let images = loop {
            let reach = 1.0 / (smallest * pixel);
            let list = images_in_view(scene.size, scene.shown.shift, view_proj, eye, reach);
            let most = (SPHERES / scene.particles).clamp(1, IMAGES);
            if list.len() <= most || smallest > 50.0 {
                break list.into_iter().take(most).collect::<Vec<_>>();
            }
            smallest *= 1.2;
        };
        self.drawn = images.len();
        let words = |v: &[Vec4]| -> Vec<u8> {
            let all = v.iter().flat_map(|q| q.to_array());
            all.flat_map(f32::to_le_bytes).collect()
        };
        let offsets: Vec<_> = images.iter().map(|q| q.truncate().extend(0.0)).collect();
        ctx.queue.write_buffer(&self.images, 0, &words(&offsets));

        // The finer sun map covers what is in front of the camera.
        let target = scene.camera.now.target * UNIT;
        // From far enough away the other one is as fine.
        let half = (1.3 * scene.camera.now.distance * UNIT).max(8.0);
        let half = if half < 0.35 * side { half } else { 0.0 };
        let texel = SUN_TEXEL * pixel * scene.camera.now.distance * UNIT;
        let sun_used = ((side / texel) as u32).clamp(256, MAP);
        let sky = 1.0 - (1.0 - scene.distance.powi(-2)).max(0.0).sqrt();
        let mut frame: Vec<Vec4> = (0..4).map(|k| view_proj.col(k)).collect();
        frame.extend([
            eye.extend(pixel),
            right.extend(tan * aspect),
            up.extend(tan),
            SUN.normalize().extend(scene.exposure),
            Vec3::NEG_X.extend(sky),
            Vec4::new(
                side,
                scene.shown.shift as f32,
                scene.shown.step_shift as f32,
                size.0 as f32,
            ),
            Vec4::new(target.x, target.y, half, size.1 as f32),
            Vec4::new(2.0 * smallest, smallest, NEAR_MAP as f32, GLOW),
        ]);
        let mut frame = words(&frame);
        for k in [n, scene.shown.m, sun_used, TOP] {
            frame.extend_from_slice(&k.to_le_bytes());
        }
        ctx.queue.write_buffer(&self.uniform, 0, &frame);

        let shared = [&scene.shown.pos, &scene.shown.cells, &scene.shown.start]
            .map(|h| SharedAllocation::of_handle(ctx, h));
        let cells = scene.shown.m as u64 * scene.shown.m as u64 + 1;
        let sizes = [16 * n as u64, 4 * n as u64, 4 * cells];
        let [pos, cell, start] =
            [0, 1, 2].map(|k| wgpu::BindingResource::Buffer(shared[k].binding(sizes[k])));
        let data = bind(
            &ctx.device,
            &self.data_layout,
            &[
                (0, self.uniform.as_entire_binding()),
                (1, pos),
                (2, self.images.as_entire_binding()),
                (3, cell),
                (4, start),
            ],
        );
        let t = self.targets.as_ref().expect("made above");

        planet_and_sky(ctx, backdrop, encoder, t, scene, size);

        let low = Some(wgpu::Color {
            r: -1.0e4,
            ..wgpu::Color::BLACK
        });
        let sides = if n <= EDGES { 4 } else { 1 };
        let near_count = if half > 0.0 { n } else { 0 };
        for (map, used, pipe, count) in [
            (&self.sun_map, sun_used, &self.sun_pipe, sides * n),
            (&self.near_map, NEAR_MAP, &self.near_pipe, near_count),
        ] {
            if count == 0 {
                continue;
            }
            let mut p = pass(encoder, "patch sun map", map, low, None);
            p.set_viewport(0.0, 0.0, used as f32, used as f32, 0.0, 1.0);
            p.set_pipeline(pipe);
            p.set_bind_group(0, &data, &[]);
            p.draw(0..3, 0..count);
        }
        let none = Some(wgpu::Color::TRANSPARENT);
        {
            let (view, depth) = (&self.top_levels[0], Some(&self.top_depth));
            let mut p = pass(encoder, "patch from above", view, none, depth);
            p.set_pipeline(&self.top_pipe);
            p.set_bind_group(0, &data, &[]);
            p.set_bind_group(1, &self.sun_bind, &[]);
            p.draw(0..3, 0..sides * n);
        }
        for (view, from) in self.top_levels[1..].iter().zip(&self.shrink_binds) {
            let mut p = pass(encoder, "shrink", view, none, None);
            p.set_pipeline(&self.shrink_pipe);
            p.set_bind_group(1, from, &[]);
            p.draw(0..3, 0..1);
        }
        {
            let mut p = pass(encoder, "patch spheres", &t.ids, none, Some(&t.depth));
            p.set_pipeline(&self.ball_pipe);
            p.set_bind_group(0, &data, &[]);
            p.draw(0..3, 0..n * images.len() as u32);
        }
        let mut full = |label, view, clear, pipe, data: Option<&_>, group: &_| {
            let mut p = pass(encoder, label, view, clear, None);
            p.set_pipeline(pipe);
            p.set_bind_group(0, data, &[]);
            p.set_bind_group(1, group, &[]);
            p.draw(0..3, 0..1);
        };
        let (shade, last) = (&self.shade_pipe, &self.final_pipe);
        full(
            "patch light",
            &t.hdr,
            None,
            shade,
            Some(&data),
            &t.shade_bind,
        );
        for (view, from) in &t.blurs {
            full("patch glow", view, none, &self.shrink_pipe, None, from);
        }
        full("patch", surface, none, last, Some(&data), &t.final_bind);
    }
}

/// Decoration: the stars, and the planet as large as it looks from there.
fn planet_and_sky(
    ctx: &GpuContext,
    backdrop: &mut Renderer,
    encoder: &mut wgpu::CommandEncoder,
    t: &Targets,
    scene: &Scene<'_>,
    size: (u32, u32),
) {
    // The patch is a dot at this scale: the camera only turns.
    let camera = Camera {
        now: Pose {
            target: Vec3::ZERO,
            distance: 1e-3,
            ..scene.camera.now
        },
        ..Camera::new()
    };
    let (view_proj, right, up) = camera.matrices(size.0 as f32 / size.1 as f32);
    let frame = FrameUniform {
        view_proj,
        right,
        up,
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
    let at = [-PLANET * scene.distance, 0.0, 0.0];
    backdrop.encode_backdrop(
        &ctx.queue, encoder, &t.hdr, &t.depth, &frame, at, PLANET, TURN,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The images drawn are those the simulation collides with: one square out
    /// is `shift` further back.
    #[test]
    fn images_are_where_the_simulation_has_them() {
        let (size, shift) = (100.0, 30.0);
        assert_eq!(image_offset(size, shift, 1, 0), DVec2::new(100.0, -30.0));
        assert_eq!(image_offset(size, shift, -2, 1), DVec2::new(-200.0, 160.0));
    }

    /// Nothing within reach of the camera may be left out.
    #[test]
    fn every_image_in_view_is_listed() {
        let mut cam = Camera::new();
        for (k, (yaw, pitch, distance)) in [(0.3, 0.4, 2.0), (2.0, 1.5, 8.0), (4.0, 0.05, 0.1)]
            .into_iter()
            .enumerate()
        {
            cam.now = Pose {
                target: Vec3::new(0.4 * k as f32, -1.0, 0.0),
                yaw,
                pitch,
                distance,
            };
            let vp = cam.matrices(1.78).0 * Mat4::from_scale(Vec3::splat(1.0 / UNIT));
            let eye = cam.eye() * UNIT;
            let (size, shift, reach) = (150.0, 41.0, 1200.0);
            let list = images_in_view(size, shift, vp, eye, reach);
            for x in -40..40 {
                for y in -40..40 {
                    let p = Vec3::new(37.0 * x as f32, 37.0 * y as f32, 0.0);
                    let c = vp * p.extend(1.0);
                    let seen = c.w > 0.0 && c.x.abs() < c.w && c.y.abs() < c.w && c.z > 0.0;
                    if !seen || p.distance(eye) > reach {
                        continue;
                    }
                    let kx = (p.x as f64 / size).round();
                    let ky = ((p.y as f64 + kx * shift) / size).round();
                    let at = image_offset(size, shift, kx as i32, ky as i32);
                    let has = list
                        .iter()
                        .any(|q| (q.x as f64 - at.x).hypot(q.y as f64 - at.y) < 0.01);
                    assert!(has, "{p} from {eye}");
                }
            }
        }
    }

    /// Particles are drawn touching exactly when the simulation says that they
    /// touch, also across the sliding edge, and as large as they collide.
    #[test]
    fn spheres_touch_on_screen_when_they_touch() {
        use cosmos_gpu::patch::{Patch, Setup};
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut backdrop = Renderer::new(&ctx.device, &ctx.queue, format);
        let mut draw = PatchDraw::new(ctx, format);
        let size = 40.0;
        // A pair around the edge x = 20 and one inside it, `gap` apart.
        for (gap, touch) in [(-0.02f32, true), (0.10, false)] {
            let r = 2.0 + gap;
            let pos = [
                [20.0 - 0.6 * r, 3.0, 0.0],
                [-20.0 + 0.4 * r, 3.0, 0.0],
                [15.0, -3.0, 0.0],
                [15.0 + 0.6 * r, -3.0 + 0.8 * r, 0.0],
            ];
            let setup = Setup {
                size,
                steps: 500,
                restitution: 0.5,
                measure: false,
                hill: 0.0,
                contacts: true,
                push: 0.0,
            };
            let mut p = Patch::new(&ctx.client, setup, &pos, &[[0.0; 3]; 4]).expect("patch");
            let pairs = p.touching(&ctx.client, 0.0).expect("pairs");
            assert_eq!(pairs.len(), if touch { 2 } else { 0 });

            let mut camera = Camera::new();
            camera.now = Pose {
                target: Vec3::new(18.0 / UNIT, 0.0, 0.0),
                yaw: 0.0,
                pitch: 1.53,
                distance: 60.0 / UNIT,
            };
            let picture = (1000, 1000);
            let out = make_texture(&ctx.device, "out", picture, 1, format);
            let shown = p.shown(&ctx.client, 0.0);
            let scene = Scene {
                shown: &shown,
                particles: 4,
                size,
                camera: &camera,
                distance: 1.6,
                exposure: 1.0,
            };
            let mut enc = ctx.device.create_command_encoder(&Default::default());
            let view = out.create_view(&Default::default());
            draw.encode(ctx, &mut backdrop, &mut enc, &view, picture, &scene);
            let ids = &draw.targets.as_ref().expect("made").id_texture;
            let ids = crate::bench::encode_capture(&ctx.device, &mut enc, ids);
            ctx.queue.submit([enc.finish()]);
            ids.buffer
                .slice(..)
                .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
            ctx.device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("poll");
            let data = ids.buffer.slice(..).get_mapped_range().expect("mapped");
            // Pixels of each sphere, by its place on the image.
            let mut seen = std::collections::BTreeMap::<u32, Vec<[f32; 2]>>::new();
            for (y, row) in data.chunks(ids.row as usize).enumerate() {
                for (x, id) in row.as_chunks::<4>().0.iter().take(1000).enumerate() {
                    let id = u32::from_le_bytes(*id);
                    if id != 0 {
                        seen.entry(id).or_default().push([x as f32, y as f32]);
                    }
                }
            }
            let px = 1000.0 / (2.0 * (0.5 * camera.fov_y).tan() * 60.0);
            let centre = |v: &Vec<[f32; 2]>| {
                let sum = v.iter().fold([0.0; 2], |s, p| [s[0] + p[0], s[1] + p[1]]);
                sum.map(|s| s / v.len() as f32)
            };
            let whole: Vec<_> = seen
                .values()
                .filter(|v| {
                    let c = centre(v);
                    c.iter().all(|q| (q - 500.0).abs() < 8.0 * px)
                })
                .collect();
            assert_eq!(whole.len(), 4, "of {} spheres", seen.len());
            let mut close = 0;
            for (k, a) in whole.iter().enumerate() {
                let area = std::f32::consts::PI * px * px;
                let share = a.len() as f32 / area;
                assert!((share - 1.0).abs() < 0.02, "{share} of a disc of radius 1");
                for b in &whole[k + 1..] {
                    let (p, q) = (centre(a), centre(b));
                    if (p[0] - q[0]).hypot(p[1] - q[1]) > 3.0 * px {
                        continue;
                    }
                    close += 1;
                    let near = a
                        .iter()
                        .flat_map(|p| b.iter().map(|q| (p[0] - q[0]).hypot(p[1] - q[1])));
                    let near = near.fold(f32::MAX, f32::min);
                    if touch {
                        assert!(near < 1.5, "touching, but {near} pixels apart");
                    } else {
                        let apart = gap * px;
                        assert!((near - apart).abs() < 1.6, "{near} and not {apart} pixels");
                    }
                }
            }
            assert_eq!(close, 2);
            drop(data);
        }
    }
}
