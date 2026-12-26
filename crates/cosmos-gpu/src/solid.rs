//! Moons that ring particles splash off (ADR-043, docs/COLLISIONS.md).
//!
//! **Exploratory and off by default.** [`wh_solid`] is [`crate::moons`]'s kernel
//! with two additions. A particle whose way through a step meets a moon's drawn
//! disc leaves from that point by the rule in [`cosmos_reference::splash`], and
//! flies on for the rest of the step. And because a splash goes up as well as
//! sideways, one more word per particle holds the tilt of its orbit.
//!
//! **The tilt.** A particle's state still says where it is along its orbit, how
//! far out and how fast. The word says how the orbit lies: the lower half where
//! it rises through the ring's plane, in 1/65,536 turn, the upper half how steep,
//! in 1/65,535 of half a turn. 0 is flat, and a splash is never exactly flat, so
//! the word also says which particles have been hit. Between hits it does not
//! change: the pull of a moon out of the orbit's plane is left out.
//!
//! **Between steps.** In slow motion a step lasts many frames, and a particle
//! must not jump when it ends. So drawing works out the coming step with the
//! same code and stops it on the way: a particle meets the moon, and leaves it,
//! at the right moment. Nothing of that is written back. The pull of the moons
//! comes evenly there, and the tint by and by ([`crate::between`]).
//!
//! **Long batches** go to the graphics card in pieces, because Windows resets a
//! driver that is busy for two seconds ([`MOST_WORK`]). The pieces end with the
//! same bits as the whole ([`split_kick`]).
//!
//! Like [`crate::compact`], the kernels run without bounds checks, read packed
//! orbits, and write a warning, a closest approach or a tilt only when it changes.
//!
//! Runs without solid moons do not come here.

// `x == x` is the kernels' NaN test (as in `wh`), and kernels clamp by hand. An
// `if` that is settled when the kernel is built stands alone.
#![allow(clippy::eq_op, clippy::manual_clamp, clippy::collapsible_if)]

use crate::between::{comes_close, evenly};
use crate::compact::{CAM, Chunk, Compact, Dispatch, Spot, UNITS, View, fill, fuse, groups};
use crate::contacts::{self, Contacts, Zoned, enter, in_zone, there, touched};
use crate::context::Client;
use crate::light::{FOUR, Pairs, SUMS, WAY, add_pairs, half};
use crate::moons::Start;
use crate::packing::{Orbit, orbit_at};
use crate::ring::FUSE_MAX_STEPS;
use crate::wh::{
    CUBE, MAX_NEWTON, arg, closest2, read_f32, read_u32, turn_angle, upload_f32, upload_u32,
};
use cosmos_core::run4::MoonEvent;
use cosmos_reference::moons::{MAX_MOONS, Moon, Moons, disc_radius};
use cosmos_reference::splash::{FASTEST, SCATTER, SHINE, SLOWEST};
use cubecl::prelude::*;
use cubecl::server::Handle;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Four floats, which the card reads at once.
type V4 = Vector<f32, Const<4>>;
/// Floats per moon and step: x, y, the radius of its disc and G m; then
/// G m / |r|³, 1 / (marking distance)² and the velocity. A slot with radius 0
/// has no moon.
const ROW: usize = 8;
/// Floats for the moons at a step and at the next, for drawing in between.
const COMING: usize = 2 * MAX_MOONS * ROW;
/// How fast the ring around a moon comes nearer to it at most, beside the moon's
/// own speed through the ring: orbits further in are faster, and not all are
/// round. And how much faster a particle does that a moon has disturbed.
const RING_SHEAR: f64 = 0.35;
const DISTURBED: f32 = 0.45;
/// With the exact path near moons, drawing with two writes per particle is
/// faster up to this many. At 50 million it saves 0.4 ms with four and costs
/// 0.8 ms with six and 2 ms with eight; why is not known. Without the exact path
/// it always saves 0.8 to 1 ms.
const MOST_FINE: usize = 4;
pub(crate) const TURN: f32 = std::f32::consts::TAU;
pub(crate) const HALF_TURN: f32 = std::f32::consts::PI;

/// The Kepler drift of `wh_moons` by the angle `h`. Returns δr, u, w, Δz, the
/// correction, the iterations, and whether it settled.
///
/// The solver has two forms, because the driver rounds some sums in another order
/// if one is used everywhere, and runs must stay the same. `often`: leave the
/// loop as soon as it settles, as `wh_moons` does.
#[cube]
pub(crate) fn drift(
    dr: f32,
    u: f32,
    w: f32,
    h: f32,
    #[comptime] often: bool,
) -> (f32, f32, f32, f32, f32, u32, bool) {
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
            if comptime![often] {
                let sn = f32::sin(h + dz);
                let cs = f32::cos(h + dz);
                let delta = (dz - dm - ec * sn + es * (1.0f32 - cs)) / (1.0f32 - ec * cs + es * sn);
                dz -= delta;
                iters += 1;
                if f32::abs(delta) <= 4.0f32 * 1.1920929e-7f32 * (1.0f32 + f32::abs(dz)) {
                    conv = true;
                }
                if conv {
                    break;
                }
            } else if !conv {
                let sn = f32::sin(h + dz);
                let cs = f32::cos(h + dz);
                let delta = (dz - dm - ec * sn + es * (1.0f32 - cs)) / (1.0f32 - ec * cs + es * sn);
                dz -= delta;
                iters += 1;
                if f32::abs(delta) <= 4.0f32 * 1.1920929e-7f32 * (1.0f32 + f32::abs(dz)) {
                    conv = true;
                }
            }
        }
    }
    ok = ok && conv;
    let mut rp = 0.0f32;
    let mut up = 0.0f32;
    let mut wp = 0.0f32;
    let mut corr = 0.0f32;
    if ok {
        let sn = f32::sin(h + dz);
        let cs = f32::cos(h + dz);
        let ec2 = ec * cs - es * sn;
        let es2 = ec * sn + es * cs;
        rp = (-ec2 - di) / ia;
        up = es2 / ((1.0f32 + rp) * root);
        wp = (dr + r1 * w - rp) / (1.0f32 + rp);
        let kk = 1.0f32 + f32::sqrt(1.0f32 - ec * ec - es * es);
        corr = 2.0f32 * (f32::atan(es2 / (kk - ec2)) - f32::atan(es / (kk - ec)));
    }
    (rp, up, wp, dz, corr, iters, ok)
}

/// `lowbias32` from skeeto/hash-prospector (Chris Wellons, Unlicense).
#[cube]
pub(crate) fn mix(x: u32) -> u32 {
    let mut v = x;
    v ^= v >> 16u32;
    v *= 0x7feb352du32;
    v ^= v >> 15u32;
    v *= 0x846ca68bu32;
    v ^= v >> 16u32;
    v
}

/// The upper 24 bits as a number in [0, 1), exactly.
#[cube]
pub(crate) fn chance(h: u32) -> f32 {
    f32::cast_from(h >> 8u32) * 5.960_464_5e-8f32
}

/// How an orbit lies: cosine and sine of where it rises, and of how steep it is.
#[cube]
fn lie(tilt: u32) -> (f32, f32, f32, f32) {
    let mut cn = 1.0f32;
    let mut sn = 0.0f32;
    let mut ci = 1.0f32;
    let mut si = 0.0f32;
    if tilt > 0u32 {
        let node = f32::cast_from(tilt & 65535u32) * (TURN / 65536.0f32);
        let steep = f32::cast_from(tilt >> 16u32) * (HALF_TURN / 65535.0f32);
        cn = f32::cos(node);
        sn = f32::sin(node);
        ci = f32::cos(steep);
        si = f32::sin(steep);
    }
    (cn, sn, ci, si)
}

/// Unit vectors outwards and forwards at the angle `th` of an orbit that lies
/// like [`lie`] says. For a flat one: (cos, sin, 0) and (-sin, cos, 0).
#[cube]
fn frame(th: f32, cn: f32, sn: f32, ci: f32, si: f32) -> (f32, f32, f32, f32, f32, f32) {
    let c = f32::cos(th);
    let s = f32::sin(th);
    let a = c * cn + s * sn;
    let b = s * cn - c * sn;
    (
        a * cn - b * ci * sn,
        a * sn + b * ci * cn,
        b * si,
        0.0f32 - b * cn - a * ci * sn,
        a * ci * cn - b * sn,
        a * si,
    )
}

/// G m / d³ at the squared distance `d2`, and inside the disc of radius `rad` what
/// a ball of even density has there. Only particles that a moon was set down on
/// are inside. A point would throw them out of the ring.
#[cube]
fn over_cube(gm: f32, d2: f32, rad: f32) -> f32 {
    let mut far = d2;
    if far < rad * rad {
        far = rad * rad;
    }
    gm / (far * f32::sqrt(far))
}

