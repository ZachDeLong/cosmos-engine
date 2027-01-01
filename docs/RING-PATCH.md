# Ring patch: particles that collide and attract

Design · 21 December 2026 · Claude · **Approved by Zach on 21 December 2026, as a separate mode with gravity wakes first.** Built so far: [collisions](../research/notes/ring-patch-gpu.md), [gravity between all pairs](../research/notes/ring-patch-gravity.md), [gravity on a mesh](RING-PATCH-MESH.md) for more particles and for slower cards, the mode in the viewer (section 7), and [a boulder to throw into it](BOULDER.md). Since 30 December 2026 it also runs with [pieces of many sizes](RING-SIZES.md), if chosen. [ADR-042](../decisions/ADR-042.json), [ADR-047](../decisions/ADR-047.json), [ADR-050](../decisions/ADR-050.json) and [ADR-073](../decisions/ADR-073.json) record the decisions. Evidence: [note](../research/notes/ring-patch.md) (Tier 2).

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

**Measured after this table was written:** collisions only, no clumps, 8 million fit (at most 7.1 ms a step) and 16 million are on the line. With gravity between all pairs, 65,000. With the mesh, 3 million at a depth of 0.5 (12.4 ms), and about 1 million in the most crowded patch. The table is the estimate from before.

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
| Particles are drawn as lumps of ice around the sphere that collides. The surface stays between 0.76 and 1.16 of its radius, and covers as much of the picture as the sphere | Smooth balls look like beads. Within these limits what touches on the screen touches in the simulation, or is less than 0.32 radii from it. Tests check this, also across the sliding edge. The shapes are made up; colour and light are measured ([note](../research/notes/ring-pieces.md)) |
| Pieces of one size, or on choice from 1 to 5 or 1 to 10 times the smallest, `--patch-set sizes=10` | In the B ring they run from about 30 cm to a few metres. Heights and speeds by size were held against REBOUND: [close, not a pass](validation/ring-sizes.md), so one size stays the default ([note](../research/notes/ring-sizes.md), [how the picture came out](../research/notes/ring-sizes-picture.md)) |
| Nothing smaller than the smallest piece is drawn between them, and no dust | The simulation has none, so its places would be made up. Free dust is next to missing in the real ring too. The fine grain is on the pieces |
| On graphics built into a processor the lumps have no frost and cast no shadow on themselves | That is arithmetic for every pixel, which those lack |
| Where a particle would be smaller than about a pixel, fewer are drawn, each larger. They are the same ones in every frame, at their own places | All of them would be millions of flickering dots. This way light, colours, grain and gaps go on into the distance. A test compares it with an enlarged view in which every particle is drawn |
| Further away still, the light of all particles together makes up most of the picture | See below. It is how clumps show from far above |
| Between steps, each particle is drawn where its own orbit takes it | Slow motion is smooth, and a step ends exactly where the drawing was heading. Only gravity's kick in mid-step is missing, a gap of about 0.001 radii |
| Of the nearest copies of the patch, only the columns of cells that may be in view are drawn | With 2 million particles the picture takes 1 to 2 ms less, and does not get slower near the edge of the patch. A test checks that no pixel changes ([note](../research/notes/boulder-game.md)) |
| The patch is repeated around itself, sliding as the simulation has it. Towards the horizon the ring thins out | It looks like a ring going on, and not like a square |
| The camera moves along with the particles it looks at | Otherwise, away from the middle, they would race past |
| Up to 60,000 particles the pull is added up between all pairs, if the card can do that and draw in the time of a frame: the pull may take 13.2 ms, and an RTX 5060 Ti needs 9.5. Otherwise, and for up to 2 million, it goes over a mesh | [ADR-047](../decisions/ADR-047.json). The program times it when it makes a patch (`patch_fit.rs`), and keeps the choice while that runs. The screen says which one is on |
| With long steps, frames are held to 60 a second | Even motion. Otherwise frames with and without a step take turns. A screen of 75 Hz or less does this by itself |
| A step that does not fit into a frame beside the drawing is spread over several. Time then runs slower, the screen says so, and a button offers a number of particles that runs at full speed | The picture stays smooth on any card, also in dense patches. `patch_pace.rs` learns from the card's own clock what each pass takes. A wrong time, from another program or from a bad moment while loading, is made up for within a second. The result has the same bits as whole steps. Waiting for the screen or the processor does not count as work. It did until 22 December 2026. With a wait like that of a 60 Hz screen, an RTX 5060 Ti then ran at 0.20 of the speed with 60,000 particles, 0.71 with 1 million and 0.32 with 2 million, and now at 1.00 with each |
| A card that takes more than 10 ms for the pixels draws fewer of them, down to 40% a side, and enlarges the picture | On graphics built into a processor, light and outlines take nearly all of a frame. An RTX 5060 Ti needs 1 to 2 ms, so there nothing changes |
| A new number of particles or density gets a new patch, made beside the running one (`patch_load.rs`) | The window does not stop. Without enough free graphics memory it says so, and what is on screen stays, also when the mode is opened from the big ring |

