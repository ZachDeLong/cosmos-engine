# Release qualification results

Revision `668b2488aca41cf83623591382fdc30ac7e9c57d` · 27 trial files · idle board power 19.9 W, idle GPU memory 2028 MiB

## Scorecard

| Tracers | Accuracy (EXP-044) | Normal interactive | Seek | Stress | Limited release | Full release |
|---|---|---|---|---|---|---|
| 10000 | not run | FAIL | FAIL | FAIL | FAIL | FAIL |
| 100000 | not run | FAIL | FAIL | FAIL | FAIL | FAIL |
| 1000000 | not run | FAIL | FAIL | FAIL | FAIL | FAIL |

Largest full-release configuration: none. Largest limited (interactive) release: none.

## Workloads (five 30 s trials each)

| Tracers | Workload | p50 (median) | p95 (worst) | p99 (worst) | max (worst) | periods/s (min) | GPU util | GPU mem MiB | power W | J/period | verdict |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 10000 | seek | 2.81 | 3.11 | 3.23 | 5.1 | 49.795 | 22 | 2207 | 41.3 | 0.83 | FAIL: only 3 of 5 trials |
| 10000 | seek-long | 2.81 | 3.13 | 4.39 | 11.7 | 466.966 | 20 | 2212 | 44.6 | 0.09 | FAIL: only 3 of 5 trials |
| 10000 | seek-cold | 2.81 | 3.13 | 4.38 | 11.9 | 470.429 | 21 | 2211 | 45.0 | 0.09 | FAIL: only 3 of 5 trials |
| 100000 | seek | 2.81 | 3.11 | 3.28 | 14.8 | 49.508 | 22 | 2277 | 48.0 | 0.97 | FAIL: only 3 of 5 trials |
| 100000 | seek-long | 2.81 | 3.15 | 16.80 | 29.5 | 436.839 | 28 | 2286 | 60.6 | 0.14 | FAIL: only 3 of 5 trials |
| 100000 | seek-cold | 2.81 | 3.15 | 16.83 | 28.9 | 434.991 | 28 | 2277 | 61.3 | 0.14 | FAIL: only 3 of 5 trials |
| 1000000 | seek | 2.81 | 3.14 | 16.11 | 29.1 | 45.007 | 51 | 2495 | 95.4 | 2.12 | FAIL: only 3 of 5 trials |
| 1000000 | seek-long | 2.81 | 27.98 | 29.05 | 30.7 | 223.851 | 75 | 2494 | 126.0 | 0.56 | FAIL: only 3 of 5 trials |
| 1000000 | seek-cold | 2.81 | 27.97 | 29.08 | 30.6 | 223.849 | 74 | 2494 | 124.3 | 0.55 | FAIL: only 3 of 5 trials |
