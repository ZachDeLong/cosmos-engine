//! Fewer rays for the same picture. From pixel to pixel, what a ray meets changes
//! evenly almost everywhere. So one ray is followed for every few pixels each way
//! (`trace_cs`), and each square between four of them is judged (`judge_cs`): did all
//! rays around it meet the same things in the same order, and does what they met
//! change so evenly that a curve of the third degree through them is as good as a ray?
//! Pixels in such a square take the curve ([`found`]). At every edge of the disc and
//! of the shadow, around the ring of light and wherever else that does not hold, each
//! pixel's own ray is followed as before.

use crate::{follow, sight, start, within, Found, Hit, Look, HITS, NONE};
use spirv_std::glam::{vec2, vec3, vec4, UVec3, Vec2, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// Places of a ray in the buffer: what it met of the disc, then the sky.
const NODE: u32 = HITS as u32 + 1;
/// How far off a pixel's place on the disc or the sky may be, in pixels.
const OFF: f32 = 0.02;
/// On the disc this is good too, as an angle or a share of the radius: a fifteenth of
/// a texel of its map.
const LITTLE: f32 = 5e-5;
/// A pixel takes no curve where its light's way around the hole changes by more than
/// this from pixel to pixel. `hole_fs` looks for 0.35.
const EVEN: f32 = 0.2;

/// Rays in a row, and pixels from one to the next.
fn grid(look: &Look) -> (u32, u32) {
    (look.more.w as u32, look.more.z as u32)
}

/// One ray for each corner of the squares, and one more row of them all around.
#[spirv(compute(threads(8, 8)))]
pub fn trace_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] nodes: &mut [Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] keys: &mut [u32],
) {
    let (wide, step) = grid(look);
    let own = id.y * wide + id.x;
    if id.x >= wide || own >= keys.len() as u32 {
        return;
    }
    let to = |k: u32| (k as f32 - 1.0) * step as f32 + 0.5;
    let at = vec2(to(id.x) + look.size.z, to(id.y) + look.size.w);
    let ray = follow(look, sight(look, at), look.more.y);
    let first = own * NODE;
    let mut k = 0;
    while k < HITS {
        let h = ray.hits[k];
        nodes[(first + k as u32) as usize] = vec4(h.u, h.way.x, h.way.y, h.wind);
        k += 1;
    }
    nodes[(first + HITS as u32) as usize] = ray.from.extend(ray.sweep);
    keys[own as usize] = ray.key;
}

/// How far a curve through four points in a row may be off between the middle two,
/// for four numbers at once. With one more point at each end that is known well.
fn off(f: [Vec4; 6], more: bool) -> Vec4 {
    if more {
        let a = f[0] - f[1] * 4.0 + f[2] * 6.0 - f[3] * 4.0 + f[4];
        let b = f[1] - f[2] * 4.0 + f[3] * 6.0 - f[4] * 4.0 + f[5];
        a.abs().max(b.abs()) * 0.05
    } else {
        ((f[4] - f[1]) - (f[3] - f[2]) * 3.0).abs() * 0.0625
    }
}

/// How much the narrower way across a pixel covers, squared, from how two or three
/// numbers change along the pixel's two sides.
fn narrow(a: f32, b: f32, c: f32) -> f32 {
    let long = 0.5 * (a + c + ((a - c) * (a - c) + 4.0 * b * b).sqrt());
    (a * c - b * b).max(0.0) / long.max(1e-30)
}

