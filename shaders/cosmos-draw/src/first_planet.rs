//! The planet of the ring that the game starts with (research/notes/opening-ring-light.md). It
//! is a world like Saturn and not Saturn: how its clouds throw light back, its haze, and what
//! its ring does to it were measured there, and where its bands lie is made up
//! (`cosmos-viewer/src/open_look.rs`).
//!
//! **The ring's shadow** is that of the ring as it is now. Where the light that comes to a cloud
//! has passed the ring's plane, the ice there is known if it is in the picture
//! (`open_ring::known_fs`). Else the mean of what is in the picture at the same distance
//! stands for it ([`round_fs`]): after a few turns lanes and waves go all the way round.

use crate::open_ring::{TAU, longer, meets};
use crate::{Frame, SUN_HALF, noise, pass_sphere, ray, smoothstep as step, unturned};
use core::f32::consts::PI;
use spirv_std::glam::{Vec2, Vec3, Vec4, vec2, vec3, vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::{Image, Sampler};

type Flat = Image!(2D, type = f32, sampled);

/// How bright its clouds are against the ring's ice, by eye.
const BRIGHT: f32 = 1.2;
const LIGHT: Vec3 = vec3(0.2126, 0.7152, 0.0722);
/// Light in the ring's shadow that comes from elsewhere, as measured under Saturn's B ring
/// (`LEFT` in `saturn.rs` of cosmos-planet).
const LEFT: f32 = 0.011;

/// How Saturn's clouds throw light back at each angle between Sun and eye: Barkstrom's law with
/// the exponents and strengths fitted to Cassini's pictures (`saturn.rs` in cosmos-planet, where
/// it is explained; research/notes/saturn-planet.md). `side`: the cosine of that angle.
fn law(mu: f32, mu0: f32, side: f32) -> Vec3 {
    let a = side.max(-1.0).min(1.0).acos() * (1.0 / PI);
    let bend = |x: f32, w: f32| {
        let t = x / w;
        if t > 12.0 {
            x
        } else {
            w * (1.0 + t.exp()).ln()
        }
    };
    let (m, m0) = (bend(mu, 0.035), bend(mu0, 0.045) * step(-0.16, 0.03, mu0));
    let q = (2.0 * m * m0 / (m + m0)).max(1e-9).ln();
    let b = vec3(1.669, 1.635, 1.455)
        + (vec3(-0.772, -0.992, -1.016)
            + (vec3(0.599, 1.287, 1.657) + vec3(-0.483, -1.060, -1.295) * a) * a)
            * a;
    let f = vec3(0.038, 0.050, 0.048)
        + (vec3(-0.401, -0.641, -0.550)
            + (vec3(-0.555, -0.526, -1.131)
                + (vec3(-1.066, 0.095, 1.542) + vec3(2.583, 1.662, 0.869) * a) * a)
                * a)
            * a;
    let one = |b: f32, f: f32| (b * q + f).exp() / m;
    let c = vec3(one(b.x, f.x), one(b.y, f.y), one(b.z, f.z));
    // Nearer to the Sun than Cassini looked, the fit turns blue; its pictures from the shadow show
    // a pale gold edge (PIA17172). How bright it is stays.
    let y = c.dot(LIGHT);
    c + (vec3(1.10, 0.98, 0.86) * y - c) * step(0.62, 0.85, a)
}

/// Where a place in the ring's plane is on the image, from 0 to 1, and how much of it counts:
/// nothing beside the picture, all of it a little way in.
///
/// Nor does it where a ball stands before it, or close beside a moon: what lies at its rim there
/// is spray and the ring behind it in one, and drew a ragged patch on the clouds.
fn seen(frame: &Frame, discs: &[Vec4], q: Vec2) -> (Vec2, f32) {
    let p = frame.view_proj * vec4(q.x, q.y, 0.0, 1.0);
    if p.w <= 1e-4 {
        return (Vec2::ZERO, 0.0);
    }
    let at = vec2(p.x / p.w * 0.5 + 0.5, 0.5 - p.y / p.w * 0.5);
    let edge = at.x.min(1.0 - at.x).min(at.y.min(1.0 - at.y));
    let mut open = step(0.004, 0.05, edge);
    if open <= 0.0 {
        return (at, 0.0);
    }
    let eye = frame.eye.truncate();
    let to = vec3(q.x, q.y, 0.0) - eye;
    let far = to.length();
    let way = to * (1.0 / far);
    let count = frame.outer.w as usize;
    let mut k = 0;
    while k <= count && k < 9 {
        let ball = discs[2 * k];
        let to = ball.truncate() - eye;
        let along = to.dot(way);
        if along > 0.0 && along - ball.w < far {
            let miss = (to - way * along).length() / ball.w.max(1e-6);
            open *= if k == 0 {
                step(1.0, 1.02, miss)
            } else {
                step(1.15, 1.7, miss)
            };
        }
        // Close around a moon the ring has a hole, and the moon would stand before its light.
        if k > 0 {
            let miss = (vec3(q.x, q.y, 0.0) - ball.truncate()).length() / ball.w.max(1e-6);
            open *= step(1.3, 2.2, miss);
        }
        k += 1;
    }
    (at, open)
}

/// How much ice lies in the ring at a place of the picture, against the untouched ring.
fn share(frame: &Frame, known: &Flat, clear: &Sampler, at: Vec2) -> f32 {
    let c: Vec4 = known.sample_by_lod(*clear, at, 0.0);
    if c.y <= 0.0 {
        return c.x;
    }
    // What has come there besides is counted in particles on a pixel.
    let m = meets(frame, at * vec2(frame.p0.x, frame.p0.y));
    c.x + c.y / m.each.max(1e-9)
}

/// From where to where the means over all angles reach.
const FROM: f32 = 0.50;
const TO: f32 = 0.92;

/// The ring's ice at each distance, summed over what of it is in the picture. x: against the
/// untouched ring. y: how much of the way round was seen. Each of the four rows has every fourth
/// place of the way round: one pixel with all of them keeps the whole card waiting.
#[spirv(fragment(entry_point_name = "open_round_fs"))]
pub fn round_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] discs: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(descriptor_set = 0, binding = 3)] known: &Flat,
    #[spirv(descriptor_set = 0, binding = 4)] clear: &Sampler,
    out: &mut Vec4,
) {
    let r = FROM + (TO - FROM) * at.x / 256.0;
    let (mut sum, mut all) = (0.0, 0.0);
    let mut k = 0;
    while k < 16 {
        let (s, c) = ((k as f32 + 0.25 * at.y) * (2.0 * PI / 16.0)).sin_cos();
        let q = vec2(c * r, s * r);
        let (place, w) = seen(frame, discs, q);
        if w > 0.0 {
            sum += w * share(frame, known, clear, place).min(4.0);
            all += w;
        }
        k += 1;
    }
    *out = vec4(sum / 16.0, all / 16.0, 0.0, 1.0);
}

