# EXP-038 verification of conventions

EXP-038 producer `input-corrector`, CPU f64, 8 threads. HEAD `e3cf17eb184a25fa3388341e8e7e82363a9055f8`; producer directory clean.

V8 sample and epochs equal EXP-035 lane::setup for seed 20261217: yes
V1 production KDK replica equals cosmos-reference WhTracers after 2000 steps: bitwise
V2 ephemeris on the shifted grid (TwoBody epoch + Δt/2 sampled at kΔt against (k − ½)Δt), 200,000 steps: max |Δr_moon| 3.64e-12
V3 production-KDK shifted grid synchronised by P against DKD from C(real₀), epoch 500: max |Δr|/r₀ 1.03e-9
V3 production-KDK shifted grid synchronised by P against DKD from C(real₀), epoch 1000.37: max |Δr|/r₀ 2.80e-9
V4 C₅ moves positions by up to 3.31e-7 r₀; C₅⁻¹∘C₅ returns within 1.09e-15 r₀
V5 final mapping output with 2 outputs and with 1 output: bitwise identical
V6 IN16-B against IN16-A at epoch 500: p99 |Δr|/r₀ 2.47e-5, max 4.00e-5
V6 IN16-B against IN16-A at epoch 1000.37: p99 |Δr|/r₀ 4.94e-5, max 8.00e-5
V7 hop (RK4, Δt₁₆/256 sub-steps) forward 0.7Δt₁₆ and back: max |Δr|/r₀ 3.66e-16
