//! What a question costs on one thread of the processor, next to Tillotson's formula:
//! `cargo run --release -p cosmos-rock --example cost`.

use cosmos_gas::single::rock;
use cosmos_rock::{ALLOY, Matter, ROCK, single::law};
use std::hint::black_box;
use std::time::Instant;

fn main() {
    let many = 1 << 20;
    let mut x = 5u64;
    let mut dice = || {
        x = x
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (x >> 33) as f32 / (1u64 << 31) as f32
    };
    for (name, alike) in [("neighbours alike", true), ("all mixed up", false)] {
        let points: Vec<(f32, f32, bool)> = (0..many)
            .map(|i| {
                let near = (i / 64) as f32 / (many / 64) as f32;
                let (a, b) = if alike {
                    (near + 0.01 * dice(), near * 17.0 % 1.0 + 0.01 * dice())
                } else {
                    (dice(), dice())
                };
                let iron = if alike {
                    i / 64 % 4 == 0
                } else {
                    dice() < 0.25
                };
                (
                    100.0 * 100f32.powf(a) * if iron { 2.0 } else { 1.0 },
                    1e5 * 300f32.powf(b),
                    iron,
                )
            })
            .collect();
        let time = |f: &dyn Fn(f32, f32, bool) -> f32| {
            let mut own: Vec<f64> = (0..9)
                .map(|_| {
                    let start = Instant::now();
                    black_box(points.iter().map(|p| f(p.0, p.1, p.2)).sum::<f32>());
                    start.elapsed().as_secs_f64() * 1e9 / points.len() as f64
                })
                .collect();
            own.sort_by(f64::total_cmp);
            own[4]
        };
        let (a, b): (&Matter, &Matter) = (&ROCK, &ALLOY);
        let none = time(&|r, u, _| r + u);
        let ours = time(&|r, u, iron| law::push(if iron { &b.table } else { &a.table }, r, u).0);
        let old = time(&|r, u, iron| {
            let m = if iron { &rock::IRON } else { &rock::OLIVINE };
            rock::push(m, r / rock::DENSE, u / rock::HEAT).0
        });
        println!(
            "{name}: table {:.1} ns, Tillotson {:.1} ns",
            ours - none,
            old - none
        );
    }
}
