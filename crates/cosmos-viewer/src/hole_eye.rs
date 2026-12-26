//! The eye near a black hole that spins: where it is, how it moves, and what
//! that does to the light it sees. It may hover, go around, fly or fall, also
//! through the horizon.
//!
//! Places are Kerr and Schild's Cartesian coordinates, in which nothing happens
//! at the horizon. A place with the radius r in the direction n (a unit vector)
//! is at `r n + a z × n`. Lengths and times are in units of the hole's mass.

use glam::DVec3;

/// Something with a time and three lengths.
pub type Four = [f64; 4];

fn four(t: f64, x: DVec3) -> Four {
    [t, x.x, x.y, x.z]
}

fn rest(v: &Four) -> DVec3 {
    DVec3::new(v[1], v[2], v[3])
}

fn add(a: &Four, b: &Four, by: f64) -> Four {
    std::array::from_fn(|i| a[i] + by * b[i])
}

/// The hole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spin {
    pub a: f64,
}

impl Spin {
    /// The horizon, and the one inside it.
    pub fn horizon(&self) -> f64 {
        1.0 + (1.0 - self.a * self.a).sqrt()
    }

    pub fn under(&self) -> f64 {
        1.0 - (1.0 - self.a * self.a).sqrt()
    }

    /// Where a fall ends: just above the inner horizon, or with little or no spin just
    /// above the middle. From there light still gets out within the shader's 400 steps.
    pub fn end(&self) -> f64 {
        (1.02 * self.under()).max(0.06) + 0.04
    }

    /// The last stable circle of matter that goes round with the hole's spin
    /// (Bardeen, Press and Teukolsky 1972).
    pub fn last_circle(&self) -> f64 {
        self.last_stable(1.0)
    }

    /// The same for either way: 1 with the spin, -1 against it.
    pub fn last_stable(&self, way: f64) -> f64 {
        let a = self.a;
        let z1 = 1.0 + (1.0 - a * a).cbrt() * ((1.0 + a).cbrt() + (1.0 - a).cbrt());
        let z2 = (3.0 * a * a + z1 * z1).sqrt();
        3.0 + z2 - way * ((3.0 - z1) * (3.0 + z1 + 2.0 * z2)).sqrt()
    }

    /// Where the direction `n` at the radius r is.
    pub fn place(&self, r: f64, n: DVec3) -> DVec3 {
        n * r + DVec3::new(-n.y, n.x, 0.0) * self.a
    }

    /// Radius and direction of a place.
    pub fn at(&self, x: DVec3) -> (f64, DVec3) {
        let a = self.a;
        let b = x.length_squared() - a * a;
        let s = b.hypot(2.0 * a * x.z);
        let r2 = if b > 0.0 {
            0.5 * (b + s)
        } else {
            2.0 * (a * x.z).powi(2) / (s - b)
        };
        let r = r2.sqrt();
        let ra = r2 + a * a;
        let n = DVec3::new((r * x.x + a * x.y) / ra, (r * x.y - a * x.x) / ra, x.z / r);
        (r, n)
    }

    /// How strong the field is, and its null direction, which is `n`.
    fn field(&self, x: DVec3) -> (f64, DVec3) {
        let (r, n) = self.at(x);
        (2.0 * r / (r * r + (self.a * n.z).powi(2)), n)
    }

    pub fn dot(&self, x: DVec3, v: &Four, w: &Four) -> f64 {
        let (f, n) = self.field(x);
        let (a, b) = (v[0] + n.dot(rest(v)), w[0] + n.dot(rest(w)));
        rest(v).dot(rest(w)) - v[0] * w[0] + f * a * b
    }

    fn lower(&self, x: DVec3, v: &Four) -> Four {
        let (f, n) = self.field(x);
        let along = f * (v[0] + n.dot(rest(v)));
        four(-v[0] + along, rest(v) + n * along)
    }

    fn raise(&self, x: DVec3, p: &Four) -> Four {
        let (f, n) = self.field(x);
        let along = f * (n.dot(rest(p)) - p[0]);
        four(-p[0] + along, rest(p) - n * along)
    }

