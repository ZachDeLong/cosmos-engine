//! Gas whose way is known from others, to test ours (research/notes/gas-true.md): how
//! each case begins, and what is measured. The runs are in `examples/trial.rs`.

use crate::card::Card;
use crate::double::law::softened_wendland;
use crate::gas::{Gas, Law, Now, Pieces, reach};
use crate::star::crystal;
use glam::{DVec3, Vec3, Vec4};
use std::f64::consts::{PI, TAU};

/// How wide a piece is over the distance to its neighbours.
pub const ETA: f32 = 1.2;

/// Numbers between 0 and 1 without a pattern, the same each time (splitmix64).
pub struct Dice(pub u64);

impl Dice {
    pub fn one(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn vec(&mut self) -> DVec3 {
        DVec3::new(self.one(), self.one(), self.one())
    }
}

/// Balls packed as tightly as they can be, that go on behind the walls of the box:
/// `along` of them in x over a length `long`, and so many rows (even) and layers (even)
/// that y is about `across`. Returns the sides of the box too.
pub fn packed(along: usize, long: f64, across: f64, layers: usize) -> (Vec<DVec3>, DVec3) {
    let a = long / along as f64;
    let rows = 2 * (across / (3f64.sqrt() * a)).round().max(1.0) as usize;
    let (down, up) = (across / rows as f64, (2f64 / 3.0).sqrt() * a);
    let mut all = vec![];
    for k in 0..layers {
        for j in 0..rows {
            for i in 0..along {
                let odd = (k % 2) as f64;
                all.push(DVec3::new(
                    (i as f64 + 0.25 + 0.5 * ((j + k) % 2) as f64) * a,
                    (j as f64 + 0.25 + odd / 3.0) * down,
                    (k as f64 + 0.5) * up,
                ));
            }
        }
    }
    (all, DVec3::new(long, across, layers as f64 * up))
}

/// About so many pieces in a cube of side 1 that goes on behind its walls, without the
/// order of a crystal and as even as pressure makes them.
pub fn glass(card: &Card, many: usize) -> Vec<DVec3> {
    let side = (many as f64).cbrt().round() as usize;
    let n = side.pow(3);
    let mut dice = Dice(7);
    let place: Vec<Vec4> = (0..n)
        .map(|i| {
            let x = DVec3::new(
                (i % side) as f64,
                (i / side % side) as f64,
                (i / side / side) as f64,
            );
            let x = (x + dice.vec()) / side as f64;
            x.as_vec3().extend(ETA / side as f32)
        })
        .collect();
    let pieces = Pieces {
        speed: vec![Vec3::ZERO.extend(1.0); n],
        place,
        mass: 1.0 / n as f32,
    };
    // A sound crosses the gap between two pieces in about 1/side.
    let gap = 1.0 / side as f32;
    let law = Law {
        side: Vec3::ONE,
        longest: gap,
        calm: 1.0 / gap,
        ..Default::default()
    };
    let gas = Gas::new(card, &pieces, law);
    gas.until(card, f64::from(80.0 * gap), 16);
    let now = gas.now(card);
    assert_eq!(now.full, 0);
    now.place.iter().map(|p| p.truncate().as_dvec3()).collect()
}

/// A ball of radius 1 around 0 cut from a glass, about so many pieces.
pub fn ball(card: &Card, many: usize) -> Vec<DVec3> {
    let cube = glass(card, 32_768);
    // So many cubes to a side of the box around the ball.
    let each = many as f64 / (4.0 / 3.0 * PI);
    let wide = (cube.len() as f64 / each).cbrt();
    let half = (1.0 / wide).ceil() as i64;
    let mut all = vec![];
    for k in -half..half {
        for j in -half..half {
            for i in -half..half {
                for x in &cube {
                    let y = (*x + DVec3::new(i as f64, j as f64, k as f64)) * wide;
                    if y.length_squared() < 1.0 {
                        all.push(y);
                    }
                }
            }
        }
    }
    all
}

/// Noh's shock: cold gas of density 1 falls together from all sides with the speed 1.
/// After t the shock is at t/3, with density 64 and pressure 64/3 within.
pub fn noh(card: &Card, many: usize) -> Pieces {
    let all = ball(card, many);
    let mass = 4.0 / 3.0 * PI / all.len() as f64;
    Pieces {
        place: all
            .iter()
            .map(|x| x.as_vec3().extend(reach(ETA, mass as f32, 1.0)))
            .collect(),
        speed: all
            .iter()
            .map(|x| (-x.normalize_or_zero()).as_vec3().extend(1e-6))
            .collect(),
        mass: mass as f32,
    }
}

/// Evrard's cloud: mass and radius 1, density 1/(2 pi r), heat 0.05 for each mass.
pub fn evrard(card: &Card, many: usize) -> Pieces {
    let all = ball(card, many);
    let mass = 1.0 / all.len() as f64;
    let mut place = vec![];
    let mut speed = vec![];
    for x in &all {
        // The mass within grows as r^2 in place of r^3.
        let r = x.length().max(1e-9);
        let y = *x * r.sqrt();
        let rho = 1.0 / (TAU * y.length());
        place.push(y.as_vec3().extend(reach(ETA, mass as f32, rho as f32)));
        let entropy = 0.05 * (2.0 / 3.0) / rho.powf(2.0 / 3.0);
        speed.push(Vec3::ZERO.extend(entropy as f32));
    }
    Pieces {
        place,
        speed,
        mass: mass as f32,
    }
}

/// Density, speed and pressure of a gas on both sides of a wall, and how it goes on when
/// the wall is gone (Toro 2009, chapter 4).
pub struct Tube {
    pub gamma: f64,
    pub left: [f64; 3],
    pub right: [f64; 3],
    /// Pressure and speed between the two waves.
    pub p: f64,
    pub v: f64,
}

impl Tube {
    pub fn new(gamma: f64, left: [f64; 3], right: [f64; 3]) -> Self {
        let g = gamma;
        let part = |p: f64, [rho, _, own]: [f64; 3]| {
            if p > own {
                let a = 2.0 / ((g + 1.0) * rho);
                let b = (g - 1.0) / (g + 1.0) * own;
                (p - own) * (a / (p + b)).sqrt()
            } else {
                let c = (g * own / rho).sqrt();
                2.0 * c / (g - 1.0) * ((p / own).powf((g - 1.0) / (2.0 * g)) - 1.0)
            }
        };
        let off = |p: f64| part(p, left) + part(p, right) + right[1] - left[1];
        let (mut low, mut high) = (0.0, 10.0 * left[2].max(right[2]));
        for _ in 0..200 {
            let p = 0.5 * (low + high);
            if off(p) < 0.0 {
                low = p;
            } else {
                high = p;
            }
        }
        let p = 0.5 * (low + high);
        let v = 0.5 * (left[1] + right[1]) + 0.5 * (part(p, right) - part(p, left));
        Self {
            gamma,
            left,
            right,
            p,
            v,
        }
    }

