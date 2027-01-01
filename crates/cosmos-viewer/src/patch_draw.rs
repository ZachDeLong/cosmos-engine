//! Draws a ring patch (`cosmos_gpu::patch`) as lit lumps of ice, with as many of
//! its images around it as the view needs. The shaders are Rust too, in
//! `shaders/cosmos-patch`; that file says what each pass does. Particles are
//! read from the simulation's own buffers.

use crate::camera::{Camera, Pose};
use crate::gpu_time::GpuTime;
use crate::patch_shapes::Shapes;
use crate::render::{DEPTH_FORMAT, FrameUniform, HDR_FORMAT, Renderer};
use cosmos_gpu::GpuContext;
use cosmos_gpu::patch::{Cover, Shown};
use cosmos_gpu::render::SharedAllocation;
use cosmos_gpu::sizes::Sizes;
use glam::{DVec2, Mat4, Vec2, Vec3, Vec4};

// The shaders use all of it, and they have no `clamp`.
#[allow(dead_code, clippy::manual_clamp)]
#[path = "../../../shaders/cosmos-patch/src/far.rs"]
mod far;
use far::Far;
// What a pixel shows.
#[allow(dead_code)]
#[path = "../../../shaders/cosmos-patch/src/ids.rs"]
mod ids;

/// SPIR-V built from `shaders/cosmos-patch` (see docs/DEVELOPING.md, GPU).
pub const PATCH_SPV: &[u8] = include_bytes!("../shaders/cosmos_patch.spv");
/// Particle radii in one of the camera's units, so that [`Camera`]'s limits
/// reach from a few particles to a few patches.
pub const UNIT: f32 = 100.0;

/// Pixels along the two sun maps.
const MAP: u32 = 2048;
const NEAR_MAP: u32 = 4096;
/// Width of a texel of the first sun map in pixels of the image, in the middle
/// of the view, and the most it may be in radii, to have shadows of single
/// particles. The map is used in part when all of it would be finer.
const SUN_TEXEL: f32 = 2.4;
const SUN_RADII: f32 = 0.6;
/// Most images of the patch, and most spheres sent to the GPU, in one frame.
const IMAGES: usize = ids::IMAGES as usize;
const SPHERES: usize = 8_000_000;
/// Groups of images that need about as many spheres, half as many every
/// `OCTAVE` groups, and the bit above which an instance number holds its group.
const GROUPS: usize = 48;
const OCTAVE: f32 = 4.0;
const GROUP: u32 = 26;
/// No particle worth drawing is this far from the plane z = 0, unless a boulder
/// has thrown it there ([`Scene::top`]).
pub const HEIGHT: f32 = 60.0;
/// Most particles are no further from it than this.
const USUAL: f32 = 5.0;
/// The finer sun map reaches this many times as far as the camera looks. The
/// other one is too coarse for spheres closer than that.
const CLOSE: f32 = 3.5;
/// Between two steps particles leave the patch by at most this share of its
/// side: at 500 steps an orbit, the edges slide by 0.0095 of it.
const BEYOND: f32 = 0.01;
/// Sizes of the blurred picture, from half the image down, and its strength.
const BLURS: u32 = 5;
const GLOW: f32 = 0.06;
/// Radius in pixels of the smallest spheres. Further away than where a
/// particle is as small as that, fewer and larger spheres are drawn (`Far`).
const SMALLEST: f32 = 1.25;
/// Further away than that, the light of all particles together takes the place
/// of this much of the picture. The rest keeps the look of single ones.
const TOGETHER: f32 = 0.8;
/// The same for pieces of many sizes. A few large ones that stand for many are a
/// coarser grain, and drown what lies under it sooner.
const TOGETHER_MIXED: f32 = 0.92;
/// The ring has thinned out to nothing this many pixels below the horizon, seen
/// from `LOW` radii above the plane or more. It starts at `THIN` times as many.
const HORIZON: f32 = 4.0;
const THIN: f32 = 20.0;
const LOW: f32 = 50.0;
/// Particles lie this far above and below the plane, so the eye is never seen as
/// closer to it.
const LAYER: f32 = 20.0;
/// Up to this many particles, those on the edges of the maps are drawn on both
/// sides. With more, one particle is about a texel there.
const EDGES: u32 = 200_000;

/// The parts of a frame, for [`GpuTime`], that work on every pixel.
pub const PIXELS: [&str; 4] = [SKY, LIGHT, GLOW_PASS, OUTLINES];
const NEAR_SUN: &str = "near sun map";
const SKY: &str = "planet and sky";
const LIGHT: &str = "light";
const GLOW_PASS: &str = "glow";
const OUTLINES: &str = "outlines";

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
    /// Of the particles, or `None` if all have radius 1.
    pub sizes: Option<Sizes>,
    /// Side of the patch in particle radii.
    pub size: f64,
    pub camera: &'a Camera,
    /// Which image the camera's middle one is, counted from the start: how many
    /// patches out, and how many forward before they began to slide.
    pub home: [i64; 2],
    /// Distance to the planet's centre over the planet's radius.
    pub distance: f32,
    pub exposure: f32,
    /// How far particles are from the plane, root mean square, and about how
    /// far apart clumps are, or 0 without gravity. In radii.
    pub height: f32,
    pub clumps: f32,
    /// How far from the plane particles are drawn, in radii.
    pub top: f32,
    /// Share of the pixels to draw along each side. Below 1 the picture is
    /// enlarged at the end.
    pub share: f32,
}

struct Targets {
    size: (u32, u32),
    /// The finished picture before it is enlarged.
    small: Option<wgpu::TextureView>,
    /// Which sphere each pixel shows: image times particles + slot + 1.
    #[cfg(test)]
    id_texture: wgpu::Texture,
    #[cfg(test)]
    hdr_texture: wgpu::Texture,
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
    /// The boulder in the two sun maps and in the picture, and its data when
    /// there is none.
    boulder_pipes: [wgpu::RenderPipeline; 3],
    no_boulder: wgpu::Buffer,
    shrink_pipe: wgpu::RenderPipeline,
    ball_pipe: wgpu::RenderPipeline,
    shade_pipe: wgpu::RenderPipeline,
    final_pipe: wgpu::RenderPipeline,
    sun_map: wgpu::TextureView,
    near_map: wgpu::TextureView,
    sampler: wgpu::Sampler,
    /// What the pieces look like, and whether this card draws them in the
    /// simpler grade: outlines and large relief, but no frost and no shadow of a
    /// piece on itself.
    shapes: Shapes,
    pub simple: bool,
    /// Format of the window, and what enlarges a smaller picture to it, once
    /// that was needed.
    format: wgpu::TextureFormat,
    enlarge: Option<wgpu::util::TextureBlitter>,
    targets: Option<Targets>,
    /// The card can look up how many instances to draw, so that it can leave out
    /// particles that are not in view.
    parts: bool,
    /// What it looked up last, kept until it has drawn that.
    draws: Option<cubecl::server::Handle>,
    /// With the images in the opposite order.
    #[cfg(test)]
    backwards: bool,
    /// Images of the patch in the last frame, and spheres sent to the GPU at
    /// most.
    pub drawn: (usize, usize),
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
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        })
    }
}

