# Before 0.5.0 goes out

State of 31 December 2026. **[x]** done, **[!]** failed or only in part, **[ ]** not done. The list of 0.4 ([RELEASE-CHECKLIST.md](RELEASE-CHECKLIST.md)) has the checks by hand (section 5) and the steps for publishing (section 6). They hold here too, with 0.5 in place of 0.4.

"Mine" is `claude/v05-physics` without the rendering changes. "Both" is with them.

## What stops it

- [ ] Candidate 2 has the committed shaders. Check the residual lunar arc and ring powder in motion.
- [x] Moon shadow fixed. The original 10% limit holds at the center (7.1%) and near the edge (7.6%). Both control samples remain fully lit.
- [ ] Zach has seen the sheet of all places ([LOOK.md](LOOK.md)), `target/package/look-candidate-3.png`. Drawn on 31 December and judged below.
- [ ] Zach has played it. Nobody has played these hits by hand in a package.

## Candidate 4 is the last one

Zach, 1 January 2027: what is in 0.5 is frozen, and candidate 4 is planned as its last candidate. The rules are in [AGENTS.md](../AGENTS.md).

Only these open it again: a crash, lost or damaged data, a core function that does not work, a serious error in what is computed, or something clearly worse than in 0.4. Write down how to see it and what it does to the player. A flaw that was there before and is only noticed now does not count.

Everything else goes under "After 0.5": fixes to 0.5.1, improvements to 0.6. Work on 0.6 may go on beside it, on a branch of its own.

- [x] The package of candidate 4, `cosmos-engine-0.5.0-candidate-4-windows-x64.zip`, 168 MB, built from e41f9951, SHA-256 0b792389dcd4902d57dd2a32e3b8a5557c909981d5f7042a68bf7071c754be34. Extracted to a folder with a space and an umlaut, with its own maps, never shown, while the PC was in use. What the suites said about Rhea's ground holds for it (Zach, 1 January: use results that are still valid, no new full round unless something serious turns up).
  - RTX, 1920 x 1080, 100 s, the Moon falls twice with **Start again** between: no crash, closes in good order. 99 of 100 pictures within 17.7 and 16.9 ms, longest 35.1. Candidate 2 had 15.4 to 15.5 and 33.4 on its run. Not run again on an idle PC, so this does not say that candidate 4 is slower. Memory of the card 1,153 MB after the first and 1,281 after the second, of the program 1.73 and 1.89 GB. Two falls do not show whether it goes on climbing.
  - Built-in graphics, 1280 x 720, 60 s, start and the beginning of one fall: no crash. 99 of 100 pictures within 123 ms, longest stop 3.5 s. Both as before.
  - Rhea an hour after Dione, drawn by the package: the speckles and lines are gone, and nearly all blotches. **A few small dark spots stay near the edge of the night.** `target/package/rhea-candidate-3-and-4.png`. For 0.5.1 if Zach minds them.
- [ ] Zach plays it.

## From candidate 2 to candidate 3

Zach, 31 December: candidate 2 (71d69c01) is the baseline that later ones are held against. Codex mends three looks, nobody else touches simulation or rendering meanwhile. Work on kernels and new features wait for 0.6.

- [x] Dione hits Rhea, and the same later. Narrower knots of ice and earlier automatic pullback. See [the rendering checks](../research/notes/candidate-3-looks.md).
- [x] The moon that breaks in Saturn's ring. Directional powder with smaller glints from the finest splinters.
- [x] Our Moon at the Earth. Illustrative crater relief and softer coverage at the edge. Keep the irregular outline where the pieces break up.

To see one: `python scripts/look-sheet.py EXE one.png --only "Dione hits Rhea"`. Our Moon from 3 minutes before the touch on: the ignored test `a_hit_as_asked` with `COSMOS_HIT=45,1.0,NAME`.

Then for candidate 3, on its last commit:

