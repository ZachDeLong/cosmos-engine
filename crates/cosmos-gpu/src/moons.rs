//! Prototype for ADR-040 (docs/SEVERAL-MOONS.md, not adopted): a ring that
//! feels several moons.
//!
//! [`MoonRing`] wraps a large ring in the compact form. While the run has only
//! its first moon, today's code runs it untouched. From the hand-over on, the
//! moons follow [`cosmos_reference::moons`] on the CPU in f64, and
//! [`wh_moons`] steps the same buffers: [`crate::compact`]'s arithmetic with a
//! loop over the moons in each kick, and the closest approach kept in units of
//! each moon's own marking distance.
//!
//! The viewer does not use this.

// `x == x` is the kernels' NaN test (as in `wh`), and kernels clamp by hand.
#![allow(clippy::eq_op, clippy::manual_clamp)]

use crate::GpuContext;
use crate::compact::{CAM, Compact, View, add_light, fill, groups};
use crate::context::Client;
use crate::ring::FUSE_MAX_STEPS;
use crate::ring_session::{GpuRing, GpuRingError};
use crate::wh::{CUBE, MAX_NEWTON, arg, closest2, turn_angle, upload_f32, upload_u32};
use cosmos_core::Vec3;
use cosmos_core::replay::{CloseRule, ENCOUNTER_HILL_FACTOR, MoonMove};
use cosmos_core::run4::{Event, MoonState, Run, Start, hash_moons};
use cosmos_core::scenario::Scenario;
use cosmos_core::session::RingBackend;
use cosmos_reference::moons::{Ended, Fate, Moon, Moons};
use cosmos_reference::wh::TwoBody;
use cubecl::prelude::*;
use cubecl::server::Handle;

/// Floats per moon and step: x, y, G m, G m / |r|³ and 1 / (marking distance)².
/// A slot with G m = 0 is skipped.
const ROW: usize = 5;

