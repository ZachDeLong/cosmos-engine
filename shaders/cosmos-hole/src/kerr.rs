//! Light about a black hole that spins, from the equations and nothing else.
//! The shaders and the host (`crates/cosmos-viewer/src/hole.rs`) both include
//! this file, the host once in f32 and once in f64, so what its tests check is
//! what the card runs.
//!
//! Lengths and times are in units of the hole's mass, GM/c² and GM/c³. `a` is
//! the spin over the mass, from 0 to 1, about +z. The horizon is at
//! 1 + sqrt(1 - a²).
//!
//! In Kerr's metric the ways of light come apart into two simple motions (Carter
//! 1968), each by a clock of its own, d s = d lambda / (r² + a² cos²): the
//! radius, taken as u = 1/r, and a direction `n`, a unit vector with z = cos.
//! With the energy e, the angular momentum about the axis l and Carter's
//! constant K = Q + l², both follow equations without fractions, roots or signs
//! to choose:
//!
//! ```text
//! u'' = (a² e² - K) u + 3 ((l - a e)² + Q) u² - 2 a² Q u³
//! n'' = -(K + 2 a² e² n_z²) n + a² e² n_z z
//! ```
//!
//! so nothing happens at the poles, at the horizon or where a ray turns around.
//! Without spin the first is the well-known u'' = 3 u² - u in the angle
//! sqrt(K) s, and the second is a great circle. What is left is how far the ray
//! has been dragged around the axis, and how long it took: two sums along the
//! way. Written plainly both blow up at the horizon. Here the part that does so
//! is taken out, and added again as a formula of the radius (`Spin::dragged`,
//! `Spin::tortoise`).
//!
//! A ray is followed backwards, from the eye to where its light came from.

#[allow(unused_imports)]
use super::{Float, R, V};

/// The hole: its spin, its horizon, and the horizon inside it.
#[derive(Clone, Copy)]
pub struct Spin {
    pub a: R,
    pub rim: R,
    pub under: R,
}

impl Spin {
    /// The radius that light would seem to have to go if it went straight out at
    /// speed 1 all the time.
    pub fn tortoise(&self, r: R) -> R {
        let wide = (self.rim - self.under).max(1e-9);
        let up = self.rim * (r - self.rim).abs().max(1e-20).ln();
        let down = self.under * (r - self.under).abs().max(1e-20).ln();
        r + 2.0 * (up - down) / wide
    }

    /// How far light that goes straight in or out is dragged around the axis,
    /// counted from far away.
    pub fn dragged(&self, r: R) -> R {
        let wide = (self.rim - self.under).max(1e-9);
        self.a / wide
            * ((r - self.rim).abs() / (r - self.under).abs().max(1e-20))
                .max(1e-20)
                .ln()
    }

    /// Turning rate of gas on a circle at 1/r = u in the equator's plane.
    pub fn turning(&self, u: R) -> R {
        let k = u * u.sqrt();
        k / (1.0 + self.a * k)
    }

    /// Frequency of light from gas on such a circle over what the light had
    /// there, for light with this energy and angular momentum: over its
    /// frequency at the eye if the energy is.
    pub fn shift(&self, u: R, e: R, l: R) -> R {
        let k = u * u.sqrt();
        let own = (1.0 - 3.0 * u + 2.0 * self.a * k).max(0.0).sqrt();
        own / ((1.0 + self.a * k) * e - k * l).max(1e-6)
    }
}

/// What stays the same along a ray, put together as the equations need it.
#[derive(Clone, Copy)]
pub struct Ray {
    /// Energy, and angular momentum about the axis.
    pub e: R,
    pub l: R,
    /// Carter's K, and a² e².
    pub k: R,
    pub ae2: R,
    /// Of u'': what stands before u, 3 u² and -2 u³.
    pub one: R,
    pub two: R,
    pub three: R,
}

/// A ray at some place on its way: 1/r and how fast it changes, the direction
/// and how fast it changes, both by the clock s. Then the two sums.
#[derive(Clone, Copy)]
pub struct Point {
    pub u: R,
    pub w: R,
    pub n: V,
    pub m: V,
    pub late: R,
    pub turn: R,
    /// Nothing. naga counts 48 bytes for this, Rust 40, and a shader in which the two
    /// differ is refused.
    pub spare: [R; 2],
}

impl Ray {
    pub fn new(a: R, e: R, l: R, k: R) -> Ray {
        let ae = a * e;
        Ray {
            e,
            l,
            k,
            ae2: ae * ae,
            one: ae * ae - k,
            // (l - a e)² + Q
            two: k + ae * (ae - 2.0 * l),
            three: a * a * (k - l * l),
        }
    }

    pub fn bend(&self, u: R) -> R {
        ((-2.0 * self.three * u + 3.0 * self.two) * u + self.one) * u
    }

