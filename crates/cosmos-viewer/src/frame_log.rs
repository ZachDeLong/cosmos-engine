//! `--frame-log FILE`: how long every single frame took, where the time went and what
//! happened in it, to find what makes the picture stop (research/notes/smooth.md).
//!
//! A frame here goes from one present to the next, because that is what a player sees.
//! The window's thread says with [`now`] what it begins, and all of the time until the
//! next word goes to that. Without the option each word is the look at one flag. Nothing
//! is written before the window closes, so that writing makes no frame late.

use cosmos_gpu::context::GpuContext;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// What the window's thread is at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At {
    /// Between two frames: what the player did, and Windows.
    Events,
    /// Until the card is done with the frame before.
    Card,
    /// Held back on purpose.
    Held,
    /// What came from other threads, and kernels made ahead of their use.
    Loads,
    /// Steps in time.
    Steps,
    /// Steps on the way to another moment.
    Replay,
    /// Numbers read back from the card.
    Reads,
    /// Until there is a picture to draw into.
    Screen,
    Hud,
    /// Everything that is drawn, into commands.
    Encode,
    Submit,
    Present,
    /// What the buttons of this frame asked for.
    Deeds,
}

const PARTS: [&str; 13] = [
    "events", "card", "held", "loads", "steps", "replay", "reads", "screen", "hud", "encode",
    "submit", "present", "deeds",
];

/// What happened in a frame, as bits.
#[derive(Clone, Copy)]
pub enum What {
    /// Another place is on the screen.
    Place,
    /// Another run is on its way, beside this one.
    Loading,
    /// One that was loaded took the place of the one before.
    Loaded,
    /// A run was started on the window's own thread.
    Started,
    /// A moon was thrown, moved, added or changed.
    Moon,
    /// The run was sent to another moment.
    Seek,
    Undo,
    Resized,
    /// The panels got another texture.
    Letters,
    /// No picture came in time.
    Late,
    /// More steps were due than the card can take.
    Limited,
    /// Kernels were made ahead of their use.
    Kernels,
    Clip,
    /// The run did without the card's thread and took no step.
    Stands,
}

const WHATS: [&str; 14] = [
    "place", "loading", "loaded", "started", "moon", "seek", "undo", "resized", "letters", "late",
    "limited", "kernels", "clip", "stands",
];

/// The places, as the window tells them apart.
pub const PLACES: [&str; 7] = ["ring", "planets", "saturn", "ice", "hole", "star", "clip"];

/// The limits that slow frames are counted against, ms.
const SLOW: [f64; 3] = [16.7, 33.0, 100.0];
/// Frames that it has room for. A longer run is cut off, and says so.
const MOST: usize = 1 << 19;
/// Frames whose times by the card's clock may be on their way at once.
const SLOTS: usize = 4;

static ON: AtomicBool = AtomicBool::new(false);
/// [`What`] since the last frame, from any thread.
static SINCE: AtomicU32 = AtomicU32::new(0);

thread_local! {
    static LOG: RefCell<Option<Log>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy, Default)]
struct Frame {
    /// Seconds since the log began, at its end.
    at: f64,
    ms: f32,
    parts: [f32; PARTS.len()],
    /// By the card's own clock, from the first of its work to the last. Below 0: not known.
    card: f32,
    steps: u32,
    what: u32,
    place: u8,
    /// Made in this frame, by whichever thread.
    pipelines: i16,
    buffers: i16,
    megabytes: f32,
}

struct Log {
    file: PathBuf,
    device: wgpu::Device,
    queue: wgpu::Queue,
    clock: Option<Clock>,
    began: (Instant, SystemTime),
    frames: Vec<Frame>,
    /// When [`tell`] last said something.
    told: f64,
    /// The one that is being made.
    this: Frame,
    part: At,
    since: Instant,
    shown: Instant,
    /// Pipelines, buffers and their bytes until now.
    made: [isize; 3],
    full: bool,
}

/// Two marks of the card's clock for each of the last frames.
struct Clock {
    slots: [Slot; SLOTS],
    /// Milliseconds of a tick.
    tick: f64,
    /// The slot of this frame.
    now: Option<usize>,
}

struct Slot {
    set: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    read: wgpu::Buffer,
    state: Arc<AtomicU8>,
    frame: usize,
}

