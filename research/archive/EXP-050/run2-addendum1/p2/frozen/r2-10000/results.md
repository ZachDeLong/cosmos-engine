# Release qualification results

Revision `e00141edb575130ea42fafe90ed7744b412ab404` · 1 trial files · idle board power 13.6 W, idle GPU memory 1387 MiB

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
| 10000 | seek | 2.79 | 3.20 | 3.35 | 5.3 | 50.007 | 19 | 1576 | 33.1 | 0.66 | FAIL: only 1 of 5 trials |
