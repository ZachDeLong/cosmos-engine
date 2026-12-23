//! Where every particle is within a step, for slow motion
//! (research/notes/slow-motion.md).
//!
//! In slow motion a step of the ring lasts many frames. The quick way to draw in
//! between moves a particle round the planet at a fixed distance. It leaves out
//! the way in and out and the pull of the moons, so the particle jumps when the
//! step ends. Here a kernel works out the coming step and stops it at the moment
//! that is shown: the half kick that opens the step and an exact orbit from there,
//! about the planet or, where [`crate::near`] takes the step so, about the moon.
//! That is where the step ends, too, so nothing jumps.
//!
//! **Even pulls.** The method gives the pull of a moon in two kicks, one at each
//! end of a step. Followed to the letter a path near a moon has a corner at every
//! step. On screen the same pull comes evenly instead ([`evenly`]): the place and
//! the speed are those of the method at both ends, and there is no corner. In
//! between the two differ by no more than the pull moves a particle in half a step,
//! and the even one is nearer to the true path.
//!
//! **Tint.** A particle is marked when a step has brought it close to a moon. Here
//! it takes the tint when it comes close, and not with all others when the step
//! ends ([`comes_close`]).
//!
//! Rings with solid moons do the same in [`crate::solid`]. Nothing here writes the
//! state of a ring, so a run is the same however it is drawn.

// Kernels clamp by hand, a kernel's variable needs a value before its branches
// give it one, and an `if` that is settled when the kernel is built stands alone.
#![allow(clippy::manual_clamp, unused_assignments, clippy::collapsible_if)]

use crate::compact::{CAM, Chunk, Compact, UNITS, View, groups};
use crate::context::Client;
use crate::light::{FOUR, SUMS, WAY, add_pairs, half};
use crate::near::{Look, ROW, about_moon, look, tide};
use crate::packing::{Orbit, orbit_at};
use crate::solid::{Onto, To, add_light, drift, spot};
use crate::wh::{CUBE, DIAG_U, arg, closest2, turn_angle, upload_f32};
use cosmos_reference::moons::Moon;
use cosmos_reference::near::{GONE, Rows};
use cubecl::prelude::*;
use cubecl::server::Handle;

// ---------------------------------------------------------------- kernels

/// At the share `part` of a step of length `dt`: what to add to a place for each
/// unit of the pull at the step's start and at its end, and to a velocity.
///
/// The step has given half of each pull at its ends. A cubic takes that back at
/// first and gives it by and by, so that a place is as it was at both ends and a
/// velocity as after both kicks.
#[cube]
pub(crate) fn evenly(part: f32, dt: f32) -> (f32, f32, f32, f32) {
    let left = 1.0f32 - part;
    let half = 0.5f32 * dt;
    let far = half * dt * part * left;
    (
        0.0f32 - far * left,
        0.0f32 - far * part,
        half * left * (3.0f32 * part - 1.0f32),
        half * part * (3.0f32 * part - 2.0f32),
    )
}

/// Whether a particle has come within the marking distance of a moon by the share
/// `part` of a step, in which the moon goes from `o` to `d` as it sees it. `limit`:
/// 1 / (that distance)². As the kernels measure it over a whole step.
#[cube]
#[allow(clippy::too_many_arguments)]
pub(crate) fn comes_close(
    ox: f32,
    oy: f32,
    oz: f32,
    dx: f32,
    dy: f32,
    dz: f32,
    limit: f32,
    part: f32,
) -> bool {
    let x = ox + (dx - ox) * part;
    let y = oy + (dy - oy) * part;
    let z = oz + (dz - oz) * part;
    limit > 0.0f32 && closest2(ox, oy, oz, x, y, z) * limit < 1.0f32
}

