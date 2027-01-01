//! A giant planet at a star like the Sun (research/notes/gas-planet.md). Lengths are in
//! radii of the star and masses in its mass, G = 1: a unit of time is 1,593 seconds.
//!
//! Of the star only the outer layers are gas, over a core that nothing enters. They
//! follow the Sun's own (Model S, Christensen-Dalsgaard et al. 1996), so they weigh
//! only a few times as much as the planet, and all pieces have the same mass.

use crate::card::Card;
use crate::gas::{Gas, Law, Pieces, reach};
use crate::star::Star;
use glam::{DVec3, Vec3, Vec4};

/// The Sun's radius in km, and the root of R^3/GM in seconds.
pub const KM: f64 = 695_700.0;
pub const SECONDS: f64 = 1_593.0;
/// M/R^3 of the Sun in g/cm^3.
pub const DENSITY: f64 = 5.905;
/// Jupiter over the Sun: mass, and radius at its equator.
pub const JUPITER: (f64, f64) = (1.0 / 1047.57, 71_492.0 / 695_700.0);
/// P / rho^(5/3) in the Sun's outer layers. In Model S it is 1.574 at 0.85 radii (0.0538
/// g/cm^3 and 7.04e12 dyn/cm^2), but there a star with the same one everywhere is 6, 6 and
/// 15% too dense at 0.90, 0.925 and 0.95. With this it is within 7% at all three.
pub const ENTROPY: f64 = 1.65;

/// A planet and the way it comes.
#[derive(Clone, Copy, Debug)]
pub struct Dive {
    /// Mass and radius over Jupiter's.
    pub mass: f64,
    pub wide: f64,
    /// How large the star's core is, and how soft.
    pub core: f64,
    pub soft: f64,
    /// Farthest and nearest point of the planet's way around the star.
    pub far: f64,
    pub near: f64,
    /// Which share of its speed it loses in a unit of time, and for how long.
    pub drag: f64,
    pub dragged: f64,
    /// From then on the planet's own weight no longer counts: it is torn.
    pub weightless: f64,
}

impl Default for Dive {
    fn default() -> Self {
        Self {
            mass: 3.0,
            wide: 1.05,
            core: 0.88,
            soft: 0.005,
            far: 1.7,
            near: 1.7,
            drag: 0.01,
            dragged: 8.0,
            weightless: 16.0,
        }
    }
}

impl Dive {
    /// Eight times as dense as the star: it holds together until it touches the surface,
    /// ploughs through the outer layers and is torn there. The gas of the star goes
    /// deeper for it.
    pub fn heavy() -> Self {
        Self {
            mass: 10.5,
            core: 0.75,
            far: 1.3,
            near: 1.3,
            dragged: 9.0,
            // With four times the pieces it is torn at about 31.5 instead of 26.5.
            weightless: 40.0,
            ..Self::default()
        }
    }

    /// In units of the star.
    pub fn planet(&self) -> (f64, f64) {
        (self.mass * JUPITER.0, self.wide * JUPITER.1)
    }

    /// How dense the planet is over the star, as means of the whole.
    pub fn denser(&self) -> f64 {
        let (m, r) = self.planet();
        m / r.powi(3)
    }

    /// The distance at which the planet fills its share of space on a round way
    /// (Paczynski 1971, for a light body: 0.462 (m/M)^(1/3) of the distance).
    pub fn roche(&self) -> f64 {
        let (m, r) = self.planet();
        r / (0.462 * (m / (1.0 + m)).cbrt())
    }

    /// One round.
    pub fn period(&self) -> f64 {
        std::f64::consts::TAU * (0.5 * (self.near + self.far)).powf(1.5)
    }

    /// How dense the star's gas is at a radius: it rests in the pull of `law::by_star`
    /// with the same entropy everywhere and ends at 1.
    pub fn layer(&self, r: f64) -> f64 {
        let deep = if r >= self.core {
            1.0 / r
        } else {
            let d = r - self.core + self.soft;
            1.0 / self.core
                - (d * d - self.soft * self.soft) / (2.0 * self.soft * self.core * self.core)
        };
        ((deep - 1.0).max(0.0) / (2.5 * ENTROPY)).powf(1.5)
    }

    /// The mass of those layers.
    pub fn layers(&self) -> f64 {
        let (low, n) = (self.core - 0.1, 20_000);
        let step = (1.0 - low) / f64::from(n);
        (0..n)
            .map(|k| {
                let r = low + (f64::from(k) + 0.5) * step;
                4.0 * std::f64::consts::PI * r * r * self.layer(r) * step
            })
            .sum()
    }

