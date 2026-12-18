# Independent reference: confirmatory results

[Protocol](PROTOCOL.md) · [Freeze record](FREEZE.md) · [Pilot](PILOT.md) · [Evaluation table](runs/confirm/evaluation.md)

Run on 18 December 2026, 11:45–11:50 UTC, at repository HEAD `fdc31dafd81f21d03c20769906741087225a5dda`.

**Pre-registration**
- The protocol and code were committed in `7d8502b`, with `.gitattributes` added in `bb32d24`.
- All eleven frozen SHA-256 hashes verified immediately before the run.

**Machine and conditions**
- Windows desktop, 16 threads, release build, `--locked --offline`. Unit tests passed (6/6).
- The GPU was idle: an RTX 5060 Ti at 6–8% utilisation and about 25 W, with no cosmos process running.
- Raw outputs are in [runs/confirm/](runs/confirm/):

| File | Content |
|---|---|
| `environment.txt` | Run environment |
| `verify/` | Part V |
| `setup-check.txt` | Part S |
| `ring/compare.json`, `ring/compare.md` | Part R |
| `evaluation.json`, `evaluation.md` | Test verdicts |
| `evaluate.py` | Evaluator |

**Cost**
- Part V: 6.5 s wall. Part S: 0.8 s. Part R: 2 min 50 s.
- Radau ε_b = 1e-9 with the tangent vector: 803 thread-seconds over 304 tracers × 8,000.29 periods, 40.0 steps per inner orbit.
- The pilot's extrapolation (0.18 thread-hours for this run) was close; it measured 0.22.

## Verdicts

| Test | Result | Measurement (worst case) | Threshold |
|---|---|---|---|
| V1 Radau 1e-9, two-body, 20,000.37 orbits | **pass** | \|Δa\|/a 4.0e-14, \|Δλ\| 4.3e-9 rad, energy 5.4e-14 | 1e-11, 1e-6, 1e-11 |
| V2 Radau 1e-10 | **pass** | \|Δa\|/a 4.4e-14, \|Δλ\| 5.0e-9 rad, energy 4.6e-14 | same |
| V3 GBS 1e-15 | **pass** | \|Δa\|/a 4.0e-11, \|Δλ\| 4.0e-6 rad, energy 4.3e-11 | 1e-9, 1e-4, 1e-9 |
| V4 fixed-step order | **pass** | 14.75 | ≥ 12 |
| S1 setup identity, 18 band/epoch values | **pass** | 9.0e-14 relative | ≤ 1e-12 |
| R1a Radau 1e-9 vs 1e-10 | **pass** | p99 \|Δa\|/a 2.6e-12, \|Δe\| 3.3e-11, \|Δλ\| 6.5e-9 rad; band-mean e 1.5e-10 rel. | 1e-11, 1e-10, 1e-6, 1e-8 |
| R1b Radau vs GBS | **pass** | p99 \|Δa\|/a 1.9e-10, \|Δe\| 2.4e-9, \|Δλ\| 9.8e-7 rad; band-mean e 5.6e-8 rel. | 1e-9, 1e-8, 1e-3, 1e-6 |
| R2 WH truncation is second order | **pass** | 21 evaluated ratios, 3.91–4.04 | 3.0–5.0 |
| R5 no material shared error | **FAIL** | Band means pass everywhere: at most 0.149 of the allowance (3:2 band, 4,000.61). The per-tracer p99 \|Δa\|/a between WH16 and the reference is **2.24e-5 at 8,000** and **2.54e-5 at 8,000.29**. | ≤ 2e-5 |

Reported, not gated: e = 0.9 two-body runs (Radau |Δλ| 7.7e-11 rad at 1,000.37 orbits; GBS 1.2e-9 rad). Failure-handling checks:
- no non-finite states;
- no Radau rejections or predictor–corrector caps;
- GBS rejected 352 of 9.7e7 steps (3.6e-6).

## What the failure means

R5 fails on its per-tracer clause only. At 8,000 periods the CPU f64 WH integration at 16 steps per inner orbit differs from the truth by a p99 per-tracer |Δa|/a of 2.2–2.5e-5. The pre-registered limit was one fifth of the A6 per-tracer bound.