/// Every particle `tau` after step `k`.
///
/// `moons`: [`ROW`] floats for each of `nm` moons, at the start of the step, at
/// `parts` − 1 moments within it and at its end, as [`crate::near`] has them, and
/// last at `tau`. `about`: steps close to a moon are taken about it. `marking`:
/// particles that come close are marked. `flags`: packed as in [`crate::compact`],
/// or with `wide` as a plain ring keeps them.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn show_between(
    state: &[f32],
    params: &[u32],
    clock: &[u32],
    flags: &[u32],
    moons: &[f32],
    cam: &[f32],
    image: &[Atomic<u32>],
    pairs: &[Atomic<u32>],
    added: &[Atomic<u32>],
    way: &[u32],
    out_pos: &mut [f32],
    out_vel: &mut [f32],
    n: u32,
    k: u32,
    parts: u32,
    marking: u32,
    dt: f32,
    tau: f32,
    nan: f32,
    half: u32,
    #[comptime] nm: u32,
    #[comptime] about: bool,
    #[comptime] orbits: bool,
    #[comptime] wide: bool,
    #[comptime] onto: Onto,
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
        let dr = state[b];
        let u = state[b + 1];
        let w = state[b + 2];
        let ph = state[b + 3];
        let Orbit {
            r0,
            vc,
            h,
            turn0,
            rate,
        } = orbit_at(params, clock, i, orbits);
        let mut mark = 0u32;
        if comptime![wide] {
            mark = flags[(i * 8u32 + 7u32) as usize];
        } else {
            mark = (flags[i as usize] >> 7u32) & 3u32;
        }

        let start = turn_angle(turn0 + k * rate);
        let c = f32::cos(start + ph);
        let s = f32::sin(start + ph);
        let rr = r0 * (1.0f32 + dr);
        let x = rr * c;
        let y = rr * s;
        let vr = vc * u;
        let vt = vc * (1.0f32 + w);
        let stride = nm * 8u32;
        let ends = parts * stride;
        let part = tau / dt;

        // Its place at `tau`, its velocity, and where the step ends.
        let mut px = nan;
        let mut py = nan;
        let mut vx = 0.0f32;
        let mut vy = 0.0f32;
        let mut ex = nan;
        let mut ey = nan;

        let Look { ax, ay, about: j } = look(moons, 0u32, c, s, rr, u, w, vc, dt, nm);
        let mut planet = true;
        if comptime![about] {
            if j < 99u32 {
                // A step about moon `j`, as `near::step_about` takes it.
                planet = false;
                let mut own = 1u32;
                let mut next = 0u32;
                if parts > 1u32 && moons[(stride + 2u32) as usize] < 0.0f32 {
                    next = ends;
                } else {
                    own = parts;
                    next = stride;
                }
                let m = (j * 8u32) as usize;
                let root = f32::sqrt(moons[m + 2]);
                let hp = dt / f32::cast_from(own);
                let mut whole = (part * f32::cast_from(own)) as u32;
                if whole + 1u32 > own {
                    whole = own - 1u32;
                }
                let mut qx = x - moons[m];
                let mut qy = y - moons[m + 1];
                let mut qvx = vr * c - vt * s - moons[m + 5];
                let mut qvy = vr * s + vt * c - moons[m + 6];
                let g = tide(moons, 0u32, j, qx, qy, nm);
                let mut gx = g.x;
                let mut gy = g.y;
                // `at` counts parts. The one that `tau` is in is also stopped there.
                for at in 0..own {
                    qvx += gx * 0.5f32 * hp;
                    qvy += gy * 0.5f32 * hp;
                    let to = about_moon(qx, qy, qvx / root, qvy / root, hp * root);
                    let g = tide(moons, (at + 1u32) * next, j, to.x, to.y, nm);
                    if at == whole {
                        let rest = tau - f32::cast_from(whole) * hp;
                        let now = about_moon(qx, qy, qvx / root, qvy / root, rest * root);
                        let (p0, p1, v0, v1) = evenly(rest / hp, hp);
                        let t = (ends + stride + j * 8u32) as usize;
                        px = now.x + moons[t] + gx * p0 + g.x * p1;
                        py = now.y + moons[t + 1] + gy * p0 + g.y * p1;
                        vx = now.vx * root + moons[t + 5] + gx * v0 + g.x * v1;
                        vy = now.vy * root + moons[t + 6] + gy * v0 + g.y * v1;
                    }
                    qx = to.x;
                    qy = to.y;
                    gx = g.x;
                    gy = g.y;
                    qvx = to.vx * root + gx * 0.5f32 * hp;
                    qvy = to.vy * root + gy * 0.5f32 * hp;
                }
                let e = (own * next + j * 8u32) as usize;
                ex = qx + moons[e];
                ey = qy + moons[e + 1];
            }
        }
        if planet {
            let hk = 0.5f32 * dt / vc;
            let u1 = u + (ax * c + ay * s) * hk;
            let w1 = w + (ay * c - ax * s) * hk;
            let (dre, _ue, _we, dze, corre, _ie, oke) = drift(dr, u1, w1, h, true);
            let mut known = oke;
            if oke {
                let a = start + h + ph + dze + corre;
                let far = r0 * (1.0f32 + dre);
                ex = far * f32::cos(a);
                ey = far * f32::sin(a);
                let (drp, up, wp, dzp, corrp, _ip, okp) = drift(dr, u1, w1, part * h, true);
                known = okp;
                if okp {
                    let a = start + part * h + ph + dzp + corrp;
                    let cp = f32::cos(a);
                    let sp = f32::sin(a);
                    let far = r0 * (1.0f32 + drp);
                    px = far * cp;
                    py = far * sp;
                    let out = vc * up;
                    let along = vc * (1.0f32 + wp);
                    vx = out * cp - along * sp;
                    vy = out * sp + along * cp;
                }
            }
            if comptime![about] {
                let r1 = 1.0f32 + dr;
                let bound = 2.0f32 / r1 - u1 * u1 - (1.0f32 + w1) * (1.0f32 + w1);
                if !known && (bound > 0.0f32 || rr < GONE) {
                    // The other solver takes any orbit.
                    let out = vc * u1;
                    let along = vc * (1.0f32 + w1);
                    let gx = out * c - along * s;
                    let gy = out * s + along * c;
                    let to = about_moon(x, y, gx, gy, dt);
                    ex = to.x;
                    ey = to.y;
                    let now = about_moon(x, y, gx, gy, tau);
                    px = now.x;
                    py = now.y;
                    vx = now.vx;
                    vy = now.vy;
                }
            }
            // The pull where the step ends.
            let mut bx = 0.0f32;
            let mut by = 0.0f32;
            #[unroll]
            for l in 0..nm {
                let m = (ends + l * 8u32) as usize;
                if moons[m + 2] > 0.0f32 {
                    let dx = moons[m] - ex;
                    let dy = moons[m + 1] - ey;
                    let d2 = dx * dx + dy * dy;
                    let g = moons[m + 2] / (d2 * f32::sqrt(d2));
                    bx += dx * g - moons[m] * moons[m + 3];
                    by += dy * g - moons[m + 1] * moons[m + 3];
                }
            }
            let (p0, p1, v0, v1) = evenly(part, dt);
            px += ax * p0 + bx * p1;
            py += ay * p0 + by * p1;
            vx += ax * v0 + bx * v1;
            vy += ay * v0 + by * v1;
        }
        if marking > 0u32 && mark == 0u32 {
            #[unroll]
            for l in 0..nm {
                let o = (l * 8u32) as usize;
                let m = (ends + l * 8u32) as usize;
                let close = comes_close(
                    moons[o] - x,
                    moons[o + 1] - y,
                    0.0f32,
                    moons[m] - ex,
                    moons[m + 1] - ey,
                    0.0f32,
                    moons[m + 4],
                    part,
                );
                if close {
                    mark = 1u32;
                }
            }
        }

        if comptime![onto == Onto::Pairs] {
            let at = spot(cam, px, py, 0.0f32);
            if at.seen {
                add_pairs(pairs, at, cam[22] as u32, half, mark);
                sum[0usize].fetch_add(UNITS);
            }
        } else if comptime![onto != Onto::Sprites] {
            let far = f32::sqrt(px * px + py * py) * vc;
            let out = (vx * px + vy * py) / far;
            let along = (vy * px - vx * py) / far - 1.0f32;
            add_light(cam, image, px, py, 0.0f32, out, along, mark, 0u32);
        } else {
            // As `moons::write_outputs` writes them.
            let mut hue = 0.0f32;
            if mark > 0u32 {
                hue = 1.0f32;
            }
            let finite =
                f32::abs(px) < f32::MAX && f32::abs(vx) < f32::MAX && f32::abs(vy) < f32::MAX;
            if !finite {
                px = 1.0e6f32; // PARKED_X
                py = 0.0f32;
                vx = 0.0f32;
                vy = 1.0f32;
                hue = 0.0f32;
            }
            out_pos[b] = px;
            out_pos[b + 1] = py;
            out_pos[b + 2] = 0.0f32;
            out_pos[b + 3] = 1.0f32;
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

/// The step that a ring is about to take, and the moment of it that is shown.
pub(crate) struct Coming {
    /// The moons in that step, and how many moments it has.
    pub rows: Rows,
    /// The moons at `tau`: each in its own place there, and as they are drawn.
    pub then: Vec<Moon>,
    pub shown: Vec<Moon>,
    /// Steps close to a moon are taken about it.
    pub about: bool,
    /// Particles that come close to a moon are marked.
    pub marking: bool,
    pub step: u64,
    pub edits: usize,
    pub dt: f64,
    pub tau: f64,
}

impl Coming {
    fn words(&self) -> Vec<f32> {
        let then = self
            .then
            .iter()
            .map(|m| cosmos_reference::near::Row::new(m, 1.0, 1.0));
        let all = self.rows.rows.iter().copied().chain(then);
        let mut all: Vec<f32> = all.flat_map(|r| r.words()).collect();
        all.resize(all.len().max(ROW), 0.0);
        all
    }
}

/// Bring every particle of `chunks` to where it is shown. `wide`: they are a plain
/// ring's own buffers, with its diagnostics for flags.
fn show<'a>(
    client: &Client,
    chunks: impl Iterator<Item = &'a Chunk>,
    now: &Coming,
    wide: bool,
    none: &Handle,
    to: To,
) {
    let words = now.words();
    let moons = upload_f32(client, &words);
    let (image, pixels) = to.image;
    for (k, c) in chunks.enumerate() {
        let (pos, vel, len) = match to.sprites {
            Some(to) => (&to[k].0, &to[k].1, c.n * 4),
            None => (none, none, 1),
        };
        let one = || arg(none, 1);
        let (pairs, added, way) = match to.two {
            Some(p) => (
                arg(&p.pairs.0, p.pairs.1),
                arg(&p.added, SUMS),
                arg(&p.way, WAY),
            ),
            None => (one(), one(), one()),
        };
        let (params, clock) = c.orbits();
        // SAFETY: every buffer holds `n` particles, and `moons` a row for each moon
        // at every moment of the step and at `tau`. What the kernel does not write
        // into is a stand-in. `spot` gives only pixels that have a neighbour to the
        // right and below, inside the image and the pairs. Every loop ends.
        #[allow(unsafe_code)]
        unsafe {
            show_between::launch_unchecked(
                client,
                groups(c.n, CUBE),
                CubeDim::new_1d(CUBE),
                arg(&c.state, c.n * 4),
                params,
                clock,
                arg(&c.flags, if wide { c.n * DIAG_U } else { c.n }),
                arg(&moons, words.len()),
                arg(to.cam, CAM),
                arg(image, pixels),
                pairs,
                added,
                way,
                arg(pos, len),
                arg(vel, len),
                c.n as u32,
                now.step as u32,
                now.rows.parts as u32,
                now.marking as u32,
                now.dt as f32,
                now.tau as f32,
                f32::NAN,
                to.half,
                now.rows.count as u32,
                now.about,
                c.packed,
                wide,
                to.onto,
            );
        }
    }
}

