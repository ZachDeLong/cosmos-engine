# Mesh gravity on the GPU: is it fast enough, and is it the same force?

22 December 2026 · Claude · trial on branch `claude/mesh-gpu`, base c7733ab · exploratory (Tier 2)

**Since then:** the mesh is in use ([ADR-047](../../decisions/ADR-047.json)), with other shapes and on a second card ([note](ring-patch-any-card.md)). This page is the trial as it was at commit b570934.

**Answer.** Yes to both. A step takes 4.0 ms at 1 million particles with wakes, 8.6 at 2 million and 12.4 at 3 million. At 60,000, the most that the viewer allows with direct sum, it takes 0.28 ms instead of 10. The pull is within 0.03% of [the CPU version](ring-patch-mesh.md), and 0.12 to 0.44% from the exact one for an endless ring. The same wakes form as with direct sum. **In the viewer, 2 million particles hold 60 fps.** It is a trial: off by default, and direct sum gives the same bits as before.

**Question.** [The design](../../docs/RING-PATCH-MESH.md) estimated 8 ms (5 to 17) at 1 million, and set a gate: the Fourier transform alone, 16 × 1,024 × 1,024 there and back, in at most 6 ms.

**Limits.** All from the design, set before any GPU run. They are in the table.

## Results

[`mesh.rs`](../../crates/cosmos-gpu/src/mesh.rs), RTX 5060 Ti, driver 621.47. [Raw output](ring-patch-mesh-gpu-results.txt).

| | Limit | Outcome | |
|---|---|---|---|
| Transform there and back | 10⁻⁵, 6 ms | **Pass** | 2.2 × 10⁻⁷, and 1.5 × 10⁻⁷ against f64 one way. 2.0 ms |
| Pull against the CPU version, four or five offsets of the edge | 0.1% | **Pass** | 0.004 to 0.025% |
| Two runs | Same bits | **Pass** | 10,000 steps, 25,554 particles |
| A step at 1 million with wakes | 12 ms | **Pass** | 4.0 ms |
| Wakes as with direct sum, patches 10 critical wavelengths wide | c² 5%, angles 2.5° | **Pass** | c² −2.4 ± 2.1% and −1.9 ± 1.0%, angles within 0.35° |

### Speed

Milliseconds, depth 0.5, Hill ratio 0.81, after 5 orbits, wall time. Whole step: median of 20 batches of 50. Parts: median of 9 batches of 20 calls, each part alone, which counts some waiting too.

| | 60,000 | 100,000 | 300,000 | 1 million | 2 million | 3 million |
|---|---:|---:|---:|---:|---:|---:|
| Nodes a side | 128 | 256 | 512 | 512 | 1,024 | 1,024 |
| Node distance, near reach (radii) | 4.8, 16 | 3.1, 10 | 2.7, 9 | 4.9, 17 | 3.5, 12 | 4.2, 14 |
| **Whole step** | **0.28** | **0.41** | **1.22** | **4.03** | **8.65** | **12.4** |
| Spread | 0.04 | 0.07 | 0.19 | 0.51 | 1.21 | 1.61 |
| Transforms, clearing | 0.07 | 0.12 | 0.40 | 0.40 | 2.17 | 2.18 |
| Kernel between layers | 0.02 | 0.02 | 0.06 | 0.05 | 0.36 | 0.36 |
| Read the mesh | 0.02 | 0.02 | 0.05 | 0.17 | 0.37 | 0.49 |
| Near pairs | 0.14 | 0.13 | 0.27 | 1.73 | 2.08 | 4.06 |
| Rest: two sorts, contacts | | 0.06 | 0.26 | 1.16 | 2.45 | 3.72 |

Two other runs gave 0.28 to 0.31, 0.41 to 0.44, 1.20 to 1.21, 4.01 to 4.05, 8.75 to 8.80 and 12.5 to 12.6. In one of them other programs kept the processor busy.

### The pull

Difference from the exact endless patch in %, root mean square over 2,000 or more particles:

| Patch | Shape the program picks | Error | Nodes half as far apart |
|---|---|---:|---:|
| Even, depth 0.5 and 0.6 | 32 nodes, 5.0 radii apart | 0.42 | 0.33 |
| Wakes, 0.5, 160 radii wide | 32, 5.0 | 0.28 | 0.47 |
| Wakes, 0.6, 160 wide, two seeds | 32, 5.0 | 0.42, 0.44 | 0.36 |
| Wakes, 0.5, 401 wide | 128, 3.1 | 0.25 | |
| Wakes, 0.6, 278 wide | 64, 4.3 | 0.39 | 0.34 |
| Depth 1, critical wavelength 80 | 32, 5.0 | 0.27 | |
| Depth 2, critical wavelength 160 | 128, 2.5, 64 layers | 0.12 | |
| **1 million particles, wakes** | 512, 5.0 | 0.31 | 0.24 |

The case at 1 million is a patch with a known answer laid out 8 × 8 times. The 0.47 comes from one particle flung high above the layers, which reach less far when they are closer together.

