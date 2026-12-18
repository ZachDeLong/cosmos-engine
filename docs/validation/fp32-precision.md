# FP32 drift: precision study report (EXP-032)

**Verdict.** Almost all of the long-horizon f32 error comes from one
component, the Kepler drift. Two f32 changes to the drift remove it:

- **X-D:** angle-addition trigonometry with hi/lo constants.
- **X-E:** a state that stores the Kepler energy residual instead of
  rebuilding it every step.

With both changes, the complete original validation passes **A1–A9 on seed
20261217**. A6 per-tracer |Δa|/a p99 is 3.4×10⁻⁵ against a 10⁻⁴ bound, and
A8 Jacobi growth is ×1.05 against a ×2 bound. The GPU time is 1.34× the
baseline.

On the unseen seed 90210417 the candidate passes A1, A6 and every GPU clause
of A8. A8 still fails, because the **CPU f64 WH reference's own** Jacobi
median reaches 1.04×10⁻⁸ at 2,000 periods against the 10⁻⁸ bound.

Under the pre-registered decision rule that is an accuracy failure. The cost
is also above the 1.2× allowed for partial adoption. **The baseline
`wh_polar` therefore stays the default.** X-D+X-E is kept as an opt-in
kernel and is not adopted. The original A6 and A8 failures stand unchanged.

- Protocol, committed before any run: [fp32-precision-protocol.md](fp32-precision-protocol.md) (`bc25c37`)
- Producer code: `9bea721` (lab, candidates, runner) and `9b3eb9d` (lanes rerun and viewer option)
- Generated tables and figures: [research/archive/EXP-032/results.md](../../research/archive/EXP-032/results.md)
- Full rerun: [research/archive/EXP-032/rerun/results.md](../../research/archive/EXP-032/rerun/results.md) and `unseen-seed-90210417.json`
- Hardware: RTX 5060 Ti (Vulkan, driver 621.47), Ryzen 7 9700X, Rust 1.100.1

## What the error is made of (Part 1)

The lab kernel ran the polar step in f64 registers. Each of six components
was switched between the baseline f32 code and f64:

| Id | Component |
|---|---|
| C | Clock |
| P | Phase accumulation |
| V | Velocity update |
| D | Kepler drift |
| K | Kick |
| I | Parameters |

The lab checks its own setup:

- With every switch at f32 it reproduces the baseline kernel **bitwise**,
  enforced by a test.
- With every switch at f64 it agrees with CPU f64 WH to roundoff:
  10⁻¹⁶ per step, growing as t^1.5.

All runs below use the 32,768-tracer screening set S, against CPU f64 WH,
out to 8,000 moon periods.

| Run | J8 | G | EB | AP | Δλ p99 (rad) |
|---|---:|---:|---:|---:|---:|
| all-f32 (= baseline) | 2.0×10⁻⁷ | 4.43 | 3.3% | 1.7×10⁻⁴ | 0.87 |
| all-f64 | 1.1×10⁻⁸ | 0.98 | 1×10⁻⁹ | 7×10⁻¹² | 4×10⁻⁸ |
| only D in f32 | 2.4×10⁻⁷ | 6.81 | 2.8% | 1.7×10⁻⁴ | 0.87 |
| only D in f64 | 5.6×10⁻⁸ | 1.03 | 0.8% | 5.1×10⁻⁶ | 0.02 |

Column definitions:

- **J8:** median relative Jacobi drift on S at 8,000 periods.
- **G:** J8 divided by the median at 1,000.37.
- **EB:** worst band-mean eccentricity bias.
- **AP:** p99 of per-tracer |Δa|/a.
- **Δλ p99:** p99 of the per-tracer longitude difference from CPU f64 WH.

Shares of the f32 excess, measured by injecting one component in f32 into an
otherwise f64 kernel:

| Component | J8 | EB | AP |
|---|---:|---:|---:|
| C clock | 0.0% | 0.1% | 0.1% |
| P phase | 0.0% | 5.2% | 0.8% |
| V velocity | 0.5% | 3.0% | 2.6% |
| **D drift** | **120%** | **86%** | **101%** |
| K kick | 23% (constant offset, no growth) | 0.7% | 0.5% |
| I parameters | 2.9% | 0.1% | 0.1% |

The drift is dominant for all three metrics. Everything else is negligible
except K. K's Jacobi share is a flat floor, not drift: the output positions
come from the kick's hardware-trig angle, and Jacobi is measured from those
outputs. The six shares sum to 147%, 95% and 105%, all within the predicted
factor-2 band. J8 overshoots 100% because D's injection alone (an otherwise
f64 kernel) drifts more than the all-f32 kernel.

