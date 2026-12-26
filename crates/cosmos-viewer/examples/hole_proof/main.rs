//! Measurements for EXP-060 (docs/validation/black-hole-spin-protocol.md): the
//! black hole's shader, on the card and with its own equations on the processor,
//! against the reference in `cosmos_reference::kerr` and against known numbers.
//!
//! ```text
//! cargo run --release -p cosmos-viewer --example hole_proof -- FOLDER SET [part ...]
//! ```
//!
//! SET is `pilot` (what the program was made with) or `final` (kept for the
//! study). Each part writes lines of JSON or CSV into FOLDER. The verdicts are
//! made from them by `scripts/exp060_judge.py`.

mod card;
#[allow(dead_code)]
#[path = "../../src/hole.rs"]
mod hole;
mod known;
#[allow(dead_code)]
#[path = "../../src/stars.rs"]
mod stars;

use cosmos_reference::kerr::{Kerr, Origin, State};
use glam::DVec3;
use hole::eye::{Eye, Spin};
use hole::{Came, FINE, Seen, stride_from, walk_double, walk_single};
use std::f64::consts::PI;
use std::fmt::Write as _;
use std::path::PathBuf;

/// Pixels of a picture 1440 lines high with the window's usual field of view.
pub const PIXEL: f64 = 2.0 * 0.344_327_6 / 1440.0;

pub struct Set {
    last: bool,
    to: PathBuf,
}

impl Set {
    pub fn pick<T>(&self, pilot: T, last: T) -> T {
        if self.last { last } else { pilot }
    }

    pub fn spins(&self) -> Vec<f64> {
        self.pick(
            vec![0.0, 0.3, 0.6, 0.9, 0.998],
            vec![0.0, 0.2, 0.5, 0.8, 0.95, 0.998],
        )
    }

    /// From the axis, in degrees.
    pub fn tilts(&self) -> Vec<f64> {
        self.pick(vec![5.0, 30.0, 60.0, 83.0], vec![12.0, 47.0, 73.0, 88.0])
    }

    pub fn write(&self, name: &str, text: &str) {
        std::fs::write(self.to.join(name), text).expect("written");
        eprintln!("{name}: {} lines", text.lines().count());
    }
}

/// A number that looks random, from 0 to 1.
pub fn chance(seed: u64, k: u64) -> f64 {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ k.wrapping_mul(0xD1B5_4A32_D192_ED03);
    for _ in 0..2 {
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
    }
    (x >> 11) as f64 / (1u64 << 53) as f64
}

/// `f` of 0 to n - 1, on several threads.
pub fn all<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut out: Vec<(usize, T)> = std::thread::scope(|s| {
        let one = || {
            let mut own = vec![];
            loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if k >= n {
                    return own;
                }
                own.push((k, f(k)));
            }
        };
        let hands: Vec<_> = (0..8).map(|_| s.spawn(one)).collect();
        hands
            .into_iter()
            .flat_map(|h| h.join().expect("a thread"))
            .collect()
    });
    out.sort_by_key(|x| x.0);
    out.into_iter().map(|x| x.1).collect()
}

/// An eye that looks at the hole from (r, theta) with its azimuth, with a speed in
/// the directions east (around the axis), up and out.
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    pub a: f64,
    pub r: f64,
    pub theta: f64,
    pub round: f64,
    pub speed: [f64; 3],
}

impl Stand {
    /// Straight out, east and up.
    pub fn axes(&self) -> (DVec3, DVec3, DVec3) {
        let (st, ct) = self.theta.sin_cos();
        let (sp, cp) = self.round.sin_cos();
        let n = DVec3::new(st * cp, st * sp, ct);
        let east = DVec3::new(-sp, cp, 0.0);
        (n, east, n.cross(east))
    }

    fn going(&self) -> DVec3 {
        let (n, east, up) = self.axes();
        east * self.speed[0] + up * self.speed[1] + n * self.speed[2]
    }

    pub fn eye(&self) -> Eye {
        let (n, east, up) = self.axes();
        Eye::new(Spin { a: self.a }, self.r, n, east, up, self.going())
    }

    pub fn seen(&self, tan: f64) -> Seen {
        let (n, east, up) = self.axes();
        let mut seen = Seen::at(self.r, 0.0, 0.0);
        (seen.eye, seen.right, seen.up) = (n * self.r, east, up);
        (seen.speed, seen.tan) = (self.going(), tan);
        seen
    }

