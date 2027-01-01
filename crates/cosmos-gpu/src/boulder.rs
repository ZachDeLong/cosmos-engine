//! A boulder in the ring patch: one large ball that hits the particles and
//! feels every hit (docs/BOULDER.md).
//!
//! It is of the particles' own ice, so with radius R it is R³ particles heavy.
//! It moves, and wraps at the edges, as a particle does. The reference is the
//! CPU trial `research/notes/boulder.rs`.
//!
//! With a boulder, the patch moves with [`travel`] in place of its own kernel.
//! In the same pass every particle
//!
//! 1. gets half of the boulder's pull, from its nearest image,
//! 2. goes along its orbit. If its way touches the boulder, it bounces off
//!    there and goes the rest of the way at its new speed,
//! 3. gets the other half of the pull, from where the two are now.
//!
//! What it got, the boulder must lose. Each cube adds that up in a fixed order,
//! and all cubes together in whole numbers, so the sum does not depend on
//! which one is first and a run repeats bit for bit. [`absorb`] then moves the
//! boulder.
//!
//! The boulder is not on the mesh and not among the particles that pull on each
//! other. It would overflow the mesh's counters.
//!
//! A fast boulder needs short moves: at most [`REACH`] radii each, or it slows
//! down too fast. So a step may have several ([`Moves`]), each with a sort and
//! contacts of its own, and the pull between particles once, in the middle or
//! next to it. A step may also be shorter than usual, for slow motion.

use super::*;
use crate::compact;

/// The farthest the boulder may go in one move, in particle radii: a usual step
/// at a speed of 100. With twice as much it loses 12 to 24% too much speed
/// (research/notes/boulder.md).
pub const REACH: f64 = 1.26;
/// Radii of a boulder.
pub const RADII: std::ops::RangeInclusive<f64> = 3.0..=40.0;
/// Parts of a usual step that time is counted in.
pub const PARTS_OF_STEP: u32 = 8;

/// Whole numbers in which hits, the places they shift and pulls are added up.
const HIT_UNIT: f32 = 4096.0;
const SHIFT_UNIT: f32 = 1048576.0;
const PULL_UNIT: f32 = 268435456.0;
/// Sums of [`travel`]: impulse, shift, pull before and pull after the motion,
/// each along x, y and z, and hits.
const GAINS: usize = 13;
/// Vectors in the boulder's own buffer: place and radius, speed and mass, and
/// for tests all impulses so far and hits.
const BODY: usize = 3;

/// The boulder, in the patch's units and frame. As for particles, `vel[1]` is
/// relative to the shear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boulder {
    pub pos: [f64; 3],
    pub vel: [f64; 3],
    pub radius: f64,
}

impl Boulder {
    /// In particle masses.
    pub fn mass(&self) -> f64 {
        self.radius.powi(3)
    }

    /// Where it would be `dt` later if nothing touched or pulled it. No edges.
    pub fn after(&self, dt: f64) -> Self {
        let ([x, y, z], [u, v, w]) = (self.pos, self.vel);
        let (s, c1) = (dt.sin(), 2.0 * (0.5 * dt).sin().powi(2));
        Self {
            pos: [
                x + 2.0 * v * c1 + u * s,
                y - 1.5 * (x + 2.0 * v) * dt + 4.0 * v * s - 2.0 * u * c1,
                z - z * c1 + w * s,
            ],
            vel: [
                u - u * c1 + 2.0 * v * s,
                v - v * c1 - 0.5 * u * s,
                w - w * c1 - z * s,
            ],
            ..*self
        }
    }

    /// Its speed against the ring around it.
    pub fn speed(&self) -> f64 {
        self.vel.iter().map(|q| q * q).sum::<f64>().sqrt()
    }

    /// How far its orbit takes it in and out, in radii. Along the orbit that is
    /// twice as far.
    pub fn reach(&self) -> f64 {
        self.vel[0].hypot(2.0 * self.vel[1])
    }
}

/// How a step is divided while there is a boulder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moves {
    /// The step is this much shorter than usual: 1, 2, 4 or 8.
    pub shorter: u32,
    /// Moves in it, each with contacts.
    pub each: u32,
}

impl Default for Moves {
    fn default() -> Self {
        Self {
            shorter: 1,
            each: 1,
        }
    }
}

impl Moves {
    /// The most moves in one step.
    pub const MOST: u32 = 8;

    /// For a step `shorter` than usual, `dt` long without that, and a boulder
    /// this fast.
    pub fn of(shorter: u32, dt: f64, speed: f64) -> Self {
        let far = speed * dt / f64::from(shorter);
        let each = (far / REACH).ceil().clamp(1.0, f64::from(Self::MOST)) as u32;
        Self { shorter, each }
    }
}

