//! Shaders of a star seen up close (docs/FLIGHT.md, section 1), authored in
//! Rust and compiled to SPIR-V with Rust-GPU. The host side is
//! `crates/cosmos-viewer/src/sun.rs`.
//!
//! Everything here is decoration, drawn from formulas: a temperature for every
//! place on the star, and the colour of it. What is real are sizes, times,
//! temperatures and contrasts. It touches no simulation. In order:
//!
//! 1. `noise_fs`: noise into two small volumes, once.
//! 2. `map_fs`: what a hydrogen filter shows, onto six pictures around the
//!    star, a piece anew each frame. Red holds one moment and green the next, so
//!    that a finished map has no seams in time either.
//! 3. `grain_fs`: a square of grains that repeats, also for two moments.
//! 4. `skin_fs`: on slow cards, the temperature in fewer pixels.
//! 5. `body_fs` or `join_fs`: the star with its smooth edge and exact depth.
//! 6. `sky_fs`: jets at the edge, glow and corona.
//! 7. `loop_*` and `cloud_*`: hot loops, and clouds that hang above the surface.
//! 8. `wind_fs`: a Wolf-Rayet star, which has no surface.
//! 9. `less_fs` and `more_fs`: what is very bright spreads a little.
//!
//! `extreme.rs` and `camera.rs` are a grade above all that, off by default.
//!
//! Lengths are in Mm (1,000 km), in the star's own axes, from its middle.

#![no_std]

use spirv_std::glam::{vec2, vec3, vec4, Mat4, Vec2, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::{Image, Sampler};

pub mod above;
pub mod camera;
pub mod extreme;
pub mod fire;
pub mod paint;
pub mod rope;
mod shape;
pub mod spread;
pub mod wind;
use shape::{askew, hash, step};

pub type Flat = Image!(2D, type = f32, sampled);
pub type Cube = Image!(cube, type = f32, sampled);
pub type Volume = Image!(3D, type = f32, sampled);

/// A star as the camera sees it, std140, 288 bytes. Mirrored on the host.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Look {
    /// From the eye, in Mm along the star's axes, to the image.
    pub clip: Mat4,
    /// Camera right and up. w: tangent of half the field of view.
    pub right: Vec4,
    pub up: Vec4,
    /// Where the eye is. w: how far from the star's middle.
    pub eye: Vec4,
    /// Pixels across and down, height of the eye above the surface, and the
    /// width of a pixel at distance 1.
    pub size: Vec4,
    /// Radius, scale of what the filter shows (1: the Sun), width of a unit of
    /// grains, and how much their light varies.
    pub star: Vec4,
    /// Temperature, that of a spot over it, how much of it a change of the
    /// light by the factor e takes, and the share of the filter.
    pub heat: Vec4,
    /// Light of the middle, of the glow and of the loops, and 1 for true
    /// colours.
    pub shown: Vec4,
    /// Minutes, how far between the two moments of the map and of the grains,
    /// and how much of what is behind is lost beside the disc.
    pub when: Vec4,
    /// Where the middle is in the image, the disc's radius there in pixels, and
    /// how many spots there are.
    pub disc: Vec4,
    /// Patches of grains along a face, how wide the square of grains is, width
    /// of a texel of the map, and how strong the corona is.
    pub grid: Vec4,
    /// Colour of the star and of hot gas, brightness 1. w: pixels of the image
    /// in one of the skin, across and down.
    pub tint: Vec4,
    pub hot: Vec4,
    /// A flare: the middle of the spots where it is, and how strong it is now.
    pub flare: Vec4,
    /// Which group of spots that is, minutes since it began, and how far apart
    /// the spots are. w: how far the outlines of spots have changed ("Extreme").
    pub flare_of: Vec4,
}

/// Minutes after which the ground begins anew. The same on the host.
pub const AGE: f32 = 36_000.0;

/// No star has more spots than this. The shaders run without the graphics library's own
/// end for loops, so each has one that does not come from the host.
pub const SPOTS: usize = 512;

/// A spot: where it is and the radius of its dark middle; radius of all of it,
/// which way its field points, the group, and its own number.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Spot {
    pub at: Vec4,
    pub rest: Vec4,
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn within(x: f32) -> f32 {
    x.max(0.0).min(1.0)
}

