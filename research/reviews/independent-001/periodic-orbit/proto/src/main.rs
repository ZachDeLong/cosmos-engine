//! Region-split reconstruction prototype (independent review 001).
//! Standalone, CPU f64, exploratory research code. See ../DESIGN.md.
//!
//!   region-split selftest
//!   region-split case key=value ...     (keys: see `parse`)

mod grid;
mod hybrid;
mod integ;
mod model;
mod po;
mod util;

use hybrid::Config;
use integ::{advance, rk4, to_cart, Bodies, Moon};
use model::{Forcing, TracerModel};
use std::f64::consts::PI;

fn parse(args: &[String]) -> Config {
    let mut c = Config::default();
    for a in args {
        let (k, v) = a.split_once('=').unwrap_or_else(|| panic!("expected key=value, got {a}"));
        let f = || v.parse::<f64>().unwrap();
        let u = || v.parse::<usize>().unwrap();
        match k {
            "label" => c.label = v.into(),
            "seed" => c.seed = v.parse().unwrap(),
            "pseed" => c.probe_seed = v.parse().unwrap(),
            "ring" => {
                let (a, b) = v.split_once(',').unwrap();
                c.r_lo = a.parse().unwrap();
                c.r_hi = b.parse().unwrap();
            }
            "mu" => c.mu0 = f(),
            "edits" => c.edits = v.split(',').map(|e| { let (t, m) = e.split_once(':').unwrap(); (t.parse().unwrap(), m.parse().unwrap()) }).collect(),
            "T" => c.t_end = f(),
            "grid" => {
                let (a, b) = v.split_once('x').unwrap();
                c.nr = a.parse().unwrap();
                c.na = b.parse().unwrap();
            }
            "audit" => c.n_audit = u(),
            "probes" => c.n_probe = u(),
            "nu" => c.nu_star = f(),
            "i2" => c.i2_star = f(),
            "c2" => c.c2 = f(),
            "c1" => c.c1 = f(),
            "tol" => c.tol = f(),
            "wphi" => c.wphi = f(),
            "trig" => c.trig = f(),
            "safety" => c.safety = f(),
            "steps" => c.steps = u(),
            "nodesteps" => c.node_steps = u(),
            "nodeorder" => c.node_order4 = u() == 4,
            "order" => { c.order4 = u() == 4; c.node_order4 = c.order4; }
            "threads" => c.threads = u(),
            "sigma_e" => c.sigma_e = f(),
            "dens" => c.dens = u() != 0,
            "online" => c.online = u() != 0,
            "band" => c.fixed_band = Some(f()),
            "demote" => c.demote_test = u() != 0,
            "rem" => c.rem_elem = v == "elem",
            "ups" => c.ups = u(),
            "pin" => c.pin = u() as u8,
            "prof" => c.prof = u() != 0,
            "estraw" => c.est_raw = u() != 0,
            "decide" => c.decide_probe = v == "probe",
            "ppc" => c.ppc = u(),
            "model" => c.model = match v { "lin" => 0, "po0" => 1, "po1" => 2, _ => panic!("model=lin|po0|po1") },
            "tda" => c.tda = f(),
            "strides" => c.strides = v.split(',').map(|s| { let (a, b) = s.split_once('x').unwrap(); (a.parse().unwrap(), b.parse().unwrap()) }).collect(),
            _ => panic!("unknown key {k}"),
        }
    }
    c
}

