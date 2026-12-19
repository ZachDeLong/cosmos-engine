//! Recorded and replayed GPU ring sessions (OPUS-REPLAY Run 2).
//!
//! The session wrapper must not change the arithmetic: a recorded run is
//! compared bit for bit with the direct `RingSim` path of `tests/ring.rs`,
//! and faithful playback under different frame schedules with the recorded
//! run. The existing bounds are reused unchanged (5e-6 relative against CPU
//! f64 for the seed-12 edit, 1e-6 absolute for the seed-11 split); neither
//! certifies a new duration or population.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::Vec3;
use cosmos_core::replay::{Header, Receipt};
use cosmos_core::scenario::ring_fixture;
use cosmos_core::session::{Mode, Session};
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::RingSim;
use cosmos_gpu::ring_session::{GpuRing, hill_radius};
use cosmos_reference::replay::{CpuRing, preflight};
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

fn record(ctx: &GpuContext, seed: u64) -> Session<GpuRing> {
    let (header, sc) = Header::ring_scenario(seed, 512).unwrap();
    let ring = GpuRing::for_record(ctx, &header, &sc).unwrap();
    Session::record(ring, header, Receipt::default()).unwrap()
}

fn open(ctx: &GpuContext, bytes: &[u8]) -> Session<GpuRing> {
    Session::open(bytes, |r, sc| {
        preflight(r, &sc).map_err(cosmos_gpu::ring_session::GpuRingError)?;
        GpuRing::for_record(ctx, r.header(), &sc)
    })
    .unwrap()
}

fn outputs(s: &Session<GpuRing>) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
    s.backend().sim.read_outputs(s.backend().client())
}

fn bits(v: &[[f32; 4]]) -> Vec<[u32; 4]> {
    v.iter().map(|p| p.map(f32::to_bits)).collect()
}

#[test]
fn recorded_edit_run_matches_the_direct_path_and_replays_bit_for_bit() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let mut rec = record(ctx, 12);
    rec.frame(150).unwrap();
    assert!(rec.edit_moon_mass(6e-5).unwrap());
    rec.frame(250).unwrap();
    assert_eq!(rec.backend().sim.edits.len(), 1);
    assert_eq!(rec.backend().sim.edits[0].step, 150);

    // Same arithmetic as tests/ring.rs moon_mass_edit_matches_cpu.
    let sc = ring_fixture(512, 12, true);
    let dt = sc.period / 16.0;
    let mut direct = RingSim::new(ctx, &sc, dt, 3.0 * hill_radius(1e-5, 1.0)).unwrap();
    direct.advance(&ctx.client, 150);
    direct.set_moon_gm(6e-5).unwrap();
    direct.advance(&ctx.client, 250);
    let (dp, dv) = direct.read_outputs(&ctx.client);
    let (rp, rv) = outputs(&rec);
    assert_eq!(bits(&rp), bits(&dp));
    assert_eq!(bits(&rv), bits(&dv));

    // CPU f64 control, existing bound.
    let mut cpu = cosmos_reference::wh::WhTracers::new(&sc.state, &sc.force, dt).unwrap();
    let r0: Vec<f64> = cpu.r.iter().map(|x| x.norm()).collect();
    for _ in 0..150 {
        cpu.step();
    }
    cpu.set_perturber_gm(6e-5).unwrap();
    for _ in 0..250 {
        cpu.step();
    }
    let e = rp
        .iter()
        .zip(&cpu.r)
        .zip(&r0)
        .map(|((g, c), r)| (Vec3::new(g[0] as f64, g[1] as f64, 0.0) - *c).norm() / r)
        .fold(0.0, f64::max);
    assert!(e < 5e-6, "GPU vs CPU after edit: {e:e}");

    // Faithful playback, one-step frames: same batches, same bits.
    let bytes = rec.encode().unwrap();
    let mut play = open(ctx, &bytes);
    assert_eq!(play.mode(), Mode::Playback);
    let mut batches = Vec::new();
    for _ in 0..400 {
        let f = play.frame(1).unwrap();
        if f.batches > 0 {
            batches.push((play.tick(), f.steps));
        }
    }
    assert!(play.is_finished());
    assert_eq!(batches, vec![(150, 150), (400, 250)]);
    let (pp, pv) = outputs(&play);
    assert_eq!(bits(&pp), bits(&rp));
    assert_eq!(bits(&pv), bits(&rv));
}

