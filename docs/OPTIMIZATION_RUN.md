# The optimization run: plan

25 and 26 December 2026, for the run after 0.4. Only two small mends of it are in 0.4: the crash between ice and planets, and that the last place clicked wins.

Measured on the RTX 5060 Ti (16 GB, driver 621.47) and on the built-in AMD graphics of the same PC. **Cold**: the driver has never seen the kernel, as on a first start. **Warm**: it has. Numbers in 2.1 and 2.3b are repeated as often as they say; others are single runs. "Read" means: from the code, not measured.

## 1. Ranked plan

Largest gain for a player first.

| # | What | Who feels it | Gain | Effort | Risk | Done when |
|---|---|---|---|---|---|---|
| 1 | **No kernel stops the picture.** Done on my branch | Every new player, because a first start is always cold | See the table in 2.1 | Done | Middle: more threads on the same device | Done, except the validation layers |
| 2 | **The ring moves before its solid kernels are there.** Until the first throw it needs 5 small ones | First start with a large ring | Three threads alone brought it from about 2 s to 0.91 to 1.00 s, which was my goal here. Read: more than half of the rest should go | Small | Low: a very early throw may wait | First ring at 10 and 50 million, cold, stands under 0.5 s |
| 3 | **Three threads make kernels, not one.** Done on my branch | Whoever throws moons in the first minute | RTX, cold, 45 kernels, three rounds: 9.0 to 9.2 s with one thread, 5.1 with two, 3.2 to 3.8 with three. A ring of 10 million stands 0.9 s, before 2.0. Costs about 60 MB more on the card | Done | Low. A processor with fewer than twelve threads gets fewer | Done |
| 4 | **Room on the card: ask first, take it in pieces** | Built-in AMD graphics; cards with 4 and 8 GB | AMD: 384 MB in one piece stops the picture for 100 to 108 ms, and 90 to 100 ms when it is given back. In pieces of 32 MB about 11 ms each, worst 64. On the RTX one piece costs 13 ms at most | Middle | Middle: all maps share this code | AMD: no picture over 33 ms while a map comes or goes. 4 GB: eight moons with eight faces stay within what the driver allows |
| 5 | **Keep the finished text of the kernels on disk** | Everybody, at every start and new ring | Large ring, warm: 2.4 s of work for 45 kernels, 2.05 of it is CubeCL writing the text again. That is the most it can bring | Middle | Middle: an old file after an update. The name must hold program and CubeCL version | Warm, 45 kernels in under 0.5 s, every text equal to a fresh one |
| 6 | **Opening the solar system.** Done on my branch | Everybody who goes to the planets | Ten openings: two late pictures each before, 33 to 41 and 26 to 30 ms. Both gone | Done | Low | Left: the first picture of the new place, 17 to 22 ms |
| 7 | **The Sun's late picture.** Done on my branch | Whoever picks another activity | 6 changes: 12 pictures over 16.7 ms before, worst 77. Now 3, worst 22 | Done | Low | Left: 17 to 22 ms when the new Sun takes over |
| 8 | **The step of a large ring spread over several pictures** | 50 million and more | 100 million: 99% of pictures under 23 ms today, the goal is 16.7 | Large | High: every bit must stay | 100 million: 99% under 16.7 ms, same checksum after 24,000 steps |
| 9 | **Download size** | Slow lines | Only coarser maps help: they are 101 of the 144 MB | Small | The look | Both seen side by side by the owner |
| 10 | **The rare stop of 0.1 to 0.34 s** | Few, rarely | Cause not found | Open end | | See 2.5 |

**My order:** 1, 3, 6 and 7 are done. Next 4. Then 2, which is small but brings less now, then 5, then 8. I would not chase 10 beyond the one test in 2.5.

I left two things out on purpose. The pictures' own shaders take 0.7 to 1.3 s cold on the RTX, but none of it on the window's thread. And the belt's measuring costs 1 ms every 31 pictures, which nobody sees.

## 2. The stops: cause, proof, proposal

