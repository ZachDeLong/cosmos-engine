//! Makes today's ring of Saturn from what was measured (ADR-059,
//! docs/SATURN-RING.md).
//!
//! ```text
//! cargo run --release -p cosmos-viewer --example saturn_ring -- RAW crates/cosmos-viewer/assets/saturn-ring.bin
//! ```
//!
//! `RAW` holds one folder for each source, as in [`SOURCES`]; a file that is not
//! the one listed there is refused.
//!
//! 1. **How thick:** Cassini watched a star go behind the ring and measured what
//!    came through, for each kilometre.
//! 2. **How bright:** Voyager 2's pictures of the side in the Sun give the light of
//!    each 2 km. Divided by what the formula of `ring_map::lit` makes of the
//!    thickness, that leaves how bright the ice itself is.
//! 3. **What comes through:** Voyager 1's pictures of the other side. Where the ring
//!    is thin the same formula gives them from 1 and 2 alone, which is the check of
//!    all of it. What a dense ring lets through beyond that is kept.
//! 4. **Colour:** Hubble's pictures in four filters, turned into what an eye sees
//!    in the same way as Saturn's own map, and as bright as its makers' map of the
//!    same day says.

#[path = "natural/mod.rs"]
mod natural;
#[allow(dead_code)]
#[path = "../src/ring_map.rs"]
mod ring_map;

use natural::{eye, seen_by};
use ring_map::{COARSE, DARK, FINE, LIT, MEASURED, Today, dark, lit, phase};
use sha2::{Digest, Sha256};
use std::path::Path;

type Any = Box<dyn std::error::Error>;

/// Folder, file, and SHA-256 of what was fetched on 23 December 2026. Where from
/// is in docs/SATURN-RING.md.
#[rustfmt::skip]
const SOURCES: [(&str, &str, &str); 11] = [
    ("uvis-2008-343", "UVIS_HSP_2008_343_BETCEN_I_TAU01KM.TAB",
     "09e672ee912d6b5e1b350dc30cba95fdede7c3e03b0e1ad83bb64ecf4895c7f3"),
    ("uvis-2008-231", "UVIS_HSP_2008_231_BETCEN_I_TAU01KM.TAB",
     "107e00dc9ced58202e89c843427a75758172cb211516607a428f704813715881"),
    ("voyager-2-iss", "IS2_P0001_V01_KM002.TAB",
     "6a7c0b684fd5926f442e23903509bc85d0ad2ce72ff67f88d5c720810b91cce6"),
    ("voyager-1-iss", "IS1_P0001_V01_KM002.TAB",
     "15af230cb141650651f56852cb036d6c632aa9354352161d9539d853916ceb9f"),
    ("hst-f395n", "idg230l6q_drc.fits",
     "525e2ab4bcd578a409dc8ad8cfe9691f566e495a6b6310977aef9f332c4ed114"),
    ("hst-f467m", "idg230laq_drz.fits",
     "5146c70f619f383adc322874c88da7ace66f2dc49b9b648144f0add6a6d0d35b"),
    ("hst-f502n", "idg230l5q_drc.fits",
     "99f7b9648fc94a54c80c9f9300a6a4016d6b48f61b51a52a77e9f1587a1defa7"),
    ("hst-f631n", "idg230l4q_drc.fits",
     "445ae9a22ae07bec10c61bad742b0a85b6940f34fe6473801b19020363027aef"),
    ("opal-2018a-f395n", "hlsp_opal_hst_wfc3-uvis_saturn-2018a_f395n_v1_globalmap.fits",
     "08db57b181afd873c7f270aeb318bfc3cab4ae63b8a812c6e58981b6a645edb9"),
    ("opal-2018a-f467m", "hlsp_opal_hst_wfc3-uvis_saturn-2018a_f467m_v1_globalmap.fits",
     "eebc80fa60ed948856dc81486d476783a7c3916288acc098bc2a6a28a59da0fa"),
    ("opal-2018a-f502n", "hlsp_opal_hst_wfc3-uvis_saturn-2018a_f502n_v1_globalmap.fits",
     "21ec2383004cf5d1ac0e83228f34bf614387395d34787133153ebe730f83d252"),
];
const LAST_SOURCE: (&str, &str, &str) = (
    "opal-2018a-f631n",
    "hlsp_opal_hst_wfc3-uvis_saturn-2018a_f631n_v1_globalmap.fits",
    "6b3e57b0a5ee3e465f491bce4c1cacf8305b6ae1ae41b2a2a22e65f40dafaabd",
);

