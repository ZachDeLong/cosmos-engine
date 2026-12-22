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
            size,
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
        (0..p.len()).map(|i| [p.u[i], p.v[i], p.w[i]]).collect()
    }

    /// The model's own starting state for this patch, rounded to f32.
    pub fn start(tau: f64, size: f64, seed: u64) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
        let n = (tau * size * size / PI).round() as usize;
        let mut rng = Rng(seed.wrapping_mul(0x5851F42D4C957F2D));
        let p = Patch::new(n, size, 2.0, 2.0, &mut rng);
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
        let (dx, dy) = image(d(0), d(1), size, shift as F);
        ((dx * dx + dy * dy + d(2) * d(2)).sqrt() - 2.0, dx != d(0))
    }

    /// Positions, velocities, momentum flow and impulses after `steps` steps.
    pub fn run(
        pos: &[[f32; 3]],
        vel: &[[f32; 3]],
        size: f64,
        per_orbit: usize,
        steps: usize,
    ) -> (Vec<[f64; 3]>, Vec<[f64; 3]>, f64, u64) {
        let s = Setup {
            size,
            steps: per_orbit,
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
        let at = (0..p.len()).map(|i| [p.x[i], p.y[i], p.z[i]]).collect();
        (at, speeds(&p), flow, hits)
    }
}

#[allow(unused_imports)]
pub use model::{gap, run, start, touching};