### 2.1 Kernels made in play: cause proven, mend works
- **Cause.** Every number of moons has its own kernels. The window's thread made them when they were needed.
- **Proof.** RTX, cold, all 45 kernels of a large ring, no window. On the window's thread: 45 pictures over 33 ms, worst 482. On a second thread of the same device: none over 16.7, worst 10. The kernels are the same.
- **Mend.** A second thread makes them, those needed soonest first. Kernel text is unchanged. Runs with 1, 3 and 8 moons are the same bit for bit whoever made the kernels, on both cards.
- **Faults of my first versions, all mended.** (1) At 10 million and more the window still made three kernels for a ring nobody had touched. (2) A waiting moon stopped the ring, up to 18 s. (3) A saved run in which moons join made the window build kernels. (4) The first small ring waited for kernels and for a needless setup of the window. (5) Found today in the fast plays: whoever switched solid moons off while their kernels were being made had a next moon that waited for ever. And moons that are not solid still had their kernels from the window. (6) **Moons were lost while their kernels were being made**, in five ways: an undo came to the ring in the middle of a moon's arrival, more than eight moons were taken, doing again what was undone left the waiting moon behind, the old record went on and filled its place while it waited in the past, and a change that was undone within one picture was refused. The first came up when I closed and undid roughly, the others in the test at random (2.1b) and in reading for it.

RTX, a new ring from the start screen, "moons" with seven solid moons thrown one after the other, "untouched" without any. Three rounds each, all three shown. Before = the program my branch started from. After = m8, my branch on 48e2c931. **To be repeated** on the branch as it is now, against candidate 12 and the release it stands on.

| Ring | Start | Worst picture, ms | Pictures over 100 ms | Ring stands, s | Memory on the card, MB |
|---|---|---|---|---|---|
| 1 million, moons | cold | 217 / 236 / 203 → **77 / 57 / 56** | 12 / 12 / 11 → **0** | 0.85 / 0.80 / 0.78 → **0.34 / 0.28 / 0.29** | 1048 → 1008, 997, 997 |
| | warm | 112 / 104 / 107 → **54 / 35 / 35** | 1 / 1 / 1 → **0** | 0.39 / 0.38 / 0.36 → **0.08 / 0.06 / 0.06** | 1048 → 964 |
| 10 million, moons | cold | 516 / 425 / 434 → **64 / 82 / 58** | 15 / 14 / 14 → **0** | 1.91 / 1.78 / 1.70 → **0.99 / 0.94 / 0.91** | 1471 to 1487 → 1412 to 1476 |
| | warm | 176 / 134 / 139 → **19 / 26 / 24** | 2 / 1 / 1 → **0** | 0.78 / 0.77 / 0.76 → **0.25 / 0.22 / 0.22** | 1535 → 1443 |
| 50 million, untouched | cold | 137 / 134 / 143 → **64 / 57 / 57** | 2 / 1 / 1 → **0** | 2.25 / 2.20 / 2.23 → **1.00 / 0.92 / 0.91** | 3242 to 3257 → 3183 |
| | warm | 62 / 50 / 50 → **37 / 36 / 36** | 0 → 0 | 1.21 / 1.18 / 1.20 → **0.26 / 0.22 / 0.23** | 3257 → 3183 |
| 50 million, moons | cold | 465 / 454 / 435 → **58 / 58 / 56** | 17 / 16 / 17 → **0** | 1.92 / 1.80 / 1.77 → **0.95 / 0.93 / 0.94** | 3874 to 3891 → 3943 to 3954 |
| | warm | 235 / 219 / 216 → **52 / 37 / 54** | 2 / 3 / 2 → **0** | 1.04 / 0.96 / 0.99 → **0.23 / 0.23 / 0.22** | 3891 → 3944 |

- At 50 million with moons the mend takes about 50 to 70 MB more, everywhere else less.
- **A saved run in which moons join**, to its end, cold, three rounds: worst 231 / 399 / 310 → 94 / 67 / 88 ms, over 100 ms: 13 / 8 / 13 → 0. It stands a little longer: 0.94 / 1.26 / 0.95 → 1.07 / 1.16 / 1.39 s.
- **Solid moons switched off**, 1 million, seven moons, cold, three rounds: worst 576 / 559 / 521 → 83 / 71 / 69 ms.
- One earlier round with one smith at 10 million was bad (139 ms, 24 pictures over 33). Every part of the program was slow in it, so I think something else was busy. It is not in the table, because that was not this program.

