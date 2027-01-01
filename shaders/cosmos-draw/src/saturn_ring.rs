//! Saturn's ring (docs/FLIGHT.md section 3, ADR-059). The host is
//! `cosmos-viewer/src/ring_draw.rs`, what is in the maps `ring_map.rs`.
//!
//! Each pixel follows its line of sight to the ring's plane, looks up how much ice
//! is there, and works out what comes through it and what it throws back. The ring
//! is not a picture: any map of ice will do, by distance and by angle.
//!
//! **A pixel is a stretch of the plane,** short from above and very long from the
//! side. It is cut to where there is ring, and light is taken in a few places
//! along what is left, each as wide as its share. So the ring gets thinner and
//! fainter down to nothing as one comes into its plane, and nothing flickers.
//! Along the stretch, places are even in one over the distance, as they are for
//! the eye.
//!
//! **How it is lit** (research/notes/ring-light.md). Two kinds of ice throw light: the ring's
//! own pieces, bright with the Sun behind the eye and dark against it ([`phase`]), and the
//! fine grains of what a moon has just broken, which throw it on ([`grains_phase`]). How much
//! there is of both along the line of sight comes from the particles' counters. Where those
//! are few they are gathered from farther around, in smaller copies of the counters
//! ([`counts_first_fs`]): the light is even, and single pieces only glint in it.
//!
//! Lengths are in Saturn's radii at the equator, along its axis (z) and two that do
//! not turn with it (x and y).

use crate::smoothstep as step;
use spirv_std::glam::{vec2, vec3, vec4, UVec2, Vec2, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::{Image, Sampler};

type Flat = Image!(2D, type = f32, sampled);

fn within(x: f32) -> f32 {
    x.max(0.0).min(1.0)
}

/// The camera, as the planets have it (`Look` in cosmos-planet). Mirrored on the host.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Look {
    /// w: tangent of half the field of view, across and up.
    pub right: Vec4,
    pub up: Vec4,
    /// Pixels across and down, radians of a pixel, dots' size.
    pub size: Vec4,
    /// Unused.
    pub rest: Vec4,
}

const PI: f32 = core::f32::consts::PI;
/// How bright a colour is to the eye.
const LIGHT: Vec3 = vec3(0.2126, 0.7152, 0.0722);
/// Light of Saturn on the part of the ring in its shadow. A guess.
const HINT: f32 = 0.0005;
/// Sizes of our own grooves, see [`grooves`].
pub const GROOVES: usize = 6;
/// How the side in the Sun is exposed: up to so many times as bright, and half that where
/// there is so much light. `FILM` in `ring_map.rs`.
const FILM: (f32, f32) = (1.9, 0.028);
/// The same for broken ice, which has to be seen where there is little of it.
const FRESH: f32 = 1.6;
/// The least share of light that is left to what is thrown out of the ring, when the side
/// in the Sun is exposed like film.
const FAINT: f32 = 0.35;
/// Particles that a moon has thrown out fly about the plane, and nothing tells how far
/// along the line of sight they are. So they are taken to be in a cloud that gets thinner
/// this fast with the height over the plane and with the distance from Saturn, in its
/// radii. As counted in a ring that a moon had crossed for 5, 60 and 600 days: two thirds
/// of what was out there were within 0.02 to 0.08 of the plane, and nearly all within 4.5
/// of Saturn.
const CLOUD: (f32, f32) = (0.08, 2.5);
/// Where the ring's own ice ends: a little beyond the A ring's edge. What is counted there
/// and what is counted beyond is never taken together.
const EDGE: f32 = 2.276;
/// Counters that a splashed particle has for each of another (`SHINE` in cosmos-reference).
const SHINE: f32 = 10.0;
/// How many times farther than chance the particles have to be from what was measured before
/// they are believed: from where on, and from where on wholly.
const SURE: (f32, f32) = (3.0, 4.5);
/// Smaller copies of the counters that are asked for that, from single pixels to 64.
const LEVELS: i32 = 7;
/// Particles that a pixel's light is gathered from where a moon has torn the ring: as many as
/// it takes to see a hole.
const FEW: f32 = 6.0;
/// But from no farther than the copy of this size has it, some eight pixels: a gap that ice
/// beside it fills is none.
const NEAR: f32 = 3.0;
/// So many places to either side along the ring, 4 pixels apart, tell of a thread.
const THREAD: i32 = 4;
/// How much of the ring's light single particles keep, as glints. The game's particles stand
/// for far more pieces than one could draw.
const GLINTS: f32 = 0.05;
/// How much of the ring's unevenness is left, from one particle's place to the next.
const CLUMPS: f32 = 0.30;
/// How much of the grain is left where a moon has torn the ring.
const TORN: f32 = 0.3;
/// The light of what flies: how much of it is where its particles are, to a pixel, and how
/// much is taken over some more pixels around (and over which copies). The last two only as
/// far as there are many: then they are a veil, and one alone would be a glowing ball.
const VEIL: [(f32, f32); 4] = [(0.0, 0.60), (1.0, 0.15), (2.6, 0.15), (4.2, 0.10)];
/// Broken ice: how much of it are fine grains, and its colour. Our choice.
const FINE: f32 = 0.5;
const SPLINTERS: Vec3 = vec3(1.0, 0.93, 0.80);
/// What a splashed particle hides, against one of the ring: the counters make ten of it, as
/// broken ice shows more surface. All of that spray would be as dense as a wall. So thin a
/// veil is our choice.
const SPRAY: f32 = 0.012;
/// How bright its lumps are at Voyager's angle: as the B ring's, no brighter.
const LUMPS: f32 = 0.8;
/// Most moons of the player's own in the ring.
pub const MOONS: usize = 8;

/// Mirrored on the host.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Ring {
    /// Left, bottom, right and top of its square on the image, from -1 to 1.
    pub quad: Vec4,
    /// Its axes along the ecliptic. w: how flat Saturn is, the angle of the map's
    /// first column, and kilometres in a radius.
    pub x: Vec4,
    pub y: Vec4,
    pub z: Vec4,
    /// The camera from Saturn's middle. w: how far that is along the plane.
    pub eye: Vec4,
    /// Towards the Sun. w: half the angle that the Sun takes up.
    pub sun: Vec4,
    /// From where to where the map reaches, and what was measured finely.
    pub reach: Vec4,
    /// How bright a picture is taken, how much of the fine map there is, kilometres
    /// in a row of it, and rows.
    pub fine: Vec4,
    /// Half the ring's thickness; how much of our own grooves; how much dust is
    /// between the pieces, and from where on there is much of it.
    pub more: Vec4,
    /// Light of the mist that one flies through in the plane itself, and how much
    /// it hides.
    pub mist: Vec4,
    /// Places of the map for a step outwards against those for a step round: a map of
    /// one angle is even in both then, and is looked up once. The same for how the ice
    /// looks. How many of the player's moons there are. Where the map of how it looks
    /// ends, which that of the ice may not.
    pub shape: Vec4,
    /// For each size of groove: where the camera is in it (a whole number and a
    /// rest), its length in km, and how deep it is.
    pub groove: [Vec4; GROOVES],
    /// The player's moons, which lie in the ring's plane: their middles from the
    /// camera, and their radii.
    pub moon: [Vec4; MOONS],
    /// The camera's axes along those of the ring. w: tangent of half the field of view.
    pub right: Vec4,
    pub up: Vec4,
}

/// The ring's own particles, in place of the map (docs/FLIGHT.md, step 4): what they
/// have been counted into, pixel by pixel. Mirrored on the host.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Grains {
    /// How much of the ring is drawn from them, 0 (the map alone) to 1; how much of
    /// the ring's plane a counter's unit hides, in Saturn's radii squared; how much
    /// of the grain shows; and 1 for the colours of velocities.
    pub how: Vec4,
    /// Pixels across and down, and the counter's units of a particle. One unused.
    pub image: Vec4,
    /// Colour of those that passed close to a moon, and how much of it shows.
    pub mark: Vec4,
    /// Brightness, by the player; and how much the ring still has the fine structure
    /// that it was measured with, 0 to 1. The others are unused.
    pub more: Vec4,
}

