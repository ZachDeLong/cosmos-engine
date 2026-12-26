//! An eruption: a rope of threads with both feet on the ground, a row of glowing loops
//! that grows below it, and pieces that fall back. All of it is threads, each drawn as a
//! strip that turns towards the eye. There is no box or ball around them that could cut
//! something off: each thread ends in the ground, or runs out thin and dark.
//!
//! Where the rope lies, how thick it is and how bright comes from the host
//! (`crates/cosmos-viewer/src/sun_rope.rs`), and so do the ways of the pieces.

use crate::extreme::{Burst, Extra};
use crate::fire::ember;
use crate::shape::{hash, runs_out, step};
use crate::{four, mix, sight, unit_or, within, Cube, Look, Volume};
use spirv_std::glam::{vec2, vec3, vec4, Vec2, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::Sampler;

/// Points of the middle of a rope, with three rows each. The host has the numbers too.
pub const AXIS: usize = 48;
/// Points of the way of a piece.
pub const FALLS: usize = 16;
/// Instances are counted from here for the next eruption.
const NEXT: u32 = 65_536;
/// Bundles that a rope is wound from.
const STRANDS: u32 = 21;
const TAU: f32 = core::f32::consts::TAU;
/// Half the width of a strip over that of the thread in it.
const REACH: f32 = 2.0;

/// A place of a strip in the picture: `p` in Mm along the star's axes, the way it goes,
/// and half its width in Mm. Gives the position, and by how much its light is less
/// because it is drawn wider than it is.
fn strip(look: &Look, x: &Extra, p: Vec3, way: Vec3, wide: f32, side: f32) -> (Vec4, f32, f32) {
    let q = p - look.eye.truncate();
    let far = q.length().max(1e-6);
    let c = look.clip * q.extend(1.0);
    let d = look.clip * way.extend(0.0);
    let v = vec2(
        (d.x * c.w - c.x * d.w) * look.size.x,
        (d.y * c.w - c.y * d.w) * look.size.y,
    );
    let v = v * (1.0 / v.length().max(1e-20));
    let px = wide / (look.size.w * far);
    let least = 0.62;
    let size = px.max(least);
    let off = side * REACH * size * 2.0;
    let c = c + vec4(
        (-v.y * off - x.lens.x * 2.0) / look.size.x * c.w,
        (v.x * off + x.lens.y * 2.0) / look.size.y * c.w,
        0.0,
        0.0,
    );
    // What is behind the eye the card cuts off itself, corner by corner.
    (c, (px / least).min(1.0), far)
}

/// Where a thread is and what is there.
struct Place {
    p: Vec3,
    /// The place in the gas, which goes with it as it moves.
    m: Vec3,
    thick: f32,
    glow: f32,
    dense: f32,
}

/// A thread of a rope: from where to where along it, its bundle, its own place in that,
/// and how far it splays out.
struct Thread {
    from: f32,
    to: f32,
    bundle: Vec2,
    own: Vec2,
    splay: f32,
    strand: Strand,
}

/// What a bundle does by itself once the rope has let go. All of them stay in the ground
/// with both feet: they only differ by what is a share of their height.
#[derive(Clone, Copy)]
struct Strand {
    /// How much higher than the rest it gets, as a share, and how far to the side and
    /// along.
    ahead: f32,
    aside: Vec2,
    /// Where it stands, in Mm across and along, at one foot and at the other.
    one: Vec2,
    other: Vec2,
    /// How thick, and three numbers from 0 to 1 for its waves.
    thick: f32,
    own: Vec3,
}

/// How frayed the threads are: not at all while the rope takes off, and all of them half an
/// hour later.
fn frayed(b: &Burst) -> f32 {
    step(11.0, 26.0, b.base.w)
}

#[allow(clippy::too_many_arguments)]
fn on_rope(
    look: &Look,
    axis: &[Vec4],
    which: usize,
    b: &Burst,
    th: &Thread,
    u: f32,
    volume: &Volume,
    wrap: &Sampler,
) -> Place {
    let s = within(mix(th.from, th.to, u));
    let f = s * (AXIS - 1) as f32;
    let i = (f as usize).min(AXIS - 2);
    let f = f - i as f32;
    let o = which * AXIS * 3;
    let (p0, p1) = (
        axis[o + 3 * if i == 0 { 0 } else { i - 1 }],
        axis[o + 3 * i],
    );
    let (p2, p3) = (axis[o + 3 * i + 3], axis[o + 3 * (i + 2).min(AXIS - 1)]);
    let (f2, f3) = (f * f, f * f * f);
    let mid = (p1 * 2.0
        + (p2 - p0) * f
        + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * f2
        + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * f3)
        * 0.5;
    let n = axis[o + 3 * i + 1].lerp(axis[o + 3 * i + 4], f);
    let o_ = axis[o + 3 * i + 2].lerp(axis[o + 3 * i + 5], f);
    let thick = p1.w + (p2.w - p1.w) * f;
    // Bundles are wound around the rope, and threads around their bundle.
    let turn = TAU * b.rope.x * (s - 0.5);
    let spun = |v: Vec2, a: f32| {
        let (sn, cs) = (a.sin(), a.cos());
        vec2(v.x * cs - v.y * sn, v.x * sn + v.y * cs)
    };
    let c = spun(th.bundle, turn) + spun(th.own, 1.7 * turn);
    // The ends that hang towards the feet come loose.
    let v = 2.0 * u - 1.0;
    let v = within(if th.from + th.to > 1.0 { v } else { -v });
    let c = c * (1.0 + th.splay * v * v);
    // What streams down draws the pattern out along the legs.
    let one = &th.strand;
    let m = vec3(1.25 * c.x, 1.25 * c.y, 8.0 * (s - 0.5) * b.fall.z)
        + Vec3::splat(b.rope.w)
        + one.own * 9.0;
    let a = four(volume, wrap, m * 0.50);
    let e = four(volume, wrap, m * 1.45 + Vec3::splat(5.0));
    let bent = a.truncate() * 0.80 + e.truncate() * 0.20;
    // What is left later is frayed.
    let old = frayed(b);
    let f_ = four(volume, wrap, m * 4.4 + Vec3::splat(1.0));
    let bent = bent + f_.truncate() * (0.16 * old);
    let loose = b.along.w / (b.along.w + 45.0);
    // Each bundle goes its own way, the more the higher it is.
    let (r, scale) = (look.star.x, look.star.y);
    let mid = mid.truncate();
    let away = mid.length();
    let high = (away - r) / scale;
    let h = high.max(0.0);
    let wild = step(24.0, 210.0, b.along.w);
    // Its bends grow with it and do not run along it: gas that is thrown out goes on, it does
    // not wave.
    let wave = |k: f32, a: f32, b: f32| (k * s + TAU * a + b).sin();
    let (w, o) = (one.own, 0.7);
    let bends = vec3(
        wave(5.0, w.x, o) + 0.55 * wave(11.0, w.y, -o) + 0.25 * wave(21.0, w.z, o),
        wave(6.0, w.y, -o) + 0.55 * wave(12.5, w.z, o) + 0.25 * wave(23.0, w.x, o),
        wave(4.0, w.z, o) + 0.55 * wave(9.5, w.x, o) + 0.25 * wave(19.0, w.y, -o),
    );
    let (up, along) = (b.up.truncate(), b.along.truncate());
    let side = up.cross(along);
    let foot = one.one.lerp(one.other, step(0.0, 1.0, s));
    let ways = one.aside * (h * wild) + vec2(bends.x, bends.y) * (0.075 * h * wild) + foot;
    let g = mid + (side * ways.x + along * ways.y) * scale;
    let high = high + h * wild * (one.ahead + 0.07 * bends.z);
    let mid = g * ((r + high * scale) / g.length());
    let thick = thick * one.thick * (1.0 + 0.30 * wild * bends.y);
    Place {
        p: mid + (n.truncate() * c.x + o_.truncate() * c.y + bent * loose) * thick,
        m,
        thick,
        glow: n.w,
        dense: o_.w,
    }
}

/// Copied number by number: the compiler to SPIR-V cannot choose between whole ones.
fn burst(x: &Extra, which: usize) -> Burst {
    Burst {
        base: x.bursts[which].base,
        along: x.bursts[which].along,
        up: x.bursts[which].up,
        rope: x.bursts[which].rope,
        fall: x.bursts[which].fall,
        glow: x.bursts[which].glow,
        after: x.bursts[which].after,
    }
}

fn strand_of(strand: i32, seed: i32, b: &Burst) -> Strand {
    let of = move |j: i32| hash(strand, j, seed + 11);
    // Most stay a little behind, some far, and a few thin ones run ahead.
    let first = of(1) > 0.80;
    let ahead = if first {
        0.08 + 0.30 * of(2)
    } else {
        0.04 - 0.62 * of(2) * of(2)
    };
    let feet = 0.55 * b.rope.y;
    let long = 0.16 * b.up.w;
    Strand {
        ahead,
        aside: vec2((of(3) - 0.5) * 0.85, (of(4) - 0.5) * 0.60),
        one: vec2((of(5) - 0.5) * 2.0 * feet, (of(6) - 0.5) * 2.0 * long),
        other: vec2((of(7) - 0.5) * 2.0 * feet, (of(8) - 0.5) * 2.0 * long),
        thick: if first {
            0.35 + 0.3 * of(9)
        } else {
            0.45 + 1.0 * of(9)
        },
        own: vec3(of(10), of(11), of(12)),
    }
}

/// How much of a bundle is left at `s` along it: each tears at its own time and place, if
/// the rope leaves at all, and what is left are two threads that run out.
fn left(one: &Strand, b: &Burst, s: f32) -> f32 {
    if b.fall.w <= 0.0 {
        return 1.0;
    }
    let begins = 12.0 + 15.0 * one.own.y;
    let gap = step(begins, begins + 13.0, b.base.w);
    let at = (s - 0.34 - 0.32 * one.own.z) / (0.05 + 0.34 * gap);
    1.0 - gap * (-at * at).exp()
}

#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn rope_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 6)] wrap: &Sampler,
    #[spirv(storage_buffer, descriptor_set = 1, binding = 0)] axis: &[Vec4],
    #[spirv(uniform, descriptor_set = 2, binding = 0)] x: &Extra,
    #[spirv(position)] out_pos: &mut Vec4,
    out_off: &mut Vec4,
    out_mat: &mut Vec4,
    out_light: &mut Vec4,
) {
    let which = (instance / NEXT) as usize;
    let i = (instance % NEXT) as i32;
    let b = burst(x, which);
    let side = if vertex & 1 == 0 { -1.0 } else { 1.0 };
    let u = (vertex / 2) as f32 / x.finer.y;
    let seed = (b.rope.w * 50.0) as i32;
    let own = move |k: i32| hash(i, k, seed);
    // One in four is a broad soft sheet with threads of its own in it.
    // Fewer of these are left as it is drawn out.
    let sheet = i % 4 == 0 && hash(i, 12, seed) < 0.35 + 0.75 * b.fall.z;
    let long = if sheet {
        0.30 + 0.75 * own(1)
    } else {
        0.10 + 0.85 * own(1) * own(1)
    };
    // They fall into shorter ones.
    let long = long * mix(1.0, 0.30 + 0.55 * own(11), frayed(&b));
    // More of them where the rope is long: the feet have the ends of all.
    let mid = -0.05 + 1.10 * own(2);
    let k = hash(i, 9, seed) * STRANDS as f32;
    let strand = k as i32;
    let of = move |j: i32| hash(strand, j, seed + 7);
    let a = TAU * of(1);
    let bundle = vec2(a.cos(), a.sin()) * (0.10 + 0.78 * of(2).sqrt());
    let (a, r) = (TAU * own(3), 0.36 * own(4).sqrt() + 0.32 * own(5).powi(4));
    let th = Thread {
        from: mid - 0.5 * long,
        to: mid + 0.5 * long,
        bundle,
        own: vec2(a.cos(), a.sin()) * r,
        splay: 0.62 * own(6) * own(6) * step(0.25, 0.8, bundle.length()),
        strand: strand_of(strand, seed, &b),
    };
    let here = on_rope(look, axis, which, &b, &th, u, volume, wrap);
    let e = 0.004;
    let (one, two) = if u < 0.5 { (u, u + e) } else { (u - e, u) };
    let next = on_rope(look, axis, which, &b, &th, one + two - u, volume, wrap);
    let way = if u < 0.5 {
        next.p - here.p
    } else {
        here.p - next.p
    };
    let way = unit_or(way, b.up.truncate());
    let ends = runs_out(u);
    let grown = (here.thick / 7.0).max(0.4).sqrt();
    let wide = if sheet {
        here.thick * (0.10 + 0.13 * own(7))
    } else {
        (0.22 + 0.50 * own(7) * own(7)) * grown
    };
    let wide = wide * (0.25 + 0.75 * ends);
    let (pos, thin, far) = strip(look, x, here.p, way, wide, side);
    let q = here.p - look.eye.truncate();
    let open = 1.0 - (way.dot(q) / far) * (way.dot(q) / far);
    let deep = 1.0 / open.max(if sheet { 0.6 } else { 0.10 }).sqrt();
    let calm = if sheet {
        step(0.05, 0.4, open) * step(2.0, 5.0, far / (wide * REACH).max(1e-3))
    } else {
        1.0
    };
    let bright = here.glow * ends * thin * deep.min(2.2) * calm * mix(0.35, 1.5, own(8) * own(8));
    // Whole bundles are cooler than others.
    // And there are knots in them, and places where there is almost nothing.
    let s = within(mix(th.from, th.to, u));
    let w = th.strand.own;
    let t = b.base.w;
    let knots = 0.62
        + 0.42 * (17.0 * s + TAU * w.x + 0.10 * t).sin()
        + 0.38 * (31.0 * s + TAU * w.y - 0.07 * t).sin();
    let knots = mix(1.0, knots.max(0.06), step(5.0, 14.0, t)) * left(&th.strand, &b, s);
    let bright = bright * mix(0.14, 1.9, of(3) * of(3)) * knots;
    *out_pos = pos;
    *out_off = vec4(
        side * REACH,
        far,
        if sheet { 1.0 } else { 0.0 },
        own(10) * 40.0,
    );
    *out_mat = here.m.extend(u);
    // It comes out of the haze over the ground, not out of a cut.
    let high = (here.p.length() - look.star.x) / look.star.y;
    let bright = bright * step(-1.5, 5.0, high);
    *out_light = vec4(
        bright * if sheet { 0.52 } else { 0.95 },
        here.dense * ends * thin * calm * (0.3 + 0.7 * knots) * if sheet { 0.20 } else { 0.42 },
        frayed(&b),
        0.0,
    );
}

