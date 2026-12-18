//! Encounter fallback harness kernels (EXP-037 P3/P4): compaction finds
//! exactly the tracers inside the radius, and a gather/scatter round trip
//! leaves the state bitwise unchanged.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::scenario::ring_fixture;
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::RingSim;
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

#[test]
fn compaction_and_round_trip() {
    let Some(ctx) = context() else { return };
    let client = &ctx.client;
    let sc = ring_fixture(20_000, 9, true);
    let dt = sc.period / 16.0;
    let mut sim = RingSim::new(ctx, &sc, dt, 0.05).unwrap();
    sim.advance(client, 37);
    let (pos, _) = sim.read_outputs(client);
    let m = sim.moon_relative(sim.time());
    let r = 0.3;
    let mut expect: Vec<u32> = pos
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            let (dx, dy) = (p[0] - m.x as f32, p[1] - m.y as f32);
            dx * dx + dy * dy < (r * r) as f32
        })
        .map(|(i, _)| i as u32)
        .collect();
    let mut got = sim.flag_compact(client, r, sim.n);
    got.sort();
    expect.sort();
    assert!(!expect.is_empty());
    assert_eq!(got, expect);
    let before = sim.read_state(client);
    let (f, u) = sim.gather(client, &got);
    assert_eq!(f.len(), got.len() * 16);
    for (k, &i) in got.iter().enumerate() {
        assert_eq!(&f[k * 16..k * 16 + 4], &before[i as usize][..]);
    }
    sim.scatter(client, &got, &f, &u);
    assert_eq!(sim.read_state(client), before);
    // Moving a record to another tracer's slot does change that tracer.
    let (a, b) = (got[0], got[1]);
    sim.scatter(client, &[b], &f[..16], &u[..2]);
    assert_eq!(sim.read_state(client)[b as usize], before[a as usize]);
}
