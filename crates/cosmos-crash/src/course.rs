//! How two moons of the ring break, from just before they touch until the pieces are on their
//! own ways round the planet (research/notes/ring-moons-break.md). It is made from the moments
//! that [`crate::torn`] keeps and can be asked for any time, forwards and back.
//!
//! For [`APART`] all of it goes as the run says. By then the lumps that will stay together are
//! known. From there on each lump, and each piece that is loose, goes round the planet by
//! itself; the run still says how the pieces of a lump move about its middle.

use crate::follow::{Follow, Stand};
use crate::shards::{Shard, shatter};
use crate::torn::{Meeting, Still, Units};
use glam::{DMat3, DQuat, DVec3, Mat3, Quat, Vec3, Vec4};
use std::sync::Arc;

/// Shards for each moon, about. With fewer than so many pieces a lump is no moon.
const SHARDS: usize = 560;
/// So much of all mass a lump must have to be a moon of the ring again, and so many are at most.
const LEAST: f64 = 0.03;
/// Ring time in which what belongs to a moon falls back onto it: one and a half hours of the true
/// crash. The run is over by then; this is drawn.
const FALLS: f64 = 1.6;
const MOONS: usize = 2;
/// Ring time after the touch at which the lumps are told from what is loose: a quarter of an
/// hour of the true crash.
pub const APART: f64 = 0.25;
/// Numbers of shards are below this; what a piece belongs to at last stands above it.
pub const NUMBERS: u32 = 8192;

/// A lump that holds together by its own weight.
#[derive(Clone, Debug)]
pub struct Remnant {
    /// Of all mass.
    pub share: f64,
    /// From the middle of both, and its speed from theirs.
    pub x: DVec3,
    pub v: DVec3,
    /// How it turns.
    pub spin: DVec3,
    pub pieces: Vec<u32>,
}

/// One kept moment, as it is drawn.
#[derive(Clone, Debug)]
pub struct Moment {
    /// Ring time since the pieces began.
    pub time: f64,
    /// The shards of both moons, one after the other.
    pub stands: Vec<Stand>,
    /// Each piece's place and heat, and its speed and its shard's number.
    pub pieces: Vec<[Vec4; 2]>,
}

/// What holds together, and what was loose then.
#[derive(Clone, Debug)]
pub struct Apart {
    time: f64,
    moons: Vec<Remnant>,
    /// 0 for a loose piece, else one more than the number of its lump.
    to: Vec<u8>,
    x: Vec<Vec3>,
    v: Vec<Vec3>,
}

/// The end of the run: what it leaves, and which of it every shard and piece belongs to
/// (0: none, else one more than its number).
#[derive(Clone, Debug)]
pub struct Rest {
    pub time: f64,
    pub moons: Vec<Remnant>,
    pub shards: Vec<u8>,
    /// As the pieces of a [`Moment`], but those of a moon by how they lie about its middle.
    pub pieces: Vec<[Vec4; 2]>,
    /// How every shard turns.
    spins: Vec<DVec3>,
    /// How much nearer to the middle of its moon it is once that is a heap.
    piles: Vec<f32>,
}

/// What a [`Maker`] has got ready.
pub enum News {
    Moment(Moment),
    Apart(Apart),
    Rest(Rest),
}

pub struct Course {
    pub meeting: Meeting,
    /// The meshes, in axes of each moon, of a radius of 1.
    pub shards: Arc<[Vec<Shard>; 2]>,
    pub turned: [DQuat; 2],
    pub pieces: u32,
    apart: Option<Apart>,
    pub moments: Vec<Moment>,
    pub rest: Option<Rest>,
}

/// Makes a course out of the moments of a run. That takes some milliseconds for each: it is for
/// a thread of its own.
pub struct Maker {
    meeting: Meeting,
    units: Units,
    shards: Arc<[Vec<Shard>; 2]>,
    follow: [Follow; 2],
    of: Vec<u32>,
    /// Whether a piece is from the first moon.
    mine: Vec<bool>,
    last: Still,
    apart: Option<Apart>,
}

