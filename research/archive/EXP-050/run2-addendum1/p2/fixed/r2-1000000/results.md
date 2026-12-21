# Release qualification results

Revision `e00141edb575130ea42fafe90ed7744b412ab404` · 4 trial files · idle board power 13.8 W, idle GPU memory 1386 MiB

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
| 1000000 | live | 2.78 | 3.15 | 3.25 | 3.6 | 1.000 | 44 | 1796 | 80.0 | 79.59 | FAIL: only 1 of 5 trials |
| 1000000 | seek-long | 2.79 | 27.65 | 28.58 | 29.7 | 225.907 | 74 | 1864 | 120.5 | 0.53 | FAIL: only 1 of 5 trials |
| 1000000 | seek-compare2 | 2.79 | 3.27 | 26.54 | 27.9 | 38.006 | 59 | 2262 | 100.7 | 2.64 | FAIL: only 1 of 5 trials |
| 1000000 | stress300 | 2.75 | 4.80 | 5.02 | 5.5 | 299.969 | 94 | 1796 | 156.2 | 0.52 | FAIL: only 1 of 5 trials |
