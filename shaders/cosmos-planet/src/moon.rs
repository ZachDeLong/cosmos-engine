//! Ground without air: moons, and Mercury (ADR-070). The host is
//! `cosmos-viewer/src/planet_draw.rs`; what is real and what is not is told in
//! `research/notes/moons.md`.
//!
//! **What was measured** comes from the maps: colours, slopes, and heights. Heights
//! move the outline and throw shadows: a line of sight is followed to where it meets
//! them, and from there the way to the Sun.
//!
//! **What is finer than the maps is made up:** craters in the numbers that such ground
//! has, half as large and four times as many from one size to the next, and roughness.
//! They belong to the ground and stay where they are. Each fades in as it grows larger
//! than a few pixels. A bowl's shadow is worked out from its shape.
//!
//! **Light** is McEwen's rule for dust, with more of a wall's in it for bright ice.
//! The night side has light from the planet, and from its ring.

use crate::{Cube, Flat, Globe, Look, Spot, dust, lobes, wide, within};
use core::f32::consts::PI;
use spirv_std::Sampler;
use spirv_std::glam::{Vec2, Vec3, Vec4, vec2, vec3};
use spirv_std::num_traits::Float;
use spirv_std::spirv;

fn step(a: f32, b: f32, x: f32) -> f32 {
    crate::step(a, b, x)
}