/// Where things stand at some time.
pub struct Now<'a> {
    pub stands: Vec<Stand>,
    /// The moments before and after, and how much of the way is over.
    pub between: [&'a Moment; 2],
    pub part: f64,
    /// The middle of both then.
    pub middle: [DVec3; 2],
    /// How long all has been going its own way, if it is.
    pub alone: Option<f64>,
}

/// How far a moon is a heap again, `time` after the run: 0 to 1.
fn fallen(time: f64) -> f64 {
    let t = (time / FALLS).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Along an orbit about the planet.
pub fn fly(r: DVec3, v: DVec3, time: f64) -> (DVec3, DVec3) {
    match cosmos_reference::belt::about(r.to_array(), v.to_array(), time) {
        Some(e) => (DVec3::from_array(e.s), DVec3::from_array(e.w)),
        None => (r + v * time, v),
    }
}

/// The middle of the two, from the planet, `time` after they began, and its speed.
fn middle(meeting: &Meeting, time: f64) -> (DVec3, DVec3) {
    let (r, v) = meeting.middle();
    let mu = (1.0 + meeting.all()).sqrt();
    let (r, v) = fly(r, v / mu, time * mu);
    (r, v * mu)
}

impl Maker {
    /// `turned`: from the axes of each moon's map to those of the ring, as they begin.
    pub fn new(
        meeting: Meeting,
        units: Units,
        first: &Still,
        turned: [DQuat; 2],
        seed: u64,
    ) -> (Self, Course) {
        let (middle, _) = meeting.middle();
        let at = meeting.r.map(|r| r - middle);
        let mine: Vec<usize> = (first.x.iter())
            .map(|x| {
                let far = [0, 1].map(|k| x.as_dvec3().distance(at[k]) / meeting.wide[k]);
                usize::from(far[1] < far[0])
            })
            .collect();
        let shards = [0, 1].map(|k| {
            let hit = turned[k].inverse() * (at[1 - k] - at[k]).normalize();
            shatter(SHARDS, hit, seed.wrapping_mul(2) + k as u64)
        });
        let follow = [0, 1].map(|k| {
            let own: Vec<bool> = mine.iter().map(|m| *m == k).collect();
            let wide = meeting.wide[k];
            let seed = seed + k as u64;
            let touch = (meeting.before(), at[k] + meeting.towards(k) * wide);
            Follow::new(&shards[k], first, &own, at[k], wide, turned[k], touch, seed)
        });
        // The shard in which a piece lies.
        let of = first.x.iter().zip(&mine).map(|(x, &k)| {
            let p = turned[k].inverse() * (x.as_dvec3() - at[k]) / meeting.wide[k];
            let far = |s: &Shard| p.distance_squared(s.x) - s.radius * s.radius;
            let near = (0u32..)
                .zip(&shards[k])
                .min_by(|a, b| far(a.1).total_cmp(&far(b.1)));
            near.map_or(0, |n| n.0) + if k == 1 { shards[0].len() as u32 } else { 0 }
        });
        let of: Vec<u32> = of.collect();
        let shards = Arc::new(shards);
        let course = Course {
            meeting,
            shards: shards.clone(),
            turned,
            pieces: of.len() as u32,
            apart: None,
            moments: vec![],
            rest: None,
        };
        let own = Self {
            meeting,
            units,
            shards,
            follow,
            of,
            mine: mine.iter().map(|k| *k == 0).collect(),
            last: Still::default(),
            apart: None,
        };
        (own, course)
    }

    fn middle(&self, time: f64) -> (DVec3, DVec3) {
        middle(&self.meeting, time)
    }

    /// The next moment of the run. Must come one after the other.
    pub fn push(&mut self, now: Still) -> Vec<News> {
        let mut news = vec![];
        if self.apart.is_none() && now.time >= self.meeting.before() + APART {
            let apart = self.told(&now);
            news.push(News::Apart(apart.clone()));
            self.apart = Some(apart);
        }
        let now = self.on_their_ways(now);
        let mut stands = self.follow[0].next(&now);
        stands.extend(self.follow[1].next(&now));
        let pieces = (0..now.x.len()).map(|i| {
            let (x, v) = (now.x[i].extend(now.heat[i]), now.v[i]);
            [x, v.extend(self.of[i] as f32)]
        });
        let moment = Moment {
            time: now.time,
            stands,
            pieces: pieces.collect(),
        };
        self.last = now;
        news.insert(0, News::Moment(moment));
        news
    }

    /// Which pieces hold together.
    fn told(&self, s: &Still) -> Apart {
        let n = s.x.len();
        let pull = self.meeting.all() / n as f64 * self.units.larger();
        let mut free = vec![true; n];
        let mut to = vec![0u8; n];
        let mut moons = vec![];
        while moons.len() < MOONS {
            let own = held(s, &free, &self.mine, pull);
            let share = own.len() as f64 / n as f64;
            if share < LEAST {
                break;
            }
            for &i in &own {
                free[i as usize] = false;
                to[i as usize] = moons.len() as u8 + 1;
            }
            let (x, v, spin) = together(s, &own);
            moons.push(Remnant {
                share,
                x,
                v,
                spin,
                pieces: own,
            });
        }
        Apart {
            time: s.time,
            moons,
            to,
            x: s.x.clone(),
            v: s.v.clone(),
        }
    }

    /// Once they are apart: where the planet has let all of it go.
    fn on_their_ways(&self, mut s: Still) -> Still {
        let Some(a) = self.apart.as_ref().filter(|a| s.time > a.time) else {
            return s;
        };
        let (r, v) = self.middle(a.time);
        let (now, fast) = self.middle(s.time);
        let dt = s.time - a.time;
        let lumps: Vec<_> = (a.moons.iter())
            .map(|m| {
                let (x, w, _) = together(&s, &m.pieces);
                let (to, speed) = fly(r + m.x, v + m.v, dt);
                ((to - now - x).as_vec3(), (speed - fast - w).as_vec3())
            })
            .collect();
        for i in 0..s.x.len() {
            if let Some((x, w)) = (a.to[i] as usize).checked_sub(1).map(|k| lumps[k]) {
                s.x[i] += x;
                s.v[i] += w;
            } else {
                let (to, speed) = fly(r + a.x[i].as_dvec3(), v + a.v[i].as_dvec3(), dt);
                (s.x[i], s.v[i]) = ((to - now).as_vec3(), (speed - fast).as_vec3());
            }
        }
        s
    }

    /// The run is over: from its last moment on a lump is one solid thing.
    pub fn end(&mut self, last: &Moment) -> Rest {
        let s = &self.last;
        let n = s.x.len();
        let apart = match self.apart.take() {
            Some(a) => a,
            None => self.told(s),
        };
        let mut moons = apart.moons.clone();
        for m in &mut moons {
            (m.x, m.v, m.spin) = together(s, &m.pieces);
        }
        let to = apart.to.clone();
        self.apart = Some(apart);
        // A shard goes with most of its pieces, and one that is wide of the lump by itself.
        let all = self.shards[0].len() + self.shards[1].len();
        let mut votes = vec![[0u32; MOONS + 1]; all];
        for (i, &shard) in self.of.iter().enumerate() {
            votes[shard as usize][to[i] as usize] += 1;
        }
        let wide: Vec<f64> = (moons.iter())
            .map(|m| {
                2.2 * self.meeting.wide[0]
                    * (m.share * self.meeting.all() / self.meeting.gm[0]).cbrt()
            })
            .collect();
        let near = |stand: &Stand| {
            let far = |k: &usize| stand.x.as_dvec3().distance(moons[*k].x);
            let k = (0..moons.len()).min_by(|a, b| far(a).total_cmp(&far(b)))?;
            let slow = stand.v.as_dvec3().distance(moons[k].v) < 0.06;
            (far(&k) < wide[k] && slow).then_some(k)
        };
        let shards = (0..all).map(|n| {
            let v = votes[n];
            let k = (0..=MOONS).max_by_key(|k| v[*k]).unwrap_or(0);
            match (v.iter().sum::<u32>(), k) {
                // Too small to have a piece of its own.
                (0, _) => near(&last.stands[n]).map_or(0, |k| k as u8 + 1),
                _ => k as u8,
            }
        });
        let shards = shards.collect();
        let shards: Vec<u8> = shards;
        // From the middle outwards each lies where so much ice as is below it has room.
        let mut piles = vec![1.0f32; all];
        let mut small = vec![1.0f32; n];
        for (k, m) in moons.iter().enumerate() {
            let ball =
                self.meeting.wide[0] * (m.share * self.meeting.all() / self.meeting.gm[0]).cbrt();
            let mut own: Vec<(f64, f64, usize)> = (0..all)
                .filter(|&i| shards[i] as usize == k + 1)
                .map(|i| {
                    let s = &last.stands[i];
                    let wide = self.shard(i).radius * f64::from(s.left);
                    (s.x.as_dvec3().distance(m.x), wide.powi(3), i)
                })
                .collect();
            own.sort_by(|a, b| a.0.total_cmp(&b.0));
            let much: f64 = own.iter().map(|o| o.1).sum();
            let mut below = 0.0;
            for (far, wide, i) in own {
                let part = (below + 0.5 * wide) / much.max(1e-12);
                below += wide;
                piles[i] = (0.94 * ball * part.cbrt() / far.max(1e-6)).min(1.0) as f32;
            }
            let mut own: Vec<(f32, u32)> = (m.pieces.iter())
                .map(|&i| (s.x[i as usize].distance(m.x.as_vec3()), i))
                .collect();
            own.sort_by(|a, b| a.0.total_cmp(&b.0));
            let much = own.len() as f64;
            for (j, (far, i)) in own.into_iter().enumerate() {
                let part = ((j as f64 + 0.5) / much).cbrt();
                small[i as usize] = (ball * part / f64::from(far).max(1e-6)).min(1.0) as f32;
            }
        }
        let pieces = (0..n).map(|i| {
            let [x, v] = last.pieces[i];
            match to[i] {
                0 => [x, v],
                k => {
                    let own = x.truncate() - moons[k as usize - 1].x.as_vec3();
                    let number = v.w + (NUMBERS * u32::from(k)) as f32;
                    [own.extend(x.w), Vec4::new(small[i], 0.0, 0.0, number)]
                }
            }
        });
        let pieces = pieces.collect();
        Rest {
            time: last.time,
            moons,
            shards,
            pieces,
            spins: self.follow.iter().flat_map(|f| f.spins()).collect(),
            piles,
        }
    }

    fn shard(&self, n: usize) -> &Shard {
        match n.checked_sub(self.shards[0].len()) {
            Some(k) => &self.shards[1][k],
            None => &self.shards[0][n],
        }
    }
}

impl Course {
    pub fn take(&mut self, news: News) {
        match news {
            News::Moment(m) => self.moments.push(m),
            News::Apart(a) => self.apart = Some(a),
            News::Rest(r) => self.rest = Some(r),
        }
    }

    /// The last time it can be asked for while the run goes on.
    pub fn ready(&self) -> f64 {
        match self.rest {
            Some(_) => f64::INFINITY,
            None => self.moments.last().map_or(0.0, |m| m.time),
        }
    }

    /// What is a moon again, as soon as that is known: how much of all mass, where from the
    /// planet and how fast, `time` after the pieces began.
    pub fn moons(&self, time: f64) -> Option<Vec<(f64, DVec3, DVec3)>> {
        let a = self.apart.as_ref()?;
        let (r, v) = self.middle(a.time);
        let one = |m: &Remnant| {
            let (r, v) = fly(r + m.x, v + m.v, time - a.time);
            (m.share, r, v)
        };
        Some(a.moons.iter().map(one).collect())
    }

    /// The middle of both, from the planet, `time` after they began, and its speed.
    pub fn middle(&self, time: f64) -> (DVec3, DVec3) {
        middle(&self.meeting, time)
    }

    /// A lump that is a moon again, `time` after they began: from the planet.
    pub fn moon(&self, k: usize, time: f64) -> Option<(f64, DVec3, DVec3)> {
        let rest = self.rest.as_ref()?;
        let m = rest.moons.get(k)?;
        let (r, v) = self.middle(rest.time);
        let (r, v) = fly(r + m.x, v + m.v, time - rest.time);
        Some((m.share * self.meeting.all(), r, v))
    }

    /// Everything `time` after they began. `moons`: where those that are moons again are by
    /// then, if somebody else knows better.
    pub fn at(&self, time: f64, moons: [Option<DVec3>; MOONS]) -> Option<Now<'_>> {
        let first = self.moments.first()?;
        if let Some(rest) = self.rest.as_ref().filter(|r| time > r.time) {
            let last = self.moments.last()?;
            let dt = time - rest.time;
            let (r, v) = self.middle(rest.time);
            let own: Vec<(DVec3, Quat, DVec3)> = (0..rest.moons.len())
                .map(|k| {
                    let m = &rest.moons[k];
                    let x = moons[k].unwrap_or_else(|| self.moon(k, time).expect("there").1);
                    let turn = DQuat::from_scaled_axis(m.spin * dt);
                    (x, turn.as_quat(), m.x)
                })
                .collect();
            let turns = &rest.spins;
            let one = |n: usize| {
                let s = &last.stands[n];
                match rest.shards[n] {
                    0 => {
                        let (x, v) = fly(r + s.x.as_dvec3(), v + s.v.as_dvec3(), dt);
                        let turn = DQuat::from_scaled_axis(turns[n] * dt).as_quat();
                        Stand {
                            x: x.as_vec3(),
                            v: v.as_vec3(),
                            by: Mat3::from_quat(turn) * s.by,
                            ..*s
                        }
                    }
                    k => {
                        let (x, turn, from) = own[k as usize - 1];
                        let falls = fallen(dt) as f32;
                        let nearer = 1.0 + (rest.piles[n] - 1.0) * falls;
                        let off = turn * (s.x - from.as_vec3()) * nearer;
                        // Blocks lie close, with small stuff between them.
                        let more = if s.left > 0.2 { 1.02 - s.left } else { 0.0 };
                        Stand {
                            x: x.as_vec3() + off,
                            v: Vec3::ZERO,
                            by: Mat3::from_quat(turn) * s.by,
                            left: s.left + more.max(0.0) * falls,
                            ..*s
                        }
                    }
                }
            };
            return Some(Now {
                stands: (0..last.stands.len()).map(one).collect(),
                between: [last; 2],
                part: 0.0,
                middle: [self.middle(time).0; 2],
                alone: Some(dt),
            });
        }
        let time = time.max(first.time);
        let k = self.moments.partition_point(|m| m.time <= time).max(1);
        let from = &self.moments[k - 1];
        let to = self.moments.get(k).unwrap_or(from);
        let dt = to.time - from.time;
        let part = if dt > 0.0 {
            (time - from.time) / dt
        } else {
            0.0
        };
        let middle = self.middle(time).0;
        let stands = (from.stands.iter().zip(&to.stands)).map(|(a, b)| {
            let s = a.to(b, part as f32, dt as f32);
            Stand {
                x: s.x + middle.as_vec3(),
                ..s
            }
        });
        Some(Now {
            stands: stands.collect(),
            between: [from, to],
            part,
            middle: [self.middle(from.time).0, self.middle(to.time).0],
            alone: None,
        })
    }

    /// How far a moon is a heap again by then.
    pub fn fallen(&self, time: f64) -> f64 {
        self.rest.as_ref().map_or(0.0, |r| fallen(time - r.time))
    }

    /// How a moon has turned that was a lump at the end.
    pub fn turned(&self, k: usize, time: f64) -> Quat {
        let spin = self
            .rest
            .as_ref()
            .and_then(|r| r.moons.get(k).map(|m| (m.spin, r.time)));
        spin.map_or(Quat::IDENTITY, |(s, t)| {
            DQuat::from_scaled_axis(s * (time - t)).as_quat()
        })
    }
}

