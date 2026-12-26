//! Draw shaders, authored in Rust and compiled to SPIR-V with Rust-GPU.
//!
//! Every stage reads simulation data straight from compute storage buffers
//! (`array<vec4<f32>>`); there are no vertex buffers. CubeCL allocates its
//! storage without `VERTEX` usage, and pulling from storage avoids repacking.
//!
//! Nothing here changes physics. The ring vertex stage may advance each
//! tracer along its own circular motion by a sub-step `tau` purely for
//! display, so motion stays smooth when a frame falls between physics steps.
//!
//! The planet's bands and atmosphere, the moons' surface, the sunlight, the
//! ring's colours and the sky are decoration: in the simulation the planet and
//! moons are point masses. The stars are real ones, with faint ones brightened.

#![no_std]

pub mod impact;
pub mod saturn_ring;
pub mod worlds;

use spirv_std::glam::{vec2, vec4, Mat4, Vec2, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::{Image, Sampler};

/// Phase 0B feasibility: one point per body, positions already in clip space.
#[spirv(vertex)]
pub fn point_vs(
    #[spirv(vertex_index)] vertex_index: u32,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] positions: &[Vec4],
    #[spirv(position)] out_pos: &mut Vec4,
) {
    let p = positions[vertex_index as usize];
    *out_pos = Vec4::new(p.x, p.y, p.z, 1.0);
}

#[spirv(fragment)]
pub fn point_fs(out_color: &mut Vec4) {
    *out_color = Vec4::ONE;
}

/// Per-frame uniforms, std140, 256 bytes. Mirrored on the host.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Frame {
    pub view_proj: Mat4,
    /// Camera right and up in world space (w: tangent of half the field of
    /// view, across and up).
    pub right: Vec4,
    pub up: Vec4,
    /// (viewport width px, viewport height px, sprite size px, tau)
    pub p0: Vec4,
    /// (particle intensity, colour mode, colour gain, exposure)
    pub p1: Vec4,
    /// Orbit line colour (rgb, alpha as intensity).
    pub line: Vec4,
    /// (light per counter unit of a large ring, the starting ring's inner and
    /// outer radius, 0)
    pub light: Vec4,
    /// (the camera's position, the planet's drawn radius)
    pub eye: Vec4,
    /// (unit vector towards the sun, how far the view has turned with a moon in
    /// radians). The sunlight, sky and surfaces turn along: they would flicker.
    pub sun: Vec4,
    /// Colour theme: the ring's colour at its starting inner and outer edge,
    /// and that of a tracer marked for passing close to a moon.
    pub inner: Vec4,
    pub outer: Vec4,
    /// w = 1: marked tracers are not told apart.
    pub mark: Vec4,
}

/// `v` without the turn of the view.
fn unturned(frame: &Frame, v: Vec3) -> Vec3 {
    let (s, c) = (frame.sun.w.sin(), frame.sun.w.cos());
    Vec3::new(v.x * c + v.y * s, v.y * c - v.x * s, v.z)
}

/// `v` turned with the view.
fn turned(frame: &Frame, v: Vec3) -> Vec3 {
    let (s, c) = (frame.sun.w.sin(), frame.sun.w.cos());
    Vec3::new(v.x * c - v.y * s, v.x * s + v.y * c, v.z)
}

/// Decoration: the theme's colour at distance `r`. The host gives both ends
/// the same luminance, so the colour does not look like a change in density.
fn ring_color(frame: &Frame, r: f32) -> Vec3 {
    let (from, to) = (frame.light.y, frame.light.z);
    let t = ((r - from) / (to - from)).max(0.0).min(1.0);
    mix(frame.inner.truncate(), frame.outer.truncate(), t)
}

/// Colour of a marked tracer at distance `r`.
fn mark_color(frame: &Frame, r: f32) -> Vec3 {
    mix(frame.mark.truncate(), ring_color(frame, r), frame.mark.w)
}

