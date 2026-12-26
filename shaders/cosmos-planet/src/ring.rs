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
//! Lengths are in Saturn's radii at the equator, along its axis (z) and two that do
//! not turn with it (x and y).

use crate::{Look, step, within};
use spirv_std::glam::{Vec2, Vec3, Vec4, vec2, vec3, vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::{Image, Sampler};

type Flat = Image!(2D, type = f32, sampled);

const PI: f32 = core::f32::consts::PI;
/// Light of Saturn on the part of the ring in its shadow. A guess.
const HINT: f32 = 0.0005;
/// Sizes of our own grooves, see [`grooves`].
pub const GROOVES: usize = 6;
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
/// From where to where in the plane they take over from the ring.
const OUTSIDE: (f32, f32) = (2.35, 3.3);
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

#[spirv(vertex(entry_point_name = "ring_vs"))]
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
fn thrown(tau: f32, sun: f32, eye: f32, same_side: bool) -> f32 {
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
fn phase(degrees: f32) -> f32 {
    let a = degrees.max(0.0).min(180.0);
    ((180.0 - a) / 133.0).max(1e-4).powf(3.09) * (1.0 + 0.55 * (-a / 4.0).exp())
}

/// Dust throws light on almost straight ahead (Henyey and Greenstein's rule).
fn ahead(cos: f32) -> f32 {
    const G: f32 = 0.88;
    let d = (1.0 + G * G - 2.0 * G * cos).max(1e-3);
    (1.0 - G * G) / (d * d.sqrt())
}

/// The side in the Sun is exposed like film: what is bright gets brighter and what
/// is dark darker (`film` in `ring_map.rs`). The Sun stands low over the ring now, and
/// as it is the bright B ring would look dull beside Saturn.
fn film(c: Vec3) -> Vec3 {
    let y = c.dot(vec3(0.2126, 0.7152, 0.0722)).max(0.0);
    c * (2.7 * y / (y + 0.045))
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
    if r > 2.27 { r.max(2.4) } else { r }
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

/// What a pixel shows of the particles. The number of them in it says how much ice lies
/// along the line of sight, and from there on it is as from the map: the same formula,
/// the same colours. While each covers but a part of the pixel, that number alone will
/// do. Where they are fewer, they are counted along the ring to both sides, the way
/// everything in it is drawn out, and never across it: its edges stay sharp.
/// `e`, `go`, `flat`, `high` and `down`: as in [`ring_fs`].
#[allow(clippy::too_many_arguments)]
fn grains(
    ring: &Ring,
    look: &Look,
    g: &Grains,
    image: &[u32],
    (dye, lumps): (&Flat, &Flat),
    smp: &Sampler,
    frag: Vec4,
    d: Vec3,
    long_by: f32,
    (e, go, flat, high, down): (Vec2, Vec2, f32, f32, f32),
) -> Seen {
    let mut out = Seen {
        light: Vec3::ZERO,
        hides: 0.0,
    };
    let size = (g.image.x as i32, g.image.y as i32);
    let radial = g.how.w > 0.5;
    let whole = |c: Vec2| if radial { c.x } else { c.x + c.y };
    let own = counted(image, size, frag.x as i32, frag.y as i32);

    // Where that is: on the ring's plane as far as the ring goes. Farther out, and where
    // the line of sight does not come to the plane, it is in the middle of what it crosses
    // of the cloud of thrown particles. One goes over into the other, and nowhere does a
    // whole column of the picture get its light from one place. `s` goes along the plane,
    // and the eye is `high` over it.
    let mut s = high / down.max(1e-6);
    let mut flies = 1.0;
    if flat < 0.1 {
        s = high / down.abs().max(1e-6);
        flies = 0.0;
    } else if down > 1e-5 {
        flies = step(OUTSIDE.0, OUTSIDE.1, (e + go * s).length());
    }
    // Half of how long the way through the cloud is.
    let mut spread = 0.0;
    if flies > 0.0 {
        let (low, long) = (1.0 / (CLOUD.0 * CLOUD.0), 1.0 / (CLOUD.1 * CLOUD.1));
        let sum = down * down * low + long;
        spread = 1.0 / sum.sqrt();
        let middle = (down * high * low - e.dot(go) * long) / sum;
        let middle = middle.max(0.5 * spread);
        s = if flies < 1.0 {
            s + (middle - s) * flies
        } else {
            middle
        };
    }
    let q = e + go * s;
    let r = q.length().max(0.1);
    let away = if flies > 0.0 {
        s * (1.0 + down * down).sqrt()
    } else {
        (s * s + high * high).sqrt()
    };
    let px0 = look.size.z;
    let angle = px0 * px0 * long_by * long_by * long_by;

    let sun = ring.sun.truncate();
    // A cloud is not without end along the plane, and so neither is the way through it.
    let slant = |z: f32| {
        let by = CLOUD.0 / CLOUD.1;
        (z * z + by * by * (1.0 - z * z)).sqrt()
    };
    let mu = d.z.abs().max(2e-3);
    let mu = mu + (slant(d.z) - mu) * flies;
    let side = if ring.eye.z < 0.0 { -1.0 } else { 1.0 };
    let same = sun.z * side > 0.0;
    let sun_high = sun.z.abs().max(1e-3);
    let sun_high = sun_high + (slant(sun.z) - sun_high) * flies;
    // What one particle adds to the thickness along the line of sight, and along the
    // Sun's.
    let eye_by = g.image.z * g.how.y / (angle * away * away);
    let sun_by = eye_by * mu / sun_high;
    let one = eye_by + sun_by;

    // Along the ring, half a pixel's step at a time in the thick of it.
    let own_axis = |v: Vec4| {
        let v = v.truncate();
        vec3(
            v.dot(ring.x.truncate()),
            v.dot(ring.y.truncate()),
            v.dot(ring.z.truncate()),
        )
    };
    let (right, up) = (own_axis(look.right), own_axis(look.up));
    let front = up.cross(right);
    let eye = ring.eye.truncate();
    let place = |q: Vec2| {
        let v = vec3(q.x, q.y, 0.0) - eye;
        let far = v.dot(front).max(1e-4);
        vec2(
            (v.dot(right) / (far * look.right.w) + 1.0) * 0.5 * look.size.x,
            (1.0 - v.dot(up) / (far * look.up.w)) * 0.5 * look.size.y,
        )
    };
    let t = vec2(-q.y, q.x) * (1.0 / r);
    let small = 0.004 * r;
    let here = place(q);
    let moves = (place(q + t * small) - here).length() / small;
    // From one place to the next, in pixels: farther where there are fewer.
    let next = 1.0 + 1.5 * step(3.0, 30.0, one);
    let turn = (next / moves.max(1e-3)).min(0.06 * r) / r;
    // What is above the plane is seen elsewhere than on it.
    let off = vec2(frag.x, frag.y) - here;
    let mut sum = own * 7.0;
    let mut weights = 7.0;
    // The same a little more than a pixel farther out and farther in: at an edge the next
    // pixel is itself half empty.
    let radial_by = small / (place(q * (1.0 + 0.004)) - here).length().max(1e-3);
    let beside_by = (1.6 * radial_by / r).min(0.05);
    let (mut outer, mut inner) = (0.0, 0.0);
    let mut j = 1;
    while j < 7 {
        let a = turn * j as f32;
        let (sin, cos) = (a.sin(), a.cos());
        let w = (7 - j) as f32;
        let (p, m) = (q * cos + t * (r * sin), q * cos - t * (r * sin));
        let one = place(p) + off;
        let two = place(m) + off;
        sum += counted(image, size, one.x as i32, one.y as i32) * w;
        sum += counted(image, size, two.x as i32, two.y as i32) * w;
        weights += 2.0 * w;
        if j % 2 == 1 {
            let one = place(p * (1.0 + beside_by)) + off;
            let two = place(m * (1.0 + beside_by)) + off;
            outer += whole(counted(image, size, one.x as i32, one.y as i32));
            outer += whole(counted(image, size, two.x as i32, two.y as i32));
            let one = place(p * (1.0 - beside_by)) + off;
            let two = place(m * (1.0 - beside_by)) + off;
            inner += whole(counted(image, size, one.x as i32, one.y as i32));
            inner += whole(counted(image, size, two.x as i32, two.y as i32));
        }
        j += 1;
    }
    let along = sum * (1.0 / weights);
    // How wide a pixel is there, outwards.
    let long = ring.shape.w - ring.reach.x;
    // What flies in front of the ring or behind it has nothing of that ring's look, and
    // what was thrown to where the F ring is not that one's.
    let of = thrown_looks(r);
    let of = of + (of.max(2.4) - of) * flies;
    let u = (of - ring.reach.x) / long;
    let px = px0 * long_by;
    let across = px * away;
    let out_by = q.dot(go).abs() / r;
    let in_by = (1.0 - out_by * out_by).max(0.0).sqrt();
    let wide = (out_by * across / mu)
        .max(in_by * across)
        .max(0.002)
        .min(1.0)
        / long;
    // Ice that lies in ringlets finer than a pixel hides less than if it were spread out,
    // and particles do not tell. The measurement does, while the ring is as it was.
    let lump: Vec4 = lumps.sample_by_gradient(
        *smp,
        vec2(u, 0.5),
        vec2(wide, 0.0),
        vec2(0.0, wide * ring.shape.y),
    );
    let by = (1.0 + (lump.x - 1.0) * g.more.y) / g.image.z;
    // What flies is not drawn out along the ring: there each is a point by itself.
    let few = step(0.6, 1.2, one) * (1.0 - flies);
    let mean = own + (along - own) * few;
    let share = 0.44 + (0.05 - 0.44) * few;
    let (n, n_along) = (whole(mean) * by, whole(along) * by);
    if n <= 0.0 && n_along <= 0.0 {
        return out;
    }
    // At an edge, with next to nothing on one side, a pixel is partly full and partly
    // empty. Then it shows as much of the light of the full part as there is of that, and
    // not that of ice as thin as if it were spread over all of it.
    let sides = vec2(outer, inner) * (by / 6.0);
    let is_edge = 1.0 - step(0.05, 0.35, sides.x.min(sides.y) / n_along.max(1e-6));
    let full = sides.x.max(sides.y).max(n_along).max(1e-6);
    let full = n_along.max(1e-6) + (full - n_along.max(1e-6)) * is_edge;
    let part = n_along / full;
    let edge_light = |same: bool| {
        let even = thrown_by(n_along, sun_by, eye_by, 0.05, same);
        part * thrown_by(full, sun_by, eye_by, 0.05, same) / even.max(1e-9)
    };
    let edge_cover = {
        let hides = |n: f32| 1.0 - (-n * even_out(eye_by, 0.05)).exp();
        part * hides(full) / hides(n_along).max(1e-9)
    };

    // Colours and brightness go by distance. Where the ring has a gap, the ice in it
    // looks as that beside it does.
    let wide = for_looks(ring, of, wide * long) / long;
    let c: Vec4 = dye.sample_by_gradient(
        *smp,
        vec2(u, 0.5),
        vec2(wide, 0.0),
        vec2(0.0, wide * ring.shape.y),
    );
    let cos = d.dot(sun);
    let degrees = (-cos).max(-1.0).min(1.0).acos() * (180.0 / PI);
    let back = phase(degrees);
    let on = ahead(cos) * ring.more.z;
    let own_colour = c.truncate();
    let bright = own_colour.dot(vec3(0.2126, 0.7152, 0.0722));
    let much = thrown_by(n, sun_by, eye_by, share, same) * edge_light(same);
    let mut light = own_colour * (back * much);
    if same {
        // Exposed like film, by what is seen here on the whole and not grain by grain.
        // But what is thrown out and thin stays in sight.
        let y = bright * back * thrown_by(full, sun_by, eye_by, 0.05, true);
        let thin = 1.0 - step(0.01, 0.06, n_along * eye_by * mu);
        light *= (2.7 * y / (y + 0.045)).max(FAINT * thin);
    }
    let grey = bright.max(1e-4);
    let tone = own_colour * (0.85 / grey) + Vec3::splat(0.15);
    light += tone * (on * much);
    let open = 1.0 - (1.0 - (-n * even_out(eye_by, share)).exp()) * edge_cover;
    if !same && n > 0.0 {
        // As it was measured every place has its own.
        let share = dense(n_along * eye_by * mu);
        let share = share + (1.0 - share) * g.more.y;
        light += own_colour * (c.w * share * sun_high * back);
    }
    let over = (high - down * s) * side * flies;
    let soft = flies * spread * (1.0 + down * down).sqrt() * d.cross(sun).length();
    let day = sunlit_over(ring, q.extend(over), across, soft);
    let hint = HINT * (1.0 - open) * (1.0 - day) / (r * r);
    light = light * day + tone * hint;

    if radial {
        // Blue goes in and amber out, as in the ring's own window.
        let t = mean.y / (mean.x.max(1e-6) * 32.0);
        let inwards = vec3(0.25, 0.5, 1.0);
        let outwards = vec3(1.0, 0.6, 0.2);
        let much = within((t - 0.5).abs() * 2.0);
        let hue = if t < 0.5 { inwards } else { outwards };
        let y = light.dot(vec3(0.2126, 0.7152, 0.0722));
        light = Vec3::splat(y) * (1.0 - much) + hue * (y * 1.6 * much);
    } else if g.mark.w > 0.0 {
        let part = mean.y / (mean.x + mean.y).max(1e-6) * g.mark.w;
        let y = light.dot(vec3(0.2126, 0.7152, 0.0722));
        light = light * (1.0 - part) + g.mark.truncate() * (y * part);
    }
    // Where it was counted along the ring, the grain of this pixel comes on top. That
    // changes no mean.
    let grain = whole(own) / whole(mean).max(1e-6);
    out.light = light * ((1.0 + (grain - 1.0) * g.how.z * few) * g.more.x);
    out.hides = 1.0 - open;

    // Saturn or a moon may stand in front.
    let mut seen = 1.0 - behind_a_moon(ring, d, away, px);
    seen *= 1.0 - behind_saturn(ring, d, away, px);
    out.light *= seen;
    out.hides *= seen;
    out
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

#[spirv(fragment(entry_point_name = "ring_fs"))]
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
        let on = ahead(cos) * ring.more.z;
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
        // `count` was a float: without the second bound it could be anything.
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
                let day = sunlit(ring, q, wide.x);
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
                        let y = c.dot(vec3(0.2126, 0.7152, 0.0722)).max(0.0);
                        let thin = 1.0 - step(0.01, 0.06, ice.tau);
                        c *= (2.7 * y / (y + 0.045)).max(FAINT * thin);
                    }
                    // Fine dust between the pieces, nearly as warm as they are, by eye.
                    let grey = own.dot(vec3(0.2126, 0.7152, 0.0722)).max(1e-4);
                    let tone = own * (0.85 / grey) + Vec3::splat(0.15);
                    c += tone * (on * much * dust);
                    if !same {
                        c += own * (more * sun_high * back);
                    }
                    (c * day + tone * hint) * seen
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
                    let one = shows(own, more, 14.0) * of_f;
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
        let way = (e, go, flat, high, down);
        let maps = (dye, lumps);
        let some = grains(ring, look, made, image, maps, smp, frag, d, long_by, way);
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

/// What the ring leaves of the sunlight at `p` on Saturn. `ring`: from where to where
/// the map reaches, whether there is one, and the angle of its first column. `dx`
/// and `dy`: how far `p` moves from one pixel to the next.
pub fn shadow(
    ring: Vec4,
    map: &Flat,
    smp: &Sampler,
    p: Vec3,
    sun: Vec3,
    dx: Vec3,
    dy: Vec3,
) -> f32 {
    let t = -p.z / sun.z;
    if ring.z < 0.5 || sun.z.abs() < 1e-3 || t <= 0.0 {
        return 1.0;
    }
    let s = vec2(sun.x, sun.y);
    let q = vec2(p.x, p.y) + s * t;
    let r = q.length();
    if r < ring.x || r > ring.y {
        return 1.0;
    }
    let out = q * (1.0 / r);
    let moves = |v: Vec3| (vec2(v.x, v.y) - s * (v.z / sun.z)).dot(out).abs();
    // The Sun is no point: 0.057 degrees there.
    let soft = 0.000_99 * t * (1.0 + (s.dot(out) / sun.z).abs());
    let wide = moves(dx).max(moves(dy)).max(soft);
    let long = ring.y - ring.x;
    let turn = (q.y.atan2(q.x) - ring.w) / (2.0 * PI);
    let at = vec2((r - ring.x) / long, turn - turn.floor());
    let round = vec2(0.0, wide / (2.0 * PI * r));
    let tau: Vec4 = map.sample_by_gradient(*smp, at, vec2(wide / long, 0.0), round);
    through(tau.x.max(0.0), sun.z.abs())
}

/// Light of the ring on Saturn, where the Sun does not shine: from twelve places on
/// the side of it that the Sun lights. `p`: the place on Saturn, `n`: straight up.
pub fn ringshine(p: Vec3, n: Vec3, sun: Vec3, flat: f32) -> f32 {
    if n.z * sun.z <= 0.0 {
        return 0.0;
    }
    let s = vec3(sun.x, sun.y, sun.z / flat).normalize();
    let mut sum = 0.0;
    let mut k = 0;
    while k < 12 {
        let turn = (k as f32 + 0.5) * (PI / 6.0);
        // The middle of the B ring, and of the A ring in every third place.
        let a_ring = k % 3 == 1;
        let r = if a_ring { 2.15 } else { 1.75 };
        let q = vec3(turn.cos() * r, turn.sin() * r, 0.0);
        let to = q - p;
        let far2 = to.length_squared();
        let to = to * (1.0 / far2.sqrt());
        // Saturn's own shadow, with a soft edge so that twelve places are enough.
        let along = -q.dot(s);
        let miss = (q + s * along).length();
        let day = if along > 0.0 {
            step(0.85, 1.25, miss)
        } else {
            1.0
        };
        let area = if a_ring { 0.24 * 2.15 } else { 0.42 * 1.75 } * (PI / 6.0);
        sum += day * n.dot(to).max(0.0) * to.z.abs() * area / far2;
        k += 1;
    }
    // It throws back about half of what comes in at such a low height.
    sum * 0.5 * sun.z.abs().sqrt() / PI
}
