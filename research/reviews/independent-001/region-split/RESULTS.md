# Region-split reconstruction · results

2026-12-18. Standalone CPU f64 prototype, [proto/](proto/). Protocol frozen before any sealed case ([PROTOCOL.md](PROTOCOL.md), hashes in [FREEZE.txt](FREEZE.txt)). Exploratory history, including every abandoned variant, is in [DESIGN.md](DESIGN.md). Raw output of every run is in [runs/](runs/). No GPU was used and no engine file was touched.

## Answer

**Partly, and less than the first probe suggested.** For a static, cold ring driven by one moon on a circle, every tracer outside declared resonance bands can be reconstructed from its own closed-form model plus corrections interpolated from about 34,000 node trajectories, and it stays within 2.5 × 10⁻⁴ of its directly integrated state in every component (position, velocity, phase) through 8000 periods. That held, with no exception, on every static unseen case.

But the bands are wide. The fraction that must still be integrated directly is 30 % at moon mass 10⁻⁵, 53 % at 3 × 10⁻⁵ and 99 % at 3 × 10⁻⁴. So the saving in integrated trajectories is about **3.4× at 10⁻⁵, 1.9× at 3 × 10⁻⁵, and nothing by 3 × 10⁻⁴**, however many tracers are displayed.

Three things break it outright: a live moon-mass edit, a warm ring, and any attempt to hand a tracer back from direct integration to reconstruction. All three were predicted before the sealed runs and all three failed as predicted.

## Sealed cases

Tolerance 2.5 × 10⁻⁴ on max(|Δr|/r₀, |Δθ|, |Δṙ|/v_c, |Δθ̇|/n₀). Audit 16,384 unseen labels (4,096 for V1L, 200,000 for V6). Grid 513 × 64 (33,856 nodes with padding) plus 2,048 probes.

| Case | Setting | Direct from start | Promoted later | C1 bulk over tolerance | Bulk max error | C5 promoted class | C6 whole ensemble | Verdict | Predicted |
|---|---|---|---|---|---|---|---|---|---|
| V1 | μ 10⁻⁵, 2000 periods | 27.4 % | 2.4 % | none | 1.1e-4 | **fail** (2.4 % > 2 %; p99 3.7e-4; 19 of 395 over) | pass (p99 6.9e-5, max 5.1e-4) | **fail on C5 only** | pass |
| V1L | same, 8000 periods | 27.0 % | 5.9 % | none | 2.46e-4 | **fail** (5.9 %; p99 1.6e-3; 74 of 240 over) | **fail** (p99 5.1e-4, max 1.7e-3) | bulk holds, promoted class fails | C1–C4 hold, C5 at risk |
| V2 | μ 3 × 10⁻⁵, 1000 periods | 50.4 % | 2.9 % | none | 7.9e-5 | **fail** (2.9 % > 2 %; p99 4.5e-4; 43 of 471 over) | pass (max 4.8e-4) | **fail on C5 only** | pass |
| V3 | μ 3 × 10⁻⁴, 300 periods | 99.2 % | 0 | none | 3.5e-5 | n/a | pass | uneconomical | uneconomical |
| V4 | ring 0.60–0.90, 1000 periods | 46.7 % | 0.9 % | none | 1.1e-4 | pass (p99 2.7e-4; 2 of 153 over) | pass (max 2.7e-4) | **pass** | pass |
| V5 | edits 10⁻⁵ → 4 × 10⁻⁵ → 1.5 × 10⁻⁵ | 27.3 % | 72.7 % | **2,323 at 250 periods** | 3.6e-3 | **fail** | **fail** (max 4.9e-3) | **fail** | fail |
| V6 | μ 10⁻⁵, 200,000 tracers, 2000 periods | 27.8 % | 1.4 % | none | 1.2e-4 | pass (1.4 %; p99 3.5e-4; 137 of 2,878 over) | pass (p99 5.1e-5, max 4.5e-4) | **pass**, including C8 | pass |
| V7 | warm ring, σ_e 10⁻³, 400 periods | 27.9 % | 72.1 % | **375 at 5 periods** | 8.4e-4 | **fail** | **fail** | **fail** (C2: 3.9 % of signal at ten periods) | fail |

