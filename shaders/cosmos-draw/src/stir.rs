//! What a moon does to the ring right around it, finer than the particles can show it
//! (research/notes/ring-contact.md). The host is `cosmos-viewer/src/open_ring.rs`.
//!
//! **Simulated** are the lane a solid moon leaves, the wake, and how much ice has splashed off it
//! and where that flies. A particle stands for a piece of the ring some hundred kilometres wide,
//! so right at the moon there is nothing between them: without this module a smooth sheet cuts the
//! ball along a line. **Painted** here, from how the ring flows past the moon at each place:
//!
//! 1. **Rags.** Within about a radius of the moon the sheet is torn into shreds that drift with
//!    the flow and let through what is behind them. Where the ring runs into the moon more of it
//!    is left, and it is heaped up; in the lee there is next to none.
//! 2. **Height.** Stirred ice does not lie flat. At the gap of Daphnis it stands up as high as
//!    that moon is large (Cassini, PIA11677). So edges of lanes and of shadows are as ragged as
//!    the ice there is high.
//! 3. **Powder** over and under the ring where ice strikes the moon, thickest at its belt.
//!
//! Nothing here moves a particle. All of it follows from the moons' places, their speeds and the
//! run's time, so a pause, a replay and a way back show the same picture.

use crate::{noise, smoothstep as step};
use spirv_std::glam::{Vec2, Vec3, Vec4, vec2, vec3};
use spirv_std::num_traits::Float;

/// Where in the discs' buffer the moons' speeds begin, after the planet and eight moons with two
/// vectors each. Each has its velocity along the ring, the time in turns of [`churn`], and how
/// much of all this there is. The planet's says in x whether the card is a slow one, in y the same
/// time, and in z whether the edges of lanes are torn.
pub(crate) const FLOWS: usize = 18;
/// How long a shred drifts before another takes its place, in the ring's time (`CHURNS` on the
/// host).
const CHURNS: f32 = 0.12;
/// Beyond so many radii a moon does nothing of this; and on slow cards.
const REACH: f32 = 8.0;
const REACH_SLOW: f32 = 3.0;
/// Up to so many radii there may be powder.
const CLOUD: f32 = 2.5;
const CLOUD_SLOW: f32 = 1.8;

/// How many radii from a moon there may be something of it, and powder.
pub(crate) fn reach(discs: &[Vec4]) -> (f32, f32) {
    if discs[FLOWS].x > 0.5 {
        (REACH_SLOW, CLOUD_SLOW)
    } else {
        (REACH, CLOUD)
    }
}

/// Over how far the ice thins out at the edge of a lane, in the ring's units. By eye.
pub(crate) const THINS: f32 = 0.0085;
/// How much of the ring must be gone where that begins.
const GONE: f32 = 0.05;

/// Whether the ring is so thin there that its tile needs the shader that thins it out.
pub(crate) fn is_lane(discs: &[Vec4], c: Vec4) -> bool {
    discs[FLOWS].z > 0.5 && share(c) < 1.0 - GONE
}

