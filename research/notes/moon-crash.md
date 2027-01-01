# The crash that made the Moon

24 December 2026 · Claude · `claude/moon-crash`, from 1828e05 · exploratory (Tier 2), no accuracy claim

**Question.** A world as heavy as Mars hits the young Earth. Can Cosmos Engine show that live, with matter that behaves like rock and iron, and does it come out as published runs say: a disc from which a Moon could form?

## What must hold

Written and committed before the runs that are judged. Seen until then: both worlds at rest for 12 units of time (their density was already close to the solution), and three starts of the classic crash with 100,000 pieces, stopped at the latest 4 hours after the touch, to find faults. At that time 2.5 Moon masses were in orbit, a large piece of the smaller world among them. No run had reached 24 hours.

Lengths in radii of the Earth; a unit of time is 807 s, so an hour is 4.5 units.

**1. The material and the worlds.** Tillotson's equation of state with the numbers of Reinhardt and Stadel 2017: iron, and olivine for the rock. Worlds of 0.887 and 0.133 Earth masses, 30% of it iron, 1000 K at the surface, nowhere hotter than pressure makes them.
- a. *Alone at rest*, 20 units after nothing calms them any more: the energy steady to 1% of the heat in them, the radius that holds half of the pieces to 0.5%.
- b. *Density inside* against the solution of the equations of balance: every sixteenth of the pieces within 2%, but for the outermost two (5%). The solution itself is checked by a second program (Python, SciPy) to 0.2% in radius and 1% in the pressure at the middle.
- c. *At the core's edge*, where smoothed particles usually go wrong: the pieces within one reach of it, on both sides, within 3% of the solution.
- d. *Shock:* two blocks of rock, and two of iron, hit each other at 2 × 4 and 2 × 8 km/s. Density, pressure and heat behind the shock within 3% of the jump conditions for this material, the shock within 3% of its way.

**2. Kept in the crash** (24 hours): energy to 2% of the energy of motion at the start, angular momentum to 0.5%.

**3. The classic crash against published runs.** 45°, at the speed of escape, no spin: the first case of Kegerreis et al. 2022. Its angular momentum is that of Canup 2004's runs with a mass share of 0.13 and b = 0.73 (1.24 for 1.25 of today's Earth and Moon). Counted as Canup does, 24 hours after the touch, with about 100,000, 300,000 and 1,000,000 pieces, and three more times with 100,000 and the smaller world turned.

| | Published | Agreement is |
|---|---|---|
| Mass of the disc, in Moons | 1.09 to 1.62 (Canup 2004, table 1, share 0.13, b = 0.72 to 0.756, speed of escape); 0.92 to 1.75 (Canup and Asphaug 2001, table 1, Tillotson, share 0.107 to 0.115, angular momentum 1.10 to 1.20) | 0.9 to 2.0 |
| Share of iron in it | 2 to 9%; 1 to 3% | below 10% |
| From the smaller world | 75 to 89%; about 70% for such blows as Kegerreis et al. 2022 sum up, and 60 to 70% in the moons of their own runs | 60 to 92% |
| Gone for good, in Moons | 0.27 to 0.86; 0.50 to 0.74 | 0.2 to 1.1 |
| Angular momentum of what stays, over today's | 1.10 to 1.21; 0.99 to 1.12 | 1.05 to 1.25 |
| Length of the day | 4.6 hours (Canup 2004, the run of figure 2) | 4 to 5.5 hours |

Why so wide: the same code with the same blow and other numbers of pieces gives 1.41 to 1.62 Moons, two equations of state differ by some tenths, and Kegerreis et al. find that below 3 million pieces the details of such a crash depend on chance. A mean of the four runs with 100,000 pieces counts, not the best one. A run outside is *a miss* and is said.

**4. Controls.** A head-on blow of the same two worlds leaves less than a tenth of the classic disc. In a faster, more grazing one (56°, 1.25 times the speed of escape) more than half of the smaller world flies on in one piece and does not come back.

**5. Live on the RTX 5060 Ti** at 2560 × 1440, from before the touch to 24 hours after it: 95 of 100 frames under 16.7 ms, with as many pieces as that allows, at least 50,000. The touch comes within half a minute, a disc within three minutes.

**6. Handsome.** Two dark worlds with an edge and a night side, magma that glows by the heat of the simulation by one rule, a glowing arm, no loose dots in place of matter. Zach decides.

The tests of `cosmos-gas` still pass.

## What came out

It works and it looks like the crash in the papers: the smaller world is smeared into an arm, its iron falls onto the Earth's core within hours, and rock stays in orbit, often with a lump as heavy as the Moon. **Two of the six published numbers are missed**, both narrowly, and the first run lost too much angular momentum.

