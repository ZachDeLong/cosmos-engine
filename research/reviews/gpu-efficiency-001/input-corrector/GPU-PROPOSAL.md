# Proposed GPU experiment: input corrector with X-D+X-E

**Status:** proposal only, for architectural review. Not run and not integrated. ADR-024 and every production default are unchanged.

**Why it exists:** the frozen EXP-038 decision rule required H1, H2 (for IN16), H8 and H12. All four held ([RESULTS](../../../archive/EXP-038/RESULTS.md), `a59e65b`).

**ID:** to be assigned at pre-registration. Per cross-session coordination, new experiment IDs start at EXP-041.

## What EXP-038 does and does not establish for the GPU

- **Established (CPU f64).** A one-time transform x₀ = P⁻¹C₅(real₀) of the initial state, with the production KDK operator order, removes 99.4–99.7% of WH16's p99 phase error and 94–98% of its p99 |Δa|/a against an independent reference at 8000.29 periods.
- **The correction survives `polar_init`.** The f32 representation changes the effective mean motion by about 1% of the correction (H12). The clock rate is derived in f64.
- **Not established: behaviour on the GPU's f32 arithmetic.** EXP-032 measured X-D+X-E against CPU WH16 (S, 8000 periods): Δλ p50 1.75e-4 rad, p99 2.5e-2 rad, and p99 |Δa|/a 8.8e-6.
  - WH16's own truncation against the truth (EXP-038, R) is Δλ p99 0.05–0.11 rad and p99 |Δa|/a 1.3–3.2e-5.
  - On the GPU, the input corrector removes the truncation part, so the f32 part becomes the floor.
  - Expected GPU gain: about 2–4× in p99 phase and about 2–3× in p99 |Δa|/a, more in the median (about 8×). The 150–400× CPU gain does not carry over.
  - This is an estimate. The proposed experiment measures it.

## Implementation for the experiment (no production change)

**Variant G-B (preferred): unshifted production grid, CPU-only change.**

- **Initialisation, all in f64 on the CPU before `polar_init`.**
  1. real(−Δt/2): a half-step backward hop. EXP-038 used RK4 at Δt₁₆/256.
  2. Apply C₅ with the moon at −Δt/2.
  3. Apply D(½), then K(½).
  4. Run the existing `polar_init` on the result.
- **Unchanged:** kernel, ephemeris, clock origin and dispatch.
- **Outputs:** the drawable boundary states are the production outputs. EXP-038's IN16-B used exactly this convention.
- **EXP-038 accuracy (IN16-B):**
  - Phase matches IN16: p99 Δλ 2.5e-4–3.5e-4 rad.
  - |Δa|/a is about 1.5–2× IN16's (1.0–1.6e-6).
  - The Jacobi median is 4.8e-9.
- **Cost:** initialisation of about 9 incumbent-step equivalents per tracer, once.

**Variant G-A: shifted grid.**

- **Initialisation:** x₀ = P⁻¹C₅(real₀).
- **Ephemeris:** the TwoBody epoch is shifted by +Δt/2, which V2 checked to 4e-12.
- **Science outputs:** need P (and C₅⁻¹ for physical coordinates) on a copy. Either:
  - read back the f32 state and do it on the CPU in f64, at 16 B per tracer for a snapshot; or
  - write a fractional-drift epilogue kernel, which is a new kernel and therefore not preferred.

**Moon-mass edits.** EXP-038 measured naive edits giving physical-state jumps of 1.3–7.1e-6 r₀ and keeping roughly the incumbent's post-edit error. Remap (P, C₅,old⁻¹, edit, C₅,new, P⁻¹) gives jumps of about 1e-15 r₀.

- On the GPU, remap needs either a full state readback, an f64 CPU remap and an upload (about 4 µs per tracer per edit on one CPU thread, about 0.3 s at 10⁶ with 16 threads), or a fractional-drift kernel.
- Proposal: test the readback route. The viewer keeps naive edits until a separate decision.

## Hypotheses to pre-register (sketch)

Thresholds of the original criteria stay unchanged. The populations are those of EXP-038: R per seed against the Radau reference, and S for A8.

| ID | Prediction | Basis |
|---|---|---|
| G1 | GPU X-D+X-E + G-B: p99 Δλ against Radau at 8000.29 ≤ 0.5 × GPU X-D+X-E without the transform, on every seed | f32 floor estimate above |
| G2 | Median Δλ ≤ 0.2 × without the transform | EXP-032 p50 1.75e-4 against WH16 truncation p50 about 1.4e-3 |
| G3 | The original A6 (against CPU WH16 as frozen, *and* against a CPU f64 FULL16 reference) and A8 GPU clauses pass, on the four EXP-038 seeds plus EXP-032's unseen 90210417 | X-D+X-E already passes the GPU clauses |
| G4 | The A8 CPU clause passes when the CPU reference is FULL16 (median about 2.4e-12). The original WH16 reference fails it by construction (1.1e-8). Report both and do not reinterpret ADR-024 | EXP-038 H9 |
| G5 | Device time per step identical to X-D+X-E (± 2%). The transform runs on the CPU only | No kernel change in G-B |
| G6 | GPU 12-spp variant (G-B at 12 spp with X-D+X-E): p99 Δλ ≤ 1.0 × GPU WH16 + X-D+X-E without the transform, at 0.75 of the device time. Report local excesses in the r₀ < 0.62 alias band explicitly | EXP-038 H4 and H15 |

**Controls:**

- Production `wh_polar` without the transform: the original failures, preserved.
- X-D+X-E without the transform.
- G-B on `wh_polar` (all-f32 baseline), to separate the two improvements.
- The no-moon control. Its kick-path caveat is noted in review findings §5.

## Risks and open questions

- **The f32 floor may dominate everywhere.** If G1 and G2 fail, the transform is still useful for the CPU reference (A8, A6 against the truth) but not for the GPU.
- **Remaining O(Δt²) secular error.** H11 showed corrected WH keeps a secular O(Δt²) error, about 3e-4 rad at 16 spp and 8000 periods. It is below the f32 floor, but it sets the limit after f32 improves. A modified-kernel WH (WHCKL) is the next CPU study, not part of this proposal.
- **Unexplained 5–7× local excesses at 12 spp** near r₀ 0.58–0.60 and 0.665 (H15). G6 must report them.
- **Encounter handoff conventions.** Agreed with the EXP-040 session (corrected state is mapping coordinates; hand off physical copies; never evaluate C₅ inside the encounter region). EXP-040 Part D currently uses corrected WH16 only up to the trigger and does not re-enter.
