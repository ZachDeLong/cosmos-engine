# Can a tracer's motion fit in 8 bytes?

Tier 2, exploratory · 22 December 2026 · Claude

**Answer.** Yes for accuracy, but it is not worth building now. A format that stores each tracer's orbit in 8 bytes passed the accuracy rule. On the GPU, though, storing 8 bytes saves only about 10% when a frame holds one step and is drawn, and makes frames with several steps slower.

**Question.** A large ring reads and writes 16 bytes of motion per tracer in every pass. In 8 bytes it would be at most about 1.5 times faster ([count](../../docs/OPTIMIZATION.md)). Is there a format that keeps the accuracy?

**Rule, set before the run.** With the moon left alone for ten periods, 99% of tracers must end within 10⁻⁴ of their radius of the same run without rounding. That is a tenth of what the sandbox claims in total. If no 8-byte format does that on the CPU in f64, no kernel gets written.

**Expected.** Plain 16-bit numbers fail by a factor of 100 or more, because an error in the orbit's size grows into a much larger error along the orbit. Storing the orbit instead of the motion, with a range that fits each tracer, comes near the limit. 12 bytes pass easily.

## Accuracy

[The script](../../crates/cosmos-reference/examples/small_state.rs) steps 10,000 tracers in f64 and only rounds what is stored, after every step. So these are the smallest errors each format can have. Rounding once per frame instead would make a run depend on the frame rate, and it would not replay to the same bits.

Position error over radius after ten periods (392 steps), against the same run without rounding. Tracers that passed within 3 Hill radii are left out.

| Stored | Bytes | Moon left alone, p99 | Moon parked in the ring, p99 |
|---|---:|---:|---:|
| f32, as now | 16 | 9.0e-8 | 1.0e-6 |
| Motion, 24 bits each | 12 | 2.5e-4 | 2.5e-4 |
| Motion, 16 bits each | 8 | 3.6e-2 | 9.4e-2 |
| Motion, 4 ranges | 8 | 1.0e-4 | 3.8e-3 |
| Orbit, 24 bits each | 12 | 9.3e-5 | 9.2e-5 |
| Orbit, 16 bits each | 8 | 1.2e-2 | 9.0e-2 |
| **Orbit, 4 ranges** | **8** | **3.0e-5** | 3.2e-3 |
| Orbit, 8 ranges | 8 | 3.7e-5 | 1.3e-3 |
| *The method itself, against 16 times the steps* | | *1.6e-4* | *1.0e-3* |

- The orbit with 4 ranges passes with room to spare, and adds a fifth of the method's own error. With a moon in the ring it adds up to three times the method's error.
- My guess about 12 bytes was wrong: with one fixed range, 24 bits each barely pass or fail. The range matters more than the bits.
- After 100 periods the best 8-byte format is at 3.0e-3 and f32 at 1.2e-5.
- About 0.5% of tracers with a parked moon left the largest range. A real format would need a way to keep those.

## Speed

A trial kernel, only on the branch `claude/small-state`, stores the motion in 4 ranges. That format needs less arithmetic than the orbit format, so its times are the better case. 50 million tracers at 1080p on an RTX 5060 Ti, median milliseconds of whole calls without a window, in two alternating runs of 8 rounds. The second run of the middle column was disturbed: its fastest calls agree with the first run, its medians do not, so it shows the first run only. No tracer failed in any of them.

| Work | 16 bytes | 8 bytes, rounded when stored | 8 bytes, rounded every step |
|---|---:|---:|---:|
| 1 step | 6.65–6.66 | 5.09 | 4.54–4.81 |
| 1 step + draw | 6.74–6.76 | 6.18 | 6.09–6.35 |
| 4 steps + draw | 7.37–7.50 | 7.61 | 9.15–9.16 |
| 12 steps + draw | 15.44–15.49 | 15.83 | 20.44–20.49 |

- A step alone gets about 1.4 times faster, as the count of bytes says. With drawing, most of that is gone. Writing the light into the image is probably what then sets the time; I did not test that separately.
- Only the last column replays to the same bits, and its extra arithmetic costs about a third at 12 steps.
- At normal speed most frames hold one step or none, so a player would see at most 10%.

## What to do with this

Keep 16 bytes. Look at it again if rings above about 130 million tracers matter, since 26 instead of 34 bytes per tracer leaves room for a third more, or on a card with much slower memory. For more speed, how light gets into the image is the next thing to look at. That needs a design of its own.
