//! EXP-038 producer: input-only symplectic correction for the ring WH.
//! Protocol: docs/validation/input-corrector-protocol.md.
//!
//!   input-corrector <suite> --out <dir> [--threads N] [--seeds a,b,..]
//!
//! Suites: verify, main, polar, edits, scan, costs, smoke.
//! CPU f64 only. Deterministic for a given binary: tracers are integrated
//! independently and the thread count only partitions the work.

#![allow(dead_code)]

// Committed corrector integrator (732da58), unchanged.
#[path = "../../correctors/src/sim.rs"]
mod sim;
// Independent Gauss–Radau reference (EXP-035, 15c47ca), unchanged.
#[path = "../../../physical-scalability-001/independent-reference/src/gbs.rs"]
mod gbs;
#[path = "../../../physical-scalability-001/independent-reference/src/integrate.rs"]
mod integrate;
#[path = "../../../physical-scalability-001/independent-reference/src/lane.rs"]
mod lane;
#[path = "../../../physical-scalability-001/independent-reference/src/orbit.rs"]
mod orbit;
#[path = "../../../physical-scalability-001/independent-reference/src/problem.rs"]
mod problem;
#[path = "../../../physical-scalability-001/independent-reference/src/radau.rs"]
mod radau;

mod study;

fn main() {
    study::main();
}
