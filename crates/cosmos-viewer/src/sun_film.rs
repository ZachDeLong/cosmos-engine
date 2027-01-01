//! Films of the Sun: the shaders of the grade "Extreme" (`sun_extreme.rs`)
//! drawn frame by frame, with many samples a pixel and an open shutter. They
//! are rendered, not live, and have to be called that.
//!
//! A shot is a function of the second, so a film can be drawn in pieces of a
//! second and gone on with later:
//!
//! ```text
//! cosmos-viewer --sun-film eruption --film-set folder=target/film --film-set lines=2160
//! ```
//!
//! ffmpeg has to be there. What comes out: the pieces, `SHOT-LINES.mp4` in high
//! quality, and `SHOT-x.mp4` within what X takes from everybody.

use crate::sun::extreme::{Eruption, Extreme, Finish, Moment, Shares};
use crate::sun::{self, Pipes, SUN_RADIUS, Star, Sun, View, place};
use glam::DVec3;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

/// Pictures in a second.
pub const RATE: u32 = 60;

/// Where the camera is and what it looks at, along the star's axes, in Mm.
#[derive(Clone, Copy, Debug)]
pub struct Cam {
    pub eye: DVec3,
    pub to: DVec3,
    pub up: DVec3,
    /// Height of the picture in degrees.
    pub fov: f64,
}

impl Cam {
    pub fn view(&self, size: (u32, u32)) -> View {
        let ahead = (self.to - self.eye).normalize();
        let right = ahead.cross(self.up).normalize();
        let up = right.cross(ahead);
        let tan = (self.fov.to_radians() / 2.0).tan();
        let tan = [tan * size.0 as f64 / size.1 as f64, tan];
        let high = self.eye.length() - SUN_RADIUS;
        View {
            right,
            up,
            tan,
            size,
            clip: sun::endless(right, up, tan, (0.02 * high).clamp(0.1, 14.0)),
            unit: 1.0,
        }
    }
}

/// Everything about a moment of a shot.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    pub cam: Cam,
    /// Minutes on the surface.
    pub minutes: f64,
    pub exposure: f64,
}

/// A shot of a film.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shot {
    /// From a dot to the surface.
    Arrival,
    /// Low over the ground, past a loop.
    Ground,
    /// An eruption at the edge.
    Eruption,
}

