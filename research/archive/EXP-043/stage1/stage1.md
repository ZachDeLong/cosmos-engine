# EXP-043 · Stage 1 (development) (generated)

Run on 86da42e1d52c88626da47abb94d68301edf4955a (97 s).

## Termination

| Condition | Triggered | Detail |
|---|---|---|
| T1 · not symmetric (both DG variants fail RVm at every surviving R) | no |  |
| T3 · no reference (Stage 0 dropped every radius) | no | radii kept [0.05, 0.2, 0.5, 1.0] |

## Criteria

| R (r_H) | Candidate | Row | Layer | n | Status | Detail |
|---:|---|---|---|---:|---|---|
| 0.05 | D | A1 | A | 133 | **fail** | 116/133 (fails: HS-R0.05 96, HS-R0.05 192, HS-R0.05 1216, HS-R0.05 2784, R39-R0.05 S 1549) |
| 0.05 | D | A2 | A | 231 | **fail** | 178/231 (fails: HS-R0.05 2432, HS-R0.05 2912, HD-dev-R0.05 miss-4 κ=1.05 s=-1 t_c=3, HD-dev-R0.05 miss-4 κ=1.05 s=-1 t_c=3.05, HD-dev-R0.05 miss-4 κ=1.05 s=-1 t_c=3.1) |
| 0.05 | D | A3 | A | 226 | pass | median 8.14e-10 (≤ 1e-7), max 3.06e-7 (≤ 1e-6, HS-R0.05 1552) over 226 |
| 0.05 | D | A4 | A | 435 | **fail** | 313/331 (fails: HD-dev-R0.05 graze-in-2 κ=1.05 s=+1 t_c=3, HD-dev-R0.05 graze-in-2 κ=1.05 s=+1 t_c=3.05, HD-dev-R0.05 graze-in-2 κ=1.05 s=+1 t_c=3.1, HD-dev-R0.05 graze-in-4 κ=1.05 s=+1 t_c=3, HD-dev-R0.05 graze-in-4 κ=1.05 s=+1 t_c=3.05); sensitive/chaotic absorbed 36 vs 34 of 104: Fisher p = 0.883 (≥ 0.01) |
| 0.05 | D | A4t | A | 100 | **fail** | 6/100 (fails: HS-R0.05 32, HS-R0.05 304, HS-R0.05 384, HS-R0.05 416, HS-R0.05 432) |
| 0.05 | D | A6 | A | 287 | **fail** | 286/287 (fails: HD-dev-R0.05 miss-4 κ=1.5 s=-1 t_c=3.05) |
| 0.05 | D | A1 | B | 204 | pass | 204/204 |
| 0.05 | D | A2 | B | 239 | pass | 239/239 |
| 0.05 | D | A3 | B | 239 | pass | median 1.48e-16 (≤ 1e-7), max 6.26e-12 (≤ 1e-6, HD-dev-R0.05 graze-in-4 κ=1.5 s=+1 t_c=3.05) over 239 |
| 0.05 | D | A4 | B | 435 | pass | 331/331; sensitive/chaotic absorbed 36 vs 36 of 104: Fisher p = 1.000 (≥ 0.01) |
| 0.05 | D | A4t | B | 92 | pass | 92/92 |
| 0.05 | D | A5 | A,B | 4275 | pass | 4275/4275 |
| 0.05 | D | A7 | A,B | 903 | pass | 903/903 |
| 0.05 | D | RVa | A,B | 172 | **fail** | median 7.72e-13 (≤ 1e-11), max 2.63e-5 (≤ 1e-9) over 172 |
| 0.05 | D | RVm | A,B | 171 | pass | median 7.42e-13 (≤ 1e-11), max 2.00e-10 (≤ 1e-9) over 171 |
| 0.05 | DG-R1 | A1 | A | 133 | **fail** | 116/133 (fails: HS-R0.05 96, HS-R0.05 192, HS-R0.05 1216, HS-R0.05 2784, R39-R0.05 S 1549) |
| 0.05 | DG-R1 | A2 | A | 231 | **fail** | 178/231 (fails: HS-R0.05 2432, HS-R0.05 2912, HD-dev-R0.05 miss-4 κ=1.05 s=-1 t_c=3, HD-dev-R0.05 miss-4 κ=1.05 s=-1 t_c=3.05, HD-dev-R0.05 miss-4 κ=1.05 s=-1 t_c=3.1) |
| 0.05 | DG-R1 | A3 | A | 226 | pass | median 8.14e-10 (≤ 1e-7), max 3.06e-7 (≤ 1e-6, HS-R0.05 1552) over 226 |
| 0.05 | DG-R1 | A4 | A | 435 | **fail** | 313/331 (fails: HD-dev-R0.05 graze-in-2 κ=1.05 s=+1 t_c=3, HD-dev-R0.05 graze-in-2 κ=1.05 s=+1 t_c=3.05, HD-dev-R0.05 graze-in-2 κ=1.05 s=+1 t_c=3.1, HD-dev-R0.05 graze-in-4 κ=1.05 s=+1 t_c=3, HD-dev-R0.05 graze-in-4 κ=1.05 s=+1 t_c=3.05); sensitive/chaotic absorbed 36 vs 34 of 104: Fisher p = 0.883 (≥ 0.01) |
| 0.05 | DG-R1 | A4t | A | 100 | **fail** | 6/100 (fails: HS-R0.05 32, HS-R0.05 304, HS-R0.05 384, HS-R0.05 416, HS-R0.05 432) |
| 0.05 | DG-R1 | A6 | A | 287 | **fail** | 286/287 (fails: HD-dev-R0.05 miss-4 κ=1.5 s=-1 t_c=3.05) |
| 0.05 | DG-R1 | A1 | B | 204 | pass | 204/204 |
| 0.05 | DG-R1 | A2 | B | 239 | pass | 239/239 |
| 0.05 | DG-R1 | A3 | B | 239 | pass | median 4.44e-16 (≤ 1e-7), max 2.41e-14 (≤ 1e-6, HS-R0.05 1552) over 239 |
| 0.05 | DG-R1 | A4 | B | 435 | pass | 331/331; sensitive/chaotic absorbed 36 vs 36 of 104: Fisher p = 1.000 (≥ 0.01) |
| 0.05 | DG-R1 | A4t | B | 92 | pass | 92/92 |
| 0.05 | DG-R1 | A5 | A,B | 4275 | pass | 4275/4275 |
| 0.05 | DG-R1 | A7 | A,B | 903 | pass | 903/903 |
| 0.05 | DG-R1 | RVa | A,B | 172 | pass | median 2.96e-13 (≤ 1e-11), max 5.62e-12 (≤ 1e-9) over 172 |
| 0.05 | DG-R1 | RVm | A,B | 172 | pass | median 2.96e-13 (≤ 1e-11), max 5.62e-12 (≤ 1e-9) over 172 |
| 0.05 | DG-R2 | A1 | A | 133 | **fail** | 116/133 (fails: HS-R0.05 96, HS-R0.05 192, HS-R0.05 1216, HS-R0.05 2784, R39-R0.05 S 1549) |
| 0.05 | DG-R2 | A2 | A | 231 | **fail** | 178/231 (fails: HS-R0.05 2432, HS-R0.05 2912, HD-dev-R0.05 miss-4 κ=1.05 s=-1 t_c=3, HD-dev-R0.05 miss-4 κ=1.05 s=-1 t_c=3.05, HD-dev-R0.05 miss-4 κ=1.05 s=-1 t_c=3.1) |
| 0.05 | DG-R2 | A3 | A | 226 | pass | median 8.14e-10 (≤ 1e-7), max 3.06e-7 (≤ 1e-6, HS-R0.05 1552) over 226 |
| 0.05 | DG-R2 | A4 | A | 435 | **fail** | 313/331 (fails: HD-dev-R0.05 graze-in-2 κ=1.05 s=+1 t_c=3, HD-dev-R0.05 graze-in-2 κ=1.05 s=+1 t_c=3.05, HD-dev-R0.05 graze-in-2 κ=1.05 s=+1 t_c=3.1, HD-dev-R0.05 graze-in-4 κ=1.05 s=+1 t_c=3, HD-dev-R0.05 graze-in-4 κ=1.05 s=+1 t_c=3.05); sensitive/chaotic absorbed 36 vs 34 of 104: Fisher p = 0.883 (≥ 0.01) |
| 0.05 | DG-R2 | A4t | A | 100 | **fail** | 6/100 (fails: HS-R0.05 32, HS-R0.05 304, HS-R0.05 384, HS-R0.05 416, HS-R0.05 432) |
| 0.05 | DG-R2 | A6 | A | 287 | **fail** | 286/287 (fails: HD-dev-R0.05 miss-4 κ=1.5 s=-1 t_c=3.05) |
| 0.05 | DG-R2 | A1 | B | 204 | pass | 204/204 |
| 0.05 | DG-R2 | A2 | B | 239 | pass | 239/239 |
| 0.05 | DG-R2 | A3 | B | 239 | pass | median 4.44e-16 (≤ 1e-7), max 1.84e-8 (≤ 1e-6, HS-R0.05 240) over 239 |
| 0.05 | DG-R2 | A4 | B | 435 | pass | 331/331; sensitive/chaotic absorbed 36 vs 36 of 104: Fisher p = 1.000 (≥ 0.01) |
| 0.05 | DG-R2 | A4t | B | 92 | pass | 92/92 |
| 0.05 | DG-R2 | A5 | A,B | 4275 | pass | 4275/4275 |
| 0.05 | DG-R2 | A7 | A,B | 903 | pass | 903/903 |
| 0.05 | DG-R2 | RVa | A,B | 172 | pass | median 2.96e-13 (≤ 1e-11), max 5.62e-12 (≤ 1e-9) over 172 |
| 0.05 | DG-R2 | RVm | A,B | 172 | pass | median 2.96e-13 (≤ 1e-11), max 5.62e-12 (≤ 1e-9) over 172 |
| 0.2 | D | A1 | A | 127 | **fail** | 117/127 (fails: HS-R0.2 96, HS-R0.2 192, HS-R0.2 2784, R39-R0.2 S 1549, HD-dev-R0.2 near-1.5 κ=1.05 s=+1 t_c=3) |
| 0.2 | D | A2 | A | 242 | **fail** | 173/242 (fails: HS-R0.2 2432, HS-R0.2 2912, HD-dev-R0.2 miss-4 κ=1.05 s=+1 t_c=3, HD-dev-R0.2 miss-4 κ=1.05 s=+1 t_c=3.05, HD-dev-R0.2 miss-4 κ=1.05 s=+1 t_c=3.1) |
| 0.2 | D | A3 | A | 236 | pass | median 2.85e-10 (≤ 1e-7), max 3.06e-7 (≤ 1e-6, HS-R0.2 1552) over 236 |
| 0.2 | D | A4 | A | 452 | **fail** | 355/367 (fails: HD-dev-R0.2 graze-in-4 κ=1.05 s=-1 t_c=3, HD-dev-R0.2 graze-in-4 κ=1.05 s=-1 t_c=3.05, HD-dev-R0.2 graze-in-4 κ=1.05 s=-1 t_c=3.1, HD-dev-R0.2 graze-in-4 κ=1.5 s=+1 t_c=3, HD-dev-R0.2 graze-in-4 κ=1.5 s=+1 t_c=3.05); sensitive/chaotic absorbed 39 vs 37 of 85: Fisher p = 0.877 (≥ 0.01) |
| 0.2 | D | A4t | A | 125 | **fail** | 17/125 (fails: HS-R0.2 32, HS-R0.2 224, HS-R0.2 304, HS-R0.2 384, HS-R0.2 416) |
| 0.2 | D | A6 | A | 291 | **fail** | 290/291 (fails: HD-dev-R0.2 miss-4 κ=1.5 s=-1 t_c=3.05) |
| 0.2 | D | A1 | B | 192 | pass | 192/192 |
| 0.2 | D | A2 | B | 242 | pass | 242/242 |
| 0.2 | D | A3 | B | 242 | pass | median 1.48e-16 (≤ 1e-7), max 2.16e-12 (≤ 1e-6, HD-dev-R0.2 miss-2 κ=3 s=-1 t_c=3) over 242 |
| 0.2 | D | A4 | B | 452 | pass | 367/367; sensitive/chaotic absorbed 39 vs 39 of 85: Fisher p = 1.000 (≥ 0.01) |
| 0.2 | D | A4t | B | 125 | pass | 125/125 |
| 0.2 | D | A5 | A,B | 4293 | pass | 4293/4293 |
| 0.2 | D | A7 | A,B | 903 | pass | 903/903 |
| 0.2 | D | RVa | A,B | 183 | **fail** | median 6.89e-13 (≤ 1e-11), max 2.63e-5 (≤ 1e-9) over 183 |
| 0.2 | D | RVm | A,B | 182 | pass | median 6.89e-13 (≤ 1e-11), max 1.93e-10 (≤ 1e-9) over 182 |
| 0.2 | DG-R1 | A1 | A | 127 | **fail** | 117/127 (fails: HS-R0.2 96, HS-R0.2 192, HS-R0.2 2784, R39-R0.2 S 1549, HD-dev-R0.2 near-1.5 κ=1.05 s=+1 t_c=3) |
| 0.2 | DG-R1 | A2 | A | 242 | **fail** | 173/242 (fails: HS-R0.2 2432, HS-R0.2 2912, HD-dev-R0.2 miss-4 κ=1.05 s=+1 t_c=3, HD-dev-R0.2 miss-4 κ=1.05 s=+1 t_c=3.05, HD-dev-R0.2 miss-4 κ=1.05 s=+1 t_c=3.1) |
| 0.2 | DG-R1 | A3 | A | 236 | pass | median 2.87e-10 (≤ 1e-7), max 3.06e-7 (≤ 1e-6, HS-R0.2 1552) over 236 |
| 0.2 | DG-R1 | A4 | A | 452 | **fail** | 355/367 (fails: HD-dev-R0.2 graze-in-4 κ=1.05 s=-1 t_c=3, HD-dev-R0.2 graze-in-4 κ=1.05 s=-1 t_c=3.05, HD-dev-R0.2 graze-in-4 κ=1.05 s=-1 t_c=3.1, HD-dev-R0.2 graze-in-4 κ=1.5 s=+1 t_c=3, HD-dev-R0.2 graze-in-4 κ=1.5 s=+1 t_c=3.05); sensitive/chaotic absorbed 39 vs 37 of 85: Fisher p = 0.877 (≥ 0.01) |
| 0.2 | DG-R1 | A4t | A | 125 | **fail** | 17/125 (fails: HS-R0.2 32, HS-R0.2 224, HS-R0.2 304, HS-R0.2 384, HS-R0.2 416) |
| 0.2 | DG-R1 | A6 | A | 291 | **fail** | 290/291 (fails: HD-dev-R0.2 miss-4 κ=1.5 s=-1 t_c=3.05) |
| 0.2 | DG-R1 | A1 | B | 192 | pass | 192/192 |
| 0.2 | DG-R1 | A2 | B | 242 | pass | 242/242 |
| 0.2 | DG-R1 | A3 | B | 242 | pass | median 2.96e-16 (≤ 1e-7), max 4.51e-14 (≤ 1e-6, HD-dev-R0.2 miss-4 κ=1.5 s=+1 t_c=3.05) over 242 |
| 0.2 | DG-R1 | A4 | B | 452 | pass | 367/367; sensitive/chaotic absorbed 39 vs 39 of 85: Fisher p = 1.000 (≥ 0.01) |
| 0.2 | DG-R1 | A4t | B | 125 | pass | 125/125 |
| 0.2 | DG-R1 | A5 | A,B | 4293 | pass | 4293/4293 |
| 0.2 | DG-R1 | A7 | A,B | 903 | pass | 903/903 |
| 0.2 | DG-R1 | RVa | A,B | 183 | pass | median 2.24e-13 (≤ 1e-11), max 5.62e-12 (≤ 1e-9) over 183 |
| 0.2 | DG-R1 | RVm | A,B | 183 | pass | median 2.24e-13 (≤ 1e-11), max 5.62e-12 (≤ 1e-9) over 183 |
| 0.2 | DG-R2 | A1 | A | 127 | **fail** | 117/127 (fails: HS-R0.2 96, HS-R0.2 192, HS-R0.2 2784, R39-R0.2 S 1549, HD-dev-R0.2 near-1.5 κ=1.05 s=+1 t_c=3) |
| 0.2 | DG-R2 | A2 | A | 242 | **fail** | 173/242 (fails: HS-R0.2 2432, HS-R0.2 2912, HD-dev-R0.2 miss-4 κ=1.05 s=+1 t_c=3, HD-dev-R0.2 miss-4 κ=1.05 s=+1 t_c=3.05, HD-dev-R0.2 miss-4 κ=1.05 s=+1 t_c=3.1) |
| 0.2 | DG-R2 | A3 | A | 236 | pass | median 2.87e-10 (≤ 1e-7), max 3.06e-7 (≤ 1e-6, HS-R0.2 1552) over 236 |
| 0.2 | DG-R2 | A4 | A | 452 | **fail** | 355/367 (fails: HD-dev-R0.2 graze-in-4 κ=1.05 s=-1 t_c=3, HD-dev-R0.2 graze-in-4 κ=1.05 s=-1 t_c=3.05, HD-dev-R0.2 graze-in-4 κ=1.05 s=-1 t_c=3.1, HD-dev-R0.2 graze-in-4 κ=1.5 s=+1 t_c=3, HD-dev-R0.2 graze-in-4 κ=1.5 s=+1 t_c=3.05); sensitive/chaotic absorbed 39 vs 37 of 85: Fisher p = 0.877 (≥ 0.01) |
| 0.2 | DG-R2 | A4t | A | 125 | **fail** | 17/125 (fails: HS-R0.2 32, HS-R0.2 224, HS-R0.2 304, HS-R0.2 384, HS-R0.2 416) |
| 0.2 | DG-R2 | A6 | A | 291 | **fail** | 290/291 (fails: HD-dev-R0.2 miss-4 κ=1.5 s=-1 t_c=3.05) |
| 0.2 | DG-R2 | A1 | B | 192 | pass | 192/192 |
| 0.2 | DG-R2 | A2 | B | 242 | pass | 242/242 |
| 0.2 | DG-R2 | A3 | B | 242 | pass | median 2.96e-16 (≤ 1e-7), max 1.84e-8 (≤ 1e-6, HS-R0.2 240) over 242 |
| 0.2 | DG-R2 | A4 | B | 452 | pass | 367/367; sensitive/chaotic absorbed 39 vs 39 of 85: Fisher p = 1.000 (≥ 0.01) |
| 0.2 | DG-R2 | A4t | B | 125 | pass | 125/125 |
| 0.2 | DG-R2 | A5 | A,B | 4293 | pass | 4293/4293 |
| 0.2 | DG-R2 | A7 | A,B | 903 | pass | 903/903 |
| 0.2 | DG-R2 | RVa | A,B | 183 | pass | median 2.24e-13 (≤ 1e-11), max 5.62e-12 (≤ 1e-9) over 183 |
| 0.2 | DG-R2 | RVm | A,B | 183 | pass | median 2.24e-13 (≤ 1e-11), max 5.62e-12 (≤ 1e-9) over 183 |
| 0.5 | D | A1 | A | 111 | **fail** | 109/111 (fails: HD-dev-R0.5 near-1.5 κ=1.05 s=+1 t_c=3, HD-dev-R0.5 near-1.5 κ=1.05 s=+1 t_c=3.1) |
| 0.5 | D | A2 | A | 239 | **fail** | 174/239 (fails: HS-R0.5 2432, HS-R0.5 2912, HD-dev-R0.5 miss-4 κ=1.05 s=-1 t_c=3, HD-dev-R0.5 miss-4 κ=1.05 s=-1 t_c=3.05, HD-dev-R0.5 miss-4 κ=1.05 s=-1 t_c=3.1) |
| 0.5 | D | A3 | A | 235 | pass | median 2.09e-10 (≤ 1e-7), max 3.04e-7 (≤ 1e-6, HS-R0.5 720) over 235 |
| 0.5 | D | A4 | A | 453 | **fail** | 368/376 (fails: HD-dev-R0.5 graze-in-4 κ=1.05 s=-1 t_c=3, HD-dev-R0.5 graze-in-4 κ=1.05 s=-1 t_c=3.05, HD-dev-R0.5 graze-in-4 κ=1.05 s=-1 t_c=3.1, HD-dev-R0.5 graze-in-4 κ=1.5 s=-1 t_c=3.05, HD-dev-R0.5 miss-4 κ=1.5 s=+1 t_c=3.05); sensitive/chaotic absorbed 38 vs 35 of 77: Fisher p = 0.747 (≥ 0.01) |
| 0.5 | D | A4t | A | 137 | **fail** | 22/137 (fails: HS-R0.5 32, HS-R0.5 96, HS-R0.5 192, HS-R0.5 224, HS-R0.5 304) |
| 0.5 | D | A6 | A | 298 | **fail** | 297/298 (fails: HD-dev-R0.5 miss-4 κ=3 s=-1 t_c=3.05) |
| 0.5 | D | A1 | B | 178 | pass | 178/178 |
| 0.5 | D | A2 | B | 239 | pass | 239/239 |
| 0.5 | D | A3 | B | 239 | pass | median 1.48e-16 (≤ 1e-7), max 3.97e-13 (≤ 1e-6, HD-dev-R0.5 miss-2 κ=3 s=-1 t_c=3) over 239 |
| 0.5 | D | A4 | B | 453 | pass | 376/376; sensitive/chaotic absorbed 38 vs 38 of 77: Fisher p = 1.000 (≥ 0.01) |
| 0.5 | D | A4t | B | 137 | pass | 137/137 |
| 0.5 | D | A5 | A,B | 4293 | pass | 4293/4293 |
| 0.5 | D | A7 | A,B | 903 | pass | 903/903 |
| 0.5 | D | RVa | A,B | 180 | **fail** | median 5.68e-13 (≤ 1e-11), max 2.63e-5 (≤ 1e-9) over 180 |
| 0.5 | D | RVm | A,B | 179 | pass | median 5.65e-13 (≤ 1e-11), max 1.04e-10 (≤ 1e-9) over 179 |
| 0.5 | DG-R1 | A1 | A | 111 | **fail** | 109/111 (fails: HD-dev-R0.5 near-1.5 κ=1.05 s=+1 t_c=3, HD-dev-R0.5 near-1.5 κ=1.05 s=+1 t_c=3.1) |
| 0.5 | DG-R1 | A2 | A | 239 | **fail** | 174/239 (fails: HS-R0.5 2432, HS-R0.5 2912, HD-dev-R0.5 miss-4 κ=1.05 s=-1 t_c=3, HD-dev-R0.5 miss-4 κ=1.05 s=-1 t_c=3.05, HD-dev-R0.5 miss-4 κ=1.05 s=-1 t_c=3.1) |
| 0.5 | DG-R1 | A3 | A | 235 | pass | median 2.09e-10 (≤ 1e-7), max 3.04e-7 (≤ 1e-6, HS-R0.5 720) over 235 |
| 0.5 | DG-R1 | A4 | A | 453 | **fail** | 368/376 (fails: HD-dev-R0.5 graze-in-4 κ=1.05 s=-1 t_c=3, HD-dev-R0.5 graze-in-4 κ=1.05 s=-1 t_c=3.05, HD-dev-R0.5 graze-in-4 κ=1.05 s=-1 t_c=3.1, HD-dev-R0.5 graze-in-4 κ=1.5 s=-1 t_c=3.05, HD-dev-R0.5 miss-4 κ=1.5 s=+1 t_c=3.05); sensitive/chaotic absorbed 38 vs 35 of 77: Fisher p = 0.747 (≥ 0.01) |
| 0.5 | DG-R1 | A4t | A | 137 | **fail** | 22/137 (fails: HS-R0.5 32, HS-R0.5 96, HS-R0.5 192, HS-R0.5 224, HS-R0.5 304) |
| 0.5 | DG-R1 | A6 | A | 298 | **fail** | 297/298 (fails: HD-dev-R0.5 miss-4 κ=3 s=-1 t_c=3.05) |
| 0.5 | DG-R1 | A1 | B | 178 | pass | 178/178 |
| 0.5 | DG-R1 | A2 | B | 239 | pass | 239/239 |
| 0.5 | DG-R1 | A3 | B | 239 | pass | median 2.96e-16 (≤ 1e-7), max 2.04e-14 (≤ 1e-6, HD-dev-R0.5 near-1.5 κ=1.05 s=-1 t_c=3.1) over 239 |
| 0.5 | DG-R1 | A4 | B | 453 | pass | 376/376; sensitive/chaotic absorbed 38 vs 38 of 77: Fisher p = 1.000 (≥ 0.01) |
| 0.5 | DG-R1 | A4t | B | 137 | pass | 137/137 |
| 0.5 | DG-R1 | A5 | A,B | 4293 | pass | 4293/4293 |
| 0.5 | DG-R1 | A7 | A,B | 903 | pass | 903/903 |
| 0.5 | DG-R1 | RVa | A,B | 180 | pass | median 2.19e-13 (≤ 1e-11), max 2.52e-12 (≤ 1e-9) over 180 |
| 0.5 | DG-R1 | RVm | A,B | 180 | pass | median 2.19e-13 (≤ 1e-11), max 2.52e-12 (≤ 1e-9) over 180 |
| 0.5 | DG-R2 | A1 | A | 111 | **fail** | 109/111 (fails: HD-dev-R0.5 near-1.5 κ=1.05 s=+1 t_c=3, HD-dev-R0.5 near-1.5 κ=1.05 s=+1 t_c=3.1) |
| 0.5 | DG-R2 | A2 | A | 239 | **fail** | 174/239 (fails: HS-R0.5 2432, HS-R0.5 2912, HD-dev-R0.5 miss-4 κ=1.05 s=-1 t_c=3, HD-dev-R0.5 miss-4 κ=1.05 s=-1 t_c=3.05, HD-dev-R0.5 miss-4 κ=1.05 s=-1 t_c=3.1) |
| 0.5 | DG-R2 | A3 | A | 235 | pass | median 2.09e-10 (≤ 1e-7), max 3.04e-7 (≤ 1e-6, HS-R0.5 720) over 235 |
| 0.5 | DG-R2 | A4 | A | 453 | **fail** | 368/376 (fails: HD-dev-R0.5 graze-in-4 κ=1.05 s=-1 t_c=3, HD-dev-R0.5 graze-in-4 κ=1.05 s=-1 t_c=3.05, HD-dev-R0.5 graze-in-4 κ=1.05 s=-1 t_c=3.1, HD-dev-R0.5 graze-in-4 κ=1.5 s=-1 t_c=3.05, HD-dev-R0.5 miss-4 κ=1.5 s=+1 t_c=3.05); sensitive/chaotic absorbed 38 vs 35 of 77: Fisher p = 0.747 (≥ 0.01) |
| 0.5 | DG-R2 | A4t | A | 137 | **fail** | 22/137 (fails: HS-R0.5 32, HS-R0.5 96, HS-R0.5 192, HS-R0.5 224, HS-R0.5 304) |
| 0.5 | DG-R2 | A6 | A | 298 | **fail** | 297/298 (fails: HD-dev-R0.5 miss-4 κ=3 s=-1 t_c=3.05) |
| 0.5 | DG-R2 | A1 | B | 178 | pass | 178/178 |
| 0.5 | DG-R2 | A2 | B | 239 | pass | 239/239 |
| 0.5 | DG-R2 | A3 | B | 239 | pass | median 2.96e-16 (≤ 1e-7), max 1.84e-8 (≤ 1e-6, HS-R0.5 240) over 239 |
| 0.5 | DG-R2 | A4 | B | 453 | pass | 376/376; sensitive/chaotic absorbed 38 vs 38 of 77: Fisher p = 1.000 (≥ 0.01) |
| 0.5 | DG-R2 | A4t | B | 137 | pass | 137/137 |
| 0.5 | DG-R2 | A5 | A,B | 4293 | pass | 4293/4293 |
| 0.5 | DG-R2 | A7 | A,B | 903 | pass | 903/903 |
| 0.5 | DG-R2 | RVa | A,B | 180 | pass | median 2.19e-13 (≤ 1e-11), max 2.52e-12 (≤ 1e-9) over 180 |
| 0.5 | DG-R2 | RVm | A,B | 180 | pass | median 2.19e-13 (≤ 1e-11), max 2.52e-12 (≤ 1e-9) over 180 |
| 1 | D | A1 | A | 84 | pass | 84/84 |
| 1 | D | A2 | A | 226 | **fail** | 173/226 (fails: HS-R1 2432, HS-R1 2912, HD-dev-R1 miss-4 κ=1.05 s=+1 t_c=3, HD-dev-R1 miss-4 κ=1.05 s=+1 t_c=3.05, HD-dev-R1 miss-4 κ=1.05 s=+1 t_c=3.1) |
| 1 | D | A3 | A | 217 | pass | median 5.99e-10 (≤ 1e-7), max 1.43e-7 (≤ 1e-6, HS-R1 3984) over 217 |
| 1 | D | A4 | A | 435 | **fail** | 361/376 (fails: HD-dev-R1 graze-in-4 κ=1.05 s=-1 t_c=3, HD-dev-R1 graze-in-4 κ=1.05 s=-1 t_c=3.05, HD-dev-R1 graze-in-4 κ=1.05 s=-1 t_c=3.1, HD-dev-R1 graze-in-4 κ=1.5 s=-1 t_c=3, HD-dev-R1 graze-in-4 κ=1.5 s=-1 t_c=3.05); sensitive/chaotic absorbed 32 vs 32 of 59: Fisher p = 1.000 (≥ 0.01) |
| 1 | D | A4t | A | 150 | **fail** | 102/150 (fails: HS-R1 96, HS-R1 192, HS-R1 720, HS-R1 1216, HS-R1 1488) |
| 1 | D | A6 | A | 283 | **fail** | 282/283 (fails: HS-R1 992) |
| 1 | D | A1 | B | 151 | pass | 151/151 |
| 1 | D | A2 | B | 223 | pass | 223/223 |
| 1 | D | A3 | B | 223 | pass | median 0.00e0 (≤ 1e-7), max 6.23e-15 (≤ 1e-6, HD-dev-R1 miss-2 κ=3 s=+1 t_c=3.05) over 223 |
| 1 | D | A4 | B | 435 | pass | 376/376; sensitive/chaotic absorbed 32 vs 32 of 59: Fisher p = 1.000 (≥ 0.01) |
| 1 | D | A4t | B | 153 | pass | 153/153 |
| 1 | D | A5 | A,B | 4275 | pass | 4275/4275 |
| 1 | D | A7 | A,B | 903 | pass | 903/903 |
| 1 | D | RVa | A,B | 167 | **fail** | median 3.79e-13 (≤ 1e-11), max 2.63e-5 (≤ 1e-9) over 167 |
| 1 | D | RVm | A,B | 166 | pass | median 3.79e-13 (≤ 1e-11), max 2.47e-12 (≤ 1e-9) over 166 |
| 1 | DG-R1 | A1 | A | 84 | pass | 84/84 |
| 1 | DG-R1 | A2 | A | 226 | **fail** | 173/226 (fails: HS-R1 2432, HS-R1 2912, HD-dev-R1 miss-4 κ=1.05 s=+1 t_c=3, HD-dev-R1 miss-4 κ=1.05 s=+1 t_c=3.05, HD-dev-R1 miss-4 κ=1.05 s=+1 t_c=3.1) |
| 1 | DG-R1 | A3 | A | 217 | pass | median 5.99e-10 (≤ 1e-7), max 1.43e-7 (≤ 1e-6, HS-R1 3984) over 217 |
| 1 | DG-R1 | A4 | A | 435 | **fail** | 361/376 (fails: HD-dev-R1 graze-in-4 κ=1.05 s=-1 t_c=3, HD-dev-R1 graze-in-4 κ=1.05 s=-1 t_c=3.05, HD-dev-R1 graze-in-4 κ=1.05 s=-1 t_c=3.1, HD-dev-R1 graze-in-4 κ=1.5 s=-1 t_c=3, HD-dev-R1 graze-in-4 κ=1.5 s=-1 t_c=3.05); sensitive/chaotic absorbed 32 vs 32 of 59: Fisher p = 1.000 (≥ 0.01) |
| 1 | DG-R1 | A4t | A | 150 | **fail** | 102/150 (fails: HS-R1 96, HS-R1 192, HS-R1 720, HS-R1 1216, HS-R1 1488) |
| 1 | DG-R1 | A6 | A | 283 | **fail** | 282/283 (fails: HS-R1 992) |
| 1 | DG-R1 | A1 | B | 151 | pass | 151/151 |
| 1 | DG-R1 | A2 | B | 223 | pass | 223/223 |
| 1 | DG-R1 | A3 | B | 223 | pass | median 1.49e-16 (≤ 1e-7), max 4.77e-14 (≤ 1e-6, HD-dev-R1 graze-in-4 κ=1.05 s=-1 t_c=3.1) over 223 |
| 1 | DG-R1 | A4 | B | 435 | pass | 376/376; sensitive/chaotic absorbed 32 vs 32 of 59: Fisher p = 1.000 (≥ 0.01) |
| 1 | DG-R1 | A4t | B | 153 | pass | 153/153 |
| 1 | DG-R1 | A5 | A,B | 4275 | pass | 4275/4275 |
| 1 | DG-R1 | A7 | A,B | 903 | pass | 903/903 |
| 1 | DG-R1 | RVa | A,B | 167 | pass | median 2.99e-13 (≤ 1e-11), max 2.52e-12 (≤ 1e-9) over 167 |
| 1 | DG-R1 | RVm | A,B | 167 | pass | median 2.99e-13 (≤ 1e-11), max 2.52e-12 (≤ 1e-9) over 167 |
| 1 | DG-R2 | A1 | A | 84 | pass | 84/84 |
| 1 | DG-R2 | A2 | A | 226 | **fail** | 173/226 (fails: HS-R1 2432, HS-R1 2912, HD-dev-R1 miss-4 κ=1.05 s=+1 t_c=3, HD-dev-R1 miss-4 κ=1.05 s=+1 t_c=3.05, HD-dev-R1 miss-4 κ=1.05 s=+1 t_c=3.1) |
| 1 | DG-R2 | A3 | A | 217 | pass | median 5.99e-10 (≤ 1e-7), max 1.43e-7 (≤ 1e-6, HS-R1 3984) over 217 |
| 1 | DG-R2 | A4 | A | 435 | **fail** | 361/376 (fails: HD-dev-R1 graze-in-4 κ=1.05 s=-1 t_c=3, HD-dev-R1 graze-in-4 κ=1.05 s=-1 t_c=3.05, HD-dev-R1 graze-in-4 κ=1.05 s=-1 t_c=3.1, HD-dev-R1 graze-in-4 κ=1.5 s=-1 t_c=3, HD-dev-R1 graze-in-4 κ=1.5 s=-1 t_c=3.05); sensitive/chaotic absorbed 32 vs 32 of 59: Fisher p = 1.000 (≥ 0.01) |
| 1 | DG-R2 | A4t | A | 150 | **fail** | 102/150 (fails: HS-R1 96, HS-R1 192, HS-R1 720, HS-R1 1216, HS-R1 1488) |
| 1 | DG-R2 | A6 | A | 283 | **fail** | 282/283 (fails: HS-R1 992) |
| 1 | DG-R2 | A1 | B | 151 | pass | 151/151 |
| 1 | DG-R2 | A2 | B | 223 | pass | 223/223 |
| 1 | DG-R2 | A3 | B | 223 | pass | median 1.49e-16 (≤ 1e-7), max 1.84e-8 (≤ 1e-6, HS-R1 240) over 223 |
| 1 | DG-R2 | A4 | B | 435 | pass | 376/376; sensitive/chaotic absorbed 32 vs 32 of 59: Fisher p = 1.000 (≥ 0.01) |
| 1 | DG-R2 | A4t | B | 153 | pass | 153/153 |
| 1 | DG-R2 | A5 | A,B | 4275 | pass | 4275/4275 |
| 1 | DG-R2 | A7 | A,B | 903 | pass | 903/903 |
| 1 | DG-R2 | RVa | A,B | 167 | pass | median 2.99e-13 (≤ 1e-11), max 2.52e-12 (≤ 1e-9) over 167 |
| 1 | DG-R2 | RVm | A,B | 167 | pass | median 2.99e-13 (≤ 1e-11), max 2.52e-12 (≤ 1e-9) over 167 |

