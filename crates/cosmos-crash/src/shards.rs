//! A moon as a heap of shards that still fit together: which pieces of ice it breaks into, as
//! meshes (research/notes/ring-moons-break.md). Only numbers here, no card.
//!
//! The ball of radius 1 is cut into cells whose sizes follow the law that runs of such hits
//! give (Leinhardt and Stewart 2012: so many are wider than D as D^-2.85). Two that touch
//! have the same points between them, so there is no gap until they move apart. Where each
//! goes the run says ([`crate::follow`]); that each is one hard block is drawn.

use glam::DVec3;
use std::f64::consts::{PI, TAU};

/// How many are wider than D: D to the minus so much.
pub const LAW: f64 = 2.85;
/// The widest, as a radius over that of the moon, and about the smallest.
pub const WIDEST: f64 = 0.42;
/// About how long the sides of the triangles are.
const SIDE: f64 = 0.055;

/// A corner of a triangle: its place in the ball, the way out of the ice, and whether it lies
/// on the old ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub x: DVec3,
    pub n: DVec3,
    pub ground: bool,
}

#[derive(Clone, Debug)]
pub struct Shard {
    /// Its middle, the radius of a ball that holds as much, and three corners each triangle.
    pub x: DVec3,
    pub radius: f64,
    pub mesh: Vec<Corner>,
}

/// Numbers from 0 to 1 that look like chance and are always the same.
pub struct Chance(u64);

impl Chance {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x5851_f42d_4c95_7f2d)
    }

    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A way with a length of 1.
    pub fn way(&mut self) -> DVec3 {
        let z = 2.0 * self.next() - 1.0;
        let (s, c) = (TAU * self.next()).sin_cos();
        let r = (1.0 - z * z).max(0.0).sqrt();
        DVec3::new(r * c, r * s, z)
    }

    fn in_ball(&mut self) -> DVec3 {
        self.way() * self.next().cbrt()
    }
}

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lattice(x: i64, y: i64, z: i64, k: u64) -> f64 {
    let h = (x as u64).wrapping_mul(0x9e37_79b1)
        ^ (y as u64).wrapping_mul(0x85eb_ca77)
        ^ (z as u64).wrapping_mul(0xc2b2_ae3d);
    2.0 * Chance::new(h.wrapping_add(k << 40)).next() - 1.0
}

/// Smooth noise from -1 to 1, about one hill a unit.
fn noise(p: DVec3, k: u64) -> f64 {
    let f = p.floor();
    let t = p - f;
    let t = t * t * (DVec3::splat(3.0) - 2.0 * t);
    let (x, y, z) = (f.x as i64, f.y as i64, f.z as i64);
    let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let row = |dy, dz| {
        let at = |dx| lattice(x + dx, y + dy, z + dz, k);
        mix(at(0), at(1), t.x)
    };
    let layer = |dz| mix(row(0, dz), row(1, dz), t.y);
    mix(layer(0), layer(1), t.z)
}

/// The walls between shards are not flat. The ground stays where it is: there things are only
/// moved along it.
fn bent(x: DVec3, seed: u64) -> DVec3 {
    let r = x.length();
    let mut by = DVec3::ZERO;
    for (k, (often, far)) in [(3.0, 0.050), (7.0, 0.024), (15.0, 0.010)]
        .iter()
        .enumerate()
    {
        let k = 3 * k as u64 + 16 * seed;
        let p = x * *often;
        by += DVec3::new(noise(p, k), noise(p, k + 1), noise(p, k + 2)) * *far;
    }
    if r < 1e-9 {
        return x + by;
    }
    let out = x / r;
    let own = x + by - out * by.dot(out) * smooth(0.75, 1.0, r);
    match r > 1.0 - 1e-9 {
        true => own.normalize(),
        // Nothing gets out of the ball.
        false => own * (0.9999 / own.length()).min(1.0),
    }
}

/// Where the shards begin, with how wide each is to be: the widest first.
fn seeds(many: usize, hit: DVec3, chance: &mut Chance) -> Vec<(DVec3, f64)> {
    let mut all: Vec<(DVec3, f64)> = vec![];
    // The number wider than D is k D^-LAW, one is as wide as the widest.
    let mut tried = 0;
    while all.len() < many && tried < 60 * many {
        tried += 1;
        let rank = all.len() as f64 + chance.next();
        let own = WIDEST * (1.0 + 0.55 * rank).powf(-1.0 / LAW);
        let x = chance.in_ball();
        // Near where they meet everything is broken small.
        let near = x.distance(hit);
        if own > 0.05 + 0.24 * near {
            continue;
        }
        if all.iter().all(|(y, r)| x.distance(*y) > 0.78 * (r + own)) {
            all.push((x, own));
        }
    }
    all
}

