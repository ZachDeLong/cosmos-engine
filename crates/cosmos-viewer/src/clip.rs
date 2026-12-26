//! Saves the last seconds of a run as a video in the player's Videos folder.
//!
//! Nothing is captured while playing. The run goes back in its own record, as
//! the timeline does (ADR-041), and what was on screen is drawn again, at an
//! even 60 pictures a second and in the video's own size, whatever the window
//! is doing. Then the run returns to where it was, with the same bits. A player
//! who has gone back on the timeline gets the seconds from there on instead, as
//! they would play, slow motion included.
//!
//! The pictures go to Windows' encoder on another thread ([`crate::mp4`]). The
//! file is written when it is whole, so nothing is left behind if the player
//! stops it or closes the program.

use crate::Gfx;
use crate::camera::{Camera, Pose};
use crate::hud::{self, ACCENT, WARN};
use crate::mp4::{self, FPS, Mp4};
use crate::render::Renderer;
use crate::sim::Clock;
use crate::slow::Slow;
use cosmos_core::replay::Event;
use cosmos_core::session::Mode;
use cosmos_gpu::GpuContext;
use cosmos_reference::comparison::moon_period;
use egui::{Color32, RichText};
use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use winit::event::{ElementState, WindowEvent};
use winit::keyboard::{Key, NamedKey};

const SIZE: (u32, u32) = (1920, 1080);
/// The longest clip.
pub const SECONDS: f64 = 15.0;
/// Shorter than this there is nothing to see.
const LEAST: f64 = 0.5;
/// Bits a second. The longest clip then stays under the 20 MB that Discord takes
/// from everyone.
const BITS: u32 = 9_700_000;
const NAME: &str = "Cosmos Engine clip.mp4";
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// How egui wants to read a picture.
const UNDECODED: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Pictures on their way from the GPU to the encoder.
const UNDER_WAY: usize = 6;
/// How long to work on a clip before the window gets a turn.
const WORK: Duration = Duration::from_millis(40);
/// How many seconds the message about it stays.
const NOTE: f32 = 15.0;

/// One moment that was on screen.
#[derive(Clone, Copy, Debug)]
struct Seen {
    /// Seconds of play, not counting pauses.
    time: f64,
    /// How many of the run's events had happened, and the step they led to.
    place: usize,
    tick: u64,
    /// Simulated time shown past that step.
    tau: f64,
    pose: Pose,
    turn: f32,
}

/// What was on screen in the last seconds of play.
#[derive(Default)]
struct History(VecDeque<Seen>);

impl History {
    /// After a frame that took `dt` seconds.
    fn add(&mut self, dt: f64, clock: &Clock, camera: &Camera) {
        let recorded = !matches!(clock.run.mode(), Mode::Unrecorded(_));
        if clock.paused || clock.seeking() || !recorded {
            return;
        }
        let (place, tick) = (clock.run.place(), clock.run.tick());
        let last = self.0.back().copied();
        // The player went back and on from there: the rest is no more.
        if last.is_some_and(|l| place < l.place || tick < l.tick) {
            self.0.clear();
        }
        let time = self.0.back().map_or(0.0, |l| l.time + dt.min(0.25));
        self.0.push_back(Seen {
            time,
            place,
            tick,
            tau: clock.tau(),
            pose: camera.now,
            turn: camera.turn,
        });
        while time - self.0[0].time > SECONDS + 0.5 {
            self.0.pop_front();
        }
    }
}

/// One picture of a clip.
#[derive(Clone, Copy, Debug)]
struct Shot {
    place: usize,
    tick: u64,
    tau: f64,
    /// Where the camera was, and how far it had turned with a moon. `None`: where
    /// it is now, turning with the moon if the view does.
    view: Option<(Pose, f32)>,
}

/// The last [`SECONDS`] of `seen`, evenly spaced in time. Between two frames it
/// shows the state of the last step as much later as it would have been, up to
/// `most` steps.
fn what_was_seen(seen: &VecDeque<Seen>, dt: f64, most: f64) -> Vec<Shot> {
    use std::f32::consts::{PI, TAU};
    let (Some(first), Some(last)) = (seen.front(), seen.back()) else {
        return Vec::new();
    };
    let start = first.time.max(last.time - SECONDS);
    let pictures = ((last.time - start) * FPS as f64).round() as usize;
    let mut k = 0;
    let shot = |i: usize| {
        let time = start + i as f64 / FPS as f64;
        while seen.get(k + 1).is_some_and(|s| s.time <= time) {
            k += 1;
        }
        let a = seen[k];
        let b = *seen.get(k + 1).unwrap_or(&a);
        let part = ((time - a.time) / (b.time - a.time).max(1e-9)).clamp(0.0, 1.0);
        let steps = (b.tick - a.tick) as f64 * dt;
        let tau = a.tau + (steps + b.tau - a.tau).max(0.0) * part;
        // The later frame's step may be over already.
        let (from, tau) = match b.tick > a.tick && tau >= steps {
            true => (b, tau - steps),
            false => (a, tau),
        };
        // The short way round.
        let turn = (b.turn - a.turn + PI).rem_euclid(TAU) - PI;
        let view = (
            a.pose.toward(&b.pose, part as f32),
            a.turn + turn * part as f32,
        );
        Shot {
            place: from.place,
            tick: from.tick,
            tau: tau.min(most * dt),
            view: Some(view),
        }
    };
    (0..pictures).map(shot).collect()
}

/// The seconds from a step on, up to [`SECONDS`], as the record has them. How
/// fast they play may depend on where the moons are then, so each picture is
/// found when the one before it has been drawn.
struct Coming {
    /// Every step the run stops at, and how many events have then happened.
    stops: Vec<(u64, usize)>,
    slow: Slow,
    /// Steps from the first picture to the next one, and pictures so far.
    steps: f64,
    drawn: usize,
}

impl Coming {
    /// From step `tick` on, where `place` of `events` have happened.
    fn new(events: &[Event], place: usize, tick: u64, slow: Slow) -> Self {
        let mut stops = vec![(tick, place)];
        for (k, e) in events.iter().enumerate().skip(place) {
            match e {
                Event::Advance(n) => stops.push((stops[stops.len() - 1].0 + n, k + 1)),
                // The stop comes after what is changed there.
                _ => stops.last_mut().expect("a stop").1 = k + 1,
            }
        }
        Self {
            stops,
            slow,
            steps: 0.0,
            drawn: 0,
        }
    }

