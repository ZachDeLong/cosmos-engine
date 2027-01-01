//! Added for Cosmos Engine. What and why: third_party/README.md of its repository.
//!
//! What the servers of one wgpu device have in common: the pipelines, and whether the
//! device is lost.
//!
//! A server compiles on its own thread, and everything else it is asked for waits until
//! it is done. With a second server on the same device, that one can compile meanwhile,
//! and the first finds the pipeline here when it needs it.

use crate::compute::PipelineEntry;
use crate::compute::device_poison::PoisonWatch;
use cubecl_server::id::KernelId;
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

/// A pipeline that a server had to wait for.
#[derive(Clone, Debug)]
pub struct PipelineMade {
    /// The kernel and what it is made for.
    pub kernel: String,
    /// The server that waited: 0 for the first of its device, 1 for the next, and so on.
    pub server: usize,
    /// Bytes of the kernel's text for the driver; 0 if another server made it.
    pub size: usize,
    /// From the kernel's code to a shader module.
    pub lowering: Duration,
    /// What the driver took.
    pub building: Duration,
    /// The rest of what another server still had to do.
    pub waiting: Duration,
    pub at: Instant,
}

#[derive(Debug)]
enum Slot {
    /// A server is at it.
    Making,
    Made(PipelineEntry),
}

/// See the module.
#[derive(Debug)]
pub(crate) struct Shared {
    /// See [`name`]. Nobody else gets this name while the device is held here.
    name: Option<String>,
    _device: wgpu::Device,
    pub poison: PoisonWatch,
    slots: Mutex<HashMap<KernelId, Slot>>,
    changed: Condvar,
    made: Mutex<Vec<PipelineMade>>,
    servers: Mutex<usize>,
}

/// What the driver calls a device. wgpu's own comparison will not do: it goes by a number
/// that starts again in every instance, so two devices can have the same.
/// `None`: not on Vulkan, and then nothing is shared.
fn name(device: &wgpu::Device) -> Option<String> {
    #[cfg(any(windows, target_os = "linux"))]
    {
        // SAFETY: the handle is only looked at.
        let device = unsafe { device.as_hal::<wgpu::hal::api::Vulkan>() }?;
        Some(format!("{:?}", device.raw_device().handle()))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = device;
        None
    }
}

static ALL: Mutex<Vec<Weak<Shared>>> = Mutex::new(Vec::new());

fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn find(all: &[Weak<Shared>], name: Option<String>) -> Option<Arc<Shared>> {
    let name = Some(name?);
    all.iter().filter_map(Weak::upgrade).find(|s| s.name == name)
}

/// Every pipeline that a server on `device` has waited for so far, in order.
pub fn pipelines_made(device: &wgpu::Device) -> Vec<PipelineMade> {
    let found = find(&hold(&ALL), name(device));
    found.map_or_else(Vec::new, |s| hold(&s.made).clone())
}

/// What [`Shared::claim`] gives.
pub(crate) enum Claim<'a> {
    Ready(PipelineEntry),
    /// Whoever asked has to make it. If it is dropped without, the next one may.
    Mine(Making<'a>),
}

pub(crate) struct Making<'a> {
    of: &'a Shared,
    id: KernelId,
    done: bool,
}

impl Making<'_> {
    pub fn done(mut self, entry: PipelineEntry) {
        hold(&self.of.slots).insert(self.id.clone(), Slot::Made(entry));
        self.done = true;
        self.of.changed.notify_all();
    }
}

impl Drop for Making<'_> {
    fn drop(&mut self) {
        if !self.done {
            hold(&self.of.slots).remove(&self.id);
            self.of.changed.notify_all();
        }
    }
}

impl Shared {
    /// What the servers of `device` share, and the number of the one that asks.
    pub fn of(device: &wgpu::Device) -> (Arc<Self>, usize) {
        let mut all = hold(&ALL);
        all.retain(|s| s.strong_count() > 0);
        let name = name(device);
        let shared = find(&all, name.clone()).unwrap_or_else(|| {
            let new = Arc::new(Self {
                name,
                _device: device.clone(),
                // The device has room for one listener only.
                poison: PoisonWatch::watch(device),
                slots: Mutex::default(),
                changed: Condvar::new(),
                made: Mutex::default(),
                servers: Mutex::new(0),
            });
            all.push(Arc::downgrade(&new));
            new
        });
        let mut servers = hold(&shared.servers);
        *servers += 1;
        let number = *servers - 1;
        drop(servers);
        (shared, number)
    }

    /// The pipeline of `id`, or the task to make it. Waits if another server is at it.
    pub fn claim(&self, id: &KernelId, server: usize) -> Claim<'_> {
        let mut slots = hold(&self.slots);
        let mut since = None;
        loop {
            match slots.get(id) {
                Some(Slot::Made(entry)) => {
                    let entry = entry.clone();
                    drop(slots);
                    if let Some(since) = since {
                        let none = Duration::ZERO;
                        self.note(id, server, 0, [none, none, Instant::elapsed(&since)]);
                    }
                    return Claim::Ready(entry);
                }
                Some(Slot::Making) => {
                    since.get_or_insert_with(Instant::now);
                    slots = self
                        .changed
                        .wait(slots)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                None => {
                    slots.insert(id.clone(), Slot::Making);
                    return Claim::Mine(Making {
                        of: self,
                        id: id.clone(),
                        done: false,
                    });
                }
            }
        }
    }

    pub fn note(&self, id: &KernelId, server: usize, size: usize, took: [Duration; 3]) {
        let [lowering, building, waiting] = took;
        hold(&self.made).push(PipelineMade {
            kernel: format!("{id:?}"),
            server,
            size,
            lowering,
            building,
            waiting,
            at: Instant::now(),
        });
    }
}
