//! Ground for small worlds that nobody has a map of (ADR-070). It is made here, in about a
//! second on a thread beside the picture, when somebody flies there, and is the same each
//! time.
//!
//! **Measured** are the three axes, for eight of them the shape as large telescopes saw it
//! (`harmonics.rs`), how bright they are and of what colour, and how many large craters were
//! counted. **Made up** is where the craters are, everything smaller, and what is brighter or
//! darker. The card says so (`moon_words.rs`). It stays quiet: old ground full of craters, or
//! frost with hardly any.

use super::super::harmonics::{self, Shape};
use super::super::noise::grown;
use super::super::planet_map::{FINER, Kind, screen, way};
use cosmos_reference::small::{self, Form, Ground, Lobe, Seen, Small};
use std::f64::consts::{FRAC_PI_2, TAU};

/// Texels along a face. The shader goes on from there with smaller craters.
pub const FACE: u32 = 512;
/// How steep the ground is at most in its picture, over the body's three axes: where two
/// lobes meet it is steeper than any mountain. Its slopes are numbers of 16 bits.
const STEEPEST: f32 = 16.0;

/// How far the ground is over or under its axes at most, in radii: large ones are pulled
/// round, and what a picture holds is finer where that is less.
pub fn highest(s: &Small) -> f32 {
    match (s.ground, s.radius_km()) {
        // Down to the neck between two lobes.
        _ if matches!(s.form, Form::Lobes { .. }) => 0.80,
        // Tops are even. The less room for hills, the shorter the way that is searched.
        _ if matches!(s.form, Form::Top { .. }) => 0.20,
        (Ground::Frost, _) => 0.03,
        // Juno's shape has more of it than the others that were measured.
        (_, r) if r > 200.0 => 0.14,
        _ => 0.36,
    }
}

/// The same upwards only: no line of sight has to be followed above that.
pub fn tallest(s: &Small) -> f32 {
    match s.form {
        Form::Lobes { .. } => 0.33,
        Form::Top { .. } => 0.12,
        _ => highest(s),
    }
}

/// The layers of each of them.
pub fn layers(s: &Small) -> [(Kind, u32, f32); 3] {
    [
        (Kind::Colour, FACE, 1.0),
        (Kind::Slopes, FACE, STEEPEST),
        (Kind::Heights, FACE, highest(s)),
    ]
}

static SHAPES: &[u8] = include_bytes!("../../assets/small-shapes.bin");

type V3 = [f64; 3];

fn unit(v: V3) -> V3 {
    let l = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    v.map(|x| x / l)
}

/// Numbers from 0 to 1 that are the same each time.
struct Dice(u64);

