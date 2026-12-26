//! Makes a large ring with several threads, while another one may be running
//! (docs/LOADING.md).
//!
//! The ring is the same to the last bit as the one [`GpuRing::new`] makes from
//! [`Header::ring_scenario`], and so is its header. It is made in blocks
//! ([`cosmos_core::blocks`]), which go through these steps:
//!
//! 1. *Scan*: find where the block starts in the stream of random numbers. One
//!    thread at a time, in order.
//! 2. *Make*: the tracers, their orbits and the first step of their hash.
//!    States and radii go to the GPU at once.
//! 3. *High* and *sum*: the other two steps of the hash, each once the blocks
//!    before it have come as far.
//! 4. *Fix*: the corrections of the packed orbits ([`crate::packing`]), once a
//!    chunk's radii are all known.
//!
//! Only blocks on their way take up memory, not the whole ring.

use crate::compact::{CHUNK, Chunk};
use crate::context::GpuContext;
use crate::packing::{self, Span, TABLE};
use crate::render::SharedAllocation;
use crate::ring_session::GpuRing;
use crate::wh::polar_encode;
use cosmos_core::Vec3;
use cosmos_core::blocks::{self, Chain, Links, Row, Scan};
use cosmos_core::replay::{Header, check_tracers};
use cosmos_core::rng::Rng;
use cosmos_core::scenario::{RingKind, Scenario};
use cubecl::prelude::CubeElement;
use cubecl_environment::stream::StreamId;
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

/// Bytes handed to the GPU in one submission, and how many of those may be on
/// their way. A frame of the running ring waits for at most these.
const PIECE: u64 = 32 << 20;
const PIECES: usize = 2;
/// Blocks found by one scan.
const SCANNED: usize = 8;

/// Why there is no ring.
#[derive(Clone, Debug, PartialEq)]
pub enum Stopped {
    /// [`Progress::cancel`] was called.
    Cancelled,
    Failed(String),
}

impl std::fmt::Display for Stopped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Stopped::Cancelled => f.write_str("cancelled"),
            Stopped::Failed(why) => f.write_str(why),
        }
    }
}

impl<E: std::error::Error> From<E> for Stopped {
    fn from(e: E) -> Self {
        Self::Failed(e.to_string())
    }
}

/// How far a ring has come. The thread that waits for it can cancel it.
#[derive(Debug, Default)]
pub struct Progress {
    done: AtomicU64,
    all: AtomicU64,
    cancelled: AtomicBool,
}

impl Progress {
    /// The share that is done, from 0 to 1.
    pub fn share(&self) -> f32 {
        let all = self.all.load(Relaxed).max(1);
        (self.done.load(Relaxed) as f64 / all as f64).min(1.0) as f32
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Relaxed)
    }

    /// An error once [`Progress::cancel`] was called.
    pub fn go_on(&self) -> Result<(), Stopped> {
        match self.is_cancelled() {
            true => Err(Stopped::Cancelled),
            false => Ok(()),
        }
    }

    /// `all` is still to be done.
    pub fn start(&self, all: u64) {
        self.done.store(0, Relaxed);
        self.all.store(all, Relaxed);
    }

    pub fn add(&self, n: u64) {
        self.done.fetch_add(n, Relaxed);
    }
}

/// Threads to make a ring with, leaving two for a window.
pub fn threads() -> usize {
    let all = std::thread::available_parallelism().map_or(4, |n| n.get());
    all.saturating_sub(2).clamp(1, 32)
}

/// The name of all threads here. If one of them panics, there is no ring, but
/// the program can go on.
pub const THREAD: &str = "loading";

pub(crate) fn named() -> std::thread::Builder {
    named_as(THREAD)
}

fn named_as(name: &str) -> std::thread::Builder {
    std::thread::Builder::new().name(name.into())
}

/// Do `work` on a thread of its own. CubeCL then runs its kernels in one order
/// with those of the thread that calls this, and in the same memory. Otherwise
/// each thread has a stream of its own.
pub fn spawn<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> JoinHandle<T> {
    spawn_as(THREAD, work)
}

/// [`spawn`] under another name, for work that the program cannot go on without.
pub fn spawn_as<T: Send + 'static>(
    name: &str,
    work: impl FnOnce() -> T + Send + 'static,
) -> JoinHandle<T> {
    let stream = StreamId::current();
    let thread = named_as(name).spawn(move || stream.executes(work));
    thread.expect("a thread")
}