const FREE: u8 = 0;
const ASKED: u8 = 1;
const READY: u8 = 2;

impl Clock {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        let needed =
            wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        if !device.features().contains(needed) {
            return None;
        }
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frame log"),
                size: 16,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let slot = |_| Slot {
            set: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("frame log"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            resolved: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            read: buffer(wgpu::BufferUsages::MAP_READ),
            state: Arc::new(AtomicU8::new(FREE)),
            frame: 0,
        };
        Some(Self {
            slots: std::array::from_fn(slot),
            tick: f64::from(queue.get_timestamp_period()) * 1e-6,
            now: None,
        })
    }

    /// The card's work for frame `k` begins.
    fn begin(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, k: usize) {
        let free = |s: &Slot| s.state.load(Ordering::Acquire) == FREE;
        // A frame that got no picture goes on with its slot.
        if self.now.is_some() {
            return;
        }
        self.now = self.slots.iter().position(free);
        let Some(slot) = self.now.map(|k| &mut self.slots[k]) else {
            return;
        };
        slot.frame = k;
        let mut enc = device.create_command_encoder(&Default::default());
        enc.write_timestamp(&slot.set, 0);
        queue.submit([enc.finish()]);
    }

    fn end(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let Some(slot) = self.now.take().map(|k| &self.slots[k]) else {
            return;
        };
        let mut enc = device.create_command_encoder(&Default::default());
        enc.write_timestamp(&slot.set, 1);
        let last = enc.finish();
        // Not in the same commands: see `gpu_time.rs`.
        let mut enc = device.create_command_encoder(&Default::default());
        enc.resolve_query_set(&slot.set, 0..2, &slot.resolved, 0);
        enc.copy_buffer_to_buffer(&slot.resolved, 0, &slot.read, 0, 16);
        queue.submit([last, enc.finish()]);
        slot.state.store(ASKED, Ordering::Release);
        let state = Arc::clone(&slot.state);
        // If this fails, so does reading it.
        let ready = move |_| state.store(READY, Ordering::Release);
        slot.read.slice(..).map_async(wgpu::MapMode::Read, ready);
    }

    /// The frames whose times have come, in ms.
    fn take(&mut self, mut tell: impl FnMut(usize, f32)) {
        for slot in &self.slots {
            if slot.state.load(Ordering::Acquire) != READY {
                continue;
            }
            if let Ok(bytes) = slot.read.slice(..).get_mapped_range() {
                let at = |k: usize| {
                    let b = bytes[8 * k..8 * k + 8].try_into().expect("8 bytes");
                    u64::from_le_bytes(b)
                };
                let ms = at(1).saturating_sub(at(0)) as f64 * self.tick;
                tell(slot.frame, ms as f32);
            }
            slot.read.unmap();
            slot.state.store(FREE, Ordering::Release);
        }
    }
}

impl Log {
    fn turn_to(&mut self, part: At) {
        let now = Instant::now();
        self.this.parts[self.part as usize] += (now - self.since).as_secs_f32() * 1e3;
        (self.part, self.since) = (part, now);
    }

    fn made(device: &wgpu::Device) -> [isize; 3] {
        let hal = device.get_internal_counters().hal;
        let pipelines = hal.compute_pipelines.read() + hal.render_pipelines.read();
        [
            pipelines,
            hal.buffers.read(),
            hal.buffer_memory.read() + hal.texture_memory.read(),
        ]
    }

    fn shown(&mut self) {
        self.turn_to(At::Events);
        if let Some(clock) = &mut self.clock {
            clock.end(&self.device, &self.queue);
            let frames = &mut self.frames;
            clock.take(|k, ms| {
                if let Some(f) = frames.get_mut(k) {
                    f.card = ms;
                }
            });
        }
        let made = Self::made(&self.device);
        let new = |k: usize| made[k] - self.made[k];
        let mut f = std::mem::take(&mut self.this);
        f.ms = (self.since - self.shown).as_secs_f32() * 1e3;
        f.at = (self.since - self.began.0).as_secs_f64();
        f.card = -1.0;
        f.what = SINCE.swap(0, Ordering::Relaxed);
        (f.pipelines, f.buffers) = (new(0) as i16, new(1) as i16);
        f.megabytes = new(2) as f32 / 1e6;
        // The next frame begins in the same place.
        self.this.place = f.place;
        (self.made, self.shown) = (made, self.since);
        match self.frames.len() < MOST {
            true => self.frames.push(f),
            false => self.full = true,
        }
    }
}

