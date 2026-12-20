# EXP-047 selection (frozen at F1)

The protocol's freeze step 1 names this directory for the selection implementation, its Stage 1 inputs and its verdicts. The outputs stay where they were archived; they are sealed evidence and are not copied. Each file below is pinned by Git blob SHA in `research/archive/EXP-047/freeze.json`.

| Role | Path |
|---|---|
| Stage 1 selection script | `scripts/exp047_stage1_select.py` |
| Stage 1 inputs (analyzer output per configuration) | `research/archive/EXP-047/stage1/timing/<config>/{seek,smoke}/results.json` |
| Stage 1 verdicts | `research/archive/EXP-047/stage1/selection.json` |
| Amendment 2 selection script | `scripts/exp047_amend2_select.py` |
| Amendment 2 inputs | `research/archive/EXP-047/amendment-2/timing/<config>/{seek,smoke}/results.json`, with the Stage 1 incumbent `stage1/timing/none/` |
| Amendment 2 verdict | `research/archive/EXP-047/amendment-2/selection.json` (decision `A2+A+B+D+F`) |
| Stage 2 decision script | `scripts/exp047_stage2_decide.py` |
| Scoring configuration | `research/archive/EXP-047/config/scoring.json` |

**Verdicts.**
- Stage 1: A′, A, B and D selected. F not selected: alone, it lost K1 under the aligned estimator G in the 1M seek workload. C not selected (rule 1 not evaluable when paired by target). Both stand.
- Amendment 2: CTRL (A′+A+B+D) qualifies, and B+F shows that B removes F's aligned K1 failure. EXT (A′+A+B+D+F) qualifies under the fixed rule, so EXT is the release candidate.

The development inputs (`stage0/dev-inputs/`, `stage1/dev-long/`) decide no Stage 2 verdict.
