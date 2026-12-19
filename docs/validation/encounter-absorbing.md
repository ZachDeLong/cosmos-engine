# EXP-043 · Results: symmetric D under an absorbing moon surface

Status: **complete, failed (no candidate qualified at any tested radius).**
Protocol: [encounter-absorbing-protocol.md](encounter-absorbing-protocol.md),
sealed and committed (a1fee66) before any producer output existed.
Deviations are in
[producer-notes.md](../../research/archive/EXP-043/producer-notes.md),
notes 1–17. The results go to architectural review. Nothing here changes
production physics, ADR-029 (still deferred) or moon dragging (still disabled),
and no solver is promoted.

## Decision (rule 3: none qualifies)

No (candidate, R) pair passed every development row, so under the frozen
protocol:

- **Stage 2 did not run.** The confirmation set (US-R and HD-conf) was never
  run by any candidate and stays blinded. The Stage 0 reference values for
  it remain withheld in `stage0/blinded/conf-reference.json`, stable hash
  `c0ad979a9de56b56`.
- **No freeze commit was made.** A freeze is needed only when a pair goes to
  confirmation.

**The failing rows are the same for D, DG-R1 and DG-R2.** At every radius,
every Layer A failure lists the same fixtures, with the same counts, for all
three candidates. **Every Layer B row passes for every candidate at every
radius**. A6 has no Layer B row. Layer B is the candidate against D_ref on the same bulk and
trigger. So the choice of fallback does not cause the Layer A failures; the
cause sits upstream of the fallback, in work all three share. This matches
EXP-037's bulk floor at 16 steps per orbit. As the protocol requires, the
failures are reported as bulk-limited, not waived: qualification needs both
layers, and Layer A fails.

**First failing row for each candidate** (same for D, DG-R1 and DG-R2):

| R (r_H) | First failing row | Population and fact class | Other Layer A failures |
|---:|---|---|---|
| 0.05 | A1 (d_min), 116/133 | HS-R and R39-R survivors; genuine encounters | A2, A4, A4t, A6 |
| 0.2 | A1, 117/127 | HS-R, R39-R, HD near-1.5; genuine | A2, A4, A4t, A6 |
| 0.5 | A1, 109/111 | HD near-1.5 κ=1.05; genuine | A2, A4, A4t, A6 |
| 1.0 | A2 (Δa, Δe), 173/226 | HS-R and HD miss-4 survivors; genuine | A4, A4t, A6 (A1 passes) |

**Rows that pass in both layers for every candidate at every radius:** A3,
A5 and A7. RVa and RVm pass for DG-R1 and DG-R2. Under rule 3, the failures
are not only non-encounter departures: the first failing rows are on genuine
encounters. So the result does not point only at a router for unbound and
invalid steps.

## Results by stage

### Stage 0 · Reference qualification (8 s; `stage0/`)

All four radii were kept and every integrity check passed:

- the seeds differ;
- the HD-conf parameters are held out;
- no US-R state equals an HS-R state;
- R39 has 39 entries.

**HD cells excluded at one radius, in both sets:**

- **deep at 0.05 r_H:** R5 design error 3–9×10⁻⁹;
- **near-3 at 1 r_H:** the event count disagrees at the 3 r_H event
  radius, which coincides with the class's own pass distance.

**Other fixtures that failed qualification:**

- 1 HD-dev fixture at 0.2 r_H (a deep pass, design error 1.2×10⁻⁹);
- FX at 0.05 r_H (diagnostic only).

