//! What a large ring keeps of each tracer's orbit, in 10 bytes instead of 24.
//!
//! A tracer's constants are its first radius r₀, its speed v_c ∝ r₀^-½, its
//! angle per step h ∝ r₀^-³ᐟ², the same angle as a fraction of a turn, and the
//! angle it starts at. All but the last follow from r₀, but not to the last
//! bit: they were rounded from an r₀ with more digits. So the kernels work them
//! out from a table in integers, which every device does alike, and add a
//! correction of 16 bits that was measured when the ring was made. The result
//! is the constants themselves, bit for bit ([`pack`] checks each).
//!
//! Reading memory is what limits a large ring's speed (docs/OPTIMIZATION.md).

use crate::context::Client;
use crate::wh::{CUBE, arg};
use cubecl::prelude::*;
use cubecl::server::Handle;

/// Pieces of the range of radii, each with its own three curves.
const PIECES: usize = 256;
/// Words of one piece: start, fall and bend of the turn, the angle and the
/// speed.
const ROW: usize = 9;
/// Words before the pieces: the smallest radius's bits, the bits of a radius
/// within its piece, and the units of h and v_c.
const HEAD: usize = 4;
/// Words of the table, which comes before the corrections.
pub(crate) const TABLE: usize = HEAD + PIECES * ROW;
/// Added to the three corrections, which have 8, 4 and 4 bits.
const ZERO: [u32; 3] = [128, 8, 8];

/// Device bytes per tracer: radius, first angle and correction.
pub const BYTES_PER_TRACER: usize = 10;

/// Words of the two buffers for `n` tracers: (r₀, first angle) pairs, and the
/// table with the corrections, two to a word.
pub(crate) fn words(n: usize) -> (usize, usize) {
    (n * 2, TABLE + n.div_ceil(2))
}

/// The constants of one tracer.
#[derive(CubeType, Clone, Copy)]
pub(crate) struct Orbit {
    pub r0: f32,
    pub vc: f32,
    pub h: f32,
    pub turn0: u32,
    pub rate: u32,
}

/// `row`'s curve number `k` at the share `f` of the piece, with `f2` = f², as
/// 32-bit fractions.
#[cube]
fn curve(table: &[u32], row: u32, k: u32, f: u32, f2: u32) -> u32 {
    let at = (row + k * 3u32) as usize;
    table[at] - u32::mul_hi(table[at + 1], f) + u32::mul_hi(table[at + 2], f2)
}

/// Tracer `i`'s constants, from a chunk's two orbit buffers.
#[cube]
pub(crate) fn orbit_at(params: &[u32], clock: &[u32], i: u32, #[comptime] packed: bool) -> Orbit {
    let two = (i * 2) as usize;
    if comptime![packed] {
        let bits = params[two];
        let from = bits - clock[0];
        let shift = clock[1];
        let row = HEAD as u32 + (from >> shift) * ROW as u32;
        let f = from << (32u32 - shift);
        let f2 = u32::mul_hi(f, f);
        let pair = clock[(TABLE as u32 + (i >> 1u32)) as usize];
        let fix = pair >> ((i & 1u32) * 16u32);
        let rate = curve(clock, row, 0u32, f, f2) + (fix & 255u32) - 128u32;
        let h = curve(clock, row, 1u32, f, f2) + ((fix >> 8u32) & 15u32) - 8u32;
        let vc = curve(clock, row, 2u32, f, f2) + ((fix >> 12u32) & 15u32) - 8u32;
        Orbit {
            r0: f32::reinterpret(bits),
            vc: f32::cast_from(vc) * f32::reinterpret(clock[3]),
            h: f32::cast_from(h) * f32::reinterpret(clock[2]),
            turn0: params[two + 1],
            rate,
        }
    } else {
        let b = (i * 4) as usize;
        Orbit {
            r0: f32::reinterpret(params[b]),
            vc: f32::reinterpret(params[b + 1]),
            h: f32::reinterpret(params[b + 2]),
            turn0: clock[two],
            rate: clock[two + 1],
        }
    }
}

/// Write packed orbits out as `wh_polar` keeps them.
#[cube(launch)]
fn expand(params: &[u32], clock: &[u32], full: &mut [u32], turns: &mut [u32], n: u32) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let o = orbit_at(params, clock, i, true);
        let b = (i * 4) as usize;
        full[b] = u32::reinterpret(o.r0);
        full[b + 1] = u32::reinterpret(o.vc);
        full[b + 2] = u32::reinterpret(o.h);
        full[b + 3] = 0u32;
        let two = (i * 2) as usize;
        turns[two] = o.turn0;
        turns[two + 1] = o.rate;
    }
}

