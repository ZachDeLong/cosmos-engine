//! Candidate f32 polar kernels: the all-off configuration must reproduce the
//! frozen baseline bitwise, and every candidate must stay finite and close
//! to CPU f64 WH over a short run.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::Vec3;
use cosmos_core::scenario::ring_fixture;
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::RingSim;
use cosmos_gpu::wh_x::{XCfg, hi_lo};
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

const STEPS: u64 = 3000;

#[test]
fn all_off_reproduces_baseline_bitwise() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let sc = ring_fixture(4096, 20261217, true);
    let dt = sc.period / 16.0;
    let mut base = RingSim::new(ctx, &sc, dt, 0.03).expect("ring");
    let mut x = RingSim::new_x(ctx, &sc, dt, 0.03, XCfg::default()).expect("x");
    for _ in 0..3 {
        base.advance(&ctx.client, STEPS / 3);
        x.advance(&ctx.client, STEPS / 3);
    }
    let bits = |v: Vec<[f32; 4]>| -> Vec<u32> { v.iter().flatten().map(|f| f.to_bits()).collect() };
    assert_eq!(
        bits(base.read_state(&ctx.client)),
        bits(x.read_state(&ctx.client))
    );
    let (bp, bv) = base.read_outputs(&ctx.client);
    let (xp, xv) = x.read_outputs(&ctx.client);
    assert_eq!(bits(bp), bits(xp));
    assert_eq!(bits(bv), bits(xv));
    assert_eq!(base.summary(&ctx.client), x.summary(&ctx.client));
}

#[test]
fn candidates_stay_close_to_cpu_f64() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let sc = ring_fixture(4096, 20261217, true);
    let dt = sc.period / 16.0;
    let mut wh = WhTracers::new(&sc.state, &sc.force, dt).expect("wh");
    for _ in 0..STEPS {
        wh.step();
    }
    for id in [
        "baseline",
        "X-I",
        "X-C",
        "X-P",
        "X-Pk",
        "X-V",
        "X-D",
        "X-E",
        "X-I+X-C+X-P+X-D+X-E",
    ] {
        let cfg = XCfg::parse(id).expect(id);
        let mut x = RingSim::new_x(ctx, &sc, dt, 0.03, cfg).expect("x");
        x.advance(&ctx.client, STEPS);
        let s = x.summary(&ctx.client);
        assert_eq!(s.newton_failures, 0, "{id}");
        assert_eq!(s.non_finite_tracers, 0, "{id}");
        let (p, v) = x.read_outputs(&ctx.client);
        let (mut dp, mut dv) = (0.0f64, 0.0f64);
        for i in 0..p.len() {
            let gp = Vec3::new(p[i][0] as f64, p[i][1] as f64, 0.0);
            let gv = Vec3::new(v[i][0] as f64, v[i][1] as f64, 0.0);
            dp = dp.max((gp - wh.r[i]).norm());
            dv = dv.max((gv - wh.v[i]).norm());
        }
        let fb = x.fallbacks(&ctx.client);
        eprintln!("{id:>24}: max |Δr| {dp:.2e} |Δv| {dv:.2e}, fallbacks {fb}");
        // Sanity bound only: the baseline itself is ~6e-5 here (phase shear).
        assert!(dp < 1e-3 && dv < 1e-3, "{id}: |Δr| {dp:e} |Δv| {dv:e}");
    }
}

#[test]
fn hi_lo_pairs_carry_f64_precision() {
    for k in 1..2000 {
        let h = 0.05 + 0.4 * k as f64 / 2000.0;
        let [a, b] = hi_lo(h.sin());
        assert!(((a as f64 + b as f64) - h.sin()).abs() < 1e-14);
        assert_eq!(a, h.sin() as f32);
    }
}

#[test]
fn candidate_arithmetic_survives_the_driver() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let mut inp = Vec::new();
    for i in 0..20000u32 {
        let t = |k: f32| ((i as f32) * k).fract();
        let turn = i.wrapping_mul(2654435761);
        let ph = (t(0.7548777) - 0.5) * 10f32.powf(-6.0 + 8.0 * t(0.5698403));
        let h = 0.05 + 0.4 * t(0.381_966);
        let dz = (t(0.618_034) - 0.5) * 0.6;
        inp.push((turn, ph, h, dz));
    }
    let out = cosmos_gpu::wh_x::probe(ctx, &inp);
    let (mut ea, mut ed, mut nb, mut eat) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut ts_exact = 0;
    for (&(turn, ph, h, dz), o) in inp.iter().zip(&out) {
        let ang = turn as f64 * std::f64::consts::TAU / 4294967296.0 + ph as f64;
        ea = ea
            .max((o[0] as f64 - ang.cos()).abs())
            .max((o[1] as f64 - ang.sin()).abs());
        let a2 = h as f64 + dz as f64;
        ed = ed
            .max((o[2] as f64 - a2.sin()).abs())
            .max((o[3] as f64 - a2.cos()).abs());
        nb += (o[2] as f64).powi(2) + (o[3] as f64).powi(2) - 1.0;
        let s = ph + dz;
        if o[4] == ((ph as f64 + dz as f64) - s as f64) as f32 {
            ts_exact += 1;
        }
        eat = eat.max(((o[5] as f64 - (dz as f64).atan()) / (dz as f64).atan()).abs());
    }
    let nb = nb / inp.len() as f64;
    eprintln!(
        "anchored max err {ea:.2e}; X-D sin/cos max err {ed:.2e}, mean norm bias {nb:.2e}; TwoSum exact {ts_exact}/{}; atan rel {eat:.2e}",
        inp.len()
    );
    assert_eq!(ts_exact, inp.len(), "compensated sums were simplified away");
    assert!(ea < 1.5e-7, "anchored angle error {ea:e}");
    assert!(ed < 1.5e-7, "drift trig error {ed:e}");
    assert!(nb.abs() < 2e-8, "drift trig norm bias {nb:e}");
    assert!(eat < 3e-7, "atan error {eat:e}");
}
