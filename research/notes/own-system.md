# A system of your own

28 December 2026, mended after a review on 29 December · Claude · step 5 of `docs/PLAN-0.5.md`, first stage · tier 2, behind `--own-system` at first, for everybody since 30 December ([for-players](for-players.md))

**Question.** Can somebody who has never seen the game start with nothing, build a system that holds, change it, break it, and find it again as they left it, with the hand and the panels that are there already?

## What one sees and does

**The first second.** A star in a black sky, and nothing else. At the bottom lie seven things: Moon, Mars, Earth, Neptune, Saturn, Jupiter, a star. One line says: "Drag a world in from below. Let go, and it goes round the star." Three thin circles say how far the Earth, Jupiter and Neptune are from our Sun. Time stands at Year 0 until the first world is in.

**Why a star and not nothing at all.** Everything needs something to go round and light to be seen by, and a run is measured from the body in its middle. Whoever wants nothing at all clicks the star and puts it away. If no other star is there, the next one that is put in becomes the middle, also with twenty worlds, for it takes nobody's place. If another one is there, the view, the circles and what is let go still go by the heaviest that is left, and a new star goes round that. Whoever pulls at the star in the middle is told why it stays: all is measured from it.

**How one gets there.** For the trial `--own-system` opens it right away. Beside the ways back at the top there is one more: "Your own system" from the planets, "The real planets" from there. What is on the screen is dropped then, so a second click is asked for if something was done that is in no file. The same goes for "Start again", R and "Open".

**Putting in.** As today: let go still and it goes round, let go on the move and it flies, "Help me hit it" and the line of what comes included. Round goes for what holds it there: a planet if one stands beside it, else the star. New: with a second star further in, it is all that lies less than half as far out, taken together and measured from the common middle, or a world outside a pair of stars would fall in. A world holds what is beside it as far as the middle and every heavier body leave to it, whichever leaves least; that rule is now the same for the hand, the line, the card and the list, among the real planets too. A moon for a planet is put in where one stands beside that planet; from afar the room for it is smaller than a pixel. The words at the bottom lead there one after the other.

**Changing.** The card that a click opens has mass, size, push, copy and put away already. New is one row, "Looks like": any planet or large moon we have pictures of, with the size that goes with its mass, larger or smaller by as much as somebody has made it. That also says what it is made of when it breaks. A star stays a star.

**Names.** "Earth", and the next one "Earth 2". They follow from the record alone, so they are the same after undo and in a file. What breaks off is "A piece of Earth", all pieces alike.

**Clock.** Years since the first world, no date. Worlds turn, and begin turned as on 1 January 2000. Pace, undo, the line of time: as today.

**Camera.** As today, 22 au out.

**Asteroids** there are none. No kernel for them is compiled or run.

**Moons of the giants** are not drawn as pictures here: what is there is what one has put in. Saturn has its ring, but of several only the one that has looked like Saturn for the longest time, for there is one ring to draw. One cannot go into it: that ring belongs to a day and to the real Saturn.

**Worlds that break** do so with `--break-worlds`, as among the planets. What is left is in the record as ordinary changes, so it is in the file.

**Saving and opening.** The panel is open here and begins with the file: the system that was saved last, if there is one in the folder. A file that is opened goes to its end at once and waits there: one wants the system back and not to watch it being built. The line of time still leads back to the first second.

## The file

A new version of the belt's file, 4, with a start of kind 3: no asteroids, no bodies, no date, a star of one Sun. All else is what the player did, each with its tick, as ever. One change is new, "look". The other versions cannot hold it. Since then runs of the real planets in which a world broke have version 4 too, and one more change, "remnant" ([remnants.md](remnants.md)).

It is exact because nothing in it comes from the card: the bodies go in f64 on the processor, day by day from the last change, with `+ - * /` and roots. So whether it ended as it was saved is asked of the bodies alone, to the last bit.

Files of versions 1 to 3 are read and written as before, byte for byte. A program from before says of such a file that it does not know its version. Without the switch this program says that it needs it.

Going back needs moments to go back to. They were kept by the work of the asteroids; here it goes by steps.

## What must hold