impl Dice {
    fn of(name: &str) -> Self {
        let mix = |h: u64, b: u8| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        Self(name.bytes().fold(0xcbf2_9ce4_8422_2325, mix))
    }

    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Bumps and hollows as wide as the body itself, made up, where only the three axes are
/// known: small bodies are no eggs. Large ones are pulled round.
fn lumps(s: &Small, dice: &mut Dice) -> Option<Shape> {
    // Spinning tops are even all around, and what is known of a body's lobes stays.
    let even = match s.form {
        Form::Egg => 1.0,
        Form::Top { .. } => 0.25,
        Form::Lobes { measured, .. } => {
            if measured {
                0.35
            } else {
                0.6
            }
        }
    };
    let much = 0.075 * even * (1.0 - (s.radius_km() / 250.0).min(1.0));
    if s.ground == Ground::Frost && s.form == Form::Egg || much <= 0.0 {
        return None;
    }
    const DEGREE: usize = 7;
    let mut parts = vec![0.0f32; harmonics::count(DEGREE)];
    for l in 3..=DEGREE {
        for part in &mut parts[l * l..(l + 1) * (l + 1)] {
            let even = (0..4).map(|_| dice.next() - 0.5).sum::<f64>() * 1.7;
            *part = (much * even * (3.0 / l as f64).powi(2) / (2.0 * l as f64 + 1.0).sqrt()) as f32;
        }
    }
    let name = s.name.into();
    Some(Shape { name, parts })
}

struct Crater {
    at: V3,
    /// In radii of the body.
    radius: f64,
    /// How far its slopes have crept, in its radii: 0 for a new one, and at [`GONE`] hardly
    /// anything of it is left.
    worn: f64,
    /// How deep it was against a small one.
    deep: f64,
    /// Which craters it wiped out: those of its own size and smaller.
    band: usize,
    /// Two ways along the ground, and how far its rim is from round: strengths of two to
    /// five waves around it.
    ways: [V3; 2],
    rim: [[f64; 2]; 4],
}

/// How many craters can be seen on it: so many wider than `wide` kilometres, the largest of
/// them, and how much of the ground those of each size (from one to twice that) cover once
/// new ones wipe out as many as they make.
struct Craters {
    many: f64,
    wide: f64,
    largest: f64,
    full: f64,
    /// Rolling ground between them, as the height of its hills in radii.
    hills: f64,
    /// How new the newest may be, from 0 for fresh to 1.
    old: f64,
    /// How much lower hills of half the width are.
    keeps: f64,
}

fn craters_of(s: &Small) -> Craters {
    let across = 2.0 * s.radius_km();
    let rock = Craters {
        many: 36.0,
        wide: 0.058 * across,
        largest: 0.24 * across,
        full: 0.26,
        hills: 0.030,
        old: 0.0,
        keeps: 0.555,
    };
    match (s.name, s.ground) {
        // 36 wider than 30 km were counted (Marsset and others 2020).
        ("Pallas", _) => Craters {
            wide: 30.0,
            largest: 115.0,
            ..rock
        },
        // Two and no more: 180 and 97 km (Vernazza and others 2020). They are put below.
        ("Hygiea", _) => Craters {
            many: 9.0,
            wide: 30.0,
            largest: 55.0,
            full: 0.15,
            hills: 0.0125,
            old: 0.05,
            ..rock
        },
        // Little higher or lower than half a kilometre, and few craters (Spencer and others 2020).
        ("Arrokoth", _) => Craters {
            many: 5.0,
            wide: 0.045 * across,
            largest: 0.075 * across,
            full: 0.02,
            hills: 0.009,
            old: 0.25,
            keeps: 0.46,
        },
        // As steep as the half that Rosetta saw, at 2 and 4 km (OSIRIS' shape, Jorda and
        // others 2012, at NAIF): wide hills, and fine ones no steeper than elsewhere.
        ("Lutetia", _) => Craters {
            many: 40.0,
            wide: 8.0,
            largest: 45.0,
            full: 0.09,
            hills: 0.20,
            keeps: 0.26,
            ..rock
        },
        // As rough as Hayabusa's shape from 2 to 8 m (Gaskell and others 2008, at NAIF).
        ("Itokawa", _) => Craters {
            many: 14.0,
            wide: 0.10 * across,
            largest: 0.22 * across,
            full: 0.05,
            hills: 0.027,
            old: 0.35,
            keeps: 0.60,
        },
        (_, Ground::Frost) => Craters {
            many: 6.0,
            wide: 0.03 * across,
            largest: 0.06 * across,
            full: 0.012,
            hills: 0.0016,
            old: 0.0,
            keeps: 0.46,
        },
        // Few last on loose gravel (Bennu, Ryugu, Itokawa): the ground shakes, and they fill.
        (_, Ground::Rubble) => Craters {
            many: 14.0,
            wide: 0.10 * across,
            largest: 0.22 * across,
            full: 0.05,
            hills: 0.030,
            old: 0.35,
            ..rock
        },
        (_, Ground::Rock) => Craters {
            many: if s.radius_km() < 70.0 {
                60.0
            } else {
                rock.many
            },
            // The smaller, the rougher: nothing pulls it smooth. Those that were seen from near
            // are soft with dust, and their craters are what one sees.
            hills: match s.seen {
                Seen::Flown => 0.4 * rock.hills,
                _ => rock.hills * (120.0 / s.radius_km()).powf(0.2).clamp(1.0, 1.5),
            },
            ..rock
        },
    }
}

/// A place on a body that people know it by.
struct Place {
    /// Degrees north and east, as the IAU counts them.
    at: [f64; 2],
    /// Kilometres across.
    wide: f64,
    what: What,
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    /// How far it is worn, as [`Crater::worn`].
    Crater(f64),
    /// Smooth ground: gravel that ran together, without boulders and a little lower.
    Sea,
    Boulder,
    /// One block and no heap: how much narrower than long it is, how high it stands against its
    /// length, and which way it lies, in degrees from east to north.
    Block([f64; 3]),
}

/// What is known by name and place. Places and sizes: the IAU's list as Wikipedia has it, read
/// on 25 December 2026, if nothing else is said. How deep each is, is made up.
fn places(name: &str) -> &'static [Place] {
    const fn crater(north: f64, east: f64, wide: f64, worn: f64) -> Place {
        Place {
            at: [north, east],
            wide,
            what: What::Crater(worn),
        }
    }
    const fn sea(north: f64, east: f64, wide: f64) -> Place {
        Place {
            at: [north, east],
            wide,
            what: What::Sea,
        }
    }
    const fn boulder(north: f64, east: f64, wide: f64) -> Place {
        Place {
            at: [north, east],
            wide,
            what: What::Boulder,
        }
    }
    const fn block(north: f64, east: f64, wide: f64, is: [f64; 3]) -> Place {
        Place {
            at: [north, east],
            wide,
            what: What::Block(is),
        }
    }
    match name {
        "Mathilde" => {
            const {
                &[
                    crater(33.5, -98.4, 33.4, 0.16),
                    crater(-66.2, 173.1, 29.3, 0.20),
                    crater(73.0, 96.2, 28.7, 0.20),
                    crater(-45.9, -88.9, 28.5, 0.22),
                    crater(-12.3, 103.5, 19.9, 0.18),
                    crater(14.6, 168.4, 16.4, 0.20),
                    crater(-39.5, -30.9, 12.3, 0.20),
                    crater(23.7, -164.5, 7.9, 0.2),
                    crater(-28.1, -142.7, 7.6, 0.2),
                ]
            }
        }
        // Himeros is the saddle, Psyche the bowl on the other side.
        "Eros" => {
            const {
                &[
                    crater(21.2, 77.7, 10.0, 0.26),
                    crater(31.6, -94.6, 4.8, 0.10),
                    crater(-14.2, -12.5, 3.6, 0.2),
                    crater(18.2, -7.1, 2.9, 0.2),
                    crater(13.5, -170.0, 2.2, 0.2),
                    crater(14.6, 151.6, 2.2, 0.2),
                    crater(3.8, -28.8, 2.1, 0.2),
                    crater(74.2, 66.5, 2.1, 0.2),
                    crater(56.4, -3.3, 2.1, 0.2),
                    crater(-3.0, -23.5, 1.9, 0.2),
                    crater(-35.2, 162.3, 1.8, 0.2),
                    crater(8.1, 129.8, 1.8, 0.2),
                ]
            }
        }
        "Ida" => {
            const {
                &[
                    crater(0.8, -161.2, 11.8, 0.30),
                    crater(-6.3, 157.3, 10.6, 0.32),
                    crater(-18.3, 179.7, 10.2, 0.34),
                    crater(30.5, 142.8, 9.6, 0.28),
                    crater(2.0, -113.8, 8.5, 0.26),
                    crater(-42.9, 0.1, 6.0, 0.22),
                    crater(-13.4, 24.8, 5.2, 0.20),
                    crater(-4.1, -54.1, 4.7, 0.20),
                ]
            }
        }
        "Gaspra" => {
            const {
                &[
                    crater(50.0, 90.0, 2.8, 0.30),
                    crater(59.0, 104.0, 2.1, 0.30),
                    crater(51.5, -152.0, 1.6, 0.18),
                    crater(57.6, 98.7, 1.4, 0.18),
                    crater(30.0, -2.0, 1.2, 0.18),
                ]
            }
        }
        // MUSES-C, where Hayabusa came down, as far as the measured shape is smooth, and
        // Sagamihara. Then the four blocks that stand highest in that shape (Gaskell and others
        // 2008), as large and turned as there. The third is 41 x 22 m half way up and 15.5 m
        // high: Yoshinodai, 50 x 22 m and 17 m high (Abe and others 2006). No print told us its
        // place.
        "Itokawa" => {
            const {
                &[
                    sea(-70.0, 60.0, 0.26),
                    sea(-25.0, 50.0, 0.16),
                    sea(80.0, 15.0, 0.21),
                    block(-5.4, -23.2, 0.036, [0.76, 0.36, 15.0]),
                    block(6.8, -28.3, 0.027, [0.62, 0.64, 130.0]),
                    block(-1.1, -150.4, 0.050, [0.56, 0.31, 81.0]),
                    block(-3.2, 159.4, 0.055, [0.82, 0.15, 50.0]),
                ]
            }
        }
        // Of the largest boulder two sizes are told, 58 and 96 m.
        "Bennu" => const { &[boulder(-23.5, 25.4, 0.08), crater(-8.8, -90.9, 0.181, 0.45)] },
        // A crater of some 290 m on the ridge and a boulder of 160 m near the south pole. Which
        // longitudes they have was not found: ours.
        "Ryugu" => const { &[crater(0.0, 90.0, 0.29, 0.38), boulder(-72.0, 0.0, 0.16)] },
        // Two of 160 and 85 m (Barnouin and others 2024). Their places are ours.
        "Didymos" => const { &[boulder(-28.0, 40.0, 0.16), boulder(24.0, 5.0, 0.085)] },
        // The basin at its big end, 805 m wide (Huang and others 2013).
        "Toutatis" => const { &[crater(4.0, 180.0, 0.805, 0.18)] },
        // The one large crater, on the smaller lobe. Porter and others give it 6.7 km; where it
        // is on the lobe we took from the pictures, roughly.
        "Arrokoth" => const { &[crater(-38.0, 8.0, 6.7, 0.08)] },
        // By the size of the crater and of the group near its north pole. Longitudes are ours.
        "Lutetia" => {
            const {
                &[
                    crater(12.0, 20.0, 45.0, 0.45),
                    crater(84.0, 60.0, 21.0, 0.22),
                ]
            }
        }
        _ => &[],
    }
}

/// Unit vector to so many degrees north and east.
fn toward([north, east]: [f64; 2]) -> V3 {
    let ((sn, cn), (se, ce)) = (north.to_radians().sin_cos(), east.to_radians().sin_cos());
    [cn * ce, cn * se, sn]
}

/// How far slopes creep before a crater is hardly to be seen, in its radii.
const GONE: f64 = 0.85;
/// A crater's ground ends here, in its radii.
const REACH: f64 = 2.4;
/// Sizes of craters, each twice the one before, that are kept apart while they are laid.
const BANDS: usize = 8;

/// What becomes of a crater: heights in its radii against the distance from its middle, for
/// each step of wear. Loose ground on a slope creeps downhill in proportion to how steep it
/// is, so its height spreads as heat does (Fassett and Thomson 2014, for the Moon). `flat`:
/// for a wide one, whose floor has risen.
struct Wear([Vec<[f64; Self::OUT]>; 2]);

impl Wear {
    const OUT: usize = 74;
    const STEP: f64 = 1.0 / 28.0;
    const AGES: usize = 18;

