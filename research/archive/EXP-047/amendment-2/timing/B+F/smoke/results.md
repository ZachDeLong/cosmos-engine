# Release qualification results

Revision `668b2488aca41cf83623591382fdc30ac7e9c57d` · 6 trial files · idle board power 20.0 W, idle GPU memory 2030 MiB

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
| 1000000 | playback | 2.81 | 3.09 | 3.21 | 4.1 | 1.000 | 47 | 2503 | 88.7 | 88.28 | FAIL: only 3 of 5 trials |
| 1000000 | compare2 | 2.82 | 3.27 | 3.71 | 4.9 | 1.000 | 51 | 2903 | 92.5 | 92.07 | FAIL: only 3 of 5 trials |
