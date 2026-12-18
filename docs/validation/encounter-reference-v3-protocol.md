# EXP-036 · Encounter reference revision 3: close passes, fast flybys and an absorbing moon surface

Status: **pre-registered** (2026-12-18). Committed before the revision is
implemented or run. It revises [EXP-034](encounter-reference-v2-protocol.md),
which left two families unqualified ([results](encounter-reference-v2.md)):

- **C (designed close encounters):** R2′ and R5′ failed.
- **F (fast flybys):** R4′ failed.

It also adds the reference half of [ADR-026](../../decisions/ADR-026.json):
a configurable physical moon radius, with an absorbing surface for massless
tracers.

EXP-033 and EXP-034 stay as recorded: their thresholds, failures and
baselines are not changed. EXP-035 belongs to the independent ring-reference
work and is unrelated.

## Question and predictions

Does the revised reference qualify for every family, including a new
absorbing-surface family? If it does, solver experiments can be scored on all
of them. The first such experiment is EXP-037 (options D and E).

**Affected records:** EXP-034, ADR-025, ADR-026 and ASM-012.

**Predictions:**

- **U1.** C qualifies. The new second method agrees with BS 10⁻¹⁴ on every
  non-sensitive C fixture's Δa within 10⁻¹¹. The design state is reproduced
  within 10⁻¹¹ (R5″).
- **U2.** F qualifies. The worst R4″ discrepancy is below 5%.
- **U3.** G, S, X and the R horseshoes still qualify with the new second
  method. BS outcomes in those families reproduce EXP-034 bitwise.
- **U4.** H qualifies. Every designed H fixture with δ < 0 is absorbed by
  t_c, and every one with δ > 0 survives through t_c.
- **U5.** DP5, kept as a diagnostic, still exceeds the 10⁻⁹ Δa floor on at
  least one C fixture. That would place EXP-034's C failure in the method,
  not the fixtures.

## What changes and why

The fixtures in G, R, S and X are unchanged. So are the primary method (BS
at 10⁻¹⁰, 10⁻¹² and 10⁻¹⁴, moon-relative tracer coordinates, V1), the
shadow-run sensitivity rule (V4), the collisional rule (V2) for point-mass
fixtures, and every R′ bound.

| EXP-034 failure | Revision |
|---|---|
| C, R2′: DP5 at 10⁻¹³ is a fifth-order method at its accuracy limit. It scattered to 8.6×10⁻⁹ on Δa values that vanish by symmetry. | **W1.** New independent second method: 6-stage **Gauss–Legendre collocation** (implicit Runge–Kutta, order 12), tolerance 10⁻¹³, with moon-relative tracer slots. It shares no extrapolation or embedded pair with BS or DP5. Stage equations are solved by fixed-point iteration, converged when the scaled stage increment falls below 10⁻³ of the tolerance or stops decreasing (the roundoff floor); a step that needs more than 60 sweeps is rejected and halved. The step error is estimated by step doubling, err = ‖y_two halves − y_one step‖ / (2¹² − 1), in BS's mixed norm. A step is accepted when err ≤ 1, and the next step is h·clamp(0.9·err^(−1/13), 0.2, 4). DP5 10⁻¹³ is still run and reported as a diagnostic. |
| C, R5′: initial states were built by barycentric backward integration, which carries the digit loss V1 removed elsewhere. | **W2.** C, F and H initial states are built by backward integration from the designed state with the **moon-relative** BS 10⁻¹⁴ integrator. The C and F initial states therefore differ from EXP-034's at the 10⁻⁹ level, and their Part B numbers are new data. R5″ also reports the error in the moon-relative norm, as a diagnostic. |
| F, R4′: θ′ was sampled 1–3 rad of orbital phase after the pass, so planetary tides had already acted on the deflected velocity. | **W3.** New F observable **θ″**: the control-subtracted rotation of the moon-relative velocity over a symmetric window [t_c − τ, t_c + τ], with τ = min(3·d/v, 0.1), so Ωτ ≤ 0.1. θ″ = \|φ_run − φ_control\|, where φ is the signed angle from the velocity at t_c − τ to the velocity at t_c + τ, and the control has a massless moon. The analytic value is the exact two-body (moon-only) hyperbolic rotation over the same window from the designed periapse state (distance d, speed v). θ′ is still reported. |
| Point masses made long ensembles collision-dominated (ASM-012). | **W4.** Fixtures may declare a moon radius R (ADR-026). A tracer whose moon distance reaches R is **absorbed**: its window ends there, and the reference records the hit time t_hit, the hit angle ψ (direction of r_t − r_m) and the impact speed v_hit. A crossing is detected in every accepted step: when the endpoint is inside R, or when the radial rate changes sign and the refined minimum is below R. The first crossing is located by bisection on \|r_t − r_m\| − R, using the integrator itself, to 10⁻¹³ relative in time. New family H below. |

## New family H · absorbing moon surface

Every H fixture declares its radius R. Its control has a massless moon and
R = 0, so it is pure Kepler motion.

