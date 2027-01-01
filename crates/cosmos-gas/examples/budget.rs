//! Where the energy goes while a star is torn and its gas makes a ring: Bonnerot et
//! al.'s run RA5e.8 (`research/notes/gas.md`, 2f).
//!
//! `cargo run --release -p cosmos-gas --example budget -- [key=value ...]` with pieces=,
//! until= (periods), eaten=, courant=, einstein=, alpha=, pull=0, conduct=.
//!
//! All energies are over the mass of the whole star, in units of c^2.

use cosmos_gas::card::Card;
use cosmos_gas::double::law::kept;
use cosmos_gas::film::Stage;
use cosmos_gas::gas::Law;
use cosmos_gas::throw::Throw;
use std::collections::HashMap;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let keys: HashMap<&str, f64> = args
        .iter()
        .filter_map(|a| a.split_once('=').map(|(k, v)| (k, v.parse().unwrap())))
        .collect();
    let key = |k: &str, own: f64| keys.get(k).copied().unwrap_or(own);
    let mut throw = Throw::bonnerot();
    throw.eaten = key("eaten", throw.eaten);
    throw.einstein = key("einstein", throw.einstein);
    let g = throw.einstein;
    let card = Card::new().unwrap();
    let law = Law {
        pull: key("pull", 1.0) as f32,
        courant: key("courant", 0.3) as f32,
        alpha: key("alpha", 1.0) as f32,
        conduct: key("conduct", 1.0) as f32,
        ..throw.law()
    };
    let mut stage = Stage::new(&card, throw, key("pieces", 1e5) as usize, law, (64, 64));
    if key("weight", 0.0) > 0.5 {
        stage.weightless = f64::INFINITY;
    }
    let all = f64::from(stage.gas.count);
    let period = throw.period();
    println!(
        "{} pieces, period {period:.0}, half axis {:.1}",
        stage.gas.count,
        0.5 * (throw.near + throw.far)
    );
    println!(
        "  t/P   eaten | orbits  heat  weight  of the eaten: orbits heat |  sum    off/start | made  | L_z off  | r: 10% 25% 50% 75% 90%  1/<1/r>  in 17-47"
    );
    let mut first = None;
    let every = key("every", 0.5);
    let mut k = 0;
    while f64::from(k) * every <= key("until", 9.0) {
        let t = f64::from(k) * every * period;
        if t > 0.0 {
            stage.go(&card, t);
        }
        k += 1;
        let now = stage.gas.now(&card);
        assert_eq!(now.full, 0);
        let (mut e, mut u, mut l) = ([0.0; 2], [0.0; 2], 0.0);
        let mut r = vec![];
        for i in 0..now.place.len() {
            let gone = usize::from(now.place[i].w <= 0.0);
            let x = now.place[i].truncate().as_dvec3();
            let v = now.speed[i].truncate().as_dvec3();
            let (own, turn) = kept(x, v, g);
            e[gone] += own / all;
            u[gone] += 1.5 * f64::from(now.dense[i].z) / all;
            l += turn.z / all;
            if gone == 0 {
                r.push(x.length());
            }
        }
        r.sort_by(f64::total_cmp);
        // The star's own weight, as if it were a ball: only before it is torn.
        let weight = if k == 1 {
            -6.0 / 7.0 * throw.mass() / throw.radius()
        } else {
            0.0
        };
        let sum = e[0] + e[1] + u[0] + u[1] + weight;
        let (s0, l0) = *first.get_or_insert((sum, l));
        let made = now.made.iter().map(|m| f64::from(*m)).sum::<f64>() / all;
        let part = |p: f64| r[(r.len() as f64 * p) as usize];
        let between = r.iter().filter(|r| (17.0..47.0).contains(*r)).count() as f64;
        println!(
            "{:5.2} {:.4} | {:+.6} {:.6} {:+.6}  {:+.6} {:.6} | {sum:+.6} {:+.2}% | {made:.6} | {:+.2}% | {:.0} {:.0} {:.0} {:.0} {:.0}  {:.0}  {:.2}",
            now.time / period,
            f64::from(now.eaten) / all,
            e[0],
            u[0],
            weight,
            e[1],
            u[1],
            100.0 * (sum - s0) / s0.abs(),
            100.0 * (l / l0 - 1.0),
            part(0.1),
            part(0.25),
            part(0.5),
            part(0.75),
            part(0.9),
            r.len() as f64 / r.iter().map(|r| 1.0 / r).sum::<f64>(),
            between / r.len() as f64,
        );
    }
}
