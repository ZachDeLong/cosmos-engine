//! What glows by its own heat spreads a little over the picture, as in a lens or an eye. Only
//! while there is such a thing in it: a world that breaks, or a burnt one. The shader is
//! `shaders/cosmos-planet/src/glare.rs`.

use super::HDR_FORMAT;
use super::planet_draw::PLANET_SPV;

/// The last copy is about so many pixels high.
const LEAST: u32 = 14;

pub struct Glare {
    layout: wgpu::BindGroupLayout,
    smooth: wgpu::Sampler,
    first: wgpu::RenderPipeline,
    less: wgpu::RenderPipeline,
    more: wgpu::RenderPipeline,
    last: wgpu::RenderPipeline,
    copies: Option<Copies>,
}

struct Copies {
    size: (u32, u32),
    /// Each of them, and itself to read.
    all: Vec<(wgpu::TextureView, wgpu::BindGroup)>,
}

fn pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    clear: bool,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("glare"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: match clear {
                    true => wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    false => wgpu::LoadOp::Load,
                },
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    })
}

impl Glare {
    pub fn new(device: &wgpu::Device) -> Self {
        let module = cosmos_gpu::render::rust_shader(device, "glare (rust-gpu)", PLANET_SPV);
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glare"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let own = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("glare"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipe = |fs, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("glare"),
                layout: Some(&own),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("glare::all_vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: HDR_FORMAT,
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
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        Self {
            first: pipe("glare::first_fs", None),
            less: pipe("glare::less_fs", None),
            more: pipe("glare::more_fs", over),
            last: pipe("glare::last_fs", over),
            smooth: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            layout,
            copies: None,
        }
    }

    fn group(&self, device: &wgpu::Device, view: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glare"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.smooth),
                },
            ],
        })
    }

    /// Lets the hot light of `hdr` spread in it.
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        hdr: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        if self.copies.as_ref().is_none_or(|c| c.size != size) {
            let mut all = vec![];
            let (mut w, mut h) = size;
            while h / 2 >= LEAST && w / 2 >= 1 {
                (w, h) = (w / 2, h / 2);
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("glare"),
                    size: wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: HDR_FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                let view = texture.create_view(&Default::default());
                let group = self.group(device, &view);
                all.push((view, group));
            }
            self.copies = Some(Copies { size, all });
        }
        let from = self.group(device, hdr);
        let all = &self.copies.as_ref().expect("made above").all;
        let mut one = |view, clear, pipe: &wgpu::RenderPipeline, group: &wgpu::BindGroup| {
            let mut pass = pass(encoder, view, clear);
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        };
        let Some(half) = all.first() else { return };
        one(&half.0, true, &self.first, &from);
        for pair in all.windows(2) {
            one(&pair[1].0, true, &self.less, &pair[0].1);
        }
        for pair in all.windows(2).rev() {
            one(&pair[0].0, false, &self.more, &pair[1].1);
        }
        one(hdr, false, &self.last, &half.1);
    }
}
