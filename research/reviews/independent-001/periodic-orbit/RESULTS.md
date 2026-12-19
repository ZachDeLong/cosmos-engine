# Periodic-orbit and Floquet reconstruction · results

2026-12-18. Standalone CPU f64 prototype, [proto/](proto/). Registered before any code existed (commit 3cb282f), amended and frozen before any sealed seed (commit 50db68e, [PROTOCOL.md](PROTOCOL.md), hashes in [FREEZE.txt](FREEZE.txt)). Exploratory history is in [DESIGN.md](DESIGN.md), raw output in [runs/](runs/). No GPU was used and no engine file was touched.

## Answer

**The periodic-orbit and Floquet model does what it was built to do, and reconstruction should still be closed for the first engine milestone.**

- It cuts the directly integrated fraction at moon mass 10⁻⁵ from 30 % to 12 %, with every reconstructed tracer inside tolerance through 4,500 periods (one tracer crosses near 5,300) and a bulk accuracy 5 to 60 times better than the first-order model on the same labels. Density and lanes are preserved (one tracer of 200,000 in a different bin).
- It fails all three parts of the pre-registered decision rule. At 3 × 10⁻⁵ a few reconstructed tracers exceed tolerance (D1). One reconstruction costs 31 integrator steps, ten times more than the cost test against direct integration allows at interactive rates (D2). A live mass edit breaks the bulk and tables take 1.4 s to rebuild (D3).
- Mildly eccentric rings break down at an eccentricity dispersion between 10⁻⁴ and 3 × 10⁻⁴.

The scaling law did not change. Bands still grow as μ^(2/3); only the coefficient fell, from 0.0125 to 0.005.

## Decision rule

| Id | Requirement | Outcome |
|---|---|---|
| D1 | P1 and P2 pass C1–C6 with direct + promoted ≤ 14.9 % and ≤ 26.6 % | **fail.** P1 passes at 12.3 %. P2 is inside its economy bound (24.4 %) but fails C1 (3 bulk tracers over tolerance at 1000 periods, worst 3.5e-4), C5 and C6 |
| D2 | Modelled per-frame cost at N = 10⁶ with the measured reconstruction cost: ≤ one third of direct at 100 periods/s and not above direct at 5 periods/s | **fail.** 0.60 of direct at 100 periods/s; 8.4× direct at 5 periods/s |
| D3 | A live edit is survivable (P8 passes C1 and C6) with table regeneration under one second | **fail.** 27 bulk tracer-checkpoints over tolerance after the first edit; 1.39 s on 16 threads |

Recommendation: **close reconstruction for the first engine milestone.** Keep this directory and [region-split/](../region-split/) as research. The closing section says what it remains good for.

## Sealed cases

Tolerance 2.5 × 10⁻⁴ on max(|Δr|/r₀, |Δθ|, |Δṙ|/v_c, |Δθ̇|/n₀). Audit 16,384 unseen labels unless stated. Grid 1,025 × 64 (66,624 nodes with padding), 4,096 probes. Each case run once.

