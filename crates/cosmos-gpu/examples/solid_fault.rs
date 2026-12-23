//! How much of what solid moons do comes from the fault of the step near a moon
//! (research/notes/heavy-moon.md), and not from the splash?
//!
//! ```text
//! solid_fault cpu [TRACERS]    f64: today's step, short steps, no pull; 20,000
//! solid_fault ball [TRACERS]   f64: a moon that pulls like a ball inside its disc,
//!                              or like a point as before, also one that several
//!                              have merged into; 20,000
//! solid_fault giants [TRACERS] f64: three and four of the heaviest, merged
//! solid_fault out [TRACERS]    f64: moons thrown far out, where the Hill radius
//!                              is larger than the disc
//! solid_fault pushed [TRACERS] f64: a moon as far out as a player can push one
//!                              (ADR-053), from 1.1 to 2.04, alone and beside
//!                              one that ploughs through the ring
//! solid_fault in [TRACERS]     f64: thrown inwards through the ring, or parked,
//!                              as long and with as short steps as for *out*
//! solid_fault where [TRACERS]  f64: short steps only while a moon is so far out
//!                              that its Hill radius is wider than its disc, and
//!                              only while none is
//! solid_fault two [TRACERS]    f64: two heavy moons, one of them far out, with
//!                              four lengths of step; 20,000
//! solid_fault gpu [TRACERS] [SETUPS]    the kernels, solid and not; 1,000,000,
//!                                        the first SETUPS of the five
//! ```
//!
//! A tracer is lost if its solve failed or it is unbound, and far if its orbit's
//! size is outside 0.5 to 0.9. Both are counted apart for tracers that have
//! touched a moon's disc and for those that have not. *Inside* are those that
//! have come within a moon's Hill radius in a step in which they did not touch
//! its disc. *Held* are those within 1.2 disc radii of a moon at the end.

use cosmos_core::Vec3;
use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Header, MoonMove};
use cosmos_core::run4::{MoonState, TracerMethod};
use cosmos_core::scenario::Scenario;
use cosmos_core::session::RingBackend;
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring_session::GpuRing;
use cosmos_reference::comparison::closest_approach;
use cosmos_reference::moons::{Moon, MoonTracers, Moons, disc_radius};

const THREADS: usize = 4;
/// Steps of the ring in one period of its own moon.
const PERIOD: f64 = std::f64::consts::TAU;

fn at(id: u32, gm: f64, d: f64, turn: f64) -> Moon {
    let (s, c) = (turn * std::f64::consts::TAU).sin_cos();
    Moon::circular(id, gm, Vec3::new(d * c, d * s, 0.0), 1.0)
}

/// The throw and the eight moons of the viewer runs, and heavier or parked ones.
fn setups() -> Vec<(&'static str, Vec<Moon>)> {
    let thrown = |gm: f64| {
        let mut m = at(0, gm, 0.95, 0.0);
        m.v += Vec3::new(-0.28, 0.0, 0.0);
        m
    };
    let seven = (0..7).map(|k| at(k + 1, 1e-6, 0.5 + 0.055 * k as f64, 0.31 * (k + 1) as f64));
    vec![
        ("thrown, 1e-5", vec![thrown(1e-5)]),
        (
            "eight",
            std::iter::once(at(0, 1e-5, 1.0, 0.0))
                .chain(seven)
                .collect(),
        ),
        ("parked, 1e-5", vec![at(0, 1e-5, 0.7, 0.0)]),
        ("thrown, 3e-4", vec![thrown(3e-4)]),
        ("parked, 3e-4", vec![at(0, 3e-4, 0.7, 0.0)]),
    ]
}

/// Tracers that have touched a disc and those that have not: how many, lost, far.
#[derive(Default)]
struct Count([[u64; 3]; 2], u64, u64, u64);

impl Count {
    /// `a`: the size of the orbit, NaN or negative for a lost tracer.
    fn add(&mut self, touched: bool, a: f64) {
        let c = &mut self.0[!touched as usize];
        let lost = !(a > 0.0 && a.is_finite());
        c[0] += 1;
        c[1] += lost as u64;
        c[2] += (!lost && !(0.5..0.9).contains(&a)) as u64;
    }