- [x] What changed since 71d69c01 (9b4affee): looks, and how far the camera steps back. The kernels of the pieces are the same to the byte, no step, material or count changed. So gas, card, bench, core, reference and rock were not run again.
- [x] The whole viewer suite: 661 passed, 69 ignored, none failed. `cargo research check` passes. Both changed shaders built anew match the tree to the byte, and their 7 tests without a card pass. **Corrected on 1 January:** `COSMOS_MAPS` was not set in that run, so at least the two tests for Saturn's clouds skipped themselves and counted as passed. With the maps one of them fails, see below. The crash suite: 61 passed, 4 ignored. The viewer's own test files: 7 passed, 1 ignored.
- [x] `it_runs_smoothly`, `the_moon_falls_in`, `the_moon_flies_on`, nobody at the PC: 375, 321 and 275 s, 99 of 100 pictures within 15.4, 15.1 and 15.1 ms, longest 31.3. One run each. **The same evening, with somebody at the PC, two of the three failed:** the first took 576 and 450 s and candidate 2 took 531, all over the 420 allowed, and the fall took 582 s with one picture of 380 ms. A browser took some 8% of the card for most of the run of 576 s, but little in the one of 450, so it is not the whole reason. The rest is not explained. In turn for 120 s each, a picture costs the same in both candidates (4.9 to 5.7 ms). Candidate 2 took 414 and 419 s before, with next to nothing else on the card; whether somebody was at the PC then is not known. It was not run again on the idle PC, so 375 against 419 does not say that candidate 3 is faster. **This bound is met with little room, and not on every run.**
- [ ] The package, `cosmos-engine-0.5.0-candidate-3-windows-x64.zip`, 167 MB, built from 9b4affee, SHA-256 f1e2101f8fbda401b51a67f522026d94a43a0cd184bbcd45ac2acfa5da062e48. Built-in graphics done: one fall, 200 s, no crash, about 105 ms a picture in the hit, as candidate 2. Six hits on the RTX, times and memory, were to be timed when nobody is at the PC. That never came about, and candidate 4 takes its place.
- [x] The sheet again, `target/package/look-candidate-3.png`, and the changed views beside those of candidate 2, `look-candidate-2-and-3.png`. Judged below.
- [ ] Zach plays it.

## The ground of Rhea, after candidate 3

Zach, 1 January: mend the blotches and lines now, leave the cloud and the ring for 0.6, keep candidate 3 to fall back on. Done in 6d4504e4, only in how ice is lit: [rhea-ground](../research/notes/rhea-ground.md).

- [x] A new test, `rhea_has_no_blotches_after_a_hit`, fails with the shader of candidate 3 and passes now. The shader built anew matches the tree to the byte, and the 9 tests without a card pass. Kernels and code of the simulation are those of candidate 3.
- [!] The whole viewer suite, this time with the maps of the release: 660 passed, 69 ignored, 2 failed. One compares the revision built in with the one checked out, and I committed during the run; it passes when built again. The other is `its_clouds_fade_in`, next section.
- [!] The crash suite: 61 passed, 4 ignored, 1 failed. `the_moon_stays_round` lets the same two worlds come to rest twice and asks for the same to the bit; once they were not. The shape of the Moon was as it should be (1.080 and 1.608). Alone it then passed 8 of 8, and with the whole file before it 2 of 2, so once in 11 runs. Not explained. The mend cannot reach it: the test draws nothing.
- [x] The viewer's own test files: 7 passed, 1 ignored.
- [ ] The long hits and the times of the package were not run again. A picture of ice costs the same within the scatter, 1.6 to 3.8 ms against 1.7 to 3.6.

## Zach decides

- [x] The Moon is rock when it falls on the Earth, until one hour after the touch. In the game a whole hit takes as long as before within the scatter: 419 and 414 s with it, 410 and 419 without ([collision-audit](../research/notes/collision-audit.md)).
- [x] `claude/no-wait` waits for 0.6.
- [x] Built-in graphics stay as they are, about 10 pictures a second in a hit. The notes and [PLAYING.md](PLAYING.md) say so.
- [ ] Of the choices from 231 on in [DECISIONS-0.5.md](DECISIONS-0.5.md): the ones that matter most, five at most, each with a recommendation. The others stay in the list.

## Checks without hands

