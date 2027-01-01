//! Makes the lumps of ice that `patch_draw` shows, once, on the card
//! (`shaders/cosmos-patch/src/shape.rs`, research/notes/ring-pieces.md).

use wgpu::util::DeviceExt;

/// Different lumps, texels along a side of the cube each is kept on, and along
/// the block of frost. The shaders have the first as `SHAPES`, and one over the
/// second in `TEXEL`.
pub const SHAPES: u32 = 32;
pub const SIDE: u32 = 256;
/// The same for how deep their hollows are.
const HOLLOW: u32 = SIDE / 2;
const BLOCK: u32 = 64;

/// What makes each lump cover as much of the picture as its sphere does, on
/// average, with some larger and some smaller. Found by
/// `patch_draw::tests::pieces::sizes_of_the_lumps`.
pub const SCALE: [f32; SHAPES as usize] = [
    0.838, 0.707, 0.852, 0.878, 0.859, 0.764, 0.783, 0.863, 0.886, 0.901, 0.805, 0.836, 0.827,
    0.787, 0.839, 0.747, 0.821, 0.829, 1.002, 0.885, 0.895, 0.902, 0.892, 0.837, 1.088, 1.086,
    1.189, 1.171, 1.077, 1.021, 1.101, 1.085,
];

pub struct Shapes {
    pub layout: wgpu::BindGroupLayout,
    pub bind: wgpu::BindGroup,
    #[cfg(test)]
    pub lumps: wgpu::Texture,
}

fn image(
    device: &wgpu::Device,
    label: &str,
    size: wgpu::Extent3d,
    dimension: wgpu::TextureDimension,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: size.width.ilog2() + 1,
        sample_count: 1,
        dimension,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::STORAGE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// One level of a picture, or all of them.
fn view(
    t: &wgpu::Texture,
    dimension: wgpu::TextureViewDimension,
    level: Option<u32>,
) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(dimension),
        base_mip_level: level.unwrap_or(0),
        mip_level_count: level.map(|_| 1),
        ..Default::default()
    })
}

impl Shapes {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, module: &wgpu::ShaderModule) -> Self {
        // To try new lumps without building everything again.
        #[cfg(test)]
        if let Ok(all) = std::env::var("COSMOS_SCALE") {
            let all = all.trim_matches(['[', ']']).split(", ");
            let all: Vec<f32> = all.map(|x| x.parse().expect("a number")).collect();
            return Self::with(device, queue, module, all.try_into().expect("one a lump"));
        }
        Self::with(device, queue, module, SCALE)
    }

    pub fn with(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        module: &wgpu::ShaderModule,
        scale: [f32; SHAPES as usize],
    ) -> Self {
        use wgpu::TextureViewDimension::{CubeArray, D2Array, D3};
        let layers = 6 * SHAPES;
        let cubes = |side| wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: layers,
        };
        let block = wgpu::Extent3d {
            width: BLOCK,
            height: BLOCK,
            depth_or_array_layers: BLOCK,
        };
        let (flat, deep) = (wgpu::TextureDimension::D2, wgpu::TextureDimension::D3);
        let (fine, coarse) = (
            wgpu::TextureFormat::Rgba16Float,
            wgpu::TextureFormat::Rgba8Unorm,
        );
        let grain = wgpu::TextureFormat::Rgba8Snorm;
        let lumps = image(device, "lumps of ice", cubes(SIDE), flat, fine);
        let hollows = image(device, "their hollows", cubes(HOLLOW), flat, coarse);
        let frost = image(device, "frost", block, deep, grain);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });

        let uniform = |[side, far, first]: [u32; 3]| {
            let mut all = vec![side as f32, far as f32, first as f32, 0.0];
            all.extend(scale);
            let bytes: Vec<u8> = all.iter().flat_map(|x| x.to_le_bytes()).collect();
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("size of the lumps"),
                contents: &bytes,
                usage: wgpu::BufferUsages::UNIFORM,
            })
        };
        let pipe = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: None,
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let out = view(&lumps, D2Array, Some(0));
        self::heights(device, queue, &pipe, &uniform, &out);
        let run = |pipe: &wgpu::ComputePipeline,
                   side: Option<[u32; 2]>,
                   textures: &[(u32, &wgpu::TextureView)],
                   with_sampler: Option<u32>,
                   groups: [u32; 3]| {
            let uniform = side.map(|[side, first]| uniform([side, 0, first]));
            let mut entries: Vec<_> = textures
                .iter()
                .map(|(binding, view)| wgpu::BindGroupEntry {
                    binding: *binding,
                    resource: wgpu::BindingResource::TextureView(view),
                })
                .collect();
            entries.extend(uniform.as_ref().map(|u| wgpu::BindGroupEntry {
                binding: 0,
                resource: u.as_entire_binding(),
            }));
            entries.extend(with_sampler.map(|binding| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::Sampler(&sampler),
            }));
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("lumps of ice"),
                layout: &pipe.get_bind_group_layout(0),
                entries: &entries,
            });
            let mut encoder = device.create_command_encoder(&Default::default());
            let mut p = encoder.begin_compute_pass(&Default::default());
            p.set_pipeline(pipe);
            p.set_bind_group(0, &bind, &[]);
            let [x, y, z] = groups;
            p.dispatch_workgroups(x, y, z);
            drop(p);
            queue.submit([encoder.finish()]);
        };
        let around = |side: u32| side.div_ceil(8);

        let smaller = pipe("shape::smaller_cs");
        let shallower = pipe("shape::shallower_cs");
        let halve = |run: &mut dyn FnMut(u32, &wgpu::TextureView, &wgpu::TextureView),
                     of: &wgpu::Texture| {
            for level in 1..of.mip_level_count() {
                let (from, to) = (
                    view(of, D2Array, Some(level - 1)),
                    view(of, D2Array, Some(level)),
                );
                run(of.width() >> level, &from, &to);
            }
        };
        halve(
            &mut |side, from, to| {
                let groups = [around(side), around(side), layers];
                run(
                    &smaller,
                    Some([side, 0]),
                    &[(1, to), (5, from)],
                    None,
                    groups,
                );
            },
            &lumps,
        );
        let all = view(&lumps, CubeArray, None);
        let out = view(&hollows, D2Array, Some(0));
        let hollow = pipe("shape::hollow_cs");
        for k in 0..SHAPES {
            let groups = [around(HOLLOW), around(HOLLOW), 6];
            let views = [(2, &all), (4, &out)];
            run(&hollow, Some([HOLLOW, 6 * k]), &views, Some(3), groups);
        }
        halve(
            &mut |side, from, to| {
                let groups = [around(side), around(side), layers];
                run(
                    &shallower,
                    Some([side, 0]),
                    &[(4, to), (5, from)],
                    None,
                    groups,
                );
            },
            &hollows,
        );
        let out = view(&frost, D3, Some(0));
        let grain = pipe("shape::grain_cs");
        run(&grain, Some([BLOCK, 0]), &[(6, &out)], None, [BLOCK / 4; 3]);
        let coarser = pipe("shape::coarser_cs");
        for level in 1..frost.mip_level_count() {
            let (from, to) = (
                view(&frost, D3, Some(level - 1)),
                view(&frost, D3, Some(level)),
            );
            let groups = [(BLOCK >> level).div_ceil(4); 3];
            run(&coarser, None, &[(6, &to), (7, &from)], None, groups);
        }

        let texture = |binding, view_dimension| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lumps of ice"),
            entries: &[
                texture(0, CubeArray),
                texture(1, CubeArray),
                texture(2, D3),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let views = [all, view(&hollows, CubeArray, None), view(&frost, D3, None)];
        let mut entries: Vec<_> = (0..)
            .zip(&views)
            .map(|(binding, view)| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            })
            .collect();
        entries.push(wgpu::BindGroupEntry {
            binding: 3,
            resource: wgpu::BindingResource::Sampler(&sampler),
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lumps of ice"),
            layout: &layout,
            entries: &entries,
        });
        Self {
            layout,
            bind,
            #[cfg(test)]
            lumps,
        }
    }
}

