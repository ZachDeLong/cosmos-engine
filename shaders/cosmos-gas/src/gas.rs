//! How the gas moves: the equations of Price et al. 2018 (PASA 35, e031) for
//! smoothed particles, with the heat kept as an entropy. A piece has its place, how
//! far it reaches, its speed and its entropy P / rho^gamma, which only shocks (and
//! the heat that goes from piece to piece in them) change.
//!
//! Rock and iron keep their heat itself, which the work of their pressure changes too. A
//! piece of iron is heavier than one of rock, by about as much as iron is denser where the
//! two meet. A piece counts its neighbours, not their mass, so its density is its own mass
//! over the room it has: iron next to rock does not take it for thinner iron (the way of
//! Ott and Schnetter 2003, physics/0303112).

use crate::law::{
    fall, fall_to_star, given, not_counted, softened, softened_wendland, spline, tide, wendland,
};
use crate::made::{self, Table};
use crate::rock::{self, Mark, IRON, OLIVINE};
use crate::solid::{
    even, full as full_stress, grows, material, mended, pulls, slips, smooth, Grips,
};
use crate::tree::{
    begin, down, leaves_near, neighbours, seek, size, which, Heads, Lie, Node, Seekers, LOOK, NEAR,
    WAIT,
};
use crate::{
    add, add_here, at, either, lay, least, most, most_here, of, put, set_here, shortest, wait,
    weighs, By, BUNCH, EATEN, FOUR, FROM_DENSE, FROM_PULL, FROM_PUSH, FULL, LEAF, NEXT, NOW, STEP,
    TICKS,
};
use spirv_std::glam::{uvec4, vec3, vec4, Mat3, UVec3, UVec4, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// How a piece is spread out: as a cubic spline, or as Wendland's function.
#[inline]
fn spread<const WIDE: bool>(q: f32) -> (f32, f32) {
    if WIDE {
        wendland(q)
    } else {
        spline(q)
    }
}

/// A piece looks for neighbours a little farther than it reaches, so that it can grow
/// without a new search. Only a little: a lone piece beside a dense stream reaches just into
/// its edge, and a tenth more would be ten thousand pieces.
const MORE: f32 = 1.04;
/// If that was too little, once more and farther.
const EVEN_MORE: f32 = 1.12;

/// So that a rounded number leaves no neighbour out.
const JUST_MORE: f32 = 1.000_01;

/// Which of four pieces are within `reach` of `x`, or with `both` within twice their own.
#[inline]
fn hit4<const BOX: bool>(
    by: &By,
    tile: &[Vec4; 64],
    x: Vec3,
    reach: f32,
    both: bool,
    j: u32,
) -> u32 {
    let (a, b) = (of(tile, j), of(tile, j + 1));
    let (c, d) = (of(tile, j + 2), of(tile, j + 3));
    let one = |q: Vec4| -> u32 {
        let mut d = x - q.truncate();
        if BOX {
            d = shortest(by, d);
        }
        let mut far = reach;
        if both {
            far = far.max(2.0 * q.w);
        }
        (d.dot(d) < far * far && q.w > 0.0) as u32
    };
    one(a) | one(b) << 1 | one(c) << 2 | one(d) << 3
}

/// The same for all 64, as bits. Few pieces that are looked at are neighbours, and what is done
/// with those takes long. Without this nearly every one would keep a whole row of threads
/// busy for the sake of one or two of them.
#[inline]
fn hits<const BOX: bool>(
    by: &By,
    tile: &[Vec4; 64],
    x: Vec3,
    reach: f32,
    both: bool,
) -> (u32, u32) {
    let (mut low, mut high) = (0, 0);
    let mut j = 0;
    while j < 32 {
        low |= hit4::<BOX>(by, tile, x, reach, both, j) << j;
        high |= hit4::<BOX>(by, tile, x, reach, both, j + 32) << j;
        j += 4;
    }
    (low, high)
}

/// The first of them, which is then gone.
#[inline]
fn next_hit(hits: &mut (u32, u32)) -> u32 {
    if hits.0 != 0 {
        let j = hits.0.trailing_zeros();
        hits.0 &= hits.0 - 1;
        j
    } else {
        let j = hits.1.trailing_zeros();
        hits.1 &= hits.1 - 1;
        32 + j
    }
}

/// What a piece is waiting for: when its step began, how often the longest step is
/// halved for it (with [`ENDS`] if that step ends now), which one it was at first, and
/// the bits of the heat that shocks have made in it, over its mass.
///
/// A step can only begin at a multiple of its length, so a piece that is woken early has to take
/// short ones for a while. With `By::near_size.z` its neighbours are told the step that it
/// needs, from [`NEEDS`] on, and not that one: else they would be woken for it, at a moment that
/// is as uneven, and theirs after them, through all of the gas. And then each piece takes its
/// own step, not the shortest one in its bunch.
type State = UVec4;

const ENDS: u32 = 256;
const NEEDS: u32 = 1 << 16;

/// How often the longest step is halved for a piece now.
fn halved(s: State) -> u32 {
    s.y & (ENDS - 1)
}

/// Its step in units of time.
fn planned(by: &By, bin: u32) -> f32 {
    if bin > 31 {
        // It has not moved yet.
        0.0
    } else {
        by.time.x / (1u32 << bin) as f32
    }
}

fn unit(by: &By) -> f32 {
    by.time.x / TICKS as f32
}

/// How long ago the middle of a step was that began at `from`.
#[inline]
pub fn since(by: &By, now: u32, from: u32, bin: u32) -> f32 {
    (now - from) as f32 * unit(by) - 0.5 * planned(by, bin & (ENDS - 1))
}

/// On to the next moment, and an empty list of bunches.
#[spirv(compute(threads(1)))]
pub fn clock_cs(
    #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] clock: &mut [u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 9)] groups: &mut [u32],
) {
    let step = clock[NEXT];
    clock[STEP] = step;
    clock[NOW] += step;
    clock[NEXT] = TICKS;
    groups[0] = 0;
    groups[1] = 1;
    groups[2] = 1;
    // The bunches that need a new pull, if that are not all of them.
    groups[4] = 0;
    groups[5] = 1;
    groups[6] = 1;
}

/// All pieces fall for as long as this round takes. What the gas does to itself comes
/// in kicks at both ends of a piece's own step; what it has gained since is guessed.
#[spirv(compute(threads(64)))]
pub fn drift_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &mut [Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] speed: &mut [Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] push: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] guess: &mut [Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] state: &[State],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] clock: &mut [u32],
) {
    let i = id.x;
    if i >= by.count.x {
        return;
    }
    let p = at(place, i);
    if p.w <= 0.0 {
        return;
    }
    let dt = clock[STEP] as f32 * unit(by);
    let s = at(state, i);
    let (mut x, q) = (p.truncate(), at(speed, i));
    let mut v = q.truncate();
    if dt > 0.0 {
        let left = 1.0 - by.time.z * dt;
        if by.turn.x > 0.0 {
            // To the speed of a world that turns as one.
            let (a, w) = if x.x < 0.0 {
                (-by.turn.x, by.turn.y)
            } else {
                (by.turn.x, by.turn.z)
            };
            let round = vec3(-x.y * w, (x.x - a) * w, 0.0);
            v = round + (v - round) * left;
        } else {
            v *= left;
        }
        if (s.z as f32) < by.star.w {
            v *= 1.0 - by.star.z * dt;
        }
        if by.star.x > 0.0 {
            let r = x.length();
            let some = (dt / (0.03 * r * r.sqrt())).ceil().max(1.0).min(8.0);
            let mut k = 0.0;
            while k < some {
                (x, v) = fall_to_star(x, v, dt / some, by.star.x, by.star.y);
                k += 1.0;
            }
        } else if by.hole.x > 0.5 {
            // Close to the hole in shorter steps, about 1/30 of a turn at the most.
            let r = x.length();
            let some = (dt / (0.1 * r * r.sqrt())).ceil().max(1.0).min(8.0);
            let mut k = 0.0;
            while k < some {
                (x, v) = fall(x, v, dt / some, by.time.w);
                k += 1.0;
            }
            if x.length() < by.hole.y {
                add(&mut clock[EATEN], 1);
                // Where and how fast it was stays, so that its energy can be counted.
                let gone = (clock[NOW] - s.x) as f32 * unit(by) - 0.5 * planned(by, halved(s));
                put(place, i, x.extend(-1.0));
                put(guess, i, (v + at(push, i).truncate() * gone).extend(q.w));
                return;
            }
        } else {
            x += v * dt;
            // Back in at the other wall. Without walls this changes nothing.
            x -= by.side.truncate() * (x * by.over.truncate()).floor();
        }
        put(place, i, x.extend(p.w));
        put(speed, i, v.extend(q.w));
    }
    let gone = (clock[NOW] - s.x) as f32 * unit(by) - 0.5 * planned(by, halved(s));
    let a = at(push, i);
    put(
        guess,
        i,
        (v + a.truncate() * gone).extend((q.w + a.w * gone).max(0.0)),
    );
}

