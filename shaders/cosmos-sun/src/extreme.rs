//! The grade "Extreme": the same star with everything above it as gas that has
//! depth. The other grades do not use any of this. In order:
//!
//! 1. `gas_fs`: steps along the line of sight through clouds, jets, and an
//!    eruption if there is one. They hide each other and what is behind them.
//! 2. `sky_fs`: corona, glow, and the front that runs ahead of an eruption.
//! 3. `body_fs`: the surface, with the light of the loops on it.
//! 4. `lay_fs`: the gas before all that.
//! 5. `strand_*`: loops, with gas that flows and drops that fall in them.
//!
//! A picture is drawn once or several times, each time from another place in
//! the pixel; `camera.rs` puts them together and is the camera.
//!
//! Heights and widths of gas are in Mm on the Sun, and go with the star's scale.

use crate::fire;
use crate::paint::sweep;
use crate::shape::{hash, step, turn};
use crate::{
    cover, darkened, depth_of, filtered, four, glow_at_edge, grains, hit, light, mix, sight,
    unit_or, within, Cube, Dark, Flat, Hit, Look, Spot, Volume, SPOTS,
};
use spirv_std::glam::{vec2, vec3, vec4, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::Sampler;

/// Lights that loops are to their surroundings. The host has the number too.
pub const LIGHTS: usize = 24;
/// More steps than any picture asks for: 260 is the most.
const STEPS: i32 = 512;

/// Flares and eruptions that there can be at a time. The host has the number too: only the
/// first few of them have a rope.
pub const BURSTS: usize = 12;

/// A flare or an eruption, as the ground and the air around it have to know it. The rope of
/// an eruption is in `rope.rs`.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Burst {
    /// Its place on the ground, and minutes since its rope began to rise.
    pub base: Vec4,
    /// Towards one foot, and how high its top is.
    pub along: Vec4,
    /// Up, and half the way between its feet.
    pub up: Vec4,
    /// Turns of the rope, how far the ribbons are from the line between them, how bright
    /// they are, and a number of its own.
    pub rope: Vec4,
    /// How far the wave on the ground is and how strong, how much the gas is still
    /// where it was along the rope, and how much there is of all of it: less than none if
    /// the rope does not tear. Nothing without a rope.
    pub fall: Vec4,
    /// How bright the loops between the ribbons get, minutes since the light began to rise
    /// (less than none before that), how far apart the ribbons end up, and the minutes in
    /// which they get halfway there.
    pub glow: Vec4,
    /// How much darker it is around it afterwards, how much it announces itself, how much
    /// of the gas rains down in its loops, and whether there is one at all.
    pub after: Vec4,
}

/// What this grade needs besides [`Look`], std140, 1,808 bytes. Mirrored on the
/// host.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Extra {
    /// Where in the pixel this sample lies, from its middle, a number of the
    /// sample, and pixels of the image in one of the gas.
    pub lens: Vec4,
    /// Shortest step through gas, most steps, how many lights, and a number of
    /// the picture, for the grain of the film.
    pub march: Vec4,
    /// How much there is of jets, clouds, corona and loops.
    pub share: Vec4,
    /// Flares and eruptions, or places for them.
    pub bursts: [Burst; BURSTS],
    /// Exposure, share of light that spreads, corner shade, and grain.
    pub camera: Vec4,
    /// Pieces that a thread of a loop has between two points of its path, pieces of a
    /// thread of an eruption, nothing, and how many pieces can fall back in each.
    pub finer: Vec4,
    /// Places of light above the ground, and how strong.
    pub lights: [Vec4; LIGHTS],
}

/// The place in the picture that this sample looks at.
fn shifted(at: Vec4, x: &Extra) -> Vec4 {
    vec4(at.x + x.lens.x, at.y + x.lens.y, at.z, at.w)
}

/// How much light of the loops arrives at a place.
fn lit(x: &Extra, p: Vec3, scale: f32) -> f32 {
    let mut sum = 0.0;
    let n = x.march.z as usize;
    let near = 9.0 * scale;
    let mut i = 0;
    while i < n && i < LIGHTS {
        let l = x.lights[i];
        i += 1;
        let d = l.truncate() - p;
        let d2 = (d.dot(d) + near * near) / (near * near);
        sum += l.w / (d2 * d2.sqrt());
    }
    sum
}

// ------------------------------------------------------------------ gas

/// What a place holds: how dense, and how bright its own light is.
#[derive(Copy, Clone)]
struct Gas {
    dense: f32,
    bright: f32,
}

