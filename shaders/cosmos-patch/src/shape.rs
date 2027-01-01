//! What the pieces look like, made once when the mode opens
//! (research/notes/ring-pieces.md, section 2): some thirty lumps of broken
//! ice, and a block of frost that repeats.
//!
//! A lump is one height for every direction from its middle, on the six sides of
//! a cube. `lump_cs` works it out, `slump_cs` takes away what is too steep,
//! `slope_cs` writes it with its slope, `hollow_cs` how much of the sky
//! its own relief leaves open, `grain_cs` the block of frost, and `smaller_cs`
//! and `coarser_cs` their smaller levels.
//!
//! The simulation's sphere has radius 1. No lump leaves the shell from
//! [`LEAST`] to [`MOST`].

use super::*;

/// The drawn surface is nowhere further in or out than this.
pub const LEAST: f32 = 0.76;
pub const MOST: f32 = 1.16;
/// Different lumps. Each piece takes one of them, turned its own way.
pub const SHAPES: u32 = 32;

type Lumps = Image!(cube, type = f32, sampled, arrayed);
type Layers = Image!(2D, type = f32, sampled, arrayed);
type Block = Image!(3D, type = f32, sampled);
type OutLumps = Image!(2D, format = rgba16f, sampled = false, arrayed);
type OutHollows = Image!(2D, format = rgba8, sampled = false, arrayed);
type OutBlock = Image!(3D, format = rgba8_snorm, sampled = false);

/// (texels along a side of the level that is written, for `slump_cs` how many
/// texels away to look, the first face to do, 0), and what makes
/// each lump as large on the screen as its sphere, four to a row.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Bake {
    pub level: Vec4,
    pub scale: [Vec4; 8],
}

fn luck(k: u32, i: u32) -> f32 {
    hash(k.wrapping_mul(0x9e37_79b1) ^ i.wrapping_mul(0x85eb_ca77) ^ 0x51_7cc1)
}

fn some_way(k: u32, i: u32) -> Vec3 {
    let z = 2.0 * luck(k, 3 * i) - 1.0;
    let a = 6.283_185_3 * luck(k, 3 * i + 1);
    let r = (1.0 - z * z).max(0.0).sqrt();
    vec3(r * a.cos(), r * a.sin(), z)
}

/// Direction through the middle of a texel of side `face`, as cards have it.
fn toward(face: u32, s: f32, t: f32) -> Vec3 {
    let v = if face == 0 {
        vec3(1.0, -t, -s)
    } else if face == 1 {
        vec3(-1.0, -t, s)
    } else if face == 2 {
        vec3(s, 1.0, t)
    } else if face == 3 {
        vec3(s, -1.0, -t)
    } else if face == 4 {
        vec3(s, -t, 1.0)
    } else {
        vec3(-s, -t, -1.0)
    };
    v.normalize()
}

fn turbulent(p: Vec3, octaves: u32, keep: f32) -> f32 {
    let (mut sum, mut high) = (0.0, 0.5);
    let mut x = p;
    let mut k = 0;
    while k < octaves {
        sum += high * (2.0 * noise(x) - 1.0);
        high *= keep;
        // Turned, so that the lattice does not show.
        x = vec3(
            1.62 * x.y - 1.18 * x.z,
            -1.62 * x.x + 0.71 * x.y + 0.98 * x.z,
            1.18 * x.x + 0.98 * x.y + 1.32 * x.z,
        ) + vec3(17.3, 9.1, 5.7);
        k += 1;
    }
    sum
}

/// A stone of reach 1 around the origin: how high it stands over a plane through
/// its middle at the offset `d`, 0 outside. It has blunt corners.
fn stone(d: Vec3, k: u32, i: u32) -> f32 {
    let a = some_way(k, i + 40);
    let b = a.cross(some_way(k, i + 80)).normalize();
    let c = a.cross(b);
    let q = vec3(d.dot(a).abs(), d.dot(b).abs(), d.dot(c).abs());
    let r = 0.55 * q.x.max(q.y).max(q.z) * 1.25 + 0.45 * d.length();
    let r = r * (1.0 + 0.25 * (luck(k, i + 7) - 0.5));
    let r2 = r * r;
    (1.0 - r2 * r2).max(0.0).sqrt()
}

/// The kinds of lumps, in this order: slabs, splinters, blocks with broken faces,
/// worn ones, blocks that lost a large piece, and heaps of smaller blocks. Each
/// number is the first lump of the next kind.
const SLABS: u32 = 5;
const LONG: u32 = 10;
const BLOCKS: u32 = 18;
const WORN: u32 = 20;
const BITTEN: u32 = 24;

