//! Sustained 1080p benchmark and frame capture.
//!
//! Each scenario runs a warm-up, then records every frame's wall time,
//! physics steps and (sampled, non-blocking) GPU physics and render time.
//! The camera orbits slowly so the measurement includes view changes.

use crate::Args;
use crate::camera::Camera;
use crate::hud::Stats;
use crate::sim::Clock;
use cosmos_gpu::ring::Summary;
use cosmos_reference::comparison::moon_period;
use serde::Serialize;
use std::fmt::Write as _;
use std::path::Path;

/// (name, simulation speed in moon periods per second)
pub const SCENARIOS: [(&str, f64); 2] = [("interactive", 1.0), ("stress", 100.0)];
pub const RUNS: usize = 3;
pub const WARMUP_S: f64 = 5.0;
pub const MEASURE_S: f64 = 20.0;

pub enum Tick {
    Continue,
    Finished,
}

#[derive(Default, Serialize)]
pub struct Segment {
    pub scenario: String,
    pub run: usize,
    pub speed_target: f64,
    pub frames: usize,
    pub seconds: f64,
    pub fps_mean: f64,
    pub frame_ms_p50: f64,
    pub frame_ms_p95: f64,
    pub frame_ms_p99: f64,
    pub frame_ms_max: f64,
    pub physics_steps: u64,
    pub moon_periods_simulated: f64,
    pub moon_periods_per_wall_s: f64,
    pub limited_frames: usize,
    pub physics_ms_per_step_median: Option<f64>,
    pub physics_samples: usize,
    pub render_ms_median: Option<f64>,
    #[serde(skip)]
    frame_ms: Vec<f64>,
    #[serde(skip)]
    physics: Vec<f64>,
    #[serde(skip)]
    render: Vec<f64>,
}

pub struct Recorder {
    seg: usize,
    t: f64,
    measuring: bool,
    current: Segment,
    pub done: Vec<Segment>,
    finished: bool,
}

fn pct(v: &mut [f64], q: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    v[((v.len() as f64 * q).ceil() as usize).clamp(1, v.len()) - 1]
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    (!v.is_empty()).then(|| pct(&mut v, 0.5))
}

impl Recorder {
    pub fn new() -> Self {
        Self {
            seg: 0,
            t: 0.0,
            measuring: false,
            current: Segment::default(),
            done: Vec::new(),
            finished: false,
        }
    }

    pub fn finished(&self) -> bool {
        self.finished
    }

    fn scenario(&self) -> (&'static str, f64, usize) {
        let (name, speed) = SCENARIOS[self.seg / RUNS];
        (name, speed, self.seg % RUNS + 1)
    }

    /// Advance the script by one frame of `dt` seconds.
    pub fn tick(&mut self, dt: f64, clock: &mut Clock, cam: &mut Camera) -> Tick {
        if self.finished {
            return Tick::Finished;
        }
        let (name, speed, run) = self.scenario();
        clock.paused = false;
        clock.speed = speed;
        cam.goal.yaw += (0.15 * dt) as f32;
        self.t += dt;
        if !self.measuring && self.t >= WARMUP_S {
            self.measuring = true;
            self.t = 0.0;
            self.current = Segment {
                scenario: name.into(),
                run,
                speed_target: speed,
                ..Default::default()
            };
            self.current.moon_periods_simulated = -clock.moon_periods_elapsed();
        } else if self.measuring && self.t >= MEASURE_S {
            let mut s = std::mem::take(&mut self.current);
            s.seconds = self.t;
            s.moon_periods_simulated += clock.moon_periods_elapsed();
            s.frames = s.frame_ms.len();
            s.fps_mean = s.frames as f64 / s.seconds;
            s.frame_ms_p50 = pct(&mut s.frame_ms, 0.5);
            s.frame_ms_p95 = pct(&mut s.frame_ms, 0.95);
            s.frame_ms_p99 = pct(&mut s.frame_ms, 0.99);
            s.frame_ms_max = s.frame_ms.iter().copied().fold(0.0, f64::max);
            s.moon_periods_per_wall_s = s.moon_periods_simulated / s.seconds;
            s.physics_samples = s.physics.len();
            s.physics_ms_per_step_median = median(std::mem::take(&mut s.physics));
            s.render_ms_median = median(std::mem::take(&mut s.render));
            eprintln!(
                "{} run {}: {:.1} fps, p95 {:.2} ms, p99 {:.2} ms",
                s.scenario, s.run, s.fps_mean, s.frame_ms_p95, s.frame_ms_p99
            );
            self.done.push(s);
            self.seg += 1;
            self.measuring = false;
            self.t = 0.0;
            if self.seg >= SCENARIOS.len() * RUNS {
                self.finished = true;
                return Tick::Finished;
            }
        }
        Tick::Continue
    }

    pub fn frame(&mut self, dt: f64, steps: u64, render_ms: Option<f64>, limited: bool) {
        if !self.measuring {
            return;
        }
        let s = &mut self.current;
        s.frame_ms.push(dt * 1e3);
        s.physics_steps += steps;
        if limited {
            s.limited_frames += 1;
        }
        if let Some(r) = render_ms {
            s.render.push(r);
        }
    }

    pub fn physics_sample(&mut self, ms_per_step: f64) {
        if self.measuring {
            self.current.physics.push(ms_per_step);
        }
    }

