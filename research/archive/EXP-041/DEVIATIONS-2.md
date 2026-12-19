# EXP-041 deviations, continued

Supplements [DEVIATIONS.md](DEVIATIONS.md), which is sealed evidence (f7b234d) and is not edited.

## D1 (continued)

**Resumed after the reboot.** The GPU was idle (4%, no compute apps). The remaining seeds ran into [main-resume/](main-resume/) with unchanged settings, followed by scan and timing. The post-reboot GPU runs were 3–4× faster per run than the pre-reboot ones (for example WP16: 59 s before, 14–23 s after). That is consistent with GPU contention before the loss. The results are unaffected: the kernels are deterministic, and V1/V2 reproduce the archives exactly.

## D2 · Evaluator

[evaluate.py](evaluate.py) was written after the freeze, while the runs were in progress. It applies the frozen thresholds unchanged. One fix was needed after its first execution: the G5 regex captured a trailing period. No threshold or definition was changed.

## D3 · GPU state during timing

The timing header records nvidia-smi at start as 0% utilisation. Between the scan and timing, a reading of 50% and 71 W was logged; the scan process had just exited, so that is probably its tail. At the end, 100% reflects the timing suite's own load. The steady-state repeats agree to within 0.8%. Per-run wall times in `main*/runs.csv` are not timing evidence.
