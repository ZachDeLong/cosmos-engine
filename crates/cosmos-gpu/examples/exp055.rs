//! EXP-055: steps about the moons (ADR-046) on systems that were not used to
//! find them. The protocol is docs/validation/near-moon-protocol.md.
//!
//! ```text
//! exp055 names            the cases, ten to a line
//! exp055 moons            what the moons of each case do (no ring)
//! exp055 card OUT         the ring on the card, by the new and the old method
//! exp055 fine OUT SHARE   the reference, with steps of SHARE % of the time scale
//! exp055 export OUT       starting states for REBOUND
//! exp055 check OUT        every number and the verdicts
//! exp055 long N,N         the longest frames and seeks with the dearest moon: does
//!                         the driver take them, and how long is one submission?
//! ```
//!
//! `cases=a,b` limits this to some cases, `n=N` changes the tracers per seed and
//! `folder=NAME` where `card` writes and `check` reads, for another card than
//! the one the study is about. `pilot` takes systems and seeds from the trial
//! instead, to try the program itself.

use cosmos_core::Vec3;
use cosmos_core::replay::{CloseRule, Header, MoonMove, Receipt};
use cosmos_core::run4::{MoonState, TracerMethod};
use cosmos_core::scenario::ring_fixture;
use cosmos_core::session::{RingBackend, Session};
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring_session::{GpuRing, SeekCandidates};
use cosmos_reference::fine;
use cosmos_reference::moons::Moon;
use cosmos_reference::replay::CpuRing;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const TAU: f64 = std::f64::consts::TAU;
const THREADS: usize = 8;
/// Not used before in this repository.
const SEEDS: [u64; 5] = [5501, 5502, 5503, 5504, 5505];
/// The trial's.
const PILOT_SEEDS: [u64; 5] = [401, 402, 403, 404, 405];
/// Tracers per seed. A fifth of it for the long runs.
const N: usize = 20_000;
/// The batches the ring is stepped in, over and over: single steps, as at the
/// usual speed, and long ones, as in a fast run.
const BATCHES: [u64; 8] = [1, 1, 2, 1, 8, 1, 5, 64];

// ------------------------------------------------------------------ the cases

/// What a player does, at a step.
#[derive(Clone, Copy)]
enum Act {
    Mass(u32, f64),
    /// Let the one moon go here at this velocity.
    Place([f64; 2], [f64; 2]),
    /// Throw moon number so-and-so from here, with this push.
    Throw(u32, [f64; 2], [f64; 2]),
    Add(f64, [f64; 2], [f64; 2]),
    Remove(u32),
}

struct Case {
    name: String,
    /// Other moons than the ring's own from the start on.
    start: Vec<MoonState>,
    acts: Vec<(u64, Act)>,
    /// Periods of the ring's own moon after the last act at which to look.
    periods: Vec<f64>,
}

fn turned(d: f64, turn: f64) -> [f64; 2] {
    let (s, c) = (turn * TAU).sin_cos();
    [d * c, d * s]
}

/// Position and velocity on an orbit of size `a` and eccentricity `e`, at its
/// nearest or farthest point, `turn` turns round.
fn orbit(mass: f64, a: f64, e: f64, near: bool, turn: f64) -> ([f64; 2], [f64; 2]) {
    let e = if near { -e } else { e };
    let pos = turned(a * (1.0 + e), turn);
    let v = ((1.0 + mass) * (1.0 - e) / (a * (1.0 + e))).sqrt();
    let to = turned(v, turn + 0.25);
    (pos, to)
}

fn moon(id: u32, mass: f64, a: f64, e: f64, turn: f64) -> MoonState {
    let (pos, vel) = orbit(mass, a, e, false, turn);
    MoonState { id, mass, pos, vel }
}

/// Systems of the trial (research/notes/near-moon.md), to try this program.
fn pilots() -> Vec<Case> {
    let (pos, vel) = orbit(1e-5, 0.7, 0.2, false, 0.0);
    let one = |name: &str, start, acts| Case {
        name: name.into(),
        start,
        acts,
        periods: vec![20.0, 100.0],
    };
    let two = vec![moon(0, 1e-5, 0.7, 0.0, 0.0), moon(1, 1e-5, 0.735, 0.0, 0.1)];
    vec![
        one("pilot-throw", vec![], vec![(9, Act::Place(pos, vel))]),
        one("pilot-merging", two, vec![]),
    ]
}