## Fallback attempts

| R | Candidate | Population | attempted | accepted | rejected | failed | flagged |
|---:|---|---|---:|---:|---:|---:|---:|
| 0.05 | D | HS-R | 61473 | 61473 | 0 | 0 | 61473 |
| 0.05 | D | HR-R | 459 | 459 | 0 | 0 | 459 |
| 0.05 | D | R39-R | 676 | 676 | 0 | 0 | 676 |
| 0.05 | D | HD-dev | 1430 | 1430 | 0 | 0 | 1430 |
| 0.05 | D | FX | 375 | 375 | 0 | 0 | 375 |
| 0.05 | DG-R1 | HS-R | 62196 | 61473 | 723 | 0 | 61473 |
| 0.05 | DG-R1 | HR-R | 463 | 459 | 4 | 0 | 459 |
| 0.05 | DG-R1 | R39-R | 676 | 676 | 0 | 0 | 676 |
| 0.05 | DG-R1 | HD-dev | 1435 | 1430 | 5 | 0 | 1430 |
| 0.05 | DG-R1 | FX | 375 | 375 | 0 | 0 | 375 |
| 0.05 | DG-R2 | HS-R | 61538 | 61538 | 0 | 0 | 61538 |
| 0.05 | DG-R2 | HR-R | 459 | 459 | 0 | 0 | 459 |
| 0.05 | DG-R2 | R39-R | 676 | 676 | 0 | 0 | 676 |
| 0.05 | DG-R2 | HD-dev | 1430 | 1430 | 0 | 0 | 1430 |
| 0.05 | DG-R2 | FX | 375 | 375 | 0 | 0 | 375 |
| 0.2 | D | HS-R | 57945 | 57945 | 0 | 0 | 57945 |
| 0.2 | D | HR-R | 454 | 454 | 0 | 0 | 454 |
| 0.2 | D | R39-R | 614 | 614 | 0 | 0 | 614 |
| 0.2 | D | HD-dev | 1402 | 1402 | 0 | 0 | 1402 |
| 0.2 | D | FX | 188 | 188 | 0 | 0 | 188 |
| 0.2 | DG-R1 | HS-R | 58650 | 57945 | 705 | 0 | 57945 |
| 0.2 | DG-R1 | HR-R | 458 | 454 | 4 | 0 | 454 |
| 0.2 | DG-R1 | R39-R | 614 | 614 | 0 | 0 | 614 |
| 0.2 | DG-R1 | HD-dev | 1402 | 1402 | 0 | 0 | 1402 |
| 0.2 | DG-R1 | FX | 188 | 188 | 0 | 0 | 188 |
| 0.2 | DG-R2 | HS-R | 58010 | 58010 | 0 | 0 | 58010 |
| 0.2 | DG-R2 | HR-R | 454 | 454 | 0 | 0 | 454 |
| 0.2 | DG-R2 | R39-R | 614 | 614 | 0 | 0 | 614 |
| 0.2 | DG-R2 | HD-dev | 1402 | 1402 | 0 | 0 | 1402 |
| 0.2 | DG-R2 | FX | 188 | 188 | 0 | 0 | 188 |
| 0.5 | D | HS-R | 56106 | 56106 | 0 | 0 | 56106 |
| 0.5 | D | HR-R | 439 | 439 | 0 | 0 | 439 |
| 0.5 | D | R39-R | 580 | 580 | 0 | 0 | 580 |
| 0.5 | D | HD-dev | 1622 | 1622 | 0 | 0 | 1622 |
| 0.5 | D | FX | 188 | 188 | 0 | 0 | 188 |
| 0.5 | DG-R1 | HS-R | 56803 | 56106 | 697 | 0 | 56106 |
| 0.5 | DG-R1 | HR-R | 443 | 439 | 4 | 0 | 439 |
| 0.5 | DG-R1 | R39-R | 580 | 580 | 0 | 0 | 580 |
| 0.5 | DG-R1 | HD-dev | 1627 | 1622 | 5 | 0 | 1622 |
| 0.5 | DG-R1 | FX | 188 | 188 | 0 | 0 | 188 |
| 0.5 | DG-R2 | HS-R | 56171 | 56171 | 0 | 0 | 56171 |
| 0.5 | DG-R2 | HR-R | 439 | 439 | 0 | 0 | 439 |
| 0.5 | DG-R2 | R39-R | 580 | 580 | 0 | 0 | 580 |
| 0.5 | DG-R2 | HD-dev | 1622 | 1622 | 0 | 0 | 1622 |
| 0.5 | DG-R2 | FX | 188 | 188 | 0 | 0 | 188 |
| 1 | D | HS-R | 53466 | 53466 | 0 | 0 | 53466 |
| 1 | D | HR-R | 399 | 399 | 0 | 0 | 399 |
| 1 | D | R39-R | 509 | 509 | 0 | 0 | 509 |
| 1 | D | HD-dev | 1420 | 1420 | 0 | 0 | 1420 |
| 1 | D | FX | 188 | 188 | 0 | 0 | 188 |
| 1 | DG-R1 | HS-R | 54140 | 53466 | 674 | 0 | 53466 |
| 1 | DG-R1 | HR-R | 403 | 399 | 4 | 0 | 399 |
| 1 | DG-R1 | R39-R | 509 | 509 | 0 | 0 | 509 |
| 1 | DG-R1 | HD-dev | 1423 | 1420 | 3 | 0 | 1420 |
| 1 | DG-R1 | FX | 188 | 188 | 0 | 0 | 188 |
| 1 | DG-R2 | HS-R | 53530 | 53530 | 0 | 0 | 53530 |
| 1 | DG-R2 | HR-R | 399 | 399 | 0 | 0 | 399 |
| 1 | DG-R2 | R39-R | 509 | 509 | 0 | 0 | 509 |
| 1 | DG-R2 | HD-dev | 1420 | 1420 | 0 | 0 | 1420 |
| 1 | DG-R2 | FX | 188 | 188 | 0 | 0 | 188 |

