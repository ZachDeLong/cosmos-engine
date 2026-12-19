# Symmetric D: results (EXP-040)

**Verdict (Parts A–D).** No DG variant is eligible under EXP-037's gates,
which are unchanged. The outcome falls outside the pre-registered decision
rules, so it goes to review.

The two variants with a new switching rule, DG-R1 (symmetric rejection)
and DG-R2 (conservative band), come close:

- they pass every gate except S8, the robustness gate on the full
  4,096-tracer point-mass S population;
- they pass RV1: round-trip error at most 1.4×10⁻¹¹, and no
  forward/backward decision mismatch on the 449 RV1 fixtures.

Each of the 39 S8 failures is a pass within 10⁻³ r_H of the point-mass moon.
That is EXP-034's collisional threshold, and there the symmetric
subdivision would need more than its 16,384-substep cap. With the absorbing
moon surface (HS, all 4,096 tracers) every variant has zero failures.

Part P and the Part E frame budget are pending. The GPU was lost during
another session's run and has been recovered by a reboot. The timing runs
follow EXP-041's GPU window, under the pre-registered load check.

- Protocol: [encounter-symmetric-d-protocol.md](encounter-symmetric-d-protocol.md) (`1f1ef9b`)
- Producer: `30a38e4` (prototype), `377e09d`, `3a8dd24` and `bd7cd7a` (runner; see Deviations)
- Generated tables: [research/archive/EXP-040/results.md](../../research/archive/EXP-040/results.md)
- Data: `baseline.json` and `extras.json`
- S 3888 table: `s3888.md`
- Post-hoc: `posthoc/posthoc.md`
- Exploratory pilot and diagnostic: `pilot/`, `diagnostic/`

## Eligibility (EXP-037 gates, unchanged)

| Variant | Layer B | S3 | S6 | S7 | S8 (reference sets; 4,096 HS) | S8 (4,096 point-mass S) | S10 | RV1 | Eligible |
|---|---|---|---|---|---|---|---|---|---|
| D (EXP-037, rerun) | pass | pass | pass | pass | pass | pass | pass | **FAIL** (S 3888) | no |
| DG (trial rule) | pass | pass | pass | pass | pass | **FAIL** (39) | pass | **FAIL** (S 3888) | no |
| DG-R1 (symmetric rejection) | pass | pass | pass | pass | pass | **FAIL** (39) | pass | pass | no |
| DG-R2 (band 10⁻³) | pass | pass | pass | pass | pass | **FAIL** (39) | pass | pass | no |
| DG-F (fixed N = 256) | **FAIL** (S2 on G, C) | **FAIL** | pass | pass | **FAIL** | **FAIL** (165) | pass | **FAIL** | no |

DG, DG-R1 and DG-R2 also pass:

- **S4:** all 25 and 45 horseshoe turnarounds over 2,000 periods.
- **S5:** slope 2.0.

Layer A fails the same bulk-limited criteria as D, at 16 steps per inner
orbit.

## Part A · symmetric fallback

- **A2 (fallback only).** Over DG's 2,787 flagged steps in the RV1
  population, the fallback alone was run forward and back:
  - maximum round-trip error 5.9×10⁻¹⁶;
  - the forward and backward runs chose the same subdivision on every
    step.

  The Gauss–Legendre fallback with time-symmetric subdivision is
  reversible to round-off.
- **A3 (no replay).** RV1 restricted to the fixtures whose decisions all
  matched naturally:

  | Scheme | Fixtures with a mismatch | Matched max | RV1 on matched |
  |---|---:|---:|---|
  | D (BS) | 1 | 1.6×10⁻⁸ | FAIL |
  | DG | 1 | 1.4×10⁻¹¹ | pass |
  | DG-R1 | 0 | 1.4×10⁻¹¹ | pass |
  | DG-R2 | 0 | 1.4×10⁻¹¹ | pass |
  | DG-F | 1 | failures | FAIL |
- **A4 (nonlinear solve).**
  - Sweeps and convergence: fixed-point stage iteration converges in 2.3
    sweeps per solve on average and at most 39. 27 solves did not
    converge, all inside the subdivision search, which treats them as "too
    coarse" and refines.
  - Substeps: the mean of 1,373 substeps per flagged step is dominated by
    near-collisional passes, which drive N to its 16,384 cap.
  - DG-F: fixed N = 256 fails wherever the passes are too deep.
  - Cost per flagged step against D (P1) is pending with Part P.
- **Predictions.**
  - Y2 held (DG-F fails S8), Y3 held (matched-decision RV1 passes for DG
    but not D) and Y6 held (A2 ≤ 10⁻¹²; same N on 100% of steps).
  - **Y1 did not hold:** DG passes Layer B, S3, S6, S7 and S10, but not S8.

