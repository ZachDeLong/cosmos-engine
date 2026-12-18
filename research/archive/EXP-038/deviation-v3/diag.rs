#[path = "C:/Users/zachd/cosmos-engine/research/reviews/gpu-efficiency-001/correctors/src/sim.rs"]
mod sim;
use sim::*;
use cosmos_core::{Vec3, scenario};
use cosmos_reference::{wh::WhTracers, comparison::moon_period};
fn main() {
    let full = scenario::ring_fixture(4096, 20261217, true);
    let dt = full.period / 16.0;
    let wh = WhTracers::new(&full.state, &full.force, dt).unwrap();
    let n = 256usize;
    let (r0, v0) = (wh.r[..n].to_vec(), wh.v[..n].to_vec());
    let steps = (500.0 * moon_period() / dt).round() as u64;
    let rn: Vec<f64> = r0.iter().map(|x| x.norm()).collect();
    let run_dkd = |pert: f64| {
        let mut r = r0.clone();
        if pert != 0.0 { for x in r.iter_mut() { x.x *= 1.0 + pert; } }
        let mut e = Ens::new(wh.gm_central, wh.perturber, r, v0.clone(), dt);
        e.apply_closed(&corrector(5, 1.0));
        let s = Scheme::Dkd.step();
        for _ in 0..steps { e.step(&s); }
        e
    };
    let run_kdk = || {
        let mut e = Ens::new(wh.gm_central, wh.perturber, r0.clone(), v0.clone(), dt);
        e.apply_closed(&corrector(5, 1.0));
        for op in inverse(&[Op::K(0.5), Op::D(0.5)]) { e.apply(op); }
        e.base = e.off; e.off = 0.0;
        let s = Scheme::Kdk.step();
        for _ in 0..steps { e.step(&s); }
        for op in [Op::K(0.5), Op::D(0.5)] { e.apply(op); }
        e
    };
    let a = run_dkd(0.0);
    let b = run_dkd(1e-15);
    let c = run_kdk();
    let d = |x: &Ens, y: &Ens| (0..n).map(|i| (x.r[i] - y.r[i]).norm() / rn[i]).fold(0.0f64, f64::max);
    println!("DKD vs DKD with 1e-16 relative x perturbation: {:.2e}", d(&a, &b));
    println!("DKD vs shifted KDK+P: {:.2e}", d(&a, &c));
    // Which tracers: radius of the worst
    let mut w: Vec<(f64, f64)> = (0..n).map(|i| ((a.r[i] - c.r[i]).norm() / rn[i], rn[i])).collect();
    w.sort_by(|x, y| y.0.total_cmp(&x.0));
    println!("worst: {:?}", &w[..5]);
    // Plain WH replica vs itself with 1e-16
    let _ = Vec3::ZERO;
    // DKD with the first half drift split in two: pure roundoff difference
    let mut e = Ens::new(wh.gm_central, wh.perturber, r0.clone(), v0.clone(), dt);
    e.apply_closed(&corrector(5, 1.0));
    let s = vec![Op::D(0.25), Op::D(0.25), Op::K(1.0), Op::D(0.5)];
    for _ in 0..steps { e.step(&s); }
    println!("DKD vs DKD with split drift: {:.2e}", d(&a, &e));
    // KDK replica vs KDK with kick merged (K(1) mid) i.e. DKD-like? KDK split drift
    let mut f = Ens::new(wh.gm_central, wh.perturber, r0.clone(), v0.clone(), dt);
    let mut g = f.clone();
    let s1 = Scheme::Kdk.step();
    let s2 = vec![Op::K(0.5), Op::D(0.5), Op::D(0.5), Op::K(0.5)];
    for _ in 0..steps { f.step(&s1); g.step(&s2); }
    println!("plain KDK vs KDK with split drift: {:.2e}", d(&f, &g));
}
