# EXP-038 results: input-only symplectic correction through 8000.29 periods

[Protocol](../../../docs/validation/input-corrector-protocol.md) (frozen in `e3cf17e`) · [Scored evaluation](evaluation.md) · [Deviation D1](deviation-v3/README.md) · Producer `research/reviews/gpu-efficiency-001/input-corrector`

**Outcome: mixed.**

- **Passed:** H1–H8, H12, H14 and H16.
- **Failed:** H9, H11, H13 and H15.
- **Not scored:** H10. H11 failed, so under the protocol's rule the density comparison was not scored and the S density and A8 comparisons are labelled reference-limited.
- **Decision rule met.** The rule required H1, H2, H8 and H12 to hold, and they do, so the conditional GPU proposal follows in [GPU-PROPOSAL.md](../../reviews/gpu-efficiency-001/input-corrector/GPU-PROPOSAL.md).
- Nothing was integrated into production. ADR-024 is unchanged.

## Execution

- **Binary.** All suites ran from one binary, built from the producer at `38f4905`: the protocol commit plus the deviation D2 fix.
- **Machine.** Windows desktop, Ryzen 7 9700X, Rust 1.100.1 release, 8 threads; the cost suite ran on 1 thread.
- **Timing.**
  - main took 80 min wall, edits 2 min and scan 3.6 min.
  - polar took 1.4 s; costs took 38 s on one thread.
  - Radau references took 78–83 s per seed.
- **HEAD drift.** Other sessions committed during the run, so the recorded HEAD varies between suites (`38f4905` … `bd7cd7a`). The producer directory was clean in every output, and the binary was not rebuilt.
- **CPU contention.** Other sessions ran CPU work at the same time, including EXP-040's controlled-load run and the independent-001 periodic-orbit runs. CPU times are therefore indicative only. The protocol already made operator counts and GPU-weighted costs primary.
- **Evaluator.** Scoring is by [evaluate.py](evaluate.py), written after the run. It applies the frozen thresholds unchanged, and its operationalisations are listed under D3.

## Verification

From [verify-38f4905/verify.md](verify-38f4905/verify.md), identical to the first run in [verify/](verify/verify.md):

| Check | Result | Threshold | Verdict |
|---|---|---|---|
| V1 KDK replica against `WhTracers`, 2000 steps | Bitwise | Bitwise | pass |
| V2 shifted-grid ephemeris | 3.64e-12 | 1e-15 | **fail** (D1: rounding of t ≈ 3×10⁴) |
| V3 shifted KDK + P against DKD from C₅ | 1.03e-9 at 500, 2.80e-9 at 1000.37 | 1e-12 | **fail** (D1: f64 roundoff floor, see below) |
| V4 C₅⁻¹∘C₅ | 1.09e-15 | 1e-14 | pass |
| V5 copy semantics | Bitwise | Bitwise | pass |
| V6 IN16-B against IN16 | p99 2.5e-5 / 4.9e-5 r₀ | Reported only | – |
| V7 hop round trip | 3.7e-16 | 1e-12 | pass |
| V8 sample and epochs against EXP-035 | Equal | Equal | pass |

**V3 diagnosis (D1).** A 1e-15 change to the initial state, or simply splitting one drift in two, moves positions by 1.1–1.2e-9 r₀ after 500 periods. That is the same size as the V3 difference. So the conventions agree to f64 precision; the 1e-12 threshold was the error.

**Post-hoc consistency check.** Recomputed from EXP-035's committed per-tracer data (`compare.json`, 8000.29), WH16's p99 |Δa|/a against Radau is 1.257e-5 over the 304 tracers and 2.54e-5 over the 256-tracer A6 subset. WH32 is 3.104e-6 and WH16's p99 |Δλ| is 7.838e-2. This producer gives the same values to the printed precision for seed 20261217.

## Main results (sample R, 304 tracers, against Radau ε_b 1e-9)

Range over the four seeds at **8000.29 periods**. "Relative" band errors are |ē/ē_ref − 1|.

