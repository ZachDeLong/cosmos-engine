# Encounter option C (smooth changeover): results (EXP-039)

**Verdict.** **C is not eligible** under the pre-registered rule. Of the
three prototypes, none meets every gate (rule 4), so the tradeoff goes to
review (ADR-028).

C removed the failure it was brought in to fix. No step changed its
switching decision between the forward and backward passes (RV2: 0 of
168,710), against one each for D and E. But three other gates fail:

- **RV1.** The round-trip maximum is 2.2×10⁻⁹, just above the 10⁻⁹ bound;
  the median is 2.5×10⁻¹³. What remains is the BS inner integrator's own
  time asymmetry.
- **S3.** Jacobi on C reaches 8.3×10⁻⁵ at maximum, and F's median is
  1.1×10⁻⁷ against a 10⁻⁷ bound.
- **Layer B.** C misses encounter-isolated accuracy broadly against D_ref:
  - S1: G 7/9, C 14/19, F 7/8, X 45/50;
  - S2: C 0/6, F 3/6, X 237/248;
  - S11: HS 7/47.

Between 0.5 and 5 r_H, C's kicks still carry part of the moon's force at
the 16-step bulk step, where D integrates that region exactly.

- Protocol, committed before the run: [encounter-option-c-protocol.md](encounter-option-c-protocol.md) (`84ae8b7`)
- Producer: `507d6fd`
- Generated tables: [research/archive/EXP-039/results.md](../../research/archive/EXP-039/results.md)
- Exploratory pilot: `pilot/`

## Results against EXP-037's gates

| Gate | C | D (EXP-037) |
|---|---|---|
| Layer B S1, S2, S10, S11 | **FAIL** (see above) | pass |
| S3 Jacobi | **FAIL** on C (max 8.3×10⁻⁵) and F (median 1.1×10⁻⁷) | pass |
| S6, S7, S8, S10 | pass | pass |
| RV1 | **FAIL**: median 2.5×10⁻¹³, max 2.2×10⁻⁹ | **FAIL**: median 1.7×10⁻¹³, max 2.6×10⁻⁵ |
| RV2 (mismatched decisions) | 0 of 168,710 | 1 of 168,710 |

Outside the gates:

- **S4 horseshoes:** pass.
- **S5 convergence:** slope 2.42.
- **End-to-end S11 on HS:** 33/47, better than D_ref's 0/47. In C's split
  the approach to the surface is integrated differently from the 16-step
  bulk, and here that happens to land closer to the reference.

## Predictions

| Prediction | Result |
|---|---|
| W1: RV1 passes | **Did not hold** (max 2.2×10⁻⁹) |
| W2: S3 passes | **Did not hold** (C and F) |
| W3: Layer B S1 fails on G or C, so C is not eligible | Held |
| W4: S6, S7, S8 and S10 pass | Held |
| W5: C costs more than D (P1 and P4) | Held, but see the limitation below |
| W6: S4 passes | Held |

## Cost, with a limitation

Two other sessions' CPU-heavy studies were running throughout this run:

- `input-corrector` (EXP-038), started 14:18;
- `po-recon` (the periodic-orbit study), started 14:20.

The shared synchronization harness measured 2–5× slower than in EXP-037
(one `wh_polar` step 1.01 ms against 0.56 ms; idle synchronization
1.07 ms against 0.20 ms). C's Part P numbers below are therefore inflated
and are not comparable with D's:

- P1 median per flagged step 8.7 µs;
- P2, 4,096 simultaneous encounters on 16 threads: 28 ms;
- P4 maximum 54 ms.

The decision does not depend on them, because C fails accuracy and
reversibility gates either way. Part P was not rerun.

## What the three prototypes show together

| | D | E | C |
|---|---|---|---|
| Accuracy where encounters happen (Layer B) | Reference-level; converges to the reference with the bulk refined | Misses on close passes; one catastrophic unbound case | Misses broadly: the split force in 0.5–5 r_H at the bulk step |
| Reversibility | Breaks on rare decision mismatches (2.6×10⁻⁵); BS asymmetry 1.6×10⁻⁸ | Exact when decisions match (2.4×10⁻¹¹); same rare break | No mismatches; BS asymmetry 2.2×10⁻⁹ |
| CPU fallback, 4,096 simultaneous | 11.8 ms (16 threads) | 3.8 ms | Inflated measurement, not comparable |
| GPU fit | Needs readback or an adaptive GPU integrator | Best: same kernel shape as `wh_polar` | Needs an adaptive inner integrator |

No single prototype has all three properties. The candidate next steps for
review are in [ADR-028](../../decisions/ADR-028.json).

## Deviations and limitations

- **Concurrent load.** Part P ran under CPU load from two other sessions
  (above).
- **Inner integrator.** The BS inner integrator is not time-symmetric. A
  symmetric one (for example Gauss–Legendre with a symmetric step rule) was
  not prototyped.
