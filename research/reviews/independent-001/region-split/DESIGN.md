# Region-split reconstruction · design and exploratory log

Started 2026-12-18. Standalone CPU f64 work. Nothing here is engine code. This file records the method, what was tuned, and which cases are sealed. The pre-registered protocol is [PROTOCOL.md](PROTOCOL.md) and is frozen before any sealed case is run.

## Question

Can millions of physically meaningful tracers be represented by substantially fewer independently integrated trajectories, at a declared accuracy, with the system itself deciding where that is safe?

## Method

**Labels.** Each tracer keeps its initial position (a₀, φ₀) on the initial sheet. Everything interpolated is a function of the label.

**Forced/free model, version 2.** A tracer's state at time t is modelled as

- a *free* Kepler orbit with elements (a_f, e, ϖ, M) fixed at the start of the current epoch, advanced with mean rate Ω and apsidal rate ϖ̇ that include the axisymmetric part of the moon's field, plus
- a *forced* linear response (x_f, y_f) evaluated at the free orbit's guiding radius ā = a_f(1 − e²) and at its **current** synodic angle ψ = λ − λ_moon.

The forced amplitudes come from a direct Fourier transform of the exact perturbing acceleration around a circle (128 harmonics, tabulated per unit moon mass over ā). The model is fitted by exact inversion: given a state at the epoch start, find the free elements such that model(epoch start) equals that state. Version 1 (the first probe) used a linear epicycle; version 2 uses the full ellipse so that it stays valid after edits and for warm populations.

**Remainder.** A grid of *node* trajectories over labels is integrated directly. At a checkpoint each node stores truth minus model in (r, θ, ṙ, θ̇). A reconstructed tracer is its own model plus the remainder interpolated at its label (4 × 4 Lagrange cubic).

**Regions.** Radial cells are either *bulk* (reconstructed) or *direct* (every tracer integrated). A cell is direct if any of the four radial nodes in its stencil is flagged. Flags only ever turn on.

**Automatic identification.**
1. *A priori, no integration:* ν = |∂ā/∂a₀ − 1| from the fitted models at the nodes. It measures how strongly the label-to-guiding-centre map is distorted, which is what breaks linear response near a resonance. Flag where ν > ν* or the fit fails. Recomputed instantly when the moon mass changes.
2. *Online, from the nodes:* skip-one interpolation of the remainder at spacing 2Δ and 4Δ, radially and in angle. The ratio of the two says whether the field is resolved, and the estimate of fine-grid error is e(2Δ) divided by that ratio (clamped to 1…16), times a safety factor. Flag where the estimate exceeds a trigger fraction of the tolerance.
3. *Independent check:* probe trajectories at random labels, never used for reconstruction. A probe whose actual error exceeds its cell's estimate flags the cell and raises the safety factor. A probe above the trigger flags the cell outright.

**Transitions without replay.** A tracer in a newly flagged cell starts being integrated from its reconstructed state at that moment. At a moon-mass edit every bulk tracer's model is refitted from its reconstructed state, and node models are refitted from their exact states. No history is recomputed.

**Audit.** A separate random label set, never seen by any decision, measures the result.

## Declared simplifications

- Planar. Planet-centred frame with indirect term. G = 1, planet mass 1, moon on a circular orbit at radius 1.
- A mass edit keeps the moon on its circle and changes its angular rate to √(1+μ). The engine instead keeps the moon's velocity and lets its orbit become slightly eccentric (e ≈ |Δμ|). The difference in forcing is second order in μ.
- Times are quoted in units of 2π ("periods"); the true moon period differs by μ/2.
- Direct integration is a fourth-order composition of Wisdom–Holman steps in f64. Nodes, probes, audit truth and promoted tracers all use the same integrator, so reported errors are reconstruction errors, not integrator errors.

## Sealed cases

Not to be run, in whole or in part, until PROTOCOL.md is frozen.

| Id | What is unseen |
|---|---|
| V1 | Label seed 777001; horizon 2000 periods (tuning stops at 400) |
| V2 | Seed 777002; moon mass 3e-5 |
| V3 | Seed 777003; moon mass 3e-4 |
| V4 | Seed 777004; ring 0.60–0.90 (adds 5:4 and 6:5) |
| V5 | Seed 777005; edit schedule 1e-5 → 4e-5 at 150.37 → 1.5e-5 at 420.61 |
| V6 | Seed 777006; 200,000 tracers for density and lane fidelity |
| V7 | Seed 777007; warm ring, eccentricity dispersion 1e-3 |

