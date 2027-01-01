//! The light of the ring the game starts with, on the graphics card: `open_ring.rs` in
//! `shaders/cosmos-draw` says what it does (research/notes/opening-ring-light.md).
//!
//! Before the picture: the particles of a small ring are counted, as a large one has done by
//! itself, and smaller copies of the counters are made. In the picture: one triangle over all
//! of it, that hides what is behind the ring.

use super::{DEPTH_FORMAT, HDR_FORMAT, open_look, planet_map, ring_draw, ring_map, uniform_entry};

/// How wide a tile is, in pixels (`TILE` in the shader).
const TILE: u32 = 64;
/// From two pixels to 128. The light of splashed ice reaches 128, and where there may be some of
/// it is asked of the widest.
const SIZES: u32 = 7;
const COPIES: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const VEIL: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;
/// Distances at which the ring's mean over all angles is known (`first_planet::round_fs`).
const ROUNDS: u32 = 256;
/// How thick the untouched ring is taken to be (`TAU` in the shader).
pub const TAU: f32 = 0.12;

/// How long a shred of the ring at a moon drifts before another takes its place, in the ring's
/// time (`stir.rs` in the shader).
pub const CHURNS: f64 = 0.12;

/// The particles of a small ring.
pub struct Small<'a> {
    pub pos: wgpu::BufferBinding<'a>,
    pub vel: wgpu::BufferBinding<'a>,
    pub n: u32,
}

pub struct OpenRing {
    splat_layout: wgpu::BindGroupLayout,
    splat: wgpu::ComputePipeline,
    rough_layout: wgpu::BindGroupLayout,
    rough: wgpu::RenderPipeline,
    first_layout: wgpu::BindGroupLayout,
    first: wgpu::RenderPipeline,
    next_layout: wgpu::BindGroupLayout,
    along_layout: wgpu::BindGroupLayout,
    along: wgpu::RenderPipeline,
    /// How far apart the places of each pass along the ring are, what a pixel counts for, and
    /// from where on five of them are no chance.
    steps: [wgpu::Buffer; 3],
    next: wgpu::RenderPipeline,
    slope_layout: wgpu::BindGroupLayout,
    slope: wgpu::RenderPipeline,
    lean_layout: wgpu::BindGroupLayout,
    lean: wgpu::RenderPipeline,
    known_layout: wgpu::BindGroupLayout,
    known: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    ring: wgpu::RenderPipeline,
    /// The same around a moon, on tiles of its own.
    stirred: wgpu::RenderPipeline,
    round_layout: wgpu::BindGroupLayout,
    round: wgpu::RenderPipeline,
    /// The ring's mean over all angles, by distance: its shadow is on the planet.
    rounds: wgpu::Texture,
    planet_layout: wgpu::BindGroupLayout,
    planet: wgpu::RenderPipeline,
    /// The planet without particles about it.
    planet_alone: wgpu::BindGroup,
    /// What the ice and the planet's clouds look like (`open_look.rs`).
    looks: [wgpu::Texture; 2],
    sampler: wgpu::Sampler,
    size: (u32, u32),
    copies: wgpu::Texture,
    /// The same along the ring, over 5, 25 and 125 pixels of the first copy.
    lines: [wgpu::Texture; 3],
    /// How rough the marked ice is, an eighth as wide as the picture.
    roughs: wgpu::Texture,
    /// Which way the ring changes: a quarter as wide as the picture.
    slopes: wgpu::Texture,
    /// Its share by the coarse copies and how its waves lie, an eighth as wide.
    wide: wgpu::Texture,
    /// All that is known of it, half as wide.
    all: wgpu::Texture,
    /// The veil of what flies, half as wide.
    veils: wgpu::Texture,
    /// The counters of a small ring.
    own: Option<wgpu::Buffer>,
    /// The passes of the last picture, for as long as they read and write the same.
    ready: Option<Ready>,
}

