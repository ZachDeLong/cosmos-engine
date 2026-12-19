//! `cosmos-bench replay pair` in a fresh process (MILESTONE-2-PLAN package A).
//!
//! Expected values are written by hand from the plan's twin rules. The CPU
//! backend always runs; the GPU backend runs when a Vulkan GPU is present
//! and is required with `COSMOS_REQUIRE_GPU=1`.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_cosmos-bench");

fn work_dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Run `cosmos-bench replay ...`; returns (exit code, combined output).
fn replay(args: &[&str]) -> (i32, String) {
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
    (out.status.code().unwrap_or(-1), text)
}

fn pair(backend: &str, input: &[&str], dir: &Path, name: &str) -> Value {
    let report = dir.join(format!("{name}.json"));
    let mut args = vec![
        "pair",
        "--backend",
        backend,
        "--report",
        report.to_str().unwrap(),
    ];
    args.extend_from_slice(input);
    let (code, text) = replay(&args);
    assert_eq!(code, 0, "pair {name} on {backend}:\n{text}");
    serde_json::from_slice(&std::fs::read(report).unwrap()).unwrap()
}

fn twin<'a>(r: &'a Value, name: &str) -> &'a Value {
    r["twins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["twin"] == name)
        .unwrap()
}

/// (case, first differing tick of the unedited twin, profile ticks).
const EXPECTED: [(&str, Option<u64>, &[u64]); 3] = [
    ("edit12", Some(150), &[150, 400]),
    ("split11", None, &[400]),
    ("pause12", Some(0), &[0, 1]),
];

fn check_cases(backend: &str) {
    let dir = work_dir(&format!("pair-{backend}"));
    for (case, unedited_first, ticks) in EXPECTED {
        let r = pair(backend, &["--case", case], &dir, case);
        assert_eq!(r["pass"], true, "{case}");
        assert_eq!(r["tracers"], 512);
        let c = twin(&r, "no-moon control");
        assert_eq!(c["first_input_difference"], 0, "{case}");
        assert_eq!(c["mass_twin_after"], 0.0, "{case}");
        let u = twin(&r, "unedited twin");
        assert_eq!(
            u["first_input_difference"].as_u64(),
            unedited_first,
            "{case}"
        );
        let got: Vec<u64> = r["profiles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["tick"].as_u64().unwrap())
            .collect();
        assert_eq!(got, ticks, "{case}");
        for p in r["profiles"].as_array().unwrap() {
            assert_eq!(p["label"]["status"], "exploratory");
            for s in p["series"].as_array().unwrap() {
                let n: u64 = s["counters"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_u64().unwrap())
                    .sum();
                assert_eq!(n, 512, "{case} tick {} {}", p["tick"], s["run"]);
            }
        }
    }
    // split11 has no edits: its unedited twin is the primary, bit for bit.
    let r = pair(backend, &["--case", "split11"], &dir, "split11-again");
    assert_eq!(twin(&r, "unedited twin")["final_bitwise"], true);
    assert_eq!(twin(&r, "no-moon control")["final_bitwise"], false);
}

#[test]
fn pair_cases_on_cpu() {
    check_cases("cpu");
}

#[test]
fn pair_cases_on_gpu() {
    let (code, text) = replay(&[
        "pair",
        "--case",
        "pause12",
        "--backend",
        "gpu",
        "--report",
        work_dir("pair-gpu-probe")
            .join("probe.json")
            .to_str()
            .unwrap(),
    ]);
    if code != 0 && text.contains("no Vulkan GPU") {
        assert!(
            std::env::var("COSMOS_REQUIRE_GPU").as_deref() != Ok("1"),
            "GPU required:\n{text}"
        );
        eprintln!("SKIP: no Vulkan GPU");
        return;
    }
    check_cases("gpu");
}

#[test]
fn pair_reads_a_run_file_and_refuses_bad_input() {
    let dir = work_dir("pair-file");
    let d = dir.to_str().unwrap();
    let (code, text) = replay(&[
        "record",
        "--case",
        "edit12",
        "--backend",
        "cpu",
        "--out-dir",
        d,
    ]);
    assert_eq!(code, 0, "{text}");
    let file = dir.join("edit12.cosmosrp");
    let f = file.to_str().unwrap();
    let r = pair("cpu", &["--file", f, "--at", "0,150"], &dir, "edit12-file");
    let ticks: Vec<u64> = r["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["tick"].as_u64().unwrap())
        .collect();
    assert_eq!(ticks, [0, 150, 400]);
    assert_eq!(twin(&r, "unedited twin")["first_input_difference"], 150);

    // Not a boundary, a corrupted file, both inputs, neither.
    let (code, text) = replay(&["pair", "--backend", "cpu", "--file", f, "--at", "151"]);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("150 and 400"), "{text}");
    let mut bytes = std::fs::read(&file).unwrap();
    bytes[67] ^= 1;
    let bad = dir.join("bad.cosmosrp");
    std::fs::write(&bad, &bytes).unwrap();
    let bad_report = dir.join("bad.json");
    let (code, text) = replay(&[
        "pair",
        "--backend",
        "cpu",
        "--file",
        bad.to_str().unwrap(),
        "--report",
        bad_report.to_str().unwrap(),
    ]);
    assert_ne!(code, 0, "{text}");
    assert!(text.contains("initial state hash"), "{text}");
    assert_eq!(replay(&["pair", "--backend", "cpu"]).0, 2);
    assert_eq!(
        replay(&["pair", "--backend", "cpu", "--file", f, "--case", "edit12"]).0,
        2
    );
}

#[test]
fn primary_starting_massless_still_passes() {
    use cosmos_core::replay::{Event, Header, MassEdit, Receipt, Replay};
    let edit = |tick, before, after| {
        Event::Edit(MassEdit {
            tick,
            before,
            after,
        })
    };
    // Massless from tick 0, a moon from tick 5: the control first differs
    // at 5, the unedited twin at 0.
    let r = Replay::new(
        Header::ring(4, 64).unwrap(),
        vec![
            edit(0, 1e-5, 0.0),
            Event::Advance(5),
            edit(5, 0.0, 6e-5),
            Event::Advance(7),
        ],
        Receipt::default(),
    )
    .unwrap();
    let dir = work_dir("pair-massless-start");
    let file = dir.join("massless.cosmosrp");
    std::fs::write(&file, r.encode()).unwrap();
    let r = pair("cpu", &["--file", file.to_str().unwrap()], &dir, "massless");
    assert_eq!(twin(&r, "no-moon control")["first_input_difference"], 5);
    assert_eq!(twin(&r, "unedited twin")["first_input_difference"], 0);
}
