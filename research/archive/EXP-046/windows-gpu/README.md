# EXP-046 · Windows GPU runs (receipt)

19 December 2026 · [Protocol](../../../../docs/validation/lane-depth-protocol.md), section "GPU requirements (Windows, coordinated)" · producer on branch `claude/exp-046-gpu`

This folder records the Windows GPU portion of EXP-046. It holds run records, logs and checksums only. The snapshots (131 files, 3.8 GB) stay outside Git, as the protocol requires, at `C:\Users\zachd\cosmos-engine\target\exp-046-gpu\` on the Windows machine, and `SHA256SUMS.txt` lists every one. No evaluation has been run. No GPU − CPU comparison, sampling result or verdict has been computed or looked at.

## What ran

| Item | Value |
|---|---|
| Producer | `cosmos-bench lane-depth-gpu suite --out target/exp-046-gpu` (`crates/cosmos-bench/src/lane_depth_gpu.rs`) |
| Revision | 5d5be2b61044 (clean tree; recorded in every `run.json`), branched from `codex/exp-046` at 8976aa4 |
| Device | NVIDIA GeForce RTX 5060 Ti, driver 621.47, Vulkan (wgpu 30.0.2) |
| Kernel | default `wh_polar` through `RingSim::new`, f32, Δt = inner period / 16; no kernel change |
| Fixture | `lane_depth::fixture(n, seed, q)`, the same function as the CPU runs |
| Observables | `r` = f64 of the f32 polar radius `r0 * (1 + dr)` (milestone 2 D contract); `e` = `lanes::elements(1, r, v)` on the f64 of the f32 Cartesian outputs, stored f32; slots 0..N; epoch 0 included |
| Epochs | step16 of 0, 500, 1000.37, 1250.29, 2000, 2000.29; the nominal static runs also 4000.61 (the CPU suite's rule) |
| Edits | `set_moon_gm(G·q₂)` at step16(1000.37) = step 39,240, before stepping on and before the snapshot at that step (the CPU runs' boundary rule) |
| Batching | advances of at most 1,024 steps, cut at epochs and at the edit; the schedule depends on step counts only |
| Runs | 4 held-out seeds × 5 scenarios at 2,000,000 tracers, plus the V-G1 run (seed 4600000011, nominal static, 250,000 tracers) |

Every run is `complete` with 0 Kepler-solve failures, 0 non-finite tracers or snapshot values, and 0 encounter-flagged tracers (`run-records/`). Wall times in the records are metadata only; the protocol makes no GPU timing claim.

## V-G1

`gpu-static-q1e-5-s4600000011-n250000-spp16` equals the first 250,000 tracers of `gpu-static-q1e-5-s4600000011-n2000000-spp16` bitwise (slots, `r` bits, `e` bits, `t` and step16) at all seven epochs: 0, 500, 1000.37, 1250.29, 2000, 2000.29 and 4000.61. The evaluator re-checks this pairing when it runs.

## Deviations

1. **GPU timeout in the first attempt.** The first suite run (revision 55628c6) advanced from epoch to epoch in single advances. In run 5 (`gpu-edit-q1e-5-to-q2.5e-6-at1000.37-s4600000011-n2000000-spp16`), a 29,408-step dispatch at 2M tracers lasted about 2 s and tripped the Windows GPU timeout (TDR, nvlddmkm event 153 at 01:48:06). The device was lost after the t1250.29 snapshot (`superseded-attempt.log`). The producer was changed to cap advances at 1,024 steps (5d5be2b). It was checked on the development seed only, where a 1,024-tracer run still equalled the 4,096-tracer prefix bitwise. All 21 runs were then regenerated under that one revision. A possible contributing factor: another session committed EXP-043 changes to the GPU kernel path and a new GPU test (`78715f4`, `crates/cosmos-gpu/tests/reencode.rs`) at 01:48:18, 12 s after the fault. Whether it ran GPU work at 01:48 is unknown. Concurrent GPU work time-slices with a long dispatch and would lengthen it. The 1,024-step cap keeps each dispatch about 30 times under the limit either way. The four runs completed in the first attempt were never evaluated or compared with anything. They are kept on the Windows machine in `target\exp-046-gpu-superseded-single-dispatch\`, are not part of the confirmatory set, and must not be scored.
2. **Producer checks on the development seed (exploratory, not scored).** Before any held-out run, the producer was compared with `lane-depth integrate` on seed 20261217 at 4,096 tracers (an edit scenario and q = 4e-5). Steps, times and slots were equal, and the edit landed at step 39,240. At epoch 0 the radius differed by at most 5.4e-8 relative (f32 rounding), and mean eccentricity agreed to 0.1–0.3%. The outputs are in `target\exp-046-gpu-devcheck*\` on Windows.

## Evaluation (not yet run)

The CPU suite and the Gauss–Radau reference were still running on the Mac when these runs finished. The Mac has 14 GB free, while the GPU snapshots take 3.8 GB and the CPU runs and reference about 1 GB, so the intended evaluation is on Windows. Once the Mac's `confirm` and `confirm-ref` are complete, copy them to Windows and run:

```sh
cosmos-bench lane-depth evaluate confirm --dir target/exp-046/confirm --reference target/exp-046/confirm-ref \
  --gpu target/exp-046-gpu --out target/exp-046/confirm-eval/report.json
```

That evaluation, its report and the decision belong to the EXP-046 owner (the Mac session), together with the record update and sealing.