So the CPU reference used in the original A6 test spends about 25% of A6's per-tracer allowance on its own truncation error. This error is common to every WH implementation at this step, so a GPU–CPU comparison cannot see it. Prediction 3 ("at least 20× below the A6 tolerances") is therefore wrong for per-tracer semi-major axes at the last two epochs. For band mean eccentricity it holds, with margins of at least 6.7× at every epoch.

The failure does not overturn the original A6 verdict. CPU WH16 still passes the A6 formulas against the truth at every epoch (R3). The GPU's per-tracer disagreement with CPU WH (p99 3.7e-4 at 8,000) is about 17× larger than CPU WH's own error. Tail quantiles do not add exactly, but both are measured on the same tracers, so CPU WH's error is too small to move the GPU across the 1e-4 bound at any epoch: 3.7e-4 against 2.2e-5 at 8,000, and 8.2e-5 against 9.0e-6 at 4,000.61.

The study's own pass/fail criterion still failed. What it found: at this horizon the CPU WH reference is not an order of magnitude better than the per-tracer gate assumes. R2 shows that halving the step cuts this error by 4.0. At 32 steps the p99 is 6.4e-6, which would pass R5.

## Attribution (R4, reported)

D = ē_GPU − ē_ref, F = ē_GPU − ē_CPU-WH and T = ē_CPU-WH − ē_ref. The reference uncertainty U is 3e-14 to 4e-10 everywhere, at least four orders of magnitude below |D|.

| Epoch | 3:2 | 4:3 | Control |
|---|---|---|---|
| 500 | floating-point (F 4.4e-6, T 5.3e-7) | mixed (F 2.1e-6, T 1.1e-6) | floating-point |
| 1,000.37 | floating-point (F −1.1e-4, T −1.4e-6) | **integration truncation** (F −1.1e-6, T 2.4e-6) | floating-point |
| 2,000 | floating-point | floating-point | floating-point |
| 4,000.61 | floating-point (F −1.3e-3, T −2.0e-5) | floating-point | floating-point |
| 8,000 | floating-point (F −1.0e-3, T −4.5e-6) | floating-point (F 1.2e-4, T −3.8e-6) | floating-point |
| 8,000.29 | floating-point | floating-point | floating-point |

The GPU band means fail the A6 band-mean formula **against the independent reference** in the 3:2 band at 4,000.61 (−10.1%), 8,000 (−5.8%) and 8,000.29 (−5.8%). They pass in every other band and epoch. This matches the original A6 failure against CPU WH. That failure was real, and it was not caused by an error in the CPU reference. It is floating-point representation error, consistent with EXP-032's attribution to the f32 Kepler drift.

## Physical sensitivity (R6, reported)

- **MEGNO.** All 304 tracers are regular at every epoch: ⟨Y⟩ 1.3–2.3, with no ambiguous or chaotic tracer.
- **amp_a.** The largest linearised a-sensitivity is 60.5 at 8,000 periods. No tracer reaches the pointwise-sensitive level of 167, so every per-tracer comparison is pointwise-suitable at every epoch.
- **FTLE.** The finite-time Lyapunov exponent at 8,000.29 has median 2.2e-4 and maximum 2.6e-4 per unit time. That is consistent with linear (shear) growth over t ≈ 5×10⁴, not exponential divergence.

Prediction 5 ("some pointwise-sensitive resonant tracers by 8,000 periods") **failed**. Physical sensitivity does not explain the per-tracer disagreement in this sample.

## Answer to the study question

| Source | Contribution |
|---|---|
| Floating-point representation (GPU f32) | **Primary** for band-mean disagreement at every epoch from 2,000 on, and for the 3:2 A6 failures. About 17× the truncation contribution to per-tracer \|Δa\| p99 at 8,000. |
| Integration truncation (WH at 16 steps) | Clean second order (R2). Small in band means (≤ 15% of the A6 allowance). Comparable to f32 error at 500–1,000 periods in the 4:3 band. **About 25% of the A6 per-tracer allowance at 8,000** (R5 failure). Shared by CPU and GPU, so the A6 comparison cannot see it. |
| Physical sensitivity | Not detected. All trajectories regular, none pointwise-sensitive. |
| Reference uncertainty | Negligible: 1e-10 or less in band means, and p99 2.6e-12 (refinement) or 1.9e-10 (independent method) in \|Δa\|/a. |