/// `wh_polar_compact` with `nm` moons per epoch in `moons` ([`ROW`]).
///
/// `near`: smallest (distance / marking distance)² to any moon. `flags` as in
/// the compact kernel, bits 9–31 counting steps with `near` under 1. With
/// `marking`, such a tracer is marked, and lost once its orbit fails.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
fn wh_moons(
    state: &mut [f32],
    params: &[f32],
    clock: &[u32],
    moons: &[f32],
    flags: &mut [u32],
    near: &mut [f32],
    ends: &[u32],
    cam: &[f32],
    image: &[Atomic<u32>],
    n: u32,
    k0: u32,
    eoff: u32,
    nb: u32,
    mbase: u32,
    dt: f32,
    nan: f32,
    #[comptime] nm: u32,
    #[comptime] marking: bool,
    #[comptime] draw: bool,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 4) as usize;
        let mut dr = state[b];
        let mut u = state[b + 1];
        let mut w = state[b + 2];
        let mut ph = state[b + 3];
        let r0 = params[b];
        let vc = params[b + 1];
        let h = params[b + 2];
        let cb = (i * 2) as usize;
        let turn0 = clock[cb];
        let rate = clock[cb + 1];
        let packed = flags[i as usize];
        let mut it_max = packed & 31u32;
        let mut failed = (packed >> 5u32) & 1u32;
        let mut nonfinite = (packed >> 6u32) & 1u32;
        let mut mark = (packed >> 7u32) & 3u32;
        let mut met = packed >> 9u32;
        let mut nmin = near[i as usize];
        let stride = nm * 5u32;

        let mut kb0 = k0;
        for bi in 0..nb {
            let kb1 = ends[(eoff + bi) as usize];

            // Position at kb0 and opening half kick. A moon may just have been
            // placed next to the tracer, so this distance counts too.
            let mut th = turn_angle(turn0 + kb0 * rate) + ph;
            let mut c = f32::cos(th);
            let mut s = f32::sin(th);
            let mut rr = r0 * (1.0f32 + dr);
            let mut ax = 0.0f32;
            let mut ay = 0.0f32;
            let row = (kb0 - mbase) * stride;
            #[unroll]
            for j in 0..nm {
                let m = (row + j * 5u32) as usize;
                if moons[m + 2] > 0.0f32 {
                    let dx = moons[m] - rr * c;
                    let dy = moons[m + 1] - rr * s;
                    let d2 = dx * dx + dy * dy;
                    let g = moons[m + 2] / (d2 * f32::sqrt(d2));
                    ax += dx * g - moons[m] * moons[m + 3];
                    ay += dy * g - moons[m + 1] * moons[m + 3];
                    let q = d2 * moons[m + 4];
                    if q < nmin {
                        nmin = q;
                    }
                }
            }
            let mut hk = 0.5f32 * dt / vc;
            if kb1 == kb0 {
                hk = 0.0f32;
            }
            u += (ax * c + ay * s) * hk;
            w += (ay * c - ax * s) * hk;

            // Where the last step ended.
            let mut rr0 = rr;
            let mut c0 = c;
            let mut s0 = s;

            for k in kb0..kb1 {
                // Drift: residual Kepler advance by h (units r₀, v_c).
                let r1 = 1.0f32 + dr;
                let dv = 2.0f32 * w + w * w + u * u;
                let di = -2.0f32 * dr / r1 - dv;
                let ia = 1.0f32 + di;
                let mut ok = ia > 0.0;
                let root = f32::sqrt(ia);
                let ec = dr + r1 * dv;
                let es = r1 * u * root;
                let dm = h * (di * root + di / (root + 1.0f32));
                let mut dz = dm;
                let mut iters = 0u32;
                let mut conv = false;
                if ok {
                    for _ in 0..MAX_NEWTON {
                        if !conv {
                            let sn = f32::sin(h + dz);
                            let cs = f32::cos(h + dz);
                            let delta = (dz - dm - ec * sn + es * (1.0f32 - cs))
                                / (1.0f32 - ec * cs + es * sn);
                            dz -= delta;
                            iters += 1;
                            if f32::abs(delta) <= 4.0f32 * 1.1920929e-7f32 * (1.0f32 + f32::abs(dz))
                            {
                                conv = true;
                            }
                        }
                    }
                }
                ok = ok && conv;
                if iters > it_max {
                    it_max = iters;
                }
                if ok {
                    let sn = f32::sin(h + dz);
                    let cs = f32::cos(h + dz);
                    let ec2 = ec * cs - es * sn;
                    let es2 = ec * sn + es * cs;
                    let rp = (-ec2 - di) / ia;
                    let up = es2 / ((1.0f32 + rp) * root);
                    let wp = (dr + r1 * w - rp) / (1.0f32 + rp);
                    let kk = 1.0f32 + f32::sqrt(1.0f32 - ec * ec - es * es);
                    let corr = 2.0f32 * (f32::atan(es2 / (kk - ec2)) - f32::atan(es / (kk - ec)));
                    dr = rp;
                    u = up;
                    w = wp;
                    ph = ph + dz + corr;
                } else {
                    failed = 1u32;
                    dr = nan;
                    u = dr;
                    w = dr;
                    ph = dr;
                }

                // Kick at k+1.
                th = turn_angle(turn0 + (k + 1) * rate) + ph;
                c = f32::cos(th);
                s = f32::sin(th);
                rr = r0 * (1.0f32 + dr);
                ax = 0.0f32;
                ay = 0.0f32;
                let mut q = 1.0e30f32;
                let row = (k + 1 - mbase) * stride;
                #[unroll]
                for j in 0..nm {
                    let m = (row + j * 5u32) as usize;
                    if moons[m + 2] > 0.0f32 {
                        let dx = moons[m] - rr * c;
                        let dy = moons[m + 1] - rr * s;
                        let was = (row + j * 5u32 - stride) as usize;
                        let ox = moons[was] - rr0 * c0;
                        let oy = moons[was + 1] - rr0 * s0;
                        let c2 = closest2(ox, oy, 0.0f32, dx, dy, 0.0f32) * moons[m + 4];
                        if c2 < q {
                            q = c2;
                        }
                        let d2 = dx * dx + dy * dy;
                        let g = moons[m + 2] / (d2 * f32::sqrt(d2));
                        ax += dx * g - moons[m] * moons[m + 3];
                        ay += dy * g - moons[m + 1] * moons[m + 3];
                    }
                }
                if q < 1.0f32 && met < 8388607u32 {
                    met += 1u32;
                }
                if q < nmin {
                    nmin = q;
                }
                rr0 = rr;
                c0 = c;
                s0 = s;
                hk = dt / vc;
                if k + 1 == kb1 {
                    hk = 0.5f32 * dt / vc;
                }
                u += (ax * c + ay * s) * hk;
                w += (ay * c - ax * s) * hk;
            }
            if !(dr == dr && u == u && w == w && ph == ph) {
                nonfinite = 1;
            }
            kb0 = kb1;
        }
        if comptime![marking] {
            if mark == 0u32 && nmin < 1.0f32 {
                mark = 1u32;
            }
            let finite = f32::abs(dr) < f32::MAX
                && f32::abs(u) < f32::MAX
                && f32::abs(w) < f32::MAX
                && f32::abs(ph) < f32::MAX;
            if mark > 0u32 && !finite {
                mark = 2u32;
                dr = nan;
                u = nan;
                w = nan;
                ph = nan;
                it_max = 0u32;
                failed = 0u32;
                nonfinite = 0u32;
                met = 0u32;
                nmin = f32::MAX;
            }
        }
        state[b] = dr;
        state[b + 1] = u;
        state[b + 2] = w;
        state[b + 3] = ph;
        flags[i as usize] =
            it_max + (failed << 5u32) + (nonfinite << 6u32) + (mark << 7u32) + (met << 9u32);
        near[i as usize] = nmin;
        if comptime![draw] {
            let th = turn_angle(turn0 + kb0 * rate) + ph;
            add_light(cam, image, r0 * (1.0f32 + dr), th, vc, u, w, mark);
        }
    }
}