    /// How fast the shock goes to the right.
    pub fn shock(&self) -> f64 {
        let g = self.gamma;
        let [rho, v, p] = self.right;
        let up = (g + 1.0) / (2.0 * g) * self.p / p + (g - 1.0) / (2.0 * g);
        v + (g * p / rho).sqrt() * up.sqrt()
    }

    /// Density, speed and pressure at a place over the time.
    pub fn at(&self, s: f64) -> [f64; 3] {
        let g = self.gamma;
        // The right side is the left one in a mirror.
        let (side, sign, s, v) = if s < self.v {
            (self.left, 1.0, s, self.v)
        } else {
            (self.right, -1.0, -s, -self.v)
        };
        let [rho, own, p] = [side[0], side[1] * sign, side[2]];
        let c = (g * p / rho).sqrt();
        let ratio = self.p / p;
        if ratio > 1.0 {
            let up = (g + 1.0) / (2.0 * g) * ratio + (g - 1.0) / (2.0 * g);
            if s < own - c * up.sqrt() {
                return side;
            }
            let k = (g - 1.0) / (g + 1.0);
            return [rho * (ratio + k) / (k * ratio + 1.0), v * sign, self.p];
        }
        if s < own - c {
            return side;
        }
        let its = c * ratio.powf((g - 1.0) / (2.0 * g));
        if s > v - its {
            return [rho * ratio.powf(1.0 / g), v * sign, self.p];
        }
        let c2 = 2.0 / (g + 1.0) * (c + 0.5 * (g - 1.0) * (own - s));
        let v = 2.0 / (g + 1.0) * (c + 0.5 * (g - 1.0) * own + s);
        let few = (c2 / c).powf(2.0 / (g - 1.0));
        [rho * few, v * sign, p * few.powf(g)]
    }
}

/// A tube from -1 to 1 with the wall at 0, and `along` pieces in each unit of length on
/// the left. It goes on behind its ends, so only the middle half counts.
pub fn tube(exact: &Tube, along: usize, layers: usize) -> (Pieces, Vec3) {
    let across = layers as f64 / along as f64 * 3f64.sqrt() / 2.0;
    let ratio = (exact.left[0] / exact.right[0]).cbrt().round() as usize;
    let (left, side) = packed(along, 1.0, across, layers);
    let (right, _) = packed(along / ratio, 1.0, across, layers / ratio);
    let mass = exact.left[0] * side.y * side.z / left.len() as f64;
    let mut place = vec![];
    let mut speed = vec![];
    for (from, all, [rho, v, p]) in [(0.0, left, exact.left), (1.0, right, exact.right)] {
        // The lattice of the right side fits only if the ratio is that of the pieces.
        assert!((all.len() as f64 * mass / side.y / side.z / rho - 1.0).abs() < 0.01);
        for x in all {
            let x = x + DVec3::X * from;
            place.push(x.as_vec3().extend(reach(ETA, mass as f32, rho as f32)));
            speed.push(Vec4::new(
                v as f32,
                0.0,
                0.0,
                (p / rho.powf(exact.gamma)) as f32,
            ));
        }
    }
    let side = DVec3::new(2.0, side.y, side.z);
    let pieces = Pieces {
        place,
        speed,
        mass: mass as f32,
    };
    (pieces, side.as_vec3())
}

/// Gresho's vortex around (0.5, 0.5): how fast it turns at a radius, and the pressure
/// that holds it.
pub fn gresho(r: f64) -> (f64, f64) {
    if r < 0.2 {
        (5.0 * r, 5.0 + 12.5 * r * r)
    } else if r < 0.4 {
        (
            2.0 - 5.0 * r,
            9.0 + 12.5 * r * r - 20.0 * r + 4.0 * (5.0 * r).ln(),
        )
    } else {
        (0.0, 3.0 + 4.0 * 2f64.ln())
    }
}

pub fn vortex(along: usize, layers: usize) -> (Pieces, Vec3) {
    let (all, side) = packed(along, 1.0, 1.0, layers);
    let mass = side.z / all.len() as f64;
    let speed = all
        .iter()
        .map(|x| {
            let d = DVec3::new(x.x - 0.5, x.y - 0.5, 0.0);
            let r = d.length().max(1e-12);
            let (v, p) = gresho(r);
            (DVec3::new(-d.y, d.x, 0.0) * (v / r))
                .as_vec3()
                .extend(p as f32)
        })
        .collect();
    let h = reach(ETA, mass as f32, 1.0);
    let pieces = Pieces {
        place: all.iter().map(|x| x.as_vec3().extend(h)).collect(),
        speed,
        mass: mass as f32,
    };
    (pieces, side.as_vec3())
}

/// Two gases that slide along each other (McNally, Lyra and Passy 2012, equations 1 to 5):
/// density and speed along x at a height y. The pressure is 2.5.
pub fn sliding(y: f64) -> (f64, f64) {
    let ramp = |one: f64, two: f64| {
        let m = 0.5 * (one - two);
        let e = |d: f64| m * (d / 0.025).exp();
        if y < 0.25 {
            one - e(y - 0.25)
        } else if y < 0.5 {
            two + e(0.25 - y)
        } else if y < 0.75 {
            two + e(y - 0.75)
        } else {
            one - e(0.75 - y)
        }
    };
    (ramp(1.0, 2.0), ramp(0.5, -0.5))
}

/// How strong the wave that grows between the two gases is (their equations 10 to 13).
pub fn mode(now: &Now) -> f64 {
    let (mut s, mut c, mut d) = (0.0, 0.0, 0.0);
    for (p, v) in now.place.iter().zip(&now.speed) {
        let (x, y) = (f64::from(p.x), f64::from(p.y));
        let off = if y < 0.5 { y - 0.25 } else { 0.75 - y };
        let one = f64::from(p.w).powi(3) * (-2.0 * TAU * off.abs()).exp();
        s += f64::from(v.y) * one * (2.0 * TAU * x).sin();
        c += f64::from(v.y) * one * (2.0 * TAU * x).cos();
        d += one;
    }
    2.0 * ((s / d).powi(2) + (c / d).powi(2)).sqrt()
}

/// These two gases in balance, `along` pieces to a side where it is thin.
pub fn shear(card: &Card, along: usize, layers: usize) -> (Pieces, Vec3) {
    let gamma = 5.0 / 3.0;
    let (all, side) = packed(along, 1.0, 1.5, layers);
    // As much mass below each height as there should be: the lattice is pressed together
    // where the gas is dense.
    let steps = 100_000;
    let mut sum = vec![0.0];
    for k in 0..steps {
        let y = (f64::from(k) + 0.5) / f64::from(steps);
        sum.push(sum[k as usize] + sliding(y).0 / f64::from(steps));
    }
    let whole = sum[steps as usize];
    let height = |share: f64| {
        let at = share * whole;
        let k = sum.partition_point(|s| *s < at).clamp(1, steps as usize);
        (k as f64 - 1.0 + (at - sum[k - 1]) / (sum[k] - sum[k - 1])) / f64::from(steps)
    };
    let mass = whole * side.z / all.len() as f64;
    let mut place = vec![];
    let mut speed = vec![];
    for x in &all {
        let y = height(x.y / side.y);
        let rho = sliding(y).0;
        place.push(Vec3::new(x.x as f32, y as f32, x.z as f32).extend(reach(
            ETA,
            mass as f32,
            rho as f32,
        )));
        speed.push(Vec3::ZERO.extend((2.5 / rho.powf(gamma)) as f32));
    }
    let box_ = Vec3::new(1.0, 1.0, side.z as f32);
    // The lattice is drawn out where the gas is dense. Pressure makes it even again.
    let gap = 1.0 / along as f32;
    let law = Law {
        side: box_,
        longest: gap,
        calm: 0.5 / gap,
        ..Default::default()
    };
    let calm = Gas::new(
        card,
        &Pieces {
            place,
            speed,
            mass: mass as f32,
        },
        law,
    );
    calm.until(card, f64::from(60.0 * gap), 16);
    let now = calm.now(card);
    assert_eq!(now.full, 0);
    let speed = now
        .place
        .iter()
        .zip(&now.dense)
        .map(|(p, d)| {
            Vec4::new(
                sliding(f64::from(p.y)).1 as f32,
                (0.01 * (2.0 * TAU * f64::from(p.x)).sin()) as f32,
                0.0,
                (2.5 / f64::from(d.x).powf(gamma)) as f32,
            )
        })
        .collect();
    let pieces = Pieces {
        place: now.place,
        speed,
        mass: mass as f32,
    };
    (pieces, box_)
}

/// A cold ring around a mass 1 at the distance 1: how wide it is (one standard deviation)
/// and how fast sound goes in it. Its heat stays, whatever friction does (`Law::gamma` is
/// nearly 1), so its thickness stays too.
pub fn ring(card: &Card, many: usize, wide: f64, sound: f64) -> (Pieces, f32) {
    let gamma = 1.0001;
    // The ring unrolled is 50 times as long as it is thick, and twice as wide.
    let cube = glass(card, many / 100);
    let mut place = vec![];
    let mut speed = vec![];
    // The place at which a share of a normal distribution lies below.
    let normal = |share: f64| {
        let (mut low, mut high) = (-6.0, 6.0);
        for _ in 0..50 {
            let x = 0.5 * (low + high);
            if below(x) < share {
                low = x;
            } else {
                high = x;
            }
        }
        0.5 * (low + high)
    };
    let mass = 1.0 / (cube.len() * 100) as f64;
    for a in 0..50 {
        for b in 0..2 {
            for x in &cube {
                let turn = (f64::from(a) + x.x) / 50.0 * TAU;
                let (out, up) = (normal((f64::from(b) + x.y) / 2.0), normal(x.z));
                let r = 1.0 + wide * out;
                let thick = sound * r * r.sqrt();
                let z = thick * up;
                // Pull and pressure hold each other: the pressure falls outwards.
                let slope = -out / wide - 1.5 / r;
                let v2 = 1.0 / r + sound * sound * (r * slope - 1.5);
                let v = v2.max(0.0).sqrt();
                let (s, c) = turn.sin_cos();
                let rho = (-0.5 * (out * out + up * up)).exp() / (TAU * wide * thick * TAU * r);
                place.push(DVec3::new(r * c, r * s, z).as_vec3().extend(reach(
                    ETA,
                    mass as f32,
                    rho as f32,
                )));
                speed.push(
                    DVec3::new(-s * v, c * v, 0.0)
                        .as_vec3()
                        .extend((sound * sound) as f32),
                );
            }
        }
    }
    let pieces = Pieces {
        place,
        speed,
        mass: mass as f32,
    };
    (pieces, gamma)
}

/// The share of a normal distribution below x (Abramowitz and Stegun 26.2.17, to 1e-7).
fn below(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.231_641_9 * x.abs());
    let sum = t
        * (0.319_381_530
            + t * (-0.356_563_782
                + t * (1.781_477_937 + t * (-1.821_255_978 + t * 1.330_274_429))));
    let tail = (-0.5 * x * x).exp() / TAU.sqrt() * sum;
    if x < 0.0 { tail } else { 1.0 - tail }
}

