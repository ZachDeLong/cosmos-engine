//! Counts the particles of a large ring into a map by distance and angle (ADR-063):
//! what is left to paint of a ring that somebody has been in (`ring_map.rs` in the
//! viewer). It reads the ring's state and writes only the map.

use crate::compact::{Chunk, fill, groups};
use crate::context::Client;
use crate::packing::orbit_at;
use crate::ring::RingSim;
use crate::wh::{CUBE, arg, read_u32, turn_angle};
use cosmos_reference::splash::SHINE;
use cubecl::prelude::*;

/// Which map: from where to where it reaches, in the ring's units, and how many
/// distances by how many angles it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub from: f64,
    pub to: f64,
    pub wide: u32,
    pub round: u32,
}

/// Add one for each particle to its place, and for each that has splashed off a moon as
/// many as it is brighter ([`SHINE`]). `tau`: how much later than step `k` it is
/// counted, each moved on as it is for drawing the quick way (`compact::spot`).
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn count_ring(
    state: &[f32],
    params: &[u32],
    clock: &[u32],
    tilts: &[u32],
    map: &[Atomic<u32>],
    n: u32,
    k: u32,
    tau: f32,
    from: f32,
    each: f32,
    wide: u32,
    round: u32,
    #[comptime] orbits: bool,
    #[comptime] solid: bool,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 4) as usize;
        let o = orbit_at(params, clock, i, orbits);
        let rr = o.r0 * (1.0f32 + state[b]);
        let th = turn_angle(o.turn0 + k * o.rate) + state[b + 3];
        let a = (th + o.vc * (1.0f32 + state[b + 2]) / rr * tau) / 6.283_185_5f32;
        let x = (rr - from) * each;
        // Both false for a particle that was lost.
        if x >= 0.0f32 && x < wide as f32 {
            let mut y = ((a - f32::floor(a)) * round as f32) as u32;
            if y >= round {
                y = 0u32;
            }
            // As brightly as it is drawn.
            let mut much = 1u32;
            // The outer one is decided when the kernel is made.
            #[allow(clippy::collapsible_if)]
            if comptime![solid] {
                if tilts[i as usize] != 0u32 {
                    much = SHINE;
                }
            }
            map[(y * wide + x as u32) as usize].fetch_add(much);
        }
    }
}

impl RingSim {
    /// How many particles lie in each place of `grid`, `tau` after the present step: all
    /// distances of one angle after those of the one before. Waits for the card. `None`
    /// for a ring that is not in the compact form.
    pub fn count(&self, client: &Client, grid: Grid, tau: f64) -> Option<Vec<u32>> {
        let ring = self.compact.as_ref()?;
        let places = grid.wide as usize * grid.round as usize;
        let map = client.empty(places * 4);
        fill(client, &map, 0, places, 0);
        let each = grid.wide as f64 / (grid.to - grid.from);
        let tilts = self.tilts();
        let one = |(k, c): (usize, &Chunk)| {
            let (params, clock) = c.orbits();
            // SAFETY: every buffer holds `n` particles, and a place is only written if it
            // is inside of the map.
            #[allow(unsafe_code)]
            unsafe {
                count_ring::launch_unchecked(
                    client,
                    groups(c.n, CUBE),
                    CubeDim::new_1d(CUBE),
                    arg(&c.state, c.n * 4),
                    params,
                    clock,
                    match &tilts {
                        Some(t) => arg(&t[k], c.n),
                        None => arg(&ring.no_image, 1),
                    },
                    arg(&map, places),
                    c.n as u32,
                    self.step as u32,
                    tau as f32,
                    grid.from as f32,
                    each as f32,
                    grid.wide,
                    grid.round,
                    c.packed,
                    tilts.is_some(),
                );
            }
            // A submission for each chunk, so that none takes long.
            let _ = client.flush();
        };
        ring.chunks.iter().enumerate().for_each(one);
        Some(read_u32(client, &map, places))
    }
}
