//! Tests of the gas against what others know (research/notes/gas-true.md), at any number
//! of pieces. Prints one line for each number, and tables into OUT.
//!
//! `cargo run --release -p cosmos-gas --example trial -- OUT CASE [key=value ...]`
//! with CASE noh, evrard, tube, sod, blast, gresho, shear, ring, rest, apart, pulls or cost, and
//! pieces= or along=, until=, fade=0 (friction always on), least=, decay=, alpha=,
//! conduct=, theta=, fine=0 (no quadrupoles), courant=, wide=0 (pieces spread as a spline, not as Wendland's function), eta=.

use cosmos_gas::card::Card;
use cosmos_gas::gas::{Fade, Gas, Law, Now, Pieces};
use cosmos_gas::star::Star;
use cosmos_gas::trial::{self, Kept, Tube};
use glam::DVec3;
use std::collections::HashMap;
use std::f64::consts::TAU;
use std::io::Write;

struct Run<'a> {
    card: &'a Card,
    out: String,
    keys: HashMap<String, f64>,
}

impl Run<'_> {
    fn key(&self, k: &str, own: f64) -> f64 {
        self.keys.get(k).copied().unwrap_or(own)
    }

    fn law(&self, own: Law) -> Law {
        let key = |k: &str, own: f32| self.key(k, f64::from(own)) as f32;
        Law {
            alpha: key("alpha", own.alpha),
            beta: key("beta", own.beta),
            conduct: key("conduct", own.conduct),
            theta: key("theta", own.theta),
            courant: key("courant", own.courant),
            force: key("force", own.force),
            longest: key("longest", own.longest),
            wide: self.key("wide", 1.0) > 0.5,
            fine: self.key("fine", 1.0) > 0.5,
            eta: key("eta", own.eta),
            fade: [None, Some(Fade::PAPER)][self.key("fade", 1.0) as usize].map(|f| Fade {
                least: key("least", f.least),
                decay: key("decay", f.decay),
            }),
            ..own
        }
    }

    fn table(&self, name: &str, head: &str, rows: impl Iterator<Item = Vec<f64>>) {
        let mut to = std::io::BufWriter::new(
            std::fs::File::create(format!("{}-{name}.csv", self.out)).unwrap(),
        );
        writeln!(to, "{head}").unwrap();
        for row in rows {
            let row: Vec<String> = row.iter().map(|x| format!("{x:.6e}")).collect();
            writeln!(to, "{}", row.join(",")).unwrap();
        }
    }

    /// On to a moment, and what the pieces are then.
    fn go(&self, gas: &Gas, time: f64) -> Now {
        // The last way in single rounds, so that it stops at the moment and not beyond.
        let each = 16;
        let now = gas.now(self.card).time;
        let longest = f64::from(gas.law.longest);
        let mut near = now;
        while near + f64::from(each) * longest < time {
            gas.until(self.card, near, each);
            near = gas.now(self.card).time;
        }
        gas.until(self.card, time - 1e-3 * longest, 1);
        let now = gas.now(self.card);
        assert_eq!(now.full, 0, "something did not fit");
        now
    }
}

fn mean(all: impl Iterator<Item = f64>) -> f64 {
    let (mut sum, mut n) = (0.0, 0.0);
    for x in all {
        sum += x;
        n += 1.0;
    }
    sum / n
}

/// Means over bins of `wide`, from 0 on, of several numbers of each piece.
fn bins<const N: usize>(
    wide: f64,
    many: usize,
    all: impl Iterator<Item = (f64, [f64; N])>,
) -> Vec<(f64, f64, [f64; N])> {
    let mut to = vec![(0.0, [0.0; N]); many];
    for (x, y) in all {
        if x >= 0.0 && ((x / wide) as usize) < many {
            let b = &mut to[(x / wide) as usize];
            b.0 += 1.0;
            for k in 0..N {
                b.1[k] += y[k];
            }
        }
    }
    to.iter()
        .enumerate()
        .filter(|(_, b)| b.0 > 0.0)
        .map(|(k, b)| ((k as f64 + 0.5) * wide, b.0, b.1.map(|y| y / b.0)))
        .collect()
}

