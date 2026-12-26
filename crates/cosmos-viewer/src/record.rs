//! Records the live window to a video file through `ffmpeg` (`--record`), using
//! the NVIDIA hardware encoder so that the CPU does not hold the viewer back.
//!
//! The clock stays the wall clock: every video frame is the newest picture the
//! viewer had presented by then, and a slow frame is repeated. The video
//! therefore shows the speed the viewer really ran at, nothing smoother.

use crate::bench::{Capture, encode_capture};
use std::collections::VecDeque;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread::JoinHandle;
use std::time::Duration;

const FPS: u64 = 60;

/// Seconds to wait before the picture after video frame `due`, `seconds` into
/// the video, so that it is drawn a quarter of a frame after it is asked for.
fn wait(due: u64, seconds: f64) -> f64 {
    ((due as f64 + 1.25) / FPS as f64 - seconds).max(0.0)
}

/// How the picture of a recording differs from the usual one
/// (`--record-look KEY=VALUE`). `None` is as usual.
#[derive(Clone, Debug, Default)]
pub struct Look {
    pub exposure: Option<f32>,
    pub brightness: Option<f32>,
    pub sprite: Option<f32>,
    /// Field of view, in degrees up.
    pub lens: Option<f32>,
    /// Sunlight, stars and surfaces turned by so many degrees, as they turn with
    /// the view that follows a moon.
    pub sun: Option<f32>,
    /// Without the line of the moon's orbit, and the flash of a collision.
    pub no_orbit: bool,
    pub no_flash: bool,
}

impl Look {
    pub const USAGE: &str = "--record-look exposure=X, brightness=X, sprite=PIXELS, \
                             lens=DEGREES, sun=DEGREES, orbit=0 or flash=0";

    pub fn set(&mut self, text: &str) -> Option<()> {
        let (key, value) = text.split_once('=')?;
        let x = value.parse::<f32>().ok().filter(|x| x.is_finite())?;
        match key {
            "exposure" => self.exposure = Some(x),
            "brightness" => self.brightness = Some(x),
            "sprite" => self.sprite = Some(x),
            "lens" => self.lens = Some(x),
            "sun" => self.sun = Some(x),
            "orbit" => self.no_orbit = x == 0.0,
            "flash" => self.no_flash = x == 0.0,
            // The blue ring of a collision, which is no more. Old commands still run.
            "shock" => {}
            _ => return None,
        }
        Some(())
    }
}

/// `at` on a curve through `keys`, which are in order of time: no jump in speed, no
/// overshoot (Fritsch and Carlson), and at rest at both ends.
pub fn through(keys: &[(f64, f64)], at: f64) -> Option<f64> {
    let next = keys.partition_point(|k| k.0 <= at);
    let (Some(&b), Some(k)) = (keys.get(next), next.checked_sub(1)) else {
        return keys.get(next).or(keys.last()).map(|k| k.1);
    };
    let a = keys[k];
    let rise = |i: usize| (keys[i + 1].1 - keys[i].1) / (keys[i + 1].0 - keys[i].0);
    let slope = |i: usize| {
        if i == 0 || i + 1 == keys.len() {
            return 0.0;
        }
        let (d, e) = (rise(i - 1), rise(i));
        if d * e <= 0.0 {
            0.0
        } else {
            2.0 * d * e / (d + e)
        }
    };
    let long = b.0 - a.0;
    let u = (at - a.0) / long;
    let (u2, u3) = (u * u, u * u * u);
    Some(
        (2.0 * u3 - 3.0 * u2 + 1.0) * a.1
            + (u3 - 2.0 * u2 + u) * long * slope(k)
            + (3.0 * u2 - 2.0 * u3) * b.1
            + (u3 - u2) * long * slope(next),
    )
}