/// What a pass writes to, how and from what.
struct Pass {
    /// The first, and with it the veil once.
    to: Vec<wgpu::TextureView>,
    pipe: wgpu::RenderPipeline,
    from: wgpu::BindGroup,
    /// What is there where nothing is drawn.
    sky: [f64; 4],
    /// Only the tiles that have something in them.
    tiles: bool,
}

struct Ready {
    /// The uniforms, the discs and the counters, and where in its buffer the last are.
    from: ([wgpu::Buffer; 3], u64, Option<wgpu::BufferSize>),
    passes: Vec<Pass>,
    /// What the ring is drawn from, and what the planet.
    bind: [wgpu::BindGroup; 2],
}

fn storage(binding: u32, stage: wgpu::ShaderStages, writes: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: stage,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: !writes },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn frame(stage: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        visibility: stage,
        ..uniform_entry()
    }
}

fn plain(binding: u32) -> wgpu::BindGroupLayoutEntry {
    picture(binding)[0]
}

fn picture(binding: u32) -> [wgpu::BindGroupLayoutEntry; 2] {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty,
        count: None,
    };
    [
        entry(
            binding,
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
        ),
        entry(
            binding + 1,
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        ),
    ]
}

fn entry(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}

fn view_of(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    entry(binding, wgpu::BindingResource::TextureView(view))
}

