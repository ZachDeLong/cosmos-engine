//! A ring or a belt that waits in ordinary memory, so that the graphics card has room
//! for what is on the screen (docs/FLIGHT.md section 3, ADR-063).
//!
//! Every word of theirs is read back and written again as it was, so that a run goes on
//! with the same bits. One buffer goes at each call, 128 to 224 MB at most, and a window
//! can draw in between. Nothing may step or draw them meanwhile.

use crate::belt::{Belt, WORDS};
use crate::compact::Chunk;
use crate::context::{Client, GpuContext};
use crate::ring_session::GpuRing;
use cubecl::bytes::Bytes;
use cubecl::server::Handle;

/// Left to other programs when something is put into ordinary memory.
const SPARE: u64 = 2 << 30;

/// Bytes of ordinary memory that are free, if the system says so.
#[cfg(windows)]
fn free_ram() -> Option<u64> {
    #[repr(C)]
    #[derive(Default)]
    struct Status {
        length: u32,
        load: u32,
        total: u64,
        free: u64,
        rest: [u64; 5],
    }
    #[allow(unsafe_code)]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(status: *mut Status) -> i32;
    }
    let mut status = Status {
        length: std::mem::size_of::<Status>() as u32,
        ..Status::default()
    };
    // SAFETY: the structure is the one that Windows fills, and says how long it is.
    #[allow(unsafe_code)]
    let done = unsafe { GlobalMemoryStatusEx(&mut status) };
    (done != 0).then_some(status.free)
}

#[cfg(not(windows))]
fn free_ram() -> Option<u64> {
    None
}

/// Whether ordinary memory has room for so many bytes.
pub fn has_room(bytes: u64) -> bool {
    free_ram().is_none_or(|free| free > bytes + SPARE)
}

/// Buffers of something that is asleep, or on its way there or back.
#[derive(Default)]
pub struct Asleep {
    words: Vec<Bytes>,
}

impl Asleep {
    /// Bytes that it takes up.
    pub fn bytes(&self) -> u64 {
        self.words.iter().map(|b| b.len() as u64).sum()
    }

    /// Take the next of `all` to ordinary memory. True: there are more.
    fn lie_down(&mut self, client: &Client, mut all: Vec<&mut Handle>) -> bool {
        let k = self.words.len();
        let many = all.len();
        if let Some(h) = all.get_mut(k) {
            let taken = std::mem::replace(*h, client.empty(4));
            // A copy of our own: what comes back may lie in a buffer of the driver's.
            let read = client.read_one(taken).expect("GPU read");
            self.words.push(Bytes::from_bytes_vec(read.to_vec()));
            // The library keeps freed memory for itself until it is told.
            let _ = client.memory_cleanup();
        }
        k + 1 < many
    }

    /// Bring the last of `all` that is asleep back. True: there are more.
    fn get_up(&mut self, client: &Client, mut all: Vec<&mut Handle>) -> bool {
        if let Some(bytes) = self.words.pop() {
            *all[self.words.len()] = client.create(bytes);
            let _ = client.flush();
        }
        !self.words.is_empty()
    }
}

impl Chunk {
    pub fn buffers(&mut self) -> [&mut Handle; 5] {
        [
            &mut self.state,
            &mut self.params,
            &mut self.clock,
            &mut self.emin,
            &mut self.flags,
        ]
    }
}

impl GpuRing {
    /// Take the next buffer of a large ring to ordinary memory. True: there are more.
    pub fn sleep(&mut self, ctx: &GpuContext, to: &mut Asleep) -> bool {
        if to.words.is_empty() {
            self.sim.let_pictures_go(&ctx.client);
        }
        self.with_buffers(|all| to.lie_down(&ctx.client, all))
    }

    /// Bring one back. True: there are more. It is the ring that it was.
    pub fn wake(&mut self, ctx: &GpuContext, from: &mut Asleep) -> bool {
        self.with_buffers(|all| from.get_up(&ctx.client, all))
    }
}

impl Belt {
    fn buffers(&mut self) -> Vec<&mut Handle> {
        self.chunks.iter_mut().map(|c| &mut c.1).collect()
    }

    /// Bytes of its asteroids.
    pub fn bytes(&self) -> u64 {
        self.len() as u64 * WORDS as u64 * 4
    }

    /// Take the next buffer of asteroids to ordinary memory. True: there are more.
    pub fn sleep(&mut self, client: &Client, to: &mut Asleep) -> bool {
        to.lie_down(client, self.buffers())
    }

    /// Bring one back. True: there are more. It is the belt that it was.
    pub fn wake(&mut self, client: &Client, from: &mut Asleep) -> bool {
        from.get_up(client, self.buffers())
    }
}
