//! Worlds at rest: iron, rock and ice in balls that their own weight holds together, and
//! pieces laid out after the solution.
//!
//! Lengths in radii of the Earth, masses in its mass, G = 1. A unit of time is 807 s.

use crate::stuff::{Made, Stuff};
use cosmos_gas::double::rock::{DENSE, EARTH, HEAT, IRON, OLIVINE, RADIUS, Rock, tillotson};
use cosmos_rock::world as solved;
use glam::{DQuat, DVec3, Vec3, Vec4};
use std::f64::consts::PI;

/// Seconds in a unit of time: the root of R^3/GM of the Earth.
pub const SECONDS: f64 = 806.812;
pub const HOUR: f64 = 3600.0 / SECONDS;
/// km/s for a unit of speed.
pub const KMS: f64 = 7.9097;

/// What a world is to be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recipe {
    /// In masses of the Earth.
    pub mass: f64,
    /// Shares of iron and of ice; the rest is rock.
    pub iron: f64,
    pub ice: f64,
    /// Whether its rock is a sea of melt.
    pub hot: bool,
    /// Hours for a turn; below 0 the other way round; 0: it does not turn.
    pub day: f64,
    /// Kelvin on top of its ice and of its rock, in place of what we choose ([`Self::warm`]).
    pub cool: Option<f64>,
}

/// With so large a share of ice it covers the rock.
const COVERS: f64 = 0.05;

impl Recipe {
    /// Whether it has ice on top.
    pub fn is_icy(&self) -> bool {
        self.ice >= COVERS
    }

    pub const fn new(mass: f64, iron: f64, ice: f64) -> Self {
        Self {
            mass,
            iron,
            ice,
            hot: false,
            day: 0.0,
            cool: None,
        }
    }

    /// The same, turning so fast.
    pub fn turning(self, spin: f64) -> Self {
        let day = match spin == 0.0 {
            true => 0.0,
            false => 2.0 * PI / (spin * HOUR),
        };
        Self { day, ..self }
    }

    /// How fast it turns.
    pub fn spin(&self) -> f64 {
        if self.day == 0.0 {
            0.0
        } else {
            2.0 * PI / (self.day * HOUR)
        }
    }

    pub fn share(&self, m: Made) -> f64 {
        match m {
            Made::Iron => self.iron,
            Made::Rock => (1.0 - self.iron - self.ice).max(0.0),
            Made::Ice => self.ice,
        }
    }

    /// Kelvin on top of its rock (or its ice). A choice of ours, as is that of the core.
    fn warm(&self, m: Made) -> f64 {
        if let (Some(own), Made::Rock | Made::Ice) = (self.cool, m) {
            return own;
        }
        match (m, self.hot) {
            // Small worlds have cooled.
            (Made::Rock, false) if self.mass < 0.05 => 1000.0,
            (Made::Rock, false) => 1600.0,
            (Made::Rock, true) => 2600.0,
            (Made::Ice, false) => 200.0,
            (Made::Ice, true) => 330.0,
            (Made::Iron, _) => 1600.0,
        }
    }
}

/// So many times as hot as the bottom of the rock is the top of the core: 4000 K for
/// the Earth.
const CORE: f64 = 1.4;

/// How a material behaves that is pressed together without heat from outside: density,
/// heat and pressure, from the surface on.
struct Pressed(Vec<[f64; 3]>);

impl Pressed {
    fn new(m: &Rock, kelvin: f64) -> Self {
        let u = kelvin / m.kelvin;
        // At the surface nothing presses.
        let (mut low, mut high) = (0.5 * m.rho0, 1.2 * m.rho0);
        for _ in 0..80 {
            let mid = 0.5 * (low + high);
            if tillotson(m, mid, u).0 > 0.0 {
                high = mid;
            } else {
                low = mid;
            }
        }
        let (mut rho, mut u) = (high, u);
        let h = 2e-4 * m.rho0;
        let mut all = vec![];
        while rho < 3.6 * m.rho0 {
            let p = tillotson(m, rho, u).0;
            all.push([rho, u, p.max(0.0)]);
            let mid = u + 0.5 * h * p / (rho * rho);
            let r = rho + 0.5 * h;
            u += h * tillotson(m, r, mid).0 / (r * r);
            rho += h;
        }
        Self(all)
    }

