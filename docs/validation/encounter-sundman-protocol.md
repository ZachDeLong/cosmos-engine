# EXP-042 · Sundman-time symmetric fallback for option D

Status: **pre-registered** (2026-12-18). This was committed before any
confirmatory run. Zach approved it on 2026-12-18, following
[EXP-040](encounter-symmetric-d.md) and the deferred
[ADR-029](../../decisions/ADR-029.json).

**What this experiment tests.** It is bounded. Can a Sundman-time
Gauss–Legendre fallback do all of the following at once?

- **Recovery.** Recover EXP-040's 39 point-mass failures.
- **Symmetry.** Keep D's reversibility.
- **Cost.** Stay within a frame budget.

After it, the work returns for architectural review. No follow-up
experiment starts automatically.

**What stays as it was:**

- EXP-037, EXP-039 and EXP-040: their implementations, protocols,
  thresholds and results.
- S8 and every eligibility gate.
- Production defaults.
- Moon dragging stays disabled.
- No irreversible fallback is introduced.
- The Verus certificate is not used. It stays observational, as in
  EXP-040, and is not rerun here.

**Exploratory work before this protocol:**

- The prototype (`Scheme::Ds` in `cosmos_reference::hybrid`).
- Two exploratory pilots in `research/archive/EXP-042/pilot/`:
  - `pilot-ds`: EXP-037's disjoint pilot fixtures;
  - `pilot-deep`: 252 designed single-step passes with impact parameters
    10⁻¹ to 10⁻⁷ r_H. Their truth is an independent Kepler split, checked
    against BS 10⁻¹³ and 10⁻¹⁴.
- Neither pilot uses the regression tracers or the confirmation fixtures.

## Method

**State.** DS integrates the moon-relative state, extended with elapsed
physical time: Z = (ρ, v_ρ, t − t₀).

**Fictitious time s.** Integration runs in s, with
dt/ds = τ(ρ, v_ρ) = \|ρ\|/√(\|v_ρ\|² + 2Gm/\|ρ\|). This is the local
passage time, the quantity DG used to size its substeps. Near a deep pass
τ ≈ \|ρ\|^{3/2}/√(4Gm). Equal steps in s therefore put the substeps at
periapse.

**One base step [t, t1]:**

1. **Step count.** From the step's own start, count the s-steps of length
   σ needed to cover \|t1 − t\| of physical time. That count is m. The
   crossing point within the last step comes from cubic Hermite
   interpolation of T(s). If a σ-step does not converge, σ is halved, at
   most three times, and that is logged.
2. **Subdivision.** N is the smallest power of two ≥ m, and at most
   nmax.
3. **Endpoint synchronization.** Solve Δs so that N steps of Δs cover
   exactly \|t1 − t\|. The solver is Newton's method with slope N·τ(end),
   a secant fallback and bracketing. It converges when
   \|T_N − \|h\|\| ≤ 10⁻¹³\|h\|.
   - **Noise floor.** On ill-conditioned near-radial paths T_N has a
     round-off floor. If three iterations bring no improvement, the best
     Δs is kept, provided its residual is ≤ 10⁻⁶\|h\|. Otherwise the step
     fails with reason "synchronization". Every residual is recorded.
4. **Runs and integrator.** The accepted run detects minima and, forward
   only, surface crossings, exactly as DG does. Each solve uses 4-stage
   Gauss–Legendre collocation (order 8), a symmetric method, with stages
   warm-started from the previous equal step. Its end state is reported
   at t1.
5. **Backward steps.** A backward step selects m, N and Δs from its own
   start in the same way. Nothing is replayed.

**Finite safety limits:**

- nmax = 4,096 s-steps (failure reason "cap");
- 100 sweeps per collocation solve;
- 3 halvings of σ;
- 64 synchronization iterations plus the noise-floor rule;
- non-finite values (failure reason "non-finite").

Each failure is logged by reason: not converged, synchronization, cap,
non-finite.

**Pilot basis** (exploratory, `pilot-deep.md`, single-thread):

- **σ = 0.4 versus the Kepler split.** σ = 0.4 matches σ = 0.1–0.2 against
  the split within 10⁻¹² r_H at 0.1 r_H. σ = 0.8 is 100× worse there.
- **N.** N stays ≤ 256 down to 10⁻⁷ r_H, where DG-R2 fails beyond its
  16,384 cap from 10⁻² r_H.
