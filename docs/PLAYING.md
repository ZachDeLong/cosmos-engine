# Playing with the Cosmos Engine sandbox

A planet, up to eight moons and a ring of a million particles. Move or throw a moon and see what it does to the ring.

## Requirements

- 64-bit Windows 10 or 11.
- A graphics card with a Vulkan driver from its maker. Built for and tested on an NVIDIA RTX 5060 Ti. It also ran on the AMD graphics built into a Ryzen 7 9700X, at about 15 frames per second in a large window. Nothing else has been tried.
- For more than 1 million particles, about 1 GB of graphics memory per 14 million particles plus 0.7 GB, and a fast card.

## Start

1. Extract the whole zip into a folder of your own, such as Documents. Do not run it from inside the zip: saved runs would be lost.
2. Open `cosmos-engine.exe`. Windows may say "Windows protected your PC", because the program is not signed. If you got it from the project's own GitHub page, choose **More info**, then **Run anyway**.

## Controls

- Drag the background: turn the view. Right or middle drag: move it. Wheel: zoom. **C** resets the view.
- Drag a moon: put it on a new orbit. Let go while moving: throw it. **Esc** cancels.
- **Space** pauses. **[** and **]** halve and double the speed. **R** starts again.
- **A** adds a moon, up to eight. Click a moon, or its line in the Controls panel, to select it. **Apply** sets its mass and **Remove** takes it away.
- **F** turns the view with the selected moon. **T** switches the tint off and on.
- **M** changes the colours, **O** hides the moons' orbits and numbers, **H** hides the panels.
- The Controls panel also sets the number of particles and what a run starts with, and saves and replays runs. **More details** on the left panel shows timings and settings.

## Try first

1. Let it run for a minute. The moon slowly shapes the ring.
2. Drag the moon into the ring and let go while the mouse is moving. Tinted particles have passed close to it.
3. Raise the moon mass, press **Apply**, and throw it again.
4. Under **Start with**, choose **Two moons sharing an orbit**. The view turns with moon 1. About every 12 seconds the moons approach each other, swap orbits and part again: watch the orbit radii in the panel change places. Saturn's moons Janus and Epimetheus do this every four years.
5. Press **A** a few times and throw the moons at each other. Moons that touch merge, with a flash and debris. Press **[** a few times first to see it in slow motion.
6. Tick **Solid moons: the ring splashes** in the Controls panel and throw a moon into the ring. Particles that meet it splash off, sideways and up. The run goes into slow motion by itself until the moon has passed. Press **T** to see the splash in its natural colour. If moons were thrown or added before you ticked it, press **R** first.
7. Press **Save**, then **Open and replay**: the same run plays back exactly.

## More particles

It starts with 1 million. Pick another number in the **Particles** list on the Controls panel. That starts a new run, so save the current one first if you want to keep it. Numbers your graphics card has no room for are grey.

10 million is a good next step. 50 million ran at about 80 frames per second on an RTX 5060 Ti. Large rings take several seconds to load; the window says so and does not respond until they are ready. If a large ring fails to load, you get a message and play on with the ring you had, or with 1 million.

## What it does not model

- Particles feel the planet and the moons, but **not each other**: no collisions, clumping or ring gravity. The moons feel each other, but not the particles.
- So real gaps with sharp edges, such as the Cassini Division, and narrow rings held in place by shepherd moons do not form here. The moons are also far heavier than those in Saturn's rings.
- The planet and moons pull as points. A moon merges with another, or is lost to the planet, when the discs you see touch. The discs are much larger than real moons would be. Particles go through them, unless the moons are solid.
- With solid moons, particles splash off a moon by a simple made-up rule. They then fly through the ring and through each other. Real ice would break and partly turn to vapour.
- The flash, shock ring and debris of a collision between moons are decoration, like the planet's bands and the shadows. The particles do not feel them.
- The stars are the real sky as seen from Saturn, with the ring in Saturn's ring plane. Faint ones are brightened, and the haze is decoration. Star data: Bright Star Catalogue, 5th Revised Ed. (Hoffleit & Warren 1991), via VizieR, CDS Strasbourg.
- Accuracy was checked only on an RTX 5060 Ti, for up to 1 million particles, ten moon periods and a moon nobody touched. Anything else, a throw included, is for exploring. The Accuracy line on screen says which applies.
- Paths of tinted particles are not reliable one by one.

## Files

Saved runs go into the program's folder unless you type another path. Saving again makes a new file (`ring-run-2.cosmosrp`) and keeps the old one. The graphics library keeps a small cache in `%LOCALAPPDATA%\cubecl`. To uninstall, delete both folders.

A run saved by another version or on another computer opens too, but may not play back exactly; the left panel then says so. v0.1.0 cannot open runs with several moons. A damaged file is refused.