/// The pull of the moons at `row` on a particle, as they pull on the ring.
#[cube]
fn pull(moons: &[V4], row: u32, x: f32, y: f32, z: f32, #[comptime] nm: u32) -> (f32, f32, f32) {
    let mut ax = 0.0f32;
    let mut ay = 0.0f32;
    let mut az = 0.0f32;
    #[unroll]
    for j in 0..nm {
        let m = (row + j * 2u32) as usize;
        let one = moons[m];
        let gm = one.extract(3usize);
        if gm > 0.0f32 {
            let mx = one.extract(0usize);
            let my = one.extract(1usize);
            let ind = moons[m + 1].extract(0usize);
            let dx = mx - x;
            let dy = my - y;
            let dz = 0.0f32 - z;
            let g = over_cube(gm, dx * dx + dy * dy + dz * dz, one.extract(2usize));
            ax += dx * g - mx * ind;
            ay += dy * g - my * ind;
            az += dz * g;
        }
    }
    (ax, ay, az)
}

/// When the straight way from `o` to `d` (moon minus particle) enters the
/// sphere of radius `rad`, as a share of it: 0 if it starts inside, 2 if never.
#[cube]
fn enters(ox: f32, oy: f32, oz: f32, dx: f32, dy: f32, dz: f32, rad: f32) -> f32 {
    let ex = dx - ox;
    let ey = dy - oy;
    let ez = dz - oz;
    let a = ex * ex + ey * ey + ez * ez;
    let b = ox * ex + oy * ey + oz * ez;
    let c = ox * ox + oy * oy + oz * oz - rad * rad;
    let root = b * b - a * c;
    let mut at = 2.0f32;
    if c <= 0.0f32 {
        at = 0.0f32;
    } else if b < 0.0f32 && root > 0.0f32 {
        let t = (0.0f32 - b - f32::sqrt(root)) / a;
        if t <= 1.0f32 {
            at = t;
        }
    }
    at
}

/// A particle that meets the moon of row `m0` at the share `at` of the step it
/// is about to fly, at whose end that moon is at row `m1`: its state after the
/// share `part` of the step.
///
/// `start` is the angle of its clock when the step starts. Returns δr, u, w, the
/// angle along its orbit, the tilt, and whether it was hit: not if it is on its
/// way out, and then the rest means nothing. A failed solve gives NaN.
#[cube]
#[allow(clippy::too_many_arguments)]
fn splash(
    moons: &[V4],
    m0: u32,
    m1: u32,
    at: f32,
    part: f32,
    dr: f32,
    u: f32,
    w: f32,
    ph: f32,
    cn: f32,
    sn: f32,
    ci: f32,
    si: f32,
    start: f32,
    r0: f32,
    vc: f32,
    h: f32,
    dt: f32,
    number: u32,
    step: u32,
    nan: f32,
) -> (f32, f32, f32, f32, u32, bool) {
    // Where the particle is then, and how it moves.
    let (dra, ua, wa, dza, corra, _ia, oka) = drift(dr, u, w, at * h, false);
    let (rx, ry, rz, tx, ty, tz) = frame(start + at * h + ph + dza + corra, cn, sn, ci, si);
    let r = r0 * (1.0f32 + dra);
    let out = vc * ua;
    let along = vc * (1.0f32 + wa);
    let vx = out * rx + along * tx;
    let vy = out * ry + along * ty;
    let vz = out * rz + along * tz;

    // The moon then, on the cubic between its two rows.
    let one = moons[m0 as usize];
    let how = moons[(m0 + 1) as usize];
    let then = moons[m1 as usize];
    let hown = moons[(m1 + 1) as usize];
    let ax = one.extract(0usize);
    let ay = one.extract(1usize);
    let avx = how.extract(2usize);
    let avy = how.extract(3usize);
    let bx = then.extract(0usize);
    let by = then.extract(1usize);
    let bvx = hown.extract(2usize);
    let bvy = hown.extract(3usize);
    let rad = one.extract(2usize);
    let t = 1.0f32 - at;
    let k0 = t * t * (1.0f32 + 2.0f32 * at);
    let k1 = dt * at * t * t;
    let k2 = at * at * (1.0f32 + 2.0f32 * t);
    let k3 = dt * at * at * t;
    let mx = ax * k0 + avx * k1 + bx * k2 - bvx * k3;
    let my = ay * k0 + avy * k1 + by * k2 - bvy * k3;
    let slope = 6.0f32 * at * t / dt;
    let from = t * (1.0f32 - 3.0f32 * at);
    let to = at * (3.0f32 * at - 2.0f32);
    let mvx = (bx - ax) * slope + avx * from + bvx * to;
    let mvy = (by - ay) * slope + avy * from + bvy * to;

    let qx = r * rx - mx;
    let qy = r * ry - my;
    let qz = r * rz;
    let q = f32::sqrt(qx * qx + qy * qy + qz * qz);
    let nx = qx / q;
    let ny = qy / q;
    let nz = qz / q;
    let gx = vx - mvx;
    let gy = vy - mvy;
    let hit = oka && gx * nx + gy * ny + vz * nz < 0.0f32;

    let mut dr2 = nan;
    let mut u2 = nan;
    let mut w2 = nan;
    let mut th2 = nan;
    let mut tilt2 = 0u32;
    if hit {
        // The rule of `cosmos_reference::splash::leave`.
        let h1 = mix(number ^ mix(step));
        let h2 = mix(h1 + 0x9e3779b9u32);
        let h3 = mix(h2 + 0x9e3779b9u32);
        let up = 2.0f32 * chance(h1) - 1.0f32;
        let mut flat = 1.0f32 - up * up;
        if flat < 0.0f32 {
            flat = 0.0f32;
        }
        flat = f32::sqrt(flat);
        let turn = TURN * chance(h2);
        let mut ox = nx + SCATTER * flat * f32::cos(turn);
        let mut oy = ny + SCATTER * flat * f32::sin(turn);
        let mut oz = nz + SCATTER * up;
        let mut long = f32::sqrt(ox * ox + oy * oy + oz * oz);
        if long <= 1.0e-3f32 {
            ox = nx;
            oy = ny;
            oz = nz;
            long = 1.0f32;
        }
        let keep = SLOWEST + (FASTEST - SLOWEST) * chance(h3);
        let fast = keep * f32::sqrt(gx * gx + gy * gy + vz * vz) / long;
        let sx = mvx + ox * fast;
        let sy = mvy + oy * fast;
        let sz = oz * fast;
        let px = mx + nx * rad;
        let py = my + ny * rad;
        let pz = nz * rad;

        // The orbit it is on now: its plane, then its place in it.
        let lx = py * sz - pz * sy;
        let ly = pz * sx - px * sz;
        let lz = px * sy - py * sx;
        let lxy = f32::sqrt(lx * lx + ly * ly);
        let far = f32::sqrt(px * px + py * py + pz * pz);
        let mut steep = (f32::atan2(lxy, lz) * (65535.0f32 / HALF_TURN) + 0.5f32) as u32;
        if steep < 1u32 {
            steep = 1u32;
        }
        if steep > 65535u32 {
            steep = 65535u32;
        }
        let mut node = f32::atan2(lx, 0.0f32 - ly);
        if node < 0.0f32 {
            node += TURN;
        }
        let rises = ((node * (65536.0f32 / TURN) + 0.5f32) as u32) & 65535u32;
        tilt2 = steep * 65536u32 + rises;
        // Measured from the node as stored, so that rounding it moves nothing.
        node = f32::cast_from(rises) * (TURN / 65536.0f32);
        let (cn2, sn2, ci2, si2) = lie(tilt2);
        let on = px * cn2 + py * sn2;
        let off = (py * cn2 - px * sn2) * ci2 + pz * si2;
        let here = node + f32::atan2(off, on);

        let speed = f32::sqrt(lxy * lxy + lz * lz) / far;
        let rest = (part - at) * h;
        let (drb, ub, wb, dzb, corrb, _ib, okb) = drift(
            far / r0 - 1.0f32,
            (px * sx + py * sy + pz * sz) / (far * vc),
            speed / vc - 1.0f32,
            rest,
            false,
        );
        if okb {
            dr2 = drb;
            u2 = ub;
            w2 = wb;
            th2 = here + rest + dzb + corrb;
        }
    }
    (dr2, u2, w2, th2, tilt2, hit)
}

