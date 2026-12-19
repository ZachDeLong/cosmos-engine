# EXP-041 timing

EXP-041 producer `gpu-corrector`, 16 CPU threads. HEAD `7c702cf471963fe2c3f1dc3eb9884e1f96dff775`; producer directory clean. Adapter: NVIDIA GeForce RTX 5060 Ti (Vulkan, driver NVIDIA 621.47). nvidia-smi at start: NVIDIA GeForce RTX 5060 Ti, 621.47, 0 %, 50.57 W, 2970 MHz, 40.77.

Fixture generation (10⁶ tracers, CPU, not part of either path): 0.021 s.

### Initialisation latency at 10⁶ tracers (seconds, minimum of 3)

| Component | 16 spp | 12 spp |
|---|---:|---:|
| WhTracers setup (planet-centred states, f64) | 0.006 | 0.006 |
| G-B transform, 16 threads | 0.329 | 0.399 |
| G-B transform, 1 thread | 3.224 | 3.912 |
| RingSim::new_x X-D+X-E (x_init, upload, zero-step dispatch, sync), baseline states | 0.129 | 0.133 |
| End to end G-B: transform + scenario + RingSim::new_x + sync | 0.486 | 0.602 |

### Steady-state stepping at 10⁶ tracers (wall time with device sync around 10 dispatches of 2048 steps; 3 repeats)

| Series | ns per tracer-step (min) | repeats | device ms per moon period |
|---|---:|---|---:|
| WP16 | 0.0442 | 0.0443, 0.0442, 0.0443 | 1.733 |
| XDE16 | 0.0592 | 0.0592, 0.0596, 0.0597 | 2.324 |
| XDE16-GB | 0.0593 | 0.0594, 0.0593, 0.0593 | 2.325 |
| WP16-GB | 0.0442 | 0.0443, 0.0442, 0.0445 | 1.735 |
| XDE12-GB | 0.0593 | 0.0597, 0.0597, 0.0593 | 1.744 |

G5: XDE16-GB / XDE16 per-step time ratio 1.0003.

Break-even (initialisation overhead ÷ per-period device saving against XDE16, in moon periods): 16 spp G-B: overhead 0.357 s, saving -0.001 ms per period → none (no per-period saving); 12 spp G-B (experimental): overhead 0.472 s, saving 0.580 ms per period → 815.

nvidia-smi at end: NVIDIA GeForce RTX 5060 Ti, 621.47, 100 %, 142.01 W, 2655 MHz, 72.11.
