//! Two worlds on their way to meet, and their pieces.

use crate::stuff::{Made, Stuff};
use crate::world::{Piece, Recipe, World};
use cosmos_gas::card::Card;
use cosmos_gas::gas::{Gas, Law, Now, Pieces, Two};
use glam::{DMat3, DQuat, DVec3, Vec3, Vec4};

/// How two worlds meet. The larger one is called the Earth here and the other Theia.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Case {
    pub worlds: [Recipe; 2],
    /// The angle between their way and the line of their middles when they touch, in
    /// degrees: 0 is head-on. Below 0 the other side is hit.
    pub angle: f64,
    /// How fast they are then, over the speed with which they would have fallen together
    /// from far away.
    pub speed: f64,
    /// It begins so many units of time before they touch, but not farther apart than so
    /// many times the distance at which they do.
    pub before: f64,
    pub apart: f64,
}

/// The share of iron in both worlds of the classic crash, by mass.
pub const IRON: f64 = 0.3;

/// The blow that may have made the Moon: masses, angle and speed of the first case of
/// Kegerreis et al. 2022. It has the angular momentum of the runs with b = 0.73 of Canup
/// 2004, to 1%.
pub const CLASSIC: Case = Case {
    worlds: [Recipe::new(0.887, IRON, 0.0), Recipe::new(0.133, IRON, 0.0)],
    angle: 45.0,
    speed: 1.0,
    before: 5.0,
    apart: 100.0,
};

pub const HEAD_ON: Case = Case {
    angle: 0.0,
    ..CLASSIC
};

/// The smaller world gets away.
pub const GRAZING: Case = Case {
    angle: 56.0,
    speed: 1.25,
    ..CLASSIC
};

/// How wide a piece of the crust is, given the mass of a piece of rock: the lengths of the
/// laws go with it.
pub fn width(one: f64) -> f64 {
    (one / 0.182).cbrt()
}

/// Some pieces in the order the card wants them: all iron, then all rock, then all ice.
#[derive(Clone, Default)]
pub struct Heap {
    pub pieces: Vec<Piece>,
    /// So many are iron, and the ice begins at this number.
    pub iron: usize,
    pub ice: usize,
    /// The mass of a piece of rock.
    pub one: f64,
    /// Whether each came with the smaller world.
    pub theia: Vec<bool>,
    pub stuff: Stuff,
}

impl Heap {
    pub fn made(&self, i: usize) -> Made {
        if i < self.iron {
            Made::Iron
        } else if i < self.ice {
            Made::Rock
        } else {
            Made::Ice
        }
    }

    pub fn mass(&self, i: usize) -> f64 {
        self.one * self.stuff.ratio(self.made(i))
    }

    pub fn total(&self) -> f64 {
        (0..self.pieces.len()).map(|i| self.mass(i)).sum()
    }

    /// The pieces of a material.
    fn range(&self, m: Made) -> std::ops::Range<usize> {
        match m {
            Made::Iron => 0..self.iron,
            Made::Rock => self.iron..self.ice,
            Made::Ice => self.ice..self.pieces.len(),
        }
    }

    /// One world, still to be calmed.
    pub fn world(world: &World, one: f64, seed: u64) -> Self {
        let [iron, rock, ice] = world.pieces(one, 1.2, seed);
        let (a, b) = (iron.len(), rock.len());
        let pieces = [iron, rock, ice].concat();
        Self {
            iron: a,
            ice: a + b,
            theia: vec![false; pieces.len()],
            pieces,
            one,
            stuff: world.stuff,
        }
    }