Density goes from 0.1 to 2, bounciness from 0.1 to 0.6 and the Hill ratio from 0.5 to 0.9, as in section 5. Changing the density or the number starts a new patch. Everything else changes while it runs. Surfaces and the planet are decoration. The planet has the size Saturn would have from the distance where solid ice has the chosen Hill ratio.

**From far above** a sphere stands for ten particles or more, and chance decides which ones are drawn. Clumps drowned in that noise. Now a map of the patch counts all particles, about three radii to a square, and each pixel far away shows how densely they lie where it looks: how much of it they cover, how many are in the sun, and what light such spheres give on average. The formulas are the usual ones for a layer of particles. Three numbers in them are fitted to views in which every particle is drawn, at five settings and four angles. With smooth spheres, against such a view, squares of six pixels from above went from a correlation of 0.70 to 0.95, with 5% more contrast and 7% more light. It is less exact at low angles (0.81, and 11% more light) and from below (0.74, 5% less). A fifth of the picture stays spheres, for the grain. Clumps more than 50 pixels apart are left to the spheres unless seen from above, because there their height matters, and the map does not have it.

**Speed**, 1920 × 1080 on an RTX 5060 Ti, 22 December 2026, after 5 orbits, first 300 frames left out. Other programs kept two thirds of the processor busy.

| Particles | Default density | | Density 2, Hill ratio 0.9 | |
|---|---:|---:|---:|---:|
| | Median frame, p95 | Speed of time | Median frame, p95 | Speed of time |
| 60,000, all pairs | 16.60, 16.62 ms | 1 | 16.60, 16.60 ms | 1 |
| 100,000 | 3.6, 4.8 | 1 | | |
| 250,000 | 4.3, 5.8 | 1 | 5.4, 7.5 | 1 |
| 500,000 | 4.5, 5.9 | 1 | 16.60, 16.60 | 1 |
| 1 million | 16.60, 16.60 | 1 | 16.60, 16.60 | 0.69 |
| 2 million | 16.60, 16.60 | 1 | 16.60, 16.61 | 0.25 |

16.60 ms is the pace of 60 frames a second that it holds with steps over 3 ms. Drawing takes 1.7 ms with 60,000 particles, 4.2 with 2 million, and 9 in the most crowded patch.

**On the graphics built into a Ryzen 7 9700X** (two compute units, driver 25.10.36), 1600 × 960:

| Particles | Median frame, p95 | Speed of time |
|---|---:|---:|
| 5,000, all pairs | 12.0, 14.0 ms | 1 |
| 15,000 | 11.2, 11.9 | 1 |
| 30,000 | 16.6, 16.6 | 1 |
| 60,000 | 16.6, 16.6 | 0.64 |
| 100,000 | 16.6, 16.6 | 0.26 |

This chip shares its memory with the processor. When other programs kept 95% of that busy, 60,000 ran at 0.38. Before, the same 60,000 took 337 ms a frame, and time ran at 0.05. A step between all pairs takes 284 ms there, and 5 to 8 on the mesh. Drawing took 48 ms even with 5,000 particles: 28 for the light on each pixel, 9 for smooth outlines and 7 for the planet and the sky. That is arithmetic for every pixel, so fewer pixels are the cure. With 40% of them a side, drawing takes 10 ms. In a window of 1920 × 1080, 60,000 particles run at 54 to 59 frames a second.

**Another number of particles** takes 0.3 s until 60,000 are there, 0.3 to 1.1 for 250,000 and 1.9 to 3.8 for 2 million. The longest frame meanwhile was 25 to 67 ms.

All of these are in the [note](../research/notes/ring-patch-any-card.md), with the raw output.

**Still to come:** a way in from the big ring, and saving and replaying.

**Not in this version:** friction and spin, sticking or breaking, effects back on the big ring, and claims about large waves in dense rings (overstability).

**Revisit if** the wake tests fail at 500 steps, all-at-once contacts drift from one-at-a-time in dense clumps, or sorting takes more than half the frame.
