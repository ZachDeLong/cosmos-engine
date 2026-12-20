# Release qualification results

Revision `a250bf4f1b6d20cf9254e71cc673cd8bec156fc8` · 9 trial files · idle board power 13.5 W, idle GPU memory 1318 MiB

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
| 10000 | seek | 2.79 | 3.21 | 3.41 | 44.7 | 45.506 | 19 | 1500 | 34.9 | 0.76 | FAIL: trial 1: K1 seek-frame p95 <= 33.3 ms; trial 2: K1 seek-frame p95 <= 33.3 ms; trial 3: K1 seek-frame p95 <= 33.3 ms; only 3 of 5 trials |
| 100000 | seek | 2.82 | 3.31 | 5.51 | 20.8 | 43.612 | 22 | 1572 | 45.6 | 1.04 | FAIL: only 3 of 5 trials |
| 1000000 | seek | 2.79 | 12.23 | 12.49 | 168.3 | 22.739 | 66 | 1781 | 94.0 | 4.12 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
