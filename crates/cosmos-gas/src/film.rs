//! Pictures and films without a window: every picture is worked out for its own moment,
//! however long that takes.

use crate::card::Card;
use crate::draw::{Draw, Eye, Style};
use crate::gas::{Gas, Law};
use crate::throw::Throw;
use std::io::Write;
use std::process::{Child, Command, Stdio};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Rounds between two sorts.
const EACH: u32 = 16;

/// A star on its way, and its picture.
pub struct Stage {
    pub throw: Throw,
    pub gas: Gas,
    pub draw: Draw,
    pub law: Law,
    /// The star's own weight counts until then.
    pub weightless: f64,
    easel: Easel,
}

/// A picture without a window, and a way to read it.
pub struct Easel {
    size: (u32, u32),
    to: wgpu::Texture,
    copy: wgpu::Buffer,
}

impl Easel {
    pub const FORMAT: wgpu::TextureFormat = FORMAT;

    pub fn new(card: &Card, size: (u32, u32)) -> Self {
        let to = card.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("film"),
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
        let row = (size.0 * 4).next_multiple_of(256);
        let copy = card.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("film"),
            size: u64::from(row * size.1),
            usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { size, to, copy }
    }

    /// Rows of red, green, blue and 255 of what `draw` puts into the picture.
    pub fn paint(
        &self,
        card: &Card,
        draw: impl FnOnce(&mut wgpu::CommandEncoder, &wgpu::TextureView),
    ) -> Vec<u8> {
        let mut encoder = card.device.create_command_encoder(&Default::default());
        draw(&mut encoder, &self.to.create_view(&Default::default()));
        let row = (self.size.0 * 4).next_multiple_of(256);
        encoder.copy_texture_to_buffer(
            self.to.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.copy,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            self.to.size(),
        );
        card.queue.submit([encoder.finish()]);
        let all = card.read(&[&self.copy]);
        all[0]
            .chunks(row as usize)
            .flat_map(|r| &r[..self.size.0 as usize * 4])
            .copied()
            .collect()
    }
}

impl Stage {
    pub fn new(card: &Card, throw: Throw, pieces: usize, law: Law, size: (u32, u32)) -> Self {
        let calm = throw.calm(card, pieces);
        let gas = Gas::new(card, &throw.placed(&calm), law);
        Self {
            throw,
            gas,
            draw: Draw::new(card, FORMAT),
            law,
            weightless: throw.weightless(),
            easel: Easel::new(card, size),
        }
    }

    /// On to a moment. The gas stops a little after it. Returns the rounds.
    pub fn go(&mut self, card: &Card, time: f64) -> u32 {
        // First to the moment from which its weight no longer counts, and not beyond it
        // without a stop: else the star would fall apart before it is torn.
        if time > self.weightless && self.gas.law.pull > 0.0 {
            let rounds = self.on(card, self.weightless);
            let law = Law {
                pull: 0.0,
                ..self.law
            };
            self.gas.set(&card.queue, law);
            return rounds + self.on(card, time);
        }
        self.on(card, time)
    }

    fn on(&self, card: &Card, time: f64) -> u32 {
        let clock = |own: &Self| {
            let all: Vec<u32> = bytemuck::pod_collect_to_vec(&card.read(&[&own.gas.clock])[0]);
            own.gas.time(all[0])
        };
        let mut rounds = 0;
        while clock(self) < time {
            let mut encoder = card.device.create_command_encoder(&Default::default());
            self.gas.boxes(&mut encoder);
            self.gas.sort(&mut encoder);
            for _ in 0..4 {
                let mut pass = encoder.begin_compute_pass(&Default::default());
                self.gas.rounds(&mut pass, EACH / 4);
            }
            card.queue.submit([encoder.finish()]);
            rounds += EACH;
        }
        rounds
    }

    /// The picture at a moment, in rows of red, green, blue and 255.
    pub fn picture(&mut self, card: &Card, time: f64, eye: &Eye, style: &Style) -> Vec<u8> {
        let size = self.easel.size;
        self.easel.paint(card, |encoder, view| {
            self.draw.picture(
                card,
                encoder,
                &self.gas,
                self.throw.entropy(),
                self.throw.hole,
                self.throw.mass(),
                time,
                eye,
                style,
                view,
                size,
            );
        })
    }
}

/// A smooth curve that never turns back, through points (Fritsch and Carlson 1980).
pub fn curve(all: &[(f64, f64)], x: f64) -> f64 {
    let n = all.len();
    let slope = |k: usize| (all[k + 1].1 - all[k].1) / (all[k + 1].0 - all[k].0);
    let at = |k: usize| {
        if k == 0 || k == n - 1 {
            return slope(k.min(n - 2));
        }
        let (a, b) = (slope(k - 1), slope(k));
        if a * b <= 0.0 {
            0.0
        } else {
            2.0 * a * b / (a + b)
        }
    };
    let k = (0..n - 2).find(|k| x < all[k + 1].0).unwrap_or(n - 2);
    let h = all[k + 1].0 - all[k].0;
    let t = ((x - all[k].0) / h).clamp(0.0, 1.0);
    let (t2, t3) = (t * t, t * t * t);
    all[k].1 * (2.0 * t3 - 3.0 * t2 + 1.0)
        + h * at(k) * (t3 - 2.0 * t2 + t)
        + all[k + 1].1 * (3.0 * t2 - 2.0 * t3)
        + h * at(k + 1) * (t3 - t2)
}

/// Rows of pixels as a PNG.
pub fn save(path: &str, size: (u32, u32), pixels: &[u8]) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| format!("{path}: {e}"))?;
    let mut png = png::Encoder::new(std::io::BufWriter::new(file), size.0, size.1);
    png.set_color(png::ColorType::Rgba);
    png.write_header()
        .and_then(|mut w| w.write_image_data(pixels))
        .map_err(|e| e.to_string())
}

/// A film that ffmpeg writes: H.264, 60 pictures a second, no sound.
pub struct Film(Child);

impl Film {
    pub fn new(path: &str, size: (u32, u32), quality: u32) -> Result<Self, String> {
        let from = format!("{}x{}", size.0, size.1);
        let own = Command::new("ffmpeg")
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
            ])
            .args(["-s", &from, "-r", "60", "-i", "-"])
            .args([
                "-c:v",
                "libx264",
                "-preset",
                "slow",
                "-crf",
                &quality.to_string(),
            ])
            .args(["-vf", "scale=out_color_matrix=bt709:out_range=tv"])
            .args(["-colorspace", "bt709", "-color_primaries", "bt709"])
            .args(["-color_trc", "bt709", "-pix_fmt", "yuv420p"])
            .args(["-movflags", "+faststart", path])
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| format!("ffmpeg: {e}"))?;
        Ok(Self(own))
    }

    pub fn add(&mut self, pixels: &[u8]) -> Result<(), String> {
        let to = self.0.stdin.as_mut().expect("it was asked for");
        to.write_all(pixels).map_err(|e| format!("ffmpeg: {e}"))
    }

    pub fn end(mut self) -> Result<(), String> {
        drop(self.0.stdin.take());
        let how = self.0.wait().map_err(|e| e.to_string())?;
        how.success().then_some(()).ok_or("ffmpeg failed".into())
    }
}
