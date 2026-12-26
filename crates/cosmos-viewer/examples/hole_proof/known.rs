//! Against known numbers: circles, bending, the disc's heat, what others measured
//! in their pictures, and the trial's own way of the rays.

use super::hole::eye::{Eye, Spin};
use super::hole::{self, Came, FINE, double, light, single, walk_double, walk_single};
use super::{PIXEL, Set, Stand, all, chance};
use cosmos_reference::kerr::{Kerr, Origin};
use glam::DVec3;
use std::f64::consts::PI;
use std::fmt::Write as _;

const NOW: [f64; 2] = [0.0; 2];

fn wrap(x: f64) -> f64 {
    x - 2.0 * PI * (x / (2.0 * PI)).round()
}

/// The largest number in `low..high` for which `low_side` holds, if it holds for
/// all below.
fn border(mut low: f64, mut high: f64, low_side: impl Fn(f64) -> bool) -> f64 {
    for _ in 0..70 {
        let x = 0.5 * (low + high);
        if low_side(x) {
            low = x;
        } else {
            high = x;
        }
    }
    0.5 * (low + high)
}

/// Circles of light and of matter, both ways, and how far light bends in the plane
/// of the disc, against integrals.
pub fn circles(set: &Set) {
    let mut out = String::new();
    for a in set.spins() {
        let (spin, kerr) = (Spin { a }, Kerr { a });
        for way in [1.0, -1.0] {
            // Light that an eye meets level, going round the way of `way`: from below
            // the circle of light it came out of the hole, from above it from afar.
            let from_hole = |r: f64, short: bool| {
                let stand = Stand {
                    a,
                    r,
                    theta: PI / 2.0,
                    round: 0.0,
                    speed: [0.0; 3],
                };
                let (eye, d) = (stand.eye(), DVec3::new(-way, 0.0, 0.0));
                let c = match short {
                    true => walk_double(&eye, None, NOW, d, 0.1),
                    false => walk_single(&eye, None, NOW, d, FINE),
                };
                matches!(c, Came::Hole)
            };
            let find = |short| border(1.0001 * spin.horizon(), 4.4, |r| from_hole(r, short));
            let known = 2.0 * (1.0 + (2.0 / 3.0 * (-way * a).acos()).cos());
            let _ = writeln!(
                out,
                "{{\"what\":\"light circle\",\"a\":{a},\"way\":{way},\"known\":{known},\
                 \"reference\":{},\"f64\":{},\"f32\":{}}}",
                kerr.light_circle(way),
                find(true),
                find(false)
            );
            let _ = writeln!(
                out,
                "{{\"what\":\"last stable circle\",\"a\":{a},\"way\":{way},\"formula\":{},\
                 \"reference\":{}}}",
                spin.last_stable(way),
                kerr.last_stable(way)
            );
            // Light from far away that passes in the plane of the disc. The least b
            // that gets away is that of light on its circle.
            let least = (known.powf(1.5) + way * a).abs();
            let bs = set.pick(
                vec![1.02, 1.2, 2.0, 5.0, 30.0],
                vec![1.01, 1.07, 1.5, 3.0, 9.0, 60.0],
            );
            for more in bs {
                let l = way * least * more;
                let paper = on_paper(a, l);
                // What l would have to be off to be off as much.
                let slope = (on_paper(a, l * 1.000_001) - paper) / (l * 0.000_001);
                let _ = writeln!(
                    out,
                    "{{\"what\":\"bend\",\"a\":{a},\"l\":{l},\"over\":{more},\"paper\":{paper},\
                     \"f64\":{},\"f64_short\":{},\"f32\":{},\"slope\":{slope}}}",
                    bend_double(a, l, 1.0),
                    bend_double(a, l, 0.1),
                    bend_single(a, l, FINE)
                );
            }
        }
    }
    set.write("circles.jsonl", &out);
}

