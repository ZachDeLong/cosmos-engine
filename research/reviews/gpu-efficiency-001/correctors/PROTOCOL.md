# Corrector study: pre-registered protocol

**Status:** frozen before any confirmatory run. The SHA-256 of this file, and the time it was computed, are in [prereg.txt](prereg.txt). Every results file prints a fingerprint of this file. Per instruction nothing is committed. Ordering is therefore evidenced by the hash and timestamps, not by Git.

**Date:** 2026-12-18 · **Author:** Claude Opus 5.5 (GPU efficiency review 001) · **Engine HEAD at freeze:** `ecf6d15`. EXP-032 results were committed there, so the FP32 measurements have finished and this study's CPU runs no longer compete with them.

## 1. Question

Can a corrected or processed Wisdom–Holman integrator either:

- reach the incumbent's accuracy with fewer steps, or
- give meaningfully better accuracy at the incumbent's 16 steps per inner orbit,

for little extra GPU work? Throughout, improvements in **reported physical coordinates** are kept separate from improvements in the **internal trajectory**.

## 2. Model and expected error structure (derivation, not measured)

- **Hamiltonian.** In the planet frame the tracer Hamiltonian is H = A + εB, with ε = m_moon/M = 10⁻⁵.
  - A is the Kepler motion about the planet. In extended phase space it also advances time.
  - εB is the moon's direct and indirect potential at the current time.
- **The incumbent.** It is the KDK map N = K(½) D(1) K(½). It is conjugate to the DKD map M = D(½) K(1) D(½) via N^n = P⁻¹ M^n P, where P = K(½) then D(½). So both maps have the same long-term dynamics, and they differ only in where their outputs sit.
- **Shadow Hamiltonian.** M's shadow Hamiltonian is H + ε dt² (c₁ {A,{A,B}}) + ε² dt² (c₂ {B,{B,A}}) + O(ε dt⁴) (Rein, Tamayo & Brown 2019, eq. 16).
  - Every O(ε) error term is an image of ad_A (Wisdom, Holman & Touma 1996).
  - A near-identity symplectic map C removes them to any order p: C⁻¹ M C = exp(dt(H + O(ε dt^{p+1}) + O(ε² dt²))).
- **Consequences for this problem**, where ε² dt² ≈ 10⁻¹⁰ dt²:
  1. Uncorrected WH is conjugate to a flow accurate to O(ε² dt²). Its *internal* trajectory therefore has nearly exact long-term dynamics: frequencies, resonance locations and invariants. Its *coordinates* carry an O(ε dt²) near-identity distortion. The measured moon-effect error (∝ dt², 0.67% at 16) should be this distortion.
  2. Applying C to the initial state and C⁻¹ to a copy at each output should remove the distortion at no per-step cost.
  3. Applying only C⁻¹ at output, without the initial C, leaves an O(ε dt²) free oscillation and should help little.
  4. The corrector does not change the internal trajectory. Internal-state metrics should match WH-DKD started from C(real₀).
  5. Higher-order splittings (SABA_n) cut the O(ε) error to ε dt^{2n} but cost n drifts per step. Because a corrector removes all O(ε) terms for free, SABA should not beat corrected WH at matched cost when ε ≪ 1.
  6. Edits change B, so C changes. Keeping the internal state across an edit (incumbent semantics) mismatches the old and new correctors by O(Δε dt²). Remapping (C_old⁻¹, edit, C_new) should not.
  7. **Jacobi.** The internal WH state conserves a modified Jacobi constant. The plain Jacobi constant evaluated on it oscillates at O(ε dt²) relative amplitude. **The CPU f64 WH Jacobi median of about 1e-8 (EXP-032: 1.12e-8 at 8000 periods on S, 1.04e-8 at 2000 on the unseen seed) is predicted to be this truncation floor.** Corrected output should lower it.

## 3. Methods

| Label | Map | Output |
|---|---|---|
| WH (KDK replica) | Incumbent KDK. Must equal cosmos-reference WH bit for bit, asserted in every run | Internal state |
| WH-DKD | DKD | Internal state |
| WHCp, p ∈ {3, 5, 7, 11} | DKD from C_p(real₀) | C_p⁻¹ of a copy |
| WHC5 output only | DKD from real₀ | C₅⁻¹ of a copy |
| WHC5 internal | As WHC5 | Internal mapping state |
| WHC5 on KDK grid | Incumbent KDK started from P⁻¹ C₅(real₀) on a grid shifted by −dt/2 | C₅⁻¹ P of a copy (the GPU-compatible form) |
| SABA2, SABA3, SABA4 | Laskar & Robutel: kicks at Gauss–Legendre nodes | Synchronised state |

