# EXP-055 · Steps about the moons as the method for moved moons

22 December 2026 · Claude · **registered on 22 December 2026 with the commit that adds this line.** None of the cases had been run then. The second reader, the lead session "Physics engine review", asked for five changes, and all are in

## Question and prediction

**Claim.** A ring in which a moon is moved, thrown or added stays as it really would *as a whole*, with steps about the moons: how many particles are lost, how many are scattered far, and how many are in each band. Today's method does not: near a moon it throws out particles that really stay ([heavy moon note](../../research/notes/heavy-moon.md)).

**What it changes.** The default method for new runs from the first moved, thrown or added moon on (ADR-046). Runs that never move one, `wh_polar` and every old file stay as they are. Affected: ADR-029, ADR-038, ADR-040.

**Not claimed.** The path of any single particle near a moon, patterns around the ring, or anything about solid moons and collisions.

**Prediction**, from the trial: every case passes. Falsely lost: under 0.1 points up to 4×10⁻⁵, under 0.3 at 2×10⁻⁴, up to 0.7 for the steep orbit at 3×10⁻⁴. The old method fails most cases from 4×10⁻⁵ up. The heavier long throw would fail if it were judged.

**How many studies.** The first on this question. EXP-037, 039, 040, 042 and 043 asked a related one, whether single close passes can be followed exactly and reversibly, and none was adopted. `research/README.md` says that a narrowed study still counts, and that Zach decides past three. The lead session put it to Zach on 22 December 2026, with the limit, the five older studies, and that both sessions see this as a new question: "Can the strict test of the moon fix go ahead?" The answer, at about 11:55, was "Go ahead".

## Earlier work

Searched: the catalog, `docs/validation/` and `research/notes/` for *encounter*, *moon-throw*, *heavy*, *near-moon*, *REBOUND*, *density*, *lost*.

