//! A small map of the larger world, made of its pieces anew for every picture: how high its
//! ground stands all around, and where hot debris lies on it and how hot that is
//! (research/notes/broken-look.md, "fourth try"). The clouds that glow over it follow this map.
//! It turns with the ground, and remembers how long each place has been in the light of hot
//! debris: seas boil and land is burnt by that ("fifth try"). The smaller world has a map of
//! its own behind it, of its height alone: it is a few dozen pieces wide, and only what they
//! say together is smooth ("sixth try").

use crate::bodies::{nearest, turned, turned_back, Body};
use crate::cells::{gives, lit_below, shines, stands_over, way, SIDE};
use crate::noise::smooth;
use crate::pieces::{risen, Seen};
use crate::{at, past_ball, put, rock, Look};
use spirv_std::arch::{atomic_i_add, IndexUnchecked};
use spirv_std::glam::{vec2, vec4, UVec3, Vec2, Vec3, Vec4};
use spirv_std::memory::Scope;
#[allow(unused_imports)]
use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// Whole numbers for 1.
const ONE: f32 = 2048.0;
/// Density of warm rock at the top of the run's Earth, kg/m^3 (`examples/shape.rs`).
const WARM: f32 = 3270.0;

/// Matter farther out than this, in radii, lights nothing any more.
const FARTHEST: f32 = 3.0;
/// Where the sums of what flies begin, four for each cell: how much, that times what it gives,
/// times how high it is, and how much of it the ground's own sums have as well. Behind them, four
/// more: how much comes down.
const ALOFT: u32 = 8 * (SIDE * SIDE) as u32;

/// Where a direction is in the square, -1 to 1.
fn flat(n: Vec3) -> Vec2 {
    let q = n * (1.0 / (n.x.abs() + n.y.abs() + n.z.abs()).max(1e-9));
    if q.z >= 0.0 {
        return vec2(q.x, q.y);
    }
    let sign = |x: f32| if x < 0.0 { -1.0 } else { 1.0 };
    vec2((1.0 - q.y.abs()) * sign(q.x), (1.0 - q.x.abs()) * sign(q.y))
}

/// The cell that a direction is in.
fn place(d: Vec3) -> i32 {
    let q = (flat(d) * 0.5 + Vec2::splat(0.5)) * SIDE as f32;
    let (i, j) = (
        (q.x as i32).max(0).min(SIDE - 1),
        (q.y as i32).max(0).min(SIDE - 1),
    );
    j * SIDE + i
}

fn add(sums: &mut [u32], i: u32, x: f32) {
    // SAFETY: only atomics touch the cells while others may; `i` is below their number.
    unsafe {
        atomic_i_add::<u32, { Scope::QueueFamily as u32 }, 0>(
            sums.index_unchecked_mut(i as usize),
            (x * ONE + 0.5) as u32,
        );
    }
}

/// How hot a piece of ground is once nothing presses on it, in thousands of kelvin. A wave that
/// goes through presses the ground together and heats it, and lets go of it again. Real ground at
/// the very top is not under that pressure: it stays as it was.
pub fn let_go(look: &Look, one: &Seen) -> f32 {
    if one.made.x != 0.0 {
        return one.heat.x;
    }
    let dense = look.size.w / one.speed.w.max(1e-9).powi(3) * rock::DENSE;
    unpressed(one.heat.x, dense)
}

/// The same from its density, in kg/m^3.
pub fn unpressed(kelvin: f32, dense: f32) -> f32 {
    kelvin / (dense / WARM).max(1.0).min(1.5).powf(1.3)
}

