# A second impact can erase a planet's mass

2026-12-31 · Codex · 8723b484 · Tier 2, exploratory CPU diagnosis

**Question.** If Mars hits the combined Earth and Moon before the first impact has settled, does the final system account for all three?

**Earlier work.** [Handover](handover.md) tests one pair. [Remnants](remnants.md) tests successive hits on settled worlds. The [orbital simulation](../../crates/cosmos-reference/src/system.rs#L327) merges at contact. For another 12 or 24 simulated hours the [viewer](../../crates/cosmos-viewer/src/belt_mode/broken.rs#L385) tracks a single collision. A second natural merger produces an `Ended` event, excluded from [the change count](../../crates/cosmos-core/src/belt_run.rs#L273). The [handover](../../crates/cosmos-crash/src/handover.rs#L577) therefore replaces the current mass with the result for the original pair.

**What I did.** Ran the CPU example below once per case, without randomness. Used the engine for orbital contacts, applying the result, saving to bytes, decoding and replaying. Supplied a single synthetic remnant retaining all of the original pair so no mass could be attributed to debris. Moon contact at 0.424 h in both cases. Mars contact at 3.227 h in the second.

| Bodies | Before handover, Earth masses | After | Reported lost | Unexplained |
|---|---:|---:|---:|---:|
| Earth and Moon | 1.01230004 | 1.01230004 | 0 | 0 |
| Earth, Moon and Mars | 1.11974677 | 1.01230004 | 0 | 0.10744673 |

**What I saw.** The missing amount equals Mars's mass. Both files passed the replay equality check. Reproducibility alone cannot catch this.

**Limits.** This exercises the real handover with a controlled input. It does not measure GPU fragmentation or reproduce mouse input. By inspection, [saving](../../crates/cosmos-viewer/src/belt_mode/visit.rs#L176) stores orbital events and elapsed time without the unfinished impact. A new player edit can also clear the active hit. Verify both in the viewer during the interval after contact.

**Next.** Before applying a result, check which bodies merged into its target since contact. If a third arrived, keep the combined orbital result and explain the fallback. Check the entire set of changes before applying any. Assert mass and momentum accounting independently of replay. Test saving, reloading, adding an unrelated world and undoing at mid-impact, then colliding again after settlement.

<details>
<summary>Reproduction source</summary>

Temporarily save as `crates/cosmos-crash/examples/review_overlap.rs` and run `cargo run --release --locked -p cosmos-crash --example review_overlap`.

```rust
// CPU review of 8723b484. Two real orbital contacts, synthetic settling for the first pair.
// Run as a temporary example in crates/cosmos-crash/examples via cargo run --release --locked -p cosmos-crash --example review_overlap
use cosmos_core::{
    Vec3,
    belt_run::{Body, Deed},
};
use cosmos_core::{
    belt_run::{Record, Start},
    replay::Receipt,
};
use cosmos_crash::{handover::*, outcome::Rest};
use cosmos_reference::{
    belt_run::{Goal, Run, heavies},
    whole::{ticks, time},
};
use cosmos_reference::{planets::World, system::System, whole::SUN_RADIUS};
use glam::{DQuat, DVec3};
fn main() {
    let earth = World::Earth;
    let e = Body {
        id: 100,
        look: earth.look(),
        gm: earth.gm(),
        radius: earth.radius(),
        r: Vec3::new(1., 0., 0.),
        v: Vec3::new(0., 1., 0.),
    };
    let day = AFTER * Units::new().time;
    let aim = |w: World, id: u32, d: f64| Body {
        id,
        look: w.look(),
        gm: w.gm(),
        radius: w.radius(),
        r: e.r + Vec3::new(d * e.radius, 0., 0.),
        v: e.v + Vec3::new(-d.signum() * 0.45, 0., 0.),
    };
    for third in [false, true] {
        let mut bodies = vec![e, aim(World::Moon, 101, 3.)];
        if third {
            bodies.push(aim(World::Mars, 102, -14.));
        }
        let record = Record::new(Start::empty(), Receipt::default()).unwrap();
        let mut game = Run::new(heavies(record.start()), record, None, Receipt::default(), 8);
        game.begin().unwrap();
        game.set_breaks(true);
        for b in &bodies {
            game.act_at(0, Deed::Add(*b)).unwrap();
        }
        let mut s = System::new(1., SUN_RADIUS, bodies);
        let (at, blow) = foresee(&s, day, MANY, recipe).unwrap();
        let hits = s.go(at + day);
        println!(
            "contacts (id, hours) {:?}",
            hits.iter()
                .map(|m| (m.lost.id, 24. * m.at / day))
                .collect::<Vec<_>>()
        );
        assert_eq!(hits.len(), if third { 2 } else { 1 });
        assert_eq!(hits[0].lost.id, 101);
        let tick = ticks(at + day) + 1;
        while game.place().tick + game.belt().stride() < tick {
            game.go(Goal::ON, None, 1).unwrap();
        }
        let (all, _) = game.belt().all_at(time(tick - game.place().tick)).unwrap();
        let now = all.get(100).unwrap();
        assert_eq!(all.list.len(), 1);
        let z = DVec3::ZERO;
        // Give the original pair full mass retention. No dust or escape.
        let rest = Rest {
            mass: blow.gm() / e.gm,
            lump: 1.,
            iron: 0.3,
            ice: 0.,
            theia: 0.01,
            x: z,
            v: z,
            turn: z,
            pieces: MANY,
        };
        let settled = Settled {
            all: vec![Left {
                rest,
                of: vec![],
                like: 0,
                gm: blow.gm(),
                radius: e.radius,
                spin: z,
                over: z,
                ground: None,
            }],
        };
        let told = after(
            &blow,
            &settled,
            now,
            0.,
            z,
            [DQuat::IDENTITY; 2],
            game.next_id(),
            19,
        );
        let Deed::Mass { before, after, .. } = told.deeds[0] else {
            panic!()
        };
        println!(
            "Earth masses: before {:.8} after {:.8} declared gone {:.8} unexplained {:.8} (Mars {:.8})",
            before / e.gm,
            after / e.gm,
            told.gone / e.gm,
            (before - after - told.gone) / e.gm,
            World::Mars.gm() / e.gm
        );
        for deed in told.deeds {
            game.act_at(tick, deed).unwrap();
        }
        let bytes = game.encode().unwrap();
        let (record, last) = Record::decode(&bytes).unwrap();
        let mut replay = Run::new(
            heavies(record.start()),
            record,
            Some(last),
            Receipt::default(),
            8,
        );
        replay.begin().unwrap();
        while replay.is_behind() {
            replay.go(Goal::ON, None, 1000).unwrap();
        }
        assert_eq!(replay.ended_the_same(), Some(true));
        println!(
            "replayed successfully with {:.8} Earth masses",
            replay.belt().all().unwrap().get(100).unwrap().gm / e.gm
        );
    }
}
```
</details>

## What was done about it

2026-12-31 · Claude · on `claude/v0.5` · Tier 1, a fix with tests

**Confirmed.** Codex's example gave the same numbers on an untouched 8723b484. The missing 0.10744673 is Mars.

**Codex's other suspicion, by reading only.** Saving, going back and forward, or changing any other world after contact also dropped the result, and the two stayed joined without a word. The viewer looked only for hits still to come. This has not been reproduced in the old game: that needs a graphics card.

**One rule instead of counting events.** A result is for "these two and nothing else". `Blow::holds` checks the survivor's number and mass, and `handover::after` refuses if they differ. Counting `Ended` events, as the first idea was, would also throw away the pair's own merger. The viewer also looks for changes of the survivor since contact, which catches those that keep its mass.

**A hit that is not over is found in the run itself.** `Heavies::past` keeps how all stood at the start of the day of each contact, and `once_more` makes the same pieces from that. No file changes its format. The world waits until the pieces have caught up.

**All or nothing.** `Run::act_all_at` tries all deeds on a copy first.

| Case (`crates/cosmos-crash/tests/overlap.rs`, no card) | Mass kept | After a file and a replay |
|---|---|---|
| Earth and Moon alone | to 1e-14, momentum too | same bits |
| Mars falls in | old result refused, to 1e-14 | same bits |
| Earth takes in what Mars and the Moon became | old result refused, to 1e-14 | not tried |
| Venus and Mars meet elsewhere | first result taken, to 1e-14 | same bits |
| Two worlds left, one without room | 98% in bodies, 2% counted as gone; momentum to 1e-9 | same bits |
| The last deed is refused | nothing changes | same bits |
| Read from a file in the middle of the hit | found again, to 1e-14 | same bits |
| Mars hits the settled remnant | to 1e-14 | same bits |

**In the game.** Six tests in `belt_mode/broken/cut_in.rs`, on a rented RTX 5090 under Linux. The old game, 8723b484, ran the same six without the lines it cannot know.

| Case | 8723b484 | Now |
|---|---|---|
| Saved after contact, opened, played on | the hit never comes back, years later the two are still one | goes on, told once |
| Gone back before the throw, and forward again | the same | goes on, told once |
| Venus made heavier meanwhile | the pieces stop at once | the same pieces go on |
| The survivor made heavier meanwhile | ends without a word | ends, and says so |
| Mars thrown in meanwhile | the test waits for a line the old game does not have, so it says nothing about the lost mass | Mars's own hit is worked out, all three masses are in it |
| Own system, saved before and after contact | ran out of time, so it says nothing | goes on, told once |

So Codex's suspicion about files and changes is confirmed. The mass of a third world is only seen lost in the example without a card.

**Two faults of the first version of this fix (4dc5b157), found by these tests and mended in 8608a908.** A hit that a third world overtook was found again in the next picture, overtaken again, and so on until the card had no memory left. And a change is noted at a whole tick, 23 minutes apart, so one made just after contact can count as before it. The old pieces then went on.

**Everything else, at 8608a908 on the same card.** Raw logs are only in `target/pod/overlap-2026-12-31`.

| What | Came out |
|---|---|
| `cosmos-crash`: lib, known, strength, melt | all pass at 8608a908 |
| `cosmos-crash`: handover, remnants, moons, overlap | all pass, on 4dc5b157 with later edits, among them unfinished shaders of the crash picture by somebody else |
| `cosmos-crash`: the three long remnant tests | pass at 8608a908 |
| Viewer, all that are not marked slow | pass but one |
| `time_goes_on_evenly_while_steps_change` | fails, and just so on 8723b484: this card is too fast for a frame ever to end within a step |
| The Moon falls in; the Moon flies on | pass |
| `it_runs_smoothly`, 2560 x 1440 | 99 of 100 pictures under 13.2 ms, longest 23.5 ms. An RTX 5090, so it says nothing about the 5060 Ti |
| The test program crashes when it ends, after its tests have passed | 5 of 8 times, and 4 of 8 on 8723b484. Linux; not looked into |

**Beside this: the pressure that `claude/no-wait` missed.** Its test at 7d3ab5a0 with the first check, moment by moment, five times: the same miss each time, 9.21% for the Moon beside the Earth as it is laid, allowed 8.56%. The other 23 moments hold. So it is no chance and not the card's doing. The Moon that comes with the program is 9.1 to 9.3% off at all four moments. Today's swings from 7.6 to 19%, and the first moment is a low one. The Moon beside Mars, which has more pieces, is 0.0% off, so the 9% may come from how few pieces the Moon has beside the Earth. That was not tested. The bound stays as it was written, and whether to take this is Zach's to decide.

**Limits.**
- What is left is made up in the tests without a card, as in Codex's.
- If a third world comes down, what the first hit threw out is forgotten and counts as part of the joined world.
- A small moon of a giant that is worked out again may show another side of its map afterwards. Its turn is right.
- A hit that is worked out again may end a little differently from the one that was interrupted.
