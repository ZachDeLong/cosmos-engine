//! Puts the pieces in the order of Hilbert's curve, so that neighbours in space
//! become neighbours in memory. Six bits of 48 at a time, the last ones first.
//!
//! The keys lie in three parts, one behind the other: the last 24 bits of all, the first 24 bits,
//! and the number of the piece in the old order. So a turn reads only what it needs, and once the
//! last 24 bits are done they stay behind.

use crate::{add_here, at, either, largest, of, put, set_here, wait, By, FAR_AWAY};
use spirv_std::glam::{UVec3, UVec4, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// Keys that one group handles.
pub const BLOCK: u32 = 1024;
/// As many at once, and how often.
const ROW: u32 = 256;
const ROWS: u32 = BLOCK / ROW;
/// What six bits can say.
pub const DIGITS: u32 = 64;
/// Turns for the last 24 bits; then as many for the first ones.
const HALF: u32 = 4;
/// Counts that one group adds up.
pub const SOME: u32 = 256;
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
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] keys: &mut [u32],
) {
    let (i, n) = (id.x, by.count.x);
    if i >= n {
        return;
    }
    let p = at(place, i);
    if p.w <= 0.0 {
        put(keys, i, !0);
        put(keys, n + i, !0);
        put(keys, 2 * n + i, i);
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
    put(keys, i, low);
    put(keys, n + i, high);
    put(keys, 2 * n + i, i);
}

/// What counts of the key at `i` in this turn.
#[inline]
fn digit(keys: &[u32], n: u32, i: u32, turn: u32) -> u32 {
    let (from, by) = if turn < HALF {
        (i, turn)
    } else {
        (n + i, turn - HALF)
    };
    at(keys, from) >> (6 * by) & (DIGITS - 1)
}

fn counts_of(by: &By) -> u32 {
    by.count.x.div_ceil(BLOCK) * DIGITS
}

/// How many keys of each block have each digit. All blocks of digit 0 come first.
#[spirv(compute(threads(256)))]
pub fn count_cs(
    #[spirv(workgroup_id)] group: UVec3,
    #[spirv(local_invocation_index)] lid: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] keys: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] counts: &mut [u32],
    #[spirv(uniform, descriptor_set = 1, binding = 0)] turn: &UVec4,
    #[spirv(workgroup)] own: &mut [u32; DIGITS as usize],
) {
    if lid < DIGITS {
        set_here(&mut own[lid as usize], 0);
    }
    wait();
    let n = by.count.x;
    let mut k = 0;
    while k < ROWS {
        let i = group.x * BLOCK + k * ROW + lid;
        if i < n {
            add_here(&mut own[digit(keys, n, i, turn.x) as usize], 1);
        }
        k += 1;
    }
    wait();
    if lid < DIGITS {
        put(counts, lid * n.div_ceil(BLOCK) + group.x, of(own, lid));
    }
}

/// Sums of 256 counts each, which lie behind the counts.
#[spirv(compute(threads(256)))]
pub fn some_cs(
    #[spirv(workgroup_id)] group: UVec3,
    #[spirv(local_invocation_index)] lid: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] counts: &mut [u32],
    #[spirv(workgroup)] sum: &mut u32,
) {
    if lid == 0 {
        set_here(sum, 0);
    }
    wait();
    let all = counts_of(by);
    let i = group.x * SOME + lid;
    if i < all {
        add_here(sum, at(counts, i));
    }
    wait();
    if lid == 0 {
        put(counts, all + group.x, *sum);
    }
}

/// Those sums become what is before each of them.
#[spirv(compute(threads(256)))]
pub fn sum_cs(
    #[spirv(local_invocation_index)] lid: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] counts: &mut [u32],
    #[spirv(workgroup)] sums: &mut [u32; 256],
) {
    let from = counts_of(by);
    let all = from.div_ceil(SOME);
    let each = all.div_ceil(256);
    let (first, end) = (lid * each, (lid * each + each).min(all));
    let mut sum = 0;
    let mut k = first;
    while k < end {
        sum += at(counts, from + k);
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
        let own = at(counts, from + k);
        put(counts, from + k, before);
        before += own;
        k += 1;
    }
}

/// Counts become the first place for each digit of each block.
#[spirv(compute(threads(256)))]
pub fn first_cs(
    #[spirv(workgroup_id)] group: UVec3,
    #[spirv(local_invocation_index)] lid: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] counts: &mut [u32],
    #[spirv(workgroup)] sums: &mut [u32; 256],
) {
    let all = counts_of(by);
    let i = group.x * SOME + lid;
    let mut own = 0;
    if i < all {
        own = at(counts, i);
    }
    sums[lid as usize] = own;
    wait();
    // Twice as many are summed up each time.
    let mut k = 1;
    while k < 256 {
        if lid & k != 0 {
            sums[lid as usize] += sums[((lid & !(k - 1)) - 1) as usize];
        }
        wait();
        k *= 2;
    }
    if i < all {
        let before = at(counts, all + group.x);
        put(counts, i, before + sums[lid as usize] - own);
    }
}

/// Every key goes to its place. Those with the same digit stay in order.
#[spirv(compute(threads(256)))]
pub fn move_cs(
    #[spirv(workgroup_id)] group: UVec3,
    #[spirv(local_invocation_index)] lid: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] keys: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] to: &mut [u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] counts: &[u32],
    #[spirv(uniform, descriptor_set = 1, binding = 0)] turn: &UVec4,
    // For each of the six bits which of the 256 keys have it.
    #[spirv(workgroup)] words: &mut [u32; 48],
    // How many of each digit there were in the rows before.
    #[spirv(workgroup)] rows: &mut [u32; DIGITS as usize],
) {
    let n = by.count.x;
    let blocks = n.div_ceil(BLOCK);
    if lid < DIGITS {
        set_here(&mut rows[lid as usize], 0);
    }
    let mut k = 0;
    while k < ROWS {
        if lid < 48 {
            set_here(&mut words[lid as usize], 0);
        }
        wait();
        let i = group.x * BLOCK + k * ROW + lid;
        let mut d = 0;
        if i < n {
            d = digit(keys, n, i, turn.x);
            let mut b = 0;
            while b < 6 {
                // For all bits, set or not: with a question in here threads left the loop after
                // the first one that was set.
                let bit = (d >> b & 1) << (lid % 32);
                either(&mut words[(8 * b + lid / 32) as usize], bit);
                b += 1;
            }
        }
        wait();
        if i < n {
            // How many before this one have the same digit. Those beyond the end come last.
            let mut before = of(rows, d);
            let mut w = 0;
            while w <= lid / 32 {
                let mut same = !0;
                let mut b = 0;
                while b < 6 {
                    same &= of(words, 8 * b + w) ^ ((d >> b & 1).wrapping_sub(1));
                    b += 1;
                }
                if w == lid / 32 {
                    same &= (1 << (lid % 32)) - 1;
                }
                before += same.count_ones();
                w += 1;
            }
            let new = at(counts, d * blocks + group.x) + before;
            if turn.x < HALF {
                put(to, new, at(keys, i));
            }
            put(to, n + new, at(keys, n + i));
            put(to, 2 * n + new, at(keys, 2 * n + i));
        }
        wait();
        if i < n {
            add_here(&mut rows[d as usize], 1);
        }
        wait();
        k += 1;
    }
}

/// The copy, back where it belongs.
#[spirv(compute(threads(64)))]
pub fn back_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] to: &mut [UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] from: &[UVec4],
) {
    if id.x < by.count.x {
        put(to, id.x, at(from, id.x));
    }
}

/// The pieces in the new order, as a copy: until that is done for all that is known about them,
/// it all stays in the old one.
#[spirv(compute(threads(64)))]
pub fn sorted_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] keys: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] old: &[UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] new: &mut [UVec4],
) {
    if id.x < by.count.x {
        put(new, id.x, at(old, at(keys, 2 * by.count.x + id.x)));
    }
}

/// As `back_cs`, for a buffer with more than one four for each piece.
#[spirv(compute(threads(64)))]
pub fn back_more_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] to: &mut [UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] from: &[UVec4],
) {
    let (i, each) = (id.x, from.len() as u32 / by.count.x);
    let mut k = 0;
    while i < by.count.x && k < each {
        put(to, each * i + k, at(from, each * i + k));
        k += 1;
    }
}

/// As `sorted_cs`, for a buffer with more than one four for each piece.
#[spirv(compute(threads(64)))]
pub fn sorted_more_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] keys: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] old: &[UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] new: &mut [UVec4],
) {
    let (i, each) = (id.x, new.len() as u32 / by.count.x);
    if i < by.count.x {
        let from = at(keys, 2 * by.count.x + i);
        let mut k = 0;
        while k < each {
            put(new, each * i + k, at(old, each * from + k));
            k += 1;
        }
    }
}