/// How the ice lies in strands along the ring and in clumps, of many sizes down to a grain: about
/// -1 to 1, and in y the same of the smallest alone. It rides with the ice, so the ring's shear
/// draws it out. Two of the same kind take turns, or that would go on for ever.
/// `along` and `out`: how far a pixel reaches along the ring and outwards. What is smaller than
/// that is left out.
pub(crate) fn strands(discs: &[Vec4], q: Vec2, along: f32, out: f32) -> Vec2 {
    // The host's time begins again at 64 of its turns, and one of these is 8.
    const LONG: f32 = 8.0;
    // Read here: what a closure holds must be a number, not a place on the card.
    let turn = discs[FLOWS].y / LONG;
    let slow = discs[FLOWS].x > 0.5;
    let r = q.length().max(1e-3);
    let round = CHURNS * LONG / (r * r.sqrt());
    let one = |shift: f32| -> Vec3 {
        let t = turn + shift;
        let whole = t.floor();
        let part = t - whole;
        let a = -round * (part - 0.5);
        let (s, c) = (a.sin(), a.cos());
        // Round the planet as at the ring's middle, so that a length is a length.
        let y = vec2(q.x * c - q.y * s, q.x * s + q.y * c) * (0.7 / r);
        let seed = (whole % 8.0) * 5.3 + shift * 17.0;
        // The largest are long and the smallest nearly round.
        let (mut wide, mut long, mut much) = (110.0f32, 26.0f32, 0.5f32);
        let (mut n, mut last) = (0.0, 0.0);
        let mut k = 0;
        while k < if slow { 1 } else { 5 } {
            let there = 1.0 - step(0.25, 0.60, along * long + out * wide);
            if there > 0.0 {
                let p = vec3(y.x * long, y.y * long + seed, r * wide + 1.7 * seed);
                let one = noise(p) - 0.5;
                // From one size to the next without a step where a pixel gets too large for it.
                last += (one - last) * there;
                n += one * (there * much);
            }
            wide *= 2.1;
            long *= 2.9;
            much *= 0.72;
            k += 1;
        }
        vec3(n, last, 1.0 - (2.0 * part - 1.0).abs())
    };
    let (a, b) = (one(0.0), one(0.5));
    // As strong while both are seen as while one is.
    let by = 2.6 / (a.z * a.z + b.z * b.z).max(1e-3).sqrt();
    // One size alone is weaker than five.
    let all = if slow { 1.7 * by } else { by };
    vec2(
        (a.x * a.z + b.x * b.z) * all,
        (a.y * a.z + b.y * b.z) * by,
    )
}

/// Whether [`strands`] are to be seen at `q`. Slow cards have them only next to a moon.
pub(crate) fn has_strands(discs: &[Vec4], moons: usize, q: Vec2) -> bool {
    if discs[FLOWS].x < 0.5 {
        return true;
    }
    let mut k = 1;
    while k <= moons {
        let ball = discs[2 * k];
        let off = q - vec2(ball.x, ball.y);
        let reach = REACH_SLOW * ball.w;
        if discs[FLOWS + k].w > 0.0 && off.dot(off) < reach * reach {
            return true;
        }
        k += 1;
    }
    false
}

/// How much ice is left where a soft edge leaves `share` of it: strands and clumps of it reach out
/// and thin away. Where all or nothing is left they change nothing.
pub(crate) fn frayed(share: f32, n: f32) -> f32 {
    let edge = 4.0 * share * (1.0 - share);
    within(share + 0.75 * edge * n)
}

fn within(x: f32) -> f32 {
    x.max(0.0).min(1.0)
}

/// The ring's own way there: round, and against the clock.
fn ring_flow(q: Vec2) -> Vec2 {
    let r2 = q.dot(q).max(1e-4);
    // r^-1/2 along (-y, x) / r.
    vec2(-q.y, q.x) * (1.0 / (r2 * r2.sqrt()).sqrt())
}

/// A moon and the ring as it flows past.
#[derive(Copy, Clone)]
pub(crate) struct Moon {
    middle: Vec2,
    radius: f32,
    speed: Vec2,
    turn: f32,
    pub on: f32,
    /// Along the flow, which shreds are drawn out along.
    way: Vec2,
    slow: bool,
}

impl Moon {
    pub fn new(discs: &[Vec4], k: usize) -> Self {
        let (ball, flow) = (discs[2 * k], discs[FLOWS + k]);
        let middle = vec2(ball.x, ball.y);
        let speed = vec2(flow.x, flow.y);
        let round = ring_flow(middle);
        // Beside a moon that goes round with the ring the ice runs along the ring.
        let way = round - speed + round * 0.06;
        Self {
            middle,
            radius: ball.w,
            speed,
            turn: flow.z,
            on: flow.w,
            way: way * (1.0 / way.length().max(1e-5)),
            slow: discs[FLOWS].x > 0.5,
        }
    }

    /// Radii from its middle, along the ring.
    fn from(&self, q: Vec2) -> Vec2 {
        (q - self.middle) * (1.0 / self.radius)
    }

