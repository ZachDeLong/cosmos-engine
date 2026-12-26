//! Threads that make something on the graphics card while nobody holds on to them. The
//! program may end without dropping anything, but not while one of them is in the driver.

use std::sync::{Mutex, PoisonError};
use std::thread::JoinHandle;

static AT_WORK: Mutex<Vec<JoinHandle<()>>> = Mutex::new(Vec::new());

/// [`cosmos_gpu::loading::spawn`], for one that [`wait`] is to wait for.
pub fn spawn(work: impl FnOnce() + Send + 'static) {
    let mut all = AT_WORK.lock().unwrap_or_else(PoisonError::into_inner);
    all.retain(|t| !t.is_finished());
    all.push(cosmos_gpu::loading::spawn(work));
}

/// Wait until all of them have ended. Tell them to stop before.
pub fn wait() {
    let all = std::mem::take(&mut *AT_WORK.lock().unwrap_or_else(PoisonError::into_inner));
    for thread in all {
        let _ = thread.join();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    use std::time::Duration;

    #[test]
    fn the_program_does_not_end_before_them() {
        let done = Arc::new(AtomicUsize::new(0));
        for fails in [false, true, false] {
            let done = done.clone();
            super::spawn(move || {
                std::thread::sleep(Duration::from_millis(50));
                done.fetch_add(1, Relaxed);
                assert!(!fails, "for a test");
            });
        }
        super::wait();
        assert_eq!(done.load(Relaxed), 3);
    }
}