/// Four kinds of noise at once, about -1 to 1, one feature per unit.
pub fn four(volume: &Volume, wrap: &Sampler, p: Vec3) -> Vec4 {
    volume.sample_by_lod(*wrap, askew(p) * (1.0 / shape::PERIOD as f32), 0.0)
}

pub fn unit_or(v: Vec3, or: Vec3) -> Vec3 {
    let l = v.length();
    if l > 1e-9 {
        v * (1.0 / l)
    } else {
        or
    }
}

// ------------------------------------------------------------------ the line of sight

/// How a line of sight passes the star.
pub struct Sight {
    pub dir: Vec3,
    /// Along it to the point closest to the middle, and that point.
    pub along: f32,
    pub near: Vec3,
    /// How far that is from the middle.
    pub miss: f32,
    /// Width of a pixel at distance 1, here.
    pub pixel: f32,
}

pub fn sight(look: &Look, at: Vec4) -> Sight {
    let (right, up) = (look.right.truncate(), look.up.truncate());
    let x = (2.0 * at.x / look.size.x - 1.0) * look.right.w;
    let y = (1.0 - 2.0 * at.y / look.size.y) * look.up.w;
    let v = up.cross(right) + right * x + up * y;
    let l = v.length();
    let dir = v * (1.0 / l);
    let eye = look.eye.truncate();
    let along = -eye.dot(dir);
    let near = eye + dir * along;
    Sight {
        dir,
        along,
        near,
        miss: near.length(),
        pixel: look.size.w / l,
    }
}

/// Where it meets the surface, with the size of a pixel there.
pub struct Hit {
    pub p: Vec3,
    pub n: Vec3,
    pub mu: f32,
    /// Distance from the eye.
    pub away: f32,
    pub px: f32,
    /// How far the surface moves from one pixel to the next, across and down.
    pub dx: Vec3,
    pub dy: Vec3,
}

/// Just outside the edge, this is the edge.
pub fn hit(look: &Look, s: &Sight) -> Hit {
    let r = look.star.x;
    let deep = ((r - s.miss) * (r + s.miss)).max(0.0).sqrt();
    let away = s.along - deep;
    let n = (s.near - s.dir * deep).normalize();
    let mu = (-n.dot(s.dir)).max(0.0);
    let px = s.pixel * away;
    let slide = |side: Vec3| {
        let side = (side - s.dir * side.dot(s.dir)) * px;
        side + s.dir * (side.dot(n) / mu.max(0.06))
    };
    Hit {
        p: n * r,
        n,
        mu,
        away,
        px,
        dx: slide(look.right.truncate()),
        dy: slide(-look.up.truncate()),
    }
}

// ------------------------------------------------------------------ the surface

/// The largest part of a direction: its number and its value.
fn major(n: Vec3) -> (i32, f32) {
    let a = n.abs();
    if a.x >= a.y && a.x >= a.z {
        (0, n.x)
    } else if a.y >= a.z {
        (1, n.y)
    } else {
        (2, n.z)
    }
}

/// A direction laid out so that every texel of a cube map covers the same
/// angle. `most` is the value of its largest part.
fn even(n: Vec3, most: f32) -> Vec3 {
    let q = n * (1.0 / most.abs());
    let to = 4.0 / core::f32::consts::PI;
    vec3(q.x.atan(), q.y.atan(), q.z.atan()) * to
}

/// What the filter shows, from the map.
fn filtered(look: &Look, h: &Hit, map: &Cube, smp: &Sampler) -> f32 {
    let (_, most) = major(h.n);
    let r = 1.0 / look.star.x;
    let at = even(h.n, most);
    let dx = even(h.n + h.dx * r, most) - at;
    let dy = even(h.n + h.dy * r, most) - at;
    let c: Vec4 = map.sample_by_gradient(*smp, at, dx, dy);
    mix(c.x, c.y, look.when.y) * paint::RANGE + paint::LEAST
}

