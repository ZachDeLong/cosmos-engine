//! Boxes around the pieces, and who may be a neighbour of whom.

use crate::{
    add_here, at, either, largest, lay, of, put, set_here, shortest, wait, weighs, By, FOUR, LEAF,
};
use spirv_std::glam::{vec3, UVec3, UVec4, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;

const FAR: f32 = 1e30;

/// A box of the tree.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Node {
    /// Its lowest corner, and the widest piece in it.
    pub low: Vec4,
    /// Its highest corner, and how many pieces are in it.
    pub high: Vec4,
    /// The middle of those that attract others, and how much they weigh.
    pub middle: Vec4,
}

/// How the weight of a box lies around its middle: the sums of weight times xx, yy, zz and
/// times yz, xz, xy. `same.w` is how far what attracts others reaches from that middle.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Lie {
    pub same: Vec4,
    pub cross: Vec4,
}

impl Lie {
    const NONE: Self = Self {
        same: Vec4::ZERO,
        cross: Vec4::ZERO,
    };

    /// With a weight at `d` from the middle.
    fn with(self, d: Vec3, weight: f32) -> Self {
        let w = d * weight;
        Self {
            same: self.same + (d * w).extend(0.0),
            cross: self.cross + vec3(d.y * w.z, d.x * w.z, d.x * w.y).extend(0.0),
        }
    }
}

const NONE: Node = Node {
    low: Vec4::new(FAR, FAR, FAR, 0.0),
    high: Vec4::new(-FAR, -FAR, -FAR, 0.0),
    middle: Vec4::ZERO,
};

fn done(low: Vec3, high: Vec3, wide: f32, sum: Vec3, many: f32, heavy: f32) -> Node {
    if many == 0.0 {
        return NONE;
    }
    Node {
        low: low.extend(wide),
        high: high.extend(many),
        middle: (sum * (1.0 / heavy.max(1.0))).extend(heavy),
    }
}

/// How long the longest side of a box is.
pub fn size(n: &Node) -> f32 {
    largest(n.high.truncate() - n.low.truncate())
}

#[spirv(compute(threads(64)))]
pub fn leaf_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] nodes: &mut [Node],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] state: &[UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 15)] lies: &mut [Lie],
) {
    let i = id.x;
    if i >= by.count.y {
        return;
    }
    let (mut low, mut high) = (Vec3::splat(FAR), Vec3::splat(-FAR));
    let (mut wide, mut many, mut heavy) = (0.0f32, 0.0, 0.0);
    let mut sum = Vec3::ZERO;
    let mut k = i * LEAF;
    let end = (k + LEAF).min(by.count.x);
    while k < end {
        let p = at(place, k);
        if p.w > 0.0 {
            let x = p.truncate();
            low = low.min(x);
            high = high.max(x);
            wide = wide.max(p.w);
            many += 1.0;
            let number = at(state, k).z;
            if number < by.flags.z {
                let one = weighs(by, number);
                sum += x * one;
                heavy += one;
            }
        }
        k += 1;
    }
    let own = done(low, high, wide, sum, many, heavy);
    put(nodes, i, own);
    if by.hole.z > 0.0 {
        let mut lie = Lie::NONE;
        let mut far = 0.0f32;
        let mut k = i * LEAF;
        while k < end {
            let p = at(place, k);
            let number = at(state, k).z;
            if p.w > 0.0 && number < by.flags.z {
                let d = p.truncate() - own.middle.truncate();
                lie = lie.with(d, weighs(by, number));
                far = far.max(d.dot(d));
            }
            k += 1;
        }
        lie.same.w = far.sqrt();
        put(lies, i, lie);
    }
}

