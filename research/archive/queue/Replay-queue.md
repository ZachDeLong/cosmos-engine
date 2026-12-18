# Cosmos Engine | A smaller replay budget

**Try headstart90k first.** Begin preparing the first radial refinement across all bands during the first 12 moon orbits. Prioritize the largest observed probe error. Limit work per checkpoint to twice the active count and 90,000 trajectory-orbits, whichever is smaller. This cleared both error tests at all 440 sampled checkpoints using the original 4 × 4 interpolation.

## Matched comparison

Each workload unit represents one integrated trajectory for one moon period. The peak multiplier divides work by the active trajectory count at the start of that interval. Absolute workloads keep the comparison honest when a policy brings trajectories online earlier.

| Rust policy | Peak multiplier | Peak units | Total units | Peak p99 error | Misses |
|---|---:|---:|---:|---:|---:|
| reactive | 17.23× | 536,000 | 30,030,720 | 0.0826% | 0 |
| trend_relaxed | 2.50× | 100,000 | 31,682,944 | 0.0826% | 0 |
| headstart90k | 2.00× | 90,000 | 29,547,776 | 0.0918% | 0 |
| stage180 | 1.80× | 100,000 | 34,900,789 | 0.0918% | 0 |
| stage150 | 1.50× | 100,000 | 29,733,024 | 0.1532% | 23 |

The proposed policy cut the peak by 83.2% relative to reactive replay, while reducing aggregate modeled work by 1.6%. Against the previous predictor, it reduced peak work by 10% and total work by 6.7%. At the original worst interval, light orbit 49, it used 89,856 units. The smaller 1.8× multiplier came with a larger absolute peak and total. Its worst individual position error was 1.43%, versus 1.98% for headstart90k.

## What changed

At each whole moon orbit, 512 control trajectories check 16 radial bands. The new policies normally request the next level when a band's maximum relative position error times 1.45⁴ reaches 0.075%, equivalent to a current threshold of about 0.017%. The first 12 checkpoints also accept requests for all still-coarse bands even below threshold. Stage policies extend this to a second refinement. There is no free initialization. Work includes active orbits, newly prepared rows, and unfinished replay credits. A band changes only when its full interpolation neighborhood is ready. No future trajectory values influence a decision.

In the original six runs, the 2× control without early preparation missed 5 of 390 checkpoints. Favoring cheap-to-complete requests missed 15 and ranking by a band's RMS error missed 9. Increasing the interpolation footprint from 4 × 4 to 6 × 6 alone missed 27. A 6 × 4 footprint with early preparation passed, but needed 24 samples per point instead of 16, and its peak was 100,000 units. More samples can reduce the controller's initial error signal and delay preparation.

## Validation and limits

The six development runs use three paired seeds for moon mass ratios 0.00001 and 0.0001 over 100 and 30 periods respectively. A seventh scenario used a new mass ratio of 0.00003, seed 18743215 and 50 periods. It was evaluated after specifying the policies. Headstart90k passed those 50 checkpoints with a peak p99 of 0.0837%. Each checkpoint uses 8,192 separate audit labels. The acceptance criteria are p99 position error below 0.1% of initial radius and RMS error below 2% of the moon-induced displacement. Checkpoints are correlated. The comparison is exploratory.

The Rust scheduler uses precomputed f64 trajectories for a smooth collisionless ring. It simulates scheduling decisions and accounts for integration work. Real GPU execution, rendering, velocity and density accuracy, close encounters and abrupt user edits remain untested. At the cap, work can stay high over many consecutive intervals. Clock-time budgets and local outliers need their own gates.

## Reproduction

Extract the ZIP. Use PowerShell with Rust installed and run ./replay.ps1 -Smoke for one checkpoint per case or ./replay.ps1 for full regeneration. The p- CSVs contain all 25 queue policies. The other CSVs contain prior controls. new, second and third denote the original seeds. mid-blind denotes the added mass ratio and seed. Fractions in CSVs must be multiplied by 100 for percentages. The pilot targets the existing direct-path comparison after GPU feasibility. No Cosmos repository changes are required.
