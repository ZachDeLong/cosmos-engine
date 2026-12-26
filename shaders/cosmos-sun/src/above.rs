//! What hangs above the surface: hot loops along the lines of the spots' field,
//! and clouds of cool gas. A cloud is one thing seen in two ways: before the
//! star it is a dark thread, because it takes away more light than it gives,
//! and beside the star it glows.

use crate::shape::{hash, step};
use crate::{four, light, mix, sight, sizes, within, Flat, Look, Volume};
use spirv_std::glam::{vec2, vec3, vec4, Vec2, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::Sampler;

/// Points of a thread of a loop, and along a cloud. The host has them too.
pub const LOOP_POINTS: usize = 64;
pub const CLOUD_POINTS: usize = 96;

/// Half the width of what a thread is drawn into, over that of the thread.
const REACH: f32 = 2.3;

/// A line of sight ends at the star. How much of what lies `away` from the eye
/// is seen: all of it, none, or a part along the smooth edge.
fn before(look: &Look, at: Vec4, away: f32) -> f32 {
    let s = sight(look, at);
    if away < s.along {
        return 1.0;
    }
    within((s.miss - look.star.x) / (s.pixel * s.along).max(1e-6) + 0.5)
}

/// Threads of hot gas, one instance each, as strips that face the eye.
/// `points[i]`: place, and the way along the thread to it. `threads[2 i]`:
/// brightness, a number of its own, its length, how hot; `threads[2 i + 1]`: a
/// number of its bundle, how it sways, its group of spots.
#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn loop_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 6)] wrap: &Sampler,
    #[spirv(storage_buffer, descriptor_set = 1, binding = 0)] points: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 1, binding = 1)] threads: &[Vec4],
    #[spirv(position)] out_pos: &mut Vec4,
    out_off: &mut Vec2,
    out_light: &mut Vec3,
) {
    let i = (vertex / 2) as usize;
    let side = if vertex & 1 == 0 { -1.0 } else { 1.0 };
    let first = instance as usize * LOOP_POINTS;
    let one = threads[2 * instance as usize];
    let two = threads[2 * instance as usize + 1];
    let (eye, r, scale, t) = (look.eye.truncate(), look.star.x, look.star.y, look.when.x);
    let last = LOOP_POINTS - 1;
    let here = points[first + i];
    let back = points[first + if i == 0 { 0 } else { i - 1 }].truncate();
    let on = points[first + if i == last { last } else { i + 1 }].truncate();
    let p = here.truncate();
    let along = on - back;
    let high = p.length() - r;
    // The whole bundle swings a little, most in its middle: 0.17 Mm on average.
    let aside = along.cross(p);
    let aside = aside * (1.0 / aside.length().max(1e-6));
    let middle = (core::f32::consts::PI * within(here.w / one.z)).sin();
    let much = 0.07 + 0.20 * (two.x * 17.0 - (two.x * 17.0).floor());
    let p = p + aside * (scale * much * middle * (t * two.y + two.x * 6.283).sin());

    let q = p - eye;
    let c = look.clip * q.extend(1.0);
    let d = look.clip * along.extend(0.0);
    // Which way it goes on screen, in pixels.
    let way = vec2(
        (d.x * c.w - c.x * d.w) * look.size.x,
        (d.y * c.w - c.y * d.w) * look.size.y,
    );
    let way = way * (1.0 / way.length().max(1e-20));
    let per = 1.0 / (look.size.w * q.length().max(1e-6));
    let size = (0.22 * scale * per).max(0.66);
    let off = side * REACH * size;
    *out_pos = c + vec4(
        -way.y * off * 2.0 / look.size.x * c.w,
        way.x * off * 2.0 / look.size.y * c.w,
        0.0,
        0.0,
    );
    if c.w <= 1e-4 {
        *out_pos = vec4(0.0, 0.0, -1.0, 1.0);
    }
    *out_off = vec2(side * REACH, q.length());

    // Knots run along it, and bundles light up and fade again.
    let way = here.w;
    let knots = four(
        volume,
        wrap,
        vec3(way / (9.0 * scale) - 0.9 * t, one.y * 31.0, two.x * 31.0),
    );
    let knots = 0.72 + 0.50 * knots.x;
    let x = (0.5 * t * (0.10 + 0.12 * two.x) + two.x * 40.0).sin();
    let life = 0.22 + 0.95 * x * x;
    let end = way.min(one.z - way) / one.z;
    let ends = 0.25 + 0.75 * step(0.0, 0.10, end);
    let thin = (0.34 * scale * per).min(1.0);
    // After a flare loop after loop lights up, the low ones first.
    let mut lit = 0.0;
    if look.flare.w > 0.0 && two.z == look.flare_of.x {
        let now = (34.0 + 15.0 * look.flare_of.y) * scale;
        let x = (one.z - now) / (0.45 * now);
        lit = look.flare.w * (-x * x).exp();
    }
    let light = 0.71 * (one.x * life + lit * (0.30 + 5.0 * one.x)) * knots * ends * thin;
    let light = light * (-high / (55.0 * scale)).exp();
    let colour = look.tint.truncate().lerp(look.hot.truncate(), one.w.max(within(1.5 * lit)));
    *out_light = colour * (light * look.shown.x * look.shown.z);
}

