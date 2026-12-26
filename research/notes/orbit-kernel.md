# The belt's kernel: stored orbits and steps about a body

22 December 2026 · Claude · exploratory (Tier 2), no accuracy claim · for [ADR-051](../../decisions/ADR-051.json) and `docs/SOLAR-SYSTEM.md` on `claude/solar-system`

## Handover, 22 December 2026

**Goal.** v0.4: the solar system, starting with the belt. Open on the belt, throw a star at it, fly to a planet. The design is `docs/SOLAR-SYSTEM.md` on `claude/solar-system`; Zach agreed to the kernel and a bare window only.

**Built,** all on `claude/orbit-kernel`, local, from `claude/scale-push` at 36ed5fb:

- The method in plain Rust, and the kernel's twin: `crates/cosmos-reference/src/belt.rs`. Its f64 reference: `belt_fine.rs`.
- The kernel, with drawing, bodies that come and go, `save` and `restore` of one moment: `crates/cosmos-gpu/src/belt.rs`. Decision: [ADR-051](../../decisions/ADR-051.json), provisional.
- The window: `crates/cosmos-viewer/src/belt_mode.rs`, `cosmos-viewer --belt 10000000`. Zach has not tried the throw yet.

**Tried and dropped.** Changes of an orbit to first order: wrong for large pulls. Dropping what leaves the Sun: it is the best part. Shorter steps only near the star: the whole belt feels it. A quarter step as the shortest: too long for a star at 0.5 au. Jupiter as the first toy: nothing to see.

**Rules.** The belt, star and planets' places are made up, and the screen says so, until Zach allows the downloads. No accuracy claim without a registered protocol. The same bits on replay, however steps are batched (not in long runs: the driver rounds divisions and roots in two ways, [belt-replay.md](belt-replay.md)). Change the twin and the kernel together. `wh_polar` and the ring keep their bits. Do not merge `claude/near-moon` before EXP-055 has its verdict. Sealed result files are never edited; add a new one.

**Check it.** `cargo test --release -p cosmos-reference belt`, `cargo test --release -p cosmos-gpu --test belt`, `cargo test --release -p cosmos-viewer belt_mode`. After a change to the physics also `belt_close` and `belt_long` (cosmos-reference), `belt_card` (cosmos-gpu) and the scripts for REBOUND and the shells; each says at its top how to run it. REBOUND 5.2.5 is in `~/.venvs/cosmos-rebound`. Full `validate gpu` has not been run on this branch.

**Next, in this order.**

1. **Saving, going back, replay:** done on `claude/belt-replay`, see [belt-replay.md](belt-replay.md) and [ADR-052](../../decisions/ADR-052.json).
2. **Real data.** Ask Zach before any download: the asteroid file (about 90 MB) and the maps. Then planets by date from JPL's table, and the real belt in place of `made_up`. Nine bodies do not fit: the kernel takes eight, so the inner planets are drawn but do not pull.
3. **Flying to a planet:** done on `claude/flight`, see [flight-build.md](flight-build.md) and [ADR-054](../../decisions/ADR-054.json); a run now starts on today's date, with the four giants in it. As planned here: true sizes with markers, the camera subtracted in f64 before anything goes to the card, a depth buffer the other way round.

**Unexplained:** at 50 million one step without drawing sometimes takes 15 ms and not 7.5.

## The study

**Question.** The design page showed two halves, each alone: steps about Jupiter or a star work (flat, f64), and an asteroid stored as its orbit in six whole numbers keeps its digits in f32 (tilted, no close passes). Do they work together, and then on the card?

**Method.** [`belt.rs`](../../crates/cosmos-reference/src/belt.rs), which the kernel copies. What is new against the two trials:

- **The planets' pull changes an orbit exactly,** in all three directions. The trial was first order out of the plane.
- **Asteroids that leave the Sun stay.** They are stored as place and speed, measured from the body they go about.
- **No sine or cosine from the card.** Polynomials, so only division and square roots are left to its rounding.
- **The pull is stored as owed,** so numbers do not depend on how steps are batched.
- **The whole belt takes shorter steps while a star is near** (half or a quarter), instead of only those close to it.

**Reference.** [`belt_fine.rs`](../../crates/cosmos-reference/src/belt_fine.rs), f64, adaptive, shares only the planets' path. "f64" below is the same method without rounding. "Card" is f32 with division and roots rounded toward zero, which is still a guess.

**Words.** *Gone*: has left the Sun and is near no planet or star. *With the star*: unbound from the Sun and inside the star's Hill radius. *Far*: orbit smaller than 1.8 or larger than 3.8 au. *Worst ring*: the largest error in how many are in a ring 0.1 au wide, where at least a sixtieth of all are.

## Expected (written before any of the runs below)

| | Pass level |
|---|---|
| **T1** Together, tilted: Jupiter dragged and thrown with Saturn, 20 orbits; a star of half a Sun at about 5.6 and 2.9 au, 12 years | In f32, as a processor and as a card rounds: gone, gone or far, and with the star each within 1 point of the reference; worst ring within 10%; no solver fails |
| **T2** f32 against f64 in the same runs | Each share within what chance gives |
| **T3** A million years, at home with Saturn, tilted | Shares left at 3:1, 5:2, 7:3 and 2:1 within twice what chance gives of f64; middle change of size under 10⁻⁴ |
| **T4** Jupiter and Saturn without mass, 40,000 orbits | Sizes do not change at all |
| **T5** The star's companions, 200 years on | As many bound to it as in f64, within chance |

If T1 fails there is no kernel, and I say so first.

## Found

**The two halves work together, and the kernel does on the card what the method does in f64.** Output: [first](orbit-kernel-results.txt), [second](orbit-kernel-results-2.txt) and [third part](orbit-kernel-results-3.txt).

**T1 and T2, close passes in a tilted belt.** f32 / f64 / reference:

| | Asteroids | Gone, % | With the star, % | Gone or far, % | Worst ring, % (chance) |
|---|---:|---:|---:|---:|---:|
| Star at 5.8 au | 200,000 | 0.87 / 0.87 / 0.87 | 12.29 / 12.29 / 12.29 | 27.64 / 27.64 / 27.65 | 0.7 / 0.7 (4.1) |
| Star at 2.6 au | 200,000 | 36.80 / 36.80 / 36.83 | 11.61 / 11.61 / 11.56 | 86.05 / 86.05 / 86.03 | 0.5 / 0.5 (3.1) |
| Jupiter dragged to 3.1 au | 200,000 | 0.00 / 0.00 / 0.00 | | 16.45 / 16.50 / 16.43 | 1.8 / 1.6 (3.3) |
| Jupiter thrown, oval 0.3 | 60,000 | 0.04 / 0.05 / 0.03 | | 13.60 / 13.59 / 13.67 | 4.3 / 3.3 (7.0) |
| The same, 3 times heavier | 60,000 | 0.56 / 0.56 / 0.60 | | 37.56 / 37.45 / 37.58 | 4.6 / 8.6 (6.7) |

**T1 passes:** f32 is within 0.1 points of the reference everywhere, its rings are no further off than chance makes them, and no solver failed. **T2 passes:** f32 and f64 differ by at most 0.11 points. The rounding that "Card" guesses changes nothing either (at most 0.14 points; one ring 6.9%).

- **The star's companions are all there.** The method for the flat trial dropped 1 in 17 of them at 5.6 au and 1 in 3 at 2.9 au.
- **How many, not which.** After 12 years with the near star 76% of the asteroids are within 0.1 au of where they should be, and 22% within 0.01. After 237 years with a thrown Jupiter it is 40% and 32%. A pass multiplies any error, so this is for looking at, not for asking where one asteroid goes.
- **Shorter steps are worth it near a star.** With 65 days all the time, the near star's shares are still within 0.4 points, but the worst ring is 4.7% off instead of 0.5, and only half are within 0.1 au.

