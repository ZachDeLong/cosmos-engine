# Solid moons next to steps about the moon

22 December 2026 · Claude · exploration · code: [`solid.rs`](../../crates/cosmos-gpu/src/solid.rs), tests: [`tests/solid.rs`](../../crates/cosmos-gpu/tests/solid.rs) · **provisional**: it stands on [ADR-046](../../decisions/ADR-046.json), whose study EXP-055 was still running

**Answer.** Nobody has to choose between the two. With the Solid moons box off, a particle that comes close to a moon follows an orbit about it for that step. With the box on, it splashes, and those that only pass by end up as they would with the box off. A solid moon loses no particles any more. It costs no time that I could measure.

**Question.** Near a moon the old step throws out particles that should stay. [ADR-046](../../decisions/ADR-046.json) cures that with steps about the moon. Do solid moons need the same?

## Two parts

1. **Outside the disc nothing is needed.** Steps about a moon are for particles within one Hill radius of it. Across the ring the disc is wider than that for every moon a player can set, so such a particle has hit the disc first. A test fails if a disc ever gets smaller. [Farther out and for very heavy moons](solid-moons-far.md) it does not hold; that note has the numbers.
2. **Inside the disc a moon pulls like a ball.** Only particles that a moon is set down on are there. They used to feel the pull of a point, which threw some of them out in the first step. A ball of even density pulls less and less towards its middle, and on its surface just as much.

## Lost particles

On the graphics card, after 100 periods:

| Particles | Moons | As a point, before | Now |
|---|---|---:|---:|
| 1M | One parked, 10⁻⁵ | 3 | 0 |
| 1M | One parked, 3×10⁻⁴ | 65 | 0 |
| 1M | One thrown, 10⁻⁵ or 3×10⁻⁴ | 0 | 0 |
| 50M | One thrown, 10⁻⁵ | 0 | 0 |
| 50M | Eight | 64 | 0 |

"Before" is from [the fault note](solid-moons-fault.md). How far they spray agrees with the f64 version within 0.3 points of the ring in every case that both ran.

## Those that only pass by

200,000 particles, 20 periods. Of the particles that never touched the solid moon, share of the ring on far orbits (size outside 0.5 to 0.9), in %:

| Moon | Solid | The same particles with steps about the moon |
|---|---:|---:|
| Thrown, 10⁻⁵ | 0 | 0 |
| Thrown, 3×10⁻⁴ | 0.275 | 0.276 |
| Parked, 10⁻⁵ | 0 | 0 |
| Parked, 3×10⁻⁴ | 0.696 | 0.709 |

## Time

50 million particles, one solid moon thrown, viewer at 1080p, median frame in ms, three trials each in turn, on a busy computer:

| Periods a second | Before | Now |
|---:|---|---|
| 1 | 7.1, 6.7, 6.8 | 6.7, 6.7, 6.8 |
| 5 | 9.3, 9.2, 9.3 | 9.2, 9.2, 9.6 |

## Run files

Solid moons are method 4 of format 5. The method can be chosen until a moon is first moved or added, because until then all of them step the ring in the same way. Files from previews (method 2 of format 4) are refused by name.

27 runs were recorded by one build and replayed by another, at 10,000, 1 million and 2.5 million particles: v0.2.0, steps about the moon alone (claude/near-moon), and this one, in both directions where the format allows it. Every digest was the same.

## What it does not show

Whether the splash rule is right: it is invented. One graphics card.

**Reproduce.** `cargo test --release -p cosmos-gpu --test solid -- --nocapture`, `cargo run --release -p cosmos-gpu --example solid_fault -- gpu 1000000` and `-- gpu 50000000 2`.
