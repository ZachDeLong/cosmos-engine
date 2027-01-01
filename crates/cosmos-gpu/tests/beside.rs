//! It makes no difference who compiled a ring's kernels: the thread that steps it, or
//! another one in front of the same device ([`GpuContext::beside`]).
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::Vec3;
use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Header};
use cosmos_core::run4::{MAX_MOONS, MoonState, TracerMethod};
use cosmos_core::session::RingBackend;
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring_session::GpuRing;
use cosmos_reference::moons::Moon;

/// A ring with solid moons in it that fly at each other, in one of its two forms.
fn ring(ctx: &GpuContext, large: bool, moons: usize) -> GpuRing {
    let (h, sc) = Header::ring_scenario(5, 60_000).unwrap();
    let mut ring = match large {
        true => GpuRing::compact(ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, 25_000).unwrap(),
        false => GpuRing::plain(ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, None).unwrap(),
    };
    ring.set_method(TracerMethod::Solid).unwrap();
    let states: Vec<MoonState> = (0..moons)
        .map(|k| {
            let turn = k as f64 / moons as f64 * std::f64::consts::TAU;
            let at = Vec3::new(turn.cos(), turn.sin(), 0.0) * 0.8;
            let mut moon = Moon::circular(k as u32, 1e-5, at, 1.0);
            // Half of them the other way round, and all of them inwards.
            moon.v = moon.v * [1.0, -1.0][k % 2] + at * -0.1;
            moon.state()
        })
        .collect();
    ring.start_moons(&states).unwrap();
    ring
}

type Bits = (Vec<[u32; 4]>, Vec<[u32; 4]>, Vec<[u32; 4]>, u64, usize);

/// All that the run and its picture are made of.
fn play(ctx: &GpuContext, large: bool, moons: usize) -> Bits {
    let mut ring = ring(ctx, large, moons);
    let bits = |v: Vec<[f32; 4]>| v.into_iter().map(|x| x.map(f32::to_bits)).collect();
    for steps in [1, 2, 37, 80] {
        ring.advance(steps).unwrap();
    }
    let (pos, vel) = ring.sim.read_shown(&ctx.client, 0.3 * ring.sim.dt).unwrap();
    let sum = ring.sim.checksum_live(&ctx.client);
    let left = ring.sim.moons().unwrap().list.len();
    (
        bits(ring.sim.read_state(&ctx.client)),
        bits(pos),
        bits(vel),
        sum,
        left,
    )
}

#[test]
fn who_compiles_makes_no_difference() {
    let open = || match GpuContext::new() {
        Ok(ctx) => Some(ctx),
        Err(e) if std::env::var_os("COSMOS_REQUIRE_GPU").is_some() => panic!("no GPU: {e}"),
        Err(_) => None,
    };
    let (Some(one), Some(two)) = (open(), open()) else {
        return;
    };
    let beside = two.beside().expect("a second thread");
    for large in [false, true] {
        for moons in [1, 3, MAX_MOONS] {
            let alone = play(&one, large, moons);
            assert!(one.kernels_made().iter().all(|m| m.server == 0));
            // The other thread plays the same first, and so compiles all of it.
            let there = play(&beside, large, moons);
            let known = two.kernels_made().len();
            let here = play(&two, large, moons);
            let made = two.kernels_made();
            assert!(made.iter().all(|m| m.server == 1), "{:#?}", &made[known..]);
            assert!(alone == here, "large: {large}, {moons} moons");
            assert!(alone == there, "large: {large}, {moons} moons, beside");
            println!("large: {large}, {moons} moons, {} left: the same", here.4);
        }
    }
}
