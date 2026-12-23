//! Steps about the moons (ADR-046, docs/NEAR-MOON.md): the kernel that steps
//! the ring once a moon has been moved or others have joined it. Files from
//! before it existed play back with the kernels they were made with.
//!
//! [`wh_near`] is [`crate::moons`]'s kernel with one thing more. A step that
//! would bring a tracer within a Hill radius of a moon follows an exact orbit
//! about that moon, with the planet's tide and the other moons as the kick.
//! Every other step has the arithmetic of `wh_polar`. In f32 on the CPU it is
//! [`cosmos_reference::near::Tracer`], which says how the orbit is solved.

// `x == x` is the kernels' NaN test (as in `wh`), and kernels clamp by hand.
// A kernel's variable needs a value before its branches give it one.
#![allow(clippy::eq_op, clippy::manual_clamp, unused_assignments)]

use crate::compact::{CAM, Chunk, Compact, MOST_WORK, View, add_light, groups, plan_for};
use crate::context::Client;
use crate::moons::{Mover, Start};
use crate::packing::{Orbit, orbit_at};
use crate::wh::{CUBE, MAX_NEWTON, arg, closest2, turn_angle, upload_f32, upload_u32};
use cosmos_core::run4::MoonEvent;
use cosmos_reference::moons::Moon;
use cosmos_reference::near::{self, GONE, REACH, Rows};
use cubecl::prelude::*;

/// Floats per moon and moment: [`cosmos_reference::near::Row::words`].
pub(crate) const ROW: usize = 8;
const PI: f32 = std::f32::consts::PI;
/// No moon.
const NONE: u32 = 99;

/// What a step of this kernel may take, in steps of the shipped one: with
/// steps about a moon in one part, and in several. Measured at most 2.0 and 2.8.
const COST: [u64; 2] = [2, 3];

// ---------------------------------------------------------------- kernels

#[derive(CubeType, Clone, Copy)]
struct Stumpff {
    g0: f32,
    g1: f32,
    g3: f32,
}

/// G₀ and G₁ at x/2, and G₃ at x.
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

/// Position, velocity, and the closest distance on the way there.
#[derive(CubeType, Clone, Copy)]
pub(crate) struct Place {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub near: f32,
}