#[spirv(vertex(entry_point_name = "saturn_ring_vs"))]
pub fn ring_vs(
    #[spirv(vertex_index)] vertex_index: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] ring: &Ring,
    #[spirv(position)] out_pos: &mut Vec4,
) {
    let i = vertex_index % 6;
    let right = i == 1 || i == 2 || i == 4;
    let top = i == 2 || i == 4 || i == 5;
    let x = if right { ring.quad.z } else { ring.quad.x };
    let y = if top { ring.quad.w } else { ring.quad.y };
    *out_pos = vec4(x, y, 0.5, 1.0);
}

/// How much light comes through ice of the thickness `tau` at a height with the
/// sine `mu`.
pub fn through(tau: f32, mu: f32) -> f32 {
    (-tau / mu.max(1e-5)).exp()
}

/// The share of the Sun's disc that is seen beside an edge. `x`: how far its middle
/// is out, in its own radii.
fn beside(x: f32) -> f32 {
    let x = x.max(-1.0).min(1.0);
    0.5 + (x * (1.0 - x * x).max(0.0).sqrt() + x.asin()) / PI
}

/// Sunlight at `q` in the ring's plane: how much Saturn leaves of it. `wide`: of a
/// pixel there.
fn sunlit(ring: &Ring, q: Vec2, wide: f32) -> f32 {
    sunlit_over(ring, q.extend(0.0), wide, 0.0)
}

/// The same for a place that need not be in the plane, and for ice that is spread around
/// it: `soft`, across the sunlight to either side.
fn sunlit_over(ring: &Ring, q: Vec3, wide: f32, soft: f32) -> f32 {
    let flat = ring.x.w;
    let s = vec3(ring.sun.x, ring.sun.y, ring.sun.z / flat).normalize();
    let q = vec3(q.x, q.y, q.z / flat);
    let along = -q.dot(s);
    if along <= 0.0 {
        return 1.0;
    }
    let miss = (q + s * along).length();
    // Beside Saturn, before its shadow begins, there is none however wide the ice is spread.
    let half = ring.sun.w * along + 0.5 * wide + soft.min(along) + 1e-6;
    beside((miss - 1.0) / half)
}

/// Light that goes back from the side in the Sun, and from the other side what
/// gets through between the pieces, both for ice that throws back everything
/// (`lit` and `dark` in `ring_map.rs`). `sun` and `eye`: sines of the heights.
pub(crate) fn thrown(tau: f32, sun: f32, eye: f32, same_side: bool) -> f32 {
    let (a, b) = (1.0 / sun.max(1e-4), 1.0 / eye.max(1e-4));
    if same_side {
        0.25 * (1.0 - (-tau * (a + b)).exp()) * b / (a + b)
    } else {
        // The smaller of the two fades slowly, the other fast.
        let x = tau * (a - b);
        let grows = if x.abs() < 1e-3 {
            1.0 - 0.5 * x
        } else {
            (1.0 - (-x).max(-60.0).min(60.0).exp()) / x
        };
        0.25 * tau * b * (-tau * b).exp() * grows
    }
}

/// How much brighter ice is at an angle between Sun and eye than at the 47 degrees
/// of Voyager 2: `phase` in `ring_map.rs`.
pub(crate) fn phase(degrees: f32) -> f32 {
    let a = degrees.max(0.0).min(180.0);
    ((180.0 - a) / 133.0).max(1e-4).powf(3.09) * (1.0 + 0.55 * (-a / 4.0).exp())
}

/// How fine grains throw light, against the same for all ways: as measured in Saturn's G
/// ring from 0.5 to 170 degrees (Hedman and Stark 2015, table 7, three terms of Henyey and
/// Greenstein's rule). That broken ice has such grains is our choice. `cos`: 1 is straight
/// on. Within some 2 degrees of the Sun it is cut, as the Sun itself is no brighter here.
pub(crate) fn grains_phase(cos: f32) -> f32 {
    let one = |g: f32, w: f32| {
        let d = (1.0 + g * g - 2.0 * g * cos).max(1e-6);
        w * (1.0 - g * g) / (d * d.sqrt())
    };
    (one(0.995, 0.643) + one(0.665, 0.176) + one(0.035, 0.181)).min(40.0)
}

/// Light of Saturn's day side at `q`, against that of the Sun: a white ball's in the same
/// phase, half as bright as white. `sun`: towards the Sun.
fn saturn_shine(q: Vec2, sun: Vec3) -> f32 {
    let r2 = q.dot(q).max(1.0);
    let cos = (q.x * sun.x + q.y * sun.y) / r2.sqrt();
    let turn = cos.max(-1.0).min(1.0).acos();
    let lit = (turn.sin() + (PI - turn) * turn.cos()) / PI;
    0.33 * lit.max(0.0) / r2
}

/// It comes flat over the ring, so of the quarter that a thick layer throws back at most
/// two fifths are left.
const SLOPING: f32 = 0.10;
/// Its colour.
const GOLD: Vec3 = vec3(1.0, 0.84, 0.60);

/// What the player's moons leave of the sunlight at `q`, from Saturn. `soft`: over how
/// much the light is taken together, to either side.
fn past_moons(ring: &Ring, q: Vec3, soft: f32) -> f32 {
    let from = q - ring.eye.truncate();
    let sun = ring.sun.truncate();
    let mut left = 1.0f32;
    let count = ring.shape.z as usize;
    let mut k = 0;
    while k < count && k < MOONS {
        let m = ring.moon[k];
        let to = m.truncate() - from;
        let along = to.dot(sun);
        if along > 0.0 {
            // The Sun is no point: the shadow gets softer with the distance.
            let half = ring.sun.w * along + soft + 1e-6;
            let miss = (to - sun * along).length();
            let most = (m.w / half).min(1.0);
            left *= 1.0 - most * most * (1.0 - beside((miss - m.w) / half));
        }
        k += 1;
    }
    left
}

/// The side in the Sun is exposed like film: what is bright gets brighter and what
/// is dark darker (`film` in `ring_map.rs`). The Sun stands low over the ring now, and
/// as it is the bright B ring would look dull beside Saturn.
fn film(c: Vec3) -> Vec3 {
    let y = c.dot(LIGHT).max(0.0);
    c * (FILM.0 * y / (y + FILM.1))
}

fn hash(n: i32, k: i32) -> f32 {
    let mut h = (n as u32)
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add((k as u32).wrapping_mul(0x85EB_CA77));
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFF_FFFF) as f32 / 16_777_215.0
}

/// Grooves finer than what was measured: made up, from 3 km down to 30 m. `off`:
/// how much farther out than the camera, in km; `wide`: of a pixel. Each size goes
/// before it is as fine as a pixel. They are counted from where the camera is,
/// because a 32-bit number is only good to some metres here.
fn grooves(ring: &Ring, off: f32, wide: f32) -> f32 {
    let mut sum = 0.0;
    let mut k = 0;
    while k < GROOVES {
        let g = ring.groove[k];
        let much = step(0.45, 0.15, wide / g.z) * g.w;
        if much > 0.0 {
            let x = g.y + off / g.z;
            let low = x.floor();
            let f = x - low;
            let n = g.x as i32 + low as i32;
            let f = f * f * (3.0 - 2.0 * f);
            let a = hash(n, k as i32);
            let b = hash(n + 1, k as i32);
            sum += (a + (b - a) * f - 0.5) * much;
        }
        k += 1;
    }
    sum
}

/// How much of the ice at `r` is that of the F ring, which is mostly dust and is always
/// painted. What a moon has thrown out lies there too and beyond, and is no dust. `tau`: of
/// all of it. `wide`: of a pixel, outwards.
fn f_ring(ring: &Ring, lumps: &Flat, smp: &Sampler, r: f32, tau: f32, wide: f32) -> f32 {
    if ring.fine.y > 0.0 {
        // As it was measured there is nothing else out there.
        return if r > ring.more.w { 1.0 } else { 0.0 };
    }
    let long = ring.shape.w - ring.reach.x;
    let v = (r - ring.reach.x) / long;
    // No finer than the map of particles is.
    let wide = wide.max(120.0 / ring.z.w);
    let own: Vec4 = lumps.sample_by_gradient(
        *smp,
        vec2(v, 0.5),
        vec2(wide / long, 0.0),
        vec2(0.0, wide / long * ring.shape.y),
    );
    (own.y / tau.max(1e-9)).min(1.0)
}

