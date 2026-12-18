//! Region-split reconstruction prototype (independent review 001).
//! Standalone, CPU f64, exploratory research code. See ../DESIGN.md.
//!
//!   region-split selftest
//!   region-split case key=value ...     (keys: see `parse`)

mod grid;
mod hybrid;
mod integ;
mod model;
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
        Some("case") => {
            let cfg = parse(&args[2..]);
            println!("# config {cfg:?}");
            println!("{}", hybrid::HEADER);
            print!("{}", hybrid::run(&cfg));
        }
        _ => eprintln!("usage: region-split selftest | case key=value ..."),
    }
}
