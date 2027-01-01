//! Where the shards of a moon go: each with the pieces of the run that lie in and around it
//! (research/notes/ring-moons-break.md).
//!
//! As long as its pieces keep their places among each other the shard is bent with them. What
//! is drawn apart breaks: from then on it is a block that keeps its shape, flies with the
//! middle of its pieces and turns on as it did last. How much of it stays one block is drawn,
//! and less the more its ice was heated.

use crate::shards::{Chance, Shard};
use crate::torn::{Still, ring_kms};
use glam::{DMat3, DQuat, DVec3, Mat3, Quat, Vec3};

/// So many pieces carry a shard, at least.
const NEAR: usize = 14;
/// So much of its own size it is drawn out before it begins to break, and when it has.
const HOLDS: f64 = 0.10;
const BROKEN: f64 = 0.55;
/// MJ/kg that begin to make powder of cold ice, and leave nothing else. It takes 0.5 to warm
/// it from 100 K to melting, and as much again to melt it.
const POWDER: [f64; 2] = [0.25, 0.9];
/// The heat within a shard is not even: a few keep a solid middle at up to so many times that.
const TOUGH: f64 = 3.0;
/// Cracks run ahead of what is crushed, as fast as sound in cold ice, km/s. So much narrower
/// a shard is drawn once they have passed it.
const SOUND: f64 = 3.9;
const CRACK: f64 = 0.09;

/// A shard at one moment, in the ring's units, around the middle of both moons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub x: Vec3,
    pub v: Vec3,
    /// What its own places are multiplied with: turned, and bent while it still holds on.
    pub by: Mat3,
    /// 0: whole. 1: broken off.
    pub broken: f32,
    /// How much of its width is left as one block.
    pub left: f32,
}

struct Own {
    /// Pieces, how much each counts, and where it lay from their middle.
    near: Vec<(u32, f64, DVec3)>,
    /// The shard's middle from theirs.
    x: DVec3,
    /// Undoes how the pieces lay.
    undo: DMat3,
    size: f64,
    /// What stays of it at last.
    stays: f64,
    tough: f64,
    /// When the cracks get there.
    cracks: f64,
    turn: DQuat,
    spin: DVec3,
    broken: f64,
}

/// The shards of one of the two moons.
pub struct Follow {
    own: Vec<Own>,
    time: f64,
}

fn middle(near: &[(u32, f64, DVec3)], of: &[Vec3]) -> DVec3 {
    let sum = |s: DVec3, p: &(u32, f64, DVec3)| s + of[p.0 as usize].as_dvec3() * p.1;
    near.iter().fold(DVec3::ZERO, sum)
}

fn outer(a: DVec3, b: DVec3) -> DMat3 {
    DMat3::from_cols(a * b.x, a * b.y, a * b.z)
}

/// The turn in a change of shape, if it has one.
fn turn_in(m: DMat3) -> Option<DMat3> {
    let mut r = m;
    for _ in 0..12 {
        if r.determinant() < 1e-3 {
            return None;
        }
        r = (r + r.inverse().transpose()) * 0.5;
    }
    Some(r)
}

impl Follow {
    /// `first`: the pieces as they began, of which `mine` says which are this moon's. The
    /// shards are of a ball of radius 1; the moon has the radius `wide` around `middle`, and
    /// `turned` brings the ball's axes to those of the run. It is touched at that time and
    /// place.
    pub fn new(
        shards: &[Shard],
        first: &Still,
        mine: &[bool],
        at: DVec3,
        wide: f64,
        turned: DQuat,
        (touch, place): (f64, DVec3),
        seed: u64,
    ) -> Self {
        let mut chance = Chance::new(seed ^ 0xb10c);
        let pieces: Vec<(u32, DVec3)> = (0u32..)
            .zip(first.x.iter().zip(mine))
            .filter(|(_, (_, m))| **m)
            .map(|(i, (x, _))| (i, x.as_dvec3()))
            .collect();
        let own = shards.iter().map(|s| {
            let x = at + turned * s.x * wide;
            let size = s.radius * wide;
            let mut near: Vec<(f64, u32, DVec3)> = (pieces.iter())
                .map(|&(i, p)| (p.distance(x), i, p))
                .collect();
            let many = NEAR.min(near.len() - 1);
            near.select_nth_unstable_by(many, |a, b| a.0.total_cmp(&b.0));
            // All within its own width, or the nearest few.
            let reach = near[many].0.max(size);
            let near: Vec<_> = near.into_iter().filter(|n| n.0 <= reach).collect();
            let weight = |far: f64| (1.05 - (far / reach).powi(2)).max(0.05);
            let all: f64 = near.iter().map(|n| weight(n.0)).sum();
            let from = near
                .iter()
                .map(|n| n.2 * (weight(n.0) / all))
                .sum::<DVec3>();
            let near: Vec<_> = (near.iter())
                .map(|n| (n.1, weight(n.0) / all, n.2 - from))
                .collect();
            let lay = near
                .iter()
                .fold(DMat3::ZERO, |m, n| m + outer(n.2, n.2) * n.1);
            Own {
                x: x - from,
                undo: lay.inverse(),
                size,
                stays: 0.66 + 0.31 * chance.next(),
                tough: 1.0 + (TOUGH - 1.0) * chance.next().powi(3),
                cracks: touch + x.distance(place) / (SOUND / ring_kms()),
                turn: DQuat::IDENTITY,
                spin: DVec3::ZERO,
                broken: 0.0,
                near,
            }
        });
        Self {
            own: own.collect(),
            time: first.time,
        }
    }

