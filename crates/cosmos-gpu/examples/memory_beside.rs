//! How long frames take while another thread asks for room for maps, as the planets' and
//! the Sun's do.
//!
//!   memory_beside MB PIECE_MB PAUSE_MS none|make|use [particles]
//!
//! `MB` of BC7 cube maps in pieces of `PIECE_MB`, `PAUSE_MS` apart. `make`: only the
//! room. `use`: a few rows are written to each too, which makes the card clear it. Three
//! rounds, each given back before the next.
//! `VK_LOADER_DRIVERS_DISABLE=*nv*` leaves NVIDIA's card out.

use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Header};
use cosmos_core::session::RingBackend;
use cosmos_gpu::context::GpuContext;
use cosmos_gpu::ring_session::GpuRing;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// Six faces of `side` pixels without smaller sizes, a byte for each.
fn map(ctx: &GpuContext, bytes: u64) -> wgpu::Texture {
    let side = ((bytes / 6) as f64).sqrt() as u32 / 4 * 4;
    ctx.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("room"),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 6,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bc7RgbaUnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// The first row of squares of every face.
fn write(ctx: &GpuContext, to: &wgpu::Texture) {
    let side = to.width();
    let row = side / 4 * 16;
    for z in 0..6 {
        let mut place = to.as_image_copy();
        place.origin.z = z;
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row),
            rows_per_image: None,
        };
        let size = wgpu::Extent3d {
            width: side,
            height: 4,
            depth_or_array_layers: 1,
        };
        ctx.queue
            .write_texture(place, &vec![0; row as usize], layout, size);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let number = |k: usize| args[k].parse::<u64>().unwrap();
    let (all, piece, pause, how) = (number(1), number(2), number(3), args[4].as_str());
    let n = args.get(5).map_or(1 << 20, |n| n.parse().unwrap());
    let ctx = GpuContext::new().expect("a card");
    println!(
        "{} | {all} MB in pieces of {piece}, {pause} ms apart, {how}",
        ctx.adapter_summary()
    );
    let (h, sc) = Header::ring_scenario(0, n).unwrap();
    let mut ring = GpuRing::plain(&ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, None).unwrap();
    let mut frame = || {
        let mut at = Instant::now();
        let mut lap = || {
            std::mem::replace(&mut at, Instant::now())
                .elapsed()
                .as_secs_f64()
                * 1e3
        };
        ring.advance(1).unwrap();
        let _ = cubecl::future::block_on(ctx.client.sync());
        let steps = lap();
        let encoder = ctx.device.create_command_encoder(&Default::default());
        ctx.queue.submit([encoder.finish()]);
        let submit = lap();
        let _ = ctx.device.poll(wgpu::PollType::Poll);
        [steps, submit, lap()]
    };
    for _ in 0..500 {
        let _ = frame();
    }
    let over = AtomicBool::new(false);
    let news = Mutex::new(Vec::new());
    let mut times = Vec::new();
    std::thread::scope(|s| {
        s.spawn(|| {
            let say = |what: String, from: Instant| {
                news.lock().unwrap().push((from, Instant::now(), what));
            };
            for round in 0..3 {
                std::thread::sleep(Duration::from_millis(700));
                let mut held = Vec::new();
                for k in 0..all / piece * (how != "none") as u64 {
                    let from = Instant::now();
                    held.push(map(&ctx, piece << 20));
                    say(format!("round {round}: made {k}"), from);
                    if how == "use" {
                        let from = Instant::now();
                        write(&ctx, held.last().unwrap());
                        ctx.queue.submit([]);
                        say(format!("round {round}: used {k}"), from);
                    }
                    std::thread::sleep(Duration::from_millis(pause));
                }
                std::thread::sleep(Duration::from_millis(700));
                let from = Instant::now();
                drop(held);
                say(format!("round {round}: given back"), from);
            }
            std::thread::sleep(Duration::from_millis(500));
            over.store(true, Relaxed);
        });
        while !over.load(Relaxed) {
            let at = Instant::now();
            let parts = frame();
            times.push((at, at.elapsed().as_secs_f64() * 1e3, parts));
        }
    });
    let mut sorted: Vec<f64> = times.iter().map(|t| t.1).collect();
    sorted.sort_by(f64::total_cmp);
    let q = |p: f64| sorted[((sorted.len() - 1) as f64 * p) as usize];
    let over = |ms: f64| sorted.iter().filter(|&&t| t > ms).count();
    println!(
        "{} frames: median {:.2}, 99% {:.2}, 99.9% {:.2}, worst {:.2} ms; over 8: {}, over 16.7: {}, over 33: {}",
        sorted.len(),
        q(0.5),
        q(0.99),
        q(0.999),
        q(1.0),
        over(8.0),
        over(16.7),
        over(33.0)
    );
    let first = times[0].0;
    let since = |at: Instant| at.saturating_duration_since(first).as_secs_f64();
    let news = news.into_inner().unwrap();
    for (from, to, what) in news.iter().filter(|n| (n.1 - n.0).as_millis() > 3) {
        let ms = (*to - *from).as_secs_f64() * 1e3;
        println!("beside: from {:.3} s, {ms:.1} ms: {what}", since(*from));
    }
    let mut late: Vec<_> = times.iter().filter(|t| t.1 > 8.0).collect();
    late.sort_by(|a, b| b.1.total_cmp(&a.1));
    late.truncate(15);
    late.sort_by_key(|t| t.0);
    for (at, ms, [steps, submit, poll]) in late {
        let mut during: Vec<&str> = Vec::new();
        for (from, to, what) in &news {
            let end = *at + Duration::from_secs_f64(ms / 1e3);
            if *from < end && *to > *at {
                during.push(what);
            }
        }
        println!(
            "late: from {:.3} s, {ms:.1} ms: steps {steps:.1}, submit {submit:.1}, poll {poll:.1}; {during:?}",
            since(*at)
        );
    }
}
