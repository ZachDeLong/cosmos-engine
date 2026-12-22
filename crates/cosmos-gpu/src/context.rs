//! One wgpu device, owned by us, registered with CubeCL.
//!
//! wgpu owns the instance, adapter, device and queue (plan §2). CubeCL is
//! given clones of those handles, so its compute buffers live on the same
//! device the renderer draws with.

use cubecl::client::Client as CubeClient;
use cubecl_runtime::runtime::Runtime as _;
use cubecl_wgpu::{RuntimeOptions, WgpuDevice, WgpuRuntime, WgpuSetup};
use std::sync::{Arc, OnceLock};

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
    /// Another device on the same card. It refuses to pass 95% of the driver's
    /// memory budget. Kept, because making one holds up a window for a moment.
    second: Arc<OnceLock<Option<WgpuSetup>>>,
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

/// Count memory up to `want` bytes in pieces of 128 MiB. `take` takes up to
/// `most` of it and says whether it could. It is asked for all that is missing,
/// then for half of that, and so on, because giving many small pieces back
/// holds up everyone else who uses the driver.
fn fill(want: u64, most: u64, mut take: impl FnMut(u64) -> bool) -> u64 {
    const PIECE: u64 = 128 << 20;
    let missing = want.div_ceil(PIECE);
    let (mut size, mut free) = (missing, 0);
    while size > 0 && free < missing {
        let now = size.min(missing - free).min((most / PIECE).max(1));
        match take(now * PIECE) {
            true => free += now,
            false => size = now / 2,
        }
    }
    free * PIECE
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
            second: Arc::default(),
        })
    }

    /// A context on another device of the same card, for work that this one's
    /// users should not wait for. CubeCL never lets go of it, so one is enough.
    pub fn aside(&self) -> Option<Self> {
        Self::register(self.second()?.clone()).ok()
    }

    fn second(&self) -> Option<&WgpuSetup> {
        let make = || {
            let info = self.adapter.get_info();
            let mut desc = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
            desc.backends = info.backend.into();
            desc.memory_budget_thresholds.for_resource_creation = Some(95);
            let instance = wgpu::Instance::new(desc);
            let all = cubecl::future::block_on(instance.enumerate_adapters(info.backend.into()));
            let same = |a: &wgpu::Adapter| {
                let i = a.get_info();
                (i.vendor, i.device) == (info.vendor, info.device)
            };
            let adapter = all.into_iter().find(same)?;
            cubecl::future::block_on(open(instance, adapter)).ok()
        };
        self.second.get_or_init(make).as_ref()
    }

    /// Device memory this process can still take, in bytes, counted up to
    /// `want`; `None` if it cannot be found out. Buffers are created on a
    /// separate device that refuses to pass 95% of the driver's budget, so the
    /// device in use never meets an allocation it cannot serve.
    pub fn free_memory(&self, want: u64) -> Option<u64> {
        let device = &self.second()?.device;
        let mut held = Vec::new();
        let most = device.limits().max_buffer_size;
        Some(fill(want, most, |size| {
            let scope = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
            held.push(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("memory probe"),
                size,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            }));
            cubecl::future::block_on(scope.pop()).is_none()
        }))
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

#[cfg(test)]
mod tests {
    use super::fill;

    /// The same answer as taking one piece after another until none is left.
    #[test]
    fn memory_is_counted_in_few_pieces() {
        const PIECE: u64 = 128 << 20;
        for most in [1, 7 * PIECE, 32 * PIECE, u64::MAX] {
            for want in (0..60).map(|k| k * PIECE / 2 + k % 3) {
                for all in 0..40 {
                    let (mut left, mut asked) = (all, 0);
                    let found = fill(want, most, |size| {
                        assert!(size % PIECE == 0 && size <= most.max(PIECE));
                        asked += 1;
                        let fits = size / PIECE <= left;
                        left -= if fits { size / PIECE } else { 0 };
                        fits
                    });
                    assert_eq!(found, want.div_ceil(PIECE).min(all) * PIECE);
                    assert!(most < u64::MAX || asked <= 11, "{asked}");
                }
            }
        }
    }
}