The classic crash, 24 hours after the touch:

| | Agreement is | 100,000 pieces, mean of four | The four | 300,000, **only until hour 12** |
|---|---|---|---|---|
| Mass of the disc, in Moons | 0.9 to 2.0 | **2.16, a miss** | 2.11, 2.02, 2.16, 2.33 | 2.12 |
| Share of iron in it | below 10% | 1.4% | 0.6, 1.7, 2.5, 0.9 | 4.9% |
| From the smaller world | 60 to 92% | 62% | 61, 61, 64, 63 | 67% |
| Gone for good, in Moons | 0.2 to 1.1 | **0.19, a miss** | 0.17, 0.22, 0.18, 0.19 | 0.22 |
| Angular momentum of what stays | 1.05 to 1.25 | 1.22 | 1.22, 1.21, 1.22, 1.22 | 1.21 |
| Length of the day | 4 to 5.5 hours | 5.4 | 5.4, 5.0, 5.5, 5.6 | 5.3 |
| Energy, share of the blow | 2% | | −0.2, +0.3, −0.3, 0.0% | not summed |
| Angular momentum kept | 0.5% | | −0.30, +0.04, −0.37, −0.12% | −0.07% |
| Largest lump beyond the Roche limit, in Moons | not judged | | 1.3, 0.3, 1.3, 1.6 | 0.9 |

**Open: the runs with more pieces are not finished**, so the promise above to judge 300,000 and 1,000,000 at hour 24 is not kept yet. They were stopped because the card was needed. At hour 12 the four small runs had 1.92 to 2.2 Moons in orbit and moved by at most 0.2 after that, so 300,000 looks the same; that is a hint, no result. A million was run until hour 9.5, for the film, with coarser gravity (0.5) and was not counted: a lump of 1.9 Moons, 2% iron and two thirds of it from the smaller world, was in orbit 4 radii away.

The rest of the list:

| Point | Held? | Ours |
|---|---|---|
| 1a. Alone at rest | yes | energy 0.02% and 0.01%, half radius 0.11% and 0.03% |
| 1b. Density inside | yes | within 0.8%, the outermost two sixteenths −2.5% (5 allowed). Our solution and SciPy's: 0.01% in radius, 0.02% in pressure |
| 1c. Core's edge | yes | iron +1.3% and −0.2%, rock −0.8% and −0.1% |
| 1d. Shock | **in part** | density, pressure and heat miss once with 330,000 pieces (pressure −3.7%) and are within 1.3% with 1.3 and 3.6 million. The shock's **place misses**: 3 to 9% too far with 330,000, 4 to 6% with 1.3 million, 2 to 5% with 3.6 million. Its speed is right to 2.8% |
| 2. Kept | **not at first** | the first run lost 1.8% of its angular momentum. With finer gravity 0.04 to 0.37%, energy to 0.3% |
| 3. Published runs | **four of six** | table above |
| 4. Head-on | yes | 0.01 Moons in orbit, against 2.16. Stopped at hour 20 of 24, nothing had changed since hour 4. Energy 2.0% off (coarse gravity, 0.5) |
| 4. Hit and run | yes, **but** | 83% of the smaller world flies on in one piece, 85 radii away after a day and far too fast to come back. With the coarse gravity (0.5) this run lost 10% of its angular momentum, nearly all of it once the two were more than 55 radii apart |
| 5. Live at 2560 × 1440 | yes, with 100,000 pieces | 95 of 100 frames under 12.7 ms, 0.07% over 16.7. The touch comes after 18 seconds, an arm and a disc within 80, and a day has passed after four minutes. After the blow the card manages about half the speed the clock is set to, so the clock slows down, not the picture. Measured without a window. The pull of far pieces is coarser there (0.7): a run with it kept its disc (2.15 Moons) and lost 0.8% of its angular momentum; one with 60,000 pieces ended with 1.76 Moons and lost 4%, and 4% of the energy |
| 6. Handsome | Zach decides | **not met to the letter:** close up, thin debris is still seen as separate dots |
| `cosmos-gas` | yes | its 9 known tests and the 7 quick ones of the planet pass; its slow ones were not run again |

