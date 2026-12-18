# Close-encounter reference, revision 2: results (EXP-034)

**Verdict.** The revised reference **qualifies for G, S, X and the R
horseshoes**: R0′–R6′ all pass there. It still does **not** qualify for:

- **C (designed close encounters).** The second method (DP5) disagrees with
  Bulirsch–Stoer (BS) at the 10⁻⁹ Δa floor on two deep fast passes, and the
  designed state is reproduced to only 1.9×10⁻⁹ against a 10⁻⁹ bound.
- **F (fast flybys).** The control-subtracted deflection θ′ is converged,
  but it is not the two-body hyperbolic deflection that R4′ compares it to.

Baselines in the qualified families are now established, below.

The headline result is the switch to moon-relative coordinates. Worst Jacobi
drift outside collisional fixtures fell:

- in G, from 7.7×10⁻¹⁰ to 4.3×10⁻¹⁵;
- in S, from 5.1×10⁻⁸ to 9.3×10⁻¹⁵.

That is a gain of 10⁵–10⁶×; Q3 predicted at least 100×.

- Protocol, committed before implementation: [encounter-reference-v2-protocol.md](encounter-reference-v2-protocol.md) (`42ba6c4`)
- Producer: `6f6ec74`, plus scoring fix `d872519`, applied before the recorded run (see Deviations)
- Generated tables: [research/archive/EXP-034/results.md](../../research/archive/EXP-034/results.md); data: `baseline.json`
- Run: 36 s on 16 threads plus the GPU baseline

## Qualification (Part R′)

| Family | R0′ | R1′ | R2′ | R3′ (worst Jacobi) | R4′ | R5′ | R6′ | Qualified |
|---|---|---|---|---|---|---|---|---|
| G | pass (1 collisional) | pass | pass | pass (4.3×10⁻¹⁵) | pass (+14%, −8%) | — | pass | **yes** |
| C | pass | pass | **FAIL** | pass (5.0×10⁻¹³) | — | **FAIL** (1.9×10⁻⁹) | pass | no |
| F | pass | pass | pass | pass (2.6×10⁻¹⁴) | **FAIL** | pass | pass | no |
| R | pass (30 of 32 chaotic collisional) | pass | pass | pass (4.5×10⁻¹⁴) | — | — | pass | **yes** (horseshoes only) |
| S | pass (7 collisional) | pass | pass, KS p = 1.0 | pass (9.3×10⁻¹⁵) | — | — | pass | **yes** |
| X | pass | pass | pass, KS p = 1.0 | — | — | — | pass | **yes** |

**C.** Every designed C encounter is symmetric at periapse (radial offset,
tangential relative velocity). The impulse is therefore radial and Δa
vanishes to first order: BS gives |Δa| ≤ 1.5×10⁻¹⁰. At BS 10⁻¹² and 10⁻¹⁴
the values agree; R1′ passes.

DP5 at 10⁻¹³ scatters between 10⁻¹¹ and 8.6×10⁻⁹. Two non-sensitive
fixtures (d = 0.1 and 0.05 r_H at κ = 3) land above the 10⁻⁹ floor, and the
KS test across the 14 sensitive C fixtures fails (p = 0.003). The weak side
is DP5, a fifth-order method at its accuracy limit. The rule still fails
the family.

R5′ fails narrowly for a related reason. The C initial states are built,
unchanged from EXP-033, by **barycentric** backward integration to a pass at
0.05 r_H, which carries the digit loss V1 removes elsewhere.

**F.** θ′ is the angle between the run's and its massless-moon control's
moon-relative velocity at t_s = t_c + τ, where τ = min(100·d/v, 5). It is
reproducible: R1′ and R2′ pass. But Ωτ is 1–3 rad, so planetary tides act
on the deflected relative velocity before it is sampled. θ′ then
undershoots the hyperbola by 26–99%. The protocol's V3 removed the shared
kinematics but not the tidal evolution after the kick.

**Collisional set (V2).** 30 of the 32 R chaotic tracers, G b = −2.0 and 7 S
tracers come within 10⁻³ r_H of the point-mass moon. The R ensemble, at
b = 2 r_H over 2,000 periods, is effectively a collision ensemble: any
physical moon would absorb those tracers. The chaotic-ensemble distribution
test (S4 for solvers) cannot be run on the two survivors.

## Predictions

| Prediction | Result |
|---|---|
| Q1: qualifies in every family | **Did not hold**: C (R2′, R5′) and F (R4′) |
| Q2: collisional set ⊆ the three EXP-033 underflows | **Did not hold**: 38 collisional fixtures; resolving deep passes exposed many more |
| Q3: Jacobi ≥ 100× better in G and S | Held: 1.8×10⁵× (G), 5.5×10⁶× (S) |
| Q4: passes < 0.2 r_H sensitive; horseshoes and \|b\| ≥ 3 grazers not | **Did not hold.** Several deep fast passes are not sensitive (A = 60–630); both horseshoes are (A = 4×10³–3×10⁴). |
| Q5: EXP-033's P1–P3 rescored | P1 **held**; P2 **did not hold** (two C κ = 1.2 passes meet S1 at 1,024 steps, and S2 does not apply to sensitive fixtures); P3 **did not hold** (same single NaN miss; estimates 0.2–4.6% off, not > 10%) |

