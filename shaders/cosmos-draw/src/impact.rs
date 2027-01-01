//! Decoration: what flies off where two moons, or a moon and the planet, touch.
//!
//! Every piece is a function of the impact, its own number and the simulated time
//! since: [`fly_cs`] works out all of them anew for each picture, on orbits about the
//! planet, or about the merged moon if they are too slow to leave it. Nothing is
//! stepped and nothing moves the tracers, so a pause, a replay and a way back in time
//! show the same picture.
//!
//! Passes, in this order (`cosmos-viewer/src/impact.rs`):
//!
//! 1. [`fly_cs`]: where the pieces are, how large, how hot.
//! 2. `shade_*`: how much dust lies before each depth as the Sun sees it, in four
//!    depths, one tile for each impact. This is the cloud's shadow on itself and on
//!    the ring.
//! 3. `solid_*`: the planet and the moons as depth, for the smaller picture of 4.
//! 4. `cloud_*`: the dust added up, light times depth and depth, that behind the ring
//!    and that before it each in its own picture. Adding knows no order.
//! 5. In the scene: `veil_fs` lays both over it, `lit_*` and `glow_*` are the light of
//!    the hit on the ring, the planet and the moons, `drop_*` the molten pieces that
//!    can be told apart, and `flash_*` the glare.
//!
//! In space there is no smoke. After some seconds the cloud of 4 has given its light to
//! `grain_*`: the same pieces, each on the same path, as single grains in the Sun.
//!
//! Lengths and speeds are the ring's: G = 1, planet = 1.

