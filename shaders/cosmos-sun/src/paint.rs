//! What is painted beforehand: noise, the map of what a hydrogen filter shows,
//! and grains.

use crate::shape::{askew, hash, noise, step, thread, PERIOD, VOLUME};
use crate::{four, unit_or, within, Spot, Volume};
use spirv_std::glam::{vec2, vec3, vec4, Vec2, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::Sampler;

/// What is painted now, std140, 64 bytes. Mirrored on the host.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Paint {
    /// Face of the map, slice of the volume, texels along a side, how many
    /// spots.
    pub which: Vec4,
    /// The two moments in minutes.
    pub when: Vec4,
    /// Radius, scale, how much ground is still bright where a group of spots was, 0 to 1.
    pub star: Vec4,
    /// Where in the noise this star's dark threads are.
    pub shift: Vec4,
}

/// How values are packed into a texel.
pub const LEAST: f32 = -2.4;
pub const RANGE: f32 = 6.0;
pub const GRAIN_LEAST: f32 = -2.6;
pub const GRAIN_RANGE: f32 = 5.2;

/// Units along the square of grains.
pub const GRAINS: i32 = 32;

/// Four kinds of noise, and the first kind with its slope.
#[spirv(fragment)]
pub fn noise_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] paint: &Paint,
    four: &mut Vec4,
    slope: &mut Vec4,
) {
    let to = PERIOD as f32 / VOLUME as f32;
    let p = vec3(at.x, at.y, paint.which.y + 0.5) * to;
    let first = noise(p, 0);
    *four = vec4(first, noise(p, 1), noise(p, 2), noise(p, 3));
    let e = 0.06;
    let d = |v: Vec3| (noise(p + v * e, 0) - noise(p - v * e, 0)) / (2.0 * e);
    // Turned back, as places are turned before they are looked up.
    let g = vec3(d(Vec3::X), d(Vec3::Y), d(Vec3::Z));
    let (x, y, z) = (askew(Vec3::X), askew(Vec3::Y), askew(Vec3::Z));
    *slope = vec4(g.dot(x), g.dot(y), g.dot(z), first);
}

/// Where a texel of the cube map looks.
fn face_dir(face: i32, u: f32, v: f32) -> Vec3 {
    let q = core::f32::consts::PI / 4.0;
    let (a, b) = ((u * q).tan(), (v * q).tan());
    let d = if face == 0 {
        vec3(1.0, -b, -a)
    } else if face == 1 {
        vec3(-1.0, -b, a)
    } else if face == 2 {
        vec3(a, 1.0, b)
    } else if face == 3 {
        vec3(a, -1.0, -b)
    } else if face == 4 {
        vec3(a, -b, 1.0)
    } else {
        vec3(-a, -b, -1.0)
    };
    d.normalize()
}

/// The spots whose field reaches a place, so that the others are only looked at
/// once.
struct Near {
    many: usize,
    which: [u32; MOST],
}

const MOST: usize = 16;
/// The field of a spot ends at the square root of this many of its radii.
const FAR: f32 = 240.0;

fn near_spots(p: Vec3, paint: &Paint, spots: &[Spot]) -> Near {
    let mut near = Near {
        many: 0,
        which: [0; MOST],
    };
    let all = paint.which.w as u32;
    let mut i = 0;
    while i < all && i < crate::SPOTS as u32 {
        let s = spots[i as usize];
        let d = p - s.at.truncate();
        // A fibril leads away from the place, but not as far as this.
        let reach = 15.5 * s.at.w + 16.0 * paint.star.y;
        if d.dot(d) < reach * reach && near.many < MOST {
            near.which[near.many] = i;
            near.many += 1;
        }
        i += 1;
    }
    near
}

