# Release qualification results

Revision `0c67af78f7009dba977cf04d690ac141d72b2d72` · 6 trial files · idle board power 5.9 W, idle GPU memory 2332 MiB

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
| 1000000 | playback | 2.77 | 3.06 | 3.22 | 4.4 | 1.000 | 39 | 2743 | 75.7 | 75.35 | FAIL: only 3 of 5 trials |
| 1000000 | compare2 | 2.77 | 3.08 | 3.26 | 4.2 | 1.000 | 42 | 2951 | 79.6 | 79.26 | FAIL: only 3 of 5 trials |