fn ease(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * x * (x * (6.0 * x - 15.0) + 10.0)
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// A place by longitude, latitude and height above the ground.
fn over(lon: f64, lat: f64, high: f64) -> DVec3 {
    place(lon, lat) * (SUN_RADIUS + high)
}

impl Shot {
    pub const ALL: [(&'static str, Shot); 3] = [
        ("arrival", Shot::Arrival),
        ("ground", Shot::Ground),
        ("eruption", Shot::Eruption),
    ];

    pub fn named(name: &str) -> Option<Shot> {
        Self::ALL.iter().find(|s| s.0 == name).map(|s| s.1)
    }

    pub fn seconds(self) -> f64 {
        match self {
            Shot::Arrival => 15.0,
            Shot::Ground => 13.0,
            Shot::Eruption => 15.0,
        }
    }

    pub fn eruption(self, star: &Star) -> Option<Eruption> {
        match self {
            Shot::Eruption => Some(Eruption::over(star, 4, 498.4, 1.0)),
            _ => None,
        }
    }

    pub fn at(self, second: f64) -> Scene {
        match self {
            Shot::Arrival => arrival(second),
            Shot::Ground => ground(second),
            Shot::Eruption => erupting(second),
        }
    }
}

/// A curve through places at given seconds, at rest at both ends, that never
/// goes back in between (Fritsch and Carlson).
fn through<const N: usize>(keys: [(f64, f64); N], second: f64) -> f64 {
    let t = second.clamp(keys[0].0, keys[N - 1].0);
    let k = (keys.iter().rposition(|k| k.0 <= t).unwrap_or(0)).min(N - 2);
    let slope = |i: usize| {
        if i == 0 || i == N - 1 {
            return 0.0;
        }
        let d = (keys[i].1 - keys[i - 1].1) / (keys[i].0 - keys[i - 1].0);
        let e = (keys[i + 1].1 - keys[i].1) / (keys[i + 1].0 - keys[i].0);
        if d * e <= 0.0 {
            0.0
        } else {
            2.0 * d * e / (d + e)
        }
    };
    let long = keys[k + 1].0 - keys[k].0;
    let u = (t - keys[k].0) / long;
    let (u2, u3) = (u * u, u * u * u);
    (2.0 * u3 - 3.0 * u2 + 1.0) * keys[k].1
        + (u3 - 2.0 * u2 + u) * long * slope(k)
        + (3.0 * u2 - 2.0 * u3) * keys[k + 1].1
        + (u3 - u2) * long * slope(k + 1)
}

/// Down along a great circle from `from` over `to`: a share `a` of the way on
/// the ground, `high` above it. The view goes from the star's middle to a place
/// `far` degrees ahead and `up` above the ground, by the share `b`.
fn along(from: (f64, f64), to: (f64, f64), a: f64, high: f64, far: f64, up: f64, b: f64) -> Cam {
    let (p, q) = (place(from.0, from.1), place(to.0, to.1));
    let axis = p.cross(q).normalize();
    let turn = |v: DVec3, angle: f64| v * angle.cos() + axis.cross(v) * angle.sin();
    let n = turn(p, p.angle_between(q) * a);
    let on = axis.cross(n);
    Cam {
        eye: n * (SUN_RADIUS + high),
        to: turn(n, far.to_radians()) * ((SUN_RADIUS + up) * b),
        up: n + on,
        fov: 38.0,
    }
}

fn arrival(second: f64) -> Scene {
    let keys = [
        (0.0, 1500.0f64),
        (3.8, 14.0),
        (6.2, 2.75),
        (8.4, 1.75),
        (15.0, 0.125),
    ];
    let high = through(keys.map(|k| (k.0, k.1.ln())), second).exp() * SUN_RADIUS;
    let a = ease((second - 1.0) / 14.0);
    let look = ease((second - 5.6) / 9.4);
    // Towards the middle of a group of spots, and down before it.
    let (from, to) = ((-26.0, -34.0), (11.6, 17.4));
    let angle = place(from.0, from.1).angle_between(place(to.0, to.1));
    let far = 16.5;
    let a = a * (1.0 - f64::to_radians(far) / angle);
    Scene {
        cam: along(from, to, a, high, far * look, 42.0 * look, look),
        minutes: 200.0 + second,
        exposure: 1.0,
    }
}

fn ground(second: f64) -> Scene {
    let a = second / Shot::Ground.seconds();
    Scene {
        cam: Cam {
            eye: over(mix(4.2, 8.4, a), mix(3.4, 7.4, a), mix(33.0, 43.0, a)),
            to: over(mix(13.0, 12.6, a), 20.0, mix(52.0, 46.0, a)),
            up: over(10.0, 8.0, 0.0),
            fov: 42.0,
        },
        minutes: 300.0 + second,
        exposure: 1.0,
    }
}

fn erupting(second: f64) -> Scene {
    let a = ease(second / Shot::Eruption.seconds());
    // The flash is as bright as a camera lets it be for a moment.
    let flash = ((second - 4.2) / 1.0).clamp(0.0, 1.0) * (-(second - 5.2).max(0.0) / 3.0).exp();
    Scene {
        cam: Cam {
            eye: over(mix(49.0, 43.0, a), 11.0, mix(115.0, 165.0, a)),
            to: over(79.0, 15.0, mix(42.0, 158.0, a)),
            up: over(70.0, 12.0, 0.0),
            fov: mix(34.0, 44.0, a),
        },
        minutes: 500.0 + second,
        exposure: 1.0 - 0.18 * flash,
    }
}

type Card<'a> = (&'a wgpu::Device, &'a wgpu::Queue);
/// Draws what lies behind the star, and clears the picture.
pub type Behind<'a> =
    &'a mut dyn FnMut(&mut wgpu::CommandEncoder, &wgpu::TextureView, &wgpu::TextureView, &View);

/// Nothing but black. For stills without the program's other shaders.
#[allow(dead_code)]
pub fn nothing(
    enc: &mut wgpu::CommandEncoder,
    hdr: &wgpu::TextureView,
    _depth: &wgpu::TextureView,
    _view: &View,
) {
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("black"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: hdr,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
}

/// A studio: what draws frames of any shot into memory.
pub struct Studio<'a> {
    card: Card<'a>,
    pub pipes: Pipes,
    pub sun: Sun,
    pub extreme: Extreme,
    size: (u32, u32),
    texture: wgpu::Texture,
    buffer: wgpu::Buffer,
}

pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

impl<'a> Studio<'a> {
    pub fn new(
        card: Card<'a>,
        pipes: Pipes,
        (depth, hdr): (sun::Depth, wgpu::TextureFormat),
        star: Star,
        grade: sun::Grade,
        finish: Finish,
        size: (u32, u32),
    ) -> Self {
        let (device, queue) = card;
        let extreme = Extreme::new(card, &pipes, hdr, depth, FORMAT, (&star, &|| {}), finish);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a frame"),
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
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("a frame"),
            size: Self::row(size) as u64 * size.1 as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            sun: Sun::new(device, queue, &pipes, star, grade),
            card,
            pipes,
            extreme,
            size,
            texture,
            buffer,
        }
    }

    fn row(size: (u32, u32)) -> u32 {
        (size.0 * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
    }

    /// The same moment as the finest of the other grades draws it, to put beside.
    #[allow(dead_code)]
    pub fn as_today(
        &mut self,
        scene: &Scene,
        (depth, hdr): (sun::Depth, wgpu::TextureFormat),
    ) -> Vec<u8> {
        let (device, queue) = self.card;
        let make = |format, usage| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("as today"),
                size: self.texture.size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: usage | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            texture.create_view(&Default::default())
        };
        let light = make(hdr, wgpu::TextureUsages::TEXTURE_BINDING);
        let depth = make(depth.format, wgpu::TextureUsages::empty());
        let view = scene.cam.view(self.size);
        let now = Moment {
            view,
            middle: -scene.cam.eye,
            minutes: scene.minutes,
            eye: 0.0,
            light: None,
            outshine: 1.0,
        };
        self.sun.wait(device, queue, &self.pipes);
        Extreme::paint_ahead(self.card, &self.pipes, &mut self.sun, &now);
        let mut enc = device.create_command_encoder(&Default::default());
        let seen = sun::Seen {
            view: &view,
            middle: now.middle,
            turn: glam::DQuat::IDENTITY,
            minutes: now.minutes,
            eye: 0.0,
            light: None,
            outshine: 1.0,
        };
        self.sun
            .prepare(device, queue, &mut enc, &self.pipes, &seen);
        nothing(&mut enc, &light, &depth, &view);
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("as today"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &light,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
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
            self.sun.draw(&self.pipes, &mut pass);
        }
        let mut spread = sun::Spread::default();
        spread.encode(device, &mut enc, &self.pipes, &light, self.size);
        let to = self.texture.create_view(&Default::default());
        let screen = sun::Screen::new(device, &self.pipes, FORMAT);
        screen.encode(device, &mut enc, &self.pipes, &light, &to);
        queue.submit([enc.finish()]);
        self.read()
    }

    /// The picture of `scene`, four bytes a pixel. `scene` is asked with how far
    /// the shutter is, from 0 to 1.
    pub fn frame(
        &mut self,
        scene: &dyn Fn(f64) -> Scene,
        eruption: Option<&Eruption>,
        shares: Shares,
        behind: Behind<'_>,
        clock: Option<&mut crate::gpu_time::GpuTime>,
    ) -> Vec<u8> {
        let size = self.size;
        let seen = |open: f64| {
            let s = scene(open);
            Moment {
                view: s.cam.view(size),
                middle: -s.cam.eye,
                minutes: s.minutes,
                eye: 0.0,
                light: None,
                outshine: 1.0,
            }
        };
        self.extreme.shares = Shares {
            exposure: shares.exposure * scene(0.5).exposure as f32,
            ..shares
        };
        Extreme::paint_ahead(self.card, &self.pipes, &mut self.sun, &seen(0.0));
        let view = self.texture.create_view(&Default::default());
        self.extreme.picture(
            self.card,
            &self.pipes,
            &mut self.sun,
            &seen,
            eruption.map(std::slice::from_ref).unwrap_or_default(),
            behind,
            clock,
            &view,
        );
        self.read()
    }

    /// Back from the card.
    fn read(&self) -> Vec<u8> {
        let (device, queue) = self.card;
        let size = self.size;
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(Self::row(size)),
                    rows_per_image: Some(size.1),
                },
            },
            self.texture.size(),
        );
        queue.submit([enc.finish()]);
        let slice = self.buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let mut out = Vec::with_capacity((size.0 * size.1 * 4) as usize);
        {
            let data = slice.get_mapped_range().expect("mapped");
            for row in data.chunks(Self::row(size) as usize) {
                out.extend_from_slice(&row[..size.0 as usize * 4]);
            }
        }
        self.buffer.unmap();
        out
    }
}

