# A black hole: its light, and a star that falls in

23 December 2026 · Claude · `claude/black-hole`, from `claude/sun` at ed42cdd · exploratory (Tier 2), no accuracy claim · for [the design](../../docs/BLACK-HOLE.md)

> **This is the trial's note.** Since then the hole spins, its light was measured in [EXP-060](../../docs/validation/black-hole-spin-final.md), and `ray.rs` and `path.rs` gave way to `kerr.rs`, `matter.rs` and `aim.rs`. The commands under *How to run it* still work. New: `--hole-set spin=0.9`, `known=0` to `4`, `movie=1`, `bare=1`, `going=2`, and for stills `spin=`, `known=`, `true=1`, `bare=1`, `fall=`, `over=`. What does not hold of the numbers below is in [the page](../../docs/BLACK-HOLE.md#4-what-does-not-hold).

**Question.** Can light around a hole that does not turn be followed exactly for every pixel, live, and does it make a picture that stops people? Can a star be thrown at it?

**What I did.** Shaders in `shaders/cosmos-hole`, host in `crates/cosmos-viewer/src/hole*.rs`. `ray.rs` (light) and `path.rs` (matter) are used by the card and, in f32 and f64, by the tests. Nothing here touches the ring or the belt.

- **Light:** u'' = 3u² − u in the plane of each ray, fourth-order steps of at most 0.11 in angle, some 30 to 60 a pixel. A ray meets the disc's plane at angles that are known beforehand, so no crossing is missed. With each ray goes the distance to its neighbour, which tells how much of the disc or sky a pixel covers.
- **Stars and pieces** are placed the other way round: a table of 385 × 97 places, made anew on the processor when the eye's distance changes (3 ms), says at which angle a place appears, how bright, how shifted and how late. Each is drawn straight past the hole, the other way round, and (stars) once around.
- **Matter:** x'' = −(1 + 3L²/r²) x/r³ by its own clock, exact, a few steps a frame. A piece is shown as it was when its light left.
- **The disc's pattern** is noise that is born, wound up by the true speeds and gone after half a turn (knots) or one turn (arms), painted into a map of 4096 × 2048 for each look. The same time gives the same picture.

**How to run it.**

```sh
cargo run --release -p cosmos-viewer -- --black-hole          # keys are on the panel; --hole-set fly=1 or star=1
cargo test --release -p cosmos-viewer hole -- --nocapture     # all numbers below
cargo run --release -p cosmos-viewer --example hole_still -- OUT.png 1920 1080 r=36 above=7 roll=-7 looks=16
VK_LOADER_DRIVERS_SELECT='*amd*' ...                          # the graphics built into the Ryzen
cargo gpu build --shader-crate shaders/cosmos-hole --output-dir target/spv-check --spirv-metadata name-variables --auto-install-rust-toolchain
```

The star's film: `hole_still OUT.mp4 1920 1080 looks=6 mist=0 dense=0 count=2000000 far=100 momentum=4.03 turn=110 lean=48 r=66 above=7 round=196 r1=44 above1=9 round1=206 roll=-7 fov=42 sky=1.7 exposure=0.8 exposure1=2 frames=600 step=0.6 first=400`. The flight's: the test `hole_mode::tests::a_frame_without_a_window` with `COSMOS_HOLE_CLIP`, `COSMOS_HOLE_EVERY=0.016666667`, `COSMOS_HOLE_LINES=1080` and `COSMOS_HOLE_LOOKS=6`. Both need ffmpeg.

**What I saw** ([output](black-hole-results.txt)). The table is in the design. Besides:

- **Bending** against an integral on paper that shares nothing with `ray.rs`: from b = 6 to 300 within 4 millionths of a radian. Closer to the shadow, down to 5.2, as if b were off by less than 7 parts in 10 million. With steps a tenth as long within 10⁻⁶ everywhere.
- **The table:** half of the first images are within 0.01 pixels of where another method (Runge and Kutta in three dimensions, with time) puts them, all within 0.5. Times are off by 0.003 GM/c³ (half) to 0.2.
- **Brightness of stars:** 0.07% off for half of 570 places, 2.6% at most, against rays that start a little apart. **The shift of 400 falling things** against four-vectors in three dimensions: the same to 15 digits. Not tested by itself: how bright a single piece of a star is.
- **Measured in pictures:** the shadow's radius to 0.01 pixels from four distances. The disc's first, second and third image, seen from above: 598 of 600 pixels in a line are lit or dark as the f64 rays say; the two others lie on the third image, at b = 5.2.
- **Matter:** circles at 6.3 and 7 stay when pushed, at 5.7 and 5 they fall in. From far away 3.98 is swallowed and 4.02 comes back. Ovals turn as an integral on paper says to 0.001°. The card's pieces are within 0.07 GM/c² of the same pieces in f64 after 320 GM/c³, half of them within 0.013.
- **The films:** no picture changes more than 1.25 times as much as its neighbours do.

**Page and Thorne's formula** and the limits for light close to the edge (Darwin) I wrote from memory. The first agrees with the integral that it comes from to 0.2%, the second with the rays.

**Times** are in the design. Each is the median of 60 looks at 1920 × 1080, with the wait for the card, nothing else on it (8 looks on the built-in graphics, where others were at work too). The still in 3840 × 2160 took 6.9 ms a look, 48 looks. The flight's 7,200 looks and its video took 50 seconds.

**What did not work.** One temperature for the whole disc, and even grooves: it looked like polished wood (the lead's word). True brightness: the side that comes towards us burns out and the outer half is black. Film curves for each colour by itself: orange turned to mustard. Painted stars as bright as the real ones: the real ones drowned. The third image of the disc from single rays: a dotted line; now each pixel gets its share of it.

**What it does not show.** How a real disc or a real torn star looks. Other cards. A hand on the mouse. Whether the pattern repeats noticeably over minutes. The eye's own motion (aberration), light that the disc throws on itself, gas between the disc and the hole.

**Next.** What Zach decides in the design. No ADR was needed.