- [The trial](../../research/notes/near-moon.md) met L1 to L3 below on 56 cases with one moon and 9 systems. **Those levels are therefore not new to me**; the cases are. Its list of what is not shown gave the long, heavier and merging cases here.
- The trial lost a few in 10,000 when moons merge. The cause was a mistake: a particle on its way round a moon that ended in that step was set down where the moon had been. Mended before this protocol. So was another: how finely a step is divided depended on how many steps were asked for at once, so a seek could have differed from the run.
- [ADR-038's first check](../../research/notes/moon-throw.md) compared with RK4 at 64 fixed steps, which has the fault itself. This reference shrinks its steps near a moon and is checked against outside code (R2).
- With few particles chance alone breaks these levels: at 40,000 the trial saw 0.4 points. Hence the numbers below.
- The tint marks up to 5% too many particles at 10⁻⁶ and 12% at 10⁻⁷, by the old method too. It is reported here and not judged.

## Fixture and controls

**Ring.** `ring_fixture`, G = 1, planet 1, circular orbits from 0.55 to 0.85, 16 steps per inner orbit, massless particles, one plane, no softening. A period is 2π.

**Particles.** Seeds 5501 to 5505, not used before, 20,000 each. A fifth of that in the long runs.

**Cases** (40, of which 38 are judged, [`exp055.rs`](../../crates/cosmos-gpu/examples/exp055.rs)):

| Group | Orbit size, eccentricity | Mass |
|---|---|---|
| One moon, let go at a different step and place in each | parked 0.62; parked 0.78; 0.66, 0.12; 0.75, 0.25; 0.61, 0.25 (steep); 0.90, 0.1 (at the ring's edge) | 2×10⁻⁶, 10⁻⁵, 4×10⁻⁵, 2×10⁻⁴; also 3×10⁻⁴, the heaviest on offer, for 0.62, 0.66 and 0.61 |
| Several | three; five light; seven mixed; two sharing an orbit 60° apart; two that cross; a heavy pair; three that merge one after the other; a heavy pair that merges to 1.8×10⁻⁴ close to the planet | 10⁻⁶ to 2×10⁻⁴ |
| A session | throw, heavier, add, throw, add, remove within 1,900 steps | up to 6×10⁻⁵ |
| Long, 1,000 periods | 0.68, 0.16; parked 0.74 | 10⁻⁵ |
| Reported, not judged | 0.68, 0.16 for 1,000 periods; a pair that merges | 2×10⁻⁴; 6×10⁻⁴, which no player can pick |

None of these orbits, masses with orbits, or systems was used to find or tune the method. The mass 10⁻⁵ is the ring's own and 3×10⁻⁴ the limit, so those return with new orbits. I have run the moons alone, without a ring, to see that they do what their names say. The program was tried out on two systems and seeds of the trial (`pilot`).

**Candidate.** The shipped path: a recorded session on the graphics card, in the form large rings have, in batches of 1 to 64 steps. RTX 5060 Ti.

**Control.** The same runs by the old method.

**Reference.** [`fine.rs`](../../crates/cosmos-reference/src/fine.rs): extrapolated to order 16, f64, steps of 25% of the shortest time scale. It shares only the moons' path with the candidate.

**Looked at** 20 and 100 periods after the last change. *Lost*: dropped, or unbound and outside every moon's Hill radius. *Scattered far*: orbit size outside 0.5 to 0.9, not lost. *Bands*: 0.02 wide, 0.5 to 0.9, those with at least 3,000 particles in the reference.

## Criteria fixed before the run

| ID | What | Pass | Close | May fail | Why this level |
|---|---|---|---|---|---|
| **R1** | Reference with half the step, 10 hardest cases, 20 comparisons | shares within 0.5 points, bands within 7% | 1 point, 10% | 2 of 20 close, none over | Half of L1 and L2. 7% because chance gives up to 2.6% in a band |
| **R2** | Reference against REBOUND 5.2.5 (IAS15), 5 cases, all particles, after 20 and 100 periods: 0.75, 0.25 at 10⁻⁵; parked 0.62 at 2×10⁻⁴; steep 0.61 at 3×10⁻⁴, the hardest there is; five light; two that cross | lost within 0.5, lost or far within 1 point; median distance after 20 periods of those that stayed away from the moons under 10⁻⁶, where at least 100 did | – | none | 1 point is five times what chance gives with 100,000 particles. 10⁻⁶ is a hundredth of the engine's own error away from moons (EXP-044) |
| **C1** | Old method, 15 cases with one moon from 4×10⁻⁵ up | it fails L1, L2 or L3 in at least 8 | – | – | If it did not, these cases could not show the fault |
| **L1** | Lost, against the reference | within 1 point | 2 points | see below | The screen gives shares in whole percent. Used since the heavy moon note |
| **L2** | Lost or scattered far | within 1 point | 2 points | see below | At 1.1 points the old method leaves a haze in the gap of a parked moon that can be seen (heavy moon note) |
| **L3** | Worst band | within 10% | 15% | see below | Used since ADR-038. A weaker contrast between neighbouring bands is hard to see |
| **L4** | Lost, against the old method | at most 0.05 points more | – | none | A player's run must not get worse: 50 particles of 100,000 |
| **A** | L1 to L4 on the built-in AMD graphics: the same 38 cases, judged on their own by the same rule for all together | as for L | as for L | as for L | Another compiler rounds in its own way, and players have other cards |
| **X1** | Files from v0.2.0 (untouched, mass only, one moon, several) at 10,000, 1M and 2.5M, played by the new build | the same digest | – | none | ADR-031 promises exact playback |
| **X2** | Untouched and mass-only runs of the new build, played by v0.2.0 | the same digest | – | none | The line drawn above: these do not change |
| **X3** | New runs that move moons (thrown, several, merger, going back and throwing again) at 10,000, 1M and 50M, and one ring of 50M made beside another: live against replay | the same digest | – | none | ADR-031 |
| **Z** | The most steps that a run file can hold in one batch (what the viewer takes in a frame on a fast card) and 2,000 steps of a seek, with the dearest moon: 1M, 50M and 100M on the RTX, 1M and 5M on the AMD | no device lost, no submission over 1 s | – | none | Windows resets a driver after 2 s. Half of that leaves room for other programs |

**L1 to L3 per case**: a case is as good as its worst number. Long runs count for L1 only, having fewer particles. **All together: pass** if every judged case passes, **close** if one or two are close and none fails, otherwise **fail**.

**Chance.** With 100,000 particles a share of 20% differs by 0.2 points between two samples (one standard deviation), and a band with 3,000 particles by 2.6%, one with a usual 7,000 by 1.7%. So a perfect method passes with over 95% certainty, and the reference can meet its own levels. By the trial the old method cannot.

**Reported, not judged:** the share of the ring in the wrong band, the tint, the two cases above, and times. There is no level for time: Zach has seen the cost of the trial and accepted it, with a top speed at 50M of about 13 periods a second with the usual moon and 10 with the heaviest. Top speed: what the viewer reaches when asked for 300 periods a second, the most on offer, with 1M and 50M and either moon, before this change and after. Measured without a window before registering (12 rounds, median, before / after): at 50M with 12 steps a frame 17.3 / 12.9 periods a second with the usual moon and 16.4 / 9.6 with the heaviest; at 1M more than the 300 on offer, before and after. Times: the viewer with 50M, 1 and 5 periods a second, the usual and the heaviest moon parked at 0.7, three trials of 3,000 frames (about 30 s) for the build before this change (bfacfe3) and the new one in turn; median, 95% and 99% of the frame times.

**What follows.**

- All pass: ADR-046 is accepted and the lead merges.
- L or A close, the rest passes: not merged until Zach has seen both tables and decided. That goes for an RTX that passes and an AMD that is close, too: there is one program for all cards, so it cannot be right on one and in doubt on another.
- L, A, X or Z fails, on either card: not merged. New runs keep the old method.
- R or C1 fails: inconclusive, whatever L says.

**What may be said afterwards**, in the README and anywhere else, if all passes:

- Lost, scattered far and the density of each band are right within the levels above, for one to seven moons, masses up to 3×10⁻⁴ of the planet, up to 100 periods after the last change.
- Up to 1,000 periods: only for the ring's usual moon (10⁻⁵), and only what is lost.
- Nothing about single particles near a moon, nothing about rings of other shapes, and nothing about eight moons beyond what the seven show.
- Two cases are named beside it with their numbers, because they are expected to miss: the heavy long throw (2×10⁻⁴, 1,000 periods) and the giant that two of the heaviest moons merge into (6×10⁻⁴).

**When something goes wrong.** A particle whose state is not finite is lost. A run that breaks off for a reason outside the method (window closed, driver updated, disk full) may be repeated once, with a note. No case is dropped, no level changed and no code of the method touched after registration. A mistake in the program that measures may be mended, with the first output kept.

**X, the times and the top speed open windows.** They wait until nobody has used the computer for two minutes, and the windows leave the keyboard alone. The two older programs are built from their revisions with one line added for that, `with_active` on the window. v0.2.0 is built that way and not taken from the download, because the download shows errors in a box on the screen. A timing during which somebody did is taken again. For X it does not matter: a key that pauses a run is part of the run.

**Budget.** 5 hours of 8 threads, 2 hours of the graphics card. One run.

## Reproduction and reporting

`cargo build --release -p cosmos-gpu --example exp055 -p cosmos-viewer`, then `bash scripts/exp055.sh fine outside card amd exact large long time top check` (parts and their inputs are explained at its top). Clean revision, below-normal priority, no game or other heavy program for `time`. Ryzen 7 9700X, 32 GB, RTX 5060 Ti (driver 621.47), Windows 11, CubeCL 0.11 on Vulkan.

**Outside check:** R2. Nobody who knows the field has read this. The second reader is another Claude session, which catches slips and not shared blind spots.

Results go to `near-moon-results.md`, raw output to `research/archive/EXP-055/`. Particle states are too large to keep (2 GB); `check` prints every number that is used, and the seeds and this revision give them again.
