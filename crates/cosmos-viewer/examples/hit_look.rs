//! Pictures and films of moons that hit something, without a window, with the program's own
//! shaders and exposure, and how long the card takes for them.
//!
//! ```text
//! COSMOS_MAPS=FOLDER hit_look OUT [--what opening,fast,graze,slow,planet] [--view game,near]
//!     [--at 0.1,0.5,2,6] [--film 6] [--size 1920x1080] [--times 60] [--built-in]
//! ```
//!
//! `--at` counts seconds after the hit at the pace the game opens with, one round of the
//! ring's own moon in 33 seconds. A film goes from half a second before the hit, as raw
//! pictures for ffmpeg on the standard output. The moons are the program's; the ring here is
//! an even one worked out for each pixel, as dense and bright as that of 10 million particles.
//! `--built-in` takes the graphics that are built into the processor, so that nothing here
//! needs the card.

#[allow(dead_code)]
#[path = "../src/camera.rs"]
mod camera;
#[allow(dead_code)]
#[path = "../src/gpu_time.rs"]
mod gpu_time;
#[allow(dead_code)]
#[path = "../src/render.rs"]
mod render;

use camera::{Camera, Pose};
use cosmos_core::Vec3;
use cosmos_reference::moons::{Moon, Moons, PLANET_DISC, disc_radius};
use glam::Vec3 as V;
use render::thrown::{self, Own};
use render::{FrameUniform, Renderer, RingSource};
use std::io::Write;
use std::path::{Path, PathBuf};

const DT: f64 = 0.16;
/// Of the ring's time in a second: 0.03 rounds.
const PACE: f64 = 0.03 * std::f64::consts::TAU;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

fn moon(id: u32, gm: f64, at: [f64; 2], push: [f64; 2]) -> Moon {
    let r = Vec3::new(at[0], at[1], 0.0);
    let m = Moon::circular(id, gm, r, 1.0);
    Moon {
        v: m.v + Vec3::new(push[0], push[1], 0.0),
        ..m
    }
}

/// The moons just before they meet.
fn case(name: &str) -> Vec<Moon> {
    let hit = |gm: f64, from: [f64; 2], push: [f64; 2]| {
        // One goes round at 0.7; the other comes to it from a little way off.
        let (s, c) = (-0.75f64).sin_cos();
        let a = moon(0, 1.4e-5, [0.7 * c, 0.7 * s], [0.0; 2]);
        let mut b = a;
        (b.id, b.gm) = (1, gm);
        let (out, on) = (Vec3::new(c, s, 0.0), Vec3::new(-s, c, 0.0));
        b.r = a.r + out * from[0] + on * from[1];
        b.v = a.v + out * push[0] + on * push[1];
        vec![a, b]
    };
    match name {
        // What the game opens with.
        "opening" => vec![
            moon(0, 1e-5, [0.400, -0.895], [-0.219, 0.121]),
            moon(1, 1e-5, [0.011, -0.720], [0.0; 2]),
        ],
        "fast" => hit(1.0e-5, [0.22, 0.012], [-1.0, 0.0]),
        "graze" => hit(1.2e-5, [0.1, 0.038], [-0.42, 0.0]),
        "slow" => hit(1.2e-5, [0.052, 0.01], [-0.075, 0.0]),
        "planet" => vec![moon(1, 1e-5, [0.37, -0.23], [-0.55, 0.0])],
        _ => panic!("{name}: opening, fast, graze, slow or planet"),
    }
}

struct Shot {
    moons: Moons,
    /// When they touch.
    hit: f64,
    from: f32,
}

impl Shot {
    fn new(name: &str) -> Self {
        let moons = Moons::new(1.0, DT, case(name));
        let mut m = moons.clone();
        let mut k = 0;
        while m.impacts.is_empty() {
            m.step();
            k += 1;
            assert!(k < 400, "{name} meets nothing");
        }
        let hit = (k as f64 - 1.0 + m.impacts[0].at) * DT;
        let i = &m.impacts[0];
        eprintln!(
            "{name}: hit at {hit:.3}, speed {:.3}, graze {:.2}, energy {:.2e}, at {:?}",
            i.speed.norm(),
            i.graze(),
            i.energy,
            i.pos
        );
        let first = moons.list[0].r;
        let from = first.y.atan2(first.x) as f32;
        Self { moons, hit, from }
    }