impl OpenRing {
    /// `on`: the uniforms and the discs.
    pub fn new(
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        module: &wgpu::ShaderModule,
        [uniform, discs]: [&wgpu::Buffer; 2],
    ) -> Self {
        const FS: wgpu::ShaderStages = wgpu::ShaderStages::VERTEX_FRAGMENT;
        const CS: wgpu::ShaderStages = wgpu::ShaderStages::COMPUTE;
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let splat_layout = layout(
            "count a small ring",
            &[
                storage(0, CS, false),
                storage(1, CS, false),
                frame(CS),
                storage(3, CS, false),
                storage(4, CS, true),
            ],
        );
        let three = [storage(0, FS, false), storage(1, FS, false), frame(FS)];
        let rough_layout = layout("how rough the marked ice is", &three);
        let first_layout = layout("first copy", &[&three[..], &picture(3)].concat());
        let next_layout = layout("next copy", &[&picture(0)[..], &[frame(FS)]].concat());
        let mut five = vec![frame(FS)];
        five.extend(picture(3));
        five.push(wgpu::BindGroupLayoutEntry {
            binding: 5,
            ..frame(FS)
        });
        five.extend([6, 9].map(plain));
        let along_layout = layout("along the ring", &five);
        let mut some = vec![frame(FS)];
        some.extend(picture(3));
        some.push(plain(9));
        let slope_layout = layout("which way the ring changes", &some);
        some.push(plain(5));
        let lean_layout = layout("how its waves lie", &some);
        some.extend([6, 7, 8].map(plain));
        let known_layout = layout("what is known of the ring", &some);
        let mut all = [&three[..], &picture(3)].concat();
        all.extend([5, 6, 7, 9].map(plain));
        let ring_layout = layout("opening ring", &all);
        let mut some = vec![storage(1, FS, false), frame(FS)];
        some.extend(picture(3));
        let round_layout = layout("the ring all round", &some);
        let mut some = vec![storage(0, FS, false), frame(FS)];
        some.extend([picture(3)[1]]);
        some.extend([5, 6, 7].map(plain));
        let planet_layout = layout("the ring's planet", &some);
        let lined = |of: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(of)],
                immediate_size: 0,
            })
        };
        let splat = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("count a small ring"),
            layout: Some(&lined(&splat_layout)),
            module,
            entry_point: Some("open_splat_cs"),
            compilation_options: Default::default(),
            cache: None,
        });
        let pipe = |of: &wgpu::BindGroupLayout, [vs, fs]: [&str; 2], format, blend, depth| {
            let two = [(format, blend), (VEIL, None)].map(|(format, blend)| {
                Some(wgpu::ColorTargetState {
                    format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&lined(of)),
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
                    targets: if fs == "open_known_fs" {
                        &two
                    } else {
                        &two[..1]
                    },
                }),
                primitive: Default::default(),
                depth_stencil: (depth || vs == "disc_vs").then(|| wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(vs == "disc_vs"),
                    depth_compare: Some(match vs {
                        "disc_vs" => wgpu::CompareFunction::Greater,
                        _ => wgpu::CompareFunction::Always,
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let ice = ring_map::Today::decode(ring_draw::FILE).expect("the program's own ring");
        let looks = [open_look::ice(&ice), open_look::bands()];
        let looks = looks.map(|all| strip(device, queue, &open_look::sizes(all)));
        // The untouched ring, everywhere.
        let even = strip(device, queue, &[vec![[1.0, 0.0, 16.0, 0.0]]]);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("the ring's counters"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        let (even, bands) = (view(&even), view(&looks[1]));
        let planet_alone = bound(
            device,
            "the ring's planet",
            &planet_layout,
            &planet_from([uniform, discs], &sampler, [&even, &even, &bands]),
        );
        Self {
            round: pipe(
                &round_layout,
                ["tone_vs", "open_round_fs"],
                COPIES,
                None,
                false,
            ),
            round_layout,
            rounds: Self::copies(device, (2 * ROUNDS, 8), 1),
            planet: pipe(
                &planet_layout,
                ["disc_vs", "first_planet_fs"],
                HDR_FORMAT,
                over,
                true,
            ),
            planet_layout,
            planet_alone,
            looks,
            splat,
            first: pipe(
                &first_layout,
                ["tone_vs", "open_first_fs"],
                COPIES,
                None,
                false,
            ),
            next: pipe(
                &next_layout,
                ["tone_vs", "open_next_fs"],
                COPIES,
                None,
                false,
            ),
            ring: pipe(
                &ring_layout,
                ["open_ring_tiles_vs", "open_ring_fs"],
                HDR_FORMAT,
                over,
                true,
            ),
            stirred: pipe(
                &ring_layout,
                ["open_stirred_tiles_vs", "open_stirred_ring_fs"],
                HDR_FORMAT,
                over,
                true,
            ),
            along: pipe(
                &along_layout,
                ["open_tiles_vs", "open_along_fs"],
                COPIES,
                None,
                false,
            ),
            along_layout,
            slope: pipe(
                &slope_layout,
                ["open_tiles_vs", "open_slope_fs"],
                COPIES,
                None,
                false,
            ),
            slope_layout,
            lean: pipe(
                &lean_layout,
                ["open_tiles_vs", "open_lean_fs"],
                COPIES,
                None,
                false,
            ),
            lean_layout,
            known: pipe(
                &known_layout,
                ["open_far_tiles_vs", "open_known_fs"],
                COPIES,
                None,
                false,
            ),
            known_layout,
            steps: [(1.0f32, 14.0f32), (5.0, 10.0), (25.0, 9.0)].map(|(k, chance)| {
                let b = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("steps along the ring"),
                    size: 16,
                    usage: wgpu::BufferUsages::UNIFORM,
                    mapped_at_creation: true,
                });
                // Two pixels of the picture are one of the first copy, which is a mean over four.
                // `chance`: what five of them hardly get over by chance (`block` in the shader).
                let words = [2.0 * k, 4.0 * k, chance, 0.0].map(f32::to_le_bytes);
                let mut to = b.slice(..).get_mapped_range_mut().expect("mapped");
                to.copy_from_slice(words.as_flattened());
                drop(to);
                b.unmap();
                b
            }),
            lines: [(); 3].map(|_| Self::copies(device, (2, 2), 1)),
            slopes: Self::copies(device, (2, 2), 1),
            wide: Self::copies(device, (2, 2), 1),
            all: Self::copies(device, (2, 2), 1),
            veils: Self::half(device, (2, 2), 1, VEIL),
            splat_layout,
            rough: pipe(
                &rough_layout,
                ["tone_vs", "open_rough_fs"],
                COPIES,
                None,
                false,
            ),
            rough_layout,
            roughs: Self::copies(device, (2, 2), 1),
            first_layout,
            next_layout,
            layout: ring_layout,
            sampler,
            size: (0, 0),
            copies: Self::copies(device, (2, 2), SIZES),
            own: None,
            ready: None,
        }
    }

    fn copies(device: &wgpu::Device, size: (u32, u32), sizes: u32) -> wgpu::Texture {
        Self::half(device, size, sizes, COPIES)
    }

    fn half(
        device: &wgpu::Device,
        (wide, high): (u32, u32),
        sizes: u32,
        format: wgpu::TextureFormat,
    ) -> wgpu::Texture {
        let half = (wide.div_ceil(2), high.div_ceil(2));
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("the ring's counters"),
            size: wgpu::Extent3d {
                width: half.0,
                height: half.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: sizes.min(half.0.max(half.1).ilog2() + 1),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
    }

    /// Count a small ring's particles into an image of its own, which comes back.
    pub fn count(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        [uniform, discs]: [&wgpu::Buffer; 2],
        size: (u32, u32),
        small: Small<'_>,
    ) -> wgpu::Buffer {
        let bytes = size.0 as u64 * size.1 as u64 * 8;
        let own = self.own.take().filter(|b| b.size() == bytes);
        let own = own.unwrap_or_else(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("a small ring's counters"),
                size: bytes,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        encoder.clear_buffer(&own, 0, None);
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("count a small ring"),
            layout: &self.splat_layout,
            entries: &[
                entry(0, wgpu::BindingResource::Buffer(small.pos)),
                entry(1, wgpu::BindingResource::Buffer(small.vel)),
                entry(2, uniform.as_entire_binding()),
                entry(3, discs.as_entire_binding()),
                entry(4, own.as_entire_binding()),
            ],
        });
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.splat);
        pass.set_bind_group(0, &bind, &[]);
        let groups = small.n.div_ceil(64);
        pass.dispatch_workgroups(groups.min(65_535), groups.div_ceil(65_535), 1);
        drop(pass);
        self.own = Some(own.clone());
        own
    }

    /// Make the smaller copies of the counters in `image`, and say what the ring is drawn from,
    /// and what the planet.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        [uniform, discs]: [&wgpu::Buffer; 2],
        size: (u32, u32),
        image: wgpu::BufferBinding<'_>,
    ) -> (wgpu::BindGroup, wgpu::BindGroup) {
        if self.size != size {
            self.ready = None;
            (self.size, self.copies) = (size, Self::copies(device, size, SIZES));
            self.lines = [(); 3].map(|_| Self::copies(device, size, 1));
            let half = |(w, h): (u32, u32)| (w.div_ceil(2), h.div_ceil(2));
            self.slopes = Self::copies(device, half(size), 1);
            self.roughs = Self::copies(device, half(half(size)), 1);
            self.wide = Self::copies(device, half(half(size)), 1);
            self.all = Self::copies(device, size, 1);
            self.veils = Self::half(device, size, 1, VEIL);
        }
        let from = [uniform, discs, image.buffer].map(Clone::clone);
        let from = (from, image.offset, image.size);
        // To make them anew for each picture takes the processor a tenth of a millisecond.
        let ready = match self.ready.take().filter(|r| r.from == from) {
            Some(ready) => ready,
            None => {
                let (passes, bind) = self.passes(device, [uniform, discs], image);
                Ready { from, passes, bind }
            }
        };
        for pass in &ready.passes {
            pass.encode(encoder, self.tiles());
        }
        let bind = ready.bind.clone();
        self.ready = Some(ready);
        let [ring, planet] = bind;
        (ring, planet)
    }

    /// Let go of the counters, when another place is drawn.
    pub fn forget(&mut self) {
        self.ready = None;
    }

    /// All passes before the picture, in their order, and what the ring is drawn from.
    fn passes(
        &self,
        device: &wgpu::Device,
        [uniform, discs]: [&wgpu::Buffer; 2],
        image: wgpu::BufferBinding<'_>,
    ) -> (Vec<Pass>, [wgpu::BindGroup; 2]) {
        let mut passes = Vec::new();
        let mut add = |to: &[&wgpu::TextureView], pipe: &wgpu::RenderPipeline, from, sky, tiles| {
            let to = to.iter().map(|&t| t.clone()).collect();
            let pipe = pipe.clone();
            passes.push(Pass {
                to,
                pipe,
                from,
                sky,
                tiles,
            });
        };
        let none = [0.0; 4];
        let all = self.copies.create_view(&Default::default());
        let three = [
            entry(0, wgpu::BindingResource::Buffer(image)),
            entry(1, discs.as_entire_binding()),
            entry(2, uniform.as_entire_binding()),
        ];
        let view = |k: u32| {
            self.copies.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: k,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let from = bound(device, "how rough", &self.rough_layout, &three);
        let rough = self.roughs.create_view(&Default::default());
        add(&[&rough], &self.rough, from, none, false);
        let sampler = || entry(4, wgpu::BindingResource::Sampler(&self.sampler));
        for k in 0..self.copies.mip_level_count() {
            let last = view(k.max(1) - 1);
            let (pipe, from) = if k == 0 {
                let two = [view_of(3, &rough), sampler()];
                let all = [&three[..], &two].concat();
                (
                    &self.first,
                    bound(device, "first copy", &self.first_layout, &all),
                )
            } else {
                let two = [
                    entry(0, wgpu::BindingResource::TextureView(&last)),
                    entry(1, wgpu::BindingResource::Sampler(&self.sampler)),
                    entry(2, uniform.as_entire_binding()),
                ];
                (
                    &self.next,
                    bound(device, "next copy", &self.next_layout, &two),
                )
            };
            add(&[&view(k)], pipe, from, none, false);
        }
        let whole = |t: &wgpu::Texture| {
            t.create_view(&wgpu::TextureViewDescriptor {
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let own = || entry(2, uniform.as_entire_binding());
        // Which way it changes, and from that how its waves lie.
        let from = [own(), view_of(3, &all), sampler(), view_of(9, &all)];
        let from = bound(device, "ring's slopes", &self.slope_layout, &from);
        add(&[&whole(&self.slopes)], &self.slope, from, none, true);
        let slopes = self.slopes.create_view(&Default::default());
        let from = [
            own(),
            view_of(3, &all),
            sampler(),
            view_of(5, &slopes),
            view_of(9, &all),
        ];
        let from = bound(device, "how its waves lie", &self.lean_layout, &from);
        let wide = whole(&self.wide);
        add(&[&wide], &self.lean, from, [1.0, 0.0, 0.0, 0.0], true);
        let lines = self.lines.each_ref().map(whole);
        let first = view(0);
        for (k, to) in lines.iter().enumerate() {
            let last = if k == 0 { &first } else { &lines[k - 1] };
            let steps = entry(5, self.steps[k].as_entire_binding());
            let from = [
                own(),
                view_of(3, last),
                sampler(),
                steps,
                view_of(6, &wide),
                view_of(9, &all),
            ];
            let from = bound(device, "along the ring", &self.along_layout, &from);
            add(&[to], &self.along, from, none, true);
        }
        let from = [
            own(),
            view_of(3, &all),
            sampler(),
            view_of(5, &lines[0]),
            view_of(6, &lines[1]),
            view_of(7, &lines[2]),
            view_of(8, &wide),
            view_of(9, &all),
        ];
        let from = bound(device, "what is known", &self.known_layout, &from);
        let known = whole(&self.all);
        let veils = whole(&self.veils);
        add(
            &[&known, &veils],
            &self.known,
            from,
            [1.0, 0.0, 16.0, 0.0],
            true,
        );
        let [ice, bands] = self.looks.each_ref();
        let [ice, bands] = [ice, bands].map(|t| t.create_view(&Default::default()));
        let two = [
            view_of(3, &all),
            sampler(),
            view_of(5, &known),
            view_of(6, &veils),
            view_of(7, &ice),
            view_of(9, &all),
        ];
        let balls = entry(1, discs.as_entire_binding());
        let from = [balls, own(), view_of(3, &known), sampler()];
        let from = bound(device, "the ring all round", &self.round_layout, &from);
        let rounds = whole(&self.rounds);
        add(&[&rounds], &self.round, from, none, false);
        let from = planet_from([uniform, discs], &self.sampler, [&known, &rounds, &bands]);
        let planet = bound(device, "the ring's planet", &self.planet_layout, &from);
        let all = [&three[..], &two].concat();
        let ring = bound(device, "opening ring", &self.layout, &all);
        (passes, [ring, planet])
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass, bind: &wgpu::BindGroup) {
        pass.set_bind_group(0, bind, &[]);
        for part in [&self.ring, &self.stirred] {
            pass.set_pipeline(part);
            pass.draw(0..6, 0..self.tiles());
        }
    }

    /// The planet, by what [`Self::prepare`] said, before the ring.
    pub fn draw_planet(&self, pass: &mut wgpu::RenderPass, bind: &wgpu::BindGroup) {
        pass.set_pipeline(&self.planet);
        pass.set_bind_group(0, bind, &[]);
        pass.draw(0..6, 0..1);
    }

    /// The same with the shadow of an untouched ring.
    pub fn draw_planet_alone(&self, pass: &mut wgpu::RenderPass) {
        self.draw_planet(pass, &self.planet_alone);
    }

    fn tiles(&self) -> u32 {
        self.size.0.div_ceil(TILE) * self.size.1.div_ceil(TILE)
    }
}

/// What the planet is drawn from: the ring as it is known, its means all round, and the clouds.
fn planet_from<'a>(
    [uniform, discs]: [&'a wgpu::Buffer; 2],
    sampler: &'a wgpu::Sampler,
    [known, rounds, bands]: [&'a wgpu::TextureView; 3],
) -> [wgpu::BindGroupEntry<'a>; 6] {
    [
        entry(0, discs.as_entire_binding()),
        entry(2, uniform.as_entire_binding()),
        entry(4, wgpu::BindingResource::Sampler(sampler)),
        view_of(5, known),
        view_of(6, rounds),
        view_of(7, bands),
    ]
}

/// A strip of colours with all its smaller sizes.
fn strip(device: &wgpu::Device, queue: &wgpu::Queue, sizes: &[Vec<[f32; 4]>]) -> wgpu::Texture {
    let wide = |k: usize| wgpu::Extent3d {
        width: sizes[k].len() as u32,
        height: 1,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("strip"),
        size: wide(0),
        mip_level_count: sizes.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: COPIES,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (k, of) in sizes.iter().enumerate() {
        let half = |x: &f32| planet_map::short(*x).to_le_bytes();
        let bytes: Vec<u8> = of.as_flattened().iter().flat_map(half).collect();
        let to = wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: k as u32,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        };
        let rows = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(of.len() as u32 * 8),
            rows_per_image: None,
        };
        queue.write_texture(to, &bytes, rows, wide(k));
    }
    texture
}

fn bound(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    entries: &[wgpu::BindGroupEntry<'_>],
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries,
    })
}

impl Pass {
    fn encode(&self, encoder: &mut wgpu::CommandEncoder, tiles: u32) {
        let [r, g, b, a] = self.sky;
        let sky = [wgpu::Color { r, g, b, a }, wgpu::Color::TRANSPARENT];
        let to: Vec<_> = (self.to.iter().zip(sky))
            .map(|(view, sky)| {
                Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(sky),
                        store: wgpu::StoreOp::Store,
                    },
                })
            })
            .collect();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("copies of the ring's counters"),
            color_attachments: &to,
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(0, &self.from, &[]);
        if self.tiles {
            pass.draw(0..6, 0..tiles);
        } else {
            pass.draw(0..3, 0..1);
        }
    }
}
