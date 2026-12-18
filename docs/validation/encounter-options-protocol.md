# EXP-037 · Encounter options D and E: CPU f64 prototypes, reversibility and fallback cost

Status: **pre-registered** (2026-12-18). Committed before any confirmatory
run.

The prototypes (`b4ba061`, `cosmos_reference::hybrid`) and an
**exploratory pilot** came first. The pilot ran on
`encounter::pilot_fixtures()`, which is disjoint from every EXP-033/036
fixture (`research/archive/EXP-037/pilot/`). It chose the settings below and
scores nothing here.

## Question

Zach's review decisions are the starting point:

- **ADR-026:** a configurable moon radius, with an absorbing surface.
- **Fallback:** a CPU f64 fallback is acceptable for the first prototype.
- **Reversibility:** prioritized for conservative encounters.
- **Prototype order:** D and E first, then C if warranted.

The experiment asks, on the families EXP-036 qualified (G, C, F, R
horseshoes, S, X, HS, HR):

1. How accurate are options D and E, and are they time-reversible?
2. What do a CPU f64 fallback beside the GPU ring cost in synchronization
   overhead, worst-case latency and simultaneous-encounter scaling?

**Affected records:** ADR-025 (deferred solver selection), ADR-014, ADR-026
and EXP-036. The decision is recorded as ADR-027.

## Candidates

The candidates share everything except how a flagged step is redone.

- **Bulk.** The production WH kick–drift–kick at 16 steps per inner orbit
  (Δt₁₆ = 0.16018), in CPU f64. Unflagged steps are bitwise CPU WH
  (`WhTracers`); a unit test checks this.
- **Trigger.** Time-symmetric. A trial WH step is taken. The step is flagged
  if either of these falls below **r_f = 5 r_H**: the closest-approach
  estimate between its two moon-relative endpoints (cubic Hermite
  interpolant at 33 points, plus the chord), or the trial is invalid
  (non-finite or unbound). A flagged trial is rejected.
- **Surface.** The fixture's moon radius R. Absorption is an irreversible
  event, detected inside flagged steps (never only at endpoints).

| Candidate | A flagged step is redone by |
|---|---|
| **D** | Adaptive Bulirsch–Stoer in moon-relative coordinates over the base step: relative tolerance 10⁻¹¹ on ρ and on v_ρ separately, moon on its exact two-body ephemeris. Minima and surface crossings come from radial turning points and endpoints in each accepted substep, located by bisection. |
| **E** | 16 symmetric substeps. If the trigger's estimate is below **r_s = 1 r_H**: drift–kick–drift with an exact universal-variable Kepler drift about the moon and the planet's tide as the kick, with minima and crossings found analytically on each conic. Otherwise: planet-centred WH substeps. |
| D_ref (scoring device, not a candidate) | D at tolerance 10⁻¹³, same bulk and trigger |
| WH (baseline) | Flag only, as EXP-034/036 |

Pilot basis for these settings, disjoint fixtures, 16 steps:

| Setting | Pilot finding |
|---|---|
| r_f = 5 r_H | S1 was 17/20 at 3 r_H and 20/20 at 5 r_H. Larger radii did not help (18/20) and raised the cost. |
| D tolerance 10⁻¹¹ | 10⁻⁹ had round-trip maxima of 5×10⁻⁶ |
| E ×16 | ×8 broke the S3 maximum (1.2×10⁻⁶) |
| r_s = 1 r_H | Equivalent to 0.5 r_H in the pilot; chosen because the moon's pull equals the tide there |

The pilot also showed something this protocol must handle. With the bulk
at 16 steps, S2's absolute floors on symmetric designed passes and S11's
timing bound are bulk-limited. True Δa ≈ 10⁻¹¹, but the bulk WH contributes
10⁻⁶–10⁻⁵, even with BS everywhere inside 30 r_H. Both pass at 1,024 steps.

No option that keeps the default bulk kernel (S7) can meet those floors. So
the protocol scores two layers:

- **end to end**, against the reference;
- **encounter-isolated**, against D_ref on the same bulk.

## Fixtures

These are EXP-036's fixtures, scored only in qualified families:

- G (14), C (20), F (8);
- R horseshoes (2), 2,000 periods;
- S, 256 reference tracers; all 4,096 for S7/S8;
- X (256);
- HS, 256 reference tracers; all 4,096 for S7/S8;
- HR (32).

Designed H passes are reported for information only, since H is
unqualified. Collisional point-mass fixtures stay excluded (V2). The
sensitivity flag is EXP-036's.

## Layer A · end to end against the qualified reference (BS 10⁻¹⁴)

Amended Part S at the production setting (16 steps), applied to D and E. WH
is reported alongside.

