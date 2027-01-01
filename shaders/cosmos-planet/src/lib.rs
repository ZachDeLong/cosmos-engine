//! The planets and our Moon with their maps (ADR-056). The host is
//! `cosmos-viewer/src/planet_draw.rs`.
//!
//! A body is one square on the image. Each pixel of it follows its line of sight
//! to the body, which may be flattened, takes the maps there, and works out what
//! sunlight makes of them. Everything is measured from the body's middle in its
//! radii at the equator, along its own axes.
//!
//! **How a ground throws light back** is one rule for each kind of body, with
//! numbers from those who measured them:
//!
//! - *Moon, Mercury:* as dust does, brighter towards the edge than a wall would be
//!   (McEwen 1991, with his numbers for the Moon).
//! - *Mars:* Minnaert's rule with 0.7.
//! - *The giants:* Minnaert's rule with the exponents that the Hubble maps were
//!   evened out with, so that the edge gets the darkness back that was taken away.
//! - *Saturn:* a rule of its own, with clouds and haze (`saturn.rs`).
//! - *Earth:* ground, sea with a glint, clouds, and over all of it the blue of the
//!   air.
//!
//! **Air** throws light back once (no more), by the thickness that air has on
//! Earth at sea level. Beyond the edge the same air is seen from the side.

#![no_std]

#[path = "../../cosmos-crash/src/molten.rs"]
pub mod molten;
pub mod glare;
pub mod moon;
#[path = "../../cosmos-crash/src/noise.rs"]
#[allow(dead_code)]
pub mod noise;
pub mod ring;
pub mod saturn;
pub mod shard;
pub mod titan;

use core::f32::consts::PI;
use spirv_std::glam::{Vec3, Vec4, vec2, vec3, vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::{Image, Sampler};

type Cube = Image!(cube, type = f32, sampled);
type Flat = Image!(2D, type = f32, sampled);

/// The camera. Mirrored on the host.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Look {
    /// w: tangent of half the field of view, across and up.
    pub right: Vec4,
    pub up: Vec4,
    /// Pixels across and down, radians of a pixel, dots' size.
    pub size: Vec4,
    /// Unused.
    pub rest: Vec4,
}

/// A body. Mirrored on the host.
#[derive(Copy, Clone)]
#[repr(C)]
#[cfg_attr(test, derive(Default))]
pub struct Globe {
    /// Left, bottom, right and top of its square on the image, from -1 to 1.
    pub quad: Vec4,
    /// The body's axes along the ecliptic: through longitude 0, through 90° east,
    /// and through the north pole. w: how flat it is (the radius at the poles),
    /// radians it turns while a picture is taken, and the range of its slopes.
    pub x: Vec4,
    pub y: Vec4,
    pub z: Vec4,
    /// The camera from its middle, along its axes, in its radii. w: its depth.
    pub eye: Vec4,
    /// Towards the Sun, along its axes. w: how bright a picture is taken.
    pub sun: Vec4,
    /// Its plain colour; how much of the dot is left.
    pub own: Vec4,
    /// Middle on the image and radius, in pixels. w: how much of the detail in the
    /// maps shows, 0 to 1.
    pub spot: Vec4,
    /// Which layers there are: slopes, clouds, lights at night. w: the rule for its
    /// ground.
    pub has: Vec4,
    /// Minnaert's exponents for red, green and blue. w: texels of the maps along a
    /// face.
    pub fall: Vec4,
    /// How much light its air catches on the way straight down, in red, green and
    /// blue, and how high it is.
    pub air: Vec4,
    /// Colour of what its air throws back. w: how much more to the front and back
    /// than to the side.
    pub haze: Vec4,
    /// Its ring: from where to where the map of the ice reaches, 1 if there is one,
    /// and the angle of the map's first column along the body's own axes.
    pub ring: Vec4,
    // From here on only what `moon.rs` reads, but for the last of `heat`. It takes `haze` for how many texels its
    // colours and its heights have along a face, and whether this is a slow card (w).
    /// Its planet's middle, along its axes and in its radii. w: the planet's radius, 0
    /// if there is none.
    pub home: Vec4,
    /// What the planet throws back, as colour. w: light that is everywhere.
    pub tint: Vec4,
    /// The way up from the planet's ring. w: how much of the light the ring takes away,
    /// 0 if there is none.
    pub plane: Vec4,
    /// Where that ring begins and ends, from the planet's middle; how much light it
    /// lends. w: how much its ground is like snow and not like dust.
    pub band: Vec4,
    /// Made-up ground: how many of a size's cells have a crater, how rough it is, and
    /// how many cells the largest size has along a face. w: how high the highest ground
    /// is, in radii.
    pub rough: Vec4,
    /// Where something fell, and how large the hole is. w is 0 for none.
    pub scar: Vec4,
    /// How it glows still, how much of the hole is there, and how much of a line there is
    /// around its dark side. w: [`lobes`] and, of all bodies, [`wide`].
    pub heat: Vec4,
    /// One over its three axes in mean radii: a body that is no ball. Its heights and
    /// slopes are over that. w: how high the highest is over it, if that is not as much as the
    /// deepest is under it.
    pub egg: Vec4,
    /// After a large impact: how hot the clouds of rock glow, in thousands of kelvin, how
    /// much of it they hide (0: it is as ever), days since then, and how much of them has
    /// given way to a crust.
    pub burnt: Vec4,
    /// How much of that crust steam hides, and how much of its cracks glows.
    pub later: Vec4,
    /// The nearest other moon, along its axes and in its radii. w: that one's radius, 0 for none.
    pub other: Vec4,
}