/// Direction from the eye through a pixel, not normalised.
fn ray(frame: &Frame, at: Vec4) -> Vec3 {
    let right = frame.right.truncate();
    let up = frame.up.truncate();
    let x = (2.0 * at.x / frame.p0.x - 1.0) * frame.right.w;
    let y = (1.0 - 2.0 * at.y / frame.p0.y) * frame.up.w;
    up.cross(right) + right * x + up * y
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).max(0.0).min(1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Decoration: the share of sunlight that reaches a point of the ring or a
/// moon past the planet. What is in the shadow keeps a little light, so that it
/// can still be seen.
fn past_planet(frame: &Frame, p: Vec3) -> f32 {
    let sun = frame.sun.truncate();
    let along = p.dot(sun);
    if along >= 0.0 {
        return 1.0;
    }
    let off = (p - sun * along).length() / frame.eye.w;
    // The edge softens with the distance from the planet.
    let soft = 0.015 - 0.03 * along;
    0.07 + 0.93 * smoothstep(1.0 - soft, 1.0 + soft, off)
}

/// Decoration: the share of sunlight that reaches a point of the planet past
/// the ring. This does not read the tracers: it is the shadow of an even ring
/// between the starting radii, so it does not change when a moon stirs the
/// ring. Summing the real density every frame would cost another pass.
fn past_ring(frame: &Frame, p: Vec3) -> f32 {
    let sun = frame.sun.truncate();
    if p.z >= 0.0 || sun.z <= 0.0 {
        return 1.0;
    }
    let r = (p - sun * (p.z / sun.z)).length();
    let soft = 0.012;
    let ring = smoothstep(frame.light.y - soft, frame.light.y + soft, r)
        * (1.0 - smoothstep(frame.light.z - soft, frame.light.z + soft, r));
    1.0 - 0.78 * ring
}

fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a + (b - a) * t
}

/// Pseudorandom number in [0, 1) for a lattice point.
fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

/// Smooth noise in [0, 1], about one feature per unit.
fn noise(p: Vec3) -> f32 {
    let f = p.floor();
    let t = p - f;
    let t = t * t * (Vec3::splat(3.0) - t * 2.0);
    let (x, y, z) = (f.x as i32, f.y as i32, f.z as i32);
    let edge = |dy: i32, dz: i32| {
        let a = hash(x, y + dy, z + dz);
        a + (hash(x + 1, y + dy, z + dz) - a) * t.x
    };
    let near = edge(0, 0) + (edge(1, 0) - edge(0, 0)) * t.y;
    let far = edge(0, 1) + (edge(1, 1) - edge(0, 1)) * t.y;
    near + (far - near) * t.z
}

const QUAD: [Vec2; 6] = [
    vec2(-1.0, -1.0),
    vec2(1.0, -1.0),
    vec2(1.0, 1.0),
    vec2(-1.0, -1.0),
    vec2(1.0, 1.0),
    vec2(-1.0, 1.0),
];

fn quad_corner(vertex_index: u32) -> Vec2 {
    let i = vertex_index % 6;
    let mut c = QUAD[0];
    if i == 1 {
        c = QUAD[1];
    } else if i == 2 {
        c = QUAD[2];
    } else if i == 3 {
        c = QUAD[3];
    } else if i == 4 {
        c = QUAD[4];
    } else if i == 5 {
        c = QUAD[5];
    }
    c
}

/// Diverging map for a signed quantity in [−1, 1]: blue, neutral grey, amber.
fn diverging(t: f32) -> Vec3 {
    let neutral = Vec3::new(0.62, 0.64, 0.68);
    let neg = Vec3::new(0.22, 0.52, 1.0);
    let pos = Vec3::new(1.0, 0.58, 0.22);
    let a = t.abs().min(1.0);
    if t < 0.0 {
        neutral + (neg - neutral) * a
    } else {
        neutral + (pos - neutral) * a
    }
}

