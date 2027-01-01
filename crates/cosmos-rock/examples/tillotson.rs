//! Tillotson's formula, which the crash uses today, held against the same measured shocks:
//! `cargo run --release -p cosmos-rock --example tillotson`.

use cosmos_gas::double::rock::{DENSE, HEAT, IRON, OLIVINE, Rock, tillotson};

/// The speed of the shock that makes matter so fast, km/s both.
fn shock(m: &Rock, up: f64) -> f64 {
    let rho0 = m.rho0 * DENSE;
    let v = up * 1e3;
    let (mut low, mut high) = (v * 1.01, v + 60e3);
    for _ in 0..100 {
        let d = 0.5 * (low + high);
        let p = tillotson(m, rho0 * d / (d - v) / DENSE, 0.5 * v * v / HEAT).0 * DENSE * HEAT;
        if rho0 * d * v < p {
            low = d;
        } else {
            high = d;
        }
    }
    low / 1e3
}

fn main() {
    for (m, name) in [(&OLIVINE, "forsterite"), (&IRON, "iron")] {
        for w in [0.0, 1.0, 2.0, 3.0, 5.0, 8.0, 14.0, 40.0].windows(2) {
            let mut off = vec![];
            for l in include_str!("../data/shocks.txt").lines() {
                let c: Vec<&str> = l.split('\t').collect();
                if c[0] != name {
                    continue;
                }
                let [up, us] = [c[2], c[3]].map(|x| x.parse::<f64>().expect("a number"));
                if up >= w[0] && up < w[1] {
                    off.push(100.0 * (shock(m, up) / us - 1.0));
                }
            }
            if off.is_empty() {
                continue;
            }
            let mean = off.iter().sum::<f64>() / off.len() as f64;
            let worst = off
                .iter()
                .copied()
                .fold(0.0f64, |a, b| if b.abs() > a.abs() { b } else { a });
            println!(
                "{name}, matter at {:.0} to {:.0} km/s: {mean:+.1}% on average, worst {worst:+.1}%",
                w[0], w[1]
            );
        }
    }
}
