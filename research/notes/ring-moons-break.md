# Two moons of the ring that break

30 December 2026 · Claude · exploratory (Tier 2)

Status: Design and bounds, written before any run of the crash was looked
at. Results go below, in a part of their own.

## What meets, in SI

The ring's planet is like Saturn: its drawn radius 0.30 is 58,232 km. That makes a unit of
length 194,107 km, of speed 13.98 km/s, of time 3.86 h. `cargo run --release -p cosmos-reference
--example opening_hit` says how the two moons of the first opening meet:

| | |
|---|---|
| mass of each | 1e-5 of the planet, 5.68e21 kg: about 2.5 Rheas |
| radius of that mass as ice with a tenth of rock | about 1025 km |
| radius it is drawn and touches with | 4270 km, four times too large (the game says so) |
| speed against each other | 4.87 km/s (~~5.53~~, wrong, see below) |
| speed of escape, at the true size | 0.85 km/s, so they meet at 5.7 times that (~~6.5~~) |
| angle off the middle | 14.2°: nearly head-on (~~0.6°~~, wrong) |
| energy | 3.0 MJ for each kg of both (~~3.8~~) |

**Corrected on 30 December, after the first films.** The struck numbers are those the design and
the bounds were made with, and they are wrong for the game. The game shortens a push that would
make a moon's orbit longer than e = 0.3; the opening asks for more than that and gets 92% of its
push. `opening_hit` and the test left that out. Speed and angle at the touch are now read from the
game's own run: it prints them, and a test holds them to this table. The bounds below stay as
they were written, and were measured at the angles and the speed they name.

## What physics says

**Head-on, next to nothing is left.** Leinhardt & Stewart (2012) give the energy that scatters half of
the mass: 0.6 (planets, c* = 1.9) to 1.6 MJ/kg (small bodies, c* = 5) here. This hit has 1.9 to
5 times that (~~2.3 to 6.2~~). Their law for such hits leaves 2 to 7% of the mass in the largest piece. The
game now makes one whole ball of it, which is wrong.

**Off the middle, two battered moons are left.** Hyodo & Charnoz (2017) crashed two Rheas
round Saturn at 3 km/s, 6 times their speed of escape, at 45°. The two largest pieces kept 39
and 36% of all mass, and the rest went on orbits of its own round Saturn, spread by some
350,000 km and to eccentricities of 0.35. Moons of 5.7 times the mass at 5 to 6.5 times the speed of
escape should do about the same: such hits go by that ratio.

**How long.** The moons cross each other in about 6 minutes at their true size. What flies
apart has left after an hour. Then each piece goes round the planet by itself (12 h), and by
the first return the pieces are drawn out along an arc.

**What the eye would see.** No white flash. At 5 to 6 km/s the ice that is hit hardest becomes
water and steam of 900 to 1200 K. Sunlit ice at Saturn is as bright as something of 1260 K, so
the glow does not outshine the ice beside it, it lasts minutes and lies hidden between the two.
One sees sunlit ice: broken sides brighter than the old ground, dark night sides, and a cloud
of frost and powder with its own shadow.

**Pieces.** Many small, few large, N(>D) ~ D^-2.85. Ice pulled apart as fast as here breaks
down to tens of metres (Grady & Kipp). What flies as a block of 100 km is a heap that moves
together, or ice that was hit lightly.

## How

1. **The crash is that of the true moons, shown larger.** Their true mass, size and km/s, ice
   with strength, in the engine that breaks our other moons (`cosmos-crash`), 30,000 pieces.
   It is shown four times as large and as slow, as the moons are. Speeds, and speeds over that
   of escape, stay true. The other two ways are worse: a ball as large as drawn has the density
   of 17 kg/m³, and true moons would shrink on the screen before they meet.
2. **It is computed ahead.** The run of the moons is looked at a little ahead of time; when two
   will touch, the pieces run on the card in small shares of each picture and are kept as
   moments. The picture is read out of those, so pause, going back and playing again in one
   session show the same.
3. **Shards.** Each moon is cut into some 900 blocks that fit together, with sizes by the law
   above. They follow the pieces around them, bend, crack and break off. Between them small
   splinters and powder. That a shard is one hard block, and its shape, is drawn. Where it goes,
   when it breaks and what is crushed comes from the run.