/// Clouds hang over the dark threads like curtains. `c`: how far the middle of
/// the nearest one is, how far along it, how high it is there, and how far with a side.
/// `n`: up. `over`: 1 where one looks down on it from afar.
#[allow(clippy::too_many_arguments)]
fn curtain(
    c: Vec4,
    over: f32,
    n: Vec3,
    foot: Vec3,
    h: f32,
    t: f32,
    px: f32,
    volume: &Volume,
    wrap: &Sampler,
) -> Gas {
    let none = Gas {
        dense: 0.0,
        bright: 0.0,
    };
    // Parts of it rise and others sink again, within hours.
    let tides = four(
        volume,
        wrap,
        foot * (1.0 / 58.0) + n * sweep(t, 58.0, 0.012) + Vec3::splat(17.0),
    );
    let tall = c.z * (0.88 + 0.62 * tides.y).clamp(0.30, 1.30);
    if tall < 3.0 || h > 1.35 * tall + 6.0 {
        return none;
    }
    let far = c.w.abs().max(c.x - 3.0);
    let across = if c.w < 0.0 { -far } else { far };
    let slow = four(
        volume,
        wrap,
        foot * 0.030 + n * (0.026 * h + sweep(t, 33.0, 0.012)),
    );
    let mid = four(
        volume,
        wrap,
        foot * 0.095 + n * (0.080 * h + sweep(t, 10.5, 0.035)) + Vec3::splat(3.7),
    );
    let up = h / tall;
    // Swirls, the wider the higher.
    let loose = 0.75 + 0.55 * step(0.0, 0.8, up);
    // Along it, across it, and up: only there can what falls go on for hours.
    let q =
        vec3(c.y, across, 0.0) + slow.truncate() * (15.0 * loose) + mid.truncate() * (6.5 * loose);
    let y = h + 9.0 * loose * slow.w + 4.0 * loose * mid.y;
    let z = across + loose * (8.0 * slow.x + 3.0 * mid.z);
    let roof = tall * (0.74 + 0.55 * slow.w + 0.12 * mid.w);
    let wide = 2.6 + 0.065 * h + 4.5 * (mid.w + 0.25 * slow.x).max(0.0);
    // From above a real one is thin and has gaps, and feathers where a leg comes down.
    let wide = wide * (1.0 - over * (0.50 - 0.45 * (slow.z + 0.5 * mid.x).max(0.0)));
    let inside = 1.0 - step(0.35 * wide, 1.55 * wide, z.abs());
    let top = 1.0 - step(0.55, 1.0, h / roof.max(2.0));
    let long = four(volume, wrap, foot * (1.0 / 47.0) + Vec3::splat(11.0));
    let whole = step(-0.45, 0.45, long.y + 0.45 * slow.y + 0.3 * mid.w);
    let shape = inside * top * step(3.0, 13.0, tall) * (1.0 - 0.85 * over * (1.0 - whole));
    if shape <= 0.004 {
        return none;
    }
    // Threads that hang and stream down.
    let fall = 3.2 * t;
    let a = four(volume, wrap, q * 0.42 + Vec3::Z * ((y + fall) * 0.075));
    let mut thread = 0.80 * a.x * (1.0 - step(1.6, 4.0, px));
    if px < 1.1 {
        let b = four(
            volume,
            wrap,
            q * 1.02 + Vec3::Z * ((y + 1.4 * fall) * 0.14) + Vec3::splat(5.0),
        );
        thread += 0.62 * b.y * (1.0 - step(0.5, 1.1, px));
    }
    let body = four(
        volume,
        wrap,
        q * 0.115 + Vec3::Z * ((y + 0.3 * fall) * 0.075) + Vec3::splat(9.0),
    );
    // Arches at its feet, where the ground shows through.
    let feet = 1.0 - (1.0 - step(0.10, 0.42, up)) * step(-0.25, 0.35, body.w);
    let dense = shape * feet * (0.30 + 0.85 * body.x + 0.95 * thread).max(0.0);
    Gas {
        dense: 0.85 * dense,
        bright: 0.50 + 0.95 * within(0.4 + thread) + 0.40 * within(body.y),
    }
}

/// Jets: gas shot up in thin threads, thick where the net of the ground is
/// bright. As in fur, a thread keeps its foot and leans.
#[allow(clippy::too_many_arguments)]
fn jet(look: &Look, n: Vec3, h: f32, px: f32, strong: f32, volume: &Volume, wrap: &Sampler) -> Gas {
    let t = look.when.x;
    let foot = n * (look.star.x / look.star.y);
    let slow = four(volume, wrap, foot * (1.0 / 13.0) + Vec3::splat(3.3));
    let lean = slow.truncate() - n * slow.truncate().dot(n);
    let g = foot + lean * (0.75 * h) + Vec3::splat(0.05 * t);
    let a = four(volume, wrap, g * 0.62);
    // From far away they are one soft fringe: what is finer than a pixel would
    // flicker.
    let mut v = 0.95 * a.x * (1.0 - step(0.9, 2.4, px)) + 0.12 * step(0.9, 2.4, px);
    if px < 0.9 {
        let b = four(volume, wrap, g * 1.55 + Vec3::splat(7.0));
        v += 0.62 * b.z * (1.0 - step(0.35, 0.9, px));
    }
    let tall = ((1.6 + 6.4 * strong) * (0.70 + 0.35 * slow.w + 0.75 * v))
        .max(0.4)
        .min(FUR - 0.4);
    let x = h / tall;
    let one = (1.0 - x).max(0.0);
    Gas {
        dense: one * (0.25 + 1.1 * v + 0.35 * strong).max(0.0),
        bright: 0.62 + 0.55 * within(0.5 + 0.7 * v) - 0.22 * x.min(1.0),
    }
}