    /// Steps to the end of the record.
    fn all(&self) -> f64 {
        (self.stops[self.stops.len() - 1].0 - self.stops[0].0) as f64
    }

    /// How much of it is drawn.
    fn share(&self) -> f64 {
        let pictures = self.drawn as f64 / (SECONDS * FPS as f64);
        pictures.max(self.steps / self.all().max(1.0))
    }

    /// The next picture, if there is one, for a run that shows the last one. It
    /// is a frame later at the speed that `clock` would play at.
    fn after(&mut self, clock: &Clock) -> Option<Shot> {
        let frame = 1.0 / FPS as f64;
        let speed = match self.drawn {
            0 => 0.0,
            _ => (self.slow).speed(clock.sim(), clock.tau(), clock.speed, frame),
        };
        let later = speed * frame * moon_period();
        self.next(later, clock.dt(), clock.most_ahead())
    }

    /// The picture a time `later` than the last one, at most `most` steps past a
    /// step the run stops at.
    fn next(&mut self, later: f64, dt: f64, most: f64) -> Option<Shot> {
        self.steps += later / dt;
        let first = self.stops[0].0;
        // Rounding must not put a stop off by a picture.
        let past = |s: &(u64, usize)| (s.0 - first) as f64 <= self.steps + 1e-6;
        let (tick, place) = self.stops[self.stops.partition_point(past) - 1];
        let there = self.drawn < (SECONDS * FPS as f64) as usize && self.steps <= self.all() + 1e-6;
        self.drawn += there as usize;
        there.then(|| Shot {
            place,
            tick,
            tau: (self.steps - (tick - first) as f64).clamp(0.0, most) * dt,
            view: None,
        })
    }
}

/// The last step to seek to from where the run can still get to when exactly
/// `place` of `events` had happened. A seek also does what was changed at the
/// step it goes to.
fn step_before(events: &[Event], place: usize) -> u64 {
    let (mut tick, mut before) = (0, 0);
    for (k, e) in events.iter().enumerate() {
        if let Event::Advance(n) = e {
            // Everything before number `k` leads to `tick`.
            if k > place {
                return before;
            }
            before = tick;
            tick += n;
        }
    }
    if events.len() > place { before } else { tick }
}

/// Send the run back to where it can still get to when exactly `place` of its events had
/// happened.
fn go_before(clock: &mut Clock, ctx: &GpuContext, place: usize) -> Result<(), String> {
    let events = clock.run.events();
    let from = step_before(events, place);
    let steps = |e: &Event| matches!(e, Event::Advance(_));
    let at_once = events.iter().position(steps).unwrap_or(events.len());
    clock.request_seek(ctx, from)?;
    if place < at_once {
        // Before what was changed at the very start there is no step to seek to.
        clock.wait_at_the_start()?;
    }
    Ok(())
}

/// Turns pictures into a file, on its own thread.
struct Encoder {
    /// `None` once it has them all.
    pictures: Option<Sender<wgpu::Buffer>>,
    /// Buffers to use again.
    used: Receiver<wgpu::Buffer>,
    stopped: Arc<AtomicBool>,
    thread: Option<JoinHandle<Result<PathBuf, String>>>,
    /// What became of the file, once [`Encoder::ended`] says so.
    end: Option<Result<PathBuf, String>>,
}

impl Encoder {
    fn start(folder: PathBuf, row: u32) -> Self {
        let (pictures, take) = channel::<wgpu::Buffer>();
        let (give, used) = channel();
        let stopped = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&stopped);
        let work = move || {
            let mut video = Mp4::new(SIZE, BITS)?;
            let mut nv12 = Vec::new();
            for buffer in take {
                if stop.load(Ordering::Acquire) {
                    break;
                }
                let all = buffer.slice(..).get_mapped_range();
                let all = all.map_err(|e| format!("A picture was lost: {e}"))?;
                mp4::to_nv12(&all, row as usize, SIZE, false, &mut nv12);
                drop(all);
                buffer.unmap();
                let _ = give.send(buffer);
                video.add(&nv12)?;
            }
            if stop.load(Ordering::Acquire) {
                return Err(String::new());
            }
            let file = video.finish()?;
            store(&folder, &file).map_err(|e| not_stored(&folder, &e))
        };
        Self {
            pictures: Some(pictures),
            used,
            stopped,
            thread: Some(std::thread::spawn(work)),
            end: None,
        }
    }

    fn ended(&mut self) -> bool {
        if let Some(t) = self.thread.take_if(|t| t.is_finished()) {
            let end = t.join();
            self.end = Some(end.unwrap_or_else(|_| Err("The encoder failed.".into())));
        }
        self.end.is_some()
    }
}

