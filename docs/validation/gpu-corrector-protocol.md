# EXP-041 · GPU X-D+X-E with the production-grid input corrector (G-B)

Status: **pre-registered** 2026-12-18, committed before any confirmatory run. Approved by Zach after EXP-038 (`a59e65b`) and the proposal (`7d3c29b`). Producer: `research/reviews/gpu-efficiency-001/gpu-corrector/`, committed with this protocol. ADR-024 and every production default are unchanged; no engine crate is modified. Integration requires a separate architectural review.

## Question

Does the one-time f64 input corrector G-B, run on the CPU before the existing `x_init`/`polar_init` with the kernel, grid, ephemeris and outputs unchanged, reduce the GPU's error against an independent reference when combined with the X-D+X-E candidate kernel? What does it cost?

**G-B (exactly EXP-038 IN16-B).** Starting from each tracer's physical planet-centred state at t = 0:

1. real(−Δt/2) by RK4 in the planet frame (exact two-body moon, steps of Δt₁₆/256);
2. C₅ (WHFast coefficients, `correctors/src/sim.rs`, `732da58`) applied with the moon at −Δt/2;
3. D(½) then K(½), giving the KDK boundary state at t = 0.

The result goes to `RingSim::new_x(.., XCfg "X-D+X-E")`, or to `RingSim::new` for the production kernel. Outputs are the drawable boundary states at kΔt, the production convention.

## Configurations (GPU, 10⁶ tracers, one per seed)

| Series | Kernel | Initial state | spp | Role |
|---|---|---|---:|---|
| WP16 | frozen `wh_polar` | physical | 16 | production control (original failures preserved) |
| XDE16 | X-D+X-E | physical | 16 | comparator |
| **XDE16-GB** | X-D+X-E | G-B | 16 | **primary candidate** |
| WP16-GB | frozen `wh_polar` | G-B | 16 | control separating the two improvements |
| XDE12-GB | X-D+X-E | G-B (12-spp Δt) | 12 | **experimental**, not gating (EXP-038 H15: unexplained localised excesses near the inner edge) |

**Epochs.** The EXP-035 epochs t = step₁₆·Δt₁₆ at 500, 1000.37, 2000, 4000.61, 8000 and 8000.29 periods. The 16-spp series output exactly there. XDE12-GB outputs at the last 12-spp grid point, and its tracked tracers are advanced to t on the CPU with the EXP-038 hop. Its A8 Jacobi constants are evaluated at the grid time, where they are invariant.

