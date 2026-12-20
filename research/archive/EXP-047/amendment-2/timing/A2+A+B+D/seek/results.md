# Release qualification results

Revision `668b2488aca41cf83623591382fdc30ac7e9c57d` · 27 trial files · idle board power 5.8 W, idle GPU memory 1883 MiB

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
| 10000 | seek | 2.81 | 3.12 | 4.61 | 7.3 | 47.802 | 21 | 2208 | 42.7 | 0.89 | FAIL: only 3 of 5 trials |
| 10000 | seek-long | 2.84 | 5.39 | 6.01 | 8.9 | 403.064 | 23 | 2207 | 48.4 | 0.12 | FAIL: only 3 of 5 trials |
| 10000 | seek-cold | 2.84 | 5.39 | 6.03 | 7.8 | 401.535 | 23 | 2208 | 48.6 | 0.12 | FAIL: only 3 of 5 trials |
| 100000 | seek | 2.81 | 3.18 | 5.56 | 334.0 | 46.298 | 22 | 2275 | 50.0 | 1.07 | FAIL: only 3 of 5 trials |
| 100000 | seek-long | 2.85 | 6.26 | 6.81 | 7.8 | 382.489 | 36 | 2285 | 72.4 | 0.19 | FAIL: only 3 of 5 trials |
| 100000 | seek-cold | 2.85 | 6.32 | 6.81 | 7.7 | 381.552 | 35 | 2276 | 73.2 | 0.19 | FAIL: only 3 of 5 trials |
| 1000000 | seek | 2.81 | 25.30 | 25.77 | 26.8 | 27.914 | 69 | 2495 | 104.2 | 3.72 | FAIL: only 3 of 5 trials |
| 1000000 | seek-long | 2.82 | 25.67 | 25.98 | 38.1 | 56.925 | 92 | 2503 | 119.3 | 2.09 | FAIL: only 3 of 5 trials |
| 1000000 | seek-cold | 2.82 | 25.69 | 26.08 | 26.9 | 56.868 | 92 | 2511 | 118.9 | 2.08 | FAIL: only 3 of 5 trials |
