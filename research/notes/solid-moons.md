# Solid moons: does the splash do what the rule says, and what does it cost?

22 December 2026 · Claude · exploratory (Tier 2)

**Question.** Can ring particles splash off a moon in the big ring, up to 50 million of them, without changing any run that does not ask for it? The plan is in [the draft design](../../docs/COLLISIONS.md), the decision in [ADR-043](../../decisions/ADR-043.json). The limits below were set in that draft, before the code was written.

**The rule** ([splash.rs](../../crates/cosmos-reference/src/splash.rs)). A particle whose way through a step meets a moon's drawn disc leaves from that point with 20 to 60% of the speed it came with, seen from the moon. Its direction is scattered around the surface's normal by the cosine law. It is invented; nothing here says that ice behaves so.

## What I saw

| | Limit | Result | |
|---|---|---|---|
| Particles hit, 100,000 per run, one throw, 14 steps, against f64 (seeds 142, 143) | Within 1% | 988 against 987, and 1,017 against 1,018 | **Pass** |
| Momentum the hits gave the ring | Within 1% | 0.2% and 0.4% apart | **Pass** |
| Speed of what is hit, seen from the moon | No hit adds energy | Kept at most 72% by the end of the step, with the moon and planet pulling too. The rule itself gives at most 60%. | **Pass** |
| Same words on replay and after seeking back, each seek method | The same | The same at 30,000 particles, 1M and 50M, and in a new process | **Pass** |
| Runs without solid moons, and older files | The same bits | 12 of 12 one-moon cases as on `main` at ced1a1d; two format 4 files with mergers end in the digests they had before | **Pass** |
| p95 frame time at 1M | Under 16.7 ms | 3.2 ms with one thrown moon or eight, at 20 periods/s | **Pass** |

**Between steps.** At 17 moments within each of four steps, no particle is ever inside the moon. When the step ends, those that were just hit jump by less than 10⁻⁵, and the rest by at most 5×10⁻⁴ of the starting moon's orbit radius, less than a pixel in the starting view.

**Without a hit** the new kernel puts every particle within 4×10⁻⁷ of where the old one does after 200 steps. The bits differ, because the driver rounds in another order.

**Frame times** in ms at 1920×1080, median / p95, with the same moons not solid and solid:

| Particles | Moons | Periods/s | Not solid | Solid |
|---|---|---:|---:|---:|
| 1M | one thrown | 0.1 | 2.8 / 3.8 | 2.8 / 3.2 |
| 1M | one thrown | 20 | 2.8 / 3.2 | 2.8 / 3.2 |
| 1M | eight | 20 | 2.8 / 3.2 | 2.8 / 3.2 |
| 50M | one thrown | 0.1 | 8.0 / 8.8 | 8.3 / 9.2 |
| 50M | one thrown | 1 | 8.5 / 11.2 | 9.6 / 13.4 |
| 50M | one thrown | 5 | 12.0 / 12.5 | 13.1 / 14.4 |
| 50M | eight | 0.1 | 8.2 / 9.1 | 9.1 / 11.0 |
| 50M | eight | 1 | 9.1 / 12.2 | 8.7 / 15.8 |
| 50M | eight | 5 | 31.8 / 33.9 | 43.1 / 47.3 |

In the last row simulated time falls behind: 4.0 and 3.0 of the 5 periods a second asked for.

**A side effect.** Far fewer particles are lost. A moon that is not solid is a point, and what passes very near it gets flung out or fails. With eight moons at 1M and 20 periods/s, 11,189 were lost without and 1 with solid moons.

## What the draft got right and wrong

- **One step is short enough: right.** In f64, 20,000 particles and one throw, 215 are hit with today's step and 215 with a quarter of it.
- **One word for the tilt is enough: right.** It holds where the new orbit rises through the ring's plane and how steeply, 16 bits each. A particle is placed to about 5×10⁻⁵, a quarter of a percent of the moon's disc. The word also says who has been hit.
- **Moving splashed particles outwards and up between steps: not enough by itself.** In slow motion a step lasts a quarter of a second. Particles that are about to be hit would sink into the moon and then jump. So the drawing works out the coming step with the same code and stops it on the way.
- **"This is cheap, 0.1 to 0.2 ms a step at 50M": only after some work.** The first version took 24 ms a frame with eight moons at 1 period/s, against 9. Particles sit in memory in random order, so nearly every group of 32 that the card steps together has one that needs the long way, and all wait for it. Now the lie of an orbit is worked out once per pass, and the exact path between steps is used at 50M only up to 0.3 periods/s, where a step lasts five frames or more. A solid step with eight moons still costs about a third more.
- **"The splash will be seen": wrong.** One percent of the ring, spread over that much space, was too faint to look like an explosion. Splashed particles are now drawn ten times brighter. That is a fourth invented number. Broken ice does have far more surface than the lump it came from, but the ten is chosen by eye.

## What it does not show

Anything about real impacts. Whether the splash looks right is for Zach to judge. One graphics card and driver, a desktop in use, one run per timing. The pull of a moon out of a splashed particle's plane is left out, and the test against f64, which has it, does not see the difference in 14 steps.

**Reproduce.** `cargo test -p cosmos-reference -- splash solid`, `cargo test -p cosmos-gpu --test solid -- --nocapture` (with `--ignored` for the large runs), and the viewer with `--solid`, `--script-moon 20:throw,0,0.95,0,-0.28,0` and `--frames`.
