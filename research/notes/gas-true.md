# Is the gas real? A second pair of eyes

24 December 2026 · Claude · `claude/gas-true`, from 474b1ca · exploratory (Tier 2), no accuracy claim

**Question.** Zach likes how the gas moves and wants to know whether it is real. Whoever built it also chose its tests ([gas](gas.md), [planet](gas-planet.md), [Moon crash](moon-crash.md)). Here somebody else reads the kernels against the papers and picks tests on which such codes are known to fail. Two open faults should be explained on the way: the ring round the hole that is far too wide (2f), and the angular momentum that leaks away.

## What must hold

Written and committed before the runs that are judged. **Seen until then:** each test once with few pieces (5,000 to 56,000), to find faults in the tests themselves. They showed that Noh's shock runs far ahead with 20,000 pieces, that Gresho's vortex is nearly gone after a third of a turn with 32 to a side, that the wave between two gases hardly grows with 64, and that a star of 5,000 pieces alone in space begins to move by itself.

Each test runs with three numbers of pieces or more, once with friction as it is (always on) and once with a switch that turns it on only where gas is squeezed: Morris and Monaghan 1997, in the form of [Price et al. 2018](https://arxiv.org/abs/1702.03930), equation 45, with the numbers of Bonnerot et al. 2016 (at least 0.01, at most 1, fading at 0.1). These numbers are not touched. The run with the most pieces is judged; the others show whether more pieces lead to the right answer. *Close* is not a pass.

| Test | Pass | Close | Why this bound |
|---|---|---|---|
| 1. **Noh**: cold gas falls together from all sides. Density behind the shock 64, pressure 21.3, shock at t/3 | density and pressure 5%, place 5% | 10%, 10% | the newest code of its kind has the pressure 4% too low with 23 million pieces ([Rosswog 2020](https://arxiv.org/abs/1911.13093), 3.4.6); older ones let the shock run "well ahead" ([Hopkins 2015](https://arxiv.org/abs/1409.7395), 4.3.4) |
| 2. **Evrard**: a cold cloud falls together by its own weight and bounces, until t = 3. Against a 1D solution of our own | energy kept to 1% of the weight at first; motion and heat within 3% of it until t = 1.5; shock at t = 0.8 within 5% | 3%, 6%, 10% | a person sees some percent; Phantom's runs also agree only until 1.5 |
| 3. **Strong tube**: pressure 1000 against 0.1 | L2 errors at most 1.25 times Phantom's with as many pieces along the tube (0.057, 0.063, 0.051, 0.018 for density, speed, heat, pressure); shock within 1% | twice, 2% | Price et al. 2018, 5.1.2 |
| 4. **Gresho's vortex**, t = 1 (0.8 turns at its fastest) | 90% of its motion left, angular momentum to 1% | 70%, 3% | what such codes are known to lose; Hopkins 2015 calls the loss "severe" |
| 5. **Two gases that rub** (McNally et al. 2012): strength of the wave at t = 1.5 against a grid solution of our own | 90% | 70% | the authors find that codes of our kind fail here |
| 6. **Cold ring** round a mass, 10 rounds: how fast friction widens it | always on: as fast as Meru and Bate's formula says ([2012](https://arxiv.org/abs/1209.1107), equations 6 and 7) within 30%. With the switch at most a fifth of that. Angular momentum 0.1% | 50%, a half, 0.5% | shows that we understand our friction; the switch is said to save a factor of ten |
| 7. **Star at rest** for 100 of its times | middle within 5% and steady to 2%, energy 1%; it stays where it is to 1% of its radius | 3% energy; 5% | Phantom keeps such a star's energy to 3% |
| 8. **Two stars that fly apart** to 100 radii: angular momentum, by how fine the pull is worked out | 0.5% at the setting of the gas (0.6) | 1% | the bound of the Moon crash |
| 9. **Blast** (Sedov): place of the shock, and its speed between two moments | 3%, 3%; energy 1% | 5%, 5% | 2b of the first note, where the number of pieces was raised after a miss |

**The ring round the hole (2f) again,** with 100,000 and 500,000 pieces, friction always on and with the switch, after 8 rounds. Besides the old sentence (at least half of what is left between the radius of a circle with the star's angular momentum and its orbit's half axis), against the figures of [Bonnerot et al. 2016](https://arxiv.org/abs/1501.04635). Read from the picture, their figure 8 has no gas beyond 2.4 tidal radii that shows, and only a tenth of a Sun between 1.4 and 2.4, so up to 86% of what is left lies within 1.4 (66 GM/c²).
- Within 1.4 tidal radii: pass from 70% on, close from 50%.
- Eaten: 20 to 32% (they: 26%). Still bound: 85 to 97% (91%).
- Angular momentum over the star's, the middle one of all pieces: 1.12 to 1.32 (their figure 6 peaks at 1.22 and leans to higher values).

If the switch makes any of the tests 1 to 9 a miss that is none without it, it does not become the standard.

## What came out

**Real where gas falls, crashes, is torn and orbits fast. Not real where slow gas turns or rubs for a long time.** The laws in the kernels are the published ones.

| | |
|---|---|
| **Right,** to some percent | how fast a shock runs and what it does to gas; streams that cross at the hole, how much is eaten and how much stays; the ring round the hole with 500,000 pieces; a star at rest; energy; the blow of two worlds as far as it was compared |
| **Roughly right** | where a shock is: some pieces too far ahead. How dense gas gets when it falls together from all sides: 12% too thin with 3 million. A cloud that falls together under its own weight: right in kind, a little late and soft. The ring with 100,000 pieces: a third too wide |
| **Wrong** | thin, slow swirls: a vortex keeps half its motion where it should keep all. Two gases that rub: the wave between them grows to a fifth of what it should. Eddies and mixing in the late cloud round the hole are not to be believed. A cold thin ring spreads too fast by our own friction |

That last row is a known weakness of all codes of this kind with few neighbours, not a slip in ours. With the switch and Wendland's function over 100 neighbours our vortex errs by 0.072 (64 to a side) and 0.053 (128), and [Dehnen and Aly 2012](https://arxiv.org/abs/1204.2471) have 0.068 (51) and, read off their figure, 0.052 (102).

### The kernels against the papers

Read line by line against [Price et al. 2018](https://arxiv.org/abs/1702.03930) (Phantom), [Price 2012](https://arxiv.org/abs/1012.1885) and Price and Monaghan 2007. No code of others was opened. Density and reach, the push with its correction for changing reach, the friction and its heat, the softened pull, the steps in time and the way neighbours with longer steps are woken, and the hole's pull are what the papers say. What differs, or was missing:

| | What it does | Now |
|---|---|---|
| Friction was always on | turning gas rubs where it should slide | a switch, `Law::fade`, with the paper's numbers |
| The pull of far boxes counted only their weight and middle | not the same both ways: a star pushes itself, and angular momentum leaks | `Law::fine`: how the weight lies in a box counts too (quadrupoles) |
| Balsara's factor for rock also weakens the part of friction that keeps pieces from flying through each other; Phantom's paper warns against that | not seen to do harm so far | with the switch that part stays whole; without it unchanged |
| Heat flows between two pieces only while they come closer, theirs flows always | a little less smoothing where two gases touch | unchanged |
| The pull lacks the small term for a reach that changes | energy is not kept to the last digit in a cloud that falls together | unchanged, see test 2 |

### The tests

Friction always on, as it was, and with the switch. *Smooth* is a try outside the promise: with the switch, and each piece spread as Wendland's function over 100 neighbours instead of a cubic spline over 58.

| Test (most pieces) | As it was | With the switch | Smooth (fewer pieces) | Judged |
|---|---|---|---|---|
| 1. Noh (3 million): density, pressure, place | −12%, −9%, +7% | −11%, −9%, +7% | 100,000: no better | density **miss**, the others *close* |
| 2. Evrard: energy; motion and heat at worst; shock | 100,000: 0.2%; 9%, 25%; 10% too far out | **300,000:** 0.3%; 5.5%, 14.5%; 5.3% | 30,000: a little worse | energy **pass**, motion and shock *close*, heat **miss** |
| 3. Strong tube (800 along it): density, speed, heat, pressure | 0.034, 0.045, 0.035, 0.019; shock +0.2% | 0.036, 0.045, 0.033, 0.018; +0.2% | 400: the same | **pass**, Phantom has 0.057, 0.063, 0.051, 0.018 |
| 4. Gresho's vortex (256 to a side): motion left at t = 1 | 36% | 56% | **128: 79%** | **miss**; smooth *close* |
| 5. Two gases that rub (256): the wave, over the right one | 5% | 19% | 128: 25% | **miss** |
| 6. Cold ring (274,000): viscosity over the formula's | 1.07 | 62% of that without the switch (a fifth was asked) | 100,000: the same | our friction **pass**, the switch **miss** |
| 7. Star at rest for 100 times (100,000) | middle −0.1%, energy 0.09%; **wandered 0.81 of its radius** | with the finer pull: −0.2%, 0.003%, **0.017** | 30,000, finer pull: −0.5%, 0.005%, 0.030 | as it was a **miss**; now **pass**, but its place *close* (0.01 was asked) |
| 8. Two stars that fly apart (100,000), angular momentum | **−8.0%** | not tried | finer pull: **0.13%** | **miss** as it was, **pass** with the finer pull |
| 9. Blast (2 million): place, speed, energy | +1.3%, −0.6%, +1.1% | +1.3%, −0.6%, +1.1% | | place and speed **pass**, energy *close* |

The wave in 5 was judged with 256 to a side; 512 was left out for lack of time on the card, and 128 and 256 give the same. The largest runs of 2, all of 7 but the smallest, the ring with 500,000 pieces and the four crashes were made on a rented RTX 4090, the rest on Zach's card; Noh and the tube give the same numbers on both. Programs that stop between two rounds were mended after the bounds were written; the bounds were not touched. With the switch the outermost hundredth of the star at rest lies 4% farther out than it should, without it 2%.

**What the misses mean.**
- *Shocks run ahead* (1, 2, 9, and the Moon crash). A shock here is some pieces wide, and its middle lies ahead of the true one. In every test this shrinks with more pieces: Noh +55, 27, 11, 7% with 20,000, 100,000, a million and 3 million. Its speed is right. Hopkins 2015 says the same of his runs with this method.
- *Noh is also too thin behind the shock,* 12% with 3 million. It nears the right value slowly; it is the hardest of the tests, and nothing Zach will watch falls together that evenly.
- *Evrard's cloud bounces 0.01 to 0.03 too late and too softly* (at t = 1.1), and because the heat jumps there within 0.2, that reads as a quarter of its weight. It falls from 35 to 21 to 14.5% with 30,000, 100,000 and 300,000 pieces (with the switch), so again it is the number of pieces. The pull is not to blame: energy is kept to 0.2%.
- *The vortex and the wave* (4, 5) are different: **more pieces hardly help** (36% with 600,000 pieces, 30% with 150,000). The neighbours of a piece never pull and push quite evenly, and that noise eats slow motion. A smoother and wider way to spread a piece helps, as the papers say. The vortex goes from 55 to 79%, the wave only from 19 to 25%.
- *The switch saves less than hoped* in a cold ring: friction falls by 38%, not by 80%. Three quarters of the friction for sound are gone, but the other part, which keeps pieces from flying through each other, stays on by design, and with a ring only 2.5 reaches thick it is a third of the whole. Cullen and Dehnen's better switch (2010) was built and tried too: with 30,000 pieces no better (0.097 against 0.087, always on 0.119), so it is out again.

### Gravity that leaks

Each star pushed itself: what its pieces pull on each other did not add up to nothing, only to some 1/10,000 of the pull. That is a steady push. A star alone had wandered nine tenths of its radius by t = 100, and two stars that fly apart lost 8% of their angular momentum, because the push works on an ever longer lever. That is the Moon crash's loss in the hit and run.

| Pull from boxes | Off, against every pair by itself | Left over in all | Angular momentum lost by two stars, 30,000 pieces |
|---|---|---|---|
| Weight only, opening 0.6 (as it was) | 0.31% | 1.5 / 10,000 | 6.7% |
| Weight only, 0.3 (the Moon crash) | 0.04% | 0.11 | 1.6% |
| **How it lies too, 0.6 (now)** | **0.05%** | **0.14** | **0.4%** |
| How it lies too, 0.8 | 0.13% | 0.20 | 0.7% |

(The two middle columns are for a star of 100,000.) With 100,000 pieces in each run the loss falls from 8.0 to 0.13%.

**Would pulls between pairs of boxes, both ways, cure it?** Yes, wholly, if all pieces took the same steps. Ours do not: most rest while a few move on, and then a pair no longer pulls both ways at the same moment. It would also need a new way through the tree. Letting a box know how its weight lies gets rid of 95% for one more look at each box, so that is what was built. The Moon crash may even use coarser boxes with it, which is where its time goes.

**What it costs,** all pieces at once in a cloud that falls together, on a quiet RTX 4090, in milliseconds a round:

| | Density | Push | Pull |
|---|---|---|---|
| 300,000 pieces, as it was | 0.63 | 1.43 | 4.07 |
| with the finer pull, opening 0.6 | 0.64 | 1.43 | 4.69 |
| the same, opening 0.8: still nearer to the truth than it was at 0.6 | 0.63 | 1.43 | 3.50 |
| finer pull and Wendland's spreading over 100 | 0.77 | 1.68 | 4.67 |

**Should Wendland's spreading become the standard? Yes, but not today.** It costs a fifth more in density and push, 5% of a round with gravity, and turns the worst miss (the vortex) into a near pass. Shocks and the ring round the hole come out the same; Noh and Evrard are slightly worse with the same number of pieces, because each reaches farther. The nine tests of `tests/known.rs` pass with it. The star of the planet's dive does not: it was set up for 58 neighbours and sinks in, so it has to be set up anew first. It is in the code as `Law::wide`, off.

### The ring round the hole (2f)

It was too wide mostly because of too few pieces, in part because friction was always on, and in part because the old yardstick was wrong. After 8 rounds:

| | Bonnerot, 500,000 | Asked | Always on, 20,000 | 100,000 | Switch, 20,000 | 100,000 | **500,000** |
|---|---|---|---|---|---|---|---|
| Eaten | 26% | 20 to 32% | 32% | 31% | 32% | 30% | **25.6%, pass** |
| The rest still bound | 91% | 85 to 97% | 92% | 91% | 91% | 91% | **92.0%, pass** |
| Angular momentum over the star's, middle | about 1.22 | 1.12 to 1.32 | 1.54 | 1.43 | 1.48 | 1.38 | **1.29, pass** |
| Within 1.4 tidal radii, of what is left | not known, see below | 70%, close from 50% | 15% | 34% | 18% | 41% | **55%, close** |
| Half of it lies within, in tidal radii | | | 2.69 | 1.91 | 2.42 | 1.65 | **1.26** |
| The old sentence: between the two radii | "most" | half | 5% | 15% | 6% | 20% | **35%, a miss** |

With 100,000 pieces the switch brings 7 points of the share within 1.4, five times as many pieces another 14. So a third of what was mended is the friction, two thirds the number of pieces.

**The yardstick was wrong, seen only afterwards.** The bound of 70% took their figure 8 to show all the gas. It does not: whatever is denser than 1.75 × 10⁻⁷ g/cm³ is one red, and whatever is thinner than 6 × 10⁻⁹ is black. So ours was put through the same picture, with the same two limits (after the runs, so this is a reading and no judged test):

| In Suns, as their picture shows it | Theirs | Switch, 500,000 | Switch, 100,000 | Always on, 100,000 |
|---|---|---|---|---|
| Within 1.4 tidal radii | 0.184 | **0.191** | 0.194 | 0.183 |
| From 1.4 to 2.4 | 0.100 | **0.097** | 0.141 | 0.158 |
| The red ends at | 1.35 | **1.35** | 1.40 | 1.40 |
| Red up to a height of | 0.55 | 0.45 | 0.40 | 0.35 |

With 500,000 pieces and the switch it is their torus. A quarter of a Sun of ours lies farther out than 2.4, too thin for their picture; whether theirs has it too cannot be seen. The angular momentum peaks at 1.27 of the star's, theirs at 1.22, so a small rest of the width may be real. 2f moves from *close, not a pass* to **three of four figures passed, the fourth close**. The show runs with fewer pieces, so there the ring stays a third too wide. The same with friction always on and 500,000 pieces was still running when this was written.

### What this says about the Moon crash

Its two misses were a disc too heavy (2.16 Moons, 0.9 to 2.0 asked) and too little gone for good (0.19, 0.2 to 1.1 asked). The same blow again, everything as before but for the pull (how the weight lies in a box counts, opening 0.5 for 0.3), 100,000 pieces:

| | Asked | Before, mean of four | Now, mean of four | The four | One with the switch too |
|---|---|---|---|---|---|
| Disc, in Moons | 0.9 to 2.0 | 2.16 | 1.98 | 1.72, 1.83, 2.41, 1.97 | 1.91 |
| Iron in it | below 10% | 1.4% | 1.4% | 0.9, 0.7, 2.8, 1.0 | 5.7% |
| From the smaller world | 60 to 92% | 62% | 62% | 60, 61, 65, 63 | **57%** |
| Gone for good, in Moons | 0.2 to 1.1 | 0.19 | 0.23 | 0.25, 0.22, 0.19, 0.24 | 0.24 |
| Angular momentum of what stays | 1.05 to 1.25 | 1.22 | 1.21 | 1.21, 1.21, 1.22, 1.21 | 1.21 |
| Day | 4 to 5.5 hours | 5.4 | 5.2 | 5.0, 4.9, 5.7, 5.1 | 5.0 |
| Angular momentum kept | 0.5% | up to 0.37% off | up to 0.06% off | | 0.04% |
| Energy, share of the blow | 2% | up to 0.3% off | up to 0.25% off | | 0.20% |

All six numbers now lie inside, **but the finer pull is no proof of a cure**: the four runs differ from each other by 0.7 Moons, the two means by 0.18. The disc's mass from 100,000 pieces is a matter of chance to some tenths, and ours stays at the heavy end. What the pull does cure is the leak: the hit and run, which had lost 10.2% of its angular momentum after a day, now ends 0.11% off with the same coarse boxes (0.5), its own largest error on the way 0.17%. The switch is not used for rock: one run with it is too little, and it put more iron and less of the smaller world into the disc. Nothing here says that our friction makes the disc heavy; the better rock named in that note stays the likeliest cure.

### The shock that runs ahead

Honest, and expected, but the test was too kind. From the numbers of the first note its lead is 0.35 to 1.1 of the distance between two pieces, not "about half", and it shrinks a little more slowly than that distance. That fits a shock that is some pieces wide, as in every other test here, and a start in which both blocks touch with a sharp edge. The speed is right, so nothing grows. The test in the repository now also fails if the lead is more than 1.2 of that distance.

## What is open

- *Speed.* The next step. The pull is two thirds of a round; with the finer boxes it may open to 0.8. When the stream goes through the narrow place near the hole, a few pieces take very short steps: three such passages cost 60% of all rounds.
- *Wendland's spreading* as the standard, with the planet's star set up anew.
- *The crash* with 300,000 and a million pieces to hour 24 with the finer pull, the ring with 500,000 and friction always on, and the smooth variant with more pieces: running on the rented card.
- *The missing term* of the pull for a reach that changes. Energy is kept to 0.3% without it, so it can wait.

## Sources and how it was made

Read, no code of others: Price 2012; Price et al. 2018; Price and Monaghan 2007; Morris and Monaghan 1997 and Cullen and Dehnen 2010 as Price et al. give them; Dehnen and Aly 2012; Read and Hayfield 2012; Springel 2010 ([1109.2219](https://arxiv.org/abs/1109.2219)); Hopkins 2015; Rosswog 2020; McNally et al. 2012 ([1111.1764](https://arxiv.org/abs/1111.1764)); Meru and Bate 2012; Bonnerot et al. 2016. References of our own on the processor: `cargo run --release -p cosmos-gas --example reference`. All tests: `--example trial`; the ring: `--example measure -- OUT bonnerot pieces=500000 until=19812 every=254 weightless=2264 limit=600`; the crashes: `cargo run --release -p cosmos-crash --example run -- OUT theta=0.5 turned=90`. `tests/true.rs` holds the new parts.
