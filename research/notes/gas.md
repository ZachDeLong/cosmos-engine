# Gas: a star whose pieces push on each other

24 December 2026 · Claude · `claude/gas-test`, from 06c6ce8 · exploratory (Tier 2), no accuracy claim

**Question.** Can Cosmos Engine do gas, live: a star that a black hole tears apart, whose pieces push on each other, and does it look clearly better than today's star (400,000 pieces that feel only the hole)? If yes, gas is the next big thing after 0.4. If not, we write down why and move on.

**Earlier work.** [ADR-060](../../decisions/ADR-060.json) and [the black hole's note](black-hole.md): the pieces of the star fall exactly, but "streams of a torn star pass through each other". Nothing in the catalog on gas.

## What must hold

Written and committed before the runs that are judged. Until then only one star of 100,000 pieces had been calmed down for a second, to see that the kernels run.

**1. The stream comes round, runs into itself, heats up there and glows from that heat.** In the case that is shown:
- a. The gas gets at least 5 times as much heat from shocks in the quarter of an orbit after the first crossing as in all the time before.
- b. That heat is made where the crossing must be: at a distance from the hole within 25% of where two turns of the star's own orbit cross, worked out for one body alone.
- c. The colour and light of a piece come from its heat and density in the simulation, by one rule for all pieces and all times. Controls: without pressure, and with Newton's pull instead of Einstein's, there is no such crossing or no heat.

**2. It agrees with what is known.**
- a. *Shock tube* (density 1 and 0.125, pressure 1 and 0.1, exponent 5/3), against the exact solution at t = 0.2: speed and pressure between shock and fan within 3%, the shock within 0.02 of its place (tube of length 1).
- b. *Blast wave* in cold gas against Sedov's solution: the shock's radius within 3%.
- c. *A star at rest* (n = 1.5): over 20 of its own times (√(R³/GM)) without help, the density in the middle within 5% of Lane and Emden's and steady to 2%; half the mass within the right radius to 2%; energy kept to 1% of the star's own.
- d. *Turning orbits*: one body on the orbits of Bonnerot et al. 2016 turns by 89.7° and 13.5° a round, as they say, to 0.2°.
- e. *Fall-back* of a star like the Sun (exponent 5/3) torn on a parabolic way at the edge of the tide (β = 1) by a hole of a million Suns: Guillochon and Ramirez-Ruiz 2013, equations A5 and A7, give the peak after 0.162 years with 1.33 Suns a year. Ours, worked out in the same way from the energies after the tearing: both within 25%.
- f. *The stream that crosses itself*: their run RA5e.8 (Sun, a million Suns, β = 5, eccentricity 0.8). They find: first crossing at 1.2 periods after the first gas is back at the hole; after 8 periods 26% of the gas is eaten and 91% of the rest bound; a thick ring, most of it between the radius of a circle with the star's angular momentum and the orbit's half axis. Ours: crossing between 1.0 and 1.4; 15 to 40% eaten; at least 80% bound; at least half of what is left between those two radii.

**3. Smooth on the RTX 5060 Ti.** 2560 × 1440, gas and picture together, from the throw to the ring: the median and the 95th of 100 frames under 16.7 ms, with at least 100,000 pieces, and the crossing at the latest two minutes after the throw.

**4. Side by side with today's star it looks clearly better.** Zach decides.

The bounds in 2 are what a person could see (some percent) or, for e and f, how far published runs with other codes and resolutions differ. One miss in 2e or 2f is *close*, not a pass, and is said.

**Sources, read for this** (numbers checked in the papers, not from memory): Bonnerot, Rossi, Lodato and Price 2016 ([arXiv:1501.04635](https://arxiv.org/abs/1501.04635)): sections 2 and 3, table 1, figures 5 to 7 and 12. Guillochon and Ramirez-Ruiz 2013 ([arXiv:1206.2350](https://arxiv.org/abs/1206.2350), with the erratum): appendix. Lodato, King and Pringle 2009 ([arXiv:0810.1288](https://arxiv.org/abs/0810.1288)): the spread of energy. Tejeda and Rosswog 2013 ([arXiv:1303.4068](https://arxiv.org/abs/1303.4068)): equations 2.8 to 2.16.

## What came out

| Point | Held? | Ours |
|---|---|---|
| 1a. Heat after the first crossing | yes | 11 times as much in the quarter orbit after it as in all the time before (5 asked). The crossing is taken as the first moment when more new heat is made beyond 25 GM/c² than nearer, a rule chosen afterwards. |
| 1b. Made where the orbit crosses itself | yes, not cleanly | One body alone crosses its own way at 47.6 GM/c². The most heat is made at 37.5 (21% nearer), half of all of it between 36 and 60. A third is made closer than 25, where the stream is squeezed on its way past the hole. |
| 1c. Controls | yes | By t = 2,700: with Newton's pull a fiftieth of the heat, without a push between the pieces none. |
| 2a. Shock tube | yes | speed +0.5%, pressure −2.8%, shock 0.005 off. The block of gas was made wider after the first try, where its sides leaked into the middle. |
| 2b. Blast | yes | radius +2.0% with 453,000 pieces. With 90,000 it was +3.7% and failed; the number was raised after that. |
| 2c. Star at rest | yes | middle −0.7% and steady to 0.2%, half-mass radius −0.1%, energy 0.7%. Its pieces slowly get noisier. |
| 2d. Turning orbits | yes | 89.71° and 13.44° |
| 2e. Fall-back | yes | peak of 1.43 to 1.49 Suns a year after 0.141 to 0.150 years, by the width of the bins: +8 to +12% and −8 to −13% |
| 2f. Bonnerot's RA5e.8 | **close, not a pass** | First crossing 1.2 periods after the first gas is back (they: 1.2). After 8 periods 32% eaten (26%) and 92% of the rest bound (91%). But **only 16% of what is left lies between the two radii; at least half was asked.** Our ring is puffed up: half of the gas is farther out than 93 GM/c², two tidal radii. Theirs is densest at one and ends at about 2.5. |
| 3. Smooth at 2560 × 1440 | yes, just | 100,000 pieces from the throw to t = 3,000 at the speed of life: a frame takes 7.4 ms in the middle, 95 of 100 are under 15.5 ms, 2% are over 16.7. First crossing after 110 s. **While the stream crosses itself it is on the edge:** there 95 of 100 are under 17.5 ms. With 150,000 the 95th is 18.2 ms and the clock runs 14% slow, so 100,000 it is. Measured without a window, with other programs using about 60% of the processor. The first measurement failed late in the run (the picture took up to 16 ms); large soft pieces are now drawn at a quarter of the size, which changes no pixel by more than 1 of 255. |
| 4. Clearly better than today's star? | Zach decides | `target/video/gas/side-by-side.mp4` |

The runs for 1, 2e and 2f had 100,000 pieces. ## Added later: why 2f's ring is too large

24 December 2026, while building [the planet](gas-planet.md). 2f stays *close, not a pass*.

**A fault, found and mended.** The push of the gas was added to the speed as if there were no hole. Near the hole the same push changes the speed less. With it the gas had lost 1.1% of its angular momentum after 9 periods; now 0.03%. Two new tests hold this. **It does not explain the ring:** 100,000 pieces after 8 periods now have 27% eaten (paper: 26%), but only 21% of the rest between the two radii, and half of it beyond 83 GM/c². The tests of `tests/known.rs` (2a to 2d) pass with the mend; points 1a to 1c, 2e and 3 were not measured again, and the film is from before it.

**Ruled out.** The rule for what is eaten, the exponent and the time counted are the paper's. Steps a third as long hardly change it. Before anything is eaten the energy stays to all digits shown. Later the sum of energies falls (by 28% at 8 periods), and this goes with the heat of the gas that is eaten, about a third of it wherever the edge is put. Our reading, not proven: gas that is swallowed also takes along the work of its pressure, which the sum does not count.

**What does change it.** The paper lets the friction between pieces fade where there is no shock; ours is always on. With 50,000 pieces the middle of our ring went from 101 to 78 GM/c² when it was ten times weaker everywhere, and from 101 to 83 with twice as many pieces. So part of the width is our own friction and few pieces. How much would be left with a friction that fades and 500,000 pieces was not tried. The bound itself was also strict: it came from a sentence in the paper, and its figures 5 and 8 show much gas outside those radii too.

## Added on 29 December: measured again

`claude/gas-check`, with the mend of the push near the hole and with friction that no longer takes the hole's own tide for a shock (`Law::ease`). How and why: [gas in the game](gas-in-game.md#what-came-out-of-the-checks-without-the-game).

| Point | Held? | 100,000 pieces |
|---|---|---|
| 1a | yes | 2,460 times as much heat after the crossing as before it. Before `Law::ease` 24 times: nearly all the early heat was false friction close to the hole |
| 1b | yes; with 300,000 a miss by a hair | most between 35 and 40, with 300,000 at 35 itself (35.7 to 59.5 asked). Nearer than 25: 17%, no longer a third |
| 1c | yes | by t = 2,700 Newton's pull makes 0.2% of the heat, without a push none is made |
| 2e | yes | peak +7 to +13%, −13 to +1%, by the width of the bins |
| 2f | three of four with 300,000 | 28% eaten, 94% of the rest bound, the ring as with 500,000 before. With 100,000 the eaten share is 32.6% (32 asked) |
| 3 | yes | median 8.0 ms, 95 of 100 under 14.0, 99 under 15.1; first crossing after 98 s |

The film is from before both mends.

## What is real, what is not

**Real:** each piece pushes on about 58 neighbours and is heated by shocks only; the star holds itself together until it is torn; the hole's pull gives the exact orbits of a hole that does not turn. Light is bent and shifted for such a hole, but its delay is left out. The stars are the real sky.

**Shortened:** the star, a white dwarf of 0.6 Suns at a hole of 10,000, comes on a tight oval (9.5 to 90 GM/c²). A real one would come from far away on nearly a parabola, and its gas would take far longer to come back. This choice makes the crossing happen within two minutes. After 7 of the star's own times its own weight is left out; a control that kept it made 8% less heat by t = 3,000. (*Too early: without it the stream spread into a flat band. Since 30 December the weight counts until the first gas is back, see [the stream](star-stream.md).*)

**Made up:** the gas is shown 30,000 times cooler than it is (it would shine in X-rays) and with less contrast. The pale blue of cold gas only shows where it is. No heat is lost as light. Nothing burns, though a real dwarf squeezed like this might. The Milky Way is painted.

## How

Smoothed particles after [Price 2010](https://arxiv.org/abs/1012.1885) and [the paper on Phantom](https://arxiv.org/abs/1702.03930), written new in Rust; no code of others was used. Everything runs on the card: pieces sorted along a Hilbert curve, a tree over bunches of 64, and for each piece its own step, up to 4,096 times shorter than the longest. The lesson worth keeping: **on this card a kernel with 30 KB of shared memory for each group ran ten times slower than one with 3 KB**, because fewer groups fit at once.

## Next, if Zach wants it

1. Into the game: the kernels need only a wgpu device, so they can stand beside the hole's own. The picture is a second way to draw a star; the hole's disc and accurate look would have to be joined with it. A piece of work of its own, not a switch.
2. Friction that fades away from shocks (Morris and Monaghan's switch, as in the paper), then 2f again with 500,000 pieces, before anyone calls the late cloud more than "looks right".
3. Let the gas cool by its light. Then a thin ring should form, as in Bonnerot's run RI5e.8.

**Look again** if a player may throw the star on any path: near misses and head-on falls are not tested.

Run it: `cargo run --release -p cosmos-gas`. Tests: `cargo test --release -p cosmos-gas` (they need a card). Films and numbers: `--example film`, `--example measure`.
