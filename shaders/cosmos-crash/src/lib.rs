//! The picture of two worlds that crash: pieces of iron, rock and ice that the Sun shines
//! on and that glow by their own heat (research/notes/planet-crash.md). The host side is
//! `crates/cosmos-crash/src/scene.rs`.
//!
//! 1. `look_cs` (pieces.rs): what each piece looks like now: how hot it is, how much of it
//!    has boiled, how long it has been out in the open. It sorts them into lists: what lies
//!    at a surface and what flies by itself. Nothing else is drawn. Each group of 64 also adds up
//!    what its pieces tell about the two bodies.
//! 2. `gather_cs`, `total_cs`, `bodies_cs` (bodies.rs): from these sums where the two bodies are,
//!    how they turn, and how much light their glow gives off.
//! 3. `sky_vs`: the real stars, as points.
//! 4. `front_vs` (surface.rs): how near the front of thick matter is, for every pixel; once
//!    from the eye, once from the Sun, for shadows.
//! 5. `puff_vs` (surface.rs): every piece at a surface as a soft ball. What lies behind the
//!    front counts less the deeper it lies.
//! 6. Inside another picture, `haze.rs`: vapour and dust fill a box of cells, and each ray
//!    adds up what they glow and throw back. Else `cloud_vs` (thin.rs): vapour, and the dust of what flies by itself, in a small picture.
//! 7. `over_fs` (surface.rs): from these sums the light of each pixel, over the stars. The
//!    heat gives the glow, by one rule. Grain, crust and cracks are painted.
//! 8. `spray_vs` (thin.rs): the drops and stones of what flies by itself; `stone_vs` (stones.rs):
//!    blocks of rock that never melted.

#![no_std]

use spirv_std::arch::{kill, IndexUnchecked};
use spirv_std::glam::{vec2, vec3, vec4, IVec2, UVec2, UVec4, Vec2, Vec3, Vec4};
#[allow(unused_imports)]
pub use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// What `rock.rs` counts with.
pub type R = f32;

pub mod bodies;
pub mod cells;
pub mod chips;
pub mod cloud;
pub mod fell;
pub mod haze;
pub mod ice;
#[path = "../../cosmos-gas/src/made.rs"]
#[allow(dead_code)]
pub mod made;
pub mod molten;
pub mod noise;
pub mod pieces;
#[path = "../../cosmos-gas/src/rock.rs"]
#[allow(dead_code)]
pub mod rock;
pub mod stones;
pub mod surface;
pub mod thin;

pub use made::Table;
use noise::smooth;

pub type Flat = spirv_std::Image!(2D, type = f32, sampled);
pub type Cube = spirv_std::Image!(cube, type = f32, sampled);

/// Colours of hot bodies, as in `cosmos-gas`.
pub const COLOURS: u32 = 512;
pub const COLDEST: f32 = 500.0;
pub const HOTTEST: f32 = 100_000.0;

/// The eye and how things are shown, std140.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Look {
    /// The picture's right, up and ahead, and the eye. In w: the tangents of half the field
    /// of view across and up, the moment that is shown, and units of time in a tick.
    pub right: Vec4,
    pub up: Vec4,
    pub ahead: Vec4,
    pub eye: Vec4,
    /// Pixels across and down, how many pieces are iron, and the mass of one of rock.
    pub size: Vec4,
    /// Towards the Sun, and how bright it is.
    pub sun: Vec4,
    /// How many times cooler than it is hot matter is shown, the logarithm of the light
    /// that is shown as 1, how strongly light grows with the heat (1: as it does), and how
    /// bright the glow is.
    pub glow: Vec4,
    /// How much light a unit of mass on a unit of surface holds back, drops for a piece that
    /// flies by itself, the light of the stars, and how rough the crust is.
    pub more: Vec4,
    /// What lies on this side of a plane is cut away: its normal and its height. All 0:
    /// nothing is.
    pub knife: Vec4,
    /// 1: shadows. 1: colours by what it is made of, in the cut. Units of time since the last
    /// picture. How far the eye is from what it looks at.
    pub how: Vec4,
    /// How wide a piece of iron, of rock and of ice is with nothing pressing on it, and the
    /// number of the first that is ice.
    pub lumps: Vec4,
    /// How many times as heavy as one of rock a piece of iron and one of ice is; how thick
    /// dust and vapour are drawn.
    pub heavy: Vec4,
    /// How bright the drops are. For moons of ice: the sine of half the Sun's angle there, what
    /// one candela on a square metre is worth in the picture, and what is shown as white.
    pub lit: Vec4,
    /// Where the tables of iron, rock and ice begin. The last: twice the number of pieces,
    /// and 1 more if there are tables; else Tillotson's formula counts.
    pub tables: UVec4,
    /// While the two come to rest: where those at x < 0 and those at x > 0 are shown, from
    /// where they are. 1 in the first w: that is so.
    pub aside: [Vec4; 2],
    /// The colour of the ground of the larger and the smaller world.
    pub ground: [Vec4; 2],
    /// Inside another picture: where the globe of each world stands there, and how much of
    /// its light is taken for ground that has not moved.
    pub globe: [Vec4; 2],
    /// The axes of each world's maps. In w: how brightly its colours are lit (0: there is no
    /// map), texels along a face, and 1 if there are clouds.
    pub maps: [Vec4; 6],
    /// The ecliptic's axes. In w: how hot the clouds of rock glow, in thousands of kelvin,
    /// how much of a world they hide, and days since the hit.
    pub home: [Vec4; 3],
    /// How much of the pieces shows, how much of the globes lies under them, 1 inside
    /// another picture, and how large the globe of the smaller world is.
    pub inside: Vec4,
    /// From the middle of the larger world to where it was hit. In w, for moons of ice: the
    /// radius of the larger one.
    pub hit: Vec4,
    /// The box of `haze.rs`: its corner and how wide a cell is.
    pub haze: Vec4,
    /// Cells along each side, steps along a ray, points for each piece, and how much light
    /// a piece holds back there.
    pub cells: Vec4,
}

