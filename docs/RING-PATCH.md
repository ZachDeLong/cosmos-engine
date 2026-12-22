# Ring patch: particles that collide and attract

Design · 21 December 2026 · Claude · **Approved by Zach on 21 December 2026, as a separate mode with gravity wakes first.** Steps 1 and 2, collisions and gravity on the GPU, are done ([collisions](../research/notes/ring-patch-gpu.md), [gravity](../research/notes/ring-patch-gravity.md)), and step 3 is on screen (section 7). [ADR-042](../decisions/ADR-042.json) records the decision. Evidence: [note](../research/notes/ring-patch.md) (Tier 2).

**Goal.** A second mode in the sandbox: a small square of ring, seen up close, where particles bounce off each other and clump under their own gravity. **No accuracy claim** until the checks below pass on the GPU.

## 1. Model

| Choice | Recommendation | Why |
|---|---|---|
| Frame | **Shearing sheet**: a square that orbits with the ring, with edges that wrap and slide | Every ring simulation I opened uses it. Between collisions the motion has an exact formula, so long steps are safe. |
| Collisions | **Hard spheres** with constant bounciness 0.5. All contacts of a step are resolved at once | Within 4.5% of the published dispersion and 3.7% of the viscosity in the CPU model. Springs needed 8,000 steps per orbit; 2,000 failed. |
| Steps | 500 per orbit | At 200, viscosity is about 10% low. Fine for a fast mode. |
| Gravity | **Direct sum first**, then a mesh with near pairs added by hand | Direct sum is simple and enough for the first wakes. A tree is harder to build on a GPU and gains little in a thin, evenly filled patch. |

Resolving contacts at once was the risk, since published codes go one at a time. Without gravity the two agree within about 1%. In wakes they agree within 1% at 500 steps (one seed each), but at 200 all-at-once is 4.5% too cold. **Do not split the push between a particle's contacts**: that made dense patches up to 81% too cold.

## 2. What must appear

