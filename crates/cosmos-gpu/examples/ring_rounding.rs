//! Does the card round the ring's steps in the same way every time?
//! (research/notes/ring-rounding.md)
//!
//! ```text
//! cargo run --release -p cosmos-gpu --example ring_rounding -- ...
//!
//! list [WORD...]                 the names of the kernels
//! kernels SECONDS [WORD...]      all of them, or those whose name has a WORD (or ends
//!                                with it: 'solid-1 large$'), each for so long at most
//! run STEPS TRACERS solid|about|spray FILE    a long live run, replayed, and saved
//! replay FILE                    that run again, in this process
//!
//! For a release, and for a new driver: what a player meets first, a run, and that
//! run in a new process. About 25 minutes.
//!
//! kernels 60 solid-1 solid-2 solid-3 about-1 untouched spray
//! run 500000 1000000 solid ring.run
//! replay ring.run
//! run 60000 1000000 spray spray.run
//! replay spray.run
//! ```
//!
//! **What is wanted:** `0 of ... otherwise` with `other versions tried from ...`
//! below it for every kernel, and `0 of 200 places differ`. Without the second line
//! the first says little: give that kernel more time. Nothing else should use the
//! card meanwhile. It can look like a trial, though it changes no result.
//!
//! After some seconds of use the driver may run another compiled version of a
//! kernel, and nothing in CubeCL or naga forbids that version to round otherwise
//! (`belt_rounding` shows it for the asteroid belt). A saved run replays to the
//! same bits only if both give the same.
//!
//! **`kernels`.** From one saved state the same steps again and again, one call
//! with a single step and one with three recorded batches fused, and the checksum
//! of every word that a step changes. If a result is not the first one, it says
//! when, how many particles differ, in which words and by how many units in the
//! last place. The state has particles for every branch: near a moon, hit,
//! marked, lost, thrown far out.
//!
//! **Whether the version changed.** That a kernel's results are all the same means
//! something only if the driver has run another version meanwhile. The card's own
//! clock times each call to a fraction of a percent, and each version has a pace of
//! its own. On an RTX 5060 Ti with driver 621.47 there comes a moment, 4 s or much
//! later, from which the driver tries others: three for 0.2 s each, the first again
//! for 0.8 s, three more, and then it stays with one. SECONDS is how long to wait
//! for that; 60 is good.
//! `RAW=FILE` writes down every call: its number, result, microseconds, seconds. `pace
//! FILE...` tells what such files say.
//! `FPS=60` makes only so many calls a second, as a window does.
//! `LOOSE=1` is a control for `spray`: the same kernels without what fixes how they
//! round. They must come out otherwise after some seconds, or a clean result without
//! this says little.
//!
//! **`run`.** A run as in the window: a step or a few in each frame, each drawn. Six
//! equal parts: the moon left alone, a throw, two moons, eight, another throw, two.
//! It is replayed as it is played back and as it is sought, twice each, and compared
//! at 200 places. `replay` does that in a new process. Each part should last 20 s,
//! so that the driver tries its versions. `spray` throws one moon in every part, at
//! a ring that stops what splashes off it, each time as dense as another.

use cosmos_core::Vec3;
use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Header, MoonMove, Receipt, Replay};
use cosmos_core::run4::{MoonEvent, MoonState, TracerMethod};
use cosmos_core::scenario::Scenario;
use cosmos_core::session::{RingBackend, Session};
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::{CHUNK, View};
use cosmos_gpu::contacts::plan;
use cosmos_gpu::ring_session::{GpuRing, GpuRingError, SeekCandidates};
use cosmos_reference::moons::Moon;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

const N: u64 = 1_000_000;
/// Steps before the state that is kept: long enough for a moon thrown inwards to
/// go through the ring.
const SETTLE: u64 = 400;

/// How a pass draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Draw {
    No,
    Quick,
    /// Every particle on its way through the coming step (solid moons).
    Fine,
}

/// Which kernels step the ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    /// The ring's own moon, never moved.
    Untouched,
    /// The same, moved by the rule of files from before several moons.
    MovedByKicks,
    /// So many moons, by a method.
    Moons(TracerMethod, usize),
    /// One solid moon in a ring that stops the spray, in the middle of a hit.
    Spray,
}

#[derive(Clone, Copy, Debug)]
struct Case {
    by: By,
    /// In the form for large rings, and drawn by the pass that steps.
    large: bool,
    draw: Draw,
    /// As a seek steps a plain ring.
    seek: bool,
}