    pub fn round(&self, n: V) -> V {
        let c = self.ae2 * n.z;
        n * -(self.k + 2.0 * c * n.z) + V::new(0.0, 0.0, c)
    }

    /// How fast the two sums grow: how late the light is, and how far it has
    /// been dragged, less what light has of both that goes straight in (`way` 1)
    /// or straight out (-1). Either is true all along a ray. The first is of use
    /// where it goes in, the second where it goes out: they have no large parts
    /// there that would cancel.
    fn rates(&self, a: R, way: R, u: R, w: R, z: R) -> (R, R) {
        let u2 = u * u;
        let q = 1.0 + a * a * u2;
        let s = self.two / (self.e * q - a * self.l * u2 + way * w).max(1e-9);
        (
            q * s + a * (self.l - a * self.e * (1.0 - z * z)),
            a * (u2 * s - self.e),
        )
    }

    /// Square of w at some u, from what stays the same.
    pub fn square(&self, u: R) -> R {
        let u2 = u * u;
        self.e * self.e + u2 * (self.one + u * (2.0 * self.two - self.three * u))
    }

    /// How far to go in one step: by how fast 1/r changes, and by how fast it and
    /// the direction swing. Deep inside 1/r swings faster than the direction.
    pub fn stride(&self, u: R, w: R) -> R {
        let swing = self.one + 6.0 * u * (self.two - self.three * u);
        (0.04 / w.abs().max(1e-6)).min(0.11 / self.k.max(swing.abs()).max(1e-12).sqrt())
    }

    /// A step of `h` (Nyström, fourth order). `way`: see `rates`.
    pub fn step(&self, a: R, way: R, p: Point, h: R) -> Point {
        let Point {
            u,
            w,
            n,
            m,
            late,
            turn,
            spare,
        } = p;
        let hh = h * h;
        let (ua, na) = (self.bend(u), self.round(n));
        let um = u + 0.5 * h * w + 0.125 * hh * ua;
        let nm = n + m * (0.5 * h) + na * (0.125 * hh);
        let (ub, nb) = (self.bend(um), self.round(nm));
        let ue = u + h * w + 0.5 * hh * ub;
        let ne = n + m * h + nb * (0.5 * hh);
        let (uc, nc) = (self.bend(ue), self.round(ne));
        let sixth = h / 6.0;
        let to = Point {
            u: u + h * w + h * sixth * (ua + 2.0 * ub),
            w: w + sixth * (ua + 4.0 * ub + uc),
            n: n + m * h + (na + nb * 2.0) * (h * sixth),
            m: m + (na + nb * 4.0 + nc) * sixth,
            late,
            turn,
            spare,
        };
        let wm = w + h * (5.0 * ua + 8.0 * ub - uc) / 24.0;
        let first = self.rates(a, way, u, w, n.z);
        let middle = self.rates(a, way, um, wm, nm.z);
        let last = self.rates(a, way, to.u, to.w, to.n.z);
        Point {
            late: late + sixth * (first.0 + 4.0 * middle.0 + last.0),
            turn: turn + sixth * (first.1 + 4.0 * middle.1 + last.1),
            ..to
        }
    }
}

/// What a ray does next.
pub const CROSSES: u32 = 0;
pub const FAR: u32 = 1;
pub const SWALLOWED: u32 = 2;

/// A ray on its way back from the eye, from one thing that happens to the next.
#[derive(Clone, Copy)]
pub struct Walk {
    pub ray: Ray,
    pub at: Point,
    /// Where it last met the plane of the disc, and which `way` was in use there.
    pub hit: Point,
    pub hit_way: R,
    /// 1 on the way in, -1 on the way out, and 1/r where that changed: at the end
    /// of the step in which it passed the hole. 0 if it went out from the start.
    pub way: R,
    pub least: R,
    pub over: bool,
    /// The horizon, 1/r.
    pub end: R,
    /// Length of the steps over the usual.
    pub fine: R,
    pub steps: u32,
    /// How far it has gone by the clock s. Times sqrt(K) that is about the angle
    /// it has gone around the hole.
    pub gone: R,
}

