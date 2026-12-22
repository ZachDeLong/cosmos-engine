//! The CPU version of the ring patch's mesh gravity, taken in as it stands, as
//! the reference for `cosmos_gpu::mesh`. Used by `tests/patch_mesh.rs` and
//! `examples/patch_mesh.rs`.
#![allow(dead_code)]

#[allow(warnings, clippy::all)]
mod model {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../research/notes/ring-patch-mesh.rs"
    ));

    fn take(pos: &[[f32; 3]], size: f64, shift: f32) -> Patch {
        let mut p = Patch {
            size: size as F,
            shift: shift as F,
            ..Default::default()
        };
        for q in pos {
            for k in 0..3 {
                p.x[k].push(q[k] as F);
                p.u[k].push(0.0);
            }
        }
        p
    }

    fn turned(v: V3) -> Vec<[f64; 3]> {
        (0..v[0].len())
            .map(|i| std::array::from_fn(|k| v[k][i] as f64))
            .collect()
    }

    /// The pull on every particle, in units of G, with the settings of
    /// docs/RING-PATCH-MESH.md: `side` nodes along a side and `layers` layers.
    pub fn mesh_pull(
        pos: &[[f32; 3]],
        size: f64,
        shift: f32,
        side: usize,
        layers: usize,
    ) -> Vec<[f64; 3]> {
        let h = size / side as f64;
        let mut mesh = Mesh::new(
            side,
            4,
            layers,
            Layers::Even(0.8 * h),
            0.65 / h,
            2.2 * h / 0.65,
        );
        mesh.fixed = true;
        turned(mesh.pull(&take(pos, size, shift), &mut Cells::default()).0)
    }

    /// The exact pull of the patch repeated without end, on the first `first`
    /// particles.
    pub fn exact_pull(pos: &[[f32; 3]], size: f64, shift: f32, first: usize) -> Vec<[f64; 3]> {
        turned(take(pos, size, shift).periodic(first, 4, 5.0))
    }

    /// Positions, size and shift of a state file written by this model.
    pub fn read(file: &str) -> (Vec<[f32; 3]>, f64, f32) {
        let p = load(file);
        let pos = (0..p.len())
            .map(|i| std::array::from_fn(|k| p.x[k][i] as f32))
            .collect();
        (pos, p.size as f64, p.shift as f32)
    }

    /// The same endless ring as a patch `k` times as wide.
    pub fn laid_out(
        pos: &[[f32; 3]],
        size: f64,
        shift: f32,
        k: usize,
    ) -> (Vec<[f32; 3]>, f64, f32) {
        let p = take(pos, size, shift).tiled(k);
        let pos = (0..p.len())
            .map(|i| std::array::from_fn(|q| p.x[q][i] as f32))
            .collect();
        (pos, p.size as f64, p.shift as f32)
    }
}

#[allow(unused_imports)]
pub use model::{exact_pull, laid_out, mesh_pull, read};