impl Case {
    fn name(&self) -> String {
        let by = match self.by {
            By::Untouched => "untouched".into(),
            By::MovedByKicks => "moved-old".into(),
            By::Moons(TracerMethod::Kicks, k) => format!("kicks-{k}"),
            By::Moons(TracerMethod::AboutMoons, k) => format!("about-{k}"),
            By::Moons(TracerMethod::Solid, k) => format!("solid-{k}"),
            By::Spray => "spray".into(),
        };
        let form = if self.large { "large" } else { "plain" };
        let seek = if self.seek { " seek" } else { "" };
        let draw = match self.draw {
            Draw::No => "",
            Draw::Quick => " drawn",
            Draw::Fine => " drawn-finely",
        };
        format!("{by} {form}{seek}{draw}")
    }

    fn all() -> Vec<Self> {
        let mut all = Vec::new();
        for by in [By::Untouched, By::MovedByKicks] {
            let one = |large, seek, draw| Case {
                by,
                large,
                draw,
                seek,
            };
            all.extend([
                one(false, false, Draw::No),
                one(false, true, Draw::No),
                one(false, true, Draw::Quick),
                one(true, false, Draw::No),
                one(true, false, Draw::Quick),
            ]);
        }
        for method in [
            TracerMethod::AboutMoons,
            TracerMethod::Solid,
            TracerMethod::Kicks,
        ] {
            for k in [1, 2, 3, 4, 5, 6, 7, 8, 0] {
                let one = |large, draw| Case {
                    by: By::Moons(method, k),
                    large,
                    draw,
                    seek: false,
                };
                all.extend([
                    one(false, Draw::No),
                    one(true, Draw::No),
                    one(true, Draw::Quick),
                ]);
                if method == TracerMethod::Solid {
                    all.push(one(true, Draw::Fine));
                }
            }
        }
        for (large, draw) in [
            (false, Draw::No),
            (true, Draw::No),
            (true, Draw::Quick),
            (true, Draw::Fine),
        ] {
            all.push(Case {
                by: By::Spray,
                large,
                draw,
                seek: false,
            });
        }
        all
    }
}

fn at(id: u32, gm: f64, d: f64, turn: f64) -> Moon {
    let (s, c) = (turn * std::f64::consts::TAU).sin_cos();
    Moon::circular(id, gm, Vec3::new(d * c, d * s, 0.0), 1.0)
}

/// `k` moons: a heavy one thrown inwards through the ring, one in the ring that is
/// as heavy as the ring's own, and light ones between them.
fn moons(k: usize) -> Vec<MoonState> {
    let mut first = at(0, 1e-4, 0.95, 0.0);
    first.v += Vec3::new(-0.28, 0.0, 0.0);
    let far = [0.70, 0.52, 0.62, 0.80, 0.57, 0.75, 0.86];
    let more = far.iter().enumerate().map(|(i, &d)| {
        let gm = if i == 0 { 1e-5 } else { 1e-6 };
        at(i as u32 + 1, gm, d, 0.31 * (i + 1) as f64)
    });
    let all = std::iter::once(first).chain(more).take(k);
    all.map(|m| m.state()).collect()
}

fn view(tau: f64) -> View {
    let mut m = [0.0f32; 16];
    (m[0], m[5], m[9], m[15]) = (0.9, 0.7, 0.6, 1.0);
    View {
        view_proj: m,
        eye: [0.0, -40.0, 50.0],
        planet_radius: 0.3,
        moon_radius: 0.022,
        tau,
        size: (640, 400),
        radial: false,
        gain: 10.0,
    }
}

