# EXP-041 evaluation (post-freeze evaluator applying frozen criteria)

| ID | Verdict |
|---|---|
| G1 | FAIL |
| G2 | FAIL |
| G3 | pass |
| G4 | pass |
| G5 | pass |
| G6 | pass (experimental) |
| G7 | pass |
| G8 | pass |
| G9 | reported |

**Recommendation rule:** G1 or G3 failed: G-B is recommended only for CPU references (not as a GPU mode). 12 spp is not recommended in any case (protocol).

Seeds evaluated: 20261217, 83001737, 70707071, 11235813, 90210417 (5 of 5). GPU runs with Newton failures or non-finite tracers: 0; non-finite outputs: 0.

### G1: **FAIL**

XDE16-GB dl_p99 against Radau at 8000.29 ≤ 0.5 × XDE16.

| seed | XDE16-GB | XDE16 | ratio |  |
|---|---|---|---|---|
| 20261217 | 0.0552 | 0.074 | 0.747 | violated |
| 83001737 | 0.0561 | 0.0655 | 0.857 | violated |
| 70707071 | 0.0567 | 0.0716 | 0.793 | violated |
| 11235813 | 0.0573 | 0.094 | 0.61 | violated |
| 90210417 | 0.0568 | 0.0824 | 0.689 | violated |


### G2: **FAIL**

XDE16-GB dl_p50 against Radau at 8000.29 ≤ 0.2 × XDE16.

| seed | XDE16-GB | XDE16 | ratio |  |
|---|---|---|---|---|
| 20261217 | 0.0226 | 0.028 | 0.81 | violated |
| 83001737 | 0.0262 | 0.0278 | 0.94 | violated |
| 70707071 | 0.0234 | 0.026 | 0.902 | violated |
| 11235813 | 0.0235 | 0.0277 | 0.845 | violated |
| 90210417 | 0.0246 | 0.0295 | 0.834 | violated |


Context (not scored): ratios against Radau at every epoch.

| seed | epoch | GB/XDE med Δλ | GB/XDE p99 Δλ | GB/XDE p99 Δa | WP-GB/WP p99 Δλ |
|---|---|---|---|---|---|
| 20261217 | 500.0 | 0.649 | 0.0357 | 0.821 | 0.835 |
| 20261217 | 1000.37 | 0.81 | 0.0712 | 0.697 | 0.942 |
| 20261217 | 2000.0 | 0.803 | 0.154 | 0.66 | 0.991 |
| 20261217 | 4000.61 | 0.752 | 0.352 | 0.585 | 1.02 |
| 20261217 | 8000.0 | 0.809 | 0.748 | 0.861 | 1 |
| 20261217 | 8000.29 | 0.81 | 0.747 | 0.854 | 1 |
| 83001737 | 500.0 | 0.658 | 0.0625 | 0.624 | 0.803 |
| 83001737 | 1000.37 | 0.798 | 0.0825 | 0.652 | 0.957 |
| 83001737 | 2000.0 | 0.843 | 0.26 | 0.499 | 1.01 |
| 83001737 | 4000.61 | 0.771 | 0.581 | 0.621 | 0.994 |
| 83001737 | 8000.0 | 0.939 | 0.856 | 0.788 | 1.02 |
| 83001737 | 8000.29 | 0.94 | 0.857 | 0.864 | 1.02 |
| 70707071 | 500.0 | 0.579 | 0.104 | 0.654 | 0.822 |
| 70707071 | 1000.37 | 0.738 | 0.102 | 0.981 | 0.913 |
| 70707071 | 2000.0 | 0.777 | 0.294 | 0.717 | 0.942 |
| 70707071 | 4000.61 | 0.792 | 0.692 | 0.64 | 0.939 |
| 70707071 | 8000.0 | 0.902 | 0.793 | 1.02 | 1.01 |
| 70707071 | 8000.29 | 0.902 | 0.793 | 0.999 | 1.01 |
| 11235813 | 500.0 | 0.612 | 0.026 | 0.518 | 0.545 |
| 11235813 | 1000.37 | 0.728 | 0.0357 | 0.883 | 0.725 |
| 11235813 | 2000.0 | 0.8 | 0.127 | 0.499 | 0.95 |
| 11235813 | 4000.61 | 0.726 | 0.355 | 0.491 | 0.956 |
| 11235813 | 8000.0 | 0.845 | 0.612 | 0.805 | 0.995 |
| 11235813 | 8000.29 | 0.845 | 0.61 | 0.799 | 0.995 |
| 90210417 | 500.0 | 0.55 | 0.0299 | 0.739 | 0.718 |
| 90210417 | 1000.37 | 0.686 | 0.0513 | 0.723 | 0.794 |
| 90210417 | 2000.0 | 0.776 | 0.127 | 0.462 | 0.955 |
| 90210417 | 4000.61 | 0.708 | 0.386 | 0.66 | 1.05 |
| 90210417 | 8000.0 | 0.836 | 0.689 | 0.894 | 1.01 |
| 90210417 | 8000.29 | 0.834 | 0.689 | 0.878 | 1.01 |