/// The boxes of one level from those below.
#[spirv(compute(threads(64)))]
pub fn node_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] nodes: &mut [Node],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 15)] lies: &mut [Lie],
    #[spirv(uniform, descriptor_set = 1, binding = 0)] which: &UVec4,
) {
    let level = which.x;
    let own = by.level[level as usize];
    if id.x >= own.y {
        return;
    }
    let under = by.level[(level - 1) as usize];
    let (mut low, mut high) = (Vec3::splat(FAR), Vec3::splat(-FAR));
    let (mut wide, mut many, mut heavy) = (0.0f32, 0.0, 0.0);
    let mut sum = Vec3::ZERO;
    let mut k = id.x * FOUR;
    let end = (k + FOUR).min(under.y);
    while k < end {
        let n = at(nodes, under.x + k);
        if n.high.w > 0.0 {
            low = low.min(n.low.truncate());
            high = high.max(n.high.truncate());
            wide = wide.max(n.low.w);
            sum += n.middle.truncate() * n.middle.w;
            many += n.high.w;
            heavy += n.middle.w;
        }
        k += 1;
    }
    let all = done(low, high, wide, sum, many, heavy);
    put(nodes, own.x + id.x, all);
    if by.hole.z > 0.0 {
        let mut lie = Lie::NONE;
        let mut far = 0.0f32;
        let mut k = id.x * FOUR;
        while k < end {
            let m = at(nodes, under.x + k).middle;
            if m.w > 0.0 {
                let its = at(lies, under.x + k);
                lie.same += its.same;
                lie.cross += its.cross;
                let d = m.truncate() - all.middle.truncate();
                lie = lie.with(d, m.w);
                far = far.max(d.dot(d).sqrt() + its.same.w);
            }
            k += 1;
        }
        // Never farther than the farthest corner.
        let m = all.middle.truncate();
        let corner = (all.high.truncate() - m).max(m - all.low.truncate());
        lie.same.w = far.min(corner.dot(corner).sqrt());
        put(lies, own.x + id.x, lie);
    }
}

/// Boxes that wait to be looked at, and leaves that may have neighbours. Small: how
/// many bunches the card works on at a time depends on how much each of them shares.
/// The last box that waits is looked at first, 32 at a time, so few wait at once.
pub const WAIT: usize = 640;
pub const NEAR: usize = 192;
/// How many are looked at together.
pub const LOOK: u32 = 32;

/// What a bunch shares while it goes through the tree.
#[derive(Copy, Clone)]
pub struct Heads {
    /// How many boxes wait, how many leaves are found, and boxes that count as one.
    pub wait: u32,
    pub near: u32,
    pub far: u32,
    /// Which of the boxes some piece of the bunch must look into.
    pub open: u32,
    pub most: u32,
    /// Whether boxes were lost, because too many waited.
    pub lost: u32,
}

/// A box by its level and its number there.
pub fn which(by: &By, name: u32) -> (u32, u32) {
    let (level, own) = (name >> 28, name & 0x0fff_ffff);
    (level, by.level[level as usize].x + own)
}

/// From the top of the tree.
pub fn begin<const W: usize>(by: &By, lid: u32, boxes: &mut [u32; W], heads: &mut Heads) {
    let level = by.count.z - 1;
    let top = by.level[level as usize].y;
    if lid < top {
        lay(boxes, lid, level << 28 | lid);
    }
    if lid == 0 {
        set_here(&mut heads.wait, top);
        set_here(&mut heads.near, 0);
        set_here(&mut heads.far, 0);
        set_here(&mut heads.open, 0);
        set_here(&mut heads.lost, 0);
        set_here(&mut heads.most, 0);
    }
    wait();
}