/// Where to draw a particle `tau` after step `k`, the radial and forward
/// velocity it has there, 1 if it has splashed by then, and whether it is tinted:
/// (x, y, z, u, w, 1, mark). `x`, `y`, `z` are its place at step `k`, and `start`
/// the angle of its clock.
///
/// `fine`: this is the coming step, stopped at `tau`. Without it a particle just
/// goes on round its orbit at the same distance, as in [`crate::compact`]. That
/// is enough when a step does not last longer than a frame or two, and cheaper.
#[cube]
#[allow(clippy::too_many_arguments)]
fn shown(
    coming: &[V4],
    dr: f32,
    u: f32,
    w: f32,
    ph: f32,
    tilt: u32,
    mark: u32,
    cn: f32,
    sn: f32,
    ci: f32,
    si: f32,
    start: f32,
    x: f32,
    y: f32,
    z: f32,
    r0: f32,
    vc: f32,
    h: f32,
    dt: f32,
    tau: f32,
    number: u32,
    k: u32,
    nan: f32,
    #[comptime] nm: u32,
    #[comptime] fine: bool,
) -> (f32, f32, f32, f32, f32, u32, u32) {
    let mut tint = mark;
    let mut px = x;
    let mut py = y;
    let mut pz = z;
    let mut pu = u;
    let mut pw = w;
    let mut wet = 0u32;
    if tilt > 0u32 {
        wet = 1u32;
    }
    let mut exact = false;
    if comptime![fine] {
        let next = nm * 2u32;
        exact = tau > 0.0f32;
        // A splashed or disturbed particle may be faster against a moon.
        let mut more = 0.0f32;
        if tilt > 0u32 || mark > 0u32 {
            more = DISTURBED * tau;
        }
        let mut near = false;
        #[unroll]
        for j in 0..nm {
            let m = (j * 2u32) as usize;
            let one = coming[m];
            let rad = one.extract(2usize);
            if rad > 0.0f32 {
                let dx = one.extract(0usize) - x;
                let dy = one.extract(1usize) - y;
                // Not the marking distance here, but how fast an undisturbed
                // particle comes near.
                let reach = rad + coming[m + 1].extract(1usize) * tau + more;
                if dx * dx + dy * dy + z * z < reach * reach {
                    near = tau > 0.0f32;
                }
            }
        }
        if exact {
            // The half kick that opens the step.
            let (rx, ry, rz, tx, ty, tz) = frame(start + ph, cn, sn, ci, si);
            let (ax, ay, az) = pull(coming, 0u32, x, y, z, nm);
            let hk = 0.5f32 * dt / vc;
            let u1 = u + (ax * rx + ay * ry + az * rz) * hk;
            let w1 = w + (ax * tx + ay * ty + az * tz) * hk;
            let part = tau / dt;
            let mut hit = false;
            // Where the step ends if nothing is in the way.
            let (dre, _ue, _we, dze, corre, _ie, _oke) = drift(dr, u1, w1, h, false);
            let (ex, ey, ez, _fx, _fy, _fz) = frame(start + h + ph + dze + corre, cn, sn, ci, si);
            let far = r0 * (1.0f32 + dre);
            if near {
                let mut first = 2.0f32;
                let mut which = 0u32;
                #[unroll]
                for j in 0..nm {
                    let one = coming[(j * 2u32) as usize];
                    let then = coming[(j * 2u32 + next) as usize];
                    let rad = one.extract(2usize);
                    if rad > 0.0f32 && then.extract(2usize) > 0.0f32 {
                        let at = enters(
                            one.extract(0usize) - x,
                            one.extract(1usize) - y,
                            0.0f32 - z,
                            then.extract(0usize) - far * ex,
                            then.extract(1usize) - far * ey,
                            0.0f32 - far * ez,
                            rad,
                        );
                        if at < first {
                            first = at;
                            which = j * 2u32;
                        }
                    }
                }
                if first <= part {
                    let (drs, us, ws, ths, tilts, hits) = splash(
                        coming,
                        which,
                        which + next,
                        first,
                        part,
                        dr,
                        u1,
                        w1,
                        ph,
                        cn,
                        sn,
                        ci,
                        si,
                        start,
                        r0,
                        vc,
                        h,
                        dt,
                        number,
                        k,
                        nan,
                    );
                    if hits {
                        hit = true;
                        wet = 1u32;
                        tint = 1u32;
                        pu = us;
                        pw = ws;
                        let (cs, ss, cl, sl) = lie(tilts);
                        let (sx, sy, sz, _tx, _ty, _tz) = frame(ths, cs, ss, cl, sl);
                        let far = r0 * (1.0f32 + drs);
                        px = far * sx;
                        py = far * sy;
                        pz = far * sz;
                    }
                }
            }
            if !hit {
                let (drp, up, wp, dzp, corrp, _ip, okp) = drift(dr, u1, w1, part * h, false);
                let mut dr2 = nan;
                if okp {
                    dr2 = drp;
                }
                pu = up;
                pw = wp;
                let (sx, sy, sz, lx, ly, lz) =
                    frame(start + part * h + ph + dzp + corrp, cn, sn, ci, si);
                let here = r0 * (1.0f32 + dr2);
                let (bx, by, bz) = pull(coming, next, far * ex, far * ey, far * ez, nm);
                let (p0, p1, v0, v1) = evenly(part, dt);
                px = here * sx + ax * p0 + bx * p1;
                py = here * sy + ay * p0 + by * p1;
                pz = here * sz + az * p0 + bz * p1;
                let (vx, vy, vz) = (ax * v0 + bx * v1, ay * v0 + by * v1, az * v0 + bz * v1);
                pu += (vx * sx + vy * sy + vz * sz) / vc;
                pw += (vx * lx + vy * ly + vz * lz) / vc;
            }
            if tint == 0u32 {
                #[unroll]
                for j in 0..nm {
                    let one = coming[(j * 2u32) as usize];
                    let then = coming[(j * 2u32 + next) as usize];
                    let how = coming[(j * 2u32 + next + 1u32) as usize];
                    let close = comes_close(
                        one.extract(0usize) - x,
                        one.extract(1usize) - y,
                        0.0f32 - z,
                        then.extract(0usize) - far * ex,
                        then.extract(1usize) - far * ey,
                        0.0f32 - far * ez,
                        how.extract(1usize),
                        part,
                    );
                    if close {
                        tint = 1u32;
                    }
                }
            }
        }
    }
    if !exact {
        let rr = r0 * (1.0f32 + dr);
        let a = start + ph + vc * (1.0f32 + w) / rr * tau;
        let (sx, sy, sz, _tx, _ty, _tz) = frame(a, cn, sn, ci, si);
        px = rr * sx;
        py = rr * sy;
        pz = rr * sz;
    }
    (px, py, pz, pu, pw, wet, tint)
}

/// Whether the segment from the eye to the point `d` away first meets the
/// sphere of radius `r` that has the eye at offset `o` from its centre.
#[cube]
fn hidden(dx: f32, dy: f32, dz: f32, ox: f32, oy: f32, oz: f32, r: f32) -> bool {
    let a = dx * dx + dy * dy + dz * dz;
    let b = ox * dx + oy * dy + oz * dz;
    let c = ox * ox + oy * oy + oz * oz - r * r;
    let disc = b * b - a * c;
    let mut inside = false;
    if disc > 0.0f32 {
        let t = (0.0f32 - b - f32::sqrt(disc)) / a;
        inside = t > 0.0f32 && t < 1.0f32;
    }
    inside
}

/// [`crate::compact`]'s `spot` for a particle at any height, already moved to
/// where it is drawn.
#[cube]
pub(crate) fn spot(cam: &[f32], x: f32, y: f32, z: f32) -> Spot {
    let mut seen = false;
    let mut at_x = 0u32;
    let mut at_y = 0u32;
    let mut px = 0u32;
    let mut py = 0u32;
    let wide = cam[21];
    let high = cam[22];
    let cw = cam[3] * x + cam[7] * y + cam[11] * z + cam[15];
    // Pixel coordinates measured from the first pixel's centre.
    let sx = cam[0] * x + cam[4] * y + cam[8] * z + cam[12];
    let sy = cam[1] * x + cam[5] * y + cam[9] * z + cam[13];
    let fx = (sx / cw * 0.5f32 + 0.5f32) * wide - 0.5f32;
    let fy = (0.5f32 - sy / cw * 0.5f32) * high - 0.5f32;
    // All false for the NaN state of a lost particle.
    let across = fx >= 0.0f32 && fx < wide - 1.0f32;
    let down = fy >= 0.0f32 && fy < high - 1.0f32;
    if cw > 0.0f32 && across && down {
        let dx = x - cam[16];
        let dy = y - cam[17];
        let dz = z - cam[18];
        let mut covered = hidden(dx, dy, dz, cam[16], cam[17], cam[18], cam[19]);
        let moons = cam[25] as u32;
        for j in 0..moons {
            let c = (26u32 + j * 4u32) as usize;
            let mx = cam[16] - cam[c];
            let my = cam[17] - cam[c + 1];
            let mz = cam[18] - cam[c + 2];
            if hidden(dx, dy, dz, mx, my, mz, cam[c + 3]) {
                covered = true;
            }
        }
        if !covered {
            let ix = f32::floor(fx);
            let iy = f32::floor(fy);
            px = ((fx - ix) * 4.0f32 + 0.5f32) as u32;
            py = ((fy - iy) * 4.0f32 + 0.5f32) as u32;
            at_x = ix as u32;
            at_y = iy as u32;
            seen = true;
        }
    }
    Spot {
        seen,
        x: at_x,
        y: at_y,
        px,
        py,
    }
}

/// Add a particle's light to the image with four writes.
#[cube]
fn add_four(cam: &[f32], image: &[Atomic<u32>], s: &Spot, mark: u32, wet: u32) {
    let row = cam[21] as u32;
    let plane = row * cam[22] as u32;
    let mut first = s.y * row + s.x;
    if cam[23] < 0.5f32 && mark > 0u32 {
        first += plane;
    }
    // Broken ice shows more surface.
    let mut shine = 1u32;
    if wet > 0u32 {
        shine = SHINE;
    }
    let l0 = (4u32 - s.px) * (4u32 - s.py) * shine;
    let l1 = s.px * (4u32 - s.py) * shine;
    let l2 = (4u32 - s.px) * s.py * shine;
    let l3 = s.px * s.py * shine;
    if l0 > 0u32 {
        image[first as usize].fetch_add(l0);
    }
    if l1 > 0u32 {
        image[(first + 1) as usize].fetch_add(l1);
    }
    if l2 > 0u32 {
        image[(first + row) as usize].fetch_add(l2);
    }
    if l3 > 0u32 {
        image[(first + row + 1) as usize].fetch_add(l3);
    }
}

