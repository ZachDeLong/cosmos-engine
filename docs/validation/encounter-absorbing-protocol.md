# EXP-043 · Symmetric D under an absorbing moon surface: qualification, seams and end-to-end cost

Status: **pre-registered** (2026-12-19). This file was committed with status
`planned` before any producer output existed. Codex's review of ADR-029
against ADR-026, ADR-031, EXP-040 and EXP-042 set its direction, and Zach
authorized the draft. Codex's architectural review of the draft approved the
direction with five required amendments, which are applied here:

1. each radius is qualified independently;
2. mixed fact combinations are accounted for, with reference coverage stated;
3. confirmation outputs are blinded and the candidates frozen;
4. seam uncertainty is clustered by tracer, and extrapolations are labelled
   as modelled;
5. DG-R1's rejected fallback work is audited, and the timing estimators are
   frozen.

**What this experiment tests.** The EXP-040 symmetric fallbacks DG-R1 and DG-R2
are tested against D in physical scenarios that declare a moon radius R
(ADR-026). It asks whether they are accurate, reversible on conservative
segments and affordable end to end, across several radii, and what their
switching seams cost physically. After it, the work returns for architectural
review. No follow-up experiment starts automatically.

**What stays as it was:**

- **S8 for point masses.** The original gate is unchanged, along with every
  EXP-037 eligibility gate. EXP-040's 39 point-mass S8 failures stand. An
  absorbing pass never counts as a point-mass pass (architecture-review-001).
- **No irreversible numerical fallback.** No logged BS step and no
  irreversible step beyond the cap. Absorption is the only irreversible event,
  and it is physical.
- **No seam tolerance.** No seam-mismatch rate is accepted as a production
  tolerance. Seams are measured, not gated beyond RV.
- **Unchanged decisions and settings:** ADR-029 stays deferred, moon dragging
  stays disabled, and production physics (`cosmos-gpu` kernels and the
  viewer's default path) and production defaults are unchanged. All new code
  lives in the CPU prototypes (`cosmos_reference::hybrid`), `cosmos-bench`
  and the viewer's `--encounter-bench` harness.
- **EXP-042's populations.** Its confirmation population
  (`confirm_fixtures()`, seed 20261218) stays unseen: it is not run,
  sampled or regenerated here. Its regression population R39 is development
  data.
- **The Verus certificate** stays observational and is not used.

**Exploratory work before this protocol:** none for EXP-043. EXP-036, 037,
040 and 042 data are prior evidence.

## Candidates

A **flagged** step is one whose fallback result was taken. An **attempted** step is one where a fallback was computed, whether or not it was taken (see "Fallback attempts and rejected work").

All use EXP-037's bulk (CPU f64 WH, 16 steps per inner orbit, Δt₁₆ =
0.16018, bitwise when unflagged), its trigger (r_f = 5 r_H, endpoint cubic
plus chord), and its scoring code. Parameters are fixed now and are not tuned
on development data.

| Id | Fallback | Switching rule |
|---|---|---|
| **DG-R1** | EXP-040: GL8 collocation, time-symmetric subdivision, η = 0.25, N ≤ 16,384 | Symmetric rejection, prescreen 1.01 r_f |
| **DG-R2** | as DG-R1 | Band, r_f·(1 + 10⁻³) |
| D (cost and accuracy comparator) | BS 10⁻¹¹ | Trial |
| D_ref (scoring device) | BS 10⁻¹³ | Trial |
| WH (baseline) | flag only | |

DS (EXP-042) is not a candidate.

**Absorption** follows ADR-026 and EXP-036 W4:

- **When.** A tracer is absorbed when its moon distance reaches R inside any
  accepted substep of a flagged step. A crossing between substep endpoints is
  detected through radial turning points and refined by bisection, never
  from base-step endpoints alone.
- **Unflagged steps.** An unflagged step cannot absorb, because
  r_f = 5 r_H > R. A crossing that the trigger misses is a detection
  failure (gate A6).
- **Backward runs.** Backward runs use R = 0 and are made only for
  survivors, as in the existing code.

## Why each step left WH

Every flagged base step, in every candidate, records these facts. Several can
apply to the same step.

| Fact | Definition |
|---|---|
| F-inv | The trial endpoint is non-finite, or the WH drift reported a convergence failure |
| F-unb-start | The step's start state is unbound about the planet (two-body energy ≥ 0) |
| F-unb-trial | The trial endpoint is unbound about the planet, but F-inv does not hold |
| F-close | The trigger's closest-approach estimate is inside r_f |
| F-surf | The accepted fallback path reached R (absorption) |

