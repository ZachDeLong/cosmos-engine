# Version 0.5 without switches: how a player finds it, and how long they wait

30 December 2026 · Claude · `claude/for-players` · exploratory (Tier 2), no accuracy claim

**Question.** Breaking worlds, the star of gas and a system of one's own all sat behind switches. Can they be on for everybody without old saves changing, without a wait that nobody explains, and without costing anything where nothing breaks?

## How it was

RTX 5060 Ti, `--belt known --break-worlds`, 2560 × 1440, hidden recording, the program as of `216ec7cb`. "Cold": a program file under a name the driver has never seen. The time is from the first line of the program to the frame in which time begins to run and something can be thrown.

| | Cold | Warm |
|---|---|---|
| Time begins | 15.7 s | 4.2 s |

The asteroids are not what takes so long. One thread makes 20 kernels, one after the other: five for each number of heavy bodies from 7 to 10. Time only began when all 20 were there. A recording counts every picture as a sixtieth of a second, however fast it was made, so on the film the same wait looks like up to a minute.

## What must hold

Written and committed before the runs that judge it.

**Old saves**

| # | What | Bound |
|---|---|---|
| 1 | A run saved by 0.4 (file versions 1 to 3), opened now | worlds join in it, also if somebody plays on; same bodies to the last bit; saved again, the same version |
| 2 | A new run, saved and opened | it says that worlds break, and they do |

**The wait**

| # | What | Bound |
|---|---|---|
| 3 | Start straight among the planets, warm: until something can be thrown | 3 s |
| 4 | The same, cold | 8 s |
| 5 | From the ring, after 30 s there, warm: from the click until something can be thrown | 1.5 s |
| 6 | The same, cold | 4 s |
| 7 | The Moon meets the Earth and its pieces are not ready: how long time stands, warm / cold | 0.5 s / 4 s |
| 8 | Any wait over half a second | words on the screen that say what is waited for |
| 9 | A throw before all is ready | either not possible, with a word why, or it breaks as later. It never joins without a word |

**Where nothing breaks**, against `216ec7cb`, both warm, one after the other

| # | What | Bound |
|---|---|---|
| 10 | Ring, planets, belt: median time of a frame | within 0.3 ms |
| 11 | Stops over 50 ms after the first two seconds in a place | none that were not there before |
| 12 | Memory on the card | named; no bound |

---

## How it is now

**Which runs break.** The file version alone says it: version 4 breaks, versions 1 to 3 join. 0.4 only wrote 1 to 3, so nothing had to be added to old files. Somebody who goes on with an old run stays in a world where they join, and the panel says so. "Start again" makes it a run of today.

**What is made ahead.** At the ring, once the ring has all of its own kernels, several threads make those of the planets ([`ahead.rs`](../../crates/cosmos-viewer/src/ahead.rs)). Then one thread has the driver compile what a hit needs, once and for nothing. Among the planets the same goes on beside the pictures. Time begins with the first 10 of the 20 kernels: those for the bodies that are there and for one more.

**While time waits** for two worlds to be ready, the screen says "They are about to hit. Getting the pieces ready…". If they cannot be made, the two join, and that is said too.

## What came out

30 December 2026, RTX 5060 Ti, a real window of 1920 × 1080 beside the screen, clicked through with posted messages, nobody else on the card and no compiler running. "Before" was measured in a hidden recording of 2560 × 1440.

| # | What | Bound | Came out | |
|---|---|---|---|---|
| 1 | A run of 0.4 | joins, same bits, same version | so, in the tests `in_a_run_of_old_worlds_join` and `only_a_new_run_has_worlds_that_break` | hit |
| 2 | A new run | breaks | so | hit |
| 3 | Straight to the planets, warm | 3 s | 2.2 to 2.6 s (before: 4.2) | hit |
| 4 | The same, cold | 8 s | 5.0, 5.1 and 5.7 s (before: 15.7) | hit |
| 5 | From the ring after 30 s, warm | 1.5 s | 0.7 s | hit |
| 6 | The same, cold | 4 s | 0.7 s | hit |
| 7 | Time stands before the hit: "The Moon falls on the Earth" | 0.5 s warm, 4 s cold | 0 and 0 s | hit |
| 7 | The same: the Moon put right beside the Earth in the first second | 0.5 s warm, 4 s cold | **3.9 and 6.6 s** | **missed** |
| 8 | Waits over half a second | words | all of the above have some | hit |
| 9 | A throw before all is ready | never joins without a word | it waits and then breaks | hit |
| 10 | Median time of a frame, before and now: ring | within 0.3 ms | 0.94 and 0.95; 0.95 and 1.00 | hit |
| 10 | The planets from afar | within 0.3 ms | 1.03 and 1.07; 1.25 and 1.12 | hit |
| 10 | Beside the Earth | within 0.3 ms | 1.26 and 1.31; 1.30 and 1.33; 1.29 and 1.34 | hit |
| 11 | New stops over 50 ms after two seconds | none | none in these runs | hit |
| 12 | Memory on the card that the program asked for | named | ring 573 to 599 MB, planets 743 to 760, beside the Earth 835 to 852 | |

Runs of 30 s, before and now in turns. Those during which a compiler ran do not count, as always: one pair at the ring, one among the planets, and all of a round that began as others started building. In that one there were stops on this branch, up to 0.5 s; the round before it and the two after it had none.

**The miss.** The two worlds come to rest as pieces before they are shown, and that is 3.7 s of work for the card whatever one does. Giving it six times as much of the card at once made it no faster (3.8 s), and pictures took 90 ms meanwhile, so that was taken out again. A hand that throws from near has to wait for it, with the words above. What could help: begin while the thing is still in the hand and its line already ends in a world.

**Found while playing it through.** The list "Try this" stood in front of the Moon as it came down, so it folds while worlds break. A planet behind the buttons at the top had no name, because that row is longer now. It has one at the edge now, with an arrow, as those outside the picture have.

The driver compiles what a hit needs in 3.0 s cold and 0.7 s warm. That is over before most players click anything.
