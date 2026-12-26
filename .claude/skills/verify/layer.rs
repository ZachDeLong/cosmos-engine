//! A Vulkan layer that notes when each picture of a program is shown, so that any build can be
//! timed without a change to it. `verify.py` compiles it and hands it to the game:
//!
//! - `VERIFY_LOG`: the file for the notes, 16 bytes each: the time (performance counter, ns),
//!   what happened (`SHOWN`, ...) and a number that goes with it.
//! - `VERIFY_UNCAPPED=1`: do not wait for the monitor.
//!
//! `verify.py` also sends the window clicks while the real pointer is elsewhere. Windows would
//! say at once that the pointer has left, and buttons would not hear the click. So the program
//! is kept from asking Windows for that ([`never_leaves`]).
//!
//! To test the check itself, on any build:
//!
//! - `VERIFY_SLOW_MS=X`: each picture takes X ms longer.
//! - `VERIFY_LOSE_AT=N`: the graphics card is lost at the N-th picture.
#![allow(non_snake_case, clippy::missing_safety_doc)]

use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_void};
use std::fs::File;
use std::io::Write;
use std::mem::transmute;
use std::ptr::null;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock, RwLock};

const SHOWN: u32 = 1;
/// The number is the Vulkan error.
const FAILED: u32 = 2;
/// The number is the presentation mode in use.
const SWAPCHAIN: u32 = 3;
/// The number is the maker of the graphics card.
const CARD: u32 = 4;

const DEVICE_LOST: i32 = -4;
const IMMEDIATE: u32 = 0;
const FIFO: u32 = 2;
const FIFO_RELAXED: u32 = 3;

type Handle = *mut c_void;
type Raw = Option<unsafe extern "system" fn()>;
type GetProc = unsafe extern "system" fn(Handle, *const c_char) -> Raw;

#[repr(C)]
pub struct Negotiate {
    s_type: u32,
    next: *const c_void,
    version: u32,
    instance_proc: Option<GetProc>,
    device_proc: Option<GetProc>,
    physical_proc: Option<GetProc>,
}

/// The start of every structure that Vulkan chains.
#[repr(C)]
struct Chained {
    s_type: u32,
    next: *const Chained,
}

/// What the loader adds to `vkCreateInstance` and `vkCreateDevice`.
#[repr(C)]
struct LoaderInfo {
    s_type: u32,
    next: *const Chained,
    function: u32,
    link: *mut Link,
}