| Id | Population | Criterion |
|---|---|---|
| S1 | G, C, F, X events with d_min ≥ 0.05 r_H (first event if sensitive) | \|d_min − d_ref\| / d_ref ≤ 10⁻³ |
| S2 | Non-sensitive survivors. G, C, X: Δa, Δe. F: θ″ | EXP-033 bounds; θ″ as amended by EXP-036 |
| S3 | Non-sensitive survivors in G, C, F, S, HS | Median per-tracer \|ΔC/C\| ≤ 10⁻⁷; max ≤ 10⁻⁶ |
| S4 | R horseshoes | Every turnaround (local minimum of the moon distance at any distance; reference rerun with an unlimited event radius) matched in order. Each d_min within 1%, and each time within 1% of the mean reference spacing between turnarounds. |
| S5 | G, C, F at 16, 32, 64 and 128 steps | The S2-normalized error, \|x − x_ref\| / (S2 bound), is taken per fixture and observable (Δa, Δe; F: θ″). Its median over non-sensitive survivors falls with a fitted log-log slope ≥ 1.5 against Δt (declared order 2). At 128 steps the median is ≤ 1. |
| S6 | All reference events below 3 r_H | Each event time lies in a flagged step. The first flagged step of that approach starts at ≥ 2 r_H. |
| S7 | Never-flagged tracers among all 4,096 S and 4,096 HS | Bitwise equal to CPU WH |
| S8 | All fixtures plus all 4,096 S and 4,096 HS tracers | Zero non-finite states and zero fallback failures |
| S10 | HS non-sensitive: classification exact. HS sensitive and HR: Fisher exact on absorbed counts | Exact; p ≥ 0.01 |
| S11 | HS absorbed, non-sensitive | \|t_hit − t_ref\| ≤ 10⁻³·R/v_hit; \|ψ − ψ_ref\| ≤ 10⁻³ rad |

## Layer B · encounter-isolated against D_ref (same bulk and trigger)

The same S1, S2, S10 and S11 bounds are applied to each candidate's
difference from D_ref, over the same populations. These differences contain
only encounter handling.

As a fidelity check of D_ref, it is also scored against the reference with
the bulk refined to 1,024 steps (S1, S2, S11). That is reported, not gated.

## Reversibility

Each non-sensitive, non-absorbed point-mass fixture in G, C, F, S (256) and
X (256) is integrated forward over its window and back with −Δt, with no
surface. The measure is the relative position error of the round trip.

- **RV1.** Median ≤ 10⁻¹¹ and max ≤ 10⁻⁹.
- **RV2 (reported).** Fraction of base steps whose backward trigger decision
  differs from the forward one.

## Performance (Part P)

Hardware: Ryzen 7 9700X (16 threads), RTX 5060 Ti on Vulkan.

| Id | Measurement |
|---|---|
| P1 | CPU time per flagged base step, single thread. Median and worst over S, C, F and HS, by closest-approach class. |
| P2 | Simultaneous scaling: wall time of one base step for k ∈ {1, 16, 256, 4,096, 16,384} flagged tracers on 1, 4 and 16 threads. The tracers are copies of the S window's busiest-step flagged states. |
| P3 | GPU synchronization on a 1,000,000-tracer ring. Always-on cost: flag compaction plus a count readback with nothing flagged. Data movement: gather, readback, upload and scatter of N_f ∈ {1, 16, 256, 4,096, 16,384, 65,536} records. Median and p99 over 200 repetitions after 20 warm-ups, beside one `wh_polar` base step. |
| P4 | End-to-end per-step latency through the S window (625 steps), with the 4,096 S tracers inside the 1,000,000-tracer ring, synchronously each step: GPU step, compaction, readback of that step's actually flagged set, CPU fallback (16 threads), upload and scatter. Median, p99 and max, for D and E. |

In P3 and P4 the data movement and synchronization are real. The records
written back are the gathered ones, not re-encoded f64 results, so GPU
physics of flagged tracers is not meaningful in this harness.

## Decision rule

1. A candidate is **eligible** if it passes all of these: Layer B S1, S2,
   S10 and S11; Layer A S3, S6, S7, S8 and S10; and RV1.
2. If E is eligible, recommend E for a GPU-resident prototype under a new
   ID. The CPU f64 path stays the development fallback.
3. If only D is eligible, recommend D with a CPU fallback, provided P4's
   maximum per-step latency is ≤ 16.7 ms. Otherwise **C is warranted**.
4. If neither candidate is eligible, **C is warranted** (a new ID).
5. Layer A failures that WH, D and E share, and that disappear at 1,024
   steps, are attributed to the bulk. They are reported as
   bulk-limitations of the Part S bounds, not as candidate failures.
6. ADR-027 records the outcome as **provisional**. Production selection
   needs the GPU-resident stage. Moon dragging stays disabled until a
   solver passes the applicable gates end to end.

## Predictions

- **V1.** In Layer A at 16 steps, D and E pass S1 on G, C, F and X. Both
  fail S2 on at least one C fixture and S11 on at least one HS fixture
  (bulk-limited, rule 5).
- **V2.** Both pass Layer B.
- **V3.** RV1: E passes. D fails the maximum (tolerance-limited, near
  10⁻⁸). The WH baseline also fails the maximum.
- **V4.** S3 holds for D and E.
- **V5.** S10 holds for both on HS and HR. WH fails it.
- **V6.** P1: E's median cost per flagged step is at most a third of D's.
  D's worst step costs at least 10× its median.
- **V7.** P3: the always-on cost is ≥ 0.1 ms per synchronized step.
  Moving 4,096 records costs ≤ 2 ms.
- **V8.** P4: D's maximum per-step latency at the S window's busiest step
  is ≤ 16.7 ms.
- **V9.** E is eligible, so the outcome is rule 2.

## Handling rules

- A non-finite value or a fallback failure fails every criterion for that
  fixture.
- Thresholds are not changed after data are seen.
- Repeated GPU timings use medians. Another session's concurrent GPU work
  is checked before the timing runs, and reported if it cannot be
  excluded.

## Reproduction

`cosmos-bench encounter-proto run --out-dir research/archive/EXP-037`,
from the committed producer. Results go in a separate report.