/// Every piece at the top of the larger world adds its height, and if it is hot, its heat.
#[spirv(compute(threads(64)))]
pub fn fell_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] all: &[Seen],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] bodies: &[Body; 2],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] sums: &mut [u32],
) {
    if id.x >= look.tables.w >> 1 {
        return;
    }
    let one = at(all, id.x);
    let small = bodies[1].place;
    if one.place.w > 0.0 && small.w > 0.0 {
        let x = risen(look, &one);
        let (k, far) = nearest(bodies, x);
        let top =
            smooth(0.5, 0.9, one.out.truncate().length()) * (1.0 - smooth(0.1, 0.5, one.out.w));
        if k == 1 && far > 0.5 && far < 1.7 && top > 0.0 {
            let d = turned_back(&bodies[1], x - small.truncate());
            let to = 4 * (SIDE * SIDE + place(d)) as u32;
            add(sums, to, top);
            add(sums, to + 1, top * far);
        }
        if k == 1 && far < 1.25 {
            // It is not ground of the larger one, however near it is.
            return;
        }
    }
    let b = bodies[0].place;
    if one.place.w <= 0.0 || b.w <= 0.0 {
        return;
    }
    let d = one.place.truncate() - b.truncate();
    let far = d.length() / b.w;
    if far < 0.80 || far > FARTHEST {
        return;
    }
    let up = d * (1.0 / d.length());
    let d = turned_back(&bodies[0], d);
    let to = 4 * place(d) as u32;
    let alone = one.out.w;
    // What flies over the ground lights it from there, and the smaller world from the side.
    let high = smooth(1.02, 1.06, far);
    let kelvin = let_go(look, &one);
    let hot = smooth(1.95, 2.6, kelvin).max(smooth(0.02, 0.2, one.heat.y));
    if high * hot > 0.0 && look.home[2].w > 0.0 {
        // Drops and vapour fill the room that the piece has, as thick and as hot as they are seen
        // (`fill_cs` in haze.rs).
        let kelvin = 1e-3 * crate::thin::cooled(&one);
        let lump = one.place.w;
        let room = one.speed.w.min(crate::thin::WIDEST * lump);
        let deep = look.cells.w * 4.0 * (lump / room) * (lump / room);
        let lost = 0.85 * smooth(3.0, crate::thin::WIDEST, one.speed.w / lump);
        let deep = deep.max(1.0 - alone) * (1.0 - lost);
        let wide = room / b.w;
        let much = high
            * hot
            * 0.385
            * wide
            * wide
            * (1.0 - (-deep).exp())
            * (0.25 * (SIDE * SIDE) as f32);
        let to = to + ALOFT;
        add(sums, to, much);
        add(sums, to + 1, much * gives(kelvin.min(8.0)));
        add(sums, to + 2, much * far);
    }
    // What comes down again strikes the ground: how much of a cell's face, by how fast.
    let falls = -one.speed.truncate().dot(up);
    if alone > 0.3 && far < 1.10 && falls > 0.12 && look.home[2].w > 0.0 {
        let wide = one.speed.w.min(3.0 * look.lumps.y) / b.w;
        let hard = (falls * falls * 0.8).min(1.0);
        add(
            sums,
            to + ALOFT + 4 * (SIDE * SIDE) as u32,
            alone * hard * 0.385 * wide * wide * (0.25 * (SIDE * SIDE) as f32),
        );
    }
    if far > 1.30 {
        return;
    }
    let top = smooth(0.5, 0.9, one.out.truncate().length()) * (1.0 - smooth(0.1, 0.5, alone));
    if top > 0.0 {
        add(sums, to, top);
        add(sums, to + 1, top * far);
    }
    // Below the top it is hot at all times.
    let above = top.max(alone).max(smooth(0.96, 0.99, far));
    let hot = hot * above;
    if hot > 0.0 {
        let lump = one.place.w / b.w;
        // Of a cell's face.
        let much = hot * lump * lump * (0.25 * (SIDE * SIDE) as f32);
        // So much of it was counted as flying.
        add(sums, to + ALOFT + 3, much * high);
        add(sums, to + 2, much);
        add(sums, to + 3, much * kelvin.min(8.0));
    }
}