pub fn make_texture(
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
                // Infinitely far away.
                load: wgpu::LoadOp::Clear(0.0),
                // The light is worked out at the place that it tells.
                store: wgpu::StoreOp::Store,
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

/// From particle radii to the image, for a camera at `eye` that looks along
/// `up` x `right`. `tan` is that of half the field of view, across and up.
/// Depth is 1 close to the eye and 0 at infinity.
fn endless(eye: Vec3, right: Vec3, up: Vec3, tan: [f32; 2]) -> Mat4 {
    const NEAR: f32 = 0.05;
    let ahead = up.cross(right);
    let (x, y) = (right / tan[0], up / tan[1]);
    let row = |v: Vec3| v.extend(-v.dot(eye));
    let near = Vec4::new(0.0, 0.0, 0.0, NEAR);
    Mat4::from_cols(row(x), row(y), near, row(ahead)).transpose()
}

/// An image of the patch in view.
#[derive(Clone, Copy, Debug)]
struct Seen {
    at: Vec3,
    /// How many patches out and forward, by [`Look::shift`].
    place: [i32; 2],
    /// Particles ranked higher than this are drawn nowhere in it.
    limit: f32,
}

/// What a camera sees of the endless ring.
struct Look {
    size: f64,
    /// As the simulation has it, or one `size` less: at most half of `size`.
    shift: f64,
    /// Whether it is less.
    less: bool,
    eye: Vec3,
    /// What is on the positive side of all of them is in the picture.
    planes: [Vec4; 5],
    far: Far,
    /// How far from the plane and how far outside of its image anything is
    /// drawn.
    top: f32,
    beside: f32,
    /// Radius of the largest particle.
    most: f32,
}

impl Look {
    fn new(size: f64, shift: f64, view_proj: Mat4, eye: Vec3, far: Far) -> Self {
        let row = |k| view_proj.row(k);
        let planes = [
            row(3),
            row(3) + row(0),
            row(3) - row(0),
            row(3) + row(1),
            row(3) - row(1),
        ];
        let less = shift > 0.5 * size;
        Self {
            size,
            shift: if less { shift - size } else { shift },
            less,
            eye,
            planes,
            far,
            top: HEIGHT,
            beside: BEYOND * size as f32,
            most: 1.0,
        }
    }

    /// With particles as high as `top` and as large as `most`, and a boulder of
    /// this radius.
    fn with(self, top: f32, radius: f32, most: f32) -> Self {
        Self {
            most,
            top: top.max(radius),
            beside: self.beside + radius,
            ..self
        }
    }

    /// The images in view and not further away than the ring reaches. Stops a
    /// little after [`IMAGES`].
    fn images(&self) -> Vec<Seen> {
        let (size, eye) = (self.size, self.eye.as_dvec3());
        let kx = (eye.x / size).round();
        let ky = ((eye.y + kx * self.shift) / size).round();
        // Rows lean by up to half an image each.
        let half = (1.5 * self.far.end as f64 / size) as i32 + 2;
        let span = (2 * half as u32).next_power_of_two() as i32;
        let mut out = Vec::new();
        self.add(kx as i32 - span / 2, ky as i32 - span / 2, span, &mut out);
        out
    }

    /// How far away the nearest particle of a box in the plane may be, or `None`
    /// if none of them can be in the picture. `at` is its middle, `half` half its
    /// width.
    fn sees(&self, at: Vec3, half: Vec2) -> Option<f32> {
        // With what is just outside, and the size of the largest sphere there.
        let to = (at - self.eye).truncate().abs();
        let largest = ((to + half).length() / self.far.from).max(1.0);
        let half = half + self.beside + 2.0 * largest * self.most;
        let away = (to - half)
            .max(Vec2::ZERO)
            .extend(self.eye.z.abs() - self.top)
            .max(Vec3::ZERO)
            .length();
        let half = half.extend(self.top);
        let outside = |p: &Vec4| p.dot(at.extend(1.0)) + p.truncate().abs().dot(half) < 0.0;
        (away <= self.far.end && !self.planes.iter().any(outside)).then_some(away)
    }

    /// Which of the `m` columns of cells in an image may be in the picture: the
    /// first, and the one after the last. A column runs along the orbit.
    fn columns(&self, s: &Seen, m: u32) -> Option<[u32; 2]> {
        const STRIPS: u32 = 128;
        let side = self.size as f32;
        let half = 0.5 * Vec2::new(side / STRIPS as f32, side);
        let seen = |k: &u32| {
            let x = s.at.x - 0.5 * side + (2 * k + 1) as f32 * half.x;
            self.sees(s.at.with_x(x), half).is_some()
        };
        let (first, last) = ((0..STRIPS).find(seen)?, (0..STRIPS).rfind(seen)?);
        Some([first * m / STRIPS, ((last + 1) * m).div_ceil(STRIPS)])
    }

    /// Which of them have particles that may cast a shadow on the finer sun map:
    /// one range, or two over the edge of the patch.
    fn shading(&self, near: &Near, m: u32) -> Vec<[u32; 2]> {
        let sun = SUN.normalize();
        let slant = (sun.x.abs() * self.top + self.most) / sun.z;
        let reach = near.half + slant + self.beside;
        let wide = (2.0 * reach as f64 / self.size * f64::from(m)) as u32 + 2;
        if wide >= m {
            return vec![[0, m]];
        }
        let first = (f64::from(near.at.x - reach) / self.size + 0.5).rem_euclid(1.0);
        let first = ((first * f64::from(m)) as u32).min(m - 1);
        match first + wide {
            end if end <= m => vec![[first, end]],
            end => vec![[first, m], [0, end - m]],
        }
    }

    /// Add those from a square of `span` times `span` images, or none if the
    /// whole square is out of sight.
    fn add(&self, kx: i32, ky: i32, span: i32, out: &mut Vec<Seen>) {
        if out.len() > IMAGES {
            return;
        }
        // The box around them. Together they lean by one shift for every image
        // outwards.
        let first = image_offset(self.size, self.shift, kx, ky);
        let last = image_offset(self.size, self.shift, kx + span - 1, ky + span - 1);
        let at = (0.5 * (first + last)).as_vec2().extend(0.0);
        let mut half = (0.5 * span as f64 * DVec2::splat(self.size)).as_vec2();
        half.y += (0.5 * (span - 1) as f64 * self.shift.abs()) as f32;
        let Some(away) = self.sees(at, half) else {
            return;
        };
        if span > 1 {
            let half = span / 2;
            for k in 0..4 {
                self.add(kx + k % 2 * half, ky + k / 2 * half, half, out);
            }
            return;
        }
        let far = Far {
            from: self.far.from * self.most.min(far::LARGE),
            ..self.far
        };
        let limit = Far::limit(far.share(away)).min(1.0);
        if limit > 0.0 {
            let place = [kx, ky];
            out.push(Seen { at, place, limit });
        }
    }

    /// The particle that an image starts counting at, of `n`. It belongs to the
    /// image and stays the same while that slides along: `turns` is how many
    /// whole patches the next one out has slid back, and `home` is the middle
    /// image, both counted from the start.
    fn first(&self, s: &Seen, home: [i64; 2], turns: i64, n: u32) -> u32 {
        let [out, along] = s.place.map(i64::from);
        let turns = turns + i64::from(self.less);
        let place = [home[0] + out, home[1] + along + out * turns];
        // SplitMix64.
        let mix = |h: u64| {
            let h = h.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            let h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            h ^ (h >> 31)
        };
        let [a, b] = place.map(|k| k as u64);
        (mix(mix(a) ^ b) % u64::from(n)) as u32
    }
}

/// The finer sun map.
#[derive(Clone, Copy, Debug, Default)]
struct Near {
    at: Vec2,
    /// Half its width.
    half: f32,
    /// Texels along one side.
    texels: u32,
}

/// The finer sun map covers what a camera at `eye` sees of the ring, up to
/// `CLOSE` times as far away as the point it looks at, or as far as fits into a
/// patch of side `side`. `None` if the other map will do, or nothing in view is
/// that close. A pixel is `pixel` wide at distance 1, and `most` is the radius of the
/// largest piece.
#[allow(clippy::too_many_arguments)]
fn near_map(
    eye: Vec3,
    right: Vec3,
    up: Vec3,
    tan: [f32; 2],
    middle: f32,
    side: f32,
    pixel: f32,
    most: f32,
) -> Option<Near> {
    let wanted = SUN_TEXEL * pixel * middle;
    let too_coarse = side / MAP as f32 / wanted;
    if too_coarse <= 1.0 {
        return None;
    }
    // It starts out as coarse as the other one, so that the change does not show.
    let texel = wanted * (1.0 - 0.6 * ((too_coarse - 1.0) / 0.5).min(1.0));
    let ahead = up.cross(right);
    // Along the lower and the upper edge of the picture, and how far away the
    // ring's two sides are there.
    let rays: [(Vec3, f32); 12] = std::array::from_fn(|k| {
        let [x, y, z] = [k % 3, k / 3 % 2, k / 6].map(|k| k as f32);
        let across = right * (tan[0] * (x - 1.0)) + up * (tan[1] * (2.0 * y - 1.0));
        let dir = (ahead + across).normalize();
        let hit = (USUAL * (2.0 * z - 1.0) - eye.z) / dir.z;
        (dir, if hit > 0.0 { hit } else { f32::MAX })
    });
    // What is above the plane casts its shadow to the side.
    let sun = SUN.normalize();
    let beside = USUAL * sun.truncate().length() / sun.z + 2.0 * most;
    let cover = |most: f32| {
        let at = rays.map(|(dir, hit)| (eye + dir * hit.min(most)).truncate());
        let lo = at.into_iter().reduce(Vec2::min).expect("twelve");
        let hi = at.into_iter().reduce(Vec2::max).expect("twelve");
        // The shaders leave out the outermost two in a hundred.
        let half = (0.5 * (hi - lo).max_element() + beside) / 0.97;
        (0.5 * (lo + hi), half)
    };
    let limit = 0.42 * side;
    let mut most = CLOSE * middle;
    if cover(most).1 > limit {
        let (mut fits, mut too_much) = (0.0, most);
        for _ in 0..20 {
            let half_way = 0.5 * (fits + too_much);
            match cover(half_way).1 > limit {
                true => too_much = half_way,
                false => fits = half_way,
            }
        }
        most = fits;
    }
    let nearest = rays.iter().map(|r| r.1).fold(f32::MAX, f32::min);
    (nearest < most).then(|| {
        let (at, half) = cover(most);
        let texels = ((2.0 * half / texel) as u32).clamp(256, NEAR_MAP);
        Near { at, half, texels }
    })
}

/// Images that need about as many spheres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Group {
    /// The first of them in the list, and their number.
    first: u32,
    images: u32,
    /// Spheres to draw in each.
    spheres: u32,
}

/// Sort images into groups by the spheres they need, of `n` particles each.
fn group(images: &mut [Seen], n: u32) -> [Group; GROUPS] {
    let index = |s: &Seen| (-OCTAVE * s.limit.log2()).clamp(0.0, GROUPS as f32 - 1.0) as usize;
    images.sort_by_key(index);
    let mut groups = [Group::default(); GROUPS];
    for (k, g) in groups.iter_mut().enumerate() {
        g.spheres = (n as f32 * (-(k as f32) / OCTAVE).exp2()).ceil() as u32;
        g.first = images.partition_point(|s| index(s) < k) as u32;
        g.images = images.partition_point(|s| index(s) <= k) as u32 - g.first;
    }
    groups
}

/// What to draw in one frame.
struct Plan {
    look: Look,
    images: Vec<Seen>,
    groups: [Group; GROUPS],
    /// In all groups together.
    spheres: usize,
}