/// Grains, about -1 to 1. The square of grains that repeats is laid on the star
/// in patches, each turned and moved its own way. They meet along ragged lines
/// a few grains wide, where one gives way to the next. The corners of the
/// patches are those of a net that has no seams between the faces of the cube.
fn grains(look: &Look, h: &Hit, bend: Vec3, grain: &Flat, wrap: &Sampler) -> f32 {
    let half = 0.5 * look.grid.x;
    let (axis, most) = major(h.n);
    let g = even(h.n, most) * half + bend * 0.12;
    let low = g.floor();
    let t = g - low;
    let face = if most < 0.0 { -half } else { half };
    let mut sum = 0.0;
    let mut weight = 1e-4;
    let mut k = 0;
    while k < 4 {
        let (i, j) = ((k & 1) as f32, (k >> 1) as f32);
        k += 1;
        let share = |on: f32, t: f32| {
            let s = step(0.42, 0.58, t);
            1.0 - on + (2.0 * on - 1.0) * s
        };
        let (corner, w) = if axis == 0 {
            (
                vec3(face, low.y + i, low.z + j),
                share(i, t.y) * share(j, t.z),
            )
        } else if axis == 1 {
            (
                vec3(low.x + i, face, low.z + j),
                share(i, t.x) * share(j, t.z),
            )
        } else {
            (
                vec3(low.x + i, low.y + j, face),
                share(i, t.x) * share(j, t.y),
            )
        };
        if w < 0.004 {
            continue;
        }
        let id = corner + Vec3::splat(half + 0.5);
        let (a, b, c) = (id.x as i32, id.y as i32, id.z as i32);
        let q = corner * (core::f32::consts::PI / 4.0 / half);
        let mid = vec3(q.x.tan(), q.y.tan(), q.z.tan()).normalize();
        let any = if mid.z.abs() < 0.7 { Vec3::Z } else { Vec3::X };
        let e = mid.cross(any).normalize();
        let f = mid.cross(e);
        let turn = core::f32::consts::TAU * hash(a, b, c);
        let (sn, cs) = (turn.sin(), turn.cos());
        let (e, f) = (e * cs + f * sn, f * cs - e * sn);
        let d = h.p - mid * look.star.x;
        let to = 1.0 / look.grid.y;
        let uv = vec2(d.dot(e), d.dot(f)) * to + vec2(hash(a + 101, b, c), hash(a, b + 101, c));
        // Softer where one looks along the ground.
        let to = to * (1.0 + 1.6 * (1.0 - h.mu) * (1.0 - h.mu));
        let dx = vec2(h.dx.dot(e), h.dx.dot(f)) * to;
        let dy = vec2(h.dy.dot(e), h.dy.dot(f)) * to;
        let c: Vec4 = grain.sample_by_gradient(*wrap, uv, dx, dy);
        sum += w * (mix(c.x, c.y, look.when.z) * paint::GRAIN_RANGE + paint::GRAIN_LEAST);
        weight += w * w;
    }
    sum / weight.sqrt()
}

/// Two fixed sizes to draw detail in that should be `want` wide but no finer
/// than `least`: the finer one, and the share of the one twice as wide. A size
/// that followed the pixel smoothly would make the pattern swim when the camera
/// moves.
fn sizes(want: f32, least: f32) -> (f32, f32) {
    let k = (1.4 * want / least).max(1.0).log2();
    (least * k.floor().exp2(), step(0.0, 1.0, k - k.floor()))
}

/// What spots do to a place: how much of it is in a dark middle or in a fringe,
/// and the threads of the fringe.
pub struct Dark {
    middle: f32,
    fringe: f32,
    threads: f32,
}

