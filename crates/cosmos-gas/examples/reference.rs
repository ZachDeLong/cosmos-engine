//! Two of the tests of `examples/trial.rs` have no formula for what is right. Here it is
//! worked out in another way, on the processor: Evrard's cloud as 1D shells that move with
//! the gas (von Neumann and Richtmyer 1950), and the two sliding gases on a 2D grid
//! (Hancock's scheme of second order with the HLLC solver, Toro 2009, chapters 10 and 14).
//!
//! `cargo run --release -p cosmos-gas --example reference -- OUT evrard|shear CELLS`

use cosmos_gas::trial::sliding;
use std::f64::consts::{PI, TAU};
use std::io::Write;

const G: f64 = 5.0 / 3.0;

/// Shells of a ball of gas that its own weight pulls together.
fn evrard(out: &str, n: usize) {
    let mut r: Vec<f64> = (0..=n).map(|i| i as f64 / n as f64).collect();
    let inner: Vec<f64> = r.iter().map(|r| r * r).collect();
    let mass: Vec<f64> = inner.windows(2).map(|m| m[1] - m[0]).collect();
    let mut v = vec![0.0; n + 1];
    let mut u = vec![0.05; n];
    let volume = |a: f64, b: f64| 4.0 / 3.0 * PI * (b.powi(3) - a.powi(3));
    let mut rho: Vec<f64> = (0..n).map(|i| mass[i] / volume(r[i], r[i + 1])).collect();
    let mut q = vec![0.0; n];
    let mut energy = std::fs::File::create(format!("{out}-energy.csv")).unwrap();
    writeln!(energy, "time,motion,heat,weight,energy").unwrap();
    let (mut time, mut next, mut before) = (0.0, 0.0, 0.0);
    loop {
        if time >= next - 1e-12 {
            let motion: f64 = (0..=n)
                .map(|i| {
                    let own = if i > 0 { mass[i - 1] } else { 0.0 };
                    let up = if i < n { mass[i] } else { 0.0 };
                    0.25 * (own + up) * v[i] * v[i]
                })
                .sum();
            let heat: f64 = (0..n).map(|i| mass[i] * u[i]).sum();
            let weight: f64 = (0..n)
                .map(|i| -mass[i] * 0.5 * (inner[i] + inner[i + 1]) / (0.5 * (r[i] + r[i + 1])))
                .sum();
            writeln!(
                energy,
                "{time},{motion},{heat},{weight},{}",
                motion + heat + weight
            )
            .unwrap();
            if (next - 0.8f64).abs() < 1e-9 {
                let mut to = std::fs::File::create(format!("{out}-profile.csv")).unwrap();
                writeln!(to, "r,density,speed,entropy").unwrap();
                for i in 0..n {
                    writeln!(
                        to,
                        "{},{},{},{}",
                        0.5 * (r[i] + r[i + 1]),
                        rho[i],
                        0.5 * (v[i] + v[i + 1]),
                        (G - 1.0) * u[i] / rho[i].powf(G - 1.0)
                    )
                    .unwrap();
                }
            }
            next += 0.02;
            if next > 3.01 {
                return;
            }
        }
        let mut dt = next - time;
        for i in 0..n {
            let c = (G * (G - 1.0) * u[i]).sqrt();
            let close = (v[i] - v[i + 1]).max(0.0);
            dt = dt.min(0.25 * (r[i + 1] - r[i]) / (c + 4.0 * close));
        }
        dt = dt.max(1e-12);
        // Kicks lie between the drifts.
        let kick = 0.5 * (before + dt);
        for i in 1..=n {
            let p = (G - 1.0) * rho[i - 1] * u[i - 1] + q[i - 1];
            let (up, more) = if i < n {
                ((G - 1.0) * rho[i] * u[i] + q[i], mass[i])
            } else {
                (0.0, 0.0)
            };
            let own = 0.5 * (mass[i - 1] + more);
            v[i] += kick * (4.0 * PI * r[i] * r[i] * (p - up) / own - inner[i] / (r[i] * r[i]));
        }
        for i in 1..=n {
            r[i] += v[i] * dt;
        }
        for i in 0..n {
            let new = mass[i] / volume(r[i], r[i + 1]);
            let close = v[i] - v[i + 1];
            let c = (G * (G - 1.0) * u[i]).sqrt();
            let old = q[i];
            q[i] = if close > 0.0 {
                0.5 * (rho[i] + new) * close * (2.0 * close + 0.3 * c)
            } else {
                0.0
            };
            // du = -(p + q) d(1/rho), with the mean of p before and after.
            let w = 1.0 / new - 1.0 / rho[i];
            let own = (G - 1.0) * rho[i] * u[i];
            u[i] =
                (u[i] - (0.5 * own + 0.5 * (old + q[i])) * w) / (1.0 + 0.5 * (G - 1.0) * new * w);
            rho[i] = new;
        }
        time += dt;
        before = dt;
    }
}

