// Trial pictures of a flight to Saturn for docs/FLIGHT.md, on the processor. Not engine code. No dependencies;
// takes its noise, camera and picture from flight-sun.rs beside it.
//   rustc -O -C target-cpu=native --edition 2024 research/notes/flight-saturn.rs -o DIR/flight-saturn
//   DIR/flight-saturn belt|sunward|ice OUT.ppm WIDTH HEIGHT        a moment of the flight
//   DIR/flight-saturn seam OUT.ppm WIDTH HEIGHT [millions]         painted ring left, particles right
//   DIR/flight-saturn match [millions]                             how well the two agree, in numbers
//
// Lengths in km from Saturn's middle, z along its axis, unless a scene says otherwise. Radii and optical depths of
// the ring are NASA's (satringfact.html); its fine grooves, the moon that tears it, the belt, the planet's bands
// and every piece of ice are made up.
#![allow(dead_code)]
#[path = "flight-sun.rs"]
mod sun;
use std::f64::consts::{PI, TAU};
use sun::*;

const SATURN: f64 = 60_268.0;
const POLES: f64 = 54_364.0;
/// GM in km³/s².
const GM: f64 = 3.7931e7;
const HANDS: usize = 3;

/// Work on `n` things at once, in order.
fn all<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..HANDS {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= n {
                        break;
                    }
                    let x = f(i);
                    done.lock().unwrap().push((i, x));
                }
            });
        }
    });
    let mut v = done.into_inner().unwrap();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

struct Dice(u64);
impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn bell(&mut self) -> f64 {
        (-2.0 * (1.0 - self.roll()).ln()).sqrt() * (TAU * self.roll()).cos()
    }
}

// ------------------------------------------------------------------ the ring

/// Optical depth of the ring as it starts: NASA's edges and depths, with grooves of our own.
fn depth(r: f64) -> f64 {
    let groove = |w: f64, k: f64| noise([r / w, k + 0.37, 0.5]);
    let part = |a: f64, b: f64| smooth(a - 60.0, a + 60.0, r) * (1.0 - smooth(b - 60.0, b + 60.0, r));
    let c = 0.10 * (1.0 + 0.5 * groove(900.0, 1.0) + 1.2 * smooth(0.45, 0.7, groove(1_500.0, 2.0)))
        + 0.10 * smooth(84_000.0, 91_975.0, r);
    let b = (0.9 + 0.9 * smooth(96_000.0, 104_000.0, r))
        * (1.0 + 0.45 * groove(700.0, 3.0) + 0.3 * groove(260.0, 4.0) + 0.25 * groove(3_100.0, 5.0));
    let gap = 0.10 * (1.0 + 0.7 * groove(400.0, 6.0)) * smooth(117_860.0, 117_960.0, r);
    let a = (0.75 - 0.25 * smooth(122_340.0, 130_000.0, r)) * (1.0 + 0.12 * groove(500.0, 7.0));
    let slit = |at: f64, w: f64| 1.0 - (-((r - at) / w).powi(2)).exp();
    c * part(74_658.0, 91_975.0)
        + b.max(0.4) * part(91_975.0, 117_507.0)
        + gap * part(117_507.0, 122_340.0)
        + a * part(122_340.0, 136_780.0) * slit(133_410.0, 170.0) * slit(136_487.0, 30.0)
        + 0.10 * (-((r - 139_826.0) / 120.0f64).powi(2)).exp()
}

/// How much of the light that meets it the ring gives back, and its colour.
fn shade(r: f64) -> V {
    let b = smooth(90_500.0, 93_500.0, r) * (1.0 - smooth(117_000.0, 118_200.0, r));
    let a = smooth(121_800.0, 122_900.0, r);
    let albedo = 0.24 + 0.32 * b + 0.26 * a;
    mul([mix(1.04, 1.16, b), 0.93, mix(0.76, 0.62, b)], albedo)
}

/// Light of the ring from its optical depth, seen at this slant. The same for both rings.
fn light(tau: f64, r: f64, seen: f64) -> V {
    mul(shade(r), 1.0 - (-tau / seen.max(0.05)).exp())
}

/// Particles of the ring: places in its plane.
struct Ring {
    p: Vec<[f32; 2]>,
    /// Optical depth that one of them stands for, times km².
    each: f64,
}

