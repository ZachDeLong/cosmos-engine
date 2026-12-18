# EXP-040 · Symmetric D: Gauss–Legendre fallback, switching reversibility, certificate observation, bulk accuracy and frame budget

Status: **pre-registered** (2026-12-18). Committed before any confirmatory
run. This is [ADR-028](../../decisions/ADR-028.json) option 2, chosen by Zach
on 2026-12-18.

The prototype (`Scheme::Dg` in `cosmos_reference::hybrid`) and an
**exploratory pilot** on EXP-037's disjoint pilot fixtures came first. The
pilot output is in `research/archive/EXP-040/pilot/`. Part B was diagnosed
exploratorily on S 3888 (`research/archive/EXP-040/diagnostic/`).

EXP-037, EXP-039, their implementations, thresholds and results are
unchanged. EXP-041 and above belong to other sessions.

## Candidates

All candidates use EXP-037's bulk (CPU f64 WH at 16 steps per inner orbit,
bitwise when unflagged), its 5 r_H trigger estimate, the fixture's moon
radius and the same scoring code.

| Id | Fallback | Subdivision | Switching rule |
|---|---|---|---|
| **DG** | 4-stage Gauss–Legendre collocation (order 8), fixed-point stage iteration to round-off, moon-relative coordinates | Time-symmetric: the smallest N = 2ᵏ (≤ 16,384) whose own collocation path satisfies N ≥ h/(η·τ_min), η = 0.25, τ_min = min \|ρ\|/√(\|v_ρ\|² + 2Gm/\|ρ\|) over stage points and endpoints | Trial (D's rule) |
| **DG-R1** | as DG | as DG | Symmetric rejection: when the trial estimate is inside 1.01 r_f, compute the fallback and accept it only if its own pair (start, end, path) is inside r_f |
| **DG-R2** | as DG | as DG | Conservative band: the fallback when the trial estimate is inside r_f·(1 + 10⁻³) |
| **DG-F** | as DG | Fixed N = 256 | Trial |
| D (EXP-037) | BS 10⁻¹¹ | adaptive | Trial |
| D_ref, WH | as EXP-037 | | |

Pilot basis:

- **Fixed subdivisions failed.** Collocation did not converge on the
  deepest passes: 7, 4, 2 and 2 runs failed at N = 16, 64, 256 and 1,024.
- **Symmetric subdivision had no failures.** It needed 17–30 substeps per
  flagged step, its round trip was at most 1.3–3.8×10⁻¹², and it passed the
  encounter-isolated checks against BS 10⁻¹³.
- **Choice of method.** GL12 cost more and gave nothing over GL8. η = 0.25
  balances cost and margin.
- **Switching rules.** No mismatch occurred in the pilot round trips for
  any rule.

## Part A · Symmetric fallback

- **A1, scored as in EXP-037.** For every candidate:
  - Layers A and B;
  - S3, S4, S5, S6, S7, S8, S10 and S11;
  - RV1 and RV2;
  - the eligibility gates.
  The fixtures, references, bounds and populations are EXP-037's,
  unchanged.
- **A2, fallback-only reversibility.** For each flagged base step of DG on
  the RV1 population, the fallback alone runs forward over the step and
  back, with no switching. Reported:
  - the relative position error, as median, maximum and distribution;
  - the fraction of steps where the forward and backward runs chose
    different N.
- **A3, matched-decision RV1.** RV1 is computed on the fixtures whose
  forward and backward trigger decisions all matched naturally. No
  decision is replayed.
- **A4, nonlinear solve and cost.** For DG and DG-F:
  - collocation solves, sweeps per solve, the largest sweep count,
    non-converged solves, substeps and the largest N;
  - CPU cost per flagged step against D (P1).

## Part B · Switching reversibility

- **B1.** S 3888 is reproduced for D and for every DG variant. The exact
  forward and backward step data are recorded:
  - start states;
  - WH trial endpoints;
  - trigger estimates and their distance from r_f;
  - selected methods;
  - the backward return error.
- **B2.** Seam statistics on round trips of all 4,096 S tracers, for D, DG,
  DG-R1 and DG-R2 (radius 0):
  - mismatched decisions;
  - trigger-boundary crossings;
  - the mismatch rate per crossing;
  - the forward decision margin d̂ − r_f;
  - the backward margin;
  - round-trip errors, split by whether any mismatch occurred.
- **B3.** The report distinguishes two properties:
  - identical-endpoint symmetry: the same decision on reversed identical
    data. The sampled estimator and the certificate both have it;
  - reversibility of the complete numerical map, which needs the backward
    step to see the same data.
- **Constraint.** Scored runs never replay recorded forward decisions.

## Part C · Formal verification in observation mode

Codex's Verus-verified `skip_cubic` is ported, without changing its integer
arithmetic, to `cosmos-bench`. It is fed with:

- moon-relative endpoints and tangents h·v_ρ, in units of r_f/8192;
- coordinates rounded to nearest, with one unit added to the margin.

That added unit covers the rounding of the four control values, whose
effect on the cubic is ≤ 0.65 units.

It decides nothing in any scored step. For each base step of DG's forward
runs on the scored fixtures, recorded:

1. the sampled trigger's decision on the trial pair;
2. the certificate's decision (skip or refine) on the same trial pair (an
   exact-cubic statement only);
