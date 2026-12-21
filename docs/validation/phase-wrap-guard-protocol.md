# EXP-050 protocol: a guarded session limit before 2³² − 1 (W-H)

**Status: DRAFT for architectural review.** Nothing is sealed, registered or implemented. 2026-12-20, `claude/exp-050-wrap-guard`, cut from the qualified main `c29f913`.

**ID.** EXP-050 is the next free experiment ID: EXP-049 is the last record and no branch uses EXP-050. Its decision record would be ADR-035. ADR-034 stays reserved for recording EXP-049's outcome. The reviewer may renumber.

**Workflow.** This protocol uses the existing registration workflow (seal, index, check, commit before any run). Research Infrastructure 2.0's guard, gate and cutover are integrated separately and apply prospectively. EXP-050 is not their pilot unless the reviewer chooses that.

## 1 · Purpose: mitigation, not resolution

EXP-048 found two defects in the shipped GPU ring:
- A dispatch ending at a multiple of 2³² executes no steps.
- The first-encounter word collides with its "none" sentinel when the step S is 2³² − 1.

EXP-049's corrected kernels fixed both, but cost 1.3–2.0% in fused replay and failed P1 (1.0202 at 10k). They were not adopted (accepted by architectural review, 2026-12-20).

EXP-050 **mitigates** the defect. Every request that would reach tick 2³² − 1 is refused explicitly and recoverably, and the shipped kernels stay untouched. It does **not resolve** it:
- The kernels keep both defects. They are only never driven into them.
- EXP-048 stays documented: `docs/validation/phase-wrap-defect.md`, its record and its evidence are unchanged.
- If EXP-050 passes, EXP-048 is marked *mitigated (guarded at tick L)*, never *fixed*.

**Question.** Can every product path refuse, before any state change or GPU submission, a request that would reach tick 2³² − 1? The refusal must leave the run intact, inspectable, saveable and rewindable, while the shipped kernels and every ordinary result stay bit-for-bit those of `c29f913`.

## 2 · The limit

**L = 2³² − 2** is the last supported tick. A session may stand at tick L. Any request whose end tick exceeds L is refused whole.

**Why L.**
- A shipped dispatch [k0, k1) records first-encounter steps S = k + 1 up to S = k1.
- S = 2³² − 1 is the sentinel, so k1 ≤ 2³² − 2 = L.
- Every dispatch ending at or below L also ends below 2³², so the zero-step loop is unreachable too.

**What L means in practice.** About 1.1 × 10⁸ moon periods: roughly 4.2 days of continuous 300 periods/s stress, or 3.4 years at 1 period/s. No record, workload or release claim comes near it.

**Where it is defined.** One constant, `cosmos_core::replay::LAST_SUPPORTED_TICK = PHASE_CLOCK_WRAP − 2`, and one predicate, `fn within_limit(start, steps) -> Result<u64, LimitError>`. The predicate uses `checked_add`, so u64 overflow is refused by the same check. Both are used by every layer below.

## 3 · Design

The implementation is based on `c29f913`. EXP-049's modified shaders, its `khi` parameter and its word-7 encoding are **not** used. EXP-049's validated host-side guard design is reused where it applies (`5bd2be6`, `claude/exp-049-wrap-fix`):

| Reused from EXP-049 | Change for EXP-050 |
|---|---|
| `RingSim::try_advance` / `try_advance_batches`: the whole request's end validated before any dispatch; `advance` = `try_advance(..).expect` | The bound is L rather than u64 overflow and the experimental-kernel limit |
| `GpuRing`'s `RingBackend` impls: counters updated only after success | None |
| `Session` grouped application: the whole group's end checked before the backend | The bound is L |
| Guards on `GpuWh::run`, `lab` and the experimental `wh_polar_x` | Unified on L; they already refuse at 2³² − 1 |
| `wrap_guards.rs` test structure: a valid prefix followed by an overflowing batch, with before/after equality of the step, `checksum_live` of every buffer, the upload, analytic and dispatch counters, and the session tick and timeline | Every layer below |
| Validation-only placement hooks behind the `validation` feature (`place_for_validation`, `rebase_for_validation`) | Used to reach L without 2³² real steps |
| Cross-build comparator: `c29f913` plus the dump harness only, with its patch check | Reused unchanged |

### 3.1 Layers and refusal semantics

A refusal is a new **non-halting** error. At `c29f913`, a backend error halts the session permanently (`Session::frame` sets `halted`). A limit refusal must not do that.

- `ReplayError::BeyondSupportedLimit { start, steps, limit }` is surfaced as `SessionError::Replay`, never as `Backend`. The session stays running.
- The session checks before the recorder, the timeline and the backend. Nothing is recorded, nothing is dispatched and no counter moves.
- `RingSim` checks again as defence in depth. In a correct build, a refusal at that level is unreachable from the session, and a G1 case asserts so.