/// One camera-facing sprite per tracer (instance), six vertices each.
#[spirv(vertex)]
pub fn ring_vs(
    #[spirv(vertex_index)] vertex_index: u32,
    #[spirv(instance_index)] instance_index: u32,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] pos: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] vel: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(position)] out_pos: &mut Vec4,
    out_uv: &mut Vec2,
    out_color: &mut Vec4,
) {
    let p = pos[instance_index as usize];
    let v = vel[instance_index as usize];
    // Display-only sub-step: advance along the tracer's own angular rate.
    let r2 = p.x * p.x + p.y * p.y;
    let omega = (p.x * v.y - p.y * v.x) / r2;
    let (s, c) = (omega * frame.p0.w).sin_cos();
    let x = c * p.x - s * p.y;
    let y = s * p.x + c * p.y;
    let mut clip = frame.view_proj * vec4(x, y, p.z, 1.0);
    let corner = quad_corner(vertex_index);
    let px = frame.p0.z;
    clip.x += corner.x * px * 2.0 / frame.p0.x * clip.w;
    clip.y += corner.y * px * 2.0 / frame.p0.y * clip.w;
    *out_pos = clip;
    *out_uv = corner;

    let intensity = frame.p1.x;
    let mut rgb = ring_color(frame, r2.sqrt());
    // Marked: the tracer has passed close to a moon (ADR-038).
    if v.w > 0.5 {
        rgb = mark_color(frame, r2.sqrt());
    }
    // 1 but for particles that have splashed off a solid moon (ADR-043).
    rgb *= past_planet(frame, Vec3::new(x, y, p.z)) * p.w;
    if frame.p1.y > 0.5 {
        // Measured radial velocity as a fraction of orbital speed.
        let speed = (v.x * v.x + v.y * v.y).sqrt();
        let vr = (p.x * v.x + p.y * v.y) / (r2.sqrt() * speed);
        rgb = diverging(vr * frame.p1.z);
    }
    *out_color = (rgb * intensity).extend(1.0);
}

#[spirv(fragment)]
pub fn ring_fs(uv: Vec2, color: Vec4, out: &mut Vec4) {
    let falloff = (-2.8 * uv.dot(uv)).exp();
    *out = (color.truncate() * falloff).extend(0.0);
}

/// A large ring's light (ADR-039), drawn as a full-screen triangle over the
/// scene. `image` holds two planes of counters, one per pixel each: by density
/// the light of unmarked and marked tracers; by radial velocity all light, and
/// light times its place on the colour scale, 0 to 32.
#[spirv(fragment)]
pub fn light_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] image: &[u32],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    out: &mut Vec4,
) {
    let row = frame.p0.x as u32;
    let plane = row * frame.p0.y as u32;
    let i = at.y as u32 * row + at.x as u32;
    let first = image[i as usize] as f32;
    let second = image[(i + plane) as usize] as f32;
    // The ring lies in the plane z = 0.
    let eye = frame.eye.truncate();
    let dir = ray(frame, at);
    let p = eye - dir * (eye.z / dir.z);
    let r = p.length();
    let mut rgb = ring_color(frame, r) * first + mark_color(frame, r) * second;
    rgb *= past_planet(frame, p);
    if frame.p1.y > 0.5 {
        let t = second / first.max(1.0) / 16.0 - 1.0;
        rgb = diverging(t) * first;
    }
    *out = (rgb * frame.light.x).extend(0.0);
}

