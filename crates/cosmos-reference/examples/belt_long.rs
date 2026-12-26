//! A long time at home: which gaps open in f64, and does anything drift in f32
//! (research/notes/orbit-kernel.md, T3 and T4)? The card's side of T3 is
//! `belt_card long`.
//!
//!     belt_long n=16000 threads=3 only=f64 years=100000,300000,1000000
//!     belt_long n=300 mass=0 years=1000,176000
//!
//! Asteroids start around the four gaps, with Jupiter and Saturn. They are
//! taken out when they have been within a planet's Hill radius, or could reach
//! Mars at a look every [`LOOK`] steps.

use cosmos_core::Vec3;
use cosmos_reference::belt::{
    AU, Asteroid, Card, Control, Heavies, JUPITER, Moment, Num, SATURN, around_gaps, ellipse, gap,
};
use cosmos_reference::moons::Moon;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const GAPS: [(&str, f64); 4] = [("3:1", 3.0), ("5:2", 2.5), ("7:3", 7.0 / 3.0), ("2:1", 2.0)];
const METHODS: [&str; 3] = ["f32", "card", "f64"];
const LOOK: usize = 1024;
/// Closest to the Sun without reaching Mars.
const MARS: f64 = 1.666 / AU;

#[derive(Clone)]
struct One {
    single: Asteroid,
    card: Asteroid,
    double: Control,
    /// Still there, by method.
    here: [bool; 3],
}

/// 1/size of the orbit, and the closest distance on it.
fn orbit((r, v): (Vec3, Vec3)) -> (f64, f64) {
    let al = 2.0 / r.norm() - v.norm2();
    let e = (r * (v.norm2() - 1.0 / r.norm()) - v * r.dot(v)).norm();
    (al, (1.0 - e) / al)
}

fn go<T: Num>(a: &mut Asteroid, here: &mut bool, before: f64, at: &[Moment<T>], end: &Moment<f64>) {
    if !*here {
        return;
    }
    let mut was = T::of(before);
    for k in 0..at.len() - 1 {
        a.step(was, &at[k], &at[k + 1]);
        was = at[k].dt;
    }
    let far = orbit(a.state(was.wide(), end)).1 > MARS;
    *here = !a.lost() && !a.met() && far;
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let find = |key: &str| {
        let key = format!("{key}=");
        args.iter().find_map(|x| x.strip_prefix(&key))
    };
    let get = |key: &str, or: f64| find(key).map_or(or, |x| x.parse().unwrap());
    let (n, threads) = (get("n", 2000.0) as usize, get("threads", 3.0) as usize);
    let (mass, wide) = (get("mass", 1.0), get("wide", 0.05));
    let only: Vec<&str> = find("only").unwrap_or("f32,card,f64").split(',').collect();
    let years: Vec<f64> = find("years")
        .unwrap_or("1000,10000")
        .split(',')
        .map(|x| x.parse().unwrap())
        .collect();
    let planet = |id, gm: f64, a: f64, e, angles| {
        // Without mass there would be no pull at all; this one is lost in rounding.
        let gm = (mass * gm).max(1e-25);
        let (r, v) = ellipse(1.0 + gm, a / AU, e, angles);
        Moon { id, gm, r, v }
    };
    let mut h = Heavies::new(vec![
        planet(0, JUPITER, AU, 0.0489, [0.0228, 1.75, 0.257, 0.6]),
        planet(1, SATURN, 9.5367, 0.054, [0.0434, 1.98, 1.616, 3.2]),
    ]);
    let first = Moment::<f64>::new(h.dt(), &h.moons.list);
    let start = around_gaps(n, wide, get("seed", 91.0) as u64);
    let mut all: Vec<One> = start
        .iter()
        .map(|&(_, r, v)| {
            let a = Asteroid::new(r, v, &first);
            One {
                single: a,
                card: a,
                double: Control::new(r, v),
                here: METHODS.map(|m| only.contains(&m)),
            }
        })
        .collect();
    let clock = std::time::Instant::now();
    let mut before = h.dt();
    for y in years {
        while h.years() < y {
            let path = h.follow(LOOK);
            let double: Vec<Moment<f64>> = path.iter().map(|(d, m)| Moment::new(*d, m)).collect();
            let single: Vec<Moment<f32>> = path.iter().map(|(d, m)| Moment::new(*d, m)).collect();
            let card: Vec<Moment<Card>> = path.iter().map(|(d, m)| Moment::new(*d, m)).collect();
            let end = &double[LOOK];
            let cells: Vec<Mutex<&mut [One]>> = all.chunks_mut(16).map(Mutex::new).collect();
            let next = AtomicUsize::new(0);
            std::thread::scope(|s| {
                for _ in 0..threads {
                    s.spawn(|| {
                        while let Some(c) = cells.get(next.fetch_add(1, Ordering::Relaxed)) {
                            for o in c.lock().unwrap().iter_mut() {
                                let [a, b, c] = &mut o.here;
                                go(&mut o.single, a, before, &single, end);
                                go(&mut o.card, b, before, &card, end);
                                if !*c {
                                    continue;
                                }
                                let mut was = before;
                                for k in 0..LOOK {
                                    o.double.step(was, &double[k], &double[k + 1]);
                                    was = double[k].dt;
                                }
                                let far = orbit(o.double.state(was, end)).1 > MARS;
                                *c = !o.double.lost && !o.double.met && far;
                            }
                        }
                    });
                }
            });
            before = path[LOOK - 1].0;
        }
        let now = Moment::<f64>::new(h.dt(), &h.moons.list);
        println!("{y:9.0} years, {:5.0} s", clock.elapsed().as_secs_f64());
        for (i, name) in METHODS.iter().enumerate().filter(|(_, m)| only.contains(m)) {
            let sizes: Vec<(f64, f64)> = all
                .iter()
                .zip(&start)
                .filter(|(o, _)| o.here[i])
                .map(|(o, s)| {
                    let at = match i {
                        0 => o.single.state(before, &now),
                        1 => o.card.state(before, &now),
                        _ => o.double.state(before, &now),
                    };
                    (AU / orbit(at).0, s.0)
                })
                .collect();
            print!(
                "  {name:4} left {:5.1} %",
                100.0 * sizes.len() as f64 / n as f64
            );
            for (gap_name, ratio) in GAPS {
                let near = |a: f64| (a - gap(ratio)).abs() < 0.5 * wide;
                let was = start.iter().filter(|s| near(s.0)).count() as f64;
                let is = sizes.iter().filter(|x| near(x.0)).count() as f64;
                print!("  {gap_name} {:.3}±{:.3}", is / was, is.sqrt() / was);
            }
            let mut moved: Vec<f64> = sizes.iter().map(|x| x.0 / x.1 - 1.0).collect();
            moved.sort_by(f64::total_cmp);
            let p = |x: f64| moved[(x * (moved.len() - 1) as f64) as usize];
            println!(
                "  size moved: {:.1e}, from {:.1e} to {:.1e}",
                p(0.5),
                p(0.0),
                p(1.0)
            );
        }
    }
}