    /// The laws for these pieces.
    pub fn law(&self) -> Law {
        let one = width(self.one);
        Law {
            eta: 1.2,
            alpha: 1.0,
            beta: 2.0,
            // Heat only comes from work and friction, not from the piece next to it.
            conduct: 0.0,
            pull: 1.0,
            // With how the weight lies in a box this keeps the angular momentum of a crash
            // to 0.1% (research/notes/gas-true.md).
            theta: 0.5,
            // The finest step is a 4096th of the longest.
            longest: (2.0 * one) as f32,
            // A piece of the crust reaches about 1.25 times `one`.
            softest: (2.0 * one) as f32,
            widest: (8.0 * one) as f32,
            // The switch for friction is not tried enough with rock
            // (research/notes/gas-true.md).
            fade: None,
            rock: Some(Two {
                iron: self.iron as u32,
                ratio: self.stuff.ratio(Made::Iron) as f32,
                fades: true,
                ice: self.ice as u32,
                ice_ratio: self.stuff.ratio(Made::Ice) as f32,
                tables: self.stuff.tables().1,
            }),
            ..Law::default()
        }
    }

    pub fn on_card(&self) -> Pieces {
        let (place, speed) = self.pieces.iter().map(Piece::on_card).unzip();
        Pieces {
            place,
            speed,
            mass: self.one as f32,
        }
    }

    /// The same for a card that has room for more: the rest are pieces that count nowhere.
    pub fn filled(&self, room: usize) -> Pieces {
        let mut own = self.on_card();
        own.place.resize(room, Vec4::new(0.0, 0.0, 0.0, -1.0));
        own.speed.resize(room, Vec4::ZERO);
        own
    }

    pub fn gas(&self, card: &Card) -> Gas {
        self.gas_by(card, self.law())
    }

    pub fn gas_by(&self, card: &Card, law: Law) -> Gas {
        Gas::with_tables(card, &self.on_card(), law, self.stuff.tables().0)
    }

    /// Where the pieces are now.
    pub fn take(&mut self, card: &Card, gas: &Gas) {
        self.take_from(&gas.now(card));
    }

    pub fn take_from(&mut self, now: &Now) {
        let many = self.pieces.len();
        self.pieces = (now.place.iter().zip(&now.speed))
            .take(many)
            .map(|(x, v)| Piece::from_card(*x, *v))
            .collect();
    }

    /// The middle of some pieces, and how fast it goes.
    pub fn middle(&self, which: impl Fn(usize) -> bool) -> (DVec3, DVec3) {
        let (mut x, mut v, mut all) = (DVec3::ZERO, DVec3::ZERO, 0.0);
        for (i, p) in self.pieces.iter().enumerate().filter(|(i, _)| which(*i)) {
            let m = self.mass(i);
            x += p.x * m;
            v += p.v * m;
            all += m;
        }
        (x / all, v / all)
    }

    /// The angular momentum of some pieces around `x`, which goes at `v`.
    pub fn turn(&self, which: impl Iterator<Item = usize>, x: DVec3, v: DVec3) -> DVec3 {
        which.fold(DVec3::ZERO, |sum, i| {
            let p = &self.pieces[i];
            sum + (p.x - x).cross(p.v - v) * self.mass(i)
        })
    }

    /// Turned as a whole around its middle, which is at 0 and at rest, so that it has the
    /// angular momentum `turn`: it goes on turning as it did, and faster or slower as one.
    pub fn turned(&self, by: DQuat, turn: DVec3) -> Self {
        let mut own = self.clone();
        let mut lies = DMat3::ZERO;
        for (i, p) in own.pieces.iter_mut().enumerate() {
            (p.x, p.v) = (by * p.x, by * p.v);
            let x = p.x;
            let across = DMat3::from_cols(x * x.x, x * x.y, x * x.z);
            lies +=
                (DMat3::from_diagonal(DVec3::splat(x.length_squared())) - across) * self.mass(i);
        }
        let has = own.turn(0..own.pieces.len(), DVec3::ZERO, DVec3::ZERO);
        let more = lies.inverse() * (turn - has);
        for p in &mut own.pieces {
            p.v += more.cross(p.x);
        }
        own
    }

    /// Both in one, `other` as the smaller world.
    pub fn with(&self, other: &Self) -> Self {
        let mut own = Self {
            iron: self.iron + other.iron,
            ice: self.ice + other.ice,
            one: self.one,
            stuff: self.stuff,
            ..Self::default()
        };
        for m in Made::ALL {
            for (part, theia) in [(self, false), (other, true)] {
                let some = &part.pieces[part.range(m)];
                own.pieces.extend_from_slice(some);
                own.theia.extend(std::iter::repeat_n(theia, some.len()));
            }
        }
        own
    }

