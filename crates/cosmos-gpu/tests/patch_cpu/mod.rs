//! The CPU ring patch model, taken in as it stands, as the reference for
//! `cosmos_gpu::patch`. Used by `tests/patch.rs` and `examples/ring_patch.rs`.
#![allow(dead_code)]

#[allow(warnings, clippy::all)]
mod model {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../research/notes/ring-patch.rs"
    ));

    fn load(pos: &[[f32; 3]], vel: &[[f32; 3]], size: f64, shift: f32) -> Patch {
        let mut p = Patch {
            size: size as F,
            shift: shift as F,
            ..Default::default()
        };
        for (a, b) in pos.iter().zip(vel) {
            p.x.push(a[0] as F);
            p.y.push(a[1] as F);
            p.z.push(a[2] as F);
            p.u.push(b[0] as F);
            p.v.push(b[1] as F);
            p.w.push(b[2] as F);
        }
        p
    }

    fn speeds(p: &Patch) -> Vec<[f64; 3]> {
        (0..p.len())
            .map(|i| [p.u[i] as f64, p.v[i] as f64, p.w[i] as f64])
            .collect()
    }

    fn places(p: &Patch) -> Vec<[f64; 3]> {
        (0..p.len())
            .map(|i| [p.x[i] as f64, p.y[i] as f64, p.z[i] as f64])
            .collect()
    }

    /// The model's own starting state for this patch, rounded to f32.
    pub fn start(tau: f64, size: f64, seed: u64) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
        start_with(tau, size, seed, 0.0)
    }

    /// The same with self-gravity: near Toomre Q = 2, as `simulate` sets it.
    pub fn start_with(tau: f64, size: f64, seed: u64, hill: f64) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
        let n = (tau * size * size / PI).round() as usize;
        let mut rng = Rng(seed.wrapping_mul(0x5851F42D4C957F2D));
        let gm = 12.0 * hill.powi(3);
        let speed = if hill > 0.0 {
            2.0 * 3.36 * gm * tau / PI
        } else {
            2.0
        };
        let p = Patch::new(n, size, speed, speed.max(1.0), &mut rng);
        (0..n)
            .map(|i| {
                (
                    [p.x[i] as f32, p.y[i] as f32, p.z[i] as f32],
                    [p.u[i] as f32, p.v[i] as f32, p.w[i] as f32],
                )
            })
            .unzip()
    }

    /// Touching pairs, lower number first, sorted.
    pub fn touching(pos: &[[f32; 3]], size: f64, shift: f32) -> Vec<[u32; 2]> {
        let p = load(pos, pos, size, shift);
        let mut g = Grid::default();
        p.pairs(&mut g);
        let mut v: Vec<[u32; 2]> = g.found.iter().map(|h| [h.i as u32, h.j as u32]).collect();
        v.sort_unstable();
        v
    }

    /// Distance between two centres, less the contact distance, and whether
    /// the nearest image is across the sliding edge.
    pub fn gap(pos: &[[f32; 3]], pair: [u32; 2], size: f64, shift: f32) -> (f64, bool) {
        let (a, b) = (pos[pair[0] as usize], pos[pair[1] as usize]);
        let d = |k: usize| a[k] as F - b[k] as F;
        let (dx, dy) = image(d(0), d(1), size as F, shift as F);
        (
            (dx * dx + dy * dy + d(2) * d(2)).sqrt() as f64 - 2.0,
            dx != d(0),
        )
    }

    /// Positions, velocities, momentum flow and impulses after `steps` steps.
    pub fn run(
        pos: &[[f32; 3]],
        vel: &[[f32; 3]],
        size: f64,
        per_orbit: usize,
        steps: usize,
        push: f64,
    ) -> (Vec<[f64; 3]>, Vec<[f64; 3]>, f64, u64) {
        let s = Setup {
            size,
            steps: per_orbit,
            push,
            ..Default::default()
        };
        let (mut p, mut g) = (load(pos, vel, size, 0.0), Grid::default());
        let dt = TAU / per_orbit as f64;
        let (mut flow, mut hits) = (0.0, 0);
        for k in 1..=steps {
            p.shift = (1.5 * size * (k as f64 * dt)).rem_euclid(size) as F;
            p.drift(dt);
            p.pairs(&mut g);
            let r = collide(&mut p, &mut g, &s, dt, &mut Vec::new(), &mut Rng(1));
            flow += r.0;
            hits += r.1;
        }
        let at = places(&p);
        (at, speeds(&p), flow, hits)
    }

    const THREADS: usize = 12;

    /// The sum of r/|r|^3 on every particle.
    pub fn pull(pos: &[[f32; 3]], size: f64, shift: f32) -> Vec<[f64; 3]> {
        let mut p = load(pos, &vec![[0.0; 3]; pos.len()], size, shift);
        p.gravity(1.0, 1.0, THREADS);
        speeds(&p)
    }

    /// What rounding to f32 may do to [`pull`], from the size of every single
    /// pull (research/notes/ring-patch-gravity.md), and what more it may do
    /// through pairs half a patch apart. Two images of such a pair are equally
    /// near, and rounding decides which one pulls.
    pub fn rounding_limit(pos: &[[f32; 3]], size: f64, shift: f32) -> Vec<[f64; 2]> {
        let n = pos.len();
        let mut out = vec![[0.0; 2]; n];
        let row = n.div_ceil(THREADS);
        let unit = 2f64.powi(-24);
        std::thread::scope(|sc| {
            for (t, part) in out.chunks_mut(row).enumerate() {
                sc.spawn(move || {
                    for (k, out) in part.iter_mut().enumerate() {
                        let a = pos[t * row + k];
                        let (mut all, mut edge, mut ties) = (0.0, 0.0, 0.0);
                        for b in pos {
                            let d = |k: usize| a[k] as f64 - b[k] as f64;
                            let (dx, dy) = image(d(0) as F, d(1) as F, size as F, shift as F);
                            let (dx, dy, dz) = (dx as f64, dy as f64, d(2));
                            let r2 = dx * dx + dy * dy + dz * dz;
                            let far = r2.max(4.0);
                            let f = r2.sqrt() / (far * far.sqrt());
                            all += f;
                            if dx != d(0) || dy != d(1) {
                                edge += f / far.sqrt();
                            }
                            let tie = |q: f64| (q.abs() - 0.5 * size).abs() < 3.0 * unit * size;
                            if tie(dx) || tie(dy) {
                                ties += 8.0 / (size * size);
                            }
                        }
                        let rounding = (16.0 + (n as f64).sqrt()) * all + 9.0 * size * edge;
                        *out = [unit * rounding, ties];
                    }
                });
            }
        });
        out
    }

    /// Gravity without collisions, in the model's own number type. `each`
    /// gets positions and velocities at the start and after every step.
    pub fn free(
        pos: &[[f32; 3]],
        vel: &[[f32; 3]],
        size: f64,
        hill: f64,
        per_orbit: usize,
        steps: usize,
        mut each: impl FnMut(usize, &[[f64; 3]], &[[f64; 3]]),
    ) {
        let mut p = load(pos, vel, size, 0.0);
        let dt = TAU / per_orbit as f64;
        let place = |t: f64| (1.5 * size * t).rem_euclid(size) as F;
        each(0, &places(&p), &speeds(&p));
        for k in 1..=steps {
            p.shift = place((k as f64 - 0.5) * dt);
            p.drift(0.5 * dt);
            p.gravity(12.0 * hill.powi(3), dt, THREADS);
            p.shift = place(k as f64 * dt);
            p.drift(0.5 * dt);
            each(k, &places(&p), &speeds(&p));
        }
    }

    /// Bits of the model's number type.
    pub const REAL: usize = size_of::<F>() * 8;

    /// How often each separation occurs, on an m by m grid over the patch: the
    /// map `ring-patch wakes` writes in b2725cf, x separation first.
    pub fn separations(pos: &[[f32; 3]], size: f64, shift: f32, m: usize) -> Vec<u32> {
        let bin = m as f32 / size as f32;
        let half = m as i32 / 2;
        let cell = |a: F, b: F| {
            let q = |a: F| ((a as f32 * bin).floor() as i32 + half).rem_euclid(m as i32) as usize;
            q(a) * m + q(b)
        };
        let row = std::sync::atomic::AtomicUsize::new(0);
        let total = std::sync::Mutex::new(vec![0u32; m * m]);
        std::thread::scope(|sc| {
            for _ in 0..THREADS {
                sc.spawn(|| {
                    let mut mine = vec![0u32; m * m];
                    loop {
                        let i = row.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= pos.len() {
                            break;
                        }
                        for j in 0..i {
                            let d = |k: usize| (pos[i][k] - pos[j][k]) as F;
                            let (dx, dy) = image(d(0), d(1), size as F, shift as F);
                            mine[cell(dx, dy)] += 1;
                            mine[cell(-dx, -dy)] += 1;
                        }
                    }
                    for (a, b) in total.lock().unwrap().iter_mut().zip(mine) {
                        *a += b;
                    }
                });
            }
        });
        total.into_inner().unwrap()
    }
}

#[allow(unused_imports)]
pub use model::{
    REAL, free, gap, pull, rounding_limit, run, separations, start, start_with, touching,
};