/// Can the pixels of a square take the curve? 0 if not. Else what all rays around it
/// met: how often the disc, whether the sky, and how many times each had crossed the
/// disc's plane before.
#[spirv(compute(threads(8, 8)))]
pub fn judge_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] nodes: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] keys: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] marks: &mut [u32],
) {
    let (wide, step) = grid(look);
    let cells = wide - 3;
    let own = id.y * cells + id.x;
    if id.x >= cells || own >= marks.len() as u32 {
        return;
    }
    let high = keys.len() as u32 / wide;
    let first = id.y * wide + id.x;
    let key = keys[first as usize];
    let mut same = true;
    let mut k = 1;
    while k < 16 {
        same = same && keys[(first + (k >> 2) * wide + (k & 3)) as usize] == key;
        k += 1;
    }
    marks[own as usize] = 0;
    if !same {
        return;
    }
    let count = key & 3;
    let sky = key & 4 != 0;
    // Along two rows and two columns through the middle.
    let mut good = true;
    let mut part = 0;
    while part < NODE {
        let seen = part < count || part == HITS as u32;
        let from = first * NODE + part;
        let mut error = [Vec4::ZERO; 2];
        let mut line = 0;
        while line < 4 && seen {
            let along = line < 2;
            let beside = 1 + (line & 1);
            // Of the first of the six points, and to the next.
            let (at, by) = if along { (id.x, 1) } else { (id.y, wide) };
            let begin = first + beside * (if along { wide } else { 1 });
            let end = if along { wide } else { high };
            let mut more = at >= 1 && at + 4 < end;
            if more {
                more = keys[(begin - by) as usize] == key && keys[(begin + 4 * by) as usize] == key;
            }
            let mut f = [Vec4::ZERO; 6];
            let mut i = 0;
            while i < 6 {
                if more || (i > 0 && i < 5) {
                    f[i as usize] = nodes[((begin + i * by - by) * NODE + part) as usize];
                }
                i += 1;
            }
            let e = off(f, more);
            let which = (line >> 1) as usize;
            error[which] = error[which].max(e);
            line += 1;
        }
        if seen {
            let (one, row) = (from + (1 + wide) * NODE, wide * NODE);
            let a = nodes[one as usize];
            let b = nodes[(one + NODE) as usize];
            let c = nodes[(one + row) as usize];
            let d = nodes[(one + row + NODE) as usize];
            let gx = (b - a + d - c) * (0.5 / step as f32);
            let gy = (c - a + d - b) * (0.5 / step as f32);
            let e = error[0] + error[1];
            if part < count {
                let u = a.x.max(1e-9);
                let way = vec2(a.y, a.z);
                let round = |g: Vec4| way.x * g.z - way.y * g.y + g.w;
                let x = vec2(round(gx), gx.x / u);
                let y = vec2(round(gy), gy.x / u);
                let e = vec2(e.y + e.z + e.w, e.x / u);
                let thin = narrow(x.dot(x), x.dot(y), y.dot(y));
                let e2 = e.dot(e);
                good = good && (e2 < OFF * OFF * thin || e2 < LITTLE * LITTLE);
            } else {
                good = good && gx.w.abs() + gy.w.abs() < EVEN;
                if sky {
                    // At each corner, as the sky may be folded over within the square:
                    // there a star is as bright as can be, and a hair's breadth counts.
                    let e = e.truncate();
                    let middle = (a + d).truncate();
                    let (mut least, mut most) = (1e30f32, -1e30f32);
                    let mut k = 0;
                    while k < 4 {
                        let at = one + (k & 1) * NODE + (k >> 1) * row;
                        let x = nodes[(at + NODE) as usize] - nodes[(at - NODE) as usize];
                        let y = nodes[(at + row) as usize] - nodes[(at - row) as usize];
                        let part = 0.5 / step as f32;
                        let (x, y) = (x.truncate() * part, y.truncate() * part);
                        let thin = narrow(x.dot(x), x.dot(y), y.dot(y));
                        let side = if x.cross(y).dot(middle) < 0.0 { -thin } else { thin };
                        least = least.min(side);
                        most = most.max(side);
                        k += 1;
                    }
                    let thin = if least > 0.0 { least } else { -most };
                    good = good && e.dot(e) < OFF * OFF * thin;
                }
            }
        }
        part += 1;
    }
    if !good {
        return;
    }
    // Which crossings of the plane met the disc: `Found::key`.
    let mut orders = 0;
    let mut n = 0;
    let mut k = 0;
    while k < 9 {
        let class = (key >> (3 + 3 * k)) & 7;
        if (class == 2 || class == 3) && n < HITS as u32 {
            orders |= k << (4 + 4 * n);
            n += 1;
        }
        k += 1;
    }
    marks[own as usize] = 8 | (key & 7) | orders;
}

/// Weights of four points in a row for a place `t` of the way from the second to the
/// third: the one curve of the third degree through all four.
fn weights(t: f32) -> Vec4 {
    let (a, b, c) = (t + 1.0, t - 1.0, t - 2.0);
    vec4(
        -t * b * c / 6.0,
        a * b * c * 0.5,
        -a * t * c * 0.5,
        a * t * b / 6.0,
    )
}

/// What a pixel's ray met, by its own way or from those around it. `at`: the middle of
/// the pixel, and `middle` where in it this picture looks.
pub fn found(look: &Look, nodes: &[Vec4], marks: &[u32], at: Vec2, middle: Vec2) -> Found {
    let (wide, step) = grid(look);
    let dir = sight(look, middle);
    let mut mark = 0;
    let (x, y) = (at.x as u32, at.y as u32);
    if step > 0 {
        mark = marks[((y / step) * (wide - 3) + x / step) as usize];
    }
    if mark == 0 {
        return follow(look, dir, look.more.y);
    }
    let first = ((y / step) * wide + x / step) * NODE;
    let (count, sky) = (mark & 3, mark & 4 != 0);
    let across = weights((x % step) as f32 / step as f32);
    let down = weights((y % step) as f32 / step as f32);
    let mut all = [Vec4::ZERO; NODE as usize];
    let mut j = 0;
    while j < 4 {
        let row = first + j * wide * NODE;
        let w = if j == 0 {
            down.x
        } else if j == 1 {
            down.y
        } else if j == 2 {
            down.z
        } else {
            down.w
        };
        let mut part = 0;
        while part < NODE {
            if part < count || part == HITS as u32 {
                let k = row + part;
                let sum = nodes[k as usize] * across.x
                    + nodes[(k + NODE) as usize] * across.y
                    + nodes[(k + 2 * NODE) as usize] * across.z
                    + nodes[(k + 3 * NODE) as usize] * across.w;
                all[part as usize] += sum * w;
            }
            part += 1;
        }
        j += 1;
    }
    let (hole, walk, e) = start(look, dir);
    // How fast the ray goes through the disc's plane, from what stays the same.
    let through = (walk.ray.k - walk.ray.l * walk.ray.l).max(0.0).sqrt();
    let mut hits = [NONE; HITS];
    let mut k = 0;
    while k < count {
        let own = all[k as usize];
        let shift = hole.shift(own.x, e, walk.ray.l);
        hits[k as usize] = Hit {
            u: own.x,
            way: vec2(own.y, own.z).normalize(),
            wind: own.w,
            shift,
            slant: within(shift * through * own.x),
            order: ((mark >> (4 + 4 * k)) & 15) as f32,
        };
        k += 1;
    }
    let last = all[HITS];
    Found {
        hits,
        count: count as usize,
        from: if sky {
            last.truncate().normalize()
        } else {
            vec3(0.0, 0.0, 1.0)
        },
        sky,
        energy: e,
        sweep: last.w,
        key: 0,
    }
}
