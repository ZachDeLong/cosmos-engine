//! The asteroid belt on the card (ADR-051, research/notes/orbit-kernel.md).
//!
//! [`cosmos_reference::belt`] says how it works, and the kernel here follows it
//! line by line: an asteroid is seven words, six for its orbit about the Sun or
//! for place and speed from a body it goes about, and one that says which. The
//! last bits differ from the CPU's, because the card rounds divisions and square
//! roots its own way.
//!
//! A step reads nothing but the state and one row for each planet, so it does
//! not matter how steps are put together in dispatches.

// `!(x < y)` also turns away a NaN, and kernels clamp by hand. A kernel's
// variable needs a value before its branches give it one.
#![allow(clippy::neg_cmp_op_on_partial_ord, clippy::manual_clamp)]
#![allow(unused_assignments, clippy::too_many_arguments)]

use crate::compact::{copy, fill};
use crate::context::Client;
use crate::replay_kernel::{WORD_CUBE, mix_a, mix_b};
use crate::wh::{arg, read_u32, upload_f32, upload_u32};
use cosmos_reference::belt::{Asteroid, Heavies, Push, Turn, faster, in_suns, moment};
use cosmos_reference::moons::{Ended, Moon};
use cosmos_reference::whole::MOST_PULL;
use cubecl::bytes::Bytes;
use cubecl::prelude::*;
use cubecl::server::Handle;
use std::time::Instant;

/// Words of an asteroid.
pub const WORDS: usize = 7;
/// Asteroids in one buffer. One dispatch takes at most 65,535 × [`CUBE`].
pub const CHUNK: usize = 8_000_000;
const CUBE: u32 = 128;
/// Floats before the bodies of a moment, and for each body.
const HEAD: usize = 4;
const BODY: usize = 12;
/// No body.
const NONE: u32 = 99;
/// Floats of a camera, and where the bodies start in it.
const CAM: usize = 116;
const SHOWN: usize = 28;
/// And where [`Stand::sizes`] is.
const SIZES: usize = SHOWN + 6 * MOST_PULL;
const _: () = assert!(CAM >= SIZES + 2 && SIZES == 112);
/// Units of light an asteroid adds, spread over its four nearest pixels.
pub const UNITS: u32 = 16;

const PI: f32 = std::f32::consts::PI;
/// Radians in 2⁻³² turns, and back.
const TURN: f32 = (std::f64::consts::TAU / 4_294_967_296.0) as f32;
const TURNS: f32 = (4_294_967_296.0 / std::f64::consts::TAU) as f32;
const ONE_AL: f32 = 1.0 / 268_435_456.0;
const ONE_HK: f32 = 1.0 / 1_073_741_824.0;

// ---------------------------------------------------------------- vectors

#[derive(CubeType, Clone, Copy)]
struct V {
    x: f32,
    y: f32,
    z: f32,
}

#[cube]
fn dot(a: &V, b: &V) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

/// a + b s
#[cube]
fn plus(a: &V, b: &V, s: f32) -> V {
    V {
        x: a.x + b.x * s,
        y: a.y + b.y * s,
        z: a.z + b.z * s,
    }
}

#[cube]
fn minus(a: &V, b: &V) -> V {
    V {
        x: a.x - b.x,
        y: a.y - b.y,
        z: a.z - b.z,
    }
}

#[cube]
fn times(a: &V, s: f32) -> V {
    V {
        x: a.x * s,
        y: a.y * s,
        z: a.z * s,
    }
}

#[cube]
fn at(rows: &[f32], i: u32) -> V {
    V {
        x: rows[i as usize],
        y: rows[(i + 1u32) as usize],
        z: rows[(i + 2u32) as usize],
    }
}

/// `gm` d / |d|³.
#[cube]
fn pull(gm: f32, d: &V) -> V {
    let d2 = dot(d, d);
    times(d, gm / (d2 * f32::sqrt(d2)))
}

// ---------------------------------------------------------------- the orbit

#[derive(CubeType, Clone, Copy)]
struct Trig {
    s: f32,
    c: f32,
}

/// Sine and cosine of an angle up to about 1, by polynomials.
#[cube]
fn small(x: f32) -> Trig {
    let z = x * x;
    let s =
        -0.16666667f32 + z * (0.008333329f32 + z * (-0.00019839335f32 + z * 0.0000027183114f32));
    let k = -0.5f32 + z * (0.041666623f32 + z * (-0.0013886763f32 + z * 0.000024390449f32));
    Trig {
        s: x + x * z * s,
        c: 1.0f32 + z * k,
    }
}

/// Of a whole number of 2⁻³² turns.
#[cube]
fn of_turn(l: u32) -> Trig {
    let quarter = (l + 536870912u32) >> 30u32;
    let rest = (l - (quarter << 30u32)) as i32;
    let t = small(f32::cast_from(rest) * TURN);
    let mut s = t.s;
    let mut c = t.c;
    if quarter == 1u32 {
        s = t.c;
        c = -t.s;
    } else if quarter == 2u32 {
        s = -t.s;
        c = -t.c;
    } else if quarter == 3u32 {
        s = -t.c;
        c = t.s;
    }
    Trig { s, c }
}

/// An orbit about the Sun, but for where on it: `belt::Orbit`.
#[derive(CubeType, Clone, Copy)]
struct Orbit {
    al: f32,
    h: f32,
    k: f32,
    p: f32,
    q: f32,
}

#[derive(CubeType, Clone, Copy)]
struct Axes {
    f: V,
    g: V,
    w: V,
}

#[cube]
fn axes(p: f32, q: f32) -> Axes {
    let s = 1.0f32 / (1.0f32 + p * p + q * q);
    let pq = 2.0f32 * p * q * s;
    let tp = 2.0f32 * p * s;
    let tq = 2.0f32 * q * s;
    Axes {
        f: V {
            x: (1.0f32 - p * p + q * q) * s,
            y: pq,
            z: -tp,
        },
        g: V {
            x: pq,
            y: (1.0f32 + p * p - q * q) * s,
            z: tq,
        },
        w: V {
            x: tp,
            y: -tq,
            z: (1.0f32 - p * p - q * q) * s,
        },
    }
}

/// `belt::Spot`.
#[derive(CubeType, Clone, Copy)]
struct Spot {
    x: f32,
    y: f32,
    xd: f32,
    yd: f32,
    rr: f32,
    ec: f32,
    es: f32,
    root: f32,
    sa: f32,
    axes: Axes,
}

/// Where it is on orbit `o` at mean longitude `l`: `belt::Orbit::spot`.
#[cube]
fn spot(o: &Orbit, l: u32) -> Spot {
    let m = of_turn(l);
    let e2 = o.h * o.h + o.k * o.k;
    let ec = o.k * m.c + o.h * m.s;
    let es = o.k * m.s - o.h * m.c;
    let mut d = es / f32::sqrt(1.0f32 - 2.0f32 * ec + e2);
    let t = small(d);
    let mut sd = t.s;
    let mut cd = t.c;
    for _ in 0..8u32 {
        let bend = ec * sd + es * cd;
        let f = d - bend;
        let f1 = 1.0f32 - ec * cd + es * sd;
        let by = f / (f1 - 0.5f32 * bend * (f / f1));
        if f32::abs(by) < 1.0e-4f32 {
            let s = sd - by * cd;
            cd += by * sd;
            sd = s;
            break;
        }
        d -= by;
        let t = small(d);
        sd = t.s;
        cd = t.c;
    }
    let s = m.s * cd + m.c * sd;
    let c = m.c * cd - m.s * sd;
    let a = 1.0f32 / o.al;
    let sa = f32::sqrt(o.al);
    let root = f32::sqrt(1.0f32 - e2);
    let b = 1.0f32 / (1.0f32 + root);
    let ec = o.k * c + o.h * s;
    let es = o.k * s - o.h * c;
    let hkb = o.h * o.k * b;
    let across = 1.0f32 - o.h * o.h * b;
    let along = 1.0f32 - o.k * o.k * b;
    let v = sa / (1.0f32 - ec);
    Spot {
        x: a * (across * c + hkb * s - o.k),
        y: a * (along * s + hkb * c - o.h),
        xd: v * (hkb * c - across * s),
        yd: v * (along * c - hkb * s),
        rr: a * (1.0f32 - ec),
        ec,
        es,
        root,
        sa,
        axes: axes(o.p, o.q),
    }
}

/// The angle whose tangent is `t`.
#[cube]
fn angle(t: f32) -> f32 {
    let z = t * t;
    let mut a = t - t * z * (0.33333334f32 - z * (0.2f32 - z * 0.14285715f32));
    if z > 0.01f32 {
        a = f32::atan(t);
    }
    a
}

/// What a pull does to an orbit, if that can be said this way.
#[derive(CubeType, Clone, Copy)]
struct Change {
    ok: bool,
    al: f32,
    h: f32,
    k: f32,
    p: f32,
    q: f32,
    l: f32,
}

