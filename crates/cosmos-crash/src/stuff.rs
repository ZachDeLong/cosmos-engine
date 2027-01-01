//! What the pieces are made of: iron, rock and ice, by the tables of `cosmos-rock`, or by
//! Tillotson's formula as the first version of the crash had it. All in the units of
//! `world.rs`.

use cosmos_gas::double::rock::{self, DENSE, HEAT};
use cosmos_gas::gas::{Grip, Solid};
use cosmos_rock::{Kind, Matter};
use std::sync::LazyLock;

/// Of which material a piece is. They lie in this order on the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    Iron,
    Rock,
    Ice,
}

impl Made {
    pub const ALL: [Self; 3] = [Self::Iron, Self::Rock, Self::Ice];

    /// Of the tables. A core is iron with silicon.
    pub fn matter(self) -> &'static Matter {
        Matter::of(match self {
            Self::Iron => Kind::Alloy,
            Self::Rock => Kind::Rock,
            Self::Ice => Kind::Water,
        })
    }
}

/// Pascals in a unit of pressure.
pub const PASCAL: f64 = DENSE * HEAT;

impl Made {
    /// How much shear it holds when it is broken but solid. Rock and iron as Emsenhuber et
    /// al. 2024 (arXiv:2401.17356), rock's numbers also in Meier et al. 2026
    /// (arXiv:2603.19764); ice as measured at 77 to 115 K by Beeman et al. 1988, with the
    /// most of Hirata et al. 2020 (arXiv:2205.05221). See `research/notes/strength.md`.
    pub fn grip(self) -> Grip {
        let own = |pa: f64| (pa / PASCAL) as f32;
        // So much that it is never the limit.
        let never = 1e6;
        let rock = Grip {
            broken: 0.8,
            whole: 2.0,
            most: own(3.5e9),
            stiff: own(44e9),
            base: never,
            slope: 0.0,
            softens: 1.2,
            glue: 0.0,
        };
        match self {
            Self::Iron => Grip {
                most: own(0.68e9),
                stiff: own(76e9),
                ..rock
            },
            Self::Rock => rock,
            Self::Ice => Grip {
                broken: 0.55,
                most: own(0.147e9),
                stiff: own(3.5e9),
                base: own(8.3e6),
                slope: 0.2,
                ..rock
            },
        }
    }
}

/// Friction in all three, for [`cosmos_gas::gas::Law::solid`].
pub fn strength() -> Solid {
    Solid {
        grips: Made::ALL.map(Made::grip),
        pull: glam::Vec3::ZERO,
        fixed: 0,
        from: [0; 3],
    }
}

/// Which laws the matter follows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stuff {
    #[default]
    Tables,
    /// Knows no temperature, no ice, and no mix of melt and vapour.
    Tillotson,
}

/// All tables one after the other, and where each begins.
static TABLES: LazyLock<(Vec<[f32; 4]>, [u32; 3])> = LazyLock::new(|| {
    let mut all = vec![];
    let from = Made::ALL.map(|m| {
        let own = all.len() as u32;
        all.extend_from_slice(&m.matter().table);
        own
    });
    (all, from)
});

/// What one piece knows about itself.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub pressure: f64,
    pub sound: f64,
    pub kelvin: f64,
    pub melt: f64,
    pub vapour: f64,
}

impl Stuff {
    /// What the card gets, and where the tables of iron, rock and ice begin in it.
    pub fn tables(self) -> (&'static [[f32; 4]], Option<[u32; 3]>) {
        match self {
            Self::Tables => (&TABLES.0, Some(TABLES.1)),
            Self::Tillotson => (&[[0.0; 4]], None),
        }
    }

    /// How many times as heavy as a piece of rock one of iron and one of ice is: about as
    /// much as they are denser where they lie on or under rock. The iron of the tables is
    /// 1.9 times as dense in the Earth and 2.0 to 2.1 times in small worlds; ice is 0.39
    /// times as dense in Ganymede and up to half as dense in a large world.
    pub fn ratio(self, m: Made) -> f64 {
        match (m, self) {
            (Made::Rock, _) => 1.0,
            (Made::Iron, Self::Tables) => 1.95,
            (Made::Iron, Self::Tillotson) => 2.2,
            (Made::Ice, _) => 0.42,
        }
    }

    pub fn look(self, m: Made, rho: f64, u: f64) -> Look {
        match self {
            Self::Tables => {
                let l = m.matter().look(rho * DENSE, u * HEAT);
                Look {
                    pressure: l.pressure / DENSE / HEAT,
                    sound: l.sound / HEAT.sqrt(),
                    kelvin: l.kelvin,
                    melt: l.melt,
                    vapour: l.vapour,
                }
            }
            Self::Tillotson => {
                let own = if m == Made::Iron {
                    rock::IRON
                } else {
                    rock::OLIVINE
                };
                let (pressure, sound) = rock::push(&own, rho, u);
                Look {
                    pressure,
                    sound,
                    kelvin: rock::kelvin(&own, rho, u),
                    melt: 0.0,
                    vapour: ((u - own.boils) / (own.gone - own.boils)).clamp(0.0, 1.0),
                }
            }
        }
    }
}
