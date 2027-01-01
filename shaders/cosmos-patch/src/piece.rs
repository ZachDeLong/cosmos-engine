//! One piece of ice in the picture: which lump of `shape.rs` it is, how it is
//! turned, where a line of sight meets it, and what light it sends back
//! (research/notes/ring-pieces.md).
//!
//! It keeps the place and, within `LEAST` and `MOST`, the size of the sphere
//! that collides. Too small on the screen to show its relief, it is that
//! sphere, with the light of the lumps on average.

use super::*;
use crate::shape::{MOST, SHAPES};

pub type Lumps = Image!(cube, type = f32, sampled, arrayed);
pub type Block = Image!(3D, type = f32, sampled);

/// Of a texel of the largest level of the lumps, as an angle.
const TEXEL: f32 = 0.006_136;

/// Sunlight on a surface that faces it, seen from beside the Sun.
const SUNLIGHT: f32 = 3.5;
/// The colour of the A and B rings in sunlight taken as white, which differ by
/// less than 3% from it, and how much of the light the stuff itself sends back.
pub const ICE: Vec3 = vec3(0.873, 0.797, 0.610);
/// The colour of the planet, brightness 1.
const PLANET: Vec3 = vec3(1.10, 0.99, 0.78);

/// Which lump, and its own three axes in the world.
#[derive(Copy, Clone)]
pub struct Piece {
    kind: f32,
    a: Vec3,
    b: Vec3,
    c: Vec3,
}

/// How particle `number` is turned, any way as likely as the next.
pub fn turn(number: u32) -> Vec4 {
    let u = hash(number.wrapping_mul(3) + 0x1d3);
    let (s, t) = ((1.0 - u).sqrt(), u.sqrt());
    let a = 6.283_185_3 * hash(number.wrapping_mul(5) + 0x7a1);
    let b = 6.283_185_3 * hash(number.wrapping_mul(11) + 0x3c7);
    vec4(s * a.sin(), s * a.cos(), t * b.sin(), t * b.cos())
}

/// Which lump particle `number` is, whose radius is `own`. Chips and slabs are
/// more often small, and large ones more often heaps of blocks: `shape::raw` has
/// them in this order. If all are equal, each lump is as likely as the next.
pub fn kind(number: u32, own: f32) -> f32 {
    let x = hash(number.wrapping_mul(17) + 0x99);
    let x = x.powf(own.max(0.6).min(2.2).powf(-0.8));
    (x * SHAPES as f32).min(SHAPES as f32 - 0.5).floor()
}

pub fn piece(kind: f32, q: Vec4) -> Piece {
    let (x, y, z, w) = (q.x, q.y, q.z, q.w);
    Piece {
        kind,
        a: vec3(
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - z * w),
            2.0 * (x * z + y * w),
        ),
        b: vec3(
            2.0 * (x * y + z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - x * w),
        ),
        c: vec3(
            2.0 * (x * z - y * w),
            2.0 * (y * z + x * w),
            1.0 - 2.0 * (x * x + y * y),
        ),
    }
}

impl Piece {
    fn own(&self, d: Vec3) -> Vec3 {
        vec3(self.a.dot(d), self.b.dot(d), self.c.dot(d))
    }

    fn world(&self, d: Vec3) -> Vec3 {
        self.a * d.x + self.b * d.y + self.c * d.z
    }
}

/// How much of its relief a piece shows whose radius is `px` pixels.
pub fn relief(px: f32) -> f32 {
    smoothstep(2.5, 6.0, px)
}

/// The level of the lumps in which a texel is about a pixel.
pub fn level(px: f32) -> f32 {
    (-(px * TEXEL).log2() - 0.4).max(0.0)
}

/// How far out the surface is in the direction `n` of the lump's own axes.
fn height(lumps: &Lumps, smp: &Sampler, kind: f32, n: Vec3, level: f32, relief: f32) -> f32 {
    let one: Vec4 = lumps.sample_by_lod(*smp, n.extend(kind), level);
    1.0 + relief * (one.w - 1.0)
}

