//! Films of the planets, drawn frame by frame with the program's own shaders:
//! many pictures for each frame, each a part of a pixel aside and a little later,
//! put together in light. They are rendered, not live, and have to be called that.
//!
//! ```text
//! planet_film SHOT.json OUT.mp4 [--lines 2160] [--samples 16] [--from S] [--to S]
//! planet_film SHOT.json FOLDER --stills 0,1.5,9 [--lines 1080] [--samples 16]
//! ```
//!
//! A shot is a file of tracks: numbers at seconds, with a curve through them. See
//! `examples/films`. Maps come from `COSMOS_MAPS`. ffmpeg has to be there.
//!
//! The low flight over Saturn's ring, as it was filmed (4K, 24 pictures a frame):
//!
//! ```text
//! COSMOS_MAPS=target/data/maps-film planet_film films/saturn-low.json OUT.mp4 --samples 24
//! sh films/xclip.sh OUT.mp4 OUT-1080p.mp4
//! ```
//!
//! `films/low_flight.py` writes that camera's way; leave it as it is, so that the
//! shot can be drawn again with another planet and put in its old place. The maps in
//! `maps-film` are made with `planet_maps --large`, but Saturn's is the usual one.

#[allow(dead_code)]
#[path = "../src/camera.rs"]
mod camera;
#[allow(dead_code)]
#[path = "../src/flight_suns.rs"]
mod flight_suns;
#[allow(dead_code)]
#[path = "../src/gpu_time.rs"]
mod gpu_time;
#[allow(dead_code)]
#[path = "../src/render.rs"]
mod render;
#[allow(dead_code)]
#[path = "../src/sun.rs"]
mod sun;

#[allow(dead_code)]
#[path = "films/track.rs"]
mod track;

use cosmos_gpu::GpuContext;
use cosmos_reference::planets::{UNIT_KM, World, place};
use cosmos_reference::satellites::SATELLITES;
use cosmos_reference::turning::radii_km;
use flight_suns::Suns;
use glam::DVec3;
use render::flight::{Thing, View, Who, sun_radius};
use render::flight_draw::{self, FlightPass, Piece};
use render::planet_draw::Face;
use render::ring_draw::{self, RingNow};
use render::{DEPTH_FORMAT, FrameUniform, HDR_FORMAT, Onto, Renderer};
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;
use track::Track;
use wgpu::util::DeviceExt;

const RATE: f64 = 60.0;

// ------------------------------------------------------------------ the shot

struct Shot {
    world: World,
    /// Places by distance and angle from the Sun over the ring, or by latitude and
    /// longitude on the ground.
    ring: bool,
    date: f64,
    seconds: f64,
    soft: f64,
    /// Kilometres below which heights are even, and above which their logarithms are.
    low: f64,
    /// How much of a picture's time the shutter is open.
    shutter: f64,
    glare: f64,
    mist: f64,
    tracks: std::collections::HashMap<String, Track>,
}

impl Shot {
    fn read(path: &Path) -> Shot {
        let text = std::fs::read_to_string(path).expect("the shot");
        let v: Value = serde_json::from_str(&text).expect("JSON");
        let num = |k: &str, or: f64| v.get(k).and_then(Value::as_f64).unwrap_or(or);
        let mut tracks = std::collections::HashMap::new();
        for (name, t) in v["tracks"].as_object().expect("tracks") {
            tracks.insert(name.clone(), Track::read(t));
        }
        let name = v["world"].as_str().expect("a world").to_lowercase();
        let world = World::DRAWN
            .into_iter()
            .chain(World::GIANTS)
            .find(|w| w.facts().name.to_lowercase() == name)
            .expect("a planet");
        Shot {
            world,
            ring: v["places"].as_str() == Some("ring"),
            date: v["date"].as_f64().expect("a date"),
            seconds: v["seconds"].as_f64().expect("seconds"),
            soft: num("soft", 0.35),
            low: num("low", 1.0),
            shutter: num("shutter", 0.5),
            glare: num("glare", 0.0),
            mist: num("mist", 1.0),
            tracks,
        }
    }

    fn get(&self, name: &str, t: f64, or: f64) -> f64 {
        self.tracks.get(name).map_or(or, |k| k.at(t, self.soft))
    }

