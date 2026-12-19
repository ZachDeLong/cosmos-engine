# EXP-041 deviations

## D1 · GPU device lost during the main suite (2026-12-18, about 16:12 PST)

- **Before the loss.**
  - Verification V1–V3 passed exactly ([verify/verify.md](verify/verify.md)).
  - The main suite completed seed 20261217: all five series, the Radau and CPU references, and G7. Its outputs ([main/](main/)) were written before the failure.
- **The failure.** During seed 83001737's first GPU run (WP16), the process panicked: wgpu reported "Parent device is lost" and "Device is lost". Afterwards nvidia-smi reported *"GPU is lost. Reboot the system to recover this GPU"*.
- **Machine state.**
  - No `nvlddmkm` event was found in the System log for the preceding hour.
  - Steam was running. The EXP-040 session had reported a game (War Thunder) using the GPU earlier in the day, though none was listed in the process table when checked after the loss.
  - The cause is not established.
- **Not affected.** Seed 20261217's outputs come from complete runs. The GPU kernels are deterministic, as V1 and V2 reproduce archived values with 0 relative difference. The per-series wall times in [main/runs.csv](main/runs.csv) may include contention from other GPU users and are **not** timing evidence. Timing has its own suite.
- **Resumption plan.** This was not run yet, because it needs a reboot. Settings are unchanged; only the process is split.
  1. After the reboot, confirm the GPU is idle.
  2. Run `main --seeds 83001737,70707071,11235813,90210417 --out research/archive/EXP-041/main-resume`.
  3. Then run `scan` and `timing` as in the protocol.
  4. Seed 20261217 is not rerun. If it is rerun as a check, its outputs must match bitwise.
- **Interim.** Seed 20261217 alone shows the 8000.29 values below. They are not scored until all seeds complete.

  | Quantity at 8000.29 | XDE16-GB | XDE16 | Ratio |
  |---|---:|---:|---:|
  | p99 \|Δλ\| | 5.5e-2 | 7.4e-2 | 0.75 |
  | median \|Δλ\| | 2.27e-2 | 2.80e-2 | 0.81 |

  At 1000.37 the p99 ratio is 0.071. The f32 floor grows to dominate by 8000 periods.

**Resumed after the reboot.** The GPU was idle (4%, no compute apps). The remaining seeds ran into [main-resume/](main-resume/) with unchanged settings, followed by scan and timing. The post-reboot GPU runs were 3–4× faster per run than the pre-reboot ones (for example WP16: 59 s before, 14–23 s after). That is consistent with GPU contention before the loss. The results are unaffected: the kernels are deterministic, and V1/V2 reproduce the archives exactly.

## D2 · Evaluator

[evaluate.py](evaluate.py) was written after the freeze, while the runs were in progress. It applies the frozen thresholds unchanged. One fix was needed after its first execution: the G5 regex captured a trailing period. No threshold or definition was changed.

## D3 · GPU state during timing

The timing header records nvidia-smi at start as 0% utilisation. Between the scan and timing, a reading of 50% and 71 W was logged; the scan process had just exited, so that is probably its tail. At the end, 100% reflects the timing suite's own load. The steady-state repeats agree to within 0.8%. Per-run wall times in `main*/runs.csv` are not timing evidence.
