# Playing with the Cosmos Engine sandbox

A planet, a moon and a ring of a million particles. Move or throw the moon and see what it does to the ring.

## Requirements

- 64-bit Windows 10 or 11.
- A graphics card with a Vulkan driver from its maker. Built for and tested on an NVIDIA RTX 5060 Ti. It also ran on the AMD graphics built into a Ryzen 7 9700X, at about 15 frames per second in a large window. Nothing else has been tried.
- For more than 1 million particles, about 1 GB of graphics memory per 14 million particles plus 0.7 GB, and a fast card.

## Start

1. Extract the whole zip into a folder of your own, such as Documents. Do not run it from inside the zip: saved runs would be lost.
2. Open `cosmos-engine.exe`. Windows may say "Windows protected your PC", because the program is not signed. If you got it from the project's own GitHub page, choose **More info**, then **Run anyway**.

## Controls

- Drag the background: turn the view. Right or middle drag: move it. Wheel: zoom. **C** resets the view.
- Drag the moon: put it on a new orbit. Let go while moving: throw it. **Esc** cancels.
- **Space** pauses. **[** and **]** halve and double the speed. **R** starts again.
- **M** changes the colours, **O** hides the moon's orbit, **H** hides the panels.
- The Controls panel also sets the number of particles and the moon's mass, and saves and replays runs. **More details** on the left panel shows timings and settings.

## Try first

1. Let it run for a minute. The moon slowly shapes the ring.
2. Drag the moon into the ring and let go while the mouse is moving. Tinted particles have passed close to it.
3. Raise the moon mass, press **Apply**, and throw it again.
4. Press **Save**, then **Open and replay**: the same run plays back exactly.

## More particles

It starts with 1 million. Pick another number in the **Particles** list on the Controls panel. That starts a new run, so save the current one first if you want to keep it. Numbers your graphics card has no room for are grey.

10 million is a good next step. 50 million ran at about 80 frames per second on an RTX 5060 Ti. Large rings take several seconds to load; the window says so and does not respond until they are ready. If a large ring fails to load, you get a message and play on with the ring you had, or with 1 million.

## What it does not model

- Particles feel the planet and the moon, but **not each other**: no collisions, clumping or ring gravity. The moon does not feel them.
- The planet and moon are points. Their size, bands and shadows are decoration, so nothing lands on them.
- Accuracy was checked only on an RTX 5060 Ti, for up to 1 million particles, ten moon periods and a moon nobody touched. Anything else, a throw included, is for exploring. The Accuracy line on screen says which applies.
- Paths of tinted particles are not reliable one by one.

## Files

Saved runs go into the program's folder unless you type another path. Saving again makes a new file (`ring-run-2.cosmosrp`) and keeps the old one. The graphics library keeps a small cache in `%LOCALAPPDATA%\cubecl`. To uninstall, delete both folders.
