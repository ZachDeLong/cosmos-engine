# Playing with the Cosmos Engine sandbox

A planet, up to eight moons and a ring of a million particles. Move or throw a moon and see what it does to the ring.

## Requirements

- 64-bit Windows 10 or 11.
- A graphics card with a Vulkan driver from its maker. Built for and tested on an NVIDIA RTX 5060 Ti. It also ran on the AMD graphics built into a Ryzen 7 9700X, at about 15 frames per second in a large window. Nothing else has been tried.
- For more than 1 million particles, about 1 GB of graphics memory per 15 million particles plus 0.7 GB, and a fast card.

## Start

1. Extract the whole zip into a folder of your own, such as Documents. Do not run it from inside the zip: saved runs would be lost.
2. Open `cosmos-engine.exe`. Windows may say "Windows protected your PC", because the program is not signed. If you got it from the project's own GitHub page, choose **More info**, then **Run anyway**.

It opens with two moons about to collide, and with one thing to do: grab the moon and throw it. Press **Controls**, or **H**, for everything else. Close the panels with the cross on them or **H**, and the picture has the screen again, with the bar and that button on it. It begins in slow motion. A while after your throw, or as soon as you open the panels, time gets up to its usual speed. For an untouched ring, choose **One moon outside the ring** under **Start with**.

If it ever says that the graphics card stopped answering, the card had more to do than it could finish in time. Close other programs that use it, such as a game or a video, and start again with fewer particles or a lower speed.

## Controls