/// Draw `v` in a large ring, unless its image shows it already.
pub(crate) fn draw(client: &Client, store: &Compact, now: &Coming, v: View) {
    store.take_wanted();
    if store.shows(&v, now.step, now.edits) {
        return;
    }
    let (cam, image, pixels) = store.canvas(client, &v, &now.shown);
    let show = |onto, two| {
        let to = To {
            onto,
            cam: &cam,
            image: (&image, pixels),
            two,
            half: half(v.size.0),
            sprites: None,
        };
        show(client, store.chunks.iter(), now, false, &store.no_image, to);
    };
    match store.pairs(client, &v) {
        Some(p) => {
            p.begin(client);
            show(Onto::Pairs, Some(&p));
            p.end(client, &image);
            show(Onto::ImageAfterPairs, Some(&p));
        }
        None => show(Onto::Image, None),
    }
    store.now_shows(v, now.step, now.edits);
}

/// Write what sprites are drawn from into `to`, positions and velocities for each
/// chunk. `wide`: see [`show`].
pub(crate) fn sprites<'a>(
    client: &Client,
    chunks: impl Iterator<Item = &'a Chunk>,
    now: &Coming,
    wide: bool,
    to: &[(Handle, Handle)],
) {
    let none = client.empty(CAM * 4);
    let to = To {
        onto: Onto::Sprites,
        cam: &none,
        image: (&none, 1),
        two: None,
        half: 0,
        sprites: Some(to),
    };
    show(client, chunks, now, wide, &none, to);
}