fn selftest() {
    let mu = 1e-5;
    let moon = Moon::new(mu);
    let fc = Forcing::new(0.38, 0.975, 2.5e-4, 4);
    let labs: Vec<[f64; 2]> = (0..48).map(|i| [0.56 + 0.006 * i as f64, 0.37 * i as f64]).collect();
    let mk = || {
        let mut b = Bodies::default();
        for l in &labs {
            b.push_polar([l[0], l[1], 0.0, l[0].powf(-1.5)]);
        }
        b
    };
    let t1 = 50.0 * 2.0 * PI;

    // 1. Integrator convergence and agreement with RK4.
    let (mut b64, mut b128, mut b2) = (mk(), mk(), mk());
    advance(&mut b64, &moon, 0.0, t1, 64, true, 4);
    advance(&mut b128, &moon, 0.0, t1, 128, true, 4);
    advance(&mut b2, &moon, 0.0, t1, 256, false, 4);
    let (mut d1, mut d2, mut d3) = (0.0f64, 0.0f64, 0.0f64);
    for i in 0..labs.len() {
        let mut q = to_cart([labs[i][0], labs[i][1], 0.0, labs[i][0].powf(-1.5)]);
        rk4(&mut q, &moon, 0.0, t1, 50 * 20000);
        let r = labs[i][0];
        d1 = d1.max((b64.x[i] - b128.x[i]).hypot(b64.y[i] - b128.y[i]) / r);
        d2 = d2.max((b128.x[i] - q[0]).hypot(b128.y[i] - q[1]) / r);
        d3 = d3.max((b2.x[i] - b128.x[i]).hypot(b2.y[i] - b128.y[i]) / r);
    }
    println!("integrator, 50 periods, max normalised position difference:");
    println!("  WH4 64 vs WH4 128 steps      {d1:.3e}");
    println!("  WH4 128 vs RK4 20000 steps   {d2:.3e}");
    println!("  WH2 256 vs WH4 128 steps     {d3:.3e}");

    // 2. Model round trip and exactness without a moon.
    let m0 = Moon::new(0.0);
    let (mut rt, mut ex) = (0.0f64, 0.0f64);
    let mut bk = Bodies::default();
    let ics: Vec<[f64; 4]> = labs.iter().enumerate().map(|(i, l)| [l[0], l[1], 1e-3 * (i as f64).sin(), l[0].powf(-1.5) * (1.0 + 2e-3 * (i as f64).cos())]).collect();
    for p in &ics {
        bk.push_polar(*p);
    }
    advance(&mut bk, &m0, 0.0, t1, 64, true, 4);
    for (i, p) in ics.iter().enumerate() {
        let m = TracerModel::fit(*p, 0.0, &moon, &fc);
        let e = m.eval(0.0, &moon, &fc);
        rt = rt.max((e[0] - p[0]).abs()).max(util::wrap(e[1] - p[1]).abs()).max((e[2] - p[2]).abs()).max((e[3] - p[3]).abs());
        assert!(m.ok, "fit failed at {:?}", p);
        let mk0 = TracerModel::fit(*p, 0.0, &m0, &fc);
        let c = to_cart(mk0.eval(t1, &m0, &fc));
        ex = ex.max((c[0] - bk.x[i]).hypot(c[1] - bk.y[i]) / p[0]);
    }
    println!("model: fit/eval round trip max component error {rt:.3e}");
    println!("model: no-moon eccentric orbit vs integrator after 50 periods {ex:.3e}");
}

fn main() {
    util::set_idle_priority();
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("selftest") => selftest(),
        Some("podebug") => podebug(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap(), args.get(5).map_or(0.0, |s| s.parse().unwrap())),
        Some("polin") => polin(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap()),
        Some("potab") => potab(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap()),
        Some("bench") => bench(args.get(2).map_or(1e-5, |s| s.parse().unwrap())),
        Some("potest") => potest(args.get(2).map_or(1e-5, |s| s.parse().unwrap())),
        Some("case") => {
            let cfg = parse(&args[2..]);
            println!("# config {cfg:?}");
            println!("{}", hybrid::HEADER);
            print!("{}", hybrid::run(&cfg));
        }
        _ => eprintln!("usage: po-recon selftest | potest [mu] | case key=value ..."),
    }
}

fn kepler_polar(a: f64, e: f64, pom: f64, m: f64) -> [f64; 4] {
    let mut ee = m + e * m.sin();
    for _ in 0..12 {
        ee -= (ee - e * ee.sin() - m) / (1.0 - e * ee.cos());
    }
    let (se, ce) = ee.sin_cos();
    let den = 1.0 - e * ce;
    let q = (1.0 - e * e).sqrt();
    let n = a.powf(-1.5);
    [a * den, pom + (q * se).atan2(ce - e), a * e * se * n / den, q * n / (den * den)]
}

