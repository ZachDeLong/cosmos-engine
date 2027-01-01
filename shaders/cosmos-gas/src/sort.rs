//! Puts the pieces in the order of Hilbert's curve, so that neighbours in space
//! become neighbours in memory. Four bits of 48 at a time, the last ones first.

use crate::{add_here, at, largest, put, wait, By, FAR_AWAY};
use spirv_std::glam::{uvec4, UVec3, UVec4, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// Keys that one group handles.
const BLOCK: u32 = 256;
const BITS: u32 = 16;

/// Where 16 bits for each axis lie along Hilbert's curve. The way of Skilling
/// (2004, AIP Conf. Proc. 707, 381): undo the turns of all larger cubes, then turn
/// Gray's code into a number.
fn along(mut x: UVec3) -> (u32, u32) {
    let mut q = 1 << (BITS - 1);
    while q > 1 {
        let p = q - 1;
        if x.x & q != 0 {
            x.x ^= p;
        }
        if x.y & q != 0 {
            x.x ^= p;
        } else {
            let t = (x.x ^ x.y) & p;
            x.x ^= t;
            x.y ^= t;
        }
        if x.z & q != 0 {
            x.x ^= p;
        } else {
            let t = (x.x ^ x.z) & p;
            x.x ^= t;
            x.z ^= t;
        }
        q >>= 1;
    }
    x.y ^= x.x;
    x.z ^= x.y;
    let mut t = 0;
    q = 1 << (BITS - 1);
    while q > 1 {
        if x.z & q != 0 {
            t ^= q - 1;
        }
        q >>= 1;
    }
    x.x ^= t;
    x.y ^= t;
    x.z ^= t;
    // Bit by bit in turn: 24 in each half.
    let (mut high, mut low) = (0, 0);
    let mut k = 0;
    while k < 8 {
        let one = |v: u32| ((x.x >> v) & 1) << 2 | ((x.y >> v) & 1) << 1 | ((x.z >> v) & 1);
        low |= one(k) << (3 * k);
        high |= one(k + 8) << (3 * k);
        k += 1;
    }
    (high, low)
}

/// With a hole at the middle the curve is finer near it: places move inwards to the
/// root of their distance, so that a small cube stays nearly one everywhere.
fn drawn_in(by: &By, x: Vec3) -> Vec3 {
    if by.hole.x > 0.5 && by.star.x <= 0.0 {
        x * (1.0 / x.length().max(1e-3).min(FAR_AWAY).sqrt())
    } else {
        x
    }
}

/// The key of every piece, and its number.
#[spirv(compute(threads(64)))]
pub fn key_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] nodes: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] keys: &mut [UVec4],
) {
    let i = id.x;
    if i >= by.count.x {
        return;
    }
    let p = at(place, i);
    if p.w <= 0.0 {
        put(keys, i, uvec4(!0, !0, i, 0));
        return;
    }
    // The boxes of the highest level hold everything. The curve fills a cube: one drawn
    // out along the gas would make long bunches.
    let top = by.level[(by.count.z - 1) as usize];
    let (mut low, mut high) = (Vec3::splat(1e30), Vec3::splat(-1e30));
    let mut k = 0;
    while k < top.y {
        low = low.min(at(nodes, (top.x + k) * 3).truncate());
        high = high.max(at(nodes, (top.x + k) * 3 + 1).truncate());
        k += 1;
    }
    if by.hole.x > 0.5 && by.star.x <= 0.0 {
        // What a box is drawn in to lies within the drawn in box of its farthest
        // corner, or closer to the middle.
        let far = Vec3::splat(FAR_AWAY);
        let (a, b) = (low.max(-far), high.min(far));
        let near = Vec3::ZERO.max(a).min(b).length().max(1.0);
        let scale = 1.0 / near.sqrt();
        let most = a.abs().max(b.abs()).length().sqrt();
        low = (a * scale).max(Vec3::splat(-most));
        high = (b * scale).min(Vec3::splat(most));
    }
    let wide = largest(high - low).max(1e-20);
    let q = (drawn_in(by, p.truncate()) - low) * (65_536.0 / wide);
    let one = |x: f32| x.max(0.0).min(65_535.0) as u32;
    let cube = UVec3::new(one(q.x), one(q.y), one(q.z));
    let (high, low) = along(cube);
    put(keys, i, uvec4(low, high, i, 0));
}

fn digit(key: UVec4, turn: u32) -> u32 {
    if turn < 6 {
        (key.x >> (4 * turn)) & 15
    } else {
        (key.y >> (4 * (turn - 6))) & 15
    }
}

