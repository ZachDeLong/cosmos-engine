# EXP-050 addendum 1 evidence

`run2-addendum1/` is the corrective run registered in `docs/validation/phase-wrap-guard-addendum-1.md` (3c6a957) and run at e00141e, 53 GPU-min. Results: `docs/validation/phase-wrap-guard-addendum-1-results.md`. `run1/` and `README.md` are unchanged, and run 1's failed verdict stands.

| Path in `run2-addendum1/` | Contents |
|---|---|
| `check.md`, `check.json` | The final check, after the visual inspection |
| `exclusion-first/` | The first exclusion stage, with no result (deviation A1), and the check as it then read |
| `carry.json` | The gate for the results carried from run 1 |
| `g2/v-*.png`, `g2/limit-*.png` | The 12 registered captures and complete G2's own two screenshots |
| `g2/visible.json` | V1, the pixel check, with the hidden controls and run 1's failed screenshots |
| `g2/visual-inspection.json` | V2: what was seen in each image, by SHA-256 |
| `k/`, `kn/`, `p2/`, `p2-trials.tar.xz`, `logs.tar.xz` | K1 and KN, P2, and every process log |
| `raw-sha256.txt` | The P2 recordings, which are not in Git |

Packaged by `python -I scripts/exp050_archive.py --run <dir> --name run2-addendum1`.