/// [`crate::compact`]'s `add_light` for a particle at any height, already moved
/// to where it is drawn.
#[cube]
#[allow(clippy::too_many_arguments)]
pub(crate) fn add_light(
    cam: &[f32],
    image: &[Atomic<u32>],
    x: f32,
    y: f32,
    z: f32,
    u: f32,
    w: f32,
    mark: u32,
    wet: u32,
) {
    let s = spot(cam, x, y, z);
    if s.seen {
        add_four(cam, image, &s, mark, wet);
        if cam[23] > 0.5f32 {
            let mut light = 1u32;
            if wet > 0u32 {
                light = SHINE;
            }
            let row = cam[21] as u32;
            let second = s.y * row + s.x + row * cam[22] as u32;
            let speed = f32::sqrt(u * u + (1.0f32 + w) * (1.0f32 + w));
            let mut t = u / speed * cam[24];
            if t > 1.0f32 {
                t = 1.0f32;
            }
            if t < -1.0f32 {
                t = -1.0f32;
            }
            light *= ((t + 1.0f32) * 16.0f32 + 0.5f32) as u32;
            let (l, r) = (4u32 - s.px, s.px);
            let (above, below) = ((4u32 - s.py) * light, s.py * light);
            image[second as usize].fetch_add(l * above);
            image[(second + 1) as usize].fetch_add(r * above);
            image[(second + row) as usize].fetch_add(l * below);
            image[(second + row + 1) as usize].fetch_add(r * below);
        }
    }
}

/// `wh_moons` with solid moons. A particle that is not hit goes the same way, up
/// to rounding. `first` is the number of the chunk's first particle, and
/// `coming` holds the moons at the last step and at the one after it.
///
/// `zoned`: for one step, with a moon that ploughs through a ring that stops the
/// spray. Fresh particles are at the end of the step already ([`contacts`]). With
/// `next` it fills the next step's zone and does not draw what is in there.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn wh_solid(
    state: &mut [f32],
    params: &[u32],
    clock: &[u32],
    moons: &[V4],
    flags: &mut [u32],
    near: &mut [f32],
    tilts: &mut [u32],
    ends: &[u32],
    cam: &[f32],
    image: &[Atomic<u32>],
    coming: &[V4],
    fresh: ComptimeOption<&[u32]>,
    zone: ComptimeOption<&[f32]>,
    head: ComptimeOption<&[Atomic<u32>]>,
    who: ComptimeOption<&mut [u32]>,
    n: u32,
    first: u32,
    k0: u32,
    eoff: u32,
    nb: u32,
    mbase: u32,
    dt: f32,
    nan: f32,
    room: ComptimeOption<u32>,
    next: ComptimeOption<u32>,
    #[comptime] nm: u32,
    #[comptime] orbits: bool,
    #[comptime] draw: bool,
    #[comptime] fine: bool,
    #[comptime] zoned: bool,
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
        let lay = tilts[i as usize];
        let mut tilt = lay;
        let stride = nm * 2u32;
        let (cn0, sn0, ci0, si0) = lie(tilt);
        let mut cn = cn0;
        let mut sn = sn0;
        let mut ci = ci0;
        let mut si = si0;

        let mut x = 0.0f32;
        let mut y = 0.0f32;
        let mut z = 0.0f32;
        let mut kb0 = k0;
        let turns = if comptime![zoned] {
            let mut left = nb;
            if touched(fresh.unwrap(), first + i) > 0u32 {
                left = 0u32;
                kb0 = k0 + 1u32;
                let th = turn_angle(turn0 + kb0 * rate) + ph;
                let (rx, ry, rz, _tx, _ty, _tz) = frame(th, cn, sn, ci, si);
                let rr = r0 * (1.0f32 + dr);
                x = rr * rx;
                y = rr * ry;
                z = rr * rz;
            }
            left
        } else {
            nb
        };
        for bi in 0..turns {
            let kb1 = ends[(eoff + bi) as usize];

            // Position at kb0 and opening half kick.
            let th0 = turn_angle(turn0 + kb0 * rate) + ph;
            let (rx0, ry0, rz0, tx0, ty0, tz0) = frame(th0, cn, sn, ci, si);
            let rr0 = r0 * (1.0f32 + dr);
            x = rr0 * rx0;
            y = rr0 * ry0;
            z = rr0 * rz0;
            let mut ax = 0.0f32;
            let mut ay = 0.0f32;
            let mut az = 0.0f32;
            let row = (kb0 - mbase) * stride;
            #[unroll]
            for j in 0..nm {
                let m = (row + j * 2u32) as usize;
                let one = moons[m];
                let gm = one.extract(3usize);
                if gm > 0.0f32 {
                    let how = moons[m + 1];
                    let mx = one.extract(0usize);
                    let my = one.extract(1usize);
                    let ind = how.extract(0usize);
                    let dx = mx - x;
                    let dy = my - y;
                    let d2 = dx * dx + dy * dy + z * z;
                    let g = over_cube(gm, d2, one.extract(2usize));
                    ax += dx * g - mx * ind;
                    ay += dy * g - my * ind;
                    az += (0.0f32 - z) * g;
                    let q = d2 * how.extract(1usize);
                    if q < nmin {
                        nmin = q;
                    }
                }
            }
            let mut hk = 0.5f32 * dt / vc;
            if kb1 == kb0 {
                hk = 0.0f32;
            }
            u += (ax * rx0 + ay * ry0 + az * rz0) * hk;
            w += (ax * tx0 + ay * ty0 + az * tz0) * hk;

            for k in kb0..kb1 {
                // Drift: residual Kepler advance by h (units r₀, v_c).
                let (drd, ud, wd, dz, corr, iters, ok) = drift(dr, u, w, h, true);
                if iters > it_max {
                    it_max = iters;
                }
                let mut dr1 = nan;
                let mut u1 = nan;
                let mut w1 = nan;
                let mut ph1 = nan;
                if ok {
                    dr1 = drd;
                    u1 = ud;
                    w1 = wd;
                    ph1 = ph + dz + corr;
                } else {
                    failed = 1u32;
                }
                let clock1 = turn_angle(turn0 + (k + 1) * rate);
                let (fx, fy, fz, gx, gy, gz) = frame(clock1 + ph1, cn, sn, ci, si);
                let mut rx = fx;
                let mut ry = fy;
                let mut rz = fz;
                let mut tx = gx;
                let mut ty = gy;
                let mut tz = gz;
                let rr = r0 * (1.0f32 + dr1);
                let mut x1 = rr * rx;
                let mut y1 = rr * ry;
                let mut z1 = rr * rz;

                // The moons at k+1: how near they came, the first one met, and
                // their pull.
                ax = 0.0f32;
                ay = 0.0f32;
                az = 0.0f32;
                let mut q = 1.0e30f32;
                let mut meets = 2.0f32;
                let mut which = 0u32;
                let row = (k + 1 - mbase) * stride;
                #[unroll]
                for j in 0..nm {
                    let m = (row + j * 2u32) as usize;
                    let one = moons[m];
                    if one.extract(2usize) > 0.0f32 {
                        let was = moons[(row + j * 2u32 - stride) as usize];
                        let how = moons[m + 1];
                        let mx = one.extract(0usize);
                        let my = one.extract(1usize);
                        let gm = one.extract(3usize);
                        let ind = how.extract(0usize);
                        let ox = was.extract(0usize) - x;
                        let oy = was.extract(1usize) - y;
                        let oz = 0.0f32 - z;
                        let dx = mx - x1;
                        let dy = my - y1;
                        let dz1 = 0.0f32 - z1;
                        let c2 = closest2(ox, oy, oz, dx, dy, dz1);
                        let rad = was.extract(2usize);
                        if c2 < rad * rad {
                            let at = enters(ox, oy, oz, dx, dy, dz1, rad);
                            if at < meets {
                                meets = at;
                                which = j * 2u32;
                            }
                        }
                        if gm > 0.0f32 {
                            let near2 = c2 * how.extract(1usize);
                            if near2 < q {
                                q = near2;
                            }
                            let d2 = dx * dx + dy * dy + dz1 * dz1;
                            let g = over_cube(gm, d2, one.extract(2usize));
                            ax += dx * g - mx * ind;
                            ay += dy * g - my * ind;
                            az += dz1 * g;
                        }
                    }
                }
                if meets <= 1.0f32 {
                    let (drs, us, ws, ths, tilt2, hit) = splash(
                        moons,
                        row - stride + which,
                        row + which,
                        meets,
                        1.0f32,
                        dr,
                        u,
                        w,
                        ph,
                        cn,
                        sn,
                        ci,
                        si,
                        turn_angle(turn0 + k * rate),
                        r0,
                        vc,
                        h,
                        dt,
                        first + i,
                        k,
                        nan,
                    );
                    if hit {
                        dr1 = drs;
                        u1 = us;
                        w1 = ws;
                        tilt = tilt2;
                        // From here on the angle counts along the new orbit.
                        ph1 = ths - clock1;
                        ph1 -= TURN * f32::round(ph1 / TURN);
                        let (cn1, sn1, ci1, si1) = lie(tilt);
                        cn = cn1;
                        sn = sn1;
                        ci = ci1;
                        si = si1;
                        let (ex, ey, ez, hx, hy, hz) = frame(clock1 + ph1, cn, sn, ci, si);
                        rx = ex;
                        ry = ey;
                        rz = ez;
                        tx = hx;
                        ty = hy;
                        tz = hz;
                        let far = r0 * (1.0f32 + dr1);
                        x1 = far * rx;
                        y1 = far * ry;
                        z1 = far * rz;
                        let (px, py, pz) = pull(moons, row, x1, y1, z1, nm);
                        ax = px;
                        ay = py;
                        az = pz;
                        // Marked even where the disc is wider than that zone.
                        q = 0.0f32;
                    }
                }
                if q < 1.0f32 && met < 8388607u32 {
                    met += 1u32;
                }
                if q < nmin {
                    nmin = q;
                }
                dr = dr1;
                u = u1;
                w = w1;
                ph = ph1;
                x = x1;
                y = y1;
                z = z1;
                hk = dt / vc;
                if k + 1 == kb1 {
                    hk = 0.5f32 * dt / vc;
                }
                u += (ax * rx + ay * ry + az * rz) * hk;
                w += (ax * tx + ay * ty + az * tz) * hk;
            }
            if !(dr == dr && u == u && w == w && ph == ph) {
                nonfinite = 1;
            }
            kb0 = kb1;
        }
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
        if tilt != lay {
            tilts[i as usize] = tilt;
        }
        let away = if comptime![zoned] {
            let mut there = false;
            if next.unwrap() > 0u32 {
                let th = turn_angle(turn0 + kb0 * rate) + ph;
                let (rx, ry, _rz, tx, ty, _tz) = frame(th, cn, sn, ci, si);
                let out = vc * u;
                let along = vc * (1.0f32 + w);
                there = enter(
                    zone.unwrap(),
                    head.unwrap(),
                    who.unwrap(),
                    room.unwrap(),
                    first + i,
                    x,
                    y,
                    z,
                    out * rx + along * tx,
                    out * ry + along * ty,
                );
            }
            there
        } else {
            false.runtime()
        };
        if comptime![draw] {
            let (px, py, pz, pu, pw, wet, tint) = shown(
                coming,
                dr,
                u,
                w,
                ph,
                tilt,
                mark,
                cn,
                sn,
                ci,
                si,
                turn_angle(turn0 + kb0 * rate),
                x,
                y,
                z,
                r0,
                vc,
                h,
                dt,
                cam[20],
                first + i,
                kb0,
                nan,
                nm,
                fine,
            );
            if comptime![zoned] {
                if !away {
                    add_light(cam, image, px, py, pz, pu, pw, tint, wet);
                }
            } else {
                add_light(cam, image, px, py, pz, pu, pw, tint, wet);
            }
        }
    }
}