fn cases() -> Vec<Case> {
    let mut all = Vec::new();
    // One moon, given a mass and let go after some steps. Orbit, step, whether
    // it is let go at the nearest point, and where round the planet.
    let orbits = [
        ("parked-0.62", 0.62, 0.0, 17, false, 0.13),
        ("parked-0.78", 0.78, 0.0, 40, false, 0.57),
        ("throw-0.66", 0.66, 0.12, 5, true, 0.31),
        ("throw-0.75", 0.75, 0.25, 93, false, 0.82),
        ("steep-0.61", 0.61, 0.25, 61, false, 0.44),
        ("edge-0.90", 0.9, 0.1, 29, false, 0.05),
    ];
    let masses = [
        ("2e-6", 2e-6),
        ("1e-5", 1e-5),
        ("4e-5", 4e-5),
        ("2e-4", 2e-4),
    ];
    let heaviest = ["parked-0.62", "throw-0.66", "steep-0.61"];
    for (name, a, e, step, near, turn) in orbits {
        let more = heaviest.contains(&name).then_some(("3e-4", 3e-4));
        for (label, mass) in masses.into_iter().chain(more) {
            let (pos, vel) = orbit(mass, a, e, near, turn);
            let mut acts = vec![(step, Act::Place(pos, vel))];
            // The ring's own mass needs no edit.
            if mass != 1e-5 {
                acts.insert(0, (step, Act::Mass(0, mass)));
            }
            all.push(Case {
                name: format!("{name}-{label}"),
                start: vec![],
                acts,
                periods: vec![20.0, 100.0],
            });
        }
    }
    // Several moons from the start.
    let mixed = [1e-6, 3e-5, 2e-6, 1e-5, 5e-6, 2e-5, 3e-6];
    let systems: Vec<(&str, Vec<MoonState>)> = vec![
        (
            "three",
            (0..3)
                .map(|k| moon(k, 2e-5, 0.57 + 0.105 * k as f64, 0.0, 0.29 * k as f64))
                .collect(),
        ),
        (
            "five-light",
            (0..5)
                .map(|k| moon(k, 3e-6, 0.51 + 0.09 * k as f64, 0.03, 0.17 * k as f64))
                .collect(),
        ),
        (
            "seven-mixed",
            (0..7)
                .map(|k| {
                    moon(
                        k,
                        mixed[k as usize],
                        0.47 + 0.078 * k as f64,
                        0.0,
                        0.37 * k as f64,
                    )
                })
                .collect(),
        ),
        (
            "sharing-60",
            vec![
                moon(0, 2e-5, 0.65, 0.0, 0.0),
                moon(1, 8e-6, 0.65, 0.0, 1.0 / 6.0),
            ],
        ),
        (
            "crossing-two",
            vec![
                moon(0, 2e-5, 0.58, 0.05, 0.35),
                moon(1, 1e-5, 0.76, 0.24, 0.0),
            ],
        ),
        (
            "heavy-apart",
            vec![
                moon(0, 8e-5, 0.57, 0.0, 0.1),
                moon(1, 2e-4, 0.82, 0.02, 0.6),
            ],
        ),
        (
            "merging-three",
            vec![
                moon(0, 1e-5, 0.66, 0.0, 0.0),
                moon(1, 2e-5, 0.69, 0.0, 0.12),
                moon(2, 1e-5, 0.72, 0.02, 0.3),
            ],
        ),
        (
            "merging-heavy",
            vec![
                moon(0, 9e-5, 0.5, 0.05, 0.0),
                moon(1, 9e-5, 0.54, 0.06, 0.2),
            ],
        ),
    ];
    for (name, start) in systems {
        all.push(Case {
            name: name.into(),
            start,
            acts: vec![],
            periods: vec![20.0, 100.0],
        });
    }
    // What a player might do in a few minutes.
    all.push(Case {
        name: "session".into(),
        start: vec![],
        acts: vec![
            (120, Act::Throw(0, [0.0, 0.72], [-0.15, 0.1])),
            (420, Act::Mass(0, 6e-5)),
            (700, Act::Add(1e-5, [-0.5, 0.05], [0.0, 0.0])),
            (1100, Act::Throw(0, [0.8, 0.2], [0.02, 0.05])),
            (1500, Act::Add(3e-6, [0.1, -0.63], [0.0, 0.0])),
            (1900, Act::Remove(1)),
        ],
        periods: vec![20.0, 100.0],
    });
    // Heavier than any moon a player can pick.
    all.push(Case {
        name: "merging-beyond".into(),
        start: vec![
            moon(0, 3e-4, 0.63, 0.0, 0.0),
            moon(1, 3e-4, 0.71, 0.05, 0.15),
        ],
        acts: vec![],
        periods: vec![20.0, 100.0],
    });
    // Long runs.
    for (name, a, e, mass) in [
        ("long-throw-1e-5", 0.68, 0.16, 1e-5),
        ("long-parked-1e-5", 0.74, 0.0, 1e-5),
        ("long-throw-2e-4", 0.68, 0.16, 2e-4),
    ] {
        let (pos, vel) = orbit(mass, a, e, true, 0.7);
        let mut acts = vec![(10, Act::Place(pos, vel))];
        if mass != 1e-5 {
            acts.insert(0, (10, Act::Mass(0, mass)));
        }
        all.push(Case {
            name: name.into(),
            start: vec![],
            acts,
            periods: vec![1000.0],
        });
    }
    all
}

