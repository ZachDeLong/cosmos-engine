//! Files of maps: whole, damaged, and what the compression loses.

use super::*;

fn small() -> Vec<Map> {
    split(crate::render::planet_draw::SMALL).expect("the program's own maps")
}

/// Every body has a map in the program, with the layers it should have.
#[test]
fn the_small_maps_are_whole() {
    let maps = small();
    assert_eq!(maps.len(), WORLDS.len());
    for (m, w) in maps.iter().zip(WORLDS) {
        assert_eq!(m.body, w.into());
        assert!(m.layer(Kind::Colour).is_some());
        let rocky = [World::Mercury, World::Earth, World::Moon, World::Mars].contains(&w);
        assert_eq!(m.layer(Kind::Slopes).is_some(), rocky, "{w:?}");
        for kind in [Kind::Clouds, Kind::Night] {
            assert_eq!(m.layer(kind).is_some(), w == World::Earth);
        }
        assert_eq!(Map::decode(&m.encode()).as_ref(), Ok(m));
        for l in &m.layers {
            for k in 0..6 {
                let sizes = face(l, k, true).expect("a face");
                assert_eq!(sizes.len() as u32, levels(l.face));
                let bytes: usize = sizes.iter().map(Vec::len).sum();
                assert_eq!(bytes as u64 * 6, room(l.kind, l.face, true));
            }
        }
    }
}

/// A file that was cut, changed anywhere or made to lie about its sizes is
/// refused, and never brings the program down.
#[test]
fn a_damaged_file_is_refused() {
    let maps = small();
    let map = maps
        .iter()
        .find(|m| m.body == World::Saturn.into())
        .unwrap();
    let good = map.encode();
    for cut in [0, 7, 8, 20, 47, good.len() / 2, good.len() - 1] {
        assert!(Map::decode(&good[..cut]).is_err(), "cut at {cut}");
    }
    let mut more = good.clone();
    more.push(0);
    assert!(Map::decode(&more).is_err());
    for k in (0..good.len()).step_by(97).chain(0..60) {
        let mut bad = good.clone();
        bad[k] ^= 0x10;
        assert!(Map::decode(&bad).is_err(), "changed at {k}");
    }
    // With a checksum that is right, as only somebody who means it would make.
    let signed = |change: &dyn Fn(&mut Vec<u8>)| {
        let mut b = good[..good.len() - 8].to_vec();
        change(&mut b);
        let sum = sum(&b);
        b.extend(sum.to_le_bytes());
        Map::decode(&b)
    };
    assert!(signed(&|_| ()).is_ok());
    let put = |at: usize, x: u32| {
        signed(&move |b: &mut Vec<u8>| b[at..at + 4].copy_from_slice(&x.to_le_bytes()))
    };
    for (at, x) in [
        (8, BODIES as u32),
        (8, u32::MAX),
        (12, 0),
        (12, 5),
        (12, u32::MAX),
        (16, 5),
        (20, 0),
        (20, 8192),
        (20, 300),
        (24, f32::NAN.to_bits()),
        (24, 0),
        (28, 0),
        (28, u32::MAX),
        (28, 1),
        (48, 1 << 20),
    ] {
        assert!(put(at, x).is_err(), "{x} at {at}");
    }
    // Sound outside, but the pictures are no pictures, or of another size.
    let mut other = map.clone();
    other.layers[0].faces[3] = vec![0xff; 5000];
    assert!(face(&other.layers[0], 3, true).is_err());
    let mut other = map.clone();
    other.layers[0].face *= 2;
    let read = Map::decode(&other.encode()).expect("whole");
    assert!(face(&read.layers[0], 0, true).is_err());
    // Any byte changed inside a picture: an error or another picture.
    let l = &map.layers[0];
    for k in (0..l.faces[0].len()).step_by(211) {
        let mut l = l.clone();
        l.faces[0][k] ^= 0x55;
        if let Ok(p) = pixels(&l, 0) {
            assert_eq!(p.len(), (l.face * l.face * 3) as usize);
        }
    }
}

/// Directions and places on the cube go into each other.
#[test]
fn the_cube_has_no_wrong_turn() {
    for face in 0..6 {
        for k in 0..64 {
            let (x, y) = ((k % 8) as f64 + 0.5, (k / 8) as f64 + 0.5);
            let (f, s, t) = spot(way(face, x, y, 8));
            assert_eq!(f, face);
            assert!((s * 8.0 - x).abs() < 1e-9 && (t * 8.0 - y).abs() < 1e-9);
        }
    }
    // Even: neighbours are as far apart in the middle as at the edge.
    let angle = |x: f64| {
        let unit = |[x, y, z]: [f64; 3]| glam::DVec3::new(x, y, z).normalize();
        unit(way(0, x, 64.0, 128)).angle_between(unit(way(0, x + 1.0, 64.0, 128)))
    };
    assert!((angle(0.0) / angle(64.0) - 1.0).abs() < 0.01);
}