/// Hubble's filters: name, middle in nm, what turns the numbers of the makers' map
/// into shares of sunlight, and the exponent with which they evened it out
/// (README of cycle 25).
const FILTERS: [(&str, f64, f64, f64); 4] = [
    ("f395n", 395.0, 0.00255, 0.40),
    ("f467m", 467.0, 0.00553, 0.75),
    ("f502n", 502.0, 0.00313, 0.65),
    ("f631n", 631.0, 0.00335, 0.80),
];

/// 6 June 2018, 4:33 UT, by JPL's Horizons: heights of the Sun and of Earth over
/// the ring, and the angle between them, in degrees.
const HUBBLE: (f64, f64, f64) = (26.17, 25.77, 2.165);

fn source(raw: &Path, folder: &str) -> Result<Vec<u8>, Any> {
    let mut all = SOURCES.iter().chain([&LAST_SOURCE]);
    let (_, name, sum) = all.find(|s| s.0 == folder).ok_or("not listed")?;
    let path = raw.join(folder).join(name);
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let is = Sha256::digest(&bytes);
    let is: String = is.iter().map(|b| format!("{b:02x}")).collect();
    if is != *sum {
        return Err(format!("{} is another file: SHA-256 {is}", path.display()).into());
    }
    Ok(bytes)
}

// ------------------------------------------------------------------ profiles

/// Numbers by distance, in steps of a kilometre from [`MEASURED`]`.0`.
type Profile = Vec<f64>;
const LONG: usize = (MEASURED.1 - MEASURED.0) as usize + 1;

fn km(k: usize) -> f64 {
    MEASURED.0 + k as f64
}

/// Two columns of a table with commas, laid out by kilometre. Outside of what the
/// table has: nothing.
fn table(bytes: &[u8], column: usize) -> Result<Profile, Any> {
    let mut rows: Vec<(f64, f64)> = vec![];
    for line in std::str::from_utf8(bytes)?.lines() {
        let part: Vec<&str> = line.split(',').map(str::trim).collect();
        let of = |k: usize| part.get(k).and_then(|x| x.parse::<f64>().ok());
        let (Some(r), Some(x)) = (of(0), of(column)) else {
            return Err(format!("no numbers in: {line}").into());
        };
        if !r.is_finite() || !x.is_finite() || rows.last().is_some_and(|l| l.0 >= r) {
            return Err(format!("out of order: {line}").into());
        }
        rows.push((r, x));
    }
    let mut j = 0;
    let of = |k: usize| {
        let r = km(k);
        while j + 2 < rows.len() && rows[j + 1].0 < r {
            j += 1;
        }
        let ((a, x), (b, y)) = (rows[j], rows[j + 1]);
        let t = (r - a) / (b - a);
        if !(0.0..=1.0).contains(&t) {
            return 0.0;
        }
        x + (y - x) * t
    };
    Ok((0..LONG).map(of).collect())
}

/// Spread out as by a lens that blurs a point to a bell of this width.
fn blurred(p: &[f64], width: f64) -> Profile {
    let reach = (3.5 * width).ceil() as isize;
    let bell: Vec<f64> = (-reach..=reach)
        .map(|k| (-0.5 * (k as f64 / width).powi(2)).exp())
        .collect();
    let whole: f64 = bell.iter().sum();
    let of = |k: usize| {
        let at = |i: isize| p[(k as isize + i).clamp(0, p.len() as isize - 1) as usize];
        let all = (-reach..=reach).zip(&bell).map(|(i, w)| at(i) * w);
        all.sum::<f64>() / whole
    };
    (0..p.len()).map(of).collect()
}

fn each(p: &[f64], f: impl Fn(f64) -> f64) -> Profile {
    p.iter().map(|x| f(*x)).collect()
}

fn middle(mut x: Vec<f64>) -> f64 {
    x.sort_by(f64::total_cmp);
    x[x.len() / 2]
}