/// `n` packed orbits as `wh_polar`'s parameters and clock, in `room` (which
/// must hold `n` tracers) or in new buffers.
pub(crate) fn unpacked(
    client: &Client,
    params: &Handle,
    clock: &Handle,
    n: usize,
    room: &mut Option<(Handle, Handle)>,
) -> (Handle, Handle) {
    let (full, turns) = room
        .get_or_insert_with(|| (client.empty(n * 16), client.empty(n * 8)))
        .clone();
    let (np, nc) = words(n);
    expand::launch(
        client,
        CubeCount::Static((n as u32).div_ceil(CUBE), 1, 1),
        CubeDim::new_1d(CUBE),
        arg(params, np),
        arg(clock, nc),
        arg(&full, n * 4),
        arg(&turns, n * 2),
        n as u32,
    );
    (full, turns)
}

fn mul_hi(a: u32, b: u32) -> u32 {
    ((a as u64 * b as u64) >> 32) as u32
}

/// [`orbit_at`]'s three curves for the radius `bits`: turn, h and v_c, in the
/// table's units and without their corrections.
fn curves(table: &[u32], bits: u32) -> [u32; 3] {
    let (from, shift) = (bits - table[0], table[1]);
    let row = HEAD + (from >> shift) as usize * ROW;
    let f = from << (32 - shift);
    let f2 = mul_hi(f, f);
    [0, 3, 6].map(|k| {
        let [start, fall, bend] = [0, 1, 2].map(|j| table[row + k + j]);
        start
            .wrapping_sub(mul_hi(fall, f))
            .wrapping_add(mul_hi(bend, f2))
    })
}

/// The spacing of f32 near `x`.
fn spacing(x: f32) -> f64 {
    (f32::from_bits(x.to_bits() + 1) - x) as f64
}

/// The table for a ring that has the tracer (r₀, v_c, h) and whose radii go
/// from `low` to `high`, with the units that hold every v_c from `slow` and
/// every h from `short` exactly.
fn table(tracer: [f32; 3], low: f32, high: f32, slow: f32, short: f32) -> Vec<u32> {
    let (mut base, last) = (low.to_bits(), high.to_bits());
    // Radii are told apart by their bits, which grow evenly up to each power
    // of two.
    let mut shift = (32 - (last - base).leading_zeros()).max(9) - 8;
    if base >> 23 != last >> 23 {
        // Saturn's ring goes over one, 0.5: there a piece has to end.
        let even = |shift: u32| base & !((1 << shift) - 1);
        shift += ((last - even(shift)) >> shift >= PIECES as u32) as u32;
        base = even(shift);
    }
    let (unit_h, unit_v) = (spacing(short), spacing(slow));
    let [r, vc, h] = tracer.map(f64::from);
    let (vc, h) = (vc * r.sqrt(), h * r * r.sqrt());
    let turn = 4294967296.0 / std::f64::consts::TAU;
    let curves = [(h * turn, -1.5), (h / unit_h, -1.5), (vc / unit_v, -0.5)];
    let mut t = vec![
        base,
        shift,
        (unit_h as f32).to_bits(),
        (unit_v as f32).to_bits(),
    ];
    for piece in 0..PIECES as u32 {
        let at = |half: u32| {
            let bits = base + (piece << shift) + (half << (shift - 1));
            f32::from_bits(bits) as f64
        };
        let radii = [0, 1, 2].map(at);
        for (scale, power) in curves {
            // Through both ends and the middle: a − fall f + bend f².
            let [a, m, b] = radii.map(|r| scale * r.powf(power));
            let bend = (2.0 * (a + b) - 4.0 * m).max(0.0);
            t.extend([a, a - b + bend, bend].map(|x| x.round() as u32));
        }
    }
    t
}

/// What the table for some tracers depends on: the first one's (r₀, v_c, h),
/// the smallest and largest radius, and the smallest v_c and h.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
    first: [f32; 3],
    low: f32,
    high: f32,
    slow: f32,
    short: f32,
    /// Whether all numbers are positive.
    fits: bool,
}

impl Span {
    pub fn of(orbits: impl Iterator<Item = [f32; 3]>) -> Option<Self> {
        let one = |x: [f32; 3]| Self {
            first: x,
            low: x[0],
            high: x[0],
            slow: x[1],
            short: x[2],
            fits: x.iter().all(|v| v.is_normal() && *v > 0.0),
        };
        orbits.map(one).reduce(Self::and)
    }

    /// With those that come after.
    pub fn and(self, next: Self) -> Self {
        Self {
            first: self.first,
            low: self.low.min(next.low),
            high: self.high.max(next.high),
            slow: self.slow.min(next.slow),
            short: self.short.min(next.short),
            fits: self.fits && next.fits,
        }
    }

    /// The table, unless a number is not positive.
    pub fn table(&self) -> Option<Vec<u32>> {
        let make = || table(self.first, self.low, self.high, self.slow, self.short);
        self.fits.then(make)
    }
}

