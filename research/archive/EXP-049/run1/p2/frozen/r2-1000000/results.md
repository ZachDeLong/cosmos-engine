# Release qualification results

Revision `5bd2be6537f86190f4bb6a021c78d56f5341cc81` · 4 trial files · idle board power 5.4 W, idle GPU memory 1465 MiB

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
| 1000000 | live | 2.77 | 3.05 | 3.20 | 4.0 | 1.000 | 38 | 1876 | 72.1 | 71.90 | FAIL: only 1 of 5 trials |
| 1000000 | seek-long | 2.77 | 26.58 | 27.49 | 28.1 | 236.277 | 71 | 1940 | 116.1 | 0.49 | FAIL: only 1 of 5 trials |
| 1000000 | seek-compare2 | 2.77 | 3.20 | 25.63 | 26.1 | 37.461 | 53 | 2340 | 93.6 | 2.49 | FAIL: only 1 of 5 trials |
| 1000000 | stress300 | 3.03 | 3.77 | 3.83 | 4.5 | 300.021 | 85 | 1876 | 149.5 | 0.50 | FAIL: only 1 of 5 trials |
