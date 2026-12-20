# EXP-049 · Proper fix of the EXP-048 2³² wrap defect (protocol)

**Status: proposed, awaiting architectural review.** Nothing in this protocol has been implemented or run. Zach approved drafting it during EXP-047 (Amendment 2, point 9: "a proper wrap fix, including diagnostic continuity and bitwise verification outside the defective boundary"). The first draft was `bba3086` (19 December 2026). This revision of 20 December 2026 accounts for ADR-033, which made the fused seek path the viewer's default. **Registration** is a dated addendum, `phase-wrap-fix-registration.md`, committed after the review and before any implementation. It records the choices marked *Review* below and any change to the criteria. This document is sealed as proposed and stays unchanged.

**IDs.** EXP-049 is this experiment, and ADR-034 is reserved for its adoption decision. Both are posted in the vault handoff log; no branch, record or note used either ID. Work happens on the local branch `claude/exp-049-wrap-fix`, cut from main `c29f913`.

**Defect.** Described in [phase-wrap-defect.md](phase-wrap-defect.md) (EXP-048). A `wh_polar` dispatch whose last step reaches a multiple of 2³² receives `k1 as u32 = 0 < k0` and runs no steps. It applies one unmatched half kick, while the host clock advances by the full count. `enc_first` stores `k + 1` as a u32, so a first encounter at m·2³² − 1 collides with the "none" sentinel, and one at m·2³² reads 0. It is reachable after about 1.1 × 10⁸ moon periods, about 4.2 days at the viewer's 300 periods/s. No record, experiment or release claim reaches it.

## Question and predictions

Can the ring physics be changed so that every claimed step runs across a multiple of 2³², and the first-encounter diagnostic is unambiguous beyond 2³² steps, while every dispatch that does not touch the boundary stays bit-for-bit identical to the shipped build (`c29f913`)?

- **P-loop.** Looping the frozen kernel on the wrapping u32 step count runs every claimed step. GPU u32 arithmetic wraps, so the turn clock, the ephemeris index and the closing-kick test stay correct across the wrap without host changes.
- **P-bits.** Ordinary dispatches stay bitwise identical. This is measured, not assumed, because the generated loop changes.
- **P-cost.** The loop change costs nothing measurable, within 2% of device time.

## What the code does now (`c29f913`)

| Path | Wrap behaviour |
|---|---|
| `RingSim::advance` → `wh_polar` (live runs, incumbent seeks, and any batch the fused path routes back) | Splits at `room = 2³² − step mod 2³²`, so a dispatch ends exactly at m·2³². That dispatch is defective. `cosmos_core::replay::dispatches` mirrors the split. |
| `RingSim::advance_batches` → `wh_polar_replay` (A′, D, F: the ADR-033 default) | A batch that is 0 steps, longer than 1,024 steps (`FUSE_MAX_STEPS`), or reaching a multiple of 2³² goes to `advance`. Fused runs never contain the boundary, but they carry the same u32 `enc_first` encoding and absolute u32 batch ends. |
| B (tick-0 snapshot restore) | Copies whole buffers. Correct whatever the diagnostic layout is. |
| `GpuWh` benchmark path (`wh.rs`), `lab.rs`, `wh_x.rs` experimental kernels | Truncate step indices to u32 with no guard; `lab.rs` asserts. Not on any release path. |
| Diagnostics, `DIAG_U = 8` words | Words 0–5 are in use. **Word 6 is used by the experimental X-D kernel** (`RingSim::fallbacks`), so the first draft's "free word 6" was wrong. Word 7 is free. |
| Record live digests | State and moon mass only (`state_digest`). A change to the diagnostic encoding does not change any record's digest. |

## Architecture choices (*Review*)

### A1 · Loop (recommended: W-K)

| Option | Change | Consequence |
|---|---|---|
| **W-K** | In `wh_polar` only: `let steps = k1 − k0` (wrapping u32), `for j in 0..steps { let k = k0 + j; … }`, closing kick on `j + 1 == steps`, zero-step test on `steps == 0`. The host split and `dispatches()` are unchanged. | Fixes the loop for every caller of `advance`, including the fused path's routed batches. The kernel text changes, so B1 must show identical bits everywhere else. |
| W-K′ | W-K and the same loop form in `wh_polar_replay`, allowing fused runs across the boundary. | More kernel change for no workload benefit. Not recommended. |
| W-H | Host guard only: `advance`, `dispatches()` and `Session` return an explicit error before reaching a multiple of 2³². | No kernel change. Runs longer than 2³² steps become impossible instead of wrong. This is the fallback if W-K fails. |

