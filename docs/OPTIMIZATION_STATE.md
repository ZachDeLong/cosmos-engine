# Optimization run: state

26 December 2026. Branch `claude/no-freeze`, for right after 0.4. In short: [NO_FREEZE.md](NO_FREEZE.md). Details and numbers: [OPTIMIZATION_RUN.md](OPTIMIZATION_RUN.md).

## What holds
- Kernels in play come from up to three threads beside the window. RTX, three rounds each at 1, 10 and 50 million, cold and warm: no picture over 100 ms, before up to 17. Measured before the branch came onto today's release.
- No moon is lost while its kernels are made: 5,460 random rows without a fault on the built-in graphics, and 200 on the RTX.
- 100 rough closings on the built-in graphics without a fault.
- Opening the solar system: no picture over 33 ms in ten openings, before one in each. The Sun's loops go to the card in pieces.

- The viewer's tests on the RTX, one release commit before the present base: 564 of 565. The one that failed is a test of throws at the Sun, changed since by f57637ea.

## What is open
- The viewer's tests and clippy on the last commit.
- Everything that needs a window, until the PC is free for it: three rounds at 1, 10 and 50 million, ten openings of the solar system, the Sun, 50 rough closings on the RTX, keys and buttons at random, and hole then ice on 33e47264.
- Validation layers: not installed, so the threads are argued for (KERNEL_THREADS.md) and tried, not checked by them.
- A click within one picture can be lost on a card. Older than this branch; proposal in the plan, 2.1c.
- A moon that still waits is not in a saved file, nor in a run that "Start again" keeps.
- With more than ten pulling bodies in the belt a picture can still wait for a kernel.
- A more active Sun: pictures not compared. The built-in graphics is about six times slower in some runs, not explained.

## Next step
Build the last commit, then the window rounds, then hand in with their numbers.