/// How far light in the plane of the disc goes around the axis in all, for l its
/// angular momentum over its energy: the integral over u = 1/r.
fn on_paper(a: f64, l: f64) -> f64 {
    // (du/ds)² = 1 + (a² - l²) u² + 2 (l - a)² u³ down to the smallest root.
    let (c2, c3) = (a * a - l * l, 2.0 * (l - a) * (l - a));
    let up = border(0.0, -2.0 * c2 / (3.0 * c3), |u| {
        1.0 + c2 * u * u + c3 * u * u * u > 0.0
    });
    // With u = up (1 - x²) the root goes away.
    let part = |x: f64| {
        let u = up * (1.0 - x * x);
        let rest = -(c2 * (u + up) + c3 * (u * u + u * up + up * up));
        let turn = l + a * u * (2.0 - a * l * u) / (1.0 - 2.0 * u + a * a * u * u);
        4.0 * up.sqrt() * turn / rest.sqrt()
    };
    // Close together at x = 0, where rays that nearly circle spend their time.
    let n = 200_000;
    (0..n)
        .map(|k| {
            let t = (k as f64 + 0.5) / n as f64;
            part(t * t * t) * 3.0 * t * t / n as f64
        })
        .sum()
}

macro_rules! bend {
    ($name:ident, $kind:ident) => {
        /// The same by the shader's equations.
        fn $name(a: f64, l: f64, fine: f64) -> f64 {
            use $kind::{R, V, kerr};
            let spin = Spin { a };
            let hole = kerr::Spin {
                a: a as R,
                rim: spin.horizon() as R,
                under: spin.under() as R,
            };
            // It is followed backwards, so it turns the other way.
            let m = V::new(0.0, -l as R, 0.0);
            let mut walk = kerr::Walk::new(&hole, 1.0, 0.0, 1.0, V::X, m);
            walk.fine = fine as R;
            loop {
                match walk.next(hole.a, 100_000) {
                    kerr::CROSSES => {}
                    kerr::FAR => break,
                    _ => return f64::NAN,
                }
            }
            let round = f64::from(walk.gone) * l;
            round - f64::from(walk.swing(&hole, &walk.at, walk.way, 0.0))
        }
    };
}
bend!(bend_double, double);
bend!(bend_single, single);

/// The heat of the disc against the integral that it comes from, and how much of
/// what falls in becomes light, with and without what the hole swallows.
pub fn heat(set: &Set) {
    let mut out = String::new();
    for a in set.spins() {
        let (spin, kerr) = (Spin { a }, Kerr { a });
        let radii = [1.02, 1.1, 1.3, 1.7, 2.5, 5.0, 12.0, 40.0].map(|x| x * spin.last_circle());
        for (r, f) in radii.iter().zip(kerr.disc_flux(&radii)) {
            let got = light::flux(spin, *r) / (4.0 * PI);
            let _ = writeln!(
                out,
                "{{\"what\":\"flux\",\"a\":{a},\"r\":{r},\"integral\":{f},\"formula\":{got}}}"
            );
        }
    }
    // Thorne 1974, table 1. One of his numbers looks like 1/pi.
    #[allow(clippy::approx_constant)]
    for (a, known, caught, limb) in [
        (0.0, 0.0572, 0.0570, false),
        (0.9978, 0.318, 0.302, false),
        (0.9982, 0.324, 0.308, true),
    ] {
        let spin = Spin { a };
        let inner = spin.last_circle();
        let n = set.pick(120, 400);
        // Rings that get wider outwards.
        let edge = |k: usize| inner * 1e5f64.powf((k as f64 / n as f64).powi(2));
        let rings = all(n, |k| {
            let (from, to) = (edge(k), edge(k + 1));
            let r = 0.5 * (from + to);
            let share = r * (to - from) * light::flux(spin, r);
            let (kept, whole) = escapes(spin, r, limb, set.pick(24, 60));
            (share * kept, share * whole)
        });
        let _ = writeln!(
            out,
            "{{\"what\":\"efficiency\",\"a\":{a},\"limb\":{limb},\"known\":{known},\
             \"known_caught\":{caught},\"binding\":{},\"sum\":{},\"sum_caught\":{}}}",
            light::Matter::yields(spin),
            rings.iter().map(|r| r.1).sum::<f64>(),
            rings.iter().map(|r| r.0).sum::<f64>(),
        );
    }
    set.write("heat.jsonl", &out);
}

