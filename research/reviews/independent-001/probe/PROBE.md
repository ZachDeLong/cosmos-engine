# Probe P1 · Does separating forced and free motion remove the winding?

**Exploratory. CPU only, f64, standalone crate, no engine code used.** Declared before the first run on 2026-12-18. Results are appended below the line and nothing above it is edited afterwards.

## Why

EXP-018/019 interpolated the displacement from a circular reference orbit over initial labels and failed the 0.1 % position target at 25 periods on a 129 × 64 grid (8,256 trajectories). Stage 2 of this review attributes that to a coordinate artifact: the displacement contains a forced part whose phase depends on the *current* synodic angle and a free epicycle whose phase depends on the *initial* one, so over initial labels the field winds radially at a rate proportional to t. If that diagnosis is right, a closed-form first-order model that carries each part in its own phase should reconstruct the same holdouts with **no integrated trajectories at all**, and interpolating only the small remainder should hold the old grid far longer.

## Setup

- Planet-centred equations with indirect term, G = 1, planet mass 1, moon μ = 1e-5 on a circular relative orbit at separation 1 (n′ = √(1+μ)). Tracers start on circular planet-centred orbits, radii 0.55–0.85.
- Truth: RK4, 2400 steps per moon period. Convergence check: 256 holdouts repeated at 4800 steps.
- Holdouts: 4,096 labels uniform in area, SplitMix64 seed 31415926.
- Grid: 129 radii × 64 angles plus one margin ring each side, the EXP-018 size.
- Epochs: 10, 25, 50, 100 moon periods.
- Metrics, as in EXP-018/019: p99 and worst position error over initial radius; RMS position error over RMS moon-induced displacement. Reported overall, for the bulk, and for lane bands (|a₀ − a_res| ≤ 0.005 around 2:1, 3:2, 4:3).

## Methods compared

- **R1, control.** The incumbent's method: 4 × 4 Lagrange cubic interpolation of the rotating-basis displacement from the circular reference. Must roughly reproduce EXP-018/019 or the probe is not comparable.
- **T1, model only.** Linear forced response about a renormalised guiding radius ā. Forcing harmonics come from a direct Fourier transform of the exact perturbing acceleration around the circle of radius ā (120 harmonics), so no Laplace-coefficient series is truncated. Guiding-centre frequency Ω and epicyclic frequency κ include the axisymmetric part of the moon's field. Free epicycle fixed by the circular initial condition. Zero integrated trajectories.
- **T1+.** T1 with the forced terms re-evaluated at the model's own perturbed longitude (one fixed-point pass).
- **T2, model plus interpolated remainder.** The same grid as R1, but interpolating truth minus T1 in (δr, δθ).

## Predictions

| | 10 | 25 | 50 | 100 |
|---|---|---|---|---|
| R1 p99 (EXP-018/019 reported 0.012 %, 0.29 %, 1.5 %, 8.0 %) | within 2× | within 2× | within 2× | within 2× |
| T1 bulk p99 | < 0.1 % | < 0.1 % | < 0.1 % | < 0.1 % |
| T1 bulk RMS / signal | < 2 % | < 2 % | < 2 % | < 2 % |
| T1 lane bands | pass | pass | uncertain | fail |
| T2 overall p99 | < 0.1 % | < 0.1 % | < 0.1 % | < 0.1 % |
| T2 overall RMS / signal | < 2 % | < 2 % | < 2 % | < 2 % |

**Kill criterion.** If T1's bulk RMS/signal at 25 periods is above 6 % (no better than R1), the forced/free separation is not the cure and the Stage 3 recommendation built on it is withdrawn.

**Known weaknesses of the probe.** One seed, one moon mass, 100 periods only, positions only, whole-period epochs, and the author of the method also wrote the test. Lane cores need the nonlinear resonance model, which this probe does not contain.

---

## Run 1 · declared configuration

`review001-probe.exe 1e-5 4` at idle priority, four threads, Ryzen 7 9700X, rustc 1.100.1. Raw output: [run-mu1e-5.txt](run-mu1e-5.txt). Truth convergence on 256 holdouts: 5.6e-7 normalised. Root-find converged for all holdouts. 415 of 4,096 holdouts lie in lane bands.

p99 position error over initial radius (%), then RMS error over moon signal (%):

| Method | Region | 10 | 25 | 50 | 100 |
|---|---|---|---|---|---|
| R1 control | all | 0.0107 · 0.74 | 0.302 · 6.29 | 1.46 · 12.9 | 8.19 · 42.0 |
| | bulk | 0.0093 · 0.72 | 0.135 · 3.49 | 0.246 · 3.08 | 0.293 · 1.96 |
| | lanes | 0.0131 · 0.82 | 0.436 · 13.6 | 3.15 · 28.5 | 31.6 · 58.0 |
| T1 model only | all | 0.0533 · 2.87 | 0.675 · 11.1 | 4.50 · 31.1 | 19.0 · 70.8 |
| | bulk | 0.0346 · 1.86 | 0.0957 · 2.04 | 0.180 · 2.04 | 0.366 · 2.04 |
| | lanes | 0.0628 · 5.64 | 0.815 · 27.3 | 6.24 · 70.1 | 47.2 · 97.8 |
| T2 model + residual | all | 0.00031 · 0.015 | 0.0155 · 0.30 | 0.799 · 6.30 | 8.53 · 41.8 |
| | bulk | 0.00027 · 0.013 | 0.0036 · 0.088 | 0.0387 · 0.46 | 0.0316 · 0.52 |
| | lanes | 0.00048 · 0.025 | 0.0405 · 0.73 | 1.43 · 14.2 | 31.2 · 57.7 |