    /// Density and heat at a pressure.
    fn at(&self, p: f64) -> (f64, f64) {
        let k = self
            .0
            .partition_point(|t| t[2] < p)
            .clamp(1, self.0.len() - 1);
        let (a, b) = (self.0[k - 1], self.0[k]);
        let f = ((p - a[2]) / (b[2] - a[2]).max(1e-300)).clamp(0.0, 1.0);
        (a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f)
    }
}

/// A place in a world: radius, density, heat, pressure, and the mass within.
pub type Layer = [f64; 5];

/// A world at rest, as it is without a turn.
#[derive(Clone)]
pub struct World {
    pub recipe: Recipe,
    pub stuff: Stuff,
    pub table: Vec<Layer>,
    pub mass: f64,
    /// The share of iron.
    pub iron: f64,
    pub radius: f64,
    /// Where the iron ends.
    pub core: f64,
}

impl World {
    pub fn new(recipe: &Recipe, stuff: Stuff) -> Self {
        let table = match stuff {
            Stuff::Tables => Self::from_tables(recipe),
            Stuff::Tillotson => Self::from_tillotson(recipe.mass, recipe.iron, 1000.0),
        };
        let edge = recipe.mass * recipe.iron;
        let core = if recipe.iron > 0.0 {
            table[table.partition_point(|l| l[4] < edge).min(table.len() - 1)][0]
        } else {
            0.0
        };
        Self {
            recipe: *recipe,
            stuff,
            mass: table.last().map_or(0.0, |l| l[4]),
            radius: table.last().map_or(0.0, |l| l[0]),
            iron: recipe.iron,
            core,
            table,
        }
    }