/// The way the field points along the surface, and how strong it is: spots are
/// charges a little below, and between them is the net of the quiet star.
fn field(
    p: Vec3,
    n: Vec3,
    near: &Near,
    paint: &Paint,
    spots: &[Spot],
    slopes: &Volume,
    wrap: &Sampler,
) -> (Vec3, f32) {
    let mut strong = 0.0;
    let mut slope = Vec3::ZERO;
    let mut i = 0;
    while i < near.many && i < MOST as _ {
        let s = spots[near.which[i] as usize];
        i += 1;
        let u2 = s.at.w * s.at.w;
        let d = p - s.at.truncate();
        let r2 = d.dot(d) + 1.7 * u2;
        // Nothing is left of it where it is left out.
        let end = (1.0 - r2 / (FAR * u2)).max(0.0);
        slope -= d * (s.rest.y * 9.0 * u2 * end / (r2 * r2.sqrt()));
        strong += 11.0 * u2 * end / r2;
    }
    let w = 21.0 * paint.star.y;
    let q = p * (1.0 / w);
    let a = four(slopes, wrap, q).truncate();
    let b = four(slopes, wrap, q * 1.9 + vec3(5.0, 1.0, 8.0)).truncate();
    slope += (a + b * 0.95) * (26.0 / w);
    (slope - n * slope.dot(n), strong)
}

/// A pattern that changes for ever without drifting: two that have nothing to
/// do with each other take turns, and each is new when it is not seen. For one
/// of them: where to look for it, and how old it is at both moments.
#[derive(Copy, Clone)]
struct Turn {
    at: Vec3,
    old: Vec2,
}

/// `when` counts lives. `k` is 0 or 1.
fn turn(when: Vec2, k: i32) -> Turn {
    let when = when + Vec2::splat(0.5 * k as f32);
    let round = (0.5 * (when.x + when.y)).floor();
    let i = round as i32;
    Turn {
        at: vec3(hash(i, k, 11), hash(i, k, 12), hash(i, k, 13)) * 32.0,
        old: when - Vec2::splat(round),
    }
}

/// How much of it is seen at both.
fn seen(t: &Turn) -> Vec2 {
    let one = |old: f32| (core::f32::consts::PI * within(old)).sin();
    vec2(one(t.old.x), one(t.old.y))
}

/// Steps along a fibril, each way.
const REACH: i32 = 10;
/// How long one is, over how wide a fibril is: shorter than the noise is wide,
/// or a fibril would be a row of beads.
const STEP: f32 = 0.85;
/// Minutes that one lasts. Two patterns change over at whole and half lives,
/// and these have to fall on moments that are painted: in between, a pattern
/// would vanish at once.
const LIFE: f32 = 8.0;

/// Fibrils: noise smeared along the field, which runs along them.
struct Smear {
    sum: Vec4,
    weight: Vec4,
}

impl Smear {
    /// Take in the noise at a place `k` steps along the thread.
    fn add(&mut self, one: f32, two: f32, k: f32, old: Vec4) {
        // The window moves along the thread as the pattern ages.
        let x = (Vec4::splat(k) - (old - Vec4::splat(0.5)) * 7.0) * (1.0 / (REACH as f32 - 1.5));
        let w = (Vec4::ONE - x * x).max(Vec4::ZERO);
        let w = w * w;
        self.sum += w * vec4(one, one, two, two);
        self.weight += w * w;
    }
}

