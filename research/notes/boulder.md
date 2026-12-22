# A boulder thrown into the ring patch: what happens, and how short must the steps be?

22 December 2026 · Claude · base 10bbe4f, engine unchanged · exploratory (Tier 2)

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
