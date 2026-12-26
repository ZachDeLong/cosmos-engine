//! Close passes in a tilted belt: the belt's method in f32 and f64 against the
//! reference (research/notes/orbit-kernel.md, T1, T2 and T5).
//!
//!     belt_close n=20000 threads=3 thrown star-far

use cosmos_core::Vec3;
use cosmos_core::rng::Rng;
use cosmos_reference::belt::{
    AU, Asteroid, Card, Control, Heavies, JUPITER, Moment, Num, SATURN, ellipse,
};
use cosmos_reference::belt_fine::follow;
use cosmos_reference::moons::Moon;
use std::f64::consts::TAU;
use std::sync::atomic::{AtomicUsize, Ordering};

const METHODS: [&str; 4] = ["f32", "card", "f64", "reference"];

fn planet(id: u32, gm: f64, a: f64, e: f64, angles: [f64; 4]) -> Moon {
    let (r, v) = ellipse(1.0 + gm, a / AU, e, angles);
    Moon { id, gm, r, v }
}

/// The bodies of a case, and for how many years.
fn case(name: &str) -> (Vec<Moon>, f64) {
    let saturn = planet(9, SATURN, 9.5367, 0.054, [0.0434, 1.98, 1.616, 3.2]);
    let jupiter =
        |times: f64, a: f64, e: f64| planet(0, times * JUPITER, a, e, [0.0228, 1.75, 0.257, 0.6]);
    let speed = TAU * AU / 11.862;
    // Comes in from below and passes above, or the other way.
    let star = |y: f64, gm: f64| Moon {
        id: 1,
        gm,
        r: Vec3::new(-16.0, y, 5.0) * (1.0 / AU),
        v: Vec3::new(3.06, 0.9, -0.9) * (1.0 / speed),
    };
    let home = jupiter(1.0, 5.2044, 0.0489);
    let orbits = 20.0 * 11.862;
    match name {
        "home" => (vec![home, saturn], orbits),
        "dragged" => (vec![jupiter(1.0, 3.12, 0.0), saturn], orbits),
        "thrown" => (vec![jupiter(1.0, 3.64, 0.3), saturn], orbits),
        "thrown-x3" => (vec![jupiter(3.0, 3.64, 0.3), saturn], orbits),
        "star-far" => (vec![star(-14.0, 0.5), home, saturn], 12.0),
        "star-near" => (vec![star(-10.5, 0.5), home, saturn], 12.0),
        "star-far-long" => (vec![star(-14.0, 0.5), home, saturn], 200.0),
        "star-near-long" => (vec![star(-10.5, 0.5), home, saturn], 200.0),
        _ => panic!("no case {name}"),
    }
}

/// How one ends: gone, with the star, far, and where.
#[derive(Clone, Copy)]
struct Fate {
    lost: bool,
    gone: bool,
    with: bool,
    far: bool,
    r: Vec3,
}

fn judge(lost: bool, (r, v): (Vec3, Vec3), end: &[Moon]) -> Fate {
    let lost = lost || !r.is_finite() || !v.is_finite();
    let energy = 0.5 * v.norm2() - 1.0 / r.norm();
    let inside = |m: &Moon| (r - m.r).norm() < (m.gm / 3.0).cbrt() * m.r.norm();
    let free = energy >= 0.0;
    let with = !lost && free && end.iter().any(inside);
    let a = -0.5 / energy * AU;
    Fate {
        lost,
        gone: lost || (free && !with),
        with,
        far: lost || free || !(1.8..3.8).contains(&a),
        r,
    }
}

