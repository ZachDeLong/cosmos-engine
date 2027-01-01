# Several threads on one device

Kernels are compiled beside the window (`crates/cosmos-viewer/src/kernels.rs`). For that a
second thread uses the same Vulkan device. This page says what each thread touches and why that
is allowed. Read in the specification and in the source of wgpu 30.0.2 on 25 December 2026. No
validation layer has checked it yet.

## Who touches what

| Thread | Makes | Submits work |
|---|---|---|
| Window | pictures: buffers, textures, bind groups, now and then a pipeline; owns the surface | yes, and presents |
| CubeCL's first | everything about the ring on the screen | yes |
| CubeCL's others ([`GpuContext::beside`]) | shader modules, pipelines, buffers for a ring of 64 particles | yes, a few tiny ones |
| "opening", loaders | textures, buffers, pipelines of other places | yes |

Between CubeCL's threads there is one thing in common: the finished pipelines, in a table behind
a mutex (`third_party/cubecl-wgpu/src/compute/shared.rs`). Who finds a kernel being made waits
for it, so none is made twice. Buffers are not shared.

## Why Vulkan allows it

- [All commands may be called from several threads at once](https://docs.vulkan.org/spec/latest/chapters/fundamentals.html#fundamentals-threadingbehavior).
  What may not be used by two threads at once is listed there, parameter by parameter.
- [`vkCreateComputePipelines`](https://docs.vulkan.org/refpages/latest/refpages/source/vkCreateComputePipelines.html):
  only `pipelineCache`, and only for a cache made with the flag for that. We give none:
  `wgpu-hal/src/vulkan/device.rs:2227` passes a null handle then.
- [`vkQueueSubmit`](https://docs.vulkan.org/refpages/latest/refpages/source/vkQueueSubmit.html):
  `queue` and `fence`. wgpu holds one lock from the number of a submission until the driver has
  it: `command_indices`, taken in `wgpu-core/src/device/queue.rs:1600`, submitted at `:1713`.
- `vkQueuePresentKHR`: `queue` too. `wgpu-core/src/present.rs` takes the same lock before it.
- Memory and descriptor pools: wgpu-hal has a mutex for each (`mem_allocator`, `desc_allocator`
  in `vulkan/device.rs`).
- wgpu itself promises `Send` and `Sync` for `Device` and `Queue`: `wgpu/src/api/device.rs:24`,
  `api/queue.rs:19`.

## One gap, in wgpu, older than this

A new size of the window ends in `vkDeviceWaitIdle` (`wgpu-hal/src/vulkan/swapchain/native.rs:389`,
from `Surface::configure`). The specification wants no other thread to use a queue during that
call. wgpu holds no lock there. So a thread that submits while the player resizes the window breaks
the rule. CubeCL's first thread could always do that; the others make it a little likelier, for the
few seconds in which they work. NVIDIA's and AMD's drivers have shown no fault in our runs, which
proves nothing. A layer would report it. To do: tell wgpu, or hold back what we submit while the
window sets up its surface. The window does that less often now: not when its size is the same.

## What a layer would have to see

Validation with thread safety on: a cold start, seven moons, the window resized twice meanwhile,
another size of ring, and closing while kernels are made.
