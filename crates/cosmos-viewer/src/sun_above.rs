//! Where the loops and clouds above a star's surface are (`sun.rs` draws them).
//! Loops follow the lines of the field of the star's spots, and clouds hang over
//! its dark threads. Both are worked out once for a star, from its spots alone,
//! so they are the same every time.

use super::shape::{askew, hash, noise, thread};
use super::{AGE, Spot, Star};
use glam::{DVec3, Vec3};

/// As in `shaders/cosmos-sun/src/above.rs`.
pub const LOOP_POINTS: usize = 64;
pub const CLOUD_POINTS: usize = 96;
pub const SHEETS: u32 = 6;

/// Bundles that start at a large spot, and threads of a bundle.
const BUNDLES: i32 = 26;
const BUNDLE: i32 = 16;

/// Everything that hangs above a star, packed for the shaders.
#[derive(Default)]
pub struct Above {
    /// Threads of loops: [`LOOP_POINTS`] places each with the way to them, and
    /// two rows of numbers each. Bright bundles come first.
    pub points: Vec<[f32; 4]>,
    pub threads: Vec<[f32; 4]>,
    pub groups: Vec<Group>,
    /// Clouds: two rows for each of [`CLOUD_POINTS`] places.
    pub paths: Vec<[f32; 4]>,
}

/// The loops of a group of spots.
#[derive(Clone, Debug)]
pub struct Group {
    pub threads: std::ops::Range<u32>,
    /// Where some of them are highest.
    tops: Vec<DVec3>,
}

impl Group {
    /// Whether any of it may be seen from `eye` past a star of radius `r`.
    pub fn seen(&self, eye: DVec3, r: f64) -> bool {
        self.tops.iter().any(|p| {
            let to = *p - eye;
            let along = -eye.dot(to) / to.length_squared();
            // The middle of the star is behind it, or it is seen beside the star.
            along > 1.0 || along < 0.0 || (eye + to * along).length() > 0.985 * r
        })
    }
}

impl Above {
    pub fn of(star: &Star) -> Self {
        Self::with(star, BUNDLES, BUNDLE)
    }

    /// With so many bundles from each large spot, and so many threads in one.
    /// More than usual are for the grade "Extreme", where some of them carry
    /// drops that fall.
    pub fn with(star: &Star, bundles: i32, each: i32) -> Self {
        let mut above = Self::default();
        if star.wind {
            return above;
        }
        above.loops(star, bundles, each);
        above.clouds(star);
        above
    }

    pub fn cloud_count(&self) -> u32 {
        (self.paths.len() / 2 / CLOUD_POINTS) as u32
    }

    fn loops(&mut self, star: &Star, bundles: i32, each: i32) {
        let big: Vec<(usize, &Spot)> = (star.spots.iter().enumerate())
            .filter(|(_, s)| s.whole > 1.8 * s.umbra)
            .collect();
        // A few at a time: the player's other work goes on.
        let next = std::sync::atomic::AtomicUsize::new(0);
        let made = std::sync::Mutex::new(Vec::new());
        std::thread::scope(|s| {
            for _ in 0..3 {
                s.spawn(|| {
                    loop {
                        let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some((i, spot)) = big.get(k) else { return };
                        let own: Vec<_> = (0..bundles * each)
                            .filter_map(|j| Some(((*i, j), one_loop(star, *i, spot, j, each)?)))
                            .collect();
                        made.lock().expect("no panic").extend(own);
                    }
                });
            }
        });
        let mut made = made.into_inner().expect("no panic");
        // The same order every time: by group, and in a group those first that
        // stay on a slow card.
        made.sort_by_key(|((i, j), _)| (star.spots[*i].group, j % each, *i, *j));
        let mut last = None;
        for ((i, _), (points, rows)) in made {
            let n = (self.threads.len() / 2) as u32;
            if last != Some(star.spots[i].group) {
                last = Some(star.spots[i].group);
                let tops = vec![];
                self.groups.push(Group {
                    threads: n..n,
                    tops,
                });
            }
            let group = self.groups.last_mut().expect("just made");
            group.threads.end = n + 1;
            if n.is_multiple_of(7) {
                let place = |p: &[f32; 4]| Vec3::from_slice(p).as_dvec3();
                let top = points.iter().map(place);
                let top = top.max_by(|a, b| a.length().total_cmp(&b.length()));
                group.tops.push(top.expect("there are points"));
            }
            self.points.extend_from_slice(&points);
            self.threads.extend_from_slice(&rows);
        }
    }