/// `belt::kick`.
#[cube]
fn kick(o: &Orbit, s: &Spot, dv: &V) -> Change {
    let x = s.x;
    let y = s.y;
    let dx = dot(dv, &s.axes.f);
    let dy = dot(dv, &s.axes.g);
    let dw = dot(dv, &s.axes.w);
    let l = s.root / s.sa;
    let turn = x * dy - y * dx;
    let l1 = l + turn;
    let out = s.rr * s.rr * dw * dw;
    let whole = f32::sqrt(l1 * l1 + out);
    let more = out * (1.0f32 - turn / (l1 + whole)) / (whole + l);
    let dl = turn + more;
    let by = more / (s.rr * s.rr);
    let ex = dx - by * y;
    let ey = dy + by * x;

    let rdv = x * dx + y * dy;
    let vdv = 2.0f32 * (s.xd * ex + s.yd * ey) + ex * ex + ey * ey;
    let rv = x * s.xd + y * s.yd;
    let dk = vdv * x - rdv * (s.xd + ex) - rv * ex;
    let dh = vdv * y - rdv * (s.yd + ey) - rv * ey;
    let al1 = o.al - vdv;
    let sa1 = f32::sqrt(f32::max(al1, 0.0f32));
    let dsa = -(vdv / (sa1 + s.sa));
    let ds = rdv * sa1 + rv * dsa;
    let droot = dl * sa1 + l * dsa;
    let dc = s.rr * vdv;
    let deep = 1.0f32 + s.root - s.ec;
    let deeper = deep + droot - dc;
    let t0 = s.es / deep;
    let dt = (ds - t0 * (droot - dc)) / deeper;
    let between = 2.0f32 * angle(dt / (1.0f32 + t0 * (t0 + dt)));

    let tt = dw / (whole + l1);
    let z = (o.q * y - o.p * x) * tt;
    let co = 1.0f32 - (o.q * x + o.p * y) * tt;
    let n = 1.0f32 / (co * co + z * z);
    let up = tt * (1.0f32 + o.p * o.p + o.q * o.q) * n;
    let a = -(2.0f32 * z * z * n);
    let b = 2.0f32 * co * z * n;
    let k1 = o.k + dk;
    let h1 = o.h + dh;
    Change {
        ok: l1 > 0.3f32 * l && al1 > 0.0f32 && deeper > 1.0e-3f32,
        al: -vdv,
        h: dh + a * h1 + b * k1,
        k: dk + a * k1 - b * h1,
        p: up * (x * z + y * co),
        q: up * (x * co - y * z),
        l: 2.0f32 * angle(z / co) - between - ds,
    }
}

#[cube]
fn fits(al: f32, h: f32, k: f32, p: f32, q: f32) -> bool {
    al > 0.015625f32 && al < 8.0f32 && h * h + k * k < 0.9025f32 && p * p + q * q < 3.0f32
}

/// The orbit through a place with a speed, and the mean longitude there.
#[derive(CubeType, Clone, Copy)]
struct Fit {
    ok: bool,
    o: Orbit,
    l: f32,
}

/// `belt::Orbit::new`.
#[cube]
fn fit(r: &V, v: &V) -> Fit {
    let rn = f32::sqrt(dot(r, r));
    let v2 = dot(v, v);
    let al = 2.0f32 / rn - v2;
    let l = V {
        x: r.y * v.z - r.z * v.y,
        y: r.z * v.x - r.x * v.z,
        z: r.x * v.y - r.y * v.x,
    };
    let ln = f32::sqrt(dot(&l, &l));
    let up = 1.0f32 / (ln + l.z);
    let p = l.x * up;
    let q = -(l.y * up);
    let axes = axes(p, q);
    let rv = dot(r, v);
    let near = v2 - 1.0f32 / rn;
    let e = V {
        x: r.x * near - v.x * rv,
        y: r.y * near - v.y * rv,
        z: r.z * near - v.z * rv,
    };
    let k = dot(&e, &axes.f);
    let h = dot(&e, &axes.g);
    let x = dot(r, &axes.f);
    let y = dot(r, &axes.g);
    let root = f32::sqrt(f32::max(1.0f32 - h * h - k * k, 0.0f32));
    let b = 1.0f32 / (1.0f32 + root);
    let by = al / root;
    let c = k + ((1.0f32 - k * k * b) * x - h * k * b * y) * by;
    let s = h + ((1.0f32 - h * h * b) * y - h * k * b * x) * by;
    Fit {
        ok: ln > 1.0e-6f32 && l.z > -0.5f32 * ln && fits(al, h, k, p, q),
        o: Orbit { al, h, k, p, q },
        l: f32::atan2(s, c) + h * c - k * s,
    }
}

// ---------------------------------------------------------------- about a body

#[derive(CubeType, Clone, Copy)]
struct Stumpff {
    g0: f32,
    g1: f32,
    g3: f32,
}

/// `belt::stumpff`.
#[cube]
fn stumpff(alpha: f32, x: f32) -> Stumpff {
    let z = 0.25f32 * alpha * x * x;
    let mut g0 = 0.0f32;
    let mut g1 = 0.0f32;
    let mut g3 = 0.0f32;
    if f32::abs(z) < 0.3f32 {
        let mut a = 1.0f32 - z / 90.0f32;
        a = 1.0f32 - a * z / 56.0f32;
        a = 1.0f32 - a * z / 30.0f32;
        a = 1.0f32 - a * z / 12.0f32;
        g0 = 1.0f32 - a * z / 2.0f32;
        let mut b = 1.0f32 - z / 110.0f32;
        b = 1.0f32 - b * z / 72.0f32;
        b = 1.0f32 - b * z / 42.0f32;
        b = 1.0f32 - b * z / 20.0f32;
        b = 1.0f32 - b * z / 6.0f32;
        g1 = 0.5f32 * x * b;
        let q = 4.0f32 * z;
        let mut c = 1.0f32 - q / 156.0f32;
        c = 1.0f32 - c * q / 110.0f32;
        c = 1.0f32 - c * q / 72.0f32;
        c = 1.0f32 - c * q / 42.0f32;
        c = 1.0f32 - c * q / 20.0f32;
        g3 = x * x * x / 6.0f32 * c;
    } else {
        let y = f32::sqrt(f32::abs(alpha));
        let half = 0.5f32 * y * x;
        if alpha > 0.0f32 {
            g0 = f32::cos(half);
            g1 = f32::sin(half) / y;
        } else {
            let up = f32::exp(half);
            let down = 1.0f32 / up;
            g0 = 0.5f32 * (up + down);
            g1 = 0.5f32 * (up - down) / y;
        }
        g3 = (x - 2.0f32 * g0 * g1) / alpha;
    }
    Stumpff { g0, g1, g3 }
}

#[derive(CubeType, Clone, Copy)]
struct End {
    ok: bool,
    s: V,
    w: V,
}

