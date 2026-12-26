# New controls, stage 2: the card, the arrow, and undo for Start again

24 December 2026 · Claude · `claude/controls`, after [stage 1](controls.md) · Tier 1/2, no accuracy claim, no change to physics, kernels or formats · for [ADR-067](../../decisions/ADR-067.json), a proposal until Zach has played it

| Asked for | What is there |
|---|---|
| A card at the thing you click | Beside the moon, off the buttons: its number, how heavy it is in words ("As heavy as Pluto"), its orbit in words, a slider for its size, and Go there, Push, Copy and Put away. The planet and the ice have one too; that of the ice leads to the ice up close. |
| The arrow | At the moon with a card. Pull it, and the new way is drawn before you let go, with the pull of the other moons, and whether it will run into something. Past what the rules allow the arrow stops and says so. A click on it, or Push, does the same for a touchpad. |
| Numbers | The old panels, closed at first, every word as it was |
| The amber line | Stays outside. What it opens is now in plain words; the old text is there with Numbers open. |
| Undo for Start again | Also after another number of particles, another start, or opening a file |

**A size is one change in the record.** While the hand is on the slider time waits and the picture shows the new size; the run gets it when the hand lets go. One change for each frame would have put some sixty a second into saved files.

**Undo for Start again keeps no ring.** The run that goes is kept as its record, with everything that could be undone in it. Undo makes the ring anew and plays the record to where it was, as a ring does that waited at Saturn. A test does this for a run with a throw, a second moon and an undone deed, also while it looks back: checksum and saved file are the same, to the byte, and both undo and redo work in it still. It found a fault on the way: a ring of up to a million particles that was made from its record kept no copy of its start, so nothing in it could have been undone.

**How far off a late hand is.** The script that plays the game reads the picture, and that takes it most of a second. In 11 presses for one moon it came 0.34 to 0.88 seconds behind it (middle one 0.54), 14 to 182 points beside its edge, while the moon went 41 to 339 points a second. With a reach of 24 points, 0.35 seconds behind the moon and 0.2 before it, 3 of the 11 took the moon. A hand is quicker than that, but not always. The reach is now 0.5 seconds behind: 9 of these 11. The moon's name is the moon too, as far as the name is near it. Elsewhere a press turns the view as before, and only once the pointer has moved, so a click never turns it.

**A far moon stays in sight.** Without the panels the camera stands lower, so that the ring has its place over the buttons. The whole orbit of the farthest moon there may be (1.0) is now 72 to 119 points over them, at 853x480 to 1600x960; at 1280x720 it reached behind them before. Longer ways are drawn over the dark behind the buttons. Not at Saturn: Saturn fills the picture, and the far side of its ring would go out at the top.

## Where it leaves the mock-up

- A moon has no name of its own to give. Saved files have no room for one, and a name that is lost with the window is worse than none.
- Beyond the rules the arrow says "The rules allow no more this way", never "As hard as it goes": every limit there is one of the rules.
- Its words stand below or above the moon and not at its tip, which is often in front of the bright planet.
- A click on an open card's own moon closes the card, as there. A moon that passes behind its card keeps no arrow meanwhile.

## Checks

The card was given to somebody else before the last round, so this stage is **not** fully checked.

- Tests on the card, on states between: undo of Start again, the opening, loading, card, Numbers and aim passed, the last two faults mended. After that came changes to the reach, to how long an offer stays (10 seconds, not 6), and to the dark behind words. Of these only the tests that need no card were run again, and they pass. The whole suite has not run on this state. On stage 1 it did: 854 passed.
- Played by script in the ring: throw, undo, put away, the card, its slider and undo of a size, Push and its limits, Go there and back, the cards of the planet and the ice, the amber note, Numbers. The game check `verify` has not come through the ring to its end: the script reads a picture in 0.7 to 0.9 seconds and other programs used over 90% of the processor. It now follows a moon as an eye does; that change has never run.
- Never played: Start again and its undo in the window, the card in Saturn's ring, a touchpad, a real hand, 1280x720 and 150% with the card open, and the other places. No frame times count.
