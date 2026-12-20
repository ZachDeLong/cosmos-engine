//! EXP-047 freeze and mechanical enforcement
//! (docs/validation/seek-performance-protocol.md, "Freeze and mechanical
//! enforcement"; docs/validation/seek-performance-amendment-2.md, "Freeze
//! additions"; docs/validation/seek-performance-freeze.md).
//!
//! ```text
//! cosmos-bench freeze scoring [--out PATH]
//! cosmos-bench freeze write [--out PATH]
//! cosmos-bench freeze verify --pin SHA --stage records|confirm [--meta-out PATH] [--repo DIR]
//! cosmos-bench freeze receipt --pin SHA --binaries A,B [--started T] [--repo DIR]
//! cosmos-bench freeze live --trial RUN.json --out LIVE.json
//! ```
//!
//! `write` lists every staged file under [`ROOTS`] with its Git blob SHA,
//! the compiled constants, the scoring configuration and the inputs in
//! `freeze.json`. `verify` checks a checkout against the reviewer's pin
//! (F1): a full 40-hex commit, an ancestor of HEAD, a clean tree, a diff
//! from the pin confined to the stage's allowance, every pinned blob, the
//! compiled constants and scoring configuration of the running binary, the
//! reused Milestone 3 inputs' SHA-256 values and, for `confirm`, the input
//! receipt. `receipt` writes `inputs/receipt.json` after the confirmation
//! records are generated. The analyzer calls [`check_run_meta`] and refuses
//! to score a confirmatory run whose `meta.json` does not match the pin's
//! `freeze.json`.
//!
//! Every failure is reported; `verify` exits 1 if any check fails and 2 on
//! a usage or Git error.

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

pub const SCHEMA: &str = "cosmos-bench/exp047-freeze/v1";
pub const FREEZE_PATH: &str = "research/archive/EXP-047/freeze.json";
pub const SCORING_PATH: &str = "research/archive/EXP-047/config/scoring.json";
pub const INPUTS_DIR: &str = "research/archive/EXP-047/inputs/";
pub const RECEIPT_PATH: &str = "research/archive/EXP-047/inputs/receipt.json";
pub const RECEIPT_SCHEMA: &str = "cosmos-bench/exp047-receipt/v1";
/// Stage 1 10-minute development records' live end digests.
pub const DEV_LONG_DIGESTS: &str = "research/archive/EXP-047/stage1/dev-long/live-digests.json";
/// Milestone 3 release-candidate code revision (protocol "Frozen
/// Milestone 3 baseline").
pub const INCUMBENT: &str = "e10a02c9cfdf45ff24dded29597a363c13cc44b1";
pub const INCUMBENT_RESULTS: &str = "6552c802318ad8c79de94645813c3fb251803e3c";
pub const INCUMBENT_ACCEPTANCE: &str = "df5db4276bb010477c3f1e9e6afe6fcf6e357bb2";
/// The release candidate frozen by Amendment 2's fixed rule (EXT).
pub const RELEASE_CANDIDATE: &str = "A2,A,B,D,F";

/// Every tracked file under these paths is pinned (a trailing `/` is a
/// directory). [`FREEZE_PATH`] itself and [`INPUTS_DIR`] are excluded.
pub const ROOTS: &[&str] = &[
    ".cargo/",
    ".gitattributes",
    "Cargo.lock",
    "Cargo.toml",
    "rust-toolchain.toml",
    "crates/",
    "shaders/",
    "scripts/",
    "docs/validation/seek-performance-protocol.md",
    "docs/validation/seek-performance-amendment-2.md",
    "docs/validation/seek-performance-amendment-2-results.md",
    "docs/validation/seek-performance-stage0.md",
    "docs/validation/seek-performance-stage1.md",
    "docs/validation/seek-performance-freeze.md",
    "research/archive/EXP-044/accuracy.json",
    "research/archive/EXP-045/SHA256SUMS.txt",
    "research/archive/EXP-045/inputs/",
    "research/archive/EXP-045/results.json",
    "research/archive/EXP-047/",
];

/// Reused Milestone 3 regression inputs (Amendment 2, "Freeze additions"):
/// archived path and its name in `research/archive/EXP-045/SHA256SUMS.txt`.
pub const M3_INPUTS: &[(&str, &str, usize)] = &[
    (
        "research/archive/EXP-045/inputs/record-10000.cosmosrp",
        "prep/record-10000.cosmosrp",
        10_000,
    ),
    (
        "research/archive/EXP-045/inputs/record-100000.cosmosrp",
        "prep/record-100000.cosmosrp",
        100_000,
    ),
    (
        "research/archive/EXP-045/inputs/record-1000000.cosmosrp",
        "prep/record-1000000.cosmosrp",
        1_000_000,
    ),
];

/// Milestone 3 live end digests of the archived records at tick 2354
/// (protocol V3).
pub const M3_LIVE_DIGESTS: &[(usize, &str)] = &[
    (10_000, "0x91753e94f6551f97"),
    (100_000, "0x31a4b21c9e07d9aa"),
    (1_000_000, "0xd861b03b7b395550"),
];

/// Confirmation record file names, one per scale (protocol "Freeze" step 2).
pub fn confirmation_record(n: usize) -> String {
    format!("record-long-{n}.cosmosrp")
}

// ---------------------------------------------------------------- git

fn git_raw(repo: &Path, args: &[&str]) -> Result<std::process::Output, String> {
    Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|e| format!("git {}: {e}", args.join(" ")))
}

fn git(repo: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let o = git_raw(repo, args)?;
    if !o.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&o.stderr).trim()
        ));
    }
    Ok(o.stdout)
}