    /// How they stand at the next moment. Must be given one after the other.
    pub fn next(&mut self, now: &Still) -> Vec<Stand> {
        let dt = (now.time - self.time).max(1e-9);
        self.time = now.time;
        let own = self.own.iter_mut();
        own.map(|s| s.next(now, dt)).collect()
    }

    /// How each turns by now.
    pub fn spins(&self) -> impl Iterator<Item = DVec3> + '_ {
        self.own.iter().map(|s| s.spin)
    }
}

impl Own {
    fn next(&mut self, now: &Still, dt: f64) -> Stand {
        let x = middle(&self.near, &now.x);
        let v = middle(&self.near, &now.v);
        let mut lie = DMat3::ZERO;
        let mut heat = 0.0;
        for (i, w, from) in &self.near {
            lie += outer(now.x[*i as usize].as_dvec3() - x, *from) * *w;
            heat += f64::from(now.heat[*i as usize]) * *w;
        }
        let bent = lie * self.undo;
        // What is not a mere change of shape: the pieces run through each other.
        let mut off = 0.0;
        for (i, w, from) in &self.near {
            let d = now.x[*i as usize].as_dvec3() - x - bent * *from;
            off += d.length_squared() * w;
        }
        let e = (bent.transpose() * bent - DMat3::IDENTITY) * 0.5;
        let e = e.to_cols_array().iter().map(|x| x * x).sum::<f64>().sqrt();
        let drawn = e + (off.sqrt() / self.size) * 0.7;
        let ease = |a: f64, b: f64, x: f64| {
            let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let was = self.broken;
        self.broken = self.broken.max(ease(HOLDS, BROKEN, drawn));
        let powder = ease(POWDER[0], POWDER[1], heat / self.tough);
        self.stays = self.stays.min((1.0 - powder) * 0.95);
        let turned = turn_in(bent).map(|m| DQuat::from_mat3(&m).normalize());
        match turned.filter(|_| was < 0.6) {
            Some(q) => {
                let by = q * self.turn.inverse();
                let by = if by.w < 0.0 { -by } else { by };
                let spin = by.to_scaled_axis() / dt;
                // Not one shaky moment decides how it tumbles for ever.
                self.spin += (spin - self.spin) * (dt / 0.03).min(1.0);
                self.turn = q;
            }
            None => {
                let by = DQuat::from_scaled_axis(self.spin * dt);
                self.turn = (by * self.turn).normalize();
            }
        }
        let rigid = DMat3::from_quat(self.turn);
        let by = bent * (1.0 - self.broken) + rigid * self.broken;
        let left = 1.0 + (self.stays - 1.0) * self.broken;
        let crack = CRACK * ease(0.0, 0.012, now.time - self.cracks);
        let left = left.min(1.0 - crack);
        Stand {
            x: (x + by * self.x).as_vec3(),
            v: v.as_vec3(),
            by: by.as_mat3(),
            broken: self.broken as f32,
            left: left as f32,
        }
    }
}

impl Stand {
    /// On the way from this moment to another, `t` of the time `dt` between them.
    pub fn to(&self, next: &Self, t: f32, dt: f32) -> Self {
        // A curve through both places with both speeds.
        let (t2, t3) = (t * t, t * t * t);
        let x = self.x * (2.0 * t3 - 3.0 * t2 + 1.0)
            + self.v * (dt * (t3 - 2.0 * t2 + t))
            + next.x * (3.0 * t2 - 2.0 * t3)
            + next.v * (dt * (t3 - t2));
        let by = match self.broken < 0.5 || next.broken < 0.5 {
            true => self.by * (1.0 - t) + next.by * t,
            false => {
                let (a, b) = (Quat::from_mat3(&self.by), Quat::from_mat3(&next.by));
                Mat3::from_quat(a.slerp(b, t))
            }
        };
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            x,
            v: self.v.lerp(next.v, t),
            by,
            broken: mix(self.broken, next.broken),
            left: mix(self.left, next.left),
        }
    }
}
