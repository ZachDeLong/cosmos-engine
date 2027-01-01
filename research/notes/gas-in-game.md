# Gas in the game: a star thrown at the black hole is torn as gas

28 December 2026 · Claude · `claude/v0.5`, from b755e35e · exploratory (Tier 2), a design, no accuracy claim · step 4 of [the plan](../../docs/PLAN-0.5.md)

**Stage 1 is built, and thrown by key 1 without a switch since 30 December ([for-players](for-players.md)):** [what came out in the game](#what-came-out-in-the-game). What the gas can do alone was checked before, on 29 December: [what came out](#what-came-out-of-the-checks-without-the-game). The design is as it was written before. Other times are from the notes before this one. *Own sum* = worked out by me on paper for this note. *Read* = I read that part of the paper. *Research note* = taken over from the vault's "Black hole tearing a star, what physics shows" (25 December), not read again.

**Question.** How does the star that a player throws at the hole become the gas of `cosmos-gas`, smooth, saved, and without telling a lie?

**In short.** First the case that is already checked goes into the game: a white dwarf at a hole of 10,000 Suns, on its short oval, behind a switch. Then the same star from far away. Then the case that is right for the eyes: a star like the Sun at 10 million Suns, whose stream is worked out by orbits and becomes gas shortly before it hits itself.

Lengths are in GM/c² and times in GM/c³ of the hole, unless something else is said. *Depth* = tidal radius over nearest distance (β in the papers).

## What is there

### In the game today

- The hole is a place of its own (`hole_mode.rs`, `hole_way.rs`). It is not part of the run: no save, no replay, no undo.
- Keys 1, 2, 3 throw a star. The mouse cannot. All three come from a table, `FALLS`: just past it, wider, straight in.
- The star is 400,000 pieces (12,000 on built-in graphics). All sit in its middle until it is torn. After that each falls by itself, exactly, also around a hole that spins (`hole_fall.rs`). They do not feel each other, so the stream passes through itself and nothing heats up.
- **The hole is swapped without much said.** One sees a giant of 40 billion Suns. The star falls at one of half a million (`SUNS`), which only a small line in the panel says.
- The disc fades within a second when a star is thrown, and comes back by itself after 1,300 GM/c³. That looks as if the star had made it.
- The picture is the movie look as long as the star falls. The brightness of the gas is made up, and the screen says so.
- The eye may fall in beside the star (G).

**Most holes in the list cannot tear a star at all.** They swallow it whole. Own sum:

| Hole in the game | Suns | Tidal radius of a star like the Sun | |
|---|---:|---:|---|
| Cygnus X-1 | 21 | 62,000 | the star is 22,000 wide in radius, another story |
| Sagittarius A* | 4.3 million | 18 | **torn**; wholly within about 11 by [Ryu et al. 2020](https://arxiv.org/abs/2001.03501), equation 7 (read) |
| A quasar | 1 billion | 0.5 | swallowed |
| M87* | 6.5 billion | 0.14 | swallowed |
| The giant, shown first | 40 billion | 0.04 | swallowed |

What comes from far away nearer than 4 is swallowed if the hole does not spin.

### What the gas can do alone

`cargo run --release -p cosmos-gas`: a white dwarf of 0.6 Suns at 10,000 Suns, nearest 9.5, farthest 90, depth 1.6. It is torn, comes round, hits itself at about 48 and heats up there.

| Checked | How well |
|---|---|
| Shock tube, blast, star at rest, orbits that turn | pass ([gas](gas.md)) |
| When torn gas comes back, a star on a parabola at depth 1 | peak rate +8 to +12%, peak time −8 to −13% of the published fit |
| The stream that hits itself, against Bonnerot et al. 2016 | with 500,000 pieces three of four numbers, the fourth close ([gas-true](gas-true.md)). With 100,000 the ring is a third too wide |
| Slow swirls, mixing | wrong, a known weakness |
| Frame time, 100,000 pieces | 95 of 100 under 15.5 ms, in the crossing under 17.5. The first crossing comes 110 s after the throw |
| Frame time, 300,000 pieces | 99 of 100 under 20.1 ms, in the crossing under 21. The last version, which learns its costs, was not judged |

Points 1a to 1c, 2e and 3 of [gas](gas.md) were measured again on 29 December, see below. The two rows about frame times are older than that.

**Good news for the case itself.** [Rosswog et al. 2009](https://arxiv.org/abs/0808.2143) (read, table 1, run 12) have nearly the same: 0.6 Suns, 10,000 Suns, depth 1.5. Nothing burns there (10⁴⁵ erg, where 10⁵⁰ hold the star together). They give a depth of about 5 for that. gas.md said it "might" burn. At this depth it does not.

### What is missing to join them

| | |
|---|---|
| **The loop of the hole's window** | `redraw_hole` waits for the card after every picture. The gas needs the other way (`pace.rs`: the next picture is written while the card works). With the waiting, 2.9 ms of each frame are lost ([gas-fast](gas-fast.md)) |
| **Two pacers** | `HoleMode::pace` changes the number of looks and pixels by how long a frame took. `Pace` fills whatever is free. Together they would chase each other. Only one may be on |
| **Two pictures** | gas and hole each have their own sky, bent light, glare and film |
| **The eye** | the gas knows distance and two angles. The hole's camera also rolls and looks aside, goes around, and falls in |
| **Spin** | the gas falls around a hole that does not spin. The hole's own star knows Kerr |
| **A record** | there is none for this place |

## The numbers the design needs

**When is a star torn?** It depends on how dense its middle is.

| Star | Wholly torn from depth | Source |
|---|---:|---|
| n = 1.5 (light white dwarfs, red dwarfs), Newton | 0.9 | [Guillochon and Ramirez-Ruiz 2013](https://arxiv.org/abs/1206.2350), appendix (read) |
| 0.3 Suns | 0.9 | [Law-Smith et al. 2020](https://arxiv.org/abs/2007.10996), table 2 (read) |
| The Sun, new / now / old | 1.8 / 2.7 / 7 | the same |
| The Sun at a million Suns, Einstein | 2.1 | [Ryu et al. 2020, II](https://arxiv.org/abs/2001.03502), table 2 (read): within 22.5 |
| The same at 10 million | 1.3 | Ryu et al. I, equation 7: within 8.0 |

**Our star is n = 1.5.** That is right for a light white dwarf and a red dwarf. It is wrong for the Sun, whose middle is far denser.

**Torn in part.** For n = 1.5, Guillochon's equation A9 gives the share that is lost (own sum from it): 5% at depth 0.6, 24% at 0.7, 53% at 0.8, all at 0.9. For real stars Ryu et al. (equation 13): what is left = 1 − (nearest distance / distance of whole tearing)⁻³.

**How much stays.** From far away: half stays, half leaves. On an oval below a certain eccentricity all of it stays ([Hayasaki et al. 2013](https://arxiv.org/abs/1210.1333), read in part). For our dwarf that is 0.95 (own sum). The show's oval has 0.81, so all stays. That is the main thing it gets wrong about a star that comes from outside.

**When it comes back, and where it hits itself** (own sums; without spin, for the gas that is bound most):

| | Oval of the show | The dwarf from far away | Sun, a million Suns, depth 1 | **Sun, 10 million Suns** |
|---|---|---|---|---|
| Nearest | 9.5 | 9.5 | 47 | 7.5 |
| First gas back after | 2,200 | 16,900 | 720,000 | 230,000 |
| In real time | 1.8 minutes | **14 minutes** | 41 days | about 110 to 130 days |
| Hits itself at | 47.6 | 84 | 3,700 | **47** (45 in [Huang et al. 2023](https://arxiv.org/abs/2303.17443), read) |
| Turn of the orbit in each round | 88° | 80° | 12° | 110° |
| One GM/c³ | 0.05 s | 0.05 s | 4.9 s | 49 s |

The peak comes later than the first gas. For the dwarf Guillochon's fit gives about 20 minutes. Then the rate falls as time^(−5/3), after a partial tearing as time^(−9/4) (Law-Smith et al.).

**How dense the stream is in pieces decides what can be shown** (own sums):

| | Pieces that come back in one GM/c³ |
|---|---:|
| The oval, 300,000 pieces | 136 |
| The dwarf from far away, 300,000 | 2 to 6 |
| The Sun at 10 million, whole star in 300,000 pieces | under 1 |
| The same, fed with pieces of 10⁻⁸ Suns as in [Bonnerot and Lu 2020](https://arxiv.org/abs/1906.05865) | **147** |

So a whole star in 300,000 pieces is enough for the tearing and far too few for the hit. Fed gas is as dense as the oval, so its crossing should also cost about the same.

**Past the hole.** A real stream loses next to nothing there: 4 × 10⁻⁵ of its energy ([Hu et al.](https://arxiv.org/abs/2510.04790), read), 10⁻⁵ ([Kubli et al.](https://arxiv.org/abs/2510.26663), read). With too few pieces it sprays out in a fan, and [Nixon et al. 2026](https://arxiv.org/abs/2605.20327) (read) show that the friction between pieces does that. Without any friction 100,000 pieces keep it narrow, but then it runs through itself. A third of our heat was made nearer than 25. That may be this fault. (*It was, before the crossing: see below.*)

**The hit, at 10 million Suns** (Huang et al. 2023, read). Fed at 0.01, 0.1 and 1 times the Eddington rate, about 0, 10 and 15% is thrown out for good. At 1 the gas becomes opaque out to some 160, counted from the middle of their box, which lies 78 from the hole. The hit stops and starts again: about eight times within some 106 hours, fed at 10 times Eddington ([Huang et al. 2024](https://arxiv.org/abs/2404.18446), read in part). That is once in about 13 hours, or 950 GM/c³ (own sum). A cloud closes in within days. A round disc took 24 days at 3 million Suns ([Huang et al. 2025](https://arxiv.org/abs/2512.12985), abstract). The pressure is that of light, so the exponent is 4/3 and not 5/3.

**How it looks** (research note): stream 2,000 to 3,000 K, deep orange and dim. Hit and cloud blue-white, 13,000 to 36,000 K. The cloud hides the hole. A clear disc comes a year or more later. Around the dwarf's hole everything is hotter: light at the Eddington rate from a ball of 100 GM/c² would have some 500,000 K (own sum), X-rays, blue-white to an eye.

## The design

### Which hole, which star

1. **Now: the dwarf at 10,000 Suns.** It is the only case that is checked, runs live, plays at the speed of life, and for which our kind of star is right. Not known: whether there are holes of 10,000 Suns.
2. **Later, as the main scene: a star like the Sun at 10 million Suns.** Hole, stream and hit fit into one picture. The research note recommends it.
3. **The chosen hole is swapped, and this time it is said large:** "Another hole: 10,000 Suns. The giant would swallow this star whole."

### In: from a throw to gas

1. The star comes to rest once, beside the picture, while the hole is being opened. A star with n = 1.5 is the same for every mass and size, so one ball at rest serves all throws. It is only stretched.
2. The throw is a short record in f64: masses, radius, nearest and farthest distance, where it begins, which way it is turned.
3. The star's middle follows one exact orbit in f64 from the throw to 4 tidal radii (60 for the dwarf). There the pieces take over. In stage 1 it begins there.
4. The orbit lies in the plane z = 0 of the gas, whatever the camera does. The picture is turned, not the gas.

### While it lasts

- The gas sets the time, as the pieces do when worlds collide (`time_of_pieces` in `broken.rs`). The keys for slower and faster change what is asked for.
- Its own weight counts until it is torn (7 of the star's times, as now). In stage 2 it counts always. (*Changed on 30 December: until the first gas is back, see [the stream](star-stream.md).*)
- Friction near the hole no longer takes the tide in cold gas for a shock (`Law::ease`, built on 29 December, see below).

### Out: from gas to what

There is no run here to hand bodies back to. So:

| What is left | What becomes of it |
|---|---|
| Swallowed | told as a share. The hole does not change (at most 0.006% heavier) |
| Leaves for good | told as a share. Pieces go on until nobody sees them |
| Goes round the hole | stays gas as long as the player stays |
| A core that survives (stage 2) | counted as in `outcome.rs`: what hangs together by its weight. It gets one exact orbit again and flies off as a star |

**No disc grows out of it by itself.** Nobody knows how that goes, and it takes far longer. With **0** or the end the picture fades, and the sentence says: "Back at the giant." In stage 3 a cut may follow that names itself: *two years later*, and then our own disc, which ends at about 45 (research note, ASASSN-14li).

### The disc meanwhile

It fades before the star is there, as today. The hole of the star has none, and the screen says so. A star that falls through a disc would be a different piece of work.

### Precision near the hole

All numbers are f32 and are counted from the hole's middle (own sums):

| | Distance between pieces, 300,000 | Smallest step of a place there | Ratio |
|---|---:|---:|---:|
| Dwarf at 9.5 | 0.014 | 10⁻⁶ | 15,000 |
| Dwarf at 60, the start | 0.014 | 4 × 10⁻⁶ | 3,700 |
| Sun at 10 million, at 7.5 | 0.0011 | 5 × 10⁻⁷ | 2,400 |
| The same at 40 | 0.0011 | 4 × 10⁻⁶ | 300 |

Enough for the dwarf. For the Sun at 10 million it is tight on the way in. There the falling star should be kept as offsets from its middle, which is followed in f64, until it is within 2 tidal radii. The squeeze is across the plane, where z is near 0 and so very fine. The orbit of each piece is tested against f64.

Farther out than 1,000 the pieces are no longer sorted well (`FAR_AWAY`). That matters from stage 2 on.

### Relativity

- **Pull:** the potential of Tejeda and Rosswog, as now. Orbits have the exact shape and turn exactly, without spin. Huang 2023 and Bonnerot and Lu use the same.
- **Light:** bent and shifted for a hole without spin, by the gas's own table. That light needs time is left out. The star of today has it, the gas does not.
- **Spin:** no gas. If the hole spins, the star of today falls, exactly, and the screen says that it is no gas. Kerr for the gas is a piece of work of its own.
- **Swallowed** is what comes nearer than 4 (dwarf) or 6 (Bonnerot's case), as in the runs that were checked.

### The clock

Asked for, in GM/c³ a second. What the card cannot follow gets slower, never jerky.

| Dwarf on the oval | Asked | What the card did with 300,000 |
|---|---|---|
| Fall and tearing, 0 to 450 | 20 (speed of life) | 0.3 of it |
| Way out, 450 to 1,800 | 40 to 80 | in full at 20, not tried faster |
| Back and the hit, from 1,800 | 20 | 0.15 to 0.2 of it |

With 100,000 pieces the hit comes after 110 s. With 300,000 the gas had only just begun to cross after about four minutes. **That wait is the real price of 300,000 pieces, more than the frame time.** A faster way out saves half a minute to a minute.

### The camera

- At first 120 away, 30 degrees above the star's plane, view 42 degrees wide: as in the trial. All of the oval (90) is in the picture. Today's star is seen from 46 to 80, too near for this.
- The player may drag, go nearer (down to 20) and look aside. The gas's eye gets exact directions, as the collision's got (`exact` in `cosmos-crash/src/scene.rs`).
- No ride along with the star. No falling in while there is gas: its table is for an eye that hovers. The words say so.

### Saved, undone, played again

- **Saved is the throw and what became of it:** the record in f64, number of pieces, version of the laws, and the shares swallowed, bound and gone with their moment. Some 200 bytes. No pieces: 300,000 are about 10 MB for each moment, and the card gives other last digits each time.
- **Exact again** are the throw, the orbit of the middle and the numbers told. **Not exact** is the cloud: the gas is computed anew and differs a little. The numbers in the file are shown, not the new ones.
- **Undo** (and 0) leads to before the throw: same hole, same disc at the same moment, same camera. The disc's pattern follows from the time alone, so that is exact.
- **No going back within the gas.** Pause and *again* are there.
- **In a file** only in stage 4: a small part of its own in the journey. Files without a throw stay as they are, down to the last byte.

### Behind a switch

`--gas-star`, off at first. Without it nothing changes. Built-in graphics keep the star of today: the pacer cannot trust its clock.

## What a frame costs

RTX 5060 Ti, 2560 × 1440. Known: 99 of 100 frames under 20.1 ms with 300,000 pieces. Goal: 16.7.

| In a frame | Now, alone | In the game |
|---|---:|---:|
| The gas's picture with sky, glare and film | 1.7 to 2.9 | the same in stage 1 |
| The hole's own picture, movie look | – | **5.6, at worst 12.0**: must not run beside it |
| Spare for the slowest picture in 200 | about 1.5 | 1.5 |
| Panels | – | 0.5 (a guess) |
| Left for the gas | 9 to 10 | 6.5 to 8 |
| **All that is planned** | **13.5** | **11.5** |

**How to get under, in this order:**

1. **Judge the version that learns its costs.** It was made for this and never measured on this card.
2. **Plan 11.5 ms and not 13.5.** The collision of worlds uses the same pacer with 11.5, in the game, and holds 99 of 100 under 13.6 ms over 17,169 frames ([handover](handover.md)). It has 100,000 pieces, so this is a hint and no proof. The clock then runs some 20 to 30% slower.
3. **Do not wait for the card after each picture** while there is gas.
4. **Only one picture.** Stage 1 shows the gas's own. When gas is laid into the hole's picture later, the sky behind it is drawn once and kept until the eye moves. While it moves, with half the pixels along each side, and the pacer is told what that took.
5. **Fewer pieces**, by the rule below.

A round without the star's own weight takes 4.3 to 4.8 ms, with it 10.6. So one round no longer fits into a frame of the fall. That is fine, because a round may be stopped in the middle.

**The rule, fixed now:** the game takes the largest of 300,000, 200,000 and 100,000 pieces that holds check 7, waiting time included. I expect 100,000 at first.

## What must hold

Written before anything is built. *Close* is not a pass. A miss is written down and stays.

**Stage 1, the dwarf on its oval, in the game**

| # | What | Bound | Why |
|---|---|---|---|
| 1 | Placing the star: mass; momentum and energy of its middle, against the orbit in f64 | exact; 10⁻⁴ | f32 can do that |
| 2 | Its middle until 2 tidal radii, against that orbit | 5% of its radius | nobody sees less |
| 3 | In the game against alone, same pieces: swallowed, bound, heat at t = 3,000 and 6,600 | 3% | bound of gas-fast |
| 4 | Points 1a and 1b of gas.md again: heat after the crossing at least 5 times that before; made within 25% of 47.6 | as there | measured before the mend |
| 5 | Energy lost near the hole (nearer than 25) before the first crossing, over the energy of motion there | 0.1%; close 1% | papers: 0.001 to 0.004% for a thinner stream. Codes with too few pieces lose 10% (Hu) |
| 6 | Width of the stream after the hole over before, at 25 | at most 1.5; close 2 | Kubli: about 1 |
| 7 | In the window at 1440p, whole show to t = 3,000: 99 of 100 frames; longest at the throw; first crossing | 16.7 ms; 100 ms; within 150 s | smooth, and nobody waits longer |
| 8 | The same throw twice: record and orbit; shares | same bits; 1 point | what is promised above |
| 9 | Undo: hole, disc, camera | same bits | |
| 10 | Switch off: all tests of the hole | pass | nothing changed |

**If 5 or 6 misses,** friction near the hole is turned off for gas that has not passed it yet, and 3, 4, 5, 6 and the run against Bonnerot (26% swallowed, 91% of the rest bound, bounds of gas-true) are done again. If the heat at the hit then changes by more than a tenth, the note says that the old picture was partly our own fault.

**Stage 2, the dwarf from far away**

| # | What | Bound |
|---|---|---|
| 11 | Bound after a whole tearing | 50 ± 3% |
| 12 | Lost at depth 0.6, 0.7, 0.8 with Newton's pull | 5, 24, 53%, each ± 5 points |
| 13 | Wholly torn from depth | 0.9 ± 0.05 with Newton's pull; with Einstein's only reported |
| 14 | First gas back; peak | 14 minutes ± 15%; 20 minutes ± 25% (as 2e) |
| 15 | Rate late, from the energies | −5/3 ± 0.2; after a partial tearing −9/4 ± 0.2 |
| 16 | Straight in, nearest under 4 | at least 99% swallowed |
| 17 | From the throw to the first gas back | at most 2 minutes |

**Stage 3, the Sun at 10 million Suns**

| # | What | Bound |
|---|---|---|
| 18 | A star as dense inside as the Sun, at rest for 20 of its times | as 2c of gas.md: middle 5%, steady to 2% |
| 19 | At a million Suns: whole within 22.5, a core at 47 | ± 10%; a core is there |
| 20 | Hits itself at | 45 ± 10% |
| 21 | Thrown out for good, fed at 0.01, 0.1, 1 times Eddington | 0, 10, 15%, each ± 5 points |
| 22 | Opaque out to, at 1 times Eddington, counted as they do | 160, within a factor of 1.5 |
| 23 | What one sees of the cloud | 13,000 to 36,000 K |
| 24 | Twice the pieces | 20 to 22 change by less than a tenth |

## The checks that need no game, and how exactly they are measured

29 December 2026 · Claude · `claude/gas-check`, from 96b36fed. Written and committed before the runs that are judged. **Seen until then:** nothing but a first try of the program with 10,000 pieces, to find its own faults.

Program: `cargo run --release -p cosmos-gas --example near`. The show's star and laws (nothing reaches farther than 10, its own weight counts for 7 of its times). A look at all pieces about every 10 GM/c³. Bounds are those of the table above and of [gas](gas.md); where the table left open how to count, this says it.

- **First crossing:** the rule of gas.md, made exact. The first look from which on, over four looks together, more new heat is made beyond 25 than nearer, once a hundredth of the star has come in a second time.
- **4a (= 1a).** Heat in the quarter of an orbit (551) after it, over all heat before it: at least 5. **4b (= 1b).** Of the heat in that quarter, the ring of width 5 with the most lies at 35.7 to 59.5. **1c.** By t = 2,700 Newton's pull makes at most a tenth of the heat; without a push between the pieces there is none.
- **5.** As [Kubli et al.](https://arxiv.org/abs/2510.26663) (section 3, figure 3) count: heat that friction makes in a piece from where it comes nearer than 25 to where it leaves, over its energy of motion at its nearest; sums over all pieces that are out again before the first crossing. The star's own passage and the stream's return are counted apart, and **the worse of the two is judged**: 0.1%, close 1%.
- **6.** As they count too: half of the gas lies within so much of the stream's middle line, across it and in its plane. But for the same gas on both ways, a hundredth of the star at a time, each piece taken exactly where it goes through 25. The middle line wanders while a hundredth goes through; a straight line over time takes that out. After over before, the middle one of all hundredths: 1.5, close 2. Told beside it: the same above the plane, and what free fall alone would make of the same gas.
- **Real or false?** Judged with 100,000 pieces and with 300,000, the show's two numbers; told with 30,000 and a million. Real heat does not ask how many pieces there are. If the heat over the energy of motion in the return falls by more than a fifth from 100,000 to a million, what falls away was false. What is known to be real is 10⁻⁵ (Kubli) to 4 × 10⁻⁵ ([Hu et al.](https://arxiv.org/abs/2510.04790)) of the energy of motion.
- **2e.** The star on a parabola, 100,000 pieces, energies at t = 6,000. Peak within 25% of 1.33 Suns a year and of 0.162 years, with bins of 0.05, 0.075 and 0.1 in the logarithm, all three.
- **3.** `cosmos-gas --bench`, no window, 2560 × 1440, throw to t = 3,000, 100,000, 200,000 and 300,000 pieces. A frame counts from its beginning until the card is done. Gas.md: median and 95 of 100 under 16.7 ms, first crossing within 120 s. Check 7: 99 of 100 under 16.7 ms, longest at the throw under 100 ms, first crossing within 150 s. Told for the crossing alone (t = 2,000 to 3,000) too.

**If 5 or 6 misses,** these are tried with 100,000 pieces, and what they do to 4, 5 and 6 is told: no friction nearer than 25 for gas that has not passed yet (Nixon's first way out); and friction only on what pieces come closer *beyond* what the hole's tide alone does to neighbours, which leaves shocks alone and needs no list of who has passed. [Nixon et al.](https://arxiv.org/abs/2605.20327) (section III) find the false friction there: past the nearest point the stream slows down and runs up on itself, and friction takes that smooth squeeze for a shock. A mend is built only if it is small, nothing else changes for rock and ice (same bits), and all other checks stand.

## What came out of the checks without the game

29 December 2026. RTX 5060 Ti. *Before* is the gas as it was, *mended* with `Law::ease` (next section).

| Check | Asked | Before: 100,000; 300,000 | Mended: 100,000; 300,000 |
|---|---|---|---|
| 4a. Heat after the crossing over all before | 5 | 24; 96: **held** | 2,460; 2,440: **held** |
| 4b. Ring with the most of it | 35.7 to 59.5 | 37.5; 37.5: **held** | 37.5: **held**; 32.5: **miss** by a hair |
| 5. Star's own passage | 0.1% | 0.0004%; 0.0003%: held | the same: **held** |
| 5. Stream's return, out before the crossing | 0.1% | 1.6%; 1.2%: **miss** | no such gas; a single piece |
| 5. The same, all that came in before it | | 1.13%; 0.54% | **0.027%; 0.026%** |
| 6. Width after over before | 1.5 | 3.6; 2.4: **miss** | 1.21; 1.18: **held** |
| 1c. Newton's pull, by t = 2,700 | a tenth of the heat | 1.6%: held | 0.2%: **held**. Without a push none |
| 2e. Peak of the fall-back | 25% | +7 to +13%, −13 to +4%: held | +7 to +13%, −13 to +1%: **held** |

**So before the crossing most of the heat was false friction.** How much of its energy of motion the returning stream turns into heat, by the number of pieces:

| | 30,000 | 100,000 | 300,000 | a million | known to be real |
|---|---:|---:|---:|---:|---:|
| Before | 1.63% | 1.13% | 0.54% | 0.13% | 0.001 to 0.004% |
| Mended | 0.059% | 0.027% | 0.026% | 0.028% | |
| Width after over before: before | 5.6 | 3.6 | 2.4 | 1.8 | about 1 |
| mended | 1.4 | 1.2 | 1.2 | 1.3 | |

Real heat does not ask for the number. With a million pieces the old gas comes close to what the mended one has with 100,000, also in when the crossing begins (2,038; mended 1,981, 1,979 and 2,003). The two runs with a million went only to t = 2,308, and of the mended one the heat before t = 380, as good as nothing, was lost when the program stopped. The stream sprayed out in a fan, 3.6 times as wide as it came, as Nixon et al. show for their own. **Of the show's whole heat it was little:** what is made by t = 3,100 is 3.1 × 10⁻³ before and 3.5 × 10⁻³ mended. But the fan came to the crossing thin and wide. From the first touch to t = 2,545 the mended gas gets 45% more heat beyond 25 than the old one with 100,000 pieces, and 22% more with 300,000. That is more than a tenth, so, as promised above: **the old picture of the hit was partly our own fault.** The crossing begins 100 to 150 GM/c³ sooner, at about 1,980, and hardly depends on the number of pieces any more.

**Two things in how it was measured turned out badly,** seen after the first judged run. (1) The first gas back is stopped by the crossing before a hundredth of the star is out again, so there is next to nothing to count in 5 and nothing at all in 6. Both are therefore also counted for all gas that *came in* before the crossing; the width only so. (2) With the mend a single one of 300,000 pieces is out before the crossing. It has 5.9%, and by the letter that is a miss. Nothing follows from one piece.

**4b with 300,000.** The rings from 30 to 35 and from 35 to 40 have 40.3 and 40.1% of the heat: it is made at 35, just at the edge of what was asked. Half of it lay within 35 before, too. The bound came from the star's own orbit (47.6). The gas that is back first is bound more and would cross at 44 to 46 (own sum). Why it meets 10 nearer is not known; the width of the streams, which meet at a flat angle, is my guess.

**Above the plane** the mended stream leaves 1.7 to 2.0 times as high as it came. Free fall alone would give 1.1 to 1.3. It is 0.05 to 0.1 high there and a piece reaches farther than that, so this is not resolved.

### The mend

Past its nearest point a stream slows down and runs up on itself. Neighbours come closer there though nothing hits anything, and friction for speed (`beta`) takes that for a shock. How fast a smooth stream can do so is known: what falls freely has the speed √(2GM/r) and turns or slows on a way of about r, so two pieces at the distance d differ by up to √2 · √(GM/r³) · d. **Friction now acts only on what they come closer beyond that,** and only where the gas is so cold that at this speed the friction for speed outweighs the one for sound. No number was fitted. It is a few lines in one kernel and one more number in the laws. The run takes 13 to 18% fewer rounds with it, because less gas is stirred up; what a round costs was not timed.

| Tried with 100,000 pieces | Return, of the energy of motion | Width | Bonnerot's star: eaten, bound, within 1.4 |
|---|---:|---:|---|
| As it was | 1.13% | 3.6 | 30%, 92%, 41% |
| No friction at all nearer than 25 | 0.066% | 1.8 | not run |
| The tide let off everywhere, half of √2; √2; twice that | 0.021; 0.020; 0.010% | 1.1; 1.2; 1.6 | **37%, 98%**, 74% (for √2) |
| Only where the tide is faster than sound | 0.045% | 1.5 | 32%, 94%, 44% |
| **Only where `beta` outweighs `alpha`: faster than half of sound** | **0.027%** | **1.2** | **32.6%**, 95%, 49% |
| The same from a quarter of sound on | 0.016% | 1.3 | **35%**, 97%, 64% |
| Asked | 0.1% | 1.5 | 20 to 32%, 85 to 97%, 70% (close from 50%) |

The tide let off everywhere was taken back: too much falls into the hole and too little flies off. My reading is that hot gas in the ring then lacks friction it needs; whether Bonnerot's own numbers carry the same false friction is not known, so the bound decides. All later forms were made after seeing that miss.

**Bonnerot's star again, mended, bounds of [gas-true](gas-true.md):**

| After 8 rounds | Asked | 100,000 before | 100,000 mended | **300,000 mended** | 500,000 before (gas-true) |
|---|---|---|---|---|---|
| Eaten | 20 to 32% | 29.9% | **32.6%, miss** | **28.1%, pass** | 25.6% |
| The rest still bound | 85 to 97% | 91.6% | 94.7% | **93.6%, pass** | 92.0% |
| Angular momentum, middle | 1.12 to 1.32 | 1.38 | 1.37 | **1.31, pass** | 1.29 |
| Within 1.4 tidal radii | 70%, close from 50% | 41% | 49% | **55%, close** | 55% |

So with 300,000 pieces it does as well as 500,000 did before. With 100,000 the eaten share is over by 0.6 points. It falls with more pieces, before and after the mend. The 200,000 of the game were not run; between the two others they should hold, but that is a guess.

**Nothing else changed.** Of the 49 kernels in the shader file 48 are the same operation for operation, compared one by one. The one that differs is only used by gas without walls that is spread as Wendland's function. Rock, iron and ice never use it, so colliding worlds and moons compute what they did before. A planet at its star uses it with the number at 0; its seven quick tests pass, and so do all others (`known` 10, `true` 4, `pace` 2), and the quick ones of the crash (`known` 9, `moons` 5, `strength` 6). Not run again: the slow tests and the handover of the crash.

### Frame times

2560 × 1440, no window, mended, the pace that learns its costs. *Late* = over 16.7 ms.

| Pieces, ms planned for the card | Whole run: middle, 95 and 99 of 100 below, longest | Crossing (2,000 to 3,000): 95, 99, late | First crossing after | t = 3,000 after | Clock in the crossing |
|---|---|---|---|---|---|
| 100,000, 13.5 | 8.0, 14.0, **15.1**, 28 | 14.0, 15.1, 0.1% | 98 s | 151 s | 0.95 |
| 200,000, 13.5 | 11.6, 15.0, **16.1**, 67 | 14.7, 16.8, 1.1% | 122 s | 261 s | 0.36 |
| 300,000, 13.5 | 12.5, 14.9, **16.1**, 28 | 14.6, 16.3, 0.8% | **158 s** | 450 s | 0.17 |
| 100,000, 11.5 | 8.7, 12.8, 13.6, 25 | 12.8, 13.8, 0% | 100 s | 160 s | 0.85 |
| **200,000, 11.5** | 10.5, 13.0, **14.1**, 43 | 12.9, 14.7, 0.5% | **137 s** | 315 s | 0.28 |
| 300,000, 11.5 | 10.5, 13.0, 14.4, 29 | 13.0, 14.9, 0.4% | 185 s | not by 465 s | 0.18 |

- **Point 3 of gas.md:** held with 100,000. 200,000 miss its two minutes to the crossing by 2 seconds.
- **[gas-fast](gas-fast.md), criterion 1,** open until now: 300,000 pieces hold it, 16.1 ms over the run and 16.3 in the crossing.
- **Check 7,** as far as it goes without the game: 100,000 and 200,000 hold it, 300,000 are smooth but the crossing comes 8 seconds too late.
- **By the rule above: 200,000 pieces, 11.5 ms.** That leaves 2 ms for what the game adds. I had expected 100,000. A faster way out would shorten the wait; that was not tried.
- With 300,000 the show is slow motion: a sixth of the speed of life while the stream crosses itself.
- Other programs ran on the processor meanwhile. Once a frame took 67 ms while the gas had little to do; where that came from is not known. Nothing here says how a real window behaves.

**Can the gas be trusted near the hole?** Mended, yes: for where it goes, how wide it is and that it stays cold until it meets itself. Not for the small heat of the passage itself (still 6 to 28 times what the finest runs find) nor for its height above the plane. After the crossing it is as good as it was: the ring is a third too wide with 100,000 pieces.

**Before it is wired in:** nothing more in the kernels. The show's laws already have the mend.

## What came out in the game

29 December 2026 · Claude · `claude/gas-star`, from b0323e6f. RTX 5060 Ti, 200,000 pieces, 11.5 ms. Nothing here had a real window: each picture is made as the window makes it, with the panels, into a texture (`hole_gas_tests.rs`). The bounds are those of [stage 1](#what-must-hold), written before.

`cosmos-viewer --gas-star` opens at the hole. Key 1 throws the star.

| # | Asked | Came out | |
|---|---|---|---|
| 1 | Mass exact; momentum and energy to 10⁻⁴ | mass 2 × 10⁻⁸ (what f32 can hold), momentum 4 × 10⁻⁸, energy 5 × 10⁻⁸ | **held** |
| 2 | Middle on its orbit until 2 tidal radii, 5% of its radius | 1.7% | **held** |
| 3 | In the game against alone, 3%, at t = 3,000 and 6,600 | swallowed 2.1 and 1.1%, bound 0.02 and 0.3%, heat 2.7 and 1.1% apart (the worse of two throws) | **held** |
| 4 | Heat after the crossing 5 times that before; most of it made at 35.7 to 59.5 | 2,620 and 2,680 times; ring 35 to 40 | **held** |
| 5 | Heat near the hole before the crossing, 0.1% | star's own passage 0.0004%; all that came in, 0.016 and 0.019% | **held** |
| 6 | Width after over before, 1.5 | 1.14 and 1.22 (alone 1.36) | **held** |
| 7 | 99 of 100 pictures in 16.7 ms; longest at the throw 100 ms; crossing within 150 s | 14.6 ms; 14.1 ms; 97 s | **held** without a window and with nothing beside it; 22.2 and 35.5 ms in two disturbed runs, below |
| 8 | The same throw twice: record and orbit same bits; shares within 1 point | same bits; 0.03 points swallowed, 0.05 bound | **held** |
| 9 | Hole, disc, camera after key 0: same bits | same bits, and the same picture | **held** |
| 10 | Switch off: all tests of the hole | 51 of 51 | **held** |

**Close to their bounds:** the heat at t = 3,000 in point 3, 2.7% of 3. In point 4 half of the heat is made nearer than 34.1, three quarters nearer than 37.3: the ring with the most lies inside the bound, but most of the heat does not. That was so before the game too.

**Points 5 and 6** were counted in the game and alone. The crossing stops the stream before enough of it is out again, so both are told for all gas that came in before the crossing, as above. In the game the middle one of only two hundredths of the star gives the width, alone of one. Above the plane the stream still leaves 1.75 to 1.9 times as high as it came.

**Point 7, more of it** (2560 × 1440):

| | Middle | 95 of 100 below | 99 below | Longest | Over 16.7 ms |
|---|---|---|---|---|---|
| Fall, to t = 450 | 12.7 | 13.9 | 14.4 | 15.3 | 0% |
| Way out, to 1,800 | 5.4 | 11.3 | 11.8 | 12.8 | 0% |
| Crossing, 2,000 to 3,000 | 11.0 | 13.2 | 14.9 | 25.8 | 0.5% |
| **Whole show** | 11.1 | 13.5 | **14.6** | 25.8 | 0.3% |
| The giant, while the star comes to rest beside it | 5.1 | 8.0 | 9.6 | 82 | 0.6% |

**All four runs, in order.** The first, before the late gas was made thicker, had 14.7 ms. The second, with it, missed: **22.2 ms**. Its late pictures lie nearly all between t = 2,500 and 2,700. The card's own work took no longer there (3.7 ms for the picture as before), so they waited for something else; what, was not found. The third missed too: **35.5 ms**, all of it in the first minute, while I was building the program beside it. The fourth, the final program, is the table; the processor was noted every few seconds and had 3% to do, 9% at most. So the show is smooth alone, and not when something heavy runs beside it.

These count a picture until the card is done with it. As the window does it, no picture waits for its own. Begun at 60 a second, two of them were then never more than 18.5 ms apart, and the crossing came after 99 s. The way out runs at 60 GM/c³ a second, three times life's speed, within the 40 to 80 of the design. Elsewhere the clock falls behind: 0.36 of life's speed in the fall, 0.22 in the crossing. The star needs 26 s to come to rest after the hole is opened. Who presses 1 sooner reads how far it is. The longest picture of the giant was 76 to 234 ms in the undisturbed runs; whether the star is to blame was not looked into.

**What was built otherwise than designed**

- **The shader file is new, for the stars only.** The gas's own stars were a pixel wide, without colour and fainter than the hole's. A sky that changes with the throw would say that something else had changed. So the vertex shader of the stars can now draw them as the hole's movie look does. All 31 kernels are the same operation for operation, compared one by one: rock, ice and planets compute what they did. Of the 18 parts that draw, two differ: the stars, and the gas's own, whose number for how much larger things look is now handed on and not used there. Sky before and after the throw: 2 to 5% apart in brightness, in four parts of the picture.
- **The gas's light goes through the hole's film,** not the trial's: one camera. The star is whiter than in the trial (`ember` 0.3 for 0.1).
- **Gas that spreads is shown thicker:** `thick` is 300 until the stream meets itself (900 in the trial), so that the sky shows through its edges, and grows to 10,000 by t = 3,600. With 300 throughout the words said that 95% of the star goes round as a cloud, and there was next to nothing to see. True gas would let far less light through than any of this. "What is real here?" says so.
- **The picture goes dark for 0.4 s** between the two holes. A cut or a slow change would say that they are one.
- **The eye cannot look aside by more than about 40 degrees:** farther out the gas's picture has nothing.
- **The star comes to rest in slices of 5 ms.** In whole rounds it was not ready after four minutes beside a giant that is drawn without a pause.
- A hole that spins still gets today's star, and the screen says so.

**Tests.** All of the viewer that need no window pass (595; after the last changes to the look only the 51 of the hole again), and all quick ones of `cosmos-gas` (28), one at a time. Run side by side, two of those failed: one found no graphics card while others opened it, one that counts time was too slow beside the others. Not run: `startup`, `clip` and `late_picture`, which open a window, the slow tests of the planet, and those of `cosmos-crash`, whose kernels are the same.

**Not tried:** a real window, a mouse, another card, a screen with 120 or more pictures a second. Built-in graphics never make the star.

## The late cloud: what must hold

29 December 2026 · Claude · `claude/gas-look`, from 17a55571. Exploratory (Tier 2), about the picture only. Written and committed before anything of it is built. **Seen until then:** today's pictures and their numbers, and four small pictures of a first try outside the program (gas in cells, light held back in order, threads that follow the flow).

**What is wrong today.** From about t = 3,500 on the star is a flat tan haze. The pieces do carry more: at t = 6,500 the gas has (as shown) 5,200 K at 10 to 20 from the hole, 3,400 K at 35 to 50, 950 K at 100 to 150, and is a hundred times thinner out there. The picture shows the *mean* of the light of all gas along the way of sight, in no order. So nothing stands before anything else, and all of it gets one colour. The thickness (10,000) then makes that mean opaque.

**What others see at this stage**

- [Bonnerot et al. 2016](https://arxiv.org/abs/1501.04635), RA5e.8, the run ours is held to: a thick ring without order, dense inside of a tidal radius, thin out to 2.5, with funnels along the axis.
- [Bonnerot and Lu 2020](https://arxiv.org/abs/1906.05865): a disc as thick as it is wide. Two spiral shocks stand in it, about twice as dense as what is around them. The funnels are up to a hundred times emptier than the middle plane. Light gets out of it with 10⁶ K inside, 10⁵ K outside.
- [Ryu et al. 2023](https://arxiv.org/abs/2305.05333): an uneven, stretched cloud. Shocks where streams meet far out, a pair of standing spirals inside, the incoming stream is the cold spot.
- [Price et al. 2024](https://arxiv.org/abs/2404.09381): an uneven bubble that hides everything. They draw it as light does it, in order from back to front ([SPLASH](https://arxiv.org/abs/0709.0832), where light is held back so that one sees some pieces deep).
- **True gas of our star is opaque** some billion times over (own sum). One would see its skin and no hole. That the hole is seen at all is a choice.
- Hot gas holds light back, and shines, as its density squared (Kramers; the light of nebulae too). That is why real nebulae show threads and not fog.

**Real nebulae, measured** (six pictures of Hubble, 1,440 lines high, stars taken out: Crab, Orion, the Pillars, Westerlund 2, two dying stars). How much the light changes at a size of so many pixels, over the light around: 3.5 to 12% at 16 pixels, 6 to 17% at 64. What is at 8 pixels is 0.35 to 0.5 of what is at 64. Our cloud from 30 away has 0.4% and 0.8%.

**How it is measured.** The gas was kept once at t = 2,050, 3,000, 3,600, 4,500 and 6,500 (`the_show_is_kept`). Both looks are drawn from the same gas, 2560 × 1440, without panels, from 120, 60 and 30 away. *The light* is what the screen gives, 0 to 1. *The cloud* is all that is not nearly black, farther than 1.15 radii of the shadow from its middle. *Now* = today's look.

| # | What | Asked | Now |
|---|---|---|---|
| A | Detail in the cloud, t = 4,500 and 6,500, from 120, 60, 30: at 16 pixels; at 64; 8 over 64 | 3.5 to 18%; 6 to 18%; 0.25 to 0.75, each in all six | 0.3 to 2.3%; 0.8 to 3.0%; – |
| B | Light and dark in it, from 60 and 30: brightest over darkest twentieth; white parts | at least 6; at most 1% | 3 to 57; 0% |
| C | Colours in it, from 120 and 60: middle nine tenths of a\*; of b\* (CIELAB) | at least 8; 30 | 4 to 7; 19 to 27 |
| D | Shadow from 60 and 30, t = 4,500 and 6,500: its light; the light ring over it. From 120 the ring | at most 0.02; at least 8. 5 | 0.08 to 0.13; 2.4 to 3.4. 2.4 to 2.8 |
| E | The detail goes with the gas: 10 GM/c³ later (t = 6,500, from 60) patches have moved the way of an orbit there, middle one | within 30 degrees, and 0.6 to 1.6 of its speed | – |
| F | Grain of the incoming stream at 8 pixels, t = 3,000 and 3,600 | at most half: 1.4%, 1.2% | 2.8%, 2.4% |
| G | Time of a picture on a quiet card: check 7 again; t = 3,000 to 6,500; from 30 away at t = 4,500 on | 99 of 100 under 16.7 ms, each. Crossing within 150 s, t = 3,000 within 350 s | 14.6; not known; not known. 97, 315 s |
| H | No jumps: 10 s from t = 4,500 and from 6,500, from 60: the largest change from one picture to the next over the middle one. All light in the picture, t = 2,000 to 4,500 | at most 2. At most 3% from picture to picture | – |
| I | The giant while the star is made: no picture over 33 ms that is not there without a star too | none | up to 234 ms |
| J | The physics: all kernels the same, operation for operation; the ten points of stage 1; the giant's own picture | same; held; same bits | |

A picture can hold all this and still be ugly. So each is looked at in full size too, and what is still ugly is said.

**What may be made up.** Nothing larger than a piece: where the gas is, how dense, hot and fast it is, and how it is drawn out comes from the pieces. Threads smaller than that are painted, but carried and stretched by the pieces' own speeds, and "What is real here?" says so.

## The late cloud: what came out

29 December 2026 · Claude · `claude/gas-look`. RTX 5060 Ti, 200,000 pieces, 2560 × 1440. The bounds are those [above](#the-late-cloud-what-must-hold); none was moved. The last pictures are of the same kept gas as the first ones.

**How it is drawn now** (`mist.rs`). Pieces that are coarse on the screen are laid into 96³ cells around the hole, finer near it. From the cells each pixel's bent ray adds up light in the order in which it meets the gas, so one part stands before another. Light is held back with the density to the power of 1.8: threads and not fog. Below the size of a piece threads are painted. Each is looked up where its gas was a while ago, back along the gas's own speeds, so it goes with the gas and is drawn out as the gas is. Fine pieces, the stream and the crossing are still drawn one by one. The change comes between t = 2,000 and 2,300, that of the colours until 4,500.

| # | Asked | Came out | |
|---|---|---|---|
| A | 16 pixels 3.5 to 18%; 64 pixels 6 to 18%; 8 over 64 0.25 to 0.75 | 6.4 to 7.8%; 8.2 to 13.4%; 0.30 to 0.63 | **held** |
| B | brightest over darkest twentieth 6; white 1% | 53 to 72; 0.0% | **held** |
| C | a\* 8, b\* 30 | 8.2 to 16; 37 to 47 | **held**, a\* at 6,500 from 60 only just |
| D | light of the shadow 0.02, ring over it 8; from 120 5 | 0.0002 to 0.0008, over 300; from 120 19 and 38 | **held** |
| E | middle patch within 30 degrees, 0.6 to 1.6 of the speed | 29 degrees, 0.66 | **held, only just.** One by one only a third of 70 patches hold both |
| F | 1.4%, 1.2% | 1.2%, 1.1% | **held** |
| G | 99 of 100 under 16.7 ms on a quiet card; crossing 150 s, t = 3,000 350 s | fall 14.6, way out 12.2, crossing 16.2 ms; from 120 at t = 3,000 to 6,500 13.7 to 16.3 ms; from 30 at 4,500 on 15.8 to 16.2. 114 s, 336 s | **held, in parts:** no run of the whole show was left in peace from end to end, below |
| H | largest change at most twice the middle; all light 3% | 1.74 and 1.88; 0.30% (from t = 2,050 on) | **held** |
| I | no picture over 33 ms that is not there without a star | quiet: only the very first (117 ms; 76 without a star), then none over 25 ms | **held** when quiet; not with a busy processor, below |
| J | same kernels; ten points; the giant's picture | all 31 kernels, and all 49 old shaders, operation for operation; ten points: nine and most of the third, below; the code of the giant is untouched, and its picture after key 0 is the same bits | **missed in one number** |

**Point 3 of stage 1, the miss.** Two throws again, both to t = 6,600. At t = 3,000 the second has swallowed 1,890 pieces, the run alone 1,966: 3.8% apart, where 3% was asked. The first throw is 1.0% apart. All else holds: swallowed at 6,600 2.1 and 2.5%, bound 0.4%, heat 1.2 and 2.5%, then at most 0.5%. The kernels are the same, but how much is done for each picture is not, so no two throws are alike. So few pieces alone scatter by 2.3%: the bound was too narrow for this number at this moment. It stays as it was. After these throws only the pacer's extra time was moved once more; they were not repeated. The other points: heat after the crossing 2,620 and 2,490 times that before, most made at 37.5; heat near the hole before it 0.023 and 0.021%; width across 1.23 and 1.18; two throws 0.06 points apart; 51 of 51 tests of the hole.

**Times, more of it.** Others worked on the same machine meanwhile. So its load was written down every 5 seconds. Pictures from the time when the processor was busy (25% or more, also up to 6 s away) are left out where it says so.

| Last run of the show | 99 of 100 below | Longest |
|---|---|---|
| Fall, to t = 450, all | 39.9 | 77.1 |
| the same, only the quarter with a quiet processor | 14.6 | 15.5 |
| Way out, to 1,800, all | 12.2 | 12.5 |
| Crossing, 2,000 to 3,000, all | **16.2** | 20.4 |
| Whole show, all | **33.7** | 77.1 |
| the same, only with a quiet processor (85% of it) | **16.1** | 20.4 |

As a whole this run misses, and so did all six before it. The fall is drawn as it was, and had 14.4 ms in the last session. The margin in the crossing has become thin: 16.2 of 16.7. The card draws 3.7 to 10.2 ms for a picture now (5.3 to 10.3 before).

**The long pictures while the star is made: they were ours.** No single piece of that work is long. But the star is made on a thread that had the lowest priority of all. With the processor busy it was put to sleep while it held the driver, and the picture waited for it: 117 to 301 ms. It has the usual priority now. Also ours were twelve unseen pictures in a row at full length (up to 34 ms each), which are now small and have pauses between them. It begins 0.3 s later, away from the first picture. The star is ready after 27 s (30 before). With all threads of the processor compiling something else there are still many pictures between 17 and 40 ms and a few up to 66. Without a star there are some up to 36 then too.

**What was wrong on the way**

- **Threads that fall freely do not go with the gas.** That was the first way, and bound E missed with it (30.01 degrees). Pressure carries a tenth to nearly half of the hole's pull in the late cloud, so the painted threads crept outwards. Back along the gas's own speeds they do not, and the arms at t = 6,500 became clear.
- **The gas stood nearly still from t = 2,000 on,** as the new picture takes longer than the old one there. It now gets 2 ms more than the 11.5 from t = 2,400 on, and 1.2 by 4,500.
- **Longer steps through empty space** made the rays no faster, and were taken out again.

**Still not good**

- Close by one sees a fine weave in places, as of cloth: the rays' steps, and that they are made at half the resolution.
- Where two streams meet, threads cross at odd angles. The cells know only one speed at a place.
- The gas right before the eye and before the hole is shown thinner than the rest. Real gas would hide the hole wholly.
- Clumps of the size of a piece are the pieces, not clumps of the gas.
- Slow swirls are still not to be trusted.

## Known not to be right

- **The oval.** No star gets onto it from outside. Its gas all stays, and comes back within minutes.
- **The dwarf's pressure** is that of plain gas. After the hit light presses there, and the cloud would be softer (4/3).
- **No heat leaves.** Our try with cooling gave a thin ring instead of a cloud. Truth lies between, nobody knows where.
- **The ring with 100,000 pieces is a third too wide.** Slow swirls in the late cloud are not to be believed.
- **Colours in stage 1** are those of the trial: 30,000 times cooler than true, and cold gas is pale blue where it should be deep orange or dark. It stays under MOVIE LOOK. (*For this star pale blue is right: a white dwarf's stream has some 10,000 to 60,000 K. Deep orange is for a star like the Sun. See [the stream](star-stream.md).*)
- Light's delay, magnetism, jets, burning, a disc that was there before, and spin are left out.
- By the time the hit is over in stage 3, only one to three days of it fit into what we can compute.

## Stages, smallest useful first

1. **The checked star in the game.** Key 1 throws it. The gas's own picture fills the window, with the hole's camera, the same stars turned the right way, new words and the switch. Before that, alone and without the game: checks 4, 5 and 6. No change to the kernels unless 5 or 6 misses.
2. **From far away, and torn in part.** Key 1: wholly torn, half leaves. Key 2: a graze at depth 0.7, a core flies on. Key 3: swallowed. The gas is laid into the hole's own picture.
3. **The Sun at 10 million Suns.** (a) The tearing as gas, a minute. (b) The way out and back by orbits, 100 days in about 20 seconds, with the pieces the hole already has. (c) Gas that lies on its own orbits and wakes up as gas inside of 150, three times farther out than the hit. So nothing has to be added while it runs. (d) Exponent 4/3, true colours and an exposure that follows. (e) The cut to the disc. It needs a denser star, so a new ball at rest.
4. **Kept.** The record in a file, and the mouse in place of the keys.

Stage 3 is probably as much work as 1 and 2 together. How this place looks in the end hangs on it.

**What stage 1 would show Zach.** At the giant he presses 1. The words say that this one would swallow the star, and that here is another hole. The disc is gone, the stars bend around a small black circle. A pale ball comes in, is drawn out into a thread, swings round the hole and out again. After about two minutes the thread runs into itself and lights up there, and the light spreads into a cloud. He can turn it, pause it, throw again, and 0 brings the giant back.

## Also considered

- **The gas's pieces through the hole's own drawing** (`Fallen`): it knows spin, delay and an eye that falls. But 300,000 pieces take 8 ms at 1080p, the gas's own picture under 3 at 1440p.
- **A film computed beforehand:** any fineness, but then it is no throw.
- **Our galaxy's hole** (4.3 million Suns), the only one in the list that tears a Sun: true and well known, but at depth 1 the hit is far outside the picture. A deep pass there could follow after stage 3.
- **A light hole in the solar system that worlds fall into:** needs the run's own kernel. Not in this step.

## Next

Stage 1 is in the game, behind the switch. Next Zach looks at it. Then stage 2: from far away, and torn in part. Look again at the mend if a hole that spins, a deeper passage (nearest under 7) or a star from far away is built: only this one passage and Bonnerot's (nearest 9.4, five times deeper than the tide) were tried.
