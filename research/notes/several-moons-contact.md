# Several moons: contact at the drawn size, and the impact

21 December 2026 · Claude · exploratory (Tier 2)

**Question.** Moons slid through each other before they merged, because they were drawn four times as large as they touched. What changes if they touch at the size they are drawn? [Design](../../docs/SEVERAL-MOONS.md#what-you-see-is-what-touches), [ADR-040](../../decisions/ADR-040.json). The checks are those of [the earlier note](several-moons-checks.md), with new seeds.

**The rule.** Radius 0.022 × ∛(mass / 10⁻⁵), from 0.4 to 2.5 times 0.022, for drawing and for contact. The planet is 0.30. Before, contact was at 0.26 × ∛(mass / planet's mass), 0.0056 for the ring's own moon, and at 0.26 for the planet. The earlier notes' mergers were run with that rule, in the code before this change.

## What I saw

| | Result | |
|---|---|---|
| Presets, 300 periods in f64 | No contact in any of the four. The two on one orbit swap five times. | **Unbroken** |
| The same two moons, 3,000 periods | Their discs never come closer than 0.18 | |
| 40 throws of one moon at another, both 10⁻⁵ | All end in a merger within 860 steps, at 0.20 to 0.34, from head-on to a graze | As expected: no more slingshots |
| 1. One-moon runs and formats 1 to 3 against `main` at ced1a1d | The same bits in 12 of 12 cases | **Pass** |
| 2. 1M and 50M runs with a merger, replayed in a new process and after seeking back | The same digest every time. A second script (seeds 131 and 132) also gives the same impacts at every stop, with each seek method. | **Pass** |
| 3. GPU against f64, seeds 121 to 123, 40,000 tracers, now also with a merger | No mark differs, worst radial bin 5.7% | **Pass** |

**Slow motion.** A test plays a collision at 0.05 periods per second for 240 frames and then its file. Every frame of the replay shows the same moons and the same sprites as the run. The merger and the flash come in the same frame, in the middle of a step.

**Frame times** in ms with eight moons at 1920×1080, median / p95, two rounds with the versions taking turns:

| Tracers | Periods/s | Before | After |
|---|---:|---:|---:|
| 1M | 1 | 2.78 / 5.40, 2.77 / 5.17 | 2.78 / 5.33, 2.80 / 5.37 |
| 1M | 20 | 2.87 / 5.77, 2.81 / 5.71 | 2.94 / 5.83, 2.92 / 5.59 |
| 50M | 1 | 14.2 / 16.7, 13.2 / 16.4 | 13.8 / 16.5, 13.3 / 16.3 |
| 50M | 5 | 39.0 / 42.2, 39.0 / 42.0 | 39.3 / 42.3, 39.3 / 42.7 |

Four collisions at once, the most eight moons can have, seen in slow motion: 2.8 / 3.2 at 1M and 8.7 / 9.2 at 50M.

**What went wrong on the way.** The first run of the 50M script with seed 132 never finished: the NVIDIA driver reset the graphics card three minutes in (event 153, 23:40:22), and the test waited for ever for a device that was gone. The driver log has the same event on several earlier days, before this change. The second run passed. I did not find the cause.

## What it does not show

Anything about real collisions: the size, the merging and the effect are all chosen for looks. Other GPUs, or the same bits on another machine. One desktop in use.

**Reproduce.** `cargo test -p cosmos-reference moons`, `cargo test -p cosmos-viewer`, and the commands in the earlier note.
