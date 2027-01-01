//! How much the card does for one picture. It gets some fuel, and stops where that ends:
//! also in the middle of a round, which then goes on with the next picture. So a picture
//! never has to wait for a round in which all pieces end their step.
//!
//! The host sends the same work for every picture, enough for many rounds. This kernel
//! says between two kernels how many groups of the next ones there really are.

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
/// The sort: what goes through all pieces, through blocks of them, and the sums.
pub const SORT: usize = 42;
pub const BLOCKS: usize = 45;
pub const SUMS: usize = 48;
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
/// Bunches that went through each of the three, and sorts: from these the host learns
/// what each of them costs.
pub const BUNCHES: usize = 58;
pub const SORTS: usize = 61;
/// Set by the host: what a round costs whoever ends a step, a sort, and a bunch in each of
/// the three. In units of fuel.
pub const COST: usize = 64;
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
        let mut on = 0;
        if plan[STAGE] == 0 && plan[SINCE] >= SOON && plan[FUEL] >= plan[COST + 1] {
            on = 1;
            plan[SINCE] = 0;
            plan[SORTS] += 1;
            burn(plan, plan[COST + 1]);
        }
        groups(plan, SORT, on * by.count.x.div_ceil(64));
        groups(plan, BLOCKS, on * by.count.x.div_ceil(256));
        groups(plan, SUMS, on);
    } else if which.x == 1 {
        let mut on = 0;
        if plan[STAGE] == 0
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
        let all = list[0];
        let mut k = 0;
        while k < 3 {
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
