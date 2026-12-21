# EXP-050 protocol: a guarded session limit before 2³² − 1 (W-H)

**Status: registered 2026-12-20.**
- The architecture was approved by Codex at `ee98802`, subject to final corrections. This version incorporates them: §3.3, §3.4, §4 K2/G1/G2 and §2.1.
- The protocol is sealed in the commit that adds the EXP-050 record. Nothing was implemented or run before that commit.
- Branch `claude/exp-050-wrap-guard`, cut from the qualified main `c29f913`. Decision record: ADR-035, with ADR-034 still reserved for EXP-049's outcome.
- The existing registration workflow applies. Research Infrastructure 2.0's guard, gate and cutover are integrated separately and apply prospectively. EXP-050 is not their pilot.

## 1 · Purpose: mitigation, not resolution

EXP-048 found two defects in the shipped GPU ring:
- A dispatch ending at a multiple of 2³² executes no steps.
- The first-encounter word collides with its "none" sentinel when the step S is 2³² − 1.

EXP-049's corrected kernels fixed both, but cost 1.3–2.0% in fused replay and failed P1. They were not adopted.

EXP-050 **mitigates** the defect. Every request that would reach tick 2³² − 1 is refused explicitly and recoverably, and the shipped kernels stay untouched. It does **not resolve** it:
- The kernels keep both defects. They are only never driven into them.
- EXP-048's document, record and evidence stay unchanged.
- If EXP-050 passes, EXP-048 is marked *mitigated (guarded at tick L)*, never *fixed*.

**Question.** Can every product path refuse, before any state change, recording or GPU submission, a request that would reach tick 2³² − 1, and leave the session usable? A recordable run must stay inspectable, saveable and rewindable. An unrecordable run must stay inspectable, with its existing restrictions. And the shipped kernels and every ordinary result must stay bit-for-bit those of `c29f913`.

## 2 · The limit

**L = 2³² − 2** is the last supported tick. A session may stand at L. A request whose end tick exceeds L is refused whole.

**Why L.**
- A shipped dispatch [k0, k1) records first-encounter steps S = k + 1 up to S = k1.
- S = 2³² − 1 is the sentinel, so k1 ≤ 2³² − 2 = L.
- Every dispatch ending at or below L also ends below 2³², so the zero-step loop is unreachable too.

**Definition in code.**
- `cosmos_core::replay::LAST_SUPPORTED_TICK = PHASE_CLOCK_WRAP − 2`.
- One predicate, `check_limit(start, steps) -> Result<u64, ReplayError>`, compares `start.checked_add(steps)` with `effective_last_tick()`, so u64 overflow is refused by the same check.
- In production builds, `effective_last_tick()` is a `const fn` returning `LAST_SUPPORTED_TICK`. Only validation builds can lower it (§3.3).
- Every layer in §3.1 calls this predicate.

### 2.1 Two different limits: `MAX_EVENTS` and the GPU clock

**`MAX_EVENTS` (2²⁴ events per record)** is the existing record-format limit. It is not changed, and the format is not expanded. `Recorder::check_advance` refuses the 2²⁴ + 1-th event with `ReplayError::TooLarge { what: "event count" }`, before the backend, without halting. A live viewer records one event per frame that takes at least one step, and at most `STEP_BUDGET` = 1,024 steps per event.

**The GPU clock limit L** applies to every session, recorded or not. A recording reaches L first only if its events average at least L / 2²⁴ ≈ 256 steps.

The ring takes 39.23 steps per moon period (16 per inner orbit), so a recording averages s = 39.23 · r / f steps per event at r periods/s and f frames/s. L is reached first only when r ≥ 6.53 f.

| Workload | Steps per event | Limit reached first | When |
|---|---|---|---|
| Recorded, 300 periods/s (the slider maximum, stress300), 360 Hz | 32.7 | `MAX_EVENTS` | After 12.9 h, at tick ≈ 5.5 × 10⁸ (0.13 L) |
| Recorded, 100 periods/s, 360 Hz | 10.9 | `MAX_EVENTS` | After 12.9 h, at tick ≈ 1.8 × 10⁸ |
| Recorded, 1 period/s | ≈ 1 (39 events/s) | `MAX_EVENTS` | After 4.9 days, at tick ≈ 1.7 × 10⁷ |
| Recorded, 300 periods/s, frame rate below 46 Hz | ≥ 256 | L | After 4.2 days |
| Unrecorded (`MAX_EVENTS` does not apply) | — | L | 4.2 days at 300 periods/s; 3.5 years at 1 period/s |
| Headless records with large batches (benchmark tools, ≥ 256 steps per event) | — | L | Depends on the tool |