    /// The same ray for the reference, with its own eye. `d` is right, up, ahead.
    pub fn reference(&self, d: DVec3) -> State {
        let d = d.normalize();
        let k = Kerr { a: self.a };
        let [east, up, out] = self.speed;
        let to = [-d.z, -d.y, d.x];
        k.seen(self.r, self.theta, self.round, to, [out, -up, east])
    }

    /// Time at the eye less the tortoise radius, and with it, if the time is 0.
    pub fn clocks(&self) -> [f64; 2] {
        let far = Spin { a: self.a }.tortoise(self.r).0;
        [-far, far]
    }
}

/// The reference's answer in the shader's words. `energy` is that far away.
pub fn came(o: Origin, energy: f64) -> Came {
    match o {
        Origin::Disc {
            order,
            r,
            azimuth,
            ago,
            energy,
            slant,
        } => Came::Disc {
            order,
            r,
            azimuth,
            when: -ago,
            shift: 1.0 / energy,
            slant,
        },
        Origin::Sky(v) => Came::Sky(DVec3::from_array(v), 1.0 / energy),
        Origin::Hole => Came::Hole,
    }
}

/// Whether two rays end in the same kind of place.
fn alike(a: &Came, b: &Came) -> bool {
    match (a, b) {
        (Came::Disc { order: a, .. }, Came::Disc { order: b, .. }) => a == b,
        (Came::Sky(..), Came::Sky(..)) | (Came::Hole, Came::Hole) => true,
        _ => false,
    }
}

/// One line of CSV: how far two answers for a ray are apart. In pixels where they
/// are places, by how the place changes from pixel to pixel, for which `next` are
/// the same rays moved by half a pixel to each side (x, then y). `edge`: one of
/// them ends somewhere else.
pub fn line(who: &str, view: usize, want: &Came, got: &Came, next: &[Came; 4]) -> String {
    let edge = u8::from(!next.iter().all(|n| alike(want, n)));
    let solve = |e: DVec3, sides: [Option<DVec3>; 4]| {
        let [Some(a), Some(b), Some(c), Some(d)] = sides else {
            return f64::NAN;
        };
        let (x, y) = (a - b, c - d);
        let (a, b, c) = (x.dot(x), x.dot(y), y.dot(y));
        let det = (a * c - b * b).max(1e-300);
        let (p, q) = (e.dot(x), e.dot(y));
        ((c * p - b * q) / det).hypot((a * q - b * p) / det)
    };
    match (want, got) {
        (
            Came::Disc {
                order,
                r,
                azimuth,
                when,
                shift,
                slant,
            },
            Came::Disc {
                order: o2,
                r: r2,
                azimuth: a2,
                when: w2,
                shift: s2,
                slant: c2,
            },
        ) if order == o2 => {
            let at = |r: f64, a: f64| DVec3::new(r * a.cos(), r * a.sin(), 0.0);
            let sides = next.map(|n| match n {
                Came::Disc {
                    order: o,
                    r,
                    azimuth,
                    ..
                } if o == *order => Some(at(r, azimuth)),
                _ => None,
            });
            let pixels = solve(at(*r2, *a2) - at(*r, *azimuth), sides);
            format!(
                "{who},{view},disc,{edge},{pixels:.3e},{:.3e},{:.3e},{:.3e},{:.3e}\n",
                s2 / shift - 1.0,
                r2 / r - 1.0,
                w2 - when,
                c2 - slant
            )
        }
        (Came::Sky(v, g), Came::Sky(w, g2)) => {
            let sides = next.map(|n| match n {
                Came::Sky(v, _) => Some(v),
                _ => None,
            });
            let pixels = solve(*w - *v, sides);
            format!(
                "{who},{view},sky,{edge},{pixels:.3e},{:.3e},,,\n",
                g2 / g - 1.0
            )
        }
        (Came::Hole, Came::Hole) => format!("{who},{view},hole,{edge},,,,,\n"),
        _ => format!("{who},{view},wrong,{edge},,,,,\n"),
    }
}

pub const RAYS: &str = "who,view,end,edge,pixels,shift,r,when,slant\n";

/// The same ray and the four around it, half a pixel away.
pub fn around(d: DVec3, pixel: f64) -> [DVec3; 4] {
    let h = 0.5 * pixel;
    [DVec3::X, -DVec3::X, DVec3::Y, -DVec3::Y].map(|w| d + w * h)
}