/// Looks into boxes until none wait or the list of leaves could overflow: which leaves
/// have pieces that a piece of the bunch may reach (`x` and `reach` are those of this
/// thread's piece, -1 if it has none), or, with `both`, that may reach it.
///
/// All pieces look at every box. A bunch may lie in two places, where the curve jumps:
/// one box around it would hold far too much. With `BOX` space goes round ([`By::side`]).
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn neighbours<const BOX: bool>(
    by: &By,
    nodes: &[Node],
    lid: u32,
    x: Vec3,
    reach: f32,
    both: bool,
    boxes: &mut [u32; WAIT],
    near: &mut [u32; NEAR],
    heads: &mut Heads,
) {
    loop {
        let many = heads.wait.min(WAIT as u32);
        if many == 0 || heads.near > NEAR as u32 - LOOK {
            break;
        }
        let some = many.min(LOOK);
        let first = many - some;
        if reach > 0.0 {
            let mut bits = 0;
            let mut k = 0;
            while k < some {
                let n = at(nodes, which(by, of(boxes, first + k)).1);
                let mut far = reach;
                if both {
                    far = far.max(2.0 * n.low.w);
                }
                let d = if BOX {
                    let (low, high) = (n.low.truncate(), n.high.truncate());
                    let d = shortest(by, x - (low + high) * 0.5).abs() - (high - low) * 0.5;
                    d.max(Vec3::ZERO)
                } else {
                    (x - n.high.truncate())
                        .max(n.low.truncate() - x)
                        .max(Vec3::ZERO)
                };
                if n.high.w > 0.0 && d.dot(d) < far * far {
                    bits |= 1 << k;
                }
                k += 1;
                // In here, because wgpu does not take the last value out of a loop.
                if k == some {
                    either(&mut heads.open, bits);
                }
            }
        }
        let own = of(boxes, first + lid % LOOK);
        wait();
        let mine = lid < some && heads.open >> lid & 1 != 0;
        if lid == 0 {
            set_here(&mut heads.wait, first);
        }
        wait();
        if mine {
            down(by, own, boxes, near, heads);
        }
        if lid == 0 {
            set_here(&mut heads.open, 0);
        }
        wait();
    }
}

/// How many of `many` boxes that wait are looked at together, one by each thread, if there is
/// room for `all`: so many that what is in them fits. If hardly any do it is one at a time, down
/// to its leaves. That adds 3 on each of the at most 8 levels, and this much is always kept free.
#[inline]
pub fn at_once(many: u32, all: u32) -> u32 {
    let free = (all - 3 * 8).max(many) - many;
    many.min(64).min(free / (FOUR - 1)).max(1)
}

/// Where nothing waits: the last box of a level may have fewer than four in it.
pub const NO_BOX: u32 = u32::MAX;

/// How many of the threads before `lid` have set their bit. So each knows its place in a list,
/// and the list is the same each time. Were it whoever comes first, the sums would be rounded
/// otherwise each time, and the same run would not end the same.
#[inline]
pub fn before(bits: (u32, u32), lid: u32) -> u32 {
    if lid < 32 {
        (bits.0 & ((1 << lid) - 1)).count_ones()
    } else if lid < 64 {
        bits.0.count_ones() + (bits.1 & ((1 << (lid - 32)) - 1)).count_ones()
    } else {
        bits.0.count_ones() + bits.1.count_ones()
    }
}

/// Boxes around the pieces of each of a bunch's four leaves that look for neighbours: lowest
/// corner and how far the farthest of them looks (0: none of them does), highest corner, and
/// then the pieces themselves with how far each looks.
pub type Seekers = [Vec4; 72];

/// Fills [`Seekers`]. `reach` is -1 for a piece that does not look.
#[inline]
pub fn seek(lid: u32, x: Vec3, reach: f32, seekers: &mut Seekers) {
    lay(seekers, 8 + lid, x.extend(reach));
    wait();
    if lid < 4 {
        let (mut low, mut high) = (Vec3::splat(FAR), Vec3::splat(-FAR));
        let mut far = 0.0f32;
        let mut j = 0;
        while j < LEAF {
            let q = of(seekers, 8 + lid * LEAF + j);
            if q.w > 0.0 {
                low = low.min(q.truncate());
                high = high.max(q.truncate());
                far = far.max(q.w);
            }
            j += 1;
        }
        lay(seekers, lid, low.extend(far));
        lay(seekers, 4 + lid, high.extend(0.0));
    }
    wait();
}

