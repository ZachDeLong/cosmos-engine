# Solid moons on packed orbits: same results, and how fast?

22 December 2026 · Claude · exploration · code: `crates/cosmos-gpu/src/solid.rs` · follows [the first solid-moon note](solid-moons.md)

**Answer.** Same results bit for bit, and faster. A solid moon now costs about 0.5 ms a frame more than one that is not, at 50 million particles. Eight solid moons at 5 periods/s went from 43 to 29 ms a frame. That is still not 60 frames a second, but moons that are not solid miss it there too.

**Question.** The big ring got packed orbits, unchecked launches and long work queued in short pieces ([docs/OPTIMIZATION.md](../../docs/OPTIMIZATION.md)). Can the solid kernel use them without changing a run?

## Same bits

| Compared | With | Result |
|---|---|---|
| Solid moons off, 50M | The branch that was merged, `e3ec72f` | Same sum over the whole state |
| Solid moons on, 1M, 3M and 50M, one thrown and eight | Before the merge, `5c3af5f` | Same state, tilts, counts and pictures, 18 of 18 |
| Two solid runs saved before the merge | The same | Replayed to the same digest |
| 12 saved runs with one moon, formats 1 to 3 | `main` | Same |
| Two saved runs with several moons, format 4 | Their recorded digests | Same |

**What nearly broke it.** The driver chooses how to round from the shape of the code. A loop that ends with `break` gives other last bits than one that skips its body when done, with the same arithmetic. Only one mix gave the old bits: `break` in the step, and the skipping form where a particle is hit or drawn within a step. Packing, unchecked launches and writing only what changed did not matter.

## Frame times

In ms at 1920×1080, median / p95 over 600 frames (2,700 at 1M), with the same moons not solid and solid:

| Particles | Moons | Periods/s | Not solid | Solid | Solid, before |
|---|---|---:|---:|---:|---:|
| 50M | one thrown | 0.1 | 6.7 / 7.1 | 7.1 / 7.6 | 8.3 / 9.2 |
| 50M | one thrown | 1 | 6.9 / 8.7 | 7.4 / 9.7 | 9.6 / 13.4 |
| 50M | one thrown | 5 | 8.9 / 9.3 | 9.4 / 9.7 | 13.1 / 14.4 |
| 50M | eight | 0.1 | 6.9 / 7.5 | 8.5 / 10.6 | 9.1 / 11.0 |
| 50M | eight | 1 | 7.5 / 10.4 | 7.3 / 11.6 | 8.7 / 15.8 |
| 50M | eight | 5 | 26.8 / 29.2 | 29.0 / 29.9 | 43.1 / 47.3 |
| 1M | one or eight | 0.1 and 20 | 2.8 / 3.1 | 2.8 / 3.1 | 2.8 / 3.2 |

In the slowest row simulated time falls behind: 4.7 of the 5 periods a second without and 4.4 with solid moons (3.0 before).

**What made eight moons faster.** A moon's numbers are now read as two groups of four instead of eight single numbers. That took a step with eight solid moons from 5.2 to 4.2 ms. A step without solid moons takes 3.9, and might gain from the same change.

## What it does not show

One graphics card and driver, a desktop in use, one run per timing. Nothing was thrown by hand. The kernel for moons that are not solid was not changed.

**Reproduce.** `cargo run --release -p cosmos-gpu --example solid_sums` prints the sums. Frame times: the viewer with `--tracers 50000000 --solid --script-moon … --frames`.
