# Going back, saving and replay for the belt

22 December 2026 · Claude · `claude/belt-replay` · exploratory (Tier 2), no accuracy claim · for [ADR-052](../../decisions/ADR-052.json)

**Question.** Can a player throw a star at the belt, go back to just before that, and throw it another way? Can a run be saved, and does it end in the same bits when it is opened again? **Short answer: yes to all but the last. A long run need not end in the same bits.**

**Earlier work.** The ring does all of it by replaying its record from the start ([ADR-041](../../decisions/ADR-041.json)). The belt's numbers do not depend on how steps are put together ([ADR-051](../../decisions/ADR-051.json), [note](orbit-kernel.md)), and a ring's do.

## Do the planets repeat to the bit?

**Yes, and they did before.** 6,000 steps with two stars, a mass changed, Jupiter dropped into the Sun: the hash of the whole path is the same in debug and release and in every process ([test](../../crates/cosmos-reference/tests/belt_path.rs)). Their steps use only `+ - * /` and square roots. How long a step is follows from the bodies alone.

**The start did not have to.** It used the platform's sine and logarithm. On this PC those give the same bits in both builds, but the last bit differs from another good library in 15 to 18% of sines and cosines, 7% of logarithms and 10% of exponentials. A Windows update could have made every saved run unplayable. The start now uses our own (`detmath`). Made-up belts therefore differ in last bits from those in [orbit-kernel.md](orbit-kernel.md); no study there depends on which asteroid is where.

## What was built

- **The record and its file:** `cosmos_core::belt_run`. The start and what the player did, each with its tick. No frames, no speeds, no batches.
- **The run:** `cosmos_reference::belt_run`. It is the only way a belt is stepped or changed. It is generic, so its logic is tested with the kernel's twin on the processor.
- **On the card:** `cosmos_gpu::belt_run`. Kept moments, their memory, and a hash of all asteroids.
- **The window:** `belt_mode`, `belt_bar`. The bar shares its line with the ring's.

**Which moments are kept** changes only how long going back takes. The start is always kept. Another one is kept when getting there from the last would take 4 billion asteroid-steps, and just before a throw when it would take 0.4 billion. When there is no more room, the one goes whose loss makes the longest way shortest; one before a throw counts eight times.

**Different from the ring:** playing on after going back shows again what came after. Only something new drops it, or the button "Go on without it".

## What I saw

Raw output: [belt-replay-results.txt](belt-replay-results.txt).

**The same bits, in short runs.** A star is thrown in, made heavier, Jupiter is moved, the star is taken out. The hash of all asteroids is the same live, replayed from the file in other batches, in a new process, and after going back and forth to seven places, at 100,000, 1 million and 10 million. At 50 million it is the same after going back and to the end again.

**What it costs,** RTX 5060 Ti, 16 GB. A star thrown in year 10, the run is in year 40:

| | 1 million | 10 million | 50 million |
|---|---:|---:|---:|
| The belt on the card | 0.05 GB | 0.4 GB | 1.7 GB |
| Moments that may be kept | 24 | 20 | 4 |
| Kept by year 40, and their memory | 1, 0.07 GB | 2, 0.7 GB | 4, 6.7 GB |
| Back to just before the throw | 4 ms | 3 ms | 13 ms |
| From there to the end again | 38 ms | 0.41 s | 0.73 s |
| Longest way to anywhere else | 42 ms | 0.40 s | 0.68 s |
| Keeping a moment, in new memory / in old | 20 / 0.3 ms | 11 / 2 ms | 43 / 15 ms |
| Making the belt, when a file is opened | 0.3 s | 1.5 s | 7 s |

- **28 bytes an asteroid are 34 on the card.** Buffers are rounded up and packed in pages. The budget counts 34: at most 7 GB for all moments, and 1 GB is always left free. A card with 6 GB free after the belt keeps 2 moments at 50 million, one with 2.5 GB keeps none.
- **Files are small:** 399 bytes with one throw.
- **Forged files:** of 200,000 with random bytes and a checksum that fits, 88,379 were taken as valid runs, and the rest refused. None crashed or took much memory.

## Long runs are not the same to the bit

[`belt_rounding`](../../crates/cosmos-gpu/examples/belt_rounding.rs) takes the same four steps from the same state again and again, with 1 million asteroids, 98,000 of them about a star. After some seconds the card gives another result for about a third of a second, or for good, and always the same one ([output](belt-replay-results-2.txt)):

