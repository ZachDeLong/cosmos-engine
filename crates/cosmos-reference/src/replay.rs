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
//! [`CloseRule`], so the two flagged sets can be compared. With several moons
//! (ADR-040) it steps [`MoonTracers`]. With [`TracerMethod::AboutMoons`]
//! (ADR-046) it takes steps about the moons, in f64 ([`near::control`]).

use crate::comparison::closest_approach;
use crate::moons::{Moon, MoonTracers, Moons, PLANET_DISC};
use crate::near::{self, Rows};
use crate::wh::{TwoBody, WhTracers};
use cosmos_core::Vec3;
use cosmos_core::replay::{CloseRule, ENCOUNTER_HILL_FACTOR, Event, MoonMove, Replay};
use cosmos_core::run4::{MoonEvent, MoonState, Start, TracerMethod};
use cosmos_core::saturn;
use cosmos_core::scenario::{RingKind, Scenario};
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
    /// The moons and the tracers, once the moons pull on each other. `wh`
    /// then stays where the hand-over left it.
    pub several: Option<MoonTracers>,
    step: u64,
    ended: Vec<MoonEvent>,
    method: TracerMethod,
    /// Radius of the planet, for moons that come down on it.
    planet: f64,
}

impl CpuRing {
    /// The planet of this kind of ring is the one that moons fall on.
    pub fn be_of(mut self, kind: RingKind) -> Self {
        self.planet = match kind {
            RingKind::Standard => PLANET_DISC,
            RingKind::Saturn => saturn::DISC,
        };
        self
    }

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
            several: None,
            step: 0,
            ended: Vec::new(),
            method: TracerMethod::Kicks,
            planet: PLANET_DISC,
        })
    }

    fn about(&self) -> bool {
        self.method == TracerMethod::AboutMoons
    }

    fn hand_over(&mut self, moons: Vec<Moon>) {
        let gm = self.wh.perturber.expect("a moon").gm_central;
        let mut moons = Moons::new(gm, self.wh.dt, moons);
        moons.discs.planet = self.planet;
        let (r, v) = (self.wh.r.clone(), self.wh.v.clone());
        let mut new = MoonTracers::new(moons, r, v);
        (new.about, new.solid) = (self.about(), self.method == TracerMethod::Solid);
        new.step = self.step as u32;
        self.several = Some(new);
    }

    /// One step about the moved moon where tracers come near it.
    fn step_about(&mut self) {
        let (wh, limit) = (&mut self.wh, self.radius);
        let moon = wh.perturber.expect("a moon");
        let rows = Rows::orbit(&moon, limit, wh.dt, wh.step, 1, None, near::REACH);
        let closest = self.closest.as_mut().expect("a moved moon");
        for (i, (r, v)) in wh.r.iter_mut().zip(&mut wh.v).enumerate() {
            let near = near::control(r, v, &rows, wh.step, wh.dt);
            closest[i] = closest[i].min(near * limit);
            self.passed_close[i] |= closest[i] < limit;
        }
        wh.step += 1;
    }
}

impl RingBackend for CpuRing {
    type Error = String;