/// `n` particles, and a moon four times as heavy as Titan thrown through them. Ends `hours` after it was let go.
fn ring(n: usize, hours: f64) -> Ring {
    // Where they start: by area and depth.
    const STEPS: usize = 40_000;
    let (from, to) = (74_000.0, 140_600.0);
    let d = (to - from) / STEPS as f64;
    let mut sum = vec![0.0];
    for i in 0..STEPS {
        let r = from + (i as f64 + 0.5) * d;
        sum.push(sum[i] + depth(r) * TAU * r * d);
    }
    let whole = sum[STEPS];
    let pull = |p: [f64; 2]| {
        let r2 = p[0] * p[0] + p[1] * p[1];
        let k = -GM / (r2 * r2.sqrt());
        [p[0] * k, p[1] * k]
    };
    // The moon's path, worked out once.
    let gm = 4.0 * 1_345.5 / 5_683_200.0 * GM;
    let dt = 240.0;
    let steps = (hours * 3600.0 / dt).round() as usize;
    let mut m = [-215_000.0, -60_000.0];
    let mut v = [15.4, -6.2];
    let mut path = vec![m];
    for _ in 0..steps {
        for _ in 0..8 {
            let h = dt / 8.0;
            let a = pull(m);
            v = [v[0] + 0.5 * h * a[0], v[1] + 0.5 * h * a[1]];
            m = [m[0] + h * v[0], m[1] + h * v[1]];
            let a = pull(m);
            v = [v[0] + 0.5 * h * a[0], v[1] + 0.5 * h * a[1]];
        }
        path.push(m);
    }
    // Leapfrog with 85 steps or more to a turn: enough for a picture.
    let acc = |p: [f64; 2], m: [f64; 2]| {
        let a = pull(p);
        let q = [p[0] - m[0], p[1] - m[1]];
        let r2 = q[0] * q[0] + q[1] * q[1] + 2_600.0f64.powi(2);
        let k = -gm / (r2 * r2.sqrt());
        [a[0] + k * q[0], a[1] + k * q[1]]
    };
    const PART: usize = 50_000;
    let one = |dice: &mut Dice| {
        let x = dice.roll() * whole;
        let i = sum.partition_point(|s| *s < x).clamp(1, STEPS);
        let r = from + (i as f64 - dice.roll()) * d;
        let (s, c) = (TAU * dice.roll()).sin_cos();
        let speed = (GM / r).sqrt();
        let warm = 0.0006 * speed;
        let mut p = [r * c, r * s];
        let mut v = [-speed * s + warm * dice.bell(), speed * c + warm * dice.bell()];
        let mut a = acc(p, path[0]);
        for m in &path[1..] {
            v = [v[0] + 0.5 * dt * a[0], v[1] + 0.5 * dt * a[1]];
            p = [p[0] + dt * v[0], p[1] + dt * v[1]];
            if p[0] * p[0] + p[1] * p[1] < SATURN * SATURN {
                return [f32::NAN; 2];
            }
            a = acc(p, *m);
            v = [v[0] + 0.5 * dt * a[0], v[1] + 0.5 * dt * a[1]];
        }
        [p[0] as f32, p[1] as f32]
    };
    let parts = all(n.div_ceil(PART), |k| {
        let mut dice = Dice(77 + k as u64 * 1_000_003);
        (0..PART.min(n - k * PART)).map(|_| one(&mut dice)).collect::<Vec<_>>()
    });
    let p = parts.concat().into_iter().filter(|p| p[0].is_finite()).collect();
    Ring { p, each: whole / n as f64 }
}

/// What the painted ring is painted from: how many particles are where, by distance and angle.
struct Map {
    tau: Vec<f32>,
}
impl Map {
    const WIDE: usize = 2048;
    const ROUND: usize = 2048;
    const FROM: f64 = 62_000.0;
    const TO: f64 = 200_000.0;
    /// Width of a square of the map in km.
    const D: f64 = (Self::TO - Self::FROM) / Self::WIDE as f64;

    fn of(ring: &Ring) -> Self {
        let mut n = vec![0f32; Self::WIDE * Self::ROUND];
        for p in &ring.p {
            let [x, y] = p.map(f64::from);
            let i = (x.hypot(y) - Self::FROM) / Self::D;
            let j = (y.atan2(x) / TAU).rem_euclid(1.0) * Self::ROUND as f64;
            if i >= 0.0 && i < Self::WIDE as f64 {
                n[(j as usize % Self::ROUND) * Self::WIDE + i as usize] += 1.0;
            }
        }
        for (k, n) in n.iter_mut().enumerate() {
            let r = Self::FROM + ((k % Self::WIDE) as f64 + 0.5) * Self::D;
            *n *= (ring.each / (Self::D * r * TAU / Self::ROUND as f64)) as f32;
        }
        Self { tau: n }
    }