- About 8,900 asteroids of a million differ, nearly all on orbits about the Sun and nearly all by one in the last place.
- With each of 1 to 8 bodies, drawn and not drawn, and in the pass that a change of the bodies starts with.
- **Whole runs:** three of 60,000 steps from one start. The second and third are the same as the first for 38,500 steps, and then not.

So the driver has two versions of the kernel and changes between them. My tests did not see it because they end after 211 steps. The other result first came after 4,000 to 16,000 steps, or 1 to 5 seconds without a pause. The window takes about 6 steps a second at one year a second, and up to 64 times as many while a star is close. I do not know whether steps or time bring it on, so not when it begins there either.

**What I tried.** Every product, then every sum as well, was passed through whole numbers that no compiler can see through, and the library functions were replaced by polynomials (`claude/belt-pins-trial`, with a test that counts what is left free: from 157 products to none that rounds). The card still gives two results, and the same two in both trials: 7,845 asteroids. So fusing and reordering are not what differs. **Left are 89 divisions and 35 square roots** (in the kernel for two bodies), which Vulkan lets a driver round loosely. Next would be to take the driver's result as a first guess and correct it with one fused step, so that both versions come to the same number. I have not tried that.

**What it means.** The record is exact: the same throw at the same step. The planets are exact, because the processor steps them. The belt looks the same, and in a long run some asteroids are elsewhere. Going back to a kept moment is exact, and what is stepped again from there may differ in the same way.

## What it does not show

- **Rounding is not pinned.** Nothing in CubeCL or naga forbids a driver to fuse a product with the sum behind it, or to change their order, and another kernel of ours was caught doing so from one time to the next. Whole numbers do not contain it: on the processor, fusing changes what is stored after a single step for 3.7% of the orbits at home, and for 98% with a star near ([test](../../crates/cosmos-reference/src/belt.rs), `fusing_shows_in_what_is_stored`; a review counted 3, 84 and 97%). So a replay would rest on the driver making the same choice every time, and it does not: see below.
- **Other cards.** The same bits are promised only on the same card and driver with the same build. The file holds a hash of its end, and the window says so if a replay ends otherwise. That message has only been seen with a forged hash.
- **`validate gpu` as one command.** Its test programs were run one by one. All pass but one test that compares the program with git; I had committed in between, and with the final build it passes too. Its accuracy comparison was not run.
- **Whether it feels right.** Nobody has used it by hand yet.
- **Long runs.** The longest in a test is 250 years. The bar is a straight line from the start, so in a run of a million years a throw is a point.

## Faults found on the way

- **A seek to the end while already there ran on and added to the record.** The test for going back and forth never finished. Seeks can no longer add anything.
- **Two bodies almost in one place** could make the planets' steps so small that a step takes hours. A review of the first commits found it. Such a start or change is refused now. If bodies get there by themselves, a step is given up after 10,000 parts and the run ends there, at the same step however it is played.
- **The belt's blocks came in any order** from the three threads that make them. No asteroid was wrong, but the hash would have differed from run to run.
- **What is let go jumped.** The picture is up to 65 days later than the step at which a body is put in. It is now put in where it was that much earlier.

**A fresh review** replayed 16,745 random runs with 367,509 changes on the processor, all the same, and found these in the window and at the edges. Each has a test now that fails without its fix:

- "Open and replay", the counts, and going back with no moment kept crashed the window: they put in another belt between drawing one and painting it. My tests called the parts and never a whole frame.
- The mass slider showed a merged star of 3 Suns as one of 2. The review expected this to get into the record as a change; it did not, because egui clamps before it compares.
- Two stars thrown within one step started in one place and became one. The second now follows the first, and nothing can be put on top of another body.
- After a jump to the end of a file its hash was not compared.
- 65,536 changes at one tick ran in one call. They count as steps now.
- Leaving kept the belt's memory. It is given back, and `Run::allow` can give moments back while a run goes on.
- One submission did the same amount on every card: 2 seconds on one 50 times slower, where Windows resets the driver. It starts small now and follows measured time.
- The card's tests at 100,000 and 1 million never went back to a moment from the middle of a run, although [the first results](belt-replay-results.txt) say so. They do now, with submissions of any size ([second results](belt-replay-results-2.txt)).

**Next.** Divisions and square roots, as above. Zach tries the window. Then the real belt and planets by date, which are another kind of start with a version of its own.
