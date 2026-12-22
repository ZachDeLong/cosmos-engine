//! One wgpu device, owned by us, registered with CubeCL.
//!
//! wgpu owns the instance, adapter, device and queue (plan §2). CubeCL is
//! given clones of those handles, so its compute buffers live on the same
//! device the renderer draws with.

use ash::vk;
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

/// A device with all of its features and limits.
async fn open(instance: wgpu::Instance, adapter: wgpu::Adapter) -> Result<WgpuSetup, GpuInitError> {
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
    Ok(WgpuSetup {
        instance,
        adapter,
        device,
        queue,
        backend,
    })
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
        Self::register(open(instance, adapter).await?)
    }

    /// Hand a device to CubeCL.
    fn register(setup: WgpuSetup) -> Result<Self, GpuInitError> {
        let cube_device = cubecl_wgpu::try_init_device(setup.clone(), RuntimeOptions::default())
            .map_err(|e| GpuInitError::CubeCl(format!("{e:?}")))?;
        let client = <WgpuRuntime>::client(&cube_device);
        Ok(Self {
            instance: setup.instance,
            adapter: setup.adapter,
            device: setup.device,
            queue: setup.queue,
            cube_device,
            client,
        })
    }

    /// A context on another device of the same card, for work that nobody who
    /// uses this one should wait for. CubeCL never lets go of it, so one is
    /// enough.
    pub fn aside(&self) -> Option<Self> {
        let device = open(self.instance.clone(), self.adapter.clone());
        Self::register(cubecl::future::block_on(device).ok()?).ok()
    }

    /// Device memory this process can still take, in bytes, counted up to
    /// `want`; `None` if the driver does not say. It stops at 95% of the budget
    /// that the driver gives this process, so the device never meets an
    /// allocation it cannot serve.
    pub fn free_memory(&self, want: u64) -> Option<u64> {
        // SAFETY: the driver is only asked, and nothing of wgpu's is changed or
        // kept. The question is one that this driver knows.
        #[allow(unsafe_code)]
        let (heaps, budget) = unsafe {
            let adapter = self.adapter.as_hal::<wgpu::hal::api::Vulkan>()?;
            let instance = adapter.shared_instance();
            let known = adapter.physical_device_capabilities();
            if instance.instance_api_version() < vk::API_VERSION_1_1
                || !known.supports_extension(ash::ext::memory_budget::NAME)
            {
                return None;
            }
            let mut budget = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
            let mut all = vk::PhysicalDeviceMemoryProperties2::default().push_next(&mut budget);
            let card = adapter.raw_physical_device();
            let raw = instance.raw_instance();
            raw.get_physical_device_memory_properties2(card, &mut all);
            (all.memory_properties, budget)
        };
        let own = |k: &usize| heaps.memory_heaps[*k].flags & vk::MemoryHeapFlags::DEVICE_LOCAL;
        let k = (0..heaps.memory_heap_count as usize)
            .filter(|k| !own(k).is_empty())
            .max_by_key(|&k| heaps.memory_heaps[k].size)?;
        let most = budget.heap_budget[k] / 100 * 95;
        Some(most.saturating_sub(budget.heap_usage[k]).min(want))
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
