//! Who gets the processor and the graphics card first while other programs are busy.
//!
//! A frame here takes two threads of the game that wait for each other, and some of the
//! driver's. Among a dozen busy threads of other programs each of them may have to wait
//! for a turn, up to some 30 ms, and the frame is late although nothing in it takes long.
//! So while the player has the window in front, the game goes before other programs, on
//! the processor and on the card. Behind others it is one of them again.

/// The player has the window in front, or not.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn go_first(first: bool) {
    use windows::Wdk::Graphics::Direct3D::{
        D3DKMT_SCHEDULINGPRIORITYCLASS_HIGH, D3DKMT_SCHEDULINGPRIORITYCLASS_NORMAL,
        D3DKMTSetProcessSchedulingPriorityClass,
    };
    use windows::Win32::System::Threading::{
        ABOVE_NORMAL_PRIORITY_CLASS, GetCurrentProcess, NORMAL_PRIORITY_CLASS, SetPriorityClass,
    };
    let (class, card) = match first {
        true => (
            ABOVE_NORMAL_PRIORITY_CLASS,
            D3DKMT_SCHEDULINGPRIORITYCLASS_HIGH,
        ),
        false => (NORMAL_PRIORITY_CLASS, D3DKMT_SCHEDULINGPRIORITYCLASS_NORMAL),
    };
    // SAFETY: both are only told a number about this process. If Windows refuses one,
    // the game goes on as it was.
    unsafe {
        let own = GetCurrentProcess();
        let _ = SetPriorityClass(own, class);
        let _ = D3DKMTSetProcessSchedulingPriorityClass(own, card);
    }
}

#[cfg(not(windows))]
pub fn go_first(_: bool) {}

/// Tell Windows that the window's thread is alive. If it asks for nothing for 5 seconds,
/// Windows writes "Not responding" over the picture, and a first start on slow graphics
/// takes longer than that. What the player does meanwhile stays in the queue.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn still_here() {
    use windows::Win32::UI::WindowsAndMessaging::{MSG, PM_NOREMOVE, PM_QS_INPUT, PeekMessageW};
    let mut one = MSG::default();
    // SAFETY: `one` is valid for the call, which takes nothing out of the queue.
    let _ = unsafe { PeekMessageW(&raw mut one, None, 0, 0, PM_NOREMOVE | PM_QS_INPUT) };
}

#[cfg(not(windows))]
pub fn still_here() {}

/// This thread makes something that a frame does not wait for: it goes after the picture,
/// but not after other programs.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn after_the_picture() {
    use windows::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST,
    };
    // SAFETY: only this thread's own number changes.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST) };
}

#[cfg(not(windows))]
pub fn after_the_picture() {}
