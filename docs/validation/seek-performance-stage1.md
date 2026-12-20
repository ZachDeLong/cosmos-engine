# EXP-047 Stage 1 · Candidates alone (development, exploratory)

19 December 2026, branch `claude/m4a-seek`. Protocol: [seek-performance-protocol.md](seek-performance-protocol.md) (9fb02ea); Stage 0: [seek-performance-stage0.md](seek-performance-stage0.md). **Every number here is from development inputs and is exploratory.** The selection follows the protocol's fixed rules; nothing here is a confirmatory verdict.

## Implementations (commits b1263f6, 1d481af, 3047f34, 4c50484)

| ID | What was built | Where |
|---|---|---|
| A′ | `RingSim::advance_batches` with `shared_window`: one ephemeris window per group of consecutive batches (no edit inside), uploaded once and indexed by `mbase`; the frozen `wh_polar` kernel per batch. No buffer is reused: each group gets a fresh pool allocation. | `cosmos-gpu/src/ring.rs` |
| A | `Player::seek_frame_capped` / `Session::seek_toward_capped`: at most `cap` batches per frame instead of the 31 step-equivalent per-batch charge; `cap = ⌊16 ms / (rings · max(35 µs, 467 µs · N/10⁶))⌋` from the Stage 0 cost model. | `cosmos-core`, `ring_session.rs` |
| B | `RingSim::snapshot`/`restore` (word copies of state, diagnostics, encounter minimum, drawable outputs, and the CPU fields), a tick-0 snapshot per ring at open, `Session::rewind` on backward seeks (primary and twins); no zero-step dispatch on restore. | `ring.rs`, `ring_session.rs`, `session.rs`, viewer `sim.rs`, `compare.rs` |
| C | `KeyframeCache` per ring: capture at frame ends of seeks when no keyframe lies within 10 moon periods (and, at ≥ 1M, none in the last 2 s), with a 64-bit GPU checksum; restore checks the stored copy and the restored buffers against it; LRU under a 512 MiB cap shared by the open rings, tick 0 pinned; restores only to a tick every open ring holds (lockstep); a failed check discards the keyframe and forces tick 0. | `ring_session.rs`, viewer |
| D | `wh_polar_replay` with `draw = false` except on the frame's last dispatch; one batch per dispatch. | `cosmos-gpu/src/replay_kernel.rs` |
| F | `wh_polar_replay` over a list of consecutive batches (≤ 1,024 steps, split at edits; a batch over 1,024 steps or one reaching a multiple of 2³² goes through the incumbent `advance`); per-frame step budget `⌊14 ms / (rings · max(1.4 µs, 58 µs · N/10⁶))⌋ ≤ 4096` from the Stage 1 calibration below. | `replay_kernel.rs`, `ring.rs`, `ring_session.rs` |

Live runs and normal-speed playback are untouched: only `Session::seek_toward_capped` (seeks) and `Session::rewind` use the candidates, and with no candidate the grouped path calls `advance` once per batch exactly as before (unit test `capped_grouped_seek_equals_weighted_seek`).

## Development inputs

- Stage 0's three 60 s edited records (`research/archive/EXP-047/stage0/dev-inputs/`).
- Three 10-minute edited records at 1 period/s, made by the viewer built at 3c9fccd (copied before any Stage 1 edit), archived in `research/archive/EXP-047/stage1/dev-long/` with their live end digests (`live-digests.json`). The `git_commit`/`git_dirty` fields in those trial files describe the checkout when each recording finished, not the binary. 23,536 steps each; nearly every batch is one step.
- Synthetic schedules in `crates/cosmos-gpu/tests/replay_modes.rs` (V6).

## Calibration (headless, `seek-stage0 calibrate`)

Wall time for one frame of K one-step recorded batches, issued and synced, median of 9 (`research/archive/EXP-047/stage1/calibrate.json`). Selected rows:

| N | K | incumbent | A′ | D | F | F+D |
|---|---|---|---|---|---|---|
| 10k | 512 | 17.9 ms | 5.0 ms | 23.3 ms | 0.8 ms | 0.8 ms |
| 10k | 4096 | 172 ms | 45 ms | 197 ms | 5.3 ms | 5.6 ms |
| 100k | 512 | 25.5 ms | 8.7 ms | 18.4 ms | 2.9 ms | 3.2 ms |
| 100k | 4096 | 181 ms | 66 ms | 175 ms | 25.4 ms | 26.5 ms |
| 1M | 256 | 121 ms (54 periods/s) | 128 ms | 102 ms (64/s) | 14.9 ms (437/s) | 14.8 ms |
| 1M | 512 | 241 ms | 228 ms | 202 ms (65/s) | 27.7 ms (471/s) | 30.4 ms |

- A′ removes most of the host cost per dispatch at 10k and 100k (about 3.6× and 2.9×) and nothing at 1M, where the memory pass dominates.
- D alone is slower than the incumbent at 10k (an extra upload of batch ends per dispatch and the replay kernel's launch) and about 20% faster at 1M, as Stage 0 predicted; its headless ceiling at 1M is about 65 periods/s.
- F replays about 450 periods/s at 1M (about 55 µs per step) and about 19,000 at 10k. Combining D or A′ with F adds nothing measurable.
- F's frame budget was set from these: 14 ms ÷ max(1.4 µs, 58 µs·N/10⁶) per step, at most 4,096 steps (10k: 4,096; 100k: 2,413; 1M: 241).

## Verification battery

`cosmos-bench seek-verify --twins` on all six development records (60 s and 10-minute, at 10k, 100k and 1M), each with the primary and both twins (18 runs per candidate), at 4c50484; V6 and V8 in `cargo test -p cosmos-gpu --test replay_modes` (`COSMOS_REQUIRE_GPU=1`). Outputs: `research/archive/EXP-047/stage1/verify/`.

| Candidate | V1–V3 (18 runs, 5,042 captures) | V2 cancels | Backward seeks | V5 | V6 | V8 |
|---|---|---|---|---|---|---|
| A′ | **pass**, 0 mismatches, 6/6 live digests | 537 | 1,605 rebuilds | – | pass | negative control shows no hazard (see below) |
| A | **pass** | 564 | 1,599 rebuilds | – | – | – |
| B | **pass** | 537 | 1,605 tick-0 restores, 0 rebuilds | – | – | – |
| D | **pass** | 537 | 1,605 rebuilds | – | pass | – |
| F | **pass** | 231 (none at 10k/60 s: every seek lands in one frame) | 1,728 rebuilds | – | pass, including the 2³² wrap path and a NaN-filled tracer | – |
| C | **pass** | 358 | 2,106 keyframe restores, 592 tick-0 restores | 452 single-bit corruptions injected, **452 detected**, 105 forced resets, every landing exact; 213 invalidations; peak 481 MiB | – | – |
| C, cap of 2 keyframes per ring | **pass** | 470 | 957 keyframe restores | 15,619 evictions, every landing exact | – | – |

Every run's detection-power check (a one-bit change injected into the candidate's state must be reported) fired. "Equal" covers the tracer state, diagnostics, encounter minimum, drawable outputs and the CPU fields, compared through two independent 64-bit digests per component of the raw words.

**Disclosure.** The 1M 60 s development record (made by the Stage 0 build) replays to the same end digest as the archived Milestone 3 1M record (`0xd861b03b7b395550` at tick 2,354): at 1M the live recording produced the same one-step batches and edit ticks, and the files differ only in their receipts. Development timing at 1M on the 60 s record is therefore not independent of the archived record Stage 2 will use; the 10-minute confirmation records will be.

## Development timing (exploratory)

`scripts/exp047-stage1.ps1` at 0c67af7 (clean tree; the viewer and analyzer built there; the analyzer was afterwards extended to score the new seek workloads and every run re-scored offline from the raw trials at that change): per configuration, the seek, seek-long and seek-cold workloads, 3 trials of 30 s after a 10 s warm-up at 10k, 100k and 1M (development records), and the 1M playback and compare2 smoke, 3 trials each. 1080p, AutoVsync, 360 Hz; GPU utilization below 15% before each configuration. Outputs: `research/archive/EXP-047/stage1/timing/`, `selection.json`.

