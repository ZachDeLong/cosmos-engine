# Steps about the moon: a better solver, several moons, and a trial on the GPU

22 December 2026 · Claude · engine at 1d535f0 · exploratory (Tier 2) · a trial, off by default

> **Later the same day.** Zach approved it, and it became the method for moved moons ([ADR-046](../../decisions/ADR-046.json)), to be confirmed by [EXP-055](../../docs/validation/near-moon-protocol.md). Two mistakes in what is described here were found and mended while it was built in. *Mergers:* a tracer on its way round a moon that merged in that step was set down where the moon had been at its start, and at the wrong speed. That was the unexplained loss of a few in 10,000: "merging" and "thrown" now lose 0 of 40,000. *Parts of a step:* whether a step was taken in four parts was decided once per call and not per step, so a seek, which asks for many steps at once, could have differed from the run. The option `COSMOS_NEAR_MOON` is gone; numbers and commands below are those of commit `4119b8d`.

**Question.** [The heavy moon note](heavy-moon.md) found that the engine throws out tracers near a moon that really stay, and that following an exact orbit about the moon during a close step cures it. Its f32 solver still failed now and then, only one moon was tried, and nothing ran on a GPU. Can all three be settled?

**Words.** *Lost*, *scattered far*, *density*, the setups and the reference are those of the heavy moon note.

## Expected (written before any number was computed)

**The solver** (`about_moon`, f32 on the CPU). The old one measured time from the tracer's place, where large numbers cancel in a deep fast pass. The new one measures it from the closest point.

| | Pass level |
|---|---|
| S1 | No failure in 10 million random passes: masses 10⁻⁷ to 3×10⁻⁴, distances 10⁻⁴ to 5 Hill radii, all speeds a tracer can have |
| S2 | Lost, all in f32, within 0.05 points of the same method with its part about the moon in f64, in every setup and mass after 20 and 100 periods |
| S3 | Throws at 10⁻⁵ after 1,800 periods: lost under 0.1% (the old solver: 4.2%) |
| S4 | Throws and drops at 10⁻⁶: never more lost than today's engine |
| S5 | Every level of the heavy moon note, also for the steepest orbit at 3×10⁻⁴ after 100 periods, with two or four parts |

**Several moons.** A tracer near one moon follows an orbit about that one; the planet and the other moons are the kick. Moons merge when their discs touch, so no tracer should be within one Hill radius of two at once.

| | Pass level |
|---|---|
| M1 | The reference: halving its steps changes each share by under 0.2 points |
| M2 | Lost, and lost plus scattered far, each within 1 point of the reference, and no density bin with 1,000 tracers over 10% off, after 20 and 100 periods, in every system below |

Systems: two and four moons apart, eight light ones, two sharing an orbit, two that pass just outside touching, one thrown past two others, and two heavy ones (10⁻⁴).

**On the GPU.** A kernel in its own file, for one or several moons, chosen by an environment variable.

| | Pass level |
|---|---|
| G1 | With the option off, every existing test passes and nothing else changes |
| G2 | With it on and no tracer near a moon, the same bits as the shipped kernel |
| G3 | Against the CPU's f32 on the same 40,000 tracers: lost and scattered far within 0.3 points, marks differ for under 1% |

I expect 1.2 to 1.7 times today's step in long batches at 50 million, and under 1.15 times for one step with drawing, where moving data is the limit. There is no pass level for time: Zach decides.

## Found

**All three are settled, and the kernel works.** The solver no longer fails, the step works with several moons, and on the card it does what the CPU does. It stays off by default. [The page for Zach](../../docs/NEAR-MOON.md) has the picture.

**The solver.**

| | Result | |
|---|---|---|
| S1 | No failure in 10 million passes. 2.3 Newton steps on average, 4 at most. Error typically twice what rounding its input does | **Pass** |
| S2 | Lost differs from f64 by at most 0.04 points in 55 of 56 cases, and by 0.08 in the steepest at 3×10⁻⁴ after 100 periods, where chance gives ±0.06 | **Missed once**, by chance |
| S3 | 0.013% lost (2 of 15,000) | **Pass** |
| S4 | None of 120,000 lost after 100 periods. Today: 0.08 to 0.18%. After 1,800: none of 15,000, today 3.3% | **Pass** |
| S5 | Every level in all 56 cases (4 orbits, 7 masses, 20 and 100 periods). The steepest orbit at 3×10⁻⁴ after 100 periods: 0.66% lost, really 0.17% (200,000 tracers). Today: 27% | **Pass** |

- **Measured from the closest point,** two numbers of the same sign add up where large ones used to cancel. That is the whole cure.
- **One part is enough,** not two, for all but the heaviest moons that come close to the planet. Those get four.
- **The engine's own solver about the planet gave up too,** on long orbits that dive close to it. The new solver takes those over, and follows tracers that are unbound for a moment. This was 0.1 of the 0.8 points left in the steepest case, and half a point on the card.

**Several moons.** After 20 and 100 periods, 40,000 tracers. Today / fix / reference at 100:

| System | Lost, % | Scattered far, % | Worst density bin, today / fix |
|---|---:|---:|---:|
| Two apart | 2.1 / 0 / 0 | 4.9 / 0.1 / 0.1 | −26% / −5% |
| Four apart | 5.0 / 0 / 0.003 | 14 / 3.6 / 3.5 | −27% / 7% |
| Eight light | 0.5 / 0 / 0 | 1.6 / 0.02 / 0.02 | −10% / 3% |
| Two sharing an orbit | 1.4 / 0 / 0 | 3.3 / 0 / 0 | −38% / 5% |
| Two passing just clear of touching | 1.7 / 0 / 0 | 3.8 / 0.05 / 0.06 | −20% / 5% |
| Two heavy, 10⁻⁴ | 15 / 0 / 0.01 | 25 / 22 / 22 | −39% / 6% |
| One crossing the other's orbit | 2.2 / 0.003 / 0 | 5.3 / 5.0 / 4.9 | −18% / −5% |
| Two that merge (step 31) | 1.9 / 0.05 / 0 | 3.9 / 0.03 / 0.01 | −46% / −5% |
| Three, one hits another (step 46) | 3.1 / 0.04 / 0 | 9.7 / 7.3 / 7.6 | −10% / 6% |

**M2 passes** in all of them, and M1 but for one share: scattered far with two heavy moons moves by 0.3 points after 100 periods, about what chance gives. Discs that touch at 0.022 or more keep two moons more than two Hill radii apart, so a tracer is never close to both. Mergers still lose a few in 10,000. I have not looked into why.

**On the card** (RTX 5060 Ti).

| | Result | |
|---|---|---|
| G1 | With the option off, 309 tests of the core, reference, GPU and viewer crates pass. Not run: `patch`, `lab`, `wh_x`, `encounter_sync`, `feasibility` and `reencode`, whose code I did not touch | **Pass** |
| G2 | One and two moons, 50,003 tracers, plain and compact: every bit the same through 800 steps | **Pass** |
| G3 | 200,000 tracers, six systems, 20 and 100 periods: lost within 0.02 points, scattered far within 0.17, marks differ for at most 0.25% | **Pass** |

My first G3 run used the 40,000 I had planned. It missed twice, by 0.30 and 0.41 points in scattered far, which is chance with so few: with 200,000 both are gone. But those showed the card losing half a point more than the CPU in the steepest case. That was real, and is why the new solver now helps out about the planet too.

**Time**, median milliseconds of whole calls at 1080p, today / trial:

| Tracers | Moon | 1 step + draw | 12 steps + draw | 64 steps |
|---:|---|---:|---:|---:|
| 1M | 10⁻⁵, parked | 0.44 / 0.45 | 0.62 / 0.74 | 1.8 / 2.2 |
| 1M | 3×10⁻⁴, parked | 0.48 / 0.48 | 0.70 / 0.92 | 2.0 / 3.0 |
| 50M | 10⁻⁵, parked | 8.5 / 7.8 | 17.3 / 23.4 | 83 / 106 |
| 50M | 10⁻⁵, thrown | 8.3 / 8.2 | 17.3 / 23.4 | 83 / 107 |
| 50M | 3×10⁻⁴, parked | 9.9 / 9.1 | 18.7 / 31.6 | 92 / 148 |
| 50M | 3×10⁻⁴, thrown | 9.7 / 9.3 | 18.7 / 29.1 | 85 / 134 |

That is what I expected: up to 1.6 times in long batches, nothing for one step. One step is free, because moving data is the limit, and the trial moves no more. In long batches the test for nearness costs about a quarter of a step, and the orbits about the moon the rest. My first version cost up to 2.8 times: it took four parts for every heavy moon and tested with a division.

## What it does not show

- **Long runs with a heavier thrown moon.** A throw at 10⁻⁴ loses 1.5% in 1,800 periods, really 0.1%. Today it is 63%.
- **Patterns around the ring.** Only the shares and the density from the inside out are checked.
- **Saved runs.** With the trial on, the viewer refuses to save a run with a moved moon. Its other tests pass that way too, going back in time among them: 68 of 70, and the two that fail are the ones that save.
- **The viewer on screen** with the trial, other cards, and masses that mergers can reach (over 3×10⁻⁴).
- **The tint** of thrown moons at 10⁻⁶ and below marks too many tracers, today as well: up to 5% at 10⁻⁶ and 12% at 10⁻⁷, after 100 periods. The straight line between two steps is too rough there.

**Reproduce.** `cargo run --release -p cosmos-reference --example near_moon -- target/near single-100-0,engine,ref-12 four,passing` (its header lists systems and methods), then `python research/notes/near-moon.py target/near ref-12 engine,single-100-0 four,passing`. `cargo test --release -p cosmos-reference near:: -- --include-ignored`. On the card: `cargo test --release -p cosmos-gpu --test near -- --include-ignored --nocapture`, `cargo run --release -p cosmos-gpu --example near_cost -- time 1000000,50000000 8` and `-- pictures DIR`, then `python research/notes/near-moon-picture.py DIR docs/media/near-moon.png`.
