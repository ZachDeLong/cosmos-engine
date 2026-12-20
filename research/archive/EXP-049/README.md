# EXP-049 evidence

Registration: `docs/validation/phase-wrap-fix-registration.md`, which governs the sealed proposal `phase-wrap-fix-protocol.md`. Deviations: `docs/validation/phase-wrap-fix-deviations.md`. Results: `docs/validation/phase-wrap-fix-results.md`.

| Directory | Contents |
|---|---|
| `run1/` | The first registered run: `scripts\exp049-run.ps1` at 5bd2be6, all stages, 67.7 GPU-min. G1, B1/B3 and P1 are harness failures with no result (D1–D3); every other stage's result stands. `check.json`/`check.md` are the v1 check's output (D4). |
| `run2-rerun/` | The harness-failure rerun: `exp049-run.ps1 -Only G1,B1B3,P1 -Base <run1> -GpuMinutesUsed 67.7` at 0f620af, 8 GPU-min. Its `check.json`/`check.md` are the combined v2 result: this rerun's stages, with every other stage from run1. |

Each run directory has these files:
- `run.log` and `steps.json`, which hold every native command and its exit code;
- `binaries.json`, with the SHA-256 of every binary used;
- `comparator/`, holding the `main.rs` diff, the `wrapcmp.rs` copy and `patch-check.json`;
- the stage JSON outputs;
- `checksums.tar.xz`, the per-frame checksum streams;
- `logs.tar.xz`;
- in run1 only, `p2-trials.tar.xz`, the qualify runner's trial and prep directories;
- `SHA256SUMS.txt`.

Raw state dumps (`*.bin`) and recordings (`*.cosmosrp`) are not in Git. `raw-sha256.txt` lists the SHA-256, size and run-relative path of each one. They were produced under `target\exp-049\run\`.

Packaged by `python -I scripts/exp049_archive.py --run <dir> --name <name>`.