    /// The number of the first iron, rock and ice that the smaller world has. In each material
    /// those of the larger one come first.
    pub fn first_of_theia(&self) -> [u32; 3] {
        Made::ALL.map(|m| {
            let mut all = self.range(m);
            let end = all.end;
            all.find(|&i| self.theia[i]).unwrap_or(end) as u32
        })
    }

    /// The two worlds of `with` again.
    pub fn split(&self) -> [Self; 2] {
        [false, true].map(|theia| {
            let of = |m: Made| {
                let some = self.range(m).filter(|&i| self.theia[i] == theia);
                some.map(|i| self.pieces[i]).collect::<Vec<_>>()
            };
            let [a, b, c] = Made::ALL.map(of);
            let (iron, ice) = (a.len(), a.len() + b.len());
            let pieces = [a, b, c].concat();
            Self {
                theia: vec![false; pieces.len()],
                pieces,
                iron,
                ice,
                one: self.one,
                stuff: self.stuff,
            }
        })
    }

    pub fn moved(&self, x: DVec3, v: DVec3) -> Self {
        let mut own = self.clone();
        for p in &mut own.pieces {
            p.x += x;
            p.v += v;
        }
        own
    }

    /// With its middle at 0 and at rest.
    fn centred(&self) -> Self {
        let (x, v) = self.middle(|_| true);
        self.moved(-x, -v)
    }
}

/// Both worlds of a case at rest, about `many` pieces in all.
#[derive(Clone)]
pub struct Worlds {
    pub earth: World,
    pub theia: World,
    pub heaps: [Heap; 2],
    /// While they come to rest the two lie at x = -rest and x = rest, too far to feel each
    /// other.
    pub rest: f64,
}

/// Where worlds as large as the Earth come to rest ([`Worlds::rest`]).
pub const REST: f64 = 40.0;

/// How far from 0 two worlds come to rest that touch at this distance. Small ones lie nearer:
/// a place on the card has 24 bits, so at 40 it changes in steps of 24 m, and in a moon of a
/// hundred km that is more than its pieces move in a step of time
/// (`research/notes/strength.md`). At ten times the touch the pull of the other is a
/// thousandth of the own and less.
fn rest(touch: f64) -> f64 {
    if touch < 1.0 { 10.0 * touch } else { REST }
}

impl Worlds {
    pub fn new(case: &Case, many: usize) -> Self {
        Self::of(&case.worlds, many, Stuff::default())
    }

    pub fn of(recipes: &[Recipe; 2], many: usize, stuff: Stuff) -> Self {
        let [earth, theia] = std::thread::scope(|s| {
            recipes
                .each_ref()
                .map(|r| s.spawn(move || World::new(r, stuff)))
                .map(|t| t.join().expect("a world"))
        });
        // As many pieces as if all were rock.
        let each: f64 = recipes
            .iter()
            .map(|r| {
                let of = |m: Made| r.share(m) / stuff.ratio(m);
                r.mass * Made::ALL.map(of).iter().sum::<f64>()
            })
            .sum();
        let one = each / many as f64;
        let heaps = [Heap::world(&earth, one, 1), Heap::world(&theia, one, 2)];
        let rest = rest(earth.radius + theia.radius);
        Self {
            earth,
            theia,
            heaps,
            rest,
        }
    }

    pub fn pieces(&self) -> usize {
        self.heaps[0].pieces.len() + self.heaps[1].pieces.len()
    }

    /// Side by side, to come to rest.
    pub fn aside(&self) -> Heap {
        let [a, b] = &self.heaps;
        let far = DVec3::X * self.rest;
        a.moved(-far, DVec3::ZERO).with(&b.moved(far, DVec3::ZERO))
    }

    /// The laws while they do: speeds fade away, but for that with which a world turns.
    pub fn calming(&self, law: Law) -> Law {
        Law {
            calm: 1.0,
            turn: Vec3::new(
                self.rest as f32,
                self.earth.spin() as f32,
                self.theia.spin() as f32,
            ),
            ..law
        }
    }