### G3: **pass**

XDE16-GB: A6 against CPU WH16 and against CPU FULL16, and the A8 GPU clauses, at every epoch.

| seed | A6 vs WH16 | max p99 Δa | A6 vs FULL16 | max p99 Δa | max Jac median | max Jac p99 | growth |  |
|---|---|---|---|---|---|---|---|---|
| 20261217 | pass | 3.72e-05 | pass | 3.32e-05 | 5.17e-08 | 2.98e-07 | 1.05 | ok |
| 83001737 | pass | 4.08e-05 | pass | 3.27e-05 | 5.15e-08 | 2.98e-07 | 1.05 | ok |
| 70707071 | pass | 3.98e-05 | pass | 4.15e-05 | 5.16e-08 | 2.97e-07 | 1.05 | ok |
| 11235813 | pass | 5.36e-05 | pass | 3.17e-05 | 5.16e-08 | 2.98e-07 | 1.05 | ok |
| 90210417 | pass | 3.56e-05 | pass | 2.95e-05 | 5.16e-08 | 2.98e-07 | 1.05 | ok |


All series (information): A6 and A8 by seed.

| seed | series | A6 vs WH16 | A6 vs FULL16 | max Jac median | growth |
|---|---|---|---|---|---|
| 20261217 | WP16 | FAIL | FAIL | 2.03e-07 | 4.22 |
| 20261217 | XDE16 | pass | pass | 5.84e-08 | 1.05 |
| 20261217 | XDE16-GB | pass | pass | 5.17e-08 | 1.05 |
| 20261217 | WP16-GB | FAIL | FAIL | 2.03e-07 | 4.69 |
| 20261217 | XDE12-GB | pass | pass | 5.02e-08 | 1.01 |
| 83001737 | WP16 | FAIL | FAIL | 2.03e-07 | 4.24 |
| 83001737 | XDE16 | pass | pass | 5.84e-08 | 1.05 |
| 83001737 | XDE16-GB | pass | pass | 5.15e-08 | 1.05 |
| 83001737 | WP16-GB | FAIL | FAIL | 2.03e-07 | 4.71 |
| 83001737 | XDE12-GB | pass | pass | 5.02e-08 | 1.01 |
| 70707071 | WP16 | FAIL | FAIL | 2.03e-07 | 4.23 |
| 70707071 | XDE16 | pass | pass | 5.84e-08 | 1.05 |
| 70707071 | XDE16-GB | pass | pass | 5.16e-08 | 1.05 |
| 70707071 | WP16-GB | FAIL | FAIL | 2.03e-07 | 4.68 |
| 70707071 | XDE12-GB | pass | pass | 5.02e-08 | 1.01 |
| 11235813 | WP16 | FAIL | FAIL | 2.03e-07 | 4.24 |
| 11235813 | XDE16 | pass | pass | 5.84e-08 | 1.05 |
| 11235813 | XDE16-GB | pass | pass | 5.16e-08 | 1.05 |
| 11235813 | WP16-GB | FAIL | FAIL | 2.03e-07 | 4.69 |
| 11235813 | XDE12-GB | pass | pass | 5.02e-08 | 1.01 |
| 90210417 | WP16 | FAIL | FAIL | 2.03e-07 | 4.22 |
| 90210417 | XDE16 | pass | pass | 5.85e-08 | 1.05 |
| 90210417 | XDE16-GB | pass | pass | 5.16e-08 | 1.05 |
| 90210417 | WP16-GB | FAIL | FAIL | 2.03e-07 | 4.69 |
| 90210417 | XDE12-GB | pass | pass | 5.02e-08 | 1.01 |

