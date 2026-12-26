# No freezes: where late frames come from, and what was done

24 December 2026 · Claude · `claude/smooth-frames`, after [the new controls](controls-2.md) · Tier 1, no accuracy claim, no change to physics, kernels or formats

## Goals, written down before the runs that are judged

On a quiet PC, RTX 5060 Ti, 2560x1440, in the ring (1 million), among the planets, in Saturn's ring and in the ice:

1. Once a place is open, 99.9% of frames take under 16.7 ms and none takes over 33 ms.
2. While a place opens the picture keeps moving. The longest stop is given with its number.
3. Undo and looking back may take time, but the picture does not stop: the same 33 ms.

A frame goes from one present to the next, on the window's own clock (`--frame-log`). That is not when the monitor showed it. "Quiet": others use under 10% of the card and 25% of the processor. What misses a goal is listed as missed; the goals stay.

## What stopped the picture

1. **Kernels compiled during play.** CubeCL compiles on the one thread through which everything for the card goes, and the window waited: 40 to 90 ms for each kernel the driver knows, 160 to 510 ms for one it does not. The driver keeps them by the program's file name, and another build has other kernels. So every new program Zach got began with nothing.
2. **Start again** built the ring on the window's thread: 200 to 260 ms.
3. **Too many steps in a frame** (up to 100 ms), and a late frame asked for still more.
4. **Uneven pictures** in ten million particles with fast time: 5 and 20 ms by turns.

A busy PC (12 threads at work, 98% of the processor) made 99.9% rise from 2.7 to 13 to 16 ms in the old program. It caused no stop over 33 ms by itself: those were kernels and Start again there too.

## What was done

Kernels are compiled on a thread of their own (`kernels.rs`). Meanwhile the ring stands for a moment, and the view, the hand and the buttons go on. What the driver does not know is compiled on a second device first. Runs, the ice and the planets are made beside the window, behind "Getting ready" with a moon that turns (`curtain.rs`). Steps get 9 ms of a frame and are not made up for. Pictures that would come too soon wait a little (`even.rs`). A run that stands still untouched for 4 seconds is drawn 60 times a second.

## Before and after

First start of a program unless said, not held to the monitor, 2560x1440 at 360 Hz. Milliseconds: 99.9% / worst, and how many frames were over 33.

| Place | Before | After |
|---|---|---|
| Ring, 1 million | 2.83 / 270, 4 | 3.23 / 52, 2 |
| Planets | 2.91 / 512, 17 | 15.1 / 69, 2 (with Saturn's ring in it) |
| Saturn's ring, 10 million | the script did not get in | 16.5 / 18.4, 0 |
| Ring, 10 million | 67.5 / 487, 40 | 12.8 / 26.9, 0 |
| Ice | 17.8 / 18.1, 0; 365 of 1,237 over 16.7 | 17.6 / 17.8, 0; 35 of 1,321 over 16.7 |
| Black hole, a star thrown (before: second start) | 49.9 / 412, 16 | 31.5 / 102, 1 |
| Longest stop while it opens: ring, planets, 10 million, ice | 1,570, 1,634, 981, 1,382 | 147, 70, 72, 158 |

Held to the monitor, after: planets and Saturn 15.1 / 66.9, 2 over 33 of 39,860; ice 17.3 / 17.3, none.

**The PC was not as quiet as the goals say**: 53 to 66% of the processor was in use during the last round, 17 to 46% during the first. The card was used by others for 1 to 6%. So the round after had the harder conditions.

## The goals, met or missed

1. 99.9% under 16.7 ms: met in the ring, among the planets, in Saturn's ring (16.5) and with ten million; **missed in the ice** (17.6). None over 33 ms: **missed** by two frames in the ring (Start again and its undo, 47 and 52 ms: what the old run held is freed before the new one asks for room) and by two on the way through the planets (47 and 69 ms: the first picture, and Saturn's ring being loaded in flight, 381 MB at once).
2. The picture moves while a place opens, but with stops of up to 158 ms: **missed** if that means every frame.
3. Undo and looking back: met. Start again and its undo: **missed**, see 1.

The rare stop below misses goal 1 and 3 wherever it comes.

## Still open: a stop of 100 to 340 ms

**It is rare, no kernel explains it, and it is not mended.** All of it passes in `present`. With a log: 14:41:08, 14:42:29, 14:42:47 and 14:42:57 (planets), 14:43:54 (ice), 14:48:54 (Saturn's ring), 16:52:09 (Saturn's ring, 344 ms) and 17:13:41 (ring, 310 ms). Without one, but very likely the same: 15:48:40 and 15:57:42 (ring, 261 and 341 ms). Since 15:13 the ring was played 18 times on this card, 71 to 111 s each, and 3 runs had one.

