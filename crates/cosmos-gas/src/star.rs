//! Pieces to begin with: an even crystal, a star.

use crate::gas::Pieces;
use glam::{DVec3, Vec3, Vec4};

/// Balls packed as tightly as they can be, `each` of them in a unit of space, within
/// a box around 0 that goes so far to each side.
pub fn crystal(half: DVec3, each: f64) -> Vec<DVec3> {
    // One for every a^3 / sqrt 2.
    let a = (2f64.sqrt() / each).cbrt();
    let (down, up) = (3f64.sqrt() / 2.0 * a, (2f64 / 3.0).sqrt() * a);
    let many = |x: f64, step: f64| (x / step).ceil() as i64 + 1;
    let mut all = vec![];
    for k in -many(half.z, up)..=many(half.z, up) {
        let odd = (k & 1) as f64;
        for j in -many(half.y, down)..=many(half.y, down) {
            for i in -many(half.x, a)..=many(half.x, a) {
                let x = DVec3::new(
                    (i as f64 + 0.5 * ((j & 1) as f64) + 0.5 * odd) * a,
                    (j as f64 + odd / 3.0) * down,
                    (k as f64 + 0.25) * up,
                );
                if x.abs().cmple(half).all() {
                    all.push(x);
                }
            }
        }
    }
    all
}

/// How fast a body goes at the farthest point of its orbit, for the pull of
/// `law::pull` and the distances of both ends.
pub fn outermost(near: f64, far: f64, g: f64) -> f64 {
    // At an end E = L^2 (r - 2 g) / (2 r^3) - 1/r, and it is the same at both.
    let own = |r: f64| (r - 2.0 * g) / (2.0 * r.powi(3));
    let l2 = (1.0 / far - 1.0 / near) / (own(far) - own(near));
    l2.sqrt() * (far - 2.0 * g) / (far * far)
}

/// A ball of gas that its own weight holds together, with P = K rho^(5/3) in all of
/// it (Lane and Emden's equation with n = 1.5): a small red star, or a white dwarf
/// that is not heavy.
pub struct Star {
    /// Radius over the star's, density over M/R^3, and the share of the mass within.
    pub table: Vec<[f64; 3]>,
    /// K in units of G M^(1/3) R.
    pub entropy: f64,
}

impl Default for Star {
    fn default() -> Self {
        Self::new()
    }
}

impl Star {
    pub fn new() -> Self {
        // t'' = -t^1.5 - 2 t' / x, from a series near 0.
        let rate = |x: f64, y: [f64; 2]| {
            let own = y[0].max(0.0).powf(1.5);
            [y[1], -own - 2.0 * y[1] / x]
        };
        let h = 1e-4;
        let mut x: f64 = 1e-3;
        let mut y: [f64; 2] = [1.0 - x * x / 6.0, -x / 3.0];
        let mut all = vec![[0.0, 1.0, 0.0]];
        let mut k = 0;
        while y[0] > 0.0 {
            if k % 20 == 0 {
                all.push([x, y[0].powf(1.5), -x * x * y[1]]);
            }
            k += 1;
            let add = |a: [f64; 2], s: f64| [y[0] + a[0] * s, y[1] + a[1] * s];
            let a = rate(x, y);
            let b = rate(x + 0.5 * h, add(a, 0.5 * h));
            let c = rate(x + 0.5 * h, add(b, 0.5 * h));
            let d = rate(x + h, add(c, h));
            y = [0, 1].map(|i| y[i] + h / 6.0 * (a[i] + 2.0 * (b[i] + c[i]) + d[i]));
            x += h;
        }
        // Here the surface is, and so much mass lies within.
        let (edge, within) = (x, -x * x * y[1]);
        all.push([edge, 0.0, within]);
        // R = a x and M = 4 pi a^3 rho0 m give rho0, and a^2 = 2.5 K rho0^(-1/3) /
        // (4 pi G) gives K.
        let four = 4.0 * std::f64::consts::PI;
        let rho0 = edge.powi(3) / (four * within);
        let entropy = four / 2.5 / (edge * edge) * rho0.cbrt();
        let table = all
            .iter()
            .map(|t| [t[0] / edge, t[1] * rho0, t[2] / within])
            .collect();
        Self { table, entropy }
    }

    /// The radius within which this share of the mass lies, and the density there.
    pub fn within(&self, share: f64) -> (f64, f64) {
        let k = self
            .table
            .partition_point(|t| t[2] < share)
            .clamp(1, self.table.len() - 1);
        let (a, b) = (self.table[k - 1], self.table[k]);
        // Close to the middle the mass grows as the radius cubed.
        let f = ((share - a[2]) / (b[2] - a[2]).max(1e-300)).clamp(0.0, 1.0);
        let f = if k == 1 { f.cbrt() } else { f };
        (a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f)
    }

    /// The density at a radius, over M/R^3.
    pub fn density(&self, r: f64) -> f64 {
        let k = self.table.partition_point(|t| t[0] < r);
        if k == 0 {
            return self.table[0][1];
        }
        if k >= self.table.len() {
            return 0.0;
        }
        let (a, b) = (self.table[k - 1], self.table[k]);
        a[1] + (b[1] - a[1]) * (r - a[0]) / (b[0] - a[0])
    }

    /// About `many` pieces of a star with this mass and radius: a crystal whose shells
    /// are drawn out until each holds the right mass. It still has to come to rest.
    pub fn pieces(&self, many: usize, mass: f64, radius: f64, eta: f64) -> Pieces {
        let each = many as f64 / (4.0 / 3.0 * std::f64::consts::PI);
        let mut all: Vec<DVec3> = crystal(DVec3::ONE, each)
            .into_iter()
            .filter(|x| x.length() < 1.0)
            .collect();
        all.sort_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
        let n = all.len() as f64;
        let entropy = self.entropy * mass.cbrt() * radius;
        let one = mass / n;
        let place = all
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let (r, rho) = self.within((i as f64 + 0.5) / n);
                let rho = rho.max(0.02) * mass / radius.powi(3);
                let h = eta * (one / rho).cbrt();
                let x = *x * (r * radius / x.length().max(1e-12));
                x.as_vec3().extend(h as f32)
            })
            .collect::<Vec<Vec4>>();
        Pieces {
            speed: vec![Vec3::ZERO.extend(entropy as f32); place.len()],
            place,
            mass: one as f32,
        }
    }
}
