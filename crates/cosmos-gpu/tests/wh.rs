//! GPU Wisdom–Holman tests: failure reporting, encounter flagging, the
//! no-moon control and representation error against CPU f64 WH.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::Vec3;
use cosmos_core::scenario::ring_fixture;
use cosmos_gpu::GpuContext;
use cosmos_gpu::wh::{self as gwh, Variant};
use cosmos_reference::comparison::{Config, Method, Reference, Setup};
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

const VARIANTS: [Variant; 2] = [Variant::Cartesian, Variant::Polar];

fn small() -> Setup {
    Setup::new(Config {
        n_tracers: 128,
        seed: 20261217,
        moon_periods: 2,
        steps_per_inner_orbit: vec![],
        reference_steps_per_inner_orbit: 512,
    })
}

fn gpu(ctx: &GpuContext, v: Variant, s: &Setup, spp: u64, moon: bool) -> gwh::GpuWhResult {
    let sc = if moon { &s.moon } else { &s.control };
    gwh::run(
        ctx,
        v,
        sc,
        s.steps(spp),
        s.cfg.moon_periods,
        s.total_time,
        moon.then_some(s.encounter_radius),
        true,
        None,
    )
    .expect("gpu run")
}

/// An unbound tracer must be reported as a numerical failure and come back
/// non-finite, never silently kept; its neighbours must be unaffected.
#[test]
fn unbound_tracer_is_reported() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let mut sc = ring_fixture(4, 1, true);
    sc.state.tracers.vel[2] = sc.state.tracers.vel[2] * 3.0;
    for v in VARIANTS {
        let r = gwh::run(ctx, v, &sc, 40, 2, 4.0, None, true, None).unwrap();
        assert!(r.diag.failures > 0, "{v:?}: no failure counted");
        assert_eq!(r.diag.failed_tracers, 1, "{v:?}");
        let last = r.run.pos.last().unwrap();
        assert!(
            !last[2].is_finite(),
            "{v:?}: failed tracer kept a finite state"
        );
        for i in [0, 1, 3] {
            assert!(last[i].is_finite(), "{v:?}: tracer {i} contaminated");
        }
    }
}

/// A tracer placed beside the moon must be flagged, as on the CPU.
#[test]
fn close_encounter_is_flagged() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let mut sc = ring_fixture(2, 1, true);
    let p = sc.state.massive.pos[0];
    let pv = sc.state.massive.vel[0];
    let x = sc.state.massive.pos[1] + Vec3::new(0.0, 0.03, 0.0);
    let r = x - p;
    let v = Vec3::new(-r.y, r.x, 0.0) * (1.0 / r.norm()) * (1.0 / r.norm()).sqrt();
    sc.state.tracers.pos[0] = x;
    sc.state.tracers.vel[0] = pv + v;
    for var in VARIANTS {
        let out = gwh::run(ctx, var, &sc, 64, 1, sc.period, Some(0.0448), true, None).unwrap();
        assert_eq!(out.diag.encounter_tracers, 1, "{var:?}");
        assert_eq!(out.run.encounters[0].tracer_id, sc.state.tracers.id[0].0);
        assert!(out.diag.min_moon_distance < 0.0448);
    }
}

/// Both variants against CPU f64 WH (representation error) and the no-moon
/// control against exact Kepler. Thresholds set after the first full run.
#[test]
fn representation_error_against_cpu_wh() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let s = small();
    let cpu = Reference::from_runs(
        s.run(Method::WisdomHolman, 16, true, false),
        s.run(Method::WisdomHolman, 16, false, false),
    );
    for (v, max_pos, max_effect, max_control) in [
        (Variant::Cartesian, 2e-3, 2e-1, 2e-3),
        (Variant::Polar, 1e-4, 2e-3, 1e-4),
    ] {
        let m = gpu(ctx, v, &s, 16, true);
        let c = gpu(ctx, v, &s, 16, false);
        let a = s.accuracy(&cpu, &m.run, &c.run);
        assert!(!a.non_finite, "{v:?}");
        assert_eq!(m.diag.failures, 0, "{v:?}");
        assert!(a.p99_pos_rel < max_pos, "{v:?} pos {:e}", a.p99_pos_rel);
        assert!(
            a.moon_effect_pos_rel_rms < max_effect,
            "{v:?} effect {:e}",
            a.moon_effect_pos_rel_rms
        );
        assert!(
            a.control_p99_pos_rel < max_control,
            "{v:?} control {:e}",
            a.control_p99_pos_rel
        );
    }
}
