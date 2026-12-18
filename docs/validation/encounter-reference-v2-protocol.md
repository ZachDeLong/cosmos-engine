# EXP-034 · Revised close-encounter reference and qualification

Status: **pre-registered** (2026-12-18). Committed before the revised
reference is implemented or run. This revises
[EXP-033](encounter-protocol.md), whose reference failed qualification
([encounter-reference.md](encounter-reference.md)). EXP-033's thresholds,
failures and Part B numbers stay as recorded. Everything here is a new
record.

## What changes and why

Each change answers one diagnosed EXP-033 failure. Nothing else changes: the
fixtures, the families, both integrators, the tolerances (BS 10⁻¹⁰, 10⁻¹²
and 10⁻¹⁴; DP5 10⁻¹³), the Part B methods and every Part S threshold are as
in EXP-033.

| EXP-033 failure | Revision |
|---|---|
| Digit loss in r_t − r_m during deep passes (R3, R0) | **V1.** The tracer is integrated in moon-relative coordinates, (r_t − r_m, v_t − v_m). Its acceleration is a_t − a_m, so the moon term and the distance used for events and Jacobi need no cancellation. The planet and moon stay barycentric. EXP-033's barycentric path stays available for reproduction. |
| Passes at 10⁻⁷–10⁻⁶ r_H underflowed the step | **V2.** A fixture whose primary reference reaches d_min < 10⁻³ r_H is **collisional**. Any physical moon is far larger than that. It is excluded from R1–R6, Part B and Part S, and listed. |
| O3 measured planet-driven curvature (R4-F) | **V3.** New observable **O3′** for F: the angle between the moon-relative velocity of the run and of its massless-moon control, both started from the same initial state and sampled at t_s = t_c + τ, with τ = min(100·d/v_rel, 5). Shared kinematics cancel; what remains is the moon's deflection. |
| No rule for deep or repeated passes (R1, R2 on final states) | **V4.** A fixture is **sensitive** if a primary-reference shadow run, with the tracer's initial position displaced 10⁻¹⁰ (relative) radially, changes the final tracer position by more than 10³ × 10⁻¹⁰. That is an amplification A > 10³, beyond which a 10⁻¹³ reference error could exceed 10⁻¹⁰. Sensitive fixtures are compared per fixture **only on their first event** (t_min, d_min). Their Δa joins a distribution comparison, like the R chaotic ensemble. |
| Floors set relative to nothing; long-window control floor (R1, R2, R6) | **V5.** The reference must be ten times tighter than the Part S bounds it will judge. R6 sits a further factor 10 below that. |

## Part R′ · Qualification

Bounds are applied per non-collisional fixture. "First event" means the
earliest O1 minimum.

| Id | Criterion | Bound |
|---|---|---|
| R0′ | Completion: every non-collisional fixture integrates under all four reference settings, its shadow run and its control | All complete |
| R1′ | Self-convergence, BS 10⁻¹² against 10⁻¹⁴ | d_min: ≤ 10⁻⁴ relative (all events for non-sensitive fixtures; first event for sensitive ones). Δa: ≤ 10⁻³·\|Δa\| + 10⁻⁹. Δe: ≤ 10⁻³·\|Δe\| + 10⁻⁸. θ′ (F): ≤ 10⁻³·θ′ + 10⁻⁷ rad. Δa, Δe and θ′ apply to non-sensitive fixtures only. |
| R2′ | Independent agreement, DP5 10⁻¹³ against BS 10⁻¹⁴ | Same bounds as R1′. Sensitive fixtures and the R ensemble: two-sample KS on Δa, p ≥ 0.01, per family with ≥ 8 such fixtures. |
| R3′ | Invariants at BS 10⁻¹⁴ (circular moon, non-collisional) | Per-fixture Jacobi relative drift ≤ 10⁻⁸ (S3/10); pair separation error ≤ 10⁻¹⁰ |
| R4′ | Analytic limits | F with d ≤ 0.5 r_H: θ′ within 10% of 2·atan(Gm/(d·v²)). G at \|b\| = 6: \|Δe\| within 20% of 2.24·q·(a/Δa)². |
| R5′ | Fixture construction | Designed state reproduced at t_c within 10⁻⁹ relative |
| R6′ | Massless-moon controls | \|Δa\|, \|Δe\| ≤ 10⁻¹⁰ |

Final-state differences are reported as diagnostics only. They no longer
gate qualification, because no Part S criterion uses them.

## Predictions

- **Q1.** The revised reference passes R0′–R6′ in every family.
- **Q2.** The collisional fixtures (V2) are exactly the three R chaotic
  tracers that underflowed in EXP-033 (k = 1, 26, 29), or a subset of them.
- **Q3.** V1 lowers the worst Jacobi drift outside collisional fixtures by
  at least 100× against EXP-033 in G and S.
- **Q4.** Every fixture with any pass below 0.2 r_H, and every S fixture
  with more than one event, is sensitive. The two R horseshoes and the
  \|b\| ≥ 3 grazers are not.
- **Q5.** EXP-033's P1–P3 are scored again against the qualified reference,
  with the same wording. The original scoring stays recorded.

## Part B and Part S amendments

**Part B.** Part B is re-measured exactly as in EXP-033, against the
qualified reference, with these changes:

- For F, O3′ replaces O3. Part B WH and GPU runs measure θ′ as the angle
  between their own moon-relative velocity and the reference control's at
  t_s.
- Sensitive fixtures contribute their first-event d_min to the S1 tables,
  and their Δa to distribution tables.

**Part S.** The thresholds are unchanged. Applying them to future solvers
needs three definitional amendments:

1. S2 for F uses θ′.
2. S1 and S2 for sensitive fixtures use the first event and the Δa
   distribution, two-sample KS p ≥ 0.01 against the reference.
3. Collisional fixtures are excluded.

## Reproduction

- Run with `cosmos-bench encounter --revision 2 --out-dir research/archive/EXP-034`.
  `--revision 1` (the default) reproduces EXP-033.
- Results go into a separate results section with the producer commit.
