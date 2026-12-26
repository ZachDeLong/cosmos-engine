//! Runs to start from (ADR-040). Each is inspired by something real and says
//! how it differs. A Cassini Division and shepherd moons are missing on
//! purpose: without collisions this model gets both wrong
//! (docs/SEVERAL-MOONS.md).

use cosmos_core::Vec3;
use cosmos_core::run4::MoonState;
use cosmos_core::scenario::RingKind;
use cosmos_reference::moons::Moon;

/// A moon thrown by the preset itself, once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Throw {
    pub tick: u64,
    pub id: u32,
    /// Share of its speed to add along its path.
    pub forward: f64,
}

pub struct Preset {
    pub name: &'static str,
    /// What to look for, and what is not like the real thing.
    pub note: &'static str,
    /// Mass, orbit radius and place in turns of each moon. Empty: the ring's
    /// own moon, as a run has always started.
    moons: &'static [(f64, f64, f64)],
    pub throw: Option<Throw>,
    /// Starting speed in moon periods per second.
    pub speed: f64,
    /// Turn the view with the first moon.
    pub follow: bool,
    /// Which ring it is.
    pub kind: RingKind,
}

/// The ring at Saturn (`door.rs`), a place in [`PRESETS`]. It begins with no moon.
pub const SATURN: usize = 5;

/// The first is the ring as it starts without a choice.
pub const PRESETS: [Preset; 6] = [
    Preset {
        name: "One moon outside the ring",
        note: "",
        moons: &[],
        throw: None,
        speed: 1.0 / crate::pace::ROUND,
        follow: false,
        kind: RingKind::Standard,
    },
    Preset {
        name: "Two moons sharing an orbit",
        note: "Inspired by Janus and Epimetheus, which swap orbits every four years. Watch \
               the orbit radii: about every 60 periods the moons approach each other, swap \
               and part again. The view turns with moon 1. These moons are about 3,000 times \
               heavier than the real ones, and those are not inside a ring.",
        // The first is at the front of the starting view.
        moons: &[(1e-5, 0.7, 0.9), (3e-6, 0.7035, 0.4)],
        throw: None,
        speed: 5.0,
        follow: true,
        kind: RingKind::Standard,
    },
    Preset {
        name: "A moon inside the ring",
        note: "Inspired by Pan, which keeps a gap open in Saturn's rings. This moon is about \
               a million times heavier. Real gaps have sharp edges because ring particles \
               collide; here they do not, so the edges stay soft.",
        moons: &[(1e-5, 0.7, 0.0)],
        throw: None,
        speed: 5.0,
        follow: false,
        kind: RingKind::Standard,
    },
    Preset {
        name: "Five moons in one ring",
        note: "Light and heavy moons, each with its own wake. The heavier the moon, the wider \
               the lane it stirs up.",
        moons: &[
            (3e-6, 0.55, 0.0),
            (1e-5, 0.62, 0.35),
            (2e-6, 0.70, 0.7),
            (5e-6, 0.78, 0.1),
            (1e-6, 0.86, 0.5),
        ],
        throw: None,
        speed: 2.0,
        follow: false,
        kind: RingKind::Standard,
    },
    Preset {
        name: "A moon thrown through a gap",
        note: "The inner moon stirs up a gap. After 40 periods the outer one is thrown in and \
               crosses it twice on every turn. Change a moon before then and it stays where \
               it is.",
        moons: &[(1e-5, 0.7, 0.0), (1e-5, 1.0, 0.4)],
        // 40 periods of 39.2 steps. Its orbit then reaches in to 0.6.
        throw: Some(Throw {
            tick: 1569,
            id: 1,
            forward: -0.134,
        }),
        speed: 5.0,
        follow: false,
        kind: RingKind::Standard,
    },
    Preset {
        name: "Saturn's ring",
        note: "",
        moons: &[],
        throw: None,
        speed: 1.0 / crate::pace::ROUND,
        follow: false,
        kind: RingKind::Saturn,
    },
];

impl Preset {
    /// The moons it starts with instead of the ring's own, if it does.
    pub fn moons(&self) -> Option<Vec<MoonState>> {
        let one = |(k, &(gm, d, turn)): (usize, &(f64, f64, f64))| {
            let (s, c) = (turn * std::f64::consts::TAU).sin_cos();
            let r = Vec3::new(d * c, d * s, 0.0);
            let planet = cosmos_core::scenario::RING_PLANET_MASS;
            Moon::circular(k as u32, gm, r, planet).state()
        };
        let list = self.moons.iter().enumerate().map(one).collect();
        (!self.moons.is_empty() || self.kind == RingKind::Saturn).then_some(list)
    }
}

/// Which preset a run file names, or the first with a ring of this kind.
pub fn named(kind: RingKind, name: &str) -> usize {
    let same = |p: &Preset| p.kind == kind && p.name == name;
    let first = |p: &Preset| p.kind == kind;
    let place = |of: &dyn Fn(&Preset) -> bool| PRESETS.iter().position(of);
    place(&same).or_else(|| place(&first)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_core::replay::Header;
    use cosmos_reference::moons::Moons;

    /// Every preset lasts 300 periods without a moon ending or leaving the
    /// orbits a throw may reach, and the two on one orbit keep swapping.
    #[test]
    fn presets_do_what_they_say() {
        let dt = Header::ring(1, 1).unwrap().dt;
        let steps = (300.0 * std::f64::consts::TAU / dt) as u64;
        for p in &PRESETS {
            let Some(start) = p.moons() else { continue };
            let mut m = Moons::new(1.0, dt, start.iter().map(Moon::from).collect());
            let (mut inner, mut swaps) = (None, 0);
            for tick in 0..steps {
                if let Some(t) = p.throw.filter(|t| t.tick == tick) {
                    let one = &mut m.list[t.id as usize];
                    one.v = one.v * (1.0 + t.forward);
                }
                assert!(m.step().is_empty(), "{} at {tick}", p.name);
                for one in &m.list {
                    let (a, e) = one.orbit(1.0).unwrap();
                    let (near, far) = (a * (1.0 - e), a * (1.0 + e));
                    assert!(near > 0.45 && far < 1.05, "{}: {near} {far}", p.name);
                }
                if tick % 200 == 0 && p.follow {
                    let a = |k: usize| m.list[k].orbit(1.0).unwrap().0;
                    let now = Some(a(0) < a(1));
                    swaps += (inner.is_some() && now != inner) as u32;
                    inner = now;
                }
            }
            println!("{}: {swaps} swaps", p.name);
            assert_eq!(p.follow, swaps >= 4);
            assert_eq!(
                named(p.kind, p.name),
                PRESETS.iter().position(|q| q.name == p.name).unwrap()
            );
        }
    }
}