#[allow(clippy::too_many_arguments)]
fn fibrils(
    p: Vec3,
    n: Vec3,
    slope: Vec3,
    thin: f32,
    near: &Near,
    paint: &Paint,
    spots: &[Spot],
    volume: &Volume,
    slopes: &Volume,
    wrap: &Sampler,
) -> Vec2 {
    let when = vec2(paint.when.x, paint.when.y) * (1.0 / LIFE);
    let (one, two) = (turn(when, 0), turn(when, 1));
    let old = vec4(one.old.x, one.old.y, two.old.x, two.old.y);
    let to = 1.0 / thin;
    let r = paint.star.x;
    let mut smear = Smear {
        sum: Vec4::ZERO,
        weight: Vec4::splat(1e-4),
    };
    let a = four(volume, wrap, p * to + one.at).x;
    let b = four(volume, wrap, p * to + two.at).y;
    smear.add(a, b, 0.0, old);
    let ahead = unit_or(slope, vec3(n.y, -n.x, 0.0));
    let mut side = 0;
    while side < 2 {
        let sense = if side == 0 { 1.0 } else { -1.0 };
        side += 1;
        let mut q = p;
        let mut dir = ahead * sense;
        let mut k = 1;
        while k <= REACH {
            q += dir * (STEP * thin);
            q *= r / q.length();
            let a = four(volume, wrap, q * to + one.at).x;
            let b = four(volume, wrap, q * to + two.at).y;
            smear.add(a, b, sense * k as f32, old);
            // They bend: every third step asks for the field again.
            if k % 3 == 1 {
                let (now, _) = field(q, q * (1.0 / r), near, paint, spots, slopes, wrap);
                let now = unit_or(now, dir);
                dir = if now.dot(dir) < 0.0 { -now } else { now };
            }
            k += 1;
        }
    }
    let v = smear.sum
        / vec4(
            smear.weight.x.sqrt(),
            smear.weight.y.sqrt(),
            smear.weight.z.sqrt(),
            smear.weight.w.sqrt(),
        );
    let (sa, sb) = (seen(&one), seen(&two));
    vec2(v.x * sa.x + v.z * sb.x, v.y * sa.y + v.w * sb.y)
}

/// What a hydrogen filter shows, for two moments: threads along the field, the
/// bright net, bright ground around spots and dark threads. As a power of e.
#[spirv(fragment)]
pub fn map_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] paint: &Paint,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] spots: &[Spot],
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 3)] slopes: &Volume,
    #[spirv(descriptor_set = 0, binding = 4)] wrap: &Sampler,
    out: &mut Vec4,
) {
    let side = paint.which.z;
    let n = face_dir(
        paint.which.x as i32,
        2.0 * at.x / side - 1.0,
        2.0 * at.y / side - 1.0,
    );
    let (r, s) = (paint.star.x, paint.star.y);
    let p = n * r;
    let texel = 0.5 * core::f32::consts::PI * r / side;
    let look = |q: Vec3| four(volume, wrap, q);

    let near = near_spots(p, paint, spots);
    let (slope, strong) = field(p, n, &near, paint, spots, slopes, wrap);
    let thin = (1.5 * s).max(2.6 * texel);
    let threads = fibrils(p, n, slope, thin, &near, paint, spots, volume, slopes, wrap);

    // The net, 30 Mm wide: ridges, bent, and broken into clumps that flicker.
    let q = p * (1.0 / (26.0 * s));
    let bend = look(q * 2.3).truncate();
    let ridge = 1.0 - look(q + bend * 0.33).x.abs() * 3.4;
    // Each flicker lasts four minutes, or two painted moments.
    let life = (2.0 * (paint.when.y - paint.when.x)).max(4.0);
    let fast = vec2(paint.when.x, paint.when.y) * (1.0 / life);
    let (a, b) = (turn(fast, 0), turn(fast, 1));
    let q = p * (1.0 / (5.0 * s));
    let flicker = seen(&a) * look(q + a.at).y + seen(&b) * look(q + b.at).z;
    let still = look(p * (1.0 / (6.5 * s))).x;
    let net = (Vec2::splat(0.65 + 0.50 * still) + flicker * 0.38) * step(0.15, 1.0, ridge);
    // Bright ground near spots, in flakes.
    let q = p * (1.0 / (11.0 * s));
    let flakes = 0.5 * look(q).x
        + 0.25 * look(q * 2.03 + vec3(17.1, 3.7, 9.2)).y
        + 0.125 * look(q * 4.1 + vec3(1.7, 13.0, 4.0)).z;
    let flakes = Vec2::splat(0.55 + 0.75 * flakes) + flicker * 0.12;
    let plage = flakes.max(Vec2::ZERO) * step(0.10, 0.75, strong);
    // Large patches a little darker and brighter.
    let q = p * (1.0 / (170.0 * s));
    let slow = 0.5 * look(q).y + 0.25 * look(q * 2.03 + vec3(3.0, 7.0, 1.0)).z;
    // Long dark clouds where the field turns over.
    let dark = dark_thread(p, n, paint, volume, slopes, wrap);
    // A breath of five minutes.
    let wave = look(p * (1.0 / (14.0 * s))).w * 9.0;
    let beat = |t: f32| (core::f32::consts::TAU * t / 5.0 + wave).sin();
    let breath = vec2(beat(paint.when.x), beat(paint.when.y)) * 0.05;

    let lift = threads * (0.62 * (0.8 + 0.5 * step(0.02, 0.3, strong)) - 0.475 * dark)
        + net * 0.95
        + plage * 2.0
        + breath
        + Vec2::splat(0.55 * slow - 0.35 - 1.52 * dark);
    let grit = (hash(at.x as i32, at.y as i32, paint.which.x as i32) - 0.5) / 255.0;
    let c = (lift - Vec2::splat(LEAST)) * (1.0 / RANGE) + Vec2::splat(grit);
    *out = vec4(c.x, c.y, 0.0, 1.0);
}

