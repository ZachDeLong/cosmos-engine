//! Everything heavy in the solar system, on the processor in f64 (ADR-069): the
//! Sun, all planets, our Moon and whatever is thrown. Each pulls on each, meets
//! the others at its true size, and joins what it hits with its momentum kept.
//!
//! Places are measured from the Sun, as everywhere in the belt's code. The Sun is
//! a body like the others: it has a mass that can change, and something that falls
//! into it pushes it. As it stays in the middle, that push shows as the opposite
//! one on everything else.
//!
//! A stretch of time is taken with Störmer's rule and Bulirsch–Stoer extrapolation
//! to a fixed error level, as [`crate::moons`] does it for a ring's moons, with its
//! own step halved in a close pass. It uses only `+ - * /` and `sqrt`, so the same
//! start gives the same bits everywhere. Two things that circle each other just
//! outside of touching need some hundred parts a day, and what a run lets in can need
//! some thousand: it must not be too dense. After [`MOST_TRIES`] it is given up.

use crate::moons::Moon;
use cosmos_core::belt_run::{Body, MOST_BODIES};
use cosmos_core::{Vec3, detmath};

/// Largest change between the last two extrapolations of one part, relative to
/// the distance from the Sun and to the speed.
const TOLERANCE: f64 = 1e-12;
/// The first try covers at most this much of the shortest time scale.
const START: f64 = 0.4;
/// Substeps of the successive Störmer passes.
const PASSES: [u32; 8] = [2, 4, 6, 8, 10, 12, 14, 16];
/// Smallest part of a stretch that is tried.
const SMALLEST: f64 = 1.0 / (1u64 << 20) as f64;

/// Parts that are tried in one stretch. They are counted and not timed, so whether a run
/// ends there follows from the run alone.
pub const MOST_TRIES: u32 = 10_000;

/// One number for each thing.
type Row = [f64; MOST_BODIES];
/// x, y and z of each.
type Each = [Row; 3];
const ZERO: Each = [[0.0; MOST_BODIES]; 3];

/// Two things that touched, or one and the Sun.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Met {
    /// Time since the start of the stretch.
    pub at: f64,
    /// The one that is gone, and the one it went into (`None`: the Sun), as they were
    /// when they touched, measured from the Sun of that moment.
    pub lost: Body,
    pub kept: Option<Body>,
    /// Kilometres are not known here: in units of length and time.
    pub speed: f64,
    /// Where the Sun went by it, and how fast it goes from then on.
    pub push: Option<(Vec3, Vec3)>,
    /// Mass of the Sun before.
    pub sun: f64,
}

/// The Sun and all others at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct System {
    /// Mass and radius of what is in the middle.
    pub sun: f64,
    pub sun_radius: f64,
    pub list: Vec<Body>,
}

/// What a stretch came to.
#[derive(Clone, Debug, Default)]
pub struct Gone {
    /// What met on the way, in order.
    pub met: Vec<Met>,
    /// Parts that were tried.
    pub tries: u32,
    /// There were too many, and the stretch ends too early.
    pub stuck: bool,
}

/// A part of a stretch.
struct Part {
    /// Before it, in time and as a share of the stretch.
    from: f64,
    h: f64,
}

fn put(all: &mut Each, k: usize, v: Vec3) {
    (all[0][k], all[1][k], all[2][k]) = (v.x, v.y, v.z);
}

fn get(all: &Each, k: usize) -> Vec3 {
    Vec3::new(all[0][k], all[1][k], all[2][k])
}

impl System {
    pub fn new(sun: f64, sun_radius: f64, list: Vec<Body>) -> Self {
        assert!(list.len() <= MOST_BODIES);
        Self {
            sun,
            sun_radius,
            list,
        }
    }

    pub fn get(&self, id: u32) -> Option<&Body> {
        self.list.iter().find(|g| g.id == id)
    }

    /// Those that pull at asteroids, as the belt's kernel knows them.
    pub fn pulling(&self, least: f64, most: usize) -> Vec<Moon> {
        let mut heavy: Vec<&Body> = self.list.iter().filter(|g| g.gm >= least).collect();
        if heavy.len() > most {
            heavy.sort_by(|a, b| b.gm.total_cmp(&a.gm).then(a.id.cmp(&b.id)));
            heavy.truncate(most);
            heavy.sort_by_key(|g| g.id);
        }
        heavy.into_iter().map(crate::belt_run::moon).collect()
    }