/// Energy far away of the light that gas on a circle at r sends out, over what it
/// has there: of what gets away, and of all of it.
fn escapes(spin: Spin, r: f64, limb: bool, n: usize) -> (f64, f64) {
    use double::kerr;
    let speed = DVec3::Y * spin.circling(r).min(0.999_999);
    let rows = Eye::new(spin, r, DVec3::X, DVec3::Y, DVec3::Z, speed).rows();
    let hole = kerr::Spin {
        a: spin.a,
        rim: spin.horizon(),
        under: spin.under(),
    };
    let (mut kept, mut whole, mut weight) = (0.0, 0.0, 0.0);
    for i in 0..n {
        // The cosine to the disc's axis, and around it.
        let c = (i as f64 + 0.5) / n as f64;
        let s = (1.0 - c * c).sqrt();
        let part = c * if limb { 1.0 + 2.0 * c } else { 1.0 };
        for j in 0..2 * n {
            let p = PI * (j as f64 + 0.5) / n as f64;
            // Light that leaves this way comes from the other side for `rows`.
            let d = [-s * p.cos(), -c, -s * p.sin(), 1.0];
            let row = |f: &[f64; 4]| (0..4).map(|k| f[k] * d[k]).sum::<f64>();
            let e = row(&rows.energy);
            let m = DVec3::from_array([0, 1, 2].map(|k| row(&rows.across[k])));
            // Forwards in time is backwards in a mirror.
            let mirror = |v: DVec3| DVec3::new(v.x, -v.y, v.z);
            let w = -row(&rows.inward);
            let mut walk = kerr::Walk::new(&hole, e, rows.u, w, mirror(rows.n), mirror(-m));
            walk.fine = 0.7;
            let away = loop {
                match walk.next(hole.a, 4000) {
                    kerr::CROSSES => {}
                    kerr::FAR => break e > 0.0,
                    _ => break false,
                }
            };
            whole += part * e;
            kept += if away { part * e } else { 0.0 };
            weight += part;
        }
    }
    (kept / weight, whole / weight)
}

