# Release qualification results

Revision `e10a02c9cfdf45ff24dded29597a363c13cc44b1` · 120 trial files · idle board power 21.0 W, idle GPU memory 2540 MiB

## Scorecard

| Tracers | Accuracy (EXP-044) | Normal interactive | Seek | Stress | Limited release | Full release |
|---|---|---|---|---|---|---|
| 10000 | pass | pass | FAIL | pass | pass | FAIL |
| 100000 | pass | pass | pass | pass | pass | pass |
| 1000000 | pass | pass | FAIL | pass | pass | FAIL |

Largest full-release configuration: 100000. Largest limited (interactive) release: 1000000.

## Accuracy (EXP-044, ten moon periods, 1,024-tracer sample vs RK4)

| Tracers | Schedule | p99 Δr/r₀ | moon effect RMS | refinement | non-finite (all) | Kepler failures | encounter tracers | pass |
|---|---|---|---|---|---|---|---|---|
| 10000 | S1 one batch per output | 1.332e-4 | 7.101e-3 | 4.22e-10 | 0 | 0 | 0 | pass |
| 10000 | S2 batches 1,2,3,5,8 | 1.332e-4 | 7.101e-3 | 4.22e-10 | 0 | 0 | 0 | pass |
| 100000 | S1 one batch per output | 1.651e-4 | 7.379e-3 | 4.16e-10 | 0 | 0 | 0 | pass |
| 100000 | S2 batches 1,2,3,5,8 | 1.651e-4 | 7.379e-3 | 4.16e-10 | 0 | 0 | 0 | pass |
| 1000000 | S1 one batch per output | 1.520e-4 | 7.022e-3 | 4.26e-10 | 0 | 0 | 0 | pass |
| 1000000 | S2 batches 1,2,3,5,8 | 1.520e-4 | 7.022e-3 | 4.26e-10 | 0 | 0 | 0 | pass |

## Workloads (five 30 s trials each)

| Tracers | Workload | p50 (median) | p95 (worst) | p99 (worst) | max (worst) | periods/s (min) | GPU util | GPU mem MiB | power W | J/period | verdict |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 10000 | live | 2.80 | 3.13 | 3.25 | 6.2 | 1.000 | 21 | 2806 | 43.5 | 43.35 | pass |
| 10000 | playback | 2.80 | 3.15 | 3.26 | 5.5 | 1.000 | 21 | 2803 | 43.7 | 43.61 | pass |
| 10000 | compare1 | 2.80 | 3.16 | 3.32 | 5.8 | 0.999 | 21 | 2803 | 45.1 | 44.91 | pass |
| 10000 | compare2 | 2.80 | 3.15 | 3.26 | 3.9 | 0.999 | 21 | 2803 | 45.5 | 45.40 | pass |
| 10000 | edited | 2.80 | 3.13 | 3.30 | 6.5 | 1.000 | 21 | 2803 | 43.7 | 43.49 | pass |
| 10000 | seek | 2.80 | 3.16 | 3.50 | 61.8 | 45.506 | 22 | 2805 | 44.7 | 0.98 | FAIL: trial 1: K1 seek-frame p95 <= 33.3 ms; trial 2: K1 seek-frame p95 <= 33.3 ms; trial 3: K1 seek-frame p95 <= 33.3 ms; trial 4: K1 seek-frame p95 <= 33.3 ms; trial 5: K1 seek-frame p95 <= 33.3 ms |
| 10000 | stress100 | 2.78 | 3.22 | 3.50 | 8.6 | 99.998 | 22 | 2803 | 44.6 | 0.44 | pass |
| 10000 | stress300 | 2.79 | 3.20 | 3.36 | 4.8 | 300.000 | 23 | 2807 | 45.5 | 0.15 | pass |
| 100000 | live | 2.80 | 3.15 | 3.60 | 10.1 | 1.000 | 23 | 2871 | 47.6 | 47.38 | pass |
| 100000 | playback | 2.80 | 3.16 | 3.44 | 8.2 | 0.999 | 23 | 2875 | 48.4 | 48.36 | pass |
| 100000 | compare1 | 2.80 | 3.18 | 3.41 | 5.9 | 1.000 | 23 | 2879 | 49.4 | 49.18 | pass |
| 100000 | compare2 | 2.80 | 3.17 | 3.31 | 6.0 | 1.000 | 23 | 2879 | 49.7 | 49.56 | pass |
| 100000 | edited | 2.80 | 3.15 | 3.54 | 15.4 | 0.999 | 23 | 2872 | 47.5 | 47.31 | pass |
| 100000 | seek | 2.81 | 3.50 | 6.97 | 25.8 | 43.839 | 26 | 2879 | 54.6 | 1.24 | pass |
| 100000 | stress100 | 2.79 | 3.29 | 3.62 | 10.3 | 99.999 | 25 | 2875 | 52.1 | 0.52 | pass |
| 100000 | stress300 | 2.79 | 3.20 | 3.38 | 5.6 | 299.998 | 28 | 2871 | 55.2 | 0.18 | pass |
| 1000000 | live | 2.81 | 3.17 | 3.45 | 4.1 | 1.000 | 49 | 3026 | 89.5 | 89.11 | pass |
| 1000000 | playback | 2.81 | 3.15 | 3.30 | 6.0 | 0.999 | 50 | 3026 | 90.5 | 90.41 | pass |
| 1000000 | compare1 | 2.81 | 3.16 | 3.36 | 8.7 | 0.999 | 52 | 3110 | 90.9 | 90.69 | pass |
| 1000000 | compare2 | 2.80 | 4.14 | 5.03 | 8.9 | 0.999 | 54 | 3235 | 91.9 | 91.42 | pass |
| 1000000 | edited | 2.78 | 3.21 | 3.60 | 10.0 | 0.999 | 49 | 3030 | 88.1 | 87.69 | pass |
| 1000000 | seek | 2.80 | 13.67 | 14.92 | 179.8 | 21.003 | 69 | 2291 | 98.3 | 4.55 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; trial 4: K2 median seek rate >= 60 periods/s; trial 5: K2 median seek rate >= 60 periods/s |
| 1000000 | stress100 | 2.80 | 3.19 | 3.38 | 4.6 | 99.999 | 63 | 2076 | 112.2 | 1.12 | pass |
| 1000000 | stress300 | 2.35 | 6.12 | 6.48 | 15.7 | 300.000 | 96 | 2075 | 157.6 | 0.52 | pass |