// ------------------------------------------------------------------ host

/// Who moves the moons.
#[derive(Clone)]
enum Path {
    /// One moon: the shipped code, untouched.
    Shipped,
    /// One moon on the shipped exact orbit, stepped by [`wh_moons`]. Tests and
    /// timing only.
    OneMoon(TwoBody),
    Several(Moons),
}

/// A ring with any number of moons up to [`cosmos_reference::moons::MAX_MOONS`].
pub struct MoonRing {
    pub ring: GpuRing,
    path: Path,
    /// Whether [`wh_moons`] marks tracers.
    pub marking: bool,
    /// Image counters, and how many there are.
    image: Option<(Handle, usize)>,
}

/// Buffers and moons at one step.
pub struct Saved {
    ring: crate::ring::Snapshot,
    path: Path,
    marking: bool,
}

fn bad(e: impl std::fmt::Debug) -> GpuRingError {
    GpuRingError(format!("{e:?}"))
}

fn moon(m: &MoonState) -> Moon {
    Moon {
        id: m.id,
        gm: m.mass,
        r: Vec3::new(m.pos[0], m.pos[1], 0.0),
        v: Vec3::new(m.vel[0], m.vel[1], 0.0),
    }
}

impl MoonRing {
    /// The standard ring with its one moon, run by the shipped code.
    pub fn new(
        ctx: &GpuContext,
        sc: &Scenario,
        dt: f64,
        chunk: usize,
    ) -> Result<Self, GpuRingError> {
        Ok(Self {
            ring: GpuRing::compact(ctx, sc, dt, ENCOUNTER_HILL_FACTOR, chunk)?,
            path: Path::Shipped,
            marking: false,
            image: None,
        })
    }

    /// Start with these moons instead of the ring's own.
    pub fn with_moons(mut self, list: Vec<Moon>) -> Self {
        assert_eq!(self.ring.sim.step, 0);
        let sim = &self.ring.sim;
        let moons = Moons::new(sim.two_body.gm_central, sim.dt, list);
        self.take(Path::Several(moons), true);
        self
    }

    /// Step the one moon's ring with [`wh_moons`] (tests and timing).
    pub fn with_one_moon_kernel(mut self) -> Self {
        let marking = self.ring.sim.moon_moved();
        self.take(Path::OneMoon(self.ring.sim.two_body), marking);
        self
    }

    fn take(&mut self, path: Path, marking: bool) {
        for c in &self.store().chunks {
            fill(self.ring.client(), &c.emin, 0, c.n, f32::MAX.to_bits());
        }
        self.path = path;
        self.marking = marking;
    }