    /// What turns `v` as it is carried along `u` without being turned: minus the
    /// metric's connection, from differences of the metric.
    fn carried(&self, x: DVec3, u: &Four, v: &Four) -> Four {
        let h = 1e-3 * self.at(x).0.max(0.05);
        // The part of the metric that is not flat, between two vectors.
        let part = |x: DVec3, u: &Four, v: &Four| {
            let (f, n) = self.field(x);
            f * (u[0] + n.dot(rest(u))) * (v[0] + n.dot(rest(v)))
        };
        let slope = |way: DVec3, u: &Four, v: &Four| {
            let at = |k: f64| part(x + way * (k * h), u, v);
            (8.0 * (at(1.0) - at(-1.0)) - at(2.0) + at(-2.0)) / (12.0 * h)
        };
        let axis: [Four; 4] = std::array::from_fn(|i| std::array::from_fn(|j| f64::from(i == j)));
        let down: Four = std::array::from_fn(|m| {
            let change = if m == 0 {
                0.0
            } else {
                slope(rest(&axis[m]), u, v)
            };
            slope(rest(u), &axis[m], v) + slope(rest(v), &axis[m], u) - change
        });
        self.raise(x, &down).map(|c| -0.5 * c)
    }

    /// Turning rate of a circle in the plane of the disc for someone far away.
    pub fn turning(&self, r: f64) -> f64 {
        1.0 / (r.powf(1.5) + self.a)
    }

    /// The speed of such a circle for an eye that hovers there, over that of
    /// light. More than 1 where no circle is possible.
    pub fn circling(&self, r: f64) -> f64 {
        let a = self.a;
        let delta = r * r - 2.0 * r + a * a;
        let big = (r * r + a * a).powi(2) - a * a * delta;
        (self.turning(r) - 2.0 * a * r / big) * big / (r * r * delta.sqrt())
    }

    /// The radius that light would seem to have to go if it went straight out at
    /// speed 1, and how far it is dragged around the axis on the way.
    pub fn tortoise(&self, r: f64) -> (f64, f64) {
        let (p, m) = (self.horizon(), self.under());
        let wide = (p - m).max(1e-12);
        let (up, down) = (
            (r - p).abs().max(1e-300).ln(),
            (r - m).abs().max(1e-300).ln(),
        );
        (
            r + 2.0 * (p * up - m * down) / wide,
            self.a / wide * (up - down),
        )
    }
}

/// An eye: when and where it is, how it moves (a time-like vector of length -1),
/// and the three directions of its picture: right, up and ahead.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub spin: Spin,
    pub time: f64,
    pub x: DVec3,
    pub legs: [Four; 4],
}

/// How the light of a picture starts, as the shader needs it: each row times
/// (right, up, ahead, 1) of a pixel's direction gives a number.
#[derive(Clone, Copy, Debug)]
pub struct Rows {
    pub n: DVec3,
    /// 1/r, the energy, how 1/r changes on the way back, and how n does.
    pub u: f64,
    pub energy: Four,
    pub inward: Four,
    pub across: [Four; 3],
}

