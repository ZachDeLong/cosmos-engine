# EXP-041 results: GPU X-D+X-E with the production-grid input corrector (G-B)

[Protocol](../../../docs/validation/gpu-corrector-protocol.md) (frozen in `3bec05b`) · [Evaluation](evaluation.md) · [Deviations](DEVIATIONS.md), [continued](DEVIATIONS-2.md) · Producer `research/reviews/gpu-efficiency-001/gpu-corrector`

**Outcome: mixed.**

- **Pass:** G3, G4, G5, G7 and G8. G6 also passed; it is experimental and does not gate.
- **Fail:** G1 and G2.
- **Recommendation**, by the pre-registered rule: G1 failed, so **G-B is recommended only for CPU references, not as a GPU mode**. 12 spp is not recommended in any case.
- No production change was made. ADR-024 is unchanged.

## Execution

- **Verification.** V1–V3 passed exactly ([verify/verify.md](verify/verify.md)):
  - production `wh_polar` reproduces `baselines/phase2b-lanes.json` with 0 relative difference at all six epochs;
  - X-D+X-E reproduces EXP-032's rerun with 0 relative difference;
  - the G-B transform is bitwise equal to EXP-038's IN16-B.
- **Main suite.**
  - Seed 20261217 is in [main/](main/), run before a GPU device loss (deviation D1).
  - The other four seeds are in [main-resume/](main-resume/), run after the reboot with unchanged settings.
- **Scan and timing.** These ran after the main suite. EXP-040's GPU benchmarks were held until the end, by agreement.
- **Machine.** RTX 5060 Ti, Vulkan, driver 621.47; Ryzen 7 9700X, 16 threads.
- **Failures.** No Newton failures or non-finite tracers in any GPU run.

## Accuracy against Gauss–Radau on identical tracers (R, 304 per seed)

### G1 and G2 at 8000.29 periods

| Seed | p99 \|Δλ\| XDE16-GB | p99 \|Δλ\| XDE16 | Ratio (G1 ≤ 0.5) | Median ratio (G2 ≤ 0.2) |
|---|---:|---:|---:|---:|
| 20261217 | 0.055 | 0.074 | 0.75 | 0.81 |
| 83001737 | 0.056 | 0.066 | 0.86 | 0.94 |
| 70707071 | 0.057 | 0.072 | 0.79 | 0.90 |
| 11235813 | 0.057 | 0.094 | 0.61 | 0.85 |
| 90210417 | 0.057 | 0.082 | 0.69 | 0.83 |

### Ratio of XDE16-GB to XDE16 p99 |Δλ| by epoch (range over the five seeds)

| Epoch | 500 | 1000.37 | 2000 | 4000.61 | 8000 | 8000.29 |
|---|---:|---:|---:|---:|---:|---:|
| p99 \|Δλ\| ratio | 0.026–0.10 | 0.036–0.10 | 0.13–0.29 | 0.35–0.69 | 0.61–0.86 | 0.61–0.86 |
| median \|Δλ\| ratio | 0.55–0.66 | 0.69–0.81 | 0.78–0.84 | 0.71–0.79 | 0.81–0.94 | 0.81–0.94 |

- **The correction works on the GPU.** At 500 periods G-B cuts the GPU's p99 phase error 10–38×.
- **The X-D+X-E f32 error grows and dominates by 4000–8000 periods.** By then, every corrected run converges on a common f32 floor: p99 |Δλ| of 0.055–0.057 rad on all seeds.
- **The median is f32-dominated throughout.**
- **The production kernel gains almost nothing.** WP16-GB against WP16 has a p99 ratio of 0.55–0.84 at 500 periods and 0.94–1.05 from 2000 on. Its f32 error is about 10× larger than X-D+X-E's.

The ceiling was anticipated in the proposal (`7d3c29b`): "about 2–4× in p99 phase". G1's 0.5 bound assumed the low end of that range would hold at 8000 periods. It did not.

## Other predictions

