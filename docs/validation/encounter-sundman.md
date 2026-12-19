# EXP-042 · Sundman-time symmetric fallback: Stage 1 result (terminated)

[Protocol](encounter-sundman-protocol.md), pre-registered in `8d68491`;
runner `9a10d2a`.

**Outcome: terminated at Stage 1 by both pre-registered conditions.** DS
is recorded as a negative result. Stages 2 (eligibility, seams, unseen
confirmation) and 3 (frame budget) were not run. The confirmation fixtures
remain unseen.

**What the experiment showed:**

- **The approach solved what EXP-040 needed.**
  - All 39 regression tracers are recovered, and each was checked
    independently.
  - The fallback is symmetric.
  - Deep passes cost about 1,000 times less than DG-R2.
- **It failed on two other counts:**
  - **T1.** One RV1 fixture fails outright: a flagged step far from the
    moon, where the Sundman time scale does not fit.
  - **T2.** Ordinary flagged steps cost about 4 times what D's cost, so a
    4,096-encounter step exceeds a frame.

The work now returns for architectural review (ADR-029). No follow-up
experiment starts automatically.

- **Run:** `research/archive/EXP-042/stage1/` (`stage1.md`,
  `stage1.json`, `run.log`, `load-check.log`). It ran on 2026-12-18 from
  18:29 to 18:31, on a clean machine.
- **Post hoc:** `research/archive/EXP-042/posthoc/posthoc.md`.

## 1a · Regression: all 39 recovered (R39 passes)

| | D | DG-R2 | DS | D_ref |
|---|---:|---:|---:|---:|
| Failures over the 39 tracers that failed S8 in EXP-040 | 0 | 39 | **0** | 0 |

Each of DS's 1,782 flagged steps on the 39 tracers was checked against an
independent integrator: the moon-centred Kepler drift–kick–drift split
(2¹⁶ substeps).

- **Agreement:** within 5.9×10⁻¹² r_H median and 2.3×10⁻⁹ r_H worst.
- **Pass threshold:** max(10⁻⁶ r_H, 10 times the split's own error). The
  split's own error (2¹⁴ against 2¹⁶ substeps) is up to 1.2×10⁻⁸ r_H.
- **Depth:** the passes reach 1.6×10⁻⁷ r_H (S 234).

**DS on these tracers:**

- **N:** at most 128 s-steps in a flagged step, against the cap of
  4,096 (DG-R2 needed more than 16,384).
- **Collocation:** 8–11 sweeps per solve; σ was never halved.
- **Synchronization:** residuals ≤ 8.4×10⁻¹³ of the step. 6 forward
  runs stopped at the noise floor, and 15 in A2's round trips (allowed,
  recorded).

## 1b · Symmetry

**A2: fallback-only round trips.** DS's fallback alone, forward over each
flagged step and back:

| Population | Steps | Failures | Median | Max | N fwd ≠ bwd | \|Δs_f − Δs_b\|/Δs, median (max) | Largest sync residual |
|---|---:|---:|---:|---:|---:|---|---:|
| RV1's population | 2,432 | 1 | 0 | 3.8×10⁻¹⁵ | 0 | 1.2×10⁻¹⁵ (1.8×10⁻¹³) | 1.0×10⁻¹³ |
| R39 | 1,782 | 0 | 0 | 4.8×10⁻¹² | 0 | 1.5×10⁻¹⁵ (5.4×10⁻¹²) | 1.5×10⁻¹¹ |

- **Subdivision selection.** It is symmetric in every step: forward and
  backward chose the same N in all 4,214.
- **Endpoint synchronization.** Both directions land on the same physical
  times, with step lengths matching to 10⁻¹⁵ (median).

**A3: matched-decision RV1, as scored:**

| Scheme | Fixtures | With mismatch | Matched median | Matched max | RV1 on matched |
|---|---:|---:|---:|---:|---|
| D | 449 | 1 | 1.7×10⁻¹³ | 1.6×10⁻⁸ | fail |
| DG-R2 | 449 | 0 | 1.4×10⁻¹³ | 1.4×10⁻¹¹ | pass |
| **DS** | 449 | 0 | 1.5×10⁻¹³ | **∞** | **fail** |

The infinite entry is a failed run, counted as infinite as in EXP-040.
The table's "worst matched" label names the worst *finite* fixture, so the
generated file shows C d=0.05 κ=3 s=−1 there. The failure belongs to
s=+1 (below).

**T1 triggered.**

## 1c · Cost

The run was under controlled load. P2 copies the busiest S step (316 of
3,165 tracers flagged).

**Single thread, per flagged step (P1, µs):**

| Class | D median (max) | DG-R2 median (max) | DS median (max) |
|---|---|---|---|
| S < 0.2 r_H | 3.5 (287) | 3.9 (33,420) | 15.3 (1,624) |
| S ≥ 1 r_H | 3.4 (33) | 3.1 (91) | 14.8 (229) |
| C < 0.2 r_H | 2.1 (179) | 34,886 (43,308) | 34.8 (742)* |
| R39, all flagged steps | 4.0 (417) | 7.1 (35,667)† | 15.6 (4,764) |

