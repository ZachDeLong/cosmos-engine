# Release qualification results

Revision `e00141edb575130ea42fafe90ed7744b412ab404` · 4 trial files · idle board power 13.7 W, idle GPU memory 1390 MiB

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
| 1000000 | live | 2.78 | 3.13 | 3.26 | 3.6 | 0.999 | 44 | 1799 | 80.0 | 79.66 | FAIL: only 1 of 5 trials |
| 1000000 | seek-long | 2.79 | 27.63 | 28.61 | 29.4 | 225.931 | 74 | 1862 | 120.9 | 0.53 | FAIL: only 1 of 5 trials |
| 1000000 | seek-compare2 | 2.78 | 3.28 | 26.49 | 27.5 | 38.006 | 59 | 2262 | 100.9 | 2.64 | FAIL: only 1 of 5 trials |
| 1000000 | stress300 | 2.66 | 4.85 | 5.05 | 5.4 | 299.997 | 94 | 1799 | 156.1 | 0.52 | FAIL: only 1 of 5 trials |