    /// Mean over a pixel `px` km wide, much as a card's smaller copies of a picture give it.
    fn at(&self, x: f64, y: f64, px: f64) -> f64 {
        let r = x.hypot(y);
        let i = (r - Self::FROM) / Self::D - 0.5;
        let j = (y.atan2(x) / TAU).rem_euclid(1.0) * Self::ROUND as f64 - 0.5;
        let (a, b) = ((px / Self::D).max(1.0), (px / (r * TAU / Self::ROUND as f64)).max(1.0));
        let (na, nb) = ((1.6 * a).ceil() as i64, (1.6 * b).ceil() as i64);
        let (mut sum, mut all) = (0.0, 0.0);
        for q in -nb..=nb {
            for p in -na..=na {
                let (u, v) = ((i.round() as i64) + p, (j.round() as i64) + q);
                let e = ((u as f64 - i) / a).powi(2) + ((v as f64 - j) / b).powi(2);
                let w = (-2.0 * e).exp();
                all += w;
                if (0..Self::WIDE as i64).contains(&u) {
                    let v = v.rem_euclid(Self::ROUND as i64) as usize;
                    sum += w * f64::from(self.tau[v * Self::WIDE + u as usize]);
                }
            }
        }
        sum / all
    }
}

// ------------------------------------------------------------------ the planet

/// Where a ray meets the planet, flat at the poles.
fn planet(eye: V, dir: V) -> Option<(f64, V)> {
    let k = SATURN / POLES;
    let (e, d) = ([eye[0], eye[1], eye[2] * k], [dir[0], dir[1], dir[2] * k]);
    let (a, b, c) = (dot(d, d), dot(e, d), dot(e, e) - SATURN * SATURN);
    let q = b * b - a * c;
    let t = (-b - q.max(0.0).sqrt()) / a;
    (q > 0.0 && t > 0.0).then(|| {
        let p = add(eye, mul(dir, t));
        (t, unit([p[0], p[1], p[2] * k * k]))
    })
}

/// The bands of shaders/cosmos-draw.
fn bands(n: V) -> V {
    let stir = 0.5 * noise([n[0] * 4.0, n[1] * 4.0, n[2] * 16.0]);
    let fine = 0.5 * noise([n[0] * 11.0, n[1] * 11.0, n[2] * 70.0]);
    let z = n[2] + stir * 0.018 + fine * 0.006;
    let wave = 0.42 * (z * 9.0 + 0.9).sin()
        + 0.30 * (z * 21.0 + 2.1).sin()
        + 0.20 * (z * 43.0 + 0.4).sin()
        + 0.12 * (z * 88.0 + 1.3).sin();
    let t = (0.55 + 0.42 * wave + 0.12 * fine).clamp(0.0, 1.0);
    let c = [mix(0.54, 0.95, t), mix(0.34, 0.69, t), mix(0.15, 0.36, t)];
    let pole = 0.7 * smooth(0.72, 0.98, z.abs());
    [mix(c[0], 0.40, pole), mix(c[1], 0.37, pole), mix(c[2], 0.29, pole)]
}

/// The share of sunlight past the planet at `p`.
fn past(p: V, sun: V) -> f64 {
    let along = dot(p, sun);
    if along > 0.0 {
        return 1.0;
    }
    let off = len(sub(p, mul(sun, along))) / (SATURN * 0.97);
    0.03 + 0.97 * smooth(0.985, 1.015, off)
}

/// The planet, its night side and the ring's shadow on it. `tau`: the ring's depth.
fn globe(eye: V, dir: V, sun: V, tau: &dyn Fn(f64, f64) -> f64) -> Option<(f64, V)> {
    let (t, n) = planet(eye, dir)?;
    let p = add(eye, mul(dir, t));
    let mut lit = (dot(n, sun) + 0.04).max(0.0);
    if p[2] * sun[2] < 0.0 {
        let q = sub(p, mul(sun, p[2] / sun[2]));
        lit *= (-tau(q[0], q[1]) / sun[2].abs().max(0.05)).exp().max(0.02);
    }
    let facing = (-dot(n, dir)).max(0.0);
    // The ring's own light on the night side, a little.
    let back = 0.012 * (0.5 + 0.5 * n[2] * sun[2].signum());
    let c = mul(bands(n), 1.5 * lit * (0.5 + 0.5 * facing.sqrt()) + back);
    Some((t, add(c, mul([0.55, 0.62, 0.70], 0.18 * lit * (1.0 - facing).powf(3.5)))))
}

/// A few stars, made up.
fn stars(pic: &mut Picture, many: usize, seed: u64) {
    let mut dice = Dice(seed);
    for _ in 0..many {
        let (x, y) = (dice.roll() * pic.w as f64, dice.roll() * pic.h as f64);
        let b = 0.012 / (dice.roll() + 0.012).powf(1.05);
        let warm = dice.roll();
        pic.dab(x, y, 0.75, mul([0.8 + 0.3 * warm, 0.92, 1.15 - 0.4 * warm], b));
    }
}