**Sensitive cells (EXP-036's 10⁻¹⁰ shadow rule):**

- graze-in-4 and miss-4 (c = 1 ∓ 10⁻⁴) at 0.05, 0.2 and 0.5 r_H;
- miss-2 and near-1.5 at some radii;
- none at 1 r_H.

### Stage 1 · Development (97 s; `stage1/`)

T1 (both DG variants fail RVm at every R) and T3 (Stage 0 drops every
radius) are not triggered.

**Reversibility, round trip forward with R and backward with R = 0:**

| Candidate | RVa (median ≤ 10⁻¹¹, max ≤ 10⁻⁹) | RVm |
|---|---|---|
| D | **fail** at every R: median 3.8–7.7×10⁻¹³, **max 2.63×10⁻⁵** | pass |
| DG-R1 | pass at every R | pass |
| DG-R2 | pass at every R | pass |

D's RVa failure is the BS asymmetry EXP-037 found. The DG variants are
time-symmetric on every survivor round trip, including absorbing scenarios.

**Layer A detail.** These failures are identical for all three candidates.

- **A4 (absorption classification).** It fails on non-sensitive grazes and
  near misses at κ = 1.05 and 1.5: 18 of 331 fixtures at 0.05 r_H, 12 at
  0.2, 8 at 0.5 and 15 at 1.0. On the sensitive cells, Fisher exact tests
  pass at every R (p from 0.75 to 1.0).
- **A4t (hit time and angle).** Bounded at 10⁻³·R/v_hit. Failures: 6 of 100
  absorbed fixtures at 0.05 r_H, 17 at 0.2, 22 at 0.5 and 102 of 150 at
  1.0. The smoke run found hit-time errors near 2.6×10⁻⁴ against bounds of
  3–5×10⁻⁶. EXP-037 found this S11 timing floor at 16 steps.
- **A6 (detection between steps).** One reference event per radius is not
  covered by a flagged step:
  - HD-dev miss-4 κ=1.5 s=−1 t_c=3.05 at 0.05 and 0.2 r_H;
  - miss-4 κ=3 at 0.5 r_H;
  - HS-R1 992 at 1 r_H.

  The trigger is shared by every candidate, so this is a detection gap
  upstream of the fallback. A6 is scored against the reference only (no
  Layer B row).

**Fallback attempts** (attempted = accepted + rejected + failed; zero
failures anywhere):

| R | DG-R1 rejected attempts (HS-R / HR-R / HD-dev) | Share of DG-R1 attempted steps |
|---:|---|---:|
| 0.05 | 723 / 4 / 5 | 1.13% |
| 0.2 | 705 / 4 / 0 | 1.16% |
| 0.5 | 697 / 4 / 5 | 1.19% |
| 1.0 | 674 / 4 / 3 | 1.21% |

Every rejected attempt is a BAND step with no F-close: a step in the
extended band that the protocol's F-close does not flag (producer notes 3
and 7). D, DG-R2 and D_ref never reject.

**Steps by fact combination.** These are in `stage1.md` and `stage1.json`,
by R, candidate, population and facts.

- The protocol classification (F-close only) and the extended
  classification (CLOSE or BAND) are both reported (producer note 7). Scored
  populations use the protocol classification.
- **Mixed steps** (UNB_TRIAL with CLOSE) and **non-encounter steps**
  (UNB_TRIAL or UNB_START with REFUSED, and no CLOSE) are listed per step:
  facts, both classes, starting distance, outcome, and agreement with D_ref
  and with the reference. The JSON holds 7,608 such rows.
- **Agreement:** the largest disagreement with D_ref over those steps is
  4.9×10⁻⁶; with the reference it is 1.1×10⁻³.

**Finding for review: a taxonomy gap.** The protocol classifies a step
whose drift is refused because the moon-relative start is unbound
(UNB_START, REFUSED) as **non-encounter**: F-close needs a drift prediction,
and a refused drift has none. But 195 of those step records start below
5 r_H, and 1,239 below 100 r_H.

- These are hyperbolic close passes of the moon (HD deep and miss cells at
  κ = 3, s = +1, and HS-R tracers), not distant departures.
- Under the protocol they are not in the genuine-encounter scored set.
- They are where the DG variants spend the most time (see Cost).
- **Was any scored population changed?** No. Producer note 7 is unchanged.

### Seams (HS-R round trips, 3,242–3,649 tracers and 4,684–5,531 crossings per R)

The exact (Clopper–Pearson) intervals are descriptive. The tracer-clustered
bootstrap (10,000 replicates, seed 43) is primary.

