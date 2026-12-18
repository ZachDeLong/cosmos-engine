# Encounter handling: candidate architectures and tradeoffs

> **Update (2026-12-18).** Review answers:
>
> - **Moon radius:** approved, with an absorbing surface
>   ([ADR-026](../decisions/ADR-026.json)).
> - **Fallback:** a CPU f64 fallback is acceptable for the first prototype.
> - **Reversibility:** prioritized for conservative encounters.
> - **Prototype order:** D and E first.
>
> Results so far:
>
> - [EXP-036](validation/encounter-reference-v3.md) qualified the
>   reference for C, F and the absorbing families HS and HR.
> - [EXP-037](validation/encounter-options.md) found neither D nor E
>   eligible:
>   - one asymmetric switching decision broke both schemes' reversibility;
>   - E also missed accuracy on designed close passes.
>
> Option C is next ([ADR-027](../decisions/ADR-027.json), provisional).
> Moon dragging stays disabled.

Status: **for architectural review.** This document does not select or
implement a solver. Unrestricted moon dragging stays disabled until a solver
passes Part S of [EXP-033](validation/encounter-protocol.md), as amended by
[EXP-034](validation/encounter-reference-v2-protocol.md), against a
qualified reference.

Related: ADR-014 (detect before fallback), ADR-015 (defer independent
clocks), and [physical-scalability review 001](../research/reviews/physical-scalability-001/07-time-integration.md):
T1 is reversible switching (TRACE), T2 is power-of-two rungs, and D5/D-series
reserve clock and buffer fields.

## What the measurements say

All figures are from [EXP-034](validation/encounter-reference-v2.md),
measured against the qualified reference (families G, S, X and the R
horseshoes).

1. **The split, not the arithmetic, fails.** GPU f32 `wh_polar` and CPU f64
   WH at the same step agree within a few percent in every distance class.
   No precision change fixes encounters.
2. **The error grows sharply with closeness.** Median relative errors at 16
   steps per inner orbit:

   | Closest approach | Error | Effect of refining to 1,024 steps |
   |---|---|---|
   | ≥ 2 r_H | ~4×10⁻⁴ (Δe, Δa) | Fixed |
   | 0.2–1 r_H | 5–70% | Fixed (errors ~10⁻⁵–10⁻⁶) |
   | < 0.2 r_H | O(1) to O(100), with run failures | Not fixed (O(1)–O(10)) |

   Global refinement is a 64× cost on every tracer to fix the middle band
   only.
3. **Detection is nearly sufficient already.** The endpoint
   linear-closest-approach flag at 3 r_H caught every reference event in the
   qualified families (G 9/9, S 123/123, X 29/29). The one miss in the
   unqualified C family was a run that turned non-finite, because a kick
   left the orbit unbound. A trigger must also catch failures, not only
   distances.
4. **Coordinates matter.** Integrating the tracer relative to the moon cut
   the reference's Jacobi drift by 10⁵–10⁶ in f64. The same cancellation
   argument applies to any f32 encounter kernel: work in moon-relative
   coordinates near the moon.
5. **Point masses produce unphysical deep passes.** Over 2,000 periods, 30 of
   32 tracers at b = 2 r_H come within 10⁻³ r_H. Without a moon radius, a
   long-run solver spends its effort on collisions that should not exist.

## Options

Each option is described by four properties:

- **Accuracy:** expected behaviour against Part S, in the distance classes
  above.
- **Long term:** behaviour on S4, repeated encounters and Jacobi drift.
- **GPU fit:** divergence, data flow and memory.
- **S7:** whether non-encounter tracers stay bitwise on the default kernel.

### A. Global step refinement

| Property | Assessment |
|---|---|
| Accuracy | Fixes ≥ 0.2 r_H at 64× (1,024 steps); never fixes < 0.2 r_H. |
| Long term | Symplectic, unchanged. |
| GPU fit | Trivial. |
| S7 | No. |

Best kept as a bound, not a solution.

### B. Power-of-two rungs on the same WH split (review T2)

Flagged tracers take 2^k WH substeps with the moon ephemeris at sub-ticks.

| Property | Assessment |
|---|---|
| Accuracy | Behaves like A locally. Good for 0.2–2 r_H; insufficient below 0.2 r_H, because the Kepler-about-the-planet split itself fails there (EXP-034 WH 1,024 stays O(1)). |
| Long term | Not symplectic when tracers change rung often; edges at rung boundaries. |
| GPU fit | Good: counting sort by rung, one indirect dispatch per rung. Needs ephemeris as a function of time (review D-series). |
| S7 | Yes, if rung 0 is the default kernel. |

### C. Hybrid symplectic changeover (Mercury / MERCURIUS)

A smooth switching function K(r) between about 1 and 3 r_H moves the moon
interaction out of the kicks. Inside, the tracer–planet–moon subproblem is
integrated accurately (BS or IAS15).

| Property | Assessment |
|---|---|
| Accuracy | High at all distances if the inner integrator is accurate; deep passes cost many inner steps. |
| Long term | Symplectic for a smooth K (MERCURIUS); good on S4 in the literature. |
| GPU fit | Medium. Every flagged tracer needs a high-order adaptive inner integrator: divergent, register-heavy, and f32 accuracy unproven. f64 on this GPU costs about 44× (EXP-032), but only for flagged tracers. |
| S7 | Yes outside the changeover radius. |

The changeover radius and K are tuning choices that must be fixed before
validation.

### D. Reversible switching with step rejection (TRACE; review T1)

A time-symmetric trigger on start and end states. Flagged steps are rejected
and re-integrated accurately, on the CPU in f64 or on the GPU.