/// Motion about a point of mass 1 for a time `h`, for any kind of orbit:
/// [`cosmos_reference::near::single::about_moon`], line by line.
#[cube]
pub(crate) fn about_moon(px: f32, py: f32, vx: f32, vy: f32, h: f32) -> Place {
    let r0 = f32::sqrt(px * px + py * py);
    let sigma = px * vx + py * vy;
    let l = px * vy - py * vx;
    let alpha = 2.0f32 / r0 - (vx * vx + vy * vy);
    let y = f32::sqrt(f32::abs(alpha));

    let ec = 1.0f32 - alpha * r0;
    let mut e = 0.0f32;
    if alpha > 0.0f32 {
        e = f32::max(f32::sqrt(ec * ec + alpha * sigma * sigma), 1.0e-12f32);
    } else {
        e = f32::sqrt(1.0f32 - alpha * l * l);
    }
    let q = l * l / (1.0f32 + e);

    // Where the tracer is on its orbit, and the time since the closest point.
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
    let t1 = t0 + h;
    let mut t = t1;
    if alpha > 0.0f32 {
        let turn = 2.0f32 * PI / (alpha * y);
        t -= turn * f32::floor(t / turn + 0.5f32);
    }

    // Newton's rule from above.
    let late = f32::abs(t);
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
    for _ in 0..near::single::MOST {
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
    if t < 0.0f32 {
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
    let c = (p * p - m * m) * n;
    let s = 2.0f32 * p * m * n;
    let ox = px / r0;
    let oy = py / r0;
    let ux = c * ox - s * oy;
    let uy = s * ox + c * oy;
    let out = 2.0f32 * e * a * b / r1;
    let round = l / r1;
    let mut near = f32::min(r0, r1);
    if t0 < 0.0f32 && t1 > 0.0f32 {
        near = q;
    }
    Place {
        x: ux * r1,
        y: uy * r1,
        vx: ux * out - uy * round,
        vy: uy * out + ux * round,
        near,
    }
}

#[derive(CubeType, Clone, Copy)]
pub(crate) struct Pull {
    pub x: f32,
    pub y: f32,
}

/// What pulls a tracer at (`x`, `y`) from moon `j` away from that moon's own
/// path: the planet and the other moons, which are in `moons` from `row` on.
#[cube]
pub(crate) fn tide(moons: &[f32], row: u32, j: u32, x: f32, y: f32, #[comptime] nm: u32) -> Pull {
    let m = (row + j * 8u32) as usize;
    let qx = moons[m];
    let qy = moons[m + 1];
    let rx = x + qx;
    let ry = y + qy;
    let r2 = rx * rx + ry * ry;
    let q2 = qx * qx + qy * qy;
    let a = 1.0f32 / (r2 * f32::sqrt(r2));
    let b = 1.0f32 / (q2 * f32::sqrt(q2));
    let mut gx = qx * b - rx * a;
    let mut gy = qy * b - ry * a;
    if comptime![nm > 1u32] {
        #[unroll]
        for i in 0..nm {
            let o = (row + i * 8u32) as usize;
            if i != j && moons[o + 2] > 0.0f32 {
                let dx = moons[o] - qx;
                let dy = moons[o + 1] - qy;
                let ex = dx - x;
                let ey = dy - y;
                let e2 = ex * ex + ey * ey;
                let d2 = dx * dx + dy * dy;
                let a = moons[o + 2] / (e2 * f32::sqrt(e2));
                let b = moons[o + 2] / (d2 * f32::sqrt(d2));
                gx += ex * a - dx * b;
                gy += ey * a - dy * b;
            }
        }
    }
    Pull { x: gx, y: gy }
}

/// A tracer's changing part.
#[derive(CubeType, Clone, Copy)]
struct Now {
    dr: f32,
    u: f32,
    w: f32,
    ph: f32,
}

/// Position and velocity relative to the planet in the compact layout, when
/// the tracer's clock shows `angle`.
#[cube]
fn compact(x: f32, y: f32, vx: f32, vy: f32, r0: f32, vc: f32, angle: f32) -> Now {
    let d = f32::sqrt(x * x + y * y);
    let ux = x / d;
    let uy = y / d;
    let ca = f32::cos(angle);
    let sa = f32::sin(angle);
    Now {
        dr: d / r0 - 1.0f32,
        u: (vx * ux + vy * uy) / vc,
        w: (vy * ux - vx * uy) / vc - 1.0f32,
        ph: f32::atan2(uy * ca - ux * sa, ux * ca + uy * sa),
    }
}

/// One whole step about moon `j`: where it ends relative to the planet, and (its
/// closest distance / the marking distance)². `row`: the moons at its start.
/// Behind them is room for `parts` moments a step. A step uses all of them as
/// its parts, or if the mass in the second is negative, it has one part.
/// (`c`, `s`, `rr`): where the tracer is.
#[cube]
#[allow(clippy::too_many_arguments)]
fn step_about(
    moons: &[f32],
    row: u32,
    j: u32,
    parts: u32,
    c: f32,
    s: f32,
    rr: f32,
    u: f32,
    w: f32,
    vc: f32,
    dt: f32,
    #[comptime] nm: u32,
) -> Place {
    // For one part there is a row there too: the end of the step.
    let mut own = 1u32;
    let mut stride = 0u32;
    if parts > 1u32 && moons[(row + nm * 8u32 + 2u32) as usize] < 0.0f32 {
        stride = parts * nm * 8u32;
    } else {
        own = parts;
        stride = nm * 8u32;
    }
    let m = (row + j * 8u32) as usize;
    let root = f32::sqrt(moons[m + 2]);
    let h = dt / f32::cast_from(own);
    let half = 0.5f32 * h;
    let vr = vc * u;
    let vt = vc * (1.0f32 + w);
    let mut x = rr * c - moons[m];
    let mut y = rr * s - moons[m + 1];
    let mut vx = vr * c - vt * s - moons[m + 5];
    let mut vy = vr * s + vt * c - moons[m + 6];
    let mut near = 1.0e30f32;
    let g = tide(moons, row, j, x, y, nm);
    let mut gx = g.x;
    let mut gy = g.y;
    for part in 1..own + 1u32 {
        vx += gx * half;
        vy += gy * half;
        let to = about_moon(x, y, vx / root, vy / root, h * root);
        if to.near < near {
            near = to.near;
        }
        x = to.x;
        y = to.y;
        let g = tide(moons, row + part * stride, j, x, y, nm);
        gx = g.x;
        gy = g.y;
        vx = to.vx * root + gx * half;
        vy = to.vy * root + gy * half;
    }
    let e = (row + own * stride + j * 8u32) as usize;
    Place {
        x: x + moons[e],
        y: y + moons[e + 1],
        vx: vx + moons[e + 5],
        vy: vy + moons[e + 6],
        near: near * near * moons[m + 4],
    }
}

/// The pull of all moons at one place, and what comes with it.
#[derive(CubeType, Clone, Copy)]
pub(crate) struct Look {
    pub ax: f32,
    pub ay: f32,
    /// The moon to take the next step about, or [`NONE`]: the nearest of those
    /// that the tracer would come within reach of, going straight on.
    pub about: u32,
}

/// `moons` from `row` on, felt at polar (`rr`, `c`, `s`) with speeds (`u`, `w`).
#[cube]
#[allow(clippy::too_many_arguments)]
pub(crate) fn look(
    moons: &[f32],
    row: u32,
    c: f32,
    s: f32,
    rr: f32,
    u: f32,
    w: f32,
    vc: f32,
    dt: f32,
    #[comptime] nm: u32,
) -> Look {
    let mut ax = 0.0f32;
    let mut ay = 0.0f32;
    let mut best = 3.0e38f32;
    let mut about = 99u32; // NONE
    let vr = vc * u;
    let vt = vc * (1.0f32 + w);
    let vx = vr * c - vt * s;
    let vy = vr * s + vt * c;
    #[unroll]
    for j in 0..nm {
        let m = (row + j * 8u32) as usize;
        if moons[m + 2] > 0.0f32 {
            let dx = moons[m] - rr * c;
            let dy = moons[m + 1] - rr * s;
            let d2 = dx * dx + dy * dy;
            let g = moons[m + 2] / (d2 * f32::sqrt(d2));
            ax += dx * g - moons[m] * moons[m + 3];
            ay += dy * g - moons[m + 1] * moons[m + 3];
            let ex = (moons[m + 5] - vx) * dt;
            let ey = (moons[m + 6] - vy) * dt;
            let l2 = ex * ex + ey * ey;
            let b = -(dx * ex + dy * ey);
            let reach = moons[m + 7];
            // Within reach now, at the end, or in between.
            let near = d2 < reach
                || d2 - 2.0f32 * b + l2 < reach
                || (b > 0.0f32 && b < l2 && (d2 - reach) * l2 < b * b);
            if near && d2 < best {
                best = d2;
                about = j;
            }
        }
    }
    Look { ax, ay, about }
}

/// [`crate::moons`]'s kernel with steps about the moons. `moons`: [`ROW`]
/// floats for each of `nm` moons, with room for `parts` moments a step.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn wh_near(
    state: &mut [f32],
    params: &[u32],
    clock: &[u32],
    moons: &[f32],
    flags: &mut [u32],
    near: &mut [f32],
    ends: &[u32],
    cam: &[f32],
    image: &[Atomic<u32>],
    n: u32,
    k0: u32,
    eoff: u32,
    nb: u32,
    mbase: u32,
    parts: u32,
    dt: f32,
    nan: f32,
    #[comptime] nm: u32,
    #[comptime] marking: bool,
    #[comptime] orbits: bool,
    #[comptime] draw: bool,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 4) as usize;
        let mut dr = state[b];
        let mut u = state[b + 1];
        let mut w = state[b + 2];
        let mut ph = state[b + 3];
        let Orbit {
            r0,
            vc,
            h,
            turn0,
            rate,
        } = orbit_at(params, clock, i, orbits);
        let packed = flags[i as usize];
        let mut it_max = packed & 31u32;
        let mut failed = (packed >> 5u32) & 1u32;
        let mut nonfinite = (packed >> 6u32) & 1u32;
        let mut mark = (packed >> 7u32) & 3u32;
        let mut met = packed >> 9u32;
        let nearest = near[i as usize];
        let mut nmin = nearest;
        let stride = nm * 8u32;

        let mut kb0 = k0;
        for bi in 0..nb {
            let kb1 = ends[(eoff + bi) as usize];

            // Position at kb0 and opening half kick.
            let mut th = turn_angle(turn0 + kb0 * rate) + ph;
            let mut c = f32::cos(th);
            let mut s = f32::sin(th);
            let mut rr = r0 * (1.0f32 + dr);
            let row = (kb0 - mbase) * parts * stride;
            #[unroll]
            for j in 0..nm {
                let m = (row + j * 8u32) as usize;
                if moons[m + 2] > 0.0f32 {
                    let dx = moons[m] - rr * c;
                    let dy = moons[m + 1] - rr * s;
                    let q = (dx * dx + dy * dy) * moons[m + 4];
                    if q < nmin {
                        nmin = q;
                    }
                }
            }
            let mut about = 99u32; // NONE
            if kb1 > kb0 {
                let l = look(moons, row, c, s, rr, u, w, vc, dt, nm);
                about = l.about;
                if about == NONE {
                    let hk = 0.5f32 * dt / vc;
                    u += (l.ax * c + l.ay * s) * hk;
                    w += (l.ay * c - l.ax * s) * hk;
                }
            }

            // Where the last step ended.
            let mut rr0 = rr;
            let mut c0 = c;
            let mut s0 = s;

            for k in kb0..kb1 {
                let was = about;
                let next = turn_angle(turn0 + (k + 1) * rate);
                if about < NONE {
                    let from = (k - mbase) * parts * stride;
                    let to = step_about(moons, from, about, parts, c, s, rr, u, w, vc, dt, nm);
                    let now = compact(to.x, to.y, to.vx, to.vy, r0, vc, next);
                    dr = now.dr;
                    u = now.u;
                    w = now.w;
                    ph = now.ph;
                    if to.near < nmin {
                        nmin = to.near;
                    }
                } else {
                    // Drift: residual Kepler advance by h (units r₀, v_c).
                    let r1 = 1.0f32 + dr;
                    let dv = 2.0f32 * w + w * w + u * u;
                    let di = -2.0f32 * dr / r1 - dv;
                    let ia = 1.0f32 + di;
                    let mut ok = ia > 0.0;
                    let root = f32::sqrt(ia);
                    let ec = dr + r1 * dv;
                    let es = r1 * u * root;
                    let dm = h * (di * root + di / (root + 1.0f32));
                    let mut dz = dm;
                    let mut iters = 0u32;
                    let mut conv = false;
                    if ok {
                        for _ in 0..MAX_NEWTON {
                            let sn = f32::sin(h + dz);
                            let cs = f32::cos(h + dz);
                            let delta = (dz - dm - ec * sn + es * (1.0f32 - cs))
                                / (1.0f32 - ec * cs + es * sn);
                            dz -= delta;
                            iters += 1;
                            if f32::abs(delta) <= 4.0f32 * 1.1920929e-7f32 * (1.0f32 + f32::abs(dz))
                            {
                                conv = true;
                            }
                            if conv {
                                break;
                            }
                        }
                    }
                    ok = ok && conv;
                    if iters > it_max {
                        it_max = iters;
                    }
                    if ok {
                        let sn = f32::sin(h + dz);
                        let cs = f32::cos(h + dz);
                        let ec2 = ec * cs - es * sn;
                        let es2 = ec * sn + es * cs;
                        let rp = (-ec2 - di) / ia;
                        let up = es2 / ((1.0f32 + rp) * root);
                        let wp = (dr + r1 * w - rp) / (1.0f32 + rp);
                        let kk = 1.0f32 + f32::sqrt(1.0f32 - ec * ec - es * es);
                        let corr =
                            2.0f32 * (f32::atan(es2 / (kk - ec2)) - f32::atan(es / (kk - ec)));
                        dr = rp;
                        u = up;
                        w = wp;
                        ph = ph + dz + corr;
                    } else if ia > 0.0f32 || rr < GONE {
                        // The other solver takes any orbit.
                        let vr = vc * u;
                        let vt = vc * (1.0f32 + w);
                        let vx = vr * c - vt * s;
                        let vy = vr * s + vt * c;
                        let to = about_moon(rr * c, rr * s, vx, vy, dt);
                        let now = compact(to.x, to.y, to.vx, to.vy, r0, vc, next);
                        dr = now.dr;
                        u = now.u;
                        w = now.w;
                        ph = now.ph;
                    } else {
                        failed = 1u32;
                        dr = nan;
                        u = dr;
                        w = dr;
                        ph = dr;
                    }
                }

                // Kick at k+1.
                th = next + ph;
                c = f32::cos(th);
                s = f32::sin(th);
                rr = r0 * (1.0f32 + dr);
                let mut q = 1.0e30f32;
                let row = (k + 1 - mbase) * parts * stride;
                #[unroll]
                for j in 0..nm {
                    let m = (row + j * 8u32) as usize;
                    if moons[m + 2] > 0.0f32 {
                        let dx = moons[m] - rr * c;
                        let dy = moons[m + 1] - rr * s;
                        let was = (row + j * 8u32 - parts * stride) as usize;
                        let ox = moons[was] - rr0 * c0;
                        let oy = moons[was + 1] - rr0 * s0;
                        let c2 = closest2(ox, oy, 0.0f32, dx, dy, 0.0f32) * moons[m + 4];
                        if c2 < q {
                            q = c2;
                        }
                    }
                }
                if q < 1.0f32 && met < 8388607u32 {
                    met += 1u32;
                }
                if q < nmin {
                    nmin = q;
                }
                rr0 = rr;
                c0 = c;
                s0 = s;
                // The closing half of this step and the opening half of the
                // next, each only if that step is about the planet.
                let l = look(moons, row, c, s, rr, u, w, vc, dt, nm);
                about = 99u32;
                if k + 1 < kb1 {
                    about = l.about;
                }
                let closing = was == NONE;
                let opening = k + 1 < kb1 && about == NONE;
                if closing || opening {
                    let mut hk = 0.5f32 * dt / vc;
                    if closing && opening {
                        hk = dt / vc;
                    }
                    u += (l.ax * c + l.ay * s) * hk;
                    w += (l.ay * c - l.ax * s) * hk;
                }
            }
            if !(dr == dr && u == u && w == w && ph == ph) {
                nonfinite = 1;
            }
            kb0 = kb1;
        }
        if comptime![marking] {
            if mark == 0u32 && nmin < 1.0f32 {
                mark = 1u32;
            }
            let finite = f32::abs(dr) < f32::MAX
                && f32::abs(u) < f32::MAX
                && f32::abs(w) < f32::MAX
                && f32::abs(ph) < f32::MAX;
            if mark > 0u32 && !finite {
                mark = 2u32;
                dr = nan;
                u = nan;
                w = nan;
                ph = nan;
                it_max = 0u32;
                failed = 0u32;
                nonfinite = 0u32;
                met = 0u32;
                nmin = f32::MAX;
            }
        }
        state[b] = dr;
        state[b + 1] = u;
        state[b + 2] = w;
        state[b + 3] = ph;
        let now = it_max + (failed << 5u32) + (nonfinite << 6u32) + (mark << 7u32) + (met << 9u32);
        if now != packed {
            flags[i as usize] = now;
        }
        if nmin != nearest {
            near[i as usize] = nmin;
        }
        if comptime![draw] {
            let th = turn_angle(turn0 + kb0 * rate) + ph;
            add_light(cam, image, r0 * (1.0f32 + dr), th, vc, u, w, mark);
        }
    }
}