- **Cost.** Deep steps take 2–5 ms median, against DG-R2's 24 ms at
  10⁻² r_H.
- **Synchronization failures.** Designed passes with nominal impact
  parameter ≤ 10⁻⁶ r_H at low speed fail it. Their true periapse is about
  10⁻¹² r_H (gravitational focusing). This is expected to show in U-D and
  is not tuned away.

## Candidates

All use EXP-037's bulk, trigger and scoring.

| Id | Fallback | Switching rule |
|---|---|---|
| **DS** | Sundman-time GL8, σ = 0.4, nmax = 4,096 | Band: the fallback when the trial estimate is inside r_f·(1 + 10⁻³), as DG-R2 |
| D (comparator) | BS 10⁻¹¹ | Trial |
| DG-R2 (comparator) | EXP-040's uniform symmetric GL8, η = 0.25, ≤ 16,384 | Band 10⁻³ |
| D_ref, WH | as EXP-037 | |

## Stage 1 · Regression, symmetry and cost

The stage is decisive and cheap. It runs first.

**1a. Regression (R39).** The 39 S tracers that failed S8 under DG-R1 and
DG-R2 are listed in `research/archive/EXP-040/posthoc/posthoc.md`. DS, D,
DG-R2 and D_ref each run every one of them over its full window, with
radius 0. Reported per tracer:

- failure and its reason;
- flagged steps, N (largest), collocation solves, sweeps;
- synchronization iterations and largest residual;
- σ halvings;
- the slowest flagged step.

**Independent accuracy.** On every flagged DS step, DS's end state is
compared with a Kepler split from the same start state:

- the split is the moon-centred exact universal-variable drift with the
  planet's tide as kick, drift–kick–drift, 2¹⁴ substeps per base step;
- the split's own error is \|split(2¹⁴) − split(2¹⁶)\|.

Also reported:

- DS's closest approach against D_ref's;
- the end-of-window planet-centred (a, e) against D_ref, for information.
  These passes are collisional, so their end states are sensitive.

**R39 passes** if all 39 complete without failure, and every flagged DS
step agrees with the split within max(10⁻⁶ r_H, 10 × the split's own
error).

**1b. Symmetry.**

- **A2, fallback-only round trips.** Over every flagged DS step on RV1's
  population (as in EXP-040 A2) and on R39, DS's fallback runs forward and
  back alone. Reported:
  - the relative position error, as median, maximum and the count above
    10⁻¹²;
  - steps where the forward and backward N differ;
  - the relative difference of forward and backward \|Δs\|;
  - synchronization residuals and noise-floor stops in each direction.

  This separates:
  - endpoint synchronization: both runs land on the same physical times;
  - subdivision selection: both choose the same N;
  - the symmetry of the collocation map.
- **A3, matched-decision RV1.** For D, DG-R2 and DS, RV1 is computed on
  the fixtures whose forward and backward decisions all match naturally.
  No decision is replayed.

**1c. Cost, under controlled load.** Measured as in EXP-040 Part P: no
other process above 5% of CPU over a 10 s sample, and no GPU compute
clients. For D, DG-R2 and DS:

- **P1:** CPU cost per flagged step by closest-approach class, single
  thread, median and maximum. The R39 deep steps are added as their own
  class.
- **P2:** one base step of 1 to 16,384 simultaneous encounters on 1 and
  16 threads.

**Early termination.** It is evaluated once Stage 1 is complete. Either
condition ends the experiment, and Stages 2 and 3 are not run.

- **T1 · reversibility lost:**
  - DS's A3 matched-decision RV1 fails EXP-037's RV1 (median > 10⁻¹¹ or
    maximum > 10⁻⁹); or
  - A2's forward and backward N differ in more than 1% of steps.
- **T2 · prohibitively expensive:**
  - DS's P2 at 4,096 simultaneous encounters on 16 threads exceeds one
    60 fps frame (16.7 ms); or
  - DS's slowest single flagged step in P1 (including R39) exceeds
    16.7 ms. One tracer's step cannot be split across threads.

## Stage 2 · Eligibility and unseen confirmation

**2a. Eligibility (EXP-037, unchanged).** For D, DG-R2 and DS, on
EXP-037's fixtures, references and populations:

- Layers A and B;
- S3, S4, S5, S6, S7, S8, S10 and S11;
- RV1 and RV2.

**Eligible** means Layer B S1, S2, S10 and S11; Layer A S3, S6, S7, S8 and
S10; and RV1.