fn kept(name: &str, first: &Kept, now: &Kept, over: f64) {
    println!(
        "{name}: energy {:.6} of {:.6}, off by {:+.3e} of {over:.4}; impulse {:.2e}; angular momentum {:.6} from {:.6}",
        now.energy(),
        first.energy(),
        (now.energy() - first.energy()) / over,
        (now.impulse - first.impulse).length(),
        now.turn.length(),
        first.turn.length(),
    );
}

fn steps(now: &Now) -> String {
    let mut bins = [0u32; 13];
    for i in now.alive() {
        bins[now.dense[i].w as usize & 15] += 1;
    }
    format!("{bins:?}")
}

fn noh(run: &Run) {
    let pieces = trial::noh(run.card, run.key("pieces", 1e5) as usize);
    let mass = f64::from(pieces.mass);
    let gas = Gas::new(run.card, &pieces, run.law(Law::default()));
    let first = Kept::of(&gas.now(run.card), mass, &gas.law);
    let now = run.go(&gas, run.key("until", 0.6));
    let t = now.time;
    let shock = t / 3.0;
    let all = || {
        now.alive().map(|i| {
            let x = now.place[i].truncate().as_dvec3();
            let r = x.length();
            let v = now.speed[i].truncate().as_dvec3().dot(x) / r;
            let (rho, p) = (f64::from(now.dense[i].x), f64::from(now.dense[i].z));
            (r, [rho, rho * p, v, f64::from(now.fade[i])])
        })
    };
    let table = bins(shock / 50.0, 150, all());
    run.table(
        "noh",
        "r,many,density,pressure,speed,friction",
        table
            .iter()
            .map(|b| [vec![b.0, b.1], b.2.to_vec()].concat()),
    );
    let plateau = |k: usize| {
        mean(
            all()
                .filter(|a| a.0 > 0.3 * shock && a.0 < 0.8 * shock)
                .map(|a| a.1[k]),
        )
    };
    let spread = {
        let m = plateau(0);
        mean(
            all()
                .filter(|a| a.0 > 0.3 * shock && a.0 < 0.8 * shock)
                .map(|a| (a.1[0] - m).powi(2)),
        )
        .sqrt()
            / m
    };
    // The shock is where half of the speed is gone.
    let place = table.iter().find(|b| b.2[2] < -0.5).map_or(0.0, |b| b.0);
    let ahead = mean(
        all()
            .filter(|a| a.0 > 1.5 * shock && a.0 < 1.7 * shock)
            .map(|a| a.1[0] / (1.0 + t / a.0).powi(2)),
    );
    println!(
        "noh {} pieces t {t:.4}: density {:.2} (64), scatter {:.1}%, pressure {:.2} (21.33), speed left {:.4}, middle {:.1}, shock {place:.4} ({shock:.4}), ahead of it {ahead:.3} (1), reach there {:.4}, {}",
        gas.count,
        plateau(0),
        100.0 * spread,
        plateau(1),
        plateau(2),
        table[2].2[0],
        1.2 * (mass / 64.0).cbrt(),
        steps(&now),
    );
    kept("noh", &first, &Kept::of(&now, mass, &gas.law), first.motion);
}

fn evrard(run: &Run) {
    let pieces = trial::evrard(run.card, run.key("pieces", 1e5) as usize);
    let mass = f64::from(pieces.mass);
    let law = Law {
        pull: 1.0,
        ..Default::default()
    };
    let gas = Gas::new(run.card, &pieces, run.law(law));
    let first = Kept::of(&gas.now(run.card), mass, &gas.law);
    let mut rows = vec![];
    let every = run.key("every", 0.1);
    let mut time = 0.0;
    let mut worst = 0.0f64;
    while time < run.key("until", 3.0) - 1e-9 {
        time += every;
        let now = run.go(&gas, time);
        let own = Kept::of(&now, mass, &gas.law);
        let off = own.energy() - first.energy();
        worst = if off.abs() > worst.abs() { off } else { worst };
        rows.push(vec![
            now.time,
            own.motion,
            own.heat,
            own.weight,
            own.energy(),
        ]);
        if (time - 0.8).abs() < 0.5 * every {
            let all = now.alive().map(|i| {
                let x = now.place[i].truncate().as_dvec3();
                let r = x.length();
                let v = now.speed[i].truncate().as_dvec3().dot(x) / r;
                let (rho, p) = (f64::from(now.dense[i].x), f64::from(now.dense[i].z));
                let up = (r.log10() + 3.0) * 20.0;
                (
                    up,
                    [r, rho, v, p / rho.powf(2.0 / 3.0), f64::from(now.fade[i])],
                )
            });
            run.table(
                "profile",
                "time,many,r,density,speed,entropy,friction",
                bins(1.0, 70, all)
                    .iter()
                    .map(|b| [vec![now.time, b.1], b.2.to_vec()].concat()),
            );
        }
        println!("evrard t {:.3}: {own:?} {}", now.time, steps(&now));
    }
    run.table("energy", "time,motion,heat,weight,energy", rows.into_iter());
    println!(
        "evrard {} pieces: energy at worst off by {worst:+.5}, {:+.2}% of the weight at first",
        gas.count,
        100.0 * worst / first.weight.abs()
    );
    let last = Kept::of(&gas.now(run.card), mass, &gas.law);
    kept("evrard", &first, &last, first.weight.abs());
}

