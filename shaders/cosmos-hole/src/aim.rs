//! Where a hole that spins shows a place: a ray is sent out, it passes the place by
//! some way, and is aimed better. The shaders and the host both include this file.

use super::kerr::{Point, Spin, Walk, turned};
#[allow(unused_imports)]
use super::{Float, R, V};

/// How a ray passes a place.
#[derive(Clone, Copy)]
pub struct Pass {
    /// From the place to the ray where it is closest.
    pub by: V,
    /// How fast 1/r and the direction of the ray change there, the latter turned to
    /// Boyer and Lindquist's azimuth. Not a whole `Point`: naga takes no struct in a
    /// struct that Rust has packed closer than it would.
    pub w: R,
    pub m: V,
    /// When the light was there, by `clocks` of `pass`.
    pub when: R,
}

/// Follows a ray to where it is closest to `to`, a place r n. `home`:
/// `Spin::dragged` at the eye. `clocks` as for `Walk::when`. `within`: it is not
/// looked for farther off than this. If it does not come so near, `by` is that long.
/// `after`: nor before the ray has gone so far around the hole.
#[allow(clippy::too_many_arguments)]
pub fn pass(
    spin: &Spin,
    mut walk: Walk,
    to: V,
    home: R,
    clocks: (R, R),
    within: R,
    after: R,
) -> Pass {
    let a = spin.a;
    let turn = walk.ray.k.max(0.0).sqrt();
    let mut gone = 0.0;
    let r = to.length();
    let least = 1.0 / r;
    let place = |walk: &Walk, p: &Point, way: R| {
        let n = turned(p.n, walk.swing(spin, p, way, home));
        n * (1.0 / p.u.max(1e-6))
    };
    // The best piece of the way so far: where it began, how long it was, which part
    // of it, and its direction.
    let mut from = walk.at;
    let (mut from_way, mut from_least) = (walk.way, walk.least);
    let mut long = 0.0;
    let mut t = 0.0;
    let mut near = within;
    let mut met = false;
    let mut k = 0;
    while k < 90 {
        k += 1;
        let at = walk.at;
        let past = at.w < 0.0 && at.u < 0.6 * least;
        if (at.u >= walk.end && at.w > 0.0) || past || at.u <= 0.002 {
            break;
        }
        let h = walk.ray.stride(at.u, at.w) * walk.fine;
        let way = walk.way;
        let before = walk.least;
        walk.at = walk.ray.step(a, way, at, h);
        // It cannot be nearer to the place than its radius is to the place's.
        let (r1, r2) = (1.0 / at.u, 1.0 / walk.at.u.max(1e-6));
        let close = r1.min(r2) - r < near && r - r1.max(r2) < near;
        gone += h * turn;
        if close && gone > after {
            let last = place(&walk, &at, way);
            let own = place(&walk, &walk.at, way) - last;
            let part = ((to - last).dot(own) / own.dot(own).max(1e-12))
                .max(0.0)
                .min(1.0);
            let far = (last + own * part - to).length();
            if far < near {
                near = far;
                met = true;
                from = at;
                from_way = way;
                from_least = before;
                long = h;
                t = part;
            }
        }
        if walk.at.w < 0.0 && way > 0.0 {
            walk.least = walk.at.u;
            walk.way = -1.0;
        }
    }
    if !met {
        return Pass {
            by: V::new(within, 0.0, 0.0),
            w: 0.0,
            m: V::ZERO,
            when: 0.0,
        };
    }
    // The way is bent between the ends of the step, and far out a step is long: go to
    // that part of it, and on from there by its speed to where it is really closest.
    (walk.way, walk.least) = (from_way, from_least);
    let mut p = from;
    let mut x = V::ZERO;
    let mut swing = 0.0;
    let mut k = 0;
    while k < 5 {
        k += 1;
        p = walk.ray.step(a, from_way, from, t * long);
        swing = walk.swing(spin, &p, from_way, home);
        let far = 1.0 / p.u.max(1e-6);
        x = turned(p.n, swing) * far;
        let speed = turned(p.m, swing) * far - turned(p.n, swing) * (p.w * far * far);
        t += (to - x).dot(speed) / (speed.dot(speed) * long).max(1e-12);
        t = t.max(-0.5).min(1.5);
    }
    let when = walk.when(spin, &p, from_way, clocks);
    Pass {
        by: x - to,
        w: p.w,
        m: turned(p.m, swing),
        when,
    }
}

/// How to change the two numbers that aim a ray so that it meets the place: `x` and
/// `y` are how much `by` changes with each. Also how much of a surface across the
/// ray is met by a unit of both, and how far off it stays however it is aimed: that
/// is much if it ends before it is there.
pub fn better(by: V, x: V, y: V) -> (R, R, R, R) {
    let (a, b, c) = (x.dot(x), x.dot(y), y.dot(y));
    let det = (a * c - b * b).max(1e-20);
    let (p, q) = (by.dot(x), by.dot(y));
    let (s, t) = ((b * q - c * p) / det, (b * p - a * q) / det);
    (s, t, det.sqrt(), (by + x * s + y * t).length())
}