/// How far out a line from the middle leaves a block, `least` if it misses it. The
/// middle of the block is `c` away, its half sides are `half`. Where the line only
/// grazes it, less, so that no wall stands straight up.
fn leaves_block(m: Vec3, c: Vec3, half: Vec3, least: f32, k: u32, i: u32) -> f32 {
    let a = some_way(k, i);
    let b = a.cross(some_way(k, i + 1)).normalize();
    let axes = [a, b, a.cross(b)];
    let sides = [half.x, half.y, half.z];
    let (mut into, mut out) = (-9.0f32, 9.0f32);
    let mut n = 0;
    while n < 3 {
        let along = m.dot(axes[n]);
        let along = if along.abs() < 1.0e-3 { 1.0e-3 } else { along };
        let at = c.dot(axes[n]);
        let (p, q) = ((at - sides[n]) / along, (at + sides[n]) / along);
        into = into.max(p.min(q));
        out = out.min(p.max(q));
        n += 1;
    }
    // Its corners are knocked off: no further than a ball around it.
    let ball = 0.93 * half.length();
    let along = m.dot(c);
    let rest = ball * ball - c.dot(c) + along * along;
    if into >= out || out <= least || rest <= 0.0 {
        return least;
    }
    let into = into.max(along - rest.sqrt());
    let out = out.min(along + rest.sqrt());
    let full = smoothstep(0.0, 0.22, out - into.max(0.0));
    least + (out - least).max(0.0) * full
}