/// Rings of the disc for the table of Dauser and others 2010: the least and the
/// most shift, and the shape of a line.
pub fn rings(set: &Set) {
    let far = 1e5;
    // Spins and cosines of the table.
    let cases = set.pick(
        vec![(0.3, 0.791_291_3), (0.914_938_6, 0.509_393_3)],
        vec![
            (0.0, 0.882_954_36),
            (0.45, 0.606_354_24),
            (0.804_072_14, 0.408_258_1),
            (0.967_086_9, 0.761_156_14),
            (0.998_2, 0.761_156_14),
            (0.998_2, 0.263_687_04),
        ],
    );
    let mut out = String::new();
    let mut csv = String::from("a,mu,low,high,light\n");
    for (a, mu) in cases {
        let stand = Stand {
            a,
            r: far,
            theta: f64::acos(mu),
            round: 0.0,
            speed: [0.0; 3],
        };
        let eye = stand.eye();
        let inner = eye.spin.last_circle();
        let onto = |b: f64, x: f64, from: f64| {
            let d = DVec3::new(b * x.cos() / far, b * x.sin() / far, 1.0);
            walk_double(&eye, Some((from, 1e4)), NOW, d, 0.3)
        };
        let see = |b: f64, x: f64| onto(b, x, inner);
        for over in [1.05, 1.5, 3.0, 10.0] {
            let r = inner * over;
            // Around the picture: how far from the middle is this radius seen first,
            // from outside? For that the plane begins just above the horizon, or light
            // through the gap would be taken for light from outside.
            let near = 1.001 * eye.spin.horizon();
            let n = 720;
            let shifts = all(n, |k| {
                let x = 2.0 * PI * k as f64 / n as f64;
                let b = border(0.0, 3.0 * r + 12.0, |b| match onto(b, x, near) {
                    Came::Disc { order: 0, r: s, .. } => s < r,
                    Came::Disc { .. } | Came::Hole => true,
                    Came::Sky(..) => b < r,
                });
                match onto(b * (1.0 + 1e-14), x, near) {
                    Came::Disc {
                        order: 0, shift, ..
                    } => shift,
                    _ => f64::NAN,
                }
            });
            // The top of a parabola through the extreme one and its neighbours.
            let peak = |sign: f64| {
                let k = (0..n)
                    .filter(|k| shifts[*k].is_finite())
                    .max_by(|i, j| (sign * shifts[*i]).total_cmp(&(sign * shifts[*j])))
                    .expect("some");
                let (a, b, c) = (shifts[(k + n - 1) % n], shifts[k], shifts[(k + 1) % n]);
                b - (c - a) * (c - a) / (8.0 * (a - 2.0 * b + c))
            };
            let _ = writeln!(
                out,
                "{{\"a\":{a},\"mu\":{mu},\"r\":{r},\"least\":{},\"most\":{}}}",
                peak(-1.0),
                peak(1.0)
            );
        }
        // A line from the disc out to 50, with r^-3 and the darkening of Laor 1991,
        // 1 + 2.06 cos: light far away in each piece of its frequency.
        let bins = 120;
        let (low, high) = (0.05, 1.65);
        let (around, steps) = set.pick((600, 1500), (1500, 4000));
        let parts = all(around, |k| {
            let x = 2.0 * PI * (k as f64 + 0.5) / around as f64;
            let mut own = vec![0.0; bins];
            for i in 0..steps {
                // From 0 to 70, closer together inside.
                let t = (i as f64 + 0.5) / steps as f64;
                let (b, db) = (70.0 * t * t, 140.0 * t / steps as f64);
                if let Came::Disc {
                    r, shift, slant, ..
                } = see(b, x)
                    && r < 50.0
                {
                    let light = shift.powi(3) * r.powi(-3) * (1.0 + 2.06 * slant) * b * db;
                    let at = ((shift - low) / (high - low) * bins as f64) as usize;
                    if at < bins {
                        own[at] += light * 2.0 * PI / around as f64;
                    }
                }
            }
            own
        });
        for k in 0..bins {
            let at = |k: usize| low + (high - low) * k as f64 / bins as f64;
            let sum: f64 = parts.iter().map(|p| p[k]).sum();
            let _ = writeln!(csv, "{a},{mu},{},{},{sum:.6e}", at(k), at(k + 1));
        }
    }
    set.write("rings.jsonl", &out);
    set.write("lines.csv", &csv);
}

/// Where a direction of the eye's own sky comes from: degrees right and up.
fn see(eye: &Eye, x: f64, y: f64) -> Option<DVec3> {
    let (sx, cx) = x.to_radians().sin_cos();
    let (sy, cy) = y.to_radians().sin_cos();
    look(eye, DVec3::new(sx * cy, sy, cx * cy))
}

fn look(eye: &Eye, d: DVec3) -> Option<DVec3> {
    match walk_double(eye, None, NOW, d, 0.25) {
        Came::Sky(d, _) => Some(d),
        _ => None,
    }
}