/// What the card makes of a square in BC7 mode 6.
fn unpacked(b: &[u8]) -> Vec<[i32; 3]> {
    let bits = u128::from_le_bytes(b.try_into().unwrap());
    let get = |at: u32, n: u32| ((bits >> at) & ((1 << n) - 1)) as i32;
    assert_eq!(get(0, 7), 1 << 6, "mode 6");
    let end = |k: u32| -> [i32; 3] {
        let p = get(63 + k, 1);
        std::array::from_fn(|i| get(7 + 14 * i as u32 + 7 * k, 7) * 2 + p)
    };
    let (a, b) = (end(0), end(1));
    let step = |k: u32| match k {
        0 => get(65, 3),
        k => get(64 + 4 * k, 4),
    };
    let of = |k| {
        let w = STEPS[step(k) as usize];
        std::array::from_fn(|i| ((64 - w) * a[i] + w * b[i] + 32) >> 6)
    };
    (0..16).map(of).collect()
}

#[test]
fn compression_keeps_the_picture() {
    let maps = small();
    for w in [World::Jupiter, World::Earth, World::Moon, World::Mercury] {
        let map = maps.iter().find(|m| m.body == w.into()).unwrap();
        let l = map.layer(Kind::Colour).unwrap();
        let data = pixels(l, 1).unwrap();
        let size = l.face as usize;
        let packed = pack(&data, size, Kind::Colour);
        let (mut off, mut worst) = (0.0f64, 0);
        for (k, b) in packed.as_chunks::<16>().0.iter().enumerate() {
            let (x, y) = (k % (size / 4) * 4, k / (size / 4) * 4);
            for (j, c) in unpacked(b).iter().enumerate() {
                let at = ((y + j / 4) * size + x + j % 4) * 3;
                for i in 0..3 {
                    let d = c[i] - data[at + i] as i32;
                    off += (d * d) as f64;
                    worst = worst.max(d.abs());
                }
            }
        }
        let off = (off / data.len() as f64).sqrt();
        println!("{w:?}: {off:.2} of 255 off, {worst} at most");
        assert!(off < 2.6, "{w:?}: {off}");
    }
    // One value: eight steps between the ends of each square.
    for k in 0..200u32 {
        let v: [u8; 16] = std::array::from_fn(|i| ((i as u32 * 37 + k * 91) % (k + 1)) as u8);
        let b = greys(&v);
        let bits = u64::from_le_bytes(std::array::from_fn(|i| *b[2..].get(i).unwrap_or(&0)));
        let (hi, lo) = (b[0] as f64, b[1] as f64);
        for (i, x) in v.iter().enumerate() {
            let is = match (bits >> (3 * i)) & 7 {
                0 => hi,
                1 => lo,
                c => ((8 - c) as f64 * hi + (c - 1) as f64 * lo) / 7.0,
            };
            assert!((is - *x as f64).abs() <= (hi - lo) / 14.0 + 0.51);
        }
    }
}

/// How long a sharp map takes to get ready, with the threads the program uses.
#[test]
#[ignore = "a measurement"]
fn how_long_a_map_takes() {
    let folder = std::env::var_os("COSMOS_MAPS").expect("a folder");
    for w in WORLDS {
        let begun = std::time::Instant::now();
        let map = crate::render::planet_draw::read(folder.as_ref(), w).unwrap();
        let read = begun.elapsed();
        let jobs: Vec<_> = map
            .layers
            .iter()
            .flat_map(|l| (0..6).map(move |k| (l, k)))
            .collect();
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    while let Some((l, k)) =
                        jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                    {
                        face(l, *k, true).unwrap();
                    }
                });
            }
        });
        println!(
            "{w:?}: read in {read:.0?}, ready after {:.0?}",
            begun.elapsed()
        );
    }
}

/// Every size of a height map has the heights that were put in, as the card reads them.
#[test]
fn heights_come_out_as_they_went_in() {
    let long = |h: u16| {
        let (e, m) = ((h >> 10) & 31, (h & 1023) as f32);
        let x = match e {
            0 => m * 2f32.powi(-24),
            e => (1024.0 + m) * 2f32.powi(e as i32 - 25),
        };
        if h >> 15 == 1 { -x } else { x }
    };
    for x in [
        0.0, 1.0, -1.0, 0.5, -0.33333, 1e-3, -6e-5, 3e-7, 0.99999, 1.007,
    ] {
        assert!((long(short(x)) - x).abs() <= x.abs() / 2048.0 + 6e-8, "{x}");
    }
    let size = 16;
    let should = |x: usize, y: usize| (x as f32 * 0.7 - y as f32 * 0.31) / 12.0;
    let put = |k: usize| {
        let h = should(k % size, k / size) * 127.0;
        let fine = ((h - h.round()) * FINER + 128.0).round();
        [(h.round() + 128.0) as u8, fine as u8]
    };
    let data: Vec<u8> = (0..size * size).flat_map(put).collect();
    let sizes = heights(&data, size);
    assert_eq!(sizes.len() as u32, levels(size as u32));
    for (k, level) in sizes.iter().enumerate() {
        let (wide, step) = (size >> k, 1 << k);
        assert_eq!(level.len(), 2 * wide * wide);
        for (i, b) in level.as_chunks::<2>().0.iter().enumerate() {
            let mid = |x: usize| (x * step) as f32 + 0.5 * (step - 1) as f32;
            let (x, y) = (mid(i % wide), mid(i / wide));
            let h = (x * 0.7 - y * 0.31) / 12.0;
            let off = (long(u16::from_le_bytes(*b)) - h).abs();
            assert!(
                off < 0.6 / (127.0 * FINER) + 1e-3 * h.abs(),
                "{k}, {i}: {off}"
            );
        }
    }
}
