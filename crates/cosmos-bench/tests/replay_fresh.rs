//! Save, then load and check in a fresh process (OPUS-REPLAY Run 2).
//!
//! Each case is recorded by one `cosmos-bench replay record` process and
//! checked by a separate `cosmos-bench replay check` process, so nothing
//! survives between them except the run file and the recording's samples.
//! The CPU backend always runs. The GPU backend runs when a Vulkan GPU is
//! available, and is required (fails instead of skipping) with
//! `COSMOS_REQUIRE_GPU=1`.

use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_cosmos-bench");
const CASES: [&str; 3] = ["edit12", "split11", "pause12"];

fn work_dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Run `cosmos-bench replay ...` in a new process; returns (success, stdout).
fn replay(args: &[&str]) -> (bool, String) {
    let out = Command::new(BIN)
        .arg("replay")
        .args(args)
        .output()
        .expect("spawn cosmos-bench");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

fn record_then_check(backend: &str, dir: &Path) {
    let d = dir.to_str().unwrap();
    for case in CASES {
        let (ok, text) = replay(&[
            "record",
            "--case",
            case,
            "--backend",
            backend,
            "--out-dir",
            d,
        ]);
        assert!(ok, "record {case} on {backend}:\n{text}");
    }
    for case in CASES {
        let (ok, text) = replay(&["check", "--case", case, "--backend", backend, "--dir", d]);
        assert!(ok, "check {case} on {backend}:\n{text}");
        assert!(text.contains("ALL PASS"), "{text}");
        assert!(!text.contains("FAIL "), "{text}");
        let report = dir.join(format!("{case}.{backend}.check.json"));
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&report).unwrap()).unwrap();
        assert_eq!(json["pass"], true, "{report:?}");
    }
}

fn golden() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../cosmos-core/tests/fixtures/replay/seed12-edit150.cosmosrp")
}

#[test]
fn cpu_record_then_check_in_fresh_processes() {
    let dir = work_dir("replay-fresh-cpu");
    record_then_check("cpu", &dir);

    // A corrupted file on disk is refused with a non-zero exit.
    let mut b = std::fs::read(dir.join("edit12.cosmosrp")).unwrap();
    b[67] ^= 1;
    let bad = dir.join("bad-hash.cosmosrp");
    std::fs::write(&bad, b).unwrap();
    let report = dir.join("bad.json");
    let (ok, text) = replay(&[
        "check",
        "--file",
        bad.to_str().unwrap(),
        "--case",
        "edit12",
        "--backend",
        "cpu",
        "--report",
        report.to_str().unwrap(),
    ]);
    assert!(!ok, "{text}");
    assert!(text.contains("does not match the recorded"), "{text}");

    // The committed golden file (written on another machine) replays here.
    let (ok, text) = replay(&[
        "check",
        "--file",
        golden().to_str().unwrap(),
        "--case",
        "edit12",
        "--backend",
        "cpu",
        "--report",
        dir.join("golden.json").to_str().unwrap(),
    ]);
    assert!(ok, "{text}");
}

#[test]
fn gpu_record_then_check_in_fresh_processes() {
    let required = std::env::var_os("COSMOS_REQUIRE_GPU").is_some();
    match cosmos_gpu::GpuContext::new() {
        Ok(ctx) => drop(ctx),
        Err(e) if required => panic!("COSMOS_REQUIRE_GPU set but no GPU: {e}"),
        Err(e) => {
            eprintln!("SKIP: no Vulkan GPU available ({e})");
            return;
        }
    }
    let dir = work_dir("replay-fresh-gpu");
    record_then_check("gpu", &dir);
    let (ok, text) = replay(&[
        "check",
        "--file",
        golden().to_str().unwrap(),
        "--case",
        "edit12",
        "--backend",
        "gpu",
        "--report",
        dir.join("golden.json").to_str().unwrap(),
    ]);
    assert!(ok, "{text}");
}