    /// One whose logarithm is what glides.
    fn get_log(&self, name: &str, t: f64, or: f64) -> f64 {
        let Some(k) = self.tracks.get(name) else {
            return or;
        };
        let keys = k.keys.iter().map(|k| (k.0, k.1.ln())).collect();
        Track { keys, rest: k.rest }.at(t, self.soft).exp()
    }

    fn high(&self, t: f64) -> f64 {
        let k = self.tracks.get("high").expect("high");
        let keys = k.keys.iter().map(|k| (k.0, (k.1 / self.low).asinh()));
        let keys = keys.collect();
        self.low * Track { keys, rest: k.rest }.at(t, self.soft).sinh()
    }
}

/// Everything about a moment.
struct Moment {
    view: View,
    things: Vec<Thing>,
    mist: f64,
    /// The way to the Sun: degrees to the left of straight ahead of the place, up.
    sun: [f64; 2],
}

fn d(v: cosmos_core::Vec3) -> DVec3 {
    DVec3::new(v.x, v.y, v.z)
}

/// The Sun, the planet, and what goes round it.
fn things(world: World, date: f64) -> Vec<Thing> {
    let one = |w: World, r: DVec3| Thing {
        who: Who::Drawn(w),
        r,
        radius: w.facts().radius_km / UNIT_KM,
        gm: w.gm(),
        star: false,
        color: match w {
            World::Earth => [0.16, 0.32, 0.68],
            World::Moon => [0.44, 0.43, 0.41],
            World::Mars => [0.66, 0.27, 0.12],
            World::Jupiter => [0.72, 0.54, 0.36],
            World::Saturn => [0.80, 0.64, 0.38],
            _ => [0.6; 3],
        },
        face: Some(Face::new(w, date, 0.0, false)),
        name: w.facts().name,
    };
    let sun = Thing {
        who: Who::Sun,
        r: DVec3::ZERO,
        radius: sun_radius(),
        gm: 1.0,
        star: true,
        color: [1.0; 3],
        face: None,
        name: "Sun",
    };
    let r = d(place(world, date));
    let mut all = vec![sun, one(world, r)];
    if world == World::Earth {
        all.push(one(World::Moon, d(place(World::Moon, date))));
    }
    if world == World::Saturn {
        // As in the belt's window.
        const TONES: [[f32; 3]; 6] = [
            [0.60, 0.59, 0.57],
            [0.88, 0.89, 0.90],
            [0.74, 0.73, 0.70],
            [0.62, 0.61, 0.59],
            [0.64, 0.62, 0.59],
            [0.72, 0.48, 0.20],
        ];
        all.extend((0..).zip(SATELLITES).take(TONES.len()).map(|(k, m)| Thing {
            who: Who::Moon(k),
            r: r + d(m.place(date)),
            radius: m.radius_km / UNIT_KM,
            gm: m.gm(),
            star: false,
            color: TONES[k as usize],
            face: None,
            name: m.name,
        }));
    }
    all
}

fn turned(v: DVec3, axis: DVec3, by: f64) -> DVec3 {
    let (s, c) = by.sin_cos();
    v * c + axis.cross(v) * s + axis * (axis.dot(v) * (1.0 - c))
}

impl Shot {
    /// Where the camera is from the planet's middle in units, which way is up there,
    /// and the way that `turn` 0 goes: to the planet over the ring, or north.
    fn stand(&self, t: f64, planet: &Thing) -> (DVec3, DVec3, DVec3) {
        let face = planet.face.as_ref().expect("a face");
        let high = self.high(t);
        if self.ring {
            let north = ring_draw::axes(face)[2];
            let sun = -planet.r.normalize();
            // Up is the side in the Sun.
            let up = north * 1f64.copysign(north.dot(sun));
            let to = (sun - up * up.dot(sun)).normalize();
            let round = self.get("round", t, 0.0).to_radians();
            let out = to * round.cos() + up.cross(to) * round.sin();
            let far = self.get("out", t, 100_000.0);
            return ((out * far + up * high) / UNIT_KM, up, -out);
        }
        let (lat, lon) = (
            self.get("lat", t, 0.0).to_radians(),
            self.get("lon", t, 0.0).to_radians(),
        );
        let [x, y, z] = face.axes;
        let out = x * lon.cos() + y * lon.sin();
        let up = out * lat.cos() + z * lat.sin();
        let (a, b) = radii_km(self.world);
        let long = ((a * lat.cos()).powi(2) + (b * lat.sin()).powi(2)).sqrt();
        let ground = (out * (a * a * lat.cos()) + z * (b * b * lat.sin())) / long;
        let north = z * lat.cos() - out * lat.sin();
        ((ground + up * high) / UNIT_KM, up, north)
    }

