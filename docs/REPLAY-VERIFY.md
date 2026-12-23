# Replay verification · Run 2

[Opus prompts](OPUS-REPLAY.md) · [Milestones](RING-MILESTONES.md) · [Replay contract](validation/architecture-review-001.md#minimum-replay-contract-to-implement) · [ADR-031](../decisions/ADR-031.json)

Run 2 connects the `cosmos-core` replay library to the viewer clock and to a headless check that runs in a fresh process. No physics, kernel, timestep, hash, GPU default or existing bound changed. The checks below reuse the existing seed-12 and seed-11 bounds as stated; they certify no new duration, population or accuracy claim.

## What was built

| Layer | Code | Role |
|---|---|---|
| Session | `crates/cosmos-core/src/session.rs` | The only path that steps or edits a run. A live run records every successful mass edit and nonzero batch it executed. `Session::open` decodes, validates, regenerates the fixture, checks hash, timestep and moon mass, then builds a backend. A refused edit or file leaves the running session and its record unchanged. A backend failure mid-step halts the session visibly. |
| GPU backend | `crates/cosmos-gpu/src/ring_session.rs` | `GpuRing` wraps the unchanged `RingSim`. On an edit it resizes the diagnostic encounter radius, as the viewer already did. That radius feeds diagnostics only. |
| CPU backend | `crates/cosmos-reference/src/replay.rs` | `CpuRing` runs the f64 Wisdom–Holman reference through the same session, as the numerical control. `preflight` walks the moon's two-body solution through every recorded edit and refuses a file whose masses could not be applied, before playback. |
| Viewer | `crates/cosmos-viewer/src/{sim,hud,main}.rs` | `Clock` turns wall time into a step budget and hands it to the session. The HUD has a run-file path, **Save**, **Open and replay** and **Restart replay**, plus a run line showing recording, replay progress (tick, next batch, carried credit), finish, or the reason a run is unrecorded. Errors appear in red. Mass edits are disabled during a replay. The closest approach is shown in simulation length units since reset. It is given in Hill radii only before any edit and with a massive moon. |
| Headless | `crates/cosmos-bench/src/replay.rs` | `cosmos-bench replay record \| check \| dump`. |
| Fresh-process test | `crates/cosmos-bench/tests/replay_fresh.rs` | Spawns separate `record` and `check` processes for every case. CPU always runs; GPU runs when present and is required with `COSMOS_REQUIRE_GPU=1`. |
| Golden file | `crates/cosmos-core/tests/fixtures/replay/seed12-edit150.cosmosrp` | The seed-12 test card written on the Mac. Decoding it elsewhere checks the byte format and the regenerated fixture hash on that platform. |

The record still stores no machine state, so a candidate `--kernel`, an over-limit tracer count and the encounter benchmark run **unrecorded**. The HUD says why, and Save is disabled.

## Cases

The expected events are written by hand in `replay.rs` (`Case::expected`) from the shared acceptance cases, not derived from the recorder.

| Case | Script (a user at the session) | Expected record |
|---|---|---|
| `edit12` | seed 12, 512 tracers: frame 150, edit 6e-5, frame 250 | advance 150, edit at 150 (1e-5 → 6e-5), advance 250, final tick 400 |
| `split11` | seed 11, 512 tracers: frames 1, 7, 13, 50, 3, 99, 1, 26, 200 | those nine advances, final tick 400 |
| `pause12` | seed 12, paused: mass 0, mass 0 (no-op), mass 1e-5, zero-step frame, frame 1, mass 0 | edits 0 and 0 at tick 0, advance 1, edit at tick 1, final tick 1 |

## What `check` verifies

The fresh process reads only the run file and the recording process's boundary samples.

**Exact**
- Decode, validation, fixture regeneration and initial hash.
- Events and final tick against the hand-written table.
- Planner actions under three presentation schedules, against the recorded events: all at once, one step per frame, and irregular budgets 0–120 including pauses.
- Seven corrupted copies refused before any backend is built: truncation, bad magic, unknown version, wrong initial hash, trailing byte, wrong final tick, and a zero advance or negative mass. A running session's record and tracer state stay unchanged, and it keeps running.
- Tracer positions and velocities bit-identical across each recorded edit boundary.

**Numerical**
- Faithful replay against the recording at every sampled boundary. CPU must match bit for bit. GPU must stay within 1e-6 absolute in position, the existing split bound used as a ceiling, and bitwise equality is reported.
- One-step frames against the boundary schedule at the final tick.
- GPU replay against the CPU f64 control at the final tick. The bound is the existing 5e-6 relative for `edit12`, used as a sanity ceiling for `pause12`, and reported only for `split11` and for `--file` runs.
- For `split11`, the regrouped single-batch control within the existing 1e-6 absolute bound.

Each run writes a JSON report with machine metadata and per-check results. The exit status is 0 if everything passes, 1 if any check fails or no GPU is available, and 2 for usage or I/O errors. Output defaults to `target/replay-verify/`, away from tracked baselines and sealed evidence.

## Windows · unattended

From the canonical checkout `$HOME\cosmos-engine`, in a desktop session (the viewer leg opens a window), when the GPU is otherwise idle:

```powershell
cd $HOME\cosmos-engine
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\replay-verify.ps1
```

The script runs every step even if an earlier one fails. It writes `target\replay-verify\replay-verify.log`, the run files and the JSON reports, then exits 0 only if all steps pass. Use `-SkipViewer` with no desktop session (for example over SSH) and `-SkipResearch` to omit the long `cargo research validate` pair. The steps, in order:

```powershell
git rev-parse HEAD; git status --short
cargo build --release --locked -p cosmos-bench -p cosmos-viewer
$env:COSMOS_REQUIRE_GPU = '1'
cargo test --release --locked -p cosmos-core
cargo test --release --locked -p cosmos-reference --lib replay
cargo test --release --locked -p cosmos-gpu --test ring --test session -- --test-threads=1
cargo test --release --locked -p cosmos-viewer
cargo test --release --locked -p cosmos-bench --test replay_fresh -- --test-threads=1

# one process records, a new process checks
target\release\cosmos-bench.exe replay record --case edit12  --backend gpu --out-dir target\replay-verify
target\release\cosmos-bench.exe replay check  --case edit12  --backend gpu --dir     target\replay-verify
target\release\cosmos-bench.exe replay record --case split11 --backend gpu --out-dir target\replay-verify
target\release\cosmos-bench.exe replay check  --case split11 --backend gpu --dir     target\replay-verify
target\release\cosmos-bench.exe replay record --case pause12 --backend gpu --out-dir target\replay-verify
target\release\cosmos-bench.exe replay check  --case pause12 --backend gpu --dir     target\replay-verify
target\release\cosmos-bench.exe replay check  --file crates\cosmos-core\tests\fixtures\replay\seed12-edit150.cosmosrp --case edit12 --backend gpu --report target\replay-verify\golden.gpu.check.json

# the viewer's own clock: save on exit, check, replay in a fresh viewer, re-save, refuse a bad file
target\release\cosmos-viewer.exe --tracers 100000 --speed 20 --frames 600 --script-edit 100:6e-5 --script-edit 250:0 --script-edit 400:1e-5 --save-on-exit target\replay-verify\viewer-live.cosmosrp
target\release\cosmos-bench.exe replay check --file target\replay-verify\viewer-live.cosmosrp --backend gpu --control --report target\replay-verify\viewer-live.gpu.check.json
target\release\cosmos-viewer.exe --replay target\replay-verify\viewer-live.cosmosrp --speed 8 --frames 3000 --save-on-exit target\replay-verify\viewer-resaved.cosmosrp
target\release\cosmos-viewer.exe --replay target\replay-verify\viewer-live.cosmosrp --speed 300 --frames 300
#   then: the live run and both replays print the same "final state digest" (FNV-1a over the
#         raw GPU tracer state bits and moon mass, one readback at exit of a --frames run)
#   and:  the SHA-256 of viewer-live and viewer-resaved must be equal (load -> write keeps every byte)
#   and:  viewer --replay on a copy with byte 67 flipped must exit with status 2

cargo research validate
cargo research validate gpu
cargo research check
```

`cosmos-viewer --replay` exits with status 1 if the replay has not finished when `--frames` runs out, if a run error occurred, or if the save failed. It exits with status 2 if the file is refused at startup.

## Mac · CPU path

The Mac has no Vulkan adapter. GPU tests skip there (`SKIP: no Vulkan GPU`), and the viewer cannot open its window. The same fresh-process check runs on the CPU backend, where replay must match bit for bit:

```sh
cd ~/cosmos-engine
cargo test --locked -p cosmos-core -p cosmos-viewer
cargo test --locked -p cosmos-reference --lib replay
cargo test --locked -p cosmos-bench --test replay_fresh
for c in edit12 split11 pause12; do
  cargo run --release --locked -p cosmos-bench -- replay record --case $c --backend cpu --out-dir target/replay-verify
  cargo run --release --locked -p cosmos-bench -- replay check  --case $c --backend cpu --dir     target/replay-verify
done
cargo run --release --locked -p cosmos-bench -- replay dump --file crates/cosmos-core/tests/fixtures/replay/seed12-edit150.cosmosrp
```

## Limits

- **Scope.** Nothing here measures accuracy beyond the two existing fixtures, performance, or cross-device determinism. The GPU numbers come only from the Windows run.
- **Fixtures.** Records describe only the standard ring with a moon (`ring_fixture`, generator version 1) and the frozen `wh_polar` kernel.
- **Format versions.** A new file in which a moon was moved, thrown or added is format 5 ([ADR-046](../decisions/ADR-046.json)): from then on its tracers take steps about the moons. Formats 3 (one moon, [ADR-038](../decisions/ADR-038.json)) and 4 (several, [ADR-040](../decisions/ADR-040.json)) are the same runs from before that, and still replay with the kernels they were made with. Format 2 is an even older version, in which close tracers are removed ([ADR-037](../decisions/ADR-037.json)); it still replays that way but is no longer recorded. All others are format 1. Older builds refuse the formats they do not know.
- **Tracer limit.** Run files hold up to 134,217,728 tracers (2²⁷), raised from 16,777,216 by [ADR-039](../decisions/ADR-039.json). Older builds refuse files above their limit.
- **Checksums.** Files saved by the viewer since v0.2.0 carry a hash of the whole file (FNV-1a, 64 bits), and a file that does not match it is refused as damaged.
  - *Formats 4 and 5* end with it and always have it, so any changed byte or missing end is found. Format 4 files saved before 22 December 2026, by builds that were never released, have none and are refused.
  - *Formats 1 and 3* have no field for it, and v0.1.0 refuses a file with anything added. So it is part of the text that names the build: ` check:` and 16 digits after the revision. v0.1.0 accepts any text there, and still reads and replays these files without testing the checksum. If the damage hits the ` check:` mark itself, the file is read like one without a checksum. A single changed byte there leaves the run as it was.
  - *Older files*, and files from `cosmos-bench replay record`, have none. They are read as before and written back unchanged. In them a corrupted receipt byte, or a corrupted mass in the last edit, still decodes as a different valid record. Seed and count corruption is caught by the state hash.
  - It finds accidents. Anyone can change a file on purpose and compute a new one.
- **Large batches.** Faithful playback never splits a recorded batch. A record made headlessly with very large batches can stall a viewer frame while one batch runs.
- **Other machines and builds.** Exact replay is tested only for the same build, graphics card and driver. The viewer compares the three with those named in the file and warns in the left panel if one differs. The viewer's build name is the git revision its source had when it was compiled, with `-dirty` after uncommitted changes. v0.1.0 did not have this: its download recorded `unknown`, or the revision of a repository it happened to be started in.
- **Event limit.** A live viewer run records one event per stepping frame, and recording stops at 16,777,216 events: about 4.8 hours at 960 fps. The run then stops stepping and edits are refused, with a visible message; save it and reset.
- **Replay ends at the record.** A finished replay stays at its final tick. Reset starts a new recorded run; continuing a loaded run is not implemented.
- **Closest-approach minimum.** The GPU kernel updates the minimum only while the moon has mass (encounter radius > 0), so the "since reset" minimum covers massive-moon steps only.
- **Script.** `scripts/replay-verify.ps1` passed in full on Windows (RTX 5060 Ti, driver 621.47, Vulkan) on 18 December 2026; see [Windows result](#windows-result--18-december-2026).
- **Viewer frame rate.** The interactive viewer presents with `AutoVsync` (about 360 fps on the test display). Different frame schedules are exercised through `--speed`, which sets the steps owed per frame, and through pauses; a capped or uneven display rate was not tested separately.

## Windows result · 18 December 2026

Independent check of f86be28 plus the viewer digest, on NVIDIA GeForce RTX 5060 Ti, Vulkan, driver 621.47. `COSMOS_REQUIRE_GPU=1` throughout, so no GPU test skipped.

| Check | Result |
|---|---|
| `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings` | pass |
| `cargo test --release --workspace` | 127 passed, 0 failed |
| `cargo research validate`, `validate gpu`, `check` | pass (85 records, 368 evidence files, A6/A8 failures preserved) |
| `edit12` GPU, fresh process | replay vs recording bitwise at ticks 150 (both sides of the edit) and 400; edit boundary bitwise; GPU vs CPU f64 at 400: max \|dx\|/r0 1.22e-6 (bound 5e-6) |
| `split11` GPU, fresh process | replay bitwise at 400; regrouped single batch max \|dx\| 2.94e-7 (bound 1e-6); GPU vs CPU 9.17e-7 relative, reported |
| `pause12` GPU, fresh process | bitwise at ticks 0, 0-after-edits and 1; GPU vs CPU 6.56e-7 relative |
| Mac golden file on this GPU | decodes, fixture hash matches, GPU vs CPU 1.22e-6 relative |
| Viewer scripted, 100k tracers, 602 events to tick 1,332 | replays at speeds 8 and 300 end at the live digest bit for bit; re-saved file byte-identical; corrupted file exits 2. GPU vs CPU at 1,332 ticks: 3.3e-5 relative, reported only (no bound exists at this duration) |
| Viewer HUD by hand, 100k tracers | three same-tick edits while paused plus one live edit recorded (10,137 events to tick 10,133); a corrupted file refused in red while the live run kept recording; Open and replay finished at tick 10,133 with all four edits; edit buttons disabled during replay; Restart replay, pause mid-replay and Reset all behave |

Fixed during the check: after Reset the HUD still showed the previous "replaying …" file line. Known UI limit: during a replay the mass slider keeps the user's last value; the HUD's Moon line shows the replayed mass.