/// Mm above the ground that clouds reach at most, and jets.
const CEILING: f32 = 96.0;
const FUR: f32 = 11.0;

#[spirv(fragment)]
#[allow(clippy::too_many_arguments)]
pub fn gas_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] spots: &[Spot],
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 3)] map: &Cube,
    #[spirv(descriptor_set = 0, binding = 6)] wrap: &Sampler,
    #[spirv(descriptor_set = 0, binding = 7)] smp: &Sampler,
    #[spirv(uniform, descriptor_set = 2, binding = 0)] x: &Extra,
    #[spirv(descriptor_set = 2, binding = 1)] clouds: &Cube,
    out: &mut Vec4,
) {
    let per = x.lens.w;
    let at = vec4(at.x * per + x.lens.x, at.y * per + x.lens.y, 0.0, 1.0);
    let s = sight(look, at);
    *out = Vec4::ZERO;
    let (r, scale) = (look.star.x, look.star.y);
    let half = |high: f32| {
        let to = r + high * scale;
        ((to - s.miss) * (to + s.miss)).max(0.0).sqrt()
    };
    // Where the line ends: at the ground, or on the far side of it all.
    let ground = s.miss < r && s.along > 0.0;
    let stop = if ground { s.along - half(0.0) } else { 1e9 };
    let roof = half(CEILING);
    // Where it comes into the clouds' and the jets' part of the air.
    let shell = |half: f32| if half > 0.0 { s.along - half } else { 1e9 };
    let (to_clouds, to_jets) = (shell(roof), shell(half(FUR)));
    let begin = (s.along - roof).max(0.0);
    let end = (s.along + roof).min(stop);
    let any = roof > 0.0 && end > begin;
    if !any {
        return;
    }
    // What is far away is drawn in longer steps, and jets not at all.
    let disc = look.disc.z;
    let seen = step(26.0, 80.0, disc);
    if seen <= 0.0 {
        return;
    }
    // Spots have no jets.
    let mut furry = x.share.x;
    // Nor does the fringe where it is no wider than a pixel or two: that would flicker.
    furry *= 1.0 - step(3.0, 7.0, s.pixel * s.along.max(0.0) * per / scale);
    if ground && furry > 0.0 {
        let p = look.eye.truncate() + s.dir * stop;
        let many = look.disc.w as usize;
        let mut i = 0;
        while i < many && i < SPOTS {
            let spot = spots[i];
            i += 1;
            let d = p - spot.at.truncate();
            let far = d.dot(d) / (spot.rest.x * spot.rest.x);
            if far < 1.7 {
                furry *= step(0.5, 1.6, far);
            }
        }
    }
    // The samples of a pixel take turns, so that together they are even.
    let seed = hash((at.x - x.lens.x) as i32, (at.y - x.lens.y) as i32, 17) + 0.618_034 * x.lens.z;
    let seed = seed - seed.floor();
    let least = x.march.x;
    let most = x.march.y as i32;
    let mut far = begin;
    let mut through = 1.0;
    let mut sum = Vec3::ZERO;
    let mut i = 0;
    let wash = 1.0 - step(r - 14.0 * scale, r + 2.0 * scale, s.miss);
    // From further away one looks down on the jets, and between them on the ground: all of
    // them together were a veil that took half of its light and most of its pattern.
    if ground {
        let there = s.pixel * (s.along - half(0.0)).max(0.0) * per / scale;
        furry *= 1.0 - wash * step(0.10, 0.40, there);
    }
    while i < most && i < STEPS && far < end && through > 0.02 {
        i += 1;
        let px = s.pixel * far * per / scale;
        let fine = least.max(mix(0.34, 0.20, step(2.4, 6.0, px)) * px) * (1.0 + 0.012 * i as f32);
        // From afar a cloud before the disc is a dark line, close by one sees through it.
        let afar = step(0.12, 0.6, px / per);
        // Another place within the step for every pixel and sample, or the steps
        // would show as a pattern.
        let p = look.eye.truncate() + s.dir * (far + fine * scale * seed);
        let away = p.length();
        let h = (away - r) / scale;
        let n = p * (1.0 / away);
        // At least this far to anything.
        let mut free = 1e9f32;
        let mut dense = 0.0;
        let mut bright = 0.0;
        let mut thick = false;
        let mut add = |g: Gas| {
            dense += g.dense;
            bright += g.dense * g.bright;
        };
        let rising = far > s.along;
        if h < CEILING {
            let c: Vec4 = clouds.sample_by_lod(*smp, n, 0.0);
            let to = (c.x - 21.0).max(0.7 * (h - 1.35 * c.z - 6.0));
            let to = if c.z < 3.0 { (c.x - 21.0).max(8.0) } else { to };
            if to <= 0.0 && x.share.y > 0.0 {
                let mut g = curtain(
                    c,
                    wash * afar,
                    n,
                    n * (r / scale),
                    h,
                    look.when.x,
                    px,
                    volume,
                    wrap,
                );
                g.dense *= x.share.y;
                add(g);
                // Longer steps where the gas is not.
                free = if c.x < 9.0 { 0.0 } else { fine };
                thick |= g.dense > 0.0;
            } else {
                free = to.max(fine);
            }
            if h < FUR && furry > 0.0 {
                let strong = step(-0.5, 1.5, filtered_at(look, n, map, smp, 1.5));
                let mut g = jet(look, n, h.max(0.0), px, strong, volume, wrap);
                g.dense *= 0.62 * furry;
                add(g);
                free = 0.0;
            } else if !rising {
                free = free.min(((to_jets - far) / scale).max(fine));
            }
        } else if !rising {
            free = ((to_clouds - far) / scale).max(fine);
        }
        let go = free.max(if thick { 0.40 * fine } else { fine });
        let go = go.min((end - far) / scale + 1e-3);
        if dense > 0.002 {
            let own = bright / dense;
            let step_long = go.min(fine);
            let took = 1.0 - (-0.34 * (1.0 + 1.6 * wash * afar) * dense * step_long).exp();
            // Light of the ground, less of it higher up, and of the loops.
            let below = 1.0 - (1.0 - (r / away) * (r / away)).max(0.0).sqrt();
            let glow = lit(x, p, scale);
            let share = (0.30 + 0.70 * below) * own + 0.35 * glow;
            // Before the star it hides more than it gives.
            let give = mix(1.0, mix(0.30, 0.09, afar), wash);
            let thin = within(1.3 - 0.5 * dense);
            let share = share * share * 1.12;
            let much = (0.70 * share + 0.16 * dense.min(1.6)) * mix(1.0, 0.72, wash);
            let much = 0.36 * much * (0.45 + 0.9 * much);
            sum += fire::ember(much) * (3.6 * through * took * give * (1.0 + 0.25 * thin));
            through *= 1.0 - took;
        }
        far += go * scale;
    }
    let shown = look.shown.x * look.shown.z * seen;
    *out = (sum * shown).extend((1.0 - through) * seen * look.shown.z);
}