Corrector coefficients are those of WHFast (REBOUND `integrator_whfast.c`). Sign convention: C(+1) maps real to mapping coordinates. It was checked during development by the sign-flip control in [results/smoke.md](results/smoke.md).

## 4. Fixtures and references

| Suite | Tracers | Seeds | Duration | Reference | Outputs |
|---|---|---|---|---|---|
| stage1 | 1024 (`ring_fixture`) | 20261217, 83001737, **51515151 (held out, never run before this freeze)** | 10 moon periods | Full-state RK4 at 2048 spp. Floor = RK4 2048 against 4096 | Every moon period |
| edits | 1024 | 20261217, 51515151 | 10 periods. G·m 1e-5 → 4e-5 at the period-5 output, positions and velocities continuous | Full-state RK4 with the same instantaneous edit, 2048 (floor 4096) | Errors over outputs 6–10 |
| outputs | 1024 | 20261217 | 10 periods | – | – |
| stage2 | 96: 32 each in 2:1 [0.62, 0.645), control [0.69, 0.71), 3:2 [0.755, 0.772), first 32 by index from `ring_fixture(16384, 20261217)` | 20261217 | 2000 moon periods | Restricted RK4 at 2048 spp (independent of the split). Floor = 2048 against 4096 on 16 tracers. Secondary: WHC11 at 64 | Every 250 periods |
| stage3 | 4096 (`ring_fixture`) | 20261217, 90210417 | 2000 periods | Initial Jacobi constant (exact f64 initial state) | 1000 and 2000 periods |

Steps per inner orbit (spp) in stage1: 4, 6, 8, 12, 16, 24, 32. The no-moon control for the moon-effect metric is the exact Kepler flow, which every method reproduces.

## 5. Metrics

All metrics are computed in `src/main.rs` (`extra`). Each is the worst over outputs unless stated.

- **Moon effect.** RMS over tracers of |(method − control) − (reference − reference control)|, divided by the RMS reference displacement. This is the Phase 1 definition. Both position and velocity are reported.
- **Position and velocity.** p99 of |Δr|/r₀ and of |Δv|/v_c.
- **Elements.** p99 of |Δa|/a and |Δe| (osculating about the planet). Band-mean ē relative error: the 2:1 band in stage1, all three bands in stage2.
- **Jacobi.** Median and p99 of |ΔC/C| against the exact initial state, at the final output (stage1 and stage2) and at 1000 and 2000 periods (stage3). Not reported for edit runs, where the invariant does not exist.
- **Cost.** Drift-weighted cost in incumbent-step units: W_D = 0.87 per drift, W_K = 0.13 per kick. These weights are measured GPU shares (evidence.md §2.1, [M]). Per moon period = steps × per-step cost + outputs × merged output-sequence cost ([results/costs.md](results/costs.md)). Development figures: WH 1 per step. WHC3 output 3.87 (4.00 from the KDK state), WHC5 output 7.87 (8.00), WHC11 output 19.87. SABA_n n per step. Remap at an edit: 7.74 for C3, 15.74 for C5. Mean Newton iterations per drift are reported. GPU transcendental counts follow from drift and kick counts (about 18 MUFU per drift and 6 per kick; evidence.md §3, [H]).
- **Resolution.** A comparison is *unresolved* when the reference floor exceeds 0.3× the method's error. It then counts neither as a pass nor as a fail.

## 6. Development data seen before this freeze

Seed 7, 64 tracers, 2 periods, against RK4 at 1024 spp ([results/smoke.md](results/smoke.md)).

| Check | Result |
|---|---|
| KDK replica | Bitwise identical to the incumbent |
| C∘C⁻¹ | Identity within 1.2e-15 |
| Restricted RK4 against full RK4 | 4e-13 |
| Moon effect at 8 / 16 / 32 spp: WH | 2.7e-2 / 6.7e-3 / 1.7e-3 |
| Same: WH-DKD | 1.35e-2 / 3.3e-3 / 8.5e-4 |
| Same: WHC3 | 2.3e-3 / 7.0e-5 / 4.7e-6 |
| Same: WHC5 | 2.1e-3 / 1.2e-5 / 9.1e-7 |
| Same: SABA2 | 5.0e-4 / 6.8e-6 / 4.8e-7 |
| Sign-flipped corrector | Equals WH |
| WHC5 on KDK grid | Equals WHC5 |

