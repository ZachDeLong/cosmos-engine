// Online replay-free refinement in a circular restricted three-body test.
// Positions and velocities are never initialized from validation trajectories.
use std::{
    f64::consts::TAU,
    fs::File,
    io::{BufWriter, Write},
};
const D: usize = 1024;
const A: usize = 128;
const B: usize = 16;
const AUD: usize = 8192;
const P: usize = 512;
type State = [f64; 4];
type Row = [State; A];
type Grid = Vec<Row>;
type Mask = [[bool; 2]; D + 1];
#[derive(Clone)]
struct Block {
    x: [f64; 32],
    y: [f64; 32],
    vx: [f64; 32],
    vy: [f64; 32],
    row: usize,
    par: usize,
    start: usize,
}
fn advance(blocks: &mut [Block], kicks: &[(f64, f64, f64)], mu: f64) {
    std::thread::scope(|s| {
        for batch in blocks.chunks_mut(blocks.len().div_ceil(8)) {
            s.spawn(move || {
                for b in batch {
                    for &(dt, mx, my) in kicks {
                        for i in 0..32 {
                            let x = b.x[i] + b.vx[i] * (dt * 0.5);
                            let y = b.y[i] + b.vy[i] * (dt * 0.5);
                            let dx = mx - x;
                            let dy = my - y;
                            let d2 = dx * dx + dy * dy;
                            let r2 = x * x + y * y;
                            let f = mu / (d2 * d2.sqrt());
                            let g = 1. / (r2 * r2.sqrt());
                            b.vx[i] += dt * (dx * f - x * g - mu * mx);
                            b.vy[i] += dt * (dy * f - y * g - mu * my);
                            b.x[i] = x + b.vx[i] * (dt * 0.5);
                            b.y[i] = y + b.vy[i] * (dt * 0.5);
                        }
                    }
                }
            });
        }
    });
}
fn radius(i: usize) -> f64 {
    0.55 + 0.3 * i as f64 / D as f64
}
fn theta(j: usize) -> f64 {
    TAU * j as f64 / A as f64
}
fn residual(s: State, r: f64, a: f64, t: f64) -> State {
    let (sn, cs) = (a + t / (r * r.sqrt())).sin_cos();
    [
        s[0] * cs + s[1] * sn - r,
        s[1] * cs - s[0] * sn,
        s[2] * cs + s[3] * sn,
        s[3] * cs - s[2] * sn - 1. / r.sqrt(),
    ]
}
fn from_residual(d: State, r: f64, a: f64, t: f64) -> State {
    let (sn, cs) = (a + t / (r * r.sqrt())).sin_cos();
    let x = r + d[0];
    let vy = d[3] + 1. / r.sqrt();
    [
        cs * x - sn * d[1],
        sn * x + cs * d[1],
        cs * d[2] - sn * vy,
        sn * d[2] + cs * vy,
    ]
}
// Correct rotating-frame speed using initial Jacobi integral, moon at (1,0).
fn project(s: &mut State, r: f64, a: f64, mu: f64) -> bool {
    let w = (1. + mu).sqrt();
    let potential = |x: f64, y: f64| {
        2. / x.hypot(y) + 2. * mu * (1. / (1. - x).hypot(y) - x) + (1. + mu) * (x * x + y * y)
    };
    let c = potential(r * a.cos(), r * a.sin()) - (1. / r.sqrt() - w * r).powi(2);
    let [x, y, vx, vy] = *s;
    let u = vx + w * y;
    let v = vy - w * x;
    let speed2 = potential(x, y) - c;
    if speed2 <= 0. || u * u + v * v < 1e-24 {
        return false;
    }
    let q = (speed2 / (u * u + v * v)).sqrt();
    s[2] = q * u - w * y;
    s[3] = q * v + w * x;
    true
}
fn weights(d: f64, n: usize) -> [f64; 8] {
    let mut c = [1.; 8];
    for i in 0..n {
        for j in 0..n {
            if i != j {
                c[i] *= (d - j as f64) / (i as f64 - j as f64);
            }
        }
    }
    c
}
fn spacing(l: usize) -> (usize, usize) {
    [(8, 2), (4, 2), (4, 1), (2, 1), (1, 1)][l]
}
fn sample(g: &Grid, r: f64, a: f64, l: usize, inner: bool, high: bool) -> State {
    let (dr, mut da) = spacing(l);
    if inner {
        da = 2;
    }
    let n = D / dr;
    let m = A / da;
    let x = (r - 0.55) / 0.3 * n as f64;
    let y = a / TAU * m as f64;
    let candidate = (x as usize).saturating_sub(3).min(n - 7);
    let width = if high
        && l == 4
        && (candidate..candidate + 8).all(|k| g[k][if inner { 0 } else { 1 }][0].is_finite())
    {
        8
    } else {
        4
    };
    let i = (x as usize)
        .saturating_sub(width / 2 - 1)
        .min(n + 1 - width);
    let j = y as usize;
    let u = weights(x - i as f64, width);
    let v = weights(y - j as f64 + (width / 2 - 1) as f64, width);
    let mut out = [0.; 4];
    for k in 0..width {
        for q in 0..width {
            let s = g[(i + k) * dr][(j + q + m + 1 - width / 2) % m * da];
            for z in 0..4 {
                out[z] += s[z] * u[k] * v[q];
            }
        }
    }
    assert!(out.iter().all(|x| x.is_finite()));
    out
}
// New samples are midpoints in one coordinate only. Read the immediate parent mesh.
fn birth(g: &Grid, active: &Mask, i: usize, j: usize, l: usize, n: usize) -> State {
    let (dr, da) = spacing(l - 1);
    let mut out = [0.; 4];
    if l == 2 {
        assert_eq!(j % 2, 1);
        let w = weights(n as f64 / 2. - 0.5, n);
        for k in 0..n {
            let s = g[i][(j + A + 1 + 2 * k - n) % A];
            for z in 0..4 {
                out[z] += w[k] * s[z];
            }
        }
    } else {
        let mid = i / dr;
        assert_ne!(i % dr, 0);
        let mut lo = mid;
        let mut hi = mid + 1;
        while lo > 0 && mid - lo < n && active[(lo - 1) * dr][j % 2] {
            lo -= 1;
        }
        while hi < D / dr && hi - mid < n && active[(hi + 1) * dr][j % 2] {
            hi += 1;
        }
        let n = n.min(hi + 1 - lo);
        let start = (mid + 1).saturating_sub(n / 2).clamp(lo, hi + 1 - n);
        let w = weights(i as f64 / dr as f64 - start as f64, n);
        for k in 0..n {
            let s = g[(start + k) * dr][j];
            for z in 0..4 {
                out[z] += w[k] * s[z];
            }
        }
    }
    assert!(
        out.iter().all(|x| x.is_finite()),
        "invalid parent {i} {j} {l} {da}"
    );
    out
}
struct Sim {
    active: Mask,
    g: Grid,
    blocks: Vec<Block>,
    mu: f64,
    invalid: usize,
}
impl Sim {
    fn add(&mut self, b: usize, l: usize, n: usize, jac: bool, t: f64, inner: bool) {
        let (dr, mut da) = spacing(l);
        if inner {
            da = 2;
        }
        for i in ((b * D / B).saturating_sub(dr)..=((b + 1) * D / B + dr).min(D)).step_by(dr) {
            let r = radius(i);
            for par in 0..(2 / da) {
                if self.active[i][par] {
                    continue;
                }
                for start in [0, 32] {
                    let mut block = Block {
                        x: [0.; 32],
                        y: [0.; 32],
                        vx: [0.; 32],
                        vy: [0.; 32],
                        row: i,
                        par,
                        start,
                    };
                    for k in 0..32 {
                        let j = 2 * (k + start) + par;
                        let a = theta(j);
                        let d = if t == 0. {
                            [0.; 4]
                        } else {
                            birth(&self.g, &self.active, i, j, l, n)
                        };
                        let mut state = from_residual(d, r, a, t);
                        if t > 0. && jac && !project(&mut state, r, a, self.mu) {
                            self.invalid += 1;
                        }
                        [block.x[k], block.y[k], block.vx[k], block.vy[k]] = state;
                        self.g[i][j] = residual(state, r, a, t);
                    }
                    self.blocks.push(block);
                }
                self.active[i][par] = true;
            }
        }
    }
    fn advance(&mut self, kicks: &[(f64, f64, f64)], t: f64) {
        advance(&mut self.blocks, kicks, self.mu);
        for b in &self.blocks {
            let r = radius(b.row);
            for k in 0..32 {
                let j = 2 * (k + b.start) + b.par;
                self.g[b.row][j] = residual([b.x[k], b.y[k], b.vx[k], b.vy[k]], r, theta(j), t);
            }
        }
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let mu: f64 = args[1].parse().unwrap();
    let end: usize = args[2].parse().unwrap();
    let steps: usize = args[3].parse().unwrap();
    let mode = args[4].as_str();
    let buf = std::fs::read(&args[5]).unwrap();
    let truth: Vec<f64> = buf
        .chunks_exact(8)
        .map(|b| f64::from_le_bytes(b.try_into().unwrap()))
        .collect();
    let stride = truth.len() / (AUD + P);
    assert!(stride >= 2 + 4 * end);
    let mut file = BufWriter::new(File::create(&args[6]).unwrap());
    let p = TAU / (1. + mu).sqrt();
    let mut weights = vec![1.];
    for power in [3., 5.] {
        let u = 1. / (2. - 2f64.powf(1. / power));
        weights = [u, 1. - 2. * u, u]
            .iter()
            .flat_map(|k| weights.iter().map(move |v| v * k))
            .collect();
    }
    let mut kicks = Vec::new();
    for i in 0..steps {
        let mut tau = i as f64;
        for f in &weights {
            let dt = p * f / steps as f64;
            let (y, x) = ((tau + 0.5 * f) * TAU / steps as f64).sin_cos();
            kicks.push((dt, x, y));
            tau += f;
        }
    }
    let split = if mode.starts_with("split") { 12 } else { 0 };
    let jac = mode.contains("jac");
    let n = if mode.contains("wide") { 8 } else { 4 };
    let mut sim = Sim {
        active: [[false; 2]; D + 1],
        g: vec![[[f64::NAN; 4]; A]; D + 1],
        blocks: vec![],
        mu,
        invalid: 0,
    };
    let mut levels = [0usize; B];
    for b in 0..B {
        sim.add(b, 0, n, false, 0., false);
    }
    if mode.contains("dense") {
        for b in 0..B {
            sim.add(b, 4, n, false, 0., b < split);
            levels[b] = 4;
        }
    }
    let schedule: Vec<Vec<usize>> = if args.len() > 7 {
        std::fs::read_to_string(&args[7])
            .unwrap()
            .lines()
            .filter(|x| x.contains(",headstart90k,"))
            .map(|s| {
                s.split(',')
                    .last()
                    .unwrap()
                    .chars()
                    .map(|c| match c {
                        '0' => 0,
                        '1' => 1,
                        '4' => 2,
                        '5' => 3,
                        '6' => 4,
                        _ => panic!(),
                    })
                    .collect()
            })
            .collect()
    } else {
        Vec::new()
    };
    assert!(schedule.is_empty() || schedule.len() >= end);
    let mut cost = 0;
    let mut bad = 0;
    let mut maxq = 0_f64;
    let mut maxs = 0_f64;
    writeln!(file,"period,active_before,active_after,cumulative_orbit_units,p99_position,max_position,rms_over_signal,p99_velocity,max_velocity,invalid,levels").unwrap();
    for step in 1..=end {
        let t = p * step as f64;
        let before = sim.blocks.len() * 32 + P;
        cost += before;
        sim.advance(&kicks, t);
        let get = |i: usize| {
            let o = i * stride;
            let d = o + 4 * step - 2;
            (
                truth[o],
                truth[o + 1],
                [truth[d], truth[d + 1], truth[d + 2], truth[d + 3]],
            )
        };
        let mut pending = levels;
        let mut scores = [0_f64; B];
        for b in 0..B {
            if levels[b] == 4 {
                continue;
            }
            let mut peak = 0_f64;
            for i in AUD + b * P / B..AUD + (b + 1) * P / B {
                let (r, a, z) = get(i);
                let e = sample(&sim.g, r, a, levels[b], b < split, mode.contains("read"));
                peak = peak.max((z[0] - e[0]).hypot(z[1] - e[1]) / r);
            }
            scores[b] = peak;
            let threshold = if mode.contains("ahead") {
                0.000075
            } else if mode.contains("loose") {
                0.00035
            } else {
                0.00075 / 1.45f64.powi(4)
            };
            if levels[b] == 0 || peak >= threshold || (mode.contains("prep") && levels[b] == 1) {
                pending[b] += 1;
            }
            if !schedule.is_empty() {
                pending[b] = schedule[step - 1][b];
            }
        }
        let mut order: Vec<_> = (0..B).collect();
        if mode.starts_with("cap") {
            order.sort_by(|&i, &j| scores[j].total_cmp(&scores[i]));
        }
        for l in 1..=4 {
            for &b in &order {
                if pending[b] >= l && levels[b] + 1 == l {
                    if mode.starts_with("cap") {
                        let (dr, da) = spacing(l);
                        let mut count = sim.blocks.len() * 32 + P;
                        for i in ((b * D / B).saturating_sub(dr)..=((b + 1) * D / B + dr).min(D))
                            .step_by(dr)
                        {
                            for j in 0..(2 / da) {
                                if !sim.active[i][j] {
                                    count += 64;
                                }
                            }
                        }
                        if count > 90000 {
                            continue;
                        }
                    }
                    sim.add(b, l, n, jac, t, b < split);
                    levels[b] = l;
                }
            }
        }
        let mut errors = Vec::new();
        let mut velocities = Vec::new();
        let mut sum = 0.;
        let mut signal = 0.;
        for i in 0..AUD {
            let (r, a, z) = get(i);
            let b = (((r - 0.55) / 0.3 * B as f64) as usize).min(B - 1);
            let e = sample(&sim.g, r, a, levels[b], b < split, mode.contains("read"));
            let d = (e[0] - z[0]).hypot(e[1] - z[1]);
            errors.push(d / r);
            velocities.push((e[2] - z[2]).hypot(e[3] - z[3]) * r.sqrt());
            sum += d * d;
            signal += z[0] * z[0] + z[1] * z[1];
        }
        errors.sort_by(f64::total_cmp);
        velocities.sort_by(f64::total_cmp);
        let idx = (AUD * 99).div_ceil(100) - 1;
        let q = errors[idx];
        let rel = (sum / signal).sqrt();
        maxq = maxq.max(q);
        maxs = maxs.max(rel);
        if q >= 0.001 || rel >= 0.02 {
            bad += 1;
        }
        let detail = levels.iter().map(|l| l.to_string()).collect::<String>();
        writeln!(
            file,
            "{step},{before},{},{cost},{q:.10e},{:.10e},{rel:.10e},{:.10e},{:.10e},{},{detail}",
            sim.blocks.len() * 32 + P,
            errors[AUD - 1],
            velocities[idx],
            velocities[AUD - 1],
            sim.invalid
        )
        .unwrap();
    }
    println!("{mode} mu={mu} checkpoints={end} misses={bad} p99peak={maxq:.5e} signalpeak={maxs:.5e} work={cost} invalid={}",sim.invalid);
}