    pub fn write(&self, args: &Args, st: &Stats, adapter: &str, clock: &Clock, sum: &Summary) {
        #[derive(Serialize)]
        struct Out<'a> {
            schema: &'a str,
            git_commit: String,
            git_dirty: bool,
            adapter: &'a str,
            surface: (u32, u32),
            present_mode: &'a str,
            tracers: usize,
            steps_per_inner_orbit: f64,
            dt: f64,
            moon_period: f64,
            warmup_s: f64,
            measure_s: f64,
            hud_visible: bool,
            segments: &'a [Segment],
            final_newton_failures: u64,
            final_non_finite: u64,
            final_encounter_tracers: u64,
            notes: Vec<&'a str>,
        }
        let (git_commit, git_dirty) = crate::sim::built_from();
        let out = Out {
            schema: "cosmos-viewer/phase2a-bench/v1",
            git_commit,
            git_dirty,
            adapter,
            surface: st.surface,
            present_mode: &st.present_mode,
            tracers: clock.n,
            steps_per_inner_orbit: crate::sim::STEPS_PER_INNER_ORBIT,
            dt: clock.dt(),
            moon_period: moon_period(),
            warmup_s: WARMUP_S,
            measure_s: MEASURE_S,
            hud_visible: true,
            segments: &self.done,
            final_newton_failures: sum.newton_failures,
            final_non_finite: sum.non_finite_tracers,
            final_encounter_tracers: sum.encounter_tracers,
            notes: vec![
                "Frame time is host wall time between successive redraws (includes physics dispatch, rendering, HUD and present).",
                "Present mode AutoNoVsync, so frame time measures capacity rather than the display refresh.",
                "GPU physics and render times are sampled without blocking (CubeCL timestamp windows; wgpu pass timestamps).",
                "Diagnostics are reduced on the GPU and read back as 32 bytes once per second; that read is included in frame times.",
                "Camera orbits at 0.15 rad/s throughout.",
            ],
        };
        let path = &args.bench_out;
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).expect("mkdir");
        }
        std::fs::write(
            path,
            serde_json::to_string_pretty(&out).expect("json") + "\n",
        )
        .expect("write");
        let md = path.with_extension("md");
        let mut o = String::new();
        let _ = writeln!(
            o,
            "# Phase 2A ring viewer benchmark\n\ncommit `{}`{} · {} · surface {}×{} · {} · {} tracers · HUD visible\n",
            out.git_commit,
            if out.git_dirty { " (dirty)" } else { "" },
            adapter,
            st.surface.0,
            st.surface.1,
            st.present_mode,
            clock.n
        );
        let _ = writeln!(
            o,
            "| Scenario | Run | Speed target (periods/s) | Achieved | FPS | p50 ms | p95 ms | p99 ms | Max ms | Steps | GPU physics ms/step | GPU render ms | Limited frames |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"
        );
        for s in &self.done {
            let _ = writeln!(
                o,
                "| {} | {} | {} | {:.2} | {:.0} | {:.2} | {:.2} | {:.2} | {:.2} | {} | {} | {} | {} |",
                s.scenario,
                s.run,
                s.speed_target,
                s.moon_periods_per_wall_s,
                s.fps_mean,
                s.frame_ms_p50,
                s.frame_ms_p95,
                s.frame_ms_p99,
                s.frame_ms_max,
                s.physics_steps,
                s.physics_ms_per_step_median
                    .map(|v| format!("{v:.4}"))
                    .unwrap_or("–".into()),
                s.render_ms_median
                    .map(|v| format!("{v:.3}"))
                    .unwrap_or("–".into()),
                s.limited_frames
            );
        }
        let _ = writeln!(
            o,
            "\nAfter the benchmark: {} Newton failures, {} non-finite tracers, {} tracers flagged for encounters.\n",
            sum.newton_failures, sum.non_finite_tracers, sum.encounter_tracers
        );
        for n in &out.notes {
            let _ = writeln!(o, "- {n}");
        }
        std::fs::write(&md, o).expect("write md");
        eprintln!("wrote {} and {}", path.display(), md.display());
    }
}

pub struct Capture {
    pub buffer: wgpu::Buffer,
    pub width: u32,
    pub height: u32,
    pub row: u32,
}

/// `--no-panels`: pictures of a place without panels, words and names.
static PANELS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn hide_panels() {
    PANELS.store(false, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(test)]
pub fn show_panels() {
    PANELS.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// What of the panels is painted: all of it, unless they are hidden.
pub fn panels<T>(shapes: Vec<T>) -> Vec<T> {
    match PANELS.load(std::sync::atomic::Ordering::Relaxed) {
        true => shapes,
        false => vec![],
    }
}

/// Copy a picture, such as the presented frame (scene + HUD), into a mappable
/// buffer.
pub fn encode_capture(
    device: &wgpu::Device,
    enc: &mut wgpu::CommandEncoder,
    tex: &wgpu::Texture,
) -> Capture {
    let (width, height) = (tex.width(), tex.height());
    let pixel = tex.format().block_copy_size(None).expect("a plain format");
    let row = (width * pixel).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("capture"),
        size: (row * height) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    enc.copy_texture_to_buffer(
        tex.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    Capture {
        buffer,
        width,
        height,
        row,
    }
}

pub fn save_capture(device: &wgpu::Device, c: Capture, path: &Path, format: wgpu::TextureFormat) {
    let slice = c.buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("map capture"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let data = slice.get_mapped_range().expect("mapped");
    let bgra = matches!(
        format,
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
    );
    let mut rgba = Vec::with_capacity((c.width * c.height * 4) as usize);
    for y in 0..c.height {
        let s = (y * c.row) as usize;
        for px in data[s..s + (c.width * 4) as usize].as_chunks::<4>().0 {
            if bgra {
                rgba.extend_from_slice(&[px[2], px[1], px[0], 255]);
            } else {
                rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
        }
    }
    let file = std::fs::File::create(path).expect("create png");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), c.width, c.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    // Films of tests have more than a thousand of them.
    #[cfg(test)]
    enc.set_compression(png::Compression::Fast);
    enc.write_header()
        .expect("png header")
        .write_image_data(&rgba)
        .expect("png data");
}