/// The boulder's buffers.
pub(super) struct Body {
    pub radius: f64,
    /// [`BODY`] vectors.
    pub state: Handle,
    gains: Handle,
}

impl Body {
    fn new(client: &Client, b: &Boulder) -> Self {
        let f = |q: f64| q as f32;
        let ([x, y, z], [u, v, w]) = (b.pos.map(f), b.vel.map(f));
        let (r, m) = (f(b.radius), f(b.mass()));
        let state = [x, y, z, r, u, v, w, m, 0.0, 0.0, 0.0, 0.0];
        Self {
            radius: b.radius,
            state: upload_f32(client, &state),
            gains: upload_u32(client, &[0; GAINS]),
        }
    }

    pub fn copy(&self, client: &Client, to: &Handle) {
        compact::copy(client, &self.state, to, 4 * BODY);
    }

    pub fn room(client: &Client) -> Handle {
        client.empty(16 * BODY)
    }
}

/// What has to be known to move by some time: see [`drift`].
struct Go {
    dt: f64,
    /// The slide of the next patch outward before and after.
    from: f64,
    to: f64,
}

#[cube]
fn whole(x: f32, unit: f32) -> u32 {
    u32::reinterpret(i32::cast_from(f32::round(x * unit)))
}

/// The boulder's own orbit: where it is after the move, relative to before, and
/// its velocity then.
#[derive(CubeType)]
struct Way {
    x: f32,
    y: f32,
    z: f32,
    u: f32,
    v: f32,
    w: f32,
}

/// Hill's equations over one move, as in [`drift`], but only how far it goes.
#[cube]
#[allow(clippy::too_many_arguments)]
fn way(x: f32, z: f32, u: f32, v: f32, w: f32, dt: f32, s: f32, c1: f32) -> Way {
    let centre = x + 2.0f32 * v;
    Way {
        x: 2.0f32 * v * c1 + u * s,
        y: 4.0f32 * v * s - 1.5f32 * centre * dt - 2.0f32 * u * c1,
        z: w * s - z * c1,
        u: u - u * c1 + 2.0f32 * v * s,
        v: v - v * c1 - 0.5f32 * u * s,
        w: w - w * c1 - z * s,
    }
}

/// Where a particle that starts at `d` from the boulder and goes `g` relative
/// to it first comes within `reach` of its centre: the part of the way, or 2 if
/// it does not. Already inside is 0.
#[cube]
fn touch(dx: f32, dy: f32, dz: f32, gx: f32, gy: f32, gz: f32, reach: f32) -> f32 {
    let mut part = 2.0f32;
    let c = dx * dx + dy * dy + dz * dz - reach * reach;
    if c <= 0.0f32 {
        part = 0.0f32;
    } else {
        let b = dx * gx + dy * gy + dz * gz;
        if b < 0.0f32 {
            let a = gx * gx + gy * gy + gz * gz;
            let q = b * b - a * c;
            if q > 0.0f32 {
                part = c / (f32::sqrt(q) - b);
            }
        }
    }
    part
}