| Series | p99 \|Δλ\| (rad) | p99 \|Δa\|/a | p99 \|Δe\| | max \|Δa\|/a | ē 3:2 relative | ē control relative |
|---|---:|---:|---:|---:|---:|---:|
| WH16 (incumbent) | 0.049–0.11 | 1.3e-5–3.2e-5 | 2.1e-4–5.4e-4 | 3.1e-5–1.3e-4 | 2.6e-4–6.4e-4 | 1.5e-4–2.6e-3 |
| IN16 (input-only, mapping) | 2.6e-4–3.1e-4 | 5.2e-7–8.5e-7 | 3.6e-6–3.7e-6 | 7.4e-7–1.3e-6 | 7.8e-6–1.5e-5 | 1.9e-6–7.1e-5 |
| FULL16 (physical) | 2.6e-4–3.1e-4 | 2.7e-7 | 3.6e-6–3.8e-6 | 2.8e-7 | 7.4e-6–1.5e-5 | 9.2e-7–7.8e-6 |
| IN16-B (production grid) | 2.5e-4–3.5e-4 | 9.6e-7–1.6e-6 | 3.7e-6–4.0e-6 | 1.6e-6–2.2e-6 | 7.0e-6–1.3e-5 | 1.6e-5–1.4e-4 |
| IN12 | 1.8e-3–2.8e-3 | 8.3e-7–1.4e-6 | 8.8e-6–1.3e-5 | 1.3e-6–2.3e-6 | 2.1e-5–3.7e-5 | 3.8e-5–6.6e-4 |
| FULL12 | 1.8e-3–2.8e-3 | 5.8e-7–5.9e-7 | 8.8e-6–1.3e-5 | 6.4e-7–1.8e-6 | 2.0e-5–3.5e-5 | 2.5e-6–6.7e-4 |
| WH32 | 0.012–0.028 | 3.1e-6–7.8e-6 | 5.1e-5–1.4e-4 | 7.7e-6–3.7e-5 | 6.1e-5–1.6e-4 | 3.1e-5–6.5e-4 |
| WH8 (negative control) | 0.20–0.48 | 5.4e-5–1.1e-4 | 9.2e-4–2.0e-3 | 1.2e-4–6.0e-4 | 7.3e-4–2.7e-3 | 1.3e-3–1.3e-2 |
| FULL64 | 1.5e-5 | 1.7e-8 | 2.2e-7 | 1.7e-8 | 3.3e-7–7.6e-7 | 3.7e-8–3.5e-7 |

The reference uncertainty U (Radau 1e-9 against 1e-10) at 8000.29 is p99 |Δλ| 4.7e-9–6.9e-9 and p99 |Δa|/a 1.4e-12–3.4e-12. That is at least 2000× below every value in the table.

**Ratios to WH16 at 8000.29**, across the four seeds:

- IN16:
  - p99 |Δλ| 0.0026–0.0064, i.e. **156–385× smaller**.
  - p99 |Δa|/a 0.016–0.060, i.e. 17–63× smaller.
- FULL16: p99 |Δa|/a 0.0085–0.021, i.e. 47–118× smaller.
- IN12, at 0.75 of the incumbent's steps:
  - |Δλ| 0.024–0.057, i.e. 18–43× smaller.
  - |Δa|/a 0.026–0.10, i.e. 10–38× smaller.
- IN16-B:
  - |Δλ| 0.0024–0.0052.
  - |Δa|/a 0.036–0.12.
- WH8: |Δa|/a 3.4–4.4× larger.
- WH32: |Δλ| 0.25× (second order).

### Verdicts

