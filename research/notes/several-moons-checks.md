# Several moons in the viewer: the five checks

21 December 2026 · Claude · exploratory (Tier 2)

**Question.** Does the finished feature meet the "Done when" list in [the design](../../docs/SEVERAL-MOONS.md)? The levels were set there before it was built. The seeds here were not used while building it.

| | Check | Result | |
|---|---|---|---|
| 1 | One-moon runs and format 1 to 3 files end as on `main` | The same bits in all 12 cases | **Pass** |
| 2 | 1M and 50M runs replay in a new process and after seeking back | The same digest every time | **Pass** |
| 3 | GPU marks differ from f64 for under 1%, no radial bin by over 10% | No mark differed; worst bin 6.5% | **Pass** |
| 4 | p95 frame under 16.7 ms at 1M, eight moons, 20 periods/s | 5.6 ms | **Pass** |
| 5 | Zach says it is fun | Not tried yet | Open |

## How

**1.** [one_moon.rs](../../crates/cosmos-gpu/examples/one_moon.rs), built from `main` at ced1a1d and from this branch. Rings of 100,000, 1M and 3M tracers (seeds 91 to 93), 1,500 steps, four cases each: untouched, a mass edit, a move that removes close tracers (format 2, replay only) and a throw that marks them (format 3). Final tracer state and diagnostics have the same hash live and replayed, in both builds. The files are the same bytes, and this branch replays the ones `main` wrote to the same end.

**2.** In the viewer: a throw, four added moons, a merger, a mass edit, another throw and a removal, saved on exit. A new process replayed each file to the same digest, and again after seeking back: at 1M to ticks 300 and 0, at 50M to ticks 90, 0 and 699. The viewer uses the ring's usual seed (12). With new seeds (111 at 1M, 112 at 50M) a test plays a second script in one process and compares the state at every stop on the way back, with each seek method.

**3.** 40,000 tracers, 20 periods, seeds 101 to 103, against the same method in f64.

| Moons | Tracers marked | Worst radial bin |
|---|---:|---:|
| Two | 30% | 1.3% |
| Four | 56% | 6.5% |
| Eight | 27% | 0.7% |
| Two sharing an orbit | 18% | 2.3% |
| One thrown | 66% | 1.4% |

**4.** Whole frames in the viewer at 1920×1080 on an RTX 5060 Ti, first 300 left out. Median / p95 in ms. Added moons weigh 10⁻⁶.

| Tracers | Periods/s asked | 1 moon | 2 | 4 | 8 |
|---|---:|---:|---:|---:|---:|
| 1M | 1 | 2.7 / 4.3 | 2.8 / 5.2 | 2.8 / 5.1 | 2.8 / 5.5 |
| 1M | 20 | 2.8 / 5.3 | 2.7 / 4.8 | 2.8 / 5.5 | 2.8 / **5.6** |
| 50M | 1 | 11.2 / 14.2 | 9.8 / 13.5 | 11.1 / 14.5 | 13.4 / 16.6 |
| 50M | 5 | 13.5 / 14.5 | 14.1 / 17.0 | 32.8 / 39.7 | 39.6 / 44.8 |
| 50M | 20 | 35.3 / 38.4 | 38.9 / 43.8 | 37.3 / 41.4 | 39.6 / 45.3 |

At 50M the speed asked for is not always reached:

| Periods/s asked | 1 moon | 2 | 4 | 8 |
|---:|---:|---:|---:|---:|
| 5 | 5.0 | 5.0 | 4.5 | 3.2 |
| 20 | 8.7 | 6.1 | 4.8 | 3.8 |

So 50M holds 60 fps with eight moons at 1 period/s, but at 5 periods/s only with one or two. From two to four moons the frame time more than doubles. A likely cause, not checked: a slower frame has more steps to catch up on, which makes the next one slower still, up to the viewer's limit.

Adding seven moons one after another during a run gave no long frame: the longest was 12.8 ms at 1M and 13.8 ms at 50M. One 1M run with eight moons had a single frame of 47 ms, unexplained.

## What it does not show

One run per timing, on a desktop in use. Other GPUs, or the same bits on another machine. Tracer accuracy past 20 periods. Dragging and clicking by hand: the moons were changed by script, through the code the controls use.

**Reproduce.** `cargo run --release -p cosmos-gpu --example one_moon -- write|read DIR` in both versions; `cargo test --release -p cosmos-gpu --test moons -- --ignored --nocapture`; the viewer with `--script-moon`, `--save-on-exit`, `--replay`, `--script-seek` and `--frames`, which prints the digest and frame times.
