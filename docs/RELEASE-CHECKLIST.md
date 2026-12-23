# Before 0.3.0 goes out

For Zach, in order. State of 23 December 2026.

## 1. Decide

- [ ] [ADR-043](../decisions/ADR-043.json) (solid moons) is still "provisional", though it is what every player gets. Accept it or say why not.
- [ ] README: is the film still the one to show? Its caption says that it was recorded before the fault near the moon was mended.
- [ ] The version is 0.3.0 in [Cargo.toml](../Cargo.toml), in the five `cosmos-*` entries of `Cargo.lock` and in the README's download line. The zip's name follows it. The package is built with `--locked` and stops if the two files differ.

## 2. Checks without hands

- [ ] `cargo fmt`, `clippy` and `cargo research check` on the merged commit.
- [ ] All tests with `COSMOS_REQUIRE_GPU=1`, so that none is skipped, then the large ones of `compact` and `solid` that are ignored by default:

  ```sh
  cargo test --release -p cosmos-gpu --test compact --test solid -- --ignored
  ```

- [ ] The same tests on the built-in AMD graphics: `VK_LOADER_DRIVERS_SELECT='*amd*'`.
- [ ] On an idle computer, about 10 minutes with the driver of that day: `cargo run --release -p cosmos-gpu --example ring_rounding -- kernels 60 solid-1 solid-2 solid-3 about-1 untouched`.
- [ ] Both `.spv` files built again from their source and compared ([README](../README.md#gpu)).
- [ ] A run of each kind saved with the v0.2.0 download, opened in the new package. A new thrown run opened in v0.2.0: it must be refused with a message.

## 3. The package

- [ ] With a clean working tree, build the zip into `target\package`. It must be called 0.3.0.

  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts\package-windows.ps1
  ```

- [ ] Extract it to a folder with a space and an umlaut, such as `D:\Müll Halde\`. Start, throw, save, open and replay, save a clip, **Show it**.
- [ ] Extract it to `C:\Program Files\...` without rights to write there. Save must say why it failed, and saving to another path must work.
- [ ] Drop a saved run on `cosmos-engine.exe`. It plays back.

## 4. By hand, by computer

**This PC, RTX 5060 Ti**

- [ ] First start as a stranger: throw within a minute, press **A** and throw one moon at the other, click the amber line, open **Controls** and close it with its cross, press **R**, pick 10 million. Is the speed still sensible?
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

- [ ] The list of sizes: grey where it should be. The largest that is offered loads.
- [ ] 100 million on 8 GB: does it say that it started without solid moons? Back to 1 million: the ring splashes again.
- [ ] 100 million, then **Two moons sharing an orbit**.
- [ ] A replay of 50 million in slow motion, then the ring patch with 2 million.

**A Windows without developer tools, best a fresh one**

- [ ] The package starts, with no missing DLL.
- [ ] In a virtual machine without a graphics driver: the message about Vulkan appears, and nothing else.
- [ ] An N edition, if one is at hand: the program starts, and **V** says what is missing.

## 5. Publish (you, not an agent)

- [ ] Push `main`, read the README on GitHub signed out. The licence should show as MIT.
- [ ] Draft the release: tag `v0.3.0` on `main`, zip, notes, the SHA-256 that the script printed, **pre-release** ticked. The README's link to PLAYING.md works from then on.
- [ ] Download it from the page in a browser and open it once, to see what others see.
- [ ] Keep v0.2.0 on the page: its files with moved moons play there too.

## Later

- **Signing.** A code signing certificate puts your name in the warning instead of "Unknown publisher". It costs money every year, and the warning can still appear until enough people have downloaded the program.