| ID | Verdict | Key measurement |
|---|---|---|
| H1 IN16 \|Δλ\| ≤ 0.1 × WH16 | pass | 0.0024–0.0064 at 8000 and 8000.29, all seeds |
| H2 IN16 \|Δa\|/a ≤ 0.3 × WH16 and ≤ 2e-5 | pass | ≤ 0.060 and ≤ 8.5e-7 |
| H3 FULL16 \|Δa\|/a ≤ 0.05 × WH16 and band ē ≤ 1e-3 | pass | ≤ 0.021. Band errors ≤ 1.5e-5 in 3:2, ≤ 7.8e-6 in control |
| H4 IN12 and FULL12 bounds | pass | IN12 \|Δλ\| ≤ 0.057, \|Δa\| ≤ 0.10. FULL12 \|Δa\| ≤ 0.047 |
| H5 WH16/WH32 in [3, 5] where resolved; IN16 \|Δλ\| < WH32 | pass | Ratios 3.9–4.1. IN16 3e-4 against WH32 0.012–0.028 |
| H6 WH8 \|Δa\|/a ≥ 3 × WH16 | pass | 3.4–4.4×. A6 against Radau, recorded without prediction: passed at every epoch except 8000 and 8000.29 on seed 11235813 |
| H7 A6 against CPU WH16 | pass | Every listed series, seed and epoch |
| H8 A6 against Radau | pass | Including WH16, as EXP-035 R3 found |
| H9 A8 on S | **FAIL** (reference-limited) | See below |
| H10 density and lanes | **not scored** | H11 failed. Values reported for information |
| H11 FULL64 adequate as S reference | **FAIL** | p99 \|Δa\|/a 1.7e-8 (limit 1e-8) and p99 \|Δλ\| 1.5e-5 (limit 1e-6) at 8000 |
| H12 polar_init survival | pass | RMS Δn_rep 1.6e-9 against Δn_corr 1.7e-7 (0.009×). Round trip 4.8e-8 (32-bit clock), 3.7e-7 (24-bit kernel angle) |
| H13 edits and zero-moon | **FAIL** | See below |
| H14 costs | pass | IN12 break-even 0.82 periods (GPU-weighted) and 0.72 (CPU). IN16 integration −1.0% of WH16 |
| H15 12-spp resonances | **FAIL** | FULL12 localised excesses at r₀ ≥ 0.57 |
| H16 IN16-B | pass | \|Δλ\| ≤ 0.0052, \|Δa\| ≤ 0.12 × WH16 |

## The failed predictions

### H11: the density reference is not converged

FULL64's own error against Radau grows as Δt², from 2.8e-6 rad at 2000 periods to 1.5e-5 rad at 8000, against a limit of 1e-6. FULL16's error is 16× FULL64's in |Δa|/a and about 19× in |Δλ|. The p99 |Δa|/a values are identical across seeds (2.68e-7 for FULL16, 1.67e-8 for FULL64).

*Post-hoc interpretation:* corrected WH carries a secular, seed-independent O(Δt²) error that no corrector of any order removes. This is the term Rein, Brown & Tamayo (2019) attribute to the second-order-in-ε part of the shadow Hamiltonian. It is enhanced here near resonances, because the sample is the resonant A6 subset. FULL64 therefore cannot serve as a phase reference for S. Per the protocol, **H10 is not scored and the S results are labelled reference-limited.**

For information only, at 8000.29 against FULL64:

- **Bin changes.** The fraction of S tracers in a different radial bin is about 0.008 for WH16 against 0–1.5e-4 for IN16, and 2–4e-4 for IN12/FULL12.
- **Lanes.** Lane centres agree in every case except WH32 and WH16, which are off by one bin in single cases.
- **Depths.** Depth differences are ≤ 0.63 pp for corrected series, against up to 1.2 pp for WH16 and 2.9 pp for WH8.

### H9: A8 on S (reference-limited)

- **The CPU-clause pattern held as predicted.** WH16's maximum median |ΔC/C| is 1.10–1.15e-8, so it fails "median < 1e-8" on all four seeds, the truncation floor. IN16 is 2.44–2.47e-9, FULL16 2.27–2.39e-12, IN12 4.44–4.46e-9 and FULL12 1.16–1.19e-10. All of these pass the CPU clause.
- **H9 failed on two conditions.**
  1. *IN16-B ≥ 0.5 × WH16:* IN16-B was 0.42×, so it is better than predicted.
  2. *The ratio rule for every series:* FULL64's medians are about 5.5e-14, at roundoff, and its 8000/1000.37 ratio is 2.32–2.39. The phrase was read literally as every series in the A8 table (OP2). Every series named in H9 meets the ratio rule, at 0.97–1.02.