/// Move every particle by `dt` as [`drift`] does, with the boulder's hits and
/// its pull (`pull` is G times its mass times half of `dt`, over that mass),
/// and add up in `gains` what the boulder gets back. `from` and `shift` are the
/// slide of the next patch outward before and after, `slid` how much it slides
/// in between.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
fn travel(
    pos: &mut [V4],
    vel: &mut [V4],
    count: &[Atomic<u32>],
    place: &mut [u32],
    body: &[V4],
    gains: &[Atomic<u32>],
    n: u32,
    m: u32,
    dt: f32,
    s: f32,
    c1: f32,
    size: f32,
    per: f32,
    from: f32,
    slid: f32,
    shift: f32,
    keep: f32,
    push: f32,
    pull: f32,
    low: f32,
    span: f32,
    #[comptime] sort: bool,
    #[comptime] sized: bool,
) {
    let marks = Shared::<[Atomic<u32>]>::new_slice(7usize);
    let mut pulls = Shared::<[f32]>::new_slice(CUBE as usize * 6);
    let lane = UNIT_POS;
    if lane < 7u32 {
        marks[lane as usize].store(0u32);
    }
    sync_cube();
    let i = ABSOLUTE_POS as u32;
    // What this particle pulls the boulder, before and after the motion.
    let mut ax = 0.0f32;
    let mut ay = 0.0f32;
    let mut az = 0.0f32;
    let mut cx = 0.0f32;
    let mut cy = 0.0f32;
    let mut cz = 0.0f32;
    if i < n {
        let b = body[0];
        let bv = body[1];
        let p = pos[i as usize];
        // The particle's own radius and mass.
        let mut own = 1.0f32;
        let mut light = 1.0f32;
        if comptime![sized] {
            own = own_radius(p.extract(3usize), low, span);
            light = own * own * own;
        }
        let reach = b.extract(3usize) + own;
        let mass = bv.extract(3usize);
        let bw = way(
            b.extract(0usize),
            b.extract(2usize),
            bv.extract(0usize),
            bv.extract(1usize),
            bv.extract(2usize),
            dt,
            s,
            c1,
        );
        let q = vel[i as usize];
        let x = p.extract(0usize);
        let y = p.extract(1usize);
        let z = p.extract(2usize);
        // From the boulder's image nearest to where the particle starts. The
        // same image is followed to the end.
        let turn = f32::round((x - b.extract(0usize)) * per);
        let dx = x - b.extract(0usize) - turn * size;
        let mut dy = y - b.extract(1usize) + turn * from;
        dy -= size * f32::round(dy * per);
        let dz = z - b.extract(2usize);
        let mut r2 = dx * dx + dy * dy + dz * dz;
        if r2 < reach * reach {
            r2 = reach * reach;
        }
        let inv = f32::inverse_sqrt(r2);
        let f = inv * inv * inv * pull;
        ax = f * dx;
        ay = f * dy;
        az = f * dz;
        let u = q.extract(0usize) - mass * ax;
        let v = q.extract(1usize) - mass * ay;
        let w = q.extract(2usize) - mass * az;
        let g = way(x, z, u, v, w, dt, s, c1);
        let gx = g.x - bw.x;
        let gy = g.y - bw.y + turn * slid;
        let gz = g.z - bw.z;
        let mut nx = x + g.x;
        let mut ny = y + g.y;
        let mut nz = z + g.z;
        let mut nu = g.u;
        let mut nv = g.v;
        let mut nw = g.w;
        // Where it is from the boulder at the end.
        let mut ex = dx + gx;
        let mut ey = dy + gy;
        let mut ez = dz + gz;
        let part = touch(dx, dy, dz, gx, gy, gz, reach);
        if part <= 1.0f32 {
            let tx = dx + part * gx;
            let ty = dy + part * gy;
            let tz = dz + part * gz;
            let r = f32::sqrt(tx * tx + ty * ty + tz * tz);
            if r > 0.0f32 {
                let open =
                    ((nu - bw.u) * tx + (nv - bw.v - 1.5f32 * tx) * ty + (nw - bw.w) * tz) / r;
                if open < 0.0f32 {
                    let mut apart = 0.0f32 - keep * open;
                    let least = push * (reach - r);
                    if least > apart {
                        apart = least;
                    }
                    // The part of it that the particle gets, over r.
                    let j = mass / (mass + light) * (apart - open) / r;
                    let left = (1.0f32 - part) * dt;
                    let jx = j * tx;
                    let jy = j * ty;
                    let jz = j * tz;
                    nu += jx;
                    nv += jy;
                    nw += jz;
                    nx += jx * left;
                    ny += jy * left;
                    nz += jz * left;
                    ex += jx * left;
                    ey += jy * left;
                    ez += jz * left;
                    // And the boulder the same momentum.
                    let mut jx = jx;
                    let mut jy = jy;
                    let mut jz = jz;
                    if comptime![sized] {
                        jx *= light;
                        jy *= light;
                        jz *= light;
                    }
                    marks[0usize].fetch_add(whole(jx, HIT_UNIT));
                    marks[1usize].fetch_add(whole(jy, HIT_UNIT));
                    marks[2usize].fetch_add(whole(jz, HIT_UNIT));
                    marks[3usize].fetch_add(whole(jx * left, SHIFT_UNIT));
                    marks[4usize].fetch_add(whole(jy * left, SHIFT_UNIT));
                    marks[5usize].fetch_add(whole(jz * left, SHIFT_UNIT));
                    marks[6usize].fetch_add(1u32);
                }
            }
        }
        let mut r2 = ex * ex + ey * ey + ez * ez;
        if r2 < reach * reach {
            r2 = reach * reach;
        }
        let inv = f32::inverse_sqrt(r2);
        let f = inv * inv * inv * pull;
        cx = f * ex;
        cy = f * ey;
        cz = f * ez;
        nu -= mass * cx;
        nv -= mass * cy;
        nw -= mass * cz;
        if comptime![sized] {
            // What the boulder gets of it.
            ax *= light;
            ay *= light;
            az *= light;
            cx *= light;
            cy *= light;
            cz *= light;
        }
        let k = f32::round(nx * per);
        nx -= k * size;
        ny += k * shift;
        ny -= size * f32::round(ny * per);
        pos[i as usize] = v4(nx, ny, nz, p.extract(3usize));
        vel[i as usize] = v4(nu, nv, nw, 0.0f32);
        if comptime![sort] {
            let c = cell(nx, per, m) * m + cell(ny, per, m);
            let before = count[c as usize].fetch_add(1u32);
            place[(i * 2) as usize] = c;
            place[(i * 2 + 1) as usize] = before;
        }
    }
    // Sums of 16, then of those. The order of particles is the same in every
    // run, and so are these.
    let to = (lane * 6u32) as usize;
    pulls[to] = ax;
    pulls[to + 1] = ay;
    pulls[to + 2] = az;
    pulls[to + 3] = cx;
    pulls[to + 4] = cy;
    pulls[to + 5] = cz;
    sync_cube();
    if lane < 96u32 {
        let first = (lane / 6u32) * 96u32 + lane % 6u32;
        let mut sum = 0.0f32;
        for k in 0..16u32 {
            sum += pulls[(first + 6u32 * k) as usize];
        }
        // Kept until all have read theirs.
        ax = sum;
    }
    sync_cube();
    if lane < 96u32 {
        pulls[lane as usize] = ax;
    }
    sync_cube();
    if lane < 6u32 {
        let mut sum = 0.0f32;
        for k in 0..16u32 {
            sum += pulls[(lane + 6u32 * k) as usize];
        }
        gains[(6u32 + lane) as usize].fetch_add(whole(sum, PULL_UNIT));
    }
    if lane < 7u32 {
        let got = marks[lane as usize].load();
        if got != 0u32 {
            let mut slot = lane;
            if lane == 6u32 {
                slot = 12u32;
            }
            gains[slot as usize].fetch_add(got);
        }
    }
}