/// The ring at the state that everything starts from.
fn begin(ctx: &GpuContext, sc: &Scenario, dt: f64, case: Case) -> GpuRing {
    let mut ring = match case.large {
        true => GpuRing::compact(ctx, sc, dt, ENCOUNTER_HILL_FACTOR, CHUNK),
        false => GpuRing::plain(ctx, sc, dt, ENCOUNTER_HILL_FACTOR, None),
    }
    .expect("a ring");
    if case.seek {
        ring.mode = SeekCandidates::QUALIFIED.replay_mode();
    }
    match case.by {
        By::Untouched => {
            ring.advance(1000).expect("steps");
            ring.set_moon_mass(3e-4).expect("a mass");
            ring.advance(1000).expect("steps");
        }
        By::MovedByKicks => {
            ring.set_method(TracerMethod::Kicks).expect("a method");
            ring.advance(100).expect("steps");
            let mass = 1e-4;
            ring.set_moon_mass(mass).expect("a mass");
            let throw = MoonMove::thrown(ring.sim.step, [0.95, 0.0], [-0.28, 0.0], mass);
            ring.move_moon(&throw).expect("a throw");
            (0..SETTLE).for_each(|_| ring.advance(1).expect("steps"));
        }
        By::Spray => {
            ring.set_method(TracerMethod::Solid).expect("a method");
            ring.start_moons(&moons(1)).expect("a moon");
            // An old ring, through which the moon has often gone.
            ring.advance(1_100).expect("steps");
            let hits = |ring: &GpuRing| plan(ring.sim.moons().expect("moons")).is_some();
            while hits(&ring) {
                ring.advance(1).expect("steps");
            }
            ring.sim.set_density(0.3).expect("a density");
            // Until it has been in the ring for two steps.
            while !hits(&ring) {
                ring.advance(1).expect("steps");
            }
            ring.advance(2).expect("steps");
            assert!(hits(&ring), "it is through already");
        }
        By::Moons(method, k) => {
            ring.set_method(method).expect("a method");
            // With no moon left, what two have done to the ring is still there.
            let had = if k == 0 { 2 } else { k };
            let list = moons(had);
            // The first one goes through fast at first. A solid one goes forwards, and
            // faster than any throw is allowed to be, so that some of what it hits
            // flies off for good.
            let mut start = list.clone();
            (start[0].pos, start[0].vel) = match method {
                TracerMethod::Solid => ([0.6, 0.0], [0.0, 2.3]),
                _ => {
                    let fast = MoonMove::thrown(0, [0.95, 0.0], [-1.0, 0.0], 1e-4);
                    (fast.pos, fast.vel)
                }
            };
            ring.start_moons(&start).expect("moons");
            let client = ring.client().clone();
            let about = method == TracerMethod::AboutMoons;
            // A kick as in old files throws some out of any orbit, which steps about
            // the moons then have to follow.
            let kick = |ring: &mut GpuRing| {
                if about {
                    ring.sim.use_near_kernel(&client, false);
                }
                ring.advance(1).expect("steps");
                if about {
                    ring.sim.use_near_kernel(&client, true);
                }
            };
            for _ in 0..18 {
                kick(&mut ring);
                ring.advance(1).expect("steps");
            }
            let (tick, first) = (ring.sim.step, list[0]);
            let back = MoonEvent::Move {
                tick,
                id: 0,
                pos: first.pos,
                vel: first.vel,
            };
            ring.moon_event(&back).expect("a throw");
            // Until two of them are about to touch.
            let count = |ring: &GpuRing| ring.moons().expect("several moons").len();
            let mut kept = ring.sim.snapshot(&client).expect("a copy");
            for _ in 0..SETTLE / 20 {
                ring.advance(20).expect("steps");
                if count(&ring) < had {
                    ring.sim.restore(&client, &kept);
                    break;
                }
                kept = ring.sim.snapshot(&client).expect("a copy");
            }
            kick(&mut ring);
            let left = ring.moons().expect("several moons");
            assert_eq!(left.len(), had, "another number of moons");
            let tick = ring.sim.step;
            for m in left.iter().filter(|_| k == 0) {
                let e = MoonEvent::Remove { tick, id: m.id };
                ring.moon_event(&e).expect("a moon less");
            }
        }
    }
    ring.take_ended();
    ring.sim.draw_finely(case.draw == Draw::Fine);
    ring
}

/// What is done again and again: one step, and then three batches in one pass
/// where the ring fuses them.
fn go(ring: &mut GpuRing, case: Case) {
    let v = view(if case.draw == Draw::Fine { 0.05 } else { 0.0 });
    for batches in [&[1u64][..], &[3, 1, 4]] {
        if case.large && case.draw != Draw::No {
            ring.sim.want_image(v);
        }
        if case.large || case.seek {
            let drawn = case.draw != Draw::No;
            ring.advance_batches(batches, drawn).expect("steps");
        } else {
            for &b in batches {
                ring.advance(b).expect("steps");
            }
        }
    }
}

