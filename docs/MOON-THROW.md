# Throwing the moon, and keeping scattered tracers

Design · 21 December 2026 · Claude · **Approved by Zach and built** as Tier 1 work with one Tier 2 note (ADR-036). The decision is [ADR-038](../decisions/ADR-038.json), which replaces the removal rule in [ADR-037](../decisions/ADR-037.json).

**Since 22 December 2026** new runs with a moved moon use [steps about the moon](NEAR-MOON.md) ([ADR-046](../decisions/ADR-046.json)) and are saved as format 5. That mends the false losses described below. Files of format 2 and 3 still play back as this page says.

**Goal.** Flick the moon and watch it stir up the ring. Save it and replay it exactly.

**No accuracy claim** was made with this version. The solver was unchanged, and close passes were not solved.

## Change 1: mark close tracers instead of removing them

This applies to dragging too. Removal deletes tracers that would really stay in the ring: 87% of them for a circular drag and 98% for a throw ([note](../research/notes/moon-throw.md)).

| | Density error in the worst radial bin |
|---|---:|
| Removing close tracers (ADR-037) | 59–87% |
| Keeping them (now) | 2–10.5% |

After the first move, a tracer that passes within 3 Hill radii of the moon stays in the ring and is marked for the rest of the run. **T** tints the marked ones; the tint is off until then (Zach, 22 December 2026). Tracers whose orbit fails or escapes disappear and are counted as **lost**.

**Correction, 22 December 2026.** The reference behind the numbers in this section had the same fault as the engine. A [finer one](../research/notes/heavy-moon.md) shows that the engine throws out up to 8% of the ring in 20 periods where almost nothing is really lost, and more in longer runs, and that the density in the worst narrow band is off by up to 40% with a heavy moon parked in the ring. Keeping close tracers is still right: they really do stay.

**What it still gets wrong** (as first written). Individual tinted paths are not reliable. Scattering is about a third too weak. With a heavy moon (10⁻⁴ and up) the number leaving the ring is off by about 3 percentage points. Keeping missed at least one of my pass levels in four of six setups. I still recommend it, because removal was at least seven times worse in all six.

## Change 2: throwing

1. Drag the moon as now. The run pauses.
2. **Let go while moving to throw it.** The pointer's motion is added to the circular orbit's speed. Let go while still and the moon takes a circular orbit, as today.
3. While you drag, the orbit you would get is drawn. Esc cancels.

| Limit | Value | Why |
|---|---|---|
| Direction | Forward only | For backward orbits the error was over 30 times the moon's real effect. |
| Eccentricity | Up to 0.3 | At normal mass the error outside 3 Hill radii stayed near 4% of the real effect or less. At 0.35 it was 10%, and at 0.5 it was 19%. With a moon ten times lighter it was already 12% at 0.2, of a much smaller effect. |
| Closest point to the planet | 0.45 | The same limit as dragging. |

A harder flick is scaled back until it fits, so a throw always works.

**Hill radius.** Taken at the orbit's farthest point, capped at 1.0. For circular orbits this is the same as today. For the rest it marks slightly too many tracers rather than too few.

## Implementation

- **Record.** Moves already store a velocity. New files with a move use **format 3**, which allows these orbits and marks close tracers. Format 2 files keep the removal rule and replay as they do now. Files without a move stay format 1.
- **GPU.** `wh_polar` is untouched. The pass that removes tracers gets a second mode that marks them and hides lost ones.
- **Drawing.** The ring shader reads the mark and applies the tint. The committed SPIR-V is rebuilt.
- **Viewer.** Flick speed, the orbit preview, and one line of text: **"Exploratory: 62% of the ring has passed close to the moon. Their exact paths are not reliable."** Hover text gives the scatter error and the lost count. Resonance guides stay hidden on eccentric orbits.

## Done when

1. Runs without a move, and existing format 1 and 2 files, end in the same state as on `main`.
2. A 1M run with a drag, a throw and a mass edit replays to the same state in a fresh process and after seeking back past each one.
3. Backward, too eccentric, too close and non-finite throws are refused by the record, and leave the run unchanged.
4. On the GPU at 10,000 tracers, the marked set differs from the f64 method by under 1%, and no radial bin of the ring differs by more than 10%. Otherwise I stop and tell you.
5. p95 frame time after a throw stays under 16.7 ms at 1M tracers.

## Results, 21 December 2026 (RTX 5060 Ti)

| Check | Result |
|---|---|
| 1. Old runs unchanged | Pass. A format 1 run (100k), the archived 1M EXP-045 run and a 1M format 2 run with two moves and a mass edit end in the same state as on `main`. |
| 2. Exact replay | Pass. A 1M run with a drag, a mass edit and a throw gives the same state in a fresh process, and after seeking back past each one. A small run checks every buffer, for both rules, on both seek paths. |
| 3. Refused throws | Pass. The record refuses all four kinds, and the ring and the record do not change. |
| 4. GPU against f64 | Pass. In ten setups at most 1 of 10,000 marks differed. The worst radial bin was off by 8.5%, at mass 3×10⁻⁴ ([note](../research/notes/moon-throw.md)). |
| 5. Frame time at 1M | Pass. p95 was 4.7–5.1 ms up to 20 periods/s and 14.1 ms at 300. Another session was using the machine; without a move the 300-period run gave 10.3 ms. |

**As built.** The flick is the pointer's mean speed over its last 80 ms. Two length units per second adds 30% of the circular speed, and under 0.2 counts as holding still. The record stores the resulting velocity, so this can be retuned without breaking run files. The tint shows in the Density colours, not in the Radial velocity ones. A tracer that fails without ever passing close is still reported as a numerical failure, not as lost.

## Not in this version

Backward or tilted throws, throwing the moon out of the system, several moons, and tracers hitting the moon.

**Revisit** if people read the tinted paths as predictions, or once an encounter solver passes. (Steps about the moon do so for the ring as a whole, not for single paths. The tint stays.)
