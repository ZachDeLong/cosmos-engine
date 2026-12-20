# Release qualification results

Revision `07b60d0df30f905886e498fb5e299272a7538cf2` · 2 trial files · idle board power 13.7 W, idle GPU memory 1367 MiB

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
| 10000 | seek | 2.81 | 3.11 | 3.34 | 45.3 | 45.507 | 20 | 1554 | 37.1 | 0.81 | FAIL: trial 1: K1 (G) aligned seek-frame p95 <= 33.3 ms; trial 1: K1 seek-frame p95 <= 33.3 ms; only 1 of 5 trials |
| 1000000 | seek | 2.81 | 12.33 | 12.59 | 169.3 | 22.534 | 66 | 1845 | 95.5 | 4.23 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; only 1 of 5 trials |
