# How far out does the giant's disc hold together?

24 December 2026 · Claude · Tier 2, exploratory, no accuracy claim · for [the black hole's page](../../docs/BLACK-HOLE.md)

**Question.** The accurate look could open on the giant that is hardly fed: 40 billion Suns, 1% of the Eddington light, no spin. Its disc looks best when it goes on far beyond the usual 23.5 GM/c². Does such a disc reach 200, or does its own weight tear it up before?

**Answer.** Nobody can say exactly. By the usual theory it ends **somewhere between 30 and 200 GM/c²**, and 200 only in the most favourable case. We draw it to **90**.

**How.** A thin disc is unstable where Toomre's Q = c Ω / (π G Σ) is below 1. I solved the steady disc of [Goodman 2003](https://arxiv.org/abs/astro-ph/0201001) (his equations 1, 2, 4 and 5) with gas and radiation pressure together: [the script](disc-edge-check.py). What decides is the viscosity, which is not known: how strong it is (alpha) and whether it goes with all of the pressure or with that of the gas alone.

| Q = 1 at, GM/c² | alpha 0.01 | 0.1 | 0.3 |
|---|---:|---:|---:|
| Viscosity goes with all of the pressure | 89 | 154 | 201 |
| With the pressure of the gas alone | 30 | 65 | 95 |
| The game's quasar, all of the pressure | 482 | 925 | 1,311 |
| The same, gas alone | 262 | 606 | 931 |

- **A second estimate is harsher.** [King 2016](https://arxiv.org/abs/1511.08502), equation 4, gives 21 for the giant and calls some 50 billion Suns the most with which a hole can have a bright disc at all. He leaves out the pressure of radiation, as he says himself, and in my solutions it is 88 to 99% of all at the edge. So I trust the table more, but it is no proof.
- **Check of the script.** For 100 million Suns at full light and alpha 0.3 Goodman prints 4,200 where radiation is all the pressure; with the gas counted in I get 6,126. King's equation 4 gives 7,952 and 4,019 for 100 million Suns at 1% and 10%, mine with the gas alone deciding the viscosity 6,387 and 3,465. So the script is right to about half as much again, no better.
- **The quasar's** 200 to 2,000 on the page stand.

**What we may say.** The disc's heat and colour at each distance are worked out. *That it ends at 90 is chosen, and it may well end sooner.* Not: "a real one reaches this far".

**What this leaves out.** Opacity other than that of free electrons. The middle of the disc is hot enough for them at each edge in the table (over 14,000 K), its surface is not (2,600 K at 90). Light from the middle that warms the outer disc. Magnetic pressure, which would hold it together farther out. Relativity in the disc's own equations. Nobody who knows the field has read this.