    /// How hard the ring runs into it there: 1 from ahead at the speed of the opening's throw.
    fn strikes(&self, q: Vec2, x: Vec2) -> f32 {
        let flow = ring_flow(q) - self.speed;
        let fast = flow.length().max(1e-5);
        let ahead = -flow.dot(x) / (fast * x.length().max(1e-3));
        let much = fast * (1.0 / 0.25);
        step(-0.15, 0.95, ahead)
            * (much * (2.0 - much))
                .max(0.0)
                .sqrt()
                .min(1.0)
                .max(step(1.0, 1.1, much))
    }

    /// Noise that drifts with the ring, about -1 to 1. Two of the same kind take turns, or it
    /// would be drawn out for ever. `x` in radii, `fine`: features to a radius, `pixel`: the
    /// longest way of a pixel there, in radii. What is smaller than that is left out.
    fn churn(&self, q: Vec2, x: Vec3, fine: f32, pixel: f32) -> f32 {
        let fine = fine.min(0.35 / pixel.max(1e-5));
        let small = 0.38 * (1.0 - step(0.30, 0.75, 2.7 * fine * pixel));
        let flow = (ring_flow(q) - self.speed) * (CHURNS / self.radius);
        // Faster than some radii in that time it is only a blur.
        let flow = flow * (1.0 / (1.0 + 0.25 * flow.length()));
        let one = |shift: f32| -> Vec2 {
            let t = self.turn + shift;
            let whole = t.floor();
            let part = t - whole;
            let y = vec2(x.x, x.y) - flow * (part - 0.5);
            let along = y.dot(self.way);
            let over = y.x * self.way.y - y.y * self.way.x;
            // The host's time begins again at 64.
            let seed = (whole % 64.0) * 7.3 + shift * 31.0;
            let p = vec3(along * 0.5, over, x.z * 1.3) * fine + vec3(seed, seed * 0.37, 3.1);
            let mut n = noise(p);
            if !self.slow && small > 0.0 {
                n = (1.0 - small) * n + small * noise(p * 2.7 + Vec3::splat(5.7));
            }
            vec2(n - 0.5, 1.0 - (2.0 * part - 1.0).abs())
        };
        let (a, b) = (one(0.0), one(0.5));
        // As strong while both are seen as while one is.
        let sum = a.x * a.y + b.x * b.y;
        sum * (3.4 / (a.y * a.y + b.y * b.y).max(1e-3).sqrt())
    }
}

/// The ring's plane at a place.
#[derive(Copy, Clone)]
pub(crate) struct Stirred {
    /// How much of the place the ice still covers. Not how thick it is: where much has splashed
    /// up, a twentieth of it would still hide everything, and a soft edge would be a hard one.
    pub left: f32,
    /// How much more is heaped there.
    pub much: f32,
    /// How high the ice stands over the plane there, in the ring's units, with a sign.
    pub over: f32,
    /// How high it stands about there.
    pub high: f32,
}

impl Stirred {
    pub const CALM: Self = Self {
        left: 1.0,
        much: 1.0,
        over: 0.0,
        high: 0.0,
    };

    /// With what moon `m` does. `pixel`: how long a pixel is there on the ring. `n`: [`strands`].
    pub fn by(self, m: &Moon, q: Vec2, pixel: f32, n: Vec2) -> Self {
        let (n, grain) = (n.x, n.y.max(-1.5).min(1.5));
        let x = m.from(q);
        let far = x.length();
        let reach = if m.slow { REACH_SLOW } else { REACH };
        if m.on <= 0.0 || far > reach {
            return self;
        }
        let strikes = m.strikes(q, x);
        let near = (-1.8 * (far - 1.0).max(0.0)).exp();
        let fades = 1.0 - step(0.55 * reach, reach, far);
        let pixel = pixel / m.radius;
        // Next to the moon it is swept bare, up to no even distance.
        let edge = 1.24 + 0.12 * n - 0.10 * strikes;
        let soft = 0.26 + 0.8 * pixel;
        // However soft, it begins outside of the moon, or the plane would cut it along a line.
        let left = 0.03 + 0.97 * step((edge - soft).max(1.03), edge + soft, far);
        // Beyond that it is torn, the less the farther, and then not at all.
        let torn = (1.0 - 0.6 * strikes) * step(0.05, 0.45, near);
        let left = left * (1.0 - 0.8 * torn * (1.0 - step(-1.1, 0.55, n)));
        let left = 1.0 - (1.0 - left) * m.on;
        let bank = (far - 1.55) * (1.0 / 0.38);
        let heap = 1.5 * strikes * (-bank * bank).exp() * (0.7 + 0.4 * n) * m.on;
        let high = m.radius * (0.05 + 0.10 * near * (0.5 + strikes)) * fades * m.on;
        Self {
            left: self.left * left,
            // Torn ice is in grains and small clumps, not smooth.
            much: self.much * (1.0 + heap.max(0.0)) * (1.0 + 0.6 * step(0.02, 0.4, near) * grain),
            over: self.over + 0.35 * high * n.max(-1.2).min(1.2),
            high: self.high.max(high),
        }
    }
}