use crate::{hash, noise, quad_corner, smoothstep};
use spirv_std::arch::kill;
use spirv_std::glam::{vec2, vec3, vec4, Mat4, UVec3, Vec2, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::{Image, Sampler};

type Flat = Image!(2D, type = f32, sampled);

const TAU: f32 = 6.283_185_3;
/// Most impacts drawn at once, and most balls that hide and are lit.
pub const HITS: usize = 4;
pub const BALLS: usize = 9;
/// Vectors of one piece.
const PIECE: u32 = 3;

/// One impact. Mirrored on the host (`Hit`).
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Hit {
    /// Where they touched; time since.
    pub at: Vec4,
    /// How the common centre of mass moves; a number of its own.
    pub flow: Vec4,
    /// From the survivor to the other; radians between that and the curtain.
    pub normal: Vec4,
    /// Way of the one that ended against the other; how fast.
    pub way: Vec4,
    /// Middle of the body that is left, when they touched; its radius.
    pub body: Vec4,
    /// The same now; its mass.
    pub now: Vec4,
    /// Share that flies on both ways as in a graze, share of the mass that came with the
    /// one that ended, how hot (0 to 1), size of what is thrown up.
    pub shape: Vec4,
    /// How much dust, how much is left of it, 1 on the planet, time in which it cools.
    pub much: Vec4,
    /// Its light: where from; how large that is.
    pub lamp: Vec4,
    /// Colour times strength; 0.
    pub shine: Vec4,
    /// Middle and half width of what its shadow map holds.
    pub hull: Vec4,
    /// How much of the matter is still a soft cloud, how much of the rest is there as single
    /// grains, how far its light and shadow reach on the ring; 0.
    pub rest: Vec4,
}

/// Mirrored on the host (`Scene`).
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Scene {
    pub view_proj: Mat4,
    /// Right and up on the image. w: tangent of half the field of view that way.
    pub right: Vec4,
    pub up: Vec4,
    /// The camera; pixels of the cloud's picture for a length of 1 at distance 1.
    pub eye: Vec4,
    /// Towards the Sun; how many impacts.
    pub sun: Vec4,
    /// Pixels of the whole picture; pieces of dust and single ones of each impact.
    pub size: Vec4,
    /// From where to where the ring reaches; pixels of the cloud's picture.
    pub ring: Vec4,
    /// Colour of the dust; how much wider a piece is because there are fewer of them.
    pub dust: Vec4,
    pub hits: [Hit; HITS],
    /// Middle and radius. The first is the planet; 0 for none.
    pub balls: [Vec4; BALLS],
    /// Its colour.
    pub paint: [Vec4; BALLS],
}

// ------------------------------------------------------------------- motion

include!("orbit.rs");

// ------------------------------------------------------------------- pieces

/// Even over [0, 1) for one number after another.
fn even(i: u32, by: u32, from: f32) -> f32 {
    let x = i.wrapping_mul(by).wrapping_add((from * 4.0e9) as u32);
    (x >> 8) as f32 / 16_777_216.0
}

fn across(n: Vec3) -> Vec3 {
    let a = if n.z.abs() < 0.8 { Vec3::Z } else { Vec3::X };
    n.cross(a).normalize()
}

fn within(x: f32) -> f32 {
    x.max(0.0).min(1.0)
}

/// What something at `t` thousand kelvin shines like. The colour is that of a hot body;
/// how much brighter the hotter is is held back, or a screen could show only one of them.
fn heat(t: f32) -> Vec3 {
    if t < 0.75 {
        return Vec3::ZERO;
    }
    let one = |c: f32, k: f32| k * (c * (1.0 / 3.0 - 1.0 / t)).exp();
    let c = vec3(one(23.6, 1.0), one(26.2, 0.70), one(30.9, 0.34));
    let most = c.x.max(c.y).max(c.z);
    let x = t / 3.0;
    let bright = 2.0 * x * x * x.sqrt();
    c * (bright / (1.0 + bright / 3.5) * smoothstep(0.80, 1.45, t) / most)
}

/// Light that comes through so much dust, some of it from grain to grain.
fn through(depth: f32) -> f32 {
    0.80 * (-depth).exp() + 0.20 * (-0.22 * depth).exp()
}

/// The same in the powder of ice that does not glow. Its grains take next to no light away and
/// throw most of it ahead, so what comes through falls as one over the depth, as in a cloud.
fn through_ice(depth: f32) -> f32 {
    0.45 * (-depth).exp() + 0.55 / (1.0 + 0.11 * depth)
}

/// How much sunlight gets past one ball to `p`.
fn past_ball(sun: Vec3, p: Vec3, middle: Vec3, radius: f32, soft: f32) -> f32 {
    let to = p - middle;
    let along = to.dot(sun);
    if along >= 0.0 || radius <= 0.0 {
        return 1.0;
    }
    let off = (to - sun * along).length() / radius;
    smoothstep(1.0 - soft, 1.0 + soft, off)
}

struct Start {
    /// From where, and how fast against the common centre of mass.
    from: Vec3,
    push: Vec3,
    /// Of the jet.
    thin: bool,
    /// When it leaves, how hot, and how much of it there is.
    late: f32,
    hot: f32,
    much: f32,
}

/// How piece `i` begins. `single`: one of those that can be told apart.
fn start(hit: Hit, i: u32, single: bool) -> Start {
    let seed = hit.flow.w as i32;
    let lot = if single { 77 } else { 0 };
    let die = |k: i32| hash(i as i32, k + lot, seed);
    let n = hit.normal.truncate();
    let way = hit.way.truncate();
    let speed = hit.way.w;
    let size = hit.shape.w;
    let e1 = across(n);
    let e2 = n.cross(e1);
    let u1 = even(i, 3_242_174_889, hash(seed, 4, lot));
    let u2 = even(i, 2_447_445_414, hash(seed, 5, lot));
    let bell = die(1) + die(2) + die(3) - 1.5;
    let side = way - n * way.dot(n);
    // Where the ground is: on the moon that is left, on the side that was hit.
    let ground = |aside: Vec3| {
        let radius = hit.body.w;
        if radius > 0.0 {
            hit.body.truncate() + (n * radius + aside).normalize() * radius
        } else {
            hit.at.truncate() + aside
        }
    };
    let sort = die(4);
    if sort < 0.85 * hit.shape.x {
        // Torn off and flying on: what each of the two lost, drawn out from the body
        // that is left to where it would be without the hit.
        let lost = die(5) < 0.62;
        let own = if lost {
            1.0 - hit.shape.y
        } else {
            -hit.shape.y
        };
        let keep = 0.12 + 0.95 * u2.sqrt();
        let which = if lost { 3.0 } else { 9.0 };
        let knots = noise(vec3(keep * 9.0, which, seed as f32));
        let fine = noise(vec3(keep * 31.0, which + 2.0, seed as f32));
        let bend = vec3(
            noise(vec3(keep * 4.0, 1.5, seed as f32 + 0.5)) - 0.5,
            noise(vec3(keep * 4.0, 7.5, seed as f32 + 0.5)) - 0.5,
            noise(vec3(keep * 4.0, 13.5, seed as f32 + 0.5)) - 0.5,
        );
        let a = TAU * u1;
        let wide = 0.6 * (-(1.0 - 0.98 * die(6)).ln()).sqrt() * (0.5 + 0.8 * keep);
        let off = (e1 * a.cos() + e2 * a.sin()) * wide;
        let push = way * (own * keep) + off * 0.13 + bend * (0.16 * keep);
        return Start {
            from: ground(off * (0.55 * size)),
            push: push * speed,
            thin: false,
            late: 0.0,
            hot: hit.shape.z * (0.35 + 0.75 * fine) * (1.0 - 0.35 * keep),
            much: 0.4 + 1.8 * knots * knots,
        };
    }
    let a = TAU * u1;
    let (s, c) = (a.sin(), a.cos());
    let out = e1 * c + e2 * s;
    let ring = vec3(c, s, 0.0);
    if sort > 0.94 && !single {
        // The jet: squeezed out between the two before anything else moves.
        let v = 0.95 + 1.35 * die(6);
        let rays = 0.45 * noise(ring * 4.0 + Vec3::splat(seed as f32 + 0.3))
            + 0.55 * noise(ring * 24.0 + Vec3::splat(seed as f32 + 0.3));
        let lean = hit.normal.w + 0.30 + 0.05 * bell;
        let dir = n * lean.cos() + out * lean.sin();
        return Start {
            from: ground(out * (0.05 * size)),
            push: dir * (v * speed) + side * (0.4 * speed),
            thin: true,
            late: 0.0,
            hot: 1.15 * hit.shape.z,
            much: 1.6 * (9.0 * (rays - 0.62)).exp(),
        };
    }
    // The curtain. What lies farther out leaves later and more slowly.
    let far = if single {
        0.18 + 0.57 * u2 * u2
    } else {
        0.18 + 1.0 * u2
    };
    let v = 0.80 * (-1.55 * (far / 0.25).ln()).exp() * (0.86 + 0.28 * die(7));
    let long = v.ln();
    let grain = seed as f32 + 0.7;
    // Rays: some ways get more, and pieces of a way lag behind.
    let broad = noise(ring * 2.2 + vec3(0.0, 0.0, grain));
    let rays = noise(ring * 7.0 + vec3(0.0, 0.0, grain + long * 0.8));
    let hair = noise(ring * 21.0 + vec3(0.0, 0.0, grain + long * 2.1));
    let rays = 0.30 * broad + 0.42 * rays + 0.28 * hair;
    let loose = 0.10 + 0.13 * (1.0 - within(v));
    let lean = hit.normal.w + 0.36 * (broad - 0.5) + 0.30 * (hair - 0.5) + loose * bell;
    let dir = n * lean.cos() + out * lean.sin();
    let down = out.dot(side);
    let pace = v * (0.80 + 0.45 * rays) * (1.0 + 0.35 * down);
    // Between two moons all of it is molten; of the ground only the middle.
    let least = if hit.much.z > 0.5 { 0.15 } else { 0.55 };
    let melt = least + (1.0 - least) * smoothstep(0.10, 0.60, v);
    let push = (dir * pace + side * (0.30 * (1.0 - hit.shape.y))) * speed;
    let late = 0.30 * far * size / (v * speed);
    Start {
        // As if it had been on its way from the start: so it goes along with the rest.
        from: ground(out * (far * size)) - push * late,
        push,
        thin: false,
        late,
        hot: hit.shape.z * melt * (0.55 + 0.75 * hair),
        much: (4.4 * (rays - 0.42)).exp() * (1.0 + 0.7 * down).max(0.1),
    }
}

/// Piece `id.x`, counted through all impacts, those of dust first.
#[spirv(compute(threads(64), entry_point_name = "fly_cs"))]
pub fn fly_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] pieces: &mut [Vec4],
) {
    let (dust, single) = (scene.size.z as u32, scene.size.w as u32);
    let each = dust + single;
    let which = id.x / each;
    if which >= scene.sun.w as u32 || which >= HITS as u32 {
        return;
    }
    let i = id.x - which * each;
    let hit = scene.hits[which as usize];
    let is_single = i >= dust;
    let k = if is_single { i - dust } else { i };
    let s = start(hit, k, is_single);
    let out = (id.x * PIECE) as usize;
    let t = hit.at.w;
    let on_planet = hit.much.z > 0.5;
    let planet = scene.balls[0];
    let mut gone = t < s.late || hit.much.y <= 0.0;

    // Too slow to leave the moon: about that, which goes on its own way.
    let mut v = Vec3::ZERO;
    let near = s.from - hit.body.truncate();
    let high = near.length().max(hit.body.w);
    // What of its speed is left once it has got away from there.
    let free = 1.0 - 2.0 * hit.now.w / (s.push.dot(s.push) * high).max(1e-12);
    let held = !on_planet && free < 0.04;
    let p = if held {
        gone = gone || t > falls_after(hit.now.w, near, s.push, hit.body.w);
        hit.now.truncate() + drift(hit.now.w, near, s.push, t, &mut v)
    } else {
        let push = if on_planet { s.push } else { s.push * free.max(0.0).sqrt() };
        let whole = hit.flow.truncate() + push;
        gone = gone || t > falls_after(1.0, s.from, whole, planet.w);
        let p = drift(1.0, s.from, whole, t, &mut v);
        v -= hit.flow.truncate();
        p
    };
    if gone {
        pieces[out] = Vec4::ZERO;
        pieces[out + 1] = Vec4::ZERO;
        pieces[out + 2] = Vec4::ZERO;
        return;
    }

    let die = |k: i32| hash(i as i32, k, 31 + hit.flow.w as i32);
    // It cools: small ones at once, large ones slowly.
    // and what stays dense, near its foot, keeps its heat.
    let dense = 1.0 - within(s.push.length() / hit.way.w);
    let slow = if is_single {
        0.8 + 4.0 * die(1) * die(1)
    } else {
        0.4 + 0.9 * die(1) + 2.0 * dense * dense
    };
    let kelvin = (1.2 + 3.1 * s.hot) * (-0.6 * (1.0 + t / (hit.much.w * slow)).ln()).exp();
    let mut own = heat(kelvin) * within(s.hot * 3.0);
    // The light of the whole on its own dust.
    let from = p - hit.lamp.truncate();
    let near = from.dot(from) + hit.lamp.w * hit.lamp.w;
    let sun = scene.sun.truncate();
    let mut sunny = past_ball(sun, p, planet.truncate(), planet.w, 0.04);
    if !on_planet {
        sunny *= past_ball(sun, p, hit.now.truncate(), hit.body.w, 0.12);
    }
    let size = hit.shape.w;
    if is_single {
        let rank = die(2) * die(2) * die(2) * die(2);
        let lit = scene.dust.truncate() * (0.22 * sunny);
        let light = own * (0.35 + 1.2 * rank) + lit;
        let streak = v * (0.050 * size / v.length().max(hit.way.w).max(1e-3));
        pieces[out] = p.extend((0.003 + 0.014 * rank) * size);
        pieces[out + 1] = streak.extend(hit.much.y * (0.10 + 0.65 * rank));
        pieces[out + 2] = light.extend(if hidden(scene, p) { 0.0 } else { 1.0 });
        return;
    }
    // Hottest where it comes from.
    let front = 0.45 * size + 0.55 * hit.way.w * t;
    own *= 0.20 + 1.25 * (-from.dot(from) / (front * front)).exp();
    let lit = 0.30 / near;
    let lit = lit / (1.0 + 0.7 * lit * hit.shine.x);
    own += scene.dust.truncate() * hit.shine.truncate() * lit;
    // A lump of matter that spreads as fast as its neighbours fly apart.
    let away = p - if on_planet { hit.at.truncate() } else { hit.now.truncate() };
    let gone_by = away.length().min(s.push.length() * t * 2.0);
    let wide = (0.022 * size + if s.thin { 0.034 } else { 0.042 } * gone_by) * scene.dust.w;
    let long = away.normalize() * (gone_by * if s.thin { 0.18 } else if held { 0.03 } else { 0.08 });
    let reach = (wide * wide + long.dot(long)).sqrt();
    // Thin at its front, and in the first moment it is light more than matter.
    let ahead = (s.push.length() / hit.way.w - 0.7).max(0.0);
    let thin = (-2.2 * ahead).exp() * (t + 0.004) / (t + 0.030);
    let much = hit.much.x * s.much * thin / (1.12 * wide * reach) * hit.much.y;
    // Where it comes out of the ground it has no edge.
    let above = if on_planet {
        p.length() - planet.w
    } else {
        (p - hit.now.truncate()).length() - hit.body.w
    };
    let much = much * smoothstep(-0.5 * wide, 1.5 * wide, above);
    pieces[out] = p.extend(wide);
    pieces[out + 1] = long.extend(much);
    // As a grain: how bright it is among the others, how many are left, and nothing where
    // neither the moon nor the planet alone says how it flies.
    let mut grain = 0.0;
    if hit.rest.x < 1.0 {
        let lone = die(5) * die(5) * die(5);
        let there = 1.0 - smoothstep(hit.rest.y - 0.12, hit.rest.y + 0.12, die(6));
        grain = (0.25 + 3.2 * lone) * there;
        if !on_planet && die(7) > smoothstep(0.05, 0.75, free) + smoothstep(-0.9, -3.0, free) {
            grain = 0.0;
        }
        if grain > 0.0 && hidden(scene, p) {
            grain = 0.0;
        }
    }
    pieces[out + 2] = own.extend(0.98 * sunny + (grain * 100.0).floor());
}