    fn accelerations(&self, r: &Each, out: &mut Each) {
        let n = self.list.len();
        let [x, y, z] = r;
        // The Sun's own acceleration, which everything sees reversed.
        let mut sun = [0.0; 3];
        for i in 0..n {
            let d2 = x[i] * x[i] + y[i] * y[i] + z[i] * z[i];
            let g = 1.0 / (d2 * d2.sqrt());
            let gm = self.list[i].gm * g;
            sun[0] += x[i] * gm;
            sun[1] += y[i] * gm;
            sun[2] += z[i] * gm;
            let to = self.sun * g;
            out[0][i] = -(x[i] * to);
            out[1][i] = -(y[i] * to);
            out[2][i] = -(z[i] * to);
        }
        for i in 0..n {
            let (mut ax, mut ay, mut az) = (0.0, 0.0, 0.0);
            let gi = self.list[i].gm;
            for j in i + 1..n {
                let (dx, dy, dz) = (x[j] - x[i], y[j] - y[i], z[j] - z[i]);
                let d2 = dx * dx + dy * dy + dz * dz;
                let g = 1.0 / (d2 * d2.sqrt());
                let (a, b) = (self.list[j].gm * g, gi * g);
                ax += dx * a;
                ay += dy * a;
                az += dz * a;
                out[0][j] -= dx * b;
                out[1][j] -= dy * b;
                out[2][j] -= dz * b;
            }
            out[0][i] += ax - sun[0];
            out[1][i] += ay - sun[1];
            out[2][i] += az - sun[2];
        }
    }

    /// The part of a stretch `h` to try first: under half the shortest time scale.
    fn first_part(&self, h: f64) -> f64 {
        // The shortest time, squared.
        let mut shortest = f64::INFINITY;
        for (i, a) in self.list.iter().enumerate() {
            let cube = |d: Vec3| d.norm2() * d.norm();
            shortest = shortest.min(cube(a.r) / (self.sun + a.gm));
            for b in &self.list[i + 1..] {
                shortest = shortest.min(cube(a.r - b.r) / (a.gm + b.gm));
            }
        }
        let most = START * START * shortest;
        let mut part = 1.0;
        while part > SMALLEST && h * h * part * part > most {
            part *= 0.5;
        }
        part
    }

    /// The changes of place and speed over `h`, or `None` if the extrapolation has
    /// not settled and `force` is not set.
    fn attempt(&self, h: f64, force: bool) -> Option<[Each; 2]> {
        let n = self.list.len();
        let (mut r0, mut v0, mut a0) = (ZERO, ZERO, ZERO);
        let mut scale = [[0.0; MOST_BODIES]; 2];
        for (k, g) in self.list.iter().enumerate() {
            put(&mut r0, k, g.r);
            put(&mut v0, k, g.v);
            let d = g.r.norm();
            // One that was put down at rest has no speed to measure by.
            let round = ((self.sun + g.gm) / d).sqrt();
            scale[0][k] = (TOLERANCE * d).powi(2);
            scale[1][k] = (TOLERANCE * (g.v.norm() + round)).powi(2);
        }
        self.accelerations(&r0, &mut a0);
        // The last row of the extrapolation table, by column.
        let mut table = [[ZERO; 2]; PASSES.len()];
        for (k, &steps) in PASSES.iter().enumerate() {
            let s = h / steps as f64;
            let (mut moved, mut delta, mut at, mut a) = (ZERO, ZERO, ZERO, a0);
            for c in 0..3 {
                for i in 0..n {
                    delta[c][i] = (v0[c][i] + a0[c][i] * (0.5 * s)) * s;
                }
            }
            for step in 1..=steps {
                for c in 0..3 {
                    for i in 0..n {
                        moved[c][i] += delta[c][i];
                        at[c][i] = r0[c][i] + moved[c][i];
                    }
                }
                self.accelerations(&at, &mut a);
                if step < steps {
                    for c in 0..3 {
                        for i in 0..n {
                            delta[c][i] += a[c][i] * (s * s);
                        }
                    }
                }
            }
            for c in 0..3 {
                for i in 0..n {
                    delta[c][i] = delta[c][i] / s + a[c][i] * (0.5 * s) - v0[c][i];
                }
            }
            let mut row = [moved, delta];
            let mut settled = k > 1;
            for c in 0..k {
                let q = steps as f64 / PASSES[k - 1 - c] as f64;
                let w = 1.0 / (q * q - 1.0);
                let above = table[c];
                table[c] = row;
                let mut off = [[0.0; MOST_BODIES]; 2];
                for x in 0..2 {
                    for d in 0..3 {
                        for i in 0..n {
                            let by = (row[x][d][i] - above[x][d][i]) * w;
                            off[x][i] += by * by;
                            row[x][d][i] += by;
                        }
                    }
                }
                if c + 1 == k {
                    // A NaN must count as not settled.
                    settled &= (0..2).all(|x| (0..n).all(|i| off[x][i] <= scale[x][i]));
                }
            }
            if settled || (force && k + 1 == PASSES.len()) {
                return Some(row);
            }
            table[k] = row;
        }
        None
    }

