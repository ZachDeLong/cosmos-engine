# Release qualification results

Revision `e00141edb575130ea42fafe90ed7744b412ab404` · 4 trial files · idle board power 13.9 W, idle GPU memory 1388 MiB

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
| 1000000 | live | 2.78 | 3.14 | 3.25 | 3.6 | 0.999 | 44 | 1797 | 79.7 | 79.42 | FAIL: only 1 of 5 trials |
| 1000000 | seek-long | 2.79 | 27.59 | 28.63 | 29.6 | 225.892 | 74 | 1861 | 120.6 | 0.53 | FAIL: only 1 of 5 trials |
| 1000000 | seek-compare2 | 2.81 | 3.24 | 26.67 | 27.9 | 38.006 | 59 | 2261 | 100.9 | 2.64 | FAIL: only 1 of 5 trials |
| 1000000 | stress300 | 1.86 | 5.17 | 5.49 | 6.2 | 299.956 | 96 | 1806 | 154.7 | 0.51 | FAIL: only 1 of 5 trials |