## Part B · switching reversibility

**B1 · S 3888** (`s3888.md`; first found in EXP-037):

- **D and DG.** At step 331 the tracer starts at 4.999948 r_H, just
  inside the 5 r_H trigger. Forward, the estimate is 7.7×10⁻⁷ inside r_f,
  so the step uses the fallback. That fallback's endpoint is 1.7×10⁻⁶ from
  the WH trial.
  - Backward from that endpoint, the WH trial lands 1.6×10⁻⁶ from the
    forward start, at 5.000038 r_H, so the backward step takes WH.
  - The round trip is left with a 2.6×10⁻⁵ error.
- **DG-R1 and DG-R2.** Both decide this step the same way in both
  directions (Y5's first clause held):
  - DG-R1 accepts the fallback only on the fallback's own endpoints;
  - DG-R2's band makes the step a fallback both ways.

**B2 · seams over 4,096 S round trips.**

- **Confirmatory table.** The mismatch counts include tracers whose
  fallback failed (S 217 and the others in the S8 list). Those runs stop
  at the failure, which shows up as hundreds of "mismatches".
- **Post-hoc, failed tracers excluded.** 4,054 tracers remain for the DG
  variants, and all 4,096 for D:

  | Scheme | Trigger crossings | Mismatched decisions | Per crossing | Max effect of a mismatch |
  |---|---:|---:|---:|---:|
  | D | 6,424 | 2 | 3.1×10⁻⁴ | 6.3×10⁻⁴ |
  | DG | 6,341 | 2 | 3.2×10⁻⁴ | 6.3×10⁻⁴ |
  | DG-R1 | 6,341 | 2 | 3.2×10⁻⁴ | 2.8×10⁻⁵ |
  | DG-R2 | 6,341 | 0 | < 1.6×10⁻⁴ | — |

- **Y5's second clause ("no rule reaches zero mismatches").** It held as
  scored, but only because the count included failed tracers. With them
  excluded, DG-R2 has none.
  - That is weak evidence: about two mismatches would have been expected
    at D's rate (Poisson p ≈ 0.14).
  - In theory a band only moves the seam: the switch is still between two
    different maps.

**B3 · what is symmetric and what is not.**

- **Identical-endpoint symmetry.** The sampled trigger estimate and the
  Verus certificate each give the same decision on reversed identical
  data:
  - Codex's witnesses: 0 direction disagreements;
  - the certificate: proved.
- **Reversibility of the complete numerical map.** This needs more: the
  backward step must see the same data. With trial-based switching it
  does not. The backward decision is evaluated on the WH-preimage of the
  accepted endpoint, which differs from the forward start by the WH/fallback
  discrepancy (1.6×10⁻⁶ at the seam). A mismatch is possible whenever the
  forward margin is smaller than that.
- **What the new rules change.** Symmetric rejection makes the fallback
  branch exactly reversible, because it is decided on the fallback's own
  pair. The WH branch is still decided on different data. The band moves
  the seam outward.
- **The measured rate.** About 3×10⁻⁴ mismatches per trigger crossing for
  D, consistent with discrepancy ÷ (change in d̂ per step).
- **The remaining fix.** Such a seam disappears only if the two maps agree
  there. That is a smooth changeover, which was option C's idea.

## Part C · Verus certificate, observation mode

The port reproduces every check in Codex's `cert.rs` `main()` (unit test).
Nothing it computed decided a scored step.

| Set | Steps | Truly inside r_f | Trigger flags | Trigger misses | Certificate refines | Certificate unsafe skips | Bridge refines | Bridge unsafe skips |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 834 scored fixtures, every base step | 383,147 | 8,830 | 9,203 | **0** | 10,715 | **0** | 278,793 | **0** |
| 48 near-grazing passes, the step at t_c | 64 | 32 | 32 | **0** | 48 | **0** | 52 | **0** |
| Codex's 64 quadratic witnesses | 64 | 64 | 32 | **32** | 64 | **0** | — | — |

- **The sampled trigger.**
  - It never missed a truly-inside step on the physical fixtures, including
    the orbital near-grazes at r_f·(1 − 10⁻⁴).
  - It misses all 32 of Codex's synthetic between-sample minima, which
    reproduces his result.
- **The certificate.**
  - It made no unsafe skip anywhere.
  - It refused to skip 1.16× as often as the trigger flags. Y8's "≥ 2×"
    clause did not hold, so the certificate is cheaper than predicted.
- **At S 3888 step 331.** The certificate refuses to skip in both
  directions. Used as the trigger, it would have sent that step to the
  fallback both ways. It moves the seam outward rather than removing it.
- **The physical bridge (this experiment's unverified extension).** It
  made no unsafe skip, but refused 73% of steps, which makes it useless as
  a filter. Its pre-registered tidal bound,
  2GM·ρ/(\|r_m\| − ρ)³, diverges when the tracer is about as far from the
  moon as the moon is from the planet. A bound built on the direct planet
  term would be usable.
- **Truth failures.** Three steps' accurate truth integration failed,
  near collisions at the subdivision cap. They are excluded from the
  counts.
- **Scope of the proof.** It covers the exact cubic on integer data, not
  the physical trajectory.

## Part D · accuracy lost before the trigger

At the start of the first flagged step for each non-sensitive reference
event (83 events, all handing off at ≥ 3 r_H):

| Bulk | D1: state error / d_min, median | D2: d_min lost / d_min, median (max) | Events losing > 10⁻³ (S1's bound) |
|---|---:|---:|---:|
| WH16 (unchanged comparator) | 9.3×10⁻⁵ | 1.3×10⁻⁵–3.7×10⁻⁴ by class (4.1×10⁻⁴) | 0 |
| Corrected WH16 (EXP-038 InA, FULL) | 4.6×10⁻⁷ | 10⁻⁷–10⁻⁴ (1.2×10⁻⁴) | 1 (a deep C pass whose corrector window reaches the encounter) |
| WH1024 | ≈ 2×10⁻⁸ | ≤ 10⁻⁷ | 0 |

- **How much is lost before the trigger.** For non-sensitive events,
  WH16 loses at most 4.1×10⁻⁴ of d_min before the trigger fires, within
  S1's 10⁻³. So **Y9's first clause did not hold.**
- **Where EXP-037's bulk-limited failures come from.** The end-to-end S1
  failures there on C and X are in sensitive fixtures and in Δa floors,
  not in the approach to non-sensitive passes.
- **The corrector.** Corrected WH16 cuts the state error at the trigger
  about 200× (Y9's second clause held). Its d_min gain is smaller and not
  uniform:
  - one deep C pass failed outright, because its sub-drifts reach the
    unbound encounter region;
  - one event is worse than plain WH16.

  This is consistent with the corrector session's caution that the series
  is not justified near the Hill sphere. EXP-038 (a59e65b) reports its
  far-field gain.

## Predictions

| | Result |
|---|---|
| Y1 | Did not hold (S8) |
| Y2 | Held |
| Y3 | Held |
| Y4 | Held |
| Y5 | Held as scored; post hoc, DG-R2 had no mismatch |
| Y6 | Held |
| Y7 | Pending (Part P) |
| Y8 | Did not hold (refine ratio 1.16×; no misses or unsafe skips on physical cases) |
| Y9 | Did not hold (no WH16 loss above 10⁻³); corrector clause held |
| Y10 | Pending (Part E) |
| Y11 | Did not hold (no rule applies) |

## Deviations

1. **First run crash.** The first run of `3a8dd24` crashed in Part D
   before writing output (`first-run-crash.log`). The unbound-orbit
   fixture's bulks are non-finite, and a NaN step reached the moon
   ephemeris.
   - Fixed in `bd7cd7a`: a non-finite start is a failure, not a panic.
   - That commit also added the handoff distance for a post-hoc split
     suggested by the corrector session.
   - The run was repeated in full.
2. **Part P and Part E.** They run separately (`perf-sym`, the viewer)
   under the pre-registered load check.
   - The machine was loaded during the accuracy run: two other sessions'
     studies (about 70% CPU) and a game (GPU at 95%).
   - The GPU was then lost (another session's run) and recovered by a
     reboot.
3. **Post-hoc analyses.** These are labelled and not scored:
   - the S8 failure diagnosis;
   - seam statistics without failed tracers;
   - the handoff-distance split.

## What this means, and the next experiment

The symmetric fallback does what Part A asked. Its own map is reversible to
round-off, and on matched decisions it meets RV1 where BS did not.
Switching through symmetric rejection or the band also removes the S 3888
failure.

What remains is S8 on point-mass near-collisions, where the symmetric
subdivision runs out of substeps. These passes are below EXP-034's
collisional threshold, and a physical moon removes them: HS has zero
failures.

Thresholds are not changed here. Whether S8 should include point-mass
collisional passes when a moon radius is configured is a question for
review (ADR-029).

**Recommended next experiment** (new ID): DG-R1 with the symmetric
subdivision regularized in Sundman time (dt = \|ρ\|^{3/2} ds). Its steps
then adapt within a substep and need no cap at near-collisions.

The cheaper alternative: beyond the cap, hand the step to D's BS and log it
as an irreversible "unresolved" event, separate from conservative
integration, like absorption. Both would be scored against the same gates.