The current log lumps F-inv and F-unb-trial into `invalid_trials`. The
producer splits them.

**Step classes.** Every step that leaves WH is put into exactly one class by
its fact combination:

- **Genuine close encounter:** F-close with none of F-inv, F-unb-start or
  F-unb-trial.
- **Mixed close step:** F-close together with F-inv, F-unb-start or
  F-unb-trial. Each combination is reported separately.
- **Non-encounter departure:** F-inv or F-unb-* without F-close.

F-surf is recorded in addition to the class.

**Accounting**, for every (candidate, R, set, population) and every
combination that occurs:

- the count;
- the distance from the moon at the step's start (median and range);
- the outcome. Each step is accepted, rejected (DG-R1, see below), failed or
  unresolved.

**Checks on mixed and non-encounter steps.** Every accepted mixed step and
every accepted non-encounter departure is compared with D_ref, run from the
same start state over the same step, and the difference is reported. Where
the fixture has reference coverage (table below), the reference state at the
step's end is also compared. Where it has none, the report says "no
independent reference" rather than leaving the cell blank.

**Nothing is excluded.**

- Failed or unresolved steps of every class count in A5.
- A1–A4t and A6 are computed on every reference-covered fixture in their
  population, whatever classes its window contains. Each row is also
  reported split by whether the window contains any mixed or non-encounter
  step.
- A row whose population is empty at (candidate, R, set) is **not
  evaluable**. A not-evaluable row does not pass, and that radius is then
  not qualified. Following architecture-review-001, no non-genuine step is
  reported as a resolved encounter, and an F-inv step is never certified
  from its trial coordinates. Every fixture also records whether it starts
  unbound.

## Fixtures

**Radii.** R ∈ {0.05, 0.2, 0.5, 1.0} r_H:

- 0.5–1 r_H spans ring-edge moons, R/r_H ≈ (R_p/a)(3ρ_p/ρ_m)^(1/3);
- 0.05 r_H is a compact, distant moon;
- 0.2 r_H lies between them.

Every R is below r_f. R = 0 (point mass) is not part of this qualification.

### Development set (seen geometry or new designed passes; used for termination, never for tuning)

| Id | Contents | Size per radius |
|---|---|---|
| HS-R | EXP-036 S geometry (seed 33, 100-period window), at each R. HS at 0.5 r_H is EXP-036's HS. | 4,096 tracers; reference on the same 256 |
| HR-R | EXP-036 R chaotic ensemble (b = 2 r_H, 2,000 periods), at each R | 32 tracers, distribution only |
| R39-R | EXP-040's 39 point-mass S8 failures, rerun with R | 39 |
| HD-dev | Designed passes (below) with κ ∈ {1.05, 1.5, 3}, s = ±1, t_c ∈ {3.0, 3.05, 3.1} | 7 classes × 18 = 126 |
| FX | EXP-040 Part D's corrected-handoff fixture and EXP-042's T1 fixture (C d = 0.05 κ = 3 s = +1), at each R | 2, diagnostic only, outside every gate including A5 |

### Confirmation set (never run by a candidate before Stage 2)

| Id | Contents | Size per radius |
|---|---|---|
| US-R | New shear population, generator as `confirm_fixtures()`'s U-S (b uniform in ±4 r_H, \|b\| ≥ 0.3, 100 periods), **seed 20261219**, at each R | 4,096; reference on every 16th (256) |
| HD-conf | Designed passes with held-out speeds and phases: κ ∈ {1.2, 2.0}, s = ±1, t_c ∈ {3.025, 3.075} | 7 classes × 8 = 56 |

### Designed absorbing passes (HD)

These are built like EXP-036 C (W2): a backward moon-relative BS 10⁻¹⁴
integration from a state at periapse q = c·R, at time t_c. The speed is κ times
the local escape speed at q.

| Class | c | Expected |
|---|---|---|
| deep | 0.1 | absorbed; crossing from outside R within one substep at high speed |
| graze-in-2 | 1 − 10⁻² | absorbed |
| graze-in-4 | 1 − 10⁻⁴ | absorbed |
| miss-4 | 1 + 10⁻⁴ | survives (near miss) |
| miss-2 | 1 + 10⁻² | survives |
| near-1.5 | 1.5 | survives |
| near-3 | 3 | survives |

