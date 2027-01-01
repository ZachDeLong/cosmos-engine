# No freeze: the first update after 0.4

Branch `claude/no-freeze`. Not in 0.4. All numbers and how they were measured: [OPTIMIZATION_RUN.md](OPTIMIZATION_RUN.md).

## What you notice

- **Throwing moons doesn't freeze the picture anymore.** On a first start with 10 million particles it used to hang up to half a second, about 15 times over seven moons. Now the longest is under 0.1 s, and that's while the program loads.
- **The ring itself still stops for a moment** when a new moon needs something the card hasn't made yet. About 1 second in all over seven moons, before it was almost 2. You can still look around and click while it does.
- **A new moon can wait a moment before it goes in.** If that takes longer than 0.3 s there's a small arc going around it. Undo takes that moon back first.
- **The second start is smoother too.** The longest hang at 10 million was 0.13 to 0.18 s, now it's about 0.02.
- **Opening the solar system doesn't hitch anymore,** and neither does changing how active the Sun is, or only just.

What stays the same: how it looks, the physics (a compared run is the same to the last bit) and the size of the download. With 50 million particles and moons it takes 50 to 70 MB more on the card.

What it doesn't fix:
- A moon that's still waiting isn't in the file if you save right then.
- On a slow PC a click on a card, like "See the ice up close", can still get lost. That's in 0.4 too. There's a plan for it.

## How it works

Every number of moons needs its own programs on the card. The window used to make them at the moment they were needed, and showed nothing new until they were done. Now up to three threads make them ahead, beside the window, the soonest needed first. If one isn't there yet, the ring or the new moon waits, not the picture. Why several threads may do that on one device: [KERNEL_THREADS.md](KERNEL_THREADS.md).

The Sun's loops and the known asteroids went to the card in one piece of 40 to 60 MB. They go in small pieces now.

## What is checked

| What | Where | Result |
|---|---|---|
| Three rounds at 1, 10 and 50 million, cold and warm | RTX, before the branch came onto 0.4 | No picture over 100 ms, before up to 17 of them |
| Throws, undo, time, saving and opening at random | Built-in graphics 5,460 rows, RTX 200 | No moon lost, nothing refused |
| Closing in the middle of it, roughly | Built-in graphics, 100 tries | No fault |
| 48 test programs | RTX, before the branch came onto the newest release state | All pass |
| The viewer's own tests | RTX, one release commit before the branch's present base | 564 of 565. The one that failed is a test of throws at the Sun that f57637ea has changed since |

The random test found five ways in which this branch could lose or refuse a moon. All are mended.

## What is open

1. The three rounds on the RTX again, on this branch as it is now, against candidate 12.
2. The viewer's tests and clippy on the last commit.
3. 50 rough closings on the RTX, only when nobody is at the PC.
4. Ten openings of the solar system, the Sun, and keys and buttons at random, on the RTX.
5. Vulkan's validation layers. They aren't installed, so the threads are argued for and tried, but not checked by them.

## For whoever merges it

It touches files that others work on too: `belt_mode.rs` (how the belt's kernels and asteroids get to the card), `sun_extreme.rs`, `sun_near.rs`, `sun_mode.rs` and `sun_film.rs` (loops in pieces), `hand.rs`, `card.rs` and `frame.rs` (when the ring is full), `door.rs`, `sim.rs`, `deeds.rs`, `rewind.rs`. Nothing in `belt_mode/flying.rs`, `flight.rs` or the maps. The change to CubeCL is described in `third_party/README.md`.
