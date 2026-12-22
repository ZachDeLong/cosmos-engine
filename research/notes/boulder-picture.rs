// Exploratory: draws a state that `boulder throw ... shots=... out=...` wrote, close to the look of the game's ring
// patch (its colours, light and camera come from shaders/cosmos-patch), but by following rays on the processor. No
// dependencies:
//   rustc -O -C target-cpu=native --edition 2024 research/notes/boulder-picture.rs -o DIR/picture
//   DIR/picture FILE OUT.ppm key=value ...
// Keys: width, height, yaw, pitch, distance (radii), at=X,Y,Z (what the camera looks at; from the boulder with
// follow=1), samples (along one side of a pixel), threads, hill, exposure, hide=1 (no boulder), aim=1 (its path).
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default)]
struct V(f64, f64, f64);
impl Add for V { type Output = V; fn add(self, o: V) -> V { V(self.0 + o.0, self.1 + o.1, self.2 + o.2) } }
impl Sub for V { type Output = V; fn sub(self, o: V) -> V { V(self.0 - o.0, self.1 - o.1, self.2 - o.2) } }
impl Mul<f64> for V { type Output = V; fn mul(self, k: f64) -> V { V(self.0 * k, self.1 * k, self.2 * k) } }
impl Mul for V { type Output = V; fn mul(self, o: V) -> V { V(self.0 * o.0, self.1 * o.1, self.2 * o.2) } }
impl V {
    fn dot(self, o: V) -> f64 { self.0 * o.0 + self.1 * o.1 + self.2 * o.2 }
    fn cross(self, o: V) -> V { V(self.1 * o.2 - self.2 * o.1, self.2 * o.0 - self.0 * o.2, self.0 * o.1 - self.1 * o.0) }
    fn unit(self) -> V { self * (1.0 / self.dot(self).sqrt()) }
}

