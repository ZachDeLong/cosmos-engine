//! One wgpu device, owned by us, registered with CubeCL.
//!
//! wgpu owns the instance, adapter, device and queue (plan §2). CubeCL is
//! given clones of those handles, so its compute buffers live on the same
//! device the renderer draws with.

use cubecl::client::Client as CubeClient;
use cubecl_runtime::runtime::Runtime as _;
use cubecl_wgpu::{RuntimeOptions, WgpuDevice, WgpuRuntime, WgpuSetup};

pub type Client = CubeClient;

/// A clone is the same device.
#[derive(Clone)]
pub struct GpuContext {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub cube_device: WgpuDevice,
    pub client: Client,
}

#[derive(Debug)]
pub enum GpuInitError {
    NoAdapter(String),
    RequestDevice(String),
    CubeCl(String),
}

impl std::fmt::Display for GpuInitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

/// Adapter features minus anything marked experimental (those require an
/// unsafe opt-in we do not take).
fn safe_features(adapter: &wgpu::Adapter) -> wgpu::Features {
    let mut f = adapter
        .features()
        .difference(wgpu::Features::MAPPABLE_PRIMARY_BUFFERS);
    for (name, flag) in wgpu::Features::all().iter_names() {
        if name.starts_with("EXPERIMENTAL") {
            f.remove(flag);
        }
    }
    f
}

impl GpuContext {
    /// Headless context on the high-performance adapter. Prefers Vulkan, the
    /// backend Phase 0B is validated on.
    pub fn new() -> Result<Self, GpuInitError> {
        cubecl::future::block_on(Self::new_async(wgpu::Backends::VULKAN))
    }

    pub async fn new_async(backends: wgpu::Backends) -> Result<Self, GpuInitError> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
        desc.backends = backends;
        let instance = wgpu::Instance::new(desc);
        Self::from_instance(instance, None).await
    }

    /// Context on an existing instance. With `surface`, the adapter must be
    /// able to present to it (windowed viewer); compute and drawing still
    /// share the one device.
    pub async fn from_instance(
        instance: wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Self, GpuInitError> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: surface,
                apply_limit_buckets: false,
            })
            .await
            .map_err(|e| GpuInitError::NoAdapter(e.to_string()))?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("cosmos-device"),
                required_features: safe_features(&adapter),
                required_limits: adapter.limits(),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                trace: wgpu::Trace::Off,
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
            })
            .await
            .map_err(|e| GpuInitError::RequestDevice(e.to_string()))?;

        let backend = adapter.get_info().backend;
        let setup = WgpuSetup {
            instance: instance.clone(),
            adapter: adapter.clone(),
            device: device.clone(),
            queue: queue.clone(),
            backend,
        };
        let cube_device = cubecl_wgpu::try_init_device(setup, RuntimeOptions::default())
            .map_err(|e| GpuInitError::CubeCl(format!("{e:?}")))?;
        let client = <WgpuRuntime>::client(&cube_device);
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            cube_device,
            client,
        })
    }

    /// Device memory this process can still take, in bytes, counted up to
    /// `want`; `None` if it cannot be found out. Buffers are created on a
    /// separate device that refuses to pass 95% of the driver's budget, so the
    /// device in use never meets an allocation it cannot serve.
    pub fn free_memory(&self, want: u64) -> Option<u64> {
        const PIECE: u64 = 128 << 20;
        let info = self.adapter.get_info();
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
        desc.backends = info.backend.into();
        desc.memory_budget_thresholds.for_resource_creation = Some(95);
        let instance = wgpu::Instance::new(desc);
        let adapters = cubecl::future::block_on(instance.enumerate_adapters(info.backend.into()));
        let same = |a: &wgpu::Adapter| {
            let i = a.get_info();
            (i.vendor, i.device) == (info.vendor, info.device)
        };
        let adapter = adapters.into_iter().find(same)?;
        let request = adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: adapter.limits(),
            ..Default::default()
        });
        let (device, _queue) = cubecl::future::block_on(request).ok()?;
        let mut held = Vec::new();
        let mut free = 0;
        while free < want {
            let scope = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("memory probe"),
                size: PIECE,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            });
            if cubecl::future::block_on(scope.pop()).is_some() {
                break;
            }
            held.push(buffer);
            free += PIECE;
        }
        Some(free)
    }

    /// Whether kernels may use native f64 (`SHADER_F64`).
    pub fn has_f64(&self) -> bool {
        self.adapter.features().contains(wgpu::Features::SHADER_F64)
    }

    pub fn adapter_summary(&self) -> String {
        let i = self.adapter.get_info();
        format!(
            "{} ({:?}, driver {} {})",
            i.name, i.backend, i.driver, i.driver_info
        )
    }
}