/// What glows in a cell, over what a face of it full of rock at 2,300 K gives: what lies on the
/// ground, and what flies over it; how high that is; and how much of the ground is covered.
fn fire(sums: &[u32], k: u32) -> Vec4 {
    let own = |i: u32| at(sums, i) as f32 * (1.0 / ONE);
    let (all, both) = (own(4 * k + 2), own(4 * k + ALOFT + 3));
    let aloft = own(4 * k + ALOFT);
    let one = 1.0 / aloft.max(1e-6);
    let lies = (all - both).max(0.0).min(1.0);
    let hot = if all > 0.0 {
        gives(own(4 * k + 3) / all)
    } else {
        0.0
    };
    vec4(
        lies * hot,
        // Clouds one behind the other hide each other.
        (1.0 - (-aloft).exp()) * own(4 * k + ALOFT + 1) * one,
        own(4 * k + ALOFT + 2) * one,
        lies,
    )
}

/// The face of a cell, over that of a ball of radius 1.
const FACE: f32 = 4.0 / (SIDE * SIDE) as f32;

/// How much of the sky over a place glows, for the smaller world: every cell of the larger one
/// that is hot shines there, as a small round plate does, and what flies over it as a ball. `x`
/// and `n` are the place and its way out as the larger one has them, in its radii.
fn from_below(map: &[Vec4], turn: i32, x: Vec3, n: Vec3) -> f32 {
    let mut sum = 0.0;
    // Nothing on the ground stands over the horizon.
    let deep = x.dot(n) > 1.1;
    let mut k = 0;
    while k < SIDE * SIDE {
        let (i, j) = (k % SIDE, k / SIDE);
        let own = at(map, FIRE + k as u32);
        if own.y > 0.003 {
            let to = way(i, j) * own.z;
            sum += stands_over(to, own.y * FACE, SOFT, x, n, Vec3::ZERO, 0.0);
        }
        // Every second one, as on a chessboard: which ones changes from place to place.
        if !deep && (i + j + turn) & 1 == 0 {
            // Ground beside the melt gives off again what it gets (as of the last picture).
            let gets = at(map, SKY + k as u32).w;
            if own.w.max(gets) > 0.01 {
                let much = own.x + (1.0 - own.w) * gets;
                sum += much * shines(i, j, at(map, k as u32).x, x, n);
            }
        }
        k += 1;
    }
    sum
}

/// The way of `d`, and 1.
fn towards(d: Vec3) -> Vec4 {
    (d * (1.0 / d.length().max(1e-5))).extend(1.0)
}

/// What the day on the larger world throws up at the smaller one: `sun` and `other` as the
/// larger one has them. The ground in its shadow gives nothing.
fn day_below(sun: Vec3, other: Vec4, x: Vec3, n: Vec3) -> f32 {
    if x.dot(n) > 1.1 {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut k = 0;
    while k < SIDE * SIDE / 9 {
        let (i, j) = (3 * (k % (SIDE / 3)) + 1, 3 * (k / (SIDE / 3)) + 1);
        let there = way(i, j);
        let up = there.dot(sun);
        if up > 0.0 {
            sum += lit_below(i, j, 0.30 * up * past_ball(there, sun, other), x, n);
        }
        k += 1;
    }
    sum
}

/// What flies lights nothing as if it were nearer than this: it is as wide.
const SOFT: f32 = 0.045;
/// So high over ground that has melted stands the vapour that one sees.
const VAPOUR: f32 = 0.012;

/// What glows in each cell, once for all that look at it.
#[spirv(compute(threads(64)))]
pub fn fire_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] sums: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] to: &mut [Vec4],
) {
    if id.x < (SIDE * SIDE) as u32 {
        put(to, FIRE + id.x, fire(sums, id.x));
    }
}

