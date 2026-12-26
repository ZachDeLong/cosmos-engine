# Loading large rings

A ring of more than 1 million particles is made on threads of its own. The ring on screen goes on meanwhile and can be used: turn it, throw the moon, save the run. A box at the top says how far the new ring is. **Cancel** or Esc stops it.

Before, the window stopped until the new ring was there.

## Times

From picking a size, starting from 1 million, until the new ring is on screen. RTX 5060 Ti, Ryzen 7 9700X, 1600×960, three runs each, before and after in turn. Another program used half of the processor all the time. With less of that, 50 million took 1.1 s and 100 million 2.1.

| Particles | Before | Now | Longest frame before | Longest frame now |
|---:|---:|---:|---:|---:|
| 10 million | 2.0–2.1 s | 0.3–0.8 s | 2.0–2.1 s | 35–54 ms |
| 50 million | 8.9–9.1 s | 1.2–1.4 s | 8.9–9.0 s | 45–53 ms |
| 100 million | 17.7–19.2 s | 2.4–2.7 s | 17.7–19.2 s | 54–82 ms |

The longest frames are the first two, while the new ring's memory is taken. In a run where I looked at each, all later ones stayed below 15 ms. Once the new ring is there, one or two frames take 40 to 70 ms, because the window's device compiles what it needs then. The 0.8 s at 10 million was the first run of a new build, which had to wait for its kernels.

[All results](../research/notes/loading-results.txt).

## How it is made

The ring is the same to the last bit as before: same seed, same bytes on the graphics card, same hash in the run file. The code is in `cosmos_core::blocks` and `cosmos_gpu::loading`.

One thread used to make all particles in ordinary memory, hash them, work out their orbits, pack them and send them:

| Seconds, median of three | 10 million | 50 million | 100 million |
|---|---:|---:|---:|
| Making the particles | 0.21 | 0.97 | 2.04 |
| Hash for the run file | 0.44 | 2.27 | 4.36 |
| Asking for free memory | 0.22 | 0.30 | 0.36 |
| Copying | 0.16 | 0.81 | 1.39 |
| Constants of the orbits | 0.56 | 2.68 | 4.63 |
| Packing | 0.16 | 0.72 | 1.36 |
| Handing over to the driver | 0.09 | 0.54 | 0.91 |
| Waiting for the graphics card | 0.25 | 1.34 | 2.42 |
| **All** | **2.1** | **9.8** | **17.4** |

It also took 2.6 GB of ordinary memory at 50 million. Now all but two of the processor's threads work on blocks of 8,192 particles, and each block goes to the graphics card at once. Asking for free memory no longer takes any time either.

- **Random numbers.** All particles come from one stream, and how many numbers one takes depends on them. So one thread at a time looks ahead for where the next blocks start, which is quicker than making them.
- **The hash** runs over every byte in order, and each byte changes all that follows. But what a block does to it depends only on the last byte of the hash before it, and that in turn on fewer bits still. So blocks work out these few bits first, pass them on, and then add up the rest at the same time.
- **The orbits** are packed with a table for each 8 million ([ADR-044](../decisions/ADR-044.json)). Blocks wait for that table with their corrections only.

Tests compare every word on the graphics card and the run file's header with the old way, for several sizes and numbers of threads. An ignored test does it at 50 million.

## Room for both rings

The driver says how much graphics memory this program may still take. A large ring needs 58 bytes per particle, its saved start included, and 0.7 GB to spare. With solid moons it is 66 bytes. The list of sizes offers a ring as soon as the 58 bytes fit. If the others do not, the ring starts without solid moons, and a message under the list says so. The next ring tries again.

- If the new ring fits beside the old one, the old one stays until the new one is ready.
- If it fits only without the old one, the old one goes first. A ring of 1 million stands in for it, and the box says so.
- If it does not fit at all, nothing changes and a message says how many particles would fit.

On a card with 16 GB two rings of 100 million fit. On one with 8 GB, 25 million and 100 million do not.

If loading fails or is cancelled, the ring on screen stays. If that is the one standing in, the message says "Continuing with 1 million."

Picking another size while one is loading stops the first. At most one ring is on its way, and the next one starts only when the memory of the one before is free again.

## Kernels

A kernel takes up to 0.15 s to compile the first time it runs on a computer, and large rings have about 30. The window waits for whatever its device compiles, so the new ring used to begin with some two seconds of jerks. Now a second device on the same card compiles them while the ring loads, or as soon as the list of sizes opens. The driver remembers them, and on the window's device each takes 5 to 30 ms when it is first used.

Making that second device costs one frame of about 40 ms, once.

Solid moons have kernels of their own. When the new ring comes, the driver knows those for one moon, and the window compiles them one a frame. So the ring's first nine frames took 15 to 120 ms on a busy computer, and the first throw does not stall: it cost one frame of 15 to 17 ms in four runs at 50 million, where a usual one took 6. Adding a second solid moon there takes three or four frames of up to 120 ms.

A ring that stops the spray needs 21 more for one moon, and 85 for any number of moons. Nobody pays for them while that switch is off. Once it is on, the second device compiles them, those for one moon first, and the window takes its own when the driver knows them: a frame of about 0.1 s, and then up to nine of 20 to 90 ms on a busy computer. The first time on a computer these would take 0.3 to 0.5 s and up to 0.4 s without that. The second device then needs 1 to 2 s for one moon and 16 s for all. If a moon hits the ring before it is done, the window compiles what is missing.

## What stays as it was

- Rings up to 1 million are made at once, as before. That takes up to 0.3 s.
- Starting with a large ring from the command line waits for it, but takes the new, faster way. The ring patch, benchmarks and the comparison view load as before.
- Large replays open in the same way as new rings. Their ring is checked against the file's hash before they play.

## Limits

- Giving gigabytes back to the driver holds up every program that uses it, about 25 ms per GB. So a frame takes that long when a large old ring goes.
- Windows counts memory of idle programs as free and moves it out when needed. With 4 GB of another program on the card, putting 100 million in place of 100 million had one frame of 0.4 s in one run and 1.4 s in another.
- Tested on one computer. Only Windows gives the ring's threads a lower priority than the window.
