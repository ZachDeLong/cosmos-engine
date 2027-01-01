# Cosmos Engine 0.5.0 (test build)

Worlds break now. When you throw a moon at a planet, both turn into thousands of pieces, and whatever holds together afterwards flies on as new worlds. You can also throw a star at the black hole and watch it get torn apart, or build a system of your own.

**How to start**

1. Download `cosmos-engine-0.5.0-windows-x64.zip` below and extract the whole folder. The maps are in it.
2. Run `cosmos-engine.exe`. The first start takes a few seconds longer.
3. Windows will warn you because it isn't signed. Click **More info**, then **Run anyway**.

You need 64-bit Windows 10 or 11 and a GPU with Vulkan. I've only tested it on my own PC: an RTX 5060 Ti, and a bit on the AMD graphics in the Ryzen. If you run it on something else, [tell me how it went](https://github.com/ZachDeLong/cosmos-engine/issues).

**New**

- **Worlds that break.** Go to the planets and click **The Moon falls on the Earth**. Or throw something yourself. Up to 100,000 pieces, and they get hot and melt from how hard they hit. Time slows down so you can watch, and a day later you get your worlds back, or what's left of them. **Ctrl + Z** puts it all back.
- **Moons of ice and rock** break too, like Saturn's.
- **A star torn apart.** At the black hole, click **Throw a star at it**. It's gas now, not loose dots. It gets pulled into a long stream, goes around the hole and hits itself. Give it about two minutes.
- **Your own system.** Start with one star and drag in worlds from below. Change them, put moons around them, save it, open it again.
- **Ring ice up close** can come in many sizes, under **Sizes**. The pieces look like ice now.
- **Moons in the first ring break too.** Hit each other head-on and there's only rubble left. At an angle you get two beat-up moons.
- Getting to the planets is faster: about 5 seconds the first time, it was 16.

**What isn't real**

- What you see between the pieces: the glowing surface, the dust and the fine debris are drawn from what the pieces do.
- Jupiter, Saturn, Uranus, Neptune, stars and anything heavier than ten Earths don't break. They swallow what hits them.
- When the Moon hits the Earth, the Moon is solid rock but the Earth is as soft as melt. When two bigger worlds hit, like Mars and the Earth, both are soft and stretch more than they really would.
- What flies off and gets away is gone. It doesn't pull on anything or come back as a ring.
- There's no air in a hit. The clouds you see burn off are drawn.
- How bright the torn star is, and its colours.
- Everything from the [last version's list](https://github.com/ZachDeLong/cosmos-engine/releases/tag/v0.4.0) that's about the Sun, the small worlds and the moons' mountains.
- Particles in the ring still don't feel each other. [What was tested](https://github.com/ZachDeLong/cosmos-engine/blob/v0.5.0/docs/ACCURACY.md).

**Known problems**

- If you throw something at a planet right after you get there, time stops for up to about 7 seconds while the pieces get ready. It says so.
- The torn star needs most of the GPU. If something else is using it, it stutters.
- There's a blocky bright patch next to the black hole when the star starts hitting itself.
- On graphics built into the processor a hit runs at about 10 frames a second on mine. Before it, about 50. You can start with `--no-break-worlds`, then worlds merge like in 0.4 and it stays fast.
- Runs you saved in 0.4.0 and older open here and play like before, so worlds in them still merge. Press **Start again** and they break. Older versions can't open planet runs saved here.
- After Dione hits Rhea, a few small dark spots stay near the edge of the night. And Saturn's storm clouds can pop in once when you get there.
- Replays are only exact on the same version, GPU and driver.

More in `PLAYING.txt`. Whose photos and data these are is in `THIRD-PARTY-NOTICES.txt` and `KNOWN-ASTEROIDS.txt`.

SHA-256: `bd2d829e6c6a72c1cfb7977102392b07466fe2fbc3ce5f6a9cb1a41ca6f347fe`