    /// The one moon as it is now, to be recorded and passed to
    /// [`MoonRing::hand_over`].
    pub fn first_moon(&self) -> Result<MoonState, GpuRingError> {
        let sim = &self.ring.sim;
        let t = sim.time() - sim.two_body.epoch;
        let (r, v) = sim.two_body.orbit.state(t).map_err(bad)?;
        Ok(MoonState {
            id: 0,
            mass: sim.moon_gm(),
            pos: [r.x, r.y],
            vel: [v.x, v.y],
        })
    }

    /// From here on the moons pull on each other. Tracers marked so far stay
    /// marked, and all are marked by the several-moon rule from now on.
    pub fn hand_over(&mut self, first: &MoonState) {
        let sim = &self.ring.sim;
        let moons = Moons::new(sim.two_body.gm_central, sim.dt, vec![moon(first)]);
        self.take(Path::Several(moons), true);
    }

    /// The moons, once there may be several.
    pub fn moons(&self) -> Option<&Moons> {
        match &self.path {
            Path::Several(m) => Some(m),
            _ => None,
        }
    }

    pub fn step(&self) -> u64 {
        self.ring.sim.step
    }

    fn store(&self) -> &Compact {
        self.ring.sim.compact.as_ref().expect("compact ring")
    }

    /// Moon rows for the steps from now through `steps` more, how many moons
    /// each has, and the moons that ended with the tick they ended at.
    fn rows(&mut self, steps: u64) -> (Vec<f32>, usize, Vec<(u64, Ended)>) {
        let sim = &self.ring.sim;
        let mut out = Vec::new();
        let mut ended = Vec::new();
        match &mut self.path {
            Path::Shipped => unreachable!("the shipped code makes its own"),
            Path::OneMoon(p) => {
                let (gm, limit) = (p.gm_secondary, sim.encounter_radius);
                for k in sim.step..=sim.step + steps {
                    let r = p.relative(k as f64 * sim.dt).expect("bound moon");
                    let ind = gm / (r.norm2() * r.norm());
                    let row = [r.x, r.y, gm, ind, 1.0 / (limit * limit)];
                    out.extend(row.map(|x| x as f32));
                }
                (out, 1, ended)
            }
            Path::Several(m) => {
                let slots: Vec<u32> = m.list.iter().map(|m| m.id).collect();
                let mut last: Vec<Vec3> = m.list.iter().map(|m| m.r).collect();
                for k in 0..=steps {
                    if k > 0 {
                        let now = m.step();
                        ended.extend(now.into_iter().map(|e| (sim.step + k, e)));
                    }
                    for (id, last) in slots.iter().zip(&mut last) {
                        let mut row = [last.x, last.y, 0.0, 0.0, 0.0];
                        if let Some(x) = m.get(*id).filter(|x| x.gm > 0.0) {
                            let limit = x.mark_radius(m.gm_central);
                            let ind = x.gm / (x.r.norm2() * x.r.norm());
                            row = [x.r.x, x.r.y, x.gm, ind, 1.0 / (limit * limit)];
                            *last = x.r;
                        }
                        out.extend(row.map(|x| x as f32));
                    }
                }
                if slots.is_empty() {
                    out.push(0.0);
                }
                (out, slots.len(), ended)
            }
        }
    }