T1+ (feedback) was no better than T1 in the bulk and unstable in lane bands (worst error 2.4 % at ten periods). Dropped.

### Scoring against the predictions

| Prediction | Outcome |
|---|---|
| R1 reproduces EXP-018/019 within 2× | **Pass.** 0.0107 / 0.302 / 1.46 / 8.19 % against the reported 0.0121 / 0.294 / 1.51 / 7.98 %. The probe is comparable. |
| T1 bulk p99 < 0.1 % at all epochs | **Fail** at 50 and 100 (0.18 %, 0.37 %). Marginal pass at 25. |
| T1 bulk RMS/signal < 2 % | **Fail, narrowly and uniformly**: 1.86, 2.04, 2.04, 2.04 %. The error is a constant ~2 % of the signal, not a growing one. |
| T1 lane bands pass at 10 and 25 | **Fail.** 5.6 % at ten periods already. |
| T2 overall p99 < 0.1 % and RMS/signal < 2 % at all epochs | **Pass at 10 and 25, fail at 50 and 100.** The failure is entirely in lane bands. |
| Kill criterion (T1 bulk RMS/signal > 6 % at 25) | **Not triggered** (2.04 %). |

### What it shows

1. The incumbent's reconstruction failure is two different problems. In the bulk (90 % of labels) the raw displacement field degrades slowly (p99 0.009 % → 0.29 %). In lane bands (10 % of labels) it collapses (0.013 % → 32 %). The headline EXP-019 failure at 25 periods is a lane-band failure.
2. Separating forced and free motion fixes the bulk on the same 8,256-node grid: 35× lower p99 at ten periods, 38× at 25, 9× at 100, and no growth between 50 and 100 periods. The bulk passes both EXP-018 targets at every epoch where the raw field fails p99 from 25 periods on.
3. It does nothing for lane bands by 100 periods. Linear theory about a guiding centre is simply wrong there, and the remainder is as rough as the raw field.
4. First-order theory alone (zero trajectories) has a flat ~2 % error floor in the bulk. That misses the 1 % smooth-ring gate. Architecture B cannot be a primary representation at first order. This is the failure response pre-declared in Stage 1 (F-B): keep B only as C's preconditioner.
5. The zone where first-order theory is inadequate is much wider than the μ^(2/3) estimate in Stage 1. A circular start puts each tracer's guiding centre off by about four forced amplitudes, which is first order in forced eccentricity, so the nonlinear zone scales like √μ. Stage 1's "≈ 1 % of tracers are strongly resonant" should read 10 % or more.

## Run 2 · post-hoc extension

**Not declared in advance.** Chosen after seeing Run 1, to check whether the bulk remainder keeps growing and how much of the Run 1 bulk error came from the flanks of the lane bands. `review001-probe.exe 1e-5 4 100,200,400 0.015`: epochs 100, 200 and 400 periods, lane bands widened to ±0.015 (1,271 of 4,096 holdouts, 31 %). Raw output: [run-mu1e-5-ext.txt](run-mu1e-5-ext.txt). Truth convergence at these epochs: 8.3e-6 normalised, about 20× below the smallest error reported in the table.

Bulk only (69 % of labels). p99 position error over initial radius (%), then RMS error over moon signal (%):

| Method | 100 | 200 | 400 |
|---|---|---|---|
| R1 control | 0.172 · 1.44 | 0.239 · 0.92 | 0.342 · 0.84 |
| T1 model only | 0.132 · 0.86 | 0.270 · 0.86 | 0.537 · 0.88 |
| T2 model + residual | 0.0039 · 0.031 | 0.0081 · 0.032 | 0.0167 · 0.048 |

Inside the ±0.015 bands every reconstruction is useless from 200 periods on (errors above 100 % of radius, i.e. the phase has wrapped).

What it adds:

1. With wider bands the bulk remainder is 44× below the incumbent field at 100 periods and 20× below at 400, on the same 8,256-node grid.
2. The remainder's p99 **does grow, linearly in time**: it doubles with each doubling of the horizon. Its RMS over signal stays below 0.05 %. Linear growth in position at fixed RMS-over-signal is an along-track drift, i.e. a small error in reconstructed mean motion. 1.7e-4 of radius at 400 periods corresponds to a relative semi-major-axis error near 3e-8, about 3000× inside A6's per-tracer bound. Extrapolated, the old 0.1 % position target would be reached near 2400 periods and about 0.33 % at 8000. Whether that matters depends on which long-horizon observable is declared; it would not move a density or eccentricity profile.
3. With the wider bands, first-order theory alone sits at 0.86–0.88 % of signal, just under the 1 % gate, but its p99 position error grows to 0.54 % by 400 periods. It remains unsuitable as a primary representation.
4. The cost of the wider bands is that 31 % of labels, not 10 %, need their own trajectories.