    /// Go on for the time `time`. What met on the way, in order.
    pub fn go(&mut self, time: f64) -> Vec<Met> {
        self.go_on(time).met
    }

    /// The same, and whether it got there.
    pub fn go_on(&mut self, time: f64) -> Gone {
        let mut gone = Gone::default();
        if self.list.is_empty() || time <= 0.0 {
            return gone;
        }
        // Parts of the stretch, always a power of two, so these sums are exact.
        let (mut done, mut part) = (0.0f64, self.first_part(time));
        while done < 1.0 && !self.list.is_empty() {
            if gone.tries == MOST_TRIES {
                gone.stuck = true;
                break;
            }
            gone.tries += 1;
            let h = time * part;
            let Some(change) = self.attempt(h, part <= SMALLEST) else {
                part *= 0.5;
                continue;
            };
            let before = self.list.clone();
            for (i, g) in self.list.iter_mut().enumerate() {
                g.r += get(&change[0], i);
                g.v += get(&change[1], i);
            }
            let from = time * done;
            self.meet(before, &Part { from, h }, &mut gone.met);
            done += part;
            let next = self.first_part(time);
            while part < next && (done / (2.0 * part)).fract() == 0.0 {
                part *= 2.0;
            }
        }
        gone
    }

    /// Join those that touched during `part`, which took them from `before` to the
    /// present list, in the order in which they did. What is left goes on along the
    /// way of their common middle.
    fn meet(&mut self, mut before: Vec<Body>, part: &Part, met: &mut Vec<Met>) {
        let mut from = 0.0;
        while let Some((at, i, j)) = self.next_contact(&before, part.h, from) {
            from = at;
            let there = |k: usize| on_path(&before[k], &self.list[k], part.h, at);
            let (a, when) = (there(i), part.from + part.h * at);
            let Some(j) = j else {
                let sun = self.sun;
                let share = a.gm / (sun + a.gm);
                // Where the Sun is by the end of this part, and where it would have been
                // at the beginning had it gone that way.
                let (dr, dv) = (self.list[i].r * share, self.list[i].v * share);
                let begin = dr - dv * part.h;
                self.list.remove(i);
                before.remove(i);
                for (b, g) in before.iter_mut().zip(&mut self.list) {
                    (b.r, b.v) = (b.r - begin, b.v - dv);
                    (g.r, g.v) = (g.r - dr, g.v - dv);
                }
                self.sun += a.gm;
                self.sun_radius = joined(self.sun_radius, &a, self.sun);
                met.push(Met {
                    at: when,
                    lost: a,
                    kept: None,
                    speed: a.v.norm(),
                    push: Some((dr - dv * (part.h * (1.0 - at)), dv)),
                    sun,
                });
                continue;
            };
            let b = there(j);
            // The heavier survives; of two equals, the older.
            let b_wins = b.gm > a.gm || (b.gm == a.gm && b.id < a.id);
            let (keep, drop) = if b_wins { (j, i) } else { (i, j) };
            let (kept, lost) = if b_wins { (b, a) } else { (a, b) };
            met.push(Met {
                at: when,
                lost,
                kept: Some(kept),
                speed: (lost.v - kept.v).norm(),
                push: None,
                sun: self.sun,
            });
            before[keep] = merge(before[keep], &before[drop]);
            self.list[keep] = merge(self.list[keep], &self.list[drop]);
            self.list.remove(drop);
            before.remove(drop);
        }
    }

    /// The first contact at or after the share `from` of a part of length `h`: when,
    /// which, and with which other. `None` in its place is the Sun.
    fn next_contact(
        &self,
        before: &[Body],
        h: f64,
        from: f64,
    ) -> Option<(f64, usize, Option<usize>)> {
        let mut first: Option<(f64, usize, Option<usize>)> = None;
        let mut take = |at: Option<f64>, i, j| {
            if let Some(at) = at
                && first.is_none_or(|f| at < f.0)
            {
                first = Some((at, i, j));
            }
        };
        for (i, a) in self.list.iter().enumerate() {
            let ends = [(before[i].r, before[i].v), (a.r, a.v)];
            take(contact(ends, h, self.sun_radius + a.radius, from), i, None);
            for (j, b) in self.list.iter().enumerate().skip(i + 1) {
                let apart = |x: &Body, y: &Body| (y.r - x.r, y.v - x.v);
                let ends = [apart(&before[i], &before[j]), apart(a, b)];
                take(contact(ends, h, a.radius + b.radius, from), i, Some(j));
            }
        }
        first
    }