Medians over the three trials of each workload; for brevity the seek-long row stands for the three seek workloads unless they differ (full table in `selection.json`). H is the historical frame estimator, G the aligned one; K1 must pass under both.

| Config | Scale | K1–K6 (H) | K1 under G | seek-frame p95 H / G (ms) | worst frame G (ms) | frames > 100 ms (3 trials, seek) | replay rate (periods/s) | 1M smoke p95 rise |
|---|---|---|---|---|---|---|---|---|
| incumbent | 10k | **K1 fails** | fails | 40.7 / 41.0 | 44 | 0 | 843 | – |
| | 100k | pass | pass | 5.2 / 5.2 (seek: 5.9 / 15.1) | 20 | 0 | 719 | – |
| | 1M | **K2 fails** | pass | 11.1 / 11.1 | 167–172 | 42 | 49.6 | – |
| A′ | 10k | pass | pass | 13.9 / 14.3 | 16 | 0 | 2,607 | +0.01 ms |
| | 1M | K2 fails | pass | 11.1 / 11.1 | 156–163 | 42 | 51.0 | |
| A | 10k | pass | pass | 15.5 / 15.6 | 19 | 0 | 823 | 0.00 ms |
| | 100k | pass | pass | 12.3 / 12.3 (seek: 15.5 / 25.8) | 27 | 0 | 797 | |
| | 1M | K2 fails | pass | 29.6 / 29.6 | 170 | 42 | 56.0 | |
| B | 10k | K1 fails | fails | 40.2 / 40.4 | 42 | 0 | 845 | +0.01 ms |
| | 1M | K2 fails | pass | 11.1 / 11.1 | **12.0–12.5** | **0** | 49.5 | |
| D | 1M | K2 fails | pass | 9.1 / 9.1 | 159–163 | 45 | **59.3** | +0.01 ms |
| F | 10k | pass | pass | 9.3 / 9.5 | 10 | 0 | 17,499 | +0.09 / +0.18 ms |
| | 100k | pass | pass | 25.7 / 26.7 | 29–34 | 0 | 4,505 | |
| | 1M | **pass (K2 450–470/s)** | **fails in seek** (G p95 170), passes in seek-long and seek-cold (26.9) | seek: 25.8 / 170 | 180–188 | 70 | **450** | |
| C | 10k | seek, seek-long pass; seek-cold K1 fails | same | seek-long 3.3 / 33.3 | 35 | 0 | 647 | +0.10 / +0.17 ms |
| | 1M | K2 fails (43/s) | pass | 12.7 / 12.7 | 15–19 | 0 | 43.1 | |

Other observations (development data):

- **F's K1-under-G failure at 1M is caused by rebuild stalls.** F alone still rebuilds the fixture on every backward seek (about 170 ms). Because F's seeks take only a few frames each, those rebuild frames exceed 5% of the seek frames in the 60 s record's seek workload, so the aligned p95 lands on them. H misses most of them (it attributes them to the following frame). This is exactly the fault B removes; it is not a fault of fused replay.
- **C at 1M on the 10-minute record:** forward seeks to the end land in 1.3–1.8 s from a keyframe against 12.1 s for the incumbent; backward seeks served from keyframes take 0.26–3.6 s. C's captures lower the cold replay rate (43 against 49.6 periods/s at 1M). Process GPU memory rises from about 416–438 MiB to 942–959 MiB at 1M (cap 512 MiB, tick 0 included).
- **A at 100k** raises the seek workload's G p95 from 15.1 to 25.8 ms (still under 33.3), because its frame budget admits more batches than the incumbent's 31-step charge.
- 1M playback and compare2 smoke p95 rose by at most 0.18 ms for every candidate (limit 1 ms).

## Selection under the fixed rules

