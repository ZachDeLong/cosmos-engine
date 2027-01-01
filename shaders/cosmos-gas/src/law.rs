//! The laws of the gas: how a piece is spread out, how two pieces push on each
//! other, and how a black hole pulls. The shaders and the host both include this
//! file, the host in f32 and in f64.
//!
//! Sources: Price 2012 (J. Comput. Phys. 231, 759, arXiv:1012.1885) and Price et
//! al. 2018 (PASA 35, e031, arXiv:1702.03930) for the gas; Price and Monaghan 2007
//! (MNRAS 374, 1347) for the softened pull; Dehnen and Aly 2012 (MNRAS 425, 1068,
//! arXiv:1204.2471) for the smoother way to spread a piece; Tejeda and Rosswog 2013 (MNRAS 433,
//! 1930, arXiv:1303.4068), equations 2.14 to 2.16, for the hole.

#[allow(unused_imports)]
use super::{Float, R, V};

const PI: R = 3.141_592_653_589_793;

/// The cubic spline over h^3, and how fast it falls with the distance over h^4, for
/// `q` = r/h. It ends at q = 2.
pub fn spline(q: R) -> (R, R) {
    if q < 1.0 {
        (
            (1.0 - 1.5 * q * q + 0.75 * q * q * q) / PI,
            (-3.0 * q + 2.25 * q * q) / PI,
        )
    } else if q < 2.0 {
        let t = 2.0 - q;
        (0.25 * t * t * t / PI, -0.75 * t * t / PI)
    } else {
        (0.0, 0.0)
    }
}

/// The pull of a unit of mass spread out like that, over the distance, times h^3.
pub fn softened(q: R) -> R {
    if q < 1.0 {
        4.0 / 3.0 - 1.2 * q * q + 0.5 * q * q * q
    } else if q < 2.0 {
        8.0 / 3.0 - 3.0 * q + 1.2 * q * q - q * q * q / 6.0 - 1.0 / (15.0 * q * q * q)
    } else {
        1.0 / (q * q * q)
    }
}

/// Wendland's function of the second kind in place of the cubic spline, as [`spline`]. It
/// is meant for about 100 neighbours, with which the spline would let pieces fall
/// together in pairs, and makes far less noise where gas slides past gas.
pub fn wendland(q: R) -> (R, R) {
    if q < 2.0 {
        let t = 1.0 - 0.5 * q;
        let t3 = t * t * t;
        let own = 21.0 / (16.0 * PI);
        (own * t3 * t * (2.0 * q + 1.0), -5.0 * own * q * t3)
    } else {
        (0.0, 0.0)
    }
}

/// What a piece spread out like that does not count of itself, if it reaches `eta` times
/// the distance to its neighbours (Dehnen and Aly's equations 18 and 19).
#[allow(dead_code)]
pub fn not_counted(eta: R) -> R {
    let many = 4.0 / 3.0 * PI * 8.0 * eta * eta * eta;
    0.0294 * (0.01 * many).powf(-0.977) * 21.0 / (16.0 * PI)
}

/// The pull that goes with [`wendland`], as [`softened`].
pub fn softened_wendland(q: R) -> R {
    if q < 2.0 {
        let q2 = q * q;
        5.25 * (1.0 / 3.0 - 0.5 * q2 + q2 * q * (5.0 / 12.0 - 15.0 / 112.0 * q + q2 / 64.0))
    } else {
        1.0 / (q * q * q)
    }
}

/// By how much a world of the mass 1 at `p` pulls differently at `x` than at 0. It is an even
/// ball of the radius `size`: what is inside of it feels less.
#[inline]
pub fn tide(x: V, p: V, size: R) -> V {
    let d = p - x;
    let r = d.length().max(size);
    let far = p.length();
    d / (r * r * r) - p / (far * far * far)
}

/// The hole's pull on something at `x` with the speed `v`, in units of its mass: the
/// potential of Tejeda and Rosswog. An orbit turns exactly as in Schwarzschild's
/// space, and takes as long as there if its energy is that of a fall from far away.
/// `g` is the length GM/c^2: 1 in these units, and 0 for Newton's pull.
pub fn pull(x: V, v: V, g: R) -> V {
    let r2 = x.dot(x);
    let r = r2.sqrt();
    let f = 1.0 - 2.0 * g / r;
    let turn = x.cross(v);
    let own = f * f / r2 + 3.0 * g * turn.dot(turn) / (r2 * r2);
    let drag = 2.0 * g * x.dot(v) / (r2 * (r - 2.0 * g));
    v * drag - x * (own / r)
}

/// By how much a force `a` over the mass changes the speed at `x`. In this potential
/// the impulse of a body is not its speed: outwards it is f^2 times as much, and across
/// f times, with f = r/(r - 2g). Only so the force's work is what `kept` changes by, and
/// heat from shocks near the hole costs as much motion as it brings.
pub fn given(x: V, a: V, g: R) -> V {
    let r2 = x.dot(x);
    let f = 1.0 - 2.0 * g / r2.sqrt();
    let out = x * (x.dot(a) / r2);
    (out * f + (a - out)) * f
}

/// The pull of a star of mass 1 of which only the outer layers are gas. Outside of the
/// `core` it pulls as all of it would from its middle. Within, the pull falls to 0 over
/// the length `soft` and then pushes outwards, so that the gas rests on the core.
pub fn by_star(x: V, core: R, soft: R) -> V {
    let r2 = x.dot(x);
    let r = r2.sqrt();
    let own = if r >= core {
        1.0 / r2
    } else {
        (r - core + soft) / (soft * core * core)
    };
    x * (-own / r)
}

/// A step of a fall towards a star: half a kick, a drift, half a kick.
pub fn fall_to_star(x: V, v: V, h: R, core: R, soft: R) -> (V, V) {
    let v = v + by_star(x, core, soft) * (0.5 * h);
    let x = x + v * h;
    (x, v + by_star(x, core, soft) * (0.5 * h))
}

/// The energy of a fall towards a star over the mass.
#[allow(dead_code)]
pub fn kept_by_star(x: V, v: V, core: R, soft: R) -> R {
    let r = x.dot(x).sqrt();
    let deep = if r >= core {
        -1.0 / r
    } else {
        let d = r - core + soft;
        -1.0 / core + (d * d - soft * soft) / (2.0 * soft * core * core)
    };
    0.5 * v.dot(v) + deep
}

/// One step of a fall (Runge and Kutta, fourth order).
pub fn fall(x: V, v: V, h: R, g: R) -> (V, V) {
    let a1 = pull(x, v, g);
    let (x2, v2) = (x + v * (0.5 * h), v + a1 * (0.5 * h));
    let a2 = pull(x2, v2, g);
    let (x3, v3) = (x + v2 * (0.5 * h), v + a2 * (0.5 * h));
    let a3 = pull(x3, v3, g);
    let (x4, v4) = (x + v3 * h, v + a3 * h);
    let a4 = pull(x4, v4, g);
    let s = h / 6.0;
    (
        x + (v + (v2 + v3) * 2.0 + v4) * s,
        v + (a1 + (a2 + a3) * 2.0 + a4) * s,
    )
}

/// The energy and the angular momentum of a fall over the mass (equations 2.8 and
/// 2.12). Both stay the same.
#[allow(dead_code)]
pub fn kept(x: V, v: V, g: R) -> (R, V) {
    let r = x.dot(x).sqrt();
    let out = x.dot(v) / r;
    let turn = x.cross(v);
    let f = r / (r - 2.0 * g);
    let round = turn.dot(turn) / (r * r);
    (0.5 * (f * f * out * out + f * round) - 1.0 / r, turn * f)
}
