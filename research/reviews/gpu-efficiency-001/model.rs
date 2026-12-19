//! GPU efficiency review 001: analytic cost model.
//!
//! Standalone, no dependencies, no GPU. Reproduces every derived number in
//! this review from (a) committed measurements and (b) published hardware
//! figures. Nothing here was measured by this review.
//!
//!     rustc -O --edition 2021 model.rs -o target-model && ./target-model
//!
//! Inputs are labelled MEASURED (committed baselines, with file), SPEC
//! (vendor / reference documentation, see sources.md) or ESTIMATE (this
//! review's source-level reasoning; hypotheses to be tested).

use std::f64::consts::TAU;

// ---------------------------------------------------------------- SPEC
const SMS: f64 = 36.0; // RTX 5060 Ti, GB206-300
const BOOST_GHZ: f64 = 2.572; // reference boost; board max reported 3.09 GHz by nvidia-smi
const MAX_GHZ: f64 = 3.090;
const FP32_PER_SM_CLK: f64 = 128.0; // CUDA Best Practices 12.1.1, cc 12.0
const MUFU_PER_SM_CLK: f64 = 16.0; // rcp, rsqrt, lg2, ex2, sin, cos
const FP64_PER_SM_CLK: f64 = 2.0;
const F2I_PER_SM_CLK: f64 = 2.0; // float -> 32-bit int, SM > 10.0 (footnote 11)
const DRAM_GBS: f64 = 448.0; // 128-bit GDDR7 at 28 Gb/s
const L2_MB: f64 = 32.0;
const ROPS: f64 = 48.0;
const MAX_WG_PER_DIM: f64 = 65_535.0; // wgpu-hal 30.0.2: min over x, y, z of Vulkan maxComputeWorkGroupCount
const MAX_BINDING: f64 = 2_147_483_647.0; // wgpu-hal MAX_I32_BINDING_SIZE
const VRAM_GB: f64 = 16.0; // nvidia-smi: 16311 MiB on this machine

// ---------------------------------------------------------------- fixture
const R_MIN: f64 = 0.55;
const R_MAX: f64 = 0.85;
const STEPS_PER_INNER: f64 = 16.0;
const MOON_MASS: f64 = 1e-5;
const BINS: f64 = 300.0;

fn moon_period() -> f64 {
    TAU * (1.0 / (1.0 + MOON_MASS)).sqrt()
}
fn inner_period() -> f64 {
    TAU * R_MIN.powf(1.5)
}
fn dt() -> f64 {
    inner_period() / STEPS_PER_INNER
}
fn steps_per_moon_period() -> f64 {
    moon_period() / dt()
}

