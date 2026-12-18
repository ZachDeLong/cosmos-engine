# Region-split reconstruction · pre-registered protocol

**Status: FROZEN 2026-12-18** before any sealed case was run. Hashes are in [FREEZE.txt](FREEZE.txt). Everything in [DESIGN.md](DESIGN.md) up to the freeze is exploratory and was used to design this protocol.

## Question

Can a ring of tracers be represented, to a declared per-tracer accuracy, by integrating only (a) every tracer inside declared resonance bands, (b) a fixed grid of node trajectories and (c) a sparse set of probes, with every other tracer reconstructed from its own closed-form forced/free model plus corrections interpolated from the nodes?

## Method under test (v2e)

- **Model.** Free Kepler ellipse advanced with rates that include the axisymmetric part of the moon's field, plus the linear forced response at the guiding radius and current synodic angle (128 harmonics from a direct Fourier transform of the exact perturbation).
- **Corrections.** Each node is refitted at every checkpoint and stores the correction to its free elements (δa, δk, δh, δλ). Fields are upsampled 8× in angle by trigonometric interpolation and read with a 4 × 4 cubic stencil over labels.
- **Bands declared up front.** A radial node is flagged if it lies within relative distance c₁·(μ/10⁻⁵)^(2/3) of a first-order resonance j:(j−1), or c₂·(μ/10⁻⁵)^(2/3) of a second-order resonance p:(p−2), or if the model's label-to-guiding-centre distortion exceeds 0.1, or if its model fit fails. A radial cell is direct if any of the four nodes in its stencil is flagged. Bands are recomputed at every mass edit and flags never clear.
- **Online fallback.** Four independent probe trajectories per radial cell. A cell is flagged when a probe in it or in an adjacent cell exceeds the trigger (a fraction of tolerance), or when a stencil node's refit fails.
- **Hand-over without replay.** A tracer in a newly flagged cell starts being integrated from its reconstructed state, with its speed rescaled to its own Jacobi constant. At an edit every bulk tracer is refitted from its (pinned) reconstructed state and its Jacobi constant is chained, with only the O(Δμ) change evaluated at the reconstructed state.
- **Integrator.** Fourth-order composition of Wisdom–Holman steps, 128 macro-steps per period, f64, for every integrated trajectory.

## Error norm and tolerance

For a tracer with initial radius r₀ and circular rate n₀, comparing hybrid state to direct integration of the same initial condition:

err = max( |Δr|/r₀, |Δθ|, |Δṙ|/(r₀n₀), |Δθ̇|/n₀ )

**Tolerance: 2.5 × 10⁻⁴**, a quarter of the requirement's 10⁻³ position bound. Along-track (phase) error is held to the same bound as radial error.

## Tracer classes reported separately

- **bulk**: reconstructed.
- **direct**: integrated from t = 0. Identical to the reference by construction, so its error is zero and it is excluded from accuracy percentiles but counted in the cost.
- **promoted**: handed over after t = 0. A degraded class with its own criterion.

## Acceptance criteria

Evaluated at every checkpoint (5, 10, 15.37, 25, 40.61, 60, 100, 150.37, 250, 400.61, 600, 1000, 1500.37, 2000, … periods) on an audit set that no decision ever sees.

