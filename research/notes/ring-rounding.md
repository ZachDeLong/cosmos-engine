# Does the ring round the same way every time?

23 December 2026 · Claude · `claude/ring-rounding`, on 188c990 · exploratory (Tier 2), no accuracy claim

**Question.** A saved run must replay to the same bits on the same card. The driver may run another compiled version of a kernel after some seconds, and the asteroid belt's kernel then rounds otherwise. Do the ring's kernels, too?

**Earlier work.** Short tests compare every way to step a ring ([compact](../../crates/cosmos-gpu/tests/compact.rs), [solid](../../crates/cosmos-gpu/tests/solid.rs), [near](../../crates/cosmos-gpu/tests/near.rs)), but they end before the driver changes anything. Nothing in CubeCL 0.11.4 or naga 30.0.2 forbids the driver to fuse or reorder products and sums.

## Answer

**No, not on this card and driver.** In 1,097,414 rounds of 86 kernels not one result was another. While 53 of them ran, the driver was seen to try other versions, so for these the answer is a real one: solid moons and steps about the moons in the large ring with 1 to 8 moons, in the plain ring with 1 to 3, and the untouched ring. For the others I can only say that they repeated. Whole runs at 1 and 50 million replay to the same bits, in the same process and in a new one.

**It is an observation and no guarantee.** Nothing in the code forbids a driver to round the ring otherwise, and with a new driver it may. For the README:

> Exact replay was tested on one card and driver (RTX 5060 Ti, 621.47), also while the driver switched between compiled versions of the kernels; another card or a newer driver may round differently, and then the program warns that the driver is another one, but it cannot tell whether the particles ended elsewhere, because a file keeps a hash of the moons only.

## How the change of version was seen

The card's own clock times a pass to about 0.2%, and each version has a pace of its own. The belt's kernel, whose bits do change, shows the order of events (1 million, 4 steps, microseconds a call):

| From (s) | For (s) | Time of a call | Result |
|---:|---:|---:|---|
| 0 | 3.95 | 677 | first |
| 3.95 | 0.2 | 756 | **other** |
| 4.15 | 0.2 | 680 | **other** |
| 4.35 | 0.2 | 667 | first |
| 4.55 | 0.8 | 677 | first |
| 5.35 | 0.2 | 741 | first |
| 5.55 | 0.2 | 810 | first |
| 5.75 | 0.4 | 970 | first |
| 6.15 | the other 57 | 667 | first |

So the driver tries versions for a moment and then keeps one. In five runs this began at 4.0, 4.0, 8.8 and 14.9 s, and once not within 18 s. Which version stays is not always the same: in an earlier run the belt ended with the other result for good.

**The ring's kernels go through the same schedule**, with trials up to 104% slower than usual. That is how I know that a kernel without a differing result has run in other versions, and not only for a long time.

## What was done

[`ring_rounding.rs`](../../crates/cosmos-gpu/examples/ring_rounding.rs), RTX 5060 Ti, driver 621.47, Vulkan, release build:

```sh
cargo run --release -p cosmos-gpu --example ring_rounding -- kernels 60
cargo run --release -p cosmos-gpu --example ring_rounding -- run 500000 1000000 solid FILE
cargo run --release -p cosmos-gpu --example ring_rounding -- replay FILE
```

- **Kernels.** Each in a process of its own, with 1 million particles: back to one saved state, one step, then three batches of 3, 1 and 4 steps, fused where the ring fuses them. A checksum over every word that a step changes, compared with the first.
- **The state has particles for every branch.** Of a million: 246,000 to 435,000 marked, with solid moons 138,000 to 232,000 hit, 230 to 27,000 lost, 11,000 to 173,000 far from the ring's orbits. Up to 5 are on open orbits, because those are lost within a few steps. The untouched ring has none of this, only 58,000 that met the moon's zone, after its mass was raised.
- **The program checks itself:** one wrong bit in one particle must be noticed and described.
- **Whole runs.** A step or a few in each frame, each drawn. Six equal parts: the moon left alone, a throw, two moons, eight, another throw, two. Compared at 200 places with its replay, played and sought, twice in the same process and twice in a new one.

## What I saw

**Kernels.** One round is 9 steps of 1 million particles. "Trials seen": the driver ran other versions meanwhile, in an undisturbed run.