/// The Sun as a dot with its glow.
fn far_sun(pic: &mut Picture, x: f64, y: f64, disc: f64, power: f64) {
    let (w, h) = (pic.w, pic.h);
    for j in 0..h {
        for i in 0..w {
            let d = (i as f64 + 0.5 - x).hypot(j as f64 + 0.5 - y);
            let out = (d - disc).max(0.0) * 900.0 / h as f64;
            let g = power * ((1.0 + out / 1.7).powf(-2.4) + 0.0016 * (-out / 150.0).exp());
            let p = &mut pic.px[j * w + i];
            *p = add(*p, mul([1.12, 0.96, 0.78], g));
        }
    }
}

/// Add light to the pixel under a place.
fn speck(pic: &mut Picture, cam: &Camera, p: V, c: V) {
    if let Some((x, y, _)) = cam.see(p, pic.w, pic.h)
        && x > 0.0
        && y > 0.0
        && x < pic.w as f64
        && y < pic.h as f64
    {
        let k = y as usize * pic.w + x as usize;
        pic.px[k] = add(pic.px[k], c);
    }
}

// ------------------------------------------------------------------ the scenes

/// Painted (left of `cut` pixels) and particle ring (right of it) in one view.
fn both(ring: &Ring, map: &Map, cam: &Camera, sun: V, w: usize, h: usize, cut: usize) -> Picture {
    let pixel = 2.0 * cam.tan / h as f64;
    // Particles add to their four nearest pixels, as in the engine.
    let mut n = vec![0f32; w * h];
    for p in &ring.p {
        let Some((x, y, _)) = cam.see([f64::from(p[0]), f64::from(p[1]), 0.0], w, h) else { continue };
        let (x, y) = (x - 0.5, y - 0.5);
        if x < 0.0 || y < 0.0 || x >= w as f64 - 1.0 || y >= h as f64 - 1.0 {
            continue;
        }
        let (i, j) = (x as usize, y as usize);
        let (u, v) = ((x - i as f64) as f32, (y - j as f64) as f32);
        let k = j * w + i;
        n[k] += (1.0 - u) * (1.0 - v);
        n[k + 1] += u * (1.0 - v);
        n[k + w] += (1.0 - u) * v;
        n[k + w + 1] += u * v;
    }
    let from = |x: f64, y: f64| map.at(x, y, 120.0);
    let rows = all(h, |j| {
        let one = |i: usize| {
            let mut c = [0.0; 3];
            for s in 0..4 {
                let at = (i as f64 + 0.25 + 0.5 * (s % 2) as f64, j as f64 + 0.25 + 0.5 * (s / 2) as f64);
                let dir = cam.ray(at.0, at.1, w, h);
                let ball = globe(cam.eye, dir, sun, &from);
                let t = -cam.eye[2] / dir[2];
                let mut one = ball.map_or([0.0; 3], |b| b.1);
                if t > 0.0 && ball.is_none_or(|b| t < b.0) {
                    let p = add(cam.eye, mul(dir, t));
                    let r = p[0].hypot(p[1]);
                    let seen = dir[2].abs();
                    // A pixel's piece of the plane.
                    let area = (pixel * t).powi(2) * dot(dir, cam.ahead).powi(3) / seen;
                    let tau = if i < cut {
                        map.at(p[0], p[1], area.sqrt())
                    } else {
                        f64::from(n[j * w + i]) * ring.each / area
                    };
                    let through = (-tau / seen.max(0.05)).exp();
                    one = add(mul(one, through), mul(light(tau, r, seen), 1.9 * past(p, sun)));
                }
                c = add(c, mul(one, 0.25));
            }
            c
        };
        (0..w).map(one).collect::<Vec<V>>()
    });
    Picture { w, h, px: rows.concat() }
}

/// The view of `seam` and `match`, from `far` km.
fn over(far: f64, aim: V) -> Camera {
    let dir = unit([-0.30, -0.80, 0.52]);
    Camera::new(add(aim, mul(dir, far)), aim, [0.0, 0.0, 1.0], 38.0)
}
const LIT: V = [-0.75, -0.55, 0.36];
const HOURS: f64 = 30.0;