At 360 Hz on the qualified hardware, a viewer recording always reaches `MAX_EVENTS` first. L is binding for unrecorded runs, for recordings at frame rates below 46 Hz at 300 periods/s, and for records with large batches. The two refusals say different things:
- `MAX_EVENTS` keeps its existing text, unchanged.
- L gives the message in §3.2, which names the GPU clock and EXP-048.

## 3 · Design

The implementation is based on `c29f913`. EXP-049's modified shaders, its `khi` parameter and its word-7 encoding are **not** used. EXP-049's validated host-side guard design is reused (`5bd2be6`):

| Reused from EXP-049 | Change for EXP-050 |
|---|---|
| `RingSim::try_advance` / `try_advance_batches`: the whole request's end validated before any dispatch; `advance` = `try_advance(..).expect` | The bound is `effective_last_tick()` |
| `GpuRing`'s `RingBackend`: counters updated only after success | None |
| `Session` grouped application: the whole group's end checked before the backend | The bound is `effective_last_tick()` |
| Guards on `GpuWh::run`, `lab` and the `wh_polar_x` ring | Unified on L |
| `wrap_guards.rs` structure: a valid prefix followed by an overflowing batch; before/after equality of the step, `checksum_live` of every buffer, the upload, analytic and dispatch counters, and the session state | Every layer and path below |
| Validation-only placement and rebasing hooks behind a `validation` feature | Extended (§3.3) |
| Cross-build comparator: `c29f913` plus the dump harness only, with its patch check | Reused |

### 3.1 Layers and refusal semantics

A refusal is a new **non-halting** error. At `c29f913`, a backend error halts the session permanently. A limit refusal must not do that.

- `ReplayError::BeyondSupportedLimit { start, steps, limit }` is surfaced as `SessionError::Replay`, never as `Backend`.
- The session checks before the recorder, the timeline, the player and the backend. Nothing is recorded, the player position does not move, nothing is dispatched and no counter moves. `halted()` stays `None`, and the next request within the limit succeeds.
- `RingSim` checks again as defence in depth. From a correct session it is unreachable, and G1 asserts that.

| Path | Where the check runs | Behaviour |
|---|---|---|
| Live recording (`Session::frame`, `Recording`) | Before `rec.check_advance` and `backend.advance` | Refused whole. The viewer clamps its own request (§3.2). |
| Unrecorded run (`Unrecorded`) | Before `backend.advance` | Refused whole. The existing restrictions stay: no save (`NotRecorded`) and no seek or rewind (`NotPlayback`). Inspection works. |
| Playback (`Session::frame` → `apply`) | Whole group before the backend | Refused if reached. A record that passes open-time validation cannot reach it. |
| Opening or decoding a record (`validate_events`) | The final tick | A record ending past `effective_last_tick()` is refused at open with the limit message. Ending exactly at it is accepted. |
| Seeks (`seek_toward`, `_weighted`, `_capped`), rewind, keyframe and snapshot restore | Whole planned group before the backend | Seeks are bounded by the record. Restores never advance. |
| Seek cancellation | None needed: a cancel stops on a landed boundary | — |
| Moon edits at the limit | None: no steps | Allowed and recorded when recordable. `MAX_EVENTS` still applies to them. |
| Comparison twins | The primary is checked first, and the twins only run if the primary succeeds (as at `c29f913`). Each twin's session checks again. | With identical ticks and budgets, primary and twins decide identically. A refusal leaves every twin's tick, ring and counters unchanged, and lockstep is asserted. |
| `RingSim` (`try_advance`, `try_advance_batches`, `run_batches`) | Whole request before the first dispatch | `GpuWhError::Clock`. It never splits a request or runs a prefix. |
| Research paths (`GpuWh::run`, `lab`, the `wh_polar_x` ring) | At L | Refused |

### 3.2 Viewer