/// A place of a loop. `from`: its middle across and along the line between the ribbons,
/// and how far it leans. `arc`: half its span, its height, how much it is askew, and bent.
fn on_loop(b: &Burst, r: f32, scale: f32, from: Vec3, arc: Vec4, u: f32) -> Vec3 {
    let (up, along) = (b.up.truncate(), b.along.truncate());
    let across = up.cross(along);
    let (sn, cs) = ((0.5 * TAU * u).sin(), (0.5 * TAU * u).cos());
    let (x, y) = (
        from.x - arc.x * cs + from.z * sn,
        from.y + arc.z * cs + arc.w * 2.0 * sn * cs,
    );
    let g = b.base.truncate() + (along * y + across * x) * scale;
    g * ((r + (arc.y * sn - 0.6) * scale) / g.length())
}

/// The row of loops between the two ribbons. Each stands where the ribbons were when it was
/// filled from its feet: the low ones first, then higher and higher ones, and in the same
/// order they cool, and their gas rains down.
#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn arcade_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 6)] wrap: &Sampler,
    #[spirv(uniform, descriptor_set = 2, binding = 0)] x: &Extra,
    #[spirv(position)] out_pos: &mut Vec4,
    out_off: &mut Vec4,
    out_mat: &mut Vec4,
    out_light: &mut Vec4,
) {
    let b = burst(x, (instance / NEXT) as usize);
    let i = (instance % NEXT) as i32;
    let side = if vertex & 1 == 0 { -1.0 } else { 1.0 };
    let u = (vertex / 2) as f32 / x.finer.y;
    let seed = (b.rope.w * 50.0) as i32 + 500;
    // They stand in bundles.
    let bundle = (hash(i, 1, seed) * 34.0) as i32;
    let own = move |k: i32| hash(i, k, seed);
    let of = move |k: i32| hash(bundle, k, seed + 3);
    let up = b.up.truncate();
    let half = b.up.w;
    let (t, most, halfway) = (b.glow.y, b.glow.z, b.glow.w);
    *out_pos = vec4(0.0, 0.0, -1.0, 1.0);
    *out_off = Vec4::ZERO;
    *out_mat = Vec4::ZERO;
    *out_light = Vec4::ZERO;
    let sheet = i % 14 == 0;
    let y = (2.0 * of(1) - 1.0) * 0.88 * half + (own(2) + own(9) - 1.0) * 0.055 * half;
    let rank = within(0.04 + 0.92 * of(2) + 0.08 * (own(3) - 0.5));
    // The ribbons come here at that minute, as the host has it.
    let way = 0.78 * rank;
    let lit = halfway * way / (1.0 - way);
    let age = t - lit - 0.25 * halfway * of(6) - 1.5 * own(13);
    if age <= 0.0 {
        return;
    }
    let a = crate::fire::winding(&b, y, volume, wrap);
    let line = -0.42 * half * a.x;
    let reach = most * (0.09 + way) * (1.0 + 0.45 * a.y);
    // Neighbours are of a height, so that the row is a tunnel and not a town. A loop shrinks
    // a little as it cools.
    let high =
        reach * (1.0 - 0.14 * step(0.0, 25.0, age)) * (1.12 + 0.30 * a.z + 0.14 * (own(12) - 0.5));
    let lean = (of(4) - 0.5) * 0.7 * reach;
    let scale = look.star.y;
    let r = look.star.x;
    let from = vec3(line, y, lean);
    // The first ones are drawn askew, and later ones stand straighter.
    let askew = mix(1.45, 0.60, rank.sqrt());
    let askew = (askew + 0.7 * (of(9) - 0.5)) * mix(1.0, 0.6, rank) + 0.2 * (own(14) - 0.5);
    let bent = 0.45 * (of(10) - 0.5) + 0.25 * (own(15) - 0.5);
    let arc = vec4(reach, high, askew * reach, bent * reach);
    let e = 0.004;
    let p = on_loop(&b, r, scale, from, arc, u);
    let on = on_loop(&b, r, scale, from, arc, if u < 0.5 { u + e } else { u - e });
    let way = unit_or(if u < 0.5 { on - p } else { p - on }, up);
    let grown = (reach / 14.0).max(0.5).sqrt();
    let wide = if sheet {
        1.8 + 3.0 * own(7)
    } else {
        0.13 + 0.24 * own(7)
    } * grown
        * scale;
    // A loop that is only a few pixels long would flicker with any sharp edge.
    let px = look.size.w * (p - look.eye.truncate()).length();
    let soft = wide.max(1.3 * px * step(0.06, 0.30, px / (reach * scale)));
    let (pos, thin, far) = strip(look, x, p, way, soft, side);
    let thin = thin * wide / soft;
    // Each fills from its feet, glows, and cools: a long one takes longer.
    let from_foot = 1.0 - (2.0 * u - 1.0).abs();
    let fills = step(0.0, 2.2, age - 0.05 * reach * from_foot);
    let slow = (4.0 + 0.75 * reach) * (0.7 + 0.6 * of(5));
    let cools = (-age / slow).exp() * (1.0 + 1.1 * (-age / 3.0).exp());
    let strong = b.glow.x * mix(1.0, 0.45, rank);
    let q = p - look.eye.truncate();
    let open = 1.0 - (way.dot(q) / far) * (way.dot(q) / far);
    let deep = 1.0 / open.max(0.12).sqrt();
    // A broad one that is seen from its end, or turns sharply, would be a fan.
    let calm = if sheet { step(0.25, 0.75, open) } else { 1.0 };
    let bright = calm
        * strong
        * (fills * cools * (0.35 + 1.1 * of(7) * of(7)))
        * (0.55 + 1.1 * from_foot * from_foot)
        * thin
        * deep;
    let bright =
        bright * (1.0 + 0.8 * (-from_foot * reach / 5.0).exp()) * mix(0.35, 1.5, own(8) * own(8));
    *out_pos = pos;
    *out_off = vec4(
        side * REACH,
        far,
        if sheet { 1.0 } else { 0.0 },
        own(10) * 40.0,
    );
    *out_mat = vec4(
        own(11) * 30.0,
        bundle as f32 * 3.1,
        // Hot gas streams up at first, and later cool gas falls, at some 60 km/s.
        5.0 * from_foot - 0.30 * age + 0.80 * (age - 7.0).max(0.0),
        u,
    );
    let rains = b.after.z * step(0.4 * slow, 1.1 * slow, age);
    let sheet = if sheet { mix(0.30, 0.12, rains) } else { 1.0 };
    *out_light = vec4(bright * sheet, 0.0, rains, 1.0);
}

