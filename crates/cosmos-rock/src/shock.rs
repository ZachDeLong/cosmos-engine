//! Shocks, solved for our materials: what the jump conditions of Rankine and Hugoniot leave
//! over, two blocks that hit each other, and a simple flow in one dimension to check both.
//! The particle code can be held against [`Hit`].

use crate::curve::zero;
use crate::table::Matter;

/// Matter in one state that moves as one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub rho: f64,
    /// Its heat.
    pub u: f64,
    pub p: f64,
    /// Its speed.
    pub v: f64,
}

impl Matter {
    /// Matter with a temperature and nothing but `p` pressing on it, at rest.
    pub fn rest_at(&self, kelvin: f64, p: f64) -> Block {
        // From dense to thin: the first density at which it presses no more than that.
        let (mut low, mut high) = (0.2 * self.rest(), 1.6 * self.rest());
        for _ in 0..100 {
            let rho = 0.5 * (low + high);
            if self.pressure(rho, self.heat_at(rho, kelvin)) > p {
                high = rho;
            } else {
                low = rho;
            }
        }
        let u = self.heat_at(high, kelvin);
        Block {
            rho: high,
            u,
            p: self.pressure(high, u),
            v: 0.0,
        }
    }

    /// The state behind a shock that makes matter `faster` than `a`, and the shock's speed
    /// against `a`.
    pub fn shock(&self, a: &Block, faster: f64) -> (Block, f64) {
        if faster <= 0.0 {
            return (*a, self.look(a.rho, a.u).sound);
        }
        let behind = |d: f64| {
            let p = a.p + a.rho * d * faster;
            Block {
                rho: a.rho * d / (d - faster),
                u: a.u + 0.5 * faster * faster + a.p * faster / (a.rho * d),
                p,
                v: a.v + faster,
            }
        };
        // The slower the shock, the denser what is behind it, and the harder that pushes.
        let d = zero(faster * 1.01, faster + 60_000.0, |d| {
            let b = behind(d);
            b.p - self.pressure(b.rho, b.u)
        });
        (behind(d), d)
    }

    /// Let go without heat from outside until only `to` presses: states on the way, thinner
    /// and thinner.
    pub fn release(&self, a: &Block, to: f64) -> Vec<Block> {
        let mut all = vec![*a];
        let mut b = *a;
        let (thin, _) = self.range();
        while b.p > to && b.rho > thin {
            // du/dln(rho) = P/rho, fourth order.
            let h = -2e-3;
            let rate = |x: f64, u: f64| self.pressure(x, u) / x;
            let at = |f: f64| b.rho * (f * h).exp();
            let k1 = rate(b.rho, b.u);
            let k2 = rate(at(0.5), b.u + 0.5 * h * k1);
            let k3 = rate(at(0.5), b.u + 0.5 * h * k2);
            let k4 = rate(at(1.0), b.u + h * k3);
            b.u += h / 6.0 * (k1 + 2.0 * (k2 + k3) + k4);
            b.rho = at(1.0);
            b.p = self.pressure(b.rho, b.u);
            all.push(b);
        }
        all
    }
}

/// Two blocks that hit each other at x = 0 at the time 0, the left one from the left, each so
/// thick that nothing comes back from its far side. Exact but for rounding.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub left: Block,
    pub right: Block,
    /// Behind the shocks, left and right of where they touch: the same pressure and speed.
    pub inner: [Block; 2],
    /// Where the shocks are after a second, and where the blocks touch.
    pub shocks: [f64; 2],
    pub touch: f64,
}

impl Hit {
    pub fn new(a: &Matter, left: Block, b: &Matter, right: Block) -> Self {
        let fast = left.v - right.v;
        assert!(fast > 0.0, "they do not hit each other");
        let own = |v: f64| (a.shock(&left, left.v - v), b.shock(&right, v - right.v));
        let v = zero(right.v, left.v, |v| {
            let (x, y) = own(v);
            y.0.p - x.0.p
        });
        let ((mut x, d), (y, e)) = own(v);
        // To the left the shock slows matter down.
        x.v = v;
        Self {
            left,
            right,
            inner: [x, y],
            shocks: [left.v - d, right.v + e],
            touch: v,
        }
    }

    /// What is at a place at a time after the touch, and whether it is the left material.
    pub fn at(&self, x: f64, t: f64) -> (Block, bool) {
        let s = x / t;
        if s < self.shocks[0] {
            (self.left, true)
        } else if s < self.touch {
            (self.inner[0], true)
        } else if s < self.shocks[1] {
            (self.inner[1], false)
        } else {
            (self.right, false)
        }
    }

