# EXP-050 evidence

Protocol: `docs/validation/phase-wrap-guard-protocol.md` (registered 5c70e0f). Pre-run deviations: `docs/validation/phase-wrap-guard-deviations.md`. Results: `docs/validation/phase-wrap-guard-results.md`.

`run1/` is the one registered run: `scripts\exp050-run.ps1` at f246f06, all stages, 65.5 GPU-min, no reruns.

**`run1/check.md` and `run1/check.json` say "all pass". The results document overrides them for G2 item 1.** The check only tested that the screenshots exist. `run1/g2/limit-10000.png` and `run1/g2/limit-1000000.png` show that the limit message is not visible in the default window.

| Path in `run1/` | Contents |
|---|---|
| `run.log`, `steps.json` | Every native command and its exit code |
| `binaries.json`, `feature-probes.json`, `binary-scan.json` | Binary SHA-256s and the production-exclusion proofs |
| `comparator/`, `kn/` | The harness patches of the comparator and the KN tree, with their patch checks |
| `k/` | K1 and K2 outputs, the CubeCL compilation logs, and `k2-posthoc.json` (post hoc, not a registered criterion) |
| `g1/`, `g2/` | GN; G2's reports, screenshots, the four saved records and `seek-verify.json` |
| `records/`, `checksums.tar.xz` | B1/B3 summaries and per-frame checksum streams |
| `b2/`, `b4/`, `p1/`, `p2/`, `p2-trials.tar.xz` | The remaining stages |
| `logs.tar.xz` | Every process's stdout and stderr |
| `raw-sha256.txt` | SHA-256 and size of the raw dumps and P2 recordings, which are not in Git |
| `SHA256SUMS.txt` | Checksums of this archive |

Packaged by `python -I scripts/exp050_archive.py --run <dir> --name run1`.
