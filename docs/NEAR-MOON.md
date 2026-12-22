# Steps about the moon: a trial for Zach

22 December 2026 · Claude · **A trial on a branch, not merged and not approved.** It is off unless you ask for it. [All numbers](../research/notes/near-moon.md).

![The same ring today and with the fix](media/near-moon.png)

**The fault.** With a moon in the ring, the engine throws out particles that should stay. In the picture it lost 1.6 million of 20 million. Really almost none would go.

**The fix.** The engine moves each particle along an exact path around the planet and then gives it a push from the moon. Close to the moon that push is far too big. Now, for the moments a particle is that close, it follows an exact path around the *moon*, and the planet gives the small push. With that, 67 of the 20 million were lost.

## What changes on screen

- **Fewer particles vanish.** The "lost" count stays near zero.
- **The lanes beside the moon are not swept as empty.** They fill with a thin blue haze of particles that met the moon and stayed.
- **The hole in the middle of the ring stays dark.** Today stray particles fly through it.
- **Throws and drops at the usual mass stir the ring half as much again**, because close passes now count in full. A parked moon stirs it half as much as today.
- The big shapes look the same to me: gaps, bands and wakes. A moon left at home changes nothing.

It works for one moon and for several, also when they pass close to each other or merge.

## What it costs

On your card, only once a moon has been moved or added. Median milliseconds at 1080p:

| 50 million particles | Today | With the fix |
|---|---:|---:|
| One step and drawing, usual mass | 8.5 | 7.8 |
| One step and drawing, heaviest moon | 9.9 | 9.1 |
| Twelve steps and drawing, usual mass | 17.3 | 23.4 |
| Twelve steps and drawing, heaviest moon | 18.7 | 31.6 |

At normal speed it costs nothing you could notice: moving data is what takes the time there. (The small gains in the table are not a promise.) When you run time fast, frames take a third longer with the usual moon and up to two thirds longer with the heaviest. At 50 million that lowers the top speed from about 17 to 13 moon periods a second with the usual moon, and to 10 with the heaviest. At 1 million, twelve steps take under a millisecond either way.

## What is still wrong

- **Paths of single particles** near a moon are still not predictions. The tint and the warning stay.
- **The hardest case is not perfect.** The heaviest moon on the steepest orbit still loses 0.7% in 100 periods, where 0.2% would really go. Today it loses 27%.
- **The moon is a point.** Particles never land on it. In a flat ring like this one, a third to half of them would hit the heaviest moon within 20 periods.
- **Light thrown moons are tinted a little too widely**, as today: up to 5% too many particles at a tenth of the usual mass, and 12% at a hundredth.

## Try it

On the branch `claude/near-moon`:

```powershell
$env:COSMOS_NEAR_MOON = "1"; cargo run --release -p cosmos-viewer
```

Set the moon's mass, drag it into the ring and let time run. Such a run cannot be saved, because the file would not play back the same way without the trial. Close the terminal to be back to normal.

## If you say yes

1. The method gets a number in new run files. Old files, and rings whose moon is never moved, keep today's method bit for bit.
2. The hover text and the README lose the fault they now describe.
3. More checks before a release: other seeds, a long run at 50 million, replay and seek, and another graphics card.

**Say no if** the extra time in fast runs matters more to you than the lost particles. Today's warning would stay.

**My advice: yes.** It cures the largest fault I know of in the sandbox, and at normal speed it is free.
