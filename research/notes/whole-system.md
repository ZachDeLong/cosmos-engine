# Every body of the solar system is really there

24 December 2026 · Claude · branch `claude/whole-system` · Tier 2, exploratory, with limits set before the judged runs

**Goal.** Release 0.4: every body of the solar system can be taken, thrown, changed and lost. Until now only Jupiter to Neptune were bodies of a run; Mercury, Venus, Earth, Mars and our Moon were pictures on fixed orbits. Decision: [ADR-069](../../decisions/ADR-069.json).

**What was built.**

- `crates/cosmos-reference/src/system.rs`: the Sun, all planets, the Moon and what is thrown, each pulling at each, in f64 on the processor. Störmer's rule with Bulirsch–Stoer extrapolation, as for a ring's moons. They meet at their true sizes and join.
- `whole.rs` beside it: the bodies go day by day from the last thing the player did, so nothing else can change their way. The asteroids feel the Sun and what is at least 1e-5 Suns heavy (three Earths).
- The Sun is a body too. Its mass can change, it can be moved, and it takes in what falls into it. The kernel on the card still has a Sun of mass 1 in the middle: the asteroids are measured anew (`belt_push`) when it changes.
- A run of a new kind has format version 2. Runs of version 1 are read, replayed and written as before.

## Limits, set before the judged runs

Set on 24 December 2026 at 18:50 and committed before any of the runs below. **Seen before they were set:** the comparison with JPL on 11 other days from 2007 to 2127 (at 100 years: Mercury 12,200 km off, Venus 9,200, Earth 6,100, Moon 2,100 km from where it should be as seen from the Earth), the energy over 1,000 years (1e-12), and Mercury's and the Moon's distances over 1,000 years. So these limits are generous, and the days judged are others.

| | What | Limit | Why |
|---|---|---|---|
| W1 | Places against JPL Horizons on six days never compared before: 1927, 2023, 2037, 2072, 2127 and 2176. Planets from the Sun, the Moon from the Earth | up to 11 years from the start: 3,000 km, Moon 500 km. Up to 101 years: 20,000 km, Moon 5,000 km. Up to 150: 30,000 km, Moon 8,000 km | A quarter to two of the planet's own widths. General relativity is left out, which alone turns Mercury's orbit by 43″ a century, 12,000 km |
| W2 | Energy and spin of all bodies over 10,000 years | 1e-9 of the whole | The Moon's own part of the energy is 1e-6 of the whole and must not drift away |
| W3 | Four throws (a star of half a Sun through the planets, a second Sun near the Earth, Jupiter at half its speed, Jupiter as heavy as the Sun) for 10 years against REBOUND's IAS15 | every body within 1,000 km, where two runs of the reference with different error levels agree within 100 km | Nobody sees 1,000 km from as far as all planets fit into the picture |
| W4 | Mercury and the Moon for 10,000 years, nobody touches anything | Mercury between 0.28 and 0.50 au, the Moon between 340,000 and 420,000 km | They stay |
| W5 | The same bits for the same record | tests in debug and release with the same numbers | A saved run |
| W6 | Going back, undo | exact, by tests at ticks in the middle of steps | as before |
| W7 | Asteroids of an untouched run against their f64 reference over 100 years: half of them, and 99% | no more than 1.1 times what the kernel does today with four giants from the table | Nothing gets worse |

Reported, not judged: what it does to the asteroids that the small planets do not pull at them, and how long all this takes.

## What came out

Judged with the program of commit a3d46c5, which holds the limits. All raw output: [whole-system-results.txt](whole-system-results.txt).

| | Result | |
|---|---|---|
| W1 | Kilometres off, by years from the start. −3.7: Mercury 681, Venus 346, Earth 230, Moon 68, Mars 76. 10.2: 1,853, 939, 597, 229, 268. 45.5: 2,137, 4,272, 2,607, 960, 879. −100: 5,993, 9,141, 6,069, 2,173, 2,356. 100.2: 7,390, 9,397, 5,955, 2,097, 2,132. 149.4: 26,867, 14,022, 8,536, 3,158, 3,973. Jupiter to Neptune: at most 1,623 | **held.** At 149 years Mercury is 90% of its limit off |
| W2 | Over 10,000 years energy stays within 1e-12 and spin within 7e-13 | **held** |
| W3 | Star, slow Jupiter, heavy Jupiter: every planet and star within 0.1 km, the Moon within 18 km. **Second Sun: Jupiter 2.4 million km off, Mercury 35,000, Earth 166,000, others 2,000 to 540,000** | **three held, one missed** |
| W4 | Mercury 0.3069 to 0.4673 au, the Moon 356,395 to 406,714 km | **held** |
| W5 | The hash of a run with throws, a gone Sun and a hit has the same number in debug and release, and so has the older test of the giants' path | **held** |
| W6 | Tests on 40 ways to and fro, at ticks in the middle of steps, and undo | **held** |
| W7 | 100 years, 1,500 asteroids: half within 1,128,000 km and 99% within 3,705,000, where the run with four giants has 90,000 and 1,073,000: 12.5 and 3.5 times as much | **missed** |

**Why the second Sun missed.** It pulls the Moon off, and that falls into the Sun after 1.2 years. Here it is then part of the Sun. The reference knows no sizes, and there the Moon comes out on the other side. I had not thought of that when I set the limit. Tried afterwards, so no judged result: a reference that also puts it into the Sun is 200 times nearer, Jupiter 11,650 km, Earth 2,130, all others under 1,800. What is left is still over the limit. Jupiter passes the second Sun closely, and the reference joins at the end of its own step and not when they touch.

