//! Surfaces: every piece at one as a soft ball, and from the sums of all of them the light
//! of each pixel.

use crate::bodies::{back, born, nearest, shone, turned_back, Body};
use crate::cells::past_edge;
use crate::fell::{comes_down, sky_and_dose, sky_over, sky_over_small, told, told_small};
use crate::noise::{cracks, craters, many, noise, smooth};
use crate::pieces::{risen, Seen, COARSE, FRONT};
use crate::{at, corner, glow, molten, past_ball, pixel, seen, sunlit, Cube, Flat, Look};
use spirv_std::arch::kill;
use spirv_std::glam::{vec2, vec3, vec4, IVec2, Vec2, Vec3, Vec4};
#[allow(unused_imports)]
use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// How near the front of thick matter is, for every pixel; once from the eye, once from the
/// Sun, for shadows.
#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn front_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] k: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] all: &[Seen],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] lists: &[u32],
    #[spirv(position)] out: &mut Vec4,
    out_uv: &mut Vec2,
    out_near: &mut Vec2,
    out_on: &mut Vec3,
    #[spirv(flat)] out_torn: &mut Vec4,
) {
    *out = vec4(2.0, 2.0, 0.0, 1.0);
    *out_uv = Vec2::ZERO;
    *out_near = Vec2::ZERO;
    *out_on = Vec3::ZERO;
    *out_torn = Vec4::ZERO;
    let one = at(all, at(lists, FRONT * (look.tables.w >> 1) + k));
    let s = seen(look, one.place.truncate());
    if s.z < 0.05 {
        return;
    }
    // Smaller than it is drawn: its thin rim must not hide what lies behind.
    // What begins to fly by itself hides less and less.
    let wide = one.place.w * 0.88 * (1.0 - 0.85 * smooth(0.1, 0.6, one.out.w));
    let c = corner(vertex) * (0.78 * wide).max(0.5 * pixel(look) * s.z);
    *out = vec4(
        (s.x + c.x) / look.right.w,
        (s.y + c.y) / look.up.w,
        0.5 * s.z,
        s.z,
    );
    *out_uv = corner(vertex);
    *out_near = vec2(s.z, 0.6 * wide);
    // A broken piece has a broken front: the glowing cloud ends at it, and behind a round one
    // it had a round hole. (The run has the larger world in its middle.)
    let ragged = if look.inside.z > 0.5 && look.home[2].w > 0.0 {
        flies(look, one.place.truncate().length(), one.heat.x)
    } else {
        0.0
    };
    // As far out as in `puff_vs`.
    let on = corner(vertex) * (0.78 * wide / one.place.w.max(1e-9));
    *out_on = (look.right.truncate() * on.x + look.up.truncate() * on.y) * OFTEN;
    *out_torn = seeds(one.made.z).extend(ragged);
}

/// How often the outline of cool rock that flies bends.
const OFTEN: f32 = 2.6;

/// Numbers of its own for each piece.
fn seeds(number: f32) -> Vec3 {
    vec3(
        number * 0.37 % 61.0,
        number * 0.73 % 53.0,
        number * 0.11 % 47.0,
    )
}

/// Cool rock that flies is broken, also where a few pieces keep together: smooth dark balls
/// before the melt look like holes in it.
fn flies(look: &Look, high: f32, kelvin: f32) -> f32 {
    0.9 * smooth(1.14, 1.24, high)
        * smooth(2.4, 2.0, kelvin)
        * smooth(0.05, 0.15, 24.0 * look.home[2].w)
}

/// A smooth one, for moons of ice (`ice.rs`).
#[spirv(fragment)]
pub fn front_fs(uv: Vec2, near: Vec2, out: &mut Vec4) {
    let q = 1.0 - uv.dot(uv);
    if q < 0.0 {
        kill();
    }
    *out = Vec4::splat(1.0 / (near.x - near.y * q.sqrt()));
}

#[spirv(fragment)]
pub fn broken_front_fs(uv: Vec2, near: Vec2, on: Vec3, #[spirv(flat)] torn: Vec4, out: &mut Vec4) {
    let mut q = 1.0 - uv.dot(uv);
    if torn.w > 0.02 {
        // The same outline as in `puff_fs`.
        let rough = many(on + torn.truncate(), 3).w;
        q -= torn.w * (0.15 + 2.8 * rough);
        q = q.min(1.0 - uv.dot(uv));
    }
    if q < 0.0 {
        kill();
    }
    *out = Vec4::splat(1.0 / (near.x - near.y * q.sqrt()));
}

/// What holds back less light than this is left out: several lie over each other anywhere.
const FAINT: f32 = 1e-3;

/// The first vertex says which list: 6 for the pieces that need every pixel, 12 for the
/// others.
#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn puff_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] k: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] all: &[Seen],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] lists: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] dye: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] bodies: &[Body; 2],
    #[spirv(position)] out: &mut Vec4,
    out_uv: &mut Vec2,
    #[spirv(flat)] out_faces: &mut Vec4,
    #[spirv(flat)] out_dye: &mut Vec4,
    #[spirv(flat)] out_heat: &mut Vec4,
    #[spirv(flat)] out_deep: &mut Vec4,
    #[spirv(flat)] out_torn: &mut Vec4,
    #[spirv(flat)] out_flow: &mut Vec4,
) {
    let list = vertex / 6;
    let one = at(all, at(lists, list * (look.tables.w >> 1) + k));
    let s = seen(look, one.place.truncate());
    let own = one.place.w;
    let px = pixel(look) * s.z;
    let wide = (own * own + 0.5 * px * px).sqrt();
    let q = corner(vertex % 6) * 1.7;
    // Hot matter that is on its way out is drawn along the way it goes, the longer the faster:
    // so the first jets stand out where the run has them, and slow melt stays round
    // (research/notes/first-contact.md).
    let v = (one.speed - bodies[0].speed).truncate();
    let on = vec2(v.dot(look.right.truncate()), v.dot(look.up.truncate()));
    let fast = on.length();
    let flows = if look.inside.z > 0.5 && look.home[2].w > 0.0 {
        smooth(0.35, 1.3, fast)
            * smooth(1.9, 2.5, one.heat.x)
            * smooth(0.002, 0.012, 24.0 * look.home[2].w)
            * smooth(1.3, 0.6, 24.0 * look.home[2].w)
    } else {
        0.0
    };
    let on = if flows > 0.0 {
        on * (1.0 / fast.max(1e-6))
    } else {
        vec2(1.0, 0.0)
    };
    let (long, thin) = (1.0 + 0.9 * flows, 1.0 - 0.28 * flows);
    let c = on * (q.x * long) + vec2(-on.y, on.x) * (q.y * thin);
    *out = vec4(
        (s.x + c.x * wide) / look.right.w,
        (s.y + c.y * wide) / look.up.w,
        0.5 * s.z,
        s.z,
    );
    *out_uv = q;
    *out_flow = vec4(on.x, on.y, flows, 0.0);
    let mut part = 1.0 - one.out.w;
    let b = bodies[0].place;
    if look.inside.z > 0.5 && b.w > 0.0 {
        // Cold ground that a wave has lifted a little is no ball in the Sun: it is gravel and
        // dust, and what lies below is seen.
        let high = (one.place.truncate() - b.truncate()).length() / b.w;
        let cold =
            smooth(2.15, 1.95, crate::fell::let_go(look, &one)) * (1.0 - smooth(1.12, 1.20, high));
        part *= 1.0 - cold * smooth(0.02, 0.20, one.out.w);
    }
    let mut faces = one.out.truncate();
    let mut lies = 0.0;
    if look.inside.z > 0.5 && b.w > 0.0 {
        // Nor does each such piece have a side of its own: it faces up, as the ground does, or
        // some would stand in the Sun in the middle of the night.
        let up = one.place.truncate() - b.truncate();
        let high = up.length() / b.w;
        // Just below the top it is warmer, and that is seen where the top is loose.
        lies = smooth(3.0, 2.5, crate::fell::let_go(look, &one))
            * (1.0 - smooth(1.12, 1.20, high))
            * smooth(0.78, 0.86, high);
        faces = faces.lerp(up * (1.0 / up.length().max(1e-6)), lies);
    }
    *out_faces = faces.extend(one.made.y * part * own * own / (wide * wide));
    // Not where it was at first but how far from there it has come, as seen from its body,
    // which may turn: that changes little from one piece to the next, and what is painted
    // on them stays sharp.
    let x = risen(look, &one);
    let first = at(dye, one.made.z as u32);
    let (mut k, _) = nearest(bodies, x);
    if look.inside.z > 0.5 {
        k = born(bodies, first);
    }
    let body = if k == 0 { bodies[0] } else { bodies[1] };
    *out_dye = (first.truncate() - back(&body, x)).extend(seen(look, x).z - look.how.w);
    let kelvin = if look.inside.z > 0.5 && k == 0 {
        crate::fell::let_go(look, &one)
    } else {
        one.heat.x
    };
    *out_heat = vec4(kelvin, one.made.x, one.heat.z, one.heat.w);
    let sure = one.out.truncate().length().min(1.0);
    *out_deep = vec4(
        s.z,
        own,
        if list == COARSE { 4.0 } else { 1.0 },
        (1.0 - sure) * (1.0 - lies),
    );
    let flies = if look.inside.z > 0.5 && b.w > 0.0 && look.home[2].w > 0.0 {
        let high = (one.place.truncate() - b.truncate()).length() / b.w;
        flies(look, high, kelvin)
    } else {
        0.0
    };
    // The outline of one that is about to fly by itself, and how ragged it is.
    let own = seeds(one.made.z);
    *out_torn = vec4(
        own.x,
        own.y,
        own.z,
        if look.inside.z > 0.5 {
            // (One that has neighbours on no side, or on all of them, is no smooth ball either.)
            let single = smooth(0.75, 0.35, sure) * smooth(0.0, 0.03, 24.0 * look.home[2].w);
            smooth(0.02, 0.35, one.out.w)
                .max(smooth(1.04, 1.35, one.speed.w / look.lumps.y))
                .max(single)
                .max(flies)
                * (1.0 - lies)
        } else {
            0.0
        },
    );
}

