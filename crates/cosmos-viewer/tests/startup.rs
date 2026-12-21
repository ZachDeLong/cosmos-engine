//! The real viewer starts, draws frames and exits cleanly in the profile
//! under test. Debug builds matter here: egui asserts in them that every
//! texture update was handled, and the viewer once panicked on its first
//! frame while release builds ran normally.
//!
//! Opens a window for a moment, so it runs only with `COSMOS_REQUIRE_GPU=1`
//! (a Vulkan GPU and an interactive desktop), as `cargo research validate
//! gpu` sets.

use std::process::Command;

#[test]
fn viewer_draws_frames_and_exits_cleanly() {
    if std::env::var_os("COSMOS_REQUIRE_GPU").is_none() {
        eprintln!("SKIP: set COSMOS_REQUIRE_GPU=1 to open the viewer");
        return;
    }
    let out = Command::new(env!("CARGO_BIN_EXE_cosmos-viewer"))
        .args(["--tracers", "256", "--frames", "30"])
        .output()
        .expect("start the viewer");
    let log = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{}\n{log}", out.status);
    // Printed only after the last frame.
    assert!(log.contains("final state digest"), "{log}");
}