### A2 · First-encounter diagnostic (recommended: D-H)

| Option | Encoding | Consequence |
|---|---|---|
| **D-H** | Word 4 keeps `(k + 1) mod 2³²`, as now. **Word 7 = high word of `k + 1`, plus 1**, written on the first encounter, with 0 meaning none. The "first encounter yet?" test moves from `word 4 == u32::MAX` to `word 7 == 0`. Both kernels take one new uniform, `khi = k0 >> 32`, and the high word is `khi`, or `khi + 1` when `k + 1` wraps to 0. `RingSim` exposes the 64-bit first step. | Words 0–6, state, outputs and the encounter minimum are unchanged for ordinary dispatches. Word 7 changes from 0 to 1 in runs with an encounter, by design. Both kernels' signatures change. |
| D-M | No layout change. Document word 4 as `(k + 1) mod 2³²`, and accept the sentinel collision at m·2³² − 1. | Minimal, but it leaves a known ambiguity, which the approval rules out ("proper fix"). Not recommended. |
| D-64 | Two new words for a 64-bit step. | Needs `DIAG_U = 9` or the use of word 6, which conflicts with X-D. That changes every buffer size, snapshot and keyframe. Rejected. |

### A3 · Guards on unfixed paths (recommended)

- `advance` and `dispatches()` assert 1 ≤ steps ≤ `MAX_DISPATCH_STEPS` (2³¹ − 1). This is already true; the assertion makes it explicit.
- `GpuWh::run`, `lab.rs` and `RingSim` with an experimental `wh_x` kernel return an error, or panic in test code, on any dispatch that would reach a multiple of 2³². They are research paths and are not fixed here.
- The fused path's routing of boundary batches to `advance` stays, and gains an assertion in `replay_run` that no run reaches the boundary.

### A4 · Frozen comparator (recommended: cross-build)

B1 compares the fixed build with the shipped build, `c29f913`. The comparator is exported with `git archive` and built in its own target directory, as the EXP-047 incumbent control was. Both builds run identical schedules from identical starting buffers, dump raw readbacks to files, and a comparator tool diffs them bit by bit.

`c29f913` has no dump tool. The comparator build is therefore `c29f913` with only the new `cosmos-bench` dump subcommand applied. B1 places the clock through the public `RingSim::step`, as EXP-047 W did, so the comparator needs no change to `cosmos-gpu` or `cosmos-core`. `git diff --stat c29f913` for the comparator tree must list only `cosmos-bench` files, and the diff is archived with the results.

The alternative was a verbatim copy of the old shader kept in the test binary. It is rejected because it could drift from what actually shipped.

### A5 · Test access to the boundary

No record starts near 2³², and replaying 2³² steps is impractical.

