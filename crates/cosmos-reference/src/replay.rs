//! CPU f64 Wisdom–Holman backend for replayed ring runs, and a preflight
//! check of a record's moon edits (OPUS-REPLAY Run 2).
//!
//! [`CpuRing`] steps the same fixture with the same edits as the GPU ring,
//! one step at a time in f64, so it is the numerical control for GPU
//! playback. Its arithmetic does not depend on how steps are grouped. Edits
//! follow the GPU semantics: tracers untouched, the planet–moon solution
//! restarts from the moon's current state with the new mass.

use crate::wh::{TwoBody, WhTracers};
use cosmos_core::replay::{Event, Replay};
use cosmos_core::scenario::Scenario;
use cosmos_core::session::RingBackend;

/// The f64 reference ring as a session backend.
pub struct CpuRing {
    pub wh: WhTracers,
    g: f64,
}

impl CpuRing {
    pub fn new(sc: &Scenario, dt: f64) -> Result<Self, String> {
        let wh = WhTracers::new(&sc.state, &sc.force, dt).map_err(|e| format!("{e:?}"))?;
        if wh.perturber.is_none() {
            return Err("the ring run needs a moon".into());
        }
        Ok(Self {
            wh,
            g: sc.force.g(),
        })
    }
}

impl RingBackend for CpuRing {
    type Error = String;

    fn advance(&mut self, steps: u64) -> Result<(), String> {
        for _ in 0..steps {
            self.wh.step();
        }
        Ok(())
    }

    fn set_moon_mass(&mut self, mass: f64) -> Result<(), String> {
        self.wh
            .set_perturber_gm(self.g * mass)
            .map_err(|e| format!("{e:?}"))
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
}
