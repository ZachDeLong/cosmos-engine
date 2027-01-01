//! How still a small moon lies: `small MASS [ice] [pieces] [hours] [rest] [calm]`, the mass
//! in kg, `rest` how far from the middle it comes to rest and `calm` for how long, both in
//! the units of `world.rs`.
//! For `research/notes/strength.md`, part A.

use cosmos_crash::crash::{CLASSIC, Case, Worlds};
use cosmos_crash::stuff::Stuff;
use cosmos_crash::world::{HOUR, KMS, Recipe};
use cosmos_gas::card::Card;
use cosmos_gas::double::rock::{DENSE, EARTH, HEAT, RADIUS};
use std::time::Instant;

fn main() -> Result<(), String> {
    let arg = |k: usize, or: f64| {
        let own = std::env::args().nth(k);
        own.map_or(or, |a| a.parse().expect("a number"))
    };
    let (kg, ice) = (arg(1, 2.1e21), arg(2, 0.0));
    let (many, hours) = (arg(3, 1e5), arg(4, 10.0));
    let own = Recipe::new(kg / EARTH, 0.0, ice);
    // `Worlds` wants two; the other is as large and lies far away.
    let case = Case {
        worlds: [own; 2],
        ..CLASSIC
    };
    let card = Card::new()?;
    let mut worlds = Worlds::of(&case.worlds, 2 * many as usize, Stuff::Tables);
    let t = Instant::now();
    worlds.rest = arg(5, worlds.rest);
    worlds.calm(&card, arg(6, 12.0));
    let calmed = t.elapsed().as_secs_f64();
    let world = &worlds.earth;
    let heap = &mut worlds.heaps[0];
    let gas = heap.gas(&card);
    let half = |h: &cosmos_crash::crash::Heap| {
        let mut r: Vec<f64> = h.pieces.iter().map(|p| p.x.length()).collect();
        r.sort_by(f64::total_cmp);
        r[r.len() / 2]
    };
    let before = half(heap);
    let t = Instant::now();
    let rounds = gas.until(&card, hours * HOUR, 32);
    let took = t.elapsed().as_secs_f64();
    let now = gas.now(&card);
    heap.take_from(&now);
    let (_, v) = heap.middle(|_| true);
    let fast = (heap.pieces.iter())
        .map(|p| p.v.distance_squared(v))
        .sum::<f64>()
        / heap.pieces.len() as f64;
    // Pressure against the solution, over that of the middle.
    let gpa = DENSE * HEAT * 1e-9;
    let middle = world.table[0][3];
    let (mut off, mut worst, mut mean, mut n) = (0.0, 0.0f64, 0.0, 0.0);
    for (i, p) in heap.pieces.iter().enumerate() {
        let r = p.x.length();
        if r > 0.5 * world.radius {
            continue;
        }
        let made = heap.made(i);
        let rho = f64::from(now.dense[i].x) * heap.stuff.ratio(made);
        let is = heap.stuff.look(made, rho, p.u).pressure;
        let own = (is - world.at(r)[3]) / world.at(r)[3];
        off += own * own;
        mean += own;
        worst = worst.max(own.abs());
        n += 1.0;
    }
    println!(
        "{kg:.2e} kg, ice {ice}, rest {:.2}, {} pieces, radius {:.1} km, middle {:.4} GPa, escape {:.4} km/s | half radius {:+.3}% | speed {:.3}% of escape | pressure in the inner half: mean {:+.2}%, scatter {:.2}%, worst {:.1}% | {rounds} rounds in {took:.1} s, calmed in {calmed:.1} s, full {}",
        worlds.rest,
        heap.pieces.len(),
        world.radius * RADIUS / 1000.0,
        middle * gpa,
        world.escape() * KMS,
        100.0 * (half(heap) / before - 1.0),
        100.0 * fast.sqrt() / world.escape(),
        100.0 * mean / n,
        100.0 * (off / n).sqrt(),
        100.0 * worst,
        now.full,
    );
    Ok(())
}
