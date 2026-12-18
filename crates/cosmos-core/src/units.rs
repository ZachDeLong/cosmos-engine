//! Unit systems.
//!
//! Phase 0A uses dimensionless N-body units with G = 1 only. Physical unit
//! systems (SI, AU/solar mass/year) are added when a scenario needs them.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Units {
    /// Dimensionless N-body units, gravitational constant G = 1.
    NBody,
}

impl Units {
    /// Gravitational constant in these units.
    pub fn g(self) -> f64 {
        match self {
            Units::NBody => 1.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Units::NBody => "nbody(G=1)",
        }
    }
}
