# Release qualification results

Revision `f246f06674e11b1333e7bc972cb1647958b4910e` · 4 trial files · idle board power 5.1 W, idle GPU memory 1287 MiB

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
| 1000000 | live | 2.78 | 2.98 | 3.07 | 3.3 | 1.000 | 38 | 1697 | 72.0 | 71.81 | FAIL: only 1 of 5 trials |
| 1000000 | seek-long | 2.77 | 26.58 | 27.45 | 28.2 | 236.300 | 71 | 1762 | 115.7 | 0.49 | FAIL: only 1 of 5 trials |
| 1000000 | seek-compare2 | 2.77 | 3.05 | 25.60 | 26.2 | 37.325 | 53 | 2162 | 92.8 | 2.48 | FAIL: only 1 of 5 trials |
| 1000000 | stress300 | 3.04 | 3.77 | 3.81 | 4.2 | 299.999 | 85 | 1697 | 149.7 | 0.50 | FAIL: only 1 of 5 trials |
