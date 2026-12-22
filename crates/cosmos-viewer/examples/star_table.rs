//! Make `assets/stars.bin` from the Bright Star Catalogue, 5th revised edition
//! (Hoffleit and Warren 1991, CDS V/50). The catalogue stays out of the repo:
//! `assets/STARS.md` says where to get it.
//!
//! ```text
//! gzip -dk catalog.gz
//! cargo run --release -p cosmos-viewer --example star_table -- path/to/catalog
//! ```

#[allow(dead_code)]
#[path = "../src/stars.rs"]
mod stars;

use glam::{DVec3, Vec2};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Of the unzipped catalogue.
const SHA256: &str = "69797549cc1605aad7ff94e9325e29a1661f2a253917faaa056d9bf20b809afd";

struct Entry {
    dir: DVec3,
    /// Hundredths of a magnitude.
    v: i16,
    bv: Option<i16>,
    /// Spectral class and tenth, such as K0.
    class: Option<(char, u8)>,
}

fn hex(bytes: &[u8]) -> String {
    let hash = Sha256::digest(bytes);
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// A line's columns `from` to `to`, counted from 1 as in the ReadMe. The file
/// leaves out blanks at the end of a line.
fn field(line: &str, from: usize, to: usize) -> &str {
    let end = to.min(line.len());
    line.get(from - 1..end).unwrap_or("").trim()
}

fn hundredths(s: &str) -> Option<i16> {
    let x: f64 = s.parse().ok()?;
    Some((x * 100.0).round() as i16)
}

fn class(spectrum: &str) -> Option<(char, u8)> {
    let at = spectrum.find(|c| "OBAFGKM".contains(c))?;
    let mut rest = spectrum[at..].chars();
    let letter = rest.next()?;
    let tenth = rest.next().and_then(|c| c.to_digit(10)).unwrap_or(5);
    Some((letter, tenth as u8))
}

/// One line of the catalogue, or `None` for the entries that are not stars,
/// which have no position.
fn entry(line: &str) -> Option<Entry> {
    if field(line, 76, 77).is_empty() {
        return None;
    }
    let number = |from, to| -> f64 { field(line, from, to).parse().expect("a number") };
    let ra = 15.0 * (number(76, 77) + number(78, 79) / 60.0 + number(80, 83) / 3600.0);
    let dec = number(85, 86) + number(87, 88) / 60.0 + number(89, 90) / 3600.0;
    let dec = if field(line, 84, 84) == "-" {
        -dec
    } else {
        dec
    };
    let (ra, dec) = (ra.to_radians(), dec.to_radians());
    Some(Entry {
        dir: DVec3::new(dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()),
        v: hundredths(field(line, 103, 107)).expect("a magnitude"),
        bv: hundredths(field(line, 110, 114)),
        class: class(field(line, 128, 147)),
    })
}

/// The inverse of `stars::unfold`, in steps of 1/32767.5.
fn fold(d: DVec3) -> [u16; 2] {
    let p = d / (d.x.abs() + d.y.abs() + d.z.abs());
    let (x, y) = if p.z >= 0.0 {
        (p.x, p.y)
    } else {
        (
            (1.0 - p.y.abs()).copysign(p.x),
            (1.0 - p.x.abs()).copysign(p.y),
        )
    };
    [x, y].map(|a| ((a + 1.0) * 32767.5).round() as u16)
}

fn median(mut values: Vec<i16>) -> Option<i16> {
    values.sort_unstable();
    values.get(values.len() / 2).copied()
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("path to the unzipped catalogue");
    let bytes = std::fs::read(&path).expect("read the catalogue");
    assert_eq!(hex(&bytes), SHA256, "this is not the expected catalogue");
    let text = String::from_utf8(bytes).expect("ASCII");
    let entries: Vec<Entry> = text.lines().filter_map(entry).collect();

    // A star without B−V gets the median of the stars of its spectral class.
    let mut known: BTreeMap<(char, u8), Vec<i16>> = BTreeMap::new();
    for e in &entries {
        if let (Some(class), Some(bv)) = (e.class, e.bv) {
            known.entry(class).or_default().push(bv);
        }
    }
    let typical: BTreeMap<_, _> = known
        .into_iter()
        .filter_map(|(class, values)| Some((class, median(values)?)))
        .collect();

    let mut table = Vec::with_capacity(entries.len() * stars::STRIDE);
    let mut filled = 0;
    for e in &entries {
        let bv = e.bv.unwrap_or_else(|| {
            filled += 1;
            let class = e.class.expect("a spectral class");
            *typical.get(&class).expect("a star of the same class")
        });
        let [x, y] = fold(e.dir);
        table.extend_from_slice(&x.to_le_bytes());
        table.extend_from_slice(&y.to_le_bytes());
        table.extend_from_slice(&e.v.to_le_bytes());
        table.extend_from_slice(&bv.to_le_bytes());
    }

    // The viewer has to read back what the catalogue says.
    let mut worst = 0f64;
    for (e, s) in entries.iter().zip(stars::decode(&table)) {
        worst = worst.max(e.dir.cross(s.dir.as_dvec3()).length().asin().to_degrees());
        assert!((f32::from(e.v) / 100.0 - s.v).abs() < 1e-4);
    }
    assert!(stars::unfold(Vec2::ZERO).z == 1.0 && worst < 0.01);

    let out = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/stars.bin");
    std::fs::write(out, &table).expect("write the table");
    println!(
        "{} stars, {filled} colours from the spectral class, directions within {worst:.4}°",
        entries.len()
    );
    println!("{} bytes, SHA-256 {}", table.len(), hex(&table));
}
