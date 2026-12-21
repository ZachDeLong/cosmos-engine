//! CPU f64 Wisdom–Holman backend for replayed ring runs, and a preflight
//! check of a record's moon edits (OPUS-REPLAY Run 2).
//!
//! [`CpuRing`] steps the same fixture with the same edits as the GPU ring,
//! one step at a time in f64, so it is the numerical control for GPU
//! playback. Its arithmetic does not depend on how steps are grouped. Edits
//! follow the GPU semantics: tracers untouched, the planet–moon solution
//! restarts from the moon's current state with the new mass. After a moon
//! move, tracers that pass within the encounter radius are flagged by the same
//! rule as the GPU ring. They keep being stepped under either
//! [`CloseRule`], so the two flagged sets can be compared.

use crate::comparison::closest_approach;
use crate::wh::{TwoBody, WhTracers};
use cosmos_core::Vec3;
use cosmos_core::replay::{CloseRule, ENCOUNTER_HILL_FACTOR, Event, MoonMove, Replay};
use cosmos_core::scenario::Scenario;
use cosmos_core::session::RingBackend;

/// The f64 reference ring as a session backend.
pub struct CpuRing {
    pub wh: WhTracers,
    g: f64,
    /// Set by the first moon move: closest approach since the last change of
    /// the moon, and whether the tracer has passed close since that move
    /// (removed under ADR-037's rule, marked under ADR-038's).
    pub closest: Option<Vec<f64>>,
    pub passed_close: Vec<bool>,
    rule: Option<CloseRule>,
    radius: f64,
}

impl CpuRing {
    pub fn new(sc: &Scenario, dt: f64) -> Result<Self, String> {
        let wh = WhTracers::new(&sc.state, &sc.force, dt).map_err(|e| format!("{e:?}"))?;
        if wh.perturber.is_none() {
            return Err("the ring run needs a moon".into());
        }
        Ok(Self {
            passed_close: vec![false; wh.r.len()],
            rule: None,
            wh,
            g: sc.force.g(),
            closest: None,
            radius: 0.0,
        })
    }
}

impl RingBackend for CpuRing {
    type Error = String;

    fn advance(&mut self, steps: u64) -> Result<(), String> {
        for _ in 0..steps {
            let Some(closest) = self.closest.as_mut() else {
                self.wh.step();
                continue;
            };
            let m0 = self.wh.perturber_relative().expect("a moon");
            let r0 = self.wh.r.clone();
            self.wh.step();
            let m1 = self.wh.perturber_relative().expect("a moon");
            for (i, c) in closest.iter_mut().enumerate() {
                *c = c.min(closest_approach(m0 - r0[i], m1 - self.wh.r[i]));
                self.passed_close[i] |= *c < self.radius;
            }
        }
        Ok(())
    }

    fn move_moon(&mut self, m: &MoonMove) -> Result<(), String> {
        self.wh
            .move_perturber(
                Vec3::new(m.pos[0], m.pos[1], 0.0),
                Vec3::new(m.vel[0], m.vel[1], 0.0),
            )
            .map_err(|e| format!("{e:?}"))?;
        self.closest = Some(Vec::new());
        self.rule = Some(m.close);
        self.reset_closest();
        Ok(())
    }

    fn set_moon_mass(&mut self, mass: f64) -> Result<(), String> {
        self.wh
            .set_perturber_gm(self.g * mass)
            .map_err(|e| format!("{e:?}"))?;
        self.reset_closest();
        Ok(())
    }
}

impl CpuRing {
    /// Whether the GPU ring would no longer show tracer `i`: it was removed,
    /// or after a move that only marks tracers its solve failed.
    pub fn gone(&self, i: usize) -> bool {
        match self.rule {
            None => false,
            Some(CloseRule::Remove) => self.passed_close[i],
            Some(CloseRule::Mark) => !self.wh.r[i].norm().is_finite(),
        }
    }

    fn reset_closest(&mut self) {
        if let Some(c) = self.closest.as_mut() {
            // From the present distances: a step that fails measures nothing.
            let moon = self.wh.perturber_relative().expect("a moon");
            *c = self.wh.r.iter().map(|r| (moon - *r).norm()).collect();
            let p = self.wh.perturber.expect("a moon");
            let rule = self.rule.expect("set with `closest`");
            let d = rule.hill_distance(moon.norm(), p.orbit.a, p.orbit.e);
            self.radius =
                ENCOUNTER_HILL_FACTOR * d * (p.gm_secondary / (3.0 * p.gm_central)).cbrt();
        }
    }
}

