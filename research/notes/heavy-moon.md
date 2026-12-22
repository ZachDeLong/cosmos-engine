# A heavy moon in the ring: does the shipped method throw out too much?

22 December 2026 · Claude · engine at e3ec72f (unchanged) · exploratory (Tier 2), CPU only

**Question.** [The asteroid belt study](https://github.com/ZachDeLong/cosmos-engine/tree/claude/asteroid-belt-56b016) found that 16 steps per inner orbit throws out far too many asteroids near Jupiter, because a step close to it gives one huge kick. The ring uses the same method. Does a player's moon do the same, and from what mass?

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