| R | D mismatches | DG-R1 mismatches | DG-R2 mismatches | DG-R2 exact upper 95% | 3/n for DG-R2 |
|---:|---:|---:|---:|---:|---:|
| 0.05 | 2 | 2 (clustered [0, 9.1×10⁻⁴]) | 0 | 6.7×10⁻⁴ | 5.4×10⁻⁴ |
| 0.2 | 2 | 2 (clustered [0, 9.7×10⁻⁴]) | 0 | 7.1×10⁻⁴ | 5.8×10⁻⁴ |
| 0.5 | 2 | 2 (clustered [0, 1.0×10⁻³]) | 0 | 7.4×10⁻⁴ | 6.0×10⁻⁴ |
| 1.0 | 1 | 2 (clustered [0, 1.1×10⁻³]) | 0 | 7.9×10⁻⁴ | 6.4×10⁻⁴ |

**When the count is zero, the clustered interval is not informative.** With
zero mismatches every bootstrap replicate is zero, so DG-R2's clustered
interval is [0, 0]. Its upper bound is therefore not taken as an
uncertainty estimate.

- **What stands in for it:** the exact upper bound and 3/n.
- **What the zero count means:** the observed count was zero. It does not
  mean the seam has zero risk.

**Magnitude and impact:**

- **Magnitude** at the mismatched step: 4.7×10⁻⁶ for D and 1.65×10⁻⁶ for
  DG-R1.
- **Impact on Δa** from the forced twin: median 1.2×10⁻⁶.
- **Classification flips:** none in any case.
- **Design effects:** 0.97–1.04. Clustering barely matters at these counts.

**Modelled scenario** (not a measurement): mismatches per million tracers
over the HS-R window:

| Candidate | Range |
|---|---:|
| DG-R1 | 0–2,227 |
| DG-R2 | 0–1,137 |
| D | 0–2,134 |

The ranges come from the clustered lower bounds and the upper bounds (exact
bounds for DG-R2).

### Cost (`time/`, 557 s under controlled load; T2 not triggered)

The workload is **attempted** steps, so DG-R1's rejected work is included.

| R | Candidate | K1 p95 of 200 (≤ 16.7 ms) | K2 slowest step, median of 5 (≤ 16.7 ms) | Passes K1 and K2 |
|---:|---|---:|---:|---|
| 0.05 | D / DG-R1 / DG-R2 | 3.34 / 71.7 / 71.9 | 0.16 / 38.1 / 38.0 | D only |
| 0.2 | D / DG-R1 / DG-R2 | 3.41 / 47.5 / 46.3 | 0.07 / 34.3 / 34.2 | D only |
| 0.5 | D / DG-R1 / DG-R2 | 3.01 / 12.1 / 12.2 | 0.05 / 37.9 / 38.0 | D only (DG fails K2) |
| 1.0 | D / DG-R1 / DG-R2 | 3.17 / 5.39 / 5.06 | 0.05 / 0.74 / 0.73 | all |

**Where the DG cost comes from.** At 0.05–0.5 r_H, every one of the ten
slowest DG steps is UNB_START|UNB_TRIAL|REFUSED:

- **Which steps:** the hyperbolic HD passes (miss-2 and graze-in-2 at
  0.05 r_H; deep at 0.2 and 0.5 r_H).
- **Cost:** about 34–38 ms each.
- **D on the same steps:** at most 0.16 ms.

These are the steps the taxonomy finding above calls non-encounter. At
1 r_H the surface absorbs those passes first. The slowest DG steps there are
deep CLOSE|SURF steps under 0.74 ms.

**P1 deep-class medians, DG against D:**

| R (r_H) | DG median | D median | Ratio |
|---:|---:|---:|---:|
| 0.2 | 18.2 ms | 4.1 µs | about 4,400× |
| 0.5 | 45 µs | 4.2 µs | 11× |
| 1.0 | 9.4 µs | 4.7 µs | 2× |

At 0.05 r_H the deep class was excluded in Stage 0.

**The load gate was amended before any timing** (producer note 17). The
first wait never started because WDDM lists every desktop process as a
compute client. The machine was idle throughout that wait. The run used the
amended gate: no other process above 0.36% CPU and GPU at 0%, before and
after.

### Stage 3 · End-to-end frame at R = 1 r_H (`frames-R1/`)

Stage 3 runs only where a DG variant passed K1 and K2, which is R = 1 r_H
alone. The setup:

