//! Drawing a large ring without stepping it, with two writes per tracer
//! instead of four (docs/OPTIMIZATION.md).
//!
//! A tracer lights up to four pixels, two next to each other in each of two
//! rows. Here such a pair shares one word, 16 bits each, so one addition does
//! both. A pair can start at an even or an odd pixel, so each plane of the
//! image has two sets of words. [`unpack`] then writes the usual image.
//!
//! 16 bits hold the light of 4,095 tracers. A pixel with more spills into its
//! neighbour, or off the end, and either way the image has less light than was
//! added. The GPU compares the two sums and, if they differ, draws the image
//! again with [`crate::compact`]'s four writes and stays with those for
//! [`RESTS`] images. So the image is always the same as with four writes.
//!
//! Tracers that splashed off a solid moon shine brighter, and there are many of
//! them in a few pixels. They would spill all the time. So [`crate::solid`] adds
//! them to the image itself, and [`unpack`] adds the others to that.

use crate::compact::{CAM, Chunk, Spot, UNITS, fill, groups, spot};
use crate::context::Client;
use crate::packing::orbit_at;
use crate::wh::{CUBE, arg, turn_angle, upload_u32};
use cubecl::prelude::*;
use cubecl::server::Handle;

/// Images drawn with four writes after one that did not fit.
const RESTS: u32 = 60;
/// Words of [`Pairs::way`]: whether this image takes four writes, and how many
/// more will.
pub(crate) const FOUR: usize = 0;
const REST: usize = 1;
pub(crate) const WAY: usize = 2;
/// Counters for the light added, so that not every cube waits for the same.
pub(crate) const SUMS: usize = 64;
/// Threads per cube of [`unpack`].
const PIXELS: u32 = 256;
/// Most words of an image that one dispatch goes through: a device need not
/// take more than 65,535 cubes in a row. 4K fits into one, 5K does not.
const MOST_PIXELS: usize = 65_535 * PIXELS as usize;

/// Words of one row of pairs in an image `wide` pixels across.
pub(crate) fn half(wide: u32) -> u32 {
    wide / 2 + 1
}

/// Add a tracer's light, [`UNITS`], to the pairs of an image `high` pixels high.
#[cube]
pub(crate) fn add_pairs(pairs: &[Atomic<u32>], s: Spot, high: u32, half: u32, mark: u32) {
    let set = half * high;
    let mut at = s.y * half + (s.x >> 1u32) + (s.x & 1u32) * set;
    if mark > 0u32 {
        at += 2u32 * set;
    }
    let row = (4u32 - s.px) + (s.px << 16u32);
    let above = row * (4u32 - s.py);
    let below = row * s.py;
    if above > 0u32 {
        pairs[at as usize].fetch_add(above);
    }
    if below > 0u32 {
        pairs[(at + half) as usize].fetch_add(below);
    }
}

/// Draw every tracer at step `k` into `pairs`, and add up the light.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn draw_pairs(
    state: &[f32],
    params: &[u32],
    clock: &[u32],
    flags: &[u32],
    cam: &[f32],
    pairs: &[Atomic<u32>],
    added: &[Atomic<u32>],
    way: &[u32],
    n: u32,
    k: u32,
    half: u32,
    #[comptime] orbits: bool,
) {
    let sum = Shared::<[Atomic<u32>]>::new_slice(1usize);
    let lane = UNIT_POS;
    if lane == 0u32 {
        sum[0usize].store(0u32);
    }
    sync_cube();
    let i = ABSOLUTE_POS as u32;
    if i < n && way[FOUR] == 0u32 {
        let b = (i * 4) as usize;
        let o = orbit_at(params, clock, i, orbits);
        let rr = o.r0 * (1.0f32 + state[b]);
        let th = turn_angle(o.turn0 + k * o.rate) + state[b + 3];
        let mark = (flags[i as usize] >> 7u32) & 3u32;
        let s = spot(cam, rr, th, o.vc, state[b + 2]);
        if s.seen {
            add_pairs(pairs, s, cam[22] as u32, half, mark);
            sum[0usize].fetch_add(UNITS);
        }
    }
    sync_cube();
    if lane == 0u32 {
        let v = sum[0usize].load();
        added[(CUBE_POS as u32 % SUMS as u32) as usize].fetch_add(v);
    }
}

/// Add `len` words of what `pairs` holds to the image, from word `from`, and add up
/// their light.
#[cube(launch)]
fn unpack(
    pairs: &[u32],
    image: &mut [u32],
    found: &[Atomic<u32>],
    wide: u32,
    high: u32,
    half: u32,
    from: u32,
    len: u32,
) {
    let sum = Shared::<[Atomic<u32>]>::new_slice(1usize);
    let lane = UNIT_POS;
    if lane == 0u32 {
        sum[0usize].store(0u32);
    }
    sync_cube();
    let at = ABSOLUTE_POS as u32;
    let plane = wide * high;
    if at < len {
        let i = from + at;
        let second = i / plane;
        let j = i - second * plane;
        let y = j / wide;
        let x = j - y * wide;
        let set = half * high;
        let row = second * 2u32 * set + y * half;
        let mut v = (pairs[(row + (x >> 1u32)) as usize] >> ((x & 1u32) * 16u32)) & 65535u32;
        if x > 0u32 {
            let left = x - 1u32;
            let word = pairs[(row + set + (left >> 1u32)) as usize];
            v += (word >> ((left & 1u32) * 16u32)) & 65535u32;
        }
        image[i as usize] += v;
        sum[0usize].fetch_add(v);
    }
    sync_cube();
    if lane == 0u32 {
        let v = sum[0usize].load();
        found[(CUBE_POS as u32 % SUMS as u32) as usize].fetch_add(v);
    }
}

