//! Phase 0B: GPU feasibility measurements against the CPU f64 reference.
//!
//! ```text
//! cargo run --release -p cosmos-bench -- gpu [--out baselines/phase0b.json]
//! ```

use crate::metadata::{self, Metadata};
use cosmos_core::hash::StableHasher;
use cosmos_core::{Softening, Vec3, scenario};
use cosmos_gpu::GpuContext;
use cosmos_gpu::kernels::{TILE, Vec4Buffer, launch_all_pairs, launch_grid_pattern, upload_bodies};
use cosmos_gpu::render::{DRAW_SPV, PointRenderer, SharedAllocation, render_offscreen};
use cosmos_reference::forces::accel_on_targets;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

const NS: [usize; 5] = [1024, 4096, 16384, 65536, 262144];
const SEED: u64 = 20261217;
const EPS: f64 = 1.0 / 128.0;
/// CPU f64 targets checked per N (evenly spaced), all sources each.
const SAMPLE_TARGETS: usize = 2048;
/// Kernel launches inside one device-timing window, and windows per N.
const LAUNCHES: usize = 20;
const WINDOWS: usize = 5;
/// Conventional flop count per pair interaction for N-body kernels.
const FLOPS_PER_PAIR: f64 = 20.0;

#[derive(Serialize, Deserialize)]
pub struct GpuBaseline {
    pub schema: String,
    pub metadata: Metadata,
    pub adapter: String,
    pub backend: String,
    pub shader_spirv_fnv1a: String,
    pub shared_draw: SharedDraw,
    pub forces: Vec<ForceRow>,
    pub notes: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub struct SharedDraw {
    pub pass: bool,
    pub points: usize,
    pub image: String,
    pub wrong_pixels: usize,
    pub allocation_offset: u64,
    pub allocation_size: u64,
    pub offset_alignment: u64,
    pub buffers_created_by_handover: i64,
    pub steady_state_bytes_host_to_device: u64,
    pub steady_state_bytes_device_to_host: u64,
}

#[derive(Serialize, Deserialize)]
pub struct ForceRow {
    pub n: usize,
    pub softening_eps: f64,
    pub tile: u32,
    pub targets_checked: usize,
    pub max_rel_err: f64,
    pub p99_rel_err: f64,
    pub median_rel_err: f64,
    /// Median device time per launch over `WINDOWS` windows of `LAUNCHES`.
    pub device_ms_per_eval: f64,
    pub device_window_samples_ms: Vec<f64>,
    /// Host wall time per launch including submission and a final sync.
    pub wall_ms_per_eval: f64,
    pub pair_interactions_per_s: f64,
    pub gflops_at_20_per_pair: f64,
    /// Upload of f32 (x, y, z, m), done once.
    pub upload_bytes: u64,
    /// Validation read-back of accelerations, done once.
    pub readback_bytes: u64,
    /// Modelled global-memory loads per launch: each workgroup streams all
    /// source records once through shared memory.
    pub modelled_global_load_bytes: u64,
    /// Single-thread CPU f64 pairwise time for the same N, measured here
    /// when cheap (N ≤ 16384), otherwise extrapolated from 3.1 ns/pair.
    pub cpu_ms_per_eval: f64,
    pub cpu_time_measured: bool,
}

fn fnv(bytes: &[u8]) -> String {
    let mut h = StableHasher::default();
    h.bytes(bytes);
    format!("{:016x}", h.finish())
}

fn shared_draw(ctx: &GpuContext) -> SharedDraw {
    const W: u32 = 256;
    const H: u32 = 256;
    const COLS: u32 = 32;
    const SPACING: u32 = 8;
    let n = 1000usize;
    // Padding first so the pattern sits at a non-zero offset in a pooled buffer.
    let _pad = Vec4Buffer::empty(&ctx.client, 3);
    let buf = Vec4Buffer::empty(&ctx.client, n);
    launch_grid_pattern(&ctx.client, &buf, COLS, SPACING, W, H);
    // CubeCL allocates lazily at first flush; finish compute before counting.
    cubecl::future::block_on(ctx.client.sync()).expect("sync");
    let before = ctx.device.get_internal_counters().hal.buffers.read();
    let alloc = SharedAllocation::of(ctx, &buf);
    let after = ctx.device.get_internal_counters().hal.buffers.read();
    let (offset, size) = (alloc.offset(), alloc.size());
    drop(alloc);
    let renderer = PointRenderer::new(&ctx.device);
    let image = render_offscreen(ctx, &renderer, &buf, W, H);
    let mut wrong = 0;
    for p in 0..(W * H) as usize {
        let (x, y) = (p as u32 % W, p as u32 / W);
        let on_grid = x % SPACING == SPACING / 2
            && y % SPACING == SPACING / 2
            && (y / SPACING) * COLS + x / SPACING < n as u32;
        if (image[p * 4] > 127) != on_grid {
            wrong += 1;
        }
    }
    SharedDraw {
        pass: wrong == 0 && after == before && offset > 0,
        points: n,
        image: format!("{W}x{H} RGBA8, 1 px points on an {SPACING}-px grid"),
        wrong_pixels: wrong,
        allocation_offset: offset,
        allocation_size: size,
        offset_alignment: ctx.device.limits().min_storage_buffer_offset_alignment as u64,
        buffers_created_by_handover: (after - before) as i64,
        steady_state_bytes_host_to_device: 0,
        steady_state_bytes_device_to_host: 0,
    }
}

fn percentile(sorted: &[f64], q: f64) -> f64 {
    let i = ((sorted.len() as f64 * q).ceil() as usize).clamp(1, sorted.len()) - 1;
    sorted[i]
}

fn force_row(ctx: &GpuContext, n: usize) -> ForceRow {
    let sc = scenario::plummer(n, SEED, Softening::Plummer { eps: EPS });
    let m = &sc.state.massive;
    let pos = upload_bodies(&ctx.client, m, Vec3::ZERO);
    let acc = Vec4Buffer::empty(&ctx.client, n);

    // Accuracy on evenly spaced targets.
    launch_all_pairs(&ctx.client, &pos, &acc, &sc.force);
    let g = acc.read(&ctx.client);
    let k = SAMPLE_TARGETS.min(n);
    let targets: Vec<usize> = (0..k).map(|t| t * n / k).collect();
    let cpu = accel_on_targets(m, &targets, &sc.force);
    let mut errs: Vec<f64> = targets
        .iter()
        .zip(&cpu)
        .map(|(&i, c)| {
            let d = Vec3::new(g[i][0] as f64, g[i][1] as f64, g[i][2] as f64) - *c;
            d.norm() / c.norm()
        })
        .collect();
    errs.sort_by(f64::total_cmp);

    // Device timing: windows of LAUNCHES back-to-back launches.
    let mut windows = Vec::new();
    for _ in 0..WINDOWS {
        let (_, profile) = ctx
            .client
            .profile(
                || {
                    for _ in 0..LAUNCHES {
                        launch_all_pairs(&ctx.client, &pos, &acc, &sc.force);
                    }
                },
                "all_pairs",
            )
            .expect("profile window");
        let ticks = cubecl::future::block_on(profile.resolve()).expect("device timing");
        windows.push(ticks.duration().as_secs_f64() * 1e3 / LAUNCHES as f64);
    }
    let mut sorted = windows.clone();
    sorted.sort_by(f64::total_cmp);
    let device_ms = sorted[sorted.len() / 2];

    // Wall time including submission and one final sync.
    let t = Instant::now();
    for _ in 0..LAUNCHES {
        launch_all_pairs(&ctx.client, &pos, &acc, &sc.force);
    }
    cubecl::future::block_on(ctx.client.sync()).expect("sync");
    let wall_ms = t.elapsed().as_secs_f64() * 1e3 / LAUNCHES as f64;

    let (cpu_ms, measured) = if n <= 16384 {
        let mut out = vec![Vec3::ZERO; n];
        let t = Instant::now();
        cosmos_reference::forces::accel_pairwise(m, &sc.force, &mut out);
        (t.elapsed().as_secs_f64() * 1e3, true)
    } else {
        ((n * (n - 1) / 2) as f64 * 3.1e-9 * 1e3, false)
    };

    let pairs = (n * n) as f64; // the kernel evaluates every ordered pair
    let groups = n.div_ceil(TILE as usize) as u64;
    ForceRow {
        n,
        softening_eps: EPS,
        tile: TILE,
        targets_checked: k,
        max_rel_err: *errs.last().unwrap(),
        p99_rel_err: percentile(&errs, 0.99),
        median_rel_err: percentile(&errs, 0.5),
        device_ms_per_eval: device_ms,
        device_window_samples_ms: windows,
        wall_ms_per_eval: wall_ms,
        pair_interactions_per_s: pairs / (device_ms * 1e-3),
        gflops_at_20_per_pair: pairs * FLOPS_PER_PAIR / (device_ms * 1e-3) / 1e9,
        upload_bytes: (n * 16) as u64,
        readback_bytes: (n * 16) as u64,
        modelled_global_load_bytes: groups
            * (n.div_ceil(TILE as usize) * TILE as usize) as u64
            * 16,
        cpu_ms_per_eval: cpu_ms,
        cpu_time_measured: measured,
    }
}

pub fn run(out: PathBuf) -> ExitCode {
    let meta = metadata::collect();
    let ctx = match GpuContext::new() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("no GPU: {e}");
            return ExitCode::FAILURE;
        }
    };
    let info = ctx.adapter.get_info();
    let draw = shared_draw(&ctx);
    let forces: Vec<ForceRow> = NS.iter().map(|&n| force_row(&ctx, n)).collect();
    let b = GpuBaseline {
        schema: "cosmos-bench/phase0b/v1".into(),
        metadata: meta,
        adapter: ctx.adapter_summary(),
        backend: format!("{:?}", info.backend),
        shader_spirv_fnv1a: fnv(DRAW_SPV),
        shared_draw: draw,
        forces,
        notes: vec![
            "GPU kernel: CubeCL 0.11.4 (Rust) compiled to WGSL by CubeCL, f32, one unit per target, shared-memory tiles.".into(),
            "Draw shaders: Rust-GPU (spirv-builder 0.11.0) SPIR-V, loaded through naga.".into(),
            "Errors are |a_gpu − a_cpu| / |a_cpu| against CPU f64 on evenly spaced targets.".into(),
            "Device time from CubeCL timestamp queries; wall time includes submission and a final sync.".into(),
        ],
    };
    let json = serde_json::to_string_pretty(&b).expect("serialize");
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).expect("mkdir");
    }
    std::fs::write(&out, json + "\n").expect("write");
    print!("{}", markdown(&b));
    println!("\nWrote {}", out.display());
    if b.shared_draw.pass {
        ExitCode::SUCCESS
    } else {
        eprintln!("shared-buffer draw FAILED");
        ExitCode::FAILURE
    }
}

