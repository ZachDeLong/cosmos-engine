# Release qualification results

Revision `a250bf4f1b6d20cf9254e71cc673cd8bec156fc8` · 9 trial files · idle board power 14.0 W, idle GPU memory 1309 MiB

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
| 10000 | seek | 2.80 | 3.36 | 39.44 | 44.8 | 318.930 | 27 | 1499 | 40.2 | 0.13 | FAIL: trial 1: K1 seek-frame p95 <= 33.3 ms; trial 2: K1 seek-frame p95 <= 33.3 ms; trial 3: K1 seek-frame p95 <= 33.3 ms; only 3 of 5 trials |
| 100000 | seek | 2.93 | 5.15 | 5.64 | 20.1 | 280.536 | 44 | 1572 | 66.6 | 0.24 | FAIL: only 3 of 5 trials |
| 1000000 | seek | 2.82 | 12.37 | 12.56 | 167.6 | 40.448 | 90 | 1771 | 113.5 | 2.80 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