## Steps by fact combination

CLOSE is the protocol's F-close; BAND is the extended closeness (producer notes 3 and 7). REFUSED marks a drift refusal (note 8).

| R | Candidate | Population | Facts | accepted | rejected | failed |
|---:|---|---|---|---:|---:|---:|
| 0.05 | D | HS-R | CLOSE | 61014 | 0 | 0 |
| 0.05 | D | HS-R | CLOSE|SURF | 417 | 0 | 0 |
| 0.05 | D | HS-R | UNB_TRIAL|CLOSE|SURF | 22 | 0 | 0 |
| 0.05 | D | HS-R | UNB_TRIAL|REFUSED | 12 | 0 | 0 |
| 0.05 | D | HS-R | UNB_TRIAL|REFUSED|SURF | 8 | 0 | 0 |
| 0.05 | D | HR-R | CLOSE | 427 | 0 | 0 |
| 0.05 | D | HR-R | CLOSE|SURF | 32 | 0 | 0 |
| 0.05 | D | R39-R | CLOSE | 637 | 0 | 0 |
| 0.05 | D | R39-R | CLOSE|SURF | 37 | 0 | 0 |
| 0.05 | D | R39-R | UNB_TRIAL|CLOSE|SURF | 2 | 0 | 0 |
| 0.05 | D | HD-dev | CLOSE | 1045 | 0 | 0 |
| 0.05 | D | HD-dev | CLOSE|SURF | 21 | 0 | 0 |
| 0.05 | D | HD-dev | UNB_START|UNB_TRIAL|REFUSED | 338 | 0 | 0 |
| 0.05 | D | HD-dev | UNB_START|UNB_TRIAL|REFUSED|SURF | 6 | 0 | 0 |
| 0.05 | D | HD-dev | UNB_TRIAL|CLOSE | 4 | 0 | 0 |
| 0.05 | D | HD-dev | UNB_TRIAL|CLOSE|SURF | 1 | 0 | 0 |
| 0.05 | D | HD-dev | UNB_TRIAL|REFUSED | 15 | 0 | 0 |
| 0.05 | D | FX | UNB_START|UNB_TRIAL|REFUSED | 375 | 0 | 0 |
| 0.05 | DG-R1 | HS-R | BAND | 0 | 723 | 0 |
| 0.05 | DG-R1 | HS-R | CLOSE | 61014 | 0 | 0 |
| 0.05 | DG-R1 | HS-R | CLOSE|SURF | 417 | 0 | 0 |
| 0.05 | DG-R1 | HS-R | UNB_TRIAL|CLOSE|SURF | 22 | 0 | 0 |
| 0.05 | DG-R1 | HS-R | UNB_TRIAL|REFUSED | 12 | 0 | 0 |
| 0.05 | DG-R1 | HS-R | UNB_TRIAL|REFUSED|SURF | 8 | 0 | 0 |
| 0.05 | DG-R1 | HR-R | BAND | 0 | 4 | 0 |
| 0.05 | DG-R1 | HR-R | CLOSE | 427 | 0 | 0 |
| 0.05 | DG-R1 | HR-R | CLOSE|SURF | 32 | 0 | 0 |
| 0.05 | DG-R1 | R39-R | CLOSE | 637 | 0 | 0 |
| 0.05 | DG-R1 | R39-R | CLOSE|SURF | 37 | 0 | 0 |
| 0.05 | DG-R1 | R39-R | UNB_TRIAL|CLOSE|SURF | 2 | 0 | 0 |
| 0.05 | DG-R1 | HD-dev | BAND | 0 | 5 | 0 |
| 0.05 | DG-R1 | HD-dev | CLOSE | 1045 | 0 | 0 |
| 0.05 | DG-R1 | HD-dev | CLOSE|SURF | 21 | 0 | 0 |
| 0.05 | DG-R1 | HD-dev | UNB_START|UNB_TRIAL|REFUSED | 338 | 0 | 0 |
| 0.05 | DG-R1 | HD-dev | UNB_START|UNB_TRIAL|REFUSED|SURF | 6 | 0 | 0 |
| 0.05 | DG-R1 | HD-dev | UNB_TRIAL|CLOSE | 4 | 0 | 0 |
| 0.05 | DG-R1 | HD-dev | UNB_TRIAL|CLOSE|SURF | 1 | 0 | 0 |
| 0.05 | DG-R1 | HD-dev | UNB_TRIAL|REFUSED | 15 | 0 | 0 |
| 0.05 | DG-R1 | FX | UNB_START|UNB_TRIAL|REFUSED | 375 | 0 | 0 |
| 0.05 | DG-R2 | HS-R | BAND | 65 | 0 | 0 |
| 0.05 | DG-R2 | HS-R | CLOSE | 61014 | 0 | 0 |
| 0.05 | DG-R2 | HS-R | CLOSE|SURF | 417 | 0 | 0 |
| 0.05 | DG-R2 | HS-R | UNB_TRIAL|CLOSE|SURF | 22 | 0 | 0 |
| 0.05 | DG-R2 | HS-R | UNB_TRIAL|REFUSED | 12 | 0 | 0 |
| 0.05 | DG-R2 | HS-R | UNB_TRIAL|REFUSED|SURF | 8 | 0 | 0 |
| 0.05 | DG-R2 | HR-R | CLOSE | 427 | 0 | 0 |
| 0.05 | DG-R2 | HR-R | CLOSE|SURF | 32 | 0 | 0 |
| 0.05 | DG-R2 | R39-R | CLOSE | 637 | 0 | 0 |
| 0.05 | DG-R2 | R39-R | CLOSE|SURF | 37 | 0 | 0 |
| 0.05 | DG-R2 | R39-R | UNB_TRIAL|CLOSE|SURF | 2 | 0 | 0 |
| 0.05 | DG-R2 | HD-dev | CLOSE | 1045 | 0 | 0 |
| 0.05 | DG-R2 | HD-dev | CLOSE|SURF | 21 | 0 | 0 |
| 0.05 | DG-R2 | HD-dev | UNB_START|UNB_TRIAL|REFUSED | 338 | 0 | 0 |
| 0.05 | DG-R2 | HD-dev | UNB_START|UNB_TRIAL|REFUSED|SURF | 6 | 0 | 0 |
| 0.05 | DG-R2 | HD-dev | UNB_TRIAL|CLOSE | 4 | 0 | 0 |
| 0.05 | DG-R2 | HD-dev | UNB_TRIAL|CLOSE|SURF | 1 | 0 | 0 |
| 0.05 | DG-R2 | HD-dev | UNB_TRIAL|REFUSED | 15 | 0 | 0 |
| 0.05 | DG-R2 | FX | UNB_START|UNB_TRIAL|REFUSED | 375 | 0 | 0 |
| 0.2 | D | HS-R | CLOSE | 57329 | 0 | 0 |
| 0.2 | D | HS-R | CLOSE|SURF | 596 | 0 | 0 |
| 0.2 | D | HS-R | UNB_TRIAL|CLOSE|SURF | 20 | 0 | 0 |
| 0.2 | D | HR-R | CLOSE | 422 | 0 | 0 |
| 0.2 | D | HR-R | CLOSE|SURF | 32 | 0 | 0 |
| 0.2 | D | R39-R | CLOSE | 575 | 0 | 0 |
| 0.2 | D | R39-R | CLOSE|SURF | 39 | 0 | 0 |
| 0.2 | D | HD-dev | CLOSE | 1293 | 0 | 0 |
| 0.2 | D | HD-dev | CLOSE|SURF | 48 | 0 | 0 |
| 0.2 | D | HD-dev | UNB_START|UNB_TRIAL|REFUSED | 55 | 0 | 0 |
| 0.2 | D | HD-dev | UNB_START|UNB_TRIAL|REFUSED|SURF | 3 | 0 | 0 |
| 0.2 | D | HD-dev | UNB_TRIAL|CLOSE|SURF | 3 | 0 | 0 |
| 0.2 | D | FX | UNB_START|UNB_TRIAL|REFUSED | 187 | 0 | 0 |
| 0.2 | D | FX | UNB_START|UNB_TRIAL|REFUSED|SURF | 1 | 0 | 0 |
| 0.2 | DG-R1 | HS-R | BAND | 0 | 705 | 0 |
| 0.2 | DG-R1 | HS-R | CLOSE | 57329 | 0 | 0 |
| 0.2 | DG-R1 | HS-R | CLOSE|SURF | 596 | 0 | 0 |
| 0.2 | DG-R1 | HS-R | UNB_TRIAL|CLOSE|SURF | 20 | 0 | 0 |
| 0.2 | DG-R1 | HR-R | BAND | 0 | 4 | 0 |
| 0.2 | DG-R1 | HR-R | CLOSE | 422 | 0 | 0 |
| 0.2 | DG-R1 | HR-R | CLOSE|SURF | 32 | 0 | 0 |
| 0.2 | DG-R1 | R39-R | CLOSE | 575 | 0 | 0 |
| 0.2 | DG-R1 | R39-R | CLOSE|SURF | 39 | 0 | 0 |
| 0.2 | DG-R1 | HD-dev | CLOSE | 1293 | 0 | 0 |
| 0.2 | DG-R1 | HD-dev | CLOSE|SURF | 48 | 0 | 0 |
| 0.2 | DG-R1 | HD-dev | UNB_START|UNB_TRIAL|REFUSED | 55 | 0 | 0 |
| 0.2 | DG-R1 | HD-dev | UNB_START|UNB_TRIAL|REFUSED|SURF | 3 | 0 | 0 |
| 0.2 | DG-R1 | HD-dev | UNB_TRIAL|CLOSE|SURF | 3 | 0 | 0 |
| 0.2 | DG-R1 | FX | UNB_START|UNB_TRIAL|REFUSED | 187 | 0 | 0 |
| 0.2 | DG-R1 | FX | UNB_START|UNB_TRIAL|REFUSED|SURF | 1 | 0 | 0 |
| 0.2 | DG-R2 | HS-R | BAND | 65 | 0 | 0 |
| 0.2 | DG-R2 | HS-R | CLOSE | 57329 | 0 | 0 |
| 0.2 | DG-R2 | HS-R | CLOSE|SURF | 596 | 0 | 0 |
| 0.2 | DG-R2 | HS-R | UNB_TRIAL|CLOSE|SURF | 20 | 0 | 0 |
| 0.2 | DG-R2 | HR-R | CLOSE | 422 | 0 | 0 |
| 0.2 | DG-R2 | HR-R | CLOSE|SURF | 32 | 0 | 0 |
| 0.2 | DG-R2 | R39-R | CLOSE | 575 | 0 | 0 |
| 0.2 | DG-R2 | R39-R | CLOSE|SURF | 39 | 0 | 0 |
| 0.2 | DG-R2 | HD-dev | CLOSE | 1293 | 0 | 0 |
| 0.2 | DG-R2 | HD-dev | CLOSE|SURF | 48 | 0 | 0 |
| 0.2 | DG-R2 | HD-dev | UNB_START|UNB_TRIAL|REFUSED | 55 | 0 | 0 |
| 0.2 | DG-R2 | HD-dev | UNB_START|UNB_TRIAL|REFUSED|SURF | 3 | 0 | 0 |
| 0.2 | DG-R2 | HD-dev | UNB_TRIAL|CLOSE|SURF | 3 | 0 | 0 |
| 0.2 | DG-R2 | FX | UNB_START|UNB_TRIAL|REFUSED | 187 | 0 | 0 |
| 0.2 | DG-R2 | FX | UNB_START|UNB_TRIAL|REFUSED|SURF | 1 | 0 | 0 |
| 0.5 | D | HS-R | CLOSE | 55393 | 0 | 0 |
| 0.5 | D | HS-R | CLOSE|SURF | 693 | 0 | 0 |
| 0.5 | D | HS-R | UNB_TRIAL|CLOSE|SURF | 20 | 0 | 0 |
| 0.5 | D | HR-R | CLOSE | 407 | 0 | 0 |
| 0.5 | D | HR-R | CLOSE|SURF | 32 | 0 | 0 |
| 0.5 | D | R39-R | CLOSE | 541 | 0 | 0 |
| 0.5 | D | R39-R | CLOSE|SURF | 39 | 0 | 0 |
| 0.5 | D | HD-dev | CLOSE | 1510 | 0 | 0 |
| 0.5 | D | HD-dev | CLOSE|SURF | 53 | 0 | 0 |
| 0.5 | D | HD-dev | UNB_START|UNB_TRIAL|REFUSED | 55 | 0 | 0 |
| 0.5 | D | HD-dev | UNB_START|UNB_TRIAL|REFUSED|SURF | 3 | 0 | 0 |
| 0.5 | D | HD-dev | UNB_TRIAL|CLOSE|SURF | 1 | 0 | 0 |
| 0.5 | D | FX | UNB_START|UNB_TRIAL|REFUSED | 187 | 0 | 0 |
| 0.5 | D | FX | UNB_START|UNB_TRIAL|REFUSED|SURF | 1 | 0 | 0 |
| 0.5 | DG-R1 | HS-R | BAND | 0 | 697 | 0 |
| 0.5 | DG-R1 | HS-R | CLOSE | 55393 | 0 | 0 |
| 0.5 | DG-R1 | HS-R | CLOSE|SURF | 693 | 0 | 0 |
| 0.5 | DG-R1 | HS-R | UNB_TRIAL|CLOSE|SURF | 20 | 0 | 0 |
| 0.5 | DG-R1 | HR-R | BAND | 0 | 4 | 0 |
| 0.5 | DG-R1 | HR-R | CLOSE | 407 | 0 | 0 |
| 0.5 | DG-R1 | HR-R | CLOSE|SURF | 32 | 0 | 0 |
| 0.5 | DG-R1 | R39-R | CLOSE | 541 | 0 | 0 |
| 0.5 | DG-R1 | R39-R | CLOSE|SURF | 39 | 0 | 0 |
| 0.5 | DG-R1 | HD-dev | BAND | 0 | 5 | 0 |
| 0.5 | DG-R1 | HD-dev | CLOSE | 1510 | 0 | 0 |
| 0.5 | DG-R1 | HD-dev | CLOSE|SURF | 53 | 0 | 0 |
| 0.5 | DG-R1 | HD-dev | UNB_START|UNB_TRIAL|REFUSED | 55 | 0 | 0 |
| 0.5 | DG-R1 | HD-dev | UNB_START|UNB_TRIAL|REFUSED|SURF | 3 | 0 | 0 |
| 0.5 | DG-R1 | HD-dev | UNB_TRIAL|CLOSE|SURF | 1 | 0 | 0 |
| 0.5 | DG-R1 | FX | UNB_START|UNB_TRIAL|REFUSED | 187 | 0 | 0 |
| 0.5 | DG-R1 | FX | UNB_START|UNB_TRIAL|REFUSED|SURF | 1 | 0 | 0 |
| 0.5 | DG-R2 | HS-R | BAND | 65 | 0 | 0 |
| 0.5 | DG-R2 | HS-R | CLOSE | 55393 | 0 | 0 |
| 0.5 | DG-R2 | HS-R | CLOSE|SURF | 693 | 0 | 0 |
| 0.5 | DG-R2 | HS-R | UNB_TRIAL|CLOSE|SURF | 20 | 0 | 0 |
| 0.5 | DG-R2 | HR-R | CLOSE | 407 | 0 | 0 |
| 0.5 | DG-R2 | HR-R | CLOSE|SURF | 32 | 0 | 0 |
| 0.5 | DG-R2 | R39-R | CLOSE | 541 | 0 | 0 |
| 0.5 | DG-R2 | R39-R | CLOSE|SURF | 39 | 0 | 0 |
| 0.5 | DG-R2 | HD-dev | CLOSE | 1510 | 0 | 0 |
| 0.5 | DG-R2 | HD-dev | CLOSE|SURF | 53 | 0 | 0 |
| 0.5 | DG-R2 | HD-dev | UNB_START|UNB_TRIAL|REFUSED | 55 | 0 | 0 |
| 0.5 | DG-R2 | HD-dev | UNB_START|UNB_TRIAL|REFUSED|SURF | 3 | 0 | 0 |
| 0.5 | DG-R2 | HD-dev | UNB_TRIAL|CLOSE|SURF | 1 | 0 | 0 |
| 0.5 | DG-R2 | FX | UNB_START|UNB_TRIAL|REFUSED | 187 | 0 | 0 |
| 0.5 | DG-R2 | FX | UNB_START|UNB_TRIAL|REFUSED|SURF | 1 | 0 | 0 |
| 1 | D | HS-R | CLOSE | 52612 | 0 | 0 |
| 1 | D | HS-R | CLOSE|SURF | 854 | 0 | 0 |
| 1 | D | HR-R | CLOSE | 367 | 0 | 0 |
| 1 | D | HR-R | CLOSE|SURF | 32 | 0 | 0 |
| 1 | D | R39-R | CLOSE | 470 | 0 | 0 |
| 1 | D | R39-R | CLOSE|SURF | 39 | 0 | 0 |
| 1 | D | HD-dev | CLOSE | 1363 | 0 | 0 |
| 1 | D | HD-dev | CLOSE|SURF | 57 | 0 | 0 |
| 1 | D | FX | UNB_START|UNB_TRIAL|REFUSED | 187 | 0 | 0 |
| 1 | D | FX | UNB_START|UNB_TRIAL|REFUSED|SURF | 1 | 0 | 0 |
| 1 | DG-R1 | HS-R | BAND | 0 | 674 | 0 |
| 1 | DG-R1 | HS-R | CLOSE | 52612 | 0 | 0 |
| 1 | DG-R1 | HS-R | CLOSE|SURF | 854 | 0 | 0 |
| 1 | DG-R1 | HR-R | BAND | 0 | 4 | 0 |
| 1 | DG-R1 | HR-R | CLOSE | 367 | 0 | 0 |
| 1 | DG-R1 | HR-R | CLOSE|SURF | 32 | 0 | 0 |
| 1 | DG-R1 | R39-R | CLOSE | 470 | 0 | 0 |
| 1 | DG-R1 | R39-R | CLOSE|SURF | 39 | 0 | 0 |
| 1 | DG-R1 | HD-dev | BAND | 0 | 3 | 0 |
| 1 | DG-R1 | HD-dev | CLOSE | 1363 | 0 | 0 |
| 1 | DG-R1 | HD-dev | CLOSE|SURF | 57 | 0 | 0 |
| 1 | DG-R1 | FX | UNB_START|UNB_TRIAL|REFUSED | 187 | 0 | 0 |
| 1 | DG-R1 | FX | UNB_START|UNB_TRIAL|REFUSED|SURF | 1 | 0 | 0 |
| 1 | DG-R2 | HS-R | BAND | 64 | 0 | 0 |
| 1 | DG-R2 | HS-R | CLOSE | 52612 | 0 | 0 |
| 1 | DG-R2 | HS-R | CLOSE|SURF | 854 | 0 | 0 |
| 1 | DG-R2 | HR-R | CLOSE | 367 | 0 | 0 |
| 1 | DG-R2 | HR-R | CLOSE|SURF | 32 | 0 | 0 |
| 1 | DG-R2 | R39-R | CLOSE | 470 | 0 | 0 |
| 1 | DG-R2 | R39-R | CLOSE|SURF | 39 | 0 | 0 |
| 1 | DG-R2 | HD-dev | CLOSE | 1363 | 0 | 0 |
| 1 | DG-R2 | HD-dev | CLOSE|SURF | 57 | 0 | 0 |
| 1 | DG-R2 | FX | UNB_START|UNB_TRIAL|REFUSED | 187 | 0 | 0 |
| 1 | DG-R2 | FX | UNB_START|UNB_TRIAL|REFUSED|SURF | 1 | 0 | 0 |