impl Drop for Encoder {
    /// Its thread uses the graphics driver, which must not end before it. A file
    /// that has all its pictures is still written.
    fn drop(&mut self) {
        if self.pictures.take().is_some() {
            self.stopped.store(true, Ordering::Release);
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Write a clip into `folder`, with a number if there is one already. Never over
/// another file, and never half of one.
fn store(folder: &Path, clip: &[u8]) -> io::Result<PathBuf> {
    store_with(folder, |file| io::Write::write_all(file, clip))
}

fn store_with(
    folder: &Path,
    write: impl FnOnce(&mut std::fs::File) -> io::Result<()>,
) -> io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    let (path, mut file) = loop {
        let path = crate::sim::unused_path(&folder.join(NAME));
        match std::fs::File::create_new(&path) {
            Ok(file) => break (path, file),
            // Someone else was quicker.
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    };
    let done = write(&mut file).and_then(|()| file.sync_all());
    drop(file);
    if let Err(e) = done {
        let _ = std::fs::remove_file(&path);
        return Err(e);
    }
    Ok(path)
}

fn not_stored(folder: &Path, e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::StorageFull => "The disk is full.".into(),
        _ => format!("Cannot write to {}: {e}", folder.display()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// To before the first picture.
    Back,
    Draw,
    /// To where the run was.
    Return,
    /// The run is where it was. The file may not be done yet.
    Finish,
}

/// How the run was when the player asked for the clip.
struct Was {
    tick: u64,
    paused: bool,
    owed: f64,
    limit_reached: Option<u64>,
    slow: Slow,
    /// [`RingSim::draws_finely`] and [`RingSim::may_go_ahead`].
    finely: bool,
    ahead: bool,
}

impl Was {
    fn of(clock: &Clock) -> Self {
        Self {
            tick: clock.run.tick(),
            paused: clock.paused,
            owed: clock.owed,
            limit_reached: clock.limit_reached,
            slow: clock.slow.clone(),
            finely: clock.sim().draws_finely(),
            ahead: clock.sim().may_go_ahead(),
        }
    }

    /// Draw as before.
    fn draw_so(&self, clock: &Clock) {
        clock.sim().draw_finely(self.finely);
        clock.sim().go_ahead(self.ahead);
    }
}

/// The pictures of a clip of what was `seen`, or where they come from. The clock
/// draws for the clip from here on. Its room decides how far a picture may lie past
/// a step, so that comes first.
fn pictures(
    clock: &mut Clock,
    ctx: &GpuContext,
    seen: &History,
) -> Result<(Vec<Shot>, Option<Coming>), String> {
    clock.draw_for_clip(ctx);
    let (events, place, dt) = (clock.run.events(), clock.run.place(), clock.dt());
    let mut shots = Vec::new();
    let coming = (clock.paused && place < events.len())
        .then(|| Coming::new(events, place, clock.run.tick(), clock.slow.clone()));
    let seconds = match &coming {
        // Slow motion only makes it longer.
        Some(c) => c.all() * dt / (clock.speed * moon_period()),
        None => {
            shots = what_was_seen(&seen.0, dt, clock.most_ahead());
            shots.len() as f64 / FPS as f64
        }
    };
    match seconds < LEAST {
        true => Err("There is nothing to see yet.".into()),
        false => Ok((shots, coming)),
    }
}

/// A clip being saved. Meanwhile the window shows nothing but this.
struct Saving {
    stage: Stage,
    shots: Vec<Shot>,
    next: usize,
    /// Where further shots come from.
    coming: Option<Coming>,
    /// Pixels of the clip to a point of the screen, so that everything looks as
    /// large and as bright as in the window.
    points: f32,
    renderer: Renderer,
    picture: wgpu::Texture,
    view: wgpu::TextureView,
    camera: Camera,
    /// The moon that the view turns with, and where it was.
    follow: Option<(u32, f64)>,
    words: egui::Context,
    words_renderer: egui_wgpu::Renderer,
    /// What the screen says about a run whose moon has been moved.
    warning: Option<String>,
    /// Bytes from one row of a picture to the next in a buffer.
    row: u32,
    free: Vec<wgpu::Buffer>,
    waiting: VecDeque<(wgpu::Buffer, Arc<AtomicBool>)>,
    encoder: Encoder,
    /// Why there will be no file; empty if the player stopped it.
    failed: Option<String>,
    was: Was,
    started: Instant,
    /// The picture, for drawing it in the window.
    shown: Option<egui::TextureId>,
}

/// Everything about clips that the window keeps.
#[derive(Default)]
pub struct Clips {
    seen: History,
    saving: Option<Box<Saving>>,
    /// What became of the last one, and for how many more seconds to say so.
    note: Option<(Result<PathBuf, String>, f32)>,
    /// In place of the Videos folder.
    folder: Option<PathBuf>,
}

impl Clips {
    /// `folder`: where to save them if not in the Videos folder.
    pub fn new(folder: Option<PathBuf>) -> Self {
        Self {
            folder,
            ..Default::default()
        }
    }

    /// After a frame that took `dt` seconds.
    pub fn saw(&mut self, dt: f64, clock: &Clock, camera: &Camera) {
        self.seen.add(dt, clock, camera);
    }

    /// Another run is on screen.
    pub fn forget(&mut self) {
        self.seen.0.clear();
    }

    pub fn saving(&self) -> bool {
        self.saving.is_some()
    }

    /// Say what became of the last clip.
    pub fn show_note(&mut self, ctx: &egui::Context, up: f32) {
        let Some((end, left)) = &mut self.note else {
            return;
        };
        *left -= ctx.input(|i| i.stable_dt).min(0.1);
        let mut close = *left <= 0.0;
        egui::Area::new(egui::Id::unique("clip"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -up])
            .show(ctx, |ui| {
                let frame = egui::Frame::new()
                    .fill(Color32::from_rgb(10, 12, 16))
                    .stroke(egui::Stroke::new(1.0, ACCENT))
                    .corner_radius(4)
                    .inner_margin(12.0);
                frame.show(ui, |ui| {
                    ui.horizontal(|ui| match end {
                        Ok(path) => {
                            ui.label(format!("Clip saved: {}", path.display()));
                            if ui.button("Show it").clicked() {
                                show_in_folder(path);
                                close = true;
                            }
                        }
                        Err(e) => {
                            let text = format!("No clip was saved. {e}");
                            ui.label(RichText::new(text).color(WARN));
                        }
                    });
                });
            });
        if close {
            self.note = None;
        }
    }
}

/// The button that saves a clip, on the timeline.
pub fn button(ui: &mut egui::Ui, clock: &Clock, act: &mut hud::Actions) {
    let what = match clock.paused && clock.run.place() < clock.run.events().len() {
        true => "the next",
        false => "the last",
    };
    let hint =
        format!("Saves {what} {SECONDS} seconds as a video in your Videos folder. Or press V.");
    act.save_clip |= ui.button("Save clip").on_hover_text(hint).clicked();
}

/// Open the folder with this file chosen in it.
fn show_in_folder(path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", path.display()))
            .spawn();
    }
    #[cfg(not(windows))]
    let _ = path;
}

impl Gfx {
    /// The clip button and its key.
    pub fn save_clip(&mut self) {
        if self.clips.saving() {
            return;
        }
        self.end_aim(false);
        match self.start_clip() {
            Ok(s) => {
                eprintln!("clip: drawing");
                self.clips.note = None;
                self.clips.saving = Some(Box::new(s));
                // Nobody sees them let go meanwhile.
                self.buttons = (false, false);
            }
            Err(e) => {
                eprintln!("no clip: {e}");
                self.clips.note = Some((Err(e), NOTE));
            }
        }
    }

    fn start_clip(&mut self) -> Result<Saving, String> {
        // The other thread fills the graphics card meanwhile.
        if self.loader.is_loading() {
            return Err("Wait until the new ring is there.".into());
        }
        if self.door.is_turning() {
            return Err("Wait until the ring has changed over.".into());
        }
        let clock = &mut self.clock;
        let measured = self.bench.is_some() || self.enc.is_some() || self.qualify.is_some();
        if matches!(clock.run.mode(), Mode::Unrecorded(_)) || measured {
            return Err("This run is not recorded.".into());
        }
        if let Some(why) = clock.run.halted() {
            return Err(format!("The run has stopped: {why}"));
        }
        if clock.compare.is_some() {
            return Err("Close the comparison first.".into());
        }
        if clock.seeking() || self.drag.is_some() {
            return Err("Wait until the run is where you want it.".into());
        }
        let was = Was::of(clock);
        let chosen = pictures(clock, &self.ctx, &self.clips.seen);
        let (shots, coming) = chosen.inspect_err(|_| was.draw_so(clock))?;
        let place = clock.run.place();
        let first = shots.first().map_or(place, |s| s.place);
        if !clock.is_playback()
            && let Err(e) = clock.run.look_back()
        {
            was.draw_so(clock);
            return Err(e.to_string());
        }
        clock.paused = true;
        // Unless the run is just where the first picture is.
        if place != first
            && let Err(e) = go_before(clock, &self.ctx, first)
        {
            clock.paused = was.paused;
            was.draw_so(clock);
            clock.back_at_the_end();
            return Err(e);
        }

        let device = &self.ctx.device;
        let picture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("clip"),
            size: wgpu::Extent3d {
                width: SIZE.0,
                height: SIZE.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[UNDECODED],
        });
        let row = (SIZE.0 * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = |_| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("clip"),
                size: (row * SIZE.1) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        };
        let words = egui::Context::default();
        hud::style(&words);
        let folder = self.clips.folder.clone().or_else(mp4::videos_folder);
        let points = self.window.scale_factor() as f32 * SIZE.1 as f32;
        Ok(Saving {
            stage: Stage::Back,
            shots,
            next: 0,
            coming,
            points: points / self.config.height as f32,
            renderer: Renderer::new(device, &self.ctx.queue, FORMAT),
            view: picture.create_view(&Default::default()),
            picture,
            // No buttons are in the way there.
            camera: Camera {
                lift: 0.0,
                ..self.camera
            },
            follow: None,
            words,
            words_renderer: egui_wgpu::Renderer::new(device, FORMAT, Default::default()),
            warning: None,
            row,
            free: (0..UNDER_WAY).map(buffer).collect(),
            waiting: VecDeque::new(),
            encoder: Encoder::start(folder.unwrap_or_else(|| ".".into()), row),
            failed: None,
            was,
            started: Instant::now(),
            shown: None,
        })
    }

    /// Get on with the clip for a moment, also while the window is minimised.
    pub fn work_on_clip(&mut self) {
        let until = Instant::now() + WORK;
        while Instant::now() < until {
            let Some(mut s) = self.clips.saving.take() else {
                return;
            };
            if let Err(e) = self.clip_step(&mut s) {
                s.give_up(e);
            }
            if s.stage == Stage::Finish {
                if s.encoder.ended() {
                    return self.end_clip(*s);
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            self.clips.saving = Some(s);
        }
    }

    fn clip_step(&mut self, s: &mut Saving) -> Result<(), String> {
        match s.stage {
            Stage::Back if s.failed.is_some() => self.leave_clip(s),
            Stage::Back | Stage::Return if self.clock.seeking() => {
                self.clock.step(0);
                // One piece at a time, so that it can be stopped.
                let done = cubecl::future::block_on(self.ctx.client.sync());
                done.map_err(|e| format!("The graphics card stopped: {e:?}"))?;
                match self.clock.run.halted() {
                    // There is no way back from this.
                    Some(why) => {
                        s.encoder.pictures = None;
                        s.stage = Stage::Finish;
                        Err(format!("The run has stopped: {why}"))
                    }
                    None => Ok(()),
                }
            }
            Stage::Back => {
                s.stage = Stage::Draw;
                Ok(())
            }
            Stage::Draw => {
                if s.failed.is_some() {
                    return self.leave_clip(s);
                }
                s.pass_on(&self.ctx.device)?;
                if s.next == s.shots.len()
                    && let Some(c) = &mut s.coming
                {
                    match c.after(&self.clock) {
                        Some(shot) => s.shots.push(shot),
                        None => s.coming = None,
                    }
                }
                if s.next == s.shots.len() && s.waiting.is_empty() {
                    return self.leave_clip(s);
                }
                let buffer = s.free.pop_if(|_| s.next < s.shots.len());
                match buffer {
                    Some(buffer) => self.clip_picture(s, buffer)?,
                    None => std::thread::sleep(Duration::from_micros(300)),
                }
                Ok(())
            }
            Stage::Return => {
                s.stage = Stage::Finish;
                let clock = &mut self.clock;
                (clock.paused, clock.owed) = (s.was.paused, s.was.owed);
                clock.slow = s.was.slow.clone();
                s.was.draw_so(clock);
                clock.limit_reached = s.was.limit_reached;
                (clock.last_landing, clock.seek_report) = (None, None);
                Ok(())
            }
            Stage::Finish => Ok(()),
        }
    }

    /// All pictures are with the encoder now, or never will be: go back to where
    /// the run was.
    fn leave_clip(&mut self, s: &mut Saving) -> Result<(), String> {
        s.waiting.clear();
        s.encoder.pictures = None;
        s.stage = Stage::Return;
        self.clock.request_seek(&self.ctx, s.was.tick).map(|_| ())
    }

    /// Draw the next picture and have it sent back in `buffer`.
    fn clip_picture(&mut self, s: &mut Saving, buffer: wgpu::Buffer) -> Result<(), String> {
        let shot = s.shots[s.next];
        let to = self.clock.run.replay_to(shot.place);
        to.map_err(|e| e.to_string())?;
        debug_assert_eq!(self.clock.run.tick(), shot.tick);
        match shot.view {
            Some((pose, turn)) => (s.camera.now, s.camera.turn) = (pose, turn),
            None if self.display.follow => {
                let moons = self.clock.sim().shown_moons(shot.tau);
                let id = s.follow.map_or(self.clock.selected, |f| f.0);
                let moon = moons.iter().find(|m| m.id == id).or(moons.first());
                if let Some(m) = moon {
                    let to = m.r.y.atan2(m.r.x);
                    let from = s.follow.filter(|f| f.0 == m.id).map_or(to, |f| f.1);
                    let turn = s.camera.turn as f64 + to - from;
                    s.camera.turn = turn.rem_euclid(std::f64::consts::TAU) as f32;
                    s.follow = Some((m.id, to));
                }
            }
            None => {}
        }
        // For an old run it counts the particles near a moon, so once a second.
        if s.next.is_multiple_of(FPS as usize) {
            let sim = self.clock.sim();
            s.warning = hud::rule_to_tell(&self.clock).map(|rule| {
                let sum = sim.summary(&self.ctx.client);
                let how = Default::default();
                let (said, _) = hud::moved_text(&sum, rule, sim.n, sim.moons().is_some(), how);
                hud::note_line(rule, &said)
            });
        }
        s.next += 1;

        let mut enc = self.ctx.device.create_command_encoder(&Default::default());
        // At Saturn the window's own renderer has the planet's maps already.
        let tone = self
            .door
            .is_inside()
            .then(|| self.renderer.draw_into(&self.ctx.device, FORMAT));
        if tone.is_none() {
            std::mem::swap(&mut self.renderer, &mut s.renderer);
        }
        std::mem::swap(&mut self.camera, &mut s.camera);
        // The line around a moon under the pointer is none of the clip's business.
        (self.outline, self.door.outline) = Default::default();
        self.clock.owed = shot.tau;
        self.orbit_edits = usize::MAX;
        self.update_orbit();
        let shared = self.draw_scene(&mut enc, &s.view, SIZE, s.points, shot.tau);
        match tone {
            Some(tone) => self.renderer.draw_as_before(tone),
            None => std::mem::swap(&mut self.renderer, &mut s.renderer),
        }
        std::mem::swap(&mut self.camera, &mut s.camera);
        if s.warning.is_some() {
            s.write_warning(&self.ctx.device, &self.ctx.queue, &mut enc);
        }
        enc.copy_texture_to_buffer(
            s.picture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(s.row),
                    rows_per_image: Some(SIZE.1),
                },
            },
            s.picture.size(),
        );
        self.ctx.queue.submit([enc.finish()]);
        s.renderer.after_submit();
        self.after_saturn();
        drop(shared);
        let ready = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&ready);
        // If this fails, reading the buffer fails too, and says why.
        let done = move |_| flag.store(true, Ordering::Release);
        buffer.slice(..).map_async(wgpu::MapMode::Read, done);
        s.waiting.push_back((buffer, ready));
        Ok(())
    }

    fn end_clip(&mut self, mut s: Saving) {
        let end = s.encoder.end.take().expect("the encoder has ended");
        let end = s.failed.take().map_or(end, Err);
        match &end {
            Ok(path) => eprintln!(
                "clip: {} pictures in {:.1} s, {}",
                s.shots.len(),
                s.started.elapsed().as_secs_f64(),
                path.display()
            ),
            Err(e) => eprintln!("no clip: {e}"),
        }
        if let Some(id) = s.shown {
            self.egui_renderer.free_texture(&id);
        }
        // Whoever stopped it knows.
        let stopped = end.as_ref().is_err_and(String::is_empty);
        self.clips.note = (!stopped).then_some((end, NOTE));
        self.orbit_edits = usize::MAX;
        self.followed = None;
        self.pending_physics = None;
        // The wait is not a slow frame.
        self.last_frame = Instant::now();
        self.speed_window = (Instant::now(), self.clock.moon_periods_elapsed());
    }

    /// Stop the clip that is being saved. The run still returns.
    pub fn stop_clip(&mut self) {
        if let Some(s) = self.clips.saving.as_mut() {
            s.give_up(String::new());
        }
    }

    /// Input while a clip is being saved: only Escape does anything.
    pub fn clip_input(&mut self, event: &WindowEvent) {
        if let WindowEvent::KeyboardInput { event, .. } = event
            && event.state == ElementState::Pressed
            && event.logical_key == Key::Named(NamedKey::Escape)
        {
            self.stop_clip();
        }
    }

    /// A frame of the window while a clip is being saved: its newest picture and
    /// how far it is.
    pub fn redraw_clip(&mut self) {
        let Some(s) = self.clips.saving.as_mut() else {
            return;
        };
        let device = &self.ctx.device;
        let Some(tex) = super::picture(&self.surface, &self.ctx, &self.config) else {
            return;
        };
        let id = *s.shown.get_or_insert_with(|| {
            let view = s.picture.create_view(&wgpu::TextureViewDescriptor {
                format: Some(UNDECODED),
                usage: Some(wgpu::TextureUsages::TEXTURE_BINDING),
                ..Default::default()
            });
            let filter = wgpu::FilterMode::Linear;
            self.egui_renderer
                .register_native_texture(device, &view, filter)
        });
        let (text, drawn) = (s.progress(&self.clock), s.next > 0);
        let raw = self.egui_state.take_egui_input(&self.window);
        let mut out = self.egui_ctx.run_ui(raw, |ui| {
            let ctx = ui.ctx();
            if drawn {
                let screen = ctx.content_rect();
                let shape = egui::vec2(SIZE.0 as f32, SIZE.1 as f32);
                let fit = shape * (screen.size() / shape).min_elem();
                let whole = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
                ctx.layer_painter(egui::LayerId::background()).image(
                    id,
                    egui::Rect::from_center_size(screen.center(), fit),
                    whole,
                    Color32::WHITE,
                );
            }
            hud::loading_box(ctx, &text);
        });
        self.egui_state
            .handle_platform_output(&self.window, std::mem::take(&mut out.platform_output));
        let size = (self.config.width, self.config.height);
        let view = tex.texture.create_view(&Default::default());
        let mut enc = device.create_command_encoder(&Default::default());
        paint(
            &self.egui_ctx,
            &mut self.egui_renderer,
            out,
            (device, &self.ctx.queue, &mut enc),
            (&view, size),
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
        );
        self.ctx.queue.submit([enc.finish()]);
        self.window.pre_present_notify();
        self.ctx.queue.present(tex);
    }
}

impl Saving {
    /// There will be no file: because of `why`, or if that is empty because the
    /// player wants none. The first reason counts.
    fn give_up(&mut self, why: String) {
        // Too late to stop once the encoder has everything.
        if why.is_empty() && self.encoder.pictures.is_none() {
            return;
        }
        self.failed.get_or_insert(why);
        self.encoder.stopped.store(true, Ordering::Release);
    }

