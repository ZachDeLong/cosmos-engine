use cosmos_core::scenario::{self, RING_MOON_MASS, RING_PLANET_MASS};
use cosmos_reference::comparison::moon_period;
use cosmos_reference::lanes::{jacobi_planet_centred, resonance_radius, resonances, subset, tails};
use cosmos_reference::wh::WhTracers;

fn main() {
    let snaps = [500.0, 1000.37, 2000.0, 4000.61, 8000.0, 8000.29];
    let seeds = [20261217u64, 90210417];
    let hs: Vec<_> = seeds.iter().map(|&seed| std::thread::spawn(move || {
        let full = scenario::ring_fixture(1_000_000, seed, true);
        let p = full.state.massive.pos[0];
        let r0: Vec<f64> = full.state.tracers.pos.iter().map(|x| (*x - p).norm()).collect();
        let q = RING_MOON_MASS / RING_PLANET_MASS;
        let res = resonances();
        let at = |n: &str| resonance_radius(res.iter().find(|x| x.name == n).unwrap(), 1.0, q);
        let slots = subset(&r0, &[(at("3:2"), 96), (at("4:3"), 96)], 64, 1.0, q, 0.01);
        let mut sc = full.clone();
        sc.state.tracers.id = slots.iter().map(|s| full.state.tracers.id[s.0]).collect();
        sc.state.tracers.pos = slots.iter().map(|s| full.state.tracers.pos[s.0]).collect();
        sc.state.tracers.vel = slots.iter().map(|s| full.state.tracers.vel[s.0]).collect();
        let dt = full.period / 16.0;
        let mut wh = WhTracers::new(&sc.state, &sc.force, dt).unwrap();
        let tb = wh.perturber.unwrap();
        let cj0: Vec<f64> = (0..wh.r.len()).map(|i| jacobi_planet_centred(&tb, 0.0, wh.r[i], wh.v[i])).collect();
        let mut out = Vec::new();
        for tp in snaps {
            let target = (tp * moon_period() / dt).round() as u64;
            while wh.step < target { wh.step(); }
            let t = wh.time();
            let mut j: Vec<f64> = (0..wh.r.len()).map(|i| ((jacobi_planet_centred(&tb, t, wh.r[i], wh.v[i]) - cj0[i]) / cj0[i]).abs()).collect();
            let (m, p99, mx) = tails(&mut j);
            out.push(format!("t={tp}: median {m:.2e} p99 {p99:.2e} max {mx:.2e}"));
        }
        (seed, out)
    })).collect();
    for h in hs { let (s, o) = h.join().unwrap(); println!("seed {s}"); for l in o { println!("  {l}"); } }
}