/// The 16 bits that turn what the table `t` says about a tracer into its own
/// (r₀, v_c, h) and turn per step. `None` if they cannot.
pub(crate) fn correction(t: &[u32], [r0, vc, h]: [f32; 3], rate: u32) -> Option<u32> {
    let [turn, near_h, near_v] = curves(t, r0.to_bits());
    let units = [2, 3].map(|k| f32::from_bits(t[k]));
    // What the kernel turns back into f32 must be the number itself.
    let whole = |v: f32, unit: f32| {
        let steps = (v / unit) as u32;
        (steps as f32 * unit == v).then_some(steps)
    };
    let off = [
        rate.wrapping_sub(turn),
        whole(h, units[0])?.wrapping_sub(near_h),
        whole(vc, units[1])?.wrapping_sub(near_v),
    ];
    let [a, b, c] = [0, 1, 2].map(|k| off[k].wrapping_add(ZERO[k]));
    (a <= 255 && b <= 15 && c <= 15).then_some(a | b << 8 | c << 12)
}

/// Pack `wh_polar`'s parameters (r₀, v_c, h, 0) and clock (first angle, turn
/// per step) into the two buffers of [`orbit_at`]. `None` if any tracer would
/// not come back exactly: then the ring keeps them as they are.
pub(crate) fn pack(params: &[f32], clock: &[u32]) -> Option<(Vec<u32>, Vec<u32>)> {
    let all = params.as_chunks::<4>().0;
    let orbit = |x: &[f32; 4]| [x[0], x[1], x[2]];
    let mut t = Span::of(all.iter().map(orbit))?.table()?;
    let (np, _) = words(all.len());
    let mut two = Vec::with_capacity(np);
    let mut fixes = vec![0u32; all.len().div_ceil(2)];
    for (i, (x, c)) in all.iter().zip(clock.as_chunks::<2>().0).enumerate() {
        fixes[i / 2] |= correction(&t, orbit(x), c[1])? << (i % 2 * 16);
        two.extend([x[0].to_bits(), c[0]]);
    }
    t.extend(fixes);
    Some((two, t))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wh::polar_init;
    use cosmos_core::replay::Header;
    use cosmos_core::scenario::RingKind;
    use cosmos_reference::wh::WhTracers;

    fn ring(kind: RingKind, seed: u64, n: u64) -> (Vec<f32>, Vec<u32>) {
        let (h, sc) = Header::scenario_of(kind, seed, n).unwrap();
        let wh = WhTracers::new(&sc.state, &sc.force, h.dt).unwrap();
        let (_, params, clock) = polar_init(&wh, h.dt).unwrap();
        (params, clock)
    }

    /// As [`orbit_at`] does it.
    fn read(two: &[u32], t: &[u32], i: usize) -> ([f32; 3], [u32; 2]) {
        let fix = t[TABLE + i / 2] >> (i % 2 * 16);
        let [turn, h, v] = curves(t, two[i * 2]);
        let add = |x: u32, bits: u32, zero: u32| x.wrapping_add(bits).wrapping_sub(zero);
        let h = add(h, (fix >> 8) & 15, ZERO[1]) as f32 * f32::from_bits(t[2]);
        let v = add(v, (fix >> 12) & 15, ZERO[2]) as f32 * f32::from_bits(t[3]);
        let turn = add(turn, fix & 255, ZERO[0]);
        ([f32::from_bits(two[i * 2]), v, h], [two[i * 2 + 1], turn])
    }

    #[test]
    fn packed_orbits_come_back_bit_for_bit() {
        let sizes = [(12, 1_000_001), (7, 3), (8, 1)];
        let all = RingKind::ALL.map(|kind| sizes.map(|s| (kind, s)));
        for (kind, (seed, n)) in all.into_iter().flatten() {
            let (params, clock) = ring(kind, seed, n);
            let (two, t) = pack(&params, &clock).expect("a ring packs");
            assert_eq!((two.len(), t.len()), words(n as usize));
            for i in 0..n as usize {
                let (p, c) = read(&two, &t, i);
                assert_eq!(
                    p.map(f32::to_bits),
                    [0, 1, 2].map(|k| params[i * 4 + k].to_bits())
                );
                assert_eq!(c, [clock[i * 2], clock[i * 2 + 1]]);
            }
        }
    }

    /// A tracer that is on no circular orbit of the same planet is not forced
    /// into the table.
    #[test]
    fn orbits_that_do_not_fit_are_refused() {
        let (params, clock) = ring(RingKind::Standard, 12, 1000);
        for k in 0..3 {
            let mut other = params.clone();
            other[4 * 500 + k] *= 1.001;
            assert!(pack(&other, &clock).is_none(), "parameter {k}");
        }
        let mut other = clock.clone();
        other[1001] += 1000;
        assert!(pack(&params, &other).is_none());
        assert!(pack(&[], &[]).is_none());
        let mut lost = params;
        lost[0] = f32::NAN;
        assert!(pack(&lost, &clock).is_none());
    }
}
