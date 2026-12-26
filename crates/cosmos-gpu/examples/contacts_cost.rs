//! What it costs that splashed ice hits the ring (ADR-048).
//!
//! ```text
//! contacts_cost [TRACERS] [DEPTH] [MASS]    50,000,000, 0.1 and 1e-5
//! ```
//!
//! A moon thrown inwards from 0.95. For every step of the ring while it is in
//! there: particles in the zone, and milliseconds until the card is done with
//! one short step on average, with the picture at 1080p, and with a frame in which
//! the ring takes a step, picture included. In the end the whole hit in one call, as a
//! seek takes it: the median and the longest of nine.

use cosmos_core::Vec3;
use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Header};
use cosmos_core::run4::TracerMethod;
use cosmos_core::session::RingBackend;
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::View;
use cosmos_gpu::contacts;
use cosmos_gpu::ring_session::GpuRing;
use cosmos_reference::moons::Moon;
use std::time::Instant;

fn main() {
    let args: Vec<f64> = std::env::args()
        .skip(1)
        .map(|a| a.parse().expect("a number"))
        .collect();
    let get = |k: usize, or: f64| args.get(k).copied().unwrap_or(or);
    let (n, depth, gm) = (get(0, 5e7) as u64, get(1, 0.1), get(2, 1e-5));
    let ctx = GpuContext::new().expect("GPU");
    let (h, sc) = Header::ring_scenario(301, n).expect("scenario");
    let mut ring = GpuRing::new(&ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, None).expect("ring");
    drop(sc);
    let mut m = Moon::circular(0, gm, Vec3::new(0.95, 0.0, 0.0), 1.0);
    m.v += Vec3::new(-0.28, 0.0, 0.0);
    ring.set_method(TracerMethod::Solid).expect("solid");
    ring.start_moons(&[m.state()]).expect("moon");
    let c = &ctx.client;
    ring.sim.set_density(depth).expect("density");
    let mut p = [0.0f32; 16];
    (p[0], p[5], p[15]) = (0.7, 1.1, 1.0);
    let view = |tau| View {
        view_proj: p,
        eye: [0.0, 0.0, 50.0],
        planet_radius: 0.26,
        moon_radius: 0.022,
        tau,
        size: (1920, 1080),
        radial: false,
        gain: 1.0,
    };
    let time = |f: &mut dyn FnMut()| {
        let t = Instant::now();
        f();
        cubecl::future::block_on(c.sync()).expect("sync");
        t.elapsed().as_secs_f64() * 1e3
    };
    // Rings of up to 1 million are drawn as sprites.
    let show = |ring: &GpuRing, tau: f64| match ring.sim.is_compact() {
        true => drop(ring.sim.image(c, view(tau))),
        false => drop(ring.sim.sprites(c, tau)),
    };
    let step_and_show = |ring: &mut GpuRing| {
        ring.sim.want_image(view(0.01 * h.dt));
        ring.advance_batches(&[1], true).expect("step");
        show(ring, 0.01 * h.dt);
    };
    let start = ring.sim.snapshot(c).expect("a copy");
    for k in 0..16 {
        let plan = ring.sim.moons().and_then(contacts::plan);
        let plan = plan.filter(|_| depth > 0.0);
        let Some(plan) = plan else {
            let frame = time(&mut || step_and_show(&mut ring));
            println!("step {k}: no zone, a frame with the ring's step {frame:.2}");
            continue;
        };
        let part = h.dt / plan.parts as f64;
        // The same picture with nothing new to work out, and as many short steps
        // more as there are.
        show(&ring, 0.0);
        let picture = time(&mut || show(&ring, 0.01 * part));
        let all = time(&mut || show(&ring, h.dt * 0.9999));
        let (count, room) = ring.sim.zone_count(c).expect("a zone");
        let frame = time(&mut || step_and_show(&mut ring));
        let each = (all - picture) / (plan.parts - 1) as f64;
        println!(
            "step {k}: {count:?} of {room} places, {} short steps, each {each:.3}, picture {picture:.2}, a frame with the ring's step {frame:.2}",
            plan.parts
        );
    }
    let mut seeks: Vec<f64> = (0..9)
        .map(|_| {
            ring.sim.restore(c, &start);
            cubecl::future::block_on(c.sync()).expect("sync");
            time(&mut || ring.advance_batches(&[1; 13], false).expect("steps"))
        })
        .collect();
    seeks.sort_by(f64::total_cmp);
    println!(
        "13 steps in one call: {:.1} ms, at most {:.1}",
        seeks[4], seeks[8]
    );
}