/// The middle of `p` between two distances.
fn between(p: &[f64], from: f64, to: f64) -> f64 {
    let at = |r: f64| (r - MEASURED.0) as usize;
    middle(p[at(from)..at(to)].to_vec())
}

/// Bands to report, in km.
const BANDS: [(&str, f64, f64); 8] = [
    ("C ring", 78_000.0, 90_400.0),
    ("C ring's rim", 90_700.0, 91_800.0),
    ("B ring, inner", 92_500.0, 98_500.0),
    ("B ring, middle", 104_500.0, 110_000.0),
    ("B ring, outer", 110_500.0, 117_000.0),
    ("Cassini Division", 118_300.0, 120_300.0),
    ("Its rim", 121_000.0, 122_000.0),
    ("A ring", 125_000.0, 133_000.0),
];

/// How thick the ring is.
fn thickness(raw: &Path, lit_side: &[f64], dark_side: &[f64]) -> Result<Profile, Any> {
    let mut tau = table(&source(raw, "uvis-2008-343")?, 4)?;
    // The F ring is not round, and thinner in some places than in others. Where
    // this star went behind it there was next to nothing, so it is as another one
    // found it four months before.
    let other = table(&source(raw, "uvis-2008-231")?, 4)?;
    for k in 0..LONG {
        if km(k) > 138_500.0 {
            tau[k] = other[k];
        }
    }
    // The counts tremble by 0.005 where there is nothing, and near the ring's
    // plane that would be a mist in every gap. Where neither Voyager saw any light
    // there is none, and thin ice is the mean of 5 km.
    let wide = blurred(&tau, 2.2);
    let (a, b) = (blurred(lit_side, 2.0), blurred(dark_side, 2.0));
    let clean = |k: usize| {
        let t = tau[k].max(0.0);
        let thin = (wide[k] - 0.003).max(0.0);
        let much = ((wide[k] - 0.03) / 0.05).clamp(0.0, 1.0);
        let t = thin + (t - thin) * much;
        let r = km(k);
        let empty = match r {
            r if r > 137_000.0 => !(139_900.0..140_500.0).contains(&r) || t < 0.02,
            _ => a[k] < 0.0009 && b[k] < 0.0012 && t < 0.05,
        };
        if empty { 0.0 } else { t }
    };
    Ok((0..LONG).map(clean).collect())
}

// -------------------------------------------------------------------- Hubble

struct Picture {
    wide: usize,
    high: usize,
    data: Vec<f32>,
}

impl Picture {
    fn at(&self, x: f64, y: f64) -> f64 {
        let x = x.clamp(0.0, self.wide as f64 - 1.001);
        let y = y.clamp(0.0, self.high as f64 - 1.001);
        let (i, j) = (x as usize, y as usize);
        let (a, b) = (x.fract(), y.fract());
        let of = |i: usize, j: usize| self.data[j * self.wide + i] as f64;
        (of(i, j) * (1.0 - a) + of(i + 1, j) * a) * (1.0 - b)
            + (of(i, j + 1) * (1.0 - a) + of(i + 1, j + 1) * a) * b
    }
}

/// The first picture of 32-bit numbers in a FITS file.
fn fits(bytes: &[u8]) -> Result<Picture, Any> {
    let mut at = 0;
    loop {
        let mut head = std::collections::HashMap::new();
        'head: loop {
            let block = bytes.get(at..at + 2880).ok_or("no picture in it")?;
            at += 2880;
            for card in block.as_chunks::<80>().0 {
                let card = String::from_utf8_lossy(card);
                if card.starts_with("END ") {
                    break 'head;
                }
                if let Some((k, v)) = card.split_once('=') {
                    let v = v.split('/').next().unwrap_or("").trim().parse::<i64>();
                    head.insert(k.trim().to_string(), v.unwrap_or(0));
                }
            }
        }
        let of = |k: &str| head.get(k).copied().unwrap_or(0);
        let axes = of("NAXIS").clamp(0, 9);
        let size = |k: i64| of(&format!("NAXIS{k}")).clamp(0, 1 << 20) as usize;
        let mut long = if axes == 0 {
            0
        } else {
            of("BITPIX").unsigned_abs() as usize / 8
        };
        for k in 1..=axes {
            long = long.checked_mul(size(k)).ok_or("too large")?;
        }
        if axes == 2 && of("BITPIX") == -32 {
            let (wide, high) = (size(1), size(2));
            if !(64..5000).contains(&wide) || !(64..5000).contains(&high) {
                return Err("a size that is not foreseen".into());
            }
            let data = bytes.get(at..at + long).ok_or("cut off")?;
            let one = |b: &[u8; 4]| Some(f32::from_be_bytes(*b)).filter(|x| x.is_finite());
            let data = data.as_chunks::<4>().0.iter();
            return Ok(Picture {
                wide,
                high,
                data: data.map(|b| one(b).unwrap_or(0.0)).collect(),
            });
        }
        at += (long + of("PCOUNT").max(0) as usize).div_ceil(2880) * 2880;
    }
}