impl Case {
    fn is_long(&self) -> bool {
        self.name.starts_with("long")
    }

    fn seeds(&self) -> [u64; 5] {
        match self.name.starts_with("pilot") {
            true => PILOT_SEEDS,
            false => SEEDS,
        }
    }

    /// Tracers per seed, if there are `n` in an ordinary case.
    fn tracers(&self, n: usize) -> usize {
        if self.is_long() { n / 5 } else { n }
    }

    /// Whether the levels are for it. The others are only reported.
    fn is_judged(&self) -> bool {
        !["long-throw-2e-4", "merging-beyond"].contains(&self.name.as_str())
    }

    /// Whether the old method is known to go wrong with one moon this heavy.
    fn is_heavy(&self) -> bool {
        let heavy = ["-4e-5", "-2e-4", "-3e-4"]
            .iter()
            .any(|m| self.name.ends_with(m));
        heavy && !self.is_long()
    }

    /// Whether REBOUND does it too.
    fn is_outside(&self) -> bool {
        let some = [
            "throw-0.75-1e-5",
            "parked-0.62-2e-4",
            "five-light",
            "crossing-two",
            "steep-0.61-3e-4",
        ];
        some.contains(&self.name.as_str()) || self.name == "pilot-throw"
    }

    /// The ring's tracers relative to the planet, for all seeds.
    fn starts(&self, n: usize) -> Vec<([f64; 2], [f64; 2])> {
        let one = |seed| {
            let s = ring_fixture(self.tracers(n), seed, true).state;
            let (r0, v0) = (s.massive.pos[0], s.massive.vel[0]);
            let flat = |v: Vec3| [v.x, v.y];
            let all = s.tracers.pos.iter().zip(&s.tracers.vel);
            let all = all.map(|(r, v)| (flat(*r - r0), flat(*v - v0)));
            all.collect::<Vec<_>>()
        };
        self.seeds().into_iter().flat_map(one).collect()
    }

    /// The steps at which to look.
    fn outs(&self, dt: f64) -> Vec<u64> {
        let last = self.acts.last().map_or(0, |a| a.0);
        let steps = |p: &f64| last + (p * TAU / dt).round() as u64;
        self.periods.iter().map(steps).collect()
    }

    /// The start of a run of this case on `ring`.
    fn record<B: RingBackend>(&self, ring: B, header: Header) -> Session<B>
    where
        B::Error: std::fmt::Debug,
    {
        let by = Receipt::default();
        if self.start.is_empty() {
            return Session::record(ring, header, by).unwrap();
        }
        Session::record_with_moons(ring, header, by, &self.name, self.start.clone()).unwrap()
    }

    /// Do what is due at the present step.
    fn act<B: RingBackend>(&self, s: &mut Session<B>)
    where
        B::Error: std::fmt::Debug,
    {
        let now = s.tick();
        for (_, act) in self.acts.iter().filter(|a| a.0 == now) {
            match *act {
                Act::Mass(id, mass) => assert!(s.edit_mass_of(id, mass).unwrap()),
                Act::Place(pos, vel) => _ = s.place_moon(pos, vel).unwrap(),
                Act::Throw(id, pos, push) => s.throw_moon_of(id, pos, push).unwrap(),
                Act::Add(mass, pos, push) => _ = s.add_moon(mass, pos, push).unwrap(),
                Act::Remove(id) => s.remove_moon(id).unwrap(),
            }
        }
    }

    /// Steps until something is to be done or looked at.
    fn free(&self, tick: u64, outs: &[u64]) -> u64 {
        let ticks = self.acts.iter().map(|a| a.0).chain(outs.iter().copied());
        ticks.filter(|&t| t > tick).min().map_or(0, |t| t - tick)
    }