/// Powder between the eye and what is behind it: how thick, and how much of that is in the Sun.
pub(crate) fn powder(
    m: &Moon,
    (eye, d): (Vec3, Vec3),
    end: f32,
    sun: Vec3,
    pixel: f32,
    grain: f32,
) -> Vec2 {
    let r = m.radius;
    // Where the line of sight is no higher over the ring than there is powder, and near it.
    let tall = 0.75 * r;
    let slope = if d.z.abs() < 1e-5 { 1e-5 } else { d.z };
    let (a, b) = ((tall - eye.z) / slope, (-tall - eye.z) / slope);
    let (mut from, mut to) = (a.min(b).max(0.0), a.max(b).min(end));
    let flat = vec2(d.x, d.y);
    let off = vec2(eye.x, eye.y) - m.middle;
    let a = flat.dot(flat).max(1e-8);
    let b = off.dot(flat);
    let cloud = if m.slow { CLOUD_SLOW } else { CLOUD };
    let root = b * b - a * (off.dot(off) - cloud * cloud * r * r);
    if root <= 0.0 {
        return Vec2::ZERO;
    }
    let root = root.sqrt();
    from = from.max((-b - root) / a);
    to = to.min((-b + root) / a);
    if to <= from {
        return Vec2::ZERO;
    }
    let steps = if m.slow { 3.0 } else { 10.0 };
    let one = (to - from) / steps;
    let (mut thick, mut lit) = (0.0f32, 0.0f32);
    // A slow card looks at the noise once, in the middle.
    let mut n = 0.0;
    if m.slow {
        let p = eye + d * (0.5 * (from + to));
        let q = vec2(p.x, p.y);
        n = m.churn(q, m.from(q).extend(p.z / r), 3.4, pixel / r);
    }
    let mut k = 0;
    while (k as f32) < steps {
        let p = eye + d * (from + one * (k as f32 + grain));
        let q = vec2(p.x, p.y);
        let x = m.from(q);
        let z = p.z / r;
        let out = (x.dot(x) + z * z).sqrt();
        let strikes = m.strikes(q, x);
        let rises = 0.13 + 0.19 * strikes;
        let near = (-(out - 1.0).max(0.0) * 3.0).exp() * (1.0 - step(0.52 * cloud, cloud, x.length()));
        let there = near * (-z.abs() / rises).exp() * (0.30 + 1.5 * strikes);
        if there > 0.01 {
            if !m.slow {
                n = m.churn(q, x.extend(z), 3.4, pixel / r);
            }
            let much = there * (1.25 * n - 0.1).exp().min(4.0);
            thick += much;
            // The moon's own shadow falls through it.
            let side = p - m.middle.extend(0.0);
            let along = side.dot(sun);
            let miss = (side - sun * along).length() / r;
            let day = if along < 0.0 {
                step(0.94, 1.06, miss)
            } else {
                1.0
            };
            lit += much * day;
        }
        k += 1;
    }
    vec2(thick, lit) * (one / r * m.on)
}

/// Whether the ring at the moon is still there: a moon that has cleared its way raises nothing.
pub(crate) fn share(c: Vec4) -> f32 {
    let some = 0.05;
    within((c.x + some) / (c.y + some))
}
