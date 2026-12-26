//! The disc: how fast it goes, how its light is shifted and how its heat falls
//! off are worked out. Its texture is made up: patches that are born, wound up by
//! the true speeds of circles around the hole, and gone after a turn or two.

use crate::{glow, mix, shape, within, Flat, Hit, Look, Volume, PI, TAU};
use spirv_std::glam::{vec2, vec3, vec4, IVec2, Vec2, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::Sampler;

/// The map's radii: the logarithm of the radius goes down it.
fn from_row(look: &Look, v: f32) -> f32 {
    let (a, b) = ((0.97 * look.disc.x).ln(), (1.04 * look.disc.y).ln());
    (a + (b - a) * v).exp()
}

fn to_row(look: &Look, r: f32) -> (f32, f32) {
    let (a, b) = ((0.97 * look.disc.x).ln(), (1.04 * look.disc.y).ln());
    ((r.ln() - a) / (b - a), 1.0 / (b - a))
}

/// Places in the table of the disc's heat (`disc_heat` on the host).
pub const HEATS: u32 = 1024;

/// How much of the disc may fade at its outer edge, as a logarithm of the radius.
pub const FADES: f32 = 0.05;

/// How hot the disc's light is at some radius, and how much of the light of a
/// black body as hot as that there is. The table goes with the square root of the
/// logarithm of the radius, since at the inner edge the heat begins like a root.
fn heat_at(look: &Look, heat: &[Vec4], r: f32) -> Vec4 {
    let part = (r / look.disc.x).max(1.0).ln() / (look.disc.y / look.disc.x).ln();
    let x = (part.sqrt() * (HEATS - 1) as f32).min(HEATS as f32 - 1.001);
    let k = x as u32;
    heat[k as usize].lerp(heat[(k + 1) as usize], x - k as f32)
}

/// Light of the disc where a ray meets it, and how much of what is behind it
/// shines through. `gx`, `gy`: how the angle around the axis and the logarithm of
/// the radius change from pixel to pixel. `fades`: over how much of the logarithm of
/// the radius the outer edge fades, 0 for one of several rays of a pixel.
#[allow(clippy::too_many_arguments)]
pub fn meet(
    look: &Look,
    colours: &[Vec4],
    heat: &[Vec4],
    map: &Flat,
    wrap: &Sampler,
    hit: &Hit,
    gx: Vec2,
    gy: Vec2,
    fades: f32,
) -> (Vec3, f32) {
    let r = 1.0 / hit.u;
    let round = hit.way.y.atan2(hit.way.x) + hit.wind;
    let (row, per) = to_row(look, r);
    let to = |g: Vec2| {
        let (x, y) = (g.x / TAU, g.y * per);
        vec2(x.max(-0.2).min(0.2), y.max(-0.3).min(0.3))
    };
    let turns = round / TAU;
    let at = vec2(turns - turns.floor(), row);
    let m: Vec4 = map.sample_by_gradient(*wrap, at, to(gx), to(gy));
    let own = heat_at(look, heat, r);
    let shown = mix(1.0, hit.shift, look.light.w);
    let hot = own.x * (1.0 + look.surface.y * (m.y - 0.5)) * shown;
    if look.light.x > 0.5 {
        // Nothing shines through it. Its light is darker where it is seen at a
        // slant (Chandrasekhar 1950).
        let edge = mix(1.0, 0.5 + 0.75 * hit.slant, look.surface.x);
        // Where it is cut off it fades over the last pixel, and what is behind it
        // shows: `follow` lets the ray go on from there.
        let wide = fades.max(1e-6).min(FADES);
        let there = within((look.disc.y / r).ln() / wide);
        return (glow(look, colours, hot) * (own.y * edge * there), 1.0 - there);
    }
    // For the film: gas with a thickness, full of holes, and a little of it hangs
    // high above the rest. All of it is met at one place.
    let inner = look.disc.x;
    let rim = shape::step(inner, 1.03 * inner, r);
    let high = 0.55 + 0.9 * m.z;
    let mist = look.surface.w * 3.2 * (0.35 + 0.65 * m.x * 6.0).min(2.0);
    let thick = rim * (look.disc.w * 6.0 * m.x * high + mist);
    // What stands above one piece of the disc, over the slant of the ray.
    let dark = (-thick * 0.4 * TAU.sqrt() / hit.slant.max(0.02)).exp();
    (glow(look, colours, hot) * (1.0 - dark), dark)
}

fn noise(volume: &Volume, wrap: &Sampler, p: Vec3) -> Vec4 {
    volume.sample_by_lod(*wrap, p * (1.0 / shape::PERIOD as f32), 0.0)
}

/// Noise that is born, wound up by the speeds of circles, and gone after so many
/// turns, for a place on the disc. Patches at different radii live as long as
/// suits them: two rings of them overlap everywhere, each at two ages. `at`: the
/// angle, the radius, the time and the hole's spin. `knots`: small clumps, or else threads and arms.
fn patches(volume: &Volume, wrap: &Sampler, at: Vec4, turns: f32, knots: bool) -> Vec4 {
    let (phi, r, time, a) = (at.x, at.y, at.z, at.w);
    let log = r.ln();
    let omega = 1.0 / (r * r.sqrt() + a);
    let ring = (log - 6f32.ln()) / 0.42 + 8.0;
    let low = ring.floor();
    let kind = if knots { 40 } else { 0 };
    let mut sum = Vec4::ZERO;
    let mut weight = 0.0f32;
    let mut k = 0;
    while k < 4 {
        let (zone, half) = (low + (k & 1) as f32, (k >> 1) as f32);
        k += 1;
        let share = shape::step(0.0, 1.0, 1.0 - (ring - zone).abs());
        let middle = 6.0 * ((zone - 8.0) * 0.42).exp();
        let life = turns * TAU * (middle * middle.sqrt() + a);
        let x = time / life + 0.5 * half + shape::hash(zone as i32, 7 + kind, 3);
        let born = x.floor();
        let age = x - born;
        let wave = (PI * age).sin();
        let w = share * wave * wave;
        if w < 1e-3 {
            continue;
        }
        let seed =
            |j: i32| shape::hash(zone as i32 * 2 + half as i32, born as i32, j + kind) * 32.0;
        let own = phi - omega * age * life;
        let (sn, cs) = (own.sin(), own.cos());
        // Few large patches, on a circle through the noise. They also push the
        // small ones about, so that nothing runs even.
        let big = noise(
            volume,
            wrap,
            vec3(1.7 * cs + seed(1), 1.7 * sn + seed(2), 3.2 * log + seed(3)),
        );
        let turn = own / TAU * 32.0;
        let n = if knots {
            let turn = turn + 1.1 * big.x;
            let log = log + 0.10 * big.y;
            let some = vec3(turn + seed(4), 5.5 * log + seed(5), seed(6));
            let some = noise(volume, wrap, some);
            let turn = turn + 0.5 * some.w;
            let log = log + 0.035 * some.z;
            let small = vec3(3.0 * turn + seed(7), 17.0 * log + seed(8), seed(9));
            let fine = vec3(8.0 * turn + seed(10), 46.0 * log + seed(11), seed(12));
            let last = vec3(20.0 * turn + seed(13), 110.0 * log + seed(14), seed(15));
            let small = noise(volume, wrap, small);
            let fine = noise(volume, wrap, fine);
            let last = noise(volume, wrap, last);
            // Rough in some places and calm in others.
            let rough = within(0.55 + 0.9 * some.z);
            some * 0.75 + (small * 0.75 + fine * 0.55 + last * 0.35) * rough
        } else {
            let turn = turn + 0.7 * big.w;
            let log = log + 0.05 * big.z;
            let some = vec3(turn + seed(4), 7.0 * log + seed(5), seed(6));
            let thin = vec3(2.0 * turn + seed(7), 24.0 * log + seed(8), seed(9));
            big * 0.95 + noise(volume, wrap, some) * 0.7 + noise(volume, wrap, thin) * 0.5
        };
        sum += n * w;
        weight += w * w;
    }
    sum * (1.0 / weight.max(1e-4).sqrt())
}

/// The disc from above. Red: how much gas, green: how hot against what it should
/// be there, blue: how thick.
#[spirv(fragment)]
pub fn map_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 1)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 2)] wrap: &Sampler,
    #[spirv(uniform, descriptor_set = 0, binding = 3)] size: &Vec4,
    out: &mut Vec4,
) {
    let phi = at.x / size.x * TAU;
    let r = from_row(look, at.y / size.y);
    let place = vec4(phi, r, look.clocks.z, look.hole.x);
    let arms = patches(volume, wrap, place, 1.1, false);
    let knots = patches(volume, wrap, place, 0.42, true);
    let strong = look.surface.z;
    // Out from the hole: 0 at the inner edge, 1 at the outer one.
    let (inner, outer) = (look.disc.x, look.disc.y);
    let far = within((r - inner) / (outer - inner));
    // Bright threads where one kind of noise crosses zero, near the hole.
    let thread = within(1.0 - 2.4 * (arms.y + 0.35 * knots.y).abs());
    let thread = thread * thread * (1.0 - shape::step(0.05, 0.5, far));
    let clump = 0.95 * arms.x + mix(0.8, 1.35, far) * knots.x;
    // Torn at its outer edge: the more noise the farther out.
    let end = r * (1.0 - 0.20 * arms.w - 0.12 * knots.w);
    let rim = 1.0 - shape::step(0.62 * outer, 0.98 * outer, end);
    let holes = shape::step(-1.25, -0.35, arms.x * 0.8 + knots.x * mix(0.5, 1.0, far));
    let gas = (strong * (1.1 * clump + 0.7 * thread) - 0.2).exp()
        * rim
        * mix(1.0, holes, strong.min(1.0));
    let hot = 0.5 + 0.5 * strong * (0.42 * knots.z + 0.22 * arms.z + 0.62 * thread + 0.12 * clump);
    let high = 0.5 + 0.28 * knots.w + 0.22 * clump;
    // Red holds up to 6 times the usual.
    *out = vec4(within(gas / 6.0), within(hot), within(high), 1.0);
}

/// A copy of half the size.
#[spirv(fragment)]
pub fn half_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 0, binding = 0)] larger: &Flat,
    out: &mut Vec4,
) {
    let (x, y) = (at.x as i32 * 2, at.y as i32 * 2);
    let a: Vec4 = larger.fetch(IVec2::new(x, y));
    let b: Vec4 = larger.fetch(IVec2::new(x + 1, y));
    let c: Vec4 = larger.fetch(IVec2::new(x, y + 1));
    let d: Vec4 = larger.fetch(IVec2::new(x + 1, y + 1));
    *out = (a + b + c + d) * 0.25;
}