/// What `--record` and its companions ask for.
#[derive(Clone, Debug)]
pub struct Plan {
    pub file: PathBuf,
    pub seconds: f64,
    /// Camera path, in time order: (second, [yaw, pitch, distance, follow, side,
    /// up]). It looks at `follow` times the moon's position, 0 being the planet, and
    /// past that by shares of the distance to the side and up.
    pub views: Vec<(f64, [f32; 6])>,
    /// (second, speed), in the unit of `--speed`, gliding in between.
    pub speeds: Vec<(f64, f64)>,
    /// Every picture is a sixtieth of a second after the one before, however long it
    /// took to draw. The video is then rendered, not live.
    pub rendered: bool,
    /// So many pictures for each frame of a rendered video, put together as an open
    /// shutter does.
    pub shutter: u64,
    /// The window is never shown, so that nobody at the computer is disturbed. For a
    /// rendered video.
    pub hidden: bool,
    pub look: Look,
    pub hud: bool,
    /// Almost without loss and with all colours, to be converted afterwards:
    /// about 2.5 GB a minute.
    pub master: bool,
    /// Throws of the moon from where it is: (second, outward, forward), as
    /// fractions of its circular speed.
    pub throws: Vec<(f64, f64, f64)>,
}

/// Puts so many pictures together into one, in linear light.
struct Shutter {
    each: u64,
    sum: Vec<u32>,
    count: u64,
    /// Light of a value, up to [`u16::MAX`], and 256 times the value of a light.
    light: Vec<u32>,
    value: Vec<u16>,
    die: u32,
}

impl Shutter {
    fn new(each: u64) -> Self {
        const MOST: f64 = u16::MAX as f64;
        let light = |v: u32| ((v as f64 / 255.0).powf(2.2) * MOST).round() as u32;
        let value = |l: u32| ((l as f64 / MOST).powf(1.0 / 2.2) * 65280.0).round() as u16;
        Self {
            each,
            sum: Vec::new(),
            count: 0,
            light: (0..256).map(light).collect(),
            value: (0..=u16::MAX as u32).map(value).collect(),
            die: 0x9E37_79B9,
        }
    }

    /// The frame that this picture completes.
    fn add(&mut self, mut picture: Vec<u8>) -> Option<Vec<u8>> {
        if self.each == 1 {
            return Some(picture);
        }
        self.sum.resize(picture.len(), 0);
        for (sum, v) in self.sum.iter_mut().zip(&picture) {
            *sum += self.light[*v as usize];
        }
        self.count += 1;
        if self.count < self.each {
            return None;
        }
        for (sum, v) in self.sum.iter_mut().zip(&mut picture) {
            // A die decides about what is between two values: no bands.
            self.die ^= self.die << 13;
            self.die ^= self.die >> 17;
            self.die ^= self.die << 5;
            let fine = self.value[(*sum / self.each as u32) as usize] as u32;
            *v = ((fine + (self.die >> 24)) >> 8) as u8;
            *sum = 0;
        }
        self.count = 0;
        Some(picture)
    }
}

struct Shot {
    capture: Capture,
    ready: Arc<AtomicBool>,
    /// How many video frames this picture fills.
    repeat: u64,
}

pub struct Recorder {
    plan: Plan,
    /// `None` until the first tick, so that starting ffmpeg is not recorded.
    elapsed: Option<f64>,
    /// Video frames asked for so far.
    due: u64,
    /// Pictures shown for over 0.1 s: (second, video frames filled).
    slow: Vec<(f64, u64)>,
    pictures: u64,
    shots: VecDeque<Shot>,
    frames: Option<SyncSender<(Vec<u8>, u64)>>,
    writer: Option<JoinHandle<std::io::Result<()>>>,
    ffmpeg: Child,
}