| Id | Criterion | Bound |
|---|---|---|
| C1 | Bulk tracers over tolerance | none (strict). Reported also as a fraction. A case with ≤ 0.1 % over tolerance and bulk max ≤ 10⁻³ is recorded as "gate pass, strict fail". |
| C2 | Bulk RMS position error over RMS moon-induced displacement at 10 periods | ≤ 1 % (the requirement), and the same for velocity |
| C3 | Bulk p99 of \|Δa\|/a | ≤ 10⁻⁵, max ≤ 10⁻⁴ |
| C4 | Bulk p99 of \|Δe\| | ≤ 2 × 10⁻⁵ (A6's absolute band) |
| C5 | Promoted class | ≤ 2 % of all tracers at the final checkpoint, and promoted p99 error ≤ 10⁻³ |
| C6 | Whole ensemble (all classes) | p99 ≤ tolerance and max ≤ 10⁻³ |
| C7 | Economy | direct + promoted fraction at the final checkpoint within the per-case bound below |
| C8 | Density and lanes (V6 only) | tracers in a different 0.001-wide radial bin ≤ 0.5 %; lane minimum in the same bin and depth within 0.5 percentage points for 2:1, 3:2, 4:3; eccentricity profile relative RMS difference ≤ 0.5 % |

A case **passes** if C1–C7 (and C8 where it applies) all hold at every checkpoint. Failures are reported as they are. No threshold is changed after the runs.

## Cases

All use the frozen configuration. Audit 16,384 area-uniform labels unless stated.

| Id | Seed | Setting | Horizon | Economy bound (C7) | Prediction |
|---|---|---|---|---|---|
| V1 | 777001 | μ = 10⁻⁵, ring 0.55–0.85 | 2000 | ≤ 32 % | **pass** |
| V1L | 777001 | as V1, audit 4,096 | 8000 | ≤ 40 % | C1–C4 hold; C5 at risk as higher-order resonances emerge. No tuning run went past 1000 periods. |
| V2 | 777002 | μ = 3 × 10⁻⁵ | 1000 | ≤ 65 % | **pass**; direct fraction about twice V1's (bands scale as μ^(2/3)) |
| V3 | 777003 | μ = 3 × 10⁻⁴ | 300 | none | **uneconomical**: ≥ 90 % direct. Accuracy holds only because almost nothing is reconstructed. |
| V4 | 777004 | μ = 10⁻⁵, ring 0.60–0.90 | 1000 | ≤ 55 % | **pass** with a larger direct fraction (5:4, 6:5 and more second-order resonances) |
| V5 | 777005 | μ: 10⁻⁵ → 4 × 10⁻⁵ at 150.37 → 1.5 × 10⁻⁵ at 420.61 | 800 | none | **fail**. Clean before the first edit. Within 100 periods after it the direct fraction exceeds 70 %, C5 fails, and some bulk tracers exceed tolerance between checkpoints (C1). The fraction does not fall after the decrease. Prediction changed from "pass" after tuning run S1. |
| V6 | 777006 | μ = 10⁻⁵, 200,000 audit tracers, density output | 2000 | as V1 | **pass** C8 |
| V7 | 777007 | warm ring, Rayleigh eccentricity dispersion 10⁻³ | 400 | none | **fail** C2 (several percent of signal at ten periods) and C5 (most of the ring promoted). The model ignores the product of free eccentricity and forcing. |

### Comparators, on the same audit labels

- Direct integration of every tracer: the reference. Cost 100 %.
- EXP-018 field (circular-reference displacement, 129 × 64, 4 × 4 cubic): re-implemented and checked against EXP-018/019's published numbers in X00. Reported in V1, V2, V4.
- EXP-021's dense control (the same field at 1,025 × 128, the configuration its adaptive controllers converge to): reported in a dedicated run on V1's labels to 400 periods. EXP-026/027's published figures (p99 0.026–0.091 %, worst 0.5–2.6 % through 125 periods) are quoted, not rerun, because their scripts write inside the shared archive.

### Additional pre-registered tests

| Id | Test | Prediction |
|---|---|---|
| N1 | At the end of V5, refit every direct tracer from its exact state and follow the model alone for 50 periods (hand-back) | **rejected**: p99 error exceeds tolerance within 25 periods. Regions are one-way. |
| N2 | V1's configuration with `pin=0` to 400 periods | promoted p99 error at least 10× worse than with pinning |
| G2 | V1's labels with every trajectory on second-order WH at 40 steps per period (the production kernel's resolution) to 400 periods | bulk error rises but stays within tolerance; if it does not, reconstruction needs a corrected integrator |
| R | Resolution sweep on the tuning seed (exploratory, not sealed): 129 × 32, 257 × 32, 257 × 64, 513 × 64, 1,025 × 64 at 400 periods | bulk error set by the saturated second-order response, so nearly independent of grid beyond 257 radii |

## What is not claimed

One moon on a circle. Planar. Cold initial sheet (except V7). CPU f64 only: no GPU measurement of any kind. GPU costs in the report are modelled and labelled so. The Jacobi pin exists only for the circular restricted problem.

## Compute

Standalone crate, idle process priority, at most 8 of 16 threads. EXP-032 was recorded complete in the project note before any run longer than three minutes was started.

---

## Frozen configuration

Common flags: `grid=513x64 trig=0.2 c1=0.0125 c2=0.0025 tol=2.5e-4 nu=0.1 ppc=4 steps=128 pin=1 rem=elem ups=8 threads=8`, probe seed = label seed + 1000.

| Case | Command after `region-split case` plus the common flags |
|---|---|
| V1 | `label=V1 seed=777001 pseed=778001 T=2000 audit=16384 strides=4x1` |
| V1L | `label=V1L seed=777001 pseed=778001 T=8000.29 audit=4096` |
| V2 | `label=V2 seed=777002 pseed=778002 mu=3e-5 T=1000 audit=16384 strides=4x1` |
| V3 | `label=V3 seed=777003 pseed=778003 mu=3e-4 T=300 audit=16384` |
| V4 | `label=V4 seed=777004 pseed=778004 ring=0.60,0.90 T=1000 audit=16384 strides=4x1` |
| V5 | `label=V5 seed=777005 pseed=778005 edits=150.37:4e-5,420.61:1.5e-5 T=800 audit=16384 demote=1` |
| V6 | `label=V6 seed=777006 pseed=778006 T=2000 audit=200000 dens=1` |
| V7 | `label=V7 seed=777007 pseed=778007 sigma_e=1e-3 T=400 audit=16384` |
| Dense comparator | `label=VD seed=777001 pseed=778001 grid=1025x128 T=400.61 audit=16384 strides=1x1,8x2` (the common `grid` flag is replaced) |
| N2 | `label=N2 seed=777001 pseed=778001 T=400.61 audit=16384 pin=0` |
| G2 | `label=G2 seed=777001 pseed=778001 T=400.61 audit=16384 order=2 steps=40 nodesteps=40` |

Predicted comparator outcomes: the EXP-018 field at 129 × 64 exceeds p99 = 10⁻³ over all tracers by 25 periods; the dense 1,025 × 128 field exceeds it between 100 and 250 periods.

A sealed case is run once. If a run crashes for a reason unrelated to the method, the fix is recorded here as a deviation and the case rerun in full. No constant is changed.

## Deviations

None at freeze.
