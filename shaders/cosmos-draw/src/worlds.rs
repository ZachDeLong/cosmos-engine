//! The planets of the flight (docs/FLIGHT.md, ADR-054), and the light of the
//! asteroids behind them. The Sun and other stars are in `shaders/cosmos-sun`.
//!
//! The host (`cosmos-viewer/src/flight_draw.rs`) works out in f64 where each is
//! on the image and hands over only what is measured from the camera. A body is
//! five `vec4`:
//!
//! ```text
//! left, bottom, right, top of its quad on the image, from -1 to 1
//! centre from the camera, radius
//! centre on the image and radius in pixels, depth: 1 close by, 0 at infinity
//! colour, how much of the dot is left
//! towards the Sun, 0
//! ```
//!
//! A body has one plain colour. No map is shown, and none is claimed.

use crate::{daylight, pass_sphere, quad_corner, ray, Frame};
use spirv_std::glam::{vec4, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;

const WORDS: u32 = 5;

/// Pixels of a 1080-line image. Dots keep their size above that.
fn scale(frame: &Frame) -> f32 {
    (frame.p0.y / 1080.0).max(0.75)
}

#[spirv(vertex(entry_point_name = "world_vs"))]
pub fn world_vs(
    #[spirv(vertex_index)] vertex_index: u32,
    #[spirv(instance_index)] instance_index: u32,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] worlds: &[Vec4],
    #[spirv(position)] out_pos: &mut Vec4,
    #[spirv(flat)] out_which: &mut u32,
) {
    let i = (instance_index * WORDS) as usize;
    let quad = worlds[i];
    let depth = worlds[i + 2].w;
    let corner = quad_corner(vertex_index) * 0.5;
    let x = quad.x + (quad.z - quad.x) * (corner.x + 0.5);
    let y = quad.y + (quad.w - quad.y) * (corner.y + 0.5);
    *out_pos = vec4(x, y, depth, 1.0);
    *out_which = instance_index;
}

/// The disc in its true size, and a dot while that is too small to see.
#[spirv(fragment(entry_point_name = "world_fs"))]
pub fn world_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] worlds: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(flat)] which: u32,
    out: &mut Vec4,
) {
    let i = (which * WORDS) as usize;
    let (ball, spot, color) = (worlds[i + 1], worlds[i + 2], worlds[i + 3]);
    let sun = worlds[i + 4];
    let dir = ray(frame, at).normalize();
    let hit = pass_sphere(frame, dir, ball);
    let cover = ((1.0 - hit.miss) / hit.pixel + 0.5).max(0.0).min(1.0);
    let facing = (-hit.normal.dot(dir)).max(0.0);
    let own = color.truncate();
    let mut disc = own * (0.012 + 1.2 * daylight(hit.normal.dot(sun.truncate())));
    disc *= 0.72 + 0.28 * facing.sqrt();
    let off = Vec3::new(at.x - spot.x, at.y - spot.y, 0.0).length();
    let round = (2.4 * scale(frame) - off + 0.5).max(0.0).min(1.0) * color.w;
    // It lies over the ball, or it would be a ring around it.
    let hides = cover + (1.0 - cover) * round;
    if hides <= 0.004 {
        spirv_std::arch::kill();
    }
    let ball = disc * cover;
    *out = (ball + (own - ball) * round).extend(hides);
}

/// The light of the asteroids: `image` holds two planes of counters, those bound
/// to the Sun and the others. What is solid is drawn over it.
#[spirv(fragment(entry_point_name = "dust_fs"))]
pub fn dust_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] image: &[u32],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    out: &mut Vec4,
) {
    let row = frame.p0.x as u32;
    let i = at.y as u32 * row + at.x as u32;
    let bound = image[i as usize] as f32;
    let free = image[(i + row * frame.p0.y as u32) as usize] as f32;
    let rgb = frame.inner.truncate() * bound + frame.mark.truncate() * free;
    *out = (rgb * frame.light.x).extend(0.0);
}