**Clamp, then stop.**
- When the next frame's budget would pass the limit, `Clock` asks for exactly limit − tick steps: a smaller whole request, not a partial batch.
- It then pauses and sets the message in the HUD's error line and in the inspection report: *Simulation limit: tick N is the last tick the GPU step clock supports (EXP-048, ≈ 1.1 × 10⁸ moon periods). This run is intact.* For recordable runs the message adds *Save it to rewind or seek within it*; for replays, *Seek or rewind within it*.
- Stress modes take the same path. Resuming at the limit shows the message again and does nothing.
- The state is `limit_reached`, not an error: `halted()` stays `None`.
- Comparison twins receive the same clamped budget.

**After the limit:**
- Inspection, report export, moon edits (when recordable) and the comparison window keep working.
- Save writes a record ending at the limit.
- An opened record replays, seeks and rewinds within itself.

**Nothing else changes in the viewer**, below or at the limit. P2 verifies this.

### 3.3 Validation-only hooks

All hooks sit behind a `validation` cargo feature: `cosmos-core/validation`, which `cosmos-gpu/validation`, `cosmos-bench/validation` and `cosmos-viewer/validation` enable. That feature is built only into the separate validation builds (`target\exp-050\build-validation`). The release builds never get it.

| Hook | Use |
|---|---|
| **Reduced effective limit**: `set_validation_limit(N)` lowers `effective_last_tick()` for the process; the viewer and bench flag is `--validation-limit N` | The **same production guard code** refuses at N instead of L. This allows a genuine recording from tick 0 through the limit (G2). |
| **Ring placement** (`RingSim::place_for_validation`) and session rebasing (`GpuRing::rebase_for_validation`) | Brings a GPU ring to real ticks near L without running 2³² steps (G1). |

**Production exclusion is proven by:**
- **Inverted feature probes.** `cargo tree -e features -i cosmos-core` and `-i cosmos-gpu` for the release `cosmos-viewer` and `cosmos-bench` must not show `feature "validation"`. A control requires the validation build's trees to show it. A probe that fails its control is a harness failure (EXP-049 D1).
- **Binary scans.** The release viewer and bench binaries must not contain the strings `--validation-limit`, `set_validation_limit` and `place_for_validation`. A control requires the validation binaries to contain them.
- **Constant limit in production.** K1 shows `effective_last_tick()` is a constant in non-validation builds.

### 3.4 Two separate validations

1. **Actual-boundary arithmetic (G1),** at the real L, headless:
   - core `Session` tests with a stub backend that counts calls, at true ticks near L, for every session path;
   - synthesized records ending at L − 1, L, L + 1, 2³² and with u64 overflow;
   - GPU `RingSim` and `GpuRing` tests at real ring steps near L, through placement.

   No reduced limit is used here.
2. **End-to-end recovery (G2),** in the validation viewer with a reduced limit N = 100,003, which is prime so the final frame's clamp is nontrivial. Each run is a genuine recording from tick 0 through the limit, then a save, a fresh-process reopen and a deterministic replay. Nothing is placed or rebased.

## 4 · Criteria

A failure of any criterion is classified (§5) before it is acted on.

### K · Kernel identity

**K1, source.** Every `#[cube]` and `#[cube(launch)]` item in `cosmos-gpu`, with the helpers they call, is byte-identical to `c29f913`.
- Scripted extraction and diff over every source file containing such items. Every other diff in those files is host code, and is listed.
- The production branch of `effective_last_tick()` is a constant.

**K2, compiled.** The candidate and the `c29f913` comparator each run the **same successful dispatch schedule** in a fresh process with `CUBECL_DEBUG_LOG=<file>`:
- the same fixture (10k, seed 20261217);
- one-step and multi-step `advance`;
- fused, frozen and draw-skipping replay batches;
- a zero-step draw;
- `checksum_live`, the radial histogram and the copy kernels.

The compiled kernel set (kernel ID → full source) must be identical between the two builds. Capture must be complete and nonempty:
- every expected kernel name must appear: `wh_polar`, `wh_polar_replay`, `copy_words`, the checksum and histogram kernels;
- each must have nonempty source;
- the candidate's dispatch counter must equal the schedule's planned dispatch count.

**K2-refusal** is a separate fresh-process run on the candidate. It executes the same schedule, then the G1 refusal set. Refused requests must add no dispatch and no compilation log entry: the log after them is byte-identical to the log before them.

**KN, negative control.** A scratch build of `c29f913` with one constant changed in `wh_polar` must fail both K1 and K2. If it does not, that is a harness failure.

### G · Guards and recoverability

