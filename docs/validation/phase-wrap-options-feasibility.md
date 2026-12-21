# Wrap defect: feasibility of W-H, EXP-049 requalification and epoch-specialized execution

Status: feasibility assessment, 2026-12-20. Codex asked for it after accepting EXP-049's mixed classification. It contains no implementation, no GPU measurements and no registration. It is based on reading the code at c29f913 (ADR-033, shipped) and on `claude/exp-049-wrap-fix` at 1419131. EXP-048 stays open, and EXP-049's evidence, thresholds and deviations are unchanged.

## Starting point

- **EXP-048.** A dispatch ending at a multiple of 2³² executes no steps. The first-encounter word collides with its sentinel at S = 2³² − 1. The defect is reachable only after about 1.1 × 10⁸ moon periods, roughly 4.2 days at the viewer's 300 periods/s. No record, experiment or release claim reaches it.
- **EXP-049 (W-K plus the word-7 encoding).** It is correct everywhere it was tested. It costs 1.3–2.0% device time in every fused replay cell, and the 10k fused cell broke P1 at 1.0202.
- **Constraint for every option.** P1's 1.02 ceiling and EXP-049's correctness requirements carry over unchanged.

## Code facts

These decide the options.

1. **Diagnostic word 7 is already compatible.**
   - At c29f913, `DIAG_U` = 8 and words 6 and 7 are documented as spare (`wh.rs:43`).
   - `RingSim::new` initialises every diagnostic word to 0 except word 4 (`u32::MAX`) (c29f913 `ring.rs:295–297`).
   - Neither `wh_polar` nor `wh_polar_replay` reads or writes word 7. Only the experimental `wh_polar_x` writes word 6, and EXP-049 guards that kernel.
   - So whenever the incumbent kernels have only ever recorded first-encounter steps S ≤ 2³² − 2, the diagnostic state already is the EXP-049 encoding: (S, 0) for an encounter, (MAX, 0) for none.
   - Entering the corrected path needs no conversion, and snapshots need no epoch flag.
2. **There are two ring launch sites.** `RingSim::launch_frozen` runs `wh_polar` for live `advance` and non-fused replay. `RingSim::launch_replay` runs `wh_polar_replay` for fused replay. `GpuWh::run` and `lab` are separate research paths, already guarded by EXP-049. Each launch site knows the absolute ticks `k0` and `k1` (u64) before it launches.
3. **No new dispatch split is needed.**
   - A dispatch ending at k1 ≤ 2³² − 2 has a last step k ≤ 2³² − 3, so it records at most S = 2³² − 2, which is below the sentinel. Those dispatches can stay on the incumbent kernels.
   - Every other dispatch can go to the corrected kernels whole.
   - `cosmos_core::replay::dispatches` and `run_batches`' 2³² split are unchanged, so replay determinism, the batch plans and the `ends` buffers do not change.
4. **The physics bits are identical on both paths.** EXP-049 B1 showed that the corrected kernels' state, outputs and encounter minimum are bitwise identical to c29f913's for ordinary dispatches: 14,826 frame checksums, 48 byte-compared end states and 786 offset dumps. R1a showed bitwise step identity at the boundary.
   - Routing a dispatch to either path therefore changes no physics bits below 2³² − 1. It changes only the diagnostic encoding at or after S = 2³² − 1.
   - This follows from evidence already measured, but a successor would still have to re-establish it under its own registration.
5. **The compilation model.**
   - `cosmos-gpu` enables CubeCL with `["std", "wgpu"]`, without CubeCL's `spirv` feature. So `cubecl-wgpu` 0.11.4 keeps an in-process `CompilationCache::unbound()` and no persistent SPIR-V store.
   - Each process compiles each kernel variant at its first launch: WGSL, then the driver pipeline.
   - Every comptime variant has its own `KernelId`, compilation and pipeline.
   - Comptime specialization already has a precedent here: `lab.rs` takes six `#[comptime] bool` parameters.
6. **Size.** At c29f913, `wh_polar` is 184 lines and `wh_polar_replay` is 196.

## The options

