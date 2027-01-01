# Mixed sizes in the ring patch

**Built on 30 December 2026** as a second kind of run, from 1 to 5 and from 1 to 10. Panel: "Sizes", or `--patch-set sizes=10`. One size stays the default.

- How, and what it looks like: [note](../research/notes/ring-sizes.md)
- Against REBOUND: [EXP-061, close and not a pass](validation/ring-sizes.md)
- Decision: [ADR-073](../decisions/ADR-073.json)

It differs from the proposal below in two things. One grid with fine cells was fast enough, so there are not two. And 1 to 10 is offered beside 1 to 5, because that is about the range in the B ring.

## The proposal, as it was

29 December 2026 · Claude · what is measured: [research/notes/ring-pieces.md](../research/notes/ring-pieces.md)

**The run has one size. The real ring has pieces from about 1 cm to 10 m,** and with the slope measured there (as many of radius a as a^-3) every range of ten covers about as much of the sky as the next. What is missing between the boulders is stones and grit. Drawing them without simulating them would mean making up where they are, so the picture leaves them out.

**Proposal: sizes from 1 to 5 in the run, and nothing smaller.** With q = 3 cut off there, half the area is in pieces under 2.2 times the smallest (sum), and the few large ones become what clumps gather around.

| | One size, today | 1 to 5 |
|---|---|---|
| Pieces for the same ring, if the largest are as large as today's | 1 | 7.5 times as many (sum) |
| Search for contacts | cells one piece wide, 9 looked at | either cells as wide as the largest piece, with up to 25 times as many in them, or two grids |
| Gravity | same mass for all | mass goes with a³; the largest pull 125 times as hard as the smallest |
| Bumps | equal masses | the push shares out by mass, and hundreds of small ones may lie on one large |

**What it needs**

1. A radius for each piece in the simulation, and a contact rule for unequal masses. That changes the default solver, so it is Tier 3: a protocol first.
2. Two grids for the search. One grid with wide cells is simpler and likely too slow at a million pieces. This is a guess until it is measured.
3. References. REBOUND does mixed sizes with the same frame and bounce law. The spread in height by size and the speeds by size should agree with it within the 5% used for one size. Published runs with mixed sizes have small pieces in a thicker layer than large ones.
4. The picture needs little: the lumps, shadows and light take any radius already. The map of the far field would have to count area and not pieces.

**What it costs.** Unknown. The first step should be a trial of the contact search alone with 60,000 and 1 million pieces from 1 to 5. If a step takes more than twice as long as today, stop and keep one size.

**Also considered**

- *Grit as a picture only, moving with the pieces nearby.* Cheap and pretty, but every grain's place is made up, and it would pass through pieces.
- *Sizes in the picture only.* What touches on the screen would not touch in the run, or the other way round.
- *1 to 100 or more.* Nearer to the ring, and far out of reach: a million times the mass between the ends, and most of the pieces the smallest.
- *Clusters of equal spheres stuck together.* Gives shapes, not sizes, and needs sticking and spin.

**My advice:** try step one after 0.5. It is the largest thing still wrong with this place. Reconsider if the trial fails, or if a ring with two sizes only (1 and 4) already looks and behaves like the full range.