    fn print(&self, name: &str, periods: usize) {
        let [t, u] = self.0;
        let n = (t[0] + u[0]) as f64;
        let p = |x: u64| format!("{x} ({:.4}%)", 100.0 * x as f64 / n);
        println!(
            "{name}, {periods} periods: touched {}, of them lost {}, far {} | not touched: lost {}, far {} | inside {} | held {}, hits each {:.2}",
            p(t[0]),
            p(t[1]),
            p(t[2]),
            p(u[1]),
            p(u[2]),
            p(self.1),
            p(self.2),
            self.3 as f64 / n
        );
    }
}

fn size(r: f64, v2: f64) -> f64 {
    1.0 / (2.0 / r - v2)
}

#[derive(Clone, Copy, PartialEq)]
enum How {
    /// Steps this many times shorter than the ring's.
    Steps(u32),
    /// The moons have discs but do not pull on the tracers.
    NoPull,
    /// Also inside its disc a moon pulls as a point, as it did at first, and not
    /// as a ball of even density does.
    Point,
    NotSolid,
    /// This many times shorter while a moon's Hill radius is wider than its disc,
    /// or only while none is.
    Out(u32),
    In(u32),
}

/// Whether a moon's Hill radius is wider than its disc where it is now.
fn is_out(moons: &Moons) -> bool {
    let one = |m: &Moon| (m.gm / 3.0).cbrt() * m.r.norm() > disc_radius(m.gm);
    moons.list.iter().any(one)
}

/// What is to be added to half a step's pull at `r` for [`How::Point`].
fn sharpen(moons: &Moons, r: Vec3) -> Vec3 {
    let one = |m: &Moon| {
        let (d, disc) = (m.r - r, disc_radius(m.gm));
        let far = d.norm().max(1e-12);
        let more = (far.powi(-3) - disc.powi(-3)).max(0.0);
        d * (m.gm * more * 0.5 * moons.dt)
    };
    moons.list.iter().fold(Vec3::ZERO, |a, m| a + one(m))
}

/// What the moons pull a tracer at `r` by in half a step.
fn kick(moons: &Moons, r: Vec3) -> Vec3 {
    let one = |m: &Moon| {
        let (d, d2) = (m.r - r, m.r.norm2());
        let far = d.norm().max(disc_radius(m.gm));
        let direct = d * (m.gm / (far * far * far));
        (direct - m.r * (m.gm / (d2 * d2.sqrt()))) * (0.5 * moons.dt)
    };
    moons.list.iter().fold(Vec3::ZERO, |a, m| a + one(m))
}

/// Change the half kick that comes next, or the one that has just been.
fn change(t: &mut MoonTracers, how: How) {
    for (r, v) in t.r.iter().zip(&mut t.v) {
        match how {
            How::NoPull => *v -= kick(&t.moons, *r),
            How::Point => *v += sharpen(&t.moons, *r),
            _ => {}
        }
    }
}

fn run(mut t: MoonTracers, how: How, marks: &[u64], out: &mut [Count]) {
    let mut inside = vec![false; t.r.len()];
    let whole = t.moons.dt;
    for step in 1..=*marks.last().expect("marks") {
        let (was, moons, hits) = (t.r.clone(), t.moons.list.clone(), t.hits.clone());
        let parts = match how {
            How::Out(k) if is_out(&t.moons) => k,
            How::In(k) if !is_out(&t.moons) => k,
            _ => 1,
        };
        t.moons.dt = whole / parts as f64;
        for _ in 0..parts {
            change(&mut t, how);
            t.step();
            change(&mut t, how);
        }
        for m in &moons {
            let Some(now) = t.moons.get(m.id) else {
                continue;
            };
            let hill = (m.gm / 3.0).cbrt() * m.r.norm();
            for (i, r) in
                t.r.iter()
                    .enumerate()
                    .filter(|(i, _)| t.hits[*i] == hits[*i])
            {
                inside[i] |= closest_approach(m.r - was[i], now.r - *r) < hill;
            }
        }
        if let Some(k) = marks.iter().position(|m| *m == step) {
            out[k].1 = inside.iter().filter(|x| **x).count() as u64;
            let held = |r: &Vec3| {
                let near = |m: &Moon| (m.r - *r).norm() < 1.2 * disc_radius(m.gm);
                t.moons.list.iter().any(near)
            };
            out[k].2 = t.r.iter().filter(|r| held(r)).count() as u64;
            out[k].3 = t.hits.iter().map(|h| *h as u64).sum();
            for ((r, v), hits) in t.r.iter().zip(&t.v).zip(&t.hits) {
                out[k].add(*hits > 0, size(r.norm(), v.norm2()));
            }
        }
    }
}