/// Where the line of sight `dir` first meets the piece, whose middle is at `to`
/// from the eye and whose sphere has the radius `r`; negative if it does not.
#[allow(clippy::too_many_arguments)]
pub fn meets(
    lumps: &Lumps,
    smp: &Sampler,
    p: &Piece,
    dir: Vec3,
    to: Vec3,
    r: f32,
    px: f32,
    steps: u32,
) -> f32 {
    let relief = relief(px);
    let most = 1.0 + (MOST - 1.0) * relief;
    let along = to.dot(dir) / r;
    let miss = (dir * along) - to / r;
    let near = miss.dot(miss);
    let rest = most * most - near;
    if rest < 0.0 {
        return -1.0;
    }
    if relief <= 0.0 {
        return (along - rest.sqrt()) * r;
    }
    let (miss, dir) = (p.own(miss), p.own(dir));
    // One level, not two: half the work.
    let level = (level(px) + 0.5).floor();
    let end = rest.sqrt();
    // From the middle of the line on: negative before it.
    let mut s = -end;
    // So close counts as met. Half a pixel makes the piece larger by that all around,
    // which only small ones need.
    let small = (0.5 - 0.25 * smoothstep(12.0, 24.0, px)) / px;
    let mut before = 0.0;
    let mut last = 1.0f32;
    let mut k = 0;
    while k < steps {
        let q = miss + dir * s;
        let l = q.length();
        let n = q / l;
        let one: Vec4 = lumps.sample_by_lod(*smp, n.extend(p.kind), level);
        let over = l - 1.0 - relief * (one.w - 1.0);
        if over < small {
            // Between this place and the one before, if it went too far.
            if over < 0.0 && k > 0 {
                s -= before * (-over / (last - over));
            }
            return (along + s) * r;
        }
        if s > end {
            return -1.0;
        }
        // As far as to where the surface would be if it went on as it does
        // below this place, but not much further than it is away. Too far is
        // made up for above.
        let nears = -dir.dot(n - one.truncate() * (relief / l));
        before = (over / nears.max(0.5)).max(small);
        last = over;
        s += before;
        k += 1;
    }
    // Still close to it: it is there, or an edge runs along the line of sight.
    if last < 0.008 + small && s < 0.6 * end {
        (along + s) * r
    } else {
        -1.0
    }
}

/// How far the line of sight stays outside of the piece, or how deep it goes
/// in, in its radii, for its outline.
pub fn misses(
    lumps: &Lumps,
    smp: &Sampler,
    p: &Piece,
    dir: Vec3,
    to: Vec3,
    r: f32,
    px: f32,
) -> f32 {
    let relief = relief(px);
    let along = to.dot(dir) / r;
    let miss = p.own((dir * along) - to / r);
    let dir = p.own(dir);
    let level = (level(px) + 0.5).floor();
    let at = |x: f32| -> f32 {
        let q = miss + dir * x;
        let l = q.length().max(1.0e-3);
        let one: Vec4 = lumps.sample_by_lod(*smp, (q / l).extend(p.kind), level);
        let over = l - 1.0 - relief * (one.w - 1.0);
        // Measured across the surface and not along the radius.
        let slope = one.truncate() * relief;
        over / (1.0 + slope.dot(slope)).sqrt()
    };
    let mut least = 9.0f32;
    let mut best = 0.0;
    let mut k = 0;
    while k < 5 {
        let x = 0.2 * (k as f32 - 2.0);
        let over = at(x);
        if over < least {
            least = over;
            best = x;
        }
        k += 1;
    }
    // Large ones closer: between the places beside the best, ever finer.
    let mut step = 0.1;
    let mut k = 0;
    while k < 4 && step * step * px > 0.4 {
        let (a, b) = (at(best - step), at(best + step));
        if a < least && a <= b {
            least = a;
            best -= step;
        } else if b < least {
            least = b;
            best += step;
        }
        step *= 0.5;
        k += 1;
    }
    least
}