| Test | Published | Pass |
|---|---|---|
| Colliding patch, no gravity, bounciness 0.5, optical depth 0.5 and 1.5 ([Rein & Latter 2013](https://arxiv.org/abs/1210.3358), Fig. 1) | c² 2.71 and 1.31, viscosity 0.83 and 1.63 (units: particle radius, orbital rate) | Within 10%. Their simulation and theory differ by up to 14% |
| Wake angle, depth 0.5, Hill ratio 0.81 ([Michikoshi et al. 2015](https://arxiv.org/abs/1509.03933), Table 1) | 29.5 ± 2.8° inner, 12.3 ± 4.4° outer | Within 5°, using their fit |
| Wake spacing, depth 0.6, Hill ratio 0.675 ([Daisaka & Ida 1999](https://arxiv.org/abs/astro-ph/9908057)) | About 1.2 critical wavelengths | Within 20% |

The critical wavelength is 48π × (Hill ratio)³ × optical depth, in particle radii. The Hill ratio is the pair's Hill radius over the sum of their radii. Solid ice at 100,000 km from Saturn gives about 0.82 (my arithmetic). Wakes need an optical depth above about 0.2 × (Hill ratio)^−1.5.

The CPU model passes the first test. For wakes it shows the right pattern but has not passed: its inner angle sits on the edge of 5°, and I did not test spacing at depth 0.6.

## 3. Reference

**REBOUND** has this frame, the sliding edges, hard spheres, any bounciness law, mixed sizes and self-gravity. It agreed with the CPU model within about 2% on dispersion.

It cannot check friction, spin or speed. It resolves collisions in random order, so only averages can match. The published figure was also made with REBOUND, so the independent check there is the kinetic theory curve. It is GPL, so we run it but copy no code.

## 4. Particle count and speed

**Measured after this table was written, collisions only, no clumps:** 8 million fits (at most 7.1 ms a step), and 16 million is on the line. The table is the estimate from before. Its gravity rows are still estimates.

For an RTX 5060 Ti at 60 fps, one step per frame, 12 ms for physics:

| | Likely | Range | Basis |
|---|---:|---:|---|
| Collisions only | 3M | 0.8–7M | About 500 bytes moved per particle per step at 300 GB/s gives 7M. Scaling a published GPU grain code by memory speed gives 0.8M. |
| With gravity, direct sum | 45,000 | 40,000–55,000 | 8 ms at our measured 3.8 × 10¹¹ pairs/s (EXP-006) |
| With gravity, mesh | 0.5–1M | 0.2–1.5M | Guess from the parts; the weakest number here |

One orbit then takes 8 seconds to watch at 500 steps, or 3 at 200. The big ring reaches 50M because its particles ignore each other.

**Main uncertainty:** the cost of finding and reading neighbours when particles bunch up. The plan is to sort particles into a flat grid with cells one diameter wide, every step. Each particle then checks about 6 candidates at depth 0.5, and far more inside a clump.

**Hard on a GPU:** sorting in the same order every time, which exact replay needs; clumps, where a few cells hold most of the work; and the sliding edges, for both the neighbour search and the mesh.

## 5. How a player uses it

**A separate "Ring patch" mode.** A later "look closer" button on the big ring could open it with the density of that spot. It would still be a new simulation, because the big ring's particles have no size or mass.

| Control | Range | What it does |
|---|---|---|
| Density | Optical depth 0.1–2 | Few bumps to a packed sheet |
| Bounciness | 0.1–0.6 | Capped. At 0.75 my patch heated without limit |
| Distance from the planet | Hill ratio 0.5–0.9 | Turns wakes on and off |
| Gravity | On or off | The clearest single switch |
| Moonlet | Size | Should open a propeller-shaped gap. Not tested here |

**What looks good first:** self-gravity wakes. They form in a few orbits, under a minute, and show at 5,000 particles. Collisions alone look like even noise. A propeller in millions of colliding particles is the second choice. Its gaps should sit about 4 Hill radii from the moonlet ([Tiscareno et al. 2010](https://arxiv.org/abs/1007.1008)).

## 6. First GPU step

Collisions only, no window: 100,000 particles at depths 0.5 and 1.5, 500 steps per orbit, in its own kernel. `wh_polar` is untouched.

**Pass if all four hold:**
1. Same touching pairs as the CPU model from the same positions, including across the edges.
2. Dispersion and viscosity within 5% of the CPU model at the same step count, and within 10% of the published values.
3. Two runs end in the same state, bit for bit.
4. One step at 1M takes at most 12 ms.

If 4 fails, report the largest size that passes. **Below 300,000, stop and rethink.** Then direct-sum gravity and the two wake tests, then drawing and controls, then the mesh.

## 7. On screen

The mode is in the viewer: **Ring patch** in the Controls panel, or `--patch`. Its files are `patch_mode.rs`, `patch_draw.rs` and `shaders/cosmos-patch`. The simulation draws from its own buffers, with no copy through the CPU.

| Choice | Why |
|---|---|
| **`push=10` is on.** Overlapping particles are pushed apart | Without it, 2.4% of touching pairs in wakes sink past 0.2 radii, and some almost fully ([note](../research/notes/ring-patch-gravity.md)). With it, 0.2%. The published wake tests were run without it |
| Particles are drawn as spheres of the radius they collide with | What touches on screen touches in the simulation. A test checks this, also across the sliding edge |
| Where a particle would be smaller than about a pixel, fewer are drawn, each larger. They are the same ones in every frame, at their own places | All of them would be millions of flickering dots. This way light, colours, grain and gaps go on into the distance. A test compares it with an enlarged view in which every particle is drawn |
| Between steps, each particle is drawn where its own orbit takes it | Slow motion is smooth, and a step ends exactly where the drawing was heading. Only gravity's kick in mid-step is missing, a gap of about 0.001 radii |
| The patch is repeated around itself, sliding as the simulation has it. Towards the horizon the ring thins out | It looks like a ring going on, and not like a square |
| The camera moves along with the particles it looks at | Otherwise, away from the middle, they would race past |
| Gravity needs 60,000 particles or fewer. More run with collisions only | Direct sum |
| With long steps, frames are held to 60 a second | Even motion. Otherwise frames with and without a step take turns |

Density goes from 0.1 to 2, bounciness from 0.1 to 0.6 and the Hill ratio from 0.5 to 0.9, as in section 5. Changing the density or the number starts a new patch. Everything else changes while it runs. Light, colours, surfaces and the planet are decoration. The planet has the size Saturn would have from the distance where solid ice has the chosen Hill ratio.

**Speed**, 1920 × 1080 on an RTX 5060 Ti, 22 December 2026, commit ffc8f6a. The first 300 frames are left out. Before and after, no other program used more than 0.2 processor cores.

| Particles | Gravity | Median frame | p95 |
|---|---|---:|---:|
| 60,000, wakes formed | On | 16.60 ms | 16.60 ms |
| The same, not held to 60 a second | On | 3.0 ms | 14.2 ms |
| 60,000 at density 2 | On | 16.60 ms | 16.60 ms |
| 60,000 at density 2, Hill ratio 0.9 and bounciness 0.1 | On | 16.60 ms | 16.63 ms |
| The same, not held to 60 a second | On | 14.3 ms | 16.3 ms |
| 250,000 | Off | 3.3 ms | 3.6 ms |
| 1 million | Off | 4.0 ms | 4.5 ms |
| 3 million | Off | 7.0 ms | 8.8 ms |

Density 2 with Hill ratio 0.9 and bounciness 0.1 is the most crowded setting there is. It holds 60 with almost nothing to spare: one frame in a hundred takes 17 ms, and an earlier build had a p95 of up to 17.8 ms while other programs were busy. Where the time of a frame goes:

| Median | Default | Most crowded |
|---|---:|---:|
| The step, about 99% of it gravity | 11 ms | 10 to 11 ms |
| Drawing | 1.5 ms | 3.3 ms |
| Panels and commands, on the processor | 0.9 ms | 1.0 ms |

There is little room for a slower card. Fewer particles are the way out: gravity's share falls with the square of their number. Nothing here comes near the two seconds after which Windows resets a graphics driver: the longest frame was 17 ms, and a frame takes one step, or as many as fit into 10 ms.

**Still to come:** a moonlet, a way in from the big ring, the mesh, and saving and replaying.

**Not in this version:** friction and spin, mixed sizes, sticking or breaking, effects back on the big ring, and claims about large waves in dense rings (overstability).

**Revisit if** the wake tests fail at 500 steps, all-at-once contacts drift from one-at-a-time in dense clumps, or sorting takes more than half the frame.
