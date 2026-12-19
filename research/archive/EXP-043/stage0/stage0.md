# EXP-043 · Stage 0, reference qualification (generated)

Run on c0b8f7c9a811fe0ba1683a668ec64f28a71e097a (8 s). Confirmation values are withheld in `blinded/conf-reference.json` (stable hash c0ad979a9de56b56); only verdicts, categories and counts are shown here.

## Integrity

| Check | Pass | Detail |
|---|---|---|
| US-R seed differs from EXP-042's and the development seed | yes | 20261219 vs 20261218 and 33 |
| HD-conf speeds and design times held out from HD-dev and EXP-042 U-D | yes | parameter-level (producer note 4) |
| No US-R initial state equals an HS-R state | yes | 0 equal |
| R39 list has 39 ids | yes | 39 |

## Populations

| Set | Population | R (r_H) | n | failed | sensitive or chaotic | Fisher BS12 | Fisher W1 | verdict | excluded HD cells |
|---|---|---:|---:|---:|---:|---:|---:|---|---|
| dev | HS-R | 0.05 | 256 | 0 | 56 | 1.000 | 1.000 | ok |  |
| dev | HR-R | 0.05 | 32 | 0 | 32 | 1.000 | 1.000 | ok |  |
| dev | R39-R | 0.05 | 39 | 0 | 1 | — | — | ok |  |
| dev | HD-dev | 0.05 | 126 | 9 | 15 | 1.000 | 1.000 | ok | deep |
| dev | FX | 0.05 | 1 | 1 | 0 | — | — | ok |  |
| dev | HS-R | 0.2 | 256 | 0 | 45 | 1.000 | 1.000 | ok |  |
| dev | HR-R | 0.2 | 32 | 0 | 32 | 1.000 | 1.000 | ok |  |
| dev | R39-R | 0.2 | 39 | 0 | 1 | — | — | ok |  |
| dev | HD-dev | 0.2 | 126 | 1 | 7 | — | — | ok |  |
| dev | FX | 0.2 | 1 | 0 | 0 | — | — | ok |  |
| dev | HS-R | 0.5 | 256 | 0 | 36 | 1.000 | 1.000 | ok |  |
| dev | HR-R | 0.5 | 32 | 0 | 32 | 1.000 | 1.000 | ok |  |
| dev | R39-R | 0.5 | 39 | 0 | 0 | — | — | ok |  |
| dev | HD-dev | 0.5 | 126 | 0 | 9 | 1.000 | 1.000 | ok |  |
| dev | FX | 0.5 | 1 | 0 | 0 | — | — | ok |  |
| dev | HS-R | 1 | 256 | 0 | 27 | 1.000 | 1.000 | ok |  |
| dev | HR-R | 1 | 32 | 0 | 32 | 1.000 | 1.000 | ok |  |
| dev | R39-R | 1 | 39 | 0 | 0 | — | — | ok |  |
| dev | HD-dev | 1 | 126 | 15 | 0 | — | — | ok | near-3 |
| dev | FX | 1 | 1 | 0 | 0 | — | — | ok |  |
| conf | US-R | 0.05 | 256 | 0 | 40 | 1.000 | 1.000 | ok |  |
| conf | HD-conf | 0.05 | 56 | 4 | 6 | — | — | ok | deep |
| conf | US-R | 0.2 | 256 | 0 | 33 | 1.000 | 1.000 | ok |  |
| conf | HD-conf | 0.2 | 56 | 0 | 0 | — | — | ok |  |
| conf | US-R | 0.5 | 256 | 0 | 30 | 1.000 | 1.000 | ok |  |
| conf | HD-conf | 0.5 | 56 | 0 | 2 | — | — | ok |  |
| conf | US-R | 1 | 256 | 0 | 24 | 1.000 | 1.000 | ok |  |
| conf | HD-conf | 1 | 56 | 5 | 0 | — | — | ok | near-3 |

**Radii kept:** [0.05, 0.2, 0.5, 1.0]

## Development fixtures that failed qualification

- HD-dev-R0.05 deep κ=1.05 s=-1 t_c=3: design error 2.96e-9
- HD-dev-R0.05 deep κ=1.05 s=-1 t_c=3.05: design error 3.90e-9
- HD-dev-R0.05 deep κ=1.05 s=-1 t_c=3.1: design error 4.31e-9
- HD-dev-R0.05 deep κ=1.5 s=-1 t_c=3: design error 8.18e-9
- HD-dev-R0.05 deep κ=1.5 s=-1 t_c=3.05: design error 4.50e-9
- HD-dev-R0.05 deep κ=1.5 s=-1 t_c=3.1: design error 5.15e-9
- HD-dev-R0.05 deep κ=3 s=-1 t_c=3: design error 6.31e-9
- HD-dev-R0.05 deep κ=3 s=-1 t_c=3.05: design error 6.29e-9
- HD-dev-R0.05 deep κ=3 s=-1 t_c=3.1: design error 8.60e-9
- FX-R0.05 C d=0.05 κ=3 s=+1: Some((29.99999996769175, -2.12306580305697e-5, 0.4909132937999302)) vs None; 0 vs 1
- HD-dev-R0.2 deep κ=3 s=-1 t_c=3.1: design error 1.23e-9
- HD-dev-R1 near-3 κ=1.05 s=+1 t_c=3: 1 vs 0
- HD-dev-R1 near-3 κ=1.05 s=+1 t_c=3.05: 1 vs 0
- HD-dev-R1 near-3 κ=1.05 s=+1 t_c=3.1: 1 vs 0
- HD-dev-R1 near-3 κ=1.05 s=-1 t_c=3: 1 vs 0
- HD-dev-R1 near-3 κ=1.05 s=-1 t_c=3.05: 1 vs 0
- HD-dev-R1 near-3 κ=1.05 s=-1 t_c=3.1: 1 vs 0
- HD-dev-R1 near-3 κ=1.5 s=+1 t_c=3: 1 vs 0
- HD-dev-R1 near-3 κ=1.5 s=+1 t_c=3.05: 1 vs 0
- HD-dev-R1 near-3 κ=1.5 s=+1 t_c=3.1: 0 vs 1
- HD-dev-R1 near-3 κ=1.5 s=-1 t_c=3: 1 vs 0; 1 vs 0
- HD-dev-R1 near-3 κ=1.5 s=-1 t_c=3.1: 1 vs 0; 1 vs 0
- HD-dev-R1 near-3 κ=3 s=+1 t_c=3: 1 vs 0; 1 vs 0
- HD-dev-R1 near-3 κ=3 s=-1 t_c=3: 1 vs 0
- HD-dev-R1 near-3 κ=3 s=-1 t_c=3.05: 0 vs 1
- HD-dev-R1 near-3 κ=3 s=-1 t_c=3.1: 0 vs 1

## Confirmation fixtures that failed qualification (categories only)

- HD-conf R=0.05 [R5]: 4
- HD-conf R=1 [event count]: 5
