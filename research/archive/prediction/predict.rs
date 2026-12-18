// Evaluate offline decisions using only the probe labels. Audit after the decisions.
use std::io::{BufWriter, Write};
const A: usize = 64;
const N: usize = 1024;
const AUD: usize = 8192;
const BANDS: usize = 16;
const P: usize = 512;
const BASE: usize = AUD + P;
type Pair = (f64, f64);
struct Bank {
    shifted: Vec<f64>,
    v: Vec<f64>,
    stride: usize,
}
impl Bank {
    fn read(file: &str, t: usize) -> Self {
        let buf = std::fs::read(file).unwrap();
        let v = buf
            .chunks_exact(8)
            .map(|s| f64::from_le_bytes(s.try_into().unwrap()))
            .collect();
        Self {
            shifted: Vec::new(),
            v,
            stride: 2 * t + 2,
        }
    }
    fn get(&self, i: usize, t: usize) -> Pair {
        let o = i * self.stride + 2 * t;
        (self.v[o], self.v[o + 1])
    }
    fn band(&self, i: usize) -> usize {
        (((self.get(i, 0).0 - 0.55) / 0.3 * BANDS as f64) as usize).min(BANDS - 1)
    }
    fn error(&self, i: usize, t: usize, l: usize) -> f64 {
        let (r, a) = self.get(i, 0);
        let m = 128 << if l >= 4 { l - 3 } else { l };
        let x = (r - 0.55) / 0.3 * m as f64;
        let angles = if l >= 4 { 2 * A } else { A };
        let y = a / std::f64::consts::TAU * angles as f64;
        let b = (x as usize).saturating_sub(1).min(m - 3);
        let j = y as usize;
        let u = coeff(x - b as f64);
        let v = coeff(y - j as f64 + 1.);
        let mut px = 0.;
        let mut py = 0.;
        for k in 0..4 {
            for q in 0..4 {
                let col = (j + q + angles - 1) % angles;
                let id = BASE + (b + k) * (N / m) * A + col / (angles / A);
                let (dx, dy) = if l >= 4 && col % 2 == 1 {
                    let off = id * self.stride + 2 * t;
                    (self.shifted[off], self.shifted[off + 1])
                } else {
                    self.get(id, t)
                };
                px += u[k] * v[q] * dx;
                py += u[k] * v[q] * dy;
            }
        }
        let (dx, dy) = self.get(i, t);
        (px - dx).hypot(py - dy)
    }
    fn metrics(&self, t: usize, levels: &[usize; BANDS]) -> (f64, f64, f64) {
        let mut sig = 0.;
        let mut err = 0.;
        let mut es: Vec<_> = (0..AUD)
            .map(|i| {
                let (x, y) = self.get(i, t);
                sig += x * x + y * y;
                let d = self.error(i, t, levels[self.band(i)]);
                err += d * d;
                d / self.get(i, 0).0
            })
            .collect();
        es.sort_by(f64::total_cmp);
        (
            es[(AUD * 99).div_ceil(100) - 1],
            es[AUD - 1],
            (err / sig).sqrt(),
        )
    }
}
fn coeff(d: f64) -> [f64; 4] {
    [
        -(d - 1.) * (d - 2.) * (d - 3.) / 6.,
        d * (d - 2.) * (d - 3.) / 2.,
        -d * (d - 1.) * (d - 3.) / 2.,
        d * (d - 1.) * (d - 2.) / 6.,
    ]
}
// Retain all rows touched by any activated band, including radial halos.
fn insert(rows: &mut [bool], band: usize, l: usize) {
    let m = 128 << if l >= 4 { l - 3 } else { l };
    for r in (band * m / BANDS).saturating_sub(1)..=((band + 1) * m / BANDS + 1).min(m) {
        rows[r * N / m] = true;
        if l >= 4 {
            rows[N + 1 + r * N / m] = true;
        }
    }
}
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let end: usize = a[1].parse().unwrap();
    let mut data = Bank::read(&a[2], end);
    data.shifted = Bank::read(&a[5], end).v;
    assert_eq!(data.v.len(), data.shifted.len());
    assert_eq!(
        data.v[..BASE * data.stride],
        data.shifted[..BASE * data.stride]
    );
    if a.len() > 6 {
        let extra = Bank::read(&a[6], end);
        assert_eq!(extra.v.len(), BASE * data.stride);
        data.v[..BASE * data.stride].copy_from_slice(&extra.v);
    }
    let fine = Bank::read(&a[3], end);
    assert_eq!(data.v.len(), (BASE + (N + 1) * A) * data.stride);
    let mut max: f64 = 0.;
    for i in 0..256 {
        for t in 1..=end {
            let (x, y) = data.get(i, t);
            let (p, q) = fine.get(i, t);
            max = max.max((x - p).hypot(y - q) / data.get(i, 0).0);
        }
    }
    println!("Peak relative refinement difference {max:.3e}");
    let mut w = BufWriter::new(std::fs::File::create(&a[4]).unwrap());
    writeln!(w,"period,policy,before,work,burst,total_work,p99_fraction,max_fraction,rms_over_signal,after,waiting,levels").unwrap();
    for (name, lead, cap, ceiling) in [
        ("reactive", 0., 100., usize::MAX),
        ("cap_only", 0., 1., 100000),
        ("cap_relaxed", 0., 1.5, 100000),
        ("threshold_relaxed", 0.35, 1.5, 100000),
        ("early_simple", 0.45, 1., 100000),
        ("threshold", 0.35, 1., 100000),
        ("trend_slow", 0.25, 1., 100000),
        ("trend", 0.35, 1., 100000),
        ("trend_early", 0.45, 1., 100000),
        ("trend_tight", 0.45, 0.8, 100000),
        ("trend_relaxed", 0.35, 1.5, 100000),
    ] {
        let mut level = [0usize; BANDS];
        let mut rows = [false; 2 * (N + 1)];
        let mut paid = [0usize; 2 * (N + 1)];
        for b in 0..BANDS {
            insert(&mut rows, b, 0);
        }
        let mut previous = [0_f64; BANDS];
        let mut cumulative = 0;
        let mut peak: f64 = 0.;
        let mut peakq: f64 = 0.;
        let mut peaks: f64 = 0.;
        let mut peakwork = 0;
        let mut misses = 0;
        for t in 1..=end {
            let before = rows.iter().filter(|v| **v).count() * A + P;
            let budget = (before + (cap * before as f64) as usize)
                .min(ceiling)
                .max(before);
            let mut work = before;
            for (j, r) in rows.iter().enumerate() {
                if *r {
                    paid[j] += A;
                    assert_eq!(paid[j], A * t);
                }
            }
            let mut waiting = 0;
            let mut current = [0_f64; BANDS];
            // At the current checkpoint extrapolate the local maximum with a fourth-order growth model.
            // Charge any necessary integration from time zero before exposing a finer level.
            loop {
                let mut requests = Vec::new();
                for b in 0..BANDS {
                    if level[b] == 6 {
                        continue;
                    }
                    let error = (AUD + b * P / BANDS..AUD + (b + 1) * P / BANDS)
                        .map(|i| data.error(i, t, level[b]) / data.get(i, 0).0)
                        .fold(0., f64::max);
                    current[b] = error;
                    // Extrapolate the recent positive slope, damped toward a fixed safety margin.
                    let projection = if name.starts_with("trend") && previous[b] > 0. {
                        let slope = (error - previous[b]).max(0.);
                        let linear = error + lead * t as f64 * slope;
                        let prior = error * (1.0_f64 + lead).powi(4);
                        0.5 * prior + 0.5 * linear.min(2. * prior)
                    } else {
                        error * (1.0_f64 + lead).powi(4)
                    };
                    if projection >= 0.00075 {
                        requests.push((error, b));
                    }
                }
                if requests.is_empty() {
                    break;
                }
                requests.sort_by(|x, y| y.0.total_cmp(&x.0));
                let b = requests[0].1;
                let next = if level[b] == 1 { 4 } else { level[b] + 1 };
                let mut needed = rows;
                insert(&mut needed, b, next);
                for j in 0..rows.len() {
                    if needed[j] && !rows[j] {
                        let pay = (t * A - paid[j]).min(budget - work);
                        paid[j] += pay;
                        work += pay;
                        if paid[j] == t * A {
                            rows[j] = true;
                        }
                    }
                }
                if rows != needed {
                    waiting = requests.len();
                    break;
                }
                level[b] = next;
                previous[b] = 0.;
                current[b] = 0.;
            }
            previous = current;
            let after = rows.iter().filter(|v| **v).count() * A + P;
            cumulative += work;
            assert_eq!(cumulative, paid.iter().sum::<usize>() + t * P);
            let burst = work as f64 / before as f64;
            let (q, worst, signal) = data.metrics(t, &level);
            peak = peak.max(burst);
            peakq = peakq.max(q);
            peaks = peaks.max(signal);
            peakwork = peakwork.max(work);
            if q >= 0.001 || signal >= 0.02 {
                misses += 1;
            }
            let detail = level.iter().map(|l| l.to_string()).collect::<String>();
            writeln!(w,"{t},{name},{before},{work},{burst:.6},{cumulative},{q:.9e},{worst:.9e},{signal:.9e},{after},{waiting},{detail}").unwrap();
        }
        println!(
            "{name:16} {peak:5.2} {peakwork:6} {cumulative:8} {:.4}% {:.3}% {misses}",
            100. * peakq,
            100. * peaks
        );
    }
}
