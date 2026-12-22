//! Can a tracer's motion be stored in 8 bytes instead of 16?
//!
//!     cargo run --release -p cosmos-reference --example small_state
//!
//! Every tracer steps in f64 with the sandbox's method. The only thing that
//! changes is how its state is rounded after each step, so the errors below are
//! the least that such a format can have. A kernel in f32 would add its own.
//! Rounding has to happen after every step, not every frame: otherwise a run
//! would depend on the frame rate, and would not replay to the same bits.

use cosmos_core::replay::Header;
use cosmos_reference::wh::WhTracers;
use std::f64::consts::{PI, TAU};

/// (δr, u, w, φ), as the kernels keep it: relative to the tracer's first
/// circular orbit, whose angle at step k is θ₀ + k h.
type State = [f64; 4];

#[derive(Clone, Copy)]
struct Tracer {
    r0: f64,
    vc: f64,
    h: f64,
    th0: f64,
}

#[derive(Clone, Copy)]
struct Moon {
    gm: f64,
    a: f64,
    angle: f64,
    rate: f64,
}

/// How the four numbers are stored after a step.
#[derive(Clone, Copy)]
enum Store {
    Exact,
    F32,
    /// Bits and range (±) of δr, u, w and φ. The rest of 64 bits picks one of
    /// 2^`scales` ranges, each 8 times smaller than the one before.
    Motion {
        bits: [u32; 4],
        range: [f64; 4],
        scales: u32,
    },
    /// The same for the orbit's elements, which only the moon changes: 1/a − 1,
    /// the two parts of the eccentricity, and the mean longitude.
    Orbit {
        bits: [u32; 4],
        range: [f64; 4],
        scales: u32,
    },
}

fn wrap(x: f64) -> f64 {
    x - TAU * (x / TAU).round()
}

/// Round four numbers; also whether any was outside the largest range, and
/// whether the largest range was needed.
fn round(x: State, bits: [u32; 4], range: [f64; 4], scales: u32) -> (State, bool, bool) {
    let levels = 1i32 << scales;
    for s in (0..levels).rev() {
        let f = 8f64.powi(-s);
        if s == 0 || (0..4).all(|j| x[j].abs() < range[j] * f * 0.999) {
            let mut y = x;
            let mut out = false;
            for j in 0..4 {
                let top = ((1u64 << (bits[j] - 1)) - 1) as f64;
                let unit = range[j] * f / top;
                let n = (x[j] / unit).round();
                out |= n.abs() > top;
                y[j] = n.clamp(-top, top) * unit;
            }
            return (y, out, s == 0);
        }
    }
    unreachable!()
}

/// 1/a − 1, eccentricity in the fixed frame, mean longitude minus the first
/// orbit's (lengths in r₀, speeds in v_c).
fn elements(s: State, th: f64) -> State {
    let [dr, u, w, ph] = s;
    let r1 = 1.0 + dr;
    let di = -2.0 * dr / r1 - (2.0 * w + w * w + u * u);
    let l = r1 * (1.0 + w);
    let (er, et) = (l * (1.0 + w) - 1.0, -l * u);
    let (sn, cs) = th.sin_cos();
    let ec = 1.0 - r1 * (1.0 + di);
    let es = r1 * u * (1.0 + di).sqrt();
    let kk = 1.0 + (1.0 - ec * ec - es * es).max(0.0).sqrt();
    let mean = ph - 2.0 * (es / (kk - ec)).atan() - es;
    [di, er * cs - et * sn, er * sn + et * cs, wrap(mean)]
}

fn motion(e: State, first: f64) -> State {
    let [di, ex, ey, mean] = e;
    let long = first + mean;
    let mut f = long;
    for _ in 0..30 {
        let (sn, cs) = f.sin_cos();
        let d = (f - ex * sn + ey * cs - long) / (1.0 - ex * cs - ey * sn);
        f -= d;
        if d.abs() < 1e-15 {
            break;
        }
    }
    let (sn, cs) = f.sin_cos();
    let a = 1.0 / (1.0 + di);
    let b = 1.0 / (1.0 + (1.0 - ex * ex - ey * ey).max(0.0).sqrt());
    let x = a * ((1.0 - b * ey * ey) * cs + b * ex * ey * sn - ex);
    let y = a * ((1.0 - b * ex * ex) * sn + b * ex * ey * cs - ey);
    let v = a.sqrt().recip() / (1.0 - ex * cs - ey * sn);
    let vx = v * (-(1.0 - b * ey * ey) * sn + b * ex * ey * cs);
    let vy = v * ((1.0 - b * ex * ex) * cs - b * ex * ey * sn);
    let r = x.hypot(y);
    let u = (x * vx + y * vy) / r;
    let w = (x * vy - y * vx) / r - 1.0;
    [r - 1.0, u, w, wrap(y.atan2(x) - first)]
}

