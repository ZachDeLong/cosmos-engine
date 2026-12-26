# Before 0.4.0 goes out

State of 25 December 2026, night. **[x]** done, **[!]** failed or only in part, **[ ]** not done, with the reason.

## 1. For Zach, five minutes

Close every other Cosmos window first: a busy card shows a simpler Sun.

1. Open `cosmos-engine.exe` in the extracted folder. Grab the moon it points at and throw it through the ring.
2. Press **To the planets**, then **Space**, so that they stand still. Double-click Earth. **Esc** leads back.
3. Double-click Saturn, press **Enter**, throw a moon into its ring. **Esc** until you see all the planets.
4. Double-click the Sun and press **Eruption**.
5. **Back to the planets**, **To the black hole**, then **1**. Back, and **Back to the ring**: is it as you left it?
6. Accept [ADR-043](../decisions/ADR-043.json) (solid moons) or say why not. It is still "provisional", though every player gets it.
7. Read the [release notes](../packaging/RELEASE-NOTES-0.4.0.md), above all "What isn't real".
8. Look at the sheet of all places ([LOOK.md](LOOK.md)). Then say yes, and section 6.

## 2. Checks without hands

- [x] fmt, clippy and `cargo research check` on the commit of the package. Candidate 8 (4575c617): passed. With ring light and the giant (7eac26d9): passed. With the new moons and the memory check (b504f08a): passed. With all planets to throw (9f904e96): passed. With the day kept in a saved run (bc0fbe3f): passed. With the planets waiting for the ice (addf81b9): passed; after it only texts and a check script.
- [x] All tests with `COSMOS_REQUIRE_GPU=1` on the RTX, on the commit of the package. Candidate 8: 934 passed, none failed, 41 ignored, one commit of texts before it (f90631c2). With ring light and the giant (7eac26d9): 938 passed, none failed, 42 ignored. With the new moons and the memory check (b504f08a): 944 passed, none failed, 42 ignored. With all planets to throw (9f904e96): 985 passed, none failed, 47 ignored. The run before that had one failure: held Saturn, Uranus and Neptune were not told where they go, which was mended. With the day kept in a saved run (bc0fbe3f): 987 passed, none failed, 47 ignored. With the planets waiting for the ice (addf81b9): 988 passed, none failed, 47 ignored; after it only texts and a check script. All with the tests in the documentation.
- [x] The large tests that are ignored by default: `cargo test --release -p cosmos-gpu --test compact --test solid -- --ignored`. Three passed on the RTX, 24 December.
- [ ] The tests on the built-in AMD graphics (`VK_LOADER_DRIVERS_SELECT='*amd*'`). Those of the Sun, the planets and the flight passed on 24 December. `a_click_on_the_flying_boulder_changes_nothing` failed there once on a busy PC and then passed four times alone: cause unknown.
- [ ] `ring_rounding -- kernels` with the driver of the day. It needs an idle computer, and several helpers share this one tonight.
- [x] All five `.spv` files built again from a copy of `shaders` and compared: the same to the last byte ([how](DEVELOPING.md#gpu)). Again for those that changed since: Sun and black hole (7eac26d9), planets (5e05a562). None changed with the planets to throw.
- [x] Old runs in the new program: seven saved with 0.2.0 and 0.3.0 end with the same digest as in their own version (built-in graphics, candidate 1).
- [x] New runs in old programs. 0.3.0 refuses a run with the new spray switch ("unknown event code 8") and a saved belt ("bad magic bytes") with a message. It opens a run that uses nothing new and ends with the same digest. 0.2.0 did not open any of the three new files that were given to it: it says "unknown argument" in its error box and closes.

## 3. The package

- [x] Extracted to a folder with a space and an umlaut, it starts without options, with a million particles, and finds its maps and asteroids (built-in graphics). With the maps of eleven moons the download has 143 MB, 72 MB more than before.
- [x] A program file that the AMD driver had not seen before: the ring after 6 to 8 seconds, "Grab this moon" after about 20. Windows called the window dead for a moment after 5 seconds. That was mended and is gone in two more starts.
- [x] The first seconds of a cold start, as the screen shows them. Candidate 5 stood there white for over four seconds, three times of three. Since then the window is dark from the first moment (six of six starts), and after half a second it says "Getting ready" (three of three). The start over the whole screen, on the main monitor: also below.
- [x] Without the folder `maps`, with a damaged map, and without the asteroid file it starts and says in a sentence what is missing.
- [x] A saved ring and a saved belt given to the program as a dropped file is given: both open.
- [x] A folder without write rights: it starts, saving there says "cannot write ... Access is denied", and another path works. Tried with a saved run (`--save-on-exit`), not with the button.
- [x] Played on the RTX by a script with the mouse, in a folder with a space and an umlaut (25 December, first build of candidate 7). Twice as a stranger, 1920 x 1080 and 1600 x 900: throw, black hole and back, planets, Saturn and into its ring with a throw, the Sun with an eruption, the hole from the planets, back to the ring. The ring was as it was left, but for the lights of the buttons. The longest stops were 0.12 and 0.14 s, on the way to a place. Once as somebody who clicks everything fast, 277 clicks in 100 s: no crash, it closed in good order, longest stop 0.18 s.
- [x] Six moons from the bottom thrown one after another, all three sizes: each has its face, and the light of the planet and the ring.
- [!] The sixth of them stopped the picture for 0.46 s. In slow motion the program makes no kernels ahead, and each new number of moons needs one. As in the versions before.
- [x] Start without options, over the whole screen of the main monitor, two cold starts: dark from the first moment, the ring after three seconds.
- [ ] Frame times and stops on a quiet card (RTX, 1920 x 1080, by the program's own scripts). Candidates 4 and 5, eleven runs: medians 3 to 7 ms; once loaded, the worst was 8 ms in the ring, 11 ms in Saturn's ring and at the Sun, 15 ms at the black hole; while loading, the longest stop was 109 ms.
- [x] Candidate 8 played by a script with the mouse, 1920 x 1080 on the second monitor, 25 December: all ways between the places, the ring as it was left (1.7% of the picture differs by more than 8 of 255, among it the lights of the buttons and a line of text), the Sun at its three levels with eruptions, from far and low, a star thrown into the Sun, two moons in the opening and two by throwing, Save, start over, Open, Save clip and Show it. Closed in good order each time. Longest stop 0.36 s, when the ring started over after a save; 0.16 s otherwise, other programs running. Not done: a planet into the Sun by hand (Jupiter was out of the picture after the star).
- [x] Stops with the new moons (candidate 7, cold start, 1280 x 720, other programs running). Five moons put into the ring, one every eight seconds: no frame over 18 ms once the ring was there. One every second: three stops of 0.20 to 0.26 s, because each new number of moons needs a kernel of its own and there was no time to make it ahead. First flight to Mimas 37 ms, to Saturn 59 ms, to Io, Triton and our Moon none over 14 ms.
- [x] The two ways at the top in a small window. They are free of the other words at 1280 x 720, and at 125% and 150% of that. In the opening the moon to be thrown could lie under **To the black hole** at 150%, and a click there went to the hole. Since then a button that would lie over that moon is not there until the moon has moved on. Clicked in the opening at both sizes: nothing led to the hole.
- [x] A saved solar system comes back on the day it was saved. Until candidate 11 it came back at the last full step of the asteroids, up to 65 days earlier at any speed; all in it was right for that day. Since then the file has those days too (`a_saved_run_comes_back_as_it_was`): nothing thrown, Saturn, the Earth, the Moon or a star thrown, each the same to the last bit, and later too. A file of candidate 11 opens in the new program, and one of the new program in candidate 11; both end as they were saved.
- [x] **See the ice up close** and **To the planets** clicked one right after the other ended the program, in every candidate until now. Since then the ring stays until one of the two is there. Whoever clicks the second only when the first is about to open gets the first. The check `doors` in `verify.py` does it twenty times; the build before the mend ends in it within seconds. Candidate 12: 40 times on the RTX, 19 on the built-in graphics, no crash. Still open: **To the black hole** clicked right after the ice can lead to the ice instead.
- [x] A black hole of 100 billion Suns that spins fast has a dark disc with a bright middle. That is physics: a separate calculation agrees at 624 places, brightness to 0.3%. One fault beside it is mended after candidate 12: with very little food the small patch that still glows was burnt out. A line on the screen now says that the dark part glows in infrared. Pictures and the 44 tests with "hole" in their name on the RTX (415fb008). The whole suite is due again with candidate 13.
- [x] Save, **Open and replay**, and a clip with **Show it**, in the package: the file is there, the run opens and plays, the folder window opens.
- [ ] Another computer, a Windows without developer tools, one without a Vulkan driver. There is none here.

### Candidate 13

- [x] The heavy black hole (c486a7a7): above.
- [x] Small worlds (bbaf6f30): all 24 maps have the checksums in `maps.sha256` (130 MB), `cosmos_planet.spv` built again from its source is the same to the last byte, fmt, clippy and the research check pass, and so do the tests of the viewer and the reference on the RTX (694 passed, none failed, 37 ignored).
- [x] Small worlds in the window of the program, and on built-in graphics: 14 worlds in the package at 1920x1080, each looked at, none wrong. 21 to 46 pictures a second on built-in graphics, Itokawa the slowest. Pallas took 3.01 ms at 1440p, a hair over the 3 that were the limit.
- [x] The near Sun behind a world (377aa7dd): `cosmos_planet.spv` and `cosmos_sun.spv` built again from their sources are the same to the last byte, fmt, clippy and the research check pass, and the tests of the viewer and the reference on the RTX (701 passed, none failed, 39 ignored).
- [x] The Earth falling into the Sun in the window of the program (ddae0311, RTX, 2560x1440), pushed as a player would and ridden to the end: "Hits the Sun", the way down, the touch, and a minute after, looked at. None of 4180 pictures took over 16.7 ms, 99% were within 11.3, the longest took 13.6.
- [x] The same on built-in graphics, after the merge (24937d91, 1600x960): the ride to the end at 614 km/s, no fault. 32.7 ms a picture in its first ten seconds, 32.1 after them, 23.6 at the planets before.
- [x] The package takes the new maps: `COSMOS_MAPS` has to name their folder. All 24 in the package are the ones of `maps.sha256`. Second round (cac5e0a8): `maps.sha256` still had the old Neptune. The new map, made again from its source, is the same to the last byte, and its sum is entered.
- [x] What is said of a throw is what it does (e1bc6555). The words could be some 130 ms old and say "Hits the Sun" of a throw that was then helped to hit Jupiter. 21 throws at 7 speeds of the hand on the RTX: each had words, and each did what they said. The 98 tests of the planets' place pass. Not tried with a real hand, nor on built-in graphics.
- [x] Easy travel (3c8b178f) and Itokawa's blocks (40268e9d): fmt, clippy and the research check pass, and the tests of the viewer and the reference on the RTX (713 passed, none failed, 42 ignored). No shader changed since 377aa7dd.
- [x] The long picture on the first flight to Saturn is not new. The same flight three times each at 2560x1440: 62, 84 and 75 ms in candidate 12, 65, 71 and 84 ms now. Both put 382 MB on the card in it.
- [x] Itokawa's largest block is a slab with a lit, broken top, looked at in four views. At 1440p Itokawa takes 2.61 ms, and took 2.4 before.
- [ ] Easy travel with Zach's own hand.
- [x] The line of a throw does not flicker while the hand speeds up. Two throws of a star at Jupiter, a picture every 0.03 s: it goes once, after about 0.2 s, and comes back once with "Hits Jupiter". The words that Mimas is in Saturn's shadow come and go as they should.
- [x] The speed of time changed five times during an eruption, stopped, and on again: no jump, and nothing moves while it is stopped (78b5ce29).
- [!] The Earth thrown straight at the Sun mostly ends up in an orbit. It keeps the round-orbit speed of the place where it is let go, a hand gives 40 km/s at most, and **Help me hit it** may take away 35% of the throw. Worked out without a window: at full speed it hits from about 4 au out, from the Earth's own place never. The notes say to use **Push**. A better help comes after 0.4.
- [x] The ride with a falling world (84739d31, 6bd1efa7, 80e90f22) and loops that swing as measured (1c7d62e7) are in. `cosmos_sun.spv` was built again after the loops and is the same to the last byte.
- [x] Two tests that failed on the way, both explained. `the_ring_waits_and_the_belt_catches_up`: the door at Saturn counts whole steps of the ring, some 20 minutes each, so whoever leaves just after midnight reads the day before. The test allows that now, the program is as it was. `a_saved_run_comes_back_as_it_was` failed once in three runs: 1.85 million steps at 200 times the speed, and the asteroids' last digits differ. That is the driver's second version of the kernel ([ADR-052](../decisions/ADR-052.json)); the day and the number of steps were the same.
- [x] Loops that come and go and jets at the edge (56c04365): `cosmos_sun.spv` and `cosmos_planet.spv` built again from their sources are the same to the last byte.
- [x] All tests with `COSMOS_REQUIRE_GPU=1` on the RTX (61e296c6): 1058 passed, 1 failed, 54 ignored. `a_throw_does_what_was_said_of_it` stopped looking after 19 seconds of play. Since ddae0311 the end of a fall into the Sun is shown slowly, and the longest of its 7 falls takes 24. The test waits longer now, and all 21 throws do what was said. Only that test and texts changed after the run.
- [x] A planet that turns fast showed the edges of the cube its map lies on (24937d91), seen on Earth at 8 days a second at the start of the ride. The turn within a picture was read as one long smear, and the card reads each face by itself. Now it is up to 16 looks along the turn, 6 on built-in graphics. A test compares Earth, Jupiter and Saturn with the mean of 96 pictures: the old shader fails it, the new one passes. No edges up to half a turn a picture, on both cards. Slow planets are the same to the last bit on the RTX; on built-in graphics 3 pixels of three pictures differ by 1 of 255. The first ten seconds of the ride at 1920x1080 on the RTX: 2.8 ms a picture as before, the longest 7.8. Built-in graphics show gaps in the streaks at the greatest speeds. `cosmos_planet.spv` built again from its source is the same to the last byte, and the tests of the planets pass; the whole suite was not run again.
- [x] All places, the sheet and a play, in the package (candidate 13, 24937d91), started from a folder with a space and an umlaut in its name. Played with posted messages, not with a real mouse, because the PC was in use. Tray, undo, ride, save and load, opening hit: no crash. Eight of the nine places passed. In the ninth, the ring, the script could not take hold of a moon that flies, three times out of three, and could not in candidate 12 either, which had passed with a real mouse. With time stopped first it is taken hold of and thrown. Not shown in this package: the same with a real mouse and time running. The tests of it pass.
- [x] The Sun of the package before the mend of fast planets (f57637ea), whose Sun is the same, filmed at four speeds from afar and from low: no flicker. At the Sun on built-in graphics 34.1 ms a picture, 34.9 in candidate 12.

## 4. The look

The standard and how the sheet is made: [LOOK.md](LOOK.md).

- [x] The sheet of the package (candidate 12, 680961ff), each view judged. Nothing bad. Weak: the ring against the Sun, and the plain first ring. The moon in the hand is not on it, because it cannot be drawn without a window.
- [ ] Zach has seen the sheet, with every weak view named.

## 5. By hand, by computer

None of these was done for 0.4.0. They need hands, another computer or a night.

**This PC, RTX 5060 Ti**

- [ ] First start as a stranger: throw within a minute, press **A** and throw one moon at the other, click the amber line, open **Numbers** and close it with its cross, press **R**, pick 10 million. Is the speed still sensible?
- [ ] 50 million: throw, aim, a merger. Click the mark of each and press **Space**: you see it again, and at the end the run goes on. **Ctrl + Z**, and throw another way: only now the later marks go. A clip after each, and one while looking back. The amber line in it takes one line.
- [ ] Change the number of particles while aiming, while going back, while another ring loads. **Esc** during each.
- [ ] Ring patch from each of those states and back. Boulder in hand, then another number of particles.
- [ ] Minimise for ten minutes, live and in the patch. Watch the processor in the Task Manager: does one core stay busy? Does the run go on or stand still?
- [ ] Sleep and wake the PC, in the big ring and in the patch. Turn the monitor off and on. Pull a window from one monitor to another.
- [ ] Leave it running overnight at 5 periods a second with solid moons. Memory at the start and in the morning. Then go back 5 seconds, and save a clip.
- [ ] Reset the driver with Win+Ctrl+Shift+B while playing. What does the program say?
- [ ] Set the screen to 1366 x 768, and to 3840 x 2160 at 150%. All panels readable, nothing hidden for good.
- [ ] German and French keyboard layout: `[`, `]`, **A**, **M**, **Ctrl + Z**. **Ctrl + R** does nothing.
- [ ] Save a run and a clip to a nearly full USB stick. No `.partial` file is left.

**The same PC on its AMD graphics**

- [ ] 1 million, solid moons, eight moons, speed slider to the far right for a minute. Time runs slower than asked, and nothing else happens. Save other work first all the same.
- [ ] The same with **One moon outside the ring** and no throw. v0.2.0 ends within seconds ([why](../research/notes/built-in-graphics-start.md)).
- [ ] The opening, a throw, a clip, the ring patch with a boulder.

**A laptop with two graphics cards, if you can borrow one**

- [ ] Which card does it take? (**More details**, **INSPECTION**.) On battery and on mains.
- [ ] Everything with the touchpad alone: turn, zoom, throw, **Aim a push**.

**A card with 8 GB, and one with 4 or 6 GB**

- [x] Tried on the RTX with `COSMOS_CARD_GB`, which only makes the program ask for less (25 December). With 4 GB: the ring, the real asteroids, Saturn with its sharp map. With 2 GB: Earth and Jupiter sharp when it starts at the planets. From the ring there is too little left for the 1.46 million real asteroids: it says so and shows 1 million made-up ones.
- [ ] The list of sizes: grey where it should be. The largest that is offered loads.
- [ ] 100 million on 8 GB: does it say that it started without solid moons? Back to 1 million: the ring splashes again.
- [ ] 100 million, then **Two moons sharing an orbit**.
- [ ] A replay of 50 million in slow motion, then the ring patch with 2 million.

**A Windows without developer tools, best a fresh one**

- [ ] The package starts, with no missing DLL.
- [ ] In a virtual machine without a graphics driver: the message about Vulkan appears, and nothing else.
- [ ] An N edition, if one is at hand: the program starts, and **V** says what is missing.

**Planets and black hole**

- [x] On built-in graphics at 1280 x 720 and 125%: throw, to the hole and back twice, to the planets, into Saturn's ring and out, without a crash. 8 to 30 pictures a second at the hole.
- [ ] **Built-in AMD graphics, flight to a planet, ten starts.** On 23 December 2026 the first of some 15 starts lost the card a second into a flight to Earth (event 141 in Windows' log). Cause unknown ([note](../research/notes/planet-maps.md)). In PowerShell: `$env:VK_LOADER_DRIVERS_SELECT='*amd*'`, then `cosmos-engine.exe --belt 200000 --belt-at 1:fly=earth`.
- [ ] The door at Saturn with 50 million asteroids on a card with 8 GB.
- [x] **The ring is still that of 0.3.0** (23 December 2026, RTX, driver 621.47): the same WGSL in all 123 kernels but for the names, and runs of 24,000 steps from 0.3.0 with 0 of 200 places different. To be repeated if a file of the ring is touched.

## 6. Publish (Zach, not an agent)

- [ ] Push one commit on top of GitHub's `main`, with the files of the release branch and not its history. In Git Bash, in the repository. The `git diff` has to print nothing, or stop.

  ```sh
  git fetch origin
  c=$(git commit-tree "claude/release-0.4^{tree}" -p origin/main -F target/package/commit-message-0.4.0.txt)
  git diff --stat "$c" claude/release-0.4
  git push origin "$c":main
  ```

  Then read the README on GitHub signed out. The licence should show as MIT. Some notes and records name commits of the work on 0.4 that are only in the local repository.
- [ ] The description of the repository on GitHub: "Space sandbox engine written fully in Rust."
- [ ] Draft the release: tag `v0.4.0` on that commit, zip, notes, the SHA-256 that the script printed, **pre-release** ticked. The README's link to PLAYING.md works from then on.
- [ ] Download it from the page in a browser and open it once.
- [ ] Keep v0.2.0 and v0.3.0 on the page.

## Later

- **Signing.** A code signing certificate puts your name in the warning instead of "Unknown publisher". It costs money every year, and the warning can still appear until enough people have downloaded the program.