fn darkened(
    look: &Look,
    h: &Hit,
    wide: f32,
    spots: &[Spot],
    volume: &Volume,
    wrap: &Sampler,
) -> Dark {
    let scale = look.star.y;
    let t = look.when.x;
    let mut dark = Dark {
        middle: 0.0,
        fringe: 0.0,
        threads: 0.0,
    };
    let n = look.disc.w as usize;
    let mut i = 0;
    while i < n && i < SPOTS {
        let s = spots[i];
        i += 1;
        let (umbra, whole) = (s.at.w, s.rest.x);
        let d = h.p - s.at.truncate();
        let r = d.dot(d);
        if r > 2.56 * whole * whole {
            continue;
        }
        let r = r.sqrt();
        let dir = d * (1.0 / r.max(1e-6));
        // An uneven outline, by the way out and by the place, at four sizes that
        // do not fit each other, and threads that point outward and bend a
        // little.
        let seed = Vec3::splat(5.7 * s.rest.w + look.flare_of.w);
        let own = four(volume, wrap, h.p * (0.83 / umbra) + seed);
        let a = four(volume, wrap, dir * 0.9 + seed);
        let b = four(volume, wrap, dir * 2.3 + seed + d * (0.6 / umbra));
        let c = four(volume, wrap, h.p * (2.7 / umbra) + seed);
        // What is finer than a pixel would flicker.
        let sharp = 1.0 - step(0.25, 0.9, wide / umbra);
        let rag = 1.0 + 0.20 * a.x + 0.13 * b.y + sharp * (0.13 * own.x + 0.09 * c.y);
        let r = r * rag;
        let out = r / whole;
        let bent = dir + dir.cross(h.n) * (0.30 * out + 0.10 * own.y);
        let hair = |w: f32| {
            let many = whole / w;
            let a = four(
                volume,
                wrap,
                bent * many + h.n * (2.6 * out - paint::sweep(t, 1.0, 0.10)),
            );
            let b = four(
                volume,
                wrap,
                bent * (0.43 * many) + h.n * (1.7 * out - paint::sweep(t, 2.3, 0.05)),
            );
            0.65 * a.x + 0.55 * b.z
        };
        let (w, more) = sizes(wide, 0.42 * scale);
        let mut thread = hair(w) * (1.0 - more);
        if more > 0.0 {
            thread += hair(2.0 * w) * more;
        }
        thread /= (more * more + (1.0 - more) * (1.0 - more)).sqrt();
        // Not all of them are equally long.
        let long = four(
            volume,
            wrap,
            bent * (0.7 * whole / scale) + Vec3::splat(7.0),
        )
        .w;
        let edge = out + 0.075 * thread + 0.06 * long * sharp;
        let blur = 0.6 * wide / whole;
        let inside = 1.0 - step(0.88 - blur, 1.03 + blur, edge);
        if whole > 1.8 * umbra && inside > dark.fringe {
            dark.fringe = inside;
            // Brighter heads towards the middle.
            dark.threads = thread + 0.25 * (1.0 - out);
        }
        let soft = 0.05 * umbra + 0.8 * wide;
        let rim = r + umbra * sharp * (0.12 * thread + 0.10 * c.z + 0.05 * long);
        let mut u = 1.0 - step(umbra - soft, umbra + soft, rim);
        // Small bright points in the dark middle, and a faint unevenness.
        let fine = 1.0 - step(0.15, 0.45, wide / scale);
        let mut points = 0.0;
        if u * fine > 0.0 {
            let q = h.p * (1.0 / (0.55 * scale));
            let a = four(volume, wrap, q + h.n * paint::sweep(t, 0.55, 0.06));
            let b = four(volume, wrap, q * 1.7 - h.n * paint::sweep(t, 0.32, 0.05));
            points = step(0.35, 0.75, a.x * 0.7 + 0.5 * b.y) * fine;
        }
        let uneven = four(volume, wrap, h.p * (2.0 / umbra)).z;
        u *= 1.0 - (0.30 * points + 0.08 * uneven) * step(0.0, 0.6, r / umbra);
        dark.middle = dark.middle.max(u);
    }
    dark
}