Doing the drift in native f64 alone passes A6 and A8 on S, but costs
**44×** (1.83 ns per tracer-step).

**Mechanism.** Two separate f32 effects live inside the drift.

1. **Biased hardware trigonometry.** GPU f32 `sin`/`cos` are hardware
   approximations, accurate to about 3.4×10⁻⁷, ten times f32 rounding. Their
   norm is biased: the mean of sin² + cos² − 1 is −1.5×10⁻⁷. The drift
   rotates the eccentricity vector with them every step, so e shrinks
   systematically. That is the band-eccentricity deficit A6 caught. (These
   probe values come from
   [the pilot probes](../../research/archive/EXP-032/results.md#pilot-probes).)
2. **Energy rebuilt from rounded residuals.** The baseline recomputes the
   Kepler energy residual Δi from (δr, u, w) at every drift and rebuilds
   (δr, u, w) afterwards. Each round trip rounds the energy at ulp(w) ≈ 10⁻⁹,
   a random walk that grows the Jacobi drift (A8) and dephases resonant
   libration (A6 per-tracer).

## Candidates (Part 2), each alone, then combined

All runs use the full G1 configuration (10⁶ tracers, seed 20261217, to
8,000.29). A6 and A8 are computed by the original formulas. Costs are device
time from timestamp queries, with three repetitions agreeing within ±0.5%.

| Candidate | Kind | A6 | A8 | J8 | EB | AP | GPU time | Bytes/tracer |
|---|---|---|---|---:|---:|---:|---:|---:|
| baseline (frozen `wh_polar`) | — | FAIL | FAIL | 2.0×10⁻⁷ | 3.3% | 1.7×10⁻⁴ | 1.00 | 108 |
| X-I consistent constants | algebraic | FAIL | FAIL | 2.0×10⁻⁷ | 3.3% | 1.7×10⁻⁴ | 1.04 | 108 |
| X-C anchored kick angle | algebraic | FAIL | FAIL | 2.4×10⁻⁷ | 3.2% | 1.7×10⁻⁴ | 1.25 | 108 |
| X-P phase folding | algebraic | FAIL | FAIL | 2.0×10⁻⁷ | 3.1% | 1.7×10⁻⁴ | 1.04 | 112 |
| X-Pk compensated phase | compensated | FAIL | FAIL | 2.0×10⁻⁷ | 3.0% | 1.7×10⁻⁴ | 1.05 | 112 |
| X-V compensated u, w | compensated | FAIL | FAIL | 2.0×10⁻⁷ | 3.3% | 1.7×10⁻⁴ | 1.12 | 116 |
| X-D accurate drift trig | algebraic | FAIL | FAIL | 2.0×10⁻⁷ | 2.4% | 1.5×10⁻⁴ | 1.32 | 124 |
| **X-E Kepler-invariant state** | algebraic | FAIL | **pass** | 6.2×10⁻⁸ | 2.9% | 8.1×10⁻⁵ | 1.11 | 108 |
| X-I+X-C+X-P+X-D+X-E (predicted combination) | — | **pass** | **pass** | 2.7×10⁻⁸ | 0.15% | 7.7×10⁻⁶ | 1.51 | 128 |
| **X-D+X-E** (post-hoc) | — | **pass** | **pass** | 5.9×10⁻⁸ | 0.15% | 8.8×10⁻⁶ | **1.34** | 124 |
| X-M: drift in f64 (lab) | mixed | pass (S) | pass (S) | 5.6×10⁻⁸ | 0.8% | 5.1×10⁻⁶ | 44.5 | 128 |

**Ablations of the predicted combination.** Each row drops one option.

| Dropped | A6 | A8 | GPU time |
|---|---|---|---:|
| X-I | pass | pass | 1.67 |
| X-C | pass | pass | 1.38 |
| X-P | pass | pass | 1.50 |
| X-D | FAIL | pass | 1.25 |
| X-E | FAIL | FAIL | 1.49 |

X-D and X-E are each necessary, while X-I and X-P contribute nothing. X-C
halves the Jacobi readback floor (J8 from 5.9 to 2.7×10⁻⁸) by giving the
output positions an accurate angle. It does not change the dynamics.

The GPU times show that kernel cost is not additive. Removing X-I made the
kernel slower, 1.67× against 1.51×, which is consistent with a register or
occupancy change in the driver's compilation. That is noted here rather than
explained.

**How the selection rule applied.**

- **Helpful filter.** The rule was: ≥ 25% gain on a metric, no metric worse
  by more than 25%, cost ≤ 1.25×. Only X-E passed. X-D's gain was real
  (EB −27%), but at 1.32× it missed the 1.25× cap.
- **Pre-registered path.** That path therefore ends at X-E, which passes A8
  but not A6.
- **The predicted combination.** It was pre-registered as a prediction and
  passes both, but costs 1.51× against the 1.5× cap.
- **X-D+X-E.** I screened it **post-hoc**, after seeing X-D excluded on cost.
- **Strongest candidate.** The rule picks the strongest from "all screened
  configurations at ≤ 1.5×", so X-D+X-E is the cheapest that passes both. Its
  post-hoc origin is why the unseen-seed full rerun matters: it is the
  confirmatory test.

## Full rerun with X-D+X-E (Part 4)

The complete ring-lane protocol was rerun with every GPU run on X-D+X-E,
covering G0–G3 and the CPU WH and RK4 references. The standard output keeps
the original schema. The unseen seed is a separate supplement.

**Seed 20261217: A1–A9 all pass.**

| Criterion | Original (`wh_polar`) | Rerun (X-D+X-E) |
|---|---|---|
| A1–A5, A7, A9 | pass | pass |
| A2 lane centres | 0.6305 / 0.7635 / 0.8255 | 0.6295 / 0.7625 / 0.8255 (offsets −0.0005, −0.0006, 0.0000) |
| A6 band mean e (3:2 at 4,000.61) | −10.0% → **FAIL** | −0.3% |
| A6 per-tracer \|Δa\|/a p99, max over snapshots | 4.0×10⁻⁴ → **FAIL** | 3.4×10⁻⁵ |
| A8 GPU median at 8,000 | 2.0×10⁻⁷ | 5.8×10⁻⁸ |
| A8 growth 1,000.37 → 8,000 | ×4.22 → **FAIL** | ×1.05 |

The late 3:2 centre moved from 0.7635 to 0.7625. That is where post-hoc E1's
CPU f64 run put it (EXP-017), so the old f32 kernel was the outlier.

**Unseen seed 90210417, using its own 256-tracer subset and CPU f64 WH
reference.**

| Criterion | Result | Measurement |
|---|---|---|
| A1 | pass | Lanes at 0.6305, 0.7635 and 0.8255 with z −25.8 to −31.9; control max \|z\| 0.03 |
| A6 | pass | Band means within 0.9%; per-tracer \|Δa\|/a p99 max 3.1×10⁻⁵ |
| A8, GPU clauses | pass | Median ≤ 5.8×10⁻⁸ and p99 ≤ 3.0×10⁻⁷ at every snapshot; growth ×1.05 |
| A8, CPU-reference clause | **FAIL** | CPU f64 WH median **1.04×10⁻⁸ at 2,000 periods** (bound 10⁻⁸) |

The failing clause measures the reference, not the candidate. It is the
bounded WH truncation oscillation at 16 steps per inner orbit, and it is
identical whichever GPU kernel runs. I recomputed it independently in
[cpu-jacobi-check.txt](../../research/archive/EXP-032/rerun/cpu-jacobi-check.txt):

- seed 20261217: 2.9–8.2×10⁻⁹ across the snapshots;
- seed 90210417: 4.5×10⁻⁹–1.04×10⁻⁸.

The 10⁻⁸ bound was set with about 20% margin over seed 1 and does not hold
for every subset. The pre-registered rule nonetheless counts it.

## Decision (pre-registered rule, applied as written)

- **Accuracy pass:** no. A8 fails for the unseen seed through its CPU-reference clause.
- **Partial adoption:** no. It is allowed only at ≤ 1.2× cost, and X-D+X-E costs 1.34×.
- **Outcome:** keep the baseline `wh_polar` as the default ring kernel.
  Document the findings and proceed to encounter handling.

`wh_polar` is unchanged. X-D+X-E remains available as
`RingSim::new_x(…, XCfg::parse("X-D+X-E"))` and `cosmos-viewer --kernel
X-D+X-E` for experiments.

Adopting it would need a separate review. Two questions are open:

- Should A8's CPU-reference clause gate a GPU candidate at all, since it
  measures the reference's own truncation error?
- Is 1.34× acceptable?

Either answer belongs in a new pre-registered record. It must not come from
re-reading this one. See ADR-024.

## Cost (Part 3)

| Measure | Baseline | X-D+X-E |
|---|---:|---:|
| Device time per tracer-step (10⁶ tracers, 2,048-step dispatches) | 0.0413 ns | 0.0554 ns (1.34×) |
| Persistent bytes per tracer | 108 | 124 (+16 B: sin h and cos h as hi/lo f32 pairs) |
| Viewer, stress scenario (100 periods/s) | 3 × 20 s: 100.0 periods/s, 0 limited frames, p99 3.51–3.58 ms | 3 × 20 s: 100.0 periods/s, 0 limited frames, p99 3.33–3.36 ms |

**Viewer benchmark.** 1080p, 10⁶ tracers, existing Phase 2A bench, the two
kernels run back to back. Data:
[viewer-baseline.md](../../research/archive/EXP-032/viewer/viewer-baseline.md) and
[viewer-x-d-x-e.md](../../research/archive/EXP-032/viewer/viewer-x-d-x-e.md).

| Kernel | Scenario | FPS | p95 ms | p99 ms | Sampled physics ms/step | Render ms | Limited frames |
|---|---|---:|---:|---:|---:|---:|---:|
| baseline | interactive | 732–821 | 2.06–2.57 | 2.89–3.43 | 0.407–0.417 | 1.04–1.11 | 0 |
| baseline | stress | 550–559 | 3.27–3.33 | 3.51–3.58 | 0.177–0.179 | 1.00–1.05 | 0 |
| X-D+X-E | interactive | 841–893 | 1.81–1.99 | 2.54–2.84 | 0.449 | 0.835 | 0 |
| X-D+X-E | stress | 566–569 | 3.12–3.13 | 3.33–3.36 | 0.150 | 0.84 | 0 |

**Viewer cost criterion: met.** The stress scenario holds 100 periods/s with
zero limited frames, and p99 is well under 1.5× the baseline.

The viewer numbers do not resolve the 1.34× kernel difference:

- At 5–6 steps per frame, the sampled physics time is dominated by dispatch
  overhead and render contention, not kernel arithmetic.
- The baseline ran first in this session, with higher render times than the
  Phase 2A record (1.0–1.1 ms against 0.84 ms). That is session drift.

The device-time measurement above is the cost figure. In the viewer, the
difference is invisible.

## Predictions scorecard

| Prediction | Outcome |
|---|---|
| C negligible on all metrics | **held** |
| P < 50% on J8, negligible on EB, **dominant** on AP | J8 and EB held; **AP wrong** (0.8%) |
| V 10–50% on J8 | **wrong**: 0.5%, negligible |
| D dominant on J8 and EB, < 50% on AP | J8 and EB held; **AP wrong** (D is ~100% of AP) |
| K negligible on J8 and EB | EB held; **J8 wrong** (23%, as a constant readback floor) |
| I negligible on J8 and EB, 10–50% on AP | J8 and EB held; **AP wrong** (0.1%) |
| Additivity within ×2 on J8 | **held** (J8 sum 147%; EB 95%, AP 105%) |
| all-f64 floor: J8 ≤ 2× CPU, AP ≤ 10⁻⁵ | **held** (J8 equal to CPU; AP 7×10⁻¹²) |
| Largest single gains: X-D on EB, X-P/X-Pk on AP, X-E on J8 | X-D on EB held (−27%); **X-P/X-Pk on AP wrong** (no effect); X-E on J8 held (−74%) |
| X-I and X-C < 25% everywhere | **held** |
| X-V < 20% gain | **held** (no effect) |
| The 5-option combination passes A8 | **held**; it also passed A6, which was not predicted |

My error model put a large share of the error into the phase and velocity
accumulation. Both are in fact negligible. The drift's internal arithmetic
was underweighted: the rebuilt energy and the biased trig dominate.

## Rejected approaches and why

| Approach | Why rejected |
|---|---|
| X-I consistent per-tracer constants | No measurable effect. Parameter rounding is 0.1–2.9% of the error. |
| X-P phase folding, X-Pk compensated phase | No effect. Phase rounding is negligible even with \|φ\| ~ 100 rad. |
| X-V compensated velocity updates | No effect. The drift rebuilds u and w every step, so the compensation is discarded, as predicted. |
| X-C integer-anchored kick angle | No dynamical effect at 1.25× cost. It only lowers the Jacobi readback floor. |
| X-D alone | Improves EB, but the energy random walk remains. |
| X-E alone | Passes A8, but trig-biased e decay keeps A6 failing. |
| Native f64 drift (X-M) | Passes on S, but costs 44×. f64 runs at 1/64 rate on this GPU, and f64 transcendentals are software. |
| Enforcing Jacobi conservation | Not tried, by protocol. X-E stores the Kepler energy, which the kicks change through the force law, so Jacobi remains an independent check. |

## A compiler behaviour worth knowing

The NVIDIA Vulkan compiler applies algebraic simplification to WGSL f32
arithmetic. It folds `(a + b) − a` to `b` and `s − (s − a)` to `a`, even
across stored intermediates and a multiply by a runtime 1. It accepts bitcast
round trips unchanged.

TwoSum therefore silently returned an error term of zero. X-Pk and X-V first
came out bit-identical to the baseline. WGSL has no `precise`/NoContraction.

Forming the sum and the second difference as `fma(a, one, b)` and
`fma(−bp, one, s)`, with `one` passed at launch, defeats the rewrite while
keeping identical rounding. A GPU test now checks that TwoSum stays exact over
20,000 random-magnitude pairs, so a driver change cannot silently disable it
(`crates/cosmos-gpu/tests/wh_x.rs`). Any future compensated arithmetic in
WGSL needs the same guard.

## Assumptions and limitations

- **Single platform.** One GPU, driver and backend. The trig bias and the
  folding behaviour are properties of this driver. ASM-003 still applies.
- **One timestep.** The study was run at 16 steps per inner orbit only. The
  rerun's G2 runs (32 and 64 steps) passed A4 with X-D+X-E.
- **Lab-run A8.** For lab runs A8 is evaluated over S (32,768 tracers)
  instead of 10⁶. Screen and rerun runs use all 10⁶.
- **Lab timing.** Lab configurations were timed with 128-step dispatches
  instead of 2,048, to stay under the Windows driver watchdog. They also
  carry an f64 carrier: the all-f32 lab costs 3.6× the baseline.
- **X-E stores (Δi, e cos E, e sin E, φ).** Kepler energy is exactly
  conserved by a Kepler drift, which is part of the WH splitting. It is not
  conserved by the full system, so this is not a projection onto an
  invariant.
- **Kernel interface.** The candidate kernel shares buffers and the
  diagnostics layout with the baseline. Moon-mass edits and the encounter
  flag work unchanged.

## Deviations from the protocol

1. **X-D memory.** The protocol planned one norm-optimised f32 pair for
   (sin h, cos h), 8 B. A single f32 pair cannot reach a small norm error for
   small h: the measured worst case was 5.7×10⁻⁸. That would be a constant
   per-tracer norm error, i.e. a systematic e drift. X-D therefore uses hi/lo
   pairs, 16 B.
2. **Compensated arithmetic.** X-Pk and X-V needed the FMA guard above. The
   protocol did not anticipate the compiler rewrite.
3. **X-D+X-E.** It was screened post-hoc. The ablations of the
   pre-registered combination were run as specified.
4. **Viewer benchmark.** It used the existing Phase 2A bench: 3 × 20 s per
   scenario, not the five 30-second trials in the scientific requirements.
5. **Unseen-seed scope.** The supplement does not repeat A7 (RK4) for the new
   seed. The protocol asked for A6 and A8 there.

## Reproduction

```powershell
$D = "research/archive/EXP-032"
cargo build --release -p cosmos-bench -p cosmos-viewer
target/release/cosmos-bench precision probe  --out-dir $D/probe
target/release/cosmos-bench precision lab    --out-dir $D/lab --tag main
target/release/cosmos-bench precision screen --out-dir $D/screen --tag singles
target/release/cosmos-bench precision time   --out-dir $D/time --tag singles
target/release/cosmos-bench precision screen --out-dir $D/screen --tag combos --configs "X-I+X-C+X-P+X-D+X-E,X-D+X-E"
target/release/cosmos-bench precision time   --out-dir $D/time --tag combos --configs "baseline,X-I+X-C+X-P+X-D+X-E,X-D+X-E,lab:,lab:D"
target/release/cosmos-bench precision screen --out-dir $D/screen --tag ablations --configs "X-C+X-P+X-D+X-E,X-I+X-P+X-D+X-E,X-I+X-C+X-D+X-E,X-I+X-C+X-P+X-E,X-I+X-C+X-P+X-D"
target/release/cosmos-bench precision report --out-dir $D
target/release/cosmos-bench lanes --out $D/rerun/phase2b-lanes.json --fig-dir $D/rerun --kernel X-D+X-E --unseen 90210417
target/release/cosmos-viewer --bench --out $D/viewer/viewer-baseline.json
target/release/cosmos-viewer --bench --kernel X-D+X-E --out $D/viewer/viewer-x-d-x-e.json
```

Run times on this machine:

| Step | Time |
|---|---|
| CPU reference on S | ~30 s per step |
| Lab (16 runs) | ~5 min |
| Each screen run | ~25 s |
| Full rerun | 7 min |

Use a clean checkout at or after `9b3eb9d`. The tracked Phase 2B baselines
and figures are never written by these commands.