fn main() {
    let spm = steps_per_moon_period();
    println!("== Fixture");
    println!("dt = {:.10}  steps per moon period = {:.3}", dt(), spm);
    println!("steps to 8000.29 periods = {:.0}", (8000.29 * spm).round());

    // ------------------------------------------------------------ hardware
    println!("\n== Hardware ceilings (per second)");
    for (label, ghz) in [("boost 2.572 GHz", BOOST_GHZ), ("max 3.09 GHz", MAX_GHZ)] {
        let clk = ghz * 1e9;
        println!(
            "{label}: FP32 lane-ops {:.3e} ({:.1} TFLOPS FMA), MUFU {:.3e}, FP64 {:.3e}, F2I {:.3e}, ROP fill {:.1} Gpx",
            SMS * FP32_PER_SM_CLK * clk,
            2.0 * SMS * FP32_PER_SM_CLK * clk / 1e12,
            SMS * MUFU_PER_SM_CLK * clk,
            SMS * FP64_PER_SM_CLK * clk,
            SMS * F2I_PER_SM_CLK * clk,
            ROPS * clk / 1e9
        );
    }
    println!("DRAM {DRAM_GBS} GB/s, L2 {L2_MB} MB, VRAM {VRAM_GB} GB");

    // ------------------------------------------------------------ MEASURED compute rate
    // baselines/phase2b-lanes.json wall_s, 1M tracers to 8000.29 periods.
    // No-moon controls skip the kick force and encounter test (moon gm = 0).
    println!("\n== Measured device cost per tracer-step (MEASURED wall, lanes suite)");
    let n = 1e6;
    let runs = [
        ("moon s1 16", 14.6682409, 16.0),
        ("ctrl s1 16", 12.0632989, 16.0),
        ("moon s2 16", 13.9122451, 16.0),
        ("ctrl s2 16", 12.0625311, 16.0),
        ("moon s3 16", 13.8776609, 16.0),
        ("ctrl s3 16", 12.0655813, 16.0),
        ("moon s1 32", 27.1535198, 32.0),
        ("ctrl s1 32", 23.8903735, 32.0),
        ("moon s1 64", 53.7250454, 64.0),
        ("ctrl s1 64", 47.4462172, 64.0),
        ("moon a0.95", 13.923807, 16.0),
        ("moon a1.08", 13.9157685, 16.0),
    ];
    for (id, wall, spp) in runs {
        let steps = (8000.29 * moon_period() / (inner_period() / spp)).round();
        println!(
            "{id}: {:.1} ps per tracer-step (wall incl. 6 snapshot readbacks and CPU binning)",
            wall / (n * steps) * 1e12
        );
    }
    // Phase 1 device timestamps: 1M, 10 periods, 400 steps, 15.11 ms.
    let ps_step = 15.11e-3 / (1e6 * 400.0) * 1e12;
    println!("phase1 device timestamp: {ps_step:.1} ps per tracer-step (MEASURED, phase1-gpu-wh)");
    let moon_extra = (13.9122451 + 13.8776609) / 2.0 / ((12.0625311 + 12.0655813) / 2.0) - 1.0;
    println!(
        "moon-dependent share (kick force + encounter test), seeds 2-3: {:.1}% of a moon step",
        100.0 * moon_extra / (1.0 + moon_extra)
    );

    // ------------------------------------------------------------ instruction budget
    println!("\n== Issue budget per tracer-step at the measured rate (ESTIMATE of utilisation)");
    let t = 38.4e-12;
    for (label, ghz) in [("2.572 GHz", BOOST_GHZ), ("3.09 GHz", MAX_GHZ)] {
        let clk = ghz * 1e9;
        let slots = t * SMS * FP32_PER_SM_CLK * clk;
        let mufu = t * SMS * MUFU_PER_SM_CLK * clk;
        println!(
            "{label}: {slots:.0} thread-instruction slots, {mufu:.0} MUFU slots per tracer-step; \
             source estimate ~300 instr / ~24 MUFU -> issue {:.0}%, MUFU {:.0}%",
            100.0 * 300.0 / slots,
            100.0 * 24.0 / mufu
        );
    }

    // ------------------------------------------------------------ per-dispatch traffic
    println!("\n== Per-dispatch memory traffic (bytes per tracer) and DRAM-bound time");
    let layouts = [
        ("current wh_polar (R 76 + W 84)", 160.0),
        ("L1 diag kept in registers, written on change", 88.0),
        ("L2 + no out_vel (vr packed in pos.zw)", 72.0),
        ("L3 + 8 B planar drawable", 64.0),
        ("L4 histogram epilogue, no drawable", 56.0),
    ];
    for (label, b) in layouts {
        let ms_1m = 1e6 * b / (DRAM_GBS * 1e9) * 1e3;
        println!(
            "{label:<48} {b:>4} B -> {ms_1m:.3} ms per dispatch at 1M; crossover {:.1} steps/dispatch",
            (b / (DRAM_GBS * 1e9)) / t
        );
    }
    println!("MEASURED single-step dispatch at 1M: 0.396-0.400 ms (phase2a interactive)");
    // Stress: 100 periods/s at ~690 fps.
    let steps_per_frame = 100.0 * spm / 690.0;
    let model = 1e6 * 160.0 / (DRAM_GBS * 1e9) + steps_per_frame * 1e6 * t;
    println!(
        "stress: {steps_per_frame:.2} steps/frame -> model {:.3} ms/frame physics = {:.4} ms/step; MEASURED 0.134-0.136 ms/step",
        model * 1e3,
        model * 1e3 / steps_per_frame
    );
    let model_l4 = 1e6 * 56.0 / (DRAM_GBS * 1e9) + steps_per_frame * 1e6 * t;
    println!("stress with L4: {:.3} ms/frame physics", model_l4 * 1e3);

    // ------------------------------------------------------------ scaling
    println!("\n== Scaling (compute regime, current kernel, 38.4 ps per tracer-step)");
    for n in [1e6, 1e7, 1e8] {
        let per_period = n * spm * t;
        println!(
            "N={n:.0e}: {:.2} ms device per moon period, {:.0} periods/s max, 8000-period run {:.0} s, \
             1D dispatch needs {:.0} workgroups of 128 ({}), single-step dispatch {:.2} ms (160 B) / {:.2} ms (56 B)",
            per_period * 1e3,
            1.0 / per_period,
            8000.29 * per_period,
            (n / 128.0).ceil(),
            if n / 128.0 > MAX_WG_PER_DIM { "EXCEEDS 65535" } else { "ok" },
            n * 160.0 / (DRAM_GBS * 1e9) * 1e3,
            n * 56.0 / (DRAM_GBS * 1e9) * 1e3
        );
    }
    println!(
        "largest N with 1D dispatch: 128 x 65535 = {:.0}; with 256-wide cubes {:.0}",
        128.0 * MAX_WG_PER_DIM,
        256.0 * MAX_WG_PER_DIM
    );

    println!("\n== Resident memory per tracer and totals");
    // state 16, params 16, clock 8, diag 32, emin 4, out_pos 16, out_vel 16
    let layouts = [
        ("current (state16 params16 clock8 diag32 emin4 pos16 vel16)", 108.0, 32.0),
        ("lean (state16 params16 clock8 pos8)", 48.0, 16.0),
        ("minimal (state16 params16 clock8, histogram display)", 40.0, 16.0),
    ];
    for (label, b, largest) in layouts {
        print!("{label:<58} {b:>5} B:");
        for n in [1e6, 1e7, 1e8] {
            print!("  N={n:.0e} {:.2} GB", n * b / 1e9);
        }
        println!(
            "  | largest buffer at 1e8: {:.2} GB {}",
            1e8 * largest / 1e9,
            if 1e8 * largest > MAX_BINDING { "> 2 GiB binding limit" } else { "ok" }
        );
    }
    println!(
        "summary() transient record buffer: 32 B per tracer -> {:.1} GB at 1e8 ({})",
        3.2,
        if 1e8 * 32.0 > MAX_BINDING { "> 2 GiB binding limit" } else { "ok" }
    );
    println!(
        "full readback (pos+vel 32 B) at 1e8: 3.2 GB; at PCIe 4.0 x8 (~13 GB/s practical) ~{:.2} s per snapshot",
        3.2 / 13.0
    );

    // ------------------------------------------------------------ render
    println!("\n== Sprite render scaling (MEASURED 0.83 ms at 1M, phase2a; linear extrapolation)");
    for n in [1e6, 1e7, 1e8] {
        println!("N={n:.0e}: ~{:.1} ms per frame", 0.83 * n / 1e6);
    }
    println!(
        "pixels at 1080p: {:.2e}; tracers per pixel at 1e8 if the ring fills half the screen: {:.0}",
        1920.0 * 1080.0,
        1e8 / (0.5 * 1920.0 * 1080.0)
    );

    // ------------------------------------------------------------ energy
    println!("\n== Frame pacing (MEASURED 961-996 fps interactive, GPU render 0.83 ms)");
    for hz in [60.0, 144.0, 960.0] {
        println!("{hz:>4} Hz: render busy {:.1}% of GPU time", 100.0 * hz * 0.83e-3);
    }

    // ------------------------------------------------------------ statistics
    println!("\n== Monte Carlo noise in the radial profile (uniform in area, 300 bins)");
    for (n, r) in [(1e6, 0.6305), (1e6, 0.7635), (1e7, 0.7635), (1e8, 0.7635)] {
        let p = 2.0 * r * ((R_MAX - R_MIN) / BINS) / (R_MAX * R_MAX - R_MIN * R_MIN);
        let k = n * p;
        println!(
            "N={n:.0e} r={r}: {k:.0} per bin, Poisson sigma {:.2}%",
            100.0 / k.sqrt()
        );
    }

    // ------------------------------------------------------------ per-tracer step
    println!("\n== Individual timesteps dt(r) = P(r)/16, area-uniform ring");
    let m = 200_000;
    let (mut num, mut den) = (0.0, 0.0);
    for i in 0..m {
        let r = R_MIN + (R_MAX - R_MIN) * (i as f64 + 0.5) / m as f64;
        num += (R_MIN / r).powf(1.5) * r;
        den += r;
    }
    println!(
        "work relative to one global dt: {:.4} (upper bound on saving {:.1}%)",
        num / den,
        100.0 * (1.0 - num / den)
    );
    println!(
        "period ratio outer/inner: {:.3} (power-of-two block steps give no saving)",
        (R_MAX / R_MIN).powf(1.5)
    );

    // ------------------------------------------------------------ step reduction
    println!("\n== Step-count levers at fixed accuracy (ESTIMATE)");
    println!("MEASURED moon-effect error vs RK4: 2.77% at 8, 0.671% at 16, 0.171% at 32 (EXP-007/010) -> ~dt^2");
    for spp in [16.0, 12.0, 8.0, 6.0, 4.0] {
        println!(
            "spp {spp:>4}: {:.2}x fewer steps than 16; plain WH extrapolated moon error {:.2}%",
            16.0 / spp,
            0.671 * (16.0f64 / spp).powi(2)
        );
    }

    // ------------------------------------------------------------ all-pairs (EXP-006)
    println!("\n== All-pairs force kernel (MEASURED 3.79e11 pairs/s, EXP-006)");
    let flops = 3.79e11 * 20.0;
    println!(
        "at 20 flop/pair: {:.1} TFLOPS = {:.0}% of {:.1} TFLOPS; rsqrt {:.0}% of MUFU",
        flops / 1e12,
        100.0 * flops / (2.0 * SMS * FP32_PER_SM_CLK * BOOST_GHZ * 1e9),
        2.0 * SMS * FP32_PER_SM_CLK * BOOST_GHZ * 1e9 / 1e12,
        100.0 * 3.79e11 / (SMS * MUFU_PER_SM_CLK * BOOST_GHZ * 1e9)
    );
    for n in [1e5, 1e6] {
        println!("direct N={n:.0e}: {:.3} s per force evaluation", n * n / 3.79e11);
    }
}