/// How far the edge of a piece's shadow is from its middle, towards `way`.
pub fn edge(lumps: &Lumps, smp: &Sampler, p: &Piece, way: Vec3, level: f32) -> f32 {
    height(lumps, smp, p.kind, p.own(way), level, 1.0)
}

/// What a line of sight sees of a piece.
pub struct Surface {
    /// Its normal, and the place seen from the middle, in radii.
    pub normal: Vec3,
    pub at: Vec3,
    pub base: Vec3,
    /// Share of the light from all around, and of the Sun, that its own relief
    /// lets through.
    pub open: f32,
    pub lit: f32,
}

/// The surface at `at` from the middle, in radii, of a piece that is `px` pixels
/// large and has the radius `own`. `fine` is 0 for the simpler grade.
#[allow(clippy::too_many_arguments)]
pub fn surface(
    lumps: &Lumps,
    hollows: &Lumps,
    frost: &Block,
    smp: &Sampler,
    p: &Piece,
    number: u32,
    own: f32,
    at: Vec3,
    px: f32,
    to_eye: Vec3,
    sun: Vec3,
    fine: f32,
) -> Surface {
    let round = at.normalize();
    let relief = relief(px);
    // Nobody has measured how much one piece differs from the next. Parts of the
    // B ring send back from 0.45 to 0.75 of the light, and so do these. In
    // colour they hardly differ.
    let bright = 0.75 + 0.50 * hash(number.wrapping_mul(13) + 0x71);
    let red = 0.03 * (hash(number.wrapping_mul(7) + 0x5bd1) - 0.5);
    let mut out = Surface {
        normal: round,
        at: round,
        base: ICE * bright * vec3(1.0 + red, 1.0, 1.0 - 2.0 * red),
        open: 1.0,
        lit: 1.0,
    };
    if relief <= 0.0 {
        return out;
    }
    // Seen at a slant, a pixel is wider on the ground, and lit at a slant every
    // grain is black or white. Detail finer than a pixel would flicker.
    let slant = |x: f32| -(x.max(0.12).min(1.0)).log2();
    let coarser = 0.2 + 0.7 * slant(round.dot(to_eye)) + 0.3 * slant(round.dot(sun).abs() + 0.15);
    let level = (-(px * TEXEL).log2() - 0.4 + coarser).max(0.0);
    let n = p.own(round);
    let one: Vec4 = lumps.sample_by_lod(*smp, n.extend(p.kind), level);
    let high = 1.0 + relief * (one.w - 1.0);
    let q = n * high;
    let mut slope = one.truncate() * (relief / high);
    // Kept half as fine.
    let hollow: Vec4 = hollows.sample_by_lod(*smp, n.extend(p.kind), (level - 1.0).max(0.0));

    // Frost at every scale that a pixel can show, each layer as steep as the
    // last. The levels of the block let it fade before it is too fine.
    let mut grain = 0.0;
    let mut deep = 0.0;
    // Large ones have gathered more of it.
    let steep = (0.22 + 0.34 * hollow.z) * (1.0 + 0.35 * smoothstep(1.2, 3.0, own));
    if fine > 0.0 {
        // The grains are as large on all pieces: finer against a large one.
        let mut wide = 0.62 / own.max(0.8);
        // The mean of the whole block.
        let mean: Vec4 = frost.sample_by_lod(*smp, q, 16.0);
        let mut k = 0;
        while k < 4 {
            // Pixels along the block.
            let shown = px * wide;
            if shown < 5.0 {
                break;
            }
            let at = q / wide + vec3(0.37, 0.71, 0.13) * (k as f32 + p.kind);
            let one: Vec4 =
                frost.sample_by_lod(*smp, at, ((64.0 / shown).log2() + coarser).max(0.0));
            slope += one.truncate() * (steep * relief);
            grain += one.w;
            deep += one.w - mean.w;
            wide *= 0.21;
            k += 1;
        }
        slope -= n * slope.dot(n);
    }
    let normal = (n - slope).normalize();
    out.normal = p.world(normal);
    out.at = round * high;
    // Light from all around does not reach in between the grains.
    // Never more than all of it: the light of what blocks it would be negative.
    let sky = (hollow.x * (1.0 + 0.28 * deep).max(0.4)).min(1.0);
    out.open = 1.0 + (sky - 1.0) * relief;
    // What lies in the hollows is a little darker and redder than what stands
    // out and gets knocked off.
    let worn = (hollow.y - 0.5) * relief;
    // Bare ice and frost are brighter than rubble.
    let clean = 1.0 + 0.14 * (0.5 - hollow.z) * relief;
    out.base *= vec3(1.0 + 0.18 * worn, 1.0 + 0.24 * worn, 1.0 + 0.32 * worn)
        * (clean * (1.0 + 0.10 * grain));

    // Its own shadow.
    if fine > 0.0 && normal.dot(p.own(sun)) > 0.0 {
        let s = p.own(sun);
        let up = q.dot(s);
        let far = (MOST * MOST - q.dot(q) + up * up).max(0.0).sqrt() - up;
        let from = q + (n * 0.6 + normal * 0.4) * (0.006 + 0.5 / px);
        let mut hidden = 0.0f32;
        let mut k = 0;
        let steps = if px < 90.0 {
            6
        } else if px < 260.0 {
            8
        } else {
            12
        };
        while k < steps {
            let x = (k as f32 + 0.6) / steps as f32;
            let t = far * x * x.sqrt();
            let c = from + s * t;
            let l = c.length();
            let deep = height(
                lumps,
                smp,
                p.kind,
                c / l,
                (level + 1.5 * x + 0.5).floor(),
                relief,
            ) - l;
            hidden = hidden.max(deep / (0.010 + 0.06 * t + 1.2 / px));
            k += 1;
        }
        out.lit = 1.0 - relief * smoothstep(0.0, 1.0, hidden);
    }
    out
}