/// Where Saturn is in a picture: its middle, kilometres in a pixel, the angle of
/// the ring's long axis, and how far it is open, in degrees.
type Lies = [f64; 5];

/// Distances at which Hubble's light is read, in km.
const READ: (f64, f64) = (75_000.0, 130.0);
const READS: usize = 500;

/// The ring's light along one way out, `turn` radians from the long axis.
fn way_out(p: &Picture, lies: &Lies, turn: f64) -> Vec<f64> {
    let [x0, y0, km, angle, open] = *lies;
    let (s, c) = angle.to_radians().sin_cos();
    let high = open.to_radians().sin();
    let at = |k: usize| {
        let r = READ.0 + k as f64 * READ.1;
        let (x, y) = (r * turn.cos() / km, r * turn.sin() * high / km);
        p.at(x0 + x * c - y * s, y0 + x * s + y * c)
    };
    (0..READS).map(at).collect()
}

/// Ways out near both ends of the long axis, where the planet is not in the way.
fn turns() -> Vec<f64> {
    let some = (-19..=19).map(|k| 2.0 * k as f64);
    let both = some.flat_map(|t| [t.to_radians(), (t + 180.0).to_radians()]);
    both.collect()
}

/// How badly the ring in the picture fits the one that Voyager saw. It should also
/// look the same on every way out.
fn misfit(p: &Picture, lies: &Lies, voyager: &[f64]) -> f64 {
    let even = |v: &[f64]| -> Vec<f64> {
        let n = v.len() as f64;
        let mean = v.iter().sum::<f64>() / n;
        let wide = (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n).sqrt();
        v.iter().map(|x| (x - mean) / wide.max(1e-12)).collect()
    };
    let to = even(voyager);
    let all: Vec<Vec<f64>> = turns()
        .iter()
        .map(|t| even(&way_out(p, lies, *t)))
        .collect();
    let mut sum = 0.0;
    for k in 0..READS {
        let mean = all.iter().map(|a| a[k]).sum::<f64>() / all.len() as f64;
        let off = all.iter().map(|a| (a[k] - mean).powi(2)).sum::<f64>();
        sum += 2.0 * off / all.len() as f64 - mean * to[k];
    }
    sum / READS as f64
}

/// Find Saturn: small steps in each of the five numbers for as long as that helps.
fn find(p: &Picture, voyager: &[f64]) -> Lies {
    // Everything bright: the ring's ends say where the middle is.
    let most = p.data.iter().fold(0.0f32, |a, b| a.max(b.min(1e5)));
    let mut some = p.data.clone();
    some.sort_by(f32::total_cmp);
    let bright = some[some.len() * 95 / 100].min(most) * 0.5;
    let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
    for (k, _) in p.data.iter().enumerate().filter(|v| *v.1 > bright) {
        (sx, sy) = (sx + (k % p.wide) as f64, sy + (k / p.wide) as f64);
        n += 1.0;
    }
    let mut lies = [sx / n, sy / n, 261.0, 57.0, HUBBLE.1];
    let mut steps = [8.0, 8.0, 2.0, 1.0, 0.5];
    let mut best = misfit(p, &lies, voyager);
    while steps[0] > 0.01 {
        let mut better = false;
        for k in 0..5 {
            for by in [1.0, -1.0] {
                let mut next = lies;
                next[k] += by * steps[k];
                let is = misfit(p, &next, voyager);
                if is < best {
                    (best, lies, better) = (is, next, true);
                }
            }
        }
        if !better {
            steps = steps.map(|s| 0.5 * s);
        }
    }
    lies
}