- an RTX 5060 Ti on Vulkan at 1920×1080, no vsync;
- 1,000,000 ring tracers plus 4,096 HS-R slots;
- 16 fallback threads;
- 20 warm-up frames, then five 30 s trials per configuration;
- controlled load before and after.

**K3 passes for all three candidates:**

| Candidate | K = 8 trial p95, median / max (ms) | p99, max of trials | Stalls > 33 ms (5 trials) |
|---|---|---:|---:|
| D | 4.75 / 4.76 | 26.9 | 4 |
| DG-R1 | 4.87 / 4.87 | 37.1 | 626 |
| DG-R2 | 4.71 / 4.72 | 36.6 | 631 |

**Reported without a bound:**

- **K = 64.** p95 is 52.5 ms for D, 70.4 ms for DG-R1 and 68.9 ms for DG-R2.
- **K = 1.** p95 is 3.1–3.9 ms for every candidate.
- **The no-encounter baseline.** p95 is 1.40 ms at K = 1 and 8, and 4.11 ms
  at K = 64.

**The fallback work is bursty.** On average a K = 8 frame attempts 685–699
fallback steps, but the median frame attempts none. So p50 is unchanged, and
the cost appears in p99 and in the stalls:

- DG frames stall past 33 ms about 125 times per 30 s trial;
- D stalls 0–3 times;
- the CPU fallback peaks at 43.5 ms per frame for DG-R1 and 38.8 ms for
  DG-R2, against 30.8 ms for D.

**Writeback (real, measured per frame):**

- re-encoding through `polar_encode` plus parking: at most 0.46–0.53 ms;
- three scatter dispatches: at most 0.6–1.4 ms in total;
- at most 305 accepted and 88 parked records per frame (K = 64).

**Synthetic parts, reported separately:**

- **The workload.** The workload cycles the CPU prototype's attempted steps.
  The GPU trigger would have flagged 48–59 per frame on the same steps.
- **Parking.** Absorbed tracers are parked, because production has no
  removed state.

Accuracy is not scored in Stage 3.

## Predictions

| ID | Result | Detail |
|---|---|---|
| P-a | **held** | HS-R and US-R qualified at all four radii. Sensitive c = 1 ∓ 10⁻⁴ cells (graze-in-4, miss-4) occur at 0.05, 0.2 and 0.5 r_H. |
| P-b | **held (development only)** | DG-R1 and DG-R2 pass A5 at every R, with zero failures and zero cap overflows. The confirmation set was not run. |
| P-c | **held (development only)** | DG passes RVa and RVm at every R. D fails RVa (2.63×10⁻⁵). |
| P-d | **failed** | A6 misses one reference event per R, for every candidate. |
| P-e | **failed** | The deep-class DG/D ratio is about 4,400× at 0.2 r_H (prediction: within 30×). DG-R2 fails K2 at 0.05, 0.2 and 0.5 r_H and K1 at 0.05 and 0.2 r_H. |
| P-f | **held where tested (R = 1 only)** | DG-R2's K3 p95 is 0.99× D's. Writeback of 4,096 records was not exercised: at most 393 records per frame, re-encoding ≤ 0.53 ms, scatter ≤ 1.4 ms. Not run at 0.2 or 0.5 r_H (no K1 and K2 pass there). |
| P-g | **held** | DG-R1 has 2 mismatches at every R. DG-R2 has 0, which is no higher than DG-R1. No mismatch changes a classification. |
| P-h | **failed in part** | FX has no F-close step, every step completes without failure, and D_ref agrees to 5.2×10⁻¹³. But FX's non-encounter departures start as close as **2.49 r_H** (15 step records below 5 r_H), not beyond 100 r_H. FX's moon-relative pass is hyperbolic, so its drift is refused near the moon. |
| P-i | **failed** | No pair qualified at any R. |
| P-j | **failed in part** | DG-R1 has rejected attempts at every R (681–732, about 1.2% of its attempted steps). But the busiest step gains only 3 rejected tracers of 3,161 (0.09%), so counting rejected work cannot raise P2 at 4,096 by 5%. A run with accepted steps only was not made. |

## What architectural review gets from this