**What failed, and what we did about it.**
- *The disc is too heavy by a tenth, and a little too little gets away.* Not repaired: turning a knob until it fits would prove nothing. Canup 2004 finds that Tillotson's rock gives heavier discs than one that melts and boils properly, so this is the side on which to be wrong. All four runs lie above 2.0. The papers' own runs reach 1.75.
- *Angular momentum.* The pull of far pieces is worked out from boxes of them, and is not quite the same both ways. From one and the same state at hour 6, boxes half as coarse (0.3 for 0.5) cut the loss until hour 10 from 0.58 to 0.17%, and shorter steps to 0.39%. So the boxes do most of it, but not all, and how much is lost also differs from run to run: a whole run with 0.7 lost less than the first with 0.5. **The finer gravity was chosen after the first run had failed**; the four runs in the table all use it. The first run stays a miss: 1.8% lost, disc 1.99, iron 0.6%, 62% from the smaller world, 0.18 gone, 5.4 hours. The disc hardly cares.
- *The shock's place.* It is too far ahead by about half the distance between two pieces, whatever its speed. That is a head start, no wrong speed: measured between two moments the speed is right. **That second measurement was added after the first had missed.** The test in the repository checks the speed.
- *A hot spot* of some 20 pieces in the middle of each core comes from letting the worlds settle. It is there before the crash, shows as a small star when cut open, and carries next to no heat.

## What is real, what is not

**Real:** both worlds are iron and rock that push on themselves, are heated by shocks and squeezing, and attract each other, every piece every other one, all the time. Masses, sizes, speeds and times fit each other. Colour and brightness of all that glows come from the heat of the simulation by one rule, and that glow lights the rock around it. Nothing is steered: arm, disc and lump come out by themselves.

**What our rock cannot do.** Tillotson's formula knows no mix of melt and vapour and no temperature; ours is the heat above that of cold rock, and boiling is put in by hand for the picture only. Rock has no strength. No light cools anything, so it glows too long and the vapour stays too hot. Neither world turns before the crash. A piece is a lump about 240 km wide with 100,000 of them, so the lumps in orbit are a handful to some thousand pieces, and which of them becomes a moon is chance (Kegerreis et al. 2022 want more than 3 million).

**Made up:** the grain of the crust with its craters, which goes with the rock; the dark skin on young melt; the wisps in the vapour. Vapour is shown much thinner than it is. Heat is shown 2.8 times cooler and with less contrast, and nothing hotter than 8,000 K. The night side gets a little more starlight than it should.

**And the story itself:** nobody knows that the Moon was made like this. The glancing blow explains its orbit and its small iron core, but not why its rock is so much like the Earth's: in ours, too, 62% of the disc comes from the other world.

## What is missing

**To be right.**
- *Finish 300,000 and a million to hour 24,* and the energy of both. Only then is it known whether the disc stays too heavy.
- *A better rock.* One that melts and boils with the heat this takes (ANEOS or its successors, as tables) is the likeliest cure for the heavy disc, and gives a real temperature. This is the largest piece of work.
- *Gravity that is the same both ways.* Boxes that know more than their middle, or pulls worked out between pairs of boxes, would keep the angular momentum with coarse boxes. In a hit and run, where the two end far apart, the loss is worst.
- *Light that cools,* for the skin of the melt and the vapour.
- *Worlds that turn* before the blow, and other masses and angles held against published runs.

**To be fast.** Gravity takes more than half of each round. After the blow a round costs twice as much as before it, and the clock drops to half speed. Better boxes (above) would pay twice. Nothing here has been optimized yet beyond steps of different lengths and the cap on how far a lone piece reaches.

**To look good.** Thin debris has to be drawn as sheets and spray instead of lumps; the molten Earth is too even in its colour; the hot dot in the core should go.

**For the game.** It needs the card to itself while it runs, so it can only be a scene of its own, as the torn star is, with a cut from the sandbox and back. The worlds settle for some seconds at the start; two settled ones are 3 MB and could be packed in. Any two worlds can be sent at each other the same way, but only the classic blow has been held against published runs. No weaker card was tried.

**Not checked:** against another code with the same start; how much rock really boils; the disc after 24 hours; other angles and speeds than these three; other cards than the RTX 5060 Ti (the pictures were also drawn on the built-in graphics of the processor).

**Sources.** Read, in the parts named: [Canup 2004](http://www2.boulder.swri.edu/~robin/canup2004a.pdf) (table 1, figure 2); [Canup and Asphaug 2001](http://www2.boulder.swri.edu/~robin/canupasphaug2001.pdf) (table 1); [Kegerreis et al. 2022](https://arxiv.org/abs/2210.01814); [Reinhardt and Stadel 2017](https://arxiv.org/abs/1701.08296) (material, table A1). No code of others was used.

Run it: `target/opt/cosmos-crash.exe` or `cargo run --release -p cosmos-crash`. Tests: `cargo test --release -p cosmos-crash`. The slow one (`-- --ignored`) was not run and must fail as it stands, because the disc is too heavy; its bounds were left alone. The judged runs: `cargo run --release -p cosmos-crash --example run -- OUT turned=0` (90, 180, 270). Tables of all runs, and states from which the two large ones can go on: `target/moon-crash-runs` (not in the repository).