### Wakes

Mesh minus direct sum, with the standard error from the spread between seeds. Settings, starting particles and measures of [step 2](ring-patch-gravity.md). Eight mesh seeds each. Twelve direct sums: the eight of step 2 (four on the CPU, four on the GPU) and four new ones.

| | Depth 0.5, Hill ratio 0.81 | Depth 0.6, 0.675 |
|---|---:|---:|
| c², direct sum | 30.8 | 4.58 |
| c² | −2.4 ± 2.1% | −1.9 ± 1.0% |
| Viscosity | −1.1 ± 1.1% | −0.6 ± 0.4% |
| Lean at 0.5 wavelengths | −0.11 ± 0.07° | 0.00 ± 0.03° |
| Lean at 1 | −0.03 ± 0.10° | −0.01 ± 0.05° |
| Inner angle | −0.16 ± 0.09° | 0.00 ± 0.13° |
| Outer angle | −0.3 ± 1.1° | 0.0 ± 0.2° |
| Spacing, single snapshots | −0.1 ± 1.4% | +1.0 ± 1.1% |

c² comes out about 2% lower with the mesh at both depths, as it did on the CPU. There a finer mesh gave the same, and what differed was direct sum, which cuts the ring off around each particle.

### In the viewer

1920 × 1080, held to 60 frames a second, first 300 frames left out:

| | Median frame | p95 | Longest |
|---|---:|---:|---:|
| 1 million, density 0.5 | 16.60 ms | 16.60 | 16.71 |
| **2 million**, two runs | **16.60** | **16.60** | **16.73, 17.91** |
| 2.5 million | 16.60 | 16.84 | 17.24 |
| 3 million | 19.0 | 19.5 | 19.8 |
| 60,000, not held | 2.8 | 3.1 | 4.1 |
| 60,000 with direct sum, not held | 13.1 | 14.3 | 14.9 |
| 60,000 at density 2, Hill ratio 0.9, bounciness 0.1, not held | 5.2 | 6.9 | 13.0 |
| 1 million at that density | 18.9 | 20.4 | 27.8 |
| 2 million at that density | 30.8 | 32.9 | 35.0 |

So 60 fps at 2 million holds for the default density. In the densest patches it ends below 1 million. While recording, 2 million at density 0.5 and 800,000 at density 2 both gave 900 pictures for 900 video frames.

**What it looks like.** At the default density, 2 million particles look much like 60,000: the same wakes, without the repeats that a careful eye finds in the small patch. In a dense ring the difference is plain. At density 2 and Hill ratio 0.9 the critical wavelength is 220 radii, and 60,000 particles make a patch only 1.4 of those wide: one clump, repeated in rows. 1 million make 5.7, with long wakes of their own shapes.

## What made it fast

- **Two real layers in one complex layer**, so one plain transform does for both axes and both ways. It works in shared memory with four points a thread, and takes its angles from a table made in f64.
- **Two layers in one counter**, 16 bits each: half the atomic adds, 0.7 instead of 1.3 ms at 1 million and 1,024 nodes a side. The idea is from the big ring's drawing.
- **Reading everything before writing anything.** The first version cleared each counter right after reading it, so every read waited for the last: 1.7 instead of 0.55 ms.
- **No exponential for near pairs.** What the mesh gave a pair is a polynomial in r².
- **A coarser mesh.** At 1 million, nodes 4.9 radii apart take 4.0 ms a step, against 5.4 at 2.4 radii, because 512 nodes a side fit into the card's cache.

## Where I was wrong

- **The design said nodes 2 to 3 radii apart.** That is too fine for this card above 300,000 particles, and the error hardly depends on it. The program now picks the shape from measured costs.
- **My first 16-bit counters overflowed** on a coarse mesh: 1.4% error instead of 0.4%. Their unit now leaves room for twice the densest packing.
- **Speed.** I had estimated 8 ms at 1 million. With the mesh as designed it takes 5.4, mostly because near pairs run about twice as fast as I assumed. The coarser mesh does the rest.

## What this does not show

- **Other cards.** The shape is chosen from costs on this one. A card with less cache will want another.
- **Wakes at depths other than 0.5 and 0.6**, a moonlet, or mixed sizes.
- **Independence.** The GPU follows the CPU version's formulas. The outside check is the exact sum, which was itself checked by adding up thousands of copies of a patch.
- Nothing was compared with published wakes here. [Direct sum](ring-patch-gravity.md) was.

## Reproduce

`cargo run --release -p cosmos-gpu --example patch_mesh --` with `fft`, `pull FILE`, `exact FILE` or `time 1000000`. State files and their exact pulls come from [`ring-patch-mesh.rs`](ring-patch-mesh.rs). Wakes: `--example ring_patch -- wakes DIR 0.5 0.81 0.5 400.7 1 0 mesh`. Small tests: `crates/cosmos-gpu/tests/patch_mesh.rs`. In the viewer of that commit: `--patch --patch-set gravity=mesh --patch-set particles=2000000`. Later ones need only the number.