fn git_str(repo: &Path, args: &[&str]) -> Result<String, String> {
    Ok(String::from_utf8_lossy(&git(repo, args)?)
        .trim()
        .to_string())
}

/// `path -> blob` for every file in `rev`'s tree.
pub fn tree_blobs(repo: &Path, rev: &str) -> Result<BTreeMap<String, String>, String> {
    let out = git(repo, &["ls-tree", "-r", "-z", "--full-tree", rev])?;
    let mut m = BTreeMap::new();
    for rec in out.split(|&b| b == 0).filter(|r| !r.is_empty()) {
        let rec = String::from_utf8_lossy(rec);
        let (meta, path) = rec
            .split_once('\t')
            .ok_or_else(|| format!("ls-tree record {rec:?}"))?;
        let f: Vec<&str> = meta.split(' ').collect();
        if f.len() == 3 && f[1] == "blob" {
            m.insert(path.to_string(), f[2].to_string());
        }
    }
    Ok(m)
}

/// `path -> blob` for every staged file (stage 0).
fn index_blobs(repo: &Path) -> Result<BTreeMap<String, String>, String> {
    let out = git(repo, &["ls-files", "-s", "-z"])?;
    let mut m = BTreeMap::new();
    for rec in out.split(|&b| b == 0).filter(|r| !r.is_empty()) {
        let rec = String::from_utf8_lossy(rec);
        let (meta, path) = rec
            .split_once('\t')
            .ok_or_else(|| format!("ls-files record {rec:?}"))?;
        let f: Vec<&str> = meta.split(' ').collect();
        if f.len() != 3 || f[2] != "0" {
            return Err(format!("unmerged or unexpected index entry {rec:?}"));
        }
        m.insert(path.to_string(), f[1].to_string());
    }
    Ok(m)
}

fn is_pinned(path: &str) -> bool {
    if path == FREEZE_PATH || path.starts_with(INPUTS_DIR) {
        return false;
    }
    ROOTS.iter().any(|r| {
        if r.ends_with('/') {
            path.starts_with(r)
        } else {
            path == *r
        }
    })
}

fn is_full_sha(s: &str) -> bool {
    s.len() == 40
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let d = Sha256::digest(&bytes);
    Ok(d.iter().map(|b| format!("{b:02x}")).collect())
}

// ------------------------------------------------- compiled constants

/// The registered constants as compiled into this binary: the candidate
/// budgets (A, F), F's fused cap, C's frozen constants (C is not in the
/// release candidate), the release candidate's frame budgets at every
/// scale, and the analyzer's thresholds.
pub fn compiled_constants() -> Value {
    use cosmos_gpu::ring_session as rs;
    let rc = rs::SeekCandidates::parse(RELEASE_CANDIDATE).expect("release candidate parses");
    let mode = rc.replay_mode();
    let mut budgets = Map::new();
    for n in crate::qualify::SCALES {
        for rings in [1u64, 3] {
            let b = rc.budget(n, rings);
            budgets.insert(
                format!("{n}x{rings}"),
                json!({"max_work": b.max_work, "batch_cost": b.batch_cost, "max_batches": b.max_batches}),
            );
        }
    }
    json!({
        "release_candidate": {
            "flag": RELEASE_CANDIDATE,
            "label": rc.label(),
            "lean_a2": rc.lean, "cap_a": rc.cap, "restore_b": rc.restore,
            "keyframes_c": rc.keyframes, "skip_draw_d": rc.skip_draw, "fused_f": rc.fused,
            "replay_mode": {"shared_window": mode.shared_window, "fused": mode.fused, "skip_draw": mode.skip_draw},
            "frame_budget_by_scale_and_rings": budgets,
        },
        "incumbent_budget": {
            "seek_tracer_steps_per_frame": rs::SEEK_TRACER_STEPS_PER_FRAME,
            "seek_batch_cost_steps": rs::SEEK_BATCH_COST_STEPS,
        },
        "a_dispatch_cap": {
            "frame_us": rs::CAP_FRAME_US,
            "host_us": rs::CAP_HOST_US,
            "device_us_per_mtracer": rs::CAP_DEVICE_US_PER_MTRACER,
        },
        "f_fused": {
            "fuse_max_steps_per_dispatch": cosmos_gpu::ring::FUSE_MAX_STEPS,
            "frame_us": rs::FUSED_FRAME_US,
            "step_us_floor": rs::FUSED_STEP_US_FLOOR,
            "step_us_per_mtracer": rs::FUSED_STEP_US_PER_MTRACER,
            "max_steps_per_frame": rs::FUSED_MAX_STEPS_PER_FRAME,
        },
        "c_keyframes_not_shipped": {
            "cap_bytes": rs::KF_CAP_BYTES,
            "min_moon_periods": rs::KF_MIN_MOON_PERIODS,
            "min_wall_s_large": rs::KF_MIN_WALL_S_LARGE,
            "large_tracers": rs::KF_LARGE_TRACERS,
        },
        "o6_analytic_upload": {
            "setup_bytes_per_tracer": rs::expected_setup_bytes(1) - rs::expected_setup_bytes(0),
            "setup_bytes_fixed": rs::expected_setup_bytes(0),
        },
    })
}