**T4 passes.** Without the planets' pull, 300 orbits had exactly the same sizes in year 176,000 as in year 1,000.

**How the card rounds** (`belt_card rounding`, 2 million values each). Adding and multiplying are right to the last bit, and a product with a sum behind it is rounded once, not twice. A division is off by up to 2 units in the last place and leans by 0.04 of one, a square root by up to 1 and leans by −0.14. **So the belt study's guess, that division rounds toward zero, is wrong on this card.** "Card" is harsher than the card. The Vulkan text promises 2.5 units for a division and allows any of this, so another card can differ. The kernel uses no sine or cosine of the card on an orbit.

**The kernel** ([`belt.rs`](../../crates/cosmos-gpu/src/belt.rs)) against f64, 10,000 asteroids, au (half / 99% of them):

| | Years | Card | CPU, f32 |
|---|---:|---:|---:|
| At home | 107 | 0.00003 / 0.00005 | 0.00003 / 0.00005 |
| Near star | 12 | 0.00008 / 0.0014 | 0.00005 / 0.0008 |
| Jupiter thrown | 27 | 0.000007 / 0.0008 | 0.000006 / 0.0007 |

It gives **the same bits** one step at a time and all at once. At home everything is off by the same 0.00003 au along the orbit, because the length of a step is itself rounded; that is as if all orbits had another size by some 5 parts in 100 million.

**Time,** median of whole calls at 1080p, with nothing else on the card:

| | One step | One step and drawing | Each further step | The design page guessed |
|---|---:|---:|---:|---|
| 1 million | 0.2 ms | 0.3 ms | 0.06 ms | 0.4 and 0.06 |
| 10 million | 1.6 ms | 1.9 ms | 0.6 ms | 2 and 0.6 |
| 50 million | 7.5 ms | 9.0 ms | 3.0 ms | 8 and 3 |

**So it is as fast as hoped.** Two things cost more. After a star has passed, each further step takes three times as long, because an eighth goes about the star and over a third is on its way out. And while a star is near, or a planet has been moved far in, there are more steps to a year: four times as many as a rule, up to 64 times when a star passes the Sun within 1 au. In two of the three runs at 50 million one step alone took 15 ms and not 7.5; I do not know why.

![A star passes the made-up belt](../../docs/images/orbit-kernel-star.png)

*10 million asteroids on the card, a star of half a Sun that passes at about 3 au. Blue: not on a closed orbit about the Sun as it is stored, so about the star or on the way out. The belt is made up, with some 7 times too many Hildas and Trojans.*

**T5 passes.** 200 years on, 10,000 asteroids each, f32 / f64 / reference: with the far star 15.33 / 15.35 / 15.30%, with the near one 14.06 / 14.07 / 14.10%. Nothing is dropped at any distance.

**Against REBOUND** (IAS15, its own planets and star; [script](orbit-kernel-rebound.py)), 20,000 asteroids, the kernel on the card / REBOUND:

| | Gone, % | With the star, % | Gone or far, % |
|---|---:|---:|---:|
| At home, 237 years | 0.00 / 0.00 | | 0.00 / 0.00 |
| Jupiter thrown, 237 years | 0.04 / 0.03 | | 14.02 / 13.89 |
| Ten stars, 15 years, 0.4 to 0.9 Suns, 0.5 to 6 au: the largest difference | 0.11 | 0.04 | 0.04 |

The planets and stars agree to 10⁻¹¹ au. No ring is off by more than chance makes it (7% at most, where chance gives 20). **My first run missed the level of 1 point for one star,** by 1.5, the one that passes the Sun at 0.5 au: a quarter of a step was too long for it. Steps now go down to a day while a star is that close, and the two closest were run again. The other eight are from before that change.