/// As [`neighbours`], for what [`seek`] was told, but each thread looks at a box of its own, for
/// all pieces: first for the box around each leaf, and only then for its pieces. What they find
/// is in the order of the threads ([`before`]). Says how many leaves it found.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn leaves_near(
    by: &By,
    nodes: &[Node],
    lid: u32,
    both: bool,
    seekers: &Seekers,
    marks: &mut [u32; 4],
    boxes: &mut [u32; WAIT],
    near: &mut [u32; NEAR],
    heads: &mut Heads,
) -> u32 {
    // Each thread counts for itself. The list of leaves begins anew each time.
    let mut many = heads.wait;
    let mut found = 0;
    let mut lost = 0;
    loop {
        if many == 0 || found > NEAR as u32 - 64 {
            break;
        }
        let some = at_once(many, WAIT as u32);
        let first = many - some;
        let mut own = NO_BOX;
        if lid < some {
            own = of(boxes, first + lid);
        }
        if lid < 4 {
            set_here(&mut marks[lid as usize], 0);
        }
        wait();
        let mut open = false;
        let level = own >> 28;
        if own != NO_BOX {
            let n = at(nodes, which(by, own).1);
            let (low, high) = (n.low.truncate(), n.high.truncate());
            let mut its = 0.0;
            if both {
                its = 2.0 * n.low.w;
            }
            let mut k = 0;
            while k < 4 && n.high.w > 0.0 && !open {
                let (a, b) = (of(seekers, k), of(seekers, 4 + k));
                let d = (a.truncate() - high)
                    .max(low - b.truncate())
                    .max(Vec3::ZERO);
                let far = a.w.max(its);
                if a.w > 0.0 && d.dot(d) < far * far {
                    // The box around a leaf of scattered pieces may hold whole worlds.
                    let mut j = 0;
                    while j < LEAF && !open {
                        let q = of(seekers, 8 + k * LEAF + j);
                        let x = q.truncate();
                        let d = (x - high).max(low - x).max(Vec3::ZERO);
                        let far = q.w.max(its);
                        open = q.w > 0.0 && d.dot(d) < far * far;
                        j += 1;
                    }
                }
                k += 1;
            }
            if open {
                let which = if level == 0 { 2 } else { 0 };
                either(&mut marks[(which + (lid >> 5)) as usize], 1 << (lid & 31));
            }
        }
        wait();
        let (boxes_in, leaves_in) = ((of(marks, 0), of(marks, 1)), (of(marks, 2), of(marks, 3)));
        if open && level == 0 {
            lay(near, found + before(leaves_in, lid), own);
        }
        if open && level > 0 {
            let to = first + FOUR * before(boxes_in, lid);
            let number = own & 0x0fff_ffff;
            let mut k = 0;
            while k < FOUR && to + k < WAIT as u32 {
                let in_it = number * FOUR + k;
                let mut name = (level - 1) << 28 | in_it;
                if in_it >= by.level[(level - 1) as usize].y {
                    name = NO_BOX;
                }
                lay(boxes, to + k, name);
                k += 1;
            }
        }
        many = first + FOUR * before(boxes_in, 64);
        found += before(leaves_in, 64);
        if many > WAIT as u32 {
            many = WAIT as u32;
            lost = 1;
        }
        wait();
    }
    if lid == 0 {
        set_here(&mut heads.wait, many);
        if lost > 0 {
            set_here(&mut heads.lost, 1);
        }
    }
    wait();
    found
}

/// A box that has to be opened: what is in it waits, or it is a leaf.
pub fn down<const W: usize, const N: usize>(
    by: &By,
    name: u32,
    boxes: &mut [u32; W],
    near: &mut [u32; N],
    heads: &mut Heads,
) {
    let (level, own) = (name >> 28, name & 0x0fff_ffff);
    if level == 0 {
        let to = add_here(&mut heads.near, 1);
        lay(near, to, own);
    } else {
        let under = by.level[(level - 1) as usize].y;
        let first = own * FOUR;
        let some = (under - first).min(FOUR);
        let to = add_here(&mut heads.wait, some);
        if to + some > W as u32 {
            set_here(&mut heads.lost, 1);
        } else {
            let mut k = 0;
            while k < some {
                lay(boxes, to + k, (level - 1) << 28 | (first + k));
                k += 1;
            }
        }
    }
}
