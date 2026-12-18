# Encounter options D and E: results (EXP-037)

**Verdict.** Under the pre-registered decision rule, **neither D nor E is
eligible, so option C (smooth changeover) is warranted** (rule 4).

- **D** missed eligibility on one gate only: reversibility (RV1).
- **E** also fails encounter-isolated accuracy on the designed close
  passes C.

Both handle absorption correctly and keep the non-encounter bulk bitwise
unchanged. Both pass the long-horizon horseshoe test.

A CPU f64 fallback beside the 1,000,000-tracer GPU ring stays within one
frame. D's worst step through 3,165 simultaneous encounters took
**13.4 ms** end to end.

- Protocol, committed before the run: [encounter-options-protocol.md](encounter-options-protocol.md) (`51a8125`)
- Producer: `b4ba061` (prototypes), `d81fc00` and `ec55628` (runner; see Deviations)
- Generated tables: [research/archive/EXP-037/results.md](../../research/archive/EXP-037/results.md); data: `baseline.json`
- Exploratory pilot: `research/archive/EXP-037/pilot/`
- Post-hoc analysis: `posthoc-reversibility.md`
- Run: 17 s, on a Ryzen 7 9700X (16 threads) and RTX 5060 Ti (Vulkan, driver 621.47). No other GPU work was running.

## Eligibility gates

| Gate | D | E |
|---|---|---|
| Layer B (vs D_ref, same bulk): S1, S2, S10, S11 | pass | **FAIL**: S1 18/19 and S2 0/6 on C |
| S3 Jacobi (median ≤ 10⁻⁷, max ≤ 10⁻⁶) | pass (worst max 3.1×10⁻⁷) | pass (worst max 4.5×10⁻⁷) |
| S6 detection (event in a flagged step that started at ≥ 2 r_H) | 274/274 | 274/274 |
| S7 never-flagged tracers bitwise equal to CPU WH | 903/903 (S), 903/903 (HS) | same |
| S8 robustness (reference sets and all 4,096 S and HS) | 0 failures | 0 failures |
| S10 absorption classification (HS, HR) | 220/220; HR 32/32 | 220/220; HR 32/32 |
| RV1 round trip (median ≤ 10⁻¹¹, max ≤ 10⁻⁹) | **FAIL**: median 1.7×10⁻¹³, max 2.6×10⁻⁵ | **FAIL**: median 1.5×10⁻¹³, max 2.6×10⁻⁵ |

Outside the gates:

- **S4 horseshoes, 2,000 periods.** All 25 and 45 turnarounds match, within
  1.6×10⁻⁴ in distance and 10⁻⁴ of the spacing in time (both schemes).
- **S5 convergence.** Slope 2.04 (D) and 1.84 (E). Both are within the S2
  bound at 128 steps.

**Fidelity of D_ref.** With the bulk refined to 1,024 steps, D_ref passes
S1, S2 and S11 against the reference in every scored family:

- G 7/7 and 7/7;
- C 20/20 and 6/6;
- F 8/8 and 6/6;
- X 27/27 and 248/248;
- HS: S11 on 47/47 absorptions.

The encounter handling therefore converges to the reference once the bulk
is accurate.

## What failed, and why

**Bulk-limited Layer A failures (rule 5).** At 16 steps per inner orbit,
D, E and D_ref fail the same criteria, and all pass at 1,024 steps:

- end-to-end S1 on C (15/20) and X (26/27);
- S2 on C (1/6) and X (236/248);
- S11 on every HS absorption (0/47).

The 16-step WH bulk carries 10⁻⁶–10⁻⁵ errors in Δa, and a few 10⁻⁴ in
relative position, into each encounter. Those exceed:

- the 10⁻⁸ floor on symmetric designed passes;
- 10⁻³ of a closest approach of 0.05–0.1 r_H;
- 10⁻³·R/v in hit time.

These are limits of Part S at the production step, not failures of D or
E. Any option that keeps the default bulk kernel (S7) inherits them. V1
predicted S1 would pass end to end; it did not.

**RV1 (both).** In 1 of 168,710 base steps (fixture S 3888, at the 5 r_H
trigger boundary), the backward pass took a different trigger decision from
the forward one. Each scheme then integrated that step with a different
splitting each way, which left a 2.6×10⁻⁵ round-trip error. This is the
known weakness of switching on a discrete, endpoint-based decision.

The post-hoc split (`posthoc-reversibility.md`) separates two causes:

| Scheme | Max round trip, decisions matched | Max, the one mismatched fixture |
|---|---|---|
| E | 2.4×10⁻¹¹ (would pass RV1) | 2.6×10⁻⁵ |
| D | 1.6×10⁻⁸ (still fails: BS is not time-symmetric) | 2.6×10⁻⁵ |

