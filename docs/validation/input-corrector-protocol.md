# EXP-038 · Input-only symplectic correction of the ring Wisdom–Holman integrator

Status: **pre-registered** on 2026-12-18 and committed before any confirmatory run. Producer: `research/reviews/gpu-efficiency-001/input-corrector/` (committed with this protocol). CPU f64 only, standalone. No production code, baseline or ADR is changed. ADR-024 stands.

## Background

The corrector study ([report](../../research/reviews/gpu-efficiency-001/correctors/README.md); commits `732da58` frozen, `46bbd3f` post-hoc) found the following.

- The incumbent WH error at 16 steps per inner orbit (spp) comes almost entirely from starting the map from physical coordinates. That start puts each tracer on a shadow orbit whose semimajor axis is off by O(ε Δt²), so its phase drifts linearly. This was found post-hoc: the predicted drift matches the measured drift with correlation 1.000 and slope 1.001.
- Transforming the initial state once with a 5th-order WHFast corrector C₅ (Wisdom, Holman & Touma 1996; Rein & Tamayo 2015) removed most of it. The internal trajectory improved 40×, and the position at 2000 periods improved 280× (post-hoc, 96 tracers, one seed).
- 8 spp failed at 2000 periods (pre-registered P9). 12 spp looked adequate only post-hoc.
- The CPU f64 WH16 Jacobi median of about 1.1e-8 is a truncation floor. It fails A8's CPU clause by itself (corrector study, stage3; EXP-032 unseen seed).
- EXP-035 found WH16's own per-tracer p99 |Δa|/a against an independent Gauss–Radau reference is 2.2–2.5e-5 at 8000 periods, 25% of the A6 per-tracer allowance.

This study tests the input-only correction with confirmatory design: full horizon, the production KDK operator order, new seeds, an independent reference, the f32 initialisation path, live edits, cost and step resonances.

## Question and predictions

The questions:

1. Does a one-time f64 transformation of the initial state remove the incumbent's long-horizon error at 16 spp, with the production KDK kernel unchanged?
2. Does it survive the f32 `polar_init` conversion?
3. Does 12 spp with the transformation match or beat the incumbent through 8000.29 periods?

Affected records: ADR-007, ADR-009, ADR-013, EXP-014 (A6), EXP-016 (A8), EXP-035. ASM-006 is not reopened.

### Configurations

| Series | Map | Initial state | Output (physical times) |
|---|---|---|---|
| **WH16** (control, unchanged) | Production KDK, K(½) D(1) K(½), grid t = kΔt | Physical state | KDK boundary state at kΔt |
| **IN16 / IN12** (input-only) | Production KDK on the grid shifted by −Δt/2. Kicks at (k − ½)Δt. The ephemeris is the exact two-body moon at those times; on the GPU this means TwoBody epoch + Δt/2 | x₀ = P⁻¹C₅(real₀), with P = K(½) then D(½) | Mapping state y = P(x) at kΔt, on a copy |
| **FULL16 / FULL12** | Same runs as IN | Same | C₅⁻¹(y) on a copy (physical coordinates) |
| **IN16-B** (input-only, unshifted) | Production KDK, grid kΔt (production times and ephemeris) | x₀ = K(½)∘D(½)∘C₅(real(−Δt/2)). real(−Δt/2) comes from the hop integrator | KDK boundary state at kΔt (production synchronisation) |
| **WH32** | Production KDK at Δt₁₆/2 | Physical state | Boundary state |
| **WH8** (negative control) | Production KDK at 2Δt₁₆ | Physical state | Boundary state |
| **FULL64 / IN64** | As FULL/IN at Δt₁₆/4 | – | Density reference for S (validated by H11) |

**Matched physical output times.** Outputs are produced at the EXP-035 epochs t = step₁₆·Δt₁₆, with step₁₆ = round(periods·T₀/Δt₁₆). The periods are 500, 1000.37, 2000, 4000.61, 8000 and 8000.29.