| ID | Verdict | Measurement |
|---|---|---|
| G3 | pass | XDE16-GB on all 5 seeds: A6 passes against CPU WH16 (max p99 \|Δa\|/a 3.7–4.1e-5) and against CPU FULL16 (3.3–4.2e-5). The A8 GPU clauses pass: max median 5.2e-8, p99 3.0e-7, growth ×1.05. XDE16 and XDE12-GB pass too. WP16 and WP16-GB fail, as the original run did, with growth ×4.2–4.7 |
| G4 | pass | CPU FULL16 subset Jacobi median max 1.6–2.7e-12 on all seeds. *Reported:* CPU WH16 passes the original clause on 4 seeds (6.9–8.8e-9) and fails on 90210417 (1.04e-8), as EXP-032 found |
| G5 | pass | Per-step time XDE16-GB / XDE16 = 1.0003. G-B changes only the initial data |
| G6 (experimental) | pass | XDE12-GB p99 \|Δλ\| at 8000.29 is 0.49–0.69 × XDE16, at 0.75 of the device time per moon period (1.744 against 2.324 ms) |
| G7 | pass | On all 10⁶ tracers per seed: round trip p99 4.8e-8 (32-bit clock) and 3.7e-7 (24-bit angle); Δn_rep / Δn_corr = 0.0046. GPU zero-step output against the intended G-B state: p99 5.6–6.2e-7 r₀ |
| G8 | pass | G-B transform at 10⁶: 0.33 s on 16 threads, 3.2 s on 1 thread. Added end-to-end latency 0.36 s (new_x alone 0.13 s) |

**Scan (G6 alias band).** XDE12-GB shows no localised excess in r₀ < 0.62 at any epoch. At 4000–8000 periods, both XDE16-GB and XDE12-GB show excesses at 0.630–0.635, 0.760–0.765 and 0.825–0.830 against CPU FULL64. Those are the 2:1, 3:2 and 4:3 resonances, where f32 error is amplified. They are not step aliasing, since they appear equally at 16 spp, which has no alias radii. EXP-038's CPU-side 12-spp excesses near 0.58–0.60 did not reappear on the GPU above the f32 floor.

## Cost (G8, G9), at 10⁶ tracers

| | WP16 | XDE16 | XDE16-GB | WP16-GB | XDE12-GB |
|---|---:|---:|---:|---:|---:|
| Steady state, ns per tracer-step | 0.0442 | 0.0592 | 0.0593 | 0.0442 | 0.0593 |
| Device ms per moon period | 1.73 | 2.32 | 2.33 | 1.74 | 1.74 |

- **Initialisation:** `RingSim::new_x` takes 0.13 s. G-B adds 0.36 s at 16 spp and 0.47 s at 12 spp, using 16 threads.
- **Break-even:**
  - 16 spp has none, since it saves no per-period work.
  - 12 spp (experimental) repays its initialisation after **815 moon periods** against XDE16: 0.47 s overhead against a 0.58 ms saving per period.
- On the GPU the one-time CPU transform is equivalent to about 150 moon periods of stepping at 16 spp.

## Interpretation

Post-hoc, labelled.

- **The correction works on the GPU.** EXP-038's truncation removal is real there. It survives `x_init`, costs nothing per step and is visible at early epochs.
- **The limit is f32.** The f32 error of X-D+X-E grows roughly with step count and caps the benefit at the 8000-period horizon. XDE12-GB, with 25% fewer steps, has a lower p99 than XDE16-GB at 8000.29 (0.040–0.049 against 0.055–0.057). That is consistent with f32 error accumulating per step, but it was not tested as a hypothesis.
- **No production recommendation.** By the pre-registered rule, G-B is not recommended as a GPU mode. It remains the recommended way to build CPU f64 references:
  - FULL16 gives an A8 CPU-clause median of about 2e-12 on every seed.
  - That is against the incumbent WH16 reference's 6.9e-9–1.04e-8, which fails on 90210417.
- **Worth a separate review** (not under this ID):
  - G-B at short horizons, where it gives 10–38× in p99 phase at 500 periods for an initialisation cost of 0.36 s;
  - a GPU 12-spp mode;
  - reducing the f32 per-step error further, which is what would let G-B pay off at long horizons.

## Deviations

See [DEVIATIONS.md](DEVIATIONS.md) and [DEVIATIONS-2.md](DEVIATIONS-2.md).

- **D1.** GPU lost during seed 83001737. Seed 20261217's complete outputs were kept, and the other seeds were rerun after the reboot with unchanged settings.
- **D2.** The evaluator was written after the freeze and applies the thresholds unchanged. One regex fix was needed: a trailing period on the G5 number.
- **D3.** Timing ran with nvidia-smi showing the GPU idle at start (0%). The 100% reading "at end" is the timing suite's own load. Per-run wall times in `runs.csv` are not timing evidence; the timing suite is.