/// A sum of [`travel`].
#[cube]
fn got(gains: &[Atomic<u32>], k: u32, unit: f32) -> f32 {
    f32::cast_from(i32::reinterpret(gains[k as usize].load())) / unit
}

/// Move the boulder by the same `dt` and take off it what the particles got.
/// Leaves `gains` zero.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
fn absorb(
    body: &mut [V4],
    gains: &[Atomic<u32>],
    dt: f32,
    s: f32,
    c1: f32,
    size: f32,
    per: f32,
    shift: f32,
) {
    if ABSOLUTE_POS == 0usize {
        let b = body[0];
        let bv = body[1];
        let all = body[2];
        let mass = bv.extract(3usize);
        let g = way(
            b.extract(0usize),
            b.extract(2usize),
            bv.extract(0usize),
            bv.extract(1usize),
            bv.extract(2usize),
            dt,
            s,
            c1,
        );
        let jx = got(gains, 0u32, HIT_UNIT);
        let jy = got(gains, 1u32, HIT_UNIT);
        let jz = got(gains, 2u32, HIT_UNIT);
        let sx = got(gains, 3u32, SHIFT_UNIT);
        let sy = got(gains, 4u32, SHIFT_UNIT);
        let sz = got(gains, 5u32, SHIFT_UNIT);
        // The first half of the pull goes the way with it.
        let a = way(
            0.0f32,
            0.0f32,
            got(gains, 6u32, PULL_UNIT),
            got(gains, 7u32, PULL_UNIT),
            got(gains, 8u32, PULL_UNIT),
            dt,
            s,
            c1,
        );
        let hits = f32::cast_from(gains[12].load());
        let ex = a.u + got(gains, 9u32, PULL_UNIT) - jx / mass;
        let ey = a.v + got(gains, 10u32, PULL_UNIT) - jy / mass;
        let ez = a.w + got(gains, 11u32, PULL_UNIT) - jz / mass;
        for k in 0..GAINS as u32 {
            gains[k as usize].store(0u32);
        }
        let mut x = b.extract(0usize) + (g.x + (a.x - sx / mass));
        let mut y = b.extract(1usize) + (g.y + (a.y - sy / mass));
        let z = b.extract(2usize) + (g.z + (a.z - sz / mass));
        let k = f32::round(x * per);
        x -= k * size;
        y += k * shift;
        y -= size * f32::round(y * per);
        body[0] = v4(x, y, z, b.extract(3usize));
        body[1] = v4(g.u + ex, g.v + ey, g.w + ez, mass);
        body[2] = v4(
            all.extract(0usize) + jx,
            all.extract(1usize) + jy,
            all.extract(2usize) + jz,
            all.extract(3usize) + hits,
        );
    }
}