### H13: edits and the zero-moon control

**Zero-moon clause.** All series are 1.2–2.0e-8 r₀ from exact Kepler at 2000 periods, against a limit of 1e-10. The incumbent WH16 behaves the same way (1.2–1.7e-8). This is the f64 floor of chained Kepler drifts identified in D1. The prediction ignored it, and the corrector does not cause it.

**Remap clauses.** Remap clearly helps up to the third edit:

| Checkpoint | IN16 Remap p99 \|Δλ\| | WH16 Naive p99 \|Δλ\| | Improvement |
|---|---:|---:|---:|
| 750 | 8.5e-5 (seed 20261217), 8.4e-5 (70707071) | 6.7e-3 and 5.7e-3 | 79× and 67× |
| 1250 | 1.0e-3 (seed 20261217), 1.5e-3 (70707071) | 2.2e-2 and 3.9e-2 | 22–26× |

Two clauses failed at the 2000 checkpoint, after the 0 → 1e-5 edit at 1500:

- **FULL16 Remap |Δa|/a ≤ 0.1 × WH16:** violated on seed 20261217 (1.29e-5 against 8.35e-6).
- **IN16 Naive |Δλ| ≤ WH16 Naive:** violated on seed 70707071 (1.49 rad against 0.92 rad).

Every series' p99 |Δλ| at 2000 lies between 1e-2 and 1.5 rad. *Post-hoc:* this looks like physical sensitivity after the third edit amplifying any difference, which would make pointwise comparison unsuitable there. No MEGNO or tangent-vector test was run for the edit runs, so this is unconfirmed.

**Discontinuities.** Remap jumps are 9.8e-16–1.2e-15 r₀ (limit 1e-12): pass. Naive IN16 jumps are p99 3.2e-6, 6.4–7.1e-6 and 1.3e-6 r₀ at the three edits (limit [1e-10, 1e-6]): **fail at every edit**. The physical-state discontinuity from naive edits was underestimated about 7×.

**Remap cost.** 16 drifts and 14 kicks per tracer per edit, about 16 incumbent-step equivalents. Measured 0.004 thread-seconds for all three edits over 304 tracers, about 4 µs per tracer per edit.

### H15: localised excesses at 12 spp

- **At 0.760–0.765 and 0.825–0.830.** FULL12 and FULL16 both show excesses there, at the 3:2 and 4:3 resonances, and 16 spp has no alias radius. *Post-hoc:* these are physical resonances, not step aliasing, and the metric does not separate the two.
- **At 0.575–0.605.** FULL12 shows 5.2–6.7× excesses inside the predicted alias range (0.5505–0.6104), plus 22.9× at 0.555–0.560.
- **At 0.665–0.670.** A 5.6× excess with no predicted alias radius nearby. It is unexplained.
- **The prediction failed as written.** At 8 spp, IN8 and FULL8 show 9–43× excesses through 0.555–0.665, where 60 alias radii are predicted. This is consistent with the corrector study's 8-spp failure.

## polar_init survival (H12)

| Variant | 32-bit clock round trip p99 \|Δr\|/r₀ | 24-bit kernel angle | RMS δa/a | RMS Δn_rep | RMS Δn_corr |
|---|---:|---:|---:|---:|---:|
| P0 production, physical | 4.8e-8 | 3.7e-7 | 7.6e-8 | 1.6e-9 | 1.7e-7 |
| Pb relative to the corrected state | 4.8e-8 | 3.7e-7 | 7.6e-8 | 1.6e-9 | 1.7e-7 |
| Pc relative to the original orbit | 4.8e-8 | 3.7e-7 | 7.6e-8 | 1.6e-9 | 1.7e-7 |

- **The correction survives the f32 conversion.** The GPU's effective mean-motion error from representation (Δn_rep) is 1% of the correction itself (Δn_corr). The clock rate is derived in f64, and the residuals hold the correction to about 1e-14.
- **Rounding r₀ to f32 changes the geometric orbit** by 7.6e-8 RMS in a, which is comparable to the correction. It does not change the mean motion, which the clock fixes.
- **The 24-bit kernel angle adds a bounded phase offset** of up to 3.7e-7 rad, which does not grow.
- **Pb and Pc are indistinguishable**, so the simpler Pb (`polar_init` of the corrected state) suffices.

