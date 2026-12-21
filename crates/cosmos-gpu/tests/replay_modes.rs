//! EXP-047 replay modes (A′ shared ephemeris window, D skipped drawables,
//! F fused batches) against the frozen kernel dispatched once per batch, and
//! snapshot restore and checksums (B, C): every device buffer bit for bit.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::replay::LAST_SUPPORTED_TICK;
use cosmos_core::scenario::ring_fixture;
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::{ReplayMode, RingSim};
use cosmos_gpu::ring_session::hill_radius;
use std::sync::OnceLock;

fn context() -> Option<&'static GpuContext> {
    static CTX: OnceLock<Option<GpuContext>> = OnceLock::new();
    CTX.get_or_init(|| match GpuContext::new() {
        Ok(c) => Some(c),
        Err(e) if std::env::var_os("COSMOS_REQUIRE_GPU").is_some() => {
            panic!("COSMOS_REQUIRE_GPU set but no GPU: {e}")
        }
        Err(_) => None,
    })
    .as_ref()
}

/// State, diagnostics, encounter minimum and drawable outputs as raw
/// words, plus the CPU step and moon G·m bits.
type Bits = (Vec<u32>, Vec<u32>, Vec<u32>, Vec<u32>, (u64, u64));

/// Every mutable device buffer as raw words, plus the CPU step and moon.
fn bits(ctx: &GpuContext, s: &RingSim) -> Bits {
    let c = &ctx.client;
    let st: Vec<u32> = s
        .read_state(c)
        .iter()
        .flatten()
        .map(|x| x.to_bits())
        .collect();
    let (p, v) = s.read_outputs(c);
    let out: Vec<u32> = p
        .iter()
        .chain(v.iter())
        .flatten()
        .map(|x| x.to_bits())
        .collect();
    let em: Vec<u32> = s.read_enc_min(c).iter().map(|x| x.to_bits()).collect();
    (st, s.read_diag(c), em, out, (s.step, s.moon_gm().to_bits()))
}

/// The encounter radius is diagnostic only; 0.5 makes the encounter
/// counters, first-encounter ticks and minimum distances non-trivial.
fn ring(ctx: &GpuContext, n: usize) -> RingSim {
    let sc = ring_fixture(n, 20261217, true);
    let r = 0.5f64.max(3.0 * hill_radius(1e-5, 1.0));
    RingSim::new(ctx, &sc, sc.period / 16.0, r).unwrap()
}

/// Groups of batches separated by moon edits (masses applied between).
fn schedule() -> Vec<(Vec<u64>, Option<f64>)> {
    let mut g1 = vec![1u64; 40];
    g1.extend([2, 3, 5, 8, 64, 1, 1, 13]);
    let g2 = vec![1024, 1, 1, 2];
    let mut g3 = vec![1u64; 300];
    g3.extend([700, 300, 25]);
    vec![
        (g1, Some(6e-5)),
        (vec![3], Some(0.0)),
        (g2, Some(3e-5)),
        (g3, None),
    ]
}

/// Start of a run: optionally placed so that `then` more steps end exactly
/// at the last supported tick (EXP-050: no request may pass it, so replay
/// modes are compared up to it; before EXP-050 this crossed the 2³² wrap,
/// where the incumbent skips a dispatch's steps, EXP-048), and with tracer 0
/// given a radial residual velocity no drift can handle, so its first drift
/// fails and fills it with NaN.
fn start(ctx: &GpuContext, n: usize, near_limit: Option<u64>) -> RingSim {
    let c = &ctx.client;
    let mut s = ring(ctx, n);
    if let Some(then) = near_limit {
        s.step = LAST_SUPPORTED_TICK - then - 1;
        s.advance(c, 1);
    }
    let (mut f, u) = s.gather(c, &[0]);
    f[1] = 5.0;
    s.scatter(c, &[0], &f, &u);
    s
}