/// Where the piece is whose way begins at `first`, at a time from `from` to `to`.
fn on_way(ways: &[Vec4], first: usize, from: f32, to: f32, t: f32) -> Vec3 {
    let f = within((t - from) / (to - from)) * (FALLS - 1) as f32;
    let i = (f as usize).min(FALLS - 2);
    let (a, b) = (ways[first + i].truncate(), ways[first + i + 1].truncate());
    let c = ways[first + if i == 0 { 0 } else { i - 1 }].truncate();
    let d = ways[first + (i + 2).min(FALLS - 1)].truncate();
    let f = f - i as f32;
    let (f2, f3) = (f * f, f * f * f);
    let flat = a * 2.0 + (b - c) * f;
    (flat + (c * 2.0 - a * 5.0 + b * 4.0 - d) * f2 + (a * 3.0 - c - b * 3.0 + d) * f3) * 0.5
}

/// Pieces that fall back, each on the way that the host has worked out for it, with the
/// star's true pull. Where one lands the ground lights up.
#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn rain_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 1, binding = 1)] ways: &[Vec4],
    #[spirv(uniform, descriptor_set = 2, binding = 0)] x: &Extra,
    #[spirv(position)] out_pos: &mut Vec4,
    out_off: &mut Vec4,
    out_mat: &mut Vec4,
    out_light: &mut Vec4,
) {
    let which = (instance / NEXT) as usize;
    let i = (instance % NEXT) as usize;
    let b = burst(x, which);
    let side = if vertex & 1 == 0 { -1.0 } else { 1.0 };
    let u = (vertex / 2) as f32 / 11.0;
    let first = (which * x.finer.w as usize + i) * FALLS;
    let (size, light) = (ways[first].w, ways[first + 1].w);
    let (from, to) = (ways[first + 2].w, ways[first + 3].w);
    let t = b.base.w;
    *out_pos = vec4(0.0, 0.0, -1.0, 1.0);
    *out_off = Vec4::ZERO;
    *out_mat = Vec4::ZERO;
    *out_light = Vec4::ZERO;
    if t < from || t > to + 1.6 || to <= from {
        return;
    }
    let scale = look.star.y;
    let own = hash(i as i32, 3, 77);
    if t > to {
        // It has landed.
        let old = (t - to) / 1.6;
        let p = on_way(ways, first, from, to, to);
        let up = p * (1.0 / p.length());
        let aside = up.cross(unit_or(look.eye.truncate() - p, b.along.truncate()));
        let wide = (1.0 + 2.4 * old) * size * scale;
        let p = p + up * (0.5 * scale) + aside * ((2.0 * u - 1.0) * 2.4 * wide);
        let (pos, thin, far) = strip(look, x, p, aside, 0.8 * wide, side);
        let v = 2.0 * u - 1.0;
        let fade = (1.0 - old) * (1.0 - old) * (1.0 - v * v) * (1.0 - v * v) * b.fall.w.abs();
        *out_pos = pos;
        *out_off = vec4(side * REACH, far, 0.0, own * 40.0);
        *out_light = vec4(4.5 * light * fade * thin, 0.0, 0.0, 1.0);
        return;
    }
    let tail = 0.8 + 1.6 * own;
    let now = t - u * tail;
    let p = on_way(ways, first, from, to, now);
    let way = on_way(ways, first, from, to, now + 0.02) - on_way(ways, first, from, to, now - 0.02);
    let way = unit_or(way, p);
    // Round in front, and drawn out behind.
    let shape = (u * (1.0 - u) * (1.0 - u) * 6.75).max(0.0).sqrt();
    let (pos, thin, far) = strip(look, x, p, way, size * (0.10 + 0.90 * shape) * scale, side);
    // It comes out of the rope softly, and warms as it nears the ground.
    let high = (p.length() - look.star.x) / scale;
    let soft = step(0.0, 2.0, t - from) * shape * step(0.0, 0.01, now - from) * b.fall.w.abs();
    *out_pos = pos;
    *out_off = vec4(side * REACH, far, 0.0, own * 40.0);
    *out_mat = vec4(0.0, 0.0, now * 1.3 + own * 9.0, 0.5);
    *out_light = vec4(
        light * soft * thin * (0.30 + 1.3 * (-high.max(0.0) / 26.0).exp()),
        0.55 * soft * thin,
        0.0,
        2.0,
    );
}