| Kernels | How many | Rounds each | Seconds each | Trials seen | Slowest trial | Differ |
|---|---:|---:|---:|---|---:|---:|
| Solid moons, 1 to 3, large ring | 9 | 9,800 to 34,200 | 13 to 44 | all | +50 to +100% | 0 |
| Solid moons, 1 to 3, plain ring | 3 | 6,400 to 6,600 | 18 to 19 | all | +25 to +30% | 0 |
| Steps about 1 to 3 moons, large | 6 | 10,000 to 19,600 | 13 to 19 | all | +15 to +28% | 0 |
| Steps about 1 to 3 moons, plain | 3 | 7,000 to 10,600 | 19 to 40 | all | +6 to +10% | 0 |
| Untouched ring, large and plain, with seeks | 5 | 8,400 to 50,400 | 18 to 56 | all | +4 to +14% | 0 |
| Solid moons, 4 to 8, large | 15 | 6,800 to 21,600 | 15 to 52 | all | +44 to +79% | 0 |
| Steps about 4 to 8 moons, large | 10 | 8,400 to 21,800 | 19 to 45 | all | +16 to +27% | 0 |
| Solid moons and steps about, 4 to 8, plain | 10 | 3,200 to 18,573 | 25 to 86 | none |  | 0 |
| No moon left | 7 | 26,813 to 47,800 | 38 to 179 | 2 | +6 to +9% | 0 |
| Old files: a moved moon, and kicks by 0 to 8 moons | 18 of 32 | 1,000 to 12,400 | 25 to 57 | none |  | 0 |

Not run at all: 14 of the kernels for old files (kicks-5 to 8 and 0 moons).

**Whole runs,** each compared with its replay at 200 places, played twice and sought twice, in the same process and again in a new one:

| Run | Steps | Frames | Trials seen in | Differ |
|---|---:|---:|---|---:|
| Solid moons, 50 million | 19,999 | 9,999 | 5 of 6 parts, up to +104%, and weakly in the other | 0 of 1,600 |
| Solid moons, 1 million | 499,999 | 249,999 | 3 of 6 parts | 0 of 1,600 |
| Steps about the moons, 1 million | 499,999 | 249,999 | 3 of 6 parts | 0 of 1,600 |
| Solid moons, 1 million | 240,000 | 120,000 | 2 of 6 parts, which lasted 12 s each | 0 of 1,600 |

The live run draws while it steps, a seek does not and fuses its steps, so these also compare different kernels for the same step, over minutes.

**As a window calls them,** 60 times a second: trials after 8.6 s (one solid moon, drawn finely) and 12.0 s (steps about one moon, drawn), 1,600 rounds each, 0 differ.

Raw output: [ring-rounding-results.txt](ring-rounding-results.txt).

## What it does not show

- **Another card or driver.** Run the program again for each. A file names its build, card and driver, and the viewer warns if they differ ([REPLAY-VERIFY](../../docs/REPLAY-VERIFY.md)). What it cannot say is whether a replay really ended elsewhere: `check_end` compares the moons, which the processor works out, and no hash of the particles is kept.
- **Why the ring is spared and the belt is not.** I did not look into it. So a change to a ring kernel can bring the fault in, and calls for this program again.
- **The untouched ring's trials are small,** 3 to 13% in the first round and none in the second for most of its kernels. In the live runs at 1 million I did not see them in the first part.
- **A window.** None was opened. Calls at 60 a second stand in for it: the trials came after 8 and 12 s there, and changed nothing.
- **Pictures.** Those between two steps come from other kernels, which change no state. They were not compared.
- **Files of format 2,** whose rule removes close particles instead of marking them, and particles that a card keeps with unpacked orbits.
- **Not the card, but the same promise:** the ring's own moon follows its orbit with the system's sine and cosine (`kepler.rs`), as the belt's start did. A Windows update could change a last bit there. Read in the code, not tested.
- **A busy PC hides the trials.** While other programs were compiling (98 to 100% load), calls took up to twice as long, and some kernels showed no trial in 60 s and 10,000 rounds. Perhaps the driver prepares its versions on threads that then starve; I did not test that. The program says when calls were disturbed.
- **Disturbances.** The 50 million process was stopped three times between 02:18:53 and 02:21:36, for a recording. Its live part had ended by then; only the second replay in that process ran meanwhile.

**Next.** First what is left, about 25 minutes on a PC that does nothing else:

```sh
cargo run --release -p cosmos-gpu --example ring_rounding -- kernels 60 '-4 plain' '-5 plain' '-6 plain' '-7 plain' '-8 plain' '-0 ' moved-old kicks
```

Then run it for each release and after each new driver, on a PC that does nothing else: `kernels 60` takes about 50 minutes, and the part a player meets first, `kernels 60 solid-1 solid-2 solid-3 about-1 untouched`, about 10.