    /// The moons `t` after the start, and the rest of the step they are in.
    fn at(&self, t: f64) -> (Moons, f64) {
        let mut m = self.moons.clone();
        for _ in 0..(t / DT) as usize {
            m.step();
        }
        let tau = (t / DT).fract() * DT;
        (m.at(tau), tau)
    }

    /// As the opening looks at it, or close by.
    fn camera(&self, view: &str, t: f64, then: &Moons) -> Camera {
        let mut c = Camera::new();
        let at = then.list.first().map(|m| m.r);
        let hit = then.impacts.first().map(|i| i.pos);
        let at = at.or(hit).unwrap_or(Vec3::new(1.0, 0.0, 0.0));
        let angle = at.y.atan2(at.x) as f32;
        c.turn = angle - self.from;
        let own = self.from;
        let look = |share: f32| V::new(own.cos(), own.sin(), 0.0) * at.norm() as f32 * share;
        c.now = match view {
            "game" => Pose {
                target: look(0.3),
                yaw: own - 0.55,
                pitch: 0.42,
                distance: 2.0,
            },
            "near" => Pose {
                target: look(1.0),
                yaw: own - 0.75,
                pitch: 0.30,
                distance: 0.42,
            },
            "start" => {
                let x = ((t / PACE) as f32 / 9.0).clamp(0.0, 1.0);
                let ease = x * x * (3.0 - 2.0 * x);
                let mix = |a: f32, b: f32| a + (b - a) * ease;
                Pose {
                    target: look(mix(1.0, 0.3)),
                    yaw: own + mix(-0.5, -0.55),
                    pitch: mix(0.12, 0.42),
                    distance: mix(0.8, 2.0),
                }
            }
            _ => panic!("{view}: game, near or start"),
        };
        c
    }
}

/// An even ring as the counters of a large one have it.
fn ring(frame: &FrameUniform, eye: V, moons: &[Moon], size: (u32, u32)) -> Vec<u8> {
    let (w, h) = size;
    let tan = [0, 1].map(|k| frame.view_proj.row(k).truncate().length_recip());
    let ahead = frame.up.cross(frame.right);
    let mut out = vec![0u8; w as usize * h as usize * 8];
    let hides = |dir: V, far: f32, at: V, radius: f32| {
        let to = at - eye;
        let along = to.dot(dir);
        along > 0.0 && along < far && (to - dir * along).length() < radius
    };
    let balls: Vec<(V, f32)> = std::iter::once((V::ZERO, PLANET_DISC as f32))
        .chain(moons.iter().map(|m| {
            let r = V::new(m.r.x as f32, m.r.y as f32, m.r.z as f32);
            (r, disc_radius(m.gm) as f32)
        }))
        .collect();
    let mut die = 0x9e37_79b9u32;
    for y in 0..h {
        for x in 0..w {
            let u = (2.0 * (x as f32 + 0.5) / w as f32 - 1.0) * tan[0];
            let v = (1.0 - 2.0 * (y as f32 + 0.5) / h as f32) * tan[1];
            let dir = ahead + frame.right * u + frame.up * v;
            let long = dir.length();
            let dir = dir / long;
            let far = -eye.z / dir.z;
            die ^= die << 13;
            die ^= die >> 17;
            die ^= die << 5;
            let p = eye + dir * far;
            let r = p.length();
            if far <= 0.0 || !(0.55..0.85).contains(&r) {
                continue;
            }
            if balls.iter().any(|b| hides(dir, far, b.0, b.1)) {
                continue;
            }
            // Particles in this pixel: 10 million over the ring.
            let pixel = 2.0 * tan[1] / h as f32 * far;
            let area = pixel * pixel / dir.z.abs();
            let many = 1e7 * area / (std::f32::consts::PI * (0.85f32.powi(2) - 0.55f32.powi(2)));
            let bell = (die & 0xffff) as f32 / 65536.0 + (die >> 16) as f32 / 65536.0 - 1.0;
            let n = (many + bell * 2.4 * many.sqrt()).max(0.0) * 16.0;
            let at = (y as usize * w as usize + x as usize) * 4;
            out[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
        }
    }
    out
}

struct Card {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

fn card(built_in: bool) -> Card {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::VULKAN;
    let instance = wgpu::Instance::new(desc);
    let want = match built_in {
        true => wgpu::DeviceType::IntegratedGpu,
        false => wgpu::DeviceType::DiscreteGpu,
    };
    let all = cubecl::future::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN));
    let adapter = all.into_iter().find(|a| a.get_info().device_type == want);
    let adapter = adapter.expect("such graphics");
    eprintln!("{}", adapter.get_info().name);
    let times = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    let features = adapter.features() & (times | wgpu::Features::TEXTURE_COMPRESSION_BC);
    let ask = adapter.request_device(&wgpu::DeviceDescriptor {
        label: None,
        required_features: features,
        required_limits: adapter.limits(),
        ..Default::default()
    });
    let (device, queue) = cubecl::future::block_on(ask).expect("a device");
    Card { device, queue }
}