/// What the filter shows at a place, from a smaller size of the map.
pub fn filtered_at(look: &Look, n: Vec3, map: &Cube, smp: &Sampler, lod: f32) -> f32 {
    let a = n.abs();
    let most = a.x.max(a.y).max(a.z);
    let c: Vec4 = map.sample_by_lod(*smp, crate::even(n, most), lod);
    mix(c.x, c.y, look.when.y) * crate::paint::RANGE + crate::paint::LEAST
}

/// The gas onto the picture.
#[spirv(fragment)]
pub fn lay_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 7)] smp: &Sampler,
    #[spirv(descriptor_set = 1, binding = 0)] gas: &Flat,
    out: &mut Vec4,
) {
    let uv = vec2(at.x / look.size.x, at.y / look.size.y);
    let c: Vec4 = gas.sample_by_lod(*smp, uv, 0.0);
    *out = c;
}

// ------------------------------------------------------------------ the surface

/// The temperature of the ground as the eye sees it, over that of the star.
#[allow(clippy::too_many_arguments)]
fn surface(
    look: &Look,
    h: &Hit,
    dark: &Dark,
    volume: &Volume,
    grain: &Flat,
    wrap: &Sampler,
) -> f32 {
    let mut heat = (0.75 * (h.mu + 2.0 / 3.0)).powf(0.25);
    let quiet = 1.0 - dark.fringe.max(dark.middle);
    if h.px < 3.0 * look.star.z && quiet > 0.0 {
        let bend = four(volume, wrap, h.p * (0.30 / look.star.z)).truncate();
        let g = grains(look, h, bend, grain, wrap) * (0.55 + 0.45 * h.mu);
        heat *= 1.0 + heat * look.heat.z * look.star.w * 1.35 * g * quiet;
    }
    let mid = mix(1.0, look.heat.y, 0.27);
    let fringe = mid * (1.0 + 0.13 * dark.threads) * (0.85 + 0.15 * h.mu);
    heat = mix(heat, fringe, dark.fringe);
    mix(heat, look.heat.y * (0.90 + 0.07 * h.mu), dark.middle)
}