    fn moment(&self, t: f64, size: (u32, u32), aside: [f64; 2]) -> Moment {
        let date = self.date + self.get("days", t, 0.0);
        let things = things(self.world, date);
        let planet = things[1];
        let (from, up, zero) = self.stand(t, &planet);
        let eye = planet.r + from;
        let turn = self.get("turn", t, 0.0).to_radians();
        let tilt = self.get("tilt", t, 0.0).to_radians();
        let level = turned(zero, up, turn);
        let ahead = level * tilt.cos() + up * tilt.sin();
        let above = up * tilt.cos() - level * tilt.sin();
        let roll = self.get("roll", t, 0.0).to_radians();
        let above = turned(above, ahead, roll);
        let right = ahead.cross(above);
        let tan = (0.5 * self.get("fov", t, 45.0).to_radians()).tan();
        // A part of a pixel aside.
        let px = 2.0 * tan / size.1 as f64;
        let ahead = (ahead + right * (aside[0] * px) + above * (aside[1] * px)).normalize();
        let right = ahead.cross(above).normalize();
        let above = right.cross(ahead);
        let view = View {
            eye,
            right,
            up: above,
            ahead,
            tan: [tan * size.0 as f64 / size.1 as f64, tan],
            size: [size.0 as f64, size.1 as f64],
        };
        let sun = (-eye).normalize();
        let flat = sun - up * up.dot(sun);
        let sun = [
            up.cross(zero).dot(flat).atan2(zero.dot(flat)).to_degrees(),
            up.dot(sun).asin().to_degrees(),
        ];
        Moment {
            view,
            things,
            mist: if self.ring {
                self.mist_at(t, &planet)
            } else {
                0.0
            },
            sun,
        }
    }

    /// As `Plane::update` in the belt's window has it: what the ice hides while one
    /// flies through it.
    fn mist_at(&self, t: f64, saturn: &Thing) -> f64 {
        let ring = RingNow::default();
        let at = |t: f64| {
            let (from, ..) = self.stand(t, saturn);
            ring_draw::stands(saturn, saturn.r + from).expect("over the ring")
        };
        let much = |p: DVec3| 0.8 * (1.0 - (-2.0 * ring.thick(p)).exp());
        let now = at(t);
        let mut mist = much(now) * (-(now.z / 4.0).powi(2)).exp();
        let mut last = now;
        for k in 1..80 {
            let back = k as f64 / 80.0;
            let was = at(t - back);
            if was.z * last.z < 0.0 {
                mist = mist.max(much(was) * (-back / 0.22).exp());
            }
            last = was;
        }
        mist * self.mist
    }
}

// ------------------------------------------------------------------ the studio

const GROUPS: u32 = 8;
/// What a lens scatters: widths in pixels of a 2160-line picture, and shares.
const LENS: [(f64, f64); 4] = [(10.0, 0.42), (34.0, 0.28), (120.0, 0.18), (420.0, 0.12)];

struct Studio {
    ctx: GpuContext,
    renderer: Renderer,
    suns: Suns,
    size: (u32, u32),
    hdr: wgpu::TextureView,
    depth: wgpu::TextureView,
    layout: wgpu::BindGroupLayout,
    pipes: [wgpu::ComputePipeline; 4],
    buffers: [wgpu::Buffer; 5],
    back: wgpu::Buffer,
}

#[derive(Clone, Copy)]
struct Setting {
    count: u32,
    first: u32,
    exposure: f32,
    glare: f32,
    seed: u32,
    sigma: f32,
    weight: f32,
    along: u32,
}