/// The light of the Sun's ground through the filter of helium at 304 A, for two moments, as
/// a power of e over that of a usual quiet place. How much of each size there is comes from
/// pictures of SDO: soft clumps of 5 to 20 Mm that fray out along the field, threads
/// between them, few and small bright points, and where spots are a bright knot between
/// the two signs of the field (`research/notes/sun-rhythm.md`).
#[spirv(fragment)]
pub fn ground_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] paint: &Paint,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] spots: &[Spot],
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 3)] slopes: &Volume,
    #[spirv(descriptor_set = 0, binding = 4)] wrap: &Sampler,
    out: &mut Vec4,
) {
    let side = paint.which.z;
    let n = face_dir(
        paint.which.x as i32,
        2.0 * at.x / side - 1.0,
        2.0 * at.y / side - 1.0,
    );
    // In Mm on the Sun.
    let p = n * (paint.star.x / paint.star.y);
    let r = p.length();
    let texel = 0.5 * core::f32::consts::PI * r / side;
    let look = |q: Vec3| four(volume, wrap, q);
    let near = near_spots(p * paint.star.y, paint, spots);
    let (way, plus, less, clear, large) = lines(p, n, &near, paint, spots, slopes, wrap);
    let when = vec2(paint.when.x, paint.when.y);

    // Along the field, each way: fine noise becomes threads, and clumps fray out.
    let thin = 1.6f32.max(2.2 * texel);
    let (mut fine, mut clump) = (Vec2::ZERO, Vec2::ZERO);
    let (mut w1, mut w2) = (0.0, 0.0);
    let mut j = 0;
    while j < 2 {
        let mut q = p;
        let mut dir = way * if j == 0 { 1.0 } else { -1.0 };
        let mut k = j;
        while k <= ALONG {
            if k > 0 {
                q += dir * (STEP * thin);
                q *= r / q.length();
                if k % 3 == 1 {
                    let (now, ..) = lines(q, q * (1.0 / r), &near, paint, spots, slopes, wrap);
                    dir = if now.dot(dir) < 0.0 { -now } else { now };
                }
            }
            let x = k as f32 / (ALONG as f32 + 0.5);
            let w = (1.0 - x * x) * (1.0 - x * x);
            let up = q * (1.0 / r);
            let to = q * (1.0 / thin);
            fine += vec2(
                look(to + up * sweep(when.x, thin, 0.20)).x,
                look(to + up * sweep(when.y, thin, 0.20)).x,
            ) * w;
            w2 += w * w;
            if k % 3 == 0 {
                clump += vec2(
                    clumps(q, up, when.x, volume, wrap),
                    clumps(q, up, when.y, volume, wrap),
                ) * w;
                w1 += w;
            }
            k += 1;
        }
        j += 1;
    }
    // Where the field has no way of its own the threads would be a scratch.
    let fine = fine * (step(0.02, 0.30, clear) / w2.sqrt());
    let clump = clump * (1.0 / w1);
    let dark = dark_thread(p * paint.star.y, n, paint, volume, slopes, wrap);
    let one = |t: f32, fine: f32, clump: f32| {
        let mid = look(p * (1.0 / 38.0) + n * sweep(t, 38.0, 0.0003));
        let huge = look(p * (1.0 / 85.0) + n * sweep(t, 85.0, 0.00015));
        let bend = look(p * 0.2).truncate() * 0.25;
        let small = look(p * (1.0 / 2.6) + bend + n * sweep(t, 2.6, 0.25)).z;
        // Where spots were: brighter still, in the two belts.
        let old = look(p * (1.0 / 165.0) + Vec3::splat(4.0)).y + 0.35 * mid.y + 0.25 * huge.z;
        let belt = n.z / 0.42;
        let belt = (-belt * belt * belt * belt).exp();
        let old = paint.star.z * belt * step(0.02, 0.65, old);
        // Where they are.
        let strong = plus + less;
        let near = step(0.10, 0.80, strong * (1.0 + 0.55 * clump + 0.35 * mid.y));
        // The largest of it is between the two signs, where the field turns over, for a small
        // group as for a large one.
        let turns = plus * less / (strong * strong.sqrt()).max(1e-4);
        let knot = step(0.052, 0.122, turns * (1.0 + 0.6 * clump + 0.3 * mid.x));
        // Few regions are as bright as the large ones.
        let knot = knot * (0.45 + 0.55 * step(3.5, 10.0, large));
        let ring = step(0.05, 0.22, strong) * (1.0 - near);
        let mut l = clump * (1.0 - 0.35 * ring) + 0.38 * mid.x + 0.28 * huge.x;
        l +=
            0.18 * fine * (1.0 + 0.9 * ring + 0.5 * near) + 0.20 * small * (1.0 + l) * (1.0 + near);
        l += 0.22 * (step(-0.15, 0.35, clump) - 0.5)
            - 0.25 * (1.0 + ring) * step(0.35, 1.1, -fine - 0.5 * clump);
        let above = (l - 0.1).max(0.0);
        let body = l;
        l += 0.25 * above * above;
        l += 1.3 * old * (0.55 + 0.9 * step(-0.3, 0.6, clump));
        l += 1.1 * near * (0.75 + 0.5 * step(-0.4, 0.6, clump));
        l += 2.1 * knot * (0.7 + 0.6 * step(-0.5, 0.5, clump + 0.5 * fine));
        l -= 0.25 * ring;
        let point = look(p * (1.0 / 7.0) + n * sweep(t, 7.0, 0.06)).z
            + 0.5 * look(p * (1.0 / 2.6) + n * sweep(t, 2.6, 0.12)).y
            + 0.5 * mid.y;
        l += step(1.05, 1.75, point + 0.6 * body + 0.3 * old);
        l -= 1.15 * dark;
        if l > 1.9 {
            1.9 + 1.6 * ((l - 1.9) / 1.6).tanh()
        } else {
            l
        }
    };
    let grit = (hash(at.x as i32, at.y as i32, paint.which.x as i32) - 0.5) / 255.0;
    let c = (vec2(one(when.x, fine.x, clump.x), one(when.y, fine.y, clump.y)) - Vec2::splat(LEAST))
        * (1.0 / RANGE)
        + Vec2::splat(grit);
    *out = vec4(c.x, c.y, 0.0, 1.0);
}