**Tuning set (seen):** seeds 101 and 202 (labels), 303 (probes); moon mass 1e-5 and 1e-4; ring 0.55–0.85; horizons ≤ 400 periods. The first probe's seed 31415926 at 1e-5 is also seen.

## Exploratory log

Appended as work proceeds. Every entry here is exploratory.

### X00 · reproduction of the first probe (2026-12-18)

`case label=repro seed=31415926 grid=129x64 band=0.005 online=0 strides=1x1 T=100 steps=128` → [runs/x00-repro-probe.tsv](runs/x00-repro-probe.tsv). The re-implemented EXP-018 field gives p99 1.074e-4, 3.021e-3 and 8.194e-2 at 10, 25 and 100 periods, identical to the first probe's 0.01074 %, 0.30228 % and 8.19192 %. New code, new integrator, same numbers: the comparator is sound.

Self-test: fourth-order WH at 128 steps per period differs from RK4 at 20,000 steps by 3.9e-7 (max over 48 tracers including near-resonant ones, 50 periods); at 64 steps by 5.9e-6. 128 steps adopted. Model fit/eval round trip 1.3e-12; no-moon eccentric orbit against the integrator 4.4e-11.

### X01 · first automatic run, method v2a (additive polar remainder) — **negative**

`case label=x01 seed=101 grid=513x64 T=400 strides=4x1 steps=128` → [runs/x01-auto-513x64.tsv](runs/x01-auto-513x64.tsv). ν* = 0.1, tolerance 2.5e-4, trigger 0.5, safety 2.

| t (periods) | direct from start | promoted | bulk max error | promoted p99 error | promoted over tolerance |
|---|---|---|---|---|---|
| 10 | 5.4 % | 2.7 % | 2.7e-6 | 1.3e-5 | 0 |
| 100 | 5.4 % | 8.2 % | 1.1e-4 | 2.7e-3 | 114 of 334 |
| 400 | 5.4 % | 33.1 % | 8.0e-5 | 2.8e-2 | 946 of 1354 |

What worked: no bulk audit tracer ever exceeded tolerance. The a-priori indicator starts with only 5.4 % direct.

What failed:

1. **Hand-over without replay inherits a mean-motion error.** A tracer promoted from its reconstructed state carries the reconstruction's instantaneous error in semi-major axis (p99 ~1e-6 to 4e-6) as a permanent error in mean motion, and its phase then drifts linearly. 70 % of promoted tracers are over tolerance by 400 periods. This is the EXP-025 failure again.
2. **The direct fraction creeps.** Flagged cells grow from 7 % to 44 % of the ring between 10 and 400 periods, roughly as √t. Diagnosis: the additive remainder leaves the model's forced terms evaluated at the model's own, slightly wrong, phase. The difference is x̂·m·δΩ·t·sin(mψ): a term at the *current* synodic angle, so it winds radially and cannot be interpolated, with an amplitude that grows linearly in time and is largest next to the bands.
3. **The skip-one estimator becomes anti-conservative late**: actual/estimate reaches 12 at 400 periods and audit coverage falls to 95 %.

Changes made in response (method v2b), each kept switchable so the comparison can be rerun:

- **Element-space remainder** (`rem=elem`). Each node is refitted at the checkpoint and stores the correction to its model's free elements (δa, δk, δh, δλ). A tracer adds the interpolated correction to its own free elements and then evaluates the model, so the forced terms are evaluated at the corrected phase.
- **Spectral angular upsampling** (`ups=8`). Node fields are trigonometrically interpolated along each ring to 8× the angular resolution before the cubic stencil is applied. No extra trajectories.
- **Invariant-pinned hand-over** (`pin=1`). Each tracer's Jacobi constant is known exactly from its initial condition and is chained through edits with only an O(Δμ·ε) error. At promotion and at an edit the reconstructed state's speed is rescaled to that constant before it is used. This is the EXP-026 "conserved-speed correction". It is available only while a Jacobi constant exists (one moon on a circle). It is used only at representation transitions, never to correct the integrator, and the audit set that judges it is integrated with no projection.

### X02 · method v2b (element-space remainder, spectral angle, pinned hand-over)

[runs/x02-v2b-513x64.tsv](runs/x02-v2b-513x64.tsv). Hand-over fixed: promoted p99 error at 400 periods fell from 2.8e-2 to 1.7e-4 and tracers over tolerance from 946 to 9. **Creep not fixed**: 35 % direct at 400 periods against 38 %. The diagnosis in X01 item 2 was wrong.

### X03–X08 · where the bulk error actually is

