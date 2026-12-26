//! The standard ring in blocks, so that several threads can make it at once.
//!
//! [`crate::scenario::ring_fixture`] draws one tracer after another from one
//! stream of random numbers, and [`crate::hash::state_hash`] runs over all
//! their bytes in order. Both are the same here, to the last bit:
//!
//! - A quick pass over the stream finds where each block starts ([`Scan`]).
//!   From there a thread makes the block by itself ([`fill`]).
//! - FNV-1a is h ← (h ⊕ byte)·P. Only the low byte l of h meets the data, so a
//!   block of n bytes turns h into (h − l)·Pⁿ + F(l), where F(l) is the block
//!   hashed from l alone. What l is at the start of a block follows from the
//!   blocks before it. Its low four bits depend on nothing above them, so a
//!   block first finds out where each of their 16 values leads ([`Links::low`]),
//!   then the same for the next four bits ([`Links::high`]), and then it can be
//!   hashed ([`Links::sum`]). [`Chain`] puts the blocks together.

use crate::hash::{FNV_PRIME, head};
use crate::rng::Rng;
use crate::scenario::{RING_MOON_A, RingKind, Scenario, ring_bodies, ring_tracer, skip_tracer};
use crate::vec3::Vec3;

/// Tracers in a block. The last one may have fewer.
pub const BLOCK: usize = 8192;
/// Parts of a block that are hashed side by side, which a processor does about
/// as fast as one.
const PARTS: usize = 4;
/// Number of the first tracer.
const FIRST_ID: u32 = 2;
/// Bytes hashed for one tracer: number, position and velocity.
const BYTES: u32 = 52;

/// A tracer's x and y, and its velocity along them. The ring is flat.
pub type Row = [f64; 4];

/// Finds where the blocks of a ring start in its stream of random numbers.
pub struct Scan {
    rng: Rng,
    left: usize,
    /// Tracers in a chunk, and those left in this one.
    chunk: usize,
    here: usize,
}

impl Scan {
    /// No block crosses a multiple of `chunk` tracers.
    pub fn new(seed: u64, tracers: usize, chunk: usize) -> Self {
        assert!(chunk > 0);
        Self {
            rng: Rng::new(seed),
            left: tracers,
            chunk,
            here: chunk,
        }
    }
}

/// The start of each block and its number of tracers.
impl Iterator for Scan {
    type Item = (Rng, usize);

    fn next(&mut self) -> Option<(Rng, usize)> {
        let now = self.left.min(self.here).min(BLOCK);
        if now == 0 {
            return None;
        }
        let start = self.rng.clone();
        for _ in 0..now {
            skip_tracer(&mut self.rng);
        }
        self.left -= now;
        self.here -= now;
        if self.here == 0 {
            self.here = self.chunk;
        }
        Some((start, now))
    }
}

/// Everything of a ring of this kind but its tracers.
pub fn frame(kind: RingKind, tracers: usize, seed: u64) -> Scenario {
    ring_bodies(kind, tracers, seed, true, RING_MOON_A)
}

/// Make the tracers of a block from its start in the stream, about a planet
/// with this position and velocity.
pub fn fill(kind: RingKind, mut start: Rng, planet: (Vec3, Vec3), rows: &mut [Row]) {
    for row in rows {
        let (r, v) = ring_tracer(kind, &mut start, planet);
        *row = [r.x, r.y, v.x, v.y];
    }
}

/// Something that meets the bytes of a tracer in the order in which they are
/// hashed, each as the low eight bits of a word.
trait Take: Copy {
    fn byte(self, b: u64) -> Self;
    /// Eight bytes that are zero.
    fn zeros(self) -> Self;
}

/// Take one tracer each, by number and [`Row`], into `N` states. All of them
/// take a byte before the next, so that the processor works on all at once.
#[inline(always)]
fn take<S: Take, const N: usize>(mut s: [S; N], id: [u32; N], rows: [&Row; N]) -> [S; N] {
    let bytes = |mut s: [S; N], words: [u64; N], n: u32| {
        for k in 0..n {
            for p in 0..N {
                s[p] = s[p].byte(words[p] >> (8 * k));
            }
        }
        s
    };
    s = bytes(s, id.map(u64::from), 4);
    for pair in [0, 2] {
        s = bytes(s, rows.map(|r| r[pair].to_bits()), 8);
        s = bytes(s, rows.map(|r| r[pair + 1].to_bits()), 8);
        s = s.map(S::zeros);
    }
    s
}

