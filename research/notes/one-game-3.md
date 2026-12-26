# The joined game: what a fresh review found

24 December 2026 · Claude · `claude/one-game-mends`, from 507aae4 · Tier 1 fixes, no accuracy claim · for [ADR-063](../../decisions/ADR-063.json) · goes on from [the second note](one-game-2.md)

A reader who had written none of it read `507aae4` and found eight faults, six of them proved by tests. All are mended on `claude/one-game-mends`; the first five cures are the reviewer's.

| How a player got there | What went wrong | Now |
|---|---|---|
| Visit the ring, throw, leave, look back among the planets, return to the end | The calendar came back up to 65 days early, so the ring and all visits were deleted | The rest of a step is remembered and put back |
| Go back in the ring to before the present visit, and leave | The same | The day never goes below the start of the visit |
| Throw a fast star soon after a visit | The same, because the belt's steps get shorter | Compared with the whole of the time left |
| Go back in the ring past the present visit and throw anew | The journey could not be saved | Visits are put in order |
| A card without room for both; leave the ring at a moment before the first throw | The ring was given up as untouched | A ring with a record goes to ordinary memory |
| "Open and replay" inside Saturn's ring | Never worked, and could end the program | Not offered there |
| Saturn falls into the Sun while one is in its ring | The picture stood still | Back among the planets at once |
| A visit after more than 270,000 years | The journey could not be saved | Allowed up to 270 million years |

The first five and the seventh have tests in `belt_mode/at_the_door.rs` that fail without the mends; the last has one in `journey.rs`, not run against the old code. The sixth has no test. Keys also no longer act at the black hole and at the Sun up close while somebody types a number into a box (no test).

Hardly read by the reviewer: the shaders apart from `ring.rs`' last change, `kerr.rs`, `hole_ray.rs`, `mpcorb.rs`, `packed.rs`, `detmath.rs` and the changes in `cosmos-gpu/src/ring.rs`.