fn tube(run: &Run, sod: bool) {
    let exact = if sod {
        Tube::new(5.0 / 3.0, [1.0, 0.0, 1.0], [0.125, 0.0, 0.1])
    } else {
        Tube::new(1.4, [1.0, 0.0, 1000.0], [1.0, 0.0, 0.1])
    };
    let along = run.key("along", if sod { 256.0 } else { 400.0 }) as usize;
    // Twice as many layers where the thin side has half of them.
    let (pieces, side) = trial::tube(&exact, along, if sod { 16 } else { 8 });
    let mass = f64::from(pieces.mass);
    let end = run.key("until", if sod { 0.1 } else { 0.01 });
    let law = Law {
        gamma: exact.gamma as f32,
        longest: (end / 20.0) as f32,
        side,
        ..Default::default()
    };
    let gas = Gas::new(run.card, &pieces, run.law(law));
    let first = Kept::of(&gas.now(run.card), mass, &gas.law);
    let now = run.go(&gas, end);
    let t = now.time;
    let gm = exact.gamma - 1.0;
    // Density, speed, heat, pressure, friction.
    let all = || {
        now.alive()
            .map(|i| {
                let x = f64::from(now.place[i].x);
                let (rho, p) = (f64::from(now.dense[i].x), f64::from(now.dense[i].z));
                (
                    // The box goes from 0 to 2, and the wall was at 1.
                    x - 1.0,
                    [
                        rho,
                        f64::from(now.speed[i].x),
                        p / gm,
                        rho * p,
                        f64::from(now.fade[i]),
                    ],
                )
            })
            .filter(|a| a.0.abs() < 0.5)
    };
    let right = |x: f64| {
        let [rho, v, p] = exact.at(x / t);
        [rho, v, p / rho / gm, p]
    };
    let mut l2 = [0.0; 4];
    let mut most = [0.0f64; 4];
    let mut n = 0.0;
    for (x, y) in all() {
        let r = right(x);
        for k in 0..4 {
            l2[k] += (y[k] - r[k]).powi(2);
            most[k] = most[k].max(r[k].abs());
        }
        n += 1.0;
    }
    let l2: Vec<String> = (0..4)
        .map(|k| format!("{:.4}", (l2[k] / n).sqrt() / most[k]))
        .collect();
    let front = exact.shock() * t;
    let table = bins(1.0 / along as f64, along, all().map(|a| (a.0 + 0.5, a.1)));
    let place = table
        .iter()
        .rfind(|b| b.2[1] > 0.5 * exact.v)
        .map_or(0.0, |b| b.0 - 0.5);
    let between = |k: usize| {
        mean(
            all()
                .filter(|a| a.0 > exact.v * t + 0.2 * (front - exact.v * t))
                .filter(|a| a.0 < front - 0.3 * (front - exact.v * t))
                .map(|a| a.1[k]),
        )
    };
    run.table(
        "tube",
        "x,many,density,speed,heat,pressure,friction,density0,speed0,heat0,pressure0",
        table.iter().map(|b| {
            [
                vec![b.0 - 0.5, b.1],
                b.2.to_vec(),
                right(b.0 - 0.5).to_vec(),
            ]
            .concat()
        }),
    );
    let behind = right(front * 0.9999);
    println!(
        "tube {} pieces, {along} to a length, t {t:.5}: L2 of density, speed, heat, pressure {}; behind the shock {:.4} ({:.4}), {:.4} ({:.4}), pressure {:.4} ({:.4}); shock at {place:.4} ({front:.4}); {}",
        gas.count,
        l2.join(" "),
        between(0),
        behind[0],
        between(1),
        behind[1],
        between(3),
        behind[3],
        steps(&now),
    );
    let last = Kept::of(&now, mass, &gas.law);
    kept("tube", &first, &last, first.energy());
}

