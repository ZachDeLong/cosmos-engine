# Close-encounter reference: results

## EXP-033 (pre-registered): the reference failed qualification

**Verdict.** The independent CPU f64 three-body reference was built as
pre-registered and ran on every fixture. It did **not** pass Part R:

- R1 (self-convergence) or R2 (independent agreement) fails in every family.
- R3 (Jacobi drift) fails in G, R and S.
- R4 fails for F.
- R6 fails for R.
- Three of the 32 chaotic R fixtures could not be integrated at all.

By the protocol's rule, no Part B or Part S claim may rest on this
reference. The Part B numbers below are kept as measured and labelled
**unqualified**. The thresholds are not changed. A revised reference must
pass under a new record: EXP-034.

- Protocol: [encounter-protocol.md](encounter-protocol.md) (`56f28dd`)
- Producer: `d494a8b`, `fdc31da` (failure reporting)
- Generated tables: [research/archive/EXP-033/results.md](../../research/archive/EXP-033/results.md); data: `baseline.json`
- Run: 33 s wall on 16 threads (588 reference fixtures, plus 4,428 for GPU)

### Why Part R failed

The failures fall into five groups. Four are flaws in the criteria as I
wrote them; one is a real accuracy limit of the reference.

1. **O3 (deflection) is ill-posed for family F.** The protocol defined
   deflection as the change in moon-relative velocity direction across the
   ±10-unit window. Over 20 time units, about 3 radians of orbital phase,
   the planet's tides rotate that direction by 0.6–2.7 rad. The moon's
   deflection is 0.007–0.6 rad. R4's 10% comparison with the hyperbola
   therefore measured orbital curvature, not the encounter (+318% to
   +23,800%).
2. **The absolute floors were too tight for quantities that vanish by
   symmetry.** The designed C and F encounters have a radial offset and
   tangential relative velocity at periapse. The impulse is then radial,
   perpendicular to the moon's velocity, so Δa is zero to first order: the
   reference gives Δa ~ 10⁻¹². Differences of a few 10⁻¹² between 10⁻¹² and
   10⁻¹⁴ tolerances, or ~10⁻¹⁰ for DP5 at 10⁻¹³, fail the 10⁻¹² and 10⁻¹¹
   floors. Those floors were set relative to nothing. The solver bounds
   they exist to support are 10⁻⁸ (Δa) and 10⁻⁷ (Δe).
3. **Deep or repeated passes are sensitive.** The protocol treated only the
   R ensemble as chaotic. In G, S and R, any fixture with a pass below about
   0.2 r_H, or with several passes, amplifies a 10⁻¹² tolerance difference
   to 10⁻⁹–10⁻⁴ in its final state. The extreme case is S 32, three
   encounters down to 0.006 r_H, where d_min differs by 10⁻⁴ relative. A
   pointwise 10⁻⁹ comparison cannot pass there for any f64 integrator; it
   needs a sensitivity rule and a distribution comparison.
4. **Long windows break the control floor.** R6 fails in R at 2.8×10⁻¹²
   against 10⁻¹² over 12,566 time units, which is roundoff accumulation, not
   physics.
5. **A genuine accuracy loss in deep passes.** The integrator works in
   barycentric coordinates. When the tracer is within d of the moon,
   r_t − r_m loses about log₁₀(1/d) digits. Jacobi drift then reaches:
   - 5×10⁻⁸ (S, 0.006 r_H) and 7.7×10⁻¹⁰ (G), against R3's 10⁻¹¹;
   - 8.9×10⁻⁵ in an R chaotic tracer.

   Three R chaotic tracers passed at 10⁻⁷–2×10⁻⁶ r_H and underflowed the step
   size (R0). Point masses with no moon radius make such passes possible,
   and for any real moon they would be collisions.

Items 1–4 are the protocol's fault and item 5 is the reference's. Each is
addressed separately in EXP-034, without changing EXP-033.

### Predictions (against the unqualified reference)

| Prediction | Result |
|---|---|
| P1: WH at 16 steps exceeds the S bounds below 1 r_H and meets them for \|b\| ≥ 4 grazers | **Did not hold.** The far grazers pass S2 but fail S1. The flag's linear closest-approach estimate is 0.5% off even for distant passes; S1 needs 0.1%. |
| P2: even 1,024 steps fails S1 or S2 at d_min ≤ 0.1 r_H | Held. |
| P3: the GPU flag catches every event; its d_min is >10% too large when v_rel·Δt > d_min | **Did not hold.** 196 of 197 events were caught. The one miss, `C d=0.05 κ=3 s=+1`, was a NaN failure: the endpoint kick left the orbit unbound. The estimate is only 0.2–4.6% off, not >10%. |

### Part B baselines (unqualified, kept as measured)

The full tables are in the generated results. The pattern is clear even
before qualification. Selected medians, against BS 10⁻¹⁴:

| Family, class | Method | d_min estimate error | Δe error | Δa error |
|---|---|---:|---:|---:|
| S, ≥ 2 r_H | CPU f64 WH 16 | 3.4×10⁻³ | 4.1×10⁻⁴ | 6.5×10⁻⁴ |
| S, ≥ 2 r_H | CPU f64 WH 1024 | 5.7×10⁻⁷ | 9.9×10⁻⁸ | 1.6×10⁻⁷ |
| S, 0.2–0.5 r_H | CPU f64 WH 16 | 4.7×10⁻² | 0.42 | 0.21 |
| S, < 0.2 r_H | CPU f64 WH 16 | 1.0 | 16 | 14 (7 of 39 runs fail) |
| C, < 0.2 r_H | CPU f64 WH 1024 | 8.2×10⁻⁴ | 1.6×10³ | 1.7×10⁴ (relative to near-zero Δa) |

- GPU f32 `wh_polar` at 16 steps tracks CPU f64 WH at 16 steps within a few
  percent in every class. Through encounters the split error dominates, not
  the arithmetic.
- At 16 steps, WH fails at least one of S1/S2 in every family.
- At 1,024 steps it still fails C (16 of 20 fixtures pass S1, 2 pass S2).
- Run failures (unbound after a kick) appear at d_min < 0.2 r_H for both
  the CPU and the GPU.