- "Stands" is time in which the ring does not move while the view and the buttons go on. The worst picture after the mend, 55 to 94 ms, is the very first one of the program, while it loads.
- **It never hurts.** RTX, m8: 10 cold starts, all fine. 20 fast plays: 18 fine, one honest refusal ("not enough graphics memory for solid moons", at 100 million), and one crash, which is older than the mend (next point). Flying to the planets and to the black hole meanwhile, starting over, saving, opening a saved run, a card busy with something else and a lost card (it ends with a message): all fine. Built-in AMD graphics, m8: the same list without the busy card, no faults; the longest stop was 4 s, on a slow chip.
- **The crash, older than the mend.** Ring, "See the ice up close", then "To the planets" before the ice is there, or the other way round within half a second: the program ended. Candidate 9: 5 of 5 tries. The planets' first frame had to do without the card's thread and had no picture to show. Mended, and in 0.4: the ring stays and turns until the card is free. Built-in graphics, cold, more than 70 landed tries of all five ways, no crash. On a quieter chip the planets came after 2.3 s at most, the hole after 5.3 s, the ice after 4.8 s, and the longest time without a new picture was 0.84 s.
- **The last place clicked wins.** Ice, then black hole, went to the ice in 5 of 10 tries. Mended, and in 0.4 (33e47264). With the kernel work in the build: hole in 10 of 10, and ice in 15 of 15 when it was last. On exactly that commit: 21 landed tries of ice then hole, 20 to the hole; in the other one the button was hidden behind a moon. Hole then ice on that commit is **not settled**: 2 of 5 went to the ice. In the three others the ice's card was already closed or closing, I think by my own script, which clicks the ring twice when pictures are slow.
- **Same bits.** A run saved by candidate 9 ends on the same checksum in both programs, and one saved by mine does too, both ways. RTX, 1 million, seven moons.
- **A waiting moon** has a small arc that goes round it after 0.3 s. Looked at on the built-in graphics.
- **Left.** With solid moons off, two kernels still come from the window, at the start: 42 to 73 ms each, once. Films still make all theirs on the window's thread, by design.
- **Closed roughly.** Throws, undo, new run, leaving the ring and closing the program while kernels are being made, built-in graphics, cold: 50 tries while the start still loaded and 50 with real movements of the hand. No fault; kernels were being made in 48 and 49 of them. Closing takes as long as in candidate 12. **Open:** the same on the RTX.
- **The suite on the RTX:** 48 of 49 test programs pass, built on cacdc987 with the mend. For the last one, the viewer's own, see the state.
- **Validation layers:** not on this PC, and installing them needs the owner's leave. I would ask for it: it is the one check that finds a fault between threads without luck. What the threads touch and why Vulkan allows it is in `docs/KERNEL_THREADS.md`. It names one gap in wgpu that is older than the mend: it waits for the whole device when the window changes size, without a lock on the queue.
- **Not explained:** the built-in graphics is about six times slower in some runs than in others. Noted, not hunted. With solid moons off and four moons, one step takes it 0.3 to 1 s, before and after.

### 2.1b Throws, undo, time, saving and opening at random
`no_moon_is_lost_whatever_a_player_does` throws, undoes, does again, goes to another moment, saves and opens at random, while kernels are there or not. After every step each moon waits or is in the record, what is undone leaves the same file as before, and nothing is refused. Built-in graphics, no window: 5,460 rows of 120 turns, none with a fault, among them some 148,000 throws, 75,000 undos and 14,700 saved runs that were opened again. It sees the run, not the buttons and not the picture.

### 2.1c A click within one picture can be lost (older than the mend, not mended)
If pointer, press and release come within one picture, as on slow graphics, the program asks where the pointer was in the last one and takes the click for one on the ring. That closes an open card, and a button on it ("See the ice up close") never gets the click. A button that stays gets it, but the ring takes it too. Shown at the ring in a small test without a window. By the code the planets, the Sun, the hole and the ice ask the same way. **Proposal:** one function that asks by the place of the pointer when it is clicked, used everywhere. In the same test both buttons get their click then and the ring does not.

### 2.2 First flight to a planet
- **Correction.** This morning I blamed ten blocks of asteroids for the reported 37 to 78 ms. Those only come when the file of the known asteroids is missing beside the program, as it was in my folder. A real package has it.
- With the file, opening the solar system had two late pictures: 33 to 41 ms from the asteroids and 26 to 30 ms from the Sun's loops. Both are mended (2.3b), and I think that they are what was reported. I have not repeated the eight flights.
- On the RTX, 384 MB taken in one piece cost 13 ms at most, three rounds. That fits.
- On the built-in graphics it would: the same piece stops everybody for 100 to 108 ms, and in pieces of 32 MB hardly. A flight on that chip is not measured, because my windows stood still there for a while this morning.
- **Proposal:** point 6 first, then point 4 for the weak cards.