/// Motion about a point of mass 1 for a time `h`, on any kind of orbit:
/// `belt::about`.
#[cube]
fn about(s: &V, w: &V, h: f32) -> End {
    let r0 = f32::sqrt(dot(s, s));
    let sigma = dot(s, w);
    let u = times(s, 1.0f32 / r0);
    let t = plus(w, &u, -(sigma / r0));
    let w2 = dot(w, w);
    let mut n = f32::sqrt(dot(&t, &t));
    let mut tx = t.x / n;
    let mut ty = t.y / n;
    let mut tz = t.z / n;
    if !(n > 1.0e-9f32 * f32::sqrt(w2)) {
        // Straight in or out: any side will do.
        let mut e = V {
            x: 1.0f32,
            y: 0.0f32,
            z: 0.0f32,
        };
        if f32::abs(u.x) >= 0.5f32 {
            e.x = 0.0f32;
            e.y = 1.0f32;
        }
        let t = plus(&e, &u, -dot(&e, &u));
        let m = f32::sqrt(dot(&t, &t));
        tx = t.x / m;
        ty = t.y / m;
        tz = t.z / m;
        n = 0.0f32;
    }
    let l = r0 * n;
    let alpha = 2.0f32 / r0 - w2;
    let y = f32::sqrt(f32::abs(alpha));

    let ec = 1.0f32 - alpha * r0;
    let mut e = 0.0f32;
    if alpha > 0.0f32 {
        e = f32::max(f32::sqrt(ec * ec + alpha * sigma * sigma), 1.0e-12f32);
    } else {
        e = f32::sqrt(1.0f32 - alpha * l * l);
    }
    let q = l * l / (1.0f32 + e);

    // Where it is on the orbit, and the time since the closest point.
    let mut g0 = 0.0f32;
    let mut g1 = 0.0f32;
    if ec >= 0.0f32 {
        g0 = f32::sqrt(0.5f32 + 0.5f32 * ec / e);
        g1 = 0.5f32 * sigma / (e * g0);
    } else {
        g1 = f32::sqrt(0.5f32 * (e - ec) / (e * alpha));
        g0 = 0.5f32 * f32::abs(sigma) / (e * g1);
        if sigma < 0.0f32 {
            g1 = -g1;
        }
    }
    let z = alpha * g1 * g1;
    let mut x0 = 0.0f32;
    if f32::abs(z) < 0.06f32 {
        let far = 0.030381944f32 + z * (0.022372159f32 + z * 0.017352764f32);
        let c = 0.16666667f32 + z * (0.075f32 + z * (0.04464286f32 + z * far));
        x0 = 2.0f32 * g1 * (1.0f32 + z * c);
    } else if alpha > 0.0f32 {
        x0 = 2.0f32 * f32::atan2(y * g1, g0) / y;
    } else {
        x0 = 2.0f32 * f32::ln(y * f32::abs(g1) + g0) / y;
        if g1 < 0.0f32 {
            x0 = -x0;
        }
    }
    let t0 = q * x0 + e * stumpff(alpha, x0).g3;
    let mut late = t0 + h;
    if alpha > 0.0f32 {
        let turn = 2.0f32 * PI / (alpha * y);
        late -= turn * f32::floor(late / turn + 0.5f32);
    }
    let before = late < 0.0f32;
    let late = f32::abs(late);

    // Newton's rule from above.
    let mut x = 0.0f32;
    if late > 0.0f32 {
        if alpha > 0.0f32 {
            x = f32::powf(late / (0.1013f32 * e), 0.33333334f32);
            x = f32::min(x, PI / y);
            x = f32::min(x, (alpha * y * late + e) / y);
        } else {
            x = f32::powf(6.0f32 * late / e, 0.33333334f32);
            let far = y * x;
            if far > 1.0f32 {
                let v = (y * y * y * late + far) / e;
                x = f32::min(x, f32::ln(v + f32::sqrt(v * v + 1.0f32)) / y);
            }
        }
        if late < x * q {
            x = late / q;
        }
    }
    let mut a = 1.0f32;
    let mut b = 0.0f32;
    for _ in 0..12u32 {
        let g = stumpff(alpha, x);
        a = g.g0;
        b = g.g1;
        let d = (q * x + e * g.g3 - late) / (q + 2.0f32 * e * b * b);
        if !(d * y > 2.0e-4f32 || d > 2.0e-4f32 * x) {
            // Close enough to correct to first order.
            a = g.g0 + 0.5f32 * d * alpha * g.g1;
            b = g.g1 - 0.5f32 * d * g.g0;
            break;
        }
        x -= d;
    }
    if before {
        b = -b;
    }

    // Turn by the angle between the two places, and set the speeds.
    let r1 = q + 2.0f32 * e * b * b;
    let c0 = l * g0;
    let s0 = (1.0f32 + e) * g1;
    let c1 = l * a;
    let s1 = (1.0f32 + e) * b;
    let mut p = c1 * c0 + s1 * s0;
    let mut m = s1 * c0 - c1 * s0;
    let k = 1.0f32 / f32::max(f32::abs(p), f32::abs(m));
    p *= k;
    m *= k;
    let n = 1.0f32 / (p * p + m * m);
    let co = (p * p - m * m) * n;
    let si = 2.0f32 * p * m * n;
    let ox = co * u.x + si * tx;
    let oy = co * u.y + si * ty;
    let oz = co * u.z + si * tz;
    let vr = 2.0f32 * e * a * b / r1;
    let vt = l / r1;
    let s = V {
        x: ox * r1,
        y: oy * r1,
        z: oz * r1,
    };
    let w = V {
        x: ox * vr + (co * tx - si * u.x) * vt,
        y: oy * vr + (co * ty - si * u.y) * vt,
        z: oz * vr + (co * tz - si * u.z) * vt,
    };
    let sum = f32::abs(s.x) + f32::abs(s.y) + f32::abs(s.z) + f32::abs(w.x) + f32::abs(w.y);
    End {
        ok: sum + f32::abs(w.z) < 1.0e30f32,
        s,
        w,
    }
}

// ---------------------------------------------------------------- the planets

/// The pull of all bodies at one place, and the body to take a step about.
#[derive(CubeType, Clone, Copy)]
struct Look {
    a: V,
    to: u32,
}

/// `Moment::pulls` and `Moment::wanted` at `r`. `own`: the body it is stored
/// about, from which it is at `p` with speed `q`.
#[cube]
fn look(rows: &[f32], m: u32, r: &V, v: &V, own: u32, p: &V, q: &V, #[comptime] nb: u32) -> Look {
    let dt = rows[m as usize];
    let mut ax = 0.0f32;
    let mut ay = 0.0f32;
    let mut az = 0.0f32;
    let mut best = 3.0e38f32;
    let mut to = 99u32; // NONE
    #[unroll]
    for j in 0..nb {
        let b = m + 4u32 + j * 12u32;
        let gm = rows[(b + 6u32) as usize];
        if gm > 0.0f32 {
            let at_ = at(rows, b);
            let mut d = minus(r, &at_);
            let mut w = minus(v, &at(rows, b + 3u32));
            if own == j {
                d.x = p.x;
                d.y = p.y;
                d.z = p.z;
                w.x = q.x;
                w.y = q.y;
                w.z = q.z;
            }
            let d2 = dot(&d, &d);
            let g = gm / (d2 * f32::sqrt(d2));
            let ind = rows[(b + 7u32) as usize];
            ax -= d.x * g + at_.x * ind;
            ay -= d.y * g + at_.y * ind;
            az -= d.z * g + at_.z * ind;
            let l2 = dot(&w, &w) * dt * dt;
            let b2 = -(dot(&d, &w) * dt);
            let reach = rows[(b + 8u32) as usize];
            // Within reach now, at the end, or in between.
            let near = d2 < reach
                || d2 - 2.0f32 * b2 + l2 < reach
                || (b2 > 0.0f32 && b2 < l2 && (d2 - reach) * l2 < b2 * b2);
            if near && d2 < best {
                best = d2;
                to = j;
            }
        }
    }
    Look {
        a: V {
            x: ax,
            y: ay,
            z: az,
        },
        to,
    }
}

/// `Moment::tide`: what pulls at `s` from body `j`, less what that does to it.
#[cube]
fn tide(rows: &[f32], m: u32, j: u32, s: &V, #[comptime] nb: u32) -> V {
    let q = at(rows, m + 4u32 + j * 12u32);
    let a = pull(1.0f32, &q);
    let b = pull(1.0f32, &plus(s, &q, 1.0f32));
    let mut gx = a.x - b.x;
    let mut gy = a.y - b.y;
    let mut gz = a.z - b.z;
    if comptime![nb > 1u32] {
        #[unroll]
        for i in 0..nb {
            let o = m + 4u32 + i * 12u32;
            let gm = rows[(o + 6u32) as usize];
            if i != j && gm > 0.0f32 {
                let d = minus(&at(rows, o), &q);
                let a = pull(gm, &minus(&d, s));
                let b = pull(gm, &d);
                gx += a.x - b.x;
                gy += a.y - b.y;
                gz += a.z - b.z;
            }
        }
    }
    V {
        x: gx,
        y: gy,
        z: gz,
    }
}

// ---------------------------------------------------------------- a step

/// `belt::Asteroid`.
#[derive(CubeType, Clone, Copy)]
struct Words {
    a: u32,
    b: u32,
    c: u32,
    d: u32,
    e: u32,
    f: u32,
    tag: u32,
}

#[cube]
fn orbit_of(w: &Words) -> Orbit {
    Orbit {
        al: f32::cast_from(w.a) * ONE_AL,
        h: f32::cast_from(w.b as i32) * ONE_HK,
        k: f32::cast_from(w.c as i32) * ONE_HK,
        p: f32::cast_from(w.d as i32) * ONE_HK,
        q: f32::cast_from(w.e as i32) * ONE_HK,
    }
}

/// `x` in units of 1 / `unit`, to the nearest, as a word to add.
#[cube]
fn whole(x: f32, unit: f32) -> u32 {
    let n = f32::round(x * unit) as i32;
    n as u32
}

/// How far a step of `dt` along an orbit of 1/size `al` goes.
#[cube]
fn along(al: u32, dt: f32) -> u32 {
    let al = f32::cast_from(al) * ONE_AL;
    (dt * 0.15915494f32 * al * f32::sqrt(al) * 4294967296.0f32) as u32
}

