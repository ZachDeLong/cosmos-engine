//! Rust-authored compute kernels (CubeCL), and their host-side launchers.
//!
//! Layout: one `vec4<f32>` per body, flattened into an `f32` array of length
//! 4n. Positions are (x, y, z, m); accelerations are (ax, ay, az, 0). A
//! `vec4` stride keeps the same buffer readable as `array<vec4<f32>>` by the
//! draw shader without any repacking.

use crate::context::Client;
use cosmos_core::{ForceModel, Massive, Vec3};
use cubecl::prelude::*;
use cubecl::server::Handle;

/// Bodies per tile in the all-pairs kernel: one cube (workgroup) loads one
/// tile of sources into shared memory per iteration.
pub const TILE: u32 = 128;

/// Writes `n` positions on a regular `cols`-wide grid of pixel centres in a
/// `width` × `height` render target, in normalized device coordinates.
/// Row 0 is the top of the image. w = 1.
#[cube(launch)]
pub fn grid_pattern(out: &mut [f32], n: u32, cols: u32, spacing: u32, width: u32, height: u32) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let col = i % cols;
        let row = i / cols;
        let px = f32::cast_from(col * spacing + spacing / 2) + 0.5;
        let py = f32::cast_from(row * spacing + spacing / 2) + 0.5;
        let x = px / f32::cast_from(width) * 2.0 - 1.0;
        let y = 1.0 - py / f32::cast_from(height) * 2.0;
        let b = (i * 4) as usize;
        out[b] = x;
        out[b + 1] = y;
        out[b + 2] = 0.0;
        out[b + 3] = 1.0;
    }
}

/// Direct all-pairs gravity, tiled through shared memory.
///
/// Each unit owns one target body and accumulates over every source. Sources
/// are staged a tile at a time; tail slots beyond `n` are filled with mass 0.
/// Self-interaction is excluded by the r² > 0 test, so unsoftened runs are
/// safe (coincident distinct bodies would also be skipped; seeded scenarios
/// have none).
#[cube(launch)]
pub fn all_pairs(pos: &[f32], acc: &mut [f32], n: u32, g: f32, eps2: f32) {
    let i = ABSOLUTE_POS as u32;
    let lane = UNIT_POS;
    let mut tile = Shared::new_slice(4 * TILE as usize);

    let mut xi = 0.0f32;
    let mut yi = 0.0f32;
    let mut zi = 0.0f32;
    if i < n {
        let b = (i * 4) as usize;
        xi = pos[b];
        yi = pos[b + 1];
        zi = pos[b + 2];
    }
    let mut ax = 0.0f32;
    let mut ay = 0.0f32;
    let mut az = 0.0f32;

    let n_tiles = n.div_ceil(TILE);
    for t in 0..n_tiles {
        let j = t * TILE + lane;
        let s = (lane * 4) as usize;
        if j < n {
            let b = (j * 4) as usize;
            tile[s] = pos[b];
            tile[s + 1] = pos[b + 1];
            tile[s + 2] = pos[b + 2];
            tile[s + 3] = pos[b + 3];
        } else {
            tile[s] = 0.0;
            tile[s + 1] = 0.0;
            tile[s + 2] = 0.0;
            tile[s + 3] = 0.0;
        }
        sync_cube();
        for k in 0..TILE {
            let o = (k * 4) as usize;
            let dx = tile[o] - xi;
            let dy = tile[o + 1] - yi;
            let dz = tile[o + 2] - zi;
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 > 0.0 {
                let r2 = d2 + eps2;
                let inv = 1.0 / f32::sqrt(r2);
                let s3 = g * tile[o + 3] * inv * inv * inv;
                ax += s3 * dx;
                ay += s3 * dy;
                az += s3 * dz;
            }
        }
        sync_cube();
    }
    if i < n {
        let b = (i * 4) as usize;
        acc[b] = ax;
        acc[b + 1] = ay;
        acc[b + 2] = az;
        acc[b + 3] = 0.0;
    }
}

/// A device allocation of `n` packed vec4 records.
#[derive(Clone)]
pub struct Vec4Buffer {
    pub handle: Handle,
    pub n: usize,
}

impl Vec4Buffer {
    pub fn bytes(&self) -> usize {
        self.n * 16
    }

    pub fn empty(client: &Client, n: usize) -> Self {
        Self {
            handle: client.empty(n * 16),
            n,
        }
    }

    fn arg(&self) -> BufferArg {
        // SAFETY: the handle was allocated with exactly `4 n` f32 elements,
        // and the kernels index it only below that length.
        #[allow(unsafe_code)]
        unsafe {
            BufferArg::from_raw_parts(self.handle.clone(), self.n * 4)
        }
    }

    /// Blocking read-back of the whole buffer (validation only).
    pub fn read(&self, client: &Client) -> Vec<[f32; 4]> {
        let bytes = client.read_one(self.handle.clone()).expect("GPU read");
        let f = f32::from_bytes(&bytes);
        f[..self.n * 4].as_chunks::<4>().0.to_vec()
    }
}

/// Convert f64 bodies to packed f32 (x, y, z, m) after subtracting `origin`
/// in f64, then upload. This is the only host-to-device copy of positions.
pub fn upload_bodies(client: &Client, m: &Massive, origin: Vec3) -> Vec4Buffer {
    let mut data = Vec::with_capacity(m.len() * 4);
    for i in 0..m.len() {
        let p = m.pos[i] - origin;
        data.extend_from_slice(&[p.x as f32, p.y as f32, p.z as f32, m.mass[i] as f32]);
    }
    Vec4Buffer {
        handle: client.create_from_slice(f32::as_bytes(&data)),
        n: m.len(),
    }
}

pub fn launch_grid_pattern(
    client: &Client,
    out: &Vec4Buffer,
    cols: u32,
    spacing: u32,
    width: u32,
    height: u32,
) {
    let n = out.n as u32;
    grid_pattern::launch(
        client,
        CubeCount::Static(n.div_ceil(64), 1, 1),
        CubeDim::new_1d(64),
        out.arg(),
        n,
        cols,
        spacing,
        width,
        height,
    );
}

pub fn launch_all_pairs(client: &Client, pos: &Vec4Buffer, acc: &Vec4Buffer, force: &ForceModel) {
    assert_eq!(pos.n, acc.n);
    let n = pos.n as u32;
    all_pairs::launch(
        client,
        CubeCount::Static(n.div_ceil(TILE), 1, 1),
        CubeDim::new_1d(TILE),
        pos.arg(),
        acc.arg(),
        n,
        force.g() as f32,
        force.softening.eps2() as f32,
    );
}
