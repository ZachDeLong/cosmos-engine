//! What each piece looks like now, and into which lists it goes.

use crate::bodies::{adds, Adds, Body, ROWS, SUMS};
use crate::noise::smooth;
use crate::rock::{self, IRON, OLIVINE};
use crate::{at, cut, cuts, made, pixel, put, seen, Look, Table};
use spirv_std::arch::{atomic_i_add, workgroup_memory_barrier_with_group_sync, IndexUnchecked};
use spirv_std::glam::{vec4, UVec3, UVec4, Vec3, Vec4};
use spirv_std::memory::Scope;
#[allow(unused_imports)]
use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// What one piece looks like at the moment that is shown.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Seen {
    /// Its place, and how wide it is drawn as part of a surface.
    pub place: Vec4,
    /// Out of the matter, longer the surer that is; how much it flies by itself.
    pub out: Vec4,
    /// Thousands of kelvin; share that has boiled; crust (0 to 1; -1: it never melted); how
    /// much it lies in the plane of the cut.
    pub heat: Vec4,
    /// Its speed, and the room that it has.
    pub speed: Vec4,
    /// 1: iron, -1: ice. How much light it holds back. Its number. How long it has flown by
    /// itself.
    pub made: Vec4,
}

/// The lists, one after the other in one buffer, each with room for all pieces: what hides
/// other things, what is at a surface and small or large in the picture, and what flies by
/// itself.
pub const FRONT: u32 = 0;
pub const FINE: u32 = 1;
pub const COARSE: u32 = 2;
pub const THIN: u32 = 3;

/// What the lists are drawn with, four numbers for each: vertices, how often, the first
/// vertex, 0. The next four: the drops of `THIN`, one by one; the last: its blocks.
pub type Args = [u32; 24];

/// Pieces with a larger radius than this, in pixels, are drawn into a picture with a
/// quarter of the pixels along each side.
const SOFT: f32 = 16.0;

/// The middle of the outermost pieces lies under the surface, but they are drawn wider than
/// they are: so much of their width they are drawn farther in, for the surface to be where
/// it is.
const SINKS: f32 = 1.15;

/// Where a piece really is.
pub fn risen(look: &Look, s: &Seen) -> Vec3 {
    if look.inside.z > 0.5 {
        s.place.truncate() + s.out.truncate() * (SINKS * s.place.w * (1.0 - s.out.w))
    } else {
        s.place.truncate()
    }
}

/// How often the drops are drawn.
const DROPS: usize = 17;
const STONES: usize = 21;

pub fn into(args: &mut Args, lists: &mut [u32], all: u32, list: u32, i: u32) {
    let k = (4 * list + 1) as usize;
    // SAFETY: only atomics touch the counts while others may.
    let to = unsafe {
        atomic_i_add::<u32, { Scope::QueueFamily as u32 }, 0>(args.index_unchecked_mut(k), 1)
    };
    put(lists, list * all + to, i);
}