### G4: **pass**

A8 CPU clause (256-subset median < 1e-8 at every epoch) with CPU FULL16; CPU WH16 reported without prediction.

| seed | FULL16 max median |  | WH16 max median | WH16 clause |
|---|---|---|---|---|
| 20261217 | 2.37e-12 | ok | 8.2e-09 | passes |
| 83001737 | 1.55e-12 | ok | 6.86e-09 | passes |
| 70707071 | 2.67e-12 | ok | 8.19e-09 | passes |
| 11235813 | 2.27e-12 | ok | 8.78e-09 | passes |
| 90210417 | 2.49e-12 | ok | 1.04e-08 | fails |


### G5: **pass**

Per-step time ratio XDE16-GB / XDE16 = 1 (bound ±2%).

### G6: **pass** (experimental, not gating)

XDE12-GB p99 Δλ ≤ 1.0 × XDE16 at 8000.29, and device time per moon period ≤ 0.8 × XDE16 (measured ratio 0.75).

| seed | XDE12-GB | XDE16 | ratio |  |
|---|---|---|---|---|
| 20261217 | 0.0405 | 0.074 | 0.547 | ok |
| 83001737 | 0.0454 | 0.0655 | 0.693 | ok |
| 70707071 | 0.0467 | 0.0716 | 0.652 | ok |
| 11235813 | 0.0456 | 0.094 | 0.485 | ok |
| 90210417 | 0.0488 | 0.0824 | 0.592 | ok |

Scan (alias band r₀ < 0.62 and localised excesses):

