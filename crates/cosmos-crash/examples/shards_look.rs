//! What `torn` has kept as shards, drawn without the card: only to see how they move.
//! `cargo run --release -p cosmos-crash --example shards_look -- FILE.bin OUT.png WIDE TIME[,TIME..]`
//! WIDE: how much is seen across, in the ring's units; TIME: ring time since the touch.

use cosmos_crash::follow::Follow;
use cosmos_crash::shards::shatter;
use cosmos_crash::torn::Still;
use glam::{DQuat, DVec3, Vec3};

#[path = "torn.rs"]
#[allow(dead_code)]
mod torn;

const SIDE: usize = 520;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let all: Vec<f32> = bytemuck::pod_collect_to_vec(&std::fs::read(&args[0]).expect("FILE"));
    let mut stills = vec![];
    let mut at = 0;
    while at < all.len() {
        let n = all[at + 1] as usize;
        let own: Vec<_> = all[at + 2..at + 2 + 7 * n].as_chunks::<7>().0.to_vec();
        stills.push(Still {
            time: f64::from(all[at]),
            x: own.iter().map(|p| Vec3::new(p[0], p[1], p[2])).collect(),
            v: own.iter().map(|p| Vec3::new(p[3], p[4], p[5])).collect(),
            heat: own.iter().map(|p| p[6]).collect(),
        });
        at += 2 + 7 * n;
    }
    let name = std::path::Path::new(&args[0]).file_stem().expect("a name");
    let m = torn::meeting(&name.to_string_lossy());
    let touch = m.before();
    let (middle, _) = m.middle();
    let first = &stills[0];
    let ways = [0, 1].map(|k| (m.r[k] - middle).as_vec3());
    let mine: Vec<bool> = (first.x.iter())
        .map(|x| x.distance(ways[0]) < x.distance(ways[1]))
        .collect();
    let mut moons = vec![];
    for k in 0..2 {
        let hit = (m.r[1 - k] - m.r[k]).normalize();
        let shards = shatter(560, hit, k as u64 + 1);
        let own: Vec<bool> = mine.iter().map(|x| *x == (k == 0)).collect();
        let at = m.r[k] - middle;
        let touch = (m.before(), at + m.towards(k) * 0.022);
        let turned = DQuat::IDENTITY;
        let follow = Follow::new(&shards, first, &own, at, 0.022, turned, touch, k as u64);
        moons.push((shards, follow));
    }
    let wide: f32 = args[2].parse().expect("WIDE");
    let times: Vec<f64> = args[3]
        .split(',')
        .map(|t| t.parse().expect("TIME"))
        .collect();
    let mut picture = vec![0u8; SIDE * SIDE * times.len() * 3];
    let mut before = moons
        .iter_mut()
        .map(|m| m.1.next(first))
        .collect::<Vec<_>>();
    let mut done = 0;
    let sun = Vec3::new(-0.75, -0.25, 0.6).normalize();
    for (k, s) in stills.iter().enumerate().skip(1) {
        let now: Vec<_> = moons.iter_mut().map(|m| m.1.next(s)).collect();
        while done < times.len() && times[done] + touch <= s.time {
            let from = stills[k - 1].time;
            let dt = s.time - from;
            let t = ((times[done] + touch - from) / dt) as f32;
            let mut deep = vec![-9.0f32; SIDE * SIDE];
            let mut lit = vec![[2u8, 2, 4]; SIDE * SIDE];
            for j in 0..2 {
                for (n, shard) in moons[j].0.iter().enumerate() {
                    let stand = before[j][n].to(&now[j][n], t, dt as f32);
                    for c in shard.mesh.chunks(3) {
                        let to = |x: DVec3| {
                            stand.x + stand.by * ((x - shard.x) * 0.022).as_vec3() * stand.left
                        };
                        let p = [to(c[0].x), to(c[1].x), to(c[2].x)];
                        let n = (stand.by * (c[0].n + c[1].n + c[2].n).as_vec3()).normalize();
                        // Seen from below in y and a little from above.
                        let eye = |p: Vec3| {
                            let (y, z) = (0.9 * p.y + 0.43 * p.z, 0.9 * p.z - 0.43 * p.y);
                            let one = SIDE as f32 / wide;
                            Vec3::new(260.0 + p.x * one, 260.0 - z * one, -y)
                        };
                        let q = p.map(eye);
                        let light = n.dot(sun).max(0.0) * if c[0].ground { 0.62 } else { 0.95 };
                        let light = ((0.02 + light).powf(1.0 / 2.2) * 235.0) as u8;
                        fill(&q, &mut deep, &mut lit, [light; 3]);
                    }
                }
            }
            for y in 0..SIDE {
                for x in 0..SIDE {
                    let to = 3 * ((y * times.len() + done) * SIDE + x);
                    picture[to..to + 3].copy_from_slice(&lit[y * SIDE + x]);
                }
            }
            done += 1;
        }
        before = now;
    }
    let file = std::fs::File::create(&args[1]).expect("OUT");
    let mut png = png::Encoder::new(file, (SIDE * times.len()) as u32, SIDE as u32);
    png.set_color(png::ColorType::Rgb);
    let mut out = png.write_header().expect("OUT");
    out.write_image_data(&picture).expect("OUT");
}

fn fill(q: &[Vec3; 3], deep: &mut [f32], lit: &mut [[u8; 3]], color: [u8; 3]) {
    let side = |a: Vec3, b: Vec3, x: f32, y: f32| (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
    let all = side(q[0], q[1], q[2].x, q[2].y);
    if all.abs() < 1e-6 {
        return;
    }
    let low = |f: fn(&Vec3) -> f32| q.iter().map(f).fold(1e9, f32::min).floor().max(0.0) as usize;
    let high = |f: fn(&Vec3) -> f32| {
        (q.iter().map(f).fold(-1e9, f32::max).ceil().max(0.0) as usize).min(SIDE - 1)
    };
    for y in low(|p| p.y)..=high(|p| p.y) {
        for x in low(|p| p.x)..=high(|p| p.x) {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let a = side(q[1], q[2], px, py) / all;
            let b = side(q[2], q[0], px, py) / all;
            let c = 1.0 - a - b;
            if a < 0.0 || b < 0.0 || c < 0.0 {
                continue;
            }
            let z = a * q[0].z + b * q[1].z + c * q[2].z;
            let k = y * SIDE + x;
            if z > deep[k] {
                (deep[k], lit[k]) = (z, color);
            }
        }
    }
}