/// Let the other threads go first, above all the window's. Only on Windows; on
/// other systems nothing happens.
fn step_back() {
    #[cfg(windows)]
    #[allow(unsafe_code)]
    {
        use std::ffi::c_void;
        unsafe extern "system" {
            safe fn GetCurrentThread() -> *mut c_void;
            fn SetThreadPriority(thread: *mut c_void, priority: i32) -> i32;
        }
        const BELOW_NORMAL: i32 = -1;
        // SAFETY: the handle always stands for the thread that uses it, and a
        // thread may lower its own priority.
        unsafe { SetThreadPriority(GetCurrentThread(), BELOW_NORMAL) };
    }
}

/// Make the standard ring of `tracers` in the compact form, and the header of
/// its record. See first whether the device has room for it
/// ([`crate::ring_session::check_memory`]).
pub fn ring(
    ctx: &GpuContext,
    seed: u64,
    tracers: u64,
    progress: &Progress,
) -> Result<(Header, GpuRing), Stopped> {
    ring_of(ctx, RingKind::Standard, seed, tracers, progress)
}

/// The same for a ring of this kind.
pub fn ring_of(
    ctx: &GpuContext,
    kind: RingKind,
    seed: u64,
    tracers: u64,
    progress: &Progress,
) -> Result<(Header, GpuRing), Stopped> {
    ring_in(ctx, kind, seed, tracers, CHUNK, threads(), progress)
}

/// [`ring_of`] in chunks of `chunk` tracers and with this many threads.
pub fn ring_in(
    ctx: &GpuContext,
    kind: RingKind,
    seed: u64,
    tracers: u64,
    chunk: usize,
    threads: usize,
    progress: &Progress,
) -> Result<(Header, GpuRing), Stopped> {
    check_tracers(tracers)?;
    let n = tracers as usize;
    let frame = blocks::frame(kind, n, seed);
    let dt = Header::of(kind, seed, tracers, &frame, 0).dt;
    let chunks: Vec<Chunk> = (0..n.div_ceil(chunk))
        .map(|k| Chunk::empty(&ctx.client, chunk.min(n - k * chunk)))
        .collect();
    let targets: Vec<[Target; 3]> = (chunks.iter())
        .map(|c| [&c.state, &c.params, &c.clock].map(|h| Target::of(ctx, h)))
        .collect();
    let uploads = Uploads {
        ctx,
        queued: Mutex::default(),
    };
    let job = Job {
        kind,
        planet: (frame.state.massive.pos[0], frame.state.massive.vel[0]),
        gm: frame.force.g() * frame.state.massive.mass[0],
        dt,
        targets: &targets,
        uploads: &uploads,
        progress,
        many: 3 * threads + 8,
        shared: Mutex::new(Shared::new(&frame, seed, n, chunk)),
        wake: Condvar::new(),
    };
    progress.start(n as u64 * (MAKE + HIGH + SUM + FIX));
    std::thread::scope(|s| {
        for _ in 0..threads {
            let thread = named().spawn_scoped(s, || job.work());
            thread.expect("a thread");
        }
    });
    let shared = job.shared.into_inner();
    let shared = shared.unwrap_or_else(PoisonError::into_inner);
    if let Some(why) = shared.stopped {
        return Err(why);
    }
    uploads.finish();
    let header = Header::of(kind, seed, tracers, &frame, shared.chain.hash());
    let mut ring = GpuRing::of_chunks(ctx, &frame, dt, header.encounter_hill_factor, chunks)?;
    ring.sim.be_of(kind);
    Ok((header, ring))
}

/// Where on the device something is written, and what keeps it there.
struct Target {
    buffer: wgpu::Buffer,
    offset: u64,
    _held: SharedAllocation,
}

impl Target {
    fn of(ctx: &GpuContext, handle: &cubecl::server::Handle) -> Self {
        let held = SharedAllocation::of_handle(ctx, handle);
        Self {
            buffer: held.buffer().clone(),
            offset: held.offset(),
            _held: held,
        }
    }
}

/// Bytes since the last submission, and the submissions on their way.
#[derive(Default)]
struct Queued {
    bytes: u64,
    flying: VecDeque<wgpu::SubmissionIndex>,
}

