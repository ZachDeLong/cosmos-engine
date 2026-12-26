# Cosmos Engine 0.4.0 (test build)

There's a solar system now, and a black hole. You still start at the ring. Two buttons at the top take you to the rest, and your ring waits until you're back.

**How to start**

1. Download `cosmos-engine-0.4.0-windows-x64.zip` below and extract the whole folder. The maps are in it.
2. Run `cosmos-engine.exe`. The first start takes a few seconds longer.
3. Windows will warn you because it isn't signed. Click **More info**, then **Run anyway**.

You need 64-bit Windows 10 or 11 and a GPU with Vulkan. I've only tested it on my own PC: an RTX 5060 Ti, and a bit on the AMD graphics in the Ryzen. If you run it on something else, [tell me how it went](https://github.com/ZachDeLong/cosmos-engine/issues).

**New**

- **Planets.** All eight and our Moon, with photos from spacecraft, plus 1.46 million real asteroids. Double-click one to fly there. Some have a famous side, like Pluto's heart. You stop where you can see it, if it's lit.
- **A list of all the worlds** on the right. One click takes you there. Time starts calmer, slows down at a planet and stays slow when you leave. It only gets faster if you throw something, press **Faster** or stand beside a world that is going to hit something. Then you ride along to the end in about half a minute.
- **Things to drag in.** A Moon, an Earth, a Jupiter and a star at the bottom. Let go still and they orbit. Let go moving and they fly. Drag something down there to put it away, planets too.
- **Try this.** A second Sun, Jupiter falling inward, or the Sun at half its weight. It tells you what came of it after ten years. More under **More**.
- **Throw the Earth.** Or any planet, our Moon, a star. They all pull on each other. To drop the Earth into the Sun, click it and use **Push**. If you throw it straight at the Sun, it mostly ends up in an orbit.
- **Moons with real faces.** The ones you throw have them too.
- **Small worlds.** Pluto, Ceres and Vesta have maps now. 37 more, like Pallas, Eris and Arrokoth, are built from what's been measured: size, brightness, sometimes the shape. Neptune has its spots and white clouds, as Voyager 2 saw them in 1989.
- **Saturn's ring.** Fly to Saturn and press **Enter**. Throw a moon in, leave, come back, and it's how you left it.
- **The Sun.** Click the edge and it erupts. Loops light up, fade and come back somewhere close by, and small jets shoot up at its edge. Big flares come as often as they were counted in 2009 (Quiet), 2023 (Usual) or August 2024 (Very active). How big, how bright and how fast things on the surface are is matched to NASA's pictures. The detailed Sun now stays when a planet is in front of it.
- **A black hole.** Fly around it, fall in, or throw a star at it.
- **New controls.** Drag moons up from the bottom. The round buttons at the bottom left are for time, in the ring and at the planets. Time waits while you hold one. The arrow at the bottom left undoes, **Ctrl + Y** redoes.
- Moons that hit each other throw out dust and light.
- The ring can stop the spray from a moon, if you turn it on under **Numbers**.
- Fewer freezes when something loads.

**What isn't real**

- Moons and planets that collide merge. The dust and light are drawn, not simulated. Real collisions come later.
- The splash when a moon hits the ring.
- Your aim. With **Help me hit it** on, a throw can go differently from how your hand threw it, so it hits and does what the words said. It's on at first. You can turn it off in the panel.
- The Sun's spots, loops, jets, flares and eruptions are drawn too. Which spot flares, and when, is made up.
- Big flares are too weak. The spot gets 1.7 times as bright, and in the real one I compared it to it was 3.2.
- The Sun's colours are picked. It's ultraviolet light, which nobody can see.
- When a planet falls into the Sun, the way down is worked out. The flash and the gas it throws up are drawn. The planet stays whole until then.
- The colours in the black hole's movie look, and what happens to a torn star's gas.
- The mountains on most moons are guessed from the shading in the photos.
- The ground on most small worlds is made up. Nobody has seen it up close. Click one and its card says what's known.
- Particles in the ring don't feel each other. If one gets close to a moon you moved, don't trust its exact path. [What was tested](https://github.com/ZachDeLong/cosmos-engine/blob/v0.4.0/docs/ACCURACY.md).

**Known problems**

- The first time you throw another moon, or moons merge, it can freeze for up to about a second. I haven't fixed that yet.
- It hitches in other places too. The longest I timed was 0.1 seconds on a quiet PC and 0.4 on a first start, and up to 1.2 when other programs kept the GPU busy.
- You can't throw the moons of other planets. They're pictures that go where their planet goes.
- If you go from the planets back to the first ring with **Esc**, what you did out there is gone. Save first.
- Nothing saves by itself.
- On graphics built into a processor it's slower, and the Sun is simpler with no eruptions. A busy GPU can get the simple Sun for a few seconds too.
- Replays are only exact on the same version, GPU and driver.
- Runs from 0.3.0 and older open here. Older versions can't open all of the new ones.

More in `PLAYING.txt`. Whose photos and data these are is in `THIRD-PARTY-NOTICES.txt` and `KNOWN-ASTEROIDS.txt`.

SHA-256: `39db20644945bf79f83deb333f7bb349af752af62580f456eed4be7710490cde`
