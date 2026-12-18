//! Hardware, toolchain and source metadata recorded with every baseline.

use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Serialize, Deserialize)]
pub struct Metadata {
    pub git_commit: String,
    pub git_dirty: bool,
    pub rustc: String,
    pub build_profile: String,
    pub target: String,
    pub cpu: String,
    pub logical_cpus: usize,
    pub gpu: String,
    pub gpu_driver: String,
    pub os: String,
    pub timestamp_unix_s: u64,
}

fn cmd(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (!s.is_empty()).then_some(s)
}

#[cfg(windows)]
fn cim(class: &str, prop: &str) -> Option<String> {
    let script =
        format!("(Get-CimInstance {class} | Select-Object -ExpandProperty {prop}) -join '; '");
    cmd(
        "powershell",
        &["-NoProfile", "-NonInteractive", "-Command", &script],
    )
}

#[cfg(windows)]
fn platform() -> (String, String, String, String) {
    let cpu = cim("Win32_Processor", "Name").unwrap_or_else(|| "unknown".into());
    let gpu = cim("Win32_VideoController", "Name").unwrap_or_else(|| "unknown".into());
    let drv = cmd(
        "nvidia-smi",
        &["--query-gpu=driver_version", "--format=csv,noheader"],
    )
    .or_else(|| cim("Win32_VideoController", "DriverVersion"))
    .unwrap_or_else(|| "unknown".into());
    let os = match (
        cim("Win32_OperatingSystem", "Caption"),
        cim("Win32_OperatingSystem", "Version"),
    ) {
        (Some(c), Some(v)) => format!("{c} {v}"),
        _ => "Windows (unknown version)".into(),
    };
    (cpu, gpu, drv, os)
}

#[cfg(not(windows))]
fn platform() -> (String, String, String, String) {
    let cpu = cmd("sysctl", &["-n", "machdep.cpu.brand_string"])
        .or_else(|| {
            std::fs::read_to_string("/proc/cpuinfo").ok().and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("model name"))
                    .and_then(|l| l.split(':').nth(1))
                    .map(|x| x.trim().to_string())
            })
        })
        .unwrap_or_else(|| "unknown".into());
    let os = cmd("uname", &["-srm"]).unwrap_or_else(|| std::env::consts::OS.into());
    (cpu, "unknown".into(), "unknown".into(), os)
}

pub fn collect() -> Metadata {
    let (cpu, gpu, gpu_driver, os) = platform();
    Metadata {
        git_commit: cmd("git", &["rev-parse", "HEAD"]).unwrap_or_else(|| "unknown".into()),
        git_dirty: cmd("git", &["status", "--porcelain"]).is_some(),
        rustc: env!("COSMOS_RUSTC_VERSION").into(),
        build_profile: env!("COSMOS_BUILD_PROFILE").into(),
        target: format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS),
        cpu,
        logical_cpus: std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(0),
        gpu,
        gpu_driver,
        os,
        timestamp_unix_s: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    }
}