/// Where [`show_solid`] puts the particles.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(crate) enum Onto {
    /// What a plain ring's sprites are drawn from (`out_pos`, `out_vel`, as
    /// `wh_polar` writes them; position w is how brightly it shines, velocity w =
    /// 1 marks, and a lost particle is parked far away).
    Sprites,
    /// The image, with four writes for each.
    Image,
    /// Two writes, into the pairs of [`crate::light`]. Those that splashed go
    /// into the image: they shine too brightly for 16 bits.
    Pairs,
    /// The image with four writes, unless two were enough.
    ImageAfterPairs,
}

/// Every particle `tau` after step `k`, without stepping.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn show_solid(
    state: &[f32],
    params: &[u32],
    clock: &[u32],
    flags: &[u32],
    tilts: &[u32],
    cam: &[f32],
    image: &[Atomic<u32>],
    pairs: &[Atomic<u32>],
    added: &[Atomic<u32>],
    way: &[u32],
    coming: &[V4],
    out_pos: &mut [f32],
    out_vel: &mut [f32],
    zone: ComptimeOption<&[f32]>,
    head: ComptimeOption<&[u32]>,
    n: u32,
    first: u32,
    k: u32,
    dt: f32,
    tau: f32,
    nan: f32,
    half: u32,
    room: ComptimeOption<u32>,
    #[comptime] nm: u32,
    #[comptime] orbits: bool,
    #[comptime] onto: Onto,
    #[comptime] fine: bool,
    #[comptime] zoned: bool,
) {
    // The light this cube adds to the pairs.
    let sum = Shared::<[Atomic<u32>]>::new_slice(1usize);
    if comptime![onto == Onto::Pairs] {
        if UNIT_POS == 0u32 {
            sum[0usize].store(0u32);
        }
        sync_cube();
    }
    let i = ABSOLUTE_POS as u32;
    let mut go = i < n;
    if comptime![onto == Onto::Pairs] {
        go = go && way[FOUR] == 0u32;
    }
    if comptime![onto == Onto::ImageAfterPairs] {
        go = go && way[FOUR] == 1u32;
    }
    if go {
        let b = (i * 4) as usize;
        let Orbit {
            r0,
            vc,
            h,
            turn0,
            rate,
        } = orbit_at(params, clock, i, orbits);
        let ph = state[b + 3];
        let tilt = tilts[i as usize];
        let mark = (flags[i as usize] >> 7u32) & 3u32;
        let start = turn_angle(turn0 + k * rate);
        let (cn, sn, ci, si) = lie(tilt);
        let (rx, ry, rz, tx, ty, _tz) = frame(start + ph, cn, sn, ci, si);
        let rr = r0 * (1.0f32 + state[b]);
        // Whoever is in the zone is drawn from there, if they all fit into it.
        let away = if comptime![zoned] {
            let out = vc * state[b + 1];
            let along = vc * (1.0f32 + state[b + 2]);
            there(head.unwrap(), room.unwrap()) > 0u32
                && in_zone(
                    zone.unwrap(),
                    rr * rx,
                    rr * ry,
                    rr * rz,
                    out * rx + along * tx,
                    out * ry + along * ty,
                )
        } else {
            false.runtime()
        };
        let (px, py, pz, pu, pw, wet, tint) = shown(
            coming,
            state[b],
            state[b + 1],
            state[b + 2],
            ph,
            tilt,
            mark,
            cn,
            sn,
            ci,
            si,
            start,
            rr * rx,
            rr * ry,
            rr * rz,
            r0,
            vc,
            h,
            dt,
            tau,
            first + i,
            k,
            nan,
            nm,
            fine,
        );
        if comptime![onto == Onto::Pairs] {
            let s = spot(cam, px, py, pz);
            let seen = if comptime![zoned] {
                s.seen && !away
            } else {
                s.seen
            };
            if seen {
                if wet > 0u32 {
                    add_four(cam, image, &s, tint, wet);
                } else {
                    add_pairs(pairs, s, cam[22] as u32, half, tint);
                    sum[0usize].fetch_add(UNITS);
                }
            }
        } else if comptime![onto != Onto::Sprites] {
            if comptime![zoned] {
                if !away {
                    add_light(cam, image, px, py, pz, pu, pw, tint, wet);
                }
            } else {
                add_light(cam, image, px, py, pz, pu, pw, tint, wet);
            }
        } else {
            // Sprites are coloured by the share of the speed that is radial. It
            // is kept if the forward speed is written as if the orbit were flat.
            let far = f32::sqrt(px * px + py * py);
            let c = px / far;
            let s = py / far;
            let mut x = px;
            let mut y = py;
            let mut z = pz;
            let mut vx = vc * (pu * c - (1.0f32 + pw) * s);
            let mut vy = vc * (pu * s + (1.0f32 + pw) * c);
            let mut hue = 0.0f32;
            if tint > 0u32 {
                hue = 1.0f32;
            }
            let finite =
                f32::abs(x) < f32::MAX && f32::abs(vx) < f32::MAX && f32::abs(vy) < f32::MAX;
            if !finite {
                x = 1.0e6f32; // PARKED_X
                y = 0.0f32;
                z = 0.0f32;
                vx = 0.0f32;
                vy = 1.0f32;
                hue = 0.0f32;
            }
            out_pos[b] = x;
            out_pos[b + 1] = y;
            out_pos[b + 2] = z;
            let mut shine = 1.0f32;
            if wet > 0u32 {
                shine = f32::cast_from(SHINE);
            }
            out_pos[b + 3] = shine;
            out_vel[b] = vx;
            out_vel[b + 1] = vy;
            out_vel[b + 2] = 0.0f32;
            out_vel[b + 3] = hue;
        }
    }
    if comptime![onto == Onto::Pairs] {
        sync_cube();
        if UNIT_POS == 0u32 {
            let v = sum[0usize].load();
            added[(CUBE_POS as u32 % SUMS as u32) as usize].fetch_add(v);
        }
    }
}

// ------------------------------------------------------------------ host

/// What a ring with solid moons keeps beside the rest.
pub(crate) struct Solid {
    /// The tilts, chunk by chunk.
    tilts: Vec<Handle>,
    /// A plain ring's sprites between steps: positions and velocities.
    between: Option<(Handle, Handle)>,
    /// A stand-in for sprites that are not written.
    none: Handle,
    /// Draw the coming step itself between steps; see [`shown`].
    pub fine: AtomicBool,
    pub contacts: Contacts,
}

