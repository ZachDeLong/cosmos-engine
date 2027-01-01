//! Two moons of the ring that break, drawn (research/notes/ring-moons-break.md): their shards
//! as solid ice, splinters between them, and powder. Where all of it is comes from
//! [`cosmos_crash::course`]; `shaders/cosmos-planet/src/shard.rs` says what is drawn and what is
//! not.

use super::planet_draw::Planets;
use super::{DEPTH_FORMAT, FAR, FrameUniform, HDR_FORMAT};
use cosmos_crash::course::{Course, NUMBERS, Now};
use glam::{DQuat, Mat3, Mat4, Quat, Vec3, Vec4};
use wgpu::ShaderStages as At;
use wgpu::util::DeviceExt;

/// Texels along the map of what the shards shade, and along that of the powder.
const SHADE: u32 = 2048;
const DUSTY: u32 = 384;
/// Splinters for each piece, as the shader has it.
const SPLINTERS: u32 = 5;
/// Light that the powder of both moons stops at most, in discs of one of them.
const POWDER: f32 = 5.0;
/// How bright broken ice is.
const FRESH: f32 = 0.90;
/// `Scene` and `Placed` of the shader, in vectors.
const SCENE: usize = 26;
const PLACED: usize = 5;

/// Where a moon is that a break has left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Where {
    /// The ring has not taken it yet.
    Flies,
    Is(glam::DVec3),
    /// It has gone into another or out of the run.
    Gone,
}

/// What is drawn of a course in one picture.
pub struct Shown {
    present: [bool; 2],
    placed: Vec<[f32; 4]>,
    /// Which moments the pieces are from; `None` once all goes its own way.
    moments: [usize; 2],
    alone: Option<f64>,
    part: f32,
    long: f32,
    middle: [Vec3; 2],
    /// Where the moons that are left are, and how they have turned.
    left: [(Vec3, Quat, f32); 2],
    /// Balls about as large as what is whole.
    pub whole: Vec<(Vec3, f32)>,
    /// How each of those moves along the ring, and how much of it there is, 0 to 1.
    pub flows: Vec<[f32; 3]>,
    reach: f32,
    since: f32,
    fades: f32,
    /// Radius of the moons as they were.
    wide: f32,
    pieces: u32,
}

