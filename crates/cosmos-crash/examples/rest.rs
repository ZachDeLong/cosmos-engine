//! Tries a world at rest, and says how long the kernels take: `rest [pieces] [time]`.

use cosmos_crash::crash::{CLASSIC, Worlds};
use cosmos_crash::tally::Kept;
use cosmos_crash::world::HOUR;
use cosmos_gas::card::Card;
use std::time::Instant;

fn main() {
    let arg = |k: usize, or: f64| {
        std::env::args()
            .nth(k)
            .and_then(|a| a.parse().ok())
            .unwrap_or(or)
    };
    let (many, long) = (arg(1, 1e5) as usize, arg(2, 10.0));
    let card = Card::new().expect("a card");
    let mut worlds = Worlds::new(&CLASSIC, many);
    for (w, h) in [&worlds.earth, &worlds.theia].iter().zip(&worlds.heaps) {
        println!(
            "mass {:.4} radius {:.4} core {:.4} middle density {:.0} pressure {:.1} GPa; {} pieces, {} iron, {:.4} in all",
            w.mass,
            w.radius,
            w.core,
            w.table[0][1] * 23093.9,
            w.table[0][3] * 1444.8,
            h.pieces.len(),
            h.iron,
            h.total(),
        );
    }
    let say = |worlds: &Worlds, k: usize| {
        let h = &worlds.heaps[k];
        let world = if k == 0 { &worlds.earth } else { &worlds.theia };
        let e = Kept::of(h);
        let mut r: Vec<(f64, usize)> = h
            .pieces
            .iter()
            .enumerate()
            .map(|(i, p)| (p.x.length(), i))
            .collect();
        r.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!(
            "  energy {:.5} (motion {:.6} heat {:.5} weight {:.5}) edge {:.4} (should {:.4})",
            e.energy(),
            e.motion,
            e.heat,
            e.weight,
            r[r.len() * 999 / 1000].0,
            world.radius
        );
        // Density by shells of equal number.
        let shells = 16;
        for s in 0..shells {
            let part = &r[r.len() * s / shells..r.len() * (s + 1) / shells];
            let mean = part.iter().map(|x| x.0).sum::<f64>() / part.len() as f64;
            let rho = part
                .iter()
                .map(|&(_, i)| h.mass(i) * (1.2 / h.pieces[i].h).powi(3))
                .sum::<f64>()
                / part.len() as f64;
            let u = part.iter().map(|&(_, i)| h.pieces[i].u).sum::<f64>() / part.len() as f64;
            let l = world.at(mean);
            println!(
                "    r {mean:.4} density {rho:.4} / {:.4}  heat {u:.5} / {:.5}",
                l[1], l[2]
            );
        }
    };
    for k in 0..2 {
        say(&worlds, k);
    }
    let t = Instant::now();
    worlds.calm(&card, long);
    println!("calmed in {:.1} s", t.elapsed().as_secs_f64());
    for k in 0..2 {
        say(&worlds, k);
    }
    let heap = worlds.meet(&CLASSIC).0;
    let gas = heap.gas(&card);
    let t = Instant::now();
    let rounds = gas.until(&card, 1.0, 32);
    println!(
        "both, {} pieces: {rounds} rounds for 1 unit ({:.2} h) in {:.2} s",
        gas.count,
        1.0 / HOUR,
        t.elapsed().as_secs_f64()
    );
    println!("{:.3?}", gas.timed(&card, 30));
    println!("full {}", gas.now(&card).full);
}
