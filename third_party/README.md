# Other people's code, changed here

## wgpu-hal

wgpu-hal 30.0.2 as published on crates.io (MIT or Apache-2.0), with one change of wgpu's own on top: [gfx-rs/wgpu#11000](https://github.com/gfx-rs/wgpu/pull/11000), merged on 6 December 2026 and in no release yet (31.0.1 does not have it). Only `src/vulkan/swapchain/native.rs` differs. `Cargo.lock` and `Cargo.toml.orig` are left out.

**Why.** On Windows, wgpu waits up to a second for a picture that the driver has already handed out. If it took longer, wgpu said the graphics card was lost, although nothing was wrong with it, and the viewer ended with "The device is poisoned". Built-in graphics do that whenever they have more than a second of work queued. With the change the wait is a timeout like the others, and the next frame takes the same picture. The measurements are in [the note](../research/notes/built-in-graphics-start.md).

**When it goes.** With the first wgpu that has the change: remove this folder, the `[patch.crates-io]` in `Cargo.toml` and `third_party` from its `exclude`.

**Check it.** `diff -r` against `~/.cargo/registry/src/*/wgpu-hal-30.0.2` shows that one file.

## cubecl-wgpu

cubecl-wgpu 0.11.4 as published on crates.io (MIT or Apache-2.0), with two changes of ours: `src/compute/poll.rs`, and `shared.rs` beside it with what uses it in `server.rs`, `schedule.rs` and `mod.rs`. Both licences lie in the folder. `Cargo.lock` and `Cargo.toml.orig` are left out.

### Waiting for the card

**Why.** While something is read back from the card or timed, a thread of CubeCL's waits for the card (`PollType::Wait` without a limit). wgpu holds its lock on everything that can be destroyed for as long as that takes, and presenting a picture needs that lock. So the picture waited too, for what was left of the card's work, up to a picture's length. It does not mend the rare stop of 100 to 340 ms, which has another cause. With the change the thread asks and sleeps for a tenth of a millisecond in between. The measurements are in [the note](../research/notes/smooth.md).

**What was not taken.** A time limit on the wait would still hold the lock, only for a shorter time. To time less often helps too and is done (`Clock::wants_time`), but the card is read back for other reasons as well.

**When it goes.** With a wgpu that does not hold the lock while it waits, or a CubeCL that asks in this way.

### Kernels compiled by another thread

**Why.** CubeCL compiles a kernel on the one thread that everything for the card goes through, and a picture that needs that thread waits: 40 to 90 ms, or up to half a second for a kernel the driver does not know. The program compiled ahead on a second device, but its own then still had to do it again.

**What it does.** The same wgpu device can be registered with CubeCL twice, and then has two such threads. They now share a table of pipelines (`shared.rs`). What one has compiled the other finds, and if one needs what the other is just compiling, it waits for the rest and does not begin again. They also share what they hear of a lost device, because wgpu tells only one listener. The table keeps how long each kernel took and which thread did it (`pipelines_made`).

The kernels are the same ones, compiled from the same text for the same device, so results stay as they were.

**What to look out for.** Buffers still belong to the thread that made them. Only pipelines are shared.

**When it goes.** With a CubeCL that compiles beside its thread. Its 0.12.0-pre.3 has the parts for it (`src/compute/artifact.rs`).

**When both go,** remove this folder and its line in `[patch.crates-io]`.

**Check it.** `diff -r` against `~/.cargo/registry/src/*/cubecl-wgpu-0.11.4` shows those five files.