/// [`between`] with a boulder: what touches it in the time shown bounces off it
/// in the picture too, as it will in the step. Also puts the boulder's place
/// then, and its radius, into `ball`.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
fn between_with(
    pos: &[V4],
    vel: &[V4],
    shown: &mut [V4],
    cells: &mut [u32],
    slots: &mut [u32],
    body: &[V4],
    ball: &mut [V4],
    n: u32,
    m: u32,
    dt: f32,
    s: f32,
    c1: f32,
    size: f32,
    per: f32,
    from: f32,
    slid: f32,
    keep: f32,
    low: f32,
    span: f32,
    #[comptime] sized: bool,
) {
    let i = ABSOLUTE_POS as u32;
    let b = body[0];
    let bv = body[1];
    let bw = way(
        b.extract(0usize),
        b.extract(2usize),
        bv.extract(0usize),
        bv.extract(1usize),
        bv.extract(2usize),
        dt,
        s,
        c1,
    );
    if i == 0u32 {
        ball[0] = v4(
            b.extract(0usize) + bw.x,
            b.extract(1usize) + bw.y,
            b.extract(2usize) + bw.z,
            b.extract(3usize),
        );
        ball[1] = v4(bw.u, bw.v, bw.w, bv.extract(3usize));
    }
    if i < n {
        let p = pos[i as usize];
        let q = vel[i as usize];
        let x = p.extract(0usize);
        let y = p.extract(1usize);
        let z = p.extract(2usize);
        let g = way(
            x,
            z,
            q.extract(0usize),
            q.extract(1usize),
            q.extract(2usize),
            dt,
            s,
            c1,
        );
        let mut nx = x + g.x;
        let mut ny = y + g.y;
        let mut nz = z + g.z;
        let turn = f32::round((x - b.extract(0usize)) * per);
        let dx = x - b.extract(0usize) - turn * size;
        let mut dy = y - b.extract(1usize) + turn * from;
        dy -= size * f32::round(dy * per);
        let dz = z - b.extract(2usize);
        let gx = g.x - bw.x;
        let gy = g.y - bw.y + turn * slid;
        let gz = g.z - bw.z;
        let mut own = 1.0f32;
        if comptime![sized] {
            own = own_radius(p.extract(3usize), low, span);
        }
        let part = touch(dx, dy, dz, gx, gy, gz, b.extract(3usize) + own);
        if part <= 1.0f32 {
            let tx = dx + part * gx;
            let ty = dy + part * gy;
            let tz = dz + part * gz;
            let r2 = tx * tx + ty * ty + tz * tz;
            let open = (g.u - bw.u) * tx + (g.v - bw.v - 1.5f32 * tx) * ty + (g.w - bw.w) * tz;
            if open < 0.0f32 && r2 > 0.0f32 {
                let j = 0.0f32 - (1.0f32 + keep) * open / r2 * (1.0f32 - part) * dt;
                nx += j * tx;
                ny += j * ty;
                nz += j * tz;
            }
        }
        shown[i as usize] = v4(nx, ny, nz, p.extract(3usize));
        cells[i as usize] = cell(x, per, m) * m + cell(y, per, m);
        let number = p.extract(3usize) as u32;
        slots[number as usize] = i;
    }
}

/// A number from 0 to 1 from three whole ones.
#[cube]
fn chance(a: u32, b: u32, c: u32) -> f32 {
    let mut h = a * 2654435761u32 + b * 2246822519u32 + c * 3266489917u32 + 374761393u32;
    h = (h ^ (h >> 15u32)) * 2246822519u32;
    h = (h ^ (h >> 13u32)) * 3266489917u32;
    h = h ^ (h >> 16u32);
    f32::cast_from(h >> 8u32) / 16777216.0f32
}

/// Tries to find a free place in [`make_room`].
const TRIES: u32 = 64;