#[inline]
pub fn at<T: Copy>(list: &[T], i: u32) -> T {
    // SAFETY: every index is below a count that the host has made the buffer for.
    unsafe { *list.index_unchecked(i as usize) }
}

#[inline]
pub fn put<T: Copy>(list: &mut [T], i: u32, x: T) {
    // SAFETY: as in `at`.
    unsafe { *list.index_unchecked_mut(i as usize) = x }
}

pub fn corner(i: u32) -> Vec2 {
    let x = if i == 1 || i == 2 || i == 4 {
        1.0
    } else {
        -1.0
    };
    let y = if i == 2 || i == 4 || i == 5 {
        1.0
    } else {
        -1.0
    };
    vec2(x, y)
}

/// Right, up and ahead from the eye.
pub fn seen(look: &Look, x: Vec3) -> Vec3 {
    let d = x - look.eye.truncate();
    vec3(
        d.dot(look.right.truncate()),
        d.dot(look.up.truncate()),
        d.dot(look.ahead.truncate()),
    )
}

/// Width of a pixel at distance 1.
pub fn pixel(look: &Look) -> f32 {
    2.0 * look.up.w / look.size.y
}

pub fn cut(look: &Look, x: Vec3) -> f32 {
    x.dot(look.knife.truncate()) - look.knife.w
}

pub fn cuts(look: &Look) -> bool {
    look.knife.truncate().dot(look.knife.truncate()) > 0.5
}

/// The colour of something as hot as this and how bright it glows: the light of a hot body,
/// with less contrast than it has.
pub fn glow(look: &Look, colours: &[Vec4], kelvin: f32) -> Vec3 {
    if look.inside.z > 0.5 {
        // As hot as it is, and by the same rule as the clouds of rock that come after.
        // No light cools it here, and what is hottest would soon be colder outside than in.
        let over = (kelvin / 2800.0).max(1.0);
        return molten::hot(kelvin.min(2800.0) * over.powf(0.35));
    }
    // Nothing is shown hotter than this: thin vapour is too hot here anyway, for no light
    // cools it.
    let own = kelvin.min(12_000.0) / look.glow.x;
    let k = own.max(COLDEST).min(HOTTEST);
    let x = (k / COLDEST).ln() / (HOTTEST / COLDEST).ln() * (COLOURS - 1) as f32;
    let i = (x as u32).min(COLOURS - 2);
    let c = at(colours, i);
    let c = c + (at(colours, i + 1) - c) * (x - i as f32);
    let low = (own / COLDEST).min(1.0);
    let low = low * low;
    c.truncate() * (((c.w - look.glow.y) * look.glow.z).exp() * low * low * look.glow.w)
}

/// Where a place is in the picture from the Sun, and how far from it; -1 outside of it.
fn on_shade(lamp: &Look, x: Vec3) -> Vec3 {
    let s = seen(lamp, x);
    let half = 0.5 * lamp.size.x;
    let u = (s.x / (s.z * lamp.right.w) + 1.0) * half;
    let v = (1.0 - s.y / (s.z * lamp.up.w)) * half;
    if u < 3.0 || v < 3.0 || u > 2.0 * half - 4.0 || v > 2.0 * half - 4.0 {
        vec3(-1.0, -1.0, s.z)
    } else {
        vec3(u, v, s.z)
    }
}

fn first(shade: &Flat, u: f32, v: f32) -> f32 {
    let q: Vec4 = shade.fetch(IVec2::new(u as i32, v as i32));
    if q.x > 0.0 {
        1.0 / q.x
    } else {
        1e9
    }
}