I first took a lock for the cause (next section), mended that, and called the stop mended. Half an hour later it came again.

What is known of it:

- In the two last ones the desktop's share of the card fell as much as the game's. So the card may have stood still for everybody.
- In all eight with a log, buffers were given back in that very picture. By chance that would come about 3 times in 10,000, but I looked for it only after seeing it, and it may be an effect of the pause.
- Not the cause by itself: the main monitor that was switched off at about 15:10 (six came before), other helpers' programs, a late kernel. The old program had none in its logs, but those are fewer.
- Not ruled out: our own watching of the card (Windows' counters, every 2 s), which ran in every run. The stops begin anywhere in its round.

**Next:** let the layer of /verify time `vkFreeMemory`, `vkQueueSubmit` and `vkQueuePresentKHR` on every thread, so that the call that blocks has a name; play the ring some ten times without the watcher; and again with the main monitor on. /verify writes down where the time of every picture went from now on.

## The short waits, mended

While something is read back or timed, a thread of CubeCL's waits for the card, and wgpu holds a lock all that time which `present` needs. That costs what is left of the card's work, up to a picture's length; the drawing helper had seen it with 50 million particles. A copy of cubecl-wgpu in `third_party` now asks and sleeps a tenth of a millisecond instead. And the card is timed in every 16th picture once its speed is known.

50 million torn particles, once open, one run each, with the rarer timing in both; I was compiling for part of the first run:

| | Before the mend | After |
|---|--:|--:|
| `present`, 99.9% / worst | 11.2 / 31.7 ms | 1.1 / 8.9 ms |
| Pictures with more than 3 ms in `present` | 150 of 13,256 | 4 of 13,449 |
| Whole picture, 99% | 16.8 ms | 14.7 ms |
| Pictures over 16.7 ms | 159 | 80 |

It costs the ring of 1 million nothing. 1600x960, three runs each by turns: median 1.12, 1.08, 1.08 before and 1.12, 1.12, 1.12 after; 99% 2.29, 2.28, 2.28 before and 1.64, 1.58, 1.59 after.

**The black hole** turns speed into more looks a pixel. It now aims at 9.5 ms and not 14.5. One run at 2560x1440: median 5.8 ms, 95% 9.6, 99.9% 26.8; the first half second after a star is thrown still takes 24 to 27 ms a picture, its first one 71. By eye I see no difference in the pictures of /verify (1600x960).

## What /verify found, and what went wrong

- **"Started again" with its Undo no longer appeared**, because the new run now comes from beside the window. My fault, mended. And an old "Moon 2 ..." could cover "Undone" when the run came back; that was so before.
- **Two tests failed in the whole suite, "Buffer is not mapped".** Times of the card were given back while another thread was still bringing them, which would have ended the program. They are given back only once they have come. All tests of the workspace pass with the changed cubecl-wgpu (17:19 to 17:30).
- One test asked for fewer steps than ten million particles get now, one looked for a button by its old word, one waited 40 days for a step of 64. Tests, not the game.
- The script was wrong seven times: Play had moved, a moon's place was guessed too far away, a moon out of sight was not waited for, a hint with "moon" in it was taken for the moon at the bottom, after a fault the log was lost, Saturn's two years were read a second time and then not legible, and in the ring of ten million the click hit the panel, so the moon stayed in the hand and time stood still (the 0.79 ms there mean nothing).
- For the open stop I blamed, one after the other, the click on a moon, late kernels, something every 9 minutes, and the lock. None of it held.
- 50 million particles, first start of a program: one picture of 167 ms after it has opened, for a kernel. Not mended.
- An edit of mine had cut the middle out of this note (83d070b). It is back from the version before.
- star-heat ran on the card from 15:49:15 to 15:50:23, during /verify. The times of the ice and the planets from then were dropped and both played again.
- The script never got into Saturn's ring with the old program, so there is no number of its own from before.
- Not measured: what the higher priority of the window brings by itself, and what 9 ms of steps bring without the rest.
- Leaving the planets for another place still waits for the card twice without a limit (`belt_mode.rs`, `leave`).

## To look again

`.claude/skills/verify/smooth.py`; see "When it stutters" in its SKILL.md. Look again when CubeCL can compile beside its own work, or when a new kind of kernel is added: whatever is not on the list in `kernels.rs` stops the picture once.
