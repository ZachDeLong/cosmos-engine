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
//! moved. A massless moon forces nothing, and a moon the user has moved
//! (ADR-037) is not on the nominal orbit, so both kinds are hidden then.
//! [`validity`] is the whole rule; the viewer only draws what it returns.

use crate::lanes::{self, Resonance};
use cosmos_core::ForceModel;
use cosmos_core::scenario::{RING_MOON_A, RING_MOON_MASS, RING_PLANET_MASS};

/// The physical resonances drawn as guides.
pub const GUIDE_RESONANCES: [&str; 3] = ["2:1", "3:2", "4:3"];
/// Highest synodic harmonic searched for timestep aliases (as in the
/// ring-lane runner).
pub const ALIAS_J_MAX: u32 = 60;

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
    /// The moon is massless, has been moved, or its mass is not a valid
    /// number: hidden.
    Hidden,
}

/// The rule. `moon_mass` is the mass in effect now; `edits` is the number
/// of edits applied since the run started (its epoch); `moved` says whether
/// the moon has been moved, after which no nominal circle applies (ADR-037).
pub fn validity(moon_mass: f64, edits: usize, moved: bool) -> Validity {
    if moved || !(moon_mass > 0.0 && moon_mass.is_finite()) {
        Validity::Hidden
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

impl GuideSet {
    pub fn nominal(dt: f64) -> Self {
        let table: Vec<Resonance> = lanes::resonances();
        let physical = GUIDE_RESONANCES
            .iter()
            .map(|name| {
                let res = table
                    .iter()
                    .find(|r| r.name == *name)
                    .expect("guide resonance is tabulated");
                Guide {
                    kind: Kind::Physical,
                    name: (*name).into(),
                    radius: lanes::resonance_radius(res, RING_MOON_A, nominal_q()),
                }
            })
            .collect();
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
        Validity::Hidden => String::new(),
    }
}

/// One-line legend for the alias style, so the drawn circles need only
/// their (j, k) names.
pub fn alias_legend(v: Validity) -> String {
    match v {
        Validity::Nominal => "dashed: timestep aliases (j, k) · integrator artefacts, not resonances".into(),
        Validity::NominalPrediction => "dashed: timestep aliases (j, k) · integrator artefacts · nominal mass, prediction from tick 0".into(),
        Validity::Hidden => String::new(),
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
        assert_eq!(validity(1e-5, 0, false), Validity::Nominal);
        // After a mass change, or after returning to the nominal mass.
        assert_eq!(validity(6e-5, 1, false), Validity::NominalPrediction);
        assert_eq!(validity(1e-5, 2, false), Validity::NominalPrediction);
        // A non-nominal mass without an edit (not a recorded ring) is still
        // not the nominal prediction.
        assert_eq!(validity(2e-5, 0, false), Validity::NominalPrediction);
        // Massless moon, and nonsense masses.
        for m in [0.0, -0.0, -1e-5, f64::NAN, f64::INFINITY] {
            assert_eq!(validity(m, 3, false), Validity::Hidden, "{m}");
        }
        assert_eq!(validity(0.0, 0, false), Validity::Hidden);
        assert_eq!(validity(1e-5, 1, true), Validity::Hidden);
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