/// How many keys of each block have each digit. All blocks of digit 0 come first.
#[spirv(compute(threads(256)))]
pub fn count_cs(
    #[spirv(workgroup_id)] group: UVec3,
    #[spirv(local_invocation_index)] lid: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] keys: &[UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] counts: &mut [u32],
    #[spirv(uniform, descriptor_set = 1, binding = 0)] turn: &UVec4,
    #[spirv(workgroup)] own: &mut [u32; 16],
) {
    if lid < 16 {
        own[lid as usize] = 0;
    }
    wait();
    let i = group.x * BLOCK + lid;
    if i < by.count.x {
        add_here(&mut own[digit(at(keys, i), turn.x) as usize], 1);
    }
    wait();
    if lid < 16 {
        let blocks = by.count.x.div_ceil(BLOCK);
        put(counts, lid * blocks + group.x, own[lid as usize]);
    }
}

/// Counts become the first place for each digit of each block.
#[spirv(compute(threads(256)))]
pub fn sum_cs(
    #[spirv(local_invocation_index)] lid: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] counts: &mut [u32],
    #[spirv(workgroup)] sums: &mut [u32; 256],
) {
    let all = by.count.x.div_ceil(BLOCK) * 16;
    let each = all.div_ceil(256);
    let (first, end) = (lid * each, (lid * each + each).min(all));
    let mut sum = 0;
    let mut k = first;
    while k < end {
        sum += at(counts, k);
        k += 1;
    }
    sums[lid as usize] = sum;
    wait();
    if lid == 0 {
        let mut before = 0;
        let mut k = 0;
        while k < 256 {
            let own = sums[k];
            sums[k] = before;
            before += own;
            k += 1;
        }
    }
    wait();
    let mut before = sums[lid as usize];
    let mut k = first;
    while k < end {
        let own = at(counts, k);
        put(counts, k, before);
        before += own;
        k += 1;
    }
}

/// Every key goes to its place. Those with the same digit stay in order.
#[spirv(compute(threads(256)))]
pub fn move_cs(
    #[spirv(workgroup_id)] group: UVec3,
    #[spirv(local_invocation_index)] lid: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] keys: &[UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] to: &mut [UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] counts: &[u32],
    #[spirv(uniform, descriptor_set = 1, binding = 0)] turn: &UVec4,
    #[spirv(workgroup)] words: &mut [u32; 32],
) {
    if lid < 32 {
        words[lid as usize] = 0;
    }
    wait();
    let i = group.x * BLOCK + lid;
    if i >= by.count.x {
        // Nobody waits any more, but all must come by the same barriers.
        wait();
        return;
    }
    let key = at(keys, i);
    let d = digit(key, turn.x);
    // Eight digits to a word.
    add_here(&mut words[(lid / 8) as usize], d << (4 * (lid % 8)));
    wait();
    // How many before this one have the same digit.
    let same = d * 0x1111_1111;
    let mut before = 0;
    let mut k = 0;
    while k <= lid / 8 {
        let x = words[k as usize] ^ same;
        let mut other = (x | x >> 1 | x >> 2 | x >> 3) & 0x1111_1111;
        let mut some = 8;
        if k == lid / 8 {
            some = lid % 8;
            other &= (1u32 << (4 * some)) - 1;
        }
        before += some - other.count_ones();
        k += 1;
    }
    let blocks = by.count.x.div_ceil(BLOCK);
    put(to, at(counts, d * blocks + group.x) + before, key);
}

/// The copy of the old order.
#[spirv(compute(threads(64)))]
pub fn before_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] old: &mut [UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] new: &[UVec4],
) {
    if id.x < by.count.x {
        put(old, id.x, at(new, id.x));
    }
}

/// The pieces in the new order, from a copy of the old one.
#[spirv(compute(threads(64)))]
pub fn sorted_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] keys: &[UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] old: &[UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] new: &mut [UVec4],
) {
    if id.x < by.count.x {
        put(new, id.x, at(old, at(keys, id.x).z));
    }
}

/// As `before_cs`, for a buffer with more than one four for each piece.
#[spirv(compute(threads(64)))]
pub fn before_more_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] old: &mut [UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] new: &[UVec4],
) {
    let (i, each) = (id.x, new.len() as u32 / by.count.x);
    let mut k = 0;
    while i < by.count.x && k < each {
        put(old, each * i + k, at(new, each * i + k));
        k += 1;
    }
}

/// As `sorted_cs`, for a buffer with more than one four for each piece.
#[spirv(compute(threads(64)))]
pub fn sorted_more_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] keys: &[UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] old: &[UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] new: &mut [UVec4],
) {
    let (i, each) = (id.x, new.len() as u32 / by.count.x);
    if i < by.count.x {
        let from = at(keys, i).z;
        let mut k = 0;
        while k < each {
            put(new, each * i + k, at(old, each * from + k));
            k += 1;
        }
    }
}