/// A flare on the ground, as a power of e: two bright ribbons, one on each side
/// of the line where the field turns over. They move apart as it goes on.
fn ribbons(look: &Look, h: &Hit, spots: &[Spot], volume: &Volume, wrap: &Sampler) -> f32 {
    let (strong, far) = (look.flare.w, look.flare_of.z);
    let d = h.p - look.flare.truncate();
    let d2 = d.dot(d) / (far * far);
    if strong <= 0.0 || d2 > 4.0 {
        return 0.0;
    }
    let n = look.disc.w as usize;
    let mut field = 0.0;
    let mut most = 1e-6f32;
    let mut i = 0;
    while i < n && i < SPOTS {
        let s = spots[i];
        i += 1;
        if s.rest.z != look.flare_of.x {
            continue;
        }
        let u2 = s.at.w * s.at.w;
        let d = h.p - s.at.truncate();
        field += s.rest.y * u2 / (d.dot(d) + 1.7 * u2).sqrt();
        most = most.max(u2);
    }
    let field = (field * far / most).abs();
    let grit = four(
        volume,
        wrap,
        h.p * (1.0 / (4.0 * look.star.y)) + h.n * paint::sweep(look.when.x, 4.0, 0.5),
    );
    let out = 0.12 + 0.42 * look.flare_of.y.max(0.0).powf(0.6);
    // No thinner than a pixel, or it would flicker from afar, and as much light as before.
    let px = 4.8 * h.px / far;
    let wide = (0.24 * 0.24 + px * px).sqrt();
    let x = (field - out) / wide;
    let grit = grit * (1.0 - step(1.0, 4.0, h.px / look.star.y));
    let near = (-1.6 * d2).exp();
    let ribbon = (-x * x).exp() * (0.24 / wide) * (0.75 + 0.5 * grit.x).max(0.0);
    strong * near * (6.0 * ribbon + 0.8 + 0.4 * grit.y)
}

/// The temperature that the surface shines with, over that of the star.
#[allow(clippy::too_many_arguments)]
fn surface(
    look: &Look,
    h: &Hit,
    spots: &[Spot],
    volume: &Volume,
    map: &Cube,
    grain: &Flat,
    wrap: &Sampler,
    smp: &Sampler,
) -> f32 {
    // Deeper and hotter layers show in the middle (Eddington's grey atmosphere).
    let mut heat = (0.75 * (h.mu + 2.0 / 3.0)).powf(0.25);
    // Foreshortened, so that a pixel covers more towards the edge.
    let wide = h.px / h.mu.max(0.12).sqrt();
    let dark = darkened(look, h, wide, spots, volume, wrap);
    let quiet = 1.0 - dark.fringe.max(dark.middle);
    let gain = heat * look.heat.z;
    if h.px < 3.0 * look.star.z && quiet > 0.0 {
        let bend = four(volume, wrap, h.p * (0.30 / look.star.z)).truncate();
        // Lanes lie deeper than the grains: at a slant they hide.
        let g = grains(look, h, bend, grain, wrap) * (0.55 + 0.45 * h.mu);
        heat *= 1.0 + gain * look.star.w * 1.35 * g * quiet;
    }
    // The fringe is as much cooler as the middle, in part: 5,300 K on the Sun.
    let mid = mix(1.0, look.heat.y, 0.27);
    let fringe = mid * (1.0 + 0.10 * dark.threads) * (0.85 + 0.15 * h.mu);
    heat = mix(heat, fringe, dark.fringe);
    heat = mix(heat, look.heat.y * (0.93 + 0.07 * h.mu), dark.middle);
    // Close by the filter gives way to the plain picture.
    let f = look.heat.w * mix(0.16, 1.0, step(0.06, 0.42, wide / look.star.y));
    if f > 0.0 {
        let lift = filtered(look, h, map, smp);
        let lift = lift * (1.0 - 0.8 * dark.middle) * (1.0 - 0.55 * dark.fringe);
        // Ground near spots stands out more towards the edge.
        let mut lift = lift * (0.85 + 0.35 * (1.0 - h.mu));
        let sun = as_the_sun(look);
        if sun > 0.0 {
            // Its map holds the light itself (`paint::ground_fs`), and [`from_afar`] makes that
            // of it again.
            let l = mix(
                fire::GROUND + filtered(look, h, map, smp),
                -0.95,
                dark.fringe,
            );
            lift = mix(lift, mix(l, -2.7, dark.middle) * (1.0 / 1.17), sun);
        }
        let lift = (f * lift).max(-1.9).min(2.8);
        let lift = lift + look.heat.w * ribbons(look, h, spots, volume, wrap);
        heat *= 1.0 + 0.72 * gain * lift;
    }
    heat
}

/// The least and the most that the table of colours holds, over the star's own
/// temperature.
pub const COLDEST: f32 = 0.30;
pub const HOTTEST: f32 = 2.40;

