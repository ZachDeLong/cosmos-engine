# Ring patch on any card: mesh gravity in use, and what slows a weak card down

22 December 2026 · Claude · branch `claude/mesh-gpu` · exploratory (Tier 2)

**Answer.** With the mesh, 2 million particles that attract each other run at 60 fps on the RTX 5060 Ti. On the graphics built into a Ryzen 7 9700X, 60,000 now run at 60 fps in slow motion, at 0.64 times the normal speed, or 0.38 while other programs keep the processor busy. Before, that chip took 337 ms for each frame. Two things were slow there: adding up all pairs (284 ms a step), and light worked out for every pixel (48 ms a frame, even with 5,000 particles).

**Question.** Mesh gravity was a [trial](ring-patch-mesh-gpu.md) on one card, behind a switch. What does it take to have it on for everyone, without a drop in the frame rate and without changing what 60,000 particles do on a fast card?

**Earlier work.** [All pairs](ring-patch-gravity.md) stop at 65,000 particles on the RTX. The trial had 60 fps up to 2.5 million at the default density, but 19 to 31 ms a frame in the densest patches. Its mesh shapes came from the costs on that one card.

**What I did.** Timed every part of a step and of a frame on both cards, with the cards' own clocks. The built-in graphics were picked with `VK_LOADER_DRIVERS_SELECT='*amd*'`. Frames: `cosmos-viewer --patch --patch-set particles=N --patch-set warm=2500 --frames 900`, first 300 left out. Steps and shapes: `--example patch_mesh -- time N`, `suits N` and `exact FILE`. All 404 tests pass on the RTX, and the patch's 19 on the built-in graphics. [Raw output](ring-patch-any-card-results.txt), and [the last runs](ring-patch-any-card-results-2.txt), after the pace was corrected.

## What I saw

**A step**, ms, evenly spread particles, depth 0.5:

| | 5,000 | 15,000 | 30,000 | 60,000 | 100,000 | 500,000 |
|---|---:|---:|---:|---:|---:|---:|
| Built-in graphics, all pairs | 2.2 | 18 | 72 | 284 | | |
| Built-in graphics, mesh | 0.5 | 1.2 | 2.7 | 4.7 | 8.1 | 44 |
| RTX, all pairs | | | | 10 | | |
| RTX, mesh | | | | 0.24 | 0.38 | 2.2 |

- **The best mesh differs between cards.** At 500,000 the RTX is fastest with 512 nodes a side, the built-in graphics with 256: 44 instead of 60 ms. The large transforms do not fit into that chip's cache. So the program tries the likely shapes and does not look them up.
- **Coarser meshes are still exact enough.** Nodes 3.1, 6.3 and 12.5 radii apart gave 0.25, 0.33 and 0.40% error in the same wakes. The worst of all was 0.52%, with 16 layers in thick wakes.
- **A thin patch goes over one limit.** With nodes 15.5 radii apart at depth 0.1, the pull is 0.27% from the CPU version. The limit was 0.1. The counters are the cause: with room for a packed node of that size, their unit is coarse. The pull is still within 0.44% of the exact one, so I left it.

**Drawing on the built-in graphics**, 1600 × 960, 5,000 particles, ms: light 27.6, outlines 8.9, planet and sky 6.6, spheres 2.3, glow and shadow map 0.6. The first two grow with the pixels and not with the particles. With 40% of the pixels a side it all takes 8 to 10 ms.

**The same bits up to 60,000 on the RTX.** Old and new program gave the same 151 snapshots of 60,001 particles over 10 orbits, the same snapshots of a run at depth 0.6, and the same end states of two runs without gravity.

**Frames now** are in [the design](../../docs/RING-PATCH.md), section 7. The densest patch had 18.9 and 30.8 ms a frame with 1 and 2 million particles. Now it has 16.6 and runs at 0.69 and 0.25 of the speed.

**Far away**, squares of six pixels against a view with every particle drawn, 60,000 particles in wakes:

| | Correlation | Light | Contrast |
|---|---:|---:|---:|
| From above, before | 0.70 | 1.01 | 1.21 |
| From above | 0.95 | 1.07 | 1.05 |
| From the side | 0.94 | 1.11 | 1.00 |
| From low | 0.81 | 1.11 | 1.04 |
| From below | 0.74 | 0.95 | 0.81 |

## Where I was wrong

- **Cutting a step between all pairs into pieces costs a lot on the RTX.** A small piece keeps only a part of the card busy, so many pieces took twice as long as one pass. The program now measures how many pieces are worth it, and leaves a step whole wherever it can.
- **Timing small pieces to predict a whole pass** gave the RTX the mesh at 60,000. Now the whole pass is timed, up to 16 times, and the best counts.
- **One bad time could stay for good.** A new patch starts with a step time that was measured beside the old one. When that was too long, 60,000 particles stayed at 0.64 of the speed on the RTX, and nothing corrected it. The lead session saw it in my output. Now a whole step is tried again after half a second, no step can seem to need more time than one that was seen, and tests feed in times up to 90 times too long. The picture had the same fault: one long frame cut the pixels to 40% a side for two seconds. That now goes by the middle of five frames.
- **Beside 2 million particles, all pairs looked too slow on the RTX**, so 60,000 got the mesh if the mode had started with 2 million. All pairs are now timed before that.
- **An unrolled kernel between the layers** took 157 ms to compile, long enough to see. With plain loops it takes 7, and runs as fast.

## What this does not show

- **Two cards, one computer.** Another program that keeps the card busy while the first patch is made could still give a fast card the mesh at 60,000.
- **Wakes** were not compared again. The formulas are those of the trial, checked at depths 0.5 and 0.6.
- **The far view** is fitted to pictures at five settings and four angles, not derived. Large clumps seen at a slant are left to the spheres.
- Other programs kept the processor busy in all timings, 95% of it in the first set and about two thirds in the second. A quiet computer may do better.

**Next.** A moonlet or mixed sizes. Neither has been tried with the mesh.