    /// The moons at the start of every step, after what is done there, and at
    /// the end: by the engine's own mover, with a ring of one tracer.
    fn path(&self, last: u64) -> Vec<Vec<Moon>> {
        let (header, sc) = Header::ring_scenario(1, 1).unwrap();
        let mut s = self.record(CpuRing::new(&sc, header.dt).unwrap(), header);
        let mut all = Vec::with_capacity(last as usize + 1);
        loop {
            self.act(&mut s);
            let now = match s.moons() {
                Some(all) => all,
                None => vec![s.backend().first_moon().unwrap()],
            };
            all.push(now.iter().map(Moon::from).collect());
            if s.tick() == last {
                return all;
            }
            s.frame(1).unwrap();
        }
    }
}

// ----------------------------------------------------------------- the output

/// Per tracer: x, y, vx, vy, lost, and (closest / marking distance)², or on the
/// card whether it is marked.
type Row = [f64; 6];

/// Lost: dropped by the program, or unbound from the planet and outside every
/// moon's Hill radius.
fn row(moons: &[Moon], r: [f64; 2], v: [f64; 2], dropped: bool, near: f64) -> Row {
    let d = r[0].hypot(r[1]);
    let energy = 0.5 * (v[0] * v[0] + v[1] * v[1]) - 1.0 / d;
    let away = moons.iter().filter(|m| m.gm > 0.0).all(|m| {
        let hill = (m.gm / 3.0).cbrt() * m.r.norm();
        (r[0] - m.r.x).hypot(r[1] - m.r.y) > hill
    });
    let lost = dropped || !d.is_finite() || (energy >= 0.0 && away);
    [r[0], r[1], v[0], v[1], lost as u32 as f64, near]
}

/// All tracers of a case at each time.
fn write(file: &Path, times: &[Vec<Row>]) {
    let mut bytes = Vec::with_capacity(times.len() * times[0].len() * 48);
    for x in times.iter().flatten().flatten() {
        bytes.extend(x.to_le_bytes());
    }
    std::fs::write(file, bytes).expect("write");
}

fn read(file: &Path, times: usize) -> Option<Vec<Vec<Row>>> {
    let bytes = std::fs::read(file).ok()?;
    let x: Vec<f64> = bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|b| f64::from_le_bytes(*b))
        .collect();
    let rows = x.as_chunks::<6>().0;
    Some(rows.chunks(rows.len() / times).map(<[_]>::to_vec).collect())
}

// ------------------------------------------------------------------- the runs

const METHODS: [(TracerMethod, &str); 2] = [
    (TracerMethod::AboutMoons, "new"),
    (TracerMethod::Kicks, "old"),
];

fn card(out: &Path, cases: &[Case], n: usize) {
    let ctx = GpuContext::new().expect("a GPU");
    println!("{}", ctx.adapter_summary());
    for case in cases {
        let n = case.tracers(n);
        for (method, name) in METHODS {
            let clock = Instant::now();
            let mut times: Vec<Vec<Row>> = Vec::new();
            for seed in case.seeds() {
                let (h, sc) = Header::ring_scenario(seed, n as u64).unwrap();
                let outs = case.outs(h.dt);
                let path = case.path(outs[outs.len() - 1]);
                times.resize(outs.len(), vec![]);
                // In chunks, as a large ring is kept.
                let factor = h.encounter_hill_factor;
                let ring = GpuRing::compact(&ctx, &sc, h.dt, factor, 7_000).unwrap();
                let ring = ring.with_candidates(SeekCandidates::QUALIFIED);
                let mut s = case.record(ring, h);
                s.use_method(method).unwrap();
                let mut batches = BATCHES.into_iter().cycle();
                for (o, &end) in outs.iter().enumerate() {
                    while s.tick() < end {
                        case.act(&mut s);
                        let most = case.free(s.tick(), &outs);
                        s.frame(batches.next().unwrap().min(most)).unwrap();
                    }
                    let sim = &s.backend().sim;
                    let there = &path[end as usize];
                    let near = |a: &Moon, b: &Moon| (a.r - b.r).norm() < 1e-9;
                    let shown = sim.shown_moons(0.0);
                    assert!(
                        shown.len() == there.len()
                            && shown.iter().zip(there).all(|(a, b)| near(a, b))
                    );
                    let (pos, vel) = sim.read_outputs(&ctx.client);
                    let marks = sim.read_diag(&ctx.client);
                    times[o].extend((0..n).map(|i| {
                        let two = |x: &[f32; 4]| [x[0] as f64, x[1] as f64];
                        let mark = marks[i * 8 + 7];
                        row(there, two(&pos[i]), two(&vel[i]), mark == 2, mark as f64)
                    }));
                }
            }
            write(&out.join(format!("{}.{name}", case.name)), &times);
            println!(
                "{} {name} {:.1} s",
                case.name,
                clock.elapsed().as_secs_f64()
            );
        }
    }
}