pub fn markdown(b: &GpuBaseline) -> String {
    let mut o = String::new();
    let m = &b.metadata;
    let _ = writeln!(o, "# Cosmos Engine Phase 0B GPU feasibility\n");
    let _ = writeln!(
        o,
        "commit `{}`{} · {} · {} · {} · CPU {}\n",
        m.git_commit,
        if m.git_dirty { " (dirty)" } else { "" },
        m.rustc,
        m.build_profile,
        b.adapter,
        m.cpu
    );
    let d = &b.shared_draw;
    let _ = writeln!(
        o,
        "## Shared-buffer draw: {}\n\n{} points written by a CubeCL kernel, drawn by Rust-GPU shaders from the same allocation into a {}. \
         Wrong pixels: {}. Allocation offset {} (alignment {}), size {} bytes. Buffers created by the hand-over: {}. \
         Steady-state host↔device bytes per frame: {} / {}. Draw SPIR-V FNV-1a `{}`.\n",
        if d.pass { "PASS" } else { "FAIL" },
        d.points,
        d.image,
        d.wrong_pixels,
        d.allocation_offset,
        d.offset_alignment,
        d.allocation_size,
        d.buffers_created_by_handover,
        d.steady_state_bytes_host_to_device,
        d.steady_state_bytes_device_to_host,
        b.shader_spirv_fnv1a
    );
    let _ = writeln!(
        o,
        "## All-pairs gravity, f32 GPU vs f64 CPU (Plummer, ε = {EPS})\n\n\
         | N | Targets checked | Max rel err | p99 | Median | GPU device ms | GPU wall ms | Pairs/s | GFLOP/s (20/pair) | CPU 1-thread ms | Speed-up |\n\
         |---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"
    );
    for r in &b.forces {
        let _ = writeln!(
            o,
            "| {} | {} | {:.2e} | {:.2e} | {:.2e} | {:.3} | {:.3} | {:.2e} | {:.0} | {:.1}{} | {:.0}× |",
            r.n,
            r.targets_checked,
            r.max_rel_err,
            r.p99_rel_err,
            r.median_rel_err,
            r.device_ms_per_eval,
            r.wall_ms_per_eval,
            r.pair_interactions_per_s,
            r.gflops_at_20_per_pair,
            r.cpu_ms_per_eval,
            if r.cpu_time_measured { "" } else { " (est.)" },
            r.cpu_ms_per_eval / r.device_ms_per_eval
        );
    }
    for n in &b.notes {
        let _ = writeln!(o, "\n- {n}");
    }
    o
}