**Seeds.** 20261217, 83001737, 70707071 and 11235813 (EXP-038), plus 90210417 (EXP-032's unseen seed).

**Populations.**

- R (304 per seed): the A6 subset (256) plus the 2:1 supplement, by EXP-035's rule. The same slots are tracked in every GPU run, so corrected and uncorrected trajectories are compared on identical tracers.
- All 10⁶ tracers for A8 and G7.

**References.**

- Gauss–Radau ε_b 1e-9 on R (EXP-035 code, unchanged).
- CPU f64 WH16, the frozen A6/A8 reference.
- CPU f64 FULL16 (EXP-038 16-A FULL).

## Criteria fixed before the run

G1–G6 are those of the proposal (`7d3c29b`), unchanged, with operational details filled in. All original thresholds are unchanged.

- **A6:** band means of 3:2, 4:3 and controls within max(5%, 2e-5), and per-tracer p99 |Δa|/a < 1e-4, over the 256-tracer subset, at every epoch.
- **A8 GPU clauses:** median |ΔC/C| < 1e-6 and p99 < 1e-5 over all 10⁶ tracers at every epoch, and median at 8000 ≤ 2 × median at 1000.37. C is measured from the exact physical initial state.
- **A8 CPU clause:** the CPU reference's subset median < 1e-8 at every epoch.

| ID | Prediction | Population | Falsified if |
|---|---|---|---|
| G1 | XDE16-GB p99 \|Δλ\| against Radau at 8000.29 ≤ 0.5 × XDE16 | R, every seed | ratio > 0.5 on any seed |
| G2 | XDE16-GB median \|Δλ\| against Radau at 8000.29 ≤ 0.2 × XDE16 | R, every seed | ratio > 0.2 on any seed |
| G3 | XDE16-GB passes A6 against CPU WH16 (as frozen), A6 against CPU FULL16, and the A8 GPU clauses at every epoch | every seed | any failure |
| G4 | The A8 CPU clause passes with CPU FULL16 as the reference. CPU WH16 is reported without prediction (EXP-032: seed 20261217 passes, 90210417 fails at 1.04e-8). ADR-024 is not reinterpreted | every seed | FULL16 median ≥ 1e-8 at any epoch |
| G5 | Steady-state per-step time of XDE16-GB within ±2% of XDE16 | timing suite | outside ±2% |
| G6 (experimental, reported, not gating) | XDE12-GB p99 \|Δλ\| at 8000.29 ≤ 1.0 × XDE16, at ≤ 0.8 × XDE16's device time per moon period. Localised excesses in the r₀ < 0.62 alias band are reported explicitly (scan) | R, every seed; scan | either bound violated, recorded |
| G7 | G-B survives `x_init` (X-D+X-E). On all 10⁶ tracers per seed: round-trip p99 \|Δr\|/r₀ ≤ 1e-7 (32-bit clock) and ≤ 5e-7 (24-bit kernel angle); RMS Δn_rep ≤ 0.1 × RMS Δn_corr, where Δn_corr = n(G-B state)/n(physical) − 1. The GPU's zero-step drawable output on R matches the intended G-B state with p99 \|Δr\|/r₀ ≤ 8e-7 (hardware sin/cos plus the 24-bit angle) | every seed | any bound violated |
| G8 | End-to-end initialisation latency at 10⁶ tracers, 16 threads, minimum of 3. The G-B transform alone is ≤ 1.0 s. G-B adds ≤ 1.5 s to `RingSim::new_x` (transform, scenario, `x_init`, upload, zero-step dispatch, sync) | timing suite, seed 20261217 | any bound violated |
| G9 | Reported separately, no prediction: steady-state ns per tracer-step and device ms per moon period for every series; initialisation components (WhTracers setup, transform on 16 threads and on 1 thread, `new_x`, end to end); break-even horizon. 16 spp is expected to have none, because it saves no per-period work. 12 spp is reported as experimental | timing | – |

**Verification (stop rule).**

| ID | Check | Required |
|---|---|---|
| V1 | WP16, seed 20261217: per-tracer p99 \|Δa\|/a against CPU WH16 (256 subset) reproduces `baselines/phase2b-lanes.json` | within 1% at every epoch |
| V2 | XDE16, seed 20261217: the same quantity reproduces `research/archive/EXP-032/rerun/phase2b-lanes.json` | within 1% at every epoch |
| V3 | The G-B transform, followed by CPU WH16 to 500 periods, equals EXP-038's CPU IN16-B | bitwise |

If V1, V2 or V3 fails, stop. The cause is diagnosed, and any rerun is recorded as a deviation.

**Recommendation rule for the architectural review.**

- If G1, G3, G5 and G7 hold, G-B with X-D+X-E at 16 spp is recommended for architectural review as an opt-in mode.
- If G2 also holds, the recommendation is strengthened.
- If G1 or G3 fails, G-B is recommended only for CPU references.
- 12 spp is not recommended in any case until H15/G6's localised excesses are explained.
- No integration happens under this ID.

**Handling.** Same as EXP-038:

- Non-finite outputs and Newton failures are reported, and a series with any fails every prediction that involves it.
- The quantile is the ⌈n·p⌉-th value.
- No reruns with changed settings under this ID.
- Post-hoc work is labelled.

## Development data seen before this freeze

Seed 7 only, 2 epochs, all 5 series, 10⁶ tracers. At 1000.37 periods:

| Series | p99 \|Δλ\| | median \|Δλ\| |
|---|---:|---:|
| XDE16 | 5.1e-3 | 4.5e-4 |
| XDE16-GB | 6.2e-4 | 3.4e-4 |
| WP16 | 1.3e-2 | 2.9e-3 |
| WP16-GB | 1.2e-2 | 3.0e-3 |
| XDE12-GB | 5.1e-4 | 2.4e-4 |

- G7 values on seed 7: round trip 4.8e-8 and 3.7e-7, Δn ratio 0.005, zero-step p99 5.6e-7.
- G1, G2 and G6 were written in `7d3c29b`, before these data. G7's zero-step bound (8e-7) and G8's bounds were set after seeing them. The G8 bounds rest on EXP-038's CPU timings, and no 10⁶-tracer timing was run.
- The seed-7 median ratio (0.76) suggests G2 may fail. G2 is kept as written.

## Reproduction

```
cd research/reviews/gpu-efficiency-001/gpu-corrector
CARGO_TARGET_DIR=<outside the repository> cargo build --release --offline
<bin> verify --out research/archive/EXP-041/verify --threads 16
<bin> main   --out research/archive/EXP-041/main   --threads 16
<bin> scan   --out research/archive/EXP-041/scan   --threads 16
<bin> timing --out research/archive/EXP-041/timing --threads 16
```

- **Hardware.** RTX 5060 Ti, Vulkan, driver 621.47, Ryzen 7 9700X.
- **GPU access.** Coordinated with EXP-040: its Part P and frame-budget benchmarks wait until this run ends, and its CPU run had finished at the start. nvidia-smi is recorded in every output header. Timing runs last and checks the GPU is idle at start and end.
- **Estimated cost.** About 40–60 min.
- **Reporting.** Results, deviations and the recommendation go in `research/archive/EXP-041/RESULTS.md`.
