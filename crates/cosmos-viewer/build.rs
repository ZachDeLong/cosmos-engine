//! Builds the source revision into the viewer, for its run files and benchmark
//! reports. A downloaded program has no repository to ask.

use std::path::{Path, PathBuf};
use std::process::Command;

/// What the program is built from. A change elsewhere, such as in the
/// documentation, does not make it a different program.
const SOURCES: [&str; 6] = [
    "crates",
    "shaders",
    ".cargo",
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
];

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // Without optional locks, `git status` does not rewrite the index.
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("--no-optional-locks")
            .args(args)
            .current_dir(&root)
            .output()
            .ok()
            .filter(|o| o.status.success())?;
        Some(String::from_utf8(out.stdout).ok()?.trim().to_string())
    };
    // A copy without its own repository may lie inside another one.
    let own = git(&["rev-parse", "--show-prefix"]).is_some_and(|p| p.is_empty());
    let describe = || git(&["describe", "--always", "--abbrev=12"]).filter(|s| !s.is_empty());
    let revision = own.then(describe).flatten().map(|name| {
        let status = [&["status", "--porcelain", "--"][..], &SOURCES].concat();
        // If git cannot tell, do not call it clean.
        match git(&status).as_deref() {
            Some("") => name,
            _ => format!("{name}-dirty"),
        }
    });
    let revision = revision.unwrap_or_else(|| "unknown".into());
    println!("cargo::rustc-env=COSMOS_REVISION={revision}");
    let commit = own.then(|| git(&["rev-parse", "HEAD"])).flatten();
    let commit = commit.unwrap_or_else(|| "unknown".into());
    println!("cargo::rustc-env=COSMOS_COMMIT={commit}");

    // Ask again after a source change, commit or checkout. A path that does not
    // exist would make every build ask again.
    let watch = |path: PathBuf| {
        if path.exists() {
            println!("cargo::rerun-if-changed={}", path.display());
        }
    };
    println!("cargo::rerun-if-changed=build.rs");
    for source in SOURCES {
        watch(root.join(source));
    }
    let branch = git(&["symbolic-ref", "-q", "HEAD"]);
    let names = ["HEAD", "logs/HEAD", "packed-refs"];
    for name in names.into_iter().chain(branch.as_deref()) {
        if own && let Some(path) = git(&["rev-parse", "--git-path", name]) {
            watch(root.join(path));
        }
    }
}