/// Rings of these sizes with the heaviest moon on an orbit on which its steps are
/// taken in four parts: the longest frame the viewer asks for, and 2,000 steps
/// as a seek takes them. Windows resets a driver after two seconds in one
/// submission.
fn long(sizes: &str) {
    let ctx = GpuContext::new().expect("a GPU");
    println!("{}", ctx.adapter_summary());
    for n in sizes.split(',').map(|n| n.parse::<u64>().expect("N,N")) {
        let (h, sc) = Header::ring_scenario(SEEDS[0], n).unwrap();
        let mut ring = GpuRing::new(&ctx, &sc, h.dt, h.encounter_hill_factor, None).unwrap();
        drop(sc);
        ring.set_method(TracerMethod::AboutMoons).unwrap();
        ring.set_moon_mass(3e-4).unwrap();
        let (pos, vel) = orbit(3e-4, 0.61, 0.25, false, 0.2);
        let close = CloseRule::Mark;
        let tick = 0;
        ring.move_moon(&MoonMove {
            tick,
            pos,
            vel,
            close,
        })
        .unwrap();
        // `sim::step_budget` of the viewer.
        let most = match n {
            0..=1_000_000 => 256,
            _ => (600_000_000 / n).min((400_000_000 / n).max(16)),
        };
        let mut timed = |batches: &[u64]| {
            let before = ring.sim.dispatches;
            let clock = Instant::now();
            ring.advance_batches(batches, true).unwrap();
            let _ = ring.sim.summary(&ctx.client);
            (clock.elapsed().as_secs_f64(), ring.sim.dispatches - before)
        };
        timed(&[most]);
        let frame = (0..5).map(|_| timed(&[most]).0).fold(0.0, f64::max);
        let (seek, dispatches) = timed(&vec![most.min(8); 2000 / most.min(8) as usize]);
        // The ring counts such a step three times and submits once it has 10⁹
        // tracer-steps, or after one dispatch with half of that.
        let work = 3.0 * n as f64 * 2000.0 / dispatches as f64;
        let together = if work > 5e8 { 1.0 } else { (1e9 / work).ceil() };
        let one = seek * (together / dispatches as f64).min(1.0);
        println!(
            "{n}: a frame of {most} steps {frame:.3} s; 2,000 steps of a seek {seek:.2} s in \
             {dispatches} dispatches, at most {one:.3} s a submission"
        );
    }
}