    fn new() -> Self {
        Self([false, true].map(|flat| {
            let mut h: Vec<f64> = (0..2 * Self::OUT)
                .map(|k| fresh(k as f64 * Self::STEP, flat))
                .collect();
            let mut out = vec![];
            let mut time = 0.0;
            let hop = 0.2 * Self::STEP * Self::STEP;
            for age in 0..Self::AGES {
                let until = (GONE * age as f64 / (Self::AGES - 1) as f64).powi(2) * 0.5;
                while time < until {
                    let was = h.clone();
                    for k in 0..was.len() - 1 {
                        let q = k as f64;
                        let bend = match k {
                            0 => 4.0 * (was[1] - was[0]),
                            _ => {
                                was[k + 1] - 2.0 * was[k]
                                    + was[k - 1]
                                    + (was[k + 1] - was[k - 1]) / (2.0 * q)
                            }
                        };
                        h[k] += 0.2 * bend;
                    }
                    time += hop;
                }
                // Level at its end.
                let mut one = [0.0; Self::OUT];
                for (k, one) in one.iter_mut().enumerate() {
                    let q = k as f64 * Self::STEP;
                    let end = ((REACH - q) / 0.8).clamp(0.0, 1.0);
                    *one = h[k] * end * end * (3.0 - 2.0 * end);
                }
                out.push(one);
            }
            out
        }))
    }

    fn at(&self, q: f64, worn: f64, deep: f64) -> f64 {
        let a = (worn / GONE).clamp(0.0, 0.9999) * (Self::AGES - 1) as f64;
        let k = q / Self::STEP;
        let (i, j) = (a as usize, (k as usize).min(Self::OUT - 2));
        let (a, k) = (a - i as f64, (k - j as f64).min(1.0));
        let of = |t: &Vec<[f64; Self::OUT]>| {
            let line = |i: usize| t[i][j] + (t[i][j + 1] - t[i][j]) * k;
            line(i) + (line(i + 1) - line(i)) * a
        };
        let flat = 1.0 - deep;
        of(&self.0[0]) * deep * (1.0 - flat) + of(&self.0[1]) * flat
    }
}

/// A new crater: 0.17 of its width deep, as those of Vesta and Ceres are, with a rim.
fn fresh(q: f64, flat: bool) -> f64 {
    let (deep, rim) = if flat { (0.13, 0.045) } else { (0.29, 0.065) };
    if q < 1.0 {
        let q2 = if flat {
            ((q * q - 0.30) / 0.70).max(0.0)
        } else {
            q * q
        };
        (deep + rim) * q2 * (0.7 + 0.3 * q2) - deep
    } else {
        rim * q.powf(-3.2)
    }
}

/// The smallest boulders lie this thick on a heap of rubble: so much of the ground for each
/// size, from one to twice that. Larger ones are rarer, as was counted on Bennu and Ryugu.
const BOULDERS: f64 = 0.10;

/// Itokawa's were counted: 373 wider than 5 m (the mean of length and width) on all of it, and
/// those wider than d fall with d to the power 3.1 (Michikami and others 2008). They lie on the
/// four fifths that are not smooth, and are 0.62 as wide as long (Michikami and Hagermann 2021).
const COUNTED: (f64, f64, f64) = (373.0 / 0.8, 0.005, 3.1);

/// A block half sunk in: the lowest of some planes, each with its way along the ground, how
/// steeply it falls that way, and how high it is in the middle, in the block's radii.
struct Boulder {
    at: V3,
    radius: f64,
    ways: [V3; 2],
    planes: [[f64; 4]; 9],
    /// How high the ground around it lies, if it is a body of its own and does not lift the ground
    /// that is under it, with all that lies there.
    base: Option<f64>,
}

/// What a boulder is like: how wide against its length and how high against half its length, each
/// from one number to another.
struct Like {
    wide: [f64; 2],
    high: [f64; 2],
    /// Its sides are so steep that it has a top, of three faces, and it stands on ground of this
    /// height. Else the sides of a narrow one meet in a ridge.
    base: Option<f64>,
    /// Which way it lies, if that is known.
    turn: Option<f64>,
}

impl Boulder {
    fn new(at: V3, ways: [V3; 2], radius: f64, dice: &mut Dice) -> Self {
        let is = Like {
            wide: [0.62, 1.0],
            high: [0.32, 0.66],
            base: None,
            turn: None,
        };
        Self::like(at, ways, radius, is, dice)
    }

    fn like(at: V3, ways: [V3; 2], radius: f64, is: Like, dice: &mut Dice) -> Self {
        let Like { wide, high, .. } = is;
        let slab = is.base.is_some();
        let long = wide[1] - (wide[1] - wide[0]) * dice.next();
        let any = TAU * dice.next();
        let (ls, lc) = is.turn.map_or(any, f64::to_radians).sin_cos();
        let tall = high[0] + (high[1] - high[0]) * dice.next();
        let from = dice.next();
        let mut planes = [[0.0, 0.0, 0.0, 1.0]; 9];
        // Six sides, and two that make its top, or three.
        let many = if slab { 9 } else { 8 };
        for (k, plane) in planes.iter_mut().enumerate().take(many) {
            let side = k < 6;
            let turn = match side {
                true => (k as f64 + from + 0.75 * dice.next()) / 6.0,
                // Those of a slab fall three ways.
                false if slab => (k as f64 + from + 0.6 * dice.next()) / 3.0,
                false => dice.next(),
            };
            let (s, c) = (TAU * turn).sin_cos();
            let steep = match side {
                true => 0.9 + 1.3 * dice.next(),
                false => 0.10 + 0.34 * dice.next(),
            };
            // It is narrower across than along.
            let along = c * lc + s * ls;
            let out = match is.turn {
                Some(_) => 0.76 + 0.10 * dice.next(),
                None => 0.66 + 0.30 * dice.next(),
            };
            let out = out * (along * along + (1.0 - along * along) * long * long).sqrt();
            let steep = match side && slab {
                true => steep.max(tall / (0.5 * out)),
                false => steep,
            };
            // Edges between the faces of a top run beside its middle.
            let high = match side {
                true => steep * out,
                false if slab => tall * (1.0 + 0.16 * (k - 6) as f64),
                false => tall,
            };
            *plane = [c, s, steep, high];
        }
        Self {
            at,
            radius,
            ways,
            planes,
            base: is.base,
        }
    }

    /// How high it stands over the ground at `off` from its middle, in radii of the body.
    fn over(&self, off: V3) -> f64 {
        let on = |w: V3| (0..3).map(|i| w[i] * off[i]).sum::<f64>() / self.radius;
        let (x, y) = (on(self.ways[0]), on(self.ways[1]));
        let least =
            |least: f64, [c, s, steep, high]: &[f64; 4]| least.min(high - steep * (c * x + s * y));
        let most = self.planes.iter().fold(1.0, least) * self.radius;
        if self.base.is_none() {
            return most.max(0.0);
        }
        // Its faces are flat, and the ground bends away under it.
        let [a, b] = self.ways;
        let up = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        most - (0..3).map(|i| up[i] * off[i]).sum::<f64>()
    }
}