/// `Asteroid::step`. `m`: where the bodies at its start are in `rows`. To
/// `draw`, it stops on the way after `go`: only the place is right then.
#[cube]
fn step(
    is: &Words,
    rows: &[f32],
    m: u32,
    go: f32,
    #[comptime] nb: u32,
    #[comptime] draw: bool,
) -> Words {
    let dt = rows[m as usize];
    let mut owed = 0.0f32;
    if (is.tag & 16u32) > 0u32 {
        owed = rows[(m + 1u32) as usize];
    }
    let form = is.tag & 15u32;
    let kept = is.tag & 4294967232u32;
    let o = orbit_of(is);
    let sp = spot(&o, is.f);

    // Place and speed from the Sun, and from what it is stored about.
    let mut p = V {
        x: sp.axes.f.x * sp.x + sp.axes.g.x * sp.y,
        y: sp.axes.f.y * sp.x + sp.axes.g.y * sp.y,
        z: sp.axes.f.z * sp.x + sp.axes.g.z * sp.y,
    };
    let mut q = V {
        x: sp.axes.f.x * sp.xd + sp.axes.g.x * sp.yd,
        y: sp.axes.f.y * sp.xd + sp.axes.g.y * sp.yd,
        z: sp.axes.f.z * sp.xd + sp.axes.g.z * sp.yd,
    };
    if form > 0u32 {
        p.x = f32::reinterpret(is.a);
        p.y = f32::reinterpret(is.b);
        p.z = f32::reinterpret(is.c);
        q.x = f32::reinterpret(is.d);
        q.y = f32::reinterpret(is.e);
        q.z = f32::reinterpret(is.f);
    }
    let mut r = V {
        x: p.x,
        y: p.y,
        z: p.z,
    };
    let mut v = V {
        x: q.x,
        y: q.y,
        z: q.z,
    };
    let mut own = 99u32; // NONE
    if form > 1u32 {
        own = form - 2u32;
        let b = m + 4u32 + own * 12u32;
        r.x += rows[b as usize];
        r.y += rows[(b + 1u32) as usize];
        r.z += rows[(b + 2u32) as usize];
        v.x += rows[(b + 3u32) as usize];
        v.y += rows[(b + 4u32) as usize];
        v.z += rows[(b + 5u32) as usize];
    }
    let l = look(rows, m, &r, &v, own, &p, &q, nb);
    let mut due = 0.5f32 * owed;
    if l.to == NONE {
        due += 0.5f32 * dt;
    }

    let mut wa = is.a;
    let mut wb = is.b;
    let mut wc = is.c;
    let mut wd = is.d;
    let mut we = is.e;
    let mut wf = is.f;
    let mut tag = is.tag;
    let mut done = false;
    if form == 0u32 && l.to == NONE {
        let c = kick(&o, &sp, &times(&l.a, due));
        if c.ok {
            let to = Words {
                a: is.a + whole(c.al, 268435456.0f32),
                b: is.b + whole(c.h, 1073741824.0f32),
                c: is.c + whole(c.k, 1073741824.0f32),
                d: is.d + whole(c.p, 1073741824.0f32),
                e: is.e + whole(c.q, 1073741824.0f32),
                f: is.f + whole(c.l, TURNS),
                tag: 16u32 + kept,
            };
            let o = orbit_of(&to);
            if fits(o.al, o.h, o.k, o.p, o.q) {
                wa = to.a;
                wb = to.b;
                wc = to.c;
                wd = to.d;
                we = to.e;
                wf = to.f + along(to.a, go);
                tag = kept + 16u32;
                done = true;
            }
        }
    }
    if !done {
        q.x += l.a.x * due;
        q.y += l.a.y * due;
        q.z += l.a.z * due;
        v.x += l.a.x * due;
        v.y += l.a.y * due;
        v.z += l.a.z * due;
        // What it goes about in this step: the Sun, or a body.
        let mut gm = 1.0f32;
        let mut half = 0.0f32;
        let mut s = V {
            x: r.x,
            y: r.y,
            z: r.z,
        };
        let mut w = V {
            x: v.x,
            y: v.y,
            z: v.z,
        };
        if l.to < NONE {
            let b = m + 4u32 + l.to * 12u32;
            gm = rows[(b + 6u32) as usize];
            half = 0.5f32 * dt;
            if own == l.to {
                s.x = p.x;
                s.y = p.y;
                s.z = p.z;
                w.x = q.x;
                w.y = q.y;
                w.z = q.z;
            } else {
                s.x -= rows[b as usize];
                s.y -= rows[(b + 1u32) as usize];
                s.z -= rows[(b + 2u32) as usize];
                w.x -= rows[(b + 3u32) as usize];
                w.y -= rows[(b + 4u32) as usize];
                w.z -= rows[(b + 5u32) as usize];
            }
            let g = tide(rows, m, l.to, &s, nb);
            w.x += g.x * half;
            w.y += g.y * half;
            w.z += g.z * half;
        } else {
            let to = fit(&s, &w);
            if to.ok {
                let al = (f32::round(to.o.al * 268435456.0f32)) as u32;
                wa = al;
                wb = whole(to.o.h, 1073741824.0f32);
                wc = whole(to.o.k, 1073741824.0f32);
                wd = whole(to.o.p, 1073741824.0f32);
                we = whole(to.o.q, 1073741824.0f32);
                // Between -½ and ½ turns or a little more.
                let mut l = to.l;
                if l >= PI {
                    l -= 2.0f32 * PI;
                }
                if l < -PI {
                    l += 2.0f32 * PI;
                }
                wf = whole(l, TURNS) + along(al, go);
                tag = kept + 16u32;
                done = true;
            }
        }
        if !done {
            let root = f32::sqrt(gm);
            let e = about(&s, &times(&w, 1.0f32 / root), go * root);
            if e.ok {
                let mut wx = e.w.x * root;
                let mut wy = e.w.y * root;
                let mut wz = e.w.z * root;
                tag = kept + 17u32;
                if l.to < NONE {
                    if comptime![!draw] {
                        let next = m + 4u32 + nb * 12u32;
                        let g = tide(rows, next, l.to, &e.s, nb);
                        wx += g.x * half;
                        wy += g.y * half;
                        wz += g.z * half;
                    }
                    tag = (kept | 64u32) + 2u32 + l.to;
                }
                wa = u32::reinterpret(e.s.x);
                wb = u32::reinterpret(e.s.y);
                wc = u32::reinterpret(e.s.z);
                wd = u32::reinterpret(wx);
                we = u32::reinterpret(wy);
                wf = u32::reinterpret(wz);
            } else {
                tag |= 32u32;
            }
        }
    }
    Words {
        a: wa,
        b: wb,
        c: wc,
        d: wd,
        e: we,
        f: wf,
        tag,
    }
}

/// Add the light of an asteroid to the image, on its way from moment `m` for a
/// time that `cam` says, unless it is out of view.
///
/// `cam`: 0–15 the column-major view-projection of space with the Sun in the
/// middle, 16–17 the size of the image, 18 the time, 19–27 a [`Stand`], and from
/// [`SHOWN`] six floats for each body: where it is then, and how fast; at the
/// end how bright each class is. The image has two planes of counters:
/// asteroids bound to the Sun, and the others.
#[cube]
fn add_light(
    is: &Words,
    rows: &[f32],
    m: u32,
    cam: &[f32],
    image: &[Atomic<u32>],
    #[comptime] nb: u32,
) {
    let to = step(is, rows, m, cam[18], nb, true);
    let form = to.tag & 15u32;
    let mut x = f32::reinterpret(to.a);
    let mut y = f32::reinterpret(to.b);
    let mut z = f32::reinterpret(to.c);
    // How fast it goes, and later how far in a frame.
    let mut go = V {
        x: 0.0f32,
        y: 0.0f32,
        z: 0.0f32,
    };
    if form == 0u32 {
        let o = orbit_of(&to);
        let s = spot(&o, to.f);
        x = s.axes.f.x * s.x + s.axes.g.x * s.y;
        y = s.axes.f.y * s.x + s.axes.g.y * s.y;
        z = s.axes.f.z * s.x + s.axes.g.z * s.y;
        go.x = s.axes.f.x * s.xd + s.axes.g.x * s.yd;
        go.y = s.axes.f.y * s.xd + s.axes.g.y * s.yd;
        go.z = s.axes.f.z * s.xd + s.axes.g.z * s.yd;
    }
    let mut leaves = false;
    if form > 0u32 {
        let mut vx = f32::reinterpret(to.d);
        let mut vy = f32::reinterpret(to.e);
        let mut vz = f32::reinterpret(to.f);
        if form > 1u32 {
            let b = (28u32 + (form - 2u32) * 6u32) as usize; // SHOWN
            x += cam[b];
            y += cam[b + 1];
            z += cam[b + 2];
            vx += cam[b + 3];
            vy += cam[b + 4];
            vz += cam[b + 5];
        }
        let v2 = vx * vx + vy * vy + vz * vz;
        leaves = v2 * f32::sqrt(x * x + y * y + z * z) > 2.0f32;
        go.x = vx;
        go.y = vy;
        go.z = vz;
    }
    x -= cam[19];
    y -= cam[20];
    z -= cam[21];
    // Light by distance and by how fast it rushes by, and finer steps between
    // pixels, for a `Stand`.
    let mut parts = 4.0f32;
    let mut much = 1u32;
    if cam[22] > 0.0f32 {
        parts = 16.0f32;
        let d2 = x * x + y * y + z * z + 1.0e-20f32;
        go.x = go.x * cam[24] - cam[25];
        go.y = go.y * cam[24] - cam[26];
        go.z = go.z * cam[24] - cam[27];
        let nearer = (go.x * x + go.y * y + go.z * z) / d2;
        go.x -= x * nearer;
        go.y -= y * nearer;
        go.z -= z * nearer;
        let mut light = cam[22] / (d2 + f32::sqrt(d2 * dot(&go, &go)));
        let class = (to.tag >> 16u32) & 63u32;
        if class > 0u32 {
            light *= f32::exp((cam[112] - f32::cast_from(class)) * cam[113]);
        }
        much = (f32::min(f32::max(light, 1.0f32), cam[23]) + 0.5f32) as u32;
    }
    let wide = cam[16];
    let high = cam[17];
    let w = cam[3] * x + cam[7] * y + cam[11] * z + cam[15];
    // In pixels from the first one's centre.
    let px = cam[0] * x + cam[4] * y + cam[8] * z + cam[12];
    let py = cam[1] * x + cam[5] * y + cam[9] * z + cam[13];
    let fx = (px / w * 0.5f32 + 0.5f32) * wide - 0.5f32;
    let fy = (0.5f32 - py / w * 0.5f32) * high - 0.5f32;
    let across = fx >= 0.0f32 && fx < wide - 1.0f32;
    let down = fy >= 0.0f32 && fy < high - 1.0f32;
    if w > 0.0f32 && across && down && (to.tag & 32u32) == 0u32 {
        let ix = f32::floor(fx);
        let iy = f32::floor(fy);
        // How far into the next pixels, in quarters or finer.
        let whole = parts as u32;
        let qx = ((fx - ix) * parts + 0.5f32) as u32;
        let qy = ((fy - iy) * parts + 0.5f32) as u32;
        let row = wide as u32;
        let mut first = iy as u32 * row + ix as u32;
        if leaves {
            first += row * high as u32;
        }
        let l0 = (whole - qx) * (whole - qy) * much;
        let l1 = qx * (whole - qy) * much;
        let l2 = (whole - qx) * qy * much;
        let l3 = qx * qy * much;
        if l0 > 0u32 {
            image[first as usize].fetch_add(l0);
        }
        if l1 > 0u32 {
            image[(first + 1u32) as usize].fetch_add(l1);
        }
        if l2 > 0u32 {
            image[(first + row) as usize].fetch_add(l2);
        }
        if l3 > 0u32 {
            image[(first + row + 1u32) as usize].fetch_add(l3);
        }
    }
}