/// Eyes at places, tilts and speeds by chance, and how wide each looks.
pub fn stands(set: &Set, n: usize) -> Vec<(Stand, f64)> {
    let seed = set.pick(11, 6060);
    let one = |k: usize| {
        let c = |j: u64| chance(seed, 100 * k as u64 + j);
        let a = match k % 5 {
            0 => 0.998,
            1 if k % 2 == 1 => 0.0,
            _ => 0.998 * c(0),
        };
        let near = 1.05 * Spin { a }.horizon();
        let r = near * (500.0f64 / near).powf(c(1));
        let fast = if k.is_multiple_of(2) { 0.0 } else { 0.9 * c(3) };
        let (z, p) = (2.0 * c(4) - 1.0, 2.0 * PI * c(5));
        let s = (1.0 - z * z).sqrt();
        let stand = Stand {
            a,
            r,
            theta: (1.96 * c(2) - 0.98).acos(),
            round: 2.0 * PI * c(6),
            speed: [fast * s * p.cos(), fast * s * p.sin(), fast * z],
        };
        // Wide enough to have the hole and what is around it in the picture.
        (stand, (14.0 / r).clamp(0.03, 1.6))
    };
    (0..n).map(one).collect()
}

/// The shader's equations on the processor, in f32 and f64, against the reference.
fn rays(set: &Set) {
    let views = stands(set, set.pick(20, 60));
    let each = set.pick(150, 250);
    let lines = all(views.len() * each, |i| {
        let view = i / each;
        let (stand, tan) = views[view];
        let c = |j: u64| 2.0 * chance(set.pick(12, 6061), 10 * i as u64 + j) - 1.0;
        let d = DVec3::new(1.78 * tan * c(0), tan * c(1), 1.0);
        let eye = stand.eye();
        let disc = Some((eye.spin.last_circle(), 30.0));
        let clocks = stand.clocks();
        let kerr = Kerr { a: stand.a };
        let start = stand.reference(d);
        let (o, drift) = kerr.trace(start, disc, 1e-12);
        let want = came(o, -start[4]);
        let next = around(d, 2.0 * tan / 1440.0).map(|d| walk_double(&eye, disc, clocks, d, 0.5));
        let fine = stride_from(eye.spin, stand.r, FINE);
        // The reference against itself, with a looser bound.
        let loose = came(kerr.trace(start, disc, 1e-10).0, -start[4]);
        let mut out = String::new();
        for (who, got) in [
            ("f32", walk_single(&eye, disc, clocks, d, fine)),
            ("f64", walk_double(&eye, disc, clocks, d, fine)),
            ("f32-usual", walk_single(&eye, disc, clocks, d, 1.0)),
            ("f32-long", walk_single(&eye, disc, clocks, d, 2.0)),
            ("f64-short", walk_double(&eye, disc, clocks, d, 0.2)),
            ("loose", loose),
        ] {
            out += &line(who, view, &want, &got, &next);
        }
        let drift = if matches!(o, Origin::Hole) {
            0.0
        } else {
            drift
        };
        let _ = writeln!(out, "drift,{view},,,{drift:.3e},,,,");
        out
    });
    set.write("rays.csv", &(RAYS.to_string() + &lines.concat()));
    let mut text = String::from("view,a,r,theta,round,east,up,out,tan\n");
    for (k, (s, tan)) in views.iter().enumerate() {
        let [e, u, o] = s.speed;
        let (a, r, t, p) = (s.a, s.r, s.theta, s.round);
        let _ = writeln!(text, "{k},{a},{r},{t},{p},{e},{u},{o},{tan}");
    }
    set.write("views.csv", &text);
}