3. a physical-bridge variant (unverified, this experiment's own extension).
   It is the separating-axis test on the accurate fallback endpoints, with
   margin A·h²/8 + 1 unit, where A bounds each component of relative
   acceleration on a path outside r_f:
   A = Gm/r_f² + 2GM·ρ_max/(\|r_m\| − ρ_max)³,
   ρ_max = max endpoint distance + A·h²/8 (iterated);
4. the truth: the minimum moon distance over the step from an accurate
   integration of the same start state.

**Reported:**

- unsafe skips or misses (truth < r_f, but no fallback or a skip), per
  method;
- refine (uncertain) rates;
- decision disagreements;
- S 3888 step 331 in both directions.

**Synthetic cases:**

- Codex's 64 quadratic witnesses, run through the ported sampled
  estimator;
- 48 near-grazing passes whose true minimum is r_f·(1 + δ), with
  δ ∈ {−10⁻², −10⁻⁴, +10⁻⁴, +10⁻²}, speed ∈ {0.05, 0.3}, s = ±1, and three
  phases of t_c within a step.

The proof is not assumed to cover the physical trajectory or S 3888.

## Part D · Bulk accuracy before the trigger

For every reference event in G, C, F and X (d_min ≥ 0.05 r_H, non-sensitive)
and in S, at the start t_trig of the first flagged DG step of that
approach:

1. **D1, state error at t_trig** against the reference (BS 10⁻¹⁴, moon
   relative), relative to the reference d_min, for each bulk:
   - WH16 (unchanged comparator);
   - corrected WH16, using EXP-038's InA input transform C5 with FULL
     output C5⁻¹(P(x)) at t_trig (operators from `732da58`);
   - WH1024 (64 times the step).
2. **D2, d_min lost before the trigger:**
   \|d_min(D_ref from the bulk state at t_trig) − d_min(D_ref from the
   reference state at t_trig)\| / d_ref, for each bulk. It is compared with
   S1's 10⁻³.

**Constraints:**

- The S1, S2 and S11 thresholds and the WH16 comparator are unchanged.
- Corrected WH16 is an additional experimental bulk. It is evaluated only
  up to t_trig, where the corrector series is still justified.

## Part E · Performance under controlled load

- **Controlled load.** Timing runs start only when no other process
  exceeds 5% of total CPU over a 10 s sample, and the GPU shows no compute
  clients beyond the desktop. Each run records the sample.
- **P1–P4** are as in EXP-037, for D, DG and DG-R1.
- **Frame budget, measured in `cosmos-viewer`.** At 1080p:
  - 1,000,000 ring tracers plus the 4,096 S tracers, rendered every frame;
  - K ∈ {1, 8, 64} physics steps per frame;
  - the S window's flagged workload cycled through the steps.

  Three modes:
  1. **None:** the existing path, no encounter work.
  2. **Per-step synchronous fallback:** each physics step is its own
     dispatch, followed by compaction and readback, the CPU fallback on
     16 threads, and writeback.
  3. **Per-frame batched fallback:** one dispatch of K steps, then one
     compaction and readback, the CPU fallback for all K steps' flagged
     work, and one writeback.

  Reported: frame time (p50, p99, max), and its GPU physics, compaction and
  readback, CPU fallback, writeback and render parts. In modes 2 and 3 the
  records written back are the gathered ones (as in EXP-037). The cost is
  real; GPU physics of flagged tracers is not meaningful.

## Decision rule

1. **Eligibility** is EXP-037's, unchanged: Layer B S1, S2, S10 and S11;
   Layer A S3, S6, S7, S8 and S10; and RV1.
2. **If any DG variant is eligible,** recommend the eligible variant with
   the lowest P2 cost at 4,096 simultaneous encounters (16 threads) for
   architectural review (ADR-029, provisional). No production adoption.
3. **If none is eligible, but the best variant passes every gate except
   RV1, and A3's matched-decision RV1 passes,** the fallback is
   time-symmetric and the remaining obstacle is the switching seam.
   Recommend the next experiment: a changeover whose two sides agree at
   the seam, for example C's smooth split with the symmetric GL inner
   integrator.
4. **If the fallback itself fails A3 or Layer B,** recommend a regularized
   symmetric inner integrator. Sundman-time Gauss–Legendre is the
   example.
5. **Always:** moon dragging stays disabled, and thresholds are not
   changed.

## Predictions

- **Y1.** DG passes Layer B, S3, S6, S7, S8 and S10.
- **Y2.** DG-F fails S8: collocation does not converge on the deepest
  passes.
- **Y3.** A3: DG's round trip meets RV1 on matched-decision fixtures; D's
  does not.
- **Y4.** Full RV1 fails for DG (rule Trial) at S 3888, as for D.
- **Y5.** DG-R1 removes the S 3888 mismatch. No rule reaches zero
  mismatches over the 4,096 S round trips.
- **Y6.** A2: fallback-only round trips are ≤ 10⁻¹² at maximum. Forward and
  backward choose the same N in ≥ 99% of steps.
- **Y7.** DG's median CPU cost per flagged step is ≥ 2× D's.
- **Y8.** The sampled trigger misses at least one synthetic
  between-sample near-graze. The certificate and the bridge variant make
  no unsafe skip on scored or synthetic cases. The certificate refuses to
  skip at least twice as often as the trigger flags.
- **Y9.** D2: WH16 loses more than 10⁻³ of d_min before the trigger in at
  least half of the G/C/F/X events below 0.2 r_H. Corrected WH16 reduces
  the D1 state error at t_trig at least tenfold in median.
- **Y10.** Per-step synchronous fallback at K = 64 exceeds 16.7 ms per
  frame at the median. Per-frame batched fallback stays below 16.7 ms at
  p99 for D at K = 8.
- **Y11.** Outcome: rule 3.

## Handling rules

These are as in EXP-037.

- Non-convergence or non-finite values fail the fixture.
- Exploratory diagnostics (S 3888) and post-hoc analyses are labelled.
- A run under uncontrolled load is repeated or reported as such.

## Reproduction

- `cosmos-bench encounter-proto run-sym --out-dir research/archive/EXP-040`
  runs Parts A–D and P1–P4.
- `cosmos-viewer --encounter-bench --out research/archive/EXP-040/frame.json`
  runs Part E.
- Both use the committed producer.
