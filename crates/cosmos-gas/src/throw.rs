//! A star that is thrown at a black hole. Lengths and times are in units of the
//! hole's mass: GM/c^2 and GM/c^3.

use crate::card::Card;
use crate::double::law::{fall, kept};
use crate::gas::{Gas, Law, Pieces, TICKS};
use crate::pace::Pace;
use crate::star::{Star, outermost};
use glam::{DQuat, DVec3, Vec4};

/// GM/c^2 of the Sun in km, and GM/c^3 in seconds.
pub const KM: f64 = 1.476_625;
pub const SECONDS: f64 = 4.925_49e-6;
const SUN_KM: f64 = 695_700.0;

/// `Law::ease`. What falls freely has the speed sqrt(2GM/r) and turns or slows down on a way
/// of about r, so neighbours in a smooth stream differ by up to sqrt(2) sqrt(GM/r^3) of their
/// distance.
const EASE: f32 = std::f32::consts::SQRT_2;

/// A star and the way it comes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Throw {
    pub name: &'static str,
    /// Masses in Suns, and the star's radius in km.
    pub hole: f64,
    pub star: f64,
    pub km: f64,
    /// How near the hole its way leads, and how far out (`f64::INFINITY`: it comes
    /// from far away and does not come back).
    pub near: f64,
    pub far: f64,
    /// Where it is at first.
    pub from: f64,
    /// Nearer than this a piece is gone.
    pub eaten: f64,
    /// 1 for Einstein's pull, 0 for Newton's.
    pub einstein: f64,
}

impl Throw {
    /// Bonnerot et al. 2016, run RA5e.8: a star like the Sun, a million Suns, five
    /// times deeper than the tide needs, on an oval of eccentricity 0.8.
    pub fn bonnerot() -> Self {
        let tide = SUN_KM / (KM * 1e6) * 100.0;
        let near = tide / 5.0;
        Self {
            name: "the Sun at a million Suns",
            hole: 1e6,
            star: 1.0,
            km: SUN_KM,
            near,
            far: 9.0 * near,
            from: 9.0 * near,
            eaten: 6.0,
            einstein: 1.0,
        }
    }

    /// Guillochon and Ramirez-Ruiz 2013: the same star on a parabola at the edge of the
    /// tide.
    pub fn parabola() -> Self {
        let tide = SUN_KM / (KM * 1e6) * 100.0;
        Self {
            name: "the Sun past a million Suns",
            near: tide,
            far: f64::INFINITY,
            from: 4.0 * tide,
            ..Self::bonnerot()
        }
    }

    /// The case that is shown: a white dwarf of 0.6 Suns (its radius after Nauenberg
    /// 1972) at a hole of 10,000.
    pub fn dwarf() -> Self {
        Self {
            name: "a white dwarf at 10,000 Suns",
            hole: 1e4,
            star: 0.6,
            km: 8750.0,
            near: 9.5,
            far: 90.0,
            from: 60.0,
            eaten: 4.0,
            einstein: 1.0,
        }
    }

    pub fn radius(&self) -> f64 {
        self.km / (KM * self.hole)
    }

    pub fn mass(&self) -> f64 {
        self.star / self.hole
    }

    /// How near the hole the star is torn.
    pub fn tide(&self) -> f64 {
        self.radius() * self.mass().powf(-1.0 / 3.0)
    }

    /// The time in which a sound crosses the star.
    pub fn own_time(&self) -> f64 {
        (self.radius().powi(3) / self.mass()).sqrt()
    }

    /// One round of the star's way, if it stayed in one piece, from its half axis.
    pub fn period(&self) -> f64 {
        std::f64::consts::TAU * (0.5 * (self.near + self.far)).powf(1.5)
    }

    /// Place and speed of its middle at first. It goes around in the plane z = 0, to
    /// the left as seen from above.
    pub fn start(&self) -> (DVec3, DVec3) {
        let g = self.einstein;
        let own = |r: f64| (r - 2.0 * g) / (2.0 * r.powi(3));
        // Energy and angular momentum (`law::kept`).
        let (e, l2) = if self.far.is_finite() {
            let round = outermost(self.near, self.far, g);
            let l = self.far * round * self.far / (self.far - 2.0 * g);
            (l * l * own(self.far) - 1.0 / self.far, l * l)
        } else {
            (0.0, 1.0 / (self.near * own(self.near)))
        };
        let r = self.from;
        let f = r / (r - 2.0 * g);
        let round = l2.sqrt() / (r * f);
        let out2 = 2.0 * (e + 1.0 / r - l2 * own(r)) / (f * f);
        (
            DVec3::new(r, 0.0, 0.0),
            DVec3::new(-out2.max(0.0).sqrt(), round, 0.0),
        )
    }

    /// Place and speed of its middle after so much time, if it stayed in one piece.
    pub fn middle(&self, time: f64) -> (DVec3, DVec3) {
        const STEP: f64 = 0.05;
        let (mut x, mut v) = self.start();
        for _ in 0..(time / STEP) as usize {
            (x, v) = fall(x, v, STEP, self.einstein);
        }
        fall(x, v, time % STEP, self.einstein)
    }

    /// When its middle first comes so near that the star is torn.
    pub fn torn_at(&self) -> f64 {
        const STEP: f64 = 0.5;
        let (mut x, mut v) = self.start();
        let mut time = 0.0;
        while x.length() > self.tide() && time < 1e5 {
            (x, v) = fall(x, v, STEP, self.einstein);
            time += STEP;
        }
        time
    }

