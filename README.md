# Cosmos Engine

A planetary-ring sandbox in Rust. Grab a moon, throw it through **50 million particles**, and watch the wakes wind into spirals, live on one desktop GPU.

**[Download for Windows](https://github.com/ZachDeLong/cosmos-engine/releases)** (v0.3.0, a test build; [how to play](https://github.com/ZachDeLong/cosmos-engine/blob/v0.3.0/docs/PLAYING.md)), or [build it yourself](#try-it).

![A moon thrown through a ring of 50 million particles, leaving spiral wakes](docs/media/throw-50m.webp)

*50 million particles, recorded live at 1080p on an RTX 5060 Ti. Blue marks particles that passed close to the moon. The planet, stars and colours are decoration; the wakes are the simulation. Throws are exploratory: this was recorded before [a fault near the moon](#what-it-gets-right-and-what-it-doesnt) was mended, and the shapes of the wakes have not been checked against a finer simulation.*

- **Fast.** 50 million particles at about 165 fps, 100 million at about 80 at the usual speed, simulated and drawn on an RTX 5060 Ti at 1080p. That was measured with a moon that nobody touched.
- **Up to eight moons.** They pull on each other, and merge when they touch.
- **Rings that splash.** Throw a moon into the ring, and the particles it hits fly off it, sideways and up, in slow motion. The rule for that is made up to look right: real ice would shatter and partly turn to vapour.
- **A close-up where particles interact.** In the ring patch, up to 2 million particles collide and pull on each other, and gather into the slanted clumps that Saturn's rings have.
- **Go back in time.** Go back in a live run and throw the moon another way. You can also [save the last 15 seconds as a video](docs/SAVE-CLIP.md), and [load 50 million particles in under 2 seconds](docs/LOADING.md) while the old ring keeps running.
- **Exact replay.** Save a run and replay it to the same bits, throws included, even at 50 million, with the same build, graphics card and driver. [That was tested](research/notes/ring-rounding.md) on one card with one driver. Another card or a newer driver may round differently. The program then warns you, but it cannot tell whether the particles ended elsewhere.
- **Checked, within limits.** With the moon left alone, up to 1 million particles were tested against a much finer reference run, and 10,000 were compared with [REBOUND](https://rebound.readthedocs.io/), an established N-body code, in an exploratory study. The screen tells you when a run leaves the range that was tested.
- **Rust on both sides.** The physics kernels ([CubeCL](https://github.com/tracel-ai/cubecl)) and the shaders ([Rust-GPU](https://github.com/Rust-GPU/rust-gpu)) are Rust too.

## Try it

Download it from the [Releases page](https://github.com/ZachDeLong/cosmos-engine/releases), or build it with Rust. Either way you need a GPU with Vulkan. It has been tested on one Windows computer only, with an RTX 5060 Ti and, in part, with the graphics built into its Ryzen processor.

```sh
cargo run --release -p cosmos-viewer                          # 1 million particles
cargo run --release -p cosmos-viewer -- --tracers 50000000    # about 4 GB of GPU memory
cargo run --release -p cosmos-viewer -- --patch               # the ring patch
```

Drag the moon and let go while moving to throw it. Space pauses, `[` and `]` change speed, A adds a moon, R starts over. [How to play](docs/PLAYING.md).

## How it gets to 50 million

In the big ring each particle feels the planet and the moons, but not the other particles, so a GPU can move them all independently.

- **An integrator made for orbits.** Wisdom–Holman follows each particle's orbit around the planet almost exactly and adds the moon as small kicks. That needs only 16 steps per orbit at the ring's inner edge. A particle that comes close to a moved moon follows its orbit around the *moon* for that step, and the planet gives the small kick.
- **Less data to move.** Tests showed that memory traffic, not arithmetic, set the frame time. Particles went from 108 to 34 bytes each.
- **Step and draw in one pass.** The kernel that moves a particle also adds its light to the image. One step plus drawing 50 million went from [71 ms](research/notes/scale-ceiling.md) to [about 7](docs/OPTIMIZATION.md) without a window.
- **The same physics, bit for bit.** At 10 million particles the fast kernel matches the original one exactly, through a drag, a throw and a mass change.

In the viewer, 100 million averages about 12.5 ms per frame at the usual speed. 60 fps allows 16.7. The frames in which a step ends take 21 ms, about one in four, because particles now glide from step to step and do not jump. [All results](docs/OPTIMIZATION.md), and [the design](docs/SCALE-PUSH.md).

## What it gets right, and what it doesn't

- **Tested range.** With up to 1 million particles, over ten moon periods and with the moon left alone, 99% of sampled particles stay within 0.1% of their orbit radius of a much finer reference run. Ten moon periods last about 20 seconds at the usual speed, half a period a second. (A start without options begins in slow motion, with a moon that is already moving through the ring. That is outside this range.) [How that was tested](docs/validation/release-qualification.md). An exploratory comparison with REBOUND on 10,000 particles [gave about the same error](research/notes/rebound-comparison.md), and the moon's own effect on the ring came out within 1%.
- **With a moon you moved,** the ring is right as a whole, not particle by particle. Against a much finer reference, the share of particles lost and the share scattered far are within 1 percentage point, and every narrow band of the ring holds the right number within 10%. [That was tested](docs/validation/near-moon-results.md) in 38 cases, on two graphics cards, with pass marks fixed beforehand: one to seven moons of up to 3×10⁻⁴ of the planet's mass, for up to 100 moon periods after the last change. The reference was checked with REBOUND. This was with moons that particles pass through. Moons that the ring splashes off are the default when you start the program without options, and there an invented rule says where the splash goes. What only passes by such a moon [ends up as it does without it](research/notes/solid-and-near-moon.md). Untick **Solid moons** for the tested kind. The exact paths of particles that passed close to a moon are not predictions; press T to tint them.
- **What is still wrong near a moon.** In much longer runs a heavy thrown moon loses too many particles: with 2×10⁻⁴ of the planet's mass 0.3% of the ring in 1,000 periods, where 0.03% would go. For runs that long, only what the ring's usual moon loses is tested. Giants that heavy moons merge into are outside the claim too; the one that was tried, of 6×10⁻⁴, was off by up to 7% in its worst band. Particles never stay on a moon.
- **Runs made with v0.2.0 or before have an old fault:** there a moon in the ring throws out particles that should stay, up to 8% of the ring in 20 moon periods with the heaviest one, and more in longer runs. In the worst narrow band the density is off by up to 40% ([how that was found](research/notes/heavy-moon.md)). New runs [no longer do that](docs/NEAR-MOON.md), but the old ones play back as they were made, fault included. The mended way costs nothing you would notice at normal speed. At 50 million, with moons that particles pass through, the top speed fell from about 16 moon periods a second to 12, and to 11 with the heaviest moon.
- **Not claimed.** Larger rings and longer runs than those above are exploratory, and so are the patterns that a moved moon draws around the ring.
- **Not modelled.** In the big ring, particles do not collide or attract each other. Real rings do both. The [ring patch](docs/RING-PATCH.md) does both for a small square of ring, as an exploration without an accuracy claim: its particles have one size, do not spin or rub, and never stick or break. The ring is flat, the planet is a perfect sphere, and the moon is far heavier for its planet than Saturn's ring moons are, so its effects are exaggerated.
- **Failures stay in the record.** An 8,000-period run failed two of its accuracy tests, and several designs for close encounters were tried and rejected. They are all in the [research catalog](research/CATALOG.md).

## How it was made

By Zach DeLong. Decisions are written down with the evidence and the alternatives in [`decisions/`](decisions), and studies behind accuracy claims fix their pass marks before they run.

**Next:** collisions in the big ring near an impact. [Roadmap](docs/RING-MILESTONES.md).

---

# For developers

[Architecture](docs/ARCHITECTURE.md) · [Long-term plan](docs/PLAN.md) · [Research catalog](research/CATALOG.md) · [Run or record a study](research/README.md) · [Scientific requirements](docs/SCIENTIFIC_REQUIREMENTS.md) · [Architecture review](docs/validation/architecture-review-001.md) · [Independent review](docs/FRONTIER_REVIEW.md)

## Layout

| Crate | Role |
|---|---|
| `cosmos-core` | Typed state (massive bodies and massless tracers are separate types), units (G = 1), explicit softening, seeded scenarios, stable state hash |
| `cosmos-reference` | CPU `f64` ground truth: direct forces in two independent summation orders, kick–drift–kick leapfrog, RK4 cross-check, analytic Kepler orbits and Kepler drift, a Wisdom–Holman tracer integrator, diagnostics, and shared experiment routines including the integrator comparison |
| `cosmos-gpu` | One wgpu device owned by us and shared with CubeCL. Rust-authored compute kernels: a position pattern, tiled all-pairs gravity in `f32`, and Wisdom–Holman ring tracers in `f32` (Cartesian, and a planar polar-residual form). A point renderer that draws straight from the compute allocation |
| `cosmos-viewer` | Interactive ring viewer (winit, egui HUD, Rust-GPU shaders) and its 1080p benchmark |
| `cosmos-bench` | Release benchmark that writes machine-readable baselines (`run`, `check`, `gpu`) |
| `shaders/cosmos-draw` | Rust-GPU draw shaders. Not a workspace member; built to the committed `crates/cosmos-gpu/shaders/cosmos_draw.spv` |
| `shaders/cosmos-patch` | The same for the ring patch mode, built to `crates/cosmos-viewer/shaders/cosmos_patch.spv` |

Seeded initial conditions use only `+ − × ÷ √` (the Plummer radius uses a Newton cube root built from those operations). The seeded hash therefore depends only on IEEE-754 arithmetic, not on the platform's libm.

## Reproduce

The toolchain is pinned in `rust-toolchain.toml` (1.100.1, x86_64-pc-windows-msvc on the reference machine). Run from the repository root. Each research run writes to its own directory under `target/research-runs/`. Direct benchmark defaults can overwrite the historical evidence.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo research check
cargo research validate
cargo research validate gpu     # requires a GPU
cargo research run EXP-002      # CPU baseline
cargo research run EXP-005      # shared drawing and GPU forces
cargo research run EXP-007      # integrators
cargo research run EXP-010      # GPU Wisdom-Holman
```

`integrators` runs the ten-moon-period comparison on the ring fixture. It takes about a minute and runs the CPU only. Leapfrog and Wisdom–Holman are measured against RK4 with identical initial conditions and output times. It reports position, velocity and moon-effect errors, a no-moon control, close-encounter flags, and runtime at matched accuracy.

`gpu-wh` validates both GPU Wisdom–Holman variants on the original 1024 tracers (two seeds, 8–64 steps per inner orbit). It measures them against RK4 (the physics gates) and against CPU f64 WH (representation error) separately. It then scales the variants that pass to 10k, 100k and 1M tracers, checking accuracy on a 1024-tracer sample and separating upload, device and wall time.

`run` measures accuracy and single-threaded CPU throughput. It prints a Markdown summary and writes JSON with hardware, toolchain and commit metadata. It exits non-zero if a gate fails, and failures are still written. `check` recomputes only the accuracy results. Hashes and integers must match exactly; floats must match within 1e-9 relative. That check is the Phase 0A advance criterion: another checkout reproduces the convergence table and the seeded snapshot.

### GPU

The GPU tests skip with a notice when no Vulkan adapter exists. Set `COSMOS_REQUIRE_GPU=1` to make a missing GPU a failure. `gpu` writes the Phase 0B baseline. It includes the shared-buffer draw check, f32 force errors against CPU f64, device and wall timings, and transfer accounting.

Compute kernels are Rust (CubeCL 0.11.4, which generates WGSL at run time). Draw shaders are Rust (Rust-GPU / spirv-builder 0.11.0) and need a pinned nightly, so they are built separately and the SPIR-V is committed. The normal build stays on stable 1.100.1. To check that a fresh checkout reproduces the SPIR-V:

```sh
cargo install cargo-gpu --version =0.11.0 --locked
cargo gpu build --shader-crate shaders/cosmos-draw --output-dir target/spv-check --spirv-metadata name-variables --auto-install-rust-toolchain
cmp target/spv-check/cosmos_draw.spv crates/cosmos-gpu/shaders/cosmos_draw.spv
```

To regenerate after changing a shader, use `--output-dir crates/cosmos-gpu/shaders` instead. For `shaders/cosmos-patch`, build into `target/spv-check` and copy `cosmos_patch.spv` to `crates/cosmos-viewer/shaders`.

## Viewer

```sh
cargo run --release -p cosmos-viewer                     # 1M tracers, vsync
cargo run --release -p cosmos-viewer -- --tracers 200000
cargo run --release -p cosmos-viewer -- --patch          # ring patch: particles that collide and clump
cargo run --release -p cosmos-viewer -- --tracers 50000000   # about 4 GB of GPU memory
cargo research run EXP-011                              # 1920×1080 benchmark, no vsync
cargo run --release -p cosmos-viewer -- --screenshot shot.png [--after 240] [--color radial]
cargo run --release -p cosmos-viewer -- --replay runs/a.cosmosrp   # replay a saved run
```

The controls are: drag to orbit the view, right or middle drag to pan, wheel to zoom, Space to pause, Ctrl + Z to go to just before the last throw, R to reset, C to reset the view, `[` and `]` to change speed, M to switch colour, H to close and open the panels, and O to toggle the moon orbit. Moon-mass edits apply at the next physics step boundary. Tracer states are kept, and the moon's two-body orbit restarts from its current position and velocity with the new mass. Physics runs whole fixed steps. Under load, simulated time slows down rather than the step growing. A display-only sub-step rotates each tracer along its own orbit between steps. Drag the moon to put it on a new circular orbit, let go while moving to throw it, or press Esc to cancel. This mode is exploratory: from then on, the exact paths of tracers that come within 3 Hill radii of the moon are not reliable, and T tints them ([design](docs/MOON-THROW.md), ADR-038), and those that come within one take steps about the moon ([how](docs/NEAR-MOON.md), ADR-046).

Above 1 million tracers the viewer switches to a compact kernel with the same arithmetic and draws each tracer as light in the image. Accuracy is qualified up to 1 million only ([design and results](docs/SCALE-PUSH.md), ADR-039). Such a ring loads beside the running one: 50 million in one to two seconds, with the window still responding ([how](docs/LOADING.md), ADR-045).

Each live run records its moon edits, moon moves and step batches. The HUD's run-file box saves the run, opens a saved run for faithful replay and restarts a replay. A file that fails validation leaves the running experiment untouched. `cosmos-bench replay` checks a saved run headlessly in a fresh process. See [replay verification](docs/REPLAY-VERIFY.md).

## Validation

- [Ring lanes](docs/validation/ring-lanes.md): the lanes seen in the viewer are first-order mean-motion resonances (2:1, 3:2, 4:3), validated against a pre-registered protocol. The post-hoc matched sample showed 0.42% RMS eccentricity profile disagreement at 2000 moon periods and 3.51% at 8000. These measurements depend on the observable and fixture.
- [FP32 precision study](docs/validation/fp32-precision.md) (EXP-032): the long-horizon f32 error is the Kepler drift (biased hardware trig, energy rebuilt from rounded residuals). The opt-in kernel `X-D+X-E` passes A1–A9 on the original seed at 1.34× GPU time; by the pre-registered rule the frozen `wh_polar` stays the default (ADR-024).
- [Close encounters](docs/encounter-status.md) (EXP-033/034/036/037/039):
  - **Reference.** An independent CPU f64 three-body reference, now qualified for close passes, fast flybys and an absorbing moon surface ([revision 3](docs/validation/encounter-reference-v3.md)).
  - **Prototypes.** CPU f64 prototypes of options D, E and C ([D/E](docs/validation/encounter-options.md), [C](docs/validation/encounter-option-c.md)). None meets every gate; the tradeoff awaits review (ADR-028).
  - **Architectures.** Candidate architectures are in [docs/encounter-architectures.md](docs/encounter-architectures.md).

```sh
cargo research run EXP-013    # lanes
cargo research run EXP-017    # lanes-f64
```

## Fixtures

- **Circular binary** (plan §1): m₁ = m₂ = 0.5, separation 1, period 2π, unsoftened. It runs 10 periods and compares against (cos t, sin t) at every step, with phase unwrapped continuously.
- **Eccentric binary**: e = 0.5, compared against the analytic Kepler solution at every step.
- **Plummer snapshot**: N = 1024, seed 20261217, Plummer softening ε = 1/128, Hénon units. Forces are checked between the pairwise sum and an independently ordered gather, and the net internal force is checked. This is a snapshot only, with no equilibrium claim.
- **Ring fixture** (plan §3): a planet of mass 1, a moon of 10⁻⁵ at separation 1, and tracers between 0.55 and 0.85 at uniform surface density. A no-moon control is also available. Leapfrog is compared against RK4 at 4096 steps per inner-edge period.

## License

[MIT](LICENSE), except the star table `crates/cosmos-viewer/assets/stars.bin`. Star data: Bright Star Catalogue, 5th Revised Ed. (Hoffleit & Warren 1991), via VizieR, CDS Strasbourg. The catalogue states no licence; see [its notes](crates/cosmos-viewer/assets/STARS.md). The app draws them, with faint stars brightened.