impl Eye {
    /// An eye at the radius r in the direction n that has no angular momentum: it
    /// hovers, and near a spinning hole space carries it around the axis. `right`
    /// and `up` are unit vectors in its own space, in which n is straight out and
    /// z the hole's axis. It may move with `speed` there, less than 1. Outside of
    /// the horizon only.
    pub fn new(spin: Spin, r: f64, n: DVec3, right: DVec3, up: DVec3, speed: DVec3) -> Self {
        let mut n = n.normalize();
        if n.x.hypot(n.y) < 1e-7 {
            // At the pole every way is along a meridian. Any will do.
            n = DVec3::new(1e-7, 0.0, n.z.signum()).normalize();
        }
        let a = spin.a;
        let x = spin.place(r, n);
        let east = DVec3::new(-n.y, n.x, 0.0).normalize();
        let south = east.cross(n);
        let z = DVec3::Z;
        // How the place changes with r, along the meridian, and around the axis.
        let ways = [n, south * r + z.cross(south) * a, z.cross(x)];
        let whole = ways[0].dot(ways[1].cross(ways[2]));
        let slope_r = ways[1].cross(ways[2]) / whole;
        let slope_south = ways[2].cross(ways[0]) / whole;
        let delta = r * r - 2.0 * r + a * a;
        let unit = |v: Four| {
            let size = spin.dot(x, &v, &v).abs().sqrt();
            v.map(|c| c / size)
        };
        // Across every surface of equal time, as someone far away counts time.
        let own = unit(spin.raise(x, &four(-1.0, slope_r * (2.0 * r / delta))));
        let out = unit(spin.raise(x, &four(0.0, slope_r)));
        let down = unit(spin.raise(x, &four(0.0, slope_south)));
        let round = unit(four(0.0, ways[2]));
        let leg = |v: DVec3| {
            let v = [v.dot(n), v.dot(south), v.dot(east)];
            let c = |i: usize| v[0] * out[i] + v[1] * down[i] + v[2] * round[i];
            std::array::from_fn(c)
        };
        let legs = [own, leg(right), leg(up), leg(up.cross(right))];
        let mut eye = Self {
            spin,
            time: 0.0,
            x,
            legs,
        };
        let axes = [right, up, up.cross(right)];
        eye.push(axes.map(|v| v.dot(speed)));
        eye
    }

    /// Radius and direction from the hole.
    pub fn at(&self) -> (f64, DVec3) {
        self.spin.at(self.x)
    }

    /// Changes its speed by `speed`, over that of light, in its own directions.
    /// The picture is not turned: what changes is aberration.
    pub fn push(&mut self, speed: [f64; 3]) {
        let v2: f64 = speed.iter().map(|v| v * v).sum();
        if v2 == 0.0 {
            return;
        }
        assert!(v2 < 1.0, "faster than light");
        let gamma = 1.0 / (1.0 - v2).sqrt();
        let old = self.legs;
        let mut along = [0.0; 4];
        for (v, leg) in speed.iter().zip(&old[1..]) {
            along = add(&along, leg, *v);
        }
        self.legs[0] = add(&old[0], &along, 1.0).map(|c| c * gamma);
        for (k, v) in speed.iter().enumerate() {
            let part = add(&old[k + 1], &along, (gamma - 1.0) * v / v2);
            self.legs[k + 1] = add(&part, &old[0], gamma * v);
        }
    }

    /// Turns the picture: `right` and `up` in its own directions.
    pub fn turned(&self, right: DVec3, up: DVec3) -> Self {
        let leg = |v: DVec3| {
            let c =
                |i: usize| v.x * self.legs[1][i] + v.y * self.legs[2][i] + v.z * self.legs[3][i];
            std::array::from_fn(c)
        };
        let (right, up) = (right.normalize(), up.normalize());
        // Ahead is up × right in these left-handed picture axes.
        let ahead = right.cross(up);
        Self {
            legs: [self.legs[0], leg(right), leg(up), leg(ahead)],
            ..*self
        }
    }

    /// Falls freely for so long by its own clock, without turning (as gyroscopes
    /// would keep it). In steps that suit the place.
    pub fn fall(&mut self, mut long: f64) {
        while long > 0.0 {
            let r = self.at().0;
            let h = long.min(0.02 * r * r.sqrt().max(0.2));
            long -= h;
            self.fall_step(h);
        }
        self.straighten();
    }

    /// For how long it can fall by its own clock before its radius is a tenth less.
    pub fn a_tenth(&self) -> f64 {
        let r = self.at().0;
        let h = 1e-6 * r;
        let next = self.spin.at(self.x + rest(&self.legs[0]) * h).0;
        // An eye that is let go gets faster on the way.
        0.1 * r / ((r - next) / h).max((2.0 / r).sqrt())
    }