/// Whether two writes per particle are faster than four with this many moons.
fn two_pay(moons: usize, fine: bool) -> bool {
    !fine || moons <= MOST_FINE
}

/// What [`Solid::show`] writes into.
pub(crate) struct To<'a> {
    pub onto: Onto,
    pub cam: &'a Handle,
    /// The image and how many words it has.
    pub image: (&'a Handle, usize),
    pub two: Option<&'a Pairs>,
    /// Words of a row of pairs.
    pub half: u32,
    /// Positions and velocities, by chunk.
    pub sprites: Option<&'a [(Handle, Handle)]>,
}

impl<'a> To<'a> {
    fn sprites(store: &'a Compact, to: &'a [(Handle, Handle)]) -> Self {
        Self {
            onto: Onto::Sprites,
            cam: &store.no_camera,
            image: (&store.no_image, 1),
            two: None,
            half: 0,
            sprites: Some(to),
        }
    }
}

/// The moons as [`wh_solid`] reads them, one [`ROW`] for each of `slots`. A moon
/// that has ended leaves an empty one.
fn rows(moons: &Moons, slots: &[u32], out: &mut Vec<f32>) {
    for id in slots {
        let mut row = [0.0; ROW];
        if let Some(x) = moons.get(*id) {
            let limit = x.mark_radius(moons.gm_central);
            let ind = x.gm / (x.r.norm2() * x.r.norm());
            let near = if x.gm > 0.0 {
                1.0 / (limit * limit)
            } else {
                0.0
            };
            row = [
                x.r.x,
                x.r.y,
                disc_radius(x.gm),
                x.gm,
                ind,
                near,
                x.v.x,
                x.v.y,
            ];
        }
        out.extend(row.map(|x| x as f32));
    }
}