/// Periodic-orbit diagnostics and the cheap winding test: the part of the
/// free-element remainder that a label grid cannot hold, per model.
///
/// A cluster of 33 tracers 1e-5 apart in radius at one angle is integrated
/// directly. At each checkpoint every tracer is refitted, the remainder
/// (refit minus propagated initial fit) is detrended by a quadratic in
/// radius, and the largest residual is the un-interpolable amplitude.
fn potest(mu: f64) {
    let th = 8;
    let moon = Moon::new(mu);
    let mut fc = Forcing::new(0.38, 0.975, 2.5e-4, th);
    println!("# node diagnostics, mu = {mu:e}");
    println!("# a\tnu\tkappa_c\tnu-kappa_c\tD0max/a\t|D0-linear|/a\tQmax/a\tIm<p_y>/a\tclosure");
    for a in [0.58, 0.62, 0.6255, 0.66, 0.7107, 0.74, 0.757, 0.7608, 0.80, 0.84] {
        match po::build_node_why(a, &moon, &fc) {
            Ok((_, _, i)) => println!("NODE\t{a}\t{:.9}\t{:.9}\t{:.3e}\t{:.3e}\t{:.3e}\t{:.3e}\t{:.6}\t{:.1e}", i.nu, i.kc, i.nu - i.kc, i.d0_max, i.d0_minus_linear, i.q_max, i.py_im_mean, i.closure),
            Err(w) => println!("NODE\t{a}\tno orbit: {w}"),
        }
    }
    let tab = po::PoTable::build(mu, 0.50, 0.90, 1e-4, &fc, th);
    println!("# table: {} radii, {} failed, {:.1} MB, {:.2} s on {th} threads", tab.na, tab.n_fail, tab.bytes() as f64 / 1e6, tab.gen_secs);
    let why: Vec<&str> = util::par_map(tab.na, th, |i| if tab.ok[i] { "" } else { po::build_node_why(tab.a_lo + i as f64 * tab.da, &moon, &fc).err().unwrap_or("?") });
    let mut i = 0;
    while i < tab.na {
        let mut k = i;
        while k + 1 < tab.na && why[k + 1] == why[i] {
            k += 1;
        }
        if !why[i].is_empty() {
            println!("# no orbit for a in [{:.4}, {:.4}]: {}", tab.a_lo + i as f64 * tab.da, tab.a_lo + k as f64 * tab.da, why[i]);
        }
        i = k + 1;
    }
    fc.po.push(tab);

    // Clusters.
    const NC: usize = 33;
    let mut centers: Vec<(String, f64, f64)> = Vec::new();
    for j in [2usize, 3, 4] {
        let ares = ((j as f64 - 1.0) / j as f64).powf(2.0 / 3.0);
        for x in [-0.02, -0.0125, -0.008, -0.006, -0.004, -0.003, -0.002, 0.002, 0.003, 0.004, 0.006, 0.008, 0.0125, 0.02] {
            centers.push((format!("{j}:{}", j - 1), x, ares * (1.0 + x)));
        }
    }
    for p in [5usize, 7] {
        let ares = ((p as f64 - 2.0) / p as f64).powf(2.0 / 3.0);
        for x in [-0.004, -0.002, -0.001, -0.0005, 0.0005, 0.001, 0.002, 0.004] {
            centers.push((format!("{p}:{}", p - 2), x, ares * (1.0 + x)));
        }
    }
    centers.push(("far".into(), 0.0, 0.68));
    println!("# winding amplitude W (un-interpolable part of the free-element remainder), tolerance 2.5e-4");
    println!("WIND\te0\tres\tx\tperiods\tW_lin\tW_po0\tW_po1");
    for e0 in [0.0, 3e-3, 1e-2] {
        let mut b = Bodies::default();
        let mut ics = Vec::new();
        for (_, _, ac) in &centers {
            for k in 0..NC {
                let a = ac + (k as f64 - 16.0) * 1e-5;
                let p = if e0 > 0.0 { kepler_polar(a, e0, 1.0, 0.7 - 1.0) } else { [a, 0.7, 0.0, a.powf(-1.5)] };
                ics.push(p);
                b.push_polar(p);
            }
        }
        let mut m0: Vec<Vec<TracerModel>> = Vec::new();
        for mode in 0..3u8 {
            fc.mode = mode;
            m0.push(util::par_map(ics.len(), th, |i| TracerModel::fit(ics[i], 0.0, &moon, &fc)));
        }
        let mut tprev = 0.0;
        for cp in [100.0, 400.0, 1000.0] {
            let t = cp * 2.0 * PI;
            advance(&mut b, &moon, tprev, t, 128, true, th);
            tprev = t;
            let mut w = vec![[f64::NAN; 3]; centers.len()];
            for mode in 0..3u8 {
                fc.mode = mode;
                let rem: Vec<Option<[f64; 4]>> = util::par_map(ics.len(), th, |i| {
                    let mp = &m0[mode as usize][i];
                    let mf = TracerModel::fit(b.polar(i), t, &moon, &fc);
                    if !mp.ok || !mf.ok {
                        return None;
                    }
                    let (pom, mm) = (mp.pom0 + mp.pomdot * t, mp.m0 + mp.kap * t);
                    Some([(mf.af - mp.af) / mp.af, mf.e * mf.pom0.cos() - mp.e * pom.cos(), mf.e * mf.pom0.sin() - mp.e * pom.sin(), util::wrap(mf.pom0 + mf.m0 - pom - mm)])
                });
                for (c, wc) in w.iter_mut().enumerate() {
                    let r: Vec<[f64; 4]> = match (0..NC).map(|k| rem[c * NC + k]).collect::<Option<Vec<_>>>() {
                        Some(r) => r,
                        None => continue,
                    };
                    // Quadratic least squares in u = k − 16 via orthogonal polynomials.
                    let us: Vec<f64> = (0..NC).map(|k| k as f64 - 16.0).collect();
                    let s2: f64 = us.iter().map(|u| u * u).sum::<f64>() / NC as f64;
                    let q: Vec<f64> = us.iter().map(|u| u * u - s2).collect();
                    let (nu2, nq2): (f64, f64) = (us.iter().map(|u| u * u).sum(), q.iter().map(|x| x * x).sum());
                    let mut wmax = 0.0f64;
                    for comp in 0..4 {
                        let mean: f64 = r.iter().map(|v| v[comp]).sum::<f64>() / NC as f64;
                        let b1: f64 = r.iter().zip(&us).map(|(v, u)| v[comp] * u).sum::<f64>() / nu2;
                        let b2: f64 = r.iter().zip(&q).map(|(v, x)| v[comp] * x).sum::<f64>() / nq2;
                        for k in 0..NC {
                            wmax = wmax.max((r[k][comp] - mean - b1 * us[k] - b2 * q[k]).abs());
                        }
                    }
                    wc[mode as usize] = wmax;
                }
            }
            for (c, (name, x, _)) in centers.iter().enumerate() {
                println!("WIND\t{e0:.0e}\t{name}\t{x}\t{cp}\t{:.3e}\t{:.3e}\t{:.3e}", w[c][0], w[c][1], w[c][2]);
            }
        }
    }
}