/// Sphere impostors: the planet (instance 0) and the moons. `discs[2i]` =
/// (centre, radius), `discs[2i + 1]` = (colour, 0). The quad faces the camera
/// and is a little larger than the sphere, to hold its perspective outline and
/// the planet's atmosphere. Depth is the quad's plane, through the centre. When
/// that plane is not in front of the camera, a sphere that still reaches into
/// view gets the whole image at depth 1, where the plane's depth ends too: depth is
/// 1 close by and 0 at infinity.
#[spirv(vertex)]
pub fn disc_vs(
    #[spirv(vertex_index)] vertex_index: u32,
    #[spirv(instance_index)] instance_index: u32,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] discs: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(position)] out_pos: &mut Vec4,
    out_disc: &mut Vec4,
    out_color: &mut Vec4,
) {
    let d = discs[(instance_index * 2) as usize];
    let col = discs[(instance_index * 2 + 1) as usize];
    let corner = quad_corner(vertex_index);
    let away = (d.truncate() - frame.eye.truncate()).length();
    let near = d.w / away.max(1e-6);
    let grow = 1.3 / (1.0 - near * near).max(0.05).sqrt();
    let world = d.truncate()
        + (frame.right.truncate() * corner.x + frame.up.truncate() * corner.y) * d.w * grow;
    *out_pos = frame.view_proj * world.extend(1.0);
    let centre = frame.view_proj * d.truncate().extend(1.0);
    if centre.z > centre.w {
        // Whether the sphere and its glow reach into the cone around the image;
        // `wide` is the tangent of the cone's angle.
        let wide = vec2(frame.right.w, frame.up.w).length();
        let aside = (away * away - centre.w * centre.w).max(0.0).sqrt();
        if aside - centre.w * wide < 1.2 * d.w * (1.0 + wide * wide).sqrt() {
            *out_pos = vec4(corner.x, corner.y, 1.0, 1.0);
        }
    }
    *out_disc = d;
    let planet = if instance_index == 0 { 1.0 } else { 0.0 };
    *out_color = col.truncate().extend(planet);
}

/// Where a ray passes a sphere: the unit normal where it enters, the distance
/// of closest approach in radii (1e6 for a sphere that is not ahead), and the
/// size of a pixel there in radii, never negative.
pub(crate) struct Pass {
    pub normal: Vec3,
    pub miss: f32,
    pub pixel: f32,
}

pub(crate) fn pass_sphere(frame: &Frame, dir: Vec3, disc: Vec4) -> Pass {
    let to = disc.truncate() - frame.eye.truncate();
    let along = to.dot(dir);
    let miss = (to - dir * along).length() / disc.w;
    let depth = (1.0 - miss * miss).max(0.0).sqrt() * disc.w;
    let mut miss_out = miss;
    // The camera is inside the sphere, or the sphere is behind it.
    if along - depth <= 0.0 {
        miss_out = 1e6;
    }
    Pass {
        normal: (dir * (along - depth) - to).normalize(),
        miss: miss_out,
        // Behind the camera `along` is negative. With its sign, `disc_fs` took
        // the half of the image that faces away from the sphere as covered.
        pixel: along.abs() * 2.0 * frame.up.w / frame.p0.y / disc.w,
    }
}

/// Sunlight on a surface facing `mu` = cos(angle to the sun), fading gently
/// over the edge of the night side.
fn daylight(mu: f32) -> f32 {
    let x = ((mu + 0.14) / 1.14).max(0.0);
    1.14 * x * x / (x + 0.14)
}

/// Decoration: cloud bands by latitude. `pixel` fades detail too fine to show.
fn bands(n: Vec3, pixel: f32) -> Vec3 {
    let stir = noise(Vec3::new(n.x * 4.0, n.y * 4.0, n.z * 16.0)) - 0.5;
    let fine = noise(Vec3::new(n.x * 11.0, n.y * 11.0, n.z * 70.0)) - 0.5;
    let detail = (1.0 - pixel * 25.0).max(0.0);
    let z = n.z + stir * 0.018 + fine * 0.006 * detail;
    let wave = 0.42 * (z * 9.0 + 0.9).sin()
        + 0.30 * (z * 21.0 + 2.1).sin()
        + (0.20 * (z * 43.0 + 0.4).sin() + 0.12 * (z * 88.0 + 1.3).sin()) * detail;
    let t = 0.5 + 0.55 * wave + 0.16 * fine * detail;
    let tan = Vec3::new(0.50, 0.33, 0.165);
    let cream = Vec3::new(0.88, 0.70, 0.44);
    let mut c = mix(tan, cream, t.max(0.0).min(1.0));
    // The poles are greyer and a little darker.
    c = mix(
        c,
        Vec3::new(0.40, 0.37, 0.29),
        0.75 * smoothstep(0.72, 0.98, z.abs()),
    );
    c
}

