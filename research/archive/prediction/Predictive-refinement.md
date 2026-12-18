# Cosmos Engine | Predictive refinement

**Use an early trigger with a 2.5× ceiling for the next prototype.** With a second ceiling of 100,000 trajectory-orbits per checkpoint, the original 536,000-unit spike fell to 100,000. The slope-based predictor passed all 390 sampled checkpoints, at 7.38% higher aggregate integration work. Its worst individual error reached 1.98%. The simpler early trigger cost 8.60% extra and had lower worst error (1.43%). Neither guarantees the accuracy of every point.

## Comparison

Same initial grid, refinement ladder, validation locations and controller probes for each policy within a run. A miss means p99 position error at least 0.1% of initial radius or RMS error at least 2% of the moon-induced displacement. Six runs cover two mass ratios and three paired seeds. The first two seeds reuse the preceding study. The third uses new labels on the same physical grid. These are correlated checkpoints.

| Policy in CSV | Peak work / prior active count | Misses / 390 | Total work vs reactive | Peak p99 |
|---|---:|---:|---:|---:|
| reactive | 17.23× | 0 | baseline | 0.0826% |
| cap_only | 2× | 251 | −34.13% | 0.5425% |
| cap_relaxed | 2.5× | 40 | −10.52% | 0.1767% |
| trend_early | 2× | 6 | −4.21% | 0.1116% |
| threshold_relaxed | 2.5× | 0 | +8.60% | 0.0826% |
| trend_relaxed | 2.5× | 0 | +7.38% | 0.0826% |

The workload multiplier has a changing denominator. At light orbit 49 the reactive controller used 536,000 / 31,104 = 17.23×. The predictor used 100,000 / 46,016 = 2.17× at that exact checkpoint. The largest absolute workload fell 81.3%. Queueing alone enforces the ceiling. Prediction buys time to finish refinements before they matter.

## What ran

The independent Rust test uses 512 control probes in 16 radial bands and 8,192 separate audit trajectories. A circular moon with mass ratio 0.00001 runs for 100 orbits, and one at 0.0001 runs for 30. Massless tracers start circular between radii 0.55 and 0.85. Residual positions are reconstructed from a 129 × 64 grid, refinable to 1,025 × 128. We reproduced all four prior reactive traces for p99 and cumulative work.

At each whole orbit, rank requests by current maximum probe error per band. Activate a finer grid only once all required rows have caught up. Retain partial replay credit and charge ongoing work for completed rows. A single unit advances one tracer one moon orbit. For the proposed policies budget the smaller of 2.5 times the starting active count or 100,000 units. Normal propagation has priority. The active count stayed below 100,000 in these runs.

For trend_relaxed, forecast over a horizon of 0.35 times elapsed orbits. Blend a fourth-power growth estimate with a linear extrapolation from the last positive change in band error, clipping the linear estimate at twice the power estimate. Request refinement at predicted error 0.075%. Reset history on a level change. The threshold_relaxed control uses the power estimate alone, equivalent to triggering at about 0.0226% today. Its behavior is close enough to justify implementing it first.

## Limits and reproduction

This is a CPU simulation of scheduling decisions on precomputed f64 trajectories. It models partial replay as divisible work. It excludes rendering, queue synchronization, memory traffic and the CPU/GPU cost of checking errors. It does not measure frame times. Audit positions only at whole periods. No velocity, density, self-gravity or interactive edit claim. Next, implement a bounded GPU replay queue and measure p95/p99 frame time, local outliers and queue delay during an edit.

Extract the ZIP and run ./rerun.ps1 in PowerShell with Rust installed. Use -Smoke for one checkpoint per run. The script compiles the Rust programs and compares the regenerated CSVs in a fresh folder. The six CSVs contain 11 policy variants. Error columns are fractions. Work includes continuing trajectories, probes, replay and unfinished work actually paid for. The saved results use Windows rustc 1.100.1. Minor numeric differences can occur across machines.