/// A box of cold gas in which a ball of some pieces is hot (Sedov), as `tests/known.rs`.
pub fn blast(many: usize) -> Pieces {
    let one = 0.9048 / many as f64;
    let all: Vec<DVec3> = crystal(DVec3::splat(0.6), 1.0 / one)
        .into_iter()
        .filter(|x| x.length() < 0.6)
        .collect();
    let h = f64::from(reach(ETA, one as f32, 1.0));
    let hot = |x: &DVec3| x.length() < 2.0 * h;
    let n = all.iter().filter(|x| hot(x)).count() as f64;
    Pieces {
        place: all.iter().map(|x| x.as_vec3().extend(h as f32)).collect(),
        speed: all
            .iter()
            .map(|x| {
                let own = if hot(x) { 1.0 / (n * one) } else { 1e-6 };
                Vec3::ZERO.extend((own * 2.0 / 3.0) as f32)
            })
            .collect(),
        mass: one as f32,
    }
}

/// The potential that goes with `law::softened`, times h (Price and Monaghan 2007,
/// appendix A).
pub fn deep(q: f64) -> f64 {
    if q < 1.0 {
        2.0 / 3.0 * q * q - 0.3 * q.powi(4) + 0.1 * q.powi(5) - 1.4
    } else if q < 2.0 {
        4.0 / 3.0 * q * q - q.powi(3) + 0.3 * q.powi(4) - q.powi(5) / 30.0 - 1.6 + 1.0 / (15.0 * q)
    } else {
        -1.0 / q
    }
}

