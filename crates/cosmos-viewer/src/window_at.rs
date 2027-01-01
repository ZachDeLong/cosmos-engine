//! A window for tests and scripts, beside whoever uses the computer: with
//! `COSMOS_WINDOW_AT=x,y` (physical pixels, negative ones too) it opens at that place, and
//! takes neither the keyboard nor the front. With `COSMOS_HIDDEN=1` nobody sees it at all,
//! and it plays on as one that is seen, for measurements. `COSMOS_SECONDS=30` ends it after
//! so long, however few pictures that were.
//!
//! Every window is dark from the moment it is there. The card needs a second or two until
//! the first picture, and Windows shows a window white that nobody has painted.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use winit::dpi::PhysicalPosition;
use winit::error::OsError;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes};

const NAME: &str = "COSMOS_WINDOW_AT";

fn place(text: &str) -> Option<PhysicalPosition<i32>> {
    let (x, y) = text.split_once(',')?;
    let number = |s: &str| s.trim().parse().ok();
    Some(PhysicalPosition::new(number(x)?, number(y)?))
}

/// The place asked for. One that cannot be read ends the program before it has a window:
/// that would be in the way.
pub fn asked() -> Option<PhysicalPosition<i32>> {
    let text = std::env::var_os(NAME)?;
    let text = text.to_string_lossy();
    Some(place(&text).unwrap_or_else(|| panic!("{NAME}={text} is not x,y")))
}

/// Whether the window is never shown.
pub fn unseen() -> bool {
    static UNSEEN: OnceLock<bool> = OnceLock::new();
    *UNSEEN.get_or_init(|| std::env::var_os("COSMOS_HIDDEN").is_some_and(|v| v == "1"))
}

/// Whether the window has been there for as long as it was to be.
pub fn is_over() -> bool {
    static UNTIL: OnceLock<Option<Instant>> = OnceLock::new();
    let until = UNTIL.get_or_init(|| {
        let text = std::env::var("COSMOS_SECONDS").ok()?;
        let long = text.parse().expect("COSMOS_SECONDS: a number");
        Some(Instant::now() + Duration::from_secs(long))
    });
    until.is_some_and(|u| Instant::now() >= u)
}

pub fn create(el: &ActiveEventLoop, look: WindowAttributes) -> Result<Window, OsError> {
    let shows = look.visible;
    let mut fills = look.maximized;
    // winit shows a window where Windows puts it, and moves it after that. So it is only
    // shown once it is there, and dark.
    let mut look = look.with_maximized(false).with_visible(false);
    if let Some(at) = asked() {
        look = look.with_position(at).with_active(false);
        fills = false;
    }
    let window = el.create_window(look)?;
    ground(&window, Some(DARK));
    if !shows {
        return Ok(window);
    }
    // Windows may put a window on the screen, white, before it has painted its ground.
    cover(&window, true);
    if fills {
        fill_the_screen(&window);
    }
    window.set_visible(true);
    cover(&window, false);
    say_it_starts(&window);
    Ok(window)
}

/// The dark between the stars, as in `curtain.rs`: red, green and blue on the screen.
const DARK: [u8; 3] = [4, 5, 8];

/// Whoever is quicker than this needs no words.
#[cfg(windows)]
const QUICK: Duration = Duration::from_millis(500);
/// The words of `curtain.rs`, at their place there, so that it goes on from them.
pub const WORDS: &str = "Getting ready";
pub const BELOW: f32 = 52.0;
pub const SIZE: f32 = 18.0;
pub const GREY: u8 = 190;

/// The card draws from now on, and needs no words from here.
static DRAWS: AtomicBool = AtomicBool::new(false);

pub fn the_card_draws() {
    DRAWS.store(true, Ordering::Relaxed);
}

