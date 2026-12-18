//! Phase 0B feasibility tests (docs/PLAN.md §2 "GPU feasibility test").
//!
//! These need a GPU. Without one they print a skip notice and pass, unless
//! `COSMOS_REQUIRE_GPU=1` is set, in which case a missing GPU fails them.

use cosmos_core::{ForceModel, Softening, Units, Vec3, scenario};
use cosmos_gpu::GpuContext;
use cosmos_gpu::kernels::{Vec4Buffer, launch_all_pairs, launch_grid_pattern, upload_bodies};
use cosmos_gpu::render::{PointRenderer, SharedAllocation, render_offscreen};
use cosmos_reference::forces::accel_pairwise;
use std::sync::{Mutex, MutexGuard, OnceLock};

/// One context per test binary: creating Vulkan instances from parallel
/// test threads at once made the Windows loader fail intermittently.
fn context() -> Option<&'static GpuContext> {
    static CTX: OnceLock<Option<GpuContext>> = OnceLock::new();
    CTX.get_or_init(|| match GpuContext::new() {
        Ok(c) => Some(c),
        Err(e) if std::env::var_os("COSMOS_REQUIRE_GPU").is_some() => {
            panic!("COSMOS_REQUIRE_GPU set but no GPU: {e}")
        }
        Err(e) => {
            eprintln!("SKIP: no Vulkan GPU available ({e})");
            None
        }
    })
    .as_ref()
}

/// Serializes GPU tests: buffer counters are device-wide, so a concurrent
/// test's allocations would look like hidden copies.
fn exclusive() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// A Rust-authored compute kernel writes a known pattern; Rust-GPU shaders
/// draw it from the same allocation; the image must show exactly that
/// pattern. CubeCL must not allocate while handing over the buffer.
#[test]
fn draw_observes_compute_output_without_copies() {
    let _gpu = exclusive();
    let Some(ctx) = context() else { return };
    const W: u32 = 64;
    const H: u32 = 64;
    const COLS: u32 = 8;
    const SPACING: u32 = 8;
    let n = 61; // deliberately not a full grid
    // A padding allocation first, so the pattern lands at a non-zero offset
    // inside a pooled buffer and the binding offset path is exercised.
    let _pad = Vec4Buffer::empty(&ctx.client, 3);
    let buf = Vec4Buffer::empty(&ctx.client, n);
    launch_grid_pattern(&ctx.client, &buf, COLS, SPACING, W, H);

    // Finish the compute (CubeCL allocates lazily at first flush), then the
    // hand-over itself must not create a buffer (no hidden copy).
    cubecl::future::block_on(ctx.client.sync()).expect("sync");
    let before = ctx.device.get_internal_counters().hal.buffers.read();
    let alloc = SharedAllocation::of(ctx, &buf);
    let after = ctx.device.get_internal_counters().hal.buffers.read();
    assert_eq!(before, after, "get_resource allocated a buffer");
    let align = ctx.device.limits().min_storage_buffer_offset_alignment as u64;
    assert!(alloc.offset() > 0, "expected a sub-allocated offset");
    assert_eq!(
        alloc.offset() % align,
        0,
        "offset {} unaligned",
        alloc.offset()
    );
    assert!(alloc.size() >= (n * 16) as u64);
    drop(alloc);

    let renderer = PointRenderer::new(&ctx.device);
    let image = render_offscreen(ctx, &renderer, &buf, W, H);

    let mut expected = vec![false; (W * H) as usize];
    for i in 0..n as u32 {
        let x = (i % COLS) * SPACING + SPACING / 2;
        let y = (i / COLS) * SPACING + SPACING / 2;
        expected[(y * W + x) as usize] = true;
    }
    let mut wrong = Vec::new();
    for (p, &want) in expected.iter().enumerate() {
        let lit = image[p * 4] > 127;
        if lit != want {
            wrong.push((p as u32 % W, p as u32 / W, want));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong pixels, first: {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(8)]
    );
}

fn max_rel_force_err(ctx: &GpuContext, sc: &scenario::Scenario) -> f64 {
    let m = &sc.state.massive;
    let n = m.len();
    let pos = upload_bodies(&ctx.client, m, Vec3::ZERO);
    let acc = Vec4Buffer::empty(&ctx.client, n);
    launch_all_pairs(&ctx.client, &pos, &acc, &sc.force);
    let g = acc.read(&ctx.client);
    let mut c = vec![Vec3::ZERO; n];
    accel_pairwise(m, &sc.force, &mut c);
    (0..n)
        .map(|i| {
            let d = Vec3::new(g[i][0] as f64, g[i][1] as f64, g[i][2] as f64) - c[i];
            d.norm() / c[i].norm()
        })
        .fold(0.0, f64::max)
}

/// f32 tiled all-pairs against the CPU f64 pairwise sum. Threshold set after
/// the first run on the RTX 5060 Ti (worst 3.7e-6 at N = 4096).
#[test]
fn gpu_all_pairs_matches_cpu_reference() {
    let _gpu = exclusive();
    let Some(ctx) = context() else { return };
    for n in [1000, 4096] {
        let sc = scenario::plummer(n, 20261217, Softening::Plummer { eps: 1.0 / 128.0 });
        let e = max_rel_force_err(ctx, &sc);
        assert!(e < 2e-5, "N={n} softened: max rel err {e:e}");
    }
    // Unsoftened: exercises the self-interaction guard.
    let mut sc = scenario::plummer(300, 7, Softening::None);
    sc.force = ForceModel {
        units: Units::NBody,
        softening: Softening::None,
    };
    let e = max_rel_force_err(ctx, &sc);
    assert!(e < 2e-5, "N=300 unsoftened: max rel err {e:e}");
}
