# Encounter reference, revision 3: results (EXP-036)

**Verdict.** The revised reference **qualifies for C and F**, the two
families EXP-034 left open, and for the absorbing-surface families **HS and
HR**. G, S, X and the R horseshoes stay qualified, and their BS outcomes
reproduce EXP-034 bitwise (560 of 560 fixtures).

The designed absorbing-pass family **H does not qualify**. One absorbed
fixture fails the construction check R5″. Its classification and timing
agree everywhere (R1″, R2″ and R4″ pass), so H is information only in
solver experiments.

- Protocol, committed before implementation: [encounter-reference-v3-protocol.md](encounter-reference-v3-protocol.md) (`c9408f8`)
- Producer: `590c8d0`, with runner fixes `4d7fe6b` and `e65d2d5` (see Deviations)
- Generated tables: [research/archive/EXP-036/results.md](../../research/archive/EXP-036/results.md); data: `baseline.json`
- Run: 38 s on 16 threads plus the GPU (Ryzen 7 9700X, RTX 5060 Ti, Vulkan, driver 621.47)

## Qualification (Part R″)

| Family | R0″ | R1″ | R2″ (GL12) | R3″ worst Jacobi | R4″ | R5″ | R6″ | R7″ | Qualified |
|---|---|---|---|---|---|---|---|---|---|
| G | pass (1 collisional) | pass | pass | 4.3×10⁻¹⁵ | pass | — | pass | bitwise | **yes** |
| C | pass | pass | pass, KS p = 0.997 | 6.1×10⁻¹³ | — | pass (8.7×10⁻¹⁰) | pass | — | **yes** |
| F | pass | pass | pass | 4.6×10⁻¹⁴ | pass (worst 4.25%) | pass (9.0×10⁻¹²) | pass | — | **yes** |
| R | pass (31 collisional) | pass | pass | 4.5×10⁻¹⁴ | — | — | pass | bitwise | **yes** (horseshoes) |
| S | pass (7 collisional) | pass | pass, KS p = 1.0 | 9.3×10⁻¹⁵ | — | — | pass | bitwise | **yes** |
| X | pass | pass | pass | — | — | — | pass | bitwise | **yes** |
| H | pass | pass | pass | 5.7×10⁻¹⁴ | pass | **FAIL** (3.7×10⁻⁹) | pass | — | no |
| HS | pass | pass | pass, Fisher p = 1.0 | 9.3×10⁻¹⁵ | — | — | pass | — | **yes** |
| HR | pass | pass (no point-wise fixtures) | pass, 32 of 32 absorbed under both | — | — | — | pass | — | **yes** |

**C.** The Gauss–Legendre method (W1) agrees with BS 10⁻¹⁴ on Δa within
7.6×10⁻¹¹ on the six non-sensitive C fixtures, against the 10⁻⁹ floor.
DP5, run alongside as a diagnostic, still misses the floor on the same two
deep fast passes as in EXP-034 (1.7×10⁻⁹ and 8.6×10⁻⁹).

EXP-034's C failure was therefore the second method's accuracy limit, not
the reference or the fixtures. The moon-relative construction (W2) brings
the design error to 8.7×10⁻¹⁰, under the 10⁻⁹ bound.

GL12 needed about a third of BS's function evaluations at its tolerance.

**F.** The symmetric-window deflection θ″ (W3) matches the exact two-body
rotation over the same window within 4.25% (d = 0.5 r_H, v = 0.1) and 0.2–1.3%
elsewhere. EXP-034's θ′ was off by 26–99%. The remaining 4% at
d = 0.5 r_H, v = 0.1 is the expected tidal share at half a Hill radius.

**H, HS, HR (absorbing surface, W4).**

- **Designed passes behave as designed:**
  - every δ < 0 pass is absorbed before t_c;
  - every δ > 0 pass survives through t_c, including the ±1% grazes;
  - the R = 0.05 r_H hit times match the two-body time from the surface to
    periapse within 0.002%.