/// Work out how high each lump stands in every direction, and write that and its
/// slope to `out`. Every lump is handed over on its own: with all of them at once
/// Windows took a slow card for hung, and reset it.
fn heights(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pipe: &dyn Fn(&str) -> wgpu::ComputePipeline,
    uniform: &dyn Fn([u32; 3]) -> wgpu::Buffer,
    out: &wgpu::TextureView,
) {
    let two = ["heights of the lumps", "the same, less steep"].map(|label| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: 4 * u64::from(6 * SHAPES * SIDE * SIDE),
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        })
    });
    let [a, b] = two.each_ref().map(|b| b.as_entire_binding());
    let [lump, slump, slope] = ["shape::lump_cs", "shape::slump_cs", "shape::slope_cs"].map(pipe);
    for k in 0..SHAPES {
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut run =
            |pipe: &wgpu::ComputePipeline, far, more: &[(u32, wgpu::BindingResource<'_>)]| {
                let uniform = uniform([SIDE, far, 6 * k]);
                let mut entries = vec![wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                }];
                entries.extend(more.iter().map(|(binding, r)| wgpu::BindGroupEntry {
                    binding: *binding,
                    resource: r.clone(),
                }));
                let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("heights of the lumps"),
                    layout: &pipe.get_bind_group_layout(0),
                    entries: &entries,
                });
                let mut p = encoder.begin_compute_pass(&Default::default());
                p.set_pipeline(pipe);
                p.set_bind_group(0, &bind, &[]);
                p.dispatch_workgroups(SIDE.div_ceil(8), SIDE.div_ceil(8), 6);
            };
        run(&lump, 0, &[(9, a.clone())]);
        // An even number of times, so that the last one writes to the first.
        let ways = [48, 32, 20, 12, 8, 5, 3, 2, 1, 1];
        for (turn, far) in ways.into_iter().enumerate() {
            let (from, to) = if turn % 2 == 0 { (&a, &b) } else { (&b, &a) };
            run(&slump, far, &[(8, from.clone()), (9, to.clone())]);
        }
        let out = wgpu::BindingResource::TextureView(out);
        run(&slope, 0, &[(8, a.clone()), (1, out)]);
        queue.submit([encoder.finish()]);
    }
}