**G1, actual-boundary refusal before mutation**, at L, headless (§3.4.1). It covers every layer and path in §3.1:
- single requests and batch groups;
- a valid prefix followed by a batch that passes L;
- ends at L − 1 and at L, which succeed;
- ends at L + 1 = 2³² − 1, at 2³² and at u64 overflow, which are refused;
- comparison twins, with a primary and twins at equal ticks;
- `MAX_EVENTS`: a recorder at 2²⁴ − 1 events refuses with its existing `TooLarge` error, distinct from `BeyondSupportedLimit`, through a test-only recorder constructor that does not allocate 2²⁴ events. If no such constructor is possible, this is checked by reading the code and reported as such.

| | Pass bound |
|---|---|
| Refused request | The typed error. Unchanged: ring step, `checksum_live` of every buffer, upload, analytic-upload and dispatch counters; session tick, timeline and player position; recorder event count and final tick; every twin's tick and counters. No backend call (stub counter) and no dispatch. `halted()` is `None`. |
| Usability | The next valid request succeeds: within the limit, or a moon edit. For a recordable run, `encode()` still works. |
| GN, negative control | The dump harness (`catch_unwind` around `advance`, ring placed through the public `RingSim::step`), run against the comparator, shows that the request reaching 2³² − 1 executes there and is refused on the candidate. |

**G2, end-to-end recovery** (§3.4.2), in the validation viewer with `--validation-limit 100003`, at 10k and 1M:

1. **Recorded live run into the limit.** From tick 0 at stress300, and separately at 100 periods/s:
   - it stops at exactly tick 100,003 with the message shown;
   - `halted()` is `None`, so the session is not stopped;
   - further frames are refused with nothing changed;
   - with a moon edit scripted at the limit, it is recorded;
   - the report export works;
   - a screenshot shows the HUD message;
   - the record is saved at exit, and its final state digest is printed.
2. **Fresh-process reopen.** The saved record is opened in a new process, in both the validation viewer (same reduced limit) and the **release** viewer. It replays to 100,003 with the live run's final digest in each of the five seek modes (incumbent, A2, D, F, A2+D+F). It also replays headless (`seek-verify` with `--live-digests`).
3. **Seeking and rewinding** in the reopened record: back to 0, to the middle and to the end; a rewind; a cancelled seek near the end. All landings are verified (`--expect-tick`).
4. **Comparison window.** Opened before the limit and run into it, every twin is in lockstep at 100,003, and the twins' digests are printed.
5. **Unrecorded run** into the limit, using `--kernel baseline`: the candidate-kernel ring, which the viewer never records. It stops with the message, is not halted, and inspection and export work. Save and seek stay refused with their existing messages.
6. **A record longer than the limit** (any ordinary M3 record) is refused at open in the validation viewer with the limit message. The release viewer opens it normally.

Evidence: each process's log, the exported reports, screenshots, the saved records and their SHA-256.

### B · Ordinary results unchanged

These are EXP-049's B criteria, in the same forms. The comparator is `c29f913` plus the dump harness only.