- **`RingSim` level** (R1, R2, B1, and R3's `advance_batches` modes): the clock is placed through the public `RingSim::step` (k is absolute, so the turn clock and ephemeris follow), exactly as EXP-047 W did. No new code is needed.
- **Session level** (R3's seek landings and B restore): a `#[doc(hidden)]` validation hook on `GpuRing` re-bases a replay session at S₀. It sets the ring's step, the session's timeline origin and the tick-0 snapshot at S₀, so that a "backward seek to the start" restores S₀ and replays across the boundary. The hook exists only in the fixed build, and the production entry points never call it.

## Fixture and references

- Release fixture (seed 20261217); N = 1,024 and 100,000 tracers. Nominal moon (G·m 1e-5), and the moon edited to 1e-3 on both sides of the boundary.
- **Independent reference:** CPU f64 `WhTracers` (Cartesian universal-variable drift and kicks), started from the GPU's Cartesian outputs, as in EXP-047 W1–W4. It shares only the moon's two-body solution with the GPU. Agreement with any GPU build at the boundary is not evidence.
- **Encounter reference:** the CPU closest-approach test over the same segments in f64, with the diagnostic radius set to 0.5 so encounters occur near the boundary.
- **Offsets:** S₀ ∈ {2³² − 8, 2³² − 1, 2·2³² − 8}, with controls at {2³⁰ − 8, 2³¹ − 8}.
- **Schedules:** one 16-step batch; sixteen 1-step batches; 4 | 4 | 8; a 2-step dispatch from 2³² − 1. For the fused path, the recorded batch mixes from the EXP-047 V6 schedules, placed so that one batch reaches the boundary.

## Criteria (fixed at registration)

| ID | Check | Pass bound |
|---|---|---|
| R1 | EXP-047 W1–W4 at every boundary offset, schedule, N and moon | W1: every claimed step runs (per-step Newton iteration sums increase by at least N per step). W2: the max \|Δr\| and \|Δv\| against the reference are at most 10× the controls' maximum for the same schedule. W3: iteration, failure and encounter counters are continuous with the reference step count. W4: the GPU dispatch split equals `dispatches()`. |
| R2 | First encounter across the boundary (D-H) | The 64-bit first step equals the reference's for first encounters placed at m·2³² − 1, m·2³², m·2³² + 1 and near 2·2³². "None" is reported only when the reference has none. |
| R3 | Session paths across the boundary (A5), at S₀ = 2³² − 600 | For each of the incumbent mode, A′, D, F and A′+A+B+D+F: every landing equals linear playback (bitwise, same build); a backward seek with B restore lands equal to linear playback; the end state meets R1's W2 bound against the reference. |
| B1 | Bitwise identity with `c29f913` outside the boundary (A4) | Zero differing bits in state, outputs, encounter minimum and diagnostic words 0–6, and word 7 as D-H specifies, over: the EXP-047 V6 schedules; the 3 archived Milestone 3, 6 development and 3 confirmation records replayed in every seek mode; and the controls at 2³⁰ − 8 and 2³¹ − 8. |
| B2 | EXP-044 A0 | `qualify accuracy` reproduces `research/archive/EXP-044/accuracy.json` `gates` and `scales` exactly. |
| B3 | Replay digests | The same 12 records replay to their live digests. |
| B4 | EXP-047 V1–V8 at the fixed build | `seek-verify --cands A2,A,B,D,F --twins --require-live` on the 6 Stage 2 records passes, along with `replay_modes` and the core tests. |
| P1 | Device-time non-regression, headless | One-step `wh_polar` dispatches, and fused dispatches at `FUSE_MAX_STEPS` = 1,024 steps and, at 1M, at F's 241-step frame budget, fixed against `c29f913`, interleaved, 30 repeats per cell at 10k, 100k and 1M. The median ratio must be ≤ 1.02 in every cell. |
| P2 | Viewer seek smoke (exploratory; reported, not a criterion) | One `seek` trial per scale on the default configuration. |

## Decision

| Outcome | Consequence |
|---|---|
| R1–R3, B1–B4 and P1 pass | ADR-034 proposes adopting the fix and closes EXP-048 as fixed. ADR-033's release claims stand unchanged, because ordinary bits and cost are unchanged. ADR-009 is cross-referenced. |
| R1, R2 or R3 fails | The fix is not adopted, and EXP-048 stays open. W-H (an explicit refusal) is proposed in its place as a separate, host-only change, with its own bitwise check (B1, B3 and B4). |
| B1, B2, B3 or B4 fails | The change alters ordinary physics bits. It is not a defect fix: stop, and report before any further work. Adopting it would need its own accuracy and release re-qualification. |
| P1 fails, everything else passes | The fix is correct but not cost-neutral, and ADR-033's seek timing would need re-qualification under a new protocol before adoption. W-H is proposed meanwhile. |

## Procedure

1. **Architectural review** (now): Zach, with Codex, fixes A1–A5 and any change to the criteria.
2. **Registration addendum:** `phase-wrap-fix-registration.md` records the reviewed choices, it is sealed, and the EXP-049 record is updated. No code is written before this commit.
3. **Implementation** on `claude/exp-049-wrap-fix`, covering the kernel and host changes, the A5 session hook, the dump and comparator tool, and the tests. The verification harness extends `cosmos-bench seek-stage0 wrap`.
4. **Verification runs** in the order R, B, P. Each run's outputs are kept, failures included, under `research/archive/EXP-049/`. A failure is reported as it is, with no rescue by re-running.
5. **Report and decision:** a results document, the EXP-049 record and ADR-034 (proposed). Then stop for Zach.

## Out of scope

- Any change to Δt, the integrator, thresholds or the record format.
- Fused runs across the boundary (W-K′).
- Fixing the experimental `wh_x` and `lab` kernels or `GpuWh` (A3 only guards them).
- Re-running Milestone 3 or EXP-047 confirmatory trials.
- Records longer than 2³² steps as a workload. No workload produces them, and the boundary is reached through A5.

## Prior observations disclosed

The author ran EXP-047 Stage 0 W, wrote EXP-048 and its first-draft protocol (`bba3086`), and read the code paths listed above for this revision. Nothing about any fixed kernel has been built or measured.
