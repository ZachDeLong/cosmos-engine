# Cosmos Engine

A space sandbox I started making from scratch in Rust. Right now it can handle millions of particles, like the rings of Saturn and the asteroids around the solar system, and you can mess around with other things like black holes.

[Download for Windows](https://github.com/ZachDeLong/cosmos-engine/releases) · [How to play](docs/PLAYING.md)

![A low flight over Saturn's ring](docs/media/hero-0.4.webp)

| | |
|---|---|
| ![Saturn](docs/media/saturn-0.4.webp) | ![The black hole in its movie look](docs/media/black-hole-0.4.webp) |
| ![The Sun erupting](docs/media/sun-0.4.webp) | ![Earth](docs/media/earth-0.4.webp) |

## What's in it

- **The ring.** Grab a moon and throw it. Up to eight at once.
- **The solar system.** The Sun, the planets, 13 moons and 1.46 million real asteroids. You can throw the planets too, and rocky worlds and moons break when they hit.
- **Saturn's ring,** the way Cassini measured it. You can wreck it.
- **The Sun.** Click the edge and it erupts.
- **A black hole.** It spins, it bends light, you can fall in. Throw a star at it and it gets torn apart.
- **Undo.** Go back in time and throw it differently. Save the run, or save a clip.

## What's real and what isn't

| | Real | Not real |
|---|---|---|
| **Ring** | How the particles move around the planet and the moons | The splash. Particles also don't feel each other |
| **Worlds colliding** | How they break, heat up and melt, with up to 100,000 pieces, and what is left of them | The glow, the dust and the fine debris. What gets away doesn't pull on anything or come back as a ring |
| **Throwing planets** | How they pull on each other, and where that takes them | The giant planets and stars don't break, they swallow what hits them. The flash and gas when one falls into the Sun are drawn |
| **Planets and moons** | Photos from spacecraft, real sizes and orbits | Small craters where there are no photos. Most moons' mountains are guessed from the shading |
| **Asteroids** | Real orbits | They drift. After 30 years half are within 120,000 km, but some are millions off |
| **Sun** | Its size, how high the loops go. The look is based on NASA footage | The spots and eruptions are drawn, not simulated |
| **Black hole** | How light bends. In the accurate look also how hot the disc is, and its colour | The pattern in the disc, the movie look's colours, and how bright a torn star is |

I checked the ring against [a much finer simulation](docs/ACCURACY.md) and the black hole against [another program and published tables](docs/BLACK-HOLE.md). No expert has looked at any of it. The tests that failed are [in here too](research/CATALOG.md).

## Speed

50 million particles run at about 180 fps on my RTX 5060 Ti at 1080p, 100 million at about 100, as long as you leave the moon alone. [How that works](docs/OPTIMIZATION.md).

Two worlds colliding is a lot more work, because every piece pulls and pushes on the others. 0.5.5 is much faster at that:

![Two worlds colliding with 10 million pieces](docs/media/crash-0.5.5.webp)

| Pieces | Before | 0.5.5 |
|---|---|---|
| 1 million | 85 fps | 114 fps |
| 3 million | 31 fps | 85 fps |
| 5 million | 19 fps | 61 fps |
| 10 million | 10 fps | 37 fps |

Same card, 1080p. 10 million is the average over half an hour, the others are short runs. At 10 million it's slow motion: one real second is about 3 seconds of the crash.

This is a separate program and it's not in the download yet, so you have to build it (below). It uses a faster way to work out gravity that I'm still checking, so the game itself doesn't use that part and stays at up to 100,000 pieces. [What I measured](research/notes/gas-ten-million.md).

## Before you download

- You need Windows and a GPU with Vulkan. I've only tested it on my own PC.
- If you throw something at a planet right after you get there, time stops for up to about 7 seconds while the pieces get ready. It also hitches sometimes when something loads for the first time.
- On graphics built into the processor a hit runs at about 10 fps.
- Windows will warn you because it isn't signed. Click **More info**, then **Run anyway**.

## Building it

```sh
cargo run --release -p cosmos-viewer                          # the ring
cargo run --release -p cosmos-viewer -- --tracers 50000000    # 50 million, about 4 GB of GPU memory
cargo run --release -p cosmos-viewer -- --belt known          # the solar system
cargo run --release -p cosmos-viewer -- --black-hole          # the black hole
cargo run --release -p cosmos-crash -- --pieces 1000000 --quick   # two worlds collide, 1 million pieces
cargo run --release -p cosmos-crash -- --pieces 10000000 --fps 32 # 10 million, about 9.5 GB of GPU memory
```

The sharp maps and the real asteroids come with the download. If you build it yourself you have to [make](docs/PLANET-MAPS.md) [them](crates/cosmos-viewer/assets/ASTEROIDS.md). The rest is in [DEVELOPING](docs/DEVELOPING.md).

Physics and shaders are both Rust, with [CubeCL](https://github.com/tracel-ai/cubecl) and [Rust-GPU](https://github.com/Rust-GPU/rust-gpu).

## Next

Flying down from space until you stand on the ground.

## License

[MIT](LICENSE) for my code. The photos and orbits aren't mine and keep their own terms. They're from NASA, ESA, USGS, NOAA, the Minor Planet Center and others, [listed here](docs/DATA-SOURCES.md).