Per-tracer and per-node dumps with a-priori bands only ([x03](runs/x03-profile.tsv), [x04](runs/x04-profile-400.tsv), [x05](runs/), [x07](runs/x07-nodefield.tsv), [x08](runs/x08-apriori-1000.tsv)).

- Away from resonances the reconstruction error is 1e-8 to 3e-6 and stays there. All large errors sit in the flanks of first-order resonances and at second-order resonances.
- Doubling the angular resolution changes nothing. Doubling the radial resolution cuts flank error about 12× at 100 periods.
- The raw node field shows why: on top of a smooth secular trend there is a radial zigzag with a period of about three nodes at 100 periods. It is the second-order forced response, which depends on the *current* synodic angle and so winds across labels with wavelength 2π/(p·ω′·t). The grid resolves it only early. Later it is pure interpolation error.
- **That error saturates.** Flank errors at 1000 periods equal those at 400 (e.g. 2.5e-4 → 2.2e-4 at 0.006–0.008 from resonance). Its amplitude falls as δ^−2.8 with relative distance δ from the resonance, consistent with μ²/δ³.
- **Second-order resonances do not saturate on this horizon.** 7:5 (0.799) and 9:7 (0.846) are invisible at 100 periods, reach 1.5e-3 at 400 and 4.7e-2 at 1000. 5:3 (0.711) shows nothing by 1000.
- Relative half-width at which the error reaches one fifth of tolerance at 1000 periods: 0.0127 (2:1), 0.0124 (3:2), 0.0115 (4:3). A constant relative half-width describes all three.

### X06, X09 · node-based error estimators — **negative, both variants**

- Resolution-ratio estimator with probe-calibrated safety ([x06](runs/x06-v2c-1025x64.tsv)): anti-conservative for a few tracers (actual/estimate up to 6), so the calibrated safety factor climbed to 9 and over-flagged everything else. 27 % direct at 400 periods and rising.
- Raw 2Δ residual ([x09](runs/x09-v2c-nu01-1000.tsv)): conservative by 2–5× at p99 and 30–100× at the median. 48 % direct at 1000 periods while the bulk sat 7× inside tolerance.

Neither tracks actual error well enough to decide regions. Decisions were moved to independent probes, four per radial cell (method v2d). The node estimator is still printed but unused.

### X10 · probe-driven regions with a narrow a-priori band — **partly negative**

[runs/x10-v2d-1000.tsv](runs/x10-v2d-1000.tsv). 17 % direct at 1000 periods and stable. But 10 bulk tracers were over tolerance at 100 periods (the error onset is faster than linear while the winding goes from resolved to unresolved), and 105 of 395 late-promoted tracers were over tolerance by 1000. Pinning the Jacobi constant fixes semi-major axis but not eccentricity, and a hand-over error of ~1e-4 in e still becomes a phase drift.

**Lesson.** Hand-over without replay is accurate only if it happens while the reconstruction error is far below tolerance. Regions must therefore be declared up front and wide enough, with promotion kept as a fallback whose tracers are reported as a separate, degraded class.

### X11 · model-derived band predictor (ν × guiding-centre excursion) — **negative**

[runs/x11-indicator.tsv](runs/x11-indicator.tsv). At the empirically required band edges the predictor takes values spanning two orders of magnitude across the three resonances (4e-9, 7e-8, 5e-7), because in the outer ring it is dominated by non-resonant harmonics. Rejected.

### X12 · method v2e (declared bands) — first clean run

[runs/x12-v2e-1000.tsv](runs/x12-v2e-1000.tsv). Bands are declared from the resonance list: relative half-width c₁·(μ/1e-5)^(2/3) around every first-order resonance and c₂·(μ/1e-5)^(2/3) around every second-order one, the exponent from the μ²/δ³ amplitude law. With c₁ = 0.0125, c₂ = 0.0025, probes at trigger 0.2: 28.4 % direct from the start, 0.4 % promoted by 1000 periods, **no audit tracer over tolerance at any checkpoint**, overall max error 1.1e-4.

### T1–T3 · tuning the band constants (seeds 101 and 202, μ = 1e-5 and 1e-4)

[t1](runs/t1-c1-009-seed101.tsv), [t2](runs/t2-c1-009-seed202.tsv), [t3](runs/t3-mu1e-4.tsv). Narrower declared bands (c₁ = 0.009, c₂ = 0.002) against X12's c₁ = 0.0125, c₂ = 0.0025, probes at trigger 0.2, 513 × 64, 4,096 audit tracers.