/// A flat side of a cell: towards which other one (none: far outside), and its corners in
/// order.
struct Side {
    corners: Vec<DVec3>,
    normal: DVec3,
}

/// The box that every cell begins as.
fn whole() -> Vec<Side> {
    const FAR: f64 = 1.6;
    let axes = [DVec3::X, DVec3::Y, DVec3::Z];
    let mut all = vec![];
    for k in 0..3 {
        for s in [-1.0, 1.0] {
            let (n, a) = (axes[k] * s, axes[(k + 1) % 3]);
            let b = n.cross(a);
            let at = |p: f64, q: f64| (n + a * p + b * q) * FAR;
            all.push(Side {
                corners: vec![at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)],
                normal: n,
            });
        }
    }
    all
}

/// What is left of a cell on the side of a plane where `x . n < far`.
fn cut(cell: Vec<Side>, n: DVec3, far: f64) -> Vec<Side> {
    const SAME: f64 = 1e-9;
    let mut rim: Vec<DVec3> = vec![];
    let mut left = vec![];
    let mut touched = false;
    for side in cell {
        let count = side.corners.len();
        let mut own = Vec::with_capacity(count + 1);
        for i in 0..count {
            let (p, q) = (side.corners[i], side.corners[(i + 1) % count]);
            let (a, b) = (p.dot(n) - far, q.dot(n) - far);
            if a <= 0.0 {
                own.push(p);
            }
            if (a > 0.0) != (b > 0.0) {
                // The same from both ends, or two sides would not meet.
                let x = match a < b {
                    true => p + (q - p) * (a / (a - b)),
                    false => q + (p - q) * (b / (b - a)),
                };
                own.push(x);
                rim.push(x);
                touched = true;
            }
        }
        if own.len() > 2 {
            left.push(Side {
                corners: own,
                normal: side.normal,
            });
        }
    }
    if !touched {
        return left;
    }
    let middle = rim.iter().sum::<DVec3>() / rim.len() as f64;
    let a = n.any_orthonormal_vector();
    let b = n.cross(a);
    let turn = |x: &DVec3| (*x - middle).dot(b).atan2((*x - middle).dot(a));
    rim.sort_by(|p, q| turn(p).total_cmp(&turn(q)));
    rim.dedup_by(|p, q| p.distance_squared(*q) < SAME * SAME);
    if rim.len() > 2 {
        left.push(Side {
            corners: rim,
            normal: n,
        });
    }
    left
}

/// The part of a flat side inside of the ball, and the points of it that lie on the ground.
fn inside(side: &Side) -> Option<(Vec<DVec3>, Vec<DVec3>)> {
    let n = side.normal;
    let far = side.corners[0].dot(n);
    if far.abs() >= 1.0 - 1e-9 {
        return None;
    }
    let (middle, r) = (n * far, (1.0 - far * far).sqrt());
    let (a, b) = (n.any_orthonormal_vector(), DVec3::ZERO);
    let b = b + n.cross(a);
    let turn = |x: DVec3| (x - middle).dot(b).atan2((x - middle).dot(a));
    let at = |t: f64| middle + (a * t.cos() + b * t.sin()) * r;
    let count = side.corners.len();
    let mut out: Vec<DVec3> = vec![];
    let mut ground: Vec<DVec3> = vec![];
    // Where the way round leaves the ball, until it comes back.
    let mut left_at: Option<f64> = None;
    let mut first_back: Option<f64> = None;
    let arc = |from: f64, to: f64, out: &mut Vec<DVec3>, ground: &mut Vec<DVec3>| {
        let by = (to - from).rem_euclid(TAU);
        // Points at fixed places of the circle, so that both cells find the same.
        let steps = (TAU * r / SIDE).ceil().max(6.0);
        let step = TAU / steps;
        ground.push(at(from));
        let mut t = (from / step).floor() * step + step;
        while t < from + by - 1e-6 {
            if t > from + 1e-6 {
                out.push(at(t));
                ground.push(at(t));
            }
            t += step;
        }
        ground.push(at(to));
    };
    for i in 0..count {
        let (p, q) = (side.corners[i], side.corners[(i + 1) % count]);
        // Along p + (q - p) s: where it goes through the ball.
        let d = q - p;
        let (aa, bb) = (d.length_squared(), p.dot(d));
        let root = bb * bb - aa * (p.length_squared() - 1.0);
        if p.length_squared() <= 1.0 {
            out.push(p);
        }
        if root <= 0.0 || aa < 1e-20 {
            continue;
        }
        let root = root.sqrt();
        let (enter, leave) = ((-bb - root) / aa, (-bb + root) / aa);
        if enter > 0.0 && enter < 1.0 {
            let t = turn(p + d * enter);
            match left_at.take() {
                Some(from) => arc(from, t, &mut out, &mut ground),
                None => first_back = Some(t),
            }
            out.push(p + d * enter);
        }
        if leave > 0.0 && leave < 1.0 {
            out.push(p + d * leave);
            left_at = Some(turn(p + d * leave));
        }
    }
    if let (Some(from), Some(to)) = (left_at, first_back) {
        arc(from, to, &mut out, &mut ground);
    }
    if out.is_empty() {
        // The whole circle, or nothing of it.
        let has = (0..count).all(|i| {
            let (p, q) = (side.corners[i], side.corners[(i + 1) % count]);
            (q - p).cross(middle - p).dot(n) * winding(side) >= 0.0
        });
        if !has {
            return None;
        }
        let steps = (TAU * r / SIDE).ceil().max(6.0);
        out = (0..steps as usize)
            .map(|k| at(k as f64 * TAU / steps))
            .collect();
        ground = out.clone();
    }
    (out.len() > 2).then_some((out, ground))
}

