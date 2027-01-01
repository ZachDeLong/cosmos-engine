# A planet too close to its star, as gas

24 December 2026 · Claude · `claude/gas-planet`, from 5c9f0f8 · exploratory (Tier 2), no accuracy claim

**Question.** Zach: "if a planet is too close to the sun, it will blow up." Can the gas of [the first trial](gas.md) show that, live and handsome: a giant planet that spirals into a star like the Sun, is torn, and throws up a splash?

## What must hold

Written and committed before the runs that are judged. Seen until then: some runs with 36,000 to 50,000 pieces of planet that were tried out to find a way (a planet that starts at 1.7 radii is torn and leaves a ring), the star alone for 40 units of time (its energy stays), and two timings. The bounds come from the papers and from what a person could see, not from those runs.

The case shown: 3 times as heavy as Jupiter, 1.05 times as wide, at a star like the Sun. Lengths in radii of the star; a unit of time is 1,593 s.

**1. It agrees with what is known.**
- a. *The star's layers at rest* for 20 units by themselves: energy steady to 1% of their heat, the radius that holds half of them to 0.5%. Their density from 0.90 to 0.95 radii within 20% of the Sun's (Model S).
- b. *The planet far enough away* (3.3 radii, twice the distance at which it should overflow), nothing slowing it: after 3 rounds its distance has changed by less than 0.5% and it has lost less than 0.1% of its gas.
- c. *Where it starts to lose gas*, when it comes in slowly: 1% is gone within 10% of the distance at which a body fills its Roche lobe (Eggleton 1983).
- d. *How it ends* follows from how dense the planet is over the star (Metzger, Giannios and Spiegel 2012): between 1 and 5 times as dense it overflows above the star's surface and is torn within a few rounds into a disc around the star. Ours is 2.3 times as dense: half of it must have left within 3 rounds of the first 1%, and at the end at least half of its gas must be outside the star. Above 5 the planet reaches the surface in one piece. A control 8 times as dense must still hold at least 90% of its gas when it touches the star.
- e. *Kept in the whole run* after nothing slows the planet any more: angular momentum to 0.1%, energy to 3% of the heat that shocks make.
- f. *With four times as many pieces* the moment at which half is gone moves by less than 5%, and the share outside the star at the end by less than 10 points.

**2. What glows does so for a reason in the simulation.** One rule for light from heat, for all gas and all times. Control: without a push between the pieces there is no heat and no splash.

**3. Live on the RTX 5060 Ti** at 2560 × 1440, at least 90,000 pieces, from the start to a ring (40 units): 95 of 100 frames under 16.7 ms. The planet begins to be torn within a minute.

**4. Handsome.** A real-looking star, a planet with an edge, no loose dots. Zach decides.

The torn star of the first trial still passes its tests.

## What came out

It works, and it is live. 36,000 pieces are the planet, 58,000 the outer layers of the star.

| Point | Held? | Ours |
|---|---|---|
| 1a. Star at rest | yes, density just | energy 0.004%, half radius 0.1%. Density −5%, +4%, and at 0.95 radii **+18 to +20%** (20 allowed) |
| 1b. Far away | yes | distance −0.2% after 3 rounds, nothing lost |
| 1c. Start of the loss | yes | 1% gone at 1.597 radii; Eggleton's formula gives 1.582 |
| 1d. How it ends | yes | half gone 0.3 rounds after the first 1%; 91% outside the star at the end, as a ring. The one 8 times as dense had lost nothing when it touched the star |
| 1e. Kept | yes | angular momentum to 0.02%, energy to 0.8% of the heat |
| 1f. Four times the pieces | yes | half gone in the same quarter of a unit (of 11.25); outside 91.5% for 90.6% |
| 2. Glow from heat | yes, for the light | colour and brightness come from the heat by one rule; without a push no heat and no splash. **How much the gas covers is not one rule:** the star's gas, unlike the planet's, is drawn thinner where it is cool or sparse |
| 3. Live at 2560 × 1440 | yes | 95 of 100 frames under 14.5 ms, 1.2% over 16.7. In the worst stretch, while it is torn, 16.4. Measured without a window, while others used the computer. Tearing begins after 10 s. The clock runs at up to 1,100 times life, and at a third of that while the planet is torn |
| 4. Handsome | Zach decides | |

**Changed after the criteria were committed.** *The energy sum in the test* first showed −36%: once the planet's own weight was switched off, it was counted as at the start instead of as at that moment. *The look:* thin spray fades out, sparse gas of the star covers less, new colours. *The clock:* 0.7 units a second instead of 1. No bound was changed.

**Added afterwards: a second planet** (P in the window), 10.5 times as heavy as Jupiter, so 8 times as dense as the star. It ploughs through the star's outer layers with a glowing wave in front, and is torn there. The frames are as quick, the clock runs at a quarter. It is less sure than the first case. **When it is torn depends on the number of pieces:** at about 26.5 units with 36,000, at 31.5 with 144,000; more might move it again. Its energy missed the 3% (3.3 to 4.7% of the heat once, early on, by the run, then at most 2.4%); its test allows 5%, set after the first run. Its star fails the density of 1a: its pieces are 3.5 times as heavy, and the gas ends at 0.943 radii. And it ends on the hard ball at 0.75 radii, which no real planet would.

## What is real, what is not

**Real:** the gas of both pushes and is heated by shocks only; the planet holds itself together; masses, sizes and times fit each other. The outer layers of the star have the Sun's entropy. The colour of all light from heat follows one rule.

**Shortened or left out:** a drag brings the planet in within hours; tides take very long. The star's gas goes down to 0.88 radii (0.75 for the heavy planet), below that is a hard ball. That does no harm at rest in the first case (1a), but nothing can sink deeper. The star's gas does not attract, and the planet's stops attracting itself after 16 units, when nothing of it holds together any more (40 for the heavy one). No light cools the gas, so the late glow is too thick and lasts too long. A real giant planet is stiffer inside than our gas (exponent 5/3) and has a core.

**Made up:** the star's face, its spots and loops are the game's painted Sun, and do not feel the blow. The planet's bands are a dye. Hot gas is shown 45 times cooler than it is, with less contrast, and lets more light through.

**Not checked:** how bright it would be, how much gas escapes for good, or the splash against another code. One such event has probably been seen, ZTF SLRN-2020 ([De et al. 2023](https://doi.org/10.1038/s41586-023-05842-x)); [Yarza et al. 2025](https://arxiv.org/abs/2507.05365) read it as a heavy planet that grazes the star, then plunges and throws out gas within hours. Ours has that order, no more.

**Sources:** [Metzger, Giannios and Spiegel 2012](https://arxiv.org/abs/1204.0796) (sections 3 to 5); [Faber, Rasio and Willems 2005](https://arxiv.org/abs/astro-ph/0407318) (Roche formulas hold to 2% for planets of gas); Model S of the Sun (Christensen-Dalsgaard et al. 1996). Of De et al. and Yarza et al. only the abstracts were read.

The trial also found a fault in the first one ([there](gas.md)).

Run it: `cargo run --release -p cosmos-gas --bin cosmos-gas-planet`. Tests: `cargo test --release -p cosmos-gas --test planet` (`-- --ignored` for the slow ones).