/// Where the smaller world is kept beside the larger one (`dyed` in scene.rs).
const ASIDE: Vec3 = vec3(7.0, 3.0, -5.0);

/// Adds up which way the surface faces, where in its world the matter was at first, and how
/// hot it is, each times how much light the piece holds back.
#[spirv(fragment)]
#[allow(clippy::too_many_arguments)]
pub fn puff_fs(
    #[spirv(frag_coord)] frag: Vec4,
    uv: Vec2,
    #[spirv(flat)] faces: Vec4,
    #[spirv(flat)] dye: Vec4,
    #[spirv(flat)] heat: Vec4,
    #[spirv(flat)] deep: Vec4,
    #[spirv(flat)] torn: Vec4,
    #[spirv(flat)] flow: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 1, binding = 0)] front: &Flat,
    out_faces: &mut Vec4,
    out_dye: &mut Vec4,
    out_heat: &mut Vec4,
) {
    let mut r2 = uv.dot(uv);
    // First what costs little: most of them lie behind others.
    let mut own = faces.w * smooth(2.8, 1.6, r2);
    let first: Vec4 = front.fetch(IVec2::new(
        (frag.x * deep.z) as i32,
        (frag.y * deep.z) as i32,
    ));
    if first.x > 0.0 {
        let behind = deep.x - 1.0 / first.x - 0.65 * deep.y;
        own *= (-1.5 * behind.max(0.0) / deep.y).exp();
    }
    if own * (-r2 / 0.6).exp() < FAINT {
        kill();
    }
    // From the way it flows to the right and up of the picture.
    let screen = vec2(flow.x * uv.x - flow.y * uv.y, flow.y * uv.x + flow.x * uv.y);
    let mut chip = Vec3::ZERO;
    if torn.w.max(flow.z) > 0.01 {
        // A broken stone and not a ball; and what flows is in strands.
        let on = look.right.truncate() * screen.x + look.up.truncate() * screen.y;
        let way = look.right.truncate() * flow.x + look.up.truncate() * flow.y;
        let on = on * (1.0 + 0.9 * flow.z) - way * (on.dot(way) * 1.55 * flow.z);
        let torn = torn.truncate().extend(torn.w.max(0.85 * flow.z));
        // No finer than a pixel.
        let px = deep.y / (pixel(look) * deep.x);
        let fine = if px > 12.0 {
            4
        } else if px > 6.0 {
            3
        } else {
            2
        };
        // Cold rock breaks at corners finer than itself, or it would be a dented ball.
        let often = 1.3 + (OFTEN - 1.3) * smooth(2.4, 2.0, heat.x) * torn.w;
        let rough = many(on * often + torn.truncate(), fine);
        // (Also where it ends, or all of them would end on a circle.)
        let end = r2 * (1.0 + 1.2 * rough.w) + 2.4 * rough.w + 0.25;
        own *= 1.0 - torn.w * (1.0 - smooth(2.1, 1.3, end));
        r2 = (r2 * (1.0 + 2.6 * torn.w * rough.w) + 1.5 * torn.w * rough.w).max(0.0);
        chip = rough.truncate() * (0.5 * torn.w);
    }
    // Never as far as the corners of its square.
    own *= (-r2 / 0.6).exp();
    if own < FAINT {
        kill();
    }
    // One of which nobody knows how it lies is a ball.
    let ball = look.right.truncate() * screen.x + look.up.truncate() * screen.y
        - look.ahead.truncate() * (1.0 - r2 / 2.9).max(0.0).sqrt();
    let n = faces.truncate() + ball * deep.w - chip;
    *out_faces = (n * own).extend(own);
    // How far the surface is, from what the eye looks at: numbers of 16 bits are too coarse
    // for the whole way.
    *out_dye = dye * own;
    *out_heat = heat * own;
}

/// Laid out as the maps are: every texel covers the same angle.
fn even(n: Vec3) -> Vec3 {
    let a = n.abs();
    let q = n * (1.0 / a.x.max(a.y).max(a.z).max(1e-9));
    vec3(q.x.atan(), q.y.atan(), q.z.atan()) * (4.0 / core::f32::consts::PI)
}

/// What the map of a world shows where matter was at first: `own`, from its middle. `wide`:
/// the width of a pixel there, in radians.
fn mapped(
    [x, y, z]: [Vec4; 3],
    colours: &Cube,
    clouds: &Cube,
    smp: &spirv_std::Sampler,
    own: Vec3,
    wide: f32,
    mu: f32,
    // How far its clouds have boiled away.
    cleared: f32,
) -> Vec3 {
    let n = vec3(
        own.dot(x.truncate()),
        own.dot(y.truncate()),
        own.dot(z.truncate()),
    );
    let at = even(n);
    let lod = (wide * y.w * core::f32::consts::FRAC_2_PI).max(1.0).log2();
    let c: Vec4 = colours.sample_by_lod(*smp, at, lod);
    let mut c = c.truncate();
    if z.w > 0.5 {
        let over: Vec4 = clouds.sample_by_lod(*smp, at, lod);
        // Thin ones go first.
        let over = ((over.x - cleared) * (1.0 / (1.0 - 0.6 * cleared)))
            .max(0.0)
            .min(1.0);
        c = c.lerp(Vec3::splat(0.95), over.powf(0.85));
        // As its globe: what is dark is darker on a film that is exposed for clouds.
        let y = c.dot(vec3(0.2126, 0.7152, 0.0722)).max(0.0);
        c *= y / (y + 0.055);
        // And the blue of its air.
        c += vec3(0.006, 0.012, 0.030) * (1.0 / (0.3 + mu));
    }
    c * x.w
}

/// Relief on surviving mapped rock. The crater field is illustrative, anchored
/// in the original body frame and filtered away at grazing angles and distance.
fn relief(b: &Body, own: Vec3, n: Vec3, wide: f32, intact: f32, colour: Vec3) -> (Vec3, Vec3) {
    let show = intact * smooth(0.045, 0.012, wide);
    let p = own * (1.0 / own.length().max(1e-6));
    let pits = craters(p * 6.5)
        + craters(p * 18.0 + Vec3::splat(2.3)) * (0.65 * smooth(0.019, 0.006, wide));
    let slope = crate::bodies::turned(b, pits.truncate());
    let normal = (n - (slope - n * slope.dot(n)) * (0.28 * show)).normalize();
    let value = colour.dot(vec3(0.2126, 0.7152, 0.0722));
    let rock = (0.53 + 1.1 * pits.w + 0.65 * (value - 0.14))
        .max(0.25)
        .min(1.2);
    (normal, colour * (1.0 + show * (rock - 1.0)))
}

#[test]
fn rock_relief_fades_without_changing_the_underlying_surface() {
    let body = Body {
        place: Vec4::ZERO,
        speed: Vec4::ZERO,
        spin: Vec4::ZERO,
        turned: Vec4::W,
    };
    let n = Vec3::Z;
    let c = Vec3::splat(0.15);
    for (width, intact) in [(0.06, 1.0), (0.001, 0.0)] {
        assert_eq!(relief(&body, n, n, width, intact, c), (n, c));
    }
    for k in 0..50 {
        let p = vec3(k as f32 * 0.02, 0.2, 1.0).normalize();
        let (normal, colour) = relief(&body, p, p, 0.005, 1.0, c);
        assert!((normal.length() - 1.0).abs() < 1e-5 && normal.dot(p) > 0.0);
        assert!(colour.x > 0.0 && colour.x <= 1.2 * c.x);
    }
}

/// The painted ground: its slope, how bright it is, and how high.
fn ground(own: Vec3, rough: f32, icy: f32) -> (Vec3, f32, f32) {
    let coarse = many(own * 2.6, 6);
    let fine = many(own * 23.0, 4);
    let pits = craters(own * 3.1) * 0.5 + craters(own * 8.3 + Vec3::splat(3.7)) * 0.5;
    let slope =
        coarse.truncate() * (0.16 * 2.6) + fine.truncate() * (0.012 * 23.0) + pits.truncate() * 0.9;
    let grain = 1.0 + (0.55 * coarse.w + 0.35 * fine.w + 0.5 * pits.w) * (1.0 - 0.6 * icy);
    (slope * (0.55 * rough * (1.0 - 0.75 * icy)), grain, coarse.w)
}

