//! How much the card does for one picture. It gets some fuel, and stops where that ends:
//! also in the middle of a round, which then goes on with the next picture. So a picture
//! never has to wait for a round in which all pieces end their step.
//!
//! The host sends the same work for every picture, enough for many rounds. This kernel
//! says between two kernels how many groups of the next ones there really are.

use crate::sort::{BLOCK, DIGITS, SOME};
use crate::{By, FROM_DENSE, FROM_PULL, FROM_PUSH, NOW};
use spirv_std::glam::UVec4;
use spirv_std::spirv;

/// Places in the plan. First how many groups there are, three numbers for each kernel.
pub const CLOCK: usize = 0;
/// For those that go through all pieces.
pub const ALL: usize = 3;
pub const LEAVES: usize = 6;
/// Seven levels.
pub const LEVELS: usize = 9;
pub const DENSE: usize = 30;
pub const PULL: usize = 33;
pub const PUSH: usize = 36;
pub const LEAST: usize = 39;
/// The step of a sort that is next, from 1 on; 0 if none is under way.
pub const SORTING: usize = 42;
/// Where the round stands: 0 between two of them, 1 to 3 at `dense`, `pull`, `push`; and
/// at which bunch of the list.
pub const STAGE: usize = 51;
pub const FROM: usize = 52;
/// Set by the host: how much may be done, and the moment to get to.
pub const FUEL: usize = 53;
pub const UNTIL: usize = 54;
/// Rounds since the last sort, all rounds, and all fuel that was used.
pub const SINCE: usize = 55;
pub const ROUNDS: usize = 56;
pub const USED: usize = 57;
/// Bunches that went through each of the three, and 256 for each sort: from these the host
/// learns what each of them costs.
pub const BUNCHES: usize = 58;
pub const SORTS: usize = 61;
/// Set by the host: what a round costs whoever ends a step, a sort, and a bunch in each of
/// the three. In units of fuel.
pub const COST: usize = 64;
/// Groups for each step of a sort: nine numbers for each. The keys; eight turns (groups for the
/// blocks, for some of their counts, for the sum of it all); for each thing that is known about
/// a piece a copy in the new order; and all of those back.
pub const STEPS: usize = 72;
const TURNS: u32 = 8;
/// What the keys, a turn, a copy and a way back cost: shares of 256 of a sort, for ten things.
const SHARES: [u32; 4] = [8, 14, 9, 5];
/// Rounds after which a sort is due, and those after which nothing goes on without one.
const SOON: u32 = 8;
const LATEST: u32 = 24;

fn groups(plan: &mut [u32], place: usize, many: u32) {
    plan[place] = many;
    plan[place + 1] = 1;
    plan[place + 2] = 1;
}

fn burn(plan: &mut [u32], some: u32) {
    let some = some.min(plan[FUEL]);
    plan[FUEL] -= some;
    plan[USED] += some;
}

/// `which`: 0 before a sort, 1 before a round, 2 when it is known who ends a step.
#[spirv(compute(threads(1)))]
pub fn tell_cs(
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] clock: &mut [u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 9)] list: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 14)] plan: &mut [u32],
    #[spirv(uniform, descriptor_set = 1, binding = 0)] which: &UVec4,
) {
    let bunches = by.count.w;
    if which.x == 0 {
        // A sort may go on with the next picture too. No piece moves until it is done, and all
        // are in the old order until its last step.
        let copies = which.y;
        let last = 1 + TURNS + copies;
        if plan[STAGE] == 0 && plan[SORTING] == 0 && plan[SINCE] >= SOON {
            plan[SORTING] = 1;
            plan[SINCE] = 0;
        }
        // There may be less to copy than when it began.
        plan[SORTING] = plan[SORTING].min(last + 1);
        let mut done = 0;
        let mut k = 0;
        while k <= last {
            let [keys, turn, copy, back] = SHARES;
            let share = if k == 0 {
                keys
            } else if k <= TURNS {
                turn
            } else if k < last {
                copy
            } else {
                back * copies
            };
            let cost = plan[COST + 1] / 256 * share;
            let mut on = 0;
            if plan[SORTING] == k + 1 && (done == 0 || plan[FUEL] >= cost) {
                on = 1;
                done += share;
                burn(plan, cost);
                plan[SORTING] = if k == last { 0 } else { k + 2 };
            }
            let to = STEPS + 9 * k as usize;
            if k >= 1 && k <= TURNS {
                let blocks = by.count.x.div_ceil(BLOCK);
                groups(plan, to, on * blocks);
                groups(plan, to + 3, on * (blocks * DIGITS).div_ceil(SOME));
                groups(plan, to + 6, on);
            } else {
                groups(plan, to, on * by.count.x.div_ceil(64));
            }
            k += 1;
        }
        plan[SORTS] += done;
    } else if which.x == 1 {
        let mut on = 0;
        if plan[STAGE] == 0
            && plan[SORTING] == 0
            && plan[FUEL] >= plan[COST]
            && plan[SINCE] < LATEST
            && clock[NOW] < plan[UNTIL]
        {
            on = 1;
            plan[STAGE] = 1;
            plan[FROM] = 0;
            plan[SINCE] += 1;
            plan[ROUNDS] += 1;
            burn(plan, plan[COST]);
        }
        groups(plan, CLOCK, on);
        groups(plan, ALL, on * bunches);
        groups(plan, LEAVES, on * by.count.y.div_ceil(64));
        let mut k = 1;
        while k < 8 {
            groups(plan, LEVELS + 3 * (k - 1), on * by.level[k].y.div_ceil(64));
            k += 1;
        }
    } else {
        let mut k = 0;
        while k < 3 {
            // Not all of them need a new pull if it may be older than a step.
            let all = if k == 1 && by.quick.y > 0.0 {
                list[4]
            } else {
                list[0]
            };
            let mut some = 0;
            if plan[STAGE] == k as u32 + 1 {
                let from = plan[FROM];
                let cost = plan[COST + 2 + k].max(1);
                some = (all - from).min(plan[FUEL].div_ceil(cost));
                if k == 1 && by.hole.z <= 0.0 {
                    // Nothing attracts anything.
                    some = 0;
                    plan[FROM] = all;
                } else {
                    plan[FROM] = from + some;
                }
                let place = [FROM_DENSE, FROM_PULL, FROM_PUSH][k];
                clock[place] = from;
                burn(plan, some * cost);
                plan[BUNCHES + k] += some;
                if plan[FROM] >= all {
                    plan[STAGE] = k as u32 + 2;
                    plan[FROM] = 0;
                }
            }
            groups(plan, [DENSE, PULL, PUSH][k], some);
            k += 1;
        }
        let ends = plan[STAGE] == 4;
        if ends {
            plan[STAGE] = 0;
        }
        groups(plan, LEAST, if ends { bunches } else { 0 });
    }
}
