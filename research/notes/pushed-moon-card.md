# A pushed moon: is the card right where one ring disagrees?

23 December 2026 · Claude · exploratory · follows [pushed-moon.md](pushed-moon.md)

*Written and committed before the twenty new rings below were looked at.*

**Question.** `near_the_moons_it_agrees_with_the_cpu_on_200000` compares the card with the same method on the processor, also with one of the heaviest moons through the ring and one pushed out to 1.1 to 2.04. For ring 503 after 100 periods, 50.86% of the particles are on far orbits on the card and 50.32% on the processor. The test allows 0.3 points. Every other case passes. Is that a fault of the card or chance?

**What is known.**

- *No lean.* Over rings 503 to 512 the card less the processor is +0.05 ± 0.08 points on far orbits and −0.007 ± 0.013 lost.
- *Too much scatter.* These ten differ by 0.255 (one standard deviation). About 41% of the particles end otherwise on the two, so chance gives 0.143.
- *The moons' paths are the same.* The test compares them bit for bit before it compares particles, and that passed.
- *The processor against itself*, the same rings, starts changed in the last digits: 0.155 ± 0.024 in f64 (ten rings, three runs each) and 0.186 ± 0.025 in f32 (seven rings, five runs each). Chance is 0.134 and 0.143. So particles do count as independent, and 0.255 is not the yardstick.
- *In ring 503 the processor's own run is the odd one:* 50.32%, and 50.49, 50.65, 50.74 and 50.62% with changed starts.

**Rule for the twenty new rings, 513 to 532.** Card less processor, far orbits, 200,000 particles each, chance 0.143:

1. It is a **fault** if the mean is more than 0.10 from zero (three standard errors), or if they scatter by more than 0.217 (chance alone goes above that once in a thousand).
2. Otherwise ring 503 was chance.

**The test, if it was chance.** The limit stays at 0.3 points, and ring 503 stays in. One ring is too few for it: with a scatter of 0.14 to 0.19 it fails by chance for one new ring in 9 to 28. For this one pair of moons the test takes the mean of rings 503 to 507, for which 0.3 is 3.6 to 4.7 standard errors. I had seen those five when I chose this; their mean is +0.11.

---

*Added after looking.*

**Answer: chance.** The twenty new rings give −0.07 ± 0.04 points on far orbits, and they scatter by 0.189. Lost: 0.000 ± 0.009. Both are inside the rule. All thirty rings, 6 million particles, give −0.03 ± 0.04.

- *The scatter is still a little above chance* (0.143): once in 40 by chance alone. The processor against itself does the same in f32: 0.175 ± 0.022 after eight rings. I did not look for the reason. It is not the card's.
- *The moons' paths cannot differ:* the card is given the rows that the processor works out for both.
- *The mean of rings 503 to 507* is +0.10, not +0.11 as written above.

**What it does not show.** One pair of moons, 100 periods, one card and driver.

**Reproduce.** `cargo test --release -p cosmos-gpu --test near -- --include-ignored --nocapture` prints every ring of the test. The thirty rings and the processor against itself came from scratch programs that repeat that test's loop with other rings, and with starts times 1 + 1.2×10⁻⁷ k in f32 and 1 + 10⁻¹⁴ k in f64.
