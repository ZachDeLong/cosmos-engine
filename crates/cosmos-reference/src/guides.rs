//! Resonance guides for the ring view and the rules for when they are
//! physically meaningful (MILESTONE-2-PLAN package C).
//!
//! Two kinds of circle, never mixed:
//!
//! - **Predicted physical resonances** with the moon: 2:1, 3:2 and 4:3, at
//!   [`lanes::resonance_radius`] for the nominal moon (a_m = 1, q = 10⁻⁵).
//!   These are the lanes the ring-lane validation attributed to the moon
//!   (docs/validation/ring-lanes.md).
//! - **Timestep aliases**: radii where harmonic j of the synodic frequency
//!   aliases at the fixed step, j (n − n_m) Δt = 2πk
//!   ([`lanes::step_alias_radii`], j ≤ 60). They are properties of the
//!   integrator, not of the planet–moon system, and are always labelled as
//!   integrator artefacts.
//!
//! **Validity.** The prediction is made once, from tick 0, for the nominal
//! moon. A mass edit restarts the moon's orbit with the new mass (its
//! semi-major axis changes too), so after any edit the same circles are
//! shown relabelled "nominal mass, prediction from tick 0" rather than
//! moved. A massless moon forces nothing, so both kinds are hidden then.
//!
//! Once the user has moved the moon (ADR-037) the nominal circles no longer
//! apply. If its present orbit is circular, the physical guides are drawn
//! for that orbit and mass instead ([`GuideSet::for_orbit`]), but only those
//! that fall inside the ring. They say where a resonance is, not that a lane
//! will form. On any other orbit they are hidden. Aliases are hidden after
//! every move, because [`lanes::step_alias_radii`] lists only the ones
//! inside the moon's orbit.
//!
//! [`validity`] is the whole rule; the viewer only draws what it returns.

use crate::lanes::{self, Resonance};
use cosmos_core::ForceModel;
use cosmos_core::scenario::{RING_MOON_A, RING_MOON_MASS, RING_PLANET_MASS};

/// The physical resonances drawn as guides.
pub const GUIDE_RESONANCES: [&str; 3] = ["2:1", "3:2", "4:3"];
/// Highest synodic harmonic searched for timestep aliases (as in the
/// ring-lane runner).
pub const ALIAS_J_MAX: u32 = 60;
/// Eccentricity below which a moved moon's orbit counts as circular: its
/// distance then varies by at most one bin (0.001) of the radial profile.
/// The largest mass edit the viewer offers leaves a circular orbit at 3e-4.
pub const CIRCULAR_E: f64 = 1e-3;

/// The orbit of a moved moon about the planet, as it is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoonOrbit {
    /// Semi-major axis; the radius when the orbit is circular.
    pub a: f64,
    pub e: f64,
}

/// What a guide circle represents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A mean-motion resonance with the moon.
    Physical,
    /// A fixed-step alias of the synodic forcing (integrator artefact).
    StepAlias { j: u32, k: u32 },
}

/// One guide circle around the planet, in the ring plane.
#[derive(Clone, Debug, PartialEq)]
pub struct Guide {
    pub kind: Kind,
    /// "3:2" for a resonance, "j39 k1" for an alias.
    pub name: String,
    /// Planet-centred radius in simulation length units.
    pub radius: f64,
}

/// Whether and how the nominal prediction applies to the run as it is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Validity {
    /// Nominal moon and no edit yet: the prediction applies.
    Nominal,
    /// The moon has mass but is not the nominal unedited moon: the circles
    /// are the tick-0 prediction for the nominal mass, not the current one.
    NominalPrediction,
    /// The moon was moved and is on a circular orbit: the circles are the
    /// prediction for that orbit and the present mass.
    MovedOrbit,
    /// The moon is massless, on a moved orbit that is not circular, or its
    /// mass is not a valid number: hidden.
    Hidden,
}