/// Put the particles that are where the boulder is to be to free places
/// elsewhere, at the same height and with the same motion against the ring
/// around them. Needs sorted particles; copies all
/// of them to `out`.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
fn make_room(
    pos: &[V4],
    start: &[u32],
    out: &mut [V4],
    bx: f32,
    by: f32,
    bz: f32,
    radius: f32,
    n: u32,
    m: u32,
    size: f32,
    per: f32,
    shift: f32,
    seed: u32,
    low: f32,
    span: f32,
    most: f32,
    #[comptime] sized: bool,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let at = v4(bx, by, bz, radius);
        let p = pos[i as usize];
        let mut x = p.extract(0usize);
        let mut y = p.extract(1usize);
        let z = p.extract(2usize);
        let number = p.extract(3usize) as u32;
        let mut own = 1.0f32;
        if comptime![sized] {
            own = own_radius(p.extract(3usize), low, span);
        }
        let reach = at.extract(3usize) + own;
        if from_ball(x, y, z, at, size, per, shift) < reach * reach {
            let mut found = false;
            let mut k = 0u32;
            while !found && k < TRIES {
                let a = (chance(number, 2u32 * k, seed) - 0.5f32) * size;
                let b = (chance(number, 2u32 * k + 1u32, seed) - 0.5f32) * size;
                let far = from_ball(a, b, z, at, size, per, shift) >= reach * reach;
                if far
                    && is_free(
                        pos, start, a, b, z, own, m, size, per, shift, low, span, most, sized,
                    )
                {
                    found = true;
                }
                // The last try stands, free or not. Contacts push it out.
                if far {
                    x = a;
                    y = b;
                }
                k += 1u32;
            }
        }
        out[i as usize] = v4(x, y, z, p.extract(3usize));
    }
}

/// Distance squared to the nearest image of the boulder.
#[cube]
fn from_ball(x: f32, y: f32, z: f32, at: V4, size: f32, per: f32, shift: f32) -> f32 {
    let turn = f32::round((x - at.extract(0usize)) * per);
    let dx = x - at.extract(0usize) - turn * size;
    let mut dy = y - at.extract(1usize) + turn * shift;
    dy -= size * f32::round(dy * per);
    let dz = z - at.extract(2usize);
    dx * dx + dy * dy + dz * dz
}

/// Whether a particle of radius `own` at this place would touch none of the sorted
/// ones. The same nine cells as in [`contacts`], or for pieces of many sizes all
/// from which the largest, of radius `most`, may touch it.
#[cube]
#[allow(clippy::too_many_arguments)]
fn is_free(
    pos: &[V4],
    start: &[u32],
    x: f32,
    y: f32,
    z: f32,
    own: f32,
    m: u32,
    size: f32,
    per: f32,
    shift: f32,
    low: f32,
    span: f32,
    most: f32,
    #[comptime] sized: bool,
) -> bool {
    let mut free = true;
    let mut around = 1u32;
    if comptime![sized] {
        around = u32::cast_from(f32::ceil((own + most) * per * f32::cast_from(m)));
    }
    let cx = cell(x, per, m);
    for d in 0..2u32 * around + 1u32 {
        let mut col = cx + d;
        let mut turn = 0.0f32;
        if col < around {
            col += m;
            turn = 1.0f32;
        } else if col >= m + around {
            col -= m;
            turn = -1.0f32;
        }
        col -= around;
        let mut near = y - turn * shift;
        near -= size * f32::round(near * per);
        let cy = cell(near, per, m);
        for e in 0..2u32 * around + 1u32 {
            let line = (cy + e + m - around) % m;
            let c = col * m + line;
            for j in start[c as usize]..start[(c + 1u32) as usize] {
                let o = pos[j as usize];
                let dx = x - o.extract(0usize) + turn * size;
                let mut dy = y - o.extract(1usize) - turn * shift;
                dy -= size * f32::round(dy * per);
                let dz = z - o.extract(2usize);
                let mut touch2 = 4.0f32;
                if comptime![sized] {
                    let touch = own + own_radius(o.extract(3usize), low, span);
                    touch2 = touch * touch;
                }
                if dx * dx + dy * dy + dz * dz < touch2 {
                    free = false;
                }
            }
        }
    }
    free
}

/// The boulder's part of a picture ([`Shown`]).
#[derive(Clone)]
pub struct ShownBoulder {
    pub radius: f64,
    /// Place and radius, then speed and mass, at the moment shown: 8 f32.
    pub ball: Handle,
    /// The same at the last step.
    pub state: Handle,
}

/// A patch as it was, to go back to ([`Patch::keep`]).
pub struct Kept {
    pos: Handle,
    vel: Handle,
    boulder: Option<(f64, Handle)>,
    step: u64,
    parts: u32,
}