/// What each piece looks like, and what the 64 of a group add to the two bodies.
#[spirv(compute(threads(64)))]
#[allow(clippy::too_many_arguments)]
pub fn look_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(workgroup_id)] group: UVec3,
    #[spirv(local_invocation_index)] lid: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] guess: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] clock: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] state: &[UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] dense: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] lean: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] tables: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] all: &mut [Seen],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 9)] skins: &mut [Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 10)] lists: &mut [u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 11)] args: &mut Args,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 12)] bodies: &[Body; 2],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 13)] colours: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 14)] dye: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 15)] parts: &mut [Vec4],
    #[spirv(workgroup)] rows: &mut [Vec4; 320],
    #[spirv(workgroup)] whose: &mut [u32; 64],
) {
    let own = one_looks(
        id.x, look, place, guess, clock, state, dense, lean, tables, all, skins, lists, args,
        bodies, colours, dye,
    );
    whose[lid as usize] = own.k;
    let mut r = 0;
    while r < ROWS {
        rows[(r * 64 + lid) as usize] = own.rows[r as usize];
        r += 1;
    }
    workgroup_memory_barrier_with_group_sync();
    if lid < SUMS {
        let (k, r) = (lid / ROWS, lid % ROWS);
        let mut sum = Vec4::ZERO;
        let mut j = 0;
        while j < 64 {
            if whose[j as usize] == k {
                sum += rows[(r * 64 + j) as usize];
            }
            j += 1;
        }
        put(parts, group.x * SUMS + lid, sum);
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn one_looks(
    i: u32,
    look: &Look,
    place: &[Vec4],
    guess: &[Vec4],
    clock: &[u32],
    state: &[UVec4],
    dense: &[Vec4],
    lean: &[Vec4],
    tables: &[Vec4],
    all: &mut [Seen],
    skins: &mut [Vec4],
    lists: &mut [u32],
    args: &mut Args,
    bodies: &[Body; 2],
    colours: &[Vec4],
    dye: &[Vec4],
) -> Adds {
    let count = look.tables.w >> 1;
    if i >= count {
        return Adds::nothing();
    }
    let p = at(place, i);
    if p.w <= 0.0 {
        return Adds::nothing();
    }
    let (v, e) = (at(guess, i), at(dense, i));
    let number = at(state, i).z;
    let iron = (number as f32) < look.size.z;
    let ice = (number as f32) >= look.lumps.w;
    let (heavy, lump, from, kind) = if iron {
        (look.heavy.x, look.lumps.x, look.tables.x, 1.0)
    } else if ice {
        (look.heavy.y, look.lumps.z, look.tables.z, -1.0)
    } else {
        (1.0, look.lumps.y, look.tables.y, 0.0)
    };
    // Where it is.
    let late = look.ahead.w - clock[0] as f32 * look.eye.w;
    let mut x = p.truncate() + v.truncate() * late.max(-0.05).min(0.05);
    let mut speed = v.truncate();
    if look.aside[0].w > 0.5 {
        x += if p.x < 0.0 {
            look.aside[0].truncate()
        } else {
            look.aside[1].truncate()
        };
        speed = Vec3::ZERO;
    }
    // How hot, and how much has boiled.
    let rho = e.x * heavy;
    let (kelvin, vapour);
    if look.tables.w & 1 > 0 {
        let own = made::law::look(
            &Table { all: tables, from },
            rho * rock::DENSE,
            v.w * rock::HEAT,
        );
        kelvin = own.kelvin;
        vapour = own.vapour;
    } else {
        let m = if iron { IRON } else { OLIVINE };
        kelvin = rock::kelvin(&m, rho, v.w);
        vapour = ((v.w - m.boils) / (m.gone - m.boils)).max(0.0).min(1.0);
    }
    // How much it lies at a surface: 0 deep inside, about 1 at the edge.
    let g = at(lean, i).truncate();
    let edge = g.length() * p.w / e.x.max(1e-30);
    let room = (look.size.w / e.x.max(1e-20)).powf(1.0 / 3.0);
    let alone = if look.inside.z > 0.5 {
        // Sooner spray than a ball.
        // What is cold holds together a little longer than melt: it breaks, but into blocks.
        // (Not much longer: a dark ball before the melt looks like a hole in it.)
        let cold = smooth(2000.0, 1500.0, kelvin);
        smooth(1.10 + 0.22 * cold, 1.42 + 0.40 * cold, room / lump)
    } else {
        smooth(1.35, 1.95, room / lump)
    };

    // What time does to it, painted: melt that is out in the open gets a crust, drops cool.
    let dt = look.how.z;
    let mut skin = at(skins, number);
    let old = skin;
    let melts = if ice {
        290.0
    } else if iron {
        1700.0
    } else {
        1950.0
    };
    // Ground that a wave presses together for a moment has not melted.
    let real = if look.inside.z > 0.5 && !iron && !ice {
        crate::fell::unpressed(kelvin, rho * rock::DENSE)
    } else {
        kelvin
    };
    if real > melts && skin.x < 0.0 {
        skin.x = 0.0;
    }
    if skin.x >= 0.0 {
        if edge > 0.3 || alone > 0.5 {
            let slow = 1.0 - smooth(3000.0, 8000.0, kelvin);
            skin.x += dt * (0.012 + 0.07 * slow);
        } else {
            skin.x -= 0.4 * dt;
        }
        skin.x = skin.x.max(0.0).min(1.0);
    }
    skin.y = if alone > 0.5 {
        skin.y + dt
    } else {
        (skin.y - 4.0 * dt).max(0.0)
    };
    // Most of them never change, and they lie all over the memory.
    if skin.x != old.x || skin.y != old.y {
        put(skins, number, skin);
    }

    // Wide enough that neighbours melt into one surface.
    let own = room.max(0.75 * lump).min(1.5 * lump) * (1.38 - 0.75 * alone);
    let mut sliced = 0.0;
    let mut shows = edge > 0.1;
    if cuts(look) {
        let c = cut(look, x);
        if c > 0.0 {
            // Nobody may take it for one that is there.
            if look.inside.z > 0.5 {
                put(all, i, nothing());
            }
            return Adds::nothing();
        }
        shows = shows || c > -3.0 * p.w;
        sliced = smooth(-2.0 * p.w, -1.0 * p.w, c) * (1.0 - alone);
    }
    let sure = smooth(0.1, 0.5, edge);
    let out = g * (-sure / g.length().max(1e-20));
    let out = out.lerp(look.knife.truncate(), sliced);
    if look.inside.z > 0.5 {
        x -= out * (SINKS * own * (1.0 - alone));
    }
    let hold = (look.more.x * look.size.w * heavy / (1.885 * own * own)).min(5.0);
    let it = Seen {
        place: x.extend(own),
        out: out.extend(alone),
        heat: vec4(1e-3 * kelvin, vapour, skin.x, sliced),
        speed: speed.extend(room),
        made: vec4(kind, hold, number as f32, skin.y),
    };
    let first = if look.inside.z > 0.5 {
        at(dye, number)
    } else {
        Vec4::ZERO
    };
    let adds = adds(look, bodies, colours, &it, first);
    // The box of `haze.rs` and the maps of `fell.rs` go through all pieces, and only they do.
    // Else nobody asks for one that is in no list: most of them, deep inside.
    let mut listed = look.inside.z > 0.5;
    let s = seen(look, x);
    let one = pixel(look) * s.z;
    let rim = 3.0 * room.max(own).min(9.0 * lump);
    let inside = s.z > 0.05
        && s.x.abs() < look.right.w * s.z * 1.02 + rim
        && s.y.abs() < look.up.w * s.z * 1.02 + rim;
    if shows && alone < 0.98 {
        if alone < 0.6 {
            into(args, lists, count, FRONT, i);
            listed = true;
        }
        // What faces away from the eye is hidden.
        let away = out.dot(x - look.eye.truncate()) > 0.45 * s.z && sliced < 0.01;
        if inside && !away {
            let list = if own > SOFT * one { COARSE } else { FINE };
            into(args, lists, count, list, i);
            listed = true;
        }
    }
    if alone > 0.02 && inside {
        into(args, lists, count, THIN, i);
        listed = true;
    }
    if listed {
        put(all, i, it);
    }
    adds
}

fn nothing() -> Seen {
    Seen {
        place: Vec4::ZERO,
        out: Vec4::ZERO,
        heat: Vec4::ZERO,
        speed: Vec4::ZERO,
        made: Vec4::ZERO,
    }
}

/// How often the drops are drawn: so many for each piece that flies by itself.
#[spirv(compute(threads(1)))]
pub fn args_cs(
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 11)] args: &mut Args,
) {
    args[DROPS] = args[4 * THIN as usize + 1] * look.more.y as u32;
    args[STONES] = args[4 * THIN as usize + 1] * crate::stones::EACH;
}