/// What the ring lets through of the Sun on the way to `p`, from the planet's middle. `wide`: how
/// much of the ring's plane a pixel sees through it.
#[allow(clippy::too_many_arguments)]
fn past_ring(
    frame: &Frame,
    discs: &[Vec4],
    known: &Flat,
    rounds: &Flat,
    clear: &Sampler,
    p: Vec3,
    wide: f32,
) -> f32 {
    let sun = frame.sun.truncate();
    if p.z * sun.z >= 0.0 {
        return 1.0;
    }
    let way = -p.z / sun.z;
    let q = p + sun * way;
    let q = vec2(q.x, q.y);
    let r = q.length();
    let high = sun.z.abs();
    // The Sun is not a point, and where it is low its light is drawn out.
    let soft = SUN_HALF * way / high + wide;
    let (from, to) = (frame.light.y, frame.light.z);
    let untouched = step(from - soft, from + soft, r) * (1.0 - step(to - soft, to + soft, r));
    if r < FROM || r > TO {
        return 1.0;
    }
    // Between two rows each, so that these are the means of all four.
    let x = (r - FROM) / (TO - FROM);
    let a: Vec4 = rounds.sample_by_lod(*clear, vec2(x, 0.25), 0.0);
    let b: Vec4 = rounds.sample_by_lod(*clear, vec2(x, 0.75), 0.0);
    let (sum, all) = (a.x + b.x, 0.5 * (a.y + b.y));
    // Little of it seen says little.
    let mut much = 1.0 + (0.5 * sum / all.max(1e-6) - 1.0) * step(0.02, 0.12, all);
    let (at, on) = seen(frame, discs, q);
    if on > 0.0 {
        much += (share(frame, known, clear, at) - much) * on;
    }
    (-TAU * much.max(0.0) * untouched / high).exp()
}

/// The planet: a ball, `disc` is its middle and its radius.
#[allow(clippy::too_many_arguments)]
#[spirv(fragment(entry_point_name = "first_planet_fs"))]
pub fn planet_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] discs: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(descriptor_set = 0, binding = 4)] clear: &Sampler,
    #[spirv(descriptor_set = 0, binding = 5)] known: &Flat,
    #[spirv(descriptor_set = 0, binding = 6)] rounds: &Flat,
    #[spirv(descriptor_set = 0, binding = 7)] bands: &Flat,
    disc: Vec4,
    _color: Vec4,
    out: &mut Vec4,
) {
    let dir = ray(frame, at).normalize();
    let hit = pass_sphere(frame, dir, disc);
    let cover = ((1.0 - hit.miss) / hit.pixel + 0.5).min(1.0);
    if cover <= 0.0 {
        spirv_std::arch::kill();
    }
    let n = hit.normal;
    let sun = frame.sun.truncate();
    let (mu, mu0) = ((-n.dot(dir)).max(0.0), n.dot(sun));
    let colour = clouds(bands, clear, unturned(frame, n), hit.pixel, mu);
    let near = 0.5 * hit.pixel * disc.w / frame.sun.z.abs().max(0.05);
    let mut light = Vec3::ZERO;
    if mu0 > -0.17 {
        let shade = if mu0 > -0.05 {
            past_ring(frame, discs, known, rounds, clear, n * disc.w, near)
        } else {
            1.0
        };
        light = law(mu, mu0, -dir.dot(sun)) * (BRIGHT * (LEFT + (1.0 - LEFT) * shade));
    }
    // The night is lit by the ring: on the side of its bright face, not at the pole, from where
    // the ring is below the horizon, and least at midnight, where it lies in the planet's shadow.
    let up = n.z * if sun.z < 0.0 { -1.0 } else { 1.0 };
    let bright = step(-0.05, 0.45, up) + 0.15 * step(0.05, -0.45, up);
    let gone = 1.0 - step(0.70, 0.95, up.abs());
    let deep = 1.0 - 0.6 * step(0.2, -0.9, mu0);
    let night = RINGSHINE * bright * gone * deep * step(0.25, -0.05, mu0) * mu.sqrt();
    light += vec3(1.0, 0.95, 0.86) * night;
    *out = (colour * light * (longer(frame) * cover)).extend(cover);
}