impl Walk {
    /// From an eye at 1/r = `u` in the direction `n`, with light of energy `e`,
    /// and u and n changing by `w` and `m` on the way back.
    pub fn new(spin: &Spin, e: R, u: R, w: R, n: V, m: V) -> Walk {
        // What does not stand across n comes from rounding.
        let m = m - n * n.dot(m);
        // The light comes the other way than it is followed.
        let l = n.y * m.x - n.x * m.y;
        let ae = spin.a * e * n.z;
        let ray = Ray::new(spin.a, e, l, m.dot(m) - ae * ae);
        let at = Point {
            u,
            w,
            n,
            m,
            late: 0.0,
            turn: 0.0,
            spare: [0.0; 2],
        };
        let end = 1.0 / spin.rim;
        // Light inside the horizon came in from outside only if it goes with
        // energy to spare where it came through.
        let inside = u > end;
        let spare = e * (1.0 + spin.a * spin.a * end * end) - spin.a * l * end * end;
        Walk {
            ray,
            at,
            hit: at,
            hit_way: 1.0,
            way: if w > 0.0 { 1.0 } else { -1.0 },
            least: 0.0,
            over: n.z >= 0.0,
            end: if inside && spare <= 0.0 { 0.0 } else { end },
            fine: 1.0,
            steps: 0,
            gone: 0.0,
        }
    }

    /// Goes on to where the ray crosses the plane of the disc, gets away or is
    /// swallowed. `most`: steps in all.
    pub fn next(&mut self, a: R, most: u32) -> u32 {
        while self.steps < most {
            self.steps += 1;
            let at = self.at;
            if at.u >= self.end && (at.w > 0.0 || self.end == 0.0) {
                return SWALLOWED;
            }
            let mut h = self.ray.stride(at.u, at.w) * self.fine;
            let way = self.way;
            let mut n = self.ray.step(a, way, at, h);
            let far = n.u <= 0.0;
            if far {
                // The rest of the way out, to where u is 0.
                h = h.min(at.u / (-at.w).max(1e-9));
                n = self.ray.step(a, way, at, h);
            }
            if n.w < 0.0 && way > 0.0 && !far {
                self.least = n.u;
                self.way = -1.0;
            }
            let crosses = (n.n.z >= 0.0) != self.over;
            if crosses {
                self.over = !self.over;
                // Where between the ends of the step: a cubic with the right
                // slopes, and Newton on it.
                let (za, zb) = (at.n.z, n.n.z);
                let (sa, sb) = (at.m.z * h, n.m.z * h);
                let mut t = (za / (za - zb)).max(0.0).min(1.0);
                let mut k = 0;
                while k < 3 {
                    k += 1;
                    let (t2, t3) = (t * t, t * t * t);
                    let rise = 3.0 * t2 - 2.0 * t3;
                    let z = za + (zb - za) * rise + (t3 - 2.0 * t2 + t) * sa + (t3 - t2) * sb;
                    let slope = (zb - za) * 6.0 * (t - t2)
                        + (3.0 * t2 - 4.0 * t + 1.0) * sa
                        + (3.0 * t2 - 2.0 * t) * sb;
                    if slope.abs() > 1e-12 {
                        t = (t - z / slope).max(0.0).min(1.0);
                    }
                }
                self.hit = self.ray.step(a, way, at, t * h);
                self.hit_way = way;
            }
            self.at = n;
            self.gone += h;
            // Its last step may be the one in which it meets a wide disc: that first, and
            // from there the next call finds almost nothing left.
            if far && !crosses {
                // What is left is almost nothing: straight on.
                let h = n.u / (-n.w).max(1e-9);
                self.at.n = n.n + n.m * h;
                self.at.turn += self.ray.rates(a, way, 0.0, n.w, n.n.z).1 * h;
                self.at.u = 0.0;
                self.gone += h;
                return FAR;
            }
            if crosses {
                return CROSSES;
            }
        }
        SWALLOWED
    }

    /// How far around the axis the light really was when it was at `p`, less what
    /// `p.n` says. `way`: the one in use there. `home`: `Spin::dragged` at the eye.
    pub fn swing(&self, spin: &Spin, p: &Point, way: R, home: R) -> R {
        let here = if p.u > 0.0 {
            spin.dragged(1.0 / p.u)
        } else {
            0.0
        };
        if way > 0.0 {
            here - 2.0 * home - p.turn
        } else if self.least > 0.0 {
            2.0 * (spin.dragged(1.0 / self.least) - home) - here - p.turn
        } else {
            -here - p.turn
        }
    }

    /// When the light was at `p`. `clocks`: the time at the eye less
    /// `Spin::tortoise` there, and that time with it.
    pub fn when(&self, spin: &Spin, p: &Point, way: R, clocks: (R, R)) -> R {
        let here = spin.tortoise(1.0 / p.u);
        if way > 0.0 {
            clocks.0 + here - p.late
        } else if self.least > 0.0 {
            clocks.0 + 2.0 * spin.tortoise(1.0 / self.least) - here - p.late
        } else {
            clocks.1 - here - p.late
        }
    }
}

/// `n` turned by an angle about the axis.
pub fn turned(n: V, by: R) -> V {
    let (s, c) = (by.sin(), by.cos());
    V::new(c * n.x - s * n.y, s * n.x + c * n.y, n.z)
}