/// What James, von Tunzelmann, Franklin and Thorne 2015 found with their program
/// for the film.
pub fn film(set: &Set) {
    let mut out = String::new();
    let a = 0.999;
    let spin = Spin { a };
    let circling = |r: f64, speed: f64| Stand {
        a,
        r,
        theta: PI / 2.0,
        round: 0.0,
        speed: [speed, 0.0, 0.0],
    };
    for r in [6.03, 2.60] {
        let eye = circling(r, spin.circling(r)).eye();
        let middle = shadow_middle(&eye);
        let lines = set.pick(3000, 5000);
        let found = all(lines, |k| {
            critical(&eye, middle, 2.0 * PI * (k as f64 + 0.5) / lines as f64)
        });
        for order in 0..3 {
            // The caustic: where those directions are on the sky.
            let (mut lat, mut long): (Vec<f64>, Vec<f64>) = (vec![], vec![]);
            for d in found.iter().filter_map(|f| f.get(order)) {
                lat.push(d.z.clamp(-1.0, 1.0).acos().to_degrees());
                let l = d.y.atan2(d.x).to_degrees();
                let last = long.last().copied().unwrap_or(l);
                long.push(l + 360.0 * ((last - l) / 360.0).round());
            }
            let span = |v: &[f64]| {
                let most = v.iter().copied().fold(f64::MIN, f64::max);
                most - v.iter().copied().fold(f64::MAX, f64::min)
            };
            let _ = writeln!(
                out,
                "{{\"what\":\"caustic\",\"r\":{r},\"order\":{},\"found\":{},\"of\":{lines},\
                 \"latitudes\":{:.4},\"longitudes\":{:.4}}}",
                order + 1,
                lat.len(),
                span(&lat).max(-1.0),
                span(&long).max(-1.0),
            );
        }
        let _ = writeln!(out, "{}", images(&eye, r, middle));
    }
    // Speeds at 2.60 as somebody on the circle measures them.
    let own = spin.circling(2.60);
    let still = Kerr { a }.standing_speed(2.60);
    let seen_from = |v: f64| (v - own) / (1.0 - v * own);
    let _ = writeln!(
        out,
        "{{\"what\":\"speeds\",\"hovering\":{},\"standing\":{}}}",
        seen_from(0.0),
        seen_from(still)
    );
    // How much of the sky is black.
    let n = 40_000;
    for (name, speed) in [("circle", own), ("hovering", 0.0), ("standing", still)] {
        let eye = circling(2.60, speed).eye();
        let black = all(n, |k| {
            let z = 1.0 - 2.0 * (k as f64 + 0.5) / n as f64;
            let p = 2.399_963_229_728_653 * k as f64;
            let s = (1.0 - z * z).sqrt();
            let d = DVec3::new(s * p.cos(), s * p.sin(), z);
            matches!(walk_double(&eye, None, NOW, d, 1.0), Came::Hole)
        });
        let share = black.iter().filter(|b| **b).count() as f64 / n as f64;
        let _ = writeln!(
            out,
            "{{\"what\":\"black sky\",\"eye\":\"{name}\",\"share\":{share}}}"
        );
    }
    // The film's disc at spin 0.6: from 9.26 to 18.70, seen from 74.1 at 1.511.
    let eye = Stand {
        a: 0.6,
        r: 74.1,
        theta: 1.511,
        round: 0.0,
        speed: [0.0; 3],
    }
    .eye();
    let n = 700;
    let shifts: Vec<f64> = all(n * n, |k| {
        let x = 0.6 * (2.0 * (k % n) as f64 / n as f64 - 1.0);
        let y = 0.3 * (2.0 * (k / n) as f64 / n as f64 - 1.0);
        let d = DVec3::new(x, y, 1.0);
        match walk_double(&eye, Some((9.26, 18.70)), NOW, d, 1.0) {
            Came::Disc { shift, .. } => Some(shift),
            _ => None,
        }
    })
    .into_iter()
    .flatten()
    .collect();
    let _ = writeln!(
        out,
        "{{\"what\":\"film disc\",\"least\":{},\"most\":{}}}",
        shifts.iter().copied().fold(f64::MAX, f64::min),
        shifts.iter().copied().fold(0.0, f64::max)
    );
    set.write("film.jsonl", &out);
}

/// Middle of the shadow in the plane of the disc, in degrees on the eye's sky.
fn shadow_middle(eye: &Eye) -> f64 {
    let black: Vec<f64> = (-1800..1800)
        .map(|k| 0.1 * k as f64 + 0.05)
        .filter(|x| see(eye, *x, 0.0).is_none())
        .collect();
    0.5 * (black.first().expect("black") + black.last().expect("black"))
}