    /// Step the recorded `batches`; with `view`, the last pass also draws it.
    /// Returns the moons that ended and the tick each ended at.
    pub fn advance(
        &mut self,
        batches: &[u64],
        view: Option<View>,
    ) -> Result<Vec<(u64, Ended)>, GpuRingError> {
        if matches!(self.path, Path::Shipped) {
            if let Some(v) = view {
                self.ring.sim.want_image(v);
            }
            self.ring.advance_batches(batches, true)?;
            return Ok(Vec::new());
        }
        let start = self.step();
        // (first batch end, batch count, steps) per dispatch, as in `compact`.
        let mut plan: Vec<(usize, usize, u64)> = Vec::new();
        let (mut ends, mut end) = (Vec::new(), start);
        for &b in batches.iter().filter(|&&b| b > 0) {
            end += b;
            match plan.last_mut() {
                Some((_, nb, s)) if *s + b <= FUSE_MAX_STEPS => {
                    *nb += 1;
                    *s += b;
                }
                _ => plan.push((ends.len(), 1, b)),
            }
            ends.push(end as u32);
        }
        if plan.is_empty() {
            return Ok(Vec::new());
        }
        let dt = self.ring.sim.dt;
        let (rows, nm, ended) = self.rows(end - start);
        let client = self.ring.client().clone();
        let canvas = view.map(|v| self.canvas(&client, &v, &rows, nm));
        let moons = upload_f32(&client, &rows);
        let ends_h = upload_u32(&client, &ends);
        let store = self.store();
        let none = (store.no_camera.clone(), store.no_image.clone(), 1);
        for c in &store.chunks {
            let mut k0 = start;
            for (d, &(first, nb, steps)) in plan.iter().enumerate() {
                let onto = canvas.as_ref().filter(|_| d + 1 == plan.len());
                let (cam, image, words) = onto.unwrap_or(&none);
                wh_moons::launch(
                    &client,
                    groups(c.n, CUBE),
                    CubeDim::new_1d(CUBE),
                    arg(&c.state, c.n * 4),
                    arg(&c.params, c.n * 4),
                    arg(&c.clock, c.n * 2),
                    arg(&moons, rows.len()),
                    arg(&c.flags, c.n),
                    arg(&c.emin, c.n),
                    arg(&ends_h, ends.len()),
                    arg(cam, CAM),
                    arg(image, *words),
                    c.n as u32,
                    k0 as u32,
                    first as u32,
                    nb as u32,
                    start as u32,
                    dt as f32,
                    f32::NAN,
                    nm as u32,
                    self.marking,
                    onto.is_some(),
                );
                k0 += steps;
            }
        }
        store.forget_image();
        self.ring.sim.step = end;
        Ok(ended)
    }

    /// A cleared image and the camera. Only the first moon hides tracers.
    fn canvas(
        &mut self,
        client: &Client,
        v: &View,
        rows: &[f32],
        nm: usize,
    ) -> (Handle, Handle, usize) {
        let words = v.size.0 as usize * v.size.1 as usize * 2;
        if self.image.as_ref().is_none_or(|(_, w)| *w != words) {
            self.image = Some((client.empty(words * 4), words));
        }
        let (image, _) = self.image.clone().expect("image");
        fill(client, &image, 0, words, 0);
        let mut cam = v.view_proj.to_vec();
        cam.extend_from_slice(&v.eye);
        let size = [v.size.0 as f32, v.size.1 as f32];
        cam.extend_from_slice(&[v.planet_radius, v.tau as f32, size[0], size[1]]);
        cam.extend_from_slice(&[v.radial as u32 as f32, v.gain]);
        if nm > 0 {
            let last = &rows[rows.len() - nm * ROW..];
            cam.extend_from_slice(&[last[0], last[1], 0.0, v.moon_radius]);
        }
        cam.resize(CAM, 0.0);
        (upload_f32(client, &cam), image, words)
    }

    /// The image the last drawing pass made, two planes of counters.
    pub fn image(&self) -> Option<&(Handle, usize)> {
        self.image.as_ref()
    }

    /// The moons as a run file spells them, in order.
    pub fn moon_states(&self) -> Vec<MoonState> {
        let list = self.moons().map_or(&[][..], |m| &m.list);
        let one = |m: &Moon| MoonState {
            id: m.id,
            mass: m.gm,
            pos: [m.r.x, m.r.y],
            vel: [m.v.x, m.v.y],
        };
        list.iter().map(one).collect()
    }

    /// Add a moon, or change one that is there, at the present step.
    pub fn put_moon(&mut self, m: &MoonState) -> Result<(), GpuRingError> {
        match &mut self.path {
            Path::Several(moons) => {
                match moons.get_mut(m.id) {
                    Some(old) => *old = moon(m),
                    None => moons.list.push(moon(m)),
                }
                Ok(())
            }
            _ => Err(bad("only one moon so far")),
        }
    }

    pub fn save(&mut self) -> Option<Saved> {
        let client = self.ring.client().clone();
        Some(Saved {
            ring: self.ring.sim.snapshot(&client)?,
            path: self.path.clone(),
            marking: self.marking,
        })
    }

    pub fn restore(&mut self, s: &Saved) {
        let client = self.ring.client().clone();
        self.ring.sim.restore(&client, &s.ring);
        self.path = s.path.clone();
        self.marking = s.marking;
    }