/// The middle of these pieces, its speed, and how they turn about it.
fn together(s: &Still, own: &[u32]) -> (DVec3, DVec3, DVec3) {
    let mean = |of: &[Vec3]| {
        own.iter()
            .map(|&i| of[i as usize].as_dvec3())
            .sum::<DVec3>()
            / own.len() as f64
    };
    let (x, v) = (mean(&s.x), mean(&s.v));
    let mut turn = DVec3::ZERO;
    let mut heavy = DMat3::ZERO;
    for &i in own {
        let i = i as usize;
        let d = s.x[i].as_dvec3() - x;
        turn += d.cross(s.v[i].as_dvec3() - v);
        heavy += DMat3::from_diagonal(DVec3::splat(d.length_squared()))
            - DMat3::from_cols(d * d.x, d * d.y, d * d.z);
    }
    (x, v, heavy.inverse() * turn)
}

/// The most pieces of those that are `free` that hold together by their own weight. It is
/// looked for among what each of the two moons brought (`mine`: which one a piece is from) and
/// among all, and then left out what is too fast to stay, until nothing changes: from the
/// densest place outwards one would stop at a part. `pull`: GM of one piece, as large as the
/// crash is shown.
pub fn held(s: &Still, free: &[bool], mine: &[bool], pull: f64) -> Vec<u32> {
    let all: Vec<usize> = (0..s.x.len()).filter(|&i| free[i]).collect();
    let of = |k: bool| all.iter().copied().filter(|&i| mine[i] == k).collect();
    let starts: [Vec<usize>; 3] = [of(true), of(false), all.clone()];
    let ends = starts.map(|start| shrunk(s, &all, start, pull));
    let most = ends.into_iter().max_by_key(Vec::len).unwrap_or_default();
    most.into_iter().map(|i| i as u32).collect()
}