| Path | Where the check runs | Behaviour at the limit |
|---|---|---|
| Live recording (`Session::frame`, `State::Recording`) | Before `rec.check_advance` and `backend.advance` | Refused whole. The viewer clamps its own request (§3.2). |
| Unrecorded run (`State::Unrecorded`) | Before `backend.advance` | Same |
| Playback (`Session::frame` → `apply`) | Whole group before the backend (EXP-049 pattern) | Unreachable for records that pass open-time validation; refused if reached |
| Opening or decoding a record (`validate_events`) | The final tick and every event tick | A record reaching beyond L is refused at open with the limit message. A record ending exactly at L opens and plays fully. |
| Seeks (`seek_toward`, `_weighted`, `_capped`) and backward seeks (rebuild, restore, keyframes) | The whole planned group before the backend | Targets are bounded by the record, so seeks cannot pass L. Restoring a snapshot or keyframe never advances. |
| Seek cancellation | None needed: a cancel stops on a landed boundary | Tested near L |
| Moon edits at L | None: no steps | Allowed and recorded at tick L |
| Comparison twins (`Comparison::frame`, `seek_toward`, `catch_up`) | Each twin's session, with the primary's budget | Twins replay the primary's record, so they stop with it. Lockstep is asserted at L. |
| `RingSim` (`try_advance`, `try_advance_batches`, `run_batches`) | Whole request before the first dispatch | `GpuWhError::Clock`. It never splits a request or runs a prefix. |
| Research paths (`GpuWh::run`, `lab`, the `wh_polar_x` ring) | As EXP-049, at L | Refused |

### 3.2 Viewer

**Clamp, then stop.** When the next frame's budget would pass L, the clock asks for exactly L − tick steps. That is a smaller whole request, not a partial batch. The clock then pauses and shows a message.
- The record ends at tick L, deterministically.
- Stress modes take the same path.
- A frame at L with a nonzero budget does nothing and shows the message again.

**The message** goes in the HUD's existing error line (`Clock::error`) and in the inspection report, for example: *Simulation limit: tick L (≈ 1.1 × 10⁸ moon periods) is the last tick the GPU step clock supports (EXP-048). This run is intact: inspect it, save it, or rewind or seek within it.* It is not an error state: `halted()` stays `None`.

**After the limit:**
- Inspection, the report export, moon edits and the comparison window keep working.
- Save writes a record ending at L.
- Opening that record replays it to L, with a digest equal to the live run's, and seeks and rewinds within it.
- Pausing, resuming into the limit and seeking back and then forward to L all work.

**Nothing else changes in the viewer**, below the limit or at it: frame loop, budgets, seek budgets and rendering are unchanged. P2 verifies this.

### 3.3 Reaching L in validation

No test runs 2³² real steps. The ring is placed near L through EXP-049's validation-only hooks: a clock placement by zero-step dispatch, and session rebasing.
- The `validation` feature is enabled only in separate validation builds. The release builds never get it, and a `cargo tree` check with its own control confirms that (EXP-049 D1).
- **Review point.** The viewer UX checks (§4, G2) need a viewer placed near L. EXP-049 kept the viewer free of `validation`. Two choices:
  - **(a)** A separate validation build of the viewer with a `--validation-start-tick` hook, never shipped, with feature isolation proven for the release viewer. This is recommended, because it exercises the real frame loop, HUD and save path.
  - **(b)** Viewer integration tests that drive `Clock` under `cfg(test)`. These are weaker: there is no window, HUD or save dialog.

## 4 · Criteria

A failure of any criterion is classified (§5) before it is acted on.

### K · Kernel identity

**K1, source.** Every `#[cube]` and `#[cube(launch)]` item in `cosmos-gpu`, together with the helper functions they call, is byte-identical to `c29f913`.
- Scripted extraction and diff across `wh.rs`, `replay_kernel.rs`, `ring.rs`, `profile.rs`, `wh_x.rs` and `lab.rs`.
- Every other diff in those files is host code, and is listed.

**K2, compiled.** The compiled WGSL of every kernel launched during the G1, B1 and B4 runs is byte-identical between the candidate and the `c29f913` comparator. It is captured through CubeCL's compilation log (`CUBECL_DEBUG_LOG`), and the set of kernel IDs is identical too.

**KN, negative control.** A scratch build with one changed constant in `wh_polar` must fail both K1 and K2. If it does not, that is a harness failure.

### G · Guards and recoverability

