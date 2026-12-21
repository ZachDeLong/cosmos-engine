# Release qualification results

Revision `e00141edb575130ea42fafe90ed7744b412ab404` · 4 trial files · idle board power 13.7 W, idle GPU memory 1386 MiB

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
| 1000000 | live | 2.78 | 3.14 | 3.25 | 3.7 | 0.999 | 44 | 1796 | 79.6 | 79.27 | FAIL: only 1 of 5 trials |
| 1000000 | seek-long | 2.81 | 27.54 | 28.55 | 29.6 | 225.496 | 74 | 1860 | 121.0 | 0.53 | FAIL: only 1 of 5 trials |
| 1000000 | seek-compare2 | 2.79 | 3.27 | 26.57 | 27.5 | 38.006 | 57 | 2260 | 98.0 | 2.57 | FAIL: only 1 of 5 trials |
| 1000000 | stress300 | 2.66 | 4.80 | 5.03 | 5.7 | 300.007 | 94 | 1796 | 155.6 | 0.52 | FAIL: only 1 of 5 trials |