/// Along a line from the middle of the shadow: the directions of the sky where the
/// picture of it turns over, the outermost first.
fn critical(eye: &Eye, middle: f64, turn: f64) -> Vec<DVec3> {
    let (sm, cm) = middle.to_radians().sin_cos();
    let (to, right) = (DVec3::new(sm, 0.0, cm), DVec3::new(cm, 0.0, -sm));
    // A direction by its angle from the middle of the shadow, and around it.
    let sky = |b: f64, turn: f64| {
        let ((sb, cb), (st, ct)) = (b.to_radians().sin_cos(), turn.sin_cos());
        look(eye, to * cb + (right * ct + DVec3::Y * st) * sb)
    };
    // The edge of the shadow on this line.
    let edge = border(0.0, 170.0, |b| sky(b, turn).is_none());
    // Whether the picture of the sky is the wrong way round there.
    let side = |b: f64| {
        let h = 1e-3 * (b - edge).min(1.0);
        let k = h.to_radians() / b.to_radians().sin();
        let (i, o) = (sky(b - h, turn)?, sky(b + h, turn)?);
        let (l, r) = (sky(b, turn - k)?, sky(b, turn + k)?);
        Some((o - i).cross(r - l).dot(sky(b, turn)?) > 0.0)
    };
    let mut found = vec![];
    let mut last: Option<(f64, bool)> = None;
    for k in 0..1600 {
        // Closer and closer to the edge.
        let b = edge + (175.0 - edge) * (-18.0 * k as f64 / 1600.0).exp();
        let Some(now) = side(b) else { continue };
        if let Some((far, before)) = last.filter(|l| l.1 != now) {
            let b = border(b, far, |b| side(b) != Some(before));
            found.extend(sky(b, turn));
        }
        last = Some((b, now));
        if found.len() == 3 {
            break;
        }
    }
    found
}

/// How often a star in the plane of the disc is seen to the left of the shadow
/// between one critical curve and the next, as turns of the sky between them.
fn images(eye: &Eye, r: f64, middle: f64) -> String {
    let edge = border(0.0, 80.0, |b| see(eye, middle - b, 0.0).is_none());
    let long = |b: f64| see(eye, middle - b, 0.0).map(|d| d.y.atan2(d.x));
    // Up and down turn over where a ray just above the plane ends below it.
    let over = |b: f64| see(eye, middle - b, 1e-5).map(|d| d.z > 0.0);
    let n = 60_000;
    let (mut last, mut total): (Option<(f64, bool)>, f64) = (None, 0.0);
    let mut marks = vec![];
    let steps = all(n, |k| {
        let b = edge + 85.0 * (-20.0 * k as f64 / n as f64).exp();
        Some((long(b)?, over(b)?))
    });
    for (l, o) in steps.into_iter().flatten() {
        if let Some((before, side)) = last {
            total += wrap(l - before);
            if side != o {
                marks.push(total);
            }
        }
        last = Some((l, o));
    }
    let turns: Vec<String> = marks
        .windows(2)
        .map(|m| format!("{:.4}", (m[1] - m[0]).abs() / (2.0 * PI)))
        .collect();
    format!(
        "{{\"what\":\"images\",\"r\":{r},\"critical\":{},\"turns_between\":[{}]}}",
        marks.len(),
        turns.join(",")
    )
}

