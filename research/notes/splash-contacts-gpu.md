# A ring that stops the spray: the kernel

22 December 2026 · Claude · exploration · code: [`contacts.rs`](../../crates/cosmos-gpu/src/contacts.rs), [`spray.rs`](../../crates/cosmos-viewer/src/spray.rs) · follows [the f64 version](splash-contacts.md) and [section 3 of the draft](../../docs/COLLISIONS.md)

**Answer.** It works in the big ring, from 1 to 50 million particles. The same share of the spray hits the ring as in f64, a run plays back to the last bit, and there is no edge to see. In slow motion a frame at 50 million takes 1 to 2 ms more. At normal speed it takes 2 to 5 ms more, and simulated time slows down while the moon is in the ring, so that it does not get dearer. The heaviest moon in the largest ring still makes frames uneven.

**The rule is invented,** like that of the splash. Real ice would shatter and partly turn to vapour.

![The same moment at three densities](../../docs/images/ring-stops-the-spray.jpg)

*50 million particles, the same throw at the same moment. The dark blue band is not new: it tints what passed close to the moon.*

## How

A square of four disc radii to each side of the moon moves with it. In there, each step of the ring is cut into 8 to 96 short ones, about 16 for a usual throw. [`contacts.rs`](../../crates/cosmos-gpu/src/contacts.rs) says what they do.

- **No edge.** What nothing has touched keeps the words that the ring's own kernel gives it. So whoever crosses the edge of the square does not notice it. Only ice from the present hit can hit others. Spray from earlier hits is all over the ring, and with it the whole square would light up.
- **Repeats.** What happens depends on the ring's state at a step, the moon and the density, and on nothing else. When the short steps are worked out does not matter: a few in every frame in slow motion, or all at once in a seek.
- **Two kernels cannot be trusted to agree.** The first version listed the square's particles in one kernel at the start and in another one while the ring stepped. The driver rounded differently in the two, a few particles at the edge were in or out, and a run did not repeat after a seek. Now both only make a list that is a little too long, and one kernel decides.
- **Small hands.** Chance deals the particles of a cell into hands of one or two, and only within a hand can they meet. The order within a hand comes from comparing each with all others, which took 39 ms for one short step where ice piles up. With hands it takes under 1.

## Is it the same as in f64?

The same particles, chances and short steps, 1 million particles, after nine steps of the ring:

| Moon, density | Spray that hits, f64 | On the card | Particles with the same fate |
|---|---:|---:|---:|
| 1e-5, 0.1 | 65.6% | 66.6% | 86.5% |
| 1e-5, 0.5 | 92.4% | 92.7% | 90.3% |
| 1e-5, 1.5 | 94.7% | 94.4% | 91.2% |
| 3e-4, 0.5 | 91.5% | 91.5% | 91.6% |

One particle that rounds into the next cell changes who meets whom there, so not every fate can agree.

## What it costs

Frames while the moon is in the ring, 1920 × 1080, RTX 5060 Ti, ms, median and slowest twentieth, one run each. Other programs used the processor at the same time, so 0.5 ms more or less means nothing.

| | Passes through | 0.1 | 1.5 |
|---|---:|---:|---:|
| 1 million, any speed | 2.8, 3.6 | 2.8, 3.7 | 2.8, 3.7 |
| 50 million, slow motion | 6.7, 7.6 | 8.3, 10.2 | 7.7, 9.1 |
| 50 million, 1 period/s | 7.0, 10.3 | 11.1, 18.0 | 11.6, 20.2 |
| 50 million, 2.5 periods/s | 9.6, 10.1 | 11.8, 18.3 | 11.9, 19.1 |
| 50 million, heaviest moon, slow motion | 7.5, 9.3 | 11.0, 23.2 | 9.8, 19.5 |

- **Time slows down instead of the frame rate.** The card times the short steps. A frame gets as many as fit into 4 ms, and the rest waits. At 50 million and 2.5 periods a second, time then ran at 1.1 in the thin ring and 0.7 in the dense one, at the slowest. The panel shows it.
- **The slow frames** are those in which the ring takes its step: 16 to 17 ms instead of 9 to 10, and 26 to 29 with the heaviest moon. The square is written back, read again and drawn on top of the usual work.
- **The heaviest moon** has six times the area, up to 6 million particles in the square. One short step takes 4 to 9 ms. It took 35 until each hand's list held the particles' numbers and not where to look them up.
- **Memory** at 50 million: 240 MB, or 1.3 GB for the largest moon. The switch refuses if there is no room for that.

## What can go wrong

- **Too much ice in the square.** There is room for 1.3 times what an even ring has there. If more comes, the ring does not stop the spray in that step. In the throws I measured it was never more than three quarters full, so the test makes the room small.
- **At high density the rims break into waves and lumps.** Ice that loses most of its speed in every hit gathers. I shifted the cells by chance in every short step, in case they caused it. The waves stayed, so I took that out again.
- **Seeking** through a hit takes longer. At 50 million, going back into the middle of one, eight steps from the start, took 0.37 s instead of 0.015.

## What it does not show

Whether ice does this. Spray that comes down later passes through the ring, and so does all of it with a second moon over the ring. From 3 periods a second up a live run turns this off, and its file says so. Slower cards have not been tried; a test makes one up and gets the same hit in seven times as many frames.

**Reproduce.** `cargo test --release -p cosmos-gpu --test contacts`, and `cargo run --release -p cosmos-gpu --example contacts_cost -- 50000000 0.1` for the cost of each step. For the frames start the viewer with `--tracers 50000000 --solid --dense 0.1` and throw a moon.