// ----------------------------------------------------------------- pictures

/// A piece as a quad that faces `to` (towards what sees it), in the world. `corner` is 1
/// at its edge.
fn quad(p: Vec3, half: f32, long: Vec3, to: Vec3, side: Vec3, corner: Vec2) -> Vec3 {
    let seen = long - to * long.dot(to);
    let far = seen.length();
    let along = if far > half * 1e-3 { seen / far.max(1e-30) } else { side };
    let over = along.cross(to);
    p + along * (corner.x * (far * far + half * half).sqrt()) + over * (corner.y * half)
}

/// Which piece `instance` of a draw is and of which hit, if only each `step`th of the
/// first `all` of each hit is drawn.
fn piece_of(scene: &Scene, instance: u32, all: u32, step: u32) -> (u32, usize) {
    let own = all / step;
    let which = (instance / own).min(HITS as u32 - 1);
    let each = scene.size.z as u32 + scene.size.w as u32;
    (which * each + (instance - which * own) * step, which as usize)
}

/// How many pieces of a hit are drawn as a cloud.
fn soft_ones(scene: &Scene) -> u32 {
    scene.paint[0].w as u32
}

const SHADOW_STEP: u32 = 4;

#[spirv(vertex(entry_point_name = "shade_vs"))]
pub fn shade_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] pieces: &[Vec4],
    #[spirv(position)] out_pos: &mut Vec4,
    out_uv: &mut Vec2,
    #[spirv(flat)] out_much: &mut Vec4,
) {
    let (one, which) = piece_of(scene, instance, soft_ones(scene), SHADOW_STEP);
    let hull = scene.hits[which].hull;
    let at = (one * PIECE) as usize;
    let (a, b) = (pieces[at], pieces[at + 1]);
    let corner = quad_corner(vertex);
    *out_uv = corner;
    *out_pos = vec4(2.0, 2.0, 0.5, 1.0);
    *out_much = Vec4::ZERO;
    if a.w <= 0.0 {
        return;
    }
    let sun = scene.sun.truncate();
    let x = across(sun);
    let y = sun.cross(x);
    // Wider, as fewer of them stand for all.
    let wide = (a.w * 1.7).max(hull.w * (2.0 / 128.0));
    let long = b.truncate() * 1.7;
    let middle = a.truncate() - hull.truncate();
    let reach = (wide * wide + long.dot(long)).sqrt();
    // Whole pieces only: a tile must not spill into the next.
    let edge = hull.w * 0.98 - reach;
    if middle.dot(x).abs() > edge || middle.dot(y).abs() > edge {
        return;
    }
    let p = quad(middle, wide, long, sun, x, corner);
    let on = vec2(p.dot(x), p.dot(y)) / hull.w;
    let tile = vec2((which % 2) as f32, (which / 2) as f32);
    let on = (on + vec2(1.0, 1.0)) * 0.5 + tile;
    *out_pos = vec4(on.x - 1.0, 1.0 - on.y, 0.5, 1.0);
    let was = a.w * (a.w * a.w + b.truncate().dot(b.truncate())).sqrt();
    let soft = scene.hits[which].rest.x * scene.size.z / scene.paint[0].w;
    let much = b.w * soft * SHADOW_STEP as f32 * was / (wide * reach);
    // How deep it lies: 0 next to the Sun, 1 at the far end.
    let deep = 0.5 - 0.5 * middle.dot(sun) / hull.w;
    let part = |end: f32| within((end - deep) * 8.0 + 0.5) * much;
    *out_much = vec4(part(0.30), part(0.45), part(0.60), much);
}