- [x] **Final code (71d69c01):** viewer 660 passed, 69 ignored; crash, gas, card and bench 300; core, reference and rock 340; the viewer's own test files 7; none failed. The baseline matches. The Moon falls in: 99 of 100 pictures within 15.1 ms, longest 28.7. It flies on: 15.1 and 30.0. The viewer's run was stopped in the middle and went on. In release; `cargo research validate gpu` in debug was not run again.
- [x] `it_runs_smoothly` on the code of 34aef6e3, twice: 419 and 414 s, 99 of 100 pictures within 15.8 and 16.0 ms. The bound is 420 s, so there is next to no room.
- [x] Core, reference and rock: all pass (892dc56b).
- [x] `cargo research check`: 130 records, 976 files.
- [x] The viewer on the RTX 5060 Ti, mine: 657 passed, 68 ignored, 1 failed. That one compares the revision built in with the one checked out, and there were commits during the run. It passed when built again, with 66 others that my changes touch.
- [x] Crash, known hits, strength, melt, handover, remnants, moons, overlap: passed on a rented RTX 5090 in the night (8608a908 and before). Nothing in the crash library has changed since; only an example was added.
- [!] Initial combined viewer run on RTX 5060 Ti had 659 passes, 68 ignored and one shadow failure. After the fix, 14 focused tests passed, 1 picture generator ignored. Full viewer rerun pending.
- [x] The long hits, both, card to itself: the Moon falls in (1600 x 900), flies on (1600 x 900, 99 of 100 pictures within 15.0 ms, longest 24.4), runs smoothly (2560 x 1440, 99 of 100 within 15.4, longest 25.0). At that time the last one only printed its times; now it fails above 420 s.
- [!] `cargo research validate gpu` stopped at one test of the trial window of the crash, in a debug build only: the test did not free a texture. Mended. It was not begun anew, because it runs everything in debug. In its place the rest ran in release, both, crash, gas, card and bench: 297 passed, 0 failed. The reference baseline matches.

## The package

- [x] `cosmos-engine-0.5.0-windows-x64.zip`, the one to publish: the 31 files of candidate 4, same checksums, only the folder has another name. SHA-256 bd2d829e6c6a72c1cfb7977102392b07466fe2fbc3ce5f6a9cb1a41ca6f347fe. Zach said to release it on 1 January 2027.
- [x] `cosmos-engine-0.5.0-candidate-2-windows-x64.zip`, 167 MB, built from 71d69c01, both. SHA-256 c4244b28540db098513d68d904bddd9773f36cdc8850c2862bb4ebf4f3858222. Extracted to a folder with a space and an umlaut and run unseen. RTX, 1920 x 1080, six falls of the Moon with **Start again** between: 99 of 100 pictures within 15.4 to 15.5 ms, longest 33.4; memory of the card between 1,050 and 1,217 MB, of the program between 1.59 and 1.88 GB, both without a steady climb. Built-in graphics, 1280 x 720, one fall, 200 s: no crash, about 104 ms a picture in the hit, 21 to 24 before it. What follows is about candidate 1.
- [x] `cosmos-engine-0.5.0-candidate-1-windows-x64.zip`, 176 MB, built from 892dc56b, mine only. **A trial of the packing, not for playing**: the pictures of Codex are not in it. `COSMOS_MAPS` has to name a folder that fits `maps.sha256`, such as `target/opt/maps-small-worlds-2` of the main checkout; `target/data/maps-ready` there is old.
- [x] Extracted to a folder with a space and an umlaut, never shown, it starts and closes in good order on both cards. The longest stop at the start is 2.6 s on the RTX and 4.6 s on built-in graphics, both at once and other work beside them.
- [x] The Moon falls on the Earth six times, with **Start again** between, 285 s at 1920 x 1080 on the RTX. 99 of 100 pictures within 15.4 to 15.9 ms, longest 32.8 after the start. Memory of the card is back at 1,112 MB after each. Memory of the program grows from 1.72 to 1.89 GB over the first four and by under 15 MB after that. Not run for hours.
- [!] The same once on built-in graphics at 1280 x 720: no crash in 200 s, but 95 to 107 ms a picture in the hit, 20 before it.
- [ ] A cold start in a window, by mouse. Save, open, clip. A file dropped on it.
- [ ] Another computer.

