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

/// What `--record` and its companions ask for.
#[derive(Clone, Debug)]
pub struct Plan {
    pub file: PathBuf,
    pub seconds: f64,
    /// Camera path, in time order: (second, [yaw, pitch, distance, follow]).
    /// It looks at `follow` times the moon's position: 0 is the planet.
    pub views: Vec<(f64, [f32; 4])>,
    pub hud: bool,
    /// Almost without loss and with all colours, to be converted afterwards:
    /// about 2.5 GB a minute.
    pub master: bool,
    /// Throws of the moon from where it is: (second, outward, forward), as
    /// fractions of its circular speed.
    pub throws: Vec<(f64, f64, f64)>,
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
        let writer = std::thread::spawn(move || {
            for (picture, repeat) in pictures {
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

    /// The camera now, eased between the plan's views.
    pub fn view(&self) -> Option<[f32; 4]> {
        let (views, now) = (&self.plan.views, self.seconds());
        let next = views.partition_point(|v| v.0 <= now);
        let (Some(b), Some(a)) = (views.get(next), views.get(next.wrapping_sub(1))) else {
            return views.get(next).or(views.last()).map(|v| v.1);
        };
        let x = ((now - a.0) / (b.0 - a.0)) as f32;
        let ease = x * x * (3.0 - 2.0 * x);
        Some(std::array::from_fn(|i| a.1[i] + (b.1[i] - a.1[i]) * ease))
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
        Duration::from_secs_f64(wait(self.due, self.seconds()))
    }

    /// Copy the finished picture if the video needs a new frame by now.
    pub fn capture(
        &mut self,
        device: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        picture: &wgpu::Texture,
    ) -> bool {
        let due = (self.seconds().min(self.plan.seconds) * FPS as f64) as u64;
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
            "recorded {} ({} video frames from {} pictures, over 0.1 s: {:.1?})",
            self.plan.file.display(),
            self.due,
            self.pictures,
            self.slow
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
