//! The one GPU the tests here share. Opening several at once fails now and
//! then: the Vulkan driver does not always load.

use cosmos_gpu::GpuContext;
use std::sync::{Mutex, MutexGuard, OnceLock};

/// The GPU, for one test at a time. `None` without one, unless
/// `COSMOS_REQUIRE_GPU` is set.
pub fn turn() -> Option<(&'static GpuContext, MutexGuard<'static, ()>)> {
    static GPU: OnceLock<Option<GpuContext>> = OnceLock::new();
    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let gpu = GPU.get_or_init(|| match GpuContext::new() {
        Ok(gpu) => Some(gpu),
        Err(e) if std::env::var_os("COSMOS_REQUIRE_GPU").is_some() => {
            panic!("COSMOS_REQUIRE_GPU set but no GPU: {e}")
        }
        Err(e) => {
            eprintln!("SKIP: no Vulkan GPU available ({e})");
            None
        }
    });
    Some((gpu.as_ref()?, turn))
}
