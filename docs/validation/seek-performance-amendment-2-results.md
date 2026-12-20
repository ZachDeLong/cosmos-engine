# EXP-047 Amendment 2 · Results (development, exploratory)

20 December 2026, branch `claude/m4a-seek`. Amendment: [seek-performance-amendment-2.md](seek-performance-amendment-2.md). It was committed in 0a0fe39 and moved verbatim in 6510ce5, before any measurement below. The Stage 1 record is unchanged ([seek-performance-stage1.md](seek-performance-stage1.md)): F failed the registered standalone non-regression rule, and C remains unselected.

**Every number below is from development inputs and is exploratory.** Confirmation is Stage 2.

**Decision under the amendment's fixed rule: EXT (A′+A+B+D+F) qualifies and is the configuration to freeze for Stage 2.** The confirmation freeze itself waits for Zach.

## Runs

| Item | Detail |
|---|---|
| Build | 668b248, clean tree, release binaries built there |
| Configurations | CTRL = A′+A+B+D, BF = B+F, EXT = A′+A+B+D+F |
| How candidates combine | When F is on, its step budget governs the frame, so A's dispatch cap is inactive in EXT (switched on, without effect). With A′ and F, fused dispatches share one ephemeris window per group. With D and F, only the frame's last fused dispatch draws. |
| Verification | `seek-verify --twins` on the six development records |
| Timing | `scripts/exp047-stage1.ps1 -Configs 'A2+A+B+D;B+F;A2+A+B+D+F'` |
| Scoring | `scripts/exp047_amend2_select.py`, committed with the amendment. The incumbent baseline is the Stage 1 run, unchanged. |
| Outputs | `research/archive/EXP-047/amendment-2/` |

## Verification

All three configurations pass. Each covers 18 runs and 5,042 captures with zero mismatches. Every live digest matched, and every detection-power check fired.

| Config | V2 cancels | Backward seeks (all by tick-0 restore, 0 rebuilds) |
|---|---|---|
| CTRL | 564 | 1,599 |
| BF | 231 | 1,728 |
| EXT | 231 | 1,728 |

V6 and V8 (`replay_modes`, including the A′+D+F mode) pass at 668b248.

## Development timing

Each configuration ran 3 trials per workload. Values are medians over trials. H is the historical frame estimator, G the aligned one.

| Config | Scale | Seek workload | K1–K6 (H) | K1 under G | p95 H / G (ms) | Worst G frame (ms) | Frames > 100 ms | Replay rate (periods/s) |
|---|---|---|---|---|---|---|---|---|
| CTRL | 10k | seek-long | pass | pass | 6.2 / 6.3 | 9 | 0 | 2,182 |
| | 100k | seek-long | pass | pass | 6.9 / 6.9 | 8 | 0 | 1,657 |
| | 1M | seek | **pass (K2 64.9)** | pass | 25.8 / 25.8 | 27 | 0 | 64.9 |
| | 1M | seek-long | **pass (K2 65.1)** | pass | 25.7 / 25.7 | 38 | 0 | 65.1 |
| BF | 10k | seek-long | pass | pass | 10.8 / 11.0 | 12 | 0 | 15,529 |
| | 100k | seek-long | pass | pass | 27.0 / 27.0 | 28 | 0 | 4,229 |
| | 1M | seek | pass | **pass** | 26.0 / 26.3 | 28 | 0 | 440 |
| | 1M | seek-long | pass | pass | 28.4 / 28.4 | 30 | 0 | 427 |
| EXT | 10k | seek-long | pass | pass | 10.9 / 11.2 | 12 | 0 | 15,390 |
| | 100k | seek-long | pass | pass | 27.8 / 27.8 | 30 | 0 | 4,115 |
| | 1M | seek | pass | pass | 26.6 / 26.9 | 29 | 0 | 430 |
| | 1M | seek-long | pass | pass | 29.0 / 29.1 | 31 | 0 | 419 |

Seek-cold matches seek-long in every configuration, since none of them keeps keyframes. Full tables are in `selection.json`.

**1M smoke** (playback and compare2), worst-trial p95 rise over the incumbent:
- CTRL: +0.04 / +0.16 ms
- BF: +0.04 / +0.19 ms
- EXT: +0.04 / +0.19 ms

All are within the 1 ms limit.

**Memory.** B's tick-0 snapshot is 84 MB per ring, within its limit, and no other persistent allocation is made. Per-process dedicated GPU memory at 1M was 426–441 MiB in all three configurations, against 416–438 MiB for the incumbent.

## The amendment's fixed rule

| Check | Result |
|---|---|
| BF: B removes F's aligned K1 failure | **Established.** K1 passes under H and G in every seek-family trial at every scale where the incumbent passed. The 1M seek workload's G p95 is 26.3 ms, against 170 ms for F alone. |
| CTRL qualifies | **Yes.** V passes. No K criterion is lost against the incumbent, K1 under G included. Smoke rises are under 1 ms. Memory is within limits. |
| EXT: full V battery | pass |
| EXT: rule 2 against the incumbent | pass (no K lost; smoke under 1 ms) |
| EXT: no K criterion lost that CTRL passes | pass (none lost) |
| EXT: memory within the unchanged limits | pass |
| EXT: F's throughput against the matched control | **pass.** The pooled 1M cold replay rate is 65.1 for CTRL and 419.3 for EXT, an 544% rise against the 25% required. |
| **Decision** | **EXT (A′+A+B+D+F) is frozen for Stage 2** |

## Observations, beyond the rule

1. **CTRL alone also clears K2 at 1M in development, at 65 periods/s.** This contradicts prediction 4 ("only F clears K2 at 1M") on these data. The cause is the combination: A's cap admits about 34 one-step batches per frame instead of 12, A′ trims host cost, and D trims memory traffic.
   - The margin is small: 65 against 60.
   - The K1 margin at 1M shrinks to 25.8 ms against 33.3.
   - Stage 1's single-candidate data could not show this, and the selection rules did not depend on it.
2. **EXT's K1 margins are about 4–6 ms.** EXT, like BF, runs near 27–29 ms aligned p95 at 100k and 1M on the 10-minute record, against 33.3 ms. That is F's 14 ms frame budget plus rendering and presentation.
   - No aligned seek frame in any EXT trial exceeded 31 ms.
   - These margins are what Stage 2's confirmation will test. The F budget constants are frozen as calibrated in Stage 1 and are not tuned here.
3. **In EXT, A contributes nothing**, because F's budget governs. Its code path is switched on but inactive, and the report and freeze manifest say so.

## Inputs and their independence, for the freeze

**Reused Milestone 3 regression inputs** are the three archived records in `research/archive/EXP-045/inputs/`. Milestone 3 already used them. At 1M, the Stage 0 development record replays to the same end state as the archived record, so 1M development timing on the 60 s record is not independent of them. They test regression against Milestone 3, not independent confirmation.

**Independent confirmation inputs** are three new 10-minute records, generated blind after the freeze commit F1, with their receipt committed in F2 before any confirmatory trial. Seek-long, seek-cold and seek-evict run on them.