/// Writes from several threads, handed to the GPU piece by piece.
struct Uploads<'a> {
    ctx: &'a GpuContext,
    queued: Mutex<Queued>,
}

impl Uploads<'_> {
    /// Write `data` from byte `at` of `to`.
    fn write(&self, to: &Target, at: usize, data: &[u8]) {
        let Some(size) = wgpu::BufferSize::new(data.len() as u64) else {
            return;
        };
        let offset = to.offset + at as u64;
        let staged = self.ctx.queue.write_buffer_with(&to.buffer, offset, size);
        staged.expect("staging memory").copy_from_slice(data);
        let oldest = {
            let mut q = lock(&self.queued);
            q.bytes += size.get();
            if q.bytes < PIECE {
                return;
            }
            q.bytes = 0;
            // This takes the writes along.
            q.flying.push_back(self.ctx.queue.submit([]));
            if q.flying.len() <= PIECES {
                return;
            }
            q.flying.pop_front()
        };
        self.wait(oldest);
    }

    fn wait(&self, for_this: Option<wgpu::SubmissionIndex>) {
        // An error shows in whatever uses the device next.
        let _ = self.ctx.device.poll(wgpu::PollType::Wait {
            submission_index: for_this,
            timeout: None,
        });
    }

    /// Wait until everything has arrived.
    fn finish(&self) {
        let last = self.ctx.queue.submit([]);
        self.wait(Some(last));
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What each step of a tracer counts for in [`Progress`], about by its time.
const MAKE: u64 = 4;
const HIGH: u64 = 2;
const SUM: u64 = 1;
const FIX: u64 = 1;

/// Where a block belongs.
#[derive(Clone, Copy)]
struct Place {
    /// Its number, and its first tracer's.
    block: usize,
    first: usize,
    /// Its chunk, its first tracer's place in that and its number there.
    chunk: usize,
    at: usize,
    nth: usize,
}

/// A tracer's (r₀, v_c, h) and turn per step.
type Orbits = Vec<([f32; 3], u32)>;

/// A block between the steps of its hash.
struct Flight {
    place: Place,
    rows: Vec<Row>,
    links: Links,
}

enum Task {
    Scan(Scan),
    Make(Place, Rng, usize),
    /// With the low four bits, or the low byte, of the hash before it.
    High(Flight, u8),
    Sum(Flight, u8),
    Fix(Place, Orbits, Arc<Vec<u32>>),
}

#[derive(Default)]
struct ChunkWork {
    tracers: usize,
    /// The orbits of the blocks made so far, by number.
    orbits: BTreeMap<usize, (Place, Orbits, Span)>,
    made: usize,
}

/// What the threads share.
struct Shared {
    /// Taken by the thread that scans, and gone when all is scanned.
    scan: Option<Scan>,
    scanning: bool,
    next_place: Place,
    chunk: usize,
    chunks: Vec<ChunkWork>,
    found: VecDeque<Task>,
    /// What may be done at once.
    ready: VecDeque<Task>,
    /// Blocks that wait for those before them, by number, and the number of
    /// the next, for each step of the hash.
    waiting: [BTreeMap<usize, Flight>; 3],
    next: [usize; 3],
    chain: Chain,
    /// Blocks between being made and being hashed.
    flying: usize,
    /// Tracers to be fixed and to be hashed.
    to_fix: usize,
    to_hash: usize,
    stopped: Option<Stopped>,
}

impl Shared {
    fn new(frame: &Scenario, seed: u64, n: usize, chunk: usize) -> Self {
        let chunks = (0..n.div_ceil(chunk)).map(|k| ChunkWork {
            tracers: chunk.min(n - k * chunk),
            ..Default::default()
        });
        Self {
            scan: Some(Scan::new(seed, n, chunk)),
            scanning: false,
            next_place: Place {
                block: 0,
                first: 0,
                chunk: 0,
                at: 0,
                nth: 0,
            },
            chunk,
            chunks: chunks.collect(),
            found: VecDeque::new(),
            ready: VecDeque::new(),
            waiting: Default::default(),
            next: [0; 3],
            chain: Chain::new(frame, n),
            flying: 0,
            to_fix: n,
            to_hash: n,
            stopped: None,
        }
    }

    /// Something to do now, the last steps first. At most `many` blocks may be
    /// on their way.
    fn take(&mut self, many: usize) -> Option<Task> {
        if let Some(task) = self.ready.pop_front() {
            return Some(task);
        }
        if self.found.len() < many
            && !self.scanning
            && let Some(scan) = self.scan.take()
        {
            self.scanning = true;
            return Some(Task::Scan(scan));
        }
        if self.flying < many
            && let Some(task) = self.found.pop_front()
        {
            self.flying += 1;
            return Some(task);
        }
        None
    }

    /// Give a block its place.
    fn place(&mut self, tracers: usize) -> Place {
        let now = self.next_place;
        let next = &mut self.next_place;
        next.block += 1;
        next.first += tracers;
        next.at += tracers;
        next.nth += 1;
        if next.at == self.chunk {
            (next.chunk, next.at, next.nth) = (next.chunk + 1, 0, 0);
        }
        now
    }

    /// A block has taken step `k` of its hash. Those that now know their start
    /// can take the next.
    fn hashed(&mut self, k: usize, flight: Flight) {
        self.waiting[k].insert(flight.place.block, flight);
        while let Some(f) = self.waiting[k].remove(&self.next[k]) {
            self.next[k] += 1;
            match k {
                0 => {
                    let low = self.chain.low(&f.links);
                    self.ready.push_back(Task::High(f, low));
                }
                1 => {
                    let byte = self.chain.byte(&f.links);
                    self.ready.push_front(Task::Sum(f, byte));
                }
                _ => {
                    self.chain.add(&f.links);
                    self.flying -= 1;
                    self.to_hash -= f.rows.len();
                }
            }
        }
    }

    /// A block's orbits are known. Once they are for the whole chunk, its table
    /// can be made: then this returns them.
    fn made(
        &mut self,
        place: Place,
        orbits: Orbits,
        span: Span,
    ) -> Option<Vec<(Place, Orbits, Span)>> {
        let c = &mut self.chunks[place.chunk];
        c.made += orbits.len();
        c.orbits.insert(place.nth, (place, orbits, span));
        let all = c.made == c.tracers;
        all.then(|| std::mem::take(&mut c.orbits).into_values().collect())
    }

    fn is_over(&self) -> bool {
        self.stopped.is_some() || self.to_fix + self.to_hash == 0
    }
}

struct Job<'a> {
    kind: RingKind,
    planet: (Vec3, Vec3),
    gm: f64,
    dt: f64,
    /// State, radii and angles, and corrections of each chunk.
    targets: &'a [[Target; 3]],
    uploads: &'a Uploads<'a>,
    progress: &'a Progress,
    many: usize,
    shared: Mutex<Shared>,
    wake: Condvar,
}