/// The moons now and one step on, for drawing in between.
fn coming(moons: &Moons, slots: &[u32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(COMING);
    rows(moons, slots, &mut out);
    for (id, row) in slots.iter().zip(out.chunks_mut(ROW)) {
        // Drawing has no use for the marking distance. See `shown`.
        let with = |m: &Moon| Moon::circular(0, m.gm, m.r, moons.gm_central).v;
        let through = moons.get(*id).map_or(0.0, |m| (m.v - with(m)).norm());
        row[5] = (through + RING_SHEAR) as f32;
    }
    rows(&moons.at(moons.dt), slots, &mut out);
    out.resize(COMING, 0.0);
    out
}

fn numbers(moons: &Moons) -> Vec<u32> {
    moons.list.iter().map(|m| m.id).collect()
}

/// Tracer-steps that one dispatch gets, and one submission. The graphics built into
/// a Ryzen 7 9700X are busy with so many for 0.1 to 0.4 s
/// (research/notes/solid-moons-slow-cards.md), and Windows resets a driver after 2.
/// With fewer, the twelve steps that a frame of 50 million takes at most would no
/// longer go in one pass over its memory.
///
/// Tests change it.
pub static MOST_WORK: AtomicU64 = AtomicU64::new(100_000_000);

/// The most steps in one dispatch over `n` tracers. A run and its replay have to cut
/// a batch at the same steps, whatever is stepped in the same call. So this does not
/// ask how many moons there are, or how fast the card is.
fn most_steps(n: usize) -> u64 {
    let work = MOST_WORK.load(Ordering::Relaxed);
    (work / n.max(1) as u64).clamp(1, FUSE_MAX_STEPS)
}

/// The dispatches for some recorded batches.
struct Plan {
    dispatches: Vec<Dispatch>,
    /// The steps at which batches end, or pieces of them.
    ends: Vec<u32>,
    /// The steps at which a batch goes on in another dispatch.
    cuts: Vec<u64>,
    end: u64,
}

impl Plan {
    /// Fuse `batches` of `n` tracers from step `start`, and cut those that are too
    /// long.
    fn new(n: usize, start: u64, batches: &[u64]) -> Self {
        let most = most_steps(n);
        let (mut pieces, mut cuts, mut at) = (Vec::new(), Vec::new(), start);
        for &batch in batches {
            let mut left = batch;
            while left > most {
                pieces.push(most);
                (at, left) = (at + most, left - most);
                cuts.push(at);
            }
            pieces.push(left);
            at += left;
        }
        // Nothing fits beside a piece as long as that, so a cut ends its dispatch.
        let (dispatches, ends, end) = fuse(start, &pieces, most);
        Self {
            dispatches,
            ends,
            cuts,
            end,
        }
    }
}

/// Make two rows of the last one in `path`, which has `len` numbers, for a step at
/// which a batch goes on in another dispatch.
///
/// There a whole batch gives every particle one kick, but the kernel ends each
/// dispatch with half a kick and begins the next with the other half, and two
/// halves round otherwise. So the row that ends the piece has moons twice as heavy,
/// which makes that half the whole kick to the last bit, and in the row that begins
/// the next one they weigh nothing.
fn split_kick(path: &mut Vec<f32>, len: usize) {
    let at = path.len() - len;
    path.extend_from_within(at..);
    let (ends, begins) = path[at..].split_at_mut(len);
    for (end, begin) in ends.chunks_mut(ROW).zip(begins.chunks_mut(ROW)) {
        // G m, and the pull on the planet: see `rows`.
        (end[3], end[4]) = (2.0 * end[3], 2.0 * end[4]);
        begin[3] = 0.0;
    }
}

/// Bytes uploaded to step `batches` of `n` tracers in a chunk with `moons` solid
/// moons. What is only for drawing is not counted.
pub fn expected_upload_bytes(moons: usize, n: usize, batches: &[u64]) -> u64 {
    match batches.iter().sum::<u64>() {
        0 => 0,
        steps => {
            let cuts = |b: &u64| b.saturating_sub(1) / most_steps(n);
            let cuts: u64 = batches.iter().map(cuts).sum();
            let floats = (moons * ROW) as u64 * (steps + 1 + cuts);
            let ends = batches.iter().filter(|&&b| b > 0).count() as u64 + cuts;
            4 * (floats.max(4) + ends)
        }
    }
}

impl Solid {
    pub fn new(client: &Client, store: &Compact, plain: bool) -> Self {
        let mut tilts = Vec::new();
        for c in &store.chunks {
            let h = client.empty(c.n * 4);
            fill(client, &h, 0, c.n, 0);
            tilts.push(h);
        }
        let n = store.chunks[0].n;
        Self {
            tilts,
            between: plain.then(|| (client.empty(n * 16), client.empty(n * 16))),
            none: client.empty(16),
            fine: AtomicBool::new(true),
            contacts: Contacts::new(client, store),
        }
    }

    /// The buffers of the tilts.
    pub fn buffers(&mut self) -> &mut [Handle] {
        &mut self.tilts
    }

    /// What a step changes beside the ring's own buffers, with word counts.
    /// With `dense`, for a ring that stops the spray.
    pub fn changing(&self, store: &Compact, dense: bool) -> Vec<(Handle, usize)> {
        let each = self.tilts.iter().zip(&store.chunks);
        let mut all: Vec<_> = each.map(|(h, c)| (h.clone(), c.n)).collect();
        all.extend(dense.then(|| self.contacts.changing()));
        all
    }

    pub fn read_tilts(&self, client: &Client, store: &Compact) -> Vec<u32> {
        let each = self.tilts.iter().zip(&store.chunks);
        each.flat_map(|(h, c)| read_u32(client, h, c.n)).collect()
    }

    /// What the zone around a ploughing moon is made from.
    fn ring<'a>(
        &'a self,
        client: &'a Client,
        store: &'a Compact,
        moons: &'a Moons,
        from: &'a Start,
    ) -> contacts::Ring<'a> {
        contacts::Ring {
            client,
            store,
            tilts: &self.tilts,
            moons,
            from,
            depth: from.depth,
        }
    }

    /// `Several::run` with solid moons: steps through `batches` and, if a view
    /// is waiting and `may_draw`, draws it in the last pass.
    ///
    /// While a moon ploughs through a ring that stops the spray, the ring takes
    /// its steps one at a time, and the zone goes with them.
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        &self,
        client: &Client,
        store: &Compact,
        moons: &mut Moons,
        ended: &mut Vec<MoonEvent>,
        from: &Start,
        batches: &[u64],
        may_draw: bool,
    ) -> (u64, u64, u64) {
        if from.depth == 0.0 {
            return self.run_through(client, store, moons, ended, from, batches, may_draw, None);
        }
        // What is left of each batch, the next one last.
        let mut left: Vec<u64> = batches.iter().copied().filter(|&b| b > 0).collect();
        left.reverse();
        let mut at = Start { ..*from };
        let (mut bytes, mut dispatches) = (0, 0);
        while !left.is_empty() {
            let plan = contacts::plan(moons);
            if let Some(plan) = plan {
                let ring = self.ring(client, store, moons, &at);
                self.contacts.go(ring, plan, None);
                self.contacts
                    .settle(client, store, &self.tilts, at.step + 1);
            } else {
                self.contacts.rest();
            }
            // One step, or as far as no moon ploughs.
            let mut now = Vec::new();
            let mut ahead = moons.clone();
            let mut begins = true;
            while let Some(b) = left.last_mut() {
                if begins {
                    now.push(0);
                }
                *now.last_mut().expect("begun") += 1;
                *b -= 1;
                begins = *b == 0;
                if begins {
                    left.pop();
                }
                ahead.step();
                if plan.is_some() || contacts::plan(&ahead).is_some() {
                    break;
                }
            }
            let next = contacts::plan(&ahead);
            let zoned = plan.map(|_| {
                let then = Start {
                    step: at.step + 1,
                    ..at
                };
                let ring = self.ring(client, store, &ahead, &then);
                self.contacts.hand_on(ring, next)
            });
            // A picture with a zone in it is drawn only by a pass that fills one.
            let may = may_draw && left.is_empty() && (next.is_none() || zoned.is_some());
            let zoned = zoned.as_ref();
            let done = self.run_through(client, store, moons, ended, &at, &now, may, zoned);
            bytes += done.0;
            dispatches += done.1;
            at.step = done.2;
            if plan.is_some() && next.is_none() {
                self.contacts.all_old();
            }
        }
        (bytes, dispatches, at.step)
    }

    /// [`Solid::run`] without a zone.
    #[allow(clippy::too_many_arguments)]
    fn run_through(
        &self,
        client: &Client,
        store: &Compact,
        moons: &mut Moons,
        ended: &mut Vec<MoonEvent>,
        from: &Start,
        batches: &[u64],
        may_draw: bool,
        zoned: Option<&Zoned>,
    ) -> (u64, u64, u64) {
        let most = MOST_WORK.load(Ordering::Relaxed);
        let Plan {
            dispatches: plan,
            ends,
            cuts,
            end,
        } = Plan::new(store.chunks[0].n, from.step, batches);
        if plan.is_empty() {
            return (0, 0, from.step);
        }
        let slots = numbers(moons);
        let mut path = Vec::new();
        rows(moons, &slots, &mut path);
        let mut next_cut = cuts.iter().copied().peekable();
        for k in from.step + 1..=end {
            ended.extend(moons.step().iter().map(|e| e.event(k)));
            rows(moons, &slots, &mut path);
            if next_cut.next_if_eq(&k).is_some() {
                split_kick(&mut path, slots.len() * ROW);
            }
        }
        if path.is_empty() {
            path = vec![0.0; 4];
        }
        let view = may_draw.then(|| store.take_wanted()).flatten();
        let canvas = view.map(|v| store.canvas(client, &v, &moons.ahead(v.tau)));
        let next = match view {
            Some(_) => coming(moons, &slots),
            None => vec![0.0; COMING],
        };
        let path_h = upload_f32(client, &path);
        let ends_h = upload_u32(client, &ends);
        let next = upload_f32(client, &next);
        let fine = self.fine.load(Ordering::Relaxed);
        let none = (store.no_camera.clone(), store.no_image.clone(), 1);
        let mut dispatches = 0;
        let mut first = 0;
        for (c, tilts) in store.chunks.iter().zip(&self.tilts) {
            let mut k0 = from.step;
            for (d, &(b, nb, steps)) in plan.iter().enumerate() {
                let onto = canvas.as_ref().filter(|_| d + 1 == plan.len());
                let (cam, image, words) = onto.unwrap_or(&none);
                let (params, clock) = c.orbits();
                // The kernel looks for the moons of step `k` in row `k - base`, and
                // every cut before that has added a row. Below 0 both go round.
                let extra = cuts.partition_point(|&cut| cut <= k0) as u32;
                let base = (from.step as u32).wrapping_sub(extra);
                store.make_way(client, c.n as u64 * steps, most);
                // SAFETY: as in `Compact::run`, with a row in `path` for every
                // moon and each step from the first to the last and one more for
                // each cut, room in `next` for the most moons twice, and a tilt
                // for every particle.
                #[allow(unsafe_code)]
                unsafe {
                    wh_solid::launch_unchecked(
                        client,
                        groups(c.n, CUBE),
                        CubeDim::new_1d(CUBE),
                        arg(&c.state, c.n * 4),
                        params,
                        clock,
                        arg(&path_h, path.len() / 4),
                        arg(&c.flags, c.n),
                        arg(&c.emin, c.n),
                        arg(tilts, c.n),
                        arg(&ends_h, ends.len()),
                        arg(cam, CAM),
                        arg(image, *words),
                        arg(&next, COMING / 4),
                        zoned.map(|z| arg(&z.fresh.0, z.fresh.1)).into(),
                        zoned.map(|z| arg(&z.zone.0, z.zone.1)).into(),
                        zoned.map(|z| arg(&z.head, 2)).into(),
                        zoned.map(|z| arg(&z.who.0, z.who.1)).into(),
                        c.n as u32,
                        first,
                        k0 as u32,
                        b as u32,
                        nb as u32,
                        base,
                        from.dt as f32,
                        f32::NAN,
                        zoned.map(|z| z.room as u32).into(),
                        zoned.map(|z| z.next as u32).into(),
                        slots.len() as u32,
                        c.packed,
                        onto.is_some(),
                        onto.is_some() && fine,
                        zoned.is_some(),
                    );
                }
                k0 += steps;
                dispatches += 1;
            }
            first += c.n as u32;
        }
        if let Some(v) = view {
            if zoned.is_some_and(|z| z.next) {
                let then = Start { step: end, ..*from };
                self.up_to(client, store, moons, &then, v.tau);
                let (cam, image, words) = canvas.as_ref().expect("drawn");
                let onto = contacts::Onto::Image(cam, image, *words);
                self.contacts.draw(client, moons, v.tau, onto, true);
            }
            store.now_shows(v, end, from.edits);
        }
        ((path.len() + ends.len()) as u64 * 4, dispatches, end)
    }

    /// Draw `v` after step `from.step`, unless the image shows it already.
    pub fn draw(&self, client: &Client, store: &Compact, moons: &Moons, from: &Start, v: View) {
        store.take_wanted();
        if store.shows(&v, from.step, from.edits) {
            return;
        }
        let zone = self.up_to(client, store, moons, from, v.tau).is_some();
        let (cam, image, pixels) = store.canvas(client, &v, &moons.ahead(v.tau));
        let show = |onto, two| {
            let to = To {
                onto,
                cam: &cam,
                image: (&image, pixels),
                two,
                half: half(v.size.0),
                sprites: None,
            };
            self.show(client, store, moons, from, v.tau, to);
        };
        let pays = two_pay(numbers(moons).len(), self.fine.load(Ordering::Relaxed));
        match store.pairs(client, &v).filter(|_| pays) {
            Some(p) => {
                p.begin(client);
                show(Onto::Pairs, Some(&p));
                p.end(client, &image);
                show(Onto::ImageAfterPairs, Some(&p));
            }
            None => show(Onto::Image, None),
        }
        if zone {
            let onto = contacts::Onto::Image(&cam, &image, pixels);
            self.contacts.draw(client, moons, v.tau, onto, false);
        }
        store.now_shows(v, from.step, from.edits);
    }

    /// Bring the zone of a ploughing moon to `tau` after step `from.step`, for a
    /// ring that stops the spray. Returns how many short steps that took, if there
    /// is one.
    pub fn up_to(
        &self,
        client: &Client,
        store: &Compact,
        moons: &Moons,
        from: &Start,
        tau: f64,
    ) -> Option<u32> {
        let plan = (from.depth > 0.0).then(|| contacts::plan(moons)).flatten();
        let Some(plan) = plan else {
            self.contacts.forget();
            return None;
        };
        let done = (tau / from.dt * plan.parts as f64 + 1e-6) as u32;
        let ring = self.ring(client, store, moons, from);
        Some(self.contacts.go(ring, plan, Some(done)))
    }

    /// What a plain ring's sprites are drawn from `tau` after step `from.step`.
    pub fn sprites(
        &self,
        client: &Client,
        store: &Compact,
        moons: &Moons,
        from: &Start,
        tau: f64,
    ) -> Option<(Handle, Handle)> {
        let to = self.between.as_ref()?;
        let one = std::slice::from_ref(to);
        let zone = self.up_to(client, store, moons, from, tau).is_some();
        self.show(client, store, moons, from, tau, To::sprites(store, one));
        if zone {
            let onto = contacts::Onto::Sprites(&to.0, &to.1, store.chunks[0].n);
            self.contacts.draw(client, moons, tau, onto, false);
        }
        Some(to.clone())
    }

    /// Write a plain ring's drawable outputs at step `from.step`.
    pub fn outputs(
        &self,
        client: &Client,
        store: &Compact,
        moons: &Moons,
        from: &Start,
        to: (Handle, Handle),
    ) {
        self.show(client, store, moons, from, 0.0, To::sprites(store, &[to]));
    }

    fn show(
        &self,
        client: &Client,
        store: &Compact,
        moons: &Moons,
        from: &Start,
        tau: f64,
        to: To,
    ) {
        let slots = numbers(moons);
        let next = upload_f32(client, &coming(moons, &slots));
        let (image, words) = to.image;
        let zone = self.contacts.who_is_out().filter(|_| to.sprites.is_none());
        let mut first = 0;
        for (k, (c, tilts)) in store.chunks.iter().zip(&self.tilts).enumerate() {
            let (pos, vel, len) = match to.sprites {
                Some(to) => (&to[k].0, &to[k].1, c.n * 4),
                None => (&self.none, &self.none, 4),
            };
            let none = || arg(&self.none, 4);
            let (pairs, added, way) = match to.two {
                Some(p) => (
                    arg(&p.pairs.0, p.pairs.1),
                    arg(&p.added, SUMS),
                    arg(&p.way, WAY),
                ),
                None => (none(), none(), none()),
            };
            let zone = zone.as_ref();
            let (params, clock) = c.orbits();
            // SAFETY: as above. `pos` and `vel` have a place for every particle
            // if it is written there, and the kernel leaves them alone if not.
            // The same holds for `pairs`, `added` and `way`. A pixel that `spot` gives
            // has a neighbour to the right and below, whose pairs are inside.
            #[allow(unsafe_code)]
            unsafe {
                show_solid::launch_unchecked(
                    client,
                    groups(c.n, CUBE),
                    CubeDim::new_1d(CUBE),
                    arg(&c.state, c.n * 4),
                    params,
                    clock,
                    arg(&c.flags, c.n),
                    arg(tilts, c.n),
                    arg(to.cam, CAM),
                    arg(image, words),
                    pairs,
                    added,
                    way,
                    arg(&next, COMING / 4),
                    arg(pos, len),
                    arg(vel, len),
                    zone.map(|(zone, len, ..)| arg(zone, *len)).into(),
                    zone.map(|(_, _, head, _)| arg(head, 2)).into(),
                    c.n as u32,
                    first,
                    from.step as u32,
                    from.dt as f32,
                    tau as f32,
                    f32::NAN,
                    to.half,
                    zone.map(|&(.., room)| room).into(),
                    slots.len() as u32,
                    c.packed,
                    to.onto,
                    self.fine.load(Ordering::Relaxed),
                    zone.is_some(),
                );
            }
            first += c.n as u32;
        }
    }

    /// Every particle as a sprite `tau` after step `from.step` (validation
    /// only).
    pub fn read_outputs(
        &self,
        client: &Client,
        store: &Compact,
        moons: &Moons,
        from: &Start,
        tau: f64,
    ) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
        let sizes = store.chunks.iter().map(|c| c.n * 16);
        let to: Vec<_> = sizes.map(|b| (client.empty(b), client.empty(b))).collect();
        self.show(client, store, moons, from, tau, To::sprites(store, &to));
        let (mut pos, mut vel) = (Vec::new(), Vec::new());
        for ((p, v), c) in to.iter().zip(&store.chunks) {
            pos.extend_from_slice(read_f32(client, p, c.n * 4).as_chunks::<4>().0);
            vel.extend_from_slice(read_f32(client, v, c.n * 4).as_chunks::<4>().0);
        }
        (pos, vel)
    }
}