/// Clouds of rock over a world. Over the larger one they are where its pieces say that hot
/// debris lies, as hot as that is, and stand as high as its ground does; the winds of vapour
/// take what is left of the way round it. Once that is done they are a ball, all as hot as
/// each other, as the globe is that comes after.
#[allow(clippy::too_many_arguments)]
fn veil(
    look: &Look,
    b: &Body,
    map: &[Vec4],
    larger: bool,
    ray: Vec3,
    near: f32,
    light: &mut Vec3,
    held: &mut f32,
    over: &mut Vec3,
    landed: f32,
    // How much of what is seen here is cold ground of the other world.
    other: f32,
    // How much light the ground here throws back.
    bare: Vec3,
) {
    let wide = b.place.w;
    if wide <= 0.0 {
        return;
    }
    let from = look.eye.truncate() - b.place.truncate();
    let long = ray.length();
    let dir = ray * (1.0 / long);
    let along = -from.dot(dir);
    let miss = (from + dir * along).length();
    if along <= 0.0 || miss > (1.0 + molten::HALO) * wide {
        return;
    }
    let h = &look.home;
    // How much of what the pieces say still counts.
    let wild = if larger {
        1.0 - smooth(0.095, 0.165, h[2].w)
    } else {
        0.0
    };
    // Its edge stands as high as the ground does there.
    let mut side = wide;
    if wild > 0.0 {
        side *= 1.0
            + wild
                * told(
                    map,
                    turned_back(b, (from + dir * along) * (1.0 / miss.max(1e-6))),
                )
                .x;
    }
    let mut ball = side;
    let mut deep = 0.0;
    let mut up = Vec3::Z;
    let mut k = 0;
    while k < 3 {
        deep = (ball * ball - miss * miss).max(0.0).sqrt();
        up = (from + dir * (along - deep)).normalize();
        if wild <= 0.0 {
            break;
        }
        // At the edge it goes over into that of the edge.
        let rim = smooth(0.90, 1.0, miss / side);
        let own = wide * (1.0 + wild * told(map, turned_back(b, up)).x);
        ball = own + (side - own) * rim;
        k += 1;
    }
    let far = vec3(
        up.dot(h[0].truncate()),
        up.dot(h[1].truncate()),
        up.dot(h[2].truncate()),
    );
    let mut share = h[1].w;
    // How much of it is hidden here without the debris that is seen in this pixel.
    let mut whole = share;
    let mut kelvin = 1e3 * h[0].w;
    let mut stage = 0.0;
    let mut round = 0.0;
    let mut great = (1.0, 0.0);
    let (mut sky, mut own_had) = (Vec4::ZERO, 0.0);
    // Where the hit has taken the ground away.
    let mut lost = 0.0;
    // The width of a pixel, in its radii.
    let px = along * pixel(look) / wide;
    if !larger {
        // What is left of the smaller one has to come together first.
        share *= smooth(0.06, 0.14, h[2].w);
        whole = share;
    }
    if wild > 0.0 {
        let own = told(map, turned_back(b, up));
        let rough = many(far * 4.7, molten::octaves(4.7, px, 7)).w;
        let on = turned_back(b, up);
        // What stands around a hit is uneven, finer than the pieces say: so is its light, and
        // steam drifts. Never by more than half a cell.
        // Later there is no such edge left.
        let drifts = smooth(1.6, 1.0, 24.0 * h[2].w);
        let wild_by = if drifts > 0.0 {
            (noise(on * 6.3 + Vec3::splat(2.2)).truncate() * 0.016
                + noise(vec3(on.y + on.z, on.z - on.x, on.x + on.y) * 13.0).truncate() * 0.010)
                * drifts
        } else {
            Vec3::ZERO
        };
        (sky, own_had) = sky_and_dose(map, (on + wild_by).normalize());
        great = fissures(on, px);
        // Melt runs ahead along the great fissures, in tongues; and at first it is thrown out in
        // rays, for no two worlds are smooth balls.
        let hit = look.hit.truncate();
        let aside = up - hit * up.dot(hit);
        let aside = aside * (1.0 / aside.length().max(1e-4));
        let early = 1.0 - smooth(0.0, 0.016, h[2].w);
        let rays = if early > 0.0 {
            many(aside * 2.7 + hit * (0.8 * up.dot(hit)), 5).w
        } else {
            0.0
        };
        let ahead = 0.55 * (-great.0 / 0.07).exp() + 0.9 * rays * early;
        // What the vapour's winds have brought: it goes round from where it was hit, thin and
        // cooler.
        let c = up.dot(look.hit.truncate()).max(-1.0).min(1.0);
        round = c.acos() / core::f32::consts::PI;
        let late = smooth(0.5, 1.0, 24.0 * h[2].w);
        let blown = smooth(
            0.0,
            0.45 - 0.15 * late,
            1.40 * share - round + (0.85 - 0.30 * late) * rough + 0.6 * ahead - 0.13,
        ) * smooth(0.0, 0.05, share);
        let lies = smooth(
            0.12,
            0.85,
            own.y * (1.0 + 1.5 * late) * (1.0 + 1.8 * rough + 2.2 * ahead)
                + 0.50 * rough * (late + (1.0 - late) * smooth(0.0, 0.25, own.y))
                + 0.2 * ahead * own.y.min(0.5),
        );
        // It takes its time to get darker at the edge.
        let cool = 1.0 - (0.09 + 0.18 * smooth(0.15, 0.80, 24.0 * h[2].w)) * wild;
        // Of hot rock under its own vapour one sees little more than those 2,300 K.
        let hot = (own.z / 2.3).max(0.5);
        let hot = if hot > 1.0 { hot.powf(0.35) } else { hot };
        let hot = 1.0 + wild * (hot.min(1.35) - 1.0);
        // Where there is less of it, it has cooled more.
        // Next to where it was hit the vapour stays as hot as it came.
        let full = lies.max(blown * smooth(0.45, 0.15, round) * (1.0 - late));
        kelvin *= cool + (hot - cool) * full * full.sqrt();
        // Hot debris that has come down here is a part of them.
        let landed = landed * smooth(0.02, 0.22, share) * smooth(0.2, 1.1, 24.0 * h[2].w);
        // It grows from its middle; a thin film of glow over white steam would be pink.
        let still = 1.0 - smooth(0.0, 0.012, h[2].w);
        // Vapour that has only come over is thin for a while: one sees the hot ground through it.
        let thin = blown * (0.35 + 0.65 * late);
        let there = thin + (1.0 - thin) * smooth(still, still + 0.35 + 0.65 * (1.0 - late), lies);
        let there = smooth(0.08, 0.85, there);
        // At first one sees the debris itself; as it rains out and boils, its clouds close over
        // it. A cloud has no edge like a coast: it is thick here and thin there.
        let old = smooth(0.03, 0.20, 24.0 * h[2].w);
        let much = (1.8 + 1.2 * late) * there * there.sqrt() * (2.2 * rough).exp();
        let soft = ((1.0 - (-much).exp()) * 1.12).min(1.0) * old;
        // When all of it has come down their banks lie everywhere.
        let there = soft + (there - soft) * late;
        // Before it glows there: in the light of the debris, or as the hot vapour comes near.
        let light = 1.0 - (-own_had * (1.0 + 1.5 * rough).max(0.2) / 0.02).exp();
        let nears = smooth(-0.50, 0.12, 1.40 * share - round + 0.45 * rough - 0.10)
            * smooth(0.0, 0.05, share);
        stage = (1.0 - (1.0 - light) * (1.0 - nears)) * wild;
        // Where the hit has taken the ground away one sees down to what is there, not a shell
        // where it was.
        let hole = (near * long - (along - deep)) / wide;
        // Nor is there a rim of it: seen from the side it would be one more thin round line.
        let rim = smooth(0.86, 0.96, miss / side);
        // And beside the curtain the edge of the ground is not the edge of a ball any more.
        lost = smooth(0.10, 0.30, hole).max(rim * smooth(0.04, 0.20, sky.w)) * (1.0 - late);
        let there = there * (1.0 - smooth(0.06, 0.22, hole).max(rim) * (1.0 - late));
        whole = there;
        share = there + (1.0 - there) * landed;
    }
    // What stands well before it is seen before it, and what is behind it is not.
    let before = smooth(0.12, 0.32, (along - deep) - near * long);
    // (A trace of spray hides nothing, and has no depth of its own.)
    let before = before * smooth(0.0, 0.8, *held);
    let before = before.max(other * smooth(-0.06, 0.02, (along - deep) - near * long));
    let share = share * (1.0 - before);
    let width = (along * pixel(look)).max(1e-6);
    let cover = ((side - miss) / width + 0.5).max(0.0).min(1.0);
    // Lumps that stick out of it at the edge.
    let lumps = whole * (1.0 - cover) * smooth(1.25, 1.1, miss / side) * (1.0 - wild);
    *held *= 1.0 - lumps;
    let above = (miss / side - 1.0).max(0.0);
    *over += molten::halo(above) * (whole * (1.0 - cover));
    // After some hours nothing is left of it that one could see.
    if larger && cover < 1.0 && above < molten::HALO && h[2].w > 0.0 && 24.0 * h[2].w < 5.0 {
        // Vapour that leaves: it swells, and the wider it is the more one sees through it.
        let hours = 24.0 * h[2].w;
        let wide = 0.03 + 0.17 * (1.0 - (-hours / 0.8).exp());
        // It drifts outwards, in billows.
        let at = far * (1.0 + above);
        let folds = many(at * 2.6 + Vec3::splat(5.0) - far * (0.5 * hours), 6).w;
        let much = smooth(0.0, 0.35, 1.3 * h[1].w + 0.3 - round + 0.3 * folds)
            * smooth(0.02, 0.25, hours)
            * (1.0 + 2.2 * folds).max(0.05)
            * (-above / (wide * (1.0 + 0.5 * folds).max(0.4))).exp()
            * smooth(molten::HALO, 0.5 * molten::HALO, above)
            * smooth(5.0, 3.0, hours)
            / (1.0 + 0.25 * hours * hours);
        let day = look.sun.w * (up.dot(look.sun.truncate()) + 0.35).max(0.0);
        *over += (vec3(0.050, 0.041, 0.035) * day + vec3(0.075, 0.022, 0.005) * h[1].w)
            * (much * (1.0 - cover));
    }
    // Nor what hot debris lies on.
    let there = cover * (1.0 - before) * smooth(0.98, 0.80, landed) * (1.0 - lost);
    // What is under the glowing clouds is not seen.
    let there = there * smooth(0.92, 0.80, whole);
    if wild > 0.0 && there > 0.002 {
        let day = look.sun.w * (up.dot(look.sun.truncate()) + 0.05).max(0.0);
        suffers(
            turned_back(b, up),
            sky,
            vec2(own_had, comes_down(map, turned_back(b, up))),
            bare,
            stage,
            24.0 * h[2].w,
            great,
            day,
            there * wild,
            px,
            light,
            held,
        );
    }
    let share = share * cover;
    if share > 0.004 {
        let all = molten::clouds(far, -up.dot(dir), kelvin, h[2].w, px);
        let both = share + *held * (1.0 - share);
        *light = (all * share + *light * (*held * (1.0 - share))) * (1.0 / both.max(1e-6));
        *held = both;
    }
}

