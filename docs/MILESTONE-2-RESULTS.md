# Milestone 2 · Results

[Plan](MILESTONE-2-PLAN.md) · [Replay verification](REPLAY-VERIFY.md)

Results per work package as each lands. Development numbers come from the Windows machine (NVIDIA GeForce RTX 5060 Ti, Vulkan) and are not release floors or claims.

## D · Radial profile measurement (GPU side)

**Observable.** The f32 polar radius each tracer carries in the frozen `wh_polar` state, `r = r0 * (1.0 + dr)` in f32 with `r0` the f32 parameter, in the same operation order the kernel uses for its drawable radius. The ring is planar, so this is the cylindrical radius up to f32 rounding.

**Bin rule.** The binding contract in [M2-INTERFACES](M2-INTERFACES.md) and `cosmos_reference::profile` (Mac, e5e4f97): the ring-lanes protocol rule (`lanes::bin_of`: f64, half-open `[0.55, 0.85)`, 300 bins of 0.001) applied to `r as f64`. `lanes.rs` is unchanged. The GPU does no f64 arithmetic: it uploads the 301 f32 edges of `profile::bin_edges()` and classifies by exact f32 comparisons and a nine-step bisection. NaN and ±∞ go to `non_finite`; finite values below or above the range to `below` and `above`. Every tracer lands in exactly one of the 303 counters.

**Kernel.** `cosmos_gpu::profile::Profiler::histogram` (`crates/cosmos-gpu/src/profile.rs`): 256-thread workgroups count into shared u32 atomics, then add each nonzero slot to a global u32 counter. Integer atomics only. The readback is 303 u32 (1,212 bytes). Tracer state is read, never written, and stays on the GPU. Candidate (`--kernel`) runs are refused because they store a different state layout.

**Exit check** (`cargo test --release -p cosmos-gpu --test profile`, `COSMOS_REQUIRE_GPU=1`):

| Check | Result |
|---|---|
| GPU counter of every tracer equals the f64 rule on the read-back `dr` and `r0` (independent of the edge table) | 0 mismatches for 512, 100k and 1M tracers, seeds 12 and 11, at ticks 0, 150 and 400 (after a 1e-5 → 6e-5 edit at 150) |
| Histogram equals the Mac CPU twin `profile::histogram_polar` on the read-back state | equal in all 18 cases |
| bins + below + above + non_finite = N | holds in all cases |
| State unchanged by taking a histogram | bitwise |
| Hand-placed radii one ULP below, at and above both range ends and edges 1, 50, 149–151, 299, plus NaN, ±∞, −0.7, 0 | GPU counter equals the f64 rule for each |
| CPU: edge table against the f64 rule (Mac tests) | exhaustive over every f32 in `[0.5, 1)` |

**Not the same as the drawable positions.** `lanes::radial_counts` applied to the read-back drawable `(x, y)` bins `sqrt(x² + y²)` of f32 Cartesian positions, which round differently from the polar radius. Summed over bins the two differ by 0–14 tracers at 100k and 90–106 at 1M (the two radii differ only by f32 rounding, so these should be tracers within a few ulps of an edge; not checked per tracer). The comparator for the exit check is the polar radius above; the drawable-position figure is reported only.

**Cost per sample** (`cosmos-bench m2-cost`, 60 repetitions, output `target/milestone2/m2-cost.json`):

| Tracers | Device time, median (p95) | End-to-end with 1.2 KB readback, median (p95) |
|---|---|---|
| 100,000 | 0.008 ms (0.013) | 0.35 ms (4.3) |
| 1,000,000 | 0.084 ms (0.095) | 0.50 ms (5.2) |

The end-to-end time is dominated by the synchronous readback; the viewer should request a histogram only at chosen ticks, not every frame.

**Lockstep cost for package E** (same command; device time of the submitted advance work, median):

| Tracers | Steps per frame | One ring | Primary + control | Ratio |
|---|---|---|---|---|
| 100,000 | 1 / 8 / 16 | 0.020 / 0.035 / 0.060 ms | 0.063 / 0.101 / 0.153 ms | 3.2 / 2.9 / 2.5 |
| 1,000,000 | 1 / 8 / 16 | 0.40 / 0.40 / 0.65 ms | 0.85 / 0.86 / 1.30 ms | 2.1 / 2.1 / 2.0 |

At 1M tracers the control doubles device time per frame and stays near 1.3 ms at 16 steps per frame, so package E steps the control in lockstep in the same frame. Lag-and-catch-up is not needed at these sizes.