/// The same without the noise of single pieces: height over the mean of all, in radii; how
/// much of the ground hot debris covers; how hot that is, in thousands of kelvin; and for how
/// many hours the place has had all its sky full of it.
#[spirv(compute(threads(8, 8)))]
pub fn blur_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] sums: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] to: &mut [Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] bodies: &[Body; 2],
) {
    let (i, j) = (id.x as i32, id.y as i32);
    if i >= SIDE || j >= SIDE {
        return;
    }
    let n = way(i, j);
    if id.z > 0 {
        if look.home[2].w > 0.005 {
            // It is no longer drawn as one body.
            return;
        }
        // The smaller world: its height.
        let (mut own, mut mean) = (Vec2::ZERO, Vec2::ZERO);
        // The mean of so wide a circle makes it rounder than it is. How much, the same mean over
        // the map of the last picture says, and so much is added again.
        let mut twice = 0.0;
        let small = (SIDE * SIDE) as u32;
        let mut k = 0;
        while k < SIDE * SIDE {
            let c = 4 * (SIDE * SIDE + k) as u32;
            let s = vec2(at(sums, c) as f32, at(sums, c + 1) as f32) * (1.0 / ONE);
            mean += s;
            let near = n.dot(way(k % SIDE, k / SIDE));
            if near > 0.7 {
                let w = (22.0 * (near - 1.0)).exp();
                own += s * w;
                twice += s.x * w * at(to, small + k as u32).y;
            }
            k += 1;
        }
        let level = mean.y / mean.x.max(1e-6);
        let once = (own.y + 0.02 * level) / (own.x + 0.02) - level;
        let to_own = small + (j * SIDE + i) as u32;
        let known = at(to, to_own).z > 0.5;
        let high = if known {
            once + (once - twice / (own.x + 0.02))
        } else {
            once
        };
        let high = high.max(-0.5).min(0.6);
        put(to, to_own, vec4(high, once, 1.0, 0.0));
        let (a, b) = (bodies[0], bodies[1]);
        let mut lit = vec2(0.0, 0.0);
        // (after 0.1 hours it is one body no longer.)
        if b.place.w > 0.0 && 24.0 * look.home[2].w < 0.10 {
            let one = 1.0 / a.place.w;
            let out = turned(&b, n);
            let x = b.place.truncate() + out * (b.place.w * (1.0 + high)) - a.place.truncate();
            let (x, out) = (turned_back(&a, x) * one, turned_back(&a, out));
            if look.home[2].w > 0.0 {
                lit.x = from_below(to, i + j, x, out);
            }
            let other = turned_back(&a, b.place.truncate() - a.place.truncate()) * one;
            let sun = turned_back(&a, look.sun.truncate());
            lit.y = day_below(sun, other.extend(b.place.w * one), x, out);
        }
        let i = LIT + (j * SIDE + i) as u32;
        let lit = at(to, i).lerp(vec4(lit.x, lit.y, 0.0, 0.0), follows(look));
        put(to, i, lit);
        return;
    }
    let (mut own, mut mean) = (Vec4::ZERO, Vec2::ZERO);
    let mut all = 0.0;
    // How much of it glows, and from which side that comes.
    let mut glows = Vec4::ZERO;
    // The smaller world stands in the light, while it is whole.
    let small = bodies[1].place - bodies[0].place;
    let one = 1.0 / bodies[0].place.w.max(1e-6);
    let other = turned_back(&bodies[0], small.truncate()) * one;
    let size = if 24.0 * look.home[2].w < 0.10 {
        bodies[1].place.w * one
    } else {
        0.0
    };
    let mut k = 0;
    while k < SIDE * SIDE {
        let c = 4 * k as u32;
        let s = vec4(
            at(sums, c) as f32,
            at(sums, c + 1) as f32,
            at(sums, c + 2) as f32,
            at(sums, c + 3) as f32,
        ) * (1.0 / ONE);
        mean += vec2(s.x, s.y);
        let there = way(k % SIDE, k / SIDE);
        let near = n.dot(there);
        // Five hot pieces over each other hide no more ground than one.
        let much = s.z.min(1.0);
        let heat = s.w / s.z.max(1e-6);
        // What stands over the horizon there, with nothing between.
        if look.home[2].w > 0.0 {
            let burns = at(to, FIRE + k as u32);
            if burns.y > 0.003 {
                let from = there * burns.z;
                let share = stands_over(from, burns.y * FACE, SOFT, n, n, other, size);
                glows += towards(from - n) * share;
            }
            if burns.x > 0.003 {
                // Over what has melted stands vapour that is as hot.
                let from = there * (1.0 + VAPOUR);
                let much = burns.x * FACE;
                glows += towards(from - n) * stands_over(from, much, 0.5 * SOFT, n, n, other, size);
            }
        }
        if near > 0.94 {
            let w = (150.0 * (near - 1.0)).exp();
            own += vec4(s.x, s.y, much, much * heat) * w;
            all += w;
        }
        k += 1;
    }
    let level = mean.y / mean.x.max(1e-6);
    // Where nothing is at the top, it stands as the rest does.
    let high = (own.y + 0.05 * level) / (own.x + 0.05) - level;
    let i = (j * SIDE + i) as u32;
    // Hours in a unit of time.
    let passed = 0.224 * look.how.z;
    let full = glows * (1.0 / glows.w.max(1.0));
    let had = if look.home[2].w > 0.0 {
        at(to, i).w + passed * full.w
    } else {
        0.0
    };
    put(
        to,
        i,
        vec4(
            high.max(-0.15).min(0.15),
            own.z / all.max(1e-6),
            own.w / own.z.max(1e-6),
            had,
        ),
    );
    let i = SKY + i;
    let glows = at(to, i).lerp(full, follows(look));
    put(to, i, glows);
    // What comes down here, which glows on for some minutes.
    let i = i + (DONE - SKY);
    let was = if look.home[2].w > 0.0 {
        at(to, i)
    } else {
        Vec4::ZERO
    };
    let falls = at(sums, 4 * (i - DONE) + ALOFT + 4 * (SIDE * SIDE) as u32) as f32 * (1.0 / ONE);
    let falls = (was.x * (-passed / 0.12).exp()).max(falls.min(1.0));
    put(to, i, vec4(falls, 0.0, 0.0, 0.0));
}