/// How much of what a dense ring lets through besides ([`Ice::more`]) comes through ice of
/// the thickness `tau`. It was measured where the ring is dense, and goes from piece to
/// piece: thin ice has none. Without this the last few pieces that a moon has thrown out
/// shine as much as a whole ring, up to where there are none at all.
fn dense(tau: f32) -> f32 {
    step(0.1, 0.35, tau)
}

/// Where to look up how ice at `r` looks. What a moon has thrown to where the F ring is is
/// not that one's dust, and beside that ring there is no ice today and so no colour. So from
/// the A ring's edge on it is looked up beyond both, where the table has the look of that
/// edge. At once: on the way there one would come past the dark places.
fn thrown_looks(r: f32) -> f32 {
    if r > 2.27 {
        r.max(2.4)
    } else {
        r
    }
}

/// How wide a pixel at `r` is for the table of how the ice looks. In its small sizes there
/// is no light where the ring had no ice, or today's ring would shimmer from afar. What a
/// moon has thrown out of the ring is looked up in the last size that has it.
fn for_looks(ring: &Ring, r: f32, wide: f32) -> f32 {
    let most = 1_500.0 / ring.z.w;
    wide + (wide.min(most) - wide) * step(2.25, 2.27, r)
}

/// What there is at a place: how thick, how bright and in which colour, and what a
/// dense ring lets through besides.
struct Ice {
    tau: f32,
    own: Vec3,
    more: f32,
}

#[allow(clippy::too_many_arguments)]
fn ice(
    ring: &Ring,
    map: &Flat,
    dye: &Flat,
    fine: &Flat,
    smp: &Sampler,
    q: Vec2,
    r: f32,
    off: f32,
    wide: Vec2,
) -> Ice {
    let long = ring.reach.y - ring.reach.x;
    let u = (r - ring.reach.x) / long;
    let looks = ring.shape.w - ring.reach.x;
    let today = ring.fine.y > 0.0;
    let of = if today { r } else { thrown_looks(r) };
    let v = (of - ring.reach.x) / looks;
    // Every map but one with angles is the same all round.
    let turn = (q.y.atan2(q.x) - ring.y.w) / (2.0 * PI);
    let at = vec2(u, turn - turn.floor());
    let dr = wide.x / long;
    let da = (wide.y / (2.0 * PI * r.max(0.1))).max(dr * ring.shape.x);
    let t: Vec4 = map.sample_by_gradient(*smp, at, vec2(dr, 0.0), vec2(0.0, da));
    let seen = if today {
        wide.x
    } else {
        for_looks(ring, r, wide.x)
    } / looks;
    let c: Vec4 = dye.sample_by_gradient(
        *smp,
        vec2(v, 0.5),
        vec2(seen, 0.0),
        vec2(0.0, seen * ring.shape.y),
    );
    let mut out = Ice {
        tau: t.x.max(0.0),
        own: c.truncate(),
        more: if today { c.w } else { c.w * dense(t.x) },
    };
    let km = ring.z.w;
    let wide_km = wide.x * km;
    // Closer than the map's 12 km: each kilometre by itself.
    let close = ring.fine.y * step(11.0, 5.0, wide_km);
    if close > 0.0 {
        let x = (r - ring.reach.z) * km;
        let row = (x / ring.fine.z).floor();
        if x > 0.0 && row < ring.fine.w {
            let n = ring.fine.z + 2.0;
            let at = vec2((x - row * ring.fine.z + 0.5) / n, (row + 0.5) / ring.fine.w);
            let f: Vec4 = fine.sample_by_lod(*smp, at, 0.0);
            out.tau += (f.x - out.tau) * close;
            out.own *= 1.0 + (f.y - 1.0) * close;
            out.more += (f.z - out.more) * close;
        }
    }
    if ring.more.y > 0.0 && wide_km < 1.4 && out.tau > 0.0 {
        let g = grooves(ring, off, wide_km) * ring.more.y;
        out.tau *= (1.1 * g).exp();
        out.own *= 1.0 + 0.22 * g;
    }
    out
}

/// The share of a line of sight that one of the player's moons stands before, for
/// what is `far` away on it. `d`: along it, `px`: radians of a pixel.
fn behind_a_moon(ring: &Ring, d: Vec3, far: f32, px: f32) -> f32 {
    let mut most = 0.0f32;
    let count = ring.shape.z as usize;
    let mut k = 0;
    while k < count && k < MOONS {
        let m = ring.moon[k];
        let to = m.truncate();
        let along = to.dot(d);
        if along > 0.0 {
            let miss = (to - d * along).length();
            let half = (m.w * m.w - miss * miss).max(0.0).sqrt();
            if along - half < far {
                most = most.max(within((m.w - miss) / (px * along) + 0.5));
            }
        }
        k += 1;
    }
    most
}

/// Counters of the particles' image around a pixel: those of all and of the marked
/// ones, or in the colours of velocities of all and of their colours.
fn counted(image: &[u32], size: (i32, i32), x: i32, y: i32) -> Vec2 {
    if x < 0 || y < 0 || x >= size.0 || y >= size.1 {
        return Vec2::ZERO;
    }
    let at = (y * size.0 + x) as usize;
    let plane = (size.0 * size.1) as usize;
    vec2(image[at] as f32, image[at + plane] as f32)
}

/// Where a line of sight comes to the ring's plane, and what a pixel there is.
struct Met {
    /// The place, from Saturn's middle.
    q: Vec2,
    /// It is in front of the eye, and where ring may be.
    on: bool,
    /// Particles that lie on a pixel if the ring's thickness is 1.
    each: f32,
    /// How wide the pixel is there, outwards.
    wide: f32,
    /// How far away that is, and its direction.
    away: f32,
    d: Vec3,
}

/// `at`: in pixels. `count`: how much of the plane a particle hides.
fn meets(ring: &Ring, at: Vec2, size: Vec2, count: f32) -> Met {
    let (right, up) = (ring.right.truncate(), ring.up.truncate());
    let x = (2.0 * at.x / size.x - 1.0) * ring.right.w;
    let y = (1.0 - 2.0 * at.y / size.y) * ring.up.w;
    let d = up.cross(right) + right * x + up * y;
    let long = d.length();
    let d = d * (1.0 / long);
    let eye = ring.eye.truncate();
    let down = -d.z * if eye.z < 0.0 { -1.0 } else { 1.0 };
    let away = eye.z.abs().max(ring.more.x) / down.max(1e-9);
    let q = vec2(eye.x, eye.y) + vec2(d.x, d.y) * away;
    let r = q.length().max(0.1);
    let mu = down.max(2e-3);
    let px = 2.0 * ring.up.w / size.y;
    let across = px / long * away;
    // Outwards the way of sight is drawn out by how flat it comes in.
    let flat = vec2(d.x, d.y).length().max(1e-6);
    let out_by = (q.x * d.x + q.y * d.y).abs() / (r * flat);
    let in_by = (1.0 - out_by * out_by).max(0.0).sqrt();
    Met {
        q,
        on: down > 1e-6 && r < EDGE,
        each: px * px * away * away / (long * long * long * mu * count),
        wide: (out_by * across / mu)
            .max(in_by * across)
            .max(1e-5)
            .min(1.0),
        away,
        d,
    }
}

/// How thick the ring was measured at `r`, over `wide`: whatever map is painted.
fn measured(ring: &Ring, was: &Flat, smp: &Sampler, r: f32, wide: f32) -> f32 {
    let long = ring.shape.w - ring.reach.x;
    let one = wide / long;
    let at = vec2((r - ring.reach.x) / long, 0.5);
    let t: Vec4 = was.sample_by_gradient(*smp, at, vec2(one, 0.0), vec2(0.0, one * ring.shape.y));
    t.x.max(0.0)
}

