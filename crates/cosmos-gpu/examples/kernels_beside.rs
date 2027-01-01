//! How long frames take while kernels are compiled: by the thread that the frames need,
//! by another one on the same device, or on a device of its own.
//!
//!   kernels_beside none|own|beside|device PARTICLES [large|plain] [THREADS]
//!
//! THREADS: so many threads beside, each with a server of its own, share the kernels.
//!
//! For kernels that the driver does not know yet, run a copy under a new file name.
//! `VK_LOADER_DRIVERS_DISABLE=*nv*` leaves NVIDIA's card out.

use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Header};
use cosmos_core::run4::TracerMethod;
use cosmos_core::scenario::RingKind;
use cosmos_core::session::RingBackend;
use cosmos_gpu::compact::{CHUNK, View};
use cosmos_gpu::context::GpuContext;
use cosmos_gpu::loading::{Progress, ring_in};
use cosmos_gpu::ring_session::GpuRing;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// Room for the kernels of one number of moons.
const FORMS: usize = 9;

fn ring(ctx: &GpuContext, n: u64, large: bool) -> GpuRing {
    let mut ring = match large {
        true => {
            let kind = RingKind::Standard;
            ring_in(ctx, kind, 0, n, CHUNK, 4, &Progress::default())
                .unwrap()
                .1
        }
        false => {
            let (h, sc) = Header::ring_scenario(0, n).unwrap();
            GpuRing::plain(ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, None).unwrap()
        }
    };
    ring.set_method(TracerMethod::Solid).unwrap();
    ring
}

fn view(tau: f64) -> View {
    View {
        view_proj: [0.0; 16],
        eye: [0.0, 0.0, 50.0],
        planet_radius: 0.26,
        moon_radius: 0.022,
        tau,
        size: (1920, 1080),
        radial: false,
        gain: 1.0,
    }
}

/// Returns what its three parts took, in ms: CubeCL's work, the submission, the look
/// whether something is done.
fn frame(ctx: &GpuContext, ring: &mut GpuRing, large: bool) -> [f64; 3] {
    let mut at = Instant::now();
    let mut lap = || {
        std::mem::replace(&mut at, Instant::now())
            .elapsed()
            .as_secs_f64()
            * 1e3
    };
    let see = view(0.3 * ring.sim.dt);
    if large {
        ring.sim.want_image(see);
    }
    ring.advance(1).unwrap();
    if large {
        let _ = ring.sim.image(&ctx.client, see);
    } else {
        let _ = ring.sim.sprites(&ctx.client, see.tau);
    }
    let _ = cubecl::future::block_on(ctx.client.sync());
    let cubecl = lap();
    let encoder = ctx.device.create_command_encoder(&Default::default());
    ctx.queue.submit([encoder.finish()]);
    let submit = lap();
    let _ = ctx.device.poll(wgpu::PollType::Poll);
    [cubecl, submit, lap()]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (how, n) = (args[1].as_str(), args[2].parse().unwrap());
    let large = args.get(3).is_none_or(|a| a == "large");
    let ctx = GpuContext::new().expect("a card");
    println!("{} | {how} {n} large={large}", ctx.adapter_summary());
    let mut main = ring(&ctx, n, large);
    for _ in 0..300 {
        frame(&ctx, &mut main, large);
    }
    let known = ctx.kernels_made().len();
    let began = Instant::now();
    let other = match how {
        "none" => None,
        "own" => Some(ctx.clone()),
        "beside" => ctx.beside(),
        "device" => ctx.aside(),
        _ => panic!("none, own, beside or device"),
    };
    println!(
        "the other context: {:.1} ms",
        began.elapsed().as_secs_f64() * 1e3
    );
    let done = AtomicBool::new(other.is_none());
    let threads: usize = args.get(4).map_or(1, |t| t.parse().unwrap());
    let (next, left) = (AtomicUsize::new(0), AtomicUsize::new(threads));
    let mut times: Vec<(Instant, f64, [f64; 3])> = Vec::new();
    let mut busy = Duration::ZERO;
    std::thread::scope(|s| {
        for k in 0..if other.is_some() { threads } else { 0 } {
            let other = other.clone().filter(|_| k == 0);
            let (ctx, next, left, done) = (&ctx, &next, &left, &done);
            s.spawn(move || {
                let began = Instant::now();
                let other = other.or_else(|| ctx.beside()).expect("a server more");
                let ring = ring(&other, 64, large);
                loop {
                    let job = next.fetch_add(1, Relaxed);
                    if job >= 9 * FORMS {
                        break;
                    }
                    let (moons, form) = (job / FORMS, job % FORMS);
                    ring.sim.prepare_solid(&other.client, moons, form, false);
                    let _ = cubecl::future::block_on(other.client.sync());
                }
                if left.fetch_sub(1, Relaxed) == 1 {
                    println!("all kernels after {:.2} s", began.elapsed().as_secs_f64());
                    done.store(true, Relaxed);
                }
            });
        }
        let began = Instant::now();
        while !done.load(Relaxed) || times.len() < 1000 {
            let at = Instant::now();
            let parts = frame(&ctx, &mut main, large);
            times.push((at, at.elapsed().as_secs_f64() * 1e3, parts));
        }
        busy = began.elapsed();
    });
    let mut sorted: Vec<f64> = times.iter().map(|t| t.1).collect();
    sorted.sort_by(f64::total_cmp);
    let q = |p: f64| sorted[((sorted.len() - 1) as f64 * p) as usize];
    println!(
        "{} frames in {:.2} s: median {:.2}, 99% {:.2}, 99.9% {:.2}, worst {:.2} ms; over 16.7: {}, over 33: {}, over 100: {}",
        sorted.len(),
        busy.as_secs_f64(),
        q(0.5),
        q(0.99),
        q(0.999),
        q(1.0),
        sorted.iter().filter(|&&t| t > 16.7).count(),
        sorted.iter().filter(|&&t| t > 33.0).count(),
        sorted.iter().filter(|&&t| t > 100.0).count(),
    );
    let made = match how {
        "device" => other.as_ref().unwrap().kernels_made(),
        _ => ctx.kernels_made()[known..].to_vec(),
    };
    let since = |at: Instant| at.saturating_duration_since(began).as_secs_f64();
    for (at, ms, [cubecl, submit, poll]) in times.iter().filter(|t| t.1 > 16.7) {
        println!(
            "late: from {:.3} s, {ms:.1} ms: cubecl {cubecl:.1}, submit {submit:.1}, poll {poll:.1}",
            since(*at)
        );
    }
    for m in &made {
        let ms = |d: Duration| d.as_secs_f64() * 1e3;
        println!(
            "done {:.3} s | server {} | {:6} bytes | lowering {:6.1} | driver {:6.1} | waited {:6.1} | {}",
            since(m.at),
            m.server,
            m.size,
            ms(m.lowering),
            ms(m.building),
            ms(m.waiting),
            m.kernel.replace('\n', " ")
        );
    }
}