/// Ground that is heated from beside and from above cracks, first in few places and then
/// everywhere, and in the cracks one sees down to what glows, as on a lake of lava
/// (research/notes/impact-edge.md). `heat` from 0 to 1.
fn cracked(on: Vec3, heat: f32, bent: Vec4) -> Vec3 {
    if heat <= 0.0 {
        return Vec3::ZERO;
    }
    // Not all along are they as wide, or as open.
    let own = (heat * (1.0 + 0.9 * bent.w)).min(1.0);
    if own < 0.02 {
        return Vec3::ZERO;
    }
    let wide = cracks(on * 7.0 + bent.truncate() * 0.03).x;
    let thin = if own > 0.25 {
        cracks(on * 19.0 + bent.truncate() * 0.08).x
    } else {
        1.0
    };
    let gap = 0.015 + 0.15 * own * own;
    let a = (1.0 - smooth(0.2 * gap, gap, wide)) * smooth(0.02, 0.35, own);
    let gap = 0.02 + 0.30 * own * own * own;
    let b = (1.0 - smooth(0.15 * gap, gap, thin)) * smooth(0.25, 0.75, own);
    molten::hot(1450.0 + 850.0 * own) * a.max(0.7 * b)
}

/// How much of a cloud is gone after so many hours under a sky full of rock at 2,300 K. The
/// thickest have 0.3 kg of drops over a square metre, and need half a second of that to boil away;
/// thin ones less (`mapped`). No two stand alike (`rough`).
fn boiled(dose: f32, rough: f32) -> f32 {
    (dose * (1.2 * rough).exp() / 1.4e-4).min(1.0)
}

/// How black land is by then: what grows there burns from 0.25 to 1 million J on a square metre
/// (Collins, Melosh and Marcus 2005).
fn charred(dose: f32, rough: f32) -> f32 {
    smooth(4.4e-5, 1.8e-4, dose * (1.2 * rough).exp())
}

/// The largest fissures, as long as continents: how far away the nearest is, and a number that
/// says how wide it is there.
fn fissures(on: Vec3, px: f32) -> (f32, f32) {
    let a = many(on * 1.6 + Vec3::splat(3.3), 5);
    let b = many(
        vec3(on.y, on.z, on.x) * 4.3 + Vec3::splat(9.1),
        molten::octaves(4.3, px, 4),
    );
    let p = on * 1.25 + a.truncate() * 0.018 + b.truncate() * 0.005;
    (cracks(p).x, a.w + 0.5 * b.w)
}

/// What becomes of ground and sea before all of it glows, `stage` from 0 to 1. The first
/// millimetres of the sea boil within seconds in the light of hot debris, so steam comes first
/// (its white tops hide the old clouds); then dust and smoke darken it; land is burnt, cracks
/// in it glow; and fragments that come back strike it. `on` turns with the ground. The seas
/// themselves take months to boil away. When and where comes from the pieces and from how
/// long things fly; what it looks like is painted.
#[allow(clippy::too_many_arguments)]
fn suffers(
    on: Vec3,
    sky: Vec4,
    // Hours under a sky full of what glows, and how much comes down.
    had: Vec2,
    bare: Vec3,
    stage: f32,
    hours: f32,
    great: (f32, f32),
    day: f32,
    there: f32,
    px: f32,
    light: &mut Vec3,
    held: &mut f32,
) {
    if stage < 0.004 && sky.w < 0.0003 && had.y < 0.01 && had.x < 2e-5 {
        // Nothing has got there yet.
        return;
    }
    // What glows by itself shines through it.
    // Sunlit clouds are as bright, but not as red.
    let red = smooth(1.5, 2.6, light.x / light.z.max(1e-4));
    let through = 1.0 - smooth(0.4, 1.6, light.x) * red;
    if through * there < 0.01 {
        return;
    }
    // (By its own colour: in the Moon's shadow the light says nothing.)
    let sea = smooth(0.90, 2.0, bare.z / bare.x.max(1e-4));
    // Drawn out by some other noise, or one would see the boxes that it is made of.
    let by = noise(on * 1.9 + Vec3::splat(4.4)).truncate() * 0.16
        + noise(vec3(on.y + on.z, on.z - on.x, on.x + on.y) * 3.1).truncate() * 0.07;
    let bent = many(
        vec3(on.x + 0.6 * on.y, on.y - 0.6 * on.z, on.z + 0.6 * on.x) * 3.0 + by * 3.0,
        molten::octaves(3.0, px, 5),
    );
    let folds = 0.55
        * (molten::billows(
            on * 15.0 + bent.truncate() * 0.10,
            molten::octaves(15.0, px, 5),
        ) - 0.28)
        + 0.30
            * many(
                on * 9.0 + bent.truncate() * 0.08,
                molten::octaves(9.0, px, 4),
            )
            .w;
    // What glows over the horizon heats it at once, long before anything has come down there:
    // clouds boil away within minutes, whatever burns is alight within seconds, and close by
    // bare rock glows itself.
    let share = (sky.w * (1.0 + 1.1 * bent.w + 0.5 * folds).max(0.2)).min(1.0);
    let scorched = charred(had.x, bent.w + 0.5 * folds);
    // Hills, smoke and ash: light from the side shows them.
    let relief = (1.0 + 1.5 * folds + 0.8 * bent.w).max(0.12);
    // It ends softly far out: at night one would see where.
    let reaches = smooth(0.0002, 0.002, sky.w);
    // Land is burnt black.
    let burnt = smooth(0.25, 0.70, stage + 0.20 * bent.w).max(scorched * (1.0 - 0.6 * sea));
    let burnt = burnt * there * through;
    *light *= 1.0 - 0.88 * burnt;
    // Water boils and stays as cool as that: it throws back light, but does not glow.
    let warm = smooth(0.03, 0.30, share) * (1.0 - sea) * (1.0 + 1.6 * bent.w).max(0.1);
    *light += (molten::thrown_back(bare * ((1.0 - 0.75 * burnt) * relief), share) * reaches
        + molten::hot(molten::heated(share)) * warm)
        * (there * through);
    let (mut own, mut hides) = (Vec3::ZERO, 0.0);
    // Steam, and later what is thrown up and burns.
    let steam = smooth(
        0.03,
        0.34,
        stage * (0.60 + 0.55 * sea) + 0.16 * (bent.w + 1.4 * folds) * smooth(0.0, 0.12, stage),
    );
    if steam > 0.0 {
        let dirt = smooth(0.18, 0.80, stage + 0.42 * bent.w + 0.25 * folds);
        let white = vec3(0.66, 0.65, 0.63).lerp(vec3(0.021, 0.016, 0.013), dirt);
        // Burnt ground is rough: ridges, slides and ash.
        let ash = if dirt > 0.02 {
            many(
                on * 17.0 + bent.truncate() * 0.05,
                molten::octaves(17.0, px, 4),
            )
            .w
        } else {
            0.0
        };
        own = white
            * ((0.82 + 1.5 * folds + 0.35 * bent.w).max(0.12)
                * (1.0 + 2.6 * ash * dirt).max(0.15)
                * day);
        // The melt lights it, most where a fold faces that way.
        let way = sky.truncate() * (1.0 / sky.w.max(1e-4));
        let faces = (1.0 + 1.6 * folds - 0.5 * bent.truncate().dot(way)).max(0.1);
        own += molten::thrown_back(white * faces, share) * reaches;
        // It thins where the ground under it burns, and close to the melt it is too hot to be
        // seen.
        hides = steam * (1.0 - 0.45 * smooth(0.55, 0.95, stage) * smooth(0.10, -0.15, bent.w));
        hides *= 1.0 - 0.8 * smooth(0.10, 0.45, share);
    }
    // Cracks, ahead of what is molten; they are seen where it is thin.
    // First the great fissures open, smaller cracks branch off from them, and only in some
    // regions the ground breaks up finely.
    // (Later the great ones have come that far.)
    let early = smooth(0.40, 0.15, hours);
    let mut fire = cracked(on, smooth(0.10, 0.80, share) * (1.0 - sea) * early, bent);
    let opens = smooth(0.30, 0.72, stage + 0.15 * bent.w);
    if opens > 0.0 {
        let torn = smooth(0.48, 0.92, stage + 0.18 * bent.w);
        let region = noise(on * 2.1 + Vec3::splat(6.6)).w;
        let near = (-great.0 / 0.09).exp();
        let gap = 0.008 + 0.085 * opens * (0.45 + 1.3 * great.1).max(0.0);
        let line = 1.0 - smooth(0.35 * gap, gap, great.0);
        let branch = cracks(on * 4.6 + by * 0.9 + bent.truncate() * 0.030).x;
        let gap = 0.07 * torn * (0.30 + near + 1.2 * region).max(0.0);
        let line_b = (1.0 - smooth(0.3 * gap, gap + 0.004, branch)) * smooth(0.0, 0.01, gap);
        let fine = cracks(on * 14.0 + by * 1.6 + bent.truncate() * 0.055).x;
        let gap = 0.11 * torn * (region - 0.02 + 0.5 * near).max(0.0);
        let line_c = (1.0 - smooth(0.2 * gap, gap + 0.01, fine)) * smooth(0.0, 0.02, gap);
        let glows = molten::hot(1900.0 + 450.0 * opens) * (line * opens)
            + molten::hot(1720.0 + 380.0 * torn) * (line_b * torn).max(0.6 * line_c)
            + molten::hot(1400.0)
                * (opens * (-great.0 / (0.03 + 0.06 * opens)).exp() * 1.3
                    + torn * (0.25 + 1.5 * bent.w + 0.8 * region).max(0.0) * 0.6);
        fire += glows * (1.0 - 0.4 * hides * smooth(-0.10, 0.10, folds));
    }
    let (hit, cloud) = strikes(on, hours, had.y);
    fire += hit;
    let dusty = cloud * (1.0 - hides);
    own = (own * hides + vec3(0.115, 0.092, 0.076) * (day * dusty * (1.0 + 2.4 * folds).max(0.2)))
        * (1.0 / (hides + dusty).max(1e-6));
    hides += dusty;
    let hides = (hides * there * through).min(0.97);
    let both = hides + *held * (1.0 - hides);
    *light = (own * hides + *light * (*held * (1.0 - hides))) * (1.0 / both.max(1e-6));
    *held = both;
    *light += fire * (there * through);
}