## Mixed and non-encounter steps

| R | Candidate | Fixture | Step | Facts | Protocol class | Extended class | d at start (r_H) | Outcome | vs D_ref | vs reference |
|---:|---|---|---:|---|---|---|---:|---|---:|---:|
| 0.05 | D | HS-R0.05 83 | 319 | UNB_TRIAL|REFUSED|SURF | non-encounter | non-encounter | 0.1 | accepted | — | — |
| 0.05 | D | HS-R0.05 217 | 330 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.6 | accepted | — | — |
| 0.05 | D | HS-R0.05 641 | 317 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 7.40e-14 | — |
| 0.05 | D | HS-R0.05 681 | 316 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 3.22e-14 | — |
| 0.05 | D | HS-R0.05 826 | 317 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 1.72e-14 | — |
| 0.05 | D | HS-R0.05 827 | 315 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.5 | accepted | — | — |
| 0.05 | D | HS-R0.05 984 | 315 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.5 | accepted | — | — |
| 0.05 | D | HS-R0.05 1109 | 316 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 5.76e-14 | — |
| 0.05 | D | HS-R0.05 1139 | 330 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.6 | accepted | — | — |
| 0.05 | D | HS-R0.05 1438 | 317 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 3.51e-14 | — |
| 0.05 | D | HS-R0.05 1502 | 315 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.5 | accepted | — | — |
| 0.05 | D | HS-R0.05 1538 | 319 | UNB_TRIAL|REFUSED|SURF | non-encounter | non-encounter | 0.1 | accepted | — | — |
| 0.05 | D | HS-R0.05 1655 | 315 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.6 | accepted | — | — |
| 0.05 | D | HS-R0.05 1744 | 319 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.5 | accepted | — | — |
| 0.05 | D | HS-R0.05 1771 | 316 | UNB_TRIAL|REFUSED|SURF | non-encounter | non-encounter | 0.1 | accepted | — | — |
| 0.05 | D | HS-R0.05 1919 | 315 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.6 | accepted | — | — |
| 0.05 | D | HS-R0.05 1937 | 316 | UNB_TRIAL|REFUSED|SURF | non-encounter | non-encounter | 0.1 | accepted | — | — |
| 0.05 | D | HS-R0.05 2060 | 317 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 3.56e-14 | — |
| 0.05 | D | HS-R0.05 2128 | 315 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.6 | accepted | — | — |
| 0.05 | D | HS-R0.05 2140 | 315 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.6 | accepted | — | — |
| 0.05 | D | HS-R0.05 2189 | 319 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.5 | accepted | — | — |
| 0.05 | D | HS-R0.05 2209 | 315 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.6 | accepted | — | — |
| 0.05 | D | HS-R0.05 2245 | 319 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.6 | accepted | — | — |
| 0.05 | D | HS-R0.05 2425 | 319 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.5 | accepted | — | — |
| 0.05 | D | HS-R0.05 2550 | 315 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.5 | accepted | — | — |
| 0.05 | D | HS-R0.05 2557 | 315 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.6 | accepted | — | — |
| 0.05 | D | HS-R0.05 2746 | 389 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 1.07e-14 | — |
| 0.05 | D | HS-R0.05 2773 | 316 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 6.83e-14 | — |
| 0.05 | D | HS-R0.05 2900 | 317 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 3.04e-14 | — |
| 0.05 | D | HS-R0.05 3072 | 319 | UNB_TRIAL|REFUSED|SURF | non-encounter | non-encounter | 0.1 | accepted | — | — |
| 0.05 | D | HS-R0.05 3135 | 317 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 2.85e-14 | — |
| 0.05 | D | HS-R0.05 3147 | 316 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 1.36e-13 | — |
| 0.05 | D | HS-R0.05 3156 | 315 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.5 | accepted | — | — |
| 0.05 | D | HS-R0.05 3161 | 317 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 1.21e-13 | — |
| 0.05 | D | HS-R0.05 3183 | 319 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.6 | accepted | — | — |
| 0.05 | D | HS-R0.05 3229 | 316 | UNB_TRIAL|REFUSED|SURF | non-encounter | non-encounter | 0.1 | accepted | — | — |
| 0.05 | D | HS-R0.05 3292 | 340 | UNB_TRIAL|REFUSED|SURF | non-encounter | non-encounter | 0.1 | accepted | — | — |
| 0.05 | D | HS-R0.05 3313 | 315 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.6 | accepted | — | — |
| 0.05 | D | HS-R0.05 3431 | 318 | UNB_TRIAL|REFUSED|SURF | non-encounter | non-encounter | 0.1 | accepted | — | — |
| 0.05 | D | HS-R0.05 3455 | 315 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.6 | accepted | — | — |
| 0.05 | D | HS-R0.05 3832 | 315 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.5 | accepted | — | — |
| 0.05 | D | HS-R0.05 3868 | 319 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.6 | accepted | — | — |
| 0.05 | D | R39-R0.05 S 217 | 330 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.6 | accepted | — | — |
| 0.05 | D | R39-R0.05 S 1139 | 330 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 0.6 | accepted | — | — |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=1.05 s=+1 t_c=3.05 | 19 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 8.35e-14 | — |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=1.5 s=+1 t_c=3.05 | 18 | UNB_TRIAL|CLOSE|SURF | mixed | mixed | 2.0 | accepted | — | — |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 0 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 181.6 | accepted | 1.09e-15 | 2.75e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 1 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 164.9 | accepted | 3.44e-15 | 1.71e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 2 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 148.6 | accepted | 1.09e-15 | 4.67e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 3 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 132.8 | accepted | 2.12e-15 | 4.16e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 4 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 117.7 | accepted | 1.29e-15 | 4.59e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 5 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 103.3 | accepted | 1.47e-15 | 4.75e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 6 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 89.9 | accepted | 1.10e-15 | 5.36e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 7 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 77.4 | accepted | 1.75e-15 | 6.75e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 8 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 66.1 | accepted | 1.62e-15 | 7.11e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 9 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 56.0 | accepted | 1.05e-15 | 6.69e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 10 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 47.1 | accepted | 9.93e-16 | 7.12e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 11 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 39.3 | accepted | 1.73e-15 | 8.60e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 12 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 32.7 | accepted | 1.83e-15 | 9.10e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 13 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 27.0 | accepted | 3.46e-15 | 1.11e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 14 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 21.9 | accepted | 8.63e-15 | 1.44e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 15 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 17.1 | accepted | 1.24e-14 | 1.85e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 16 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 12.4 | accepted | 9.16e-15 | 2.01e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 17 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 7.5 | accepted | 4.68e-13 | 4.73e-13 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 | 18 | UNB_START|UNB_TRIAL|REFUSED|SURF | non-encounter | non-encounter | 2.5 | accepted | — | — |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 0 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 186.7 | accepted | 7.26e-16 | 7.65e-16 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 1 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 170.2 | accepted | 1.14e-15 | 1.81e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 2 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 153.9 | accepted | 2.46e-15 | 2.55e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 3 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 138.1 | accepted | 1.95e-15 | 3.88e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 4 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 122.9 | accepted | 5.00e-16 | 5.20e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 5 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 108.4 | accepted | 3.00e-15 | 7.56e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 6 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 94.7 | accepted | 1.25e-15 | 8.43e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 7 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 82.0 | accepted | 1.94e-15 | 8.31e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 8 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 70.4 | accepted | 1.09e-15 | 9.73e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 9 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 59.9 | accepted | 9.28e-16 | 8.96e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 10 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 50.6 | accepted | 1.42e-15 | 9.88e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 11 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 42.4 | accepted | 8.93e-16 | 9.63e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 12 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 35.4 | accepted | 1.28e-15 | 1.02e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 13 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 29.4 | accepted | 2.52e-15 | 1.25e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 14 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 24.1 | accepted | 4.59e-15 | 1.52e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 15 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 19.3 | accepted | 1.46e-14 | 2.10e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 16 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 14.6 | accepted | 1.06e-14 | 2.04e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 17 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 9.9 | accepted | 4.90e-14 | 6.17e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 | 18 | UNB_START|UNB_TRIAL|REFUSED|SURF | non-encounter | non-encounter | 5.0 | accepted | — | — |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 0 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 191.9 | accepted | 4.14e-15 | 1.16e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 1 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 175.5 | accepted | 2.57e-15 | 3.78e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 2 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 159.3 | accepted | 1.62e-15 | 4.90e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 3 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 143.4 | accepted | 1.34e-15 | 4.18e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 4 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 128.1 | accepted | 1.51e-15 | 4.65e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 5 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 113.5 | accepted | 1.02e-15 | 6.70e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 6 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 99.7 | accepted | 2.84e-15 | 8.10e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 7 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 86.7 | accepted | 1.76e-15 | 9.40e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 8 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 74.8 | accepted | 9.29e-16 | 1.04e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 9 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 63.9 | accepted | 1.13e-15 | 1.10e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 10 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 54.2 | accepted | 3.96e-16 | 1.21e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 11 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 45.7 | accepted | 1.16e-15 | 1.43e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 12 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 38.3 | accepted | 1.30e-15 | 1.69e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 13 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 31.9 | accepted | 1.66e-15 | 1.99e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 14 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 26.4 | accepted | 2.72e-15 | 2.39e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 15 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 21.4 | accepted | 7.26e-15 | 2.62e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 16 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 16.8 | accepted | 1.25e-14 | 2.55e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 17 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 12.1 | accepted | 8.91e-15 | 2.51e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 18 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 7.4 | accepted | 5.15e-13 | 5.07e-13 |
| 0.05 | D | HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 | 19 | UNB_START|UNB_TRIAL|REFUSED|SURF | non-encounter | non-encounter | 2.5 | accepted | — | — |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=1.05 s=+1 t_c=3.05 | 19 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 8.34e-14 | — |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=1.05 s=-1 t_c=3.05 | 19 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 8.80e-14 | — |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=1.5 s=+1 t_c=3.05 | 18 | UNB_TRIAL|CLOSE | mixed | mixed | 2.0 | accepted | 5.77e-11 | — |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=1.5 s=+1 t_c=3.05 | 19 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 6.39e-14 | — |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 0 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 180.9 | accepted | 3.25e-15 | 1.59e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 1 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 164.3 | accepted | 1.61e-15 | 3.61e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 2 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 148.0 | accepted | 1.08e-15 | 4.20e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 3 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 132.3 | accepted | 9.37e-16 | 5.00e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 4 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 117.2 | accepted | 1.90e-15 | 4.85e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 5 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 102.9 | accepted | 3.59e-15 | 7.14e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 6 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 89.5 | accepted | 1.85e-15 | 8.16e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 7 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 77.1 | accepted | 1.38e-15 | 1.15e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 8 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 65.8 | accepted | 3.99e-16 | 1.24e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 9 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 55.7 | accepted | 9.67e-16 | 1.44e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 10 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 46.8 | accepted | 6.46e-16 | 1.60e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 11 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 39.1 | accepted | 1.28e-15 | 1.87e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 12 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 32.5 | accepted | 1.74e-15 | 2.23e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 13 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 26.8 | accepted | 3.27e-15 | 2.48e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 14 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 21.8 | accepted | 8.51e-15 | 2.87e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 15 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 17.0 | accepted | 1.24e-14 | 2.85e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 16 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 12.3 | accepted | 9.14e-15 | 3.00e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 17 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 7.5 | accepted | 4.71e-13 | 4.56e-13 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3 | 18 | UNB_START|UNB_TRIAL|REFUSED|SURF | non-encounter | non-encounter | 2.5 | accepted | — | — |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 0 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 186.1 | accepted | 1.72e-15 | 2.60e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 1 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 169.5 | accepted | 1.12e-15 | 1.95e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 2 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 153.3 | accepted | 1.94e-15 | 2.04e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 3 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 137.6 | accepted | 7.33e-16 | 3.87e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 4 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 122.4 | accepted | 1.91e-15 | 4.82e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 5 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 107.9 | accepted | 2.36e-15 | 6.95e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 6 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 94.3 | accepted | 1.68e-15 | 4.85e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 7 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 81.7 | accepted | 2.12e-15 | 6.84e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 8 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 70.1 | accepted | 1.28e-15 | 8.24e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 9 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 59.6 | accepted | 1.43e-15 | 7.83e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 10 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 50.3 | accepted | 1.34e-15 | 8.73e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 11 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 42.2 | accepted | 9.92e-16 | 8.25e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 12 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 35.2 | accepted | 1.37e-15 | 9.01e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 13 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 29.2 | accepted | 2.54e-15 | 1.08e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 14 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 24.0 | accepted | 4.28e-15 | 1.39e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 15 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 19.2 | accepted | 1.47e-14 | 1.85e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 16 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 14.5 | accepted | 1.08e-14 | 2.52e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 17 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 9.8 | accepted | 4.96e-14 | 6.04e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.05 | 18 | UNB_START|UNB_TRIAL|REFUSED|SURF | non-encounter | non-encounter | 5.0 | accepted | — | — |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 0 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 191.2 | accepted | 2.48e-15 | 2.82e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 1 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 174.8 | accepted | 1.64e-15 | 3.08e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 2 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 158.7 | accepted | 1.58e-15 | 4.59e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 3 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 142.9 | accepted | 1.15e-15 | 5.70e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 4 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 127.6 | accepted | 3.04e-15 | 7.45e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 5 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 113.0 | accepted | 1.48e-15 | 7.56e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 6 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 99.2 | accepted | 4.23e-15 | 8.77e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 7 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 86.3 | accepted | 8.72e-16 | 9.90e-15 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 8 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 74.4 | accepted | 2.16e-15 | 1.26e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 9 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 63.6 | accepted | 8.48e-16 | 1.53e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 10 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 54.0 | accepted | 1.12e-15 | 1.70e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 11 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 45.5 | accepted | 5.43e-16 | 1.87e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 12 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 38.1 | accepted | 2.05e-15 | 2.21e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 13 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 31.8 | accepted | 1.90e-15 | 2.33e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 14 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 26.3 | accepted | 3.01e-15 | 2.77e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 15 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 21.3 | accepted | 7.19e-15 | 3.28e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 16 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 16.7 | accepted | 1.26e-14 | 3.19e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 17 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 12.1 | accepted | 8.79e-15 | 3.13e-14 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 18 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 7.3 | accepted | 5.18e-13 | 5.05e-13 |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=+1 t_c=3.1 | 19 | UNB_START|UNB_TRIAL|REFUSED|SURF | non-encounter | non-encounter | 2.5 | accepted | — | — |
| 0.05 | D | HD-dev-R0.05 graze-in-4 κ=3 s=-1 t_c=3.05 | 19 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 2.93e-13 | — |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=1.05 s=+1 t_c=3.05 | 19 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 8.37e-14 | 1.06e-3 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=1.05 s=-1 t_c=3.05 | 19 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 8.54e-14 | 7.02e-5 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=1.5 s=+1 t_c=3.05 | 18 | UNB_TRIAL|CLOSE | mixed | mixed | 2.0 | accepted | 5.74e-11 | 1.46e-4 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=1.5 s=+1 t_c=3.05 | 19 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 6.48e-14 | 3.74e-5 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 0 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 180.9 | accepted | 2.33e-15 | 1.78e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 1 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 164.3 | accepted | 1.38e-15 | 1.77e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 2 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 148.0 | accepted | 9.28e-16 | 2.04e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 3 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 132.3 | accepted | 1.52e-15 | 2.08e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 4 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 117.2 | accepted | 6.68e-16 | 2.45e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 5 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 102.9 | accepted | 1.78e-15 | 5.46e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 6 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 89.5 | accepted | 5.69e-16 | 6.13e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 7 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 77.1 | accepted | 1.05e-15 | 5.57e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 8 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 65.8 | accepted | 9.97e-16 | 5.87e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 9 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 55.7 | accepted | 1.45e-15 | 6.93e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 10 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 46.8 | accepted | 1.26e-15 | 7.01e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 11 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 39.1 | accepted | 1.61e-15 | 7.04e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 12 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 32.5 | accepted | 1.66e-15 | 7.81e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 13 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 26.8 | accepted | 3.76e-15 | 1.10e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 14 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 21.7 | accepted | 8.40e-15 | 1.51e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 15 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 17.0 | accepted | 1.25e-14 | 2.00e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 16 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 12.3 | accepted | 9.19e-15 | 2.76e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 17 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 7.5 | accepted | 4.71e-13 | 4.82e-13 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 18 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 2.5 | accepted | 1.78e-13 | 2.41e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 19 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 2.5 | accepted | 9.56e-15 | 2.56e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 20 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 7.5 | accepted | 4.10e-15 | 2.79e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 21 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 12.3 | accepted | 5.70e-15 | 3.04e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 22 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 17.0 | accepted | 7.85e-15 | 3.28e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 23 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 21.7 | accepted | 4.53e-15 | 3.48e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 24 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 26.8 | accepted | 2.31e-15 | 3.65e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 25 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 32.5 | accepted | 1.51e-15 | 3.78e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 26 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 39.1 | accepted | 6.98e-16 | 3.89e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 27 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 46.8 | accepted | 7.99e-16 | 3.97e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 28 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 55.7 | accepted | 0.00e0 | 4.04e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 29 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 65.8 | accepted | 0.00e0 | 4.10e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 30 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 77.1 | accepted | 0.00e0 | 4.15e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 31 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 89.5 | accepted | 0.00e0 | 4.19e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 32 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 102.9 | accepted | 1.02e-15 | 4.22e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 33 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 117.2 | accepted | 1.40e-15 | 4.25e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 34 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 132.3 | accepted | 3.29e-16 | 4.28e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 35 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 148.0 | accepted | 1.54e-15 | 4.30e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 | 36 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 164.3 | accepted | 1.12e-15 | 4.32e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 0 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 186.0 | accepted | 1.27e-15 | 3.20e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 1 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 169.5 | accepted | 1.51e-15 | 3.67e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 2 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 153.3 | accepted | 3.60e-15 | 7.15e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 3 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 137.6 | accepted | 1.80e-15 | 5.17e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 4 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 122.4 | accepted | 3.43e-15 | 5.74e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 5 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 107.9 | accepted | 1.08e-15 | 7.66e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 6 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 94.3 | accepted | 1.07e-15 | 8.33e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 7 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 81.6 | accepted | 1.36e-15 | 1.02e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 8 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 70.0 | accepted | 4.04e-16 | 1.23e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 9 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 59.6 | accepted | 8.08e-16 | 1.20e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 10 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 50.3 | accepted | 1.55e-15 | 1.27e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 11 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 42.2 | accepted | 7.34e-16 | 1.41e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 12 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 35.2 | accepted | 1.35e-15 | 1.49e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 13 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 29.2 | accepted | 2.58e-15 | 1.66e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 14 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 24.0 | accepted | 4.50e-15 | 1.93e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 15 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 19.2 | accepted | 1.44e-14 | 2.40e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 16 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 14.5 | accepted | 1.07e-14 | 2.75e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 17 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 9.8 | accepted | 4.96e-14 | 7.54e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 18 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 5.0 | accepted | 6.46e-12 | 5.90e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 19 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 1.05e-13 | 6.68e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 20 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 5.0 | accepted | 4.48e-15 | 6.72e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 21 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 9.8 | accepted | 5.12e-15 | 7.02e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 22 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 14.5 | accepted | 6.35e-15 | 7.68e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 23 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 19.2 | accepted | 8.70e-15 | 8.68e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 24 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 24.0 | accepted | 2.38e-15 | 9.87e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 25 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 29.2 | accepted | 1.49e-15 | 1.12e-11 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 26 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 35.2 | accepted | 1.11e-15 | 1.25e-11 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 27 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 42.2 | accepted | 4.38e-16 | 1.38e-11 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 28 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 50.3 | accepted | 1.62e-15 | 1.50e-11 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 29 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 59.6 | accepted | 0.00e0 | 1.62e-11 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 30 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 70.0 | accepted | 0.00e0 | 1.73e-11 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 31 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 81.6 | accepted | 0.00e0 | 1.84e-11 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 32 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 94.3 | accepted | 2.41e-15 | 1.94e-11 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 33 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 107.9 | accepted | 2.30e-15 | 2.04e-11 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 34 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 122.4 | accepted | 6.83e-16 | 2.13e-11 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 35 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 137.6 | accepted | 7.53e-16 | 2.22e-11 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 36 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 153.3 | accepted | 2.19e-15 | 2.31e-11 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.05 | 37 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 169.5 | accepted | 1.10e-15 | 2.39e-11 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 0 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 191.2 | accepted | 1.46e-15 | 4.06e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 1 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 174.8 | accepted | 1.52e-15 | 5.70e-15 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 2 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 158.6 | accepted | 2.15e-15 | 1.02e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 3 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 142.9 | accepted | 1.63e-15 | 1.04e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 4 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 127.6 | accepted | 2.57e-15 | 1.25e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 5 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 113.0 | accepted | 1.20e-15 | 1.50e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 6 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 99.2 | accepted | 3.08e-15 | 1.65e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 7 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 86.3 | accepted | 6.64e-16 | 1.74e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 8 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 74.4 | accepted | 3.23e-16 | 2.03e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 9 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 63.6 | accepted | 1.11e-15 | 2.35e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 10 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 53.9 | accepted | 1.36e-15 | 2.64e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 11 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 45.5 | accepted | 5.27e-16 | 3.08e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 12 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 38.1 | accepted | 9.69e-16 | 3.65e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 13 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 31.8 | accepted | 1.79e-15 | 4.34e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 14 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 26.3 | accepted | 2.86e-15 | 5.41e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 15 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 21.3 | accepted | 6.88e-15 | 6.17e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 16 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 16.7 | accepted | 1.24e-14 | 6.54e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 17 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 12.1 | accepted | 8.76e-15 | 7.26e-14 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 18 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 7.3 | accepted | 5.18e-13 | 4.77e-13 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 19 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 2.5 | accepted | 1.48e-13 | 4.44e-13 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 20 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 2.5 | accepted | 9.38e-15 | 4.67e-13 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 21 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 7.3 | accepted | 3.94e-15 | 5.09e-13 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 22 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 12.1 | accepted | 5.82e-15 | 5.66e-13 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 23 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 16.7 | accepted | 7.37e-15 | 6.21e-13 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 24 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 21.3 | accepted | 3.94e-15 | 6.76e-13 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 25 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 26.3 | accepted | 1.98e-15 | 7.28e-13 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 26 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 31.8 | accepted | 1.40e-15 | 7.73e-13 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 27 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 38.1 | accepted | 6.94e-16 | 8.16e-13 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 28 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 45.5 | accepted | 9.15e-16 | 8.53e-13 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 29 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 53.9 | accepted | 0.00e0 | 8.87e-13 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 30 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 63.6 | accepted | 0.00e0 | 9.20e-13 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 31 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 74.4 | accepted | 0.00e0 | 9.51e-13 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 32 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 86.3 | accepted | 0.00e0 | 9.78e-13 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 33 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 99.2 | accepted | 8.14e-16 | 1.00e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 34 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 113.0 | accepted | 9.30e-16 | 1.03e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 35 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 127.6 | accepted | 2.63e-16 | 1.05e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 36 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 142.9 | accepted | 2.68e-15 | 1.07e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 37 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 158.6 | accepted | 1.26e-15 | 1.08e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 | 38 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 174.8 | accepted | 1.08e-15 | 1.10e-12 |
| 0.05 | D | HD-dev-R0.05 miss-4 κ=3 s=-1 t_c=3.05 | 19 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 2.92e-13 | 3.84e-5 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=1.05 s=+1 t_c=3.05 | 19 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 8.14e-14 | 1.06e-3 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=1.05 s=-1 t_c=3.05 | 19 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 8.74e-14 | 7.01e-5 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=1.5 s=+1 t_c=3.05 | 18 | UNB_TRIAL|CLOSE | mixed | mixed | 2.0 | accepted | 5.08e-11 | 1.45e-4 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=1.5 s=+1 t_c=3.05 | 19 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 6.39e-14 | 3.73e-5 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=1.5 s=-1 t_c=3.05 | 19 | UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 9.36e-14 | 4.33e-5 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 0 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 180.2 | accepted | 8.91e-16 | 1.97e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 1 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 163.7 | accepted | 1.61e-15 | 2.34e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 2 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 147.5 | accepted | 2.34e-15 | 4.75e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 3 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 131.8 | accepted | 2.35e-15 | 6.51e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 4 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 116.7 | accepted | 1.56e-15 | 7.17e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 5 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 102.5 | accepted | 2.83e-15 | 8.38e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 6 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 89.1 | accepted | 4.68e-16 | 6.30e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 7 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 76.7 | accepted | 1.49e-15 | 9.18e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 8 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 65.5 | accepted | 3.61e-16 | 8.77e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 9 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 55.4 | accepted | 8.93e-16 | 8.31e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 10 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 46.6 | accepted | 1.00e-15 | 9.05e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 11 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 38.9 | accepted | 1.35e-15 | 9.04e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 12 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 32.4 | accepted | 2.48e-15 | 1.07e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 13 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 26.7 | accepted | 3.61e-15 | 1.35e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 14 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 21.6 | accepted | 8.23e-15 | 1.69e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 15 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 16.9 | accepted | 1.24e-14 | 1.67e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 16 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 12.2 | accepted | 8.85e-15 | 2.03e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 17 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 7.4 | accepted | 4.74e-13 | 4.89e-13 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 18 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 2.5 | accepted | 1.52e-13 | 1.24e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 19 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 2.5 | accepted | 1.01e-14 | 1.32e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 20 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 7.4 | accepted | 4.16e-15 | 1.43e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 21 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 12.2 | accepted | 5.87e-15 | 1.55e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 22 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 16.9 | accepted | 7.80e-15 | 1.67e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 23 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 21.6 | accepted | 4.53e-15 | 1.77e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 24 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 26.7 | accepted | 1.95e-15 | 1.84e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 25 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 32.4 | accepted | 1.17e-15 | 1.90e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 26 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 38.9 | accepted | 1.45e-15 | 1.94e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 27 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 46.6 | accepted | 7.81e-16 | 1.97e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 28 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 55.4 | accepted | 0.00e0 | 2.00e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 29 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 65.5 | accepted | 0.00e0 | 2.02e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 30 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 76.7 | accepted | 0.00e0 | 2.04e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 31 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 89.1 | accepted | 0.00e0 | 2.05e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 32 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 102.5 | accepted | 6.13e-16 | 2.06e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 33 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 116.7 | accepted | 7.36e-16 | 2.07e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 34 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 131.8 | accepted | 4.94e-16 | 2.08e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 35 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 147.5 | accepted | 1.23e-15 | 2.08e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 | 36 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 163.7 | accepted | 1.10e-15 | 2.09e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 0 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 185.4 | accepted | 1.70e-15 | 2.87e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 1 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 168.9 | accepted | 1.40e-15 | 4.47e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 2 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 152.7 | accepted | 1.69e-15 | 5.32e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 3 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 137.0 | accepted | 1.30e-15 | 5.58e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 4 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 121.9 | accepted | 1.71e-15 | 6.03e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 5 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 107.5 | accepted | 2.79e-15 | 7.53e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 6 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 93.9 | accepted | 1.76e-15 | 7.13e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 7 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 81.3 | accepted | 2.68e-15 | 7.92e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 8 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 69.7 | accepted | 6.07e-16 | 8.48e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 9 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 59.3 | accepted | 7.92e-16 | 1.04e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 10 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 50.1 | accepted | 9.51e-16 | 1.21e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 11 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 42.0 | accepted | 1.07e-15 | 1.26e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 12 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 35.1 | accepted | 2.16e-15 | 1.53e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 13 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 29.1 | accepted | 2.53e-15 | 1.69e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 14 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 23.9 | accepted | 4.28e-15 | 1.75e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 15 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 19.1 | accepted | 1.42e-14 | 1.93e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 16 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 14.4 | accepted | 1.09e-14 | 2.09e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 17 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 9.8 | accepted | 5.09e-14 | 4.88e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 18 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 4.9 | accepted | 5.99e-12 | 7.56e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 19 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 0.1 | accepted | 1.05e-13 | 6.34e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 20 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 4.9 | accepted | 4.44e-15 | 6.22e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 21 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 9.8 | accepted | 5.13e-15 | 6.12e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 22 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 14.4 | accepted | 6.36e-15 | 6.19e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 23 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 19.1 | accepted | 8.39e-15 | 6.52e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 24 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 23.9 | accepted | 2.51e-15 | 7.11e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 25 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 29.1 | accepted | 1.99e-15 | 7.89e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 26 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 35.1 | accepted | 6.09e-16 | 8.79e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 27 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 42.0 | accepted | 6.21e-16 | 9.75e-12 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 28 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 50.1 | accepted | 1.01e-16 | 1.07e-11 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 29 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 59.3 | accepted | 0.00e0 | 1.17e-11 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 30 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 69.7 | accepted | 0.00e0 | 1.26e-11 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 31 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 81.3 | accepted | 0.00e0 | 1.35e-11 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 32 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 93.9 | accepted | 1.62e-15 | 1.44e-11 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 33 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 107.5 | accepted | 1.64e-15 | 1.53e-11 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 34 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 121.9 | accepted | 9.37e-16 | 1.61e-11 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 35 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 137.0 | accepted | 7.26e-16 | 1.69e-11 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 36 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 152.7 | accepted | 1.56e-15 | 1.77e-11 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 | 37 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 168.9 | accepted | 1.58e-15 | 1.84e-11 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 0 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 190.5 | accepted | 1.59e-15 | 3.60e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 1 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 174.2 | accepted | 1.02e-15 | 2.01e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 2 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 158.1 | accepted | 1.75e-15 | 2.27e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 3 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 142.3 | accepted | 1.07e-15 | 3.47e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 4 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 127.1 | accepted | 9.60e-16 | 4.00e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 5 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 112.6 | accepted | 1.89e-15 | 5.46e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 6 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 98.8 | accepted | 1.55e-15 | 6.29e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 7 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 86.0 | accepted | 5.06e-15 | 7.13e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 8 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 74.1 | accepted | 9.22e-16 | 7.14e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 9 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 63.3 | accepted | 9.94e-16 | 7.51e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 10 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 53.7 | accepted | 7.02e-16 | 6.92e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 11 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 45.2 | accepted | 5.90e-16 | 7.56e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 12 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 37.9 | accepted | 1.15e-15 | 8.34e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 13 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 31.6 | accepted | 1.49e-15 | 9.65e-15 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 14 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 26.1 | accepted | 3.10e-15 | 1.28e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 15 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 21.2 | accepted | 6.99e-15 | 1.71e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 16 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 16.6 | accepted | 1.25e-14 | 1.79e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 17 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 12.0 | accepted | 8.59e-15 | 2.28e-14 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 18 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 7.3 | accepted | 5.21e-13 | 5.37e-13 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 19 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 2.5 | accepted | 1.35e-13 | 1.37e-13 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 20 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 2.5 | accepted | 1.02e-14 | 1.42e-13 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 21 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 7.3 | accepted | 4.16e-15 | 1.35e-13 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 22 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 12.0 | accepted | 5.76e-15 | 1.47e-13 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 23 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 16.6 | accepted | 7.66e-15 | 1.64e-13 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 24 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 21.2 | accepted | 4.01e-15 | 1.73e-13 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 25 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 26.1 | accepted | 1.40e-15 | 1.77e-13 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 26 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 31.6 | accepted | 8.34e-16 | 1.78e-13 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 27 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 37.9 | accepted | 1.17e-15 | 1.82e-13 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 28 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 45.2 | accepted | 3.59e-16 | 1.83e-13 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 29 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 53.7 | accepted | 0.00e0 | 1.87e-13 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 30 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 63.3 | accepted | 0.00e0 | 1.95e-13 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 31 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 74.1 | accepted | 0.00e0 | 2.11e-13 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 32 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 86.0 | accepted | 0.00e0 | 2.25e-13 |
| 0.05 | D | HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 | 33 | UNB_START|UNB_TRIAL|REFUSED | non-encounter | non-encounter | 98.8 | accepted | 7.24e-16 | 2.40e-13 |