/// How much of the Sun reaches a place: sixteen looks at the picture from the Sun, each
/// counted by how near it is, or one would see that picture's cells.
pub fn sunlit(lamp: &Look, shade: &Flat, x: Vec3, soft: f32) -> f32 {
    let s = on_shade(lamp, x);
    if s.x < 0.0 {
        return 1.0;
    }
    let (u, v) = (s.x - 0.5, s.y - 0.5);
    let (i, j) = (u.floor(), v.floor());
    let share = |t: f32, k: u32| {
        let one = 1.0 - t;
        if k == 0 {
            one * one * one / 6.0
        } else if k == 1 {
            (3.0 * t * t * t - 6.0 * t * t + 4.0) / 6.0
        } else if k == 2 {
            (3.0 * one * one * one - 6.0 * one * one + 4.0) / 6.0
        } else {
            t * t * t / 6.0
        }
    };
    let mut sum = 0.0;
    let mut k = 0;
    while k < 16 {
        let (a, b) = (k % 4, k / 4);
        let z = first(shade, i + a as f32 - 0.5, j + b as f32 - 0.5);
        sum += (1.0 - smooth(soft, 2.5 * soft, s.z - z)) * share(u - i, a) * share(v - j, b);
        k += 1;
    }
    sum
}

/// How much of the Sun a ball leaves for a place.
pub fn past_ball(x: Vec3, sun: Vec3, ball: Vec4) -> f32 {
    let d = ball.truncate() - x;
    let along = d.dot(sun);
    if ball.w <= 0.0 || along <= 0.0 {
        return 1.0;
    }
    // The Sun is half a degree wide.
    let soft = 0.0047 * along + 0.006;
    smooth(ball.w - soft, ball.w + soft, (d - sun * along).length())
}

/// The same with one look, for what is small.
pub fn sunlit_once(lamp: &Look, shade: &Flat, x: Vec3) -> f32 {
    let s = on_shade(lamp, x);
    if s.x < 0.0 {
        return 1.0;
    }
    1.0 - smooth(0.05, 0.12, s.z - first(shade, s.x, s.y))
}

/// The same with lengths of its own: behind something by `from` it is still in the Sun, by `to`
/// no more.
pub fn sunlit_by(lamp: &Look, shade: &Flat, x: Vec3, from: f32, to: f32) -> f32 {
    let s = on_shade(lamp, x);
    if s.x < 0.0 {
        return 1.0;
    }
    1.0 - smooth(from, to, s.z - first(shade, s.x, s.y))
}

/// The finished layer over another picture. `share`: how much of it, and pixels of the layer
/// for one of the picture, across and down. A layer of the same size is taken as it is.
#[spirv(fragment)]
pub fn lay_fs(
    #[spirv(frag_coord)] frag: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] share: &Vec4,
    #[spirv(descriptor_set = 0, binding = 1)] layer: &Flat,
    out: &mut Vec4,
) {
    let c: Vec4 = if share.y == 1.0 && share.z == 1.0 {
        layer.fetch(IVec2::new(frag.x as i32, frag.y as i32))
    } else {
        // Between the four nearest pixels. Light and cover are kept multiplied, so a mean of
        // them has no dark edge.
        let size: UVec2 = layer.query_size_lod(0);
        let last = IVec2::new(size.x as i32 - 1, size.y as i32 - 1);
        let x = (frag.x * share.y - 0.5).max(0.0);
        let y = (frag.y * share.z - 0.5).max(0.0);
        let (i, j) = ((x as i32).min(last.x), (y as i32).min(last.y));
        let (k, l) = ((i + 1).min(last.x), (j + 1).min(last.y));
        let (a, b) = (x - i as f32, y - j as f32);
        let (a, b) = (a.min(1.0), b.min(1.0));
        let near = |x: i32, y: i32| -> Vec4 { layer.fetch(IVec2::new(x, y)) };
        let above = near(i, j) * (1.0 - a) + near(k, j) * a;
        let below = near(i, l) * (1.0 - a) + near(k, l) * a;
        above * (1.0 - b) + below * b
    };
    if c.w <= 0.0 && c.x + c.y + c.z <= 0.0 {
        kill();
    }
    *out = c * share.x;
}

#[spirv(vertex)]
pub fn full_vs(#[spirv(vertex_index)] i: u32, #[spirv(position)] out: &mut Vec4) {
    let x = if i == 1 { 3.0 } else { -1.0 };
    let y = if i == 2 { 3.0 } else { -1.0 };
    *out = vec4(x, y, 0.0, 1.0);
}

#[spirv(vertex)]
pub fn sky_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] stars: &[Vec4],
    #[spirv(position)] out: &mut Vec4,
    out_uv: &mut Vec2,
    out_light: &mut Vec4,
) {
    let d = at(stars, 2 * instance).truncate();
    let z = d.dot(look.ahead.truncate());
    let c = corner(vertex) * 1.7;
    let wide = 0.85 * pixel(look);
    let x = d.dot(look.right.truncate()) / z.max(1e-3) + c.x * wide;
    let y = d.dot(look.up.truncate()) / z.max(1e-3) + c.y * wide;
    *out = if z < 0.05 {
        vec4(2.0, 2.0, 0.0, 1.0)
    } else {
        vec4(x / look.right.w, y / look.up.w, 0.5, 1.0)
    };
    *out_uv = c;
    *out_light = at(stars, 2 * instance + 1) * look.more.z;
}

#[spirv(fragment)]
pub fn sky_fs(uv: Vec2, own: Vec4, out: &mut Vec4) {
    let light = (-uv.dot(uv) / 0.6).exp();
    if light < 1e-3 {
        kill();
    }
    *out = (own.truncate() * light).extend(0.0);
}