fn ease(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// Shards keep their original moon number even when only the second moon survives.
// The ring still needs the compact list paired with flows.
fn shadow_balls(present: [bool; 2], mut balls: impl Iterator<Item = [f32; 4]>) -> [[f32; 4]; 4] {
    std::array::from_fn(|i| {
        if i < 2 && !present[i] {
            [0.0; 4]
        } else {
            balls.next().unwrap_or_default()
        }
    })
}

#[test]
fn shard_shadows_preserve_parent_slots_and_remnants() {
    let a = [1.0; 4];
    let b = [2.0; 4];
    let left = [[3.0; 4], [4.0; 4]];
    let empty = [0.0; 4];
    for present in [[true, true], [false, true], [true, false], [false, false]] {
        for count in 0..=2 {
            let parents = [a, b]
                .into_iter()
                .zip(present)
                .filter_map(|(ball, keep)| keep.then_some(ball));
            let slots = shadow_balls(present, parents.chain(left.into_iter().take(count)));
            assert_eq!(slots[0], if present[0] { a } else { empty });
            assert_eq!(slots[1], if present[1] { b } else { empty });
            assert_eq!(&slots[2..2 + count], &left[..count]);
            assert!(slots[2 + count..].iter().all(|ball| *ball == empty));
        }
    }
}

impl Shown {
    /// `time` after the pieces began. `moons`: where those are that were left. `fades`: how
    /// much of what is loose is gone from the picture.
    pub fn of(course: &Course, time: f64, left: [Where; 2], fades: f64) -> Option<Self> {
        let moons = left.map(|w| match w {
            Where::Is(x) => Some(x),
            _ => None,
        });
        let now: Now = course.at(time, moons)?;
        let first = course.shards[0].len();
        let wide = course.meeting.wide;
        let mut placed = Vec::with_capacity(PLACED * now.stands.len());
        let mut far = vec![];
        // How much of each moon is still whole, all of it, and where that is.
        let mut whole = [(0.0f32, 0.0f32, Vec3::ZERO); 2];
        let mut speeds = [Vec3::ZERO; 2];
        let (middle, goes) = course.middle(time);
        let (middle, goes) = (middle.as_vec3(), goes.as_vec3());
        let again = [0, 1].map(|k| course.moon(k, time).map_or(goes, |m| m.2.as_vec3()));
        for (n, s) in now.stands.iter().enumerate() {
            let k = usize::from(n >= first);
            let shard = &course.shards[k][n - k * first];
            let by = s.by * Mat3::from_quat(course.turned[k].as_quat()) * wide[k] as f32;
            let four = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
            let seed = (n as u32).wrapping_mul(0x9e37_79b1) >> 8;
            let chance = seed as f32 / (1 << 24) as f32;
            let whose = course.rest.as_ref().map_or(0, |r| r.shards[n] as usize);
            // Each is ground down at a time of its own.
            let stays = match whose {
                0 => 1.0 - ((fades as f32 * 1.4 - 0.4 * chance).clamp(0.0, 1.0)),
                k if left[k - 1] == Where::Gone => 0.0,
                _ => 1.0,
            };
            let s = &cosmos_crash::follow::Stand {
                // They overlap by a hair until they break off, or the night shines through between
                // their triangles.
                left: s.left * stays * (1.0 + 0.012 * (1.0 - s.broken.clamp(0.0, 1.0))),
                ..*s
            };
            placed.extend([
                four(s.x, s.left),
                four(by.x_axis, s.broken),
                four(by.y_axis, k as f32),
                four(by.z_axis, chance),
                four(shard.x.as_vec3(), shard.radius as f32),
            ]);
            let much = (shard.radius as f32).powi(3);
            let holds = much * (1.0 - s.broken).clamp(0.0, 1.0);
            let w = &mut whole[k];
            *w = (w.0 + holds, w.1 + much, w.2 + s.x * holds);
            // During the crash its speed is that against the middle.
            speeds[k] += holds
                * match whose {
                    _ if now.alone.is_none() => goes + s.v,
                    0 => s.v,
                    m => again[m - 1],
                };
            if s.left > 0.15 {
                far.push(s.x.distance(middle));
            }
        }
        // Most of it. What is farther out is small and throws no shadow on the rest.
        far.sort_by(f32::total_cmp);
        let most = far.get(far.len() * 94 / 100).copied().unwrap_or(0.05);
        let number = |m: &cosmos_crash::course::Moment| {
            let found = course.moments.iter().position(|o| o.time == m.time);
            found.unwrap_or(0)
        };
        let left = [0, 1].map(|k| {
            let own = moons[k].or_else(|| course.moon(k, time).map(|m| m.1));
            let at = own.unwrap_or_default().as_vec3();
            // 0 if it is not there, or else 1, and 2 once it is a heap again.
            let there = match own.is_some() && left[k] != Where::Gone {
                true => 1.0 + course.fallen(time) as f32,
                false => 0.0,
            };
            (at, course.turned(k, time), there)
        });
        let holds = |w: &(f32, f32, Vec3)| w.0 > 0.02 * w.1;
        let mut flows: Vec<[f32; 3]> = (whole.iter().zip(speeds))
            .filter(|(w, _)| holds(w))
            // While most of it holds it stirs the ring as before: it is as large as ever.
            .map(|(w, v)| [v.x / w.0, v.y / w.0, ease(0.0, 0.4, w.0 / w.1)])
            .collect();
        let present = whole.each_ref().map(holds);
        let mut whole: Vec<(Vec3, f32)> = (whole.iter().zip(wide))
            .filter(|(w, _)| holds(w))
            .map(|(w, wide)| (w.2 / w.0, wide as f32 * (w.0 / w.1).cbrt()))
            .collect();
        for (k, (at, _, there)) in left.iter().enumerate() {
            let falls = there - 1.0;
            if let Some(m) = course
                .rest
                .as_ref()
                .and_then(|r| r.moons.get(k))
                .filter(|_| falls > 0.0)
            {
                let ball = wide[0] * (m.share * course.meeting.all() / course.meeting.gm[0]).cbrt();
                whole.push((*at, 0.9 * ball as f32 * falls));
                flows.push([again[k].x, again[k].y, falls]);
            }
        }
        Some(Self {
            placed,
            present,
            whole,
            flows,
            moments: now.between.map(number),
            alone: now.alone,
            part: now.part as f32,
            long: (now.between[1].time - now.between[0].time) as f32,
            middle: now.middle.map(|m| m.as_vec3()),
            left,
            reach: (1.12 * most + 0.02).clamp(0.055, 0.40),
            since: (time - course.meeting.before()) as f32,
            fades: fades as f32,
            wide: 0.5 * (wide[0] + wide[1]) as f32,
            pieces: course.pieces,
        })
    }
}

struct Powder {
    behind: wgpu::TextureView,
    front: wgpu::TextureView,
    depth: wgpu::TextureView,
    veils: [wgpu::BindGroup; 2],
    size: (u32, u32),
    of: (u32, u32),
}

/// What belongs to one course.
struct Loaded {
    /// Which course, and how many shards and corners.
    id: u64,
    shards: u32,
    corners: u32,
    /// How many of them are the first moon's.
    first: u32,
    pieces: u32,
    placed: wgpu::Buffer,
    /// Two moments, and which they are.
    moments: [wgpu::Buffer; 2],
    are: [Option<usize>; 2],
    fly: wgpu::BindGroup,
    solid: wgpu::BindGroup,
    shade: wgpu::BindGroup,
    small: wgpu::BindGroup,
    dusty: wgpu::BindGroup,
}

pub struct BrokenPass {
    uniform: wgpu::Buffer,
    shade: wgpu::TextureView,
    dusty: wgpu::TextureView,
    smooth: wgpu::Sampler,
    layouts: Layouts,
    pipes: Pipes,
    powder: Option<Powder>,
    loaded: Option<Loaded>,
    shown: Option<Shown>,
    /// Where the two balls of light are among those of the planets' pass.
    globes: u32,
}

struct Layouts {
    fly: wgpu::BindGroupLayout,
    solid: wgpu::BindGroupLayout,
    shade: wgpu::BindGroupLayout,
    small: wgpu::BindGroupLayout,
    dusty: wgpu::BindGroupLayout,
    veil: wgpu::BindGroupLayout,
}

struct Pipes {
    fly: wgpu::ComputePipeline,
    solid: wgpu::RenderPipeline,
    shade: wgpu::RenderPipeline,
    deep: wgpu::RenderPipeline,
    splinter: wgpu::RenderPipeline,
    powder: wgpu::RenderPipeline,
    dusty: wgpu::RenderPipeline,
    veil: wgpu::RenderPipeline,
    on_ring: wgpu::RenderPipeline,
}

fn entry(binding: u32, visibility: At, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

fn buffer(ty: wgpu::BufferBindingType) -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

const READ: wgpu::BufferBindingType = wgpu::BufferBindingType::Storage { read_only: true };
const WRITE: wgpu::BufferBindingType = wgpu::BufferBindingType::Storage { read_only: false };

fn picture(filterable: bool) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    }
}

