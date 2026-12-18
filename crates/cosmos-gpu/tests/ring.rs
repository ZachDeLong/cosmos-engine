//! Persistent ring simulation: clock continuity across dispatches, moon-mass
//! edits against CPU f64 Wisdom–Holman, and GPU-reduced diagnostics.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::Vec3;
use cosmos_core::scenario::{Scenario, ring_fixture};
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::RingSim;
use cosmos_reference::comparison::{hill_radius, moon_period};
use cosmos_reference::wh::WhTracers;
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

fn dt(sc: &Scenario) -> f64 {
    sc.period / 16.0
}

/// Max |Δx| / r₀ between GPU outputs and CPU positions.
fn max_rel(gpu: &[[f32; 4]], cpu: &[Vec3], r0: &[f64]) -> f64 {
    gpu.iter()
        .zip(cpu)
        .zip(r0)
        .map(|((g, c), r)| (Vec3::new(g[0] as f64, g[1] as f64, 0.0) - *c).norm() / r)
        .fold(0.0, f64::max)
}

/// Splitting the same steps across many dispatches must not change the
/// physics beyond f32 rounding of the split half kicks.
#[test]
fn dispatch_splits_preserve_the_clock() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let sc = ring_fixture(512, 11, true);
    let radius = 3.0 * hill_radius();
    let mut one = RingSim::new(ctx, &sc, dt(&sc), radius).unwrap();
    one.advance(&ctx.client, 400);
    let mut many = RingSim::new(ctx, &sc, dt(&sc), radius).unwrap();
    for chunk in [1, 7, 13, 50, 3, 99, 1, 26, 200] {
        many.advance(&ctx.client, chunk);
    }
    assert_eq!(one.step, many.step);
    let (a, _) = one.read_outputs(&ctx.client);
    let (b, _) = many.read_outputs(&ctx.client);
    let d = a
        .iter()
        .zip(&b)
        .map(|(p, q)| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt())
        .fold(0.0f32, f32::max);
    assert!(d < 1e-6, "split changed positions by {d:e}");
}

/// A moon-mass edit mid-run matches CPU f64 WH given the same edit at the
/// same step, to the representation error measured in Phase 1.
#[test]
fn moon_mass_edit_matches_cpu() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let sc = ring_fixture(512, 12, true);
    let h = dt(&sc);
    let mut gpu = RingSim::new(ctx, &sc, h, 3.0 * hill_radius()).unwrap();
    let mut cpu = WhTracers::new(&sc.state, &sc.force, h).unwrap();
    let r0: Vec<f64> = cpu.r.iter().map(|x| x.norm()).collect();
    gpu.advance(&ctx.client, 150);
    for _ in 0..150 {
        cpu.step();
    }
    gpu.set_moon_gm(6e-5).unwrap();
    cpu.set_perturber_gm(6e-5).unwrap();
    assert_eq!(gpu.edits.len(), 1);
    assert_eq!(gpu.edits[0].step, 150);
    gpu.advance(&ctx.client, 250);
    for _ in 0..250 {
        cpu.step();
    }
    let (p, _) = gpu.read_outputs(&ctx.client);
    let e = max_rel(&p, &cpu.r, &r0);
    assert!(e < 5e-6, "GPU vs CPU after edit: {e:e}");
    // The edit visibly changed the physics relative to an unedited run.
    let mut plain = WhTracers::new(&sc.state, &sc.force, h).unwrap();
    for _ in 0..400 {
        plain.step();
    }
    assert!(max_rel(&p, &plain.r, &r0) > 10.0 * e);
    // The moon's ephemeris is continuous through the edit.
    let t = 150.0 * h;
    let before = cosmos_reference::wh::TwoBody {
        ..WhTracers::new(&sc.state, &sc.force, h)
            .unwrap()
            .perturber
            .unwrap()
    }
    .relative(t)
    .unwrap();
    assert!((gpu.moon_relative(t) - before).norm() < 1e-11);
    assert!(moon_period() > 0.0);
}

/// GPU-reduced diagnostics see an encounter and an unbound tracer.
#[test]
fn reduced_diagnostics_report_failures_and_encounters() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let mut sc = ring_fixture(1000, 13, true);
    // Tracer 0 beside the moon; tracer 1 unbound.
    let p = sc.state.massive.pos[0];
    let pv = sc.state.massive.vel[0];
    let x = sc.state.massive.pos[1] + Vec3::new(0.0, 0.03, 0.0);
    let r = x - p;
    sc.state.tracers.pos[0] = x;
    sc.state.tracers.vel[0] = pv + Vec3::new(-r.y, r.x, 0.0) * (1.0 / r.norm()).powf(1.5);
    sc.state.tracers.vel[1] = sc.state.tracers.vel[1] * 3.0;
    let mut sim = RingSim::new(ctx, &sc, dt(&sc), 3.0 * hill_radius()).unwrap();
    let clean = sim.summary(&ctx.client);
    assert_eq!(clean.newton_failures, 0);
    sim.advance(&ctx.client, 64);
    let s = sim.summary(&ctx.client);
    assert_eq!(s.failed_tracers, 1, "{s:?}");
    assert_eq!(s.non_finite_tracers, 1, "{s:?}");
    assert!(s.newton_failures > 0);
    assert!(s.encounter_tracers >= 1, "{s:?}");
    assert!(s.min_moon_distance < 3.0 * hill_radius());
    assert!(s.newton_max >= 1);
}