/// Steps along a thread of [`ground_fs`], each way.
const ALONG: i32 = 8;

/// How far along the way up the cut through the noise is at a minute, for a pattern `w` Mm wide
/// that moves on by `rate` widths a minute. It goes to and fro, by two swings that never meet,
/// and at most so far that the pattern keeps its size: a cut that went on for ever would make
/// it finer and finer. All of them are back after [`crate::AGE`] minutes.
pub fn sweep(t: f32, w: f32, rate: f32) -> f32 {
    let most = 55.0 / w;
    let turn = core::f32::consts::TAU / crate::AGE;
    let swing = |x: f32| ((x * rate / (most * turn) + 0.5).floor().max(1.0) * turn) * t;
    most * (swing(1.0).sin() + 0.6 * (swing(1.63) + 1.0).sin())
}

/// Soft clumps of three sizes, each bent by the next larger one. The larger, the longer
/// they stay: minutes to hours for 5 Mm, days for 19.
fn clumps(q: Vec3, up: Vec3, t: f32, volume: &Volume, wrap: &Sampler) -> f32 {
    let a = four(volume, wrap, q * (1.0 / 19.0) + up * sweep(t, 19.0, 0.0005));
    let b = four(
        volume,
        wrap,
        q * 0.1 + up * sweep(t, 10.0, 0.0016) + a.truncate() * 0.16,
    );
    let c = four(
        volume,
        wrap,
        q * (1.0 / 5.2) + up * sweep(t, 5.2, 0.012) + b.truncate() * 0.20,
    );
    // A part of it changes within some five minutes.
    let fast = four(volume, wrap, q * (1.0 / 7.0) + up * sweep(t, 7.0, 0.13));
    0.50 * a.w + 0.62 * b.w + 0.60 * c.x + 0.45 * fast.z
}

