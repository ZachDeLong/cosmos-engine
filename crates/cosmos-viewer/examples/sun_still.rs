//! Stills of a star (`src/sun.rs`) without a window, and what they cost.
//!
//! ```text
//! cargo run --release -p cosmos-viewer --example sun_still -- SCENE OUT.png WIDTH HEIGHT [key=value ...]
//!   scenes: full eye edge grain half wind dot, the same views as in research/notes/flight-sun.rs,
//!           and at: lon lat (degrees) high (radii) tip (degrees)
//!   keys:   t (minutes)  time (frames to time)  grade (fine, plain)  and those of the scenes
//! ```
//!
//! The curve from light to screen is that of `tone_fs`, worked out here.

#[path = "../src/gpu_time.rs"]
mod gpu_time;
#[allow(dead_code)]
#[path = "../src/sun.rs"]
mod sun;

use glam::{DQuat, DVec3};
use gpu_time::GpuTime;
use sun::{Depth, Grade, Pipes, SUN_RADIUS, Seen, Star, Sun, View, place};

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH: Depth = Depth {
    format: wgpu::TextureFormat::Depth32Float,
    compare: wgpu::CompareFunction::GreaterEqual,
};

struct Camera {
    eye: DVec3,
    right: DVec3,
    up: DVec3,
    tan: f64,
}

impl Camera {
    fn new(eye: DVec3, target: DVec3, up: DVec3, fov: f64) -> Self {
        let ahead = (target - eye).normalize();
        let right = ahead.cross(up).normalize();
        Self {
            eye,
            right,
            up: right.cross(ahead),
            tan: (fov.to_radians() / 2.0).tan(),
        }
    }
}