fn compare(millions: f64) {
    let r = ring((millions * 1e6) as usize, HOURS);
    let map = Map::of(&r);
    println!(
        "{millions} million particles, {HOURS} hours after a throw; map {} x {}, {} MB at 2 bytes",
        Map::WIDE,
        Map::ROUND,
        Map::WIDE * Map::ROUND * 2 / 1_000_000
    );
    println!("distance, km | particles a pixel | light, painted over particles | likeness in squares of 1, 3, 6, 12 px");
    let (w, h) = (1920, 1080);
    let near = [-40_000.0, -90_000.0, 0.0];
    for (far, aim) in [(700_000.0, [0.0; 3]), (400_000.0, [0.0; 3]), (200_000.0, near), (100_000.0, near), (50_000.0, near)] {
        let cam = over(far, aim);
        let sun = unit(LIT);
        let bright = |p: Picture| p.px.iter().map(|c| dot(*c, Y)).collect::<Vec<f64>>();
        let a = bright(both(&r, &map, &cam, sun, w, h, w));
        let b = bright(both(&r, &map, &cam, sun, w, h, 0));
        // Only where there is ring in the sun and no planet.
        let on: Vec<bool> = (0..w * h)
            .map(|i| {
                let dir = cam.ray((i % w) as f64 + 0.5, (i / w) as f64 + 0.5, w, h);
                let t = -cam.eye[2] / dir[2];
                let p = add(cam.eye, mul(dir, t));
                let r = p[0].hypot(p[1]);
                planet(cam.eye, dir).is_none() && t > 0.0 && (75_000.0..136_000.0).contains(&r) && past(p, sun) > 0.99
            })
            .collect();
        let many = on.iter().filter(|o| **o).count().max(1);
        let mean = |v: &[f64]| (0..w * h).filter(|i| on[*i]).map(|i| v[i]).sum::<f64>() / many as f64;
        let inside = |p: &&[f32; 2]| {
            let s = cam.see([f64::from(p[0]), f64::from(p[1]), 0.0], w, h);
            s.is_some_and(|(x, y, _)| {
                x >= 0.0 && y >= 0.0 && x < w as f64 && y < h as f64 && on[y as usize * w + x as usize]
            })
        };
        let in_view = r.p.iter().filter(inside).count();
        let like = |k: usize| {
            let mut pairs = vec![];
            for j in 0..h / k {
                for i in 0..w / k {
                    let (mut p, mut q, mut full) = (0.0, 0.0, true);
                    for at in (0..k * k).map(|u| (j * k + u / k) * w + i * k + u % k) {
                        full &= on[at];
                        p += a[at];
                        q += b[at];
                    }
                    if full {
                        pairs.push((p, q));
                    }
                }
            }
            let n = pairs.len() as f64;
            let mp = pairs.iter().map(|x| x.0).sum::<f64>() / n;
            let mq = pairs.iter().map(|x| x.1).sum::<f64>() / n;
            let (mut pq, mut pp, mut qq) = (0.0, 0.0, 0.0);
            for (p, q) in &pairs {
                pq += (p - mp) * (q - mq);
                pp += (p - mp).powi(2);
                qq += (q - mq).powi(2);
            }
            pq / (pp * qq).sqrt()
        };
        println!(
            "{far:>8.0} | {:>6.2} | {:.3} | {:.3} {:.3} {:.3} {:.3}",
            in_view as f64 / many as f64,
            mean(&a) / mean(&b),
            like(1),
            like(3),
            like(6),
            like(12)
        );
    }
}

/// The belt from 21 au, with the Sun a dot in it. Lengths in au.
fn belt(w: usize, h: usize) -> Picture {
    let cam = Camera::new([2.6, -12.2, 6.6], [1.5, 0.9, 0.0], [0.0, 0.0, 1.0], 38.0);
    let mut pic = Picture { w, h, px: vec![[0.0; 3]; w * h] };
    stars(&mut pic, 900, 5);
    let mut dice = Dice(9);
    let fine = (w * h) as f64 / 1.44e6;
    for k in 0..1_600_000 {
        let main = k % 40 < 38;
        let wide = |d: &mut Dice| (-2.0 * (1.0 - d.roll()).ln()).sqrt();
        let (a, e, i, l) = if main {
            let a = loop {
                let a = 2.06 + 1.22 * dice.roll().powf(0.75);
                let gap = |at: f64, w: f64| (-((a - at) / w).powi(2)).exp();
                if dice.roll() > gap(2.50, 0.02) + gap(2.825, 0.018) + 0.8 * gap(2.958, 0.014) {
                    break a;
                }
            };
            (a, 0.09 * wide(&mut dice), 0.10 * wide(&mut dice), TAU * dice.roll())
        } else {
            let side = if dice.roll() < 0.6 { 1.0 } else { -1.0 };
            (5.2, 0.05 * dice.roll(), 0.16 * dice.bell().abs(), 2.15 + side * PI / 3.0 + 0.17 * dice.bell())
        };
        let (node, peri) = (TAU * dice.roll(), TAU * dice.roll());
        let m = l - peri;
        let v = m + 2.0 * e * m.sin() + 1.25 * e * e * (2.0 * m).sin();
        let r = a * (1.0 - e * e) / (1.0 + e * v.cos());
        let u = v + peri;
        let c = if main { [1.0, 0.80, 0.56] } else { [0.55, 0.72, 1.0] };
        speck(&mut pic, &cam, [r * u.cos(), r * u.sin(), r * i * (u - node).sin()], mul(c, 0.040 * fine));
    }
    let (x, y, _) = cam.see([0.0; 3], w, h).unwrap();
    far_sun(&mut pic, x, y, 0.4, 14.0);
    for (r, l) in [(1.0f64, 1.57f64), (5.2, 2.15), (9.5, 0.36)] {
        if let Some((x, y, _)) = cam.see([r * l.cos(), r * l.sin(), 0.0], w, h) {
            eprintln!("planet at {r} au: {:.3} {:.3}", x / w as f64, y / h as f64);
            pic.dab(x, y, 1.9, [5.0, 4.2, 3.2]);
        }
    }
    pic
}