/// The kernel's drift, in f64.
fn drift(s: State, h: f64) -> Option<State> {
    let [dr, u, w, ph] = s;
    let r1 = 1.0 + dr;
    let dv = 2.0 * w + w * w + u * u;
    let di = -2.0 * dr / r1 - dv;
    let ia = 1.0 + di;
    if ia.is_nan() || ia <= 0.0 {
        return None;
    }
    let root = ia.sqrt();
    let (ec, es) = (dr + r1 * dv, r1 * u * root);
    let dm = h * (di * root + di / (root + 1.0));
    let mut dz = dm;
    for _ in 0..40 {
        let (sn, cs) = (h + dz).sin_cos();
        let d = (dz - dm - ec * sn + es * (1.0 - cs)) / (1.0 - ec * cs + es * sn);
        dz -= d;
        if d.abs() < 1e-15 {
            break;
        }
    }
    let (sn, cs) = (h + dz).sin_cos();
    let (ec2, es2) = (ec * cs - es * sn, ec * sn + es * cs);
    let rp = (-ec2 - di) / ia;
    let up = es2 / ((1.0 + rp) * root);
    let wp = (dr + r1 * w - rp) / (1.0 + rp);
    let kk = 1.0 + (1.0 - ec * ec - es * es).max(0.0).sqrt();
    let corr = 2.0 * ((es2 / (kk - ec2)).atan() - (es / (kk - ec)).atan());
    Some([rp, up, wp, ph + dz + corr])
}

fn kick(s: &mut State, t: &Tracer, m: &Moon, time: f64, first: f64, dt: f64) -> f64 {
    let (sn, cs) = (first + s[3]).sin_cos();
    let (my, mx) = (m.angle + m.rate * time).sin_cos();
    let r = t.r0 * (1.0 + s[0]);
    let (dx, dy) = (m.a * mx - r * cs, m.a * my - r * sn);
    let d2 = dx * dx + dy * dy;
    let g = m.gm / (d2 * d2.sqrt());
    let k = m.gm / (m.a * m.a);
    let (ax, ay) = (dx * g - mx * k, dy * g - my * k);
    s[1] += (ax * cs + ay * sn) * dt / t.vc;
    s[2] += (ay * cs - ax * sn) * dt / t.vc;
    d2.sqrt()
}

struct End {
    at: [f64; 2],
    closest: f64,
    outside: u32,
    largest: u32,
}

/// `steps` steps of size `dt`, each cut into `cut`.
fn run(
    t: &Tracer,
    start: State,
    m: &Moon,
    dt: f64,
    steps: u32,
    cut: u32,
    how: Store,
) -> Option<End> {
    let (h, dt) = (t.h / cut as f64, dt / cut as f64);
    let mut s = start;
    let (mut closest, mut outside, mut largest) = (f64::MAX, 0, 0);
    for k in 0..steps * cut {
        // The state is stored before the closing kick is joined to the next
        // opening one, as the kernel does between frames: at whole steps.
        kick(&mut s, t, m, k as f64 * dt, t.th0 + k as f64 * h, 0.5 * dt);
        s = drift(s, h)?;
        let first = t.th0 + (k + 1) as f64 * h;
        let d = kick(&mut s, t, m, (k + 1) as f64 * dt, first, 0.5 * dt);
        closest = closest.min(d);
        let (out, big) = match how {
            Store::Exact => (false, false),
            Store::F32 => {
                s = s.map(|x| x as f32 as f64);
                (false, false)
            }
            Store::Motion {
                bits,
                range,
                scales,
            } => {
                s[3] = wrap(s[3]);
                let (y, out, big) = round(s, bits, range, scales);
                s = y;
                (out, big)
            }
            Store::Orbit {
                bits,
                range,
                scales,
            } => {
                let (y, out, big) = round(elements(s, first + s[3]), bits, range, scales);
                s = motion(y, first);
                (out, big)
            }
        };
        outside += out as u32;
        largest += big as u32;
    }
    let th = t.th0 + (steps * cut) as f64 * h + s[3];
    let r = t.r0 * (1.0 + s[0]);
    (r.is_finite()).then_some(End {
        at: [r * th.cos(), r * th.sin()],
        closest,
        outside,
        largest,
    })
}