    fn clouds(&mut self, star: &Star) {
        let r = star.radius as f32;
        for path in threads_of(star) {
            let long = length(&path);
            let step = long / (CLOUD_POINTS - 1) as f32;
            let places = evenly(&path, CLOUD_POINTS);
            // How high it is: 25 to 60 Mm on the Sun, less at both ends.
            let own = self.paths.len() as i32;
            let most = star.tall as f32 * (26.0 + 34.0 * hash(own, 3, 81).powi(2));
            for (i, p) in places.iter().enumerate() {
                let on = places[(i + 1).min(CLOUD_POINTS - 1)];
                let back = places[i.saturating_sub(1)];
                let up = *p / r;
                let side = (on - back)
                    .cross(up)
                    .normalize_or(up.any_orthonormal_vector());
                let way = i as f32 * step;
                let end = way.min(long - way) / (28.0 * star.scale as f32);
                let humps = 0.80 + 0.35 * noise(askew(*p / (48.0 * star.scale as f32)), 2);
                let tall = most * end.clamp(0.0, 1.0).sqrt() * humps;
                self.paths.push([p.x, p.y, p.z, way]);
                self.paths.push([side.x, side.y, side.z, tall]);
            }
        }
    }
}

type Loop = ([[f32; 4]; LOOP_POINTS], [[f32; 4]; 2]);

/// The `j`-th thread that starts at a large spot, if it comes down again.
fn one_loop(star: &Star, i: usize, spot: &Spot, j: i32, each: i32) -> Option<Loop> {
    let (r, scale) = (star.radius, star.scale);
    let own = |k: i32| f64::from(hash(i as i32, j, 40 + k));
    let all = |k: i32| f64::from(hash(i as i32, j / each, 90 + k));
    let charges: Vec<(DVec3, f64)> = (star.spots.iter())
        .filter(|s| s.group == spot.group)
        .map(|s| (s.at * (1.0 - 1.1 * s.umbra / r), s.sign * s.umbra * s.umbra))
        .collect();
    let field = |p: DVec3| -> DVec3 {
        let one = |(at, q): &(DVec3, f64)| {
            let d = p - *at;
            d * (q / d.length().powi(3))
        };
        charges.iter().map(one).sum()
    };
    let up = spot.at.normalize();
    let east = DVec3::Z.cross(up).normalize();
    let north = up.cross(east);
    let (sn, cs) = (std::f64::consts::TAU * all(0)).sin_cos();
    let out = spot.whole * (0.30 + 0.95 * all(1).sqrt());
    let spread = 0.16 * spot.whole;
    let e = out * cs + spread * (own(0) - 0.5);
    let n = out * sn + spread * (own(1) - 0.5);
    let start = (spot.at + east * e + north * n).normalize() * (r + 0.3 * scale);
    // Along or against the field, whichever leads out.
    let sense = field(start).dot(up).signum();
    let mut p = start;
    let mut path = vec![p.as_vec3()];
    let most = 620.0 * scale;
    let mut long = 0.0;
    loop {
        // Short steps where the field turns fast.
        let near = (charges.iter())
            .map(|(at, _)| p.distance(*at))
            .fold(f64::MAX, f64::min);
        let step = (0.12 * near).clamp(0.5 * scale, 4.0 * scale);
        let way = |p: DVec3| field(p).normalize() * sense;
        let half = way(p + way(p) * (0.5 * step));
        p += half * step;
        long += step;
        if p.length() < r {
            break;
        }
        path.push(p.as_vec3());
        if long > most || p.length() > 1.4 * r {
            return None;
        }
    }
    let long = length(&path);
    let bright = (0.05 + 1.1 * all(2).powi(4)) * (0.3 + 1.4 * own(2));
    let x = ((f64::from(long) / scale - 10.0) / 20.0).clamp(0.0, 1.0);
    let bright = bright * x * x * (3.0 - 2.0 * x);
    if path.len() < 4 || bright < 1e-3 {
        return None;
    }
    let step = long / (LOOP_POINTS - 1) as f32;
    let places = evenly(&path, LOOP_POINTS);
    let points = std::array::from_fn(|k| {
        let p = places[k];
        [p.x, p.y, p.z, k as f32 * step]
    });
    let hot = 0.35 + 0.65 * all(3);
    // How fast it swings, by its length, as `sun_swing.rs` has it: whole swings in [`AGE`].
    let takes = (1.08 * f64::from(long) / scale / 60.0).clamp(1.2, 10.0);
    let swing = std::f64::consts::TAU * (AGE / takes).round() / AGE;
    // Gas cools and falls in every other bundle.
    let rain = match each > BUNDLE && all(5) > 0.45 {
        true => 0.25 + 0.75 * own(4),
        false => 0.0,
    };
    // The same light, shared by more threads.
    let bright = bright * f64::from(BUNDLE) / f64::from(each);
    let rows = [
        [bright as f32, own(3) as f32, long, hot as f32],
        [all(4) as f32, swing as f32, spot.group as f32, rain as f32],
    ];
    Some((points, rows))
}