/// Development aid: remainder components across one cluster.
pub fn podebug(mu: f64, ac: f64, periods: f64, e0: f64) {
    let th = 8;
    let moon = Moon::new(mu);
    let mut fc = Forcing::new(0.38, 0.975, 2.5e-4, th);
    fc.po.push(po::PoTable::build(mu, ac - 0.02, ac + 0.02, 1e-4, &fc, th));
    let mut b = Bodies::default();
    let ics: Vec<[f64; 4]> = (0..33).map(|k| { let a = ac + (k as f64 - 16.0) * 1e-5; if e0 > 0.0 { kepler_polar(a, e0, 1.0, -0.3) } else { [a, 0.7, 0.0, a.powf(-1.5)] } }).collect();
    for p in &ics {
        b.push_polar(*p);
    }
    let t = periods * 2.0 * PI;
    advance(&mut b, &moon, 0.0, t, 128, true, th);
    for mode in [0u8, 2] {
        fc.mode = mode;
        println!("mode {mode}: k  abar  e_free  psi(t)  d_af/af  dk  dh  dlam | model-only state error (r, th)");
        for i in 0..33 {
            let mp = TracerModel::fit(ics[i], 0.0, &moon, &fc);
            let mf = TracerModel::fit(b.polar(i), t, &moon, &fc);
            let (pom, mm) = (mp.pom0 + mp.pomdot * t, mp.m0 + mp.kap * t);
            let ev = mp.eval(t, &moon, &fc);
            let tp = b.polar(i);
            println!(
                "{i}\t{:.7}\t{:.3e}\t{:.3}\t{:.3e}\t{:.3e}\t{:.3e}\t{:.3e}\t|\t{:.3e}\t{:.3e}\t{}{}",
                mp.abar, mp.e, util::wrap(mf.pom0 + mf.m0 - moon.lon(t)), (mf.af - mp.af) / mp.af, mf.e * mf.pom0.cos() - mp.e * pom.cos(), mf.e * mf.pom0.sin() - mp.e * pom.sin(), util::wrap(mf.pom0 + mf.m0 - pom - mm),
                (ev[0] - tp[0]) / tp[0], util::wrap(ev[1] - tp[1]), mp.ok, mf.ok
            );
        }
    }
}

