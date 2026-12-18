//! Conserved-quantity diagnostics for the massive subsystem.
//!
//! Tracers are massless and carry no energy or momentum here; they are
//! validated by trajectory comparison instead.

use cosmos_core::{ForceModel, Massive, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Diagnostics {
    pub kinetic: f64,
    /// Includes softening: −G mᵢ mⱼ / √(r² + ε²), consistent with the force.
    pub potential: f64,
    pub energy: f64,
    pub momentum: Vec3,
    pub angular_momentum: Vec3,
    pub com_pos: Vec3,
    pub com_vel: Vec3,
    pub total_mass: f64,
    /// Σ mᵢ |vᵢ| — a physical scale for normalizing the momentum residual.
    pub momentum_scale: f64,
}

pub fn diagnostics(m: &Massive, force: &ForceModel) -> Diagnostics {
    let n = m.len();
    let g = force.g();
    let eps2 = force.softening.eps2();
    let mut kinetic = 0.0;
    let mut momentum = Vec3::ZERO;
    let mut ang = Vec3::ZERO;
    let mut mr = Vec3::ZERO;
    let mut total = 0.0;
    let mut pscale = 0.0;
    for i in 0..n {
        let mi = m.mass[i];
        let v = m.vel[i];
        kinetic += 0.5 * mi * v.norm2();
        momentum += v * mi;
        ang += m.pos[i].cross(v) * mi;
        mr += m.pos[i] * mi;
        total += mi;
        pscale += mi * v.norm();
    }
    let mut potential = 0.0;
    for i in 0..n {
        for j in (i + 1)..n {
            let r2 = (m.pos[j] - m.pos[i]).norm2() + eps2;
            potential -= g * m.mass[i] * m.mass[j] / r2.sqrt();
        }
    }
    Diagnostics {
        kinetic,
        potential,
        energy: kinetic + potential,
        momentum,
        angular_momentum: ang,
        com_pos: mr / total,
        com_vel: momentum / total,
        total_mass: total,
        momentum_scale: pscale,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_core::scenario::circular_binary;

    #[test]
    fn acceptance_binary_invariants() {
        let s = circular_binary();
        let d = diagnostics(&s.state.massive, &s.force);
        assert_eq!(d.energy, -0.125);
        assert_eq!(d.angular_momentum, Vec3::new(0.0, 0.0, 0.25));
        assert_eq!(d.com_pos, Vec3::ZERO);
        assert_eq!(d.momentum, Vec3::ZERO);
    }
}
