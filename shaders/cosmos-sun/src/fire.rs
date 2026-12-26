//! The ground of the grade "Extreme" as a source of light. What a filter shows is
//! told as a power of e, and only the camera turns the light into a colour: ember red
//! where it is weak, then orange, gold and white, as the channel of helium at 304 A is
//! shown (AIA on SDO). So the brightest places are white because there is much light.
//!
//! The pattern boils at every size: each size of it is carried along by a slow flow for
//! a while, and is new when it is not seen.

use crate::extreme::{Burst, Extra, BURSTS};
use crate::paint::sweep;
use crate::shape::{hash, step};
use crate::{four, grains, mix, within, Dark, Flat, Hit, Look, Volume, AGE};
use spirv_std::glam::{vec3, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::Sampler;

/// Light of a usual quiet place, as a power of e. The dark is dark, as in the real pictures,
/// or nothing that burns would stand out.
pub const GROUND: f32 = -1.80;

/// Red of one unit of light.
const RED: f32 = 2.6;

/// Light of one unit as the camera gets it, before it is turned into a colour.
pub fn ember(x: f32) -> Vec3 {
    // Always the same hue: what is dimmed by gas before it is then as red as what is
    // weak itself. [`gild`] makes gold of much light.
    vec3(RED, 0.09, 0.004) * x
}

/// What much of that light looks like, `exposure` times as bright: gold, and with blue from
/// more still. Only the Sun does this, near and far: elsewhere bright red stays red. Light
/// that has more green already keeps it.
pub fn gild(c: Vec3, exposure: f32) -> Vec3 {
    let red = c.x.max(1e-4);
    let x = red / (RED * exposure.max(1e-6));
    let gold = red * (0.012 + 0.092 * x.powf(1.05)).min(0.52);
    vec3(c.x, c.y.max(gold), c.z.max(gold * (0.010 * x).min(0.4)))
}

/// How far from nothing `x` is, for the ridges of a pattern `wave` wide. Its kink is as
/// round as a pixel of width `px` can show: a sharper one flickers when the camera moves.
pub fn ridge(x: f32, px: f32, wave: f32) -> f32 {
    let soft = 0.55 * px / wave;
    (x * x + soft * soft).sqrt()
}

/// Noise that boils: `wave` Mm wide, another one after `life` minutes, carried `push`
/// widths meanwhile.
#[allow(clippy::too_many_arguments)]
pub fn boil(
    p: Vec3,
    n: Vec3,
    t: f32,
    wave: f32,
    life: f32,
    push: f32,
    kind: i32,
    volume: &Volume,
    wrap: &Sampler,
) -> Vec4 {
    let to = 1.0 / wave;
    let v = four(
        volume,
        wrap,
        p * (0.42 * to) + Vec3::splat(3.0 * kind as f32),
    )
    .truncate();
    let v = v - n * v.dot(n);
    let mut sum = Vec4::ZERO;
    let mut k = 0;
    while k < 2 {
        let age = t / life + 0.5 * k as f32;
        let round = age.floor();
        let old = age - round;
        // After the last one comes the first again.
        let i = round as i32;
        // (A card may divide a little too low.)
        let many = (AGE / life + 0.5) as i32;
        let i = if i >= many { i - many } else { i };
        let own = vec3(
            hash(i, k, 31 + kind),
            hash(i, k, 41 + kind),
            hash(i, k, 51 + kind),
        ) * 32.0;
        k += 1;
        let q = p * to - v * ((old - 0.5) * push) + own;
        sum += four(volume, wrap, q) * (core::f32::consts::PI * old).sin();
    }
    sum
}

/// How the line winds along which a burst stands: `y` Mm along it from its middle. In x how
/// far to the side it is, over 0.42 of its half length, and three numbers more.
pub fn winding(b: &Burst, y: f32, volume: &Volume, wrap: &Sampler) -> Vec4 {
    four(
        volume,
        wrap,
        b.along.truncate() * (y / 46.0) + Vec3::splat(b.rope.w),
    )
}

/// What a flare does around its ribbons: how much light at `d` Mm from its middle.
fn around(b: &Burst, d: Vec3, strong: f32, map_says: f32, c: &Vec4) -> f32 {
    let half = b.up.w;
    let along = b.along.truncate();
    // What is bright around it is heated too, and keeps its pattern.
    let near = (-d.dot(d) / (2.4 * half * half)).exp();
    let near = near * (1.0 - step(2.0 * half, 2.9 * half, d.length()));
    let heated =
        1.7 * near * (GROUND + map_says.min(3.0)).exp() * step(0.4, 1.8, map_says + 0.4 * c.y);
    // Where the legs of the rope stand the ground is as hot as they are.
    let across = d.dot(b.up.truncate().cross(along));
    let y = d.dot(along);
    let foot = |y: f32| (-(y * y + across * across) / (22.0 + 0.012 * half * half)).exp();
    let feet = 1.8 * b.fall.w.abs() * (foot(y - half) + foot(y + half));
    strong * (heated + feet * (0.75 + 0.6 * c.x + 0.5 * c.w).max(0.1))
}

/// What a flare or an eruption does to the ground, as a power of e, and the light it adds.
/// Before it, small places along the line where the field turns over light up one after the
/// other. Then come two bright ribbons that run apart from that line, a flash between them,
/// and a wave that runs over the surface. Afterwards it is a little darker around it.
#[allow(clippy::too_many_arguments)]
pub fn blown(
    b: &Burst,
    p: Vec3,
    scale: f32,
    px: f32,
    map_says: f32,
    volume: &Volume,
    wrap: &Sampler,
) -> (f32, f32) {
    if b.after.w <= 0.0 {
        return (0.0, 0.0);
    }
    // Its own minutes.
    let t = b.base.w;
    let d = (p - b.base.truncate()) * (1.0 / scale);
    let far = d.length();
    let mut lift = 0.0;
    let mut light = 0.0;
    // The wave.
    let front = b.fall.x;
    // Its front is up to 0.57 of the way further out, so no circle cuts it off.
    if b.fall.y > 0.0 && far < 1.6 * front + 110.0 {
        let torn = four(volume, wrap, d * (1.0 / 120.0) + Vec3::splat(b.rope.w));
        // Ragged: further here than there, and in places not there at all.
        let way = four(
            volume,
            wrap,
            d * (0.9 / far.max(1.0)) + Vec3::splat(3.0 + b.rope.w),
        );
        let fine = four(volume, wrap, d * (1.0 / 34.0) + Vec3::splat(b.rope.w));
        let x = far - front * (1.0 + 0.45 * way.x + 0.12 * torn.x) - 9.0 * fine.x;
        let before = (-(x * x) / if x > 0.0 { 160.0 } else { 1100.0 }).exp();
        let before =
            before * step(-0.25, 0.55, way.y + 0.6 * torn.y) * (0.75 + 0.9 * fine.y).max(0.0);
        let behind = 1.0 - step(-160.0, 10.0, x);
        lift += b.fall.y * (0.75 * before - 0.30 * (1.0 - behind) * step(-520.0, -160.0, x));
    }
    let (along, up) = (b.along.truncate(), b.up.truncate());
    let side = up.cross(along);
    let (x, y) = (d.dot(side), d.dot(along));
    let (half, apart, strong) = (b.up.w, b.rope.y, b.rope.z);
    let (dim, gathers) = (b.after.x, b.after.y);
    // The field has opened, or is lower than before: less hot gas hangs over the ground.
    let wide = 1.5 * half + 2.2 * b.glow.z;
    if dim > 0.0 && far < 1.7 * wide {
        let torn = four(volume, wrap, d * (1.0 / 60.0) + Vec3::splat(b.rope.w + 2.0));
        let edge = 1.0 - step(0.45, 1.20, far / wide + 0.40 * torn.x);
        let row = (-(x * x) / (apart * apart + 60.0) - (y * y) / (half * half)).exp();
        lift -= dim * edge * (1.0 - 0.8 * row) * (0.75 + 0.6 * torn.y).max(0.0);
    }
    if gathers > 0.0 && far < 1.6 * half + 14.0 {
        let a = four(volume, wrap, d * (1.0 / 26.0) + Vec3::splat(b.rope.w));
        let q = vec3(y * 0.15, 0.24 * t, b.rope.w);
        let c = four(volume, wrap, q);
        let f = four(volume, wrap, vec3(q.x * 2.9, 0.55 * t, b.rope.w + 6.0));
        let x = x + 0.30 * half * a.x - 3.4 * c.y;
        let ends = 1.0 - step(0.70, 1.20, (y / half + 0.25 * a.z).abs());
        let spark = step(0.12, 0.85, c.x + 0.45 * f.x);
        let line = (-(x * x) / (5.0 + px * px)).exp() * (5.0 / (5.0 + px * px)).sqrt();
        light += gathers * ends * line * (0.10 + 2.6 * spark * (0.8 + 0.7 * f.y).max(0.1));
    }
    // The ground is hot sooner than the loops over it, and stays so for longer. Later
    // the loops outshine it.
    let strong = strong.max(0.0).powf(0.65) * (1.0 - 0.5 * step(8.0, 32.0, b.glow.y));
    // Nothing of it is seen further away than this, and most of the ground is.
    if strong > 0.0 && far < 2.9 * half + 12.0 {
        let own = b.rope.w;
        let c = four(volume, wrap, d * (1.0 / 12.0) + Vec3::splat(own + 0.01 * t));
        light += around(b, d, strong, map_says, &c);
    }
    let (long, aside) = (2.1 * half, 0.45 * half + 3.1 * apart + 24.0 + 3.0 * px);
    if strong > 0.0 && y.abs() < long && x.abs() < aside {
        let own = b.rope.w;
        let c = four(volume, wrap, d * (1.0 / 12.0) + Vec3::splat(own + 0.01 * t));
        // Not straight: the line itself winds, for the loops over it too, and light sits on
        // some parts of it more.
        let a = winding(b, y, volume, wrap);
        let x = x + 0.42 * half * a.x + 2.2 * c.x;
        // Threads lead away from the line, each as far as it likes.
        let bend = y + 0.30 * x * a.z + 1.1 * c.y;
        let thin = four(volume, wrap, vec3(bend / 1.8, x / 18.0 + 0.03 * t, own));
        let thick = four(
            volume,
            wrap,
            vec3(bend / 6.5, x / 24.0 + 0.03 * t, own + 5.0),
        );
        // What is finer than a pixel of `px` Mm would flicker.
        let thin = thin * (1.0 - step(0.5, 1.8, px));
        let thick = thick * (1.0 - step(1.8, 6.5, px));
        let c = c * (1.0 - 0.7 * step(3.0, 12.0, px));
        let streak = 0.6 * thin.x + 0.5 * thick.x;
        let part = step(-0.55, 0.35, thick.z + 0.7 * a.w + 0.25);
        // The ribbons themselves wind slowly, or they would be drawn in curls.
        let reach = apart * (1.0 + 0.45 * a.y) * (0.72 + 0.28 * step(-0.45, 0.45, a.w))
            + 0.06 * apart * thick.y
            + 0.8 * thin.y
            + 1.4 * c.w;
        let off = x.abs() - reach;
        let ends = 1.0 - step(0.90, 1.70, (y / half).abs() + 0.35 * thick.z);
        // Two ribbons: sharp where they run ahead, and soft behind.
        // Narrow, so that what is between them is to be seen.
        let narrow = 1.0 + 0.050 * apart;
        let wide = (narrow * narrow + 0.8 * px * px).sqrt();
        let z = off / (wide * if off > 0.0 { 0.8 } else { 1.5 });
        let ribbon = (-z * z).exp() * narrow / wide;
        let beads = (0.75 + 0.45 * streak + 0.6 * c.x + 0.3 * a.w).max(0.05);
        let out = (-off.max(0.0) / (3.0 + 0.30 * apart)).exp() * (streak - 0.10).max(0.0);
        // Between them the ground is only as hot as the feet of the loops, with dark lanes.
        let lanes = (0.30 + 0.6 * streak + 0.7 * c.z).max(0.03);
        let inside = 1.0 - step(-1.5 - 0.5 * px, 1.0 + 0.5 * px, off);
        light += strong
            * ends
            * ((0.25 + 0.75 * part) * 80.0 * ribbon * beads * beads.sqrt()
                + 2.0 * inside * lanes
                + 2.5 * out);
    }
    (lift, light)
}

/// The light of a place on the ground through the filter, 1 for what is usual.
#[allow(clippy::too_many_arguments)]
pub fn burning(
    look: &Look,
    x: &Extra,
    h: &Hit,
    dir: Vec3,
    dark: &Dark,
    map_says: f32,
    volume: &Volume,
    grain: &Flat,
    wrap: &Sampler,
) -> f32 {
    let scale = look.star.y;
    let t = look.when.x;
    let p = h.p * (1.0 / scale);
    // Mm in a pixel: across, and how much of a slant to give in to.
    let px = h.px / scale;
    let wide = px / h.mu.max(0.05).powf(0.7);
    let quiet = 1.0 - dark.fringe.max(dark.middle);

    // What the map knows. The camera takes more in where the eye is close to the ground: by
    // its height and not by the size of a pixel, or a finer screen would be a brighter one.
    let close = 1.0 - step(40.0, 240.0, look.size.z / scale);
    let mut l = GROUND + map_says + 0.15 * map_says.min(0.8) + 1.40 * close;
    let mut heat = 0.0;
    let bent = if wide < 0.34 {
        p + boil(p, h.n, t, 17.0, 9.0, 0.6, 0, volume, wrap).truncate() * 3.0
    } else {
        p
    };
    // Closer by than the map is fine: bright ridges that fold over each other, dark pits
    // between them.
    let see = 1.0 - step(0.07, 0.30, wide);
    let mut folds = Vec4::ZERO;
    if see > 0.0 {
        folds = boil(bent, h.n, t, 6.0, 5.0, 0.9, 1, volume, wrap);
        let top = 1.0 - 2.6 * ridge(folds.x, wide, 6.0);
        l += see * (0.45 * top + 0.40 * folds.y - 0.14);
    }
    let see = 1.0 - step(0.07, 0.34, wide);
    if see > 0.0 {
        let fine = boil(
            bent + folds.truncate() * 1.6,
            h.n,
            t,
            2.3,
            3.0,
            1.0,
            2,
            volume,
            wrap,
        );
        let top = 1.0 - 2.6 * ridge(fine.x, wide, 2.3);
        l += see * (0.44 * top + 0.40 * fine.y - 0.12);
    }
    // Grains: hot tops that well up, and lanes where cool gas sinks. What rises stands
    // higher, so close by one sees the side of it that faces the eye.
    if h.px < 1.6 * look.star.z && quiet > 0.0 {
        let near = 1.0 - step(0.14, 0.55, wide);
        let toward = dir - h.n * dir.dot(h.n);
        let bend = four(volume, wrap, h.p * (0.30 / look.star.z)).truncate();
        let rise = 0.17 * look.star.z;
        let at = |p: Vec3| Hit {
            p,
            n: h.n,
            mu: h.mu,
            away: h.away,
            px: h.px,
            dx: h.dx,
            dy: h.dy,
        };
        // They stand up from the lanes: one looks for the first that is in the way.
        let mut spot = h.p;

        if near > 0.0 && h.mu < 0.9 {
            let tall = 0.40 * look.star.z * near;
            let slant = toward * (1.0 / h.mu.max(0.22));
            let (mut before, mut was) = (1.0f32, 1.0f32);
            let mut k = 0;
            while k < 8 {
                let z = 1.0 - k as f32 / 7.0;
                let q = h.p - slant * (z * tall);
                let one = grains(look, &at(q), bend, grain, wrap);
                let over = z - step(-0.9, 0.9, one);
                if over <= 0.0 || k == 7 {
                    let part = within(before / (before - over).max(1e-3));
                    spot = h.p - slant * (mix(was, z, part) * tall);
                    k = 8;
                }
                before = over;
                was = z;

                k += 1;
            }
        }
        let g = if near > 0.0 {
            grains(look, &at(spot), bend, grain, wrap)
        } else {
            grains(look, h, bend, grain, wrap)
        };
        let back = Hit {
            p: spot + toward * rise,
            n: h.n,
            mu: h.mu,
            away: h.away,
            px: h.px,
            dx: h.dx,
            dy: h.dy,
        };
        let g2 = grains(look, &back, bend, grain, wrap);
        let wall = (g - g2).max(-1.2).min(1.2);
        let g = g * (0.62 + 0.38 * h.mu) + 0.55 * wall * (1.0 - h.mu);
        l = mix(l, 0.60 * l, near);
        l += quiet * mix(0.30 * (1.0 - step(0.12, 0.42, wide)), 0.86, near) * g;
    }
    // Small flashes in the net, each a minute or two, much brighter than what is around.
    let net = step(-0.2, 1.3, map_says);
    let see = 1.0 - step(1.6, 5.0, wide);
    if see > 0.0 && net > 0.0 {
        let a = four(volume, wrap, p * 0.16 + h.n * sweep(t, 6.2, 0.34));
        let b = four(
            volume,
            wrap,
            p * 0.55 - h.n * sweep(t, 1.8, 0.55) + Vec3::splat(4.0),
        );
        let fine = 1.0 - step(0.5, 1.5, wide);
        let one = step(0.62, 1.10, a.y + 0.42 * fine * b.x) * mix(1.0, 0.35, step(0.8, 2.4, wide));
        heat += (0.6 + 1.6 * close) * one * one * net * see;
    }
    // A breath of five minutes goes through it.
    let wave = four(volume, wrap, p * (1.0 / 24.0)).w;
    l += 0.04 * (core::f32::consts::TAU * t / 5.0 + 9.0 * wave).sin();

    l = mix(l, -0.95 + 0.34 * dark.threads + 0.25 * folds.y, dark.fringe);
    l = mix(l, -2.7 + 0.30 * folds.x, dark.middle);
    let mut k = 0;
    while k < BURSTS {
        let (lift, light) = blown(&x.bursts[k], h.p, scale, px, map_says, volume, wrap);
        l += lift;
        heat += light * (1.0 - 0.75 * dark.middle.max(0.8 * dark.fringe));
        k += 1;
    }
    // Thin hot gas lies over all of it: more of it towards the edge.
    let edge = 1.0 / (h.mu + 0.22);
    let body = (0.05 + 1.02 * l).max(-3.0).min(3.2).exp();
    body * (0.90 + 0.10 * edge) + 0.014 * edge + heat * (0.75 + 0.25 * within(h.mu * 2.0))
}
