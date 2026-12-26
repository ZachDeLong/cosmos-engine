# Other people's code, changed here

## wgpu-hal

wgpu-hal 30.0.2 as published on crates.io (MIT or Apache-2.0), with one change of wgpu's own on top: [gfx-rs/wgpu#11000](https://github.com/gfx-rs/wgpu/pull/11000), merged on 6 December 2026 and in no release yet (31.0.1 does not have it). Only `src/vulkan/swapchain/native.rs` differs. `Cargo.lock` and `Cargo.toml.orig` are left out.

**Why.** On Windows, wgpu waits up to a second for a picture that the driver has already handed out. If it took longer, wgpu said the graphics card was lost, although nothing was wrong with it, and the viewer ended with "The device is poisoned". Built-in graphics do that whenever they have more than a second of work queued. With the change the wait is a timeout like the others, and the next frame takes the same picture. The measurements are in [the note](../research/notes/built-in-graphics-start.md).

**When it goes.** With the first wgpu that has the change: remove this folder, the `[patch.crates-io]` in `Cargo.toml` and `third_party` from its `exclude`.

**Check it.** `diff -r` against `~/.cargo/registry/src/*/wgpu-hal-30.0.2` shows that one file.

## cubecl-wgpu

cubecl-wgpu 0.11.4 as published on crates.io (MIT or Apache-2.0), with one change of ours: `src/compute/poll.rs`. Both licences lie in the folder. `Cargo.lock` and `Cargo.toml.orig` are left out.

**Why.** While something is read back from the card or timed, a thread of CubeCL's waits for the card (`PollType::Wait` without a limit). wgpu holds its lock on everything that can be destroyed for as long as that takes, and presenting a picture needs that lock. So the picture waited too, for what was left of the card's work, up to a picture's length. It does not mend the rare stop of 100 to 340 ms, which has another cause. With the change the thread asks and sleeps for a tenth of a millisecond in between. The measurements are in [the note](../research/notes/smooth.md).

**What was not taken.** A time limit on the wait would still hold the lock, only for a shorter time. To time less often helps too and is done (`Clock::wants_time`), but the card is read back for other reasons as well.

**When it goes.** With a wgpu that does not hold the lock while it waits, or a CubeCL that asks in this way: remove this folder and its line in `[patch.crates-io]`.

**Check it.** `diff -r` against `~/.cargo/registry/src/*/cubecl-wgpu-0.11.4` shows that one file.
