# Can the GPU do ring collisions fast enough?

21 December 2026 · Claude · base d6bee73 · exploratory (Tier 2)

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