/// Take `rows`, whose first is tracer `first` of the ring, into one state for
/// each part.
fn walk<S: Take>(first: usize, rows: &[Row], mut states: [S; PARTS]) -> [S; PARTS] {
    let size = part(rows.len());
    let id = |p: usize, k: usize| FIRST_ID + (first + p * size + k) as u32;
    let parts: [&[Row]; PARTS] = std::array::from_fn(|p| {
        let from = (p * size).min(rows.len());
        &rows[from..(from + size).min(rows.len())]
    });
    // The last part may be shorter.
    let together = parts[PARTS - 1].len();
    let [a, b, c, d] = parts.map(|x| &x[..together]);
    for (k, (((a, b), c), d)) in a.iter().zip(b).zip(c).zip(d).enumerate() {
        states = take(states, [0, 1, 2, 3].map(|p| id(p, k)), [a, b, c, d]);
    }
    for (p, s) in states.iter_mut().enumerate() {
        for (k, row) in parts[p].iter().enumerate().skip(together) {
            [*s] = take([*s], [id(p, k)], [row]);
        }
    }
    states
}

/// Tracers in each part of a block of `n`, but for the last.
fn part(n: usize) -> usize {
    n.div_ceil(PARTS)
}

/// The hash itself.
impl Take for u64 {
    #[inline(always)]
    fn byte(self, b: u64) -> Self {
        (self ^ (b & 255)).wrapping_mul(FNV_PRIME)
    }

    #[inline(always)]
    fn zeros(self) -> Self {
        self.wrapping_mul(const { FNV_PRIME.wrapping_pow(8) })
    }
}

/// Sixteen numbers of four bits in a word: 0 to 15, and 1 each.
const EVERY: u64 = 0xfedc_ba98_7654_3210;
const ONES: u64 = 0x1111_1111_1111_1111;
/// Sixteen times the same number. Looking it up is faster than multiplying.
static SAME: [u64; 16] = {
    let mut all = [0; 16];
    let mut k = 0;
    while k < 16 {
        all[k] = k as u64 * ONES;
        k += 1;
    }
    all
};

fn digits(x: u64) -> [u8; 16] {
    std::array::from_fn(|k| (x >> (4 * k)) as u8 & 15)
}

/// Add sixteen numbers to sixteen, each modulo 16.
#[inline(always)]
fn add(a: u64, b: u64) -> u64 {
    const LESS: u64 = 7 * ONES;
    ((a & LESS) + (b & LESS)) ^ ((a ^ b) & !LESS)
}

/// Sixteen numbers times 3, which is P in the low four bits.
#[inline(always)]
fn thrice(a: u64) -> u64 {
    add(a, (a & (7 * ONES)) << 1)
}

/// The low four bits of the hash, for their 16 possible starts.
#[derive(Clone, Copy)]
struct Low(u64);

impl Take for Low {
    #[inline(always)]
    fn byte(self, b: u64) -> Self {
        Self(thrice(self.0 ^ SAME[(b & 15) as usize]))
    }

    #[inline(always)]
    fn zeros(self) -> Self {
        const { assert!(FNV_PRIME.wrapping_pow(8) & 15 == 1) };
        self
    }
}

/// The low four bits, which are known, and the next four for their 16 possible
/// starts.
#[derive(Clone, Copy)]
struct High {
    low: u64,
    high: u64,
}

impl Take for High {
    #[inline(always)]
    fn byte(self, b: u64) -> Self {
        // (16 high + low)·P: the low bits carry over into the high ones.
        let low = (self.low ^ (b & 15)) * (FNV_PRIME & 255);
        let high = thrice(self.high ^ SAME[(b >> 4 & 15) as usize]);
        Self {
            low: low & 15,
            high: add(high, SAME[(low >> 4 & 15) as usize]),
        }
    }

    #[inline(always)]
    fn zeros(self) -> Self {
        const { assert!(FNV_PRIME.wrapping_pow(8) & 255 == 33) };
        Self {
            high: add(self.high, SAME[((2 * self.low) & 15) as usize]),
            ..self
        }
    }
}

/// Where the 16 values of four bits lead, for each part of a block.
type Leads = [[u8; 16]; PARTS];

/// What a block does to the hash, found out in three steps.
#[derive(Clone, Debug, Default)]
pub struct Links {
    /// Low four bits to low four bits.
    low: Leads,
    /// The next four bits to the low byte.
    high: Leads,
    /// The low byte at the start of each part, and the part hashed from it.
    starts: [u8; PARTS],
    sums: [u64; PARTS],
    /// Bytes in each part.
    bytes: [u32; PARTS],
}

impl Links {
    /// The first step, for `rows` whose first is tracer `first` of the ring.
    pub fn low(first: usize, rows: &[Row]) -> Self {
        let size = part(rows.len());
        let of = |p: usize| rows.len().saturating_sub(p * size).min(size) as u32;
        Self {
            low: walk(first, rows, [Low(EVERY); PARTS]).map(|x| digits(x.0)),
            bytes: std::array::from_fn(|p| of(p) * BYTES),
            ..Self::default()
        }
    }

    /// The second step, once the low four bits at the start are known.
    pub fn high(&mut self, first: usize, rows: &[Row], mut low: u8) {
        let from = self.low.map(|lead| {
            let now = low as u64;
            low = lead[low as usize];
            High {
                low: now,
                high: EVERY,
            }
        });
        let ends = walk(first, rows, from);
        self.high = ends.map(|e| digits(e.high).map(|h| h << 4 | e.low as u8));
    }

