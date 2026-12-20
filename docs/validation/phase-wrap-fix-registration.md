# EXP-049 · Registration addendum

**Status: registered, 20 December 2026.** Sealed with Codex's final corrections (R1a, R1c, N2, B1, G1), before any implementation. This addendum registers EXP-049 under the sealed proposal [phase-wrap-fix-protocol.md](phase-wrap-fix-protocol.md) (`43efe0a`). It records Codex's architectural review of that proposal (A1–A5 and the additional validation requirements) and fixes every choice the proposal left open. Where this addendum and the proposal differ, this addendum governs. After Zach's final review, it is sealed and committed **before any implementation**. EXP-049 keeps its existing registration workflow; Research Infrastructure 2.0 will apply prospectively, not to this experiment.

Comparator revision: `c29f913`, main after ADR-033. Branch: `claude/exp-049-wrap-fix`.

## 1 · Final design

### A1 · Loop: W-K

- **Change:** in `wh_polar` only, the loop becomes `let steps = k1 − k0` (wrapping u32) and `for j in 0..steps { let k = k0 + j; … }`. The closing kick fires on `j + 1 == steps`, and the zero-step test becomes `steps == 0`.
- **Unchanged:**
  - the host split at `room = 2³² − step mod 2³²` and `cosmos_core::replay::dispatches`;
  - the dispatch bound `MAX_DISPATCH_STEPS = 2³¹ − 1`;
  - zero-step behaviour: drawable refresh only, no half kick;
  - the order and form of every floating-point operation, and the u32 forms of `turn0 + k·rate` and `(k + 1 − mbase)·4`.
- **Fused path:** batches that reach a multiple of 2³² keep going through `RingSim::advance` to this kernel. `wh_polar_replay`'s loop is not changed (W-K′ is not adopted).

### A2 · First-encounter encoding: absolute high word in word 7

Let S be the first-encounter step (absolute, u64) and (w₄, w₇) the diagnostic words 4 and 7.

| State | (w₄, w₇) |
|---|---|
| No encounter yet (unchanged initial values: `diag0` sets w₄ = `u32::MAX` and leaves w₇ = 0) | (MAX, 0) |
| S = 2³² − 1 (the one step whose natural encoding equals "unset") | **(0, 0)** |
| Any other S | (S mod 2³², ⌊S / 2³²⌋) |

**Proof that the encoding is bijective over the supported domain.** Every kernel records `S = k + 1` after the drift of step k, with k ≥ k0 ≥ 0. So S ≥ 1: first encounters are one-based. This holds in `wh_polar`, `wh_polar_replay`, and the guarded `wh_cartesian` and `wh_polar_x`.

The host bounds every clock with `checked_add` on u64, so S ≤ 2⁶⁴ − 1. On S ∈ [1, 2⁶⁴ − 1], the natural map S ↦ (S mod 2³², ⌊S/2³²⌋) is injective. Its image avoids (0, 0), because that would be S = 0. Exactly one point maps to the unset pair (MAX, 0): S = 2³² − 1.

Sending that point to the unused (0, 0) therefore gives an injective map into all pairs except (MAX, 0), and (MAX, 0) stays the unique unset state. No "+1" is applied to the high word, so nothing overflows: ⌊S/2³²⌋ ≤ 2³² − 1. Codex's assumption holds, and the D-H fallback with a supported limit is not needed.

**Kernel rule** (both `wh_polar` and `wh_polar_replay`):
- **Unset test:** `w₄ == MAX && w₇ == 0`. In every reachable state it gives the same truth value as the old `w₄ == MAX` test, except at the exceptional step.
- **New uniform:** `khi = (k0 >> 32) as u32`. At the encounter, `lo = k + 1` (wrapping), and `hi = khi + carry`, where `carry = 1` exactly when `k0_lo + j + 1` overflows u32.
- **Store:** `(0, 0)` if `hi == 0 && lo == MAX`, otherwise `(lo, hi)`.

**Ordinary bytes preserved.** For every S < 2³² − 1, which covers every run so far, w₇ stays 0 and w₄ = S, exactly as at `c29f913`. Diagnostic words 0–7 are therefore byte-identical outside the boundary, and **B1 needs no encoding adjustment**: all eight words must match bit for bit. Word 6 stays reserved for X-D. Host decoding comes from a new `RingSim::first_encounter_steps()` → `Option<u64>` per tracer; `read_diag` is unchanged.

### A3 · Guards