/// What share of its thickness is left to the ice at `r`, because it lies in ringlets finer
/// than `wide`. Particles do not tell that: they lie as if it were spread out, no thicker
/// than 3.
fn left_of(ring: &Ring, lumps: &Flat, smp: &Sampler, r: f32, wide: f32) -> f32 {
    let long = ring.shape.w - ring.reach.x;
    let one = wide / long;
    let at = vec2((r - ring.reach.x) / long, 0.5);
    let t: Vec4 = lumps.sample_by_gradient(*smp, at, vec2(one, 0.0), vec2(0.0, one * ring.shape.y));
    t.x.max(0.05)
}

/// How much of the marked ice in 6 by 6 pixels has been splashed, and not only been passed by
/// a moon: the counters have both in one plane. But a splashed particle counts for ten, so
/// where there are such the plane is rougher than chance: its spread over its mean is 0.44
/// for single ones (a particle lights up to four pixels) and ten times that for splashed
/// ones. Among very many none can be told, and there what one of them adds is not seen either.
/// 36 pixels do not tell it exactly: the least and the most that it can be. And how many
/// particles lie there on a pixel, unmarked and marked.
fn splashed(image: &[u32], size: (i32, i32), x: i32, y: i32, unit: f32) -> (f32, f32, Vec2) {
    let (mut sum, mut squares) = (0.0, 0.0);
    let mut plain = 0.0;
    let mut k = 0;
    while k < 36 {
        let c = counted(image, size, x - 2 + k % 6, y - 2 + k / 6) * unit;
        plain += c.x;
        let c = c.y;
        sum += c;
        squares += c * c;
        k += 1;
    }
    if sum <= 0.0 {
        return (0.0, 0.0, vec2(plain / 36.0, 0.0));
    }
    let mean = sum / 36.0;
    let rough = squares / sum - mean - 0.7;
    let few = 1.0 - step(40.0, 120.0, mean);
    // With a share p of the light from splashed ones that is 4 p - 0.3. Among too many it may be
    // anything.
    (
        (step(1.0, 3.4, rough) - 0.15).max(0.0) * few,
        within(rough).max(1.0 - few),
        vec2(plain / 36.0, mean),
    )
}

/// The first of the smaller copies of the counters, half as wide as the picture. How many
/// particles lie on one of its pixels, in the ring; how many would, had nobody touched it;
/// what a moon has splashed, over the ring and beside it; and all that are marked. In the
/// colours of velocities there are the colours in place of the last, and what is over the
/// ring is not told from it.
#[spirv(fragment(entry_point_name = "counts_first_fs"))]
#[allow(clippy::too_many_arguments)]
pub fn counts_first_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] ring: &Ring,
    #[spirv(uniform, descriptor_set = 0, binding = 1)] g: &Grains,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] image: &[u32],
    #[spirv(descriptor_set = 0, binding = 3)] smp: &Sampler,
    #[spirv(descriptor_set = 0, binding = 4)] was: &Flat,
    #[spirv(descriptor_set = 0, binding = 5)] lumps: &Flat,
    out: &mut Vec4,
) {
    let size = (g.image.x as i32, g.image.y as i32);
    let unit = 1.0 / g.image.z;
    let radial = g.how.w > 0.5;
    let (x, y) = (2 * (at.x as i32), 2 * (at.y as i32));
    let two = counted(image, size, x, y) + counted(image, size, x + 1, y);
    let all = two + counted(image, size, x, y + 1) + counted(image, size, x + 1, y + 1);
    let c = all * (0.25 * unit);
    let full = vec2(g.image.x, g.image.y);
    let to = |x: f32, y: f32| {
        meets(
            ring,
            vec2(2.0 * at.x + x, 2.0 * at.y + y),
            full,
            g.image.z * g.how.y,
        )
    };
    let (above, below) = (to(0.0, -0.5), to(0.0, 0.5));
    let there = |m: &Met| {
        if !m.on {
            return 0.0;
        }
        let px = 2.0 * ring.up.w / full.y;
        let open = 1.0 - behind_a_moon(ring, m.d, m.away, px);
        let open = open * (1.0 - behind_saturn(ring, m.d, m.away, px));
        let (r, wide) = (m.q.length(), 2.0 * m.wide);
        let thick = measured(ring, was, smp, r, wide) / left_of(ring, lumps, smp, r, wide);
        thick.min(3.0) * m.each * open
    };
    let due = 0.5 * (there(&above) + there(&below));
    // A particle at the ring's edge lights the pixel beside it too, and is no thrown one.
    let near = above.on || below.on || to(0.0, -2.5).on || to(0.0, 2.5).on;
    let near = near || to(-2.5, 0.0).on || to(2.5, 0.0).on;
    *out = if radial {
        if near {
            vec4(c.x, due.min(6e4), 0.0, c.y)
        } else {
            vec4(0.0, 0.0, c.x, c.y)
        }
    } else if near {
        // Of what it can be the one that is nearest to the measured ring: only what is sure
        // is a hole, or more than there was.
        let (least, most, there) = splashed(image, size, x, y, unit);
        let more = there.x + there.y - due;
        let fits = (more / there.y.max(1e-6)).max(least).min(most);
        // What flies over the ring is none of its ice.
        let lies = c.x + c.y * (1.0 - fits);
        // And some more than chance and the map's own error make, or all dense ice would have a
        // veil.
        let more = more - 0.03 * due - 0.1 * due.max(0.0).sqrt();
        let part = (more / there.y.max(1e-6)).max(least).min(most);
        vec4(lies, due.min(6e4), c.y * part, c.y)
    } else {
        let hit = if c.y > 0.0 {
            splashed(image, size, x, y, unit).1
        } else {
            0.0
        };
        let all = c.x * SHINE + c.y * (hit + SHINE * (1.0 - hit));
        vec4(0.0, 0.0, all, c.y)
    };
}

/// Each of the next ones, from the one before: rounder than squares, so that nothing of
/// their grid can be seen.
#[spirv(fragment(entry_point_name = "counts_next_fs"))]
pub fn counts_next_fs(
    uv: Vec2,
    #[spirv(descriptor_set = 0, binding = 0)] last: &Flat,
    #[spirv(descriptor_set = 0, binding = 1)] smp: &Sampler,
    out: &mut Vec4,
) {
    let size: UVec2 = last.query_size_lod(0);
    let by = vec2(0.75 / size.x as f32, 0.75 / size.y as f32);
    let one = |x: f32, y: f32| -> Vec4 { last.sample_by_lod(*smp, uv + vec2(x, y) * by, 0.0) };
    *out = (one(-1.0, -1.0) + one(1.0, -1.0) + one(-1.0, 1.0) + one(1.0, 1.0)) * 0.25;
}

/// The smaller copies of the counters: over some `2^level` pixels around `at`.
fn copy(copies: &Flat, smp: &Sampler, size: Vec2, at: Vec2, level: f32) -> Vec4 {
    copies.sample_by_lod(*smp, at / size, (level - 1.0).max(0.0))
}

/// The same rounder, for what is alone on the dark.
fn round(copies: &Flat, smp: &Sampler, size: Vec2, at: Vec2, level: f32) -> Vec4 {
    let by = 0.45 * level.exp2();
    let one = |x: f32, y: f32| copy(copies, smp, size, at + vec2(x, y) * by, level);
    (one(-1.0, -0.4) + one(0.4, -1.0) + one(1.0, 0.4) + one(-0.4, 1.0)) * 0.25
}