struct Easel {
    card: Card,
    renderer: Renderer,
    target: wgpu::Texture,
    ring: wgpu::Buffer,
    time: gpu_time::GpuTime,
    size: (u32, u32),
}

impl Easel {
    fn paint(&mut self, shot: &Shot, view: &str, t: f64, faces: bool, hits: bool) {
        let (then, tau) = shot.at(t);
        let camera = shot.camera(view, t, &then);
        let (w, h) = self.size;
        let (view_proj, right, up) = camera.matrices(w as f32 / h as f32);
        let points = h as f32 / 1080.0;
        let light = 0.018 * 1.082 * 1.25 * 1.25 * points.powi(2) / 10.0 / 16.0;
        let frame = FrameUniform {
            view_proj,
            right,
            up,
            viewport: [w as f32, h as f32],
            sprite_px: 1.25,
            tau: 0.0,
            intensity: 0.018,
            color_mode: 0.0,
            color_gain: 1.0,
            exposure: 1.3,
            line: [0.45, 0.55, 0.75, 0.35],
            light,
        };
        let queue = &self.card.queue;
        let image = ring(&frame, camera.eye(), &then.list, self.size);
        queue.write_buffer(&self.ring, 0, &image);
        self.renderer.turn = camera.turn;
        self.renderer.tint = false;
        let grey = [0.78, 0.78, 0.80];
        let mut discs = vec![([0.0; 3], PLANET_DISC as f32, [0.50, 0.46, 0.41])];
        let mut own: Vec<Own> = then.list.iter().map(Own::of).collect();
        thrown::sink(&mut own, &then, tau);
        let disc = |o: &Own| (o.at.as_vec3().to_array(), o.radius as f32, grey);
        discs.extend(own.iter().map(disc));
        self.renderer.set_discs(queue, &discs);
        if faces {
            let marks = thrown::marks(&then, tau);
            self.renderer.set_moons(&own, &marks);
        }
        set(&mut self.renderer, &then, &own, tau, hits);
        let mut enc = self.card.device.create_command_encoder(&Default::default());
        self.time.mark(&mut enc, "picture");
        self.renderer.encode(
            &self.card.device,
            queue,
            &mut enc,
            &self.target.create_view(&Default::default()),
            self.size,
            &frame,
            RingSource::Light(self.ring.as_entire_buffer_binding(), 10_000_000),
            true,
        );
        self.time.end(&mut enc);
        queue.submit([enc.finish()]);
        self.renderer.after_submit();
        self.time.after_submit();
        let done = self.card.device.poll(wgpu::PollType::wait_indefinitely());
        done.expect("poll");
    }

    /// The middle and the longest of so many pictures, in milliseconds.
    fn time(&mut self, shot: &Shot, view: &str, t: f64, times: usize, hits: bool) -> [f64; 2] {
        let mut all = vec![];
        for _ in 0..times + 5 {
            self.paint(shot, view, t, true, hits);
            all.extend(self.time.take().iter().map(|p| p.1));
        }
        let mut all = all.split_off(all.len().min(5));
        all.sort_by(f64::total_cmp);
        let at = |k: usize| all.get(k).copied().unwrap_or(f64::NAN);
        [at(all.len() / 2), at(all.len().saturating_sub(1))]
    }

