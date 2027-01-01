//! How long the parts of a frame take, by the graphics card's own clock. Read
//! once the card is done with the frame, so nothing waits for it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Marks in one frame.
const MOST: u32 = 24;

/// Encoders write marks into it. The time of a part is that from its own mark
/// to the next one.
pub struct GpuTime {
    /// `None` if the card has no such clock.
    clock: Option<Clock>,
    names: Vec<&'static str>,
}

struct Clock {
    device: wgpu::Device,
    queue: wgpu::Queue,
    set: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    read: wgpu::Buffer,
    /// Milliseconds of a tick.
    tick: f64,
    /// The marks of the last frame are on their way.
    asked: bool,
    /// They are here, or never will be. Another thread may be bringing them right now, and
    /// who gives the buffer back in that moment ends the program.
    here: Arc<AtomicBool>,
}

impl GpuTime {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let needed =
            wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        let make = |label, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: 8 * MOST as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let clock = device.features().contains(needed).then(|| Clock {
            device: device.clone(),
            queue: queue.clone(),
            set: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("frame times"),
                ty: wgpu::QueryType::Timestamp,
                count: MOST,
            }),
            resolved: make(
                "frame times",
                wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            ),
            read: make("frame times to read", wgpu::BufferUsages::MAP_READ),
            tick: queue.get_timestamp_period() as f64 * 1e-6,
            asked: false,
            here: Arc::default(),
        });
        Self {
            clock,
            names: Vec::new(),
        }
    }

    /// `name` starts here, once all that was submitted or encoded before is
    /// done.
    pub fn mark(&mut self, enc: &mut wgpu::CommandEncoder, name: &'static str) {
        if let Some(c) = self.clock.as_ref().filter(|c| !c.asked)
            && (self.names.len() as u32) < MOST
        {
            enc.write_timestamp(&c.set, self.names.len() as u32);
            self.names.push(name);
        }
    }

    /// The frame ends here.
    pub fn end(&mut self, enc: &mut wgpu::CommandEncoder) {
        self.mark(enc, "");
    }

    /// After the last submission of the frame: ask for its times. In the commands that take
    /// them AMD's driver reads those of the frame before, so this is a submission of its own.
    /// Whoever waits for the frame should wait for this one, or the times come a frame late.
    pub fn after_submit(&mut self) -> Option<wgpu::SubmissionIndex> {
        let many = self.names.len() as u32;
        let mut sent = None;
        if let Some(c) = self.clock.as_mut().filter(|c| !c.asked && many > 0) {
            c.asked = true;
            let mut enc = c.device.create_command_encoder(&Default::default());
            enc.resolve_query_set(&c.set, 0..many, &c.resolved, 0);
            enc.copy_buffer_to_buffer(&c.resolved, 0, &c.read, 0, 8 * u64::from(many));
            sent = Some(c.queue.submit([enc.finish()]));
            let read = c.read.slice(..);
            c.here.store(false, Ordering::Release);
            let here = Arc::clone(&c.here);
            // If this fails, so does reading them.
            let done = move |_| here.store(true, Ordering::Release);
            read.map_async(wgpu::MapMode::Read, done);
        }
        sent
    }

    /// The parts of the last frame and how many milliseconds each took. Only
    /// once the card is done with it. Empty if it has no such clock.
    pub fn take(&mut self) -> Vec<(&'static str, f64)> {
        let Some(c) = self.clock.as_mut().filter(|c| c.asked) else {
            self.names.clear();
            return Vec::new();
        };
        if !c.here.load(Ordering::Acquire) {
            return Vec::new();
        }
        let names = std::mem::take(&mut self.names);
        c.asked = false;
        let mut out = Vec::new();
        if let Ok(all) = c.read.slice(..).get_mapped_range() {
            let at: Vec<u64> = (all.as_chunks::<8>().0.iter())
                .map(|b| u64::from_le_bytes(*b))
                .collect();
            for (k, name) in names.iter().enumerate().take(names.len().max(1) - 1) {
                out.push((*name, at[k + 1].saturating_sub(at[k]) as f64 * c.tick));
            }
            drop(all);
            c.read.unmap();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame's times are its own and not those of the one before: what goes by them would
    /// take a hard frame for an easy one.
    #[test]
    fn times_are_of_their_own_frame() {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let (device, queue) = (&ctx.device, &ctx.queue);
        let mut time = GpuTime::new(device, queue);
        let large = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 64 << 20,
                usage,
                mapped_at_creation: false,
            })
        };
        let from = large(wgpu::BufferUsages::COPY_SRC);
        let to = large(wgpu::BufferUsages::COPY_DST);
        let mut all = vec![];
        for k in 0..24 {
            let much = [1, 1, 24, 1, 24, 24][k % 6];
            let mut enc = device.create_command_encoder(&Default::default());
            time.mark(&mut enc, "copies");
            for _ in 0..much {
                enc.copy_buffer_to_buffer(&from, 0, &to, 0, 64 << 20);
            }
            time.end(&mut enc);
            queue.submit([enc.finish()]);
            // As a window does: only for what it is told to.
            let sent = time.after_submit();
            let wait = wgpu::PollType::Wait {
                submission_index: Some(sent.expect("a clock")),
                timeout: None,
            };
            device.poll(wait).unwrap();
            all.push((much, time.take()[0].1));
        }
        println!("{all:.2?}");
        let of = |much: u32| all[6..].iter().filter(move |a| a.0 == much).map(|a| a.1);
        let (little, most) = (of(1).fold(0.0, f64::max), of(24).fold(f64::MAX, f64::min));
        assert!(most > 2.0 * little, "{little} ms for one, {most} for many");
    }
}