#[spirv(fragment(entry_point_name = "shade_fs"))]
pub fn shade_fs(uv: Vec2, #[spirv(flat)] much: Vec4, out: &mut Vec4) {
    *out = much * (-2.8 * uv.dot(uv)).exp();
}

/// How much dust of impact `which` lies between `p` and the Sun.
fn shaded(scene: &Scene, which: u32, p: Vec3, shade: &Flat, smp: &Sampler) -> f32 {
    let hull = scene.hits[which as usize].hull;
    let sun = scene.sun.truncate();
    let x = across(sun);
    let y = sun.cross(x);
    let to = p - hull.truncate();
    let on = vec2(to.dot(x), to.dot(y)) / hull.w;
    if on.x.abs() > 0.98 || on.y.abs() > 0.98 {
        return 0.0;
    }
    let tile = vec2((which % 2) as f32, (which / 2) as f32);
    let on = ((on + vec2(1.0, 1.0)) * 0.5 + tile) * 0.5;
    let d: Vec4 = shade.sample_by_lod(*smp, on, 0.0);
    let deep = 0.5 - 0.5 * to.dot(sun) / hull.w;
    let step = |from: f32, to: f32| within((deep - from) / (to - from));
    // What lies before each of the four depths, and in between evenly.
    d.x * step(0.10, 0.30)
        + (d.y - d.x) * step(0.30, 0.45)
        + (d.z - d.y) * step(0.45, 0.60)
        + (d.w - d.z) * step(0.60, 0.90)
}