/// Whether the pull on a piece is so old that it has to be worked out anew ([`By::quick`].y):
/// `weight.w` is when that was done last, `trend.w` for how many moments it is good.
#[inline]
fn is_old(now: u32, weight: Vec4, trend: Vec4) -> bool {
    now - weight.w.to_bits() >= trend.w.to_bits()
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn mark_in<const LATE: bool>(
    group: UVec3,
    lid: u32,
    by: &By,
    place: &[Vec4],
    state: &mut [State],
    clock: &[u32],
    groups: &mut [u32],
    list: &mut [u32],
    woken: &mut [u32],
    weight: &[Vec4],
    trend: &[Vec4],
    any: &mut u32,
) -> u32 {
    if lid == 0 {
        set_here(any, 0);
    }
    wait();
    let i = group.x * BUNCH + lid;
    if i < by.count.x && at(place, i).w > 0.0 {
        let mut s = at(state, i);
        let now = clock[NOW];
        let bin = halved(s);
        let ends = bin > 31 || now - s.x >= TICKS >> bin;
        // A neighbour that has much shorter steps ends this one early.
        let early = at(woken, i) > bin + 2 && now > s.x;
        if by.flags.x > 0 || ((ends || early) && clock[STEP] > 0) {
            s.y |= ENDS;
            put(state, i, s);
            let mut what = 1;
            if LATE && (by.flags.x > 0 || is_old(now, at(weight, i), at(trend, i))) {
                what = 2;
            }
            most_here(any, what);
        }
        put(woken, i, 0);
    }
    wait();
    let what = *any;
    if lid == 0 && what > 0 {
        let to = add(&mut groups[0], 1);
        put(list, to, group.x);
    }
    what
}

/// Which bunches have a piece whose step ends.
#[spirv(compute(threads(64)))]
pub fn mark_cs(
    #[spirv(workgroup_id)] group: UVec3,
    #[spirv(local_invocation_index)] lid: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] state: &mut [State],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] clock: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 9)] groups: &mut [u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 10)] list: &mut [u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 11)] woken: &mut [u32],
    #[spirv(workgroup)] any: &mut u32,
) {
    mark_in::<false>(
        group, lid, by, place, state, clock, groups, list, woken, // Not read:
        place, place, any,
    );
}

/// The same, and which of them need a new pull too.
#[spirv(compute(threads(64)))]
pub fn mark_late_cs(
    #[spirv(workgroup_id)] group: UVec3,
    #[spirv(local_invocation_index)] lid: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] state: &mut [State],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] clock: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 9)] groups: &mut [u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 10)] list: &mut [u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 11)] woken: &mut [u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 12)] weight: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 20)] trend: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 21)] olds: &mut [u32],
    #[spirv(workgroup)] any: &mut u32,
) {
    let what = mark_in::<true>(
        group, lid, by, place, state, clock, groups, list, woken, weight, trend, any,
    );
    if lid == 0 && what > 1 {
        let to = add(&mut groups[4], 1);
        put(olds, to, group.x);
    }
}

/// How dense the gas is around each piece, and how far it reaches: so far that there
/// is always the same mass within.
#[allow(clippy::too_many_arguments)]
#[inline]
fn dense_in<const BOX: bool, const WIDE: bool>(
    group: UVec3,
    lid: u32,
    by: &By,
    place: &mut [Vec4],
    nodes: &[Node],
    dense: &mut [Vec4],
    guess: &[Vec4],
    state: &[State],
    clock: &mut [u32],
    list: &[u32],
    lean: &[Vec4],
    tables: &[Vec4],
    boxes: &mut [u32; WAIT],
    near: &mut [u32; NEAR],
    heads: &mut Heads,
    seekers: &mut Seekers,
    marks: &mut [u32; 4],
    tile: &mut [Vec4; 64],
) {
    let i = at(list, group.x + clock[FROM_DENSE]) * BUNCH + lid;
    let mut p = vec4(0.0, 0.0, 0.0, -1.0);
    if i < by.count.x {
        p = at(place, i);
    }
    let mut alive = p.w > 0.0;
    if WIDE && !BOX && by.near_size.z > 0.5 && alive {
        // The others of the bunch stay as they are until their own steps end. One that reaches
        // far has very many neighbours, and all of the bunch would go through them.
        alive = at(state, i).y & ENDS != 0;
    }
    let x = p.truncate();
    let (mass, eta) = (by.gas.x, by.gas.z);
    let first = p.w.max(1e-20);
    let own = if WIDE { not_counted(eta) } else { 0.0 };
    let mut h = first;
    // It may not grow beyond this before there is a new search.
    let mut limit = MORE * first;
    // As a rule all neighbours fit into the list, and it can be used again.
    let mut again = true;
    let mut leaves = 0;
    let (mut rho, mut slope) = (0.0, 1.0);
    // As a rule once is enough: the way to the right reach is nearly straight.
    let mut turn = 0;
    while turn < 3 {
        let (mut sum, mut fell) = (0.0, 0.0);
        if WIDE {
            (sum, fell) = (-own, 3.0 * own);
        }
        let own_h = 1.0 / h;
        if again {
            if !BOX {
                seek(lid, x, if alive { 2.0 * limit } else { -1.0 }, seekers);
            }
            begin(by, lid, boxes, heads);
        }
        let mut parts = 0;
        loop {
            if again {
                let reach = if alive { 2.0 * limit } else { -1.0 };
                if BOX {
                    neighbours::<BOX>(by, nodes, lid, x, reach, false, boxes, near, heads);
                    leaves = heads.near;
                } else {
                    leaves = leaves_near(by, nodes, lid, false, seekers, marks, boxes, near, heads);
                }
            }
            let mut k = 0;
            while k < leaves {
                let which = k + lid / LEAF;
                let mut q = vec4(0.0, 0.0, 0.0, -1.0);
                if which < leaves {
                    let j = of(near, which) * LEAF + lid % LEAF;
                    if j < by.count.x {
                        q = at(place, j);
                    }
                }
                lay(tile, lid, q);
                wait();
                if alive {
                    let far = 2.0 * h * JUST_MORE;
                    let mut hits = hits::<BOX>(by, tile, x, far, false);
                    while hits.0 | hits.1 != 0 {
                        let j = next_hit(&mut hits);
                        let q = of(tile, j);
                        let mut d = x - q.truncate();
                        if BOX {
                            d = shortest(by, d);
                        }
                        let s = d.dot(d).sqrt() * own_h;
                        if s < 2.0 {
                            let (w, f) = spread::<WIDE>(s);
                            sum += w;
                            // By how much this falls if the piece reaches farther.
                            fell -= 3.0 * w + s * f;
                        }
                    }
                }
                wait();
                k += FOUR;
            }
            if heads.wait == 0 {
                break;
            }
            // There are more than fit.
            more_leaves(lid, heads);
            parts += 1;
        }
        again = parts > 0;
        full(lid, heads, clock);
        let h3 = own_h * own_h * own_h;
        sum *= mass * h3;
        fell *= mass * h3 * own_h;
        // The density that goes with this reach.
        let wanted = mass * eta * eta * eta * h3;
        slope = 1.0 + h / (3.0 * wanted) * fell;
        let off = wanted - sum;
        let next = h + h * off / (3.0 * wanted * slope.max(0.1));
        // Never much at once.
        let next = next.max(0.8 * h).min(1.25 * h).min(by.time.y);
        let far = (next - h).abs() / h;
        let beyond = next > limit;
        h = next.min(limit);
        rho = if next < by.time.y {
            let e = eta / h;
            mass * e * e * e
        } else {
            sum
        };
        turn += 1;
        if lid == 0 {
            set_here(&mut heads.most, 0);
        }
        wait();
        if alive && far > 0.02 {
            most_here(&mut heads.most, if beyond { 2 } else { 1 });
        }
        wait();
        if heads.most == 0 {
            break;
        }
        if heads.most == 2 && turn < 3 {
            // Somebody has to look farther.
            again = true;
            if beyond && far > 0.02 {
                h = next;
                limit = EVEN_MORE * next;
            }
        }
    }
    if alive {
        let gamma = by.gas.y;
        let s = at(state, i);
        let mut bin = halved(s);
        if WIDE && !BOX && by.near_size.z > 0.5 {
            bin = s.y / NEEDS;
        }
        let own = at(guess, i).w;
        put(place, i, x.extend(h));
        let fades = by.fade.x > 0.5;
        // Pressure over density.
        let (heat, mark);
        if by.rock.x > 0.5 {
            // `rho` is what the density would be if all pieces were rock.
            let iron = (s.z as f32) < by.rock.y;
            let ice = (s.z as f32) >= by.ice.x;
            let (p, sound) = if by.rock.x > 1.5 {
                let from = if iron {
                    by.tables.x
                } else if ice {
                    by.tables.z
                } else {
                    by.tables.y
                };
                let own_table = Table { all: tables, from };
                made::push(&own_table, rho * weighs(by, s.z), own)
            } else if iron {
                rock::push(&IRON, rho * by.rock.z, own)
            } else {
                rock::push(&OLIVINE, rho, own)
            };
            heat = p / rho;
            let friction = if by.rock.w > 0.5 || fades {
                at(lean, i).w
            } else {
                1.0
            };
            mark = Mark {
                sound,
                friction,
                iron,
                ice,
                bin,
            }
            .pack();
        } else {
            heat = own * rho.powf(gamma - 1.0);
            // The bin, and half of the friction after the point.
            let friction = if fades { at(lean, i).w } else { 1.0 };
            mark = bin as f32 + 0.5 * friction;
        }
        put(dense, i, vec4(rho, 1.0 / slope.max(0.1), heat, mark));
    }
}

/// `dense_in` as a kernel, and the same for tests in a box without an end, and for pieces
/// that are spread out as Wendland's function.
macro_rules! dense_as {
    ($name:ident, $box:literal, $wide:literal) => {
        #[spirv(compute(threads(64)))]
        pub fn $name(
            #[spirv(workgroup_id)] group: UVec3,
            #[spirv(local_invocation_index)] lid: u32,
            #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
            #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &mut [Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] nodes: &[Node],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] dense: &mut [Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] guess: &[Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] state: &[State],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] clock: &mut [u32],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 10)] list: &[u32],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 13)] lean: &[Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 14)] tables: &[Vec4],
            #[spirv(workgroup)] boxes: &mut [u32; WAIT],
            #[spirv(workgroup)] near: &mut [u32; NEAR],
            #[spirv(workgroup)] heads: &mut Heads,
            #[spirv(workgroup)] seekers: &mut Seekers,
            #[spirv(workgroup)] marks: &mut [u32; 4],
            #[spirv(workgroup)] tile: &mut [Vec4; 64],
        ) {
            dense_in::<$box, $wide>(
                group, lid, by, place, nodes, dense, guess, state, clock, list, lean, tables,
                boxes, near, heads, seekers, marks, tile,
            );
        }
    };
}
dense_as!(dense_cs, false, false);
dense_as!(dense_box_cs, true, false);
dense_as!(dense_wide_cs, false, true);
dense_as!(dense_wide_box_cs, true, true);

/// An empty list of leaves, to go on with those that did not fit.
fn more_leaves(lid: u32, heads: &mut Heads) {
    if lid == 0 {
        set_here(&mut heads.near, 0);
    }
    wait();
}

/// Boxes that count as one.
const FAR: usize = 192;

/// How strongly the pieces that attract each other pull at those of a bunch.
#[allow(clippy::too_many_arguments)]
#[inline]
fn pull_in<const WIDE: bool, const FINE: bool>(
    group: UVec3,
    lid: u32,
    by: &By,
    place: &[Vec4],
    nodes: &[Node],
    state: &[State],
    clock: &mut [u32],
    list: &[u32],
    weight: &mut [Vec4],
    lies: &[Lie],
    boxes: &mut [u32; WAIT],
    near: &mut [u32; NEAR],
    far: &mut [u32; FAR],
    heads: &mut Heads,
    tile: &mut [Vec4; 64],
    tile_s: &mut [Vec4; 64],
    tile_c: &mut [Vec4; 64],
) {
    let i = at(list, group.x + clock[FROM_PULL]) * BUNCH + lid;
    let mut p = vec4(0.0, 0.0, 0.0, -1.0);
    if i < by.count.x {
        p = at(place, i);
    }
    let alive = p.w > 0.0 && at(state, i).z < by.flags.z;
    let living = p.w > 0.0;
    // A lone piece reaches far, but as a weight it is a lump. This also keeps it from
    // opening every box around it.
    let mut softest = f32::from_bits(by.flags.w);
    if by.flags.w == 0 {
        softest = 1e30;
    }
    p.w = p.w.min(softest);
    let x = p.truncate();
    let own_h = 1.0 / p.w.max(1e-20);
    let half = 0.5;
    let mut sum = Vec3::ZERO;
    begin(by, lid, boxes, heads);
    while heads.wait > 0 {
        // Look into boxes until a list could overflow.
        loop {
            let many = heads.wait.min(WAIT as u32);
            if many == 0 || heads.near > NEAR as u32 - LOOK || heads.far > FAR as u32 - LOOK {
                break;
            }
            let some = many.min(LOOK);
            let first = many - some;
            if alive {
                let mut bits = 0;
                let mut k = 0;
                while k < some {
                    let n = at(nodes, which(by, of(boxes, first + k)).1);
                    let d = n.middle.truncate() - x;
                    let d2 = d.dot(d);
                    let size = size(&n);
                    let reach = 2.0 * p.w.max(n.low.w.min(softest)) + size;
                    if n.middle.w > 0.0
                        && (d2 * by.hole.w * by.hole.w <= size * size || d2 <= reach * reach)
                    {
                        bits |= 1 << k;
                    }
                    k += 1;
                    if k == some {
                        either(&mut heads.open, bits);
                    }
                }
            }
            let own = of(boxes, first + lid % LOOK);
            wait();
            let open = heads.open >> lid % LOOK & 1 != 0;
            if lid == 0 {
                set_here(&mut heads.wait, first);
            }
            wait();
            if lid < some && open {
                down(by, own, boxes, near, heads);
            }
            if lid < some && !open {
                let own = which(by, own).1;
                if at(nodes, own).middle.w > 0.0 {
                    let to = add_here(&mut heads.far, 1);
                    lay(far, to, own);
                }
            }
            if lid == 0 {
                set_here(&mut heads.open, 0);
            }
            wait();
        }
        // What is far enough counts as one.
        let some = heads.far;
        let mut k = 0;
        while k < some {
            let mut q = Vec4::ZERO;
            if k + lid < some {
                let own = of(far, k + lid);
                q = at(nodes, own).middle;
                if FINE {
                    let lie = at(lies, own);
                    lay(tile_s, lid, lie.same);
                    lay(tile_c, lid, lie.cross);
                }
            }
            lay(tile, lid, q);
            wait();
            if alive {
                let mut j = 0;
                while j < 64 {
                    let q = of(tile, j);
                    if q.w > 0.0 {
                        let d = q.truncate() - x;
                        let one = 1.0 / d.dot(d).sqrt();
                        if FINE {
                            // How its weight lies around its middle counts too (the
                            // quadrupole).
                            let (same, cross) =
                                (of(tile_s, j).truncate(), of(tile_c, j).truncate());
                            let lie = vec3(
                                same.x * d.x + cross.z * d.y + cross.y * d.z,
                                cross.z * d.x + same.y * d.y + cross.x * d.z,
                                cross.y * d.x + cross.x * d.y + same.z * d.z,
                            );
                            let two = one * one;
                            let all = same.x + same.y + same.z;
                            let own = q.w + two * (7.5 * two * d.dot(lie) - 1.5 * all);
                            sum += (d * own - lie * (3.0 * two)) * (two * one);
                        } else {
                            sum += d * (q.w * one * one * one);
                        }
                    }
                    j += 1;
                }
            }
            wait();
            k += BUNCH;
        }
        let leaves = heads.near;
        let mut k = 0;
        while k < leaves {
            let which = k + lid / LEAF;
            let mut q = vec4(0.0, 0.0, 0.0, -1.0);
            if which < leaves {
                let j = of(near, which) * LEAF + lid % LEAF;
                if j < by.count.x {
                    let number = at(state, j).z;
                    if number < by.flags.z {
                        q = at(place, j);
                        q.w = q.w.min(softest);
                        // The last bits of its reach say whether it is iron or ice.
                        let iron = (number as f32) < by.rock.y;
                        let ice = (number as f32) >= by.ice.x;
                        q.w = f32::from_bits(q.w.to_bits() & !3 | (ice as u32) << 1 | iron as u32);
                    }
                }
            }
            lay(tile, lid, q);
            wait();
            if alive {
                let mut j = 0;
                while j < 64 {
                    let q = of(tile, j);
                    if q.w > 0.0 {
                        let d = q.truncate() - x;
                        let r = d.dot(d).sqrt();
                        let its = 1.0 / q.w;
                        let (near, its_near) = if WIDE {
                            (softened_wendland(r * own_h), softened_wendland(r * its))
                        } else {
                            (softened(r * own_h), softened(r * its))
                        };
                        let one = near * own_h * own_h * own_h + its_near * its * its * its;
                        let made = q.w.to_bits() & 3;
                        let own = if made == 0 {
                            half
                        } else if made == 1 {
                            half * by.rock.z
                        } else {
                            half * by.ice.y
                        };
                        sum += d * (own * one);
                    }
                    j += 1;
                }
            }
            wait();
            k += FOUR;
        }
        if lid == 0 {
            set_here(&mut heads.near, 0);
            set_here(&mut heads.far, 0);
        }
        wait();
    }
    full(lid, heads, clock);
    // Also for those that nothing attracts: another piece's pull may still lie there.
    if living {
        let mut own = sum * (by.gas.x * by.hole.z);
        if by.near.w > 0.0 {
            own += tide(x, by.near.truncate(), by.near_size.x) * by.near.w;
        }
        put(weight, i, own.extend(0.0));
    }
}

/// As `dense_as`.
macro_rules! pull_as {
    ($name:ident, $wide:literal, $fine:literal) => {
        #[spirv(compute(threads(64)))]
        pub fn $name(
            #[spirv(workgroup_id)] group: UVec3,
            #[spirv(local_invocation_index)] lid: u32,
            #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
            #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &[Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] nodes: &[Node],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] state: &[State],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] clock: &mut [u32],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 10)] list: &[u32],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 12)] weight: &mut [Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 15)] lies: &[Lie],
            #[spirv(workgroup)] boxes: &mut [u32; WAIT],
            #[spirv(workgroup)] near: &mut [u32; NEAR],
            #[spirv(workgroup)] far: &mut [u32; FAR],
            #[spirv(workgroup)] heads: &mut Heads,
            #[spirv(workgroup)] tile: &mut [Vec4; 64],
            #[spirv(workgroup)] tile_s: &mut [Vec4; 64],
            #[spirv(workgroup)] tile_c: &mut [Vec4; 64],
        ) {
            pull_in::<$wide, $fine>(
                group, lid, by, place, nodes, state, clock, list, weight, lies, boxes, near, far,
                heads, tile, tile_s, tile_c,
            );
        }
    };
}
pull_as!(pull_cs, false, false);
pull_as!(pull_wide_cs, true, false);
pull_as!(pull_fine_cs, false, true);
pull_as!(pull_fine_wide_cs, true, true);

/// Says so if more boxes waited than there is room for: then some were lost.
fn full(lid: u32, heads: &Heads, clock: &mut [u32]) {
    if lid == 0 && heads.lost > 0 {
        add(&mut clock[FULL], 1);
    }
}

/// What `push_in` leaves to do for a solid piece: for how long its shear stress grows, how
/// fast, and whether its step ends at all.
struct Rest {
    kick: f32,
    a: Vec4,
    b: Vec4,
    /// What makes up for others lying unevenly around it.
    same: Vec3,
    cross: Vec3,
    /// How the speed changes along x, y and z.
    grad: Mat3,
    ends: bool,
}

/// Pressure, shocks and the pull of `pull_cs`. Ends the steps that end now and begins
/// the next ones.
///
/// If `SOLID`, also shear stress (`solid.rs`): `taut` is that of all pieces, `stiff` how
/// stiff iron, rock and ice are, and `tile_v` has room for it behind the speeds. Else `taut`
/// is not read.
#[allow(clippy::too_many_arguments)]
#[inline]
fn push_in<
    const BOX: bool,
    const WIDE: bool,
    const SOLID: bool,
    const LATE: bool,
    const N: usize,
>(
    group: UVec3,
    lid: u32,
    by: &By,
    place: &[Vec4],
    nodes: &[Node],
    speed: &mut [Vec4],
    push: &mut [Vec4],
    dense: &[Vec4],
    guess: &[Vec4],
    state: &mut [State],
    clock: &mut [u32],
    list: &[u32],
    woken: &mut [u32],
    weight: &[Vec4],
    lean: &mut [Vec4],
    boxes: &mut [u32; WAIT],
    near: &mut [u32; NEAR],
    heads: &mut Heads,
    seekers: &mut Seekers,
    marks: &mut [u32; 4],
    tile: &mut [Vec4; 64],
    tile_v: &mut [Vec4; N],
    tile_d: &mut [Vec4; 64],
    tile_i: &mut [u32; 64],
    taut: &[Vec4],
    stiffs: Vec3,
    slope: Vec4,
    // How the pull changes, if it is not worked out at each step (`is_old`).
    trend: &[Vec4],
) -> Rest {
    let i = at(list, group.x + clock[FROM_PUSH]) * BUNCH + lid;
    let mut p = vec4(0.0, 0.0, 0.0, -1.0);
    let mut s = UVec4::ZERO;
    if i < by.count.x {
        p = at(place, i);
        s = at(state, i);
    }
    let ends = p.w > 0.0 && s.y & ENDS != 0;
    s.y &= ENDS - 1;
    let (mut v, mut d) = (Vec4::ZERO, vec4(1.0, 1.0, 0.0, 0.0));
    let mut reach = -1.0;
    if ends {
        v = at(guess, i);
        d = at(dense, i);
        reach = 2.0 * p.w;
    }
    let x = p.truncate();
    let gamma = by.gas.y;
    let (mass, alpha, beta, conduct) = (by.gas.x, by.gas.w, by.more.x, by.more.y);
    let own_h = 1.0 / p.w.max(1e-20);
    let own_h4 = own_h * own_h * own_h * own_h;
    let own_d = d.y / d.x;
    let is_rock = by.rock.x > 0.5;
    // Its mass over that of a piece of rock, and how strong its friction is.
    let (mut sound, mut drags) = ((gamma * d.z).sqrt(), 2.0 * (d.w - d.w.floor()));
    let mut own_bin = d.w.floor();
    let heavy = weighs(by, s.z);
    if is_rock {
        let m = Mark::open(d.w);
        sound = m.sound;
        drags = heavy * m.friction;
        own_bin = m.bin as f32;
    }
    // What rises and fades is the friction for sound. That for speed stays, so that no
    // pieces fly through each other. Balsara's factor weakens both.
    let fades = by.fade.x > 0.5;
    let mut stiff = drags;
    if fades {
        stiff = heavy;
    }
    // How much closer all come, and how they turn around it.
    let (mut squeeze, mut turn) = (0.0, Vec3::ZERO);
    let mut a = Vec3::ZERO;
    // Which way the gas gets denser, for the picture.
    let mut denser = Vec3::ZERO;
    let mut heat = 0.0;
    let mut fast = sound;
    let mut finest = 0.0f32;
    // The own shear stress over the density, how the speed changes along x, y and z, how
    // evenly the others lie around, and the work of the shear.
    let mut own_s = Mat3::ZERO;
    let mut own_g = Mat3::ZERO;
    let mut along_x = Mat3::ZERO;
    let (mut same, mut cross) = (Vec3::ZERO, Vec3::ZERO);
    let mut work = 0.0;
    // The pressure of all around it, itself too, and the room they take, both weighted.
    let (mut press, mut room) = (0.0, 0.0);
    if SOLID {
        // In two steps, so that the kernels without strength stay as they were.
        if ends {
            let (b, c) = (at(taut, 6 * i + 1), at(taut, 6 * i + 2));
            own_s = pulls(at(taut, 6 * i), b, c) * (1.0 / d.x);
            own_g = Mat3::from_cols(
                at(taut, 6 * i + 3).truncate(),
                at(taut, 6 * i + 4).truncate(),
                at(taut, 6 * i + 5).truncate(),
            );
            // The friction between pieces is whole; `smooth` takes away what is no noise.
            drags = heavy;
            stiff = heavy;
            let w = spread::<WIDE>(0.0).0;
            press = w * d.z;
            room = w / d.x;
        }
    }
    if !BOX {
        seek(lid, x, reach, seekers);
    }
    begin(by, lid, boxes, heads);
    while heads.wait > 0 {
        let leaves = if BOX {
            neighbours::<BOX>(by, nodes, lid, x, reach, true, boxes, near, heads);
            heads.near
        } else {
            leaves_near(by, nodes, lid, true, seekers, marks, boxes, near, heads)
        };
        let mut k = 0;
        while k < leaves {
            let which = k + lid / LEAF;
            let mut q = vec4(0.0, 0.0, 0.0, -1.0);
            if which < leaves {
                let j = of(near, which) * LEAF + lid % LEAF;
                if j < by.count.x {
                    q = at(place, j);
                    lay(tile_v, lid, at(guess, j));
                    lay(tile_d, lid, at(dense, j));
                    lay(tile_i, lid, j);
                    if SOLID {
                        let mut k = 0;
                        while k < 6 {
                            lay(tile_v, 64 * (k + 1) + lid, at(taut, 6 * j + k));
                            k += 1;
                        }
                    }
                }
            }
            lay(tile, lid, q);
            wait();
            if ends {
                let mut hits = hits::<BOX>(by, tile, x, reach, true);
                while hits.0 | hits.1 != 0 {
                    let j = next_hit(&mut hits);
                    let q = of(tile, j);
                    let mut to = x - q.truncate();
                    if BOX {
                        to = shortest(by, to);
                    }
                    let r2 = to.dot(to);
                    let far = 2.0 * p.w.max(q.w);
                    if r2 < far * far && r2 > 0.0 && q.w > 0.0 {
                        let r = r2.sqrt();
                        let u = of(tile_v, j);
                        let e = of(tile_d, j);
                        let its_h = 1.0 / q.w;
                        let f = spread::<WIDE>(r * own_h).1 * own_h4;
                        let g = spread::<WIDE>(r * its_h).1 * its_h * its_h * its_h * its_h;
                        let its_d = e.y / e.x;
                        denser += to * (f / r);
                        let to = to * (1.0 / r);
                        let along = (v.truncate() - u.truncate()).dot(to);
                        let (its_sound, its_drags, its_bin);
                        let mut its_stiff = 1.0;
                        squeeze += along * f;
                        if is_rock {
                            let m = Mark::open(e.w);
                            its_sound = m.sound;
                            its_stiff = if m.iron {
                                by.rock.z
                            } else if m.ice {
                                by.ice.y
                            } else {
                                1.0
                            };
                            if SOLID {
                                its_drags = its_stiff;
                            } else {
                                its_drags = its_stiff * m.friction;
                            }
                            its_bin = m.bin as f32;
                            turn += (v.truncate() - u.truncate()).cross(to) * f;
                        } else {
                            its_sound = (gamma * e.z).sqrt();
                            its_bin = e.w.floor();
                            its_drags = 2.0 * (e.w - its_bin);
                        }
                        if !fades {
                            its_stiff = its_drags;
                        }
                        // How fast they come closer, if they do.
                        let mut close = (-along).max(0.0);
                        if WIDE && !BOX && by.near_size.y > 0.0 {
                            // The hole alone brings neighbours together this fast, without
                            // any shock (`Law::ease`). In hot gas that is slow, and friction
                            // stays what it is. From the middle between them, so that both say
                            // the same.
                            let half = x - to * (0.5 * r);
                            let far2 = half.dot(half);
                            let tide = by.near_size.y * r / (far2 * far2.sqrt()).sqrt();
                            if beta * tide > alpha * sound.max(its_sound) {
                                close = (close - tide).max(0.0);
                            }
                        }
                        if SOLID {
                            let its_g = Mat3::from_cols(
                                of(tile_v, 256 + j).truncate(),
                                of(tile_v, 320 + j).truncate(),
                                of(tile_v, 384 + j).truncate(),
                            );
                            let far = r * own_h.max(its_h);
                            let flow = r * smooth(to.dot(own_g * to), to.dot(its_g * to), far);
                            // Never more than they do come closer, and nothing if they part:
                            // else friction could push them on, and take heat for it.
                            close = close.min((flow - along).max(0.0));
                        }
                        let own = 0.5 * (drags * alpha * sound + stiff * beta * close) * close;
                        let its = 0.5
                            * (its_drags * alpha * its_sound + its_stiff * beta * close)
                            * close;
                        a -= to * ((d.z + own) * own_d * f + (e.z + its) * its_d * g);
                        if SOLID {
                            // The work that this takes from their motion.
                            heat += own * along * own_d * f;
                        } else {
                            heat -= own * close * own_d * f;
                        }
                        if SOLID {
                            let its_s =
                                pulls(of(tile_v, 64 + j), of(tile_v, 128 + j), of(tile_v, 192 + j));
                            let apart = v.truncate() - u.truncate();
                            let (mine, its) = (own_s * to, its_s * to * (1.0 / e.x));
                            a += mine * (own_d * f) + its * (its_d * g);
                            work -= apart.dot(mine) * own_d * f;
                            let near = -own_d * f;
                            along_x.x_axis += apart * (to.x * near);
                            along_x.y_axis += apart * (to.y * near);
                            along_x.z_axis += apart * (to.z * near);
                            let w = spread::<WIDE>(r * own_h).0;
                            press += w * e.z;
                            room += w / e.x;
                            let far = r * near;
                            same += to * to * far;
                            cross += vec3(to.x * to.y, to.x * to.z, to.y * to.z) * far;
                        }
                        heat += conduct * close * (d.z - e.z) / (gamma - 1.0)
                            * 0.5
                            * (f * own_d + g * its_d);
                        fast = fast.max(sound.max(its_sound) + beta * close);
                        finest = finest.max(its_bin);
                        if own_bin > its_bin + 2.0 {
                            most(&mut woken[of(tile_i, j) as usize], own_bin as u32);
                        }
                    }
                }
            }
            wait();
            k += FOUR;
        }
        more_leaves(lid, heads);
    }
    full(lid, heads, clock);
    let mut entropy = 0.0;
    let mut needs = 0;
    let (mut rest_a, mut rest_b) = (Vec4::ZERO, Vec4::ZERO);
    let mut grad = Mat3::ZERO;
    if ends {
        let light = 1.0 / heavy;
        a *= mass * light;
        heat *= light;
        // How much of the motion is squeezing, not turning (Balsara 1995).
        let own = mass * own_d;
        let (div, curl) = ((squeeze * own).abs(), turn.length() * own);
        let mut friction = div / (div + curl + 1e-3 * sound * own_h);
        if fades {
            // Equation 45 of Price et al. 2018, taken backwards in time as they do. Friction
            // is a share of the most of it here, for which `By::gas.w` stands.
            let gone = (clock[NOW] - s.x) as f32 * unit(by);
            let rate = by.fade.z * sound * own_h;
            let rises = (squeeze * own).max(0.0);
            let next = (at(lean, i).w + gone * (rises + by.fade.y * rate)) / (1.0 + gone * rate);
            friction = next.max(by.fade.y).min(1.0);
        }
        put(lean, i, (denser * mass).extend(friction));
        if is_rock {
            // The work of the pressure, and the heat of friction.
            entropy = mass * (d.z * own_d * squeeze * light + heat);
            if SOLID {
                entropy += mass * light * work;
            }
        } else {
            // From heat to entropy.
            entropy = heat * mass * (gamma - 1.0) / d.x.powf(gamma - 1.0);
        }
        if by.flags.y > 0 {
            a = Vec3::ZERO;
            entropy = 0.0;
            heat = 0.0;
        }
        if by.hole.z > 0.0 {
            let w = at(weight, i);
            a += w.truncate();
            if LATE {
                let gone = (clock[NOW] - w.w.to_bits()) as f32 * unit(by);
                a += at(trend, i).truncate() * gone;
            }
        }
        if by.hole.x > 0.5 {
            a = given(x, a, by.time.w);
        }
        if SOLID {
            // A solid carries sound a fifth faster than the step is made for. That is within
            // what `By::more.z` leaves, and with it nearly all steps would be halved.
            a += slope.truncate();
            if (s.z as f32) < slope.w {
                a = Vec3::ZERO;
            }
            let m = material(by, s.z);
            let stiff = if m == 0 {
                stiffs.x
            } else if m == 1 {
                stiffs.y
            } else {
                stiffs.z
            };
            let b = at(taut, 6 * i + 1);
            (same, cross) = mended(same * mass, cross * mass);
            let g = along_x * mass * even(same, cross);
            let own = full_stress(at(taut, 6 * i), b);
            (rest_a, rest_b) = grows(&own, &g, stiff);
            rest_b.y = press / room;
            grad = g;
        }
        let mut dt = by.more.z * p.w / fast.max(1e-20);
        dt = dt.min(by.more.w * (p.w / a.length().max(1e-20)).sqrt());
        if by.flags.y > 0 {
            dt = by.time.x;
        }
        // The longest step halved so often that it is short enough, and not much
        // longer than those of its neighbours.
        let halves = (by.time.x / dt).max(1.0).log2().ceil().min(12.0);
        let bin = halves.max(finest.min(12.0) - 2.0) as u32;
        most_here(&mut heads.most, bin);
        if WIDE && !BOX && by.near_size.z > 0.5 {
            needs = bin * NEEDS;
        }
    }
    wait();
    let mut kicks = 0.0;
    if ends {
        let mut bin = heads.most;
        if WIDE && !BOX && by.near_size.z > 0.5 {
            bin = needs / NEEDS;
        }
        let now = clock[NOW];
        // A step may only begin at a multiple of its length.
        let mut k = 0;
        while k < 12 && now & ((TICKS >> bin) - 1) != 0 {
            bin += 1;
            k += 1;
        }
        let gone = (now - s.x) as f32 * unit(by);
        let kick = gone - 0.5 * planned(by, s.y) + 0.5 * planned(by, bin);
        let q = at(speed, i);
        let mut warm = (q.w + entropy * kick).max(0.0);
        if by.fade.w > 0.0 && !is_rock {
            // What it shines away since its last step.
            let cold = by.over.w / d.x.powf(gamma - 1.0);
            if warm > cold {
                warm = cold + (warm - cold) * (-gone * by.fade.w).exp();
            }
        }
        put(speed, i, (q.truncate() + a * kick).extend(warm));
        put(push, i, a.extend(entropy));
        let made = f32::from_bits(s.w) + heat * mass * kick;
        put(state, i, uvec4(now, bin | needs, s.z, made.to_bits()));
        kicks = kick;
    }
    Rest {
        kick: kicks,
        a: rest_a,
        b: rest_b,
        same,
        cross,
        grad,
        ends,
    }
}

/// As `dense_as`.
macro_rules! push_as {
    ($name:ident, $box:literal, $wide:literal) => {
        #[spirv(compute(threads(64)))]
        pub fn $name(
            #[spirv(workgroup_id)] group: UVec3,
            #[spirv(local_invocation_index)] lid: u32,
            #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
            #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &[Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] nodes: &[Node],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] speed: &mut [Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] push: &mut [Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] dense: &[Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] guess: &[Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] state: &mut [State],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] clock: &mut [u32],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 10)] list: &[u32],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 11)] woken: &mut [u32],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 12)] weight: &[Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 13)] lean: &mut [Vec4],
            #[spirv(workgroup)] boxes: &mut [u32; WAIT],
            #[spirv(workgroup)] near: &mut [u32; NEAR],
            #[spirv(workgroup)] heads: &mut Heads,
            #[spirv(workgroup)] seekers: &mut Seekers,
            #[spirv(workgroup)] marks: &mut [u32; 4],
            #[spirv(workgroup)] tile: &mut [Vec4; 64],
            #[spirv(workgroup)] tile_v: &mut [Vec4; 64],
            #[spirv(workgroup)] tile_d: &mut [Vec4; 64],
            #[spirv(workgroup)] tile_i: &mut [u32; 64],
        ) {
            push_in::<$box, $wide, false, false, 64>(
                group,
                lid,
                by,
                place,
                nodes,
                speed,
                push,
                dense,
                guess,
                state,
                clock,
                list,
                woken,
                weight,
                lean,
                boxes,
                near,
                heads,
                seekers,
                marks,
                tile,
                tile_v,
                tile_d,
                tile_i,
                // Not read.
                dense,
                Vec3::ZERO,
                Vec4::ZERO,
                dense,
            );
        }
    };
}
push_as!(push_cs, false, false);
push_as!(push_box_cs, true, false);
push_as!(push_wide_cs, false, true);
push_as!(push_wide_box_cs, true, true);

/// `push_cs` with pulls that are not worked out at each step.
#[spirv(compute(threads(64)))]
pub fn push_late_cs(
    #[spirv(workgroup_id)] group: UVec3,
    #[spirv(local_invocation_index)] lid: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] nodes: &[Node],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] speed: &mut [Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] push: &mut [Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] dense: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] guess: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] state: &mut [State],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] clock: &mut [u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 10)] list: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 11)] woken: &mut [u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 12)] weight: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 13)] lean: &mut [Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 20)] trend: &[Vec4],
    #[spirv(workgroup)] boxes: &mut [u32; WAIT],
    #[spirv(workgroup)] near: &mut [u32; NEAR],
    #[spirv(workgroup)] heads: &mut Heads,
    #[spirv(workgroup)] seekers: &mut Seekers,
    #[spirv(workgroup)] marks: &mut [u32; 4],
    #[spirv(workgroup)] tile: &mut [Vec4; 64],
    #[spirv(workgroup)] tile_v: &mut [Vec4; 64],
    #[spirv(workgroup)] tile_d: &mut [Vec4; 64],
    #[spirv(workgroup)] tile_i: &mut [u32; 64],
) {
    push_in::<false, false, false, true, 64>(
        group,
        lid,
        by,
        place,
        nodes,
        speed,
        push,
        dense,
        guess,
        state,
        clock,
        list,
        woken,
        weight,
        lean,
        boxes,
        near,
        heads,
        seekers,
        marks,
        tile,
        tile_v,
        tile_d,
        tile_i,
        // Not read.
        dense,
        Vec3::ZERO,
        Vec4::ZERO,
        trend,
    );
}

/// `push_cs` for matter with strength.
macro_rules! push_solid_as {
    ($name:ident, $box:literal) => {
        #[spirv(compute(threads(64)))]
        pub fn $name(
            #[spirv(workgroup_id)] group: UVec3,
            #[spirv(local_invocation_index)] lid: u32,
            #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
            #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &[Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] nodes: &[Node],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] speed: &mut [Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] push: &mut [Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] dense: &[Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] guess: &[Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] state: &mut [State],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] clock: &mut [u32],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 10)] list: &[u32],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 11)] woken: &mut [u32],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 12)] weight: &[Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 13)] lean: &mut [Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 16)] hold: &mut [Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 17)] rate: &mut [Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 18)] taut: &[Vec4],
            #[spirv(uniform, descriptor_set = 0, binding = 19)] grips: &Grips,
            #[spirv(workgroup)] boxes: &mut [u32; WAIT],
            #[spirv(workgroup)] near: &mut [u32; NEAR],
            #[spirv(workgroup)] heads: &mut Heads,
            #[spirv(workgroup)] seekers: &mut Seekers,
            #[spirv(workgroup)] marks: &mut [u32; 4],
            #[spirv(workgroup)] tile: &mut [Vec4; 64],
            #[spirv(workgroup)] tile_v: &mut [Vec4; 448],
            #[spirv(workgroup)] tile_d: &mut [Vec4; 64],
            #[spirv(workgroup)] tile_i: &mut [u32; 64],
        ) {
            let stiffs = vec3(grips.own[0].w, grips.own[2].w, grips.own[4].w);
            let i = at(list, group.x + clock[FROM_PUSH]) * BUNCH + lid;
            let rest = push_in::<$box, false, true, false, 448>(
                group,
                lid,
                by,
                place,
                nodes,
                speed,
                push,
                dense,
                guess,
                state,
                clock,
                list,
                woken,
                weight,
                lean,
                boxes,
                near,
                heads,
                seekers,
                marks,
                tile,
                tile_v,
                tile_d,
                tile_i,
                taut,
                stiffs,
                grips.slope,
                // Not read.
                dense,
            );
            if rest.ends {
                let holds = at(taut, 6 * i + 1).y;
                let a = at(hold, 6 * i) + rest.a * rest.kick;
                let yz = at(hold, 6 * i + 1).x + rest.b.x * rest.kick;
                let (e, c) = (rest.same, rest.cross);
                let b = vec4(yz, holds, e.x, e.y);
                let f = slips(a, b, holds);
                put(hold, 6 * i, a * f);
                put(hold, 6 * i + 1, vec4(yz * f, holds, e.x, e.y));
                put(hold, 6 * i + 2, vec4(e.z, c.x, c.y, c.z));
                put(hold, 6 * i + 3, rest.grad.x_axis.extend(0.0));
                put(hold, 6 * i + 4, rest.grad.y_axis.extend(0.0));
                put(hold, 6 * i + 5, rest.grad.z_axis.extend(0.0));
                put(rate, 2 * i, rest.a);
                put(rate, 2 * i + 1, rest.b);
            }
        }
    };
}
push_solid_as!(push_solid_cs, false);
push_solid_as!(push_solid_box_cs, true);

/// How long it is until the next piece's step ends.
#[spirv(compute(threads(64)))]
pub fn least_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(local_invocation_index)] lid: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] state: &[State],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] clock: &mut [u32],
    #[spirv(workgroup)] finest: &mut u32,
) {
    if lid == 0 {
        set_here(finest, 0);
    }
    wait();
    let i = id.x;
    if i < by.count.x && at(place, i).w > 0.0 {
        most_here(finest, halved(at(state, i)));
    }
    wait();
    if lid == 0 {
        least(&mut clock[NEXT], TICKS >> (*finest).min(12));
    }
}