fn reference(out: &Path, cases: &[Case], n: usize, share: f64) {
    let dt = Header::ring(1, 1).unwrap().dt;
    for case in cases {
        let clock = Instant::now();
        let start = case.starts(n);
        let chunks: Vec<_> = start.chunks(50).collect();
        let outs = case.outs(dt);
        let path = case.path(outs[outs.len() - 1]);
        let next = AtomicUsize::new(0);
        let work = || {
            let mut found = Vec::new();
            while let Some(c) = chunks.get(next.fetch_add(1, Ordering::Relaxed)) {
                let i = c.as_ptr() as usize;
                let one = |s| fine::follow(s, &path, &outs, share / 100.0, dt);
                found.push((i, c.iter().map(|&s| one(s)).collect::<Vec<_>>()));
            }
            found
        };
        let mut parts: Vec<_> = std::thread::scope(|s| {
            let hands: Vec<_> = (0..THREADS).map(|_| s.spawn(work)).collect();
            hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        parts.sort_by_key(|p| p.0);
        let times: Vec<Vec<Row>> = (0..outs.len())
            .map(|o| {
                let there = &path[outs[o] as usize];
                let all = parts.iter().flat_map(|p| &p.1).map(|t| &t[o]);
                all.map(|t| row(there, t.r, t.v, false, t.near)).collect()
            })
            .collect();
        write(&out.join(format!("{}.fine-{share}", case.name)), &times);
        println!(
            "{} {share} {:.1} s",
            case.name,
            clock.elapsed().as_secs_f64()
        );
    }
}

/// For each case that REBOUND does: the moons after the last act, where every
/// tracer then is by the reference, and how long to go on to each look.
fn export(out: &Path, cases: &[Case], n: usize) {
    let dt = Header::ring(1, 1).unwrap().dt;
    for case in cases.iter().filter(|c| c.is_outside()) {
        let start = &case.starts(n);
        let begin = case.acts.last().map_or(0, |a| a.0);
        let path = case.path(begin);
        let outs = case.outs(dt);
        let mut words = vec![outs.len() as f64];
        words.extend(outs.iter().map(|k| (k - begin) as f64 * dt));
        let moons = &path[begin as usize];
        words.push(moons.len() as f64);
        for m in moons {
            words.extend([m.gm, m.r.x, m.r.y, m.v.x, m.v.y]);
        }
        words.push(start.len() as f64);
        for s in start {
            let (r, v) = match begin {
                0 => *s,
                _ => {
                    let there = fine::follow(*s, &path, &[begin], 0.12, dt)[0];
                    (there.r, there.v)
                }
            };
            words.extend(r.iter().chain(&v));
        }
        let bytes: Vec<u8> = words.iter().flat_map(|x| x.to_le_bytes()).collect();
        std::fs::write(out.join(format!("{}.start", case.name)), bytes).expect("write");
    }
}

// ------------------------------------------------------------------ the checks

/// What a file says about the ring at one time.
struct Seen {
    lost: f64,
    /// Orbit size outside 0.5 to 0.9, not lost.
    far: f64,
    /// Tracers in 0.02-wide bands from 0.5 to 0.9.
    bands: [f64; 20],
    marked: f64,
    n: f64,
}

fn look(rows: &[Row], card: bool) -> Seen {
    let n = rows.len() as f64;
    let mut s = Seen {
        lost: 0.0,
        far: 0.0,
        bands: [0.0; 20],
        marked: 0.0,
        n,
    };
    for &[x, y, vx, vy, lost, near] in rows {
        s.marked += if card { near > 0.0 } else { near < 1.0 } as u32 as f64;
        if lost > 0.0 {
            s.lost += 1.0;
            continue;
        }
        let d = x.hypot(y);
        let size = 1.0 / (2.0 / d - vx * vx - vy * vy);
        s.far += !(0.5..0.9).contains(&size) as u32 as f64;
        let band = (d - 0.5) / 0.02;
        if (0.0..20.0).contains(&band) {
            s.bands[band as usize] += 1.0;
        }
    }
    for x in [&mut s.lost, &mut s.far, &mut s.marked] {
        *x *= 100.0 / n;
    }
    s
}

/// The bands that count have at least this many tracers in the reference.
const LEAST: f64 = 3000.0;

/// How far `a` is from the reference `b`: points lost, points lost or scattered
/// far, the worst band in %, and points of the ring in the wrong band.
fn apart(a: &Seen, b: &Seen) -> [f64; 4] {
    let bands = || a.bands.iter().zip(&b.bands);
    let worst = bands()
        .filter(|(_, b)| **b >= LEAST)
        .map(|(a, b)| 100.0 * (a / b - 1.0))
        .fold(0.0, |w: f64, x| if x.abs() > w.abs() { x } else { w });
    let wrong: f64 = bands().map(|(a, b)| (a - b).abs()).sum();
    [
        a.lost - b.lost,
        a.lost + a.far - b.lost - b.far,
        worst,
        50.0 * wrong / b.n,
    ]
}

#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
enum Verdict {
    Pass,
    Close,
    Fail,
}

/// L1 to L3: levels of `apart`'s first three numbers. Up to the first is a pass,
/// up to the second close.
const LEVELS: [[f64; 2]; 3] = [[1.0, 2.0], [1.0, 2.0], [10.0, 15.0]];
/// R1: the same for the reference against itself with half the step. Nine in ten
/// comparisons have to be within the first, all within the second.
const TRUST: [[f64; 2]; 3] = [[0.5, 1.0], [0.5, 1.0], [7.0, 10.0]];
/// R2: points lost, points lost or scattered far, and the median distance after
/// 20 periods of tracers that stayed away from the moons, against REBOUND.
const OUTSIDE: [f64; 3] = [0.5, 1.0, 1e-6];
/// L4: how many points more than with the old method may be lost.
const WORSE: f64 = 0.05;
/// C1: in how many of the cases with one heavy moon the old method has to fail.
const FAULTS: usize = 8;

/// By the first `count` measures.
fn judge(off: &[f64; 4], levels: &[[f64; 2]; 3], count: usize) -> Verdict {
    let one = |k: usize| match off[k].abs() {
        x if x <= levels[k][0] => Verdict::Pass,
        x if x <= levels[k][1] => Verdict::Close,
        _ => Verdict::Fail,
    };
    (0..count).map(one).fold(Verdict::Pass, worse)
}

fn worse(a: Verdict, b: Verdict) -> Verdict {
    if b > a { b } else { a }
}

fn said(ok: bool) -> &'static str {
    if ok { "PASS" } else { "FAIL" }
}

fn check(out: &Path, cards: &Path, cases: &[Case]) {
    let dt = Header::ring(1, 1).unwrap().dt;
    let mut text = String::from(
        "case, periods | lost %: new, old, fine | far %: new, old, fine | worst band %: new, old | \
         wrong band %: new, old | tinted %: new, fine | new, old\n",
    );
    let (mut found, mut faults, mut more) = (Vec::new(), 0, Vec::new());
    let mut trust = Vec::new();
    for case in cases {
        let times = case.outs(dt).len();
        let get = |dir: &Path, what: &str| read(&dir.join(format!("{}.{what}", case.name)), times);
        let (fine, new, old) = (get(out, "fine-25"), get(cards, "new"), get(cards, "old"));
        let (Some(fine), Some(new), Some(old)) = (fine, new, old) else {
            _ = writeln!(text, "{}: not complete", case.name);
            continue;
        };
        let finer = get(out, "fine-12");
        // Only what is lost is judged in the long runs, which have fewer tracers.
        let count = if case.is_long() { 1 } else { 3 };
        let mut worst = [Verdict::Pass; 2];
        for (o, p) in case.periods.iter().enumerate() {
            let f = look(&fine[o], false);
            let (a, b) = (look(&new[o], true), look(&old[o], true));
            let (da, db) = (apart(&a, &f), apart(&b, &f));
            let v = [&da, &db].map(|d| judge(d, &LEVELS, count));
            worst = [worse(worst[0], v[0]), worse(worst[1], v[1])];
            if case.is_judged() && a.lost > b.lost + WORSE {
                more.push(format!("{} after {p}", case.name));
            }
            let lost = format!("{:.3} {:.3} {:.3}", a.lost, b.lost, f.lost);
            let far = format!("{:.2} {:.2} {:.2}", a.far, b.far, f.far);
            let bands = format!("{:+.1} {:+.1} | {:.2} {:.2}", da[2], db[2], da[3], db[3]);
            let tint = format!("{:.1} {:.1}", a.marked, f.marked);
            let line = format!("{}, {p} | {lost} | {far} | {bands} | {tint}", case.name);
            _ = writeln!(text, "{line} | {:?} {:?}", v[0], v[1]);
            if let Some(finer) = &finer {
                let d = apart(&f, &look(&finer[o], false));
                let v = judge(&d, &TRUST, 3);
                trust.push(v);
                let d = format!(
                    "lost {:+.3}, lost or far {:+.2}, worst band {:+.1} %",
                    d[0], d[1], d[2]
                );
                _ = writeln!(text, "    reference, step halved: {d}: {v:?}");
            }
        }
        if case.is_judged() {
            found.push(worst[0]);
        } else {
            _ = writeln!(text, "    (reported, not judged)");
        }
        faults += (case.is_heavy() && worst[1] == Verdict::Fail) as usize;
    }
    let ours = outside(out, cases, dt, &mut text);
    let of = |all: &[Verdict], v: Verdict| all.iter().filter(|x| **x == v).count();
    let [good, close, bad] = [Verdict::Pass, Verdict::Close, Verdict::Fail].map(|v| of(&trust, v));
    let ok = bad == 0 && good * 10 >= trust.len() * 9 && !trust.is_empty();
    _ = writeln!(
        text,
        "R1 {}: {good} within, {close} close, {bad} over",
        said(ok)
    );
    _ = writeln!(text, "R2 {}", said(ours));
    _ = writeln!(
        text,
        "C1 {}: the old method fails in {faults} heavy cases",
        said(faults >= FAULTS)
    );
    let [good, close, bad] = [Verdict::Pass, Verdict::Close, Verdict::Fail].map(|v| of(&found, v));
    let all = match (close, bad) {
        (0, 0) => "PASS",
        (1 | 2, 0) => "CLOSE",
        _ => "FAIL",
    };
    _ = writeln!(
        text,
        "L1-L3 {all}: {good} cases pass, {close} close, {bad} fail"
    );
    _ = writeln!(
        text,
        "L4 {}: more lost than before in {more:?}",
        said(more.is_empty())
    );
    print!("{text}");
    std::fs::write(cards.join("check.txt"), text).expect("write");
}

/// The reference against REBOUND, tracer by tracer. Whether they agree.
fn outside(out: &Path, cases: &[Case], dt: f64, text: &mut String) -> bool {
    let (mut all, mut some) = (true, false);
    for case in cases.iter().filter(|c| c.is_outside()) {
        let outs = case.outs(dt);
        let theirs = std::fs::read(out.join(format!("{}.rebound", case.name)));
        let ours = read(&out.join(format!("{}.fine-25", case.name)), outs.len());
        let (Ok(theirs), Some(ours)) = (theirs, ours) else {
            _ = writeln!(text, "{}: no REBOUND run", case.name);
            all = false;
            continue;
        };
        let words = theirs.as_chunks::<8>().0.iter();
        let words: Vec<f64> = words.map(|b| f64::from_le_bytes(*b)).collect();
        let theirs = words.as_chunks::<4>().0;
        let n = theirs.len() / outs.len();
        let path = case.path(outs[outs.len() - 1]);
        for (o, theirs) in theirs.chunks(n).enumerate() {
            let (ours, there) = (&ours[o][..n.min(ours[o].len())], &path[outs[o] as usize]);
            let theirs: Vec<Row> = theirs
                .iter()
                .map(|t| row(there, [t[0], t[1]], [t[2], t[3]], false, 9.0))
                .collect();
            let (a, b) = (look(ours, false), look(&theirs, false));
            let gap = |near: bool| {
                let pairs = ours.iter().zip(&theirs);
                let mut all: Vec<f64> = pairs
                    .filter(|(a, _)| (a[5] < 1.0) == near)
                    .map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]))
                    .collect();
                all.sort_by(f64::total_cmp);
                // With too few there is nothing to say.
                let at = |p: f64| all[((all.len() - 1) as f64 * p) as usize];
                [0.5, 0.99].map(|p| if all.len() < 100 { f64::NAN } else { at(p) })
            };
            let away = gap(false);
            let d = apart(&a, &b);
            let ok = d[0].abs() <= OUTSIDE[0]
                && d[1].abs() <= OUTSIDE[1]
                && (o > 0 || away[0].is_nan() || away[0] <= OUTSIDE[2]);
            let [away, close] = [away, gap(true)].map(|[m, p]| format!("{m:.1e} {p:.1e}"));
            (all, some) = (all && ok, true);
            _ = writeln!(
                text,
                "REBOUND, {}, {}: lost {:.3} / {:.3} %, far {:.2} / {:.2} % (ours / theirs); apart, \
                 median and 99%: {away} away from the moons, {close} near them: {}",
                case.name,
                case.periods[o],
                a.lost,
                b.lost,
                a.far,
                b.far,
                said(ok)
            );
        }
    }
    all && some
}

