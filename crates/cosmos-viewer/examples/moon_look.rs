//! Pictures of moons from any side and height, with the program's own shaders and its
//! own exposure, to be held beside real ones (research/notes/moons.md), and how long the
//! card takes for each.
//!
//! ```text
//! COSMOS_MAPS=FOLDER moon_look SHOTS.txt OUT [--size 1920x1080] [--times 60] [--in-ring]
//! ```
//!
//! A line of SHOTS.txt: `name moon lat lon far sun_lat sun_lon fov tilt turn`, in degrees;
//! `far` is from the moon's middle in its radii. `tilt`: how far the camera looks up from
//! straight down, `turn`: to which side, from north to the east. Saturn stands as far off
//! as it does from Rhea, over longitude 0; a planet stands alone. With `--in-ring` the moon stands in the ring, as
//! large beside it as one that a player threw.

#[allow(dead_code)]
#[path = "../src/camera.rs"]
mod camera;
#[allow(dead_code)]
#[path = "../src/gpu_time.rs"]
mod gpu_time;
#[allow(dead_code)]
#[path = "../src/render.rs"]
mod render;

use cosmos_gpu::GpuContext;
use glam::DVec3;
use render::flight::{Thing, View, Who};
use render::flight_draw::{self, FlightPass};
use render::planet_draw::Face;
use render::planet_draw::airless::{Around, Home, Hoop, is as is_moon};
use render::planet_map::Body;
use render::{FrameUniform, Onto, Renderer};
use std::path::{Path, PathBuf};

fn way(lat: f64, lon: f64) -> DVec3 {
    let ((sa, ca), (so, co)) = (lat.to_radians().sin_cos(), lon.to_radians().sin_cos());
    DVec3::new(ca * co, ca * so, sa)
}

struct Shot {
    name: String,
    view: View,
    thing: Thing,
}