/// Without spin: the new way of the rays against the trial's (`ray.rs`).
pub fn still(set: &Set) {
    use hole::ray;
    let mut csv = String::from("r0,psi,edge,sky_pixels,r_new,r_old\n");
    for r0 in set.pick(vec![6.0, 36.0], vec![3.3, 9.0, 36.0, 250.0]) {
        let stand = Stand {
            a: 0.0,
            r: r0,
            theta: 1.1,
            round: 0.3,
            speed: [0.0; 3],
        };
        let eye = stand.eye();
        let (e1, east, up) = stand.axes();
        let edge = hole::shadow(r0);
        let lines = all(set.pick(300, 900), |k| {
            let c = |j: u64| chance(set.pick(41, 6064), 10 * k as u64 + j);
            let psi = (edge * (1.0 + 3.0 * c(0))).min(PI - 0.01);
            let turn = 2.0 * PI * c(1);
            let (sin, cos) = psi.sin_cos();
            let d = DVec3::new(sin * turn.cos(), sin * turn.sin(), cos);
            let new = walk_double(&eye, None, NOW, d, 0.25);
            let onto = walk_double(&eye, Some((2.01, 1e6)), NOW, d, 0.25);
            // The trial's: in the plane of the ray.
            let b = ray::one_over_b(r0, sin);
            let e2 = east * turn.cos() + up * turn.sin();
            let place = |phi: f64| e1 * phi.cos() + e2 * phi.sin();
            let (mut s, mut phi) = (ray::start(r0, cos, sin), 0.0);
            let mut crossed = None;
            let end = loop {
                let h = 0.1 * ray::stride(s.w);
                let n = s.step(h, b);
                let (z0, z1) = (place(phi).z, place(phi + h).z);
                if crossed.is_none() && (z0 > 0.0) != (z1 > 0.0) && n.u > 0.0 {
                    crossed = Some(1.0 / s.step(h * z0 / (z0 - z1), b).u);
                }
                if n.u >= 0.5 {
                    break None;
                }
                if n.u <= 0.0 {
                    let part = s.to_far().min(h);
                    let n = s.step(part, b);
                    break Some(place(phi + part + n.u / -n.w));
                }
                phi += h;
                s = n;
            };
            let sky = match (new, end) {
                (Came::Sky(a, _), Some(b)) => a.cross(b).length() / PIXEL,
                (Came::Hole, None) => 0.0,
                _ => f64::NAN,
            };
            let r = match onto {
                Came::Disc { order: 0, r, .. } => r,
                _ => f64::NAN,
            };
            let edge = (psi - edge) / PIXEL;
            format!(
                "{r0},{psi},{edge},{sky:.4e},{r},{}\n",
                crossed.unwrap_or(f64::NAN)
            )
        });
        csv += &lines.concat();
    }
    set.write("still.csv", &csv);
}

/// Rays for GYOTO: the same eyes and pixels, and what the reference and the shader
/// say of them.
pub fn gyoto(set: &Set) {
    let views = set.pick(
        vec![(0.5, 60.0, 60.0)],
        vec![
            (0.0, 100.0, 50.0),
            (0.75, 100.0, 75.0),
            (0.998, 100.0, 85.0),
        ],
    );
    let mut csv = String::from("view,a,r0,tilt,i,j,half,n,r,azimuth,shift,order,r_f32,shift_f32\n");
    for (view, (a, r0, tilt)) in views.iter().enumerate() {
        let stand = Stand {
            a: *a,
            r: *r0,
            theta: f64::to_radians(*tilt),
            round: 0.0,
            speed: [0.0; 3],
        };
        let eye = stand.eye();
        let n = 64;
        let half = 25.0 / r0;
        let disc = Some((eye.spin.last_circle(), 30.0));
        let lines = all(n * n, |k| {
            let (i, j) = (k % n, k / n);
            let at = |i: usize| half * (2.0 * (i as f64 + 0.5) / n as f64 - 1.0);
            // The angles themselves, not their tangents, are even: as GYOTO does it.
            let d = pixel_of_gyoto(at(i), at(j));
            let start = stand.reference(d);
            let (o, _) = Kerr { a: *a }.trace(start, disc, 1e-12);
            let (r2, g2) = match walk_single(&eye, disc, NOW, d, FINE) {
                Came::Disc { r, shift, .. } => (r, shift),
                _ => (f64::NAN, f64::NAN),
            };
            let (r, azimuth, g, order) = match o {
                Origin::Disc {
                    r,
                    azimuth,
                    energy,
                    order,
                    ..
                } => (r, azimuth, 1.0 / energy, i64::from(order)),
                _ => (f64::NAN, f64::NAN, f64::NAN, -1),
            };
            format!(
                "{view},{a},{r0},{tilt},{i},{j},{half},{n},{r},{azimuth},{g},{order},{r2},{g2}\n"
            )
        });
        csv += &lines.concat();
    }
    set.write("gyoto-rays.csv", &csv);
}

/// GYOTO's screen counts angles on the sky: `x` along the equator of a sphere whose
/// middle is ahead, `y` from it.
fn pixel_of_gyoto(x: f64, y: f64) -> DVec3 {
    DVec3::new(x.sin() * y.cos(), y.sin(), x.cos() * y.cos())
}