/// Plan a frame with a patch of `n` particles for a camera at `eye` that looks
/// at a point `middle` away and has pixels `pixel` wide at distance 1. Particles
/// are as high as `top` at most, there may be a boulder of this `radius`, and the
/// last is the radius of the largest particle.
#[allow(clippy::too_many_arguments)]
fn plan(
    size: f64,
    shift: f64,
    n: u32,
    view_proj: Mat4,
    eye: Vec3,
    middle: f32,
    pixel: f32,
    [top, radius, most_of_them]: [f32; 3],
) -> Plan {
    let side = size as f32;
    // Every sphere in every image has a number of its own.
    let most = ids::most_images(n) as usize;
    // Larger and fewer spheres if there would be too many, and a nearer end if
    // there would be too many images: 75 of them in a row are about as many as
    // there may be, seen at a low angle. What the camera looks at does not thin
    // out.
    let horizon = eye.z.abs().max(LOW) / (HORIZON * pixel);
    let mut smallest = SMALLEST;
    let mut end = horizon.min(75.0 * side).max(2.0 * middle);
    loop {
        let far = Far {
            from: 1.0 / (smallest * pixel),
            start: (end / THIN).max(1.2 * middle).min(0.8 * end),
            end,
            height: eye.z.abs().max(LAYER),
            depth: n as f32 * std::f32::consts::PI / (side * side),
        };
        let look = Look::new(size, shift, view_proj, eye, far).with(top, radius, most_of_them);
        let mut images = look.images();
        let groups = group(&mut images, n);
        let spheres = groups.iter().map(|g| (g.images * g.spheres) as usize);
        let spheres: usize = spheres.sum();
        if images.len() > most {
            end *= 0.8;
        } else if spheres > SPHERES.max(n as usize) && smallest < 50.0 {
            smallest *= 1.05;
        } else {
            return Plan {
                look,
                images,
                groups,
                spheres,
            };
        }
    }
}

impl PatchDraw {
    pub fn new(ctx: &GpuContext, surface: wgpu::TextureFormat) -> Self {
        let device = &ctx.device;
        let module = cosmos_gpu::render::rust_shader(device, "cosmos-patch (rust-gpu)", PATCH_SPV);
        let make = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let uniform = make("patch view", 1024, wgpu::BufferUsages::UNIFORM);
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
        let data: Vec<_> = (0..9).map(|k| entry(k, buffer(k == 0))).collect();
        let data_layout = layout(&data);
        let smp = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let blurred = [entry(2, texture(SMOOTH)), entry(3, smp)];
        let ids = entry(4, texture(wgpu::TextureSampleType::Uint));
        let raw = |k| entry(k, texture(RAW));
        let shrink_layout = layout(&blurred);
        let shade_layout = layout(&[raw(0), raw(1), ids, raw(6)]);
        let final_layout = layout(&[blurred[0], blurred[1], ids, raw(5)]);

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
        let shapes = Shapes::new(device, &ctx.queue, &module);
        let look = Some(&shapes.layout);
        let with = [d, None, look];
        let sun_pipe = build("sun_vs", "sun_fs", &with, height, highest, false);
        let near_pipe = build("near_vs", "sun_fs", &with, height, highest, false);
        let groups = [None, Some(&shrink_layout)];
        let shrink_pipe = build("full_vs", "shrink_fs", &groups, HDR_FORMAT, None, false);
        let id_format = wgpu::TextureFormat::R32Uint;
        let ball_pipe = build("ball_vs", "ball_fs", &with, id_format, None, true);
        let boulder_pipes = [
            build(
                "boulder_sun_vs",
                "boulder_sun_fs",
                &[d],
                height,
                highest,
                false,
            ),
            build(
                "boulder_near_vs",
                "boulder_sun_fs",
                &[d],
                height,
                highest,
                false,
            ),
            build("boulder_vs", "round_fs", &[d], id_format, None, true),
        ];
        let no_boulder = make("no boulder", 32, wgpu::BufferUsages::STORAGE);
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let groups = [d, Some(&shade_layout), look];
        let shade_pipe = build("full_vs", "shade_fs", &groups, HDR_FORMAT, over, false);
        let groups = [d, Some(&final_layout), look];
        let final_pipe = build("full_vs", "final_fs", &groups, surface, None, false);

        let map = |label, size| {
            make_texture(device, label, (size, size), 1, height).create_view(&Default::default())
        };
        let sun_map = map("sun map", MAP);
        let near_map = map("near sun map", NEAR_MAP);
        Self {
            uniform,
            images,
            data_layout,
            shade_layout,
            final_layout,
            shrink_layout,
            sun_pipe,
            near_pipe,
            boulder_pipes,
            no_boulder,
            shrink_pipe,
            ball_pipe,
            shade_pipe,
            final_pipe,
            sun_map,
            near_map,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            shapes,
            simple: device.adapter_info().device_type != wgpu::DeviceType::DiscreteGpu,
            format: surface,
            enlarge: None,
            targets: None,
            parts: (device.features()).contains(wgpu::Features::INDIRECT_FIRST_INSTANCE),
            draws: None,
            #[cfg(test)]
            backwards: false,
            drawn: (0, 0),
        }
    }

    /// Make the targets for a picture of this size, which gets enlarged or not.
    fn ensure_targets(&mut self, device: &wgpu::Device, size: (u32, u32), enlarge: bool) {
        let same = |t: &Targets| t.size == size && t.small.is_some() == enlarge;
        if self.targets.as_ref().is_some_and(same) {
            return;
        }
        let make = |label, format| {
            make_texture(device, label, size, 1, format).create_view(&Default::default())
        };
        let hdr_texture = make_texture(device, "patch light", size, 1, HDR_FORMAT);
        let hdr = hdr_texture.create_view(&Default::default());
        let id_format = wgpu::TextureFormat::R32Uint;
        let id_texture = make_texture(device, "patch spheres", size, 1, id_format);
        let ids = id_texture.create_view(&Default::default());
        let depth = make("patch depth", DEPTH_FORMAT);
        let view = wgpu::BindingResource::TextureView;
        let shade_bind = bind(
            device,
            &self.shade_layout,
            &[
                (0, view(&self.sun_map)),
                (1, view(&self.near_map)),
                (4, view(&ids)),
                (6, view(&depth)),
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
        let smp = wgpu::BindingResource::Sampler(&self.sampler);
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
            small: enlarge.then(|| make("patch small", self.format)),
            #[cfg(test)]
            id_texture,
            #[cfg(test)]
            hdr_texture,
            hdr,
            depth,
            ids,
            shade_bind,
            final_bind,
            blurs,
        });
    }