fn shrunk(s: &Still, all: &[usize], mut own: Vec<usize>, pull: f64) -> Vec<usize> {
    let mut inside = vec![false; s.x.len()];
    for _ in 0..80 {
        let n = own.len();
        if n < 8 {
            return vec![];
        }
        // Around the middle one, not the mean: what flies far away has no say.
        let middle = |f: fn(&Vec3) -> f32, of: &[Vec3]| {
            let mut x: Vec<f32> = own.iter().map(|&i| f(&of[i])).collect();
            *x.select_nth_unstable_by(n / 2, f32::total_cmp).1
        };
        let at = |of: &[Vec3]| {
            let [x, y, z] = [|v: &Vec3| v.x, |v: &Vec3| v.y, |v: &Vec3| v.z].map(|f| middle(f, of));
            DVec3::new(x.into(), y.into(), z.into())
        };
        let (x, v) = (at(&s.x), at(&s.v));
        let mut far: Vec<(f64, usize)> = (all.iter())
            .map(|&i| (s.x[i].as_dvec3().distance(x), i))
            .collect();
        far.sort_by(|a, b| a.0.total_cmp(&b.0));
        inside.fill(false);
        own.iter().for_each(|&i| inside[i] = true);
        own.clear();
        // The pull of what lies farther out counts too: as of shells.
        let mut beyond: f64 = (far.iter().filter(|f| inside[f.1]))
            .map(|f| 1.0 / f.0.max(1e-4))
            .sum();
        let mut within = 0.0;
        for (r, i) in far {
            if inside[i] {
                beyond -= 1.0 / r.max(1e-4);
            }
            let deep = pull * (within / r.max(1e-4) + beyond.max(0.0));
            if 0.5 * s.v[i].as_dvec3().distance_squared(v) < deep {
                own.push(i);
            }
            within += f64::from(u8::from(inside[i]));
        }
        if own.len().abs_diff(n) < 2 {
            break;
        }
    }
    own
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shards::Chance;

    /// Two moons that have gone through each other: of each a fifth is loose and flies off.
    fn run() -> (Course, Vec<Still>) {
        let meeting = Meeting {
            gm: [1e-5; 2],
            wide: [0.022; 2],
            r: [DVec3::new(0.70, -0.01, 0.0), DVec3::new(0.66, 0.01, 0.0)],
            v: [DVec3::new(0.0, 1.17, 0.0), DVec3::new(0.35, 1.12, 0.0)],
        };
        let (middle, drift) = meeting.middle();
        let mut chance = Chance::new(5);
        let n = 3000;
        let mut first = Still::default();
        for i in 0..n {
            let k = i % 2;
            let off = chance.way() * chance.next().cbrt() * meeting.wide[k];
            let mut v = meeting.v[k] - drift;
            if i % 10 < 2 {
                v += chance.way() * 0.12;
            }
            first.x.push((meeting.r[k] - middle + off).as_vec3());
            first.v.push(v.as_vec3());
            first.heat.push(0.0);
        }
        let mut stills = vec![];
        for k in 0..40 {
            let time = 0.02 * f64::from(k);
            let x = first.x.iter().zip(&first.v);
            stills.push(Still {
                time,
                x: x.map(|(x, v)| *x + *v * time as f32).collect(),
                ..first.clone()
            });
        }
        let units = Units::new(0.127);
        let turned = [DQuat::IDENTITY; 2];
        let (mut maker, mut course) = Maker::new(meeting, units, &stills[0], turned, 1);
        for s in &stills {
            maker
                .push(s.clone())
                .into_iter()
                .for_each(|n| course.take(n));
        }
        let rest = maker.end(course.moments.last().unwrap());
        course.take(News::Rest(rest));
        (course, stills)
    }

    /// Mass, momentum and angular momentum of everything, from the planet.
    fn sums(course: &Course, m: &Moment) -> (DVec3, DVec3) {
        let (r, v) = course.middle(m.time);
        let n = m.pieces.len() as f64;
        let mut all = (DVec3::ZERO, DVec3::ZERO);
        for [x, w] in &m.pieces {
            let (x, w) = (r + x.truncate().as_dvec3(), v + w.truncate().as_dvec3());
            all.0 += w / n;
            all.1 += x.cross(w) / n;
        }
        all
    }

    /// What goes back to the ring as moons, and the loose pieces, are together what the two
    /// moons were; and the planet's pull does not change how they turn about it.
    #[test]
    fn what_is_left_is_what_there_was() {
        let (course, _) = run();
        let rest = course.rest.as_ref().unwrap();
        let shares: Vec<f64> = rest.moons.iter().map(|m| m.share).collect();
        assert!(
            shares.iter().all(|s| (0.38..0.43).contains(s)),
            "{shares:?}"
        );
        let told = |t: f64| course.moments.iter().find(|m| m.time >= t).unwrap();
        let apart = told(course.meeting.before() + APART);
        let (push, turn) = sums(&course, apart);
        // The lumps as one body each, and the rest one by one.
        let n = apart.pieces.len() as f64;
        let mut lost = (DVec3::ZERO, DVec3::ZERO, 0.0);
        let (r, v) = course.middle(apart.time);
        for (i, [x, w]) in apart.pieces.iter().enumerate() {
            if !rest.moons.iter().any(|m| m.pieces.contains(&(i as u32))) {
                let (x, w) = (r + x.truncate().as_dvec3(), v + w.truncate().as_dvec3());
                lost.0 += w / n;
                lost.1 += x.cross(w) / n;
                lost.2 += 1.0 / n;
            }
        }
        for (share, x, w) in course.moons(apart.time).unwrap() {
            lost.0 += w * share;
            lost.1 += x.cross(w) * share;
            lost.2 += share;
        }
        assert!((lost.2 - 1.0).abs() < 1e-9);
        assert!((lost.0 - push).length() < 1e-4 * push.length());
        assert!((lost.1 - turn).length() < 5e-3 * turn.length());
        let (_, late) = sums(&course, course.moments.last().unwrap());
        assert!(
            (late - turn).length() < 5e-3 * turn.length(),
            "{late} {turn}"
        );
    }

    /// However time goes, also back, nothing jumps: not from moment to moment, not when all
    /// goes its own way, and not when the run is over.
    #[test]
    fn nothing_jumps() {
        let (course, _) = run();
        let end = course.rest.as_ref().unwrap().time;
        let at = |t: f64| course.at(t, [None; 2]).unwrap().stands;
        let mut times: Vec<f64> = course.moments.iter().map(|m| m.time).collect();
        times.extend([end, end + 0.5, end + FALLS]);
        for t in times.into_iter().skip(1) {
            let (a, b) = (at(t - 1e-6), at(t + 1e-6));
            let far = a.iter().zip(&b).map(|(a, b)| a.x.distance(b.x));
            let far = far.fold(0.0, f32::max);
            // Two times what the fastest goes in that time, and what an f32 cannot tell.
            assert!(far < 1e-5, "{far} at {t}");
        }
        assert_eq!(at(0.31), at(0.31));
    }
}