/// How far `p` is outside of lobes that run into each other over a width of `melt`: near them
/// about right, and below zero inside (Quilez, "smooth minimum").
fn outside(p: V3, parts: &[Lobe], melt: f64) -> f64 {
    let mut all = f64::MAX;
    for l in parts {
        let q: V3 = std::array::from_fn(|i| (p[i] - l.at[i]) / l.axes[i]);
        let k0 = q.iter().map(|x| x * x).sum::<f64>().sqrt();
        let k1 = (0..3)
            .map(|i| (q[i] / l.axes[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        let short = l.axes.into_iter().fold(f64::MAX, f64::min);
        let one = if k0 < 1e-6 {
            -short
        } else {
            k0 * (k0 - 1.0) / k1
        };
        all = match all == f64::MAX {
            true => one,
            false => {
                let h = (melt - (all - one).abs()).max(0.0) / melt;
                all.min(one) - 0.25 * h * h * melt
            }
        };
    }
    all
}

/// How far the surface of the lobes is from the middle in the direction `v`.
fn leaves(v: V3, parts: &[Lobe], melt: f64) -> f64 {
    let far = |t: f64| outside(v.map(|x| x * t), parts, melt);
    let size = parts.iter().map(|l| l.axes[0]).fold(0.0, f64::max);
    let (mut a, mut b) = (0.0, 0.0);
    for _ in 0..200 {
        let d = far(b);
        if d > 0.0 {
            break;
        }
        a = b;
        b += (-0.7 * d).max(0.004 * size);
    }
    for _ in 0..24 {
        let mid = 0.5 * (a + b);
        if far(mid) > 0.0 { b = mid } else { a = mid }
    }
    0.5 * (a + b)
}

/// The body before anything small is on it. All directions are the real ones from its middle,
/// as the shader has them.
struct Bulk {
    /// Half its three axes, in its mean radius.
    axes: V3,
    form: Form,
    /// How far a top falls away beside its ridge.
    falls: f64,
    /// Kilometres of the mean radius.
    radius: f64,
    shape: Option<Shape>,
}

/// A piece of the ground.
struct Piece {
    /// How far it is from the middle, in mean radii.
    far: f64,
    /// The way straight up from it.
    up: V3,
    /// How much of the way straight up is away from the middle: 1 on a ball.
    level: f64,
}

impl Bulk {
    fn new(small: &Small, shape: Option<Shape>) -> Self {
        let radius = small.radius_km();
        let axes = small.axes.map(|a| a / radius);
        let mut bulk = Self {
            axes,
            form: small.form,
            falls: 0.0,
            radius,
            shape,
        };
        if let Form::Top { .. } = small.form {
            // As much as its volume says.
            let (mut a, mut b) = (0.0, 0.5);
            for _ in 0..24 {
                bulk.falls = 0.5 * (a + b);
                if bulk.volume(3000) > 1.0 {
                    a = bulk.falls
                } else {
                    b = bulk.falls
                }
            }
        }
        bulk
    }

    /// Against that of a ball of its mean radius.
    fn volume(&self, many: usize) -> f64 {
        let of = |k: usize| {
            let z = 1.0 - (2 * k + 1) as f64 / many as f64;
            let (s, c) = (k as f64 * 2.399_963_229_7).sin_cos();
            let flat = (1.0 - z * z).sqrt();
            self.far([flat * c, flat * s, z]).powi(3)
        };
        (0..many).map(of).sum::<f64>() / many as f64
    }

    /// How far its three axes reach in the direction `v`.
    fn egg(&self, v: V3) -> f64 {
        let q = (0..3).map(|i| (v[i] / self.axes[i]).powi(2)).sum::<f64>();
        q.sqrt().recip()
    }

    fn far(&self, v: V3) -> f64 {
        let form = match self.form {
            Form::Egg => self.egg(v),
            Form::Top { wide, corners, .. } => {
                let up = v[2].clamp(-1.0, 1.0).asin();
                let flat = 1.0 - v[2] * v[2];
                // The edge of the ridge is a little round.
                let round = 0.30 * wide;
                let side = up.hypot(round) - round;
                let falls = self.falls * (1.0 - (-side / wide).exp()) * flat;
                // Four corners: cos 4a = 8 (c4 - c2) + 1.
                let c2 = v[0] * v[0] / flat.max(1e-9);
                let four = 8.0 * (c2 * c2 - c2) + 1.0;
                self.egg(v) * (1.0 - falls - 0.5 * corners * (1.0 - four) * flat * flat)
            }
            Form::Lobes { parts, melt, .. } => leaves(v, parts, melt) / self.radius,
        };
        form * (1.0 + self.shape.as_ref().map_or(0.0, |s| s.over(v)))
    }

    fn piece(&self, v: V3) -> Piece {
        const STEP: f64 = 2e-3;
        let far = self.far(v);
        let flat = v[0].hypot(v[1]).max(1e-9);
        let east = [-v[1] / flat, v[0] / flat, 0.0];
        let north = [-v[2] * east[1], v[2] * east[0], flat];
        let rise = |w: V3| {
            let at = |s: f64| self.far(unit(std::array::from_fn(|i| v[i] + s * w[i])));
            (at(STEP) - at(-STEP)) / (2.0 * STEP * far)
        };
        let (e, n) = (rise(east), rise(north));
        let up = unit(std::array::from_fn(|i| v[i] - e * east[i] - n * north[i]));
        let level = (0..3).map(|i| up[i] * v[i]).sum();
        Piece { far, up, level }
    }
}

/// A face of the cube, texel by texel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Texels {
    pub colour: Vec<u8>,
    /// Against [`STEEPEST`]: how the ground rises to the east and to the north.
    pub slopes: Vec<[f32; 2]>,
    pub heights: Vec<u8>,
}

/// The body with everything on it. Craters, hills and boulders are laid out on the body as it
/// is, not on a ball: there they would be drawn out along with it.
pub struct World {
    pub small: &'static Small,
    bulk: Bulk,
    craters: Vec<Crater>,
    wear: Wear,
    boulders: Vec<Boulder>,
    /// Smooth ground: where, and how far around.
    seas: Vec<(V3, f64)>,
    hills: f64,
    keeps: f64,
    seed: u32,
}

/// Rolling ground at `p`, in radii of the body, `long` being half its length.
fn land(p: V3, long: f64, is: &Craters, seed: u32) -> f64 {
    let rough = grown(p, (11.0, 900.0 / long), is.keeps, seed);
    // Some stretches are rougher than others.
    is.hills * rough * (0.45 * grown(p, (3.0, 14.0), 0.7, seed + 211)).exp()
}

/// The least radius of a crater in the picture: two texels.
const LEAST: f64 = 2.2 * FRAC_PI_2 / FACE as f64;

/// Whether the ground of this one is made here.
pub fn makes(name: &str) -> Option<&'static Small> {
    small::find(name).filter(|s| s.seen != Seen::Mapped)
}

impl World {
    /// `None`: there is a map of it, or it is none of these.
    pub fn new(name: &str) -> Option<Self> {
        let small = small::find(name).filter(|s| s.seen != Seen::Mapped)?;
        let shape = harmonics::read(SHAPES)?
            .into_iter()
            .find(|s| s.name == name);
        let mut dice = Dice::of(name);
        let shape = shape.or_else(|| lumps(small, &mut Dice::of(&format!("{name} lumps"))));
        let seed = (dice.next() * 1e6) as u32;
        let is = craters_of(small);
        let radius = small.radius_km();
        let (wide, largest) = (0.5 * is.wide / radius, 0.5 * is.largest / radius);
        let mut craters = vec![];
        let bulk = Bulk::new(small, shape);
        // On the ground in the direction `v`: where, two ways along it, and how much wider than
        // on a ball texels are.
        let ground = |v: V3| {
            let p = bulk.piece(v);
            let level = p.up[0].hypot(p.up[1]).max(1e-9);
            let east = [-p.up[1] / level, p.up[0] / level, 0.0];
            let north = [-p.up[2] * east[1], p.up[2] * east[0], level];
            (v.map(|x| x * p.far), [east, north], p.far / p.level)
        };
        // How much ground there is in a direction, against the most there is in any.
        let area = |v: V3| {
            let p = bulk.piece(v);
            p.far * p.far / p.level.max(0.1)
        };
        let any = |dice: &mut Dice| -> V3 {
            let z = 2.0 * dice.next() - 1.0;
            let (s, c) = (TAU * dice.next()).sin_cos();
            let flat = (1.0 - z * z).sqrt();
            [flat * c, flat * s, z]
        };
        let mut look = Dice::of("the most ground");
        let most = (0..1500).map(|_| area(any(&mut look))).fold(0.0, f64::max) * 1.05;
        // A place on the body, any as likely as another of the same area.
        let place = |dice: &mut Dice| {
            loop {
                let v = any(dice);
                if dice.next() * most <= area(v) {
                    return ground(v);
                }
            }
        };
        let mut put = |radius: f64, worn: f64, dice: &mut Dice, there: Option<V3>| {
            let (at, ways, wide) = there.map_or_else(|| place(dice), ground);
            if radius < LEAST * wide {
                return;
            }
            craters.push(Crater {
                at,
                radius,
                worn,
                deep: 1.0,
                band: ((radius / LEAST).log2().max(0.0) as usize).min(BANDS - 1),
                ways,
                rim: std::array::from_fn(|k| {
                    let (s, c) = (TAU * dice.next()).sin_cos();
                    let much = 0.075 * dice.next() / (1.0 + 0.4 * k as f64);
                    [much * c, much * s]
                }),
            });
        };
        if name == "Hygiea" {
            // On opposite halves, as in the pictures, and old.
            put(90.0 / radius, 0.34, &mut dice, None);
            put(48.5 / radius, 0.30, &mut dice, None);
        }
        // What is known by name is there, and what is made up is smaller than the largest of it.
        let mut largest = largest;
        let mut seas = vec![];
        for p in places(name) {
            let r = 0.5 * p.wide / radius;
            match p.what {
                What::Crater(worn) => {
                    put(r, worn, &mut dice, Some(toward(p.at)));
                    largest = largest.min(0.6 * r.max(0.5 * wide));
                }
                What::Sea => seas.push((ground(toward(p.at)).0, r)),
                What::Boulder | What::Block(_) => (),
            }
        }
        // N wider than r falls with its square, and a little faster among the small ones, up to
        // where new ones wipe out old ones.
        let mut r = largest;
        let count = |r: f64| is.many * (wide / r).powf(if r > wide { 2.0 } else { 2.7 });
        while r > LEAST {
            let less = (r / 1.12).max(LEAST);
            // So many of this size cover as much as may be.
            let most = is.full * (1.12f64.ln() / 2f64.ln()) * 4.0 / (r * less);
            let many = (count(less) - count(r)).min(most);
            let some = many.floor() + f64::from(dice.next() < many.fract());
            for _ in 0..some as usize {
                let one = less + (r - less) * dice.next();
                // As many of each age. Creep goes with the root of time.
                let age = is.old + (1.0 - is.old) * dice.next();
                // Wide ones last longer than the body is old, so more of them are fresh.
                let bend = if r > 0.5 * wide { 0.85 } else { 0.5 };
                put(one, GONE * age.powf(bend), &mut dice, None);
            }
            r = less * 0.999_999;
        }
        let mut boulders = vec![];
        for p in places(name).iter().filter(|p| p.what == What::Boulder) {
            // So large a one is no single block: some that lean on each other.
            let (at, ways, _) = ground(toward(p.at));
            let r = 0.5 * p.wide / radius;
            for k in 0..9 {
                let far = if k == 0 {
                    0.0
                } else {
                    r * (0.30 + 0.35 * dice.next())
                };
                let (s, c) = (TAU * (k as f64 + 0.6 * dice.next()) / 8.0).sin_cos();
                let off = |i: usize| at[i] + far * (c * ways[0][i] + s * ways[1][i]);
                let (at, ways, _) = ground(unit(std::array::from_fn(off)));
                let one = r * if k == 0 {
                    0.72
                } else {
                    0.30 + 0.28 * dice.next()
                };
                boulders.push(Boulder::new(at, ways, one, &mut dice));
            }
        }
        // How high the hills are around a place.
        let long = bulk.axes.into_iter().fold(1.0, f64::max);
        let level = |at: V3, [a, b]: [V3; 2], r: f64| {
            let one = |k: usize| {
                let (s, c) = (TAU * k as f64 / 8.0).sin_cos();
                let far = if k == 8 { 0.0 } else { r };
                land(
                    std::array::from_fn(|i| at[i] + far * (c * a[i] + s * b[i])),
                    long,
                    &is,
                    seed,
                )
            };
            (0..9).map(one).sum::<f64>() / 9.0
        };
        for p in places(name) {
            if let What::Block([wide, high, turn]) = p.what {
                let (at, ways, _) = ground(toward(p.at));
                // A block ends at some 0.81 of its radius.
                let r = 0.5 * p.wide / 0.81 / radius;
                let tall = high * 2.0 * 0.81;
                let like = Like {
                    wide: [wide; 2],
                    high: [tall; 2],
                    base: Some(level(at, ways, r)),
                    turn: Some(turn),
                };
                boulders.push(Boulder::like(at, ways, r, like, &mut dice));
            }
        }
        if name == "Itokawa" {
            let (many, wider, falls) = COUNTED;
            let count = |r: f64| many * (wider / (2.0 * 0.81 * 0.81 * r * radius)).powf(falls);
            // The four largest are there already.
            let mut r = 0.075;
            while r > LEAST {
                let less = r / 1.15;
                let some = count(less) - count(r);
                let some = some.floor() + f64::from(dice.next() < some.fract());
                for _ in 0..some as usize {
                    let (at, ways, wide) = place(&mut dice);
                    let radius = less + (r - less) * dice.next();
                    if radius > LEAST * wide {
                        let like = Like {
                            wide: [0.42, 0.82],
                            high: [0.26, 0.52],
                            base: Some(level(at, ways, radius)),
                            turn: None,
                        };
                        boulders.push(Boulder::like(at, ways, radius, like, &mut dice));
                    }
                }
                r = less;
            }
        } else if small.ground == Ground::Rubble {
            let mut r = 0.07;
            while r > LEAST {
                let less = r / 1.2;
                let thick = BOULDERS * (2.0 * LEAST / r).powf(0.8).min(1.0);
                let many = thick * (1.2f64.ln() / 2f64.ln()) * 4.0 / (r * less);
                let some = many.floor() + f64::from(dice.next() < many.fract());
                for _ in 0..some as usize {
                    let (at, ways, wide) = place(&mut dice);
                    let radius = less + (r - less) * dice.next();
                    if radius > LEAST * wide {
                        boulders.push(Boulder::new(at, ways, radius, &mut dice));
                    }
                }
                r = less;
            }
        }
        // Wide ones are flatter: their floors rose and their walls slid.
        let bend = 34.0 * (250.0 / radius);
        for c in &mut craters {
            c.deep = (bend / (2.0 * c.radius * radius)).powf(0.45).min(1.0);
        }
        // The oldest first. A large one lasts longer, by as much as it is larger.
        let old = |c: &Crater| c.worn * c.worn * c.radius;
        craters.sort_by(|a, b| old(b).total_cmp(&old(a)));
        Some(Self {
            small,
            bulk,
            craters,
            wear: Wear::new(),
            boulders,
            seas,
            hills: is.hills,
            keeps: is.keeps,
            seed,
        })
    }

    /// How much of a sea there is at `p`, 0 to 1. Its shore is ragged.
    fn sea(&self, p: V3) -> f64 {
        let ragged = match self.seas.is_empty() {
            true => return 0.0,
            false => 1.0 + 0.35 * grown(p, (2.5, 20.0), 0.6, self.seed + 77),
        };
        let one = |(at, r): &(V3, f64)| {
            let far = (0..3).map(|i| (p[i] - at[i]).powi(2)).sum::<f64>().sqrt();
            let x = ((r * ragged - far) / (0.3 * r)).clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        self.seas.iter().map(one).fold(0.0, f64::max)
    }

    /// How much brighter the ground is at `p` than elsewhere, where that was seen: the neck of
    /// Arrokoth, 0.37 against 0.23 (Porter and others 2026), some 1.6 km from edge to edge.
    fn bright(&self, p: V3) -> f64 {
        match self.small.name {
            "Arrokoth" => {
                let x = (p[0] * self.bulk.radius / 1.0).powi(2);
                1.0 + 0.6 * (-x).exp()
            }
            _ => 1.0,
        }
    }

    /// Long shallow cracks, as ice worlds have them where somebody looked (Triton, Pluto):
    /// lines along which a wide noise is zero. 0 to 1.
    fn cracks(&self, v: V3) -> f64 {
        (0..3u32)
            .map(|k| {
                let seed = self.seed + 400 + 31 * k;
                let at = grown(v, (5.0, 60.0), 0.42, seed);
                // Only along a part of each.
                let there = (2.2 * grown(v, (4.0, 9.0), 0.6, seed + 7)).clamp(0.0, 1.0);
                there * (-(at / 0.035).powi(2)).exp()
            })
            .fold(0.0, f64::max)
    }

    /// Heights over the axes on a face, one texel more all around, and how much fresh ground
    /// there is.
    pub fn heights(&self, face: usize) -> (Vec<f32>, Vec<f32>) {
        let n = FACE as usize;
        let wide = n + 2;
        let place = |x: f64, y: f64| unit(way(face, x, y, FACE));
        // The shape is smooth: a few places, and curves between them.
        const HOP: usize = 8;
        let few = wide / HOP + 4;
        // Over the axes, and by how much of itself the way from the middle grows where the ground
        // rises straight up: more where it leans.
        let shape: Vec<[f64; 2]> = (0..few * few)
            .map(|k| {
                let at = |k: usize| (k as f64 - 1.0) * HOP as f64 - 0.5;
                let v = place(at(k % few), at(k / few));
                let (p, egg) = (self.bulk.piece(v), self.bulk.egg(v));
                [p.far / egg - 1.0, 1.0 / (egg * p.level.max(0.22))]
            })
            .collect();
        let curve = |t: f64| {
            [
                t * (-0.5 + t * (1.0 - 0.5 * t)),
                1.0 + t * t * (1.5 * t - 2.5),
                t * (0.5 + t * (2.0 - 1.5 * t)),
                t * t * (0.5 * t - 0.5),
            ]
        };
        let hills = self.hills;
        let longest = self.bulk.axes.into_iter().fold(1.0, f64::max);
        // Where each texel is before anything small is there, and what goes with it.
        let bulk: Vec<(V3, [f64; 2])> = (0..wide * wide)
            .map(|k| {
                let (x, y) = (k % wide, k / wide);
                let part = |k: usize| (k % HOP) as f64 / HOP as f64;
                let (wx, wy) = (curve(part(x)), curve(part(y)));
                let mut is = [0.0; 2];
                for j in 0..4 {
                    for i in 0..4 {
                        let of = shape[(y / HOP + j) * few + x / HOP + i];
                        (0..2).for_each(|k| is[k] += wx[i] * wy[j] * of[k]);
                    }
                }
                let v = place(x as f64 - 0.5, y as f64 - 0.5);
                (v.map(|x| x * (1.0 + is[0]) * self.bulk.egg(v)), is)
            })
            .collect();
        let mut high = vec![0.0f32; wide * wide];
        let mut fresh = vec![0.0f32; wide * wide];
        const BLOCK: usize = 32;
        for by in (0..wide).step_by(BLOCK) {
            for bx in (0..wide).step_by(BLOCK) {
                let far = |a: V3, b: V3| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
                let end = |k: usize| (k + BLOCK).min(wide);
                let mid = bulk[(by + end(by)) / 2 * wide + (bx + end(bx)) / 2].0;
                let of = |y: usize| (bx..end(bx)).map(move |x| y * wide + x);
                let reach = (by..end(by)).flat_map(of).map(|k| far(bulk[k].0, mid));
                let reach = reach.fold(0.0, f64::max);
                let near: Vec<&Crater> = self
                    .craters
                    .iter()
                    .filter(|c| far(c.at, mid) < REACH * 1.2 * c.radius + reach)
                    .collect();
                let rocks: Vec<&Boulder> = self
                    .boulders
                    .iter()
                    .filter(|b| far(b.at, mid) < 1.6 * b.radius + reach)
                    .collect();
                for y in by..(by + BLOCK).min(wide) {
                    for x in bx..(bx + BLOCK).min(wide) {
                        let (v, [smooth, share]) = bulk[y * wide + x];
                        let sea = self.sea(v);
                        let rough = grown(v, (11.0, 900.0 / longest), self.keeps, self.seed);
                        let mut new = 0.0f64;
                        // Some stretches are rougher than others.
                        let wild = grown(v, (3.0, 14.0), 0.7, self.seed + 211);
                        let mut land = hills * rough * (0.45 * wild).exp();
                        if self.small.ground == Ground::Frost {
                            land -= 0.0011 * self.cracks(v);
                        }
                        let mut laid = [0.0f64; BANDS];
                        for c in &near {
                            let off: V3 = std::array::from_fn(|i| v[i] - c.at[i]);
                            let long = off.iter().map(|x| x * x).sum::<f64>().sqrt();
                            if long > REACH * 1.2 * c.radius {
                                continue;
                            }
                            // No crater is quite round: waves around it, more at its rim.
                            let dot = |a: V3| (0..3).map(|i| a[i] * off[i]).sum::<f64>();
                            let (co, si) = (dot(c.ways[0]), dot(c.ways[1]));
                            let flat = co.hypot(si).max(1e-12);
                            let (co, si) = (co / flat, si / flat);
                            let (mut ck, mut sk) = (co, si);
                            let mut wide = 1.0;
                            for [a, b] in c.rim {
                                (ck, sk) = (ck * co - sk * si, sk * co + ck * si);
                                wide += a * ck + b * sk;
                            }
                            let q = long / (c.radius * wide) * (1.0 + 0.07 * rough);
                            if q >= REACH {
                                continue;
                            }
                            // Smaller craters that were there are gone inside, and buried near
                            // its rim. Wide hills stay: to level them would leave a step.
                            let bare = ((1.45 - q) / 0.55).clamp(0.0, 1.0);
                            let bare = bare * bare * (3.0 - 2.0 * bare);
                            for (k, laid) in laid.iter_mut().enumerate() {
                                if k < c.band {
                                    *laid *= 1.0 - 0.92 * bare;
                                } else if k == c.band {
                                    *laid *= 1.0 - 0.7 * bare;
                                }
                            }
                            laid[c.band] += self.wear.at(q, c.worn, c.deep) * c.radius;
                            let young = (1.0 - c.worn / (0.35 * GONE)).max(0.0);
                            new = new * (1.0 - bare) + young * bare;
                        }
                        let mut h = land + laid.iter().sum::<f64>();
                        // A sea of gravel lies low and even.
                        h += sea * (0.12 * h - 0.012 - h);
                        // Where two lie on each other one sees the higher.
                        let (mut rock, mut own) = (0.0f64, f64::MIN);
                        for b in &rocks {
                            let over = b.over(std::array::from_fn(|i| v[i] - b.at[i]));
                            match b.base {
                                None => rock = rock.max(over),
                                // In a sea it is sunk.
                                Some(base) => own = own.max(base + over - 1.6 * sea * b.radius),
                            }
                        }
                        h += rock * (1.0 - 1.6 * sea).max(0.0);
                        if own > h {
                            // Bare rock: nothing lies on it.
                            h = own + 0.0012 * grown(v, (70.0, 700.0), 0.6, self.seed + 303);
                            new = 0.0;
                        }
                        high[y * wide + x] = (smooth + h * share) as f32;
                        fresh[y * wide + x] = new as f32;
                    }
                }
            }
        }
        (high, fresh)
    }

    /// The texels of a face, colours and heights as [`super::super::planet_map::pixels`] has
    /// them.
    pub fn face(&self, face: usize) -> Texels {
        let n = FACE as usize;
        let w = n + 2;
        let (high, fresh) = self.heights(face);
        let tint = self.small.tint(self.small.light());
        let most = highest(self.small);
        let spots = match self.small.ground {
            // The telescopes saw brighter and darker ground on it.
            Ground::Rock if self.small.name == "Hygiea" => 0.17,
            Ground::Rock | Ground::Rubble => 0.11,
            // Bright streaks and dark hollows, as in the pictures.
            Ground::Frost if self.small.name == "Arrokoth" => 0.17,
            // As bright from every side: patches, and no bright and dark half.
            Ground::Frost => 0.10,
        };
        let from = match self.small.ground {
            Ground::Rock | Ground::Rubble => 4.0,
            Ground::Frost => 9.0,
        };
        let mut out = Texels::default();
        let byte = |v: f32| v.clamp(0.0, 255.0) as u8;
        for y in 0..n {
            for x in 0..n {
                let k = (y + 1) * w + x + 1;
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let v = unit(way(face, px, py, FACE));
                let over = 1.0 + high[k] as f64;
                let on = v.map(|x| x * over * self.bulk.egg(v));
                // Bright and dark ground in wide stretches, and salted finely.
                let lands = grown(on, (from, 90.0), 0.7, self.seed + 91) as f32;
                let fine = grown(on, (60.0, 1400.0), 0.85, self.seed + 57) as f32;
                let more = self.bright(on) as f32
                    * (spots * (1.6 * lands + 0.8 * fine) + 0.14 * fresh[k]).exp();
                // Where frost is darker it is redder: the Sun has baked it.
                let (red, more) = match self.small.ground {
                    Ground::Rock | Ground::Rubble => (0.0, more),
                    Ground::Frost => (
                        -0.9 * spots * lands.min(0.0),
                        more * (1.0 - 0.10 * self.cracks(on) as f32),
                    ),
                };
                let c = [
                    tint[0] * more * red.exp(),
                    tint[1] * more,
                    tint[2] * more * (-1.4 * red).exp(),
                ];
                out.colour.extend(c.map(|c| byte(screen(c) * 255.0 + 0.5)));
                // Along the face's own two ways, and from there to east and north.
                let at = |x: f64, y: f64| unit(way(face, x, y, FACE));
                let less = |a: V3, b: V3| -> V3 { std::array::from_fn(|i| a[i] - b[i]) };
                let a = less(at(px + 1.0, py), at(px - 1.0, py));
                let b = less(at(px, py + 1.0), at(px, py - 1.0));
                let flat = v[0].hypot(v[1]).max(1e-6);
                let east = [-v[1] / flat, v[0] / flat, 0.0];
                let north = [-v[2] * v[0] / flat, -v[2] * v[1] / flat, flat];
                let dot = |a: V3, b: V3| (0..3).map(|i| a[i] * b[i]).sum::<f64>();
                let (ae, an, be, bn) = (dot(a, east), dot(a, north), dot(b, east), dot(b, north));
                let ha = (high[k + 1] - high[k - 1]) as f64 / over;
                let hb = (high[k + w] - high[k - w]) as f64 / over;
                let det = ae * bn - an * be;
                let lean = [(ha * bn - hb * an) / det, (hb * ae - ha * be) / det];
                out.slopes.push(lean.map(|s| s as f32 / STEEPEST));
                let h = (high[k] / most).clamp(-1.0, 1.0) * 127.0;
                let coarse = byte(h + 128.5);
                let left = h + 128.0 - coarse as f32;
                out.heights.extend([coarse, byte(left * FINER + 128.5)]);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::planet_map;

    /// The same each time, for all that have no map and for no others.
    #[test]
    fn they_come_out_the_same_and_only_where_there_is_no_map() {
        for s in &small::WORLDS {
            assert_eq!(World::new(s.name).is_some(), s.seen != Seen::Mapped);
        }
        let one = |k| World::new("Pallas").unwrap().face(k);
        assert_eq!(one(2), one(2));
        assert!(World::new("Rhea").is_none());
    }

    /// Pallas has the 36 craters wider than 30 km that were counted, Hygiea the two that are
    /// wider than 60 km, and Eris hardly any.
    #[test]
    fn craters_are_as_many_as_were_counted() {
        let wider = |name: &str, km: f64| {
            let w = World::new(name).unwrap();
            let r = 0.5 * km / w.small.radius_km();
            w.craters.iter().filter(|c| c.radius >= r).count()
        };
        assert!(wider("Pallas", 30.0).abs_diff(36) <= 4);
        assert_eq!(wider("Hygiea", 60.0), 2);
        assert!(wider("Eris", 60.0) < 12);
    }

    /// On a long body craters and boulders lie on the body itself, as thick at its ends as on
    /// its flanks: laid on a ball, they came out as long as it is. The smallest are left out
    /// where texels are too wide for them, so they do not count here.
    #[test]
    fn long_bodies_are_strewn_evenly() {
        for name in ["Eros", "Itokawa", "Arrokoth"] {
            let w = World::new(name).unwrap();
            let long = w.bulk.axes[0];
            let least = LEAST * if name == "Arrokoth" { 1.0 } else { 1.6 * long };
            let craters = w.craters.iter().map(|c| (c.at, c.radius));
            let all = craters.chain(w.boulders.iter().map(|b| (b.at, b.radius)));
            let all: Vec<V3> = all.filter(|a| a.1 > least).map(|a| a.0).collect();
            // How much of the ground lies in the outer halves of the longest axis.
            let (mut out, mut sum) = (0.0, 0.0);
            for k in 0..20_000 {
                let z = 1.0 - (k as f64 + 0.5) / 10_000.0;
                let (s, c) = (k as f64 * 2.399_963).sin_cos();
                let flat = (1.0 - z * z).sqrt();
                let v = [flat * c, flat * s, z];
                let p = w.bulk.piece(v);
                let area = p.far * p.far / p.level;
                sum += area;
                out += if (v[0] * p.far).abs() > 0.5 * long {
                    area
                } else {
                    0.0
                };
            }
            for p in &all {
                let far = p.iter().map(|x| x * x).sum::<f64>().sqrt();
                let is = w.bulk.far(unit(*p));
                assert!((is / far - 1.0).abs() < 1e-6, "{name}: {is} {far}");
            }
            if name == "Arrokoth" {
                continue;
            }
            let far = all.iter().filter(|p| p[0].abs() > 0.5 * long).count();
            let (is, want) = (far as f64 / all.len() as f64, out / sum);
            assert!(all.len() > 200, "{name}: {}", all.len());
            assert!((is - want).abs() < 0.07, "{name}: {is} for {want}");
        }
    }

    /// Every body with lobes or a ridge is as long each way and as large as was measured.
    #[test]
    fn they_are_as_long_and_as_large_as_measured() {
        for s in &small::WORLDS {
            if s.form == Form::Egg {
                continue;
            }
            let bulk = Bulk::new(s, None);
            let mut most = [[0.0f64; 2]; 3];
            for k in 0..20_000 {
                let z = 1.0 - (k as f64 + 0.5) / 10_000.0;
                let (sin, cos) = (k as f64 * 2.399_963).sin_cos();
                let flat = (1.0 - z * z).sqrt();
                let v = [flat * cos, flat * sin, z];
                let far = bulk.far(v);
                for i in 0..3 {
                    most[i][0] = most[i][0].max(v[i] * far);
                    most[i][1] = most[i][1].max(-v[i] * far);
                }
            }
            for (i, axis) in bulk.axes.iter().enumerate() {
                let by = (most[i][0] + most[i][1]) / (2.0 * axis);
                assert!((by - 1.0).abs() < 0.045, "{}, axis {i}: {by}", s.name);
            }
            let size = bulk.volume(20_000).cbrt();
            assert!((size - 1.0).abs() < 0.045, "{}: {size}", s.name);
        }
    }

    /// Arrokoth is two bodies and a neck of some 7 km (arXiv:2103.10780), the larger flat and
    /// the smaller nearly round (arXiv:2605.30069), the neck brighter, all of it red.
    /// Michikami and others 2008: 373 wider than 5 m, 6 wider than 20 m, on all of Itokawa.
    #[test]
    fn itokawa_has_as_many_boulders_as_were_counted() {
        let world = World::new("Itokawa").unwrap();
        let radius = world.small.radius_km();
        // The mean of length and width: a block is some 0.81 of twice its radius long, and
        // that mean 0.81 of its length.
        let wide = |b: &Boulder| 2.0 * 0.81 * 0.81 * b.radius * radius;
        let out = |b: &&Boulder| world.sea(b.at) < 0.5;
        let many = |least: f64| {
            let these = world.boulders.iter().filter(out);
            these.filter(|b| wide(b) > least).count()
        };
        assert!((310..440).contains(&many(0.005)), "{}", many(0.005));
        assert!((3..=10).contains(&many(0.020)), "{}", many(0.020));
        // Yoshinodai, 17 m high, is rock of its own and not lifted ground.
        let there = world.bulk.far(toward([-1.1, -150.4]));
        let there = toward([-1.1, -150.4]).map(|x| x * there);
        let off = |b: &&Boulder| (0..3).map(|i| (b.at[i] - there[i]).powi(2)).sum::<f64>();
        let large = world.boulders.iter().filter(|b| wide(b) > 0.03);
        let block = large.min_by(|a, b| off(a).total_cmp(&off(b))).unwrap();
        let high = block.over([0.0; 3]) * radius;
        assert!(
            block.base.is_some() && (0.014..0.019).contains(&high),
            "{high}"
        );
    }

    #[test]
    fn arrokoth_is_two_that_touch() {
        let w = World::new("Arrokoth").unwrap();
        let km = w.bulk.radius;
        let far = |v: V3| w.bulk.far(unit(v)) * km;
        let neck = far([0.0, 1.0, 0.0]) + far([0.0, -1.0, 0.0]);
        assert!((5.5..8.5).contains(&neck), "{neck}");
        // How wide and how thick each lobe is: the most along y and z on its side.
        let wide = |side: f64, i: usize| {
            let all = (0..6000).map(|k| {
                let z = 1.0 - (k as f64 + 0.5) / 3000.0;
                let (s, c) = (k as f64 * 2.399_963).sin_cos();
                let flat = (1.0 - z * z).sqrt();
                let v = [flat * c, flat * s, z];
                if v[0] * side > 0.0 {
                    v[i] * far(v)
                } else {
                    0.0
                }
            });
            2.0 * all.fold(0.0, f64::max)
        };
        assert!((wide(-1.0, 1) - 19.8).abs() < 0.7 && (wide(-1.0, 2) - 13.7).abs() < 0.6);
        assert!((wide(1.0, 1) - 14.4).abs() < 0.6 && (wide(1.0, 2) - 13.6).abs() < 0.6);
        assert!(w.bright([0.0; 3]) > 1.5 && w.bright([0.4, 0.0, 0.0]) < 1.01);
        let [r, g, b] = w.small.tint(1.0);
        // Between what was measured and what was published (`Small::tint`).
        assert!((1.25..2.45).contains(&(r / g)) && (0.40..0.72).contains(&(b / g)));
    }

    /// Craters with a name are where the IAU has them, as large as it says.
    #[test]
    fn known_craters_are_where_they_are() {
        for name in ["Mathilde", "Eros", "Ida", "Gaspra"] {
            let w = World::new(name).unwrap();
            let known = places(name);
            assert!(known.len() > 4);
            for p in known {
                let r = 0.5 * p.wide / w.bulk.radius;
                let there = |c: &&Crater| {
                    let v = unit(c.at);
                    let to = toward(p.at);
                    let same = (c.radius - r).abs() < 1e-9;
                    same && (0..3).map(|i| v[i] * to[i]).sum::<f64>() > 0.999_999
                };
                assert!(w.craters.iter().any(|c| there(&c)), "{name} {:?}", p.at);
            }
        }
    }

    /// No layer is cut off, the ground has no steps where two faces meet, and the mean
    /// brightness is what the table says.
    #[test]
    fn ground_fits_together() {
        for s in small::WORLDS.iter().filter(|s| s.seen != Seen::Mapped) {
            let w = World::new(s.name).unwrap();
            let n = FACE as usize;
            let mut edges = std::collections::HashMap::new();
            let (mut sum, mut ground, mut cut) = (0.0f64, 0.0f64, 0);
            for f in 0..6 {
                let (high, _) = w.heights(f);
                let Texels { colour, slopes, .. } = w.face(f);
                // Ground that is far out is wide: the neck of a long body has many texels and
                // is small.
                for (k, c) in colour.as_chunks::<3>().0.iter().enumerate() {
                    let (x, y) = ((k % n) as f64 + 0.5, (k / n) as f64 + 0.5);
                    let v = unit(way(f, x, y, FACE));
                    let h = high[(k / n + 1) * (n + 2) + k % n + 1] as f64;
                    let wide = ((1.0 + h) * w.bulk.egg(v)).powi(2);
                    sum += wide * (c[1] as f64 / 255.0).powf(2.2);
                    ground += wide;
                }
                cut += slopes.iter().flatten().filter(|s| s.abs() >= 1.0).count();
                let (least, most) = high
                    .iter()
                    .fold((0f32, 0f32), |m, h| (m.0.min(*h), m.1.max(*h)));
                assert!(
                    -least < highest(s) && most < tallest(s),
                    "{}: {least} {most}",
                    s.name
                );
                // Half way between the last texel and the one beyond is the edge.
                for k in (1..=n).step_by(7) {
                    let m = k as f64 - 0.5;
                    let of = |i: usize, j: usize| high[j * (n + 2) + i];
                    for (x, y, h) in [
                        (0.0, m, of(0, k) + of(1, k)),
                        (n as f64, m, of(n, k) + of(n + 1, k)),
                        (m, 0.0, of(k, 0) + of(k, 1)),
                        (m, n as f64, of(k, n) + of(k, n + 1)),
                    ] {
                        let v = unit(way(f, x, y, FACE)).map(|x| (x * 1e6).round() as i64);
                        if let Some(was) = edges.insert(v, 0.5 * h) {
                            let off: f32 = was - 0.5 * h;
                            // The two sides look some two texels apart: on a slope of one
                            // that is this much, and boulders stand steeper.
                            let far = match (s.ground, s.form) {
                                (_, Form::Lobes { .. }) => 0.03,
                                (Ground::Rubble, _) => 0.02,
                                _ => 6e-3,
                            };
                            assert!(off.abs() < far, "{}: {off} at {v:?}", s.name);
                        }
                    }
                }
            }
            let mean = sum / ground;
            let want = s.tint(s.light())[1] as f64;
            assert!(
                (mean / want - 1.0).abs() < 0.14,
                "{}: {mean} {want}",
                s.name
            );
            let share = cut as f64 / (12 * n * n) as f64;
            assert!(share < 1e-4, "{}: {share}", s.name);
        }
    }

    /// What the card gets has all its sizes.
    #[test]
    fn it_goes_to_the_card_like_a_map() {
        let eris = World::new("Eris").unwrap().face(4);
        let levels = planet_map::levels(FACE) as usize;
        for (kind, data) in [(Kind::Colour, eris.colour), (Kind::Heights, eris.heights)] {
            assert_eq!(planet_map::sizes(kind, FACE, data, true).len(), levels);
        }
        let slopes = planet_map::fine_slopes(eris.slopes, FACE as usize);
        assert_eq!(slopes.len(), levels);
        assert_eq!(slopes[0].len(), 4 * (FACE * FACE) as usize);
        assert_eq!(slopes[levels - 1].len(), 4 * 4 * 4);
    }
}