**E on designed close passes (Layer B).** E's encounter error against D_ref
on C is 10⁻⁷–10⁻⁵ in Δa, where S2's floor is 10⁻⁸. One catastrophic case is
post hoc diagnosed: C d=0.05 κ=3 s=+1, Δa off by 0.035.

That tracer's planet-centred orbit is unbound, so every trial WH step is
invalid. The prototype maps an invalid trial to the moon-centric split even
when the tracer is far outside the Hill sphere, where the tide dominates.
That is a design flaw of this E prototype. The 10⁻⁷–10⁻⁵ errors elsewhere
are the 16-substep split itself.

## Cost and synchronization (Part P)

- **P1, single thread.** A flagged base step costs a median of about 5 µs
  in both schemes, because most flagged steps are at 3–5 r_H. The worst
  step is about 0.5 ms (D 517 µs, E 379 µs). E is not 3× cheaper (V6).
- **P2, one base step for k simultaneous encounters, 16 threads.**

  | k | D | E |
  |---|---:|---:|
  | 256 | 1.4 ms | 0.9 ms |
  | 4,096 | 11.8 ms | 3.8 ms |
  | 16,384 | 39 ms | 19 ms |

  On one thread, 4,096 takes 55 ms (D) and 21 ms (E). Below about 256, the
  fixed cost of spawning 16 threads (about 1 ms) dominates.
- **P3, synchronization beside a 1,000,000-tracer ring.**
  - One `wh_polar` step takes 0.56 ms.
  - Compaction plus a count readback, which a CPU fallback needs every
    synchronized step even with nothing flagged, takes **0.20 ms** (p99
    1.3 ms).
  - Moving 4,096 records takes 1.16 ms (gather and readback 0.70 ms,
    upload and scatter 0.46 ms); 65,536 records take 5.6 ms.
- **P4, end-to-end per base step through the S window** (synchronous,
  16 threads, up to 3,165 flagged tracers at once):

  | Scheme | Median | p99 | Max |
  |---|---:|---:|---:|
  | D | 1.46 ms | 8.6 ms | 13.4 ms |
  | E | 0.91 ms | 7.9 ms | 23.5 ms |

  E's maximum is a single outlier: its CPU work peaked at 9.3 ms, so the
  remainder was synchronization or OS scheduling.

The viewer runs several base steps per frame. A synchronous CPU fallback
therefore costs at least 0.2 ms per synchronized step even when idle, and
is frame-bound once thousands of tracers are in encounter together.

## Predictions

| Prediction | Result |
|---|---|
| V1: S1 end to end passes; S2 (C) and S11 (HS) bulk-limited | **Partly**: S2 and S11 failed as predicted, but S1 also failed on C and X (bulk) |
| V2: both pass Layer B | **Did not hold** (E fails on C) |
| V3: RV1 — E passes; D and WH fail the max | **Did not hold**: E also failed, through the one asymmetric decision |
| V4: S3 holds for both | Held |
| V5: S10 holds for D and E; WH fails | Held (WH missed 47 HS absorptions and all 32 HR) |
| V6: E ≤ ⅓ of D per flagged step; D's worst ≥ 10× its median | **Did not hold** (about equal medians) |
| V7: always-on ≥ 0.1 ms; 4,096 records ≤ 2 ms | Held (0.20 ms; 1.16 ms) |
| V8: D's P4 max ≤ 16.7 ms | Held (13.4 ms) |
| V9: E eligible | **Did not hold** |

## Deviations

1. **Runner fixes after the first confirmatory run completed.** Both were
   made before any of that run's criteria were read, and that run was
   discarded (`ec55628`).
   - S6 now compares sensitive fixtures on their first event only. This is
     EXP-034's V4 rule, which the first runner had not applied to S6.
   - The information-only H table had been empty because of a family-list
     omission.
2. **Post-hoc analyses.** These are labelled and not scored:
   - the round-trip split by decision symmetry;
   - the E diagnosis on the unbound C fixture.

## Consequences

- **ADR-027 (provisional).** Neither prototype is adopted, and option C is
  next (rule 4). Moon dragging stays disabled.
- **What C must do.** It must keep D's accuracy and fallback cost profile
  without a discrete switch in the Hamiltonian. MERCURIUS-style
  changeover keeps one splitting everywhere, so a decision mismatch only
  changes which solver integrates the same sub-flow, at tolerance-level
  cost. A time-symmetric inner integrator (Gauss–Legendre, already in the
  reference) would remove D's BS asymmetry.
- **Part S at the production step.** Its S1/S2 floors and S11 timing cannot
  be met by any option that keeps the 16-step bulk. Two ways forward:
  1. future solver experiments keep scoring these as bulk-limitations
     (rule 5);
  2. a later protocol revises the populations, for example to state the
     bulk's own error.
