//! The pull of the pieces on each other, leaf by leaf: a quicker way than `gas::pull_cs`.
//!
//! There all 64 pieces of a bunch look at every box of the tree, and each sums up every box
//! that is far enough. Here a box is looked at once, by one thread, for the four leaves of the
//! bunch. If it is far from a leaf, its pull is worked out once for the middle of that leaf,
//! with how it changes around there up to the third order (the local expansion of Dehnen 2002,
//! J. Comput. Phys. 179, 27), and at the end each piece takes its share. Each of the 16
//! threads of a leaf does that for other boxes.
//!
//! What is left out is bounded for each box (as in Dehnen 2014, Comput. Astrophys. Cosmol. 1,
//! 1): with `x` the reach of box and leaf over their distance it is less than the box's pull
//! times 5 x^4 / (1 - x)^2. That may be [`By::quick`].x of the least pull on a piece of the
//! leaf a step ago. And because what is left out for a wide leaf has the same direction for
//! all boxes of a large body, the reach of the leaf alone over the distance may only be
//! `quick.z`. A leaf of scattered pieces fails that, and then each of its pieces sums up the
//! box by itself, as in `pull_cs`.

use crate::law::tide;
use crate::tree::{at_once, before, Lie, Node, NO_BOX};
use crate::{
    add, at, either, lay, least_here, of, put, set_here, wait, weighs, By, BUNCH, FOUR, FROM_PULL,
    FULL, LEAF, NOW, TICKS,
};
use spirv_std::glam::{vec3, vec4, UVec3, UVec4, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// Boxes that wait: the last ones are looked at first, and only as many as leave room for what
/// is in them ([`at_once`]).
const WAIT: usize = 768;
/// Each leaf's boxes that are far, those that each piece sums up, and leaves next to it.
const ROOM: u32 = 128;
const LISTS: usize = 3 * 4 * 128;
const FAR: u32 = 0;
const EACH: u32 = 1;
const NEAR: u32 = 2;
/// A leaf is scattered if it is so many times as wide as its pieces reach.
const SCATTERED: f32 = 4.0;
/// Leaves that each leaf has in shared memory at once, and room for those of all four.
const ONCE: u32 = 4;
const TILE: u32 = 4 * ONCE * LEAF;
/// Which threads found something for each of the 12 lists, two words each, and which open
/// their box.
const MARKS: usize = 26;
const OPENS: u32 = 24;
/// For a leaf that is so near that pulls are softened.
const SOFT: u32 = 1 << 31;

/// A box that waits: level, for which of the four leaves, and number.
fn name(level: u32, who: u32, own: u32) -> u32 {
    level << 29 | who << 25 | own
}

/// 5 x^4 / (1 - x)^2.
fn bound(x: f32) -> f32 {
    let y = 1.0 - x;
    5.0 * x * x * x * x / (y * y)
}

/// The pull at the middle of a leaf and how it changes around it. The pull has no sources
/// there, so the rest of each order follows from these.
#[derive(Copy, Clone)]
struct Local {
    /// The pull, and xx.
    a: Vec4,
    /// xy, xz, yy, yz.
    b: Vec4,
    /// xxx, xxy, xxz, xyy.
    c: Vec4,
    /// xyz, yyy, yyz, and xxxx.
    d: Vec4,
    /// xxxy, xxxz, xxyy, xxyz.
    e: Vec4,
    /// xyyy, xyyz, yyyy, yyyz.
    f: Vec4,
}

impl Local {
    const NONE: Self = Self {
        a: Vec4::ZERO,
        b: Vec4::ZERO,
        c: Vec4::ZERO,
        d: Vec4::ZERO,
        e: Vec4::ZERO,
        f: Vec4::ZERO,
    };

    /// With a box whose middle lies at `r` from that of the leaf.
    #[inline]
    fn with(self, r: Vec3, w: f32, lie: Lie) -> Self {
        let two = 1.0 / r.dot(r);
        let one = two.sqrt();
        // The slopes of 1/r by r.
        let g1 = -one * two;
        let g2 = -3.0 * g1 * two;
        let g3 = -5.0 * g2 * two;
        let g4 = -7.0 * g3 * two;
        // How the weight lies, without what is the same on all sides: that pulls as if it
        // were in the middle.
        let third = (lie.same.x + lie.same.y + lie.same.z) * (1.0 / 3.0);
        let (s, c) = (lie.same.truncate() - Vec3::splat(third), lie.cross);
        let l = vec3(
            s.x * r.x + c.z * r.y + c.y * r.z,
            c.z * r.x + s.y * r.y + c.x * r.z,
            c.y * r.x + c.x * r.y + s.z * r.z,
        );
        let q = l.dot(r);
        let a = r * (w * g1 + 0.5 * g3 * q) + l * g2;
        let (rr, dd) = (w * g2 + 0.5 * g4 * q, w * g1 + 0.5 * g3 * q);
        let (xx, xy, xz) = (r.x * r.x, r.x * r.y, r.x * r.z);
        let (yy, yz) = (r.y * r.y, r.y * r.z);
        let b_xx = rr * xx + dd + 2.0 * g3 * r.x * l.x + g2 * s.x;
        let b = vec4(
            rr * xy + g3 * (r.x * l.y + r.y * l.x) + g2 * c.z,
            rr * xz + g3 * (r.x * l.z + r.z * l.x) + g2 * c.y,
            rr * yy + dd + 2.0 * g3 * r.y * l.y + g2 * s.y,
            rr * yz + g3 * (r.y * l.z + r.z * l.y) + g2 * c.x,
        );
        let (h2, h3, h4) = (w * g2, w * g3, w * g4);
        // The third slopes. They count against the pull's second change.
        let (tx, ty, tz) = (h3 * xx + h2, h3 * yy + h2, h3 * xx + h2);
        let c_ = vec4((tx + 2.0 * h2) * r.x, tx * r.y, tz * r.z, ty * r.x);
        let d = vec3(h3 * xy * r.z, (ty + 2.0 * h2) * r.y, ty * r.z);
        // The fourth.
        let xxxx = h4 * xx * xx + 6.0 * h3 * xx + 3.0 * h2;
        let ux = h4 * xx + 3.0 * h3;
        let uy = h4 * yy + 3.0 * h3;
        let e = vec4(
            ux * xy,
            ux * xz,
            h4 * xx * yy + h3 * (xx + yy) + h2,
            (h4 * xx + h3) * yz,
        );
        let f = vec4(
            uy * xy,
            (h4 * yy + h3) * xz,
            h4 * yy * yy + 6.0 * h3 * yy + 3.0 * h2,
            uy * yz,
        );
        Self {
            a: self.a + (-a).extend(b_xx),
            b: self.b + b,
            c: self.c - c_,
            d: self.d + (-d).extend(xxxx),
            e: self.e + e,
            f: self.f + f,
        }
    }

    /// The pull at `x` from the middle.
    #[inline]
    fn at(&self, x: Vec3) -> Vec3 {
        let (b, c, d, e, f) = (self.b, self.c, self.d, self.e, self.f);
        let xx = self.a.w;
        let first = vec3(
            xx * x.x + b.x * x.y + b.y * x.z,
            b.x * x.x + b.z * x.y + b.w * x.z,
            b.y * x.x + b.w * x.y - (xx + b.z) * x.z,
        );
        let (x2, y2, z2) = (x.x * x.x, x.y * x.y, x.z * x.z);
        let (xy, xz, yz) = (x.x * x.y, x.x * x.z, x.y * x.z);
        // xzz, yzz and zzz.
        let (c_xzz, c_yzz, c_zzz) = (-(c.x + c.w), -(c.y + d.y), -(c.z + d.z));
        let second = vec3(
            0.5 * (c.x * x2 + c.w * y2 + c_xzz * z2) + c.y * xy + c.z * xz + d.x * yz,
            0.5 * (c.y * x2 + d.y * y2 + c_yzz * z2) + c.w * xy + d.x * xz + d.z * yz,
            0.5 * (c.z * x2 + d.z * y2 + c_zzz * z2) + d.x * xy + c_xzz * xz + c_yzz * yz,
        );
        let xxzz = -(d.w + e.z);
        let yyzz = -(e.z + f.z);
        let xyzz = -(e.x + f.x);
        let xzzz = -(e.y + f.y);
        let yzzz = -(e.w + f.w);
        let zzzz = -(xxzz + yyzz);
        // x^3 / 6 and so on, x^2 y / 2, and x y z.
        let (x3, y3, z3) = (
            x2 * x.x * (1.0 / 6.0),
            y2 * x.y * (1.0 / 6.0),
            z2 * x.z * (1.0 / 6.0),
        );
        let (xxy, xxz) = (0.5 * x2 * x.y, 0.5 * x2 * x.z);
        let (xyy, yyz) = (0.5 * y2 * x.x, 0.5 * y2 * x.z);
        let (xzz, yzz) = (0.5 * z2 * x.x, 0.5 * z2 * x.y);
        let xyz = xy * x.z;
        let third = vec3(
            d.w * x3
                + e.x * xxy
                + e.y * xxz
                + e.z * xyy
                + e.w * xyz
                + xxzz * xzz
                + f.x * y3
                + f.y * yyz
                + xyzz * yzz
                + xzzz * z3,
            e.x * x3
                + e.z * xxy
                + e.w * xxz
                + f.x * xyy
                + f.y * xyz
                + xyzz * xzz
                + f.z * y3
                + f.w * yyz
                + yyzz * yzz
                + yzzz * z3,
            e.y * x3
                + e.w * xxy
                + xxzz * xxz
                + f.y * xyy
                + xyzz * xyz
                + xzzz * xzz
                + f.w * y3
                + yyzz * yyz
                + yzzz * yzz
                + zzzz * z3,
        );
        self.a.truncate() + first + second + third
    }
}

/// The pull of a weight `q.w` that is far enough.
#[inline]
fn pair(x: Vec3, q: Vec4) -> Vec3 {
    let d = q.truncate() - x;
    let two = 1.0 / d.dot(d).max(1e-30);
    d * (q.w * two * two.sqrt())
}

/// `law::softened` of `r` over a reach of 1 / `over`, over that reach to the third, without a
/// branch: `three` is 1 / r^3.
#[inline]
fn soft(r: f32, over: f32, three: f32) -> f32 {
    let q = r * over;
    let q2 = q * q;
    let o3 = over * over * over;
    let near = o3 * (4.0 / 3.0 - 1.2 * q2 + 0.5 * q2 * q);
    let mid = o3 * (8.0 / 3.0 - 3.0 * q + 1.2 * q2 - q2 * q * (1.0 / 6.0)) - three * (1.0 / 15.0);
    let far = if q < 2.0 { mid } else { three };
    if q < 1.0 {
        near
    } else {
        far
    }
}

/// `law::softened_wendland` in the same way.
#[inline]
fn soft_wendland(r: f32, over: f32, three: f32) -> f32 {
    let q = r * over;
    let q2 = q * q;
    let own = 5.25 * (1.0 / 3.0 - 0.5 * q2 + q2 * q * (5.0 / 12.0 - 15.0 / 112.0 * q + q2 / 64.0));
    if q < 2.0 {
        over * over * over * own
    } else {
        three
    }
}

/// The pull of a piece that may be so near that it is softened. `q.w` is its reach, with what it
/// is made of in the last bits; 0: there is none. The mean of what both reaches say.
#[inline]
fn soft_pair<const WIDE: bool>(x: Vec3, own_h: f32, q: Vec4, iron: f32, ice: f32) -> Vec3 {
    let d = q.truncate() - x;
    // Not less: one over r^3 must stay a number.
    let d2 = d.dot(d).max(1e-20);
    let one = 1.0 / d2.sqrt();
    let (r, three) = (d2 * one, one * one * one);
    let its = 1.0 / q.w.max(1e-20);
    let both = if WIDE {
        soft_wendland(r, own_h, three) + soft_wendland(r, its, three)
    } else {
        soft(r, own_h, three) + soft(r, its, three)
    };
    let made = q.w.to_bits() & 3;
    let mut w = if made == 0 { 0.5 } else { ice };
    if made == 1 {
        w = iron;
    }
    if q.w <= 0.0 {
        w = 0.0;
    }
    d * (w * both)
}

/// The sum of `own` over the 16 threads of a leaf.
#[inline]
fn together(lid: u32, own: Vec4, tile: &mut [Vec4; TILE as usize]) -> Vec4 {
    lay(tile, lid, own);
    wait();
    let from = lid / LEAF * LEAF;
    let mut sum = Vec4::ZERO;
    let mut k = 0;
    while k < LEAF {
        sum += of(tile, from + k);
        k += 1;
    }
    wait();
    sum
}

/// How strongly the pieces that attract each other pull at those of a bunch whose step ends.
#[allow(clippy::too_many_arguments)]
#[inline]
fn pull_in<const WIDE: bool, const LATE: bool>(
    group: UVec3,
    lid: u32,
    by: &By,
    place: &[Vec4],
    nodes: &[Node],
    state: &[UVec4],
    clock: &mut [u32],
    list: &[u32],
    weight: &mut [Vec4],
    lies: &[Lie],
    boxes: &mut [u32; WAIT],
    lists: &mut [u32; LISTS],
    // What a bunch shares, each by itself: wgpu does not take a pointer into a struct that is
    // kept over a loop. How many boxes wait, and whether some were lost.
    waits: &mut u32,
    lost: &mut u32,
    // The least pull on a piece of each leaf a step ago, as bits.
    lowest: &mut [u32; 4],
    // Whether some list is nearly full.
    much: &mut u32,
    // How long the lists are.
    counts: &mut [u32; 12],
    marks: &mut [u32; MARKS],
    // The middle of each leaf and how far its pieces are from there, its lowest corner and the
    // widest piece in it, and its highest corner and what may be left out of a box.
    leaves: &mut [Vec4; 12],
    tile: &mut [Vec4; TILE as usize],
) -> (u32, Vec4) {
    let bunch = at(list, group.x + clock[FROM_PULL]);
    let i = bunch * BUNCH + lid;
    let mut p = vec4(0.0, 0.0, 0.0, -1.0);
    let mut s = UVec4::ZERO;
    if i < by.count.x {
        p = at(place, i);
        s = at(state, i);
    }
    let living = p.w > 0.0 && s.y & 256 != 0;
    let alive = living && s.z < by.flags.z;
    // As in `gas::pull_cs`: a lone piece reaches far, but as a weight it is a lump.
    let mut softest = f32::from_bits(by.flags.w);
    if by.flags.w == 0 {
        softest = 1e30;
    }
    let x = p.truncate();
    let own_h = 1.0 / p.w.min(softest).max(1e-20);
    let leaf = lid / LEAF;
    // Half of what a piece of iron or ice weighs.
    let (iron_w, ice_w) = (0.5 * by.rock.z, 0.5 * by.ice.y);

    // The bunch's leaves: their middles, and how far their pieces are from there.
    if lid < 12 {
        set_here(&mut counts[lid as usize], 0);
        if lid < 4 {
            set_here(&mut lowest[lid as usize], u32::MAX);
        }
    }
    if lid == 0 {
        set_here(lost, 0);
        set_here(much, 0);
    }
    lay(tile, lid, p);
    wait();
    if alive {
        // A piece that had no pull yet says 0, and then only the reaches count.
        let w = at(weight, i).truncate();
        least_here(&mut lowest[leaf as usize], w.dot(w).sqrt().to_bits());
    }
    let own = bunch * FOUR + lid;
    if lid < 4 && own < by.count.y {
        let n = at(nodes, own);
        let c = (n.low.truncate() + n.high.truncate()) * 0.5;
        let mut far = 0.0f32;
        let mut j = 0;
        while j < LEAF {
            let q = of(tile, lid * LEAF + j);
            if q.w > 0.0 {
                let d = q.truncate() - c;
                far = far.max(d.dot(d));
            }
            j += 1;
        }
        lay(leaves, lid, c.extend(far.sqrt()));
        lay(
            leaves,
            4 + lid,
            n.low.truncate().extend(n.low.w.min(softest)),
        );
        lay(leaves, 8 + lid, n.high);
    }
    wait();
    let mut who = 0;
    let mut k = 0;
    while k < 4 {
        let bits = of(lowest, k);
        if bits != u32::MAX {
            who |= 1 << k;
            if lid == k {
                let least = f32::from_bits(bits) * by.quick.x / (by.gas.x * by.hole.z);
                lay(leaves, 8 + k, of(leaves, 8 + k).truncate().extend(least));
            }
        }
        k += 1;
    }
    wait();
    let center = of(leaves, leaf).truncate();

    // From the top of the tree.
    let top = by.count.z - 1;
    let many = by.level[top as usize].y;
    if lid < many {
        lay(boxes, lid, name(top, who, lid));
    }
    if lid == 0 {
        set_here(waits, if who == 0 { 0 } else { many });
    }
    wait();
    let mut sum = Vec3::ZERO;
    let mut local = Local::NONE;
    loop {
        // The pieces themselves, for leaves that are scattered.
        lay(tile, lid, p);
        wait();
        loop {
            let many = *waits;
            if many == 0 || *much > 0 {
                break;
            }
            let some = at_once(many, WAIT as u32);
            let first = many - some;
            let mut own = NO_BOX;
            if lid < some {
                own = of(boxes, first + lid);
            }
            if lid < MARKS as u32 {
                set_here(&mut marks[lid as usize], 0);
            }
            wait();
            let level = own >> 29;
            let number = own & 0x1ff_ffff;
            // To which list of each leaf it goes, 4 bits each: one more than the list's number,
            // and 4 if it is near enough to be softened. And for which leaves it is opened.
            let (mut goes, mut open) = (0, 0);
            let mut spot = 0;
            if own != NO_BOX {
                let who = own >> 25 & 15;
                spot = by.level[level as usize].x + number;
                let n = at(nodes, spot);
                let m = n.middle;
                // How far the box reaches from its middle.
                let wide = at(lies, spot).same.w;
                let mut k = 0;
                while k < 4 && m.w > 0.0 {
                    if who >> k & 1 != 0 {
                        let c = of(leaves, k);
                        let d = m.truncate() - c.truncate();
                        let d2 = d.dot(d);
                        let over = 1.0 / d2.max(1e-30).sqrt();
                        // Between the nearest places of both.
                        let (low, high) = (of(leaves, 4 + k), of(leaves, 8 + k));
                        let gap = (low.truncate() - n.high.truncate())
                            .max(n.low.truncate() - high.truncate())
                            .max(Vec3::ZERO);
                        let mut gap2 = gap.dot(gap);
                        // How near the box's middle comes to a piece of the leaf.
                        let mut near = (1.0 / over - c.w).max(gap2.sqrt());
                        if c.w > SCATTERED * low.w {
                            // The box around such a leaf may hold whole worlds.
                            (gap2, near) = (1e30, 1e30);
                            let mut j = 0;
                            while j < LEAF {
                                let q = of(tile, k * LEAF + j);
                                if q.w > 0.0 {
                                    let x = q.truncate();
                                    let gap = (x - n.high.truncate())
                                        .max(n.low.truncate() - x)
                                        .max(Vec3::ZERO);
                                    gap2 = gap2.min(gap.dot(gap));
                                    let d = m.truncate() - x;
                                    near = near.min(d.dot(d));
                                }
                                j += 1;
                            }
                            near = near.sqrt();
                        }
                        let soft = 2.0 * low.w.max(n.low.w.min(softest));
                        let clear = gap2 > soft * soft;
                        let own = c.w * over;
                        let all = own + wide * over;
                        let pull = m.w * over * over;
                        let least = high.w;
                        let mut to = NEAR;
                        if clear {
                            if own < by.quick.z {
                                // Without a pull from before only the reaches count.
                                let fits = if least > 0.0 {
                                    all < 0.9 && pull * bound(all) <= least
                                } else {
                                    all < by.quick.w
                                };
                                if fits {
                                    to = FAR;
                                }
                            } else {
                                let all = wide / near;
                                let y = 1.0 - all;
                                let fits = if least > 0.0 {
                                    all < 0.9
                                        && m.w / (near * near) * 4.0 * all * all * all
                                            <= least * y * y
                                } else {
                                    all < by.quick.w
                                };
                                if fits {
                                    to = EACH;
                                }
                            }
                        }
                        if to == NEAR && level > 0 {
                            open |= 1 << k;
                        } else {
                            let soft = if clear { 0 } else { 4 };
                            goes |= (to + 1 | soft) << (4 * k);
                            let bits = 2 * (to * 4 + k) + (lid >> 5);
                            either(&mut marks[bits as usize], 1 << (lid & 31));
                        }
                    }
                    k += 1;
                }
                if open != 0 {
                    either(&mut marks[(OPENS + (lid >> 5)) as usize], 1 << (lid & 31));
                }
            }
            wait();
            // Each thread knows its place in the lists, so they are the same each time.
            let mut k = 0;
            while k < 4 && goes != 0 {
                let own = goes >> (4 * k) & 15;
                if own != 0 {
                    let to = (own & 3) - 1;
                    let which = to * 4 + k;
                    let bits = (of(marks, 2 * which), of(marks, 2 * which + 1));
                    let at = of(counts, which) + before(bits, lid);
                    let mut what = spot;
                    if to == NEAR {
                        what = number | (own >> 2) << 31;
                    }
                    lay(lists, which * ROOM + at, what);
                }
                k += 1;
            }
            let opens = (of(marks, OPENS), of(marks, OPENS + 1));
            if open != 0 {
                let to = first + FOUR * before(opens, lid);
                let mut k = 0;
                while k < FOUR && to + k < WAIT as u32 {
                    let in_it = number * FOUR + k;
                    let mut own = name(level - 1, open, in_it);
                    if in_it >= by.level[(level - 1) as usize].y {
                        own = NO_BOX;
                    }
                    lay(boxes, to + k, own);
                    k += 1;
                }
            }
            if lid == 0 {
                let all = first + FOUR * before(opens, 64);
                set_here(waits, all.min(WAIT as u32));
                if all > WAIT as u32 {
                    set_here(lost, 1);
                }
            }
            wait();
            if lid < 12 {
                let bits = (of(marks, 2 * lid), of(marks, 2 * lid + 1));
                let all = of(counts, lid) + before(bits, 64);
                set_here(&mut counts[lid as usize], all);
                if all >= ROOM - BUNCH {
                    set_here(much, 1);
                }
            }
            wait();
        }
        // Boxes that are far: each thread takes other ones.
        let many = of(counts, FAR * 4 + leaf);
        let mut k = lid % LEAF;
        while k < many {
            let spot = of(lists, (FAR * 4 + leaf) * ROOM + k);
            let m = at(nodes, spot).middle;
            local = local.with(m.truncate() - center, m.w, at(lies, spot));
            k += LEAF;
        }
        // What each piece sums up goes through shared memory: so its 16 threads fetch it all at
        // once, and do not wait for one after the other.
        let most_each = (of(counts, 4).max(of(counts, 5))).max(of(counts, 6).max(of(counts, 7)));
        let many = of(counts, EACH * 4 + leaf);
        let room = leaf * TILE / 4;
        let mut k = 0;
        let flush_each = most_each >= ROOM - BUNCH || *waits == 0;
        while k < most_each && flush_each {
            let own = k + lid % LEAF;
            if own < many {
                let spot = of(lists, (EACH * 4 + leaf) * ROOM + own);
                let to = room + 3 * (lid % LEAF);
                let lie = at(lies, spot);
                lay(tile, to, at(nodes, spot).middle);
                lay(tile, to + 1, lie.same);
                lay(tile, to + 2, lie.cross);
            }
            wait();
            if alive && k < many {
                let some = (many - k).min(LEAF);
                let mut j = 0;
                while j < some {
                    let m = of(tile, room + 3 * j);
                    let (same, cross) = (of(tile, room + 3 * j + 1), of(tile, room + 3 * j + 2));
                    let d = m.truncate() - x;
                    let one = 1.0 / d.dot(d).sqrt();
                    let l = vec3(
                        same.x * d.x + cross.z * d.y + cross.y * d.z,
                        cross.z * d.x + same.y * d.y + cross.x * d.z,
                        cross.y * d.x + cross.x * d.y + same.z * d.z,
                    );
                    let two = one * one;
                    let all = same.x + same.y + same.z;
                    let own = m.w + two * (7.5 * two * d.dot(l) - 1.5 * all);
                    sum += (d * own - l * (3.0 * two)) * (two * one);
                    j += 1;
                }
            }
            wait();
            k += LEAF;
        }
        let most_near = (of(counts, 8).max(of(counts, 9))).max(of(counts, 10).max(of(counts, 11)));
        let flush_near = most_near >= ROOM - BUNCH || *waits == 0;
        let many = of(counts, NEAR * 4 + leaf);
        k = 0;
        while k < most_near && flush_near {
            let mut which = 0;
            while which < ONCE {
                let mut q = Vec4::ZERO;
                if k + which < many {
                    let what = of(lists, (NEAR * 4 + leaf) * ROOM + k + which);
                    let j = (what & !SOFT) * LEAF + lid % LEAF;
                    if j < by.count.x {
                        let number = at(state, j).z;
                        q = at(place, j);
                        if q.w <= 0.0 || number >= by.flags.z {
                            q = Vec4::ZERO;
                        } else if what & SOFT == 0 {
                            q.w = weighs(by, number);
                        } else {
                            // The last bits of its reach say whether it is iron or ice.
                            let iron = (number as f32) < by.rock.y;
                            let ice = (number as f32) >= by.ice.x;
                            let bits = q.w.min(softest).to_bits() & !3;
                            q.w = f32::from_bits(bits | (ice as u32) << 1 | iron as u32);
                        }
                    }
                }
                lay(tile, room + which * LEAF + lid % LEAF, q);
                which += 1;
            }
            wait();
            which = 0;
            while which < ONCE && alive && k + which < many {
                let soft = of(lists, (NEAR * 4 + leaf) * ROOM + k + which) & SOFT != 0;
                let from = room + which * LEAF;
                let mut j = 0;
                // Four at a time: a thread waits long for each result, and meanwhile the card
                // can work on the next ones.
                if soft {
                    while j < LEAF {
                        let at = from + j;
                        let (a, b) = (of(tile, at), of(tile, at + 1));
                        let (c, d) = (of(tile, at + 2), of(tile, at + 3));
                        let a = soft_pair::<WIDE>(x, own_h, a, iron_w, ice_w);
                        let b = soft_pair::<WIDE>(x, own_h, b, iron_w, ice_w);
                        let c = soft_pair::<WIDE>(x, own_h, c, iron_w, ice_w);
                        let d = soft_pair::<WIDE>(x, own_h, d, iron_w, ice_w);
                        sum += (a + b) + (c + d);
                        j += 4;
                    }
                } else {
                    while j < LEAF {
                        let at = from + j;
                        let (a, b) = (of(tile, at), of(tile, at + 1));
                        let (c, d) = (of(tile, at + 2), of(tile, at + 3));
                        sum += (pair(x, a) + pair(x, b)) + (pair(x, c) + pair(x, d));
                        j += 4;
                    }
                }
                which += 1;
            }
            wait();
            k += ONCE;
        }
        wait();
        let more = *waits > 0;
        wait();
        if lid < 4 || lid < 8 && flush_each || lid >= 8 && lid < 12 && flush_near {
            set_here(&mut counts[lid as usize], 0);
        }
        if lid == 0 {
            set_here(much, 0);
        }
        wait();
        if !more {
            break;
        }
    }
    local.a = together(lid, local.a, tile);
    local.b = together(lid, local.b, tile);
    local.c = together(lid, local.c, tile);
    local.d = together(lid, local.d, tile);
    local.e = together(lid, local.e, tile);
    local.f = together(lid, local.f, tile);
    if lid == 0 && *lost > 0 {
        add(&mut clock[FULL], 1);
    }
    let mut new = vec4(0.0, 0.0, 0.0, -1.0);
    if living {
        let mut own = Vec3::ZERO;
        if alive {
            own = (sum + local.at(x - center)) * (by.gas.x * by.hole.z);
        }
        if by.near.w > 0.0 {
            own += tide(x, by.near.truncate(), by.near_size.x) * by.near.w;
        }
        if LATE {
            new = own.extend(0.0);
        } else {
            put(weight, i, own.extend(0.0));
        }
    }
    (i, new)
}

/// What is kept of a new pull `a` at the moment `now` if it is not worked out at each step: how
/// it changes, and for how long it is good. Meanwhile `gas::push_in` takes it to change evenly.
/// How far that was off this time says how long it may be used the next time: it grows with the
/// square of the time. `off` is the share of the pull that it may be off by.
#[inline]
fn goes_on(now: u32, unit: f32, a: Vec3, old: Vec4, trend: Vec4, off: f32) -> (Vec4, Vec4) {
    let gone = now - old.w.to_bits();
    let good = trend.w.to_bits();
    let to = a.extend(f32::from_bits(now));
    if gone == 0 || good == 0 {
        // The first one: nothing is known of how it changes before the next.
        return (to, Vec3::ZERO.extend(f32::from_bits(1)));
    }
    let long = gone as f32 * unit;
    let miss = (a - old.truncate() - trend.truncate() * long).length() / a.length().max(1e-20);
    let fits = 0.7 * (off / miss.max(1e-9)).sqrt();
    let next = (gone as f32 * fits.max(0.5)).min(2.0 * gone.max(good) as f32);
    let next = (next as u32).max(1).min(TICKS);
    (
        to,
        ((a - old.truncate()) * (1.0 / long)).extend(f32::from_bits(next)),
    )
}

macro_rules! pull_as {
    ($name:ident, $wide:literal) => {
        #[spirv(compute(threads(64)))]
        pub fn $name(
            #[spirv(workgroup_id)] group: UVec3,
            #[spirv(local_invocation_index)] lid: u32,
            #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
            #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &[Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] nodes: &[Node],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] state: &[UVec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] clock: &mut [u32],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 10)] list: &[u32],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 12)] weight: &mut [Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 15)] lies: &[Lie],
            #[spirv(workgroup)] boxes: &mut [u32; WAIT],
            #[spirv(workgroup)] lists: &mut [u32; LISTS],
            #[spirv(workgroup)] waits: &mut u32,
            #[spirv(workgroup)] lost: &mut u32,
            #[spirv(workgroup)] lowest: &mut [u32; 4],
            #[spirv(workgroup)] much: &mut u32,
            #[spirv(workgroup)] counts: &mut [u32; 12],
            #[spirv(workgroup)] marks: &mut [u32; MARKS],
            #[spirv(workgroup)] leaves: &mut [Vec4; 12],
            #[spirv(workgroup)] tile: &mut [Vec4; TILE as usize],
        ) {
            pull_in::<$wide, false>(
                group, lid, by, place, nodes, state, clock, list, weight, lies, boxes, lists,
                waits, lost, lowest, much, counts, marks, leaves, tile,
            );
        }
    };
}
pull_as!(pull_cs, false);
pull_as!(pull_wide_cs, true);

/// `pull_cs` for pulls that are not worked out at each step: [`goes_on`].
#[spirv(compute(threads(64)))]
pub fn pull_late_cs(
    #[spirv(workgroup_id)] group: UVec3,
    #[spirv(local_invocation_index)] lid: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] nodes: &[Node],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] state: &[UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] clock: &mut [u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 10)] list: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 12)] weight: &mut [Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 15)] lies: &[Lie],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 20)] trend: &mut [Vec4],
    #[spirv(workgroup)] boxes: &mut [u32; WAIT],
    #[spirv(workgroup)] lists: &mut [u32; LISTS],
    #[spirv(workgroup)] waits: &mut u32,
    #[spirv(workgroup)] lost: &mut u32,
    #[spirv(workgroup)] lowest: &mut [u32; 4],
    #[spirv(workgroup)] much: &mut u32,
    #[spirv(workgroup)] counts: &mut [u32; 12],
    #[spirv(workgroup)] marks: &mut [u32; MARKS],
    #[spirv(workgroup)] leaves: &mut [Vec4; 12],
    #[spirv(workgroup)] tile: &mut [Vec4; TILE as usize],
) {
    let (i, a) = pull_in::<false, true>(
        group, lid, by, place, nodes, state, clock, list, weight, lies, boxes, lists, waits, lost,
        lowest, much, counts, marks, leaves, tile,
    );
    if a.w >= 0.0 {
        let unit = by.time.x / TICKS as f32;
        let (to, how) = goes_on(
            clock[NOW],
            unit,
            a.truncate(),
            at(weight, i),
            at(trend, i),
            by.quick.y,
        );
        put(weight, i, to);
        put(trend, i, how);
    }
}
