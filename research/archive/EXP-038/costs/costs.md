# EXP-038 cost breakdown

EXP-038 producer `input-corrector`, CPU f64, 1 threads. HEAD `bd7cd7a525726883ba6f398178428d399bde8dbe`; producer directory clean.

Single thread, 4096 tracers of S (seed 20261217), 100 moon periods, one output at the end, three repeats (minimum reported). Times are per tracer.

| Config | init µs | integration µs per moon period | output µs | hop µs | GPU-weighted init (steps) | GPU-weighted per period | GPU-weighted per output |
|---|---:|---:|---:|---:|---:|---:|---:|
| WH16 | 0.00 | 2.86 | 0.01 | 2.72 | 0.00 | 39.2 | 0.00 |
| 16-A | 0.57 | 2.83 | 0.87 | 4.84 | 8.00 | 39.2 | 8.00 |
| IN16-B | 3.04 | 2.99 | 0.01 | 3.01 | 8.87 | 39.2 | 0.00 |
| 12-A | 0.54 | 2.12 | 0.73 | 14.02 | 8.00 | 29.4 | 8.00 |
| WH32 | 0.01 | 5.75 | 0.01 | 0.63 | 0.00 | 78.5 | 0.00 |
| WH8 | 0.01 | 1.41 | 0.01 | 3.08 | 0.00 | 19.6 | 0.00 |
| 64-A | 0.73 | 11.05 | 0.91 | 1.07 | 8.00 | 156.9 | 8.00 |

Break-even horizon against WH16 (moon periods until the initialisation overhead is repaid by cheaper steps; ∞ if the config costs more per period):

| Config | CPU measured | GPU-weighted |
|---|---:|---:|
| WH16 | inf | inf |
| 16-A | 15.32 | inf |
| IN16-B | inf | inf |
| 12-A | 0.72 | 0.82 |
| WH32 | inf | inf |
| WH8 | 0.00 | 0.00 |
| 64-A | inf | inf |

Operator counts: input transform C₅ then P⁻¹ = 8 drifts + 8 kicks; FULL output P then C₅⁻¹ = 8 drifts + 8 kicks; remap at an edit = P, C₅⁻¹, C₅, P⁻¹ (unmergeable across the edit).