impl Studio {
    fn new(size: (u32, u32)) -> Self {
        let ctx = GpuContext::new().expect("a card");
        let device = &ctx.device;
        let renderer = Renderer::new(device, &ctx.queue, wgpu::TextureFormat::Rgba8UnormSrgb);
        let suns = Suns::new(device, &ctx.queue);
        let picture = |format, usage| {
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("film"),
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
            });
            t.create_view(&Default::default())
        };
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("film"),
            source: wgpu::ShaderSource::Wgsl(include_str!("planet_film.wgsl").into()),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let buffer = |ty| wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let store = || buffer(wgpu::BufferBindingType::Storage { read_only: false });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("film"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(1, store()),
                entry(2, buffer(wgpu::BufferBindingType::Uniform)),
                entry(3, store()),
                entry(4, store()),
                entry(5, store()),
                entry(6, store()),
            ],
        });
        let whole = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("film"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipes = ["add", "shrink", "blur", "develop"].map(|name| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: Some(&whole),
                module: &module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        });
        let all = size.0 as u64 * size.1 as u64;
        let few = size.0.div_ceil(8) as u64 * size.1.div_ceil(8) as u64;
        let make = |size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("film"),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let store = wgpu::BufferUsages::STORAGE;
        let from = store | wgpu::BufferUsages::COPY_SRC;
        let buffers = [
            make(all * 16, store),
            make(few * 16, store),
            make(few * 16, store),
            make(few * 16, store),
            make(all * 4, from),
        ];
        let read = wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ;
        Self {
            hdr: picture(HDR_FORMAT, wgpu::TextureUsages::TEXTURE_BINDING),
            depth: picture(DEPTH_FORMAT, wgpu::TextureUsages::empty()),
            back: make(all * 4, read),
            renderer,
            suns,
            size,
            layout,
            pipes,
            buffers,
            ctx,
        }
    }

    fn work(&self, enc: &mut wgpu::CommandEncoder, pipe: usize, s: Setting) {
        let tail = |x: u32| x.to_le_bytes();
        let real = |x: f32| x.to_le_bytes();
        let words = [
            tail(self.size.0),
            tail(self.size.1),
            tail(s.count),
            tail(s.first),
            real(s.exposure),
            real(s.glare),
            tail(s.seed),
            real(s.sigma),
            real(s.weight),
            tail(s.along),
            real(12.0),
            real(0.0),
        ];
        let device = &self.ctx.device;
        let words = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("film"),
            contents: words.as_flattened(),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let own = |k: usize| self.buffers[k].as_entire_binding();
        let all = [
            wgpu::BindingResource::TextureView(&self.hdr),
            own(0),
            words.as_entire_binding(),
            own(1),
            own(2),
            own(3),
            own(4),
        ];
        let entries: Vec<_> = (0..)
            .zip(all)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("film"),
            layout: &self.layout,
            entries: &entries,
        });
        let mut pass = enc.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.pipes[pipe]);
        pass.set_bind_group(0, &bind, &[]);
        let by = if pipe == 1 || pipe == 2 { 8 } else { 1 };
        pass.dispatch_workgroups(
            self.size.0.div_ceil(by).div_ceil(GROUPS),
            self.size.1.div_ceil(by).div_ceil(GROUPS),
            1,
        );
    }

    fn scene(&mut self, enc: &mut wgpu::CommandEncoder, m: &Moment, minutes: f64) {
        let (device, queue) = (&self.ctx.device, &self.ctx.queue);
        let view = &m.view;
        let pieces = flight_draw::pieces(view, &m.things, &RingNow::default(), m.mist, false);
        self.suns
            .prepare(device, queue, enc, view, &m.things, minutes);
        let frame = FrameUniform {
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
        };
        let size = self.size;
        let suns = &self.suns;
        let solid = |flight: &FlightPass, pass: &mut wgpu::RenderPass| {
            for piece in &pieces.order {
                match piece {
                    Piece::Balls(some) => flight.draw_balls(pass, some),
                    Piece::Star(who) => suns.draw(*who, size, pass),
                    Piece::Ring => flight.planets.draw_ring(pass),
                    Piece::Broken => {}
                }
            }
        };
        let onto = Onto {
            device,
            queue,
            encoder: enc,
            view: &self.hdr,
            size,
        };
        self.renderer
            .encode_film(onto, &self.depth, &frame, &pieces, solid);
    }

    /// The frame that begins at `t`: pictures of 10 bits a colour.
    fn frame(&mut self, shot: &Shot, t: f64, samples: u32, seed: u32) -> Vec<u8> {
        let exposure = shot.get_log("light", t, 1.0) as f32;
        let plain = Setting {
            count: samples,
            first: 0,
            exposure,
            glare: shot.glare as f32,
            seed,
            sigma: 1.0,
            weight: 1.0,
            along: 0,
        };
        for k in 0..samples {
            // A bell over 1.6 pixels: crisp, and without crawling edges.
            let bell = |x: f64| {
                let x = 2.0 * x - 1.0;
                0.5 * (1.0 - (1.0 - x.abs()).sqrt()).copysign(x) * 1.9
            };
            let aside = [bell(radical(k + 1, 2)), bell(radical(k + 1, 3))];
            let open = (k as f64 + radical(k + seed * 7 + 1, 5)) / samples as f64;
            let m = shot.moment(t + open * shot.shutter / RATE, self.size, aside);
            let mut enc = self.ctx.device.create_command_encoder(&Default::default());
            self.scene(&mut enc, &m, 200.0 + t);
            let first = (k == 0) as u32;
            self.work(&mut enc, 0, Setting { first, ..plain });
            self.ctx.queue.submit([enc.finish()]);
        }
        let mut enc = self.ctx.device.create_command_encoder(&Default::default());
        if shot.glare > 0.0 {
            self.work(&mut enc, 1, plain);
            for (wide, weight) in LENS {
                let sigma = (wide * self.size.1 as f64 / 2160.0 / 8.0).max(0.4) as f32;
                let weight = weight as f32;
                for along in [0, 1] {
                    let s = Setting {
                        sigma,
                        weight,
                        along,
                        ..plain
                    };
                    self.work(&mut enc, 2, s);
                }
            }
        }
        self.work(&mut enc, 3, plain);
        let bytes = self.back.size();
        enc.copy_buffer_to_buffer(&self.buffers[4], 0, &self.back, 0, bytes);
        self.ctx.queue.submit([enc.finish()]);
        let slice = self.back.slice(..);
        slice.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        let done = self.ctx.device.poll(wgpu::PollType::wait_indefinitely());
        done.expect("poll");
        let out = slice.get_mapped_range().expect("mapped").to_vec();
        self.back.unmap();
        out
    }

    /// Until the maps of what is near are on the card.
    fn warm(&mut self, shot: &Shot, t: f64) {
        let begun = Instant::now();
        let mut after = 0;
        while after < 45 {
            let m = shot.moment(t, self.size, [0.0; 2]);
            let mut enc = self.ctx.device.create_command_encoder(&Default::default());
            self.scene(&mut enc, &m, 200.0);
            self.ctx.queue.submit([enc.finish()]);
            let done = self.ctx.device.poll(wgpu::PollType::wait_indefinitely());
            done.expect("poll");
            after += self.renderer.planets().is_sharp(shot.world) as u32;
            if after == 0 {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(begun.elapsed().as_secs() < 120, "the maps never came");
        }
        println!("maps after {:.1} s", begun.elapsed().as_secs_f64());
    }
}