#[spirv(fragment(depth_replacing))]
#[allow(clippy::too_many_arguments)]
pub fn body_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] spots: &[Spot],
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 3)] map: &Cube,
    #[spirv(descriptor_set = 0, binding = 4)] grain: &Flat,
    #[spirv(descriptor_set = 0, binding = 5)] colours: &Flat,
    #[spirv(descriptor_set = 0, binding = 6)] wrap: &Sampler,
    #[spirv(descriptor_set = 0, binding = 7)] smp: &Sampler,
    #[spirv(uniform, descriptor_set = 2, binding = 0)] x: &Extra,
    #[spirv(descriptor_set = 2, binding = 1)] clouds: &Cube,
    #[spirv(frag_depth)] depth: &mut f32,
    out: &mut Vec4,
) {
    let s = sight(look, shifted(at, x));
    let c = cover(look, &s);
    if c.x <= 0.0 {
        spirv_std::arch::kill();
    }
    let h = hit(look, &s);
    let wide = h.px / h.mu.max(0.12).sqrt();
    let dark = darkened(look, &h, wide, spots, volume, wrap);
    let c = c.x * c.y;
    let filter = look.heat.w;
    let mut rgb = Vec3::ZERO;
    if filter < 1.0 {
        let heat = surface(look, &h, &dark, volume, grain, wrap);
        rgb = light(look, heat, colours, smp) * (1.0 - filter);
    }
    if filter > 0.0 {
        let says = filtered(look, &h, map, smp);
        let mut much = fire::burning(look, x, &h, s.dir, &dark, says, volume, grain, wrap);
        // The loops shine on it, and more on what is bright itself.
        let glow = lit(x, h.p, look.star.y);
        much += (0.55 * much + 0.05) * (glow / (1.0 + 0.40 * glow));
        rgb += fire::ember(much) * filter;
    }
    rgb += look.tint.truncate() * (0.5 * glow_at_edge(look) * (1.0 - filter));
    // A cloud takes light from the ground below it.
    let near: Vec4 = clouds.sample_by_lod(*smp, h.n, 0.0);
    let shade = (-near.x * near.x / 160.0).exp() * within(near.z / 30.0);
    rgb *= 1.0 - 0.34 * filter * look.shown.z * shade;
    *out = (rgb * (look.shown.x * c)).extend(c);
    *depth = depth_of(look, s.dir * h.away);
}

// ------------------------------------------------------------------ around it

/// Light of thin gas along a line that passes a place where it is densest at a
/// distance: that of a ball whose light falls off with the fourth power. `to`:
/// from the eye to the place.
fn halo(to: Vec3, dir: Vec3, wide: f32) -> f32 {
    let along = to.dot(dir);
    let b2 = (to.dot(to) - along * along).max(0.0);
    let a2 = b2 + wide * wide;
    let a = a2.sqrt();
    // From the eye on, not from behind it.
    let part = 0.5 + 0.5 * along / (along * along + a2).sqrt();
    wide * wide * wide / (a2 * a) * part
}

