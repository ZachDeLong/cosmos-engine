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
    writeln!(w,"period,policy,trajectories,new_trajectories,backfill_orbit_units,cumulative_orbit_units,p99_fraction,max_fraction,rms_over_signal,unresolved_bands,levels").unwrap();

    for (name, limit, adaptive) in [
        ("fixed", 0, false),
        ("uniform4", 2, false),
        ("uniform8", 3, false),
        ("adaptive4", 2, true),
        ("adaptive8", 3, true),
        ("uniform4x2", 5, false),
        ("uniform8x2", 6, false),
        ("adaptive4x2", 5, true),
        ("adaptive8x2", 6, true),
    ] {
        let mut levels = [if adaptive { 0 } else { limit }; BANDS];
        let mut rows = [false; 2 * (N + 1)];
        for b in 0..BANDS {
            insert(&mut rows, b, levels[b]);
        }
        let mut cost = 0;
        let mut first = None;
        let mut first_signal = None;
        for t in 1..=end {
            let old = rows.iter().filter(|x| **x).count() * A;
            let mut unresolved = 0;
            if adaptive {
                for b in 0..BANDS {
                    loop {
                        let bad = (AUD + b * P / BANDS..AUD + (b + 1) * P / BANDS).any(|i| {
                            assert_eq!(data.band(i), b);
                            data.error(i, t, levels[b]) / data.get(i, 0).0 >= 0.00075
                        });
                        if !bad {
                            break;
                        }
                        if levels[b] == limit {
                            unresolved += 1;
                            break;
                        }
                        levels[b] = if limit >= 4 && levels[b] == 1 {
                            4
                        } else {
                            levels[b] + 1
                        };
                        insert(&mut rows, b, levels[b]);
                    }
                }
            }
            let now = rows.iter().filter(|x| **x).count() * A;
            let count = now + if adaptive { P } else { 0 };
            let added = now - old;
            let backfill = added * (t - 1);
            cost += count + backfill;
            assert_eq!(cost, t * count);
            let (q, worst, signal) = data.metrics(t, &levels);
            if q >= 0.001 && first.is_none() {
                first = Some(t);
            }
            if signal >= 0.02 && first_signal.is_none() {
                first_signal = Some(t);
            }
            let detail = levels.iter().map(|l| l.to_string()).collect::<String>();
            writeln!(w,"{t},{name},{count},{added},{backfill},{cost},{q:.9e},{worst:.9e},{signal:.9e},{unresolved},{detail}").unwrap();
        }
        println!("{name} first p99 miss {first:?} first signal miss {first_signal:?}");
    }
}
