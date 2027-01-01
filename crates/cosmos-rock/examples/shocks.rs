//! Holds the materials against measured shocks, and shows what a hit does:
//! `cargo run --release -p cosmos-rock --example shocks`.

use cosmos_rock::shock::{Block, Hit, flow};
use cosmos_rock::{ALLOY, IRON, Matter, ROCK, WATER};

fn measured(m: &Matter, name: &str, from: &Block) {
    let mut off = vec![];
    for l in include_str!("../data/shocks.txt").lines() {
        let c: Vec<&str> = l.split('\t').collect();
        if c[0] != name {
            continue;
        }
        let [up, us] = [c[2], c[3]].map(|x| x.parse::<f64>().unwrap_or(0.0) * 1e3);
        let (b, d) = m.shock(from, up);
        off.push((up, us, d, b.p, d / us - 1.0, c[4]));
    }
    let own = |a: f64, b: f64| {
        let some: Vec<f64> = off
            .iter()
            .filter(|o| o.0 >= a && o.0 < b)
            .map(|o| o.4)
            .collect();
        let mean = some.iter().sum::<f64>() / some.len().max(1) as f64;
        let worst = some
            .iter()
            .fold(0.0f64, |a, b| if b.abs() > a.abs() { *b } else { a });
        (some.len(), 100.0 * mean, 100.0 * worst)
    };
    println!(
        "{} against {name}, from {:.0} kg/m3",
        m.kind.name(),
        from.rho
    );
    for w in [
        0.0, 1000.0, 2000.0, 3000.0, 5000.0, 8000.0, 14_000.0, 40_000.0,
    ]
    .windows(2)
    {
        let (n, mean, worst) = own(w[0], w[1]);
        if n > 0 {
            println!(
                "  matter at {:5.1} to {:4.1} km/s: {n:3} points, shock {mean:+.1}% on average, worst {worst:+.1}%",
                w[0] / 1e3,
                w[1] / 1e3
            );
        }
    }
}

fn main() {
    let rock = ROCK.rest_at(300.0, 1e5);
    let iron = IRON.rest_at(300.0, 1e5);
    let alloy = ALLOY.rest_at(300.0, 1e5);
    let water = WATER.rest_at(293.0, 1e5);
    let ice = WATER.rest_at(263.0, 1e5);
    println!(
        "at rest: rock {:.0}, iron {:.0}, alloy {:.0}, water {:.1}, ice {:.1} kg/m3",
        rock.rho, iron.rho, alloy.rho, water.rho, ice.rho
    );
    measured(&ROCK, "forsterite", &rock);
    measured(&IRON, "iron", &iron);
    // Iron at rest is another crystal, 2% thinner than the one that pressure makes of it and
    // that the table knows. So: the density of the real one, with the same heat.
    measured(
        &IRON,
        "iron",
        &Block {
            rho: 7873.0,
            ..iron
        },
    );
    measured(&ALLOY, "iron", &alloy);
    measured(&WATER, "water", &water);
    println!(
        "ice against Stewart and Ahrens 2004: shock = 1.700 + 1.440 (matter) km/s from 1.59 km/s on"
    );
    for up in [1600.0, 2000.0, 3000.0, 4000.0, 5000.0] {
        let (b, d) = WATER.shock(&ice, up);
        let l = WATER.look(b.rho, b.u);
        println!(
            "  {:.1} km/s: {:.2}, ours {:.2} ({:+.1}%), {:.1} GPa, {:.0} K, {:.0}% melted",
            up / 1e3,
            1.7 + 1.44 * up / 1e3,
            d / 1e3,
            100.0 * (d / (1700.0 + 1.44 * up) - 1.0),
            b.p / 1e9,
            l.kelvin,
            100.0 * l.melt
        );
    }
    println!("two blocks of the same that hit, and what is left when only 1 bar presses again");
    for (m, a, name) in [
        (&*ROCK, rock, "rock"),
        (&*ALLOY, alloy, "alloy"),
        (&*WATER, ice, "ice"),
    ] {
        for v in [4e3, 8e3, 12e3, 15e3, 20e3, 30e3] {
            let h = Hit::new(m, Block { v: 0.5 * v, ..a }, m, Block { v: -0.5 * v, ..a });
            let b = h.inner[0];
            let l = m.look(b.rho, b.u);
            let end = *m.release(&b, 1e5).last().expect("a state");
            let e = m.look(end.rho, end.u);
            println!(
                "  {name} at {:4.1} km/s: {:6.1} GPa, {:5.0} kg/m3, {:6.0} K, {:3.0}% melted; let go: {:5.0} K, {:3.0}% melted, {:4.1}% vapour; kept to {:.1e}",
                v / 1e3,
                b.p / 1e9,
                b.rho,
                l.kelvin,
                100.0 * l.melt,
                e.kelvin,
                100.0 * e.melt,
                100.0 * e.vapour,
                h.off()
            );
        }
    }
    println!("the simple flow against the exact hit, 400 cells a side");
    for (a, b, x, y, name) in [
        (&*ROCK, &*ROCK, rock, rock, "rock on rock"),
        (&*ALLOY, &*ROCK, alloy, rock, "alloy on rock"),
        (&*WATER, &*ROCK, ice, rock, "ice on rock"),
    ] {
        for v in [4e3, 8e3, 15e3] {
            let h = Hit::new(a, Block { v, ..x }, b, y);
            let (all, t) = flow(&h, a, b, 400, 0.7);
            let mut worst = [0.0f64; 3];
            for s in &all {
                let (want, _) = h.at(s.x, t);
                let near = [h.shocks[0], h.touch, h.shocks[1]]
                    .iter()
                    .any(|w| (s.x - w * t).abs() < 0.05);
                if near || want.p < 1e6 {
                    continue;
                }
                for (w, (a, b)) in worst.iter_mut().zip([
                    (s.block.p, want.p),
                    (s.block.rho, want.rho),
                    (s.block.u, want.u),
                ]) {
                    *w = w.max((a / b - 1.0).abs());
                }
            }
            println!(
                "  {name} at {:.0} km/s: {:.1} GPa; pressure within {:.2}%, density {:.2}%, heat {:.2}%",
                v / 1e3,
                h.inner[0].p / 1e9,
                100.0 * worst[0],
                100.0 * worst[1],
                100.0 * worst[2]
            );
        }
    }
}