#[spirv(fragment)]
#[allow(clippy::too_many_arguments)]
pub fn sky_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 6)] wrap: &Sampler,
    #[spirv(uniform, descriptor_set = 2, binding = 0)] x: &Extra,
    out: &mut Vec4,
) {
    let at = shifted(at, x);
    let s = sight(look, at);
    let (r, scale) = (look.star.x, look.star.y);
    let c = cover(look, &s).x;
    if s.along > 0.0 && c >= 1.0 {
        spirv_std::arch::kill();
    }
    let disc = look.disc.z;
    let high = s.miss - r;
    // The glow of the other grades, around a dot as around a disc.
    let off = vec2(at.x, at.y) - vec2(look.disc.x, look.disc.y);
    // By the line of sight itself: beside the middle of the picture a disc is no circle.
    let out_at = if s.along <= 0.0 {
        1e5
    } else {
        (high / (s.pixel * s.along)).max(0.0)
    };
    let size = 1.6 + 0.045 * disc.min(3.0 * look.size.y);
    let tail = (1.0 + out_at / size).powf(-2.1);
    let edge = glow_at_edge(look);
    let mut sum = crate::glows(look) * (edge * tail);
    // The corona: rays that bend, from close above the ground outward. Light
    // falls off steeply at first and slowly further out.
    let much = x.share.z * look.shown.z * step(12.0, 60.0, disc);
    if much > 0.0 && (s.along > 0.0 || look.eye.w < 3.0 * r) {
        // The place before the eye that is closest to the star, and how much of
        // the gas lies before the eye.
        let ahead = s.along.max(0.0);
        let q = look.eye.truncate() + s.dir * ahead;
        let up = (q.length() / r - 1.0).max(0.0);
        let part = 0.5 + 0.5 * s.along / (s.along * s.along + 0.09 * r * r).sqrt();
        // The place on the edge below, so that a ray stands upright in the
        // picture.
        let away = look.eye.w;
        let e = look.eye.truncate() * (1.0 / away);
        let aside = unit_or(s.dir - e * s.dir.dot(e), look.up.truncate());
        let low = r / away;
        let u = e * low + aside * (1.0 - low * low).max(0.0).sqrt();
        let way = (1.0 + up).ln();
        // The rays lean together over some places and apart over others.
        let slow = four(volume, wrap, u * 2.3 + Vec3::splat(1.7));
        let across = aside.cross(e);
        let v = unit_or(u + across * (slow.y * 0.30 * (1.0 - (-1.7 * way).exp())), u);
        let drift = 0.006 * look.when.x;
        let wide = four(volume, wrap, v * 3.1 + Vec3::splat(9.0 - 0.05 * way));
        let a = four(volume, wrap, v * 14.0 + Vec3::splat(0.35 * way - drift));
        let b = four(
            volume,
            wrap,
            v * 39.0 + Vec3::splat(5.0 + 0.7 * way - 1.7 * drift),
        );
        let c = four(
            volume,
            wrap,
            v * 97.0 + Vec3::splat(8.0 + 1.3 * way - 2.9 * drift),
        );
        let far = 1.0 - step(0.35, 1.3, s.pixel * away * 97.0 / r);
        let rays = 0.34 * a.x + 0.34 * b.y + 0.36 * c.z * far;
        // Streamers: broad where the field closes, and drawn to a point.
        let streamer = step(-0.25, 0.60, wide.x + 0.30 * a.y);
        let near = (-up / 0.035).exp();
        let mid = (-up / 0.13).exp();
        let slowly = 1.0 / ((1.0 + 1.9 * up) * (1.0 + 1.9 * up) * (1.0 + 1.9 * up));
        let fall = 0.50 * near + 0.24 * mid + 0.15 * slowly * mix(0.22, 1.8, streamer);
        // From inside it one sees less of it, and what is before it better.
        let much = much * mix(0.30, 1.0, step(0.03, 0.40, away / r - 1.0));
        let fine =
            (1.0 + (0.45 + 1.0 * step(0.0, 0.20, up)) * rays * (0.7 + 0.8 * streamer)).max(0.0);
        let warm = vec3(1.0, mix(0.20, 0.34, step(0.0, 0.5, up)), 0.05) * 1.7;
        let colour = warm.lerp(
            look.hot.truncate() * vec3(0.92, 1.03, 1.25),
            (0.05 + 0.6 * step(0.15, 1.2, up)) * (1.0 - step(0.6, 1.6, disc / look.size.y)),
        );
        sum += colour * (much * 0.20 * part * fall * fine);
    }
    // Hot gas around the loops.
    let many = x.march.z as usize;
    let mut haze = 0.0;
    let mut i = 0;
    while i < many && i < LIGHTS {
        let l = x.lights[i];
        i += 1;
        haze += l.w * halo(l.truncate() - look.eye.truncate(), s.dir, 26.0 * scale);
    }
    sum += vec3(2.0, 0.60, 0.10) * (0.006 * haze * look.shown.z);

    // Rays of a lens around a small bright disc.
    let star = 1.0 - step(0.012, 0.09, disc / look.size.y);
    if star > 0.0 {
        let d = off.length().max(0.5);
        let angle = off.y.atan2(off.x) + 0.26;
        let blade = |n: f32, sharp: f32| (n * angle).cos().abs().powf(sharp);
        let reach = 0.018 * look.size.y + 0.8 * disc;
        let spread = (d / reach).max(0.02);
        let rays = blade(3.0, 90.0 * spread.min(8.0) + 12.0) + 0.35 * blade(4.0, 160.0);
        let soft = (1.0 + (disc / 3.0)) / (1.0 + disc);
        sum += look.hot.truncate()
            * (star * 0.42 * edge * soft * rays / (1.0 + spread * spread * 1.4));
    }
    let dither = 1.0 + 0.03 * (hash(at.x as i32, at.y as i32, 3) - 0.5);
    *out = (sum * (look.shown.x * dither)).extend(look.when.w);
}

// ------------------------------------------------------------------ loops

/// Points of a thread. The host has the number too.
pub const POINTS: usize = 64;
/// Half the width of what a thread is drawn into, over that of the thread.
const REACH: f32 = 2.3;

