//! Errors the viewer cannot start or continue with.
//!
//! They go to standard error. The packaged program (feature `package`) has no
//! console, so there they are also shown in a message box.

const NO_GPU: &str = "Cosmos Engine could not start on this computer's graphics hardware.\n\n\
    It needs a graphics card with a Vulkan driver. Installing the newest driver from \
    NVIDIA, AMD or Intel is the usual fix. It does not run in a virtual machine or over \
    a remote desktop without one.";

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

/// In the packaged program, show the first panic instead of vanishing.
pub fn show_panics() {
    #[cfg(feature = "package")]
    {
        static SHOWN: std::sync::Once = std::sync::Once::new();
        let default = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            default(info);
            // The window stays with the ring it has, and says so.
            if std::thread::current().name() == Some(cosmos_gpu::loading::THREAD) {
                return;
            }
            SHOWN.call_once(|| {
                show(&format!(
                    "Cosmos Engine has to close because of an error. \
                     A run that was not saved is lost.\n\nDetails: {info}"
                ));
            });
        }));
    }
}

#[cfg(all(feature = "package", windows))]
#[allow(unsafe_code)]
fn show(message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MessageBoxW,
    };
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
