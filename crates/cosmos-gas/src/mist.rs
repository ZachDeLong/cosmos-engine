//! Gas that has spread out, drawn as a volume: the host side of
//! `shaders/cosmos-gas/src/mist.rs`, where it is said how.

use crate::card::Card;
use crate::gas::Gas;
use crate::gpu_time::GpuTime;
use glam::{Vec3, Vec4};

/// As in the shader.
const SIDE: u32 = 96;
const ACROSS: u32 = 12;
const LAYERS: u32 = 7;
const VOLUMES: u32 = 7;
/// Texels along each side of the noise, and how many bumps of each of its four sizes.
const GRAIN: usize = 128;
const BUMPS: [i32; 4] = [5, 10, 20, 40];
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;

/// How spread gas is shown. All of this is a choice, not physics.
#[derive(Clone, Copy, Debug)]
pub struct Spread {
    /// How much light a way of 1 GM/c^2 holds back in gas of the density `dense` (the star
    /// spread evenly over a ball of the radius `dense`), and with which power of the density
    /// that grows. Hot gas has 2 (Kramers).
    pub holds: f64,
    pub dense: f64,
    pub power: f64,
    /// Threads below the size of a piece: how strong, how much hotter where they are dense,
    /// how many over the picture, and how far they are drawn out before others come.
    pub threads: f64,
    pub hotter: f64,
    pub fine: f64,
    pub drawn: f64,
    /// The tones of spread gas, as in `Style`: those of the thrown star go over to these.
    pub cooler: f64,
    pub bright: f64,
    pub white: f64,
    pub contrast: f64,
    pub ember: f64,
    /// Gas is shown thinner up to this share of the way from the eye to the hole.
    pub clear: f64,
    /// The pieces of the cold stream are drawn longer along their way than they are, by so many
    /// times their size.
    pub longer: f64,
    /// `Style::thick` for the cold stream, which does not grow thicker with the rest.
    pub thick: f64,
    /// How bright the cold stream is.
    pub glows: f64,
    /// How strong its painted threads are.
    pub strands: f64,
    /// The light of the gas for an eye that is 30 GM/c^2 away, over that for one at 120: close
    /// by a camera is set darker.
    pub near: f64,
    /// The length of a step of a ray, over its distance from the hole.
    pub step: f64,
    /// Pixels of the picture for one of the volume's, along each side.
    pub rough: f64,
    /// How far its tones have gone over: 0 those of the thrown star, 1 those from here.
    pub toned: f64,
    /// How much of the gas is shown like this: 0 none, 1 all that is not finer than the cells.
    pub there: f64,
}

impl Spread {
    /// Between a number of the thrown star's look and that of spread gas.
    pub fn between(&self, thrown: f64, spread: f64) -> f64 {
        thrown + (spread - thrown) * self.toned
    }

    /// How bright the gas is for an eye that is so far from the hole, over that at 120.
    pub fn exposure(&self, far: f64) -> f64 {
        let x = ((far - 30.0) / 90.0).clamp(0.0, 1.0);
        let x = x * x * (3.0 - 2.0 * x);
        1.0 + (self.near - 1.0) * (1.0 - x) * self.there
    }
}

impl Default for Spread {
    fn default() -> Self {
        Self {
            holds: 0.03,
            dense: 65.0,
            power: 1.8,
            threads: 0.95,
            hotter: 0.2,
            fine: 3.1,
            drawn: 4.0,
            cooler: 7e4,
            bright: 2.4,
            white: 4500.0,
            contrast: 0.7,
            ember: 0.6,
            clear: 0.95,
            longer: 4.0,
            thick: 220.0,
            glows: 1.0,
            strands: 2.6,
            near: 0.4,
            step: 0.05,
            rough: 2.0,
            toned: 1.0,
            there: 1.0,
        }
    }
}

#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Mist {
    size: Vec4,
    gas: Vec4,
    flow: Vec4,
    tone: Vec4,
    lamp: Vec4,
}

struct Targets {
    size: (u32, u32),
    rough: u32,
    /// The pieces that are drawn by themselves, in every pixel and in a quarter of them along
    /// each side; then how far away they are.
    near: [wgpu::TextureView; 2],
    depth: wgpu::TextureView,
    /// The volume before them and behind them.
    front: wgpu::TextureView,
    back: wgpu::TextureView,
    march: (u32, u32),
}

