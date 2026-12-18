//! Small shared helpers: RNG, threading, percentiles, process priority.

use std::f64::consts::PI;

pub struct Rng(pub u64);
impl Rng {
    pub fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }
}

pub fn wrap(x: f64) -> f64 {
    let mut y = x % (2.0 * PI);
    if y > PI {
        y -= 2.0 * PI;
    }
    if y <= -PI {
        y += 2.0 * PI;
    }
    y
}

/// Map `f` over 0..n on `threads` threads, preserving order.
pub fn par_map<T: Send, F: Fn(usize) -> T + Sync>(n: usize, threads: usize, f: F) -> Vec<T> {
    if n == 0 {
        return Vec::new();
    }
    let chunk = n.div_ceil(threads.max(1));
    let mut out: Vec<T> = Vec::with_capacity(n);
    std::thread::scope(|sc| {
        let f = &f;
        let hs: Vec<_> = (0..n)
            .step_by(chunk)
            .map(|s| sc.spawn(move || (s..(s + chunk).min(n)).map(f).collect::<Vec<T>>()))
            .collect();
        for h in hs {
            out.extend(h.join().unwrap());
        }
    });
    out
}

/// (p50, p99, max) of a list; zeros if empty.
pub fn stats(v: &mut [f64]) -> (f64, f64, f64) {
    if v.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    // A non-finite value is a failure and must show up as the maximum.
    for x in v.iter_mut() {
        if x.is_nan() {
            *x = f64::INFINITY;
        }
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    (v[n / 2], v[((n as f64 * 0.99) as usize).min(n - 1)], v[n - 1])
}

/// Run at idle priority so a concurrent benchmark always wins the CPU.
pub fn set_idle_priority() {
    #[cfg(windows)]
    unsafe {
        extern "system" {
            fn GetCurrentProcess() -> isize;
            fn SetPriorityClass(h: isize, class: u32) -> i32;
        }
        SetPriorityClass(GetCurrentProcess(), 0x40);
    }
}