fn blast(run: &Run) {
    let pieces = trial::blast(run.key("pieces", 1e5) as usize);
    let mass = f64::from(pieces.mass);
    let gas = Gas::new(run.card, &pieces, run.law(Law::default()));
    let first = Kept::of(&gas.now(run.card), mass, &gas.law);
    let mut before: Option<(f64, f64)> = None;
    for time in [0.03, 0.06] {
        let now = run.go(&gas, time);
        let wide = 0.6 / 240.0;
        let table = bins(
            wide,
            240,
            now.alive().map(|i| {
                (
                    f64::from(now.place[i].truncate().length()),
                    [f64::from(now.dense[i].x)],
                )
            }),
        );
        let peak = table.iter().map(|b| b.2[0]).fold(0.0, f64::max);
        let place = table
            .iter()
            .rfind(|b| b.2[0] > 0.5 * (1.0 + peak))
            .map_or(0.0, |b| b.0);
        // Sedov's number for 5/3 is 1.1517 (tests/known.rs works it out).
        let exact = 1.1517 * now.time.powf(0.4);
        print!(
            "blast {} pieces t {:.4}: shock at {place:.4} ({exact:.4}, {:+.2}%), peak {peak:.2} of 4",
            gas.count,
            now.time,
            100.0 * (place / exact - 1.0)
        );
        if let Some((t, x)) = before {
            let fast = (now.time.powf(0.4) - t.powf(0.4)) * 1.1517;
            print!(
                ", way since then {:+.2}%",
                100.0 * ((place - x) / fast - 1.0)
            );
        }
        println!(", {}", steps(&now));
        before = Some((now.time, place));
        let last = Kept::of(&now, mass, &gas.law);
        kept("blast", &first, &last, first.energy());
    }
}

fn gresho(run: &Run) {
    let along = run.key("along", 64.0) as usize;
    let (pieces, side) = trial::vortex(along, run.key("layers", 8.0) as usize);
    let mass = f64::from(pieces.mass);
    let law = Law {
        side,
        ..Default::default()
    };
    let gas = Gas::new(run.card, &pieces, run.law(law));
    let around = |now: &Now| -> f64 {
        now.alive()
            .map(|i| {
                let d = now.place[i].truncate().as_dvec3() - DVec3::new(0.5, 0.5, 0.0);
                mass * (d * DVec3::new(1.0, 1.0, 0.0))
                    .cross(now.speed[i].truncate().as_dvec3())
                    .z
            })
            .sum()
    };
    let begin = gas.now(run.card);
    let first = Kept::of(&begin, mass, &gas.law);
    let turn = around(&begin);
    for time in [1.0, 2.0, 3.0] {
        if time > run.key("until", 3.0) {
            break;
        }
        let now = run.go(&gas, time);
        let all = || {
            now.alive().map(|i| {
                let d = now.place[i].truncate().as_dvec3() - DVec3::new(0.5, 0.5, 0.0);
                let r = d.x.hypot(d.y);
                let v = now.speed[i].truncate().as_dvec3();
                (
                    r,
                    [
                        (d.x * v.y - d.y * v.x) / r,
                        v.length_squared(),
                        f64::from(now.fade[i]),
                    ],
                )
            })
        };
        let table = bins(0.02, 25, all());
        let peak = table.iter().map(|b| b.2[0]).fold(0.0, f64::max);
        let l1 = mean(
            all()
                .filter(|a| a.0 < 0.5)
                .map(|a| (a.1[0] - trial::gresho(a.0).0).abs()),
        );
        let motion = all().map(|a| a.1[1]).sum::<f64>() * 0.5 * mass;
        run.table(
            &format!("gresho-{time:.0}"),
            "r,many,around,square,friction,right",
            table
                .iter()
                .map(|b| vec![b.0, b.1, b.2[0], b.2[1], b.2[2], trial::gresho(b.0).0]),
        );
        println!(
            "gresho {along} to a side, {} pieces t {:.3}: L1 {l1:.4}, fastest {peak:.3} (0.95 at best in these bins), motion left {:.3}, turn {:+.2e}, {}",
            gas.count,
            now.time,
            motion / first.motion,
            around(&now) / turn - 1.0,
            steps(&now)
        );
        let last = Kept::of(&now, mass, &gas.law);
        kept("gresho", &first, &last, first.motion);
    }
}

