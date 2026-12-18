# Periodic-orbit and Floquet reconstruction · pre-registered protocol

**Status: registered 2026-12-18 (commit 3cb282f), before any code for this study existed and before any run. Amended and frozen a second time after the gate and before any sealed case; the amendments are listed near the end and the hashes are in `FREEZE.txt`.** The text down to "What is not claimed" is as registered.

Final bounded investigation of reconstruction for [independent review 001](../README.md). It follows the region-split study ([results](../region-split/RESULTS.md)), which found that 30 % of tracers at moon mass 10⁻⁵ must still be integrated because the model is first order in the moon's mass.

## Question

Does replacing the first-order forced table with numerically tabulated nonlinear periodic orbits and their linearised (Floquet) neighbourhoods

1. materially narrow the resonance bands and the directly integrated fraction, and
2. give a convincing end-to-end advantage over both region-split v2e and direct integration at the same per-tracer accuracy?

If not, reconstruction is recommended closed for the first engine milestone.

## Method under test

Everything is as region-split v2e (same integrator, grid, probes, hand-over pin, error norm and tolerance 2.5 × 10⁻⁴) except the model.

- **B0, periodic orbits only.** In the frame rotating with the moon, for each guiding radius ā the symmetric periodic orbit with mean rate Ω_c(ā) is found numerically (Newton on the half-period crossing). Its displacement from the uniformly rotating circle, sampled over mean synodic phase, replaces the first-order forced response. Exact to all orders in μ for a tracer with no free eccentricity.
- **B1, B0 plus Floquet neighbourhood.** The monodromy matrix of each periodic orbit gives the free radial frequency ν(ā) and a periodic complex mode shape. The mode shape minus the Kepler epicycle is tabulated and applied in proportion to the tracer's free eccentricity vector. Exact to all orders in μ and first order in free eccentricity; the free ellipse itself stays an exact Kepler ellipse, so the model is exact at μ = 0. Remaining error is O(μe²).

Only these two variants may be built. Table resolution and the two band constants may be tuned on the tuning set. No other model change is allowed in this study.

**Tuning set** (as before): seeds 101 and 202, probe seed 303, μ ∈ {10⁻⁵, 10⁻⁴}, horizons ≤ 1000 periods.
**Sealed set**: seeds 888001–888009, never used before the second freeze.

## Stage F · falsification gate (cheap, tuning set)

**Edge measurement.** Online decisions off. Bands reduced to a fixed core (relative half-width 0.002 around first-order resonances, none elsewhere). Seed 101, μ = 10⁻⁵, 16,384 audit tracers, 1000 periods. For each first-order resonance in the ring (2:1, 3:2, 4:3) the edge x is the largest relative distance |a₀/a_res − 1| ≤ 0.03 at which any reconstructed audit tracer exceeds half the tolerance at the final checkpoint. Second-order edges (5:3, 7:5, 9:7) are measured the same way within 0.008.