#[spirv(fragment)]
pub fn disc_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    disc: Vec4,
    color: Vec4,
    out: &mut Vec4,
) {
    let dir = ray(frame, at).normalize();
    let hit = pass_sphere(frame, dir, disc);
    let cover = ((1.0 - hit.miss) / hit.pixel + 0.5).min(1.0);
    if cover <= 0.0 {
        spirv_std::arch::kill();
    }
    let n = hit.normal;
    let day = daylight(n.dot(frame.sun.truncate()));
    let mut sun = day;
    if color.w > 0.5 {
        sun *= past_ring(frame, n * disc.w);
    }
    let facing = (-n.dot(dir)).max(0.0);
    let rgb = if color.w > 0.5 {
        let rim = (1.0 - facing).powf(3.5) * sun;
        let limb = 0.55 + 0.45 * facing.sqrt();
        // Low sun is warmer, as through more air.
        let low = mix(
            Vec3::new(1.0, 0.66, 0.42),
            Vec3::ONE,
            smoothstep(0.0, 0.35, day),
        );
        bands(unturned(frame, n), hit.pixel) * low * (1.75 * sun * limb)
            + Vec3::new(0.55, 0.72, 1.0) * (0.42 * rim)
            + Vec3::new(0.0022, 0.0028, 0.0045)
    } else {
        sun *= past_planet(frame, disc.truncate() + n * disc.w);
        // A moon is a handle, so its night side stays visible.
        let n = unturned(frame, n);
        let spots = 0.72 + 0.5 * noise(n * 3.5) * noise(n * 8.0 + Vec3::splat(7.0));
        color.truncate() * (spots * (0.10 + 1.25 * sun))
    };
    *out = (rgb * cover).extend(cover);
}

/// Decoration: the planet's atmosphere just outside its outline.
#[spirv(fragment)]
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
    if high <= 0.0 || high > 0.2 {
        spirv_std::arch::kill();
    }
    let sun = daylight(0.08 - down.normalize().dot(frame.sun.truncate()));
    let glow = 0.17 * (-high / 0.014).exp() + 0.025 * (-high / 0.05).exp();
    let share = smoothstep(-0.35, 0.35, along / disc.w);
    *out = (Vec3::new(0.50, 0.68, 1.0) * (glow * sun * share)).extend(0.0);
}

/// Line strip through `points` in world space (a moon's orbit; w: brightness).
#[spirv(vertex)]
pub fn line_vs(
    #[spirv(vertex_index)] vertex_index: u32,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] points: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(position)] out_pos: &mut Vec4,
    out_color: &mut Vec4,
) {
    let p = points[vertex_index as usize];
    *out_pos = frame.view_proj * vec4(p.x, p.y, p.z, 1.0);
    *out_color = (frame.line.truncate() * (frame.line.w * p.w)).extend(1.0);
}

#[spirv(fragment)]
pub fn line_fs(color: Vec4, out: &mut Vec4) {
    *out = color;
}

/// Full-screen triangle.
#[spirv(vertex)]
pub fn tone_vs(
    #[spirv(vertex_index)] vertex_index: u32,
    #[spirv(position)] out_pos: &mut Vec4,
    out_uv: &mut Vec2,
) {
    let x = if vertex_index == 1 { 3.0 } else { -1.0 };
    let y = if vertex_index == 2 { 3.0 } else { -1.0 };
    *out_pos = vec4(x, y, 0.0, 1.0);
    *out_uv = vec2((x + 1.0) * 0.5, (1.0 - y) * 0.5);
}

/// Half the width of a faint star's quad in pixels of a 1080-line image.
const STAR_REACH: f32 = 3.5;