fn shear(run: &Run) {
    let along = run.key("along", 128.0) as usize;
    let (pieces, side) = trial::shear(run.card, along, run.key("layers", 8.0) as usize);
    let mass = f64::from(pieces.mass);
    let law = Law {
        side,
        ..Default::default()
    };
    let gas = Gas::new(run.card, &pieces, run.law(law));
    let begin = gas.now(run.card);
    let first = Kept::of(&begin, mass, &gas.law);
    let mut rows = vec![vec![0.0, trial::mode(&begin)]];
    let mut time = 0.0;
    while time < run.key("until", 2.0) - 1e-9 {
        time += 0.1;
        let now = run.go(&gas, time);
        rows.push(vec![now.time, trial::mode(&now)]);
        if (time - 1.5).abs() < 0.01 || (time - 2.0).abs() < 0.01 {
            println!(
                "shear {along} to a side, {} pieces t {:.3}: mode {:.4}, {}",
                gas.count,
                now.time,
                trial::mode(&now),
                steps(&now)
            );
            let all: Vec<_> = now.alive().collect();
            run.table(
                &format!("shear-{time:.1}"),
                "x,y,z,density",
                all.iter().map(|&i| {
                    let p = now.place[i];
                    [p.x, p.y, p.z, now.dense[i].x].map(f64::from).to_vec()
                }),
            );
            let last = Kept::of(&now, mass, &gas.law);
            kept("shear", &first, &last, first.motion);
        }
    }
    run.table("mode", "time,mode", rows.into_iter());
}

fn ring(run: &Run) {
    let (wide, sound) = (run.key("across", 0.1), run.key("sound", 0.05));
    let many = run.key("pieces", 1e5) as usize;
    let (pieces, gamma) = trial::ring(run.card, many, wide, sound);
    let mass = f64::from(pieces.mass);
    let law = Law {
        gamma,
        hole: true,
        einstein: 0.0,
        eaten: 0.05,
        longest: 0.1,
        ..Default::default()
    };
    let gas = Gas::new(run.card, &pieces, run.law(law));
    let mut first = None;
    let mut rows: Vec<Vec<f64>> = vec![];
    let rounds = run.key("until", 10.0);
    let mut time = 0.0;
    while time < rounds - 1e-9 {
        time += 0.5;
        let now = run.go(&gas, time * TAU);
        // From its angular momentum, the distance at which a piece would circle.
        let far: Vec<f64> = now
            .alive()
            .map(|i| {
                let (x, v) = (now.place[i].as_dvec4(), now.speed[i].as_dvec4());
                (x.x * v.y - x.y * v.x).powi(2)
            })
            .collect();
        let m = mean(far.iter().copied());
        let var = mean(far.iter().map(|r| (r - m).powi(2)));
        let high = mean(now.alive().map(|i| f64::from(now.place[i].z).powi(2))).sqrt();
        let h = mean(now.alive().map(|i| f64::from(now.place[i].w)));
        let on = mean(now.alive().map(|i| f64::from(now.fade[i])));
        let turn: f64 = now
            .alive()
            .map(|i| {
                let (x, v) = (now.place[i].as_dvec4(), now.speed[i].as_dvec4());
                x.x * v.y - x.y * v.x
            })
            .sum::<f64>()
            * mass;
        let turn0 = *first.get_or_insert(turn);
        rows.push(vec![
            now.time / TAU,
            m,
            var.sqrt(),
            high,
            h,
            on,
            turn / turn0 - 1.0,
            f64::from(now.eaten),
        ]);
    }
    // How fast the square of the width grows, in the second half of the time.
    let late: Vec<&Vec<f64>> = rows.iter().filter(|r| r[0] > 0.3 * rounds).collect();
    let (t, s) = (
        mean(late.iter().map(|r| r[0] * TAU)),
        mean(late.iter().map(|r| r[2] * r[2])),
    );
    let up: f64 = late
        .iter()
        .map(|r| (r[0] * TAU - t) * (r[2] * r[2] - s))
        .sum();
    let down: f64 = late.iter().map(|r| (r[0] * TAU - t).powi(2)).sum();
    let nu = up / down / 6.0;
    let h = mean(late.iter().map(|r| r[4]));
    let high = mean(late.iter().map(|r| r[3]));
    println!(
        "ring {} pieces, {rounds} rounds: width {:.4} to {:.4}, thickness {high:.4} ({sound}), reach {h:.4}, friction on {:.3}; as if its viscosity were {nu:.3e} = {:.4} of sound x thickness = {:.4} of sound x reach; angular momentum {:+.2e}, gone {}",
        gas.count,
        rows[0][2],
        rows[rows.len() - 1][2],
        mean(late.iter().map(|r| r[5])),
        nu / (sound * sound),
        nu / (sound * h),
        rows[rows.len() - 1][6],
        rows[rows.len() - 1][7],
    );
    run.table(
        "ring",
        "rounds,middle,width,thickness,reach,friction,turn,gone",
        rows.into_iter(),
    );
    let now = gas.now(run.card);
    run.table(
        "places",
        "x,y,z,density",
        now.alive().map(|i| {
            let p = now.place[i];
            [p.x, p.y, p.z, now.dense[i].x].map(f64::from).to_vec()
        }),
    );
}