/// The light of a temperature, 1 in the middle of the disc.
pub fn light(look: &Look, heat: f32, colours: &Flat, smp: &Sampler) -> Vec3 {
    let x = (heat / COLDEST).max(1.0).ln() / (HOTTEST / COLDEST).ln();
    let c: Vec4 = colours.sample_by_lod(*smp, vec2(x.min(1.0), 0.25 + 0.5 * look.shown.w), 0.0);
    c.truncate()
}

/// How much the filter's picture is that of the Sun: other stars keep their own colours, and
/// the host makes sure that none of them is as hot to half a kelvin.
pub fn as_the_sun(look: &Look) -> f32 {
    if (look.heat.x - 5772.0).abs() < 0.5 {
        look.heat.w
    } else {
        0.0
    }
}

/// The light of a place on the disc from afar. That of the Sun through the filter is the
/// same ember and gold as close by (`fire.rs`), so nothing changes its colour on the way.
fn from_afar(look: &Look, heat: f32, mu: f32, colours: &Flat, smp: &Sampler) -> Vec3 {
    let sun = as_the_sun(look);
    let own = light(look, heat, colours, smp);
    if sun <= 0.0 {
        return own;
    }
    // What the filter adds to the heat of a quiet place, as a power of e again.
    let quiet = (0.75 * (mu + 2.0 / 3.0)).powf(0.25);
    let lift = (heat / quiet - 1.0) / (0.72 * look.heat.z);
    let edge = 1.0 / (mu + 0.22);
    let much = (1.17 * lift + 0.01).max(-3.0).min(3.2).exp() * (0.90 + 0.10 * edge) + 0.045 * edge;
    let c = fire::gild(fire::ember(much), 1.0) * AFAR;
    own.lerp(c, sun)
}

/// Light of the far Sun over that of the near one, whose camera takes more in.
const AFAR: f32 = 0.80;

/// Colour of the glow around a star.
pub fn glows(look: &Look) -> Vec3 {
    look.tint
        .truncate()
        .lerp(vec3(2.3, 0.62, 0.09), 0.85 * as_the_sun(look))
}

/// How much of a pixel the star covers, and with how much light: a star much
/// smaller than a pixel spreads its light over one.
fn cover(look: &Look, s: &Sight) -> Vec2 {
    if s.along <= 0.0 {
        return Vec2::ZERO;
    }
    let px = s.pixel * s.along;
    let r = look.star.x;
    let least = 0.75 * px;
    if r < least {
        let c = within((least - s.miss) / px + 0.5);
        return vec2(c, (r / least) * (r / least));
    }
    vec2(within((r - s.miss) / px + 0.5), 1.0)
}

#[spirv(vertex)]
pub fn full_vs(#[spirv(vertex_index)] vertex_index: u32, #[spirv(position)] out_pos: &mut Vec4) {
    let x = if vertex_index == 1 { 3.0 } else { -1.0 };
    let y = if vertex_index == 2 { 3.0 } else { -1.0 };
    *out_pos = vec4(x, y, 0.0, 1.0);
}

/// All of the picture, as far away as the star's middle: what is around a star
/// lies before what is behind it.
#[spirv(vertex)]
pub fn around_vs(
    #[spirv(vertex_index)] vertex_index: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(position)] out_pos: &mut Vec4,
) {
    let x = if vertex_index == 1 { 3.0 } else { -1.0 };
    let y = if vertex_index == 2 { 3.0 } else { -1.0 };
    let ahead = look.up.truncate().cross(look.right.truncate());
    *out_pos = vec4(x, y, depth_of(look, ahead * look.eye.w), 1.0);
}

fn depth_of(look: &Look, from_eye: Vec3) -> f32 {
    let c = look.clip * from_eye.extend(1.0);
    within(c.z / c.w)
}

