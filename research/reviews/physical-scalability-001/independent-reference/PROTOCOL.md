# Independent reference: confirmatory protocol

Status: **pre-registered, not executed.** Written after the exploratory pilot in [PILOT.md](PILOT.md) and before any confirmatory data were collected. Its SHA-256 is recorded in [FREEZE.md](FREEZE.md). Under the repository's rule (research README, "Add a study"), confirmatory data are collected only after this file is committed; it is left uncommitted for architectural review, so **none of the tests below has been run**. Any change after the freeze must be listed as a deviation in the results.

## Question

Do CPU f64 Wisdom–Holman (WH) and GPU f32 WH share a systematic numerical error that the original A6 comparison (GPU against CPU WH) cannot detect? Where the GPU disagrees with the truth at long horizons, is the disagreement mainly floating-point representation, integration truncation, physical sensitivity of the trajectories, or uncertainty in the reference?

## Reference method

Fixed before the confirmatory run (rationale in [README](README.md#method-selection)):

- **Primary:** Gauss–Radau 15th-order predictor–corrector (IAS15 scheme), adaptive, ε_b = 1e-9, with the tangent (variational) vector for MEGNO and sensitivity. Label `radau-eps1e-9+tangent`.
- **Refinement:** the same at ε_b = 1e-10. Label `radau-eps1e-10`.
- **Independent cross-check:** Gragg–Bulirsch–Stoer extrapolation, tolerance 1e-15. Label `gbs-tol1e-15`.
- **Frame and forces:** barycentric inertial frame, planet and moon on their analytic circular orbit, direct Newtonian forces. No component is shared with the WH implementation beyond the initial conditions and the definition of the observables.

## Sample, epochs and comparisons

- **Sample (304 tracers).** The protocol's A6 subset from the 10⁶-tracer fixture, seed 20261217 (96 nearest 3:2, 96 nearest 4:3, 64 controls), selected by `cosmos_reference::lanes::subset` with the lane runner's arguments, plus a supplement of the 48 tracers nearest 2:1 that are not already in the subset.
- **Epochs.** 500, 1,000.37, 2,000, 4,000.61, 8,000 and 8,000.29 base moon periods, output at exactly t = step₁₆ · Δt₁₆ with step₁₆ = round(periods · T₀ / Δt₁₆), the sampling time of the CPU and GPU WH runs.
- **Compared runs.** CPU f64 WH (the existing `WhTracers`, unchanged) at 16, 32, 64 and 128 steps per inner orbit on the same tracers and times. GPU f32 WH: the committed band means and the per-tracer p99 against CPU WH in `baselines/phase2b-lanes.json`. GPU per-tracer states were not saved, so GPU comparisons are at band-mean level only.
- **Observables.** Osculating a and e about the planet with μ = GM_planet = 1 (the protocol's definition), mean longitude λ, band mean e. A6 thresholds are used unchanged and only reported here.

## Commands

From this directory, on a clean checkout with this protocol committed:

```
cargo build --release --locked --offline
./target/release/independent-reference verify --threads 16 --out runs/confirm/verify
./target/release/independent-reference setup-check --until 8000.29 --threads 16 > runs/confirm/setup-check.txt
./target/release/independent-reference compare --per-band all --until 8000.29 --refs radau:1e-9,radau:1e-10,gbs:1e-15 --tangent --wh 16,32,64,128 --threads 16 --out runs/confirm/ring
```

`verify` uses its defaults: 20,000 orbits, methods radau ε_b 1e-7 to 1e-10 and GBS 1e-13 to 1e-15. The tests below use the radau 1e-9, radau 1e-10 and GBS 1e-15 rows; the others are reported as a tolerance sweep. The cost estimate from the pilot is about 0.5 thread-hours, or 2–5 minutes of wall time on 16 threads (see [PILOT.md](PILOT.md#cost)). Run it only when no timing-sensitive GPU measurement is in progress on the same machine.

## Tests, in order

### Part V · Analytic verification (before any ring run)

Kepler problem μ = 1, a = 0.7, e ∈ {0, 0.1, 0.5}, sampled at 20,000.37 orbits. Here 20,000 orbits is the ring's longest horizon in inner orbits.

| ID | Pass if |
|---|---|
| V1 | Radau ε_b = 1e-9: \|Δa\|/a ≤ 1e-11, \|Δλ\| ≤ 1e-6 rad and maximum relative energy error ≤ 1e-11, for each e. |
| V2 | Radau ε_b = 1e-10 meets the V1 bounds. |
| V3 | GBS 1e-15: \|Δa\|/a ≤ 1e-9, \|Δλ\| ≤ 1e-4 rad and maximum relative energy error ≤ 1e-9, for each e. |
| V4 | Fixed-step Gauss–Radau on x″ = −x: observed order between 3 and 4 steps per period ≥ 12. |

e = 0.9 over 1,000.37 orbits is reported only.

**Stop rule.** If V1, V2 or V4 fails, do not run Part R. Report and diagnose. If V3 fails, run Part R without the GBS comparisons and record that the reference uncertainty then rests on ε_b refinement alone.

### Part S · Setup identity

| ID | Pass if |
|---|---|
| S1 | The CPU WH16 rerun on the A6 subset gives 3:2, 4:3 and control band mean e within 1e-12 relative of the baseline `cpu_wh` at all six epochs. |

**Stop rule.** If S1 fails, the sample, Δt or epochs differ from the original run. Stop.

### Part R · Ring trajectories

"Regular" means MEGNO ⟨Y⟩ ≤ 2.5 in the primary run at that epoch. "Ambiguous" means 2.5 < ⟨Y⟩ ≤ 5. "Chaotic" means ⟨Y⟩ > 5.

| ID | Pass if |
|---|---|
| R1a | Radau 1e-9 against 1e-10, at every epoch, over regular tracers: p99 \|Δa\|/a ≤ 1e-11, p99 \|Δe\| ≤ 1e-10 and p99 \|Δλ\| ≤ 1e-6 rad. Every band mean e agrees within 1e-8 relative. |
| R1b | Radau 1e-9 against GBS 1e-15, same sets: p99 \|Δa\|/a ≤ 1e-9, p99 \|Δe\| ≤ 1e-8 and p99 \|Δλ\| ≤ 1e-3 rad. Every band mean e agrees within 1e-6 relative. |
| R2 | WH truncation is second order. For regular tracers at every epoch, the median over tracers of \|a_WH − a_ref\|/a falls by 3.0–5.0 between successive refinements (16→32, 32→64, 64→128). The same holds for the median \|Δλ\|. A ratio is evaluated only when the finer level's median exceeds 100 × the R1 bound for that quantity; otherwise it is recorded as "below reference resolution". |
| R5 | No material shared error. At every epoch, \|ē_WH16 − ē_ref\| ≤ 0.2 × max(0.05 ē_ref, 2e-5) for 3:2, 4:3 and control, and p99 \|Δa\|/a between WH16 and the reference over the A6 subset is ≤ 2e-5 (0.2 × the A6 per-tracer bound). |

**Reported, not gated:**

- **R3 · A6 formulas against the reference, thresholds unchanged.** This covers CPU WH16, 32, 64 and 128 against the reference (band means and per-tracer p99), and GPU band means against the reference. The baseline GPU-against-CPU-WH per-tracer p99 is reported alongside.
- **R4 · Attribution.** For each A6 band and epoch, write D = ē_GPU − ē_ref, F = ē_GPU − ē_CPU-WH (baseline), T = ē_CPU-WH − ē_ref and U = the reference uncertainty: the largest band-mean difference between the primary and the other two references. Classify each case with these rules:

  | Condition | Classification |
  |---|---|
  | U ≥ \|D\|/2 | reference uncertainty |
  | \|D\|/10 < U < \|D\|/2 | unresolved |
  | otherwise, \|F\| ≥ 2\|T\| | floating-point |
  | otherwise, \|T\| ≥ 2\|F\| | integration truncation |
  | otherwise | mixed |

- **R6 · Physical sensitivity.** A tracer is *pointwise-sensitive* at an epoch if amp_a ≥ 1e-5 / 2⁻²⁴ ≈ 167. Here amp_a is the linearised |δa|/a per unit initial tangent norm, along a fixed generic direction. At that level an f32-sized initial perturbation would by itself move a by 10% of the A6 per-tracer bound. Report per band and epoch:
  - the count of pointwise-sensitive tracers;
  - the MEGNO classes;
  - the FTLE.

  Rules:
  - If more than 1% of the A6 subset is pointwise-sensitive at an epoch, the per-tracer A6 comparison at that epoch is labelled **pointwise-unsuitable**, and p99 is also reported over suitable tracers only.
  - If more than 5% of a band is chaotic, pointwise results for that band are reported but not interpreted. Band means are still compared.
  - If the baseline GPU-against-CPU-WH per-tracer p99 exceeds 1e-4 at an epoch labelled pointwise-unsuitable, the per-tracer A6 failure there is attributed at least in part to physical sensitivity.

The 2:1 supplement enters R1, R2 and R6 only, since there is no baseline for it.

## Predictions, stated before the run

From the pilot (500 periods, 8 tracers) and EXP-032's provisional lab attribution, not tested here:

1. V1–V4, S1, R1a and R1b pass.
2. R2 passes at every epoch with ratios near 4.
3. R5 passes. CPU WH16's truncation error in band mean e and per-tracer a stays at least 20× below the A6 tolerances through 8,000 periods. If so, the original A6 comparison was not compromised by error shared through the WH formulation.
4. R4 classifies the GPU disagreement at 4,000.61 and 8,000 periods as floating-point in the 3:2 and 4:3 bands.
5. R6 finds some pointwise-sensitive resonant tracers by 8,000 periods. Whether this exceeds 1% is not predicted.

A failure of prediction 3 is the result this study exists to detect: a shared WH truncation error material to A6.

## Failure handling and limits

- Thresholds are not changed after the run. Any failed test is reported with the failing measurement.
- These events are reported, never silently fixed:
  - non-finite states;
  - Radau steps that reach the predictor–corrector cap (more than 0.1% of steps);
  - Radau step rejections (more than 1%);
  - GBS rejections (more than 1%).
- If the run cannot finish (machine time, crash), keep the partial outputs and report the last completed epoch. `compare` writes only at the end, so for a partial result, rerun with `--until` set to the last feasible epoch.
- The reference treats the planet–moon pair as an exact circular orbit. That is the protocol's physical model, not an approximation of it.
- The reference does not test the model itself: point masses, a massless planar ring, one moon.
- The tangent direction is a single fixed generic vector. amp_a therefore estimates sensitivity along the dominant growing direction at late times, not the worst direction at early times.