/// A number from 0 to 1 for a cell, and more of them from the bits that are left.
fn dice(x: u32, y: u32, z: u32) -> u32 {
    let mut h =
        x.wrapping_mul(0x8da6_b343) ^ y.wrapping_mul(0xd816_3841) ^ z.wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

fn share(h: u32) -> f32 {
    (h & 0xffff) as f32 / 65_536.0
}

/// What made-up ground does to a place: how it leans, how much sunlight its walls let
/// in, and how bright it is.
pub(crate) struct Fine {
    pub lean: Vec3,
    pub open: f32,
    pub tone: f32,
}

/// How a bowl of radius 1 looks at `q` radii from its middle: height and slope outwards.
/// `fresh`: 1 for a young one, a fifth as deep as wide (Pike 1977). `inside`: how much of
/// the pixel lies within the rim, so that it is drawn without steps.
fn bowl(q: f32, fresh: f32, inside: f32) -> Vec2 {
    const DEEP: f32 = 0.33;
    const RIM: f32 = 0.075;
    // Flatter in the middle than a ball would press it.
    let w = q.min(1.0);
    let q2 = w * w;
    let h = (DEEP + RIM) * q2 * (0.55 + 0.45 * q2) - DEEP;
    let within = vec2(h, (DEEP + RIM) * w * (1.1 + 1.8 * q2));
    let t = ((1.34 - q.max(1.0)) * (1.0 / 0.34)).max(0.0);
    let beyond = vec2(RIM * t * t, -2.0 * RIM * t * (1.0 / 0.34));
    (beyond + (within - beyond) * inside) * fresh
}

/// A bowl at `off` radii from its middle under a Sun at `to` along the ground, whose
/// height over the ground is `up` for each step that way. `wide`: its radius in pixels.
fn dig(off: Vec3, fresh: f32, to: Vec3, up: f32, wide: f32, fine: &mut Fine, much: f32) {
    let q = off.length();
    if q >= 1.34 {
        return;
    }
    let inside = within(0.5 + (1.0 - q) * wide);
    let is = bowl(q, fresh, inside);
    let crisp = (1.2 * wide).min(40.0).max(1.5) / fresh.max(0.3);
    fine.lean += off * (is.y / q.max(1e-4) * much);
    if inside > 0.0 {
        // The wall towards the Sun stands this far away and this much higher.
        let b = off.dot(to);
        let far = (b * b + 1.0 - q * q).max(0.0).sqrt() - b;
        let high = bowl(1.0, fresh, 1.0).x - is.x;
        let light = within(0.5 + (far * up - high) * crisp);
        fine.open *= 1.0 - much * inside * (1.0 - light);
    }
}

/// One size of made-up craters, `cells` to a face of a cube that is turned some way of
/// its own, so that its edges are nowhere to be seen. Each crater lies in a cell of its
/// own and no cell knows of another.
#[allow(clippy::too_many_arguments)]
fn craters(
    n: Vec3,
    (cells, seed): (f32, u32),
    (much, shows): (f32, f32),
    (to, up): (Vec3, f32),
    pixel: f32,
    fine: &mut Fine,
) {
    let a = seed as f32 * 2.399_963 + 0.7;
    let b = seed as f32 * 1.234_567 + 0.4;
    let ((sa, ca), (sb, cb)) = (a.sin_cos(), b.sin_cos());
    let turn = |v: Vec3| {
        let (x, y) = (v.x * ca - v.y * sa, v.x * sa + v.y * ca);
        vec3(x, y * cb - v.z * sb, y * sb + v.z * cb)
    };
    let v = turn(n);
    let w = v.abs();
    // The face, and the two ways along it.
    let (m, p, face) = if w.x >= w.y && w.x >= w.z {
        (v.x, vec2(v.y, v.z), 0u32)
    } else if w.y >= w.z {
        (v.y, vec2(v.z, v.x), 2)
    } else {
        (v.z, vec2(v.x, v.y), 4)
    };
    let side = if m < 0.0 { -1.0 } else { 1.0 };
    let face = if m < 0.0 { face + 1 } else { face };
    let by = 1.0 / m.abs();
    let at = |t: f32| ((t * by).atan() * (4.0 / PI) + 1.0) * 0.5 * cells;
    let (x, y) = (at(p.x), at(p.y));
    let (cx, cy) = (x.floor(), y.floor());
    let h = dice(cx as u32 + 4096 * face, cy as u32, seed);
    let more = dice(h, 0x51ed, seed);
    if share(h) > much {
        return;
    }
    // Many small ones to a large one.
    let r = share(h >> 16);
    let r = 0.12 / (1.0 - 0.68 * r);
    let room = 0.5 - 1.34 * r;
    let spot = |t: f32, c: f32| (c + 0.5 + room * (2.0 * t - 1.0)) / cells * 2.0 - 1.0;
    let tan = |t: f32| (t * (PI / 4.0)).tan();
    let (px, py) = (tan(spot(share(more), cx)), tan(spot(share(more >> 16), cy)));
    let long = 1.0 / (1.0 + px * px + py * py).sqrt();
    let mid = if face < 2 {
        vec3(side, px, py)
    } else if face < 4 {
        vec3(py, side, px)
    } else {
        vec3(px, py, side)
    } * long;
    // Towards the corners the cells get narrower and lean over.
    let square = long * ((1.0 + px * px).min(1.0 + py * py)).sqrt();
    let size = r * square * (0.5 * PI) / cells;
    // Back to the ball's own axes: against the turn.
    let d = v - mid;
    let back = |v: Vec3| {
        let (y, z) = (v.y * cb + v.z * sb, v.z * cb - v.y * sb);
        vec3(v.x * ca + y * sa, y * ca - v.x * sa, z)
    };
    let off = d * (1.0 / size);
    if off.length_squared() >= 1.8 {
        return;
    }
    // None is quite round.
    let way = off * (1.0 / off.length().max(1e-4));
    let odd = vec3(
        share(more) - 0.5,
        share(more >> 16) - 0.5,
        share(more >> 8) - 0.5,
    );
    let along = way.dot(odd) * 2.0;
    let off = back(off * (1.0 + 0.12 * (along * along * 2.0 - 0.4) + 0.05 * (along * 9.0).sin()));
    let shows = shows * step(1.3, 3.2, size / pixel);
    // Most are old and worn.
    let age = share(h.wrapping_mul(0x9e37_79b1) >> 8);
    let fresh = 0.16 + 0.84 * age * age * age;
    dig(off, fresh, to, up, size / pixel, fine, shows);
    if age > 0.93 {
        // A young one has thrown out brighter ground.
        fine.tone += 0.10 * shows * (1.0 - off.length() * 0.74).max(0.0);
    }
}

/// Smooth noise from -1 to 1 about 0, and which way it grows.
pub(crate) fn rough(p: Vec3) -> Vec4 {
    let f = p.floor();
    let t = p - f;
    let u = t * t * t * (t * (t * 6.0 - Vec3::splat(15.0)) + Vec3::splat(10.0));
    let du = t * t * (t * (t - Vec3::splat(2.0)) + Vec3::splat(1.0)) * 30.0;
    let (x, y, z) = (f.x as i32 as u32, f.y as i32 as u32, f.z as i32 as u32);
    let of = |i: u32, j: u32, k: u32| {
        share(dice(
            x.wrapping_add(i),
            y.wrapping_add(j),
            z.wrapping_add(k),
        )) * 2.0
            - 1.0
    };
    let (a, b, c, d) = (of(0, 0, 0), of(1, 0, 0), of(0, 1, 0), of(1, 1, 0));
    let (e, g, h, i) = (of(0, 0, 1), of(1, 0, 1), of(0, 1, 1), of(1, 1, 1));
    let k1 = b - a;
    let k2 = c - a;
    let k3 = e - a;
    let k4 = a - b - c + d;
    let k5 = a - c - e + h;
    let k6 = a - b - e + g;
    let k7 = b + c + e + i - a - d - g - h;
    let v = a
        + k1 * u.x
        + k2 * u.y
        + k3 * u.z
        + k4 * u.x * u.y
        + k5 * u.y * u.z
        + k6 * u.z * u.x
        + k7 * u.x * u.y * u.z;
    vec3(
        du.x * (k1 + k4 * u.y + k6 * u.z + k7 * u.y * u.z),
        du.y * (k2 + k5 * u.z + k4 * u.x + k7 * u.z * u.x),
        du.z * (k3 + k6 * u.x + k5 * u.y + k7 * u.x * u.y),
    )
    .extend(v)
}

/// Everything finer than the maps. `pixel`: how wide a pixel is on the ground, in radii.
pub(crate) fn made_up(g: &Globe, n: Vec3, to: Vec3, up: f32, pixel: f32, slow: bool) -> Fine {
    let mut fine = Fine {
        lean: Vec3::ZERO,
        open: 1.0,
        tone: 1.0,
    };
    let (much, first) = (g.rough.x, g.rough.z);
    if first > 0.0 && much > 0.0 {
        // A cell of the largest size, in pixels.
        let cell = 0.5 * PI / (first * pixel);
        let mut k = 0;
        while k < 10 {
            let by = (1u32 << k) as f32;
            // Those that a map could show come in only where it is too coarse for a pixel.
            let shows = if k < 2 {
                let nearer = if k == 0 { 0.35 } else { 0.6 };
                step(1.2 * nearer, 0.5 * nearer, 7.0 / cell)
            } else {
                1.0
            };
            // The largest crater of this size has a third of a cell for its radius.
            if cell * 0.37 / by > 1.3 && shows > 0.0 && !(slow && k > 5) {
                let seed = 7 * k + 3;
                let (much, light) = ((much, shows), (to, up));
                craters(n, (first * by, seed), much, light, pixel, &mut fine);
                if !slow {
                    craters(
                        n,
                        (first * by * 1.37, seed + 1),
                        much,
                        light,
                        pixel,
                        &mut fine,
                    );
                }
            }
            k += 1;
        }
    }
    // Roughness of some ten pixels, wherever one is: from one size to the next it goes
    // over little by little.
    if first > 0.0 {
        let much = g.rough.y * step(2.0, 0.6, pixel * texels(g) * (2.0 / PI));
        if much > 0.0 {
            let size = -(9.0 * pixel).max(1e-7).log2();
            let level = size.floor();
            let part = size - level;
            let wave = level.exp2();
            let a = rough(n * wave);
            let b = rough(n * (2.0 * wave) + Vec3::splat(17.3));
            let mut c = a * (1.0 - part) + b * part;
            if !slow {
                c += rough(n * (0.5 * wave) + Vec3::splat(5.1)) * 0.9;
                c += rough(n * (0.25 * wave) + Vec3::splat(11.7)) * 0.8;
            }
            // The slope is as steep at every size, as fractal ground has it.
            fine.lean += c.truncate() * (0.12 * much);
            fine.tone *= 1.0 + 0.05 * much * c.w;
        }
    }
    fine.lean -= n * fine.lean.dot(n);
    fine
}

/// Texels along a face of the finest map there will be. While only a small one is here,
/// nothing is made up for what the sharp one is about to show.
fn texels(g: &Globe) -> f32 {
    g.fall.w.max(1024.0)
}

/// Height over the mean ball, in radii. `lod`: how blurred.
fn height(g: &Globe, map: &Cube, smp: &Sampler, p: Vec3, lod: f32) -> f32 {
    let most = crate::largest(p);
    map.sample_by_lod(*smp, crate::even(p, most), lod).x * g.rough.w
}

/// How far `p` is over ground that is `h` high there, in radii.
fn over(g: &Globe, p: Vec3, h: f32) -> f32 {
    // Of a ball both are the same.
    let (r, q) = (p.length(), (p * g.egg.truncate()).length());
    r - (1.0 + h) * r / q
}

/// Where a line of sight meets the ground: how far, by how many pixels it misses if it
/// does, and whether it meets it.
struct Met {
    far: f32,
    cover: f32,
}

/// `px`: how wide a pixel is at the distance 1. `size`: texels of the heights along a
/// face.
fn meet(g: &Globe, map: &Cube, smp: &Sampler, e: Vec3, d: Vec3, px: f32, slow: bool) -> Met {
    let range = g.rough.w;
    let size = g.haze.y;
    // Drawn out along its axes the body is a ball, and a straight line stays one.
    let by = g.egg.truncate();
    let (es, ds) = (e * by, d * by);
    let share = 1.0 / ds.length_squared();
    let along = -es.dot(ds) * share;
    let near = es + ds * along;
    let miss2 = near.length_squared();
    let ball = |r: f32| ((r * r - miss2).max(0.0) * share).sqrt();
    let lod_of = |wide: f32| (wide * size * (2.0 / PI)).max(1.0).log2();
    let pixel = px * along.max(1e-6);
    // Small against a pixel, or no heights: a ball.
    if g.has.y < 0.5 || range < 0.25 * pixel {
        let miss = miss2.sqrt();
        // A radius of the body there.
        let long = (e + d * along).length() / miss.max(1e-6);
        return Met {
            far: along - ball(1.0),
            cover: if along > 0.0 && along - ball(1.0) > 0.0 {
                within((1.0 - miss) * long / pixel + 0.5)
            } else {
                0.0
            },
        };
    }
    let outer = 1.0 + highest(g);
    if miss2 >= outer * outer || along + ball(outer) <= 0.0 {
        return Met {
            far: along,
            cover: 0.0,
        };
    }
    let from = (along - ball(outer)).max(0.0);
    let inner = 1.0 - range;
    let steep = ball(1.0);
    if steep > 0.45f32.max(2.4 * range) {
        // From well above: again and again to the height that is there.
        let mut t = along - steep;
        let mut k = 0;
        while k < 5 && !(slow && k > 2) {
            let h = height(g, map, smp, e + d * t, lod_of(px * t));
            t = along - ball(1.0 + h);
            k += 1;
        }
        return Met {
            far: t,
            cover: if t > 0.0 { 1.0 } else { 0.0 },
        };
    }
    // Along the ground, step by step.
    let to = if miss2 < inner * inner {
        along - ball(inner)
    } else {
        along + ball(outer)
    };
    let steps = if slow { 14.0 } else { 26.0 };
    let one = (to - from) / steps;
    let lod = lod_of(one * 0.7);
    let mut t = from;
    let mut last = from;
    let mut hit = false;
    // The least clearance, in pixels, and where.
    let (mut least, mut there) = (1e6f32, along);
    let mut k = 0;
    while k < 26 && !(slow && k >= 14) {
        t = from + one * (k as f32 + 1.0);
        let p = e + d * t;
        let mut over = over(g, p, height(g, map, smp, p, lod));
        if over <= 0.0 {
            // So far apart the ground is read blurred, and its edge would have corners. Once
            // more in short steps: if nothing is there, on it goes.
            let short = one / 5.0;
            let lod = lod_of(short * 0.7);
            let mut j = 0;
            while j < 5 {
                let s = last + short * (j as f32 + 1.0);
                let p = e + d * s;
                over = self::over(g, p, height(g, map, smp, p, lod));
                if over <= 0.0 {
                    hit = true;
                    t = s;
                    break;
                }
                last = s;
                j += 1;
            }
            if hit {
                break;
            }
        }
        let clear = over / (px * t.max(1e-6));
        if clear < least {
            (least, there) = (clear, t);
        }
        last = t;
        k += 1;
    }
    if !hit {
        // A narrow hill may stand between two steps, and what stands there was blurred as far
        // as they are apart: once more and finer, where it was closest.
        let fine = one / 3.0;
        let lod = lod_of(fine * 0.7);
        last = (there - one).max(from);
        let mut k = 0;
        while k < 6 {
            t = there + fine * (k as f32 - 2.5);
            let p = e + d * t;
            let over = over(g, p, height(g, map, smp, p, lod));
            if over <= 0.0 {
                hit = true;
                break;
            }
            least = least.min(over / (px * t.max(1e-6)));
            last = t;
            k += 1;
        }
    }
    if !hit {
        return Met {
            far: there,
            cover: within(1.0 - least),
        };
    }
    let (mut a, mut b) = (last, t);
    let mut k = 0;
    while k < 7 && !(slow && k > 4) {
        let mid = 0.5 * (a + b);
        let p = e + d * mid;
        if over(g, p, height(g, map, smp, p, lod_of(px * mid * 1.5))) <= 0.0 {
            b = mid;
        } else {
            a = mid;
        }
        k += 1;
    }
    Met { far: b, cover: 1.0 }
}

/// How high the highest ground is over the body's axes.
fn highest(g: &Globe) -> f32 {
    if g.egg.w > 0.0 {
        g.egg.w.min(g.rough.w)
    } else {
        g.rough.w
    }
}

/// How much of the Sun is seen from `p` past the mountains on the way.
fn past_hills(
    g: &Globe,
    map: &Cube,
    smp: &Sampler,
    p: Vec3,
    sun: Vec3,
    pixel: f32,
    slow: bool,
) -> f32 {
    let range = g.rough.w;
    let texel = 0.5 * PI / g.haze.y;
    // The line of sight may have ended a little below a steep wall, which would then
    // stand in its own shadow.
    let by = g.egg.truncate();
    let high = height(g, map, smp, p, (pixel / texel).max(1.0).log2());
    let p = p * ((1.0 + high) / (p * by).length());
    // Drawn out to a ball: how far the way to the Sun passes by its middle.
    let (ps, ds) = (p * by, sun * by);
    let share = 1.0 / ds.length_squared();
    let along = ps.dot(ds) * share;
    let miss2 = ps.length_squared() - along * along / share;
    // As far as the highest mountain could stand in the way.
    let outer = 1.0 + highest(g);
    let top = outer * outer - miss2;
    if top <= 0.0 {
        return if along > 0.0 { 1.0 } else { 0.0 };
    }
    let end = ((top * share).sqrt() - along).max(4.0 * texel);
    if along < 0.0 && miss2 < (1.0 - range) * (1.0 - range) {
        return 0.0;
    }
    let start = (1.2 * texel).max(1.5 * pixel).min(0.5 * end);
    let steps = if slow { 7.0 } else { 18.0 };
    let grow = ((end / start).log2() / steps).exp2();
    // From the ground as the map has it, or a place would stand in its own shadow.
    let mut s = start;
    let mut open = 1.0f32;
    // How far the Sun is over what stands highest on the way, and where that is.
    let (mut flat, mut there) = (1e6f32, start);
    // Finer than a texel no edge of a shadow is known: ragged, and not a smooth stain.
    let fine = 0.5 * PI / texels(g);
    let near = step(1.2, 0.3, pixel / fine);
    let ragged = if near > 0.0 && !slow && g.has.y > 0.5 {
        let q = p * (0.8 / fine);
        let c = rough(q).w + 0.6 * rough(q * 2.3).w + 0.4 * rough(q * 5.1).w;
        c * near * 0.16 * fine
    } else {
        0.0
    };
    let mut k = 0;
    while k < 18 && !(slow && k >= 7) {
        let q = p + sun * s;
        let wide = s * (grow - 1.0);
        let lod = (wide / texel * 0.35).max(1.0).log2();
        let over = over(g, q, height(g, map, smp, q, lod));
        // The Sun is no point, and neither is a texel.
        let soft = 0.03 * s + 0.25 * texel + 0.5 * pixel;
        open = open.min((over + ragged) / soft + 0.65);
        if open <= 0.0 {
            return 0.0;
        }
        if over < flat * s {
            (flat, there) = (over / s, s);
        }
        s *= grow;
        k += 1;
    }
    if slow && there > start && flat < 0.3 {
        // So few steps are far apart, and what they saw was blurred as far. Twice more on
        // either side of what stood highest over the way.
        let part = grow.sqrt();
        s = there / part;
        let mut k = 0;
        while k < 2 {
            let q = p + sun * s;
            let lod = (s * (part - 1.0) / texel * 0.35).max(1.0).log2();
            let over = over(g, q, height(g, map, smp, q, lod));
            let soft = 0.03 * s + 0.25 * texel + 0.5 * pixel;
            open = open.min((over + ragged) / soft + 0.65);
            s *= grow;
            k += 1;
        }
    }
    within(open)
}

/// How much of the Sun's light there still is in the shadow of another moon, and how much wider the
/// edge of that gets with each length it falls: as on the ring (`open_ring.rs`), and by eye. The Sun
/// is a dot at Saturn. A knife's edge with nothing behind it looked as if a slice of the moon were
/// gone, for the ring behind it is as dark.
const SEEPS: f32 = 0.045;
const WIDENS: f32 = 0.09;

/// How much sunlight passes another moon, `ball`, on the way to `p`, both in the same lengths, of
/// which a radius of the ground has `long`. `ragged`: how the edge wanders over its hills, about -1
/// to 1.
pub(crate) fn past_other(ball: Vec4, p: Vec3, sun: Vec3, long: f32, ragged: f32) -> f32 {
    let to = ball.truncate() - p;
    let along = to.dot(sun);
    if ball.w <= 0.0 || along <= 0.0 {
        return 1.0;
    }
    // Limit the artistic blur and relief to the size of the caster. Otherwise a
    // small moon's shadow loses its core as the two moons move apart.
    let off = (to - sun * along).length() + 0.035 * long.min(ball.w) * ragged;
    let soft = (0.06 * ball.w + WIDENS * along).min(0.12 * ball.w);
    SEEPS + (1.0 - SEEPS) * step(ball.w - soft, ball.w + soft, off)
}

#[test]
fn a_soft_shadow_keeps_a_dark_core_and_a_lit_exterior() {
    for radius in [0.05, 0.5, 1.0] {
        for distance in [0.2, 2.0, 8.0] {
            let ball = Vec4::new(0.0, 0.0, distance, radius);
            for relief in [-1.0, 0.0, 1.0] {
                let light = |x: f32| past_other(ball, Vec3::X * (x * radius), Vec3::Z, 1.0, relief);
                assert!(light(0.8) < 0.1);
                assert!(light(1.0) > 0.1 && light(1.0) < 0.99);
                assert!(light(1.2) > 0.99);
            }
        }
    }
}

/// How the edge of what a moon has swept bare of the ring wanders over its ground at `n`, about
/// -1 to 1.
pub(crate) fn swept(g: &Globe, n: Vec3) -> f32 {
    if g.plane.w > 0.0 {
        0.7 * rough(n * 4.7).w + 0.5 * rough(n * 12.0).w
    } else {
        0.0
    }
}

/// How much sunlight passes the planet and its ring on the way to `p`, all along the
/// moon's axes and in its radii. `own`: the same place from the moon's middle, which is `p` but for
/// a moon that has begun to break and flown on since. `ragged`: how the edge of what it has swept
/// bare of the ring wanders there, about -1 to 1.
pub(crate) fn past_planet(g: &Globe, p: Vec3, own: Vec3, sun: Vec3, ragged: f32) -> f32 {
    let radius = g.home.w;
    if radius <= 0.0 {
        return 1.0;
    }
    let from = p - g.home.truncate();
    let mut light = 1.0;
    let along = from.dot(sun);
    if along < 0.0 {
        let off = (from - sun * along).length() / radius;
        // The edge softens with the distance from the planet.
        let soft = 0.015 - 0.03 * along / radius;
        light = step(1.0 - soft, 1.0 + soft, off);
    }
    if g.plane.w > 0.0 {
        let normal = g.plane.truncate();
        let (high, rise) = (from.dot(normal), sun.dot(normal));
        // Where the way to the Sun goes through the ring.
        if high * rise < 0.0 {
            let r = (from - sun * (high / rise)).length();
            let soft = 0.012 * radius;
            // Next to the moon there is no ring left (`stir.rs` where that is drawn), or its
            // shadow would begin with a line along the belt.
            let away = (own - sun * (high / rise)).length();
            // A rough edge must not put an opaque sheet right on the ground.
            let clearance = step(0.0, 0.16, -(high / rise));
            let left = step(1.04, 1.80, away + 0.18 * ragged) * clearance;
            light *= 1.0 - g.plane.w * in_ring(g, r, soft) * left;
        }
    }
    light
}

/// Light that comes from the planet and the ring to ground that faces `up`. `own`: as in
/// [`past_planet`].
pub(crate) fn lent(g: &Globe, p: Vec3, own: Vec3, up: Vec3, sun: Vec3) -> Vec3 {
    let radius = g.home.w;
    if radius <= 0.0 {
        return Vec3::splat(g.tint.w);
    }
    let to = g.home.truncate() - p;
    let far = to.length().max(radius);
    let to = to * (1.0 / far);
    // A large planet still lights ground that stands upright to it.
    let wide = radius / far;
    let falls = within((up.dot(to) + wide) / (1.0 + wide));
    // How much of its day side one sees.
    let day = 0.5 - 0.5 * to.dot(sun);
    let much = wide * wide * day * day * falls;
    let mut light = g.tint.truncate() * much + Vec3::splat(g.tint.w);
    if g.plane.w > 0.0 {
        // The ring is a bright floor on the side of the Sun and a dim one on the other.
        let from = p - g.home.truncate();
        let side = from.dot(g.plane.truncate());
        let over = g.plane.truncate() * if side < 0.0 { -1.0 } else { 1.0 };
        let (high, rise) = (side.abs(), sun.dot(over));
        // The share that a floor without an end has of the sky over this slope, and the
        // middle of what the slope sees of it: halfway between straight out and down.
        // The two faces meet across the cleared lane. Blend their projected shares
        // over the same height as their brightness, or a slope flips in one pixel.
        let face = step(-0.16, 0.16, side) * 2.0 - 1.0;
        let down = within(0.5 - 0.5 * up.dot(g.plane.truncate()) * face);
        let floor = from + (up - over) * (high / (2.0 * down).max(0.1));
        let there = in_ring(g, floor.length(), (0.012 * radius).max(0.4 * high));
        if there * down > 0.0 {
            // What lies in the shadow of the planet, or in the moon's own, lends little.
            let mut lit = 1.0;
            let along = floor.dot(sun);
            if along < 0.0 {
                lit = step(0.95, 1.05, (floor - sun * along).length() / radius);
            }
            let near = floor + g.home.truncate() - (p - own);
            let along = near.dot(sun);
            if along < 0.0 {
                let off = (near - sun * along).length();
                lit *= 0.22 + 0.78 * step(0.55, 1.45, off);
            }
            // From one side to the other without a step at the plane.
            let bright = if rise >= 0.0 { high } else { -high };
            let sunny = 0.3 + 0.7 * step(-0.16, 0.16, bright);
            let sunny = sunny * (0.45 + 0.55 * step(0.0, 0.35, rise.abs()));
            light += ice(g) * (g.band.z * sunny * lit * there * down);
        }
    }
    light
}

#[test]
fn reflected_ring_light_crosses_the_plane_continuously() {
    let g = Globe {
        home: Vec4::new(-30.0, 0.0, 0.0, 12.0),
        tint: Vec4::ONE,
        plane: Vec3::Z.extend(0.8),
        band: Vec4::new(22.0, 36.0, 0.2, 0.0),
        ..Globe::default()
    };
    for sun in [Vec3::Z, -Vec3::Z] {
        let through = |z| past_planet(&g, Vec3::X + Vec3::Z * z, Vec3::X, sun, 1.0);
        assert!((through(0.00001) - through(-0.00001)).abs() < 0.0001);
        assert!(through(-sun.z * 2.0) < 0.3);
        assert_eq!(through(sun.z * 2.0), 1.0);
    }
    for up in [Vec3::Z, -Vec3::Z, Vec3::Y] {
        for sun in [Vec3::Z, -Vec3::Z] {
            let bounce = |z| {
                let p = Vec3::X + Vec3::Z * z;
                lent(&g, p, p, up, sun).x
            };
            let jump = (bounce(0.00001) - bounce(-0.00001)).abs();
            assert!(jump < 0.0001, "ring light jumped by {jump}");
        }
    }
}

/// The colour of the ring's ice: like the planet's, but paler.
fn ice(g: &Globe) -> Vec3 {
    let c = g.tint.truncate();
    let c = c * 0.65 + Vec3::splat(0.35 * c.max_element());
    c * (1.0 / c.max_element().max(1e-3))
}

/// How much of the ring there is at `r` from the planet, with edges as soft as `soft`.
fn in_ring(g: &Globe, r: f32, soft: f32) -> f32 {
    step(g.band.x - soft, g.band.x + soft, r) * (1.0 - step(g.band.y - soft, g.band.y + soft, r))
}

#[spirv(fragment(entry_point_name = "moon_fs"))]
#[allow(clippy::too_many_arguments)]
pub fn moon_fs(
    #[spirv(frag_coord)] frag: Vec4,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] globes: &[Globe],
    #[spirv(uniform, descriptor_set = 0, binding = 1)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 2)] smp: &Sampler,
    #[spirv(descriptor_set = 0, binding = 3)] _ice: &Flat,
    #[spirv(descriptor_set = 0, binding = 4)] _round_smp: &Sampler,
    #[spirv(descriptor_set = 1, binding = 0)] colours: &Cube,
    #[spirv(descriptor_set = 1, binding = 1)] slopes: &Cube,
    #[spirv(descriptor_set = 1, binding = 2)] heights: &Cube,
    #[spirv(flat)] which: u32,
    out: &mut Vec4,
) {
    let g = &globes[which as usize];
    let own = |v: Vec3| {
        vec3(
            v.dot(g.x.truncate()),
            v.dot(g.y.truncate()),
            v.dot(g.z.truncate()),
        )
    };
    let (right, up) = (look.right.truncate(), look.up.truncate());
    let x = (2.0 * frag.x / look.size.x - 1.0) * look.right.w;
    let y = (1.0 - 2.0 * frag.y / look.size.y) * look.up.w;
    let long = up.cross(right) + right * x + up * y;
    let long_by = 1.0 / long.length();
    let dir = own(long * long_by);
    let (eye, sun) = (g.eye.truncate(), g.sun.truncate());
    let px = look.size.z * long_by;
    let slow = g.haze.w > 0.5;

    let met = meet(g, heights, smp, eye, dir, px, slow);
    let cover = met.cover;
    let mut ground = Vec3::ZERO;
    let mut edge = 0.0;
    if cover > 0.0 {
        let p = eye + dir * met.far;
        let n = p.normalize();
        // The way up from the body's shape, which is not straight away from its middle.
        let by = g.egg.truncate();
        let plumb = (p * by * by).normalize();
        let mu = (-plumb.dot(dir)).max(0.0);
        // Close to a star more of its wide disc is up the lower it stands: as if its light
        // came from a little higher.
        let wide = wide(g);
        let sun = if wide > 0.0 {
            (sun + plumb * wide).normalize()
        } else {
            sun
        };
        let mu0 = plumb.dot(sun);
        // How wide a pixel is there, across the line of sight and on the ground.
        let across = px * met.far.max(1e-6);
        edge = within(1.7 - (1.0 - (1.0 - mu * mu).max(0.0).sqrt()) / across) * cover;
        let slide = |v: Vec3| {
            let v = own(v);
            let v = (v - dir * v.dot(dir)) * across;
            v + dir * (v.dot(plumb) / mu.max(0.06))
        };
        let (dx, dy) = (slide(right), slide(-up));
        let east = crate::unit_or(vec3(-n.y, n.x, 0.0), Vec3::X);
        let north = n.cross(east);
        // What turns by while the picture is taken is smeared along.
        // Small maps give way to large ones little by little.
        let soft = (3.0 * (1.0 - g.spot.w)).exp2();
        let spot = Spot::turning(n, dx, dy, east, g.y.w, soft, slow);
        let own_colour = spot.read_close(colours, smp, g.haze.x);
        let mut colour = own_colour.truncate();
        let mut lean = Vec3::ZERO;
        let still = spot.turn.still;
        if g.has.x > 0.5 && still > 0.0 {
            let s = spot.read_close(slopes, smp, if slow { 0.0 } else { g.fall.w });
            let s = (vec2(s.x, s.y) * 255.0 - vec2(128.0, 128.0)) * (still * g.z.w / 127.0);
            let sure = step(0.0, 0.004, 1.0 - n.z.abs());
            lean = (east * s.x + north * s.y) * sure;
        }

        // How far the Sun is up over the ground as the map has it, and which way.
        let level = plumb * (1.0 / plumb.dot(n));
        let coarse = (level - lean).normalize();
        let high = coarse.dot(sun);
        let flat = sun - coarse * high;
        let aside = flat.length().max(1e-4);
        let to = flat * (1.0 / aside);
        // The mean of a pixel's two sides, so that craters do not vanish at the edge.
        let pixel = across / mu.max(0.12).sqrt();
        let mut fine = Fine {
            lean: Vec3::ZERO,
            open: 1.0,
            tone: 1.0,
        };
        if g.spot.w > 0.0 {
            fine = made_up(g, n, to, high / aside, pixel, slow);
        }
        let mut hot = 0.0;
        if g.scar.w > 0.0 {
            // Where something fell: a hole of its own, and a glow that fades.
            let size = g.scar.w;
            let off = (n - g.scar.truncate()) * (1.0 / size);
            let q = off.length();
            if q < 5.0 {
                let ragged = rough(n * (3.0 / size) + Vec3::splat(3.7)).w;
                let wide = size / pixel;
                dig(off, 0.9 * g.heat.y, to, high / aside, wide, &mut fine, 1.0);
                let rays = 1.0 + 0.5 * ragged;
                hot = g.heat.x * (-1.6 * q * q * rays).exp();
                fine.tone *= 1.0 - 0.45 * g.heat.y * (-0.35 * q * q * rays).exp();
            }
        }
        // Where it stands in the ring: ice of the ring lies along its belt, as on Pan and Atlas,
        // whose ridges reach 8 to 10 degrees to either side (Charnoz and others 2007). No clean
        // edge. And what is close to the ring sees less of the sky.
        let (mut frost, mut shade) = (0.0, 1.0);
        if g.plane.w > 0.0 {
            let from = p - g.home.truncate();
            let high = from.dot(g.plane.truncate()).abs();
            if high < 0.36 {
                let there = in_ring(g, from.length(), 0.3);
                shade = 1.0 - 0.2 * there * (1.0 - step(0.0, 0.3, high));
                let mut ragged = 0.6 * rough(n * 5.3).w + 0.5 * rough(n * 13.0).w;
                if !slow {
                    ragged += 0.4 * rough(n * 31.0).w;
                }
                let edge = 0.05 + 0.13 * ragged;
                frost = there * step(edge + 0.08, edge - 0.08, high) * (0.42 + 0.3 * ragged);
            }
        }
        let slope = lean + fine.lean * g.spot.w;
        let lean = (level - slope).normalize();
        colour *= fine.tone;
        // Hardly brighter than its own ice, and a little of the ring's colour.
        let own_light = colour.max_element().max(0.35);
        let lies = (ice(g) + Vec3::ONE) * (0.55 * own_light);
        colour += (lies - colour) * within(frost);
        // Dust slides off steep walls, and what is below is brighter: the bright rims that
        // craters have also when the Sun is high. How much is by eye.
        let bare = step(0.10, 0.50, slope.length()) * (1.0 - lobes(g));
        colour *= 0.97 + (0.08 + 0.75 * g.band.w) * bare;

        // Straight from the Sun.
        let mut light = Vec3::ZERO;
        let mut lit = lean.dot(sun).max(0.0) * fine.open;
        if lit > 0.0 {
            // Where a body has lobes one of them may stand in the Sun at noon.
            let noon = step(0.55, 0.72, mu0) * (1.0 - lobes(g));
            if g.has.y > 0.5 && noon < 1.0 {
                let past = past_hills(g, heights, smp, p, sun, across, slow);
                lit *= past + (1.0 - past) * noon;
            } else if g.has.y <= 0.5 {
                lit *= step(-0.035, 0.05, mu0);
            }
        }
        if lit > 0.0 {
            lit *= past_planet(g, p, p, sun, swept(g, n));
            if g.other.w > 0.0 {
                lit *= past_other(g.other, p, sun, 1.0, rough(n * 9.0).w);
            }
            let seen = (-lean.dot(dir)).max(0.3 * mu).max(0.02);
            let side = (-sun.dot(dir)).max(-1.0).min(1.0).acos() * (180.0 / PI);
            // Bright ice throws light on and on between its grains, as a wall does.
            let snow = g.band.w;
            let dusty = dust(lit, seen, side);
            // Against the Sun a thin edge is left, and ice throws light ahead. By eye.
            let ahead = 1.0 + 2.6 * step(105.0, 165.0, side);
            light = Vec3::splat((dusty + (lit * 1.05 - dusty) * snow) * ahead);
        }
        light += lent(g, p, p, lean, sun) * shade;
        ground = colour * light;
        ground += vec3(1.0, 0.36, 0.10) * hot + vec3(0.6, 0.5, 0.3) * (hot * hot * 0.25);
        ground += g.own.truncate() * (0.0008 * (2.0 / g.sun.w).min(1.0));
    }
    let mut light = ground * (g.sun.w * cover);
    let mut hides = cover;
    if g.heat.z > 0.0 {
        // It is in somebody's hand: a thin line where its edge could not be seen.
        let shown = light.max_element();
        let dark = 1.0 - step(0.006, 0.05, shown);
        light += vec3(0.115, 0.135, 0.16) * (edge * dark * g.heat.z);
    }
    // A dot while it is too small to see.
    let off = vec2(frag.x - g.spot.x, frag.y - g.spot.y).length();
    // It lies over the ball, or it would be a ring around it.
    let dot = within(2.4 * look.size.w - off + 0.5) * g.own.w;
    light += (g.own.truncate() - light) * dot;
    hides += (1.0 - hides) * dot;
    if hides <= 0.003 {
        spirv_std::arch::kill();
    }
    *out = light.extend(hides);
}