/// How far the light on the ground gets in one picture towards what the pieces give now. The
/// heat of the pieces comes in the steps of the run, some of them longer than a picture; with
/// eleven seconds to catch up nothing flickers.
fn follows(look: &Look) -> f32 {
    if look.home[2].w <= 0.0 {
        return 1.0;
    }
    let passed = 0.224 * look.how.z;
    // (While time stands still it comes to rest as well.)
    (1.0 - (-passed / 0.003).exp()).max(0.12)
}

/// Where the maps of light begin: of the larger world, and of the smaller one.
const SKY: u32 = 2 * (SIDE * SIDE) as u32;
const LIT: u32 = 3 * (SIDE * SIDE) as u32;
/// And what has been done to the ground.
const DONE: u32 = 4 * (SIDE * SIDE) as u32;
/// And what glows in each cell (`fire`).
const FIRE: u32 = 5 * (SIDE * SIDE) as u32;

/// The number of a cell. Over an edge of the square it goes on along the same edge, from its
/// other end.
fn cell(i: i32, j: i32) -> u32 {
    let (mut i, mut j) = (i, j);
    if i < 0 || i >= SIDE {
        i = i.max(0).min(SIDE - 1);
        j = SIDE - 1 - j;
    }
    if j < 0 || j >= SIDE {
        j = j.max(0).min(SIDE - 1);
        i = SIDE - 1 - i;
    }
    (j * SIDE + i) as u32
}

/// What the map says about a direction.
pub fn told(map: &[Vec4], n: Vec3) -> Vec4 {
    read(map, 0, n)
}

/// How high the smaller world stands there, over its mean and in its radii.
pub fn told_small(map: &[Vec4], n: Vec3) -> f32 {
    read(map, (SIDE * SIDE) as u32, n).x
}

/// How much of the sky over a place of the larger world glows (w; 1: all of it, at 2,300 K), and
/// the way that comes from, turned as the map is and as long as w if it all came from one side.
pub fn sky_over(map: &[Vec4], n: Vec3) -> Vec4 {
    read(map, SKY, n)
}