- **HS:** 47 of the 256 S-geometry tracers are absorbed at R = 0.5 r_H.
- **HR:** all 32 chaotic-ensemble tracers are absorbed, after 12.2 periods
  (median) and 12.8 at most. A physical ring-edge moon ends that ensemble
  quickly, as ASM-012 suggested.

**H R5″ failure.** One absorbed fixture fails (H R = 0.05 r_H, δ = −0.5,
κ = 3, s = −1: 3.7×10⁻⁹ against 10⁻⁹). The protocol checks absorbed
fixtures by running them with R = 0. That run carries the tracer through a
point-mass pass at 0.025 r_H, inside the surface, which amplifies the
backward-and-forward construction error.

The physical observables of that fixture, classification, t_hit and ψ,
agree between BS tolerances and with GL12 within R1″/R2″'s 10⁻⁴ bounds. A
further revision would check absorbed fixtures at the surface crossing
instead. Under the handling rules the family stays unqualified until then.

## Predictions

| Prediction | Result |
|---|---|
| U1: C qualifies, with GL–BS Δa ≤ 10⁻¹¹ and design error ≤ 10⁻¹¹ | **Did not hold** as worded: C qualifies, but GL–BS Δa reaches 7.6×10⁻¹¹ and the design error 8.7×10⁻¹⁰ |
| U2: F qualifies, worst R4″ < 5% | Held (4.25%) |
| U3: G, S, X and the horseshoes still qualify, BS outcomes bitwise | Held |
| U4: H qualifies and absorbs as designed | **Did not hold**: H fails R5″ (one fixture); HS and HR qualify; classification as designed |
| U5: DP5 still misses the 10⁻⁹ floor on C | Held (2 of 6 non-sensitive C fixtures) |

## Part B (changed families)

- **C and F:** at 16 steps per inner orbit, CPU WH and GPU `wh_polar`
  errors on deep passes reach 10²–10⁵ relative in Δa. F passes S2 for θ″
  only from 256 steps per inner orbit up.
- **The existing flag as an absorption detector.** The endpoint linear
  closest-approach estimate falls below R for:

  | Family | Path | Reference absorptions detected | Missed | False absorptions |
  |---|---|---|---|---|
  | H | CPU WH 16 | 17 of 24 | 7 | 2 |
  | H | GPU `wh_polar` 16 | 17 of 24 | 7 | 2 |
  | H | CPU WH 1,024 | 24 of 24 | 0 | 1 |
  | HS | CPU WH 16 | 45 of 47 | 2 | 0 |
  | HS | GPU `wh_polar` 16 | 45 of 47 | 2 | 0 |

  At the production step, endpoint estimates cannot decide absorption. A
  solver needs crossing detection inside the step, which S10/S11 now
  require.

## Deviations

1. **Runner crash (before any output).** The first run of `590c8d0` crashed
   in R5″ scoring because of an eagerly evaluated `unwrap`. It was fixed in
   `4d7fe6b`, and nothing else changed.
2. **R7″ scoring fix (after seeing the output).** serde_json's default float
   parser can round archived values one ulp off. R7″ therefore first
   reported 4, 33, 123 and 47 differing fixtures in G, R, S and X.
   - An exact comparison of both JSON files found all 560 identical.
   - `e65d2d5` enables serde_json's `float_roundtrip` feature, and the
     recorded run is a full rerun with it.
   - The reference data are unchanged; only R7″ and U3 were rescored.
3. **KS p-value.** The KS p-value is taken as 1 where the asymptotic series
   has not converged (λ < 0.3). EXP-034's runner summed the series
   unconditionally, which returns 0 for identical samples. No EXP-034
   verdict was affected, because its distributions all had λ ≥ 0.3 or were
   reported as p = 1.0.
4. **Dirty-tree flag.** The run metadata reports a dirty tree. The only
   changes were untracked review folders from other sessions and this
   run's own output directory. The producer itself was committed
   (`e65d2d5`).

## What this enables

Solver experiments citing EXP-033 can now be scored on G, C, F, S, X, the R
horseshoes, HS and HR, with the amended Part S including S10/S11. EXP-037
(options D and E) is the first such experiment. Designed H fixtures are
reported there for information only.
