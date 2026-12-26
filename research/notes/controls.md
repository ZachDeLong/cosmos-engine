# New controls, stage 1: the ring and Saturn's ring

24 December 2026 · Claude · `claude/controls`, from 561db6e · Tier 1/2, no accuracy claim, no change to physics, kernels or formats · for [ADR-067](../../decisions/ADR-067.json), a proposal until Zach has played it

Zach tried a mock-up of new controls and liked it. This is its first stage, in the game: in the ring, and in Saturn's ring by its door.

| Asked for | What is there |
|---|---|
| Calm time | The outer moon goes round in 16 s (before: 2 s), and slower where the hand comes near a moon, so that it goes at most 42 points a second there. While something is held, time glides to the end of the present step and waits. |
| Big time buttons | Slower, pause, faster; beside them the speed in words and as "one orbit in 16 s" |
| Undo | A button, Ctrl + Z, and a line that says what was undone, with "Do it again" (Ctrl + Y) |
| Things to drag out | Three moons at the bottom, as heavy as Rhea, Pluto and our Moon. Let go still: a round orbit. Let go moving: it flies. Back to the bottom: put away. A click takes one too, and the next click lets it go. |

**Undo is exact.** Each deed keeps the record of the run up to its moment. Taking it back returns the run to its start copy and replays that record, which is how going back in time works already. A test adds, throws, weighs and puts away moons in a run with solid moons, takes all five back and does them again: each time the ring's checksum and the saved file are the same, to the byte, as before. What a throw in the past dropped comes back as well.

**Why time glides.** Moons change only between steps, and at the calm speed a step lasts a third of a second. If time stopped at once, a moon would jump by up to a step when let go. The glide takes 0.15 s at most.

**The limits of a throw are the old ones** (0.45 to 1.0 from the planet's middle, forward only, eccentricity at most 0.3, eight moons). A dotted circle and "No farther than this" show where the edge is; a throw that gets less than 70% of what the hand gave says so. All of it is in `hand::limits`, for the day wider throws are let in.

## Where it leaves the mock-up

- The amber line keeps its present words, "Exploratory: to look at, not to measure."
- "Faster" goes on past "Very fast", to 256 orbits a second: seeing what becomes of a ring takes hundreds of orbits.
- Moons at the bottom are grey, like those in the ring.
- Not yet: the card at a thing, the arrow with the left button, places behind the name, undo of Start again (stages 2 to 4). The panel is the old one, plus an Undo button.

## Found on the way

- egui's `stable_dt` says 1/60 s for each frame at any frame rate, so what was said for 6 s vanished after 0.4 s without vsync. The new lines use the time as it was. Names among the planets still fade by it.
- The speed slider rounded the speed as soon as the panel was seen. Now only a hand on it changes the speed.
- One old test compared a day that depends on the time at which it runs, and failed near midnight of the game's calendar. It now allows the 0.01 days that it allows elsewhere.

## Checks

- All 380 tests of the viewer passed on the graphics card. After that only drawing changed (no line through a held moon, darker behind words, guides hidden with the panels closed); of the final code the tests that need no card were run again and passed. All of `cosmos-core` and `cosmos-reference` pass. The whole workspace was not run once more, nor `cosmos-gpu` and `cosmos-bench` at all: the card was in use by another trial. This branch does not change those two.
- The hands have tests for a drag, for two clicks, at 100% and 150%, for the edges and for every place they can let go; undo has them on the graphics card.
- Played with `/verify` at 1600x960 on a screen at 125%: the ring, Saturn's ring, the ice, the planets, the black hole and a ring of 10 million. The ring's part now also drags a moon out, takes it back, does it again, catches it in flight and puts it away. Its checks are not weaker, but one is different: at Saturn the throw is known to be there again by the note about a moved moon, not by the absence of one that waits.
- Pictures without a window at 1280x720, at 100% and 150%.
- No frame times: other programs used a third to four fifths of the processor all morning, so the comparison with the baseline says nothing. Not tried: a touchpad, a real hand, built-in graphics, a window at 1280x720.
- The guides with laboratory words (resonances) are now only drawn with the panels open. What the amber line opens still has such words ("tracers", "Hill radii").

