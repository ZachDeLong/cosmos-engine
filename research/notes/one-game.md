# One game: the join of 24 December 2026, and what was mended with it

24 December 2026 · Claude · `claude/one-game-f741b8` · exploratory (Tier 1 fixes, Tier 2 measurements), no accuracy claim · for [ADR-060](../../decisions/ADR-060.json) and [ADR-048](../../decisions/ADR-048.json)

Brought together, each as a merge: 0.3.0 (`a50f672`), Saturn from Cassini's pictures (`9415634`), the ring that stops the spray and the door's mended spray (`dca3d91`), the black hole with spin (`6119556`), the clips' tools (`daf3590`), the verify skill (`71ef9d2`).

## Where two pieces disagreed

| | Chosen |
|---|---|
| The planets' shader: two binaries | Built again from the joined source |
| "The ring stops the spray" at Saturn | Not offered there, in no way: the square around a moon has room for an even ring only, and one density would not be Cassini's |
| A picture that comes late (0.3.0) in the belt, at the Sun and at the hole | The same mend as in the ring: that picture is left out |
| Ctrl with a letter in those places | Does nothing, as in the ring |
| The rehearsal of the spray's kernels behind the door | With the usual ring |
| Words in a recording (0.3.0: two, the clips: none) | None, as the clips' tools need it. The test of 0.3.0 now asks for none |
| The note after the first throw | The one line of 0.3.0, at Saturn too. The door's test asks for that line |

## Black hole: a fall never jumps

**Two faults had one cause.** In one step of time the falling eye could go past the middle (spin 0) or past the inner horizon (any other), and came out again far away and faster than light. At spin 0.6, let go at 24 GM/c², it was at 33,852 GM/c² after 130.3 of its own time. What the shader showed from there were the *blue shards*. Its rays were right: in f32 they agree with f64 down to where a fall now ends.

- `Eye::sink` goes at most a tenth of the radius at a time. The limit 0.1 r^1.5 that was proposed is not enough near the inner horizon of a fast hole, because the eye is faster there than that.
- A fall ends at 1.02 inner horizons + 0.04, and never below 0.1. Without spin it was 0.04, where the picture was black: from below 0.07 light needs more than the shader's 400 steps. The screen says so as before.
- Tests: `a_fall_never_jumps_over_the_middle` (four spins, five places, three lengths of step), `rays_hold_to_the_end_of_a_fall`.

## Black hole: a star goes on beside an eye that falls

The pieces are aimed at on the card from where the eye is. That now takes the falling eye's real place, its speed and its own clock, and a picture that moves gets four tries instead of two. Of 4,096 pieces all are found, 99% of them within 0.01 pixels, at spin 0 and 0.9 and down to 10.4 GM/c², where the test stops.

**The second pictures**, by the other way around, are lost for a fast hole nearer than about 10 GM/c², for an eye that hovers too. They are 100 to 200 times fainter there.

The view turns up with the edge of the darkness while one falls: at most 0.53 of the picture is black. Dragging ends that.

**EXP-060 still holds.** Only the pass that moves the pieces changed. The study's part on the card, run again on the RTX, wrote the same bytes as run 7: 9,600 rays, 2,129 colours, all outlines and seams.

## Black hole: soft edges

The disc's map had 8 bits, and its thinnest gas that is not nothing hides half of what is behind it. With 16-bit floats the largest step from pixel to pixel near such a hole went from 90 to 36 of 255. The accurate look differs by 1 of 255 at most. The map takes 89 MB instead of 44 on the card. Test: `holes_in_the_disc_have_soft_edges` (117 with 8 bits, 41 now, 60 allowed).

## Windows' note about memory: not a leak

Windows had noted `RADAR_PRE_LEAK_64` for `cosmos-door-3.exe`. The joined build with 10 million particles at Saturn:

| | Private memory, MB | On the card, MB |
|---|---:|---:|
| Before the door | 770 | |
| 6 s inside | 1,976 | 1,558 |
| 57 s, at full speed | 2,126 | 1,568 |
| 610 s, 8,300 periods, 13 years | 2,153 | 1,568 |
| Another start: after the throw | 2,160 | 1,640 |
| After 14 ways out and in, back in time each time | 2,189 | 1,632 |

It stays level, and the open handles get fewer. **Windows wrote the same note about this run, at 2:37, when the memory had been level for minutes.** So the note goes by the size, or by how fast it is taken at the door, and says nothing about a leak. No history grows either: going back replays from the start.

## As fast as the pieces

`verify --expect all --full`, RTX 5060 Ti, window 1600 × 960, three runs of each place on a quiet computer (two count for the ring), status 0. Milliseconds a picture. The last two columns are the joined game and the piece itself played in turn a little later, two to four runs each, because the baselines are from the evening before.

| Place | | Joined | Baseline | In turn: joined | In turn: the piece |
|---|---|---:|---:|---:|---:|
| Ring | slow motion | 1.16 | 1.09 | 1.15 | 1.15 |
| | after the throw | 1.15 | 1.09 | 1.14 | 1.15 |
| Ice | clumps | 2.64 | 2.64 | | |
| | after the throw | 2.54 | 2.48 | | |
| Solar system | all of it | 0.82 | 0.81 | 0.81 | 0.81 |
| | after the throw | 0.88 | 0.83 | 0.86 | 0.85 |
| | at Earth | 0.93 | 0.93 | 0.95 | 0.95 |
| | at Saturn | 0.81 | 0.77 | 0.77 | 0.72 |
| Saturn's ring | in the ring | 2.05 | 1.99 | 2.04 | 2.00 |
| | after the throw | 2.74 | 2.58 | 2.73 | 2.66 |
| | years later | 2.89 | 2.74 | 2.89 | 2.84 |
| | from outside | 0.92 | 0.85 | 0.92 | 0.86 |
| Black hole | accurate | 7.82 | 7.88 | 7.79 | 7.75 |
| | movie look | 8.81 | 8.56 | 8.75 | 8.70 |
| | after the throw | 8.61 | 8.08 | 8.48 | 8.39 |
| Ring of 10 million | untouched | 1.65 | 1.66 | | |
| | a moon more | 2.30 | 2.31 | | |

Played in turn, all is within 2% (0.09 ms at most) but Saturn, which takes 0.04 to 0.07 ms more. The piece there, `cosmos-door-3`, still has the old planet. Next to Saturn in the solar system it is 0.05 ms more than in `cosmos-saturn`, which has the new one. I did not find out why.

## The ring's kernels round the same way every time

Their text changed with the spray's switch, so `ring_rounding` ran again on the RTX 5060 Ti, driver 621.47: `kernels 60 solid-1 solid-2 solid-3 about-1 untouched spray`. Of 24 cases none came out otherwise, though the driver tried other versions in each, and the checksums of the spray are those of [23 December](spray-old-rings-results-2.txt). With `LOOSE=1` the plain spray came out otherwise in 13 of 6,410 rounds, as it should. Something else used the card for about a tenth of the time.

## Seen, and not mended

- After years at full speed at Saturn, going back 5 seconds replays all of them. After 13 years 5,600 of 474,000 steps were done in about 8 s, on a busy card, so it would take minutes.
- At the black hole number keys work also while one types into a slider's box.
