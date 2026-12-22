# Mesh gravity on the GPU: is it fast enough, and is it the same force?

22 December 2026 · Claude · trial on branch `claude/mesh-gpu`, base c7733ab · exploratory (Tier 2)

**Answer.** Yes to both. A step with gravity takes 4.1 ms at 1 million particles with wakes, 8.8 at 2 million and 12.5 at 3 million. Direct sum takes 10 ms at 60,000, where the mesh takes 0.28. The pull is within 0.02% of [the CPU version](ring-patch-mesh.md) and 0.25 to 0.44% of the exact one for an endless ring. @@WAKES@@ It is off by default, and direct sum stays as it was.

**Question.** [The design](../../docs/RING-PATCH-MESH.md) estimated 8 ms (5 to 17) at 1 million, and set a gate: the Fourier transform alone at 16 × 1,024 × 1,024, there and back, in at most 6 ms.

**Limits, all from the design, set before any GPU run.** Transform there and back within 10⁻⁵, and at most 6 ms. Pull within 0.1% of the CPU version. Two runs with the same bits. A step at 1 million in at most 12 ms. Wakes in patches 10 critical wavelengths wide: c² within 5% of direct sum and angles within 2.5°.

## Results

[`mesh.rs`](../../crates/cosmos-gpu/src/mesh.rs), RTX 5060 Ti, driver 621.47. [Raw output](ring-patch-mesh-gpu-results.txt).

| | Outcome | |
|---|---|---|
| Transform | **Pass** | 2.0 ms. Against f64: 1.5 × 10⁻⁷. There and back: 2.2 × 10⁻⁷ |
| Pull against the CPU version | **Pass** | @@PULL@@ |
| Same bits | **Pass** | 400 steps with collisions. @@BITS@@ |
| A step at 1 million | **Pass** | 4.05 ms with wakes |
| Wakes | @@WAKEROW@@ | |

### Speed

Milliseconds. Depth 0.5, Hill ratio 0.81, after 5 orbits, wall time. Whole step: median of 20 batches of 50. Parts: median of 9 batches of 20, each part alone.

| | 60,000 | 100,000 | 300,000 | 1 million | 2 million | 3 million |
|---|---:|---:|---:|---:|---:|---:|
| Nodes a side | 128 | 256 | 512 | 512 | 1,024 | 1,024 |
| Spacing h, near reach R (radii) | 4.8, 16 | 3.1, 10 | 2.7, 9 | 4.9, 17 | 3.5, 12 | 4.2, 14 |
| **Whole step** | **0.28** | **0.41** | **1.21** | **4.05** | **8.75** | **12.5** |
| Spread | 0.04 | 0.07 | 0.19 | 0.50 | 1.24 | 1.62 |
| Transforms, four passes and clearing | 0.06 | 0.12 | 0.39 | 0.40 | 2.25 | 2.22 |
| Kernel between layers | 0.02 | 0.02 | 0.07 | 0.05 | 0.38 | 0.38 |
| Read the mesh | 0.02 | 0.02 | 0.05 | 0.17 | 0.40 | 0.50 |
| Near pairs | 0.14 | 0.13 | 0.27 | 1.61 | 2.09 | 4.05 |
| The rest: two sorts, contacts | – | 0.05 | 0.26 | 1.32 | 2.39 | 3.79 |

At 60,000 the parts add up to about the whole step, because each part's own time includes waiting for the GPU.

### The pull

@@PULLTABLE@@

## What made it fast

- **Two layers in one complex layer.** 16 real layers are eight complex ones, so one plain transform does for both axes and both ways. It works in shared memory, four points a thread, and reads its angles from a table made in f64.
- **Two layers in one counter**, 16 bits each, which halves the atomic adds: 1.3 to 0.7 ms at 1 million. (An idea from the big ring's drawing.)
- **Reading everything before writing anything.** The first version cleared each counter right after reading it, and every read then waited for the last: 1.7 instead of 0.6 ms.
- **A coarser mesh than designed.** I had said nodes 2 to 3 radii apart. At 1 million, 4.9 is faster (4.0 against 5.6 ms), because 512 nodes a side fit into the card's cache. The error stays about the same up to 8.7. The program now picks the shape from measured costs.

## Where I was wrong

- **The spacing**, as above.
- **Atomic adds** were right by luck: I assumed 40 billion a second, and the first version did 34 to 48 billion.
- **Near pairs** are 3 times faster than I assumed, because the part to take back is a polynomial in r² instead of an exponential and an error function.
- **16 bits overflowed** on a mesh with nodes 8.7 radii apart: 1.4% error instead of 0.4%. The unit now depends on the spacing and leaves room for twice the densest packing.
