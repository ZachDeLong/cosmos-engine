//! How the two moons of the viewer's opening meet, in the ring's units and in those of a
//! real planet (research/notes/ring-moons-break.md).
//! `cargo run --release -p cosmos-reference --example opening_hit [-- DEGREES]`: DEGREES: the
//! second moon so much farther along its orbit.
use cosmos_core::Vec3;
use cosmos_core::replay::MoonMove;
use cosmos_reference::moons::{Moon, Moons, disc_radius};

fn main() {
    let dt = std::f64::consts::TAU * 0.55f64.powf(1.5) / 16.0;
    // By the game's own rule, which shortens a push that would make the orbit too long.
    let at = |id, gm, x: f64, y: f64, p: [f64; 2]| {
        let m = MoonMove::thrown(0, [x, y], p, gm);
        let (r, v) = (Vec3::new(x, y, 0.0), Vec3::new(m.vel[0], m.vel[1], 0.0));
        Moon { id, gm, r, v }
    };
    let by = std::env::args()
        .nth(1)
        .map_or(0.0, |a| a.parse::<f64>().expect("DEGREES"));
    let (s, c) = by.to_radians().sin_cos();
    let second = (0.011 * c + 0.720 * s, 0.011 * s - 0.720 * c);
    println!("second at {second:?}");
    let list = vec![
        at(0, 1e-5, 0.400, -0.895, [-0.219, 0.121]),
        at(1, 1e-5, second.0, second.1, [0.0; 2]),
    ];
    for m in &list {
        println!("{m:?} orbit {:?}", m.orbit(1.0));
    }
    let mut all = Moons::new(1.0, dt, list);
    for k in 0..200 {
        let before = all.clone();
        all.step();
        if let Some(i) = all.impacts.first() {
            let t = (k as f64 + i.at) * dt;
            let near = before.at(i.at * dt * 0.9999);
            println!(
                "dt {dt} hit in step {k}, at {t} = {} periods",
                t / std::f64::consts::TAU
            );
            println!("{i:#?}");
            println!("just before {:?}", near.list);
            let v = i.speed.norm();
            let gm = 2e-5;
            let touch = 2.0 * disc_radius(1e-5);
            println!(
                "speed {v}, graze sine {}, angle {}",
                i.graze(),
                i.graze().asin().to_degrees()
            );
            println!("escape at drawn size {}", (2.0 * gm / touch).sqrt());
            println!("orbit of the middle {:?}", all.list[0].orbit(1.0));
            return;
        }
    }
}