| Case | Setting | Direct from start | Promoted later | C1 bulk over tolerance | Bulk max | C5 promoted class | C6 ensemble | Verdict | Predicted at freeze |
|---|---|---|---|---|---|---|---|---|---|
| P1 | μ 10⁻⁵, 2000 periods | 11.9 % | 0.3 % | none | 1.1e-4 | pass (p99 6.9e-5, 0 of 52 over) | pass (p99 5.4e-6, max 1.1e-4) | **pass** | pass, 11–13 % |
| P1L | same, 8000 periods, 4,096 audit | 12.1 % | 6.3 % | **1 tracer at 6000, 8000 and 8000.29** | 3.8e-4 | **fail** (6.3 % > 2 %; p99 1.3e-4, 0 of 258 over) | p99 3.2e-5, max 3.8e-4 | **fail** (also economy: 18.4 % > 18 %) | C1 holds, C5 uncertain |
| P2 | μ 3 × 10⁻⁵, 1000 periods | 21.8 % | 2.6 % | **3 at 1000 periods** | 3.5e-4 | **fail** (2.6 % > 2 %; p99 9.8e-4; 18 of 422 over) | **fail** (max 1.3e-3) | **fail** | pass |
| P3 | μ 10⁻⁴, 600 periods | 45.3 % | 1.5 % | **1 at 400, 1 at 600** | 3.5e-4 | **fail** (p99 1.9e-3; 55 of 249 over) | **fail** (max 2.1e-3) | **fail**, weak economy | C1 at risk, C5 fails |
| P10 | warm, σ_e 10⁻⁴, 1000 periods | 11.8 % | 6.6 % | none | 2.47e-4 | **fail** (6.6 % > 2 %; p99 9.9e-5, 0 of 1,078 over) | pass | **fail** on C5 and economy (18.3 % > 15 %) | pass |
| P11 | warm, σ_e 3 × 10⁻⁴, 1000 periods | 11.6 % | 29.4 % | **21 tracer-checkpoints from 250** | 4.5e-4 | **fail** | pass on p99, max 4.5e-4 | **fail** | C1 holds, C5 fails |
| P4 | warm, σ_e 10⁻³, 1000 periods | 11.7 % | 77.0 % | **143 from 40 periods** | 1.1e-3 | **fail** | **fail** | **fail** (C2 passes: 0.13 % of signal) | fail |
| P5 | warm, σ_e 3 × 10⁻³, 400 periods | 11.8 % | 87.5 % | **142 from 5 periods** | 1.4e-3 | **fail** | **fail** | **fail** (C2 passes: 0.73 %) | fail |
| P6 | warm, σ_e 10⁻², 400 periods | 14.3 % | 85.7 % | **1,128 at 5 periods** | 4.8e-3 | **fail** | **fail** | **fail** (C2 fails: 4.8 %) | fail |
| P7 | warm, σ_e 3 × 10⁻², 400 periods | 25.4 % | 74.6 % | **5,177 at 5 periods** | 4.3e-2 | **fail** | **fail** | **fail** | fail |
| P8 | edits 10⁻⁵ → 3 × 10⁻⁵ at 120.37 → 1.2 × 10⁻⁵ at 350.61, 700 periods | 11.1 % | 34.9 % | **19 at 250, 2 at 400, 6 at 600** | 1.3e-3 | **fail** (p99 2.8e-4; 78 of 5,713 over) | **fail** (max 2.6e-3) | **fail** | C1 holds (70 %), economy fails |
| P9 | μ 10⁻⁵, 200,000 tracers, 2000 periods, density | 11.5 % | 0.3 % | none | 1.7e-4 | pass (p99 7.1e-5, 0 of 660 over) | pass (p99 6.2e-6, max 1.7e-4) | **pass**, including C8 | pass |

**Tally.** Two of thirteen runs pass every criterion (P1, P9). The same-label v2e comparator also passes. Everything else fails at least one.

**Predictions that were wrong.** P2 was predicted to pass and fails three criteria. P10 was predicted to pass and fails on the promoted fraction. P8's bulk was predicted to hold through both edits with 70 % confidence and does not. P11's bulk and P1L's bulk were predicted to hold and do not. Seven predictions were right (P1, P3, P4, P5, P6, P7, P9); P4, P5 and P8's economy were right only because they had been changed from "pass" to "fail" after tuning runs and before the freeze.

### Against the first-order model on the same labels (P1's seed, 2000 periods)

| | B1 (periodic orbit + Floquet) | v2e (first order), its own frozen grid and constants |
|---|---|---|
| Direct + promoted | 11.9 % + 0.3 % = **12.3 %** | 28.5 % + 1.9 % = **30.4 %** |
| Nodes + probes | 66,624 + 4,096 | 33,856 + 2,048 |
| Bulk over tolerance | none | none |
| Bulk error p50 / p99 / max at 2000 periods | 2.8e-8 / 5.3e-6 / 1.1e-4 | 4.0e-7 / 2.7e-5 / 1.4e-4 |
| Bulk p99 at 100 periods | 4.1e-7 | 9.3e-6 |
| Bulk \|Δa\|/a p99 | 2.3e-8 | 1.4e-6 |
| Bulk \|Δe\| p99 | 1.9e-7 | 2.5e-6 |
| Promoted class | 52 tracers, p99 6.9e-5, none over | 306 tracers, p99 3.8e-4, 20 over |
| Whole ensemble p99 / max | 5.4e-6 / 1.1e-4 | 5.3e-5 / 4.4e-4 |