/// Fragments that come back, where pieces of the run come down (`falls`, from the map): each is
/// a flash, then a hole that glows and cools, in a ring of dust. Their light, and how much their
/// dust hides.
fn strikes(on: Vec3, hours: f32, falls: f32) -> (Vec3, f32) {
    let (mut light, mut dust) = (Vec3::ZERO, 0.0f32);
    if falls < 0.01 {
        return (light, dust);
    }
    let falls = smooth(0.0, 0.35, falls);
    let mut size = 0;
    while size < 2 {
        let fine = if size == 0 { 6.5 } else { 15.0 };
        let p = on * fine + Vec3::splat(3.0 + 7.0 * size as f32);
        let from = (p - Vec3::splat(0.5)).floor();
        let mut k = 0;
        while k < 8 {
            let c = from + vec3((k & 1) as f32, (k >> 1 & 1) as f32, (k >> 2) as f32);
            let h = noise(c * 0.731 + Vec3::splat(0.37));
            let g = noise(c * 1.137 + Vec3::splat(11.9));
            let part = |x: f32| {
                let y = (x * 37.7).sin() * 0.5 + 0.5;
                y * y * (3.0 - 2.0 * y)
            };
            let at = c + vec3(part(h.x), part(h.y), part(h.z)) * 0.5 + Vec3::splat(0.25);
            // As long as it rains there, each place is struck again after a while.
            let turn = hours * (1.0 / 0.7) + part(g.x);
            let age = (turn - turn.floor()) * 0.7;
            // The more comes down, the more of them there are.
            let much = smooth(1.0 - falls, 1.15 - falls, part(g.y + 0.37 * turn.floor()))
                * smooth(0.7, 0.5, age);
            if much > 0.0 {
                let big = part(g.z);
                // Many small ones, few large ones.
                let r = (0.06 + 0.27 * big * big * big) * (1.0 - 0.6 * (-age / 0.05).exp());
                let far = (p - at).length() * (1.0 + 0.5 * h.w);
                let hole = 1.0 - smooth(0.35 * r, r, far);
                let flash = (-age / 0.032).exp();
                let warm = 1250.0 + 1300.0 * (-age / 0.45).exp();
                light += molten::hot(warm) * (much * hole * (0.35 + 0.65 * (-age / 0.8).exp()))
                    + vec3(1.0, 0.66, 0.34)
                        * (much
                            * flash
                            * (13.0 * (-far * far / (0.6 * r * r + 0.002)).exp()
                                + 1.1 * (-far / (1.6 * r + 0.03)).exp() * smooth(0.46, 0.2, far)));
                // No wider than the cells that are looked at, or it would have corners.
                let ring = (r * (1.5 + 2.2 * (1.0 - (-age / 0.25).exp()))).min(0.46);
                dust = dust.max(
                    (1.0 - smooth(0.45 * ring, ring, far)) * (0.8 * much * (-age / 1.5).exp()),
                );
            }
            k += 1;
        }
        size += 1;
    }
    (light, dust)
}

/// Where a ray meets a world whose height its map tells: how much of the pixel it covers, how
/// far away that is, and the way out of it there.
struct Met {
    cover: f32,
    far: f32,
    up: Vec3,
}

/// How high its ground is there, in its radii.
fn stands(b: &Body, map: &[Vec4], second: bool, n: Vec3) -> f32 {
    let n = turned_back(b, n);
    if second {
        1.0 + told_small(map, n)
    } else {
        1.0 + told(map, n).x
    }
}

/// The same for a world that is still a ball.
fn still_ball(look: &Look, middle: Vec3, wide: f32, dir: Vec3) -> Met {
    let from = look.eye.truncate() - middle;
    let along = -from.dot(dir);
    let miss = (from + dir * along).length();
    let far = along - (wide * wide - miss * miss).max(0.0).sqrt();
    Met {
        cover: if along > 0.0 && miss < wide { 1.0 } else { 0.0 },
        far,
        up: (from + dir * far).normalize(),
    }
}

/// How much of the Sun the smaller world leaves for a place, while it is whole: it is as wide as
/// its pieces say on the side past which the light goes. `px`: the width of a pixel there. The
/// Sun is half a degree wide, so close to the ground the edge is a few tens of kilometres
/// (research/notes/first-contact.md).
fn past_egg(b: &Body, map: &[Vec4], x: Vec3, sun: Vec3, px: f32) -> f32 {
    let d = b.place.truncate() - x;
    let along = d.dot(sun);
    if b.place.w <= 0.0 || along <= 0.0 {
        return 1.0;
    }
    let side = sun * along - d;
    let miss = side.length();
    if miss > 1.6 * b.place.w {
        return 1.0;
    }
    let wide = b.place.w * stands(b, map, true, side * (1.0 / miss.max(1e-6)));
    past_edge(wide, along, miss, px)
}

fn meets(look: &Look, b: &Body, map: &[Vec4], second: bool, dir: Vec3) -> Met {
    let wide = b.place.w;
    let from = look.eye.truncate() - b.place.truncate();
    let along = -from.dot(dir);
    let miss = (from + dir * along).length();
    let mut met = Met {
        cover: 0.0,
        far: along,
        up: Vec3::Z,
    };
    if wide <= 0.0 || along <= 0.0 || miss > 1.6 * wide {
        return met;
    }
    let side = wide
        * stands(
            b,
            map,
            second,
            (from + dir * along) * (1.0 / miss.max(1e-6)),
        );
    let mut ball = side;
    let mut k = 0;
    while k < 4 {
        let deep = (ball * ball - miss * miss).max(0.0).sqrt();
        met.far = along - deep;
        met.up = (from + dir * met.far).normalize();
        let own = wide * stands(b, map, second, met.up);
        ball = own + (side - own) * smooth(0.90, 1.0, miss / side);
        k += 1;
    }
    met.cover = ((side - miss) / (along * pixel(look)).max(1e-6) + 0.5)
        .max(0.0)
        .min(1.0);
    met
}

/// How much of the old surface of the smaller body its pieces still support.
fn surface_support(hours: f32, coverage: f32, hot: f32, mixes: f32) -> f32 {
    // The hot part of the column can hide the old crust but cannot support it.
    let solid = coverage - hot;
    let goes = smooth(0.045, 0.058, hours);
    let late = smooth(0.25, 0.6, mixes) * smooth(0.3, 0.8, solid);
    // Dense ground from the larger world is not evidence for the smaller one.
    // Use the same mixed-pixel range as the depth correction below.
    let early = smooth(0.6, 0.97, solid) * smooth(0.02, 0.12, mixes);
    (1.0 - goes * (1.0 - late)) * (1.0 - smooth(0.012, 0.035, hours) * (1.0 - early))
}

#[test]
fn larger_body_cannot_hold_up_the_old_surface_after_contact() {
    assert_eq!(surface_support(0.0, 0.0, 0.0, 0.0), 1.0);
    assert_eq!(surface_support(0.035, 1.0, 0.0, 0.0), 0.0);
    for share in [0.0, 0.1, 0.25, 0.5, 1.0] {
        let mut last = 1.0;
        for tick in 0..=100 {
            let hours = tick as f32 * 0.001;
            let now = surface_support(hours, 1.0, 0.0, share);
            assert!(now >= 0.0 && now <= last);
            assert_eq!(surface_support(hours, 1.0, 0.0, 1.0), 1.0);
            last = now;
        }
    }
    assert_eq!(surface_support(0.04, 0.0, 0.0, 1.0), 0.0);
}

#[test]
fn molten_material_no_longer_supports_the_old_limb() {
    for hours in [0.04, 0.05, 0.08] {
        let held = 1.0;
        let support = |hot| surface_support(hours, held, hot, 1.0);
        assert_eq!(support(0.0), 1.0);
        assert!(support(0.2) > support(0.5));
        assert_eq!(support(1.0), 0.0);
    }
}

/// Dust throws light back towards where it comes from, up to the very edge of a ball: as the
/// globes of moons are shaded (`dust` in cosmos-planet; McEwen 1991). `side`: the cosine of the
/// angle between the Sun and the eye.
fn dusty(mu0: f32, mu: f32, side: f32) -> f32 {
    let a = (side.max(-1.0).min(1.0).acos() * (180.0 / core::f32::consts::PI)).min(140.0);
    let l = (1.0 + a * (-0.019 + a * (2.42e-4 - 1.46e-6 * a)))
        .max(0.0)
        .min(1.0);
    let (mu0, mu) = (mu0.max(0.0), mu.max(0.0));
    2.0 * l * mu0 / (mu0 + mu).max(0.02) + (1.0 - l) * mu0
}

/// 1 for the smaller of the two worlds, and else 0.
fn second_is(k: u32) -> f32 {
    (k == k_of(true) as u32) as u32 as f32
}

/// Of the two worlds.
fn k_of(second: bool) -> usize {
    if second {
        1
    } else {
        0
    }
}

/// The painted crust on what has been molten.
struct Crust {
    /// How much of it is there, how much of that is an open crack, and a grain.
    plate: f32,
    open: f32,
    flow: f32,
    grain: f32,
}

/// Plates with cracks between them. `on` turns with the body, `grown` goes from 0 to 1, and
/// `far` is the width of a pixel there.
fn crust(on: Vec3, grown: f32, far: f32) -> Crust {
    let bent = many(on * 3.0, 3);
    let flow = many(on * 7.0 + bent.truncate() * 0.03, 5).w;
    let wide = cracks(on * 4.2 + bent.truncate() * 0.045);
    let thin = cracks(on * 11.0 + bent.truncate() * 0.09);
    // Cracks close as the crust grows, but never all of them.
    let gap = 0.30 * (1.0 - grown) + 0.03;
    let blur = (far * 7.0).min(0.2);
    let a = 1.0 - smooth(0.35 * gap, gap + blur, wide.x + 0.06 * flow);
    let b = 1.0 - smooth(0.2 * gap, 0.8 * gap + 1.5 * blur, thin.x + 0.06 * flow);
    // The crust comes in patches.
    let own = grown * 1.35 + 0.45 * bent.w + 0.25 * (wide.y - 0.5) - 0.12;
    Crust {
        plate: smooth(0.12, 0.45, own),
        open: a.max(b * (0.6 - 0.45 * grown)),
        flow,
        grain: 0.75 + 0.5 * flow + 0.35 * thin.y,
    }
}