/// Blades of gas that a place of ten Mm has.
pub const BLADES: u32 = 48;

/// Spicules: thin blades of gas that shoot up out of the net of the ground, lean, and sink
/// back within minutes. They stand in tufts. The host says where: two rows for a place,
/// its direction and how many there are, and how strong they are there. Where the second row
/// has a height, all of them are one jet that is so high at most, and how much of its time is
/// over. A height below nothing is for tufts that are seen from afar, along the edge only:
/// fewer, wider and higher ones that stay for longer.
#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn grass_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 3)] map: &Cube,
    #[spirv(descriptor_set = 0, binding = 6)] wrap: &Sampler,
    #[spirv(descriptor_set = 0, binding = 7)] smp: &Sampler,
    #[spirv(storage_buffer, descriptor_set = 1, binding = 0)] places: &[Vec4],
    #[spirv(uniform, descriptor_set = 2, binding = 0)] x: &Extra,
    #[spirv(position)] out_pos: &mut Vec4,
    out_off: &mut Vec4,
    out_mat: &mut Vec4,
    out_light: &mut Vec4,
) {
    let (cell, j) = ((instance / BLADES) as usize, (instance % BLADES) as i32);
    let one = places[2 * cell];
    let two = places[2 * cell + 1];
    *out_pos = vec4(0.0, 0.0, -1.0, 1.0);
    *out_off = Vec4::ZERO;
    *out_mat = Vec4::ZERO;
    *out_light = Vec4::ZERO;
    // The last ones come and go softly.
    let share = within(one.w - j as f32);
    if share <= 0.0 {
        return;
    }
    let side = if vertex & 1 == 0 { -1.0 } else { 1.0 };
    let u = (vertex / 2) as f32 / 5.0;
    let id = two.y as i32;
    let tuft = j % 7;
    let own = move |k: i32| hash(id, j + 64 * k, 5);
    let of = move |k: i32| hash(id, tuft + 64 * k, 6);
    let (r, scale, t) = (look.star.x, look.star.y, look.when.x);
    let n = one.truncate();
    let e = unit_or(vec3(-n.y, n.x, 0.0), Vec3::X);
    let f = n.cross(e);
    let (a, far) = (TAU * own(1), 1.5 * own(2).sqrt());
    let out = e * a.cos() + f * a.sin();
    let mid = e * ((of(1) - 0.5) * 11.0) + f * ((of(2) - 0.5) * 11.0);
    let (jet, afar) = (two.z > 0.0, two.z < 0.0);
    // The threads of a jet come out of one place.
    let place = if jet {
        out * (1.5 * far)
    } else {
        mid + out * far
    };
    let foot = (n * r + place * scale).normalize();
    let strong = step(
        -0.7,
        1.4,
        crate::extreme::filtered_at(look, foot, map, smp, 1.0),
    );
    let life = 3.0 + 5.0 * own(3);
    let life = if afar { 3.0 * life } else { life };
    let age = t / life + own(4);
    let round = age.floor();
    let age = age - round;
    let high = 2.2 + 7.5 * hash(id + round as i32, j, 9).powi(2);
    let high = if afar { 1.75 * high } else { high };
    let high = high * (0.35 + 0.95 * strong) * 4.0 * age * (1.0 - age);
    // Thrown up and down again, one thread after the other and not all as high.
    let since = within(1.3 * two.w - 0.3 * own(7));
    let (high, age) = if jet {
        let much = 0.55 + 0.45 * own(8).sqrt();
        (two.z * much * 4.0 * since * (1.0 - since), since)
    } else {
        (high, age)
    };
    let sway = four(
        volume,
        wrap,
        foot * (r / (24.0 * scale)) + Vec3::splat(0.04 * t),
    )
    .truncate();
    let lean = out * (0.12 + 0.30 * far / 1.5) + sway * 0.45;
    // A jet leans as a whole, and keeps together.
    let to = TAU * hash(id, 0, 6);
    let slant = (e * to.cos() + f * to.sin()) * (0.75 * hash(id, 1, 6));
    let lean = if jet { slant + out * 0.07 } else { lean };
    let lean = lean - n * lean.dot(n);
    let up = u * high;
    let p = foot * (r + (up - 0.15) * scale) + lean * (up * (0.6 + 0.4 * u) * scale);
    let way = unit_or(foot + lean * (0.6 + 0.8 * u), foot);
    let wide = (0.10 + 0.17 * own(5)) * (1.0 - 0.75 * u) * scale;
    // From afar a few stand for all.
    let wide = wide * if jet { 2.6 } else { 1.0 + two.w };
    let (pos, thin, away) = strip(look, x, p, way, wide, side);
    let first = 1.0 + 2.2 * (1.0 - step(0.0, 0.22, age));
    // They come out of the ground without an edge.
    let first = first * within(5.0 * u);
    let bright = (0.25 + 1.3 * own(6) * own(6) + 0.6 * strong)
        * first
        * (1.0 - u * if jet { u } else { 1.0 })
        * (1.0 - 0.45 * u)
        * share
        * two.x
        * thin
        * if jet { 1.6 } else { 1.0 };
    *out_pos = pos;
    *out_off = vec4(side * REACH, away, 0.0, 0.0);
    // Before the ground they are faint: one looks down on them.
    let above = foot.dot(unit_or(look.eye.truncate() - p, foot));
    let seen = 1.0 - 0.75 * step(0.10, 0.45, above);
    *out_light = vec4(
        1.35 * bright * seen,
        0.50 * share * two.x * thin * (1.0 - u) * within(5.0 * u) * seen,
        0.0,
        1.0,
    );
}