1. **Symmetry is established on development data.** DG-R1 and DG-R2 are
   reversible under absorption (RVa and RVm) at every tested radius; D is
   not.
2. **The fallback is not the accuracy limit at 16 steps per orbit.** In
   Layer B, the candidates match D_ref at every radius. In Layer A, all
   three fail identically against the reference: on d_min, elements,
   classification at 10⁻⁴ grazes, hit timing, and one detection miss per
   radius. Any fallback qualification at this bulk resolution needs the
   bulk and trigger changed first, or Layer A scored after the switch.
3. **DG's cost problem is one class of steps.** That class is moon-unbound
   (hyperbolic) close passes, which the protocol counts as non-encounter
   because the drift is refused. On them DG takes about 38 ms against D's
   0.16 ms. Elsewhere, DG's median per-step cost in each P1 distance class
   is within 2× of D's. The exception is the deep class at 0.5 r_H (11×),
   which includes those unbound steps.
4. **End to end at 1 r_H, the K3 gate passes but stalls rise.** DG adds
   about 125 stalls over 33 ms per 30 s at K = 8. That is a p99 regression
   K3 does not gate.
5. **Seam rates stay an open question, not a tolerance:**
   - DG-R2: zero mismatches observed, exact upper bound about 7×10⁻⁴ per
     crossing.
   - DG-R1: about 4×10⁻⁴ per crossing, with no classification flips.

These follow-ups are candidates for review to choose from; none starts
automatically:

- a bulk-resolution or trigger change before any fallback re-test;
- a class of its own for moon-unbound close passes, which may route to D
  or a dedicated hyperbolic step;
- a gate on frame-time p99 or on stalls.

## Limitations

- **Development data only.** Every qualification statement above rests on
  the development set. The confirmation set is unspent.
- **What the runs measured:**
  - CPU f64 prototypes of the fallback;
  - massless tracers;
  - one machine (Ryzen 7 9700X, RTX 5060 Ti, driver 621.47);
  - Stage 3 at one radius;
  - a synthetic flagged workload and parked absorption in the frame bench.
- **Dirty flags.** The `git_dirty` flag in the Stage 0, Stage 1 and timing
  metadata counts untracked paths: the stage's own output directory and
  logs. No crate, `Cargo.toml` or `Cargo.lock` file changed between the
  producer commit (9d38038) and any run. The binaries were built before
  that commit, from the same source. The Stage 3 run's tree was clean.
- **The million-tracer counts** are modelled scenarios that assume HS-R's
  crossing statistics.
- **EXP-040's DG-R1 cost figures** left out rejected work. See
  [encounter-symmetric-d-rejected-work.md](encounter-symmetric-d-rejected-work.md).
  The comparison here uses EXP-043's own attempted-step measurements.

## Deviations

These are listed in full in
[producer-notes.md](../../research/archive/EXP-043/producer-notes.md):

1. FX holds one fixture.
2. A drift's Unbound refusal is recorded as UNB_TRIAL plus REFUSED.
3. BAND is recorded as its own fact.
4. Disjointness is checked on parameters.
5. `polar_encode` copies `polar_init`'s arithmetic.
6. There is no "unresolved" outcome.
7. The protocol and extended classes are both reported.
8. A drift refusal is kept apart from an unbound endpoint.
9. EXP-040's rejected-work retrospective.
10–15. Operational definitions.
16. Smoke-run coverage.
17. The load gate was amended before any timing.

**Stage 2 not run.** This follows the registered rule, so it is not a
deviation.

## Reproduction

```
cosmos-bench encounter-proto abs-stage0 --out-dir research/archive/EXP-043/stage0
cosmos-bench encounter-proto abs-stage1 --out-dir research/archive/EXP-043/stage1
research/archive/EXP-043/controlled-load.ps1 -Dir time -Exe bench -Arguments encounter-proto,abs-time,--out-dir,research/archive/EXP-043/time
research/archive/EXP-043/controlled-load.ps1 -Dir frames-R1 -Exe viewer -Arguments --encounter-bench,--radius,1,--trials,5,--trial-secs,30,--out,research/archive/EXP-043/frames-R1/frames.json
```