/// `steps` steps of `n` asteroids. `rows`: the bodies at the start of each step
/// and at the end of the last, [`HEAD`] floats (the length of the step that
/// starts there and of the one before) and [`BODY`] for each body.
#[cube(launch_unchecked)]
fn belt_steps(
    state: &mut [u32],
    rows: &[f32],
    cam: &[f32],
    image: &[Atomic<u32>],
    n: u32,
    from: u32,
    steps: u32,
    #[comptime] nb: u32,
    #[comptime] draw: bool,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 7u32) as usize;
        let tag = state[b + 6];
        let mut wa = state[b];
        let mut wb = state[b + 1];
        let mut wc = state[b + 2];
        let mut wd = state[b + 3];
        let mut we = state[b + 4];
        let mut wf = state[b + 5];
        let mut t = tag;
        for k in 0..steps {
            if (t & 32u32) == 0u32 {
                let is = Words {
                    a: wa,
                    b: wb,
                    c: wc,
                    d: wd,
                    e: we,
                    f: wf,
                    tag: t,
                };
                let m = (from + k) * (4u32 + nb * 12u32);
                let to = step(&is, rows, m, rows[m as usize], nb, false);
                wa = to.a;
                wb = to.b;
                wc = to.c;
                wd = to.d;
                we = to.e;
                wf = to.f;
                t = to.tag;
            }
        }
        state[b] = wa;
        state[b + 1] = wb;
        state[b + 2] = wc;
        state[b + 3] = wd;
        state[b + 4] = we;
        state[b + 5] = wf;
        // Most stay as they are.
        if t != tag {
            state[b + 6] = t;
        }
        if comptime![draw] {
            let is = Words {
                a: wa,
                b: wb,
                c: wc,
                d: wd,
                e: we,
                f: wf,
                tag: t,
            };
            let m = (from + steps) * (4u32 + nb * 12u32);
            add_light(&is, rows, m, cam, image, nb);
        }
    }
}

/// Draw without stepping.
#[cube(launch_unchecked)]
fn belt_light(
    state: &[u32],
    rows: &[f32],
    cam: &[f32],
    image: &[Atomic<u32>],
    n: u32,
    #[comptime] nb: u32,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 7u32) as usize;
        let is = Words {
            a: state[b],
            b: state[b + 1],
            c: state[b + 2],
            d: state[b + 3],
            e: state[b + 4],
            f: state[b + 5],
            tag: state[b + 6],
        };
        add_light(&is, rows, 0u32, cam, image, nb);
    }
}

/// `Asteroid::settle`: take the pull that is owed at the moment in `rows`, and
/// go over to the places in `slots` ([`NONE`]: that body goes).
#[cube(launch_unchecked)]
fn belt_settle(state: &mut [u32], rows: &[f32], slots: &[u32], n: u32, #[comptime] nb: u32) {
    let i = ABSOLUTE_POS as u32;
    let b = (i * 7u32) as usize;
    let mut tag = 32u32;
    if i < n {
        tag = state[b + 6];
    }
    let form = tag & 15u32;
    let owed = (tag & 16u32) > 0u32;
    let kept = tag & 4294967232u32;
    if (tag & 32u32) == 0u32 && (owed || form > 0u32) {
        let is = Words {
            a: state[b],
            b: state[b + 1],
            c: state[b + 2],
            d: state[b + 3],
            e: state[b + 4],
            f: state[b + 5],
            tag,
        };
        let o = orbit_of(&is);
        let s = spot(&o, is.f);
        let mut p = V {
            x: s.axes.f.x * s.x + s.axes.g.x * s.y,
            y: s.axes.f.y * s.x + s.axes.g.y * s.y,
            z: s.axes.f.z * s.x + s.axes.g.z * s.y,
        };
        let mut q = V {
            x: s.axes.f.x * s.xd + s.axes.g.x * s.yd,
            y: s.axes.f.y * s.xd + s.axes.g.y * s.yd,
            z: s.axes.f.z * s.xd + s.axes.g.z * s.yd,
        };
        if form > 0u32 {
            p.x = f32::reinterpret(is.a);
            p.y = f32::reinterpret(is.b);
            p.z = f32::reinterpret(is.c);
            q.x = f32::reinterpret(is.d);
            q.y = f32::reinterpret(is.e);
            q.z = f32::reinterpret(is.f);
        }
        let mut now = 1u32;
        let mut done = false;
        if form > 1u32 {
            // Such a step owes nothing.
            let j = form - 2u32;
            let to = slots[j as usize];
            if to < NONE {
                now = 2u32 + to;
            } else {
                let at = 4u32 + j * 12u32;
                p.x += rows[at as usize];
                p.y += rows[(at + 1u32) as usize];
                p.z += rows[(at + 2u32) as usize];
                q.x += rows[(at + 3u32) as usize];
                q.y += rows[(at + 4u32) as usize];
                q.z += rows[(at + 5u32) as usize];
            }
        } else if owed {
            let half = 0.5f32 * rows[1];
            let l = look(rows, 0u32, &p, &q, NONE, &p, &q, nb);
            let dv = times(&l.a, half);
            if form == 0u32 {
                let c = kick(&o, &s, &dv);
                let a = is.a + whole(c.al, 268435456.0f32);
                let h = is.b + whole(c.h, 1073741824.0f32);
                let k = is.c + whole(c.k, 1073741824.0f32);
                let u = is.d + whole(c.p, 1073741824.0f32);
                let v = is.e + whole(c.q, 1073741824.0f32);
                let to = Words {
                    a,
                    b: h,
                    c: k,
                    d: u,
                    e: v,
                    f: 0u32,
                    tag: 0u32,
                };
                let t = orbit_of(&to);
                if c.ok && fits(t.al, t.h, t.k, t.p, t.q) {
                    state[b] = a;
                    state[b + 1] = h;
                    state[b + 2] = k;
                    state[b + 3] = u;
                    state[b + 4] = v;
                    state[b + 5] = is.f + whole(c.l, TURNS);
                    state[b + 6] = kept;
                    done = true;
                }
            }
            q.x += dv.x;
            q.y += dv.y;
            q.z += dv.z;
        }
        if !done {
            state[b] = u32::reinterpret(p.x);
            state[b + 1] = u32::reinterpret(p.y);
            state[b + 2] = u32::reinterpret(p.z);
            state[b + 3] = u32::reinterpret(q.x);
            state[b + 4] = u32::reinterpret(q.y);
            state[b + 5] = u32::reinterpret(q.z);
            state[b + 6] = kept + now;
        }
    }
}