/// A star that has come to rest.
fn calm(run: &Run, many: usize, mass: f64, radius: f64) -> Pieces {
    let own = (radius.powi(3) / mass).sqrt();
    let mut pieces = Star::new().pieces(many, mass, radius, trial::ETA.into());
    let law = Law {
        pull: 1.0,
        longest: (0.02 * own) as f32,
        calm: (2.0 / own) as f32,
        ..run.law(Law::default())
    };
    let gas = Gas::new(run.card, &pieces, law);
    let now = run.go(&gas, 10.0 * own);
    let (x, _) = now.middle();
    pieces.place = now.place.iter().map(|p| *p - x.extend(0.0)).collect();
    pieces
}

fn rest(run: &Run) {
    let many = run.key("pieces", 3e4) as usize;
    let pieces = calm(run, many, 1.0, 1.0);
    let mass = f64::from(pieces.mass);
    let law = Law {
        pull: 1.0,
        longest: 0.02,
        ..Default::default()
    };
    let gas = Gas::new(run.card, &pieces, run.law(law));
    let first = Kept::of(&gas.now(run.card), mass, &gas.law);
    let star = Star::new();
    let few = gas.count as usize / 200;
    let right = mean((0..few).map(|i| star.within((i as f64 + 0.5) / f64::from(gas.count)).1));
    let mut rows = vec![];
    let mut time = 0.0;
    while time < run.key("until", 100.0) - 1e-9 {
        time += run.key("every", 10.0);
        let now = run.go(&gas, time);
        let own = Kept::of(&now, mass, &gas.law);
        let (middle, _) = now.middle();
        let mut all: Vec<(f64, f64)> = now
            .alive()
            .map(|i| {
                (
                    f64::from((now.place[i].truncate() - middle).length()),
                    f64::from(now.dense[i].x),
                )
            })
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let n = all.len();
        let made: f64 = now.made.iter().map(|m| f64::from(*m)).sum::<f64>() * mass;
        rows.push(vec![
            now.time,
            mean(all[..few].iter().map(|a| a.1)) / right,
            all[n / 2].0 / star.within(0.5).0,
            all[n * 99 / 100].0 / star.within(0.99).0,
            own.motion / first.heat,
            (own.energy() - first.energy()) / first.energy().abs(),
            made / first.heat,
            (own.impulse / 1.0).length(),
            f64::from(middle.length()),
        ]);
        println!(
            "rest {} pieces t {:6.1}: middle {:.4}, half {:.4}, 99% {:.4}, motion {:.1e}, energy {:+.2e}, made by friction {:.1e}, drift {:.1e} at {:.1e}",
            gas.count,
            now.time,
            rows[rows.len() - 1][1],
            rows[rows.len() - 1][2],
            rows[rows.len() - 1][3],
            rows[rows.len() - 1][4],
            rows[rows.len() - 1][5],
            rows[rows.len() - 1][6],
            rows[rows.len() - 1][8],
            rows[rows.len() - 1][7],
        );
    }
    run.table(
        "rest",
        "time,middle,half,most,motion,energy,made,speed,off",
        rows.into_iter(),
    );
}