// ------------------------------------------------------------------ host

/// Bytes uploaded to step `batches`, with room for `parts` moments a step.
pub(crate) fn expected_upload_bytes(moons: usize, parts: usize, batches: &[u64]) -> u64 {
    let steps = batches.iter().sum::<u64>();
    if steps == 0 {
        return 0;
    }
    let rows = (moons * ROW) as u64 * (steps * parts as u64 + 1);
    4 * (rows.max(1) + batches.iter().filter(|&&b| b > 0).count() as u64)
}

/// The most parts that a step about a moon may take before a moon is changed.
pub(crate) fn parts(mover: &Mover) -> usize {
    match mover {
        Mover::Moons(m) => near::most_parts(m),
        Mover::OneMoon(p) => near::orbit_parts(p),
    }
}

/// Step `store` through the recorded `batches` as [`crate::moons`] does.
/// Returns the bytes uploaded, the dispatches issued and the step reached.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run(
    client: &Client,
    store: &Compact,
    mover: &mut Mover,
    marking: bool,
    ended: &mut Vec<MoonEvent>,
    from: &Start,
    batches: &[u64],
    may_draw: bool,
) -> (u64, u64, u64) {
    let cost = COST[(parts(mover) > 1) as usize];
    let (plan, ends, end) = plan_for(store.chunks[0].n, from.step, batches, cost);
    if plan.is_empty() {
        return (0, 0, from.step);
    }
    let steps = end - from.step;
    let rows = match mover {
        Mover::OneMoon(p) => {
            let limit = from.encounter_radius;
            Rows::orbit(p, limit, from.dt, from.step, steps, None, REACH)
        }
        Mover::Moons(m) => {
            let say = |k, e: cosmos_reference::moons::Ended| ended.push(e.event(k));
            Rows::follow(m, from.step, steps, None, REACH, say)
        }
    };
    let (nm, parts) = (rows.count, rows.parts);
    let mut words: Vec<f32> = rows.rows.iter().flat_map(|r| r.words()).collect();
    if words.is_empty() {
        words.push(0.0);
    }
    let view = may_draw.then(|| store.take_wanted()).flatten();
    let canvas = view.map(|v: View| {
        let shown = match &*mover {
            Mover::Moons(m) => m.ahead(v.tau),
            Mover::OneMoon(p) => {
                let t = end as f64 * from.dt + v.tau;
                Moon::first(p, t).into_iter().collect()
            }
        };
        store.canvas(client, &v, &shown)
    });
    let moons = upload_f32(client, &words);
    let ends_h = upload_u32(client, &ends);
    let none = (store.no_camera.clone(), store.no_image.clone(), 1);
    let mut dispatches = 0;
    for c in &store.chunks {
        let mut k0 = from.step;
        for (d, &(first, nb, steps)) in plan.iter().enumerate() {
            let onto = canvas.as_ref().filter(|_| d + 1 == plan.len());
            let (cam, image, pixels) = onto.unwrap_or(&none);
            let (params, clock) = c.orbits();
            // SAFETY: as in [`Compact::run`], with rows for every moon, and room
            // for all parts of each step from the first to the end of the last.
            #[allow(unsafe_code)]
            unsafe {
                wh_near::launch_unchecked(
                    client,
                    groups(c.n, CUBE),
                    CubeDim::new_1d(CUBE),
                    arg(&c.state, c.n * 4),
                    params,
                    clock,
                    arg(&moons, words.len()),
                    arg(&c.flags, c.n),
                    arg(&c.emin, c.n),
                    arg(&ends_h, ends.len()),
                    arg(cam, CAM),
                    arg(image, *pixels),
                    c.n as u32,
                    k0 as u32,
                    first as u32,
                    nb as u32,
                    from.step as u32,
                    parts as u32,
                    from.dt as f32,
                    f32::NAN,
                    nm as u32,
                    marking,
                    c.packed,
                    onto.is_some(),
                );
            }
            // Never two long dispatches in one submission.
            let work = c.n as u64 * steps * cost;
            store.queued(
                client,
                if work > MOST_WORK / 2 {
                    MOST_WORK
                } else {
                    work
                },
            );
            k0 += steps;
            dispatches += 1;
        }
    }
    if let Some(v) = view {
        store.now_shows(v, end, from.edits);
    }
    ((words.len() + ends.len()) as u64 * 4, dispatches, end)
}

/// Compile [`wh_near`] for `moons` moons ahead of its first use. Launched over
/// no tracers: nothing is written.
pub(crate) fn prepare(client: &Client, c: &Chunk, moons: usize, draw: bool) {
    let floats = || client.empty(CAM * 4);
    let (rows, cam) = (floats(), floats());
    let (ends, image) = (client.empty(4), client.empty(4));
    let (params, clock) = c.orbits();
    // SAFETY: over no tracers the kernel reads and writes nothing.
    #[allow(unsafe_code)]
    unsafe {
        wh_near::launch_unchecked(
            client,
            CubeCount::Static(1, 1, 1),
            CubeDim::new_1d(CUBE),
            arg(&c.state, c.n * 4),
            params,
            clock,
            arg(&rows, CAM),
            arg(&c.flags, c.n),
            arg(&c.emin, c.n),
            arg(&ends, 1),
            arg(&cam, CAM),
            arg(&image, 1),
            0,
            0,
            0,
            0,
            0,
            1,
            0.0,
            f32::NAN,
            moons as u32,
            true,
            c.packed,
            draw,
        );
    }
}