## Predictions

| # | Prediction | Outcome |
|---|---|---|
| 1 | V1–V4, S1, R1a, R1b pass | Held |
| 2 | R2 passes with ratios near 4 | Held (3.91–4.04) |
| 3 | R5 passes | **Failed** (per-tracer clause at 8,000 and 8,000.29) |
| 4 | Floating-point attribution at 4,000.61 and 8,000 in 3:2 and 4:3 | Held |
| 5 | Some pointwise-sensitive tracers by 8,000 | **Failed** (none) |

## Deviations and clarifications

1. **The evaluator was written after the freeze.** `runs/confirm/evaluate.py` only reads the frozen binary's outputs and applies PROTOCOL.md's thresholds verbatim. The frozen code was not modified. Run it with `python -I evaluate.py` from `runs/confirm/`.
2. **The R2 resolution floor was ambiguous.** "100 × the R1 bound" can be read with the R1a or the R1b bounds. The R1a reading was declared primary before the ratios were looked at, and gives 21 evaluated ratios. The R1b reading is also reported (`R2-alt`): its floors (1e-7 in a, 0.1 rad in λ) exceed every WH median, so it evaluates nothing and is uninformative. Under the R1a reading, the λ ratios are mostly "below reference resolution", because the floor of 1e-4 rad sits above most λ medians.
3. **"Regular tracers" in R1 and R2.** These were computed over all tracers. They are the same set, because every tracer was regular at every epoch.
4. **"Every band mean" in R1** was taken to include the 2:1 supplement.
5. **Dependency change after the freeze.** `cosmos-reference` gained an `encounter` module (EXP-033, `d494a8b`, `fdc31da`) that this crate does not use. `wh.rs`, `lanes.rs`, `kepler.rs`, `comparison.rs`, `cosmos-core` and `baselines/phase2b-lanes.json` are unchanged since the freeze.
6. **Checkout.** All tracked files were clean. Untracked directories belonging to other sessions (`research/archive/EXP-033/`, `research/reviews/gpu-efficiency-001/`, `research/reviews/independent-001/`) were present and untouched. None of them is an input to this run.
7. **Correction to FREEZE.md.** It says the hashes are of "LF line endings as written". Five of the frozen files were in fact CRLF, written by an edit script on Windows. Codex's `.gitattributes` (`bb32d24`) preserves the original bytes on checkout, and the hashes verified before the run. FREEZE.md itself is left unchanged as a frozen record.

## Limits

- **GPU comparisons are band means only.** GPU per-tracer states were not saved in the baseline. The per-tracer contrast above uses the baseline's GPU-against-CPU-WH p99.
- **One seed and one fixture.** The R5 margin depends on the step: 16 steps per inner orbit at r = 0.55. Other moon masses or radii would change it.
- **Gauss–Radau's error grows faster than Brouwer's law** (see README). V1 and R1 show this is immaterial at this horizon, by about four orders of magnitude.
- **amp_a uses one generic tangent direction.**

## Implications for review (no records changed)

- The original A6 and A8 failures stand, and are attributed to f32 representation with an independent reference. ADR-013's limits on late quantitative claims are supported.
- A CPU f64 WH16 reference is adequate for band means at 8,000 periods, but carries about 25% of the per-tracer A6 allowance. A future per-tracer gate should use WH at 32 steps or more as its CPU reference, or this independent reference. Otherwise the gate's tolerance should be read as including about 2.5e-5 of shared truncation.
- Suggested record, left to review: an EXP entry for this study, citing PROTOCOL.md (`7d8502b`), this report and `runs/confirm/`. Its status would be mixed: R5 failed, all other gates passed.