/// Light from ice of colour `base` with the normal `n` towards `to_eye`. `lit`
/// is the share of sunlight that arrives, `open` the share of the sky that is
/// not blocked, `beside` the light of what blocks it. `shown` is how much of
/// the relief the picture has: the shadows in the rest darken it.
#[allow(clippy::too_many_arguments)]
pub fn light(
    view: &View,
    base: Vec3,
    n: Vec3,
    to_eye: Vec3,
    lit: f32,
    open: f32,
    beside: f32,
    shown: f32,
) -> Vec3 {
    let sun = view.sun.truncate();
    let across = to_eye.dot(sun).max(-1.0).min(1.0);
    let angle = across.acos();
    // The further from the Sun one looks from, the more of the small shadows
    // shows. Straight along the light there are none, and a little more comes
    // back.
    // Fitted so that a piece as a whole follows (180 - angle)^3.09, large on the
    // screen or small (`a_piece_sends_light_back_as_the_ring_does`).
    let rest = 1.0 - shown;
    let more = rest * (0.315 + 0.10 * angle * angle + 0.7 * shown);
    let dull = (-(more + (0.55 + 0.15 * shown) * angle)).exp();
    let surge = 1.0 + 0.25 * (-angle * 198.6).exp();
    let day = n.dot(sun).max(0.0);
    let faces = n.dot(to_eye).max(0.05);
    // Rough ground seen from beside the Sun is as bright at its edge as in its
    // middle.
    let flat = 0.55 * (-2.0 * angle).exp();
    let day = day + (1.333 * day / (day + faces) - day) * flat;
    let direct = day * lit * dull * surge;
    // The planet fills `1 - (1 - w)^2` of what a face turned to it sees, by
    // slant. Half of it is in the Sun, and sends half of that on.
    let w = view.planet.w;
    let toward = clamp01(0.35 + 0.65 * n.dot(view.planet.truncate()));
    let planet = PLANET * (0.108 * w * (2.0 - w) * toward * toward);
    // The rest of the ring all around.
    let ring = ICE * (0.006 + 0.004 * n.z);
    base * ((Vec3::splat(direct) + (planet + ring) * open + ICE * beside) * SUNLIGHT)
}
