# Do gravity wakes form on the GPU as they do in the CPU model?

21 December 2026 · Claude · base 83de775 · exploratory (Tier 2)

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