- Drag the background: turn the view. Right or middle drag: move it. Wheel: zoom. **C** resets the view.
- Drag a moon: put it on a new orbit. Let go while moving: throw it. **Esc** cancels.
- Pull at a moon with the right mouse button: push it where it is. Time stands still, the push is added to the motion the moon has, and a line shows where that takes it, with the pull of the other moons. This also works outside the ring, as long as the new path comes within radius 1.1. (The ring's own moon starts at 1.0.) That is a limit of the game, to keep moons near the ring, and says nothing about physics. Let go to send it off. Let go on the moon, or press **Esc**, and nothing changes. With a touchpad, press **Aim a push** in the Controls panel, then point and click.
- **Space** pauses. **[** and **]** halve and double the speed. **R** starts again.
- Drag the bar at the bottom: go back in time. **Left arrow** goes back 5 seconds, **Right arrow** ahead, and **Ctrl + Z** goes to just before the last throw. The run waits there. Press **Space** and you see again what happened, throws and all, and at the end the run goes on. If you throw, push, add or change a moon instead, or switch **Solid moons** before the first throw, what came after is dropped, and its marks with it. Until then nothing is lost, and **Save** keeps all of it. The marks on the bar are your changes: click one to go to just before it.
- **V**, or **Save clip** on the bar: save the last 15 seconds as a video in your Videos folder. If you have gone back on the bar, it saves the 15 seconds from there on. The run waits meanwhile, a few seconds with 1 million particles, and then goes on as before. **Esc** stops it.
- **A** adds a moon, up to eight. Throw one at another for a flash and debris; until your first throw, a line on the screen says so. Click a moon, or its line in the Controls panel, to select it. **Apply** sets its mass and **Remove** takes it away.
- **F** turns the view with the selected moon. **T** tints the particles that have passed close to a moon.
- **E** switches the blue ring of a collision off and on. The flash and debris have a box of their own in the panel.
- **M** changes the colours, **O** hides the moons' orbits and numbers, **H** closes and opens the panels.
- The amber line "Exploratory: to look at, not to measure." is there from the first moved moon on, in clips too. Click it to read what it means.
- The Controls panel also sets the number of particles and what a run starts with, and saves and replays runs. **More details** on the left panel shows timings and settings.

## Try first

1. Drag the moon through the ring and let go while the mouse is moving. The particles it hits splash off it, sideways and up. The run goes into slow motion by itself until the moon has passed, and less so when it comes round again. Press **T** to tint the particles that have passed close to it.
2. Let it run for a minute. The moon slowly shapes the ring.
3. Click the throw's mark on the bar at the bottom. Press **Space** to see it again, or throw the moon another way.
4. Raise the moon mass, press **Apply**, and throw it again.
5. Under **Start with**, choose **Two moons sharing an orbit**. The view turns with moon 1. About every 12 seconds the moons approach each other, swap orbits and part again: watch the orbit radii in the panel change places. Saturn's moons Janus and Epimetheus do this every four years.
6. Press **A** a few times and throw the moons at each other. Moons that touch merge, with a flash and debris. Press **[** a few times first to see it in slow motion.
7. Untick **Solid moons: the ring splashes** in the Controls panel, and particles go through the moons, as they do when you start the program with options. If a moon has already been moved in this run, a yellow button appears that starts a new one.
8. Press **Save**, then **Open and replay**: the same run plays back exactly.

## Ring patch: particles up close

Press **Ring patch** in the Controls panel. You see a small square of ring, repeated in every direction, whose particles bounce off each other and pull on each other. The big ring waits until you press **Back to the big ring**.

1. Watch for ten seconds. Gravity gathers the particles into slanted clumps that keep forming and tearing apart. These are self-gravity wakes, and Saturn's A and B rings have them.
2. Press **G** to turn gravity off. The clumps dissolve. Press **G** again and they come back.
3. Zoom in with the wheel until you see single particles, then press **[** a few times for slow motion.
4. Lower **Distance from the planet**. Closer in, the planet's tide wins and clumps stay small.
5. Raise the density, or lower the bounciness.
6. Pick more particles, up to 2 million, and zoom out with the wheel. From far above, the clumps form a pattern of long, slanted lanes. With 60,000 particles the same piece of it repeats over and over. With 2 million it fills the whole view.

Drag turns the view and right drag moves it. **Space** pauses, **R** starts again, **C** resets the view and **H** closes and opens the panels.

### Throw a boulder into it

1. Press **B**. Time stops, and a boulder sits in the ring where you look.
2. Grab it and let go while the mouse is moving. A line shows its way. If you hold still when you let go, it starts there as a small moon.
3. The first three seconds are slow motion. The view goes along and rises, so that you see the lane that the boulder leaves. Drag or use the wheel, and the view does what you want. Right drag or **C** leaves the boulder.
4. Drag it to grab it again, whenever you like. A click on it does nothing. **Ctrl + Z** goes back to just before the last throw. Try another way, or another size.
5. **Take it out** removes the boulder. While it is in your hand, **Esc** puts it back: away, or on its way as before if you took it from the ring.

Large and fast ones do the most. The lane is easiest to see with gravity off, because the gaps between clumps are as wide. A fast throw among 2 million particles can make time run slower for a few seconds.

What is invented: the boulder is a smooth ball of the same ice that never breaks, turns or sticks. Particles in the place where it starts are moved elsewhere. Every copy of the patch has a boulder of its own, so you may see several. Its looks are decoration.

### Good to know

Another number of particles or density needs a new patch. The one you see goes on until that is ready, which takes up to 4 seconds. **Cancel** or **Esc** stops it.

If your graphics card cannot keep up, the picture stays smooth and time runs slower. The left panel then says so, and has a button for a number of particles that runs at full speed. In the list, such numbers are marked **slower**. The graphics built into a processor get a coarser picture, too. The blue line at the bottom says how gravity works: up to 60,000 particles, each pulls on every other one. With more of them, or on a slower card, only near ones do that one by one, and those further away pull in groups.

It is exploratory and makes no accuracy claim, as the amber line at the bottom says; click it for the reasons. Particles are drawn at the size they collide with. Too far away to see single ones, the picture shows the light of all of them together. They all have one size, do not spin or rub, and never stick or break. The pattern repeats, because the patch continues with copies of itself.

## More particles

It starts with 1 million. Pick another number in the **Particles** list on the Controls panel. That starts a new run, so save the current one first if you want to keep it. Numbers your graphics card has no room for are grey.

10 million is a good next step. With a moon that nobody touched, 50 million ran at about 165 frames per second on an RTX 5060 Ti at the usual speed, and 100 million at about 80. A large ring takes a second or two to load. You keep playing with the ring you have until it is ready, and **Cancel** or **Esc** stops it. If your graphics card cannot hold both, the old ring goes first and 1 million particles stand in for it; the screen says so. If only the memory for solid moons is missing, the ring starts without them, and the panel says so. If a large ring fails to load, you get a message and play on with the ring on screen.

## What it does not model

- In the big ring, particles feel the planet and the moons, but **not each other**: no collisions, clumping or ring gravity. The ring patch has those. The moons feel each other, but not the particles.
- So real gaps with sharp edges, such as the Cassini Division, and narrow rings held in place by shepherd moons do not form here. The moons are also far heavier than those in Saturn's rings.
- The planet and moons pull as points. A moon merges with another, or is lost to the planet, when the discs you see touch. The discs are much larger than real moons would be. Particles splash off them, or go through them if the moons are not solid.
- Moons are solid from the start, and particles splash off them by a simple made-up rule. They then fly through the ring and through each other. Real ice would break and partly turn to vapour.
- The flash, shock ring and debris of a collision between moons are decoration, like the planet's bands and the shadows. The particles do not feel them.
- The stars are the real sky as seen from Saturn, with the ring in Saturn's ring plane. Faint ones are brightened, and the haze is decoration. Star data: Bright Star Catalogue, 5th Revised Ed. (Hoffleit & Warren 1991), via VizieR, CDS Strasbourg.
- Accuracy was checked only on an RTX 5060 Ti, for up to 1 million particles, ten moon periods and a moon nobody touched. Anything else, a throw included, is for exploring. The Accuracy line on screen says which applies.
- Paths of particles that have passed close to a moon (**T** tints them) are not reliable one by one. How many are lost, and how full each part of the ring is, was tested against a much finer simulation for up to 100 moon periods, but only with moons that are not solid. What passes by a solid moon without touching it ends up the same. What splashes off it follows the made-up rule. Let a heavy moon run for much longer and too many particles get lost.
- Close to a moved moon there is more to work out. At normal speed you will not notice. With 50 million particles and moons that are not solid, the top speed is 12 moon periods a second instead of 16, and 11 with the heaviest moon.

## Files

Clips go into your Videos folder as `Cosmos Engine clip.mp4`, `Cosmos Engine clip-2.mp4` and so on, and never replace one another. They are 1080p at 60 pictures a second and stay under 20 MB. The N editions of Windows can save them only with Microsoft's Media Feature Pack.

Saved runs go into the program's folder unless you type another path. Saving again makes a new file (`ring-run-2.cosmosrp`) and keeps the old one. To play one back you can also drop it on `cosmos-engine.exe`. The graphics library keeps a small cache in `%LOCALAPPDATA%\cubecl`. To uninstall, delete both folders.

A run saved by another version or on another computer opens too, but may not play back exactly; the left panel then says so. v0.1.0 cannot open runs with several moons, and v0.2.0 none in which a moon was moved with a newer version. Runs that were saved with v0.2.0 or before open here and play back as they were, also where that version lost too many particles near a moon. A damaged file is refused.