Both pass on this seed. B1 integrates 2.5× fewer tracers and is more accurate in every column. Its worst bulk error is not much better, and it grows linearly: 5.5e-6 at 100 periods, 2.2e-5 at 400, 5.5e-5 at 1000, 1.1e-4 at 2000.

## Where it breaks down

**Moon mass.** 12 % direct at 10⁻⁵, 24 % at 3 × 10⁻⁵, 47 % at 10⁻⁴. From 3 × 10⁻⁵ up, a handful of reconstructed tracers exceed tolerance and the promoted class degrades. The band constants were tuned at 10⁻⁵ only, and the μ^(2/3) scaling of a constant tuned there is not conservative enough at higher mass.

**Free eccentricity.** Fraction of tracers handed over to direct integration after the start:

| σ_e | 100 periods | 250 | 600 | 1000 | First bulk tracer over tolerance |
|---|---|---|---|---|---|
| 0 (P1) | 0 | 0 | 0 | 0 (0.3 % at 2000) | never |
| 10⁻⁴ (P10) | 0 | 0 | 2.7 % | 6.6 % | never (max 2.47e-4 at 1000) |
| 3 × 10⁻⁴ (P11) | 0.4 % | 7.7 % | 19.9 % | 29.4 % | 250 periods |
| 10⁻³ (P4) | 24.9 % | 45.6 % | 72.9 % | 77.0 % | 40 periods |
| 3 × 10⁻³ (P5) | 77.5 % | 86.8 % | – | – | 5 periods |
| 10⁻² (P6) | 85.7 % | 85.7 % | – | – | 5 periods (1,128 tracers) |

The model is first order in free eccentricity. What it lacks is the dependence of the mean motion and precession rate on e², of order μe². That is a slow phase drift, different for every tracer, and corrections interpolated from cold nodes do not carry it. The breakdown is gradual: at 10⁻⁴ nothing exceeds tolerance in 1000 periods but the probes have already handed over 6.6 %; at 3 × 10⁻⁴ the ring erodes to 41 % direct; from 10⁻³ it is direct integration with extra steps. The first-order model failed the 1 % signal gate at 10⁻³ (3.9 %); B1 passes it up to 3 × 10⁻³ (0.13 % and 0.73 %) and fails at 10⁻² (4.8 %). For a statistical or visual purpose B1 is good to about 3 × 10⁻³; for per-tracer phase it is good to about 10⁻⁴.

**Mass edits.** After the first edit the bulk held for 30 periods and then 19 tracers exceeded tolerance at 250 periods (worst 5.4e-4), with more at 400 and 600 (worst 1.3e-3). The direct fraction rose from 11 % to 46 % by 700 periods and was still rising. It did not fall after the mass decrease, because flags never clear. The cause is the same as for warm rings: an edit leaves every tracer with free eccentricity relative to its new forced orbit. The tuning run that suggested the bulk would hold (T-edit, 300 periods, bulk max 1.97e-4) was already at 79 % of tolerance.

**Grid.** The narrower bands need the finer grid. On 513 × 64 the tuning seed gave 16.7 % direct against 11.4 % on 1,025 × 64.

**Horizon (P1L).** The worst reconstructed tracer drifts linearly and crosses tolerance near 5,300 periods:

| Periods | Bulk p50 | Bulk p99 | Bulk max | Bulk over tolerance | Promoted so far |
|---|---|---|---|---|---|
| 1000 | 1.3e-8 | 3.7e-6 | 4.7e-5 | 0 | 0 |
| 2000 | 2.8e-8 | 5.6e-6 | 9.4e-5 | 0 | 0.4 % |
| 3000 | 5.0e-8 | 8.2e-6 | 1.4e-4 | 0 | 0.9 % |
| 4500 | 1.2e-7 | 1.2e-5 | 2.1e-4 | 0 | 1.5 % |
| 6000 | 2.0e-7 | 1.3e-5 | 2.8e-4 | 1 | 4.3 % |
| 8000 | 7.5e-7 | 2.0e-5 | 3.8e-4 | 1 | 5.7 % |

One tracer of 3,400 is over tolerance from 6000 periods, and the probes did not catch it. The typical tracer is still at 10⁻⁶. The promoted class stays accurate here (p99 1.3e-4, none over), unlike v2e's at 8000 periods (p99 1.6e-3), but it reaches 6.3 % of the ring. For comparison v2e's V1L held its bulk to 8000 periods with a 2 % margin and 32.9 % direct. **B1's strict guarantee ends at about 4,500 periods; v2e's reached 8,000.** The narrower bands leave tracers closer to the resonance cores, where the steep smooth correction is hardest to interpolate.