/// Density, impulse along x and y, energy.
type Cell = [f64; 4];

fn plain(c: &Cell) -> Cell {
    let (u, v) = (c[1] / c[0], c[2] / c[0]);
    [
        c[0],
        u,
        v,
        (G - 1.0) * (c[3] - 0.5 * c[0] * (u * u + v * v)),
    ]
}

fn whole(w: &Cell) -> Cell {
    [
        w[0],
        w[0] * w[1],
        w[0] * w[2],
        w[3] / (G - 1.0) + 0.5 * w[0] * (w[1] * w[1] + w[2] * w[2]),
    ]
}

/// What flows along `a` (1 or 2) through a wall between two states (HLLC).
fn flow(l: &Cell, r: &Cell, a: usize) -> Cell {
    let out = |w: &Cell| -> Cell {
        let e = whole(w);
        let mut f = e.map(|x| x * w[a]);
        f[a] += w[3];
        f[3] += w[3] * w[a];
        f
    };
    let (cl, cr) = ((G * l[3] / l[0]).sqrt(), (G * r[3] / r[0]).sqrt());
    let sl = (l[a] - cl).min(r[a] - cr);
    let sr = (l[a] + cl).max(r[a] + cr);
    if sl >= 0.0 {
        return out(l);
    }
    if sr <= 0.0 {
        return out(r);
    }
    let (ml, mr) = (l[0] * (sl - l[a]), r[0] * (sr - r[a]));
    let s = (r[3] - l[3] + ml * l[a] - mr * r[a]) / (ml - mr);
    let side = |w: &Cell, sk: f64, m: f64| -> Cell {
        let d = m / (sk - s);
        let e = whole(w);
        let mut star = [d, d * w[1], d * w[2], 0.0];
        star[a] = d * s;
        star[3] = d * (e[3] / w[0] + (s - w[a]) * (s + w[3] / m));
        let f = out(w);
        std::array::from_fn(|k| f[k] + sk * (star[k] - e[k]))
    };
    if s >= 0.0 {
        side(l, sl, ml)
    } else {
        side(r, sr, mr)
    }
}