| Property | Assessment |
|---|---|
| Accuracy | Set by the fallback integrator: the EXP-034 reference qualifies, so CPU f64 BS reaches reference quality. |
| Long term | Time-reversible, without the changeover tuning of C; favourable on repeated encounters in the TRACE paper. |
| GPU fit | Good for the bulk, which is unchanged. Flagged tracers are compacted, read back, integrated on the CPU and written back. Latency and CPU throughput bound the simultaneous case: S puts 4,096 encounters in one window. A GPU fallback removes the readback but brings C's inner-integrator problem. |
| S7 | Yes. |

This is the review's recommended first experiment.

### E. Moon-centric Kepler drift inside the Hill sphere

Swap the dominant body: within a switch radius, drift the tracer on a Kepler
orbit about the moon and apply the planet's tide as the kick.

| Property | Assessment |
|---|---|
| Accuracy | Deep passes become a nearly two-body problem: few steps, exact Kepler drift, small moon-relative coordinates that suit f32 (point 4 above). Weakest near the switch radius, where neither body dominates. |
| Long term | Plain switching is not symplectic. It needs a reversible switch rule, as in D, or a smooth blend, as in C. |
| GPU fit | Best of the accurate options. It is the same kernel shape as today's polar WH, with a different central mass and origin, so it adds no high-order integrator and little divergence. |
| S7 | Yes outside the switch radius. |

### F. GPU encounter queue with a general adaptive integrator

Compact flagged tracers into a work list and run an adaptive per-tracer
integrator in a second kernel (BS, IAS15, or Radau in f32/df32/f64).

| Property | Assessment |
|---|---|
| Accuracy | As C's inner integrator. |
| Long term | Depends on the integrator; adaptive non-symplectic methods drift slowly, which matters for R-type tracers. |
| GPU fit | The queue machinery is reusable by B, C and E. The integrator itself is the hardest part to make accurate and fast in f32. |
| S7 | Yes. |

### G. Regularization (Levi-Civita, planar)

Regularize the moon term so that constant steps stay accurate down to
collision.

| Property | Assessment |
|---|---|
| Use | Only needed if passes far below 0.05 r_H are in scope. With a moon radius (H) they mostly are not. |
| Cost | Complex, and it adds a time transformation that conflicts with the integer clock unless confined to the inner problem. |

### H. Physical moon radius (absorb or collide)

This is a model decision, not a solver. Tracers entering R_moon are removed,
or handed to the collision work in Codex's contacts review.

| Property | Assessment |
|---|---|
| Accuracy | Removes the unphysical near-collisions that dominate long ensembles (point 5). |
| Validation | Makes S4's chaotic-ensemble test meaningful again. Requires new fixtures with a declared radius. |

## Pieces every option needs

- **Trigger.** Keep the 3 r_H endpoint flag. Add a predictive test, the
  time to closest approach within one step, so S6's "trigger before 2 r_H"
  holds for fast passes. Route non-finite or unbound outcomes to the
  fallback instead of leaving NaN. That closes the only miss seen.
- **Data flow.** Prefix-sum compaction of flagged indices (deterministic
  order) and indirect dispatch. Reserve per-tracer encounter state, as the
  review's buffer-field reservation proposes. Massive-body ephemeris must be
  queryable at any time, not only per step.
- **Moon edits and dragging (X).** Edits restart the two-body solution
  (TwoBody epoch). Any fallback must read the ephemeris after the edit. X is
  qualified in EXP-034 and is the regression family for this.
- **Validation path.**
  1. Score CPU f64 prototypes of B, D and E, plus C if the inner integrator
     is chosen, on EXP-034's qualified families with amended Part S.
  2. Then prototype the leading option on the GPU.
  3. Before C and F can be used, a further reference revision is needed
     (EXP-034, "what a further revision would need").

## Tradeoff summary

| | Deep passes (< 0.2 r_H) | 0.2–2 r_H | Long-term (S4) | GPU fit | Bulk untouched (S7) | Main risk |
|---|---|---|---|---|---|---|
| A refinement | ✗ | ✓ (64× everywhere) | ✓ | ✓ | ✗ | Cost |
| B rungs | ✗ | ✓ | ~ | ✓ | ✓ | Rung-boundary drift |
| C changeover | ✓ | ✓ | ✓ | ~ | ✓ | Inner integrator on GPU; tuning |
| D TRACE + CPU f64 | ✓ | ✓ | ✓ | ~ (readback) | ✓ | Simultaneous-encounter throughput |
| E moon-centric drift | ✓ | ~ (switch zone) | needs D-style switch | ✓ | ✓ | Switch-zone accuracy |
| F GPU adaptive queue | ✓ | ✓ | ~ | ~ | ✓ | f32 accuracy of a general integrator |
| G regularization | ✓✓ | — | ✓ | ~ | ✓ | Complexity; clock conflict |
| H moon radius | removes the regime | — | enables S4 | ✓ | ✓ | Model decision |

## Questions for review

1. **Moon radius.** Does the engine model a moon radius (H)? This changes
   which fixtures matter and whether G is needed.
2. **Fallback location.** Is a CPU f64 fallback (D) acceptable for the
   interactive viewer? The alternative is a GPU-resident path (E, or F with
   E as its integrator), with worst-case latency set by S's 4,096
   simultaneous encounters.
3. **Reversibility.** Is time-reversibility (D, or E with a reversible
   switch) required, or is a smooth changeover (C) acceptable for long-run
   science claims?
4. **Prototype order.** In what order should the CPU prototypes be scored:
   D and E first (cheapest to compare), then C?