type Plan = (&'static str, How, &'static [u32]);

const FAULT: &[Plan] = &[
    ("today's step", How::Steps(1), &[20, 100]),
    ("steps 4 times shorter", How::Steps(4), &[20, 100]),
    ("steps 16 times shorter", How::Steps(16), &[20]),
    ("no pull", How::NoPull, &[20, 100]),
    ("not solid", How::NotSolid, &[20, 100]),
];
const BALL: &[Plan] = &[
    ("like a point", How::Point, &[20, 100]),
    ("today's step", How::Steps(1), &[20, 100]),
    ("steps 16 times shorter", How::Steps(16), &[20]),
];

/// Moons set down in the ring, and what two or eight of the heaviest merge into.
fn balls() -> Vec<(&'static str, Vec<Moon>)> {
    let thrown = |gm: f64| {
        let mut m = at(0, gm, 0.95, 0.0);
        m.v += Vec3::new(-0.28, 0.0, 0.0);
        vec![m]
    };
    vec![
        ("parked, 1e-5", vec![at(0, 1e-5, 0.7, 0.0)]),
        ("parked, 3e-4", vec![at(0, 3e-4, 0.7, 0.0)]),
        ("thrown, 3e-4", thrown(3e-4)),
        ("parked, 6e-4", vec![at(0, 6e-4, 0.7, 0.0)]),
        ("thrown, 6e-4", thrown(6e-4)),
        ("parked, 2.4e-3", vec![at(0, 2.4e-3, 0.7, 0.0)]),
        ("thrown, 2.4e-3", thrown(2.4e-3)),
    ]
}

const LONG: &[Plan] = &[
    ("today's step", How::Steps(1), &[20, 100]),
    ("steps 16 times shorter", How::Steps(16), &[20, 100]),
];

const FINER: &[Plan] = &[
    ("today's step", How::Steps(1), &[20, 50, 100]),
    ("steps 4 times shorter", How::Steps(4), &[20, 50, 100]),
    ("steps 16 times shorter", How::Steps(16), &[20, 50, 100]),
    ("steps 64 times shorter", How::Steps(64), &[20]),
];

fn inwards() -> Vec<(&'static str, Vec<Moon>)> {
    let keep = ["thrown, 1e-5", "thrown, 3e-4", "parked, 3e-4"];
    let all = setups().into_iter();
    all.filter(|s| keep.contains(&s.0)).collect()
}

fn two() -> Vec<(&'static str, Vec<Moon>)> {
    out().into_iter().filter(|s| s.1.len() == 2).collect()
}

const WHERE: &[Plan] = &[
    ("today's step", How::Steps(1), &[20, 100]),
    ("16 times shorter far out", How::Out(16), &[20, 100]),
    ("16 times shorter near", How::In(16), &[20, 100]),
    ("steps 16 times shorter", How::Steps(16), &[20, 100]),
];

fn giants() -> Vec<(&'static str, Vec<Moon>)> {
    let thrown = |gm: f64| {
        let mut m = at(0, gm, 0.95, 0.0);
        m.v += Vec3::new(-0.28, 0.0, 0.0);
        vec![m]
    };
    vec![
        ("parked, 9e-4", vec![at(0, 9e-4, 0.7, 0.0)]),
        ("thrown, 9e-4", thrown(9e-4)),
        ("parked, 1.2e-3", vec![at(0, 1.2e-3, 0.7, 0.0)]),
        ("thrown, 1.2e-3", thrown(1.2e-3)),
    ]
}