#[test]
fn edit_boundary_leaves_tracers_unchanged() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let mut rec = record(ctx, 12);
    rec.frame(150).unwrap();
    let before = outputs(&rec);
    rec.edit_moon_mass(6e-5).unwrap();
    let after = outputs(&rec);
    assert_eq!(bits(&before.0), bits(&after.0));
    assert_eq!(bits(&before.1), bits(&after.1));
}

#[test]
fn split_regression_survives_record_and_replay() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let mut rec = record(ctx, 11);
    for n in [1, 7, 13, 50, 3, 99, 1, 26, 200] {
        rec.frame(n).unwrap();
    }
    let bytes = rec.encode().unwrap();
    let (split, _) = outputs(&rec);
    // Regrouped control: one batch of 400 (existing absolute bound).
    let mut one = record(ctx, 11);
    one.frame(400).unwrap();
    let (whole, _) = outputs(&one);
    let d = split
        .iter()
        .zip(&whole)
        .map(|(p, q)| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt())
        .fold(0.0f32, f32::max);
    assert!(d < 1e-6, "split changed positions by {d:e}");
    // Faithful playback under a 120-step frame schedule keeps the 9 batches.
    let mut play = open(ctx, &bytes);
    let mut batches = 0;
    while !play.is_finished() {
        batches += play.frame(120).unwrap().batches;
    }
    assert_eq!(batches, 9);
    assert_eq!(play.backend().sim.dispatches, rec.backend().sim.dispatches);
    assert_eq!(bits(&outputs(&play).0), bits(&split));
}

/// Architecture review 001 risk 2: a flagged run followed by changing and
/// removing the moon while paused. The run-wide minimum stays a finite
/// length; the encounter radius follows the mass and is zero without a moon.
#[test]
fn flagged_run_then_paused_mass_change_and_removal() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let mut sc = ring_fixture(1000, 13, true);
    // Tracer 0 beside the moon (as in tests/ring.rs).
    let p = sc.state.massive.pos[0];
    let pv = sc.state.massive.vel[0];
    let x = sc.state.massive.pos[1] + Vec3::new(0.0, 0.03, 0.0);
    let r = x - p;
    sc.state.tracers.pos[0] = x;
    sc.state.tracers.vel[0] = pv + Vec3::new(-r.y, r.x, 0.0) * (1.0 / r.norm()).powf(1.5);
    let dt = sc.period / 16.0;
    let ring = GpuRing::new(ctx, &sc, dt, 3.0, None).unwrap();
    // A modified fixture has no record header, so the session is unrecorded.
    let mut s = Session::unrecorded(ring, 1e-5, "modified fixture");
    s.frame(64).unwrap();
    let client = s.backend().client().clone();
    let flagged = s.backend().sim.summary(&client);
    assert!(flagged.encounter_tracers >= 1, "{flagged:?}");
    assert!(flagged.min_moon_distance.is_finite());
    let radius0 = s.backend().sim.encounter_radius;
    assert!(radius0 > 0.0);

    // Paused: two edits, no frames. Nothing is dispatched, the minimum stays.
    let step = s.backend().sim.step;
    assert!(s.edit_moon_mass(6e-5).unwrap());
    assert!(s.backend().sim.encounter_radius > radius0);
    assert!(s.edit_moon_mass(0.0).unwrap());
    assert_eq!(s.backend().sim.encounter_radius, 0.0);
    assert_eq!(s.backend().sim.step, step);
    let paused = s.backend().sim.summary(&client);
    assert_eq!(paused, flagged);

    // Running on without a moon keeps a finite, unchanged run-wide minimum.
    s.frame(16).unwrap();
    let later = s.backend().sim.summary(&client);
    assert!(later.min_moon_distance.is_finite());
    assert_eq!(
        later.min_moon_distance.to_bits(),
        flagged.min_moon_distance.to_bits()
    );
    assert!(s.edit_moon_mass(1e-5).unwrap());
    assert!(s.backend().sim.encounter_radius > 0.0);
}

