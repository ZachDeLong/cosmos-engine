# Release qualification results

Revision `e00141edb575130ea42fafe90ed7744b412ab404` · 4 trial files · idle board power 13.9 W, idle GPU memory 1387 MiB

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
| 1000000 | live | 2.81 | 3.10 | 3.21 | 3.8 | 1.000 | 46 | 1798 | 81.1 | 80.69 | FAIL: only 1 of 5 trials |
| 1000000 | seek-long | 2.81 | 27.84 | 28.79 | 30.0 | 226.715 | 74 | 1861 | 120.6 | 0.53 | FAIL: only 1 of 5 trials |
| 1000000 | seek-compare2 | 2.79 | 3.28 | 26.47 | 27.5 | 38.006 | 58 | 2261 | 99.3 | 2.60 | FAIL: only 1 of 5 trials |
| 1000000 | stress300 | 2.68 | 4.84 | 5.04 | 5.5 | 299.998 | 94 | 1796 | 156.1 | 0.52 | FAIL: only 1 of 5 trials |