/// Walk the planet–moon solution through every recorded edit without
/// stepping any tracer, and check that each edit yields a bound orbit with
/// a finite moon position at the edit and at the final tick. Rejects a
/// record whose masses the simulation could not apply, before playback
/// starts. `sc` must be the record's verified fixture.
pub fn preflight(replay: &Replay, sc: &Scenario) -> Result<(), String> {
    let m = &sc.state.massive;
    if m.len() != 2 {
        return Err(format!(
            "expected a planet and a moon, found {} bodies",
            m.len()
        ));
    }
    let g = sc.force.g();
    let dt = replay.header().dt;
    let mut tb = TwoBody::from_states(
        g * m.mass[0],
        g * m.mass[1],
        (m.pos[0], m.vel[0]),
        (m.pos[1], m.vel[1]),
        0.0,
    )
    .map_err(|e| format!("initial moon orbit: {e:?}"))?;
    let finite = |tb: &TwoBody, t: f64, what: &str| -> Result<(), String> {
        let r = tb
            .relative(t)
            .map_err(|e| format!("{what}: moon orbit fails at t = {t}: {e:?}"))?;
        if r.x.is_finite() && r.y.is_finite() && r.z.is_finite() {
            Ok(())
        } else {
            Err(format!("{what}: moon position is not finite at t = {t}"))
        }
    };
    for (seq, ev) in replay.events().iter().enumerate() {
        if let Event::Edit(e) = *ev {
            let t = e.tick as f64 * dt;
            let what = format!("event {seq} (mass {:e} at tick {})", e.after, e.tick);
            tb = tb
                .with_secondary_gm(t, g * e.after)
                .map_err(|err| format!("{what}: {err:?}"))?;
            finite(&tb, t, &what)?;
        }
        if let Event::Move(m) = *ev {
            let t = m.tick as f64 * dt;
            let what = format!("event {seq} (moon move at tick {})", m.tick);
            tb = tb
                .with_relative(
                    t,
                    Vec3::new(m.pos[0], m.pos[1], 0.0),
                    Vec3::new(m.vel[0], m.vel[1], 0.0),
                )
                .map_err(|err| format!("{what}: {err:?}"))?;
            finite(&tb, t, &what)?;
        }
    }
    finite(&tb, replay.final_tick() as f64 * dt, "final tick")
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_core::replay::{Header, Receipt, Recorder};
    use cosmos_core::session::Session;

    #[test]
    fn session_on_cpu_matches_direct_stepping_bit_for_bit() {
        let (header, sc) = Header::ring_scenario(12, 64).unwrap();
        let mut s = Session::record(
            CpuRing::new(&sc, header.dt).unwrap(),
            header,
            Receipt::default(),
        )
        .unwrap();
        s.frame(150).unwrap();
        s.edit_moon_mass(6e-5).unwrap();
        for _ in 0..25 {
            s.frame(10).unwrap();
        }
        let mut direct = WhTracers::new(&sc.state, &sc.force, header.dt).unwrap();
        for _ in 0..150 {
            direct.step();
        }
        direct.set_perturber_gm(6e-5).unwrap();
        for _ in 0..250 {
            direct.step();
        }
        let wh = &s.backend().wh;
        assert_eq!(wh.step, 400);
        for (a, b) in wh.r.iter().zip(&direct.r) {
            assert_eq!(
                [a.x.to_bits(), a.y.to_bits(), a.z.to_bits()],
                [b.x.to_bits(), b.y.to_bits(), b.z.to_bits()]
            );
        }
        let bytes = s.encode().unwrap();
        let p: Session<CpuRing> = Session::open(&bytes, |r, sc| {
            preflight(r, &sc)?;
            CpuRing::new(&sc, r.header().dt)
        })
        .unwrap();
        assert_eq!(p.tick(), 0);
    }

    #[test]
    fn preflight_accepts_ordinary_edits_and_rejects_unusable_masses() {
        let (header, sc) = Header::ring_scenario(12, 8).unwrap();
        let mut rec = Recorder::new(header, Receipt::default()).unwrap();
        rec.advance(150).unwrap();
        rec.set_moon_mass(6e-5).unwrap();
        rec.set_moon_mass(0.0).unwrap();
        rec.advance(250).unwrap();
        preflight(&rec.replay(), &sc).unwrap();
        // A finite mass so large the planet–moon arithmetic overflows.
        rec.set_moon_mass(f64::MAX).unwrap();
        let err = preflight(&rec.replay(), &sc).unwrap_err();
        assert!(err.contains("event 4"), "{err}");
    }

    #[test]
    fn a_moved_moon_orbits_where_it_was_put_and_tracers_do_not_jump() {
        let (header, sc) = Header::ring_scenario(12, 256).unwrap();
        let mut s = Session::record(
            CpuRing::new(&sc, header.dt).unwrap(),
            header,
            Receipt::default(),
        )
        .unwrap();
        s.frame(100).unwrap();
        let before = s.backend().wh.r.clone();
        let m = s.move_moon([0.0, 0.7]).unwrap();
        assert_eq!(s.backend().wh.r, before);
        let p = s.backend().wh.perturber.unwrap();
        assert!(p.orbit.e < 1e-12 && (p.orbit.a - 0.7).abs() < 1e-12);
        let t = 100.0 * header.dt;
        let r = p.relative(t).unwrap();
        assert!((r.x - m.pos[0]).abs() < 1e-14 && (r.y - m.pos[1]).abs() < 1e-14);
        // A quarter orbit later it has gone counter-clockwise, to -x.
        let q = p.relative(t + 0.25 * p.orbit.period()).unwrap();
        assert!((q.x + 0.7).abs() < 1e-9 && q.y.abs() < 1e-9);
        s.frame(400).unwrap();
        let ring = s.backend();
        let (close, near) = (
            ring.passed_close.iter().filter(|x| **x).count(),
            &ring.closest,
        );
        assert!(close > 0 && close < 128, "{close} passed close");
        for (g, c) in ring.passed_close.iter().zip(near.as_ref().unwrap()) {
            assert_eq!(*g, *c < ring.radius);
        }
        // A new epoch keeps the flagged set and restarts the closest passes.
        let set = ring.passed_close.clone();
        s.edit_moon_mass(1e-4).unwrap();
        assert_eq!(s.backend().passed_close, set);
        let ring = s.backend();
        let d = (ring.wh.perturber_relative().unwrap() - ring.wh.r[0]).norm();
        assert_eq!(ring.closest.as_ref().unwrap()[0], d);
        preflight(&s.replay().unwrap(), &sc).unwrap();
    }
}