/// The way that threads run at a place, and how strong the field of the spots there is, that
/// of each sign. Between spots it is a slow pattern.
fn lines(
    p: Vec3,
    n: Vec3,
    near: &Near,
    paint: &Paint,
    spots: &[Spot],
    slopes: &Volume,
    wrap: &Sampler,
) -> (Vec3, f32, f32, f32, f32) {
    let q = p * (1.0 / 26.0);
    let a = four(slopes, wrap, q).truncate();
    let b = four(slopes, wrap, q * 2.3 + vec3(5.0, 1.0, 8.0)).truncate();
    let own = a + b * 0.7;
    let own = own - n * own.dot(n);
    let mut way = own * 0.765 + n.cross(own) * 0.644;
    let (mut plus, mut less) = (0.0, 0.0);
    let mut large = 0.0f32;
    let to = 1.0 / paint.star.y;
    let mut i = 0;
    while i < near.many && i < MOST as _ {
        let s = spots[near.which[i] as usize];
        i += 1;
        let u2 = s.at.w * s.at.w * to * to;
        let d = p - s.at.truncate() * to;
        let r2 = d.dot(d) + 1.7 * u2;
        let end = (1.0 - r2 / (FAR * u2)).max(0.0);
        way -= d * (s.rest.y * 9.0 * u2 * end / (r2 * r2.sqrt()));
        let much = 11.0 * u2 * end / r2;
        large = large.max(s.at.w * to * step(0.03, 0.25, much));
        if s.rest.y > 0.0 {
            plus += much;
        } else {
            less += much;
        }
    }
    let way = way - n * way.dot(n);
    (
        unit_or(way, unit_or(vec3(n.y, -n.x, 0.0), Vec3::X)),
        plus,
        less,
        way.length(),
        large,
    )
}

