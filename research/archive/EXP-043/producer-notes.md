# EXP-043 · Producer notes and deviations recorded before any run

The protocol [encounter-absorbing-protocol.md](../../../docs/validation/encounter-absorbing-protocol.md) is sealed at a1fee66 and is not edited. The notes below were found while writing the producer, before Stage 0 or any candidate run. The report repeats them in its deviations section.

1. **FX holds one fixture, not two.** The protocol lists two FX fixtures: EXP-040 Part D's corrected-handoff fixture and EXP-042's T1 fixture. Both are `C d=0.05 κ=3 s=+1` (see `research/archive/EXP-040/posthoc/part-d-clarification.md` §1 and `docs/validation/encounter-sundman.md`, "T1: a flagged step far from the moon"). FX is diagnostic only and outside every gate, so no gate or population changes. `absorbing::fx_r` returns that one fixture per radius.
2. **F-unb-trial when the drift refuses the trial.** The elliptic Kepler drift returns `Unbound` for the kicked state, so such a trial has no endpoint. The producer records this as F-unb-trial ("the trial is unbound"), not as F-inv. F-inv is kept for non-finite trials and for drift non-convergence. Without this rule, such steps would leave WH with no fact.
3. **Closeness through a rule's widened threshold.** DG-R2's band (r_f·(1 + 10⁻³)) and DG-R1's prescreen (1.01 r_f) can send a step to the fallback when the estimate is at or above r_f, where F-close (estimate inside r_f) does not hold. The producer records a separate fact, BAND, for an estimate in [r_f, the rule's threshold). Classification counts CLOSE or BAND as closeness. Every count reports BAND separately, so the protocol's F-close population can be recovered exactly.
4. **Disjointness from EXP-042's confirmation population is checked on generator parameters.** The protocol forbids regenerating that population. The Stage 0 integrity check therefore compares seeds and the U-D parameter grid (copied as constants into `absorbing::exp042`). It does not compare generated states. US-R and HS-R initial states are compared directly.
5. **Re-encoding.** `cosmos_gpu::wh::polar_encode` is a new function that copies `polar_init`'s per-tracer arithmetic. `polar_init` is unchanged. A test checks bitwise equality with `polar_init` on the 512-tracer seed-12 ring, and an f64 → polar → f64 round trip within 3×10⁻⁷ relative.
6. **"Unresolved" outcome.** None of D, DG-R1 or DG-R2 has an unresolved outcome distinct from failure: a fallback either returns a result (accepted, or rejected under DG-R1) or fails. A5's "zero unresolved steps" is therefore met by its "zero fallback failures" clause. If a candidate gains an unresolved outcome, a new ID is needed.

## Clarifications after Codex's review of these notes (2026-12-19, before any run)

Codex accepted notes 1–6 with three clarifications. They are implemented as follows:

7. **F-close and BAND are kept apart.** `StepFacts::class_protocol()` gives the protocol-defined class: closeness is F-close only, and a step sent to the fallback by BAND alone has no protocol class. `StepFacts::class()` gives the extended class of note 3. Every table reports both. Scored populations are the protocol's: A1–A7 are fixture-level and do not depend on step classes, so no scored population changes.
8. **Drift refusal is told apart from an unbound endpoint.** A new fact bit, REFUSED, marks UNB_TRIAL steps where the drift refused the kicked state. UNB_TRIAL without REFUSED is a computed trial whose endpoint is unbound. Diagnostic outputs list the two separately.
9. **EXP-040's rejected-work defect** is documented in `docs/validation/encounter-symmetric-d-rejected-work.md`, which is retrospective and gives no magnitude estimate.

## Operational definitions fixed before any run

These fill in details the protocol leaves to the producer. They are fixed here, before Stage 0, and are not tuned on any output.