#[spirv(fragment(depth_replacing))]
#[allow(clippy::too_many_arguments)]
pub fn body_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] spots: &[Spot],
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 3)] map: &Cube,
    #[spirv(descriptor_set = 0, binding = 4)] grain: &Flat,
    #[spirv(descriptor_set = 0, binding = 5)] colours: &Flat,
    #[spirv(descriptor_set = 0, binding = 6)] wrap: &Sampler,
    #[spirv(descriptor_set = 0, binding = 7)] smp: &Sampler,
    #[spirv(frag_depth)] depth: &mut f32,
    out: &mut Vec4,
) {
    let s = sight(look, at);
    let c = cover(look, &s);
    if c.x <= 0.0 {
        spirv_std::arch::kill();
    }
    let h = hit(look, &s);
    let heat = surface(look, &h, spots, volume, map, grain, wrap, smp);
    let c = c.x * c.y;
    let rgb = from_afar(look, heat, h.mu, colours, smp) + glows(look) * (0.5 * glow_at_edge(look));
    *out = (rgb * (look.shown.x * c)).extend(c);
    *depth = depth_of(look, s.dir * h.away);
}

/// The temperature alone, for fewer pixels than the image has. It goes on past
/// the edge, so that nothing dark mixes in there when it is enlarged.
#[spirv(fragment)]
#[allow(clippy::too_many_arguments)]
pub fn skin_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] spots: &[Spot],
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 3)] map: &Cube,
    #[spirv(descriptor_set = 0, binding = 4)] grain: &Flat,
    #[spirv(descriptor_set = 0, binding = 6)] wrap: &Sampler,
    #[spirv(descriptor_set = 0, binding = 7)] smp: &Sampler,
    out: &mut Vec4,
) {
    let at = vec4(at.x * look.tint.w, at.y * look.hot.w, 0.0, 1.0);
    let mut s = sight(look, at);
    s.pixel *= look.tint.w;
    let px = s.pixel * s.along;
    if s.along <= 0.0 || s.miss > look.star.x + 3.0 * px {
        *out = Vec4::splat(0.8);
        return;
    }
    let h = hit(look, &s);
    *out = Vec4::splat(surface(look, &h, spots, volume, map, grain, wrap, smp));
}

#[spirv(fragment(depth_replacing))]
pub fn join_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 5)] colours: &Flat,
    #[spirv(descriptor_set = 0, binding = 7)] smp: &Sampler,
    #[spirv(descriptor_set = 1, binding = 0)] skin: &Flat,
    #[spirv(frag_depth)] depth: &mut f32,
    out: &mut Vec4,
) {
    let s = sight(look, at);
    let c = cover(look, &s);
    if c.x <= 0.0 {
        spirv_std::arch::kill();
    }
    let r = look.star.x;
    let deep = ((r - s.miss) * (r + s.miss)).max(0.0).sqrt();
    let uv = vec2(at.x / look.size.x, at.y / look.size.y);
    let heat: Vec4 = skin.sample_by_lod(*smp, uv, 0.0);
    let c = c.x * c.y;
    let rgb =
        from_afar(look, heat.x, deep / r, colours, smp) + glows(look) * (0.5 * glow_at_edge(look));
    *out = (rgb * (look.shown.x * c)).extend(c);
    *depth = depth_of(look, s.dir * (s.along - deep));
}

// ------------------------------------------------------------------ around it

/// How bright the glow is where the star ends. It keeps its size on screen, so
/// that a dot has one, and a star that fills the screen hardly any.
fn glow_at_edge(look: &Look) -> f32 {
    let disc = look.disc.z;
    let area = disc * disc / (disc * disc + 1.0);
    let more = mix(3.0, 0.16, step(1.0, 60.0, disc));
    let close = mix(1.0, 0.42, step(0.5 * look.size.y, 3.0 * look.size.y, disc));
    look.shown.y * area * more * close
}

