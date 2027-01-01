//! Smooth curves through points that never overshoot them (Fritsch and Carlson 1980).

#[derive(Clone, Debug, Default)]
pub struct Curve {
    x: Vec<f64>,
    y: Vec<f64>,
    slope: Vec<f64>,
}

impl Curve {
    /// `x` must grow. Points closer than a part in 10^12 are left out.
    pub fn new(points: impl IntoIterator<Item = (f64, f64)>) -> Self {
        let (mut x, mut y): (Vec<f64>, Vec<f64>) = (vec![], vec![]);
        for (a, b) in points {
            if x.last().is_none_or(|l| a > l + l.abs() * 1e-12) {
                x.push(a);
                y.push(b);
            }
        }
        let n = x.len();
        let mut slope = vec![0.0; n];
        if n > 1 {
            let d: Vec<f64> = (1..n)
                .map(|i| (y[i] - y[i - 1]) / (x[i] - x[i - 1]))
                .collect();
            slope[0] = d[0];
            slope[n - 1] = d[n - 2];
            for i in 1..n - 1 {
                if d[i - 1] * d[i] > 0.0 {
                    let (a, b) = (x[i] - x[i - 1], x[i + 1] - x[i]);
                    let (p, q) = (2.0 * b + a, b + 2.0 * a);
                    slope[i] = (p + q) / (p / d[i - 1] + q / d[i]);
                }
            }
        }
        Self { x, y, slope }
    }

    pub fn first(&self) -> f64 {
        self.x[0]
    }

    pub fn last(&self) -> f64 {
        self.x[self.x.len() - 1]
    }

    /// Straight on beyond the ends.
    pub fn at(&self, x: f64) -> f64 {
        let n = self.x.len();
        if n == 1 {
            return self.y[0];
        }
        if x <= self.x[0] {
            return self.y[0] + (x - self.x[0]) * self.slope[0];
        }
        if x >= self.x[n - 1] {
            return self.y[n - 1] + (x - self.x[n - 1]) * self.slope[n - 1];
        }
        let i = self.x.partition_point(|a| *a <= x).clamp(1, n - 1) - 1;
        let h = self.x[i + 1] - self.x[i];
        let t = (x - self.x[i]) / h;
        let s = 1.0 - t;
        (self.y[i] * (1.0 + 2.0 * t) + h * self.slope[i] * t) * s * s
            + (self.y[i + 1] * (3.0 - 2.0 * t) - h * self.slope[i + 1] * s) * t * t
    }
}

/// Where `f` changes its sign between `a` and `b`.
pub fn zero(mut a: f64, mut b: f64, f: impl Fn(f64) -> f64) -> f64 {
    let up = f(b) > f(a);
    for _ in 0..200 {
        let m = 0.5 * (a + b);
        if m == a || m == b {
            break;
        }
        if (f(m) > 0.0) == up {
            b = m;
        } else {
            a = m;
        }
    }
    0.5 * (a + b)
}