/// The scoring configuration (protocol "Freeze" step 1): thresholds,
/// estimators, workloads and trial counts, as the analyzer and the Stage 2
/// decision script apply them. `research/archive/EXP-047/config/scoring.json`
/// must equal this.
pub fn scoring_config() -> Value {
    use crate::qualify_analyze as qa;
    json!({
        "schema": "cosmos-bench/exp047-scoring/v1",
        "scales": crate::qualify::SCALES,
        "estimators": {
            "H": "historical: each seeking frame's recorded ms (the interval ending as it starts), Milestone 3 unchanged",
            "G": "aligned: each seeking frame's own interval, the next frame record's ms",
            "k1_requires": ["H", "G"],
            "g_applies_to": "trials whose frames carry the EXP-047 work_ms field; the incumbent control has H only",
        },
        "thresholds": {
            "N1_frame_p95_ms": qa::N1_P95_MS,
            "N2_min_moon_periods_per_s": qa::N2_MIN_RATE,
            "K1_seek_frame_p95_ms": qa::K1_SEEK_P95_MS,
            "K2_min_median_seek_rate_periods_per_s": qa::K2_MIN_SEEK_RATE,
            "K6_short_seek_ms": qa::K6_SHORT_SEEK_MS,
            "T1_max_frame_ms": qa::T1_MAX_FRAME_MS,
            "T2_min_moon_periods_per_s": qa::T2_MIN_RATE,
            "stall_ms": qa::STALL_MS,
            "O3_worst_backward_seek_frame_g_ms_at_1m": qa::K1_SEEK_P95_MS,
            "O6_upload_relative_tolerance": qa::O6_UPLOAD_TOLERANCE,
        },
        "workloads": {
            "milestone3": qa::NORMAL.iter().chain(&["seek"]).chain(&qa::STRESS).collect::<Vec<_>>(),
            "new_seek": ["seek-long", "seek-cold", "seek-compare2", "seek-evict"],
            "seek_family_o1_o2": ["seek", "seek-long", "seek-cold", "seek-compare2"],
            "o5_only": ["seek-evict"],
        },
        "trials": {
            "per_workload_and_scale": qa::TRIALS,
            "warmup_s": 10,
            "trial_s": 30,
            "incumbent_control_seek_trials_per_scale_and_record": 3,
        },
        "load_gate": {"gpu_util_below_pct": 15, "for_s": 5, "attempts_before_trial_fails": 2},
        "memory_limits": {
            "B_bytes_per_tracer_per_ring": 84,
            "other_persistent_bytes": 1 << 20,
            "C_cap_bytes": cosmos_gpu::ring_session::KF_CAP_BYTES,
        },
        "release_rule": "unchanged from Milestone 3 (full: A0 and every N, K (H and G) and T workload passes all trials at the scale; limited: A0 and all five N workloads)",
        "a0": "qualify accuracy reproduces the gates and scales objects of research/archive/EXP-044/accuracy.json exactly (metadata and adapter excluded)",
    })
}

// ------------------------------------------------------------ manifest

/// Build the manifest from the index (files must be staged) and `extra`
/// (release candidate, verification, selection and notes).
pub fn build_manifest(repo: &Path, extra: Value) -> Result<Value, String> {
    // Every pinned path must be staged as it is on disk and nothing under
    // the roots may be untracked.
    let unstaged = git_str(repo, &["diff", "--name-only"])?;
    let bad: Vec<&str> = unstaged.lines().filter(|p| is_pinned(p)).collect();
    if !bad.is_empty() {
        return Err(format!("unstaged changes in pinned files: {bad:?}"));
    }
    let untracked = git_str(repo, &["ls-files", "--others", "--exclude-standard"])?;
    let bad: Vec<&str> = untracked.lines().filter(|p| is_pinned(p)).collect();
    if !bad.is_empty() {
        return Err(format!("untracked files under pinned roots: {bad:?}"));
    }
    let index = index_blobs(repo)?;
    let files: BTreeMap<String, String> = index.into_iter().filter(|(p, _)| is_pinned(p)).collect();
    if !files.contains_key(SCORING_PATH) {
        return Err(format!("{SCORING_PATH} is not staged"));
    }
    let scoring: Value = serde_json::from_slice(
        &std::fs::read(repo.join(SCORING_PATH)).map_err(|e| format!("{SCORING_PATH}: {e}"))?,
    )
    .map_err(|e| format!("{SCORING_PATH}: {e}"))?;
    if scoring != scoring_config() {
        return Err(format!(
            "{SCORING_PATH} differs from the compiled scoring configuration (cosmos-bench freeze scoring)"
        ));
    }
    let sums = std::fs::read_to_string(repo.join("research/archive/EXP-045/SHA256SUMS.txt"))
        .map_err(|e| format!("EXP-045 SHA256SUMS: {e}"))?;
    let mut m3 = Vec::new();
    for &(path, name, n) in M3_INPUTS {
        let want = sums
            .lines()
            .find_map(|l| {
                let (h, p) = l.split_once("  ")?;
                (p == name).then(|| h.to_string())
            })
            .ok_or_else(|| format!("{name} not in EXP-045 SHA256SUMS"))?;
        let got = sha256_file(&repo.join(path))?;
        if got != want {
            return Err(format!(
                "{path}: SHA-256 {got} differs from EXP-045's {want}"
            ));
        }
        let live = M3_LIVE_DIGESTS.iter().find(|d| d.0 == n).map(|d| d.1);
        m3.push(json!({"path": path, "tracers": n, "sha256": got, "live_digest": live, "live_tick": 2354,
            "blob": files.get(path)}));
    }
    let parent = git_str(repo, &["rev-parse", "HEAD"])?;
    let mut man = json!({
        "schema": SCHEMA,
        "experiment": "EXP-047",
        "protocol": "docs/validation/seek-performance-protocol.md",
        "amendment": "docs/validation/seek-performance-amendment-2.md",
        "freeze_doc": "docs/validation/seek-performance-freeze.md",
        "parent_revision": parent,
        "pin": "the full SHA of the commit that adds this file (F1), recorded by Zach outside the implementing session",
        "incumbent": {
            "code_revision": INCUMBENT,
            "results_revision": INCUMBENT_RESULTS,
            "acceptance_revision": INCUMBENT_ACCEPTANCE,
        },
        "roots": ROOTS,
        "excluded": [FREEZE_PATH, INPUTS_DIR],
        "files": files,
        "constants": compiled_constants(),
        "scoring_config": SCORING_PATH,
        "inputs": {
            "reused_milestone3_regression": {
                "role": "Regression against Milestone 3, not independent confirmation. These records were already used in Milestone 3; at 1M the Stage 0 development record replays to the same end state as the archived record.",
                "workloads": ["live", "playback", "compare1", "compare2", "edited", "seek", "stress100", "stress300", "seek-compare2", "incumbent control"],
                "records": m3,
            },
            "independent_confirmation": {
                "role": "Independent confirmation inputs, generated blind after F1 by qualify-4a.ps1 -Step confirm-records and committed alone as F2.",
                "dir": INPUTS_DIR,
                "receipt": RECEIPT_PATH,
                "records": crate::qualify::SCALES.iter().map(|&n| confirmation_record(n)).collect::<Vec<_>>(),
                "workloads": ["seek-long", "seek-cold", "seek-evict", "incumbent control"],
            },
            "development_only": {
                "role": "Stage 0/1 and Amendment 2 development data; never decides a Stage 2 verdict.",
                "dirs": ["research/archive/EXP-047/stage0/dev-inputs/", "research/archive/EXP-047/stage1/dev-long/"],
            },
        },
    });
    if let (Some(m), Some(e)) = (man.as_object_mut(), extra.as_object()) {
        for (k, v) in e {
            m.insert(k.clone(), v.clone());
        }
    }
    Ok(man)
}

