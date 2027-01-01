# 0.5, the sandbox version

26 December 2026 · Claude · **started; Zach went ahead with it the same day**

Decided by Zach on 25 December: worlds that really break, gas, building your own system and keeping it. Research comes before anything physical. The rest of this page is Claude's proposal, which Zach went ahead with.

Until 1 January 2027 everyone who worked on it, each agent too, kept the list of choices that Zach did not ask for: [DECISIONS-0.5.md](DECISIONS-0.5.md). Since then only choices of consequence go to Zach, five at most at a time, each with a recommendation ([AGENTS.md](../AGENTS.md)).

## The one big moment

You throw a world at another one in the solar system, and both really break. No swap for a finished ball, no painted flash. What is left flies on as new worlds that you can grab and throw again.

## Where we stand

Branch `claude/v0.5` = 0.4 as released + `claude/no-freeze` + `claude/gas-true` + `claude/planet-crash` (which brings `claude/true-rock`). The crash and the gas are programs of their own there. The game does not use them yet.

| Piece | Has | Lacks |
|---|---|---|
| Two worlds collide | 100,000 pieces live; together or apart as published in 8 of 8; five of six numbers of the Moon's crash | strength of rock and ice, which decides for moons; gas giants and air; frames of hit and run and merger to be timed again |
| Gas | stars, streams and shocks right to some percent | 300,000 pieces smoothly (last measured 20.1 ms for 99 of 100 frames, goal 16.7) |
| Throwing, saving | in 0.4 | a world that was broken, in a save |

## Order

1. **Handover, a trial first.** *(Works, 26 December: `research/notes/handover.md`.)* A world is a simple body until shortly before the touch, then pieces, then its lumps become bodies again. Everything else hangs on this. Written down before the runs: mass, momentum and spin are kept across both changes, the picture does not jump, no frame over 100 ms. First case: our Moon thrown at Earth, inside the game.
2. **Moons, not only planets.** Friction and strength. Begins with checks 3 and 8 of the research note on colliding moons: quartz twins (half is left at 3.15 km/s) and the icy moons of Teodoro et al. 2023.
3. **The look.** *(First version works, 26 December, before step 2: `research/notes/broken-look.md`. Ice is still to come, with the moons.)* White ice and dark rock in sunlight, black night side, glow only from computed heat. Replaces the drawn collision of 0.4.
4. **Gas in the game.** A star thrown at the black hole is torn as gas.
5. **Your own system.** Start empty, put in worlds and stars, change them, save, open again, also with broken worlds in it.
6. **Speed and one look for all,** then the release gate (`LOOK.md`, `RELEASE-CHECKLIST.md`).

Steps 2 and 5 touch other files than 1 and can run beside it.

## Not in 0.5

Gas giants that break, air, heat from a star that boils a moon away, throws backward at Saturn (ADR-065), a million pieces live, the Gaussian splat.

## Goes out before it

The first update of 0.4: `no-freeze`, throws at the Sun that hit, clicks lost on slow PCs, and Zach's own list. It is built from the release, not from this branch.
