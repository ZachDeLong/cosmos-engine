# Release qualification results

Revision `e00141edb575130ea42fafe90ed7744b412ab404` · 4 trial files · idle board power 14.0 W, idle GPU memory 1387 MiB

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
| 1000000 | live | 2.78 | 3.15 | 3.25 | 3.8 | 1.000 | 44 | 1798 | 79.9 | 79.51 | FAIL: only 1 of 5 trials |
| 1000000 | seek-long | 2.79 | 27.60 | 28.61 | 29.3 | 225.904 | 73 | 1864 | 120.3 | 0.53 | FAIL: only 1 of 5 trials |
| 1000000 | seek-compare2 | 2.79 | 3.27 | 26.49 | 27.3 | 38.006 | 59 | 2264 | 100.6 | 2.64 | FAIL: only 1 of 5 trials |
| 1000000 | stress300 | 2.90 | 4.81 | 5.04 | 5.7 | 300.005 | 94 | 1798 | 156.2 | 0.52 | FAIL: only 1 of 5 trials |