## Density and lanes (P9)

200,000 unseen tracers, hybrid ensemble against direct integration of the same tracers, radial bins 0.001 wide.

| Periods | Tracers in a different bin | χ²/dof | Largest bin difference, in σ | Eccentricity profile, relative RMS difference |
|---|---|---|---|---|
| 10 | 0 of 200,000 | 0 | 0 | 3.9e-7 |
| 100 | 1 | 3.8e-6 | 0.02 | 4.1e-7 |
| 1000 | 0 | 0 | 0 | 1.4e-5 |
| 2000 | 1 | 5.1e-6 | 0.03 | 1.3e-5 |

Lane depth and position at 2000 periods are identical between direct and hybrid to four digits (2:1 0.4672 at 0.6305; 3:2 0.4577 at 0.7635; 4:3 0.4773 at 0.8265). C8 passes with four to five orders of margin. v2e moved 34 tracers of 200,000 at the same horizon; B1 moves one. The lanes themselves still lie inside the directly integrated cores.

## Economics

Measured and modelled figures are kept in separate tables. Nothing in this section has touched a GPU.

### Measured: counts (sealed cases)

| | B1 (this study) | v2e (region-split) | Direct |
|---|---|---|---|
| Directly integrated fraction, μ 10⁻⁵, 2000 periods | 12.3 % (P1) | 29.8 % (V1), 30.4 % (same labels as P1) | 100 % |
| Same, μ 3 × 10⁻⁵, 1000 periods | 24.4 % (P2, fails accuracy) | 53.3 % (V2) | 100 % |
| Same, μ 10⁻⁴ | 46.8 % (P3, 600 periods, fails accuracy) | ≥ 75 % (tuning) | 100 % |
| Grid nodes, padding included | 66,624 (1,041 × 64) | 33,856 (529 × 64) | 0 |
| Validation probes | 4,096 | 2,048 | 0 |
| Integrated trajectories at N = 10⁶ | 193,000 (5.2× fewer) | 334,000 (3.0×) | 10⁶ |
| at N = 10⁷ | 1.30 M (7.7×) | 3.02 M (3.3×) | 10⁷ |
| at N = 10⁸ | 12.3 M (8.1×) | 29.8 M (3.4×) | 10⁸ |
| Ceiling | 8.2× | 3.4× | 1× |

### Measured: unit costs (CPU, f64, one thread, this prototype)

| Operation | B1 | v2e | Direct |
|---|---|---|---|
| Second-order WH step | – | – | 56 ns |
| Fourth-order WH sub-step (used for every trajectory here) | 52–54 ns | same | same |
| Reconstruct one tracer (interpolate corrections, rates, 128-harmonic sum, table lookups, Kepler solve) | **1.75 µs = 31 steps** | 1.28 µs = 23 steps | – |
| Fit one state to the model (start-up, node refresh, edits) | 20.4 µs | 2.9 µs | – |
| Table generation per moon mass | 1.92 ms per radius; 7.7 s on one thread, 1.57 s on 8, **1.39 s on 16** | 0.3 s, once, independent of mass | – |
| Table storage per moon mass | **98.4 MB** f64 (49 MB as f32) | 4.9 MB, once | – |
| Per reconstructed tracer | 104 B (label, model, Jacobi constant) | same | 32 B |
| Nodes, and upsampled correction field | 9.6 MB, 17 MB | 4.9 MB, 8.7 MB | – |

In the sealed runs, on 8 threads at idle priority beside other work, reconstruction was timed at 2.3–7.5 µs and a sub-step at 60–160 ns; the single-thread figures above are the ones used below.

### Derived from the measured unit costs (CPU)

| Event | B1 | v2e |
|---|---|---|
| Start-up fits, N = 10⁶ | 18 s of thread time (2.2 s on 8 threads) | 2 s of thread time |
| One refresh of the correction field (refit every node) | 1.4 s of thread time (0.17 s on 8) | 0.1 s |
| One moon-mass edit, N = 10⁶ | 7.7 s table + 18 s refits of thread time; about 3.8 s wall on 8 threads | 2 s of refits; no table |
| Same, N = 10⁷ | about 24 s wall on 8 threads | about 2.5 s |

