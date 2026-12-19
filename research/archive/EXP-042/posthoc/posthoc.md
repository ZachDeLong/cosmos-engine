# EXP-042 post hoc: DS failures on RV1's population (exploratory, generated)

Run after Stage 1 terminated; scores nothing.

- **C d=0.05 κ=3 s=+1**
  - forward fails at step 18 t=2.8800: |ρ|=1.0715e3 r_H |w|=7.9593e-1 |r|=1.6881e1; reasons [1, 0, 0, 0]; σ halvings 42; max sweeps 100
  - A2 step 18 t=2.8800: |ρ|=1.0715e3 r_H |w|=7.9593e-1; reasons [1, 0, 0, 0], halvings 4, max N 0

## A3 without DS's failing fixtures (C d=0.05 κ=3 s=+1), post hoc

| Scheme | Fixtures | With mismatch | Matched median | Matched max | Worst matched | RV1 on matched |
|---|---:|---:|---:|---:|---|---|
| D | 448 | 1 | 1.70e-13 | 1.58e-8 | S 3200 | fail |
| DG-R2 | 448 | 0 | 1.43e-13 | 1.43e-11 | S 1872 | pass |
| DS | 448 | 0 | 1.47e-13 | 3.32e-12 | C d=0.05 κ=3 s=-1 | pass |
