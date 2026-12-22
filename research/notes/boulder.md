# A boulder thrown into the ring patch: what happens, and how short must the steps be?

22 December 2026 · Claude · base 10bbe4f, engine unchanged · exploratory (Tier 2)

**Answer.** A throw in the ring's plane is the one to build. It clears a lane as wide as the boulder and throws two to five times as much ice up and down as one from above. **Moves of up to 1.25 particle radii are short enough:** one per step of the game up to speed 100, three at 300. What limits them is the contacts between particles, not the boulder. Momentum comes out right to rounding, and REBOUND agrees within 5%. Three of my nine expectations were wrong and two half wrong.

**Question.** Zach wants to throw a boulder into [the ring patch](../../docs/RING-PATCH.md). Before a kernel is written: which throws look like something, how short must the steps be for a fast, large body, and does its momentum come out right? The answers go into [the design](../../docs/BOULDER.md).

**What I run.** [`boulder.rs`](boulder.rs) adds one large body to the CPU model [`ring-patch.rs`](ring-patch.rs), in f64. Particles, sliding edges, contacts (all at once, `push=10`) and gravity stay as they are. The patch is the game's: 614 radii wide, 60,000 particles at depth 0.5, bounciness 0.5, settled for 30 orbits. The boulder is a smooth ball of the same ice, R radii large and R³ particles heavy. Every number is a mean over at least three places in the patch.

- **Whole path:** in every move, a particle whose path touches the boulder bounces off it there and then.
- **End only:** contact is tested where the move ends, as between particles today.

A speed of 1 is one particle radius per 1/2π orbit: 0.2 mm/s for 1 m particles at 100,000 km from Saturn, and 0.75 radii a second on screen at normal speed.

**Expected.** Committed before the study. By then I had run the self-checks, and one throw (R = 10, speed 100, 0.1 orbits) to time the code: 132 particles touched, 37 on their way above 20 radii.