    /// Hand the encoder what has arrived, and take back what it is done with.
    fn pass_on(&mut self, device: &wgpu::Device) -> Result<(), String> {
        let _ = device.poll(wgpu::PollType::Poll);
        self.free.extend(self.encoder.used.try_iter());
        while let Some((buffer, _)) = self.waiting.pop_front_if(|w| w.1.load(Ordering::Acquire)) {
            // If it is gone, the reason is below.
            let _ = self.encoder.pictures.as_ref().map(|p| p.send(buffer));
        }
        if !self.encoder.ended() {
            return Ok(());
        }
        // Before it was asked to, so something is wrong.
        let end = self.encoder.end.clone().expect("it has ended");
        Err(end.err().unwrap_or_default())
    }

    fn progress(&self, clock: &Clock) -> String {
        let percent = |done: f64| format!("{:.0}%", 100.0 * done.clamp(0.0, 1.0));
        let seek = clock.seek.map_or(0.0, |s| {
            let all = s.landing.tick.saturating_sub(s.from).max(1) as f64;
            clock.run.tick().saturating_sub(s.from) as f64 / all
        });
        match (self.stage, clock.seek) {
            (Stage::Back, Some(_)) => {
                format!("Going back for the clip: {}. Esc stops.", percent(seek))
            }
            (Stage::Return, Some(_)) => format!("Back to the run: {}", percent(seek)),
            (Stage::Back | Stage::Draw, _) => {
                let done = match &self.coming {
                    Some(c) => c.share(),
                    None => self.next as f64 / self.shots.len() as f64,
                };
                format!("Saving the clip: {}. Esc stops.", percent(done))
            }
            _ => "Saving the clip…".into(),
        }
    }

