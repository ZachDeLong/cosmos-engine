# Do gravity wakes form on the GPU as they do in the CPU model?

21 December 2026 · Claude · base 83de775 · exploratory (Tier 2)

**Answer.** Yes, as far as the reference goes. The same wakes form: against three CPU seeds c² is within 2.4%, viscosity within 1% and the angles within 1°. **The wake test stays open** until the fourth seed is in, but every measure is inside its limit so far. 65,000 particles fit in 12 ms, just. One limit was missed: the pull goes over my rounding limit for a few particles, because of pairs exactly half a patch apart.

![Wakes on the GPU](ring-patch-gravity.png)

*The patch from above after 20 orbits, run `a10-1`: 25,554 particles drawn to scale, 401 radii wide. The planet is to the left, and the patch orbits upwards.*

**Question.** Step 2 of [the ring patch](../../docs/RING-PATCH.md): add gravity between all pairs to [the colliding patch](ring-patch-gpu.md). Is it the CPU model's gravity, do the same wakes form, and how many particles fit in 12 ms?

**Setup.** As in [`ring-patch.rs`](ring-patch.rs): each particle feels the nearest image of every other one, with no cutoff. Closer than touching, the pull is that of a touching pair times the distance over 2. A step is half a move, the pull, half a move, then contacts. The kernel is EXP-006's tiled sum (3.8 × 10¹¹ pairs/s) plus the sliding images. The CPU model's `push` option stays out, because its wake reference does not use it. All sizes are in particle radii.

**Expected.** Committed with the limits before the gravity kernel was written.

| | Test | Limit | Expectation |
|---|---|---|---|
| 1 | Pull on every particle against the CPU model in f64. 25,554 particles, at the start and with wakes formed, at several offsets of the sliding edge. Small tests add a tight ball on the edge | The rounding limit below, for every particle | Pass. The worst is about a third of the limit |
| 2 | No collisions. **Momentum:** the mean velocity and height must follow one particle's exact orbit. 5,000 particles, 10 orbits. **Energy:** a loose ball of 300 far from the edges, 2 orbits | Momentum: departure at most twice the CPU model's in f32. Energy: largest change at most 1.5 times the CPU model's in f64 | Pass |
| 3 | Two runs with gravity and collisions, 20 orbits, 25,554 particles | Same bits | Pass |
| 4 | Wakes, seeds 1 to 4, at depth 0.5 and Hill ratio 0.81 (`a10`) and 0.6 and 0.675 (`s10`). The Mac's settings, measures and code (b2725cf) | For each measure, the two means over seeds differ by at most the CPU's largest minus smallest seed. `a10`: c², viscosity, both angles, both leans. `s10`: c², viscosity, both leans, spacing | Pass. The Mac's pass rules against the published angles and spacing are reported beside it |
| 5 | Most particles in 12 ms per step, depth 0.5, Hill ratio 0.81, wakes formed. Median of batches of 50 steps | None. The design guesses 45,000 | About 60,000, nearly all of it gravity. Contacts cost up to twice as much as in an even patch, still under 0.3 ms |

**Rounding limit.** With u = 2⁻²⁴, N particles, patch side L and f the size of each single pull, a particle's error may be at most

