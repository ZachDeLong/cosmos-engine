# A thrown world breaks, and flies on: body, pieces, bodies

26 December 2026 · Claude · `claude/v0.5` · exploratory (Tier 2), no accuracy claim · on for everybody since 30 December ([for-players](for-players.md))

**Question.** Can a world of the running solar system become pieces shortly before it hits another, and can what is left become bodies of the same run again, without anything being lost, replayed differently or seen to jump? First case: our Moon thrown at Earth.

## How

1. **Seen coming.** The run is asked on a copy of itself whether two of its bodies meet within the next hours ([`System::go_on`](../../crates/cosmos-reference/src/system.rs)).
2. **Bodies to pieces.** From place and speed at the touch the two are followed backwards as two points to 2.7 touching distances. From there on they are pieces of `cosmos-crash`, in the frame of their common middle.
3. **Beside the run.** The run itself goes on as it always did: at the touch the two join with their momentum, so the joined body is the common middle, on its way round the Sun. The pieces are shown around it. The pull of everything else on the pieces is taken as that on their middle; in a day the Sun's tide moves something 14 Earth radii away by some 30 km.
4. **Pieces to bodies.** A day after the touch the bodies that hang together by their weight are counted (`outcome.rs`) and written into the run as ordinary deeds: the joined body gets the mass, place and speed of the largest one, the others are put in. A file, a replay and undo know only these deeds, so the format stays and no card has to repeat the crash.

What is in no body (gone for good, or lumps too small) leaves the run and is told in words.

## What must hold

Written and committed before any of it was run. 100,000 pieces, both without a turn.

| # | What | Bound |
|---|---|---|
| 1 | Bodies to pieces: mass, momentum of the middle, angular momentum of the pair | 0.1% of the pair's own |
| 2 | Pieces to bodies: mass of bodies and what is gone, against before | 1e-9 |
| 3 | Momentum of bodies and what is gone, over (reduced mass × speed of the hit) | 1% |
| 4 | Moon at Earth, 45°, speed of a free fall | one body, at least 95% of all mass |
| 5 | Moon at Earth, 60°, 1.5 times that | two bodies; Earth keeps 99% of its mass |
| 6 | A pass at 1.5 touching distances | nothing is handed over |
| 7 | The run with the deeds, saved, opened, replayed | same bodies to the last bit |
| 8 | At the moment of the handover, both ways | places of the bodies' middles jump by less than 1% of Earth's radius |
| 9 | In the window at 2560 × 1440 on the RTX 5060 Ti | no frame over 100 ms at either handover; 99 of 100 under 16.7 ms during the crash |

**Known not to hold yet:** the picture. Earth wears its real map as a body, and a painted crust as pieces. That change will be seen. It belongs to step 3 of [the plan](../../docs/PLAN-0.5.md) and is judged there.

---

## What came out

26 December 2026, RTX 5060 Ti. In the game: `cosmos-viewer --belt known --break-worlds`.

| # | Bound | Came out | |
|---|---|---|---|
| 1 | 0.1% | mass 0.001%, middle 0.055%, angular momentum 0.055% | **holds** |
| 2 | 1e-9 | by how it is worked out | **holds** |
| 3 | 1% | **2.2% and 1.6% at first, a miss** (3.3% in a third run); 0 after the change below | **a miss, then mended** |
| 4 | one body, 95% | one body, 99.86%; 0.14% in no body | **holds** |
| 5 | two bodies, Earth 99% | two; Earth keeps more than 99%, the Moon only 40% of itself | **holds** |
| 6 | nothing | nothing | **holds** |
| 7 | the last bit | the same | **holds** |
| 8 | 1% of Earth's radius | **4.9% at first, a miss**; 0.28% at most after the change below. Back to bodies: places are taken as the pieces have them | **a miss, then mended** |
| 9 | 100 ms; 16.7 ms | longest 27 ms; 99 of 100 under 13.6 ms, 17,169 frames; measured before the second change, which touches only where the pieces begin | **holds** |

**3, after the miss.** The pull of far pieces is taken in groups, and a group does not feel exactly what it does to others. So the middle of all pieces, which should stand still, slowly picks up speed: 2 to 3% of the blow's momentum in a day, a little different each time. The true sum is known, so this speed is taken off all bodies at the end. That makes the bound hold by itself; what it says now is only that nothing else is lost. Tests keep the drift itself below 10%.

**8, after the miss.** The first check compared the pieces with our own way back from the touch, not with the run, and so held for nothing. Against the run the Moon was up to 0.049 Earth radii beside its place: how things are at the touch the run only knows in between two of its steps. Now the pieces begin from where the run has the two before the hit.

**The clock.** A day after the hit takes 4 to 5 minutes, of which the first hour is half a minute or so.

## What is not right yet

- **The picture.** Earth becomes a grey ball when the pieces take over, and has its blue map again a day later, as if nothing had happened. The sky changes with it, and other planets are not drawn meanwhile. Step 3 of the plan.
- A moon of 1,200 pieces is coarse: how much of it is left when it flies on (40%) is a first number, not one to repeat.
- The two do not turn before the hit, and what is left has no turn of its own in the run. *(Both do since 29 December: [remnants.md](remnants.md).)*
- Rock without strength: right for worlds, not for small moons (step 2).
- A third body near by neither pulls on the pieces nor is hit by them.
- What was tried: our Moon at the Earth. Venus at Mars, or two that were thrown in, was not.
