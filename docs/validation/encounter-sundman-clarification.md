# EXP-042 · Clarification of two summary statements

This appends to the sealed [EXP-042 report](encounter-sundman.md) and
leaves it unchanged. It also corrects two statements in that report's
summary, in commit `4c57746`'s message and in ADR-029. Zach accepted
EXP-042 as a negative result on 2026-12-18. Thresholds, the unseen
confirmation fixtures and ADR-029's deferred status are unchanged. No
further experiments or production changes follow.

The figures are from `research/archive/EXP-042/stage1/stage1.json`.

## 1. "About 1,000 times lower deep-pass cost"

The figure compares **medians** in the deep C class (C < 0.2 r_H,
single-thread P1), and the two samples differ in size:

| | Flagged steps | Median | Maximum |
|---|---:|---:|---:|
| DG-R2 | 449 | 34,886 µs | 43,308 µs |
| DS | 93 | 34.8 µs | 742 µs |

DS's sample is smaller because DS failed at step 18 of
C d=0.05 κ=3 s=+1 (T1). That fixture's later steps, which D and DG-R2
both count, are missing from DS's sample. The ratio of these medians,
about 1,000, is therefore not a like-for-like comparison.

**The worst measured flagged step improves about 9 times:**

- DS's slowest single step in any P1 class, including R39, is 4.76 ms,
  on an R39 tracer.
- DG-R2's slowest is 43.3 ms, in the deep C class.

On R39 alone, DS's slowest step is 4.76 ms against DG-R2's 35.7 ms
(about 7.5 times). DG-R2 failed on all 39 tracers, so its R39 sample
covers only 792 steps against DS's 1,782.

## 2. "The same N forward and backward in all 4,214 steps"

A2 ran 4,214 fallback-only round trips: 2,432 on RV1's population and
1,782 on R39.

- **4,213 succeeded.** None of them chose a different N forward and
  backward.
- **One failed** (RV1's population): C d=0.05 κ=3 s=+1, step 18. The
  forward collocation did not converge, so that step has no subdivision
  to compare.

The correct statement is **zero observed subdivision mismatches among
4,213 successful round trips, plus one failed round trip**. It is not a
match in all 4,214 steps.