**2b. Seams.** EXP-040 B2's statistics on round trips of all 4,096 S
tracers, for D, DG-R2 and DS:

- mismatches;
- crossings;
- the rate per crossing;
- margins;
- round-trip errors.

**2c. Unseen confirmation (`confirm_fixtures()`).** These fixtures are
never run before this stage.

- **U-S:** 4,096 point-mass shear tracers from S's generator with the new
  seed 20261218.
- **U-D:** 108 designed point-mass passes with periapse q·r_H:
  - q ∈ {10⁻², 10⁻³, 10⁻⁴, 10⁻⁵, 10⁻⁶, 10⁻⁷};
  - 1.05, 1.5 and 3 times the local escape speed;
  - s = ±1;
  - three periapse phases within a step.

  The design differs from the pilot's: here periapse is specified
  directly, not as a straight-line impact parameter.

**Confirmation passes if:**

- **C1:** DS has no failures on U-S or on U-D.
- **C2:** every flagged DS step of U-D, and of U-S tracers whose D_ref
  closest approach is below 10⁻³ r_H, agrees with the Kepler split within
  R39's tolerance.

**Reported for information:**

- DS's closest approach against the designed q and against D_ref;
- S7-style bitwise equality of never-flagged U-S tracers with CPU WH;
- the same failure counts for D and DG-R2.

**Always reported:** A4-style solver statistics and failure reasons for
every DS run.

## Stage 3 · Batched frame budget

Stage 3 runs only if all of these hold:

- Stage 1 did not terminate;
- DS is eligible (2a);
- R39 passes;
- confirmation passes.

It uses EXP-040's `cosmos-viewer --encounter-bench` at 1080p under
controlled load:

- 1,000,000 ring tracers plus 4,096 S tracers;
- K ∈ {1, 8, 64} physics steps per frame;
- no encounter work, and per-frame batched fallback for D and DS.

Reported: frame time (p50, p99, maximum) and its parts.

## Decision rule

1. **Terminated (T1 or T2):** DS is recorded as a negative result, with
   the measured cause.
2. **DS eligible, R39 recovered and confirmation passed:** DS goes to
   architectural review as the encounter fallback candidate, with its
   cost and frame budget. No production adoption.
3. **Otherwise:** report exactly which gate, regression case or
   confirmation case failed, and why.

**In every case:** return for architectural review (ADR-029). No
automatic follow-up experiment. Thresholds, S8, moon dragging and
production defaults are unchanged.

## Predictions

- **Z1.** R39: DS completes all 39 and agrees with the Kepler split.
- **Z2.** A2: DS's fallback-only round trips have a median ≤ 10⁻¹⁴, and
  forward and backward choose the same N in ≥ 99% of steps. A3: DS passes
  RV1.
- **Z3.** T2 is not triggered: P2 at 4,096 is ≤ 16.7 ms, and the slowest
  step is ≤ 16.7 ms.
- **Z4.** DS's median cost per flagged step in the deepest class
  (< 0.2 r_H, including R39) is ≥ 100× D's and ≤ ⅕ of DG-R2's.
- **Z5.** DS is eligible.
- **Z6.** Seams: DS's mismatch rate per crossing is no higher than
  DG-R2's in 2b.
- **Z7.** Confirmation: no DS failures on U-S or on U-D. U-D's designed
  periapses reach down to 10⁻⁷ r_H. The pilot's synchronization failures
  were at true periapses near 10⁻¹² r_H.
- **Z8.** If Stage 3 runs: DS's batched p99 at K = 8 is within 2× D's.

## Handling rules

These are as in EXP-037 and EXP-040:

- Non-convergence or non-finite values fail the fixture.
- Exploratory and post-hoc analyses are labelled.
- A timing run under uncontrolled load is repeated or reported as such.
- Deviations are recorded in the report.
- Sealed files are not edited.

## Reproduction

- `cosmos-bench encounter-proto ds-stage1 --out-dir research/archive/EXP-042/stage1`
  runs 1a, 1b and 1c (1c on an idle machine).
- `cosmos-bench encounter-proto ds-stage2 --out-dir research/archive/EXP-042/stage2`
  runs Stage 2.
- `cosmos-viewer --encounter-bench --schemes D,DS --out research/archive/EXP-042/frame.json`
  runs Stage 3.
- Pilots: `encounter-proto pilot-ds` and `pilot-ds-deep`.