fn length(path: &[Vec3]) -> f32 {
    path.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// `n` places along a path, equally far apart.
fn evenly(path: &[Vec3], n: usize) -> Vec<Vec3> {
    let step = length(path) / (n - 1) as f32;
    let mut out = Vec::with_capacity(n);
    let (mut k, mut done) = (0, 0.0);
    for i in 0..n {
        let want = i as f32 * step;
        loop {
            let one = path[k].distance(path[k + 1]);
            if want <= done + one || k + 2 == path.len() {
                let t = ((want - done) / one.max(1e-9)).clamp(0.0, 1.0);
                out.push(path[k].lerp(path[k + 1], t));
                break;
            }
            done += one;
            k += 1;
        }
    }
    out
}

/// The dark threads that the map has, as paths along the ground.
fn threads_of(star: &Star) -> Vec<Vec<Vec3>> {
    let (r, scale) = (star.radius as f32, star.scale as f32);
    let at = |p: Vec3| thread(p, scale, star.shift, |q| noise(askew(q), 0));
    // How the first number changes along the ground.
    let slope = |p: Vec3| {
        let e = 0.6 * scale;
        let d = |v: Vec3| at(p + v * e).0 - at(p - v * e).0;
        let g = Vec3::new(d(Vec3::X), d(Vec3::Y), d(Vec3::Z)) / (2.0 * e);
        let up = p / r;
        g - up * g.dot(up)
    };
    // Back onto the middle of the thread.
    let settle = |mut p: Vec3| {
        for _ in 0..3 {
            let g = slope(p);
            let by = at(p).0 / g.length_squared().max(1e-9);
            p = (p - g * by.clamp(-4e3, 4e3)).normalize() * r;
        }
        p
    };
    let step = 2.5 * scale;
    let mut found: Vec<Vec<Vec3>> = Vec::new();
    let taken = |found: &[Vec<Vec3>], p: Vec3, reach: f32| {
        (found.iter().flatten()).any(|q| q.distance_squared(p) < reach * reach)
    };
    const SEEDS: i32 = 6000;
    for i in 0..SEEDS {
        // Spread evenly over the star.
        let z = 1.0 - 2.0 * (i as f32 + 0.5) / SEEDS as f32;
        let a = i as f32 * 2.399_963;
        let flat = (1.0 - z * z).sqrt();
        let p = Vec3::new(flat * a.cos(), flat * a.sin(), z) * r;
        let (line, most) = at(p);
        if most < 0.6 || line.abs() > 0.04 {
            continue;
        }
        let p = settle(p);
        if at(p).0.abs() > 4e-3 || taken(&found, p, 22.0 * scale) {
            continue;
        }
        let mut sides = [Vec::new(), Vec::new()];
        for (side, sense) in sides.iter_mut().zip([1.0f32, -1.0]) {
            let mut q = p;
            let mut before = (p / r).cross(slope(p)).normalize_or_zero() * sense;
            for _ in 0..120 {
                let way = (q / r).cross(slope(q)).normalize_or_zero();
                let way = way * way.dot(before).signum();
                let next = settle(q + way * step);
                let gone = next - q;
                let turned = gone.normalize_or_zero().dot(before);
                if at(next).1 < 0.05 || gone.length() > 2.5 * step || turned < 0.2 {
                    break;
                }
                before = gone.normalize_or_zero();
                q = next;
                side.push(q);
            }
        }
        let [ahead, mut path] = sides;
        path.reverse();
        path.push(p);
        path.extend(ahead);
        if path.len() > 3 && length(&path) > 45.0 * scale {
            found.push(path);
        }
    }
    found
}