/// As `above::loop_vs`, with more to tell: `threads[2 i + 1].w` is how much
/// falls back down in it, and `threads[2 i + 1].z` its bundle. What a bundle does at a moment
/// the host works out, for the light it gives to its surroundings too: how bright it is, how
/// bright a flare makes it, how much rains down in it, how much of it is there, and in a second
/// row how far it is to its side, in Mm.
#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn strand_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 1, binding = 0)] points: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 1, binding = 1)] threads: &[Vec4],
    #[spirv(uniform, descriptor_set = 2, binding = 0)] x: &Extra,
    #[spirv(storage_buffer, descriptor_set = 2, binding = 2)] lives: &[Vec4],
    #[spirv(position)] out_pos: &mut Vec4,
    out_off: &mut Vec4,
    out_light: &mut Vec4,
    out_own: &mut Vec4,
) {
    let side = if vertex & 1 == 0 { -1.0 } else { 1.0 };
    let first = instance as usize * POINTS;
    let one = threads[2 * instance as usize];
    let two = threads[2 * instance as usize + 1];
    let (eye, r, scale) = (look.eye.truncate(), look.star.x, look.star.y);
    // A smooth curve through the points of the path (Catmull and Rom): where a
    // loop is seen from its side its top is a sharp bend.
    let last = POINTS as i32 - 1;
    let at = (vertex / 2) as f32 / x.finer.x;
    let i = (at as i32).min(last - 1);
    let f = at - i as f32;
    let a = points[first + (i - 1).max(0) as usize];
    let b = points[first + i as usize];
    let c = points[first + (i + 1) as usize];
    let d = points[first + (i + 2).min(last) as usize];
    let (f2, f3) = (f * f, f * f * f);
    let here = (b * 2.0
        + (c - a) * f
        + (a * 2.0 - b * 5.0 + c * 4.0 - d) * f2
        + (b * 3.0 - a - c * 3.0 + d) * f3)
        * 0.5;
    let here = here.truncate().extend(b.w + (c.w - b.w) * f);
    let along = ((c - a)
        + (a * 2.0 - b * 5.0 + c * 4.0 - d) * (2.0 * f)
        + (b * 3.0 - a - c * 3.0 + d) * (3.0 * f2))
        .truncate();
    let bends = ((a * 2.0 - b * 5.0 + c * 4.0 - d) * 2.0 + (b * 3.0 - a - c * 3.0 + d) * (6.0 * f))
        .truncate();
    let p = here.truncate();
    let high = p.length() - r;
    let aside = along.cross(p);
    let aside = aside * (1.0 / aside.length().max(1e-6));
    // How far the bundle is to its side, most in its middle: the host has worked it out.
    let middle = (core::f32::consts::PI * within(here.w / one.z)).sin();
    let turn = turn(look.when.x, two.x, one.y);
    let moved = scale * lives[2 * two.z as usize + 1].x + 0.05 * one.z * turn.aside;
    let p = p + aside * (middle * moved);
    let p = p * (1.0 + 0.10 * turn.up * high / (r + high));

    let q = p - eye;
    let far = q.length().max(1e-6);
    let mut c = look.clip * q.extend(1.0);
    let d = look.clip * along.extend(0.0);
    let way = vec2(
        (d.x * c.w - c.x * d.w) * look.size.x,
        (d.y * c.w - c.y * d.w) * look.size.y,
    );
    // How sharply it turns in the picture: half its width stays well inside.
    let e = look.clip * bends.extend(0.0);
    let bent = vec2(
        (e.x * c.w - c.x * e.w) * look.size.x,
        (e.y * c.w - c.y * e.w) * look.size.y,
    );
    let to = 1.0 / (2.0 * c.w * c.w).max(1e-12);
    let (v, bent) = (way * to, bent * to);
    let fast = v.length();
    let round = fast * fast * fast / (v.x * bent.y - v.y * bent.x).abs().max(1e-6);
    let way = way * (1.0 / way.length().max(1e-20));
    let per = scale / (look.size.w * far);
    // Thin at the feet and wider at the top.
    let up = here.w.min(one.z - here.w) / one.z;
    // Two in five are broad soft veils between the threads.
    let kind = one.y * 7.31 - (one.y * 7.31).floor();
    let veil = step(0.58, 0.66, kind);
    let wide = mix(0.11 + 0.17 * one.y, 0.9 + 2.6 * one.y, veil);
    let wide = wide * (0.8 + 1.1 * step(0.0, 0.45, up));
    let now = lives[2 * two.z as usize];
    let (life, flare, there) = (now.x, now.y, now.w);
    // Where a pixel is wide they are softer still, the bright ones most, or they would flicker.
    let coarse = step(1.5, 4.0, 1.0 / per);
    // In a small picture of the whole star no single one is to be seen: all shine alike, and
    // the bundles are less apart.
    let small = step(3.0, 6.0, 1.0 / per);
    let lit = mix(turn.lit, 1.05 * turn.there, small);
    let least = mix(0.62, 0.95 + 0.55 * step(0.4, 1.2, life * lit), coarse);
    let least = least * (1.0 + 0.35 * small);
    let size = (wide * per).min(0.35 * round).max(least);
    let off = side * REACH * size;
    // The picture's shift within the pixel, as for everything else.
    c.x -= x.lens.x * 2.0 / look.size.x * c.w;
    c.y += x.lens.y * 2.0 / look.size.y * c.w;
    *out_pos = c + vec4(
        -way.y * off * 2.0 / look.size.x * c.w,
        way.x * off * 2.0 / look.size.y * c.w,
        0.0,
        0.0,
    );
    if c.w <= 1e-4 {
        *out_pos = vec4(0.0, 0.0, -1.0, 1.0);
    }
    // Along it one looks through more gas.
    let look_along = along.dot(q) / (along.length().max(1e-6) * far);
    let open = (1.0 - look_along * look_along).max(0.05);
    // A broad strip cannot turn as sharply as a thin one: it fades where it is
    // seen from its end.
    // And close to the eye it would be a fog.
    let calm = step(0.42, 0.85, open)
        * step(40.0, 150.0, far / scale)
        * step(1.2, 3.5, round / (wide * per));
    let deep = mix(1.0 / open.sqrt(), calm, veil);
    let thin = (wide * per / least).min(1.0) * mix(1.70, 0.22, veil);
    // Bright at the feet, and what is high is thin.
    let foot = 1.0 + 1.7 * (-up * one.z / (9.0 * scale)).exp();
    // And from there the brightest does not stand out as much.
    let much = mix(life, (0.5 * life).sqrt(), small) * lit;
    let much = much * mix(1.0, 1.35 / (1.0 + 0.7 * much), coarse);
    let flares = flare * (0.08 + 5.0 * one.x) * turn.there;
    let light = (one.x * much + flares) * foot * thin * deep * there;
    let light = light * (0.18 + 0.82 * (-high / (60.0 * scale)).exp());
    *out_off = vec4(side * REACH, far, here.w / scale, one.z / scale);
    *out_light = vec4(
        light * x.share.w,
        within(1.5 * flare).max(one.w),
        life,
        two.w * now.z * turn.there,
    );
    *out_own = vec4(one.y * 31.0 + 32.0 * turn.own, two.x * 31.0, instance as f32 * 0.61803, veil);
}