/// The hair at the edge: jets up to some 9 Mm high. `high`: how far above it a
/// line of sight passes. They stand in rows, one behind the other, and further
/// away from the edge the line of sight is higher above the ground.
fn jets(look: &Look, s: &Sight, high: f32, volume: &Volume, wrap: &Sampler) -> f32 {
    let (r, scale) = (look.star.x, look.star.y);
    let t = look.when.x;
    // Where the edge is below this pixel, so that a jet stands upright.
    let away = look.eye.w;
    let e = look.eye.truncate() * (1.0 / away);
    let aside = unit_or(s.dir - e * s.dir.dot(e), look.up.truncate());
    let low = r / away;
    let side = (1.0 - low * low).max(0.0).sqrt();
    let foot = e * low + aside * side;
    // Away from the eye, along the ground, and along the edge.
    let on = aside * low - e * side;
    let across = aside.cross(e);
    let px = s.pixel * s.along;
    let (w, more) = sizes(1.6 * px, 0.75 * scale);
    let mut sum = 0.0;
    let mut k = -2;
    while k <= 2 {
        let far = k as f32 * 34.0 * scale;
        let up = high + 0.5 * far * far / r;
        let own = k as f32 * 5.3;
        k += 1;
        if up > 13.0 * scale {
            continue;
        }
        let g = foot * r + on * far;
        let slow = four(volume, wrap, g * (1.0 / (12.0 * scale)) + Vec3::splat(own));
        // They lean, and they come and go.
        let g = g + across * (up * 0.42 * slow.y) + on * (scale * paint::sweep(t, 1.0, 0.10));
        let hair = |w: f32| {
            four(volume, wrap, g * (1.0 / w)).x
                + 0.7 * four(volume, wrap, g * (0.41 / w) + Vec3::splat(9.0)).z
        };
        let mut h = hair(w) * (1.0 - more);
        if more > 0.0 {
            h += hair(2.0 * w) * more;
        }
        h /= (more * more + (1.0 - more) * (1.0 - more)).sqrt();
        let tall = (scale * (4.0 + 2.2 * slow.x + 3.6 * h)).max(0.5 * scale);
        let x = up / (tall + px);
        let one = (1.0 - x).max(0.0).powf(1.3) * (0.70 + 0.55 * h).max(0.0);
        sum += one * if far == 0.0 { 0.40 } else { 0.24 };
    }
    // Down to nothing where the jets are left out.
    sum + 0.10 * ((-high / (4.0 * scale)).exp() - 0.0302).max(0.0)
}

#[spirv(fragment)]
pub fn sky_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 6)] wrap: &Sampler,
    out: &mut Vec4,
) {
    let s = sight(look, at);
    let r = look.star.x;
    let c = cover(look, &s).x;
    let disc = look.disc.z;
    let high = s.miss - r;
    let mut sum = 0.0;
    if s.along > 0.0 && c >= 1.0 {
        // The star itself comes over it, and has its part of the glow.
        spirv_std::arch::kill();
    }
    let edge = s.along > 0.0 && high < 14.0 * look.star.y;
    if edge && look.heat.w > 0.0 && disc > 20.0 {
        let fade = step(20.0, 60.0, disc) * look.heat.w;
        sum += fade * jets(look, &s, high.max(0.0), volume, wrap);
    }
    // A glow as in an eye or a lens, that does not shrink with the disc. Around
    // a large disc it is also meant for the corona: rays, a million times
    // brighter than the real ones.
    let off = (vec2(at.x, at.y) - vec2(look.disc.x, look.disc.y)).length();
    let mut out_at = (off - disc).max(0.0);
    if s.along <= 0.0 {
        // The middle has no place in the image when it is behind the camera.
        out_at = 1e5;
    } else if disc > 1.5 * look.size.y {
        out_at = (high / (s.pixel * s.along)).max(0.0);
    }
    let size = 1.6 + 0.045 * disc.min(3.0 * look.size.y);
    let tail = (1.0 + out_at / size).powf(-2.1);
    let mut ray = 1.0;
    if look.grid.w > 0.0 && out_at > 0.0 && s.along > 0.0 {
        let u = s.near * (1.0 / s.miss);
        let q = u * 5.0 + Vec3::splat(0.8 * (s.miss / r).ln());
        let a = four(volume, wrap, q + u * (0.004 * look.when.x));
        let b = four(volume, wrap, q * 2.1 + Vec3::splat(4.0));
        let c = four(volume, wrap, q * 4.3 + Vec3::splat(8.0));
        let fbm = 0.5 * a.x + 0.27 * b.y + 0.14 * c.z;
        ray += look.grid.w * step(0.0, 40.0, out_at) * step(15.0, 80.0, disc) * fbm;
    }
    sum += glow_at_edge(look) * tail * ray.max(0.0);
    // A grain of noise hides the bands of a dark gradient.
    let dither = 1.0 + 0.03 * (hash(at.x as i32, at.y as i32, 3) - 0.5);
    *out = (glows(look) * (look.shown.x * sum * dither)).extend(look.when.w);
}