### A · W-H: an explicit host refusal before 2³² − 1

**Design.**
- Ship c29f913's kernels unchanged.
- `RingSim::try_advance`, `try_advance_batches` and the session refuse any request whose dispatch would end at k1 ≥ 2³² − 1. This reuses EXP-049's whole-request validation before mutation.
- The viewer stops playback at the limit and says why. Seeks and recordings beyond it are refused.
- EXP-048 would close as *guarded*, not *fixed*.

**Correctness.**
- B1 holds by construction: the shaders are byte-identical, which a test can confirm by checking that the generated WGSL equals c29f913's.
- The validation surface is small: G1-type refusal tests, including a valid prefix followed by an overflowing batch, a session refusal at the limit, B3/B4 replays, and a viewer check at the limit through clock placement.
- Nothing in the physics changes.

**Cost.** P1 is ≈ 1.00 by construction, since the only addition is one host comparison per request. No first-use stalls and no extra memory.

**Limitation.** The simulated duration is capped at 2³² − 2 steps per session. That is about 1.1 × 10⁸ moon periods: about 4.2 days at 300 periods/s, or about 3.4 years at 1 period/s. Nothing today needs more.

**Maintenance.** One kernel family. The guards are host code with tests.

**Estimate.**

| Item | Estimate |
|---|---|
| Implementation (cherry-pick EXP-049's guard and session validation without the kernel changes, set the limit to 2³² − 1, viewer handling) | 4–6 h |
| Protocol, results and ADR | 2–3 h |
| GPU | 1–1.5 h |
| Risk | Low |

### B · Full requalification of EXP-049 (W-K everywhere)

**Design.** Keep EXP-049's kernels. ADR-033's seek timing is requalified under a new protocol, in the manner of EXP-047 Stage 2.

**The obstacle.** With P1's ceiling preserved, EXP-049's kernels fail as they stand: the 10k fused ratio is 1.0202. Requalifying ADR-033 does not change P1, so this option needs a kernel change that brings the fused cost back under 1.02 with margin, followed by a full EXP-049-style rerun.

**What causes the cost is not established.**
- The fused cells use `wh_polar_replay`, which did not get the W-K loop. It got only `khi`, the `enc_hi` load and store, and the encoding branch, and that branch runs only on encounter steps.
- Plausible causes are register pressure or occupancy from `enc_hi` and `khi` being live across the loop, or code-generation differences.
- Candidate remedies are speculative. One is to record the encounter's local step index in the loop and form (lo, hi) once after it.

**Correctness.** As in EXP-049, but every kernel change requires R1–R3, B1–B4 and G1 again.

**Cost.** P1 is unknown until an optimisation exists. If none brings it under 1.02, this option is not available.

**Maintenance.** One kernel family, and the best long-term shape if it can be made cost-neutral.

**Estimate.**

| Item | Estimate |
|---|---|
| Diagnosing and optimising the replay-kernel cost | 6–12 h, outcome uncertain |
| EXP-049-style revalidation | 6–8 h of agent time; about 1.5 GPU-h |
| ADR-033 seek requalification | 4–6 h; 3–5 GPU-h |
| Total | 16–26 h and 4.5–6.5 GPU-h, conditional on the optimisation succeeding |
| Risk | High |

### C · Epoch-specialized execution

**Design.**
- Keep ADR-033's incumbent kernels for every dispatch ending at k1 ≤ 2³² − 2.
- Route every other dispatch to EXP-049's corrected kernels: one reaching 2³² − 1, and every dispatch in later epochs.
- The host chooses from the absolute u64 ticks at the two launch sites (fact 2). The per-tracer loop has no runtime branch.

**Kernel form.**
- **Separate entry points (preferred).** c29f913's `wh_polar` and `wh_polar_replay` stay verbatim as the incumbent family, and EXP-049's corrected kernels are added beside them, for example `wh_polar_wk` and `wh_polar_replay_wk`.
  - The epoch-0 shaders are then the shipped shaders. A WGSL-identity test against c29f913 can show it, as can B1.
  - The cost is about 380 duplicated kernel lines.
  - Any future change to the ring physics must be made in both families and validated in both, plus at the transition.
- **Compile-time specialization.** One source with `#[comptime] wrap_fixed: bool`, selecting the loop header, `khi` and the encoding.
  - This avoids the duplication.
  - The epoch-0 variant's generated WGSL is not guaranteed to equal c29f913's. Its loop and variable structure come from different source, and CubeCL's optimiser may emit different IR, so B1 and P1 would have to be shown rather than inherited.
  - It is acceptable only if a WGSL-identity test against c29f913 passes for the `false` variant.
  - Recommendation: try comptime first in a successor's Stage 0, and fall back to separate entry points if the identity test fails.

**Transition compatibility.** This holds by fact 1, with no conversion step. A successor would test it directly:
- encounters recorded by the incumbent and then carried through the corrected path across 2³² − 1, 2³² and 2·2³²;
- no prior encounter;
- the incumbent's first hit at S = 2³² − 2;
- the corrected path's first hit at 2³² − 1, as (0, 0);
- seeded counter rollover across the transition.

**Session paths.** The kernel choice is a pure function of each dispatch's absolute ticks, so every path inherits it without new state:

| Path | Behaviour |
|---|---|
| Live `advance` | Through `launch_frozen`. |
| Fused replay | `replay_run` selects per run. Runs are already split at 2³², and a run ending at or after 2³² − 1 goes to `wh_polar_replay_wk` whole. |
| Non-fused replay | Through `launch_frozen`. |
| Snapshots and restore | The buffers are identical in layout and meaning, so a restored state at tick T resumes on the kernel that T's next dispatch selects. |
| Cancellation | EXP-049's refusal before mutation is unchanged. |
| Backward seeks and rebuilds | Restored or rebuilt rings return to incumbent kernels below the threshold, deterministically. |
| Comparison twins | Each ring selects by its own tick, so lockstep twins at equal ticks run the same family. |

What needs testing is the transition: a fused run, a live dispatch and a frozen batch each ending at 2³² − 3, 2³² − 2, 2³² − 1, 2³² and 2³² + 1; snapshots taken before the transition and restored after it, and the reverse; cancels and twins across it; and EXP-049's R3 seek-verify at offsets around 2³² − 1, as well as around 2³².

**Cost.**
- In epoch 0, P1 is ≈ 1.00 if the shaders are identical. The host addition is one comparison per launch.
- In epochs ≥ 1, the corrected kernels carry EXP-049's measured cost: +1.3–2.0% fused, and 1.0202 at 10k.
- A successor must say whether P1 applies to epochs ≥ 1. If it does, C fails P1 there exactly as EXP-049 did. If P1 is defined for epoch 0, the regime where every workload and release claim lives, C passes it. Then the post-2³² cost is disclosed and bounded, but not held to 1.02.
- This choice should be registered before any run, not made after one.

**Compilation, caching and stalls.**
- With no persistent store (fact 5), each process compiles the corrected pipelines at their first launch.
- Without prewarming, the first dispatch at or after 2³² − 1 stalls for that compile. Its size is not measured: driver pipeline creation is typically tens to hundreds of milliseconds per pipeline, and it must be measured.
- Options:
  - Prewarm at session start with a zero-step dispatch on a one-tracer ring, which compiles two extra pipelines whether or not the transition is ever reached.
  - Prewarm lazily once a ring comes within a margin of the threshold. This is more code, and it misses jumps: seeks and clock placement can cross the threshold in one request.
  - Enable CubeCL's `spirv` store. That is a separate change to caching behaviour and is not recommended here.
- A successor should measure cold first-launch time for all four pipelines and the viewer's startup cost with prewarming.

**Device memory.** No new buffers: the diagnostic layout and `DIAG_U` are unchanged and word 7 is already allocated. The only additions are two driver pipelines and their shader modules, which are small next to the ring buffers (32 B of state per tracer, among others). This should be confirmed with the GPU memory instrumentation that ADR-032 records as deferred, or noted as unmeasured.

**Maintenance.** Two kernel families on the hottest code, and a permanent transition boundary that every future ring-physics change must revalidate. Comptime specialization reduces the source duplication but not the validation surface.

**Estimate.**

| Item | Estimate |
|---|---|
| Host routing at two launch sites, plus a shared predicate with unit tests | 2–3 h |
| Kernel form (comptime attempt plus the WGSL-identity test, with fallback to separate entry points) | 2–4 h |
| Prewarming and compile-latency instrumentation | 1–2 h |
| Transition harness, extending `wrapcmp`/`wrapval` and `seek-verify --offset` to 2³² − 1 | 3–4 h |
| Protocol, results and ADR | 3–4 h |
| Total | 11–17 h; 2–3 GPU-h |
| Risk | Medium, mainly in maintenance rather than correctness |

## Comparison

| | A · W-H | B · Requalify EXP-049 | C · Epoch-specialized |
|---|---|---|---|
| Runs beyond 2³² − 2 steps | No: refused, with a clear limit | Yes | Yes |
| EXP-048 | Closed as guarded | Closed as fixed | Closed as fixed |
| Physics bits below the limit | Identical (same shaders) | Identical (EXP-049 B1) | Identical (same shaders in epoch 0) |
| P1 at today's ticks | ≈ 1.00 by construction | Fails today; needs an optimisation that may not exist | ≈ 1.00 if shaders are identical |
| Cost after 2³² | Not applicable | Same as today | +1.3–2.0% fused (EXP-049) |
| First-use stall | None | None | At the transition, unless prewarmed |
| Device memory | No change | No change | Two more pipelines |
| Kernel families to maintain | 1 | 1 | 2 (or 1 source with 2 validated variants) |
| New boundary to validate on every future change | None | 2³² (as EXP-049) | 2³² − 1 transition and 2³² |
| Implementation | 4–6 h | 16–26 h, conditional | 11–17 h |
| GPU | 1–1.5 h | 4.5–6.5 h | 2–3 h |
| Risk | Low | High | Medium |

## Recommendation

**A, W-H, now.**
- It removes the defect's consequence, silent missing steps and an ambiguous diagnostic, with a refusal that cannot alter physics or cost.
- It needs the least new validation.
- It reuses EXP-049's already-tested whole-request guards.

The capability A gives up, running beyond about 1.1 × 10⁸ moon periods in one session, has no consumer today. No record, workload or release claim comes within orders of magnitude of it.

**Keep C as the documented successor if a real need for longer sessions appears.** C is feasible, and fact 1 makes it cleaner than expected: the incumbent's diagnostic state already is the corrected encoding, so the transition needs no conversion. But its main costs are ongoing rather than one-off:
- two kernel families, or two validated variants, on the hottest code;
- a transition boundary that every future ring-physics change must revalidate;
- a first-use compile at the transition;
- and the registration must decide where P1 applies, because after 2³² the cost is EXP-049's.

Taking those on is justified once a feature needs more than 2³² steps. Until then it is not.

**B is least attractive.** It cannot pass the preserved P1 ceiling without a kernel optimisation whose cause and feasibility are unknown, and it would also need ADR-033's seek requalification.

C, A and B are not exclusive. If W-H's guards are placed at the two launch sites' shared predicate, the later move to C replaces the refusal branch with the corrected-kernel branch, and no work is wasted.

## What a successor protocol would need, whichever is chosen

- **P1.** The cells, the 30 samples, ABAB interleaving and the ≤ 1.02 median ceiling are unchanged. The timing method is EXP-049's D3 slope, pre-declared. For C, the registration states before any run whether P1 covers epochs ≥ 1.
- **Correctness.** EXP-049's R1–R3, B1–B4 and G1 at the relevant boundary: the refusal limit for A; 2³² − 1, 2³² and 2·2³² for C, with the transition cases above. Negative controls must fire.
- **Shader identity.** For A and C, a WGSL-identity test of the shipped (epoch-0) kernels against c29f913.
- **C only.** Cold-process compile latency per pipeline, the viewer's startup with and without prewarming, and the GPU memory delta, or a recorded limitation if memory cannot be measured.
