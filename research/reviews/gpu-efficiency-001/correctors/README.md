# Correctors for the ring Wisdom–Holman integrator

**Status:** uncommitted, for review · 2026-12-18 · Claude Opus 5.5 · CPU f64 only. No GPU workload was run.

Everything here is under `research/reviews/gpu-efficiency-001/correctors/`. No production code, registry or baseline was changed.

| File | Content |
|---|---|
| [PROTOCOL.md](PROTOCOL.md) | Pre-registered questions, error model, methods, metrics and predictions P1–P12. Frozen before the confirmatory runs |
| [prereg.txt](prereg.txt) | SHA-256 of the protocol and of the source at freeze, with UTC time and engine HEAD |
| [src/sim.rs](src/sim.rs) | Operator-sequence integrator in extended phase space. WHFast corrector coefficients. SABA_n. Restricted RK4 |
| [src/main.rs](src/main.rs) | Suites `smoke`, `costs`, `stage1`, `edits`, `outputs`, `stage2`, `stage3`. Post-hoc `posthoc` and `posthoc-stage2` |
| [results/](results/) | Generated Markdown and CSV. Each file carries the engine HEAD and a protocol fingerprint |

To reproduce, run `cargo run --release --offline -- <suite>` in this directory, with `CARGO_TARGET_DIR` set outside the repository. Single-threaded. The confirmatory suites took 6.3 min of one core in total, after the FP32 measurements had finished (EXP-032 results committed in `ecf6d15`).

## Answer

**At the existing 16 steps per inner orbit, a corrected WH is far more accurate for almost no extra GPU work.** Most of the gain needs no output corrector at all.

1. **The incumbent's error is almost entirely its uncorrected starting state** (post-hoc, [results/posthoc.md](results/posthoc.md) A).
   - Starting WH directly from the physical state puts each tracer on a shadow orbit whose semimajor axis is off by O(ε dt²): RMS 1.1e-7, max 9.5e-7 relative.
   - That offset becomes a mean-motion error and therefore a phase error that grows linearly in time.
   - The prediction −(3/2)(δa/a)·n·t reproduces the measured per-tracer longitude error with correlation 1.000 and slope 1.001.
2. **Transforming the initial state once** (x₀ = C₅(real₀), computed in f64 on the CPU before upload) removes it. The GPU kernel does not change, and the per-step cost is zero.

   | At 16 spp, against WH | 10 periods, 3 seeds ([stage1](results/stage1.md)) | 2000 periods ([posthoc-stage2](results/posthoc-stage2.md)) |
   |---|---|---|
   | Moon-effect error | 75–83× lower (37–42× against WH-DKD) | 360× lower |
   | p99 position error | 370× lower | 280× lower |
   | CPU f64 Jacobi median | 1.1e-8 → 2.4e-9 | 1.1e-8 → 2.0e-9 |

3. **Also applying the inverse corrector to a copy at each output** removes the remaining bounded coordinate distortion (WHC5).
   - The moon effect improves 430–480× over WH on all three seeds (the held-out seed included). WHC3 gives 50× and WHC7 1700×.
   - The CPU Jacobi median falls from 1.1e-8 to 1.7e-12.
   - At 2000 periods, osculating a and e at the output improve 97× and 220×.
   - The cost is 7.87 incumbent-step equivalents per output, on a copy, so the trajectory is unaffected.
4. **Fewer steps work, with a limit.**
   - At 8 steps per inner orbit, corrected WH passes both Phase 1 gates on all seeds (moon effect 0.35–0.40%). At 10 periods that is half the incumbent's work.
   - **It does not hold over 2000 periods.** At 8 spp, position and eccentricity errors grow past those of uncorrected WH at 16 (P9 failed).
   - **12 spp does hold.** Corrected WH at 12 spp, about 0.75× the incumbent's work, beats WH at 16 by 20–100× across the 2000-period metrics.
   - The error at 8 spp is largest at the inner edge (Ω dt ≈ 0.79) and is the same for corrector orders 3–11 and for the internal state. Correctors cannot remove it ([results/posthoc.md](results/posthoc.md) B).
5. **Higher-order splittings lose at matched cost.** SABA2–4 are more accurate per step, but at every matched-cost pair corrected WH5 is more accurate (P6). With ε = 10⁻⁵ the O(ε²) terms that kernels and SABA target are negligible, so free correctors are the better trade.
6. **The A8 CPU clause.** The incumbent CPU f64 WH reference has a Jacobi median of 1.08–1.15e-8 at 1000 and 2000 periods on 4096 tracers of both seeds, with no growth. It is a truncation floor, and it **fails the A8 rule "CPU median < 1e-8" on its own**. This matches EXP-032's 1.04e-8 failure on the unseen seed. Input correction alone brings it to 2.4e-9, and full correction to 1.7e-12. A8 is frozen, so this is evidence for a successor protocol, not a reinterpretation of ADR-024.