### Reference coverage

The reference is the Stage 0 qualified BS 10⁻¹⁴ run. D_ref is not an
independent reference. It serves Layer B and the step-level checks only.

| Population | Reference runs on | Rows scored against the reference (Layer A) | Rows scored without a reference |
|---|---|---|---|
| HS-R, US-R | The 256-tracer subsample | A1, A2, A3, A4 (non-sensitive), A4t, A6 | A5 and A7 on all 4,096; RVa and RVm on non-sensitive survivors of the subsample; seams on all survivors |
| HR-R | All 32 | A4 (Fisher), A6 | A5 |
| R39-R | All 39 (added to Stage 0) | A1, A2, A3, A4, A4t, A6 on the non-sensitive tracers; A4 Fisher on the sensitive ones | A5 |
| HD-dev, HD-conf | Every fixture | A1 (near-1.5 and near-3), A2, A3 on survivors, A4, A4t, A6 | A5, RVa and RVm on survivors |
| FX | Both fixtures (information only) | None | None: see the exception below |

**FX is the only exception to A5.** FX is diagnostic only. It belongs to no
qualification population and enters no gate, A5 included. A failure or
unresolved step on FX cannot disqualify a candidate. Every FX outcome is
still reported in full, by fact combination, with the D_ref comparison. FX
exists to show how the facts separate. It is not a test the candidates must
pass.

**Simultaneous populations (cost):** copies of the attempted set of the busiest step (by attempted count, see below) of
HS-R at each R, k ∈ {1, 16, 256, 4,096, 16,384}.

## Stage 0 · Reference qualification

This runs before any candidate. It uses the reference only. It covers
HS-R, US-R, HR-R, R39-R, HD-dev, HD-conf and FX.

**Blinding of the confirmation set.** The Stage 0 output for US-R and
HD-conf is split into two places:

- **Released:** each fixture's qualification pass or fail, the exclusions
  and the reason for each, the sensitivity flags, the population sizes, and
  integrity checks (generator seed, fixture hashes, and a check that no
  fixture equals one from `confirm_fixtures()` or from the development set).
- **Withheld:** every reference value of the confirmation set, including
  absorbed counts, hit times, d_min, elements and trajectories. These go to
  `research/archive/EXP-043/stage0/blinded/`. They are hashed into the
  Stage 0 summary, and nobody reads them before the freeze in Stage 2.

The reference is `cosmos_reference::encounter`, BS 10⁻¹⁴ in moon-relative
coordinates with W4 absorption. For every fixture at every R it is checked
against BS 10⁻¹² (R1″) and W1 10⁻¹³ (R2″), using EXP-036's bounds:

- the same classification;
- \|Δt_hit\| ≤ 10⁻⁴·R/v_hit;
- \|Δψ\| ≤ 10⁻⁴ rad;
- R3″ invariants for survivors.

**HD construction (R5‴).** Each fixture is checked by an R = 0 run, which
must reproduce the designed periapse state at t_c within 10⁻⁹ relative. This
is the check that EXP-036's H failed on one fixture.

**Analytic checks:**

- every c < 1 fixture is absorbed before t_c;
- every c > 1 fixture survives through t_c;
- for absorbed fixtures at R = 0.05 r_H, t_c − t_hit is within 1% of the
  two-body time from r = R to periapse.

**Exclusions** are decided before any candidate runs:

- **Fixtures.** A fixture that fails qualification is excluded and listed.
  It is not retuned.
- **Classes.** If more than 10% of an (R, class) cell fails, that cell is
  excluded from scoring and reported.
- **Radii.** If HS-R (or US-R) fails qualification as a population, that
  radius is dropped.

**Sensitivity** is EXP-036's 10⁻¹⁰ shadow rule. Grazing classes at 10⁻⁴ are
expected to be partly sensitive, and are then scored as distributions.

## Criteria fixed before the run

These apply per candidate and per radius, on the qualified fixtures:

- **Layer A** is the candidate against the reference.
- **Layer B** is the candidate minus D_ref on the same bulk and trigger, as
  in EXP-037.
- **Scored set.** Genuine-encounter windows, non-sensitive unless stated.