/// Two stars that pass each other and fly far apart. What each does to itself should
/// not push it.
fn apart(run: &Run) {
    let many = run.key("pieces", 1e5) as usize;
    let small = run.key("small", 0.13);
    let radius = small.cbrt();
    let one = calm(run, (many as f64 / (1.0 + small)) as usize, 1.0, 1.0);
    let two = calm(
        run,
        (small / f64::from(one.mass)).round() as usize,
        small,
        radius,
    );
    // Pieces of both weigh the same but for a rounding.
    println!("masses {:.4e} {:.4e}", one.mass, two.mass);
    let mass = f64::from(one.mass);
    let (m1, m2) = (mass * one.place.len() as f64, mass * two.place.len() as f64);
    let all = m1 + m2;
    let far = DVec3::new(6.0, run.key("beside", 3.0), 0.0);
    let fast = DVec3::new(run.key("speed", 1.0), 0.0, 0.0);
    let mut pieces = Pieces {
        place: vec![],
        speed: vec![],
        mass: one.mass,
    };
    for (own, share) in [(&one, -m2 / all), (&two, m1 / all)] {
        let (x, v) = ((far * share).as_vec3(), (fast * share).as_vec3());
        pieces
            .place
            .extend(own.place.iter().map(|p| *p + x.extend(0.0)));
        pieces
            .speed
            .extend(own.speed.iter().map(|s| *s + v.extend(0.0)));
    }
    let law = Law {
        pull: 1.0,
        longest: 0.02,
        ..Default::default()
    };
    let gas = Gas::new(run.card, &pieces, run.law(law));
    let first = Kept::of(&gas.now(run.card), mass, &gas.law);
    let n = one.place.len();
    let mut rows = vec![];
    let mut time = 0.0;
    while time < run.key("until", 100.0) - 1e-9 {
        time += run.key("every", 10.0);
        let now = run.go(&gas, time);
        let own = Kept::of(&now, mass, &gas.law);
        let middle = |r: std::ops::Range<usize>| {
            let m = r.len() as f64;
            let sum = |of: &[glam::Vec4]| {
                of[r.clone()]
                    .iter()
                    .map(|p| p.truncate().as_dvec3())
                    .sum::<DVec3>()
                    / m
            };
            (sum(&now.place), sum(&now.speed))
        };
        let ((x1, v1), (x2, v2)) = (middle(0..n), middle(n..now.place.len()));
        let way = (x1 * m1).cross(v1) + (x2 * m2).cross(v2);
        rows.push(vec![
            now.time,
            (x2 - x1).length(),
            own.turn.z / first.turn.z - 1.0,
            way.z / first.turn.z - 1.0,
            own.impulse.length() / (m2 * m1 / all * fast.length()),
        ]);
        let r = &rows[rows.len() - 1];
        println!(
            "apart {} pieces t {:5.1}: {:5.1} apart, angular momentum {:+.2e}, that of the way {:+.2e}, impulse {:.1e} of what each has",
            gas.count, r[0], r[1], r[2], r[3], r[4]
        );
    }
    run.table("apart", "time,apart,turn,way,impulse", rows.into_iter());
}

/// What one round costs the card when every piece's step ends, by how a piece is spread and
/// how the pull is worked out. The gas is a cloud that is falling together (Evrard's).
fn cost(run: &Run) {
    let pieces = trial::evrard(run.card, run.key("pieces", 3e5) as usize);
    let first = Gas::new(
        run.card,
        &pieces,
        run.law(Law {
            pull: 1.0,
            ..Law::default()
        }),
    );
    let now = run.go(&first, 0.6);
    let pieces = Pieces {
        place: now.place,
        speed: now.speed,
        ..pieces
    };
    for (wide, eta, fine, theta) in [
        (false, 1.2, true, 0.6),
        (true, 1.2, false, 0.6),
        (true, 1.2, true, 0.6),
        (true, 1.2, true, 0.8),
        (true, 1.44, true, 0.6),
    ] {
        let law = Law {
            pull: 1.0,
            wide,
            eta,
            fine,
            theta,
            // So short that all end together.
            longest: 1e-5,
            ..Law::default()
        };
        let gas = Gas::new(run.card, &pieces, law);
        gas.until(run.card, 2e-4, 8);
        let all: Vec<String> = (gas.timed(run.card, 40).iter())
            .map(|(name, ms)| format!("{name} {ms:.2}"))
            .collect();
        println!(
            "cost wide {wide}, eta {eta}, fine {fine}, theta {theta}: {} ms",
            all.join(", ")
        );
    }
}

