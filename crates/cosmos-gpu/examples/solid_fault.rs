//! How much of what solid moons do comes from the fault of the step near a moon
//! (research/notes/heavy-moon.md), and not from the splash?
//!
//! ```text
//! solid_fault cpu [TRACERS]    f64: today's step, short steps, no pull; 20,000
//! solid_fault gpu [TRACERS] [SETUPS]    the kernels, solid and not; 1,000,000,
//!                                        the first SETUPS of the five
//! ```
//!
//! A tracer is lost if its solve failed or it is unbound, and far if its orbit's
//! size is outside 0.5 to 0.9. Both are counted apart for tracers that have
//! touched a moon's disc and for those that have not.

use cosmos_core::Vec3;
use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Header};
use cosmos_core::run4::MoonState;
use cosmos_core::scenario::Scenario;
use cosmos_core::session::RingBackend;
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring_session::GpuRing;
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
struct Count([[u64; 3]; 2]);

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
            "{name}, {periods} periods: touched {}, of them lost {}, far {} | not touched: lost {}, far {}",
            p(t[0]),
            p(t[1]),
            p(t[2]),
            p(u[1]),
            p(u[2])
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
    NotSolid,
}

/// What the moons pull a tracer at `r` by in half a step.
fn kick(moons: &Moons, r: Vec3) -> Vec3 {
    let one = |m: &Moon| {
        let (d, d2) = (m.r - r, m.r.norm2());
        let direct = d * (m.gm / (d.norm2() * d.norm()));
        (direct - m.r * (m.gm / (d2 * d2.sqrt()))) * (0.5 * moons.dt)
    };
    moons.list.iter().fold(Vec3::ZERO, |a, m| a + one(m))
}

fn run(mut t: MoonTracers, how: How, marks: &[u64], out: &mut [Count]) {
    for step in 1..=*marks.last().expect("marks") {
        if how == How::NoPull {
            // Take each half kick away again.
            for (r, v) in t.r.iter().zip(&mut t.v) {
                *v -= kick(&t.moons, *r);
            }
        }
        t.step();
        if how == How::NoPull {
            for (r, v) in t.r.iter().zip(&mut t.v) {
                *v -= kick(&t.moons, *r);
            }
        }
        if let Some(k) = marks.iter().position(|m| *m == step) {
            for ((r, v), hits) in t.r.iter().zip(&t.v).zip(&t.hits) {
                out[k].add(*hits > 0, size(r.norm(), v.norm2()));
            }
        }
    }
}

fn cpu(n: u64) {
    let (h, sc) = Header::ring_scenario(301, n).expect("scenario");
    let planet = (sc.state.massive.pos[0], sc.state.massive.vel[0]);
    let hows = [
        ("today's step", How::Steps(1), &[20, 100][..]),
        ("steps 4 times shorter", How::Steps(4), &[20, 100]),
        ("steps 16 times shorter", How::Steps(16), &[20]),
        ("no pull", How::NoPull, &[20, 100]),
        ("not solid", How::NotSolid, &[20, 100]),
    ];
    for (name, moons) in setups() {
        let r = disc_radius(moons[0].gm);
        println!(
            "\n{name}: disc {r:.4}, one step's pull at its surface at most {:.4} of the ring's speed there",
            moons[0].gm / (r * r) * h.dt / 1.2
        );
        for (what, how, periods) in hows {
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
            for (k, p) in periods.iter().enumerate() {
                let mut sum = Count::default();
                for c in &parts {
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
            ring.set_solid(solid).expect("solid");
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
        "cpu" => cpu(n.unwrap_or(20_000)),
        "gpu" => {
            let few = args.next().map(|a| a.parse().expect("a number of setups"));
            gpu(n.unwrap_or(1_000_000), few.unwrap_or(5))
        }
        _ => panic!("solid_fault cpu|gpu [TRACERS]"),
    }
}
