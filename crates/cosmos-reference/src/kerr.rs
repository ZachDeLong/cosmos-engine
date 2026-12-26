//! Light and matter about a black hole that spins, slowly and carefully: what
//! the picture of `--black-hole` is measured against (docs/BLACK-HOLE.md).
//!
//! It shares nothing with the shader. The shader follows light by the separated
//! equations, in the radius and a direction. Here light and matter follow
//! Hamilton's equations in the metric itself, in the Cartesian coordinates of
//! Kerr and Schild, with steps whose error is measured and kept below a bound
//! (Bulirsch and Stoer). What stays the same along the way (energy, angular
//! momentum about the axis, Carter's constant and the length of the momentum) is
//! not used, only watched.
//!
//! Lengths and times are in units of the hole's mass, GM/c² and GM/c³. The hole
//! spins about z, anticlockwise seen from +z, with `a` from 0 to 1. The metric is
//! (-, +, +, +).

pub type V3 = [f64; 3];
pub type V4 = [f64; 4];
/// Place (t, x, y, z) and covariant momentum.
pub type State = [f64; 8];

fn dot3(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The hole's spin over its mass, and all that follows from it alone.
#[derive(Clone, Copy, Debug)]
pub struct Kerr {
    pub a: f64,
}

/// What the metric is made of at a place: the null direction `l` of Kerr and
/// Schild, how strong the field is, and how both change from place to place.
struct Field {
    f: f64,
    l: V3,
    df: V3,
    dl: [V3; 3],
}

/// What stays the same along a way: length of the momentum squared, energy,
/// angular momentum about the axis, and Carter's constant Q.
#[derive(Clone, Copy, Debug)]
pub struct Constants {
    pub length: f64,
    pub energy: f64,
    pub about_axis: f64,
    pub carter: f64,
}

impl Kerr {
    /// The horizon, and the one inside it.
    pub fn horizon(&self) -> f64 {
        1.0 + (1.0 - self.a * self.a).sqrt()
    }

    pub fn inner_horizon(&self) -> f64 {
        1.0 - (1.0 - self.a * self.a).sqrt()
    }

    /// Radius in Boyer and Lindquist's sense, which is also Kerr and Schild's.
    pub fn radius(&self, x: V3) -> f64 {
        let a2 = self.a * self.a;
        let b = dot3(x, x) - a2;
        // The same root in the form that loses nothing when b is negative.
        let s = (b * b + 4.0 * a2 * x[2] * x[2]).sqrt();
        let r2 = if b >= 0.0 {
            0.5 * (b + s)
        } else {
            2.0 * a2 * x[2] * x[2] / (s - b)
        };
        r2.sqrt()
    }

    fn field(&self, x: V3) -> Field {
        let a = self.a;
        let a2 = a * a;
        let r = self.radius(x);
        let r2 = r * r;
        let ra = r2 + a2;
        // From (x² + y²) / (r² + a²) + z² / r² = 1.
        let own = r * (x[0] * x[0] + x[1] * x[1]) / (ra * ra) + x[2] * x[2] / (r2 * r);
        let dr = [x[0] / ra / own, x[1] / ra / own, x[2] / r2 / own];
        let below = r2 * r2 + a2 * x[2] * x[2];
        let f = 2.0 * r2 * r / below;
        // d f / d r at fixed z, and d f / d z at fixed r.
        let fr = (6.0 * r2 * below - 8.0 * r2 * r2 * r2) / (below * below);
        let fz = -4.0 * r2 * r * a2 * x[2] / (below * below);
        let df = [fr * dr[0], fr * dr[1], fr * dr[2] + fz];
        let l = [
            (r * x[0] + a * x[1]) / ra,
            (r * x[1] - a * x[0]) / ra,
            x[2] / r,
        ];
        let mut dl = [[0.0; 3]; 3];
        for k in 0..3 {
            let down = 2.0 * r * dr[k] / ra;
            // dl[k][i] = d l_i / d x_k.
            dl[k][0] = dr[k] * x[0] / ra - l[0] * down;
            dl[k][1] = dr[k] * x[1] / ra - l[1] * down;
            dl[k][2] = -x[2] * dr[k] / r2;
        }
        dl[0][0] += r / ra;
        dl[1][0] += a / ra;
        dl[1][1] += r / ra;
        dl[0][1] -= a / ra;
        dl[2][2] += 1.0 / r;
        Field { f, l, df, dl }
    }

    /// The metric with both indices down.
    pub fn metric(&self, x: V3) -> [V4; 4] {
        let k = self.field(x);
        let l = [1.0, k.l[0], k.l[1], k.l[2]];
        let mut g = [[0.0; 4]; 4];
        for (i, row) in g.iter_mut().enumerate() {
            for (j, g) in row.iter_mut().enumerate() {
                let flat = f64::from(i == j) * if i == 0 { -1.0 } else { 1.0 };
                *g = flat + k.f * l[i] * l[j];
            }
        }
        g
    }

    /// Momentum with its index up.
    pub fn raise(&self, x: V3, p: V4) -> V4 {
        let k = self.field(x);
        let along = -p[0] + dot3(k.l, [p[1], p[2], p[3]]);
        [
            -p[0] + k.f * along,
            p[1] - k.f * along * k.l[0],
            p[2] - k.f * along * k.l[1],
            p[3] - k.f * along * k.l[2],
        ]
    }

    /// Hamilton's equations for half the square of the momentum.
    fn slope(&self, s: &State) -> State {
        let k = self.field([s[1], s[2], s[3]]);
        let p = [s[5], s[6], s[7]];
        let along = -s[4] + dot3(k.l, p);
        let mut d = [0.0; 8];
        d[0] = -s[4] + k.f * along;
        for i in 0..3 {
            d[1 + i] = p[i] - k.f * along * k.l[i];
            d[5 + i] = 0.5 * k.df[i] * along * along + k.f * along * dot3(k.dl[i], p);
        }
        d
    }

    pub fn constants(&self, s: &State) -> Constants {
        let x = [s[1], s[2], s[3]];
        let p = [s[4], s[5], s[6], s[7]];
        let up = self.raise(x, p);
        let length = (0..4).map(|i| p[i] * up[i]).sum::<f64>();
        let r = self.radius(x);
        let cos = x[2] / r;
        let sin2 = (1.0 - cos * cos).max(1e-300);
        let l = x[0] * p[2] - x[1] * p[1];
        // d x / d theta at fixed r: along the cylinder radius, and down z.
        let rho = (x[0] * x[0] + x[1] * x[1]).sqrt().max(1e-300);
        let sin = sin2.sqrt();
        let wide = (r * r + self.a * self.a).sqrt();
        let p_theta = wide * cos * (x[0] * p[1] + x[1] * p[2]) / rho - r * sin * p[3];
        let e = -p[0];
        let a2 = self.a * self.a;
        let carter = p_theta * p_theta + cos * cos * (l * l / sin2 - a2 * (e * e + length));
        Constants {
            length,
            energy: e,
            about_axis: l,
            carter,
        }
    }

    /// Modified midpoint rule over `h` with `n` parts (Gragg).
    fn midpoint(&self, s: &State, first: &State, h: f64, n: usize) -> State {
        let part = h / n as f64;
        let mut before = *s;
        let mut now: State = std::array::from_fn(|i| s[i] + part * first[i]);
        for _ in 1..n {
            let d = self.slope(&now);
            let next = std::array::from_fn(|i| before[i] + 2.0 * part * d[i]);
            before = now;
            now = next;
        }
        let d = self.slope(&now);
        std::array::from_fn(|i| 0.5 * (now[i] + before[i] + part * d[i]))
    }

    /// One step of `h`, and its error over what is allowed.
    fn try_step(&self, s: &State, h: f64, allowed: f64) -> (State, f64) {
        const PARTS: [usize; 8] = [2, 4, 6, 8, 10, 12, 14, 16];
        let first = self.slope(s);
        let mut rows: Vec<State> = vec![];
        let mut error = f64::MAX;
        for (k, n) in PARTS.iter().enumerate() {
            let mut row = vec![self.midpoint(s, &first, h, *n)];
            for j in 1..=k {
                let q = (*n as f64 / PARTS[k - j] as f64).powi(2) - 1.0;
                let (a, b): (State, State) = (row[j - 1], rows[j - 1]);
                row.push(std::array::from_fn(|i| a[i] + (a[i] - b[i]) / q));
            }
            if k > 1 {
                let (a, b) = (row[k], row[k - 1]);
                error = 0.0;
                for part in [1..4, 5..8] {
                    let size = part.clone().map(|i| a[i] * a[i]).sum::<f64>().sqrt();
                    let off = part.map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
                    error = f64::max(error, off / size.max(1e-3) / allowed);
                }
                if !error.is_finite() {
                    return (a, f64::MAX);
                }
            }
            rows = row;
            if error < 1.0 {
                break;
            }
        }
        (*rows.last().expect("a row"), error)
    }

    /// Follows light or matter from `s` until `stop` says so, which is asked
    /// before and after each step. If it returns a number for both, and the two
    /// have different signs, the step is shortened until that number is 0.
    pub fn follow(
        &self,
        mut s: State,
        mut h: f64,
        allowed: f64,
        mut stop: impl FnMut(&State) -> Stop,
    ) -> (State, Ended) {
        let mut before = stop(&s);
        for _ in 0..200_000 {
            // No step may jump over the hole.
            let r = self.radius([s[1], s[2], s[3]]);
            let speed = {
                let d = self.slope(&s);
                dot3([d[1], d[2], d[3]], [d[1], d[2], d[3]]).sqrt()
            };
            let most = 0.35 * r / speed.max(1e-300);
            let step = h.abs().min(most) * h.signum();
            let (next, error) = self.try_step(&s, step, allowed);
            if error >= 1.0 {
                h = 0.5 * step;
                if h.abs() < 1e-14 {
                    return (s, Ended::Stuck);
                }
                continue;
            }
            let after = stop(&next);
            if let (Stop::At(a), Stop::At(b)) = (&before, &after)
                && a.signum() != b.signum()
                && *a != 0.0
            {
                // Bisection and the straight line by turns, on the step's length.
                let (mut low, mut high, mut fa, mut fb) = (0.0, step, *a, *b);
                let mut at = next;
                for k in 0..80 {
                    let part = if k % 3 == 2 {
                        0.5 * (low + high)
                    } else {
                        low + (high - low) * fa / (fa - fb)
                    };
                    at = self.try_step(&s, part, allowed).0;
                    let Stop::At(f) = stop(&at) else { break };
                    if f == 0.0 || (high - low).abs() < 1e-15 * step.abs() {
                        break;
                    }
                    if f.signum() == fa.signum() {
                        (low, fa) = (part, f);
                    } else {
                        (high, fb) = (part, f);
                    }
                    if f.abs() < 1e-14 {
                        break;
                    }
                }
                return (at, Ended::Crossed);
            }
            s = next;
            if let Stop::Now = after {
                return (s, Ended::Asked);
            }
            before = after;
            h = step * if error < 0.01 { 1.8 } else { 1.15 };
        }
        (s, Ended::Stuck)
    }

    /// Goes on by exactly `long`, for matter by its own clock if its momentum is
    /// that of a unit of mass.
    pub fn advance(&self, mut s: State, mut long: f64, allowed: f64) -> State {
        let mut h = 0.01f64;
        while long > 0.0 {
            let step = h.min(long);
            let (next, error) = self.try_step(&s, step, allowed);
            if error >= 1.0 {
                h = 0.5 * step;
                assert!(h > 1e-14, "stuck");
                continue;
            }
            s = next;
            long -= step;
            h = step * if error < 0.01 { 1.8 } else { 1.15 };
        }
        s
    }

    // ------------------------------------------------------------ an eye

    /// From momentum in Boyer and Lindquist's coordinates (t, r, theta, phi) at
    /// r, theta and Kerr and Schild's azimuth, to place and momentum here.
    pub fn from_boyer_lindquist(&self, r: f64, theta: f64, azimuth: f64, p: V4) -> State {
        let a = self.a;
        let (st, ct) = theta.sin_cos();
        let (sp, cp) = azimuth.sin_cos();
        let x = [st * (r * cp - a * sp), st * (r * sp + a * cp), r * ct];
        let delta = r * r - 2.0 * r + a * a;
        // t' = t + int 2r/delta dr, azimuth = phi + int a/delta dr.
        let pr = p[1] - (2.0 * r * p[0] + a * p[3]) / delta;
        // Columns of d(x, y, z) / d(r, theta, azimuth), then solve for p.
        let m = [
            [st * cp, st * sp, ct],
            [ct * (r * cp - a * sp), ct * (r * sp + a * cp), -r * st],
            [-x[1], x[0], 0.0],
        ];
        let cart = solve(m, [pr, p[2], p[3]]);
        [0.0, x[0], x[1], x[2], p[0], cart[0], cart[1], cart[2]]
    }

    /// Boyer and Lindquist's metric functions at r, theta: sigma, delta, A, and
    /// how fast space turns there.
    fn functions(&self, r: f64, theta: f64) -> (f64, f64, f64, f64) {
        let a2 = self.a * self.a;
        let (st, ct) = theta.sin_cos();
        let sigma = r * r + a2 * ct * ct;
        let delta = r * r - 2.0 * r + a2;
        let big = (r * r + a2).powi(2) - a2 * delta * st * st;
        (sigma, delta, big, 2.0 * self.a * r / big)
    }

    /// Light that reaches an eye at (r, theta) that has no angular momentum
    /// (Bardeen's), from the direction `d` in its own frame: outwards, along
    /// theta, along phi; a unit vector towards where it looks. The eye may move
    /// with `speed` in that frame, and then `d` is what it sees itself. Its
    /// frequency there is 1. Follow it with a negative step to see where it came
    /// from.
    pub fn seen(&self, r: f64, theta: f64, azimuth: f64, d: V3, speed: V3) -> State {
        // Aberration: the light's momentum, from the moving frame to the other.
        let v2 = dot3(speed, speed);
        let gamma = 1.0 / (1.0 - v2).sqrt();
        let k = [-d[0], -d[1], -d[2]];
        let kv = dot3(k, speed);
        let e = gamma * (1.0 + kv);
        let share = if v2 > 0.0 {
            (gamma - 1.0) * kv / v2 + gamma
        } else {
            0.0
        };
        let k: V3 = std::array::from_fn(|i| k[i] + share * speed[i]);
        let (sigma, delta, big, omega) = self.functions(r, theta);
        let st = theta.sin();
        let lapse = (sigma * delta / big).sqrt();
        let around = (big / sigma).sqrt() * st;
        // Covariant: p_t = -(lapse E + omega p_phi), and so on.
        let p_phi = k[2] * around;
        let p = [
            -(lapse * e + omega * p_phi),
            k[0] * (sigma / delta).sqrt(),
            k[1] * sigma.sqrt(),
            p_phi,
        ];
        self.from_boyer_lindquist(r, theta, azimuth, p)
    }

    /// How fast something on a circle in the equator's plane goes for the eye
    /// without angular momentum, over the speed of light. `way`: 1 with the
    /// hole's spin, -1 against it.
    pub fn circle_speed(&self, r: f64, way: f64) -> f64 {
        let (sigma, delta, big, omega) = self.functions(r, std::f64::consts::FRAC_PI_2);
        let own = way / (r.powf(1.5) + way * self.a);
        (own - omega) * big / sigma / delta.sqrt()
    }

    /// The same for something that stands still for someone far away.
    pub fn standing_speed(&self, r: f64) -> f64 {
        let (sigma, delta, big, omega) = self.functions(r, std::f64::consts::FRAC_PI_2);
        -omega * big / sigma / delta.sqrt()
    }

    // ------------------------------------------------------------ circles

    /// Metric at the equator in t and phi: g_tt, g_t phi, g_phi phi.
    fn plane(&self, r: f64) -> V3 {
        let a = self.a;
        [
            -(1.0 - 2.0 / r),
            -2.0 * a / r,
            r * r + a * a + 2.0 * a * a / r,
        ]
    }

    /// Of matter on a circle, from the metric alone: its turning rate, energy and
    /// angular momentum, each over its mass, and u^t. Not a number where no
    /// circle is possible.
    pub fn circle(&self, r: f64, way: f64) -> (f64, f64, f64, f64) {
        let [tt, tp, pp] = self.plane(r);
        // d/dr of the three: omega solves g_tt' + 2 omega g_tp' + omega² g_pp' = 0.
        let a = self.a;
        let d = [
            -2.0 / (r * r),
            2.0 * a / (r * r),
            2.0 * r - 2.0 * a * a / (r * r),
        ];
        let root = (d[1] * d[1] - d[0] * d[2]).sqrt();
        let omega = (-d[1] + way * root) / d[2];
        let ut = 1.0 / (-(tt + 2.0 * omega * tp + omega * omega * pp)).sqrt();
        (omega, -ut * (tt + omega * tp), ut * (tp + omega * pp), ut)
    }

    /// The last stable circle: where the energy of circles is least.
    pub fn last_stable(&self, way: f64) -> f64 {
        // From where d E / d r is 0, by bisection on a difference that is exact
        // to the fourth order.
        let light = self.light_circle(way);
        let slope = |r: f64| {
            let h = 1e-3 * (r - light).min(1.0);
            let e = |r: f64| self.circle(r, way).1;
            (8.0 * (e(r + h) - e(r - h)) - e(r + 2.0 * h) + e(r - 2.0 * h)) / (12.0 * h)
        };
        let (mut low, mut high) = (light + 1e-3 * (light - 0.9), 12.0);
        for _ in 0..200 {
            let r = 0.5 * (low + high);
            if slope(r) < 0.0 {
                low = r;
            } else {
                high = r;
            }
        }
        0.5 * (low + high)
    }

    /// Where light circles in the equator's plane: where matter on a circle
    /// would need to go at the speed of light.
    pub fn light_circle(&self, way: f64) -> f64 {
        let (mut low, mut high) = (self.horizon(), 4.5);
        for _ in 0..200 {
            let r = 0.5 * (low + high);
            let [tt, tp, pp] = self.plane(r);
            let omega = way / (r.powf(1.5) + way * self.a);
            if -(tt + 2.0 * omega * tp + omega * omega * pp) > 0.0 {
                high = r;
            } else {
                low = r;
            }
        }
        0.5 * (low + high)
    }

    /// Energy of light where it meets gas that circles at the equator, over what
    /// it has at the eye (1). `s` is where they meet.
    pub fn energy_for_gas(&self, s: &State) -> f64 {
        let r = self.radius([s[1], s[2], s[3]]);
        let (omega, _, _, ut) = self.circle(r, 1.0);
        let l = s[1] * s[6] - s[2] * s[5];
        ut * (-s[4] - omega * l)
    }

    // ------------------------------------------------------------ a thin disc

    /// Light that a thin disc sends out from each piece of each of its two faces,
    /// for matter that falls in at a rate of 1, from the integral of Page and
    /// Thorne 1974 (their equation 12), at each of `radii`, which rise.
    pub fn disc_flux(&self, radii: &[f64]) -> Vec<f64> {
        let inner = self.last_stable(1.0);
        let slope = |r: f64, which: fn(&(f64, f64, f64, f64)) -> f64| {
            let h = 1e-4 * r;
            let at = |r: f64| which(&self.circle(r, 1.0));
            (8.0 * (at(r + h) - at(r - h)) - at(r + 2.0 * h) + at(r - 2.0 * h)) / (12.0 * h)
        };
        let part = |r: f64| {
            let (omega, e, l, _) = self.circle(r, 1.0);
            (e - omega * l) * slope(r, |c| c.2)
        };
        let (mut sum, mut from) = (0.0, inner);
        let mut out = vec![];
        for &r in radii {
            // Gauss's rule with five places, on pieces.
            let n = (((r - from) / from / 0.002).ceil() as usize).max(4);
            let h = (r - from) / n as f64;
            for k in 0..n {
                let middle = from + (k as f64 + 0.5) * h;
                sum += gauss(&part, middle, 0.5 * h);
            }
            from = r;
            let (omega, e, l, _) = self.circle(r, 1.0);
            let lost = e - omega * l;
            let turn = slope(r, |c| c.0);
            out.push(-turn / (lost * lost) * sum / (4.0 * std::f64::consts::PI * r));
        }
        out
    }

    // ------------------------------------------------------------ the shadow

    /// Angular momentum about the axis and Carter's constant, over the energy, of
    /// light that stays at the radius `r` (Bardeen 1973, as Perlick and Tsupko
    /// 2022 give it, their equations 56 to 58).
    pub fn held_light(&self, r: f64) -> (f64, f64) {
        let a = self.a;
        let xi = -(r * r * (r - 3.0) + a * a * (r + 1.0)) / (a * (r - 1.0));
        let eta = r * r * r * (4.0 * a * a - r * (r - 3.0).powi(2)) / (a * a * (r - 1.0).powi(2));
        (xi, eta)
    }

    /// The edge of the shadow as someone far away sees it at the angle `theta`
    /// from the axis, in the hole's mass: across (positive on the side that moves
    /// away) and up. Bardeen's formula. For a hole that spins.
    pub fn shadow_edge(&self, theta: f64, n: usize) -> Vec<(f64, f64)> {
        let (st, ct) = theta.sin_cos();
        let up2 = |r: f64| {
            let (xi, eta) = self.held_light(r);
            let cot = ct / st;
            eta + self.a * self.a * ct * ct - xi * xi * cot * cot
        };
        let (near, far) = (self.light_circle(1.0), self.light_circle(-1.0));
        // Between the two circles of light; from an eye above the plane only a
        // part of them is seen.
        let mut middle = near;
        for k in 0..=20_000 {
            let r = near + (far - near) * k as f64 / 20_000.0;
            if up2(r) > up2(middle) {
                middle = r;
            }
        }
        let end = |mut out: f64, mut within: f64| {
            if up2(out) >= 0.0 {
                return out;
            }
            for _ in 0..100 {
                let r = 0.5 * (out + within);
                if up2(r) < 0.0 {
                    out = r;
                } else {
                    within = r;
                }
            }
            within
        };
        let (from, to) = (end(near, middle), end(far, middle));
        let mut all = vec![];
        for half in [1.0, -1.0] {
            for k in 0..n {
                let x = (k as f64 + 0.5) / n as f64;
                // Close together at both ends, where it turns.
                let c = 0.5 - 0.5 * (std::f64::consts::PI * x).cos();
                let c = if half > 0.0 { c } else { 1.0 - c };
                let r = from + (to - from) * c;
                let (xi, _) = self.held_light(r);
                all.push((-xi / st, half * up2(r).max(0.0).sqrt()));
            }
        }
        all
    }
}

/// What [`Kerr::follow`] is told about a place.
pub enum Stop {
    /// Go on.
    No,
    /// Here is enough.
    Now,
    /// Stop where this number is 0.
    At(f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Asked,
    Crossed,
    Stuck,
}

fn gauss(f: &impl Fn(f64) -> f64, middle: f64, half: f64) -> f64 {
    const X: V3 = [0.0, 0.538_469_310_105_683, 0.906_179_845_938_664];
    const W: V3 = [
        0.568_888_888_888_888_9,
        0.478_628_670_499_366_5,
        0.236_926_885_056_189_1,
    ];
    let two = |k: usize| f(middle + half * X[k]) + f(middle - half * X[k]);
    half * (W[0] * f(middle) + W[1] * two(1) + W[2] * two(2))
}

/// Three equations with three unknowns, by Cramer's rule.
fn solve(m: [V3; 3], b: V3) -> V3 {
    let cross = |a: V3, b: V3| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let (u, v, w) = (cross(m[1], m[2]), cross(m[2], m[0]), cross(m[0], m[1]));
    let det = dot3(m[0], u);
    std::array::from_fn(|i| (b[0] * u[i] + b[1] * v[i] + b[2] * w[i]) / det)
}

/// Where a ray came from.
#[derive(Clone, Copy, Debug)]
pub enum Origin {
    /// So many times through the equator's plane before, then the disc: radius,
    /// azimuth (Boyer and Lindquist's), how long ago, its energy for the gas, and
    /// the cosine of its angle to the disc's axis for the gas.
    Disc {
        order: u32,
        r: f64,
        azimuth: f64,
        ago: f64,
        energy: f64,
        slant: f64,
    },
    /// A direction, a unit vector.
    Sky(V3),
    Hole,
}

impl Kerr {
    /// Between Boyer and Lindquist's azimuth and time and Kerr and Schild's:
    /// what has to be taken off the latter at this radius.
    pub fn twist(&self, r: f64) -> (f64, f64) {
        let (p, m) = (self.horizon(), self.inner_horizon());
        let wide = p - m;
        // int a / delta dr and int 2 r / delta dr.
        if wide < 1e-12 {
            return (
                -self.a / (r - 1.0),
                2.0 * ((r - 1.0).ln() - 1.0 / (r - 1.0)),
            );
        }
        let (lp, lm) = ((r - p).abs().ln(), (r - m).abs().ln());
        (self.a / wide * (lp - lm), 2.0 * (p * lp - m * lm) / wide)
    }

    /// Follows a ray that the eye sees back to where it came from. The disc lies
    /// in the equator's plane between two radii and nothing shines through it.
    /// Also how much what should stay the same has changed on the way.
    pub fn trace(&self, start: State, disc: Option<(f64, f64)>, allowed: f64) -> (Origin, f64) {
        let first = self.constants(&start);
        let home = self.radius([start[1], start[2], start[3]]);
        // Boyer and Lindquist's time at the eye, if Kerr and Schild's is 0.
        let now = -self.twist(home).1;
        let near = self.horizon() + 1e-4;
        let mut s = start;
        let mut order = 0;
        let mut most = 0f64;
        loop {
            let (end, how) = self.follow(s, -0.05, allowed, |s| {
                let r = self.radius([s[1], s[2], s[3]]);
                if r < near && start[4] < 0.0 && r > self.inner_horizon() {
                    // Rays that come up from the horizon go round and round it.
                    let inward = {
                        let d = self.slope(s);
                        let k = self.field([s[1], s[2], s[3]]);
                        dot3([d[1], d[2], d[3]], k.l) > 0.0
                    };
                    if inward && home > near {
                        return Stop::Now;
                    }
                }
                // Inside the horizon, light from below only comes up to it in time
                // without end.
                let below = home < self.horizon() && r < self.horizon() && s[0] < start[0] - 60.0;
                if r > 1e7 || below {
                    return Stop::Now;
                }
                // Not at the place where it has just crossed.
                if s[3].abs() < 1e-12 * r {
                    Stop::No
                } else {
                    Stop::At(s[3])
                }
            });
            let c = self.constants(&end);
            let size = first.carter.abs() + first.about_axis.powi(2) + first.energy.powi(2);
            most = most
                .max((c.carter - first.carter).abs() / size)
                .max((c.about_axis - first.about_axis).abs() / size.sqrt())
                .max(c.length.abs() / size);
            let r = self.radius([end[1], end[2], end[3]]);
            match how {
                Ended::Crossed => {
                    if let Some((inner, outer)) = disc
                        && r > inner
                        && r < outer
                    {
                        let (turn, time) = self.twist(r);
                        let azimuth = (end[2] * r - self.a * end[1])
                            .atan2(end[1] * r + self.a * end[2])
                            - turn;
                        let energy = self.energy_for_gas(&end);
                        // p_theta over r is the momentum along the axis for the gas.
                        let along = end[7].abs() / energy;
                        let ago = now - (end[0] - time);
                        return (
                            Origin::Disc {
                                order,
                                r,
                                azimuth,
                                ago,
                                energy,
                                slant: along,
                            },
                            most,
                        );
                    }
                    order += 1;
                    // A bit further, past the plane.
                    let (next, _) = self.try_step(&end, -1e-6 * r, allowed);
                    s = next;
                    if order > 60 {
                        return (Origin::Hole, most);
                    }
                }
                Ended::Asked if r > 1e6 => {
                    // Backwards in time it goes out along minus its momentum.
                    let p = [-end[5], -end[6], -end[7]];
                    let size = dot3(p, p).sqrt();
                    return (Origin::Sky(p.map(|x| x / size)), most);
                }
                _ => return (Origin::Hole, most),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The slopes in `field` against differences, and that `l` is null.
    #[test]
    fn hamiltons_equations_are_those_of_the_metric() {
        for a in [0.0, 0.6, 0.998] {
            let k = Kerr { a };
            for x in [[3.0, -2.0, 1.5], [0.3, 0.2, -4.0], [-1.6, 0.9, 0.01]] {
                let f = k.field(x);
                assert!((dot3(f.l, f.l) - 1.0).abs() < 1e-13);
                for i in 0..3 {
                    let h = 1e-5;
                    let at = |by: f64| {
                        let mut y = x;
                        y[i] += by;
                        k.field(y)
                    };
                    let (p, m) = (at(h), at(-h));
                    assert!(((p.f - m.f) / (2.0 * h) - f.df[i]).abs() < 1e-8);
                    for j in 0..3 {
                        let d = (p.l[j] - m.l[j]) / (2.0 * h);
                        assert!((d - f.dl[i][j]).abs() < 1e-8, "{a} {x:?} {i} {j}");
                    }
                }
                // Raised and lowered again.
                let p = [-1.0, 0.3, -0.7, 0.2];
                let up = k.raise(x, p);
                let g = k.metric(x);
                for i in 0..4 {
                    let down = (0..4).map(|j| g[i][j] * up[j]).sum::<f64>();
                    assert!((down - p[i]).abs() < 1e-12);
                }
            }
        }
    }

    /// Bardeen, Press and Teukolsky 1972: closed formulas for both circles.
    #[test]
    fn circles_of_light_and_matter_have_their_known_radii() {
        for a in [0.0, 0.3, 0.6, 0.9, 0.998] {
            let k = Kerr { a };
            for way in [1.0, -1.0] {
                let light = 2.0 * (1.0 + (2.0 / 3.0 * f64::acos(-way * a)).cos());
                assert!((k.light_circle(way) - light).abs() < 1e-9, "{a} {way}");
                let z1 = 1.0 + (1.0 - a * a).cbrt() * ((1.0 + a).cbrt() + (1.0 - a).cbrt());
                let z2 = (3.0 * a * a + z1 * z1).sqrt();
                let last = 3.0 + z2 - way * ((3.0 - z1) * (3.0 + z1 + 2.0 * z2)).sqrt();
                assert!((k.last_stable(way) - last).abs() < 1e-5, "{a} {way}");
            }
        }
    }

    /// Light that an eye sees has no length, and its frequency there is 1.
    #[test]
    fn what_the_eye_sees_is_light() {
        for a in [0.0, 0.6, 0.998] {
            let k = Kerr { a };
            for (r, theta) in [(30.0, 1.3), (2.5, 0.4), (1.1 * k.horizon(), 1.5)] {
                for speed in [[0.0; 3], [0.1, -0.2, 0.6]] {
                    let d = [-0.6, 0.0, 0.8];
                    let s = k.seen(r, theta, 0.7, d, speed);
                    let c = k.constants(&s);
                    assert!(c.length.abs() < 1e-11, "{a} {r}: {}", c.length);
                    assert!((k.radius([s[1], s[2], s[3]]) - r).abs() < 1e-12);
                }
            }
        }
    }
}
