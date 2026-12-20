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
| 1000000 | live | 2.77 | 3.05 | 3.21 | 3.5 | 1.000 | 38 | 1876 | 72.2 | 71.96 | FAIL: only 1 of 5 trials |
| 1000000 | seek-long | 2.81 | 27.65 | 28.68 | 29.6 | 225.903 | 74 | 2103 | 120.2 | 0.53 | FAIL: only 1 of 5 trials |
| 1000000 | seek-compare2 | 2.82 | 3.23 | 26.64 | 27.7 | 38.005 | 59 | 2503 | 99.8 | 2.61 | FAIL: only 1 of 5 trials |
| 1000000 | stress300 | 3.58 | 5.21 | 6.00 | 8.1 | 300.009 | 94 | 2047 | 154.5 | 0.51 | FAIL: only 1 of 5 trials |