## The sheet, as judged by claude

Nothing is bad. Weak:

- **An hour after Dione hit Rhea.** Rhea is covered in black blotches and fine lines, as of a map of heights. Candidate 2 has them at the same moment, fainter. **Mended after candidate 3**, see [the note](../research/notes/rhea-ground.md), and not yet in a package. Candidate 3 is kept to fall back on. A white mass without depth still leaves the picture on the right: left for 0.6.
- **Black hole.** It looks good, but for the first 35 s or so 99 of 100 pictures take up to 20.4 ms, because the star to be thrown is made meanwhile. After that 9.1. 16.7 is asked for.

Mended in candidate 3: **Dione hits Rhea**, both worlds and the cloud are seen at once. **Our Moon hits the Earth**, round and with its craters at the touch, torn and glowing by 6 minutes, no pale disc. **Throw and hit**, rays of powder in place of a ball of crumbs, though the shards still show.

Our Moon is drawn at picture 1800 here, not 1500. The planets start from today's date, so on another day the same picture shows another moment, and at 1500 the Moon had not landed yet.

Good: all the others. The moon in the hand cannot be drawn. The 270 and 177 ms under two views of the ring come from recording: played unseen, with 1 and with 10 million particles, no picture of the throw took over 30 ms.

## Found and mended while looking

- [x] A hit could stay at a third of its speed for minutes: the pace never let go of the time that it keeps back. Older than strength, which set it off nearly every time.
- [x] In the package a thread that failed at making a hit, the asteroids or the ring's map said "Cosmos Engine has to close", though the game goes on and says itself what is missing. Now only the game says it.
- [x] The ice patch kept the times of every picture for as long as it was open.
- [x] A run that cannot go on stood still, and why was gone after some seconds. Now it stays, with what to press.
- [x] **Open** in Saturn's ring did nothing and said nothing.

## Known and left

- `--hole-set star=1` at a hole that spins shows no star, because the star of gas takes its place and is not for such a hole. Only the option: key 1 and the button throw one. The sheet uses `--no-gas-star` for it.
- A file whose asteroids cannot be made, on a card that has no room for the usual ones either, leaves planets without asteroids. Read in the code, not seen.
- If the map of Saturn's ring fails, the ring looks from outside as it did before somebody changed it.
- After a card is lost, what was not saved is gone.
- More than 12 worlds left by one hit: the others count as dust. Never seen in 15 hits.
- The program for tests ends with a fault on Linux after they have passed. Not on Windows, five of five.

- **Saturn's clouds jump in.** When its sharp map has loaded, the storm of 2008 comes in by 72% of what it is in the end from one picture to the next, and then fades in. It should do all of it slowly. New in 0.5, since 20467d2b (30 December), and the same in candidate 3. Since then a sharp map begins as strong as the small one before it was fine; most likely that leaves out that the small one shows no such clouds, not followed to the end. Only once for each load, near Saturn. `its_clouds_fade_in` fails for it whenever `COSMOS_MAPS` is set. Measured, not looked at in the game.
- In the package every recording with `--record` opens a terminal window for ffmpeg, on the main monitor. `record.rs` starts it without the flag for no window. Only the option, nobody gets there from a button. Seen while drawing the sheet.

## After 0.5

For 0.5.1:

- Saturn's clouds jump in when the sharp map has loaded (above, under "Known and left"). Zach put it off on 1 January. Done when `its_clouds_fade_in` passes with `COSMOS_MAPS` set.
- `the_moon_stays_round` failed once in the whole crash suite of 6d4504e4: two worlds that come to rest twice were not the same to the bit. It passed every time since (the counts are above). Not explained. When it fails again, write down the commit, what ran before it and what else was on the card.
- Tests that need the maps say SKIP and count as passed when `COSMOS_MAPS` is not set. A release run has to set it.

Later:

- More pieces for the lighter world, then `claude/no-wait` again. Both in the pass on performance.
- Built-in graphics in a hit.
- Loose ice that joins the ring, debris that pulls and falls back later.
- A second look at what a hit left when it goes on to gather, in the ring.
- A better help for throwing the Earth at the Sun.
