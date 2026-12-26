//! Stills of the grade "Extreme" (`src/sun_extreme.rs`), and what they cost.
//!
//! ```text
//! sun_extreme_still SHOT SECOND OUT.png WIDTH HEIGHT [key=value ...]
//!   shots: arrival, ground, eruption (src/sun_film.rs), or `at` with
//!          lon lat high, tlon tlat thigh, fov, and t in minutes; erupt=GROUP since=MINUTES
//!   keys:  samples gas steps least grain time jets clouds corona loops light spread exposure
//!          star (quiet, very, half) seed
//!          every=MINUTES count=N (OUT-000.png and so on)
//!          map (texels) spv (a file with other shaders) grade=plain
//! ```

#[path = "../src/gpu_time.rs"]
mod gpu_time;
#[allow(dead_code)]
#[path = "../src/sun.rs"]
mod sun;
#[allow(dead_code)]
#[path = "../src/sun_film.rs"]
mod sun_film;

use gpu_time::GpuTime;
use sun::extreme::{Eruption, Finish, Kind, Shares};
use sun::{Activity, Depth, Grade, Pipes, SUN_RADIUS, Star, place};
use sun_film::{Cam, Scene, Shot, Studio, nothing};

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH: Depth = Depth {
    format: wgpu::TextureFormat::Depth32Float,
    compare: wgpu::CompareFunction::GreaterEqual,
};

fn device() -> (wgpu::Device, wgpu::Queue) {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
    desc.backends = wgpu::Backends::VULKAN;
    let instance = wgpu::Instance::new(desc);
    let adapter =
        cubecl::future::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .expect("a Vulkan card");
    eprintln!("{}", adapter.get_info().name);
    let clock = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    cubecl::future::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: adapter.features() & clock,
        required_limits: adapter.limits(),
        ..Default::default()
    }))
    .expect("a device")
}