/// The moon has the radius 0.001 and stands far from the Sun, on the way that is asked for.
fn shot(line: &str, size: (u32, u32), in_ring: bool) -> Shot {
    let w: Vec<&str> = line.split_whitespace().collect();
    let n: Vec<f64> = w[2..]
        .iter()
        .map(|x| x.parse().expect("a number"))
        .collect();
    let [lat, lon, far, sun_lat, sun_lon, fov, tilt, turn] = n[..] else {
        panic!("eight numbers: {line}");
    };
    let radius = 0.001;
    let r = way(sun_lat, sun_lon) * -10.0;
    let home = Home {
        r: r + DVec3::X * (radius * if in_ring { 34.0 } else { 690.0 }),
        radius: radius * if in_ring { 19.0 } else { 79.0 },
        tint: [0.66, 0.56, 0.42],
        ring: Some(Hoop {
            up: DVec3::Z,
            from: radius * if in_ring { 23.0 } else { 97.0 },
            to: radius * if in_ring { 44.0 } else { 182.0 },
            shade: 0.6,
            lends: 0.62,
        }),
    };
    let around = Around {
        home: Some(home),
        ..Default::default()
    };
    let body = Body::named(w[1]).expect("a moon");
    let thing = Thing {
        who: Who::Own(1),
        r,
        radius,
        gm: 1e-15,
        star: false,
        color: [0.6; 3],
        face: Some(match body.world() {
            // A planet stands alone.
            Some(world) if !is_moon(body) => Face {
                axes: DVec3::AXES,
                turns: 0.0,
                ..Face::new(world, 2_461_399.5, 0.0, false)
            },
            _ => Face::moon(body, DVec3::AXES, 0.0, around),
        }),
        name: body.name(),
    };
    let up = way(lat, lon);
    let north = (DVec3::Z - up * up.z).normalize_or(-way(0.0, lon));
    let east = north.cross(up);
    let (st, ct) = turn.to_radians().sin_cos();
    let along = north * ct + east * st;
    let (s, c) = tilt.to_radians().sin_cos();
    let ahead = along * s - up * c;
    let above = along * c + up * s;
    let tan = (0.5 * fov.to_radians()).tan();
    let view = View {
        eye: r + up * (far * radius),
        right: ahead.cross(above),
        up: above,
        ahead,
        tan: [tan * size.0 as f64 / size.1 as f64, tan],
        size: [size.0 as f64, size.1 as f64],
    };
    Shot {
        name: w[0].into(),
        view,
        thing,
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut paths, mut size, mut times) = (vec![], (1920u32, 1080u32), 0);
    let mut in_ring = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--size" => {
                let s = args.next().expect("a size");
                let (x, y) = s.split_once('x').expect("1920x1080");
                size = (x.parse().unwrap(), y.parse().unwrap());
            }
            "--in-ring" => in_ring = true,
            "--times" => times = args.next().expect("a number").parse().unwrap(),
            _ => paths.push(PathBuf::from(a)),
        }
    }
    let [shots, out] = &paths[..] else {
        panic!("moon_look SHOTS.txt OUT");
    };
    std::fs::create_dir_all(out).expect("a folder");
    let ctx = GpuContext::new().expect("a card");
    let device = &ctx.device;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut renderer = Renderer::new(device, &ctx.queue, format);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("picture"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let nothing = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("no asteroids"),
        size: size.0 as u64 * size.1 as u64 * 8,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    let text = std::fs::read_to_string(shots).expect("the shots");
    for line in text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
    {
        let s = shot(line, size, in_ring);
        let body = s.thing.face.expect("a face").body();
        let paint = |renderer: &mut Renderer| {
            let ball = flight_draw::ball(&s.view, &s.thing, -s.thing.r);
            let pieces = flight_draw::Pieces {
                balls: ball.into_iter().collect(),
                ..Default::default()
            };
            let mut enc = device.create_command_encoder(&Default::default());
            let onto = Onto {
                device,
                queue: &ctx.queue,
                encoder: &mut enc,
                view: &target.create_view(&Default::default()),
                size,
            };
            let all = 0..pieces.balls.len() as u32;
            let solid = |f: &FlightPass, pass: &mut wgpu::RenderPass| f.draw_balls(pass, &all);
            let frame = frame(&s.view);
            let light = nothing.as_entire_buffer_binding();
            renderer.encode_flight(onto, &frame, light, &pieces, solid);
            ctx.queue.submit([enc.finish()]);
            renderer.after_submit();
            let done = device.poll(wgpu::PollType::wait_indefinitely());
            done.expect("poll");
        };
        let wants = s.view.pixels(&s.thing) > 8.0;
        let begun = std::time::Instant::now();
        while wants && !renderer.planets().is_sharp(body) && begun.elapsed().as_secs() < 60 {
            paint(&mut renderer);
            let trouble = render::planet_draw::trouble(body);
            if let Some(trouble) = trouble.filter(|t| !t.contains("it has none")) {
                println!("{trouble}");
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        (0..50).for_each(|_| paint(&mut renderer));
        let mut all = vec![];
        for _ in 0..times {
            paint(&mut renderer);
            all.extend(renderer.gpu_render_ms);
        }
        all.sort_by(f64::total_cmp);
        let ms = all
            .get(all.len() / 2)
            .map_or(String::new(), |t| format!(" {t:.2} ms"));
        println!("{}{ms}", s.name);
        save(&ctx, &target, &out.join(format!("{}.png", s.name)));
    }
}

fn frame(view: &View) -> FrameUniform {
    FrameUniform {
        view_proj: view.card(view.eye),
        right: view.right.as_vec3(),
        up: view.up.as_vec3(),
        viewport: view.size.map(|x| x as f32),
        sprite_px: 1.0,
        tau: 0.0,
        intensity: 1.0,
        color_mode: 0.0,
        color_gain: 1.0,
        exposure: 1.0,
        line: [0.0; 4],
        light: 0.0,
    }
}

fn save(ctx: &GpuContext, target: &wgpu::Texture, path: &Path) {
    let (w, h) = (target.width(), target.height());
    let row = (w * 4).next_multiple_of(256);
    let buffer = ctx.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: row as u64 * h as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = ctx.device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        target.size(),
    );
    ctx.queue.submit([enc.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    let done = ctx.device.poll(wgpu::PollType::wait_indefinitely());
    done.expect("poll");
    let data = slice.get_mapped_range().expect("mapped");
    let rows = data.chunks(row as usize);
    let rows: Vec<u8> = rows.flat_map(|r| r[..w as usize * 4].to_vec()).collect();
    let file = std::fs::File::create(path).expect("a file");
    let mut png = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    let mut png = png.write_header().expect("a picture");
    png.write_image_data(&rows).expect("a picture");
}