/// Van der Corput's numbers: even over 0 to 1, however many one takes.
fn radical(mut n: u32, base: u32) -> f64 {
    let (mut out, mut by) = (0.0, 1.0 / base as f64);
    while n > 0 {
        out += by * (n % base) as f64;
        n /= base;
        by /= base as f64;
    }
    out
}

/// What a still shows, in words.
fn tell(shot: &Shot, t: f64, m: &Moment) {
    let planet = &m.things[1];
    let (from, up, _) = shot.stand(t, planet);
    let km = from * UNIT_KM;
    println!(
        "{t:.2}: {:.0} km from the middle, {:.1} high; the Sun at turn {:.1}, tilt {:.1}; \
         mist {:.2}",
        km.length(),
        if shot.ring { km.dot(up) } else { shot.high(t) },
        m.sun[0],
        m.sun[1],
        m.mist
    );
    for x in &m.things {
        if let Some([px, py, _]) = m.view.place(x.r) {
            let r = m.view.pixels(x);
            let [w, h] = m.view.size;
            if px > -r && py > -r && px < w + r && py < h + r {
                println!("    {} at {px:.0}, {py:.0}, radius {r:.1}", x.name);
            }
        }
    }
}

fn save(path: &Path, size: (u32, u32), ten: &[u8]) {
    let file = std::fs::File::create(path).expect("a file");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), size.0, size.1);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let data: Vec<u8> = ten
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|b| {
            let x = u32::from_le_bytes(*b);
            [x >> 22, x >> 12, x >> 2].map(|v| (v & 255) as u8)
        })
        .collect();
    let mut to = enc.write_header().expect("png");
    to.write_image_data(&data).expect("png");
}