    /// Solved by `cosmos_rock::world`.
    fn from_tables(recipe: &Recipe) -> Vec<Layer> {
        let layers = |core: Option<f64>| -> Vec<solved::Layer<'static>> {
            [Made::Ice, Made::Rock, Made::Iron]
                .into_iter()
                .filter(|m| recipe.share(*m) > 0.0)
                .map(|m| solved::Layer {
                    matter: m.matter(),
                    share: recipe.share(m),
                    top: if m == Made::Iron && recipe.iron < 1.0 {
                        core
                    } else {
                        Some(recipe.warm(m))
                    },
                })
                .collect()
        };
        let mass = recipe.mass * EARTH;
        let mut own = solved::World::new(mass, &layers(None), 1e5);
        if recipe.iron > 0.0 && recipe.iron < 1.0 {
            // As hot as the rock above it at first; then as hot as it is to be.
            let last = own.places.last().map_or(0, |p| p.layer);
            let above = own.places.iter().rfind(|p| p.layer + 1 == last);
            let hot = above.map_or(2000.0, |p| p.kelvin);
            own = solved::World::new(mass, &layers(Some(CORE * hot)), 1e5);
        }
        let mut all: Vec<Layer> = (own.places.iter().rev())
            .map(|p| {
                [
                    p.r / RADIUS,
                    p.rho / DENSE,
                    p.u / HEAT,
                    p.p / DENSE / HEAT,
                    p.m.max(0.0) / EARTH,
                ]
            })
            .collect();
        if let Some(first) = all.first().copied()
            && first[0] > 0.0
        {
            all.insert(0, [0.0, first[1], first[2], first[3], 0.0]);
        }
        all.dedup_by(|b, a| b[0] <= a[0]);
        all
    }

    /// As warm at the surface as `kelvin`, and nowhere hotter than pressure makes it.
    fn from_tillotson(mass: f64, iron: f64, kelvin: f64) -> Vec<Layer> {
        let (inner, outer) = (Pressed::new(&IRON, kelvin), Pressed::new(&OLIVINE, kelvin));
        let (mut low, mut high) = (1e-4, 1.0);
        for _ in 0..60 {
            let mid = 0.5 * (low + high);
            let out = Self::outwards(&inner, &outer, mid, mass * iron);
            if out.last().is_some_and(|l| l[4] > mass) {
                high = mid;
            } else {
                low = mid;
            }
        }
        Self::outwards(&inner, &outer, 0.5 * (low + high), mass * iron)
    }

    fn outwards(inner: &Pressed, outer: &Pressed, middle: f64, iron: f64) -> Vec<Layer> {
        let (mut r, mut p, mut m) = (0.0, middle, 0.0);
        let h = 2e-4;
        let mut all = vec![];
        let of = |p: f64, m: f64| if m < iron { inner.at(p) } else { outer.at(p) };
        let rate = |r: f64, p: f64, m: f64| {
            let rho = of(p, m).0;
            let g = if r > 0.0 { m / (r * r) } else { 0.0 };
            [-g * rho, 4.0 * PI * r * r * rho]
        };
        while p > 0.0 && r < 5.0 {
            let (rho, u) = of(p, m);
            all.push([r, rho, u, p, m]);
            let a = rate(r, p, m);
            let b = rate(r + 0.5 * h, p + 0.5 * h * a[0], m + 0.5 * h * a[1]);
            p += h * b[0];
            m += h * b[1];
            r += h;
        }
        all
    }

    /// The speed at which something just gets away from its surface.
    pub fn escape(&self) -> f64 {
        (2.0 * self.mass / self.radius).sqrt()
    }

    /// The largest part of the speed at which it would fly apart that it may turn with.
    pub const FASTEST: f64 = 0.6;

    /// How fast it turns, never faster than it can bear.
    pub fn spin(&self) -> f64 {
        let most = self.fastest();
        self.recipe.spin().clamp(-most, most)
    }

    /// How much wider it is at its equator than at its poles if it turns so fast, over its
    /// radius: between a ball that is dense in the middle and one that is the same everywhere.
    fn flat(&self, spin: f64) -> f64 {
        0.9 * spin * spin * self.radius.powi(3) / self.mass
    }

    /// Its angular momentum if it turns so fast.
    pub fn turn_of(&self, spin: f64) -> f64 {
        let shells = self.table.windows(2).map(|w| {
            let ([r, .., m], [q, .., n]) = (w[0], w[1]);
            (n - m) * 0.5 * (r * r + q * q)
        });
        let wider = 1.0 + self.flat(spin) / 3.0;
        2.0 / 3.0 * shells.sum::<f64>() * wider * wider * spin
    }

    /// How fast it turns with this angular momentum: no faster than it can bear.
    pub fn spin_with(&self, turn: f64) -> f64 {
        let (mut low, mut high) = (0.0, self.fastest());
        if self.turn_of(high) <= turn {
            return high;
        }
        for _ in 0..60 {
            let mid = 0.5 * (low + high);
            match self.turn_of(mid) < turn {
                true => low = mid,
                false => high = mid,
            }
        }
        0.5 * (low + high)
    }

    fn fastest(&self) -> f64 {
        Self::FASTEST * (self.mass / self.radius.powi(3)).sqrt()
    }

    /// The masses between which a material lies.
    pub fn between(&self, m: Made) -> (f64, f64) {
        let iron = self.mass * self.recipe.iron;
        let rock = iron + self.mass * self.recipe.share(Made::Rock);
        match m {
            Made::Iron => (0.0, iron),
            Made::Rock => (iron, rock),
            Made::Ice => (rock, self.mass),
        }
    }

    /// What is there at this radius.
    pub fn at(&self, r: f64) -> Layer {
        let k = self
            .table
            .partition_point(|l| l[0] < r)
            .clamp(1, self.table.len() - 1);
        let (a, b) = (self.table[k - 1], self.table[k]);
        let f = ((r - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0);
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * f)
    }

    /// The heat that a material has in it where it is so dense.
    pub fn heat(&self, m: Made, rho: f64) -> f64 {
        let (from, to) = self.between(m);
        let slack = 1e-9 * self.mass;
        let a = self.table.partition_point(|l| l[4] <= from + slack);
        let b = self.table.partition_point(|l| l[4] < to - slack);
        let own = &self.table[a.min(b.saturating_sub(2))..b.max(2)];
        // Outwards it gets thinner.
        let k = own.partition_point(|l| l[1] > rho).clamp(1, own.len() - 1);
        let (p, q) = (own[k - 1], own[k]);
        let f = ((rho - p[1]) / (q[1] - p[1]).min(-1e-12)).clamp(0.0, 1.0);
        p[2] + (q[2] - p[2]) * f
    }

    /// The radius within which so much mass lies.
    fn holding(&self, m: f64) -> f64 {
        let k = self
            .table
            .partition_point(|l| l[4] < m)
            .clamp(1, self.table.len() - 1);
        let (a, b) = (self.table[k - 1], self.table[k]);
        let f = ((m - a[4]) / (b[4] - a[4])).clamp(0.0, 1.0);
        let f = if k == 1 { f.cbrt() } else { f };
        a[0] + (b[0] - a[0]) * f
    }

    /// Pieces of iron, of rock and of ice, `one` the mass of a piece of rock. They lie in
    /// shells, evenly spread over each, and still have to come to rest. A world that turns
    /// is flattened already.
    pub fn pieces(&self, one: f64, eta: f64, seed: u64) -> [Vec<Piece>; 3] {
        let mut dice = Dice(seed);
        let spin = self.spin();
        let flat = self.flat(spin);
        let squeezed = DVec3::new(1.0 + flat / 3.0, 1.0 + flat / 3.0, 1.0 - 2.0 * flat / 3.0);
        Made::ALL.map(|made| {
            let (from, to) = self.between(made);
            let each = one * self.stuff.ratio(made);
            let many = ((to - from) / each).round();
            if many < 1.0 {
                return vec![];
            }
            let each = (to - from) / many;
            // How thick a shell is that is as thick as its pieces are apart.
            let thick = |m: f64| {
                let l = self.at(self.holding(m));
                (each / l[1]).cbrt()
            };
            let mut edges = vec![from];
            let mut m = from;
            while m < to {
                let r = self.holding(m);
                let t = thick(m);
                let next = self.at((r + thick(m.min(to))).min(self.radius));
                let mut end = next[4];
                if r + 1.5 * t > self.holding(to) {
                    end = to;
                }
                // A whole number of pieces.
                end = from + ((end - from) / each).round().max(1.0) * each;
                m = end.max(m + each).min(to);
                if to - m < 0.5 * each {
                    m = to;
                }
                edges.push(m);
            }
            let mut all = vec![];
            for e in edges.windows(2) {
                let some = ((e[1] - e[0]) / each).round() as usize;
                let r = self.holding(0.5 * (e[0] + e[1]));
                let l = self.at(r);
                let turn = dice.turn();
                for k in 0..some {
                    let z = 1.0 - (2.0 * k as f64 + 1.0) / some as f64;
                    let round = k as f64 * PI * (3.0 - 5f64.sqrt());
                    let out = (1.0 - z * z).max(0.0).sqrt();
                    let x = turn * DVec3::new(out * round.cos(), out * round.sin(), z);
                    let x = x * r * squeezed;
                    all.push(Piece {
                        x,
                        v: DVec3::Z.cross(x) * spin,
                        u: l[2],
                        h: eta * (each / l[1]).cbrt(),
                    });
                }
            }
            all
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub x: DVec3,
    pub v: DVec3,
    /// Its heat.
    pub u: f64,
    pub h: f64,
}

impl Piece {
    pub fn on_card(&self) -> (Vec4, Vec4) {
        (
            self.x.as_vec3().extend(self.h as f32),
            self.v.as_vec3().extend(self.u as f32),
        )
    }

    pub fn from_card(place: Vec4, speed: Vec4) -> Self {
        let wide = |v: Vec4| Vec3::new(v.x, v.y, v.z).as_dvec3();
        Self {
            x: wide(place),
            v: wide(speed),
            u: f64::from(speed.w),
            h: f64::from(place.w),
        }
    }
}

/// Numbers that look like chance and are the same every time (`SplitMix64`).
pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) as f64 / u64::MAX as f64
    }

    /// Any turn, all alike.
    fn turn(&mut self) -> DQuat {
        let (a, b, c) = (self.roll(), self.roll() * 2.0 * PI, self.roll() * 2.0 * PI);
        let (p, q) = ((1.0 - a).sqrt(), a.sqrt());
        DQuat::from_xyzw(p * b.sin(), p * b.cos(), q * c.sin(), q * c.cos()).normalize()
    }
}