    /// Every piece as warm as its place in its world says: what the coming to rest has
    /// heated is forgotten. `aside` is as [`Self::aside`], and `now` its pieces.
    pub fn cooled(&self, aside: &mut Heap, now: &Now) {
        aside.take_from(now);
        for i in 0..aside.pieces.len() {
            let made = aside.made(i);
            let world = if aside.theia[i] {
                &self.theia
            } else {
                &self.earth
            };
            let rho = f64::from(now.dense[i].x) * aside.stuff.ratio(made);
            aside.pieces[i].u = world.heat(made, rho);
        }
    }

    /// The two from where they came to rest.
    pub fn rested(&mut self, aside: &Heap) {
        self.heaps = aside.split().map(|h| h.centred());
    }

    /// Lets both come to rest: slowed down for `long` units of time, and then for a
    /// quarter as long free.
    pub fn calm(&mut self, card: &Card, long: f64) {
        let mut heap = self.aside();
        // No work of more than half a second for the card at once: after two, Windows takes
        // the card away.
        let each = (3_200_000 / heap.pieces.len().max(1)).clamp(2, 32) as u32;
        let own = heap.law();
        let mut gas = heap.gas_by(card, self.calming(own));
        gas.until(card, 0.7 * long, each);
        self.cooled(&mut heap, &gas.now(card));
        gas.fill(card, &heap.on_card());
        gas.until(card, 0.3 * long, each);
        self.cooled(&mut heap, &gas.now(card));
        gas.set(&card.queue, own);
        gas.fill(card, &heap.on_card());
        gas.until(card, 0.25 * long, each);
        heap.take(card, &gas);
        self.rested(&heap);
    }

    /// How far apart the middles are when they touch.
    pub fn touch(&self) -> f64 {
        self.earth.radius + self.theia.radius
    }

    /// The speed with which they would meet if they fell together from far away.
    pub fn falling(&self) -> f64 {
        (2.0 * (self.earth.mass + self.theia.mass) / self.touch()).sqrt()
    }

    /// Both on their way, and how long until they touch. The middle of all is at 0 and at
    /// rest, and they turn around the z axis.
    pub fn meet(&self, case: &Case) -> (Heap, f64) {
        let way = self.way(case);
        let [(p, v), (q, w)] = self.start(&way);
        let [a, b] = &self.heaps;
        (a.moved(p, v).with(&b.moved(q, w)), way.before)
    }

    /// Where both begin, and how fast.
    pub fn start(&self, way: &Way) -> [(DVec3, DVec3); 2] {
        let (m, n) = (self.earth.mass, self.theia.mass);
        let (p, q) = (n / (m + n), m / (m + n));
        [(-way.x * p, -way.v * p), (way.x * q, way.v * q)]
    }

    pub fn way(&self, case: &Case) -> Way {
        way(case, self.earth.mass + self.theia.mass, self.touch())
    }
}

/// From the larger world to the other at the beginning, and how fast that changes.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub x: DVec3,
    pub v: DVec3,
    /// Units of time until they touch.
    pub before: f64,
}

/// They fall as two points of the mass `all` until they touch at the distance `touch`.
pub fn way(case: &Case, all: f64, touch: f64) -> Way {
    let fast = case.speed * (2.0 * all / touch).sqrt();
    let (s, c) = case.angle.to_radians().sin_cos();
    let mut x = DVec3::new(touch, 0.0, 0.0);
    // Backwards.
    let mut v = -DVec3::new(-c, s, 0.0) * fast;
    let pull = |x: DVec3| -x * (all / x.length().powi(3));
    let h = 2.5e-4 * (touch.powi(3) / all).sqrt();
    let mut before = 0.0;
    // Slower than a fall from far away they cannot have come from far away.
    while before < case.before
        && x.length() < case.apart * touch
        && (x.dot(v) > 0.0 || before == 0.0)
    {
        v += pull(x) * (0.5 * h);
        x += v * h;
        v += pull(x) * (0.5 * h);
        before += h;
    }
    Way { x, v: -v, before }
}