/// A dark thread: a spine that is thick here and thin there, with a soft edge,
/// and fine side threads that leave it at a slant.
fn dark_thread(
    p: Vec3,
    n: Vec3,
    paint: &Paint,
    volume: &Volume,
    slopes: &Volume,
    wrap: &Sampler,
) -> f32 {
    let s = paint.star.y;
    let shift = paint.shift.truncate();
    let look = |q: Vec3| four(volume, wrap, q);
    let (line, most) = thread(p, s, shift, |q| look(q).x);
    if most <= 0.0 || line.abs() > 0.4 {
        return 0.0;
    }
    let wide = 230.0 * s;
    let slope = four(slopes, wrap, p * (1.0 / wide) + shift).truncate();
    let slope = slope - n * slope.dot(n);
    let across = unit_or(slope, vec3(n.y, -n.x, 0.0));
    // How far the spine is, in Mm on the Sun.
    let off = line / slope.length().max(0.35) * 230.0;
    let along = n.cross(across);
    // The same all the way across, so that it makes side threads.
    let q = p - across * (off * s) + along * (0.7 * off.abs() * s);
    let a = look(q * (1.0 / (2.6 * s)));
    let b = look(q * (1.0 / (6.0 * s)) + Vec3::splat(4.0));
    let side = 0.6 * a.x + 0.6 * b.y;
    let thick = 1.6 + 5.0 * step(-0.55, 0.85, look(p * (1.0 / (62.0 * s))).z);
    let thick = thick * (0.55 + 0.45 * most);
    let x = off.abs() / thick;
    let spine = (-x * x * (1.0 - 0.45 * side)).exp();
    let y = off.abs() / (2.6 * thick + 2.0);
    let fringe = (-y).exp() * step(-0.10, 0.75, side);
    // Thin places, where the ground shines through.
    let holes = 0.86 + 0.30 * look(p * (1.0 / (9.0 * s))).w;
    most * (0.80 * spine + 0.62 * fringe * (1.0 - spine)) * holes
}

/// Lifetimes of a grain, some 14 minutes each, in [`crate::AGE`].
const LIVES: f32 = 2571.0;

