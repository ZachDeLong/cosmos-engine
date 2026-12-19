# EXP-041 verification

EXP-041 producer `gpu-corrector`, 16 CPU threads. HEAD `36116f73e3df65b880d3898b2492da7e5467a3c1`; producer directory clean. Adapter: NVIDIA GeForce RTX 5060 Ti (Vulkan, driver NVIDIA 621.47). nvidia-smi at start: NVIDIA GeForce RTX 5060 Ti, 621.47, 1 %, 26.46 W, 1530 MHz, 41.49.

V1 production wh_polar: per-tracer p99 |Δa|/a (GPU vs CPU WH16, 256 subset) by epoch 2.9813e-6, 6.4826e-6, 2.5482e-5, 8.2053e-5, 3.7385e-4, 4.0473e-4; max relative difference from baselines/phase2b-lanes.json: 0.00e0 (pass)
V2 X-D+X-E: per-tracer p99 |Δa|/a (GPU vs CPU WH16, 256 subset) by epoch 8.8360e-7, 1.2232e-6, 3.2115e-6, 8.1341e-6, 3.4221e-5, 2.9246e-5; max relative difference from research/archive/EXP-032/rerun/phase2b-lanes.json: 0.00e0 (pass)
V3 G-B transform then CPU WH16 to epoch 500 against EXP-038 IN16-B at 500: max |Δr| 0.00e0 (bitwise, pass)