    fn advance(&mut self, steps: u64) -> Result<(), String> {
        for _ in 0..steps {
            self.step += 1;
            if let Some(t) = &mut self.several {
                let ended = t.step();
                self.ended.extend(ended.iter().map(|e| e.event(self.step)));
                continue;
            }
            if self.closest.is_some() && self.about() {
                self.step_about();
                continue;
            }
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

    fn moons(&self) -> Option<Vec<MoonState>> {
        self.several.as_ref().map(|t| t.moons.states())
    }

    fn first_moon(&self) -> Result<MoonState, String> {
        let orbit = self.wh.perturber.expect("a moon");
        let t = self.wh.step as f64 * self.wh.dt;
        let m = Moon::first(&orbit, t).map_err(|e| format!("{e:?}"))?;
        Ok(m.state())
    }

    fn start_moons(&mut self, moons: &[MoonState]) -> Result<(), String> {
        self.hand_over(moons.iter().map(Moon::from).collect());
        Ok(())
    }

    fn set_method(&mut self, method: TracerMethod) -> Result<(), String> {
        self.method = method;
        if let Some(t) = &mut self.several {
            t.about = method == TracerMethod::AboutMoons;
            t.solid = method == TracerMethod::Solid;
        }
        Ok(())
    }

    fn moon_event(&mut self, e: &MoonEvent) -> Result<(), String> {
        if let MoonEvent::HandOver { first, .. } = e {
            self.hand_over(vec![first.into()]);
            return Ok(());
        }
        if let MoonEvent::Density { depth, .. } = e
            && *depth > 0.0
        {
            // See crate::contacts for that, on its own.
            return Err("in f64 splashed ice passes through the ring".into());
        }
        let t = self.several.as_mut().ok_or("only one moon so far")?;
        t.moons.change(e)?;
        t.measure_now();
        Ok(())
    }

    fn take_ended(&mut self) -> Vec<MoonEvent> {
        std::mem::take(&mut self.ended)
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
    if let Some(Start::Moons(_)) = replay.several().map(|s| &s.start) {
        return Ok(());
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
        // From here on the moons pull on each other, and that cannot fail.
        if let Event::Moons(_) = ev {
            return Ok(());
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

    /// A recorded run with every kind of change and a merger plays back to the
    /// same moons and tracers, whatever the frames.
    #[test]
    fn several_moons_record_and_play_back() {
        let (header, sc) = Header::ring_scenario(12, 64).unwrap();
        let ring = CpuRing::new(&sc, header.dt).unwrap();
        let mut s = Session::record(ring, header, Receipt::default()).unwrap();
        let still = [0.0, 0.0];
        s.frame(100).unwrap();
        s.throw_moon([0.8, 0.0], [0.02, 0.05]).unwrap();
        s.frame(7).unwrap();
        assert!(s.moons().is_none());
        assert!(s.add_moon(1e-5, [0.1, 0.0], still).is_err(), "too far in");
        assert!(s.moons().is_none(), "a refused change is no hand-over");

        assert_eq!(s.add_moon(1e-5, [0.7, 0.0], still), Ok(1));
        assert_eq!(s.add_moon(2e-5, [0.6, 0.35], still), Ok(2));
        assert_eq!(s.moons().unwrap().len(), 3);
        s.frame(50).unwrap();
        assert_eq!(s.edit_mass_of(0, 3e-5), Ok(true));
        assert_eq!(s.edit_mass_of(0, 3e-5), Ok(false));
        assert!(s.edit_mass_of(5, 3e-5).is_err());
        assert!(s.edit_moon_mass(3e-5).is_err(), "which moon?");
        // On top of the first: they merge in the next step.
        let first = s.moons().unwrap()[0].pos;
        let d = first[0].hypot(first[1]);
        let near = first.map(|x| x * 0.9 / d);
        s.throw_moon_of(0, near, still).unwrap();
        assert_eq!(s.add_moon(1e-5, near.map(|x| x * 1.001), still), Ok(3));
        s.frame(9).unwrap();
        assert_eq!(s.moons().unwrap().len(), 3);
        s.remove_moon(1).unwrap();
        s.frame(40).unwrap();

        let want = s.moons().unwrap();
        let bytes = s.encode().unwrap();
        let open = || {
            Session::open(&bytes, |r, sc| {
                preflight(r, &sc)?;
                CpuRing::new(&sc, r.header().dt)
            })
            .unwrap()
        };
        let same = |p: &Session<CpuRing>| {
            assert_eq!(p.moons().unwrap(), want);
            let (a, b) = (&p.backend().several, &s.backend().several);
            // Impacts included: they are drawn after a replay and a seek too.
            assert_eq!(a.as_ref().unwrap().moons, b.as_ref().unwrap().moons);
            assert_eq!(a.as_ref().unwrap().r, b.as_ref().unwrap().r);
        };
        let mut p = open();
        while !p.is_finished() {
            p.frame(3).unwrap();
        }
        same(&p);
        let mut p = open();
        while !p.seek_done(206) {
            p.seek_toward_capped(206, 60, 0, 2).unwrap();
        }
        same(&p);

        // A file that says the merger went the other way is refused.
        let record = s.replay().unwrap();
        let mut events = record.events().to_vec();
        let end = |e: &Event| matches!(e, Event::Moons(MoonEvent::Ended { .. }));
        let k = events.iter().position(end).expect("a merger");
        let how = cosmos_core::run4::End::HitPlanet;
        let (tick, id) = (158, 3);
        events[k] = Event::Moons(MoonEvent::Ended { tick, id, how });
        let part = record.several().unwrap().clone();
        let wrong = Replay::with_moons(header, part, events, Receipt::default());
        // The mass no longer adds up only if it is edited later; here it is not.
        let mut p = Session::play(wrong.unwrap().into(), |r, sc| {
            CpuRing::new(&sc, r.header().dt)
        })
        .unwrap();
        assert!(p.frame(1000).is_err());
        assert!(p.halted().unwrap().contains("did not happen again"));

        // The final moons are checked too.
        let mut part = record.several().unwrap().clone();
        part.moons_hash ^= 1;
        let events = record.events().to_vec();
        let wrong = Replay::with_moons(header, part, events, Receipt::default());
        let build = |r: &Replay, sc| CpuRing::new(&sc, r.header().dt);
        let mut p = Session::play(wrong.unwrap().into(), build).unwrap();
        assert!(p.frame(1000).is_err());
    }

    /// With solid moons the first throw is a hand-over, the file says how the
    /// tracers were stepped, and playing it back splashes the same ones.
    #[test]
    fn a_run_with_solid_moons_records_and_plays_back() {
        let (header, sc) = Header::ring_scenario(12, 5_000).unwrap();
        let ring = CpuRing::new(&sc, header.dt).unwrap();
        let mut s = Session::record(ring, header, Receipt::default()).unwrap();
        s.frame(30).unwrap();
        s.set_solid(true).unwrap();
        s.set_solid(false).unwrap();
        s.set_solid(true).unwrap();
        s.edit_moon_mass(2e-5).unwrap();
        assert!(s.place_moon([0.9, 0.0], [0.0, 1.0]).is_err());
        s.throw_moon_of(0, [0.95, 0.0], [-0.28, 0.0]).unwrap();
        assert!(s.set_solid(false).is_err() && !s.can_use_method());
        s.frame(3).unwrap();
        s.frame(17).unwrap();
        let hits = |s: &Session<CpuRing>| s.backend().several.as_ref().unwrap().hits.clone();
        assert!(hits(&s).iter().sum::<u32>() > 40);

        let bytes = s.encode().unwrap();
        let record = Replay::decode(&bytes).unwrap();
        assert_eq!(
            (record.format_version(), record.method()),
            (5, TracerMethod::Solid)
        );
        let build = |r: &Replay, sc| CpuRing::new(&sc, r.header().dt);
        let mut p = Session::open(&bytes, build).unwrap();
        assert!(p.is_solid());
        while !p.is_finished() {
            p.frame(5).unwrap();
        }
        assert_eq!(hits(&p), hits(&s));
        let at = |s: &Session<CpuRing>| s.backend().several.as_ref().unwrap().r.clone();
        assert_eq!(at(&p), at(&s));

        // A run that starts with several moons can be solid from its start.
        let ring = CpuRing::new(&sc, header.dt).unwrap();
        let moon = Moon::circular(0, 1e-5, Vec3::new(0.7, 0.0, 0.0), 1.0).state();
        let by = Receipt::default();
        let mut s = Session::record_with_moons(ring, header, by, "one", vec![moon]).unwrap();
        s.set_solid(true).unwrap();
        s.frame(5).unwrap();
        assert!(hits(&s).iter().sum::<u32>() > 0);
        assert_eq!(s.replay().unwrap().method(), TracerMethod::Solid);
    }

    /// Everything the simulation and the file say about a run at its end.
    fn ends(s: &Session<CpuRing>) -> (Vec<Vec3>, Vec<Vec3>, Vec<bool>, Vec<u8>) {
        let b = s.backend();
        let (r, v) = match &b.several {
            Some(t) => (&t.r, &t.v),
            None => (&b.wh.r, &b.wh.v),
        };
        let marked = match &b.several {
            Some(t) => t.near.iter().map(|c| *c < 1.0).collect(),
            None => b.passed_close.clone(),
        };
        (r.clone(), v.clone(), marked, s.encode().unwrap())
    }

    /// A new run steps about its moons from the first move on and says so in its
    /// file, which plays back the same in any frames. Without a move nothing of
    /// this shows. With the old method the file is what it always was, and
    /// plays back by that method.
    #[test]
    fn a_new_run_steps_about_its_moons_and_an_old_file_does_not() {
        let (header, sc) = Header::ring_scenario(12, 3000).unwrap();
        let build = |r: &Replay, sc| CpuRing::new(&sc, r.header().dt);
        let run = |method, several: bool, moved: bool| {
            let ring = CpuRing::new(&sc, header.dt).unwrap();
            let mut s = Session::record(ring, header, Receipt::default()).unwrap();
            assert_eq!(s.method(), TracerMethod::AboutMoons);
            s.use_method(method).unwrap();
            s.frame(20).unwrap();
            // Until a moon is moved every method is the same.
            s.use_method(TracerMethod::Kicks).unwrap();
            s.use_method(method).unwrap();
            s.edit_moon_mass(5e-5).unwrap();
            s.frame(11).unwrap();
            if moved {
                s.throw_moon([0.7, 0.0], [0.0, 0.05]).unwrap();
                s.frame(100).unwrap();
            }
            if several {
                s.add_moon(1e-5, [0.0, 0.62], [0.0; 2]).unwrap();
            }
            let too_late = s.use_method(method).is_err();
            assert_eq!(too_late, moved || several);
            s.frame(300).unwrap();
            assert_eq!(s.method(), method);
            s
        };
        let gone = |r: &[Vec3]| {
            r.iter()
                .filter(|r| !r.is_finite() || r.norm() > 1.5)
                .count()
        };
        for (several, moved, old, new) in [
            (false, false, 1, 1),
            (false, true, 3, 5),
            (true, true, 4, 5),
            (true, false, 4, 5),
        ] {
            let mut lost = Vec::new();
            for (method, format) in [(TracerMethod::Kicks, old), (TracerMethod::AboutMoons, new)] {
                let s = run(method, several, moved);
                let want = ends(&s);
                let file = Replay::decode(&want.3).unwrap();
                assert_eq!(file.format_version(), format);
                assert_eq!(
                    file.method() == method,
                    format > 1 || method == TracerMethod::Kicks
                );
                for frame in [7, 1000] {
                    let mut p = Session::open(&want.3, build).unwrap();
                    assert_eq!(p.method(), file.method());
                    while !p.is_finished() {
                        p.frame(frame).unwrap();
                    }
                    let got = ends(&p);
                    let bits = |all: &[Vec3]| -> Vec<_> {
                        all.iter().map(|r| [r.x, r.y].map(f64::to_bits)).collect()
                    };
                    assert_eq!((bits(&got.0), bits(&got.1)), (bits(&want.0), bits(&want.1)));
                    assert_eq!((&got.2, &got.3), (&want.2, &want.3));
                }
                lost.push((gone(&want.0), want.0));
            }
            let same = lost[0].1 == lost[1].1;
            assert_eq!(
                same,
                !moved && !several,
                "only then are the methods the same"
            );
            if moved {
                assert!(
                    lost[0].0 > 10 && lost[1].0 == 0,
                    "{} {}",
                    lost[0].0,
                    lost[1].0
                );
            }
        }
    }

    /// A simulation without steps about the moons cannot play such a run, and
    /// says so before it starts.
    #[test]
    fn a_simulation_that_cannot_says_so() {
        struct Old;
        impl RingBackend for Old {
            type Error = String;
            fn advance(&mut self, _: u64) -> Result<(), String> {
                Ok(())
            }
            fn set_moon_mass(&mut self, _: f64) -> Result<(), String> {
                Ok(())
            }
            fn move_moon(&mut self, _: &MoonMove) -> Result<(), String> {
                Ok(())
            }
        }
        let header = Header::ring(12, 8).unwrap();
        let mut s = Session::record(Old, header, Receipt::default()).unwrap();
        s.move_moon([0.7, 0.0]).unwrap();
        s.frame(3).unwrap();
        assert_eq!(s.replay().unwrap().format_version(), 3, "the newest it has");
        let new = s.replay().unwrap().with_method(TracerMethod::AboutMoons);
        let bytes = new.unwrap().encode();
        let no = Session::open(&bytes, |_, _| Ok(Old)).err().unwrap();
        assert!(no.to_string().contains("no steps about a moon"), "{no}");
    }

    #[test]
    fn a_run_may_start_with_other_moons() {
        let (header, sc) = Header::ring_scenario(12, 8).unwrap();
        let ring = CpuRing::new(&sc, header.dt).unwrap();
        let at = |id, x: f64| {
            let m = MoonMove::circular(0, [x, 0.0], 1e-6);
            let (pos, vel) = (m.pos, m.vel);
            let mass = 1e-6;
            MoonState { id, mass, pos, vel }
        };
        let (by, list) = (Receipt::default(), vec![at(0, 0.6), at(1, 0.8)]);
        let mut s = Session::record_with_moons(ring, header, by, "two", list).unwrap();
        s.frame(20).unwrap();
        s.remove_moon(0).unwrap();
        s.frame(20).unwrap();
        let build = |r: &Replay, sc| CpuRing::new(&sc, r.header().dt);
        let mut p = Session::open(&s.encode().unwrap(), build).unwrap();
        p.frame(40).unwrap();
        assert!(p.is_finished());
        assert_eq!(p.moons(), s.moons());
        assert_eq!(p.moons().unwrap()[0].id, 1);
        let file = p.replay().unwrap();
        assert_eq!(
            (file.format_version(), file.method()),
            (5, TracerMethod::AboutMoons)
        );
    }
}
