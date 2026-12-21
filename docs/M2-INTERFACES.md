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
3. **Out of range.** Finite `rho < edges[0]` → `below`; finite `rho >= edges[300]` → `above`; NaN or ±∞ → `non_finite`. In WGSL test non-finite with the bit pattern (`(bitcast<u32>(rho) >> 23u) & 0xffu == 0xffu`), not `rho == rho`: WGSL does not guarantee NaN or infinity semantics. Windows finding (RTX 5060 Ti, driver 621.47): a bit test on the *computed* `rho` was folded away below WGSL (a NaN `rho` landed in bin 0; the emitted WGSL was correct), while cubecl's `is_nan`/`is_inf` lowering worked. The kernel therefore tests the loaded `r0` and `dr` bits plus `is_nan`/`is_inf` of `rho`, and the GPU edge test places NaN and ±∞ in each input.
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

Module `cosmos_core::pair` (landed with the A commit).

```rust
pub enum Twin { NoMoon, Unedited }
pub fn no_moon_control(primary: &Replay) -> Result<Replay, ReplayError>; // edit nominal → 0 at tick 0, then the primary's advances
pub fn unedited_twin(primary: &Replay) -> Result<Replay, ReplayError>;   // the primary's advances, every edit removed
pub fn twin(primary: &Replay, which: Twin) -> Result<Replay, ReplayError>;
pub struct Pair { pub primary: Arc<Replay>, pub control: Arc<Replay>, pub unedited: Arc<Replay> }
impl Pair { fn new(Replay) -> Result<Self, ReplayError>; fn twin(Twin) -> &Arc<Replay>; fn lockstep() -> Vec<u64>; fn boundaries() -> Vec<u64> }
pub fn boundaries(&Replay) -> Vec<u64>;                       // 0 and each batch end
pub fn same_boundaries(&Replay, &Replay) -> bool;
pub fn first_input_difference(a, b) -> Option<InputDifference>; // first tick whose edits differ
pub struct InputDifference { pub tick, pub edits_a, pub edits_b, pub mass_a, pub mass_b } // .restart_only()
```

Twins keep the header, receipt, initial hash and every batch boundary. One schedule, `Pair::lockstep()` = `[0, advance₁, advance₂, …]` with one `Session::frame` each, drives all three runs to the same ticks (one batch plus the edits at its end per frame), so the comparison view (E) can step the control in the same frame. A twin's first differing tick is where its edits first differ (the first edit tick for the unedited twin, 0 for the control); tracers are still bitwise equal there and first differ at the next boundary. `restart_only()` marks a tick where the net mass is equal but the primary restarted the moon's orbit (pause12).

Headless: `cosmos-bench replay pair (--file F | --case C) [--backend cpu|gpu] [--at T,...] [--report PATH]` (`crates/cosmos-bench/src/pair.rs`). Exact checks exit 1 on failure; deficits are labelled exploratory. On the GPU it currently bins `read_state` through the CPU twin; swap in the D kernel when it lands and assert equality. Tests: `cosmos-core/tests/pair.rs`, `cosmos-reference/tests/pair.rs`, `cosmos-bench/tests/replay_pair.rs` (GPU leg required with `COSMOS_REQUIRE_GPU=1`). Windows: please add `cargo test --release --locked -p cosmos-bench --test replay_pair -- --test-threads=1` and `replay pair --case edit12 --backend gpu` to `scripts/replay-verify.ps1`.

## C · Resonance guides

Rules in `cosmos_reference::guides` (pure, no graphics); overlay in `cosmos-viewer/src/guides.rs` (egui background-layer painter, below the HUD windows). Hooks: `Gfx::guides`, one `paint` call inside `run_ui` in `main.rs`, and two `Display` fields with checkboxes in `hud.rs` (`show_guides`, default on; `show_aliases`, default off).

```rust
pub fn validity(moon_mass: f64, edits_applied: usize, moved: Option<MoonOrbit>) -> Validity;   // Nominal | NominalPrediction | MovedOrbit | Hidden
pub struct GuideSet { pub physical: Vec<Guide>, pub aliases: Vec<Guide> }
impl GuideSet { fn nominal(dt) -> Self; fn for_orbit(a, q) -> Self; fn shown(&self, Validity, with_aliases) -> Vec<(&Guide, String)> }
pub enum Kind { Physical, StepAlias { j, k } }
pub fn label(&Guide, Validity) -> String;  pub fn alias_legend(Validity) -> String;
```

| Moon | Edits applied (`RingSim::edits.len()`) | Physical guides (2:1, 3:2, 4:3) | Timestep aliases (optional) |
|---|---|---|---|
| nominal mass (bit for bit) | 0 | solid amber, "3:2 resonance · predicted" | thin dashed blue, named (j, k), legend "integrator artefacts, not resonances" |
| any mass > 0 | ≥ 1 (or a non-nominal mass) | dimmed, "… · nominal mass, prediction from tick 0" | same, legend adds "nominal mass, prediction from tick 0" |
| moved, on a circular orbit (e < 0.001), mass > 0 | ≥ 1 | solid amber at the moon's current orbit and mass, only inside the ring, "… · predicted, moved moon" | hidden |
| moved, on any other orbit | ≥ 1 | hidden | hidden |
| massless, negative or non-finite | any | hidden | hidden |

Physical radii equal `lanes::resonance_radius(res, RING_MOON_A, RING_MOON_MASS / RING_PLANET_MASS)` bit for bit (tested). Aliases are `lanes::step_alias_radii(dt, 1, G·M, G·m, 60)` at the nominal mass; at 16 steps per inner orbit the lowest harmonic is j ≥ 27 (protocol P7), and they change with the step while the physical guides do not (tested). Guides never move with a mass edit alone: a moved circle would be a new, unvalidated prediction. Windows: please check the overlay by eye (nominal ring, a mass edit, Massless) since the Mac cannot open the viewer window.
