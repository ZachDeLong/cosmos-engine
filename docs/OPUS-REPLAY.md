# First Opus run · Record a ring experiment

[Milestones](RING-MILESTONES.md) · [Replay contract](validation/architecture-review-001.md#minimum-replay-contract-to-implement) · [ADR-031](../decisions/ADR-031.json)

**Start with Run 1 only.** Its deliverable is a tested Rust library in `cosmos-core`. DeLM supplies two collaborating workers. Use the Mac for the core work and reserve the Windows RTX machine for measured GPU checks. Advance on working demonstrations. No deadlines are attached to these prompts.

## Mac launch

Use the canonical checkout at `~/cosmos-engine`. If it does not exist on this Mac, clone the private project there once with an authenticated Git account. Never replace an existing directory or create a second checkout. From a clean local `main`, fast-forward to the published handoff. Stop on a dirty tree, divergent history, missing credentials or another active writer.

```sh
cd ~/cosmos-engine &&
  test "$(git branch --show-current)" = main &&
  test -z "$(git status --porcelain)" &&
  git pull --ff-only origin main &&
  test "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" &&
  git merge-base --is-ancestor 446c752 HEAD &&
  test -f docs/OPUS-REPLAY.md &&
  git log -1 --oneline &&
  cargo test --locked -p cosmos-core &&
  claude --model opus
```

Use Claude Code with the official DeLM plugin enabled. Its [native launch](https://github.com/Decentralized-LM/delm-agent-plugin/blob/main/docs/claude-integration.md) takes the parent model. Confirm Opus in the session. Paste the next **one line** at the Claude Code prompt. If the command is missing, check the plugin and restart Claude before retrying. Never start a second run over a pending delivery.

## Run 1 · Paste into Claude Code on the Mac

```text
/delm:run Implement Run 1 only from docs/OPUS-REPLAY.md. Split the core replay library and independent timeline tests between the two workers using the board. Deliver one combined tested change. No viewer or GPU work, experiments, commits or pushes.
```

### Shared contract

Read `AGENTS.md`, [ADR-031](../decisions/ADR-031.json), [the replay contract](validation/architecture-review-001.md#minimum-replay-contract-to-implement) and [the current GPU regression fixtures](../crates/cosmos-gpu/tests/ring.rs). Use the existing seeded generator and `state_hash` unchanged. Record the starting Git revision. Claim A and B on the board. Publish a small public API and the expected event semantics first. Share the combined diff for verification before delivery.

Keep the implementation in Rust with no graphics, window or filesystem requirement in the planner. A validated record must preserve the fixture identity, force model and units, initial hash, kernel, timestep, ordered successful mass edits, original nonzero advance lengths and terminal tick. Keep machine/build information in the run receipt. Use exact bit-preserving input fields. Implement versioned byte encoding and decoding with actionable validation errors. Reuse existing workspace dependencies where practical.

Here an advance of length N completes N whole fixed steps. An edit at tick K happens after K completed steps and before the next advance. Preserve accepted same-tick edits in order, including edits while paused and at the terminal tick. A no-op mass setter produces no applied edit. Reset starts a new record. A zero-step frame cannot introduce a kick. Pausing, wall time and display interpolation never advance the record. No saved GPU snapshots.

### Worker A · Library

> Own `crates/cosmos-core/src/replay.rs`, its exports in `src/lib.rs` within that crate, the crate manifest and necessary lockfile updates. Implement the smallest usable recorder, reader, validation and planner. Reject incompatible headers, mismatched hashes, invalid masses, inconsistent before-values, duplicate sequence numbers, overflow and invalid boundaries. Bound input before allocating derived state. Preserve advance grouping in faithful playback. Document what is exact and what must be compared numerically. Publish the API promptly so B can compile against it. Leave all existing physics and hash semantics untouched.

### Worker B · Independent verification

> Own `crates/cosmos-core/tests/replay.rs` and any small data under `crates/cosmos-core/tests/fixtures/replay/`. Write expected events by hand from the cases below before reading the planner implementation. Check decode failures and exact event order, including equality of the expected batches after a round trip. Include an off-by-one control with the edit deliberately moved to tick 151 and identify the first differing boundary. Build against A's published API and exchange failing cases. Keep all expected answers independent of A's code. Do not add dependencies yourself.

### Shared acceptance cases

Use the standard ring with a moon, G = 1, nominal moon mass 1e-5, `dt = scenario.period / 16`, `wh_polar`. The initial hash belongs to the generated initial state. No fixture below certifies physical accuracy.

| Case | Recorded input | Expected evidence |
|---|---|---|
| Edit | Seed 12, 512 tracers. Advance 150, mass 6e-5, advance 250. | Exactly one edit at 150. Tick 400 ends the run. Preserve both advances when a frame requests 400 steps. |
| Split | Seed 11, 512 tracers. Advances 1, 7, 13, 50, 3, 99, 1, 26, 200. | End ticks 1, 8, 21, 71, 74, 173, 174, 200, 400. Different presentation schedules consume those same batches. |
| Pause | Tick zero, pause, mass 0, mass 0, mass 1e-5, unpause, advance 1, mass 0, save. | Two edits at tick 0, one at tick 1, no phantom steps. Reset leaves the old replay unchanged. |
| Framing | A frame cannot afford the next complete recorded batch. A later frame has sufficient budget. | Faithful playback waits, then consumes it once. An irregular frame schedule never drops an edit or splits a recorded batch. |
| Invalid | Truncated bytes, unknown version, wrong initial hash, non-finite or negative mass, broken order, zero advance, overflow, inconsistent final tick. | Explicit errors before simulation. No panic, partial mutation or huge allocation. Exercise clock wrap with a planner-only fixture. |

### Run 1 exit

Run these from the assembled project. Report commands, pass/fail, skipped checks, revision, changed files and limitations. Leave the delivered change uncommitted for review. Do not edit experiment records, sealed reports, unrelated files or the vault from workers. Leave untouched confirmation cases unopened.

```sh
cargo fmt --all --check
cargo test --locked -p cosmos-core
cargo clippy --locked -p cosmos-core --all-targets -- -D warnings
cargo research check
git diff --check
git status --short
```

## Review · Paste after DeLM delivery

```text
Review the combined Run 1 diff against docs/OPUS-REPLAY.md. Verify the tests independently derive expected events. Check malformed input, paused and terminal edits, overflow, fixture identity, exact inputs, and replay under different frame schedules. Run the exit checks on the delivered tree, inspect untracked test files and lockfile scope, and report blockers by file and line. Do not change physics, commit, push or begin Run 2.
```

**Transfer gate.** After review, the integration owner commits the scoped files and makes that revision available on the private remote. Confirm the same revision on Windows before integrating. Preserve other sessions' untracked files. The Mac core test cannot certify the Windows GPU path.

## Run 2 · Windows integration after the transfer gate

```text
Integrate the reviewed cosmos-core replay library into the existing viewer Clock and a headless comparison path. Follow docs/RING-MILESTONES.md milestone 1. Capture actual successful mass edits and nonzero advances at physics boundaries. Save and reload from explicit paths, reject bad input without replacing the active run, and reproduce the seed-12 tick-150 case after a process restart. Compare exact events and numerical positions separately. Keep the kernel, timestep, hashes and existing GPU bounds unchanged. Preserve the seed-11 split regression. Cover a flagged run followed by changing and removing the moon while paused. Show the cumulative minimum in simulation length units unless its epoch and normalization are known. Do not add full-state per-frame readbacks. Run cargo research validate and cargo research validate gpu on the Windows target when idle. Report actual checks and limitations. Stop before new performance or scientific claims.
```

### Run 2 status

Run 2 was implemented on the Mac by one Opus session, without DeLM. Its CPU paths are tested there; the GPU and viewer paths still need the Windows run. Code, cases, exact commands and limits are in [replay verification](REPLAY-VERIFY.md). The unattended Windows check is `powershell -NoProfile -ExecutionPolicy Bypass -File scripts\replay-verify.ps1`, run from `$HOME\cosmos-engine`.

Treat new accuracy or performance comparisons as separate pre-registered work. The original A6 and A8 failures, encounter gates and production defaults remain in force.
