//! Pieces of many sizes in the ring patch (research/notes/ring-sizes.md).
//!
//! There are as many of radius a as a^-3, which is what is measured in Saturn's
//! rings, but only from the smallest to `ratio` times that. Lengths in the patch
//! are then in root mean square radii: so many pieces still cover as much of it
//! as equal ones of radius 1. A piece of radius a has the mass a³.
//!
//! The radius belongs to the number of a piece and is stored nowhere. Whoever
//! knows the number works it out in a few steps: the kernels, the shaders
//! (`shaders/cosmos-patch/src/lib.rs`, `own`) and [`Sizes::radius`]. Numbers next
//! to each other have sizes far apart, and any run of them has about the same mix.

use cubecl::prelude::*;

/// 2^32 over the golden ratio.
const TURN: u32 = 2_654_435_769;

/// How much the sizes of the pieces differ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    ratio: f64,
}

impl Sizes {
    /// The largest range that has been compared with another program.
    pub const MOST: f64 = 10.0;

    /// The largest piece is `ratio` times as large as the smallest.
    pub fn new(ratio: f64) -> Self {
        assert!(ratio > 1.0 && ratio <= Self::MOST);
        Self { ratio }
    }

    pub fn ratio(&self) -> f64 {
        self.ratio
    }

    /// Mean square of the radius over the square of the smallest.
    fn square(&self) -> f64 {
        2.0 * self.ratio.ln() / (1.0 - self.ratio.powi(-2))
    }

    /// The smallest and the largest radius.
    pub fn least(&self) -> f64 {
        self.square().sqrt().recip()
    }

    pub fn most(&self) -> f64 {
        self.ratio * self.least()
    }

    /// Pieces larger than this are listed on their own for the light
    /// ([`crate::patch::Shown::large`]). The shaders have it as `SPLIT`.
    pub fn large(&self) -> f64 {
        2.5 * self.least()
    }

    /// Mean of the cubes of all radii: how much heavier the ring is than one of
    /// equal pieces that covers as much.
    pub fn mass(&self) -> f64 {
        let cube = 2.0 * (self.ratio - 1.0) / (1.0 - self.ratio.powi(-2));
        cube * self.least().powi(3)
    }

    /// What [`own_radius`] needs: 1/a² of the largest, and how much more the smallest
    /// has.
    pub fn law(&self) -> [f32; 2] {
        let (low, high) = (self.most().powi(-2), self.least().powi(-2));
        [low as f32, (high - low) as f32]
    }

    /// The radius of the piece with this number.
    pub fn radius(&self, number: u32) -> f64 {
        let [low, span] = self.law().map(f64::from);
        let share = f64::from(number.wrapping_mul(TURN) >> 8) / f64::from(1 << 24);
        (low + span * share).sqrt().recip()
    }
}

/// [`Sizes::radius`] in a kernel, for a number kept as a float. `low` and `span`
/// are [`Sizes::law`].
#[cube]
pub(crate) fn own_radius(number: f32, low: f32, span: f32) -> f32 {
    let h = (number as u32) * 2654435769u32;
    f32::inverse_sqrt(low + span * (f32::cast_from(h >> 8u32) * 5.960_464_5e-8f32))
}

type V4 = Vector<f32, Const<4>>;