### 2.3 The Sun: cause proven, mended
- **Cause.** When another activity is chosen, the loops above the Sun go to the card in one piece of about 60 MB (from the memory given back after it), together with the window's next picture.
- **Proof.** I stopped the work after each part. The late picture came in 15 of 16 changes, also when nothing followed the loops. In the 8 runs with exact times it ended 0.03 to 0.05 s after the loops were handed over. With the loops in pieces of 4 MB it is gone, 6 changes in 2 runs.
- **Left:** one picture of 17 to 22 ms when the new Sun takes over.
- All 49 tests that name the Sun or a star pass on AMD, before the change to the first loops. Pictures: the first second of three films, 180 pictures, is the same to the pixel before and after both changes. I also looked at two of them side by side. That was the Sun as it usually is, not a more active one.

### 2.3b Opening the solar system: cause proven, mended
- **Correction.** "About 15 late pictures, 27 of 27 runs" was wrong for players. It was the made-up belt, which comes only without `known-asteroids.bin`.
- **Cause.** The known asteroids went to the card in one piece of 41 MB, together with the window's next picture. Four seconds later the Sun's loops did the same with 38 MB.
- **Proof: both go away.** RTX, ten openings each, by the button from the ring:

| | Before | Asteroids in pieces | Sun in pieces too |
|---|---|---|---|
| Pictures over 33 ms | 10 in 10 openings | 0 | 0 |
| The picture with the asteroids | 33 to 41 ms | gone | gone |
| The picture with the Sun's loops | 26 to 30 ms, 8 of 10 | 24 to 31 ms, 10 of 10 | gone |
| Worst of all | 41 ms | 31 ms | 22 ms |

- **Left:** the first picture of the new place, 17 to 22 ms, and sometimes one of 17 to 20 ms just after it.
- The asteroids are the same to the bit however they are cut, by a test of its own.

## 3. Rented machines

Mostly no. The stops are about Windows, its driver and one player's first start. A rented Linux machine shows none of that.

| For what | Machine | Hours | Cost at most |
|---|---|---|---|
| Point 8: long runs compared bit for bit while the PC's card is in use | RTX 4090, $0.89 an hour | 15 | $15 |
| Point 4: does the game ask for room correctly on a small, slow card | GTX 1660 (6 GB) or RTX 3060, about $0.05 an hour | 20 | $2 |
| Everything else | none | 0 | $0 |