/// The archived evidence summarised into the manifest: the release
/// candidate's V results, the selection outcomes and the notes Amendment 2
/// and Zach's approval require.
fn archived_extra(repo: &Path) -> Result<Value, String> {
    let read = |p: &str| -> Result<Value, String> {
        serde_json::from_slice(&std::fs::read(repo.join(p)).map_err(|e| format!("{p}: {e}"))?)
            .map_err(|e| format!("{p}: {e}"))
    };
    let vpath = "research/archive/EXP-047/amendment-2/verify/A2+A+B+D+F.json";
    let v = read(vpath)?;
    let runs = v["runs"].as_array().cloned().unwrap_or_default();
    let sum = |k: &str| runs.iter().map(|r| r[k].as_u64().unwrap_or(0)).sum::<u64>();
    let mismatched = runs
        .iter()
        .filter(|r| r["mismatches"].as_object().is_some_and(|m| !m.is_empty()))
        .count();
    let s1 = read("research/archive/EXP-047/stage1/selection.json")?;
    let a2 = read("research/archive/EXP-047/amendment-2/selection.json")?;
    let mut s1sel = Map::new();
    if let Some(c) = s1["candidates"].as_object() {
        for (k, x) in c {
            s1sel.insert(k.clone(), x["selected"].clone());
        }
    }
    let mut a2q = Map::new();
    if let Some(c) = a2["configs"].as_object() {
        for (k, x) in c {
            a2q.insert(
                k.clone(),
                json!({
                    "rule2_vs_incumbent": x["rule2_vs_incumbent"],
                    "qualifies": x.get("qualifies"),
                    "establishes_b_removes_f_k1g_failure": x.get("establishes_b_removes_f_k1g_failure"),
                    "pooled_1m_cold_rate": x["pooled_1m_cold_rate"],
                }),
            );
        }
    }
    Ok(json!({
        "release_candidate": {
            "name": "EXT",
            "candidates": "A′+A+B+D+F",
            "viewer_flag": format!("--seek-candidates {RELEASE_CANDIDATE}"),
            "selected_by": "Amendment 2 fixed rule (research/archive/EXP-047/amendment-2/selection.json, decision A2+A+B+D+F)",
            "a_inactive": "With F on, the frame budget is F's calibrated step budget and A's dispatch cap is not applied (SeekCandidates::budget). A is in the release candidate but contributes nothing to its seek frames; every seek result is attributable to A′, B, D and F. A's cap constants are frozen regardless.",
        },
        "verification_development": {
            "source": vpath,
            "command": "cosmos-bench seek-verify --cands A2,A,B,D,F --twins (six development records) and cargo test -p cosmos-gpu --test replay_modes",
            "git_commit": v["metadata"]["git_commit"],
            "runs": runs.len(),
            "runs_passing": runs.iter().filter(|r| r["pass"] == true).count(),
            "candidate_captures": sum("candidate_captures"),
            "runs_with_mismatches": mismatched,
            "v3_live_matches": runs.iter().filter(|r| r["v3_live_match"] == true).count(),
            "power_check_detected": runs.iter().filter(|r| r["power_check_detected"] == true).count(),
            "pass": v["pass"],
            "v8_caveat": "The V8 in-place negative control showed no mismatch, so the test's power to detect an ordering hazard is not demonstrated; A′ rests on the ordering argument Zach accepted.",
            "freeze_validation": "docs/validation/seek-performance-freeze.md, 'Validation at F1'",
        },
        "selection": {
            "stage1": {
                "source": "research/archive/EXP-047/stage1/selection.json",
                "script": "scripts/exp047_stage1_select.py",
                "selected": s1sel,
                "record": "F failed rule 2 alone (K1 under G in the 1M seek workload); C not evaluable under rule 1. Both stand.",
            },
            "amendment2": {
                "source": "research/archive/EXP-047/amendment-2/selection.json",
                "script": "scripts/exp047_amend2_select.py",
                "decision": a2["decision"],
                "configs": a2q,
            },
        },
        "prediction_record": {
            "prediction": "Before Amendment 2's measurements, only F was expected to clear K2 (60 periods/s) at 1M.",
            "outcome": "Failed: the control A′+A+B+D reached a pooled 1M cold replay rate of 65 periods/s in development and passed K2 there. The margin is thin and no selection decision depended on it.",
            "source": "docs/validation/seek-performance-amendment-2-results.md",
        },
        "deviations": [
            "A′ uses a fresh pool allocation per group of batches instead of the proposed persistent, region-partitioned buffer (Zach accepted the ordering argument).",
            "Per-process GPU memory is sampled once a second (typeperf's floor), not every 250 ms.",
            "O6's analytic upload model (GpuRing::analytic_upload_bytes) and the analyzer's freeze, K1 (G) and exit-code checks were added at F1, after Amendment 2's development measurements; they are instrumentation and scoring only.",
            "The selection outputs stay at their archived paths; research/archive/EXP-047/selection/README.md indexes them instead of a copy.",
        ],
        "exp_048": "The 2^32 wrap defect stays separate (EXP-048); nothing in this freeze changes it.",
    }))
}