Other bulk criteria, worst checkpoint of each static case: RMS position error over moon signal at ten periods 1.6e-6 to 9.0e-6 (bound 1 %); p99 |Δa|/a 1.8e-6 to 1.1e-5 against 1e-5 (V3's 1.08e-5 is over by 8 % on the 136 tracers that were still reconstructed there); p99 |Δe| 3.1e-6 to 1.0e-5 against 2e-5.

**Two of my predictions were wrong.** V1 and V2 were predicted to pass and fail C5: slightly more than 2 % of tracers were handed over late, and 5–9 % of those drifted past tolerance. The tuning seeds had shown 0.4 % promoted at 1000 periods. The unseen seeds and the longer horizon show more, because second- and third-order resonances keep emerging. V6, the same setting as V1 with a different seed, came in at 1.4 % and passed, so C5 at 2000 periods sits on the boundary and depends on which cells the probes happen to catch.

Tally of the static cases against all criteria: V4 and V6 pass; V1 and V2 fail C5 only; V1L fails C5 and C6; V3 is uneconomical as predicted. Bulk criterion C1 was never violated in any of them.

### What the bulk looks like (V1, 11,500–11,900 reconstructed tracers)

| Periods | Position p50 | p99 | max | RMS / signal | \|Δa\|/a p99 | \|Δe\| p99 | Phase p99 |
|---|---|---|---|---|---|---|---|
| 10 | 2.5e-10 | 9.6e-8 | 8.8e-7 | 8.3e-6 | 4.0e-9 | 4.0e-9 | 9.6e-8 |
| 100 | 9.2e-8 | 9.2e-6 | 3.5e-5 | 6.1e-5 | 1.7e-6 | 2.4e-6 | 8.9e-6 |
| 400 | 3.7e-7 | 2.5e-5 | 6.7e-5 | 3.9e-5 | 1.6e-6 | 3.1e-6 | 2.4e-5 |
| 1000 | 3.9e-7 | 2.3e-5 | 6.1e-5 | 1.6e-5 | 1.5e-6 | 2.8e-6 | 2.3e-5 |
| 2000 | 3.8e-7 | 2.4e-5 | 1.1e-4 | 1.1e-5 | 1.4e-6 | 2.1e-6 | 2.4e-5 |

The error rises over the first few hundred periods and then stops. It is the second-order forced response, which the model lacks and no label grid can hold (see "Why the bands are where they are"). At 8000 periods the bulk maximum is 2.46e-4, inside tolerance by 2 %. That margin is too thin to promise anything beyond 8000.

### Against EXP-018 to EXP-027, same audit labels

| Method | Trajectories integrated at N = 10⁶ | p99 position error, all tracers, at 25 / 100 / 400 / 2000 periods |
|---|---|---|
| Direct integration | 1,000,000 | 0 by definition |
| EXP-018 field, 129 × 64 | 8,256 | 2.9e-3 / 8.0e-2 / 1.3 / 1.5 |
| EXP-021 dense field, 1,025 × 128 | 131,200 | 1.3e-5 / 7.8e-4 / 9.2e-2 / not run |
| Region-split (V1) | ≈ 334,000 (298,000 direct, 33,856 nodes, 2,048 probes) | 2.7e-7 / 7.8e-6 / 2.4e-5 / 6.9e-5 |

- The dense EXP-021 field gives 0.078 % at 100 periods here against 0.083–0.091 % published for 100–125 periods in EXP-026/027, so the re-implementation is faithful. It exceeds 0.1 % by 150 periods and 9 % by 400.
- Restricted to the bulk labels only, the EXP-018 field has p99 1.9e-3 at 100 periods and 3.6e-2 at 2000; the forced/free reconstruction has 9.2e-6 and 2.4e-5. That is the 200–1500× improvement the first probe pointed to, and it is real. **It is an accuracy gain in the bulk, not a cost gain**: region-split integrates 2.5× more trajectories than the dense EXP-021 grid. What it buys is that the answer stays right for 8000 periods instead of 100.
- EXP-026/027's adaptive controllers were not rerun (their scripts write inside the shared archive). Their published horizon ends at 125 periods.

## Density and resonance preservation (V6)

200,000 unseen tracers, hybrid ensemble against direct integration of the same tracers, radial bins 0.001 wide.

| Periods | Tracers in a different bin | χ²/dof between profiles | Largest bin difference, in σ | Eccentricity profile, relative RMS difference |
|---|---|---|---|---|
| 10 | 0 of 200,000 | 0 | 0 | 4.8e-7 |
| 100 | 21 | 9.9e-5 | 0.07 | 9.0e-5 |
| 1000 | 27 | 1.8e-4 | 0.10 | 1.2e-4 |
| 2000 | 34 (0.017 %) | 1.2e-4 | 0.07 | 9.8e-5 |

Lane depth and position at 2000 periods, direct / hybrid: 2:1 0.5104 / 0.5104 at 0.6305; 3:2 0.5152 / 0.5152 at 0.7635; 4:3 0.4305 / 0.4305 at 0.8245. Identical to four digits, as they must be: the lanes lie inside the directly integrated bands. C8 passes with two to three orders of margin. For scale, the project's f32-against-f64 comparison (E1) reported χ²/dof 0.010 and a 0.42 % eccentricity-profile difference at 2000 periods.

The resonances are preserved because they are not reconstructed. What the test shows is that reconstructing everything *around* them does not blur their edges or shoulders.

## Costs

**Trajectories.** Integrated = nodes + probes + (direct fraction) × N. Nodes and probes do not grow with N.

| N displayed | V1 (μ 10⁻⁵): integrated | Saving | V2 (μ 3 × 10⁻⁵): integrated | Saving |
|---|---|---|---|---|
| 10⁶ | 334,000 | 3.0× | 569,000 | 1.8× |
| 10⁷ | 3.02 M | 3.3× | 5.37 M | 1.9× |
| 10⁸ | 29.8 M | 3.4× | 53.3 M | 1.9× |

The grid is not the lever. On the tuning seed at 400 periods, grids from 129 × 32 (4,640 nodes) to 1,025 × 64 (66,624 nodes) gave the same bulk error (4.9e-5 to 9.8e-5). A coarser grid only widens the bands, from 26 % to 39 %, because a cell is direct when any node of its stencil is flagged.

**Measured on the CPU, this prototype, one thread:**

| Operation | Cost |
|---|---|
| Direct step, fourth-order WH, per sub-step | 53 ns (384 sub-steps per period: 20 µs per tracer-period) |
| Direct step, second-order WH at 40 per period | ≈ 55 ns per step (2.2 µs per tracer-period) |
| Reconstruct one tracer (model with 128-harmonic sums, element correction, 16-tap interpolation) | 1.4–1.6 µs |

One reconstruction costs about as much as 27 production-resolution steps, i.e. 0.7 periods of direct stepping. The prototype sums harmonics explicitly; a table lookup would be cheaper.

**Memory (prototype, f64).** Per node: 32 B state, 80 B model, 32 B correction. Upsampled correction field 529 × 512 × 4 values. Forcing table 2,380 radii × 129 harmonics × 2. Per reconstructed tracer: 16 B label, 80 B model, 8 B Jacobi constant. Per direct tracer: 32 B. **A reconstructed tracer is not smaller than a lean direct one.**

**Expected GPU workload — modelled, not measured.** Inputs: the project's measured 0.037 ns per batched tracer-step on the RTX 5060 Ti, and an assumed reconstruction cost of 3–27 step-equivalents per tracer per frame (3–10 if the forced response and corrections become texture fetches; 27 is the CPU ratio above). With S steps per frame, direct stepping of everything costs N·S·0.037 ns and region-split costs N·[(1 − f)·c_r + f·S·0.037 ns]. For N = 10⁶ and f = 0.30:

| Simulated rate at 60 fps | S | Direct, all | Region-split, c_r = 0.11 ns | c_r = 0.37 ns | c_r = 1.0 ns |
|---|---|---|---|---|---|
| 0.1 periods/s (release minimum) | 0.065 | 0.002 ms | 0.08 ms | 0.26 ms | 0.70 ms |
| 5 periods/s | 3.3 | 0.12 ms | 0.11 ms | 0.30 ms | 0.74 ms |
| 100 periods/s (stress) | 65 | 2.4 ms | 0.80 ms | 0.98 ms | 1.4 ms |
| 417 periods/s (device limit) | 271 | 10 ms | 3.1 ms | 3.3 ms | 3.7 ms |

The ceiling is 1/f = 3.3×. Below roughly 5–40 periods per second, reconstructing every frame costs more than stepping. At the release target it costs 30–300× more. Node integration, node refits, probes and the CPU-side spectral upsampling are not in this table. None of these numbers has touched a GPU.

## When it becomes uneconomical

| Condition | Evidence | Consequence |
|---|---|---|
| Moon mass above about 5 × 10⁻⁵ | 53 % direct at 3 × 10⁻⁵ (V2), ≥ 75 % at 10⁻⁴ (tuning), 99 % at 3 × 10⁻⁴ (V3) | Band half-width grows as μ^(2/3) until the bands merge |
| Ring closer to the moon | 48 % direct for 0.60–0.90 (V4) against 30 % for 0.55–0.85 | First-order resonances crowd toward the moon |
| Slow simulated time | Cost model above | Per-frame reconstruction exceeds stepping below 5–40 periods/s |
| Any moon-mass edit | V5: 100 % direct within 250 periods of the first edit | Falls back to direct integration of everything |
| Eccentricity dispersion above about 10⁻⁴ | 1.4 % of signal at σ_e = 3 × 10⁻⁴ (tuning), 3.9 % at 10⁻³ (V7) | Fails the 1 % signal gate at ten periods |
| Horizons where phase of every tracer matters, beyond ~2000 periods | V1L: promoted class 5.9 % with p99 1.6e-3 at 8000 | Late hand-overs drift |
| Tighter tolerance | Bands scale as tolerance^(−1/3) | 10× tighter tolerance roughly doubles the bands |
| Low-order integrator | G2 below | Hand-over pin fails |

## What was learned about each requested item

1. **Forced/free decomposition.** Works. Corrections must be applied to the free orbital elements, not added to the output state, and each node must be refitted every checkpoint. The first-order model alone is good to 0.8–1 % of the moon signal with a growing phase error (p99 1.8e-2 at 2000 periods); with interpolated element corrections the bulk is at 2.4e-5.
2. **Direct in bands, reconstruction in the bulk.** Works for static cases. Bulk criterion C1 held strictly in V1, V1L, V2, V3, V4, the dense-grid run and both control runs.
3. **Automatic identification of regions.** Three model-derived indicators were tried. The label-distortion measure ν gives bands that are far too narrow. ν times guiding-centre excursion is not universal across resonances (two orders of magnitude apart). What works is a declared list: relative half-width 0.0125·(μ/10⁻⁵)^(2/3) around first-order resonances and 0.0025·(μ/10⁻⁵)^(2/3) around second-order ones. It is physics-based in its scaling and empirical in its two constants. The scaling held from 10⁻⁵ to 3 × 10⁻⁵ (direct fraction 1.84×, predicted 2.08× before overlap).
4. **Adaptive boundaries.** Bands recompute instantly from the resonance list when the mass changes, and probes add cells as slow resonances emerge. They only ever grow. After V5's mass decrease nothing could be released.
5. **Transitions without replay.** Reconstruction → direct works only if done while the reconstruction is still accurate to far below tolerance. Pinning the speed to the tracer's own Jacobi constant is essential (N2: without it promoted p99 error at 400 periods is 1.9e-2 against 7.6e-5, 250× worse, 97 of 105 over tolerance) but it fixes semi-major axis only, and the remaining eccentricity error still becomes a phase drift. Direct → reconstruction does not work at all (N1: p99 2.1e-2 after 5 periods, 1.0e-1 after 25).
6. **Velocity, density, eccentricity, phase.** Velocity and phase errors track position error in every case (same percentiles to two digits). Semi-major axis and eccentricity are reconstructed to ~2e-6 at p99. Density: see V6.
7. **Independent online error estimation and fallback.** Estimating error from the nodes themselves failed twice: one variant was anti-conservative for a few tracers, the other 30–100× too conservative at the median. Independent probes, four per radial cell, work in the sense that no unflagged bulk tracer in the audit set was ever over tolerance in a static case. They sample only at checkpoints. In V5, 2,323 bulk tracers went over tolerance between two checkpoints.

## Additional pre-registered tests

| Test | Result | Predicted |
|---|---|---|
| N1 hand-back (end of V5): model alone from exact states | p99 2.1e-2 at +5 periods, 4.0e-2 at +10, 1.0e-1 at +25. Rejected. | rejected |
| N2 no Jacobi pin, 400 periods | promoted p99 1.9e-2 against 7.6e-5 with the pin | ≥ 10× worse |
| G2 every trajectory on second-order WH at 40 steps per period, 400 periods | Bulk: none over tolerance, max 2.1e-4 (thin). Promoted: 7.6 % of tracers, p99 1.0e-2, 454 of 1,246 over tolerance. Whole-ensemble p99 1.2e-3. | bulk within tolerance: **right for the bulk, and I did not foresee the promoted class failing** |
| R grid sweep (tuning seed) | bulk error independent of grid | independent beyond 257 radii: right, and true even at 129 |

G2's failure has a clear cause. A second-order map at 40 steps does not conserve the analytic Jacobi integral; it conserves a nearby one that differs by O(μh²). Pinning a handed-over tracer to the analytic value injects that difference as a semi-major-axis error. Hand-over therefore needs either a high-order integrator or the corrected invariant of the map actually in use.

## Why the bands are where they are

The model is first order in the moon's mass. The largest term it lacks is the second-order forced response. That term depends on the tracer's *current* synodic angle, so over initial labels its phase winds radially with wavelength 2π/(p·ω′·t), about three nodes of a 513-node grid at 100 periods and far less later. No grid over labels can hold it. Its amplitude is bounded and falls as μ²/δ³ with relative distance δ from a first-order resonance (measured exponent 2.8). The band edge is simply where that amplitude equals the error one will accept, which gives half-width ∝ μ^(2/3)·tolerance^(−1/3). Second-order resonances add narrow bands that take hundreds of periods to appear and do not saturate on these horizons; third-order ones follow later, which is why the promoted class keeps growing in V1L.

A mass edit fails for a related reason. The edit shifts each guiding centre by an amount that depends on the synodic phase at that instant. At second order that shift is not in the model, and it too winds over labels, so the post-edit mean-motion correction cannot be interpolated and the resulting phase error grows linearly from the edit.

## Beyond planetary rings

The method needs all of the following. None was assumed; each was tested or follows from a tested failure.

| Requirement | Why | Tested by |
|---|---|---|
| Dynamically cold: free eccentricity times the highest important harmonic much less than tolerance over signal. In practice σ_e ≲ 10⁻⁴ here. | The forced response is tabulated for a circular guiding orbit | V7, tuning S2 |
| The population is a smooth two-dimensional sheet over labels | Corrections are interpolated over labels | N1 |
| Regular (non-chaotic) motion outside declared bands | Corrections must be smooth and bounded | V3, band scaling |
| Perturber parameters fixed since the sheet was last smooth | V5 | V5 |
| An exact invariant, and an integrator that respects it, for any hand-over | N2, G2 | N2, G2 |

- **Debris fields** (eccentricities 10⁻²–10⁻¹, inclined, six-dimensional spread, close encounters): fail the first three requirements. Not applicable.
- **A fresh break-up cloud** is formally a smooth sheet over ejection velocity, but its eccentricities are large and it shears around the orbit within a few periods. Not applicable as built.
- **Several moons, or an eccentric or inclined moon**: the first-order forced responses superpose and the tables gain a dimension, so the bulk method should carry over [derived, untested]. There is no Jacobi constant, so hand-over without replay is lost and bands must be final from the start.
- **Dissipative rings** (collisions, viscosity, gas drag): damping removes free eccentricity, which is the part that makes reconstruction hard, and drives particles onto the forced streamlines that the model already describes. This is the regime of streamline ring models [Hahn & Spitale 2013, cited in the review's sources]. It may be the most favourable generalisation, and it is **untested here**.
- **Real planetary rings** are far colder than anything in this test (e ~ 10⁻⁶–10⁻⁴), so the cold requirement is not the obstacle for them. The band fraction is.

## Fundamental limitations

1. **The band fraction is set by physics, not by resolution.** It follows from a first-order model and scales as μ^(2/3). No grid, estimator or controller changes it.
2. **Regions are one-way.** Once a tracer has been through a resonance band its state is not a smooth function of its label, and the model alone is wrong by percent within a few periods.
3. **Hand-over without replay is a degraded operation.** It needs an invariant, an integrator that conserves that invariant, and an early trigger, and even then 5–30 % of handed-over tracers drift past tolerance over thousands of periods.
4. **Live edits are not survivable** in label-space interpolation.
5. **Error can only be measured by independent trajectories.** Nothing derived from the nodes was trustworthy.
6. **Checkpoint sampling.** Every guarantee above is at checkpoints. Between them, errors were once seen to grow faster than linearly.
7. **One integrator, one frame.** Reported errors are against direct integration with the same fourth-order scheme. They say nothing about that scheme's own error.

## What might change the picture (untested)

- **Nonlinear forced response from periodic orbits.** In the rotating frame each streamline is a periodic orbit. Tabulating those orbits and their linearised (Floquet) neighbourhood numerically would replace the first-order forced table with one exact to all orders in μ and first order in free eccentricity. That removes the μ²/δ³ term that sets the bands, and the same tables would cover mildly warm rings. This is the one change that could alter the scaling law.
- **Interpolation at matched current phase.** Each ring of nodes can be resampled by a trigonometric shift so that terms depending on current phase are compared at equal phase across radii. That is the designed repair for edits.
- **Dissipation**, as above.

None of these is supported by a measurement in this study.

## Deviations and caveats

- No deviation from the frozen configuration. Each sealed case ran once.
- V5's prediction was changed from pass to fail before the freeze, after tuning run S1 showed an edit breaking the bulk. V5 therefore confirmed a known failure on an unseen schedule; it was not a blind test of whether edits work.
- The band constants were tuned on two seeds and two masses at up to 1000 periods. V1L's 8000 periods and V4's ring are extrapolations of that tuning, and V1L's bulk margin at 8000 periods (2 %) shows the extrapolation is near its end.
- The author of the method wrote the tests. Seeds, masses, ring geometry and edit schedule of the sealed cases were fixed in DESIGN.md before the method existed in its final form.
- Earlier statements in this review are superseded where they conflict: Stage 3 item 3 guessed "about 70 % of labels need no trajectory" at μ = 10⁻⁵, which matches (70 %), but its hope of 10–100× more displayed tracers per integrated trajectory does not survive: the measured figure is 3.4×.

## Follow-up (added 2026-12-18)

The first item under "What might change the picture" was tested in [../periodic-orbit/](../periodic-orbit/RESULTS.md). It cut the direct fraction from 30 % to 12 % at moon mass 10⁻⁵ and did not change the scaling law or the economics. Nothing above was altered.