impl Recorder {
    pub fn new(plan: Plan, size: (u32, u32), format: wgpu::TextureFormat) -> std::io::Result<Self> {
        let pixels = match format {
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => "bgra",
            _ => "rgba",
        };
        // Where fine grain fills the picture, as in the ring patch, the usual
        // settings run out of bits and colours fade.
        let quality = if plan.master {
            "-vf scale=out_color_matrix=bt709:out_range=tv -rc constqp -qp 12 -pix_fmt yuv444p \
             -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv"
        } else {
            "-rc vbr -cq 16 -b:v 0 -pix_fmt yuv420p"
        };
        let mut ffmpeg = Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-f", "rawvideo"])
            .args(["-pixel_format", pixels])
            .args(["-video_size", &format!("{}x{}", size.0, size.1)])
            .args(["-framerate", &FPS.to_string(), "-i", "-"])
            .args(["-c:v", "h264_nvenc", "-preset", "p4"])
            .args(quality.split_whitespace())
            .args(["-movflags", "+faststart"])
            .arg(&plan.file)
            .stdin(Stdio::piped())
            .spawn()?;
        let mut pipe = ffmpeg.stdin.take().expect("piped stdin");
        // Bounded, so a slow encoder holds memory to about 60 pictures.
        let (frames, pictures) = sync_channel::<(Vec<u8>, u64)>(60);
        let mut shutter = Shutter::new(plan.shutter);
        let writer = std::thread::spawn(move || {
            for (picture, repeat) in pictures {
                let Some(picture) = shutter.add(picture) else {
                    continue;
                };
                for _ in 0..repeat {
                    pipe.write_all(&picture)?;
                }
            }
            Ok(())
        });
        Ok(Self {
            plan,
            elapsed: None,
            due: 0,
            slow: Vec::new(),
            pictures: 0,
            shots: VecDeque::new(),
            frames: Some(frames),
            writer: Some(writer),
            ffmpeg,
        })
    }

    /// The camera now, gliding through the plan's views.
    pub fn view(&self) -> Option<[f32; 6]> {
        let one = |i: usize| {
            let far = i == 2;
            let keys = self.plan.views.iter().map(|(t, v)| {
                let x = v[i] as f64;
                (*t, if far { x.ln() } else { x })
            });
            let x = through(&keys.collect::<Vec<_>>(), self.seconds())?;
            Some(if far { x.exp() } else { x } as f32)
        };
        let all: Option<Vec<f32>> = (0..6).map(one).collect();
        all?.try_into().ok()
    }

    /// How fast time runs now, if the plan says so.
    pub fn speed(&self) -> Option<f64> {
        let keys = self.plan.speeds.iter().map(|(t, v)| (*t, v.ln()));
        through(&keys.collect::<Vec<_>>(), self.seconds()).map(f64::exp)
    }

    /// Seconds since the last frame, of which `real` have passed.
    pub fn since_last(&self, real: f64) -> f64 {
        if self.plan.rendered {
            1.0 / (FPS * self.plan.shutter) as f64
        } else {
            real
        }
    }

    /// Advance the recording's clock. Returns a throw that is now due.
    pub fn tick(&mut self, real_dt: f64) -> Option<(f64, f64)> {
        let now = self.elapsed.map_or(0.0, |t| t + real_dt);
        self.elapsed = Some(now);
        let k = self.plan.throws.iter().position(|t| t.0 <= now)?;
        let (_, outward, forward) = self.plan.throws.remove(k);
        Some((outward, forward))
    }

    /// How long after the last tick the next frame has to start to be in the
    /// video exactly once, even if it is a little late.
    pub fn until_next(&self) -> Duration {
        match self.plan.rendered {
            true => Duration::ZERO,
            false => Duration::from_secs_f64(wait(self.due, self.seconds())),
        }
    }

    /// Copy the finished picture if the video needs a new frame by now.
    pub fn capture(
        &mut self,
        device: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        picture: &wgpu::Texture,
    ) -> bool {
        let due = match self.plan.rendered {
            true => self.due + 1,
            false => (self.seconds().min(self.plan.seconds) * FPS as f64) as u64,
        };
        let repeat = due - self.due;
        if repeat == 0 {
            return false;
        }
        self.due = due;
        if repeat > FPS / 10 {
            self.slow.push((self.seconds(), repeat));
        }
        self.pictures += 1;
        self.shots.push_back(Shot {
            capture: encode_capture(device, enc, picture),
            ready: Arc::default(),
            repeat,
        });
        true
    }

