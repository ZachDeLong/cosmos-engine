---
name: verify
description: Check a change to Cosmos Engine by really playing it - starts the viewer in a window, goes to the ring, the ice up close, the solar system, the Sun with an eruption, Saturn through its door and the black hole, throws something, goes back in time, takes pictures to look at and times the frames against a baseline. Use after a change to the viewer, shaders, kernels or maps, after a merge, and before saying that a build works.
---

# Verify: play the game and look

**Goal:** know that a build works and is as fast as before, in the window, as a player has it. Tests do not show that. The script finds what a program can find. You find the rest by looking at every picture.

Windows with an NVIDIA or AMD card, Python with `numpy` and `Pillow`, `rustc`. Run from the root of the checkout, in the background: a quick run takes about 5 minutes, a full one about 20.

## 1. Run it

```powershell
python .claude/skills/verify/verify.py                          # builds this checkout and plays it
python .claude/skills/verify/verify.py PATH\TO\cosmos-x.exe     # any build
```

| Option | |
|---|---|
| `--expect all`, or `--expect ring,saturn` | These places must be in the build. **Give it whenever you know what the build should have**: without it, a place that is gone is only reported as "not in this build". |
| `--full` | Also a ring of 10 million, and each place three times. |
| `--places solar,hole` | Only these. All: `ring`, `ice`, `solar`, `hands` (the Earth and the Moon taken, thrown and taken back), `sun`, `saturn`, `hole`, `hole-ways`, `doors` (twenty times two ways clicked at once), `big-ring`. |
| `--maps FOLDER` | The planets' maps. The new planet Saturn needs its own `saturn.map`, for now in `target/opt/maps-saturn` of the main checkout. |
| `--quiet-first 10` | Wait up to 10 minutes before each place until other programs leave the graphics card and the processor alone. |

The window stays behind all others and never takes the mouse or the keyboard. Do not close programs that you did not start. Times count only while others use at most 10% of the graphics card and 25% of the processor; the report says so if not. The computer must not be locked. The script switches the monitor on and keeps it on, because Windows draws no windows without it.

## 2. Read the report

It is printed, and is `report.md` in the folder named in the last line.

- **Exit status 1, FAILED:** a crash, a lost graphics card, a missing map, a black or still picture, a place that does not open, a throw or a way back that does nothing, or slower than the baseline (by 15%, or 3 times what the baseline varies by if that is more). It has the picture and the game's own output (`PLACE-RUN.txt`).
- **3, not all could be judged:** nothing failed, but the times, maps or runs named there say nothing (others used the computer, the monitor was off, no baseline, or something did not come in time while others used over 60% of the processor). Do not call that passed. Run those places again when the card is free.
- **0:** go on to step 3. It is not done yet.
- **NOT IN THIS BUILD** is never a pass.
- **Pictures that took over 33 ms** are listed for each place with their moment and what in them took the time. That is no fault, and the check does not fail for it, but a player sees each one. After the place is open there should be none. All frames are in `PLACE-RUN.csv`.

## 3. Look at every picture

Open each one listed in the report (`Read`), beside the one of the same name in `target/verify/baseline/BUILD` of the main checkout. `reference.json` there says which build is the baseline of which place, and `README.md` what already looked wrong in it.

Ask of each: is it the right place, and did the throw do something? Hard edges, strips, holes, seams, flat colours, blur? Something drawn twice, or through something else? Light and shadow from the same side? Words cut off or on top of each other? At Saturn, above all: ice in upright strips, a bright or black edge around the ring, or ice in blocks, on the dark side too.

## 4. Report

Say which build and commit, which places were played and which are not in it, the table of times, and what looks wrong picture by picture, also if it was so before. Name what was not judged.

## What it cannot see

Anything between two pictures (flicker, a jump, a stutter shorter than the longest stop in the report), sound, clips, saved files, other window sizes, built-in graphics, and how the controls feel. The black hole cannot go back in time, so nothing checks that there.

## When it stutters

`python .claude/skills/verify/smooth.py PATH\TO\cosmos-x.exe --size 2560x1440 --maps FOLDER --out target/smooth/NAME` plays `ring`, `planets` and `ice` (`--places` has also `ring10`, `ring50`, `sun` and `hole`) and lists the longest frames of each thing a player does, with where their time went. The game writes that down itself (`--frame-log FILE`).

- **The first start of a program counts by itself.** The driver keeps compiled kernels by the program's file name. For a first start copy the program under a name that was never used; for a second one play the same file again.
- `--held` waits for the monitor, as a player's game does. `--load 12` keeps 12 threads busy. `--more "--turns share"` hands words on to the game.
- The report names the monitor. Do not compare times from two monitors.

## Changing it

What is done in each place is at the end of `verify.py`, one function each. It finds its way by the words on the screen: when words, keys or `--belt-at` and the like change in the game, change them there, and do not weaken a check to get a pass. `layer.rs` times any build without a change to it.

To see that it still catches faults: `$env:VERIFY_SLOW_MS = 2` makes every picture 2 ms slower, `$env:VERIFY_LOSE_AT = 6000` loses the card at picture 6000 (in the ring), and `--maps` with an empty folder takes the maps away. Each must fail. Remove the variables afterwards.

A new baseline, on a quiet computer: `--repeat 5 --out target/verify/baseline/NAME`, then name it in `reference.json`. Never replace an old one to make a slower build pass.
