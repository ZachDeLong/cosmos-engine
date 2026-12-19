//! Paired runs on the CPU f64 reference (MILESTONE-2-PLAN package A).
//!
//! Replays a primary and its twins one step per frame and finds, by hand,
//! the first tick at which each twin's tracer state differs. The expected
//! ticks follow from the edit semantics alone: an edit never moves a tracer,
//! so states first differ one step after the first differing input.

use cosmos_core::pair::{Pair, Twin};
use cosmos_core::replay::{Event, Header, MassEdit, Receipt, Replay};
use cosmos_core::session::Session;
use cosmos_reference::replay::{CpuRing, preflight};
use std::sync::Arc;

const MOON: f64 = 1e-5;

fn edit12() -> Replay {
    Replay::new(
        Header::ring(12, 64).unwrap(),
        vec![
            Event::Advance(150),
            Event::Edit(MassEdit {
                tick: 150,
                before: MOON,
                after: 6e-5,
            }),
            Event::Advance(250),
        ],
        Receipt::default(),
    )
    .unwrap()
}

fn open(r: &Arc<Replay>) -> Session<CpuRing> {
    Session::play(r.clone(), |r, sc| {
        preflight(r, &sc)?;
        CpuRing::new(&sc, r.header().dt)
    })
    .unwrap()
}

fn bits(s: &Session<CpuRing>) -> Vec<[u64; 4]> {
    let wh = &s.backend().wh;
    wh.r.iter()
        .zip(&wh.v)
        .map(|(r, v)| [r.x, r.y, v.x, v.y].map(f64::to_bits))
        .collect()
}

/// First tick (after its edits) where `twin`'s tracers differ from the
/// primary's, stepping one tick per frame.
fn first_tracer_difference(pair: &Pair, which: Twin) -> Option<u64> {
    let mut p = open(&pair.primary);
    let mut t = open(pair.twin(which));
    assert_eq!(bits(&p), bits(&t), "tick 0");
    // Credit carries, so one-step frames still run whole recorded batches;
    // compare whenever both stand on the same boundary.
    while !p.is_finished() {
        p.frame(1).unwrap();
        t.frame(1).unwrap();
        assert_eq!(p.tick(), t.tick(), "shared boundaries");
        if bits(&p) != bits(&t) {
            return Some(p.tick());
        }
    }
    None
}

#[test]
fn control_and_twin_diverge_one_batch_after_their_first_input() {
    let pair = Pair::new(edit12()).unwrap();
    // Control: mass 0 from tick 0; the first batch (150 steps) already
    // differs, and only whole batches are ever observed.
    assert_eq!(first_tracer_difference(&pair, Twin::NoMoon), Some(150));
    // Unedited twin: identical through the edit at 150, different after the
    // next batch ends at 400.
    assert_eq!(first_tracer_difference(&pair, Twin::Unedited), Some(400));
}

#[test]
fn step_by_step_divergence_starts_the_step_after_the_edit() {
    // Regrouping is exact on the CPU (its arithmetic does not depend on
    // batch size), so stepping one tick at a time locates the first
    // differing tick inside a batch.
    let (header, sc) = Header::ring_scenario(12, 64).unwrap();
    let step = |mass_at_150: Option<f64>, upto: u64| {
        let mut ring = CpuRing::new(&sc, header.dt).unwrap();
        let mut out = Vec::new();
        for k in 0..upto {
            if k == 150
                && let Some(m) = mass_at_150
            {
                ring.wh.set_perturber_gm(m).unwrap();
            }
            ring.wh.step();
            out.push(
                ring.wh
                    .r
                    .iter()
                    .map(|r| [r.x.to_bits(), r.y.to_bits()])
                    .collect::<Vec<_>>(),
            );
        }
        out
    };
    let edited = step(Some(6e-5), 152);
    let plain = step(None, 152);
    let first = (0..152).find(|&k| edited[k] != plain[k]).map(|k| k + 1);
    assert_eq!(first, Some(151), "tick 150 equal, tick 151 differs");
}