/// 1 if its corners go round its normal to the left, else -1.
fn winding(side: &Side) -> f64 {
    let c = &side.corners;
    let sum: DVec3 = (1..c.len() - 1)
        .map(|i| (c[i] - c[0]).cross(c[i + 1] - c[0]))
        .sum();
    sum.dot(side.normal).signum()
}

/// Triangles from the middle of a polygon to its rim, in rows.
fn fan(middle: DVec3, rim: &[DVec3], put: &mut impl FnMut([DVec3; 3])) {
    let wide = rim.iter().map(|x| x.distance(middle)).fold(0.0, f64::max);
    let rows = (wide / SIDE).round().clamp(1.0, 7.0) as usize;
    let count = rim.len();
    for i in 0..count {
        let (a, b) = (rim[i], rim[(i + 1) % count]);
        // The same steps from both sides.
        let parts = (a.distance(b) / SIDE).round().clamp(1.0, 9.0) as usize;
        let along = |k: usize| match a.to_array() < b.to_array() {
            true => a + (b - a) * (k as f64 / parts as f64),
            false => b + (a - b) * ((parts - k) as f64 / parts as f64),
        };
        let at = |row: usize, x: DVec3| middle + (x - middle) * (row as f64 / rows as f64);
        for k in 0..parts {
            let (p, q) = (along(k), along(k + 1));
            put([middle, at(1, p), at(1, q)]);
            for row in 1..rows {
                put([at(row, p), at(row + 1, p), at(row + 1, q)]);
                put([at(row, p), at(row + 1, q), at(row, q)]);
            }
        }
    }
}

