# EXP-055: results

22 December 2026 · Claude · **It passes on every registered level, on both graphics cards.** The study was [registered](near-moon-protocol.md) before any case was run. [Everything it printed](../../research/archive/EXP-055/README.md) is kept.

By the protocol [ADR-046](../../decisions/ADR-046.json) is accepted: new runs that move, throw or add a moon use [steps about the moon](../NEAR-MOON.md).

## Verdict

| ID | What | Level | RTX 5060 Ti | Built-in AMD |
|---|---|---|---|---|
| **L1–L3** | 38 judged cases | none close, none failed | 38 pass | 38 pass |
| L1 | Lost, largest miss | 1 point | 0.09 | 0.12 |
| L2 | Lost or scattered far, largest miss | 1 point | 0.49 | 0.47 |
| L3 | Worst band | 10% | 7.1% | 7.5% |
| **L4** | More lost than with the old method | 0.05 points | in no case | in no case |
| **C1** | The old method fails, of 15 heavy cases | at least 8 | 15 | 14 |
| **Z** | Longest submission | 1 s | 0.06 s | 0.67 s |

| ID | What | Result |
|---|---|---|
| **R1** | The reference against itself with half the step | 20 of 20 comparisons within the first level. Largest: 0.19 points lost or far, 4.9% in a band |
| **R2** | The reference against REBOUND, 5 cases | All pass. Lost within 0.05 points, lost or far within 0.24. Away from the moons the median distance after 20 periods is at most 10⁻¹⁰ |
| **X1** | Files of v0.2.0 in the new build | 12 of 12 the same to the last bit |
| **X2** | Runs that move no moon, played by v0.2.0 | 6 of 6 the same |
| **X3** | New runs with moved moons, live against replay, up to 50 million | 13 of 13 the same |

For comparison, the old method misses by up to 26 points in what is lost and by up to 53% in a band. With the heaviest moon thrown from 0.66, it lost 26% of the ring in 100 periods. The new method lost 0.001% and the reference nothing.

## What is less good

- **Light moons.** In 4 of 72 comparisons the worst band of the new method is a little further off than that of the old one, the same four on both cards. All are throws at 0.75 or 0.61 with 10⁻⁵ or less. The largest is 7.1% against 4.3%, after 100 periods at 0.75 with 2×10⁻⁶. The table takes the worst of up to 20 bands, and by chance alone one with 3,000 particles differs by 2.6% between two samples (one standard deviation).
- **REBOUND loses a few more than the reference**, at most 0.05 points (0.050% against 0.001%, parked moon of 2×10⁻⁴). Looked at afterwards, and not part of the protocol: every tracer that only REBOUND had lost after 20 periods had passed the moon's centre at less than a hundred-millionth of the marking distance. So close, positions measured from the planet hold only a few digits of the distance to the moon. That is probably the reason, but it was not tested.
- **The steepest orbit with the heaviest moon** is the worst case for what is lost: 0.10% on the RTX and 0.13% on the AMD after 100 periods, where the reference loses 0.008%.

## The two cases that were only reported

Both were expected to miss, and neither did by the levels of the others. They stay outside the claim, because the protocol put them there.

| | New, RTX | New, AMD | Reference | Old, RTX |
|---|---:|---:|---:|---:|
| Heavy long throw (2×10⁻⁴), lost after 1,000 periods | 0.33% | 0.38% | 0.03% | 70% |
| Giant of 6×10⁻⁴ from two merged moons, lost after 100 periods | 0.02% | 0.02% | 0.01% | 32% |
| The giant's worst band | 6.5% | 7.1% | – | 56% |

## Predictions

- **All 38 within 1 point and 10% on both cards:** right.
- **Falsely lost under 0.1 points up to 4×10⁻⁵, under 0.3 at 2×10⁻⁴, up to 0.7 for the steep orbit at 3×10⁻⁴:** right, and too careful. The largest were 0.016, 0.036 and 0.12.
- **The old method fails most cases from 4×10⁻⁵ up:** right.
- **The two reported cases miss:** wrong, they did not.

## Times, not judged

The viewer at 1080p with 50 million, a moon parked at 0.7, the build before the change against the new one in turn. Three trials of 3,000 frames each. Shown is the median of the three, in milliseconds:

| Speed, moon | Before: median, 95%, 99% | New: median, 95%, 99% |
|---|---:|---:|
| 1 period a second, usual | 6.0, 9.6, 9.9 | 5.5, 8.3, 8.6 |
| 1 period a second, heaviest | 6.0, 9.9, 10.3 | 5.8, 9.3, 9.6 |
| 5 periods a second, usual | 9.7, 10.1, 11.0 | 8.4, 8.8, 9.3 |
| 5 periods a second, heaviest | 9.1, 9.7, 10.4 | 9.4, 9.9, 11.0 |

Top speed when asked for 300 periods a second, one trial each:

| | Before | New |
|---|---:|---:|
| 1 million, either moon | 300 | 300 |
| 50 million, usual moon | 15.9 | 12.3 |
| 50 million, heaviest moon | 15.4 | 11.0 |

So at these two speeds the change costs nothing to speak of, and the top speed at 50 million falls by 22% to 29%. Nobody touched the computer during any of the runs. The comparison was run before the timings, which are not judged.

## Deviations

Written down before any result was compared, and unchanged since except for the last paragraph.

### 1. Two groups of tracers in the REBOUND check never ended (22 December 2026, 19:22)

**What happened.** The third of the five REBOUND cases, a moon of 2×10⁻⁴ parked at 0.62, did not finish. The first two had taken 1,064 and 1,000 seconds. This one was still at work after 75 minutes, with six of its eight processes idle.

**Why.** The script follows 20 tracers at a time with shared steps. In two of the 5,000 groups (1342 and 4433) a tracer meets the moon's centre to within 10⁻¹³ of the ring's size, which is less than positions this far from the planet can resolve. The steps of IAS15 then sink to 10⁻³⁸, and adding one to the time no longer changes it. Both groups stood at the same time for 4.4 million steps in a trial, at t = 124.76 and 165.37 of 628.38. More time would not have helped.

**What the protocol says.** Nothing about a case that does not end. It does say that a mistake in the program that measures may be mended with the first output kept, that no case is dropped, and that a particle whose state is not finite is lost.

**What was changed.** Only [the REBOUND script](../../research/notes/exp055-rebound.py):

- A group whose time moves by less than 10⁻⁹ in a million steps is followed again from its start, one tracer at a time. The tracers have no mass and do not feel each other, so this changes which steps they share and nothing else. The longest that any of the other groups looked at stood before it went on was 108,000 steps.
- If a single tracer stands still as well, its state is written as not finite. By the protocol it then counts as lost. The log names each one. One tracer is 0.001 points, against levels of 0.5 and 1.

Taken alone, the two tracers that caused it get to the end.

**What stays.** The two finished cases stay as they were written. Eight of their groups were done again with the changed script and are the same to the last bit. The stopped run had written nothing for the third case, so there was no output to keep; its log is kept. The third, fourth and fifth case run with the changed script. No level, no case and nothing of the method was changed.

**What was known at that time.** Step counts, times, and which tracers came closest to the moon, which served to find the two groups. Nothing had been compared with the reference, neither for this case nor for the two finished ones.

**How it ended** (added after the runs). Three groups were followed one tracer at a time: the two above, and one in steep 0.61 at 3×10⁻⁴. All 60 tracers got to the end, so none was counted as lost for standing still. The three cases took 1,045, 1,150 and 345 seconds.
