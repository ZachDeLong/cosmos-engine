# Release qualification results

Revision `878e16405d15cb809f1a5e722fbe7c8903d3a0d0` · 9 trial files · idle board power 21.4 W, idle GPU memory 2263 MiB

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
| 10000 | seek | 2.79 | 3.20 | 3.42 | 45.2 | 45.313 | 20 | 1699 | 39.3 | 0.86 | FAIL: trial 1: K1 seek-frame p95 <= 33.3 ms; trial 2: K1 seek-frame p95 <= 33.3 ms; trial 3: K1 seek-frame p95 <= 33.3 ms; only 3 of 5 trials |
| 100000 | seek | 2.80 | 3.27 | 5.63 | 21.9 | 43.612 | 22 | 1771 | 50.1 | 1.15 | FAIL: only 3 of 5 trials |
| 1000000 | seek | 2.80 | 12.69 | 12.98 | 178.8 | 21.777 | 68 | 1973 | 99.6 | 4.52 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