/// A form of a kernel that a ring with solid moons needs.
#[derive(Clone, Copy)]
enum Form {
    Step { draw: bool, fine: bool },
    Show { onto: Onto, fine: bool },
}

/// Most [`forms`] for one number of moons.
pub(crate) const FORMS: usize = 9;

/// What a ring with `moons` solid moons needs, in the order in which a throw
/// does. `two`: drawing with two writes for each particle pays for this ring.
fn forms(plain: bool, moons: usize, two: bool) -> Vec<Form> {
    let step = |draw, fine| Form::Step { draw, fine };
    if plain {
        let (onto, fine) = (Onto::Sprites, true);
        return vec![step(false, false), Form::Show { onto, fine }];
    }
    let mut all = vec![step(true, true), step(true, false)];
    let mut rare = vec![step(false, false)];
    for fine in [true, false] {
        let show = |onto| Form::Show { onto, fine };
        if two && two_pay(moons, fine) {
            all.extend([show(Onto::Pairs), show(Onto::ImageAfterPairs)]);
            // Only for the colours of velocities.
            rare.push(show(Onto::Image));
        } else {
            all.push(show(Onto::Image));
        }
    }
    all.extend(rare);
    all
}

/// Compile number `form` of the kernels that `moons` solid moons need, and
/// return whether there is one. `dense`: as they are while the ring stops the spray
/// of a ploughing moon. Launched over no particles: nothing is written.
pub(crate) fn prepare(
    client: &Client,
    c: &Chunk,
    moons: usize,
    two: bool,
    form: usize,
    dense: bool,
) -> bool {
    assert!(moons <= MAX_MOONS);
    let Some(form) = forms(!c.packed, moons, two).get(form).copied() else {
        return false;
    };
    let word = || client.empty(16);
    let (rows, cam) = (client.empty(COMING * 4), client.empty(CAM * 4));
    let (tilts, one) = (word(), word());
    let (cubes, dim) = (CubeCount::Static(1, 1, 1), CubeDim::new_1d(CUBE));
    let (params, clock) = c.orbits();
    match form {
        // SAFETY: no particle, so nothing is read or written.
        #[allow(unsafe_code)]
        Form::Step { draw, fine } => unsafe {
            wh_solid::launch_unchecked(
                client,
                cubes,
                dim,
                arg(&c.state, c.n * 4),
                params,
                clock,
                arg(&rows, COMING / 4),
                arg(&c.flags, c.n),
                arg(&c.emin, c.n),
                arg(&tilts, 4),
                arg(&one, 4),
                arg(&cam, CAM),
                arg(&one, 4),
                arg(&rows, COMING / 4),
                dense.then(|| arg(&word(), 4)).into(),
                dense.then(|| arg(&word(), 4)).into(),
                dense.then(|| arg(&word(), 4)).into(),
                dense.then(|| arg(&word(), 4)).into(),
                0,
                0,
                0,
                0,
                0,
                0,
                0.0,
                f32::NAN,
                dense.then_some(0).into(),
                dense.then_some(0).into(),
                moons as u32,
                c.packed,
                draw,
                fine,
                dense,
            );
        },
        // SAFETY: the same.
        #[allow(unsafe_code)]
        Form::Show { onto, fine } => unsafe {
            show_solid::launch_unchecked(
                client,
                cubes,
                dim,
                arg(&c.state, c.n * 4),
                params,
                clock,
                arg(&c.flags, c.n),
                arg(&tilts, 4),
                arg(&cam, CAM),
                arg(&one, 4),
                arg(&word(), 4),
                arg(&word(), 4),
                arg(&word(), 4),
                arg(&rows, COMING / 4),
                arg(&word(), 4),
                arg(&word(), 4),
                dense.then(|| arg(&word(), 4)).into(),
                dense.then(|| arg(&word(), 4)).into(),
                0,
                0,
                0,
                0.0,
                0.0,
                f32::NAN,
                0,
                dense.then_some(0).into(),
                moons as u32,
                c.packed,
                onto,
                fine,
                dense,
            );
        },
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compact;
    use cosmos_core::Vec3;
    use cosmos_reference::moons::MOON_DISC;

    /// Every batch is cut at the same steps whether it comes alone or with others,
    /// no dispatch is longer than allowed, and a cut ends one.
    #[test]
    fn long_batches_come_in_pieces() {
        let n = 1_000_000;
        let most = most_steps(n);
        assert!((1..=256).contains(&most), "{most}");
        let batches = [3, 2 * most, 0, 1, most, most + 1, 5 * most + 7, 2];
        let all = Plan::new(n, 40, &batches);
        let steps = |p: &Plan| p.dispatches.iter().map(|d| d.2).collect::<Vec<_>>();
        assert!(steps(&all).iter().all(|s| (1..=most).contains(s)));
        assert_eq!(all.end, 40 + batches.iter().sum::<u64>());
        let mut at = 40;
        let mut alone = Vec::new();
        for b in batches {
            let one = Plan::new(n, at, &[b]);
            assert_eq!(steps(&one).len() as u64, b.div_ceil(most));
            alone.extend(one.cuts);
            at += b;
        }
        assert_eq!(all.cuts, alone);
        let mut at = 40;
        let ends: Vec<u64> = steps(&all)
            .iter()
            .map(|s| {
                at += s;
                at
            })
            .collect();
        assert!(all.cuts.iter().all(|c| ends.contains(c)));
        // A chunk of the largest rings.
        assert!(most_steps(compact::CHUNK) >= 1 && most_steps(usize::MAX) == 1);
        assert_eq!(most_steps(1), FUSE_MAX_STEPS);
    }

    /// A particle meets a moon at the size the moon is drawn with, and an empty
    /// row stands for a moon that has ended.
    #[test]
    fn moons_are_as_solid_as_they_look() {
        for gm in [0.0, 1e-7, 1e-5, 1e-4, 3e-4] {
            let one = Moon::circular(4, gm, Vec3::new(0.7, 0.0, 0.0), 1.0);
            let rows = coming(&Moons::new(1.0, 0.16, vec![one]), &[2, 4]);
            assert_eq!(rows.len(), COMING);
            let drawn = compact::disc_radius(MOON_DISC as f32, gm);
            assert_eq!([rows[ROW + 2], rows[3 * ROW + 2]], [drawn; 2]);
            assert_eq!([rows[2], rows[2 * ROW + 2]], [0.0; 2]);
        }
    }
}