fn mix(a: V, b: V, t: f64) -> V { a + (b - a) * t }
fn smooth(a: f64, b: f64, x: f64) -> f64 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn hash(mut h: u32) -> f64 {
    h = (h ^ (h >> 16)).wrapping_mul(0x45d9_f3b5);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f64 / 16_777_216.0
}
fn noise(p: V) -> f64 {
    let f = V(p.0.floor(), p.1.floor(), p.2.floor());
    let t = p - f;
    let t = V(t.0 * t.0 * (3.0 - 2.0 * t.0), t.1 * t.1 * (3.0 - 2.0 * t.1), t.2 * t.2 * (3.0 - 2.0 * t.2));
    let (x, y, z) = (f.0 as i32, f.1 as i32, f.2 as i32);
    let h = |x: i32, y: i32, z: i32| hash((x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (z as u32).wrapping_mul(0xcb1a_b31f));
    let edge = |dy: i32, dz: i32| { let a = h(x, y + dy, z + dz); a + (h(x + 1, y + dy, z + dz) - a) * t.0 };
    let near = edge(0, 0) + (edge(1, 0) - edge(0, 0)) * t.1;
    let far = edge(0, 1) + (edge(1, 1) - edge(0, 1)) * t.1;
    near + (far - near) * t.2
}
fn ice(number: u32) -> V {
    let a = hash(number.wrapping_mul(2) + 1);
    let b = hash(number.wrapping_mul(7).wrapping_add(0x5bd1));
    let pale = mix(V(0.55, 0.74, 0.95), V(0.93, 0.95, 0.96), a.sqrt());
    mix(pale, V(0.86, 0.66, 0.46), 0.8 * smooth(0.80, 1.0, b)) * (0.70 + 0.35 * hash(number.wrapping_mul(13).wrapping_add(0x71)))
}

/// Particles by square cells of the patch, each in every cell it reaches into.
struct Grid { cells: usize, start: Vec<u32>, list: Vec<u32>, low: f64, high: f64 }
struct Scene { size: f64, slid: f64, x: Vec<V>, layer: Grid, spray: Grid, ball: V, r: f64, sun: V, planet: V, away: f64 }

const LAYER: f64 = 9.0;

impl Grid {
    fn new(x: &[V], size: f64, slid: f64, wide: f64, keep: impl Fn(&V) -> bool) -> Grid {
        let cells = ((size / wide) as usize).max(3);
        let c = size / cells as f64;
        let mut all: Vec<Vec<u32>> = vec![Vec::new(); cells * cells];
        let (mut low, mut high) = (0.0f64, 0.0f64);
        for (i, p) in x.iter().enumerate().filter(|(_, p)| keep(p)) {
            (low, high) = (low.min(p.2 - 1.0), high.max(p.2 + 1.0));
            for a in ((p.0 - 1.0) / c).floor() as i64..=((p.0 + 1.0) / c).floor() as i64 {
                // Past the inner or outer edge the cells have slid along.
                let k = (a as f64 / cells as f64).floor();
                let y = p.1 + k * slid;
                for b in ((y - 1.0) / c).floor() as i64..=((y + 1.0) / c).floor() as i64 {
                    let cell = &mut all[a.rem_euclid(cells as i64) as usize * cells + b.rem_euclid(cells as i64) as usize];
                    if !cell.contains(&(i as u32)) { cell.push(i as u32); }
                }
            }
        }
        let (mut start, mut list) = (vec![0], Vec::new());
        for a in all { list.extend(a); start.push(list.len() as u32); }
        Grid { cells, start, list, low, high }
    }
}

impl Scene {
    /// The nearest image of `d`, a difference of two places.
    fn near(&self, d: V) -> V {
        let k = (d.0 / self.size).round();
        let y = d.1 + k * self.slid;
        V(d.0 - k * self.size, y - self.size * (y / self.size).round(), d.2)
    }

    /// First particle of `g` along the ray before `t`, or any one if `any`.
    fn walk(&self, g: &Grid, from: V, dir: V, first: f64, mut t: f64, any: bool, skip: u32) -> Option<(f64, u32, V)> {
        let c = self.size / g.cells as f64;
        // The part of the ray between the lowest and the highest particle.
        let (mut a, mut b) = (first, t);
        if dir.2.abs() > 1e-12 {
            let (p, q) = ((g.low - from.2) / dir.2, (g.high - from.2) / dir.2);
            (a, b) = (a.max(p.min(q)), b.min(p.max(q)));
        } else if from.2 < g.low || from.2 > g.high { return None; }
        let mut found = None;
        while a < b {
            // The copy of the patch this piece of the ray is in, by its middle.
            let x = from.0 + dir.0 * (a + 1e-7);
            let k = (x / self.size).floor();
            let edge = if dir.0 > 1e-12 { ((k + 1.0) * self.size - from.0) / dir.0 } else if dir.0 < -1e-12 { (k * self.size - from.0) / dir.0 } else { f64::INFINITY };
            let end = b.min(edge.max(a + 1e-6));
            // In that copy's own coordinates, x from 0 to size.
            let o = V(from.0 - k * self.size, from.1 + k * self.slid, from.2);
            let at = o + dir * (a + 1e-7);
            let (mut i, mut j) = ((at.0 / c).floor() as i64, (at.1 / c).floor() as i64);
            let step = |d: f64| if d > 0.0 { 1i64 } else { -1 };
            let (si, sj) = (step(dir.0), step(dir.1));
            let next = |i: i64, s: i64, o: f64, d: f64| if d.abs() < 1e-12 { f64::INFINITY } else { ((i + (s > 0) as i64) as f64 * c - o) / d };
            loop {
                let (ti, tj) = (next(i, si, o.0, dir.0), next(j, sj, o.1, dir.1));
                let out = ti.min(tj);
                let cell = (i.clamp(0, g.cells as i64 - 1) as usize) * g.cells + j.rem_euclid(g.cells as i64) as usize;
                for &p in &g.list[g.start[cell] as usize..g.start[cell + 1] as usize] {
                    if p == skip { continue; }
                    // The image nearest to the ray's way through this cell.
                    let mid = o + dir * (0.5 * (a.max(first) + out.min(end)));
                    let d = self.near(self.x[p as usize] - mid);
                    let to = mid + d - o;
                    let along = to.dot(dir);
                    let miss = to.dot(to) - along * along;
                    if miss >= 1.0 { continue; }
                    let hit = along - (1.0 - miss).sqrt();
                    if hit > first && hit < t {
                        t = hit;
                        found = Some((t, p, (o + dir * t) - (mid + d)));
                        if any { return found; }
                    }
                }
                if t < out || out >= end { break; }
                a = out;
                if ti < tj { i += si } else { j += sj }
            }
            if t < end { break; }
            a = end;
            b = b.min(t);
        }
        found
    }

    /// The boulder's nearest image that the ray meets.
    fn boulder(&self, from: V, dir: V, first: f64, last: f64) -> Option<(f64, V)> {
        if self.r == 0.0 { return None; }
        let mut best: Option<(f64, V)> = None;
        for k in -6..=6i32 {
            for m in -6..=6i32 {
                let c = V(self.ball.0 + k as f64 * self.size, self.ball.1 - k as f64 * self.slid + m as f64 * self.size, self.ball.2);
                let to = c - from;
                let along = to.dot(dir);
                let miss = to.dot(to) - along * along;
                if miss >= self.r * self.r { continue; }
                let t = along - (self.r * self.r - miss).sqrt();
                if t > first && t < best.map_or(last, |b| b.0) { best = Some((t, (from + dir * t - c) * (1.0 / self.r))); }
            }
        }
        best
    }

    fn lit(&self, p: V, skip: u32) -> f64 {
        let blocked = self.boulder(p, self.sun, 1e-3, 1e4).is_some()
            || self.walk(&self.layer, p, self.sun, 1e-3, 1e4, true, skip).is_some()
            || self.walk(&self.spray, p, self.sun, 1e-3, 1e4, true, skip).is_some();
        if blocked { 0.0 } else { 1.0 }
    }

    /// Share of the light from all around that gets past the neighbours to `p`, the point `out` of a sphere.
    fn open(&self, p: V, out: V, skip: u32) -> f64 {
        let g = &self.layer;
        let c = self.size / g.cells as f64;
        let k = (p.0 / self.size).floor();
        let (x, y) = (p.0 - k * self.size, p.1 + k * self.slid);
        let mut open = 1.0;
        let mut seen: [u32; 64] = [u32::MAX; 64];
        let mut many = 0;
        for a in -1..=1i64 {
            for b in -1..=1i64 {
                let i = (x / c).floor() as i64 + a;
                let side = (i as f64 / g.cells as f64).floor();
                let j = ((y + side * self.slid) / c).floor() as i64 + b;
                let cell = i.rem_euclid(g.cells as i64) as usize * g.cells + j.rem_euclid(g.cells as i64) as usize;
                for &q in &g.list[g.start[cell] as usize..g.start[cell + 1] as usize] {
                    if q == skip || seen[..many].contains(&q) { continue; }
                    if many < 64 { seen[many] = q; many += 1; }
                    let d = self.near(self.x[q as usize] - p);
                    let l2 = d.dot(d).max(1.0);
                    let l = l2.sqrt();
                    let up = out.dot(d) / l;
                    let sink = ((up * l + 1.0) * 0.5).clamp(0.0, 1.0);
                    let block = (up.max(0.0) + 0.25 * sink).clamp(0.0, 1.0) / l2;
                    open *= 1.0 - 0.85 * block.min(1.0) * sink;
                }
            }
        }
        if self.r > 0.0 && skip != u32::MAX - 1 {
            let d = self.near(self.ball - p);
            let l2 = d.dot(d).max(self.r * self.r);
            let up = out.dot(d) / l2.sqrt();
            open *= 1.0 - 0.9 * (up.max(0.0) * self.r * self.r / l2).min(1.0);
        }
        open
    }

    fn light(&self, base: V, round: V, n: V, eye: V, lit: f64, open: f64) -> V {
        let clamp = |x: f64| x.clamp(0.0, 1.0);
        let glow = 0.30; // how much light the planet gives, as in the game
        let day = n.dot(self.sun).max(0.0) * smooth(-0.02, 0.30, round.dot(self.sun)) * lit;
        let half = (self.sun + eye).unit();
        let edge = (1.0 - clamp(n.dot(eye))).powi(3);
        let glint = clamp(n.dot(half));
        let glint = 0.16 * glint.powf(18.0) + 0.9 * glint.powf(160.0);
        let warm = V(1.0, 0.70, 0.42);
        let from_planet = clamp(0.35 + 0.65 * n.dot(self.planet));
        let glow_in = warm * (0.75 * glow * from_planet * from_planet);
        let sky = V(0.012, 0.018, 0.030) * (0.55 + 0.55 * n.2);
        let against = clamp(-eye.dot(self.sun));
        let through = 0.55 * edge * against * against * lit;
        let behind = clamp(-eye.dot(self.planet));
        let direct = V(1.0, 0.955, 0.88) * (2.5 * day * (0.35 + 0.65 * open));
        base * (direct + (glow_in + sky) * (open * open)) + V(1.0, 0.97, 0.92) * (glint * day * open * 1.4)
            + V(0.70, 0.86, 1.0) * through + warm * (0.45 * glow * edge * behind * open)
    }

    /// The planet, as large as it looks from here, and a dark sky with a few stars.
    fn backdrop(&self, dir: V) -> V {
        let c = self.planet * self.away;
        let along = c.dot(dir);
        let miss = c.dot(c) - along * along;
        if along > 0.0 && miss < 1.0 {
            let n = dir * (along - (1.0 - miss).sqrt()) - c;
            let band = 0.5 + 0.5 * (n.2 * 23.0 + 2.0 * noise(V(n.2 * 9.0, 0.3, 1.7))).sin();
            let colour = mix(V(0.72, 0.60, 0.43), V(0.88, 0.79, 0.62), band);
            let day = smooth(-0.08, 0.5, n.dot(self.sun));
            return colour * (0.45 * day) + V(0.10, 0.14, 0.22) * (0.10 * (1.0 - (1.0 - miss).sqrt()).powi(3));
        }
        let q = V((dir.0 * 260.0).floor(), (dir.1 * 260.0).floor(), (dir.2 * 260.0).floor());
        let star = hash((q.0 as i32 as u32).wrapping_mul(0x8da6_b343) ^ (q.1 as i32 as u32).wrapping_mul(0xd816_3841) ^ (q.2 as i32 as u32).wrapping_mul(0xcb1a_b31f));
        V(0.7, 0.8, 1.0) * (if star > 0.9985 { 0.10 + 60.0 * (star - 0.9985) } else { 0.002 })
    }

    fn colour(&self, from: V, dir: V, pixel: f64) -> V {
        let mut best = self.walk(&self.layer, from, dir, 0.01, 6000.0, false, u32::MAX);
        let limit = best.map_or(6000.0, |b| b.0);
        if let Some(s) = self.walk(&self.spray, from, dir, 0.01, limit, false, u32::MAX) { best = Some(s); }
        let limit = best.map_or(6000.0, |b| b.0);
        let eye = dir * -1.0;
        if let Some((t, n)) = self.boulder(from, dir, 0.01, limit) {
            // Decoration: rock-like dents of several sizes.
            let rough = |q: V| { let q = q + V(3.1, 7.7, 1.3); 1.1 * noise(q * 1.6) + 0.55 * noise(q * 3.7) + 0.28 * noise(q * 8.1) + 0.14 * noise(q * 17.0) + 0.07 * noise(q * 37.0) };
            let e = 0.01;
            let h = rough(n);
            let slope = V(rough(n + V(e, 0.0, 0.0)) - h, rough(n + V(0.0, e, 0.0)) - h, rough(n + V(0.0, 0.0, e)) - h) * (1.0 / e);
            let slope = slope - n * slope.dot(n);
            let normal = (n - slope * 0.22).unit();
            let base = mix(V(0.42, 0.33, 0.26), V(0.74, 0.62, 0.50), smooth(0.7, 1.5, h));
            let p = from + dir * t + n * 1e-3;
            return self.light(base, n, normal, eye, self.lit(p, u32::MAX), self.open(p, n, u32::MAX - 1));
        }
        let Some((t, i, n)) = best else { return self.backdrop(dir) };
        let mut base = ice(i);
        let mut normal = n;
        let detail = smooth(5.0, 22.0, 1.0 / (t * pixel));
        if detail > 0.0 {
            let seed = V(hash(i + 11) * 40.0, hash(i + 23) * 40.0, hash(i + 37) * 40.0);
            let rough = |q: V| { let q = q + seed; noise(q * 1.7) + 0.35 * noise(q * 3.9) + 0.10 * noise(q * 10.3) };
            let e = 0.035;
            let h = rough(n);
            let slope = V(rough(n + V(e, 0.0, 0.0)) - h, rough(n + V(0.0, e, 0.0)) - h, rough(n + V(0.0, 0.0, e)) - h) * (1.0 / e);
            normal = (n - (slope - n * slope.dot(n)) * (0.15 * detail)).unit();
            base = base * (1.0 + detail * 0.40 * (h - 0.72));
        }
        let p = from + dir * t;
        let lit = if n.dot(self.sun) > -0.1 { self.lit(p, i) } else { 0.0 };
        let c = self.light(base, n, normal, eye, lit, self.open(p, n, i));
        mix(c, V(0.02, 0.02, 0.025), smooth(2500.0, 6000.0, t))
    }
}

fn tone(c: V) -> V {
    let curve = |x: f64| { let k = 1.0 + 0.5 * x.max(0.0); 1.0 - 1.0 / (k * k) };
    let l = c.dot(V(0.2126, 0.7152, 0.0722));
    mix(V(curve(c.0), curve(c.1), curve(c.2)), c * (curve(l) / l.max(1e-9)), 0.6)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mut width, mut height, mut yaw, mut pitch, mut distance, mut at) = (1280usize, 720usize, 0.52, 0.25, 200.0, V::default());
    let (mut samples, mut threads, mut hill, mut exposure, mut follow, mut hide) = (3usize, 4usize, 0.81, 1.0, false, false);
    for a in &args[2..] {
        let (k, v) = a.split_once('=').unwrap_or_else(|| panic!("expected key=value, got {a}"));
        let f = || v.parse::<f64>().unwrap_or_else(|_| panic!("bad number in {a}"));
        match k {
            "width" => width = f() as usize, "height" => height = f() as usize, "yaw" => yaw = f(), "pitch" => pitch = f(), "distance" => distance = f(),
            "at" => { let q: Vec<f64> = v.split(',').map(|q| q.parse().expect("a number")).collect(); at = V(q[0], q[1], q[2]); }
            "samples" => samples = f() as usize, "threads" => threads = f() as usize, "hill" => hill = f(), "exposure" => exposure = f(),
            "follow" => follow = f() != 0.0, "hide" => hide = f() != 0.0,
            _ => panic!("unknown key {k}"),
        }
    }
    let b = std::fs::read(&args[0]).expect("the state");
    let q: Vec<f64> = b.chunks_exact(8).map(|c| f64::from_le_bytes(c.try_into().unwrap())).collect();
    let (n, size, slid) = (q[0] as usize, q[1], q[2]);
    // Particles inside [0, size) in both directions.
    let x: Vec<V> = q[4..4 + 6 * n].chunks_exact(6).map(|r| {
        let k = (r[0] / size).floor();
        V(r[0] - k * size, (r[1] + k * slid).rem_euclid(size), r[2])
    }).collect();
    let ball = &q[4 + 6 * n..];
    let (ball, r) = if ball.len() >= 7 && !hide { (V(ball[0], ball[1], ball[2]), ball[6]) } else { (V::default(), 0.0) };
    if follow { at = at + V(ball.0, ball.1, 0.0); }
    let layer = Grid::new(&x, size, slid, 4.0, |p| p.2.abs() <= LAYER);
    let spray = Grid::new(&x, size, slid, 24.0, |p| p.2.abs() > LAYER);
    let away = 1e5 * hill / 0.82 / 60_268.0;
    let scene = Scene { size, slid, x, layer, spray, ball, r, sun: V(0.52, -0.74, 0.43).unit(), planet: V(-1.0, 0.0, 0.0), away };
    let (sy, cy) = f64::sin_cos(yaw);
    let (sp, cp) = f64::sin_cos(pitch);
    let eye = at + V(cp * cy, cp * sy, sp) * distance;
    let f = (at - eye).unit();
    let right = f.cross(V(0.0, 0.0, 1.0)).unit();
    let up = right.cross(f);
    let tan = (0.5 * 38f64.to_radians()).tan();
    let pixel = 2.0 * tan / height as f64;
    let mut out = vec![0u8; 3 * width * height];
    let rows = std::sync::Mutex::new(out.chunks_mut(3 * width).enumerate().collect::<Vec<_>>());
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let Some((row, line)) = rows.lock().unwrap().pop() else { break };
                for col in 0..width {
                    let mut sum = V::default();
                    for a in 0..samples { for b in 0..samples {
                        let u = (col as f64 + (a as f64 + 0.5) / samples as f64 - 0.5 * width as f64) * pixel;
                        let v = (0.5 * height as f64 - row as f64 - (b as f64 + 0.5) / samples as f64) * pixel;
                        sum = sum + tone(scene.colour(eye, (f + right * u + up * v).unit(), pixel) * exposure);
                    } }
                    let c = sum * (1.0 / (samples * samples) as f64);
                    for (k, q) in [c.0, c.1, c.2].into_iter().enumerate() {
                        let s = if q <= 0.0031308 { 12.92 * q } else { 1.055 * q.powf(1.0 / 2.4) - 0.055 };
                        line[3 * col + k] = (255.0 * s.clamp(0.0, 1.0) + 0.5) as u8;
                    }
                }
            });
        }
    });
    let mut file = format!("P6\n{width} {height}\n255\n").into_bytes();
    file.extend(&out);
    std::fs::write(&args[1], file).expect("the picture");
    // For labels: where some points of the plane are in the picture.
    println!("eye {eye:?} at {at:?} boulder {ball:?} r {r}");
    let show = |p: V| { let d = p - eye; let z = d.dot(f); (0.5 * width as f64 + d.dot(right) / z / pixel, 0.5 * height as f64 - d.dot(up) / z / pixel) };
    println!("boulder at pixel {:?}", show(ball));
}