/// Whether the planet or a moon stands before `p`.
fn hidden(scene: &Scene, p: Vec3) -> bool {
    let dir = p - scene.eye.truncate();
    let mut before = false;
    let mut k = 0;
    while k < BALLS {
        let far = meets(scene, k, dir);
        before = before || (far > 0.0 && far < 0.9985);
        k += 1;
    }
    before
}

#[spirv(vertex(entry_point_name = "solid_vs"))]
pub fn solid_vs(#[spirv(vertex_index)] vertex: u32, #[spirv(position)] out_pos: &mut Vec4) {
    let x = if vertex == 1 { 3.0 } else { -1.0 };
    let y = if vertex == 2 { 3.0 } else { -1.0 };
    *out_pos = vec4(x, y, 0.0, 1.0);
}

/// Direction through a point of a picture of `size`, not normalised: 1 ahead.
fn ray(scene: &Scene, at: Vec4, size: Vec2) -> Vec3 {
    let (right, up) = (scene.right.truncate(), scene.up.truncate());
    let x = (2.0 * at.x / size.x - 1.0) * scene.right.w;
    let y = (1.0 - 2.0 * at.y / size.y) * scene.up.w;
    up.cross(right) + right * x + up * y
}

/// How far along `dir` the ray first meets ball `k`, or -1.
fn meets(scene: &Scene, k: usize, dir: Vec3) -> f32 {
    let ball = scene.balls[k];
    if ball.w <= 0.0 {
        return -1.0;
    }
    let to = ball.truncate() - scene.eye.truncate();
    let a = dir.dot(dir);
    let along = to.dot(dir) / a;
    let off = to - dir * along;
    let deep = (ball.w * ball.w - off.dot(off)) / a;
    if deep <= 0.0 {
        return -1.0;
    }
    along - deep.sqrt()
}

#[spirv(fragment(entry_point_name = "solid_fs", depth_replacing))]
pub fn solid_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(frag_depth)] out_depth: &mut f32,
) {
    let dir = ray(scene, at, vec2(scene.ring.z, scene.ring.w));
    let mut first = 1e9;
    let mut k = 0;
    while k < BALLS {
        let far = meets(scene, k, dir);
        if far > 0.0 && far < first {
            first = far;
        }
        k += 1;
    }
    let mut depth = 0.0;
    if first < 1e8 {
        let p = scene.eye.truncate() + dir * first;
        let clip = scene.view_proj * p.extend(1.0);
        depth = within(clip.z / clip.w);
    }
    *out_depth = depth;
}

/// Grains throw most light on ahead, and some back.
fn scattered(scene: &Scene, to: Vec3) -> f32 {
    let turn = -scene.sun.truncate().dot(to);
    let ahead = turn.max(0.0);
    0.62 + 0.30 * turn * turn + 1.1 * ahead * ahead * ahead * ahead
}

