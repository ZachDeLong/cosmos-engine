//! Deterministic scenario definitions.
//!
//! Initial conditions use only `+ - * /`, `sqrt` and [`crate::detmath`], so a
//! given seed produces identical bits on every platform. Each scenario states
//! its softening and a characteristic period used to pick timesteps.

use crate::detmath;
use crate::rng::Rng;
use crate::saturn;
use crate::state::{BodyId, ForceModel, Massive, Softening, State, Tracers};
use crate::units::Units;
use crate::vec3::Vec3;

pub const PI: f64 = std::f64::consts::PI;
pub const TAU: f64 = std::f64::consts::TAU;

#[derive(Clone, Debug)]
pub struct Scenario {
    pub name: String,
    pub state: State,
    pub force: ForceModel,
    /// Shortest unperturbed orbital period in the scenario; timesteps are
    /// quoted as steps per this period.
    pub period: f64,
    pub seed: Option<u64>,
}

/// Plan §1 acceptance binary: m1 = m2 = 0.5 at (∓0.5, 0, 0), velocities
/// (0, ∓0.5, 0). Separation 1, period 2π, E = −1/8, Lz = 1/4. Unsoftened.
pub fn circular_binary() -> Scenario {
    let mut massive = Massive::default();
    massive.push(
        BodyId(0),
        0.5,
        Vec3::new(-0.5, 0.0, 0.0),
        Vec3::new(0.0, -0.5, 0.0),
    );
    massive.push(
        BodyId(1),
        0.5,
        Vec3::new(0.5, 0.0, 0.0),
        Vec3::new(0.0, 0.5, 0.0),
    );
    Scenario {
        name: "circular_binary".into(),
        state: State {
            step: 0,
            massive,
            tracers: Tracers::default(),
        },
        force: ForceModel::NEWTON_NBODY,
        period: TAU,
        seed: None,
    }
}

/// Equal-mass binary (m = 0.5 each, total 1), semi-major axis 1, eccentricity
/// `e`, starting at periapsis on the x axis with motion in +y for body 1.
/// Period 2π. Unsoftened.
pub fn eccentric_binary(e: f64) -> Scenario {
    assert!((0.0..1.0).contains(&e), "bound orbit needs 0 ≤ e < 1");
    let total = 1.0;
    let a = 1.0;
    let r_peri = a * (1.0 - e);
    // Vis-viva at periapsis: v² = GM (1 + e) / (a (1 − e)).
    let v_peri = (total * (1.0 + e) / r_peri).sqrt();
    let mut massive = Massive::default();
    massive.push(
        BodyId(0),
        0.5,
        Vec3::new(-0.5 * r_peri, 0.0, 0.0),
        Vec3::new(0.0, -0.5 * v_peri, 0.0),
    );
    massive.push(
        BodyId(1),
        0.5,
        Vec3::new(0.5 * r_peri, 0.0, 0.0),
        Vec3::new(0.0, 0.5 * v_peri, 0.0),
    );
    Scenario {
        name: format!("eccentric_binary_e{e}"),
        state: State {
            step: 0,
            massive,
            tracers: Tracers::default(),
        },
        force: ForceModel::NEWTON_NBODY,
        period: TAU,
        seed: None,
    }
}

/// Uniformly distributed direction on the unit sphere, by rejection from the
/// cube (no trigonometry).
fn unit_vector(rng: &mut Rng) -> Vec3 {
    loop {
        let v = Vec3::new(
            rng.range(-1.0, 1.0),
            rng.range(-1.0, 1.0),
            rng.range(-1.0, 1.0),
        );
        let n2 = v.norm2();
        if n2 > 1e-12 && n2 <= 1.0 {
            return v / n2.sqrt();
        }
    }
}

/// Uniform direction in the xy plane, by rejection from the square.
fn unit_vector_xy(rng: &mut Rng) -> Vec3 {
    let (v, n2) = in_disc(rng);
    v / n2.sqrt()
}

/// A point in the unit disc but its middle, and its squared distance from that.
fn in_disc(rng: &mut Rng) -> (Vec3, f64) {
    loop {
        let v = Vec3::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), 0.0);
        let n2 = v.norm2();
        if n2 > 1e-12 && n2 <= 1.0 {
            return (v, n2);
        }
    }
}

/// Maximum radius kept when sampling the Plummer sphere, in Plummer scale
/// lengths, before conversion to Hénon units. Encloses 99.85% of the mass.
pub const PLUMMER_R_MAX: f64 = 20.0;