Written before building. On the processor (P), with the card (C).

1. (P) A system with everything done to it at random (put in, thrown, weighed, dressed, put away, joined, its star put away and a new one put in) is saved, opened and followed to the same bits, however the steps are put together, and also after going back and after undo.
2. (P) Files of versions 1 to 3 keep their bytes. The new change is refused in them.
3. (P) A cut or scrambled file does no harm.
4. (P) What is let go still, from 0.3 to 30 au, is between 0.97 and 1.03 of that distance for ten rounds. Any of the seven.
5. (P) The same outside of two stars, four times as far out as they are apart: within 0.8 and 1.25. That is as far as two stars that turn shake it; a round way about one of the two alone would leave that.
6. (P) A Moon put in at 20 to 60 radii of an Earth at 1 au is still there after ten years.
7. (P) A star put into an empty middle: all others keep their places and speeds from it, to rounding.
8. (P) A broken world (two joined, then what is left of them) comes back from the file with the same bits and names.
9. (P) Going back a hundred years, or undoing, takes less than half a second with ten bodies.
10. (C) Without the switch: every test of the window goes on as before, and nothing of this is on the screen.
11. (C) First second, putting in, looks, saving and opening, as a hand does them in whole frames.

## Not in this stage

Saved systems to choose from in a list, a start from the real planets with changes, asteroids, rings for all, moons of giants as things at the bottom, a star that ages.

## What I saw

29 December 2026, on the processor; revision: the commit before this one.

| Point | Asked for | Found |
|---|---|---|
| 1 | the same bits | the same, in 5 ways to put the steps together, 3 replays, 60 jumps back and 2 undos |
| 2, 3 | old bytes stay, no harm | the checksums of versions 1 and 2 are what they were; 200,000 forged files; of 200 scrambled systems 20 could be opened |
| 4 | 0.97 to 1.03 | held, seven things at 0.3, 1, 5.2 and 30 au, ten rounds |
| 5 | 0.8 to 1.25 | 0.974 to 1.000, with a second star of 0.2 and of 1 Sun |
| 6 | the Moon stays ten years | at 20, 40 and 60 radii |
| 7 | nobody is moved | to 1e-13 |
| 8 | the same bits and names | held, with the changes written by hand and not by the card |
| 9 | under 0.5 s | 45 ms at most in one run and 161 in another on a busier machine, ten bodies, 400 years |

Points 10 and 11 were run on the card on 29 December (`belt_mode/own_tests.rs`) and held: 10 of 10 tests.

## After a review, 29 December

A review found fifteen faults, all of them real. What changed for the player is in the text above; the rest was wrong words, wrong light and wrong bookkeeping. What was measured for the mends:

| What | Found |
|---|---|
| How far each real planet rules, on three days | the same bits as before for all but the Moon. That had 345,000 km and has 61,000 now, because the Earth is heavier and nearer than the Sun |
| A world 0.6 au from a second star of 1 Sun, 10 au out, ten rounds | 0.9 to 1.1 of its distance from that star |
| The middle put away, a star of 0.5 left, an Earth let go still at 1, 5.7 and 9.5 au from it, five rounds | 0.97 to 1.03 |
| The year on the card outside of two stars (0.2, 1 and 2.5 Suns, 3 to 3.5 au), looked at 200 times in 11 years | always round both, never off by more than a quarter |

One line on the line of time stands for all that was done at one moment. Two that break write down their change of mass and place right after they have met; that is how it is known that the player did not do it. One case is not told apart: if nothing at all is left of the two, it still says "put away".

**What it does not show.** That the picture is right without any asteroid: the kernels are never started then, and only a loading belt has been drawn like that. How it feels in the hand. The second Saturn has no map, only a colour. When a new star takes an empty middle and no other star was there, the view stays with the middle, so the picture jumps by as much as the star was beside it.

A world that falls onto what is left of a star makes that a dark body in the middle, as heavy as the world, still called "Star". Two mends are for own systems only, though the real planets have the same faults when somebody throws a second star: its "Size" does not change the picture there, and broken worlds and landings go by the Sun and not by the brighter star.

**Next.** Play it, then decide on the switch.