/// Steps in [`schedule`].
fn schedule_steps() -> u64 {
    schedule().iter().map(|(g, _)| g.iter().sum::<u64>()).sum()
}

fn run(ctx: &GpuContext, n: usize, mode: Option<ReplayMode>) -> RingSim {
    run_at(ctx, n, mode, false)
}

fn run_at(ctx: &GpuContext, n: usize, mode: Option<ReplayMode>, near_limit: bool) -> RingSim {
    let mut s = start(ctx, n, near_limit.then(schedule_steps));
    for (g, edit) in schedule() {
        match mode {
            None => {
                for b in g {
                    s.advance(&ctx.client, b);
                }
            }
            Some(m) => s.advance_batches(&ctx.client, &g, m, true),
        }
        if let Some(m) = edit {
            s.set_moon_gm(m).unwrap();
        }
    }
    s
}

#[test]
fn replay_modes_match_per_batch_bitwise() {
    let Some(ctx) = context() else { return };
    for n in [4096usize, 100_000] {
        let reference = run(ctx, n, None);
        let want = bits(ctx, &reference);
        let modes = [
            (
                "A′",
                ReplayMode {
                    shared_window: true,
                    ..Default::default()
                },
            ),
            (
                "D",
                ReplayMode {
                    skip_draw: true,
                    ..Default::default()
                },
            ),
            (
                "F",
                ReplayMode {
                    fused: true,
                    ..Default::default()
                },
            ),
            (
                "D+F",
                ReplayMode {
                    fused: true,
                    skip_draw: true,
                    ..Default::default()
                },
            ),
            (
                "A′+D+F",
                ReplayMode {
                    shared_window: true,
                    fused: true,
                    skip_draw: true,
                },
            ),
        ];
        for (name, m) in modes {
            let got = bits(ctx, &run(ctx, n, Some(m)));
            assert_eq!(got.4, want.4, "{name} n={n}: step or moon");
            assert!(got.0 == want.0, "{name} n={n}: state differs");
            assert!(got.1 == want.1, "{name} n={n}: diagnostics differ");
            assert!(got.2 == want.2, "{name} n={n}: encounter minimum differs");
            assert!(got.3 == want.3, "{name} n={n}: drawable outputs differ");
        }
        // Encounters, a Newton failure and the non-finite flag were exercised.
        let enc: u64 = want.1.chunks(8).map(|d| d[3] as u64).sum();
        assert!(enc > 0, "no encounter steps at n={n}");
        assert!(want.1[2] > 0 && want.1[5] == 1, "tracer 0 did not fail");
        assert!(f32::from_bits(want.0[0]).is_nan());
    }
    // Up to the last supported tick (EXP-050 D10; before EXP-050 this
    // crossed the 2³² wrap, which no request may now reach).
    let n = 4096;
    let want = bits(ctx, &run_at(ctx, n, None, true));
    assert_eq!(
        want.4.0, LAST_SUPPORTED_TICK,
        "schedule did not end at the limit"
    );
    let all = ReplayMode {
        shared_window: true,
        fused: true,
        skip_draw: true,
    };
    for m in [
        ReplayMode {
            fused: true,
            ..Default::default()
        },
        all,
    ] {
        let mut s = run_at(ctx, n, Some(m), true);
        assert!(bits(ctx, &s) == want, "{m:?} up to the limit");
        // One step more is refused in every mode, with nothing changed.
        assert!(s.try_advance_batches(&ctx.client, &[1], m, true).is_err());
        assert!(s.try_advance(&ctx.client, 1).is_err());
        assert!(bits(ctx, &s) == want, "{m:?} after a refusal");
    }
}