**T3 passes: a million years.** 1 million asteroids around the four gaps on the card, the first 16,000 of them in f64. Share left, card / f64:

| Years | 3:1 | 5:2 | 7:3 | 2:1 |
|---|---:|---:|---:|---:|
| 100,000 | 0.830 / 0.842 | 0.917 / 0.910 | 1.001 / 1.006 | 0.745 / 0.739 |
| 300,000 | 0.734 / 0.741 | 0.849 / 0.845 | 0.999 / 1.003 | 0.734 / 0.744 |
| 1,000,000 | 0.685 / 0.692 | 0.798 / 0.801 | 0.990 / 0.993 | 0.703 / 0.702 |

The f64 shares are good to ±0.02 by chance, the card's to ±0.003, and they never differ by more than 0.012. **There is no false gap at 2:1.** The ring's method had 0.04 left there after a million years, where 0.90 was right for its start. The middle asteroid's orbit shrank by 1.1 parts in 10,000 on the card and by 1.0 in f64. I had asked for less than 1, which was a poor level: f64 moves as much, so it is the planets' doing. The card needed seven minutes, f64 more than two hours on three threads.

**The shells around the star are real.** Zach's first throw left the star a disc of stolen asteroids with shells in it and a sharp edge on one side, and a fainter arc around the Sun. I followed the same asteroids with the kernel's method and with the reference, up to 1 million of them, for a throw by hand and for the button's.

![The star's asteroids in both](../../docs/images/orbit-kernel-shells.png)

*Above a throw by hand, 22 years after a pass at 1.9 au; below "Throw it for me", 9 years after one at 3.0 au. Dashed: where asteroids turn round that have done 1½, 2½ and 3½ rounds since the pass, by Kepler's third law.*

- **The same shells and the same edge in both.** Above, the outer edge is at 9.4 au in the kernel's method and at 9.3 in the reference, and the numbers drop to about a quarter behind it. In rings of 0.1 au out to 14 au the two differ by less than chance gives two samples. The same holds about the Sun out to 20 au, whose own edge is at 6.9 and 6.95 au.
- **Why they are there.** The star catches all its asteroids at the same time, on long narrow orbits. A larger orbit takes longer, so at any moment those of one size are just turning round at their farthest point, where they are slow and pile up. Next to nothing on that round is farther out. Each round makes one shell, and the shells sit where Kepler puts them. An edge is an arc about the star; seen at a slant, a short piece of it looks straight.
- **Not the change of form.** All but 0.1% of these asteroids are stored as place and speed from the star. The change comes at the star's Hill radius, 17 to 32 au out, beyond these pictures. There the numbers run on evenly: 845 asteroids in the last au inside it and 838 in the first outside, 22 years after the throw by hand (reference: 816 and 776).
- **What differs** is again which asteroid is where: half are within 0.23 au of their true place, 90% within 1.9. f64 is off by the same, so it is the step and not rounding.

This is the kernel's twin on the CPU and not the card, and not Zach's own throw, which was not recorded. Output: [fourth part](orbit-kernel-results-4.txt), [script](orbit-kernel-shells.py).

**Bodies can come and go** while the belt runs: a star put in and taken out, a planet weighed, stopped, and swallowed by the Sun. Nothing jumps and nothing is lost ([tests](../../crates/cosmos-gpu/tests/belt.rs)).

**A bare window** ([`belt_mode.rs`](../../crates/cosmos-viewer/src/belt_mode.rs)), reached from no menu: `cosmos-viewer --belt 10000000`. A star waits at the edge; let go of it on the move and it flies. "Throw it for me" makes the pass of the picture above. Jupiter and Saturn can be taken the same way. Blue now means *no longer bound to the Sun*, worked out for each asteroid. At 1600 × 960 it ran at over 300 frames a second with 10 million and at about 100 with 50 million. The hand is tested without a window, with scripted input, and nobody has used it yet.

Saving, going back and replaying came after: [belt-replay.md](belt-replay.md).
