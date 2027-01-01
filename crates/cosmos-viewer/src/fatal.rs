//! Errors the viewer cannot start or continue with.
//!
//! They go to standard error. The packaged program (feature `package`) has no
//! console, so there they are also shown in a message box.

const NO_GPU: &str = "Cosmos Engine could not start on this computer's graphics hardware.\n\n\
    It needs a graphics card with a Vulkan driver. Installing the newest driver from \
    NVIDIA, AMD or Intel is the usual fix. It does not run in a virtual machine or over \
    a remote desktop without one.";

const LOST: &str = "The graphics card stopped answering, so Cosmos Engine has to close. \
    A run that was not saved is lost.\n\n\
    Usually the card had more to do than it could finish in time. Close other programs \
    that use it, and start again with fewer particles or a lower speed. If it happens \
    again, install the newest driver from NVIDIA, AMD or Intel.";

/// Report `message` and end the process with status 2.
pub fn exit(message: &str) -> ! {
    eprintln!("{message}");
    show(message);
    std::process::exit(2)
}

/// No usable GPU: `detail` is what the driver or wgpu said.
pub fn no_gpu(detail: &str) -> ! {
    exit(&format!("{NO_GPU}\n\nDetails: {detail}"))
}

/// Whether an error means that the graphics card is gone for this program: CubeCL
/// answers every call with these words once wgpu has lost the device.
fn is_lost(said: &str) -> bool {
    said.contains("device is poisoned")
}

/// What CubeCL says if the graphics card is gone. Waits for the card.
fn lost(ctx: &cosmos_gpu::GpuContext) -> Option<String> {
    let said = cubecl::future::block_on(ctx.client.sync()).err()?;
    Some(said.to_string()).filter(|said| is_lost(said))
}

/// End the program if the graphics card is gone.
pub fn if_lost(ctx: &cosmos_gpu::GpuContext) {
    if let Some(detail) = lost(ctx) {
        exit_lost(&detail);
    }
}

/// Several threads may notice at once. The first one says it.
fn exit_lost(detail: &str) {
    static SAID: std::sync::Once = std::sync::Once::new();
    // CubeCL adds that there is no backtrace.
    let detail = detail.split("\nBacktrace:").next().unwrap_or(detail);
    SAID.call_once(|| {
        exit(&format!("{LOST}\n\nDetails: {detail}"));
    });
}

/// Whether the program goes on after a panic on the thread of this name: the window stays
/// with the ring it has and says so, or does without a kernel that is ready in time.
pub fn goes_on(thread: Option<&str>) -> bool {
    [cosmos_gpu::loading::THREAD, crate::kernels::THREAD]
        .iter()
        .any(|name| thread == Some(*name))
}

/// Work beside the pictures whose failure whoever waits for it says itself, and the program goes
/// on. If the card is gone that is said first, as anywhere.
pub const ASTEROIDS: &str = "asteroids";
pub const RING_MAP: &str = "ring map";
pub const TWO_WORLDS: &str = "two worlds";
pub const WHAT_IS_LEFT: &str = "what is left";
pub const WAY_TO_COME: &str = "the way to come";

fn is_told_elsewhere(thread: Option<&str>) -> bool {
    let all = [ASTEROIDS, RING_MAP, TWO_WORLDS, WHAT_IS_LEFT, WAY_TO_COME];
    thread.is_some_and(|name| all.contains(&name))
}

/// Say it plainly if a panic means that the graphics card is gone. In the packaged
/// program, show the first panic of any kind instead of vanishing.
pub fn show_panics() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if goes_on(std::thread::current().name()) {
            return default(info);
        }
        if is_lost(&info.to_string()) {
            exit_lost(&info.to_string());
        }
        default(info);
        if is_told_elsewhere(std::thread::current().name()) {
            return;
        }
        #[cfg(feature = "package")]
        {
            static SHOWN: std::sync::Once = std::sync::Once::new();
            SHOWN.call_once(|| {
                show(&format!(
                    "Cosmos Engine has to close because of an error. \
                     A run that was not saved is lost.\n\nDetails: {info}"
                ));
            });
        }
    }));
}

#[cfg(all(feature = "package", windows))]
#[allow(unsafe_code)]
fn show(message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MessageBoxW,
    };
    // It would come to the front of whoever works beside a test.
    if crate::window_at::asked().is_some() {
        return;
    }
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain([0]).collect() };
    let (text, title) = (wide(message), wide("Cosmos Engine"));
    // On its own thread: a box appears once its thread has no messages left,
    // and the viewer's window never stops asking to be redrawn.
    let shown = std::thread::spawn(move || {
        // SAFETY: both strings are null-terminated and outlive the call; a
        // null owner window is allowed.
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
            )
        }
    });
    let _ = shown.join();
}

#[cfg(not(all(feature = "package", windows)))]
fn show(_message: &str) {}

#[cfg(test)]
mod tests {
    use super::{is_lost, is_told_elsewhere, lost};
    use cubecl::prelude::CubeElement;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    /// Nobody is told that the program has to close if only the pieces of a hit could not be
    /// made. The window's own thread, and one without a name, are another matter.
    #[test]
    fn work_that_may_fail_does_not_end_the_program() {
        assert!(is_told_elsewhere(Some(super::TWO_WORLDS)));
        assert!(is_told_elsewhere(Some(super::WHAT_IS_LEFT)));
        assert!(!is_told_elsewhere(Some("main")) && !is_told_elsewhere(None));
    }

    /// A card that is gone is told from every other error, by what CubeCL says when
    /// it is asked and by the panic of whoever reads from it first.
    #[test]
    fn a_lost_card_is_told_from_other_errors() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let Some(other) = gpu.aside() else { return };
        let numbers = other.client.create_from_slice(f32::as_bytes(&[1.0, 2.0]));
        assert_eq!(lost(&other), None);
        other.device.destroy();
        let _ = other.device.poll(wgpu::PollType::Poll);
        let said = lost(&other).expect("the device is gone");
        assert!(is_lost(&said), "{said}");
        let read = || other.client.read_one(numbers.clone()).expect("GPU read");
        let panic = catch_unwind(AssertUnwindSafe(read)).unwrap_err();
        assert!(is_lost(panic.downcast_ref::<String>().unwrap()));
        assert_eq!(lost(gpu), None, "the one on screen");
        assert!(!is_lost("not enough graphics memory"));
    }
}