- Where an epoch is not on a series' grid (12 spp, and WH8 when step₁₆ is odd), the physical output at the last grid point kΔt ≤ t is advanced by τ = t − kΔt < Δt. This "hop" is RK4 in the planet frame with the exact two-body moon and steps of Δt₁₆/256. Its accuracy is checked by V7.
- Outputs are copies. The internal state is never synchronised in place.

**Internal against physical.** IN is the internal mapping-coordinate state and FULL is the physical-coordinate state of the same trajectory. Physical observables (Jacobi constant, elements, density) are reported for both. A claim about physical accuracy uses FULL. A claim about what an input-only GPU kernel delivers uses IN or IN16-B.

### Fixtures, references and populations

- **Seeds.** Previously studied: 20261217 and 83001737. **Never used before this protocol:** 70707071 and 11235813 (no occurrence in the repository or the reviews when frozen).
- **Reference sample R, 304 tracers per seed.** This is EXP-035's rule applied to each seed's 10⁶-tracer fixture: the A6 subset (96 nearest 3:2, 96 nearest 4:3 and 64 controls, by `cosmos_reference::lanes::subset` with the lane runner's arguments) plus the 48 tracers nearest 2:1. V8 checks that it reproduces EXP-035's sample for seed 20261217.
- **Independent reference.** The Gauss–Radau integrator of EXP-035 (15c47ca), run on R per seed with ε_b = 1e-9. The source is included unchanged. Its uncertainty U is Radau 1e-9 against 1e-10 on every 8th tracer of R.
- **S, 32,768 tracers per seed.** R plus a uniform draw without replacement (partial Fisher–Yates, `cosmos_core::rng::Rng` seed 7) from the remaining fixture tracers. The density and A8 metrics use S, with FULL64 as the reference on S.
- **Edits.** Population R of seeds 20261217 and 70707071, 2000 periods.
  - The scheduled moon G·m sequence is 1e-5 → 4e-5 at 500 periods, → 0 at 1000.37 and → 1e-5 at 1500.
  - Naive edits apply at the first KDK boundary at or after the scheduled time (incumbent semantics). Remap edits apply at the first synchronisation point: P, C₅,old⁻¹, edit, C₅,new, P⁻¹.
  - The reference is Radau 1e-9 in the planet frame with a piecewise two-body moon. It applies each edit at the realised time and restarts its predictor. Its moon ephemeris is shared with WH (TwoBody), which is declared.
  - Checkpoints are at 250, 750, 1250, 1750 and 2000 periods.
- **Zero-moon control.** Moon G·m = 0 from t = 0 for WH16, IN16/FULL16, IN16-B and IN12/FULL12, compared with the exact Kepler orbit.
- **Radial scan.** 8192 circular tracers on a uniform r₀ grid over [0.55, 0.85] with golden-angle phases, run with WH16, IN/FULL16, IN/FULL12, WH12, IN/FULL8 and FULL64 to 8000.29.

## Criteria fixed before the run

Per-tracer errors are taken against the reference at matched times: |Δa|/a, |Δe|, |Δλ| (mean longitude, wrapped) and |Δr|/r₀. Band means ē are taken over each band of R.

- **"A6 vs X":** the original A6 formulas (band means for 3:2, 4:3 and controls within max(5%, 2e-5) of X, and per-tracer p99 |Δa|/a < 1e-4 over the 256 A6 tracers), evaluated against X.
- **A8** is evaluated on S: median and p99 of |ΔC/C| at every epoch, the ratio of medians 8000/1000.37 ≤ 2, and the CPU clause median < 1e-8.

| ID | Prediction | Population | Falsified if |
|---|---|---|---|
| H1 | IN16 p99 \|Δλ\| ≤ 0.1 × WH16 at 8000 and 8000.29 | R, every seed | Ratio > 0.1 anywhere |
| H2 | IN16 p99 \|Δa\|/a ≤ 0.3 × WH16 and ≤ 2e-5 at 8000 and 8000.29 | R, every seed | Either bound violated |
| H3 | FULL16 p99 \|Δa\|/a ≤ 0.05 × WH16 at 8000 and 8000.29. FULL16 band-mean ē within 1e-3 relative of Radau in every band at every epoch | R, every seed | Any violation |
| H4 | IN12: p99 \|Δλ\| ≤ 0.5 × WH16 and p99 \|Δa\|/a ≤ 1.0 × WH16 at 8000 and 8000.29. FULL12: p99 \|Δa\|/a ≤ 0.3 × WH16 | R, every seed | Any violation |
| H5 | WH16/WH32 ratio of median \|Δλ\| and of median \|Δa\|/a in [3, 5] at every epoch where WH32's median exceeds 100 × U. IN16 p99 \|Δλ\| < WH32 p99 \|Δλ\| at 8000.29 | R, every seed | Any violation |
| H6 | WH8 p99 \|Δa\|/a ≥ 3 × WH16 at 8000.29 (negative control). The A6 outcome is recorded without prediction | R, every seed | Ratio < 3 |
| H7 | IN16, FULL16, IN16-B, IN12, FULL12 and WH32 pass "A6 vs WH16" at every epoch | R, every seed | Any failure |
| H8 | WH16, IN16, FULL16, IN16-B, IN12, FULL12 and WH32 pass "A6 vs Radau" at every epoch | R, every seed | Any failure |
| H9 | A8 on S. WH16 maximum median over epochs in [0.8e-8, 1.5e-8], failing the CPU clause on ≥ 3 of 4 seeds. IN16 ≤ 5e-9. FULL16 ≤ 1e-10. IN12 ≤ 1e-8. FULL12 ≤ 1e-9. IN16-B ≥ 0.5 × WH16. The ratio rule holds for every series on every seed | S, every seed | Any violation |
| H10 | Density on S against FULL64 at 8000.29. The fraction of tracers in a different radial bin is ≥ 3× larger for WH16 than for IN16. Lane centres (2:1, 3:2, 4:3, 5:4) match FULL64 exactly for IN16, FULL16, IN12, FULL12 and WH32, with \|Δdepth\| ≤ 0.5 pp. WH16 is within 1 bin and 2 pp | S, every seed | Any violation |
| H11 | FULL64 against Radau: p99 \|Δa\|/a ≤ 1e-8 and p99 \|Δλ\| ≤ 1e-6 at every epoch | R, every seed | Violation: S density and A8 comparisons are then labelled reference-limited, and H10 is not scored |
| H12 | polar_init survival. For Pb (relative to the corrected state) and Pc (relative to the original orbit), RMS Δn_rep ≤ 0.1 × RMS Δn_corr. Round-trip p99 \|Δr\|/r₀ ≤ 1e-7 with the 32-bit clock and ≤ 5e-7 with the kernel's 24-bit angle | S, every seed | Any violation |
| H13 | Edits, at the 2000-period checkpoint. IN16 Remap p99 \|Δλ\| ≤ 0.2 × WH16 Naive. IN16 Naive ≤ 1.0 × WH16 Naive. FULL16 Remap p99 \|Δa\|/a ≤ 0.1 × WH16 Naive. IN12 Remap p99 \|Δλ\| ≤ 0.5 × WH16 Naive. Remap physical jump p99 ≤ 1e-12 r₀. Naive IN16 jump p99 in [1e-10, 1e-6] r₀ at each edit with nonzero ΔG·m. Zero-moon control: every series within 1e-10 r₀ of exact Kepler at 2000 | R, both edit seeds | Any violation |
| H14 | Costs. GPU-weighted break-even horizon of IN12 against WH16 ≤ 2 moon periods, and CPU-measured ≤ 5. IN16 integration cost per period within 2% of WH16 | 4096 tracers, single thread | Any violation |
| H15 | 12-spp resonances. The aliasing condition (j n − m n_m)Δt = 2πk, with j ≤ 25 and \|j − m\| ≤ 2, was computed before the freeze. It gives 27 radii at 12 spp, all with j ≥ 19, between 0.5505 and 0.6104. There are none at 16 spp, and 60 at 8 spp (j ≥ 13, up to 0.70). Tidal harmonic j scales roughly as (r₀/a_m)^j ≲ 0.62¹⁹ ≈ 1e-4. In the radial scan, no IN12 or FULL12 bin at r₀ ≥ 0.57 shows a localised excess (bin p99 \|Δa\|/a > 5× the median of its ±5 neighbours) at 2000 or 8000.29. Bins below 0.57 are reported without prediction | Scan | Any excess at r₀ ≥ 0.57 |
| H16 | IN16-B: p99 \|Δλ\| ≤ 0.2 × WH16 and p99 \|Δa\|/a ≤ 0.3 × WH16 at 8000.29 | R, every seed | Any violation |

**Verification (stop rule).** The `verify` suite runs first.

| ID | Check | Required |
|---|---|---|
| V1 | Production KDK replica against `WhTracers`, 2000 steps | Bitwise equal |
| V2 | Shifted-grid ephemeris (TwoBody epoch + Δt/2 sampled at kΔt) against direct evaluation at (k − ½)Δt | ≤ 1e-15 |
| V3 | IN16 output (shifted KDK, P-synchronised) against DKD from C₅(real₀) | ≤ 1e-12 r₀ |
| V4 | C₅⁻¹∘C₅ round trip | ≤ 1e-14 r₀ |
| V5 | Copy semantics: 2 outputs against 1 output | Bitwise equal |
| V6 | IN16-B against IN16 | Reported only |
| V7 | Hop forward and back | ≤ 1e-12 r₀ |
| V8 | Sample and epochs | Equal to EXP-035 |

If V1, V3, V5 or V8 fails, stop. The cause is diagnosed and reported, and any rerun is a deviation recorded under this ID.

**Decision rule for a GPU proposal.** If H1, H2, H8 (for IN16) and H12 all hold, a GPU experiment is proposed that combines the input corrector with X-D+X-E. It is proposed only; nothing is integrated. Otherwise, a corrected CPU reference may be proposed for A6/A8 successors without any GPU change.

**Handling.**

- Non-finite states or Kepler failures are counted and reported. A series with failures fails every prediction that involves it.
- The reported quantile is the ⌈n·p⌉-th smallest value.
- Nothing is rerun with changed settings under this ID.
- Post-hoc analyses are labelled.
- Partial results are kept if a suite cannot finish.

## Reproduction and reporting

```
cd research/reviews/gpu-efficiency-001/input-corrector
CARGO_TARGET_DIR=<outside the repository> cargo build --release --offline
<bin> verify --out research/archive/EXP-038/verify --threads 8
<bin> main   --out research/archive/EXP-038/main   --threads 8
<bin> polar  --out research/archive/EXP-038/polar  --threads 8
<bin> edits  --out research/archive/EXP-038/edits  --threads 8 --seeds 20261217,70707071
<bin> scan   --out research/archive/EXP-038/scan   --threads 8
<bin> costs  --out research/archive/EXP-038/costs  --threads 1
```

- Windows desktop, Ryzen 7 9700X, release build, Rust 1.100.1.
- 8 threads, because another session runs idle-priority CPU work on up to 8 of 16.
- Timings are indicative: operator counts and GPU-weighted costs are primary, and CPU times are reported with that caveat.
- Each output file records HEAD and whether the producer directory was clean.
- Estimated cost: about 6 thread-hours, under 1.5 h wall.

Results, deviations and the decision go into `research/archive/EXP-038/RESULTS.md`. The EXP-038 record is updated in a separate commit.