**G1, refusal before mutation, at every layer.** It covers:
- every layer and path in §3.1;
- single requests and batch groups;
- a valid prefix followed by a batch that passes L;
- requests ending at L − 1 and at L, which succeed;
- requests ending at L + 1 (= 2³² − 1), at 2³², which on the shipped kernel is the zero-step defect, and at u64 overflow, which are refused.

| | Pass bound |
|---|---|
| Refused request | An explicit `BeyondSupportedLimit` (session) or `Clock` (ring) error. All of these are equal before and after: the ring step, `checksum_live` of every buffer, the upload, analytic-upload and dispatch counters, the session tick, timeline and player position, and the recorder's event count and final tick. The valid prefix did not run. No kernel was launched (the dispatch counter is unchanged). `halted()` is `None`. |
| The next valid request | Succeeds |
| GN, negative control | The same G1 harness, run against the comparator, detects the missing refusal: the request reaching 2³² − 1 executes. |

**G2, viewer limit behaviour**, on the validation build (choice (a) or (b) in §3.3), at 10k and 1M:
1. **Live runs into the limit.** A live run at 1 period/s and at stress300 stops at exactly tick L and shows the message. `halted()` is `None`.
2. **Inspection.** Inspection and the report export work at L.
3. **Save and reopen.** The saved record validates and ends at L. Reopened, it replays to L with a digest equal to the live run's in each of the five seek modes (incumbent, A2, D, F, A2+D+F).
4. **Moving within the record.** Seeks back to 0, to the middle and to L work. So do a rewind and a cancelled seek near L.
5. **Comparison window.** The comparison window, opened at L and opened before L then run into it, keeps every twin in lockstep at L.
6. **Moon edits.** An edit at L is recorded and replays.
7. **Over-long records.** A record whose events reach beyond L is refused at open with the limit message. Such a record is made by a harness writing a record directly, since no build can produce one.

Evidence: a scripted log of every step, plus screenshots of the message.

### B · Ordinary results unchanged

These are EXP-049's B criteria, with the same forms and counts. The comparator is `c29f913` plus the dump harness only.

| ID | Check | Pass bound |
|---|---|---|
| B1 | The 12 records (M3, confirmation, dev, dev-long) in 5 modes, candidate against comparator. A per-frame `checksum_live` stream for all 60 runs. Exhaustive end-state byte equality (state, positions, velocities, 8 diagnostic words, encounter minimum) for all modes at 10k and 100k, and for incumbent and A2+D+F at 1M. | Every checksum and every compared byte equal. The forms are reported per record, mode and scale, as in EXP-049. |
| B1-live | The viewer's live and stress300 digests from P2's trials | Equal to the comparator's at the same ticks |
| B2 | EXP-044 A0 accuracy | Gates and scales equal to the archived result |
| B3 | The 12 records replay to their archived live digests in every mode | 60 of 60 |
| B4 | EXP-047 V1–V8: `seek-verify --cands A2,A,B,D,F --twins` on the 6 Stage 2 records with `--require-live`; the `replay_modes` tests; the core tests | 18 of 18 runs, 0 mismatches; tests pass |

### P · Cost

| ID | Check | Pass bound |
|---|---|---|
| P1 | EXP-049's P1 cells, with the D3 slope method (windows of 2 and 34 dispatches), pre-declared. ABAB interleaving, ten rounds, 30 samples per build per cell. | The median ratio, candidate over comparator, is ≤ 1.02 in every cell. This is unchanged. |
| P2 | EXP-049's matched viewer checks: 10k seek; 1M live, stress300, seek-long and seek-compare2. Run through `qualify.ps1` with the load gate, 3 trials per build per cell, AB-interleaved. | EXP-049's escalation rules unchanged: 5 more matched trials per escalated cell, pooled; a performance regression only if the pooled 8-trial medians still meet an escalation condition. |

The kernels are identical, so P1 and P2 test only the host additions: one `checked_add` and one comparison per request, plus the viewer's clamp check per frame.

## 5 · Classification and decision

| Class | Evidence |
|---|---|
| Kernel change | K1 or K2 fails |
| Divergence of ordinary results | B1, B1-live, B2 |
| Replay failure | B3, B4, G2 items 3–5 |
| Guard failure | G1, G2 items 1, 2, 6 and 7 |
| Harness failure | A negative control (KN, GN, the feature probe) does not fire, a patch-check violation, nondeterminism, a tool crash, an input failing its SHA-256 |
| Performance regression | P1 > 1.02, or P2 after escalation |