#[spirv(fragment)]
#[allow(clippy::too_many_arguments)]
pub fn over_fs(
    #[spirv(frag_coord)] frag: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(uniform, descriptor_set = 0, binding = 1)] lamp: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] colours: &[Vec4],
    #[spirv(descriptor_set = 0, binding = 3)] smp: &spirv_std::Sampler,
    #[spirv(descriptor_set = 0, binding = 4)] shade: &Flat,
    #[spirv(descriptor_set = 0, binding = 5)] shines: &Flat,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] bodies: &[Body; 2],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] fallen: &[Vec4],
    #[spirv(descriptor_set = 1, binding = 0)] faces: &Flat,
    #[spirv(descriptor_set = 1, binding = 1)] dye: &Flat,
    #[spirv(descriptor_set = 1, binding = 2)] heat: &Flat,
    #[spirv(descriptor_set = 1, binding = 3)] soft_faces: &Flat,
    #[spirv(descriptor_set = 1, binding = 4)] soft_dye: &Flat,
    #[spirv(descriptor_set = 1, binding = 5)] soft_heat: &Flat,
    #[spirv(descriptor_set = 1, binding = 6)] cloud: &Flat,
    #[spirv(descriptor_set = 2, binding = 0)] globes: &Flat,
    #[spirv(descriptor_set = 2, binding = 1)] round: &spirv_std::Sampler,
    #[spirv(descriptor_set = 2, binding = 2)] colours_a: &Cube,
    #[spirv(descriptor_set = 2, binding = 3)] clouds_a: &Cube,
    #[spirv(descriptor_set = 2, binding = 4)] colours_b: &Cube,
    #[spirv(descriptor_set = 2, binding = 5)] clouds_b: &Cube,
    out: &mut Vec4,
) {
    let uv = vec2(frag.x / look.size.x, frag.y / look.size.y);
    let sx = (2.0 * uv.x - 1.0) * look.right.w;
    let sy = (1.0 - 2.0 * uv.y) * look.up.w;
    let ray = look.ahead.truncate() + look.right.truncate() * sx + look.up.truncate() * sy;
    let (mut light, mut held) = (Vec3::ZERO, 0.0);
    // How far the pieces are here, along the ray.
    let mut near = 1e9f32;
    // How much of it is hot debris.
    let mut landed = 0.0;
    let mut other = 0.0;
    // How much light the ground throws back.
    let mut bare = Vec3::splat(0.3);
    let globe: Vec4 = if look.inside.z > 0.5 {
        globes.fetch(IVec2::new(frag.x as i32, frag.y as i32))
    } else {
        Vec4::ZERO
    };

    let a: Vec4 = faces.sample_by_lod(*smp, uv, 0.0);
    let b: Vec4 = soft_faces.sample_by_lod(*smp, uv, 0.0);
    let mut f = a + b;
    // While the smaller world still holds together it is one body, as high as its pieces say
    // together; one by one they would show: flat sides, holes, and seams where it stands before
    // the other.
    let long = ray.length();
    let dir = ray * (1.0 / long);
    // The rock of the run is warm from the start, but under cold ground: before the hit nothing
    // shines.
    let struck = if look.inside.z > 0.5 {
        smooth(0.0, 0.006, 24.0 * look.home[2].w)
    } else {
        1.0
    };
    let whole = if look.inside.z > 0.5 && bodies[1].place.w > 0.0 {
        // Nor once it is below the ground of the larger one.
        let deep = (bodies[1].place - bodies[0].place).truncate().length() / bodies[0].place.w;
        (1.0 - smooth(0.045, 0.10, 24.0 * look.home[2].w)) * smooth(0.65, 0.85, deep)
    } else {
        0.0
    };
    let mut met = Met {
        cover: 0.0,
        far: 1e9,
        up: Vec3::Z,
    };
    if whole > 0.0 {
        met = meets(look, &bodies[1], fallen, true, dir);
    }
    // Whether the globe of the smaller world is what the picture below shows here: it is still a
    // ball, and an egg does not cover it, nor it an egg.
    let to = look.globe[1].truncate() - look.eye.truncate();
    let beside = (to - dir * to.dot(dir)).length();
    let off = beside / look.inside.w.max(1e-6);
    let still = look.globe[1].w > 0.0;
    let its = still && off < 0.98;
    // Where it would look out from behind the egg.
    // It is wider than its outermost pieces lie, the more so the fewer there are.
    let reach = 1.06 * look.ground[1].w.max(look.inside.w);
    let bare_sky = whole > 0.0 && still && beside < reach && met.cover < 0.5;
    // The larger one hides what is behind it, up to its very edge, where its pieces are too few
    // to do so. Not where it has been hit: there it is no ball.
    let mut behind = false;
    if whole > 0.0 && (met.cover > 0.0 || (still && beside < reach)) {
        let first = still_ball(look, bodies[0].place.truncate(), look.ground[0].w, dir);
        if first.cover > 0.5 && first.far < met.far - 0.01 {
            behind =
                look.home[2].w <= 0.0 || told(fallen, turned_back(&bodies[0], first.up)).y < 0.05;
        }
    }
    let bare_sky = bare_sky && !behind;
    // How much of it shows here.
    let mut shown = if behind { 0.0 } else { whole * met.cover };
    let mut solid = 0.0;
    // How much of what the pieces say here comes from the smaller world.
    let mut mixes = 0.0;
    let within = look.inside.z > 0.5;
    let empty = f.w <= 1e-3;
    f.w = f.w.max(1e-3);
    if !empty || bare_sky || behind {
        let a: Vec4 = dye.sample_by_lod(*smp, uv, 0.0);
        let b: Vec4 = soft_dye.sample_by_lod(*smp, uv, 0.0);
        let mut d = (a + b) * (1.0 / f.w);
        d.w += look.how.w;
        let a: Vec4 = heat.sample_by_lod(*smp, uv, 0.0);
        let b: Vec4 = soft_heat.sample_by_lod(*smp, uv, 0.0);
        let mut h = (a + b) * (1.0 / f.w);
        let mut n = f.truncate() * (1.0 / f.truncate().length().max(1e-9));
        // The place, along the ray of this pixel.
        let mut x = look.eye.truncate() + ray * d.w;
        let (mut k, _) = nearest(bodies, x);
        if within {
            // Where both worlds lie in one pixel their numbers are mixed: it belongs to one. The
            // two are kept nine units apart, and no place between them is anywhere.
            let share = (d.truncate().dot(ASIDE) / ASIDE.dot(ASIDE))
                .max(0.0)
                .min(1.0);
            mixes = share;
            // Past its smooth edge one looks at the larger world, if that is behind.
            let past = whole > 0.0
                && (bare_sky
                    || (behind && (empty || share > 0.02))
                    || (share >= 0.98 && met.cover < 0.5 && h.z < -0.5));
            let first = if past || (whole > 0.0 && share > 0.02) {
                still_ball(look, bodies[0].place.truncate(), look.ground[0].w, dir)
            } else {
                Met {
                    cover: 0.0,
                    far: 0.0,
                    up: Vec3::Z,
                }
            };
            if past && first.cover > 0.5 {
                d = Vec3::ZERO.extend(first.far / long);
                // It lies in the melt like what is beside it, or there would be a dark line.
                let own = told(fallen, turned_back(&bodies[0], first.up));
                let melt = smooth(0.05, 0.45, own.y);
                h = vec4(0.3 + (own.z - 0.3).max(0.0) * melt, 0.0, melt - 1.0, 0.0);
                n = first.up;
                x = look.eye.truncate() + ray * d.w;
                k = 0;
                f.w = 10.0;
                mixes = 0.0;
            } else if empty {
                f.w = 0.0;
            } else {
                // While the smaller one is one body its outline says whose it is.
                let second = share > 0.5 + 0.48 * whole * (1.0 - 2.0 * met.cover);
                let own = d.truncate() - ASIDE * share;
                // How far it has come is a mean as well, and mostly that of the other one.
                let own = if second {
                    own * share + ASIDE
                } else {
                    own * (1.0 - share)
                };
                // Its ground is where its ball is; melt is where its pieces are, or its grain
                // would be drawn out into arcs at the edge.
                let there = if second {
                    met.far / long
                } else if first.cover > 0.0 {
                    first.far / long
                } else {
                    d.w
                };
                let cold = smooth(-0.35, -0.75, h.z) * smooth(0.02, 0.12, share.min(1.0 - share));
                let there = d.w + (there - d.w) * cold * smooth(0.0, 0.3, whole);
                d = own.extend(there);
                x = look.eye.truncate() + ray * d.w;
                k = k_of(second) as u32;
            }
        }
        let body = if k == 0 { bodies[0] } else { bodies[1] };
        // Where that was at first, in its own world.
        let own = d.truncate() + back(&body, x);
        let which = if within {
            let soft = smooth(0.35, 0.65, mixes);
            soft + (second_is(k) - soft) * whole
        } else {
            smooth(3.0, 3.8, own.x)
        };
        let sliced = h.w;
        let t = 1e3 * h.x;
        let (metal, icy) = (h.y.max(0.0), (-h.y).max(0.0));
        // Whether it has been molten.
        let new = smooth(-0.75, -0.25, h.z);

        // The old crust goes with the matter, the new one turns with the body.
        let old = (1.0 - new) * (1.0 - sliced);
        let (mut slope, mut grain, mut high) = (Vec3::ZERO, 1.0, 0.0);
        // Its map, if there is one, and else painted ground.
        let second = own.x > 3.5;
        let from_middle = if second {
            own - vec3(7.0, 3.0, -5.0)
        } else {
            own
        };
        let maps = &look.maps;
        let map = if second {
            [maps[3], maps[4], maps[5]]
        } else {
            [maps[0], maps[1], maps[2]]
        };
        let has_map = map[0].w > 0.0;
        // Ground that went so far from its place is no longer ground.
        let gone = if second {
            d.truncate() - vec3(7.0, 3.0, -5.0)
        } else {
            d.truncate()
        };
        let size = look.ground[k_of(second)].w;
        let torn = if within {
            // The smaller one is slowed down and drawn out as a whole.
            if second {
                smooth(0.45, 1.0, gone.length() / size)
            } else {
                smooth(0.05, 0.16, gone.length() / size)
            }
        } else {
            0.0
        };
        // What comes from below is hot, molten or not.
        let below_ground = if within {
            smooth(0.97, 0.86, from_middle.length() / size)
        } else {
            0.0
        };
        if old > 0.01 && !has_map {
            // Seen aslant, at the rim, places run together and the grain would be streaks.
            let clear = smooth(0.05, 0.45, -n.dot(ray) / ray.length());
            (slope, grain, high) = ground(own, look.more.w * old * clear, icy);
            grain = 1.0 + (grain - 1.0) * clear;
            high *= clear;
        }
        let mut skin = Crust {
            plate: 0.0,
            open: 1.0,
            flow: 0.0,
            grain: 1.0,
        };
        if within && !second && t > 2100.0 && sliced <= 0.0 {
            // So hot no rock is solid.
            skin.grain = 0.85;
            grain = grain * (1.0 - new) + new * skin.grain;
        } else if new > 0.01 && sliced < 0.99 {
            skin = crust(back(&body, x), h.z.max(0.0), d.w * pixel(look));
            skin.plate *= new * (1.0 - sliced);
            grain = grain * (1.0 - new) + new * skin.grain;
        }
        if within {
            // Under hot vapour no crust holds.
            skin.plate *= 0.35;
            let rough = new.max(torn);
            if rough > 0.01 {
                let clear = smooth(0.05, 0.45, -n.dot(ray) / ray.length());
                let own = many(back(&body, x) * (4.5 / size), 6);
                slope += own.truncate() * (0.30 * rough * clear);
                skin.flow += (own.w - skin.flow) * rough;
            }
        }
        let along = slope - n * slope.dot(n);
        let bumped = n - along;
        let mut bumped = bumped * (1.0 / bumped.length().max(1e-9));

        let iron = if within {
            vec3(0.17, 0.15, 0.14)
        } else {
            vec3(0.30, 0.31, 0.33)
        };
        // What it is: ground of one world or the other, iron, ice, slag.
        let base = look.ground[0]
            .truncate()
            .lerp(look.ground[1].truncate(), which);
        let soil = (base * 0.72).lerp(
            vec3(base.x * 1.28, base.y * 1.12, base.z),
            smooth(-0.3, 0.4, high),
        );
        let ice = vec3(0.42, 0.47, 0.52).lerp(vec3(0.62, 0.64, 0.64), smooth(-0.3, 0.3, high));
        // Clouds near what glows boil away, and the ground below them is seen.
        let cleared = if within && !second && old > 0.01 && look.home[2].w > 0.0 && map[2].w > 0.5 {
            let up = back(&bodies[0], x).normalize();
            let dose = sky_and_dose(fallen, up).1;
            let rough = if dose > 0.0 {
                noise(up * 23.0).w + 0.6 * noise(up * 61.0).w
            } else {
                0.0
            };
            boiled(dose, rough) * smooth(0.95, 0.6, 24.0 * look.home[2].w)
        } else {
            0.0
        };
        let mut albedo = soil.lerp(iron, metal).lerp(ice, icy) * grain.max(0.25);
        if has_map && old > 0.01 {
            let facing = (-n.dot(ray) / ray.length()).max(0.25);
            // Ground lies where the ray meets the ball that it was. How far away the pieces are is
            // too rough for a map, above all at the edge.
            let full = 0.993 * look.ground[k_of(second)].w;
            let dir = turned_back(&body, ray * (1.0 / ray.length()));
            let along = from_middle.dot(dir);
            let deep = along * along - from_middle.length_squared() + full * full;
            let go = -along - deep.max(0.0).sqrt();
            let top = smooth(
                0.80,
                0.93,
                from_middle.length() / look.ground[k_of(second)].w,
            );
            let from_middle = from_middle + dir * (go * smooth(0.5, 0.25, go.abs()));
            // At the very edge ground that is no longer a ball would be drawn out into stripes.
            let edge = if within && look.home[2].w > 0.0 {
                smooth(0.05, 0.30, -n.dot(ray) / ray.length())
            } else {
                1.0
            };
            let wide =
                d.w * pixel(look) / (from_middle.length().max(0.05) * facing) * (3.0 - 2.0 * edge);
            let own = if second {
                mapped(
                    map,
                    colours_b,
                    clouds_b,
                    round,
                    from_middle,
                    wide,
                    facing,
                    0.0,
                )
            } else {
                mapped(
                    map,
                    colours_a,
                    clouds_a,
                    round,
                    from_middle,
                    wide,
                    facing,
                    cleared,
                )
            };
            // What comes from below has no map: it is broken rock.
            if within && second && top < 0.99 {
                let rough = many(from_middle * (7.0 / size), 6);
                let along = rough.truncate() - n * rough.truncate().dot(n);
                bumped = (n - along * 0.35).normalize();
                albedo = vec3(0.150, 0.135, 0.122) * (1.0 + 1.5 * rough.w).max(0.25);
            }
            let mut own = own;
            if within && second && map[2].w < 0.5 && top > 0.0 {
                let intact = top * old * (1.0 - torn) * look.inside.x;
                let (normal, rock) = relief(&body, from_middle, bumped, wide, intact, own);
                bumped = normal;
                own = rock;
            }
            albedo = albedo.lerp(own, top);
            albedo = albedo.lerp(
                vec3(0.085, 0.072, 0.064) * (1.0 + 0.9 * skin.flow).max(0.3),
                torn,
            );
        }
        let slag = vec3(0.045, 0.038, 0.035).lerp(vec3(0.30, 0.36, 0.42), icy);
        albedo = albedo.lerp(slag * grain.max(0.3), new);
        bare = albedo;

        // The Sun.
        let sun = look.sun.truncate();
        let mut lit = 1.0;
        if look.how.x > 0.5 {
            lit = sunlit(lamp, shade, x + n * 0.05, 0.04);
            if whole > 0.0 {
                let own = if second {
                    past_ball(x, sun, bodies[0].place)
                } else {
                    past_egg(&bodies[1], fallen, x, sun, d.w * pixel(look))
                };
                lit += (own - lit) * whole;
            }
        }
        let mut day = bumped.dot(sun).max(0.0) * smooth(-0.05, 0.2, n.dot(sun));
        if within && second && map[2].w < 0.5 {
            day = dusty(bumped.dot(sun), -n.dot(ray) / ray.length(), -sun.dot(dir))
                * smooth(0.0, 0.03, n.dot(sun));
        }
        light = albedo * (look.sun.w * day * lit);
        // What glows shines on what does not.
        let much = if within && !second {
            0.35 + 0.65 * new
        } else {
            1.0
        } * struck;
        let shone = shone(shines, bodies, x, bumped);
        let pale = albedo + Vec3::splat(0.02);
        let all = molten::thrown_back(pale, shone.x * (1.0 / molten::hot(2300.0).x));
        light += if within && second {
            all * much
        } else if within {
            // Ground that still lies has its light from the map (`suffers`); lumps that fly not.
            (pale * shone * much).lerp(all * struck, torn)
        } else {
            pale * shone * much
        };
        // Starlight, turned up: a dark side is not quite black.
        light += albedo * vec3(0.010, 0.012, 0.016) * (0.7 + 0.3 * bumped.z);

        // The glow. What lies open is as hot as the matter; the crust is not.
        let hot = if within {
            // Of matter hotter than this one sees its vapour, where drops form.
            let seen = if t > 2300.0 {
                2300.0 * (t / 2300.0).powf(0.55)
            } else {
                t
            };
            seen * (1.0 + 0.85 * skin.flow * new.max(torn)).max(0.4)
        } else {
            t * (1.0 + 0.10 * skin.flow * new)
        };
        let below = glow(look, colours, hot);
        let top = glow(look, colours, (0.42 * hot).min(1250.0));
        let shut = skin.plate * (1.0 - skin.open);
        // What never melted has a cold hard crust, thinner than any piece.
        // The rock of the larger world is warm from the start: only what the hit has heated glows.
        let open = if within && !second {
            let mut own = smooth(2050.0, 2500.0, t);
            if own > 0.0 {
                // And only where its map says so: a wave also bares warm rock for a moment.
                let up = (x - bodies[0].place.truncate()).normalize();
                own *= smooth(0.0, 0.08, told(fallen, turned_back(&bodies[0], up)).y);
            }
            own
        } else {
            smooth(1700.0, 2300.0, t).max(below_ground)
        };
        let open = open.max(sliced);
        let mut below = below * (new + (1.0 - new) * open);
        if within && second && old > 0.01 {
            // Two fifths of its rock are over 2,000 K soon after the hit, but deeper: where it
            // is drawn apart one sees down to that.
            let apart = smooth(0.12, 0.55, gone.length() / size);
            if apart > 0.0 {
                // Wide and soft: where a pixel lies in the Moon is known only roughly by now.
                let q = from_middle * (1.0 / size);
                let deep = many(q * 2.6 + Vec3::splat(4.0), 3).w;
                let fine = many(q * 6.0 + Vec3::splat(1.7), 3).w;
                let seen = smooth(0.03, -0.30, deep + 0.35 * fine + 0.10 - 0.16 * apart)
                    * smooth(0.0, 0.3, apart);
                // Broken rock around it is dark: nothing of the old bright dust is left on it.
                light *= 1.0
                    - (0.50 * apart * (1.0 + fine) + 0.60 * seen)
                        .max(0.0)
                        .min(0.92)
                        * old;
                let warm = 1280.0 + 900.0 * seen * (1.0 - 0.7 * fine).max(0.3);
                below += molten::hot(warm) * (smooth(0.0, 0.5, seen) * old);
            }
        }
        let facing = (-n.dot(ray) / ray.length()).max(0.0);
        light += below.lerp(top, shut) * (1.0 - 0.35 * (1.0 - facing));

        if look.inside.z > 0.5 {
            // Ground that has not moved is still that of the globe.
            let g = look.globe[k_of(second)];
            let moved = (own - (x - g.truncate())).length();
            let moved = if second {
                (from_middle - (x - g.truncate())).length()
            } else {
                moved
            };
            let keep = (1.0 - cleared)
                * g.w
                * old
                * (1.0 - smooth(0.04, 0.10, moved))
                * smooth(0.5, 1.0, globe.w);
            let keep =
                if whole > 0.0 && !behind && (if second { !its } else { still && off < 1.06 }) {
                    0.0
                } else {
                    keep
                };
            light = light.lerp(
                globe.truncate() * lit + albedo * vec3(0.010, 0.012, 0.016) * (1.0 - lit),
                keep,
            );
        }

        if look.how.y > 0.5 && sliced > 0.0 {
            // The cut shows what it is made of: iron is blue and grey, rock brown, ice pale,
            // and heat adds its colour.
            let made = vec3(0.20, 0.13, 0.09)
                .lerp(vec3(0.16, 0.22, 0.32), metal)
                .lerp(vec3(0.45, 0.55, 0.62), icy);
            let warm = glow(look, colours, 0.85 * t) * 0.6;
            light = light.lerp(made * 0.8 + warm, sliced);
        }
        // It has an edge.
        let mut thick = f.w;
        if within {
            // Ragged where it is torn, not a heap of balls.
            let own = many(back(&body, x) * 19.0, 4).w;
            thick *= (4.5 * own * new.max(torn)).exp();
        }
        let full = 1.0 - (-0.9 * thick).exp();
        // Spray and vapour thin out; solid ground ends.
        let thins = if within {
            new * smooth(1500.0, 2000.0, t)
        } else {
            0.0
        };
        // Feather the last partly covered samples of cold rock as the
        // measured limb gives way to individual pieces.
        let fringe = 0.19 * whole * which * old * (1.0 - torn);
        held = smooth(0.25 - 0.25 * thins - fringe, 0.75 + 0.20 * thins + fringe, full);
        near = d.w;
        landed = held * new * smooth(1500.0, 2000.0, t);
        // Hot matter before the smaller world hides it, and so does the larger one.
        let before = smooth(-0.004, 0.012, met.far - near * long);
        shown *= 1.0 - before * (new * smooth(1500.0, 2000.0, t)).max(1.0 - which) * held;
        solid = held;
        // Nothing of it sticks out.
        // Keep cold, connected surface splats within the measured limb for
        // longer than the albedo blend. Loose and molten pieces remain visible.
        let edge = whole + (whole.sqrt() - whole) * (1.0 - torn);
        held *= 1.0 - edge * (1.0 - met.cover) * which * (1.0 - new);
        other = held * which * (1.0 - new);
    }
    // While it goes over into its pieces it is only where those are, or its outline would stand
    // over them like glass.
    shown *= surface_support(24.0 * look.home[2].w, solid, landed, mixes);
    if shown > 0.0 {
        let small = bodies[1];
        let b = &small;
        let x = look.eye.truncate() + dir * met.far;
        let up = met.up;
        // Its slope.
        let a = if up.z.abs() < 0.8 { Vec3::Z } else { Vec3::X };
        let e = up.cross(a).normalize();
        let g = up.cross(e);
        let n = (up
            - e * ((stands(b, fallen, true, (up + e * 0.08).normalize())
                - stands(b, fallen, true, (up - e * 0.08).normalize()))
                / 0.16)
            - g * ((stands(b, fallen, true, (up + g * 0.08).normalize())
                - stands(b, fallen, true, (up - g * 0.08).normalize()))
                / 0.16))
            .normalize();
        let facing = (-n.dot(dir)).max(0.25);
        let own = turned_back(b, up) * look.ground[1].w;
        let maps = &look.maps;
        let mut bumped = n;
        let albedo = if maps[3].w > 0.0 {
            let wide = met.far * pixel(look) / (look.ground[1].w * facing);
            mapped(
                [maps[3], maps[4], maps[5]],
                colours_b,
                clouds_b,
                round,
                own,
                wide,
                facing,
                0.0,
            )
        } else {
            let (slope, grain, _) = ground(own + vec3(7.0, 3.0, -5.0), look.more.w, 0.0);
            bumped = (n - (slope - n * slope.dot(n))).normalize();
            look.ground[1].truncate() * grain.max(0.25)
        };
        let mut albedo = albedo;
        if maps[3].w > 0.0 && maps[5].w < 0.5 && look.inside.x > 0.0 {
            let wide = met.far * pixel(look) / (look.ground[1].w * facing);
            (bumped, albedo) = relief(b, own, n, wide, look.inside.x, albedo);
        }
        let sun = look.sun.truncate();
        let lit = if look.how.x > 0.5 {
            // Where it has gone into the ground that ground throws no shadow on it.
            let far = (x - bodies[0].place.truncate()).length() / bodies[0].place.w;
            past_ball(x, sun, bodies[0].place).max(smooth(1.02, 0.99, far))
        } else {
            1.0
        };
        let day = if maps[5].w < 0.5 {
            dusty(bumped.dot(sun), -n.dot(dir), -sun.dot(dir)) * smooth(0.0, 0.03, n.dot(sun))
        } else {
            bumped.dot(sun).max(0.0) * smooth(-0.05, 0.2, n.dot(sun))
        };
        // Melt below lights it, and heats it until it glows.
        let gets = sky_over_small(fallen, turned_back(b, up));
        let share = gets.x * struck;
        // So does the day of the larger world, but for the ground in its own shadow.
        let all = albedo * (look.sun.w * (day * lit + gets.y))
            + molten::thrown_back(albedo + Vec3::splat(0.02), share)
            + molten::hot(molten::heated(share)) * smooth(0.08, 0.45, share)
            + albedo * vec3(0.010, 0.012, 0.016) * (0.7 + 0.3 * bumped.z);
        light = light.lerp(all, shown);
        near = near.min(1e6) + (met.far / long - near.min(1e6)) * shown;
        held += (1.0 - held) * shown;
        other = other.max(shown);
        landed *= 1.0 - shown;
    }
    // Its air is gone, or glows, where its ground has gone or is hot.
    let aired = if within && look.home[2].w > 0.0 {
        let from = look.eye.truncate() - bodies[0].place.truncate();
        let near = from - dir * from.dot(dir);
        let far = near.length();
        let far_out = far / look.ground[0].w;
        let rim = smooth(0.80, 0.96, far_out) * smooth(1.10, 1.05, far_out);
        if rim > 0.0 {
            let sky = sky_over(fallen, turned_back(&bodies[0], near * (1.0 / far))).w;
            // Nor is it seen through debris that flies there.
            let c: Vec4 = cloud.sample_by_lod(*smp, uv, 0.0);
            let ragged = 1.0 + 1.5 * noise(near * (7.0 / far)).w;
            1.0 - rim * smooth(0.003, 0.06, sky * ragged).max(smooth(0.02, 0.30, c.w))
        } else {
            1.0
        }
    } else {
        1.0
    };
    let mut halo = Vec3::ZERO;
    // From the touch on: steam rises before anything glows.
    if look.home[2].w > 0.0 {
        let mut k = 0;
        while k < 2 {
            let b = if k == 0 { bodies[0] } else { bodies[1] };
            // What is left of the smaller one has its own only once it is away from the other.
            let apart = (bodies[1].place - bodies[0].place).truncate().length();
            let gone = apart > bodies[0].place.w + 1.2 * bodies[1].place.w;
            if k == 0 || gone {
                veil(
                    look,
                    &b,
                    fallen,
                    k == 0,
                    ray,
                    near,
                    &mut light,
                    &mut held,
                    &mut halo,
                    landed,
                    if k == 0 { other } else { 0.0 },
                    bare,
                );
            }
            k += 1;
        }
    }

    // What has boiled, and dust, lie over it. Painted: they are in wisps.
    let c: Vec4 = cloud.sample_by_lod(*smp, uv, 0.0);
    if look.inside.z > 0.5 {
        // The volume: light and how much it hides.
        light = light * (held * (1.0 - c.w)) + c.truncate();
        held += (1.0 - held) * c.w;
    } else if c.w > 1e-4 {
        let haze = look.eye.truncate() + ray * look.how.w;
        let wide = noise(haze * 1.1);
        let bent = haze * 2.2 + wide.truncate() * 0.15;
        let wisp = 0.4 * wide.w + many(bent, 5).w;
        let deep = c.w * (1.9 * wisp).exp();
        let holds = 1.0 - (-deep).exp();
        let own = c.truncate() * (1.0 / c.w) * (1.0 - 0.25 * wisp).max(0.3);
        light = light * held * (1.0 - holds) + own * holds;
        held += (1.0 - held) * holds;
    } else {
        light *= held;
    }
    light += halo;
    if look.inside.z > 0.5 {
        let mut under = look.inside.y * (1.0 - held * look.inside.x) * aired;
        if bare_sky {
            under *= 1.0 - look.inside.x;
        }
        // What that shadow leaves of their light. They stay before the stars.
        let mut day = 1.0;
        if whole > 0.0 && still && off > 1.004 && look.inside.x < 1.0 {
            // The globes throw no shadows on each other: it comes in softly from far away, and
            // is there before the pieces are.
            let first = still_ball(look, bodies[0].place.truncate(), bodies[0].place.w, dir);
            if first.cover > 0.5 {
                let x = look.eye.truncate() + dir * first.far;
                let px = first.far / long * pixel(look);
                let lit = past_egg(&bodies[1], fallen, x, look.sun.truncate(), px);
                let apart = (bodies[1].place - bodies[0].place).truncate().length()
                    / (bodies[0].place.w + bodies[1].place.w);
                day = 1.0 - (1.0 - lit) * smooth(2.6, 2.1, apart);
            }
        }
        light = light * look.inside.x + globe.truncate() * (under * day);
        held = held * look.inside.x + globe.w * under;
    }
    if held < 1e-4 && light.x + light.y + light.z < 1e-4 {
        kill();
    }
    *out = light.extend(held);
}