10. **A population fails Stage 0** (HS-R, or US-R, which drops the radius) when either of these holds:
    - more than 10% of its reference subsample fails per-fixture qualification;
    - the two-sided Fisher exact test on absorbed counts gives p < 0.01, for BS 10⁻¹² against BS 10⁻¹⁴ or for W1 10⁻¹³ against BS 10⁻¹⁴, over its sensitive fixtures (applied when there are at least 8).

    **HR-R** is chaotic and is qualified only as a distribution: the same Fisher tests on all 32. If they fail, HR-R is excluded at that radius and the radius is not dropped.

    **Per-fixture qualification** is EXP-036's comparison (R1″ and R2″ bounds: classification, event count and d_min within 10⁻⁴, t_hit within 10⁻⁴·R/v_hit, ψ within 10⁻⁴ rad, Δa and Δe within 10⁻³ relative plus 10⁻⁹ and 10⁻⁸ absolute; sensitive fixtures on the first event only), plus these checks:
    - no reference failure;
    - for survivors, R3″ (Jacobi drift ≤ 10⁻⁸, pair separation error ≤ 10⁻¹⁰);
    - for HD, R5‴ and the analytic checks.

    Sensitivity is EXP-036's shadow rule (10⁻¹⁰ perturbation, amplification over 10³).
11. **Released Stage 0 output for the confirmation set.** Per fixture it gives qualified or not, failure categories without values (for example "Δa", "classification", "R5"), the sensitivity flag and the population counts. Values go only to `stage0/blinded/`.
12. **A3 in Layer B** is per tracer: |ΔC/C (candidate) − ΔC/C (D_ref)|, with A3's bounds on its median and maximum. Layer A is the candidate's own drift, as in S3.
13. **The reference state at a step's end**, for the step-level checks on mixed and non-encounter steps, comes from a BS 10⁻¹⁴ moon-relative integration carried from grid time to grid time. It is compared only for steps that end before the reference's own hit time.
14. **P2 rows other than K1** (k ≠ 4,096, or 1 thread) use 5 untimed warm-ups and 30 timed repetitions, and report the median. K1 uses the frozen estimator.
15. **P1 classes** come from the candidate run's own estimated closest approach for the fixture (< 0.2, 0.2–1, 1–5 r_H, no event), plus "HD deep" for the deep class. Rejected attempts form their own class as well.

## Producer smoke runs (before Stage 0)

16. **What the smoke runs covered.** Before any registered stage, the producer was exercised on 2 fixtures per population (`COSMOS_EXP043_SMOKE=2`, output in a temporary directory, not evidence) through `abs-stage0`, `abs-stage1` and `abs-time`. The frame harness ran for one 2 s trial per configuration at R = 0.5 r_H.
    - **The confirmation set's candidate path was not run.** Stage 2 was not run. The smoke run of Stage 0 computed reference qualification for two confirmation fixtures per radius, and its output was discarded.
    - **What the development smoke showed.** Layer A A4t (hit time against the reference) fails for every candidate, D included, on the R39-R and HD-deep fixtures checked. Errors were about 2.6×10⁻⁴ in t_hit against bounds of 3–5×10⁻⁶. The same fixtures pass Layer B (against D_ref). This is the bulk-limited timing floor EXP-037 documented for S11 at 16 steps.
    - **Nothing was changed after these runs.** No parameter, threshold, population or criterion changed. The protocol's qualification rule (every row passes in Layers A and B) is applied as registered, and the result is reported as bulk-limited where Layer B passes.

17. **Controlled-load gate amended before any timing (2026-12-19).** The first `abs-time` wait (02:24–04:25) never ran the bench. On Windows (WDDM), `nvidia-smi --query-compute-apps` lists every process that holds a GPU context, including explorer, the shell hosts, Claude, Discord and PowerToys, each with memory reported as N/A. So the "no GPU compute clients" clause could never pass.
    - **The machine was idle throughout.** The busiest other process stayed below 1% of total CPU, and GPU utilization was 0–9%.
    - **That log is kept as `time/load-check-attempt1.log`.**
    - **What changed.** The gate now uses GPU utilization below 15% as the compute-load signal; the idle desktop measured 0–9%. The CPU rule is unchanged: no other process above 5% of total CPU, two consecutive 10 s samples. A compute job's host process also counts against the CPU rule. The GPU-context process list is still logged for audit.
    - **No timing estimator, repetition count, threshold or workload changed.**