| Outcome | Consequence |
|---|---|
| All pass | ADR-035 proposes W-H as the **mitigation** for EXP-048. EXP-048 is updated to *mitigated, guarded at L; defect unfixed in the kernels*, with its evidence unchanged. The limit is documented in the release notes and `docs/RING-MILESTONES.md`. ADR-033's release claims stand. Epoch-specialized execution remains the future candidate (§7). Merging needs final architectural review. |
| Kernel change | **Stop.** The candidate is not W-H. |
| Divergence of ordinary results or replay failure | **Stop** and report: shipped behaviour is implicated. |
| Guard failure | Not adopted as is. A corrected guard needs a dated addendum before any re-run. |
| Harness failure | No result for that stage. The defect is fixed under a logged deviation and the whole stage is re-run, at most once per stage (EXP-049 §3). |
| Performance regression only | Not adopted as is. With identical kernels, the cause is host code, investigated under a new addendum. |

There is no rescue by re-running beyond the pre-declared P2 escalation and the harness rule. Thresholds do not move.

## 6 · Estimates

**Implementation**, on `claude/exp-050-wrap-guard` after registration:

| Part | Estimate |
|---|---|
| Limit constant, predicate and non-halting `BeyondSupportedLimit`; session checks in recording, unrecorded, playback and seeks; record validation at open | 2–3 h |
| Porting EXP-049's host guards to L without its kernel changes (`RingSim`, `GpuRing`, research paths) | 1–2 h |
| Viewer: clamp and stop, HUD message, inspection line, behaviour after the limit; the validation-build start-tick hook (§3.3 (a)) | 3–4 h |
| G1 and G2 tests (extending `wrap_guards.rs`, a scripted viewer scenario), plus GN | 3–4 h |
| K1 extractor and diff; K2 WGSL capture and diff; KN | 2 h |
| Run script and check, reusing EXP-049's run, check and archive tools; the B1 and B3 record harness ported to the `c29f913` base | 2–3 h |
| Results document, records, ADR-035 draft | 2 h |
| **Total** | **15–20 h of agent time, about 2 sessions** |

The feasibility assessment estimated 4–6 h for W-H. That covered the guard alone. This protocol adds the recoverable viewer behaviour, record validation, kernel-identity proof and the full B/P re-verification.

**GPU occupancy**, exclusive and claimed in the vault:

| Stage | Estimate |
|---|---|
| G1, GN | 10 min |
| G2 (validation viewer, 10k and 1M) | 15 min |
| K2 WGSL captures (both builds) and KN | 10 min |
| B1/B3 (both builds; 3.5 min in EXP-049) | 5 min |
| B2 | 1 min |
| B4 | 25 min |
| P1 (D3 slope; 4.5 min in EXP-049's rerun) | 5 min |
| P2, 3 rounds (36 min in EXP-049) | 40 min |
| **Nominal** | **about 1 h 50 min** |
| With every P2 cell escalated | about 3 h |

**Ceiling: 3.5 h.** A stage does not start past it, and the experiment stops for review.

## 7 · Epoch-specialized execution: the preferred future candidate

`docs/validation/phase-wrap-options-feasibility.md` (`aa9bc9e` on `claude/exp-049-wrap-fix`) found epoch-specialized execution feasible:
- The incumbent kernels run every dispatch ending at or below L. EXP-049's corrected kernels run from 2³² − 1 on.
- The choice is made on the host from absolute ticks.
- At `c29f913` the incumbent never writes diagnostic word 7, so no conversion is needed at the transition.

It is preserved as the preferred route to *resolving* EXP-048.

**Reopening conditions.** Any one of these reopens it under a new registration that cites the feasibility assessment:
1. A feature, workload or record needs a session beyond tick L.
2. A shipped rate or mode can reach L within 24 h of wall time, for example a faster stress mode or more steps per frame.
3. A real session hits the limit, as reported by a user or seen in telemetry.
4. A change to the ring kernels already requires seek requalification, so specialization can share that cost.
5. A CubeCL or driver change makes a persistent pipeline cache or comptime shader identity cheap to establish.

**Carried into that registration:**
- P1's ≤ 1.02 ceiling.
- EXP-049's correctness criteria.
- A registered decision, made before any run, on whether P1 covers epochs past 2³².
- Measurements of compile latency, first-use stalls and device memory.

## 8 · Order of work after approval

1. Reviewer decisions:
   - viewer validation build (a) or tests only (b), §3.3;
   - ADR numbering;
   - whether P2 stays required. It is recommended, because the viewer's frame loop changes.
2. Seal this protocol and add the EXP-050 record (`preregistered`). Index, check and commit. Reserve EXP-050 and ADR-035 in the vault.
3. Implement on this branch. Fmt, clippy and the workspace tests with GPU required, all before any registered stage.
4. Claim the GPU. Run K, G, B and P in that order. Archive under `research/archive/EXP-050/`, failures included.
5. Results, the EXP-050 record and the ADR-035 draft. Stop for final architectural review. No merge, push or closing of EXP-048 before it.

`claude/exp-049-wrap-fix`, its evidence and every other branch stay as they are.