- **H designed passes (48 fixtures).** These are built like C (W2), with
  periapse distance d = R·(1 + δ) at t_c.
  - R ∈ {0.05, 0.5} r_H. The radius 0.5 r_H is typical of a ring-edge moon;
    R/r_H ≈ (R_planet/a)·(3ρ_planet/ρ_moon)^(1/3). The radius 0.05 r_H is a
    compact moon.
  - δ ∈ {−0.5, −0.01, +0.01, +0.5}.
  - Speed at t_c: 1.2·v_esc(d), 3.0·v_esc(d), or 0.3.
  - s = ±1; window ±10 time units.
  - Fixtures with δ < 0 cross R before t_c.
- **HS (4,096 tracers; reference on 256).** The S geometry (seed 33, same
  subsample) with R = 0.5 r_H.
- **HR (32 tracers).** The R chaotic ensemble (b = 2 r_H, 2,000 periods)
  with R = 0.5 r_H. Compared only as a distribution.

**Sensitivity for H.** A fixture is sensitive if its 10⁻¹⁰ shadow run does
any of the following:

- changes the classification (absorbed or not);
- for absorbed fixtures, moves the hit point by more than 10³ × 10⁻¹⁰ × r₀,
  measured as R·\|Δψ\| + v_hit·\|Δt_hit\|;
- for survivors, meets the V4 final-position rule.

## Part R″ · Qualification (all families)

Bounds apply per non-collisional fixture, as in R′, with these additions.
Wherever R′ used DP5, R″ uses the second method W1.

| Id | Criterion | Bound |
|---|---|---|
| R0″ | Completion under BS (three tolerances), W1, shadow and control | All complete |
| R1″ | BS 10⁻¹² against 10⁻¹⁴ | R1′ bounds. F uses θ″ in place of θ′ (≤ 10⁻³·θ″ + 10⁻⁷ rad). H also needs: the same classification; \|Δt_hit\| ≤ 10⁻⁴·R/v_hit; \|Δψ\| ≤ 10⁻⁴ rad (non-sensitive). |
| R2″ | W1 10⁻¹³ against BS 10⁻¹⁴ | Same as R1″. Sensitive or chaotic fixtures, in families with ≥ 8 of them: KS on survivors' Δa, p ≥ 0.01, and a two-sided Fisher exact test on absorbed counts (H only), p ≥ 0.01. |
| R3″ | Invariants at BS 10⁻¹⁴ | R3′ bounds. H survivors are included; absorbed windows are excluded. |
| R4″ | Analytic limits | F with d ≤ 0.5 r_H: θ″ within 10% of the two-body window rotation. G at \|b\| = 6: as R4′. H: every δ < 0 designed fixture absorbed by t_c; every δ > 0 one survives through t_c; absorbed R = 0.05 r_H fixtures have t_c − t_hit within 1% of the two-body time from r = R to periapse. |
| R5″ | Construction (C, F, H) | Designed state reproduced at t_c within 10⁻⁹ relative (R5′'s measure). Absorbed H fixtures are checked by an R = 0 run. |
| R6″ | Controls | As R6′ |
| R7″ | Reproducibility | BS 10⁻¹⁴ outcomes (events, Δa, Δe, Jacobi) in G, R, S and X bitwise equal to EXP-034's `baseline.json` |

A family qualifies when every criterion that applies to it passes. R7″ is a
control. If it fails, the report says why, and the family's qualification
rests on R0″–R6″.

## Part B · Baselines (changed families only)

These are measured as in EXP-034, for C and F (new initial states) and for H:

- CPU f64 WH at 16–1,024 steps per inner orbit;
- GPU frozen `wh_polar` at 16 steps for C, F, H-designed and HS.

Neither path has an absorbing surface. For H, the report counts how often
each path's endpoint closest-approach estimate falls below R, against the
reference's absorptions. That measures the existing flag as an absorption
detector. G, R, S and X baselines are not re-measured; EXP-034's stand.

## Part S amendments

Solver experiments that cite EXP-033 apply these on top of EXP-034's.
Thresholds are unchanged, and the new criteria are fixed here before any
solver is run.

1. **S2 for F** uses θ″ (bound unchanged: 10⁻²·θ″_ref + 10⁻⁶ rad).
2. **S10 · Absorption classification.** Every non-sensitive H fixture is
   absorbed if and only if the reference absorbs it. For sensitive and
   chaotic H fixtures: two-sided Fisher exact test on absorbed counts,
   p ≥ 0.01.
3. **S11 · Absorption timing.** For absorbed non-sensitive H fixtures:
   \|t_hit − t_ref\| ≤ 10⁻³·R/v_hit and \|ψ − ψ_ref\| ≤ 10⁻³ rad. These
   match S1's 10⁻³ relative position accuracy.
4. **H survivors** take S1–S3 and S6–S8 like point-mass fixtures. The HR
   ensemble takes S4's distribution test on survivors' Δa, and S10's Fisher
   test on absorbed counts.

## Handling rules

These carry over from EXP-033 and EXP-034:

- A non-finite value or an integration failure fails every criterion for
  that fixture.
- Thresholds are not changed after data are seen.
- A family that fails stays unqualified for solver scoring until a further
  revision under a new ID passes.

## Reproduction

- `cosmos-bench encounter --revision 3 --out-dir research/archive/EXP-036`,
  run from the committed producer.
- `--revision 1` and `--revision 2` still reproduce EXP-033 and EXP-034.
- Results go in a separate report, with the producer commit, hardware and
  wall time.
