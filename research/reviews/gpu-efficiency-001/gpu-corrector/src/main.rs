//! EXP-041 producer: GPU X-D+X-E with the production-grid (G-B) input
//! corrector. Protocol: docs/validation/gpu-corrector-protocol.md.
//!
//!   gpu-corrector <suite> --out <dir> [--threads N] [--seeds a,b,..] [--dev 1]
//!
//! Suites: verify, main, timing, scan.

#![allow(dead_code)]

// Committed corrector integrator (732da58), unchanged.
#[path = "../../correctors/src/sim.rs"]
mod sim;
// EXP-035 Gauss–Radau reference (15c47ca), unchanged.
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
// EXP-038 producer (38f4905), unchanged: sample rule and CPU runs.
#[path = "../../input-corrector/src/study.rs"]
mod study;

mod exp;

fn main() {
    exp::main();
}