4. **Back to moons.** What holds together by its weight goes back to the ring's own moons, with
   its mass, place and speed, as one recorded event. The ring feels those. All else goes round
   the planet by Kepler's laws, pulls at nothing, and thins out. A file holds the event and not
   the pieces: it plays the same moons and ring to the bit; the pieces are computed again and
   come out alike, not the same to the bit.
5. **The opening** is staged so that they meet some 40° off the middle and not head-on: still
   the same two moons at nearly the same speed. A head-on hit of the player's own leaves only
   rubble, as it should.
6. Behind `--break-moons` at first; now the usual way, and `--merge-moons` gives the old one. A
   slow card and a moon outside the sizes that fit keep the old way.

## Bounds

Set before the runs that judge them. A miss is reported as a miss.

| | bound |
|---|---|
| B1 momentum of all pieces through the crash | changes by less than 0.1% of what one moon brought |
| B2 their angular momentum about their middle | less than 1%, at 40° |
| B3 back to moons: mass, momentum, angular momentum of remnants and debris against the two moons | 0.5% |
| B4 45°: each of the two largest pieces | 0.30 to 0.45 of all mass |
| B5 0.6°: the largest piece | at most 0.15 of all mass |
| B6 60,000 pieces in place of 30,000: the two largest | within 0.05 of all mass |
| B7 first handover: no silhouette moves by more than | 1.5 pixels at 1080 x 1920, light by more than 10% |
| B8 second handover, the same | the same |
| B9 2560x1440, RTX, 1 million tracers | 99 of 100 pictures under 16.7 ms |
| B10 the same with 10 million | the 99th of 100 no more than 2 ms over that without |
| B11 without a hit, and without the switch | ring the same to the bit, no slower than 0.1 ms |
| B12 files from before | play to the same hash |

And the look, judged beside real pictures (DART at Dimorphos from LICIACube, Tempel 1, comet
73P, broken ice from the laboratory): cracks and a crushed zone before anything flies, blocks of
many sizes with dark night sides, no even burst, no whole ball afterwards.

## Sources

- Leinhardt & Stewart 2012, https://arxiv.org/abs/1106.6084
- Hyodo & Charnoz 2017, https://arxiv.org/abs/1705.07554
- Flashes of ice in the laboratory: Burchell et al. 1996, https://kar.kent.ac.uk/18852;
  Tandy et al. 2020, https://repository.londonmet.ac.uk/6112/
- Heat of an ice seam against sunlight: `ice-look.md`. Strength of ice: `strength.md`.

## Results

### What the runs left

30,000 pieces unless it says otherwise. Pieces that hold together by their own weight count as
one; shares are of both moons together (`cargo run --release -p cosmos-crash --example torn`,
then `torn_count`).

| angle | speed at the touch | largest | second | before the spin was right | mean heat |
|---|---|---|---|---|---|
| 0.6° (at the end of the run) | 5.53 km/s | 0.032 | 0.014 | 0.016, 0.015 | 1.1 MJ/kg |
| 25° / -25° | 5.53 km/s | 0.056 / 0.052 | 0.055 / 0.048 | 0.073, 0.069 | 0.78 / 0.82 MJ/kg |
| 40° / -40° | 5.53 km/s | 0.282 / 0.232 | 0.282 / 0.231 | 0.301, 0.301 | 0.41 / 0.45 MJ/kg |
| the same, 60,000 pieces | 5.53 km/s | 0.276 / 0.222 | 0.275 / 0.222 | 0.300, 0.299 | 0.39 / 0.44 MJ/kg |
| 45° / -45° | 5.53 km/s | 0.364 / 0.345 | 0.363 / 0.344 | 0.363, 0.361 | 0.30 / 0.34 MJ/kg |
| the first opening, in the game | 4.87 km/s, 14.2° | 0.044 | 0.041 | | |
| the third opening, in the game | 4.42 km/s, 40.6° | 0.319 | 0.318 | | |

With a minus they meet on the other side, so that they turn about each other against their way
round the planet, as in the game's openings.

Hyodo & Charnoz have 0.39 and 0.36 at 45° for smaller moons that meet at nearly the same
multiple of their speed of escape.

### The bounds

