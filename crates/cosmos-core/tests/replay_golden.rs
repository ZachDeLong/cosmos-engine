//! Golden replay files (OPUS-REPLAY Run 2).
//!
//! `fixtures/replay/seed12-edit150.cosmosrp` is the seed-12 test card
//! (512 tracers, advance 150, moon mass 6e-5, advance 250) encoded as format
//! version 1. It was written on the Mac. Decoding it and regenerating its
//! fixture on any other platform checks that the byte format and the seeded
//! initial state are unchanged there. Regenerate only for a deliberate format
//! or generator change, with `COSMOS_BLESS=1`, and keep the old file's
//! history.

use cosmos_core::replay::{Event, Header, MAX_ENCODED_BYTES, MassEdit, Receipt, Recorder, Replay};
use std::path::PathBuf;

fn path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/replay")
        .join(name)
}

fn seed12_edit150() -> Replay {
    let receipt = Receipt {
        revision: "golden-v1".into(),
        backend: "none".into(),
        driver: "none".into(),
    };
    let mut r = Recorder::new(Header::ring(12, 512).unwrap(), receipt).unwrap();
    r.advance(150).unwrap();
    assert_eq!(r.set_moon_mass(6e-5), Ok(true));
    r.advance(250).unwrap();
    r.replay()
}

#[test]
fn golden_seed12_edit150_decodes_and_regenerates() {
    let p = path("seed12-edit150.cosmosrp");
    let built = seed12_edit150();
    if std::env::var_os("COSMOS_BLESS").is_some() {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, built.encode()).unwrap();
    }
    let bytes = std::fs::read(&p).expect("golden file present");
    assert!((bytes.len() as u64) < MAX_ENCODED_BYTES);
    let golden = Replay::decode(&bytes).expect("golden decodes");
    // Exact: the whole timeline, header bits and receipt.
    assert_eq!(
        golden.events(),
        &[
            Event::Advance(150),
            Event::Edit(MassEdit {
                tick: 150,
                before: 1e-5,
                after: 6e-5
            }),
            Event::Advance(250),
        ]
    );
    assert_eq!(golden.final_tick(), 400);
    assert_eq!(golden, built);
    assert_eq!(golden.encode(), bytes, "re-encoding changed the bytes");
    // The fixture regenerated on this platform has the recorded hash.
    let sc = golden.scenario().expect("fixture regenerates bit for bit");
    assert_eq!(sc.state.tracers.len(), 512);
}

/// Every run file kept as evidence, all from before checksums, is read and
/// written back byte for byte.
#[test]
fn archived_files_are_read_and_written_back_unchanged() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../research/archive");
    let mut folders = vec![root];
    let mut files = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "cosmosrp") {
                let bytes = std::fs::read(&path).unwrap();
                let run = Replay::decode(&bytes).unwrap();
                assert!(run.encode() == bytes, "{}", path.display());
                files += 1;
            }
        }
    }
    assert!(files >= 20, "{files} files");
}

#[test]
fn listing_shows_exact_bits_and_ticks() {
    let text = seed12_edit150().to_string();
    assert!(text.contains("seed 12, 512 tracers"), "{text}");
    assert!(text.contains("events      3, final tick 400"), "{text}");
    assert!(
        text.contains("advance          150   ticks 0 -> 150"),
        "{text}"
    );
    assert!(
        text.contains(&format!(
            "edit at tick 150: moon mass 1e-5 ({:#018x}) -> 6e-5 ({:#018x})",
            1e-5f64.to_bits(),
            6e-5f64.to_bits()
        )),
        "{text}"
    );
    assert!(text.contains("ticks 150 -> 400"), "{text}");
}