/// `Asteroid::push`, after [`belt_settle`]: `by` has what is taken from every place and
/// speed, and what the speed is then multiplied by.
#[cube(launch_unchecked)]
fn belt_push(state: &mut [u32], by: &[f32], n: u32) {
    let i = ABSOLUTE_POS as u32;
    let b = (i * 7u32) as usize;
    let mut tag = 32u32;
    if i < n {
        tag = state[b + 6];
    }
    if (tag & 32u32) == 0u32 {
        let form = tag & 15u32;
        let scale = by[6];
        let is = Words {
            a: state[b],
            b: state[b + 1],
            c: state[b + 2],
            d: state[b + 3],
            e: state[b + 4],
            f: state[b + 5],
            tag,
        };
        let mut p = V {
            x: f32::reinterpret(is.a),
            y: f32::reinterpret(is.b),
            z: f32::reinterpret(is.c),
        };
        let mut q = V {
            x: f32::reinterpret(is.d),
            y: f32::reinterpret(is.e),
            z: f32::reinterpret(is.f),
        };
        if form == 0u32 {
            let o = orbit_of(&is);
            let s = spot(&o, is.f);
            p.x = s.axes.f.x * s.x + s.axes.g.x * s.y;
            p.y = s.axes.f.y * s.x + s.axes.g.y * s.y;
            p.z = s.axes.f.z * s.x + s.axes.g.z * s.y;
            q.x = s.axes.f.x * s.xd + s.axes.g.x * s.yd;
            q.y = s.axes.f.y * s.xd + s.axes.g.y * s.yd;
            q.z = s.axes.f.z * s.xd + s.axes.g.z * s.yd;
        }
        if form < 2u32 {
            p.x -= by[0];
            p.y -= by[1];
            p.z -= by[2];
            q.x -= by[3];
            q.y -= by[4];
            q.z -= by[5];
            state[b + 6] = (tag & 4294967232u32) + 1u32;
        }
        state[b] = u32::reinterpret(p.x);
        state[b + 1] = u32::reinterpret(p.y);
        state[b + 2] = u32::reinterpret(p.z);
        state[b + 3] = u32::reinterpret(q.x * scale);
        state[b + 4] = u32::reinterpret(q.y * scale);
        state[b + 5] = u32::reinterpret(q.z * scale);
    }
}

/// Add up mixes of the `len` words of a buffer whose first is word `first` of
/// the whole belt, as `checksum_words` does for a ring. Every thread takes each
/// `stride`th.
#[cube(launch)]
fn belt_hash(state: &[u32], sums: &[Atomic<u32>], len: u32, first: u32, stride: u32) {
    let mut j = ABSOLUTE_POS as u32;
    let mut a = 0u32;
    let mut b = 0u32;
    while j < len {
        let x = state[j as usize];
        let at = first + j;
        a += mix_a(x ^ (at * 0x9e3779b9u32));
        b += mix_b(x + at * 0x85ebca6bu32);
        j += stride;
    }
    sums[0].fetch_add(a);
    sums[1].fetch_add(b);
}

// ------------------------------------------------------------------ pace

/// How much one submission may do on this card. Windows resets a graphics driver
/// when one takes two seconds, and a card may be 50 times slower than the one
/// this was written on. So it starts small and follows what is measured. It never
/// decides what is computed, only in how many pieces.
#[derive(Clone, Copy, Debug)]
struct Pace {
    /// Asteroid-steps in one submission.
    work: u64,
    /// Nanoseconds that one takes, by the last measurement.
    each: Option<f64>,
    /// Launches until the next one.
    wait: u32,
}

/// Asteroid-steps of the first submission: a millisecond on an RTX 5060 Ti.
const FIRST_WORK: u64 = 20_000_000;
/// And the most on any card.
const MOST_WORK: u64 = 300_000_000;
/// How long a submission should take, in milliseconds. A star makes the steps
/// after a measurement up to ten times as long, and that is still far from two
/// seconds.
const PIECE: f64 = 20.0;
/// Launches from one measurement to the next. It waits for the card twice.
const MEASURED: u32 = 30;

impl Pace {
    const NEW: Self = Self {
        work: FIRST_WORK,
        each: None,
        wait: 0,
    };

    /// `work` asteroid-steps took `ms`.
    fn learn(&mut self, work: u64, ms: f64) {
        self.wait = MEASURED;
        let each = ms * 1e6 / work as f64;
        self.each = Some(each);
        let fits = (PIECE * 1e6 / each.max(1e-6)) as u64;
        // Down at once, up by no more than double: a short piece says little
        // about a long one.
        self.work = fits.min(2 * self.work).clamp(1, MOST_WORK);
        if self.work < fits.min(MOST_WORK) {
            self.wait = 1;
        }
    }

    /// Steps of `asteroids` in one submission.
    fn steps(&self, asteroids: usize) -> usize {
        (self.work / asteroids.max(1) as u64).max(1) as usize
    }
}

// ------------------------------------------------------------------ host

/// Until the card has nothing left to do. A failure shows at the next read.
fn wait(client: &Client) {
    let _ = cubecl::future::block_on(client.sync());
}

/// Bodies at one moment as the kernel reads them, with the mass `sun` in the middle.
fn row(sun: f64, dt: f64, before: f64, all: &[Moon], out: &mut Vec<f32>) {
    let (now, before) = moment::<f32>(sun, dt, all, before);
    out.extend_from_slice(&[now.dt, before as f32, 0.0, 0.0]);
    for b in now.bodies {
        let ([x, y, z], [vx, vy, vz]) = (b.r, b.v);
        out.extend_from_slice(&[x, y, z, vx, vy, vz, b.gm, b.ind, b.reach, 0.0, 0.0, 0.0]);
    }
}

/// What to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    /// Column-major view-projection of space with the Sun in the middle.
    pub view_proj: [f32; 16],
    pub size: (u32, u32),
    /// How far into the next step, in units of time.
    pub tau: f64,
}

/// Where a camera stands that is among the asteroids or looks closely. What is
/// drawn is measured from it before anything else, so that nothing shakes; and an
/// asteroid is the brighter the nearer it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    /// Taken from every place. [`Sight::view_proj`] is for what is left.
    pub eye: [f32; 3],
    /// An asteroid at the distance d adds [`FINE_UNITS`] times `gain` / d²,
    /// between 1 and `most` times.
    pub gain: f32,
    pub most: f32,
    /// One that goes far across the picture in a frame gives a pixel only a share
    /// of that light, as in an exposure of that length, or those that rush
    /// by would flicker: the units of time in a frame and how far the eye goes in
    /// it, both over the angle at which half its light is left. 0: all stand still.
    pub rush: f32,
    pub goes: [f32; 3],
    /// Asteroids of a class ([`Asteroid::of_class`]) give e to the power of
    /// (`sizes[0]` - class) `sizes[1]` times that light.
    pub sizes: [f32; 2],
}
/// See [`Stand::gain`].
pub const FINE_UNITS: u32 = 256;

/// Kernels for each number of bodies, see [`Belt::prepare`].
pub const PARTS: usize = 5;

/// A belt as it was at some moment, on the card.
pub struct Saved {
    heavies: Heavies,
    before: f64,
    chunks: Vec<(usize, Handle)>,
}

/// Asteroids on the card that no belt has yet: [`Belt::put`].
pub struct Block(usize, Handle);

impl Block {
    /// In pieces, and each has to be there before the next one goes. All in one would go with
    /// the window's next picture: 41 MB made two of those late, with 36 to 41 ms together.
    /// So this is not for the window's own thread.
    pub fn new(client: &Client, part: &[Asteroid]) -> Self {
        const PIECE: usize = 1 << 17;
        assert!(part.len() <= CHUNK);
        let bytes = |n: usize| (n * WORDS * 4) as u64;
        let all = client.empty(bytes(part.len()) as usize);
        for (k, piece) in part.chunks(PIECE).enumerate() {
            let there = all.clone().offset_start(bytes(k * PIECE));
            let rest = part.len() - k * PIECE - piece.len();
            let words = Bytes::from_elems(words(piece));
            client.write(&there.offset_end(bytes(rest)), words);
            let _ = cubecl::future::block_on(client.sync());
        }
        Self(part.len(), all)
    }
}

fn words(part: &[Asteroid]) -> Vec<u32> {
    let mut words = Vec::with_capacity(part.len() * WORDS);
    for a in part {
        words.extend_from_slice(&a.words);
        words.push(a.tag);
    }
    words
}

/// A belt on the card and the bodies that pull at it.
pub struct Belt {
    pub heavies: Heavies,
    /// How long the last step was, or the next at the start.
    pub before: f64,
    pub(crate) chunks: Vec<(usize, Handle)>,
    /// For the next images. `None`: seen from far away, all equally bright.
    pub stand: Option<Stand>,
    /// The counters of the last image, and how many.
    image: Option<(Handle, usize)>,
    /// In place of a camera and an image where nothing is drawn.
    none: (Handle, Handle),
    pace: Pace,
}

impl Belt {
    pub fn new(client: &Client, all: &[Asteroid], heavies: Heavies) -> Self {
        let mut belt = Self {
            before: heavies.dt(),
            heavies,
            chunks: vec![],
            stand: None,
            image: None,
            none: (client.empty(CAM * 4), client.empty(4)),
            pace: Pace::NEW,
        };
        for part in all.chunks(CHUNK) {
            belt.add(client, part);
        }
        belt
    }