/// A whole one of the copies, from 0, so softly that nothing of its pixels is seen even where
/// a line is drawn through it: B-splines, from four places.
fn soft(copies: &Flat, smp: &Sampler, uv: Vec2, size: Vec2, level: i32) -> Vec4 {
    let one = (-level as f32).exp2();
    let half = vec2((0.5 * size.x).ceil(), (0.5 * size.y).ceil());
    let of = vec2(
        (half.x * one).floor().max(1.0),
        (half.y * one).floor().max(1.0),
    );
    let at = uv * of - Vec2::splat(0.5);
    let low = vec2(at.x.floor(), at.y.floor());
    let f = at - low;
    // Where the four are, and how much the farther ones weigh.
    let places = |f: f32| {
        let g = 1.0 - f;
        let (w0, w3) = (g * g * g / 6.0, f * f * f / 6.0);
        let w1 = (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0;
        let w2 = 1.0 - w0 - w1 - w3;
        (w1 / (w0 + w1) - 0.5, w3 / (w2 + w3) + 1.5, w2 + w3)
    };
    let (x0, x1, wx) = places(f.x);
    let (y0, y1, wy) = places(f.y);
    let one = |x: f32, y: f32| -> Vec4 {
        copies.sample_by_lod(*smp, (low + vec2(x, y)) / of, level as f32)
    };
    let upper = one(x0, y0) * (1.0 - wx) + one(x1, y0) * wx;
    let lower = one(x0, y1) * (1.0 - wx) + one(x1, y1) * wx;
    upper * (1.0 - wy) + lower * wy
}

/// Light and what is hidden, from particles.
struct Seen {
    light: Vec3,
    hides: f32,
}

/// What `x`, the exponent that one particle adds, has to be raised to so that grain takes
/// no light away: for particles that fall at random the mean of `(1 - x)^n` is the
/// exponential of their mean number times x. `share`: how much of a particle comes
/// together in one place, once it has been spread over some.
fn even_out(x: f32, share: f32) -> f32 {
    let y = (x * share).min(0.8);
    if y < 0.01 {
        x * (1.0 + 0.5 * y)
    } else {
        x * -(1.0 - y).ln() / y
    }
}

/// [`thrown`] for `n` particles, of which each adds `sun` to the exponent on the way in
/// and `eye` on the way out. `share`: as in [`even_out`].
fn thrown_by(n: f32, sun: f32, eye: f32, share: f32, same_side: bool) -> f32 {
    let out = |x: f32| (-n * even_out(x, share)).exp();
    if same_side {
        0.25 * (1.0 - out(sun + eye)) * eye / (sun + eye)
    } else {
        // For nearly the same heights the two would take each other away.
        let sun = if (sun - eye).abs() < 0.02 * eye {
            1.02 * eye
        } else {
            sun
        };
        0.25 * eye / (sun - eye) * (out(eye) - out(sun))
    }
}

/// How far `n` particles are from the `due` that one would expect, against chance.
pub(crate) fn beyond_chance(n: f32, due: f32) -> f32 {
    let (n, due) = (n.max(1e-6), due.max(1e-6));
    (2.0 * (n * (n / due).ln() - (n - due))).max(0.0).sqrt()
}

/// What a pixel shows of the particles. The number of them in it says how much ice lies
/// along the line of sight, and from there on it is as from the map: the same formula,
/// the same colours.
///
/// **A hole in the particles is a hole in the picture.** Where their number is what was
/// measured there, give or take chance, the measurement is drawn: it has every ringlet and no
/// grain. Where it is not, by more than chance, their own number is drawn, from as few pixels
/// around as are enough to be sure. So nothing is taken from beside a lane to fill it.
///
/// **What flies** is where its particles are: some of its light on their own pixels and the
/// rest softly around, always the same shares ([`VEIL`]). Whether a moon hides a particle was
/// asked when it was counted. Over the ring it is told from that by how rough the
/// counters are ([`splashed`]).
/// `base`: the ring as it is painted from today's map, its light and what it hides, which is
/// what is drawn where nothing is torn. Without `today` another map is painted, and it is not
/// used.
/// `e`, `go`, `high` and `down`: as in [`ring_fs`].
#[allow(clippy::too_many_arguments)]
fn grains(
    ring: &Ring,
    look: &Look,
    g: &Grains,
    image: &[u32],
    (copies, clear): (&Flat, &Sampler),
    (was, dye, lumps): (&Flat, &Flat, &Flat),
    smp: &Sampler,
    frag: Vec4,
    d: Vec3,
    long_by: f32,
    (e, go, high, down): (Vec2, Vec2, f32, f32),
    (base, today): (Vec4, bool),
) -> Seen {
    let mut out = Seen {
        light: Vec3::ZERO,
        hides: 0.0,
    };
    let at = vec2(frag.x, frag.y);
    let size = vec2(g.image.x, g.image.y);
    let radial = g.how.w > 0.5;
    let sun = ring.sun.truncate();
    let cos = d.dot(sun);
    let degrees = (-cos).max(-1.0).min(1.0).acos() * (180.0 / PI);
    let back = phase(degrees);
    let on = grains_phase(cos);
    let side = if ring.eye.z < 0.0 { -1.0 } else { 1.0 };
    let same = sun.z * side > 0.0;
    let px = look.size.z * long_by;
    let grain = g.how.z;

    let one = g.image.z * g.how.y;
    let met = meets(ring, at, size, one);
    let raw = counted(
        image,
        (size.x as i32, size.y as i32),
        at.x as i32,
        at.y as i32,
    );
    let raw = raw * (1.0 / g.image.z);
    // How much has been done to the ring at all.
    let moved = within(10.0 * (1.0 - g.more.y));
    // What of the marked ones flies, and what lies in the ring.
    let first = copy(copies, clear, size, at, 1.0);
    let part = if radial || moved <= 0.0 {
        0.0
    } else {
        within(first.z / first.w.max(1e-6))
    };
    let (own, alone) = if radial && met.on {
        (raw.x, 0.0)
    } else if met.on {
        // Of the marked ones on this pixel what is more than chance makes of the ring's flies.
        let ice = (1.0 - part) * first.w;
        let flies = (raw.y - ice - ice.max(0.0).sqrt()).max(0.0) * within(20.0 * part);
        (raw.x + raw.y - flies, flies)
    } else {
        // Beside the ring the same ice is as thin whoever threw it: a moon's pull or its ground.
        // Which is which tells only how rough it is.
        let hit = if radial || raw.y <= 0.0 {
            0.0
        } else {
            let size = (size.x as i32, size.y as i32);
            splashed(image, size, at.x as i32, at.y as i32, 1.0 / g.image.z).1
        };
        let some = if radial {
            raw.x
        } else {
            raw.x * SHINE + raw.y * (hit + SHINE * (1.0 - hit))
        };
        (0.0, some)
    };

    // Particles on this pixel by the measurement, and by what lies there.
    let mut whole = 1.0;
    let mut thick = 0.0;
    if met.on {
        let r = met.q.length();
        whole = left_of(ring, lumps, smp, r, met.wide);
        thick = (measured(ring, was, smp, r, met.wide) / whole).min(3.0);
    }
    let due = thick * met.each;
    let mut n = due;
    let mut torn = 0.0f32;
    // Beside the ring's edge too: a pixel there has some of the painted ring in it.
    if moved > 0.0 {
        // Is there more or less than was measured, around here?
        let mut k = 2;
        let mut last = vec2(0.0, 0.0);
        while k < LEVELS {
            let c = soft(copies, clear, at / size, size, k - 1);
            let many = (2.0 * k as f32).exp2();
            let sure = step(SURE.0, SURE.1, beyond_chance(c.x * many, c.y * many));
            // Up close, one that flies past is easily taken for ice of the ring, and the other
            // way round.
            let clean = if k > 2 {
                1.0
            } else {
                c.y / (c.y + c.z).max(1e-6)
            };
            // From afar it may be a lane beside this place. Then what is nearer is as it was
            // measured, sooner than as torn as that.
            let (one, other) = (
                beyond_chance(last.x, last.y),
                beyond_chance(last.x, last.y * c.x / c.y.max(1e-6)),
            );
            let here = 1.0 - step(1.0, 5.0, other * other - one * one);
            last = vec2(c.x, c.y) * many;
            torn += (1.0 - torn) * sure * clean * here * moved;
            k += 2;
        }
        if torn > 0.0 && met.on {
            // Then what lies here is as many particles as there are, from as many pixels as
            // are needed to see a hole.
            let level = (0.5 * (FEW / due.max(1e-6)).max(1.0).log2()).min(NEAR);
            let c = round(copies, clear, size, at, level);
            let lies = if c.x <= c.y {
                due * c.x / c.y.max(1e-6)
            } else {
                due + (c.x - c.y)
            };
            // Few of them are single grains, many of them are ice. And what has come here from
            // elsewhere is grains too, until it is as thick as the ring.
            let sparse = 1.0 - step(0.15, 0.7, c.x / c.y.max(1e-6));
            let more = 1.0 - (c.y / c.x.max(1e-6)).min(1.0);
            let sparse = sparse.max(more * (1.0 - step(0.15, 0.5, lies / met.each)));
            // Under spray a single pixel does not tell whose the ice is, some together do.
            let clean = c.y / (c.y + c.z).max(1e-6);
            let lies = lies + (own - lies) * (TORN + (1.0 - TORN) * sparse) * clean * grain;
            n += (lies - due) * torn;
        }
        if torn < 0.99 && met.on {
            // Lanes are wound up to threads within some turns, too narrow for all that. They
            // are long: what lies along the ring to either side, against what was measured
            // on the same pixels.
            let r = met.q.length();
            let to = |x: f32, y: f32| meets(ring, at + vec2(x, y), size, one).q.length() - r;
            let along = vec2(-to(0.0, 1.0), to(1.0, 0.0)).normalize();
            let (mut one, mut other) = (first * 0.5, first * 0.5);
            let mut k = 1;
            while k <= THREAD {
                let by = along * (4.0 * k as f32);
                one += copy(copies, clear, size, at + by, 1.0);
                other += copy(copies, clear, size, at - by, 1.0);
                k += 1;
            }
            // Both ways, or it is a lane across the ring that begins beside this place.
            let off = |c: Vec4| {
                let much = beyond_chance(c.x * 4.0, c.y * 4.0);
                if c.x < c.y {
                    -much
                } else {
                    much
                }
            };
            let (a, b) = (off(one), off(other));
            let both = if a * b > 0.0 {
                a.abs().min(b.abs())
            } else {
                0.0
            };
            let sure = step(SURE.0, SURE.1, both * 1.4);
            let c = one + other;
            let sure = sure * c.y / (c.y + c.z).max(1e-6) * (1.0 - torn) * moved;
            n += due * ((c.x / c.y.max(1e-6)).min(3.0) - 1.0) * sure;
            torn += sure;
        }
    }
    if !met.on {
        n = 0.0;
    }
    // The painted ring has been seen along all of the pixel, the particles in its middle.
    // So where ice has gone it is the painted one that gets less light, and only what has come
    // is lit by itself.
    let kept = if !today {
        0.0
    } else if n > 1e-8 {
        within(due / n)
    } else {
        1.0 - torn
    };
    out.light = base.truncate() * kept;
    out.hides = base.w * kept;

    // ---- what lies in the ring's plane
    if n > 1e-8 {
        let q = met.q;
        let r = q.length().max(0.1);
        let away = met.away;
        let mu = d.z.abs().max(2e-3);
        let sun_high = sun.z.abs().max(1e-3);
        // What one particle adds to the thickness along the line of sight, and along the
        // Sun's.
        let eye_by = 1.0 / (met.each * mu);
        let sun_by = eye_by * mu / sun_high;
        let long = ring.shape.w - ring.reach.x;
        let of = thrown_looks(r);
        let u = (of - ring.reach.x) / long;
        let wide = met.wide.max(0.002) / long;
        // Ice that lies in ringlets finer than a pixel hides less than if it were spread out.
        let as_was = (n / due.max(1e-9)).min(due / n);
        let by = 1.0 + (whole - 1.0) * as_was;
        // Pieces of ice lie closer together in some places than in others. What is seen of
        // that is as large as from one particle to the next, softly.
        let gap = (0.5 * (1.0 / n).max(1.0).log2()).min(5.0);
        let c = copy(copies, clear, size, at, gap.max(1.0));
        let clump = due * c.x / (c.y * n).max(1e-6);
        let much = CLUMPS * grain * step(0.0, 1.0, gap) * (1.0 - torn);
        let full = n * by;
        let n = full * (1.0 + (clump.min(2.5) - 1.0) * much);
        let glints = GLINTS * grain;

        let wide = for_looks(ring, of, wide * long) / long;
        let c: Vec4 = dye.sample_by_gradient(
            *smp,
            vec2(u, 0.5),
            vec2(wide, 0.0),
            vec2(0.0, wide * ring.shape.y),
        );
        let own_colour = c.truncate();
        let bright = own_colour.dot(LIGHT);
        let tone = own_colour * (0.85 / bright.max(1e-4)) + Vec3::splat(0.15);
        let ice = own_colour * back + tone * (on * ring.more.z);
        // Light of `n` particles on the line of sight.
        let shines = |n: f32| {
            let mut light = ice * thrown_by(n, sun_by, eye_by, 0.05, same);
            if !same {
                // As it was measured every place has its own.
                let share = dense(n * eye_by * mu);
                let share = share + (1.0 - share) * as_was;
                light += own_colour * (c.w * share * sun_high * back);
            }
            light
        };
        let even = shines(n);
        let mut light = even * (1.0 - glints) + shines(own * by) * glints;
        if kept > 0.0 {
            // Clumps and glints on the painted ring too, and what has gone from it.
            let film = |y: f32| if same { y * y / (y + FILM.1) } else { y };
            let was = film(shines(due * whole).dot(LIGHT)).max(1e-9);
            out.light *= (film(light.dot(LIGHT)) / was).min(3.0);
            let left = (full / (due * whole).max(1e-9)).min(10.0);
            out.hides = kept * (1.0 - (1.0 - base.w).max(1e-6).powf(left));
        }
        if same {
            // Exposed like film, by what is seen here on the whole and not grain by grain.
            let y = even.dot(LIGHT);
            light *= FILM.0 * y / (y + FILM.1);
        }
        let open = (-n * even_out(eye_by, 0.05)).exp();
        let across = px * away;
        let mut day = sunlit(ring, q, across);
        if ring.shape.z > 0.0 {
            day *= past_moons(ring, q.extend(0.0), 0.5 * across / mu.max(0.1));
        }
        let hint = HINT * (1.0 - open) * (1.0 - day) / (r * r);
        // Saturn's day side shines on it too, from the middle of its circle.
        let from = q.dot(vec2(d.x, d.y)) / r;
        let turn = from.max(-1.0).min(1.0).acos() * (180.0 / PI);
        let gold = saturn_shine(q, sun) * (1.0 - open) * SLOPING;
        light = light * day + tone * hint + own_colour * GOLD * (gold * phase(turn));
        let mut seen = 1.0 - behind_a_moon(ring, d, away, px);
        seen *= 1.0 - behind_saturn(ring, d, away, px);
        out.light += light * (seen * (1.0 - kept));
        out.hides += (1.0 - open) * (seen * (1.0 - kept));
    }

    // ---- what flies
    let flying = flies(ring, d, px, (e, go, high, down), met.on);
    let each = SPRAY * one / (px * px * long_by * flying.away * flying.away);
    let mut some = 0.0;
    let mut dense = 0.0;
    if moved > 0.0 {
        let mut k = 0;
        while k < 4 {
            let (level, share) = VEIL[k];
            let c = if k == 1 {
                first
            } else {
                round(copies, clear, size, at, level)
            };
            let lots = if k == 0 { alone } else { c.z };
            let mut share = share;
            if k > 1 {
                let count = lots * (2.0 * level).exp2() / SHINE;
                share *= count / (count + 4.0);
            }
            if k == 2 {
                dense = each * lots;
            }
            some += share * (1.0 - (-2.0 * each * lots).exp());
            k += 1;
        }
    }
    if some > 1e-5 {
        // Thin all round: the way in is as long as the way out.
        let much = 0.125 * some;
        let hides = 0.5 * some;
        // In the thick of it the pieces have swept up the fine grains again.
        let fine = FINE / (1.0 + 3.0 * dense);
        let ice = SPLINTERS * (fine * on + (1.0 - fine) * LUMPS * back);
        // Saturn is round and flat, and the counters only know a ball that fits into it.
        let much = much * (1.0 - behind_saturn(ring, d, flying.away, px));
        let mut light = ice * much;
        // Dense spray does not burn out: like film, it takes less of more light.
        light *= FRESH / (1.0 + FRESH * light.dot(LIGHT) * ring.fine.x);
        let place = flying.place;
        let r = place.length().max(1.0);
        let gold = saturn_shine(vec2(place.x, place.y), sun) * SLOPING;
        light = light * flying.day + SPLINTERS * GOLD * (gold * 0.4 * hides);
        light += SPLINTERS * (HINT * hides * (1.0 - flying.day) / (r * r));
        out.light = out.light * (1.0 - hides) + light;
        out.hides += (1.0 - out.hides) * hides;
    }

    if radial {
        // Blue goes in and amber out, as in the ring's own window.
        let c = copy(copies, clear, size, at, 3.0);
        let many = c.x + c.z;
        let t = if many > 1e-4 {
            within(c.w / (many * 32.0))
        } else {
            0.5
        };
        let inwards = vec3(0.25, 0.5, 1.0);
        let outwards = vec3(1.0, 0.6, 0.2);
        let much = within((t - 0.5).abs() * 2.0);
        let hue = if t < 0.5 { inwards } else { outwards };
        let y = out.light.dot(LIGHT);
        out.light = Vec3::splat(y) * (1.0 - much) + hue * (y * 1.6 * much);
    } else if g.mark.w > 0.0 {
        let c = copy(copies, clear, size, at, 2.0);
        let part = within(c.w / (c.x + c.z).max(1e-6)) * g.mark.w;
        let y = out.light.dot(LIGHT);
        out.light = out.light * (1.0 - part) + g.mark.truncate() * (y * part);
    }
    out.light *= g.more.x;
    out
}

/// Where what flies on a line of sight is taken to be, and how much Sun it has there.
struct Flying {
    place: Vec3,
    away: f32,
    day: f32,
}

/// Nothing tells how far away a thrown particle is. Near a moon it is as far as that, and
/// otherwise in the middle of what the line of sight crosses of a flat cloud around Saturn.
/// `on`: the line of sight comes to the ring, and what is seen flies before it.
fn flies(
    ring: &Ring,
    d: Vec3,
    px: f32,
    (e, go, high, down): (Vec2, Vec2, f32, f32),
    on: bool,
) -> Flying {
    let sun = ring.sun.truncate();
    let eye = ring.eye.truncate();
    let (low, long) = (1.0 / (CLOUD.0 * CLOUD.0), 1.0 / (CLOUD.1 * CLOUD.1));
    let sum = down * down * low + long;
    let mut spread = 1.0 / sum.sqrt();
    let middle = (down * high * low - e.dot(go) * long) / sum;
    let mut far = middle.max(0.5 * spread) * (1.0 + down * down).sqrt();
    let mut fresh = 0.0f32;
    let mut moon = Vec4::ZERO;
    let count = ring.shape.z as usize;
    let mut k = 0;
    while k < count && k < MOONS {
        let m = ring.moon[k];
        let along = m.truncate().dot(d);
        let miss = (m.truncate() - d * along).length();
        let x = (miss / (6.0 * m.w).max(1e-6)).min(8.0);
        let near = (-x * x).exp();
        if along > 0.0 && near > fresh {
            fresh = near;
            moon = m;
        }
        k += 1;
    }
    if fresh > 0.0 {
        far += (moon.truncate().dot(d) - far) * fresh;
        spread += (3.0 * moon.w - spread) * fresh;
    }
    if on {
        far = far.min(high / down.max(1e-6) * (1.0 + down * down).sqrt());
    }
    let place = eye + d * far;
    let across = px * far;
    let turned = d.cross(sun);
    let mut day = sunlit_over(ring, place, across, spread * turned.length());
    if fresh > 0.0 {
        // The part of the line of sight that runs through the moon's shadow. What is behind
        // the moon is not seen.
        let to = moon.truncate();
        let cos = d.dot(sun);
        let sin = turned.length().max(0.05);
        let miss = (to.dot(turned) / sin).abs();
        let half = (moon.w * moon.w - miss * miss).max(0.0).sqrt() / sin;
        let w = (to.dot(d) - to.dot(sun) * cos) / (sin * sin);
        let along = to.dot(d);
        let past = (to - d * along).length();
        let (first, mut last) = ((along - 1.5 * spread).max(0.0), along + 1.5 * spread);
        if past < moon.w {
            last = along - (moon.w * moon.w - past * past).sqrt();
        }
        if on {
            last = last.min(high / down.max(1e-6) * (1.0 + down * down).sqrt());
        }
        let first = first.min(last - 0.5 * spread);
        // The shadow begins at the moon.
        let begins = to.dot(sun) / if cos.abs() < 1e-3 { 1e-3 } else { cos };
        let (mut a, mut b) = ((w - half).max(first), (w + half).min(last));
        if cos > 0.0 {
            b = b.min(begins);
        } else {
            a = a.max(begins);
        }
        day *= 1.0 - within((b - a).max(0.0) / (last - first).max(1e-6)) * fresh;
    }
    Flying {
        place,
        away: far,
        day,
    }
}

/// The share of a pixel in which Saturn stands before what is `far` away.
fn behind_saturn(ring: &Ring, d: Vec3, far: f32, px: f32) -> f32 {
    let eye = ring.eye.truncate();
    let round = |v: Vec3| vec3(v.x, v.y, v.z / ring.x.w);
    let (e, d) = (round(eye), round(d));
    let long = d.length();
    let d = d * (1.0 / long);
    let along = -e.dot(d);
    if along <= 0.0 {
        return 0.0;
    }
    let miss = (e + d * along).length();
    let deep = ((1.0 - miss) * (1.0 + miss)).max(0.0).sqrt();
    if far <= (along - deep) / long {
        return 0.0;
    }
    within((1.0 - miss) / (px * along) + 0.5)
}

#[spirv(fragment(entry_point_name = "saturn_ring_fs"))]
#[allow(clippy::too_many_arguments)]
pub fn ring_fs(
    #[spirv(frag_coord)] frag: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] ring: &Ring,
    #[spirv(uniform, descriptor_set = 0, binding = 1)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 2)] smp: &Sampler,
    #[spirv(descriptor_set = 0, binding = 3)] map: &Flat,
    #[spirv(descriptor_set = 0, binding = 4)] dye: &Flat,
    #[spirv(descriptor_set = 0, binding = 5)] fine: &Flat,
    #[spirv(uniform, descriptor_set = 0, binding = 6)] made: &Grains,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] image: &[u32],
    #[spirv(descriptor_set = 0, binding = 8)] lumps: &Flat,
    #[spirv(descriptor_set = 0, binding = 9)] copies: &Flat,
    #[spirv(descriptor_set = 0, binding = 10)] clear: &Sampler,
    #[spirv(descriptor_set = 0, binding = 11)] was: &Flat,
    out: &mut Vec4,
) {
    let (right, up) = (look.right.truncate(), look.up.truncate());
    let x = (2.0 * frag.x / look.size.x - 1.0) * look.right.w;
    let y = (1.0 - 2.0 * frag.y / look.size.y) * look.up.w;
    let long = up.cross(right) + right * x + up * y;
    let long_by = 1.0 / long.length();
    let d = long * long_by;
    let d = vec3(
        d.dot(ring.x.truncate()),
        d.dot(ring.y.truncate()),
        d.dot(ring.z.truncate()),
    );
    let eye = ring.eye.truncate();
    let sun = ring.sun.truncate();
    let mist = ring.mist;
    let mut light = Vec3::ZERO;
    let mut hides = 0.0;
    // Of that, what no particle stands for.
    let mut kept = Vec4::ZERO;

    // The side the camera is on, and how high over the plane. The ring has a
    // thickness: right in its plane one looks at its rim.
    let side = if eye.z < 0.0 { -1.0 } else { 1.0 };
    let high = eye.z.abs().max(ring.more.x);
    // Along the plane, and how steeply down to it.
    let flat = (d.x * d.x + d.y * d.y).sqrt().max(1e-6);
    let go = vec2(d.x, d.y) * (1.0 / flat);
    let down = -d.z * side / flat;
    // A pixel is this much of that, to either side. `px`: radians of it here.
    let px = look.size.z * long_by;
    let half = 0.5 * px / (flat * flat);

    // Where the way along the plane is over the ring: from `near` to `far`.
    let e = vec2(eye.x, eye.y);
    let b = e.dot(go);
    let aside = e.x * go.y - e.y * go.x;
    let edge = ring.reach.y * 0.999;
    let root = edge * edge - aside * aside;
    let mut share = 0.0;
    let mut lo = 0.0;
    let mut hi = 0.0;
    if flat < 0.1 {
        // Straight down a pixel is as long as wide, and has no direction.
        let s = high / down.abs().max(1e-6);
        if down > 0.0 && (e + go * s).length() < edge {
            (lo, hi, share) = (down, down, 1.0);
        }
    } else if root > 0.0 {
        let root = root.sqrt();
        let (near, far) = ((root * -1.0 - b).max(1e-5), root - b);
        if far > near {
            // One over the distance is even for the eye.
            lo = (down - half).max(high / far);
            hi = (down + half).min(high / near);
            share = (hi - lo) / (2.0 * half);
        }
    }

    if share > 0.0 {
        // Saturn may stand in front: the same as in `globe_fs`.
        let round = |v: Vec3| vec3(v.x, v.y, v.z / ring.x.w);
        let (ball_e, ball_d) = (round(eye), round(d));
        let ball_long = ball_d.length();
        let ball_d = ball_d * (1.0 / ball_long);
        let along = -ball_e.dot(ball_d);
        let miss = (ball_e + ball_d * along).length();
        let deep = ((1.0 - miss) * (1.0 + miss)).max(0.0).sqrt();
        let ball_at = (along - deep) / ball_long;
        let pixel = px * along.abs().max(1e-6);
        let mut cover = within((1.0 - miss) / pixel + 0.5);
        if along <= 0.0 {
            cover = 0.0;
        }

        let cos = d.dot(sun);
        let angle = (-cos).max(-1.0).min(1.0).acos() * (180.0 / PI);
        let back = phase(angle);
        let on = grains_phase(cos) * ring.more.z;
        let sun_high = sun.z.abs().max(1e-3);
        let same = sun.z * side > 0.0;

        // As many places along the stretch as it is longer than wide, but no more
        // than eight.
        let mid = 2.0 * high / (lo + hi);
        let stretch = (hi - lo) * mid * mid / high;
        let wide = px * (mid * mid + high * high).sqrt();
        let places = (stretch / (3.0 * wide)).ceil().max(1.0).min(8.0);
        let count = places as i32;
        let mut k = 0;
        while k < count && k < 8 {
            let w = lo + (hi - lo) * (k as f32 + 0.5) / places;
            let s = high / w.max(1e-7);
            let q = e + go * s;
            let r = q.length();
            // How much farther out than the camera: worked out so that no digits
            // are lost.
            let off = (2.0 * b * s + s * s) / (r + ring.eye.w);
            let across = px * (s * s + high * high).sqrt();
            let ds = ((hi - lo) / places * s * s / high).max(across / places);
            // How long a step along the way is outwards, and round.
            let out_by = q.dot(go) / r.max(1e-6);
            let in_by = (1.0 - out_by * out_by).max(0.0).sqrt();
            let wide = vec2(
                (out_by.abs() * ds).max(in_by * across),
                (in_by * ds).max(out_by.abs() * across),
            );
            let ice = ice(ring, map, dye, fine, smp, q, r, off * ring.z.w, wide);
            if ice.tau > 0.0 {
                let today = ring.fine.y > 0.0;
                let of_f = f_ring(ring, lumps, smp, r, ice.tau, wide.x);
                let mu = w / (1.0 + w * w).sqrt();
                let open = through(ice.tau, mu);
                let much = thrown(ice.tau, sun_high, mu, same);
                let mut seen = 1.0;
                if s * (1.0 + w * w).sqrt() > ball_at {
                    seen = 1.0 - cover;
                }
                let mut day = sunlit(ring, q, wide.x);
                if ring.shape.z > 0.0 {
                    day *= past_moons(ring, q.extend(0.0), 0.5 * wide.x);
                }
                let gold = saturn_shine(q, sun) * (1.0 - open) * SLOPING;
                let from = q.dot(vec2(d.x, d.y)) / r;
                let turn = from.max(-1.0).min(1.0).acos() * (180.0 / PI);
                let gold = gold * phase(turn);
                // A hint of light from Saturn where the Sun does not come, by eye.
                let hint = HINT * (1.0 - open) * (1.0 - day) / (r * r);
                // Light of ice that looks like `own` and lets `more` through besides.
                // `dust`: how much of it there is between the pieces, against that in
                // the ring.
                let shows = |own: Vec3, more: f32, dust: f32| {
                    let mut c = own * (back * much);
                    if same && today {
                        c = film(c);
                    } else if same {
                        // In a map of particles, what is thrown out of the ring is thin
                        // and stays in sight.
                        let y = c.dot(LIGHT).max(0.0);
                        let thin = 1.0 - step(0.01, 0.06, ice.tau);
                        c *= (FILM.0 * y / (y + FILM.1)).max(FAINT * thin);
                    }
                    // Fine dust between the pieces, nearly as warm as they are, by eye.
                    let grey = own.dot(LIGHT).max(1e-4);
                    let tone = own * (0.85 / grey) + Vec3::splat(0.15);
                    c += tone * (on * much * dust);
                    if !same {
                        c += own * (more * sun_high * back);
                    }
                    (c * day + tone * hint + own * GOLD * gold) * seen
                };
                if of_f < 1.0 {
                    light += shows(ice.own, ice.more, 1.0) * (1.0 - of_f);
                }
                if of_f > 0.0 {
                    // The F ring's part: all of it is dust, and it keeps its own look among
                    // what was thrown there.
                    let (own, more) = if today {
                        (ice.own, ice.more)
                    } else {
                        let long = ring.shape.w - ring.reach.x;
                        let seen = for_looks(ring, r, wide.x) / long;
                        let c: Vec4 = dye.sample_by_gradient(
                            *smp,
                            vec2((r - ring.reach.x) / long, 0.5),
                            vec2(seen, 0.0),
                            vec2(0.0, seen * ring.shape.y),
                        );
                        (c.truncate(), c.w)
                    };
                    let one = shows(own, more, 10.0) * of_f;
                    light += one;
                    kept += one.extend((1.0 - open) * seen * of_f);
                }
                hides += (1.0 - open) * seen;
            }
            k += 1;
        }
        let part = share.min(1.0) / places;
        let mut much = part;
        if ring.shape.z > 0.0 {
            let far = (mid * mid + high * high).sqrt();
            much *= 1.0 - behind_a_moon(ring, d, far, px);
        }
        light *= much;
        hides *= much;
        kept *= much;
    }
    let real = made.how.x;
    if real > 0.0 {
        let way = (e, go, high, down);
        let maps = (was, dye, lumps);
        let some = grains(
            ring,
            look,
            made,
            image,
            (copies, clear),
            maps,
            smp,
            frag,
            d,
            long_by,
            way,
            (
                (light - kept.truncate()).extend(hides - kept.w),
                ring.fine.y > 0.0,
            ),
        );
        light += (some.light + kept.truncate() - light) * real;
        hides += (some.hides + kept.w * (1.0 - some.hides) - hides) * real;
    }
    light *= ring.fine.x;
    // Flying through it.
    light = light * (1.0 - mist.w) + mist.truncate();
    hides += (1.0 - hides) * mist.w;
    if hides <= 0.0005 && light.x + light.y + light.z <= 0.0002 {
        spirv_std::arch::kill();
    }
    *out = light.extend(within(hides));
}