7208 more in the JSON.

## Seams

Exact (Clopper–Pearson) intervals are descriptive; tracer-clustered bootstrap intervals are primary. A zero count is not zero risk. Million-tracer counts are a **modelled scenario**, not a measurement.

| R | Candidate | tracers | crossings | mismatches | rate | exact 95% | clustered 95% | design effect | with mismatch | magnitude median / max | impact Δa median [95%] | class flips | modelled scenario: mismatches per 10⁶ tracers | failures |
|---:|---|---:|---:|---:|---:|---|---|---:|---:|---|---|---:|---|---:|
| 0.05 | D | 3649 | 5531 | 2 | 3.62e-4 | [4.4e-5, 1.3e-3] | [0.0e0, 9.1e-4] | 1.04 | 2 | 4.71e-6 / 4.71e-6 | 1.18e-6 [6.6e-7, 1.2e-6] | 0 | 0–1979 | 0 |
| 0.05 | DG-R1 | 3649 | 5531 | 2 | 3.62e-4 | [4.4e-5, 1.3e-3] | [0.0e0, 9.1e-4] | 0.99 | 2 | 1.65e-6 / 1.65e-6 | 1.18e-6 [2.4e-7, 1.2e-6] | 0 | 0–1979 | 0 |
| 0.05 | DG-R2 | 3649 | 5531 | 0 | 0.00e0 | [0.0e0, 6.7e-4] | [0.0e0, 0.0e0] | — | 0 | — / — | — | 0 | 0–1011 | 0 |
| 0.2 | D | 3480 | 5185 | 2 | 3.86e-4 | [4.7e-5, 1.4e-3] | [0.0e0, 9.7e-4] | 1.02 | 2 | 4.71e-6 / 4.71e-6 | 1.18e-6 [6.6e-7, 1.2e-6] | 0 | 0–2075 | 0 |
| 0.2 | DG-R1 | 3480 | 5185 | 2 | 3.86e-4 | [4.7e-5, 1.4e-3] | [0.0e0, 9.7e-4] | 0.99 | 2 | 1.65e-6 / 1.65e-6 | 1.18e-6 [2.4e-7, 1.2e-6] | 0 | 0–2075 | 0 |
| 0.2 | DG-R2 | 3480 | 5185 | 0 | 0.00e0 | [0.0e0, 7.1e-4] | [0.0e0, 0.0e0] | — | 0 | — / — | — | 0 | 0–1060 | 0 |
| 0.5 | D | 3383 | 4979 | 2 | 4.02e-4 | [4.9e-5, 1.5e-3] | [0.0e0, 1.0e-3] | 0.97 | 2 | 4.71e-6 / 4.71e-6 | 1.18e-6 [6.6e-7, 1.2e-6] | 0 | 0–2134 | 0 |
| 0.5 | DG-R1 | 3383 | 4979 | 2 | 4.02e-4 | [4.9e-5, 1.5e-3] | [0.0e0, 1.0e-3] | 1.00 | 2 | 1.65e-6 / 1.65e-6 | 1.18e-6 [2.4e-7, 1.2e-6] | 0 | 0–2134 | 0 |
| 0.5 | DG-R2 | 3383 | 4979 | 0 | 0.00e0 | [0.0e0, 7.4e-4] | [0.0e0, 0.0e0] | — | 0 | — / — | — | 0 | 0–1090 | 0 |
| 1 | D | 3242 | 4684 | 1 | 2.13e-4 | [5.4e-6, 1.2e-3] | [0.0e0, 6.5e-4] | 0.97 | 1 | 1.65e-6 / 1.65e-6 | 1.18e-6 [1.2e-6, 1.2e-6] | 0 | 0–1718 | 0 |
| 1 | DG-R1 | 3242 | 4684 | 2 | 4.27e-4 | [5.2e-5, 1.5e-3] | [0.0e0, 1.1e-3] | 0.99 | 2 | 1.65e-6 / 1.65e-6 | 1.18e-6 [2.4e-7, 1.2e-6] | 0 | 0–2227 | 0 |
| 1 | DG-R2 | 3242 | 4684 | 0 | 0.00e0 | [0.0e0, 7.9e-4] | [0.0e0, 0.0e0] | — | 0 | — / — | — | 0 | 0–1137 | 0 |

