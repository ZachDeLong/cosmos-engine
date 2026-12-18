# Cosmos Engine Phase 0A baseline

commit `1754b4c291ee8c50639fb5276c5b6e57ca30b44a` · rustc 1.100.1 (20ddd0171 2026-11-25) · release · CPU AMD Ryzen 7 9700X 8-Core Processor (16 threads) · GPU NVIDIA GeForce RTX 5060 Ti; AMD Radeon(TM) Graphics · Microsoft Windows 11 Home 10.0.26300

## Circular binary, 10 periods

| Steps/period | Max pos err | Ratio | Max phase err (rad) | Peak rel ΔE | Peak rel ΔLz | Max COM drift |
|---:|---:|---:|---:|---:|---:|---:|
| 32 | 7.792020e-1 | – | 7.987e-1 | 3.5134e-4 | 2.2e-15 | 0.0e0 |
| 64 | 2.016871e-1 | 3.863 | 2.019e-1 | 2.2893e-5 | 3.3e-15 | 0.0e0 |
| 128 | 5.063738e-2 | 3.983 | 5.064e-2 | 1.4463e-6 | 2.7e-15 | 0.0e0 |
| 256 | 1.266922e-2 | 3.997 | 1.267e-2 | 9.0637e-8 | 5.6e-15 | 0.0e0 |
| 512 | 3.167868e-3 | 3.999 | 3.168e-3 | 5.6687e-9 | 5.8e-15 | 0.0e0 |
| 1024 | 7.920012e-4 | 4.000 | 7.920e-4 | 3.5436e-10 | 6.0e-15 | 0.0e0 |
| 2048 | 1.980024e-4 | 4.000 | 1.980e-4 | 2.2148e-11 | 2.0e-14 | 0.0e0 |

## Eccentric binary e = 0.5, vs analytic Kepler, 10 periods

| Steps/period | Max pos err | Ratio | Max phase err (rad) | Peak rel ΔE | Peak rel ΔLz | Max COM drift |
|---:|---:|---:|---:|---:|---:|---:|
| 32 | 2.510080e0 | – | 1.242e1 | 1.1800e-1 | 2.6e-15 | 0.0e0 |
| 64 | 2.017024e0 | 1.244 | 4.617e0 | 2.6901e-2 | 3.6e-15 | 0.0e0 |
| 128 | 9.308251e-1 | 2.167 | 1.814e0 | 6.5913e-3 | 2.8e-15 | 0.0e0 |
| 256 | 2.671373e-1 | 3.484 | 5.275e-1 | 1.6398e-3 | 4.6e-15 | 0.0e0 |
| 512 | 6.749007e-2 | 3.958 | 1.349e-1 | 4.0944e-4 | 6.8e-15 | 0.0e0 |
| 1024 | 1.687445e-2 | 4.000 | 3.375e-2 | 1.0233e-4 | 5.0e-15 | 0.0e0 |
| 2048 | 4.218044e-3 | 4.001 | 8.436e-3 | 2.5580e-5 | 7.7e-15 | 0.0e0 |

## Plummer force snapshot

N = 1024, seed 20261217, ε = 0.0078125, IC hash `7a82eae67f9c1abe`  
E = -0.269301, 2K/|W| = 0.9571  
max |a_pair − a_reverse| / |a| = 3.96e-15  
net force residual: pairwise 2.01e-17, reverse-gather 2.95e-17

## Ring fixture vs RK4, 1024 tracers, 3 inner periods

RK4 at 4096 steps/period, self-difference vs 2× steps: 2.83e-12 (relative to r₀)

| Steps/inner period | Max tracer err / r₀ | p99 tracer err / r₀ | Moon err |
|---:|---:|---:|---:|
| 32 | 2.3776e-1 | 2.3415e-1 | 1.331e-2 |
| 64 | 6.0169e-2 | 5.9236e-2 | 3.334e-3 |
| 128 | 1.5085e-2 | 1.4850e-2 | 8.338e-4 |
| 256 | 3.7738e-3 | 3.7149e-3 | 2.085e-4 |
| 512 | 9.4362e-4 | 9.2888e-4 | 5.212e-5 |

## Gates

- PASS circular 128 spp: finite — all states finite
- PASS circular 128 spp: barycentre — 0.000e0 <= 1e-10
- PASS circular 256 spp: finite — all states finite
- PASS circular 256 spp: barycentre — 0.000e0 <= 1e-10
- PASS circular 512 spp: finite — all states finite
- PASS circular 512 spp: barycentre — 0.000e0 <= 1e-10
- PASS circular 128->256 spp: error ratio — 3.9969 in [3, 5]
- PASS circular 256->512 spp: error ratio — 3.9993 in [3, 5]

## CPU throughput (single thread)

Single-threaded CPU f64 reference. Not an engine performance claim; this is the baseline Phase 0B GPU kernels are compared against.

| N | ms / force eval | ns / pair |
|---:|---:|---:|
| 256 | 0.098 | 2.99 |
| 1024 | 1.564 | 2.99 |
| 4096 | 24.844 | 2.96 |

| Tracers | ms / leapfrog step | ns / tracer-step | Moon periods / wall s (128 steps/inner period) |
|---:|---:|---:|---:|
| 100000 | 0.65 | 6.49 | 4.9139 |
| 1000000 | 7.96 | 7.96 | 0.4005 |