#[test]
fn snapshot_restore_and_checksum() {
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let mut s = ring(ctx, 20_000);
    s.advance(c, 37);
    let at = bits(ctx, &s);
    let snap = s.snapshot(c).unwrap();
    let sum0 = s.checksum(c, &snap);
    assert_eq!(sum0, s.checksum(c, &snap), "checksum not deterministic");
    s.set_moon_gm(6e-5).unwrap();
    s.advance(c, 50);
    let later = s.snapshot(c).unwrap();
    assert_ne!(sum0, s.checksum(c, &later));
    s.restore(c, &snap);
    assert_eq!(bits(ctx, &s), at, "restore differs");
    assert_eq!(s.edits.len(), 0);
    // Continuing after a restore equals continuing from the original.
    let mut fresh = ring(ctx, 20_000);
    fresh.advance(c, 37);
    fresh.advance(c, 11);
    s.advance(c, 11);
    assert_eq!(bits(ctx, &s), bits(ctx, &fresh));
}

/// V8 negative control for A′: overwriting one ephemeris buffer in place
/// between queued dispatches, with no sync and distinct contents per
/// dispatch. Reported either way; equality means CubeCL's
/// flush-before-write ordering held (and that this test cannot show a
/// hazard), a mismatch means the test has detection power.
#[test]
fn in_place_window_negative_control() {
    let Some(ctx) = context() else { return };
    for n in [4096usize, 100_000] {
        let mut a = ring(ctx, n);
        let mut b = ring(ctx, n);
        let mut batches = vec![1u64; 200];
        batches.extend([3, 5, 8, 2, 1, 64]);
        for &x in &batches {
            a.advance(&ctx.client, x);
        }
        b.advance_in_place_window(&ctx.client, &batches);
        let same = bits(ctx, &a) == bits(ctx, &b);
        eprintln!(
            "V8 negative control n={n}: in-place window equal to per-dispatch allocation: {same}"
        );
        assert!(
            same,
            "in-place ephemeris writes overtook queued dispatches at n={n}"
        );
    }
}

/// EXP-047 O6: the analytic upload model equals the write-site counter for
/// setup and for every call, in every replay mode, across edits, a 0-step
/// batch, a batch over the fused cap and the 2³² wrap.
#[test]
fn analytic_upload_model_matches_counter() {
    use cosmos_gpu::ring_session::{expected_setup_bytes, expected_upload_bytes};
    let Some(ctx) = context() else { return };
    let n = 4096;
    assert_eq!(ring(ctx, n).upload_bytes, expected_setup_bytes(n as u64));
    let modes = [
        ReplayMode::default(),
        ReplayMode {
            shared_window: true,
            fused: false,
            skip_draw: false,
        },
        ReplayMode {
            shared_window: false,
            fused: false,
            skip_draw: true,
        },
        ReplayMode {
            shared_window: false,
            fused: true,
            skip_draw: false,
        },
        ReplayMode {
            shared_window: false,
            fused: true,
            skip_draw: true,
        },
        ReplayMode {
            shared_window: true,
            fused: true,
            skip_draw: false,
        },
        ReplayMode {
            shared_window: true,
            fused: false,
            skip_draw: true,
        },
        ReplayMode {
            shared_window: true,
            fused: true,
            skip_draw: true,
        },
    ];
    let mut groups: Vec<Vec<u64>> = schedule().into_iter().map(|(g, _)| g).collect();
    groups.push(vec![5, 0, 7, 2000, 3, 1024, 1, 900, 200]);
    let total: u64 = groups.iter().flatten().sum();
    for near_wrap in [false, true] {
        for m in modes {
            // Near the limit: the groups end exactly at it (EXP-050 D10).
            let mut s = start(ctx, n, near_wrap.then_some(total));
            for g in &groups {
                let before = s.upload_bytes;
                let want = expected_upload_bytes(s.step, g, m);
                if m == ReplayMode::default() {
                    for &b in g {
                        s.advance(&ctx.client, b);
                    }
                } else {
                    s.advance_batches(&ctx.client, g, m, true);
                }
                assert_eq!(
                    s.upload_bytes - before,
                    want,
                    "mode {m:?} near_wrap {near_wrap} group {g:?}"
                );
            }
        }
    }
}