/// The ball in about `many` shards that fit together, small ones near `hit`, a point of the
/// ground. The same numbers give the same shards.
pub fn shatter(many: usize, hit: DVec3, seed: u64) -> Vec<Shard> {
    let mut chance = Chance::new(seed);
    let all = seeds(many, hit.normalize_or(DVec3::X), &mut chance);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .clamp(1, 6);
    let part = all.len().div_ceil(threads).max(1);
    let all = &all;
    std::thread::scope(|s| {
        let each: Vec<_> = (0..all.len())
            .step_by(part)
            .map(|from| {
                let to = (from + part).min(all.len());
                s.spawn(move || {
                    (from..to)
                        .filter_map(|i| shard(all, i, seed))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        each.into_iter()
            .flat_map(|t| t.join().expect("shards"))
            .collect()
    })
}

fn shard(all: &[(DVec3, f64)], i: usize, seed: u64) -> Option<Shard> {
    let (x, own) = all[i];
    let mut others: Vec<(f64, usize)> = (0..all.len())
        .filter(|&k| k != i)
        .map(|k| (all[k].0.distance(x), k))
        .collect();
    others.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut cell = whole();
    for (far, k) in others {
        let reach = (cell.iter().flat_map(|s| &s.corners))
            .map(|c| c.distance(x))
            .fold(0.0, f64::max);
        let (y, r) = all[k];
        // Where both would be as large as they are to be.
        let at = 0.5 * (far * far + own * own - r * r) / far;
        if far > 2.5 * reach + WIDEST {
            break;
        }
        let n = (y - x) / far;
        // From the lower number to the higher, so that both have the same plane.
        cell = cut(cell, n, x.dot(n) + at);
    }
    let mut mesh = vec![];
    let mut rim: Vec<DVec3> = vec![];
    let mut volume = 0.0;
    let mut middle = DVec3::ZERO;
    let mut put = |t: [DVec3; 3], n: DVec3, ground: bool| {
        // How the wall is turned where it is bent.
        let normal = |p: DVec3| {
            if ground {
                return bent(p, seed);
            }
            const E: f64 = 1e-4;
            let a = n.any_orthonormal_vector();
            let b = n.cross(a);
            let at = |q: DVec3| bent(q * (0.99 / q.length().max(0.99)), seed);
            let own = (at(p + a * E) - at(p - a * E)).cross(at(p + b * E) - at(p - b * E));
            own.normalize_or(n)
        };
        let mut c = t.map(|p| Corner {
            x: bent(p, seed),
            n: normal(p),
            ground,
        });
        let area = (c[1].x - c[0].x).cross(c[2].x - c[0].x);
        if area.length() < 1e-9 {
            return;
        }
        // As it lay before it was bent, which way is out is certain.
        let flat = (t[1] - t[0]).cross(t[2] - t[0]);
        if flat.dot(if ground { t[0] } else { n }) < 0.0 {
            c.swap(1, 2);
        }
        let v = c[0].x.dot(c[1].x.cross(c[2].x)) / 6.0;
        volume += v;
        middle += (c[0].x + c[1].x + c[2].x) * (v / 4.0);
        mesh.extend(c);
    };
    for side in &cell {
        let Some((corners, ground)) = inside(side) else {
            continue;
        };
        let at = corners.iter().sum::<DVec3>() / corners.len() as f64;
        fan(at, &corners, &mut |t| put(t, side.normal, false));
        rim.extend(ground);
    }
    if rim.len() > 2 {
        let up = rim
            .iter()
            .sum::<DVec3>()
            .normalize_or(x.normalize_or(DVec3::X));
        let a = up.any_orthonormal_vector();
        let b = up.cross(a);
        let turn = |p: &DVec3| p.dot(b).atan2(p.dot(a));
        rim.sort_by(|p, q| turn(p).total_cmp(&turn(q)));
        rim.dedup_by(|p, q| p.distance_squared(*q) < 1e-14);
        if rim.len() > 2 {
            fan(up, &rim, &mut |t| put(t.map(DVec3::normalize), up, true));
        }
    }
    (volume > 1e-9).then(|| Shard {
        x: middle / volume,
        radius: (0.75 * volume / PI).cbrt(),
        mesh,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// They fill the ball, and no wall of one has a hole: the volume inside of a closed mesh
    /// does not hang on where it is measured from.
    #[test]
    fn shards_fill_the_ball_and_are_closed() {
        let all = shatter(400, DVec3::X, 3);
        assert!(all.len() > 380, "{}", all.len());
        let ball = 4.0 / 3.0 * PI;
        let sum: f64 = all.iter().map(|s| ball * s.radius.powi(3)).sum();
        assert!((sum / ball - 1.0).abs() < 0.01, "{}", sum / ball);
        let mut open = 0;
        for s in &all {
            let from = |o: DVec3| {
                s.mesh.chunks(3).fold(0.0, |v, c| {
                    v + (c[0].x - o).dot((c[1].x - o).cross(c[2].x - o)) / 6.0
                })
            };
            let off = (from(DVec3::ZERO) - from(s.x + DVec3::splat(3.0))).abs();
            // Of the shard's own size times how far away that is.
            open += usize::from(off > 0.02 * s.radius.powi(2) * 5.0);
        }
        assert!(open <= all.len() / 50, "{open} of {} have holes", all.len());
    }

    /// Nothing sticks out, and what is ground lies on the ball.
    #[test]
    fn the_ground_is_the_ball() {
        let all = shatter(300, DVec3::Y, 7);
        for c in all.iter().flat_map(|s| &s.mesh) {
            let r = c.x.length();
            assert!(r < 1.0 + 1e-6, "{r}");
            assert!(!c.ground || r > 1.0 - 1e-6, "{r}");
        }
        let ground: f64 = (all.iter().flat_map(|s| s.mesh.chunks(3)))
            .filter(|c| c[0].ground)
            .map(|c| 0.5 * (c[1].x - c[0].x).cross(c[2].x - c[0].x).length())
            .sum();
        assert!((ground / (4.0 * PI) - 1.0).abs() < 0.01, "{ground}");
    }

    /// Many small ones and few large, the small ones where they were hit.
    #[test]
    fn sizes_follow_the_law() {
        let hit = DVec3::Z;
        let all = shatter(900, hit, 1);
        let mut r: Vec<f64> = all.iter().map(|s| s.radius).collect();
        r.sort_by(|a, b| b.total_cmp(a));
        let tris: usize = all.iter().map(|s| s.mesh.len() / 3).sum();
        println!(
            "{} shards, radii {:.3} {:.3} {:.3} {:.3}, {tris} triangles",
            all.len(),
            r[0],
            r[r.len() / 10],
            r[r.len() / 2],
            r[r.len() - 1]
        );
        assert!(r[0] > 0.25 && r[0] < 0.5);
        assert!(r[r.len() / 2] < 0.4 * r[0]);
        let near = all.iter().filter(|s| s.x.distance(hit) < 0.4);
        assert!(near.map(|s| s.radius).fold(0.0, f64::max) < 0.2);
    }
}