// ------------------------------------------------------------------ into a file

/// What `--sun-film` and `--film-set` ask for.
#[derive(Clone, Debug)]
pub struct Plan {
    pub shot: Shot,
    pub folder: PathBuf,
    /// Lines of the picture, 9 for 16 pixels across.
    pub lines: u32,
    pub samples: u32,
    /// Share of the pixels along each side that gas is worked out for in each
    /// sample. All samples together have more.
    pub gas: f32,
    /// Texels along a side of the map of the surface.
    pub map: u32,
    /// Stop after so many seconds, after a whole piece. The next call goes on.
    pub budget: f64,
}

impl Plan {
    pub const USAGE: &str = "--sun-film arrival|ground|eruption, and --film-set folder=PATH, \
                             lines=2160, samples=16, gas=0.5, map=2048 or for=SECONDS";

    pub fn new(shot: &str) -> Option<Self> {
        Some(Self {
            shot: Shot::named(shot)?,
            folder: PathBuf::from("target/film"),
            lines: 2160,
            samples: Finish::FILM.samples,
            gas: 0.5,
            map: 2048,
            budget: f64::INFINITY,
        })
    }

    pub fn set(&mut self, text: &str) -> Option<()> {
        let (key, value) = text.split_once('=')?;
        match key {
            "folder" => self.folder = PathBuf::from(value),
            "lines" => self.lines = value.parse().ok().filter(|n| n % 18 == 0)?,
            "samples" => self.samples = value.parse().ok().filter(|n| (1..=64).contains(n))?,
            "gas" => self.gas = value.parse().ok().filter(|x| (0.1..=1.0).contains(x))?,
            "map" => {
                self.map = value
                    .parse()
                    .ok()
                    .filter(|n| [1024, 2048, 4096].contains(n))?
            }
            "for" => self.budget = value.parse().ok()?,
            _ => return None,
        }
        Some(())
    }