/// Compile what drawing a ring needs with `moons` moons, ahead of the first time.
/// `two`: a large ring may be drawn with two writes for each particle. Launched over
/// no particles: nothing is written.
pub(crate) fn prepare(
    client: &Client,
    c: &Chunk,
    moons: usize,
    about: bool,
    wide: bool,
    two: bool,
) {
    let forms: &[Onto] = match (c.packed, two) {
        (false, _) => &[Onto::Sprites],
        (true, false) => &[Onto::Image],
        (true, true) => &[Onto::Pairs, Onto::ImageAfterPairs, Onto::Image],
    };
    for &onto in forms {
        let rows = client.empty(3 * ROW * moons.max(1) * 4);
        let word = || client.empty(CAM * 4);
        let all: Vec<Handle> = (0..8).map(|_| word()).collect();
        let (params, clock) = c.orbits();
        // SAFETY: no particle, so nothing is read or written.
        #[allow(unsafe_code)]
        unsafe {
            show_between::launch_unchecked(
                client,
                CubeCount::Static(1, 1, 1),
                CubeDim::new_1d(CUBE),
                arg(&c.state, c.n * 4),
                params,
                clock,
                arg(&all[0], 1),
                arg(&rows, 3 * ROW * moons.max(1)),
                arg(&all[1], CAM),
                arg(&all[2], 1),
                arg(&all[3], 1),
                arg(&all[4], SUMS.min(CAM)),
                arg(&all[5], WAY),
                arg(&all[6], 1),
                arg(&all[7], 1),
                0,
                0,
                1,
                0,
                0.0,
                0.0,
                f32::NAN,
                0,
                moons as u32,
                about,
                c.packed,
                wide,
                onto,
            );
        }
    }
}
