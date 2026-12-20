# Release qualification results

Revision `0c67af78f7009dba977cf04d690ac141d72b2d72` · 6 trial files · idle board power 17.4 W, idle GPU memory 1842 MiB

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
| 1000000 | playback | 2.79 | 3.14 | 3.25 | 3.6 | 0.999 | 45 | 2231 | 85.4 | 85.34 | FAIL: only 3 of 5 trials |
| 1000000 | compare2 | 2.80 | 3.27 | 3.62 | 4.9 | 1.000 | 50 | 2440 | 90.1 | 89.95 | FAIL: only 3 of 5 trials |