/// Development aid: does the model error scale as e² (correct Floquet
/// linearisation) or as e? Initial states are the model's own at t = 0.
pub fn polin(mu: f64, abar: f64, periods: f64) {
    let th = 8;
    let moon = Moon::new(mu);
    let mut fc = Forcing::new(0.38, 0.975, 2.5e-4, th);
    fc.po.push(po::PoTable::build(mu, abar - 0.02, abar + 0.02, 1e-4, &fc, th));
    let t = periods * 2.0 * PI;
    for mode in [0u8, 2] {
        fc.mode = mode;
        println!("mode {mode}: e  max over 8 phases of |dr/r|, |dtheta| at {periods} periods and at 1 period");
        for e in [0.0, 1e-6, 1e-5, 1e-4, 3e-4, 1e-3, 3e-3, 1e-2] {
            let (mut er, mut et, mut er1, mut et1) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
            for k in 0..8 {
                let af = abar / (1.0 - e * e);
                let (om, kap, pomdot) = model::rates(abar, af.powf(-1.5), &moon, &fc);
                let m = TracerModel { af, e, pom0: 0.4 + 0.9 * k as f64, m0: 0.3 + 2.1 * k as f64, abar, t0: 0.0, om, kap, pomdot, ok: true };
                let mut q = to_cart(m.eval(0.0, &moon, &fc));
                rk4(&mut q, &moon, 0.0, 2.0 * PI, 20000);
                let (p, ev) = (integ::to_polar(q), m.eval(2.0 * PI, &moon, &fc));
                er1 = er1.max(((ev[0] - p[0]) / p[0]).abs());
                et1 = et1.max(util::wrap(ev[1] - p[1]).abs());
                rk4(&mut q, &moon, 2.0 * PI, t, (periods as usize - 1) * 20000);
                let (p, ev) = (integ::to_polar(q), m.eval(t, &moon, &fc));
                er = er.max(((ev[0] - p[0]) / p[0]).abs());
                et = et.max(util::wrap(ev[1] - p[1]).abs());
            }
            println!("  {e:.0e}\t{er:.3e}\t{et:.3e}\t|\t{er1:.3e}\t{et1:.3e}");
        }
    }
}

