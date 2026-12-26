# The rare stop of 100 to 340 ms: what it is not, and where the game waits

24 December 2026 · Claude · `claude/last-stop`, on top of `claude/smooth-frames` ba0f421 · Tier 1, exploratory, no change to physics, kernels or formats

**The cause is not proven and nothing here mends it.** It is older than the changes of 24 December, so taking one of them back does not end it.

## What is shown

1. **The old program has it too.** Five of the eight stops with a log were played with `before.exe`: 14:41:08, 14:42:29, 14:42:47, 14:42:57 (`b-saturn`) and 14:43:54 (`b-ice-held`). The first line of each run's output names the program.
2. **The buffers given back are an effect.** With a sleep of 150 ms put before every 300th present, the count of buffers fell in 23 of 23 such pictures and rose again in the next (built-in graphics, 100,000 particles). In the pause the card gets done with one more picture, whose buffers then go. The frees themselves are not it either: 103 calls of `vkFreeMemory` in 10.5 minutes of play took 52 ms at most, and no stop came.
3. **The card's own clock says nothing here.** Its second mark is set after present, so it counts any pause. In the same test it showed 152 ms where a picture otherwise takes about 8.
4. **Where the game waited, four times.** For 122 to 559 ms the window's thread stood in `NtGdiDdDDISubmitCommandToHwQueue` or `NtDxgkSubmitPresentToHwQueue`: Windows' graphics kernel, in the call that hands work to the card. The desktop, an empty job on a device of its own and a small Vulkan window that is not the game went on meanwhile, none with a gap over 45 ms. So in these four only the game stood still. Builds ran at that time, one of them mine.

## Corrections to [smooth.md](smooth.md)

- "The old program had none in its logs" is wrong, see 1.
- "So the card may have stood still for everybody" is not borne out by the four above. That the desktop's share fell also fits a game that hands it no pictures.
- Buffers given back "in all eight" is an effect, see 2.

## Suspects

| Suspect | What was seen | Stands |
|---|---|---|
| /verify's watcher of the card (Windows' counters) | With four of them: 4 hangs in 13.4 minutes, all within 2.5 minutes, in 2 of 7 slots. Without: none in 28 minutes, of which 5.8 in the same run | **Open.** If the four are one event, chance alone does this 1 time in 3 |
| Graphics memory moved by Windows, which holds a submit meanwhile | In a later run without a long hang the game had 0.4 GB of the 15.3 GB that Windows allowed it. During a hang it was not measured | **Open** |
| The computer's own memory running out | At 14:40:30 Windows logged that virtual memory was nearly gone; one `python.exe` held 85 GB. 13 of today's stops lie between 14:35 and 14:57. Much was played then too, and how much memory was free at each stop is not known | **Open**, found late |
| A lock of the program in the graphics kernel, held by another of its threads | Not measured during a long hang. The tracer can now | **Open** |
| Capture layers of OBS and Overwolf, in every Vulkan program on this PC though neither runs | On the way of every present, not of a submit, and two of the four were in submit | **Open**, can be switched off for one program |
| An `nvidia-smi -l 1` left behind by a helper at 09:01:55, ended at 18:52:30 | Single stops in kept logs: 3 in 74 minutes before, 27 in 94 after, some 8 of them the old Start again. It also ran during my 28 minutes without a stop | **Open.** Never switched off in a test |
| Driver asked 20 times a second by `nvidia-smi` | none over 90 ms in 2.8 minutes | unlikely |
| Memory taken and given back, devices opened and closed, programs that die in their work, small windows on top, each from another program | none over 90 ms, about 55 s each | unlikely, but short |
| Screens that wake | At 17:42:01 the desktop, the empty job and the small window all stood for 300 ms as my script woke the screens | Real, but another thing: it hits everybody. Windows notes no wake near any of today's stops, and no screen has come or gone since 12:23 |
| Photographs of the window | None within 20 s of the stop at 17:13:41 | not needed for it |

Windows' own tracing of the graphics kernel would name what the game waits for. It needs an administrator, so it was not run.

## What went wrong

- For a while I took the watcher for the cause, because the first two slots with it had all the hangs. The next five had none.
- My own build (two jobs, 18:14 to 18:45) ran during that test. The four hangs therefore do not count as evidence for the watcher. The same run had seven more pictures of 92 to 183 ms whose time the log puts outside submit and present (in one of them a submit of 75 ms by the way), and one of 93 ms in present.
- The run that was to tell the counters' questions apart was ended after 3 minutes, to free the card, and its frame log is lost.

## On the way

`leave` in `belt_mode.rs` waited for the card twice without a limit when the planets are left. It now waits 50 ms at most each time; what is still in use goes with later pictures. A test leaves while the card has about a second of work before it: 0.13 s now, 1.13 s with the old waits (built-in graphics, one run each).

## Next, on a quiet card with no build of ours running

1. Watcher on and off by turns for at least 40 minutes, with the tracer that shows the game's other threads and its memory during a hang, and free memory every second.
2. The same with the capture layers off (`DISABLE_VULKAN_OBS_CAPTURE`, `DISABLE_VULKAN_OW_OBS_CAPTURE_V2`, `DISABLE_VULKAN_OW_OVERLAY_LAYER_V2`), and with the same `nvidia-smi` command started again.
3. If the watcher is it: /verify asks before and after a place, not during it, and SKILL.md says why.

**Not run:** the tests of the whole workspace. The two that concern `leave` pass on built-in graphics, and lint, format and `cargo research check` pass. The rest was stopped twice so as not to disturb the timing of the release.

The tools (`sentinel`, `tracer`, `poke`, `hunt.py`) and raw logs are in `target/stop` of this worktree and not in the repository.