The predictions below were set with this in view. The 2-period window, seed and size differ from every confirmatory suite.

## 7. Predictions and decision criteria

Each prediction states its falsifier. "All seeds" means all seeds of that suite.

| ID | Prediction | Falsified if |
|---|---|---|
| **P1** Fixed step | At 16 spp the moon-effect error is ≥ 20× lower than WH (KDK) for WHC3 and ≥ 50× lower for WHC5, on all seeds. A rival prediction from review independent-001 is ~10×, recorded for scoring | Either ratio is below its bound on any seed |
| **P2** Fewer steps | WHC5 passes both Phase 1 gates (p99 position < 1e-3 r₀ and moon effect < 1%) at 8 spp on all seeds, with moon effect ≤ 0.5%. A rival prediction from independent-001 is that correctors "buy accuracy at 16 steps, not permission to go to 8", recorded for scoring. No prediction at 6 spp. Predicted to fail the moon gate at 4 spp | WHC5 fails either gate at 8 on any seed |
| **P3** Work | With one output per moon period, the cheapest configuration passing both gates on all seeds costs ≤ 0.6× WH at 16 spp (drift-weighted per moon period) | Cost ratio > 0.6 |
| **P4** Output only | WHC5 output only (no initial C) at 16 spp improves the moon effect over WH-DKD by < 3× | Improvement ≥ 3× |
| **P5** Internal | WHC5 internal at 16 spp has moon-effect error within [0.5, 2]× WH-DKD's | Outside the range |
| **P6** Splitting | At every matched cost per period in the stage1 sweep (SABA_n at spp s against WHC5 at n·s), WHC5 has the lower moon-effect error, once both are resolved | Any resolved matched pair where SABA is lower |
| **P7** Jacobi, 10 periods | Final median |ΔC/C| at 16 spp: WHC5 ≤ 0.1× WH (KDK) on all seeds | Ratio > 0.1 |
| **P8** Edits | After the edit, WHC5 Remap ≤ 0.2× and WHC5 Naive ≥ 0.3× of WH (KDK) Naive moon-effect error, at 8 and 16 spp, on both seeds | Either bound violated |
| **P9** 2000 periods | WHC5 at 8 spp: band-mean ē error ≤ 1% in each band and ≤ WH-16's, and p99 |Δa|/a ≤ 0.5× WH-16's. WHC5 internal at 8 spp: no better than WH at 8 on p99 |Δa|/a (ratio ≥ 0.5) | Any bound violated (unresolved excluded) |
| **P10** Output semantics | Copy semantics give bitwise-identical internal states for 10 against 1 output. In-place synchronisation every step stays within 1e-12 r₀ in f64, but deviates by ≥ 1e-7 r₀ when the real state passes through f32 | Any of the three fails |
| **P11** GPU form | WHC5 on the KDK grid matches WHC5 (DKD) moon effect within 1% relative at 8, 16 and 32 spp on all stage1 seeds | Larger difference |
| **P12** A8 CPU floor | WH at 16 spp has median |ΔC/C| in [5e-9, 2e-8] at 2000 periods on both seeds, with no growth beyond 1.5× from 1000 to 2000. WHC5 at 16 spp (reported) is ≤ 1e-9 on both seeds. WHC5 internal at 16 spp is within [0.5, 2]× WH-16 | Any bound violated |

**Decision rules.**

- "Equivalent accuracy with fewer steps" is supported if P2 and P3 hold.
- "Meaningfully better accuracy at the existing timestep" is supported if P1 holds.
- "The CPU A8 clause failure is a truncation artefact that correction removes" is supported if P12 holds.

Failures are reported as measured. Nothing is re-run with changed settings under the same IDs. Any further analysis is labelled post-hoc.

## 8. Scope limits declared in advance

- CPU f64 only. No f32 or GPU arithmetic, apart from the f32 rounding probe in P10. The interaction with GPU f32 error is argued from EXP-032 data and not measured here.
- One planar circular-moon fixture. There are no encounters, and the corrector is not tested near the moon's Hill sphere.
- The edit test uses one edit size and time.
- Stage 2 uses 96 band-selected tracers and one seed. It is a sensitivity test, not a lane-statistics test.
- Cost weights come from one GPU, one kernel and one measurement.

## 9. Execution

`cargo run --release --offline -- {stage1|edits|outputs|stage2|stage3}` from this directory. Single-threaded, with the build directory outside the repository. Estimated total under 10 minutes of one CPU core.
