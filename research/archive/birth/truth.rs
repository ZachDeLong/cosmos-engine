// Offline f64 trajectory bank. Build with rustc -O --edition=2021 integrate.rs
use std::{
    f64::consts::TAU,
    fs::File,
    io::{BufWriter, Write},
};
const N: usize = 1024;
const A: usize = 64;
const PROBES: usize = 512;
const AUDIT: usize = 8192;
fn uniform(s: &mut u64) -> f64 {
    *s = s
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (*s >> 11) as f64 / 9007199254740992.
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let mu: f64 = args[1].parse().unwrap();
    let periods: usize = args[2].parse().unwrap();
    let steps: usize = args[3].parse().unwrap();
    let w = (1. + mu).sqrt();
    let p = TAU / w;
    let mut weights = vec![1.];
    for power in [3., 5.] {
        let u = 1. / (2. - 2f64.powf(1. / power));
        weights = [u, 1. - 2. * u, u]
            .iter()
            .flat_map(|k| weights.iter().map(move |v| v * k))
            .collect();
    }
    // Symmetric composition of drift-kick-drift. Lunar phase repeats each period.
    let mut kicks = Vec::new();
    for i in 0..steps {
        let mut tau = i as f64;
        for factor in &weights {
            let dt = p * factor / steps as f64;
            let (y, x) = ((tau + 0.5 * factor) * TAU / steps as f64).sin_cos();
            kicks.push((dt, x, y));
            tau += factor;
        }
    }
    let mut labels = Vec::new();
    let mut seed: u64 = args[5].parse().unwrap();
    for _ in 0..AUDIT {
        labels.push((
            (0.3025 + 0.42 * uniform(&mut seed)).sqrt(),
            TAU * uniform(&mut seed),
        ));
    }
    for k in 0..PROBES {
        labels.push((
            0.55 + 0.3 * (k as f64 + uniform(&mut seed)) / PROBES as f64,
            TAU * uniform(&mut seed),
        ));
    }
    for i in 0..=N {
        for j in 0..A {
            labels.push((0.55 + 0.3 * i as f64 / N as f64, TAU * j as f64 / A as f64));
        }
    }
    labels.truncate(AUDIT + PROBES);
    let stride = 2 + 4 * periods;
    let mut out = vec![0.; stride * labels.len()];
    std::thread::scope(|scope| {
        for (chunk, lab) in out
            .chunks_mut(stride * labels.len().div_ceil(8))
            .zip(labels.chunks(labels.len().div_ceil(8)))
        {
            let kicks = &kicks;
            scope.spawn(move || {
                for (dst, &(r, a)) in chunk.chunks_mut(stride).zip(lab) {
                    dst[0] = r;
                    dst[1] = a;
                    let (s, c) = a.sin_cos();
                    let (mut x, mut y, mut vx, mut vy) =
                        (r * c, r * s, -s / r.sqrt(), c / r.sqrt());
                    for k in 1..=periods {
                        for &(dt, mx, my) in kicks {
                            x += vx * (dt * 0.5);
                            y += vy * (dt * 0.5);
                            let dx = mx - x;
                            let dy = my - y;
                            let d2 = dx * dx + dy * dy;
                            let r2 = x * x + y * y;
                            let f = mu / (d2 * d2.sqrt());
                            let g = 1. / (r2 * r2.sqrt());
                            vx += dt * (dx * f - x * g - mu * mx);
                            vy += dt * (dy * f - y * g - mu * my);
                            x += vx * (dt * 0.5);
                            y += vy * (dt * 0.5);
                        }
                        let (sn, cs) = (a + k as f64 * p / (r * r.sqrt())).sin_cos();
                        dst[4 * k - 2] = x * cs + y * sn - r;
                        dst[4 * k - 1] = y * cs - x * sn;
                        dst[4 * k] = vx * cs + vy * sn;
                        dst[4 * k + 1] = vy * cs - vx * sn - 1. / r.sqrt();
                    }
                }
            });
        }
    });
    let mut file = BufWriter::new(File::create(&args[4]).unwrap());
    for x in out {
        assert!(x.is_finite());
        file.write_all(&x.to_le_bytes()).unwrap();
    }
}