/// 1 for a body with lobes, whose ground leans far from its axes and where one part shades the
/// other.
pub(crate) fn lobes(g: &Globe) -> f32 {
    g.heat.w.floor()
}

/// The sine of half the angle that its star takes up in the sky, 0 where that is next to
/// nothing.
pub(crate) fn wide(g: &Globe) -> f32 {
    g.heat.w - g.heat.w.floor()
}

pub const DUST: f32 = 0.0;
pub const EARTH: f32 = 1.0;
pub const VENUS: f32 = 2.0;
pub const EVEN: f32 = 3.0;
pub const SATURN: f32 = 4.0;
pub const TITAN: f32 = 5.0;

pub(crate) fn within(x: f32) -> f32 {
    x.max(0.0).min(1.0)
}

pub(crate) fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = within((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a + (b - a) * t
}

fn exp(v: Vec3) -> Vec3 {
    vec3(v.x.exp(), v.y.exp(), v.z.exp())
}

fn unit_or(v: Vec3, or: Vec3) -> Vec3 {
    let l = v.length();
    if l > 1e-6 { v * (1.0 / l) } else { or }
}

/// A direction laid out so that every texel covers the same angle.
fn even(n: Vec3, most: f32) -> Vec3 {
    let q = n * (1.0 / most);
    vec3(q.x.atan(), q.y.atan(), q.z.atan()) * (4.0 / PI)
}

fn largest(n: Vec3) -> f32 {
    let a = n.abs();
    a.x.max(a.y).max(a.z)
}

#[spirv(vertex(entry_point_name = "globe_vs"))]
pub fn globe_vs(
    #[spirv(vertex_index)] vertex_index: u32,
    #[spirv(instance_index)] instance_index: u32,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] globes: &[Globe],
    #[spirv(position)] out_pos: &mut Vec4,
    #[spirv(flat)] out_which: &mut u32,
) {
    let g = &globes[instance_index as usize];
    let i = vertex_index % 6;
    let right = i == 1 || i == 2 || i == 4;
    let top = i == 2 || i == 4 || i == 5;
    let x = if right { g.quad.z } else { g.quad.x };
    let y = if top { g.quad.w } else { g.quad.y };
    *out_pos = vec4(x, y, g.eye.w, 1.0);
    *out_which = instance_index;
}

/// Where the maps are read: the way up there and how it changes from one pixel to
/// the next, laid out as the maps are.
struct Spot {
    at: Vec3,
    dx: Vec3,
    dy: Vec3,
    turn: Turn,
}

/// What turns by fast while the picture is taken is looked at in several places along the
/// way, each with its own small smear. In one long smear the edges of the cube show, because
/// the card reads each face of it by itself.
#[derive(Clone, Copy)]
struct Turn {
    /// The way up in the middle, and its changes with the smear of one look.
    way: Vec3,
    dx: Vec3,
    dy: Vec3,
    /// Radians from one look to the next, and how many there are: 0 for a single one.
    step: f32,
    looks: i32,
    /// How much is left of what evens out on the way, as slopes do: 1 if it does not turn.
    still: f32,
}

/// Up to so many radians one look is enough.
const ONE_LOOK: f32 = 0.03;
/// Most looks on a card of its own.
const LOOKS: i32 = 16;
/// The same on built-in graphics.
const FEW_LOOKS: i32 = 6;

/// `v`, further round the axis.
fn round(v: Vec3, by: f32) -> Vec3 {
    let (s, c) = (by.sin(), by.cos());
    vec3(v.x * c - v.y * s, v.x * s + v.y * c, v.z)
}

impl Spot {
    fn new(n: Vec3, dx: Vec3, dy: Vec3) -> Self {
        let most = largest(n);
        let at = even(n, most);
        Self {
            at,
            dx: even(n + dx, most) - at,
            dy: even(n + dy, most) - at,
            turn: Turn {
                way: n,
                dx,
                dy,
                step: 0.0,
                looks: 0,
                still: 1.0,
            },
        }
    }

    /// The same on ground that turns by `by` radians to the `east` meanwhile. `soft`: how
    /// much coarser it is read. `slow`: built-in graphics take fewer looks. They read a long
    /// smear too wide as well, so theirs are short, with gaps between them.
    fn turning(n: Vec3, dx: Vec3, dy: Vec3, east: Vec3, by: f32, soft: f32, slow: bool) -> Self {
        let far = (n.x * n.x + n.y * n.y).sqrt();
        let along = |by: f32| {
            let smear = east * (by * far);
            let (mut dx, mut dy) = (dx, dy);
            if dx.dot(east).abs() > dy.dot(east).abs() {
                dx += if dx.dot(east) < 0.0 { -smear } else { smear };
            } else {
                dy += if dy.dot(east) < 0.0 { -smear } else { smear };
            }
            (dx * soft, dy * soft)
        };
        // Finer across than so much of the smear is not seen, and a large map takes long.
        let least = |v: Vec3, wide: f32| v * (wide / v.length().max(1e-9)).max(1.0);
        let (long, wide) = along(by);
        let mut spot = Self::new(n, long, wide);
        if by.abs() > ONE_LOOK {
            let most = if slow { FEW_LOOKS } else { LOOKS };
            let looks = ((by.abs() / (1.6 * ONE_LOOK)) as i32 + 2).min(most);
            let step = by / looks as f32;
            let (long, part) = if slow {
                (step.clamp(-2.0 * ONE_LOOK, 2.0 * ONE_LOOK), 0.25)
            } else {
                (step, 0.2)
            };
            let (dx, dy) = along(long);
            let wide = part * long.abs() * far * soft;
            let (dx, dy) = (least(dx, wide), least(dy, wide));
            spot.turn = Turn {
                way: n,
                dx,
                dy,
                step,
                looks,
                still: 1.0 - self::step(ONE_LOOK, 3.0 * ONE_LOOK, by.abs()),
            };
        }
        spot
    }

    /// The same at another place close by.
    fn beside(&self, way: Vec3) -> Self {
        Self {
            at: even(way, largest(way)),
            dx: self.dx,
            dy: self.dy,
            turn: Turn { way, ..self.turn },
        }
    }

    fn read(&self, map: &Cube, smp: &Sampler) -> Vec4 {
        let t = &self.turn;
        if t.looks == 0 {
            return map.sample_by_gradient(*smp, self.at, self.dx, self.dy);
        }
        let mut sum = Vec4::ZERO;
        let mut k = 0;
        while k < t.looks {
            let by = (k as f32 + 0.5 - 0.5 * t.looks as f32) * t.step;
            let one = Self::new(round(t.way, by), round(t.dx, by), round(t.dy, by));
            sum += map.sample_by_gradient(*smp, one.at, one.dx, one.dy);
            k += 1;
        }
        sum * (1.0 / t.looks as f32)
    }

    /// The same, but so close that a texel is wider than a pixel it is drawn
    /// through 16 of them with a curve that stays crisp (Catmull and Rom), and not
    /// through 4 with straight lines, which show as little squares. `size`: texels
    /// along a face.
    fn read_close(&self, map: &Cube, smp: &Sampler, size: f32) -> Vec4 {
        let plain = self.read(map, smp);
        if size < 1.0 || self.turn.looks > 0 {
            return plain;
        }
        let wide = 0.5 * size * self.dx.length().max(self.dy.length());
        let much = step(0.95, 0.55, wide);
        if much <= 0.0 {
            return plain;
        }
        let half = 0.5 * size;
        // One of the three is 1 or -1: the face. It lies on a corner of texels
        // then, and is left as it is.
        let on = |x: f32| x.abs() < 0.999_999;
        let p = self.at * half + Vec3::splat(half - 0.5);
        let low = p.floor();
        let f = p - low;
        let w0 = |f: f32| f * (-0.5 + f * (1.0 - 0.5 * f));
        let w1 = |f: f32| 1.0 + f * f * (-2.5 + 1.5 * f);
        let w2 = |f: f32| f * (0.5 + f * (2.0 - 1.5 * f));
        let w3 = |f: f32| f * f * (-0.5 + 0.5 * f);
        // Along each axis: three places to look and their weights.
        let axis = |low: f32, f: f32, at: f32| -> (Vec3, Vec3) {
            if on(at) {
                let both = w1(f) + w2(f);
                let to = |t: f32| (t + 0.5) / half - 1.0;
                (
                    vec3(to(low - 1.0), to(low + w2(f) / both), to(low + 2.0)),
                    vec3(w0(f), both, w3(f)),
                )
            } else {
                (vec3(at, at, at), vec3(0.0, 1.0, 0.0))
            }
        };
        let (x, wx) = axis(low.x, f.x, self.at.x);
        let (y, wy) = axis(low.y, f.y, self.at.y);
        let (z, wz) = axis(low.z, f.z, self.at.z);
        let look = |x: f32, y: f32, z: f32| -> Vec4 { map.sample_by_lod(*smp, vec3(x, y, z), 0.0) };
        // The middle and the six beside it; two of them have no weight.
        let mut sum = look(x.y, y.y, z.y) * (wx.y * wy.y * wz.y);
        let mut all = wx.y * wy.y * wz.y;
        let mut k = 0;
        while k < 6 {
            let first = k % 2 == 0;
            let mut at = vec3(x.y, y.y, z.y);
            let w;
            if k < 2 {
                at.x = if first { x.x } else { x.z };
                w = if first { wx.x } else { wx.z } * wy.y * wz.y;
            } else if k < 4 {
                at.y = if first { y.x } else { y.z };
                w = if first { wy.x } else { wy.z } * wx.y * wz.y;
            } else {
                at.z = if first { z.x } else { z.z };
                w = if first { wz.x } else { wz.z } * wx.y * wy.y;
            }
            k += 1;
            if w != 0.0 {
                sum += look(at.x, at.y, at.z) * w;
                all += w;
            }
        }
        let zero = Vec4::ZERO;
        plain + ((sum * (1.0 / all)).max(zero) - plain) * much
    }
}

/// How much air is on the way out to or in from an angle with the cosine `mu`,
/// against straight up: some 40 times as much along the ground (Rozenberg).
fn through(mu: f32) -> f32 {
    let mu = mu.max(0.0);
    1.0 / (mu + 0.025 * (-11.0 * mu).exp())
}

/// Light from the ground of a dusty body, as a share of a wall that faces the
/// Sun: McEwen's rule. `side`: the angle between Sun and eye, in degrees.
fn dust(mu0: f32, mu: f32, side: f32) -> f32 {
    let a = side.min(140.0);
    let l = 1.0 + a * (-0.019 + a * (2.42e-4 - 1.46e-6 * a));
    let l = within(l);
    2.0 * l * mu0 / (mu0 + mu).max(0.02) + (1.0 - l) * mu0
}

#[spirv(fragment(entry_point_name = "globe_fs"))]
#[allow(clippy::too_many_arguments)]
pub fn globe_fs(
    #[spirv(frag_coord)] frag: Vec4,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] globes: &[Globe],
    #[spirv(uniform, descriptor_set = 0, binding = 1)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 2)] smp: &Sampler,
    #[spirv(descriptor_set = 0, binding = 3)] ice: &Flat,
    #[spirv(descriptor_set = 0, binding = 4)] round_smp: &Sampler,
    #[spirv(descriptor_set = 1, binding = 0)] colours: &Cube,
    #[spirv(descriptor_set = 1, binding = 1)] slopes: &Cube,
    #[spirv(descriptor_set = 1, binding = 2)] clouds: &Cube,
    #[spirv(descriptor_set = 1, binding = 3)] nights: &Cube,
    #[spirv(flat)] which: u32,
    out: &mut Vec4,
) {
    let g = &globes[which as usize];
    // Along the body's own axes.
    let own = |v: Vec3| {
        vec3(
            v.dot(g.x.truncate()),
            v.dot(g.y.truncate()),
            v.dot(g.z.truncate()),
        )
    };
    let (right, up) = (look.right.truncate(), look.up.truncate());
    let x = (2.0 * frag.x / look.size.x - 1.0) * look.right.w;
    let y = (1.0 - 2.0 * frag.y / look.size.y) * look.up.w;
    let long = up.cross(right) + right * x + up * y;
    let long_by = 1.0 / long.length();
    let dir = own(long * long_by);
    let (eye, sun) = (g.eye.truncate(), g.sun.truncate());

    // As if it were round: everything stretched along its axis.
    let flat = g.x.w;
    let round = |v: Vec3| vec3(v.x, v.y, v.z / flat);
    let (e, d) = (round(eye), round(dir));
    let d_long = d.length();
    let d = d * (1.0 / d_long);
    let along = -e.dot(d);
    let near = e + d * along;
    let miss = near.length();
    let deep = ((1.0 - miss) * (1.0 + miss)).max(0.0).sqrt();
    let away = (along - deep) / d_long;
    // The width of a pixel at the edge.
    let pixel = look.size.z * long_by * along.abs().max(1e-6);
    let mut cover = within((1.0 - miss) / pixel + 0.5);
    if along - deep <= 0.0 {
        cover = 0.0;
    }

    // The ground there, or the edge if the line of sight passes it.
    let p = (near - d * deep).normalize();
    let n = vec3(p.x, p.y, p.z / flat).normalize();
    let mu = (-n.dot(dir)).max(0.0);
    // Close to a star its disc is so wide that it is seen from beyond the line where day
    // ends for a star far away: it sets where its upper edge does.
    let wide = wide(g);
    let risen = |up: f32| (up + wide) / (1.0 + wide);
    let mu0 = risen(n.dot(sun));
    let bright = g.sun.w;
    let side = -sun.dot(dir);

    let mut ground = Vec3::ZERO;
    if cover > 0.0 {
        // How far the ground moves from one pixel to the next.
        let px = look.size.z * long_by * away.max(1e-6);
        let slide = |v: Vec3| {
            let v = own(v);
            let v = (v - dir * v.dot(dir)) * px;
            v + dir * (v.dot(n) / mu.max(0.05))
        };
        let (dx, dy) = (slide(right), slide(-up));
        // The ring's shadow.
        let at = vec3(p.x, p.y, p.z * flat);
        let shade = ring::shadow(g.ring, ice, round_smp, at, sun, dx, dy);
        // What turns by while the picture is taken is smeared along.
        let east = unit_or(vec3(-n.y, n.x, 0.0), Vec3::X);
        let north = n.cross(east);
        // Small maps give way to large ones little by little.
        let soft = (3.0 * (1.0 - g.spot.w)).exp2();
        let size = g.fall.w;
        // Built-in graphics are told no size.
        let spot = Spot::turning(n, dx, dy, east, g.y.w, soft, size < 1.0);
        let rule = g.has.w;
        let mut colour: Vec3 = if rule == SATURN {
            // Smooth, and on fewer texels than its clouds are.
            spot.read(colours, smp).truncate()
        } else {
            spot.read_close(colours, smp, size).truncate()
        };
        let mut lean = n;
        let still = spot.turn.still;
        if g.has.x > 0.5 && rule != SATURN && still > 0.0 {
            let s = spot.read_close(slopes, smp, size);
            let s = (vec2(s.x, s.y) * 255.0 - vec2(128.0, 128.0)) * (still * g.z.w / 127.0);
            // At the poles themselves east is nowhere.
            let sure = step(0.0, 0.004, 1.0 - n.z.abs());
            lean = (n - (east * s.x + north * s.y) * sure).normalize();
        }
        // What leans towards the Sun is brighter; but no slope lights the night.
        let lit = risen(lean.dot(sun)).max(0.0) * step(-0.035, 0.05, mu0) * shade;
        // Earth's clouds, its cities and its water.
        let mut over = Vec3::ZERO;
        if rule == EARTH {
            if g.has.y > 0.5 {
                // Their ragged edges would get dark seams from a crisp curve.
                over.x = spot.read(clouds, smp).x;
            }
            if g.has.z > 0.5 {
                let s = spot.read(nights, smp);
                over = vec3(over.x, s.x, s.y);
            }
            ground = earth(g, &spot, n, lit, mu0, mu, dir, colour, over, clouds, smp);
        } else if rule == DUST {
            let side = side.max(-1.0).min(1.0).acos() * (180.0 / PI);
            ground = colour * dust(lit, mu, side);
        } else if rule == SATURN {
            // Without a layer of clouds: none.
            let mut map = [128.0 / 255.0; 2];
            if g.has.x > 0.5 {
                let s = spot.read_close(slopes, smp, size);
                map = [s.x, s.y];
            }
            let to = (mu, mu0, side);
            // They fade in when their map arrives.
            let range = g.z.w * g.spot.w;
            // Built-in graphics are told no size.
            let wide = (saturn::wide(&spot), size < 1.0);
            ground = saturn::ground(colour, map, range, n, to, shade, wide);
            if g.ring.z > 0.5 && mu0 < 0.2 {
                // The night side is lit by the ring. By day that is a twentieth of
                // the light, and it fades out with the dawn: cut off, it left a line.
                let dawn = step(0.2, 0.0, mu0);
                ground += colour * (ring::ringshine(at, n, sun, flat) * dawn);
            }
        } else if rule == TITAN {
            ground = titan::ground(titan::haze(n.z), mu, mu0, side);
        } else {
            if rule == VENUS {
                colour = venus(n);
            }
            let k = g.fall.truncate();
            let (a, b) = (lit.max(1e-4), mu.max(0.03));
            let of = |k: f32| a.powf(k) * b.powf(k - 1.0);
            let gone = step(0.0, 0.01, lit);
            ground = colour * vec3(of(k.x), of(k.y), of(k.z)) * gone;
        }
        if rule != EARTH {
            // Air over it takes some of its light away on the way in and out.
            let t = g.air.truncate();
            ground *= exp(-t * (0.5 * (through(mu) + through(mu0))).min(8.0));
        }
        ground += air(g, mu, mu0, side);
        if rule == EARTH {
            ground = film(ground, mu0) + lamps(g, over, mu0, mu);
        }
        // Not quite black, so that the night side still hides the stars.
        ground += g.own.truncate() * (0.0008 * (2.0 / bright).min(1.0));
    }
    let mut light = ground * (bright * cover);
    let b = g.burnt;
    if b.y > 0.0 && cover > 0.0 {
        let far = g.x.truncate() * n.x + g.y.truncate() * n.y + g.z.truncate() * n.z;
        let mut now = Vec3::ZERO;
        if b.w < 1.0 {
            now = molten::clouds(far, mu, 1e3 * b.x, b.z, pixel) * (1.0 - b.w);
        }
        if b.w > 0.0 {
            // Turning with the ground.
            now += molten::crust(n, 2.6 * mu0.max(0.0), g.later.x, g.later.y) * b.w;
        }
        light = mix(light, now * cover, b.y);
    }
    if b.y > 0.0 && b.w < 1.0 && cover < 1.0 && along > 0.0 {
        light += molten::halo((miss - 1.0).max(0.0)) * (b.y * (1.0 - b.w) * (1.0 - cover));
    }
    let mut hides = cover;

    // Beside the edge one looks through the air from the side.
    if g.has.w == SATURN && cover < 1.0 && along > 0.0 {
        let h = (miss - 1.0).max(0.0);
        if h < 0.008 {
            let glow = saturn::edge(g.own.truncate(), h, n.dot(sun), side);
            light += glow * (bright * (1.0 - cover));
        }
    }
    if g.has.w == TITAN && cover < 1.0 && along > 0.0 {
        let h = (miss - 1.0).max(0.0);
        if h < titan::HIGH {
            let glow = titan::beyond(titan::haze(near.z / miss), h, near.dot(sun) / miss, side);
            light += glow * (bright * (1.0 - cover));
        }
    }
    let high = g.air.w;
    if high > 0.0 && cover < 1.0 && along > 0.0 {
        let h = (miss - 1.0).max(0.0);
        if h < 12.0 * high {
            let thick = (2.0 * PI / high).sqrt() * (-h / high).exp();
            let n = near * (1.0 / miss);
            let up = risen(n.dot(sun));
            let mut glow = rim(g, thick, up, side);
            if g.has.w == EARTH {
                glow = film(glow, up) * 1.25;
            }
            // Its air is no longer that when clouds of rock hide it.
            light += glow * (bright * (1.0 - cover) * (1.0 - b.y));
        }
    }

    // A dot while it is too small to see.
    let off = vec2(frag.x - g.spot.x, frag.y - g.spot.y).length();
    // It lies over the ball, or it would be a ring around it.
    let dot = within(2.4 * look.size.w - off + 0.5) * g.own.w;
    light += (g.own.truncate() - light) * dot;
    hides += (1.0 - hides) * dot;
    if hides <= 0.003 && light.x + light.y + light.z <= 0.0005 {
        spirv_std::arch::kill();
    }
    *out = light.extend(hides);
}

/// How the light that small things throw back depends on the angle.
fn phase(g: &Globe, side: f32) -> f32 {
    let w = g.haze.w;
    (1.0 + w * side * side) / (1.0 + w / 3.0)
}

/// What ozone takes away on the way straight down. It is why the dusk is blue
/// high up: it takes yellow and orange, and only counts on long ways.
const OZONE: Vec3 = vec3(0.042, 0.030, 0.003);

/// Light that the air over the ground throws back, by how much of it there is on
/// the way in and out: once, from an even layer.
fn air(g: &Globe, mu: f32, mu0: f32, side: f32) -> Vec3 {
    if g.air.w <= 0.0 {
        return Vec3::ZERO;
    }
    let t = g.air.truncate();
    // It is still lit some way into the night, high up.
    let (day, low) = dusk(g, mu0);
    let (a, b) = (through(mu), through(mu0));
    let caught = Vec3::ONE - exp(-t * (a + b));
    let back = (1.0 / b) / (1.0 / a + 1.0 / b);
    // What is thrown on from one part of the air to the next keeps the dusk blue.
    let low = vec3(low.x.powf(0.12), low.y.powf(0.12), low.z.powf(0.12));
    let many = 0.17 * phase(g, side) * back * day * a.min(4.0).max(1.0).sqrt();
    g.haze.truncate() * caught * low * many
}

/// How much light comes to the air at an angle to the Sun, and in what colour:
/// red when it came a long way.
fn dusk(g: &Globe, mu0: f32) -> (f32, Vec3) {
    let t = g.air.truncate();
    let day = step(-0.16, 0.10, mu0) * (0.3 + 0.7 * step(-0.04, 0.12, mu0));
    let long = 0.22 * through(mu0) * (1.0 + 2.0 * step(0.05, -0.12, mu0));
    let blue = if g.has.w == EARTH { 0.55 * long } else { 0.0 };
    (day, exp(-t * long - OZONE * blue))
}

/// The air seen from the side, beyond the edge. `thick`: as many times what is
/// straight up.
fn rim(g: &Globe, thick: f32, mu0: f32, side: f32) -> Vec3 {
    let t = g.air.truncate();
    let (day, low) = dusk(g, mu0);
    let caught = Vec3::ONE - exp(-t * thick);
    let mut lost = Vec3::ONE;
    if g.has.w == EARTH {
        lost = exp(-OZONE * (0.35 * thick));
    }
    g.haze.truncate() * caught * low * lost * (0.25 * phase(g, side) * day * 1.6)
}

/// Clouds that hide Venus. Nothing of this is measured but the colour: to the eye
/// it has next to no features.
fn venus(n: Vec3) -> Vec3 {
    let z = n.z;
    let round = n.y.atan2(n.x);
    // Winds that are faster at the equator pull the bands into a lying Y.
    let bend = z * z * 1.8;
    let wave = (z * 7.0 + 0.55 * (round + bend * 3.0).sin() * (1.0 - z * z)).sin();
    let fine = (z * 23.0 + 0.8 * (2.0 * round - bend * 5.0).sin()).sin();
    let t = 0.012 * wave + 0.005 * fine;
    vec3(0.86, 0.775, 0.60) * (1.0 + t) * (1.0 + 0.05 * z * z)
}

#[allow(clippy::too_many_arguments)]
fn earth(
    g: &Globe,
    spot: &Spot,
    n: Vec3,
    lit: f32,
    mu0: f32,
    mu: f32,
    dir: Vec3,
    colour: Vec3,
    over: Vec3,
    clouds: &Cube,
    smp: &Sampler,
) -> Vec3 {
    let sun = g.sun.truncate();
    let t = g.air.truncate();
    let (cloud, water) = (over.x, over.z);
    let mut shade = cloud;
    let still = spot.turn.still;
    if g.has.y > 0.5 && still > 0.0 {
        // The clouds that stand between here and the Sun: some 7 km high.
        let aside = sun - n * mu0;
        let way = n + aside * (0.0011 / mu0.max(0.09));
        let other = spot.beside(way);
        shade = other.read(clouds, smp).x;
        if still < 1.0 {
            shade = cloud + (shade - cloud) * still;
        }
    }
    // Sunlight at the ground, red when it is low.
    let low = exp(-t * (0.55 * through(mu0)).min(9.0));
    let out = exp(-t * (0.5 * through(mu)).min(4.0));
    let day = step(-0.02, 0.02, mu0);
    let clear = 1.0 - 0.75 * shade * (1.0 - cloud);
    let mut ground = colour * low * (lit * clear);

    // The Sun's glint on waves (Cox and Munk 1954). A sea is calm here and rough
    // there: a bright middle on calm water and a long tail on rough. It is rougher
    // where there are more clouds about.
    if water > 0.02 && mu0 > 0.0 {
        let h = (sun - dir).normalize();
        let up = n.dot(h).max(0.05);
        let up2 = up * up;
        let slope = (1.0 - up2) / up2;
        let mut wind = 0.3;
        if g.has.y > 0.5 {
            let about = Spot {
                at: spot.at,
                dx: spot.dx * 24.0,
                dy: spot.dy * 24.0,
                turn: Turn {
                    looks: 0,
                    ..spot.turn
                },
            };
            wind = about.read(clouds, smp).x;
        }
        let of = |rough: f32| (-slope / rough).exp() / (PI * rough);
        let calm = 0.006 + 0.010 * wind;
        let much = 0.16 * of(calm) + 0.38 * of(3.5 * calm) + 0.46 * of(0.055 + 0.05 * wind);
        let c = (1.0 - sun.dot(h)).max(0.0);
        let mirror = 0.02 + 0.98 * c * c * c * c * c;
        let glint = PI * mirror * much / (4.0 * mu.max(0.12) * up2 * up2);
        let bare = (1.0 - cloud) * (1.0 - cloud);
        // When the Sun is low, waves stand in each other's shadow.
        let seen = step(0.0, 0.16, mu0);
        let much = (0.75 * glint * water * clear * bare * seen).min(3.0);
        ground += low * vec3(1.0, 0.96, 0.88) * much;
    }
    ground *= out * day;

    // Clouds: white, thicker ones brighter, darker where others stand before the
    // Sun.
    let form = 1.0 - 0.45 * within((shade - cloud) * 1.6) + 0.25 * within((cloud - shade) * 1.6);
    // Two thirds of the air lie below them, and what light goes in comes out
    // on all sides, so they stay bright until the Sun is low.
    let high = step(-0.09, 0.08, mu0) * mu0.max(0.02).powf(0.7);
    let seen = exp(-t * (0.55 * through(mu0)).min(12.0)) * (0.8 + 0.2 * out);
    let white = seen * (0.95 * form * high);
    mix(ground, white, cloud.powf(0.85))
}

/// Cities, far brighter than beside a day. `over`: clouds and cities there.
fn lamps(g: &Globe, over: Vec3, mu0: f32, mu: f32) -> Vec3 {
    let night = 1.0 - step(-0.13, -0.01, mu0);
    if g.has.z < 0.5 || night <= 0.0 {
        return Vec3::ZERO;
    }
    let (cloud, light) = (over.x, over.y);
    // The middle of a city is whiter than its edge.
    let tone = mix(vec3(1.0, 0.52, 0.20), vec3(1.0, 0.74, 0.44), light * light);
    tone * (0.45 * light.powf(1.4) * night * (1.0 - 0.8 * cloud) * (0.4 + 0.6 * mu))
}

/// Earth as a film shows it that is exposed for its clouds: what is dark gets
/// darker. Its colours stay. Where the Sun is low all is dark, and it does so less,
/// or the dusk would be gone.
fn film(c: Vec3, mu0: f32) -> Vec3 {
    let y = c.dot(vec3(0.2126, 0.7152, 0.0722)).max(0.0);
    c * (y / (y + 0.055 * (0.06 + 2.2 * mu0.max(0.0)).min(1.0)))
}