/// Development aid: smoothness of table columns along radius (fourth
/// differences relative to value).
pub fn potab(mu: f64, lo: f64, hi: f64) {
    let moon = Moon::new(mu);
    let fc = Forcing::new(0.38, 0.975, 2.5e-4, 8);
    let t = po::PoTable::build(mu, lo, hi, 1e-4, &fc, 8);
    let _ = moon;
    let col = |i: usize, j: usize, c: usize| if c < 4 { t.d0(i, j * 4, c) } else { t.q(i, j, c - 4) };
    println!("a\tnu\tD0x(0)\tD0ydot(0)\tD0x(pi/2)\t| 4th differences: nu, D0x(0), D0ydot(0), D0y(pi/2), Qx_re(0)");
    for i in 2..t.na - 2 {
        let d4 = |f: &dyn Fn(usize) -> f64| f(i - 2) - 4.0 * f(i - 1) + 6.0 * f(i) - 4.0 * f(i + 1) + f(i + 2);
        println!(
            "{:.4}\t{:.10}\t{:.6e}\t{:.6e}\t{:.6e}\t|\t{:.2e}\t{:.2e}\t{:.2e}\t{:.2e}\t{:.2e}",
            t.a_lo + i as f64 * t.da, t.nu[i], col(i, 0, 0), col(i, 0, 3), col(i, 32, 0),
            d4(&|k| t.nu[k]), d4(&|k| col(k, 0, 0)), d4(&|k| col(k, 0, 3)), d4(&|k| col(k, 32, 1)), d4(&|k| col(k, 0, 4))
        );
    }
}

/// Unit costs on one thread: integrator steps, model evaluation and fit
/// for each model, table generation.
pub fn bench(mu: f64) {
    use std::time::Instant;
    let moon = Moon::new(mu);
    let mut fc = Forcing::new(0.38, 0.975, 2.5e-4, 8);
    for th in [16usize, 8] {
        let t0 = Instant::now();
        let t = po::PoTable::build(mu, 0.50, 0.90, 1e-4, &fc, th);
        println!("table build, {th} threads: {:.2} s wall for {} radii ({} without an orbit)", t0.elapsed().as_secs_f64(), t.na, t.n_fail);
    }
    let t0 = Instant::now();
    let tab = po::PoTable::build(mu, 0.50, 0.90, 1e-4, &fc, 1);
    println!("table build, 1 thread: {:.2} s for {} radii = {:.2} ms per radius; {:.1} MB f64", t0.elapsed().as_secs_f64(), tab.na, t0.elapsed().as_secs_f64() / tab.na as f64 * 1e3, tab.bytes() as f64 / 1e6);
    fc.po.push(tab);
    let n = 20000usize;
    let ics: Vec<[f64; 4]> = (0..n).map(|i| { let a = 0.56 + 0.28 * (i as f64 + 0.5) / n as f64; [a, 2.399963 * i as f64, 0.0, a.powf(-1.5)] }).collect();
    let mut b = Bodies::default();
    for p in &ics {
        b.push_polar(*p);
    }
    let t0 = Instant::now();
    advance(&mut b, &moon, 0.0, 2.0 * PI * 4.0, 128, true, 1);
    println!("WH4 at 128 macro-steps per period: {:.1} ns per tracer sub-step", t0.elapsed().as_secs_f64() / (n as f64 * 4.0 * 128.0 * 3.0) * 1e9);
    let t0 = Instant::now();
    advance(&mut b, &moon, 2.0 * PI * 4.0, 2.0 * PI * 24.0, 40, false, 1);
    println!("WH2 at 40 steps per period: {:.1} ns per tracer step", t0.elapsed().as_secs_f64() / (n as f64 * 20.0 * 40.0) * 1e9);
    for mode in [0u8, 2] {
        fc.mode = mode;
        let t0 = Instant::now();
        let ms: Vec<TracerModel> = ics.iter().map(|p| TracerModel::fit(*p, 0.0, &moon, &fc)).collect();
        let tf = t0.elapsed().as_secs_f64() / n as f64 * 1e6;
        let nok = ms.iter().filter(|m| m.ok).count();
        let t0 = Instant::now();
        let mut acc = 0.0;
        for rep in 0..5 {
            for m in &ms {
                if m.ok {
                    acc += m.eval(100.0 + rep as f64, &moon, &fc)[0];
                }
            }
        }
        let te = t0.elapsed().as_secs_f64() / (5 * nok) as f64 * 1e6;
        println!("mode {mode}: fit {tf:.2} us, eval {te:.3} us per tracer ({nok} of {n} fits ok, checksum {acc:.6})");
    }
}