| | measured | |
|---|---|---|
| B1 | 0.03% at most (0.6°), 0.16 after the touch. Later the planet's tide pulls at the two sides unevenly, and that is no error: 1% by the end of the run | hit |
| B2 | 40°: -2.721e-3 to -2.724e-3 and 2.871e-3 to 2.876e-3: 0.2% | hit |
| B3 | within 0.01% (push) and 0.5% (turn), held by a test | hit |
| B4 | 0.364 and 0.363; from the other side 0.345 and 0.344 | hit |
| B5 | 0.032 | hit |
| B6 | 40°: 0.007 and 0.010 apart | hit |
| B7 | 4 of 16,600 pixels have another edge, light 1.2% more | hit |
| B8 | what is left jumps by 0.09 of a pixel at most; light was not measured | place hit, light open |
| B9 | 99th of 100: 8.1 ms (3.1 without), longest 21 ms | hit |
| B10 | 99th of 100: 6.0 ms against 3.8: 2.2 ms more | **miss**, by 0.2 ms |
| B11 | same to the bit; 2.776 ms with and without from the fourth second on. In the first two or three seconds the card gets ready for a crash, and pictures take up to 3 ms longer | bits hit, time **missed at the start** |
| B12 | files from before play to their hashes (`replay_golden`) | hit |

Times: 2560x1440 on the RTX, no compiler running, and a window that lies off the screen, since
nothing may open on the only monitor. A picture's 99th with 1 million tracers is while the crash
is computed, some 7 seconds.

### What was wrong on the way

- **The planet pulled the wrong way at first.** The crash is that of the true moons, but the
  planet stood at the distance it has on the screen, four times nearer for moons that are four
  times larger. Its tide was 15 times too strong against their own weight, and at 40° the
  largest piece had 0.06 of the mass. The planet now stands at its true distance. That is
  right for the quarter of a ring unit in which they come apart. After that the lumps and each
  loose piece go on their own orbits round the planet, by Kepler's laws in the ring's own
  measures, and the run only moves pieces about the middle of their lump.
- **The moons turned four times too fast.** They keep one side to the planet, so they turn once
  in an orbit. The crash runs in the time of the true moons, which is shown four times slower,
  and the turn was not slowed with it. Found when the program and the offline run left different
  amounts. It is right now, and the table above was run again; the old numbers stand beside it.
- **The angle of the openings was wrong** in this note and in what was said of the first films:
  see the top.
- **Lumps were counted too small.** Growing one from its densest place stopped at a part of it,
  and one moon came out as two or three. It is now looked for from all that one moon brought,
  leaving out what is too fast to stay. The runs are the same ones as before; only the count
  is new, and it was changed after the first count had been seen.
- **Time outran the crash.** When a step of the ring fell between where the pieces take over
  and the touch, the hit was forgotten and nothing held time back until the pieces were ready. A
  test now goes through twenty phases of the step. Films that are made faster than real time
  wait for the crash.
- **The first picture of a break took 77 to 121 ms.** What draws it was made in that picture. It
  is made when the program starts now, and the shards on the crash's own thread.

### What is computed and what is drawn

Computed: the crash of the two true moons, with strength, heat and their own weight; from that
where each shard goes, how it bends and turns, when it breaks off and how much of it is crushed;
what holds together; and the orbits of all that is loose. Drawn: the shape of each shard and that
it is one hard block, the splinters, how thick the powder looks, how the heaps settle after the
run has ended (over 1.6 units of ring time), and that loose ice fades between 3 and 15 units
after the hit.

### What it does not do

- Only in the ring's own place. Inside Saturn's door moons still become one ball.
- A remnant that is hit again begins as a whole ball.
- A file has what was left, not the pieces. Played from its start the crash is computed again, and
  is alike but not the same to the bit. Opened after the hit there are only the moons that were
  left, whole.
- Loose ice pulls at nothing, and does not stay in the ring.
- The ring feels one moon of the joined mass from the hit until a quarter of a unit later.
- Cards that are built in keep the old way, and so do hits below 1.6 times the speed of escape
  and moons outside 1.5e-6 to 8e-5 of the planet's mass.
- While the crash is computed (about 7 seconds) the plots beside the ring stand still: to read
  them back would hold up a picture each second.
