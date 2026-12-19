# Milestone 2 · Interfaces and file ownership

[Plan](MILESTONE-2-PLAN.md) · branch `codex/m2-mac` (Mac) · 18 December 2026

The Mac session owns packages A, C and the CPU side of D. The Windows machine owns the D kernel, B, E, F and every GPU check. This page is the contract between them. Change it only together.

## File ownership

| Owner | Files |
|---|---|
| Mac | `crates/cosmos-reference/src/profile.rs` (D twin), `crates/cosmos-reference/src/guides.rs` (C rules), `crates/cosmos-core/src/pair.rs` (A), `crates/cosmos-core/tests/pair.rs`, `crates/cosmos-bench/src/pair.rs` (`replay pair`), `crates/cosmos-viewer/src/guides.rs` (C overlay) |
| Windows | `crates/cosmos-gpu/**` (histogram kernel, `RingSim` additions), viewer transport bar, comparison view and inspection panel, `cosmos-bench replay report`, `scripts/replay-verify.ps1` |
| Shared, one-line hooks only | `crates/cosmos-core/src/lib.rs`, `crates/cosmos-reference/src/lib.rs` (module lines), `crates/cosmos-bench/src/replay.rs` (`"pair"` dispatch and `pub(crate)` on existing helpers), `crates/cosmos-viewer/src/{main,hud}.rs` (guide toggle and one paint call) |

Mac never edits `cosmos-gpu`. If Windows needs a change in a Mac file, say so in the commit message or the vault handoff and the Mac side makes it.

## D · Radial histogram binding contract

Module `cosmos_reference::profile`. The kernel and the CPU twin must give identical counts from the same read-back state.

1. **Radius.** `rho = r0 * (1.0 + dr)` in f32, in that order, where `dr = state[4i]` and `r0 = params[4i]` of the `wh_polar` buffers. This is the kernel's own `rr` (the drawn radius). No `sqrt`, division or transcendental.
2. **Bin.** The bin of a finite `rho` is `lanes::bin_of(rho as f64)` (300 bins of 0.001 over [0.55, 0.85)). The kernel decides it with f32 comparisons only, against `profile::bin_edges()`: 301 strictly increasing f32 edges with `edges[i] <= rho < edges[i+1]` exactly for bin `i`. Upload the table; an arithmetic first guess is allowed only if comparisons correct it.
3. **Out of range.** Finite `rho < edges[0]` → `below`; finite `rho >= edges[300]` → `above`; NaN or ±∞ → `non_finite`.
4. **Output.** 303 u32 counters, `atomicAdd` only: bins 0–299, then `below`, `above`, `non_finite` (1,212 bytes). Sum = N.

CPU side:

```rust
pub const EDGES: usize = 301;           // lanes::BINS + 1
pub const COUNTERS: usize = 303;
pub fn polar_radius(r0: f32, dr: f32) -> f32;
pub fn bin_edges() -> [f32; EDGES];
pub fn polar_r0(wh: &WhTracers) -> Vec<f32>;            // = params[4i] from polar_init
pub fn histogram_polar(r0: &[f32], dr: &[f32]) -> RadialHistogram;
pub fn histogram(radii: impl IntoIterator<Item = f32>) -> RadialHistogram;
pub fn histogram_by_edges(edges: &[f32; EDGES], radii: impl IntoIterator<Item = f32>) -> RadialHistogram;
pub struct RadialHistogram { pub bins: Vec<u64>, pub below: u64, pub above: u64, pub non_finite: u64 }
impl RadialHistogram { fn total(); fn out_of_range(); fn counters() -> Vec<u64>; fn from_counters(&[u64]) -> Option<Self> }
```

The GPU exit check compares `RadialHistogram::from_counters(gpu_readback)` with `histogram_polar(params_r0, state_dr)` from one `read_state` (plus a params readback, or `polar_r0`) at the same tick. `profile` tests prove the edge table equals the f64 definition for every f32 in [0.5, 1) and agrees with `lanes::radial_counts` on `(rho as f64, 0, 0)`. Binning the drawable Cartesian `out_pos` through `sqrt` is **not** the contract; it can move tracers within a few ulps of an edge.

Suggested GPU entry point (Windows decides): `RingSim::radial_histogram(&self, client) -> [u32; 303]`, sharing the `state` and `params` handles, no full-state readback.

## A · Paired runs

Module `cosmos_core::pair` (API below is final once the A commit lands; until then treat as proposed).

```rust
pub fn no_moon_control(primary: &Replay) -> Result<Replay, ReplayError>; // edit nominal → 0 at tick 0, then the primary's advances
pub fn unedited_twin(primary: &Replay) -> Result<Replay, ReplayError>;   // the primary's advances, every edit removed
pub struct Pair { pub primary: Arc<Replay>, pub control: Arc<Replay>, pub unedited: Arc<Replay> }
impl Pair { pub fn new(primary: Replay) -> Result<Self, ReplayError>; pub fn lockstep(&self) -> Vec<u64>; }
pub fn first_input_difference(a: &Replay, b: &Replay) -> Option<InputDifference>; // first tick whose moon mass differs
```

Twins keep the header, receipt, initial hash and every batch boundary, so one lockstep schedule (`[0, advance₁, advance₂, …]`, one `Session::frame` each) drives primary and twins to the same ticks. `cosmos-bench replay pair --file F | --case C --backend cpu|gpu` prints the first differing tick and radial deficits, exits 1 on a failed exact check.

## C · Resonance guides

Module `cosmos_reference::guides` (pure, no graphics) plus `cosmos-viewer/src/guides.rs` (egui painter overlay over the scene, one call in `main.rs`). State from the viewer: current moon mass and the number of applied edits (`RingSim::edits.len()`).

| Moon | Edits applied | Physical guides (2:1, 3:2, 4:3) | Step-alias radii |
|---|---|---|---|
| nominal mass | 0 | shown, "predicted resonance" | separate dashed style, "timestep alias j:k — integrator artefact" |
| any mass > 0 | ≥ 1 | relabelled "nominal mass, prediction from tick 0" | relabelled likewise |
| massless | any | hidden | hidden |

Physical radii equal `lanes::resonance_radius(res, RING_MOON_A, RING_MOON_MASS / RING_PLANET_MASS)` bit for bit. Alias radii are `lanes::step_alias_radii(dt, 1, G·M, G·m, 60)` at the nominal mass.