impl Patch {
    /// Put a boulder into the ring, or give the one there another place, speed
    /// or size. Only between steps. The particles in its place go to free ones
    /// elsewhere in the patch. `seed` decides where.
    pub fn put_boulder(&mut self, client: &Client, b: &Boulder, seed: u32) {
        self.assert_whole();
        assert!(self.setup.contacts, "only a patch with contacts is sorted");
        assert!(RADII.contains(&b.radius) && 2.0 * b.radius + 4.0 < self.setup.size);
        assert!(b.pos.iter().chain(&b.vel).all(|q| q.is_finite()));
        // Into the patch, as a particle's place would be.
        let (size, mut b) = (self.setup.size, *b);
        let k = (b.pos[0] / size).round();
        b.pos[0] -= k * size;
        b.pos[1] += k * self.shift;
        b.pos[1] -= size * (b.pos[1] / size).round();
        self.pass_sort(client);
        let n = self.n;
        make_room::launch(
            client,
            Self::cubes(n),
            CubeDim::new_1d(CUBE),
            arg(&self.pos_other, n),
            arg(&self.start, self.entries()),
            arg(&self.pos, n),
            b.pos[0] as f32,
            b.pos[1] as f32,
            b.pos[2] as f32,
            b.radius as f32,
            n as u32,
            self.m,
            size as f32,
            (1.0 / size) as f32,
            self.shift as f32,
            seed,
            self.law()[0],
            self.law()[1],
            self.sizes.map_or(1.0, |s| s.most()) as f32,
            self.sizes.is_some(),
        );
        std::mem::swap(&mut self.vel, &mut self.vel_other);
        // Those that were moved are not in their cells any more.
        self.pass_sort(client);
        self.keep_sorted();
        self.boulder = Some(Body::new(client, &b));
    }

    pub fn take_boulder(&mut self) {
        self.assert_whole();
        self.boulder = None;
        self.moves = Moves::default();
    }

    pub fn has_boulder(&self) -> bool {
        self.boulder.is_some()
    }

    /// Draw a boulder that is not in the ring, as long as there is none in it.
    pub fn show_boulder(&mut self, b: Option<Boulder>) {
        self.preview = b;
    }

    /// The buffers to draw the boulder from, if there is one.
    pub(super) fn drawn_boulder(&mut self, client: &Client) -> Option<ShownBoulder> {
        let Some(body) = &self.boulder else {
            // Not from the ring: just the numbers.
            let b = self.preview.as_ref()?;
            let state = Body::new(client, b).state;
            return Some(ShownBoulder {
                radius: b.radius,
                ball: state.clone(),
                state,
            });
        };
        let before = self.under_way.as_ref().and_then(|u| u.boulder.as_ref());
        let state = before.unwrap_or(&body.state).clone();
        let ball = self.ball.get_or_insert_with(|| client.empty(32)).clone();
        Some(ShownBoulder {
            radius: body.radius,
            ball,
            state,
        })
    }

    /// Read the boulder back. Waits for the device.
    pub fn boulder(&self, client: &Client) -> Option<Boulder> {
        let b = self.boulder.as_ref()?;
        Some(Boulder::read(&read_f32(client, &b.state, 4 * BODY)))
    }

    /// For tests: the impulse it gave so far, and hits.
    pub fn boulder_gave(&self, client: &Client) -> Option<[f32; 4]> {
        let b = self.boulder.as_ref()?;
        let all = read_f32(client, &b.state, 4 * BODY);
        Some([all[8], all[9], all[10], all[11]])
    }

    /// For tests: as if so many steps had passed already. The edges have slid
    /// that far then.
    pub fn start_at(&mut self, step: u64) {
        self.assert_whole();
        self.step = step;
        self.slide(0.0);
    }

    /// For tests: only the motion, with the boulder, for this part of a step.
    /// Counts as no step.
    pub fn move_only(&mut self, client: &Client, part: f64) {
        self.assert_whole();
        self.slide(part);
        self.pass_travel(client, 0.0, part, false);
    }

    /// For tests: places of all particles in a picture.
    pub fn read_shown(&self, client: &Client, shown: &Shown) -> Vec<[f32; 4]> {
        let all = read_f32(client, &shown.pos, 4 * self.n);
        all.as_chunks::<4>().0.to_vec()
    }

    /// How steps are divided from the next one on. Without a boulder that
    /// changes nothing.
    pub fn divide(&mut self, moves: Moves) {
        assert!([1, 2, 4, 8].contains(&moves.shorter) && (1..=Moves::MOST).contains(&moves.each));
        match &mut self.under_way {
            Some(u) => u.then_moves = moves,
            None => self.moves = moves,
        }
    }

    pub fn moves(&self) -> Moves {
        self.moves
    }