#[spirv(vertex(entry_point_name = "cloud_vs"))]
#[allow(clippy::too_many_arguments)]
pub fn cloud_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] pieces: &[Vec4],
    #[spirv(descriptor_set = 0, binding = 2)] shade: &Flat,
    #[spirv(descriptor_set = 0, binding = 3)] smp: &Sampler,
    #[spirv(position)] out_pos: &mut Vec4,
    out_uv: &mut Vec2,
    #[spirv(flat)] out_light: &mut Vec4,
    #[spirv(flat)] out_front: &mut f32,
) {
    let (one, which) = piece_of(scene, instance, soft_ones(scene), 1);
    let at = (one * PIECE) as usize;
    let (a, b, c) = (pieces[at], pieces[at + 1], pieces[at + 2]);
    let corner = quad_corner(vertex);
    *out_uv = corner;
    *out_pos = vec4(2.0, 2.0, 0.5, 1.0);
    *out_light = Vec4::ZERO;
    *out_front = 1.0;
    if a.w <= 0.0 || b.w <= 0.0 {
        return;
    }
    let (p, eye) = (a.truncate(), scene.eye.truncate());
    let away = (p - eye).length();
    let to = (eye - p) / away;
    // At least a pixel wide, and as much of it as before.
    let half = a.w.max(0.9 * away / scene.eye.w);
    // Close to the eye it fades: one lump must not cover the picture.
    let close = smoothstep(1.0, 4.0, away / half);
    if close <= 0.0 {
        return;
    }
    let world = quad(p, half, b.truncate(), to, scene.right.truncate(), corner);
    *out_pos = scene.view_proj * world.extend(1.0);
    let long = b.truncate().length();
    let area = |w: f32| w * (w * w + long * long).sqrt();
    let soft = scene.hits[which].rest.x * scene.size.z / scene.paint[0].w;
    let much = b.w * area(a.w) / area(half) * close * soft;
    let dust = shaded(scene, which as u32, p, shade, smp);
    let cold = scene.hits[which].shape.z <= 0.0;
    let sun = if cold {
        (0.10 + 0.90 * c.w.fract()) * through_ice(dust) * scattered(scene, to)
    } else {
        c.w.fract() * through(dust) * scattered(scene, to) + 0.012
    };
    let light = c.truncate() + scene.dust.truncate() * (1.25 * sun);
    *out_light = (light * much).extend(much);
    // Before the ring as the eye sees it, or behind it.
    let r = vec2(p.x, p.y).length();
    let over = p.z * if eye.z < 0.0 { -1.0 } else { 1.0 };
    let beside = 1.0 - smoothstep(scene.ring.x - 0.01, scene.ring.x + 0.01, r)
        + smoothstep(scene.ring.y - 0.01, scene.ring.y + 0.01, r);
    // The simple grade lays all of it over the ring.
    let all = scene.paint[1].w;
    *out_front = within(0.5 + 0.7 * over / a.w + beside).max(all);
}

#[spirv(fragment(entry_point_name = "cloud_fs"))]
pub fn cloud_fs(
    uv: Vec2,
    #[spirv(flat)] light: Vec4,
    #[spirv(flat)] front: f32,
    #[spirv(location = 0)] out_behind: &mut Vec4,
    #[spirv(location = 1)] out_front: &mut Vec4,
) {
    let bell = ((-2.8 * uv.dot(uv)).exp() - 0.061).max(0.0) * 1.065;
    *out_behind = light * (bell * (1.0 - front));
    *out_front = light * (bell * front);
}

// ---------------------------------------------------------------- the scene

/// The dust over what is there: what of it lies behind is hidden by as much.
#[spirv(fragment(entry_point_name = "veil_fs"))]
pub fn veil_fs(
    uv: Vec2,
    #[spirv(descriptor_set = 0, binding = 1)] cloud: &Flat,
    #[spirv(descriptor_set = 0, binding = 3)] smp: &Sampler,
    out: &mut Vec4,
) {
    let c: Vec4 = cloud.sample_by_lod(*smp, uv, 0.0);
    if c.w <= 1e-4 {
        kill();
    }
    let hides = 1.0 - (-c.w).exp();
    *out = (c.truncate() * (hides / c.w)).extend(hides);
}

/// The same for what lies behind Saturn's own ring, which is there already: what the ring
/// covers shines through only a little.
#[spirv(fragment(entry_point_name = "under_fs"))]
pub fn under_fs(
    #[spirv(frag_coord)] at: Vec4,
    uv: Vec2,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(descriptor_set = 0, binding = 1)] cloud: &Flat,
    #[spirv(descriptor_set = 0, binding = 3)] smp: &Sampler,
    out: &mut Vec4,
) {
    let c: Vec4 = cloud.sample_by_lod(*smp, uv, 0.0);
    if c.w <= 1e-4 {
        kill();
    }
    let dir = ray(scene, at, vec2(scene.size.x, scene.size.y));
    let eye = scene.eye.truncate();
    let far = -eye.z / dir.z;
    let r = (eye + dir * far).length();
    let on = smoothstep(scene.ring.x - 0.004, scene.ring.x + 0.004, r)
        * (1.0 - smoothstep(scene.ring.y - 0.004, scene.ring.y + 0.004, r));
    let seen = if far > 0.0 { 1.0 - 0.75 * on } else { 1.0 };
    let hides = 1.0 - (-c.w).exp();
    *out = (c.truncate() * (hides / c.w)).extend(hides) * seen;
}