/// Every word that a step changes, by name, with how many each particle has.
fn words(ring: &GpuRing) -> Vec<(&'static str, usize, Vec<u32>)> {
    let c = ring.client();
    let sim = &ring.sim;
    let bits = |x: f32| x.to_bits();
    let four = |x: Vec<[f32; 4]>| x.into_iter().flatten().map(bits).collect::<Vec<_>>();
    let mut all = vec![
        ("state", 4, four(sim.read_state(c))),
        (
            "closest",
            1,
            sim.read_enc_min(c).into_iter().map(bits).collect(),
        ),
        ("warnings", 8, sim.read_diag(c)),
    ];
    if let Some(t) = sim.read_tilts(c) {
        all.push(("tilt", 1, t));
    }
    if !sim.is_compact() {
        for (name, h) in [("place", &sim.out_pos), ("speed", &sim.out_vel)] {
            let b = c.read_one(h.clone()).expect("outputs");
            let w = b.as_chunks::<4>().0[..sim.n * 4].iter();
            all.push((name, 4, w.map(|w| u32::from_le_bytes(*w)).collect()));
        }
    }
    all
}

/// How many particles of the state there are for each branch.
fn crowd(ring: &GpuRing) -> String {
    let c = ring.client();
    let (state, params) = (ring.sim.read_state(c), ring.sim.read_params(c));
    let diag = ring.sim.read_diag(c);
    let turned = ring.sim.read_tilts(c);
    let hit = turned.map_or(0, |t| t.iter().filter(|&&t| t > 0).count());
    let marked = diag.chunks(8).filter(|d| d[7] == 1).count();
    let met = diag.chunks(8).filter(|d| d[3] > 0).count();
    let (mut lost, mut loose, mut far) = (0, 0, 0);
    for (s, p) in state.iter().zip(&params) {
        let [dr, u, w] = [s[0] as f64, s[1] as f64, s[2] as f64];
        let (d, vc) = (p[0] as f64 * (1.0 + dr), p[1] as f64);
        let over_a = 2.0 / d - vc * vc * (u * u + (1.0 + w) * (1.0 + w));
        match over_a {
            a if a.is_nan() => lost += 1,
            a if a <= 0.0 => loose += 1,
            a if !(1.0 / 0.9..1.0 / 0.5).contains(&a) => far += 1,
            _ => {}
        }
    }
    let gm: Vec<f64> = ring.sim.shown_moons(0.0).iter().map(|m| m.gm).collect();
    format!(
        "step {}, {met} met a moon, {marked} marked, {hit} hit, {lost} lost, {loose} loose, \
         {far} far out, moons {gm:?}",
        ring.sim.step
    )
}