| ID | Observable | Population | Bound (Layer A and Layer B) | If it fails |
|---|---|---|---|---|
| A1 | \|d_min − d_ref\|/d_ref | Survivor events with d_min ≥ max(0.05 r_H, 1.5 R); HD near-1.5, near-3 | ≤ 10⁻³ (S1) | Not qualified at R |
| A2 | Δa, Δe | Non-sensitive survivors | EXP-033 bounds (S2) | Not qualified at R |
| A3 | Per-tracer \|ΔC/C\| (Jacobi) | Non-sensitive survivors; absorbed windows excluded | median ≤ 10⁻⁷, max ≤ 10⁻⁶ (S3) | Not qualified at R |
| A4 | Absorption classification | Non-sensitive: every fixture. Sensitive and HR-R: Fisher exact on absorbed counts | exact; p ≥ 0.01 (S10) | Not qualified at R |
| A4t | Hit time and angle | Absorbed, non-sensitive | \|Δt_hit\| ≤ 10⁻³·R/v_hit; \|Δψ\| ≤ 10⁻³ rad (S11) | Not qualified at R |
| A5 | Robustness | Every fixture, every tracer, every R | zero non-finite states, zero fallback failures, zero unresolved steps (absorbing analogue of S8; point-mass S8 unchanged and separate) | Not qualified at R |
| A6 | Detection between steps | Every reference crossing of R and every reference event below 3 r_H | Each lies in a flagged step; the approach's first flagged step starts ≥ 2 r_H (S6); zero absorptions missed | Not qualified at R |
| A7 | Never-flagged tracers | HS-R, US-R | bitwise equal to CPU WH (S7) | Not qualified at R |
| RVa | Round trip of survivors, forward with R and backward with R = 0 | Non-sensitive survivors of HS-R (dev) or US-R (conf) plus HD survivors that were ever flagged | median ≤ 10⁻¹¹, max ≤ 10⁻⁹ (RV1) | Not qualified at R |
| RVm | Matched-decision RV | Same, restricted to fixtures whose forward and backward decisions all match naturally | RV1 bounds | Fallback not time-symmetric (termination input) |

**Qualified at R** means every row passes in Layers A and B on both the
development and confirmation sets, and K1–K3 below pass at R.

**Layer A** S2, S11 and A4t floors that EXP-037 found limited by the bulk at
16 steps are reported both ways, as in EXP-037. If Layer A fails only on
those floors while Layer B passes, the result is reported as bulk-limited,
not hidden.

### Seams (measured, no acceptance bound)

These are measured on round trips of all survivors in HS-R (development) and
US-R (confirmation), at every R, for D, DG-R1 and DG-R2.

- **Frequency.** Trigger-boundary crossings, forward/backward decision
  mismatches and the rate per crossing.
  - **Exact binomial (Clopper–Pearson) 95% intervals.** These are
    descriptive only: they assume crossings are independent, and crossings
    from one tracer are not.
  - **Tracer-clustered 95% intervals.** The primary uncertainty comes from a
    cluster bootstrap. Tracers are resampled with replacement, keeping each
    tracer's crossings together: 10,000 replicates, seed 43, percentile
    interval on the ratio estimator Σ mismatches / Σ crossings.
  - **Per-tracer distributions** of crossings and of mismatches, and the
    design effect: the clustered variance over the binomial variance.

  Both intervals are reported even when the count is zero. **A zero count is
  not zero risk.** In that case the report gives the clustered upper bound
  (and, for reference, 3/n), never "no mismatches occur".
- **Margins.** The forward and backward decision margins d̂ − r_f at each
  mismatch.
- **Magnitude.** At the mismatched step, the relative difference between the
  state taken and the state of the other decision. Round-trip error is split
  by whether the tracer had any mismatch.
- **Cumulative physical impact.** This is a labelled diagnostic, not a
  scored run. For each tracer with a mismatch, a forward twin is forced to
  take the other decision at that step. At the end of the window it reports:
  - Δa, Δe and ΔC_J against the unforced run;
  - Δd_min of the next approach;
  - any change in absorption classification or hit time.

  The distribution over tracers is reported with a bootstrap 95% interval on
  its median and maximum.
- **Modelled scenario, not a measurement.** The report includes a
  **modelled** count of mismatches and classification flips for one million
  tracers over 100 periods. It scales the measured crossings per tracer, and
  uses the clustered interval's lower and upper bounds as the range. It
  assumes the population's crossing statistics match HS-R and US-R. Every
  table and sentence that quotes it is labelled "modelled scenario". A
  modelled count of zero is never reported.

### Fallback attempts and rejected work