// -------------------------------------------------------------- verify

#[derive(Default)]
pub struct Report {
    pub checks: Vec<(String, bool, String)>,
}

impl Report {
    fn add(&mut self, name: &str, ok: bool, detail: impl Into<String>) {
        self.checks.push((name.to_string(), ok, detail.into()));
    }
    pub fn pass(&self) -> bool {
        !self.checks.is_empty() && self.checks.iter().all(|c| c.1)
    }
    pub fn failed(&self) -> Vec<&str> {
        self.checks
            .iter()
            .filter(|c| !c.1)
            .map(|c| c.0.as_str())
            .collect()
    }
    fn to_json(&self) -> Value {
        Value::Array(
            self.checks
                .iter()
                .map(|(n, ok, d)| json!({"check": n, "pass": ok, "detail": d}))
                .collect(),
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    /// Before F2: HEAD's tree must equal the pin's.
    Records,
    /// After F2: HEAD may add only the input receipt directory.
    Confirm,
}

/// What a passing verification establishes, for the run's `meta.json`.
pub struct Verified {
    pub head: String,
    pub pin: String,
    pub freeze_blob: String,
    pub manifest: Value,
    pub receipt: Option<Value>,
}

/// Run every check; `Err` only on a Git failure that prevents checking.
pub fn verify(repo: &Path, pin: &str, stage: Stage) -> (Report, Option<Verified>) {
    let mut r = Report::default();
    if !is_full_sha(pin) {
        r.add("pin is a full 40-hex commit SHA", false, format!("{pin:?}"));
        return (r, None);
    }
    r.add("pin is a full 40-hex commit SHA", true, pin);
    match git_str(repo, &["cat-file", "-t", pin]) {
        Ok(t) if t == "commit" => r.add("pin names a commit", true, ""),
        Ok(t) => {
            r.add("pin names a commit", false, format!("object type {t}"));
            return (r, None);
        }
        Err(e) => {
            r.add("pin names a commit", false, e);
            return (r, None);
        }
    }
    let head = match git_str(repo, &["rev-parse", "HEAD"]) {
        Ok(h) => h,
        Err(e) => {
            r.add("HEAD resolves", false, e);
            return (r, None);
        }
    };
    match git_str(repo, &["status", "--porcelain=v1", "--untracked-files=all"]) {
        Ok(s) if s.is_empty() => r.add("tree clean, no untracked unignored files", true, ""),
        Ok(s) => r.add(
            "tree clean, no untracked unignored files",
            false,
            s.lines().take(20).collect::<Vec<_>>().join("; "),
        ),
        Err(e) => r.add("tree clean, no untracked unignored files", false, e),
    }
    match git_raw(repo, &["merge-base", "--is-ancestor", pin, "HEAD"]) {
        Ok(o) if o.status.success() => r.add("pin is an ancestor of HEAD", true, ""),
        Ok(o) => r.add(
            "pin is an ancestor of HEAD",
            false,
            format!("exit {:?}", o.status.code()),
        ),
        Err(e) => r.add("pin is an ancestor of HEAD", false, e),
    }
    let pin_tree = match tree_blobs(repo, pin) {
        Ok(t) => t,
        Err(e) => {
            r.add("pin tree readable", false, e);
            return (r, None);
        }
    };
    let head_tree = match tree_blobs(repo, "HEAD") {
        Ok(t) => t,
        Err(e) => {
            r.add("HEAD tree readable", false, e);
            return (r, None);
        }
    };
    let Some(freeze_blob) = pin_tree.get(FREEZE_PATH).cloned() else {
        r.add("pin contains freeze.json", false, FREEZE_PATH);
        return (r, None);
    };
    r.add("pin contains freeze.json", true, &freeze_blob);
    r.add(
        "freeze.json at HEAD equals the pin's",
        head_tree.get(FREEZE_PATH) == Some(&freeze_blob),
        format!("HEAD {:?}", head_tree.get(FREEZE_PATH)),
    );
    let manifest: Value = match git(repo, &["cat-file", "blob", &freeze_blob])
        .and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string()))
    {
        Ok(m) => m,
        Err(e) => {
            r.add("freeze.json parses", false, e);
            return (r, None);
        }
    };
    r.add(
        "freeze.json schema",
        manifest["schema"] == SCHEMA && manifest["incumbent"]["code_revision"] == INCUMBENT,
        format!("{}", manifest["schema"]),
    );
    // Diff from the pin.
    let changed: Vec<String> = pin_tree
        .keys()
        .chain(head_tree.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|p| pin_tree.get(*p) != head_tree.get(*p))
        .cloned()
        .collect();
    match stage {
        Stage::Records => r.add(
            "HEAD's tree equals the pin's (no change before the confirmation records)",
            changed.is_empty(),
            changed.join(", "),
        ),
        Stage::Confirm => {
            let outside: Vec<&String> = changed
                .iter()
                .filter(|p| !p.starts_with(INPUTS_DIR))
                .collect();
            r.add(
                "diff from the pin is a subset of research/archive/EXP-047/inputs/",
                outside.is_empty(),
                format!("{outside:?}"),
            );
        }
    }
    // Pinned blobs and coverage.
    let files = manifest["files"].as_object().cloned().unwrap_or_default();
    let mut wrong = Vec::new();
    for (p, b) in &files {
        if head_tree.get(p).map(String::as_str) != b.as_str() {
            wrong.push(p.clone());
        }
    }
    r.add(
        "every blob in freeze.json matches HEAD",
        !files.is_empty() && wrong.is_empty(),
        format!("{} files; mismatched {wrong:?}", files.len()),
    );
    let uncovered: Vec<&String> = head_tree
        .keys()
        .filter(|p| is_pinned(p) && !files.contains_key(*p))
        .collect();
    r.add(
        "every file under the pinned roots is in freeze.json",
        uncovered.is_empty(),
        format!("{uncovered:?}"),
    );
    // The running binary's compiled constants and scoring configuration.
    r.add(
        "compiled constants equal freeze.json's",
        manifest["constants"] == compiled_constants(),
        "",
    );
    let scoring_ok = head_tree
        .get(SCORING_PATH)
        .and_then(|b| git(repo, &["cat-file", "blob", b]).ok())
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .is_some_and(|s| s == scoring_config());
    r.add(
        "scoring.json equals the compiled scoring configuration",
        scoring_ok,
        SCORING_PATH,
    );
    // Reused Milestone 3 inputs on disk.
    let mut m3_bad = Vec::new();
    for rec in manifest["inputs"]["reused_milestone3_regression"]["records"]
        .as_array()
        .cloned()
        .unwrap_or_default()
    {
        let p = rec["path"].as_str().unwrap_or("");
        match sha256_file(&repo.join(p)) {
            Ok(h) if Some(h.as_str()) == rec["sha256"].as_str() => {}
            Ok(h) => m3_bad.push(format!("{p}: {h}")),
            Err(e) => m3_bad.push(e),
        }
    }
    r.add(
        "reused Milestone 3 inputs match their SHA-256",
        m3_bad.is_empty(),
        format!("{m3_bad:?}"),
    );
    // The confirmation input receipt.
    let mut receipt = None;
    if stage == Stage::Confirm {
        let rep = check_receipt(repo, pin, &head_tree);
        match rep {
            Ok(v) => {
                r.add("input receipt matches every confirmation input", true, "");
                receipt = Some(v);
            }
            Err(e) => r.add("input receipt matches every confirmation input", false, e),
        }
    }
    let v = r.pass().then(|| Verified {
        head,
        pin: pin.to_string(),
        freeze_blob,
        manifest,
        receipt,
    });
    (r, v)
}