/// The two sliding gases on `n` x `n` cells: how strong the wave is over time.
fn shear(out: &str, n: usize) {
    let dx = 1.0 / n as f64;
    let mid = |i: usize| (i as f64 + 0.5) * dx;
    let mut all: Vec<Cell> = (0..n * n)
        .map(|k| {
            let (x, y) = (mid(k % n), mid(k / n));
            let (rho, vx) = sliding(y);
            whole(&[rho, vx, 0.01 * (2.0 * TAU * x).sin(), 2.5])
        })
        .collect();
    let mut to = std::fs::File::create(format!("{out}-mode.csv")).unwrap();
    writeln!(to, "time,mode").unwrap();
    let (mut time, mut next) = (0.0, 0.0);
    // One direction after the other, along rows that lie together in memory.
    let sweep = |all: &mut Vec<Cell>, dt: f64, a: usize| {
        let k = dt / dx;
        let mut new = vec![[0.0; 4]; n * n];
        let from: &Vec<Cell> = all;
        std::thread::scope(|s| {
            for (part, rows) in new.chunks_mut(n * n.div_ceil(4)).enumerate() {
                s.spawn(move || {
                    let first = part * n.div_ceil(4);
                    let mut line = vec![[0.0; 4]; n + 4];
                    let mut ends = vec![([0.0; 4], [0.0; 4]); n + 4];
                    for (j, row) in rows.chunks_mut(n).enumerate() {
                        let j = first + j;
                        for (i, cell) in line.iter_mut().enumerate() {
                            let i0 = (i + n - 2) % n;
                            *cell = plain(&from[if a == 1 { j * n + i0 } else { i0 * n + j }]);
                        }
                        for i in 1..n + 3 {
                            let w = line[i];
                            // Slopes that do not overshoot (van Leer's mean).
                            let d: Cell = std::array::from_fn(|q| {
                                let (l, r) = (w[q] - line[i - 1][q], line[i + 1][q] - w[q]);
                                if l * r > 0.0 {
                                    2.0 * l * r / (l + r)
                                } else {
                                    0.0
                                }
                            });
                            // Half a step on.
                            let mut half = [
                                w[0] - 0.5 * k * (w[a] * d[0] + w[0] * d[a]),
                                w[1] - 0.5 * k * w[a] * d[1],
                                w[2] - 0.5 * k * w[a] * d[2],
                                w[3] - 0.5 * k * (w[a] * d[3] + G * w[3] * d[a]),
                            ];
                            half[a] -= 0.5 * k * d[3] / w[0];
                            ends[i] = (
                                std::array::from_fn(|q| half[q] - 0.5 * d[q]),
                                std::array::from_fn(|q| half[q] + 0.5 * d[q]),
                            );
                        }
                        let mut before = flow(&ends[1].1, &ends[2].0, a);
                        for i in 0..n {
                            let after = flow(&ends[i + 2].1, &ends[i + 3].0, a);
                            let own = from[if a == 1 { j * n + i } else { i * n + j }];
                            row[i] = std::array::from_fn(|q| own[q] + k * (before[q] - after[q]));
                            before = after;
                        }
                    }
                });
            }
        });
        if a == 1 {
            *all = new;
        } else {
            for j in 0..n {
                for i in 0..n {
                    all[i * n + j] = new[j * n + i];
                }
            }
        }
    };
    let mut turn = false;
    loop {
        if time >= next - 1e-12 {
            let (mut s, mut c, mut d) = (0.0, 0.0, 0.0);
            for (k, w) in all.iter().enumerate() {
                let (x, y) = (mid(k % n), mid(k / n));
                let off = if y < 0.5 { y - 0.25 } else { 0.75 - y };
                let one = (-2.0 * TAU * off.abs()).exp();
                let v = w[2] / w[0];
                s += v * one * (2.0 * TAU * x).sin();
                c += v * one * (2.0 * TAU * x).cos();
                d += one;
            }
            writeln!(
                to,
                "{time},{}",
                2.0 * ((s / d).powi(2) + (c / d).powi(2)).sqrt()
            )
            .unwrap();
            next += 0.1;
            if next > 2.05 {
                return;
            }
        }
        let fast = all.iter().fold(0.0f64, |m, c| {
            let w = plain(c);
            m.max(w[1].abs().max(w[2].abs()) + (G * w[3] / w[0]).sqrt())
        });
        let dt = (0.4 * dx / fast).min(next - time);
        let order = if turn { [2, 1] } else { [1, 2] };
        sweep(&mut all, dt, order[0]);
        sweep(&mut all, dt, order[1]);
        turn = !turn;
        time += dt;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let n = args[2].parse().unwrap();
    match args[1].as_str() {
        "evrard" => evrard(&args[0], n),
        "shear" => shear(&args[0], n),
        _ => panic!("which case?"),
    }
}
