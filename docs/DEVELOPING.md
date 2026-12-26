# For developers

[Architecture](ARCHITECTURE.md) · [Long-term plan](PLAN.md) · [Research catalog](../research/CATALOG.md) · [Run or record a study](../research/README.md) · [Scientific requirements](SCIENTIFIC_REQUIREMENTS.md) · [Architecture review](validation/architecture-review-001.md) · [Independent review](FRONTIER_REVIEW.md)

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
| `shaders/cosmos-hole` | The same for a black hole by itself (`--black-hole`, a trial), built to `crates/cosmos-viewer/shaders/cosmos_hole.spv` |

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

The GPU tests skip with a notice when no Vulkan adapter exists. Set `COSMOS_REQUIRE_GPU=1` to make a missing GPU a failure. `COSMOS_CARD_GB=4` makes the program ask for no more memory than a card of 4 GB has, to try that on a larger one. `COSMOS_SAME_SUN=1` has the first arrival at the Sun always find the same flare. `gpu` writes the Phase 0B baseline. It includes the shared-buffer draw check, f32 force errors against CPU f64, device and wall timings, and transfer accounting.

Compute kernels are Rust (CubeCL 0.11.4, which generates WGSL at run time). Draw shaders are Rust (Rust-GPU / spirv-builder 0.11.0) and need a pinned nightly, so they are built separately and the SPIR-V is committed. The normal build stays on stable 1.100.1. To check that a fresh checkout reproduces the SPIR-V:

```sh
cargo install cargo-gpu --version =0.11.0 --locked
cargo gpu build --shader-crate shaders/cosmos-draw --output-dir target/spv-check --spirv-metadata name-variables --auto-install-rust-toolchain
cmp target/spv-check/cosmos_draw.spv crates/cosmos-gpu/shaders/cosmos_draw.spv
```

To regenerate after changing a shader, use `--output-dir crates/cosmos-gpu/shaders` instead. For `shaders/cosmos-patch`, `shaders/cosmos-sun`, `shaders/cosmos-planet` and `shaders/cosmos-hole`, build into `target/spv-check` and copy `cosmos_patch.spv`, `cosmos_sun.spv`, `cosmos_planet.spv` or `cosmos_hole.spv` to `crates/cosmos-viewer/shaders`.

## Viewer

```sh
cargo run --release -p cosmos-viewer                     # 1M tracers, vsync
cargo run --release -p cosmos-viewer -- --tracers 200000
cargo run --release -p cosmos-viewer -- --patch          # ring patch: particles that collide and clump
cargo run --release -p cosmos-viewer -- --sun            # a star up close, drawn and not simulated; X: more of it, B: an eruption
cargo run --release -p cosmos-viewer -- --sun-film eruption --film-set folder=target/film   # a film of it, needs ffmpeg
cargo run --release -p cosmos-viewer -- --tracers 50000000   # about 4 GB of GPU memory
cargo research run EXP-011                              # 1920×1080 benchmark, no vsync
cargo run --release -p cosmos-viewer -- --screenshot shot.png [--after 240] [--color radial] [--no-panels]
cargo run --release -p cosmos-viewer -- --replay runs/a.cosmosrp   # replay a saved run
```

The controls are: drag a moon from the bottom of the picture into the ring, drag to orbit the view, right or middle drag to pan, wheel to zoom, Space to pause, Ctrl + Z to take back what was done last and Ctrl + Y to do it again, R to start again (Ctrl + Z brings the run before back), C to reset the view, Up and Down (or `]` and `[`) to change speed, M to switch colour, H to close and open the panels, and O to toggle the moon orbit. Moon-mass edits apply at the next physics step boundary. Tracer states are kept, and the moon's two-body orbit restarts from its current position and velocity with the new mass. Physics runs whole fixed steps. Under load, simulated time slows down rather than the step growing. A display-only sub-step rotates each tracer along its own orbit between steps. Drag the moon to put it on a new circular orbit, let go while moving to throw it, on the bottom of the picture to put it away, or press Esc to cancel. This mode is exploratory: from then on, the exact paths of tracers that come within 3 Hill radii of the moon are not reliable, and T tints them ([design](MOON-THROW.md), ADR-038), and those that come within one take steps about the moon ([how](NEAR-MOON.md), ADR-046).

Above 1 million tracers the viewer switches to a compact kernel with the same arithmetic and draws each tracer as light in the image. Accuracy is qualified up to 1 million only ([design and results](SCALE-PUSH.md), ADR-039). Such a ring loads beside the running one: 50 million in one to two seconds, with the window still responding ([how](LOADING.md), ADR-045).

Each live run records its moon edits, moon moves and step batches. The HUD's run-file box saves the run, opens a saved run for faithful replay and restarts a replay. A file that fails validation leaves the running experiment untouched. `cosmos-bench replay` checks a saved run headlessly in a fresh process. See [replay verification](REPLAY-VERIFY.md).

## Validation

- [Ring lanes](validation/ring-lanes.md): the lanes seen in the viewer are first-order mean-motion resonances (2:1, 3:2, 4:3), validated against a pre-registered protocol. The post-hoc matched sample showed 0.42% RMS eccentricity profile disagreement at 2000 moon periods and 3.51% at 8000. These measurements depend on the observable and fixture.
- [FP32 precision study](validation/fp32-precision.md) (EXP-032): the long-horizon f32 error is the Kepler drift (biased hardware trig, energy rebuilt from rounded residuals). The opt-in kernel `X-D+X-E` passes A1–A9 on the original seed at 1.34× GPU time; by the pre-registered rule the frozen `wh_polar` stays the default (ADR-024).
- [Close encounters](encounter-status.md) (EXP-033/034/036/037/039):
  - **Reference.** An independent CPU f64 three-body reference, now qualified for close passes, fast flybys and an absorbing moon surface ([revision 3](validation/encounter-reference-v3.md)).
  - **Prototypes.** CPU f64 prototypes of options D, E and C ([D/E](validation/encounter-options.md), [C](validation/encounter-option-c.md)). None meets every gate; the tradeoff awaits review (ADR-028).
  - **Architectures.** Candidate architectures are in [docs/encounter-architectures.md](encounter-architectures.md).

```sh
cargo research run EXP-013    # lanes
cargo research run EXP-017    # lanes-f64
```

## Fixtures

- **Circular binary** (plan §1): m₁ = m₂ = 0.5, separation 1, period 2π, unsoftened. It runs 10 periods and compares against (cos t, sin t) at every step, with phase unwrapped continuously.
- **Eccentric binary**: e = 0.5, compared against the analytic Kepler solution at every step.
- **Plummer snapshot**: N = 1024, seed 20261217, Plummer softening ε = 1/128, Hénon units. Forces are checked between the pairwise sum and an independently ordered gather, and the net internal force is checked. This is a snapshot only, with no equilibrium claim.
- **Ring fixture** (plan §3): a planet of mass 1, a moon of 10⁻⁵ at separation 1, and tracers between 0.55 and 0.85 at uniform surface density. A no-moon control is also available. Leapfrog is compared against RK4 at 4096 steps per inner-edge period.

## How it was made

By Zach DeLong. Decisions are written down with the evidence and the alternatives in [`decisions/`](../decisions), and studies behind accuracy claims fix their pass marks before they run.

**Next:** more that can be thrown and broken: planets that collide, and collisions in the big ring near an impact. [Roadmap](RING-MILESTONES.md).