/// How right the pull is that comes from boxes, against every pair by itself, and how much
/// of it is left when all of a star is summed up: that much the star would push itself.
fn pulls(run: &Run) {
    let pieces = calm(run, run.key("pieces", 3e4) as usize, 1.0, 1.0);
    let mass = f64::from(pieces.mass);
    let mut law = run.law(Law {
        pull: 1.0,
        pressure: false,
        ..Default::default()
    });
    for (theta, fine) in [
        (0.8, false),
        (0.6, false),
        (0.5, false),
        (0.3, false),
        (0.2, false),
        (1.0, true),
        (0.8, true),
        (0.6, true),
        (0.5, true),
        (0.3, true),
    ] {
        (law.theta, law.fine) = (theta, fine);
        let gas = Gas::new(run.card, &pieces, law);
        let now = gas.now(run.card);
        let n = now.place.len();
        let some = |k: usize| {
            let mut own = vec![];
            for i in (k..n).step_by(4 * (n / 8000).max(1)) {
                let p = now.place[i];
                let mut sum = DVec3::ZERO;
                for q in &now.place {
                    let d = (*q - p).truncate().as_dvec3();
                    let r = d.length();
                    let one = |h: f32| {
                        let (h, q) = (f64::from(h), r / f64::from(h));
                        let s = if law.wide {
                            cosmos_gas::double::law::softened_wendland(q)
                        } else {
                            cosmos_gas::double::law::softened(q)
                        };
                        s / h.powi(3)
                    };
                    sum += d * (0.5 * (one(p.w) + one(q.w)));
                }
                own.push((i, sum * mass));
            }
            own
        };
        let right: Vec<(usize, DVec3)> = std::thread::scope(|s| {
            let some = &some;
            let all: Vec<_> = (0..4).map(|k| s.spawn(move || some(k))).collect();
            all.into_iter().flat_map(|t| t.join().unwrap()).collect()
        });
        let ours = |i: usize| now.push[i].truncate().as_dvec3();
        let off = mean(right.iter().map(|(i, a)| (ours(*i) - *a).length_squared())).sqrt()
            / mean(right.iter().map(|(_, a)| a.length_squared())).sqrt();
        let net = (0..n).map(ours).sum::<DVec3>() / n as f64;
        let typical = mean((0..n).map(|i| ours(i).length()));
        let times = gas.timed(run.card, 20);
        let time = |name: &str| times.iter().find(|t| t.0 == name).unwrap().1;
        println!(
            "pulls {n} pieces, theta {theta}, fine {fine}: off by {off:.2e} of the pull, left over in all {:.2e}, tree {:.3} ms",
            net.length() / typical,
            time("tree"),
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let keys = args[2..]
        .iter()
        .filter_map(|a| {
            a.split_once('=')
                .map(|(k, v)| (k.into(), v.parse().unwrap()))
        })
        .collect();
    let card = Card::new().unwrap();
    let run = Run {
        card: &card,
        out: args[0].clone(),
        keys,
    };
    println!("== {}", args[1..].join(" "));
    let began = std::time::Instant::now();
    match args[1].as_str() {
        "noh" => noh(&run),
        "evrard" => evrard(&run),
        "tube" => tube(&run, false),
        "sod" => tube(&run, true),
        "blast" => blast(&run),
        "gresho" => gresho(&run),
        "shear" => shear(&run),
        "ring" => ring(&run),
        "rest" => rest(&run),
        "apart" => apart(&run),
        "pulls" => pulls(&run),
        "cost" => cost(&run),
        _ => panic!("which case?"),
    }
    println!("{:.1} s", began.elapsed().as_secs_f64());
}
