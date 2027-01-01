# Playing with the Cosmos Engine sandbox

A planet, up to eight moons and a ring of a million particles. Move or throw a moon and see what it does to the ring. Then go on to the Sun, the planets with 1.46 million real asteroids, Saturn's own ring, and a black hole. Worlds that hit each other break, and you can build a system of your own.

| To get to | |
|---|---|
| [The Sun, the planets and the asteroids](#the-solar-system) | **To the planets** at the top of the ring |
| [A world that breaks](#break-a-world) | Among the planets, **The Moon falls on the Earth** at the left |
| [Your own system](#your-own-system) | Among the planets, **Your own system** at the top |
| [The Sun up close](#to-the-sun) | From there, double-click the Sun |
| [Saturn's ring](#into-saturns-ring) | From there, double-click Saturn, then **Enter** |
| [A black hole](#a-black-hole) | **To the black hole** at the top |
| [The ice up close](#ring-patch-particles-up-close) | In the ring, click the ice |

**Esc** leads one step back from everywhere, and so does a button at the top.

## Requirements

- 64-bit Windows 10 or 11.
- A graphics card with a Vulkan driver from its maker. Built for and tested on an NVIDIA RTX 5060 Ti. It also ran on the AMD graphics built into a Ryzen 7 9700X, at about 15 frames per second in a large window. Nothing else has been tried.
- For more than 1 million particles, about 1 GB of graphics memory per 15 million particles plus 0.7 GB, and a fast card.

## Start

1. Extract the whole zip into a folder of your own, such as Documents. Keep the folder together: the planets' pictures are in `maps`, and the asteroids in `known-asteroids.bin`. Do not run it from inside the zip: these would be missing and saved runs would be lost.
2. Open `cosmos-engine.exe`. Windows may say "Windows protected your PC", because the program is not signed. If you got it from the project's own GitHub page, choose **More info**, then **Run anyway**.

The first start takes some seconds longer, while the graphics driver gets ready. It opens with two moons about to collide, and with one thing to do: grab the moon and throw it. What you need is around the picture: time and undo at the bottom left, moons to drag out in the middle, the line of time below. Press **Numbers**, or **H**, for everything there is to measure and to set, and again to have the picture back. It begins in slow motion. A while after your throw, or as soon as you open the panels, time gets up to its usual speed, at which the outer moon goes round in 16 seconds. For an untouched ring, choose **One moon outside the ring** under **Start with**.

If it ever says that the graphics card stopped answering, the card had more to do than it could finish in time. Close other programs that use it, such as a game or a video, and start again with fewer particles or a lower speed.

## Controls

- Drag the background: turn the view. Right or middle drag: move it. Wheel: zoom. **C** resets the view.
- Drag a moon from the bottom into the ring. Let go still, and it orbits. Let go while your hand is moving, and it flies. Or click it, and click where it should go. **A** takes one too. There can be eight moons.
- Drag a moon of the ring: the same. Drag it to the bottom, and it is put away. Time waits while you hold one, and slows down when your hand comes near one. A white line shows where it would go, a dotted circle how near or far it may be let go. **Esc** cancels.
- The arrow at the bottom left, or **Ctrl + Z**: take back what you did last, up to 25 deeds in a run and up to 4 runs before it. The run goes back to that moment and on from there as if you had not done it. **Ctrl + Y** does it again. In a saved run the arrow goes to just before the last throw.
- Click a moon: a card opens beside it. It says how heavy the moon is and what orbit it is on, and the slider makes it bigger or smaller at once. **Go there** brings the view close to the moon and keeps it there; a double click does the same, and **Esc** leads back. **Push** waits for you to point and click. **Copy** puts another one like it in your hand. **Put away** takes it out of the ring, and so does the **Delete** key. A click beside the card, or **Esc**, closes it. The planet and the ice have a card too, and the one of the ice leads to the ice up close.
- Pull the arrow at a moon with a card: push it that way. Or pull at any moon with the right mouse button. Time stands still, the push is added to the motion the moon has, and a white line shows where that takes it, with the pull of the other moons, and whether it will run into something. The arrow ends where the rules of the game allow no more. This also works outside the ring, as long as the new path comes within radius 1.1. (The ring's own moon starts at 1.0.) That is a limit of the game, to keep moons near the ring, and says nothing about physics. Let go to send it off. Let go on the moon, or press **Esc**, and nothing changes. With a touchpad, click the arrow or **Push**, then point and click.
- **Space**, or the big button, pauses. The buttons beside it, **Down** and **Up**, or **[** and **]**, halve and double the speed. **R** starts again. Undo brings the run from before back, with everything that could be undone in it. The same goes for another number of particles, another start and a saved run that you open.
- Drag the bar at the bottom: go back in time. **Left arrow** goes back 5 seconds, **Right arrow** ahead. The run waits there. Press **Space** and you see again what happened, throws and all, and at the end the run goes on. If you throw, push, add or change a moon instead, or switch **Solid moons** before the first throw, what came after is dropped, and its marks with it. Undo brings it back. Until then nothing is lost, and **Save** keeps all of it. The marks on the bar are your changes: click one to go to just before it.
- **V**, or **Save clip**: save the last 15 seconds as a video in your Videos folder. If you have gone back on the bar, it saves the 15 seconds from there on. The run waits meanwhile, a few seconds with 1 million particles, and then goes on as before. **Esc** stops it.
- Throw one moon at another for debris. The game says who ran into whom. Under **Numbers** the moons have a list with their masses and orbits: **Apply** sets the mass of the one chosen there, and **Remove** takes it away.
- **F** turns the view with the selected moon. **T** tints the particles that have passed close to a moon.
- **M** changes the colours, **O** hides the moons' orbits and numbers, **H** closes and opens the panels.
- The amber line "Exploratory: to look at, not to measure." is there from the first moved moon on, in clips too. Click it to read what it means.
- **Numbers** also sets the number of particles and what a run starts with, and saves and replays runs. **More details** on the left panel shows timings and settings.

## Try first

1. Drag the moon through the ring and let go while the mouse is moving. The particles it hits splash off it, sideways and up. The run goes into slow motion by itself until the moon has passed, and less so when it comes round again. Press **T** to tint the particles that have passed close to it.
2. Let it run for a minute. The moon slowly shapes the ring.
3. Click the throw's mark on the bar at the bottom. Press **Space** to see it again, or throw the moon another way.
4. Click the moon, make it bigger with the slider, and throw it again.
5. Under **Start with**, choose **Two moons sharing an orbit**. The view turns with moon 1. About every 12 seconds the moons approach each other, swap orbits and part again: watch the orbit radii in the panel change places. Saturn's moons Janus and Epimetheus do this every four years.
6. Drag a few more moons into the ring and throw them at each other. Moons that touch merge, and debris flies. Press **[** a few times first to see it in slow motion.
7. Tick **The ring stops the spray** under **Numbers** and throw a moon in. What splashes off runs into the ring in front of the moon: a bright bow, and two glowing rims along the lane. The slider sets how dense the ring is. The denser, the flatter the explosion.
8. Untick **Solid moons: the ring splashes** under **Numbers**, and particles go through the moons, as they do when you start the program with options. If a moon has already been moved in this run, a yellow button appears that starts a new one.
9. Press **Save**, then **Open and replay**: the same run plays back exactly.

## Ring patch: particles up close

Click the ice and then **See the ice up close**, or press **Ring patch** under **Numbers**. You see a small square of ring, repeated in every direction, whose particles bounce off each other and pull on each other. The big ring waits until you press **Back to the big ring**.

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

It is exploratory and makes no accuracy claim, as the amber line at the bottom says; click it for the reasons. Particles are drawn at the size they collide with. Too far away to see single ones, the picture shows the light of all of them together. They all have one size, unless you choose a mix under **Sizes**: from 1 to 5, or from 1 to 10, which is about the range in the brightest ring. A mix is a new patch. They do not spin or rub, and never stick or break. The pattern repeats, because the patch continues with copies of itself.

## The solar system

**To the planets** at the top of the ring. The ring waits for you. The planets stand where they are today, and every light dot is a real asteroid.

1. At the right is a list of all worlds: click one to fly there, from wherever you are. The planet you are at shows its moons below it. **,** and **.** go to the one before and the next. Click **Worlds** to fold the list away. A double click on the Sun, a planet, a moon, a named asteroid or its name leads there too. **Esc**, or the button at the top that says where, brings you back; **C** shows the whole belt. A name with an arrow at the edge is a world outside the picture. The wheel goes nearer, a drag turns the view, a right drag looks around.
2. At the bottom lie a Moon, an Earth, a Jupiter and a star. Drag one out, as you do the moons of the ring. Let go still, and it goes round the Sun, or the planet you hold it beside. Let go while your hand is moving, and it flies. Or click it, and click where it should go. What you drag down there is put away, also a planet. There can be 20 bodies beside the Sun. Throw a star through the belt: asteroids that turn blue are no longer bound to the Sun.
3. Every planet and our Moon can be taken and thrown too, from afar or from close by. Time waits while you hold one, a line shows where it will go, and words say how that ends. Beside a planet, what you carry a little way comes as near to it as it looks. **Ctrl + Z** or **Undo** takes it back. Click a planet, the Moon or the Sun for a card: change how heavy it is, push it, copy it, put it away, or try what others tried. The moons of other planets are only drawn, and go where their planet goes.
4. **Slower** and **Faster** beside the date, **Down** and **Up**, or **[** and **]** change how fast time runs, from 10 minutes a second to 100 years; **Space** stops it. It begins at a month a second. Where you come to a planet it slows down by itself, and it stays so when you leave, so nothing whirls while you look for the next place. After a throw it gets faster again, unless you have set it yourself. Beside a world that will hit something, time runs fast at first and slower towards the end, so you see all of it in about half a minute. Near your hand things go slower, so that you can catch them. The bar at the bottom and the left and right arrow go back in time.
5. Click **what is real here** at a planet or a moon to read whose pictures it wears, and from when. Jupiter's four large moons, seven of Saturn's and Neptune's Triton are there beside their planets, and a double click leads to them as well.

**Before you go back to the ring, press Save** if you want to keep what you did here. The panel at the top left has it. **Esc** twice, or **Back to the ring** at the top, leads back, and the next visit begins today again. If something would be lost, it takes a second click.

If the pictures of a planet are missing or damaged, it is shown with a small map, and the same page says why. It also keeps the small map while the graphics card has too little free memory. Without `known-asteroids.bin` the asteroids are made up, and the screen says so.

What is real: the orbits of the asteroids are the Minor Planet Center's, the planets, our Moon and the Sun start where JPL has them and pull at each other from there. After a hundred years a planet is right to some ten thousand kilometres, if nobody threw anything, and an asteroid only to about a million. What is not: asteroids do not pull or touch, and dots are far larger than what they stand for.

## Break a world

Among the planets, click **The Moon falls on the Earth** at the left. The camera goes to the Earth, and the Moon comes down after about five days, which take half a minute. Or throw Mars, Venus or any moon at another one by hand.

1. When they are about to touch, both become up to 100,000 pieces, and time slows down to minutes a second. The first time it can take a moment until the pieces are ready. Time waits then, and the screen says so.
2. **Faster** and **Slower** work here too. Watching a whole day takes a few minutes. After that day what still hangs together goes on as worlds.
3. **Ctrl + Z** puts it all back.

What is real: how the pieces move, how hot they get and what melts. What is drawn is under **what is real here**, below the world while it breaks. Jupiter, Saturn, Uranus, Neptune, stars and anything heavier than ten Earths do not break. They swallow what hits them.

You can save in the middle of a hit. When you open that run, the hit is worked out again from the start while everything else waits, and it may end a little differently. Once a hit is over its result is part of the run and never changes. If you change one of the two worlds before then, or something else falls in, they count as one.

Graphics built into a processor are slow at this: on the AMD graphics of a Ryzen 7 9700X, in a window of 1280 x 720, a hit runs at about 10 pictures a second. With `--no-break-worlds` worlds merge as before, without the pieces.

What came of the last hit stays in the panel at the top left, under **The last hit**: how fast it was, what is left, and how much flew off. **Go to what is left** takes you there.

A run saved with v0.4.0 or before stays as it was: worlds in it become one when they hit. Press **Start again**, and they break. To have it the old way everywhere, start the program with `--no-break-worlds`.

## Your own system

Among the planets, click **Your own system** at the top. There is one star, and time waits for you.

1. Drag a world in from below and let go: it goes round the star. The circles show how far the Earth, Jupiter and Neptune are from our Sun.
2. Double-click a world to go there. Drag a small one up and let go beside it, and it is its moon.
3. Click anything for a card: how heavy it is, how large, and which type of world. The star has one too, without a type. Another type changes the look, the size and what the world is made of, and so whether it breaks. Its mass stays.
4. Worlds break here as well.
5. **Save** in the panel at the top left keeps it (`my-system.cosmosbelt`). The next time that name is already there, and **Open** brings it back. You can also drop the file on `cosmos-engine.exe`.

**The real planets** at the top leads back. If you have not saved, it takes a second click.

## To the Sun

Among the planets, double-click the Sun or its name. It stands before you, with grains, spots, loops and clouds.

1. **Eruption** or **E** starts one where you can see it. Or click the Sun's edge, and it starts there. Now and then one comes by itself. Its age, height and speed are over the button. Some tear off, some fall back whole, some are only a jet.
2. **Down to the loops** or **L** takes you low over the ground. The wheel and a drag work as elsewhere.
3. The buttons at the bottom left are the Sun's own time: a minute in a second at first, down to real time, up to 8 minutes. **Space** stops it. The planets wait meanwhile, unless a star of yours is on its way or something is falling into the Sun: then you see it come down.
4. **Quiet**, **Usual** and **Very active** (keys **1** to **3**) at the bottom right set how active the Sun is. Very active has the groups of spots of 8 August 2024 on one side, and at times two eruptions at once.
5. **Back to the planets** or **Esc** leads back.

The colours are those in which NASA shows the Sun's ultraviolet light; the fusion itself is hidden deep inside, and what you see is its heat arriving at the surface. What is real there, and what is made up, is under **What is real here?**. Graphics built into a processor show a simpler Sun without eruptions.

## Into Saturn's ring

From the asteroid belt, double-click Saturn. The ring loads while you fly.

1. **Into the ring** or **Enter**: the painted ring turns into particles, where you are. The day goes on.
2. A moon waits beside it. Drag it, pull and let go, as in the other ring. Everything you know from there works here. A click on **Numbers** opens the panels.
3. **Esc**, or turning the wheel far out, leads back to the planets. From there you see what you did.
4. Come back whenever you like: the ring is as you left it, and says from which day.

**The ring stops the spray** is not offered here. Its rule was made for the other ring.

**Save** in either panel puts the belt, the ring and your visits into one file (`journey.cosmosjourney`). Open it in the belt's panel, or drop it on `cosmos-engine.exe`. It plays the belt to where you were, and the ring waits as you left it.

Good to know: if your graphics card cannot hold both, the asteroids wait in ordinary memory while you are at Saturn, and come back when you fly away. If you go back in the belt to before you were done in the ring, and on from there another way, the ring is as Cassini measured it again.

What is real there: the particles lie where Cassini found the ice in 2008, and go round as fast. What is not: they do not touch each other, Saturn is perfectly round, and its own moons do not pull. So nothing keeps the gaps open, and one of your moons fills the narrow ones within days. What a moon has thrown up out of the ring is not to be seen from outside.

## A black hole

**To the black hole** is at the top of the ring and of the solar system. Both wait for you. The way back is at the top, or **Esc**.

1. Drag goes around it, the wheel nearer. A right drag looks around. **F** flies you there.
2. **1**, or **Throw a star at it** at the top, throws a star that is torn apart as gas, at another, smaller hole: the giant would swallow it whole. Making the star takes about half a minute after you arrive, and the screen says how far it is. **]** runs it faster if the card can, **0** leads back. On built-in graphics, and at a hole that spins, a simpler star falls: loose pieces that do not feel each other.
   **2** and **3** throw such a simpler star, wider or straight in. **0** takes it away.
3. **G** lets you fall in. **C** brings you out again.
4. **M** is the movie look: warmer colours, brought closer together. The accurate look comes first.
5. In the panel are its spin, its mass and five known holes. **H** hides the panel. **Space** stops time, **[** and **]** change its speed.

What is real: how light goes around the hole, how its colour changes, and how hot a thin disc is, from Einstein's equations. What is made up is under **What is real here?**: above all the pattern of the disc and the brightness of a torn star. `--no-gas-star` leaves the star of gas out.

## More particles

It starts with 1 million. Pick another number in the **Particles** list under **Numbers**. That starts a new run. Undo brings the one from before back until you close the game, and **Save** keeps it for good. Numbers your graphics card has no room for are grey.

10 million is a good next step. With a moon that nobody touched, 50 million ran at about 180 frames per second on an RTX 5060 Ti at the usual speed, and 100 million at about 100. A large ring takes a second or two to load. You keep playing with the ring you have until it is ready, and **Cancel** or **Esc** stops it. If your graphics card cannot hold both, the old ring goes first and 1 million particles stand in for it; the screen says so. If only the memory for solid moons is missing, the ring starts without them, and the panel says so. If a large ring fails to load, you get a message and play on with the ring on screen.

## What it does not model

- In the big ring, particles feel the planet and the moons, but **not each other**: no collisions, clumping or ring gravity. The ring patch has those. The moons feel each other, but not the particles.
- So real gaps with sharp edges, such as the Cassini Division, and narrow rings held in place by shepherd moons do not form here. The moons are also far heavier than those in Saturn's rings.
- The planet and moons pull as points. A moon merges with another, or is lost to the planet, when the discs you see touch. The discs are much larger than real moons would be. Particles splash off them, or go through them if the moons are not solid.
- Moons are solid from the start, and particles splash off them by a simple made-up rule. They then fly through the ring and through each other. Real ice would break and partly turn to vapour.
- With **The ring stops the spray** ticked, fresh spray can hit the ring close to the moon. That rule is made up too, and spray that comes down later still passes through. It takes a lot of work, so time may slow down while the moon is in the ring. With 50 million particles the motion is uneven then at one moon period a second or more, and with the heaviest moon in slow motion too. With 25 million it was still even. At 3 periods a second or more, or with a second moon over the ring, the spray passes through.
- How moons go on after a collision is worked out. The dust and the debris are drawn, though each piece flies on a true path. They glow only after a fast hit: at 5 km/s ice stays too cold for that. The torn ice and the powder close around a moon in the ring are drawn too. The particles do not feel them.
- The stars are the real sky as seen from Saturn, with the ring in Saturn's ring plane. Faint ones are brightened, and the haze is decoration. Star data: Bright Star Catalogue, 5th Revised Ed. (Hoffleit & Warren 1991), via VizieR, CDS Strasbourg.
- Accuracy was checked only on an RTX 5060 Ti, for up to 1 million particles, ten moon periods and a moon nobody touched. Anything else, a throw included, is for exploring. The Accuracy line on screen says which applies.
- Paths of particles that have passed close to a moon (**T** tints them) are not reliable one by one. How many are lost, and how full each part of the ring is, was tested against a much finer simulation for up to 100 moon periods, but only with moons that are not solid. What passes by a solid moon without touching it ends up the same. What splashes off it follows the made-up rule. Let a heavy moon run for much longer and too many particles get lost.
- Close to a moved moon there is more to work out. At normal speed you will not notice. With 50 million particles and moons that are not solid, the top speed is 12 moon periods a second instead of 16, and 11 with the heaviest moon.

## Files

Clips go into your Videos folder as `Cosmos Engine clip.mp4`, `Cosmos Engine clip-2.mp4` and so on, and never replace one another. They are 1080p at 60 pictures a second and stay under 20 MB. The N editions of Windows can save them only with Microsoft's Media Feature Pack.

Saved runs go into the program's folder unless you type another path. If Windows does not let the program write there, it says so, and another path helps. Saving again makes a new file (`ring-run-2.cosmosrp`) and keeps the old one. To play one back you can also drop it on `cosmos-engine.exe`. The graphics library keeps a small cache in `%LOCALAPPDATA%\cubecl`. To uninstall, delete both folders.

A run saved by another version or on another computer opens too, but may not play back exactly; the left panel then says so. v0.1.0 cannot open runs with several moons, v0.2.0 none in which a moon was moved with a newer version, v0.3.0 none in which the ring stopped the spray, none from Saturn's ring and none from the solar system, and v0.4.0 none from the solar system that were saved with a newer version. Runs that were saved with v0.4.0 or before open here. Those of v0.2.0 or before play back as they were, also where that version lost too many particles near a moon. A damaged file is refused.