    fn name(&self) -> &'static str {
        let own = Shot::ALL.iter().find(|s| s.1 == self.shot);
        own.expect("it is one of them").0
    }

    fn pieces(&self) -> u32 {
        (self.shot.seconds()).ceil() as u32
    }

    fn piece(&self, k: u32) -> PathBuf {
        let name = format!("{}-{}-{k:02}.mkv", self.name(), self.lines);
        self.folder.join(name)
    }
}

/// The colours of a screen, said to whoever plays it.
const COLOURS: [&str; 8] = [
    "-colorspace",
    "bt709",
    "-color_primaries",
    "bt709",
    "-color_trc",
    "bt709",
    "-color_range",
    "tv",
];

fn ffmpeg(before: &[&str], file: &Path) -> Result<(), String> {
    let mut run = Command::new("ffmpeg");
    run.args(["-v", "error", "-y"]).args(before).arg(file);
    let done = run.stdin(Stdio::null()).status();
    match done {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("ffmpeg: {s}")),
        Err(e) => Err(format!("ffmpeg: {e}")),
    }
}

/// Draw the pieces that are not there yet, and put them together when all are.
/// Says whether they are.
pub fn run(plan: &Plan, studio: &mut Studio<'_>, behind: Behind<'_>) -> Result<bool, String> {
    let begun = Instant::now();
    std::fs::create_dir_all(&plan.folder).map_err(|e| e.to_string())?;
    let eruption = plan.shot.eruption(&studio.sun.star);
    let (w, h) = studio.size;
    let mut longest = 0.0f64;
    for k in 0..plan.pieces() {
        let file = plan.piece(k);
        if file.exists() {
            continue;
        }
        let from = Instant::now();
        if begun.elapsed().as_secs_f64() + 1.1 * longest > plan.budget {
            println!("{}: to be gone on with at second {k}", plan.name());
            return Ok(false);
        }
        let part = file.with_extension("part.mkv");
        let size = format!("{w}x{h}");
        let mut run = Command::new("ffmpeg");
        run.args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba"]);
        run.args(["-s", &size, "-r", "60", "-i", "-"]);
        run.args(["-vf", "scale=out_color_matrix=bt709:out_range=tv"]);
        run.args(["-c:v", "libx264", "-preset", "fast", "-crf", "12"]);
        run.args(["-pix_fmt", "yuv420p"]).args(COLOURS).arg(&part);
        let mut child = (run.stdin(Stdio::piped()).spawn()).map_err(|e| format!("ffmpeg: {e}"))?;
        let mut pipe = child.stdin.take().expect("a pipe");
        let last = (plan.shot.seconds() * RATE as f64).round() as u32;
        for i in k * RATE..((k + 1) * RATE).min(last) {
            // The shutter is open for half the time.
            let scene = |open: f64| plan.shot.at((i as f64 + 0.5 * open) / RATE as f64);
            let shares = Shares::default();
            let picture = studio.frame(&scene, eruption.as_ref(), shares, behind, None);
            std::io::Write::write_all(&mut pipe, &picture).map_err(|e| e.to_string())?;
        }
        drop(pipe);
        let done = child.wait().map_err(|e| e.to_string())?;
        if !done.success() {
            return Err(format!("ffmpeg: {done}"));
        }
        std::fs::rename(&part, &file).map_err(|e| e.to_string())?;
        longest = longest.max(from.elapsed().as_secs_f64());
        println!(
            "{} second {k}: {:.1} s",
            plan.name(),
            from.elapsed().as_secs_f64()
        );
    }
    join(plan)?;
    Ok(true)
}