\* DS stops early on the failing C fixture, so its count is 93 steps
against 449.
† DG-R2 fails on all 39, so only 792 of its steps are counted.

**One base step of k simultaneous encounters (P2, 16 threads, ms):**

| k | D | DG-R2 | DS |
|---:|---:|---:|---:|
| 256 | 0.86 | 60.6 | 2.68 |
| 4,096 | 6.29 | 306 | **24.6** |
| 16,384 | 19.9 | 942 | 94.3 |

**T2 triggered:** 24.6 ms > 16.7 ms at 4,096. The other T2 condition
held: the slowest single flagged step is 4.8 ms, under 16.7 ms.

## Why each condition fired (post hoc, exploratory)

**T1: a flagged step far from the moon.** The failing fixture is
C d=0.05 κ=3 s=+1.

- **The orbit.** It is the fixture that is hyperbolic about the planet
  from t = 0 (see EXP-040's
  [Part D clarification](../../research/archive/EXP-040/posthoc/part-d-clarification.md)).
- **The failing step.** At step 18 (t = 2.88) the tracer is 1,071 r_H
  from the moon and 16.9 from the planet.
- **Why it is flagged.** WH's Kepler drift cannot represent the unbound
  orbit, so the trial is invalid. An invalid trial is flagged by design.
- **Why DS fails there.** τ = \|ρ\|/√(\|v\|² + 2Gm/\|ρ\|) is about 20
  time units. A σ-step then spans several time units of planet-dominated
  motion, and the collocation fixed-point iteration cannot converge, even
  after three halvings of σ. D and DG-R2 integrate the same step in
  physical time without trouble.
- **The defect.** The Sundman function is the moon's passage time alone,
  so it is unbounded away from the moon.
- **Without this fixture** (post hoc, 448 fixtures), DS passes
  matched-decision RV1 with no mismatches: median 1.5×10⁻¹³, maximum
  3.3×10⁻¹². That is tighter than DG-R2's 1.4×10⁻¹¹.

**T2: fixed per-step overhead, not deep passes.** Most flagged steps are
shallow (1–5 r_H), and there DS costs about 15 µs against D's 3.4 µs.
Each flagged step needs:

- one counting run;
- usually two synchronization runs, the last of which is kept;
- about 10 fixed-point sweeps per solve (larger steps converge slower
  than DG's).

The deep-pass problem EXP-040 found is solved: DS's worst step is 4.8 ms,
against DG-R2's 43 ms.

## Predictions

| | Prediction | Result |
|---|---|---|
| Z1 | R39 recovered and agrees with the split | **held** (39/39, ≤ 2.3×10⁻⁹ r_H) |
| Z2 | A2 median ≤ 10⁻¹⁴, same N in ≥ 99%; A3 passes RV1 | A2 **held** (median 0, same N in 100%); A3 **not held** as scored (one failure). It passes post hoc without that fixture. |
| Z3 | T2 not triggered | **not held** (P2 24.6 ms) |
| Z4 | Deepest-class median ≥ 100× D's and ≤ ⅕ of DG-R2's | **not held**: 15–17× D's (34.8 against 2.1 µs; R39 3.9×), far below the prediction. It is about 1/1,000 of DG-R2's. |
| Z5–Z8 | Eligibility, seams, confirmation, frame budget | **not evaluated** (terminated) |

## Deviations

- **Load check, first attempt.** It ran nothing: its GPU-utilization
  threshold (< 10%) was never met, because a desktop graphics client used
  97% (`load-check-attempt1.log`). There were no compute clients, and
  other processes used < 3% CPU.
- **Restart.** The runner was restarted with the GPU-utilization
  threshold disabled (`-GpuMax 101`). Stage 1 times only the CPU. The
  protocol's condition is no GPU compute clients, plus the CPU criterion,
  which was kept. GPU use was still logged: it read 1% and 100% in the two
  clean samples.
- **A3 label.** The A3 "worst matched" label is misleading for infinite
  entries (above). The scored values are unaffected.

## For architectural review

**Measured facts:**

- **Deep passes.** Sundman-time GL removes the subdivision cap and the
  deep-pass cost. Every point-mass near-collision EXP-040 lost is
  recovered and independently confirmed.
- **Symmetry.** Forward and backward runs choose the same subdivision and
  end time.
- **What blocks it as built:**
  1. a Sundman function unbounded far from the moon, which fails on
     invalid-trial steps;
  2. a fixed overhead of about 4× D per shallow flagged step.

  The protocol sets no follow-up. Neither defect is about symmetry.
- **Gates unchanged.** S8, thresholds, production defaults and moon
  dragging are unchanged. No irreversible fallback was added. The Verus
  certificate was not used.