pub struct Volume {
    mist: wgpu::Buffer,
    sums: [wgpu::TextureView; 2],
    cells: wgpu::Buffer,
    solids: Vec<(wgpu::Texture, wgpu::TextureView)>,
    /// Whether places are kept as whole numbers, which are finer than halves of a float.
    whole: bool,
    grain: wgpu::TextureView,
    smooth: wgpu::Sampler,
    again: wgpu::Sampler,
    /// Who is drawn how, and how often what is drawn.
    list: Option<(u32, wgpu::Buffer)>,
    calls: wgpu::Buffer,
    none: wgpu::Buffer,
    sort: wgpu::ComputePipeline,
    lay: wgpu::RenderPipeline,
    settle: wgpu::ComputePipeline,
    near: wgpu::RenderPipeline,
    soft: wgpu::RenderPipeline,
    march: wgpu::RenderPipeline,
    ring: wgpu::RenderPipeline,
    join: wgpu::RenderPipeline,
    targets: Option<Targets>,
    /// Which two of the four kinds of threads are followed next: the others stay as they were
    /// one picture before.
    turn: u32,
    /// How long the card takes for each part, for measurements.
    pub clock: Option<GpuTime>,
}

/// What the whole picture has already.
pub struct Seen<'a> {
    pub look: &'a wgpu::Buffer,
    pub table: &'a wgpu::Buffer,
    pub colours: &'a wgpu::Buffer,
}

/// Smooth noise that begins again after `period` bumps, about -1 to 1: slopes at the corners
/// of a grid.
fn noise(p: Vec3, period: i32) -> f32 {
    let f = p.floor();
    let t = p - f;
    let s = t * t * t * (t * (t * 6.0 - Vec3::splat(15.0)) + Vec3::splat(10.0));
    let mut sum = 0.0;
    for k in 0..8 {
        let d = glam::IVec3::new(k & 1, k >> 1 & 1, k >> 2);
        let at = (f.as_ivec3() + d).rem_euclid(glam::IVec3::splat(period));
        let h = |own: i32| {
            crate::sun::shape::hash(at.x + 97 * own, at.y + 13 * period, at.z) * 2.0 - 1.0
        };
        let off = t - d.as_vec3();
        let one = |s: f32, d: i32| if d == 1 { s } else { 1.0 - s };
        let w = one(s.x, d.x) * one(s.y, d.y) * one(s.z, d.z);
        sum += w * (h(0) * off.x + h(1) * off.y + h(2) * off.z);
    }
    sum
}

/// Four sizes of noise in one volume that repeats, each with a mean square of 1 / 2.5^2.
/// Made beside pictures of something else, so on two threads and not on all.
fn grain(card: &Card) -> wgpu::TextureView {
    let mut all = vec![[0.0f32; 4]; GRAIN.pow(3)];
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(2));
    let part = GRAIN.div_ceil(threads) * GRAIN * GRAIN;
    std::thread::scope(|s| {
        for (n, own) in all.chunks_mut(part).enumerate() {
            s.spawn(move || {
                for (i, texel) in own.iter_mut().enumerate() {
                    let i = n * part + i;
                    let at = [i % GRAIN, i / GRAIN % GRAIN, i / GRAIN / GRAIN];
                    let at = Vec3::from(at.map(|x| (x as f32 + 0.5) / GRAIN as f32));
                    *texel = BUMPS.map(|b| noise(at * b as f32, b));
                }
            });
        }
    });
    let mut square = [0.0f64; 4];
    for texel in &all {
        for (sum, x) in square.iter_mut().zip(texel) {
            *sum += f64::from(x * x);
        }
    }
    let by = square.map(|s| (0.4 / (s / all.len() as f64).sqrt()) as f32);
    let data: Vec<[i8; 4]> = all
        .iter()
        .map(|t| std::array::from_fn(|k| (127.0 * (t[k] * by[k]).clamp(-1.0, 1.0)) as i8))
        .collect();
    let side = GRAIN as u32;
    let size = wgpu::Extent3d {
        width: side,
        height: side,
        depth_or_array_layers: side,
    };
    let texture = card.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("threads"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: wgpu::TextureFormat::Rgba8Snorm,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    card.queue.write_texture(
        texture.as_image_copy(),
        bytemuck::cast_slice(&data),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * side),
            rows_per_image: Some(side),
        },
        size,
    );
    texture.create_view(&Default::default())
}

