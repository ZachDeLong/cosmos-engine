# EXP-041 radial scan (G6, experimental 12 spp)

EXP-041 producer `gpu-corrector`, 16 CPU threads. HEAD `7c702cf471963fe2c3f1dc3eb9884e1f96dff775`; producer directory clean. Adapter: NVIDIA GeForce RTX 5060 Ti (Vulkan, driver NVIDIA 621.47). nvidia-smi at start: NVIDIA GeForce RTX 5060 Ti, 621.47, 1 %, 50.23 W, 2962 MHz, 46.79.

XDE16 at 500 periods: p99 |Δa|/a r₀ < 0.62 9.883e-7, r₀ ≥ 0.62 1.749e-6; median |Δλ| 2.203e-4; localised excesses: none
XDE16 at 1000.37 periods: p99 |Δa|/a r₀ < 0.62 1.129e-6, r₀ ≥ 0.62 2.514e-6; median |Δλ| 4.444e-4; localised excesses: none
XDE16 at 2000 periods: p99 |Δa|/a r₀ < 0.62 9.796e-7, r₀ ≥ 0.62 3.243e-6; median |Δλ| 9.030e-4; localised excesses: none
XDE16 at 4000.61 periods: p99 |Δa|/a r₀ < 0.62 1.231e-6, r₀ ≥ 0.62 7.309e-6; median |Δλ| 1.826e-3; localised excesses: r₀ 0.630–0.635: 11.9×; r₀ 0.760–0.765: 6.4×
XDE16 at 8000 periods: p99 |Δa|/a r₀ < 0.62 1.673e-6, r₀ ≥ 0.62 1.672e-5; median |Δλ| 3.718e-3; localised excesses: r₀ 0.630–0.635: 12.5×; r₀ 0.760–0.765: 7.7×; r₀ 0.845–0.850: 6.5×
XDE16 at 8000.29 periods: p99 |Δa|/a r₀ < 0.62 1.572e-6, r₀ ≥ 0.62 1.541e-5; median |Δλ| 3.718e-3; localised excesses: r₀ 0.630–0.635: 11.2×; r₀ 0.760–0.765: 6.3×; r₀ 0.825–0.830: 6.4×
XDE16-GB at 500 periods: p99 |Δa|/a r₀ < 0.62 8.972e-7, r₀ ≥ 0.62 1.431e-6; median |Δλ| 7.712e-6; localised excesses: none
XDE16-GB at 1000.37 periods: p99 |Δa|/a r₀ < 0.62 1.137e-6, r₀ ≥ 0.62 1.702e-6; median |Δλ| 1.572e-5; localised excesses: none
XDE16-GB at 2000 periods: p99 |Δa|/a r₀ < 0.62 8.909e-7, r₀ ≥ 0.62 1.318e-6; median |Δλ| 3.266e-5; localised excesses: none
XDE16-GB at 4000.61 periods: p99 |Δa|/a r₀ < 0.62 1.192e-6, r₀ ≥ 0.62 2.333e-6; median |Δλ| 7.072e-5; localised excesses: r₀ 0.760–0.765: 10.3×; r₀ 0.825–0.830: 16.4×
XDE16-GB at 8000 periods: p99 |Δa|/a r₀ < 0.62 8.805e-7, r₀ ≥ 0.62 4.943e-6; median |Δλ| 1.717e-4; localised excesses: r₀ 0.630–0.635: 42.7×; r₀ 0.760–0.765: 67.6×; r₀ 0.820–0.825: 9.6×; r₀ 0.825–0.830: 86.9×
XDE16-GB at 8000.29 periods: p99 |Δa|/a r₀ < 0.62 9.814e-7, r₀ ≥ 0.62 6.451e-6; median |Δλ| 1.715e-4; localised excesses: r₀ 0.630–0.635: 40.1×; r₀ 0.760–0.765: 65.7×; r₀ 0.825–0.830: 59.9×
XDE12-GB at 500 periods: p99 |Δa|/a r₀ < 0.62 1.225e-6, r₀ ≥ 0.62 2.622e-6; median |Δλ| 8.989e-6; localised excesses: none
XDE12-GB at 1000.37 periods: p99 |Δa|/a r₀ < 0.62 1.583e-6, r₀ ≥ 0.62 2.526e-6; median |Δλ| 1.902e-5; localised excesses: none
XDE12-GB at 2000 periods: p99 |Δa|/a r₀ < 0.62 1.162e-6, r₀ ≥ 0.62 2.133e-6; median |Δλ| 4.144e-5; localised excesses: none
XDE12-GB at 4000.61 periods: p99 |Δa|/a r₀ < 0.62 1.607e-6, r₀ ≥ 0.62 2.913e-6; median |Δλ| 9.334e-5; localised excesses: r₀ 0.825–0.830: 10.6×
XDE12-GB at 8000 periods: p99 |Δa|/a r₀ < 0.62 1.143e-6, r₀ ≥ 0.62 4.718e-6; median |Δλ| 2.322e-4; localised excesses: r₀ 0.630–0.635: 23.0×; r₀ 0.760–0.765: 26.9×; r₀ 0.825–0.830: 29.2×
XDE12-GB at 8000.29 periods: p99 |Δa|/a r₀ < 0.62 1.267e-6, r₀ ≥ 0.62 4.948e-6; median |Δλ| 2.321e-4; localised excesses: r₀ 0.630–0.635: 22.9×; r₀ 0.760–0.765: 30.5×; r₀ 0.825–0.830: 22.0×