/// Begin to write down every frame of this window, for `file`.
pub fn begin(file: &Path, device: &wgpu::Device, queue: &wgpu::Queue) {
    let now = Instant::now();
    let log = Log {
        file: file.into(),
        device: device.clone(),
        queue: queue.clone(),
        clock: Clock::new(device, queue),
        began: (now, SystemTime::now()),
        frames: Vec::with_capacity(MOST),
        told: 0.0,
        this: Frame::default(),
        part: At::Loads,
        since: now,
        shown: now,
        made: Log::made(device),
        full: false,
    };
    LOG.with(|l| *l.borrow_mut() = Some(log));
    ON.store(true, Ordering::Relaxed);
}

fn with(f: impl FnOnce(&mut Log)) {
    if ON.load(Ordering::Relaxed) {
        LOG.with(|l| l.borrow_mut().as_mut().map(f));
    }
}

/// The window's thread begins this. On other threads it does nothing.
pub fn now(part: At) {
    with(|l| l.turn_to(part));
}

/// The first thing of a frame of the `place` of this number in [`PLACES`].
pub fn frame(place: usize) {
    with(|l| {
        if usize::from(l.this.place) != place {
            l.this.place = place as u8;
            note(What::Place);
        }
        if let Some(clock) = &mut l.clock {
            clock.begin(&l.device, &l.queue, l.frames.len());
        }
        l.turn_to(At::Card);
    });
}

pub fn steps(n: u64) {
    with(|l| l.this.steps += n as u32);
}

/// This happened, on any thread.
pub fn note(what: What) {
    if ON.load(Ordering::Relaxed) {
        SINCE.fetch_or(1 << what as u32, Ordering::Relaxed);
    }
}

pub fn note_if(happened: bool, what: What) {
    if happened {
        note(what);
    }
}

/// The picture has been handed over.
pub fn shown() {
    with(Log::shown);
}

/// Every five seconds, if a log is kept: what is going on, for whoever reads the times.
pub fn tell(what: impl FnOnce() -> Option<String>) {
    const EACH: f64 = 5.0;
    with(|log| {
        let now = log.began.0.elapsed().as_secs_f64();
        if now >= log.told + EACH
            && let Some(what) = what()
        {
            log.told = now;
            eprintln!("at {now:.1} s: {what}");
        }
    });
}

/// The window closes: write it all down.
pub fn end() {
    ON.store(false, Ordering::Relaxed);
    let Some(log) = LOG.with(|l| l.borrow_mut().take()) else {
        return;
    };
    let began = log.began.1.duration_since(UNIX_EPOCH).unwrap_or_default();
    let mut text = format!("# began at {:.6} s\n", began.as_secs_f64());
    let names = PARTS.join(",");
    text +=
        &format!("at_s,ms,place,{names},card_clock,steps_done,pipelines,buffers,megabytes,what\n");
    for f in &log.frames {
        let parts = f.parts.map(|p| format!("{p:.3}")).join(",");
        text += &format!(
            "{:.6},{:.3},{},{parts},{:.3},{},{},{},{:.2},{}\n",
            f.at,
            f.ms,
            PLACES[f.place as usize],
            f.card,
            f.steps,
            f.pipelines,
            f.buffers,
            f.megabytes,
            whats(f.what).join(" ")
        );
    }
    match std::fs::write(&log.file, text) {
        Ok(()) => eprintln!(
            "wrote {} frames to {}",
            log.frames.len(),
            log.file.display()
        ),
        Err(e) => eprintln!("frame log not written to {}: {e}", log.file.display()),
    }
    for (at, line) in GpuContext::kernels_late(&log.device) {
        let at = at.saturating_duration_since(log.began.0).as_secs_f64();
        eprintln!("the window waited for a kernel until {at:.3} s, {line}");
    }
    if log.full {
        eprintln!("the frame log was full after {MOST} frames; the rest is not in it");
    }
    for (k, name) in PLACES.iter().enumerate() {
        let own: Vec<_> = log
            .frames
            .iter()
            .filter(|f| f.place as usize == k)
            .collect();
        if !own.is_empty() {
            eprintln!("{name}: {}", summary(&own));
        }
    }
}