/// Share of sunlight for each count in the picture: from the planet, whose light
/// the makers' map of the same hours has. Also how far the parts of it disagree.
fn worth(p: &Picture, lies: &Lies, map: &Picture, scale: f64, k: f64) -> (f64, f64) {
    let [x0, y0, km, angle, open] = *lies;
    let ((s, c), (so, co)) = (angle.to_radians().sin_cos(), open.to_radians().sin_cos());
    let (wide, high) = (60_268.0f64, 54_364.0f64);
    let mut all = vec![];
    for lat in (20..=70).step_by(5).map(f64::from) {
        for lon in (-20..=20).step_by(5).map(|l| f64::from(l).to_radians()) {
            let (sl, cl) = lat.to_radians().sin_cos();
            let n = wide * wide / (wide * cl).hypot(high * sl);
            let (x, y) = (n * cl * lon.cos(), n * cl * lon.sin());
            let z = (high / wide).powi(2) * n * sl;
            let mu = cl * lon.cos() * co + sl * so;
            // North is to the lower right in these pictures.
            let (sx, sy) = (y / km, -(z * co - x * so) / km);
            let seen = p.at(x0 + sx * c - sy * s, y0 + sx * s + sy * c);
            let row = ((90.0 - lat) * map.high as f64 / 180.0) as usize;
            let row = &map.data[row * map.wide..(row + 1) * map.wide];
            let of = middle(row.iter().map(|x| *x as f64).filter(|x| *x > 0.0).collect());
            all.push(of * scale * mu.powf(2.0 * k - 1.0) / seen);
        }
    }
    all.sort_by(f64::total_cmp);
    let n = all.len();
    (all[n / 2], (all[n * 9 / 10] - all[n / 10]) / all[n / 2])
}

