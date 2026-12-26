//! How matter falls about a black hole that spins, if nothing else acts on it:
//! exact. The shaders and the host both include this file, as `kerr.rs`, the host
//! in f32 and in f64. Lengths and times are in units of the hole's mass.
//!
//! The same two motions as for light, by the same clock s: 1/r and a direction.
//! With the energy e over the mass there is one more term in each:
//!
//! ```text
//! u'' = 1 + (a² (e² - 1) - K) u + 3 ((l - a e)² + Q) u² - 2 a² Q u³
//! n'' = -(K + 2 a² (e² - 1) n_z²) n + a² (e² - 1) n_z z
//! ```
//!
//! Without spin this is Newton's pull and the term that turns ovals. With it the
//! plane of an orbit turns about the hole's axis, and what goes round with the
//! spin can come closer than what goes against it.

use super::kerr::{Ray, Spin, turned};
#[allow(unused_imports)]
use super::{Float, R, V};

/// Something that falls: 1/r and its direction from the hole (by Boyer and
/// Lindquist's azimuth), how fast both change by the clock s, and its energy over
/// its mass.
#[derive(Clone, Copy)]
pub struct Fall {
    pub u: R,
    pub w: R,
    pub n: V,
    pub m: V,
    pub e: R,
}

impl Fall {
    /// Angular momentum about the axis over the mass.
    pub fn about(&self) -> R {
        self.n.x * self.m.y - self.n.y * self.m.x
    }

    /// Its place, if r and the direction were those of a flat space.
    pub fn at(&self) -> V {
        self.n * (1.0 / self.u)
    }

    /// What stays the same, put together for the equations.
    fn way(&self, a: R) -> Ray {
        let l = self.about();
        let free = a * a * (self.e * self.e - 1.0);
        let k = self.m.dot(self.m) - free * self.n.z * self.n.z;
        let ae = a * self.e;
        Ray {
            e: self.e,
            l,
            k,
            ae2: free,
            one: free - k,
            two: k + ae * (ae - 2.0 * l),
            three: a * a * (k - l * l),
        }
    }

    /// How fast the time far away goes by the clock s, and how fast the axis' own
    /// turning carries it around.
    fn rates(a: R, way: &Ray, u: R, z: R) -> (R, R) {
        let u2 = u * u;
        let q = 1.0 + a * a * u2;
        let p = way.e * q - a * way.l * u2;
        let d = (1.0 - 2.0 * u + a * a * u2).max(1e-3);
        (
            q * p / (u2 * d) + a * (way.l - a * way.e * (1.0 - z * z)),
            a * (p / d - way.e),
        )
    }

    /// One step of about `left` on the clock far away at the most (Nyström, fourth
    /// order), and how much of `left` is over: a bit less than nothing if the step was
    /// longer than it seemed. `fine`: the longest step as an angle.
    pub fn step(self, spin: &Spin, left: R, fine: R) -> (Fall, R) {
        let a = spin.a;
        let way = self.way(a);
        let Fall { u, w, n, m, e } = self;
        let first = Self::rates(a, &way, u, n.z);
        let swing = way.one + 6.0 * u * (way.two - way.three * u);
        let most = fine / way.k.max(swing.abs()).max(1e-6).sqrt();
        let most = most.min(0.05 / w.abs().max(1e-6));
        let h = (left / first.0).max(-most).min(most);
        let hh = h * h;
        let (ua, na) = (1.0 + way.bend(u), way.round(n));
        let um = u + 0.5 * h * w + 0.125 * hh * ua;
        let nm = n + m * (0.5 * h) + na * (0.125 * hh);
        let (ub, nb) = (1.0 + way.bend(um), way.round(nm));
        let ue = u + h * w + 0.5 * hh * ub;
        let ne = n + m * h + nb * (0.5 * hh);
        let (uc, nc) = (1.0 + way.bend(ue), way.round(ne));
        let sixth = h / 6.0;
        let u1 = u + h * w + h * sixth * (ua + 2.0 * ub);
        let n1 = n + m * h + (na + nb * 2.0) * (h * sixth);
        let m1 = m + (na + nb * 4.0 + nc) * sixth;
        let middle = Self::rates(a, &way, um, nm.z);
        let last = Self::rates(a, &way, u1, n1.z);
        let gone = sixth * (first.0 + 4.0 * middle.0 + last.0);
        let turn = sixth * (first.1 + 4.0 * middle.1 + last.1);
        let to = Fall {
            u: u1,
            w: w + sixth * (ua + 4.0 * ub + uc),
            n: turned(n1.normalize(), turn),
            m: turned(m1, turn),
            e,
        };
        (to, left - gone)
    }

    /// The same thing a little way off, with the same speed by its own clock.
    pub fn moved(&self, spin: &Spin, by: V) -> Fall {
        let a = spin.a;
        let sigma = |r: R, z: R| r * r + a * a * z * z;
        let r = 1.0 / self.u;
        let speed = (self.n * (-self.w * r * r) + self.m * r) * (1.0 / sigma(r, self.n.z));
        let x = self.at() + by;
        let r = x.length();
        let n = x * (1.0 / r);
        let v = speed * sigma(r, n.z);
        let out = v.dot(n);
        let m = (v - n * out) * (1.0 / r);
        let l = n.x * m.y - n.y * m.x;
        // The energy that goes with that: matter's own clock runs at one second a
        // second.
        let (r2, a2, z2) = (r * r, a * a, n.z * n.z);
        let delta = r2 - 2.0 * r + a2;
        let wide = r2 + a2;
        let p = wide * wide - delta * a2 * (1.0 - z2);
        let q = 2.0 * a * l * r / p;
        let c = (a2 * l * l - delta * (r2 + m.dot(m) + a2 * z2) - out * out) / p;
        Fall {
            u: 1.0 / r,
            w: -out / r2,
            n,
            m,
            e: q + (q * q - c).max(0.0).sqrt(),
        }
    }

    /// Frequency of light where it leaves this thing, by its own clock. `ray`, `w`
    /// and `m` are the light's, followed backwards, with its azimuth as here.
    pub fn sent(&self, a: R, ray: &Ray, w: R, m: V) -> R {
        let u2 = self.u * self.u;
        let q = 1.0 + a * a * u2;
        let l = self.about();
        let light = ray.e * q - a * ray.l * u2;
        let own = self.e * q - a * l * u2;
        let d = (1.0 - 2.0 * self.u + a * a * u2).max(1e-3);
        let sin2 = 1.0 - self.n.z * self.n.z;
        // Forwards the light goes the other way: both w and m change their sign.
        let radial = (light * own + w * self.w) / (d * u2);
        let round = a * a * ray.e * self.e * sin2 - a * (ray.e * l + self.e * ray.l);
        (radial - round + m.dot(self.m)) * u2 / (1.0 + a * a * u2 * self.n.z * self.n.z)
    }
}