- **At most $20 for the whole run.** Nothing is needed before point 8 starts.
- The real gain of the 4090 is the queue: this PC has one card for everybody.
- **It does not help with** first starts, stops in the window, the rare stop, or AMD. I found no AMD card in the list of the service with the 4090.
- An 8 GB card under Linux says little about memory under Windows. A borrowed Windows laptop with 4 or 8 GB would be worth more than all of this.
- Prices: the 4090 is from [RunPod's list](https://www.runpod.io/pricing) today. The small cards are from trackers ([GTX 1660](https://flopper.io/pricing/nvidia-geforce-gtx-1660), [RTX 3060](https://computeprices.com/providers/vast/gpus/rtx-3060)) and may be months old. Whether Vulkan runs on those small machines is not checked.

## 4. All kernels and shaders

### 4.1 Kernels (Rust, CubeCL, sent to the driver as WGSL)
Text is the size of the WGSL. "Text" and "driver" are milliseconds for one kernel: CubeCL writing it, and the driver making it. Large ring and solid kernels are from the RTX, all others from the built-in graphics.

| Kernels | For | Special for | Size, KB | Text, ms | Driver cold, ms | Driver warm, ms | Made |
|---|---|---|---|---|---|---|---|
| `wh_solid` (small ring) | Step with solid moons | 0 to 8 moons | 37–85 | 15–40 | 36–204 | 3–6 | ahead, second thread |
| `show_solid` (small ring) | Picture between two steps | 0 to 8 moons | 37–87 | 17–45 | 40–202 | 3–6 | ahead, second thread |
| `wh_solid` (large ring) | Step, with or without picture | moons × 3 forms | 40–184 | 15–118 | 37–672 | 5–17 | ahead, second thread |
| `show_solid` (large ring) | Picture between two steps | moons × 2 to 5 forms, by size of ring | 16–96 | 8–72 | 38–409 | 2–10 | ahead, second thread |
| `wh_polar_compact`, `draw_compact` | Large ring until the first throw | with picture or not, what a close pass does | 12–27 | 7–22 | 22–107 | not measured | ahead, second thread |
| `show_between` | Picture between steps, moons not solid | moons, 4 forms | 14–148 | 7–131 | 22–260 | 2 (one) | first ahead, others one a picture |
| `wh_moons`, `wh_near` | Moons that are not solid | moons, with picture or not | 13–136 | 6–176 | 23–347 | not measured | one a picture, on the window's thread |
| `choose`, `load`, `fly`, `list`, `rank`, `meet`, `settle`, `show` (contacts) | Spray at a ploughing moon | last round or not | 2–42 | 2–26 | 3–43 | 1–5 | ahead, once a moon ploughs |
| `draw_pairs`, `unpack`, `choose`, `judge`, `wipe` (light) | Two writes a particle, from 10 million | orbits or not | 1–11 | 2–8 | 4–21 | not measured | ahead |
| `belt_steps`, `belt_light`, `belt_settle`, `belt_hash` | Asteroid belt | number of bodies | 3–151 | 3–79 | 2–195 | 0–13 | ahead, second thread |
| `rows`, `columns`, `spread`, `load_rows`, `clear`, `solve`, `gather`, `near` (mesh) | Gravity in the patch of ring | size of the grid | 1–44 | 2–23 | 4–46 | 0–6 | while the patch loads |
| `drift`, `gravity`, `reduce`, `scan`, `scatter`, `reorder`, `contacts`, `cover` and others (patch) | Patch of ring, boulder | sorted or not, what is measured | 1–16 | 2–9 | 3–31 | 0–1 | while the patch loads |
| `wh_polar`, `wh_polar_replay`, `reset_closest`, `mark_*`, `reduce_records`, `expand`, `copy_*`, `fill_words`, checksums | Small ring, replay, saving, counts | little | 1–14 | 2–19 | 0–52 | 0–2 | at the start |
| `wh_cartesian`, `wh_polar_x`, `radial_*`, `count_ring` | Research, profile, count of the ring | | not measured | | | | when asked for |

All 45 kernels of a large ring together: 10.6 s cold, 2.4 s warm, with one thread. All 21 of a small one: 3.1 and 0.6 s.

### 4.2 Shaders of the pictures (Rust-GPU, SPIR-V in the program)
Driver time for all pipelines of a place, none on the window's thread.

| Place | Pipelines | RTX cold | RTX warm | AMD cold | AMD warm | The longest ones, RTX cold |
|---|---|---|---|---|---|---|
| Ring and start | 26 | 1.27 s | 0.07 | 1.52 s | 0.07 | `moon_fs` 220 ms, `saturn_ring_fs` 186, `globe_fs` 184, `fly_cs` 137 |
| Planets with the Sun | 42 with those above | 0.69 s more | 0.12 in all | 0.97 s more | 0.14 in all | `noise_fs` 115, `body_fs` 89, `map_fs` 70, `skin_fs` 69 |
| Black hole | 38 with those above | 0.85 s more | 0.10 in all | 1.55 s more | 0.09 in all | `hole_fs` 300 (AMD 654), `move_cs` 223 (AMD 584) |

Files: Sun 702 KB, hole 465, ring and stars 244 to 422, planets 359, patch 215.

### 4.3 Share of a picture
RTX, 2560×1440, no window, middle of 40, milliseconds. Between two steps a picture costs almost as much as a step, so spreading the step (point 8) helps only the pictures that have both.

| Particles | Solid moons | Step | Picture | Step and picture |
|---:|---:|---:|---:|---:|
| 10 million | 0 / 1 / 8 | 1.6 / 2.1 / 2.1 | 1.6 / 2.1 / 2.8 | 2.1 / 2.1 / 2.6 |
| 50 million | 0 / 1 / 8 | 7.4 / 7.9 / 8.9 | 4.8 / 6.8 / 12.6 | 7.3 / 8.4 / 12.6 |

At 50 million with one solid moon the ring alone takes 6.8 to 8.4 ms of the 16.7 that 60 pictures a second allow. The shares of the single small kernels inside a picture were not measured.

## 5. Where things are

- Branch `claude/no-freeze`, on `claude/release-0.4`. The first commit is "No kernel is compiled on the window's thread in play", the rest follow it. Texts: `docs/KERNEL_THREADS.md`, `docs/LOADING.md`.
- State: `docs/OPTIMIZATION_STATE.md`.
