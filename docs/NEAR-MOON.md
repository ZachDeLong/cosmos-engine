# Steps about the moon

22 December 2026 · Claude · **Approved by Zach on 22 December 2026 and built in.** The decision is [ADR-046](../decisions/ADR-046.json). [EXP-055](validation/near-moon-results.md) then tested it on other rings and moons, with pass marks fixed beforehand, and it passed on both graphics cards. Numbers here are from [the trial](../research/notes/near-moon.md) unless they say EXP-055.

![The same ring before and after](media/near-moon.png)

**The fault.** With a moon in the ring, the engine threw out particles that should stay. In the picture it lost 1.6 million of 20 million. Really almost none would go. The v0.2.0 download still does this.

**The cure.** The engine moves each particle along an exact path around the planet and then gives it a push from the moon. Close to the moon that push is far too big. Now, for the moments a particle is that close, it follows an exact path around the *moon*, and the planet gives the small push. With that, 67 of the 20 million were lost.

## When it is used

- **From the first time a moon is moved, thrown or added.** A run that starts with several moons uses it from the start.
- **Not in an untouched ring,** and not if only the moon's mass changes. Those stay as they were, to the last bit.
- **Old run files play back as they were made,** fault included. The file says which way it is. New ones are format 5, which versions up to 0.2.0 refuse.

It works with up to eight moons, also when they pass close to each other or merge, and with saving, going back, clips and any number of particles.

## How right it is

EXP-055 compared 38 cases with a much finer method, 20 and 100 moon periods after the last change, on an RTX 5060 Ti and on built-in AMD graphics:

| Largest miss in any case | Allowed | Now | Before |
|---|---:|---:|---:|
| Particles lost | 1 point | 0.12 | 26 |
| Lost or scattered far | 1 point | 0.49 | 25 |
| Worst narrow band of the ring | 10% | 7.5% | 53% |

That holds for one to seven moons of up to 3×10⁻⁴ of the planet's mass. For up to 1,000 periods it holds only for the usual moon, and only for what is lost.

## What changes on screen

- **Fewer particles vanish.** The "lost" count stays near zero.
- **The lanes beside the moon are not swept as empty.** They fill with a thin blue haze of particles that met the moon and stayed.
- **The hole in the middle of the ring stays dark.** Before, stray particles flew through it.
- **Throws and drops at the usual mass stir the ring half as much again**, because close passes now count in full. A parked moon stirs it half as much as before.
- The big shapes look the same to me: gaps, bands and wakes.

## What it costs

Only once a moon has been moved or added. Median milliseconds at 1080p on an RTX 5060 Ti:

| 50 million particles | Before | Now |
|---|---:|---:|
| One step and drawing, usual mass | 8.5 | 7.8 |
| One step and drawing, heaviest moon | 9.9 | 9.1 |
| Twelve steps and drawing, usual mass | 17.3 | 23.4 |
| Twelve steps and drawing, heaviest moon | 18.7 | 31.6 |

At normal speed it costs nothing you could notice: moving data is what takes the time there. (The small gains in the table are not a promise.) When time runs fast, frames take a third longer with the usual moon and up to two thirds longer with the heaviest. In the viewer (EXP-055) nothing was slower to speak of at 1 and 5 moon periods a second with 50 million. The top speed there fell from 15.9 to 12.3 periods a second with the usual moon, and from 15.4 to 11.0 with the heaviest. At 1 million the fastest speed on offer, 300 periods a second, stays within reach.

A slower card takes fewer of these steps in a frame, so that no frame needs much over a tenth of a second. The run then goes slower and stays the same run.

## What is still wrong

- **Paths of single particles** near a moon are still not predictions. The warning stays, and **T** tints the particles that passed close.
- **Long runs with a heavy thrown moon lose too many:** 0.3% in 1,000 periods with a moon of 2×10⁻⁴, where 0.03% would really go (EXP-055), and 1.5% in 1,800 periods with one of 10⁻⁴, where it would be 0.1%. Before, it was over 60%.
- **The hardest case is not perfect.** The heaviest moon on the steepest orbit lost 0.7% in 100 periods in the trial, where 0.2% would really go. Before, it lost 27%. The steepest in EXP-055 lost 0.13%, where 0.01% would go.
- **Giants.** When several of the heaviest moons merge, the result is heavier than anything the levels were set for. EXP-055 tried one of 6×10⁻⁴ without judging it: what is lost was right, and the worst band was off by 7%.
- **Throws of light moons** are not better than before in every band: in 4 of 72 comparisons the worst band is a little further off, at most 7.1% instead of 4.3%.
- **The moon is a point.** Particles never land on it. In a flat ring like this one, a third to half of them would hit the heaviest moon within 20 periods.
- **Light thrown moons are tinted a little too widely**, as before: up to 5% too many particles at a tenth of the usual mass, and 12% at a hundredth.
- **Patterns around the ring** have not been checked, only how many particles are lost, scattered, and in each band.

## Where it is

[The method on the CPU](../crates/cosmos-reference/src/near.rs), which says how the orbit about the moon is solved, [the kernel](../crates/cosmos-gpu/src/near.rs), [the file format](../crates/cosmos-core/src/run4.rs), and [the reference it is measured against](../crates/cosmos-reference/src/fine.rs).