## Baselines in the qualified families (Part B)

These are against BS 10⁻¹⁴ in moon-relative coordinates. The columns are
median (max) relative errors in non-sensitive, non-collisional fixtures.
The d_min column is the endpoint linear-closest-approach estimate the flag
uses.

| Family, class | Method | d_min | Δe | Δa |
|---|---|---:|---:|---:|
| S, no event | CPU f64 WH 16 | — | 3.5×10⁻⁴ | 4.4×10⁻⁶ |
| S, no event | GPU f32 `wh_polar` 16 | — | 3.0×10⁻⁴ | 2.5×10⁻⁵ |
| S, ≥ 2 r_H | CPU f64 WH 16 | 3.7×10⁻³ | 3.7×10⁻⁴ | 6.8×10⁻⁴ |
| S, ≥ 2 r_H | CPU f64 WH 1024 | 5.3×10⁻⁷ | 9.1×10⁻⁸ | 1.7×10⁻⁷ |
| S, ≥ 2 r_H | GPU f32 `wh_polar` 16 | 3.7×10⁻³ | 3.9×10⁻⁴ | 7.6×10⁻⁴ |
| S, 0.2–0.5 r_H | CPU f64 WH 16 | 4.7×10⁻² | 7.2×10⁻² | 4.7×10⁻² |
| S, < 0.2 r_H | CPU f64 WH 16 | 1.0 | 77 | 720 (3 of 8 runs fail) |
| S, < 0.2 r_H | CPU f64 WH 1024 | 0.64 | 24 | 34 (1 fails) |
| X, ≥ 2 r_H | CPU f64 WH 16 | 1.4×10⁻³ | 5.3×10⁻⁴ | 6.9×10⁻⁴ |
| X, 0.2–0.5 r_H | CPU f64 WH 16 | 1.1×10⁻³ | 0.61 | 0.61 |
| X, 0.2–0.5 r_H | CPU f64 WH 1024 | 1.8×10⁻⁵ | 8.0×10⁻⁵ | 8.8×10⁻⁵ |
| G, ≥ 2 r_H | CPU f64 WH 16 | 5.4×10⁻³ | 4.8×10⁻⁴ | 9.3×10⁻⁴ |

**Amended Part S at 16 steps per inner orbit** (S1 / S2 counts; S2
excludes sensitive fixtures):

| Family | CPU f64 WH | GPU f32 `wh_polar` |
|---|---|---|
| G | 5/13 · 6/7 | 5/13 · 5/7 |
| S | 134/249 · 172/185, 6 failures | 134/249 · 171/185, 5 failures |
| X | 233/256 · 234/248 | 233/256 · 213/248 |

S6 detection is complete in the qualified families: G 9/9, S 123/123 and
X 29/29 reference events flagged.

These are the numbers a future encounter solver must beat:

- **Distance.** Outside 2 r_H the current split is accurate to ~10⁻³–10⁻⁴.
  From 0.2–1 r_H errors reach tens of percent, and below 0.2 r_H the
  outcome is wrong at O(1), with run failures.
- **Arithmetic.** GPU f32 tracks CPU f64 WH at the same step, so through
  encounters the error is the splitting, not the precision.
- **Step refinement.** Refining to 1,024 steps fixes the ≥ 0.2 r_H
  classes, but not the deep ones.

## Erratum to EXP-033

EXP-033's P1 verdict ("did not hold") and its explanation in
[encounter-reference.md](encounter-reference.md) are wrong. That
explanation said the endpoint estimator was 0.5% off for distant grazers.
The |b| ≥ 4 grazers never come within 3 r_H, so S1, whose population is
reference events, does not apply to them.

The EXP-033 runner scored S1 on fixtures without a reference event. CPU WH
always reports some minimum, so those counted as failures, and the same bug
inflated failures in EXP-033's Part S information table. Against EXP-034's
qualified reference, P1 holds. EXP-033's sealed files are left as they
were; this note and the EXP-033 record carry the correction. Part R in
EXP-033 was not affected.

## Deviations

1. **S1 scoring fix.** The first EXP-034 run used the same S1 bug. It was
   fixed (`d872519`) and the run repeated before recording. Part R′ results
   are identical between the two runs.
2. **GPU baseline scope.** The GPU baseline covers G, C, F, S and X, as in
   EXP-033. GPU θ′ uses a second run ending exactly at t_s. For sensitive
   fixtures the GPU's first-event estimate is its overall minimum.

## What a further revision would need (not done here)

- **C.** A higher-order independent second method, such as a Radau IIA or
  a DOP853. A Radau IIA implementation already exists in Codex's
  `research/reviews/physical-scalability-001/independent-reference/`. Also
  build the C and F initial states in moon-relative coordinates. Both
  changes alter what EXP-033/034 pre-registered, so they need a new ID.
- **F.** Measure deflection while the pass is still tidally negligible
  (Ωτ ≪ 1), or drop the hyperbola sanity check and keep θ′ only as a
  converged comparison observable.
- **Collisions.** Decide whether the engine models a moon radius. Without
  one, long repeated-encounter ensembles are dominated by unphysical
  near-collisions.