    /// The note about a moved moon, as it is on screen, onto the picture.
    fn write_warning(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
    ) {
        let line = self.warning.clone().unwrap_or_default();
        let size = egui::vec2(SIZE.0 as f32, SIZE.1 as f32) / self.points;
        let mut raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let screen = raw.viewports.entry(raw.viewport_id).or_default();
        screen.native_pixels_per_point = Some(self.points);
        let out = self.words.run_ui(raw, |ui| {
            hud::moved_line(ui.ctx(), Default::default(), false, &line, &[]);
        });
        paint(
            &self.words,
            &mut self.words_renderer,
            out,
            (device, queue, enc),
            (&self.view, SIZE),
            wgpu::LoadOp::Load,
        );
    }
}

/// Paint what egui made onto a picture.
pub fn paint(
    ctx: &egui::Context,
    renderer: &mut egui_wgpu::Renderer,
    mut out: egui::FullOutput,
    (device, queue, enc): (&wgpu::Device, &wgpu::Queue, &mut wgpu::CommandEncoder),
    (view, size): (&wgpu::TextureView, (u32, u32)),
    load: wgpu::LoadOp<wgpu::Color>,
) {
    let jobs = ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
    for (id, deltas) in out.textures_delta.set.drain() {
        for delta in &deltas {
            renderer.update_texture(device, queue, id, delta);
        }
    }
    let screen = egui_wgpu::ScreenDescriptor {
        size_in_pixels: [size.0, size.1],
        pixels_per_point: out.pixels_per_point,
    };
    renderer.update_buffers(device, queue, enc, &jobs, &screen);
    let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("words"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    renderer.render(&mut pass.forget_lifetime(), &jobs, &screen);
    for id in out.textures_delta.free.drain() {
        renderer.free_texture(&id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::MoonChange;
    use cosmos_core::replay::MassEdit;
    use cosmos_gpu::ring_session::LARGE_RING;

    fn seen(time: f64, place: usize, tick: u64, tau: f64) -> Seen {
        Seen {
            time,
            place,
            tick,
            tau,
            pose: Pose {
                yaw: time as f32,
                ..Pose::HOME
            },
            turn: (time as f32).rem_euclid(std::f32::consts::TAU),
        }
    }

    /// Frames of 16 to 25 ms, a step in every other one: the clip has even time.
    #[test]
    fn uneven_frames_become_even_pictures() {
        let dt = 0.16;
        let (mut time, mut frames) = (0.0, VecDeque::new());
        for k in 0..1200u64 {
            // Shown time runs with the clock, at one step a tenth of a second.
            let steps = time * 10.0;
            let tick = steps as u64;
            frames.push_back(seen(time, tick as usize, tick, (steps - tick as f64) * dt));
            time += if k % 3 == 0 { 0.025 } else { 0.016 };
        }
        let shots = what_was_seen(&frames, dt, 0.999);
        assert_eq!(shots.len(), 900);
        let last = frames.back().unwrap().time;
        for (k, s) in shots.iter().enumerate() {
            let time = last - SECONDS + k as f64 / 60.0;
            let shown = s.tick as f64 * dt + s.tau;
            assert!((shown - time * 10.0 * dt).abs() < 1e-6, "picture {k}");
            let (pose, turn) = s.view.unwrap();
            assert!((pose.yaw as f64 - time).abs() < 1e-3);
            let away = (turn as f64 - time).rem_euclid(std::f64::consts::TAU);
            assert!(away.min(std::f64::consts::TAU - away) < 1e-3);
            assert_eq!(s.place as u64, s.tick);
        }
        assert!(what_was_seen(&VecDeque::new(), dt, 0.999).is_empty());
        frames.truncate(10);
        assert_eq!(what_was_seen(&frames, dt, 0.999).len(), 10);
    }

    fn record() -> Vec<Event> {
        let edit = |tick| {
            Event::Edit(MassEdit {
                tick,
                before: 0.0,
                after: 0.0,
            })
        };
        // Boundaries at 10, 20, 23 and 53, changes at 20 and at 53.
        vec![
            Event::Advance(10),
            Event::Advance(10),
            edit(20),
            Event::Advance(3),
            Event::Advance(30),
            edit(53),
        ]
    }

    #[test]
    fn what_comes_is_the_record_at_the_present_speed() {
        let dt = 0.16;
        // One step a picture.
        let from = |place, tick, each: f64, most: f64| {
            let mut c = Coming::new(&record(), place, tick, Slow::default());
            let next = |k| c.next(if k == 0 { 0.0 } else { each }, dt, most);
            (0..).map_while(next).collect::<Vec<_>>()
        };
        let shots = from(1, 10, dt, 15.9);
        let ends = |s: &Shot| (s.place, s.tick, (s.tau / dt).round() as u64);
        let all: Vec<_> = shots.iter().map(ends).collect();
        assert_eq!(all.len(), 44, "to the end and no further");
        assert_eq!(all[..3], [(1, 10, 0), (1, 10, 1), (1, 10, 2)]);
        assert_eq!(all[10], (3, 20, 0), "with what was changed there");
        assert_eq!(all[13], (4, 23, 0));
        // Never farther past a step than a replay shows.
        assert_eq!(all[42], (4, 23, 16));
        assert_eq!(all[43], (6, 53, 0));
        assert_eq!(from(0, 0, dt * 1e-3, 15.9).len(), 900);
        // Without room for a copy that goes ahead, solid moons are drawn within the
        // coming step only.
        assert!(from(0, 0, dt, 0.999).iter().all(|s| s.tau < dt));
    }

    #[test]
    fn a_seek_goes_to_before_the_first_picture() {
        let all = record();
        let want = [0, 10, 10, 20, 23, 23, 53];
        for (place, want) in want.into_iter().enumerate() {
            assert_eq!(step_before(&all, place), want, "place {place}");
        }
        assert_eq!(step_before(&[], 0), 0);
    }

    #[test]
    fn a_clip_never_replaces_a_file_and_never_stays_half() {
        let name = format!("clips-{}", std::process::id());
        let folder = std::env::temp_dir().join(name).join("Videos");
        let first = store(&folder, b"one").unwrap();
        let second = store(&folder, b"two").unwrap();
        assert_eq!(first, folder.join(NAME));
        assert_eq!(second, folder.join("Cosmos Engine clip-2.mp4"));
        assert_eq!(std::fs::read(&first).unwrap(), b"one");
        assert_eq!(std::fs::read(&second).unwrap(), b"two");
        let full = store_with(&folder, |file| {
            io::Write::write_all(file, b"half")?;
            Err(io::ErrorKind::StorageFull.into())
        });
        let full = full.unwrap_err();
        assert_eq!(not_stored(&folder, &full), "The disk is full.");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
        // A file where the folder should be.
        let blocked = store(&first, b"no").unwrap_err();
        assert!(not_stored(&first, &blocked).starts_with("Cannot write to "));
        std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
    }

    /// A clip of a splash is the splash as it was on screen, and one of what comes
    /// next has the slow motion that playing on would have. At a high speed a
    /// frame takes several steps, and time still runs evenly in the clip.
    #[test]
    fn a_clip_of_a_splash_is_what_the_window_shows() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let camera = Camera::new();
        let throw = MoonChange::Throw {
            id: 0,
            pos: [0.95, 0.0],
            push: [-0.28, 0.0],
        };
        let mut c = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
        assert!(c.want_solid(gpu, true));
        c.speed = 0.5;
        for _ in 0..4 {
            let budget = c.plan(1.0 / 60.0);
            c.step(budget);
        }
        let start = c.run.tick();
        c.pending_moons.push(throw);
        // What the window shows: step, time past it, and whether slowly.
        let play = |c: &mut Clock| {
            let budget = c.plan(1.0 / 60.0);
            c.step(budget);
            assert!(c.error.is_none(), "{:?}", c.error);
            let at = c.run.tick() as f64 * c.dt() + c.tau();
            (at, c.slow.active().is_some())
        };
        let mut history = History::default();
        let mut shown = Vec::new();
        for _ in 0..600 {
            shown.push(play(&mut c));
            history.add(1.0 / 60.0, &c, &camera);
        }
        let slow = shown.iter().filter(|s| s.1).count();
        assert!(slow > 150, "{slow} frames in slow motion");
        let end = c.run.tick();
        let shots = what_was_seen(&history.0, c.dt(), c.most_ahead());
        for (k, (s, want)) in shots.iter().zip(&shown).enumerate() {
            let at = s.tick as f64 * c.dt() + s.tau;
            assert!(s.tau < c.dt());
            assert!((at - want.0).abs() < 1e-3 * c.dt(), "picture {k}");
        }

        // From just before the throw on, as the window plays a file.
        c.request_seek(gpu, start).unwrap();
        while c.seeking() {
            c.step(0);
        }
        let place = c.run.place();
        let mut coming = Coming::new(c.run.events(), place, c.run.tick(), c.slow.clone());
        let mut clip = Vec::new();
        while let Some(s) = coming.after(&c) {
            c.run.replay_to(s.place).unwrap();
            c.owed = s.tau;
            assert!(s.tau < c.dt());
            clip.push(s.tick as f64 * c.dt() + s.tau);
        }
        assert!(end - c.run.tick() <= 1, "to the end");
        println!("{} pictures, {} frames", clip.len(), shown.len());
        let through = clip.len().abs_diff(shown.len());
        assert!(
            through < 40,
            "{} pictures, {} frames",
            clip.len(),
            shown.len()
        );

        // Two steps and more in a frame.
        let mut c = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
        assert!(c.want_solid(gpu, true));
        (c.speed, c.slow.on) = (4.0, false);
        c.pending_moons.push(throw);
        let mut history = History::default();
        for k in 0..90 {
            // Frames and pictures out of step.
            let frame = if k % 2 == 0 { 0.012 } else { 0.021 };
            let budget = c.plan(frame);
            c.step(budget);
            history.add(frame, &c, &camera);
        }
        c.draw_for_clip(gpu);
        let shots = what_was_seen(&history.0, c.dt(), c.most_ahead());
        let at: Vec<_> = shots
            .iter()
            .map(|s| s.tick as f64 * c.dt() + s.tau)
            .collect();
        assert!(shots.iter().any(|s| s.tau > c.dt()));
        assert!(at.windows(2).all(|w| w[0] <= w[1]), "time never runs back");
        let last = history.0.back().unwrap();
        let first = &history.0[0];
        let each = (last.tick - first.tick) as f64 * c.dt() / (last.time - first.time);
        for (k, at) in at.iter().enumerate() {
            let want = first.tick as f64 * c.dt() + first.tau + each * k as f64 / 60.0;
            // Frames were not all as fast as they were long.
            assert!((at - want).abs() < 1.5 * c.dt(), "picture {k}: {at} {want}");
        }
    }

    /// Also the first clip of a large ring has pictures that lie several steps past a
    /// recorded one, where frames took several: it asks for room before it chooses
    /// them. A clip that comes to nothing leaves the ring drawn as it was.
    #[test]
    fn the_first_clip_of_a_large_ring_is_as_even_as_the_next() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut c = Clock::new(gpu, LARGE_RING + 1, 7, None, None, 0).unwrap();
        assert!(c.want_solid(gpu, true));
        (c.speed, c.slow.on) = (4.0, false);
        let (id, pos, push) = (0, [0.95, 0.0], [-0.28, 0.0]);
        c.pending_moons.push(MoonChange::Throw { id, pos, push });
        let mut history = History::default();
        for _ in 0..60 {
            let budget = c.plan(1.0 / 40.0);
            c.look_ahead(gpu, budget, 1.0 / 40.0, false);
            c.step(budget);
            assert!(c.error.is_none(), "{:?}", c.error);
            history.add(1.0 / 40.0, &c, &Camera::new());
        }
        let was = Was::of(&c);
        assert!(!was.finely && !was.ahead);
        assert!(pictures(&mut c, gpu, &History::default()).is_err());
        was.draw_so(&c);
        assert!(!c.sim().draws_finely() && !c.sim().may_go_ahead());
        let (shots, coming) = pictures(&mut c, gpu, &history).unwrap();
        assert!(c.sim().draws_finely() && coming.is_none());
        let at: Vec<_> = shots
            .iter()
            .map(|s| s.tick as f64 + s.tau / c.dt())
            .collect();
        let each = 4.0 * moon_period() / FPS as f64 / c.dt();
        for w in at.windows(2) {
            assert!((w[1] - w[0] - each).abs() < 0.01, "{w:?}, not {each}");
        }
    }

    /// "only a replayed run can seek", if a moon was thrown before the first step: the ring
    /// may be on the screen for a while until then, as while a kernel is made.
    #[test]
    fn a_clip_of_a_moon_thrown_at_the_very_start() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        for steps in [0, 40] {
            let mut c = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
            let (camera, mut history) = (Camera::new(), History::default());
            (0..60).for_each(|_| history.add(1.0 / 60.0, &c, &camera));
            let still = c.sim().shown_moons(0.0);
            let (id, pos, push) = (0, [0.8, 0.0], [0.0; 2]);
            c.pending_moons.push(MoonChange::Throw { id, pos, push });
            for k in 0..=steps {
                c.plan(1.0 / 60.0);
                c.step((k > 0) as u64);
                assert!(c.error.is_none(), "{:?}", c.error);
                history.add(1.0 / 60.0, &c, &camera);
            }
            let sum = |c: &Clock| c.sim().checksum_live(c.run.backend().client());
            let (tick, end, thrown) = (c.run.tick(), sum(&c), c.sim().shown_moons(0.0));
            assert_eq!(tick, steps);

            let shots = what_was_seen(&history.0, c.dt(), c.most_ahead());
            assert_eq!((shots[0].place, shots[0].tick), (0, 0));
            c.run.look_back().unwrap();
            go_before(&mut c, gpu, shots[0].place).unwrap();
            while c.seeking() {
                c.step(0);
            }
            for (k, s) in shots.iter().enumerate() {
                c.run.replay_to(s.place).unwrap();
                assert_eq!(c.run.tick(), s.tick);
                let is_still = c.sim().shown_moons(0.0) == still;
                assert_eq!(is_still, s.place == 0, "picture {k}");
            }
            c.request_seek(gpu, tick).unwrap();
            while c.seeking() {
                c.step(0);
            }
            assert_eq!((c.run.tick(), sum(&c)), (tick, end), "as it was");
            assert_eq!(c.sim().shown_moons(0.0), thrown);
            assert!(!c.looking_back());
        }
    }

    /// Everything a clip does to a run, without drawing: the pictures are the
    /// frames that were shown, also of a throw and two moons that meet, and then
    /// the run is as it was, to the last bit.
    #[test]
    fn a_clip_leaves_the_run_as_it_was() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let state = |c: &Clock| {
            let ring = c.run.backend();
            let sum = ring.sim.checksum_live(ring.client());
            (c.run.place(), c.run.tick(), sum, c.sim().shown_moons(0.0))
        };
        let mut c = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
        (c.speed, c.selected) = (0.3, 0);
        let camera = Camera::new();
        let mut history = History::default();
        let mut shown = Vec::new();
        for frame in 0..600 {
            if frame == 200 {
                let (id, pos, push) = (0, [0.72, 0.0], [0.0; 2]);
                c.pending_moons.push(MoonChange::Throw { id, pos, push });
                let (mass, pos, push) = (1e-5, [0.85, 0.05], [-0.25, 0.0]);
                c.pending_moons.push(MoonChange::Add { mass, pos, push });
            }
            let budget = c.plan(1.0 / 60.0);
            c.step(budget);
            assert!(c.error.is_none(), "{:?}", c.error);
            history.add(1.0 / 60.0, &c, &camera);
            shown.push((state(&c), c.tau()));
        }
        assert_eq!(c.moon_count(), 1, "they met");
        let (end, file, owed) = (state(&c), c.run.encode().unwrap(), c.owed);

        let shots = what_was_seen(&history.0, c.dt(), c.most_ahead());
        assert_eq!(shots.len(), 599);
        c.run.look_back().unwrap();
        go_before(&mut c, gpu, shots[0].place).unwrap();
        while c.seeking() {
            c.step(0);
        }
        for (k, s) in shots.iter().enumerate() {
            c.run.replay_to(s.place).unwrap();
            // Because of rounding it may be the end of the frame before.
            let (was, tau) = &shown[k];
            let before = &shown[k.saturating_sub(1)];
            assert!(state(&c) == *was || state(&c) == before.0, "picture {k}");
            let time = |tick: u64, tau: f64| tick as f64 * c.dt() + tau;
            let apart = time(s.tick, s.tau) - time(was.1, *tau);
            assert!(apart.abs() < 1e-6, "picture {k}: {apart}");
        }
        c.request_seek(gpu, end.1).unwrap();
        while c.seeking() {
            c.step(0);
        }
        c.owed = owed;
        assert_eq!((state(&c), c.looking_back()), (end, false));
        assert_eq!(c.run.encode().unwrap(), file);

        // It remembers no pauses, and nothing from before going back.
        c.paused = true;
        history.add(1.0, &c, &camera);
        c.request_seek(gpu, 5).unwrap();
        while c.seeking() {
            c.step(0);
            history.add(0.1, &c, &camera);
        }
        assert_eq!(history.0.len(), 600, "they can still go ahead again");
        c.paused = false;
        let budget = c.plan(0.1);
        c.step(budget);
        history.add(0.1, &c, &camera);
        assert_eq!(history.0.len(), 1);
    }
}