/// The rule. `moon_mass` is the mass in effect now; `edits` is the number
/// of edits applied since the run started (its epoch); `moved` is the moon's
/// present orbit once it has been moved (ADR-037), `None` before.
pub fn validity(moon_mass: f64, edits: usize, moved: Option<MoonOrbit>) -> Validity {
    if !(moon_mass > 0.0 && moon_mass.is_finite()) {
        Validity::Hidden
    } else if let Some(o) = moved {
        if o.a > 0.0 && o.a.is_finite() && (0.0..CIRCULAR_E).contains(&o.e) {
            Validity::MovedOrbit
        } else {
            Validity::Hidden
        }
    } else if edits == 0 && moon_mass.to_bits() == RING_MOON_MASS.to_bits() {
        Validity::Nominal
    } else {
        Validity::NominalPrediction
    }
}

/// Nominal planet–moon mass ratio q = m / M.
pub fn nominal_q() -> f64 {
    RING_MOON_MASS / RING_PLANET_MASS
}

/// The guide circles for the standard ring at timestep `dt`.
#[derive(Clone, Debug, PartialEq)]
pub struct GuideSet {
    pub physical: Vec<Guide>,
    pub aliases: Vec<Guide>,
}

/// The [`GUIDE_RESONANCES`] of a moon on a circular orbit of radius `a` with
/// mass ratio `q`.
fn resonance_guides(a: f64, q: f64) -> Vec<Guide> {
    let table: Vec<Resonance> = lanes::resonances();
    GUIDE_RESONANCES
        .iter()
        .map(|name| {
            let res = table
                .iter()
                .find(|r| r.name == *name)
                .expect("guide resonance is tabulated");
            Guide {
                kind: Kind::Physical,
                name: (*name).into(),
                radius: lanes::resonance_radius(res, a, q),
            }
        })
        .collect()
}

impl GuideSet {
    /// The guides for a moved moon on a circular orbit of radius `a` with
    /// mass ratio `q`: the physical resonances that fall inside the ring,
    /// and no aliases. Empty when none does (a moon inside about 0.67).
    pub fn for_orbit(a: f64, q: f64) -> Self {
        let mut physical = resonance_guides(a, q);
        physical.retain(|g| (lanes::R_MIN..=lanes::R_MAX).contains(&g.radius));
        Self {
            physical,
            aliases: Vec::new(),
        }
    }

    pub fn nominal(dt: f64) -> Self {
        let physical = resonance_guides(RING_MOON_A, nominal_q());
        let g = ForceModel::NEWTON_NBODY.g();
        let aliases = lanes::step_alias_radii(
            dt,
            RING_MOON_A,
            g * RING_PLANET_MASS,
            g * RING_MOON_MASS,
            ALIAS_J_MAX,
        )
        .into_iter()
        .map(|(radius, j, k)| Guide {
            kind: Kind::StepAlias { j, k },
            name: format!("j{j} k{k}"),
            radius,
        })
        .collect();
        Self { physical, aliases }
    }

    /// Guides to draw now, each with its label. Aliases only when asked.
    pub fn shown(&self, v: Validity, with_aliases: bool) -> Vec<(&Guide, String)> {
        if v == Validity::Hidden {
            return Vec::new();
        }
        let aliases = if with_aliases { &self.aliases[..] } else { &[] };
        self.physical
            .iter()
            .chain(aliases)
            .map(|g| (g, label(g, v)))
            .collect()
    }
}

/// The label a guide carries under a validity state.
pub fn label(g: &Guide, v: Validity) -> String {
    let what = match g.kind {
        Kind::Physical => format!("{} resonance", g.name),
        Kind::StepAlias { j, k } => {
            format!("step alias j={j} k={k} · integrator artefact")
        }
    };
    match v {
        Validity::Nominal => match g.kind {
            Kind::Physical => format!("{what} · predicted"),
            Kind::StepAlias { .. } => what,
        },
        Validity::NominalPrediction => format!("{what} · nominal mass, prediction from tick 0"),
        Validity::MovedOrbit => format!("{what} · predicted, moved moon"),
        Validity::Hidden => String::new(),
    }
}