/// Moons let go forwards with the hardest push there is. From 1.0 one goes out
/// to 1.86, from 0.8 to 1.49 and from 0.6 to 1.11.
fn out() -> Vec<(&'static str, Vec<Moon>)> {
    let forwards = |id: u32, gm: f64, d: f64, turn: f64| {
        let (s, c) = (turn * std::f64::consts::TAU).sin_cos();
        let m = MoonMove::thrown(0, [d * c, d * s], [-s, c], gm);
        let [r, v] = [m.pos, m.vel].map(|x| Vec3::new(x[0], x[1], 0.0));
        Moon { id, gm, r, v }
    };
    let mut through = at(0, 3e-4, 0.95, 0.0);
    through.v += Vec3::new(-0.28, 0.0, 0.0);
    vec![
        ("from 1.0, 3e-4", vec![forwards(0, 3e-4, 1.0, 0.0)]),
        ("from 1.0, 1e-5", vec![forwards(0, 1e-5, 1.0, 0.0)]),
        ("from 0.8, 3e-4", vec![forwards(0, 3e-4, 0.8, 0.0)]),
        ("from 0.8, 1e-5", vec![forwards(0, 1e-5, 0.8, 0.0)]),
        ("from 0.6, 3e-4", vec![forwards(0, 3e-4, 0.6, 0.0)]),
        (
            "one of 3e-4 through the ring and one from 1.0",
            vec![through, forwards(1, 3e-4, 1.0, 0.5)],
        ),
    ]
}

fn pushed() -> Vec<(&'static str, Vec<Moon>)> {
    // On an eccentricity of 0.3, let go at the farthest point.
    let from = |id: u32, near: f64, turn: f64| {
        let mut m = at(id, 3e-4, near * 1.3 / 0.7, turn);
        m.v = m.v * f64::sqrt(0.7);
        m
    };
    vec![
        ("pushed to 1.1 to 2.04", vec![from(0, 1.1, 0.0)]),
        (
            "one from 0.45 to 0.84, one pushed",
            vec![from(0, 0.45, 0.0), from(1, 1.1, 0.5)],
        ),
    ]
}

fn cpu(n: u64, setups: Vec<(&str, Vec<Moon>)>, hows: &[Plan]) {
    let (h, sc) = Header::ring_scenario(301, n).expect("scenario");
    let planet = (sc.state.massive.pos[0], sc.state.massive.vel[0]);
    for (name, moons) in setups {
        let r = disc_radius(moons[0].gm);
        println!(
            "\n{name}: disc {r:.4}, one step's pull at its surface at most {:.4} of the ring's speed there",
            moons[0].gm / (r * r) * h.dt / 1.2
        );
        for &(what, how, periods) in hows {
            let part = if let How::Steps(k) = how { k } else { 1 };
            let dt = h.dt / part as f64;
            let marks: Vec<u64> = periods
                .iter()
                .map(|p| (*p as f64 * PERIOD / dt) as u64)
                .collect();
            let all = MoonTracers::from_tracers(
                Moons::new(1.0, dt, moons.clone()),
                &sc.state.tracers,
                planet,
            );
            let share = all.r.len().div_ceil(THREADS);
            let parts: Vec<Vec<Count>> = std::thread::scope(|s| {
                let jobs: Vec<_> = (0..THREADS)
                    .map(|k| {
                        let range = k * share..((k + 1) * share).min(all.r.len());
                        let (r, v) = (all.r[range.clone()].to_vec(), all.v[range].to_vec());
                        let mut t = MoonTracers::new(all.moons.clone(), r, v);
                        t.solid = how != How::NotSolid;
                        // Another chance for each thread.
                        t.step = k as u32 * 1_000_003;
                        let marks = &marks;
                        s.spawn(move || {
                            let mut out: Vec<_> = marks.iter().map(|_| Count::default()).collect();
                            run(t, how, marks, &mut out);
                            out
                        })
                    })
                    .collect();
                jobs.into_iter()
                    .map(|j| j.join().expect("thread"))
                    .collect()
            });
            if all.moons.list.len() > 1 {
                // Whether the moons themselves went the same way.
                let mut m = all.moons.clone();
                for step in 1..=*marks.last().expect("marks") {
                    m.step();
                    if marks.contains(&step) {
                        let one = |x: &Moon| (x.id, x.orbit(1.0), x.r.norm());
                        println!("moons: {:?}", m.list.iter().map(one).collect::<Vec<_>>());
                    }
                }
            }
            for (k, p) in periods.iter().enumerate() {
                let mut sum = Count::default();
                for c in &parts {
                    sum.1 += c[k].1;
                    sum.2 += c[k].2;
                    sum.3 += c[k].3;
                    for (to, from) in sum.0.iter_mut().flatten().zip(c[k].0.iter().flatten()) {
                        *to += from;
                    }
                }
                sum.print(what, *p as usize);
            }
        }
    }
}

