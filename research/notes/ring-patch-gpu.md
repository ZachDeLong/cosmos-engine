# Can the GPU do ring collisions fast enough?

21 December 2026 · Claude · base d6bee73 · exploratory (Tier 2)

**Answer.** Yes, by a wide margin. All four tests pass. A step at 1 million particles takes 0.8 ms at optical depth 0.5 and 0.6 to 0.7 ms at 1.5, against a limit of 12. 8 million also fits. This is without gravity, so nothing has clumped yet.

**Question.** Step 1 of [the ring patch](../../docs/RING-PATCH.md#6-first-gpu-step): collisions only, no gravity, no window. Is the GPU version the same model as [the CPU one](ring-patch.md), and how many particles can it step in 12 ms? Below 300,000 we rethink.

**Setup.** Bounciness 0.5, 500 steps per orbit, optical depths 0.5 and 1.5, f32. Each step: move, count particles per cell, sum the counts, sort into cells, resolve all contacts at once. CubeCL 0.11.4 has no sort, so this is a counting sort built on its u32 atomics. Atomics hand out places in a different order each run, so a second pass puts each cell back in a fixed order.

**Expected.** Committed before the kernels were run.

| | Test (limits from the design, unchanged) | How I measure it | Expectation |
|---|---|---|---|
| 1 | Same touching pairs as the CPU model from the same positions | 100,000 particles, the starting positions and settled ones, several edge offsets. The CPU model's own code runs in f64 on the GPU's f32 positions | Same, except perhaps a pair or two whose gap is within rounding of zero. I will list any and call it a miss |
| 2 | c² and viscosity within 5% of the CPU model, 10% of the published values | Same 100,000 starting particles in both. 50 orbits to settle, 50 measured | Within 1% of the CPU model. Viscosity about 3 to 4% below published, as on the CPU at 500 steps |
| 3 | Two runs end in the same state, bit for bit | Positions, velocities and order after all 100 orbits, both depths | Same |
| 4 | One step at 1 million takes at most 12 ms | Settled patch, batches of 100 steps, wall time to a finished GPU. Median, at each depth. Then 100,000, 300,000 and 3 million | About 3 ms at depth 0.5 and 5 ms at 1.5. 3 million passes at 0.5 and is close at 1.5. Contacts take about half |

A wide patch at depth 1.5 may start to grow large waves (overstability), which the published 25-radius patch cannot. If so, it should show in the CPU model too. I will report c² in each half of the run.

## Results

Code 52bd973, RTX 5060 Ti, driver 621.47. [Raw output](ring-patch-gpu-results.txt).

| | Outcome | |
|---|---|---|
| 1 | **Pass** | No different pair in 18 comparisons, from 1,473 to 107,294 pairs each. 2 to 200 of them lay across the sliding edge |
| 2 | **Pass** | Within 0.1% of the CPU model, within 3.5% of the published values (below) |
| 3 | **Pass** | Same bits after 50,000 steps, at both depths |
| 4 | **Pass** | 0.81 ms at depth 0.5 and 0.60 ms at 1.5 (0.73 in an earlier run) |

| Depth | | Published | CPU model | GPU | GPU against CPU | GPU against published |
|---:|---|---:|---:|---:|---:|---:|
| 0.5 | c² | 2.71 | 2.781 | 2.783 | +0.1% | +2.7% |
| 0.5 | Viscosity | 0.825 | 0.8065 | 0.8067 | +0.0% | −2.2% |
| 1.5 | c² | 1.31 | 1.3390 | 1.3389 | −0.0% | +2.2% |
| 1.5 | Viscosity | 1.629 | 1.5737 | 1.5729 | −0.1% | −3.4% |

c² was level across both halves of each run, so no large waves grew in 100 orbits.

**Milliseconds per step.** Whole step: median of 20 batches of 100, wall time, from the final run. Passes: device time, each run alone.

| Depth | Particles | Whole step | Move and count | Sum counts | Place | Reorder | Contacts |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 0.5 | 100,000 | 0.10 | 0.005 | 0.002 | 0.002 | 0.004 | 0.008 |
| 0.5 | 300,000 | 0.14 | 0.014 | 0.014 | 0.004 | 0.013 | 0.027 |
| 0.5 | 1 million | **0.81** | 0.21 | 0.05 | 0.02 | 0.17 | 0.13 |
| 0.5 | 3 million | 2.66 | 0.68 | 0.16 | 0.11 | 0.60 | 0.40 |
| 0.5 | 8 million | 7.13 | 1.97 | 0.51 | 0.35 | 1.79 | 1.18 |
| 0.5 | 16 million | 11.9 | 3.73 | 1.04 | 0.71 | 3.37 | 2.18 |
| 1.5 | 100,000 | 0.06 | 0.005 | 0.002 | 0.002 | 0.004 | 0.011 |
| 1.5 | 300,000 | 0.10 | 0.014 | 0.002 | 0.004 | 0.012 | 0.037 |
| 1.5 | 1 million | **0.60** | 0.18 | 0.02 | 0.02 | 0.16 | 0.15 |
| 1.5 | 3 million | 1.88 | 0.60 | 0.06 | 0.07 | 0.58 | 0.42 |
| 1.5 | 8 million | 4.98 | 1.64 | 0.15 | 0.26 | 1.59 | 1.09 |
| 1.5 | 16 million | 11.6 | 3.52 | 0.33 | 0.55 | 3.38 | 2.41 |

16 million is on the line: the earlier run gave 14.0 and 12.7 ms. Runs differ by up to about 27% at the other large sizes. The desktop, a browser and the Claude app were open. No other simulation held the GPU.

**Where I was wrong.** It is about four times faster than I expected at depth 0.5. Contacts take about a quarter of the pass time, not half. Moving and sorting take the rest, because they rewrite every particle.

**Not explained.** At 1 million the passes add up to 0.57 ms at depth 0.5, but the whole step takes 0.81. The GPU's own clock shows the gap too (0.79), so it is not the CPU. I did not look further.

**CubeCL 0.11.4**, from its source: no sort. u32 atomics work and return the old value, which the count uses. Subgroup sums exist for this backend, but at 1 million the count sums are at most 9% of the pass time, so I used plain shared memory.

**Found on the way.** The CPU model puts a particle lying exactly on the outer edge in the wrong column of cells, and can miss its contacts. The GPU version does not. A position hits that value too rarely to change any result here.

## What this does not show

- **Clumps.** Particles were spread evenly. In wakes some cells hold far more, and contacts will cost more.
- **Independence.** The GPU code follows the CPU model's formulas, so test 2 checks the copy. The outside check is the published comparison.
- **Exact replay elsewhere.** Same bits were only tested on this card and driver.
- One set of starting particles per depth. No gravity, drawing, friction or mixed sizes. Timings leave out the bookkeeping for viscosity.

**Next.** Go on to direct-sum gravity. At about 45,000 particles, collisions should cost about 0.1 ms, so gravity sets the size. Time the contacts again once wakes form.

**Reproduce.** `cargo run --release -p cosmos-gpu --example ring_patch -- check 0.5`, and `-- time 0.5 1000000`. Then the same at 1.5. Small tests: `crates/cosmos-gpu/tests/patch.rs`. CPU model: `ring-patch run tau=0.5 size=792.6655 steps=500 settle=50 orbits=50`, and size 457.6456 at 1.5 (about 20 minutes).
