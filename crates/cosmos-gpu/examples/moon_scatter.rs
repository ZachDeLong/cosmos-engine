//! How much of the difference between the card and f64 in
//! `marked_set_and_density_match_the_f64_method` is only that close passes amplify the
//! last digit (research/notes/moon-throw.md): the same runs in f64 alone, each with
//! places and speeds nudged by as much as f32 rounds, against the run without.
//!
//! The last column is a run whose moon pulls a tenth too strongly: a fault that the test
//! should tell from the scatter.
//!
//! `cargo run --release -p cosmos-gpu --example moon_scatter -- [NUDGES [TIMES_AS_MANY]]`

use cosmos_core::Vec3;
use cosmos_core::replay::{Header, Receipt};
use cosmos_core::run4::TracerMethod;
use cosmos_core::session::Session;
use cosmos_reference::replay::CpuRing;

/// Half a unit in the last place of an f32 between 0.5 and 1.
const ROUNDS: f64 = 0.5 * f32::EPSILON as f64;

const CASES: [(f64, f64, f64); 10] = [
    (0.7, 0.0, 1e-5),
    (0.7, 0.0, 1e-4),
    (0.7, 0.0, 1e-6),
    (0.6, 0.0, 1e-5),
    (0.85, 0.0, 1e-5),
    (0.7, 0.2, 1e-5),
    (0.643, 0.3, 1e-5),
    (0.7, 0.2, 1e-6),
    (0.8, 0.3, 1e-4),
    (0.7, 0.1, 3e-4),
];

/// Numbers from -1 to 1 (splitmix64).
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) as f64 / u64::MAX as f64 * 2.0 - 1.0
    }

    fn nudge(&mut self, x: &mut Vec3) {
        x.x *= 1.0 + ROUNDS * self.next();
        x.y *= 1.0 + ROUNDS * self.next();
    }
}

struct Ended {
    bins: [i64; 20],
    close: Vec<bool>,
    lost: usize,
}

fn run(
    (a, e, mass): (f64, f64, f64),
    method: TracerMethod,
    n: usize,
    seed: Option<u64>,
    heavier: f64,
) -> Ended {
    let (header, sc) = Header::ring_scenario(12, n as u64).unwrap();
    let mut ring = CpuRing::new(&sc, header.dt).unwrap();
    if let Some(seed) = seed {
        let mut dice = Dice(seed);
        for (r, v) in ring.wh.r.iter_mut().zip(&mut ring.wh.v) {
            dice.nudge(r);
            dice.nudge(v);
        }
    }
    let mut s = Session::record(ring, header, Receipt::default()).unwrap();
    s.use_method(method).unwrap();
    let r: f64 = a * (1.0 - e);
    let v = ((1.0 + mass) * (1.0 + e) / r).sqrt();
    s.frame(40).unwrap();
    s.edit_moon_mass(mass * heavier).unwrap();
    s.place_moon([r, 0.0], [0.0, v]).unwrap();
    s.frame(785).unwrap();
    let ring = s.backend();
    let mut bins = [0; 20];
    for r in &ring.wh.r {
        let k = ((r.norm() - 0.5) / 0.02).floor();
        if (0.0..20.0).contains(&k) {
            bins[k as usize] += 1;
        }
    }
    Ended {
        bins,
        close: ring.passed_close.clone(),
        lost: (0..n).filter(|&i| ring.gone(i)).count(),
    }
}

/// The worst bin that has enough in `b`, which bin, and how many that has.
fn worst(a: &[i64; 20], b: &[i64; 20], least: i64) -> (f64, usize, i64) {
    let off = |k: usize| (a[k] - b[k]).abs() as f64 / b[k] as f64;
    let full = (0..20).filter(|k| b[*k] >= least);
    let k = full.max_by(|i, k| off(*i).total_cmp(&off(*k))).unwrap();
    (off(k), k, b[k])
}

fn main() {
    let number = |k: usize, or: u64| std::env::args().nth(k).map_or(or, |n| n.parse().unwrap());
    let (nudges, times) = (number(1, 14), number(2, 1) as usize);
    for (method, n, least) in [
        (TracerMethod::Kicks, 10_000 * times, 100 * times as i64),
        (
            TracerMethod::AboutMoons,
            20_000 * times,
            1000 * times as i64,
        ),
    ] {
        println!("{method:?}, {n}: worst bin of {nudges} nudged f64 runs against the plain one");
        for case in CASES {
            let (all, wrong): (Vec<Ended>, Ended) = std::thread::scope(|s| {
                let seeds = (0..=nudges).map(|k| (k > 0).then_some(k));
                let wrong = s.spawn(move || run(case, method, n, None, 1.1));
                let hands: Vec<_> = seeds
                    .map(|seed| s.spawn(move || run(case, method, n, seed, 1.0)))
                    .collect();
                let all = hands.into_iter().map(|h| h.join().unwrap()).collect();
                (all, wrong.join().unwrap())
            });
            let (plain, nudged) = all.split_first().unwrap();
            let mut off: Vec<_> = (nudged.iter())
                .map(|x| worst(&x.bins, &plain.bins, least))
                .collect();
            off.sort_by(|a, b| a.0.total_cmp(&b.0));
            let marked = |x: &Ended| {
                let differ = x.close.iter().zip(&plain.close).filter(|(a, b)| a != b);
                100.0 * differ.count() as f64 / n as f64
            };
            let marks = nudged.iter().map(marked).fold(0.0, f64::max);
            let over = off.iter().filter(|o| o.0 > 0.10).count();
            let (most, k, has) = off[off.len() - 1];
            println!(
                "{case:?}: least {:.1}%, middle {:.1}%, most {:.1}% (bin {k} with {has}), {over} over 10%; marks {marks:.3}%; too strong {:.1}%, marks {:.3}%; lost {}, nudged {} to {}",
                100.0 * off[0].0,
                100.0 * off[off.len() / 2].0,
                100.0 * most,
                100.0 * worst(&wrong.bins, &plain.bins, least).0,
                marked(&wrong),
                plain.lost,
                nudged.iter().map(|x| x.lost).min().unwrap(),
                nudged.iter().map(|x| x.lost).max().unwrap(),
            );
        }
    }
}