fn main() {
    let mut args = std::env::args().skip(1);
    let shot = PathBuf::from(args.next().expect("SHOT.json"));
    let out = PathBuf::from(args.next().expect("OUT"));
    let (mut lines, mut samples, mut stills) = (2160u32, 16u32, None);
    let (mut from, mut to) = (0.0, f64::INFINITY);
    let mut lossless = false;
    while let Some(a) = args.next() {
        let mut next = || args.next().expect("a value");
        match a.as_str() {
            "--lines" => lines = next().parse().expect("lines"),
            "--samples" => samples = next().parse().expect("samples"),
            "--from" => from = next().parse().expect("seconds"),
            "--to" => to = next().parse().expect("seconds"),
            "--lossless" => lossless = true,
            "--stills" => {
                let list = next();
                let all = list.split(',').map(|x| x.parse::<f64>().expect("seconds"));
                stills = Some(all.collect::<Vec<_>>());
            }
            _ => panic!("{a}?"),
        }
    }
    let shot_name = shot.file_stem().unwrap().to_string_lossy().to_string();
    let shot = Shot::read(&shot);
    let size = (lines * 16 / 9, lines);
    let mut studio = Studio::new(size);
    if let Some(all) = stills {
        std::fs::create_dir_all(&out).expect("a folder");
        for (k, t) in all.into_iter().enumerate() {
            if k == 0 {
                studio.warm(&shot, t);
            }
            tell(&shot, t, &shot.moment(t, size, [0.0; 2]));
            let picture = studio.frame(&shot, t, samples, k as u32);
            let name = format!("{shot_name}-{t:05.2}.png");
            save(&out.join(name), size, &picture);
        }
        return;
    }
    let first = (from * RATE).round() as u32;
    let last = (to.min(shot.seconds) * RATE).round() as u32;
    studio.warm(&shot, from);
    let quality: &[&str] = if lossless {
        &["-c:v", "libx264rgb", "-preset", "ultrafast", "-qp", "0"]
    } else {
        &track::MASTER
    };
    let mut ffmpeg = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "x2rgb10le",
        ])
        .args([
            "-s",
            &format!("{}x{}", size.0, size.1),
            "-r",
            "60",
            "-i",
            "-",
        ])
        .args(quality)
        .args(["-movflags", "+faststart"])
        .arg(&out)
        .stdin(Stdio::piped())
        .spawn()
        .expect("ffmpeg");
    let mut pipe = ffmpeg.stdin.take().expect("a pipe");
    let (give, take) = std::sync::mpsc::sync_channel::<Vec<u8>>(8);
    let writer = std::thread::spawn(move || {
        for picture in take {
            pipe.write_all(&picture).expect("ffmpeg takes it");
        }
    });
    let begun = Instant::now();
    for k in first..last {
        let picture = studio.frame(&shot, k as f64 / RATE, samples, k);
        give.send(picture).expect("the writer lives");
    }
    drop(give);
    writer.join().expect("written");
    assert!(ffmpeg.wait().expect("ffmpeg").success());
    println!(
        "{}: {} frames of {} pictures in {:.0} s",
        out.display(),
        last - first,
        samples,
        begun.elapsed().as_secs_f64()
    );
}
