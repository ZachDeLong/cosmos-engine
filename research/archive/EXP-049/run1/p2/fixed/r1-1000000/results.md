# Release qualification results

Revision `5bd2be6537f86190f4bb6a021c78d56f5341cc81` · 4 trial files · idle board power 5.3 W, idle GPU memory 1459 MiB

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
| 1000000 | live | 2.77 | 3.05 | 3.20 | 3.6 | 1.000 | 38 | 1870 | 71.4 | 71.09 | FAIL: only 1 of 5 trials |
| 1000000 | seek-long | 2.77 | 26.68 | 27.59 | 28.4 | 235.507 | 70 | 1940 | 114.9 | 0.49 | FAIL: only 1 of 5 trials |
| 1000000 | seek-compare2 | 2.77 | 3.20 | 25.74 | 26.5 | 37.461 | 53 | 2340 | 93.6 | 2.49 | FAIL: only 1 of 5 trials |
| 1000000 | stress300 | 3.13 | 3.82 | 3.90 | 4.9 | 300.020 | 86 | 1870 | 148.6 | 0.49 | FAIL: only 1 of 5 trials |