/// Resolve all contacts at once, as `patch::contacts` does for equal pieces. The
/// push goes with the masses: of two that touch, the lighter one gets more.
///
/// All pieces are in one table of fine cells. A piece looks through as much of it
/// as the largest one, of radius `most`, may touch it from.
///
/// With `measure`, `tally` gathers per slot this piece's half of the outward flow
/// of y momentum, its number of impulses, and its deepest overlap over the radius
/// of the smaller one. With `listing`, nothing moves: every touching pair is
/// written to `found` instead, after a count.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn contacts(
    pos: &[V4],
    vel: &[V4],
    start: &[u32],
    vel_to: &mut [V4],
    tally: &mut [f32],
    found: &[Atomic<u32>],
    n: u32,
    m: u32,
    size: f32,
    per: f32,
    shift: f32,
    keep: f32,
    push: f32,
    room: u32,
    low: f32,
    span: f32,
    most: f32,
    #[comptime] measure: bool,
    #[comptime] listing: bool,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let p = pos[i as usize];
        let x = p.extract(0usize);
        let y = p.extract(1usize);
        let z = p.extract(2usize);
        let own = own_radius(p.extract(3usize), low, span);
        let mass = own * own * own;
        let q = vel[i as usize];
        let u = q.extract(0usize);
        let v = q.extract(1usize);
        let w = q.extract(2usize);
        let mut du = 0.0f32;
        let mut dv = 0.0f32;
        let mut dw = 0.0f32;
        let mut flow = 0.0f32;
        let mut hits = 0.0f32;
        let mut deep = 0.0f32;
        let cells = f32::cast_from(m);
        let wide = size / cells;
        let reach = own + most;
        let gx = (x * per + 0.5f32) * cells;
        let mut column = f32::floor(gx - reach / wide);
        let last = f32::floor(gx + reach / wide);
        while column <= last {
            // How far away its nearest edge is, and how far along it to look.
            let mut gap = 0.0f32;
            if column > gx {
                gap = (column - gx) * wide;
            }
            if column + 1.0f32 < gx {
                gap = (gx - column - 1.0f32) * wide;
            }
            let far = f32::sqrt(f32::max(reach * reach - gap * gap, 0.0f32));
            // Past an edge it is a far column, seen `turn` patches away.
            let mut col = column;
            let mut turn = 0.0f32;
            if col < 0.0f32 {
                col += cells;
                turn = 1.0f32;
            }
            if col >= cells {
                col -= cells;
                turn = -1.0f32;
            }
            let row = col as u32 * m;
            let px = x + turn * size;
            let mut py = y - turn * shift;
            py -= size * f32::round(py * per);
            let first = f32::floor(((py - far) * per + 0.5f32) * cells);
            let end = f32::floor(((py + far) * per + 0.5f32) * cells);
            // The run inside the patch, then what is left of it past the lower
            // or the upper edge.
            #[unroll]
            for part in 0..2u32 {
                let mut from = first;
                let mut to = end;
                let mut qy = py;
                let mut any = true;
                if comptime![part == 0] {
                    from = f32::max(from, 0.0f32);
                    to = f32::min(to, cells - 1.0f32);
                } else {
                    any = false;
                    if first < 0.0f32 {
                        from = first + cells;
                        to = cells - 1.0f32;
                        qy = py + size;
                        any = true;
                    }
                    if end > cells - 1.0f32 {
                        from = 0.0f32;
                        to = end - cells;
                        qy = py - size;
                        any = true;
                    }
                }
                if any {
                    let mut j = start[(row + from as u32) as usize];
                    let stop = start[(row + to as u32 + 1u32) as usize];
                    while j < stop {
                        let o = pos[j as usize];
                        let dx = px - o.extract(0usize);
                        let dy = qy - o.extract(1usize);
                        let dz = z - o.extract(2usize);
                        let r2 = dx * dx + dy * dy + dz * dz;
                        let other = own_radius(o.extract(3usize), low, span);
                        let touch = own + other;
                        if r2 < touch * touch && j != i {
                            if comptime![measure] {
                                let into = (touch - f32::sqrt(r2)) / f32::min(own, other);
                                deep = f32::max(deep, into);
                            }
                            if comptime![listing] {
                                let a = p.extract(3usize);
                                let b = o.extract(3usize);
                                if a < b {
                                    let k = found[0].fetch_add(1u32);
                                    if k < room {
                                        found[(1u32 + 2u32 * k) as usize].store(a as u32);
                                        found[(2u32 + 2u32 * k) as usize].store(b as u32);
                                    }
                                }
                            } else if r2 > 0.0f32 {
                                let e = vel[j as usize];
                                let open = (u - e.extract(0usize)) * dx
                                    + (v - e.extract(1usize) - 1.5f32 * dx) * dy
                                    + (w - e.extract(2usize)) * dz;
                                if open < 0.0f32 {
                                    let r = f32::sqrt(r2);
                                    let closing = 0.0f32 - open / r;
                                    let apart = f32::max(keep * closing, push * (touch - r));
                                    let heavy = other * other * other;
                                    let give = heavy / (heavy + mass) * (apart + closing) / r;
                                    du += give * dx;
                                    dv += give * dy;
                                    dw += give * dz;
                                    if comptime![measure] {
                                        flow += 0.5f32 * mass * give * dx * dy;
                                        hits += 1.0f32;
                                    }
                                }
                            }
                        }
                        j += 1u32;
                    }
                }
            }
            column += 1.0f32;
        }
        if comptime![!listing] {
            let mut out = V4::new(0.0f32);
            out.insert(0usize, u + du);
            out.insert(1usize, v + dv);
            out.insert(2usize, w + dw);
            vel_to[i as usize] = out;
            if comptime![measure] {
                let t = (i * 4) as usize;
                tally[t] += flow;
                tally[t + 1] += hits;
                if deep > tally[t + 2] {
                    tally[t + 2] = deep;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers of radii fall as they should, any run of numbers has the same
    /// mix, and together they cover what equal ones would.
    #[test]
    fn the_sizes_are_those_of_the_law() {
        for ratio in [2.0, 5.0, 10.0] {
            let s = Sizes::new(ratio);
            assert!((s.most() / s.least() - ratio).abs() < 1e-12);
            for from in [0u32, 12_345, 1_500_000] {
                let n = 20_000;
                let all: Vec<f64> = (from..from + n).map(|k| s.radius(k)).collect();
                let mean = |p: i32| all.iter().map(|a| a.powi(p)).sum::<f64>() / f64::from(n);
                assert!((mean(2) - 1.0).abs() < 2e-3, "{ratio}: {}", mean(2));
                assert!((mean(3) / s.mass() - 1.0).abs() < 5e-3, "{ratio}");
                let most = s.most() * (1.0 + 1e-6);
                assert!(
                    all.iter()
                        .all(|a| (s.least() * 0.999_999..most).contains(a))
                );
                // Those above twice the smallest, by the law.
                let share = all.iter().filter(|a| **a > 1.5 * s.least()).count() as f64;
                let known = (1.5f64.powi(-2) - ratio.powi(-2)) / (1.0 - ratio.powi(-2));
                assert!((share / f64::from(n) - known).abs() < 1e-3);
            }
        }
    }
}
