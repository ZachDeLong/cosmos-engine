//! The graphics card.

/// The compiled shaders of `shaders/cosmos-gas`.
pub const GAS_SPV: &[u8] = include_bytes!("../shaders/cosmos_gas.spv");

#[derive(Clone)]
pub struct Card {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// Waits for something that is ready at once, or soon.
pub fn wait_for<T>(it: impl Future<Output = T>) -> T {
    let mut it = std::pin::pin!(it);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        match it.as_mut().poll(&mut cx) {
            std::task::Poll::Ready(t) => return t,
            std::task::Poll::Pending => std::thread::yield_now(),
        }
    }
}

impl Card {
    pub fn instance() -> wgpu::Instance {
        let mut own = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
        own.backends = wgpu::Backends::VULKAN;
        // Before every indirect call wgpu would run a kernel that checks its counts. They
        // come from our own kernels, and there are hundreds for each picture.
        own.flags
            .remove(wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL);
        wgpu::Instance::new(own)
    }

    /// Whether it is built into the processor, or no card at all: some twenty times slower.
    pub fn is_built_in(&self) -> bool {
        self.adapter.get_info().device_type != wgpu::DeviceType::DiscreteGpu
    }

    /// Whether one call may have more than 65,535 groups along x. wgpu only tells the least of
    /// the three ways; the drivers of NVIDIA and AMD take 2^31 and more along x.
    pub fn takes_many_groups(&self) -> bool {
        matches!(self.adapter.get_info().vendor, 0x10de | 0x1002)
    }

    /// Without a window.
    pub fn new() -> Result<Self, String> {
        Self::open(Self::instance(), None)
    }

    pub fn open(
        instance: wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Self, String> {
        let adapter =
            wait_for(
                instance.request_adapter(&wgpu::RequestAdapterOptions {
                    // WGPU_POWER_PREF=low takes the graphics built into the processor.
                    power_preference: wgpu::PowerPreference::from_env()
                        .unwrap_or(wgpu::PowerPreference::HighPerformance),
                    force_fallback_adapter: false,
                    compatible_surface: surface,
                    apply_limit_buckets: false,
                }),
            )
            .map_err(|e| e.to_string())?;
        let wish = wgpu::Features::TIMESTAMP_QUERY
            | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS
            | wgpu::Features::FLOAT32_BLENDABLE;
        let (device, queue) = wait_for(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("cosmos-gas"),
            required_features: adapter.features() & wish,
            required_limits: adapter.limits(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
        }))
        .map_err(|e| e.to_string())?;
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
        })
    }

    /// The shaders, without a check of every index by wgpu.
    #[allow(unsafe_code)]
    pub fn shaders(&self) -> wgpu::ShaderModule {
        let own = wgpu::ShaderModuleDescriptor {
            label: Some("gas"),
            source: wgpu::util::make_spirv(GAS_SPV),
        };
        // SAFETY: every index in the kernels is below a count that the buffers were
        // made for, and every loop ends (`shaders/cosmos-gas`).
        unsafe {
            self.device
                .create_shader_module_trusted(own, wgpu::ShaderRuntimeChecks::unchecked())
        }
    }

    pub fn wait(&self) {
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }

    /// What is in some buffers now, for tests and measurements.
    pub fn read(&self, buffers: &[&wgpu::Buffer]) -> Vec<Vec<u8>> {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let copies: Vec<_> = buffers
            .iter()
            .map(|b| {
                let to = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("read"),
                    size: b.size(),
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                encoder.copy_buffer_to_buffer(b, 0, &to, 0, b.size());
                to
            })
            .collect();
        self.queue.submit([encoder.finish()]);
        for c in &copies {
            c.map_async(wgpu::MapMode::Read, .., |r| r.expect("the card gives it"));
        }
        self.wait();
        copies
            .iter()
            .map(|c| c.get_mapped_range(..).expect("it is there").to_vec())
            .collect()
    }
}
