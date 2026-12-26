//! From light to a picture: an exposure made of several looks, the glare of
//! what is very bright (`spread.rs`, as for the Sun), and film.

use crate::{shape, Flat};
use spirv_std::glam::{vec2, vec3, IVec2, Vec2, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::Sampler;

#[path = "../../cosmos-sun/src/spread.rs"]
#[allow(dead_code)]
pub mod spread;

/// One of several looks, added to the others.
#[spirv(fragment)]
pub fn gather_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 0, binding = 0)] one: &Flat,
    #[spirv(uniform, descriptor_set = 0, binding = 1)] share: &Vec4,
    out: &mut Vec4,
) {
    let c: Vec4 = one.fetch(IVec2::new(at.x as i32, at.y as i32));
    // What is not a number would stay.
    let c = c.truncate().max(Vec3::ZERO).min(Vec3::splat(3e4));
    *out = (c * share.x).extend(share.x);
}

/// Film: how light becomes a colour on the screen. Very bright colours go to
/// white, as on real film, because each layer sees a bit of the others.
#[spirv(fragment)]
pub fn develop_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(descriptor_set = 0, binding = 0)] sharp: &Flat,
    #[spirv(descriptor_set = 0, binding = 1)] soft: &Flat,
    #[spirv(descriptor_set = 0, binding = 2)] smp: &Sampler,
    #[spirv(uniform, descriptor_set = 0, binding = 3)] all: &[Vec4; 2],
    out: &mut Vec4,
) {
    let film = all[0];
    let uv: Vec2 = vec2(at.x * film.x, at.y * film.y);
    let c: Vec4 = sharp.sample_by_lod(*smp, uv, 0.0);
    let g: Vec4 = soft.sample_by_lod(*smp, uv, 0.0);
    // The copies add up to more or less than all of the light.
    let g = g.truncate() * all[1].w;
    let c = (c.truncate() * (1.0 - film.z) + g * film.z) * film.w;
    let c = c.max(Vec3::ZERO);
    let l = c.dot(vec3(0.2126, 0.7152, 0.0722));
    if all[1].x > 0.5 && all[1].y > 0.0 {
        // The camera of the accurate look, `hole::camera` on the processor. It is
        // harder than an eye, as film for a dark room, and keeps the colour. Then
        // each of the three colours fills up by itself, as the layers of film do:
        // what is very bright goes to white.
        let c = c * all[1].y * (l * all[1].y).max(1e-9).powf(all[1].z - 1.0);
        let m = vec3(1.0 - (-c.x).exp(), 1.0 - (-c.y).exp(), 1.0 - (-c.z).exp());
        *out = on_screen(m, at);
        return;
    }
    if all[1].x > 0.5 {
        // Twice the light is shown twice as bright, up to where the screen ends.
        // What is brighter is white, and a colour that is too strong for the screen
        // gets as much white as it needs to keep its brightness.
        let shown = l.min(1.0);
        let full = c * (shown / l.max(1e-9));
        let most = full.x.max(full.y).max(full.z);
        let keep = if most > 1.0 {
            (1.0 - shown) / (most - shown)
        } else {
            1.0
        };
        let m = Vec3::splat(shown) + (full - Vec3::splat(shown)) * keep;
        *out = on_screen(m, at);
        return;
    }
    // Film is harder than an eye: dark places get darker.
    let hard = (l * 1.6 + 1e-5).powf(0.22).min(1.5);
    let (c, l) = (c * hard, l * hard);
    // And its colours are a bit stronger.
    let c = (c * 1.5 - Vec3::splat(0.5 * l)).max(Vec3::ZERO);
    let k = 1.0 + 0.5 * l;
    let shown = 1.0 - 1.0 / (k * k);
    // A colour keeps its hue. What is too bright for it goes to white.
    let full = c * (shown / l.max(1e-6));
    let most = full.x.max(full.y).max(full.z);
    let over = most - shown;
    // Softly from 0.7 on, never above 1.
    let limit = if most > 0.7 {
        0.7 + 0.3 * (1.0 - (-(most - 0.7) / 0.3).exp())
    } else {
        most
    };
    let keep = if over > 1e-5 {
        ((limit - shown) / over).max(0.0).min(1.0)
    } else {
        1.0
    };
    let m = (Vec3::splat(shown) + (full - Vec3::splat(shown)) * keep)
        .max(Vec3::ZERO)
        .min(Vec3::ONE);
    *out = on_screen(m, at);
}

/// Half a step of noise hides the bands of dark gradients. The factor is the slope
/// of the screen's curve.
fn on_screen(m: Vec3, at: Vec4) -> Vec4 {
    let m = m.max(Vec3::ZERO).min(Vec3::ONE);
    let n = (shape::hash(at.x as i32, at.y as i32, 1) - 0.5) / 255.0;
    let step = vec3(m.x.sqrt(), m.y.sqrt(), m.z.sqrt()) * 1.9 + Vec3::splat(0.077);
    (m + step * n).extend(1.0)
}