/// One-line legend for the alias style, so the drawn circles need only
/// their (j, k) names.
pub fn alias_legend(v: Validity) -> String {
    match v {
        Validity::Nominal => "dashed: timestep aliases (j, k) · integrator artefacts, not resonances".into(),
        Validity::NominalPrediction => "dashed: timestep aliases (j, k) · integrator artefacts · nominal mass, prediction from tick 0".into(),
        Validity::MovedOrbit | Validity::Hidden => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_core::replay::Header;

    fn dt() -> f64 {
        Header::ring(1, 1).unwrap().dt
    }

    #[test]
    fn physical_radii_are_the_lanes_table_bit_for_bit() {
        let set = GuideSet::nominal(dt());
        let table = lanes::resonances();
        assert_eq!(set.physical.len(), 3);
        for (g, name) in set.physical.iter().zip(GUIDE_RESONANCES) {
            let res = table.iter().find(|r| r.name == name).unwrap();
            let want = lanes::resonance_radius(res, 1.0, 1e-5);
            assert_eq!(g.radius.to_bits(), want.to_bits(), "{name}");
            assert_eq!(g.kind, Kind::Physical);
        }
        // Hand values: (q/p)^(2/3) (1 + 1e-5)^(-1/3).
        let hand = [0.629_958, 0.763_140, 0.825_479];
        for (g, h) in set.physical.iter().zip(hand) {
            assert!((g.radius - h).abs() < 2e-6, "{} {}", g.name, g.radius);
        }
    }

    #[test]
    fn aliases_are_separate_and_in_the_ring() {
        let set = GuideSet::nominal(dt());
        assert!(!set.aliases.is_empty());
        for g in &set.aliases {
            let Kind::StepAlias { j, k } = g.kind else {
                panic!("alias kind")
            };
            assert!((1..=ALIAS_J_MAX).contains(&j) && (1..=j).contains(&k));
            assert!((lanes::R_MIN..=lanes::R_MAX).contains(&g.radius));
        }
        // At 16 steps per inner orbit aliasing needs high harmonics
        // (ring-lanes-protocol P7: j ≥ 27).
        let lowest = set
            .aliases
            .iter()
            .map(|g| match g.kind {
                Kind::StepAlias { j, .. } => j,
                Kind::Physical => 0,
            })
            .min()
            .unwrap();
        assert!(lowest >= 27, "lowest alias harmonic {lowest}");
        // Aliases belong to the step, physical guides do not: halving the
        // step changes the alias set (a radius survives only where an
        // alias (j, 2k) at the old step was already listed) and leaves the
        // resonances alone.
        let half = GuideSet::nominal(dt() / 2.0);
        assert_ne!(half.aliases, set.aliases);
        assert_eq!(half.physical, set.physical);
    }

    #[test]
    fn state_machine() {
        // Nominal ring at epoch 0.
        assert_eq!(validity(1e-5, 0, None), Validity::Nominal);
        // After a mass change, or after returning to the nominal mass.
        assert_eq!(validity(6e-5, 1, None), Validity::NominalPrediction);
        assert_eq!(validity(1e-5, 2, None), Validity::NominalPrediction);
        // A non-nominal mass without an edit (not a recorded ring) is still
        // not the nominal prediction.
        assert_eq!(validity(2e-5, 0, None), Validity::NominalPrediction);
        // Massless moon, and nonsense masses.
        for m in [0.0, -0.0, -1e-5, f64::NAN, f64::INFINITY] {
            assert_eq!(validity(m, 3, None), Validity::Hidden, "{m}");
        }
        assert_eq!(validity(0.0, 0, None), Validity::Hidden);
    }

    #[test]
    fn moved_moon_state_machine() {
        let v = |m, a, e| validity(m, 1, Some(MoonOrbit { a, e }));
        assert_eq!(v(1e-5, 0.7, 0.0), Validity::MovedOrbit);
        // The viewer's largest mass edit, after a move of the lightest moon,
        // still leaves an orbit that counts as circular.
        let sc = cosmos_core::scenario::ring_fixture(1, 1, true);
        let mut wh = crate::wh::WhTracers::new(&sc.state, &sc.force, dt()).unwrap();
        wh.set_perturber_gm(1e-7).unwrap();
        let speed = ((1.0 + 1e-7) / 0.7f64).sqrt();
        let (r, u) = (
            cosmos_core::Vec3::new(0.7, 0.0, 0.0),
            cosmos_core::Vec3::new(0.0, 1.0, 0.0),
        );
        wh.move_perturber(r, u * speed).unwrap();
        wh.set_perturber_gm(3e-4).unwrap();
        let o = wh.perturber.unwrap().orbit;
        assert!((2e-4..4e-4).contains(&o.e), "{}", o.e);
        assert_eq!(v(3e-4, o.a, o.e), Validity::MovedOrbit);
        // Not circular, not an orbit, or no pull.
        for (m, a, e) in [
            (1e-5, 0.7, CIRCULAR_E),
            (1e-5, 0.7, 0.3),
            (1e-5, 0.7, f64::NAN),
            (1e-5, -0.7, 0.0),
            (1e-5, f64::INFINITY, 0.0),
            (0.0, 0.7, 0.0),
        ] {
            assert_eq!(v(m, a, e), Validity::Hidden, "{m} {a} {e}");
        }
    }

    #[test]
    fn moved_guides_follow_the_orbit_and_stay_in_the_ring() {
        let names = |a: f64| -> Vec<String> {
            let set = GuideSet::for_orbit(a, 1e-5);
            assert!(set.aliases.is_empty());
            for g in &set.physical {
                assert!((lanes::R_MIN..=lanes::R_MAX).contains(&g.radius));
                // Kepler's third law: p tracer orbits for q of the moon's.
                let (p, q) = g.name.split_once(':').unwrap();
                let (p, q): (f64, f64) = (p.parse().unwrap(), q.parse().unwrap());
                let ratio = g.radius.powf(-1.5) / ((1.0 + 1e-5) / (a * a * a)).sqrt();
                assert!((ratio - p / q).abs() < 1e-12, "{} at {a}", g.name);
            }
            set.physical.into_iter().map(|g| g.name).collect()
        };
        assert_eq!(names(0.9), ["2:1", "3:2", "4:3"]);
        assert_eq!(names(0.8), ["3:2", "4:3"]);
        assert_eq!(names(0.7), ["4:3"]);
        assert!(names(0.6).is_empty());
        let set = GuideSet::for_orbit(1.0, nominal_q());
        assert_eq!(set.physical, GuideSet::nominal(dt()).physical);
        assert_eq!(
            set.shown(Validity::MovedOrbit, true)[1].1,
            "3:2 resonance · predicted, moved moon"
        );
    }

    #[test]
    fn labels_follow_the_state() {
        let set = GuideSet::nominal(dt());
        let shown = set.shown(Validity::Nominal, false);
        assert_eq!(shown.len(), 3);
        assert_eq!(shown[1].1, "3:2 resonance · predicted");
        let shown = set.shown(Validity::NominalPrediction, true);
        assert_eq!(shown.len(), 3 + set.aliases.len());
        assert_eq!(
            shown[0].1,
            "2:1 resonance · nominal mass, prediction from tick 0"
        );
        let alias = &shown[3].1;
        assert!(alias.contains("integrator artefact") && alias.contains("prediction from tick 0"));
        assert!(!alias.contains("resonance"));
        assert!(set.shown(Validity::Hidden, true).is_empty());
        assert!(alias_legend(Validity::Nominal).contains("integrator artefacts"));
        assert!(alias_legend(Validity::NominalPrediction).contains("prediction from tick 0"));
        assert!(alias_legend(Validity::Hidden).is_empty());
        let nominal_alias = label(&set.aliases[0], Validity::Nominal);
        assert!(
            nominal_alias.starts_with("step alias j=")
                && nominal_alias.ends_with("integrator artefact")
        );
    }
}