An **attempted** step is one where a fallback was computed, whether or not
it was used. For D, DG-R2 and D_ref every attempted step is accepted, failed
or unresolved.

**DG-R1.** DG-R1's symmetric rejection computes the fallback before it
decides. In the existing `step_dg()`:

- `fallback_seg()` runs first;
- a rejected attempt increments only `gl_rejected`;
- a failed attempt sets `failed` before `flagged_steps` is recorded.

Every workload selector (P1, P2, `s_window_workload` for the frame
benchmark, and A2) keys on `flagged_steps`. **EXP-040's DG-R1 cost figures
therefore left out rejected work.** Those results are sealed and unchanged.
EXP-043's report states this limit when it compares against them.

**Counting in EXP-043:**

- The log records `fallback_attempted`, `fallback_accepted`,
  `fallback_rejected` and `fallback_failed` separately, together with
  substeps, solves and sweeps for accepted and for rejected work.
- They are reported per candidate, R, set and fact class.
- `flagged_steps` keeps its old meaning, the steps whose fallback result was
  taken. Decision and seam statistics use it.

**Cost includes rejected work.** P1, P2 and Stage 3 select their workload by
**attempted** steps:

- **P1:** the timed set is every attempted step. Rejected attempts are
  timed, and reported as a class of their own and inside each distance
  class.
- **P2:** the simultaneous population is the attempted set of the busiest
  step, by attempted count.
- **Stage 3:** a rejected tracer is gathered, read back, computed,
  re-encoded and written back like an accepted one. The written-back state
  is its WH trial. The transfer and re-encode cost of rejected tracers is
  reported as its own line.

**Unit tests** check two things on constructed steps:

- `fallback_attempted` = accepted + rejected + failed;
- the workload selectors include rejected attempts.

### Cost thresholds

| ID | Measurement | Bound |
|---|---|---|
| K1 | One base step of 4,096 simultaneous attempted encounters, 16 threads (P2) | ≤ 16.7 ms |
| K2 | Slowest single attempted step at that R, single thread (P1, all development fixtures) | ≤ 16.7 ms |
| K3 | Complete 1080p frame, per-frame batched fallback at K = 8 physics steps per frame (Stage 3) | p95 ≤ 16.7 ms in each of five 30 s trials |

**Frozen estimators.** These run under controlled load, and each run records
its load sample.

- **K1:**
  - 20 untimed warm-up repetitions of the base step, then 200 timed
    repetitions;
  - wall time from the dispatch of the first tracer to the join of the last,
    on a fixed thread pool built before timing;
  - the gated statistic is the **p95 of the 200** (nearest-rank). The median
    and p99 are reported;
  - one run per (candidate, R).
- **K2:**
  - each attempted step is timed single-threaded: one untimed warm-up
    execution, then 5 timed executions from the same start state;
  - the step's time is the **median of its 5**;
  - the gated statistic is the **maximum** of those medians over all
    development attempted steps at R. The ten slowest steps are listed with
    their facts.
- **K3:**
  - 20 untimed warm-up frames, then five 30 s trials;
  - each trial's p95 is the nearest-rank p95 of its frame times;
  - the gate needs **all five** trial p95s ≤ 16.7 ms. Trials are not pooled
    and none is dropped;
  - reported: the median and maximum of the five trial p95s, the pooled p50,
    p99 and maximum, and stalls over 33.4 ms;
  - a trial under uncontrolled load is repeated once. If it is still
    uncontrolled, it is reported as such and counts as a failure.

Also reported without a bound:

- P1 by closest-approach class (< 0.2, 0.2–1, 1–5 r_H, deep HD);
- P2 for every k on 1 and 16 threads;
- K3 at K = 1 and 64, with p50, p99 and maximum;
- every ratio to D.

## Stages

**Stage 0 · Reference qualification** (above).

**Stage 1 · Development:**

- A1–A7, RVa and RVm on HS-R, HR-R, R39-R and HD-dev;
- facts on FX;
- seams on HS-R;
- P1 and P2 at every surviving R, under controlled load: no other process
  above 5% CPU over a 10 s sample, and no GPU compute clients.

**Termination**, evaluated once Stage 1 is complete. Any one condition ends
the experiment, and the confirmation set stays unseen.

- **T1 · not symmetric:** for both DG-R1 and DG-R2, RVm fails at every
  surviving R.
- **T2 · too expensive:** for both DG variants, K1 or K2 fails at every
  surviving R.
