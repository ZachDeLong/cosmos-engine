//! Runs with the ring's one moon, for comparing two versions of the code
//! (docs/SEVERAL-MOONS.md, "Done when" 1).
//!
//! ```text
//! one_moon write DIR     run each case live, save it, replay it, print hashes
//! one_moon read DIR      replay the files in DIR, print hashes
//! ```
//!
//! Build this file in both versions. `write` from each must print the same
//! lines, and `read` in the new one must agree on the files the old one wrote.
//! A hash covers every word of the tracers' state and diagnostics.

use cosmos_core::replay::{CloseRule, Event, Header, MassEdit, MoonMove, Receipt, Replay};
use cosmos_core::session::Session;
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring_session::GpuRing;
use std::path::Path;

const RINGS: [(u64, u64); 3] = [(91, 100_000), (92, 1_000_000), (93, 3_000_000)];

fn hash(s: &Session<GpuRing>) -> u64 {
    let ring = s.backend();
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut eat = |x: u32| h = (h ^ x as u64).wrapping_mul(0x100_0000_01b3);
    for x in ring.sim.read_state(ring.client()).iter().flatten() {
        eat(x.to_bits());
    }
    ring.sim.read_diag(ring.client()).into_iter().for_each(eat);
    h
}

fn events(case: &str, mass: f64) -> Vec<Event> {
    let throw = MoonMove::thrown(700, [0.72, 0.1], [0.03, 0.08], mass);
    let mut put = MoonMove::circular(700, [0.72, 0.1], mass);
    put.close = CloseRule::Remove;
    let edit = |before| {
        Event::Edit(MassEdit {
            tick: 700,
            before,
            after: 4e-5,
        })
    };
    let start = [1, 99, 600].map(Event::Advance);
    let end = [1, 7, 792].map(Event::Advance);
    let change = match case {
        "untouched" => vec![],
        "mass edit" => vec![edit(mass)],
        "removes" => vec![Event::Move(put)],
        "marks" => vec![Event::Move(throw), edit(mass)],
        _ => unreachable!(),
    };
    [&start[..], &change, &end].concat()
}

fn replay(ctx: &GpuContext, bytes: &[u8]) -> (u64, u64) {
    let build = |r: &Replay, sc| GpuRing::for_record(ctx, r.header(), &sc);
    let mut s = Session::open(bytes, build).expect("open");
    while !s.is_finished() {
        s.frame(500).expect("replay");
    }
    (s.tick(), hash(&s))
}

fn live(ctx: &GpuContext, h: Header, events: &[Event]) -> Option<(u64, u64)> {
    let ring = GpuRing::for_record(ctx, &h, &h.scenario().ok()?).expect("ring");
    let mut s = Session::record(ring, h, Receipt::default()).expect("record");
    for e in events {
        match e {
            Event::Advance(n) => _ = s.frame(*n).expect("step"),
            Event::Edit(m) => _ = s.edit_moon_mass(m.after).expect("edit"),
            // Only old files hold this.
            Event::Move(m) if m.close == CloseRule::Remove => return None,
            _ => _ = s.throw_moon([0.72, 0.1], [0.03, 0.08]).expect("throw"),
        }
    }
    Some((s.tick(), hash(&s)))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [what, dir] = &args[..] else {
        panic!("usage: one_moon write|read DIR")
    };
    let ctx = GpuContext::new().expect("GPU");
    for (seed, n) in RINGS {
        for case in ["untouched", "mass edit", "removes", "marks"] {
            let h = Header::ring(seed, n).expect("header");
            let events = events(case, h.moon_mass);
            let file = Path::new(dir).join(format!("{seed}-{}.cosmosrp", case.replace(' ', "-")));
            if what == "write" {
                let r = Replay::new(h, events.clone(), Receipt::default()).expect("record");
                std::fs::write(&file, r.encode()).expect("write");
            }
            let bytes = std::fs::read(&file).expect("read");
            let version = u32::from_le_bytes(bytes[8..12].try_into().expect("four bytes"));
            let (tick, end) = replay(&ctx, &bytes);
            println!("{n} seed {seed}, {case}, format {version}: {end:016x} at {tick}");
            if what == "write"
                && let Some(played) = live(&ctx, h, &events)
            {
                assert_eq!(played, (tick, end), "live and replayed");
            }
        }
    }
}
