//! The real viewer saves a clip in the middle of a run, or cannot, and the run
//! goes on to the same bits either way: its record replays to the same digest.
//!
//! Opens windows for a moment, so it runs only with `COSMOS_REQUIRE_GPU=1` (a
//! Vulkan GPU and an interactive desktop), as `cargo research validate gpu` sets.

use std::path::Path;
use std::process::Command;

/// Run the viewer in `folder`. Returns what it says and the digest it ends with.
fn viewer(folder: &Path, arguments: &[&str]) -> (String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_cosmos-viewer"))
        .args(arguments)
        .current_dir(folder)
        .output()
        .expect("start the viewer");
    let log = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.success(), "{}\n{log}", out.status);
    let digest = log.lines().find(|l| l.contains("final state digest"));
    (log.clone(), digest.expect("a digest").to_owned())
}

/// The step that a run ended at, from what is said of its digest.
fn tick(digest: &str) -> Option<u64> {
    let (_, rest) = digest.split_once("at tick ")?;
    rest.split(' ').next()?.parse().ok()
}

#[test]
fn a_clip_does_not_change_the_run() {
    if std::env::var_os("COSMOS_REQUIRE_GPU").is_none() {
        eprintln!("SKIP: set COSMOS_REQUIRE_GPU=1 to open the viewer");
        return;
    }
    let name = format!("cosmos-clip-{}", std::process::id());
    let folder = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("a-file"), "in the way").unwrap();
    let live = |to: &str, kind: &[&str]| {
        // Only frames with a step count: 500 others may be over before the run has got
        // anywhere, as when the ring stands while kernels are made.
        let run = ["--tracers", "4096", "--frames", "500", "--count-steps"];
        let run = [&run[..], &["--speed", "2"]].concat();
        let thrown = kind;
        let clip = ["--script-clip", "400", "--clip-folder", to];
        let save = ["--save-on-exit", "run.cosmosrp"];
        let (log, digest) = viewer(&folder, &[&run[..], thrown, &clip, &save].concat());
        let play = ["--replay", "run.cosmosrp", "--speed", "20"];
        let end = ["--until-finished", "--frames", "100000"];
        let (_, again) = viewer(&folder, &[&play[..], &end].concat());
        assert_eq!(digest, again, "{log}");
        assert!(tick(&digest) >= Some(499), "{log}");
        log
    };

    let point = ["--script-move", "100:0.7,0.1,0.1,0.3"];
    // In slow motion, and through the ring twice.
    let solid = ["--solid", "--script-moon", "100:throw,0,0.95,0,-0.28,0"];
    let log = live("Videos", &point);
    // The N editions of Windows have no encoder, and other systems none that is
    // used.
    if !log.contains("no video encoder") && cfg!(windows) {
        assert!(log.contains(" pictures in "), "{log}");
        let clip = std::fs::read(folder.join("Videos/Cosmos Engine clip.mp4")).unwrap();
        assert_eq!(&clip[4..8], b"ftyp");
        let log = live("Videos", &solid);
        assert!(log.contains(" pictures in "), "{log}");
        assert!(folder.join("Videos/Cosmos Engine clip-2.mp4").exists());
        let log = live("a-file", &point);
        assert!(log.contains("no clip: Cannot write to a-file"), "{log}");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}