fn whats(bits: u32) -> Vec<&'static str> {
    let on = |k: &usize| bits & (1 << k) != 0;
    (0..WHATS.len()).filter(on).map(|k| WHATS[k]).collect()
}

/// How smooth it was, and the ten worst of these frames with what they were at.
fn summary(frames: &[&Frame]) -> String {
    let mut ms: Vec<f64> = frames.iter().map(|f| f64::from(f.ms)).collect();
    ms.sort_by(f64::total_cmp);
    let q = |p: f64| ms[((ms.len() as f64 * p).ceil() as usize).clamp(1, ms.len()) - 1];
    let over = SLOW.map(|limit| ms.iter().filter(|x| **x > limit).count());
    let mut text = format!(
        "{} frames; median {:.2} ms, 95% {:.2}, 99% {:.2}, 99.9% {:.2}, worst {:.2}; \
         {} over {} ms, {} over {}, {} over {}",
        ms.len(),
        q(0.5),
        q(0.95),
        q(0.99),
        q(0.999),
        q(1.0),
        over[0],
        SLOW[0],
        over[1],
        SLOW[1],
        over[2],
        SLOW[2],
    );
    let mut worst = frames.to_vec();
    worst.sort_by(|a, b| b.ms.total_cmp(&a.ms));
    for f in worst.iter().take(10) {
        text += &format!("\n  {:8.2} ms at {:8.3} s: {}", f.ms, f.at, cause(f));
    }
    text
}

/// What a frame was at, longest first, and what happened in it.
fn cause(f: &Frame) -> String {
    let mut parts: Vec<_> = PARTS.iter().zip(f.parts).collect();
    parts.sort_by(|a, b| b.1.total_cmp(&a.1));
    let some = parts.iter().take(3).filter(|p| p.1 >= 0.05 * f.ms);
    let mut all: Vec<String> = some.map(|(name, ms)| format!("{name} {ms:.1}")).collect();
    if f.card >= 0.0 {
        all.push(format!("the card's clock {:.1}", f.card));
    }
    if f.steps > 0 {
        all.push(format!("{} steps", f.steps));
    }
    if f.pipelines > 0 {
        all.push(format!("{} pipelines", f.pipelines));
    }
    if f.megabytes.abs() >= 1.0 {
        all.push(format!("{:+.0} MB", f.megabytes));
    }
    let what = whats(f.what);
    if !what.is_empty() {
        all.push(format!("[{}]", what.join(", ")));
    }
    all.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worst_frames_come_first_and_say_why() {
        let mut frames = vec![
            Frame {
                ms: 5.0,
                card: -1.0,
                ..Frame::default()
            };
            1000
        ];
        frames[400].ms = 20.0;
        let slow = &mut frames[700];
        (slow.ms, slow.card, slow.steps, slow.pipelines) = (120.0, 3.0, 4, 2);
        slow.parts[At::Steps as usize] = 110.0;
        slow.parts[At::Hud as usize] = 8.0;
        slow.what = 1 << What::Moon as u32 | 1 << What::Clip as u32;
        let all: Vec<&Frame> = frames.iter().collect();
        let text = summary(&all);
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].contains("median 5.00 ms"), "{text}");
        assert!(lines[0].contains("99.9% 20.00, worst 120.00"), "{text}");
        assert!(
            lines[0].contains("2 over 16.7 ms, 1 over 33, 1 over 100"),
            "{text}"
        );
        assert!(
            lines[1].ends_with(
                "steps 110.0, hud 8.0, the card's clock 3.0, 4 steps, 2 pipelines, [moon, clip]"
            ),
            "{text}"
        );
        assert_eq!(lines.len(), 11);
    }

    #[test]
    fn every_part_and_every_thing_has_its_name() {
        assert_eq!(PARTS[At::Events as usize], "events");
        assert_eq!(PARTS[At::Reads as usize], "reads");
        assert_eq!(PARTS[At::Deeds as usize], "deeds");
        assert_eq!(WHATS[What::Late as usize], "late");
        assert_eq!(WHATS[What::Clip as usize], "clip");
        assert_eq!(WHATS[What::Stands as usize], "stands");
    }
}