/// Grains: cells that are born, grow and make room. The square repeats after
/// [`GRAINS`] units. `t` in lifetimes, of which there are [`LIVES`] before the minutes begin
/// anew: all that goes on in here is back where it was by then.
fn granules(p: Vec2, t: f32, volume: &Volume, wrap: &Sampler) -> f32 {
    // Noise along its own grid, so that it repeats as the square does.
    let flat = |x: f32, y: f32, z: f32| -> Vec4 {
        volume.sample_by_lod(*wrap, vec3(x, y, z) * (1.0 / PERIOD as f32), 0.0)
    };
    // Bent, so that no edge is straight.
    let bend = flat(p.x, p.y, 3.3);
    let twice = flat(2.0 * p.x, 2.0 * p.y, 8.7 + 24.0 * PERIOD as f32 / LIVES * t);
    let more = flat(
        5.0 * p.x,
        5.0 * p.y,
        14.7 + 72.0 * PERIOD as f32 / LIVES * t,
    );
    let fine = flat(3.0 * p.x, 3.0 * p.y, 5.0 + 56.0 * PERIOD as f32 / LIVES * t).x;
    let q = vec3(
        p.x + 0.17 * bend.x + 0.13 * twice.x + 0.055 * more.x,
        p.y + 0.17 * bend.y + 0.13 * twice.y + 0.055 * more.y,
        5.3 + 0.10 * fine,
    );
    let base = q.floor();
    let mut first = 9.0;
    let mut second = 9.0;
    let mut own = 0.0;
    let mut other = 0.0;
    let mut old = 0.0;
    let (mut here, mut there) = (Vec3::ZERO, Vec3::ZERO);
    let mut k = 0;
    while k < 27 {
        let c = [
            base.x as i32 + k % 3 - 1,
            base.y as i32 + (k / 3) % 3 - 1,
            base.z as i32 + k / 9 - 1,
        ];
        k += 1;
        let m = GRAINS - 1;
        let id = [c[0] & m, c[1] & m, c[2]];
        let life = 0.7 + 0.6 * hash(id[0], id[1], id[2] ^ 0x55);
        let many = (LIVES / life).floor();
        let age = t * many / LIVES + 10.0 * hash(id[0] ^ 0x33, id[1], id[2]);
        let round = age.floor();
        let age = age - round;
        let round = if round >= many { round - many } else { round } as i32;
        let place = |i: i32| 0.1 + 0.8 * hash(id[0] + 7919 * i, id[1] + 104_729 * round, id[2]);
        let at = vec3(
            c[0] as f32 + place(0),
            c[1] as f32 + place(1),
            c[2] as f32 + place(2),
        );
        let d = at - q;
        // A young or dying one gives way to its neighbours, and some are large.
        let x = 2.0 * age - 1.0;
        let large = hash(id[0] ^ 0x19, id[1] + round, id[2]);
        let d2 = d.dot(d) + 0.75 * x * x * x * x - 0.42 * large * large;
        if d2 < first {
            second = first;
            there = here;
            first = d2;
            here = d;
            own = hash(id[0] ^ 0x77, id[1] + round, id[2]);
            other = large;
            old = age;
        } else if d2 < second {
            second = d2;
            there = d;
        }
    }
    // How far the edge to the nearest neighbour is.
    let edge = 0.5 * (second - first) / (there - here).length().max(0.2);
    // Round: what lies far from the middle belongs to the lanes, so that these
    // are widest where three grains meet and no grain has corners.
    let flat_way = (here.x * here.x + here.y * here.y).sqrt();
    let size = 0.66 + 0.16 * other;
    let bulge = 0.75 * (size - flat_way);
    let near = 0.16;
    let k = within(0.5 + 0.5 * (bulge - edge) / near);
    let edge = bulge + (edge - bulge) * k - near * k * (1.0 - k);
    let slow = flat(p.x, p.y, 20.0 + 24.0 * PERIOD as f32 / LIVES * t).y;
    let wide = flat(0.5 * p.x, 0.5 * p.y, 12.0 + 8.0 * PERIOD as f32 / LIVES * t).z;
    // A cushion: it falls off softly into a lane of uneven width and depth.
    let lane = step(-0.16, 0.30 + 0.12 * slow, edge + 0.05 * fine);
    let round = step(0.0, 0.50, edge);
    // It is brightest when it is young, and fades.
    let life = 1.0 - 0.75 * step(0.55, 1.0, old);
    let inside = 1.35 * own * life + 0.55 * round + 0.42 * fine + 0.34 * slow + 0.42 * wide - 0.35;
    // Large ones get a dark middle and fall apart.
    let bursts = step(0.62, 0.78, other) * step(0.38, 0.62, old);
    let d2 = here.x * here.x + here.y * here.y;
    let hole = bursts * (-d2 / (0.012 + 0.10 * old * old)).exp();
    let inside = inside - 1.5 * hole;
    let low = -1.30 - 0.40 * slow + 0.25 * wide;
    low + (inside - low) * lane
}

#[spirv(fragment)]
pub fn grain_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] paint: &Paint,
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 4)] wrap: &Sampler,
    out: &mut Vec4,
) {
    let p = vec2(at.x, at.y) * (GRAINS as f32 / paint.which.z);
    let of =
        |t: f32| (granules(p, t * (LIVES / crate::AGE), volume, wrap) - GRAIN_LEAST) / GRAIN_RANGE;
    *out = vec4(of(paint.when.x), of(paint.when.y), 0.0, 1.0);
}

/// Half the size, for the smaller sizes of a map or of grains.
#[spirv(fragment)]
pub fn half_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 1, binding = 0)] larger: &crate::Flat,
    out: &mut Vec4,
) {
    let (x, y) = (2 * at.x as i32, 2 * at.y as i32);
    let one = |i: i32, j: i32| -> Vec4 { larger.fetch(spirv_std::glam::IVec2::new(x + i, y + j)) };
    *out = (one(0, 0) + one(1, 0) + one(0, 1) + one(1, 1)) * 0.25;
}