/// Beside Saturn, looking back: the ring, the Sun, and the belt around it.
fn sunward(w: usize, h: usize) -> Picture {
    let sun = unit([0.86, 0.42, 0.13]);
    let eye = [-262_000.0, -158_000.0, 50_000.0];
    let to = add(eye, mul(unit(add(sun, [-0.03, 0.10, -0.175])), 1e6));
    let cam = Camera::new(eye, to, [0.0, 0.0, 1.0], 38.0);
    let mut pic = Picture { w, h, px: vec![[0.0; 3]; w * h] };
    stars(&mut pic, 700, 12);
    // The belt, 9.5 au from here, in the planets' plane, from which Saturn's axis leans.
    let pole = add([0.0, 0.0, 1.0], mul(unit(cross(sun, [0.0, 0.0, 1.0])), 0.36));
    let pole = unit(sub(pole, mul(sun, dot(pole, sun))));
    let side = cross(pole, sun);
    let mut dice = Dice(4);
    let fine = (w * h) as f64 / 1.44e6;
    for _ in 0..500_000 {
        let r = (2.1 + 1.2 * dice.roll().powf(0.75)) * (1.0 + 0.09 * dice.bell());
        let (s, c) = (TAU * dice.roll()).sin_cos();
        let up = r * 0.085 * dice.bell();
        let d = add(add(mul(sun, 9.5 - r * c), mul(side, r * s)), mul(pole, up));
        speck(&mut pic, &cam, add(eye, mul(d, 1e7)), mul([1.0, 0.80, 0.56], 0.020 * fine));
    }
    let (x, y, _) = cam.see(add(eye, mul(sun, 1e9)), w, h).unwrap();
    eprintln!("Sun at {:.3} {:.3}", x / w as f64, y / h as f64);
    let per = h as f64 / 2.0 / cam.tan;
    let flat = |x: f64, y: f64| depth(x.hypot(y));
    let rows = all(h, |j| {
        let one = |i: usize| {
            let mut c = [0.0; 4];
            for s in 0..9 {
                let at = (i as f64 + (s % 3) as f64 / 3.0 + 0.17, j as f64 + (s / 3) as f64 / 3.0 + 0.17);
                let dir = cam.ray(at.0, at.1, w, h);
                let ball = globe(cam.eye, dir, sun, &flat);
                let (mut one, mut clear) = ball.map_or(([0.0; 3], 1.0), |b| (b.1, 0.0));
                let t = -cam.eye[2] / dir[2];
                if t > 0.0 && ball.is_none_or(|b| t < b.0) {
                    let p = add(cam.eye, mul(dir, t));
                    let r = p[0].hypot(p[1]);
                    let tau = depth(r);
                    let seen = dir[2].abs().max(0.03);
                    let through = (-tau / seen).exp();
                    // Against the light thin parts glow and dense ones are dull.
                    let glow = 1.0 - through + 1.3 * (tau / seen).min(1.0) * (-tau / 0.35).exp();
                    one = add(mul(one, through), mul(shade(r), 1.5 * glow * past(p, sun)));
                    clear *= through;
                }
                for k in 0..3 {
                    c[k] += one[k] / 9.0;
                }
                c[3] += clear / 9.0;
            }
            c
        };
        (0..w).map(one).collect::<Vec<[f64; 4]>>()
    });
    for (p, c) in pic.px.iter_mut().zip(rows.concat()) {
        *p = add(mul(*p, c[3]), [c[0], c[1], c[2]]);
    }
    far_sun(&mut pic, x, y, 0.0267_f64.to_radians() * per, 26.0);
    // Moons, to scale they are dots.
    for (a, l, b, name) in
        [(185_520.0, 2.05f64, 1.3, "Mimas"), (238_020.0, 5.55, 2.4, "Enceladus"), (294_660.0, 1.12, 2.8, "Tethys")]
    {
        let p = [a * l.cos(), a * l.sin(), 0.0];
        let d = sub(p, cam.eye);
        let hidden = planet(cam.eye, unit(d)).is_some_and(|b| b.0 < len(d));
        if let Some((x, y, _)) = cam.see(p, w, h).filter(|_| !hidden) {
            eprintln!("{name}: {:.3} {:.3}", x / w as f64, y / h as f64);
            pic.dab(x, y, 1.3, mul([1.0; 3], b));
        }
    }
    pic
}

