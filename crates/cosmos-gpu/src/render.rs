//! Point renderer that draws straight from a CubeCL compute allocation.
//!
//! The shaders are authored in Rust (`shaders/cosmos-draw`) and compiled to
//! SPIR-V by Rust-GPU; the committed `.spv` is loaded through naga. The vertex
//! stage binds the compute allocation as a read-only storage buffer at the
//! sub-allocation offset CubeCL reports, so no bytes are copied or repacked.

use crate::context::GpuContext;
use crate::kernels::Vec4Buffer;
use cubecl_runtime::storage::ManagedResource;
use cubecl_wgpu::{AutoCompiler, WgpuResource, WgpuServer};

/// SPIR-V produced by `cargo gpu build` from `shaders/cosmos-draw`.
pub const DRAW_SPV: &[u8] = include_bytes!("../shaders/cosmos_draw.spv");

/// A module of shaders that Rust-GPU has built from `shaders/`.
///
/// wgpu adds a counter to every loop of a shader, in case one never ends. In shaders
/// that go through many short loops for each pixel that costs up to a tenth of their
/// time (research/notes/fast-draw.md), and ours count for themselves: every loop in
/// `shaders/` must have a counter with an end. All other checks stay.
pub fn rust_shader(device: &wgpu::Device, label: &str, spv: &[u8]) -> wgpu::ShaderModule {
    let checks = wgpu::ShaderRuntimeChecks {
        force_loop_bounding: std::env::var_os("COSMOS_BOUND_LOOPS").is_some(),
        ..wgpu::ShaderRuntimeChecks::checked()
    };
    let shader = wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::util::make_spirv(spv),
    };
    // SAFETY: the shaders are our own, and each of their loops ends. Reading and writing
    // stay checked.
    #[allow(unsafe_code)]
    unsafe {
        device.create_shader_module_trusted(shader, checks)
    }
}

pub const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub struct PointRenderer {
    pub pipeline: wgpu::RenderPipeline,
    pub layout: wgpu::BindGroupLayout,
}

/// The wgpu buffer behind a CubeCL handle, with its offset and size.
pub struct SharedAllocation {
    managed: ManagedResource<WgpuResource>,
}

impl SharedAllocation {
    /// Ask CubeCL for the storage resource behind `buf`. Pending compute on
    /// that buffer is submitted to the shared queue first, so a later
    /// submission on the same queue observes it.
    pub fn of(ctx: &GpuContext, buf: &Vec4Buffer) -> Self {
        Self::of_handle(ctx, &buf.handle)
    }

    /// Same, for any CubeCL handle (e.g. the ring simulation's outputs).
    pub fn of_handle(ctx: &GpuContext, handle: &cubecl::server::Handle) -> Self {
        ctx.client.flush().expect("flush compute");
        let managed = ctx
            .client
            .get_resource::<WgpuServer<AutoCompiler>>(handle.clone())
            .expect("CubeCL resource");
        Self { managed }
    }

    /// Binding over the first `bytes` of the allocation, at its offset.
    pub fn binding(&self, bytes: u64) -> wgpu::BufferBinding<'_> {
        assert!(bytes <= self.size());
        wgpu::BufferBinding {
            buffer: self.buffer(),
            offset: self.offset(),
            size: wgpu::BufferSize::new(bytes),
        }
    }

    pub fn resource(&self) -> &WgpuResource {
        self.managed.resource()
    }

    pub fn buffer(&self) -> &wgpu::Buffer {
        &self.resource().buffer
    }

    pub fn offset(&self) -> u64 {
        self.resource().offset
    }

    pub fn size(&self) -> u64 {
        self.resource().size
    }
}

impl PointRenderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cosmos-draw (rust-gpu)"),
            source: wgpu::util::make_spirv(DRAW_SPV),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("positions"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("points"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("points"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("point_vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("point_fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: TARGET_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::PointList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline, layout }
    }

    /// Bind group over exactly the allocation's bytes, at its offset.
    pub fn bind(
        &self,
        device: &wgpu::Device,
        alloc: &SharedAllocation,
        n: usize,
    ) -> wgpu::BindGroup {
        let bytes = (n * 16) as u64;
        assert!(bytes <= alloc.size(), "allocation smaller than {n} vec4");
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("positions"),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: alloc.buffer(),
                    offset: alloc.offset(),
                    size: wgpu::BufferSize::new(bytes),
                }),
            }],
        })
    }

    /// Encode a clear plus one draw of `n` points into `view`.
    pub fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        bind_group: &wgpu::BindGroup,
        n: usize,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("points"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, bind_group, &[]);
        pass.draw(0..n as u32, 0..1);
    }
}

/// Render `n` points from `buf` into an offscreen RGBA8 target and read the
/// image back (validation only). Returns row-major RGBA bytes, top row first.
pub fn render_offscreen(
    ctx: &GpuContext,
    renderer: &PointRenderer,
    buf: &Vec4Buffer,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let alloc = SharedAllocation::of(ctx, buf);
    let bind_group = renderer.bind(&ctx.device, &alloc, buf.n);
    let texture = ctx.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("offscreen"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TARGET_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = ctx.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("image readback"),
        size: (row * height) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = ctx.device.create_command_encoder(&Default::default());
    renderer.encode(&mut enc, &view, &bind_group, buf.n);
    enc.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    ctx.queue.submit([enc.finish()]);
    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("map image"));
    ctx.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let data = slice.get_mapped_range().expect("mapped range");
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        let s = (y * row) as usize;
        out.extend_from_slice(&data[s..s + (width * 4) as usize]);
    }
    drop(data);
    readback.unmap();
    drop(alloc);
    out
}