How often the correction field must be refreshed between checkpoints was not tested. Every accuracy figure in this study is at a checkpoint.

### Modelled: GPU frame cost

Model, as registered: per frame N·[(1 − f)·c_r + f·S·c_s] + (nodes + probes)·S·c_s, against N·S·c_s for direct integration. c_s = 0.037 ns per tracer-step is the project's measurement on the RTX 5060 Ti. S is steps per frame at 60 frames per second and 40 steps per period. c_r is the cost of one reconstruction; the primary value scales the measured CPU ratio (31 steps for B1, 23 for v2e) and the optimistic value is 3 steps. Every bulk tracer is reconstructed every frame. Generated by `econ.awk`; full output in `runs/econ-60hz.txt`.

N = 10⁶, μ = 10⁻⁵:

| Simulated rate | S | Direct | B1, measured ratio | B1 / direct | v2e, measured ratio | v2e / direct | B1, optimistic | v2e, optimistic |
|---|---|---|---|---|---|---|---|---|
| 0.1 periods/s (release minimum) | 0.067 | 0.0025 ms | 1.01 ms | 409× | 0.59 ms | 239× | 0.098 ms | 0.079 ms |
| 5 periods/s | 3.3 | 0.123 ms | 1.03 ms | 8.4× | 0.63 ms | 5.1× | 0.121 ms | 0.119 ms |
| 100 periods/s (stress) | 67 | 2.47 ms | 1.48 ms | 0.60 | 1.41 ms | 0.57 | 0.57 ms | 0.90 ms |
| 417 periods/s (device limit) | 278 | 10.3 ms | 3.00 ms | 0.29 | 4.02 ms | 0.39 | 2.09 ms | 3.51 ms |

