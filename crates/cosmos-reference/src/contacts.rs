//! Splashed ice that hits the ring near a solid moon (docs/COLLISIONS.md,
//! section 3, ADR-048), in f64.
//!
//! **This rule is invented**, like that of [`crate::splash`]. At these speeds ice
//! shatters and partly turns to vapour. Here two particles that meet stay two
//! particles: they keep their common motion and fly apart in any direction with
//! a share of the speed they met with.
//!
//! The ring's particles stand for far more ice than there are of them, and have
//! no size. So whether two meet is a matter of chance (direct simulation Monte
//! Carlo, as for thin gases). The space around the moon is cut into cells. In
//! each short step the particles of a cell are paired at random, and a pair meets
//! as often as two of them would in a ring of the wanted optical depth. The part
//! of a cell that the moon fills does not count: it would thin the ring out just
//! where most of the spray starts.
//!
//! Two particles that nothing has touched never meet: what the ring does by
//! itself is left out here, as everywhere in the large ring. So without a splash
//! nothing changes.
//!
//! Here all particles near the moon take short steps for as long as it is in the
//! ring. The large ring's kernel does so in a zone that moves with the moon.

use crate::kepler::kepler_drift;
use crate::moons::Moon;
use crate::splash::{chances, leave};
use cosmos_core::Vec3;

/// The share of the speed that two particles met with that is left between them.
pub const KEEP: f64 = 0.3;
/// How thick the ring is taken to be, in radii of the moon's disc. Splashed ice
/// can only hit it inside this layer.
pub const LAYER: f64 = 0.04;
/// The width of a cell, in the same radii.
///
/// This is part of the rule. Splashed ice leaves the layer again within about its
/// thickness, so what happens there is no finer than the cells: with narrower
/// ones more of it hits the ring. They stay the same however many particles
/// there are. With less than one in a cell the average is still right.
pub const CELL: f64 = 0.05;
/// How often in a step the particles of a cell are paired. With only one round a
/// particle could hit no more than one other in a step.
pub const ROUNDS: u32 = 4;

/// What has happened to a particle.
pub const SPLASHED: u8 = 1;
/// Hit by a particle that had splashed or been knocked on itself.
pub const KNOCKED: u8 = 2;
/// Has splashed, and has hit another particle since.
pub const MET: u8 = 4;

/// Independent streams of [`chances`]: the order in a cell, what a pair does, and
/// where in the ring's thickness a particle belongs.
pub const ORDER: u32 = 0x5bd1_e995;
pub const PAIR: u32 = 0x1b87_3593;
pub const PLACE: u32 = 0xe654_6b64;
pub const ROUND: u32 = 0x9e37_79b1;
pub const HAND: u32 = 0x85eb_ca6b;
/// Into how many hands chance deals the particles of a cell, if an untouched one
/// has `each` of them. Only within a hand can they meet, and so much more likely.
/// On average that is the same, and small hands are quick to deal with, also
/// where ice piles up. A ring of 1 million has about one particle in a cell, and one
/// of 50 million 34 or, around the largest moon, 215.
pub fn hands(each: f64) -> u32 {
    (each / 1.5).round().clamp(1.0, 40.0) as u32
}
/// A cell at the moon's edge counts as free to this part at least.
const LEAST: f64 = 0.1;

#[derive(Clone, Copy, Debug)]
pub struct Rule {
    /// The ring's optical depth where nothing has touched it.
    pub depth: f64,
    pub keep: f64,
    pub layer: f64,
    pub cell: f64,
    pub rounds: u32,
    /// See [`hands`].
    pub hands: u32,
    /// Take a cell that the moon covers in part as if it were free, as the first
    /// trial did.
    pub whole: bool,
}