#[spirv(fragment)]
#[allow(clippy::too_many_arguments)]
pub fn strand_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(descriptor_set = 0, binding = 2)] volume: &Volume,
    #[spirv(descriptor_set = 0, binding = 6)] wrap: &Sampler,
    #[spirv(uniform, descriptor_set = 2, binding = 0)] x: &Extra,
    off: Vec4,
    light: Vec4,
    own: Vec4,
    out: &mut Vec4,
) {
    let t = look.when.x;
    let edge = (-REACH * REACH).exp();
    let shape = ((-off.x * off.x).exp() - edge).max(0.0);
    let (way, long) = (off.z, off.w);
    let half = 0.5 * long;
    // From the top down, on either side.
    let down = (way - half).abs();
    let leg = if way < half { 0.0 } else { 7.7 };
    let up = half - down;
    // Hot gas streams up from the feet, unevenly.
    let a = four(
        volume,
        wrap,
        vec3((up - 2.6 * t) / 13.0, own.x + leg, own.y),
    );
    let b = four(
        volume,
        wrap,
        vec3((up - 3.7 * t) / 4.2, own.x + leg + 3.0, own.y),
    );
    // A veil is even: seen from its end, it would have rings.
    // The two streams meet at the top, where neither is seen any more.
    let meet = step(0.0, 0.22, down / half);
    let flow = 0.86 + meet * (mix(0.75, 0.30, own.w) * a.x + 0.42 * (1.0 - own.w) * b.y);
    let flow = flow.max(0.06);
    // No thread is lit all the way round: it comes out of nothing and ends in
    // nothing.
    let c = four(
        volume,
        wrap,
        vec3(way / 52.0 + 0.02 * t, own.x * 1.7 + 9.0, own.z * 5.3),
    );
    let flow = flow * (0.22 + 1.05 * step(-0.50, 0.35, c.y + 0.35 * c.z));
    let bright = light.x * flow;
    // Weak ones are ember red, strong ones gold and white.
    let mut sum = fire::ember(0.70 * bright) * vec3(1.0, 3.0, 3.0);
    let s = sight(look, shifted(at, x));
    // And cools at the top: drops fall, faster and faster up to 70 km/s, drawn
    // out as they go.
    if light.w > 0.0 && own.w < 0.5 {
        const PULL: f32 = 0.45;
        const FAST: f32 = 4.2;
        let turn = FAST * FAST / (2.0 * PULL);
        let when = if down < turn {
            (2.0 * down / PULL).sqrt()
        } else {
            FAST / PULL + (down - turn) / FAST
        };
        let c = four(
            volume,
            wrap,
            vec3((when - t) * 0.46, own.z * 3.1 + leg, own.x),
        );
        let d = four(
            volume,
            wrap,
            vec3((when - t) * 0.105, own.y + leg, own.y * 0.5 + 4.0),
        );
        let drop = step(0.30, 0.62, c.x + 0.30 * c.y) * step(-0.05, 0.35, d.x);
        // Smaller than two pixels, a drop would flicker.
        let px = s.pixel * off.y / look.star.y;
        let drop = drop * step(0.03, 0.20, down / half) * (1.0 - step(0.9, 2.6, px));
        let cool = vec3(2.4, 0.26, 0.02);
        let core = shape * shape;
        sum = sum * (1.0 - 0.75 * drop)
            + cool * (light.w * drop * (0.10 + 0.6 * light.x) * 1.9 * core);
    }
    let mut open = 1.0;
    if s.along > 0.0 && off.y >= s.along {
        open = within((s.miss - look.star.x) / (s.pixel * s.along).max(1e-6) + 0.5);
    }
    let before = 1.0
        - step(
            look.star.x - 14.0 * look.star.y,
            look.star.x + 2.0 * look.star.y,
            s.miss,
        );
    let open = open * mix(1.0, 0.62, before * step(0.0, 1.0, s.along));
    *out = (sum * (shape * open * look.shown.x * look.shown.z)).extend(0.0);
}