/// The same without corners, and for how many hours the place has had all its sky full of it.
pub fn sky_and_dose(map: &[Vec4], n: Vec3) -> (Vec4, f32) {
    read_steep(map, n)
}

/// The same for the smaller world while it is one body, without the way (x); and how much of the
/// Sun's light it gets from the day below (y).
pub fn sky_over_small(map: &[Vec4], n: Vec3) -> Vec2 {
    read(map, LIT, n).truncate().truncate()
}

/// How much comes down at a place of the larger world now, or did a moment ago.
pub fn comes_down(map: &[Vec4], n: Vec3) -> f32 {
    read(map, DONE, n).x
}

fn read(map: &[Vec4], from: u32, n: Vec3) -> Vec4 {
    let q = (flat(n) * 0.5 + Vec2::splat(0.5)) * SIDE as f32 - Vec2::splat(0.5);
    let f = q.floor();
    let t = q - f;
    let (i, j) = (f.x as i32, f.y as i32);
    let a = at(map, from + cell(i, j)).lerp(at(map, from + cell(i + 1, j)), t.x);
    let b = at(map, from + cell(i, j + 1)).lerp(at(map, from + cell(i + 1, j + 1)), t.x);
    a.lerp(b, t.y)
}

/// Whether a cell has got any light, or ever had some.
fn got(map: &[Vec4], i: i32, j: i32) -> f32 {
    let c = cell(i, j);
    (at(map, c).w * 100.0).max(at(map, SKY + c).w)
}

/// The light over a place, and for how many hours it has been there, in full: read so that one
/// sees nothing of the cells. Light falls to a thirtieth from one cell to the next at the
/// horizon; on a straight line between them its edge would have corners and teeth. So it is a
/// mean over three by three of them by how far away they are on the ball, of the logarithm.
fn read_steep(map: &[Vec4], n: Vec3) -> (Vec4, f32) {
    const LEAST: f32 = 1e-6;
    let q = (flat(n) * 0.5 + Vec2::splat(0.5)) * SIDE as f32;
    let (i, j) = (q.x.floor() as i32, q.y.floor() as i32);
    // Most of the world has got nothing yet. (By all nine: by its own cell alone the light would
    // end along that cell's sides. Not as a loop: with one here the shader came out wrong, and
    // no light got to the ground.)
    let most = (got(map, i - 1, j - 1).max(got(map, i, j - 1)))
        .max(got(map, i + 1, j - 1))
        .max(got(map, i - 1, j))
        .max(got(map, i, j))
        .max(got(map, i + 1, j))
        .max(got(map, i - 1, j + 1))
        .max(got(map, i, j + 1))
        .max(got(map, i + 1, j + 1));
    if most < 1e-6 {
        return (Vec4::ZERO, 0.0);
    }
    // How wide a cell is here.
    let wide = (2.0 / SIDE as f32) * (n.x.abs() + n.y.abs() + n.z.abs()).powf(1.5);
    // Nothing is left of a cell where the next nine begin without it.
    let ends = 1.0 / (2.25 * wide * wide);
    let (mut from, mut logs, mut all) = (Vec3::ZERO, Vec2::ZERO, 0.0);
    let mut k = 0;
    while k < 9 {
        let c = cell(i + k % 3 - 1, j + k / 3 - 1);
        let d = way(c as i32 % SIDE, c as i32 / SIDE) - n;
        let w = (1.0 - ends * d.length_squared()).max(0.0);
        let w = w * w * w;
        let sky = at(map, SKY + c);
        from += sky.truncate() * w;
        logs += vec2((sky.w + LEAST).ln(), (at(map, c).w + LEAST).ln()) * w;
        all += w;
        k += 1;
    }
    let one = 1.0 / all.max(1e-6);
    let own = |x: f32| ((x * one).exp() - LEAST).max(0.0);
    ((from * one).extend(own(logs.x)), own(logs.y))
}