fn main() -> Result<(), Any> {
    let mut args = std::env::args().skip(1);
    let (Some(raw), Some(out)) = (args.next(), args.next()) else {
        return Err("saturn_ring RAW OUT".into());
    };
    let raw = Path::new(&raw);
    let sunny = table(&source(raw, "voyager-2-iss")?, 1)?;
    let shady = table(&source(raw, "voyager-1-iss")?, 1)?;
    let tau = thickness(raw, &sunny, &shady)?;

    // What the formula gives for a white ring, as sharp as Voyager's pictures.
    let sharp = 2.1;
    let (s, e, _) = LIT;
    let white = blurred(&each(&tau, |t| lit(t, s, e)), sharp);
    let (s, e, _) = DARK;
    let white_dark = blurred(&each(&tau, |t| dark(t, s, e)), sharp);
    let thin = blurred(&tau, 4.0);
    // How bright the ice is, from about 0.003 of light on. Where there is less, as
    // the ice around it.
    let (mut up, mut down) = (vec![0.0; LONG], vec![0.0; LONG]);
    for k in 0..LONG {
        // The F ring is not in Voyager 2's pictures: half as bright as the A ring
        // is a guess.
        let of = if km(k) > 138_000.0 {
            0.45 * white[k]
        } else {
            sunny[k].max(0.0)
        };
        let w = (white[k] / 0.004).min(1.0).powi(2);
        (up[k], down[k]) = (of * w, white[k] * w);
    }
    let (near_up, near_down) = (blurred(&up, 40.0), blurred(&down, 40.0));
    let bright: Profile = (0..LONG)
        .map(|k| {
            let few = 0.0015;
            let near = near_up[k] / near_down[k].max(1e-9);
            ((up[k] + few * near) / (down[k] + few)).clamp(0.0, 2.5)
        })
        .collect();
    let bright = blurred(&bright, 1.5);
    let more: Profile = (0..LONG)
        .map(|k| {
            let left = shady[k] - bright[k] * white_dark[k] * phase(DARK.2);
            // Only where the ring is dense: in thin parts both numbers are large
            // and what is left of them is their error.
            let dense = ((thin[k] - 0.2) / 0.2).clamp(0.0, 1.0);
            (left.max(0.0) * dense / DARK.0).min(3.9)
        })
        .collect();
    let more = blurred(&more, 3.0);

    println!("What the formula makes of the dark side from the lit one and Cassini's star:");
    println!("{:18} thick  bright  dark side: Voyager 1  formula", "");
    let made: Profile = (0..LONG).map(|k| bright[k] * white_dark[k]).collect();
    for (name, a, b) in BANDS {
        println!(
            "{name:18} {:5.2}   {:5.2}             {:.4}   {:.4}",
            between(&tau, a, b),
            between(&bright, a, b),
            between(&shady, a, b),
            between(&made, a, b)
        );
    }

    // Hubble.
    let soft = blurred(&sunny, 300.0);
    let read = |k: usize| READ.0 + k as f64 * READ.1;
    let voyager: Vec<f64> = (0..READS)
        .map(|k| soft[(read(k) - MEASURED.0) as usize])
        .collect();
    let mut light = vec![];
    for (name, _, scale, even) in FILTERS {
        let p = fits(&source(raw, &format!("hst-{name}"))?)?;
        let map = fits(&source(raw, &format!("opal-2018a-{name}"))?)?;
        let lies = find(&p, &voyager);
        let (worth, off) = worth(&p, &lies, &map, scale, even);
        println!(
            "{name}: middle {:.1} {:.1}, {:.2} km a pixel, turned {:.2}, open {:.2}; \
             {worth:.3e} a count, {:.1}% apart",
            lies[0],
            lies[1],
            lies[2],
            lies[3],
            lies[4],
            100.0 * off
        );
        let all: Vec<Vec<f64>> = turns().iter().map(|t| way_out(&p, &lies, *t)).collect();
        let one = |k: usize| middle(all.iter().map(|a| a[k]).collect()) * worth;
        light.push((0..READS).map(one).collect::<Vec<f64>>());
    }
    // How much brighter than at Voyager's angle, for the A and B rings.
    let (s, e) = (HUBBLE.0.to_radians().sin(), HUBBLE.1.to_radians().sin());
    let flat = blurred(
        &(0..LONG)
            .map(|k| bright[k] * lit(tau[k], s, e))
            .collect::<Vec<_>>(),
        300.0,
    );
    let gain = |a: f64, b: f64| {
        let some = (0..READS).filter(|k| (a..b).contains(&read(*k)));
        let of =
            |k: usize| 0.5 * (light[1][k] + light[2][k]) / flat[(read(k) - MEASURED.0) as usize];
        middle(some.map(of).collect())
    };
    println!(
        "Hubble over Voyager: B ring {:.2}, A ring {:.2}, C ring {:.2}; phase() has {:.2}",
        gain(94_000.0, 116_000.0),
        gain(124_000.0, 132_000.0),
        gain(80_000.0, 90_000.0),
        phase(HUBBLE.2)
    );
    let eye = eye(&FILTERS.map(|f| f.1));
    let colour = |k: usize| {
        let r = MEASURED.0 + (k * COARSE) as f64;
        // At the outer edge what is left of the light is blurred light of inside.
        let r = r.clamp(76_000.0, 136_000.0);
        let i = ((r - READ.0) / READ.1) as usize;
        let v: Vec<f64> = light
            .iter()
            .map(|l| l[i - 2..=i + 2].iter().sum())
            .collect();
        let grey = 0.5 * (v[1] + v[2]);
        seen_by(&eye, |f| (v[f] / grey) as f32)
    };
    let every = |p: &[f64], step: usize| -> Vec<f32> {
        p.iter().step_by(step).map(|x| *x as f32).collect()
    };
    let ring = Today {
        ice: every(&tau, 1),
        bright: every(&bright, FINE),
        more: every(&more, FINE),
        colour: (0..=(LONG - 1) / COARSE).map(colour).collect(),
    };
    for (name, a, b) in BANDS {
        let c = ring.colour_at(0.5 * (a + b));
        println!("{name:18} colour {:.2} {:.2} {:.2}", c[0], c[1], c[2]);
    }
    let bytes = ring.encode();
    let again = Today::decode(&bytes)?;
    assert!(again.encode() == bytes, "read back as it was written");
    std::fs::write(&out, &bytes)?;
    let sum: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    println!("{out}: {} bytes, SHA-256 {sum}", bytes.len());
    Ok(())
}
