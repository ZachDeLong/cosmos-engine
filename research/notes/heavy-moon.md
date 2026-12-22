# A heavy moon in the ring: does the shipped method throw out too much?

22 December 2026 · Claude · engine at e3ec72f (unchanged) · exploratory (Tier 2), CPU only · expectations committed first (0c602b1), results added the same day

**Question.** The asteroid belt study (branch `claude/asteroid-belt-56b016`) found that 16 steps per inner orbit throws out far too many asteroids near Jupiter, because a step close to it gives one huge kick. The ring uses the same method. Does a player's moon do the same, and from what mass?

**Earlier work.** [The throw note](moon-throw.md) compared the method with RK4 at 64 fixed substeps. That reference may have the same fault: its steps do not shrink near the moon.

## Expected (written before any number was computed)

**Setups.** Tracers on circular orbits from 0.55 to 0.85, the moon there from the start. Masses 10⁻⁷ (the viewer's lowest), 10⁻⁶, 10⁻⁵, 3×10⁻⁵, 10⁻⁴ and 3×10⁻⁴ (its highest).

| Name | Moon's orbit size, eccentricity |
|---|---|
| Home | 1.0, 0 |
| Parked | 0.7, 0 |
| Throw | 0.7, 0.2 |
| Steep drop, let go at 1.0 with the hardest backward flick | 0.769, 0.3 (0.54 to 1.0) |
| Steepest allowed | 0.643, 0.3 (0.45 to 0.84) |

Five seeds (301 to 305) of 8,000 tracers each, read after 20 and 100 periods of the starting moon. A few longer runs.

**Reference.** A new integrator, extrapolated and in f64, whose steps shrink with the distance to the moon. It counts only if halving its steps changes each share below by under 0.2 percentage points. A subset is repeated with the project's own adaptive integrator.

**Measures.** *Lost*: in the engine, a failed or unbound orbit; in the reference, unbound and away from the moon. *Scattered far*: orbit size outside 0.5 to 0.9, not lost. *Density*: the worst 0.02-wide radial bin from 0.5 to 0.9 with at least 1,000 tracers.

**It matters** where one of these fails, the first two being the throw note's levels: a density bin over 10% off, lost plus scattered far over 1 percentage point off, or lost alone over 1 point off.

| | Prediction |
|---|---|
| H1 | Parked moon: really almost nothing is lost in 20 periods, under 0.1% at every mass, because a tracer that starts beside a circular moon cannot gain enough speed from it. |
| H2 | The engine, parked, 20 periods: lost 0 at 10⁻⁷, under 0.1% at 10⁻⁶, 0.5% at 10⁻⁵, 4% at 10⁻⁴, 10% at 3×10⁻⁴. So it matters from about 3×10⁻⁵. |
| H3 | A throw or drop at the same mass loses less than a parked moon: passes are faster. Real losses stay under 0.5%. |
| H4 | The RK4 reference shares the fault. At 3×10⁻⁴ it loses over 5% where really under 1% goes. |
| H5 | The density profile is off by over 10% at 3×10⁻⁴, and by 5 to 10% at 10⁻⁴. |
| H6 | Most false losses are true bad kicks. Orbits that are unbound only for a moment, which the engine drops at once, are under a third. |
| H7 | 32 or 64 steps per orbit do not cure it. |
| H8 | Short steps near the moon bring lost within 0.5 points at 3×10⁻⁴ and cost under 1.5 times the work. |
| H9 | Softening the moon's pull inside about half a Hill radius costs nothing and removes most of the false losses, but makes the scattering too weak. |
| H10 | f32 changes no share by over 0.5 points. |

## Found

**Yes, from about the mass of the ring's own moon (10⁻⁵).** In reality almost no tracer is thrown out for good. The engine throws out up to 8% in 20 periods and 29% in 100. Of the tracers it counts as lost, at most 1 in 500 really would be.

![Reference, engine and fix](heavy-moon.png)

Engine / reference after 20 periods, and after 100 in brackets. Bold misses a level.

| Moon | Mass | Lost, % | Scattered far, % | Worst density bin |
|---|---:|---:|---:|---:|
| Parked | 10⁻⁶ | 0.05 / 0 (0.1 / 0) | 0.1 / 0 | −8% |
| | 10⁻⁵ | 0.4 / 0 (**1.0 / 0**) | **1.1 / 0** | **−19%** |
| | 10⁻⁴ | **3.3 / 0** (**7.8 / 0**) | **5.5 / 0.7** | **−39%** |
| | 3×10⁻⁴ | **8.0 / 0** (**19 / 0**) | **15 / 9** | **−40%** (**−70%**) |
| Throw | 10⁻⁵ | 0.4 / 0 (**1.9 / 0**) | 1.4 / 0.9 | 4% |
| | 3×10⁻⁴ | **8.2 / 0** (**29 / 0**) | 20 / 20 | **−15%** (**−46%**) |
| Steep drop | 10⁻⁵ | 0.2 / 0 (0.9 / 0) | 0.6 / 1.0 | 8% |
| | 3×10⁻⁴ | **4.5 / 0** (**21 / 0.15**) | **13 / 21** | **17%** |
| Steepest | 3×10⁻⁴ | **6.9 / 0** (**27 / 0.15**) | **17 / 22** | **−11%** (**−31%**) |

- **Where it starts.** Parked: about 3×10⁻⁶. Thrown or dropped: 3×10⁻⁵ to 10⁻⁴ over 20 periods, 10⁻⁵ over 100. A moon at home is fine at every mass.
- **Long runs.** 1,800 periods with the ring's own moon: 5.5% lost when parked and 23% when thrown, against 0. So the 12% that [the throw note](moon-throw.md) left unchecked was almost certainly false.
- **What a player sees.** A parked moon empties its gaps too well and puts a haze in the ring's empty middle. It scatters tracers about twice too strongly. A drop, or a throw at 10⁻⁵, scatters them 30 to 60% too weakly.
- **What still holds.** Tracers that stay outside 3 Hill radii: their error is at most about 3% of the moon's real effect. The false losses are all among tinted tracers.

**Why.** A tracer that starts beside a circular moon meets it slowly, and a slow pass cannot throw it out. The engine's step can land it almost on the moon, and one huge kick follows.

**The old reference had the same fault.** On the throw note's hardest setup (0.7, 0.1, 3×10⁻⁴), the share that left the ring in 20 periods is 29% in the engine, 26% with RK4 at 64 substeps, and really **13%**. RK4 throws out 12% for good, and still 10% at 256 substeps, against 0. At 0.7, 0, 10⁻⁵ the three are 1.5%, 2.0% and 0. The two methods agreed because both were wrong. MOON-THROW.md, ADR-038 and the viewer's hover text repeat the numbers that came from this (a third too weak, 3 points, 10.5%).

**Is the new reference right?** Halving its steps changes the lost share by under 0.04 points everywhere, and scattered far by under 0.1 after 20 periods. After 100 it is 0.1 with 200,000 tracers; with 40,000, chance alone gives up to 0.6. The project's adaptive integrator agrees within chance on 5,000 tracers in four setups. Halving also caught a mistake in my first version, whose steps were too long for tracers far outside the moon's orbit.

## Fixes, tried on the CPU

Heaviest moon, 20 periods: parked, throw, drop.

| Fix | Lost, % | Scattered far, % | Worst bin | GPU cost of a step (estimate) |
|---|---|---|---:|---:|
| *Reference* | *0, 0, 0* | *9, 20, 21* | | |
| Today | 8.0, 8.2, 4.5 | 15, 20, 13 | 40% | 1 |
| 64 steps per orbit, not 16 | 8.6, 8.3, 4.3 | 14, 20, 15 | 39% | 4 |
| Shorter steps near the moon | 4.5, 2.9, 1.6 | 10, 20, 19 | 15% | 7 to 14 |
| Moon as a ball of 0.6 Hill radii | 0, 0, 0 | 9, 13, 8 | 32% | about 1.01 |
| **Steps about the moon** | 0.01, 0.02, 0.05 | 9, 20, 21 | 7% | 1.2 to 1.7 |

**Steps about the moon.** When a step brings a tracer within one Hill radius, it follows an exact orbit about the moon and the planet's tide becomes the small kick. Today it is always the other way round. All in f32, this passes every level at every mass and setup, after 20 and 100 periods, except one: the steepest orbit at 3×10⁻⁴ after 100 periods, 1.8% lost against 0.15%. Splitting those steps in four instead of two brings that to 1.0%, which passes.

**Its cost** is worked out, not timed. The test for nearness is like one more moon, measured at 19 to 27% of a step. Of the steps of a group of 32 tracers, 2% (10⁻⁵) to 13% (3×10⁻⁴) need the orbit about the moon, which I take as 2 to 3 steps' work. At 50 million that adds 0.5 to 1.4 ms to a step of 2 ms. A frame with one step takes about 9.5 ms.

**A limit on the mass does not work**: it would have to sit below the ring's own moon.

**Recommendation.** Steps about the moon, in a new kernel used only once a moon is moved or added. Untouched rings and old files stay as they are. It needs a new method number in the run file, and Zach's approval. The earlier encounter solvers ([ADR-029](../../decisions/ADR-029.json), deferred) aimed at exact, reversible paths. This one only has to get the ring as a whole right, so the tint and the warning stay. The hover text is wrong today and should change whatever is decided. The ball is the fallback if the cost is too high: nearly free, and right for a softer moon, but its throws are too weak.

**Followed up** the same day: [a solver that does not fail, several moons, and a trial on the GPU](near-moon.md).

## Predictions

- **Right:** H1, H4, H6 (13% of false losses), H7, H9.
- **Partly:** H2 has the losses right, but it matters from a lower mass. H3: a throw loses as much as a parked moon, a drop less. H5: 39% at 10⁻⁴, not 5 to 10%. H10 held for 20 periods; after 100, f32 adds up to 1.2 points.
- **Wrong:** H8. Shorter steps leave a third to over half of the false losses.
- **Not planned:** the ball and steps about the moon. I added them after H8 failed.

## What it does not show

- **No GPU run.** The f32 is a CPU copy. It loses 9.4% where the card was measured at 9.7% (0.7, 0.1, 3×10⁻⁴).
- **The f32 solver for the orbit about the moon still fails sometimes**: up to 0.15% of tracers in 20 periods, and 4% in 1,800 with a throw at 10⁻⁵. In f64 that is 0.02%. For throws at 10⁻⁶ this makes it worse than today (0.3 to 0.7% lost in 100 periods, against 0.1 to 0.2%). It needs a better solver first.
- **A solid moon.** If it were as dense as the planet, 30 to 50% of the ring would hit the heaviest one within 20 periods. A flat ring exaggerates that.
- **Several moons.** They use the same step, so I expect the same fault. Nor did I run masses above 3×10⁻⁴, which mergers can reach.

**Reproduce.** `cargo run --release -p cosmos-reference --example heavy_moon -- target/heavy/v2 start,ref-25,ref-12,engine,near-5-3-12,all32-100-2,ball32-60` (about an hour on 8 threads), then `python research/notes/heavy-moon.py table target/heavy/v2 ref-12 ref-25,engine,all32-100-2`. The [program](../../crates/cosmos-reference/examples/heavy_moon.rs) lists the other methods. The throw note's setups: `ref-12,rk4-64,engine setups=0.7+0,0.8+0.3,0.7+0.1 periods=20`. The figure's picture used `n=40000 periods=20`.
