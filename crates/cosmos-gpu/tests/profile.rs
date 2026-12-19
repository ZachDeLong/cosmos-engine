//! GPU radial histogram against its CPU twin (milestone 2, package D).
//!
//! Exit check: GPU bin counts equal the f64 ring-lanes bin rule applied to
//! the read-back f32 polar radius, exactly, for 512, 100k and 1M tracers and
//! two seeds, at tick 0 and after a recorded edit; every tracer counted once.
//! Per-tracer slots are compared too, so a device computing a different
//! radius (for example by fusing r0*(1+dr) into an FMA) is caught even when
//! totals happen to agree.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::profile::{self, BINS, RadialHistogram, SLOTS, polar_radius};
use cosmos_core::scenario::ring_fixture;
use cosmos_gpu::GpuContext;
use cosmos_gpu::profile::Profiler;
use cosmos_gpu::ring::RingSim;
use cosmos_gpu::ring_session::hill_radius;
use cosmos_reference::lanes;
use std::sync::{Mutex, MutexGuard, OnceLock};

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

fn exclusive() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// GPU histogram equals the CPU twin on the read-back state, per tracer and
/// in total, and taking it leaves the state untouched.
fn check(ctx: &GpuContext, prof: &Profiler, sim: &RingSim, label: &str) -> RadialHistogram {
    let c = &ctx.client;
    let state = sim.read_state(c);
    let params = sim.read_params(c);
    let gpu = prof.histogram(c, sim).unwrap();
    let after = sim.read_state(c);
    assert!(
        state
            .iter()
            .zip(&after)
            .all(|(a, b)| a.map(f32::to_bits) == b.map(f32::to_bits)),
        "{label}: histogram changed the state"
    );
    let twin = RadialHistogram::from_polar(sim.step, &state, &params);
    let slots = prof.slots(c, sim).unwrap();
    let mut mismatched = 0usize;
    for (i, (s, p)) in state.iter().zip(&params).enumerate() {
        let want = profile::slot_of(polar_radius(p[0], s[0])) as u32;
        if slots[i] != want {
            mismatched += 1;
            if mismatched < 5 {
                eprintln!(
                    "{label}: tracer {i} r0={:e} dr={:e} GPU slot {} CPU slot {want}",
                    p[0], s[0], slots[i]
                );
            }
        }
    }
    assert_eq!(mismatched, 0, "{label}: per-tracer slots differ");
    assert_eq!(
        gpu, twin,
        "{label}: GPU histogram differs from the CPU twin"
    );
    assert_eq!(gpu.total(), sim.n as u64, "{label}: total");
    assert_eq!(gpu.tick, sim.step);

    // The protocol function on the drawable (Cartesian) positions bins
    // sqrt(x²+y²) in f64; it may differ at bin edges by f32 rounding of
    // the drawable position. Reported, not asserted.
    let (pos, _) = sim.read_outputs(c);
    let lanes_counts = lanes::radial_counts(
        pos.iter()
            .map(|p| cosmos_core::Vec3::new(p[0] as f64, p[1] as f64, 0.0)),
    );
    let moved: u64 = lanes_counts
        .iter()
        .zip(&gpu.bins)
        .map(|(&a, &b)| a.abs_diff(b as u64))
        .sum();
    eprintln!(
        "{label}: n={} in-range={} below={} above={} nan={}; |lanes(drawable) - polar| summed over bins = {moved}",
        sim.n,
        gpu.bins.iter().map(|&x| x as u64).sum::<u64>(),
        gpu.below,
        gpu.above,
        gpu.non_finite
    );
    gpu
}

fn run(n: usize, seed: u64) {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let sc = ring_fixture(n, seed, true);
    let dt = sc.period / 16.0;
    let mut sim = RingSim::new(ctx, &sc, dt, 3.0 * hill_radius(1e-5, 1.0)).unwrap();
    let prof = Profiler::new(&ctx.client);
    let label = format!("n={n} seed={seed}");
    let h0 = check(ctx, &prof, &sim, &format!("{label} tick 0"));
    assert_eq!(h0.tick, 0);
    sim.advance(&ctx.client, 150);
    check(ctx, &prof, &sim, &format!("{label} tick 150"));
    sim.set_moon_gm(6e-5).unwrap();
    sim.advance(&ctx.client, 250);
    let h = check(ctx, &prof, &sim, &format!("{label} tick 400 after edit"));
    assert_eq!(h.tick, 400);
}

#[test]
fn histogram_matches_twin_512_seed12() {
    run(512, 12);
}

#[test]
fn histogram_matches_twin_512_seed11() {
    run(512, 11);
}

#[test]
fn histogram_matches_twin_100k_seed12() {
    run(100_000, 12);
}

#[test]
fn histogram_matches_twin_100k_seed11() {
    run(100_000, 11);
}

#[test]
fn histogram_matches_twin_1m_seed12() {
    run(1_000_000, 12);
}

#[test]
fn histogram_matches_twin_1m_seed11() {
    run(1_000_000, 11);
}

/// Hand-placed radii on the GPU: exactly at, and one ULP either side of,
/// both range ends and several interior thresholds, plus NaN, ±∞ and a
/// negative radius. r0 carries the value and dr = 0, so r = r0 * 1 exactly.
#[test]
fn edge_radii_land_in_the_same_slot_as_the_cpu_rule() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let t = profile::thresholds();
    let up = |x: f32| f32::from_bits(x.to_bits() + 1);
    let down = |x: f32| f32::from_bits(x.to_bits() - 1);
    let mut radii = Vec::new();
    for e in [0, 1, 50, 149, 150, 151, 299, BINS] {
        radii.extend([down(t[e]), t[e], up(t[e])]);
    }
    radii.extend([
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        -0.7,
        0.0,
        0.85,
        0.55,
    ]);

    let sc = ring_fixture(512, 12, true);
    let dt = sc.period / 16.0;
    let sim = RingSim::new(ctx, &sc, dt, 0.0).unwrap();
    let idx: Vec<u32> = (0..radii.len() as u32).collect();
    let (mut f, u) = sim.gather(c, &idx);
    for (k, &r) in radii.iter().enumerate() {
        f[k * 16] = 0.0; // dr
        f[k * 16 + 4] = r; // r0
    }
    sim.scatter(c, &idx, &f, &u);
    let prof = Profiler::new(c);
    let slots = prof.slots(c, &sim).unwrap();
    for (k, &r) in radii.iter().enumerate() {
        assert_eq!(slots[k] as usize, profile::slot_of(r), "r = {r:e}");
    }
    let h = check(ctx, &prof, &sim, "edge radii");
    assert_eq!(h.non_finite, 1);
    assert_eq!(h.total(), 512);
    assert_eq!(SLOTS, BINS + 3);
}
