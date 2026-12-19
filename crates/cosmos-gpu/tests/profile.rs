//! GPU radial histogram against its CPU twin (milestone 2, package D).
//!
//! Exit check: GPU bin counts equal the CPU twin
//! (`cosmos_reference::profile::histogram_polar`, the f64 ring-lanes bin rule
//! on the read-back f32 polar radius) exactly, for 512, 100k and 1M tracers
//! and two seeds, at tick 0 and after a recorded edit; every tracer counted
//! once.
//! Per-tracer slots are compared too, so a device computing a different
//! radius (for example by fusing r0*(1+dr) into an FMA) is caught even when
//! totals happen to agree.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::scenario::ring_fixture;
use cosmos_gpu::GpuContext;
use cosmos_gpu::profile::{ProfileSample, Profiler};
use cosmos_gpu::ring::RingSim;
use cosmos_gpu::ring_session::hill_radius;
use cosmos_reference::lanes::{self, BINS};
use cosmos_reference::profile::{COUNTERS, bin_edges, histogram_polar, polar_radius};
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

/// The f64 rule per tracer, independent of the edge table: bin, or 300
/// below, 301 above, 302 non-finite.
fn slot_of(r: f32) -> u32 {
    if !r.is_finite() {
        return 302;
    }
    match lanes::bin_of(r as f64) {
        Some(b) => b as u32,
        None if (r as f64) < lanes::R_MIN => 300,
        None => 301,
    }
}

fn exclusive() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// GPU histogram equals the CPU twin on the read-back state, per tracer and
/// in total, and taking it leaves the state untouched.
fn check(ctx: &GpuContext, prof: &Profiler, sim: &RingSim, label: &str) -> ProfileSample {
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
    let r0: Vec<f32> = params.iter().map(|p| p[0]).collect();
    let dr: Vec<f32> = state.iter().map(|s| s[0]).collect();
    let twin = histogram_polar(&r0, &dr);
    let slots = prof.slots(c, sim).unwrap();
    let mut mismatched = 0usize;
    for (i, (s, p)) in state.iter().zip(&params).enumerate() {
        let want = slot_of(polar_radius(p[0], s[0]));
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
        gpu.hist, twin,
        "{label}: GPU histogram differs from the CPU twin"
    );
    assert_eq!(gpu.hist.total(), sim.n as u64, "{label}: total");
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
        .zip(&gpu.hist.bins)
        .map(|(&a, &b)| a.abs_diff(b))
        .sum();
    eprintln!(
        "{label}: n={} in-range={} below={} above={} nan={}; |lanes(drawable) - polar| summed over bins = {moved}",
        sim.n,
        gpu.hist.bins.iter().sum::<u64>(),
        gpu.hist.below,
        gpu.hist.above,
        gpu.hist.non_finite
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
/// both range ends and several interior edges, plus NaN, ±∞ (non-finite by
/// the contract) and a negative radius. r0 carries the value and dr = 0, so r = r0 * 1 exactly.
#[test]
fn edge_radii_land_in_the_same_slot_as_the_cpu_rule() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let t = bin_edges();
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
    // (r0, dr): the radii above with dr = 0, then non-finite dr with a
    // finite r0, and a finite pair whose product is ordinary.
    let mut pairs: Vec<(f32, f32)> = radii.iter().map(|&r| (r, 0.0)).collect();
    pairs.extend([
        (0.7, f32::NAN),
        (0.7, f32::INFINITY),
        (0.7, f32::NEG_INFINITY),
        (0.7, -2.0),
        (0.7, 0.1),
    ]);
    let idx: Vec<u32> = (0..pairs.len() as u32).collect();
    let (mut f, u) = sim.gather(c, &idx);
    for (k, &(r0, dr)) in pairs.iter().enumerate() {
        f[k * 16] = dr;
        f[k * 16 + 4] = r0;
    }
    sim.scatter(c, &idx, &f, &u);
    let prof = Profiler::new(c);
    let slots = prof.slots(c, &sim).unwrap();
    for (k, &(r0, dr)) in pairs.iter().enumerate() {
        let r = polar_radius(r0, dr);
        assert_eq!(slots[k], slot_of(r), "r0 = {r0:e}, dr = {dr:e}, r = {r:e}");
    }
    let h = check(ctx, &prof, &sim, "edge radii");
    assert_eq!(h.hist.non_finite, 6);
    assert_eq!(h.hist.total(), 512);
    assert_eq!(COUNTERS, BINS + 3);
}
