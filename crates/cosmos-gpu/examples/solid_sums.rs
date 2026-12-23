//! Sums over runs with solid moons, for comparing two versions of the code
//! (ADR-043). Build this file in both: they must print the same lines.
//!
//! ```text
//! solid_sums [TRACERS...]     default 1000000 3000000
//! ```
//!
//! Each line covers every word of the state, the tilts and the warnings, and the
//! picture or the sprites at the step and between two steps.

use cosmos_core::hash::StableHasher;
use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Header};
use cosmos_core::run4::{MoonEvent, MoonState, TracerMethod};
use cosmos_core::session::RingBackend;
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::View;
use cosmos_gpu::ring_session::GpuRing;
use cosmos_reference::moons::Moon;

fn at(id: u32, gm: f64, d: f64, turn: f64) -> Moon {
    let (s, c) = (turn * std::f64::consts::TAU).sin_cos();
    Moon::circular(id, gm, cosmos_core::Vec3::new(d * c, d * s, 0.0), 1.0)
}

/// From a slant, so that height shows.
fn view(tau: f64, radial: bool) -> View {
    let mut m = [0.0f32; 16];
    (m[0], m[5], m[9], m[15]) = (0.9, 0.7, 0.6, 1.0);
    View {
        view_proj: m,
        eye: [0.0, -40.0, 50.0],
        planet_radius: 0.3,
        moon_radius: 0.022,
        tau,
        size: (1280, 720),
        radial,
        gain: 10.0,
    }
}

fn hash(words: impl IntoIterator<Item = u32>) -> u64 {
    let mut h = StableHasher::default();
    for w in words {
        h.u32(w);
    }
    h.finish()
}

/// What the ring holds, and how many particles have splashed.
fn state(r: &GpuRing) -> ([u64; 3], usize) {
    let c = r.client();
    let bits = |x: f32| if x.is_nan() { u32::MAX } else { x.to_bits() };
    let tilts = r.sim.read_tilts(c).expect("solid moons");
    let wet = tilts.iter().filter(|&&t| t > 0).count();
    let s = r.sim.read_state(c);
    let of_state = hash(s.iter().flatten().map(|&x| bits(x)));
    let of_diag = hash(r.sim.read_diag(c));
    ([of_state, of_diag, hash(tilts)], wet)
}

fn picture(r: &GpuRing, tau: f64, radial: bool) -> u64 {
    let c = r.client();
    let v = view(tau, radial);
    let words = match r.sim.image(c, v) {
        Some(h) => {
            let all = c.read_one(h).expect("image");
            let words = &all.as_chunks::<4>().0[..1280 * 720 * 2];
            words.iter().map(|w| u32::from_le_bytes(*w)).collect()
        }
        None => {
            let (p, v) = r.sim.read_shown(c, tau).expect("solid moons");
            let all = p.iter().chain(&v).flatten();
            all.map(|x| x.to_bits()).collect::<Vec<_>>()
        }
    };
    hash(words)
}

fn main() {
    let sizes: Vec<u64> = std::env::args()
        .skip(1)
        .map(|a| a.parse().expect("a number of tracers"))
        .collect();
    let sizes = if sizes.is_empty() {
        vec![1_000_000, 3_000_000]
    } else {
        sizes
    };
    let ctx = GpuContext::new().expect("GPU");
    for n in sizes {
        for (name, seed) in [("one thrown", 151), ("eight", 152)] {
            let (h, sc) = Header::ring_scenario(seed, n).expect("scenario");
            let mut ring =
                GpuRing::new(&ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, None).expect("ring");
            drop(sc);
            ring.set_method(TracerMethod::Solid).expect("solid");
            let mut moons: Vec<Moon> = match name {
                "eight" => (0..8)
                    .map(|k| {
                        at(
                            k,
                            1e-6 * (1 + k) as f64,
                            0.5 + 0.055 * k as f64,
                            0.31 * k as f64,
                        )
                    })
                    .collect(),
                _ => vec![at(0, 1e-5, 0.95, 0.1)],
            };
            let first = moons[0].r;
            if name == "one thrown" {
                moons[0].v += first * -0.3;
            }
            let states: Vec<MoonState> = moons.iter().map(Moon::state).collect();
            ring.start_moons(&states).expect("moons");
            let line = |ring: &GpuRing, what: &str| {
                let (sum, wet) = state(ring);
                let pictures = [(0.0, false), (0.07, false), (0.15, true)]
                    .map(|(tau, radial)| picture(ring, tau, radial));
                println!(
                    "{n} {name}, {what} at {}: {wet} splashed, {:016x} {:016x} {:016x}, drawn {:016x} {:016x} {:016x}",
                    ring.sim.step, sum[0], sum[1], sum[2], pictures[0], pictures[1], pictures[2]
                );
            };
            // Short batches, each drawn in the pass that steps, then long ones.
            for b in [1, 1, 2, 3, 5] {
                ring.sim.want_image(view(0.05, false));
                ring.advance(b).expect("step");
            }
            line(&ring, "short");
            let pos = [0.0, 0.7];
            let moon = at(1, 2e-5, 0.7, 0.25).state();
            if name == "one thrown" {
                let tick = ring.sim.step;
                let moon = MoonState { pos, ..moon };
                ring.moon_event(&MoonEvent::Add { tick, moon })
                    .expect("another");
            }
            ring.advance_batches(&[1, 7, 30, 2], true).expect("step");
            line(&ring, "fused");
            ring.advance(300).expect("step");
            line(&ring, "long");
        }
    }
}
