//! Boxes around the pieces, and who may be a neighbour of whom.

use crate::{
    add_here, at, either, largest, lay, of, put, set_here, shortest, wait, weighs, By, FOUR, LEAF,
};
use spirv_std::glam::{vec3, UVec3, UVec4, Vec3, Vec4};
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
/// times yz, xz, xy.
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
        let mut k = i * LEAF;
        while k < end {
            let p = at(place, k);
            let number = at(state, k).z;
            if p.w > 0.0 && number < by.flags.z {
                lie = lie.with(p.truncate() - own.middle.truncate(), weighs(by, number));
            }
            k += 1;
        }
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
        let mut k = id.x * FOUR;
        while k < end {
            let m = at(nodes, under.x + k).middle;
            if m.w > 0.0 {
                let its = at(lies, under.x + k);
                lie.same += its.same;
                lie.cross += its.cross;
                lie = lie.with(m.truncate() - all.middle.truncate(), m.w);
            }
            k += 1;
        }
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