/// The part of the ring's plane that the light or shadow of one hit reaches.
#[spirv(vertex(entry_point_name = "lit_vs"))]
pub fn lit_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(position)] out_pos: &mut Vec4,
    #[spirv(flat)] out_which: &mut u32,
) {
    let which = instance.min(HITS as u32 - 1);
    let hit = scene.hits[which as usize];
    let corner = quad_corner(vertex);
    let edge = |x: f32| x.max(-scene.ring.y).min(scene.ring.y);
    let x = edge(hit.lamp.x + corner.x * hit.rest.z);
    let y = edge(hit.lamp.y + corner.y * hit.rest.z);
    *out_pos = scene.view_proj * vec4(x, y, 0.0, 1.0);
    *out_which = which;
}

/// What a hit's light and shadow make of the ring's own: it is multiplied by this.
#[spirv(fragment(entry_point_name = "lit_fs"))]
pub fn lit_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(flat)] which: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(descriptor_set = 0, binding = 1)] shade: &Flat,
    #[spirv(descriptor_set = 0, binding = 3)] smp: &Sampler,
    out: &mut Vec4,
) {
    let dir = ray(scene, at, vec2(scene.size.x, scene.size.y));
    let eye = scene.eye.truncate();
    let far = -eye.z / dir.z;
    let p = eye + dir * far;
    let r = p.length();
    if far <= 0.0 || r < scene.ring.x || r > scene.ring.y {
        kill();
    }
    let planet = meets(scene, 0, dir);
    if planet > 0.0 && planet < far {
        kill();
    }
    // Nor a moon that stands before the ring.
    let mut k = 1;
    while k < BALLS {
        let ball = meets(scene, k, dir);
        if ball > 0.0 && ball < far {
            kill();
        }
        k += 1;
    }
    let hit = scene.hits[which as usize];
    let to = p - hit.lamp.truncate();
    // It ends softly at the edge of what is drawn.
    let edge = 1.0 - smoothstep(0.6, 0.98, to.x.abs().max(to.y.abs()) / hit.rest.z);
    let mut own = hit.shine.truncate() * (0.8 * edge / (to.dot(to) + hit.lamp.w * hit.lamp.w));
    if planet > 0.0 {
        // What shines through the ring there is the planet.
        own *= 0.4;
    }
    let sun = 1.0 + (through(shaded(scene, which, p, shade, smp)) - 1.0) * edge;
    *out = (Vec3::splat(sun) + own).extend(1.0);
}

/// The part of the picture that ball `instance` fills.
#[spirv(vertex(entry_point_name = "glow_vs"))]
pub fn glow_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(position)] out_pos: &mut Vec4,
    #[spirv(flat)] out_which: &mut u32,
) {
    let which = instance.min(BALLS as u32 - 1);
    let ball = scene.balls[which as usize];
    let corner = quad_corner(vertex);
    let near = ball.w / (ball.truncate() - scene.eye.truncate()).length().max(1e-6);
    *out_which = which;
    // The most any hit gives it: too little to see is not drawn.
    let mut most = 0.0;
    let mut k = 0;
    while k < HITS {
        if (k as f32) < scene.sun.w {
            let (lamp, shine) = (scene.hits[k].lamp, scene.hits[k].shine);
            let far = ((lamp.truncate() - ball.truncate()).length() - ball.w).max(lamp.w);
            most += shine.x / (far * far);
        }
        k += 1;
    }
    *out_pos = if ball.w <= 0.0 || most < 0.004 {
        vec4(2.0, 2.0, 0.5, 1.0)
    } else if near > 0.7 {
        // Too close for a quad at its middle.
        vec4(corner.x, corner.y, 0.5, 1.0)
    } else {
        let half = ball.w * 1.05 / (1.0 - near * near).sqrt();
        let to = scene.right.truncate() * corner.x + scene.up.truncate() * corner.y;
        // Not wide enough aslant at the edge of a wide view, so a little more.
        scene.view_proj * (ball.truncate() + to * (half * (1.0 + near))).extend(1.0)
    };
}

/// The light of the hits on the planet and the moons.
#[spirv(fragment(entry_point_name = "glow_fs"))]
pub fn glow_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(flat)] own_ball: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    out: &mut Vec4,
) {
    let dir = ray(scene, at, vec2(scene.size.x, scene.size.y));
    let mut first = 1e9;
    let mut which = 0;
    let mut k = 0;
    while k < BALLS {
        let far = meets(scene, k, dir);
        if far > 0.0 && far < first {
            first = far;
            which = k;
        }
        k += 1;
    }
    if first > 1e8 || which != own_ball as usize {
        kill();
    }
    let ball = scene.balls[which];
    let p = scene.eye.truncate() + dir * first;
    let n = (p - ball.truncate()) / ball.w;
    let mut light = Vec3::ZERO;
    let mut k = 0;
    while k < HITS {
        if (k as f32) < scene.sun.w {
            let (lamp, shine) = (scene.hits[k].lamp, scene.hits[k].shine);
            let to = lamp.truncate() - p;
            let far = to.length().max(1e-5);
            // It is wide: it still reaches a little way round.
            let wrap = 0.5 * lamp.w / far.max(lamp.w).max(1e-6);
            let falls = within((n.dot(to) / far + wrap) / (1.0 + wrap));
            let own = falls / (far * far + lamp.w * lamp.w);
            // Next to it the camera sees white, not more.
            light += shine.truncate() * (own / (1.0 + 0.6 * own * shine.x));
        }
        k += 1;
    }
    *out = (light * scene.paint[which].truncate()).extend(0.0);
}