    /// A star of about so many pieces at rest, at the middle.
    pub fn calm(&self, card: &Card, many: usize) -> Pieces {
        self.calm_by(card, many, |gas, until| {
            // A million pieces take so long that the driver would give up on the card.
            gas.until(card, until, if many > 300_000 { 2 } else { 16 });
        })
    }

    /// The same beside pictures of something else: about so many milliseconds of the card at
    /// once, also in the middle of a round. `between` two of those is told how much is done.
    pub fn calm_beside(&self, card: &Card, many: usize, ms: f64, between: impl Fn(f64)) -> Pieces {
        self.calm_by(card, many, |gas, until| {
            let mut pace = Pace::new(card, ms);
            // There is no picture, and it need not be sure to keep to its time.
            (pace.picture, pace.spare, pace.waits) = (0.0, 0.0, true);
            let ticks = until / f64::from(gas.law.longest) * f64::from(TICKS);
            while f64::from(pace.ticks) < ticks {
                let mut encoder = pace.begin(card);
                pace.gas(card, &mut encoder, gas, Some(f64::INFINITY));
                pace.end(card, encoder, gas);
                between(f64::from(pace.ticks) / ticks);
            }
        })
    }

    fn calm_by(&self, card: &Card, many: usize, go: impl FnOnce(&Gas, f64)) -> Pieces {
        let pieces = Star::new().pieces(many, self.mass(), self.radius(), 1.2);
        let own = self.own_time();
        let law = Law {
            pull: 1.0,
            longest: (0.04 * own) as f32,
            calm: (2.0 / own) as f32,
            ..Default::default()
        };
        let gas = Gas::new(card, &pieces, law);
        go(&gas, 6.0 * own);
        let now = gas.now(card);
        let (x, _) = now.middle();
        Pieces {
            place: now
                .place
                .iter()
                .map(|p| (p.truncate() - x).extend(p.w))
                .collect(),
            speed: pieces.speed,
            mass: pieces.mass,
        }
    }

    /// The calm star at the beginning of its way.
    pub fn placed(&self, calm: &Pieces) -> Pieces {
        let (x, v) = self.start();
        Pieces {
            place: calm
                .place
                .iter()
                .map(|p| *p + x.as_vec3().extend(0.0))
                .collect(),
            speed: calm
                .speed
                .iter()
                .map(|s| v.as_vec3().extend(s.w))
                .collect::<Vec<Vec4>>(),
            mass: calm.mass,
        }
    }

    /// The laws while it falls. The longest step may be longer when all is torn.
    pub fn law(&self) -> Law {
        Law {
            hole: true,
            eaten: self.eaten as f32,
            einstein: self.einstein as f32,
            pull: 1.0,
            longest: (0.04 * self.own_time()).min(2.0) as f32,
            widest: 20.0,
            ease: EASE,
            own_steps: true,
            ..Default::default()
        }
    }

    /// From then on the gas's own weight no longer counts: when the gas that is bound most is
    /// back at the hole, as Bonnerot et al. 2016 have it. Until then it holds the stream together
    /// across its way (research/notes/star-stream.md); from there on the tide and what gas does to
    /// gas are far stronger. On a parabola it always counts, because there the last bit of it
    /// decides when the gas comes back.
    pub fn weightless(&self) -> f64 {
        if !self.far.is_finite() {
            return f64::INFINITY;
        }
        const STEP: f64 = 0.1;
        // When the star's middle is nearest, and then farthest.
        let (mut x, mut v) = self.start();
        let mut time = 0.0;
        let turns = [1.0, -1.0].map(|way| {
            // From its farthest point it first has to set out.
            while x.dot(v) * way < 0.0 || time < STEP {
                (x, v) = fall(x, v, STEP, self.einstein);
                time += STEP;
            }
            time
        });
        let round = 2.0 * (turns[1] - turns[0]);
        // The hole's pull on one side of the star differs by so much from that on its middle, and
        // what is bound that much more goes around sooner. 1.4: as the show's star was measured.
        let own = -kept(x, v, self.einstein).0;
        let more = 1.4 * self.radius() / self.tide().powi(2);
        turns[0] + round * (own / (own + more)).powf(1.5)
    }

    /// The entropy of the star's gas before anything has happened to it.
    pub fn entropy(&self) -> f64 {
        Star::new().entropy * self.mass().cbrt() * self.radius()
    }
}

/// The laws and numbers that a [`Record`] was made with. It goes up when the same throw would
/// become something else.
pub const LAWS: u32 = 3;

/// What is kept of a throw: how it began, to the bit, and what had become of it when it was
/// last counted. The cloud itself comes out a little different each time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Record {
    pub throw: Throw,
    /// From the axes of its way (`Throw::start`) to those of the place where it was thrown.
    pub turn: DQuat,
    pub pieces: u32,
    pub laws: u32,
    pub shares: Option<Shares>,
}

/// Shares of the star at a moment, in GM/c^3 since the throw.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shares {
    pub time: f64,
    pub eaten: f64,
    /// Not eaten, and too slow to get away.
    pub bound: f64,
}

impl Shares {
    /// Gets away for good.
    pub fn gone(&self) -> f64 {
        (1.0 - self.eaten - self.bound).max(0.0)
    }
}

/// Ticks of the clock in the longest step.
pub const LONGEST: u32 = TICKS;