    /// Put more asteroids behind the others, in a buffer of their own.
    pub fn add(&mut self, client: &Client, part: &[Asteroid]) {
        assert!(part.len() <= CHUNK);
        self.chunks
            .push((part.len(), upload_u32(client, &words(part))));
    }

    /// The same for some that are on the card already.
    pub fn put(&mut self, Block(n, state): Block) {
        self.chunks.push((n, state));
    }

    pub fn len(&self) -> usize {
        self.chunks.iter().map(|c| c.0).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    /// `n` steps, each as long as the bodies then ask for, and a picture at the
    /// end if one is wanted: [`Self::image`]. Returns the bodies that ended, each
    /// with the tick at the end of its last step.
    pub fn advance(&mut self, client: &Client, n: usize, see: Option<&Sight>) -> Vec<(u64, Ended)> {
        let mut ended = vec![];
        if n == 0 {
            if let Some(see) = see {
                self.draw(client, see);
            }
            return ended;
        }
        let mut left = n;
        while left > 0 {
            let nb = self.heavies.moons.list.len();
            // It is another one only after a [`Turn`].
            let sun = self.heavies.sun();
            let mut rows = Vec::with_capacity((left + 1) * (HEAD + nb * BODY));
            row(
                sun,
                self.heavies.dt(),
                self.before,
                &self.heavies.moons.list,
                &mut rows,
            );
            let mut steps = 0;
            let mut over = None;
            while steps < left && over.is_none() {
                self.before = self.heavies.dt();
                let done = self.heavies.step_in_place();
                row(sun, self.heavies.dt(), self.before, &done.there, &mut rows);
                steps += 1;
                ended.extend(done.ended);
                over = done.turn.map(|t| (t, done.there));
            }
            left -= steps;
            // Bodies that ended are taken out before anything is drawn.
            let onto = see.filter(|_| left == 0 && over.is_none());
            self.launch(client, &rows, nb, steps, onto);
            if let Some((turn, all)) = over {
                self.turn(client, sun, &all, &turn);
                if let Some(see) = see.filter(|_| left == 0) {
                    self.draw(client, see);
                }
            }
        }
        ended
    }

    /// Keep the present moment, in the room of `old` if that is given: a moment
    /// of this belt that is no longer wanted.
    pub fn save(&self, client: &Client, old: Option<Saved>) -> Saved {
        let mut old = old.map(|s| s.chunks.into_iter());
        let mut one = |(n, state): &(usize, Handle)| {
            let room = old.as_mut().and_then(|o| o.next()).filter(|o| o.0 == *n);
            let to = room.map_or_else(|| client.empty(n * WORDS * 4), |o| o.1);
            copy(client, state, &to, n * WORDS);
            // One submission for each buffer, so that none takes long.
            let _ = client.flush();
            (*n, to)
        };
        Saved {
            heavies: self.heavies.clone(),
            before: self.before,
            chunks: self.chunks.iter().map(&mut one).collect(),
        }
    }

    /// Hash of all asteroids, bit for bit and in order. It does not depend on
    /// how they are spread over buffers. Waits for the card.
    pub fn hash(&self, client: &Client) -> u64 {
        let sums = upload_u32(client, &[0u32, 0]);
        let mut first = 0u32;
        for (n, state) in &self.chunks {
            let words = n * WORDS;
            let groups = (words as u32).div_ceil(WORD_CUBE).min(256);
            belt_hash::launch(
                client,
                CubeCount::Static(groups, 1, 1),
                CubeDim::new_1d(WORD_CUBE),
                arg(state, words),
                arg(&sums, 2),
                words as u32,
                first,
                groups * WORD_CUBE,
            );
            let _ = client.flush();
            first += words as u32;
        }
        let mut h = cosmos_core::hash::StableHasher::default();
        h.bytes(b"cosmos-belt-v1");
        h.u64(self.len() as u64);
        read_u32(client, &sums, 2).iter().for_each(|&s| h.u32(s));
        h.finish()
    }

    /// Go back to a moment of this belt.
    pub fn restore(&mut self, client: &Client, s: &Saved) {
        assert_eq!(s.chunks.len(), self.chunks.len());
        for ((n, from), (m, to)) in s.chunks.iter().zip(&self.chunks) {
            assert_eq!(n, m);
            copy(client, from, to, n * WORDS);
            let _ = client.flush();
        }
        (self.heavies, self.before) = (s.heavies.clone(), s.before);
    }

    /// Take the pull that is owed with the bodies `all` and `sun` in the middle, and go
    /// over to what `turn` says. Afterwards the bodies may be changed.
    fn turn(&mut self, client: &Client, sun: f64, all: &[Moon], turn: &Turn) {
        self.settle(client, sun, all, &turn.slots);
        if turn.push != Push::NONE {
            self.push(client, &turn.push);
        }
    }

    fn push(&mut self, client: &Client, by: &Push) {
        let (r, v) = (by.r, by.v);
        let by = [r.x, r.y, r.z, v.x, v.y, v.z, by.scale, 0.0].map(|x| x as f32);
        let by = upload_f32(client, &by);
        for (count, state) in &self.chunks {
            // SAFETY: `state` holds `count` asteroids, and `by` eight floats.
            #[allow(unsafe_code)]
            unsafe {
                belt_push::launch_unchecked(
                    client,
                    CubeCount::Static((*count as u32).div_ceil(CUBE), 1, 1),
                    CubeDim::new_1d(CUBE),
                    arg(state, count * WORDS),
                    arg(&by, 8),
                    *count as u32,
                );
            }
            let _ = client.flush();
        }
    }

    fn settle(&mut self, client: &Client, sun: f64, all: &[Moon], slots: &[Option<usize>]) {
        let mut rows = vec![];
        row(sun, self.heavies.dt(), self.before, all, &mut rows);
        let table = upload_f32(client, &rows);
        let mut to: Vec<u32> = slots.iter().map(|s| s.map_or(NONE, |k| k as u32)).collect();
        to.resize(MOST_PULL, NONE);
        let to = upload_u32(client, &to);
        for (count, state) in &self.chunks {
            // SAFETY: `state` holds `count` asteroids, `rows` one moment, and
            // `to` a word for every body there can be.
            #[allow(unsafe_code)]
            unsafe {
                belt_settle::launch_unchecked(
                    client,
                    CubeCount::Static((*count as u32).div_ceil(CUBE), 1, 1),
                    CubeDim::new_1d(CUBE),
                    arg(state, count * WORDS),
                    arg(&table, rows.len()),
                    arg(&to, MOST_PULL),
                    *count as u32,
                    all.len() as u32,
                );
            }
            // A submission for each buffer, so that none takes long.
            let _ = client.flush();
        }
    }

    /// The bodies are those of `new` from now on, and `turn` says what becomes of the
    /// asteroids: `cosmos_reference::belt_run::change` makes both.
    pub fn change(&mut self, client: &Client, new: Heavies, turn: &Turn) {
        let was = self.heavies.moons.list.clone();
        assert!(new.moons.list.len() <= MOST_PULL);
        self.turn(client, self.heavies.sun(), &was, turn);
        self.heavies = new;
        self.before = self.heavies.dt();
    }

    /// For tests: `change` gets the list and may add, take out, move or weigh them. A
    /// body keeps its asteroids as long as it keeps its id.
    pub fn change_list(&mut self, client: &Client, change: impl FnOnce(&mut Vec<Moon>)) {
        let mut new = self.heavies.clone();
        change(&mut new.moons.list);
        let find = |m: &Moon| new.moons.list.iter().position(|x| x.id == m.id);
        let slots = self.heavies.moons.list.iter().map(find).collect();
        let push = Push::NONE;
        self.change(client, new, &Turn { slots, push });
    }

    /// Compile the kernels for `nb` bodies ahead of their first use, one for each
    /// `part` below [`PARTS`]: each is made for a number of bodies, and the frame in
    /// which a star is thrown would wait for three of them. They run over no
    /// asteroids and write nothing.
    pub fn prepare(&self, client: &Client, nb: usize, part: usize) {
        assert!(nb <= MOST_PULL && part < PARTS);
        let floats = |n: usize| client.empty(n * 4);
        let (state, rows) = (floats(WORDS), floats(HEAD + MOST_PULL * BODY));
        let (cube, group) = (CubeDim::new_1d(CUBE), CubeCount::Static(1, 1, 1));
        let long = HEAD + MOST_PULL * BODY;
        // SAFETY: over no asteroids the kernels read and write nothing of these.
        #[allow(unsafe_code)]
        unsafe {
            match part {
                0 | 1 => belt_steps::launch_unchecked(
                    client,
                    group,
                    cube,
                    arg(&state, WORDS),
                    arg(&rows, long),
                    arg(&self.none.0, CAM),
                    arg(&self.none.1, 1),
                    0,
                    0,
                    0,
                    nb as u32,
                    part == 0,
                ),
                2 => belt_light::launch_unchecked(
                    client,
                    group,
                    cube,
                    arg(&state, WORDS),
                    arg(&rows, long),
                    arg(&self.none.0, CAM),
                    arg(&self.none.1, 1),
                    0,
                    nb as u32,
                ),
                3 => belt_settle::launch_unchecked(
                    client,
                    group,
                    cube,
                    arg(&state, WORDS),
                    arg(&rows, long),
                    arg(&floats(MOST_PULL), MOST_PULL),
                    0,
                    nb as u32,
                ),
                // The same for every number.
                _ => belt_push::launch_unchecked(
                    client,
                    group,
                    cube,
                    arg(&state, WORDS),
                    arg(&rows, long),
                    0,
                ),
            }
        }
        let _ = client.flush();
    }

    /// How many asteroid-steps take `ms` milliseconds, by the last measurement:
    /// for a caller that has a frame to fill. `None` before the first.
    pub fn work_in(&self, ms: f64) -> Option<f64> {
        self.pace.each.map(|each| ms * 1e6 / each.max(1e-6))
    }

    /// Do at most `work` asteroid-steps in one submission from now on, and do not
    /// measure: for tests, which must find the same bits with any.
    pub fn set_pace(&mut self, work: u64) {
        self.pace = Pace {
            work,
            each: None,
            wait: u32::MAX,
        };
    }

    /// `n` steps from `rows`, and a picture in the last pass.
    fn launch(&mut self, client: &Client, rows: &[f32], nb: usize, n: usize, see: Option<&Sight>) {
        let table = upload_f32(client, rows);
        let canvas = see.map(|s| self.canvas(client, s));
        let pace = self.pace;
        self.pace.wait = pace.wait.saturating_sub((pace.wait < u32::MAX) as u32);
        for (chunk, (count, state)) in self.chunks.iter().enumerate() {
            let most = pace.steps(*count);
            for from in (0..n).step_by(most) {
                let steps = most.min(n - from);
                let onto = canvas.as_ref().filter(|_| from + steps == n);
                // One piece is timed by itself, with the card idle before it.
                let timed = pace.wait == 0 && (chunk, from) == (0, 0);
                let begun = timed.then(|| {
                    wait(client);
                    Instant::now()
                });
                let (cam, image, words) = match onto {
                    Some((c, i, w)) => (c, i, *w),
                    None => (&self.none.0, &self.none.1, 1),
                };
                // SAFETY: `state` holds `count` asteroids, `rows` the bodies at
                // each step and after the last, and `image` two planes of the
                // size that `cam` says; the kernel stays within those. Every
                // loop ends.
                #[allow(unsafe_code)]
                unsafe {
                    belt_steps::launch_unchecked(
                        client,
                        CubeCount::Static((*count as u32).div_ceil(CUBE), 1, 1),
                        CubeDim::new_1d(CUBE),
                        arg(state, count * WORDS),
                        arg(&table, rows.len()),
                        arg(cam, CAM),
                        arg(image, words),
                        *count as u32,
                        from as u32,
                        steps as u32,
                        nb as u32,
                        onto.is_some(),
                    );
                }
                // A failure shows at the next read.
                let _ = client.flush();
                if let Some(begun) = begun {
                    wait(client);
                    let ms = begun.elapsed().as_secs_f64() * 1e3;
                    self.pace.learn(*count as u64 * steps as u64, ms);
                }
            }
        }
    }

    /// An empty image for `s`, with its camera: (camera, image, words).
    fn canvas(&mut self, client: &Client, s: &Sight) -> (Handle, Handle, usize) {
        let words = s.size.0 as usize * s.size.1 as usize * 2;
        if self.image.as_ref().is_none_or(|(_, w)| *w != words) {
            self.image = Some((client.empty(words * 4), words));
        }
        let (image, _) = self.image.clone().expect("made");
        fill(client, &image, 0, words, 0);
        let mut cam = s.view_proj.to_vec();
        // The kernel's time is that of a Sun with the mass 1.
        let fast = faster(self.heavies.sun());
        let tau = s.tau * fast;
        cam.extend_from_slice(&[s.size.0 as f32, s.size.1 as f32, tau as f32]);
        if let Some(s) = self.stand {
            cam.extend_from_slice(&s.eye);
            cam.extend_from_slice(&[s.gain, s.most, s.rush * fast as f32]);
            cam.extend_from_slice(&s.goes);
        }
        cam.resize(SHOWN, 0.0);
        for m in in_suns(self.heavies.sun(), &self.shown(s.tau)) {
            cam.extend([m.r.x, m.r.y, m.r.z, m.v.x, m.v.y, m.v.z].map(|x| x as f32));
        }
        cam.resize(SIZES, 0.0);
        cam.extend(self.stand.map_or([0.0; 2], |s| s.sizes));
        cam.resize(CAM, 0.0);
        (upload_f32(client, &cam), image, words)
    }

    /// The bodies `tau` into the next step.
    pub fn shown(&self, tau: f64) -> Vec<Moon> {
        self.heavies.shown(tau)
    }

    /// Draw the present moment.
    pub fn draw(&mut self, client: &Client, s: &Sight) {
        let (cam, image, words) = self.canvas(client, s);
        let nb = self.heavies.moons.list.len();
        let mut rows = vec![];
        let dt = self.heavies.dt();
        let sun = self.heavies.sun();
        row(sun, dt, self.before, &self.heavies.moons.list, &mut rows);
        let table = upload_f32(client, &rows);
        for (count, state) in &self.chunks {
            // SAFETY: as in [`Self::advance`].
            #[allow(unsafe_code)]
            unsafe {
                belt_light::launch_unchecked(
                    client,
                    CubeCount::Static((*count as u32).div_ceil(CUBE), 1, 1),
                    CubeDim::new_1d(CUBE),
                    arg(state, count * WORDS),
                    arg(&table, rows.len()),
                    arg(&cam, CAM),
                    arg(&image, words),
                    *count as u32,
                    nb as u32,
                );
            }
            let _ = client.flush();
        }
    }

    /// The counters last drawn, and how many: two planes of u32, asteroids
    /// bound to the Sun and the others, each asteroid [`UNITS`].
    pub fn image(&self) -> Option<(Handle, usize)> {
        self.image.clone()
    }

    pub fn read(&self, client: &Client) -> Vec<Asteroid> {
        let mut out = Vec::with_capacity(self.len());
        for (n, state) in &self.chunks {
            for w in read_u32(client, state, n * WORDS).as_chunks::<WORDS>().0 {
                out.push(Asteroid {
                    words: [w[0], w[1], w[2], w[3], w[4], w[5]],
                    tag: w[6],
                });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Submissions of a run on a card that needs `each` nanoseconds for an
    /// asteroid and step, and `after` times as many once a star has come. Returns
    /// the longest, in milliseconds.
    fn longest(mut pace: Pace, measures: bool, each: f64, after: f64, asteroids: usize) -> f64 {
        let mut most = 0.0f64;
        for launch in 0..2000 {
            let each = if launch > 1000 { each * after } else { each };
            let work = (pace.steps(asteroids) * asteroids) as u64;
            let ms = work as f64 * each * 1e-6;
            most = most.max(ms);
            if measures && pace.wait == 0 {
                pace.learn(work, ms);
            } else {
                pace.wait = pace.wait.saturating_sub(1);
            }
        }
        most
    }

    /// No submission comes near the two seconds after which Windows resets the
    /// driver, on any card; and a fast one gets all it can take.
    #[test]
    fn no_submission_takes_long_on_any_card() {
        const RTX: f64 = 0.06;
        for asteroids in [1000, 1_000_000, 8_000_000] {
            for slower in [0.2, 1.0, 10.0, 50.0, 200.0] {
                for after in [1.0, 3.0, 10.0] {
                    let ms = longest(Pace::NEW, true, RTX * slower, after, asteroids);
                    // One step of one buffer is the least there is.
                    let least = asteroids as f64 * RTX * slower * after * 1e-6;
                    let limit = 400.0f64.max(least);
                    assert!(ms <= limit, "{asteroids}, {slower}, {after}: {ms} ms");
                }
            }
        }
        // As it was: the same for every card.
        let fixed = Pace {
            work: MOST_WORK,
            ..Pace::NEW
        };
        assert!(longest(fixed, false, RTX * 50.0, 3.0, 1_000_000) > 2000.0);
        let mut fast = Pace::NEW;
        for _ in 0..10 {
            let work = fast.steps(1_000_000) as u64 * 1_000_000;
            fast.learn(work, work as f64 * RTX * 1e-6);
        }
        assert_eq!(fast.work, MOST_WORK);
        // A second of something else on the card, and it recovers.
        fast.learn(MOST_WORK, 1000.0);
        assert!(fast.work < MOST_WORK / 10);
        for _ in 0..10 {
            fast.learn(fast.work, fast.work as f64 * RTX * 1e-6);
        }
        assert_eq!(fast.work, MOST_WORK);
    }
}