fn gpu(n: u64, setups_to_run: usize) {
    let ctx = GpuContext::new().expect("GPU");
    let (h, sc): (Header, Scenario) = Header::ring_scenario(301, n).expect("scenario");
    for (name, moons) in setups().into_iter().take(setups_to_run) {
        println!("\n{name}, {n} on the GPU");
        for solid in [true, false] {
            let mut ring =
                GpuRing::new(&ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, None).expect("ring");
            // Not solid is a kick as before there were steps about the moons.
            let method = match solid {
                true => TracerMethod::Solid,
                false => TracerMethod::Kicks,
            };
            ring.set_method(method).expect("method");
            let states: Vec<MoonState> = moons.iter().map(Moon::state).collect();
            ring.start_moons(&states).expect("moons");
            let mut done = 0;
            for periods in [20usize, 100] {
                let to = (periods as f64 * PERIOD / h.dt) as u64;
                while done < to {
                    let b = (to - done).min(200);
                    ring.advance(b).expect("step");
                    done += b;
                }
                let c = ring.client();
                let (state, params) = (ring.sim.read_state(c), ring.sim.read_params(c));
                let tilts = ring.sim.read_tilts(c);
                let mut sum = Count::default();
                for (i, (s, p)) in state.iter().zip(&params).enumerate() {
                    let [dr, u, w] = [s[0] as f64, s[1] as f64, s[2] as f64];
                    let (r0, vc) = (p[0] as f64, p[1] as f64);
                    let v2 = vc * vc * (u * u + (1.0 + w) * (1.0 + w));
                    let touched = tilts.as_ref().is_some_and(|t| t[i] != 0);
                    sum.add(touched, size(r0 * (1.0 + dr), v2));
                }
                sum.print(if solid { "solid" } else { "not solid" }, periods);
            }
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let what = args.next().unwrap_or_default();
    let n = args.next().map(|a| a.parse().expect("a number of tracers"));
    match what.as_str() {
        "cpu" => cpu(n.unwrap_or(20_000), setups(), FAULT),
        "ball" => cpu(n.unwrap_or(20_000), balls(), BALL),
        "giants" => cpu(n.unwrap_or(20_000), giants(), BALL),
        "where" => {
            let thrown = inwards().into_iter().filter(|s| s.0 == "thrown, 3e-4");
            cpu(n.unwrap_or(20_000), thrown.chain(two()).collect(), WHERE)
        }
        "two" => cpu(n.unwrap_or(20_000), two(), FINER),
        "in" => cpu(n.unwrap_or(20_000), inwards(), LONG),
        "out" => cpu(n.unwrap_or(20_000), out(), LONG),
        "pushed" => cpu(n.unwrap_or(20_000), pushed(), LONG),
        "gpu" => {
            let few = args.next().map(|a| a.parse().expect("a number of setups"));
            gpu(n.unwrap_or(1_000_000), few.unwrap_or(5))
        }
        _ => panic!("solid_fault cpu|ball|giants|out|pushed|in|where|two|gpu [TRACERS]"),
    }
}
