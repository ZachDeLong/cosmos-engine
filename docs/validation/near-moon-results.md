# EXP-055: results

The study [registered here](near-moon-protocol.md) is still running. This page starts with what had to be done differently, written down before any result was compared.

## Deviations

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