/// How high lump `k` stands in the direction `n`, before it is brought to size: its
/// large form, and what is on that.
fn raw(k: u32, n: Vec3) -> Vec2 {
    let seed = vec3(luck(k, 901), luck(k, 902), luck(k, 903)) * 50.0;
    let worn = k >= BLOCKS && k < WORN;
    let heap = k >= BITTEN;
    // Everything on it is bent a little by the same noise: nothing is straight
    // or round.
    let bend = vec3(
        turbulent(n * 2.3 + seed, 3, 0.5),
        turbulent(n * 2.3 + seed + vec3(31.0, 0.0, 0.0), 3, 0.5),
        turbulent(n * 2.3 + seed + vec3(0.0, 47.0, 0.0), 3, 0.5),
    );
    let m = (n + bend * if heap { 0.09 } else { 0.14 }).normalize();

    // Broken faces: what is within all of some planes. The fewer, the more it
    // looks like a block. Worn ones have many, and blunt edges.
    let (faces, sharp) = if worn {
        (18, 14.0)
    } else {
        (7 + (luck(k, 1) * 7.0) as u32, 48.0)
    };
    let mut sum = 0.0;
    let mut i = 0;
    while i < faces {
        // Now and then one has lost a large part.
        let deep = if i < 3 { 0.74 } else { 0.86 } + 0.20 * luck(k, 300 + i);
        sum += ((m.dot(some_way(k, 100 + i)) / deep).max(-1.0) * sharp).exp();
        i += 1;
    }
    let mut body = sharp / sum.max(1.0).ln().max(0.7 * sharp);

    // Flat, or long, or a little of either.
    let long = some_way(k, 950);
    let short = long.cross(some_way(k, 960)).normalize();
    let third = long.cross(short);
    let (a, b, c) = if k < SLABS {
        (1.22 + 0.10 * luck(k, 4), 1.14, 0.66 + 0.07 * luck(k, 5))
    } else if k < LONG {
        (1.46 + 0.12 * luck(k, 4), 0.86, 0.76 + 0.08 * luck(k, 5))
    } else {
        (1.10 + 0.14 * luck(k, 4), 1.0, 0.92 - 0.14 * luck(k, 5))
    };
    let q = vec3(m.dot(long) / a, m.dot(third) / b, m.dot(short) / c);
    body /= q.length();

    // A heap: blocks from half its size down that hold together, with gaps
    // between them down to the ones behind.
    if heap {
        let blocks = 18 + (luck(k, 3) * 9.0) as u32;
        let mut most = 0.68f32;
        let mut i = 0;
        while i < blocks {
            // The first ones are the largest.
            let x = i as f32 / blocks as f32;
            let wide = 0.44 - 0.26 * x.sqrt() + 0.06 * luck(k, 440 + i);
            let off = 1.02 - 0.95 * wide + 0.10 * (luck(k, 420 + i) - 0.5);
            let half = vec3(
                wide * (0.75 + 0.35 * luck(k, 460 + i)),
                wide * (0.70 + 0.25 * luck(k, 480 + i)),
                wide * (0.60 + 0.30 * luck(k, 500 + i)),
            );
            // Spread around it, no two in one place.
            let z = 1.0 - 2.0 * (i as f32 * 0.618_034 + luck(k, 6)).fract();
            let turn = 2.399_963 * i as f32 + 6.0 * luck(k, 7) + 0.9 * luck(k, 520 + i);
            let r = (1.0 - z * z).max(0.0).sqrt();
            let at = vec3(r * turn.cos(), r * turn.sin(), z) * off;
            most = most.max(leaves_block(m, at, half, 0.68, k, 1000 + 2 * i));
            i += 1;
        }
        body = most / q.length().sqrt();
    }

    // Lost a large piece, or two: hollow, with an edge around it.
    if k >= WORN && k < BITTEN {
        let mut i = 0;
        while i < 2 {
            let ball = 0.62 + 0.25 * luck(k, 820 + i);
            let c = some_way(k, 830 + i) * (ball + 0.60 + 0.16 * i as f32);
            let along = m.dot(c);
            let rest = ball * ball - c.dot(c) + along * along;
            if along > 0.0 && rest > 0.0 {
                body = body.min(along - rest.sqrt());
            }
            i += 1;
        }
    }

    let rough = rubble(k, n);

    // Stones that cling: as many of each size as cover the same area.
    let mut on_it = 0.0f32;
    let mut i = 0;
    while i < 72 {
        let share = (i as f32 + 0.5) / 72.0;
        // From 0.22 down to 0.045.
        let wide = 1.0 / (4.5 + 17.0 * share.sqrt() * share);
        let d = (m - some_way(k, 200 + i)) / wide;
        if d.dot(d) < 1.6 {
            let sunk = 0.35 + 0.5 * luck(k, 500 + i);
            on_it = on_it.max(0.75 * wide * (stone(d, k, 600 + i) - sunk * 0.6));
        }
        i += 1;
    }

    // Places where some broke away.
    let mut gone = 0.0f32;
    let mut i = 0;
    while i < 14 {
        let wide = 0.10 + 0.26 * luck(k, 700 + i) * luck(k, 720 + i);
        let d = (m - some_way(k, 740 + i)) / wide;
        if d.dot(d) < 1.6 {
            gone = gone.max(0.42 * wide * stone(d, k, 760 + i));
        }
        i += 1;
    }

    // Crumbs, in the rubble alone, and the uneven rest.
    let fine = turbulent(n * 5.0 + seed, 5, 0.56);
    let ridge = 1.0 - turbulent(n * 3.1 + seed * 0.3, 4, 0.5).abs() * 3.2;
    let crumbs = crumbs(n * 9.0 + seed) * 0.045
        + crumbs(n * 19.0 + seed) * 0.022
        + crumbs(n * 41.0 + seed) * 0.011;
    // Clean faces on what broke, and little left standing on what is worn.
    let (stones, uneven) = if worn {
        (0.35, 0.6)
    } else if heap {
        (0.45, 0.7)
    } else if k < LONG {
        (0.55, 0.7)
    } else {
        (0.9, 1.0)
    };
    let on_it = on_it * (stones * (0.55 + 0.45 * rough)) - gone * stones
        + (0.055 * fine + crumbs) * (uneven * (0.30 + 0.70 * rough))
        + 0.030 * uneven * ridge;
    vec2(body, on_it)
}

/// Where lump `k` is rubble, 1, and where frost has fallen on it, 0.
fn rubble(k: u32, n: Vec3) -> f32 {
    let seed = vec3(luck(k, 901), luck(k, 902), luck(k, 903)) * 85.0;
    smoothstep(-0.14, 0.18, turbulent(n * 1.9 + seed, 4, 0.55))
}

/// Grains lying side by side, about one to a unit, from 0 to about 1.
fn crumbs(p: Vec3) -> f32 {
    let f = p.floor();
    let mut most = 0.0f32;
    let mut n = 0;
    while n < 27 {
        let c = f + vec3(
            (n % 3) as f32 - 1.0,
            (n / 3 % 3) as f32 - 1.0,
            (n / 9) as f32 - 1.0,
        );
        most = most.max(grain(p - c, c.x as i32, c.y as i32, c.z as i32));
        n += 1;
    }
    most
}

