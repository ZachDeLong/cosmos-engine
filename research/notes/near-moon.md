# Steps about the moon: a better solver, several moons, and a trial on the GPU

22 December 2026 · Claude · engine at 1d535f0 · exploratory (Tier 2) · a trial, off by default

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