    /// Falls for so long, but never beyond [`Spin::end`], and says whether it is there.
    /// Below it `fall` jumps over the middle, and the eye is thrown out faster than
    /// light: the pictures from there are blue shards.
    pub fn sink(&mut self, mut long: f64) -> bool {
        let end = self.spin.end();
        loop {
            let r = self.at().0;
            if r <= end {
                return true;
            }
            if long <= 0.0 {
                return false;
            }
            let part = (10.0 * (1.0 - end / r) + 1e-3).min(1.0);
            let part = long.min(part * self.a_tenth());
            self.fall(part);
            long -= part;
        }
    }

    fn fall_step(&mut self, h: f64) {
        type All = (f64, DVec3, [Four; 4]);
        let slope = |s: &All| -> All {
            let u = s.2[0];
            (u[0], rest(&u), s.2.map(|v| self.spin.carried(s.1, &u, &v)))
        };
        let go = |s: &All, d: &All, h: f64| -> All {
            (
                s.0 + h * d.0,
                s.1 + d.1 * h,
                std::array::from_fn(|k| add(&s.2[k], &d.2[k], h)),
            )
        };
        let s = (self.time, self.x, self.legs);
        let a = slope(&s);
        let b = slope(&go(&s, &a, 0.5 * h));
        let c = slope(&go(&s, &b, 0.5 * h));
        let d = slope(&go(&s, &c, h));
        let mut to = s;
        for (part, by) in [(&a, 1.0), (&b, 2.0), (&c, 2.0), (&d, 1.0)] {
            to = go(&to, part, by * h / 6.0);
        }
        (self.time, self.x, self.legs) = to;
    }

    /// Takes out what rounding does to the four directions.
    fn straighten(&mut self) {
        for k in 0..4 {
            let mut v = self.legs[k];
            for j in 0..k {
                let sign = if j == 0 { -1.0 } else { 1.0 };
                let by = -sign * self.spin.dot(self.x, &v, &self.legs[j]);
                v = add(&v, &self.legs[j], by);
            }
            let size = self.spin.dot(self.x, &v, &v).abs().sqrt();
            self.legs[k] = v.map(|c| c / size);
        }
    }

    /// Energy and angular momentum about the axis of the eye, over its mass.
    pub fn energy(&self) -> (f64, f64) {
        let p = self.spin.lower(self.x, &self.legs[0]);
        (-p[0], self.x.x * p[2] - self.x.y * p[1])
    }

    /// Its own way as `matter.rs` counts it: 1/r and the direction from the hole
    /// (by Boyer and Lindquist's azimuth), how fast both change, and its energy.
    pub fn falling(&self) -> (f64, f64, DVec3, DVec3, f64) {
        let (r, n) = self.at();
        let a = self.spin.a;
        let p = self.spin.lower(self.x, &self.legs[0]);
        let (e, p) = (-p[0], rest(&p));
        let across = p * r + p.cross(DVec3::Z) * a;
        let across = across - n * n.dot(across);
        let l = n.x * across.y - n.y * across.x;
        let delta = r * r - 2.0 * r + a * a;
        let out = delta * p.dot(n) - 2.0 * r * e + a * l;
        let turn = glam::DQuat::from_rotation_z(-self.spin.tortoise(r).1);
        (1.0 / r, -out / (r * r), turn * n, turn * across, e)
    }

    pub fn rows(&self) -> Rows {
        let (r, n) = self.at();
        let a = self.spin.a;
        let delta = r * r - 2.0 * r + a * a;
        // Light from a direction d goes the other way.
        let [own, right, up, ahead] = self.legs;
        let ways = [right, up, ahead].map(|v| v.map(|c| -c));
        let all = [ways[0], ways[1], ways[2], own].map(|v| {
            let p = self.spin.lower(self.x, &v);
            let (e, p) = (-p[0], rest(&p));
            let across = p * r + p.cross(DVec3::Z) * a;
            let across = across - n * n.dot(across);
            let l = n.x * across.y - n.y * across.x;
            // How r changes by the clock s, forwards.
            let out = delta * p.dot(n) - 2.0 * r * e + a * l;
            (e, out / (r * r), -across)
        });
        Rows {
            n,
            u: 1.0 / r,
            energy: all.map(|v| v.0),
            inward: all.map(|v| v.1),
            across: std::array::from_fn(|i| all.map(|v| v.2[i])),
        }
    }
}