u × [ (16 + √N) × Σf + 9 L × Σ' f / max(r, 2) ].

- 16 covers the arithmetic of one pull.
- √N is N additions whose rounding errors point at random.
- The last sum runs over pairs seen across an edge. Subtracting numbers of size L leaves an error of up to 3uL in the distance, and a pull changes by at most 3 times that over r.

**What cannot be conserved.** The sliding edges do work on the patch, so total energy is only tested far from them.

**Added before any GPU run.** The Mac found that at depth 0.5 a few particles at rest on each other sink in, one pair almost completely, and added two runs with `push=10` (`p10`, 087a514). So I added `push` to the contact kernel too, off by default. The four `a10` seeds without it still decide test 4. I will compare the two `p10` seeds as an extra.

## Results

Code 81e4ed6, RTX 5060 Ti, driver 621.47. [Raw output](ring-patch-gravity-results.txt).

| | Outcome | |
|---|---|---|
| 1 | **Miss** | 2 to 11 of 25,554 particles over the limit in each of 9 comparisons, the worst at 1.47 times. Median relative error 0.0002%, worst 0.04% |
| 2 | **Pass** | Momentum: departure 1.19 × 10⁻⁶, against 1.49 × 10⁻⁶ for the CPU model in f32. Energy: largest change 29.569 of 47,505, against 29.568 |
| 3 | **Pass** | Same bits after 10,000 steps |
| 4 | **Open** | Three of four CPU seeds are in, all measures inside the limit so far. See below |
| 5 | **65,000** | 11.9 ms. 60,000 takes 10.0 |

Collisions-only runs still give the same bits as before gravity was added.

**Why test 1 missed.** Every particle over the limit has a partner almost exactly half a patch away. Two images of that partner are then equally near, and rounding decides which one pulls. The limit did not allow for that. All other particles stay under 0.83 of it. If such pairs are allowed for, so does everyone, but I added that allowance after seeing the miss. The CPU model in f32 has the same ties. The small test in `tests/patch.rs` now allows for them.

### Wakes

Means over seeds: four on the GPU, three on the CPU. The last column is the CPU's largest minus smallest seed so far, which is the limit. A fourth seed can only widen it, but it also moves the CPU mean.

| | Measure | GPU | CPU | Difference | Limit so far |
|---|---|---:|---:|---:|---:|
| `a10` | c² | 30.72 | 31.46 | 0.74 | 2.80 |
| | Viscosity | 6.781 | 6.846 | 0.065 | 0.373 |
| | Inner angle | 26.85° | 26.93° | 0.08° | 0.3° |
| | Outer angle | 9.4° | 8.4° | 1.0° | 4.2° |
| | Lean at 0.5 | 22.88° | 22.73° | 0.14° | 0.4° |
| | Lean at 1 | 19.15° | 18.93° | 0.22° | 0.3° |
| `s10` | c² | 4.544 | 4.578 | 0.033 | 0.171 |
| | Viscosity | 1.886 | 1.889 | 0.004 | 0.024 |
| | Lean at 0.5 | 18.43° | 18.43° | 0.01° | 0.2° |
| | Lean at 1 | 16.28° | 16.30° | 0.03° | 0.3° |
| | Spacing, single snapshots | 1.18 | 1.17 | 0.02 | 0.03 |

With only two CPU seeds in, three of the leans were over their limit, because those seeds happened to agree to 0.1°. The limit is a weak one with so few seeds.

**Against the published values**, by the Mac's rules:
- **Angles pass.** Inner 26.9° on the GPU (29.5 ± 5), outer 9.4° (12.3 ± 5).
- **Spacing does not pass.** The averaged map must show a next crest on both sides in three of four seeds. The GPU shows one on both sides in one seed, and on one side in the other three, at 1.13 to 1.17 wavelengths (published 1.21). All three CPU seeds also show only one side. So this looks like the model or the measure, not the GPU.

**Sinking.** Added after the runs above, at the lead session's request, with no limit set. Orbits 6 to 20, all seeds together ([orbit by orbit](ring-patch-gravity-overlap.txt), code 0b6056a):

| | Deepest overlap | Touching pairs over 0.2 radii | Overlap per particle, GPU | CPU |
|---|---:|---:|---:|---:|
| `a10` | 1.98 | 2.4% | 0.0122 | 0.0124 |
| `p10` (`push=10`) | 0.90 | 0.23% | 0.0072 | 0.0072 |
| `s10` | 0.39 | 0.01% | 0.0027 | 0.0026 |

- The GPU sinks as much as the CPU model does. A full overlap is 2.
- **It levels off.** At depth 0.5 the share climbs to about 2 to 3% by orbit 5, as the wakes form, and then swings between 1.4 and 4.3% without growing.
- The deep overlaps in orbit 1 are the random starting positions. They are gone by orbit 2.
- `push=10` cuts the share about tenfold. c² is then 29.8 and 29.5, and the inner angle 0.5° lower. The option is off by default. Whether to use it waits for the Mac's two `p10` runs; one is in.
- One snapshot is not enough to compare: the CPU's last ones give 1.4, 2.5 and 1.8%, the GPU's 2.0 to 3.7%.

### Speed

Depth 0.5, Hill ratio 0.81, after 5 orbits. Milliseconds per step, wall time, median of 20 batches of 50.

| Particles | Whole step | Collisions alone, in wakes | Collisions alone, even patch |
|---:|---:|---:|---:|
| 25,554 | 2.25 | 0.05 | 0.05 |
| 45,000 | 5.41 | 0.06 | 0.05 |
| 55,000 | 7.87 | 0.05 | 0.06 |
| 60,000 | 9.97 | 0.07 | 0.07 |
| 65,000 | 11.92 | 0.07 | 0.07 |

- **Gravity is about 99% of the step**, at 3.5 to 3.8 × 10¹¹ pairs/s.
- The contact pass costs 1.3 to 1.4 times as much in wakes as in an even patch, 0.009 against 0.006 ms at 65,000. Sorting does not get slower.
- The first version ran at 18.4 ms with 60,000. CubeCL's bounds checks were the reason, so the pull now runs without them. Same bits after 10,000 steps.
- The slow batch at 65,000 took 12.06 ms, so 60,000 is the safer number.

Another session's CPU jobs, the desktop, a browser and the Claude app were running. No other simulation held the GPU.

**Not explained.** CubeCL's device timer is wrong for the pull: it read 0.001 ms where the wall clock says 4. So all times above are wall time, apart from the contact pass. The unexplained gap between passes and whole step in [step 1](ring-patch-gpu.md) may be the same fault. Its whole-step times are wall time and stand.

## What this does not show

- **Wakes at more particles or longer.** 20 orbits, patches of 10 critical wavelengths.
- **Independence.** The GPU follows the CPU model's formulas, so agreement checks the copy. The published angles are the outside check.
- **Contacts in much denser clumps**, such as a moonlet or a higher Hill ratio.
- **Exact replay elsewhere.** One card and driver.

**Next.** Finish test 4 when seed 4 of `a10` and `s10` is in: run the `measure` command below on them and update the table. The GPU side is done. Then drawing and controls. More particles need the mesh.

**Reproduce.** `cargo run --release -p cosmos-gpu --example ring_patch --` with `pull`, `free`, `wake-time 65000`, or `wakes DIR 0.5 0.81 0.5 400.7 1` (`s10`: `0.6 0.675 0.4 278.3 1`; `p10`: add `10`). `overlap` takes the same numbers without DIR. Then `python ring-patch.py measure DIR`, from commit b2725cf. Picture: `python ring-patch-gravity.py DIR/positions.txt 400.7 out.png`. Small tests: `crates/cosmos-gpu/tests/patch.rs`.
