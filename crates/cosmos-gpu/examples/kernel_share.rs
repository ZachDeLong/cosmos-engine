//! What a picture of a large ring is made of: milliseconds for a step, for a picture
//! between two steps, and for both, with solid moons and without.
//!
//!   kernel_share PARTICLES...

use cosmos_core::run4::{MoonState, TracerMethod};
use cosmos_core::scenario::RingKind;
use cosmos_core::session::RingBackend;
use cosmos_gpu::compact::{CHUNK, View};
use cosmos_gpu::context::GpuContext;
use cosmos_gpu::loading::{Progress, ring_in};
use cosmos_reference::moons::Moon;
use std::time::Instant;

fn view(tau: f64) -> View {
    let mut m = [0.0f32; 16];
    (m[0], m[5], m[15]) = (0.5, 0.9, 1.0);
    View {
        view_proj: m,
        eye: [0.0, 0.0, 50.0],
        planet_radius: 0.26,
        moon_radius: 0.022,
        tau,
        size: (2560, 1440),
        radial: false,
        gain: 1.0,
    }
}

fn main() {
    let ctx = GpuContext::new().expect("a card");
    println!("{}", ctx.adapter_summary());
    let sync = || cubecl::future::block_on(ctx.client.sync()).unwrap();
    for n in std::env::args().skip(1) {
        let n: u64 = n.parse().unwrap();
        for moons in [0, 1, 2, 4, 8] {
            let kind = RingKind::Standard;
            let made = ring_in(&ctx, kind, 0, n, CHUNK, 8, &Progress::default());
            let mut ring = made.unwrap().1;
            if moons > 0 {
                ring.set_method(TracerMethod::Solid).unwrap();
                let states: Vec<MoonState> = (0..moons)
                    .map(|k| {
                        let turn = k as f64 / moons as f64 * std::f64::consts::TAU;
                        let at = cosmos_core::Vec3::new(turn.cos(), turn.sin(), 0.0) * 0.7;
                        Moon::circular(k, 1e-5, at, 1.0).state()
                    })
                    .collect();
                ring.start_moons(&states).unwrap();
            }
            let dt = ring.sim.dt;
            // The middle of 40 of each, after 5 that do not count.
            let mut line = format!("{n:>9} particles, {moons} solid moons:");
            for what in ["step", "picture", "step and picture"] {
                let mut all = vec![];
                for k in 0..45 {
                    let at = Instant::now();
                    if what == "step" {
                        ring.advance(1).unwrap();
                    } else if what == "picture" {
                        let see = view((0.2 + 0.01 * k as f64) * dt);
                        let _ = ring.sim.image(&ctx.client, see);
                    } else {
                        let see = view(0.0);
                        ring.sim.want_image(see);
                        ring.advance(1).unwrap();
                        let _ = ring.sim.image(&ctx.client, see);
                    }
                    sync();
                    all.push(at.elapsed().as_secs_f64() * 1e3);
                }
                let mut all = all.split_off(5);
                all.sort_by(f64::total_cmp);
                line += &format!(" {what} {:.2} ms;", all[20]);
            }
            println!("{line}");
        }
    }
}