    /// By how much mass, momentum and energy are not kept across both shocks, over what
    /// flows through them.
    pub fn off(&self) -> f64 {
        let one = |a: &Block, b: &Block, s: f64| {
            let flow = |x: &Block| {
                let w = x.v - s;
                let m = x.rho * w;
                [m, m * w + x.p, m * (x.u + 0.5 * w * w) + x.p * w]
            };
            let (p, q) = (flow(a), flow(b));
            (0..3)
                .map(|k| ((p[k] - q[k]) / p[k]).abs())
                .fold(0.0, f64::max)
        };
        one(&self.left, &self.inner[0], self.shocks[0]).max(one(
            &self.right,
            &self.inner[1],
            self.shocks[1],
        ))
    }
}

/// A cell of a flow in one dimension that moves with the matter.
#[derive(Clone, Copy, Debug)]
pub struct Slab {
    /// Its middle.
    pub x: f64,
    pub block: Block,
    pub left: bool,
}

/// The same hit worked out step by step in `cells` cells on each side, with friction that
/// spreads a shock over some of them (von Neumann and Richtmyer 1950): a check on [`Hit`]
/// that shares nothing with it but the material. Each block is 1 m thick; it ends when the
/// faster shock has crossed `share` of its block. The time comes back, too.
pub fn flow(hit: &Hit, a: &Matter, b: &Matter, cells: usize, share: f64) -> (Vec<Slab>, f64) {
    let n = 2 * cells;
    let dx = 1.0 / cells as f64;
    let mut x: Vec<f64> = (0..=n).map(|i| (i as f64 - cells as f64) * dx).collect();
    let own = |i: usize| {
        if i < cells {
            (a, hit.left)
        } else {
            (b, hit.right)
        }
    };
    let mut v: Vec<f64> = (0..=n)
        .map(|i| match i.cmp(&cells) {
            std::cmp::Ordering::Less => hit.left.v,
            std::cmp::Ordering::Equal => 0.0,
            std::cmp::Ordering::Greater => hit.right.v,
        })
        .collect();
    let mass: Vec<f64> = (0..n).map(|i| own(i).1.rho * dx).collect();
    v[cells] = (hit.left.v * mass[0] + hit.right.v * mass[n - 1]) / (mass[0] + mass[n - 1]);
    let mut u: Vec<f64> = (0..n).map(|i| own(i).1.u).collect();
    let mut rho: Vec<f64> = (0..n).map(|i| own(i).1.rho).collect();
    let mut p: Vec<f64> = (0..n).map(|i| own(i).1.p).collect();
    let mut q = vec![0.0; n];
    let fastest = (hit.left.v - hit.shocks[0]).max(hit.shocks[1] - hit.right.v);
    let end = share / fastest;
    let mut t = 0.0;
    while t < end {
        let mut dt = end - t;
        for i in 0..n {
            let c = own(i).0.look(rho[i], u[i]).sound;
            let wide = x[i + 1] - x[i];
            dt = dt.min(0.25 * wide / (c + 4.0 * (v[i + 1] - v[i]).abs()));
        }
        // The far sides go on as before.
        for i in 1..n {
            let push = (p[i - 1] + q[i - 1]) - (p[i] + q[i]);
            v[i] += dt * push / (0.5 * (mass[i - 1] + mass[i]));
        }
        for i in 0..=n {
            x[i] += v[i] * dt;
        }
        for i in 0..n {
            let m = own(i).0;
            let old = 1.0 / rho[i];
            let new = (x[i + 1] - x[i]) / mass[i];
            let r = 1.0 / new;
            let dv = v[i + 1] - v[i];
            let c = m.look(rho[i], u[i]).sound;
            let q1 = if dv < 0.0 {
                r * (2.0 * dv * dv - 0.3 * c * dv)
            } else {
                0.0
            };
            let q0 = 0.5 * (q[i] + q1);
            let mut heat = u[i] - (p[i] + q0) * (new - old);
            for _ in 0..3 {
                let own = m.pressure(r, heat);
                heat = u[i] - (0.5 * (p[i] + own) + q0) * (new - old);
            }
            u[i] = heat;
            rho[i] = r;
            p[i] = m.pressure(r, heat);
            q[i] = q1;
        }
        t += dt;
    }
    let all = (0..n)
        .map(|i| Slab {
            x: 0.5 * (x[i] + x[i + 1]),
            block: Block {
                rho: rho[i],
                u: u[i],
                p: p[i],
                v: 0.5 * (v[i] + v[i + 1]),
            },
            left: i < cells,
        })
        .collect();
    (all, t)
}