| Run | μ | Direct from start | Promoted by the end | Total | Bulk max error | Promoted over tolerance |
|---|---|---|---|---|---|---|
| X12 (c₁ 0.0125), seed 101, 1000 periods | 1e-5 | 28.4 % | 0.4 % | 28.8 % | 7.7e-5 | 0 of 17 |
| T1 (c₁ 0.009), seed 101, 1000 periods | 1e-5 | 21.9 % | 5.2 % | 27.1 % | 7.7e-5 | 3 of 214 |
| T2 (c₁ 0.009), seed 202, 1000 periods | 1e-5 | 21.0 % | 5.6 % | 26.5 % | 5.0e-5 | 0 of 229 |
| T3 (c₁ 0.009), seed 101, 400 periods | 1e-4 | 65.4 % | 10.0 % | 75.4 % | 9.1e-5 | 15 of 409 |

- Narrowing the declared bands does not reduce the total. The probes at trigger 0.2 flag the same cells later, and those tracers arrive in the degraded class. The wider constants are adopted.
- At μ = 1e-4 three quarters of the ring must be integrated directly. The μ^(2/3) band scaling is at least not too generous (a further 10 % was promoted).
- **The integrated fraction, not the grid, is the cost.** At μ = 1e-5 the saving is about 3.5×, far below the 10–100× the first probe suggested for the bulk alone.

**Frozen choice:** c₁ = 0.0125, c₂ = 0.0025, trigger 0.2, tolerance 2.5e-4, grid 513 × 64, four probes per radial cell, 128 steps.

### S1–S4, R · smoke tests of the remaining code paths (tuning seed 101, c₁ = 0.0125)

| Run | What | Result |
|---|---|---|
| [S1](runs/s1-edit-smoke.tsv) | Edit 1e-5 → 2e-5 at 60.5 periods | **Negative.** Before the edit 27 % direct and clean. 40 periods after it, 18 bulk tracers over tolerance (p99 3.1e-4) and probes flagging widely; direct cells 46 % → 73 % → 93 % by 150 periods. |
| S1 hand-back | Refit direct tracers from exact states, follow the model alone | **Negative, as expected.** p99 error 1.6e-2 after 5 periods, 8.4e-2 after 25. |
| [S2](runs/s2-warm-smoke.tsv) | Warm ring, eccentricity dispersion 3e-4 | **Negative.** RMS error over signal 1.4 % at ten periods, already past the 1 % gate. The node corrections do not help (reconstruction ≈ model alone). 72 % promoted by 100 periods. |
| [S3](runs/s3-wh2-smoke.tsv) | All trajectories on second-order WH at 40 steps per period | Bulk max 1.2e-4 at 100 periods, none over tolerance. About 4× the fourth-order result, still inside. |
| [S4](runs/s4-dens-smoke.tsv) | Density, 20,000 tracers, 100 periods | 4 tracers in a different 0.001 bin; lane depths 0.6610/0.6610, 0.4459/0.4459, 0.5897/0.5844 (direct/hybrid). |

**Why an edit breaks it.** In the first epoch every phase that enters the dynamics is a smooth function of the label, so the secular part of the correction is interpolable. An edit changes each tracer's guiding centre by an amount that depends on its synodic phase *at the moment of the edit*. At first order the model handles that per tracer. At second order it does not, and that phase winds across labels, so the post-edit mean-motion correction is a winding field. Its interpolation error is a mean-motion error and grows linearly from the edit: 1.5·n·δa·t with δa ~ 10⁻⁷–10⁻⁶ reaches tolerance in tens to hundreds of periods. A repair would interpolate such terms at matched current phase (each ring resampled by a trigonometric shift) instead of matched initial phase. Designed, not built.

**Grid sweep at 400 periods** ([runs/r-grid-*.tsv](runs/)):

| Grid | Nodes | Direct from start | Promoted | Bulk max error |
|---|---|---|---|---|
| 129 × 32 | 4,640 | 38.8 % | 0.9 % | 9.8e-5 |
| 257 × 32 | 8,736 | 32.2 % | 2.4 % | 8.3e-5 |
| 257 × 64 | 17,472 | 32.2 % | 0 | 4.9e-5 |
| 513 × 64 | 33,856 | 28.4 % | 0 | 5.6e-5 |
| 1,025 × 64 | 66,624 | 26.3 % | 0 | 5.5e-5 |

Bulk error is set by the saturated second-order response, not by the grid. A coarser grid costs only wider bands, because a cell is direct when any of its four stencil nodes is flagged.