/// The ring's light on the planet's night, against the Sun's by day.
const RINGSHINE: f32 = 0.0030;

/// The colour of the clouds at `n`. `pixel`: how wide one is there, in radii. `mu`: the cosine of
/// the angle one looks at them.
fn clouds(bands: &Flat, clear: &Sampler, n: Vec3, pixel: f32, mu: f32) -> Vec3 {
    // Winds draw all of it out along the bands: features are many times as long as they are wide.
    let flat = vec2(n.x, n.y);
    let to = |long: f32, high: f32| vec3(flat.x * long, flat.y * long, n.z * high);
    let wide = pixel / mu.max(0.12);
    let shows = |size: f32| 1.0 - step(0.25, 0.6, wide * size);
    let large = noise(to(3.0, 11.0)) - 0.5;
    let some = noise(to(7.0, 34.0) + Vec3::splat(3.0 * large)) - 0.5;
    let mut fine = 0.0;
    let mut finer = 0.0;
    let much = shows(90.0);
    if much > 0.0 {
        fine = (noise(to(17.0, 90.0) + vec3(5.0 * some, 5.0 * some, 2.0 * large)) - 0.5) * much;
        let much = shows(260.0);
        if much > 0.0 {
            finer = (noise(to(42.0, 260.0) + vec3(6.0 * fine, 6.0 * fine, 0.0)) - 0.5) * much;
        }
    }
    let up = n.z.max(-1.0).min(1.0).asin() * (1.0 / PI) + 0.5;
    // Bands wind a little to and fro.
    let by = 0.0052 * large + 0.0034 * some + 0.0016 * fine;
    let lod = (wide * 1024.0 * (1.0 / PI)).max(1.0).log2();
    let c: Vec4 = bands.sample_by_lod(*clear, vec2(up + by, 0.5), lod);
    // w: how stirred its clouds are.
    let t = c.w * (0.12 * some + 0.17 * fine + 0.18 * finer);
    c.truncate() * vec3(1.0 + 0.85 * t, 1.0 + t, 1.0 + 1.25 * t)
}

/// The haze beyond the planet's edge, seen from the side: it gets thinner by a factor of e in 45
/// km at Saturn, which has 60,268 of them in its radius, and is lit as the clouds are. It has no
/// light where the Sun does not reach.
#[spirv(fragment(entry_point_name = "halo_fs"))]
pub fn halo_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    disc: Vec4,
    _color: Vec4,
    out: &mut Vec4,
) {
    let dir = ray(frame, at).normalize();
    // From the lowest point ahead to the planet's centre. Looking up from close
    // by that is where the camera is, and the glow fades towards the zenith.
    let to = disc.truncate() - frame.eye.truncate();
    let along = to.dot(dir);
    let down = to - dir * along.max(0.0);
    let high = down.length() / disc.w - 1.0;
    let pixel = along.abs() * 2.0 * frame.up.w / frame.p0.y / disc.w;
    // As much of it as a pixel takes together, or it would come and go.
    let long = HAZE + 0.5 * pixel;
    if high <= 0.0 || high > 9.0 * long {
        spirv_std::arch::kill();
    }
    let thick = 1.6 * (-high / long).exp() * (HAZE / long);
    let through = vec3(0.9, 1.0, 1.15) * thick;
    let through = vec3(
        1.0 - (-through.x).exp(),
        1.0 - (-through.y).exp(),
        1.0 - (-through.z).exp(),
    );
    let sun = frame.sun.truncate();
    let day = law(0.0, -down.normalize().dot(sun), -dir.dot(sun));
    let share = step(-0.35, 0.35, along / disc.w);
    let light = vec3(0.70, 0.62, 0.47) * day * through * (BRIGHT * share * longer(frame));
    *out = light.extend(0.0);
}

const HAZE: f32 = 45.0 / 60_268.0;
