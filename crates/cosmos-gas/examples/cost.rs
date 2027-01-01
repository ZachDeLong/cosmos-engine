//! What a round costs, kernel by kernel, from a kept state on, and why: how many boxes and
//! pieces a bunch looks at.
//!
//! `cargo run --release -p cosmos-gas --example cost -- KEPT [key=value ...]`: KEPT is a
//! state from `measure` with `limit=`. star=1 is the Sun of Bonnerot et al. instead of the
//! white dwarf; rounds=, pull=, wide=, eta=, theta=, look=1 (counts on the processor).

use cosmos_gas::card::Card;
use cosmos_gas::gas::{Gas, Law, Pieces};
use cosmos_gas::throw::Throw;
use glam::{Vec3, Vec4};
use std::collections::HashMap;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let keys: HashMap<&str, f64> = args[1..]
        .iter()
        .filter_map(|a| a.split_once('=').map(|(k, v)| (k, v.parse().unwrap())))
        .collect();
    let key = |k: &str, own: f64| keys.get(k).copied().unwrap_or(own);
    let throw = if key("star", 0.0) > 0.5 {
        Throw::bonnerot()
    } else {
        Throw::dwarf()
    };
    let kept = std::fs::read(&args[0]).unwrap();
    let count = (kept.len() - 8 - 64) / 112;
    let card = Card::new().unwrap();
    let wide = key("wide", 1.0) > 0.5;
    let law = Law {
        pull: key("pull", 0.0) as f32,
        theta: key("theta", 0.6) as f32,
        wide,
        eta: key("eta", 1.2) as f32,
        widest: key("widest", f64::from(throw.law().widest)) as f32,
        courant: key("courant", 0.3) as f32,
        ..throw.law()
    };
    let pieces = Pieces {
        place: vec![Vec4::ONE; count],
        speed: vec![Vec4::ONE; count],
        mass: (throw.mass() / count as f64) as f32,
    };
    let gas = Gas::new(&card, &pieces, law);
    gas.go_on(&card, &kept[8..]).unwrap();
    let begin = gas.now(&card).time;
    gas.until(&card, begin + 1e-9, 16);
    let from = gas.now(&card).time;
    let many = key("rounds", 128.0) as u32;
    let began = std::time::Instant::now();
    let mut done = 0;
    while done < many {
        done += gas.until(&card, 0.0, 16);
    }
    let ms = began.elapsed().as_secs_f64() * 1e3 / f64::from(done);
    let now = gas.now(&card);
    println!(
        "{count} pieces from t {from:.1}: {ms:.3} ms a round with all waiting, time won in {done} rounds {:.4}",
        now.time - from
    );
    let mut sum = 0.0;
    for (name, ms) in gas.timed(&card, many) {
        print!("{name} {ms:.3}  ");
        sum += if name == "sort" { ms / 16.0 } else { ms };
    }
    println!(" = {sum:.3} ms a round");
    if key("look", 0.0) > 0.5 {
        look(&card, &gas);
    }
}

/// Boxes looked at, leaves found, those summed over the pieces that need them, and how wide
/// the bunch is and reaches.
type Bunch = (usize, usize, usize, f32, f32);

/// Follows the way of the kernels through the tree for every bunch.
fn look(card: &Card, gas: &Gas) {
    let raw: Vec<Vec4> = bytemuck::pod_collect_to_vec(&card.read(&[&gas.place])[0]);
    // Boxes: low corner with the widest reach, high corner.
    let mut levels: Vec<Vec<(Vec4, Vec3)>> = vec![
        raw.chunks(16)
            .map(|b| {
                let mut own = (Vec4::new(1e30, 1e30, 1e30, 0.0), Vec3::splat(-1e30));
                for p in b.iter().filter(|p| p.w > 0.0) {
                    let w = own.0.w.max(p.w);
                    own.0 = own.0.truncate().min(p.truncate()).extend(w);
                    own.1 = own.1.max(p.truncate());
                }
                own
            })
            .collect(),
    ];
    while levels[levels.len() - 1].len() > 32 {
        let up = levels[levels.len() - 1]
            .chunks(4)
            .map(|b| {
                b.iter().fold(
                    (Vec4::new(1e30, 1e30, 1e30, 0.0), Vec3::splat(-1e30)),
                    |a, n| {
                        (
                            a.0.truncate().min(n.0.truncate()).extend(a.0.w.max(n.0.w)),
                            a.1.max(n.1),
                        )
                    },
                )
            })
            .collect();
        levels.push(up);
    }
    for (name, more, both) in [("dense", 2.24, false), ("push", 2.0, true)] {
        // For each bunch: boxes looked at, leaves found; and what each piece alone needs.
        let mut all: Vec<Bunch> = vec![];
        for b in raw.chunks(64) {
            let live: Vec<Vec4> = b.iter().filter(|p| p.w > 0.0).copied().collect();
            if live.is_empty() {
                continue;
            }
            let (mut boxes, mut leaves, mut alone) = (0, 0, 0);
            let top = levels.len() - 1;
            let mut wait: Vec<(usize, usize)> = (0..levels[top].len()).map(|k| (top, k)).collect();
            while let Some((l, k)) = wait.pop() {
                boxes += 1;
                let (low, high) = levels[l][k];
                let who = live
                    .iter()
                    .filter(|p| {
                        let x = p.truncate();
                        let far = (more * p.w).max(if both { 2.0 * low.w } else { 0.0 });
                        let d = (x - high).max(low.truncate() - x).max(Vec3::ZERO);
                        low.w > 0.0 && d.length_squared() < far * far
                    })
                    .count();
                if who == 0 {
                    continue;
                }
                if l == 0 {
                    leaves += 1;
                    alone += who;
                } else {
                    let end = (4 * k + 4).min(levels[l - 1].len());
                    wait.extend((4 * k..end).map(|k| (l - 1, k)));
                }
            }
            let (mut low, mut high, mut h) = (Vec3::MAX, Vec3::MIN, 0.0f32);
            for p in &live {
                low = low.min(p.truncate());
                high = high.max(p.truncate());
                h = h.max(p.w);
            }
            all.push((boxes, leaves, alone, (high - low).max_element(), h));
        }
        let n = all.len() as f64;
        let mean = |f: &dyn Fn(&Bunch) -> f64| all.iter().map(f).sum::<f64>() / n;
        println!(
            "{name}: {n} bunches; boxes looked at {:.0}, leaves {:.1}, of them needed by one piece {:.1}",
            mean(&|a| a.0 as f64),
            mean(&|a| a.1 as f64),
            mean(&|a| a.2 as f64) / 64.0
        );
        all.sort_by_key(|a| a.1);
        for p in [0.5, 0.9, 0.99, 0.999, 1.0] {
            let a = all[((n - 1.0) * p) as usize];
            println!(
                "  {p}: leaves {}, boxes {}, bunch {:.2} wide, reach {:.2}",
                a.1, a.0, a.3, a.4
            );
        }
        let sum: usize = all.iter().map(|a| a.1).sum();
        let mut own = 0;
        let few = all.len() / 100;
        for a in all.iter().rev().take(few) {
            own += a.1;
        }
        println!(
            "  the worst 1% have {:.0}% of the leaves",
            100.0 * own as f64 / sum as f64
        );
    }
}