    /// Place and speed of the Sun from the common middle of all.
    pub fn sun_from_middle(&self) -> (Vec3, Vec3) {
        let mass: f64 = self.sun + self.list.iter().map(|g| g.gm).sum::<f64>();
        let sum = |f: fn(&Body) -> Vec3| {
            let all = self.list.iter().map(|g| f(g) * g.gm);
            all.fold(Vec3::ZERO, |a, b| a - b) / mass
        };
        (sum(|g| g.r), sum(|g| g.v))
    }

    /// Energy and angular momentum, measured from the common middle.
    pub fn sums(&self) -> (f64, Vec3) {
        let (r, v) = self.sun_from_middle();
        let (r, v) = (-r, -v);
        let mut energy = 0.5 * self.sun * v.norm2();
        let mut turn = r.cross(v) * self.sun;
        for (i, a) in self.list.iter().enumerate() {
            energy += 0.5 * a.gm * (a.v - v).norm2() - self.sun * a.gm / a.r.norm();
            turn += (a.r - r).cross(a.v - v) * a.gm;
            for b in &self.list[i + 1..] {
                energy -= a.gm * b.gm / (a.r - b.r).norm();
            }
        }
        (energy, turn)
    }
}

/// The radius of something of radius `a` and now of the mass `gm`, with `b` in it: both
/// keep their room, but a star has the size of its mass.
fn joined(a: f64, b: &Body, gm: f64) -> f64 {
    if gm >= SHINES {
        return star_radius(gm);
    }
    detmath::cbrt(a * a * a + b.radius * b.radius * b.radius)
}

/// `a` with the mass and momentum of `b`, in their common middle.
fn merge(a: Body, b: &Body) -> Body {
    let gm = a.gm + b.gm;
    let share = b.gm / gm;
    Body {
        gm,
        radius: joined(a.radius, b, gm),
        r: a.r + (b.r - a.r) * share,
        v: a.v + (b.v - a.v) * share,
        ..a
    }
}

/// From this mass on, in Suns, something burns hydrogen and shines.
pub const SHINES: f64 = 0.08;

/// Kilometres in the unit of length.
const KM: f64 = 1.0 / (crate::belt::AU * 149_597_870.7);

/// Radius of a star of `gm` Suns, by a rough rule for stars in the middle of their
/// lives.
pub fn star_radius(gm: f64) -> f64 {
    let power = if gm < 1.0 { 1.0 } else { 0.57 };
    695_700.0 * KM * detmath::exp(power * detmath::ln(gm))
}

/// `b` as it was at the share `s` of the last `h`, which took it there from `a`: on
/// the cubic through both ends.
fn on_path(a: &Body, b: &Body, h: f64, s: f64) -> Body {
    let t = 1.0 - s;
    let slope = (b.r - a.r) * (6.0 * s * t / h);
    Body {
        r: cubic([(a.r, a.v), (b.r, b.v)], h, s),
        v: slope + a.v * (t * (1.0 - 3.0 * s)) + b.v * (s * (3.0 * s - 2.0)),
        ..*b
    }
}

/// The place at the share `s` of a motion between two (place, speed).
fn cubic([a, b]: [(Vec3, Vec3); 2], h: f64, s: f64) -> Vec3 {
    let t = 1.0 - s;
    a.0 * (t * t * (1.0 + 2.0 * s)) + a.1 * (h * s * t * t) + b.0 * (s * s * (1.0 + 2.0 * t))
        - b.1 * (h * s * s * t)
}

/// When a motion over `h` first comes within `limit` of the origin, at or after the
/// share `from`, as a share of `h`.
fn contact(ends: [(Vec3, Vec3); 2], h: f64, limit: f64, from: f64) -> Option<f64> {
    let [a, b] = ends;
    // Without a root for the many that are far apart: (x + y)² ≤ 2 x² + 2 y².
    let fast = a.1.norm2().max(b.1.norm2());
    let reach2 = 2.0 * limit * limit + 4.5 * h * h * fast;
    if a.0.norm2().min(b.0.norm2()) > reach2 {
        return None;
    }
    const PARTS: u32 = 32;
    let share = |k: u32| k as f64 / PARTS as f64;
    let mut p = (from, cubic(ends, h, from));
    if p.1.norm() < limit {
        return Some(from);
    }
    for k in (1..=PARTS).filter(|&k| share(k) > from) {
        let q = (share(k), cubic(ends, h, share(k)));
        // Where the straight line between the two enters the ball.
        let d = q.1 - p.1;
        let (dd, pd) = (d.norm2(), p.1.dot(d));
        let root = pd * pd - dd * (p.1.norm2() - limit * limit);
        if root >= 0.0 && dd > 0.0 {
            let s = (-pd - root.sqrt()) / dd;
            if (0.0..=1.0).contains(&s) {
                return Some(p.0 + (q.0 - p.0) * s);
            }
        }
        p = q;
    }
    None
}