## FX (diagnostic only, outside every gate)

- R = 0.05, D: failed false, attempted 375, accepted 375, rejected 0, fallback failures 0, combos {"UNB_START|UNB_TRIAL|REFUSED": [375, 0, 0]}
- R = 0.05, DG-R1: failed false, attempted 375, accepted 375, rejected 0, fallback failures 0, combos {"UNB_START|UNB_TRIAL|REFUSED": [375, 0, 0]}
- R = 0.05, DG-R2: failed false, attempted 375, accepted 375, rejected 0, fallback failures 0, combos {"UNB_START|UNB_TRIAL|REFUSED": [375, 0, 0]}
- R = 0.2, D: failed false, attempted 188, accepted 188, rejected 0, fallback failures 0, combos {"UNB_START|UNB_TRIAL|REFUSED": [187, 0, 0], "UNB_START|UNB_TRIAL|REFUSED|SURF": [1, 0, 0]}
- R = 0.2, DG-R1: failed false, attempted 188, accepted 188, rejected 0, fallback failures 0, combos {"UNB_START|UNB_TRIAL|REFUSED": [187, 0, 0], "UNB_START|UNB_TRIAL|REFUSED|SURF": [1, 0, 0]}
- R = 0.2, DG-R2: failed false, attempted 188, accepted 188, rejected 0, fallback failures 0, combos {"UNB_START|UNB_TRIAL|REFUSED": [187, 0, 0], "UNB_START|UNB_TRIAL|REFUSED|SURF": [1, 0, 0]}
- R = 0.5, D: failed false, attempted 188, accepted 188, rejected 0, fallback failures 0, combos {"UNB_START|UNB_TRIAL|REFUSED": [187, 0, 0], "UNB_START|UNB_TRIAL|REFUSED|SURF": [1, 0, 0]}
- R = 0.5, DG-R1: failed false, attempted 188, accepted 188, rejected 0, fallback failures 0, combos {"UNB_START|UNB_TRIAL|REFUSED": [187, 0, 0], "UNB_START|UNB_TRIAL|REFUSED|SURF": [1, 0, 0]}
- R = 0.5, DG-R2: failed false, attempted 188, accepted 188, rejected 0, fallback failures 0, combos {"UNB_START|UNB_TRIAL|REFUSED": [187, 0, 0], "UNB_START|UNB_TRIAL|REFUSED|SURF": [1, 0, 0]}
- R = 1, D: failed false, attempted 188, accepted 188, rejected 0, fallback failures 0, combos {"UNB_START|UNB_TRIAL|REFUSED": [187, 0, 0], "UNB_START|UNB_TRIAL|REFUSED|SURF": [1, 0, 0]}
- R = 1, DG-R1: failed false, attempted 188, accepted 188, rejected 0, fallback failures 0, combos {"UNB_START|UNB_TRIAL|REFUSED": [187, 0, 0], "UNB_START|UNB_TRIAL|REFUSED|SURF": [1, 0, 0]}
- R = 1, DG-R2: failed false, attempted 188, accepted 188, rejected 0, fallback failures 0, combos {"UNB_START|UNB_TRIAL|REFUSED": [187, 0, 0], "UNB_START|UNB_TRIAL|REFUSED|SURF": [1, 0, 0]}