    /// The third step, once the low byte at the start is known.
    pub fn sum(&mut self, first: usize, rows: &[Row], mut start: u8) {
        self.starts = self.high.map(|lead| {
            let now = start;
            start = lead[(start >> 4) as usize];
            now
        });
        self.sums = walk(first, rows, self.starts.map(u64::from));
    }
}

/// Puts the blocks of a ring together. Each step takes the blocks in order.
#[derive(Clone, Debug)]
pub struct Chain {
    low: u8,
    byte: u8,
    hash: u64,
}

impl Chain {
    /// Before the first block of a ring with this [`frame`].
    pub fn new(frame: &Scenario, tracers: usize) -> Self {
        let hash = head(&frame.state, tracers).finish();
        Self {
            low: hash as u8 & 15,
            byte: hash as u8,
            hash,
        }
    }

    /// The low four bits at the start of the next block, which has taken its
    /// first step.
    pub fn low(&mut self, block: &Links) -> u8 {
        let now = self.low;
        self.low = block.low.iter().fold(now, |l, lead| lead[l as usize]);
        now
    }

    /// The low byte at the start of the next block, which has taken its second
    /// step.
    pub fn byte(&mut self, block: &Links) -> u8 {
        let now = self.byte;
        let lead = |b: u8, lead: &[u8; 16]| lead[(b >> 4) as usize];
        self.byte = block.high.iter().fold(now, lead);
        now
    }

    /// Take in the next block, which has taken all three steps.
    pub fn add(&mut self, block: &Links) {
        for p in 0..PARTS {
            let start = block.starts[p] as u64;
            debug_assert_eq!(self.hash & 255, start);
            let power = FNV_PRIME.wrapping_pow(block.bytes[p]);
            let above = self.hash.wrapping_sub(start);
            self.hash = above.wrapping_mul(power).wrapping_add(block.sums[p]);
        }
    }

    /// The ring's [`crate::hash::state_hash`], once all blocks are in.
    pub fn hash(&self) -> u64 {
        self.hash
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash::state_hash;
    use crate::scenario::ring_of_kind;

    /// The hash of a ring made in blocks, and its tracers.
    fn in_blocks(kind: RingKind, n: usize, seed: u64, chunk: usize) -> (u64, Vec<Row>) {
        let sc = frame(kind, n, seed);
        let planet = (sc.state.massive.pos[0], sc.state.massive.vel[0]);
        let blocks: Vec<_> = Scan::new(seed, n, chunk)
            .map(|(start, len)| {
                let mut rows = vec![[0.0; 4]; len];
                fill(kind, start, planet, &mut rows);
                rows
            })
            .collect();
        let at = |k: usize| blocks[..k].iter().map(Vec::len).sum::<usize>();
        let mut chain = Chain::new(&sc, n);
        // Each step for all blocks, the last block first.
        let all = blocks.iter().enumerate();
        let mut links: Vec<_> = all.rev().map(|(k, b)| Links::low(at(k), b)).collect();
        links.reverse();
        let lows: Vec<_> = links.iter().map(|l| chain.low(l)).collect();
        for (k, l) in links.iter_mut().enumerate().rev() {
            l.high(at(k), &blocks[k], lows[k]);
        }
        let bytes: Vec<_> = links.iter().map(|l| chain.byte(l)).collect();
        for (k, l) in links.iter_mut().enumerate().rev() {
            l.sum(at(k), &blocks[k], bytes[k]);
        }
        links.iter().for_each(|l| chain.add(l));
        (chain.hash(), blocks.concat())
    }

    #[test]
    fn blocks_make_the_same_ring() {
        let sizes = [
            (1, 1, 1),
            (2, 12, 10),
            (5, 3, 2),
            (BLOCK - 1, 12, BLOCK),
            (BLOCK, 7, BLOCK),
            (BLOCK + 1, 12, 1_000_000),
            (100_003, 12, 33_000),
        ];
        let all = RingKind::ALL.map(|kind| sizes.map(|s| (kind, s)));
        for (kind, (n, seed, chunk)) in all.into_iter().flatten() {
            let sc = ring_of_kind(kind, n, seed);
            let (hash, rows) = in_blocks(kind, n, seed, chunk);
            assert_eq!(hash, state_hash(&sc.state), "{kind:?}, {n}, seed {seed}");
            assert_eq!(rows.len(), n);
            let t = &sc.state.tracers;
            for (k, row) in rows.iter().enumerate() {
                let same = [t.pos[k].x, t.pos[k].y, t.vel[k].x, t.vel[k].y];
                assert_eq!(row.map(f64::to_bits), same.map(f64::to_bits));
                // What is hashed as zeros.
                assert_eq!([t.pos[k].z, t.vel[k].z].map(f64::to_bits), [0; 2]);
                assert_eq!(t.id[k].0, FIRST_ID + k as u32);
            }
        }
    }
}