#[spirv(fragment)]
#[allow(clippy::too_many_arguments)]
pub fn thread_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 6)] wrap: &Sampler,
    #[spirv(uniform, descriptor_set = 2, binding = 0)] x: &Extra,
    off: Vec4,
    mat: Vec4,
    light: Vec4,
    out: &mut Vec4,
) {
    let v = off.x;
    let edge = (-REACH * REACH).exp();
    let mut shape = ((-v * v).exp() - edge).max(0.0);
    let mut lump = 1.0;
    if light.w > 1.5 {
        // Clumps, that a stream of them shares.
        let a = four(volume, wrap, vec3(off.w * 0.02, mat.z, 0.9 * v));
        let c = four(volume, wrap, vec3(1.7 * v + off.w, mat.z * 2.7, 3.0));
        lump = (0.45 + 1.3 * a.x + 1.0 * c.y).max(0.0);
        lump = lump * lump * 1.8;
    } else if light.w < 0.5 {
        // Lumps that neighbours share, with dark gaps between them.
        let a = four(
            volume,
            wrap,
            mat.truncate() * vec3(1.0, 1.0, 1.25) + Vec3::splat(2.0),
        );
        let c = four(
            volume,
            wrap,
            mat.truncate() * vec3(3.4, 3.4, 2.6) + Vec3::splat(8.0),
        );
        let e = four(volume, wrap, vec3(off.w, mat.z * 5.5, 1.7));
        lump = (0.36 + 1.45 * a.x + 0.90 * c.y + 0.50 * e.x).max(0.03);
        lump = lump * lump * 1.7;
        // Later it is in tatters: bright shreds with nothing between them.
        if light.z > 0.0 {
            let f = four(
                volume,
                wrap,
                vec3(mat.x * 5.2, mat.y * 5.2, mat.z * 5.0 + 6.0),
            );
            let shred = (0.30 + 2.0 * f.y + 0.9 * c.x).max(0.0);
            lump = mix(
                lump,
                (0.45 * lump + 0.95) * shred * shred.min(1.5),
                0.85 * light.z,
            );
        }
    } else if mat.w > 0.0 {
        let e = four(volume, wrap, vec3(mat.x, mat.z, mat.y));
        lump = (0.9 + 0.7 * e.x).max(0.1);
        if light.z > 0.0 {
            // Clumps with little between them.
            let c = four(volume, wrap, vec3(mat.x + 3.0, 2.3 * mat.z, 0.31 * mat.y));
            let clump = step(0.02, 0.55, 0.7 * e.y + 0.8 * c.x);
            lump = mix(lump, 0.10 + 3.4 * clump, light.z);
        }
    }
    if off.z > 0.5 {
        // Threads within a sheet, that run along it and bend.
        let w = off.w + v * 2.4;
        let a = four(volume, wrap, vec3(w, mat.z * 1.1, off.w * 0.37));
        let c = four(
            volume,
            wrap,
            vec3(w * 2.7 + 0.8 * a.y, mat.z * 1.6, off.w * 0.61 + 4.0),
        );
        let soft = 1.0 - v * v / (REACH * REACH);
        let fine = (0.16 + 0.80 * (0.35 + a.x).max(0.0) + 1.1 * (0.15 + c.x).max(0.0)).min(2.2);
        shape = soft * soft * fine;
    }
    let s = sight(look, vec4(at.x + x.lens.x, at.y + x.lens.y, at.z, at.w));
    // Behind the edge of the disc nothing is seen, and the edge is smooth.
    let mut open = 1.0;
    // (A line that looks up from the ground meets the star only behind the eye.)
    if s.along > 0.0 && off.y >= s.along {
        open = within((s.miss - look.star.x) / (s.pixel * s.along).max(1e-6) + 0.5);
    }
    // Before the ground it hides more than it gives.
    let before =
        (1.0 - step(
            look.star.x - 16.0 * look.star.y,
            look.star.x + 2.0 * look.star.y,
            s.miss,
        )) * step(0.0, 1.0, s.along);
    // Cool gas is dark there, and only what is hot shines.
    let cool = light.w < 0.5 || light.w > 1.5;
    let give = if cool {
        0.10 + 0.50 * step(0.7, 3.0, light.x)
    } else {
        1.0
    };
    let bright = light.x * shape * lump * open * mix(1.0, give, before);
    let hides = (light.y
        * shape
        * lump.min(1.4)
        * mix(
            0.35,
            if off.z > 0.5 {
                2.6
            } else if cool {
                0.45
            } else {
                1.0
            },
            before,
        ))
    .min(0.94)
        * open;
    *out = (ember(bright) * (look.shown.x * look.shown.z)).extend(hides * look.shown.z);
}