impl Rule {
    pub fn new(depth: f64) -> Self {
        Self {
            depth,
            keep: KEEP,
            layer: LAYER,
            cell: CELL,
            rounds: ROUNDS,
            hands: 1,
            whole: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Count {
    /// Contacts with the moon and between particles.
    pub splashes: u64,
    pub meetings: u64,
    /// Pairs that should have met more than once in a step.
    pub sure: u64,
    pub likeliest: f64,
    /// Energy that meetings took away, per particle mass, and the most that one
    /// added: rounding only.
    pub lost: f64,
    pub added: f64,
    pub failures: u64,
}

/// The particles that come near one moon, on their orbits about the planet.
#[derive(Clone, Debug)]
pub struct Near {
    pub moon: Moon,
    /// The radius of the moon's disc.
    pub radius: f64,
    pub gm_central: f64,
    pub number: Vec<u32>,
    pub r: Vec<Vec3>,
    pub v: Vec<Vec3>,
    pub touched: Vec<u8>,
    /// The share of the last step after which it has been flying as it does now.
    since: Vec<f64>,
    /// Particles per area in the untouched ring.
    pub per_area: f64,
    /// `None`: splashed ice passes through the ring.
    pub rule: Option<Rule>,
    /// Particles meet up to this far from the moon's centre, along each axis.
    pub half: f64,
    pub dt: f64,
    pub step: u32,
    /// All start on circles, and as long as nothing touches or pulls them they
    /// can be moved along these, which is much faster.
    pub circles: bool,
    pub threads: usize,
    pub count: Count,
}

/// When `d + e s` is inside the sphere of radius `rad` first, for s from 0 to 1.
fn enters(d: Vec3, e: Vec3, rad: f64) -> Option<f64> {
    let (a, b, c) = (e.norm2(), d.dot(e), d.norm2() - rad * rad);
    if c <= 0.0 {
        return Some(0.0);
    }
    let root = b * b - a * c;
    if b >= 0.0 || root <= 0.0 {
        return None;
    }
    let s = (-b - root.sqrt()) / a;
    (s <= 1.0).then_some(s)
}

/// The part of the last step, from `since` to 1, that a particle now at height
/// `z` with speed `vz` spent within `half` of the plane.
fn within(z: f64, vz: f64, since: f64, half: f64, dt: f64) -> (f64, f64) {
    let e = vz * dt;
    if e.abs() < 1e-12 * half {
        return match z.abs() < half {
            true => (since, 1.0),
            false => (1.0, 1.0),
        };
    }
    let at = |h: f64| 1.0 + (h - z) / e;
    let (a, b) = (at(half), at(-half));
    (a.min(b).max(since), a.max(b).min(1.0))
}

impl Near {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        moon: Moon,
        radius: f64,
        r: Vec<Vec3>,
        v: Vec<Vec3>,
        per_area: f64,
        rule: Option<Rule>,
        half: f64,
        dt: f64,
    ) -> Self {
        let n = r.len();
        Self {
            moon,
            radius,
            gm_central: 1.0,
            number: (0..n as u32).collect(),
            r,
            v,
            touched: vec![0; n],
            since: vec![0.0; n],
            per_area,
            rule,
            half,
            dt,
            step: 0,
            circles: false,
            threads: 4,
            count: Count::default(),
        }
    }

    fn pull(&self, r: Vec3) -> Vec3 {
        let m = &self.moon;
        let (d, far) = (m.r - r, m.r.norm());
        // Inside the disc like a ball.
        let near = d.norm().max(self.radius);
        d * (m.gm / (near * near * near)) - m.r * (m.gm / (far * far * far))
    }

    /// Half a step's pull of the moon.
    fn kick(&mut self) {
        if self.moon.gm == 0.0 {
            return;
        }
        let mut v = std::mem::take(&mut self.v);
        let (h, me) = (0.5 * self.dt, &*self);
        let each = v.len().div_ceil(me.threads).max(1);
        std::thread::scope(|s| {
            for (v, r) in v.chunks_mut(each).zip(me.r.chunks(each)) {
                s.spawn(move || {
                    for (v, r) in v.iter_mut().zip(r) {
                        *v += me.pull(*r) * h;
                    }
                });
            }
        });
        self.v = v;
    }

    /// Everyone goes on round the planet, and splashes off the moon on the way.
    fn fly(&mut self) {
        let mu = self.gm_central + self.moon.gm;
        let was = self.moon;
        let (mr, mv, _) = kepler_drift(mu, was.r, was.v, self.dt).expect("a bound moon");
        let (dt, gm, radius, step) = (self.dt, self.gm_central, self.radius, self.step);
        let circles = self.circles && was.gm == 0.0;
        let one = |n: u32, r: &mut Vec3, v: &mut Vec3, t: &mut u8, since: &mut f64| -> [u64; 2] {
            *since = 0.0;
            let next = match circles && *t == 0 {
                true => {
                    let d = r.norm();
                    let (s, c) = ((gm / d).sqrt() / d * dt).sin_cos();
                    let turn = |a: Vec3| Vec3::new(a.x * c - a.y * s, a.x * s + a.y * c, 0.0);
                    Ok((turn(*r), turn(*v), 0))
                }
                false => kepler_drift(gm, *r, *v, dt),
            };
            let Ok((r1, v1, _)) = next else {
                *r += *v * dt;
                return [0, 1];
            };
            let d = *r - was.r;
            let Some(at) = enters(d, r1 - mr - d, radius) else {
                (*r, *v) = (r1, v1);
                return [0, 0];
            };
            let Ok((rc, vc, _)) = kepler_drift(gm, *r, *v, at * dt) else {
                return [0, 1];
            };
            let (moon, speed, _) = kepler_drift(mu, was.r, was.v, at * dt).expect("a bound moon");
            let normal = (rc - moon) / (rc - moon).norm();
            let come = vc - speed;
            if come.dot(normal) >= 0.0 {
                (*r, *v) = (r1, v1);
                return [0, 0];
            }
            *t |= SPLASHED;
            *since = at;
            let (from, out) = (moon + normal * radius, speed + leave(normal, come, n, step));
            match kepler_drift(gm, from, out, (1.0 - at) * dt) {
                Ok((r2, v2, _)) => {
                    (*r, *v) = (r2, v2);
                    [1, 0]
                }
                Err(_) => {
                    (*r, *v) = (from + out * ((1.0 - at) * dt), out);
                    [1, 1]
                }
            }
        };
        let each = self.r.len().div_ceil(self.threads).max(1);
        let parts = self.number.chunks(each).zip(self.r.chunks_mut(each));
        let parts = parts.zip(self.v.chunks_mut(each));
        let parts = parts.zip(self.touched.chunks_mut(each));
        let parts = parts.zip(self.since.chunks_mut(each));
        let done: Vec<[u64; 2]> = std::thread::scope(|s| {
            let jobs: Vec<_> = parts
                .map(|((((n, r), v), t), since)| {
                    s.spawn(move || {
                        let mut sum = [0; 2];
                        for i in 0..n.len() {
                            let c = one(n[i], &mut r[i], &mut v[i], &mut t[i], &mut since[i]);
                            sum = [sum[0] + c[0], sum[1] + c[1]];
                        }
                        sum
                    })
                })
                .collect();
            jobs.into_iter()
                .map(|j| j.join().expect("a thread"))
                .collect()
        });
        self.count.splashes += done.iter().map(|d| d[0]).sum::<u64>();
        self.count.failures += done.iter().map(|d| d[1]).sum::<u64>();
        (self.moon.r, self.moon.v) = (mr, mv);
    }

    /// Particles of a cell meet by chance.
    fn meet(&mut self, rule: Rule) {
        let (dt, step) = (self.dt, self.step);
        let cell = rule.cell * self.radius;
        let thick = rule.layer * self.radius;
        let wide = (2.0 * self.half / cell).ceil() as usize;
        let corner = self.moon.r - Vec3::new(self.half, self.half, 0.0);
        let inside = |i: usize| -> Option<(usize, (f64, f64))> {
            let d = self.r[i] - corner;
            let (x, y) = ((d.x / cell).floor(), (d.y / cell).floor());
            let there = |x: f64| x >= 0.0 && x < wide as f64;
            // The large ring is flat. If all splashed ice started in the middle
            // of the layer, more of it would hit something on its way out.
            let place = (chances(self.number[i], PLACE)[0] - 0.5) * thick;
            let z = self.r[i].z + place;
            let part = within(z, self.v[i].z, self.since[i], 0.5 * thick, dt);
            let luck = chances(self.number[i], step ^ HAND)[0];
            let hand = (luck * rule.hands as f64) as usize;
            let cell = || y as usize * wide + x as usize;
            (there(x) && there(y) && part.0 < part.1)
                .then(|| (cell() * rule.hands as usize + hand, part))
        };
        let moved = SPLASHED | KNOCKED;
        let mut some = vec![false; wide * wide * rule.hands as usize];
        for i in (0..self.r.len()).filter(|&i| self.touched[i] & moved != 0) {
            if let Some((c, _)) = inside(i) {
                some[c] = true;
            }
        }
        // Everyone in a hand with somebody who has been touched.
        let mut list = Vec::new();
        for i in 0..self.r.len() {
            if let Some((c, part)) = inside(i).filter(|(c, _)| some[*c]) {
                list.push((c, i, part));
            }
        }
        list.sort_unstable_by_key(|m| (m.0, m.1));
        // The part of a cell that the moon leaves free.
        let (half, radius) = (self.half, self.radius);
        let free = |c: usize| -> f64 {
            let at = |k: usize| (k as f64 + 0.5) * cell - half;
            let (x, y) = (at(c % wide), at(c / wide));
            let far = x.hypot(y);
            let across = (x.abs() + y.abs()) / far * cell;
            (0.5 + (far - radius) / across).clamp(LEAST, 1.0)
        };
        let share = |c: usize| match rule.whole {
            true => 1.0,
            false => free(c / rule.hands as usize),
        };
        // Two in one cell meet this often for each unit of speed, over a round.
        let rate = rule.depth / self.per_area * dt / (cell * cell * thick * rule.rounds as f64);
        let rate = rate * rule.hands as f64;
        for all in list.chunk_by(|a, b| a.0 == b.0) {
            let (n, c) = (all.len(), all[0].0);
            let rate = rate / share(c);
            for round in 0..rule.rounds {
                // Number k is paired with this one less k. Every pair comes up
                // once in n times, and stands for all others.
                let luck = chances(c as u32, step ^ ORDER ^ round.wrapping_mul(ROUND))[0];
                let first = (luck * n as f64) as usize;
                for k in 0..n {
                    let other = (first + n - k) % n;
                    if other <= k {
                        continue;
                    }
                    let ((_, a, p), (_, b, q)) = (all[k], all[other]);
                    if (self.touched[a] | self.touched[b]) & moved == 0 {
                        continue;
                    }
                    let both = p.1.min(q.1) - p.0.max(q.0);
                    let speed = (self.v[a] - self.v[b]).norm();
                    let likely = rate * speed * both.max(0.0) * n as f64;
                    self.count.likeliest = self.count.likeliest.max(likely);
                    self.count.sure += (likely > 1.0) as u64;
                    let stream = step ^ PAIR ^ round.wrapping_mul(ROUND);
                    let [luck, up, turn] = chances(self.number[a], stream);
                    if luck < likely {
                        self.part(a, b, speed, rule.keep, [up, turn]);
                    }
                }
            }
        }
    }

    /// Particles `a` and `b` meet at `speed`, and chance says where they go.
    fn part(&mut self, a: usize, b: usize, speed: f64, keep: f64, [up, turn]: [f64; 2]) {
        let up = 2.0 * up - 1.0;
        let flat = (1.0 - up * up).max(0.0).sqrt();
        let (s, c) = (std::f64::consts::TAU * turn).sin_cos();
        let apart = Vec3::new(flat * c, flat * s, up) * (0.5 * keep * speed);
        let common = (self.v[a] + self.v[b]) * 0.5;
        let before = self.v[a].norm2() + self.v[b].norm2();
        (self.v[a], self.v[b]) = (common + apart, common - apart);
        let gone = 0.5 * (before - self.v[a].norm2() - self.v[b].norm2());
        self.count.lost += gone;
        self.count.added = self.count.added.max(-gone);
        self.count.meetings += 1;
        for i in [a, b] {
            self.touched[i] |= match self.touched[i] & SPLASHED {
                0 => KNOCKED,
                _ => MET,
            };
        }
    }

    pub fn step(&mut self) {
        self.kick();
        self.fly();
        self.kick();
        if let Some(rule) = self.rule {
            self.meet(rule);
        }
        self.step += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_core::rng::Rng;

    const DISC: f64 = 0.022;

    /// A moon that ploughs through a patch of ring on its way inwards.
    fn plough(depth: Option<f64>, threads: usize) -> Near {
        let mut moon = Moon::circular(0, 1e-5, Vec3::new(0.7, 0.0, 0.0), 1.0);
        moon.v += Vec3::new(-0.25, 0.0, 0.0);
        let mut rng = Rng::new(5);
        let (mut r, mut v) = (Vec::new(), Vec::new());
        let area = 0.16 * 0.16;
        let per_area = 2500.0 / (DISC * DISC);
        while r.len() < (per_area * area) as usize {
            let at = |u: f64| (u - 0.5) * 0.16;
            let x = Vec3::new(0.66 + at(rng.uniform()), at(rng.uniform()), 0.0);
            if (x - moon.r).norm() > DISC {
                let s = x.norm().powf(-1.5);
                r.push(x);
                v.push(Vec3::new(-x.y * s, x.x * s, 0.0));
            }
        }
        let rule = depth.map(Rule::new);
        let mut s = Near::new(moon, DISC, r, v, per_area, rule, 6.0 * DISC, 0.0025);
        s.threads = threads;
        s
    }

    fn momentum(s: &Near) -> Vec3 {
        s.v.iter().fold(Vec3::ZERO, |a, v| a + *v)
    }

    fn share(s: &Near) -> f64 {
        let of = |what: u8| s.touched.iter().filter(|t| **t & what != 0).count() as f64;
        of(MET) / of(SPLASHED)
    }

    /// Meetings keep the momentum and only take energy. How much of the spray hits
    /// the ring is what this rule gave when it was written.
    #[test]
    fn a_meeting_keeps_the_momentum_and_adds_no_energy() {
        for (depth, want) in [(0.1, 0.57), (0.5, 0.88), (1.5, 0.93)] {
            let mut s = plough(Some(depth), 4);
            for _ in 0..60 {
                s.kick();
                s.fly();
                s.kick();
                let (before, energy) = (momentum(&s), s.v.iter().map(|v| v.norm2()).sum::<f64>());
                s.meet(s.rule.unwrap());
                let after = s.v.iter().map(|v| v.norm2()).sum::<f64>();
                assert!((momentum(&s) - before).norm() < 1e-9);
                assert!(after <= energy + 1e-9);
                s.step += 1;
            }
            assert!(s.count.meetings > 1000 && s.count.added < 1e-15 && s.count.lost > 0.0);
            let share = share(&s);
            println!("depth {depth}: {:.0}% hit the ring", 100.0 * share);
            assert!((share - want).abs() < 0.03, "{share}");
        }
    }

    /// Moving untouched particles along their circles changes nothing.
    #[test]
    fn circles_are_only_a_faster_way() {
        let run = |circles| {
            let mut s = plough(Some(0.5), 4);
            (s.moon.gm, s.circles) = (0.0, circles);
            (0..40).for_each(|_| s.step());
            s
        };
        let (a, b) = (run(true), run(false));
        let share = [share(&a), share(&b)];
        assert!((share[0] - share[1]).abs() < 0.02, "{share:?}");
        let still = a.r.iter().zip(&b.r).zip(a.touched.iter().zip(&b.touched));
        let still = still.filter(|(_, t)| *t.0 == 0 && *t.1 == 0);
        let most = still.map(|(r, _)| (*r.0 - *r.1).norm()).fold(0.0, f64::max);
        assert!(most < 1e-12, "{most:e}");
    }

    /// Without a splash the switch does nothing, to the last bit. Nor does the
    /// number of threads.
    #[test]
    fn only_what_splashed_meets_the_ring() {
        let end = |mut s: Near, steps: u32| {
            (0..steps).for_each(|_| s.step());
            let bits = |x: &[Vec3]| -> Vec<_> {
                x.iter()
                    .map(|a| [a.x, a.y, a.z].map(f64::to_bits))
                    .collect()
            };
            (bits(&s.r), bits(&s.v), s.touched, s.count.splashes)
        };
        let away = |depth| {
            let mut s = plough(depth, 4);
            // Far ahead of it on the same orbit.
            s.moon.r = Vec3::new(0.0, 0.7, 0.0);
            s.moon.v = Vec3::new(-s.moon.v.y, s.moon.v.x, 0.0);
            s
        };
        let calm = end(away(Some(1.5)), 20);
        assert!(calm == end(away(None), 20) && calm.3 == 0);
        let with = end(plough(Some(0.5), 4), 30);
        assert!(with == end(plough(Some(0.5), 3), 30) && with.3 > 500);
        assert!(with != end(plough(None, 4), 30));
    }

    /// How long a particle was inside the layer in a step.
    #[test]
    fn time_in_the_layer() {
        let near = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() + (a.1 - b.1).abs() < 1e-12;
        assert!(near(within(0.0, 0.0, 0.0, 0.5, 1.0), (0.0, 1.0)));
        assert!(
            near(within(1.0, 2.0, 0.0, 0.5, 1.0), (0.25, 0.75)),
            "right through"
        );
        assert!(
            near(within(1.0, 2.0, 0.5, 0.5, 1.0), (0.5, 0.75)),
            "from the moon"
        );
        let past = within(3.0, 1.0, 0.0, 0.5, 1.0);
        assert!(past.0 >= past.1);
        let still = within(0.6, 0.0, 0.0, 0.5, 1.0);
        assert!(still.0 >= still.1);
    }
}