/// The catalogue's stars, infinitely far away: `stars[2i]` = (direction before
/// the view's turn, 0), `stars[2i + 1]` = (linear light at the centre, 0).
#[spirv(vertex)]
pub fn star_vs(
    #[spirv(vertex_index)] vertex_index: u32,
    #[spirv(instance_index)] instance_index: u32,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] stars: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(position)] out_pos: &mut Vec4,
    out_off: &mut Vec2,
    out_light: &mut Vec3,
) {
    let dir = turned(frame, stars[(instance_index * 2) as usize].truncate());
    let mut clip = frame.view_proj * dir.extend(0.0);
    let off = quad_corner(vertex_index) * STAR_REACH;
    let light = stars[(instance_index * 2 + 1) as usize].truncate();
    // Bright stars are a little larger, so that constellations stand out.
    let size = (1.0 + light.dot(Vec3::new(0.2126, 0.7152, 0.0722))).sqrt();
    // At least a 1080-line image's pixel, so stars do not vanish above that.
    let px = (frame.p0.y / 1080.0).max(1.0) * size * 2.0;
    clip.x += off.x * px / frame.p0.x * clip.w;
    clip.y += off.y * px / frame.p0.y * clip.w;
    // Any depth will do, as nothing is tested against it.
    clip.z = 0.5 * clip.w;
    if clip.w <= 0.0 {
        // Behind the camera: all six corners in one point outside the image.
        clip = vec4(2.0, 2.0, 0.5, 1.0);
    }
    *out_pos = clip;
    *out_off = off;
    *out_light = light;
}

#[spirv(fragment)]
pub fn star_fs(off: Vec2, light: Vec3, out: &mut Vec4) {
    *out = (light * (-1.1 * off.dot(off)).exp()).extend(0.0);
}

/// Decoration: a dim band of haze along the Milky Way's true plane, behind
/// everything else.
#[spirv(fragment)]
pub fn sky_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    out: &mut Vec4,
) {
    let d = unturned(frame, ray(frame, at).normalize());
    let mut rgb = Vec3::new(0.0010, 0.0012, 0.0019);
    // The galaxy's north pole (`stars.rs` tests it).
    let across = d.dot(Vec3::new(0.680, -0.637, 0.364));
    let band = (-9.0 * across * across).exp();
    if band > 0.02 {
        let cloud = noise(d * 4.0) * 0.6 + noise(d * 11.0 + Vec3::splat(5.0)) * 0.4;
        rgb += Vec3::new(0.0052, 0.0054, 0.0075) * (band * cloud * cloud);
    }
    *out = rgb.extend(1.0);
}

/// HDR → display. The curve starts at slope 1 and levels off slowly, so a
/// dense ring keeps its structure instead of clipping. It works mostly on
/// luminance, which keeps the colour of bright parts. The target is an sRGB
/// surface, so the hardware applies the transfer curve.
#[spirv(fragment)]
pub fn tone_fs(
    uv: Vec2,
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 0, binding = 0)] hdr: &Image!(2D, type = f32, sampled),
    #[spirv(descriptor_set = 0, binding = 1)] smp: &Sampler,
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    out: &mut Vec4,
) {
    let c: Vec4 = hdr.sample(*smp, uv);
    let c = c.truncate() * frame.p1.w;
    let curve = |x: f32| {
        let k = 1.0 + 0.5 * x;
        1.0 - 1.0 / (k * k)
    };
    let l = c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let kept = c * (curve(l) / l.max(1e-6));
    let each = Vec3::new(curve(c.x), curve(c.y), curve(c.z));
    let mut m = mix(each, kept, 0.6).max(Vec3::ZERO).min(Vec3::ONE);
    if frame.p1.y > 0.5 {
        // Radial velocity is read from a colour scale, which keeps its curve.
        m = Vec3::ONE - Vec3::new((-c.x).exp(), (-c.y).exp(), (-c.z).exp());
    }
    // Half a step of noise hides the bands an 8-bit display would show in the
    // dark gradients. The factor is the slope of the transfer curve.
    let n = (hash(at.x as i32, at.y as i32, 1) - 0.5) / 255.0;
    let step = Vec3::new(m.x.sqrt(), m.y.sqrt(), m.z.sqrt()) * 1.9 + Vec3::splat(0.077);
    *out = (m + step * n).extend(1.0);
}