/// Equal-mass Plummer sphere (Aarseth, Hénon & Wielen 1974 sampling), total
/// mass 1, in Hénon units (G = M = 1, E = −1/4, virial radius 1), shifted to
/// the centre-of-mass frame. Radii beyond [`PLUMMER_R_MAX`] scale lengths are
/// rejected and redrawn. Intended for force snapshots, not equilibrium claims.
pub fn plummer(n: usize, seed: u64, softening: Softening) -> Scenario {
    assert!(n >= 2);
    let mut rng = Rng::new(seed);
    let m = 1.0 / n as f64;
    // Plummer scale length a = 1 in standard units -> Hénon units.
    let pos_scale = 3.0 * PI / 16.0;
    let vel_scale = (16.0 / (3.0 * PI)).sqrt();

    let mut pos = Vec::with_capacity(n);
    let mut vel = Vec::with_capacity(n);
    while pos.len() < n {
        // Radius from the cumulative mass M(r) = r³ / (1 + r²)^{3/2}:
        // r = 1 / sqrt(X^{-2/3} − 1).
        let x = rng.uniform_open0();
        let c = detmath::cbrt(x);
        let denom = 1.0 / (c * c) - 1.0;
        if denom <= 0.0 {
            continue;
        }
        let r = 1.0 / denom.sqrt();
        if r > PLUMMER_R_MAX {
            continue;
        }
        let p = unit_vector(&mut rng) * r;

        // Speed fraction q = v / v_esc with density g(q) = q² (1 − q²)^{7/2},
        // by von Neumann rejection (max of g ≈ 0.092 < 0.1).
        let q = loop {
            let q = rng.uniform();
            let y = 0.1 * rng.uniform();
            let s = 1.0 - q * q;
            let g = q * q * s * s * s * s.sqrt();
            if y < g {
                break q;
            }
        };
        // v_esc = √2 (1 + r²)^{-1/4}.
        let v_esc = 2.0_f64.sqrt() / (1.0 + r * r).sqrt().sqrt();
        let v = unit_vector(&mut rng) * (q * v_esc);

        pos.push(p * pos_scale);
        vel.push(v * vel_scale);
    }

    // Shift to the centre-of-mass frame (equal masses: plain means, fixed order).
    let mut cp = Vec3::ZERO;
    let mut cv = Vec3::ZERO;
    for i in 0..n {
        cp += pos[i];
        cv += vel[i];
    }
    cp = cp / n as f64;
    cv = cv / n as f64;

    let mut massive = Massive::default();
    for i in 0..n {
        massive.push(BodyId(i as u32), m, pos[i] - cp, vel[i] - cv);
    }
    // Crossing time in Hénon units is 2√2; use it as the characteristic period.
    Scenario {
        name: format!("plummer_n{n}_seed{seed}"),
        state: State {
            step: 0,
            massive,
            tracers: Tracers::default(),
        },
        force: ForceModel {
            units: Units::NBody,
            softening,
        },
        period: 2.0 * 2.0_f64.sqrt(),
        seed: Some(seed),
    }
}

pub const RING_PLANET_MASS: f64 = 1.0;
pub const RING_MOON_MASS: f64 = 1e-5;
pub const RING_MOON_A: f64 = 1.0;
pub const RING_R_MIN: f64 = 0.55;
pub const RING_R_MAX: f64 = 0.85;

/// How the particles of a ring lie at the start. Masses, forces and the ring's own moon
/// are the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RingKind {
    /// Evenly from [`RING_R_MIN`] to [`RING_R_MAX`].
    #[default]
    Standard,
    /// As Cassini measured Saturn's ring ([`crate::saturn`]).
    Saturn,
}

impl RingKind {
    pub const ALL: [Self; 2] = [Self::Standard, Self::Saturn];

    /// Its number in a run file, and that of its generator.
    pub fn number(self) -> u32 {
        match self {
            Self::Standard => 1,
            Self::Saturn => 2,
        }
    }

    /// Where the ring begins and ends.
    pub fn reach(self) -> (f64, f64) {
        match self {
            Self::Standard => (RING_R_MIN, RING_R_MAX),
            Self::Saturn => (saturn::FROM_KM as f64 / saturn::KM, RING_R_MAX),
        }
    }

    /// The distance within which a share `u` of the particles lies.
    fn radius(self, u: f64) -> f64 {
        match self {
            Self::Standard => {
                let r0s = RING_R_MIN * RING_R_MIN;
                let r1s = RING_R_MAX * RING_R_MAX;
                (r0s + (r1s - r0s) * u).sqrt()
            }
            Self::Saturn => saturn::radius(u),
        }
    }
}

/// Plan §3 synthetic ring fixture: planet of mass 1 and a circular moon of
/// mass 10⁻⁵ at separation 1 in their barycentric frame, plus `n_tracers`
/// massless tracers on circular coplanar orbits about the planet with radii in
/// [0.55, 0.85] at uniform surface density. Unsoftened. `with_moon = false`
/// gives the no-moon control with identical tracer initial conditions
/// relative to the planet.
///
/// `period` is the unperturbed orbital period at the inner ring edge.
pub fn ring_fixture(n_tracers: usize, seed: u64, with_moon: bool) -> Scenario {
    ring_fixture_moon(n_tracers, seed, with_moon, RING_MOON_A)
}

/// [`ring_fixture`] with the moon on a circular orbit of radius `moon_a`.
/// Tracers are identical for every `moon_a` (and with the moon off).
pub fn ring_fixture_moon(n_tracers: usize, seed: u64, with_moon: bool, moon_a: f64) -> Scenario {
    ring_of(RingKind::Standard, n_tracers, seed, with_moon, moon_a)
}