fn all(
    ts: &[(Tracer, State)],
    m: &Moon,
    dt: f64,
    steps: u32,
    cut: u32,
    how: Store,
) -> Vec<Option<End>> {
    let part = ts.len().div_ceil(8);
    std::thread::scope(|sc| {
        let jobs: Vec<_> = ts
            .chunks(part)
            .map(|c| {
                sc.spawn(move || {
                    c.iter()
                        .map(|(t, s)| run(t, *s, m, dt, steps, cut, how))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    })
}

fn main() {
    let n = 10_000;
    let (head, sc) = Header::ring_scenario(12, n).unwrap();
    let wh = WhTracers::new(&sc.state, &sc.force, head.dt).unwrap();
    let gm = wh.gm_central;
    let dt = head.dt;
    let ts: Vec<(Tracer, State)> = (0..n as usize)
        .map(|i| {
            let (r, v) = (wh.r[i], wh.v[i]);
            let r0 = r.norm();
            let vc = (gm / r0).sqrt();
            let t = Tracer {
                r0,
                vc,
                h: dt * vc / r0,
                th0: r.y.atan2(r.x),
            };
            (
                t,
                [
                    0.0,
                    r.dot(v) / (r0 * vc),
                    (r.x * v.y - r.y * v.x) / (r0 * vc) - 1.0,
                    0.0,
                ],
            )
        })
        .collect();
    // The two ways of writing a state must agree, or the comparison is void.
    for (t, _) in &ts[..100] {
        let s = [0.03, -0.02, 0.01, 0.4];
        let back = motion(elements(s, t.th0 + s[3]), t.th0);
        assert!((0..4).all(|j| (s[j] - back[j]).abs() < 1e-12), "{back:?}");
    }
    let start = wh.perturber_relative().unwrap();
    let moon = |gm_moon: f64, a: f64| Moon {
        gm: gm_moon,
        a,
        angle: start.y.atan2(start.x),
        rate: ((gm + gm_moon) / a.powi(3)).sqrt(),
    };
    let wide = [0.5, 0.5, 0.5, PI];
    // u only bends an orbit; δr and w change its period, which adds up.
    let ways: Vec<(&str, Store)> = vec![
        ("f32, 16 bytes", Store::F32),
        (
            "motion, 12 bytes, 24 bits each",
            Store::Motion {
                bits: [24; 4],
                range: wide,
                scales: 0,
            },
        ),
        (
            "motion, 8 bytes, 16 bits each",
            Store::Motion {
                bits: [16; 4],
                range: wide,
                scales: 0,
            },
        ),
        (
            "motion, 8 bytes, 4 ranges",
            Store::Motion {
                bits: [17, 13, 17, 15],
                range: wide,
                scales: 2,
            },
        ),
        (
            "orbit, 12 bytes, 24 bits each",
            Store::Orbit {
                bits: [24; 4],
                range: wide,
                scales: 0,
            },
        ),
        (
            "orbit, 8 bytes, 16 bits each",
            Store::Orbit {
                bits: [16; 4],
                range: wide,
                scales: 0,
            },
        ),
        (
            "orbit, 8 bytes, 4 ranges",
            Store::Orbit {
                bits: [19, 14, 14, 15],
                range: wide,
                scales: 2,
            },
        ),
        (
            "orbit, 8 bytes, 8 ranges",
            Store::Orbit {
                bits: [19, 13, 13, 16],
                range: wide,
                scales: 3,
            },
        ),
    ];
    let period = TAU / moon(head.moon_mass, start.norm()).rate;
    let mass = head.moon_mass;
    for (name, m, periods) in [
        (
            "moon left alone, 10 periods",
            moon(mass, start.norm()),
            10.0,
        ),
        (
            "moon left alone, 100 periods",
            moon(mass, start.norm()),
            100.0,
        ),
        (
            "moon parked in the ring at 0.75, 10 periods",
            moon(mass, 0.75),
            10.0,
        ),
        (
            "10 times the mass, parked at 0.75, 10 periods",
            moon(mass * 10.0, 0.75),
            10.0,
        ),
    ] {
        let steps = (periods * period / dt).round() as u32;
        let exact = all(&ts, &m, dt, steps, 1, Store::Exact);
        let hill = m.a * (m.gm / gm / 3.0).cbrt();
        println!("\n{name}: {steps} steps");
        let report = |name: &str, other: &[Option<End>]| {
            let mut far = vec![];
            let (mut lost, mut outside, mut large, mut close) = (0, 0, 0, 0);
            for (e, o) in exact.iter().zip(other) {
                let (Some(e), Some(o)) = (e, o) else {
                    lost += 1;
                    continue;
                };
                outside += (o.outside > 0) as u32;
                large += (o.largest > 0) as u32;
                if e.closest < 3.0 * hill {
                    close += 1;
                    continue;
                }
                let d = (e.at[0] - o.at[0]).hypot(e.at[1] - o.at[1]);
                far.push(d / e.at[0].hypot(e.at[1]));
            }
            far.sort_by(f64::total_cmp);
            let q = |p: f64| far[((far.len() - 1) as f64 * p) as usize];
            println!(
                "{name:<32} p50 {:.1e}  p99 {:.1e}  max {:.1e}  close {close}  lost {lost}  outside {outside}  largest range {large}",
                q(0.5),
                q(0.99),
                q(1.0)
            );
        };
        if periods < 50.0 {
            report(
                "the method, against 16x the steps",
                &all(&ts, &m, dt, steps, 16, Store::Exact),
            );
        }
        for (name, how) in &ways {
            report(name, &all(&ts, &m, dt, steps, 1, *how));
        }
    }
}