## Scored predictions

Protocol hash `4693097…0134`.

| ID | Prediction | Result | Verdict |
|---|---|---|---|
| P1 | At 16 spp, WHC3 ≥ 20× and WHC5 ≥ 50× lower moon-effect error than WH | 49.5–52.2× and 433–477× | **pass**. The rival ~10× prediction in independent-001 is too low |
| P2 | WHC5 passes both gates at 8 spp with ≤ 0.5%, and fails at 4 | 0.35–0.40%, p99 position 8.5–9.6e-5. Fails at 4 | **pass** (10 periods). The rival "not permission to go to 8" is wrong at 10 periods but right in spirit at 2000 (P9) |
| P3 | Cheapest passing configuration ≤ 0.6× WH-16 cost | WHC3 at 8: 0.599×. Input-only WHC5 at 8: 0.50× | **pass** (10 periods only) |
| P4 | Output-only correction < 3× better than WH-DKD | 1.00× | **pass** |
| P5 | Internal WHC5 trajectory within 0.5–2× of WH-DKD | 0.024–0.027× | **fail**. The internal trajectory is 40× better, not equal. Mechanism in Answer 1 |
| P6 | WHC5 beats SABA_n at every matched cost | All 30 pairs | **pass** |
| P7 | Jacobi median at 16: WHC5 ≤ 0.1× WH | 1.4–1.8e-4× | **pass** |
| P8 | After the edit, Remap ≤ 0.2× and Naive ≥ 0.3× of WH | Remap 0.0026–0.13×, Naive 0.38–0.43× | **pass** |
| P9 | At 2000 periods, WHC5 at 8 spp has ē error ≤ 1% and ≤ WH-16's, and Δa ≤ 0.5× WH-16's. Internal at 8 is no better than WH at 8 | ē 0.24–0.51% (≤ 1%) but above WH-16's 0.09–0.21%. Δa 5× worse. Internal at 8 is 5× better than WH at 8 | **fail** |
| P10 | Copy semantics bitwise. In-place sync ≤ 1e-12 r₀ in f64 and ≥ 1e-7 through f32 | Bitwise. **1.09e-11** in f64. 5.2e-4 through f32 | **fail** on the f64 clause (still negligible physically). The f32 clause holds dramatically |
| P11 | The KDK-grid (GPU) form equals DKD within 1% | ≤ 4.5e-6 relative | **pass** |
| P12 | WH-16 median in [5e-9, 2e-8] with no growth. WHC5 ≤ 1e-9. Internal within 0.5–2× of WH | 1.08–1.15e-8, growth ×1.06 and ×0.99. WHC5 1.7e-12. Internal 0.21× | **fail** on the internal clause only |

**Decision rules (§7 of the protocol).**

- *Meaningfully better accuracy at the existing timestep:* **supported** (P1).
- *Equivalent accuracy with fewer steps:* supported at 10 periods at 8 spp (P2, P3). **Not supported for long horizons at 8 spp** (P9). Post-hoc, it is supported at 12 spp, which is exploratory and needs its own confirmatory test.
- *The CPU A8 failure is a truncation artefact that correction removes:* the measured clauses hold. The pre-registered internal clause failed, because the internal trajectory improved more than predicted.

## Reported coordinates against internal trajectory

| Quantity (16 spp) | Fixed by input transform only (internal trajectory) | Needs output corrector (reported coordinates) |
|---|---|---|
| Phase, along-track position, moon effect | Yes: phase drift removed (370× at 10 periods, 280× at 2000) | Another 5.6× at 10 periods. None at 2000, where both are 8.5e-5 |
| Osculating a and e at an output | Partly: Δa/a 2.8e-6 → 4.7e-7 at 2000 | Yes: Δa/a → 2.9e-8. Control-band ē 2.5e-4 → 1.4e-6 |
| Jacobi constant at an output | 1.1e-8 → 2.0–2.4e-9 | → 1.7–3.3e-12 |
| Lane location and resonance dynamics | Unchanged in kind: WH is already conjugate to dynamics accurate to O(ε² dt²) | Not applicable |