#[spirv(fragment)]
pub fn loop_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    off: Vec2,
    light: Vec3,
    out: &mut Vec4,
) {
    let edge = (-REACH * REACH).exp();
    let shape = ((-off.x * off.x).exp() - edge).max(0.0);
    *out = (light * (shape * before(look, at, off.y))).extend(0.0);
}

/// A cloud: a few upright sheets, one behind the other and leaning apart, so
/// that it is something to look at from every side. Instances are sheets;
/// `paths[2 i]`: a place on the ground and the way along the cloud to it,
/// `paths[2 i + 1]`: towards one side, and how high it is there.
#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn cloud_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 6)] wrap: &Sampler,
    #[spirv(storage_buffer, descriptor_set = 1, binding = 0)] paths: &[Vec4],
    #[spirv(position)] out_pos: &mut Vec4,
    out_at: &mut Vec4,
    out_more: &mut Vec4,
) {
    let sheet = (instance % SHEETS) as f32;
    let cloud = instance / SHEETS;
    let i = (vertex / 2) as usize;
    let up = (vertex & 1) as f32;
    let k = 2 * (cloud as usize * CLOUD_POINTS + i);
    let (ground, side) = (paths[k], paths[k + 1]);
    let (scale, t) = (look.star.y, look.when.x);
    let r = look.star.x;
    let way = ground.w;
    // From -1 to 1 across the cloud.
    let across = {
        // The middle one first, for a slow card that draws a few of them.
        let far = ((sheet + 1.0) * 0.5).floor() * 0.36;
        if instance % SHEETS % 2 == 1 {
            far
        } else {
            -far
        }
    };
    let bend = four(volume, wrap, ground.truncate() * (1.0 / (26.0 * scale)) + Vec3::splat(across));
    // It bends slowly, in hours: a cloud at rest does not wave.
    let sway = four(volume, wrap, vec3(way / (60.0 * scale), 0.004 * t, cloud as f32 * 3.7));
    let tall = side.w * (1.0 + 0.10 * bend.z);
    let lean = across * (2.2 + 0.20 * tall * up) + (2.4 * bend.x + 0.10 * tall * sway.y) * up;
    let p = ground.truncate() + side.truncate() * (scale * lean);
    let p = p * ((r + scale * tall * up) / p.length());
    let q = p - look.eye.truncate();
    *out_pos = look.clip * q.extend(1.0);
    *out_at = vec4(way / scale, up, tall, q.length());
    let n = p * (1.0 / p.length());
    // How much it is seen from above, and whether from its edge, where it would
    // be a hard line.
    let q = q * (1.0 / q.length());
    let next = if i + 1 < CLOUD_POINTS { k + 2 } else { k - 2 };
    let along = paths[next].truncate() - ground.truncate();
    let rise = n * side.w.max(1.0) + side.truncate() * (across * 0.20 * side.w + 2.4 * bend.x);
    let face = along.cross(rise);
    let open = (face.dot(q) / face.length().max(1e-6)).abs();
    *out_more = vec4(
        sheet + SHEETS as f32 * cloud as f32,
        n.dot(q).abs(),
        side.w,
        step(0.03, 0.22, open),
    );
}