/// How `now` differs from `was`.
fn tell(
    now: &[(&'static str, usize, Vec<u32>)],
    was: &[(&'static str, usize, Vec<u32>)],
) -> String {
    let n = now[0].2.len() / now[0].1;
    let mut any = vec![false; n];
    let mut out = String::new();
    for ((name, each, a), (_, _, b)) in now.iter().zip(was) {
        let (mut off, mut count) = ([0usize; 3], vec![0usize; *each]);
        for (i, (a, b)) in a.iter().zip(b).enumerate().filter(|(_, (a, b))| a != b) {
            any[i / each] = true;
            count[i % each] += 1;
            off[match (*a as i32).wrapping_sub(*b as i32).unsigned_abs() {
                1 => 0,
                2..=15 => 1,
                _ => 2,
            }] += 1;
        }
        if off != [0; 3] {
            write!(
                out,
                "; {name}: words {count:?}, by 1, 2 to 15 and more units {off:?}"
            )
            .expect("text");
        }
    }
    let differ = any.iter().filter(|x| **x).count();
    format!("{differ} particles{out}")
}

/// How long each call took, and the driver's trials of other versions among them.
#[derive(Default)]
struct Pace {
    /// Seconds since the first call, and microseconds.
    calls: Vec<(f64, f64)>,
    /// Trials that begin before this have been looked for.
    looked: f64,
    best: Option<Trials>,
}

/// The driver tries versions for 0.2 to 0.6 s each: three from `at` on, and most
/// often three more from 1.4 s later on. By how much slower than usual the first
/// two were, the slower and faster of the second three, and the calls after that.
#[derive(Clone, Copy)]
struct Trials {
    at: f64,
    usual: f64,
    first: [f64; 2],
    second: [f64; 2],
    then: f64,
    /// How far the first one stands out from what changed anyway.
    clear: f64,
}

impl Trials {
    fn second_too(&self) -> bool {
        self.second[0].max(self.second[1]) > 0.01 + (self.first[0] - self.clear)
    }
}

impl Pace {
    fn push(&mut self, now: f64, us: f64) {
        self.calls.push((now, us));
    }

    /// The time of a call from `a` to `b`: what the fastest tenth stays below. Other
    /// work on the card makes calls slower and never faster.
    fn usual(&self, a: f64, b: f64) -> Option<f64> {
        let [i, j] = [a, b].map(|t| self.calls.partition_point(|c| c.0 < t));
        let mut all: Vec<f64> = self.calls[i..j].iter().map(|c| c.1).collect();
        all.sort_by(f64::total_cmp);
        (all.len() > 3).then(|| all[all.len() / 10])
    }

    /// The share of the time in which even the fastest calls were much slower than
    /// usual. The trials alone make up a twentieth at most.
    fn disturbed(&self) -> f64 {
        let end = self.calls.last().map_or(0.0, |c| c.0);
        let parts = (0..(end * 5.0) as u64).map(|k| k as f64 * 0.2);
        let mut all: Vec<f64> = parts.filter_map(|t| self.usual(t, t + 0.2)).collect();
        let usual = middle(&mut all);
        let slow = all.iter().filter(|us| **us > 1.1 * usual).count();
        slow as f64 / all.len().max(1) as f64
    }

    fn at(&self, t: f64) -> Option<Trials> {
        let far = |a: f64, b: f64| self.usual(t + a, t + b);
        let (before, between) = (far(-0.5, -0.02)?, far(0.62, 1.35)?);
        let usual = 0.5 * (before + between);
        let slower = |a, b| Some(far(a, b)? / usual - 1.0);
        let then = slower(2.4, 2.9)?;
        let first = [slower(0.02, 0.18)?, slower(0.22, 0.38)?];
        Some(Trials {
            at: t,
            usual,
            first,
            second: [slower(1.42, 1.58)?, slower(1.84, 2.14)?],
            then,
            clear: first[0] - 2.0 * (before / between - 1.0).abs(),
        })
    }

    /// The clearest trials so far, if there were any.
    fn trials(&mut self) -> Option<Trials> {
        let end = self.calls.last().map_or(0.0, |c| c.0) - 2.9;
        self.looked = self.looked.max(0.6);
        while self.looked < end {
            let new = self.at(self.looked);
            let more = |t: &Trials| t.clear.min(1.2) + 1.2 * t.second[1].clamp(0.0, 1.0);
            // Two versions never have one pace. Something else on the card does.
            let two = |t: &Trials| (t.first[0] - t.first[1]).abs() > 0.012;
            let real = |t: &Trials| t.clear > 0.02 && two(t);
            if new.is_some_and(|n| real(&n) && self.best.is_none_or(|b| more(&n) > more(&b))) {
                self.best = new;
            }
            self.looked += 0.02;
        }
        self.best
    }

    fn tell(&mut self) -> String {
        let much = self.disturbed();
        let other = match much > 0.08 {
            true => format!(
                "\n    something else used the card for {:.0}% of the time: run it again to be sure",
                100.0 * much
            ),
            false => String::new(),
        };
        let Some(t) = self.trials() else {
            return format!("no trial of another version seen{other}");
        };
        let share = |x: f64| format!("{:+.1}%", 100.0 * x);
        let second = match t.second_too() {
            true => format!(", then {} and {}", share(t.second[0]), share(t.second[1])),
            false => ", no second round".into(),
        };
        format!(
            "other versions tried from {:.1} s on, {} and {} slower than the usual {:.0} us{second}; \
             in the end {}{other}",
            t.at,
            share(t.first[0]),
            share(t.first[1]),
            t.usual,
            share(t.then)
        )
    }
}

/// The median.
fn middle(all: &mut [f64]) -> f64 {
    all.sort_by(f64::total_cmp);
    all.get(all.len() / 2).copied().unwrap_or(0.0)
}

/// One bit of one particle is another one: that must be seen, and said rightly.
fn notices_a_bit(ring: &mut GpuRing) {
    let client = ring.client().clone();
    let (want, was) = (ring.sim.checksum_live(&client), words(ring));
    let [good, bad] = [0; 2].map(|_| ring.sim.snapshot(&client).expect("a copy"));
    ring.sim.corrupt_snapshot_word(&client, &bad, 0, 0);
    ring.sim.restore(&client, &bad);
    let (got, told) = (ring.sim.checksum_live(&client), tell(&words(ring), &was));
    let right = "1 particles; state: words [1, 0, 0, 0], by 1, 2 to 15 and more units [1, 0, 0]";
    assert!(got != want && told == right, "a wrong bit: {told}");
    ring.sim.restore(&client, &good);
    assert_eq!(ring.sim.checksum_live(&client), want);
    println!("one wrong bit in one particle is noticed");
}

fn kernels(ctx: &GpuContext, seconds: f64, words_of: &[String]) {
    let mut raw = std::env::var("RAW")
        .ok()
        .map(|f| std::io::BufWriter::new(std::fs::File::create(f).expect("a file")));
    let (h, sc) = Header::ring_scenario(77, N).expect("a ring");
    let client = &ctx.client;
    let fps: Option<f64> = std::env::var("FPS").ok().and_then(|f| f.parse().ok());
    let begun = Instant::now();
    let mut checked = false;
    for case in wanted(words_of) {
        let name = case.name();
        let mut ring = begin(ctx, &sc, h.dt, case);
        let from = ring.sim.snapshot(client).expect("a copy");
        let crowd = crowd(&ring);
        if !checked {
            notices_a_bit(&mut ring);
            checked = true;
        }
        let start = begun.elapsed().as_secs_f64();
        let t0 = Instant::now();
        let mut first = None;
        let mut others: BTreeMap<u64, (String, Vec<[usize; 2]>, f64)> = BTreeMap::new();
        let mut pace = Pace::default();
        let mut round = 0;
        loop {
            // Until some seconds after the trials. Some kernels have one round only. And
            // something else on the card can look like a trial, so not too soon.
            let over = |t: Trials| {
                let long = if t.second_too() { 7.0 } else { 15.0 };
                t0.elapsed().as_secs_f64() > f64::max(25.0, t.at + long)
            };
            let enough =
                round % 200 == 0 && pace.trials().is_some_and(over) && pace.disturbed() < 0.08;
            if t0.elapsed().as_secs_f64() > seconds || enough {
                break;
            }
            if let Some(fps) = fps {
                let due = Duration::from_secs_f64(round as f64 / fps);
                std::thread::sleep(due.saturating_sub(t0.elapsed()));
            }
            ring.sim.restore(client, &from);
            let window = client.profile_start().expect("a clock");
            go(&mut ring, case);
            let took = client.profile_end(window).expect("a clock");
            let sum = ring.sim.checksum_live(client);
            let took = cubecl::future::block_on(took.resolve());
            let us = took.map_or(0.0, |t| t.duration().as_secs_f64() * 1e6);
            let now = t0.elapsed().as_secs_f64();
            if let Some(raw) = &mut raw {
                writeln!(raw, "{name},{round},{sum:016x},{us:.1},{now:.4}").expect("written");
            }
            pace.push(now, us);
            match &first {
                None => first = Some((sum, words(&ring))),
                Some((want, _)) if *want == sum => {}
                Some((_, was)) => {
                    let new = || (tell(&words(&ring), was), vec![], now);
                    let spells = &mut others.entry(sum).or_insert_with(new).1;
                    match spells.last_mut() {
                        Some(s) if s[1] + 1 == round => s[1] = round,
                        _ => spells.push([round; 2]),
                    }
                }
            }
            round += 1;
        }
        let otherwise: usize = others
            .values()
            .flat_map(|o| &o.1)
            .map(|s| s[1] - s[0] + 1)
            .sum();
        println!(
            "{name}: {otherwise} of {round} otherwise in {:.0} s from {start:.0} s on ({crowd}), first {:016x}",
            t0.elapsed().as_secs_f64(),
            first.as_ref().map_or(0, |f| f.0),
        );
        for (sum, (how, spells, when)) in &others {
            println!("    {sum:016x} from {when:.2} s, rounds {spells:?}: {how}");
        }
        println!("    {}", pace.tell());
    }
}

/// The ring's checksum at some ticks of a run.
type Sums = Vec<(u64, u64)>;

fn sum(s: &Session<GpuRing>) -> u64 {
    s.backend().sim.checksum_live(s.backend().client())
}

/// The parts of [`live`], equally long.
const PARTS: u64 = 6;

/// The same for a ring that stops the spray: a throw, and another density.
fn spray(s: &mut Session<GpuRing>, part: u64) {
    let turn = 0.17 * part as f64 * std::f64::consts::TAU;
    let (y, x) = turn.sin_cos();
    let throw = s.throw_moon_of(0, [0.95 * x, 0.95 * y], [-0.28 * x, -0.28 * y]);
    throw.expect("a throw");
    let depth = [0.3, 1.2, 0.1, 0.0, 0.5][part as usize - 1];
    s.set_density(depth).expect("a density");
}

/// What a player does at the start of a part.
fn act(s: &mut Session<GpuRing>, part: u64) {
    let still = [0.0, 0.0];
    let on = |d: f64, turn: f64| {
        let (s, c) = (turn * std::f64::consts::TAU).sin_cos();
        [d * c, d * s]
    };
    let many = |s: &Session<GpuRing>| s.moons().map_or(1, |m| m.len());
    let say = |done: Result<(), _>| {
        if let Err(e) = done {
            println!("    part {part}: not possible: {e}");
        }
    };
    match part {
        1 => say(s.throw_moon_of(0, [0.95, 0.0], [-0.28, 0.0])),
        2 => say(s.add_moon(1e-5, on(0.7, 0.31), still).map(|_| ())),
        3 => {
            let far = [0.52, 0.62, 0.80, 0.57, 0.75, 0.86];
            for (k, d) in far.into_iter().enumerate() {
                say(s.add_moon(1e-6, on(d, 0.31 * k as f64), still).map(|_| ()));
            }
        }
        4 => {
            let last = s.moons().and_then(|m| m.last().map(|m| m.id));
            if let Some(id) = last {
                say(s.edit_mass_of(id, 1e-4).map(|_| ()));
                say(s.throw_moon_of(id, [0.0, 0.9], [0.1, -0.2]));
            }
        }
        _ => {
            while many(s) > 2 {
                let first = s.moons().and_then(|m| m.first().map(|m| m.id));
                say(s.remove_moon(first.expect("a moon")));
            }
        }
    }
}

/// Ask a large ring for a picture with its next steps.
fn see(s: &Session<GpuRing>, finely: bool) {
    let sim = &s.backend().sim;
    if sim.is_compact() {
        sim.draw_finely(finely);
        sim.want_image(view(0.05));
    }
}

/// A live run of `steps` steps, and its sums.
fn live(ctx: &GpuContext, steps: u64, n: u64, what: &str) -> (Vec<u8>, Sums) {
    let (header, sc) = Header::ring_scenario(501, n).expect("a ring");
    let ring = GpuRing::for_record(ctx, &header, &sc).expect("a ring");
    drop(sc);
    let mut s = Session::record(ring, header, Receipt::default()).expect("a run");
    let method = match what {
        "solid" | "spray" => TracerMethod::Solid,
        _ => TracerMethod::AboutMoons,
    };
    s.use_method(method).expect("a method");
    let client = ctx.client.clone();
    let (each, every) = (steps / PARTS, steps / 200);
    let (mut sums, mut frame, mut next) = (Vec::new(), 0u64, every);
    let begun = Instant::now();
    for part in 0..PARTS {
        match part {
            0 => {}
            _ if what == "spray" => spray(&mut s, part),
            _ => act(&mut s, part),
        }
        let had = s.moons().map_or(1, |m| m.len());
        let (t, mut pace) = (Instant::now(), Pace::default());
        let end = each * (part + 1);
        while s.tick() < end {
            // Mostly a step in a frame, and sometimes several, as when a run is fast.
            let batch = [1, 1, 1, 2, 1, 1, 8, 1, 3, 1][(frame % 10) as usize];
            see(&s, part % 2 == 1);
            let window = client.profile_start().expect("a clock");
            s.frame(batch).expect("steps");
            let took = client.profile_end(window).expect("a clock");
            if batch == 1 {
                let took = cubecl::future::block_on(took.resolve());
                let us = took.map_or(0.0, |t| t.duration().as_secs_f64() * 1e6);
                pace.push(t.elapsed().as_secs_f64(), us);
            }
            frame += 1;
            // Not at the end: where a player does something next, a seek does that too.
            if s.tick() >= next && s.tick() < end {
                sums.push((s.tick(), sum(&s)));
                next = s.tick() + every;
            }
        }
        println!(
            "part {part}, {had} moons, at the end {}, step {}, {:.0} s, {}",
            s.moons().map_or(1, |m| m.len()),
            s.tick(),
            t.elapsed().as_secs_f64(),
            pace.tell()
        );
    }
    sums.push((s.tick(), sum(&s)));
    let all = s.backend().sim.summary(s.backend().client());
    println!(
        "live: {n} particles, {} steps in {frame} frames, {:.0} s; {} marked, {} lost",
        s.tick(),
        begun.elapsed().as_secs_f64(),
        all.marked_tracers,
        all.lost_tracers,
    );
    (s.encode().expect("a file"), sums)
}

/// Replay a run as it is played back, and as it is sought, and compare it with
/// `sums`.
fn replay(ctx: &GpuContext, bytes: &[u8], sums: &Sums) {
    let r = Arc::new(Replay::decode(bytes).expect("a run"));
    let build = |r: &Replay, sc: Scenario| -> Result<GpuRing, GpuRingError> {
        GpuRing::for_record_with(ctx, r.header(), &sc, SeekCandidates::QUALIFIED)
    };
    let mut p = Session::play(Arc::clone(&r), build).expect("a replay");
    for way in ["played", "sought", "played again", "sought again"] {
        assert!(p.tick() == 0 || p.rewind().expect("the start"));
        let t = Instant::now();
        let mut other = Vec::new();
        for &(at, want) in sums {
            while way.starts_with("played") && p.tick() < at {
                see(&p, true);
                p.frame(1).expect("steps");
            }
            while !p.seek_done(at) {
                p.seek_toward_capped(at, 256, 0, u64::MAX).expect("steps");
            }
            if (p.tick(), sum(&p)) != (at, want) {
                other.push(p.tick());
            }
        }
        println!(
            "{way}: {} of {} places differ, {:.0} s{}",
            other.len(),
            sums.len(),
            t.elapsed().as_secs_f64(),
            other
                .first()
                .map_or(String::new(), |t| format!(", first at step {t}")),
        );
    }
}

/// Those whose name has one of the words. One with a `$` behind it must end there.
fn wanted(words: &[String]) -> Vec<Case> {
    let fits = |name: &str, w: &String| match w.strip_suffix('$') {
        Some(end) => name.ends_with(end),
        None => name.contains(w.as_str()),
    };
    let has = |c: &Case| words.is_empty() || words.iter().any(|w| fits(&c.name(), w));
    Case::all().into_iter().filter(has).collect()
}

fn main() {
    if std::env::var_os("LOOSE").is_some() {
        cosmos_gpu::contacts::LOOSE.store(true, std::sync::atomic::Ordering::Relaxed);
        println!("the spray's kernels are loose");
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let what: Vec<&str> = args.iter().map(String::as_str).collect();
    let new = || {
        let ctx = GpuContext::new().expect("a graphics card");
        println!("{}", ctx.adapter_summary());
        ctx
    };
    match &what[..] {
        ["kernels", seconds, ..] => {
            kernels(&new(), seconds.parse().expect("seconds"), &args[2..]);
        }
        ["pace", files @ ..] => {
            for file in files {
                let mut pace = Pace::default();
                let text = std::fs::read_to_string(file).expect("a file that RAW wrote");
                for line in text.lines() {
                    let mut back = line.rsplit(',').map(|x| x.parse().expect("a number"));
                    let (now, us) = (back.next(), back.next());
                    pace.push(now.expect("seconds"), us.expect("microseconds"));
                }
                println!("{file}: {}", pace.tell());
            }
        }
        ["list", ..] => wanted(&args[1..])
            .iter()
            .for_each(|c| println!("{}", c.name())),
        ["run", steps, n, how, file] => {
            let number = |s: &str| s.parse().expect("a number");
            let ctx = new();
            let (bytes, sums) = live(&ctx, number(steps), number(n), how);
            std::fs::write(file, &bytes).expect("written");
            let lines: String = sums
                .iter()
                .map(|(t, s)| format!("{t} {s:016x}\n"))
                .collect();
            std::fs::write(format!("{file}.sums"), lines).expect("written");
            replay(&ctx, &bytes, &sums);
        }
        ["replay", file] => {
            let bytes = std::fs::read(file).expect("a run");
            let lines = std::fs::read_to_string(format!("{file}.sums")).expect("its sums");
            let one = |l: &str| {
                let (t, s) = l.split_once(' ')?;
                Some((t.parse().ok()?, u64::from_str_radix(s, 16).ok()?))
            };
            let sums = lines.lines().map(|l| one(l).expect("a sum")).collect();
            replay(&new(), &bytes, &sums);
        }
        _ => panic!("kernels, list, run or replay: see the top of the file"),
    }
}