**Why the asteroids missed.** My reference let the small planets pull at the Sun and not at the asteroids. That is neither what happens nor what the kernel does, which leaves out both, and it makes every asteroid start 0.1 m/s off. Measured afterwards, so no judged result, in thousands of kilometres for half and for 99% of the asteroids after 100 years:

| | Four giants, as before | All planets |
|---|---|---|
| against f64 that leaves out the same | 90, 1,073 | 90, 1,072 |
| against f64 where every planet pulls | 1,185, 5,985 | 925, 4,578 |

So nothing got worse for the asteroids, and they are still about a million kilometres from the truth after a century because Mercury to Mars do not pull at them. That is a sixth of a degree on their orbit. It was so in every version before. **For a player:** seen from where the whole belt fits into the picture, a million kilometres is about one pixel, and it takes a hundred years of the run. Nobody can see it. But the game must not be used to say where a real asteroid will be in fifty years. To count the small planets into the mass of the Sun, and the Sun's place as that of all of them together, should take most of it away. Not tried.

## Files from others

A review of the first commit found two ways in which a saved run could stop the program, and the test for them found a third. All three held:

1. **Endless work.** Bodies much too small for their mass could circle each other so fast that one day took minutes. Now the parts that are tried are counted: 10,000 in one day of the bodies, 40,000 in one step of the asteroids. Beyond that the file is refused, or a live run ends with a message, always at the same place. Whoever steps or draws waits 8 ms at most, plus the day that is being worked out. And size and mass must fit each other: something at the surface may not go round in less than six minutes. The Earth has 84.
2. **A crash.** The bodies that pull at asteroids went through a constructor of the ring's that takes eight at most, and a new file may hold twenty.
3. **An endless loop.** A record says what ended by itself. If such an entry named something that never happens, and the player did something later, the replay waited for ever. Now the run is stopped as one that does not go as its record says.

Tests: files with 9 to 20 heavy bodies; 16 pairs at the least size that is let in; every seventh cut; 300 files with changed bits, and 300 more whose checksum was made right again. Ten of those could still be opened, because what was changed does no harm.

## The hand, hits and what is told

- **Help me hit it** looks for the speed with which a throw hits what it points at, with the days of the run itself. Two first tries failed. A straight line between two days can go through a planet that the real way passes, so it now asks by how much the throw would miss from a day or two before. And one correction is not enough where the target moves and is pulled at, so it learns from each try (Broyden's rule). A target that moves on may change a throw by its own speed, at most by all of the throw.
- **Hits were told too late.** The record knows of a hit when the asteroids' step ends, up to 65 days after it. Beside a planet, where time runs in hours a second, the planet was gone and nobody said a word. Now it is told when the picture shows it.
- The flash is drawn over the picture where the two touch, and grows with the energy. It is not worked out, and the panel says so.

## Taking in the Sun and the smooth frames

Merged on 24 December 2026, 20:40: `claude/sun-in-game` 8ce2528 and `claude/smooth-frames` cde3e74. What the tests found:

- A double click on the Sun now goes to the Sun whatever lies over it. It also went to a Sun that had been put away. Mended.
- The new Sun close by is made for our Sun, down to its colours. With eight times the mass it was a grey-green wall. Another Sun is now drawn as every star is, blue or red by its mass, and as large as the player makes it. It has no eruptions.
- The numbers at the Sun took it to be as large as ours. A heavier one is larger. Mended.
- Three older tests did not know that a tick is 64 times finer or that a new run is of the new kind. Their numbers did not change: the giants' path of an old run has the hash it had before.

**Old files.** Two runs that release candidate 0.4-b saved on the built-in AMD graphics are kept beside the tests. Their bodies end as they did, on any card, and on the card that made them the asteroids do too, to the last bit. Not checked: an old file whose asteroids were made on an NVIDIA card. The older program says of a new file that it does not know its format version.

**The whole suite of the window's program** (belt, flight, Sun; each test in a process of its own, without a window) found two more things. My new words under the picture said that the asteroids are shown where they were, but they are where their orbits put them: mended. And a dot's middle is up to 0.127 pixels off by where in a pixel it falls, for every body and also for the Sun that nobody touched; the test asked for 0.1 and had only looked at one place for each. Dots are now held to 0.15, discs to 0.1 as before.

## Frame times

Limit from the task: 2560 x 1440, the real belt of 1.46 million, all bodies and three thrown stars, 99% of the frames under 16.7 ms and none over 33. Measured on the RTX 5060 Ti with `frame_times_of_throws`, which draws whole frames into memory and waits for the card after each:

| | Median | 99% | Longest |
|---|---|---|---|
| Three stars, a year a second | 1.4 ms | 3.8 | 13.1 |
| 20 years a second | 1.9 | 3.8 | 5.1 |
| 200 years a second | 13.0 | 16.2 | 16.9 |
| A world in the hand, with its coming way worked out | 2.6 | 3.3 | 5.2 |
| All 4,600 frames | 1.5 | 13.9 | 16.9 |

**Held**, one frame of 4,600 was over 16.7. Not in it: the window, the monitor, and what else a PC does. The first 300 frames, in which kernels and pipelines are made, were left out.

## Open

- Asteroids do not feel the small planets (W7).
- No moon but ours is a body. Saturn's, Jupiter's and the others are drawn, and go where their planet goes.
- Nothing is torn apart, no blow is worked out, no tides, no relativity.