const SAMPLER: wgpu::BindingType = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);

fn texture(
    device: &wgpu::Device,
    label: &str,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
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
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&Default::default())
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    all: &[(u32, wgpu::BindingResource)],
) -> wgpu::BindGroup {
    let entries: Vec<_> = (all.iter().cloned())
        .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("moons that break"),
        layout,
        entries: &entries,
    })
}

/// Entry points, what is mixed, how many pictures, and a depth that is written to or not.
struct Way<'a> {
    names: [Option<&'a str>; 2],
    blend: Option<wgpu::BlendState>,
    pictures: usize,
    depth: Option<bool>,
}

fn render(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layouts: &[Option<&wgpu::BindGroupLayout>],
    way: Way,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: way.names[0],
        bind_group_layouts: layouts,
        immediate_size: 0,
    });
    let target = Some(wgpu::ColorTargetState {
        format: HDR_FORMAT,
        blend: way.blend,
        write_mask: wgpu::ColorWrites::ALL,
    });
    let targets = vec![target; way.pictures];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: way.names[0],
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: way.names[0],
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: way.names[1].map(|fs| wgpu::FragmentState {
            module,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        primitive: Default::default(),
        depth_stencil: way.depth.map(|write| wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(write),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn bytes(all: &[[f32; 4]]) -> &[u8] {
    bytemuck::cast_slice(all)
}

/// A way of length 1 as 18 bits: folded onto a square.
fn packed(n: Vec3) -> u32 {
    let n = n / (n.x.abs() + n.y.abs() + n.z.abs()).max(1e-9);
    let sign = |x: f32| if x >= 0.0 { 1.0 } else { -1.0 };
    let (x, y) = match n.z >= 0.0 {
        true => (n.x, n.y),
        false => ((1.0 - n.y.abs()) * sign(n.x), (1.0 - n.x.abs()) * sign(n.y)),
    };
    let one = |x: f32| ((x + 1.0) * 255.0).round().clamp(0.0, 510.0) as u32;
    one(x) | one(y) << 9
}

/// The corners of all shards as the shader reads them.
pub fn corners(course: &Course) -> Vec<[u32; 4]> {
    let all = course.shards.iter().flatten();
    let one = |(n, s): (u32, &cosmos_crash::shards::Shard)| {
        s.mesh
            .iter()
            .map(move |c| {
                let x = c.x.as_vec3().to_array().map(f32::to_bits);
                let word = packed(c.n.as_vec3()) | u32::from(c.ground) << 18 | n << 19;
                [x[0], x[1], x[2], word]
            })
            .collect::<Vec<_>>()
    };
    (0..NUMBERS).zip(all).flat_map(one).collect()
}

/// The shards of both moons on the card. Megabytes: for a thread, before they are to be seen.
pub struct Mesh {
    corners: wgpu::Buffer,
    many: u32,
    /// Those of the first moon.
    first: u32,
}

impl Mesh {
    pub fn new(device: &wgpu::Device, course: &Course) -> Self {
        let all = corners(course);
        Self {
            corners: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("corners of shards"),
                contents: bytemuck::cast_slice(&all),
                usage: wgpu::BufferUsages::STORAGE,
            }),
            many: all.len() as u32,
            first: course.shards[0].iter().map(|s| s.mesh.len()).sum::<usize>() as u32,
        }
    }
}

/// From the axes of a moon's map to those of the ring, as [`cosmos_crash::course`] wants it.
pub fn turned(axes: [glam::DVec3; 3]) -> DQuat {
    DQuat::from_mat3(&glam::DMat3::from_cols(axes[0], axes[1], axes[2])).normalize()
}

impl BrokenPass {
    pub fn new(device: &wgpu::Device, planets: &Planets) -> Self {
        let module = cosmos_gpu::render::rust_shader(
            device,
            "cosmos-planet (rust-gpu)",
            super::planet_draw::PLANET_SPV,
        );
        let layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("moons that break"),
                entries,
            })
        };
        let both = At::VERTEX_FRAGMENT;
        let scene = |to| entry(0, to, buffer(wgpu::BufferBindingType::Uniform));
        let layouts = Layouts {
            fly: layout(&[
                scene(At::COMPUTE),
                entry(1, At::COMPUTE, buffer(READ)),
                entry(2, At::COMPUTE, buffer(READ)),
                entry(3, At::COMPUTE, buffer(READ)),
                entry(4, At::COMPUTE, buffer(WRITE)),
            ]),
            solid: layout(&[
                scene(both),
                entry(1, At::VERTEX, buffer(READ)),
                entry(2, both, buffer(READ)),
                entry(3, At::FRAGMENT, picture(false)),
                entry(4, At::FRAGMENT, picture(true)),
                entry(5, At::FRAGMENT, SAMPLER),
            ]),
            shade: layout(&[
                scene(At::VERTEX),
                entry(1, At::VERTEX, buffer(READ)),
                entry(2, At::VERTEX, buffer(READ)),
            ]),
            small: layout(&[
                scene(both),
                entry(1, At::VERTEX, buffer(READ)),
                entry(2, both, picture(false)),
                entry(3, both, picture(true)),
                entry(4, both, SAMPLER),
            ]),
            dusty: layout(&[scene(At::VERTEX), entry(1, At::VERTEX, buffer(READ))]),
            veil: layout(&[
                scene(both),
                entry(1, At::FRAGMENT, picture(true)),
                entry(2, At::FRAGMENT, SAMPLER),
            ]),
        };
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let one = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let add = Some(wgpu::BlendState {
            color: one,
            alpha: one,
        });
        let make = |layouts: &[Option<&wgpu::BindGroupLayout>],
                    names: [&str; 2],
                    blend,
                    pictures,
                    depth| {
            let names = names.map(|n| (!n.is_empty()).then_some(n));
            let way = Way {
                names,
                blend,
                pictures,
                depth,
            };
            render(device, &module, layouts, way)
        };
        let [globes, maps] = planets.layouts();
        let small = [Some(&layouts.small)];
        let pipes = Pipes {
            fly: device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("piece_cs"),
                layout: Some(
                    &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some("piece_cs"),
                        bind_group_layouts: &[Some(&layouts.fly)],
                        immediate_size: 0,
                    }),
                ),
                module: &module,
                entry_point: Some("piece_cs"),
                compilation_options: Default::default(),
                cache: None,
            }),
            solid: make(
                &[Some(globes), Some(maps), Some(&layouts.solid)],
                ["shard_vs", "shard_fs"],
                None,
                1,
                Some(true),
            ),
            shade: make(
                &[Some(&layouts.shade)],
                ["shard_shade_vs", ""],
                None,
                0,
                Some(true),
            ),
            deep: make(
                &[Some(&layouts.shade)],
                ["shard_deep_vs", ""],
                None,
                0,
                Some(true),
            ),
            splinter: make(&small, ["splinter_vs", "splinter_fs"], over, 1, Some(true)),
            powder: make(&small, ["powder_vs", "powder_fs"], add, 2, Some(false)),
            dusty: make(
                &[Some(&layouts.dusty)],
                ["powder_shade_vs", "powder_shade_fs"],
                add,
                1,
                None,
            ),
            // Over everything: its own depth has been looked at.
            veil: make_always(device, &module, &layouts.veil, over),
            on_ring: make(&small, ["on_ring_vs", "on_ring_fs"], over, 1, Some(false)),
        };
        Self {
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("moons that break"),
                size: (SCENE * 16) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            shade: texture(device, "shade of shards", (SHADE, SHADE), DEPTH_FORMAT),
            dusty: texture(device, "shade of powder", (DUSTY, DUSTY), HDR_FORMAT),
            smooth: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            layouts,
            pipes,
            powder: None,
            loaded: None,
            shown: None,
            globes: 0,
        }
    }

    /// What there is to draw from now on. `id`: another one for every course.
    pub fn set(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: u64,
        (course, mesh): (&Course, &Mesh),
        shown: Shown,
    ) {
        if self.loaded.as_ref().is_none_or(|l| l.id != id) {
            self.loaded = Some(self.load(device, id, course, mesh));
        }
        let l = self.loaded.as_mut().expect("just loaded");
        queue.write_buffer(&l.placed, 0, bytes(&shown.placed));
        // Of two that follow each other the later one is the next one's earlier.
        let wants = match shown.alone {
            Some(_) => [usize::MAX - 1, usize::MAX],
            None => shown.moments,
        };
        for k in 0..2 {
            if l.are[k] == Some(wants[k]) {
                continue;
            }
            l.are[k] = Some(wants[k]);
            let all = match (shown.alone, &course.rest) {
                // Where they lie on their moon, and where they all were.
                (Some(_), Some(rest)) if k == 0 => &rest.pieces,
                (Some(_), Some(_)) => &course.moments[shown.moments[1]].pieces,
                _ => &course.moments[wants[k]].pieces,
            };
            let mut own: Vec<[f32; 4]> = (all.iter().flatten())
                .map(|v: &Vec4| v.to_array())
                .collect();
            if let (Some(_), Some(rest), 1) = (shown.alone, &course.rest, k) {
                // The numbers, with the moon each belongs to; and from the planet, not from
                // the middle.
                let (r, v) = course.middle(rest.time);
                for (p, q) in own.as_chunks_mut::<2>().0.iter_mut().zip(&rest.pieces) {
                    for i in 0..3 {
                        p[0][i] += r[i] as f32;
                        p[1][i] += v[i] as f32;
                    }
                    p[1][3] = q[1].w;
                }
            }
            queue.write_buffer(&l.moments[k], 0, bytes(&own));
        }
        self.shown = Some(shown);
    }

    /// Nothing breaks.
    pub fn clear(&mut self) {
        self.shown = None;
    }

    pub fn is_on(&self) -> bool {
        self.shown.is_some()
    }

    fn load(&self, device: &wgpu::Device, id: u64, course: &Course, mesh: &Mesh) -> Loaded {
        let shards = (course.shards[0].len() + course.shards[1].len()) as u32;
        let pieces = course.pieces;
        let make = |label, vectors: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (vectors * 16) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let placed = make("shards", shards as usize * PLACED);
        let moments = [0, 1].map(|_| make("pieces of moons", 2 * pieces as usize));
        let now = make("pieces of moons now", 2 * pieces as usize);
        let scene = || (0, self.uniform.as_entire_binding());
        let map = |n, v| (n, wgpu::BindingResource::TextureView(v));
        let smooth = |n| (n, wgpu::BindingResource::Sampler(&self.smooth));
        let l = &self.layouts;
        Loaded {
            id,
            shards,
            corners: mesh.many,
            first: mesh.first,
            pieces,
            fly: bind(
                device,
                &l.fly,
                &[
                    scene(),
                    (1, moments[0].as_entire_binding()),
                    (2, moments[1].as_entire_binding()),
                    (3, placed.as_entire_binding()),
                    (4, now.as_entire_binding()),
                ],
            ),
            solid: bind(
                device,
                &l.solid,
                &[
                    scene(),
                    (1, mesh.corners.as_entire_binding()),
                    (2, placed.as_entire_binding()),
                    map(3, &self.shade),
                    map(4, &self.dusty),
                    smooth(5),
                ],
            ),
            shade: bind(
                device,
                &l.shade,
                &[
                    scene(),
                    (1, mesh.corners.as_entire_binding()),
                    (2, placed.as_entire_binding()),
                ],
            ),
            small: bind(
                device,
                &l.small,
                &[
                    scene(),
                    (1, now.as_entire_binding()),
                    map(2, &self.shade),
                    map(3, &self.dusty),
                    smooth(4),
                ],
            ),
            dusty: bind(device, &l.dusty, &[scene(), (1, now.as_entire_binding())]),
            placed,
            moments,
            are: [None; 2],
        }
    }

    fn make_room(&mut self, device: &wgpu::Device, of: (u32, u32)) {
        if self.powder.as_ref().is_some_and(|p| p.of == of) {
            return;
        }
        let size = (of.0.div_ceil(2), of.1.div_ceil(2));
        let one = |label| texture(device, label, size, HDR_FORMAT);
        let (behind, front) = (one("powder behind the ring"), one("powder before the ring"));
        let veil = |view| {
            bind(
                device,
                &self.layouts.veil,
                &[
                    (0, self.uniform.as_entire_binding()),
                    (1, wgpu::BindingResource::TextureView(view)),
                    (2, wgpu::BindingResource::Sampler(&self.smooth)),
                ],
            )
        };
        self.powder = Some(Powder {
            veils: [veil(&behind), veil(&front)],
            depth: texture(device, "shards before powder", size, DEPTH_FORMAT),
            behind,
            front,
            size,
            of,
        });
    }

    /// Before the scene's own pass. `sun`: the way there and how bright a picture is taken;
    /// `globes`: where the two moons as they were are among the planets' bodies.
    pub fn prepare(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        frame: &FrameUniform,
        size: (u32, u32),
        (sun, bright): (Vec3, f32),
        globes: u32,
    ) {
        self.make_room(device, size);
        self.globes = globes;
        let (Some(shown), Some(l), Some(p)) = (&self.shown, &self.loaded, &self.powder) else {
            return;
        };
        let four = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
        let tan = [0, 1].map(|k| frame.view_proj.row(k).truncate().length_recip());
        let middle = shown.middle[0].lerp(shown.middle[1], shown.part);
        let side = sun.cross(Vec3::Z).normalize_or(Vec3::X);
        let up = side.cross(sun);
        let one = 1.0 / shown.reach;
        let row = |v: Vec3, by: f32, and: f32| (v * by).extend(and - middle.dot(v) * by);
        let shade = Mat4::from_cols(
            row(side, one, 0.0),
            row(up, one, 0.0),
            row(sun, 0.5 * one, 0.5),
            Vec4::W,
        )
        .transpose();
        let mut scene = frame.view_proj.to_cols_array_2d().to_vec();
        scene.extend(shade.to_cols_array_2d());
        // One piece in the moon has this much room to each side.
        let room = shown.wide * (2.0 / shown.pieces as f32).cbrt();
        let disc = std::f32::consts::PI * shown.wide * shown.wide;
        scene.extend([
            four(frame.right, tan[0]),
            four(frame.up, tan[1]),
            four(frame.eye(), size.1 as f32 / (2.0 * tan[1])),
            four(sun, bright),
            four(shown.middle[0], shown.part),
            four(shown.middle[1], shown.long),
            [
                shown.alone.unwrap_or(0.0) as f32,
                f32::from(u8::from(shown.alone.is_some())),
                shown.pieces as f32,
                l.shards as f32,
            ],
            [
                size.0 as f32,
                size.1 as f32,
                p.size.0 as f32,
                p.size.1 as f32,
            ],
            [
                room,
                POWDER * (1.0 - shown.fades) * disc / shown.pieces as f32,
                shown.wide,
                0.014 * shown.wide * (1.0 - shown.fades),
            ],
            [shown.reach, FRESH, SHADE as f32, shown.since],
        ]);
        for (at, turn, there) in shown.left {
            scene.extend([four(at, there), turn.to_array()]);
        }
        let balls = shown.whole.iter().map(|(at, wide)| four(*at, *wide));
        scene.extend(shadow_balls(shown.present, balls));
        debug_assert_eq!(scene.len(), SCENE);
        queue.write_buffer(&self.uniform, 0, bytes(&scene));
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("pieces of moons"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipes.fly);
            pass.set_bind_group(0, &l.fly, &[]);
            pass.dispatch_workgroups(l.pieces.div_ceil(64), 1, 1);
        }
        let depth = |view, load, store| {
            Some(wgpu::RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(wgpu::Operations { load, store }),
                stencil_ops: None,
            })
        };
        let clear = |view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        for (view, pipe) in [
            (&self.shade, &self.pipes.shade),
            (&p.depth, &self.pipes.deep),
        ] {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("depth of shards"),
                depth_stencil_attachment: depth(
                    view,
                    wgpu::LoadOp::Clear(FAR),
                    wgpu::StoreOp::Store,
                ),
                ..Default::default()
            });
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, &l.shade, &[]);
            pass.draw(0..l.corners, 0..1);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shade of powder"),
                color_attachments: &[clear(&self.dusty)],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipes.dusty);
            pass.set_bind_group(0, &l.dusty, &[]);
            pass.draw(0..6, 0..l.pieces);
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("powder"),
            color_attachments: &[clear(&p.behind), clear(&p.front)],
            depth_stencil_attachment: depth(&p.depth, wgpu::LoadOp::Load, wgpu::StoreOp::Discard),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipes.powder);
        pass.set_bind_group(0, &l.small, &[]);
        pass.draw(0..6, 0..l.pieces);
    }

    fn there(&self) -> Option<(&Loaded, &Powder)> {
        self.shown.as_ref()?;
        Some((self.loaded.as_ref()?, self.powder.as_ref()?))
    }

    /// Before the ring: all that is solid, and the powder behind it.
    pub fn draw_behind(&self, pass: &mut wgpu::RenderPass, planets: &Planets) {
        let Some((l, p)) = self.there() else { return };
        // Each moon with its own map: the corners of the first come first.
        for k in 0..2 {
            if !planets.bind(pass, self.globes + k) {
                continue;
            }
            pass.set_pipeline(&self.pipes.solid);
            pass.set_bind_group(2, &l.solid, &[]);
            let (from, to) = match k {
                0 => (0, l.first),
                _ => (l.first, l.corners),
            };
            pass.draw(from..to, self.globes + k..self.globes + k + 1);
        }
        pass.set_pipeline(&self.pipes.splinter);
        pass.set_bind_group(0, &l.small, &[]);
        pass.draw(0..6, 0..l.pieces * SPLINTERS);
        self.veil(pass, p, 0);
    }

    fn veil(&self, pass: &mut wgpu::RenderPass, p: &Powder, k: usize) {
        pass.set_pipeline(&self.pipes.veil);
        pass.set_bind_group(0, &p.veils[k], &[]);
        pass.draw(0..3, 0..1);
    }

    /// Once the ring is drawn: its shade on the ring, and the powder before it.
    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        let Some((l, p)) = self.there() else { return };
        pass.set_pipeline(&self.pipes.on_ring);
        pass.set_bind_group(0, &l.small, &[]);
        pass.draw(0..6, 0..1);
        self.veil(pass, p, 1);
    }
}

fn make_always(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::BindGroupLayout,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("powder_veil"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("powder_veil"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("powder_veil_vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("powder_veil_fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: HDR_FORMAT,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}