    /// Record everything into `encoder`, ending in `surface`. `backdrop` draws
    /// the sky and the planet. `time` gets a mark for every part.
    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &mut self,
        ctx: &GpuContext,
        backdrop: &mut Renderer,
        encoder: &mut wgpu::CommandEncoder,
        surface: &wgpu::TextureView,
        size: (u32, u32),
        scene: &Scene<'_>,
        time: &mut GpuTime,
    ) {
        let enlarge = scene.share < 1.0;
        let fewer = |k: u32| ((k as f32 * scene.share) as u32).max(1);
        let size = match enlarge {
            true => (fewer(size.0), fewer(size.1)),
            false => size,
        };
        self.ensure_targets(&ctx.device, size, enlarge);
        let (n, side) = (scene.particles as u32, scene.size as f32);
        let aspect = size.0 as f32 / size.1 as f32;
        let (_, right, up) = scene.camera.matrices(aspect);
        let eye = scene.camera.eye() * UNIT;
        let tan = (0.5 * scene.camera.fov_y).tan();
        let pixel = 2.0 * tan / size.1 as f32;
        let view_proj = endless(eye, right, up, [tan * aspect, tan]);

        let middle = scene.camera.now.distance * UNIT;
        let (width, shift) = (scene.size, scene.shown.shift);
        let boulder = scene.shown.boulder.as_ref();
        let radius = boulder.map_or(0.0, |b| b.radius as f32);
        let largest = scene.sizes.map_or(1.0, |s| s.most() as f32);
        let high = [scene.top, radius, largest];
        let plan = plan(width, shift, n, view_proj, eye, middle, pixel, high);
        self.drawn = (plan.images.len(), plan.spheres);
        #[cfg_attr(not(test), allow(unused_mut))]
        let Plan {
            look,
            mut images,
            mut groups,
            ..
        } = plan;
        #[cfg(test)]
        if self.backwards {
            images.reverse();
            groups = group(&mut images, n);
        }
        let words = |v: &[Vec4]| -> Vec<u8> {
            let all = v.iter().flat_map(|q| q.to_array());
            all.flat_map(f32::to_le_bytes).collect()
        };
        let first = |s| look.first(s, scene.home, scene.shown.turns, n) as f32;
        let offsets: Vec<_> = images.iter().map(|s| s.at.extend(first(s))).collect();
        ctx.queue.write_buffer(&self.images, 0, &words(&offsets));

        let near = near_map(
            eye,
            right,
            up,
            [tan * aspect, tan],
            middle,
            side,
            pixel,
            largest,
        );
        let near = near.unwrap_or_default();
        let smallest = scene.sizes.map_or(1.0, |s| s.least() as f32);
        let texel = (SUN_TEXEL * pixel * middle).min(SUN_RADII * smallest);
        let sun_used = ((side / texel) as u32).clamp(256, MAP);
        let sky = 1.0 - (1.0 - scene.distance.powi(-2)).max(0.0).sqrt();
        let together = if scene.sizes.is_some() {
            TOGETHER_MIXED
        } else {
            TOGETHER
        };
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
            Vec4::new(near.at.x, near.at.y, near.half, size.1 as f32),
            Vec4::new(look.far.from, look.far.start, look.far.end, GLOW),
            Vec4::new(look.far.height, look.far.depth, scene.clumps, radius),
            Vec4::new(
                scene.shown.cover.side as f32,
                scene.shown.cover.side.ilog2() as f32 - 1.0,
                scene.height,
                // The larger the pixels, the coarser the grain of the rest.
                1.0 - (1.0 - together) * scene.share,
            ),
        ]);
        let mut frame = words(&frame);
        let mut whole = vec![[n, scene.shown.m, sun_used, near.texels]];
        let top = (scene.top + 2.0 * radius).ceil() as u32;
        whole.extend((groups.iter()).map(|g| [g.first, g.spheres, (g.spheres == n) as u32, top]));
        frame.extend(whole.as_flattened().iter().flat_map(|k| k.to_le_bytes()));
        let fine = if self.simple { 0.0 } else { 1.0 };
        let [low, span] = scene.sizes.map_or([1.0, 0.0], |s| s.law());
        frame.extend(words(&[Vec4::new(fine, low, span, largest)]));
        ctx.queue.write_buffer(&self.uniform, 0, &frame);

        let (shown, bytes) = (scene.shown, 4 * n as u64);
        let map = &shown.cover.map;
        let shared = [&shown.pos, &shown.cells, &shown.start, &shown.slots, map]
            .map(|h| SharedAllocation::of_handle(ctx, h));
        let ends = 4 * (shown.m as u64 * shown.m as u64 + 1);
        let squares = 4 * Cover::len(shown.cover.side) as u64;
        let sizes = [4 * bytes, bytes, ends, bytes, squares];
        let [pos, cell, start, slots, cover] =
            [0, 1, 2, 3, 4].map(|k| wgpu::BindingResource::Buffer(shared[k].binding(sizes[k])));
        let ball = boulder.map(|b| SharedAllocation::of_handle(ctx, &b.ball));
        let ball = match &ball {
            Some(b) => wgpu::BindingResource::Buffer(b.binding(32)),
            None => self.no_boulder.as_entire_binding(),
        };
        let large = (scene.shown.large.as_ref())
            .map(|(lists, len)| (SharedAllocation::of_handle(ctx, lists), 4 * *len as u64));
        let large = match &large {
            Some((lists, bytes)) => wgpu::BindingResource::Buffer(lists.binding(*bytes)),
            None => self.no_boulder.as_entire_binding(),
        };
        let data = bind(
            &ctx.device,
            &self.data_layout,
            &[
                (0, self.uniform.as_entire_binding()),
                (1, pos),
                (2, self.images.as_entire_binding()),
                (3, cell),
                (4, start),
                (5, slots),
                (6, cover),
                (7, ball),
                (8, large),
            ],
        );
        // In large patches most particles are out of view. Of the images that
        // need all of them, and for the finer sun map, only the columns of cells
        // that may be in view are drawn.
        let m = scene.shown.m;
        let whole = groups[0].first..groups[0].first + groups[0].images;
        let mut columns = Vec::new();
        for (k, s) in (0..).zip(&images[whole.start as usize..whole.end as usize]) {
            columns.extend(look.columns(s, m).map(|[a, b]| [a, b, k * n]));
        }
        let of_images = columns.len() as u64;
        if near.texels > 0 {
            let shading = look.shading(&near, m).into_iter();
            columns.extend(shading.map(|[a, b]| [a, b, 0]));
        }
        let columns = (self.parts && !columns.is_empty()).then(|| {
            let draws = scene.shown.columns(&ctx.client, &columns);
            let draws = self.draws.insert(draws);
            let shared = SharedAllocation::of_handle(ctx, draws);
            (shared, columns.len() as u64)
        });
        let draw_columns = |p: &mut wgpu::RenderPass<'_>, which: std::ops::Range<u64>| {
            let (draws, _) = columns.as_ref().expect("asked before");
            for k in which {
                p.draw_indirect(draws.buffer(), draws.offset() + 16 * k);
            }
        };
        let t = self.targets.as_ref().expect("made above");

        time.mark(encoder, SKY);
        planet_and_sky(ctx, backdrop, encoder, t, scene, size);

        let low = Some(wgpu::Color {
            r: -1.0e4,
            ..wgpu::Color::BLACK
        });
        let sides = if n <= EDGES { 4 } else { 1 };
        let near_count = if near.texels > 0 { n } else { 0 };
        let [sun_boulder, near_boulder, boulder_pipe] = &self.boulder_pipes;
        for (name, map, used, pipe, count, of_boulder, sides) in [
            (
                "sun map",
                &self.sun_map,
                sun_used,
                &self.sun_pipe,
                sides * n,
                sun_boulder,
                4,
            ),
            (
                NEAR_SUN,
                &self.near_map,
                near.texels,
                &self.near_pipe,
                near_count,
                near_boulder,
                1,
            ),
        ] {
            if count == 0 {
                continue;
            }
            time.mark(encoder, name);
            let mut p = pass(encoder, "patch sun map", map, low, None);
            p.set_viewport(0.0, 0.0, used as f32, used as f32, 0.0, 1.0);
            p.set_pipeline(pipe);
            p.set_bind_group(0, &data, &[]);
            p.set_bind_group(2, &self.shapes.bind, &[]);
            match &columns {
                Some((_, all)) if name == NEAR_SUN => draw_columns(&mut p, of_images..*all),
                _ => p.draw(0..3, 0..count),
            }
            if boulder.is_some() {
                p.set_pipeline(of_boulder);
                p.draw(0..3, 0..sides);
            }
        }
        let none = Some(wgpu::Color::TRANSPARENT);
        time.mark(encoder, "spheres");
        {
            let mut p = pass(encoder, "patch spheres", &t.ids, none, Some(&t.depth));
            p.set_pipeline(&self.ball_pipe);
            p.set_bind_group(0, &data, &[]);
            p.set_bind_group(2, &self.shapes.bind, &[]);
            for (k, g) in (0..).zip(&groups) {
                let first = k << GROUP;
                match columns {
                    Some(_) if k == 0 => draw_columns(&mut p, 0..of_images),
                    _ => p.draw(0..3, first..first + g.images * g.spheres),
                }
            }
            if boulder.is_some() {
                p.set_pipeline(boulder_pipe);
                p.draw(0..3, 0..images.len() as u32);
            }
        }
        let full = |encoder: &mut _, label, view, clear, pipe, data: Option<&_>, group: &_| {
            let mut p = pass(encoder, label, view, clear, None);
            p.set_pipeline(pipe);
            p.set_bind_group(0, data, &[]);
            p.set_bind_group(1, group, &[]);
            if data.is_some() {
                p.set_bind_group(2, &self.shapes.bind, &[]);
            }
            p.draw(0..3, 0..1);
        };
        let (shade, last) = (&self.shade_pipe, &self.final_pipe);
        time.mark(encoder, LIGHT);
        full(
            encoder,
            "patch light",
            &t.hdr,
            None,
            shade,
            Some(&data),
            &t.shade_bind,
        );
        time.mark(encoder, GLOW_PASS);
        for (view, from) in &t.blurs {
            full(
                encoder,
                "patch glow",
                view,
                none,
                &self.shrink_pipe,
                None,
                from,
            );
        }
        time.mark(encoder, OUTLINES);
        full(
            encoder,
            "patch",
            t.small.as_ref().unwrap_or(surface),
            none,
            last,
            Some(&data),
            &t.final_bind,
        );
        if let Some(small) = &t.small {
            let make = || {
                wgpu::util::TextureBlitterBuilder::new(&ctx.device, self.format)
                    .sample_type(wgpu::FilterMode::Linear)
                    .build()
            };
            let blitter = self.enlarge.get_or_insert_with(make);
            blitter.copy(&ctx.device, encoder, small, surface);
        }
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
        fov_y: scene.camera.fov_y,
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

    mod creeping;
    mod pieces;

    /// The images drawn are those the simulation collides with: one square out
    /// is `shift` further back.
    #[test]
    fn images_are_where_the_simulation_has_them() {
        let (size, shift) = (100.0, 30.0);
        assert_eq!(image_offset(size, shift, 1, 0), DVec2::new(100.0, -30.0));
        assert_eq!(image_offset(size, shift, -2, 1), DVec2::new(-200.0, 160.0));
    }

    /// A camera's pose, and what it sees with the thinning far away put where
    /// `encode` would.
    fn look(size: f64, shift: f64, pose: Pose) -> (Look, Mat4) {
        let mut cam = Camera::new();
        cam.now = pose;
        let (_, right, up) = cam.matrices(1.78);
        let tan = (0.5 * cam.fov_y).tan();
        let eye = cam.eye() * UNIT;
        let view_proj = endless(eye, right, up, [1.78 * tan, tan]);
        let far = Far {
            from: 400.0,
            start: 700.0,
            end: 1500.0,
            height: eye.z.abs().max(LAYER),
            depth: 0.5,
        };
        (Look::new(size, shift, view_proj, eye, far), view_proj)
    }

    /// The projection agrees with the camera's own, but for the depth.
    #[test]
    fn the_projection_is_the_cameras() {
        let mut cam = Camera::new();
        for (yaw, pitch, distance) in [(0.3, 0.4, 2.0), (2.0, 1.5, 8.0), (4.0, 0.05, 0.1)] {
            cam.now = Pose {
                target: Vec3::new(0.4, -1.0, 0.0),
                yaw,
                pitch,
                distance,
            };
            let (theirs, right, up) = cam.matrices(1.78);
            let tan = (0.5 * cam.fov_y).tan();
            let ours = endless(cam.eye() * UNIT, right, up, [1.78 * tan, tan]);
            for at in [Vec3::ZERO, Vec3::new(0.5, 0.2, 0.1)] {
                let (a, b) = (theirs * at.extend(1.0), ours * (at * UNIT).extend(1.0));
                let (p, q) = (a.truncate() / a.w, b.truncate() / b.w);
                assert!((p.x - q.x).hypot(p.y - q.y) < 1e-3, "{p} and {q}");
                let away = b.w;
                assert!((q.z * away - 0.05).abs() < 1e-4, "depth {} at {away}", q.z);
            }
        }
    }

    /// No particle that would be drawn is left out, because its image is not in
    /// the list or its group has too few spheres.
    #[test]
    fn every_sphere_in_view_is_sent() {
        let particles = 5_000;
        for (k, (yaw, pitch, distance)) in [(0.3, 0.4, 2.0), (2.0, 1.5, 8.0), (4.0, 0.05, 0.1)]
            .into_iter()
            .enumerate()
        {
            let (size, shift) = (150.0, 30.0 + 40.0 * k as f64);
            let target = Vec3::new(0.4 * k as f32, -0.5, 0.0);
            let pose = Pose {
                target,
                yaw,
                pitch,
                distance,
            };
            let (look, view_proj) = look(size, shift, pose);
            let mut images = look.images();
            assert!(images.len() < IMAGES);
            let groups = group(&mut images, particles);
            let mut drawn = 0;
            for i in 0..200_000u32 {
                // Points spread evenly over a square around the eye.
                let (a, b) = (i as f64 * 0.754_877_67, i as f64 * 0.569_840_29);
                let up = [-9.0, 0.0, 14.0][i as usize % 3];
                let at = DVec2::new(a.fract() - 0.5, b.fract() - 0.5) * 3200.0;
                let p = at.as_vec2().extend(up) + look.eye.with_z(0.0);
                let c = view_proj * p.extend(1.0);
                let to = p - look.eye;
                let limit = Far::limit(look.far.share(to.length())).min(1.0);
                if c.w <= 0.0 || c.x.abs() > c.w || c.y.abs() > c.w || limit <= 0.0 {
                    continue;
                }
                drawn += 1;
                // Or in the next image, which it is about to leave.
                let past = [0.0, -0.95, 0.95][i as usize / 3 % 3] * BEYOND as f64 * size;
                let x = p.as_dvec3() + glam::DVec3::Y * past;
                let kx = (x.x / size).round();
                let ky = ((x.y + kx * shift) / size).round();
                let image = image_offset(size, shift, kx as i32, ky as i32).as_vec2();
                let slot = images
                    .iter()
                    .position(|s| s.at.truncate().distance(image) < 0.01)
                    .unwrap_or_else(|| panic!("no image at {image} for {p}"))
                    as u32;
                let g = groups
                    .iter()
                    .find(|g| (g.first..g.first + g.images).contains(&slot))
                    .expect("in a group");
                let needed = (limit * particles as f32).ceil() as u32;
                assert!(g.spheres >= needed, "{} of {needed} at {p}", g.spheres);
            }
            assert!(drawn > 500, "only {drawn} points in view");
        }
    }

    /// Everything close in view has its shadow from the finer sun map, and that
    /// never covers the patch twice.
    #[test]
    fn the_finer_sun_map_covers_what_is_close() {
        let side = 614.0;
        let sun = SUN.normalize();
        for (yaw, pitch, distance) in [
            (0.45, 0.55, 0.25),
            (0.75, 0.2, 0.16),
            (4.0, 1.5, 0.5),
            (2.0, -0.4, 0.3),
            (0.52, 0.25, 1.2),
            (0.55, 0.45, 1.9),
        ] {
            let mut cam = Camera::new();
            cam.now = Pose {
                target: Vec3::new(0.3, -0.2, 0.0),
                yaw,
                pitch,
                distance,
            };
            let (_, right, up) = cam.matrices(1.78);
            let tan = (0.5 * cam.fov_y).tan();
            let (eye, middle) = (cam.eye() * UNIT, distance * UNIT);
            let near = near_map(
                eye,
                right,
                up,
                [1.78 * tan, tan],
                middle,
                side,
                tan / 540.0,
                1.0,
            );
            let Near { at, half, texels } = near.expect("the ring is close");
            assert!((256..=NEAR_MAP).contains(&texels));
            assert!(2.0 * half / texels as f32 <= 1.01 * side / MAP as f32);
            assert!(half <= 0.42 * side, "{half} at {distance}");
            // Larger ones have to stop short, but not of what is in front.
            let reach = if distance < 1.0 { CLOSE } else { 1.0 } * middle;
            let mut seen = 0;
            for i in 0..5_000 {
                let (a, b) = (i as f32 * 0.754_877_7, i as f32 * 0.569_840_3);
                let (x, y) = (2.0 * a.fract() - 1.0, 2.0 * b.fract() - 1.0);
                let dir = up.cross(right) + right * (1.78 * tan * x) + up * (tan * y);
                let z = [-USUAL, 0.0, USUAL][i % 3];
                let p = eye + dir * ((z - eye.z) / dir.z);
                if (p - eye).dot(dir) <= 0.0 || p.distance(eye) > reach {
                    continue;
                }
                seen += 1;
                let ray = p - sun * (p.z / sun.z);
                let off = (ray.truncate() - at).abs().max_element();
                assert!(off < 0.98 * half, "{p} is {off} from the middle of {half}");
            }
            assert!(seen > 100, "{seen} points in view");
        }
        // From further away the other map is as fine.
        let up = Vec3::new(1.0, 0.0, 0.0);
        let near = |high: f32| {
            let eye = Vec3::new(0.0, 0.0, high);
            near_map(eye, Vec3::NEG_Y, up, [0.61, 0.344], high, side, 6.4e-4, 1.0)
        };
        assert!(near(200.0).is_none());
        let start = near(195.0).expect("just close enough");
        let ratio = 2.0 * start.half / start.texels as f32 / (side / MAP as f32);
        assert!((0.95..1.01).contains(&ratio), "{ratio} times as coarse");
    }

    /// Every sphere has a number of its own, there are no more than the GPU can
    /// take, and up to a million particles the smallest stay the same size while
    /// the patches slide.
    #[test]
    fn a_frame_stays_within_its_limits() {
        for n in [1_000u32, 60_000, 250_000, 1_000_000, 2_000_000, 3_000_000] {
            let size = (n as f64 * std::f64::consts::PI / 0.5).sqrt();
            for (pitch, distance) in [
                (0.42, 2.0),
                (0.15, 5.0),
                (0.25, 14.0),
                (0.25, 16.0),
                (1.4, 20.0),
                (0.25, 40.0),
            ] {
                let mut cam = Camera::new();
                cam.now = Pose {
                    target: Vec3::ZERO,
                    yaw: 0.6,
                    pitch,
                    distance,
                };
                let (_, right, up) = cam.matrices(1.78);
                let tan = (0.5 * cam.fov_y).tan();
                let eye = cam.eye() * UNIT;
                let view_proj = endless(eye, right, up, [1.78 * tan, tan]);
                for k in 0..40 {
                    let shift = size * k as f64 / 40.0;
                    let (middle, pixel) = (distance * UNIT, tan / 540.0);
                    let plan = plan(
                        size,
                        shift,
                        n,
                        view_proj,
                        eye,
                        middle,
                        pixel,
                        [HEIGHT, 0.0, 1.0],
                    );
                    let images = plan.images.len();
                    assert!(images > 0 && images <= IMAGES, "{images} images of {n}");
                    let highest = images as u64 * u64::from(n);
                    let free = highest < u64::from(ids::BOULDER);
                    assert!(free, "{images} images of {n}: some look like the boulder");
                    assert!(plan.spheres <= SPHERES, "{} of {n}", plan.spheres);
                    assert!(n > 1_000_000 || plan.look.far.from * SMALLEST * pixel > 0.999);
                }
            }
        }
    }

    /// An image keeps its own choice of particles while the patches slide, also
    /// when the sliding starts over, and when the camera moves to another patch
    /// and that becomes the middle one.
    #[test]
    fn an_image_keeps_its_particles() {
        // So many that no two images start at the same one by chance.
        let (size, n) = (150.0, u32::MAX);
        let pose = Pose {
            target: Vec3::ZERO,
            yaw: 0.3,
            pitch: 0.6,
            distance: 3.0,
        };
        // Where the images are, by the particle that they start at. `out` and
        // `along` say how far the middle image is from the first one.
        let list = |time: f64, out: i64, along: i64| {
            let slid = 1.5 * time;
            let (turns, shift) = (slid.floor() as i64, slid.fract() * size);
            let (look, _) = look(size, shift, pose);
            // The middle one at the start has moved on by this.
            let x = out as f64 * size;
            let y = along as f64 * size - x * slid;
            let near = look.images().into_iter().map(move |s| {
                let first = look.first(&s, [out, along], turns, n);
                (first, s.at.as_dvec3().truncate() + DVec2::new(x, y))
            });
            near.collect::<std::collections::HashMap<_, _>>()
        };
        let start = list(0.0, 0, 0);
        assert!(start.len() > 30, "{} images", start.len());
        for (time, out, along) in [
            (0.2, 0, 0),
            (0.4, 0, 0),
            (0.9, 0, 0),
            (2.1, 1, 3),
            (5.3, 2, 16),
        ] {
            let now = list(time, out, along);
            let mut same = 0;
            for (first, at) in &now {
                // Undo the shear: images further out have fallen behind.
                let was = DVec2::new(at.x, at.y + 1.5 * time * at.x);
                let Some(then) = start.get(first) else {
                    continue;
                };
                same += 1;
                assert!(
                    was.distance(*then) < 0.01,
                    "{was} was at {then}, time {time}"
                );
            }
            // At least some of those straight ahead, which do not slide.
            assert!(same >= 3, "{same} images in both, time {time}");
        }
    }

    /// A frame as the GPU has it, four bytes a pixel: the picture, and the
    /// sphere in each pixel, 0 for none. The last is the length of a row.
    fn frame(
        ctx: &GpuContext,
        draw: &mut PatchDraw,
        backdrop: &mut Renderer,
        size: (u32, u32),
        scene: &Scene<'_>,
    ) -> ([Vec<u8>; 2], usize) {
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let out = make_texture(&ctx.device, "out", size, 1, format);
        let mut enc = ctx.device.create_command_encoder(&Default::default());
        let view = out.create_view(&Default::default());
        let mut time = GpuTime::new(&ctx.device, &ctx.queue);
        draw.encode(ctx, backdrop, &mut enc, &view, size, scene, &mut time);
        let ids = &draw.targets.as_ref().expect("made").id_texture;
        let copies = [&out, ids].map(|t| crate::bench::encode_capture(&ctx.device, &mut enc, t));
        ctx.queue.submit([enc.finish()]);
        let row = copies[0].row as usize;
        let read = copies.map(|c| {
            let all = c.buffer.slice(..);
            all.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
            let done = ctx.device.poll(wgpu::PollType::wait_indefinitely());
            done.expect("poll");
            all.get_mapped_range().expect("mapped").to_vec()
        });
        (read, row)
    }

    /// A picture in linear light, and the sphere in each pixel, 0 for none.
    struct Shot {
        size: (u32, u32),
        color: Vec<Vec3>,
        ids: Vec<u32>,
    }

    fn shoot(
        ctx: &GpuContext,
        draw: &mut PatchDraw,
        backdrop: &mut Renderer,
        size: (u32, u32),
        scene: &Scene<'_>,
    ) -> Shot {
        let (read, row) = frame(ctx, draw, backdrop, size, scene);
        let [color, ids] = read.map(|bytes| {
            let rows = bytes.chunks(row);
            let pixels = rows.flat_map(|r| r.as_chunks::<4>().0[..size.0 as usize].to_vec());
            pixels.collect::<Vec<[u8; 4]>>()
        });
        let linear = |b: u8| {
            let c = b as f32 / 255.0;
            match c <= 0.04045 {
                true => c / 12.92,
                false => ((c + 0.055) / 1.055).powf(2.4),
            }
        };
        Shot {
            size,
            color: (color.iter())
                .map(|c| Vec3::new(linear(c[0]), linear(c[1]), linear(c[2])))
                .collect(),
            ids: ids.iter().map(|b| u32::from_le_bytes(*b)).collect(),
        }
    }

    /// Mean colour of an area, spread of its brightness, and the share of it
    /// where the background shows.
    #[derive(Debug)]
    struct Area {
        color: Vec3,
        spread: f32,
        gaps: f32,
    }

    fn area(shot: &Shot, x: std::ops::Range<u32>, y: std::ops::Range<u32>) -> Area {
        let at: Vec<usize> = y
            .flat_map(|y| x.clone().map(move |x| (y * shot.size.0 + x) as usize))
            .collect();
        let n = at.len() as f32;
        let bright = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        let color = at.iter().map(|&k| shot.color[k]).sum::<Vec3>() / n;
        let off = |k: usize| (bright(shot.color[k]) - bright(color)).powi(2);
        Area {
            color,
            spread: (at.iter().map(|&k| off(k)).sum::<f32>() / n).sqrt(),
            gaps: at.iter().filter(|&&k| shot.ids[k] == 0).count() as f32 / n,
        }
    }

    /// The picture does not depend on which images have the highest numbers. With
    /// 2 million particles seen from afar, some pixels show one beyond half of all
    /// there are. With the images in the opposite order none does, and the picture
    /// is the same: no sphere is taken for a boulder.
    #[test]
    fn far_images_are_no_boulders() {
        use cosmos_gpu::patch::{Patch, Setup, scatter_start, side};
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut draw = PatchDraw::new(ctx, format);
        let mut backdrop = Renderer::new(&ctx.device, &ctx.queue, format);
        let n = 2_000_000;
        let size = side(n, 0.5);
        let (pos, vel) = scatter_start(n, size, 0.0, 3);
        let setup = Setup {
            size,
            steps: 500,
            restitution: 0.5,
            measure: false,
            hill: 0.0,
            contacts: true,
            push: 10.0,
        };
        let mut patch = Patch::new(&ctx.client, setup, &pos, &vel).expect("patch");
        let mut camera = Camera::new();
        camera.now = Pose {
            target: Vec3::ZERO,
            yaw: 0.52,
            pitch: 0.25,
            distance: 16.0,
        };
        let shown = patch.shown(&ctx.client, 0.0);
        let scene = Scene {
            shown: &shown,
            particles: n,
            sizes: None,
            size,
            camera: &camera,
            home: [0; 2],
            distance: 1.64,
            exposure: 1.0,
            height: 2.0,
            clumps: 0.0,
            top: HEIGHT,
            share: 1.0,
        };
        let mut look = |backwards| {
            draw.backwards = backwards;
            let shot = shoot(ctx, &mut draw, &mut backdrop, (1920, 1080), &scene);
            (shot, draw.drawn.0)
        };
        let ((a, images), (b, _)) = (look(false), look(true));
        assert!(images > 1100, "only {images} images");
        let high = |s: &Shot| s.ids.iter().filter(|id| **id > 1 << 31).count();
        let some = (high(&a), high(&b));
        assert!(some.0 > 500 && some.1 == 0, "high numbers: {some:?} pixels");
        let pairs = a.color.iter().zip(&b.color);
        let other = pairs.filter(|(a, b)| a != b).count();
        assert!(a.ids != b.ids && other == 0, "{other} pixels changed");
        let black = |s: &Shot| {
            let all = s.ids.iter().zip(&s.color);
            all.filter(|(id, c)| **id > 0 && c.length() == 0.0).count()
        };
        assert_eq!((black(&a), black(&b)), (0, 0), "black spheres");
    }

    /// Leaving out what is not in view changes no pixel: seen from many sides,
    /// near the middle, an edge and a corner, close by and from afar, with a
    /// boulder that throws ice high up, and in a patch of which most is out of
    /// view.
    #[test]
    fn what_is_left_out_is_not_missed() {
        use cosmos_gpu::patch::boulder::{Boulder, Moves};
        use cosmos_gpu::patch::{Patch, Setup, scatter_sized, side};
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut draw = PatchDraw::new(ctx, format);
        assert!(draw.parts, "this card cannot do that");
        let mut backdrop = Renderer::new(&ctx.device, &ctx.queue, format);
        let mixed = Some(Sizes::new(10.0));
        for (n, steps, sizes) in [(20_000, 90, None), (400_000, 40, None), (60_000, 60, mixed)] {
            let size = side(n, 0.5);
            let start = scatter_sized(n, size, 0.0, sizes, 3, &Default::default());
            let (pos, vel) = start.unwrap_or_else(|e| panic!("{e}"));
            let setup = Setup {
                size,
                steps: 500,
                restitution: 0.5,
                measure: false,
                hill: 0.0,
                contacts: true,
                push: 10.0,
            };
            let mut patch =
                Patch::with_sizes(&ctx.client, setup, sizes, &pos, &vel).expect("patch");
            let boulder = Boulder {
                pos: [0.3 * size, 0.0, 0.0],
                vel: [250.0, 100.0, 0.0],
                radius: 20.0,
            };
            patch.put_boulder(&ctx.client, &boulder, 1);
            patch.divide(Moves {
                shorter: 1,
                each: 3,
            });
            (0..steps).for_each(|_| patch.step(&ctx.client));
            let edge = 0.5 * size as f32 / UNIT;
            let middles = [(0.0, 0.0), (edge, 0.1), (0.2, -edge), (-edge, edge)];
            let views = [(0.25, 2.0), (0.85, 3.6), (-0.4, 1.0), (1.4, 12.0)];
            for (k, (x, y)) in middles.into_iter().enumerate() {
                for (j, (pitch, distance)) in views.into_iter().enumerate() {
                    let mut camera = Camera::new();
                    camera.now = Pose {
                        target: Vec3::new(x, y, 0.0),
                        yaw: 0.52 + 1.9 * (k + 2 * j) as f32,
                        pitch,
                        distance,
                    };
                    let shown = patch.shown(&ctx.client, 0.7 * patch.dt());
                    let scene = Scene {
                        shown: &shown,
                        particles: n,
                        sizes,
                        size,
                        camera: &camera,
                        home: [0; 2],
                        distance: 1.64,
                        exposure: 1.0,
                        height: 2.0,
                        clumps: 0.0,
                        top: 280.0,
                        share: 1.0,
                    };
                    let mut look = |parts| {
                        draw.parts = parts;
                        frame(ctx, &mut draw, &mut backdrop, (640, 360), &scene).0
                    };
                    let ([a, b], [c, d]) = (look(true), look(false));
                    let seen = d.iter().filter(|b| **b > 0).count();
                    assert!(seen > 1000, "{seen}");
                    assert!(a == c && b == d, "{n} at {x}, {y}, {pitch}, {distance}");
                }
            }
        }
    }

    /// A patch with clumps, after `steps` steps with gravity.
    fn clumped(ctx: &GpuContext, n: usize, steps: usize) -> cosmos_gpu::patch::Patch {
        clumped_of(ctx, n, steps, None)
    }

    /// The same of particles of these sizes.
    fn clumped_of(
        ctx: &GpuContext,
        n: usize,
        steps: usize,
        sizes: Option<Sizes>,
    ) -> cosmos_gpu::patch::Patch {
        use cosmos_gpu::patch::{Patch, Setup, scatter_sized, side};
        let (size, hill) = (side(n, 0.5), 0.81);
        let start = scatter_sized(n, size, hill, sizes, 11, &Default::default());
        let (pos, vel) = start.unwrap_or_else(|e| panic!("{e}"));
        let setup = Setup {
            size,
            steps: 500,
            restitution: 0.5,
            measure: false,
            hill,
            contacts: true,
            push: 10.0,
        };
        let mut patch = Patch::with_sizes(&ctx.client, setup, sizes, &pos, &vel).expect("patch");
        for k in 0..steps {
            patch.step(&ctx.client);
            if k % 50 == 0 {
                cubecl::future::block_on(ctx.client.sync()).expect("sync");
            }
        }
        patch
    }

    /// A camera `height` radii above the plane that looks at a point 1,800
    /// radii away, and sees `zoom` times less of it than usual.
    fn far_view(height: f32, zoom: f32) -> Camera {
        let mut camera = Camera::new();
        camera.fov_y = 2.0 * ((0.5 * camera.fov_y).tan() / zoom).atan();
        camera.now = Pose {
            target: Vec3::ZERO,
            yaw: 0.52,
            pitch: (height / 1800.0).asin(),
            distance: 1800.0 / UNIT,
        };
        camera
    }

    /// Rows from the middle of the picture down to what lies `slope` below the
    /// horizon.
    fn row(camera: &Camera, slope: f32, rows: u32) -> f32 {
        let below = (slope.asin() - camera.now.pitch).tan();
        (0.5 + 0.5 * below / (0.5 * camera.fov_y).tan()) * rows as f32
    }

    /// Far away, few spheres stand for many, and further away still gives the
    /// light of all particles together most of the picture. Both have to look
    /// like all of them: the same light, colours and gaps as in a view of the
    /// same place enlarged four times, in which every particle is drawn. The
    /// grain of the spheres a little nearer, which are drawn one for one, gets
    /// finer and never coarser.
    #[test]
    fn the_ring_far_away_looks_like_all_its_particles() {
        far_away(None);
    }

    /// Small ones thin out sooner than large ones, and that shows no more.
    #[test]
    fn a_ring_of_many_sizes_far_away_looks_like_all_of_it() {
        far_away(Some(Sizes::new(10.0)));
    }

    fn far_away(sizes: Option<Sizes>) {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut backdrop = Renderer::new(&ctx.device, &ctx.queue, format);
        let mut draw = PatchDraw::new(ctx, format);
        let n = 20_000;
        let mut patch = clumped_of(ctx, n, 900, sizes);
        let heavier = sizes.map_or(1.0, |s| s.mass() as f32);
        let shown = patch.shown(&ctx.client, 0.0);
        let picture = (1920, 1080);
        let mut shoot = |camera: &Camera| {
            let scene = Scene {
                shown: &shown,
                particles: n,
                sizes,
                size: patch.setup().size,
                camera,
                home: [0; 2],
                distance: 1.6,
                exposure: 1.0,
                height: 1.8 * heavier,
                clumps: 40.0 * heavier,
                top: HEIGHT * heavier,
                share: 1.0,
            };
            shoot(ctx, &mut draw, &mut backdrop, picture, &scene)
        };
        // High enough that nothing has thinned out yet where this looks.
        let height = 150.0;
        let camera = far_view(height, 1.0);
        let plain = shoot(&camera);
        let large = shoot(&far_view(height, 4.0));
        let pixel = 2.0 * (0.5 * camera.fov_y).tan() / picture.1 as f32;
        // The distance of the last particles that are drawn one for one.
        let from = 1.0 / (SMALLEST * pixel);
        let mut grain = None;
        for (a, b) in [(0.75, 0.95), (1.05, 1.35), (1.35, 1.75), (1.75, 2.2)] {
            let at = |d: f32| row(&camera, height / (d * from), picture.1).round() as u32;
            let rows = at(b)..at(a);
            let here = area(&plain, 720..1200, rows.clone());
            // Four of its pixels to one of the other's.
            let same = 4 * (rows.start - 405)..4 * (rows.end - 405);
            let all = area(&large, 0..1920, same);
            let ratio = here.color / all.color;
            let next = *grain.get_or_insert(here.spread);
            eprintln!(
                "{a} to {b}: light {ratio:.3}, spread {:.3} ({next:.3} nearer), gaps {:.3} ({:.3})",
                here.spread, here.gaps, all.gaps
            );
            assert!(
                (ratio - Vec3::ONE).abs().max_element() < 0.12,
                "light {ratio}"
            );
            let finer = here.spread / next;
            assert!((0.3..1.1).contains(&finer), "grain");
            assert!((here.gaps - all.gaps).abs() < 0.05, "gaps");
        }

        // From the height at which the mode opens, the ring thins out: more and
        // more of what is behind it shows, with no hard line anywhere.
        let height = 50.0;
        let camera = far_view(height, 1.0);
        let picture = shoot(&camera);
        let horizon = row(&camera, 0.0, picture.size.1).round() as u32;
        let gaps = |below: i32| {
            let y = horizon.wrapping_add_signed(below);
            area(&picture, 0..1920, y..y + 1).gaps
        };
        let shows: Vec<f32> = (-4..90).map(gaps).collect();
        let text: Vec<String> = shows.iter().map(|g| format!("{:.0}", 100.0 * g)).collect();
        eprintln!(
            "background in % by row from the horizon down: {}",
            text.join(" ")
        );
        assert!(shows[0] > 0.95 && shows[93] < 0.03);
        let steepest = shows.windows(2).map(|g| (g[0] - g[1]).abs());
        assert!(steepest.fold(0.0, f32::max) < 0.12, "a hard line");
    }

    /// Seen from far above, clumps show, and they are the real ones: the picture
    /// is close to one of the same place enlarged four times, in which every
    /// particle is drawn. Without the light of all particles together, chance
    /// would decide where the few that are drawn lie.
    #[test]
    fn clumps_show_from_far_above() {
        far_above(None);
    }

    #[test]
    fn clumps_of_many_sizes_show_from_far_above() {
        far_above(Some(Sizes::new(10.0)));
    }

    fn far_above(sizes: Option<Sizes>) {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut backdrop = Renderer::new(&ctx.device, &ctx.queue, format);
        let mut draw = PatchDraw::new(ctx, format);
        let n = 60_000;
        let mut patch = clumped_of(ctx, n, 1500, sizes);
        let heavier = sizes.map_or(1.0, |s| s.mass() as f32);
        let shown = patch.shown(&ctx.client, 0.0);
        let size = (1920, 1080);
        for (what, pitch, distance, least, light) in [
            ("from above", 1.3, 4000.0f32, 0.9, 0.12),
            ("from the side", 0.6, 3000.0, 0.8, 0.12),
            ("from low", 0.3, 2500.0, 0.7, 0.25),
            ("from below", -0.8, 3000.0, 0.6, 0.25),
        ] {
            let mut shoot = |zoom: f32| {
                let mut camera = Camera::new();
                camera.fov_y = 2.0 * ((0.5 * camera.fov_y).tan() / zoom).atan();
                camera.now = Pose {
                    target: Vec3::ZERO,
                    yaw: 0.52,
                    pitch,
                    distance: distance / UNIT,
                };
                let scene = Scene {
                    shown: &shown,
                    particles: n,
                    sizes,
                    size: patch.setup().size,
                    camera: &camera,
                    home: [0; 2],
                    distance: 1.6,
                    exposure: 1.0,
                    height: 1.8 * heavier,
                    clumps: 40.0 * heavier,
                    top: HEIGHT * heavier,
                    share: 1.0,
                };
                shoot(ctx, &mut draw, &mut backdrop, size, &scene)
            };
            let (plain, large) = (shoot(1.0), shoot(4.0));
            // Squares of six pixels in the middle, and what they show of it.
            let square = 6;
            let bright = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
            let mut pairs = Vec::new();
            for (i, j) in (0..70).flat_map(|i| (0..40).map(move |j| (i, j))) {
                let (x, y) = (960 + square * (i - 35), 540 + square * (j - 20));
                let (u, v) = (4 * (x - 960) + 960, 4 * (y - 540) + 540);
                let few = area(
                    &plain,
                    x as u32..(x + square) as u32,
                    y as u32..(y + square) as u32,
                );
                let far = 4 * square;
                let all = area(
                    &large,
                    u as u32..(u + far) as u32,
                    v as u32..(v + far) as u32,
                );
                pairs.push([bright(few.color), bright(all.color)]);
            }
            let count = pairs.len() as f32;
            let mean = |k: usize| pairs.iter().map(|p| p[k]).sum::<f32>() / count;
            let (a, b) = (mean(0), mean(1));
            let sum = |f: &dyn Fn(&[f32; 2]) -> f32| pairs.iter().map(f).sum::<f32>() / count;
            let both = sum(&|p| (p[0] - a) * (p[1] - b));
            let (one, other) = (sum(&|p| (p[0] - a).powi(2)), sum(&|p| (p[1] - b).powi(2)));
            let like = both / (one * other).sqrt();
            let contrast = (one / other).sqrt();
            eprintln!(
                "{what}: correlation {like:.3}, light {:.3}, contrast {contrast:.3} times that of \
                 all particles, which vary by {:.3} of {b:.3}",
                a / b,
                other.sqrt()
            );
            assert!(like > least, "{what}: {like}");
            assert!((a / b - 1.0).abs() < light, "{what}: light {}", a / b);
            assert!(
                (0.7..1.3).contains(&contrast),
                "{what}: contrast {contrast}"
            );
        }
    }

    /// The big ring's shader for the planet has no number for its very middle
    /// now and then, as in some of the views here. That may not leave a hole.
    #[test]
    fn the_middle_of_the_planet_leaves_no_hole() {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut backdrop = Renderer::new(&ctx.device, &ctx.queue, format);
        let mut draw = PatchDraw::new(ctx, format);
        let mut patch = clumped(ctx, 1_000, 1);
        let shown = patch.shown(&ctx.client, 0.0);
        let mut camera = Camera::new();
        let size = (1920u32, 1080u32);
        for k in 0..240 {
            // Off to one side, where rounding has more to do, and so high up
            // that nothing is in front of it.
            camera.now = Pose {
                target: Vec3::new(0.0, 0.0, 30.0),
                yaw: 0.4 + 0.5e-3 * k as f32,
                pitch: 0.28 - 1e-5 * k as f32,
                distance: 1.0,
            };
            let scene = Scene {
                shown: &shown,
                particles: 1_000,
                sizes: None,
                size: patch.setup().size,
                camera: &camera,
                home: [0; 2],
                distance: 1.6,
                exposure: 1.0,
                height: 1.8,
                clumps: 40.0,
                top: HEIGHT,
                share: 1.0,
            };
            let ([color, ids], row) = frame(ctx, &mut draw, &mut backdrop, size, &scene);
            let to_planet = camera.eye() + Vec3::NEG_X * 10.0;
            let clip = camera.matrices(16.0 / 9.0).0 * to_planet.extend(1.0);
            let x = (0.5 + 0.5 * clip.x / clip.w) * size.0 as f32;
            let y = (0.5 - 0.5 * clip.y / clip.w) * size.1 as f32;
            for (dx, dy) in (0..400).map(|i| (i % 20 - 10, i / 20 - 10)) {
                let (x, y) = (x as i32 + dx, y as i32 + dy);
                assert!((0..1920).contains(&x) && (0..1080).contains(&y), "{x} {y}");
                let at = y as usize * row + 4 * x as usize;
                assert_eq!(ids[at..at + 4], [0; 4], "a particle in front");
                assert!(color[at] > 40, "dark at {x} {y} in view {k}");
            }
        }
    }

    /// Particles are drawn side by side when the simulation says that they touch,
    /// also across the sliding edge, and apart when they are further apart than
    /// their relief can reach. More of this in `tests/pieces.rs`.
    #[test]
    fn pieces_touch_on_screen_when_they_touch() {
        use cosmos_gpu::patch::{Patch, Setup};
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut backdrop = Renderer::new(&ctx.device, &ctx.queue, format);
        let mut draw = PatchDraw::new(ctx, format);
        let size = 40.0;
        // A pair around the edge x = 20 and one inside it, `gap` apart.
        for (gap, touch) in [(-0.02f32, true), (0.50, false)] {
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
                sizes: None,
                size,
                camera: &camera,
                home: [0; 2],
                distance: 1.6,
                exposure: 1.0,
                height: 1.8,
                clumps: 40.0,
                top: HEIGHT,
                share: 1.0,
            };
            let mut enc = ctx.device.create_command_encoder(&Default::default());
            let view = out.create_view(&Default::default());
            let mut time = GpuTime::new(&ctx.device, &ctx.queue);
            draw.encode(
                ctx,
                &mut backdrop,
                &mut enc,
                &view,
                picture,
                &scene,
                &mut time,
            );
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
                assert!(
                    (0.6..1.35).contains(&share),
                    "{share} of a disc of radius 1"
                );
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
                        assert!(near < 0.48 * px + 1.0, "touching, but {near} pixels apart");
                    } else {
                        assert!(near > 0.15 * px, "apart, but {near} pixels");
                    }
                }
            }
            assert_eq!(close, 2);
            drop(data);
        }
    }

    /// Card time of a frame at fixed places, part by part, and the pictures in
    /// `COSMOS_OUT`, to compare builds: `cargo test -p cosmos-viewer --release
    /// ice_at_fixed_places -- --ignored --nocapture`. `COSMOS_SIZE` is its height,
    /// `COSMOS_SIZES` the largest radius over the smallest.
    #[test]
    #[ignore = "a measurement"]
    fn ice_at_fixed_places() {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let number = |name: &str, or: usize| {
            let set = std::env::var(name).ok().and_then(|v| v.parse().ok());
            set.unwrap_or(or)
        };
        let high = number("COSMOS_SIZE", 1440) as u32;
        let (n, size) = (number("COSMOS_COUNT", 60_000), (high * 16 / 9, high));
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut backdrop = Renderer::new(&ctx.device, &ctx.queue, format);
        let mut draw = PatchDraw::new(ctx, format);
        let ratio = number("COSMOS_SIZES", 1) as f64;
        let sizes = (ratio > 1.0).then(|| Sizes::new(ratio));
        let heavier = sizes.map_or(1.0, |s| s.mass() as f32);
        let mut patch = clumped_of(ctx, n, 900, sizes);
        patch.show_boulder(Some(cosmos_gpu::patch::boulder::Boulder {
            pos: [40.0, 25.0, 8.0],
            vel: [0.0; 3],
            radius: 20.0,
        }));
        let shown = patch.shown(&ctx.client, 0.0);
        let to = make_texture(&ctx.device, "out", size, 1, format);
        let view = to.create_view(&Default::default());
        let mut time = GpuTime::new(&ctx.device, &ctx.queue);
        for (name, yaw, pitch, distance) in [
            ("home", 0.52, 0.25, 2.0),
            ("low", 2.0, 0.03, 0.8),
            ("near", 0.52, 0.35, 0.25),
            ("over", 0.52, 1.5, 3.0),
            ("far", 4.0, 0.4, 14.0),
        ] {
            let mut camera = Camera::new();
            camera.now = Pose {
                target: Vec3::ZERO,
                yaw,
                pitch,
                distance,
            };
            let scene = Scene {
                shown: &shown,
                particles: n,
                sizes,
                size: patch.setup().size,
                camera: &camera,
                home: [0; 2],
                distance: 1.6,
                exposure: 1.0,
                height: 1.8 * heavier,
                clumps: 40.0 * heavier,
                top: HEIGHT * heavier,
                share: 1.0,
            };
            let mut frames = Vec::new();
            for _ in 0..90 {
                let mut enc = ctx.device.create_command_encoder(&Default::default());
                draw.encode(ctx, &mut backdrop, &mut enc, &view, size, &scene, &mut time);
                time.end(&mut enc);
                ctx.queue.submit([enc.finish()]);
                time.after_submit();
                let done = ctx.device.poll(wgpu::PollType::wait_indefinitely());
                done.expect("poll");
                frames.push(time.take());
            }
            let of = |ms: &mut Vec<f64>, share: f64| {
                ms.sort_by(f64::total_cmp);
                ms[((ms.len() - 1) as f64 * share) as usize]
            };
            let frames = &frames[30..];
            let mut all: Vec<f64> = (frames.iter())
                .map(|f| f.iter().map(|p| p.1).sum())
                .collect();
            let parts: Vec<String> = (frames[0].iter().enumerate())
                .map(|(k, p)| {
                    let mut ms = frames.iter().map(|f| f[k].1).collect();
                    format!("{} {:.2}", p.0, of(&mut ms, 0.5))
                })
                .collect();
            println!(
                "{name} at {high}: {:.2}, 99th {:.2}: {}",
                of(&mut all, 0.5),
                of(&mut all, 0.99),
                parts.join(", ")
            );
            if let Some(out) = std::env::var_os("COSMOS_OUT") {
                let ([color, _], row) = frame(ctx, &mut draw, &mut backdrop, size, &scene);
                let mut bytes = format!("P6 {} {} 255\n", size.0, size.1).into_bytes();
                for line in color.chunks(row).take(size.1 as usize) {
                    let pixels = line.as_chunks::<4>().0[..size.0 as usize].iter();
                    bytes.extend(pixels.flat_map(|p| [p[0], p[1], p[2]]));
                }
                let out = std::path::PathBuf::from(out);
                std::fs::create_dir_all(&out).expect("folder");
                std::fs::write(out.join(format!("{name}.ppm")), bytes).expect("picture");
            }
        }
    }
}