    /// Every tracer's planet-centred position and velocity in f64.
    pub fn read_cartesian(&self) -> Vec<(Vec3, Vec3)> {
        let (sim, client) = (&self.ring.sim, self.ring.client());
        let mut out = Vec::with_capacity(sim.n);
        for c in &self.store().chunks {
            let st = crate::wh::read_f32(client, &c.state, c.n * 4);
            let pa = crate::wh::read_f32(client, &c.params, c.n * 4);
            let cl = crate::wh::read_u32(client, &c.clock, c.n * 2);
            for i in 0..c.n {
                let turns = cl[2 * i].wrapping_add((sim.step as u32).wrapping_mul(cl[2 * i + 1]));
                let [dr, u, w, ph] = [0, 1, 2, 3].map(|k| st[4 * i + k] as f64);
                let (r0, vc) = (pa[4 * i] as f64, pa[4 * i + 1] as f64);
                let th = turns as f64 / 4294967296.0 * std::f64::consts::TAU + ph;
                let (s, c) = th.sin_cos();
                let (r, vr, vt) = (r0 * (1.0 + dr), u * vc, (1.0 + w) * vc);
                out.push((
                    Vec3::new(r * c, r * s, 0.0),
                    Vec3::new(vr * c - vt * s, vr * s + vt * c, 0.0),
                ));
            }
        }
        out
    }
}

/// How the run file spells the end of a moon.
pub fn ended_event(tick: u64, e: Ended) -> Event {
    use cosmos_core::run4::End;
    let how = match e.fate {
        Fate::Merged { into } => End::Merged { into },
        Fate::HitPlanet => End::HitPlanet,
        Fate::Escaped => End::Escaped,
    };
    Event::Ended {
        tick,
        id: e.id,
        how,
    }
}

/// Replay a format 4 run to its end. Every recorded end of a moon and the
/// moons' final states are checked against what happens now.
pub fn play(ctx: &GpuContext, run: &Run, chunk: usize) -> Result<MoonRing, GpuRingError> {
    let sc = run.scenario().map_err(bad)?;
    let mut ring = MoonRing::new(ctx, &sc, run.header.dt, chunk)?;
    drop(sc);
    if let Start::Moons(list) = &run.start {
        ring = ring.with_moons(list.iter().map(moon).collect());
    }
    let mut due: Vec<Event> = Vec::new();
    for e in &run.events {
        if !matches!(e, Event::Ended { .. }) && !due.is_empty() {
            return Err(GpuRingError(format!("not in the file: {:?}", due[0])));
        }
        match *e {
            Event::Advance { steps } => {
                let ended = ring.advance(&[steps], None)?;
                due = ended.into_iter().map(|(t, e)| ended_event(t, e)).collect();
            }
            Event::Ended { .. } => {
                if due.first() != Some(e) {
                    return Err(GpuRingError(format!("did not happen again: {e:?}")));
                }
                due.remove(0);
            }
            Event::HandOver { ref first, .. } => ring.hand_over(first),
            Event::Add { ref moon, .. } => ring.put_moon(moon)?,
            Event::Mass { id, after, .. } => match &mut ring.path {
                Path::Several(m) => m.get_mut(id).ok_or_else(|| bad(e))?.gm = after,
                _ => ring.ring.set_moon_mass(after)?,
            },
            Event::Move { tick, id, pos, vel } => match &mut ring.path {
                Path::Several(m) => {
                    let m = m.get_mut(id).ok_or_else(|| bad(e))?;
                    m.r = Vec3::new(pos[0], pos[1], 0.0);
                    m.v = Vec3::new(vel[0], vel[1], 0.0);
                }
                _ => ring.ring.move_moon(&MoonMove {
                    tick,
                    pos,
                    vel,
                    close: CloseRule::Mark,
                })?,
            },
            Event::Remove { id, .. } => match &mut ring.path {
                Path::Several(m) => m.list.retain(|m| m.id != id),
                _ => return Err(bad(e)),
            },
        }
    }
    if let Some(e) = due.first() {
        return Err(GpuRingError(format!("not in the file: {e:?}")));
    }
    if hash_moons(&ring.moon_states()) != run.moons_hash {
        return Err(GpuRingError("the moons did not end where they did".into()));
    }
    Ok(ring)
}