/// Pieces of ice in a square of ring, and a grid to find them by. Lengths in metres.
struct Pieces {
    half: f64,
    side: usize,
    balls: Vec<(V, f64)>,
    grid: Vec<Vec<u32>>,
}
const CELL: f64 = 5.0;
const SLANT: f64 = 21.0;
/// Bands of clumps, as the pieces' own gravity makes them, about 60 m apart.
fn clumps(x: f64, y: f64) -> f64 {
    let (s, c) = SLANT.to_radians().sin_cos();
    let (u, v) = (x * c + y * s, y * c - x * s);
    noise([v / 27.0, u / 130.0, 1.4]) + 0.55 * noise([v / 9.0, u / 34.0, 4.3])
}
impl Pieces {
    fn new(half: f64) -> Self {
        let side = (2.0 * half / CELL) as usize;
        let mut all = Self { half, side, balls: vec![], grid: vec![vec![]; side * side] };
        let mut dice = Dice(31);
        for k in 0..1_900_000 {
            let r = if k < 60_000 { 0.9 + 1.5 * dice.roll().powi(3) } else { 0.28 + 0.5 * dice.roll().powi(3) };
            let mut place = || (2.0 * dice.roll() - 1.0) * (half - 6.0);
            let (x, y) = (place(), place());
            let clump = smooth(-0.15, 0.55, clumps(x, y));
            if dice.roll() > 0.05 + 0.95 * clump {
                continue;
            }
            let p = [x, y, dice.bell() * (1.0 + 2.2 * clump)];
            if all.near(p, |c, s| len(sub(c, p)) < 0.97 * (r + s)) {
                continue;
            }
            let (i, j) = (all.cell(x), all.cell(y));
            all.grid[j * side + i].push(all.balls.len() as u32);
            all.balls.push((p, r));
        }
        all
    }
    fn cell(&self, x: f64) -> usize {
        (((x + self.half) / CELL) as i64).clamp(0, self.side as i64 - 1) as usize
    }
    /// The pieces in the nine squares around `p`.
    fn around(&self, p: V) -> impl Iterator<Item = usize> {
        let (i, j) = (self.cell(p[0]), self.cell(p[1]));
        let rows = j.max(1) - 1..=(j + 1).min(self.side - 1);
        rows.flat_map(move |b| (i.max(1) - 1..=(i + 1).min(self.side - 1)).map(move |a| b * self.side + a))
            .flat_map(|k| self.grid[k].iter().map(|q| *q as usize))
    }
    fn near(&self, p: V, f: impl Fn(V, f64) -> bool) -> bool {
        self.around(p).any(|q| f(self.balls[q].0, self.balls[q].1))
    }
    /// The first piece a ray meets.
    fn meet(&self, eye: V, dir: V, far: f64) -> Option<(f64, usize)> {
        const TALL: f64 = 14.0;
        let (mut t, mut end) = (0.0f64, far);
        if dir[2].abs() > 1e-9 {
            let (a, b) = ((-TALL - eye[2]) / dir[2], (TALL - eye[2]) / dir[2]);
            t = t.max(a.min(b));
            end = end.min(a.max(b));
        }
        let mut best: Option<(f64, usize)> = None;
        let step = 0.8 * CELL / dir[0].hypot(dir[1]).max(0.05);
        while t < end {
            let p = add(eye, mul(dir, t));
            if p[0].abs() < self.half && p[1].abs() < self.half {
                for q in self.around(p) {
                    let (c, r) = self.balls[q];
                    let d = sub(c, eye);
                    let along = dot(d, dir);
                    let miss = dot(d, d) - along * along;
                    if miss < r * r {
                        let hit = along - (r * r - miss).sqrt();
                        if hit > 1e-3 && hit < end && best.is_none_or(|x| hit < x.0) {
                            best = Some((hit, q));
                        }
                    }
                }
                if best.is_some_and(|x| x.0 < t) {
                    break;
                }
            }
            t += step;
        }
        best
    }
}
fn blend(a: V, b: V, t: f64) -> V {
    add(mul(a, 1.0 - t), mul(b, t))
}