- **T3 · no reference:** Stage 0 drops every radius.
- **T4 · budget:** a stage exceeds its compute budget. Stage 0 has 4 h,
  Stage 1 has 8 h and Stage 2 has 6 h of wall time on the reference machine.
  Partial results are reported as partial.

**Stage 2 · Confirmation.** Each (candidate, R) pair that passed every
development row and K1–K2 runs A1–A7, RVa, RVm and the seam measurements on
US-R and HD-conf. Pairs that did not pass are not run, so the held-out set
is spent only on contenders. D runs on the same pairs as the comparator.

**Freeze before confirmation:**

1. After Stage 1, and before any candidate touches US-R or HD-conf, a commit
   records the frozen revision of the candidates and the scorer. That
   covers `cosmos_reference::hybrid`, the fixture generators, the
   `abs-stage2` runner and its scoring code, all at that revision.
2. The list of (candidate, R) pairs that go to confirmation is committed in
   the same commit.
3. Stage 2 runs only from that revision. The runner refuses to start on any
   other revision, and refuses if the crates are dirty.
4. A change to candidate or scoring code after the freeze needs a new
   experiment ID. Report-only formatting may change, and that change is
   listed as a deviation.

**Release of confirmation outputs:**

- Detailed outputs go first to `research/archive/EXP-043/stage2/blinded/`.
  These are per-fixture values, seam lists, and the withheld Stage 0
  reference.
- While Stage 2 is running, only the runner's completion and integrity
  summary is read: counts run, failures to run, and hashes.
- Scoring and the detailed outputs are released together, once every
  confirmation run has finished.

**Stage 3 · End-to-end frame.** This runs at each R where at least one DG
variant passed K1 and K2. It uses `cosmos-viewer --encounter-bench` at
1920×1080 with no vsync, under controlled load:

- 1,000,000 ring tracers plus the 4,096 HS-R slots;
- K ∈ {1, 8, 64};
- modes: no encounter work, and per-frame batched fallback for D, DG-R1 and
  DG-R2;
- 20 warm-up frames, then five 30 s trials per configuration.

**Real components:**

- GPU step;
- flag compaction and count readback;
- gather and readback;
- CPU fallback on 16 threads, from the gathered states decoded to f64;
- **re-encoding**: each surviving tracer's f64 result is converted on the
  CPU into the polar state, parameters and clock with `polar_init`'s
  arithmetic, unchanged;
- upload and scatter;
- render.

Each component is timed separately.

**Synthetic components, reported separately:**

- **The flagged workload.** The S window's flagged set and its start states
  come from the CPU prototype and cycle through the steps, as in EXP-040.
  The GPU's own f32 trigger does not select them. The count that the GPU
  trigger would have flagged on the same steps is reported beside it.
- **Absorbed tracers.** The production kernel has no removed state, and
  adding one would change production physics. The harness writes a parked
  record for absorbed tracers, and its cost is reported as its own line.

Accuracy is not scored in Stage 3.

## Decision rule

