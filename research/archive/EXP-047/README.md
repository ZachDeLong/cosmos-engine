# EXP-047 evidence

Protocol: `docs/validation/seek-performance-protocol.md` (registered in 9fb02ea).

## stage0/ (exploratory, producer 878e164)

| File | Contents |
|---|---|
| `wrap.json` | `cosmos-bench seek-stage0 wrap`: incumbent 2^32 wrap checked against a CPU f64 `WhTracers` reference. The defect is reported separately as EXP-048. |
| `cost.json` | `cosmos-bench seek-stage0 cost`: headless cost model of the incumbent seek path (per-dispatch host and device time, rebuild parts). |
| `viewer/` | `scripts\qualify.ps1 -OutDir target\exp-047\stage0\viewer -Workloads seek -Trials 3 -SkipAccuracy`: results, logs and `raw-trials.tar.xz` (trial JSON, nvidia-smi, process and per-process GPU memory samples). |
| `dev-inputs/` | The three 60 s development recordings made by that run's prep step. These are Stage 1 development inputs, never confirmation inputs. |

Summary: `docs/validation/seek-performance-stage0.md`.