    /// Copy the patch as it is now. Only between steps.
    pub fn keep(&self, client: &Client) -> Kept {
        self.assert_whole();
        let words = self.n * 4;
        let copy = |h: &Handle| {
            let to = client.empty(words * 4);
            compact::copy(client, h, &to, words);
            to
        };
        let boulder = self.boulder.as_ref().map(|b| {
            let to = Body::room(client);
            b.copy(client, &to);
            (b.radius, to)
        });
        Kept {
            pos: copy(&self.pos),
            vel: copy(&self.vel),
            boulder,
            step: self.step,
            parts: self.parts,
        }
    }

    /// Go back to it.
    pub fn go_back(&mut self, client: &Client, to: &Kept) {
        // Counters may be half full otherwise.
        self.finish_step(client);
        compact::copy(client, &to.pos, &self.pos, self.n * 4);
        compact::copy(client, &to.vel, &self.vel, self.n * 4);
        (self.step, self.parts) = (to.step, to.parts);
        self.moves = Moves::default();
        self.boulder = to.boulder.as_ref().map(|(radius, state)| {
            let body = Body {
                radius: *radius,
                state: Body::room(client),
                gains: upload_u32(client, &[0; GAINS]),
            };
            compact::copy(client, state, &body.state, 4 * BODY);
            body
        });
        self.slide(0.0);
        self.pass_sort(client);
        self.keep_sorted();
    }

    /// [`Self::pass_drift`] with the boulder, and then the boulder itself.
    pub(super) fn pass_travel(&self, client: &Client, from: f64, to: f64, sort: bool) {
        let body = self.boulder.as_ref().expect("a boulder");
        let go = Go {
            dt: (to - from) * self.dt(),
            from: self.slid(from),
            to: self.slid(to),
        };
        let (n, size) = (self.n, self.setup.size);
        let (s, c1) = (go.dt.sin(), 2.0 * (0.5 * go.dt).sin().powi(2));
        // G times one particle's mass is 12 times the Hill ratio cubed.
        let pull = 12.0 * self.setup.hill.powi(3) * 0.5 * go.dt;
        travel::launch(
            client,
            Self::cubes(n),
            CubeDim::new_1d(CUBE),
            arg(&self.pos, n),
            arg(&self.vel, n),
            arg(&self.count, self.entries()),
            arg(&self.place, n * 2),
            arg(&body.state, BODY),
            arg(&body.gains, GAINS),
            n as u32,
            self.m,
            go.dt as f32,
            s as f32,
            c1 as f32,
            size as f32,
            (1.0 / size) as f32,
            go.from as f32,
            (1.5 * size * go.dt) as f32,
            go.to as f32,
            self.setup.restitution as f32,
            self.setup.push as f32,
            pull as f32,
            self.law()[0],
            self.law()[1],
            sort,
            self.sizes.is_some(),
        );
        absorb::launch(
            client,
            CubeCount::Static(1, 1, 1),
            CubeDim::new_1d(1),
            arg(&body.state, BODY),
            arg(&body.gains, GAINS),
            go.dt as f32,
            s as f32,
            c1 as f32,
            size as f32,
            (1.0 / size) as f32,
            go.to as f32,
        );
    }

    /// [`between`] with the boulder, `ahead` of the state `now`, when the edges
    /// had slid by `from`.
    pub(super) fn pass_between(
        &self,
        client: &Client,
        [pos, vel]: &[Handle; 2],
        [shown, cells, slots]: [&Handle; 3],
        b: &ShownBoulder,
        from: f64,
        ahead: f64,
    ) {
        let (n, size) = (self.n, self.setup.size);
        between_with::launch(
            client,
            Self::cubes(n),
            CubeDim::new_1d(CUBE),
            arg(pos, n),
            arg(vel, n),
            arg(shown, n),
            arg(cells, n),
            arg(slots, n),
            arg(&b.state, BODY),
            arg(&b.ball, 2),
            n as u32,
            self.m,
            ahead as f32,
            ahead.sin() as f32,
            (2.0 * (0.5 * ahead).sin().powi(2)) as f32,
            size as f32,
            (1.0 / size) as f32,
            from as f32,
            (1.5 * size * ahead) as f32,
            self.setup.restitution as f32,
            self.law()[0],
            self.law()[1],
            self.sizes.is_some(),
        );
    }
}

impl Boulder {
    /// From the first two vectors of its buffer, or of [`ShownBoulder::ball`].
    pub fn read(words: &[f32]) -> Self {
        let f = |k: usize| f64::from(words[k]);
        Self {
            pos: [f(0), f(1), f(2)],
            vel: [f(4), f(5), f(6)],
            radius: f(3),
        }
    }
}