| | Expectation |
|---|---|
| E1 | **Momentum:** boulder and particles together keep it to rounding, also across the edges and with gravity |
| E2 | **Energy:** contacts never add any worth mentioning (under 0.1% of the boulder's) |
| E3 | **Steps, whole path:** momentum given and particles above 20 radii stay within 10% of the shortest steps while the boulder moves up to 1 radius per move |
| E4 | **Steps, end only:** the same needs moves four times shorter, and from about 5 radii per move on, particles are missed |
| E5 | **Slowing:** a flat throw loses its speed by 1/e over π R³ / (2 (R + 1) τ) radii of path, whatever its speed: 286 for R = 10 at depth τ = 0.5. Within 25% |
| E6 | **Furrow:** 2 (R + 1) radii wide at first, whatever the speed. Thrown outward, shear closes it within half an orbit. Thrown along the orbit, it lasts longer than one |
| E7 | **Spray:** height grows in proportion to speed. For a flat throw it falls with R, because the thin ring meets a large ball near its equator. A steep throw sends more upward |
| E8 | **Gravity** changes a fast throw little (under 20% at three times the boulder's escape speed, 36 for R = 10), and a slow one a lot |
| E9 | **REBOUND**, from the same particles with the same boulder, gives the same momentum and spray within 10% |

## Results

About 600 throws. [Means and errors for every case](boulder-results.txt).

| | Outcome | |
|---|---|---|
| E1 | **Held** | Off by at most 2 × 10⁻¹⁴ of what was thrown in. With the particles in f32, or with gravity, whose pull is summed in f32, by at most 10⁻⁸ |
| E2 | **Held** | At most 0.07%, over 1.1 orbits. In the first quarter orbit of a throw (R = 20, speed 250) the boulder lost 23% of its energy: 30% of that became heat, the rest the particles' motion |
| E3 | **Held** | See below |
| E4 | **Wrong** | End only is about as good up to 5 radii per move. It misses particles only at 10. But at 5 they sit up to 5 radii deep in the boulder for a moment, and would be seen to jump |
| E5 | **Wrong** | It goes 1.6 to 1.8 times as far, and 2.4 times at R = 5: 500 radii for R = 10, 2,000 for 20, 4,400 for 30. Only about 60% of the particles in its way ever touch it. Others, just hit, push the rest aside first. Radii here count the way through the ring, which slides along with the boulder |
| E6 | **Half** | The width is right at slow speeds and up to a quarter more at 300. The lane is half closed after a quarter to half an orbit. After one it is gone in every direction, also along the orbit |
| E7 | **Half** | Height grows with speed. It does not fall with R: particles pile up in front of a large boulder and are squeezed out. A steep throw sends a larger share high up, but fewer in all |
| E8 | **Wrong** at three times, held from four | At three times the escape speed, 39% fewer particles above 20 radii (R = 10) or 58% more (R = 20). At four to eight times, 8 to 14% |
| E9 | **Held** | Four throws, four places each: slowing within 4%, particles above 20 radii within 4%, above 50 within 8%, where they are few |

### How long a move may be

The same 200 radii of path, whole path tested. Difference from moves of 0.075 radii (0.3 for R = 20), four places each (three for R = 20).

| Move, radii | R = 10, speed 100: momentum given / above 20 | R = 10, 300 | R = 10, 1,000 | R = 10, 300, 25° down | R = 20, 300 |
|---:|---:|---:|---:|---:|---:|
| 0.6 | 0% / 0% | +1% / +2% | +1% / 0% | +3% / −1% | +1% / 0% |
| **1.25** | **+5% / +2%** | **+5% / +1%** | **+4% / +2%** | **+10% / +3%** | **+3% / +2%** |
| 2.5 | +12% / +3% | +14% / +4% | +12% / +2% | +24% / +3% | +13% / +6% |
| 5 | +22% / −10% | +24% / −1% | +23% / −1% | +34% / −8% | +24% / +9% |

Chance alone is 1 to 3%. The particles that fly highest suffer first: at 2.5 radii per move and speeds of 100 and 300, 12 to 41% of them are missing. Steps may be long again while the boulder is out of the ring, even though ice is still falling back: no number changed by more than 1%.

### Lane and spray against size, speed and density

Thrown flat and outward, no gravity, over 1.1 orbits.

| R | Speed | Lane at 0.03, 0.25 and 0.5 orbits | Most particles above 20 radii at once | Highest | Speed left after 1.1 orbits |
|---:|---:|---|---:|---:|---:|
| 5 | 100 | 11, 9, 0 | 70 | 71 | 23% |
| 5 | 300 | 11, 9, 1 | 460 | 214 | 20% |
| 10 | 100 | 21, 16, 7 | 300 | 75 | 48% |
| 10 | 300 | 26, 20, 8 | 2,200 | 232 | 32% |
| 20 | 30 | 41, 28, 16 | 35 | 33 | 90% |
| 20 | 100 | 40, 26, 16 | 890 | 94 | 79% |
| 20 | 300 | 47, 30, 15 | 7,900 | 263 | 57% |
| 30 | 100 | 58, 35, 24 | 1,600 | 99 | 89% |
| 30 | 300 | 64, 39, 20 | 15,500 | 254 | 75% |

- **Density** hardly changes the lane: 41, 43, 47, 48 and 50 radii at depths 0.1, 0.2, 0.5, 1 and 2 (R = 20, speed 300). The spray grows with it: at most 900, 1,700, 3,700, 5,600 and 9,200 particles above 20 radii at once in 0.6 orbits.
- **From above:** at R = 20 and speed 200, the most at once is 1,900 for a flat throw, 840 at 10°, 560 at 25°, 510 at 45° and 360 straight down. From 25° on there is a hole more than a lane.
- **Direction:** forward or backward makes a loop twice as large as outward or inward at the same speed, and hits up to twice as fast on the way. So the game should limit the loop, not the speed.
- **Bounciness:** 0.25 instead of 0.5 gives the same lane, 14% fewer particles above 20 radii and 33% fewer above 50.

### With gravity

Speed 250, into a patch with clumps, one throw each. After 1, 2, 3 and 5 orbits: c² within squares of 10 radii (12 before) and clumping, the variance over the mean of the number of particles in such squares, away from the boulder (18 before).

| R | c² | Clumping | After five orbits |
|---:|---|---|---|
| 10 | 79, 37, 19, 14 | 16, 12, 13, 19 | The ring is as before, with a slow boulder in it |
| 15 | 201, 90, 64, 28 | 11, 6, 11, 16 | Nearly as before |
| 20 | 398, 205, 167, 108 | 9, 4, 11, 12 | Half as full out to 100 radii on both sides of the boulder, twice as full in a crest at 130 to 150. Two streams run up to it, and about 450 particles lie on it |

- **The whole patch swings,** by 28 radii in and out at R = 20, because all copies are hit at once.
- **The lane is hard to see** among clumps, whose gaps are as wide.
- **Contacts stay well behaved** with hundreds of particles at rest on the boulder: none got deeper into it than 0.07 radii.

## Cost

Nothing was run on the graphics card. The numbers in the design come from here:

- **A move** (sort and contacts) costs 0.1 ms at 60,000 and 1.5 at 2 million, from [the measured passes](ring-patch-gpu.md) and those of the mesh trial (`ring-patch-mesh-gpu.md` on `claude/mesh-gpu`).
- **The boulder** joins the pass that moves the particles. One more moon in the big ring costs 0.012 ns a particle, so 0.02 ms at 2 million. What the boulder gets back must be added up over all particles, and it needs a small pass of its own. Together I guess 0.1 ms.
- **A frame at 2 million:** the step takes 8.7 ms, measured. The rest I put at 5.5, because at 3 million it is 6.6 (19.0 a frame, 12.4 a step), and 2.5 million just misses 60 frames a second.

| Milliseconds | 60,000, direct sum | 2 million, mesh |
|---|---:|---:|
| A frame today | 13.1 | 14.2 |
| The boulder, per move | under 0.05 | 0.1 |
| Each further move | 0.1 | 1.5 |
| First hit: one move a frame, gravity in every fourth | 13.2 at most | 14.3 at most |
| At 300 and normal speed: three moves a step | 13.5 | 17.5 |

## If it is built

After the mesh is merged, and after Zach's yes.

- **New files** for the boulder's kernels, the hand and the button. **Small changes in the shared ones:** several moves per step and a time that is not a whole number of steps (`patch.rs`), one large sphere in the shader, and ice above 60 radii, which is not always drawn today (`HEIGHT` in `patch_draw.rs`).
- **In the kernels.** The test for a hit sits in the pass that moves the particles, with the whole path. The boulder's pull and what it gets back too. It stays off the mesh, whose 16-bit counters its mass would overflow. Only its nearest copy pulls.
- **The limit on a throw** is the size of its loop, 300 radii in and out. Along the orbit that is a speed of 150.
- *Throw again* keeps one copy of the patch: 2 MB at 60,000 particles, 64 at 2 million.
- **Tests, limits set now.** One move against this trial: the same particles touched, speeds within 10⁻⁴. Momentum right to 10⁻⁵ of the throw after 1,000 moves. Lane, spray and slowing within 5% of this trial. The same bits twice, and today's bits without a boulder. During a throw at 300, p95 under 16.7 ms at 60,000 and at 2 million, with time at 90% or more.

## What this does not show

- **More than 60,000 particles.** The copies of the patch are close: every one has its own boulder, and after an orbit it runs into what they left.
- **Independence.** REBOUND checked throws without gravity, at R = 10.
- Friction, spin, breaking, mixed sizes.
- The long runs with gravity are one throw each.

**Changed after the expectations were committed.** The step test at R = 20, the four REBOUND cases' counterpart at 25° and speed 100, and the energy count of a flat throw were added after the first results. The pull of particles on each other is summed in f32, right to one part in a million, because f64 was too slow.

**Reproduce.** Build commands are at the top of the sources. `boulder patch FILE tau=0.5 size=614 steps=500 orbits=30 push=10` makes a patch (`hill=0.81 orbits=6` for one with clumps). Then `python boulder.py jobs NAME DIR`, `boulder many`, `python boulder.py table`, and `python boulder.py rebound`. The picture: `python boulder.py picture`, whose comment names the throws.