/// Sheets of a cloud.
pub const SHEETS: u32 = 6;

#[spirv(fragment)]
#[allow(clippy::too_many_arguments)]
pub fn cloud_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 5)] colours: &Flat,
    #[spirv(descriptor_set = 0, binding = 6)] wrap: &Sampler,
    #[spirv(descriptor_set = 0, binding = 7)] smp: &Sampler,
    place: Vec4,
    more: Vec4,
    out: &mut Vec4,
) {
    let (x, v, tall, away) = (place.x, place.y, place.z, place.w);
    let open = before(look, at, away) * look.shown.z * step(30.0, 90.0, look.disc.z) * more.w;
    // The last part of a path is empty.
    if open <= 0.0 || more.z < 3.0 {
        spirv_std::arch::kill();
    }
    let y = v * tall;
    let (scale, t) = (look.star.y, look.when.x);
    let id = more.x * 7.31;
    let look_at = |x: f32, y: f32, z: f32| four(volume, wrap, vec3(x, y, z));
    // Threads that hang and stream, each sheet's at a slant of its own, in a
    // body with holes, thin at its feet and with a ragged roof.
    let slant = 1.1 * hash((more.x + 0.5) as i32, 7, 3) - 0.25;
    let bend = slant * y + 8.0 * look_at(x / 34.0, y / 22.0 - 0.02 * t, id).x
        + 2.2 * look_at(x / 9.0, y / 8.0 - 0.03 * t, id + 2.0).y;
    let px = look.size.w * away / scale;
    let (w, coarse) = sizes(1.2 * px, 0.8);
    let hair = |w: f32| {
        look_at((x + bend) / (2.1 * w), y / 15.0 + 0.10 * t, id + 3.0).x
            + 0.6 * look_at((x + bend) / w, y / 9.0 + 0.16 * t, id).y
    };
    let mut thread = hair(w) * (1.0 - coarse);
    if coarse > 0.0 {
        thread += hair(2.0 * w) * coarse;
    }
    thread /= (coarse * coarse + (1.0 - coarse) * (1.0 - coarse)).sqrt();
    let a = look_at((x + bend) / 17.0, y / 21.0 - 0.012 * t, id);
    let b = look_at((x + bend) / 8.3, y / 10.0 - 0.02 * t, id + 5.0);
    let body = 0.55 * a.z + 0.30 * b.w;
    let roof = 0.62 + 0.36 * look_at(x / 16.0, 0.03 * t, id + 9.0).x;
    let shape = step(0.0, 0.30, v) * (1.0 - step(roof - 0.22, roof + 0.12, v));
    let arch = look_at(x / 11.0, 0.02 * t, id + 1.0).y;
    let feet = 0.5 * step(0.15, 0.6, arch) * (1.0 - step(0.25, 0.55, v));
    let dense = step(-0.22, 0.45, body + 0.12) * shape + feet;
    let dense = dense * (0.55 + 0.75 * thread).max(0.0);
    // It thins out where the path ends.
    let dense = dense * step(3.0, 16.0, more.z);
    let deep = 1.0 - (-0.62 * dense).exp();
    let seen = deep * open;
    // Its own light: that of the star, scattered. A little more at the threads,
    // and shown brighter beside the star, where nothing outshines it.
    let grain = 1.0 + 0.03 * (hash(at.x as i32, at.y as i32, 5) - 0.5);
    let s = sight(look, at);
    let beside = step(look.star.x - 9.0 * scale, look.star.x + 3.0 * scale, s.miss);
    let heat = mix(0.66, 0.84, beside) + mix(0.10, 0.08, beside) * within(0.5 + 0.5 * thread);
    let colour = light(look, heat, colours, smp) * (look.shown.x * grain);
    // Before the star it takes away blue and green light first.
    let red = vec3(1.35, 0.80, 0.25);
    let colour = colour * red.lerp(Vec3::ONE, beside);
    // From above the painted thread below stands for most of it.
    let seen = seen * mix(1.0, 0.55, more.y * more.y);
    *out = (colour * seen).extend(seen);
}