#[test]
fn cpu_control_session_agrees_with_gpu_playback() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let mut rec = record(ctx, 12);
    rec.frame(150).unwrap();
    rec.edit_moon_mass(6e-5).unwrap();
    rec.frame(250).unwrap();
    let bytes = rec.encode().unwrap();
    let mut cpu: Session<CpuRing> = Session::open(&bytes, |r, sc| {
        preflight(r, &sc)?;
        CpuRing::new(&sc, r.header().dt)
    })
    .unwrap();
    cpu.frame(u64::MAX).unwrap();
    assert!(cpu.is_finished());
    let (gp, _) = outputs(&rec);
    let sc = ring_fixture(512, 12, true);
    let r0: Vec<f64> = sc
        .state
        .tracers
        .pos
        .iter()
        .map(|x| (*x - sc.state.massive.pos[0]).norm())
        .collect();
    let e = gp
        .iter()
        .zip(&cpu.backend().wh.r)
        .zip(&r0)
        .map(|((g, c), r)| (Vec3::new(g[0] as f64, g[1] as f64, 0.0) - *c).norm() / r)
        .fold(0.0, f64::max);
    assert!(e < 5e-6, "GPU vs CPU control session: {e:e}");
}

/// Package B exit check on the GPU: a seek to K (replay from the fixture
/// in whole recorded batches) leaves the raw tracer state and moon mass bit
/// for bit where linear playback to K leaves them under three presentation
/// schedules, and lands on the last recorded boundary at or before K.
#[test]
fn seek_matches_linear_playback_bit_for_bit() {
    use cosmos_core::replay::Replay;
    use cosmos_core::timeline::Timeline;
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let mut rec = record(ctx, 11);
    for n in [1, 7, 13, 50] {
        rec.frame(n).unwrap();
    }
    assert!(rec.edit_moon_mass(6e-5).unwrap());
    for n in [3, 99, 1, 26, 200] {
        rec.frame(n).unwrap();
    }
    assert!(rec.edit_moon_mass(0.0).unwrap());
    let bytes = rec.encode().unwrap();
    let t = Timeline::new(&Replay::decode(&bytes).unwrap());
    let snap = |s: &Session<GpuRing>| {
        let st = s.backend().sim.read_state(s.backend().client());
        (bits(&st), s.backend().sim.moon_gm().to_bits(), s.tick())
    };
    for k in [0u64, 70, 71, 74, 173, 300, 400, 1000] {
        let land = t.landing(k);
        let mut a = open(ctx, &bytes);
        a.frame(k).unwrap();
        let want = snap(&a);
        assert_eq!(want.2, land.tick, "k={k}");
        let mut b = open(ctx, &bytes);
        for _ in 0..k.min(400) {
            b.frame(1).unwrap();
        }
        assert_eq!(snap(&b), want, "k={k} one-step frames");
        let mut c = open(ctx, &bytes);
        let mut left = k;
        for n in [0u64, 17, 120, 0, 3, 64].iter().cycle() {
            if left == 0 {
                break;
            }
            let n = (*n).min(left);
            c.frame(n).unwrap();
            left -= n;
        }
        assert_eq!(snap(&c), want, "k={k} irregular frames");
        // Seek: fresh playback, then whole batches at most 64 steps a call.
        let mut s = open(ctx, &bytes);
        while !s.seek_done(k) {
            s.seek_toward(k, 64).unwrap();
        }
        assert_eq!(snap(&s), want, "k={k} seek");
        // Backward seek from the end: a new playback from the fixture.
        let mut e = open(ctx, &bytes);
        e.frame(u64::MAX).unwrap();
        let replay = std::sync::Arc::clone(e.player().unwrap().replay());
        let mut back =
            Session::play(replay, |r, sc| GpuRing::for_record(ctx, r.header(), &sc)).unwrap();
        while !back.seek_done(k) {
            back.seek_toward(k, u64::MAX).unwrap();
        }
        assert_eq!(snap(&back), want, "k={k} backward seek");
    }
}