/// All pieces into one file, and into one for X: 1080 lines, 60 frames a second,
/// H.264 High with closed groups of pictures, 4:2:0, far below 512 MB.
fn join(plan: &Plan) -> Result<(), String> {
    let list = plan
        .folder
        .join(format!("{}-{}.txt", plan.name(), plan.lines));
    let names: String = (0..plan.pieces())
        .map(|k| {
            let piece = plan.piece(k);
            let name = piece.file_name().expect("a name").to_string_lossy();
            format!("file '{name}'\n")
        })
        .collect();
    std::fs::write(&list, names).map_err(|e| e.to_string())?;
    let list = list.to_string_lossy();
    let from = ["-f", "concat", "-safe", "0", "-i", &*list];
    let whole = (plan.folder).join(format!("{}-{}.mp4", plan.name(), plan.lines));
    let copy = ["-c", "copy", "-movflags", "+faststart"];
    ffmpeg(&[&from[..], &copy].concat(), &whole)?;
    let small = [
        "-vf",
        "scale=1920:1080:flags=lanczos",
        "-c:v",
        "libx264",
        "-profile:v",
        "high",
        "-preset",
        "slow",
        "-crf",
        "15",
        "-maxrate",
        "24M",
        "-bufsize",
        "48M",
        "-g",
        "120",
        "-flags",
        "+cgop",
        "-pix_fmt",
        "yuv420p",
        "-movflags",
        "+faststart",
    ];
    let to = plan.folder.join(format!("{}-x.mp4", plan.name()));
    ffmpeg(&[&from[..], &small, &COLOURS].concat(), &to)?;
    println!("{} and {}", whole.display(), to.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The camera moves without a jump, starts and ends as planned, and never
    /// comes too close to the ground for the map of the surface.
    #[test]
    fn shots_are_smooth() {
        for (name, shot) in Shot::ALL {
            let dt = 1.0 / RATE as f64;
            let frames = (shot.seconds() / dt) as usize;
            assert!((8.0..=15.0).contains(&shot.seconds()), "{name}");
            let poses: Vec<[DVec3; 3]> = (0..=frames)
                .map(|k| {
                    let s = shot.at(k as f64 * dt);
                    let high = s.cam.eye.length() - SUN_RADIUS;
                    assert!(high > 30.0, "{name}: {high} Mm at {k}");
                    assert!((0.5..=1.0).contains(&s.exposure), "{name}");
                    let v = s.cam.view((1920, 1080));
                    // How high, on a scale on which a flight is even.
                    let at = s.cam.eye.normalize() * high.ln();
                    [at, v.right, v.up]
                })
                .collect();
            for (k, three) in poses.windows(3).enumerate() {
                for i in 0..3 {
                    let bump = (three[0][i] - 2.0 * three[1][i] + three[2][i]).length();
                    assert!(bump < 2.5e-3, "{name}: {i} jumps by {bump} at {k}");
                }
            }
        }
    }

    #[test]
    fn a_plan_is_read_and_checked() {
        assert!(Plan::new("nothing").is_none());
        let mut p = Plan::new("eruption").expect("a shot");
        for ok in [
            "folder=x",
            "lines=1080",
            "samples=8",
            "gas=1",
            "map=4096",
            "for=60",
        ] {
            assert!(p.set(ok).is_some(), "{ok}");
        }
        assert_eq!((p.lines, p.samples, p.pieces()), (1080, 8, 15));
        for bad in ["lines=1000", "samples=0", "gas=2", "map=3", "x=1", "lines"] {
            assert!(p.set(bad).is_none(), "{bad}");
        }
    }
}
