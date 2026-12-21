# Throwing the moon, and keeping scattered tracers

Design · 21 December 2026 · Claude · **Proposed, not built.** Tier 1 work with one Tier 2 note (ADR-036). It needs a new decision record, ADR-038, replacing the removal rule in [ADR-037](../decisions/ADR-037.json).

**Goal.** Flick the moon and watch it stir up the ring. Save it and replay it exactly.

**No accuracy claim.** The solver is unchanged, and close passes are still not solved.

## Change 1: mark close tracers instead of removing them

This applies to dragging too. Removal deletes tracers that would really stay in the ring: 87% of them for a circular drag and 98% for a throw ([note](../research/notes/moon-throw.md)).

| | Density error in the worst radial bin |
|---|---:|
| Removing close tracers (today) | 59–87% |
| Keeping them (proposed) | 2–10.5% |

After the first move, a tracer that passes within 3 Hill radii of the moon stays in the ring and is **tinted** for the rest of the run. Tracers whose orbit fails or escapes disappear and are counted as **lost**.

**What it still gets wrong.** Individual tinted paths are not reliable. Scattering is about a third too weak. With a heavy moon (10⁻⁴ and up) the number leaving the ring is off by about 3 percentage points. Keeping missed at least one of my pass levels in four of six setups. I still recommend it, because removal was at least seven times worse in all six.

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

## Not in this version

Backward or tilted throws, throwing the moon out of the system, several moons, and tracers hitting the moon.

**Revisit** if people read the tinted paths as predictions, or once an encounter solver passes.