1. **Qualified.** Each tested radius is qualified on its own evidence.
   - A (candidate, R) pair that is qualified at R is recommended to
     architectural review as an encounter-fallback candidate for absorbing
     scenarios **at that tested radius only**.
   - A pass at one radius implies nothing about another radius, larger or
     smaller, and nothing about an untested radius between two passes.
   - R_min, if quoted, is descriptive: the smallest **tested** radius at
     which the pair qualified. It is not a claim that the pair qualifies at
     every R ≥ R_min.

   The recommendation states:
   - the point-mass S8 status (EXP-040's failures stand);
   - the seam measurements and their extrapolation;
   - every synthetic component in the cost.

   No production adoption.
2. **Several qualify.** The pair with the lowest K3 p95 is preferred at each
   R. Ties go to the lower seam rate.
3. **None qualifies.** The report gives the first failing row, the radius,
   the population and the fact class for each candidate. If only
   non-encounter departures fail, the report says so. That would point to a
   router for unbound and invalid steps, not to the fallback.
4. **Every case:**
   - the seam rate stays an open question for review, not a tolerance;
   - ADR-029 stays deferred;
   - moon dragging stays disabled;
   - thresholds, S8 and production defaults are unchanged;
   - there is no automatic follow-up.

## Predictions

- **P-a.** Stage 0 qualifies HS-R and US-R at all four radii. At least one HD
  cell at c = 1 ± 10⁻⁴ is sensitive.
- **P-b.** DG-R1 and DG-R2 pass A5 at every R, on both sets. The R39-R
  tracers are absorbed or pass before any step needs N > 16,384.
- **P-c.** DG-R1 and DG-R2 pass RVa and RVm at every R. D fails RVa, from
  BS asymmetry, as in EXP-037.
- **P-d.** A6 passes for every candidate. The deep class is detected inside
  one flagged step at every κ.
- **P-e.** Deep-class P1 median cost for DG is within 30× D's at
  R ≥ 0.2 r_H and within 300× at 0.05 r_H. K1 and K2 pass for DG-R2 at every R.
- **P-f.** At R ≥ 0.2 r_H, DG-R2's K3 p95 is within 2× D's at K = 8.
  Re-encoding and scatter of 4,096 records add ≤ 0.5 ms.
- **P-g.** Seams: mismatches occur for DG-R1 over HS-R at each R (at least
  one in total). DG-R2's rate per crossing is no higher than DG-R1's. No
  mismatch changes an absorption classification.
- **P-h.** Facts: every non-encounter departure on FX lies more than
  100 r_H from the moon, with no F-close. DG-R1 and DG-R2 integrate those
  steps without failure, and D_ref agrees with them.
- **P-i.** Outcome: rule 1 for DG-R2 at 0.2, 0.5 and 1.0 r_H, each
  qualified on its own evidence.
- **P-j.** DG-R1 has rejected attempts at every R. Counting them raises its
  P2 cost at 4,096 by at least 5% over a count of accepted steps alone.

## Handling rules

These are as in EXP-037, EXP-040 and EXP-042:

- non-convergence, cap overflow and non-finite values fail the fixture;
- a step left unresolved fails A5;
- exploratory and post-hoc analyses are labelled;
- a timing run under uncontrolled load is repeated, or reported as such;
- deviations are recorded in the report;
- sealed files are not edited;
- missing samples count as failures.

When criteria disagree, every one is reported, and qualification needs all
of them.

## Producer work needed before Stage 0 (no production physics)

1. **`cosmos_reference::hybrid`:**
   - split `invalid_trials` into F-inv and F-unb-trial;
   - add F-unb-start and the per-step fact record;
   - add the attempted, accepted, rejected and failed counters;
   - add an attempted-step workload selector, keeping the existing selectors
     for EXP-040 reproduction;
   - add the forced-decision twin, used for diagnostics only.

   Existing numerics are unchanged: no existing field changes meaning, and
   unflagged steps stay bitwise equal to WH.
2. **`cosmos_reference::encounter`:**
   - radius sweeps of the S, R and R39 generators;
   - the HD designed-pass builder and its R5‴ check;
   - the US-R generator at seed 20261219, checked unused before
     registration.
3. **`cosmos-bench encounter-proto abs-stage0 | abs-stage1 | abs-stage2`,**
   with fresh output paths under `research/archive/EXP-043/`.
4. **`cosmos-viewer --encounter-bench`:**
   - a radius option;
   - the re-encoding path through `polar_init`'s arithmetic;
   - parked records for absorbed tracers;
   - five-trial timing.

Unit tests cover:

- bitwise WH on unflagged steps;
- fact classification on constructed unbound, invalid, close and mixed
  steps;
- the attempted-count identity, and selectors that include rejected
  attempts;
- confirmation generators that are disjoint from `confirm_fixtures()` and
  from the development set;
- the re-encode round trip, f64 → polar → f64, within f32 precision.

**Coordination.** Heavy CPU work (Stage 0 onward) and any GPU timing wait
for agreement with EXP-046's session, so the controlled-load windows do not
overlap.

## Reproduction

- `cosmos-bench encounter-proto abs-stage0 --out-dir research/archive/EXP-043/stage0`
- `cosmos-bench encounter-proto abs-stage1 --out-dir research/archive/EXP-043/stage1`,
  with P1 and P2 run on an idle machine
- `cosmos-bench encounter-proto abs-stage2 --out-dir research/archive/EXP-043/stage2`
- `cosmos-viewer --encounter-bench --radius R --schemes D,DG-R1,DG-R2 --trials 5 --out research/archive/EXP-043/frame-R.json`

**Hardware:** Ryzen 7 9700X (16 threads), RTX 5060 Ti on Vulkan. The driver
is recorded per run.

**Revision:** each run records a clean revision of the producer commit. Any
dirty state comes from other sessions' untracked files, and is listed.