fn check_receipt(
    repo: &Path,
    pin: &str,
    head_tree: &BTreeMap<String, String>,
) -> Result<Value, String> {
    let rc: Value = serde_json::from_slice(
        &std::fs::read(repo.join(RECEIPT_PATH)).map_err(|e| format!("{RECEIPT_PATH}: {e}"))?,
    )
    .map_err(|e| format!("{RECEIPT_PATH}: {e}"))?;
    if !head_tree.contains_key(RECEIPT_PATH) {
        return Err(format!("{RECEIPT_PATH} is not committed"));
    }
    if rc["schema"] != RECEIPT_SCHEMA {
        return Err(format!("receipt schema {}", rc["schema"]));
    }
    if rc["pin"].as_str() != Some(pin) {
        return Err(format!("receipt pin {} is not {pin}", rc["pin"]));
    }
    let listed = rc["files"]
        .as_object()
        .ok_or("receipt has no files map")?
        .clone();
    let expected: BTreeSet<String> = crate::qualify::SCALES
        .iter()
        .map(|&n| confirmation_record(n))
        .collect();
    let names: BTreeSet<String> = listed.keys().cloned().collect();
    if names != expected {
        return Err(format!("receipt lists {names:?}, expected {expected:?}"));
    }
    let committed: BTreeSet<String> = head_tree
        .keys()
        .filter_map(|p| p.strip_prefix(INPUTS_DIR))
        .filter(|p| *p != "receipt.json")
        .map(str::to_string)
        .collect();
    if committed != expected {
        return Err(format!(
            "inputs/ holds {committed:?} besides receipt.json, expected exactly {expected:?}"
        ));
    }
    for (name, e) in &listed {
        let want = e["sha256"].as_str().ok_or(format!("{name}: no sha256"))?;
        let got = sha256_file(&repo.join(INPUTS_DIR).join(name))?;
        if got != want {
            return Err(format!(
                "{name}: SHA-256 {got} differs from the receipt's {want}"
            ));
        }
        if e["live_digest"]
            .as_str()
            .is_none_or(|d| !d.starts_with("0x"))
        {
            return Err(format!("{name}: no live end digest in the receipt"));
        }
    }
    Ok(rc)
}