- **Clock validation before mutation:**
  - `RingSim::advance` and `advance_batches` validate the **whole request** (the sum of all batches, with `checked_add` from the current step) before any upload, launch or assignment, and return an error with the state untouched. The session layer does the same for its batch, tick and timeline accounting before it calls the backend.
  - `advance` asserts 1 ≤ each dispatch ≤ `MAX_DISPATCH_STEPS`.
  - `replay_run` asserts that its run does not reach a multiple of 2³².
- **Unfixed paths refuse before the earliest unsupported boundary**, S = 2³² − 1, the sentinel collision. Any dispatch on these paths with k1 ≥ 2³² − 1 returns an explicit error before mutation:
  - `GpuWh::run` (Cartesian and polar benchmark variants);
  - `lab.rs`, where the existing assert is tightened from < 2³² to ≤ 2³² − 2;
  - `RingSim` running an experimental `wh_x` kernel (`self.kernel.is_some()`).
- These guards are exercised by tests (G1, below).

### A4 · Cross-build comparator

- **Comparator tree:** `c29f913`, exported with `git archive`, plus one patch adding only the dump harness: a new `cosmos-bench` subcommand `wrapcmp dump` and its module. It uses only APIs public at `c29f913`: `RingSim::step`, `advance`, `advance_batches`, `set_moon_gm`, `encounter_radius`, `snapshot`/`restore`, `checksum_live`, and `read_state`/`read_diag`/`read_outputs`.
- **Patch check:** `git apply --stat` must list only `crates/cosmos-bench/src/main.rs` (subcommand registration) and `crates/cosmos-bench/src/wrapcmp.rs`, with no `Cargo.lock` change. The patch file, its SHA-256 and that stat are archived. The fixed build runs the identical `wrapcmp` source, byte-compared to the patch.
- **Builds:** each is built `--release --locked` in its own target directory, and both binaries' SHA-256 values are recorded.
- **Capture coverage (B1):**
  - **Records:** the 12 records (3 archived Milestone 3, 3 development short, 3 development long, 3 confirmation), each replayed from tick 0 in 5 dispatch modes:
    - incumbent: `advance` per batch;
    - A′ (shared window);
    - D (skip draw);
    - F (fused);
    - A′+D+F, the dispatch pattern of the ADR-033 default. B changes only backward seeks and A is inactive under F.
  - **Chunking:** batches are split at edits and grouped per mode by the seek budget `SeekCandidates::budget(n, 1)`, exactly as one seek frame groups them.
  - **Per capture:** `checksum_live` (u64 over state, diagnostics, encounter minimum and outputs) after every chunk.
  - **Raw dumps:** at the end of every record and mode at 10k and 100k, and at 1M in the incumbent and A′+D+F modes. Wherever the checksums of the two builds first differ, a raw dump is taken in both builds and the run stops; the differing buffers and words are then classified (§3).
  - **Offset controls:** S₀ ∈ {2³⁰ − 8, 2³¹ − 8}, N ∈ {1,024, 100,000}, two moons, and the four proposal schedules, with a raw dump after every batch.
- **Volume:** about 4 × 10⁵ checksum captures per build, about 3.5 MB of binary streams per build. Raw dumps take about 2.1 GB of scratch in `target/exp-049/`; the disk has 297 GB free. The archive holds the checksum streams (xz), a SHA-256 for each raw dump, diff reports and the patch: under 25 MB. Raw dumps stay outside Git.
- **Runtime:** about 6 minutes of GPU time per build at 1M, 1.5 at 100k and 1 at 10k, so about 17 minutes for both builds. This assumes about 1 ms per 1M capture (a 405 µs dispatch, the checksum and one sync) and about 0.25 ms per capture at 10k.

### A5 · Boundary access

- **`RingSim` level:** the clock is placed through the public `RingSim::step`, as EXP-047 W did.
- **Session level:** a `#[doc(hidden)]` hook `GpuRing::rebase_for_validation(s0)` exists only with the `validation` cargo feature. That feature is enabled only for `cosmos-bench` builds used by EXP-049 and never for `cosmos-viewer`, which a `cargo tree -e features` check in the tests confirms. The hook re-bases a replay session at S₀: it sets the ring step, the timeline origin and the tick-0 snapshot. R3 uses it to exercise cancellation, snapshot restoration, edits and comparison twins across the boundary.

## 2 · Criteria (final)

### R · Correctness at the boundary (fixed build)

Offsets 2³² − 8, 2³² − 1, 2·2³² − 8 (boundary) and 2³⁰ − 8, 2³¹ − 8 (controls). N ∈ {1,024, 100,000}. Moon nominal (G·m 1e-5) or edited (1e-3). Four schedules.

