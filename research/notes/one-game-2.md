# Saturn after a throw, seen from outside: tiles, a double line, and what they were

24 December 2026 · Claude · `claude/one-game-f741b8` · Tier 1 fixes, no accuracy claim · for [ADR-063](../../decisions/ADR-063.json) · goes on from [the join](one-game.md)

Two years after a throw the ring that is painted from outside had two faults that the ring of particles inside did not have.

## Tiles with hard edges on the dark side

**Seen:** hard-edged tiles at the outer edge, loose ones beside it, and a sharp oval where the map ends.

**Cause: light that belongs to a dense ring only.** On the dark side a dense ring lets through more than the formula says, from piece to piece. Voyager 1 measured that, and it is kept by distance. It was added wherever there was any ice at all. So a place of the map with a single particle shone as a whole ring does, up to the last place of the map.

In the measurement ice thinner than 0.18 has next to none of that light, and from about 0.5 on it is more than what the formula gives. Now it grows with the thickness between 0.1 and 0.35, for thrown ice painted and as particles. Today's untouched ring keeps the measured numbers.

**What was left:** faint corners at the outer edge, on the side in the Sun too, because each particle was laid out as a box. Outside of the ring the map now spreads particles in two passes instead of one, and farther along the ring where there are few. The moon's own gap stays in sight. The first try spread them 4,000 km outwards twice and blurred that gap; now it is 2,000 km twice.

## The thin black double line

**A fault of drawing, no gap.** Beside the narrow F ring there is no ice today, so the table of how ice looks has no brightness there. What a moon throws there was looked up at its own distance and came out black, on both sides of the F ring. From inside it was looked up farther out, so the line was never seen there.

Both now look it up beyond the F ring, and that ring keeps its own look. My first mend slid from one place of the table to the other and passed the dark part on the way: a line of black dots, which I saw only in the game's own picture. Now it goes over at once.

## Tests

| | Before | Now |
|---|---:|---:|
| `thrown_ice_ends_softly_on_the_dark_side`: light left at 235,000 to 260,000 km, against that at 150,000 to 160,000 | 0.187 | 0.013 |
| `no_black_line_beside_the_f_ring`: darkest pixel against the usual one, 600,000 km away | 0.008 | 0.75 |
| The same from 200,000 km, with the dots of the first mend | 0.0003 | 0.68 |
| `a_particle_outside_the_ring_is_a_soft_patch` | new | |

The tests that compare both sides of the door pass with their old limits. In the worst of them the painted ring and the particles differ by 1.8% in light and in cover.

## Small ones

- The box "Movie look" was empty while a star fell, though the picture is the movie look then. It is ticked and cannot be changed until the star is gone, and M waits too.
- Saturn says so when its map is the old one without the fine clouds, under "what is real here?".
- The words in the ice up close are as large and bright as in 0.3.0. They were smaller only in the pieces that were cut before 0.3.0.

## Times

`verify --expect all --full` on the final program, RTX 5060 Ti, three runs of each place, status 0. Saturn, in milliseconds a picture:

| | Before these mends | Now | Varies by |
|---|---:|---:|---:|
| In the ring | 2.05 | 2.04 | 0.01 |
| After the throw | 2.74 | 2.73 | 0.01 |
| Years later | 2.89 | 2.85 | 0.13 |
| From outside | 0.92 | 0.92 | 0.02 |

All other places are as in [the first note](one-game.md), within 0.04 ms, but the black hole, which was 0.07 to 0.13 ms faster this time.
