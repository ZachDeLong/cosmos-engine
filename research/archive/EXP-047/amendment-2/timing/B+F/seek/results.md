# Release qualification results

Revision `668b2488aca41cf83623591382fdc30ac7e9c57d` · 27 trial files · idle board power 19.8 W, idle GPU memory 2028 MiB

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
| 10000 | seek | 2.81 | 3.11 | 3.23 | 5.0 | 49.794 | 22 | 2216 | 41.5 | 0.83 | FAIL: only 3 of 5 trials |
| 10000 | seek-long | 2.81 | 3.13 | 4.41 | 11.6 | 479.992 | 20 | 2220 | 44.7 | 0.09 | FAIL: only 3 of 5 trials |
| 10000 | seek-cold | 2.81 | 3.13 | 4.30 | 11.8 | 479.984 | 20 | 2220 | 45.0 | 0.09 | FAIL: only 3 of 5 trials |
| 100000 | seek | 2.81 | 3.11 | 3.27 | 14.5 | 49.507 | 22 | 2284 | 47.9 | 0.97 | FAIL: only 3 of 5 trials |
| 100000 | seek-long | 2.81 | 3.15 | 16.44 | 28.1 | 440.778 | 27 | 2285 | 61.1 | 0.14 | FAIL: only 3 of 5 trials |
| 100000 | seek-cold | 2.81 | 3.15 | 16.42 | 28.0 | 449.989 | 27 | 2286 | 61.3 | 0.14 | FAIL: only 3 of 5 trials |
| 1000000 | seek | 2.81 | 3.13 | 15.72 | 27.8 | 45.006 | 51 | 2503 | 96.2 | 2.13 | FAIL: only 3 of 5 trials |
| 1000000 | seek-long | 2.81 | 27.53 | 28.41 | 29.7 | 226.482 | 74 | 2502 | 126.1 | 0.56 | FAIL: only 3 of 5 trials |
| 1000000 | seek-cold | 2.82 | 27.56 | 28.40 | 30.0 | 226.349 | 74 | 2503 | 125.8 | 0.55 | FAIL: only 3 of 5 trials |