fn main() {
    let v: Vec<String> = std::env::args().skip(1).collect();
    let second: f64 = v[1].parse().unwrap();
    let size: (u32, u32) = (v[3].parse().unwrap(), v[4].parse().unwrap());
    let word = |key: &str| {
        v.iter()
            .find_map(|s| s.strip_prefix(key)?.strip_prefix('='))
    };
    let get = |key: &str, or: f64| word(key).map_or(or, |t| t.parse().unwrap());
    let part = |key: &str| get(key, 1.0) as f32;
    let star = match word("star") {
        Some("half") => Star::half(),
        Some("quiet") => Star::sun_in(Activity::Quiet),
        Some("very") => Star::sun_in(Activity::Very),
        _ => Star::sun(),
    };
    let star = Star {
        seed: get("seed", 1.0) as i32,
        ..star
    };
    let shot = Shot::named(&v[0]);
    let scene = |second: f64| match shot {
        Some(shot) => shot.at(second),
        None => {
            let over = |a, b, c| place(a, b) * (SUN_RADIUS + c);
            let to = over(get("tlon", 0.0), get("tlat", 0.0), get("thigh", 0.0));
            Scene {
                cam: Cam {
                    eye: over(get("lon", 0.0), get("lat", 5.0), get("high", 1600.0)),
                    to: to * get("aim", 1.0),
                    up: if word("level").is_some() {
                        to
                    } else {
                        glam::DVec3::Z
                    },
                    fov: get("fov", 38.0),
                },
                minutes: get("t", 100.0) + second,
                exposure: 1.0,
            }
        }
    };
    let eruption = match word("erupt") {
        Some("at") => {
            // Beside a place on the edge, given by longitude and latitude.
            let began = get("t", 100.0) + second - get("since", 10.0);
            let at = place(get("elon", 0.0), get("elat", 0.0));
            let angle = get("eturn", 0.0).to_radians();
            let (u, v) = (at.cross(glam::DVec3::Z).normalize(), at);
            let along = u * angle.cos() + v.cross(u) * angle.sin();
            let mut e = Eruption::new(at, along, began, get("size", 1.0));
            e.own = get("own", e.own);
            Some(e.of_kind(match word("kind") {
                Some("falls") => Kind::Falls,
                Some("jet") => Kind::Jet,
                _ => Kind::Leaves,
            }))
        }
        Some(g) => {
            let began = scene(second).minutes - get("since", 10.0);
            Some(Eruption::over(
                &star,
                g.parse().unwrap(),
                began,
                get("size", 1.0),
            ))
            .map(|e| match word("kind") {
                Some("falls") => e.of_kind(Kind::Falls),
                Some("jet") => e.of_kind(Kind::Jet),
                _ => e,
            })
        }
        None => shot.and_then(|s| s.eruption(&star)),
    };
    if word("where").is_some() {
        for (g, h) in sun::extreme::loop_heights(&star).iter().enumerate() {
            eprintln!(
                "group {g}: loops up to {:.0} Mm, bright ones {:.0}",
                h[0], h[1]
            );
        }
        for c in sun::extreme::cloud_places(&star) {
            eprintln!(
                "lon {:.0} lat {:.0} long {:.0} tall {:.0}",
                c[0], c[1], c[2], c[3]
            );
        }
    }
    let (device, queue) = device();
    let pipes = match word("spv") {
        Some(file) => {
            let bytes = std::fs::read(file).expect("shaders");
            Pipes::with(&device, &queue, HDR, DEPTH, &bytes)
        }
        None => Pipes::new(&device, &queue, HDR, DEPTH),
    };
    let grade = Grade {
        map: get("map", 2048.0) as u32,
        tiles: get("tiles", 12.0) as u32,
        ..if word("grade") == Some("plain") {
            Grade::PLAIN
        } else {
            Grade::FINE
        }
    };
    let own = Finish::LIVE;
    let finish = Finish {
        samples: get("samples", 1.0) as u32,
        gas: get("gas", own.gas as f64) as f32,
        steps: get("steps", own.steps as f64) as u32,
        least: get("least", own.least as f64) as f32,
        grain: get("grain", own.grain as f64) as f32,
        finer: get("finer", own.finer as f64) as u32,
        threads: get("threads", own.threads as f64) as u32,
        pieces: get("pieces", own.pieces as f64) as u32,
    };
    let shares = Shares {
        jets: part("jets"),
        clouds: part("clouds"),
        corona: part("corona"),
        loops: part("loops"),
        light: part("light"),
        spread: part("spread"),
        exposure: part("exposure"),
    };
    let begun = std::time::Instant::now();
    let mut studio = Studio::new(
        (&device, &queue),
        pipes,
        (DEPTH, HDR),
        star,
        grade,
        finish,
        size,
    );
    eprintln!("made in {:.0} ms", begun.elapsed().as_secs_f64() * 1e3);
    studio.extreme.pace = get("pace", 1.0);
    // A sheet of moments of a shot: OUT-00.png and so on.
    if let (Some(n), Some(shot)) = (word("sheet"), shot) {
        let n: usize = n.parse().unwrap();
        for k in 0..n {
            let at = shot.seconds() * k as f64 / (n - 1) as f64;
            let now = |open: f64| scene(at + 0.5 * open / 60.0);
            let rgba = studio.frame(&now, eruption.as_ref(), shares, &mut nothing, None);
            let name = v[2].trim_end_matches(".png");
            save(&format!("{name}-{k:02}.png"), size, &rgba);
        }
        return;
    }
    if word("today").is_some() {
        save(&v[2], size, &studio.as_today(&scene(second), (DEPTH, HDR)));
        return;
    }
    // Pictures of the same view, `every` minutes of the Sun apart: OUT-000.png and so on.
    if word("every").is_some() {
        let name = v[2].trim_end_matches(".png");
        for k in 0..get("count", 10.0) as usize {
            let minutes = scene(second).minutes + k as f64 * get("every", 1.0);
            let now = |_: f64| Scene {
                minutes,
                ..scene(second)
            };
            let rgba = studio.frame(&now, eruption.as_ref(), shares, &mut nothing, None);
            save(&format!("{name}-{k:03}.png"), size, &rgba);
        }
        return;
    }
    // A film: OUT.mp4 of so many seconds, `pace` minutes of the Sun in each.
    if let Some(long) = word("film") {
        use std::io::Write;
        let (long, pace): (f64, f64) = (long.parse().unwrap(), get("pace", 1.0));
        let rate = get("rate", 60.0);
        let mut to = std::process::Command::new("ffmpeg");
        #[cfg(windows)]
        {
            // No window of its own.
            use std::os::windows::process::CommandExt;
            to.creation_flags(0x0800_0000);
        }
        let mut to = to
            .args([
                "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s",
            ])
            .arg(format!("{}x{}", size.0, size.1))
            .args([
                "-r",
                &rate.to_string(),
                "-i",
                "-",
                "-c:v",
                "libx264",
                "-crf",
                "16",
            ])
            .args(["-pix_fmt", "yuv420p", &v[2]])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .expect("ffmpeg");
        let mut pipe = to.stdin.take().unwrap();
        for k in 0..(long * rate) as usize {
            let now = |open: f64| {
                let at = (k as f64 + 0.5 * open) / rate;
                Scene {
                    minutes: scene(second).minutes + at * pace,
                    ..scene(second + at)
                }
            };
            let rgba = studio.frame(&now, eruption.as_ref(), shares, &mut nothing, None);
            pipe.write_all(&rgba).expect("ffmpeg takes it");
        }
        drop(pipe);
        to.wait().expect("ffmpeg ends");
        return;
    }
    let mut clock = GpuTime::new(&device, &queue);
    let frames = get("time", 0.0) as usize;
    let mut times: Vec<Vec<(&'static str, f64)>> = Vec::new();
    let mut picture = Vec::new();
    for k in 0..=frames {
        let now = |open: f64| scene(second + (k as f64 + 0.5 * open) / 60.0);
        let clock_now = Some(&mut clock);
        picture = studio.frame(&now, eruption.as_ref(), shares, &mut nothing, clock_now);
        times.push(clock.take());
    }
    eprintln!("a sample, ms: {:.2?}", times.last().unwrap());
    if frames > 10 {
        for (i, (name, _)) in times[1].iter().enumerate() {
            let mut all: Vec<f64> = times[1..].iter().map(|t| t[i].1).collect();
            all.sort_by(f64::total_cmp);
            let of = |q: f64| all[((all.len() - 1) as f64 * q) as usize];
            eprintln!(
                "{name}: median {:.2} ms, 95th {:.2}, most {:.2}",
                of(0.5),
                of(0.95),
                of(1.0)
            );
        }
        let mut all: Vec<f64> = times[1..]
            .iter()
            .map(|t| t.iter().map(|p| p.1).sum())
            .collect();
        all.sort_by(f64::total_cmp);
        let of = |q: f64| all[((all.len() - 1) as f64 * q) as usize];
        eprintln!(
            "ALL {:.2} ms, 99th {:.2}, most {:.2}",
            of(0.5),
            of(0.99),
            of(1.0)
        );
    }
    save(&v[2], size, &picture);
}

fn save(path: &str, size: (u32, u32), rgba: &[u8]) {
    let file = std::fs::File::create(path).expect("create png");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), size.0, size.1);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .expect("png")
        .write_image_data(rgba)
        .expect("png");
}