fn half(b: [u8; 2]) -> f32 {
    let x = u16::from_le_bytes(b) as i32;
    let (power, part) = ((x >> 10) & 31, (x & 1023) as f32 / 1024.0);
    let size = part + (power > 0) as i32 as f32;
    (1 - (x >> 15) * 2) as f32 * size * 2f32.powi(power.max(1) - 15)
}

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
    let (scene, out) = (v[0].as_str(), v[1].as_str());
    let size: (u32, u32) = (v[2].parse().unwrap(), v[3].parse().unwrap());
    let word = |key: &str| {
        v.iter()
            .find_map(|s| s.strip_prefix(key)?.strip_prefix('='))
    };
    let get = |key: &str, or: f64| word(key).map_or(or, |t| t.parse().unwrap());
    let tilt = |deg: f64| DVec3::new(0.0, deg.to_radians().sin(), deg.to_radians().cos());
    let north = DVec3::Z;
    let mut star = Star::sun();
    let (mut light, mut eye_share) = (None, 0.0);
    let away = get("away", 3.35);
    let cam = match scene {
        "full" => Camera::new(
            DVec3::new(SUN_RADIUS * away, 0.0, 60.0),
            DVec3::ZERO,
            tilt(-8.0),
            38.0,
        ),
        "eye" => {
            eye_share = 1.0;
            Camera::new(
                DVec3::new(SUN_RADIUS * away, 0.0, 60.0),
                DVec3::ZERO,
                tilt(-8.0),
                38.0,
            )
        }
        "at" => {
            // Above a place, by its longitude and latitude in degrees, at a height
            // in radii, looking down or tipped up.
            let back = place(get("lon", 45.0), get("lat", 35.264));
            let (sn, cs) = get("tip", 0.0).to_radians().sin_cos();
            let right = DVec3::Z.cross(back).normalize();
            let up = back.cross(right);
            let eye = back * star.radius * (1.0 + get("high", 0.6));
            Camera::new(eye, eye - back * cs + up * sn, up * cs + back * sn, 38.0)
        }
        "edge" => {
            star.spots.clear();
            star.group(3.6, -6.5, 7.0, 50.0);
            star.group(-5.2, -16.2, 4.6, 25.0);
            let from = place(get("lon", -1.5), get("lat", -25.0));
            let to = place(get("tlon", 0.0), get("tlat", -5.0)) * SUN_RADIUS * get("aim", 1.012);
            let eye = from * SUN_RADIUS * get("high", 1.085);
            Camera::new(eye, to, from, get("fov", 38.0))
        }
        "grain" => {
            star.spots.clear();
            star.group(0.35, 0.1, 6.2, 34.0);
            let eye = DVec3::new(SUN_RADIUS + get("high", 74.0), -2.0, -14.0);
            Camera::new(eye, DVec3::X * SUN_RADIUS, north, 38.0)
        }
        "half" => {
            star = Star::half();
            let eye = DVec3::new(star.radius * away, 0.0, 30.0);
            Camera::new(eye, DVec3::ZERO, tilt(12.0), 38.0)
        }
        "wind" => {
            star = Star::wolf_rayet();
            let eye = DVec3::new(star.radius * get("away", 5.2), 0.0, 0.0);
            Camera::new(eye, DVec3::ZERO, north, 38.0)
        }
        "dot" => {
            let au = get("au", 1.0) * 149_597.9;
            let of = get("of", 1080.0);
            let tan = 19f64.to_radians().tan() * size.1 as f64 / of;
            let fov = 2.0 * tan.atan().to_degrees();
            Camera::new(DVec3::X * au, DVec3::ZERO, tilt(-8.0), fov)
        }
        _ => panic!("no scene {scene}"),
    };
    if word("light").is_some() {
        light = Some(get("light", 1.0));
    }
    star.shine = get("shine", star.shine);
    eye_share = get("eye", eye_share);
    let (device, queue) = device();
    let begun = std::time::Instant::now();
    let pipes = Pipes::new(&device, &queue, HDR, DEPTH);
    let mut grade = match word("grade") {
        Some("plain") => Grade::PLAIN,
        Some("fine") => Grade::FINE,
        _ => pipes.grade(),
    };
    grade.share = get("share", grade.share as f64) as f32;
    grade.loops = get("loops", grade.loops as f64) as f32;
    grade.sheets = get("sheets", grade.sheets as f64) as u32;
    let mut sun = Sun::new(&device, &queue, &pipes, star, grade);
    if get("wait", 1.0) > 0.0 {
        sun.wait(&device, &queue, &pipes);
    }
    eprintln!("noise in {:.1} ms, {:?}", pipes.took, sun.grade());
    let mut spread = sun::Spread::default();
    eprintln!("made in {:.0} ms", begun.elapsed().as_secs_f64() * 1e3);
    let picture = |format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: usage | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
    };
    let more = wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::TEXTURE_BINDING;
    let hdr = picture(HDR, more);
    let depth = picture(DEPTH.format, wgpu::TextureUsages::empty());
    let (hdr_view, depth_view) = (
        hdr.create_view(&Default::default()),
        depth.create_view(&Default::default()),
    );
    let tan = [cam.tan * size.0 as f64 / size.1 as f64, cam.tan];
    let view = View {
        right: cam.right,
        up: cam.up,
        tan,
        size,
        clip: sun::endless(cam.right, cam.up, tan, 0.1),
        unit: 1.0,
    };
    let mut clock = GpuTime::new(&device, &queue);
    let frames = get("time", 0.0) as usize;
    let mut times: Vec<Vec<(&'static str, f64)>> = Vec::new();
    for k in 0..=frames {
        let minutes = get("t", 0.0) + k as f64 / 60.0;
        let seen = Seen {
            view: &view,
            middle: -cam.eye,
            turn: DQuat::IDENTITY,
            minutes,
            eye: eye_share,
            light,
            outshine: 1.0,
        };
        let mut enc = device.create_command_encoder(&Default::default());
        clock.mark(&mut enc, "paint");
        sun.prepare(&device, &queue, &mut enc, &pipes, &seen);
        clock.mark(&mut enc, "draw");
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &hdr_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Default::default(),
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            sun.draw(&pipes, &mut pass);
        }
        clock.mark(&mut enc, "spread");
        spread.encode(&device, &mut enc, &pipes, &hdr_view, size);
        clock.end(&mut enc);
        queue.submit([enc.finish()]);
        clock.after_submit();
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        times.push(clock.take());
    }
    if let Some(first) = times.first() {
        eprintln!("first frame, ms: {first:.2?}");
    }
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
    }

    // Back from the card, and onto a screen as `tone_fs` does it.
    let row = (size.0 * 8).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (row * size.1) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        hdr.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(size.1),
            },
        },
        hdr.size(),
    );
    queue.submit([enc.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let data = slice.get_mapped_range().expect("mapped");
    let curve = |x: f32| 1.0 - 1.0 / (1.0 + 0.5 * x).powi(2);
    let mut rgb = Vec::with_capacity((size.0 * size.1 * 3) as usize);
    let mut bad = 0;
    for y in 0..size.1 {
        for x in 0..size.0 {
            let at = (y * row + x * 8) as usize;
            let c = [0, 2, 4].map(|i| half([data[at + i], data[at + i + 1]]));
            bad += c.iter().any(|x| !x.is_finite()) as u32;
            let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            for (k, c) in c.into_iter().enumerate() {
                let kept = c * curve(l) / l.max(1e-6);
                let m = (0.4 * curve(c) + 0.6 * kept).clamp(0.0, 1.0);
                let s = if m <= 0.0031308 {
                    12.92 * m
                } else {
                    1.055 * m.powf(1.0 / 2.4) - 0.055
                };
                let n = sun::shape::hash((y * size.0 + x) as i32, k as i32, 1) - 0.5;
                rgb.push((255.0 * s + n + 0.5).clamp(0.0, 255.0) as u8);
            }
        }
    }
    let file = std::fs::File::create(out).expect("create png");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), size.0, size.1);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .expect("png")
        .write_image_data(&rgb)
        .expect("png");
    eprintln!("{out}: disc {:.1} px, {bad} pixels not finite", sun.disc);
}