/// On a first start the driver needs seconds before anything can be drawn with it, and
/// this thread waits for it. So Windows writes a line on the dark, from another thread.
#[cfg(windows)]
fn say_it_starts(window: &Window) {
    let Some(own) = handle(window) else { return };
    let (own, scale) = (own.0 as isize, window.scale_factor() as f32);
    std::thread::spawn(move || {
        std::thread::sleep(QUICK);
        if !DRAWS.load(Ordering::Relaxed) {
            write(own, scale);
        }
    });
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn write(own: isize, scale: f32) {
    use windows::Win32::Foundation::{COLORREF, HWND, RECT};
    use windows::Win32::Graphics::Gdi::{
        ANTIALIASED_QUALITY, CreateFontW, DeleteObject, FW_NORMAL, GetDC, ReleaseDC, SelectObject,
        SetBkMode, SetTextAlign, SetTextColor, TA_CENTER, TRANSPARENT, TextOutW,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
    use windows::core::w;
    let own = HWND(own as *mut _);
    let mut size = RECT::default();
    let high = (SIZE * scale).round() as i32;
    let text: Vec<u16> = WORDS.encode_utf16().collect();
    // SAFETY: a window that is gone by now has no size and no surface to draw on, and
    // Windows says so. What is made here is given back here.
    unsafe {
        if GetClientRect(own, &mut size).is_err() {
            return;
        }
        let on = GetDC(Some(own));
        if on.is_invalid() {
            return;
        }
        let font = CreateFontW(
            -high,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            Default::default(),
            Default::default(),
            Default::default(),
            ANTIALIASED_QUALITY,
            0,
            w!("Segoe UI"),
        );
        let before = SelectObject(on, font.into());
        SetBkMode(on, TRANSPARENT);
        SetTextColor(on, COLORREF(u32::from_le_bytes([GREY, GREY, GREY, 0])));
        SetTextAlign(on, TA_CENTER);
        let top = size.bottom / 2 + (BELOW * scale) as i32 - high * 2 / 3;
        let _ = TextOutW(on, size.right / 2, top, &text);
        SelectObject(on, before);
        let _ = DeleteObject(font.into());
        ReleaseDC(Some(own), on);
    }
}

#[cfg(not(windows))]
fn say_it_starts(_: &Window) {}

/// The first picture is there: from now on Windows paints nothing under it, which could
/// be seen while the window is made larger.
pub fn has_a_picture(window: &Window) {
    ground(window, None);
}

/// What Windows paints a window with that nobody paints.
#[cfg(windows)]
#[allow(unsafe_code)]
fn ground(window: &Window, color: Option<[u8; 3]>) {
    use windows::Win32::Foundation::COLORREF;
    use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, HGDIOBJ};
    use windows::Win32::UI::WindowsAndMessaging::{GCLP_HBRBACKGROUND, SetClassLongPtrW};
    let Some(own) = handle(window) else { return };
    // SAFETY: the window is this thread's own and there. winit gives its windows no brush,
    // so the one that comes back is the one from here, and nobody else has it.
    unsafe {
        let brush = color.map_or(0, |[r, g, b]| {
            CreateSolidBrush(COLORREF(u32::from_le_bytes([r, g, b, 0]))).0 as isize
        });
        let was = SetClassLongPtrW(own, GCLP_HBRBACKGROUND, brush);
        if was != 0 {
            let _ = DeleteObject(HGDIOBJ(was as *mut _));
        }
    }
}

#[cfg(not(windows))]
fn ground(_: &Window, _: Option<[u8; 3]>) {}

/// A covered window is there, and Windows shows it to nobody. Its ground is painted before
/// the cover goes.
#[cfg(windows)]
#[allow(unsafe_code)]
fn cover(window: &Window, on: bool) {
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmFlush, DwmSetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{RDW_ERASE, RDW_ERASENOW, RDW_INVALIDATE, RedrawWindow};
    let Some(own) = handle(window) else { return };
    let set = i32::from(on);
    // SAFETY: the window is this thread's own and there, and Windows reads four bytes.
    unsafe {
        if !on {
            let _ = RedrawWindow(
                Some(own),
                None,
                None,
                RDW_ERASE | RDW_ERASENOW | RDW_INVALIDATE,
            );
            let _ = DwmFlush();
        }
        let _ = DwmSetWindowAttribute(own, DWMWA_CLOAK, (&raw const set).cast(), 4);
    }
}

#[cfg(not(windows))]
fn cover(_: &Window, _: bool) {}

/// Show it over the whole screen. winit would show it, hide it and show it again.
#[cfg(windows)]
#[allow(unsafe_code)]
fn fill_the_screen(window: &Window) {
    use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWMAXIMIZED, ShowWindow};
    if let Some(own) = handle(window) {
        // SAFETY: the window is this thread's own and there.
        let _ = unsafe { ShowWindow(own, SW_SHOWMAXIMIZED) };
    }
}

#[cfg(not(windows))]
fn fill_the_screen(window: &Window) {
    window.set_maximized(true);
}

#[cfg(windows)]
fn handle(window: &Window) -> Option<windows::Win32::Foundation::HWND> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(windows::Win32::Foundation::HWND(h.hwnd.get() as *mut _)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_two_numbers() {
        let at = |x, y| Some(PhysicalPosition::new(x, y));
        assert_eq!(place("-2400,100"), at(-2400, 100));
        assert_eq!(place("0, -8"), at(0, -8));
        for bad in ["", "5", "5,", "a,b", "1,2,3", "1.5,2"] {
            assert_eq!(place(bad), None, "{bad}");
        }
    }
}
