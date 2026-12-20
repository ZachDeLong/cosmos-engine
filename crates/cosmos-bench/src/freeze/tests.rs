//! Tamper tests for the EXP-047 freeze checks, on a throwaway Git
//! repository built in the system temp directory (never this checkout).

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

struct TempRepo {
    dir: PathBuf,
}

impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl TempRepo {
    fn git(&self, args: &[&str]) -> String {
        let o = Command::new("git")
            .arg("-C")
            .arg(&self.dir)
            .args([
                "-c",
                "user.name=freeze-test",
                "-c",
                "user.email=freeze-test@invalid",
            ])
            .args(args)
            .output()
            .expect("git");
        assert!(
            o.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    }
    fn write(&self, rel: &str, bytes: &[u8]) {
        let p = self.dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }
    fn commit(&self, msg: &str) -> String {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", msg]);
        self.git(&["rev-parse", "HEAD"])
    }
    fn verify(&self, pin: &str, stage: Stage) -> Report {
        verify(&self.dir, pin, stage).0
    }
}

fn sha_hex(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// A repository with the pinned layout, committed as F1; returns it and
/// the pin.
fn frozen_repo() -> (TempRepo, String) {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "cosmos-freeze-test-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let r = TempRepo { dir };
    r.git(&["init", "-q", "-b", "main"]);
    r.git(&["config", "core.autocrlf", "false"]);
    r.write("Cargo.toml", b"[workspace]\n");
    r.write("Cargo.lock", b"# lock\n");
    r.write("crates/cosmos-gpu/src/ring.rs", b"// release candidate\n");
    r.write(
        "crates/cosmos-bench/src/qualify_analyze.rs",
        b"// evaluator\n",
    );
    r.write("scripts/qualify-4a.ps1", b"# runner\n");
    r.write("scripts/exp047_stage1_select.py", b"# selection\n");
    r.write("README.md", b"unpinned\n");
    let mut scoring = serde_json::to_string_pretty(&scoring_config()).unwrap();
    scoring.push('\n');
    r.write(SCORING_PATH, scoring.as_bytes());
    let mut sums = String::new();
    for &(path, name, n) in M3_INPUTS {
        let bytes = format!("record {n}").into_bytes();
        r.write(path, &bytes);
        sums.push_str(&format!("{}  {name}\n", sha_hex(&bytes)));
    }
    r.write("research/archive/EXP-045/SHA256SUMS.txt", sums.as_bytes());
    r.commit("base");
    r.git(&["add", "-A"]);
    let m = build_manifest(&r.dir, json!({})).expect("manifest");
    write_json(&r.dir.join(FREEZE_PATH), &m).unwrap();
    let pin = r.commit("F1");
    (r, pin)
}

/// Add the three confirmation records and their receipt as F2.
fn add_inputs(r: &TempRepo, pin: &str) -> String {
    for &n in &crate::qualify::SCALES {
        let name = confirmation_record(n);
        r.write(
            &format!("{INPUTS_DIR}{name}"),
            format!("long {n}").as_bytes(),
        );
        r.write(
            &format!("{INPUTS_DIR}{name}.live.json"),
            format!("{{\"digest\": \"0x{n:016x}\", \"tick\": 23000}}").as_bytes(),
        );
    }
    write_receipt(&r.dir, pin, "", "test").expect("receipt");
    r.commit("F2")
}

fn failed(rep: &Report) -> Vec<String> {
    rep.failed().into_iter().map(str::to_string).collect()
}

#[test]
fn pin_passes_and_receipt_confirms() {
    let (r, pin) = frozen_repo();
    let rep = r.verify(&pin, Stage::Records);
    assert!(rep.pass(), "{:?}", failed(&rep));
    // The manifest pins the evaluator, runner and selection script, and
    // leaves unpinned paths out.
    let m: Value =
        serde_json::from_slice(&std::fs::read(r.dir.join(FREEZE_PATH)).unwrap()).unwrap();
    for p in [
        "crates/cosmos-bench/src/qualify_analyze.rs",
        "scripts/qualify-4a.ps1",
        "scripts/exp047_stage1_select.py",
        SCORING_PATH,
    ] {
        assert!(m["files"][p].is_string(), "{p} not pinned");
    }
    assert!(m["files"]["README.md"].is_null());
    add_inputs(&r, &pin);
    let rep = r.verify(&pin, Stage::Confirm);
    assert!(rep.pass(), "{:?}", failed(&rep));
    // Records stage no longer holds once inputs exist.
    assert!(!r.verify(&pin, Stage::Records).pass());
    // The live digest side files are gone.
    assert!(
        !r.dir
            .join(INPUTS_DIR)
            .join(format!("{}.live.json", confirmation_record(10_000)))
            .exists()
    );
}

#[test]
fn rejects_incorrect_pins() {
    let (r, pin) = frozen_repo();
    let parent = r.git(&["rev-parse", "HEAD~1"]);
    // Short, uppercase, malformed and unknown SHAs.
    for bad in [
        &pin[..12],
        &pin.to_uppercase(),
        "not-a-sha",
        "0123456789abcdef0123456789abcdef01234567",
    ] {
        assert!(!r.verify(bad, Stage::Records).pass(), "accepted pin {bad}");
    }
    // The commit before F1 has no freeze.json.
    let rep = r.verify(&parent, Stage::Records);
    assert!(failed(&rep).contains(&"pin contains freeze.json".to_string()));
    // A commit that is not an ancestor of HEAD.
    r.git(&["checkout", "-q", "-b", "side", "HEAD~1"]);
    r.write("scripts/qualify-4a.ps1", b"# other runner\n");
    r.git(&["add", "-A"]);
    let m = build_manifest(&r.dir, json!({})).unwrap();
    write_json(&r.dir.join(FREEZE_PATH), &m).unwrap();
    let side = r.commit("side F1");
    r.git(&["checkout", "-q", "main"]);
    let rep = r.verify(&side, Stage::Records);
    assert!(failed(&rep).contains(&"pin is an ancestor of HEAD".to_string()));
    // A tree object is not a commit.
    let tree = r.git(&["rev-parse", "HEAD^{tree}"]);
    assert!(!r.verify(&tree, Stage::Records).pass());
}

#[test]
fn rejects_altered_source_and_evaluator() {
    let (r, pin) = frozen_repo();
    // Uncommitted edit to the evaluator.
    r.write(
        "crates/cosmos-bench/src/qualify_analyze.rs",
        b"// tuned evaluator\n",
    );
    let rep = r.verify(&pin, Stage::Records);
    assert!(failed(&rep).contains(&"tree clean, no untracked unignored files".to_string()));
    // Committed edit to the evaluator after the pin.
    r.commit("tune evaluator");
    for stage in [Stage::Records, Stage::Confirm] {
        let f = failed(&r.verify(&pin, stage));
        assert!(
            f.contains(&"every blob in freeze.json matches HEAD".to_string()),
            "{f:?}"
        );
    }
    let f = failed(&r.verify(&pin, Stage::Confirm));
    assert!(f.contains(
        &"diff from the pin is a subset of research/archive/EXP-047/inputs/".to_string()
    ));
    // Even together with valid inputs.
    let (r, pin) = frozen_repo();
    r.write(
        "crates/cosmos-gpu/src/ring.rs",
        b"// altered release candidate\n",
    );
    r.commit("alter candidate");
    for &n in &crate::qualify::SCALES {
        let name = confirmation_record(n);
        r.write(&format!("{INPUTS_DIR}{name}"), b"x");
    }
    let f = failed(&r.verify(&pin, Stage::Confirm));
    assert!(f.contains(&"every blob in freeze.json matches HEAD".to_string()));
}

#[test]
fn rejects_added_files_and_untracked_files() {
    let (r, pin) = frozen_repo();
    r.write("crates/cosmos-gpu/src/extra.rs", b"// new module\n");
    assert!(
        failed(&r.verify(&pin, Stage::Records))
            .contains(&"tree clean, no untracked unignored files".to_string())
    );
    r.commit("add module");
    let f = failed(&r.verify(&pin, Stage::Confirm));
    assert!(f.contains(&"every file under the pinned roots is in freeze.json".to_string()));
    // An unpinned file outside inputs/ still breaks the diff rule.
    let (r, pin) = frozen_repo();
    r.write("README.md", b"edited\n");
    r.commit("readme");
    let f = failed(&r.verify(&pin, Stage::Confirm));
    assert!(f.contains(
        &"diff from the pin is a subset of research/archive/EXP-047/inputs/".to_string()
    ));
}

#[test]
fn rejects_edited_freeze_and_scoring() {
    let (r, pin) = frozen_repo();
    let mut m: Value =
        serde_json::from_slice(&std::fs::read(r.dir.join(FREEZE_PATH)).unwrap()).unwrap();
    m["files"]["crates/cosmos-gpu/src/ring.rs"] = json!("0000000000000000000000000000000000000000");
    write_json(&r.dir.join(FREEZE_PATH), &m).unwrap();
    r.commit("edit manifest");
    let f = failed(&r.verify(&pin, Stage::Confirm));
    assert!(f.contains(&"freeze.json at HEAD equals the pin's".to_string()));
    // A scoring change re-pinned in a new manifest is still not the pin.
    let (r, pin) = frozen_repo();
    let mut s = scoring_config();
    s["thresholds"]["K1_seek_frame_p95_ms"] = json!(40.0);
    write_json(&r.dir.join(SCORING_PATH), &s).unwrap();
    r.commit("relax K1");
    let f = failed(&r.verify(&pin, Stage::Confirm));
    assert!(f.contains(&"scoring.json equals the compiled scoring configuration".to_string()));
    assert!(f.contains(&"every blob in freeze.json matches HEAD".to_string()));
    // The manifest refuses a scoring file that differs from the code.
    let (r, _) = frozen_repo();
    write_json(&r.dir.join(SCORING_PATH), &s).unwrap();
    r.git(&["add", "-A"]);
    assert!(build_manifest(&r.dir, json!({})).is_err());
}

#[test]
fn rejects_corrupted_receipts_and_inputs() {
    // A record altered after its receipt.
    let (r, pin) = frozen_repo();
    add_inputs(&r, &pin);
    r.write(
        &format!("{INPUTS_DIR}{}", confirmation_record(100_000)),
        b"long 100000!",
    );
    r.commit("alter record");
    let f = failed(&r.verify(&pin, Stage::Confirm));
    assert_eq!(
        f,
        vec!["input receipt matches every confirmation input".to_string()]
    );
    // A receipt hash edited.
    let (r, pin) = frozen_repo();
    add_inputs(&r, &pin);
    let mut rc: Value =
        serde_json::from_slice(&std::fs::read(r.dir.join(RECEIPT_PATH)).unwrap()).unwrap();
    rc["files"][confirmation_record(10_000)]["sha256"] = json!(sha_hex(b"other"));
    write_json(&r.dir.join(RECEIPT_PATH), &rc).unwrap();
    r.commit("edit receipt");
    assert!(!r.verify(&pin, Stage::Confirm).pass());
    // A receipt naming another pin.
    let (r, pin) = frozen_repo();
    add_inputs(&r, &pin);
    let mut rc: Value =
        serde_json::from_slice(&std::fs::read(r.dir.join(RECEIPT_PATH)).unwrap()).unwrap();
    rc["pin"] = json!("0123456789abcdef0123456789abcdef01234567");
    write_json(&r.dir.join(RECEIPT_PATH), &rc).unwrap();
    r.commit("repin receipt");
    assert!(!r.verify(&pin, Stage::Confirm).pass());
    // An extra file and a missing record.
    let (r, pin) = frozen_repo();
    add_inputs(&r, &pin);
    r.write(&format!("{INPUTS_DIR}notes.txt"), b"x");
    r.commit("extra");
    assert!(!r.verify(&pin, Stage::Confirm).pass());
    let (r, pin) = frozen_repo();
    add_inputs(&r, &pin);
    r.git(&[
        "rm",
        "-q",
        &format!("{INPUTS_DIR}{}", confirmation_record(1_000_000)),
    ]);
    r.commit("drop record");
    assert!(!r.verify(&pin, Stage::Confirm).pass());
    // No receipt at all.
    let (r, pin) = frozen_repo();
    for &n in &crate::qualify::SCALES {
        r.write(&format!("{INPUTS_DIR}{}", confirmation_record(n)), b"x");
    }
    r.commit("inputs without receipt");
    assert!(!r.verify(&pin, Stage::Confirm).pass());
    // A reused Milestone 3 input altered (pinned blob and SHA-256).
    let (r, pin) = frozen_repo();
    r.write(M3_INPUTS[0].0, b"record 10000 altered");
    r.commit("alter m3");
    let f = failed(&r.verify(&pin, Stage::Confirm));
    assert!(f.contains(&"reused Milestone 3 inputs match their SHA-256".to_string()));
    // The receipt step refuses changes outside inputs/.
    let (r, pin) = frozen_repo();
    r.write("scripts/qualify-4a.ps1", b"# edited\n");
    for &n in &crate::qualify::SCALES {
        let name = confirmation_record(n);
        r.write(&format!("{INPUTS_DIR}{name}"), b"x");
        r.write(
            &format!("{INPUTS_DIR}{name}.live.json"),
            b"{\"digest\":\"0x1\",\"tick\":1}",
        );
    }
    assert!(write_receipt(&r.dir, &pin, "", "test").is_err());
}

#[test]
fn analyzer_meta_guard() {
    let (r, pin) = frozen_repo();
    add_inputs(&r, &pin);
    let (rep, v) = verify(&r.dir, &pin, Stage::Confirm);
    assert!(rep.pass());
    let meta = json!({"exp047": run_meta(&v.unwrap(), Stage::Confirm)});
    assert_eq!(check_run_meta(&r.dir, &meta), Ok(Some(pin.clone())));
    // Not confirmatory: scored as before.
    assert_eq!(check_run_meta(&r.dir, &json!({"revision": "x"})), Ok(None));
    // Altered blobs, pin or freeze blob are refused.
    let mut m = meta.clone();
    m["exp047"]["blobs"]["crates/cosmos-gpu/src/ring.rs"] = json!("0".repeat(40));
    assert!(check_run_meta(&r.dir, &m).is_err());
    let mut m = meta.clone();
    m["exp047"]["pin"] = json!(r.git(&["rev-parse", "HEAD~2"]));
    assert!(check_run_meta(&r.dir, &m).is_err());
    let mut m = meta.clone();
    m["exp047"]["freeze_json_blob"] = json!("0".repeat(40));
    assert!(check_run_meta(&r.dir, &m).is_err());
    let mut m = meta;
    m["exp047"]["confirmatory"] = json!(false);
    assert!(check_run_meta(&r.dir, &m).is_err());
}