The internal state is the one the GPU stores, draws and evolves. The correction to positions is about 1.1e-7 r₀ (smoke check 2), which is visually invisible. Displays need no output corrector. Snapshots, HUD statistics and science comparisons of osculating elements or the Jacobi constant do.

## GPU implications

1. **Input transform (do first).**
   - Apply C₅ in f64 to the Cartesian initial state before `polar_init`, in `RingSim::new` and in the CPU f64 reference, so that GPU–CPU comparisons (A6, E1) keep matching.
   - Cost: once per run, 8 drifts and 7 kicks per tracer for C₅. That is about 1 s single-threaded at 10⁶ tracers on the CPU, or under 0.4 ms if moved to the GPU.
   - The correction is about 1e-7 in δr and φ. In residual form that is representable to ~1e-14 in f32, so it survives the f32 state (unlike in a Cartesian f32 state).
   - No new per-tracer state, no register change and no divergence.
2. **Live edits.** A remap (C_old⁻¹, change the moon, C_new) needs the physical state at the edit.
   - Doing nothing (naive) still leaves only 0.38–0.43× of the incumbent's post-edit error (P8).
   - A GPU remap kernel is 16 drifts and 14 kicks per tracer once per edit, about 16 step-equivalents, or about 0.7 ms at 10⁶. A CPU remap needs a full readback.
3. **Output corrector (science snapshots and HUD statistics only).**
   - The dispatch epilogue runs on a register copy: C₅⁻¹∘P = 8 drifts and 8 kicks (8.0 step-equivalents). There is no persistent state or divergence, because every tracer runs the same uniform op list.
   - Register pressure is one extra copy of the four residuals.
   - Fractional and negative drifts need h_op = f·h. Their clock increment f·rate is not an integer, so on a copy the phase should be advanced through φ in f32 (≤ ~0.5 rad, adding ~3e-8 rad error), not through the u32 clock.
   - Mean Newton iterations per drift were 2.7–2.8 on CPU f64 with and without correction. Effects of the fractional drifts on the f32 iteration count are [H].
   - Per frame the corrector is not worth it: 8 step-equivalents per frame against about 0.04 interactive steps per frame, for an invisible change.
4. **Never synchronise in place through f32.** Correcting, storing the physical state in f32, and resuming from it gave a 5.2e-4 r₀ deviation after 400 round trips (P10). Outputs must be copies.
5. **Step count.** The evidence supports moving from 16 to 12 spp (−25% device time per period and −25% f32 roundings) *only together with* the input transform, and only after a confirmatory long-horizon test and an unchanged A1–A9 rerun. 8 spp is not supported beyond short windows.
6. **Interaction with f32 error** (argued from EXP-032, not measured here).
   - EXP-032's all-f32 kernel has Δλ p50 of 0.10 rad at 8000 periods. The truncation-induced phase drift of uncorrected WH-16 extrapolates to about 1.3e-2 rad RMS at 8000, from 1.6e-6 rad per moon period.
   - So f32 dominates today. Once X-D+X-E-class fixes shrink the f32 part, uncorrected truncation becomes the next limiter.
   - It is also invisible to every GPU-against-CPU comparison, because the CPU reference shares it. The input transform removes it in both.

## Limits

- One circular-moon planar fixture, f64 only. No encounters. One edit size.
- Stage 2 uses 96 band-selected tracers and one seed. Its RK4 floor (p99 position 1.5e-6 r₀) leaves WHC11-64 and SABA3-16 unresolved there.
- The "input-only" and "12 spp long horizon" conclusions are **post-hoc**. They need a frozen confirmatory test with new seeds before any production change.
- Cost weights (drift 0.87, kick 0.13) come from one GPU measurement.
- Kernel methods (WHCKM, WHCKL) were not run. The argument is that they target O(ε²) terms, about 10⁻¹⁰ here. They would matter only for moons of about 10⁻³ planet mass or heavier.

## Provenance

Git history keeps the two stages apart. Commit `732da58` holds the frozen protocol, the freeze record and the source exactly as frozen: `src/main.rs` reproduces the SHA-256 in prereg.txt. That commit also holds every development and confirmatory output. The commit that follows adds the post-hoc code, the post-hoc outputs and this report. The confirmatory suites ran on the source recorded in [prereg.txt](prereg.txt). After them, two post-hoc subcommands were added: `posthoc`, and `posthoc-stage2` through a `posthoc` flag on `stage2`. The confirmatory code paths are unchanged, so the current `src/main.rs` hash differs from the freeze hash only by those additions. The development seed 7 was the only data seen before the freeze. Its results are in [results/smoke.md](results/smoke.md), and the protocol lists them in §6.
