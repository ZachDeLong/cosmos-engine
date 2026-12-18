# EXP-039 · Encounter option C: smooth changeover, CPU f64 prototype

Status: **pre-registered** (2026-12-18). Committed before any confirmatory
run. Option C is scored because [EXP-037](encounter-options.md) found
neither D nor E eligible, and its rule 4 says C is warranted
([ADR-027](../../decisions/ADR-027.json)).

The prototype (`507d6fd`, `Scheme::C` in `cosmos_reference::hybrid`) and an
**exploratory pilot** on the same disjoint pilot fixtures as EXP-037
(`research/archive/EXP-039/pilot/`) came first. The pilot chose the
settings and scores nothing here.

## Question

D and E failed reversibility at the same point. One switching decision in
168,710 steps was taken differently backwards, and each scheme then
integrated that step with a different splitting.

Does a MERCURIUS-style changeover, with one splitting everywhere, remove
that failure while keeping D's accuracy and fallback cost?

## Candidate

- **Split.** The moon's direct term is split by a C² changeover K(ρ):
  K = 1 inside r_in = 0.5 r_H, K = 0 outside r_out = 5 r_H, and
  10y³ − 15y⁴ + 6y⁵ between, with y = (r_out − ρ)/(r_out − r_in).
  - **Kick (half steps):** (1 − K) of the direct term, its changeover
    gradient, and the indirect term. Outside r_out this is exactly the WH
    kick.
  - **Drift:** the planet's Kepler flow plus K of the direct term. It is
    the analytic Kepler drift when the trial drift's symmetric endpoint
    estimate is ≥ 1.25 r_out. Otherwise it is adaptive Bulirsch–Stoer in
    moon-relative coordinates at relative tolerance **10⁻¹⁴**, with D's
    turning-point and crossing detection.
- **Bulk.** Far from the moon each step is bitwise the CPU WH step (unit
  test).
- **D_ref** (BS 10⁻¹³ with D's 5 r_H trigger) and the WH baseline are as
  in EXP-037.

Pilot basis (disjoint fixtures, 16 steps):

| Setting | RV1 median (max) | S3 max | S1 | Verdict |
|---|---|---|---|---|
| r_out = 3 r_H | passes | about 3×10⁻⁶ | 4–6/20 | fails the S3 gate |
| r_out = 4 r_H | — | up to 4.3×10⁻⁶ | — | fails S3 in one variant |
| r_out = 5 r_H, BS 10⁻¹³ | 7.8×10⁻¹¹ | — | — | fails RV1's median |
| r_out = 5 r_H, BS 10⁻¹⁴ | 4.3×10⁻¹² (1.2×10⁻¹⁰) | 4.4×10⁻⁷ | 17/20 (D: 20/20) | chosen |

r_in = 0.1 r_out beat 0.3 r_out on S1.

## Fixtures, criteria and Part P

Fixtures, Layers A and B, S3–S8, S10, S11, RV1/RV2, Part P (P1–P4) and the
eligibility gates are **exactly EXP-037's**
([encounter-options-protocol.md](encounter-options-protocol.md)), applied to
C in place of D and E. They run through the same runner, now parameterized
by study. EXP-037 still reproduces identically. Reference outcomes are
EXP-036's.

In P2, the copies are of C's own busiest S step.

## Decision rule

1. C is **eligible** if it passes all of these: Layer B S1, S2, S10 and
   S11 (against D_ref); Layer A S3, S6, S7, S8 and S10; and RV1.
2. If C is eligible and P4's maximum per-step latency is ≤ 16.7 ms,
   recommend C with a CPU f64 fallback as the provisional encounter
   solver (ADR-028), pending a GPU-resident study of its inner integrator.
3. If C is eligible but P4's maximum is > 16.7 ms, C is accurate but its
   CPU fallback is not frame-bound. A GPU-resident inner integrator
   (option F) is then required.
4. If C is not eligible, no prototype meets every gate. ADR-028 records
   the tradeoff for review. The options would be:
   - accept D's rare reversibility breaks;
   - give D a time-symmetric fallback;
   - repair E.
5. Bulk-limited Layer A failures are treated as in EXP-037, rule 5. Moon
   dragging stays disabled in every case.

## Predictions

- **W1.** C passes RV1.
- **W2.** C passes S3.
- **W3.** C fails Layer B S1 on at least one G or C fixture. Its kicks
  carry the split moon force between 0.5 and 5 r_H at 16 steps, while D_ref
  integrates that region exactly. C is therefore not eligible (rule 4).
- **W4.** C passes S6, S7, S8 and S10.
- **W5.** C costs more than D: the median of P1's class medians is above
  D's 5.7 µs, and the P4 maximum is above D's 13.4 ms.
- **W6.** C passes S4 (horseshoes).

## Handling rules

These are as in EXP-037. Another session's GPU work is checked for before
timing.

## Reproduction

`cosmos-bench encounter-proto run-c --out-dir research/archive/EXP-039`
from the committed producer. The pilot is `encounter-proto pilot-c`.