/// Stops the other threads if this one panics, so that they do not wait for it.
struct OnPanic<'a, 'b>(&'a Job<'b>);

impl Drop for OnPanic<'_, '_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.stop(Stopped::Failed("a thread panicked".into()));
        }
    }
}

impl Job<'_> {
    fn stop(&self, why: Stopped) {
        lock(&self.shared).stopped.get_or_insert(why);
        self.wake.notify_all();
    }

    fn work(&self) {
        let _guard = OnPanic(self);
        step_back();
        // Room for one block, used again and again.
        let mut bytes = Vec::new();
        loop {
            if let Err(why) = self.progress.go_on() {
                return self.stop(why);
            }
            let task = {
                let mut s = lock(&self.shared);
                loop {
                    if s.is_over() {
                        return;
                    }
                    if let Some(task) = s.take(self.many) {
                        break task;
                    }
                    s = self.wake.wait(s).unwrap_or_else(PoisonError::into_inner);
                }
            };
            if let Err(why) = self.do_it(task, &mut bytes) {
                return self.stop(why);
            }
            self.wake.notify_all();
        }
    }

    fn do_it(&self, task: Task, room: &mut Vec<u32>) -> Result<(), Stopped> {
        match task {
            Task::Scan(mut scan) => {
                let found: Vec<_> = scan.by_ref().take(SCANNED).collect();
                let mut s = lock(&self.shared);
                s.scanning = false;
                if found.len() == SCANNED {
                    s.scan = Some(scan);
                }
                for (start, tracers) in found {
                    let place = s.place(tracers);
                    s.found.push_back(Task::Make(place, start, tracers));
                }
            }
            Task::Make(place, start, tracers) => {
                let mut rows = vec![[0.0; 4]; tracers];
                blocks::fill(self.kind, start, self.planet, &mut rows);
                let orbits = self.encode(place, &rows, room)?;
                let links = Links::low(place.first, &rows);
                let span = Span::of(orbits.iter().map(|o| o.0)).expect("no block is empty");
                let flight = Flight { place, rows, links };
                let whole = {
                    let mut s = lock(&self.shared);
                    s.hashed(0, flight);
                    s.made(place, orbits, span)
                };
                self.wake.notify_all();
                if let Some(chunk) = whole {
                    self.tabulate(place.chunk, chunk)?;
                }
                self.progress.add(tracers as u64 * MAKE);
            }
            Task::High(mut f, low) => {
                f.links.high(f.place.first, &f.rows, low);
                self.progress.add(f.rows.len() as u64 * HIGH);
                lock(&self.shared).hashed(1, f);
            }
            Task::Sum(mut f, byte) => {
                f.links.sum(f.place.first, &f.rows, byte);
                self.progress.add(f.rows.len() as u64 * SUM);
                lock(&self.shared).hashed(2, f);
            }
            Task::Fix(place, orbits, table) => {
                room.clear();
                for two in orbits.chunks(2) {
                    let fix = |&(orbit, rate): &_| packing::correction(&table, orbit, rate);
                    let first = fix(&two[0]).ok_or_else(not_packed)?;
                    let second = two.get(1).map_or(Some(0), fix).ok_or_else(not_packed)?;
                    room.push(first | second << 16);
                }
                let at = (TABLE + place.at / 2) * 4;
                let to = &self.targets[place.chunk][2];
                self.uploads.write(to, at, u32::as_bytes(room));
                self.progress.add(orbits.len() as u64 * FIX);
                lock(&self.shared).to_fix -= orbits.len();
            }
        }
        Ok(())
    }

    /// Send the states, radii and first angles of `rows`, and return the rest
    /// of their orbits. The same numbers as [`crate::wh::polar_init`]'s.
    fn encode(&self, place: Place, rows: &[Row], room: &mut Vec<u32>) -> Result<Orbits, Stopped> {
        let (n, mut orbits) = (rows.len(), Vec::with_capacity(rows.len()));
        room.clear();
        room.resize(6 * n, 0);
        let (state, radii) = room.split_at_mut(4 * n);
        let to = (state.as_chunks_mut::<4>().0.iter_mut()).zip(radii.as_chunks_mut::<2>().0);
        for (&[x, y, vx, vy], (state, radius)) in rows.iter().zip(to) {
            let r = Vec3::new(x, y, 0.0) - self.planet.0;
            let v = Vec3::new(vx, vy, 0.0) - self.planet.1;
            let encoded = polar_encode(self.gm, self.dt, r, v);
            let (st, [r0, vc, h, _], [turn, rate]) = encoded.expect("the ring is flat");
            *state = st.map(f32::to_bits);
            *radius = [r0.to_bits(), turn];
            orbits.push(([r0, vc, h], rate));
        }
        let [states, params, _] = &self.targets[place.chunk];
        self.uploads
            .write(states, place.at * 16, u32::as_bytes(state));
        self.uploads
            .write(params, place.at * 8, u32::as_bytes(radii));
        Ok(orbits)
    }

    /// Make and send the table of a chunk. Then its blocks can be fixed.
    fn tabulate(&self, chunk: usize, all: Vec<(Place, Orbits, Span)>) -> Result<(), Stopped> {
        let span = all.iter().map(|x| x.2).reduce(Span::and);
        let table = span.and_then(|s| s.table()).ok_or_else(not_packed)?;
        self.uploads
            .write(&self.targets[chunk][2], 0, u32::as_bytes(&table));
        let table = Arc::new(table);
        let fix = |(place, orbits, _)| Task::Fix(place, orbits, table.clone());
        lock(&self.shared).ready.extend(all.into_iter().map(fix));
        self.wake.notify_all();
        Ok(())
    }
}

/// The standard ring always packs. One that did not would have to be made the
/// old way.
fn not_packed() -> Stopped {
    Stopped::Failed("the ring's orbits cannot be packed".into())
}