    fn pixels(&self) -> Vec<u8> {
        let (w, h) = self.size;
        let row = (w * 4).next_multiple_of(256);
        let buffer = self.card.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: row as u64 * h as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self.card.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            self.target.size(),
        );
        self.card.queue.submit([enc.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        let done = self.card.device.poll(wgpu::PollType::wait_indefinitely());
        done.expect("poll");
        let data = slice.get_mapped_range().expect("mapped");
        let rows = data.chunks(row as usize);
        rows.flat_map(|r| r[..w as usize * 4].to_vec()).collect()
    }

    fn save(&self, path: &Path) {
        let file = std::fs::File::create(path).expect("a file");
        let file = std::io::BufWriter::new(file);
        let mut png = png::Encoder::new(file, self.size.0, self.size.1);
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        let mut png = png.write_header().expect("a picture");
        png.write_image_data(&self.pixels()).expect("a picture");
    }
}

/// What the program itself does in `Gfx::set_impacts`.
fn set(renderer: &mut Renderer, then: &Moons, own: &[Own], tau: f64, hits: bool) {
    use render::impact::{Around, scene};
    let all = if hits { scene(then, tau) } else { vec![] };
    let planet = ([0.0; 3], PLANET_DISC as f32, [0.60, 0.48, 0.32]);
    let ball = |o: &Own| (o.at.as_vec3().to_array(), o.radius as f32, [0.42; 3]);
    let around = Around {
        sun: renderer.sun(),
        balls: std::iter::once(planet)
            .chain(own.iter().map(ball))
            .collect(),
    };
    renderer.impacts.set(all, around);
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut out, mut size, mut times) = (None, (1920u32, 1080u32), 0);
    let (mut what, mut view) = ("opening".to_string(), "game,near".to_string());
    let (mut at, mut film, mut built_in) = ("0.1,0.5,2,6".to_string(), None, false);
    while let Some(a) = args.next() {
        let mut next = || args.next().expect("a value");
        match a.as_str() {
            "--size" => {
                let s = next();
                let (x, y) = s.split_once('x').expect("1920x1080");
                size = (x.parse().unwrap(), y.parse().unwrap());
            }
            "--times" => times = next().parse().unwrap(),
            "--what" => what = next(),
            "--view" => view = next(),
            "--at" => at = next(),
            "--film" => film = Some(next().parse::<f64>().unwrap()),
            "--built-in" => built_in = true,
            _ => out = Some(PathBuf::from(a)),
        }
    }
    let out = out.expect("hit_look OUT");
    std::fs::create_dir_all(&out).expect("a folder");
    let card = card(built_in);
    let (device, queue) = (&card.device, &card.queue);
    let renderer = Renderer::new(device, queue, FORMAT);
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
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let ring = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ring"),
        size: size.0 as u64 * size.1 as u64 * 8,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let time = gpu_time::GpuTime::new(device, queue);
    let mut easel = Easel {
        card,
        renderer,
        target,
        ring,
        time,
        size,
    };
    for what in what.split(',') {
        let shot = Shot::new(what);
        for view in view.split(',') {
            // The moons' maps come from a thread of their own.
            for _ in 0..40 {
                easel.paint(&shot, view, shot.hit, true, true);
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            if let Some(seconds) = film {
                let mut to = std::io::stdout().lock();
                for k in 0..(seconds * 60.0) as u32 {
                    let t = shot.hit + (k as f64 / 60.0 - 0.5) * PACE;
                    easel.paint(&shot, view, t.max(0.0), true, true);
                    to.write_all(&easel.pixels()).expect("ffmpeg");
                }
                continue;
            }
            for s in at.split(',') {
                let t = shot.hit + s.parse::<f64>().expect("seconds") * PACE;
                easel.paint(&shot, view, t.max(0.0), true, true);
                easel.save(&out.join(format!("{what}-{view}-{s}.png")));
                if times > 0 {
                    let [with, most] = easel.time(&shot, view, t, times, true);
                    let [without, _] = easel.time(&shot, view, t, times, false);
                    println!(
                        "{what} {view} {s} s: {:.2} ms of {with:.2} (longest {most:.2})",
                        with - without
                    );
                }
            }
        }
    }
}