/// The `exp047` object a confirmatory run writes into its `meta.json`.
pub fn run_meta(v: &Verified, stage: Stage) -> Value {
    json!({
        "confirmatory": true,
        "stage": format!("{stage:?}").to_lowercase(),
        "head": v.head,
        "pin": v.pin,
        "incumbent": INCUMBENT,
        "freeze_json_blob": v.freeze_blob,
        "blobs": v.manifest["files"],
        "receipt": v.receipt,
    })
}

/// Analyzer guard (protocol "Freeze" step 5): `Ok(None)` if `meta` marks
/// no confirmatory run, `Ok(Some(pin))` if it does and its pin and blobs
/// match the pin's `freeze.json`, `Err` otherwise.
pub fn check_run_meta(repo: &Path, meta: &Value) -> Result<Option<String>, String> {
    let e = &meta["exp047"];
    if e.is_null() {
        return Ok(None);
    }
    if e["confirmatory"] != true {
        return Err("meta.json exp047 present but not marked confirmatory".into());
    }
    let pin = e["pin"].as_str().unwrap_or("");
    if !is_full_sha(pin) {
        return Err(format!("meta.json pin {pin:?} is not a full SHA"));
    }
    let tree = tree_blobs(repo, pin)?;
    let blob = tree
        .get(FREEZE_PATH)
        .ok_or_else(|| format!("pin {pin} has no {FREEZE_PATH}"))?;
    if e["freeze_json_blob"].as_str() != Some(blob.as_str()) {
        return Err(format!(
            "meta.json freeze.json blob {} is not the pin's {blob}",
            e["freeze_json_blob"]
        ));
    }
    let man: Value = serde_json::from_slice(&git(repo, &["cat-file", "blob", blob])?)
        .map_err(|e| e.to_string())?;
    if e["blobs"] != man["files"] {
        return Err("meta.json blobs differ from the pin's freeze.json".into());
    }
    if e["incumbent"] != man["incumbent"]["code_revision"] {
        return Err("meta.json incumbent differs from freeze.json".into());
    }
    if man["constants"] != compiled_constants() {
        return Err("this analyzer's compiled constants differ from the pin's freeze.json".into());
    }
    Ok(Some(pin.to_string()))
}

/// Repository root containing `start`.
pub fn repo_root(start: &Path) -> Result<PathBuf, String> {
    Ok(PathBuf::from(git_str(
        start,
        &["rev-parse", "--show-toplevel"],
    )?))
}

/// Write `inputs/receipt.json` for the three confirmation records (before
/// F2): the pin must pass every check except a clean tree, and the only
/// changes may be the new, untracked inputs directory. Each record's live
/// end digest comes from `<record>.live.json`, which is removed once read.
pub fn write_receipt(
    repo: &Path,
    pin: &str,
    binaries: &str,
    started: &str,
) -> Result<PathBuf, String> {
    let (rep, _) = verify(repo, pin, Stage::Records);
    let blocking: Vec<&str> = rep
        .checks
        .iter()
        .filter(|c| !c.1 && c.0 != "tree clean, no untracked unignored files")
        .map(|c| c.0.as_str())
        .collect();
    if !blocking.is_empty() {
        return Err(format!("pin checks failed: {blocking:?}"));
    }
    let dirty = git_str(repo, &["status", "--porcelain=v1", "--untracked-files=all"])?;
    let outside: Vec<&str> = dirty
        .lines()
        .map(|l| l.get(3..).unwrap_or(""))
        .filter(|p| !p.starts_with(INPUTS_DIR))
        .collect();
    if !outside.is_empty() {
        return Err(format!("changes outside inputs/: {outside:?}"));
    }
    // Whether each record replays to the same end state as its Stage 1
    // development counterpart: the fixture seed and edit schedule are fixed,
    // so a record whose batches are all one step can be identical in
    // content (reported, not corrected).
    let dev: Value = std::fs::read_to_string(repo.join(DEV_LONG_DIGESTS))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    let mut files = Map::new();
    let mut live_files = Vec::new();
    for &n in &crate::qualify::SCALES {
        let name = confirmation_record(n);
        let p = repo.join(INPUTS_DIR).join(&name);
        let sha = sha256_file(&p)?;
        let lp = repo.join(INPUTS_DIR).join(format!("{name}.live.json"));
        let live: Value = std::fs::read_to_string(&lp)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .ok_or_else(|| format!("{name}: no live digest file"))?;
        if live["digest"].as_str().is_none_or(|d| !d.starts_with("0x")) {
            return Err(format!("{name}: live digest file has no digest"));
        }
        live_files.push(lp);
        let dev_end = dev[n.to_string()]["end_digests"]
            .as_array()
            .and_then(|a| a.iter().find(|d| d["run"] == "primary"))
            .cloned();
        let same = dev_end
            .as_ref()
            .map(|d| d["digest"] == live["digest"] && d["tick"] == live["tick"]);
        files.insert(
            name,
            json!({"sha256": sha, "bytes": std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0),
                "tracers": n, "live_digest": live["digest"], "live_tick": live["tick"],
                "multi_step_frames": live.get("multi_step_frames"),
                "same_end_state_as_development_record": same}),
        );
    }
    let mut bins = Map::new();
    for b in binaries.split(',').filter(|b| !b.is_empty()) {
        bins.insert(b.to_string(), json!(sha256_file(Path::new(b))?));
    }
    let v = json!({
        "schema": RECEIPT_SCHEMA,
        "experiment": "EXP-047",
        "pin": pin,
        "incumbent": INCUMBENT,
        "started": started,
        "written_unix_s": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        "files": files,
        "binaries_sha256": bins,
        "note": "Generated blind after F1 by qualify-4a.ps1 -Step confirm-records; no seek and no analyzer ran, and the recording runs' frame data was deleted unread.",
    });
    let out = repo.join(RECEIPT_PATH);
    write_json(&out, &v)?;
    for lp in live_files {
        std::fs::remove_file(&lp).map_err(|e| format!("{}: {e}", lp.display()))?;
    }
    Ok(out)
}

