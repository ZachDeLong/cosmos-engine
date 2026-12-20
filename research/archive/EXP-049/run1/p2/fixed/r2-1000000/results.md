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
| 1000000 | live | 2.77 | 3.05 | 3.21 | 3.4 | 1.000 | 38 | 1876 | 72.1 | 71.82 | FAIL: only 1 of 5 trials |
| 1000000 | seek-long | 2.77 | 26.72 | 27.57 | 28.3 | 234.726 | 70 | 1940 | 114.0 | 0.48 | FAIL: only 1 of 5 trials |
| 1000000 | seek-compare2 | 2.77 | 3.21 | 25.86 | 26.6 | 37.461 | 53 | 2340 | 92.6 | 2.47 | FAIL: only 1 of 5 trials |
| 1000000 | stress300 | 3.11 | 3.82 | 3.88 | 4.4 | 299.980 | 86 | 1876 | 149.4 | 0.50 | FAIL: only 1 of 5 trials |
