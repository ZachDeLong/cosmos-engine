# Gravity and neighbours leaf by leaf

1 January 2027 · Claude · `claude/cosmos-gpu-performance-0edb9f`, from 0.5.0 (`ff041f74`) · exploratory (Tier 2), no accuracy claim

**Question.** Where does the time of a crash go on the card, and can it be much less with the same physics? If so: more pieces, or a faster clock. Nothing is switched over by this note.

**Earlier work.** [Three times the pieces](gas-fast.md) and [is the gas real?](gas-true.md): theta 0.5 with quadrupoles for judged crashes, 0.7 in the game.

**Where it went.** Gravity took 64 to 81% of a round. All 64 pieces of a bunch looked at every box of the tree and each summed up every far box itself.

**What changed.**

1. *Neighbours* (density, pressure), for everyone. Each thread looks at a box of its own for the whole bunch, and a quick check sorts out the real neighbours before anything dear is done with them. The neighbours are the same, so only rounding differs. Periodic boxes keep the old walk.
2. *Gravity*, only with `Law::quick`, off by default (`shaders/cosmos-gas/src/group.rs`). A far box is expanded once about the middle of a leaf of 16 pieces (Dehnen 2002), 16 threads share the boxes, and each piece takes its share at the end. What is left out of each box is bounded by a share (`off`) of the least pull on the leaf's pieces one step before (after Dehnen 2014). Scattered leaves sum up by piece. Near pieces go through shared memory, four at a time.
3. Lists are in the same order every time. My first version let threads race, and `the_moon_stays_round` caught it: two runs were no longer the same to the last bit. The new test `twice_the_same` holds both ways to that.

**What I saw.** RTX 5090, rented, warmed up for a second before each timing. All numbers: [results](gas-leaf-pull-results.txt). Repeat with `cargo run --release -p cosmos-crash --example ab -- STATE.bin quick=1`.

Seconds for 0.1 of time in a real run, old against quick gravity:

| Pieces | 0.5.0, theta 0.5 | quick | | 0.5.0, theta 0.7 | quick, off 0.025, wide 0.05 | |
|---|---|---|---|---|---|---|
| 80,000, one world at rest | 0.0450 | 0.0322 | 1.4× | 0.0334 | 0.0207 | 1.6× |
| 100,000, two worlds | 0.0626 | 0.0331 | 1.9× | 0.0458 | 0.0242 | 1.9× |
| 300,000 | 0.1927 | 0.0887 | 2.2× | 0.1275 | 0.0656 | 1.9× |
| 1,000,000 | 0.8140 | 0.3088 | 2.6× | 0.5000 | 0.2364 | 2.1× |

Gravity alone with a million pieces, all awake: 24.4 to 7.1 ms. The neighbours alone (gravity as it was) give 6 to 9% of a run. One, three and six hours into a crash with 300,000 it is 1.6×, 1.6× and 1.8×. A whole crash of 24 hours with 300,000, looked at every 6 or 12 hours: 214 to 218 s before, 121 to 127 s now (1.7×, six orientations). Looked at every hour the gain is smaller, 1.1 to 1.2× with 100,000 and 200,000, as the looking takes the same time as before.

Error of the pull against the sum over all pairs (4,096 pieces, double precision):

| Pieces | 0.5.0, theta 0.5: rms, 99%, most | quick | 0.5.0, theta 0.7: rms | quick, loose |
|---|---|---|---|---|
| 80,000 | 2.4e-4, 5.9e-4, 4.3e-3 | 1.9e-4, 4.3e-4, 1.5e-3 | 1.1e-3 | 5.5e-4 |
| 100,000 | 1.46e-4, 4.7e-4, **1.2e-3** | 1.44e-4, 4.3e-4, **1.5e-3** | 6.4e-4 | 4.7e-4 |
| 300,000 | 2.2e-4, 5.5e-4, 2.3e-3 | 1.7e-4, 3.9e-4, 6.9e-4 | 9.4e-4 | 5.6e-4 |
| 1,000,000 | 2.4e-4, 5.7e-4, 3.6e-3 | 2.0e-4, 5.1e-4, 7.4e-4 | 9.7e-4 | 5.9e-4 |

Crashes, 24 hours each, 0.5.0 against quick gravity:

| | 0.5.0 | quick |
|---|---|---|
| Classic, 100,000, four orientations: disc in Moons | 1.34, 1.26, 1.40, 1.34 (mean 1.34) | 1.40, 1.24, 1.31, 1.40 (mean 1.34) |
| the same: gone, in Moons | 0.30, 0.42, 0.25, 0.47 | 0.23, 0.49, 0.38, 0.41 |
| the same: angular momentum off by at most, at 6, 12 and 24 hours | 0.075% | 0.069% |
| the same: energy off by at most, of the blow | 0.14% | 0.14% |
| Head-on, 100,000: energy | −1.42% | −1.49% |
| Graze, 100,000: energy, angular momentum | −0.02%, −0.22% | 0.00%, +0.22% |
| Classic, 200,000: disc | 1.10 | 1.29 |
| Classic, 300,000, six orientations: disc | 1.08, 1.16, 1.06, 1.19, 1.11, 1.46 (mean 1.18, spread 0.15) | 1.25, 1.03, 1.01, 1.18, 1.20, 1.32 (mean 1.17, spread 0.12) |
| the same: angular momentum off after 24 hours, mean and most | 0.042%, 0.095% | 0.071%, 0.113% |

The first pairs with 200,000 and 300,000 both gave more disc with quick gravity, so I ran five more orientations with 300,000 after seeing that. The means agree.

Tests: 83 of 83 pass with the new neighbours and the old gravity, and again with quick gravity set as the standard everywhere; 82 of 82 on 0.5.0 (the new one is `twice_the_same`). The six slow tests of `remnants` and `planet` pass on 0.5.0 and with quick gravity everywhere. The slow one of crash `known` was not run.

**What it does not show.** One card only; nothing was run on the RTX 5060 Ti or on built-in graphics. `off` and `wide` were chosen on the four states of the tables. With 100,000 pieces the worst 1 in 1,000 are slightly worse than before. Angular momentum drifts somewhat more with 300,000 than before, inside the bound of 0.5%; six runs each can't say if that is real. Energy was not worked out with 300,000. Gas at theta 0.6 was not timed by itself, and the test suite for stars and planets took longer with quick gravity (166 s, against 145 s on 0.5.0 and 126 s with only the new neighbours), so it may not pay there. Crashes with strength passed their tests but were not timed.

**Not explained.** In one version of `group.rs`, clearing the marks at the end of a turn instead of at its start gave wrong pulls, though both should do the same. Look there first if another card gives wrong pulls. `the_moon_stays_round`, which once failed on 0.5 without a reason found, passed 20 of 20 before and after, so nothing is known about that failure.

**Next.** Try both on the RTX 5060 Ti. Then a Tier 3 study if quick gravity is to become the standard for crashes: fresh states, not these. After it, density and pressure are half of what is left.