#[repr(C)]
struct Link {
    next: *mut Link,
    instance_proc: GetProc,
    /// Of a device in `vkCreateDevice`, of a physical one in `vkCreateInstance`.
    other_proc: Option<GetProc>,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SwapchainInfo {
    s_type: u32,
    next: *const c_void,
    flags: u32,
    surface: u64,
    images: u32,
    format: u32,
    color_space: u32,
    extent: [u32; 2],
    layers: u32,
    usage: u32,
    sharing: u32,
    families: u32,
    family_list: *const u32,
    transform: u32,
    alpha: u32,
    present_mode: u32,
    clipped: u32,
    old: u64,
}

type Create = unsafe extern "system" fn(Handle, *const c_void, *const c_void, *mut Handle) -> i32;
type CreateInstance = unsafe extern "system" fn(*const c_void, *const c_void, *mut Handle) -> i32;
type CreateSwapchain =
    unsafe extern "system" fn(Handle, *const SwapchainInfo, *const c_void, *mut u64) -> i32;
type Present = unsafe extern "system" fn(Handle, *const c_void) -> i32;
type Submit = unsafe extern "system" fn(Handle, u32, *const c_void, u64) -> i32;
type Properties = unsafe extern "system" fn(Handle, *mut u32);

/// The next layer's functions and whom to ask for them, by the table that a handle points to:
/// an instance and its cards have the same one, and so have a device and its queues.
type Known = LazyLock<RwLock<HashMap<usize, (GetProc, usize)>>>;
static INSTANCES: Known = LazyLock::new(Default::default);
static DEVICES: Known = LazyLock::new(Default::default);
static SHOWS: AtomicU64 = AtomicU64::new(0);

unsafe fn key(handle: Handle) -> usize {
    unsafe { *(handle as *const usize) }
}

/// The next layer's function `name`.
unsafe fn next<F: Copy>(of: &Known, handle: Handle, name: &CStr) -> F {
    let (get, whom) = of.read().unwrap()[&unsafe { key(handle) }];
    let found = unsafe { get(whom as Handle, name.as_ptr()) }.expect("a function of Vulkan");
    assert_eq!(size_of::<F>(), size_of_val(&found));
    unsafe { std::mem::transmute_copy(&found) }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryPerformanceCounter(count: *mut i64) -> i32;
    fn QueryPerformanceFrequency(count: *mut i64) -> i32;
    fn GetModuleHandleA(name: *const c_char) -> Handle;
    fn GetProcAddress(module: Handle, name: *const c_char) -> *mut u8;
    fn VirtualProtect(at: *mut u8, bytes: usize, access: u32, before: *mut u32) -> i32;
}

/// `TrackMouseEvent` does nothing in this process from now on, and says that all is well.
fn never_leaves() {
    // mov eax, 1; ret
    const FINE: [u8; 6] = [0xB8, 1, 0, 0, 0, 0xC3];
    unsafe {
        let user = GetModuleHandleA(c"user32.dll".as_ptr());
        let track = GetProcAddress(user, c"TrackMouseEvent".as_ptr());
        let mut before = 0;
        if !track.is_null() && VirtualProtect(track, FINE.len(), 0x40, &mut before) != 0 {
            track.copy_from_nonoverlapping(FINE.as_ptr(), FINE.len());
            VirtualProtect(track, FINE.len(), before, &mut before);
        }
    }
}

/// The same clock as Python's `time.perf_counter_ns`.
fn now() -> u64 {
    static PER_SECOND: LazyLock<i64> = LazyLock::new(|| {
        let mut n = 0;
        unsafe { QueryPerformanceFrequency(&mut n) };
        n
    });
    let mut n = 0;
    unsafe { QueryPerformanceCounter(&mut n) };
    (n as u128 * 1_000_000_000 / *PER_SECOND as u128) as u64
}

fn note(what: u32, number: i32) {
    static LOG: LazyLock<Option<Mutex<File>>> = LazyLock::new(|| {
        let path = std::env::var_os("VERIFY_LOG")?;
        Some(Mutex::new(File::create(path).ok()?))
    });
    if let Some(log) = &*LOG {
        let mut line = [0; 16];
        line[..8].copy_from_slice(&now().to_le_bytes());
        line[8..12].copy_from_slice(&what.to_le_bytes());
        line[12..].copy_from_slice(&number.to_le_bytes());
        let _ = log.lock().unwrap().write_all(&line);
    }
}

fn setting(name: &str) -> Option<f64> {
    std::env::var(name).ok()?.parse().ok()
}

/// The loader's link to the next layer, moved on for the one after it.
unsafe fn link(info: *const c_void, s_type: u32) -> Option<(GetProc, Option<GetProc>)> {
    let mut at = unsafe { (*(info as *const Chained)).next };
    while !at.is_null() {
        let one = at as *mut LoaderInfo;
        unsafe {
            if (*one).s_type == s_type && (*one).function == 0 {
                let link = (*one).link;
                (*one).link = (*link).next;
                return Some(((*link).instance_proc, (*link).other_proc));
            }
            at = (*at).next;
        }
    }
    None
}

unsafe extern "system" fn create_instance(
    info: *const c_void,
    alloc: *const c_void,
    out: *mut Handle,
) -> i32 {
    unsafe {
        let Some((get, _)) = link(info, 47) else {
            return -3;
        };
        if std::env::var_os("VERIFY_LOG").is_some() {
            never_leaves();
        }
        let create = get(std::ptr::null_mut(), c"vkCreateInstance".as_ptr());
        let create: CreateInstance = transmute(create);
        let result = create(info, alloc, out);
        if result == 0 {
            INSTANCES.write().unwrap().insert(key(*out), (get, *out as usize));
        }
        result
    }
}

unsafe extern "system" fn create_device(
    card: Handle,
    info: *const c_void,
    alloc: *const c_void,
    out: *mut Handle,
) -> i32 {
    unsafe {
        let Some((_, Some(get))) = link(info, 48) else {
            return -3;
        };
        let create: Create = next(&INSTANCES, card, c"vkCreateDevice");
        let result = create(card, info, alloc, out);
        if result == 0 {
            DEVICES.write().unwrap().insert(key(*out), (get, *out as usize));
            let ask: Properties = next(&INSTANCES, card, c"vkGetPhysicalDeviceProperties");
            // Version, driver, maker, ... The structure has 824 bytes.
            let mut about = [0u32; 512];
            ask(card, about.as_mut_ptr());
            note(CARD, about[2] as i32);
        }
        result
    }
}

unsafe extern "system" fn create_swapchain(
    device: Handle,
    info: *const SwapchainInfo,
    alloc: *const c_void,
    out: *mut u64,
) -> i32 {
    unsafe {
        let mut info = *info;
        if setting("VERIFY_UNCAPPED") == Some(1.0)
            && matches!(info.present_mode, FIFO | FIFO_RELAXED)
        {
            info.present_mode = IMMEDIATE;
        }
        note(SWAPCHAIN, info.present_mode as i32);
        let create: CreateSwapchain = next(&DEVICES, device, c"vkCreateSwapchainKHR");
        create(device, &info, alloc, out)
    }
}

unsafe extern "system" fn present(queue: Handle, info: *const c_void) -> i32 {
    static SLOW: LazyLock<Option<f64>> = LazyLock::new(|| setting("VERIFY_SLOW_MS"));
    static LOSE: LazyLock<Option<f64>> = LazyLock::new(|| setting("VERIFY_LOSE_AT"));
    static PRESENT: OnceLock<Present> = OnceLock::new();
    if let Some(ms) = *SLOW {
        let until = now() + (ms * 1e6) as u64;
        while now() < until {
            std::hint::spin_loop();
        }
    }
    let shows = SHOWS.fetch_add(1, Ordering::Relaxed) + 1;
    let lost = LOSE.is_some_and(|n| shows as f64 >= n);
    let show = PRESENT.get_or_init(|| unsafe { next(&DEVICES, queue, c"vkQueuePresentKHR") });
    let result = if lost { DEVICE_LOST } else { unsafe { show(queue, info) } };
    match result {
        0.. => note(SHOWN, result),
        _ => note(FAILED, result),
    }
    result
}

unsafe extern "system" fn submit(
    queue: Handle,
    count: u32,
    what: *const c_void,
    fence: u64,
) -> i32 {
    static SUBMIT: OnceLock<Submit> = OnceLock::new();
    let go = SUBMIT.get_or_init(|| unsafe { next(&DEVICES, queue, c"vkQueueSubmit") });
    let result = unsafe { go(queue, count, what, fence) };
    if result < 0 {
        note(FAILED, result);
    }
    result
}

/// The functions of this layer.
unsafe fn own(name: *const c_char) -> Raw {
    let raw: *const c_void = match unsafe { CStr::from_ptr(name) }.to_bytes() {
        b"vkGetInstanceProcAddr" => instance_proc as *const c_void,
        b"vkGetDeviceProcAddr" => device_proc as *const c_void,
        b"vkCreateInstance" => create_instance as *const c_void,
        b"vkCreateDevice" => create_device as *const c_void,
        b"vkCreateSwapchainKHR" => create_swapchain as *const c_void,
        b"vkQueuePresentKHR" => present as *const c_void,
        b"vkQueueSubmit" => submit as *const c_void,
        _ => null(),
    };
    unsafe { transmute(raw) }
}

unsafe extern "system" fn instance_proc(instance: Handle, name: *const c_char) -> Raw {
    unsafe {
        own(name).or_else(|| {
            let known = INSTANCES.read().unwrap();
            let (get, _) = *known.get(&key((!instance.is_null()).then_some(instance)?))?;
            drop(known);
            get(instance, name)
        })
    }
}

unsafe extern "system" fn device_proc(device: Handle, name: *const c_char) -> Raw {
    unsafe {
        own(name).or_else(|| {
            let (get, _) = *DEVICES.read().unwrap().get(&key(device))?;
            get(device, name)
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn vkNegotiateLoaderLayerInterfaceVersion(with: *mut Negotiate) -> i32 {
    unsafe {
        (*with).version = (*with).version.min(2);
        (*with).instance_proc = Some(instance_proc);
        (*with).device_proc = Some(device_proc);
        (*with).physical_proc = None;
    }
    0
}