#[spirv(vertex(entry_point_name = "drop_vs"))]
pub fn drop_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] pieces: &[Vec4],
    #[spirv(position)] out_pos: &mut Vec4,
    out_uv: &mut Vec2,
    #[spirv(flat)] out_light: &mut Vec3,
) {
    let (dust, single) = (scene.size.z as u32, scene.size.w as u32);
    let which = instance / single;
    let at = ((which * (dust + single) + dust + instance - which * single) * PIECE) as usize;
    let (a, b, c) = (pieces[at], pieces[at + 1], pieces[at + 2]);
    let corner = quad_corner(vertex);
    *out_uv = corner;
    *out_pos = vec4(2.0, 2.0, 0.5, 1.0);
    *out_light = Vec3::ZERO;
    if a.w <= 0.0 || c.w < 0.5 {
        return;
    }
    let (p, eye) = (a.truncate(), scene.eye.truncate());
    let away = (p - eye).length();
    let to = (eye - p) / away;
    // A length of one pixel of the whole picture there.
    let pixel = away * 2.0 * scene.up.w / scene.size.y;
    let half = a.w.max(1.3 * pixel);
    let world = quad(p, half, b.truncate(), to, scene.right.truncate(), corner);
    *out_pos = scene.view_proj * world.extend(1.0);
    let small = a.w / half;
    *out_light = c.truncate() * (b.w * small * small.sqrt() * smoothstep(4.0, 12.0, away / half));
}

#[spirv(fragment(entry_point_name = "drop_fs"))]
pub fn drop_fs(uv: Vec2, #[spirv(flat)] light: Vec3, out: &mut Vec4) {
    let bell = ((-3.2 * uv.dot(uv)).exp() - 0.041).max(0.0);
    *out = (light * (1.8 * bell)).extend(0.0);
}

/// One grain of what was the cloud: a point as bright as its share of that was.
#[spirv(vertex(entry_point_name = "grain_vs"))]
pub fn grain_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] pieces: &[Vec4],
    #[spirv(position)] out_pos: &mut Vec4,
    out_uv: &mut Vec2,
    #[spirv(flat)] out_light: &mut Vec4,
) {
    let (one, which) = piece_of(scene, instance, scene.size.z as u32, 1);
    let at = (one * PIECE) as usize;
    let (a, b, c) = (pieces[at], pieces[at + 1], pieces[at + 2]);
    let corner = quad_corner(vertex);
    *out_uv = corner;
    *out_pos = vec4(2.0, 2.0, 0.5, 1.0);
    *out_light = Vec4::ZERO;
    let share = 0.01 * c.w.floor() * (1.0 - scene.hits[which].rest.x);
    if a.w <= 0.0 || share <= 0.0 {
        return;
    }
    let (p, eye) = (a.truncate(), scene.eye.truncate());
    let away = (p - eye).length();
    let to = (eye - p) / away;
    let half = 1.15 * away * 2.0 * scene.up.w / scene.size.y;
    let world = quad(p, half, Vec3::ZERO, to, scene.right.truncate(), corner);
    *out_pos = scene.view_proj * world.extend(1.0);
    let long = b.truncate();
    let all = b.w * 1.12 * a.w * (a.w * a.w + long.dot(long)).sqrt();
    let sun = 1.25 * c.w.fract() * scattered(scene, to);
    // How much of its point it fills. Where they lie close they hide one another, so that
    // a dense place is as bright as the matter is, and not brighter.
    let fills = share * all / (1.5 * half * half);
    let fills = fills / (1.0 + fills);
    *out_light = ((c.truncate() + scene.dust.truncate() * sun) * fills).extend(fills);
}

#[spirv(fragment(entry_point_name = "grain_fs"))]
pub fn grain_fs(uv: Vec2, #[spirv(flat)] light: Vec4, out: &mut Vec4) {
    *out = light * ((-3.2 * uv.dot(uv)).exp() - 0.041).max(0.0);
}

/// The glare of the flash in the camera.
#[spirv(vertex(entry_point_name = "flash_vs"))]
pub fn flash_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] scene: &Scene,
    #[spirv(position)] out_pos: &mut Vec4,
    out_uv: &mut Vec2,
    #[spirv(flat)] out_light: &mut Vec3,
) {
    let which = (instance as usize).min(HITS - 1);
    let (lamp, shine) = (scene.hits[which].lamp, scene.hits[which].shine);
    let size = scene.hits[which].shape.w;
    let corner = quad_corner(vertex);
    *out_uv = corner;
    let p = lamp.truncate();
    let to = (scene.eye.truncate() - p).normalize();
    let at = p + to * (3.0 * size);
    let light = shine.truncate() * (0.0022 / (size * size));
    // The weaker, the less far it is seen.
    let wide = 11.0 * size * (light.x * 4.0).sqrt().min(1.0);
    let world = quad(at, wide, Vec3::ZERO, to, scene.right.truncate(), corner);
    *out_pos = scene.view_proj * world.extend(1.0);
    *out_light = light;
}

#[spirv(fragment(entry_point_name = "flash_fs"))]
pub fn flash_fs(uv: Vec2, #[spirv(flat)] light: Vec3, out: &mut Vec4) {
    let r = uv.length();
    let edge = within(1.0 - r);
    *out = (light * (edge * edge / (0.004 + r * r) * 0.05)).extend(0.0);
}