    /// After the submission that holds the copy: ask for it back.
    pub fn after_submit(&mut self) {
        let shot = self.shots.back().expect("a picture was captured");
        let ready = shot.ready.clone();
        shot.capture
            .buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |r| {
                r.expect("map picture");
                ready.store(true, Ordering::Release);
            });
    }

    /// Hand pictures that have arrived to the encoder.
    pub fn collect(&mut self) -> std::io::Result<()> {
        while let Some(s) = self.shots.front()
            && s.ready.load(Ordering::Acquire)
        {
            let s = self.shots.pop_front().expect("front exists");
            let c = &s.capture;
            let data = c.buffer.slice(..).get_mapped_range().expect("mapped");
            let line = (c.width * 4) as usize;
            let mut picture = Vec::with_capacity(line * c.height as usize);
            for row in data.chunks(c.row as usize) {
                picture.extend_from_slice(&row[..line]);
            }
            let sent = self
                .frames
                .as_ref()
                .is_some_and(|f| f.send((picture, s.repeat)).is_ok());
            if !sent {
                return Err(std::io::Error::other("ffmpeg stopped early"));
            }
        }
        Ok(())
    }

    pub fn look(&self) -> &Look {
        &self.plan.look
    }

    fn seconds(&self) -> f64 {
        self.elapsed.unwrap_or(0.0)
    }

    pub fn done(&self) -> bool {
        self.seconds() >= self.plan.seconds
    }

    /// Wait for the last pictures and close the file.
    pub fn finish(&mut self, device: &wgpu::Device) -> std::io::Result<String> {
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(std::io::Error::other)?;
        self.collect()?;
        self.frames = None;
        if let Some(w) = self.writer.take() {
            w.join().expect("video writer")?;
        }
        let status = self.ffmpeg.wait()?;
        if !status.success() {
            return Err(std::io::Error::other(format!("ffmpeg: {status}")));
        }
        Ok(format!(
            "{} {} ({} video frames from {} pictures, over 0.1 s: {:.1?})",
            if self.plan.rendered {
                "rendered"
            } else {
                "recorded live"
            },
            self.plan.file.display(),
            self.due / self.plan.shutter,
            self.pictures,
            self.slow
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shutter_adds_light() {
        let mut one = Shutter::new(1);
        assert_eq!(one.add(vec![7, 200]), Some(vec![7, 200]));
        let mut two = Shutter::new(2);
        for _ in 0..2 {
            assert_eq!(two.add(vec![90, 255, 0]), None);
            // Half the light of white is 186, not 128.
            assert_eq!(two.add(vec![90, 0, 0]), Some(vec![90, 186, 0]));
        }
    }

    #[test]
    fn a_path_goes_through_its_keys_and_no_farther() {
        let keys = [(0.0, 1.0), (2.0, 3.0), (3.0, 3.5), (5.0, 0.0)];
        assert_eq!(through(&[], 1.0), None);
        for (t, x) in keys {
            assert!((through(&keys, t).unwrap() - x).abs() < 1e-12);
        }
        assert_eq!(through(&keys, -1.0), Some(1.0));
        assert_eq!(through(&keys, 9.0), Some(0.0));
        let all = (0..500).map(|k| through(&keys, k as f64 * 0.01).unwrap());
        let all: Vec<f64> = all.collect();
        assert!(all.iter().all(|x| (0.0..=3.5).contains(x)));
        // No jump in speed: the change from one frame to the next changes little.
        let bends = all.windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs());
        assert!(bends.fold(0.0, f64::max) < 1e-3);
    }

    /// A viewer that waits as asked is in the video once per frame, although it
    /// is never quite on time.
    #[test]
    fn every_picture_is_in_the_video_once() {
        let (mut due, mut now) = (0, 0.0);
        for k in 0..1000 {
            let late = [0.0, 0.7, 0.1, 0.4][k % 4] / FPS as f64;
            now += wait(due, now) + late;
            let next = (now * FPS as f64) as u64;
            assert_eq!(next - due, 1, "picture {k}");
            due = next;
        }
    }
}
