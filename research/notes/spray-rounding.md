# The spray rounds in one way only

23 December 2026 · Claude · exploration (Tier 2) · code: [`contacts.rs`](../../crates/cosmos-gpu/src/contacts.rs) · follows [what a review found](spray-repeats.md) · raw output: [spray-rounding-results.txt](spray-rounding-results.txt)

**Question.** With the switch on with which the ring stops the spray (ADR-048), a run did not always repeat, because the graphics driver changes how it rounds while the program runs. [The first note](spray-repeats.md) says that this is mended. A second review asked for better evidence, and found places that were still loose. Does it hold now?

**Answer.** Yes, on this card and driver. In eight fresh processes the driver tried other versions of the kernels and not one of 29,200 rounds came out differently. The old kernel did so in each of five fresh processes, within five seconds. It is an observation about one card, like [that for the rest of the ring](ring-rounding.md).

## Corrections to the first note

- **"Every step that leads to a particle's way" was not true.** Reading a particle into the square and writing it back still used the driver's own sines, angles, roots and quotients, and the size of a cell and a particle's height in the layer were products that could be merged with a sum.
- **Its table counts rounds.** The fault comes in one stretch of about 0.2 seconds for each run of the program, so what counts is how many fresh runs there were and whether the driver tried its versions in them. It does not say that. The table below does.

## What is different now

- **Everything from reading to writing is pinned,** with a sine, a cosine and an angle of its own. They are right to 1.1e-7 and 3e-7, about one step of a 32-bit number.
- **A test reads the kernels** as they go to the driver ([`kernel_text.rs`](../../crates/cosmos-gpu/tests/kernel_text.rs)). It fails on any sine, root or quotient, and on any inexact product of fractions whose bits are not fixed before it is used.
- **Whether the square has room for all the ice** goes by an exact count. It used to go by a list that two kernels make, which could round its edge in two ways.
- **Without the switch the kernels are those from before it.** All 67 for solid moons have the same text as in d84174b, apart from a generated number in their names. They had changed a little, and what [was measured for them](ring-rounding.md) would not have counted any more. Runs also come out the same: the 12 sums of `solid_sums` are equal.
- **Without the switch nothing is kept for it** on the card, and going back to before it was on gives its memory back. Its kernels are still compiled in the background, after all others.

## Old against new

[`ring_rounding`](../../crates/cosmos-gpu/examples/ring_rounding.rs) has the spray as a case now: 1 million particles, a moon of 1e-4 in the middle of its hit, density 0.3, and the same nine steps over and over. Old and new took turns.

| | Fresh processes | Seconds each | Driver's trials seen in | Rounds | Processes with a difference | Rounds that differ in each |
|---|---:|---:|---:|---:|---:|---:|
| New | 8 | 25 to 32 | 8 | 29,200 | **0** | 0 |
| Old | 5 | 20 | 5 | 14,567 | **5** | 19 to 25 |

**Whole runs** of 24,000 steps, with five throws, four of them with the switch on and each at another density, compared with their replays at 200 places:

| | Played and sought, twice each | The same in a new process |
|---|---:|---:|
| New | 0 of 800 differ | 0 of 800 differ |
| Old | 520 of 800 differ, from step 8,520 on | not tried |

No trials were seen inside these runs. Their parts last one to three seconds, which is too short to see them. The old kernel shows that they were there.

At 1 and 50 million the large test of replays passes too. A round of nine steps takes 1 to 7% longer than with the old kernel.

## What it does not show

- **Another card or driver.** Run it again there: `cargo run --release -p cosmos-gpu --example ring_rounding -- kernels 60 spray`.
- **The two passes of the ring that work with the square.** They step the ring as always and are not pinned. They are among the kernels above, and did not differ.
- **Pictures** were not compared.