| ID | Check | Pass bound |
|---|---|---|
| B1 | The 12 records (M3, confirmation, dev, dev-long) in 5 modes, candidate against comparator. Per-frame `checksum_live` for all 60 runs. Exhaustive end-state byte equality (state, positions, velocities, 8 diagnostic words, encounter minimum) for all modes at 10k and 100k, and for incumbent and A2+D+F at 1M. | All equal. The forms are reported per record, mode and scale. |
| B2 | EXP-044 A0 accuracy | Gates and scales equal to the archive |
| B3 | The 12 records replay to their archived live digests in every mode. Every P2 trial that records a run replays to its live end digest (qualify's replay check). | 60 of 60; every P2 replay check true |
| B4 | EXP-047 V1–V8: `seek-verify --cands A2,A,B,D,F --twins` on the 6 Stage 2 records with `--require-live`; the `replay_modes` tests; the core tests | 18 of 18 runs, 0 mismatches; tests pass |

### P · Cost (unchanged ceilings)

| ID | Check | Pass bound |
|---|---|---|
| P1 | EXP-049's cells with the D3 slope method (windows of 2 and 34), ABAB, ten rounds, 30 samples per build per cell | Median ratio ≤ 1.02 in every cell |
| P2 | EXP-049's matched viewer checks: 10k seek; 1M live, stress300, seek-long and seek-compare2. Through `qualify.ps1` with the load gate, 3 trials per build per cell, AB-interleaved. | EXP-049's escalation rules unchanged: 5 more matched trials per escalated cell, pooled; a regression only if the pooled 8-trial medians still meet an escalation condition |

## 5 · Classification and decision

| Class | Evidence |
|---|---|
| Kernel change | K1, K2 or K2-refusal fails |
| Divergence of ordinary results | B1, B2 |
| Replay failure | B3, B4, G2 items 2–4 |
| Guard failure | G1; G2 items 1, 5 and 6 |
| Harness failure | A negative control (KN, GN, the feature and binary probes) does not fire; a patch-check violation; empty or incomplete shader capture; nondeterminism; a tool crash; an input failing its SHA-256 |
| Performance regression | P1 > 1.02, or P2 after escalation |

| Outcome | Consequence |
|---|---|
| All pass | ADR-035 is drafted as *proposed*: W-H mitigates EXP-048. EXP-048 becomes *mitigated, guarded at L; defect unfixed in the kernels*, with its evidence unchanged. The limit and its relation to `MAX_EVENTS` are documented. ADR-033's claims stand. Epoch-specialized execution remains the future candidate (§7). Acceptance and merge need final architectural review. |
| Kernel change | **Stop.** This is not W-H. |
| Divergence or replay failure | **Stop** and report: shipped behaviour is implicated. |
| Guard failure | Not adopted as is. A corrected guard needs a dated addendum before any re-run. |
| Harness failure | No result for that stage. The defect is fixed under a logged deviation and the whole stage is re-run, at most once per stage. A second failure stops the experiment for review. |
| Performance regression only | Not adopted as is. The cause is host code, investigated under a new addendum. |

There is no rescue by re-running beyond the P2 escalation and the harness rule. Thresholds do not move.

## 6 · Estimates and budget

**Implementation: 18–24 h of agent time.** That is 15–20 h at `ee98802`, plus the reduced-limit hook, the stub-backend G1 suite, the binary scans and the K2 schedule harness.

**GPU occupancy**, exclusive and claimed in the vault:

| Stage | Estimate |
|---|---|
| K2, K2-refusal, KN (three builds) | 10 min |
| G1 (GPU part), GN | 10 min |
| G2 (validation and release viewers, 10k and 1M, about 20 processes) | 20 min |
| B1/B3 | 5 min |
| B2 | 1 min |
| B4 | 25 min |
| P1 | 5 min |
| P2, 3 rounds | 40 min |
| **Nominal** | **about 2 h** |
| With every P2 cell escalated | about 3 h 10 min |

**Ceiling: 3.5 h.** A stage does not start past it. An overrun stops the experiment for review.

## 7 · Epoch-specialized execution: the preferred future candidate

`docs/validation/phase-wrap-options-feasibility.md` (`aa9bc9e` on `claude/exp-049-wrap-fix`) found it feasible:
- The incumbent kernels run every dispatch ending at or below L; EXP-049's corrected kernels run from 2³² − 1 on.
- The choice is made on the host.
- The incumbent never writes diagnostic word 7, so no conversion is needed at the transition.

It is preserved as the preferred route to *resolving* EXP-048.

**Reopening conditions.** Any one of these reopens it under a new registration that cites the assessment:
1. A feature, workload or record needs a session beyond L.
2. A shipped rate or mode can reach L within 24 h of wall time.
3. A real session hits the limit.
4. A ring-kernel change already requires seek requalification.
5. A CubeCL or driver change makes a persistent pipeline cache or comptime shader identity cheap to establish.

**Carried into that registration:** P1's ≤ 1.02 ceiling, EXP-049's correctness criteria, a pre-registered decision on whether P1 covers epochs past 2³², and measurements of compile latency, first-use stalls and device memory.

## 8 · Order of work

1. Seal this protocol and add the EXP-050 record. Index, check and commit before any code.
2. Implement on this branch. Fmt, clippy (default and `--features validation`) and the workspace tests with GPU required, all before any registered stage. Development runs of the harness are disclosed.
3. Claim the GPU. Run K, G1, G2, B and P. Archive under `research/archive/EXP-050/`, failures included.
4. Results, the EXP-050 record and the ADR-035 draft (*proposed*). Stop for final architectural review: no ADR acceptance, merge, push or new experiment.
