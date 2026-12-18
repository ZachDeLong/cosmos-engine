//! CPU precision probe only. No GPU timings. Planar, circular initial tracers, GM=1.
use cosmos_core::Vec3;
use cosmos_reference::comparison::{Config, Method, Run, Setup};
fn drift([x, y, u, v]: [f32; 4], dt: f32) -> [f32; 4] {
    let r = (x * x + y * y).sqrt();
    let ia = 2. / r - (u * u + v * v);
    let a = 1. / ia;
    let n = (ia * ia * ia).sqrt();
    let ec = 1. - r * ia;
    let es = (x * u + y * v) / (n * a * a);
    let m = n * dt;
    let mut z = m;
    let mut ok = false;
    for _ in 0..8 {
        let s = z.sin();
        let c = z.cos();
        let d = (z - ec * s + es * (1. - c) - m) / (1. - ec * c + es * s);
        z -= d;
        if d.abs() <= 4. * f32::EPSILON * (1. + z.abs()) {
            ok = true;
            break;
        }
    }
    assert!(ok);
    let s = z.sin();
    let c = z.cos();
    let r1 = a * (1. - ec * c + es * s);
    let f = 1. - a / r * (1. - c);
    let g = dt - (z - s) / n;
    let fd = -a.sqrt() * s / (r1 * r);
    let gd = 1. - a / r1 * (1. - c);
    [
        f * x + g * u,
        f * y + g * v,
        fd * x + gd * u,
        fd * y + gd * v,
    ]
}
fn kick(x: f32, y: f32, moon: [f32; 2], h: f32) -> [f32; 2] {
    let [a, b] = moon;
    let dx = a - x;
    let dy = b - y;
    let d = dx * dx + dy * dy;
    let r = a * a + b * b;
    let g = 1e-5 / (d * d.sqrt());
    let j = 1e-5 / (r * r.sqrt());
    [(dx * g - a * j) * h, (dy * g - b * j) * h]
}
// Units of initial radius and circular speed. Keep deviations from circular
// motion small. State is radius-1, radial velocity, transverse velocity-1,
// and longitude relative to the unperturbed circular motion.
fn polar([r, u, v, phase]: [f32; 4], h: f32) -> [f32; 4] {
    let r1 = 1. + r;
    let dv = 2. * v + v * v + u * u;
    let di = -2. * r / r1 - dv;
    let ia = 1. + di;
    let root = ia.sqrt();
    let ec = r + r1 * dv;
    let es = r1 * u * root;
    let dm = h * (di * root + di / (root + 1.));
    let mut dz = dm;
    let mut ok = false;
    for _ in 0..8 {
        let (s, c) = (h + dz).sin_cos();
        let delta = (dz - dm - ec * s + es * (1. - c)) / (1. - ec * c + es * s);
        dz -= delta;
        if delta.abs() <= 4. * f32::EPSILON * (1. + dz.abs()) {
            ok = true;
            break;
        }
    }
    assert!(ok);
    let (s, c) = (h + dz).sin_cos();
    let ec2 = ec * c - es * s;
    let es2 = ec * s + es * c;
    let rp = (-ec2 - di) / ia;
    let up = es2 / ((1. + rp) * root);
    let vp = (r + r1 * v - rp) / (1. + rp);
    let k = 1. + (1. - ec * ec - es * es).sqrt();
    let corr = 2. * (es2.atan2(k - ec2) - es.atan2(k - ec));
    [rp, up, vp, phase + dz + corr]
}
fn probe(set: &Setup, spp: u64, moon: bool, mode: usize) -> Run {
    // Reuse output layout and initial conditions. Overwrite all later states.
    let mut run = set.run(Method::WisdomHolman, spp, moon, false);
    if mode == 0 {
        return run;
    }
    let steps = run.n_steps as usize;
    let dt = run.dt as f32;
    let m: Vec<_> = (0..=steps)
        .map(|i| {
            let (s, c) = (i as f64 * run.dt * 1.00001_f64.sqrt()).sin_cos();
            [c as f32, s as f32]
        })
        .collect();
    for j in 0..set.cfg.n_tracers {
        let p = run.pos[0][j];
        let v = run.vel[0][j];
        let mut state = [p.x as f32, p.y as f32, v.x as f32, v.y as f32];
        let r0 = set.r0[j] as f32;
        let vc = 1. / r0.sqrt();
        let h = dt * vc / r0;
        let a = (p.y as f32).atan2(p.x as f32);
        let mut z = [0f32; 4];
        let mut raw = state;
        for i in 0..steps {
            if mode == 1 {
                if moon {
                    let [u, v] = kick(state[0], state[1], m[i], dt * 0.5);
                    state[2] += u;
                    state[3] += v;
                }
                state = drift(state, dt);
                if moon {
                    let [u, v] = kick(state[0], state[1], m[i + 1], dt * 0.5);
                    state[2] += u;
                    state[3] += v;
                }
                raw = state;
            } else {
                for k in [i, i + 1] {
                    if k != i {
                        z = polar(z, h);
                    }
                    let (s, c) = (a + k as f32 * h + z[3]).sin_cos();
                    let x = r0 * (1. + z[0]) * c;
                    let y = r0 * (1. + z[0]) * s;
                    if moon {
                        let [u, v] = kick(x, y, m[k], dt * 0.5);
                        z[1] += (u * c + v * s) / vc;
                        z[2] += (v * c - u * s) / vc;
                    }
                    raw = [
                        x,
                        y,
                        vc * (z[1] * c - (1. + z[2]) * s),
                        vc * (z[1] * s + (1. + z[2]) * c),
                    ];
                }
            }
            if (i + 1) % (steps / 10) == 0 {
                let out = (i + 1) / (steps / 10);
                assert!(raw.iter().all(|x| x.is_finite()));
                run.pos[out][j] = Vec3::new(raw[0] as f64, raw[1] as f64, 0.);
                run.vel[out][j] = Vec3::new(raw[2] as f64, raw[3] as f64, 0.);
            }
        }
    }
    run
}
fn main() {
    let seed = std::env::args()
        .nth(1)
        .map(|s| s.parse().unwrap())
        .unwrap_or(20261217);
    let set = Setup::new(Config {
        n_tracers: 1024,
        seed,
        moon_periods: 10,
        steps_per_inner_orbit: vec![8, 16, 32, 64],
        reference_steps_per_inner_orbit: 2048,
    });
    let reference = set.reference();
    println!("seed {seed} RK4 refinement {:.4e}", reference.self_rel_diff);
    println!(
        "mode,spp,steps,p99_position,p99_velocity,moon_position_rms,moon_velocity_rms,no_moon_p99"
    );
    for (mode, name) in ["cpu64", "cartesian32", "polar32"].iter().enumerate() {
        for spp in [8, 16, 32, 64] {
            let on = probe(&set, spp, true, mode);
            let off = probe(&set, spp, false, mode);
            let a = set.accuracy(&reference, &on, &off);
            assert!(!a.non_finite);
            println!(
                "{name},{spp},{},{:.5e},{:.5e},{:.5e},{:.5e},{:.5e}",
                on.n_steps,
                a.p99_pos_rel,
                a.p99_vel_rel,
                a.moon_effect_pos_rel_rms,
                a.moon_effect_vel_rel_rms,
                a.control_p99_pos_rel
            );
        }
    }
}
