# Moon dragging, exploratory mode

Design · 21 December 2026 · Claude · **Approved by Zach and built** as Tier 1 work with one Tier 2 note (ADR-036). The decision is [ADR-037](../decisions/ADR-037.json).

**Superseded in part.** Since [ADR-038](../decisions/ADR-038.json) close tracers are kept and tinted instead of removed, and the moon can be thrown ([design](MOON-THROW.md)). The removal described here applies only when an older format 2 run file is replayed.

**Goal.** Pick up the moon, drop it anywhere near the ring, and watch the ring respond. Save it, replay it, and compare it with the run where the moon never moved.

**No accuracy claim.** The integrator is unchanged and close passes are not solved. A tracer that comes too close is removed, and the screen says so.

## What the user does

1. Press on the moon. Within 18 px of its marker the drag moves the moon, not the camera. The simulation pauses.
2. Drag. The pointer is projected onto the ring plane. A ghost moon shows the new circular orbit and a shaded band shows the removal zone. Esc cancels.
3. Release. The moon starts a circular orbit at that point, in the original direction, with its current mass. The run resumes if it was running.

The drop radius is clamped to **0.45–1.0**. The ring spans 0.55–0.85, and the original moon sits at 1.0. Dragging works in live recorded runs only. It is refused during replay, a seek, or a run with the optional kernel.

## Rules

| Topic | Rule |
|---|---|
| Physics | A drop replaces the moon's two-body orbit at a step boundary. Tracers are stored relative to the planet, so their states do not change. `wh_polar` is untouched. |
| Removal | After the first drop, a tracer whose closest approach is under **3 Hill radii** is removed for the rest of the run. This is the existing flag radius. The kernel already measures closest approach between steps. |
| Before the first drop | Nothing changes. Tracers are flagged as today, and existing runs replay as they do now. |
| Changed Hill radius | A drop or mass edit first applies the old limit, then restarts each tracer's closest approach from its present distance. Otherwise a larger mass would remove tracers for old, harmless passes. |
| Massless moon | Nothing is removed. Tracers already removed stay removed. |

**Why 3 Hill radii.** I ran the 16-step method in f64 against a finer reference, with the moon at 0.7, mass 10⁻⁵, for 20 starting-moon periods ([note](../research/notes/moon-in-ring.md)):

| Closest approach | Typical error in orbit size | Typical real change |
|---|---:|---:|
| Under 0.3 r_H | 0.23 | 0.11 |
| 1–2 r_H | 2.5×10⁻³ | 2.6×10⁻² |
| 2–3 r_H | 3.3×10⁻⁵ | 6.0×10⁻³ |
| 3–5 r_H | 3.7×10⁻⁷ | 5.5×10⁻⁴ |

Inside 1 r_H the answer is meaningless. Outside 3 r_H the typical error is under 0.1% of the real change. The two methods also agree on who crosses 3 r_H, to 0.1% of the ring.

**What it gets wrong.** Real tracers would be scattered, not deleted. The cleared lane is therefore emptier than reality, and scattered debris is missing. In that test 15% of the ring was removed. At mass 10⁻⁴ it was 35%.

## Implementation

- **Record (`cosmos-core/replay.rs`).** A new event, tag 3: tick, then the moon's position and velocity relative to the planet, stored as exact bits. Files with a drop use format 2. Files without one stay format 1, byte for byte. The size limits grow to fit the larger event.
- **Session and ring.** `move_moon` follows the path of `edit_moon_mass`: check, apply, then record. A refused drop changes nothing.
- **Removal pass (`cosmos-gpu/ring.rs`).** One small kernel after each batch. It marks the tracer in diagnostic word 7 and sets its state to NaN, so the ring and the histogram drop it. The summary counts removed tracers separately from numerical failures. Snapshots already copy both buffers.
- **Twins.** The no-moon control and the unedited twin already keep only the advances, so the comparison window works with moves too.
- **Viewer.** Pointer-to-plane projection, the ghost, and Hill units based on the current orbit. Several HUD values assume the moon is at 1.0.

## On screen

- After the first drop, a permanent line: **"Exploratory: 152,310 tracers removed near the moon (15.2%)."** Hover text gives the rule and says real tracers would scatter.
- Resonance guides follow the moon's current circular orbit after a drop, and only those that fall inside the ring (0.55 to 0.85) are drawn. With the moon inside about 0.67, none of 2:1, 3:2 and 4:3 does. They mark where a resonance is, not a predicted lane. Timestep aliases stay hidden. (Until 21 December 2026 all guides were hidden after a drop.)
- Speed stays in *starting-moon* periods, and the label says so. A moon at 0.7 orbits in 0.59 of one.

## Checks

Run on 21 December 2026 on an RTX 5060 Ti. The setup and results of check 4 are in the [note](../research/notes/moon-in-ring.md).

| Check | Result |
|---|---|
| 1. A run with no drop is unchanged, and old files still replay | Same end-state digests from `main` and this build, for files made by each and for the 1M EXP-045 record |
| 2. A run with two drops and a mass edit replays in a fresh process, including after seeking back past the drops | Same digest and removed count every time (1M tracers) |
| 3. Out-of-range and non-finite drops are refused | Refused, with the run and record unchanged |
| 4. Removed set on the GPU against f64 at 10,000 tracers (over 1% means stop) | At most 1 tracer different (0.01%) in five setups |
| 5. p95 frame time after a drop at 1M tracers (under 16.7 ms) | 3.0–3.3 ms at up to 20 periods/s, 5.6 ms at 300 (4.2 ms with no drop) |

**One fault found and fixed.** A tracer almost under a dropped moon can fail its first solve. The kernel then measures no closest approach, so the first build counted about 20 tracers in a million as numerical failures and did not remove them. The closest approach now starts at the present distance.

## Not in this version

Throwing the moon, eccentric or tilted orbits, several moons, moving the moon while time runs, and showing scattered tracers. **Throwing is the best next step:** the event already stores a velocity.

## Decision

Several records say dragging stays off until an encounter solver passes. ADR-037 allows this mode as an exception: labelled, with close tracers removed, and with no accuracy claim. The solver requirement stays for any unlabelled version.

**Revisit** if people read the cleared lane as a prediction, or once a solver passes.