fn flat(
    card: &Card,
    name: &str,
    size: (u32, u32),
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    card.device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(name),
            size: wgpu::Extent3d {
                width: size.0.max(1),
                height: size.1.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    to: &[&wgpu::TextureView],
    clear: wgpu::Color,
) -> wgpu::RenderPass<'a> {
    let one = |view| {
        Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(clear),
                store: wgpu::StoreOp::Store,
            },
        })
    };
    let to: Vec<_> = to.iter().map(|view| one(*view)).collect();
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &to,
        ..Default::default()
    })
}

type Bound<'a> = (u32, wgpu::BindingResource<'a>);

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    with: &[Bound<'_>],
) -> wgpu::BindGroup {
    let entries: Vec<_> = with
        .iter()
        .map(|(binding, r)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: r.clone(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &entries,
    })
}

impl Volume {
    pub fn new(card: &Card) -> Self {
        let device = &card.device;
        let module = card.shaders();
        let pipe = |vs: &str, fs: &str, to: &[(wgpu::TextureFormat, Option<wgpu::BlendState>)]| {
            let targets: Vec<_> = to
                .iter()
                .map(|(format, blend)| {
                    Some(wgpu::ColorTargetState {
                        format: *format,
                        blend: *blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })
                })
                .collect();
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
                    targets: &targets,
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        use wgpu::BlendFactor::{One, SrcAlpha, Zero};
        let blend = |src_factor, dst_factor| wgpu::BlendComponent {
            src_factor,
            dst_factor,
            operation: wgpu::BlendOperation::Add,
        };
        let more = Some(wgpu::BlendState {
            color: blend(One, One),
            alpha: blend(One, One),
        });
        // Adds the light and dims what is behind it.
        let over = Some(wgpu::BlendState {
            color: blend(One, SrcAlpha),
            alpha: blend(Zero, One),
        });
        let side = wgpu::Extent3d {
            width: SIDE,
            height: SIDE,
            depth_or_array_layers: SIDE,
        };
        let whole = device
            .features()
            .contains(wgpu::Features::TEXTURE_FORMAT_16BIT_NORM);
        let solids = (0..VOLUMES)
            .map(|k| {
                let own = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("cells"),
                    size: side,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D3,
                    format: if whole && k > 2 {
                        wgpu::TextureFormat::Rgba16Snorm
                    } else {
                        HDR
                    },
                    usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                let view = own.create_view(&Default::default());
                (own, view)
            })
            .collect();
        let sampler = |address: wgpu::AddressMode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: address,
                address_mode_v: address,
                address_mode_w: address,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            })
        };
        let kernel = |name: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module: &module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        use wgpu::BufferUsages as U;
        let buffer = |size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("calls"),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        // Six corners each: the pieces, their softer half, and the layers.
        let none = buffer(48, U::COPY_SRC | U::COPY_DST);
        let calls = [[6u32, 0, 0, 0], [6, 0, 6, 0], [6, 0, 0, 0]];
        card.queue
            .write_buffer(&none, 0, bytemuck::cast_slice(&calls));
        let tiles = (ACROSS * SIDE, SIDE.div_ceil(ACROSS) * SIDE);
        Self {
            mist: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("mist"),
                size: size_of::<Mist>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            sums: [(); 2].map(|_| flat(card, "sums", tiles, HDR)),
            cells: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("cells"),
                size: 8 * u64::from(VOLUMES) * u64::from(SIDE).pow(3),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            solids,
            whole,
            grain: grain(card),
            smooth: sampler(wgpu::AddressMode::ClampToEdge),
            again: sampler(wgpu::AddressMode::Repeat),
            lay: pipe("mist::lay_vs", "mist::lay_fs", &[(HDR, more), (HDR, more)]),
            settle: kernel("mist::settle_cs"),
            sort: kernel("mist::list_cs"),
            list: None,
            calls: buffer(48, U::STORAGE | U::INDIRECT | U::COPY_DST),
            none,
            near: pipe("mist::near_vs", "mist::near_fs", &[(HDR, more)]),
            soft: pipe(
                "mist::near_vs",
                "mist::soft_fs",
                &[(HDR, more), (DEPTH, more)],
            ),
            march: pipe(
                "draw::full_vs",
                "mist::march_fs",
                &[(HDR, None), (HDR, None)],
            ),
            ring: pipe(
                "draw::full_vs",
                "mist::ring_fs",
                &[(HDR, None), (HDR, None)],
            ),
            join: pipe("draw::full_vs", "mist::join_fs", &[(HDR, over)]),
            targets: None,
            turn: 0,
            clock: None,
        }
    }

    fn sized(&mut self, card: &Card, size: (u32, u32), rough: u32) {
        let fits = |t: &Targets| t.size == size && t.rough == rough;
        if self.targets.as_ref().is_some_and(fits) {
            return;
        }
        let small = (size.0.div_ceil(4), size.1.div_ceil(4));
        let march = (size.0.div_ceil(rough), size.1.div_ceil(rough));
        self.targets = Some(Targets {
            size,
            rough,
            near: [size, small].map(|s| flat(card, "pieces", s, HDR)),
            depth: flat(card, "how far", small, DEPTH),
            front: flat(card, "before", march, HDR),
            back: flat(card, "behind", march, HDR),
            march,
        });
    }

    /// All but the sky: what [`Self::join`] lays over it. `star`: its mass; `thick`: that of the
    /// `Style`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        card: &Card,
        encoder: &mut wgpu::CommandEncoder,
        gas: &Gas,
        seen: &Seen<'_>,
        star: f64,
        thick: f64,
        spread: &Spread,
        size: (u32, u32),
    ) {
        self.sized(card, size, spread.rough.max(1.0) as u32);
        let clock = &mut self.clock;
        let mut mark = |encoder: &mut wgpu::CommandEncoder, name| {
            if let Some(clock) = clock {
                clock.mark(encoder, name);
            }
        };
        mark(encoder, "lists");
        let t = self.targets.as_ref().expect("made above");
        let v = |a: f64, b: f64, c: f64, d: f64| glam::DVec4::new(a, b, c, d).as_vec4();
        let dense = star / (4.0 / 3.0 * std::f64::consts::PI * spread.dense.powi(3));
        let mist = Mist {
            size: v(
                t.march.0.into(),
                t.march.1.into(),
                spread.holds,
                spread.power,
            ),
            gas: v(
                dense,
                2.5 * spread.threads,
                2.5 * spread.hotter,
                spread.fine,
            ),
            flow: v(spread.drawn, 8.0, spread.clear, spread.there),
            tone: v(
                spread.step,
                f64::from(u8::from(self.whole)),
                0.65 * spread.clear,
                spread.strands,
            ),
            lamp: Vec4::new(
                (spread.thick / thick) as f32,
                spread.glows as f32,
                spread.longer as f32,
                gas.count as f32,
            ),
        };
        card.queue
            .write_buffer(&self.mist, 0, bytemuck::bytes_of(&mist));
        use wgpu::BindingResource::{Sampler, TextureView};
        let device = &card.device;
        let look = (0, seen.look.as_entire_binding());
        let own = (1, self.mist.as_entire_binding());
        let there = spread.there > 0.0;
        if self
            .list
            .as_ref()
            .is_none_or(|(count, _)| *count != gas.count)
        {
            let list = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("who is drawn how"),
                size: 4 * u64::from(gas.count) * u64::from(1 + LAYERS),
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            });
            self.list = Some((gas.count, list));
        }
        let (_, list) = self.list.as_ref().expect("made above");
        encoder.copy_buffer_to_buffer(&self.none, 0, &self.calls, 0, 48);
        {
            let with = [
                look.clone(),
                own.clone(),
                (2, gas.place.as_entire_binding()),
                (3, gas.guess.as_entire_binding()),
                (4, gas.clock.as_entire_binding()),
                (5, list.as_entire_binding()),
                (6, self.calls.as_entire_binding()),
            ];
            let group = bind(device, &self.sort.get_bind_group_layout(0), &with);
            let mut p = encoder.begin_compute_pass(&Default::default());
            p.set_pipeline(&self.sort);
            p.set_bind_group(0, &group, &[]);
            p.dispatch_workgroups(gas.count.div_ceil(64), 1, 1);
        }
        if there {
            mark(encoder, "into cells");
            let with = [
                look.clone(),
                own.clone(),
                (2, gas.place.as_entire_binding()),
                (3, gas.guess.as_entire_binding()),
                (4, gas.dense.as_entire_binding()),
                (5, gas.lean.as_entire_binding()),
                (6, gas.clock.as_entire_binding()),
                (9, list.as_entire_binding()),
            ];
            let group = bind(device, &self.lay.get_bind_group_layout(0), &with);
            let mut p = pass(
                encoder,
                &[&self.sums[0], &self.sums[1]],
                wgpu::Color::TRANSPARENT,
            );
            p.set_pipeline(&self.lay);
            p.set_bind_group(0, &group, &[]);
            p.draw_indirect(&self.calls, 32);
            drop(p);
            mark(encoder, "threads");
            let with = [
                look.clone(),
                own.clone(),
                (2, TextureView(&self.sums[0])),
                (3, TextureView(&self.sums[1])),
                (4, self.cells.as_entire_binding()),
                (5, TextureView(&self.solids[1].1)),
                (6, Sampler(&self.smooth)),
            ];
            let group = bind(device, &self.settle.get_bind_group_layout(0), &with);
            let mut p = encoder.begin_compute_pass(&Default::default());
            p.set_pipeline(&self.settle);
            p.set_bind_group(0, &group, &[]);
            let n = SIDE.div_ceil(4);
            p.dispatch_workgroups(n, n, n);
            drop(p);
            mark(encoder, "copies");
            let each = 8 * u64::from(SIDE).pow(3);
            self.turn ^= 1;
            let left = 3 + 2 * self.turn as usize;
            for (k, (solid, _)) in self.solids.iter().enumerate() {
                if (left..left + 2).contains(&k) {
                    continue;
                }
                encoder.copy_buffer_to_texture(
                    wgpu::TexelCopyBufferInfo {
                        buffer: &self.cells,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: k as u64 * each,
                            bytes_per_row: Some(8 * SIDE),
                            rows_per_image: Some(SIDE),
                        },
                    },
                    solid.as_image_copy(),
                    solid.size(),
                );
            }
        }
        let with = [
            look.clone(),
            own.clone(),
            (2, gas.place.as_entire_binding()),
            (3, gas.guess.as_entire_binding()),
            (4, gas.dense.as_entire_binding()),
            (6, gas.clock.as_entire_binding()),
            (7, seen.table.as_entire_binding()),
            (8, seen.colours.as_entire_binding()),
            (9, list.as_entire_binding()),
        ];
        for (k, (name, pipe)) in [("pieces", &self.near), ("soft pieces", &self.soft)]
            .into_iter()
            .enumerate()
        {
            mark(encoder, name);
            let group = bind(device, &pipe.get_bind_group_layout(0), &with);
            let to = [&t.near[k], &t.depth];
            let mut p = pass(encoder, &to[..=k], wgpu::Color::TRANSPARENT);
            p.set_pipeline(pipe);
            p.set_bind_group(0, &group, &[]);
            p.draw_indirect(&self.calls, 16 * k as u64);
        }
        mark(encoder, "rays");
        // Without a volume all of what is behind gets through.
        let mut p = pass(encoder, &[&t.front, &t.back], wgpu::Color::BLACK);
        if there {
            let mut with = vec![
                look,
                own,
                (2, seen.colours.as_entire_binding()),
                (3, Sampler(&self.smooth)),
                (4, Sampler(&self.again)),
                (12, TextureView(&self.grain)),
                (13, TextureView(&t.depth)),
            ];
            let solids = self.solids.iter().zip(5..);
            with.extend(solids.map(|((_, view), k)| (k, TextureView(view))));
            // One ray for each pixel, then more where the light ring is.
            for pipe in [&self.march, &self.ring] {
                if std::ptr::eq(pipe, &self.ring) {
                    // It paints no threads.
                    with.retain(|(k, _)| *k != 4 && !(7..=12).contains(k));
                }
                let group = bind(device, &pipe.get_bind_group_layout(0), &with);
                p.set_pipeline(pipe);
                p.set_bind_group(0, &group, &[]);
                p.draw(0..3, 0..1);
            }
        }
        drop(p);
        mark(encoder, "sky");
    }

    /// Lays it over what is there.
    pub fn join(&self, card: &Card, p: &mut wgpu::RenderPass<'_>, look: &wgpu::Buffer) {
        let t = self.targets.as_ref().expect("it was drawn");
        use wgpu::BindingResource::{Sampler, TextureView};
        let with = [
            (0, look.as_entire_binding()),
            (1, Sampler(&self.smooth)),
            (2, TextureView(&t.near[0])),
            (3, TextureView(&t.near[1])),
            (4, TextureView(&t.front)),
            (5, TextureView(&t.back)),
            (6, self.mist.as_entire_binding()),
        ];
        let group = bind(&card.device, &self.join.get_bind_group_layout(0), &with);
        p.set_pipeline(&self.join);
        p.set_bind_group(0, &group, &[]);
        p.draw(0..3, 0..1);
    }
}