/// A ring of this kind with the moon of [`ring_fixture`].
pub fn ring_of_kind(kind: RingKind, n_tracers: usize, seed: u64) -> Scenario {
    ring_of(kind, n_tracers, seed, true, RING_MOON_A)
}

fn ring_of(kind: RingKind, n_tracers: usize, seed: u64, with_moon: bool, moon_a: f64) -> Scenario {
    let mut sc = ring_bodies(kind, n_tracers, seed, with_moon, moon_a);
    let mut rng = Rng::new(seed);
    let planet = (sc.state.massive.pos[0], sc.state.massive.vel[0]);
    // Sized once: growing would briefly need twice the memory at 50M.
    let mut tracers = Tracers {
        id: Vec::with_capacity(n_tracers),
        pos: Vec::with_capacity(n_tracers),
        vel: Vec::with_capacity(n_tracers),
    };
    for k in 0..n_tracers {
        let (pos, vel) = ring_tracer(kind, &mut rng, planet);
        tracers.push(BodyId(2 + k as u32), pos, vel);
    }
    sc.state.tracers = tracers;
    sc
}

/// The next tracer of a ring about `planet` (its position and velocity).
pub(crate) fn ring_tracer(kind: RingKind, rng: &mut Rng, planet: (Vec3, Vec3)) -> (Vec3, Vec3) {
    let r = kind.radius(rng.uniform());
    let u = unit_vector_xy(rng);
    let tangent = Vec3::new(-u.y, u.x, 0.0);
    let v = (RING_PLANET_MASS / r).sqrt();
    (planet.0 + u * r, planet.1 + tangent * v)
}

/// Pass over the random numbers of one tracer.
pub(crate) fn skip_tracer(rng: &mut Rng) {
    rng.next_u64();
    in_disc(rng);
}

/// [`ring_fixture_moon`] before it has its tracers.
pub(crate) fn ring_bodies(
    kind: RingKind,
    n_tracers: usize,
    seed: u64,
    with_moon: bool,
    moon_a: f64,
) -> Scenario {
    let mp = RING_PLANET_MASS;
    let mm = RING_MOON_MASS;
    let mut massive = Massive::default();
    if with_moon {
        let total = mp + mm;
        // Relative circular speed about the common centre.
        let v_rel = (total / moon_a).sqrt();
        let fp = mm / total;
        let fm = mp / total;
        let pp = Vec3::new(-fp * moon_a, 0.0, 0.0);
        let pv = Vec3::new(0.0, -fp * v_rel, 0.0);
        massive.push(BodyId(0), mp, pp, pv);
        massive.push(
            BodyId(1),
            mm,
            Vec3::new(fm * moon_a, 0.0, 0.0),
            Vec3::new(0.0, fm * v_rel, 0.0),
        );
    } else {
        massive.push(BodyId(0), mp, Vec3::ZERO, Vec3::ZERO);
    }

    let r = kind.reach().0;
    let what = match kind {
        RingKind::Standard => "ring_fixture",
        RingKind::Saturn => "saturn_ring",
    };
    Scenario {
        name: format!(
            "{what}_n{n_tracers}_seed{seed}_{}",
            if with_moon { "moon" } else { "nomoon" }
        ),
        state: State {
            step: 0,
            massive,
            tracers: Tracers::default(),
        },
        force: ForceModel::NEWTON_NBODY,
        period: TAU * (r * r * r / mp).sqrt(),
        seed: Some(seed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash::state_hash;

    #[test]
    fn plummer_is_deterministic() {
        let a = plummer(256, 1, Softening::None);
        let b = plummer(256, 1, Softening::None);
        assert_eq!(state_hash(&a.state), state_hash(&b.state));
        let c = plummer(256, 2, Softening::None);
        assert_ne!(state_hash(&a.state), state_hash(&c.state));
    }

    #[test]
    fn plummer_com_frame() {
        let s = plummer(1024, 3, Softening::None);
        let mut cp = Vec3::ZERO;
        let mut cv = Vec3::ZERO;
        for i in 0..s.state.massive.len() {
            cp += s.state.massive.pos[i] * s.state.massive.mass[i];
            cv += s.state.massive.vel[i] * s.state.massive.mass[i];
        }
        assert!(cp.norm() < 1e-14 && cv.norm() < 1e-14);
    }

    #[test]
    fn ring_tracers_in_annulus_relative_to_planet() {
        for with_moon in [true, false] {
            let s = ring_fixture(500, 9, with_moon);
            let p = s.state.massive.pos[0];
            for x in &s.state.tracers.pos {
                let r = (*x - p).norm();
                assert!((RING_R_MIN - 1e-12..=RING_R_MAX + 1e-12).contains(&r));
            }
        }
        let a = ring_fixture(100, 4, true);
        let b = ring_fixture(100, 4, false);
        for i in 0..100 {
            let ra = a.state.tracers.pos[i] - a.state.massive.pos[0];
            let rb = b.state.tracers.pos[i] - b.state.massive.pos[0];
            assert!((ra - rb).norm() < 1e-15);
        }
    }
}
