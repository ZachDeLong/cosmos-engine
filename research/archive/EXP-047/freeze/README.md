# EXP-047 validation at F1

Produced on the F1 candidate tree, staged on top of 263889f, before the F1 commit. Each output's `git_dirty` is therefore true. Every file here is pinned in `../freeze.json`. Summary: `docs/validation/seek-performance-freeze.md`, section "Validation at F1".

| File | Contents |
|---|---|
| `verify-EXT.json`, `verify-EXT.log` | `cosmos-bench seek-verify --cands A2,A,B,D,F --twins --records <six development records> --live-digests dev-live-digests.json --require-live`: V1–V3 and the twins for the release candidate |
| `dev-live-digests.json` | The development records' live end digests by file name. The 60 s records' digests come from the Stage 0 prep trial files, as recorded in `amendment-2/verify/A2+A+B+D+F.json`; the archived copies are byte-identical to the files verified there. The 10-minute records' digests come from `stage1/dev-long/live-digests.json`. |
| `tests.txt` | `COSMOS_REQUIRE_GPU=1 cargo test --release --locked --workspace`: per-test results, including V6 and V8 (`replay_modes`), the O6 analytic-model test and the freeze tamper tests |
| `native-selftest.txt` | `scripts/exp047-native-selftest.ps1` (native exit-code propagation and qualify-4a's pin refusals) |
| `runner-smoke.txt` | Development-record smoke runs of the changed `qualify.ps1`, covering the load gate, exit files, input hash refusal and the analyzer's refusal of a non-matching confirmatory meta |
