//! What is where after the crash, counted as Canup does (2004, Icarus 168, 433, section
//! 2.3, after Canup, Ward and Cameron 2001), and what must stay the same.

use crate::crash::Heap;
use glam::{DMat3, DVec3};
use std::f64::consts::PI;

/// Mass of the Moon, and the angular momentum of the Earth and the Moon today, in the
/// units of `world.rs`.
pub const MOON: f64 = 7.342e22 / 5.972e24;
/// 3.5e34 kg m^2/s over M (G M R)^(1/2).
pub const TODAY: f64 = 3.5e34 / (5.972e24 * 5.034_6e10);
/// Nothing holds itself together closer to a planet than so many of its radii (Roche).
pub const ROCHE: f64 = 2.9;
/// As dense as the Earth is on the whole.
pub const EARTHLY: f64 = 5500.0 / 23_093.9;

/// The work of a few threads, summed up.
fn shared<T: Send>(many: usize, work: impl Fn(usize) -> T + Sync, mut take: impl FnMut(T)) {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let (send, get) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        for _ in 0..6 {
            let (send, next, work) = (send.clone(), &next, &work);
            s.spawn(move || {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if k >= many || send.send(work(k)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(send);
        for t in get {
            take(t);
        }
    });
}

/// The potential of a unit of mass spread out like a piece, times h, for q = r/h (Price
/// and Monaghan 2007).
fn deep(q: f32) -> f32 {
    if q < 1.0 {
        2.0 / 3.0 * q * q - 0.3 * q.powi(4) + 0.1 * q.powi(5) - 1.4
    } else if q < 2.0 {
        4.0 / 3.0 * q * q - q.powi(3) + 0.3 * q.powi(4) - q.powi(5) / 30.0 - 1.6 + 1.0 / (15.0 * q)
    } else {
        -1.0 / q
    }
}

/// Everything that the crash can only turn into something else.
#[derive(Clone, Copy, Debug, Default)]
pub struct Kept {
    pub motion: f64,
    pub heat: f64,
    pub weight: f64,
    pub turn: DVec3,
    pub push: DVec3,
}

impl Kept {
    pub fn energy(&self) -> f64 {
        self.motion + self.heat + self.weight
    }

    /// All but the energy of their weight.
    pub fn without_weight(heap: &Heap) -> Self {
        let mut own = Self::default();
        for (i, p) in heap.pieces.iter().enumerate() {
            let m = heap.mass(i);
            own.motion += 0.5 * m * p.v.length_squared();
            own.heat += m * p.u;
            own.turn += p.x.cross(p.v) * m;
            own.push += p.v * m;
        }
        own
    }

    /// Every piece with every other, one by one: this does not use the tree.
    pub fn of(heap: &Heap) -> Self {
        let mut own = Self::without_weight(heap);
        let n = heap.pieces.len();
        let columns = |f: fn(&crate::world::Piece) -> f64| -> Vec<f32> {
            heap.pieces.iter().map(|p| f(p) as f32).collect()
        };
        let (x, y, z) = (columns(|p| p.x.x), columns(|p| p.x.y), columns(|p| p.x.z));
        // As soft as on the card.
        let softest = heap.law().softest;
        let h: Vec<f32> = columns(|p| p.h).iter().map(|h| h.min(softest)).collect();
        let mass: Vec<f32> = (0..n).map(|i| heap.mass(i) as f32).collect();
        const BLOCK: usize = 512;
        let work = |k: usize| {
            let mut sum = 0.0f64;
            for i in k * BLOCK..((k + 1) * BLOCK).min(n) {
                let mut own = 0.0f64;
                for from in (0..n).step_by(4096) {
                    let to = (from + 4096).min(n);
                    let mut part = 0.0f32;
                    for j in from..to {
                        let (a, b, c) = (x[j] - x[i], y[j] - y[i], z[j] - z[i]);
                        let r2 = a * a + b * b + c * c;
                        let far = 2.0 * h[i].max(h[j]);
                        let near = r2 < far * far;
                        part += if near {
                            0.0
                        } else {
                            -mass[j] / r2.max(1e-20).sqrt()
                        };
                    }
                    own += f64::from(part);
                    for j in from..to {
                        let (a, b, c) = (x[j] - x[i], y[j] - y[i], z[j] - z[i]);
                        let r2 = a * a + b * b + c * c;
                        let far = 2.0 * h[i].max(h[j]);
                        if r2 < far * far && i != j {
                            let r = r2.sqrt();
                            own += f64::from(
                                0.5 * mass[j] * (deep(r / h[i]) / h[i] + deep(r / h[j]) / h[j]),
                            );
                        }
                    }
                }
                sum += 0.5 * f64::from(mass[i]) * own;
            }
            sum
        };
        shared(n.div_ceil(BLOCK), work, |s| own.weight += s);
        own
    }
}

/// What came of a crash.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    /// Masses in masses of the Earth.
    pub planet: f64,
    /// In orbit: so much, of that so much iron, and so much that came with the smaller
    /// world.
    pub disc: f64,
    pub disc_iron: f64,
    pub disc_theia: f64,
    /// Of the disc beyond Roche's limit, by the circle with the same turn.
    pub far: f64,
    pub far_iron: f64,
    /// Gone for good.
    pub lost: f64,
    /// The disc's angular momentum, and that of all that stays, over that of the Earth and
    /// the Moon today.
    pub disc_turn: f64,
    pub turn: f64,
    /// Hours that the planet needs for a turn.
    pub day: f64,
    /// Its radius at the equator, as counted here.
    pub radius: f64,
    /// 0: planet, 1: disc, 2: gone, for every piece.
    pub place: Vec<u8>,
    /// Where the planet is and how fast it goes.
    pub middle: DVec3,
    pub speed: DVec3,
}

impl Tally {
    pub fn of(heap: &Heap) -> Self {
        // The middle of the planet: of what is near where most is.
        let some_iron = (0..heap.iron).any(|i| !heap.theia[i]);
        let start = heap.middle(|i| !heap.theia[i] && (i < heap.iron) == some_iron);
        Self::around(heap, start, EARTHLY)
    }

    /// The same around another middle and its speed, for a planet as dense as `dense`.
    pub fn around(heap: &Heap, start: (DVec3, DVec3), dense: f64) -> Self {
        let n = heap.pieces.len();
        let all = heap.total();
        let size = |mass: f64| (mass * 3.0 / (4.0 * PI * dense)).cbrt();
        let (mut x, mut v) = start;
        for _ in 0..30 {
            let near = |i: usize| heap.pieces[i].x.distance_squared(x) < size(all).powi(2);
            if !(0..n).any(near) {
                break;
            }
            (x, v) = heap.middle(near);
        }
        // Which way it all turns.
        let side = (heap.pieces.iter().enumerate())
            .map(|(i, p)| heap.mass(i) * (p.x - x).cross(p.v - v).z)
            .sum::<f64>()
            .signum();
        let mut own = Self {
            planet: all,
            radius: size(all),
            ..Self::default()
        };
        let mut place = vec![0u8; n];
        for _ in 0..60 {
            let mut next = Self {
                middle: x,
                speed: v,
                ..Self::default()
            };
            let mut spin = 0.0;
            for (i, p) in heap.pieces.iter().enumerate() {
                let m = heap.mass(i);
                let (dx, dv) = (p.x - x, p.v - v);
                let turn = side * dx.cross(dv).z;
                let r = dx.length();
                let energy = 0.5 * dv.length_squared() - own.planet / r.max(1e-9);
                let circle = turn * turn / own.planet;
                let iron = if i < heap.iron { m } else { 0.0 };
                if r > own.radius && energy > 0.0 {
                    place[i] = 2;
                    next.lost += m;
                } else if turn > 0.0 && circle > own.radius {
                    place[i] = 1;
                    next.disc += m;
                    next.disc_iron += iron;
                    next.disc_theia += if heap.theia[i] { m } else { 0.0 };
                    next.disc_turn += turn * m;
                    if circle > ROCHE * size(own.planet) {
                        next.far += m;
                        next.far_iron += iron;
                    }
                } else {
                    place[i] = 0;
                    next.planet += m;
                    spin += turn * m;
                }
            }
            // As dense on the whole as is said, K = 0.335, and flattened by its turn (Darwin and
            // Radau).
            const K: f64 = 0.335;
            let round = size(next.planet);
            let mut wide = round;
            let mut rate = 0.0;
            for _ in 0..20 {
                rate = spin / (K * next.planet * wide * wide);
                let q = rate * rate * wide.powi(3) / next.planet;
                let flat = 2.5 * q / (1.0 + (2.5 * (1.0 - 1.5 * K)).powi(2));
                wide = round / (1.0 - flat.min(0.4)).cbrt();
            }
            next.day = 2.0 * PI / rate.abs().max(1e-9) / crate::world::HOUR;
            next.radius = wide;
            next.turn = (spin + next.disc_turn) / TODAY;
            next.disc_turn /= TODAY;
            let done = (next.planet - own.planet).abs() < 1e-9;
            own = next;
            let of_planet = |i: usize| place[i] == 0;
            (x, v) = heap.middle(of_planet);
            if done {
                break;
            }
        }
        own.place = place;
        own
    }
}

/// Pieces that hang together because each is closer to the next than they reach: the mass
/// of every such lump of at least `least` pieces, its middle, speed, and share of iron and
/// of the smaller world. The largest first.
pub struct Lump {
    pub mass: f64,
    pub x: DVec3,
    pub v: DVec3,
    pub iron: f64,
    pub theia: f64,
    pub pieces: Vec<u32>,
}

pub fn lumps(heap: &Heap, link: f64, least: usize) -> Vec<Lump> {
    use std::collections::HashMap;
    let cell = |x: DVec3| (x / link).floor().as_i64vec3();
    let mut grid: HashMap<_, Vec<u32>> = HashMap::new();
    for (i, p) in heap.pieces.iter().enumerate() {
        grid.entry(cell(p.x)).or_default().push(i as u32);
    }
    let mut seen = vec![false; heap.pieces.len()];
    let mut all = vec![];
    for i in 0..heap.pieces.len() {
        if seen[i] {
            continue;
        }
        seen[i] = true;
        let mut own = vec![i as u32];
        let mut k = 0;
        while k < own.len() {
            let x = heap.pieces[own[k] as usize].x;
            let c = cell(x);
            for d in 0..27 {
                let at = c + glam::I64Vec3::new(d % 3 - 1, d / 3 % 3 - 1, d / 9 - 1);
                let Some(there) = grid.get_mut(&at) else {
                    continue;
                };
                there.retain(|&j| {
                    let j = j as usize;
                    if seen[j] {
                        return false;
                    }
                    if heap.pieces[j].x.distance_squared(x) < link * link {
                        seen[j] = true;
                        own.push(j as u32);
                        return false;
                    }
                    true
                });
            }
            k += 1;
        }
        if own.len() < least {
            continue;
        }
        let mass = own.iter().map(|&i| heap.mass(i as usize)).sum::<f64>();
        let of = |f: &dyn Fn(usize) -> DVec3| {
            own.iter()
                .map(|&i| f(i as usize) * heap.mass(i as usize))
                .sum::<DVec3>()
                / mass
        };
        let share = |f: &dyn Fn(usize) -> bool| {
            own.iter()
                .filter(|&&i| f(i as usize))
                .map(|&i| heap.mass(i as usize))
                .sum::<f64>()
                / mass
        };
        all.push(Lump {
            mass,
            x: of(&|i| heap.pieces[i].x),
            v: of(&|i| heap.pieces[i].v),
            iron: share(&|i| i < heap.iron),
            theia: share(&|i| heap.theia[i]),
            pieces: own,
        });
    }
    all.sort_by(|a, b| b.mass.total_cmp(&a.mass));
    all
}

/// Lengths of the three axes of a cloud of points, as the roots of its spread along them, and
/// their ways. The longest first.
pub fn axes(all: &[DVec3]) -> ([f64; 3], [DVec3; 3]) {
    let n = all.len() as f64;
    let mid = all.iter().sum::<DVec3>() / n;
    let mut m = DMat3::ZERO;
    for x in all {
        let d = *x - mid;
        m += DMat3::from_cols(d * d.x, d * d.y, d * d.z) * (1.0 / n);
    }
    let mut turned = DMat3::IDENTITY;
    // Turned until only the diagonal is left.
    for _ in 0..30 {
        for (i, j) in [(0, 1), (0, 2), (1, 2)] {
            let (a, b, c) = (m.col(i)[i], m.col(j)[j], m.col(j)[i]);
            if c.abs() < 1e-15 * (a + b) {
                continue;
            }
            let (s, c) = (0.5 * (2.0 * c).atan2(a - b)).sin_cos();
            let mut r = DMat3::IDENTITY;
            r.col_mut(i)[i] = c;
            r.col_mut(j)[j] = c;
            r.col_mut(i)[j] = s;
            r.col_mut(j)[i] = -s;
            m = r.transpose() * m * r;
            turned *= r;
        }
    }
    let mut own = [0, 1, 2].map(|k| (m.col(k)[k].max(0.0).sqrt(), turned.col(k)));
    own.sort_by(|a, b| b.0.total_cmp(&a.0));
    (own.map(|x| x.0), own.map(|x| x.1))
}

/// How far a cloud of points reaches along its three axes ([`axes`]), without the outermost
/// 0.5% at each end. The longest first. Two balls that touch have 2 : 1 : 1.
pub fn reach(all: &[DVec3]) -> [f64; 3] {
    let mut own = axes(all).1.map(|w| {
        let mut along: Vec<f64> = all.iter().map(|x| x.dot(w)).collect();
        along.sort_by(f64::total_cmp);
        let end = all.len() / 200;
        along[along.len() - 1 - end] - along[end]
    });
    own.sort_by(|a, b| b.total_cmp(a));
    own
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ball is as long as it is wide; two that touch are twice as long, whichever way they
    /// lie, and one stray piece changes nothing.
    #[test]
    fn two_balls_that_touch_are_twice_as_long_as_wide() {
        let mut ball = vec![];
        for k in 0..41i32.pow(3) {
            let of = |n: i32| f64::from(k / 41i32.pow(n as u32) % 41) / 20.0 - 1.0;
            let x = DVec3::new(of(0), of(1), of(2));
            if x.length() <= 1.0 {
                ball.push(x);
            }
        }
        let [a, b, c] = reach(&ball);
        assert!(b / a > 0.97 && c / a > 0.97, "{a} {b} {c}");
        let way = DVec3::new(1.0, 2.0, -0.5).normalize();
        let mut two: Vec<DVec3> = ball.iter().map(|x| *x + way).collect();
        two.extend(ball.iter().map(|x| *x - way));
        two.push(DVec3::splat(9.0));
        let [a, b, c] = reach(&two);
        assert!((b / a - 0.5).abs() < 0.04, "{a} {b} {c}");
        assert!((c / a - 0.5).abs() < 0.04, "{a} {b} {c}");
    }
}