/// The same for `law::softened_wendland`.
pub fn deep_wendland(q: f64) -> f64 {
    if q < 2.0 {
        // What lies farther out than q: 2/7 minus this, times 21/4.
        let f = q * q * (0.5 + q * q * (-0.625 + q * (0.5 + q * (-15.0 / 96.0 + q / 56.0))));
        -q * q * softened_wendland(q) - 5.25 * (2.0 / 7.0 - f)
    } else {
        -1.0 / q
    }
}

/// What stays the same: energy (motion, heat, weight), impulse and angular momentum.
#[derive(Clone, Copy, Debug, Default)]
pub struct Kept {
    pub motion: f64,
    pub heat: f64,
    pub weight: f64,
    pub impulse: DVec3,
    pub turn: DVec3,
}

impl Kept {
    pub fn energy(&self) -> f64 {
        self.motion + self.heat + self.weight
    }

    /// With `Law::pull` every pair is counted, on four threads.
    pub fn of(now: &Now, mass: f64, law: &Law) -> Self {
        let gamma = f64::from(law.gamma);
        let mut own = Self::default();
        let mut all = vec![];
        for i in now.alive() {
            let (x, v) = (
                now.place[i].truncate().as_dvec3(),
                now.speed[i].truncate().as_dvec3(),
            );
            own.motion += 0.5 * mass * v.length_squared();
            own.heat += mass * f64::from(now.dense[i].z) / (gamma - 1.0);
            own.impulse += v * mass;
            own.turn += x.cross(v) * mass;
            all.push(now.place[i]);
        }
        if law.pull > 0.0 {
            own.weight = weight(&all, law.wide) * mass * mass;
        }
        own
    }
}

/// The sum over all pairs of the potential between two pieces of mass 1.
fn weight(all: &[Vec4], wide: bool) -> f64 {
    let deep = if wide { deep_wendland } else { deep };
    let some = |k: usize| {
        let mut sum = 0.0;
        for i in (k..all.len()).step_by(4) {
            let p = all[i];
            let mut own = 0.0f32;
            for q in &all[i + 1..] {
                let d = (p - *q).truncate();
                let r2 = d.length_squared();
                let far = 4.0 * (p.w * p.w).max(q.w * q.w);
                own += if r2 >= far {
                    -1.0 / r2.sqrt()
                } else {
                    let r = f64::from(r2.sqrt());
                    let one = |h: f32| deep(r / f64::from(h)) / f64::from(h);
                    (0.5 * (one(p.w) + one(q.w))) as f32
                };
            }
            // Itself, as Price and Monaghan count it: half of it.
            sum += f64::from(own) + 0.5 * deep(0.0) / f64::from(p.w);
        }
        sum
    };
    std::thread::scope(|s| {
        let all: Vec<_> = (0..4).map(|k| s.spawn(move || some(k))).collect();
        all.into_iter().map(|t| t.join().expect("a sum")).sum()
    })
}