| Candidate | V | Rule 1 (target) | Rule 2 (no K lost, smoke < 1 ms) | Rule 3 (memory) | Selected |
|---|---|---|---|---|---|
| A′ | pass | 10k p95 −66% (H) / −65% (G) ≥ 25% ✓ | ✓ | 0 B ✓ | **yes**, subject to Zach's review of the V8 ordering argument |
| A | pass | −62% / −62% ✓ | ✓ | 0 B ✓ | **yes** |
| B | pass | 1M worst backward-seek frame (G) 171.6 → 9.4 ms, −95% ✓ | ✓ | 84 MB per ring ✓ | **yes** |
| D | pass | 1M replay rate 49.6 → 59.3, +19.5% ✓ | ✓ | 0 B ✓ | **yes** |
| F | pass | 1M cold replay rate 49.6 → 450, +807% ✓ | **✗: K1 under G lost at 1M (seek workload)** | 0 B ✓ | **no** |
| C | pass | **not evaluable**: the paired metric needs incumbent backward seeks to the targets C served from keyframes, and the incumbent completed none in its 30 s windows (its only completed backward seeks go to tick 0; its one backward seek to 25% was the cancelled one) | ✓ | 504 MB ≤ 512 MiB ✓ | **no** |

Analysis corrections made after the data were seen (disclosed; both make the rules as registered, not looser):
1. The first scoring pass checked rule 2 with the analyzer's K1 (H only); the protocol requires K1 under H and G, which turned F's rule 2 from pass to fail.
2. The first scoring pass compared C's warm backward seeks with *all* incumbent backward seeks (unpaired: 349 ms against 134 ms, most incumbent ones going to tick 0); the registered intent compares the same seeks, which the incumbent's windows do not contain.

**Outcome kept as recorded.** F failed the registered standalone non-regression rule and C remains unselected; Amendment 2 (protocol, committed before any further measurement) evaluates B+F and the extended combination A′+A+B+D+F against the original combination A′+A+B+D as matched control, without changing this record.

**Consequence.** By the fixed combination rule the release candidate would be A′+A+B+D, which leaves 1M K2 near D's 59 periods/s: on these data 1M stays limited (prediction 4: only F clears K2). The combination has not been built: this is reported to Zach first because it decides the 1M outcome and rests on the two corrections above.

## A′ ordering argument (V8)

The V8 negative control (`in_place_window_negative_control`) overwrote one persistent ephemeris buffer with `client.write` between queued dispatches with distinct contents and no synchronisation of our own. It matched per-dispatch allocation bit for bit at 4,096 and 100,000 tracers, so **the test shows no hazard and its detection power is not demonstrated**. The reason is in CubeCL itself: `ScheduleTask::Write` in cubecl-wgpu 0.11.4 (`src/compute/stream.rs`, "It is important to flush before writing…") submits every encoder command queued so far before issuing `queue.write_buffer`, and wgpu applies a queued write before the commands of the next submission only. A write can therefore never overtake a dispatch issued before it. A′ as built does not even rely on this: it never writes into a buffer a queued dispatch reads; each group's window is a new allocation from CubeCL's pool, which hands memory back only when its handles are dropped and the work using it is complete. Per the protocol, **A′ needs this argument reviewed by Zach before it can be selected.**

**Review (19 December 2026, Amendment 2):** Zach reviewed and accepted this argument for the pinned implementation. The fresh-per-group allocation is recorded as a deviation from the protocol's proposed persistent, region-partitioned design, and the V8 detection-power caveat stands.

## Deviations and interpretations

1. Selection-rule metrics pool the seek, seek-long and seek-cold trials at the named scale (the protocol names no workload for A, A′, B, D and F); C uses seek-long as its rule states.
2. `seek-verify` adds, beyond the protocol, a descending pass of every fourth V1 landing (backward seeks through B's restore or a rebuild) and a detection-power check (a one-bit state change injected into the candidate must be reported).
3. The F step budget and A cap are calibrated constants, as the protocol allows; they are frozen at the freeze commit.