| ID | Check | Pass bound |
|---|---|---|
| R1a | **Exact step execution, bitwise.** With the moon's G·m = 0, the kicks are exactly zero and the drift does not depend on k, so state (δr, u, w, φ) after n claimed steps does not depend on the start offset or on the split. Each boundary run is compared with the same n steps at the 2³⁰ − 8 control. **Population:** an eccentric population, the release fixture's positions with seeded tangential velocity factors in [0.9, 1.1] (e up to about 0.2), so that every drift changes the residual state. **Preconditions** (a failure of either is a harness failure): the boundary and control rings start from bitwise-identical state buffers, read back before the first step; and in a single-step control run, every tracer's state changes bitwise at every one of the 16 steps. | Zero differing bits in state and in the iteration sum, worst iteration count and failure counters, for every boundary offset and schedule, and for n ∈ {1, 2, 8, 16}. |
| R1b | Moon on: EXP-047 W2 against the CPU f64 reference | Max \|Δr\| and \|Δv\| at most 10× the controls' maximum for the same schedule, N and moon. |
| R1c | Counter continuity (W3), per counter | **Moon off:** exact, as R1a. **Moon on**, per tracer over each boundary run of n executed steps, against expectations justified independently of any GPU run: (i) failures add 0. This is justified because every tracer is bound at S₀ (negative specific energy in the CPU reference's state), so the residual drift's square-root argument stays positive and Newton converges within its limit, as in every control. (ii) The iteration sum adds between n and 16·n, because each converged drift takes 1 to `MAX_NEWTON` = 16 iterations, and the worst iteration count stays ≤ 16. (iii) Encounter steps add exactly n when the radius exceeds the largest tracer–moon distance (checked in the reference), and exactly 0 at 1e-9 r₀. Per-step iteration distributions are reported descriptively. |
| R1d | Split (W4) | The GPU dispatch sequence equals `dispatches()`. |

**Negative controls**, which must fire, or the run is a harness failure (§3):

| ID | Injected defect | Must be detected by |
|---|---|---|
| N1 | Skipped step: the harness claims n steps and dispatches n − 1 (moving `RingSim::step` by one without a dispatch) | R1a (differing state bits) and R1b at G·m 1e-3 |
| N2 | Missing closing kick: a harness-only copy of the fixed kernel with the closing half kick removed, compiled into `cosmos-bench` and never into `cosmos-gpu` | **R1b at G·m 1e-3** (bound exceeded: physical divergence). This is required. R1c's response is recorded descriptively, and counter divergence is not required. |
| N3 | The real defect: the `c29f913` comparator build run at the boundary offsets | R1a, R1b and R1c, as EXP-048 reported |
| N4 | Extra step: n + 1 dispatched while n are claimed | R1a |

### R2 · First-encounter diagnostic (fixed build)

Encounters are made deterministic by the diagnostic radius. With `encounter_radius` larger than the largest tracer–moon distance in the fixture (10 r₀ is expected; the harness checks this before use), every step is an encounter, so the first hit falls on the first executed step and can be placed exactly by the start offset. With 1e-9 r₀, no step is. A tracer subset with the nominal radius gives the realistic mix.

| ID | Case | Pass bound |
|---|---|---|
| R2a | First hit at S ∈ {2³² − 2, 2³² − 1, 2³², 2³² + 1, 2·2³² − 2, 2·2³² − 1, 2·2³², 2·2³² + 1}, in single-step and multi-step dispatches and in the fused path wherever it may run | The decoded S equals the target exactly. At S = 2³² − 1, (w₄, w₇) = (0, 0). Elsewhere, (S mod 2³², ⌊S/2³²⌋). |
| R2b | Prior encounter: first hit before the boundary, then encounters across it | The first-encounter words never change after the first hit. The encounter count increases by exactly 1 per encountering step. |
| R2c | Repeated encounters through both wraps | As R2b. Encounter steps equal the number of steps run with the 10 r₀ radius. |
| R2d | No encounter (1e-9 r₀) across both wraps | (w₄, w₇) stays (MAX, 0). Decodes to "none". |
| R2e | Seeded counter rollover: iteration sum, failures and encounter steps seeded to `u32::MAX − 3` through a validation-feature hook before a boundary run | Each counter wraps modulo 2³² exactly as the u32 arithmetic of the same increments predicts. The first-encounter words are unaffected. |
| R2f | Encoding round trip, host-side: the decode of the encode is the identity on S ∈ {1, 2, 2³² − 2, 2³² − 1, 2³², 2³² + 1, 2⁶³, 2⁶⁴ − 1} and on 10⁶ seeded random S, and "unset" decodes to none | Exact. |

### R3 · Session paths across the boundary (fixed build, validation feature)

Session at S₀ = 2³² − 600 on a recorded schedule that crosses the boundary, in each of incumbent, A′, D, F and A′+A+B+D+F. These cases cover cancellation, snapshot restoration, edits and comparisons:

1. Every landing on a 64-point grid that spans the boundary equals linear playback (bitwise, same build).
2. A seek cancelled at 16 seeded points across the boundary lands equal to a direct seek to the cancel tick.
3. A backward seek with B restore (snapshot at S₀) lands equal to linear playback.
4. Moon edits at 2³² − 2, 2³² and 2³² + 3 land and replay identically in every mode.
5. Comparison twins (the no-moon control and the unedited twin) stay in lockstep across the boundary, and each equals its standalone replay.
6. The end state meets R1b's bound against the CPU reference.

### B · Identity outside the boundary (unchanged from the proposal)

| ID | Check | Pass bound |
|---|---|---|
| B1 | Cross-build identity (A4 coverage) | Every checksum equal, and zero differing bytes in state, outputs, encounter minimum and **all eight diagnostic words** wherever raw buffers are compared. The two forms are reported separately (table below). |
| B2 | EXP-044 A0 | `research/archive/EXP-044/accuracy.json` `gates` and `scales` reproduced exactly. |
| B3 | Replay digests | The 12 records replay to their live digests in every B1 mode. |
| B4 | EXP-047 V1–V8 | `seek-verify --cands A2,A,B,D,F --twins --require-live` on the 6 Stage 2 records, `replay_modes` and the core tests pass. |

**B1 verification forms.** Checksum agreement and exhaustive byte equality are distinct claims. `checksum_live` is a 64-bit wrapping sum of bijectively mixed words: any single changed word changes it, but several changes can cancel. Checksum agreement is therefore reported as agreement, not as byte equality. Every planned capture is kept.

| Checkpoint | Checksum | Exhaustive byte comparison |
|---|---|---|
| Every chunk end, 12 records × 5 modes, both builds | yes | no |
| Record end at 10k and 100k, every mode | yes | yes: state, outputs, encounter minimum, diagnostics |
| Record end at 1M, incumbent and A′+D+F modes | yes | yes |
| Record end at 1M, A′, D and F modes | yes | no |
| Offset controls (2³⁰ − 8, 2³¹ − 8), after every batch | yes | yes |
| First checksum mismatch in any run, if one occurs (both builds) | yes | yes (classification) |

The results report gives the count of each form per record, mode and scale.

### G · Guards

| ID | Check | Pass bound |
|---|---|---|
| G1 | Each A3 guard, given a request that reaches S = 2³² − 1 (unfixed paths) or overflows u64 (all paths). Validation covers **the whole requested operation before any part of it runs**: multi-batch `advance_batches` and the session's batch, tick and timeline accounting. Each guard is tested with **a valid prefix followed by an overflowing batch**, as well as with a single overflowing request. | An explicit error is returned, and nothing changed: the ring step, `checksum_live` of every buffer, the upload, analytic-upload and dispatch counters, and the session tick and timeline position are equal before and after the refused call. The valid prefix was not executed. |

### P · Cost

| ID | Check | Pass bound |
|---|---|---|
| P1 | Headless device time, fixed against `c29f913`, interleaved ABAB, 30 repeats per cell: one-step `wh_polar` at 10k, 100k and 1M; fused 1,024-step dispatches at 10k, 100k and 1M; F's 241-step frame at 1M | The median ratio (fixed/frozen) is ≤ 1.02 in every cell. |
| P2 | Matched viewer checks, fixed against the `c29f913` viewer, AB-interleaved through `qualify.ps1` with the load gate, 3 trials per build per cell. Cells: 10k seek, 1M live, 1M stress300, 1M seek-long and 1M seek-compare2. All on the default configuration A′+A+B+D+F and the archived and confirmation records. | **Escalation** (fixed before the run) if, in any cell: the fixed median frame p95 > frozen × 1.05 + 0.1 ms; or (seek cells) the fixed median seek rate < frozen × 0.95; or (live, stress300) periods/s < frozen × 0.99; or any K check or release floor fails in fixed where it passes in frozen. An escalated cell gets 5 more matched trials per build, run once and **pooled** with the first 3. It is a performance regression if the pooled 8-trial medians still meet an escalation condition. |

## 3 · Classification and decision

Every failure is classified before it is acted on:

| Class | Evidence | Examples |
|---|---|---|
| **Physical divergence** | State or drawable bits differ, or a reference bound fails | R1a/b/c/d, R3 item 6, B1 (state, outputs, encounter minimum), B2 |
| **Diagnostic discrepancy** | State identical, diagnostics differ or decode wrongly | R2, B1 diagnostic words only |
| **Replay failure** | Landing, cancel, restore, twin or digest mismatch | R3 items 1–5, B3, B4 |
| **Harness failure** | A test cannot be believed: a negative control does not fire; the comparator patch touches more than the dump harness; the same build gives two different results; a tool or build crashes; inputs fail their SHA-256 | N1–N4 not firing, an A4 patch-stat violation, nondeterminism |
| **Performance regression** | P1 above 1.02, or P2 regression after escalation | P1, P2 |

| Outcome | Consequence |
|---|---|
| All of R, B, G and P pass | ADR-034 proposes adoption. EXP-048 is closed as fixed. ADR-033's release claims stand unchanged, and ADR-009 is cross-referenced. |
| Physical divergence at the boundary (R) | Not adopted, and EXP-048 stays open. W-H (an explicit host refusal before 2³² − 1) is proposed instead as a separate host-only change, with its own G1, B1, B3 and B4. |
| Physical divergence outside the boundary (B1 state or outputs, B2) | The change alters ordinary physics: **stop** and report. This is not a defect fix, and adopting it would need accuracy and release re-qualification. |
| Diagnostic discrepancy only | Not adopted as is. Report the failing case. A corrected encoding needs a new dated addendum before any re-run, because the decode or kernel rule changes. |
| Replay failure | Not adopted. Report it, and stop if it is outside the boundary (B3, B4), since that implicates shipped behaviour. |
| Harness failure | **No result** for that stage. The defect is fixed under a logged deviation, and the **whole stage** is re-run (at most once per stage). A second harness failure in the same stage stops the experiment for review. |
| Performance regression only | The fix is correct but not cost-neutral. ADR-033's seek timing would need re-qualification under a new protocol before adoption. W-H is proposed meanwhile. |

There is no rescue by re-running: apart from the pre-declared P2 escalation and a harness-failure re-run, every result stands as measured.

## 4 · Estimates

**Implementation**, all on `claude/exp-049-wrap-fix` after sealing:

| Part | Estimate |
|---|---|
| Kernel changes (W-K loop; A2 rule and `khi` in two kernels) and host decoding | 2–3 h |
| A3 guards and G1 tests | 1–2 h |
| `wrapcmp` dump and compare tool, comparator export, build and patch check | 3–4 h |
| R1/R2 harness, extending `seek-stage0 wrap`: moon-off identity, negative controls N1–N4, deterministic encounters, counter seeding | 3–4 h |
| R3 session harness and the validation feature hook | 2–3 h |
| P1 timing tool and the P2 runner (matched viewer through `qualify.ps1`, using `-Viewer` for the `c29f913` build) | 1–2 h |
| Results document, records and ADR-034 draft | 2 h |
| **Total** | **14–20 h of agent time, about 2–3 sessions** |

**GPU occupancy**, exclusive and claimed in the vault:

| Stage | Estimate |
|---|---|
| Builds (fixed, comparator, viewer pair) | 15 min, CPU-bound |
| R1–R3 and negative controls (mostly CPU reference; GPU lightly used) | 30–40 min |
| B1 (A4) | 17 min |
| B2 accuracy | 10–15 min |
| B3 | within B1 |
| B4 seek-verify (7 min in Stage 2) plus `replay_modes` and core tests | 12 min |
| P1 | 5 min |
| P2 | 30 trials at about 55 s plus baselines: 30 min; with full escalation of every cell, up to 50 more |
| **Total** | **about 2 h nominal; ceiling 3.5 h** |

**Experimental budget:**
- One run of each stage.
- At most one harness-failure re-run per stage.
- P2 escalation as pre-declared.
- GPU time ceiling of 4 h. Reaching it stops the experiment for review.
- No additional repeats, cells or criteria without a new dated addendum.

## 5 · Order of work after sealing

1. Seal and commit this addendum. Update the EXP-049 record (status in progress, evidence includes this file).
2. Implement A1–A5, the guards and the harness. Workspace tests, fmt and clippy must be clean. Commit.
3. Claim the GPU. Then run, in order: G1 and R (with negative controls first), B1, B3, B2, B4, P1, P2. Archive each stage under `research/archive/EXP-049/` as it completes, failures included.
4. Write the results, classification and decision. Draft ADR-034 as proposed. Release the GPU and stop for Zach.
