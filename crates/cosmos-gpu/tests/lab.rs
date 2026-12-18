//! Precision lab checks: software f64 transcendentals, the all-f32 lab
//! against the baseline polar kernel (bitwise), and the all-f64 lab against
//! CPU f64 Wisdom–Holman.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::Vec3;
use cosmos_core::scenario::ring_fixture;
use cosmos_gpu::GpuContext;
use cosmos_gpu::lab::{LabCfg, LabSim};
use cosmos_gpu::ring::RingSim;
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

#[test]
fn f64_transcendentals_match_cpu() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let mut x = Vec::new();
    for i in 0..20000 {
        let t = i as f64 / 20000.0;
        x.push(-4.0 + 8.0 * t);
        x.push(-0.3 + 0.6 * t);
        x.push(1.0e5 * (t - 0.5));
        x.push(10f64.powf(-6.0 + 9.0 * t));
    }
    let out = cosmos_gpu::math64::probe(ctx, &x);
    let (mut es, mut ea, mut er) = (0.0f64, 0.0f64, 0.0f64);
    for (v, o) in x.iter().zip(&out) {
        es = es.max((o[0] - v.sin()).abs()).max((o[1] - v.cos()).abs());
        ea = ea.max(((o[2] - v.atan()) / v.atan()).abs());
        let red = o[3];
        assert!(red > -std::f64::consts::PI - 1e-15 && red <= std::f64::consts::PI + 1e-15);
        er = er.max((red.sin() - v.sin()).abs());
    }
    eprintln!("max |Δsin|,|Δcos| {es:.2e}; atan rel {ea:.2e}; reduction {er:.2e}");
    assert!(es < 2e-15, "sin/cos error {es:e}");
    assert!(ea < 4e-16, "atan error {ea:e}");
    assert!(er < 2e-15, "reduction error {er:e}");
}

const STEPS: u64 = 3000;

#[test]
fn all32_lab_reproduces_baseline_bitwise() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let sc = ring_fixture(4096, 20261217, true);
    let dt = sc.period / 16.0;
    let mut base = RingSim::new(ctx, &sc, dt, 0.0).expect("ring");
    let mut lab = LabSim::new(ctx, &sc, dt, LabCfg::ALL32, None).expect("lab");
    for _ in 0..3 {
        base.advance(&ctx.client, STEPS / 3);
        lab.advance(&ctx.client, STEPS / 3);
    }
    let a = base.read_state(&ctx.client);
    let b = lab.read_state(&ctx.client);
    let mut differ = 0;
    for (x, y) in a.iter().zip(&b) {
        for k in 0..4 {
            if x[k].to_bits() != (y[k] as f32).to_bits() || (y[k] as f32) as f64 != y[k] {
                differ += 1;
            }
        }
    }
    assert_eq!(differ, 0, "{differ} state words differ from the baseline");
}

#[test]
fn all64_lab_matches_cpu_f64_wh() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let sc = ring_fixture(1024, 20261217, true);
    let dt = sc.period / 16.0;
    let mut lab = LabSim::new(ctx, &sc, dt, LabCfg::ALL64, None).expect("lab");
    let mut wh = WhTracers::new(&sc.state, &sc.force, dt).expect("wh");
    // Roundoff-level agreement: ~1e-16 per step, then t^1.5 growth from the
    // Keplerian shear of an f64 energy random walk (measured: 5.3e-15 at 10
    // steps, 2.4e-11 at 3,000).
    for (steps, bound) in [(10u64, 1e-13), (STEPS, 1e-9)] {
        lab.advance(&ctx.client, steps - lab.step);
        while wh.step < steps {
            wh.step();
        }
        let out = lab.read_outputs(&ctx.client);
        let (mut dp, mut dv) = (0.0f64, 0.0f64);
        for (i, o) in out.iter().enumerate() {
            dp = dp.max((Vec3::new(o[0], o[1], 0.0) - wh.r[i]).norm());
            dv = dv.max((Vec3::new(o[2], o[3], 0.0) - wh.v[i]).norm());
        }
        eprintln!("all64 lab vs CPU f64 WH after {steps} steps: |Δr| {dp:.2e}, |Δv| {dv:.2e}");
        assert!(
            dp < bound && dv < bound,
            "{steps} steps: |Δr| {dp:e} |Δv| {dv:e}"
        );
    }
}