**Positive control.** The same measurement with the v2e model must give first-order edges between 0.008 and 0.016 (v2e's declared constant is 0.0125). Otherwise the measurement is invalid and is repaired before B is judged.

| Id | Gate | Threshold | v2e reference |
|---|---|---|---|
| G1 | Worst first-order edge with B, grid 513 × 64 or 1,025 × 64 (the grid used is carried into every cost) | ≤ 0.005 | 0.0125 |
| G2 | Full online run, seed 202, μ = 10⁻⁵, 1000 periods, bands set from the measured edges: direct + promoted fraction, with no bulk audit tracer over tolerance at any checkpoint | ≤ 15 % | 28.8 % |
| G3 (informative, not a kill) | Same at μ = 10⁻⁴, 400 periods | ≤ 45 % | ≥ 75 % |

**Kill rule.** If G1 or G2 fails with B1 after the tuning allowed above, the study stops. No sealed case is run. Results are written as negative and closure is recommended. A short exploratory look at eccentric initial conditions may still be reported, labelled exploratory.

**Budget.** Stage F: at most two hours of wall time on at most 8 of 16 threads at idle priority. Stage C: at most three hours.

## Stage C · confirmatory (only if the gate passes)

Constants and sources frozen by hash first. Each sealed case is run once. Criteria C1–C6 are exactly those of the [region-split protocol](../region-split/PROTOCOL.md) (C1 no bulk tracer over tolerance; C2 ≤ 1 % of signal at ten periods; C3 p99 |Δa|/a ≤ 10⁻⁵; C4 p99 |Δe| ≤ 2 × 10⁻⁵; C5 promoted ≤ 2 % of tracers with p99 ≤ 10⁻³; C6 ensemble p99 ≤ tolerance and max ≤ 10⁻³).

| Id | Seed | Setting | Horizon | Economy bound | Prediction |
|---|---|---|---|---|---|
| P1 | 888001 | μ = 10⁻⁵, ring 0.55–0.85, cold | 2000 | ≤ 15 % | pass |
| P1L | 888001 | as P1, 4,096 audit | 8000 | ≤ 18 % | C1 holds; C5 uncertain |
| P2 | 888002 | μ = 3 × 10⁻⁵ | 1000 | ≤ 27 % | pass |
| P3 | 888003 | μ = 10⁻⁴ | 600 | ≤ 50 % | pass on accuracy, weak economy |
| P4 | 888004 | warm, Rayleigh σ_e = 10⁻³ | 1000 | ≤ 20 % | pass (v2e failed at 400) |
| P5 | 888005 | warm, σ_e = 3 × 10⁻³ | 400 | none | pass |
| P6 | 888006 | warm, σ_e = 10⁻² | 400 | none | marginal: some bulk tracers over tolerance |
| P7 | 888007 | warm, σ_e = 3 × 10⁻² | 400 | none | fail (breakdown) |
| P8 | 888008 | edits μ: 10⁻⁵ → 3 × 10⁻⁵ at 120.37 → 1.2 × 10⁻⁵ at 350.61, tables regenerated at each edit | 700 | ≤ 30 % at the end | C1 holds through both edits (60 % confidence); fraction does not fall after the decrease because flags never clear |
| P9 | 888009 | μ = 10⁻⁵, 200,000 audit, density and lanes (C8 as before) | 2000 | as P1 | pass |

## Costs to be reported (measured on CPU unless marked modelled)

- Table generation: wall time and thread-seconds per guiding radius and in total, for each μ. Regeneration time at an edit.
- Storage: bytes of every table at the resolution used, in f64 as built and as f32.
- Lookup and reconstruction: time per reconstructed tracer, against v2e's 1.4–1.6 µs and against one integrator step.
- Validation: probes and nodes integrated, refits per checkpoint.
- Intervention: everything a mass edit triggers (table regeneration, refits, promotions).
- Integrated trajectories at N = 10⁶, 10⁷, 10⁸.
- GPU workload: **modelled only**, same model as before: per frame N·[(1 − f)·c_r + f·S·c_s] + (nodes + probes)·S·c_s with c_s = 0.037 ns per tracer-step (project measurement), S steps per frame at 60 fps and 40 steps per period, and c_r = c_s × (measured CPU ratio of one reconstruction to one second-order step). An optimistic c_r = 3 c_s is shown alongside and labelled optimistic. Operating points: 0.1 periods/s (release minimum), 5, 100 (stress), 417 (device limit).

## Decision rule

Reconstruction stays open for the first milestone only if **all** of these hold on the sealed set:

| Id | Requirement |
|---|---|
| D1 | Against region-split: P1 and P2 pass C1–C6 with direct + promoted ≤ half of V1's 29.8 % and V2's 53.3 % (≤ 14.9 % and ≤ 26.6 %) |
| D2 | Against direct integration, modelled with the measured c_r: at N = 10⁶ the per-frame cost is ≤ one third of direct at 100 periods/s **and** not above direct at 5 periods/s |
| D3 | A live mass edit is survivable (P8 passes C1 and C6) with a measured table-regeneration pause under one second on the CPU prototype, or a credible route to that |

Otherwise the recommendation is to close reconstruction for the first engine milestone and keep this directory as research for specialised uses (long cold-ring surveys at high time acceleration).

## Predictions, stated before any code was written

- Gate: B0 alone narrows the first-order edge by less than 1.5× (the cross term between free and forced motion is the same order as what it removes). B1 reaches ≤ 0.005 with about 55 % confidence. The nonlinear core itself scales as μ^(2/3), so the scaling law does not change; only its coefficient can.
- If the gate passes: direct + promoted 8–14 % at μ = 10⁻⁵.
- Economics: **D2 will fail at 5 periods/s whatever the band width**, because one reconstruction costs more than the steps it replaces at interactive rates. At the release minimum, direct stepping of a million tracers is already far below a millisecond per frame, so there is nothing to save. I expect the overall recommendation to be closure for the first milestone even if the gate passes.

## What is not claimed

One moon on a circle. Planar. CPU f64 only; no GPU work of any kind. No engine code is touched.

## Gate outcome (Stage F, tuning seeds only)

Details and every abandoned step are in [DESIGN.md](DESIGN.md).

| Gate | Result | Verdict |
|---|---|---|
| Positive control | first-order model edges 0.0090, 0.0085, 0.0098 | valid (after the repair below) |
| G1 | B1 worst first-order edge 0.0045 on 513 × 64, 0.0039 on 1,025 × 64 | **pass** |
| G2 | B1, 1,025 × 64, c₁ = 0.005, c₂ = 0.001: 11.4 % direct + 0 promoted, no bulk tracer over tolerance. (513 × 64: 16.7 %, would fail) | **pass**, on the finer grid only |
| G3 (informative) | μ = 10⁻⁴: 46.1 % against 45 %; one bulk tracer over tolerance | marginal fail |
| B0 | no measurable gain over first order | as predicted |

The kill rule is not triggered. Stage C runs.

## Amendments made before the second freeze

All were made on tuning-seed evidence, before any sealed seed was used.

1. **Edge measurement repair.** A first-order edge ignores tracers within 0.004 of a second-order resonance (the 9:7 core was being counted as the 4:3 edge in the positive control). Second-order windows are ±0.004.
2. **Model form.** The first-order forced response stays analytic; the table holds the periodic orbit minus that response (512 phases) and the Floquet mode minus the Kepler epicycle (128 phases). Same model content as registered, higher evaluation cost.
3. **Label-distortion guard disabled** (`nu=1e9`). It is a third region constant inherited from v2e. It changes nothing at t = 0 and misfires at edits (tuning run T-edit). This goes beyond "the two band constants may be tuned" and is declared here as a deviation from the registration.
4. **Predictions changed after tuning runs**, as V5's was in the previous study:
   - P4 (σ_e = 10⁻³): **fail** C1 and C5, pass C2. Was "pass". Tuning run T-warm showed 48 % promoted by 250 periods.
   - P5, P6: **fail**. Were "pass" and "marginal".
   - P8 (edits): C1 holds through both edits (70 %), **economy bound fails** (more than 30 % at the end). Was "≤ 30 %". Tuning run T-edit showed 34 % at 300 periods and rising.
   - P3 (μ = 10⁻⁴): C1 at risk, C5 fails, economy near the 50 % bound. Was "pass on accuracy".
5. **Two cases added** to locate the warm-ring breakdown, since every registered warm case is now expected to fail:

| Id | Seed | Setting | Horizon | Economy bound | Prediction |
|---|---|---|---|---|---|
| P10 | 888010 | warm, σ_e = 10⁻⁴ | 1000 | ≤ 15 % | pass |
| P11 | 888011 | warm, σ_e = 3 × 10⁻⁴ | 1000 | ≤ 20 % | C1 holds, C5 fails (more than 2 % promoted) |

6. **Same-label comparator added:** v2e (first-order model, its frozen constants and grid) on P1's seed, 2000 periods.

Remaining predictions stand: P1 pass with 11–13 % direct + promoted; P1L C1 holds, C5 uncertain; P2 pass; P7 fail; P9 pass.

## Frozen configuration

Common flags: `model=po1 grid=1025x64 trig=0.2 c1=0.005 c2=0.001 nu=1e9 tol=2.5e-4 ppc=4 steps=128 pin=1 rem=elem ups=8 tda=1e-4 threads=8`, probe seed = seed + 1000. Table: radial spacing 10⁻⁴ from r_lo − 0.05 to r_hi + 0.05, one per moon mass in the schedule.

| Case | Command after `po-recon case` plus the common flags |
|---|---|
| P1 | `label=P1 seed=888001 pseed=889001 T=2000 audit=16384` |
| P1L | `label=P1L seed=888001 pseed=889001 T=8000.29 audit=4096` |
| P2 | `label=P2 seed=888002 pseed=889002 mu=3e-5 T=1000 audit=16384` |
| P3 | `label=P3 seed=888003 pseed=889003 mu=1e-4 T=600 audit=16384` |
| P4 | `label=P4 seed=888004 pseed=889004 sigma_e=1e-3 T=1000 audit=16384` |
| P5 | `label=P5 seed=888005 pseed=889005 sigma_e=3e-3 T=400 audit=16384` |
| P6 | `label=P6 seed=888006 pseed=889006 sigma_e=1e-2 T=400 audit=16384` |
| P7 | `label=P7 seed=888007 pseed=889007 sigma_e=3e-2 T=400 audit=16384` |
| P8 | `label=P8 seed=888008 pseed=889008 edits=120.37:3e-5,350.61:1.2e-5 T=700 audit=16384` |
| P9 | `label=P9 seed=888009 pseed=889009 T=2000 audit=200000 dens=1` |
| P10 | `label=P10 seed=888010 pseed=889010 sigma_e=1e-4 T=1000 audit=16384` |
| P11 | `label=P11 seed=888011 pseed=889011 sigma_e=3e-4 T=1000 audit=16384` |
| P1 with v2e | `label=P1v2e seed=888001 pseed=889001 T=2000 audit=16384 model=lin grid=513x64 trig=0.2 c1=0.0125 c2=0.0025 nu=0.1 threads=8` (replaces the common flags) |

Run order: P1, P2, P8, P10, P11, P4, P5, P6, P7, P3, P1 with v2e, P9, P1L (`run_sealed.sh`). A sealed case is run once. A crash unrelated to the method is recorded below and the case rerun in full. No constant is changed.

## Deviations

Amendments 1–6 above, all before the second freeze. None after it at the time of freezing.
