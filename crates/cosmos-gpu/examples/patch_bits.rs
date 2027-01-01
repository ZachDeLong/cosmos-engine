//! Fingerprints of ring patches of equal pieces, to compare two builds bit by
//! bit: contacts alone, the pull between all pairs, the pull on a mesh, and both
//! kinds of step with a boulder, each also as it is drawn. No window.
//!
//! ```sh
//! cargo run --release -p cosmos-gpu --example patch_bits
//! ```

use cosmos_gpu::GpuContext;
use cosmos_gpu::mesh::Shape;
use cosmos_gpu::patch::boulder::{Boulder, Moves};
use cosmos_gpu::patch::{Patch, Setup, scatter_start, side};

fn mix(h: u64, x: f32) -> u64 {
    (h ^ u64::from(x.to_bits())).wrapping_mul(0x0100_0000_01b3)
}

fn main() {
    let ctx = GpuContext::new().expect("a card");
    let c = &ctx.client;
    for (n, depth, hill, mesh, boulder, steps) in [
        (60_000, 0.5, 0.0, false, false, 1500),
        (20_000, 1.5, 0.81, false, false, 400),
        (60_000, 0.5, 0.81, true, false, 1000),
        (300_000, 1.0, 0.9, true, false, 300),
        (20_000, 0.5, 0.81, false, true, 200),
        (60_000, 0.5, 0.81, true, true, 200),
    ] {
        let size = side(n, depth);
        let (pos, vel) = scatter_start(n, size, hill, 11);
        let setup = Setup {
            size,
            steps: 500,
            restitution: 0.5,
            measure: false,
            hill,
            contacts: true,
            push: 10.0,
        };
        let mut p = Patch::new(c, setup, &pos, &vel).expect("a patch");
        if mesh {
            p.use_mesh(c, Some(Shape::fit(size, n, 0.9)));
        }
        if boulder {
            let b = Boulder {
                pos: [3.0, -7.0, 0.5],
                vel: [30.0, 10.0, 0.0],
                radius: 12.0,
            };
            p.put_boulder(c, &b, 3);
            p.divide(Moves::of(1, p.dt(), 32.0));
        }
        for k in 0..steps {
            p.step(c);
            if k % 50 == 0 {
                cubecl::future::block_on(c.sync()).expect("sync");
            }
        }
        let b = p.bodies(c);
        let all = b.pos.iter().chain(&b.vel).flatten();
        let state = all.fold(0xcbf2_9ce4_8422_2325, |h, x| mix(h, *x));
        let shown = p.shown(c, 0.4 * p.dt());
        let places = p.read_shown(c, &shown);
        let picture = (places.iter().flatten()).fold(0xcbf2_9ce4_8422_2325, |h, x| mix(h, *x));
        let map = c.read_one(shown.cover.map.clone()).expect("read");
        let map = map.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, x| {
            (h ^ u64::from(*x)).wrapping_mul(0x0100_0000_01b3)
        });
        println!(
            "{n} pieces, depth {depth}, Hill {hill}, mesh {mesh}, boulder {boulder}, {steps} \
             steps: state {state:016x}, picture {picture:016x}, map {map:016x}"
        );
    }
}