/// The grain of a cell, at `d` from the cell's corner.
fn grain(d: Vec3, x: i32, y: i32, z: i32) -> f32 {
    let h = |k: i32| hash3(x + 131 * k, y - 57 * k, z + 71 * k);
    let at = vec3(h(1), h(2), h(3)) * 0.9;
    let wide = 0.28 + 0.50 * h(4) * h(5);
    let d = (d - at) / wide;
    let blunt = d.abs();
    let r = 0.5 * blunt.x.max(blunt.y).max(blunt.z) * 1.3 + 0.5 * d.length();
    wide * (1.0 - r * r * r).max(0.0).sqrt() * 1.3
}

/// `r` kept within `room` of 1, without a hard stop.
fn kept(r: f32, below: f32, above: f32) -> f32 {
    let over = r - 1.0;
    let room = if over > 0.0 { above } else { below };
    let x = (over / room).abs();
    // Slope 1 up to most of the room, then ever less, up to 0.98 of it.
    let x = if x < 0.65 {
        x
    } else {
        0.65 + 0.33 * (1.0 - (-(x - 0.65) / 0.33).exp())
    };
    1.0 + room * if over > 0.0 { x } else { -x }
}

fn lump(bake: &Bake, k: u32, n: Vec3) -> f32 {
    let row = bake.scale[(k / 4) as usize];
    let c = k % 4;
    let scale = if c == 0 {
        row.x
    } else if c == 1 {
        row.y
    } else if c == 2 {
        row.z
    } else {
        row.w
    };
    // A little less uneven than broken ice, to fit into the shell. The large form
    // leaves some room, so that grit is on all of it.
    let two = raw(k, n) * scale;
    let form = kept(two.x.max(0.1).powf(1.15), 0.222, 0.142);
    kept(form + 0.85 * two.y, 1.0 - LEAST, MOST - 1.0)
}

/// Signed, because naga has no pair of unsigned numbers for a layered picture.
fn place(id: UVec3) -> IVec3 {
    IVec3::new(id.x as i32, id.y as i32, id.z as i32)
}

/// Place in a buffer of all lumps of the texel that `n` goes through on lump `k`.
fn texel(side: f32, k: u32, n: Vec3) -> usize {
    let a = n.abs();
    let (face, s, t, by) = if a.x >= a.y && a.x >= a.z {
        if n.x > 0.0 {
            (0, -n.z, -n.y, a.x)
        } else {
            (1, n.z, -n.y, a.x)
        }
    } else if a.y >= a.z {
        if n.y > 0.0 {
            (2, n.x, n.z, a.y)
        } else {
            (3, n.x, -n.z, a.y)
        }
    } else if n.z > 0.0 {
        (4, n.x, -n.y, a.z)
    } else {
        (5, -n.x, -n.y, a.z)
    };
    let at = |x: f32| ((0.5 * (x / by) + 0.5) * side).max(0.0).min(side - 1.0) as u32;
    let wide = side as u32;
    (((6 * k + face) * wide + at(t)) * wide + at(s)) as usize
}

/// Direction through the middle of that texel.
fn middle(side: f32, at: usize) -> Vec3 {
    let wide = side as u32;
    let at = at as u32;
    let of = |i: u32| 2.0 * (i as f32 + 0.5) / side - 1.0;
    toward(at / wide / wide % 6, of(at % wide), of(at / wide % wide))
}

/// Two directions across `n`.
fn across(n: Vec3) -> (Vec3, Vec3) {
    let a = if n.z.abs() < 0.7 { Vec3::Z } else { Vec3::X };
    let a = a.cross(n).normalize();
    (a, n.cross(a))
}

/// The work is handed over a lump at a time: which texel this is of all of them.
fn later(id: UVec3, bake: &Bake) -> UVec3 {
    UVec3::new(id.x, id.y, id.z + bake.level.z as u32)
}

/// How high every lump stands.
#[spirv(compute(threads(8, 8)))]
pub fn lump_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] bake: &Bake,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 9)] to: &mut [f32],
) {
    let id = later(id, bake);
    let side = bake.level.x;
    let wide = side as u32;
    if id.x >= wide || id.y >= wide {
        return;
    }
    let at = ((id.z * wide + id.y) * wide + id.x) as usize;
    to[at] = lump(bake, id.z / 6, middle(side, at));
}

/// No wall is steeper than this, as height over the way along the sphere. A line of
/// sight cannot be followed along a wall that stands straight up, and there is one
/// height for each direction.
const STEEP: f32 = 1.35;