- XDE16 at 500 periods: p99 |Δa|/a r₀ < 0.62 9.883e-7, r₀ ≥ 0.62 1.749e-6; median |Δλ| 2.203e-4; localised excesses: none
- XDE16 at 1000.37 periods: p99 |Δa|/a r₀ < 0.62 1.129e-6, r₀ ≥ 0.62 2.514e-6; median |Δλ| 4.444e-4; localised excesses: none
- XDE16 at 2000 periods: p99 |Δa|/a r₀ < 0.62 9.796e-7, r₀ ≥ 0.62 3.243e-6; median |Δλ| 9.030e-4; localised excesses: none
- XDE16 at 4000.61 periods: p99 |Δa|/a r₀ < 0.62 1.231e-6, r₀ ≥ 0.62 7.309e-6; median |Δλ| 1.826e-3; localised excesses: r₀ 0.630–0.635: 11.9×; r₀ 0.760–0.765: 6.4×
- XDE16 at 8000 periods: p99 |Δa|/a r₀ < 0.62 1.673e-6, r₀ ≥ 0.62 1.672e-5; median |Δλ| 3.718e-3; localised excesses: r₀ 0.630–0.635: 12.5×; r₀ 0.760–0.765: 7.7×; r₀ 0.845–0.850: 6.5×
- XDE16 at 8000.29 periods: p99 |Δa|/a r₀ < 0.62 1.572e-6, r₀ ≥ 0.62 1.541e-5; median |Δλ| 3.718e-3; localised excesses: r₀ 0.630–0.635: 11.2×; r₀ 0.760–0.765: 6.3×; r₀ 0.825–0.830: 6.4×
- XDE16-GB at 500 periods: p99 |Δa|/a r₀ < 0.62 8.972e-7, r₀ ≥ 0.62 1.431e-6; median |Δλ| 7.712e-6; localised excesses: none
- XDE16-GB at 1000.37 periods: p99 |Δa|/a r₀ < 0.62 1.137e-6, r₀ ≥ 0.62 1.702e-6; median |Δλ| 1.572e-5; localised excesses: none
- XDE16-GB at 2000 periods: p99 |Δa|/a r₀ < 0.62 8.909e-7, r₀ ≥ 0.62 1.318e-6; median |Δλ| 3.266e-5; localised excesses: none
- XDE16-GB at 4000.61 periods: p99 |Δa|/a r₀ < 0.62 1.192e-6, r₀ ≥ 0.62 2.333e-6; median |Δλ| 7.072e-5; localised excesses: r₀ 0.760–0.765: 10.3×; r₀ 0.825–0.830: 16.4×
- XDE16-GB at 8000 periods: p99 |Δa|/a r₀ < 0.62 8.805e-7, r₀ ≥ 0.62 4.943e-6; median |Δλ| 1.717e-4; localised excesses: r₀ 0.630–0.635: 42.7×; r₀ 0.760–0.765: 67.6×; r₀ 0.820–0.825: 9.6×; r₀ 0.825–0.830: 86.9×
- XDE16-GB at 8000.29 periods: p99 |Δa|/a r₀ < 0.62 9.814e-7, r₀ ≥ 0.62 6.451e-6; median |Δλ| 1.715e-4; localised excesses: r₀ 0.630–0.635: 40.1×; r₀ 0.760–0.765: 65.7×; r₀ 0.825–0.830: 59.9×
- XDE12-GB at 500 periods: p99 |Δa|/a r₀ < 0.62 1.225e-6, r₀ ≥ 0.62 2.622e-6; median |Δλ| 8.989e-6; localised excesses: none
- XDE12-GB at 1000.37 periods: p99 |Δa|/a r₀ < 0.62 1.583e-6, r₀ ≥ 0.62 2.526e-6; median |Δλ| 1.902e-5; localised excesses: none
- XDE12-GB at 2000 periods: p99 |Δa|/a r₀ < 0.62 1.162e-6, r₀ ≥ 0.62 2.133e-6; median |Δλ| 4.144e-5; localised excesses: none
- XDE12-GB at 4000.61 periods: p99 |Δa|/a r₀ < 0.62 1.607e-6, r₀ ≥ 0.62 2.913e-6; median |Δλ| 9.334e-5; localised excesses: r₀ 0.825–0.830: 10.6×
- XDE12-GB at 8000 periods: p99 |Δa|/a r₀ < 0.62 1.143e-6, r₀ ≥ 0.62 4.718e-6; median |Δλ| 2.322e-4; localised excesses: r₀ 0.630–0.635: 23.0×; r₀ 0.760–0.765: 26.9×; r₀ 0.825–0.830: 29.2×
- XDE12-GB at 8000.29 periods: p99 |Δa|/a r₀ < 0.62 1.267e-6, r₀ ≥ 0.62 4.948e-6; median |Δλ| 2.321e-4; localised excesses: r₀ 0.630–0.635: 22.9×; r₀ 0.760–0.765: 30.5×; r₀ 0.825–0.830: 22.0×

### G7: **pass**

| seed | rt 32-bit (≤1e-7) | rt 24-bit (≤5e-7) | Δn_rep/Δn_corr (≤0.1) | zero-step p99 (≤8e-7) |  |
|---|---|---|---|---|---|
| 20261217 | 4.83e-08 | 3.71e-07 | 0.0046 | 6.16e-07 | ok |
| 83001737 | 4.83e-08 | 3.71e-07 | 0.00465 | 5.87e-07 | ok |
| 70707071 | 4.82e-08 | 3.71e-07 | 0.00464 | 5.55e-07 | ok |
| 11235813 | 4.82e-08 | 3.71e-07 | 0.00464 | 5.79e-07 | ok |
| 90210417 | 4.83e-08 | 3.71e-07 | 0.00465 | 5.7e-07 | ok |


### G8: **pass**

G-B transform at 10⁶, 16 threads: 0.329 s (≤ 1.0). Added end-to-end latency: 0.486 − 0.129 = 0.357 s (≤ 1.5).

### G9 (reported)

See [timing/timing.md](timing/timing.md) for steady-state ns per tracer-step, device ms per moon period, initialisation components and break-even.
