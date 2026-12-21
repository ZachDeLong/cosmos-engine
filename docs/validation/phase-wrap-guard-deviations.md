# EXP-050 deviation log

Status: logged before the registered run, 2026-12-20. This log covers [the protocol](phase-wrap-guard-protocol.md), registered at `5c70e0f`. Every entry below was found while implementing or dry-running the harness, before the GPU was claimed for a registered stage. None of them changes a threshold, a criterion's pass bound, a stage or the budget.

## Development runs (disclosed)

These ran on the GPU during development, outside the registered stages, to make the harness work:
- G1's core and GPU tests;
- a reduced-limit smoke recording at 10k, with its release-viewer replay to the same digest (`0xdea2bddccf45eea4`);
- one K2 capture with refusals, and GN, on the candidate only;
- a dry run of the G2 commands at 10k;
- one headless `seek-verify` of the smoke record.

No comparison with the comparator build was made.

## D1 — the record-open check runs at session start, not in `validate_events`

**Protocol §3.1 said:** the open-time check sits in `validate_events`.

**Implemented:** `Session::play`, which `Session::open` calls, refuses a record whose final tick passes the limit, before the fixture or the backend is built.

**Why.** `validate_events` validates the record *format*, and the format allows any u64 tick. Existing tests construct format-level records past 2³² to test the player and planner. Putting the GPU clock limit in the format validator would have changed the format's meaning, which the corrections said not to do, and broken those tests.

**Effect.** Every product path that opens a record, the viewer and the bench's `seek-verify` and `wrapcmp`, goes through `Session::play`. The format, `Replay::new`, `Replay::decode` and the `Recorder` are unchanged.

## D2 — G2 item 5: report export stays refused for unrecorded runs

**Protocol said:** "inspection and export work" for an unrecorded run.

**Found:** at `c29f913` the report export of an unrecorded run is already refused ("this run is not recorded"), because a report needs a record.

**Change.** The corrections require the existing unrecorded restrictions to be kept, so item 5 checks:
- the limit message;
- `halted()` is `None`;
- the end tick is the limit;
- save is refused with its existing message.

Export is not required.

## D3 — binary-scan markers are literal strings

**Protocol said (§3.3):** scan for `--validation-limit`, `set_validation_limit` and `place_for_validation`.

**Found:** release executables keep no function names, so the control would fail for the two function names.

**Change.** The scan uses three literal markers that exist only in validation code: `--validation-limit`, `validation build: effective last tick` and `the validation limit only lowers L`.

**Bench control.** The validation bench takes a leading `--validation-limit TICK`, behind the feature, so that its control has the markers too. A development scan found the release viewer and bench clean, and the validation viewer and bench containing all three markers.

## D4 — B3's P2 part covers the trials `qualify.ps1` replays

**Protocol said (§4 B3):** every P2 trial that records a run replays to its live end digest.

**Found:** `qualify.ps1` replays only its stress trials, in a fresh process (T4).

**Change.** B3's P2 part therefore covers the stress300 trials.

## D5 — G1's twins at the real L are checked at the ring and backend level

A `Session<GpuRing>` at session tick L would need 2³² real steps, which the 2 s TDR rules out. So G1 covers comparison twins at the real L in three ways:
- two `GpuRing` backends placed at L − 4 in lockstep refuse identically, with every counter unchanged;
- the core session tests cover the session-level refusal with a counting backend;
- `Clock::step` advances twins only after the primary's request succeeds, unchanged from `c29f913`.

Session-level twins at a limit are covered end to end in G2 item 4, at the reduced limit.

## D6 — the screenshot is its own viewer process

**Found:** `--screenshot` ends the viewer once the image is written, so the recorded live run would never reach its save.

**Change.** Each scale's screenshot comes from a separate validation-viewer run with the same arguments, at stress300 into the limit.

## D7 — records longer than the limit (G2 item 6)

**Protocol said:** use "any ordinary M3 record".

**Found:** every archived record is shorter than 100,003 ticks. The longest, a 10-minute confirmation record, ends at 23,536.

**Change.** Item 6 opens, in the validation viewer:
- (a) the saved G2 record (ending at 100,003) with a limit one tick lower, 100,002;
- (b) the M3 record with a limit of 1,000.

Both must be refused with the limit message, and the release viewer must open both normally. This tests the same open-time refusal with the same guard code.

## D8 — G2 item 1: "further frames are refused"

After the clamp, the clock pauses, so later frames request no steps at all. The evidence is twofold:
- the run ends at exactly the limit after hundreds of further frames, with a scripted edit at the limit recorded (`edited_epoch` in the exported report);
- the core tests show that a request past the limit is refused with nothing changed.

## D9 — G2's headless `seek-verify` runs without `--twins`

A dry-run estimate puts `seek-verify --twins` on four 100,003-tick records, two of them at 1M, far over G2's budget line. The headless replay check (item 2) therefore runs `seek-verify --cands A2,A,B,D,F --live-digests --require-live` without twins. Twins at the limit are checked by the viewer's comparison window (item 4).

## D10 — two `replay_modes` tests crossed 2³², which W-H forbids (B4) — flagged for review

**Found.** B4 requires the `replay_modes` tests to pass. Two of them, `replay_modes_match_per_batch_bitwise` and `analytic_upload_model_matches_counter`, ran their "near the wrap" case from 2³² − 1200 across 2³². Their purpose was to show that every replay mode reproduces the incumbent there, including EXP-048's skipped dispatch. Under EXP-050 that region is refused by design. On the candidate before this change, both panicked at the guard (`RingSim::advance`, `ring.rs:424`) on the first request past L; the other two tests passed.

**Change.** The "near the wrap" case of both tests now:
- starts so that the same schedule ends **exactly at L**, comparing every mode bitwise up to the last supported tick;
- asserts that one step more is refused in every mode with nothing changed.

The tests' other cases are unchanged.

**Why this is flagged.** This is a protocol gap: the registration did not foresee that B4's suite contained cases in the forbidden region. It is resolved this way because a test that crosses 2³² can only pass if the guard is absent. It is reported for review: if the reviewer prefers another reading, only the `replay_modes` part of B4 (about a minute) needs re-running.

**Reviewer decision (Codex, 2026-12-20, while the registered run was in progress):** approved as a justified, disclosed pre-run deviation, with no B4 rerun solely because of it. The original and revised test descriptions above are both preserved. The reviewer also asked whether standalone D has an explicit refusal test at L; the results document records that it does not, and why the gap has low significance.