// ---------------------------------------------------------------- CLI

fn write_json(path: &Path, v: &Value) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let mut s = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    s.push('\n');
    std::fs::write(path, s).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn run(args: &[String]) -> ExitCode {
    let usage = "cosmos-bench freeze scoring [--out PATH]\n\
                 cosmos-bench freeze write [--out PATH]\n\
                 cosmos-bench freeze verify --pin SHA --stage records|confirm [--meta-out PATH] [--repo DIR]\n\
                 cosmos-bench freeze receipt --pin SHA --binaries A,B [--started T] [--repo DIR]\n\
                 cosmos-bench freeze live --trial RUN.json --out LIVE.json";
    let mut out: Option<PathBuf> = None;
    let mut pin = String::new();
    let mut stage = None;
    let mut meta_out: Option<PathBuf> = None;
    let mut repo = PathBuf::from(".");
    let mut binaries = String::new();
    let mut started = String::new();
    let mut trial: Option<PathBuf> = None;
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().unwrap_or_default();
        match a.as_str() {
            "--out" => out = Some(PathBuf::from(val())),
            "--pin" => pin = val(),
            "--stage" => {
                stage = match val().as_str() {
                    "records" => Some(Stage::Records),
                    "confirm" => Some(Stage::Confirm),
                    s => {
                        eprintln!("unknown stage {s:?}\n{usage}");
                        return ExitCode::from(2);
                    }
                }
            }
            "--meta-out" => meta_out = Some(PathBuf::from(val())),
            "--repo" => repo = PathBuf::from(val()),
            "--binaries" => binaries = val(),
            "--started" => started = val(),
            "--trial" => trial = Some(PathBuf::from(val())),
            other => {
                eprintln!("unknown argument {other}\n{usage}");
                return ExitCode::from(2);
            }
        }
    }
    let repo = match repo_root(&repo) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let fail = |e: String| {
        eprintln!("freeze: {e}");
        ExitCode::from(2)
    };
    match args.first().map(String::as_str) {
        Some("scoring") => {
            let v = scoring_config();
            match out {
                Some(p) => match write_json(&p, &v) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(e) => fail(e),
                },
                None => {
                    println!("{}", serde_json::to_string_pretty(&v).unwrap());
                    ExitCode::SUCCESS
                }
            }
        }
        Some("write") => {
            let extra = match archived_extra(&repo) {
                Ok(x) => x,
                Err(e) => return fail(e),
            };
            match build_manifest(&repo, extra) {
                Ok(m) => {
                    let p = out.unwrap_or_else(|| repo.join(FREEZE_PATH));
                    match write_json(&p, &m) {
                        Ok(()) => {
                            println!(
                                "wrote {} ({} pinned files)",
                                p.display(),
                                m["files"].as_object().map_or(0, |f| f.len())
                            );
                            ExitCode::SUCCESS
                        }
                        Err(e) => fail(e),
                    }
                }
                Err(e) => fail(e),
            }
        }
        Some("verify") => {
            let Some(stage) = stage else {
                eprintln!("--stage is required\n{usage}");
                return ExitCode::from(2);
            };
            let (rep, ok) = verify(&repo, &pin, stage);
            for (n, pass, d) in &rep.checks {
                println!(
                    "{} {n}{}",
                    if *pass { "PASS" } else { "FAIL" },
                    if d.is_empty() {
                        String::new()
                    } else {
                        format!(" — {d}")
                    }
                );
            }
            let summary = json!({"pin": pin, "stage": format!("{stage:?}"), "pass": rep.pass(), "checks": rep.to_json()});
            if let Some(p) = &meta_out {
                let v = match &ok {
                    Some(v) => json!({"exp047": run_meta(v, stage), "freeze_verify": summary}),
                    None => json!({"freeze_verify": summary}),
                };
                if let Err(e) = write_json(p, &v) {
                    return fail(e);
                }
            }
            if rep.pass() {
                println!("freeze verify: PASS ({} checks)", rep.checks.len());
                ExitCode::SUCCESS
            } else {
                println!("freeze verify: FAIL ({:?})", rep.failed());
                ExitCode::FAILURE
            }
        }
        Some("live") => {
            // Only the primary run's end digest leaves the recording run's
            // trial file (confirmation records: no frame data is read out).
            let (Some(t), Some(o)) = (trial, out) else {
                eprintln!("{usage}");
                return ExitCode::from(2);
            };
            let v: Value = match std::fs::read(&t)
                .map_err(|e| e.to_string())
                .and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string()))
            {
                Ok(v) => v,
                Err(e) => return fail(format!("{}: {e}", t.display())),
            };
            let Some(d) = v["end_digests"]
                .as_array()
                .and_then(|a| a.iter().find(|d| d["run"] == "primary"))
            else {
                return fail(format!("{}: no primary end digest", t.display()));
            };
            match write_json(&o, &json!({"digest": d["digest"], "tick": d["tick"]})) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => fail(e),
            }
        }
        Some("receipt") => match write_receipt(&repo, &pin, &binaries, &started) {
            Ok(p) => {
                println!("wrote {}", p.display());
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        },
        _ => {
            eprintln!("{usage}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests;