- With the measured ratio, **B1 is no cheaper than v2e at 100 periods per second** (1.48 against 1.41 ms). It reconstructs more tracers, each at higher cost, and that cancels the stepping it saves. It is ahead only near the device limit.
- At N = 10⁷ the ratios to direct are 0.54 (B1) and 0.54 (v2e) at 100 periods/s, and 0.23 and 0.36 at 417.
- At μ = 3 × 10⁻⁵ (P2's fraction, which failed accuracy) B1 is 0.67 of direct at 100 periods/s.
- Not in this model: node refits, probe checks, angular upsampling of the correction field, table regeneration, and the fourth-order integrator the nodes and hand-overs currently need (region-split's G2 showed hand-over failing on the second-order production kernel).

### Modelled: reconstruction cost required to pass D2

D2 has two clauses. The table gives the largest c_r that satisfies each, at every operating point, for P1's measured fraction (12.26 %), 70,720 nodes and probes, reconstruction every frame.

| Simulated rate | Parity with direct needs c_r ≤ | One third of direct needs c_r ≤ | Measured CPU ratio |
|---|---|---|---|
| 0.1 periods/s | 0.061 steps (0.0023 ns) | 0.011 steps (0.0004 ns) | 31 steps |
| 5 periods/s | **3.1 steps (0.113 ns)** ← D2 clause | 0.53 steps (0.020 ns) | 31 steps |
| 100 periods/s | 61 steps (2.27 ns) | **10.6 steps (0.39 ns)** ← D2 clause | 31 steps |
| 417 periods/s | 256 steps (9.5 ns) | 44 steps (1.64 ns) | 31 steps |

- **To pass D2 a GPU reconstruction must cost at most 3.1 integrator steps (0.113 ns per tracer per frame).** The 5 periods/s clause binds. That is ten times cheaper, relative to a step, than the CPU prototype.
- The 100 periods/s clause alone needs 10.6 steps, three times cheaper than measured.
- At N = 10⁷ the limits loosen slightly: 3.3 steps for parity at 5 periods/s, 15.5 steps for one third at 100.
- At the release minimum no reconstruction can pay: it would have to cost less than a sixteenth of one step. Direct stepping of a million tracers there is 0.0025 ms per frame.
- For v2e at N = 10⁶ the one-third clause cannot be met at any reconstruction cost, because 29.8 % direct plus 3.6 % nodes and probes already exceeds one third. At N = 10⁷ it needs 3.0 steps at 100 periods/s.

**Reconstruction frequency.** The limits scale inversely with reconstructions per second. If positions were reconstructed 10 times a second instead of 60 (`runs/econ-10hz.txt`), parity at 5 periods/s would need 18 steps and one third at 100 periods/s would need 64, and the measured 31 steps would give 1.6× direct at 5 periods/s and 0.26 at 100. Nothing in this study shows how to draw frames between reconstructions without stepping or reconstructing; that is not a tested mode.

**Is 3.1 steps reachable?** Not shown. The reconstruction as built sums 80–128 harmonics because tabulating the conjunction kick needs about 2,000 phase samples per radius at the accuracy the *fit* requires (10⁻¹⁰). Evaluation alone tolerates much larger table error than fitting does, so f32 textures might serve for evaluation with fits kept on the CPU in f64. That is a conjecture; this study did not test it, and by instruction no further optimisation cycle was run.

## What was learned

1. **The Floquet coupling is the whole gain.** A nonlinear forced table by itself (B0) changes nothing. Adding the linearised neighbourhood of each periodic orbit removes the term that set the old bands: about 1000× less un-interpolable signal at 0.6 % from a first-order resonance.
2. **The floor is the resonance itself.** Tables exist to within 0.03 % of each first-order resonance, fits work to 0.3 %, and the hybrid is inside tolerance beyond 0.31–0.45 %. Inside that the forced and free motions are comparable and nothing linear in free eccentricity applies. That core scales as μ^(2/3).
3. **Second-order resonance cores did not shrink with the model**, only with the grid (0.14 % → 0.05 %).
4. **Accuracy is governed by mean motion.** A table error of 10⁻⁸ becomes 10⁻⁴ of phase in 1000 periods. This sets the table resolution, forces the first-order kick to stay analytic, and is why reconstruction did not get cheaper.
5. **Warm and edited rings need the next order.** Frequencies depend on e². A second-order normal form, or nodes over a third label (eccentricity), would be required. Neither was built; the registration allowed two variants only.

## Fundamental limitations (adding to the region-split list)

1. Same scaling law, smaller coefficient. Above about 3 × 10⁻⁵ the method is neither accurate enough nor economical.
2. The saving in trajectories (5–8×) does not convert into a saving in work at the rates the first milestone runs at, because reconstruction is paid per tracer per frame and stepping per tracer per step.
3. Per-tracer phase accuracy requires free eccentricity below about 10⁻⁴. A mass edit violates that for the whole ring.
4. Tables are per moon mass: 98 MB and 1.4–7.7 s each. A second moon, an eccentric moon or an inclined one adds table dimensions.
5. Worst-case bulk error grows linearly with time and crosses tolerance near 5,300 periods at μ = 10⁻⁵ (P1L). The probes, four per radial cell, missed the one tracer that crossed.
6. All guarantees are at checkpoints, against the same fourth-order integrator, in the planar circular restricted problem.

## What this remains good for

- Surveys of a cold ring under a fixed, light moon at very high time acceleration, up to a few thousand periods, where phase of individual tracers is wanted: 12 % of tracers integrated, the rest reconstructed to 5e-6 at p99.
- A fast, accurate analytic model in its own right. Without any nodes the B1 model alone had p99 error 1.0e-3 at 1000 periods on the tuning seed, against 1.8e-2 at 2000 for the first-order model in the earlier study.
- Dissipative rings, where damping removes free eccentricity and drives particles onto exactly the periodic orbits tabulated here. Still untested.

## Deviations and caveats

- No deviation from the frozen configuration. Each sealed case ran once, with one interruption: the session ended while P9 was running, before its first checkpoint. Its partial output is kept as `runs/P9.interrupted.tsv`, and P9 and P1L were then run in full with the frozen binary and flags (`runs/sealed.log`). No completed case was rerun. The interruption is recorded here and not in PROTOCOL.md so that the frozen file keeps its hash.
- Six amendments were made between registration and the second freeze, all on tuning seeds and all listed in PROTOCOL.md. One of them (disabling the label-distortion guard) went beyond the tuning the registration allowed and is declared there as a deviation.
- The band constants were tuned on two seeds at μ = 10⁻⁵. The failures at 3 × 10⁻⁵ and 10⁻⁴ show that tuning does not transfer through the μ^(2/3) rule.
- The author of the method wrote the tests.
- GPU figures are a model with one measured input from the project (0.037 ns per step) and CPU cost ratios. They are not predictions of a GPU implementation.