fn run<T: Num>(r: Vec3, v: Vec3, first: &Moment<f64>, at: &[Moment<T>]) -> Asteroid {
    let mut a = Asteroid::new(r, v, first);
    for k in 0..at.len() - 1 {
        a.step(at[k.max(1) - 1].dt, &at[k], &at[k + 1]);
    }
    a
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |key: &str, or: f64| {
        let of = |x: &String| x.strip_prefix(&format!("{key}="))?.parse().ok();
        args.iter().find_map(of).unwrap_or(or)
    };
    let n = get("n", 20_000.0) as usize;
    let threads = get("threads", 3.0) as usize;
    let (tilt, share, parts) = (get("tilt", 0.1), get("share", 0.12), get("parts", 64.0));
    let mut g = Rng::new(get("seed", 77.0) as u64);
    let rayleigh = |g: &mut Rng, s: f64| s * (-2.0 * g.uniform_open0().ln()).sqrt();
    let start: Vec<(Vec3, Vec3)> = (0..n)
        .map(|_| {
            let e = rayleigh(&mut g, 0.1).min(0.3);
            let i = rayleigh(&mut g, tilt.max(1e-12)).min(1.0);
            let a = g.range(2.0, 3.5) / AU;
            let turn = [0; 3].map(|_| g.range(0.0, TAU));
            ellipse(1.0, a, e, [i, turn[0], turn[1], turn[2]])
        })
        .collect();

    for name in args.iter().filter(|x| !x.contains('=')) {
        let clock = std::time::Instant::now();
        let (list, years) = case(name);
        let mut h = Heavies::new(list);
        h.most_parts = parts as u32;
        let mut path = h.follow(0);
        let mut closest = f64::INFINITY;
        while h.years() < years {
            closest = closest.min(h.moons.list[0].r.norm() * AU);
            path.extend(h.follow(1).drain(1..));
        }
        let steps = path.len() - 1;
        let (end, last) = (&path[steps], path[steps - 1].0);
        assert_eq!(end.1.len(), path[0].1.len(), "{name}: a planet was lost");
        let first = Moment::<f64>::new(path[0].0, &path[0].1);
        let single: Vec<Moment<f32>> = path.iter().map(|(d, m)| Moment::new(*d, m)).collect();
        let card: Vec<Moment<Card>> = path.iter().map(|(d, m)| Moment::new(*d, m)).collect();
        let double: Vec<Moment<f64>> = path.iter().map(|(d, m)| Moment::new(*d, m)).collect();
        let one = |&(r, v): &(Vec3, Vec3)| -> [Fate; 4] {
            let whole = |a: Asteroid| judge(a.lost(), a.state(last, &double[steps]), &end.1);
            let mut c = Control::new(r, v);
            for k in 0..steps {
                c.step(path[k.max(1) - 1].0, &double[k], &double[k + 1]);
            }
            [
                whole(run(r, v, &first, &single)),
                whole(run(r, v, &first, &card)),
                judge(c.lost, c.state(last, &double[steps]), &end.1),
                judge(false, follow((r, v), &path, &[steps], share)[0], &end.1),
            ]
        };
        let next = AtomicUsize::new(0);
        let mut all: Vec<(usize, [Fate; 4])> = std::thread::scope(|s| {
            let work = || {
                let mut out = vec![];
                loop {
                    let i = next.fetch_add(64, Ordering::Relaxed);
                    if i >= n {
                        return out;
                    }
                    let some = start[i..(i + 64).min(n)].iter().map(one);
                    out.extend(some.enumerate().map(|(k, x)| (i + k, x)));
                }
            };
            let hands: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
            hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        all.sort_by_key(|x| x.0);
        let all: Vec<[Fate; 4]> = all.into_iter().map(|x| x.1).collect();

        // Rings 0.1 au wide by distance from the Sun, over every `by`th.
        let rings = |k: usize, from: usize, by: usize| {
            let mut b = [0.0f64; 40];
            for x in all.iter().skip(from).step_by(by) {
                let d = x[k].r.norm() * AU;
                if !x[k].gone && (1.0..5.0).contains(&d) {
                    b[((d - 1.0) * 10.0) as usize] += 1.0;
                }
            }
            b
        };
        let truth = rings(3, 0, 1);
        let worst = |a: &[f64; 40], b: &[f64; 40]| {
            let used = (0..40).filter(|&i| truth[i] > n as f64 / 60.0);
            used.map(|i| 100.0 * (a[i] / b[i] - 1.0).abs())
                .fold(0.0, f64::max)
        };
        let chance = worst(&rings(3, 0, 2), &rings(3, 1, 2)) / 2f64.sqrt();
        println!(
            "{name}: {n} for {years:.0} years in {steps} steps, body 0 closest at {closest:.1} au; \
             one share is good to {:.2} points, a ring to {chance:.1} %",
            100.0 * (0.25 / n as f64).sqrt()
        );
        for (k, method) in METHODS.iter().enumerate() {
            let share = |f: &dyn Fn(&Fate) -> bool| {
                100.0 * all.iter().filter(|x| f(&x[k])).count() as f64 / n as f64
            };
            let near = |au: f64| {
                let same = |x: &&[Fate; 4]| (x[k].r - x[3].r).norm() * AU < au;
                100.0 * all.iter().filter(same).count() as f64 / n as f64
            };
            let (mut z2, mut m) = (0.0, 0.0);
            for x in all.iter().map(|x| &x[k]) {
                if !x.far {
                    (z2, m) = (z2 + x.r.z * x.r.z, m + 1.0);
                }
            }
            println!(
                "  {method:9} gone {:6.2} %  with it {:6.2} %  gone or far {:6.2} %  worst ring {:5.1} %  \
                 thick {:.4} au  within 0.01/0.1 au of the reference {:5.1}/{:5.1} %  failed {}",
                share(&|x| x.gone),
                share(&|x| x.with),
                share(&|x| x.far),
                worst(&rings(k, 0, 1), &truth),
                (z2 / f64::max(m, 1.0)).sqrt() * AU,
                near(0.01),
                near(0.1),
                all.iter().filter(|x| x[k].lost).count(),
            );
        }
        println!("  {:.0} s", clock.elapsed().as_secs_f64());
    }
}