/// An eye that falls, against the reference: its own way, and what it sees, also
/// inside the horizon.
fn falling(set: &Set) {
    let n = set.pick(8, 20);
    let seed = set.pick(21, 6062);
    let ways = all(n, |k| {
        let c = |j: u64| chance(seed, 50 * k as u64 + j);
        let a = if k % 4 == 0 { 0.0 } else { 0.998 * c(0) };
        let spin = Spin { a };
        let stand = Stand {
            a,
            r: 4.0 + 10.0 * c(1),
            theta: 0.2 + 2.7 * c(2),
            round: 6.0 * c(3),
            speed: [0.5 * c(4) - 0.1, 0.4 * c(5) - 0.2, -0.3 * c(6)],
        };
        let mut eye = stand.eye();
        let kerr = Kerr { a };
        // An index up to an index down, with the reference's metric.
        let lower = |x: DVec3, v: [f64; 4]| -> [f64; 4] {
            let g = kerr.metric([x.x, x.y, x.z]);
            std::array::from_fn(|i| (0..4).map(|j| g[i][j] * v[j]).sum())
        };
        let (x, p) = (eye.x, lower(eye.x, eye.legs[0]));
        let mut s: State = [0.0, x.x, x.y, x.z, p[0], p[1], p[2], p[3]];
        let goal = spin.under() + (0.95 - 0.75 * c(7)) * (spin.horizon() - spin.under());
        let first = kerr.constants(&s);
        let mut took = 0.0;
        while eye.at().0 > goal && took < 400.0 {
            let h = 0.02 * eye.at().0 * eye.at().0.sqrt();
            eye.fall(h);
            took += h;
        }
        s = kerr.advance(s, took, 1e-12);
        let at = DVec3::new(s[1], s[2], s[3]);
        let last = kerr.constants(&s);
        let (e, l) = eye.energy();
        let r = eye.at().0;
        let json = format!(
            "{{\"a\":{a},\"from\":{},\"to\":{r},\"horizon\":{},\"took\":{took},\
             \"place_off\":{:.3e},\"time_off\":{:.3e},\"energy_off\":{:.3e},\
             \"momentum_off\":{:.3e},\"reference_drift\":{:.3e}}}\n",
            stand.r,
            spin.horizon(),
            (at - eye.x).length(),
            s[0] - eye.time,
            e - first.energy,
            l - first.about_axis,
            (last.carter - first.carter).abs() + (last.length + 1.0).abs(),
        );
        // What it sees there: its own directions, for both.
        let disc = Some((spin.last_circle(), 30.0));
        let clocks = [-1e6, eye.time + r];
        let fine = stride_from(spin, r, FINE);
        let mut csv = String::new();
        for i in 0..120 {
            let c = |j: u64| 2.0 * chance(seed + 1, 1000 * k as u64 + 10 * i + j) - 1.0;
            // All around: half of the rays look back.
            let ahead = if i % 2 == 0 { 1.0 } else { -1.0 };
            let d = DVec3::new(1.5 * c(0), 1.5 * c(1), ahead);
            let unit = d.normalize();
            let light: [f64; 4] = std::array::from_fn(|m| {
                let [own, right, up, front] = eye.legs.map(|leg| leg[m]);
                own - unit.x * right - unit.y * up - unit.z * front
            });
            let (x, p) = (eye.x, lower(eye.x, light));
            let start: State = [eye.time, x.x, x.y, x.z, p[0], p[1], p[2], p[3]];
            let mut want = came(kerr.trace(start, disc, 1e-12).0, -p[0]);
            if let Came::Disc { when, .. } = &mut want {
                // From the time since then to the time itself.
                *when -= kerr.twist(r).1;
            }
            let next = around(d, PIXEL).map(|d| walk_double(&eye, disc, clocks, d, 0.5));
            for (who, got) in [
                ("f32", walk_single(&eye, disc, clocks, d, fine)),
                ("f64", walk_double(&eye, disc, clocks, d, fine)),
            ] {
                csv += &line(who, k, &want, &got, &next);
            }
        }
        (json, csv)
    });
    let (json, csv): (Vec<_>, Vec<_>) = ways.into_iter().unzip();
    set.write("falls.jsonl", &json.concat());
    set.write("falls-rays.csv", &(RAYS.to_string() + &csv.concat()));
}

/// A part of the measurements and its name.
type Part = (&'static str, fn(&Set));

fn main() {
    let v: Vec<String> = std::env::args().skip(1).collect();
    let set = Set {
        to: PathBuf::from(&v[0]),
        last: match v[1].as_str() {
            "pilot" => false,
            "final" => true,
            other => panic!("{other} is neither pilot nor final"),
        },
    };
    std::fs::create_dir_all(&set.to).expect("a folder");
    let parts: [Part; 11] = [
        ("rays", rays),
        ("falling", falling),
        ("circles", known::circles),
        ("heat", known::heat),
        ("rings", known::rings),
        ("film", known::film),
        ("still", known::still),
        ("gyoto", known::gyoto),
        ("card", card::on_card),
        ("pace", card::pace),
        ("tune", card::tune),
    ];
    for (name, part) in parts {
        if (v.len() == 2 && name != "tune") || v[2..].iter().any(|w| w == name) {
            let begun = std::time::Instant::now();
            part(&set);
            eprintln!("{name}: {:.1} s", begun.elapsed().as_secs_f64());
        }
    }
}