    /// The star's gas in pieces of the mass `one`, in thin shells that are as far from
    /// each other as the pieces in them. It still has to come to rest.
    pub fn star(&self, one: f64) -> Pieces {
        let mut place = vec![];
        // From the outside in: a shell for every step of the distance between pieces.
        let mut r: f64 = 1.0;
        let golden = std::f64::consts::PI * (3.0 - 5f64.sqrt());
        let step = 1e-5;
        let (mut mass, mut through) = (0.0, 0.0);
        let mut shell = 0;
        let mut middle = 0.0;
        while r > self.core - 0.1 {
            let rho = self.layer(r);
            let own = 4.0 * std::f64::consts::PI * r * r * rho * step;
            mass += own;
            middle += own * r;
            through += step * (rho / one).cbrt();
            r -= step;
            let last = self.layer(r) <= 0.0 && r < self.core;
            // Layers of a tight pile are 0.9 of that distance apart.
            if through >= 0.9 || (last && mass > 0.0) {
                let many = (mass / one).round() as usize;
                let at = middle / mass;
                let turn = f64::from(shell) * 2.399;
                let h = reach(1.2, one as f32, self.layer(at).max(1e-4) as f32);
                for k in 0..many {
                    let z = 1.0 - (2.0 * k as f64 + 1.0) / many as f64;
                    let flat = (1.0 - z * z).sqrt();
                    let (s, c) = (golden * k as f64 + turn).sin_cos();
                    // Every shell has its own axis.
                    let d = DVec3::new(flat * c, flat * s, z);
                    let d = glam::DQuat::from_rotation_x(turn * 1.7) * d;
                    // Not all at the same height: else the shells stay apart, with gaps in
                    // the thin top.
                    let off = (0.754_877_666 * k as f64).fract() - 0.5;
                    place.push((d * (at + 0.6 * off * f64::from(h))).as_vec3().extend(h));
                }
                (mass, through, middle) = (0.0, 0.0, 0.0);
                shell += 1;
                if last {
                    break;
                }
            }
        }
        Pieces {
            speed: vec![Vec3::ZERO.extend(ENTROPY as f32); place.len()],
            place,
            mass: one as f32,
        }
    }

    /// The laws of the gas around the star.
    pub fn law(&self) -> Law {
        Law {
            hole: true,
            eaten: 0.0,
            einstein: 0.0,
            pull: 1.0,
            longest: 0.03,
            // Spray so thin that a piece would reach farther flies on nearly alone. With 0.4
            // a round takes three times as long, because a few pieces look at the whole star.
            widest: 0.12,
            core: self.core as f32,
            soft: self.soft as f32,
            ..Default::default()
        }
    }

    /// The star's gas at rest.
    pub fn calm_star(&self, card: &Card, one: f64) -> Pieces {
        let pieces = self.star(one);
        let law = Law {
            calm: 3.0,
            ..self.law()
        };
        let gas = Gas::new(card, &pieces, law);
        gas.until(card, 6.0, 16);
        let now = gas.now(card);
        Pieces {
            place: now.place,
            ..pieces
        }
    }

    /// The planet at rest by itself, its middle at 0, of about so many pieces.
    pub fn calm_planet(&self, card: &Card, many: usize) -> Pieces {
        let (m, r) = self.planet();
        let pieces = Star::new().pieces(many, m, r, 1.2);
        let own = (r.powi(3) / m).sqrt();
        let law = Law {
            pull: 1.0,
            longest: (0.04 * own) as f32,
            calm: (2.0 / own) as f32,
            ..Default::default()
        };
        let gas = Gas::new(card, &pieces, law);
        gas.until(card, 6.0 * own, 16);
        let now = gas.now(card);
        let (x, _) = now.middle();
        Pieces {
            place: now
                .place
                .iter()
                .map(|p| (p.truncate() - x).extend(p.w))
                .collect(),
            ..pieces
        }
    }

    /// Place and speed of the planet's middle at first: at its farthest point.
    pub fn start(&self) -> (DVec3, DVec3) {
        let half = 0.5 * (self.near + self.far);
        let v = (2.0 / self.far - 1.0 / half).sqrt();
        (DVec3::new(self.far, 0.0, 0.0), DVec3::new(0.0, v, 0.0))
    }

    /// Both together, the planet's pieces first. It turns once in a round, always the
    /// same side to the star.
    pub fn together(&self, planet: &Pieces, star: &Pieces) -> Pieces {
        let (x, v) = self.start();
        let spin = (v.y / x.x) as f32;
        let at = |p: &Vec4| *p + x.as_vec3().extend(0.0);
        let go =
            |(p, s): (&Vec4, &Vec4)| (v.as_vec3() + Vec3::new(-p.y, p.x, 0.0) * spin).extend(s.w);
        Pieces {
            place: planet
                .place
                .iter()
                .map(at)
                .chain(star.place.iter().copied())
                .collect(),
            speed: planet
                .place
                .iter()
                .zip(&planet.speed)
                .map(go)
                .chain(star.speed.iter().copied())
                .collect(),
            mass: planet.mass,
        }
    }
}
