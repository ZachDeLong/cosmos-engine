//! Newtonian direct-summation accelerations.
//!
//! Two independent orderings exist on purpose: [`accel_pairwise`] is the
//! production reference (each pair once, Newton's third law), and
//! [`accel_gather_reverse`] visits every (target, source) pair separately in
//! descending source order. Agreement between them checks the summation, not
//! just the formula.

use cosmos_core::{ForceModel, Massive, Vec3};

/// Acceleration on every massive body from every other, visiting each pair
/// once (i < j) and applying equal and opposite contributions.
pub fn accel_pairwise(m: &Massive, force: &ForceModel, out: &mut [Vec3]) {
    let n = m.len();
    assert_eq!(out.len(), n);
    let g = force.g();
    let eps2 = force.softening.eps2();
    out.fill(Vec3::ZERO);
    for i in 0..n {
        let pi = m.pos[i];
        let mi = m.mass[i];
        let mut ai = Vec3::ZERO;
        for j in (i + 1)..n {
            let d = m.pos[j] - pi;
            let r2 = d.norm2() + eps2;
            let inv = 1.0 / r2.sqrt();
            let inv3 = g * inv * inv * inv;
            ai += d * (m.mass[j] * inv3);
            out[j] -= d * (mi * inv3);
        }
        out[i] += ai;
    }
}

/// Independent ordering used only for validation: for each target, gather
/// sources from the last index down to the first, with no pair symmetry.
pub fn accel_gather_reverse(m: &Massive, force: &ForceModel, out: &mut [Vec3]) {
    let n = m.len();
    assert_eq!(out.len(), n);
    let g = force.g();
    let eps2 = force.softening.eps2();
    for i in 0..n {
        let pi = m.pos[i];
        let mut ax = 0.0;
        let mut ay = 0.0;
        let mut az = 0.0;
        for j in (0..n).rev() {
            if j == i {
                continue;
            }
            let dx = m.pos[j].x - pi.x;
            let dy = m.pos[j].y - pi.y;
            let dz = m.pos[j].z - pi.z;
            let r2 = dx * dx + dy * dy + dz * dz + eps2;
            let r = r2.sqrt();
            let s = g * m.mass[j] / (r2 * r);
            ax += s * dx;
            ay += s * dy;
            az += s * dz;
        }
        out[i] = Vec3::new(ax, ay, az);
    }
}

/// Acceleration on each tracer position from all massive bodies.
pub fn accel_tracers(m: &Massive, tracer_pos: &[Vec3], force: &ForceModel, out: &mut [Vec3]) {
    assert_eq!(out.len(), tracer_pos.len());
    let g = force.g();
    let eps2 = force.softening.eps2();
    for (a, &p) in out.iter_mut().zip(tracer_pos) {
        let mut acc = Vec3::ZERO;
        for j in 0..m.len() {
            let d = m.pos[j] - p;
            let r2 = d.norm2() + eps2;
            let inv = 1.0 / r2.sqrt();
            acc += d * (g * m.mass[j] * inv * inv * inv);
        }
        *a = acc;
    }
}

/// Acceleration on the massive bodies listed in `targets` only, gathering
/// from every other body in index order. Lets large-N GPU results be checked
/// on a sample without an O(N²) CPU pass.
pub fn accel_on_targets(m: &Massive, targets: &[usize], force: &ForceModel) -> Vec<Vec3> {
    let g = force.g();
    let eps2 = force.softening.eps2();
    targets
        .iter()
        .map(|&i| {
            let pi = m.pos[i];
            let mut acc = Vec3::ZERO;
            for j in 0..m.len() {
                if j == i {
                    continue;
                }
                let d = m.pos[j] - pi;
                let r2 = d.norm2() + eps2;
                let inv = 1.0 / r2.sqrt();
                acc += d * (g * m.mass[j] * inv * inv * inv);
            }
            acc
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_core::{BodyId, Softening, Units};

    fn two_bodies() -> Massive {
        let mut m = Massive::default();
        m.push(BodyId(0), 2.0, Vec3::new(0.0, 0.0, 0.0), Vec3::ZERO);
        m.push(BodyId(1), 3.0, Vec3::new(2.0, 0.0, 0.0), Vec3::ZERO);
        m
    }

    #[test]
    fn sampled_targets_match_pairwise() {
        let s = cosmos_core::scenario::plummer(200, 5, Softening::Plummer { eps: 0.01 });
        let mut all = vec![Vec3::ZERO; 200];
        accel_pairwise(&s.state.massive, &s.force, &mut all);
        let t = [0, 17, 199];
        let some = accel_on_targets(&s.state.massive, &t, &s.force);
        for (k, &i) in t.iter().enumerate() {
            assert!((some[k] - all[i]).norm() <= 1e-13 * all[i].norm());
        }
    }

    #[test]
    fn inverse_square() {
        let m = two_bodies();
        let mut a = vec![Vec3::ZERO; 2];
        accel_pairwise(&m, &ForceModel::NEWTON_NBODY, &mut a);
        assert_eq!(a[0], Vec3::new(3.0 / 4.0, 0.0, 0.0));
        assert_eq!(a[1], Vec3::new(-2.0 / 4.0, 0.0, 0.0));
    }

    #[test]
    fn plummer_softening_value() {
        let m = two_bodies();
        let f = ForceModel {
            units: Units::NBody,
            softening: Softening::Plummer { eps: 1.0 },
        };
        let mut a = vec![Vec3::ZERO; 2];
        accel_pairwise(&m, &f, &mut a);
        // 3 · 2 / (4 + 1)^{3/2}
        let expect = 6.0 / 5.0_f64.powf(1.5);
        assert!((a[0].x - expect).abs() < 1e-15);
    }

    #[test]
    fn tracer_matches_massive_formula() {
        let m = two_bodies();
        let mut a = vec![Vec3::ZERO; 1];
        accel_tracers(
            &m,
            &[Vec3::new(1.0, 1.0, 0.0)],
            &ForceModel::NEWTON_NBODY,
            &mut a,
        );
        let r3 = 2.0_f64.sqrt().powi(3);
        let expect = Vec3::new(-2.0 / r3 + 3.0 / r3, -2.0 / r3 - 3.0 / r3, 0.0);
        assert!((a[0] - expect).norm() < 1e-15);
    }
}