/// Bring down what stands more than [`STEEP`] over a place about `level.y` texels
/// away. Done for places ever closer, that holds for all of them.
#[spirv(compute(threads(8, 8)))]
pub fn slump_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] bake: &Bake,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] from: &[f32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 9)] to: &mut [f32],
) {
    let id = later(id, bake);
    let side = bake.level.x;
    let wide = side as u32;
    if id.x >= wide || id.y >= wide {
        return;
    }
    let at = ((id.z * wide + id.y) * wide + id.x) as usize;
    let n = middle(side, at);
    let (a, b) = across(n);
    let far = bake.level.y * 1.57 / side;
    let mut h = from[at];
    let mut i = 0;
    while i < 12 {
        let turn = 6.283_185_3 * i as f32 / 12.0;
        let other = texel(side, id.z / 6, n + (a * turn.cos() + b * turn.sin()) * far);
        let way = (middle(side, other) - n).length();
        h = h.min(from[other] + STEEP * way);
        i += 1;
    }
    to[at] = h;
}

/// Height (w) and slope (xyz, over the sphere of radius 1) of every lump.
#[spirv(compute(threads(8, 8)))]
pub fn slope_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] bake: &Bake,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] from: &[f32],
    #[spirv(descriptor_set = 0, binding = 1)] out: &OutLumps,
) {
    let id = later(id, bake);
    let side = bake.level.x;
    let wide = side as u32;
    if id.x >= wide || id.y >= wide {
        return;
    }
    let at = ((id.z * wide + id.y) * wide + id.x) as usize;
    let n = middle(side, at);
    let (a, b) = across(n);
    // The plane that fits best through the eight around it.
    let (mut aa, mut ab, mut bb, mut ah, mut bh) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let mut i = 0;
    while i < 8 {
        let turn = 0.785_398_2 * i as f32;
        let far = 2.1 / side;
        let other = texel(side, id.z / 6, n + (a * turn.cos() + b * turn.sin()) * far);
        let d = middle(side, other) - n;
        let (x, y, h) = (d.dot(a), d.dot(b), from[other] - from[at]);
        aa += x * x;
        ab += x * y;
        bb += y * y;
        ah += x * h;
        bh += y * h;
        i += 1;
    }
    let per = 1.0 / (aa * bb - ab * ab).max(1.0e-12);
    let slope = a * ((ah * bb - bh * ab) * per) + b * ((bh * aa - ah * ab) * per);
    unsafe { out.write(place(id), slope.extend(from[at])) };
}

/// x: share of the sky that the lump's own relief leaves open, by slant. y: how
/// high the place stands over those around it, 0.5 for level. z: how much of it is
/// rubble.
#[spirv(compute(threads(8, 8)))]
pub fn hollow_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] bake: &Bake,
    #[spirv(descriptor_set = 0, binding = 2)] lumps: &Lumps,
    #[spirv(descriptor_set = 0, binding = 3)] smp: &Sampler,
    #[spirv(descriptor_set = 0, binding = 4)] out: &OutHollows,
) {
    let id = later(id, bake);
    let side = bake.level.x;
    if id.x as f32 >= side || id.y as f32 >= side {
        return;
    }
    let at = |i: u32| 2.0 * (i as f32 + 0.5) / side - 1.0;
    let n = toward(id.z % 6, at(id.x), at(id.y));
    let k = (id.z / 6) as f32;
    let one: Vec4 = lumps.sample_by_lod(*smp, n.extend(k), 0.0);
    let p = n * one.w;
    let normal = (n - one.truncate() / one.w).normalize();
    let a = if n.z.abs() < 0.7 { Vec3::Z } else { Vec3::X };
    let a = a.cross(n).normalize();
    let b = n.cross(a);
    let (mut open, mut around) = (0.0, 0.0);
    let mut i = 0;
    while i < 12 {
        let turn = 6.283_185_3 * (i as f32 + 0.5) / 12.0;
        let way = a * turn.cos() + b * turn.sin();
        // The horizon that way, over the plane of the surface.
        let mut high = 0.0f32;
        let mut j = 0;
        while j < 7 {
            let far = 0.02 * 1.75f32.powf(j as f32);
            let m = (n + way * far).normalize();
            let h: Vec4 = lumps.sample_by_lod(*smp, m.extend(k), (0.5 * j as f32).min(3.0));
            let d = m * h.w - p;
            high = high.max(d.dot(normal) / d.length().max(1.0e-4));
            if j == 3 {
                around += h.w;
            }
            j += 1;
        }
        open += 1.0 - high * high;
        i += 1;
    }
    let up = 0.5 + 4.0 * (one.w - around / 12.0);
    unsafe {
        out.write(
            place(id),
            vec4(open / 12.0, clamp01(up), rubble(id.z / 6, n), 1.0),
        )
    };
}