/// What the moons do, without any ring.
fn moons(cases: &[Case]) {
    let dt = Header::ring(1, 1).unwrap().dt;
    for case in cases {
        let outs = case.outs(dt);
        let path = case.path(outs[outs.len() - 1]);
        let mut said = String::new();
        let mut nearest = f64::INFINITY;
        for (k, now) in path.iter().enumerate() {
            for (i, a) in now.iter().enumerate() {
                for b in &now[i + 1..] {
                    nearest = nearest.min((a.r - b.r).norm());
                }
            }
            if k > 0 && path[k - 1].len() != now.len() {
                _ = write!(said, " step {k}: {} moons;", now.len());
            }
        }
        let parts = |k: usize| cosmos_reference::near::parts(&path[k], 1.0);
        let most = (0..path.len()).filter(|&k| parts(k) > 1).count();
        println!(
            "{}: looks at {outs:?}; no nearer than {nearest:.3};{said} {most} of {} steps in 4 parts",
            case.name,
            path.len()
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let given = |key: &str| args.iter().find_map(|a| a.strip_prefix(key));
    let pilot = args.iter().any(|a| a == "pilot");
    let mut cases = if pilot { pilots() } else { cases() };
    if let Some(some) = given("cases=") {
        let some: Vec<&str> = some.split(',').collect();
        cases.retain(|c| some.contains(&c.name.as_str()));
        assert_eq!(cases.len(), some.len(), "an unknown case");
    }
    let n = given("n=").map_or(N, |n| n.parse().expect("n=N"));
    let words: Vec<&str> = args
        .iter()
        .filter(|a| !a.contains('=') && *a != "pilot")
        .map(String::as_str)
        .collect();
    let out = PathBuf::from(words.get(1).unwrap_or(&"target/exp055"));
    let cards = given("folder=").map_or(out.clone(), |f| out.join(f));
    if !["names", "moons", "long"].contains(&words[0]) {
        std::fs::create_dir_all(&cards).expect("a folder");
    }
    match words[..] {
        ["names"] => {
            for some in cases.chunks(10) {
                let names: Vec<&str> = some.iter().map(|c| c.name.as_str()).collect();
                println!("{}", names.join(","));
            }
        }
        ["moons"] => moons(&cases),
        ["card", _] => card(&cards, &cases, n),
        ["fine", _, share] => reference(&out, &cases, n, share.parse().expect("a share")),
        ["long", sizes] => long(sizes),
        ["export", _] => export(&out, &cases, n),
        ["check", _] => check(&out, &cards, &cases),
        _ => panic!("see the top of exp055.rs"),
    }
}