## Cost and break-even (H14)

Measured on one thread with 4096 tracers. Times are per tracer.

| Series | Init (µs) | Integration (µs per moon period) | Output (µs) | GPU-weighted init (steps) | Steps per period |
|---|---:|---:|---:|---:|---:|
| WH16 | 0 | 2.86 | 0.01 | 0 | 39.2 |
| IN16/FULL16 | 0.57 | 2.83 | 0.87 (FULL copy) | 8.0 | 39.2 |
| IN16-B | 3.04 (includes the half-step hop) | 2.99 | 0.01 | 8.9 | 39.2 |
| IN12/FULL12 | 0.54 | 2.12 | 0.73 | 8.0 | 29.4 |

- IN12 repays its initialisation against WH16 in **0.82 moon periods** (GPU-weighted) or 0.72 periods (CPU measured).
- IN16 never repays it, since it takes the same steps. It costs one-time work equal to 8 incumbent steps, or 0.2 moon periods.
- A FULL output costs 8 step-equivalents, so it suits snapshots and not per-frame display.

## Internal against physical

- **Phase.** IN and FULL share the same internal trajectory, so their phase errors are identical: |Δλ| equal to 3 digits. Input correction alone fixes the secular phase.
- **Elements and the Jacobi constant.** These need the output corrector:
  - p99 |Δa|/a is 2–3× lower in FULL16 than IN16.
  - The control band ē improves up to 9×.
  - The Jacobi median falls 1000× (2.4e-9 → 2.4e-12).
- **Production grid without output work.** IN16-B delivers input correction on the production grid with production outputs. Its phase matches IN16, and it carries 1.5–2× IN16's |Δa| and 2× IN16's Jacobi floor.

## Deviations

- **D1.** V2 and V3 missed their thresholds. The cause was diagnosed as f64 rounding before any main suite ran ([deviation-v3/](deviation-v3/README.md)), and the suites ran unchanged.
- **D2.** The first main-suite run panicked after seed 20261217's integrations, before any metric was written. The cause was the 5:4 lane at r = 0.862, outside the ring. The fix (`38f4905`) reports 5:4 as not applicable and adds a dev mode. Everything was rerun. No confirmatory value from the first run exists.
- **D3. Evaluator and operationalisations.** Evaluation is by a Python script written after the run.
  - OP1, H5: U is the Radau 1e-9 against 1e-10 *median* of the same quantity at the same epoch.
  - OP2, H9: "every series" covers every series in the A8 table, including WH32, WH8, IN64 and FULL64.
  - OP3, H13 zero-moon: the CSV column `da_p99` holds the maximum |Δr|/r₀ for those rows.
- **D4. Concurrent load and HEAD drift.** See Execution above. CPU timings are indicative.

## Implications

- **Production (unchanged here).** A one-time f64 input transform, followed by the existing `polar_init`, removes 99.4–99.7% of the incumbent's p99 phase error and 94–98% of its p99 semimajor-axis error at 8000 periods. It needs no kernel change and no per-step cost. A remap is needed at moon-mass edits.
- **12 spp.** It beats the incumbent 16 spp by 10–43× at 0.75 of the cost through 8000 periods, with initialisation repaid in under one moon period.
- **Open items.** The step-resonance scan (H15) shows unexplained 5–7× local excesses near the inner edge at 12 spp. A GPU test must cover them.
- **Validation protocols.**
  - A8's CPU clause cannot pass with an uncorrected WH16 reference on these samples (1.1e-8). A FULL16 CPU reference sits at about 2.4e-12. A successor protocol could adopt it without touching ADR-024's verdict.
  - Corrected methods keep a secular O(Δt²) error (H11). Pointwise comparisons at 8000 periods need either Radau or a modified-kernel method as the reference. Higher-order correctors do not help.