/// Among the pieces of ice. Lengths in metres; z up from the ring's plane.
fn ice(w: usize, h: usize) -> Picture {
    let sun = unit([-0.62, 0.50, 0.34]);
    let pieces = Pieces::new(420.0);
    eprintln!("{} pieces", pieces.balls.len());
    let eye = [-150.0, -205.0, 17.0];
    let cam = Camera::new(eye, [-20.0, 0.0, 9.0], [0.0, 0.0, 1.0], 46.0);
    // Saturn beyond, 105,000 km away: the same planet, seen from the ring's plane.
    let away = unit([0.42, 0.90, 0.0]);
    let (sn, cs) = (away[1].atan2(away[0]) - PI).sin_cos();
    let turn = |v: V| [v[0] * cs + v[1] * sn, -v[0] * sn + v[1] * cs, v[2]];
    let ring = |x: f64, y: f64| depth(x.hypot(y));
    let rows = all(h, |j| {
        let one = |i: usize| {
            let (mut c, mut clear) = ([0.0; 3], 1.0);
            for s in 0..4 {
                let at = (i as f64 + 0.25 + 0.5 * (s % 2) as f64, j as f64 + 0.25 + 0.5 * (s / 2) as f64);
                let dir = cam.ray(at.0, at.1, w, h);
                let far = [105_000.0, 0.0, 0.02];
                let sky = globe(far, turn(dir), turn(sun), &ring);
                if sky.is_some() || dir[2] < 0.0 {
                    clear = 0.0;
                }
                let mut one = sky.map_or([0.0; 3], |b| mul(b.1, 0.8));
                // Beyond the pieces that are drawn: a layer that closes towards the horizon.
                let t = -eye[2] / dir[2];
                if t > 0.0 {
                    let haze = 1.0 - (-0.55 / dir[2].abs().max(1e-4)).exp();
                    let p = add(eye, mul(dir, t));
                    let px = t * 0.001 / dir[2].abs().max(1e-3);
                    let b = 0.10 + 0.24 * smooth(120.0, 1_500.0, t) + 0.05 * clumps(p[0], p[1]) * (1.0 - smooth(10.0, 40.0, px));
                    one = blend(one, mul([1.07, 0.98, 0.84], b), haze);
                }
                if let Some((t, q)) = pieces.meet(eye, dir, 900.0) {
                    let p = add(eye, mul(dir, t));
                    let (m, r) = pieces.balls[q];
                    let n = unit(sub(p, m));
                    let id = q as f64 * 0.71;
                    let rough = [0.0, 9.0, 18.0].map(|k| 0.38 * noise(add(mul(p, 2.6 / r), [id, k, 0.0])));
                    let day = dot(unit(add(n, rough)), sun).max(0.0);
                    let dark = day <= 0.0 || pieces.meet(add(p, mul(n, 0.02)), sun, 90.0).is_some();
                    // What neighbours and the planet give back.
                    let deep = smooth(-7.0, 5.0, p[2]);
                    let back = (0.85 + 0.5 * n[2]) * (0.35 + 0.65 * deep);
                    let own = 0.75 + 0.25 * f64::from(hash(q as i32, 5, 5));
                    let own = own * (1.0 + 0.25 * noise(add(mul(p, 1.1 / r), [id; 3])));
                    let lit = if dark { 0.0 } else { 1.9 * day };
                    let k = add(mul([0.085, 0.078, 0.066], back), [lit; 3]);
                    let c = [1.07 * k[0], 0.98 * k[1], 0.84 * k[2]];
                    // Into the layer beyond.
                    one = blend(mul(c, own), one, smooth(250.0, 640.0, t));
                    clear = 0.0;
                }
                c = add(c, mul(one, 0.25));
            }
            (c, clear)
        };
        (0..w).map(one).collect::<Vec<(V, f64)>>()
    });
    let mut pic = Picture { w, h, px: vec![[0.0; 3]; w * h] };
    stars(&mut pic, 500, 3);
    for (p, (c, clear)) in pic.px.iter_mut().zip(rows.concat()) {
        *p = add(mul(*p, clear), c);
    }
    pic
}

fn main() {
    let v: Vec<String> = std::env::args().skip(1).collect();
    let num = |i: usize, or: f64| v.get(i).map_or(or, |s| s.parse().unwrap());
    if v[0] == "match" {
        return compare(num(1, 10.0));
    }
    let (w, h) = (num(2, 1600.0) as usize, num(3, 900.0) as usize);
    let pic = match v[0].as_str() {
        "belt" => belt(w, h),
        "sunward" => sunward(w, h),
        "ice" => ice(w, h),
        "seam" => {
            let r = ring((num(4, 10.0) * 1e6) as usize, HOURS);
            let map = Map::of(&r);
            both(&r, &map, &over(372_000.0, [6_000.0, -26_000.0, 0.0]), unit(LIT), w, h, w / 2)
        }
        s => panic!("no scene {s}"),
    };
    pic.write(&v[1]);
}