/// Before an image: forget the sums and choose how to draw it.
#[cube(launch)]
fn choose(way: &mut [u32], added: &mut [u32], found: &mut [u32]) {
    let i = ABSOLUTE_POS;
    if i < SUMS {
        added[i] = 0u32;
        found[i] = 0u32;
    }
    if i == 0 {
        let left = way[REST];
        way[FOUR] = 0u32;
        if left > 0u32 {
            way[REST] = left - 1u32;
            way[FOUR] = 1u32;
        }
    }
}

/// After [`unpack`]: if light is missing, the image needs four writes. Both
/// sums are below 2³² ([`crate::compact::Compact::draw`]), and a spill only
/// takes light away, so none goes unnoticed.
#[cube(launch)]
fn judge(way: &mut [u32], added: &[u32], found: &[u32]) {
    if ABSOLUTE_POS == 0 {
        let mut a = 0u32;
        let mut f = 0u32;
        for j in 0..SUMS as u32 {
            a += added[j as usize];
            f += found[j as usize];
        }
        if a != f {
            way[REST] = RESTS;
            way[FOUR] = 1u32;
        }
    }
}

/// Clear `len` words of an image that is drawn with four writes, from `from`.
#[cube(launch)]
fn wipe(image: &mut [u32], way: &[u32], from: u32, len: u32) {
    let i = ABSOLUTE_POS as u32;
    if i < len && way[FOUR] == 1u32 {
        image[(from + i) as usize] = 0u32;
    }
}

/// Two planes of two sets of pairs.
fn words(size: (u32, u32)) -> usize {
    4 * half(size.0) as usize * size.1 as usize
}

/// The buffers of a two-write image of one size.
#[derive(Clone)]
pub(crate) struct Pairs {
    size: (u32, u32),
    /// Where [`add_pairs`] writes, and how many words that is.
    pub pairs: (Handle, usize),
    /// The light added to them, in [`SUMS`] counters.
    pub added: Handle,
    found: Handle,
    /// [`FOUR`] and [`REST`].
    pub way: Handle,
}

impl Pairs {
    /// The buffers for images of `size`, made anew if they had another.
    pub fn sized(kept: &mut Option<Self>, client: &Client, size: (u32, u32)) -> Self {
        if kept.as_ref().is_none_or(|p| p.size != size) {
            *kept = Some(Self {
                size,
                pairs: (client.empty(words(size) * 4), words(size)),
                added: client.empty(SUMS * 4),
                found: client.empty(SUMS * 4),
                way: upload_u32(client, &[0; WAY]),
            });
        }
        kept.clone().expect("made")
    }

    /// Before the tracers are added: choose how to draw, and clear the pairs.
    pub fn begin(&self, client: &Client) {
        choose::launch(
            client,
            CubeCount::Static(1, 1, 1),
            CubeDim::new_1d(SUMS as u32),
            arg(&self.way, WAY),
            arg(&self.added, SUMS),
            arg(&self.found, SUMS),
        );
        fill(client, &self.pairs.0, 0, self.pairs.1, 0);
    }

    /// Draw every tracer at step `k` into `image`, which is clear. Afterwards it
    /// is done, or clear again and marked in [`Self::way`] for a pass with four
    /// writes.
    pub fn draw(&self, client: &Client, chunks: &[Chunk], cam: &Handle, image: &Handle, k: u32) {
        self.begin(client);
        for c in chunks {
            let (params, clock) = c.orbits();
            // SAFETY: every buffer holds `n` tracers. `spot` gives a pixel that
            // has a neighbour to the right and below, whose pairs are inside.
            #[allow(unsafe_code)]
            unsafe {
                draw_pairs::launch_unchecked(
                    client,
                    groups(c.n, CUBE),
                    CubeDim::new_1d(CUBE),
                    arg(&c.state, c.n * 4),
                    params,
                    clock,
                    arg(&c.flags, c.n),
                    arg(cam, CAM),
                    arg(&self.pairs.0, self.pairs.1),
                    arg(&self.added, SUMS),
                    arg(&self.way, WAY),
                    c.n as u32,
                    k,
                    half(self.size.0),
                    c.packed,
                );
            }
        }
        self.end(client, image);
    }

    /// After the tracers were added: add the pairs to `image`, or clear it and
    /// ask for four writes.
    pub fn end(&self, client: &Client, image: &Handle) {
        let (wide, high) = self.size;
        let pixels = (wide * high * 2) as usize;
        let way = || arg(&self.way, WAY);
        let parts = || {
            let from = (0..pixels).step_by(MOST_PIXELS);
            from.map(|from| (from, (pixels - from).min(MOST_PIXELS)))
        };
        for (from, len) in parts() {
            unpack::launch(
                client,
                groups(len, PIXELS),
                CubeDim::new_1d(PIXELS),
                arg(&self.pairs.0, self.pairs.1),
                arg(image, pixels),
                arg(&self.found, SUMS),
                wide,
                high,
                half(wide),
                from as u32,
                len as u32,
            );
        }
        judge::launch(
            client,
            CubeCount::Static(1, 1, 1),
            CubeDim::new_1d(1),
            way(),
            arg(&self.added, SUMS),
            arg(&self.found, SUMS),
        );
        for (from, len) in parts() {
            wipe::launch(
                client,
                groups(len, PIXELS),
                CubeDim::new_1d(PIXELS),
                arg(image, pixels),
                way(),
                from as u32,
                len as u32,
            );
        }
    }
}