/// The next smaller level of the lumps.
#[spirv(compute(threads(8, 8)))]
pub fn smaller_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] bake: &Bake,
    #[spirv(descriptor_set = 0, binding = 1)] out: &OutLumps,
    #[spirv(descriptor_set = 0, binding = 5)] larger: &Layers,
) {
    if id.x as f32 >= bake.level.x || id.y as f32 >= bake.level.x {
        return;
    }
    unsafe { out.write(place(id), mean_of(larger, id)) };
}

/// And of their hollows.
#[spirv(compute(threads(8, 8)))]
pub fn shallower_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] bake: &Bake,
    #[spirv(descriptor_set = 0, binding = 4)] out: &OutHollows,
    #[spirv(descriptor_set = 0, binding = 5)] larger: &Layers,
) {
    if id.x as f32 >= bake.level.x || id.y as f32 >= bake.level.x {
        return;
    }
    unsafe { out.write(place(id), mean_of(larger, id)) };
}

fn mean_of(larger: &Layers, id: UVec3) -> Vec4 {
    let one = |i: u32, j: u32| -> Vec4 {
        let at = IVec3::new((2 * id.x + i) as i32, (2 * id.y + j) as i32, id.z as i32);
        larger.fetch_with(at, lod(0u32))
    };
    (one(0, 0) + one(1, 0) + one(0, 1) + one(1, 1)) * 0.25
}

/// Cells along the block of frost, for its coarser grains.
const CELLS: i32 = 6;

/// How high the frost stands at `p`, from 0 to 1 across the block. It repeats.
fn frost(p: Vec3) -> f32 {
    let mut all = 0.0;
    let mut turn = 0;
    while turn < 3 {
        let cells = CELLS << turn;
        let x = p * cells as f32;
        let f = x.floor();
        let mut most = 0.0f32;
        let mut n = 0;
        while n < 27 {
            let c = IVec3::new(
                f.x as i32 + n % 3 - 1,
                f.y as i32 + n / 3 % 3 - 1,
                f.z as i32 + n / 9 - 1,
            );
            let wrap = |i: i32| (i + cells) % cells + 97 * turn;
            let d = x - vec3(c.x as f32, c.y as f32, c.z as f32);
            most = most.max(grain(d, wrap(c.x), wrap(c.y), wrap(c.z)));
            n += 1;
        }
        all += most / (cells as f32).powf(0.9);
        turn += 1;
    }
    all
}

/// The block of frost: slope (xyz) and height (w), each as a share of the most.
#[spirv(compute(threads(4, 4, 4)))]
pub fn grain_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] bake: &Bake,
    #[spirv(descriptor_set = 0, binding = 6)] out: &OutBlock,
) {
    let side = bake.level.x;
    let p = (vec3(id.x as f32, id.y as f32, id.z as f32) + Vec3::splat(0.5)) / side;
    let e = 0.7 / side;
    let up = |d: Vec3| frost((p + d * e) - (p + d * e).floor());
    let slope = vec3(
        up(Vec3::X) - up(-Vec3::X),
        up(Vec3::Y) - up(-Vec3::Y),
        up(Vec3::Z) - up(-Vec3::Z),
    ) / (2.0 * e);
    let h = 3.0 * (frost(p) - 0.27);
    unsafe {
        out.write(
            place(id),
            (slope * 0.25).extend(h).max(-Vec4::ONE).min(Vec4::ONE),
        )
    };
}

/// Its next smaller level.
#[spirv(compute(threads(4, 4, 4)))]
pub fn coarser_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(descriptor_set = 0, binding = 6)] out: &OutBlock,
    #[spirv(descriptor_set = 0, binding = 7)] larger: &Block,
) {
    let mut sum = Vec4::ZERO;
    let mut k = 0;
    while k < 8 {
        let at = IVec3::new(
            (2 * id.x + k % 2) as i32,
            (2 * id.y + k / 2 % 2) as i32,
            (2 * id.z + k / 4) as i32,
        );
        let one: Vec4 = larger.fetch_with(at, lod(0u32));
        sum += one;
        k += 1;
    }
    unsafe { out.write(place(id), sum / 8.0) };
}
